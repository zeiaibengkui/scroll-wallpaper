#import "@preview/cetz:0.3.4": canvas, draw

#set document(title: "scroll-wallpaper: 3D Camera and FOV Model")
#set page(
  paper: "a4",
  margin: (x: 2.2cm, y: 2.3cm),
  numbering: "1 / 1",
  header: align(right)[
    #text(size: 8pt, fill: luma(110))[scroll-wallpaper · mathematical model]
  ],
)
#set text(font: ("DejaVu Sans", "Noto Sans"), size: 10.5pt)
#set par(justify: true, leading: 0.62em)
#show heading.where(level: 1): set text(size: 19pt, weight: "bold")
#show heading.where(level: 2): set text(size: 13pt, weight: "bold")
#show heading.where(level: 1): it => block(above: 1.4em, below: 0.8em, it)
#show heading.where(level: 2): it => block(above: 1.2em, below: 0.55em, it)
#set math.equation(numbering: "(1)")

#align(center)[
  #text(size: 25pt, weight: "bold")[3D Camera and FOV Model]
  #v(0.35em)
  #text(size: 12pt, fill: luma(100))[Mathematical notes for `scroll-wallpaper`]
]

#v(1.2em)

#block(
  fill: luma(245),
  inset: 12pt,
  radius: 5pt,
  width: 100%,
)[
  *The window is a window.* Each Niri window is treated as a real window.
  The wallpaper is a three-dimensional scene outside it. Columns move the
  observer horizontally, workspaces move the observer vertically, and focus
  changes the camera's field of view.
]

= Coordinate system

The viewport has logical width $W$ and height $H$. A wallpaper layer $i$ has
position

$
  L_i = (l_(x,i), l_(y,i), l_(z,i)),
$ <eq:layer-position>

where $l_(z,i) > 0$. Smaller positive depth values are closer to the camera.

The camera is represented by

$
  C = (C_x, C_y).
$ <eq:camera-position>

The camera faces the positive $z$ direction and does not rotate.

= Camera motion from Niri

Let $c$ be the active column index and $w$ the workspace index, both starting at
one. Let

$
  x_0 & = "initial_camera_x",    & y_0 & = "initial_camera_y", \
  a_x & = "camera_x_per_column", & a_y & = "camera_y_per_workspace".
$

The direction signs are $sigma_x = -1$ when `reverse_x` is enabled and $+1$
otherwise. Likewise, $sigma_y = -1$ when `reverse_y` is enabled and $+1$
otherwise.

The camera position is

$
  C_x = x_0 + (c - 1) a_x sigma_x,
$ <eq:camera-x>

$
  C_y = y_0 + (w - 1) a_y sigma_y.
$ <eq:camera-y>

Negative $x_0$ biases the initial view to the left.

#figure(
  canvas({
    import draw: *

    let y-text = 3.7
    let zs = (1.2, 2.4, 3.6)
    let labels = ([near layer], [middle layer], [far layer])
    let colors = (rgb("#4c78a8"), rgb("#72a0c1"), rgb("#a0b8cc"))

    line((0, 0), (4.5, 0), stroke: 0.7pt + luma(140))
    circle((0.25, 0), radius: 0.14, fill: black)
    content((0.25, -0.35), [camera $C$])

    for k in range(3) {
      let z = zs.at(k)
      line((z, -0.8), (z, 2.8), stroke: 1.4pt + colors.at(k))
      content((z, y-text), labels.at(k))
      content((z, 3.05), text(size: 8pt, fill: luma(90))[ $z = #zs.at(k)$ ])
    }

    line((0.25, 1.7), (1.2, 1.7), stroke: 0.8pt)
    content((0.72, 1.95), text(size: 8pt)[camera motion])
  }),
  caption: [
    Top view. The camera observes several textured planes at increasing depth.
    A column or workspace update changes the camera position, not the layer
    positions.
  ],
) <fig:layers>

= Focus and field of view

Let the neutral and focused vertical FOVs be

$
  phi_0 & = "fov_degrees", & phi_f & = "focused_fov_degrees".
$

The valid range is

$
  20 degree <= phi_f <= phi_0 < 120 degree.
$

Focus narrows the FOV. When no monitored window is focused, the target angle is
$phi_0$; otherwise it is $phi_f$.

#figure(
  canvas({
    import draw: *

    let cam = (0, 0)
    let z = 4.2
    let h0 = 1.55
    let hf = 1.10

    line(cam, (z, h0), stroke: 1.2pt + rgb("#4c78a8"))
    line(cam, (z, -h0), stroke: 1.2pt + rgb("#4c78a8"))
    line(cam, (z, hf), stroke: 1.1pt + rgb("#e09f3e"))
    line(cam, (z, -hf), stroke: 1.1pt + rgb("#e09f3e"))
    line((z, -1.8), (z, 1.8), stroke: 0.8pt + luma(130))
    circle(cam, radius: 0.12, fill: black)

    content((0, -0.35), [camera])
    content((2.1, 1.35), text(fill: rgb("#4c78a8"))[$phi_0$])
    content((2.1, 0.72), text(fill: rgb("#e09f3e"))[$phi_f$])
    content((z, 1.95), text(size: 8pt)[image plane])
  }),
  caption: [
    The focused FOV $phi_f$ is narrower than the neutral FOV $phi_0$.
    Narrowing the FOV enlarges the projected scene and amplifies camera motion.
  ],
) <fig:fov>

