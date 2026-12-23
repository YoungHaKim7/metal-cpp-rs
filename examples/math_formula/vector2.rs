//! 2-D vectors — the arithmetic every other formula in this folder is
//! written in. Screen coordinates are y-down; the math here is y-up, and
//! `Plot` in `main.rs` flips the axis once on the way to the screen.
//!
//! ```text
//! v = (x, y)
//! |v|          = sqrt(x^2 + y^2)                       length
//! v / |v|                                             unit vector (normalize)
//! v + w,  v - w,  s * v                                component-wise
//! v . w        = x_v x_w + y_v y_w  =  |v| |w| cos a   dot product
//! v x w        = x_v y_w - y_v x_w                     cross product (the z of the 3-D one)
//!                |v x w| = area of the parallelogram on v and w,  sign = turn side
//! perp(v)      = (-y, x)                               quarter turn counter-clockwise
//! rotate(v, a) = (x cos a - y sin a,   x sin a + y cos a)
//! polar          (r, a) -> (r cos a, r sin a)          (x, y) -> (|v|, atan2(y, x))
//! lerp(a, b, t) = a + (b - a) t                        the straight segment from a to b
//! project(v, d) = (v . d) d                            d a unit direction
//! reflect(v, n) = v - 2 (v . n) n                      n a unit surface normal
//! ```

use std::f32::consts::FRAC_PI_2;
use std::ops::{Add, Div, Mul, Neg, Sub};

use crate::{
    DIM, Plot, Ui, arrow, formula, grid,
    gui::{Color, Frame},
    handle, polyline, seg, through,
    trigonometry::rad_to_deg,
};

/// The parallelogram in the cross-product picture.
const SHADE: Color = Color::rgb(0.30, 0.15, 0.30);

/// A point or a direction in the plane.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Vec2 {
    /// Horizontal component.
    pub x: f32,
    /// Vertical component (up is positive in world space).
    pub y: f32,
}

impl Vec2 {
    /// The zero vector.
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };

    /// The vector `(x, y)`.
    pub const fn new(x: f32, y: f32) -> Vec2 {
        Vec2 { x, y }
    }

    /// Angle of the vector in `-pi..=pi` — `atan2(y, x)`.
    pub fn angle(self) -> f32 {
        self.y.atan2(self.x)
    }

    /// Signed angle from this vector to `other`, counter-clockwise positive.
    pub fn angle_to(self, other: Vec2) -> f32 {
        self.cross(other).atan2(self.dot(other))
    }

    /// The z of the 3-D cross product: `x_v y_w - y_v x_w`.
    pub fn cross(self, other: Vec2) -> f32 {
        self.x * other.y - self.y * other.x
    }

    /// Distance between the two points.
    pub fn dist(self, other: Vec2) -> f32 {
        (self - other).length()
    }

    /// `x_v x_w + y_v y_w`.
    pub fn dot(self, other: Vec2) -> f32 {
        self.x * other.x + self.y * other.y
    }

    /// The vector of length `r` at `angle` radians: polar to cartesian.
    pub fn from_polar(r: f32, angle: f32) -> Vec2 {
        Vec2::new(r * angle.cos(), r * angle.sin())
    }

    /// `a + (b - a) t`: `t = 0` is `self`, `t = 1` is `other`.
    pub fn lerp(self, other: Vec2, t: f32) -> Vec2 {
        self + (other - self) * t
    }

    /// `sqrt(x^2 + y^2)`.
    pub fn length(self) -> f32 {
        self.length_sq().sqrt()
    }

    /// `x^2 + y^2` — compare lengths with this, it skips the square root.
    pub fn length_sq(self) -> f32 {
        self.x * self.x + self.y * self.y
    }

    /// A vector of length 1 the same way; the zero vector stays zero.
    pub fn normalize(self) -> Vec2 {
        let len = self.length();
        if len > 1e-9 { self / len } else { Vec2::ZERO }
    }

    /// `(-y, x)`: a quarter turn counter-clockwise.
    pub fn perp(self) -> Vec2 {
        Vec2::new(-self.y, self.x)
    }

    /// The shadow of `self` on the unit direction `onto`: `(v . d) d`.
    pub fn project(self, onto: Vec2) -> Vec2 {
        onto * self.dot(onto)
    }

    /// Mirror `self` in a surface whose unit normal is `normal`:
    /// `v - 2 (v . n) n`.
    pub fn reflect(self, normal: Vec2) -> Vec2 {
        self - normal * (2.0 * self.dot(normal))
    }

    /// Rotated by `angle` radians counter-clockwise.
    pub fn rotated(self, angle: f32) -> Vec2 {
        Vec2::new(
            self.x * angle.cos() - self.y * angle.sin(),
            self.x * angle.sin() + self.y * angle.cos(),
        )
    }
}

