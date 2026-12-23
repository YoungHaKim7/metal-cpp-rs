//! Bézier curves — the 2nd-order (quadratic) and 3rd-order (cubic) curves
//! that font outlines, vector editors and animation packages are made of.
//!
//! ```text
//! quadratic     B(T) = (1-T)^2 P0 + 2 (1-T) T P1 + T^2 P2                       T in [0, 1]
//! cubic         B(T) = (1-T)^3 P0 + 3 (1-T)^2 T P1 + 3 (1-T) T^2 P2 + T^3 P3
//! Bernstein     B(T) = SUM B(I,N,T) PI,     B(I,N,T) = C(N,I) T^I (1-T)^(N-I)
//!                                                     (the weights: all >= 0, they sum to 1)
//! tangent       B'(T)  = 3 (1-T)^2 (P1-P0) + 6 (1-T) T (P2-P1) + 3 T^2 (P3-P2)
//! bend          B''(T) = 6 (1-T) (P2 - 2P1 + P0) + 6 T (P3 - 2P2 + P1)
//! curvature     K = (B' X B'') / |B'|^3
//! de Casteljau  LERP(A, B, T) = A + (B - A) T. Replace every edge of the
//!               control polygon by the point that lerps it at T, then do the
//!               same to the new row: each row is one point shorter, the last
//!               one is B(T).
//! split at T    left  = the first point of every de Casteljau row,
//!               right = the last point of every row, reversed
//! elevation     P0 P1 P2 (order 2) is the same curve as the cubic
//!               P0,  P0 + 2/3 (P1 - P0),  P2 + 2/3 (P1 - P2),  P2
//! arc length    no closed form: sum the chords of a finely sampled polyline
//! ```
//!
//! Worth remembering: the curve starts at the first control point and ends
//! at the last, is pulled toward — but never reaches — the inner control
//! points, stays inside the convex hull of all of them, and transforms with
//! them (transform the points, get the transformed curve).

use crate::{
    DIM, INK, Plot, Ui, dot, formula, grid,
    gui::{Color, Frame},
    handle, polyline, seg, sweep,
    vector2::Vec2,
};

/// Cumulative chord lengths of a polyline — the table every "move along
/// this curve at constant speed" is looked up in.
#[derive(Clone, Debug, PartialEq)]
pub struct ArcLength {
    s: Vec<f32>,
}

impl ArcLength {
    /// Measure `points` from its first point.
    pub fn of_polyline(points: &[Vec2]) -> ArcLength {
        let mut s = Vec::with_capacity(points.len());
        s.push(0.0);
        for pair in points.windows(2) {
            s.push(s[s.len() - 1] + pair[0].dist(pair[1]));
        }
        ArcLength { s }
    }

    /// Where `distance` from the start lands: an index into the polyline,
    /// fractional between two points.
    pub fn at(&self, distance: f32) -> f32 {
        if self.s.len() < 2 {
            return 0.0;
        }
        let d = distance.clamp(0.0, self.total());
        // The first entry past `d` ends the piece that holds it.
        let end = self
            .s
            .partition_point(|&v| v < d)
            .max(1)
            .min(self.s.len() - 1);
        let start = end - 1;
        let (s0, s1) = (self.s[start], self.s[end]);
        if s1 <= s0 {
            return start as f32;
        }
        start as f32 + (d - s0) / (s1 - s0)
    }

    /// The point `distance` along the polyline that built the table.
    pub fn point(&self, points: &[Vec2], distance: f32) -> Vec2 {
        if points.is_empty() {
            return Vec2::ZERO;
        }
        // `k` is a fractional index: blend the two points around it.
        let k = self.at(distance);
        let i = (k as usize).min(points.len() - 1);
        let j = (i + 1).min(points.len() - 1);
        points[i].lerp(points[j], k - i as f32)
    }

    /// Length of the whole polyline.
    pub fn total(&self) -> f32 {
        self.s.last().copied().unwrap_or(0.0)
    }
}

