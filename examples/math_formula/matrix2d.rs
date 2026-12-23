//! 2-D transformation matrices — rotation, scale, shear, reflection, and
//! 3x3 homogeneous translation, visualized as how the basis vectors and the
//! coordinate grid deform in real time.
//!
//! ```text
//! linear (2x2)     M = | A  B |     col 0 = I = (A, C)  where (1, 0) lands
//!                      | C  D |     col 1 = J = (B, D)  where (0, 1) lands
//!                  M (X, Y) = X * I + Y * J = (A X + B Y,  C X + D Y)
//!                  DET(M) = A D - B C = I X J    (signed area factor; < 0 flips)
//!
//! rotation         R(TH) = | COS TH  -SIN TH |     DET = 1,  R^-1 = R^T
//!                          | SIN TH   COS TH |
//! scale            S(SX, SY) = | SX  0  |          DET = SX * SY
//!                              |  0  SY |
//! shear            SH(KX, KY) = |  1  KX |         DET = 1 - KX * KY
//!                               | KY   1 |
//!
//! affine (3x3)     homogeneous point (X, Y, 1) lets translation be a matrix:
//!                  | A  B  TX |   | X |   | A X + B Y + TX |
//!                  | C  D  TY | * | Y | = | C X + D Y + TY |
//!                  | 0  0   1 |   | 1 |   |       1        |
//!
//! composition      M = T * R * S   applies RIGHT TO LEFT:
//!                  first SCALE, then ROTATE around origin, then TRANSLATE.
//!                  T * R != R * T  (matrix multiplication is not commutative).
//! ```

use std::f32::consts::TAU;

use crate::{
    AXIS, DIM, INK, Plot, Ui, arrow, dot, formula, grid,
    gui::{Color, Frame},
    handle, polyline, seg, sweep,
    trigonometry::rad_to_deg,
    vector2::Vec2,
};

/// Composition order options for Mode 0.
pub const ORDERS: [&str; 2] = ["T * R * S", "R * T * S"];

/// Rotation direction options for Mode 1.
pub const DIRECTIONS: [&str; 2] = ["CCW (+TH)", "CW (-TH)"];

/// Scale presets for Mode 2.
pub const SCALE_PRESETS: [&str; 4] = ["FREE HANDLE", "UNIFORM", "MIRROR X", "MIRROR Y"];

/// Basis presets for Mode 3.
pub const BASIS_PRESETS: [&str; 4] = ["FREE BASIS", "SHEAR X", "SHEAR Y", "SINGULAR (DET=0)"];

/// Faint color for the warped coordinate grid.
const WARP_GRID: Color = Color::rgb(0.14, 0.25, 0.34);

/// Shaded unit square fill when orientation is preserved (`det >= 0`).
const POS_FILL: Color = Color::rgb(0.10, 0.24, 0.28);

/// Shaded unit square fill when orientation is flipped (`det < 0`).
const NEG_FILL: Color = Color::rgb(0.32, 0.12, 0.16);

/// Ghost shape fill at the original identity pose.
const GHOST: Color = Color::rgb(0.24, 0.26, 0.34);

/// Asymmetric "F" polygon in local `[0, 1]^2` so rotation, scale, and
/// reflection flips are unmistakable at a glance.
const SHAPE_F: [Vec2; 10] = [
    Vec2::new(0.15, 0.10),
    Vec2::new(0.35, 0.10),
    Vec2::new(0.35, 0.45),
    Vec2::new(0.70, 0.45),
    Vec2::new(0.70, 0.62),
    Vec2::new(0.35, 0.62),
    Vec2::new(0.35, 0.78),
    Vec2::new(0.85, 0.78),
    Vec2::new(0.85, 0.95),
    Vec2::new(0.15, 0.95),
];

/// A 2x2 linear matrix stored by its two column vectors:
/// `col0 = (a, c)` (where `(1, 0)` lands) and `col1 = (b, d)` (where `(0, 1)` lands).
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Mat2 {
    /// Image of `(1, 0)`.
    pub i: Vec2,
    /// Image of `(0, 1)`.
    pub j: Vec2,
}

