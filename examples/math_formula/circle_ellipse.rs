//! Circles, ellipses and arcs as parametric equations — and how a circle
//! meets the Bézier curves that draw it.
//!
//! ```text
//! circle          X = CX + R COS(T)          Y = CY + R SIN(T)          T in [0, 2 PI)
//!                 (X - CX)^2 + (Y - CY)^2 = R^2                         the same curve, implicit
//! ellipse         X = CX + A COS(T)          Y = CY + B SIN(T)          A = B: a circle
//!                 ((X - CX) / A)^2 + ((Y - CY) / B)^2 = 1
//! tilted          take (A COS T, B SIN T) and rotate it by the tilt angle
//! arc             TH0 <= T <= TH1,   sweep = TH1 - TH0 (counter-clockwise)
//!                 arc length = R * sweep        chord = 2 R SIN(sweep / 2)
//!                 sector area = R^2 * sweep / 2
//! circumference   C = 2 PI R          C ~ PI (3 (A + B) - SQRT((3A + B) (A + 3B)))   (Ramanujan)
//! area            PI R^2               PI A B
//! tessellation    n segments with a gap of at most e:   n = 2 PI / (2 ACOS(1 - e / R))
//! 3-point circle  D  = 2 (AX (BY - CY) + BX (CY - AY) + CX (AY - BY))
//!                 UX = (|A|^2 (BY - CY) + |B|^2 (CY - AY) + |C|^2 (AY - BY)) / D
//!                 UY = (|A|^2 (CX - BX) + |B|^2 (AX - CX) + |C|^2 (BX - AX)) / D     R = |A - U|
//!                 D = 0: the points lie on a line.   Also R = ABC / (4 * triangle area).
//! circle as a     a cubic can only approximate one. For an arc of angle TH:
//! cubic               K = 4/3 TAN(TH / 4)
//!                     C0 = P0         C3 = P3           (the arc's ends)
//!                     C1 = C0 + K R PERP(U0)            C2 = C3 - K R PERP(U1)
//!                 with U0, U1 the unit directions from the center to the ends. A quarter
//!                 circle is the familiar      KAPPA = 4 (SQRT 2 - 1) / 3 = 0.5523
//! exact with a    a weighted ("rational") quadratic: W = COS(TH / 2), P1 where the
//! rational          tangents at the ends meet,
//! quadratic         B(T) = ((1-T)^2 P0 + 2 (1-T) T W P1 + T^2 P2)
//!                         / ((1-T)^2 + 2 (1-T) T W + T^2)
//! ```

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::{
    DIM, INK, Plot, Ui, arc,
    bezier_curve::{cubic, flatten},
    dot, formula, grid,
    gui::{Color, Frame},
    handle, polyline, seg, sweep, through,
    trigonometry::{deg_to_rad, rad_to_deg, wrap_2pi},
    vector2::Vec2,
};

/// `4 (sqrt 2 - 1) / 3`: the handle length of a quarter circle, as a
/// fraction of the radius.
pub const KAPPA: f32 = 0.552_284_8;

/// Polygon side counts for the up / down option.
pub const SEGMENTS: [&str; 12] = [
    "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
];

/// The sector in the arc picture.
const SHADE: Color = Color::rgb(0.10, 0.22, 0.30);

/// Arc angles for the up / down option.
pub const SWEEPS: [&str; 12] = [
    "15 DEG", "30 DEG", "45 DEG", "60 DEG", "75 DEG", "90 DEG", "105 DEG", "120 DEG", "135 DEG",
    "150 DEG", "165 DEG", "180 DEG",
];

/// Points along a circular arc: from `start` through `sweep` radians, in
/// `segments` pieces (`segments + 1` points).
pub fn arc_points(center: Vec2, radius: f32, start: f32, sweep: f32, segments: usize) -> Vec<Vec2> {
    let segments = segments.max(1);
    (0..=segments)
        .map(|k| circle_point(center, radius, start + sweep * k as f32 / segments as f32))
        .collect()
}

