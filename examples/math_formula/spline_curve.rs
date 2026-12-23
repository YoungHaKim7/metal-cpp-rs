//! Splines — smooth curves *through* a list of points (a Bézier curve only
//! starts and ends on its control points).
//!
//! ```text
//! knot spacing      T(0) = 0,   T(I+1) = TI + |P(I+1) - PI|^ALPHA
//!                   alpha 0 = uniform,  0.5 = centripetal,  1 = chordal
//!
//! cubic Hermite     the segment P0 -> P1 with tangent vectors M0 and M1:
//!                   H(T) = H00 P0 + H10 M0 + H01 P1 + H11 M1
//!                   H00 = 2T^3 - 3T^2 + 1        H10 = T^3 - 2T^2 + T
//!                   H01 = -2T^3 + 3T^2          H11 = T^3 - T^2
//!
//! Catmull-Rom       a Hermite segment P1 -> P2 whose tangents come from the
//!                   neighbouring knots. Uniform spacing:
//!                       M1 = (P2 - P0) / 2            M2 = (P3 - P1) / 2
//!                   P(T) = (2P1 + (-P0 + P2) T + (2P0 - 5P1 + 4P2 - P3) T^2
//!                           + (-P0 + 3P1 - 3P2 + P3) T^3) / 2
//!                   With knot spacing, M1 is the two neighbouring slopes
//!                   DA = (P1 - P0) / (T1 - T0) and DB = (P2 - P1) / (T2 - T1),
//!                   weighted by the spans either side:
//!                       M1 = (T2 - T1) * ((T2 - T1) DA + (T1 - T0) DB) / (T2 - T0)
//!                   A tension c scales the tangents to (1 - c) (P2 - P0):
//!                   the cardinal spline (Catmull-Rom is c = 1/2). Kochanek-
//!                   Bartels splines add continuity and bias on top of that.
//!
//! natural cubic     the smoothest interpolant: a cubic per span, second
//!                   derivative continuous, no bend at the ends (S'' = 0).
//!                   Solve for the second derivatives M at the knots:
//!                       H(I-1) M(I-1) + 2 (H(I-1) + HI) MI + HI M(I+1)
//!                         = 6 ((Y(I+1) - YI) / HI - (YI - Y(I-1)) / H(I-1))
//!                   with HI = T(I+1) - TI and M0 = MN = 0. Then on span I,
//!                   with A = (T(I+1) - U) / HI and B = 1 - A:
//!                       S(U) = A YI + B Y(I+1)
//!                            + ((A^3 - A) MI + (B^3 - B) M(I+1)) HI^2 / 6
//!
//! uniform B-spline  a blending curve: it never reaches the control points,
//!                   but stays inside their convex hull:
//!                       P(T) = (   (1-T)^3 P0 + (3T^3 - 6T^2 + 4) P1
//!                               + (-3T^3 + 3T^2 + 3T + 1) P2 + T^3 P3 ) / 6
//!
//! Chaikin           corner cutting: replace every segment PI -> P(I+1) by
//!                       Q = 3/4 PI + 1/4 P(I+1)        R = 1/4 PI + 3/4 P(I+1)
//!                   and repeat. The polyline settles on a quadratic
//!                   uniform B-spline.
//! ```
//!
//! The two ways to pick tangents at a knot are the whole difference between
//! most "smooth through these points" curves: Hermite is the segment,
//! Catmull-Rom and the natural spline are recipes for its tangents, and the
//! B-spline trades interpolation for never overshooting.

use crate::{
    DIM, Plot, Ui,
    bezier_curve::ArcLength,
    dot, formula, grid,
    gui::{Color, Frame},
    handle, polyline, sweep,
    vector2::Vec2,
};

/// One colour per curve, in mode order.
const COLORS: [Color; 4] = [Color::CYAN, Color::YELLOW, Color::MAGENTA, Color::GREEN];

/// Rounds of Chaikin corner cutting for the up / down option.
pub const ROUNDS: [&str; 3] = ["1", "3", "5"];

/// Knot spacings for the up / down option: `alpha` 0, 0.5 and 1.
pub const SPACINGS: [&str; 3] = ["UNIFORM", "CENTRIPETAL", "CHORDAL"];

