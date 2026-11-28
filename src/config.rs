use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub general: General,
    #[serde(default)]
    pub outputs: HashMap<String, OutputOverride>,
    #[serde(default)]
    pub layers: Vec<LayerConfig>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct General {
    pub animation_ms: u64,
    pub initial_camera_x: f64,
    pub initial_camera_y: f64,
    pub camera_x_per_column: f64,
    pub camera_y_per_workspace: f64,
    pub reverse_x: bool,
    pub reverse_y: bool,
    pub fov_degrees: f64,
    pub focused_fov_degrees: f64,
    pub fov_transform: FovTransform,
    pub background: String,
    pub image: Option<String>,
    pub fit: Fit,
    pub tile: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OutputOverride {
    pub animation_ms: Option<u64>,
    pub initial_camera_x: Option<f64>,
    pub initial_camera_y: Option<f64>,
    pub camera_x_per_column: Option<f64>,
    pub camera_y_per_workspace: Option<f64>,
    pub reverse_x: Option<bool>,
    pub reverse_y: Option<bool>,
    pub fov_degrees: Option<f64>,
    pub focused_fov_degrees: Option<f64>,
    pub fov_transform: Option<FovTransform>,
    pub background: Option<String>,
    pub image: Option<String>,
    pub fit: Option<Fit>,
    pub tile: Option<bool>,
    pub layers: Option<Vec<LayerConfig>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LayerConfig {
    pub image: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub animation_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    #[default]
    Cover,
    Contain,
    Stretch,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FovTransform {
    Linear,
    #[default]
    Nonlinear,
}

#[derive(Debug, Clone)]
pub struct OutputSettings {
    pub animation_ms: u64,
    pub initial_camera_x: f64,
    pub initial_camera_y: f64,
    pub camera_x_per_column: f64,
    pub camera_y_per_workspace: f64,
    pub reverse_x: bool,
    pub reverse_y: bool,
    pub fov_degrees: f64,
    pub focused_fov_degrees: f64,
    pub fov_transform: FovTransform,
    pub background: [f64; 3],
    pub layers: Vec<LayerSettings>,
    pub fit: Fit,
    pub tile: bool,
}

#[derive(Debug, Clone)]
pub struct LayerSettings {
    pub image: PathBuf,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub animation_ms: u64,
}

impl Default for General {
    fn default() -> Self {
        Self {
            animation_ms: 800,
            initial_camera_x: -0.10,
            initial_camera_y: 0.0,
            camera_x_per_column: 0.11,
            camera_y_per_workspace: 0.10,
            reverse_x: true,
            reverse_y: true,
            fov_degrees: 70.0,
            focused_fov_degrees: 64.0,
            fov_transform: FovTransform::Nonlinear,
            background: "#000000".into(),
            image: None,
            fit: Fit::Cover,
            tile: true,
        }
    }
}

impl Default for LayerConfig {
    fn default() -> Self {
        Self {
            image: String::new(),
            x: 0.0,
            y: 0.0,
            z: 1.0,
            animation_ms: None,
        }
    }
}

impl Config {
    pub fn load(explicit_path: Option<&Path>) -> Result<Self> {
        let Some(path) = config_path(explicit_path) else {
            return Ok(Self::default());
        };

        let contents = fs::read_to_string(&path)
            .with_context(|| format!("failed to read config {}", path.display()))?;
        let mut config: Self = toml::from_str(&contents)
            .with_context(|| format!("failed to parse config {}", path.display()))?;

        let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
        config.resolve_image_paths(base_dir);
        config.validate()?;
        Ok(config)
    }

    pub fn output(&self, output: &str) -> Result<OutputSettings> {
        let o = self.outputs.get(output);
        let animation_ms = o
            .and_then(|o| o.animation_ms)
            .unwrap_or(self.general.animation_ms);
        let initial_camera_x = o
            .and_then(|o| o.initial_camera_x)
            .unwrap_or(self.general.initial_camera_x);
        let initial_camera_y = o
            .and_then(|o| o.initial_camera_y)
            .unwrap_or(self.general.initial_camera_y);
        let camera_x_per_column = o
            .and_then(|o| o.camera_x_per_column)
            .unwrap_or(self.general.camera_x_per_column);
        let camera_y_per_workspace = o
            .and_then(|o| o.camera_y_per_workspace)
            .unwrap_or(self.general.camera_y_per_workspace);
        let reverse_x = o
            .and_then(|o| o.reverse_x)
            .unwrap_or(self.general.reverse_x);
        let reverse_y = o
            .and_then(|o| o.reverse_y)
            .unwrap_or(self.general.reverse_y);
        let fov_degrees = o
            .and_then(|o| o.fov_degrees)
            .unwrap_or(self.general.fov_degrees);
        let focused_fov_degrees = o
            .and_then(|o| o.focused_fov_degrees)
            .unwrap_or(self.general.focused_fov_degrees);
        let fov_transform = o
            .and_then(|o| o.fov_transform)
            .unwrap_or(self.general.fov_transform);
        let background = parse_color(
            o.and_then(|o| o.background.as_deref())
                .unwrap_or(&self.general.background),
        )?;
        let fit = o.and_then(|o| o.fit).unwrap_or(self.general.fit);
        let tile = o.and_then(|o| o.tile).unwrap_or(self.general.tile);
        let image_override = o.and_then(|o| o.image.as_ref());
        let layer_configs = o
            .and_then(|o| o.layers.as_ref())
            .filter(|layers| !layers.is_empty())
            .or_else(|| (!self.layers.is_empty()).then_some(&self.layers));
        let layers = if let Some(layer_configs) = layer_configs {
            layer_configs
                .iter()
                .map(|layer| resolve_layer(layer, animation_ms))
                .collect::<Result<Vec<_>>>()?
        } else if let Some(image) = image_override.or(self.general.image.as_ref()) {
            vec![LayerSettings {
                image: PathBuf::from(image),
                x: 0.0,
                y: 0.0,
                z: 1.0,
                animation_ms,
            }]
        } else {
            Vec::new()
        };

        if animation_ms > 2_000 {
            bail!("animation_ms must be at most 2000");
        }
        if !(-10.0..=10.0).contains(&initial_camera_x) {
            bail!("initial_camera_x must be between -10 and 10");
        }
        if !(-10.0..=10.0).contains(&initial_camera_y) {
            bail!("initial_camera_y must be between -10 and 10");
        }
        if !(-2.0..=2.0).contains(&camera_x_per_column) {
            bail!("camera_x_per_column must be between -2 and 2");
        }
        if !(-2.0..=2.0).contains(&camera_y_per_workspace) {
            bail!("camera_y_per_workspace must be between -2 and 2");
        }
        if !(20.0..120.0).contains(&fov_degrees) {
            bail!("fov_degrees must be between 20 and 120");
        }
        if !(20.0..=fov_degrees).contains(&focused_fov_degrees) {
            bail!("focused_fov_degrees must be between 20 and fov_degrees");
        }
        Ok(OutputSettings {
            animation_ms,
            initial_camera_x,
            initial_camera_y,
            camera_x_per_column,
            camera_y_per_workspace,
            reverse_x,
            reverse_y,
            fov_degrees,
            focused_fov_degrees,
            fov_transform,
            background,
            layers,
            fit,
            tile,
        })
    }

    fn validate(&self) -> Result<()> {
        let _ = self.output("__validation__")?;
        for output in self.outputs.keys() {
            let _ = self.output(output)?;
        }
        Ok(())
    }

    fn resolve_image_paths(&mut self, base_dir: &Path) {
        if let Some(image) = self.general.image.as_mut() {
            *image = resolve_path(base_dir, image);
        }
        for layer in &mut self.layers {
            layer.image = resolve_path(base_dir, &layer.image);
        }
        for output in self.outputs.values_mut() {
            if let Some(image) = output.image.as_mut() {
                *image = resolve_path(base_dir, image);
            }
            if let Some(layers) = output.layers.as_mut() {
                for layer in layers {
                    layer.image = resolve_path(base_dir, &layer.image);
                }
            }
        }
    }
}

fn resolve_layer(layer: &LayerConfig, default_animation_ms: u64) -> Result<LayerSettings> {
    if layer.image.is_empty() {
        bail!("each [[layers]] entry requires an image path");
    }
    if !Path::new(&layer.image).is_file() {
        bail!("layer image does not exist: {}", layer.image);
    }
    if !(0.1..=100.0).contains(&layer.z) {
        bail!("layer z must be between 0.1 and 100");
    }
    let animation_ms = layer.animation_ms.unwrap_or(default_animation_ms);
    if animation_ms > 2_000 {
        bail!("layer animation_ms must be at most 2000");
    }
    Ok(LayerSettings {
        image: PathBuf::from(&layer.image),
        x: layer.x,
        y: layer.y,
        z: layer.z,
        animation_ms,
    })
}

pub fn config_label(explicit_path: Option<&Path>) -> String {
    config_path(explicit_path)
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "<built-in default>".into())
}

fn config_path(explicit_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = explicit_path {
        return Some(path.to_path_buf());
    }

    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    let path = base.join("scroll-wallpaper/config.toml");
    path.is_file().then_some(path)
}

fn resolve_path(base_dir: &Path, value: &str) -> String {
    let expanded = if let Some(rest) = value.strip_prefix("~/") {
        env::var_os("HOME")
            .map(|home| PathBuf::from(home).join(rest))
            .unwrap_or_else(|| PathBuf::from(value))
    } else {
        PathBuf::from(value)
    };

    let expanded = if expanded.is_absolute() {
        expanded
    } else {
        base_dir.join(expanded)
    };
    expanded.to_string_lossy().into_owned()
}

fn parse_color(value: &str) -> Result<[f64; 3]> {
    let hex = value
        .strip_prefix('#')
        .ok_or_else(|| anyhow::anyhow!("color must start with '#': {value}"))?;

    let expanded = match hex.len() {
        3 => hex.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 => hex.to_owned(),
        _ => bail!("color must use #RGB or #RRGGBB: {value}"),
    };

    let channel = |range| {
        u8::from_str_radix(&expanded[range], 16)
            .map(|v| f64::from(v) / 255.0)
            .with_context(|| format!("invalid color: {value}"))
    };

    Ok([channel(0..2)?, channel(2..4)?, channel(4..6)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_short_and_long_colors() {
        assert_eq!(parse_color("#000").unwrap(), [0.0, 0.0, 0.0]);
        assert_eq!(parse_color("#336699").unwrap(), [0.2, 0.4, 0.6]);
    }

    #[test]
    fn parses_per_output_overrides() {
        let config: Config = toml::from_str(
            r##"
            [general]
            animation_ms = 800
            initial_camera_x = -0.2
            initial_camera_y = 0.1
            camera_x_per_column = 0.07
            camera_y_per_workspace = 0.05
            reverse_x = true
            reverse_y = false
            fov_degrees = 72
            focused_fov_degrees = 60
            fov_transform = "linear"
            background = "#123456"

            [outputs."DP-2"]
            focused_fov_degrees = 58
            tile = false
            "##,
        )
        .unwrap();

        let output = config.output("DP-2").unwrap();
        assert_eq!(output.animation_ms, 800);
        assert_eq!(output.initial_camera_x, -0.2);
        assert_eq!(output.initial_camera_y, 0.1);
        assert_eq!(output.camera_x_per_column, 0.07);
        assert_eq!(output.camera_y_per_workspace, 0.05);
        assert!(output.reverse_x);
        assert!(!output.reverse_y);
        assert_eq!(output.fov_degrees, 72.0);
        assert_eq!(output.focused_fov_degrees, 58.0);
        assert_eq!(output.fov_transform, FovTransform::Linear);
        assert!(!output.tile);
    }

    #[test]
    fn parses_independent_parallax_layers() {
        let config: Config = toml::from_str(
            r##"
            [general]
            animation_ms = 800
            fov_degrees = 72
            focused_fov_degrees = 60

            [[layers]]
            image = "assets/star-layer.svg"
            x = 0.0
            y = 0.0
            z = 3.0

            [[layers]]
            image = "assets/mountain-layer.svg"
            x = 1.0
            y = -0.5
            z = 1.5
            animation_ms = 800
            "##,
        )
        .unwrap();

        let output = config.output("DP-2").unwrap();
        assert_eq!(output.layers.len(), 2);
        assert_eq!(output.layers[0].x, 0.0);
        assert_eq!(output.layers[0].y, 0.0);
        assert_eq!(output.layers[0].z, 3.0);
        assert_eq!(output.layers[0].animation_ms, 800);
        assert_eq!(output.layers[1].x, 1.0);
        assert_eq!(output.layers[1].y, -0.5);
        assert_eq!(output.layers[1].z, 1.5);
        assert_eq!(output.layers[1].animation_ms, 800);
    }
}