/// The center and radius of the circle through three points (`None` when
/// they lie on a line).
pub fn circle_from_3_points(a: Vec2, b: Vec2, c: Vec2) -> Option<(Vec2, f32)> {
    let squared = |p: Vec2| p.length_sq();
    // Twice the signed area of the triangle: zero when the points are collinear.
    let d = 2.0 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y));
    if d.abs() < 1e-9 {
        return None;
    }
    let ux = (squared(a) * (b.y - c.y) + squared(b) * (c.y - a.y) + squared(c) * (a.y - b.y)) / d;
    let uy = (squared(a) * (c.x - b.x) + squared(b) * (a.x - c.x) + squared(c) * (b.x - a.x)) / d;
    let center = Vec2::new(ux, uy);
    Some((center, a.dist(center)))
}

/// A point on a circle: `(cx + r cos t, cy + r sin t)`.
pub fn circle_point(center: Vec2, radius: f32, angle: f32) -> Vec2 {
    center + Vec2::from_polar(radius, angle)
}

/// The four control points of the cubic Bézier that approximates a
/// circular arc.
pub fn cubic_arc(center: Vec2, radius: f32, start: f32, sweep: f32) -> [Vec2; 4] {
    let (u0, u1) = (
        Vec2::from_polar(1.0, start),
        Vec2::from_polar(1.0, start + sweep),
    );
    let k = cubic_arc_kappa(sweep) * radius;
    [
        center + u0 * radius,
        center + u0 * radius + u0.perp() * k,
        center + u1 * radius - u1.perp() * k,
        center + u1 * radius,
    ]
}

/// How far the cubic's handles reach, as a fraction of the radius:
/// `4/3 tan(sweep / 4)`.
pub fn cubic_arc_kappa(sweep: f32) -> f32 {
    4.0 / 3.0 * (sweep * 0.25).tan()
}

/// Ramanujan's approximation of the circumference of an ellipse.
pub fn ellipse_circumference(a: f32, b: f32) -> f32 {
    PI * (3.0 * (a + b) - ((3.0 * a + b) * (a + 3.0 * b)).sqrt())
}

/// A point on an ellipse with half-axes `a` (along x) and `b` (along y),
/// tilted by `rotation`.
pub fn ellipse_point(center: Vec2, a: f32, b: f32, rotation: f32, angle: f32) -> Vec2 {
    center + Vec2::new(a * angle.cos(), b * angle.sin()).rotated(rotation)
}

/// UP / DOWN: the polygon's side count, or the sweep of the Bézier arc.
pub fn option(mode: usize) -> Option<(&'static str, &'static [&'static str])> {
    match mode {
        0 => Some(("SEGMENTS", &SEGMENTS)),
        2 => Some(("SWEEP", &SWEEPS)),
        _ => None,
    }
}

/// Page — the same three handles all through: the center, and two points
/// that set a radius or an angle.
pub fn page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2], ui: &mut Ui) {
    grid(f, plot, 1.0);
    match ui.mode {
        0 => shapes_page(f, plot, pts, ui),
        1 => arc_page(f, plot, pts),
        2 => bezier_page(f, plot, pts, ui.opt),
        _ => three_point_page(f, plot, pts),
    }
    let names: &[(usize, &str)] = if ui.mode == 2 {
        &[(0, "O")]
    } else {
        &[(0, "O"), (1, "A"), (2, "B")]
    };
    for &(i, name) in names {
        handle(f, plot, pts[i], name, Color::CYAN);
    }
}

/// The handles a fresh copy of the page starts with.
pub fn points() -> Vec<Vec2> {
    vec![
        Vec2::new(0.0, 0.0),
        Vec2::new(4.0, 2.5),
        Vec2::new(-1.32, 2.11),
    ]
}

/// A point on the exact, weighted quadratic arc: `a` and `c` are the arc's
/// ends, `b` where their tangents meet, `weight` is `cos(sweep / 2)`.
pub fn rational_arc_point(a: Vec2, b: Vec2, c: Vec2, weight: f32, t: f32) -> Vec2 {
    let s = 1.0 - t;
    let middle = 2.0 * s * t * weight;
    (a * (s * s) + b * middle + c * (t * t)) / (s * s + middle + t * t)
}