/// Bernstein basis `B(i, n, t) = C(n, i) t^i (1 - t)^(n-i)`: the weight of
/// control point `i` in a Bézier curve of order `n`.
pub fn bernstein(n: usize, i: usize, t: f32) -> f32 {
    // C(n, i) = C(n, i - 1) * (n - i + 1) / i
    let mut choose = 1.0;
    for k in 0..i {
        choose *= (n - k) as f32 / (k + 1) as f32;
    }
    choose * t.powi(i as i32) * (1.0 - t).powi((n - i) as i32)
}

/// Cubic (order 3): the explicit formula.
pub fn cubic(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    let s = 1.0 - t;
    p0 * (s * s * s) + p1 * (3.0 * s * s * t) + p2 * (3.0 * s * t * t) + p3 * (t * t * t)
}

/// Second derivative of the cubic: the direction the tangent turns in.
pub fn cubic_bend(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    (p2 - p1 * 2.0 + p0) * (6.0 * (1.0 - t)) + (p3 - p2 * 2.0 + p1) * (6.0 * t)
}

/// Signed curvature of the cubic at `t`: `(B' X B'') / |B'|^3`.
pub fn cubic_curvature(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> f32 {
    let d = cubic_derivative(p0, p1, p2, p3, t);
    d.cross(cubic_bend(p0, p1, p2, p3, t)) / d.length().powi(3)
}

/// First derivative of the cubic: the tangent vector.
pub fn cubic_derivative(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    (p1 - p0) * (3.0 * (1.0 - t) * (1.0 - t))
        + (p2 - p1) * (6.0 * (1.0 - t) * t)
        + (p3 - p2) * (3.0 * t * t)
}

/// The point at `t` of a Bézier curve of any order, by de Casteljau — the
/// numerically stable way to evaluate one.
pub fn de_casteljau(points: &[Vec2], t: f32) -> Vec2 {
    de_casteljau_rows(points, t)
        .pop()
        .and_then(|row| row.first().copied())
        .unwrap_or(Vec2::ZERO)
}

/// Every de Casteljau row at `t`: the control polygon, then the lerps of
/// the row before, down to the single point `B(t)`.
pub fn de_casteljau_rows(points: &[Vec2], t: f32) -> Vec<Vec<Vec2>> {
    let mut rows = vec![points.to_vec()];
    while rows.last().is_some_and(|row| row.len() > 1) {
        let next: Vec<Vec2> = rows[rows.len() - 1]
            .windows(2)
            .map(|pair| pair[0].lerp(pair[1], t))
            .collect();
        rows.push(next);
    }
    rows
}

/// The quadratic raised to a cubic with the same shape: degree elevation.
pub fn elevate(p0: Vec2, p1: Vec2, p2: Vec2) -> [Vec2; 4] {
    [
        p0,
        p0 + (p1 - p0) * (2.0 / 3.0),
        p2 + (p1 - p2) * (2.0 / 3.0),
        p2,
    ]
}

/// Sample a Bézier curve of any order into a polyline, ready to draw or
/// to measure.
pub fn flatten(points: &[Vec2], samples: usize) -> Vec<Vec2> {
    let samples = samples.max(1);
    (0..=samples)
        .map(|k| de_casteljau(points, k as f32 / samples as f32))
        .collect()
}

/// No option on this page: `t` is on the slider.
pub fn option(_mode: usize) -> Option<(&'static str, &'static [&'static str])> {
    None
}

/// The control points a fresh copy of the page starts with.
pub fn points() -> Vec<Vec2> {
    vec![
        Vec2::new(1.0, 1.5),
        Vec2::new(2.5, 8.5),
        Vec2::new(8.5, 8.5),
        Vec2::new(10.5, 1.5),
    ]
}

/// Quadratic (order 2): the explicit formula.
pub fn quad(p0: Vec2, p1: Vec2, p2: Vec2, t: f32) -> Vec2 {
    let s = 1.0 - t;
    p0 * (s * s) + p1 * (2.0 * s * t) + p2 * (t * t)
}

/// First derivative of the quadratic.
pub fn quad_derivative(p0: Vec2, p1: Vec2, p2: Vec2, t: f32) -> Vec2 {
    (p1 - p0) * (2.0 * (1.0 - t)) + (p2 - p1) * (2.0 * t)
}

/// The slider is `t` in every mode.
pub fn slider(_mode: usize) -> &'static str {
    "T"
}

/// Split a Bézier curve at `t` into two of the same order: `(left, right)`.
pub fn split(points: &[Vec2], t: f32) -> (Vec<Vec2>, Vec<Vec2>) {
    let rows = de_casteljau_rows(points, t);
    let left: Vec<Vec2> = rows.iter().map(|row| row[0]).collect();
    let right: Vec<Vec2> = rows.iter().rev().map(|row| row[row.len() - 1]).collect();
    (left, right)
}

/// The quadratic mode has no use for the fourth control point.
pub fn used(mode: usize) -> u16 {
    if mode == 0 { 0b0111 } else { 0b1111 }
}

/// The world rectangle, the same in every mode.
pub fn world(_mode: usize) -> [Vec2; 2] {
    [Vec2::new(-1.0, -1.0), Vec2::new(11.5, 10.0)]
}

/// Page — the four handles are the control points; the slider is `t`.
pub fn page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2], ui: &mut Ui) {
    let controls = [pts[0], pts[1], pts[2], pts[3]];
    let t = sweep(ui, f, 0.25);
    grid(f, plot, 1.0);
    match ui.mode {
        0 => quad_page(f, plot, &controls, t),
        1 => cubic_page(f, plot, &controls, t),
        2 => casteljau_page(f, plot, &controls, t),
        _ => split_page(f, plot, &controls, t),
    }
    for (i, name) in ["P0", "P1", "P2", "P3"].iter().enumerate() {
        if i < 3 || ui.mode != 0 {
            handle(f, plot, controls[i], name, Color::CYAN);
        }
    }
}

