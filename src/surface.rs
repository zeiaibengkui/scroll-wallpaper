use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Instant};

use gdk_pixbuf::{InterpType, Pixbuf};
use gtk::{gdk, prelude::*};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use log::{info, warn};

use crate::{
    config::{Config, Fit, FovTransform, LayerSettings, OutputSettings},
    niri::OutputView,
};

const IMAGE_OVERSCAN: f64 = 1.18;
const NONLINEAR_GAIN: f64 = 4.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Point {
    x: f64,
    y: f64,
}

impl Point {
    fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ObserverOptions {
    pub count: usize,
    pub opacity: f64,
}

pub struct WallpaperManager {
    config: Config,
    application: gtk::Application,
    surfaces: HashMap<String, Surface>,
    views: HashMap<String, OutputView>,
    observer_options: Option<ObserverOptions>,
    observers: Vec<gtk::Window>,
}

struct Surface {
    _window: gtk::Window,
    area: gtk::DrawingArea,
    state: Rc<RefCell<SurfaceState>>,
}

struct SurfaceState {
    width: f64,
    height: f64,
    layers: Vec<LayerState>,
    background: [f64; 3],
    initial_camera_x: f64,
    initial_camera_y: f64,
    camera_x_per_column: f64,
    camera_y_per_workspace: f64,
    reverse_x: bool,
    reverse_y: bool,
    base_fov: f64,
    focused_fov: f64,
    current_fov: f64,
    from_fov: f64,
    target_fov: f64,
    fov_started: Instant,
    fov_duration_ms: u64,
    fov_moving: bool,
    fov_transform: FovTransform,
    fit: Fit,
    tile: bool,
}

struct LayerState {
    current: Point,
    from: Point,
    target: Point,
    started: Instant,
    duration_ms: u64,
    moving: bool,
    x: f64,
    y: f64,
    z: f64,
    image: Option<Pixbuf>,
    scaled_image: Option<Pixbuf>,
    scaled_for: Option<(i32, i32)>,
}

impl WallpaperManager {
    pub fn new(
        config: Config,
        application: &gtk::Application,
        observers: Option<ObserverOptions>,
    ) -> Self {
        Self {
            config,
            application: application.clone(),
            surfaces: HashMap::new(),
            views: HashMap::new(),
            observer_options: observers,
            observers: Vec::new(),
        }
    }

    pub fn sync_monitors(&mut self) {
        for surface in self.surfaces.values() {
            surface._window.close();
        }
        self.surfaces.clear();

        let Some(display) = gdk::Display::default() else {
            warn!("no GDK display available");
            return;
        };
        let monitors = display.monitors();

        for index in 0..monitors.n_items() {
            let Some(monitor) = monitors.item(index).and_downcast::<gdk::Monitor>() else {
                continue;
            };
            let output = monitor
                .connector()
                .map(|name| name.to_string())
                .unwrap_or_else(|| format!("monitor-{index}"));

            match self.create_surface(&monitor, &output) {
                Ok(surface) => {
                    info!("created wallpaper surface for {output}");
                    self.surfaces.insert(output, surface);
                }
                Err(error) => warn!("could not create surface for {output}: {error:#}"),
            }
        }

        self.apply_saved_views();
    }

    pub fn apply_views(&mut self, views: Vec<OutputView>) {
        self.views = views
            .into_iter()
            .map(|view| (view.output.clone(), view))
            .collect();
        self.apply_saved_views();
    }

    pub fn tick(&mut self) {
        for surface in self.surfaces.values() {
            if surface.tick() {
                surface.area.queue_draw();
            }
        }
    }

    fn apply_saved_views(&mut self) {
        for (output, surface) in &self.surfaces {
            let view = self.views.get(output);
            if let Some(camera) = surface.set_view(view)
                && let Some(view) = view
            {
                log::debug!(
                    "{output}: workspace {} column {} -> camera ({:.3}, {:.3})",
                    view.workspace_index,
                    view.active_column,
                    camera.x,
                    camera.y
                );
            }
        }
    }