impl Add for Vec2 {
    type Output = Vec2;

    fn add(self, other: Vec2) -> Vec2 {
        Vec2::new(self.x + other.x, self.y + other.y)
    }
}

impl Div<f32> for Vec2 {
    type Output = Vec2;

    fn div(self, s: f32) -> Vec2 {
        Vec2::new(self.x / s, self.y / s)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Vec2;

    fn mul(self, s: f32) -> Vec2 {
        Vec2::new(self.x * s, self.y * s)
    }
}

impl Neg for Vec2 {
    type Output = Vec2;

    fn neg(self) -> Vec2 {
        Vec2::new(-self.x, -self.y)
    }
}

impl Sub for Vec2 {
    type Output = Vec2;

    fn sub(self, other: Vec2) -> Vec2 {
        Vec2::new(self.x - other.x, self.y - other.y)
    }
}

/// No up/down option on this page.
pub fn option(_mode: usize) -> Option<(&'static str, &'static [&'static str])> {
    None
}

/// The two vectors a fresh copy of the page starts with.
pub fn points() -> Vec<Vec2> {
    vec![Vec2::new(5.0, 1.5), Vec2::new(1.5, 4.0)]
}

/// No slider on this page.
pub fn slider(_mode: usize) -> &'static str {
    ""
}

/// Both vectors are draggable in every mode.
pub fn used(_mode: usize) -> u16 {
    0b11
}

/// The world rectangle, the same in every mode.
pub fn world(_mode: usize) -> [Vec2; 2] {
    [Vec2::new(-7.0, -6.5), Vec2::new(7.0, 7.0)]
}

/// Page — two draggable vectors and what the four products do with them.
pub fn page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2], ui: &mut Ui) {
    let (a, b) = (pts[0], pts[1]);
    grid(f, plot, 1.0);
    match ui.mode {
        0 => sum(f, plot, a, b),
        1 => projection(f, plot, a, b),
        2 => area(f, plot, a, b),
        _ => mirror(f, plot, a, b),
    }
    arrow(f, plot, Vec2::ZERO, a, 5.0, Color::CYAN);
    arrow(f, plot, Vec2::ZERO, b, 5.0, Color::YELLOW);
    handle(f, plot, a, "A", Color::CYAN);
    handle(f, plot, b, "B", Color::YELLOW);
}

/// The tests' comparison: equal to within rounding.
#[cfg(test)]
pub(crate) fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-4 * a.abs().max(b.abs()).max(1.0)
}

/// `close` on both components.
#[cfg(test)]
pub(crate) fn near(a: Vec2, b: Vec2) -> bool {
    close(a.x, b.x) && close(a.y, b.y)
}

/// Mode 2 — the parallelogram whose area is the cross product.
fn area(f: &mut Frame, plot: &Plot, a: Vec2, b: Vec2) {
    let (o, sa, sb, sab) = (plot.pt(Vec2::ZERO), plot.pt(a), plot.pt(b), plot.pt(a + b));
    f.tri(o, sa, sab, SHADE);
    f.tri(o, sab, sb, SHADE);
    let cross = a.cross(b);
    formula(
        f,
        &[
            "# CROSS PRODUCT",
            "",
            "A X B = AX BY - AY BX",
            "",
            "> A SCALAR: THE Z OF THE 3-D CROSS PRODUCT.",
            "> ITS SIZE IS THE AREA OF THE PARALLELOGRAM ON",
            "> A AND B (SHADED), ITS SIGN THE SIDE B TURNS TO.",
            "",
            "AREA = |A| |B| SIN(TH) = |A X B|",
            "TRIANGLE (0, A, B) AREA = |A X B| / 2",
            "",
            &format!("A X B = {cross:.3}"),
            &format!("AREA = {:.3}", cross.abs()),
        ],
    );
}

