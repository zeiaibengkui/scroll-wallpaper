# scroll-wallpaper

A GTK 4 wallpaper daemon for [Niri] that turns the wallpaper into a
three-dimensional scene. Horizontal column changes and vertical workspace
changes move a virtual camera; focusing a window changes the camera FOV.

The project uses one `wlr-layer-shell` background surface per monitor. The
layer surfaces stay fixed to their outputs while their contents are rendered
from Niri's workspace and column state.

## Why "window" means two things

The word **window** is intentional. Each Niri window is treated like a real
window: the wallpaper is the three-dimensional view outside it.

Imagine walking past a physical window. The scenery outside does not behave like
a flat image tied to the frame. The observer's position changes, the view angle
changes, and nearby objects move differently from distant ones.

This project applies the same idea:

- A Niri column change moves the camera horizontally.
- A workspace change moves the camera vertically.
- Focusing a window changes the camera FOV.
- Every wallpaper layer is projected from the same camera through the same
  perspective.

See the [Typst mathematical model](docs/math.typ), which includes camera, FOV,
overscan, and easing figures. A Markdown version is also available at
[docs/MATHEMATICS.md](docs/MATHEMATICS.md).

## Requirements

- Niri 26.04 or newer
- A Wayland compositor implementing `wlr-layer-shell`
- GTK 4
- `gtk4-layer-shell`
- Rust and Cargo

On Arch Linux:

```sh
sudo pacman -S --needed base-devel rust gtk4 gtk4-layer-shell
```

## Build and install

Build the optimized binary:

```sh
cargo build --release
```

The binary is created at:

```text
target/release/scroll-wallpaper
```

Optionally install it into your user PATH:

```sh
install -Dm755 target/release/scroll-wallpaper \
  ~/.local/bin/scroll-wallpaper
```

## Quick start

The program must run inside a Niri session so these variables are available:

```text
NIRI_SOCKET
WAYLAND_DISPLAY
XDG_RUNTIME_DIR
```

Create a configuration file:

```sh
mkdir -p ~/.config/scroll-wallpaper
cp config.example.toml ~/.config/scroll-wallpaper/config.toml
```

Edit the image paths, then start the daemon:

```sh
cargo run --release
```

The program automatically loads:

```text
~/.config/scroll-wallpaper/config.toml
```

You can also pass another file:

```sh
scroll-wallpaper --config /path/to/config.toml
```

Changes are read only at startup. Restart the daemon after editing the
configuration.

## Basic configuration

Here is a compact two-layer example:

```toml
[general]
animation_ms = 800

# Negative X starts with the scene shifted left.
initial_camera_x = -0.10
initial_camera_y = 0.0

# Smaller values produce a smaller camera movement.
camera_x_per_column = 0.11
camera_y_per_workspace = 0.10

# Focus narrows the FOV, which moves the observer's viewpoint inward.
fov_degrees = 70
focused_fov_degrees = 64
fov_transform = "nonlinear"

background = "#000000"
fit = "cover"
tile = false

# Back layer. Larger positive z moves more slowly.
[[layers]]
image = "~/Pictures/Wallpapers/scene/background.png"
x = 0.0
y = 0.0
z = 2.0
animation_ms = 800

# Front layer. Smaller positive z moves faster.
[[layers]]
image = "~/Pictures/Wallpapers/scene/foreground.png"
x = 0.0
y = 0.0
z = 1.0
animation_ms = 800
```

Layers are drawn in file order. The first layer is the background and the last
layer is the foreground. PNG alpha is preserved, so foreground layers may have
transparent backgrounds.

Relative image paths are resolved relative to the configuration file. A leading
`~/` expands to the current user's home directory.

## Camera settings

| Setting | Meaning | Default |
| --- | --- | --- |
| `initial_camera_x` | Initial horizontal camera position. Negative values bias the scene left. | `-0.10` |
| `initial_camera_y` | Initial vertical camera position. | `0.0` |
| `camera_x_per_column` | Camera movement per Niri column. | `0.11` |
| `camera_y_per_workspace` | Camera movement per workspace. | `0.10` |
| `reverse_x` | Invert horizontal camera movement direction. | `true` |
| `reverse_y` | Invert vertical camera movement direction. | `true` |
| `fov_degrees` | FOV when no monitored window is focused. | `70` |
| `focused_fov_degrees` | FOV while a window is focused. Must not exceed `fov_degrees`. | `64` |
| `fov_transform` | `nonlinear` for true `tan(fov/2)` perspective, or `linear` as an approximation. | `nonlinear` |
| `animation_ms` | Default movement and FOV transition duration. | `800` |

## Rendering settings

| Setting | Values | Notes |
| --- | --- | --- |
| `background` | `#RGB` or `#RRGGBB` | Visible through transparent image areas. |
| `fit` | `cover`, `contain`, `stretch` | Use `cover` for the strongest no-edge guarantee. |
| `tile` | `true`, `false` | Repeats fitted layers instead of drawing one centered copy. |
| `image` | Image path | Legacy single-image option. `[[layers]]` takes precedence. |