    fn create_surface(&self, monitor: &gdk::Monitor, output: &str) -> anyhow::Result<Surface> {
        let settings = self.config.output(output)?;
        let geometry = monitor.geometry();
        let state = Rc::new(RefCell::new(SurfaceState::new(
            geometry.width() as f64,
            geometry.height() as f64,
            settings,
        )));

        let area = gtk::DrawingArea::builder()
            .hexpand(true)
            .vexpand(true)
            .can_target(false)
            .build();
        let draw_state = Rc::clone(&state);
        area.set_draw_func(move |_area, cr, width, height| {
            draw_state.borrow_mut().draw(cr, width, height);
        });

        let window = gtk::Window::builder()
            .application(&self.application)
            .decorated(false)
            .resizable(false)
            .build();
        window.init_layer_shell();
        window.set_layer(Layer::Background);
        window.set_namespace(Some("scroll-wallpaper"));
        window.set_monitor(Some(monitor));
        window.set_keyboard_mode(KeyboardMode::None);
        window.set_exclusive_zone(-1);
        window.set_anchor(Edge::Top, true);
        window.set_anchor(Edge::Right, true);
        window.set_anchor(Edge::Bottom, true);
        window.set_anchor(Edge::Left, true);
        window.set_default_size(geometry.width(), geometry.height());
        window.set_child(Some(&area));

        window.connect_map(|window| {
            if let Some(surface) = window.surface() {
                let empty = gtk::cairo::Region::create();
                surface.set_input_region(Some(&empty));
            }
        });

        window.present();

        Ok(Surface {
            _window: window,
            area,
            state,
        })
    }

    pub fn create_observers(&mut self) {
        let Some(options) = self.observer_options else {
            return;
        };
        if !self.observers.is_empty() || options.count == 0 {
            return;
        }

        for index in 1..=options.count {
            let window = gtk::Window::builder()
                .application(&self.application)
                .title(format!(
                    "scroll-wallpaper observer {index}/{}",
                    options.count
                ))
                .default_width(720)
                .default_height(720)
                .build();
            window.set_opacity(options.opacity);

            let area = gtk::DrawingArea::builder()
                .hexpand(true)
                .vexpand(true)
                .build();
            area.set_draw_func(move |_area, cr, width, height| {
                cr.set_source_rgba(0.75, 0.82, 0.92, 0.65);
                cr.set_line_width(1.5);
                cr.rectangle(1.0, 1.0, f64::from(width) - 2.0, f64::from(height) - 2.0);
                let _ = cr.stroke();
            });
            window.set_child(Some(&area));
            window.present();
            self.observers.push(window);
        }

        info!(
            "created {} transparent observation windows at {:.0}% opacity",
            options.count,
            options.opacity * 100.0
        );
    }
}

impl Surface {
    fn set_view(&self, view: Option<&OutputView>) -> Option<Point> {
        self.state.borrow_mut().set_view(view)
    }

    fn tick(&self) -> bool {
        self.state.borrow_mut().tick(Instant::now())
    }
}

impl SurfaceState {
    fn new(width: f64, height: f64, settings: OutputSettings) -> Self {
        let mut layers = settings
            .layers
            .iter()
            .filter_map(LayerState::from_settings)
            .collect::<Vec<_>>();
        if layers.is_empty() {
            layers.push(LayerState::procedural(settings.animation_ms));
        }

        Self {
            width,
            height,
            layers,
            background: settings.background,
            initial_camera_x: settings.initial_camera_x,
            initial_camera_y: settings.initial_camera_y,
            camera_x_per_column: settings.camera_x_per_column,
            camera_y_per_workspace: settings.camera_y_per_workspace,
            reverse_x: settings.reverse_x,
            reverse_y: settings.reverse_y,
            base_fov: settings.fov_degrees,
            focused_fov: settings.focused_fov_degrees,
            current_fov: settings.fov_degrees,
            from_fov: settings.fov_degrees,
            target_fov: settings.fov_degrees,
            fov_started: Instant::now(),
            fov_duration_ms: settings.animation_ms,
            fov_moving: false,
            fov_transform: settings.fov_transform,
            fit: settings.fit,
            tile: settings.tile,
        }
    }