/// A natural cubic spline through a list of points: one cubic per span,
/// the second derivative continuous across the knots and zero at both ends.
#[derive(Clone, Debug, PartialEq)]
pub struct NaturalSpline {
    knots: Vec<f32>,
    points: Vec<Vec2>,
    /// Second derivative `S''` at every knot: the bend.
    bend: Vec<Vec2>,
}

impl NaturalSpline {
    /// The point at knot parameter `u` (clamped to the range of the knots).
    pub fn point(&self, u: f32) -> Vec2 {
        let n = self.knots.len();
        if n == 0 {
            return Vec2::ZERO;
        }
        if n == 1 {
            return self.points[0];
        }
        let u = u.clamp(self.knots[0], self.knots[n - 1]);
        // The span holding `u`; the last knot belongs to the last span.
        let i = self
            .knots
            .partition_point(|&k| k < u)
            .saturating_sub(1)
            .min(n - 2);
        let h = self.knots[i + 1] - self.knots[i];
        let a = (self.knots[i + 1] - u) / h;
        let b = 1.0 - a;
        let line = self.points[i] * a + self.points[i + 1] * b;
        let bend = self.bend[i] * (a * a * a - a) + self.bend[i + 1] * (b * b * b - b);
        line + bend * (h * h / 6.0)
    }

    /// The spline sampled into a polyline, `samples` points per span.
    pub fn polyline(&self, samples: usize) -> Vec<Vec2> {
        let samples = samples.max(1);
        let n = self.knots.len();
        let mut out = Vec::new();
        for i in 0..n.saturating_sub(1) {
            let (k0, k1) = (self.knots[i], self.knots[i + 1]);
            for k in 0..samples {
                out.push(self.point(k0 + (k1 - k0) * k as f32 / samples as f32));
            }
        }
        if n > 0 {
            out.push(self.points[n - 1]);
        }
        out
    }

    /// The natural cubic spline through `points`, the knots spaced by
    /// `alpha` (see [`knot_parameters`]). Solved once for x and once for y.
    pub fn through(points: &[Vec2], alpha: f32) -> NaturalSpline {
        // Coincident neighbours would make a zero-length span: drop them.
        let mut kept: Vec<Vec2> = Vec::with_capacity(points.len());
        for &p in points {
            if kept.last().is_none_or(|q| q.dist(p) > 1e-4) {
                kept.push(p);
            }
        }
        let knots = knot_parameters(&kept, alpha);
        let xs: Vec<f32> = kept.iter().map(|p| p.x).collect();
        let ys: Vec<f32> = kept.iter().map(|p| p.y).collect();
        let bend = second_derivatives(&knots, &xs)
            .into_iter()
            .zip(second_derivatives(&knots, &ys))
            .map(|(x, y)| Vec2::new(x, y))
            .collect();
        NaturalSpline {
            knots,
            points: kept,
            bend,
        }
    }
}

/// One span of the uniform cubic B-spline: the curve over `P1 -> P2`.
pub fn bspline(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    let (t2, t3) = (t * t, t * t * t);
    let weights = [
        (1.0 - t).powi(3),
        3.0 * t3 - 6.0 * t2 + 4.0,
        -3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0,
        t3,
    ];
    (p0 * weights[0] + p1 * weights[1] + p2 * weights[2] + p3 * weights[3]) / 6.0
}

/// A B-spline through every span of `points`.
pub fn bspline_chain(points: &[Vec2], closed: bool, samples: usize) -> Vec<Vec2> {
    chain(points, closed, samples, bspline)
}

/// One Catmull-Rom span: the segment `P1 -> P2`, knots spaced by `alpha`.
pub fn catmull_rom(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, alpha: f32, t: f32) -> Vec2 {
    let (m1, m2) = catmull_rom_tangents(p0, p1, p2, p3, alpha);
    hermite(p1, m1, p2, m2, t)
}

/// A Catmull-Rom curve through every point of `points`.
pub fn catmull_rom_chain(points: &[Vec2], alpha: f32, closed: bool, samples: usize) -> Vec<Vec2> {
    if alpha == 0.0 {
        chain(points, closed, samples, catmull_rom_uniform)
    } else {
        chain(points, closed, samples, |a, b, c, d, t| {
            catmull_rom(a, b, c, d, alpha, t)
        })
    }
}

