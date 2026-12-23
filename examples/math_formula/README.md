# `examples/math_formula`

An interactive visual formula sheet and tested Rust reference for the essential
math behind curves, graphics, UI animation, and game trajectories — built with
zero third-party dependencies on top of `examples/gui/`.

## Running

```sh
cargo run --example math_formula          # launch the interactive gallery
cargo test --example math_formula         # run all formula unit tests
```

### Controls

- `LEFT` / `RIGHT` (or click the top tabs) — switch formula topic
- `1`–`4` (or click the mode row) — switch mode within the topic
- `UP` / `DOWN` — cycle the mode's option (knot spacing, segments, sweep, wavelength, decay, wave shape, easing curve)
- Drag the circular handles on the plot — explore formulas interactively
- Drag the bottom slider — scrub `t`, angle, phase, harmonics, or time
- `R` — reset the current page's handles
- `ESC` — quit

## Modules

| Tab | File | Essential Formulas Covered |
| --- | --- | --- |
| 1. Bézier | [`bezier_curve.rs`](bezier_curve.rs) | Quadratic (2nd-order) & cubic (3rd-order) Bézier curves, Bernstein basis polynomials, 1st/2nd derivatives, signed curvature, de Casteljau evaluation, curve splitting, degree elevation, chord-length arc-length table (`ArcLength`) |
| 2. Spline | [`spline_curve.rs`](spline_curve.rs) | Knot parameterization (uniform / centripetal / chordal), cubic Hermite segments, uniform & parameterized Catmull-Rom splines, natural cubic spline (tridiagonal Thomas solver), uniform cubic B-spline, Chaikin corner cutting |
| 3. Circle | [`circle_ellipse.rs`](circle_ellipse.rs) | Parametric circle & tilted ellipse, circular arc (length, chord, sector area), Ramanujan ellipse circumference, sagitta-bounded tessellation count, 3-point circumcircle, cubic Bézier arc (`kappa = 4/3 tan(theta/4)`), exact rational quadratic arc |
| 4. Wave | [`wave.rs`](wave.rs) | Traveling sine wave (`A sin(kx - wt + phi)`), wavenumber/period/phase speed, standing wave & nodes/antinodes, exponentially damped oscillation & Q-factor, Fourier series (square, sawtooth, triangle waves & Gibbs phenomenon) |
| 5. Easing | [`easing.rs`](easing.rs) | `lerp`, `inverse_lerp`, `remap`, `smoothstep`, `smootherstep`, and all 24 Robert Penner easing curves (`Linear`, `Smoothstep`, `Smootherstep`, `Sine`, `Quad`, `Cubic`, `Expo`, `Back`, `Elastic`, `Bounce` in `In` / `Out` / `InOut`) |
| 6. Trig | [`trigonometry.rs`](trigonometry.rs) | Degree/radian conversion, unit circle (`sin`, `cos`, `tan`, `sec`), Pythagorean identities, angle wrapping (`wrap_2pi`, `wrap_angle`), sum of sine & cosine (`a sin + b cos = r sin(th + phi)`), laws of cosines & sines, Heron's formula, circumradius |
| 7. Vector | [`vector2.rs`](vector2.rs) | 2-D `Vec2` arithmetic, length/distance, normalize, dot product, 2-D cross product (signed parallelogram area), perpendicular (`perp`), rotation, polar conversion, `lerp`, projection, reflection |
| 8. Geometry | [`geometry.rs`](geometry.rs) | Signed point-to-line distance, closest point on line & segment, parametric line-line & segment-segment intersection, circle-circle & circle-line intersection, barycentric coordinates, point-in-triangle test, shoelace polygon area |
| 9. 2D Mat | [`matrix2d.rs`](matrix2d.rs) | 2×2 linear matrices (`Mat2`: rotation, scale, shear, reflection, determinant, inverse) and 3×3 homogeneous affine matrices (`Mat3`: live `T * R * S` vs `R * T * S` step-by-step morph with warped coordinate grid & basis vectors) |
| 10. 3D View | [`matrix3d.rs`](matrix3d.rs) | 3-D vectors (`Vec3`, `Vec4`) and 4×4 matrices (`Mat4`: translation, scale, `Rx`/`Ry`/`Rz`, right-handed `LookAt`, Metal `[0, 1]` perspective & orthographic projection), rendered in an interactive mouse-drag 3-D viewport with painter's sort, backface culling, near-plane/viewport clipping, and Lambertian lighting |