impl Mat2 {
    /// The identity matrix `[[1, 0], [0, 1]]`.
    pub const IDENTITY: Mat2 = Mat2 {
        i: Vec2::new(1.0, 0.0),
        j: Vec2::new(0.0, 1.0),
    };

    /// Construct from column vectors `i` and `j`.
    pub const fn from_cols(i: Vec2, j: Vec2) -> Mat2 {
        Mat2 { i, j }
    }

    /// Counter-clockwise rotation by `angle` radians.
    pub fn rotation(angle: f32) -> Mat2 {
        let (s, c) = angle.sin_cos();
        Mat2::from_cols(Vec2::new(c, s), Vec2::new(-s, c))
    }

    /// Non-uniform scale `(sx, sy)`.
    pub const fn scale(sx: f32, sy: f32) -> Mat2 {
        Mat2::from_cols(Vec2::new(sx, 0.0), Vec2::new(0.0, sy))
    }

    /// Horizontal/vertical shear `(kx, ky)`.
    pub const fn shear(kx: f32, ky: f32) -> Mat2 {
        Mat2::from_cols(Vec2::new(1.0, ky), Vec2::new(kx, 1.0))
    }

    /// Transform a vector: `x * i + y * j`.
    pub fn mul_vec2(self, v: Vec2) -> Vec2 {
        self.i * v.x + self.j * v.y
    }

    /// Matrix multiplication `self * rhs`.
    pub fn mul_mat2(self, rhs: Mat2) -> Mat2 {
        Mat2::from_cols(self.mul_vec2(rhs.i), self.mul_vec2(rhs.j))
    }

    /// Determinant `i.x * j.y - i.y * j.x = i.cross(j)`.
    pub fn determinant(self) -> f32 {
        self.i.cross(self.j)
    }

    /// Matrix inverse (`None` when singular, `|det| < 1e-7`).
    pub fn inverse(self) -> Option<Mat2> {
        let det = self.determinant();
        if det.abs() < 1e-7 {
            return None;
        }
        let inv = 1.0 / det;
        Some(Mat2::from_cols(
            Vec2::new(self.j.y * inv, -self.i.y * inv),
            Vec2::new(-self.j.x * inv, self.i.x * inv),
        ))
    }

    /// Component-wise linear blend from `self` to `other`.
    pub fn lerp(self, other: Mat2, t: f32) -> Mat2 {
        Mat2::from_cols(self.i.lerp(other.i, t), self.j.lerp(other.j, t))
    }
}

/// A 3x3 homogeneous 2-D affine matrix `[ i | j | t ]` with bottom row `[0, 0, 1]`.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Mat3 {
    /// Linear 2x2 part (columns 0 and 1).
    pub linear: Mat2,
    /// Translation column `(tx, ty)`.
    pub translate: Vec2,
}

impl Mat3 {
    /// The 3x3 identity matrix.
    pub const IDENTITY: Mat3 = Mat3 {
        linear: Mat2::IDENTITY,
        translate: Vec2::ZERO,
    };

    /// Pure translation by `t`.
    pub const fn translation(t: Vec2) -> Mat3 {
        Mat3 {
            linear: Mat2::IDENTITY,
            translate: t,
        }
    }

    /// Pure rotation by `angle` radians about the origin.
    pub fn rotation(angle: f32) -> Mat3 {
        Mat3 {
            linear: Mat2::rotation(angle),
            translate: Vec2::ZERO,
        }
    }

    /// Pure scale by `(sx, sy)` about the origin.
    pub const fn scale(sx: f32, sy: f32) -> Mat3 {
        Mat3 {
            linear: Mat2::scale(sx, sy),
            translate: Vec2::ZERO,
        }
    }