/// How many straight segments draw a circle of this `radius` with no gap
/// deeper than `sagitta`.
pub fn segments_for_sagitta(radius: f32, sagitta: f32) -> usize {
    let angle = 2.0 * (1.0 - sagitta / radius).clamp(-1.0, 1.0).acos();
    (TAU / angle).ceil().max(3.0) as usize
}

/// The slider is the turning angle on the first mode only.
pub fn slider(mode: usize) -> &'static str {
    if mode == 0 { "ANGLE" } else { "" }
}

/// The Bézier arc has a fixed radius, so only its center is a handle.
pub fn used(mode: usize) -> u16 {
    if mode == 2 { 0b0001 } else { 0b0111 }
}

/// The world rectangle, the same in every mode.
pub fn world(_mode: usize) -> [Vec2; 2] {
    [Vec2::new(-7.0, -6.5), Vec2::new(7.0, 6.5)]
}

/// Mode 1 — an arc between two draggable angles, with its chord and sector.
fn arc_page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2]) {
    let center = pts[0];
    let radius = center.dist(pts[1]).max(0.05);
    let (start, end) = ((pts[1] - center).angle(), (pts[2] - center).angle());
    pts[1] = center + Vec2::from_polar(radius, start);
    pts[2] = center + Vec2::from_polar(radius, end);
    let sweep = wrap_2pi(end - start);
    arc(f, plot, center, radius, 0.0, TAU, 2.0, DIM);
    // The sector: a fan from the center.
    let fan = arc_points(center, radius, start, sweep, 48);
    for pair in fan.windows(2) {
        f.tri(plot.pt(center), plot.pt(pair[0]), plot.pt(pair[1]), SHADE);
    }
    let (p0, p1) = (fan[0], fan[fan.len() - 1]);
    seg(f, plot, center, p0, 3.0, INK);
    seg(f, plot, center, p1, 3.0, INK);
    seg(f, plot, p0, p1, 4.5, Color::YELLOW);
    arc(f, plot, center, radius, start, sweep, 5.5, Color::CYAN);
    arc(
        f,
        plot,
        center,
        radius * 0.25,
        start,
        sweep,
        2.5,
        Color::ORANGE,
    );
    let (chord, area) = (
        2.0 * radius * (sweep * 0.5).sin(),
        radius * radius * sweep * 0.5,
    );
    formula(
        f,
        &[
            "# ARC",
            "",
            "X = CX + R COS(TH)        Y = CY + R SIN(TH)",
            "TH0 <= TH <= TH1          COUNTER-CLOCKWISE",
            "",
            "SWEEP = TH1 - TH0",
            "ARC LENGTH = R * SWEEP",
            "CHORD = 2 R SIN(SWEEP / 2)",
            "SECTOR AREA = R^2 * SWEEP / 2",
            "",
            "> CYAN: THE ARC. YELLOW: THE CHORD. SHADED: THE SECTOR.",
            "> IN RADIANS THESE ARE ONE-LINERS: A FULL TURN IS 2 PI,",
            "> SO ARC LENGTH = 2 PI R IS THE CIRCUMFERENCE.",
            "",
            &format!(
                "R = {radius:.2}    SWEEP = {:.1} DEG = {sweep:.3} RAD",
                rad_to_deg(sweep)
            ),
            &format!("ARC LENGTH = {:.3}    CHORD = {chord:.3}", radius * sweep),
            &format!("SECTOR AREA = {area:.3}"),
            "",
            "> DRAG THE HANDLES: A SETS THE RADIUS AND THE START",
            "> ANGLE, B THE END ANGLE.",
        ],
    );
}

