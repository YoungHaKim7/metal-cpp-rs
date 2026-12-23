//! Trigonometry — angles, the unit circle and the identities that curve
//! code leans on.
//!
//! ```text
//! degrees <-> radians   rad = deg pi / 180            deg = rad 180 / pi
//! unit circle           x = cos(th),  y = sin(th),    x^2 + y^2 = 1         (radius 1)
//! right triangle        sin = opp / hyp     cos = adj / hyp     tan = opp / adj = sin / cos
//! Pythagorean identity  sin^2 + cos^2 = 1             1 + tan^2 = 1 / cos^2 = sec^2
//! sum / difference      sin(a +- b) = sin a cos b +- cos a sin b
//!                       cos(a +- b) = cos a cos b -+ sin a sin b
//! double angle          sin 2a = 2 sin a cos a        cos 2a = cos^2 a - sin^2 a = 2 cos^2 a - 1
//! one sinusoid          a sin th + b cos th = r sin(th + ph),    r = sqrt(a^2 + b^2),   ph = atan2(b, a)
//! law of cosines        c^2 = a^2 + b^2 - 2 a b cos C                  (side c faces corner C)
//! law of sines          a / sin A = b / sin B = c / sin C = 2 R        (R = circumradius)
//! triangle area         |(b - a) x (c - a)| / 2                         from the corners
//! Heron's formula       area = sqrt(s (s - a) (s - b) (s - c)),   s = (a + b + c) / 2
//! circumradius          R = a b c / (4 area)
//! atan2(y, x)           the angle of the point (x, y), in (-pi, pi]    (a quadrant-aware atan(y / x))
//! ```

use std::f32::consts::{PI, TAU};

use crate::{
    AXIS, DIM, INK, Plot, Ui, arc, dot, formula, grid,
    gui::{Color, Frame},
    handle, polyline, seg, sweep, through,
    vector2::Vec2,
};

/// The triangle in the triangle picture.
const SHADE: Color = Color::rgb(0.12, 0.17, 0.27);

/// `deg pi / 180`.
pub fn deg_to_rad(degrees: f32) -> f32 {
    degrees * PI / 180.0
}

/// Heron's formula: the area of a triangle from its three sides.
pub fn heron_area(a: f32, b: f32, c: f32) -> f32 {
    let s = (a + b + c) * 0.5;
    (s * (s - a) * (s - b) * (s - c)).max(0.0).sqrt()
}

/// The side across the corner `gamma`, from the law of cosines.
pub fn law_of_cosines(a: f32, b: f32, gamma: f32) -> f32 {
    (a * a + b * b - 2.0 * a * b * gamma.cos()).sqrt()
}

/// The law of cosines solved for the angle: the corner across from side `c`.
pub fn law_of_cosines_angle(a: f32, b: f32, c: f32) -> f32 {
    ((a * a + b * b - c * c) / (2.0 * a * b))
        .clamp(-1.0, 1.0)
        .acos()
}

/// `rad 180 / pi`.
pub fn rad_to_deg(radians: f32) -> f32 {
    radians * 180.0 / PI
}

/// `a sin(th) + b cos(th)` written as one sine: `(r, phase)`.
pub fn sine_sum(a: f32, b: f32) -> (f32, f32) {
    (a.hypot(b), b.atan2(a))
}

/// Half the parallelogram on two sides of the triangle: `|(b - a) x (c - a)| / 2`.
pub fn triangle_area(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b - a).cross(c - a).abs() * 0.5
}

/// The point at `angle` on the circle of radius 1: `(cos, sin)`.
pub fn unit_circle(angle: f32) -> Vec2 {
    Vec2::new(angle.cos(), angle.sin())
}

/// A radius of a triangle's circumscribed circle: `a b c / (4 area)`.
pub fn circumradius(a: f32, b: f32, c: f32) -> f32 {
    a * b * c / (4.0 * heron_area(a, b, c))
}

/// The same direction, with the angle in `0..2 pi`.
pub fn wrap_2pi(angle: f32) -> f32 {
    angle.rem_euclid(TAU)
}

/// The same direction, with the angle in `-pi..=pi`.
pub fn wrap_angle(angle: f32) -> f32 {
    let a = wrap_2pi(angle);
    if a > PI { a - TAU } else { a }
}

/// No up/down option on this page.
pub fn option(_mode: usize) -> Option<(&'static str, &'static [&'static str])> {
    None
}

/// The handles a fresh copy of the page starts with.
pub fn points() -> Vec<Vec2> {
    vec![
        Vec2::new(0.8, 0.6),
        Vec2::new(4.0, 0.0),
        Vec2::new(1.5, 3.0),
    ]
}

/// Only the unrolled wave mode sweeps an angle with the slider.
pub fn slider(mode: usize) -> &'static str {
    if mode == 3 { "ANGLE" } else { "" }
}