    /// Promote a 2x2 linear matrix to a 3x3 affine matrix with zero translation.
    pub const fn from_mat2(linear: Mat2) -> Mat3 {
        Mat3 {
            linear,
            translate: Vec2::ZERO,
        }
    }

    /// Transform a 2-D point `(x, y, 1)`.
    pub fn transform_point(self, p: Vec2) -> Vec2 {
        self.linear.mul_vec2(p) + self.translate
    }

    /// Compose two affine transforms: `self * rhs` (applies `rhs` first, then `self`).
    pub fn mul_mat3(self, rhs: Mat3) -> Mat3 {
        Mat3 {
            linear: self.linear.mul_mat2(rhs.linear),
            translate: self.linear.mul_vec2(rhs.translate) + self.translate,
        }
    }

    /// Determinant of the affine matrix (equals `det(linear)`).
    pub fn determinant(self) -> f32 {
        self.linear.determinant()
    }

    /// Affine inverse (`None` if the linear part is singular).
    pub fn inverse(self) -> Option<Mat3> {
        let inv_lin = self.linear.inverse()?;
        Some(Mat3 {
            linear: inv_lin,
            translate: -inv_lin.mul_vec2(self.translate),
        })
    }
}

/// UP / DOWN options per mode.
pub fn option(mode: usize) -> Option<(&'static str, &'static [&'static str])> {
    match mode {
        0 => Some(("ORDER", &ORDERS)),
        1 => Some(("DIRECTION", &DIRECTIONS)),
        2 => Some(("PRESET", &SCALE_PRESETS)),
        3 => Some(("PRESET", &BASIS_PRESETS)),
        _ => None,
    }
}

/// Initial handles:
/// - `0`: Translation `T` (Mode 0)
/// - `1`: Rotation angle handle `R` (Mode 0; offset from `T`)
/// - `2`: Scale `(sx, sy)` handle `S` (Mode 0 & Mode 2)
/// - `3`: Basis column `I` (Mode 3)
/// - `4`: Basis column `J` (Mode 3)
/// - `5`: Sample point `P` (Mode 1)
pub fn points() -> Vec<Vec2> {
    vec![
        Vec2::new(-2.4, 1.8),
        Vec2::new(-1.0, 3.2),
        Vec2::new(1.8, 1.2),
        Vec2::new(1.4, 0.5),
        Vec2::new(0.8, 1.3),
        Vec2::new(2.4, 1.0),
    ]
}

/// Slider label per mode.
pub fn slider(mode: usize) -> &'static str {
    match mode {
        0 => "STAGE",
        1 => "ANGLE",
        _ => "MORPH",
    }
}

/// Active draggable handles per mode.
pub fn used(mode: usize) -> u16 {
    match mode {
        0 => 0b00_0111, // T, R, S
        1 => 0b10_0000, // P
        2 => 0b00_0100, // S
        _ => 0b01_1000, // I, J
    }
}

/// World rectangle for all 2-D matrix modes.
pub fn world(_mode: usize) -> [Vec2; 2] {
    [Vec2::new(-5.5, -5.0), Vec2::new(6.5, 5.5)]
}

/// Page — interactive 2-D matrix transformations showing the warped grid,
/// unit square, asymmetric F-shape, basis vectors, and live numeric matrix.
pub fn page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2], ui: &mut Ui) {
    grid(f, plot, 1.0);
    match ui.mode {
        0 => trs_page(f, plot, pts, ui),
        1 => rotate_page(f, plot, pts, ui),
        2 => scale_page(f, plot, pts, ui),
        _ => basis_page(f, plot, pts, ui),
    }
}