    fn set_view(&mut self, view: Option<&OutputView>) -> Option<Point> {
        let column = view.map(|view| view.active_column).unwrap_or(1);
        let workspace = view.map(|view| view.workspace_index).unwrap_or(1);

        let camera = camera_position(
            Point::new(self.initial_camera_x, self.initial_camera_y),
            Point::new(self.camera_x_per_column, self.camera_y_per_workspace),
            (column, workspace),
            (self.reverse_x, self.reverse_y),
        );
        let has_focused_window = view.is_some_and(|view| view.focused_window_id.is_some());
        let target_fov = if has_focused_window {
            self.focused_fov
        } else {
            self.base_fov
        };
        let projection_scale = fov_scale(target_fov, self.base_fov, self.fov_transform);
        let mut changed = false;
        if (target_fov - self.target_fov).abs() >= 0.001 {
            self.from_fov = self.current_fov;
            self.target_fov = target_fov;
            self.fov_started = Instant::now();
            self.fov_moving = true;
            if self.fov_duration_ms == 0 {
                self.current_fov = target_fov;
                self.fov_moving = false;
            }
            changed = true;
        }

        for layer in &mut self.layers {
            let target =
                layer.target_for(camera, self.width, self.height, self.fit, projection_scale);
            changed |= layer.set_target(target);
        }

        changed.then_some(camera)
    }

    fn tick(&mut self, now: Instant) -> bool {
        let mut changed = false;
        for layer in &mut self.layers {
            changed |= layer.tick(now);
        }
        if self.fov_moving {
            let elapsed = now.duration_since(self.fov_started).as_secs_f64();
            let duration = self.fov_duration_ms as f64 / 1_000.0;
            let progress = (elapsed / duration).clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - progress).powi(3);
            self.current_fov = self.from_fov + (self.target_fov - self.from_fov) * eased;
            if progress >= 1.0 {
                self.current_fov = self.target_fov;
                self.fov_moving = false;
            }
            changed = true;
        }
        changed
    }

    fn draw(&mut self, cr: &gtk::cairo::Context, width: i32, height: i32) {
        self.width = f64::from(width);
        self.height = f64::from(height);

        let _ = cr.save();
        cr.rectangle(0.0, 0.0, self.width, self.height);
        cr.clip();

        let [red, green, blue] = self.background;
        cr.set_source_rgb(red, green, blue);
        let _ = cr.paint();

        let projection_scale = fov_scale(self.current_fov, self.base_fov, self.fov_transform);
        for layer in &mut self.layers {
            let _ = cr.save();
            cr.translate(f64::from(width) / 2.0, f64::from(height) / 2.0);
            cr.scale(projection_scale, projection_scale);
            cr.translate(-f64::from(width) / 2.0, -f64::from(height) / 2.0);
            if layer.image.is_some() {
                layer.draw_image(cr, width, height, self.fit, self.tile);
            } else {
                layer.draw_procedural(cr, width, height, self.background);
            }
            let _ = cr.restore();
        }

        let _ = cr.restore();
    }
}

impl LayerState {
    fn from_settings(settings: &LayerSettings) -> Option<Self> {
        let image = match Pixbuf::from_file(&settings.image) {
            Ok(image) => image,
            Err(error) => {
                warn!(
                    "could not load wallpaper layer {}: {error}",
                    settings.image.display()
                );
                return None;
            }
        };

        Some(Self {
            current: Point::default(),
            from: Point::default(),
            target: Point::default(),
            started: Instant::now(),
            duration_ms: settings.animation_ms,
            moving: false,
            x: settings.x,
            y: settings.y,
            z: settings.z,
            image: Some(image),
            scaled_image: None,
            scaled_for: None,
        })
    }

