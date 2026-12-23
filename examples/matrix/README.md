# 회전변환행렬(Rotation_matrix)

- https://ko.wikipedia.org/wiki/%ED%9A%8C%EC%A0%84%EB%B3%80%ED%99%98%ED%96%89%EB%A0%AC
- 영문
  - https://en.wikipedia.org/wiki/Rotation_matrix

# matrix 연습(google gemini AI)
- https://share.google/aimode/gvNKMhQPWl6m3ANsk

# `examples/matrix`

Standalone interactive **2-D Linear Transformation Explorer**: explore how
different 2×2 matrix entries (`a11`, `a12`, `a21`, `a22`) warp the coordinate
grid and basis vectors in real time.

## Running

```sh
cargo run --example matrix
cargo test --example matrix
```

## Features

- **`TRANSFORMATION` dropdown menu** with 7 presets:
  1. **Horizontal shear** (`[1, 1; 0, 1]`)
  2. **Rotation 45°** (`[0.71, -0.71; 0.71, 0.71]`)
  3. **Anisotropic scale** (`[1.8, 0; 0, 0.6]`)
  4. **Reflection (y=x)** (`[0, 1; 1, 0]`)
  5. **Squeeze mapping** (`[2, 0; 0, 0.5]`)
  6. **Projection (x-axis)** (`[1, 0; 0, 0]`)
  7. **Custom matrix**
- **Direct entry editing for `a11`, `a12`, `a21`, and `a22`**:
  - Dedicated sliders and `-` / `+` step buttons (`-2.50` to `+2.50`)
  - Click any cell in the bracketed `A = [ a11 a12 ; a21 a22 ]` box to type a numeric value directly (`ENTER` to apply)
  - Drag the basis vectors **`i-hat`** (red) and **`j-hat`** (green) directly on the coordinate grid
- **Clockwise (`CW`) & Counter-Clockwise (`CCW`) rotation toggle**:
  - Upper-left **Rotation Matrix Formula Card** displays both symbolic matrices side by side (`CCW: [cos, -sin; sin, cos]` and `CW: [cos, sin; -sin, cos]`) with clickable `CCW (+)` / `CW (-)` controls (`C` shortcut) and a directional sweep arc on the grid
- **Real-time morphing (`T`)**: selecting any preset smoothly animates from Identity (`T = 0`) to Matrix `A` (`T = 1`); drag the `T` slider or press `SPACE` to replay anytime
- **Live readout**: determinant `det(A)`, orientation / collapse status, trace, `i-hat`, `j-hat`, and an optional draggable vector `v -> A*v`

# matirx
- I created the standalone **`examples/matrix`** application (*Linear Transformation Explorer*) so it runs completely separately from `examples/math_formula`:

### Files added & updated
- [main.rs](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/matrix/main.rs): Standalone Metal GUI app implementing:
  - **`TRANSFORMATION` dropdown menu** — clicking it opens the 7-option selector:
    1. **Horizontal shear** (`[1.0, 1.0; 0.0, 1.0]`)
    2. **Rotation 45°** (`[0.71, -0.71; 0.71, 0.71]`)
    3. **Anisotropic scale** (`[1.8, 0.0; 0.0, 0.6]`)
    4. **Reflection (y=x)** (`[0.0, 1.0; 1.0, 0.0]`)
    5. **Squeeze mapping** (`[2.0, 0.0; 0.0, 0.5]`)
    6. **Projection (x-axis)** (`[1.0, 0.0; 0.0, 0.0]`)
    7. **Custom matrix**
  - **Live `A = [ a11  a12 ; a21  a22 ]` controls** right below the dropdown:
    - Click any of the 4 cells in the bracketed matrix box to type a numeric value directly (`ENTER` to apply)
    - Adjust **`a11`**, **`a12`**, **`a21`**, **`a22`** via color-coded sliders (`-2.50..+2.50`) and `-` / `+` (`0.10`) step buttons
    - Drag **`i-hat`** (red, `(a11, a21)`), **`j-hat`** (green, `(a12, a22)`), or the sample vector **`v`** (gold) directly on the grid
  - **Real-time grid & basis warping**: smooth **`MORPH T`** animation (`0 = Identity -> 1 = Matrix A`) when picking presets, plus `ANIMATE` (`SPACE`), `IDENTITY` (`R`), `VEC V: ON/OFF`, and live `det(A)`, `trace(A)`, and orientation/singularity status.
- [math.rs](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/matrix/math.rs): `Vec2`, `Mat2` (`a11, a12, a21, a22`), all 7 `PRESETS`, Liang-Barsky & Sutherland-Hodgman viewport clippers, and unit tests.
- [README.md](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/examples/matrix/README.md) & [Cargo.toml](file:///Users/gy/my_projects/Rust_lang/metal-cpp-rs/Cargo.toml): registered `[[example]] name = "matrix"` with `test = true`.

### Verification
- `cargo test --example matrix` — **3 passed, 0 failed** (and `math_formula`: 66 passed)
- `cargo clippy --example matrix -- -D warnings` & `cargo fmt --all -- --check` — **clean**
- Verified visually via headless PNG captures: dropdown open/close, clicking `Reflection (y=x)` directly from the menu, and real-time warping for `Horizontal shear`, `Reflection (y=x)`, `Projection (x-axis)`, and `Rotation 45°`.

### Run
```sh
cargo run --example matrix
```