= FOV projection

The option `fov_transform` controls how FOV maps to projected scale.

== True nonlinear perspective

The nonlinear mode uses the physical tangent ratio

$
  s(phi) =
  max(1, (tan(phi_0 / 2)) / (tan(phi / 2))).
$ <eq:fov-nonlinear>

Because $phi_f <= phi_0$, focus produces $s(phi) >= 1$. Thus focusing can
enlarge the scene but cannot shrink it below the neutral size.

== Linear approximation

The comparison mode uses

$
  s(phi) = max(1, phi_0 / phi).
$ <eq:fov-linear>

This is an approximation to <eq:fov-nonlinear>, not a different time curve.

= Projected camera offset

For layer $i$, define

$
  u_(x,i) = s(phi) (C_x - l_(x,i)) / l_(z,i),
$ <eq:ux>

$
  u_(y,i) = s(phi) (C_y - l_(y,i)) / l_(z,i).
$ <eq:uy>

The term $1 slash l_z$ creates depth parallax. A near layer has a smaller
$l_z$ and responds more strongly to the same camera movement.

All layers use the same $C_x$, $C_y$, and $phi$. Their different motion comes
from their three-dimensional coordinates.

= Overscan

Let the source image dimensions be $w_i$ and $h_i$. For `fit = "cover"`, the
scale needed to cover the viewport is

$
  k_"cover" = max(W / w_i, H / h_i).
$ <eq:cover>

A constant overscan factor

$
  gamma = 1.18
$ <eq:overscan>

is applied:

$
  D_x = gamma k_"cover" w_i,
$

$
  D_y = gamma k_"cover" h_i.
$

For `stretch`, the dimensions become

$
  D_x = gamma W, quad D_y = gamma H.
$

The unused margin on each side is

$
  M_x = (D_x - W) / 2,
$ <eq:mx>

$
  M_y = (D_y - H) / 2.
$ <eq:my>

Because $gamma > 1$, both margins are positive for `cover`.

#figure(
  canvas({
    import draw: *

    let viewport = ((-2, -1.25), (2, 1.25))
    let image = ((-2.42, -1.62), (2.42, 1.62))

    rect(image.at(0), image.at(1), stroke: 1.4pt + rgb("#4c78a8"), fill: rgb("#e8eef5"))
    rect(viewport.at(0), viewport.at(1), stroke: 1.2pt + black)

    line((-2.42, 0), (-2, 0), stroke: 0.7pt + rgb("#d1495b"))
    line((2, 0), (2.42, 0), stroke: 0.7pt + rgb("#d1495b"))
    line((0, -1.62), (0, -1.25), stroke: 0.7pt + rgb("#d1495b"))
    line((0, 1.25), (0, 1.62), stroke: 0.7pt + rgb("#d1495b"))

    content((0, 1.38), text(fill: rgb("#4c78a8"))[image])
    content((0, 0), [viewport])
    content((-2.2, 0.2), text(size: 8pt, fill: rgb("#d1495b"))[$M_x$])
    content((0.22, -1.44), text(size: 8pt, fill: rgb("#d1495b"))[$M_y$])
  }),
  caption: [
    The image is enlarged by a constant overscan factor. The red regions are the
    safe horizontal and vertical translation margins.
  ],
) <fig:overscan>

= Bounded nonlinear translation

Projected offsets become bounded screen translations through

$
  delta_x = M_x tanh(g u_x),
$ <eq:dx>