/// Mode 2 — the true arc, the cubic that approximates it, and the weighted
/// quadratic that is exact.
fn bezier_page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2], opt: usize) {
    let (center, radius) = (pts[0], 4.0);
    let (sweep, start) = (deg_to_rad(15.0 * (opt as f32 + 1.0)), deg_to_rad(110.0));
    let ends = [
        circle_point(center, radius, start),
        circle_point(center, radius, start + sweep),
    ];
    let handles = cubic_arc(center, radius, start, sweep);
    // The tangents at the ends meet at a distance R / cos(sweep / 2).
    let weight = (sweep * 0.5).cos();
    let meet = center + Vec2::from_polar(radius / weight, start + sweep * 0.5);
    // Past a half turn the weight is negative and the meeting point is behind the arc.
    let finite = weight > 0.05;
    arc(f, plot, center, radius, 0.0, TAU, 1.5, DIM);
    arc(f, plot, center, radius, start, sweep, 6.5, INK);
    polyline(f, plot, &handles, 2.5, DIM);
    if finite {
        // Clipped to the plot: on a long arc the tangents meet far away.
        through(f, plot, ends[0], meet - ends[0], 2.0, DIM);
        through(f, plot, ends[1], meet - ends[1], 2.0, DIM);
    }
    polyline(f, plot, &flatten(&handles, 48), 2.5, Color::CYAN);
    for p in handles.iter().skip(1).take(2) {
        dot(f, plot, *p, 5.0, Color::CYAN);
    }
    if finite {
        let exact: Vec<Vec2> = (0..=48)
            .map(|k| rational_arc_point(ends[0], meet, ends[1], weight, k as f32 / 48.0))
            .collect();
        polyline(f, plot, &exact, 4.0, Color::YELLOW);
        dot(f, plot, meet, 6.0, Color::YELLOW);
    }
    let middle = cubic(handles[0], handles[1], handles[2], handles[3], 0.5);
    let error = (middle.dist(center) - radius) / radius;
    let k = cubic_arc_kappa(sweep);
    formula(
        f,
        &[
            "# A CIRCLE AS A BEZIER CURVE",
            "",
            "> A CUBIC CAN ONLY APPROXIMATE ONE. THE STANDARD WAY",
            "> TO APPROXIMATE AN ARC OF ANGLE TH:",
            "",
            "K = 4/3 TAN(TH / 4)",
            "C1 = C0 + K R PERP(U0)         C2 = C3 - K R PERP(U1)",
            "> C0 AND C3 ARE THE ENDS, U0 AND U1 THE UNIT DIRECTIONS",
            "> TO THEM FROM THE CENTER, PERP(U) TURNS U 90 DEGREES.",
            "",
            &format!("KAPPA = K(90 DEG) = 4 (SQRT 2 - 1) / 3 = {KAPPA:.4}"),
            "> THE NUMBER EVERY VECTOR EDITOR USES FOR A ROUND CORNER.",
            "> FOUR OF THEM IN A ROW DRAW A WHOLE CIRCLE.",
            "",
            "# EXACT: A WEIGHTED (RATIONAL) QUADRATIC",
            "W = COS(TH / 2),    P1 WHERE THE TANGENTS MEET",
            "B(T) = ((1-T)^2 P0 + 2 (1-T) T W P1 + T^2 P2)",
            "       / ((1-T)^2 + 2 (1-T) T W + T^2)",
            "",
            &format!(
                "SWEEP = {:.0} DEG    K = {k:.4}    W = {weight:.3}",
                rad_to_deg(sweep)
            ),
            &format!("CUBIC'S RADIAL ERROR AT ITS MIDDLE: {error:+.5} R"),
            "> WHITE: THE TRUE ARC. CYAN: THE CUBIC. YELLOW: THE",
            "> EXACT QUADRATIC. THE CUBIC IS WITHIN A FEW HUNDREDTHS",
            "> OF A PERCENT UP TO 120 DEGREES, SO LONGER ARCS ARE",
            "> DRAWN AS SEVERAL SHORTER ONES.",
            "",
            "> UP/DOWN CHANGES THE SWEEP. PAST 180 DEGREES THE WEIGHT",
            "> GOES NEGATIVE AND P1 RUNS OFF TO INFINITY.",
        ],
    );
}