/// The Hermite tangents at `P1` and `P2`: the slopes of the neighbouring
/// spans, weighted by the knot spans either side of the knot.
pub fn catmull_rom_tangents(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, alpha: f32) -> (Vec2, Vec2) {
    let t = knot_parameters(&[p0, p1, p2, p3], alpha);
    let (h0, h1, h2) = (t[1] - t[0], t[2] - t[1], t[3] - t[2]);
    let (da, db, dc) = ((p1 - p0) / h0, (p2 - p1) / h1, (p3 - p2) / h2);
    let m1 = (da * h1 + db * h0) * (h1 / (h0 + h1));
    let m2 = (db * h2 + dc * h1) * (h1 / (h1 + h2));
    (m1, m2)
}

/// One span of the textbook uniform Catmull-Rom: the polynomial itself.
pub fn catmull_rom_uniform(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    let (t2, t3) = (t * t, t * t * t);
    (p1 * 2.0
        + (p2 - p0) * t
        + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2
        + (p1 * 3.0 - p2 * 3.0 + p3 - p0) * t3)
        * 0.5
}

/// Chaikin corner cutting, `rounds` times over the whole polyline.
pub fn chaikin(points: &[Vec2], rounds: usize, closed: bool) -> Vec<Vec2> {
    let mut out = points.to_vec();
    for _ in 0..rounds {
        let n = out.len();
        if n < 2 {
            break;
        }
        let spans = if closed { n } else { n - 1 };
        let mut next = Vec::with_capacity(2 * spans + 2);
        if !closed {
            next.push(out[0]);
        }
        for i in 0..spans {
            let (a, b) = (out[i], out[(i + 1) % n]);
            next.push(a * 0.75 + b * 0.25);
            next.push(a * 0.25 + b * 0.75);
        }
        if !closed {
            next.push(out[n - 1]);
        }
        out = next;
    }
    out
}

/// The cubic Hermite segment from `p0` to `p1`, leaving with tangent `m0`
/// and arriving with tangent `m1` (per unit of `t`).
pub fn hermite(p0: Vec2, m0: Vec2, p1: Vec2, m1: Vec2, t: f32) -> Vec2 {
    let (t2, t3) = (t * t, t * t * t);
    p0 * (2.0 * t3 - 3.0 * t2 + 1.0)
        + m0 * (t3 - 2.0 * t2 + t)
        + p1 * (-2.0 * t3 + 3.0 * t2)
        + m1 * (t3 - t2)
}

/// Knot parameters from 0, each step the distance to the next point to the
/// power `alpha`: 0 = uniform, 0.5 = centripetal, 1 = chordal.
pub fn knot_parameters(points: &[Vec2], alpha: f32) -> Vec<f32> {
    if points.is_empty() {
        return Vec::new();
    }
    let mut knots = vec![0.0];
    for pair in points.windows(2) {
        // A floor keeps a coincident point from collapsing a span.
        let step = pair[0].dist(pair[1]).powf(alpha).max(1e-4);
        knots.push(knots[knots.len() - 1] + step);
    }
    knots
}