/// Mode 3 — reflection in the line of B, and a quarter turn.
fn mirror(f: &mut Frame, plot: &Plot, a: Vec2, b: Vec2) {
    let line = b.normalize();
    let mirrored = a.reflect(line.perp());
    through(f, plot, Vec2::ZERO, line, 2.5, DIM);
    seg(f, plot, a, mirrored, 2.5, DIM);
    arrow(f, plot, Vec2::ZERO, mirrored, 5.0, Color::GREEN);
    arrow(
        f,
        plot,
        Vec2::ZERO,
        a.rotated(FRAC_PI_2),
        4.0,
        Color::ORANGE,
    );
    let (length, degrees) = (a.length(), rad_to_deg(a.angle()));
    formula(
        f,
        &[
            "# REFLECT AND ROTATE",
            "",
            "REFLECT(V, N) = V - 2 (V . N) N",
            "> N IS THE UNIT NORMAL OF THE MIRROR. HERE THE",
            "> MIRROR IS THE LINE OF B, SO N = PERP(B).",
            "",
            "ROTATE(V, A) = (X COS A - Y SIN A,",
            "               X SIN A + Y COS A)",
            "PERP(V) = ROTATE(V, 90 DEG) = (-Y, X)",
            "",
            &format!("|A| = {length:.3}   ANGLE(A) = {degrees:.1} DEG"),
            "> GREEN: A MIRRORED. ORANGE: A TURNED 90 DEGREES.",
        ],
    );
}

/// Mode 0 — the parallelogram law and the difference.
fn sum(f: &mut Frame, plot: &Plot, a: Vec2, b: Vec2) {
    seg(f, plot, a, a + b, 2.5, DIM);
    seg(f, plot, b, a + b, 2.5, DIM);
    arrow(f, plot, Vec2::ZERO, a + b, 5.0, Color::GREEN);
    arrow(f, plot, b, a, 4.0, Color::ORANGE);
    let total = a + b;
    formula(
        f,
        &[
            "# ADD AND SUBTRACT",
            "",
            "A + B = (AX + BX, AY + BY)",
            "A - B = (AX - BX, AY - BY) = A + (-B)",
            "",
            "> A + B (GREEN) CLOSES THE PARALLELOGRAM.",
            "> A - B (ORANGE) RUNS FROM THE TIP OF B TO THE TIP",
            "> OF A, SO |A - B| IS THE DISTANCE BETWEEN THEM.",
            "",
            &format!("A + B = ({:.2}, {:.2})", total.x, total.y),
            &format!("|A - B| = {:.3}", a.dist(b)),
        ],
    );
}