/// The de Casteljau construction at `t`: every row of lerps with its points.
fn construction(f: &mut Frame, plot: &Plot, rows: &[Vec<Vec2>]) {
    for row in rows.iter().skip(1) {
        polyline(f, plot, row, 3.0, Color::ORANGE);
        for p in row.iter().copied() {
            dot(f, plot, p, 5.0, Color::ORANGE);
        }
    }
    if let Some(last) = rows.last().and_then(|row| row.first()).copied() {
        dot(f, plot, last, 9.0, Color::WHITE);
    }
}

/// Mode 2 — the construction that evaluates a curve of any order.
fn casteljau_page(f: &mut Frame, plot: &Plot, controls: &[Vec2; 4], t: f32) {
    polyline(f, plot, controls, 2.5, DIM);
    polyline(f, plot, &flatten(controls, 72), 2.5, INK);
    let rows = de_casteljau_rows(controls, t);
    construction(f, plot, &rows);
    let (x, y) = (rows[3][0].x, rows[3][0].y);
    formula(
        f,
        &[
            "# DE CASTELJAU",
            "",
            "LERP(A, B, T) = A + (B - A) T",
            "",
            "> TAKE THE CONTROL POLYGON AND REPLACE EVERY SEGMENT",
            "> BY THE POINT THAT LERPS IT AT T (ORANGE). REPEAT ON",
            "> THE NEW ROW: EACH ROW IS ONE POINT SHORTER, AND THE",
            "> LAST POINT IS B(T).",
            "> IT WORKS FOR ANY ORDER AND IS NUMERICALLY STABLE, SO",
            "> THIS IS HOW A CURVE IS USUALLY EVALUATED.",
            "",
            &format!("T = {t:.2}"),
            &format!("B(T) = ({x:.2}, {y:.2})"),
        ],
    );
}

