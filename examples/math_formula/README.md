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