$
  delta_y = M_y tanh(g u_y),
$ <eq:dy>

where

$
  g = 4.
$

Since

$
  -1 < tanh(x) < 1
$

for every finite $x$,

$
  -M_x < delta_x < M_x,
$

$
  -M_y < delta_y < M_y.
$

This is the anti-overflow step. It maps unbounded camera movement into a finite
overscan margin.

= No-edge proof

The centered image origin is

$
  X_c = (W - D_x) / 2,
$

$
  Y_c = (H - D_y) / 2.
$

After translation,

$
  X_0 = X_c + delta_x,
$

$
  Y_0 = Y_c + delta_y.
$

Horizontal coverage requires

$
  X_0 <= 0 quad "and" quad X_0 + D_x >= W.
$

Using the bound on $delta_x$:

$
  X_0
  = (W - D_x) / 2 + delta_x
  < (W - D_x) / 2 + (D_x - W) / 2
  = 0.
$

Likewise,

$
  X_0 + D_x
  > (W - D_x) / 2 - (D_x - W) / 2 + D_x
  = W.
$

The vertical proof is identical. Therefore no image edge can enter the viewport
when `fit = "cover"` and the stated bounds hold.

= Temporal animation

For a layer, let $t_i$ be the start time and $T_i$ the duration. Define

$
  q = "clamp"((t - t_i) / T_i, 0, 1).
$

FOV and layer positions use cubic ease-out:

$
  e = 1 - (1 - q)^3.
$ <eq:ease-out>

FOV interpolation is

$
  phi(t) = phi_"from" + (phi_"to" - phi_"from") e.
$ <eq:fov-time>

Layer translation interpolation is

$
  delta_i(t)
  = delta_(i,"from")
  + (delta_i^* - delta_(i,"from")) e.
$ <eq:position-time>

Both animation endpoints lie inside the safe translation interval, and linear
interpolation between them cannot leave that interval.

#figure(
  canvas({
    import draw: *

    let ox = 0
    let oy = 0
    let sx = 4.2
    let sy = 2.5

    line((ox, oy), (ox + sx, oy), stroke: 0.7pt)
    line((ox, oy), (ox, oy + sy), stroke: 0.7pt)

    for k in range(6) {
      let p = k / 5
      line(
        (ox + p * sx, oy - 0.05),
        (ox + p * sx, oy + 0.05),
        stroke: 0.5pt,
      )
    }

    let linear = ()
    let ease = ()
    for k in range(41) {
      let p = k / 40
      linear.push((ox + p * sx, oy + p * sy))
      ease.push((ox + p * sx, oy + (1 - calc.pow(1 - p, 3)) * sy))
    }

    line(..linear, stroke: 0.9pt + luma(150))
    line(..ease, stroke: 1.4pt + rgb("#4c78a8"))

    content((ox + sx / 2, -0.30), [progress $q$])
    content((ox, oy + sy + 0.18), [value $e$])
    content((ox + 0.65, oy + 1.5), text(size: 8pt, fill: luma(120))[linear])
    content((ox + 2.1, oy + 2.23), text(size: 8pt, fill: rgb("#4c78a8"))[ease-out])
  }),
  caption: [
    Cubic ease-out $e = 1 - (1-q)^3$ compared with linear interpolation.
  ],
) <fig:ease>

= Worked example

Use a $1920 times 1080$ viewport and the default camera controls:

$
  x_0 = -0.10, quad a_x = 0.11.
$

With $phi = 64 degree$ and $phi_0 = 70 degree$, the nonlinear projection
scale is

$
  s(64 degree)
  = (tan(35 degree)) / (tan(32 degree))
  approx 1.1205.
$

For a layer at $z = 2$ and $x = 0$, the initial camera offset is

$
  u_x = 1.1205 dot (-0.10 / 2)
  approx -0.0560.
$

After the bounded mapping, the scene shifts left by a fraction of the available
margin. One column to the right gives

$
  C_x = -0.10 + 0.11 = 0.01,
$

so the projected offset becomes positive and the scene moves right.

A foreground layer at $z = 1$ receives approximately twice the projected camera
movement of a background layer at $z = 2$, before the bounded mapping is
applied.

= Relationship to Niri IPC

Niri exposes discrete workspace and column state. This model converts that state
into a camera position and eases the result over time. The public Niri IPC does
not expose an animated per-frame viewport coordinate; exact frame
synchronization would require a compositor-side extension.