/// One point on the unit circle, three corners on the triangle, none on the wave.
pub fn used(mode: usize) -> u16 {
    match mode {
        0 | 1 => 0b0001,
        2 => 0b0111,
        _ => 0,
    }
}

/// The world rectangle for each mode.
pub fn world(mode: usize) -> [Vec2; 2] {
    match mode {
        2 => [Vec2::new(-1.0, -1.2), Vec2::new(5.6, 4.2)],
        3 => [Vec2::new(-4.4, -3.7), Vec2::new(4.4, 2.6)],
        _ => [Vec2::new(-1.7, -1.6), Vec2::new(1.7, 1.6)],
    }
}

/// Page — the unit circle, its tangent, a triangle and the sine wave.
pub fn page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2], ui: &mut Ui) {
    grid(f, plot, if ui.mode == 2 { 1.0 } else { 0.5 });
    match ui.mode {
        0 => circle(f, plot, pts),
        1 => tangent(f, plot, pts),
        2 => triangle(f, plot, pts),
        _ => unrolled(f, plot, ui),
    }
    if ui.mode == 2 {
        for (i, name) in ["A", "B", "C"].iter().enumerate() {
            handle(f, plot, pts[i], name, Color::ORANGE);
        }
    } else if ui.mode < 2 {
        handle(f, plot, pts[0], "P", Color::WHITE);
    }
}

/// Mode 0 — sine and cosine are the coordinates of a point on the circle.
fn circle(f: &mut Frame, plot: &Plot, pts: &mut [Vec2]) {
    let th = wrap_2pi(pts[0].angle());
    pts[0] = unit_circle(th);
    let (s, c) = (th.sin(), th.cos());
    arc(f, plot, Vec2::ZERO, 1.0, 0.0, TAU, 2.5, INK);
    arc(f, plot, Vec2::ZERO, 0.24, 0.0, th, 3.0, Color::ORANGE);
    seg(f, plot, Vec2::ZERO, Vec2::new(c, 0.0), 7.0, Color::YELLOW);
    seg(f, plot, Vec2::new(c, 0.0), pts[0], 7.0, Color::CYAN);
    seg(f, plot, Vec2::ZERO, pts[0], 3.0, INK);
    dot(f, plot, pts[0], 7.0, Color::WHITE);
    let degrees = rad_to_deg(th);
    formula(
        f,
        &[
            "# UNIT CIRCLE",
            "",
            "X = COS(TH)    Y = SIN(TH)    X^2 + Y^2 = 1",
            "",
            "> THE RADIUS IS 1, SO THE RIGHT TRIANGLE WITH",
            "> HYPOTENUSE 1 READS OFF THE FUNCTIONS:",
            "",
            "SIN = OPP / HYP = Y      (CYAN)",
            "COS = ADJ / HYP = X      (YELLOW)",
            "TAN = OPP / ADJ = SIN / COS",
            "",
            &format!("TH = {degrees:.1} DEG = {th:.3} RAD"),
            &format!("SIN = {s:.3}    COS = {c:.3}"),
            &format!("SIN^2 + COS^2 = {:.3}", s * s + c * c),
            "",
            "> DRAG THE POINT AROUND THE CIRCLE.",
        ],
    );
}

/// A small arc marking the angle at corner `v` between `p` and `q`.
fn angle_mark(f: &mut Frame, plot: &Plot, v: Vec2, p: Vec2, q: Vec2) {
    let (a0, a1) = ((p - v).angle(), (q - v).angle());
    arc(
        f,
        plot,
        v,
        0.28,
        a0,
        wrap_angle(a1 - a0),
        2.5,
        Color::ORANGE,
    );
}