/// UP / DOWN: the knot spacing for the two interpolating curves, the number
/// of rounds for Chaikin. The uniform B-spline has nothing to change.
pub fn option(mode: usize) -> Option<(&'static str, &'static [&'static str])> {
    match mode {
        0 | 1 => Some(("KNOT SPACING", &SPACINGS)),
        3 => Some(("ROUNDS", &ROUNDS)),
        _ => None,
    }
}

/// Page — four curves through the same six draggable knots. The bright one
/// is the selected curve; the slider walks a dot along it at constant speed.
pub fn page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2], ui: &mut Ui) {
    let opt = ui.opt % 3;
    let (alpha, rounds) = ([0.0, 0.5, 1.0][opt], [1, 3, 5][opt]);
    grid(f, plot, 1.0);
    polyline(f, plot, pts, 2.5, DIM);
    let curves = [
        catmull_rom_chain(pts, alpha, false, 24),
        NaturalSpline::through(pts, alpha).polyline(24),
        bspline_chain(pts, false, 24),
        chaikin(pts, rounds, false),
    ];
    for (i, curve) in curves.iter().enumerate() {
        let on = i == ui.mode;
        polyline(
            f,
            plot,
            curve,
            if on { 5.0 } else { 1.5 },
            if on { COLORS[i] } else { DIM },
        );
    }
    let picked = &curves[ui.mode];
    let table = ArcLength::of_polyline(picked);
    let walker = table.point(picked, sweep(ui, f, 0.12) * table.total());
    dot(f, plot, walker, 9.0, Color::WHITE);
    for (i, p) in pts.iter().enumerate() {
        handle(f, plot, *p, &format!("P{i}"), Color::CYAN);
    }
    let spacing = SPACINGS[opt];
    match ui.mode {
        0 => formula(
            f,
            &[
                "# CATMULL-ROM SPLINE",
                "",
                "> A CUBIC HERMITE SPAN P1 -> P2 WHOSE TANGENTS COME",
                "> FROM THE NEIGHBOURING KNOTS:",
                "",
                "M1 = (P2 - P0) / 2            M2 = (P3 - P1) / 2",
                "P(T) = H00 P1 + H10 M1 + H01 P2 + H11 M2",
                "H00 = 2T^3 - 3T^2 + 1         H10 = T^3 - 2T^2 + T",
                "H01 = -2T^3 + 3T^2            H11 = T^3 - T^2",
                "",
                "> WITH KNOT SPACING, M1 IS THE TWO NEIGHBOURING",
                "> SLOPES DA = (P1-P0)/(T1-T0), DB = (P2-P1)/(T2-T1),",
                "> WEIGHTED BY THE SPANS:",
                "M1 = (T2 - T1) ((T2 - T1) DA + (T1 - T0) DB) / (T2 - T0)",
                "",
                &format!("ALPHA = {alpha:.1}    {spacing}"),
                "> PASSES THROUGH EVERY KNOT. CENTRIPETAL (ALPHA 0.5)",
                "> AVOIDS THE LOOPS A CURVE MAKES ON UNEVEN KNOTS.",
            ],
        ),
        1 => formula(
            f,
            &[
                "# NATURAL CUBIC SPLINE",
                "",
                "> THE SMOOTHEST CURVE THROUGH THE KNOTS: A CUBIC PER",
                "> SPAN, SECOND DERIVATIVE CONTINUOUS, NO BEND AT THE",
                "> ENDS (S'' = 0). SOLVE FOR THE BEND M AT EACH KNOT:",
                "",
                "H(I-1) M(I-1) + 2 (H(I-1) + HI) MI + HI M(I+1)",
                "  = 6 ((Y(I+1) - YI) / HI - (YI - Y(I-1)) / H(I-1))",
                "H(I) = T(I+1) - TI        M0 = MN = 0",
                "",
                "> THEN, ON SPAN I, WITH A = (T(I+1) - U) / HI, B = 1 - A:",
                "S(U) = A YI + B Y(I+1)",
                "     + ((A^3 - A) MI + (B^3 - B) M(I+1)) HI^2 / 6",
                "",
                &format!("ALPHA = {alpha:.1}    {spacing}"),
                "> SOLVED ONCE FOR X AND ONCE FOR Y. THE SYSTEM IS",
                "> TRIDIAGONAL: THE THOMAS ALGORITHM SOLVES IT IN ONE",
                "> PASS EACH WAY.",
            ],
        ),
        2 => formula(
            f,
            &[
                "# UNIFORM CUBIC B-SPLINE",
                "",
                "P(T) = (   (1-T)^3 P0 + (3T^3 - 6T^2 + 4) P1",
                "        + (-3T^3 + 3T^2 + 3T + 1) P2 + T^3 P3 ) / 6",
                "",
                "> A BLENDING CURVE, NOT AN INTERPOLATING ONE: IT NEVER",
                "> REACHES THE CONTROL POINTS. EACH POINT PULLS THE CURVE",
                "> TOWARD ITSELF WITH A WEIGHT THAT FALLS OFF OVER THREE",
                "> SPANS. AT A KNOT:  P = (P0 + 4 P1 + P2) / 6.",
                "> IT STAYS INSIDE THE CONVEX HULL OF THE POINTS AND",
                "> NEVER SWINGS PAST THE CONTROL POLYGON.",
            ],
        ),
        _ => {
            let count = curves[3].len();
            formula(
                f,
                &[
                    "# CHAIKIN CORNER CUTTING",
                    "",
                    "Q(I) = 3/4 PI + 1/4 P(I+1)",
                    "R(I) = 1/4 PI + 3/4 P(I+1)",
                    "",
                    "> REPLACE EVERY SEGMENT BY THESE TWO POINTS AND REPEAT.",
                    "> THE END POINTS ARE KEPT; THE POLYLINE SETTLES ON A",
                    "> QUADRATIC UNIFORM B-SPLINE.",
                    &format!(
                        "ROUNDS = {}    POINTS: {} -> {count}",
                        ROUNDS[opt],
                        pts.len()
                    ),
                ],
            )
        }
    }
}