    fn procedural(animation_ms: u64) -> Self {
        Self {
            current: Point::default(),
            from: Point::default(),
            target: Point::default(),
            started: Instant::now(),
            duration_ms: animation_ms,
            moving: false,
            x: 0.0,
            y: 0.0,
            z: 1.0,
            image: None,
            scaled_image: None,
            scaled_for: None,
        }
    }

    fn target_for(
        &self,
        camera: Point,
        viewport_width: f64,
        viewport_height: f64,
        fit: Fit,
        projection_scale: f64,
    ) -> Point {
        let (image_width, image_height) = self
            .image
            .as_ref()
            .map(|image| (f64::from(image.width()), f64::from(image.height())))
            .unwrap_or((viewport_width, viewport_height));
        let (draw_width, draw_height) = fitted_size(
            image_width,
            image_height,
            viewport_width,
            viewport_height,
            fit,
        );
        let max_x = ((draw_width - viewport_width) / 2.0).max(0.0);
        let max_y = ((draw_height - viewport_height) / 2.0).max(0.0);
        let screen_x = (camera.x - self.x) / self.z * projection_scale;
        let screen_y = (camera.y - self.y) / self.z * projection_scale;

        Point {
            x: nonlinear_offset(screen_x, max_x),
            y: nonlinear_offset(screen_y, max_y),
        }
    }

    fn set_target(&mut self, target: Point) -> bool {
        if (target.x - self.target.x).abs() < 0.5 && (target.y - self.target.y).abs() < 0.5 {
            return false;
        }

        self.from = self.current;
        self.target = target;
        self.started = Instant::now();
        self.moving = true;
        if self.duration_ms == 0 {
            self.current = target;
            self.moving = false;
        }
        true
    }

    fn tick(&mut self, now: Instant) -> bool {
        if !self.moving {
            return false;
        }

        let elapsed = now.duration_since(self.started).as_secs_f64();
        let duration = self.duration_ms as f64 / 1_000.0;
        let progress = (elapsed / duration).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - progress).powi(3);

        self.current = Point {
            x: self.from.x + (self.target.x - self.from.x) * eased,
            y: self.from.y + (self.target.y - self.from.y) * eased,
        };