/// Mode 1 — the cubic with its tangent, normal and curvature.
fn cubic_page(f: &mut Frame, plot: &Plot, c: &[Vec2; 4], t: f32) {
    polyline(f, plot, c, 2.5, DIM);
    let curve = flatten(c, 72);
    polyline(f, plot, &curve, 5.0, Color::CYAN);
    let (point, direction) = (
        cubic(c[0], c[1], c[2], c[3], t),
        cubic_derivative(c[0], c[1], c[2], c[3], t),
    );
    tangent(f, plot, point, direction, Color::GREEN);
    tangent(f, plot, point, direction.perp(), Color::MAGENTA);
    let (length, k) = (
        ArcLength::of_polyline(&curve).total(),
        cubic_curvature(c[0], c[1], c[2], c[3], t),
    );
    formula(
        f,
        &[
            "# CUBIC (3RD ORDER)",
            "",
            "B(T) = (1-T)^3 P0 + 3 (1-T)^2 T P1",
            "     + 3 (1-T) T^2 P2 + T^3 P3",
            "",
            "> THE FOUR WEIGHTS ARE THE BERNSTEIN POLYNOMIALS:",
            "B0 = (1-T)^3       B1 = 3T (1-T)^2",
            "B2 = 3T^2 (1-T)    B3 = T^3",
            "",
            "B'(T)  = 3 (1-T)^2 (P1-P0) + 6 (1-T) T (P2-P1)",
            "       + 3 T^2 (P3-P2)",
            "B''(T) = 6 (1-T) (P2 - 2P1 + P0) + 6 T (P3 - 2P2 + P1)",
            "CURVATURE  K = (B' X B'') / |B'|^3",
            "",
            &format!("T = {t:.2}    K = {k:.3}"),
            &format!("ARC LENGTH = {length:.3}"),
            "> GREEN: THE TANGENT B'(T). MAGENTA: ITS NORMAL.",
        ],
    );
}

/// Mode 0 — the quadratic, its construction, and the same curve raised to
/// a cubic.
fn quad_page(f: &mut Frame, plot: &Plot, controls: &[Vec2; 4], t: f32) {
    let [p0, p1, p2, _] = *controls;
    let poly = [p0, p1, p2];
    polyline(f, plot, &poly, 2.5, DIM);
    polyline(f, plot, &flatten(&poly, 60), 5.0, Color::YELLOW);
    for raised in elevate(p0, p1, p2) {
        dot(f, plot, raised, 5.0, Color::GREEN);
    }
    let rows = de_casteljau_rows(&poly, t);
    construction(f, plot, &rows);
    tangent(
        f,
        plot,
        quad(p0, p1, p2, t),
        quad_derivative(p0, p1, p2, t),
        Color::GREEN,
    );
    let (x, y) = (rows[2][0].x, rows[2][0].y);
    formula(
        f,
        &[
            "# QUADRATIC (2ND ORDER)",
            "",
            "B(T) = (1-T)^2 P0 + 2 (1-T) T P1 + T^2 P2",
            "     = P0 + 2 (1-T) T (P1-P0) + T^2 (P2 - 2P1 + P0)",
            "B'(T) = 2 (1-T) (P1-P0) + 2 T (P2-P1)",
            "",
            "> STARTS AT P0, ENDS AT P2, PULLED TOWARD P1 WITHOUT",
            "> EVER REACHING IT, AND STAYS INSIDE THE TRIANGLE",
            "> P0 P1 P2. ORANGE: DE CASTELJAU AT T. GREEN: TANGENT.",
            "",
            &format!("T = {t:.2}    B(T) = ({x:.2}, {y:.2})"),
            "> THE FOUR GREEN DOTS ARE A CUBIC THAT DRAWS THE",
            "> SAME CURVE (SEE SPLIT + LENGTH).",
        ],
    );
}