/// Draw the transformed coordinate grid under `m`, clipped gently to the plot.
fn draw_warped_grid(f: &mut Frame, plot: &Plot, m: Mat3) {
    let extent = 5;
    for k in -extent..=extent {
        let kf = k as f32;
        let color = if k == 0 { AXIS } else { WARP_GRID };
        let width = if k == 0 { 2.0 } else { 1.5 };
        // Vertical grid line x = k
        let a = m.transform_point(Vec2::new(kf, -extent as f32));
        let b = m.transform_point(Vec2::new(kf, extent as f32));
        draw_clipped_seg(f, plot, a, b, width, color);
        // Horizontal grid line y = k
        let c = m.transform_point(Vec2::new(-extent as f32, kf));
        let d = m.transform_point(Vec2::new(extent as f32, kf));
        draw_clipped_seg(f, plot, c, d, width, color);
    }
}

/// Liang-Barsky clip a finite segment `a..=b` to `plot.min..plot.max` before
/// drawing so stretched grids never bleed into the formula panel.
fn draw_clipped_seg(f: &mut Frame, plot: &Plot, a: Vec2, b: Vec2, width: f32, color: Color) {
    let dir = b - a;
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    for (o, d, lo, hi) in [
        (a.x, dir.x, plot.min.x, plot.max.x),
        (a.y, dir.y, plot.min.y, plot.max.y),
    ] {
        if d.abs() < 1e-9 {
            if o < lo || o > hi {
                return;
            }
        } else {
            let mut enter = (lo - o) / d;
            let mut exit = (hi - o) / d;
            if enter > exit {
                std::mem::swap(&mut enter, &mut exit);
            }
            t0 = t0.max(enter);
            t1 = t1.min(exit);
            if t0 > t1 {
                return;
            }
        }
    }
    seg(f, plot, a + dir * t0, a + dir * t1, width, color);
}

/// Draw the ghost original unit square & F-shape, then the transformed unit
/// square, F-shape, and basis vectors `I` (cyan) and `J` (yellow).
fn draw_transformed_unit(f: &mut Frame, plot: &Plot, m: Mat3) {
    // Original ghost unit square and F at identity.
    let unit = [
        Vec2::ZERO,
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(0.0, 1.0),
        Vec2::ZERO,
    ];
    polyline(f, plot, &unit, 1.5, GHOST);
    let mut ghost_f: Vec<Vec2> = SHAPE_F.to_vec();
    ghost_f.push(SHAPE_F[0]);
    polyline(f, plot, &ghost_f, 1.5, GHOST);

    // Transformed unit square fill (green/cyan tint if det >= 0, red tint if flipped).
    let det = m.determinant();
    let fill = if det >= 0.0 { POS_FILL } else { NEG_FILL };
    let p00 = m.transform_point(Vec2::ZERO);
    let p10 = m.transform_point(Vec2::new(1.0, 0.0));
    let p11 = m.transform_point(Vec2::new(1.0, 1.0));
    let p01 = m.transform_point(Vec2::new(0.0, 1.0));
    if in_plot(plot, p00) && in_plot(plot, p10) && in_plot(plot, p11) && in_plot(plot, p01) {
        f.tri(plot.pt(p00), plot.pt(p10), plot.pt(p11), fill);
        f.tri(plot.pt(p00), plot.pt(p11), plot.pt(p01), fill);
    }
    for (u, v) in [(p00, p10), (p10, p11), (p11, p01), (p01, p00)] {
        draw_clipped_seg(f, plot, u, v, 2.5, INK);
    }

    // Transformed F-shape.
    let mut xf: Vec<Vec2> = SHAPE_F.iter().map(|&p| m.transform_point(p)).collect();
    xf.push(xf[0]);
    for pair in xf.windows(2) {
        draw_clipped_seg(
            f,
            plot,
            pair[0],
            pair[1],
            3.5,
            if det >= 0.0 {
                Color::GREEN
            } else {
                Color::ORANGE
            },
        );
    }

    // Transformed basis vectors anchored at the transformed origin.
    if in_plot(plot, p00) && in_plot(plot, p10) {
        arrow(f, plot, p00, p10, 4.5, Color::CYAN);
    }
    if in_plot(plot, p00) && in_plot(plot, p01) {
        arrow(f, plot, p00, p01, 4.5, Color::YELLOW);
    }
}