/// Mode 2 — the law of cosines and sines on three draggable corners.
fn triangle(f: &mut Frame, plot: &Plot, pts: &mut [Vec2]) {
    let (va, vb, vc) = (pts[0], pts[1], pts[2]);
    // Sides are named after the corner they face.
    let (a, b, c) = (vb.dist(vc), va.dist(vc), va.dist(vb));
    let gamma = law_of_cosines_angle(a, b, c);
    f.tri(plot.pt(va), plot.pt(vb), plot.pt(vc), SHADE);
    polyline(f, plot, &[va, vb, vc, va], 4.0, INK);
    for (v, p, q) in [(va, vb, vc), (vb, vc, va), (vc, va, vb)] {
        angle_mark(f, plot, v, p, q);
    }
    // Each side is labelled with its length, pushed away from the middle.
    let middle = (va + vb + vc) / 3.0;
    for (p, q, side) in [(vb, vc, a), (va, vc, b), (va, vb, c)] {
        let m = (p + q) * 0.5;
        let (x, y) = plot.pt(m + (m - middle).normalize() * 0.45);
        let label = format!("{side:.2}");
        let x = x - f.text_width(2.5, &label) * 0.5;
        f.text(x, y - 9.0, 2.5, &label, INK);
    }
    let from_law = a * a + b * b - 2.0 * a * b * gamma.cos();
    let area = triangle_area(va, vb, vc);
    formula(
        f,
        &[
            "# THE TRIANGLE LAWS",
            "",
            "LAW OF COSINES",
            "C^2 = A^2 + B^2 - 2 A B COS C",
            "> SIDES A, B, C FACE CORNERS A, B, C. WITH C =",
            "> 90 DEGREES IT IS PYTHAGORAS.",
            "",
            &format!("A = {a:.2}    B = {b:.2}    C = {c:.2}"),
            &format!("ANGLE C = {:.1} DEG", rad_to_deg(gamma)),
            &format!("C^2 = {:.2},  A^2 + B^2 - 2AB COS C = {from_law:.2}", c * c),
            "",
            "LAW OF SINES",
            "A / SIN A = B / SIN B = C / SIN C = 2 R",
            &format!("R = ABC / (4 AREA) = {:.3}", circumradius(a, b, c)),
            &format!("AREA = |(B - A) X (C - A)| / 2 = {area:.3}"),
        ],
    );
}

/// Mode 1 — the tangent and secant read off the tangent line at (1, 0).
fn tangent(f: &mut Frame, plot: &Plot, pts: &mut [Vec2]) {
    let th = wrap_angle(pts[0].angle());
    pts[0] = unit_circle(th);
    let (s, c) = (th.sin(), th.cos());
    arc(f, plot, Vec2::ZERO, 1.0, 0.0, TAU, 2.5, INK);
    // The tangent at (1, 0), and the radius drawn out into a whole line.
    through(f, plot, Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0), 2.5, DIM);
    through(f, plot, Vec2::ZERO, pts[0], 2.5, DIM);
    let (tan, sec) = (s / c, 1.0 / c);
    let meet = Vec2::new(1.0, tan);
    if meet.y.abs() < 1.6 {
        seg(f, plot, Vec2::new(1.0, 0.0), meet, 6.0, Color::MAGENTA);
        seg(f, plot, Vec2::ZERO, meet, 4.0, Color::ORANGE);
        dot(f, plot, meet, 6.0, Color::ORANGE);
    }
    seg(f, plot, Vec2::ZERO, Vec2::new(1.0, 0.0), 6.0, Color::YELLOW);
    formula(
        f,
        &[
            "# TANGENT AND SECANT",
            "",
            "TAN(TH) = SIN / COS = OPP / ADJ",
            "SEC(TH) = 1 / COS(TH)",
            "1 + TAN^2(TH) = SEC^2(TH)",
            "",
            "> THE RADIUS, DRAWN OUT, MEETS THE TANGENT LINE",
            "> OF THE CIRCLE AT (1, 0): THE HEIGHT THERE IS",
            "> TAN (MAGENTA), THE DISTANCE FROM 0 IS SEC",
            "> (ORANGE). THE UNIT (YELLOW) CLOSES A RIGHT",
            "> TRIANGLE, SO 1 + TAN^2 = SEC^2 IS PYTHAGORAS.",
            "",
            &format!("TAN = {tan:.3}    SEC = {sec:.3}"),
            &format!(
                "1 + TAN^2 = {:.3}    SEC^2 = {:.3}",
                1.0 + tan * tan,
                sec * sec
            ),
            "",
            "> AT 90 DEGREES THE LINE IS PARALLEL TO THE",
            "> TANGENT: TAN IS UNDEFINED THERE.",
        ],
    );
}