/// Mode 0 — the circle and the ellipse the same equation makes, and the
/// polygon it becomes when sampled a few times.
fn shapes_page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2], ui: &mut Ui) {
    let center = pts[0];
    // The handles set the half-axes: A toward the first, B a quarter turn on.
    let a = center.dist(pts[1]).max(0.05);
    let b = center.dist(pts[2]).max(0.05);
    let rotation = (pts[1] - center).angle();
    pts[1] = center + Vec2::from_polar(a, rotation);
    pts[2] = center + Vec2::from_polar(b, rotation + FRAC_PI_2);
    let (sides, th) = (3 + ui.opt, sweep(ui, f, 0.15) * TAU);
    // The same equation, sampled `sides` times, is the polygon.
    let polygon = arc_points(center, a, 0.0, TAU, sides);
    polyline(f, plot, &polygon, 5.0, Color::CYAN);
    for p in polygon.iter().take(sides) {
        dot(f, plot, *p, 4.5, Color::CYAN);
    }
    arc(f, plot, center, a, 0.0, TAU, 2.0, INK);
    let ellipse: Vec<Vec2> = (0..=96)
        .map(|k| ellipse_point(center, a, b, rotation, TAU * k as f32 / 96.0))
        .collect();
    polyline(f, plot, &ellipse, 4.5, Color::YELLOW);
    // The same parameter, the same moment, on both curves.
    let (on_a, on_b) = (
        center + Vec2::from_polar(a, rotation),
        center + Vec2::from_polar(b, rotation + FRAC_PI_2),
    );
    let (on_circle, on_ellipse) = (
        circle_point(center, a, th),
        ellipse_point(center, a, b, rotation, th),
    );
    seg(f, plot, center, on_a, 2.0, DIM);
    seg(f, plot, center, on_b, 2.0, DIM);
    seg(f, plot, center, on_circle, 3.0, INK);
    seg(f, plot, center, on_ellipse, 3.0, INK);
    dot(f, plot, on_circle, 7.0, Color::WHITE);
    dot(f, plot, on_ellipse, 7.0, Color::WHITE);
    let gap = segments_for_sagitta(a, 0.02);
    formula(
        f,
        &[
            "# CIRCLE AND ELLIPSE",
            "",
            "CIRCLE     X = CX + R COS(T)     Y = CY + R SIN(T)",
            "ELLIPSE    X = CX + A COS(T)     Y = CY + B SIN(T)",
            "> A = B IS A CIRCLE. T IS THE PARAMETER: ONE TURN,",
            "> T = 0 .. 2 PI, DRAWS THE WHOLE CURVE. THE POLYGON",
            "> (CYAN) IS THE SAME EQUATION SAMPLED ONLY N TIMES.",
            "",
            "> A TILTED ELLIPSE IS (A COS T, B SIN T) ROTATED. ON AN",
            "> ELLIPSE T IS NOT THE GEOMETRIC ANGLE: THE SAME T",
            "> LANDS ON DIFFERENT RAYS OF THE CIRCLE AND THE ELLIPSE.",
            "",
            "C = 2 PI R         AREA = PI R^2         ELLIPSE AREA = PI A B",
            "C ~ PI (3 (A + B) - SQRT((3A + B) (A + 3B)))",
            "",
            &format!("A = {a:.2}    B = {b:.2}    T = {:.0} DEG", rad_to_deg(th)),
            &format!("POLYGON: {sides} SEGMENTS    CIRCLE: 96"),
            "N SEGMENTS FOR A GAP OF AT MOST E:",
            "  N = 2 PI / (2 ACOS(1 - E / R))",
            &format!("  R = {a:.2}, E = 0.02:   N = {gap}"),
        ],
    );
}