fn in_plot(plot: &Plot, p: Vec2) -> bool {
    p.x >= plot.min.x && p.x <= plot.max.x && p.y >= plot.min.y && p.y <= plot.max.y
}

/// Format a 3x3 homogeneous matrix into three readable ASCII rows.
fn mat3_rows(m: Mat3) -> [String; 3] {
    [
        format!(
            "| {:+6.2}  {:+6.2}  {:+6.2} |",
            m.linear.i.x, m.linear.j.x, m.translate.x
        ),
        format!(
            "| {:+6.2}  {:+6.2}  {:+6.2} |",
            m.linear.i.y, m.linear.j.y, m.translate.y
        ),
        "|  +0.00   +0.00   +1.00 |".to_string(),
    ]
}

/// Mode 0 — Full 2-D `T * R * S` (or `R * T * S`) step-by-step pipeline!
/// Watch Scale -> Rotate -> Translate happen in sequence as the slider sweeps
/// `0 -> 1`, while dragging `S` (scale), `R` (rotation), and `T` (translation).
fn trs_page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2], ui: &mut Ui) {
    let translate = pts[0];
    // Handle R sits at a fixed radius around T so dragging R adjusts angle cleanly.
    let angle = (pts[1] - translate).angle();
    pts[1] = translate + Vec2::from_polar(1.9, angle);
    let scale = pts[2];

    let stage = sweep(ui, f, 0.14);
    let order = ui.opt % ORDERS.len();

    // Break `stage in 0..=1` into three smooth sub-stages (0..1/3, 1/3..2/3, 2/3..1).
    let s_t = (stage * 3.0).clamp(0.0, 1.0);
    let r_t = (stage * 3.0 - 1.0).clamp(0.0, 1.0);
    let t_t = (stage * 3.0 - 2.0).clamp(0.0, 1.0);

    let sx = 1.0 + (scale.x - 1.0) * s_t;
    let sy = 1.0 + (scale.y - 1.0) * s_t;
    let cur_s = Mat3::scale(sx, sy);
    let cur_r = Mat3::rotation(angle * r_t);
    let cur_t = Mat3::translation(translate * t_t);

    let (current, final_m, phase_name) = if order == 0 {
        // T * R * S: Scale -> Rotate -> Translate
        let cur = cur_t.mul_mat3(cur_r).mul_mat3(cur_s);
        let fin = Mat3::translation(translate)
            .mul_mat3(Mat3::rotation(angle))
            .mul_mat3(Mat3::scale(scale.x, scale.y));
        let phase = if stage < 1.0 / 3.0 {
            "STEP 1/3: SCALE S(SX, SY)"
        } else if stage < 2.0 / 3.0 {
            "STEP 2/3: ROTATE R(TH)"
        } else {
            "STEP 3/3: TRANSLATE T(TX, TY)"
        };
        (cur, fin, phase)
    } else {
        // R * T * S: Scale -> Translate -> Rotate around origin!
        let cur_t2 = Mat3::translation(translate * r_t);
        let cur_r2 = Mat3::rotation(angle * t_t);
        let cur = cur_r2.mul_mat3(cur_t2).mul_mat3(cur_s);
        let fin = Mat3::rotation(angle)
            .mul_mat3(Mat3::translation(translate))
            .mul_mat3(Mat3::scale(scale.x, scale.y));
        let phase = if stage < 1.0 / 3.0 {
            "STEP 1/3: SCALE S(SX, SY)"
        } else if stage < 2.0 / 3.0 {
            "STEP 2/3: TRANSLATE T(TX, TY)"
        } else {
            "STEP 3/3: ROTATE R(TH) AROUND ORIGIN"
        };
        (cur, fin, phase)
    };

    draw_warped_grid(f, plot, current);
    draw_transformed_unit(f, plot, current);

    // Draw the translation arm and rotation dial so handle roles are clear.
    seg(f, plot, Vec2::ZERO, translate, 2.0, DIM);
    seg(f, plot, translate, pts[1], 2.0, Color::MAGENTA);
    seg(f, plot, Vec2::ZERO, scale, 2.0, Color::ORANGE);
    handle(f, plot, translate, "T (MOVE)", Color::WHITE);
    handle(f, plot, pts[1], "R (ANGLE)", Color::MAGENTA);
    handle(f, plot, scale, "S (SCALE)", Color::ORANGE);

    let [r0, r1, r2] = mat3_rows(current);
    let [f0, f1, f2] = mat3_rows(final_m);
    let deg = rad_to_deg(angle);
    let det = current.determinant();
    formula(
        f,
        &[
            &format!("# 2D MATRIX: {}", ORDERS[order]),
            "",
            &format!("> {phase_name}"),
            &format!("STAGE = {stage:.2}    DET = {det:+.2}"),
            "",
            "# LIVE MATRIX M(STAGE)",
            &r0,
            &r1,
            &r2,
            "",
            &format!("# FINAL {} MATRIX", ORDERS[order]),
            &f0,
            &f1,
            &f2,
            "",
            &format!("SCALE  S = ({:.2}, {:.2})", scale.x, scale.y),
            &format!("ROTATE TH = {deg:+.1} DEG"),
            &format!("MOVE   T = ({:.2}, {:.2})", translate.x, translate.y),
            "",
            "> DRAG S, R, T TO ADJUST LIVE. UP/DOWN COMPARES",
            "> T*R*S VS R*T*S (NON-COMMUTATIVE ORDER).",
        ],
    );
}