/// The knots a fresh copy of the page starts with.
pub fn points() -> Vec<Vec2> {
    vec![
        Vec2::new(1.0, 2.0),
        Vec2::new(3.0, 8.0),
        Vec2::new(5.5, 3.0),
        Vec2::new(8.0, 8.5),
        Vec2::new(10.0, 2.0),
        Vec2::new(12.0, 6.0),
    ]
}

/// The slider walks the dot in every mode.
pub fn slider(_mode: usize) -> &'static str {
    "DOT"
}

/// Every knot is draggable in every mode.
pub fn used(_mode: usize) -> u16 {
    0b11_1111
}

/// The world rectangle, the same in every mode.
pub fn world(_mode: usize) -> [Vec2; 2] {
    [Vec2::new(-1.0, -1.0), Vec2::new(13.5, 10.0)]
}

/// `segment(P(I-1), PI, P(I+1), P(I+2))` sampled over every span. Past the
/// ends the knots repeat, or wrap round when `closed`.
fn chain(
    points: &[Vec2],
    closed: bool,
    samples: usize,
    segment: impl Fn(Vec2, Vec2, Vec2, Vec2, f32) -> Vec2,
) -> Vec<Vec2> {
    let n = points.len();
    if n < 2 {
        return points.to_vec();
    }
    let knot = |i: isize| {
        let k = if closed {
            i.rem_euclid(n as isize)
        } else {
            i.clamp(0, n as isize - 1)
        };
        points[k as usize]
    };
    let samples = samples.max(1);
    let spans = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(spans * samples + 1);
    for i in 0..spans {
        let (a, b, c, d) = (
            knot(i as isize - 1),
            knot(i as isize),
            knot(i as isize + 1),
            knot(i as isize + 2),
        );
        for k in 0..samples {
            out.push(segment(a, b, c, d, k as f32 / samples as f32));
        }
    }
    if !closed {
        out.push(points[n - 1]);
    }
    out
}

/// Second derivatives of the natural cubic spline through `(knots, values)`
/// by the Thomas algorithm: a tridiagonal system, one pass each way.
fn second_derivatives(knots: &[f32], values: &[f32]) -> Vec<f32> {
    let n = knots.len();
    // Natural ends: no bend. Fewer than three knots is already a line.
    let mut bend = vec![0.0; n];
    if n < 3 {
        return bend;
    }
    let span = |i: usize| knots[i + 1] - knots[i];
    // One equation per interior knot, for its unknown bend.
    let m = n - 2;
    let (mut below, mut diag, mut above, mut rhs) =
        (vec![0.0; m], vec![0.0; m], vec![0.0; m], vec![0.0; m]);
    for i in 1..=m {
        let (before, here) = (span(i - 1), span(i));
        below[i - 1] = before;
        diag[i - 1] = 2.0 * (before + here);
        above[i - 1] = here;
        rhs[i - 1] =
            6.0 * ((values[i + 1] - values[i]) / here - (values[i] - values[i - 1]) / before);
    }
    // Forward sweep: clear the subdiagonal.
    for k in 1..m {
        let w = below[k] / diag[k - 1];
        diag[k] -= w * above[k - 1];
        rhs[k] -= w * rhs[k - 1];
    }
    // Back substitution.
    for k in (0..m).rev() {
        bend[k + 1] = if k + 1 < m {
            (rhs[k] - above[k] * bend[k + 2]) / diag[k]
        } else {
            rhs[k] / diag[k]
        };
    }
    bend
}

#[cfg(test)]
mod tests {
    use super::{
        NaturalSpline, bspline, bspline_chain, catmull_rom, catmull_rom_chain,
        catmull_rom_tangents, catmull_rom_uniform, chaikin, hermite, knot_parameters,
    };
    use crate::vector2::{Vec2, close, near};

    const KNOTS: [Vec2; 6] = [
        Vec2::new(1.0, 2.0),
        Vec2::new(3.0, 8.0),
        Vec2::new(5.5, 3.0),
        Vec2::new(8.0, 8.5),
        Vec2::new(10.0, 2.0),
        Vec2::new(12.0, 6.0),
    ];