/// Mode 3 — the curve cut in two at `t`, and what else the machinery gives.
fn split_page(f: &mut Frame, plot: &Plot, controls: &[Vec2; 4], t: f32) {
    let (left, right) = split(controls, t);
    polyline(f, plot, controls, 2.5, DIM);
    polyline(f, plot, &left, 3.0, Color::GREEN);
    polyline(f, plot, &right, 3.0, Color::ORANGE);
    polyline(f, plot, &flatten(&left, 36), 5.0, Color::GREEN);
    polyline(f, plot, &flatten(&right, 36), 5.0, Color::ORANGE);
    let length = ArcLength::of_polyline(&flatten(controls, 96)).total();
    formula(
        f,
        &[
            "# SPLIT, ELEVATE, MEASURE",
            "",
            "# SPLIT AT T",
            "LEFT  = FIRST POINT OF EVERY DE CASTELJAU ROW",
            "RIGHT = LAST POINT OF EVERY ROW, REVERSED",
            "> TWO CURVES OF THE SAME ORDER THAT TOGETHER DRAW",
            "> THE ORIGINAL (GREEN / ORANGE). THE RECIPE FOR",
            "> CUTTING A CURVE IN AN EDITOR, OR RECURSING TO DRAW IT.",
            "",
            "# DEGREE ELEVATION: QUADRATIC -> CUBIC",
            "C0 = P0      C3 = P2",
            "C1 = P0 + 2/3 (P1 - P0)      C2 = P2 + 2/3 (P1 - P2)",
            "",
            "# ARC LENGTH",
            "> NO CLOSED FORM: SUM THE CHORDS OF A FINELY",
            "> SAMPLED POLYLINE, THEN WALK IT BY ARC LENGTH",
            "> TO MOVE ALONG THE CURVE AT CONSTANT SPEED.",
            &format!("LENGTH = {length:.3}"),
        ],
    );
}

/// A line through `p`, along `direction` both ways.
fn tangent(f: &mut Frame, plot: &Plot, p: Vec2, direction: Vec2, color: Color) {
    let d = direction.normalize() * 1.4;
    seg(f, plot, p - d, p + d, 4.0, color);
}

#[cfg(test)]
mod tests {
    use super::{
        ArcLength, bernstein, cubic, cubic_bend, cubic_curvature, cubic_derivative, de_casteljau,
        elevate, flatten, quad, quad_derivative, split,
    };
    use crate::vector2::{Vec2, close, near};

    const P0: Vec2 = Vec2::new(0.0, 0.0);
    const P1: Vec2 = Vec2::new(1.0, 3.0);
    const P2: Vec2 = Vec2::new(4.0, 3.0);
    const P3: Vec2 = Vec2::new(5.0, 0.0);

    #[test]
    fn curves_run_end_to_end() {
        assert!(near(cubic(P0, P1, P2, P3, 0.0), P0));
        assert!(near(cubic(P0, P1, P2, P3, 1.0), P3));
        assert!(near(quad(P0, P1, P2, 0.0), P0));
        assert!(near(quad(P0, P1, P2, 1.0), P2));
        // Symmetric control points: the middle of the curve is the middle of the chord.
        assert!(near(cubic(P0, P1, P2, P3, 0.5), Vec2::new(2.5, 2.25)));
    }

    #[test]
    fn de_casteljau_agrees_with_the_formulas() {
        for k in 0..=10 {
            let t = k as f32 / 10.0;
            assert!(near(de_casteljau(&[P0, P1, P2], t), quad(P0, P1, P2, t)));
            assert!(near(
                de_casteljau(&[P0, P1, P2, P3], t),
                cubic(P0, P1, P2, P3, t)
            ));
            // And the cubic is its control points weighted by the Bernstein basis.
            let weights = [
                bernstein(3, 0, t),
                bernstein(3, 1, t),
                bernstein(3, 2, t),
                bernstein(3, 3, t),
            ];
            let weighted = P0 * weights[0] + P1 * weights[1] + P2 * weights[2] + P3 * weights[3];
            assert!(near(weighted, cubic(P0, P1, P2, P3, t)));
            assert!(close(weights.iter().sum(), 1.0));
        }
    }