/// Mode 1 — the dot product as a shadow.
fn projection(f: &mut Frame, plot: &Plot, a: Vec2, b: Vec2) {
    let onto = b.normalize();
    let shadow = a.project(onto);
    // A small square marks the right angle where the shadow lands.
    let out = (a - shadow).normalize() * 0.22;
    let along = onto * 0.22;
    polyline(
        f,
        plot,
        &[shadow + along, shadow + along + out, shadow + out],
        2.0,
        Color::MAGENTA,
    );
    seg(f, plot, a, shadow, 2.5, DIM);
    arrow(f, plot, Vec2::ZERO, shadow, 5.0, Color::MAGENTA);
    let (dot, degrees) = (a.dot(b), rad_to_deg(a.angle_to(b)));
    formula(
        f,
        &[
            "# DOT PRODUCT",
            "",
            "A . B = AX BX + AY BY = |A| |B| COS(TH)",
            "",
            "> (A . B / |B|^2) B IS THE PROJECTION OF A ONTO",
            "> THE LINE OF B (MAGENTA): THE SHADOW OF A ON B.",
            "",
            &format!("A . B = {dot:.3}"),
            &format!("TH = {degrees:.1} DEG"),
            "",
            "> POSITIVE: THEY POINT THE SAME WAY.",
            "> ZERO: PERPENDICULAR. NEGATIVE: OPPOSED.",
        ],
    );
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::{Vec2, close, near};

    const I: Vec2 = Vec2::new(1.0, 0.0);
    const J: Vec2 = Vec2::new(0.0, 1.0);

    #[test]
    fn operators_are_component_wise() {
        let (a, b) = (Vec2::new(1.0, 2.0), Vec2::new(3.0, -4.0));
        assert!(near(a + b, Vec2::new(4.0, -2.0)));
        assert!(near(a - b, Vec2::new(-2.0, 6.0)));
        assert!(near(a * 2.0, Vec2::new(2.0, 4.0)));
        assert!(near(b / 2.0, Vec2::new(1.5, -2.0)));
        assert!(near(-a, Vec2::new(-1.0, -2.0)));
    }

    #[test]
    fn cross_is_a_signed_area() {
        assert!(close(I.cross(J), 1.0));
        assert!(close(J.cross(I), -1.0));
        assert!(close(I.cross(Vec2::new(5.0, 0.0)), 0.0));
        // Twice as long: twice the area.
        assert!(close(I.cross(J * 2.0), 2.0));
    }

    #[test]
    fn dot_is_zero_across_and_a_product_along() {
        assert!(close(I.dot(J * 2.0), 0.0));
        assert!(close(I.dot(Vec2::new(3.0, 0.0)), 3.0));
        assert!(close(I.angle_to(J), FRAC_PI_2));
        assert!(close(J.angle_to(I), -FRAC_PI_2));
    }

    #[test]
    fn lerp_walks_the_segment() {
        let (a, b) = (Vec2::new(1.0, 1.0), Vec2::new(3.0, 5.0));
        assert!(near(a.lerp(b, 0.0), a));
        assert!(near(a.lerp(b, 1.0), b));
        assert!(near(a.lerp(b, 0.5), Vec2::new(2.0, 3.0)));
    }

    #[test]
    fn length_and_distance() {
        let v = Vec2::new(3.0, 4.0);
        assert!(close(v.length(), 5.0));
        assert!(close(v.length_sq(), 25.0));
        assert!(close(v.dist(-v), 10.0));
    }

    #[test]
    fn normalize_makes_unit_vectors() {
        let u = Vec2::new(3.0, -4.0).normalize();
        assert!(near(u, Vec2::new(0.6, -0.8)));
        assert!(close(u.length(), 1.0));
        assert_eq!(Vec2::ZERO.normalize(), Vec2::ZERO);
    }

    #[test]
    fn perp_is_a_quarter_turn() {
        let v = Vec2::new(2.0, 3.0);
        assert!(near(v.perp(), v.rotated(FRAC_PI_2)));
        assert!(near(v.perp().perp(), -v));
        assert!(close(v.dot(v.perp()), 0.0));
    }

    #[test]
    fn polar_and_rotation_round_trip() {
        let v = Vec2::new(-1.0, 2.0);
        assert!(near(Vec2::from_polar(v.length(), v.angle()), v));
        assert!(near(v.rotated(0.7).rotated(-0.7), v));
        assert!(close(v.rotated(0.7).length(), v.length()));
    }

    #[test]
    fn project_drops_the_perpendicular_part() {
        let v = Vec2::new(3.0, 4.0);
        assert!(near(v.project(I), Vec2::new(3.0, 0.0)));
        assert!(close(v.project(J).length(), 4.0));
    }

    #[test]
    fn reflect_flips_the_normal_component() {
        let (v, n) = (Vec2::new(1.0, -1.0), J);
        assert!(near(v.reflect(n), Vec2::new(1.0, 1.0)));
        assert!(near(v.reflect(n).reflect(n), v));
        assert!(near(I.reflect(n), I));
    }
}