/// Mode 1 — Pure 2-D rotation matrix `R(theta)` (CCW or CW) with an orbiting point `P`.
fn rotate_page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2], ui: &mut Ui) {
    let cw = (ui.opt % DIRECTIONS.len()) == 1;
    let mag = sweep(ui, f, 0.12) * TAU;
    let angle = if cw { -mag } else { mag };
    let m = Mat3::rotation(angle);
    let p = pts[5];
    let rp = m.transform_point(p);

    draw_warped_grid(f, plot, m);
    draw_transformed_unit(f, plot, m);

    // Show the orbit circle of P under rotation.
    let radius = p.length();
    if radius > 0.05 {
        crate::arc(f, plot, Vec2::ZERO, radius, 0.0, TAU, 1.5, DIM);
    }
    seg(f, plot, Vec2::ZERO, p, 2.0, DIM);
    arrow(f, plot, Vec2::ZERO, rp, 4.0, Color::MAGENTA);
    dot(f, plot, rp, 7.0, Color::MAGENTA);
    handle(f, plot, p, "P", Color::ORANGE);

    let (s, c) = mag.sin_cos();
    let deg = rad_to_deg(mag);
    let (title, r_row0, r_row1, live0, live1) = if cw {
        (
            "# 2D ROTATION: CLOCKWISE (CW)",
            "R_CW(TH) = |  COS(TH)   SIN(TH) |",
            "           | -SIN(TH)   COS(TH) |",
            format!("| {:+6.3}  {:+6.3} |", c, s),
            format!("| {:+6.3}  {:+6.3} |", -s, c),
        )
    } else {
        (
            "# 2D ROTATION: COUNTER-CLOCKWISE (CCW)",
            "R_CCW(TH) = | COS(TH)  -SIN(TH) |",
            "            | SIN(TH)   COS(TH) |",
            format!("| {:+6.3}  {:+6.3} |", c, -s),
            format!("| {:+6.3}  {:+6.3} |", s, c),
        )
    };
    formula(
        f,
        &[
            title,
            "",
            r_row0,
            r_row1,
            "",
            "> COMPARE: CCW HAS -SIN TOP-RIGHT; CW HAS -SIN BOTTOM-LEFT.",
            "CW:  | COS   SIN |      CCW: | COS  -SIN |",
            "     |-SIN   COS |           | SIN   COS |",
            "",
            "# LIVE VALUES",
            &format!(
                "TH = {deg:5.1} DEG  ({mag:.3} RAD)   DIR = {}",
                DIRECTIONS[usize::from(cw)]
            ),
            &live0,
            &live1,
            "",
            &format!("P  = ({:+.2}, {:+.2})   |P| = {radius:.2}", p.x, p.y),
            &format!(
                "P' = ({:+.2}, {:+.2})   |P'| = {:.2}",
                rp.x,
                rp.y,
                rp.length()
            ),
            "",
            "> UP/DOWN SWITCHES CCW VS CW. DET(R) = 1.000.",
        ],
    );
}

