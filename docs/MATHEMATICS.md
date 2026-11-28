# Mathematical Model

This document describes the projection and animation model used by
`scroll-wallpaper`.

The goal is to treat the wallpaper as a three-dimensional scene observed through
a Niri window. The camera is controlled by Niri state, while every image layer
keeps a fixed position in camera space.

## 1. Coordinates and notation

The viewport has logical width \(W\) and height \(H\).

A layer index is denoted by \(i\). Each layer has world coordinates

$$
L_i = (l_{x,i}, l_{y,i}, l_{z,i})
$$

where \(l_{z,i} > 0\). Smaller positive \(z\) values place the layer closer to
the camera. Layers are drawn from the largest \(z\) to the smallest \(z\), or
equivalently in configuration order from background to foreground.

The camera has position

$$
C = (C_x, C_y).
$$

The camera does not rotate. Niri column and workspace changes translate it
through the scene.

## 2. Camera position from Niri state

Let

- \(c\) be the active column index, starting at 1;
- \(w\) be the workspace index, starting at 1;
- \(x_0\) be `initial_camera_x`;
- \(y_0\) be `initial_camera_y`;
- \(a_x\) be `camera_x_per_column`;
- \(a_y\) be `camera_y_per_workspace`.

Direction signs are

$$
\sigma_x =
\begin{cases}
+1, & \texttt{reverse\_x} = \text{false}, \\
-1, & \texttt{reverse\_x} = \text{true},
\end{cases}
\qquad
\sigma_y =
\begin{cases}
+1, & \texttt{reverse\_y} = \text{false}, \\
-1, & \texttt{reverse\_y} = \text{true}.
\end{cases}
$$

The camera position is

$$
C_x = x_0 + (c - 1)a_x\sigma_x,
$$

$$
C_y = y_0 + (w - 1)a_y\sigma_y.
$$

Negative values of \(x_0\) bias the initial scene to the left.

## 3. Focus-dependent FOV

Let

$$
\phi_0 = \texttt{fov\_degrees}
$$

and

$$
\phi_f = \texttt{focused\_fov\_degrees}.
$$

The configuration requires

$$
20^\circ \le \phi_f \le \phi_0 < 120^\circ.
$$

A focused window uses the narrower FOV \(\phi_f\). An unfocused view uses
\(\phi_0\).

The FOV transition is interpolated over time with cubic ease-out. Let

$$
p = \operatorname{clamp}\left(\frac{t-t_0}{T}, 0, 1\right),
$$

where \(t_0\) is the transition start time and \(T\) is the duration. The eased
progress is

$$
e = 1 - (1-p)^3.
$$

The current FOV is

$$
\phi(t) = \phi_{\mathrm{from}} + (\phi_{\mathrm{to}} - \phi_{\mathrm{from}})e.
$$

This ease-out controls the FOV over time. It is separate from the spatial FOV
projection described below.

## 4. Linear and nonlinear FOV projection

The option `fov_transform` determines how the current FOV affects projected
screen size.

### Nonlinear perspective

The nonlinear mode uses the vertical perspective relationship

$$
s(\phi) =
\max\left(
1,
\frac{\tan(\phi_0/2)}{\tan(\phi/2)}
\right).
$$

When focus reduces the FOV, \(\phi < \phi_0\), so the tangent ratio is greater
than one. This is a true perspective FOV transform rather than a linear
multiplier.

### Linear approximation

The linear comparison mode uses

$$
s(\phi) =
\max\left(1, \frac{\phi_0}{\phi}\right).
$$

This approximation is useful for comparison and lower-cost experiments.

In both modes, \(s(\phi) \ge 1\) for the valid focus range, so focusing never
shrinks the scene below its neutral size.

## 5. Camera projection

For layer \(i\), define the projected horizontal and vertical camera offsets

$$
u_{x,i} = s(\phi)\frac{C_x-l_{x,i}}{l_{z,i}},
$$

$$
u_{y,i} = s(\phi)\frac{C_y-l_{y,i}}{l_{z,i}}.
$$

The division by \(l_z\) creates depth parallax. A layer with smaller \(z\)
responds more strongly to the same camera movement.

All layers use the same \(C_x\), \(C_y\), and \(\phi\). Their differing screen
motion comes from their three-dimensional coordinates rather than unrelated
per-layer pixel offsets.

## 6. Constant overscan

Let the source image dimensions for a layer be \(w_i\) and \(h_i\).

For `fit = "cover"`, the base scale needed to cover the viewport is