/// Mode 3 — the circle through three points, found from its chords.
fn three_point_page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2]) {
    let (a, b, c) = (pts[0], pts[1], pts[2]);
    match circle_from_3_points(a, b, c) {
        None => formula(
            f,
            &[
                "# CIRCLE THROUGH THREE POINTS",
                "",
                "> THESE THREE POINTS LIE ON A LINE, SO NO CIRCLE",
                "> PASSES THROUGH ALL OF THEM: IN THE FORMULA BELOW",
                "> D, TWICE THE AREA OF THE TRIANGLE, IS ZERO.",
                "> DRAG ONE OF THEM OFF THE LINE.",
            ],
        ),
        Some((center, radius)) => {
            // The perpendicular bisectors of two chords meet at the center.
            for (p, q) in [(a, b), (b, c)] {
                let (mid, dir) = ((p + q) * 0.5, (q - p).perp());
                through(f, plot, mid, dir, 1.5, DIM);
                seg(f, plot, p, q, 2.5, DIM);
                dot(f, plot, mid, 4.0, DIM);
            }
            arc(f, plot, center, radius, 0.0, TAU, 4.5, Color::CYAN);
            seg(f, plot, center, a, 3.5, Color::YELLOW);
            dot(f, plot, center, 6.5, Color::WHITE);
            formula(
                f,
                &[
                    "# CIRCLE THROUGH THREE POINTS",
                    "",
                    "> THE CENTER IS WHERE THE PERPENDICULAR BISECTORS OF",
                    "> THE CHORDS MEET (THE DIM LINES). IN ONE FORMULA:",
                    "",
                    "D  = 2 (AX (BY - CY) + BX (CY - AY) + CX (AY - BY))",
                    "UX = (|A|^2 (BY - CY) + |B|^2 (CY - AY)",
                    "     + |C|^2 (AY - BY)) / D",
                    "UY = (|A|^2 (CX - BX) + |B|^2 (AX - CX)",
                    "     + |C|^2 (BX - AX)) / D",
                    "R  = |A - U|",
                    "",
                    "> D IS TWICE THE SIGNED AREA OF THE TRIANGLE ABC. IT",
                    "> IS ZERO WHEN THE POINTS LIE ON A LINE.",
                    "",
                    &format!("CENTER U = ({:.2}, {:.2})", center.x, center.y),
                    &format!("R = {radius:.3}"),
                    "",
                    "R = ABC / (4 * AREA OF TRIANGLE ABC)",
                ],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};

    use super::{
        KAPPA, arc_points, circle_from_3_points, circle_point, cubic_arc, cubic_arc_kappa,
        ellipse_circumference, ellipse_point, rational_arc_point, segments_for_sagitta,
    };
    use crate::bezier_curve::cubic;
    use crate::vector2::{Vec2, close, near};

    #[test]
    fn points_on_a_circle_are_a_radius_from_the_center() {
        let (c, r) = (Vec2::new(2.0, -1.0), 3.0);
        assert!(near(circle_point(c, r, 0.0), c + Vec2::new(r, 0.0)));
        assert!(near(circle_point(c, r, FRAC_PI_2), c + Vec2::new(0.0, r)));
        let arc = arc_points(c, r, 0.4, 2.0, 25);
        assert_eq!(arc.len(), 26);
        for p in &arc {
            assert!(close(p.dist(c), r));
        }
        assert!(near(arc[0], circle_point(c, r, 0.4)));
        assert!(near(arc[25], circle_point(c, r, 2.4)));
    }

    #[test]
    fn an_ellipse_with_equal_axes_is_a_circle() {
        let c = Vec2::new(1.0, 1.0);
        for k in 0..8 {
            let th = k as f32 / 8.0 * TAU;
            assert!(near(
                ellipse_point(c, 2.0, 2.0, 0.7, th),
                circle_point(c, 2.0, th + 0.7)
            ));
        }
        // A quarter turn of the tilt puts the long axis along y.
        assert!(near(
            ellipse_point(Vec2::ZERO, 4.0, 1.0, 0.0, 0.0),
            Vec2::new(4.0, 0.0)
        ));
        assert!(near(
            ellipse_point(Vec2::ZERO, 4.0, 1.0, FRAC_PI_2, 0.0),
            Vec2::new(0.0, 4.0)
        ));
        assert!(close(ellipse_circumference(2.0, 2.0), 4.0 * PI));
    }

    #[test]
    fn a_quarter_circle_needs_the_kappa_handles() {
        let (c, r) = (Vec2::ZERO, 10.0);
        let [c0, c1, c2, c3] = cubic_arc(c, r, 0.0, FRAC_PI_2);
        assert!(near(c0, Vec2::new(r, 0.0)) && near(c3, Vec2::new(0.0, r)));
        assert!(near(c1, Vec2::new(r, KAPPA * r)));
        assert!(near(c2, Vec2::new(KAPPA * r, r)));
        assert!(close(cubic_arc_kappa(FRAC_PI_2), KAPPA));
    }

    #[test]
    fn the_cubic_arc_stays_close_to_the_circle() {
        let (c, r) = (Vec2::ZERO, 1.0);
        let worst = |sweep: f32| {
            let [c0, c1, c2, c3] = cubic_arc(c, r, 0.3, sweep);
            (0..=40)
                .map(|k| (cubic(c0, c1, c2, c3, k as f32 / 40.0).length() - r).abs())
                .fold(0.0f32, f32::max)
        };
        // A few hundredths of a percent for a quarter turn, ~0.15% for 120 degrees...
        assert!(worst(FRAC_PI_2) < 0.0005, "{}", worst(FRAC_PI_2));
        assert!(worst(2.0944) < 0.002, "{}", worst(2.0944));
        // ...and ~1.85% for a full semicircle, which is why long arcs are split.
        assert!(worst(PI) < 0.02, "{}", worst(PI));
        assert!(worst(PI) > 10.0 * worst(FRAC_PI_2));
    }

    #[test]
    fn the_weighted_quadratic_is_exact() {
        let (r, weight) = (2.0, (FRAC_PI_2 * 0.5).cos());
        let (a, b, c) = (Vec2::new(r, 0.0), Vec2::new(r, r), Vec2::new(0.0, r));
        assert!(near(rational_arc_point(a, b, c, weight, 0.0), a));
        assert!(near(rational_arc_point(a, b, c, weight, 1.0), c));
        let mut prev_angle = -1.0f32;
        for k in 0..=16 {
            let p = rational_arc_point(a, b, c, weight, k as f32 / 16.0);
            assert!(close(p.length(), r), "{p:?}");
            // Monotonic sweep across the quarter turn; midpoint sits at 45 degrees.
            assert!(p.angle() >= prev_angle);
            prev_angle = p.angle();
        }
        assert!(close(
            rational_arc_point(a, b, c, weight, 0.5).angle(),
            FRAC_PI_2 * 0.5
        ));
    }

    #[test]
    fn three_points_pin_down_a_circle() {
        let (center, r) = (Vec2::new(1.0, -2.0), 3.0);
        let [a, b, c] = [0.0, 2.0, 4.0].map(|th| circle_point(center, r, th));
        let (found, radius) = circle_from_3_points(a, b, c).expect("not collinear");
        assert!(near(found, center) && close(radius, r));
        // In any order.
        assert!(circle_from_3_points(c, a, b).is_some_and(|(p, q)| near(p, center) && close(q, r)));
        // Collinear points have no circle.
        assert!(
            circle_from_3_points(Vec2::ZERO, Vec2::new(1.0, 1.0), Vec2::new(3.0, 3.0)).is_none()
        );
    }

    #[test]
    fn the_segment_count_follows_the_allowed_gap() {
        // r = 4, e = 0.02: each segment spans 2 acos(1 - e/r) radians.
        assert_eq!(segments_for_sagitta(4.0, 0.02), 32);
        assert!(segments_for_sagitta(4.0, 0.2) < segments_for_sagitta(4.0, 0.02));
        // A gap larger than the diameter still gives a polygon.
        assert_eq!(segments_for_sagitta(1.0, 5.0), 3);
    }
}
