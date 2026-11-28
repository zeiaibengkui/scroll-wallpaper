mod config;
mod niri;
mod surface;

use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
    sync::mpsc,
    time::Duration,
};

use anyhow::{Context, Result};
use clap::Parser;
use gtk::{gdk, glib, prelude::*};
use log::{error, info, warn};
use simplelog::{Config as LogConfig, LevelFilter, SimpleLogger};

use crate::{
    config::{Config, config_label},
    niri::NiriMessage,
    surface::{ObserverOptions, WallpaperManager},
};

#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    /// Path to a TOML configuration file.
    #[arg(short, long)]
    config: Option<PathBuf>,

    /// Enable debug logging.
    #[arg(short, long)]
    verbose: bool,

    /// Add transparent windows for observing wallpaper movement.
    #[arg(
        long,
        value_name = "COUNT",
        default_missing_value = "4",
        num_args = 0..=1,
        value_parser = parse_observer_count
    )]
    observe: Option<usize>,

    /// Opacity of each observation window, from 0.02 to 1.0.
    #[arg(long, default_value_t = 0.12, value_parser = parse_observer_opacity)]
    observer_opacity: f64,

    /// Override the application ID, useful for isolated development sessions.
    #[arg(long, default_value = "io.github.scroll_wallpaper.ScrollWallpaper")]
    application_id: String,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let level = if args.verbose {
        LevelFilter::Debug
    } else {
        LevelFilter::Info
    };
    let _ = SimpleLogger::init(level, LogConfig::default());

    let config = Config::load(args.config.as_deref())?;
    info!("using config {}", config_label(args.config.as_deref()));

    let observers = args.observe.map(|count| ObserverOptions {
        count,
        opacity: args.observer_opacity,
    });
    let app = gtk::Application::builder()
        .application_id(&args.application_id)
        .build();
    let activated = Rc::new(Cell::new(false));
    app.connect_activate(move |app| {
        if activated.replace(true) {
            return;
        }
        if let Err(error) = activate(app, config.clone(), observers) {
            error!("failed to activate wallpaper daemon: {error:#}");
            app.quit();
        }
    });

    // Arguments have already been parsed by clap; keep GTK from treating them as its own.
    app.run_with_args::<&str>(&[]);
    Ok(())
}

fn activate(
    app: &gtk::Application,
    config: Config,
    observers: Option<ObserverOptions>,
) -> Result<()> {
    if !gtk4_layer_shell::is_supported() {
        anyhow::bail!(
            "the Wayland compositor does not support wlr-layer-shell; run this under Niri"
        );
    }

    let display = gdk::Display::default().context("no GDK display")?;
    let manager = Rc::new(RefCell::new(WallpaperManager::new(config, app, observers)));
    manager.borrow_mut().sync_monitors();
    manager.borrow_mut().create_observers();

    let monitors = display.monitors();
    for index in 0..monitors.n_items() {
        if let Some(monitor) = monitors.item(index).and_downcast::<gdk::Monitor>() {
            let invalidate_manager = Rc::clone(&manager);
            monitor.connect_invalidate(move |_monitor| {
                invalidate_manager.borrow_mut().sync_monitors();
            });
        }
    }
    let item_manager = Rc::clone(&manager);
    monitors.connect_items_changed(move |_monitors, _position, _removed, _added| {
        item_manager.borrow_mut().sync_monitors();
    });

    let (sender, receiver) = mpsc::channel();
    niri::spawn(sender);
    let app_hold = app.hold();

    glib::timeout_add_local(Duration::from_millis(16), move || {
        let _keep_application_alive = &app_hold;
        while let Ok(message) = receiver.try_recv() {
            match message {
                NiriMessage::Views(views) => manager.borrow_mut().apply_views(views),
                NiriMessage::Disconnected(reason) => {
                    warn!("waiting for Niri IPC to reconnect: {reason}")
                }
            }
        }
        manager.borrow_mut().tick();
        glib::ControlFlow::Continue
    });

    Ok(())
}

fn parse_observer_opacity(value: &str) -> std::result::Result<f64, String> {
    let opacity = value
        .parse::<f64>()
        .map_err(|_| "opacity must be a number from 0.02 to 1.0".to_string())?;
    if (0.02..=1.0).contains(&opacity) {
        Ok(opacity)
    } else {
        Err("opacity must be from 0.02 to 1.0".into())
    }
}

fn parse_observer_count(value: &str) -> std::result::Result<usize, String> {
    let count = value
        .parse::<usize>()
        .map_err(|_| "window count must be an integer from 1 to 16".to_string())?;
    if (1..=16).contains(&count) {
        Ok(count)
    } else {
        Err("window count must be from 1 to 16".into())
    }
}