$$
k_{\mathrm{cover}} =
\max\left(\frac{W}{w_i}, \frac{H}{h_i}\right).
$$

A constant overscan factor is applied:

$$
\gamma = 1.18.
$$

The drawable image dimensions are therefore

$$
D_x = \gamma k_{\mathrm{cover}} w_i,
$$

$$
D_y = \gamma k_{\mathrm{cover}} h_i.
$$

Because \(\gamma > 1\), both dimensions are strictly larger than the viewport.

The extra margin on each side is

$$
M_x = \frac{D_x-W}{2},
$$

$$
M_y = \frac{D_y-H}{2}.
$$

For `stretch`, the dimensions are simply

$$
D_x = \gamma W, \qquad D_y = \gamma H.
$$

The no-edge guarantee assumes `cover` or `stretch`. `contain` intentionally
preserves the entire image and can leave empty space.

## 7. Bounded nonlinear translation

The projected camera offsets are converted to bounded screen translations using

$$
\delta_x = M_x \tanh(g u_x),
$$

$$
\delta_y = M_y \tanh(g u_y),
$$

where the configured nonlinear gain is

$$
g = 4.
$$

Since

$$
-1 < \tanh(x) < 1
$$

for every finite \(x\), the translation always satisfies

$$
-M_x < \delta_x < M_x,
$$

$$
-M_y < \delta_y < M_y.
$$

This is the anti-overflow step. It maps an unbounded camera movement into the
finite image margin created by overscan.

## 8. Image coverage proof

The centered image origin before translation is

$$
X_c = \frac{W-D_x}{2},
$$

$$
Y_c = \frac{H-D_y}{2}.
$$

After translation, the top-left position is

$$
X_0 = X_c + \delta_x,
$$

$$
Y_0 = Y_c + \delta_y.
$$

The image covers the viewport horizontally when

$$
X_0 \le 0
$$

and

$$
X_0+D_x \ge W.
$$

Substituting the bounds on \(\delta_x\):

$$
X_0
= \frac{W-D_x}{2} + \delta_x
< \frac{W-D_x}{2} + \frac{D_x-W}{2}
= 0.
$$

Similarly,

$$
X_0+D_x
> \frac{W-D_x}{2} - \frac{D_x-W}{2} + D_x
= W.
$$

The same argument applies vertically. Therefore no viewport edge can expose the
image boundary under the stated assumptions.

## 9. Layer position animation

Each layer animates between a previous translation \(\delta_{\mathrm{from}}\)
and a target translation \(\delta^*\).

Let

$$
q = \operatorname{clamp}\left(\frac{t-t_i}{T_i}, 0, 1\right),
$$

where \(T_i\) is that layer's `animation_ms`.

The cubic ease-out is

$$
e_i = 1-(1-q)^3,
$$

and the current translation is

$$
\delta_i(t)
= \delta_{\mathrm{from},i}
+ (\delta_i^* - \delta_{\mathrm{from},i})e_i.
$$

Both endpoints lie inside the safe interval \([-M_i,M_i]\), so every
intermediate position does too.

## 10. Worked example

Assume a \(1920 \times 1080\) viewport and the default camera settings:

$$
x_0 = -0.10, \qquad a_x = 0.11.
$$

Use a focused FOV of \(\phi=64^\circ\) and a base FOV of
\(\phi_0=70^\circ\). The nonlinear projection scale is

$$
s(64^\circ)
\approx \frac{\tan(35^\circ)}{\tan(32^\circ)}
\approx 1.1205.
$$

For a background layer at \(z=2\) and \(x=0\), the initial column \(c=1\)
gives

$$
u_x = 1.1205\frac{-0.10}{2}
\approx -0.0560.
$$

After applying the bounded nonlinear translation, the layer moves left by a
small amount proportional to \(M_x\), rather than by a full viewport.

Moving one column to the right gives

$$
C_x = -0.10 + 0.11 = 0.01.
$$

The camera offset becomes positive, so the scene moves right. A foreground
layer with \(z=1\) receives approximately twice the projected camera movement
of the background layer at \(z=2\), before the bounded mapping is applied.

## 11. Relationship to Niri

Niri supplies discrete active workspace and column state. The mathematical
model converts that state into a camera position. The ease-out transitions hide
the discrete event updates and approximate Niri's own scrolling motion.

The public Niri IPC interface does not provide an animated per-frame viewport
coordinate. Exact frame synchronization would require an additional compositor
event that reports the current scroll offset.