        if progress >= 1.0 {
            self.current = self.target;
            self.moving = false;
        }
        true
    }

    fn draw_image(
        &mut self,
        cr: &gtk::cairo::Context,
        width: i32,
        height: i32,
        fit: Fit,
        tile: bool,
    ) {
        if self.scaled_for != Some((width, height)) {
            self.scaled_image = self.scale_image(width, height, fit);
            self.scaled_for = Some((width, height));
        }

        let Some(image) = &self.scaled_image else {
            return;
        };
        let image_width = f64::from(image.width());
        let image_height = f64::from(image.height());

        if tile {
            let phase_x = self.current.x.rem_euclid(image_width);
            let phase_y = self.current.y.rem_euclid(image_height);
            let mut y = phase_y - image_height;
            while y < f64::from(height) {
                let mut x = phase_x - image_width;
                while x < f64::from(width) {
                    cr.set_source_pixbuf(image, x, y);
                    let _ = cr.paint();
                    x += image_width;
                }
                y += image_height;
            }
        } else {
            let centered_x = self.current.x + (f64::from(width) - image_width) / 2.0;
            let centered_y = self.current.y + (f64::from(height) - image_height) / 2.0;
            cr.set_source_pixbuf(image, centered_x, centered_y);
            let _ = cr.paint();
        }
    }

    fn scale_image(&self, width: i32, height: i32, fit: Fit) -> Option<Pixbuf> {
        let image = self.image.as_ref()?;
        let image_width = f64::from(image.width());
        let image_height = f64::from(image.height());
        let (scaled_width, scaled_height) = fitted_size(
            image_width,
            image_height,
            f64::from(width),
            f64::from(height),
            fit,
        );
        let scaled_width = scaled_width.round().max(1.0) as i32;
        let scaled_height = scaled_height.round().max(1.0) as i32;
        image.scale_simple(scaled_width, scaled_height, InterpType::Bilinear)
    }

    fn draw_procedural(
        &self,
        cr: &gtk::cairo::Context,
        width: i32,
        height: i32,
        background: [f64; 3],
    ) {
        self.draw_stars(cr, width, height);
        self.draw_mountains(cr, width, height, background);
    }

    fn draw_stars(&self, cr: &gtk::cairo::Context, width: i32, height: i32) {
        let cell = 58.0;
        let parallax_x = self.current.x * 0.16;
        let parallax_y = self.current.y * 0.10;
        let start_column = ((parallax_x - cell) / cell).floor() as i64;
        let end_column = ((parallax_x + f64::from(width) + cell) / cell).ceil() as i64;
        let start_row = ((parallax_y - cell) / cell).floor() as i64;
        let end_row = ((parallax_y + f64::from(height) * 0.78 + cell) / cell).ceil() as i64;

        for row in start_row..=end_row {
            for column in start_column..=end_column {
                let hash = hash_cell(column, row, 0x51a7_3f29);
                if hash % 100 > 34 {
                    continue;
                }

                let x = column as f64 * cell - parallax_x + ((hash >> 8) % 1000) as f64 * 0.041;
                let y = row as f64 * cell - parallax_y + ((hash >> 20) % 1000) as f64 * 0.041;
                if y > f64::from(height) * 0.78 {
                    continue;
                }

                let brightness = 0.28 + ((hash >> 31) & 0xff) as f64 / 255.0 * 0.66;
                let radius = if hash.is_multiple_of(19) { 1.35 } else { 0.65 };
                cr.set_source_rgba(brightness, brightness, brightness, brightness);
                cr.arc(x, y, radius, 0.0, std::f64::consts::TAU);
                let _ = cr.fill();
            }
        }
    }

    fn draw_mountains(
        &self,
        cr: &gtk::cairo::Context,
        width: i32,
        height: i32,
        background: [f64; 3],
    ) {
        let width_f = f64::from(width);
        let height_f = f64::from(height);

        for (layer, (alpha, parallax, base, amplitude)) in [
            (0.28, 0.20, 0.62, 0.10),
            (0.48, 0.34, 0.72, 0.14),
            (0.82, 0.52, 0.82, 0.18),
        ]
        .into_iter()
        .enumerate()
        {
            let shift = self.current.x * parallax;
            let mut x = -80.0;

            cr.set_source_rgba(alpha, alpha, alpha * 1.04, 1.0);
            cr.set_line_width(if layer == 2 { 1.25 } else { 0.8 });
            cr.move_to(x, height_f);

            while x <= width_f + 80.0 {
                let y = mountain_y(x + shift, width_f, height_f, layer, base, amplitude);
                cr.line_to(x, y);
                x += 20.0;
            }

            cr.line_to(width_f + 80.0, height_f);
            cr.close_path();
            cr.set_source_rgb(background[0], background[1], background[2]);
            let _ = cr.fill_preserve();
            cr.set_source_rgba(alpha, alpha, alpha * 1.04, 1.0);
            let _ = cr.stroke();
        }
    }
}

fn nonlinear_offset(value: f64, span: f64) -> f64 {
    span * (value * NONLINEAR_GAIN).tanh()
}

fn camera_position(
    initial: Point,
    step: Point,
    (column, workspace): (usize, u8),
    (reverse_x, reverse_y): (bool, bool),
) -> Point {
    let direction_x = if reverse_x { -1.0 } else { 1.0 };
    let direction_y = if reverse_y { -1.0 } else { 1.0 };

    Point {
        x: initial.x + (column.saturating_sub(1)) as f64 * step.x * direction_x,
        y: initial.y + (workspace.saturating_sub(1)) as f64 * step.y * direction_y,
    }
}