/// Mode 3 — the height of a point going round a circle, unrolled as a wave.
fn unrolled(f: &mut Frame, plot: &Plot, ui: &mut Ui) {
    let th = sweep(ui, f, 0.08) * TAU;
    let (s, _) = (th.sin(), th.cos());
    let (center, r, base) = (Vec2::new(0.0, 0.9), 1.3, -2.0);
    let at = |theta: f32| Vec2::new(-4.0 + 8.0 * theta / TAU, base + r * theta.sin());
    arc(f, plot, center, r, 0.0, TAU, 2.5, INK);
    seg(
        f,
        plot,
        Vec2::new(-4.0, base),
        Vec2::new(4.0, base),
        2.0,
        AXIS,
    );
    // The whole curve faint, the part already turned bright.
    let full: Vec<Vec2> = (0..=200).map(|k| at(TAU * k as f32 / 200.0)).collect();
    polyline(f, plot, &full, 1.5, DIM);
    let turned: Vec<Vec2> = (0..=60).map(|k| at(th * k as f32 / 60.0)).collect();
    polyline(f, plot, &turned, 4.5, Color::CYAN);
    let (on_circle, on_wave) = (center + Vec2::from_polar(r, th), at(th));
    seg(f, plot, center, on_circle, 3.0, INK);
    seg(f, plot, on_circle, on_wave, 2.0, DIM);
    seg(
        f,
        plot,
        Vec2::new(on_circle.x, center.y),
        on_circle,
        6.0,
        Color::CYAN,
    );
    seg(
        f,
        plot,
        Vec2::new(on_wave.x, base),
        on_wave,
        6.0,
        Color::CYAN,
    );
    dot(f, plot, on_circle, 7.0, Color::WHITE);
    dot(f, plot, on_wave, 7.0, Color::WHITE);
    let (r_one, phase) = sine_sum(0.6, 0.8);
    formula(
        f,
        &[
            "# FROM THE CIRCLE TO THE WAVE",
            "",
            "Y = SIN(TH)",
            "X = TH        ONE TURN = 2 PI = ONE PERIOD",
            "",
            "> THE HEIGHT OF A POINT GOING ROUND THE",
            "> CIRCLE, PLOTTED AGAINST THE ANGLE, IS THE",
            "> SINE CURVE. THAT IS WHERE SINE COMES FROM.",
            "",
            &format!("TH = {:.0} DEG    SIN = {s:.3}", rad_to_deg(th)),
            "",
            "SIN AND COS ADDED ARE STILL ONE SINE:",
            "A SIN(TH) + B COS(TH) = R SIN(TH + PH)",
            "R = SQRT(A^2 + B^2)    PH = ATAN2(B, A)",
            &format!(
                "0.6 SIN + 0.8 COS = {r_one:.3} SIN(TH + {:.1} DEG)",
                rad_to_deg(phase)
            ),
        ],
    );
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};

    use super::{
        circumradius, deg_to_rad, heron_area, law_of_cosines, law_of_cosines_angle, rad_to_deg,
        sine_sum, triangle_area, unit_circle, wrap_2pi, wrap_angle,
    };
    use crate::vector2::{Vec2, close};

    #[test]
    fn degrees_and_radians_round_trip() {
        for degrees in [-180.0, -45.0, 0.0, 30.0, 90.0, 360.0] {
            assert!(close(rad_to_deg(deg_to_rad(degrees)), degrees));
        }
        assert!(close(deg_to_rad(180.0), PI));
    }

    #[test]
    fn the_laws_on_a_right_triangle() {
        // 3-4-5.
        assert!(close(law_of_cosines(3.0, 4.0, FRAC_PI_2), 5.0));
        assert!(close(law_of_cosines_angle(3.0, 4.0, 5.0), FRAC_PI_2));
        // Any angle of an equilateral triangle.
        assert!(close(law_of_cosines_angle(1.0, 1.0, 1.0), PI / 3.0));
    }

    #[test]
    fn triangle_areas() {
        let (a, b, c) = (
            Vec2::new(0.0, 0.0),
            Vec2::new(4.0, 0.0),
            Vec2::new(0.0, 3.0),
        );
        assert!(close(triangle_area(a, b, c), 6.0));
        assert!(close(triangle_area(c, b, a), 6.0));
        assert!(close(heron_area(3.0, 4.0, 5.0), 6.0));
        assert!(close(circumradius(3.0, 4.0, 5.0), 2.5));
    }

    #[test]
    fn unit_circle_points_have_unit_length() {
        for k in 0..8 {
            let p = unit_circle(k as f32 / 8.0 * TAU);
            assert!(close(p.length(), 1.0));
        }
        assert!(close(unit_circle(0.0).x, 1.0));
    }

    #[test]
    fn wrapping_keeps_the_direction() {
        assert!(close(wrap_2pi(-0.5), TAU - 0.5));
        assert!(close(wrap_2pi(TAU + 1.0), 1.0));
        assert!(close(wrap_angle(1.5 * PI), -0.5 * PI));
        assert!(close(wrap_angle(PI), PI));
        assert!(close(wrap_angle(-PI), PI));
    }

    #[test]
    fn sine_plus_cosine_is_one_shifted_sine() {
        let (r, phase) = sine_sum(0.6, 0.8);
        assert!(close(r, 1.0));
        assert!(close(rad_to_deg(phase), 53.13));
        for k in 0..12 {
            let th = k as f32 / 12.0 * TAU;
            assert!(close(
                0.6 * th.sin() + 0.8 * th.cos(),
                r * (th + phase).sin()
            ));
        }
    }
}