Supported image formats depend on the installed GDK Pixbuf loaders. PNG, JPEG,
WebP, and SVG are normally available on Arch Linux.

## Layer coordinates

Every layer has a three-dimensional position:

```toml
[[layers]]
image = "path/to/image.png"
x = 0.0
y = 0.0
z = 2.0
animation_ms = 800
```

- `x` and `y` are world-space offsets.
- `z` is depth from the camera and must be greater than `0.1`.
- Smaller `z` values produce stronger movement and parallax.
- `animation_ms` may override the global duration for that layer.

Use separate transparent PNG/SVG layers to build depth. For example, a sky at
`z = 3.0`, distant mountains at `z = 2.0`, and foreground characters at
`z = 1.0`.

## Per-output overrides

Find output connector names with:

```sh
niri msg outputs
```

Then override settings for a specific monitor:

```toml
[outputs."DP-2"]
initial_camera_x = -0.15
camera_x_per_column = 0.08
focused_fov_degrees = 66
fit = "cover"

[[outputs."DP-2".layers]]
image = "~/Pictures/Wallpapers/shi_cha/bg.png"
x = 0.0
y = 0.0
z = 2.0

[[outputs."DP-2".layers]]
image = "~/Pictures/Wallpapers/shi_cha/renwu-transparent.png"
x = 0.0
y = 0.0
z = 1.0
```

Output overrides take precedence over the global `[general]` and `[[layers]]`
values.

## Keep the layer fixed to the output

Add this to your Niri configuration so the wallpaper surface remains in the
output backdrop while Niri scrolls its workspace view:

```kdl
layer-rule {
    match namespace="^scroll-wallpaper$"
    place-within-backdrop true
}
```

The layer surface stays fixed to the monitor. The three-dimensional scene
inside it is still updated from Niri column and workspace events.

The GTK namespace used by this daemon is:

```text
scroll-wallpaper
```

## Transparent observation windows

To inspect camera movement through normal Niri windows:

```sh
scroll-wallpaper --observe
```

This creates four regular transparent windows while keeping the wallpaper on
the background layer. The windows participate in Niri's scrolling layout.

Choose a custom count and opacity:

```sh
scroll-wallpaper --observe 6 --observer-opacity 0.18
```

Allowed values:

- Window count: `1` to `16`
- Opacity: `0.02` to `1.0`

## Run automatically with systemd

Install the binary into `~/.local/bin`, then run it as a user service:

```sh
install -Dm644 systemd/scroll-wallpaper.service \
  ~/.config/systemd/user/scroll-wallpaper.service
systemctl --user daemon-reload
systemctl --user enable --now scroll-wallpaper.service
```

Check its status:

```sh
systemctl --user status scroll-wallpaper.service
journalctl --user -u scroll-wallpaper.service -f
```

## Troubleshooting

### No wallpaper appears

Run inside Niri and inspect the layer surface:

```sh
niri msg layers
```

Look for:

```text
Namespace: "scroll-wallpaper"
```

An existing wallpaper daemon may also occupy the same background layer. Stop
or reconfigure the other wallpaper service if it covers this layer.

### The configuration does not change

The daemon does not hot-reload its configuration. Restart it after editing the
file.

### An image fails to load

The startup error reports the missing path. Check absolute paths and `~/`
expansion. Missing layer images are configuration errors rather than silent
fallbacks.

### Black edges appear

Use `fit = "cover"`. The no-edge bound assumes cover fitting, an overscan factor
of `1.18`, a positive layer depth, and `focused_fov_degrees <= fov_degrees`.
`contain` intentionally preserves the whole image and can leave empty areas.

### Movement is too subtle or too strong

Adjust:

```toml
initial_camera_x = -0.10
initial_camera_y = 0.0
camera_x_per_column = 0.11
camera_y_per_workspace = 0.10
```

Smaller movement values reduce the camera travel. A more negative
`initial_camera_x` starts farther left.

Window and scene movement use the same signed camera axis. If your preferred
Niri direction is visually opposite, set one axis without changing the layers:

```toml
reverse_x = true
reverse_y = true
```

### FOV change is too strong

Adjust the two FOV endpoints:

```toml
fov_degrees = 70
focused_fov_degrees = 67
```

The difference between them controls the FOV amplitude.

## Development

```sh
cargo fmt --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

Render the Typst mathematical document, including its figures:

```sh
typst compile docs/math.typ docs/math.pdf
```

The source is organized into:

- `src/config.rs`: TOML parsing and validation
- `src/niri.rs`: Niri IPC state and event stream
- `src/surface.rs`: GTK layer surfaces, 3D projection, rendering, and animation
- `src/main.rs`: CLI and GTK application lifecycle

## Known limitation

Niri's public IPC exposes discrete column and workspace state but not the
compositor's animated per-frame viewport position. This daemon approximates the
transition using Niri state changes and the configured ease-out animation.
Frame-perfect synchronization would require a compositor-side IPC extension.

## License

MIT. See [LICENSE](LICENSE).

[Niri]: https://niri-wm.github.io/niri/