    #[test]
    fn derivatives_match_the_slope_of_the_curve() {
        // Central differences, against the closed forms.
        let h = 5e-3;
        for k in 1..10 {
            let t = k as f32 / 10.0;
            let slope = (cubic(P0, P1, P2, P3, t + h) - cubic(P0, P1, P2, P3, t - h)) / (2.0 * h);
            let want = cubic_derivative(P0, P1, P2, P3, t);
            assert!(slope.dist(want) < 1e-2, "{slope:?} vs {want:?}");
            let turn = (cubic_derivative(P0, P1, P2, P3, t + h)
                - cubic_derivative(P0, P1, P2, P3, t - h))
                / (2.0 * h);
            let bend = cubic_bend(P0, P1, P2, P3, t);
            assert!(turn.dist(bend) < 1e-2, "{turn:?} vs {bend:?}");
            let qslope = (quad(P0, P1, P2, t + h) - quad(P0, P1, P2, t - h)) / (2.0 * h);
            assert!(qslope.dist(quad_derivative(P0, P1, P2, t)) < 1e-2);
        }
    }

    #[test]
    fn a_straight_curve_does_not_bend() {
        let (a, b, c, d) = (
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(2.0, 0.0),
            Vec2::new(3.0, 0.0),
        );
        assert!(close(cubic_curvature(a, b, c, d, 0.5), 0.0));
        assert!(near(cubic_bend(a, b, c, d, 0.5), Vec2::ZERO));
        assert!(close(
            ArcLength::of_polyline(&flatten(&[a, b, c, d], 200)).total(),
            3.0
        ));
    }

    #[test]
    fn elevation_does_not_change_the_curve() {
        let [c0, c1, c2, c3] = elevate(P0, P1, P2);
        assert!(near(c0, P0) && near(c3, P2));
        for k in 0..=10 {
            let t = k as f32 / 10.0;
            assert!(near(cubic(c0, c1, c2, c3, t), quad(P0, P1, P2, t)));
        }
    }

    #[test]
    fn splitting_gives_the_two_parts() {
        let (left, right) = split(&[P0, P1, P2, P3], 0.4);
        assert_eq!((left.len(), right.len()), (4, 4));
        let middle = cubic(P0, P1, P2, P3, 0.4);
        assert!(near(left[3], middle) && near(right[0], middle));
        assert!(near(left[0], P0) && near(right[3], P3));
        // The left part covers T in 0..0.4 of the original, the right part 0.4..1.
        for k in 0..=10 {
            let u = k as f32 / 10.0;
            let l = cubic(left[0], left[1], left[2], left[3], u);
            let r = cubic(right[0], right[1], right[2], right[3], u);
            assert!(near(l, cubic(P0, P1, P2, P3, 0.4 * u)));
            assert!(near(r, cubic(P0, P1, P2, P3, 0.4 + 0.6 * u)));
        }
    }

    #[test]
    fn arc_length_walks_at_constant_speed() {
        let line = [
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 0.0),
            Vec2::new(4.0, 0.0),
            Vec2::new(6.0, 0.0),
        ];
        let table = ArcLength::of_polyline(&line);
        assert!(close(table.total(), 6.0));
        assert!(close(table.at(3.0), 1.5));
        assert!(near(table.point(&line, 3.0), Vec2::new(3.0, 0.0)));
        assert!(near(table.point(&line, 6.0), Vec2::new(6.0, 0.0)));
        // Past the end it stops at the end.
        assert!(close(table.at(100.0), 3.0));
        assert!(near(table.point(&line, 100.0), Vec2::new(6.0, 0.0)));
        // Degenerate tables do not panic.
        assert_eq!(ArcLength::of_polyline(&[]).at(1.0), 0.0);
        assert!(near(ArcLength::of_polyline(&[P1]).point(&[P1], 5.0), P1));
    }
}