/// Mode 2 — 2-D scale & reflection matrix `S(sx, sy)` morphed from Identity.
fn scale_page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2], ui: &mut Ui) {
    let preset = ui.opt % SCALE_PRESETS.len();
    let target_s = match preset {
        1 => Vec2::new(pts[2].x, pts[2].x),
        2 => Vec2::new(-1.5, 1.2),
        3 => Vec2::new(1.5, -1.2),
        _ => pts[2],
    };
    let morph = sweep(ui, f, 0.20);
    let sx = 1.0 + (target_s.x - 1.0) * morph;
    let sy = 1.0 + (target_s.y - 1.0) * morph;
    let m = Mat3::scale(sx, sy);

    draw_warped_grid(f, plot, m);
    draw_transformed_unit(f, plot, m);
    if preset == 0 || preset == 1 {
        handle(f, plot, pts[2], "S (SX, SY)", Color::ORANGE);
    }

    let det = m.determinant();
    let orient = if det > 1e-4 {
        "POSITIVE (ORIENTATION KEPT)"
    } else if det < -1e-4 {
        "NEGATIVE (MIRRORED / FLIPPED!)"
    } else {
        "ZERO (COLLAPSED TO A LINE)"
    };
    formula(
        f,
        &[
            "# 2D SCALE AND REFLECTION",
            "",
            "S(SX, SY) = | SX   0 |",
            "            |  0  SY |",
            "",
            "X' = SX * X       Y' = SY * Y",
            "DET(S) = SX * SY  (AREA MULTIPLIER)",
            "",
            &format!("PRESET: {}   MORPH = {morph:.2}", SCALE_PRESETS[preset]),
            &format!("| {:+6.2}   +0.00 |", sx),
            &format!("|  +0.00  {:+6.2} |", sy),
            "",
            &format!("TARGET = ({:+.2}, {:+.2})", target_s.x, target_s.y),
            &format!("DET(S) = {det:+.3}"),
            &format!("> {orient}"),
            "",
            "> DRAG S ACROSS AN AXIS (SX < 0 OR SY < 0) TO SEE",
            "> THE F-SHAPE MIRROR AND THE UNIT SQUARE TURN RED.",
        ],
    );
}