[`main.rs`](main.rs) is the gallery shell: it defines the world-to-screen `Plot`,
clipped infinite-line helper (`through`), formula panel, tab/mode controls,
handle dragging, and slider scrubbing.

- All essential math formula modules in `examples/math_formula` are now organized, wired into the interactive gallery, documented, tested, and visually verified.

### What was added & updated

- **Gallery shell & shared helpers** — [main.rs](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/math_formula/main.rs)
  - Updated `Page` / `PAGES` so every module owns its per-mode `option`, `slider`, `points`, `used`, and `world` metadata, resetting `ui.opt` on mode changes and bounding option indexing safely.
  - Added Liang-Barsky clipped infinite-line drawing (`through`) and panel-width fitting inside `formula` so lines and labels never spill across the panel/plot boundary.
- **New geometry module** — [geometry.rs](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/math_formula/geometry.rs)
  - 4 interactive modes (`DISTANCE`, `INTERSECTION`, `CIRCLES`, `TRIANGLE`) covering signed point-to-line distance, closest point on line/segment, parametric line-line & segment-segment intersection, circle-circle & circle-line intersection, barycentric coordinates, point-in-triangle tests, and shoelace polygon area.
- **Module alignment & bug fixes across the other 7 formula modules**:
  - [bezier_curve.rs](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/math_formula/bezier_curve.rs): removed invalid `Copy` derive on `ArcLength`, fixed out-of-bounds `rows[4]` -> `rows[3]` in `casteljau_page`, fixed `quad` variable shadowing in `quad_page`, and corrected the `ArcLength::at` unit test expectation.
  - [spline_curve.rs](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/math_formula/spline_curve.rs): removed invalid `Copy` derive on `NaturalSpline`, fixed `knot_parameters(&[], ...)` returning a spurious knot (which panicked on empty `NaturalSpline`), and corrected the Chaikin, Hermite finite-difference, and equal-chord tangent tests.
  - [circle_ellipse.rs](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/math_formula/circle_ellipse.rs): fixed parentheses in Ramanujan's `ellipse_circumference`, imported `rad_to_deg`, adjusted `KAPPA` precision, and fixed the rotated-ellipse, cubic-arc error bound, and rational-arc monotonicity tests.
  - [wave.rs](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/math_formula/wave.rs): fixed phase-shift direction and triangle Fourier series harmonic tolerance in tests.
  - [easing.rs](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/math_formula/easing.rs): added per-family option slices (`IN_NAMES`, `OUT_NAMES`, `IN_OUT_NAMES`) so the help bar matches the active curve family, and fixed the `smoothstep` symmetry test.
  - [trigonometry.rs](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/math_formula/trigonometry.rs) & [vector2.rs](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/math_formula/vector2.rs): added per-mode metadata functions, clipped extended tangent/mirror lines with `through`, and fixed test imports.
- **Project integration & index**:
  - [Cargo.toml](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/Cargo.toml): added `[[example]]` entry for `math_formula` with `test = true` so `cargo test` runs all 58 formula unit tests alongside crate tests.
  - [README.md](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/math_formula/README.md): added a complete index of all 8 tabs, formulas, controls, and commands.

### Verification

- `cargo test --example math_formula` — **58 passed, 0 failed**
- `cargo clippy --example math_formula -- -D warnings` & `cargo clippy --all-features -- -D warnings` — **0 warnings**
- `cargo fmt --all -- --check` — **clean**
- `cargo check --example 001_hello_window` — verified auto-discovered examples remain unaffected
- Headless Metal PNG captures across all 8 tabs (48 frames) inspected — formulas fit cleanly inside the left panel, clipped lines terminate cleanly at plot borders, and all plots render cleanly.

Run interactively with:
```sh
cargo run --example math_formula
```

# matrix

- I added two new interactive tabs to `examples/math_formula`: **Tab 9 (`2D MAT`)** for live 2-D matrix transformations and **Tab 10 (`3D VIEW`)** for 4×4 3-D matrices and interactive 3-D graphics.