    #[test]
    fn hermite_honours_its_ends_and_tangents() {
        let (p0, p1) = (Vec2::new(0.0, 0.0), Vec2::new(4.0, 0.0));
        let (m0, m1) = (Vec2::new(0.0, 3.0), Vec2::new(0.0, -3.0));
        assert!(near(hermite(p0, m0, p1, m1, 0.0), p0));
        assert!(near(hermite(p0, m0, p1, m1, 1.0), p1));
        // Symmetric tangents: the middle sits on the axis.
        assert!(near(hermite(p0, m0, p1, m1, 0.5), Vec2::new(2.0, 0.75)));
        // The tangent at each end is the one that was given.
        let h = 1e-4;
        let start = (hermite(p0, m0, p1, m1, h) - hermite(p0, m0, p1, m1, 0.0)) / h;
        let end = (hermite(p0, m0, p1, m1, 1.0) - hermite(p0, m0, p1, m1, 1.0 - h)) / h;
        assert!(start.dist(m0) < 1e-2 && end.dist(m1) < 1e-2);
    }

    #[test]
    fn uniform_catmull_rom_is_the_textbook_polynomial() {
        let [p0, p1, p2, p3] = [KNOTS[0], KNOTS[1], KNOTS[2], KNOTS[3]];
        for k in 0..=10 {
            let t = k as f32 / 10.0;
            let (t2, t3) = (t * t, t * t * t);
            let textbook = (p1 * 2.0
                + (p2 - p0) * t
                + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2
                + (p1 * 3.0 - p2 * 3.0 + p3 - p0) * t3)
                * 0.5;
            assert!(near(catmull_rom_uniform(p0, p1, p2, p3, t), textbook));
            // alpha 0 is the uniform spline, reached the long way round.
            assert!(near(catmull_rom(p0, p1, p2, p3, 0.0, t), textbook));
        }
    }

    #[test]
    fn catmull_rom_passes_through_its_knots() {
        let [p0, p1, p2, p3] = [KNOTS[0], KNOTS[1], KNOTS[2], KNOTS[3]];
        for alpha in [0.0, 0.5, 1.0] {
            assert!(near(catmull_rom(p0, p1, p2, p3, alpha, 0.0), p1));
            assert!(near(catmull_rom(p0, p1, p2, p3, alpha, 1.0), p2));
            // Five spans of twelve samples, plus the end point.
            let curve = catmull_rom_chain(&KNOTS, alpha, false, 12);
            assert_eq!(curve.len(), 5 * 12 + 1);
            for (i, knot) in KNOTS.iter().enumerate() {
                assert!(near(curve[i * 12], *knot));
            }
        }
        // A closed curve visits every knot once per turn and comes back round.
        let looped = catmull_rom_chain(&KNOTS, 0.5, true, 10);
        assert_eq!(looped.len(), 6 * 10);
        assert!(near(looped[0], KNOTS[0]));
        assert!(near(looped[30], KNOTS[3]));
    }

    #[test]
    fn even_knots_give_the_uniform_tangents() {
        // Every consecutive chord has length 1, so any alpha gives uniform spans.
        let (p0, p1, p2, p3) = (
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(2.0, 0.0),
            Vec2::new(2.0, 1.0),
        );
        let (m1, m2) = catmull_rom_tangents(p0, p1, p2, p3, 0.5);
        assert!(near(m1, (p2 - p0) * 0.5) && near(m2, (p3 - p1) * 0.5));
    }

    #[test]
    fn the_natural_spline_passes_through_its_knots() {
        for alpha in [0.0, 0.5, 1.0] {
            let spline = NaturalSpline::through(&KNOTS, alpha);
            for (i, k) in knot_parameters(&KNOTS, alpha).iter().enumerate() {
                assert!(near(spline.point(*k), KNOTS[i]));
            }
            // Past the ends it holds the end points.
            assert!(near(spline.point(-5.0), KNOTS[0]) && near(spline.point(100.0), KNOTS[5]));
            assert_eq!(spline.polyline(10).len(), 5 * 10 + 1);
        }
    }

    #[test]
    fn the_natural_spline_is_smooth_at_its_knots() {
        let spline = NaturalSpline::through(&KNOTS, 0.0);
        // The second difference either side of knot 2, over a short step.
        let h = 1e-2;
        let at = |u: f32| spline.point(u);
        let left = (at(2.0 - 2.0 * h) - at(2.0 - h) * 2.0 + at(2.0)) / (h * h);
        let right = (at(2.0) - at(2.0 + h) * 2.0 + at(2.0 + 2.0 * h)) / (h * h);
        assert!(left.dist(right) < 0.5, "{left:?} vs {right:?}");
    }