/// Mode 3 — General 2x2 matrix `[I | J]` by dragging its two column vectors.
fn basis_page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2], ui: &mut Ui) {
    let preset = ui.opt % BASIS_PRESETS.len();
    let target = match preset {
        1 => Mat2::shear(1.2, 0.0),
        2 => Mat2::shear(0.0, 1.0),
        3 => Mat2::from_cols(Vec2::new(2.0, 1.0), Vec2::new(1.0, 0.5)),
        _ => Mat2::from_cols(pts[3], pts[4]),
    };
    let morph = sweep(ui, f, 0.20);
    let lin = Mat2::IDENTITY.lerp(target, morph);
    let m = Mat3::from_mat2(lin);

    draw_warped_grid(f, plot, m);
    draw_transformed_unit(f, plot, m);
    if preset == 0 {
        handle(f, plot, pts[3], "I (COL 0)", Color::CYAN);
        handle(f, plot, pts[4], "J (COL 1)", Color::YELLOW);
    }

    let det = lin.determinant();
    let inv_note = if det.abs() < 1e-3 {
        "SINGULAR: NO INVERSE (SPACE COLLAPSES)"
    } else {
        "INVERTIBLE: M^-1 UNDOES THE WARP"
    };
    formula(
        f,
        &[
            "# GENERAL 2X2 MATRIX [ I | J ]",
            "",
            "M = | IX  JX |     M (X, Y) = X * I + Y * J",
            "    | IY  JY |",
            "",
            "> COLUMNS ARE WHERE THE BASIS VECTORS LAND:",
            "> COL 0 = I (CYAN),   COL 1 = J (YELLOW).",
            "",
            &format!("PRESET: {}   MORPH = {morph:.2}", BASIS_PRESETS[preset]),
            &format!("| {:+6.2}  {:+6.2} |", lin.i.x, lin.j.x),
            &format!("| {:+6.2}  {:+6.2} |", lin.i.y, lin.j.y),
            "",
            &format!("DET(M) = IX*JY - IY*JX = {det:+.3}"),
            &format!("> {inv_note}"),
            "",
            "> DRAG I AND J TO SHEAR, STRETCH, ROTATE OR FLIP.",
        ],
    );
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, PI};

    use super::{Mat2, Mat3};
    use crate::vector2::{Vec2, close, near};

    #[test]
    fn rotation_preserves_length_and_determinant() {
        let r = Mat2::rotation(FRAC_PI_2);
        assert!(close(r.determinant(), 1.0));
        assert!(near(r.mul_vec2(Vec2::new(1.0, 0.0)), Vec2::new(0.0, 1.0)));
        assert!(near(r.mul_vec2(Vec2::new(0.0, 1.0)), Vec2::new(-1.0, 0.0)));
        let inv = r.inverse().expect("orthogonal");
        let prod = r.mul_mat2(inv);
        assert!(near(prod.i, Mat2::IDENTITY.i) && near(prod.j, Mat2::IDENTITY.j));
    }

    #[test]
    fn scale_and_shear_determinants() {
        let s = Mat2::scale(2.0, -3.0);
        assert!(close(s.determinant(), -6.0));
        assert!(near(s.mul_vec2(Vec2::new(4.0, 5.0)), Vec2::new(8.0, -15.0)));
        let sh = Mat2::shear(1.5, 0.0);
        assert!(close(sh.determinant(), 1.0));
        assert!(near(sh.mul_vec2(Vec2::new(1.0, 2.0)), Vec2::new(4.0, 2.0)));
        // Singular matrix has no inverse.
        let singular = Mat2::from_cols(Vec2::new(2.0, 1.0), Vec2::new(4.0, 2.0));
        assert!(singular.inverse().is_none());
    }

    #[test]
    fn homogeneous_trs_is_non_commutative_and_invertible() {
        let t = Mat3::translation(Vec2::new(3.0, 0.0));
        let r = Mat3::rotation(FRAC_PI_2);
        let s = Mat3::scale(2.0, 1.0);
        let p = Vec2::new(1.0, 0.0);

        // T * R * S: (1, 0) -> (2, 0) -> (0, 2) -> (3, 2)
        let trs = t.mul_mat3(r).mul_mat3(s);
        assert!(near(trs.transform_point(p), Vec2::new(3.0, 2.0)));

        // R * T * S: (1, 0) -> (2, 0) -> (5, 0) -> (0, 5)
        let rts = r.mul_mat3(t).mul_mat3(s);
        assert!(near(rts.transform_point(p), Vec2::new(0.0, 5.0)));

        // Inverse round-trip.
        let inv = trs.inverse().expect("invertible");
        assert!(near(inv.transform_point(trs.transform_point(p)), p));

        // 180-degree rotation squares to identity.
        let half = Mat3::rotation(PI);
        let full = half.mul_mat3(half);
        assert!(near(
            full.transform_point(Vec2::new(2.0, -3.0)),
            Vec2::new(2.0, -3.0)
        ));
    }
}