### 1. 2-D Matrices — [matrix2d.rs](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/math_formula/matrix2d.rs) (Tab 9: `2D MAT`)
Implements `Mat2` (2×2 linear) and `Mat3` (3×3 homogeneous affine) and visualizes every matrix via a **warped coordinate grid**, transformed **basis vectors `I` / `J`**, a shaded unit square (cyan/green when `det >= 0`, red when orientation flips), and an asymmetric **F-shape** against its identity ghost:
- **Mode 1 (`T * R * S`)**: Drag **`S (SCALE)`**, **`R (ANGLE)`**, and **`T (MOVE)`** live while the **`STAGE`** slider steps through **Scale → Rotate → Translate** one phase at a time with both the live `M(STAGE)` and final 3×3 matrices shown. Press `UP`/`DOWN` to toggle **`T * R * S`** vs **`R * T * S`** and watch non-commutativity directly.
- **Mode 2 (`ROTATION`)**: Pure `R(θ)` rotation matrix with live `cos`/`sin` entries, `ANGLE` slider, and a draggable point `P` tracing its circular orbit.
- **Mode 3 (`SCALE`)**: Drag `S (SX, SY)` across axes (or use `UP`/`DOWN` presets: `FREE HANDLE`, `UNIFORM`, `MIRROR X`, `MIRROR Y`) to watch area scaling and negative-determinant reflections morph from Identity.
- **Mode 4 (`BASIS / SHEAR`)**: Drag column vectors `I (COL 0)` and `J (COL 1)` freely (or cycle `SHEAR X`, `SHEAR Y`, `SINGULAR (DET=0)`) to see arbitrary 2×2 warps and space collapse.

### 2. 3-D Matrices & Interactive 3-D Viewport — [matrix3d.rs](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/math_formula/matrix3d.rs) (Tab 10: `3D VIEW`)
Implements `Vec3`, `Vec4`, and column-major `Mat4` (translation, scale, `Rx`/`Ry`/`Rz`, right-handed `LookAt`, and Metal `[0, 1]` perspective & orthographic projection) paired with a clipped 3-D renderer (near-plane clipping, Sutherland-Hodgman viewport clipping, backface culling, painter's depth sort, and directional Lambertian shading):
- **Drag anywhere inside the 3-D viewport to orbit the 3-D camera** (`R` resets the camera view).
- **Mode 1 (`MODEL T*R*S`)**: Step-by-step 3-D Scale → Rotate (`Rz * Ry * Rx`) → Translate with a ghost wireframe at the origin, live 4×4 `MODEL` matrix, and `UP`/`DOWN` mesh switching (`CUBE`, `TORUS`, `PYRAMID`, `PRISM`).
- **Mode 2 (`ROTATE X/Y/Z`)**: 3-D rotations around `Y`, `X`, `Z`, or `XYZ EULER` with 3-D RGB gimbal rings and live 4×4 rotation matrix.
- **Mode 3 (`PROJECTION`)**: 3-D corridor of identical cubes comparing **`PERSPECTIVE`** vs **`ORTHOGRAPHIC`** (`UP`/`DOWN`) with a live **`FOV`** slider and 4×4 projection matrix `P`.
- **Mode 4 (`3D SCENE MVP`)**: Full `P * V * M` multi-object 3-D scene (spinning torus, orbiting cube, and pyramid over a 3-D grid) with `SOLID + WIRE`, `SOLID`, and `WIREFRAME` styles (`UP`/`DOWN`).

### Also updated
- [main.rs](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/math_formula/main.rs): wired `matrix2d` (Tab 9) and `matrix3d` (Tab 10) into `PAGES`.
- [README.md](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/math_formula/README.md): documented both new tabs.

### Verification
- `cargo test --example math_formula` — **66 passed, 0 failed** (including 8 new `matrix2d` and `matrix3d` unit tests).
- `cargo clippy --example math_formula -- -D warnings` & `cargo fmt --all` — **clean**.
- Captured and inspected headless PNG screenshots across all 4 modes of both `2D MAT` and `3D VIEW`.

Launch the gallery with:
```sh
cargo run --example math_formula
```
Use `LEFT` / `RIGHT` (or click **`9 2D MAT`** / **`10 3D VIEW`** in the top tab bar) to jump straight to them.