    #[test]
    fn points_on_a_line_give_that_line() {
        let two = NaturalSpline::through(&[Vec2::new(0.0, 0.0), Vec2::new(4.0, 2.0)], 0.0);
        assert!(near(two.point(0.5), Vec2::new(2.0, 1.0)));
        let line = NaturalSpline::through(
            &[
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(2.0, 2.0),
                Vec2::new(3.0, 3.0),
            ],
            0.0,
        );
        assert!(near(line.point(2.37), Vec2::new(2.37, 2.37)));
    }

    #[test]
    fn coincident_knots_are_dropped() {
        let pts = [
            Vec2::new(0.0, 0.0),
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 0.0),
        ];
        assert!(near(
            NaturalSpline::through(&pts, 1.0).point(1.0),
            Vec2::new(1.0, 0.0)
        ));
        assert!(near(
            NaturalSpline::through(&[], 1.0).point(0.0),
            Vec2::ZERO
        ));
        assert!(near(
            NaturalSpline::through(&pts[..1], 1.0).point(0.0),
            pts[0]
        ));
    }

    #[test]
    fn the_b_spline_blends_its_control_points() {
        let [p0, p1, p2, p3] = [KNOTS[0], KNOTS[1], KNOTS[2], KNOTS[3]];
        assert!(near(
            bspline(p0, p1, p2, p3, 0.0),
            (p0 + p1 * 4.0 + p2) / 6.0
        ));
        assert!(near(
            bspline(p0, p1, p2, p3, 1.0),
            (p1 + p2 * 4.0 + p3) / 6.0
        ));
        // Identical control points give a constant curve...
        assert!(near(bspline(p1, p1, p1, p1, 0.3), p1));
        // ...and the curve never leaves the box of its control points.
        let lo = Vec2::new(
            p0.x.min(p1.x).min(p2.x).min(p3.x),
            p0.y.min(p1.y).min(p2.y).min(p3.y),
        );
        let hi = Vec2::new(
            p0.x.max(p1.x).max(p2.x).max(p3.x),
            p0.y.max(p1.y).max(p2.y).max(p3.y),
        );
        for k in 0..=10 {
            let p = bspline(p0, p1, p2, p3, k as f32 / 10.0);
            assert!(lo.x <= p.x && p.x <= hi.x && lo.y <= p.y && p.y <= hi.y);
        }
        assert_eq!(bspline_chain(&KNOTS, false, 8).len(), 5 * 8 + 1);
    }

    #[test]
    fn chaikin_cuts_corners_but_keeps_the_ends() {
        let pts = [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
        ];
        let once = chaikin(&pts, 1, false);
        assert_eq!(once.len(), 6);
        assert!(near(once[0], pts[0]) && near(once[5], pts[2]));
        assert!(near(once[1], Vec2::new(0.25, 0.0)));
        // The corner has become two points.
        assert!(near(once[2], Vec2::new(0.75, 0.0)) && near(once[3], Vec2::new(1.0, 0.25)));
        assert!(near(once[4], Vec2::new(1.0, 0.75)));
        assert_eq!(chaikin(&pts, 2, true).len(), 12);
        assert_eq!(chaikin(&pts, 0, false), pts);
        // Points on a line stay on the line.
        let line = chaikin(
            &[
                Vec2::new(0.0, 0.0),
                Vec2::new(2.0, 0.0),
                Vec2::new(4.0, 0.0),
            ],
            3,
            false,
        );
        assert!(line.iter().all(|p| close(p.y, 0.0)));
    }

    #[test]
    fn knot_parameters_measure_the_distances() {
        let pts = [
            Vec2::new(0.0, 0.0),
            Vec2::new(3.0, 4.0),
            Vec2::new(3.0, 10.0),
        ];
        assert_eq!(knot_parameters(&pts, 0.0), vec![0.0, 1.0, 2.0]);
        assert_eq!(knot_parameters(&pts, 1.0), vec![0.0, 5.0, 11.0]);
        assert!(close(
            knot_parameters(&pts, 0.5)[2],
            5.0f32.sqrt() + 6.0f32.sqrt()
        ));
    }
}