fn fov_scale(current_fov: f64, base_fov: f64, transform: FovTransform) -> f64 {
    let scale = match transform {
        FovTransform::Linear => base_fov / current_fov,
        FovTransform::Nonlinear => {
            let current_half = (current_fov.to_radians() / 2.0).tan();
            let base_half = (base_fov.to_radians() / 2.0).tan();
            base_half / current_half
        }
    };
    scale.max(1.0)
}

fn fitted_size(
    image_width: f64,
    image_height: f64,
    viewport_width: f64,
    viewport_height: f64,
    fit: Fit,
) -> (f64, f64) {
    if image_width <= 0.0 || image_height <= 0.0 {
        return (viewport_width, viewport_height);
    }

    match fit {
        Fit::Cover => {
            let scale =
                (viewport_width / image_width).max(viewport_height / image_height) * IMAGE_OVERSCAN;
            (image_width * scale, image_height * scale)
        }
        Fit::Contain => {
            let scale =
                (viewport_width / image_width).min(viewport_height / image_height) * IMAGE_OVERSCAN;
            (image_width * scale, image_height * scale)
        }
        Fit::Stretch => (
            viewport_width * IMAGE_OVERSCAN,
            viewport_height * IMAGE_OVERSCAN,
        ),
    }
}

fn hash_cell(x: i64, y: i64, seed: u32) -> u32 {
    let mut value =
        (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x85eb_ca6b) ^ seed;
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^ (value >> 16)
}

fn mountain_y(x: f64, width: f64, height: f64, layer: usize, base: f64, amplitude: f64) -> f64 {
    let scale = width.max(900.0);
    let phase = layer as f64 * 1.71;
    let primary = ((x / scale * 5.1 + phase).sin() * 0.55
        + (x / scale * 10.7 + phase * 0.7).sin() * 0.28)
        .abs();
    let peaks = 1.0 - (((x / scale * 7.3 + phase * 0.45).rem_euclid(1.0) * 2.0 - 1.0).abs());
    let ridge = (primary * 0.58 + peaks * 0.42).powf(1.25);

    height * (base - amplitude * ridge)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_overscan_always_exceeds_the_viewport() {
        let (width, height) = fitted_size(599.0, 320.0, 1920.0, 1080.0, Fit::Cover);
        assert!(width >= 1920.0 * IMAGE_OVERSCAN);
        assert!(height >= 1080.0 * IMAGE_OVERSCAN);
    }

    #[test]
    fn nonlinear_pan_stays_within_image_margin() {
        let margin = 120.0;
        assert!(nonlinear_offset(1.0, margin) > 0.0);
        assert!(nonlinear_offset(-1.0, margin) < 0.0);
        for value in [-100.0, -3.0, -1.0, 0.0, 1.0, 3.0, 100.0] {
            let offset = nonlinear_offset(value, margin);
            assert!(offset.abs() <= margin);
        }
    }

    #[test]
    fn nonlinear_fov_uses_perspective_tangent_mapping() {
        let linear = fov_scale(64.0, 70.0, FovTransform::Linear);
        let nonlinear = fov_scale(64.0, 70.0, FovTransform::Nonlinear);
        assert!(linear > 1.0);
        assert!(nonlinear > linear);
    }

    #[test]
    fn reverse_flags_invert_camera_axes() {
        let initial = Point::new(-0.1, 0.0);
        let step = Point::new(0.11, 0.10);
        let forward = camera_position(initial, step, (2, 3), (false, false));
        let reversed = camera_position(initial, step, (2, 3), (true, true));
        assert!(forward.x > 0.0);
        assert!(forward.y > 0.0);
        assert!(reversed.x < 0.0);
        assert!(reversed.y < 0.0);
    }
}
