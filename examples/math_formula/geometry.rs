//! 2-D computational geometry — distances, intersections, circles and
//! triangles, written directly in vector products.
//!
//! ```text
//! point to line    D = |U X (P - A)|                    U = (B - A) / |B - A|
//!                  signed: U X (P - A)  (> 0 left of A->B, < 0 right)
//! closest on seg   T = CLAMP((P - A) . (B - A) / |B - A|^2, 0, 1)
//!                  Q = A + (B - A) T                    distance = |P - Q|
//! line intersect   P(T) = A + R T,  Q(U) = C + S U      R = B - A,  S = D - C
//!                  T = ((C - A) X S) / (R X S)          U = ((C - A) X R) / (R X S)
//!                  R X S = 0: parallel. Segments meet when T and U are in [0, 1].
//! circle-circle    distance D = |C1 - C0|               no hit if D > R0 + R1 or D < |R0 - R1|
//!                  A = (R0^2 - R1^2 + D^2) / (2 D)      H = SQRT(R0^2 - A^2)
//!                  M = C0 + A U                         P = M +- H PERP(U)
//! circle-line      Q = closest point on line to C       H = SQRT(R^2 - |Q - C|^2)
//!                  hits = Q +- H U                      (|Q - C| <= R)
//! barycentric      P = W0 A + W1 B + W2 C               W0 + W1 + W2 = 1
//!                  W0 = ((B - P) X (C - P)) / ((B - A) X (C - A))   (and cyclic)
//!                  inside triangle when W0, W1, W2 >= 0
//! polygon area     AREA = |SUM (XI Y(I+1) - X(I+1) YI)| / 2         (shoelace)
//! ```

use std::f32::consts::TAU;

use crate::{
    DIM, INK, Plot, Ui, arc, dot, formula, grid,
    gui::{Color, Frame},
    handle, polyline, seg, through,
    vector2::Vec2,
};

/// The shaded triangle in the barycentric picture.
const SHADE: Color = Color::rgb(0.12, 0.19, 0.28);

/// Barycentric weights `(w0, w1, w2)` of `p` with respect to triangle `a b c`,
/// so `p = w0 * a + w1 * b + w2 * c` and `w0 + w1 + w2 = 1`. Returns `None`
/// if the triangle is degenerate (zero area).
pub fn barycentric(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> Option<[f32; 3]> {
    let area2 = (b - a).cross(c - a);
    if area2.abs() < 1e-9 {
        return None;
    }
    let w0 = (b - p).cross(c - p) / area2;
    let w1 = (c - p).cross(a - p) / area2;
    let w2 = 1.0 - w0 - w1;
    Some([w0, w1, w2])
}

/// Intersection points of two circles `(c0, r0)` and `(c1, r1)` — 0, 1
/// (tangent) or 2 points. Concentric circles return empty.
pub fn circle_circle_intersect(c0: Vec2, r0: f32, c1: Vec2, r1: f32) -> Vec<Vec2> {
    let diff = c1 - c0;
    let d = diff.length();
    if d < 1e-6 || d > r0 + r1 + 1e-6 || d < (r0 - r1).abs() - 1e-6 {
        return Vec::new();
    }
    let a = (r0 * r0 - r1 * r1 + d * d) / (2.0 * d);
    let h_sq = (r0 * r0 - a * a).max(0.0);
    let h = h_sq.sqrt();
    let u = diff / d;
    let mid = c0 + u * a;
    if h < 1e-5 {
        vec![mid]
    } else {
        let side = u.perp() * h;
        vec![mid + side, mid - side]
    }
}

/// Intersection points of the infinite line through `a` and `b` with the
/// circle `(center, radius)` — 0, 1 or 2 points.
pub fn circle_line_intersect(center: Vec2, radius: f32, a: Vec2, b: Vec2) -> Vec<Vec2> {
    let dir = b - a;
    let len = dir.length();
    if len < 1e-9 {
        return Vec::new();
    }
    let u = dir / len;
    let closest = a + u * (center - a).dot(u);
    let dist_sq = (closest - center).length_sq();
    let r_sq = radius * radius;
    if dist_sq > r_sq + 1e-6 {
        return Vec::new();
    }
    let h = (r_sq - dist_sq).max(0.0).sqrt();
    if h < 1e-5 {
        vec![closest]
    } else {
        vec![closest - u * h, closest + u * h]
    }
}

/// Closest point on the infinite line through `a` and `b` to `p`.
pub fn closest_on_line(p: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq < 1e-12 {
        return a;
    }
    a + ab * ((p - a).dot(ab) / len_sq)
}

/// Closest point on the segment `a..=b` to `p`.
pub fn closest_on_segment(p: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq < 1e-12 {
        return a;
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    a + ab * t
}

/// Intersection of the infinite lines `a-b` and `c-d`, returning `(point, t, u)`
/// where `point = a + (b - a) * t = c + (d - c) * u`. `None` if parallel.
pub fn line_intersect(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Option<(Vec2, f32, f32)> {
    let (r, s) = (b - a, d - c);
    let denom = r.cross(s);
    if denom.abs() < 1e-9 {
        return None;
    }
    let ca = c - a;
    let t = ca.cross(s) / denom;
    let u = ca.cross(r) / denom;
    Some((a + r * t, t, u))
}

/// No up/down option on this page.
pub fn option(_mode: usize) -> Option<(&'static str, &'static [&'static str])> {
    None
}

/// Page — distances, intersections, circle intersections and barycentric
/// coordinates, all interactively draggable.
pub fn page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2], ui: &mut Ui) {
    grid(f, plot, 1.0);
    match ui.mode {
        0 => distance_page(f, plot, pts),
        1 => intersect_page(f, plot, pts),
        2 => circles_page(f, plot, pts),
        _ => triangle_page(f, plot, pts),
    }
}

/// `true` if `p` lies inside or on the boundary of triangle `a b c`.
pub fn point_in_triangle(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    barycentric(p, a, b, c).is_some_and(|[w0, w1, w2]| w0 >= -1e-5 && w1 >= -1e-5 && w2 >= -1e-5)
}

/// Unsigned distance from `p` to the segment `a..=b`.
pub fn point_segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    p.dist(closest_on_segment(p, a, b))
}

/// The handles a fresh copy of the page starts with:
/// `0..2` segment `A B`, `2..4` segment `C D`, `4` query point `P`,
/// `5..7` circle 1 center/edge, `7..9` circle 2 center/edge.
pub fn points() -> Vec<Vec2> {
    vec![
        Vec2::new(1.5, 2.0),
        Vec2::new(9.5, 5.5),
        Vec2::new(4.0, 7.5),
        Vec2::new(7.5, 0.5),
        Vec2::new(5.5, 6.2),
        Vec2::new(3.8, 4.0),
        Vec2::new(6.6, 4.0),
        Vec2::new(7.4, 4.5),
        Vec2::new(9.8, 4.5),
    ]
}

/// Signed area of a simple polygon by the shoelace formula (positive for
/// counter-clockwise winding).
pub fn polygon_signed_area(vertices: &[Vec2]) -> f32 {
    if vertices.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..vertices.len() {
        sum += vertices[i].cross(vertices[(i + 1) % vertices.len()]);
    }
    sum * 0.5
}

/// Intersection of segments `a..=b` and `c..=d` (`None` if parallel or
/// disjoint).
pub fn segment_intersect(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Option<Vec2> {
    let (p, t, u) = line_intersect(a, b, c, d)?;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(p)
}

/// Signed distance from `p` to the directed line `a -> b`: positive on the
/// left of `a -> b`, negative on the right.
pub fn signed_line_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let dir = b - a;
    let len = dir.length();
    if len < 1e-9 {
        return p.dist(a);
    }
    (dir / len).cross(p - a)
}

/// No slider on this page.
pub fn slider(_mode: usize) -> &'static str {
    ""
}

/// Which handles are active in each mode.
pub fn used(mode: usize) -> u16 {
    match mode {
        0 => 0b0_0001_0011, // A, B, P
        1 => 0b0_0000_1111, // A, B, C, D
        2 => 0b1_1110_0000, // C0, R0, C1, R1
        _ => 0b0_0001_0111, // A, B, C, P
    }
}

/// The world rectangle, the same in every mode.
pub fn world(_mode: usize) -> [Vec2; 2] {
    [Vec2::new(-1.0, -1.0), Vec2::new(12.0, 9.0)]
}

/// Mode 2 — two draggable circles and their intersection chord.
fn circles_page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2]) {
    let (c0, e0, c1, e1) = (pts[5], pts[6], pts[7], pts[8]);
    let (r0, r1) = (c0.dist(e0).max(0.1), c1.dist(e1).max(0.1));
    let d = c0.dist(c1);
    let hits = circle_circle_intersect(c0, r0, c1, r1);
    arc(f, plot, c0, r0, 0.0, TAU, 4.5, Color::CYAN);
    arc(f, plot, c1, r1, 0.0, TAU, 4.5, Color::YELLOW);
    seg(f, plot, c0, c1, 2.5, DIM);
    seg(f, plot, c0, e0, 2.0, Color::CYAN);
    seg(f, plot, c1, e1, 2.0, Color::YELLOW);
    if hits.len() == 2 {
        seg(f, plot, hits[0], hits[1], 3.5, Color::MAGENTA);
    }
    for hit in &hits {
        dot(f, plot, *hit, 8.0, Color::GREEN);
    }
    handle(f, plot, c0, "C0", Color::CYAN);
    handle(f, plot, e0, "R0", Color::CYAN);
    handle(f, plot, c1, "C1", Color::YELLOW);
    handle(f, plot, e1, "R1", Color::YELLOW);
    let status = match hits.len() {
        0 if d > r0 + r1 => "SEPARATE: D > R0 + R1",
        0 => "NESTED: D < |R0 - R1|",
        1 => "TANGENT: 1 HIT",
        _ => "INTERSECTING: 2 HITS (GREEN)",
    };
    let a_val = if d > 1e-6 {
        (r0 * r0 - r1 * r1 + d * d) / (2.0 * d)
    } else {
        0.0
    };
    let h_val = (r0 * r0 - a_val * a_val).max(0.0).sqrt();
    formula(
        f,
        &[
            "# CIRCLE - CIRCLE INTERSECTION",
            "",
            "D = |C1 - C0|       U = (C1 - C0) / D",
            "A = (R0^2 - R1^2 + D^2) / (2 D)",
            "H = SQRT(R0^2 - A^2)",
            "M = C0 + A U        P = M +- H PERP(U)",
            "",
            "> NO HIT WHEN D > R0 + R1 (SEPARATE) OR",
            "> D < |R0 - R1| (ONE INSIDE THE OTHER).",
            "> MAGENTA: THE RADICAL CHORD OF LENGTH 2 H.",
            "",
            &format!("R0 = {r0:.2}    R1 = {r1:.2}    D = {d:.2}"),
            &format!("A = {a_val:.2}    H = {h_val:.2}"),
            status,
            "",
            "> DRAG C0/C1 TO MOVE, R0/R1 TO RESIZE.",
        ],
    );
}

/// Mode 0 — closest point on the infinite line and on the clamped segment.
fn distance_page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2]) {
    let (a, b, p) = (pts[0], pts[1], pts[4]);
    let on_line = closest_on_line(p, a, b);
    let on_seg = closest_on_segment(p, a, b);
    let signed = signed_line_distance(p, a, b);
    let seg_dist = point_segment_distance(p, a, b);
    let t = if (b - a).length_sq() > 1e-12 {
        (p - a).dot(b - a) / (b - a).length_sq()
    } else {
        0.0
    };
    through(f, plot, a, b - a, 1.5, DIM);
    seg(f, plot, a, b, 5.0, Color::CYAN);
    seg(f, plot, p, on_line, 2.5, DIM);
    seg(f, plot, p, on_seg, 4.5, Color::YELLOW);
    dot(f, plot, on_line, 5.5, DIM);
    dot(f, plot, on_seg, 8.0, Color::YELLOW);
    handle(f, plot, a, "A", Color::CYAN);
    handle(f, plot, b, "B", Color::CYAN);
    handle(f, plot, p, "P", Color::ORANGE);
    let side = if signed > 1e-3 {
        "LEFT OF A->B"
    } else if signed < -1e-3 {
        "RIGHT OF A->B"
    } else {
        "ON THE LINE"
    };
    formula(
        f,
        &[
            "# POINT TO LINE AND SEGMENT",
            "",
            "U = (B - A) / |B - A|",
            "SIGNED DIST = U X (P - A)",
            "",
            "T = CLAMP((P - A) . (B - A) / |B - A|^2, 0, 1)",
            "Q = A + (B - A) T          DIST = |P - Q|",
            "",
            "> WITHOUT CLAMPING, Q LANDS ON THE INFINITE LINE",
            "> (DIM DOT). CLAMPING T TO [0, 1] PULLS IT BACK",
            "> TO THE CLOSEST END OF THE SEGMENT (YELLOW).",
            "",
            &format!("UNCLAMPED T = {t:.3}   CLAMPED = {:.3}", t.clamp(0.0, 1.0)),
            &format!("SIGNED LINE DIST = {signed:+.3}   ({side})"),
            &format!("SEGMENT DIST     = {seg_dist:.3}"),
            &format!("CLOSEST Q = ({:.2}, {:.2})", on_seg.x, on_seg.y),
        ],
    );
}

/// Mode 1 — parametric line-line and segment-segment intersection.
fn intersect_page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2]) {
    let (a, b, c, d) = (pts[0], pts[1], pts[2], pts[3]);
    through(f, plot, a, b - a, 1.5, DIM);
    through(f, plot, c, d - c, 1.5, DIM);
    seg(f, plot, a, b, 5.0, Color::CYAN);
    seg(f, plot, c, d, 5.0, Color::YELLOW);
    handle(f, plot, a, "A", Color::CYAN);
    handle(f, plot, b, "B", Color::CYAN);
    handle(f, plot, c, "C", Color::YELLOW);
    handle(f, plot, d, "D", Color::YELLOW);
    match line_intersect(a, b, c, d) {
        None => formula(
            f,
            &[
                "# LINE AND SEGMENT INTERSECTION",
                "",
                "R = B - A       S = D - C",
                "R X S = 0:  THE LINES ARE PARALLEL.",
                "",
                "> DRAG AN ENDPOINT TO TILT ONE SEGMENT.",
            ],
        ),
        Some((hit, t, u)) => {
            let on_segments = (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u);
            let color = if on_segments {
                Color::GREEN
            } else {
                Color::MAGENTA
            };
            dot(f, plot, hit, 9.0, color);
            let status = if on_segments {
                "SEGMENTS INTERSECT (GREEN)"
            } else {
                "LINES ONLY - OUTSIDE SEGMENTS (MAGENTA)"
            };
            formula(
                f,
                &[
                    "# LINE AND SEGMENT INTERSECTION",
                    "",
                    "P(T) = A + R T      Q(U) = C + S U",
                    "R = B - A           S = D - C",
                    "",
                    "T = ((C - A) X S) / (R X S)",
                    "U = ((C - A) X R) / (R X S)",
                    "",
                    "> R X S = 0 MEANS PARALLEL. THE SEGMENTS MEET",
                    "> WHEN BOTH T AND U FALL INSIDE [0, 1].",
                    "",
                    &format!("T = {t:.3}    U = {u:.3}"),
                    &format!("HIT = ({:.2}, {:.2})", hit.x, hit.y),
                    status,
                ],
            );
        }
    }
}

/// Mode 3 — barycentric coordinates and point-in-triangle test.
fn triangle_page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2]) {
    let (a, b, c, p) = (pts[0], pts[1], pts[2], pts[4]);
    let inside = point_in_triangle(p, a, b, c);
    f.tri(
        plot.pt(a),
        plot.pt(b),
        plot.pt(c),
        if inside {
            Color::rgb(0.11, 0.24, 0.19)
        } else {
            SHADE
        },
    );
    polyline(f, plot, &[a, b, c, a], 4.5, INK);
    // Lines from P to each corner split the triangle into the three sub-areas.
    seg(f, plot, p, a, 2.0, DIM);
    seg(f, plot, p, b, 2.0, DIM);
    seg(f, plot, p, c, 2.0, DIM);
    let centroid = (a + b + c) / 3.0;
    dot(f, plot, centroid, 5.5, Color::YELLOW);
    handle(f, plot, a, "A", Color::CYAN);
    handle(f, plot, b, "B", Color::CYAN);
    handle(f, plot, c, "C", Color::CYAN);
    handle(
        f,
        plot,
        p,
        "P",
        if inside { Color::GREEN } else { Color::ORANGE },
    );
    let area = polygon_signed_area(&[a, b, c]);
    match barycentric(p, a, b, c) {
        None => formula(
            f,
            &[
                "# BARYCENTRIC COORDINATES",
                "",
                "> A, B, C ARE COLLINEAR (AREA = 0).",
                "> DRAG A CORNER OFF THE LINE.",
            ],
        ),
        Some([w0, w1, w2]) => {
            let verdict = if inside {
                "INSIDE: ALL WEIGHTS >= 0 (GREEN)"
            } else {
                "OUTSIDE: AT LEAST ONE WEIGHT < 0 (ORANGE)"
            };
            formula(
                f,
                &[
                    "# BARYCENTRIC COORDINATES",
                    "",
                    "P = W0 A + W1 B + W2 C       W0 + W1 + W2 = 1",
                    "",
                    "W0 = ((B - P) X (C - P)) / ((B - A) X (C - A))",
                    "W1 = ((C - P) X (A - P)) / ((B - A) X (C - A))",
                    "W2 = 1 - W0 - W1",
                    "",
                    "> EACH WEIGHT IS THE OPPOSITE SUB-TRIANGLE'S",
                    "> SHARE OF THE TOTAL AREA. GPUS USE THESE TO",
                    "> INTERPOLATE COLORS AND UVS ACROSS A TRIANGLE.",
                    "",
                    &format!("W0 = {w0:+.3}   W1 = {w1:+.3}   W2 = {w2:+.3}"),
                    verdict,
                    &format!("SHOELACE AREA = {:.3}   (SIGNED {area:+.3})", area.abs()),
                    "> YELLOW DOT: CENTROID (A + B + C) / 3.",
                ],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        barycentric, circle_circle_intersect, circle_line_intersect, closest_on_line,
        closest_on_segment, line_intersect, point_in_triangle, point_segment_distance,
        polygon_signed_area, segment_intersect, signed_line_distance,
    };
    use crate::vector2::{Vec2, close, near};

    #[test]
    fn closest_point_on_line_and_segment() {
        let (a, b) = (Vec2::new(0.0, 0.0), Vec2::new(4.0, 0.0));
        // Above the middle of the segment.
        let mid = Vec2::new(2.0, 3.0);
        assert!(near(closest_on_line(mid, a, b), Vec2::new(2.0, 0.0)));
        assert!(near(closest_on_segment(mid, a, b), Vec2::new(2.0, 0.0)));
        assert!(close(point_segment_distance(mid, a, b), 3.0));
        assert!(close(signed_line_distance(mid, a, b), 3.0));
        // Past the right end: line keeps going, segment clamps to B.
        let past = Vec2::new(7.0, 4.0);
        assert!(near(closest_on_line(past, a, b), Vec2::new(7.0, 0.0)));
        assert!(near(closest_on_segment(past, a, b), b));
        assert!(close(point_segment_distance(past, a, b), 5.0));
    }

    #[test]
    fn line_and_segment_intersections() {
        let (a, b) = (Vec2::new(0.0, 0.0), Vec2::new(4.0, 4.0));
        let (c, d) = (Vec2::new(0.0, 4.0), Vec2::new(4.0, 0.0));
        let (hit, t, u) = line_intersect(a, b, c, d).expect("crossing");
        assert!(near(hit, Vec2::new(2.0, 2.0)));
        assert!(close(t, 0.5) && close(u, 0.5));
        assert!(segment_intersect(a, b, c, d).is_some_and(|p| near(p, Vec2::new(2.0, 2.0))));
        // Lines meet, segments do not.
        let short_d = Vec2::new(1.0, 3.0);
        assert!(line_intersect(a, b, c, short_d).is_some());
        assert!(segment_intersect(a, b, c, short_d).is_none());
        // Parallel lines never meet.
        assert!(line_intersect(a, b, Vec2::new(0.0, 1.0), Vec2::new(4.0, 5.0)).is_none());
    }

    #[test]
    fn circle_intersections() {
        let (c0, c1) = (Vec2::new(0.0, 0.0), Vec2::new(2.0, 0.0));
        let hits = circle_circle_intersect(c0, 2.0, c1, 2.0);
        assert_eq!(hits.len(), 2);
        for p in &hits {
            assert!(close(p.dist(c0), 2.0) && close(p.dist(c1), 2.0));
        }
        // Externally tangent: one hit at the midpoint.
        let tangent = circle_circle_intersect(c0, 1.0, c1, 1.0);
        assert_eq!(tangent.len(), 1);
        assert!(near(tangent[0], Vec2::new(1.0, 0.0)));
        // Too far apart or nested: no hits.
        assert!(circle_circle_intersect(c0, 0.5, c1, 0.5).is_empty());
        assert!(circle_circle_intersect(c0, 5.0, c1, 1.0).is_empty());
        // Circle-line intersection along y = 0.
        let line_hits =
            circle_line_intersect(Vec2::ZERO, 3.0, Vec2::new(-5.0, 0.0), Vec2::new(5.0, 0.0));
        assert_eq!(line_hits.len(), 2);
        assert!(near(line_hits[0], Vec2::new(-3.0, 0.0)));
        assert!(near(line_hits[1], Vec2::new(3.0, 0.0)));
        assert!(
            circle_line_intersect(Vec2::ZERO, 1.0, Vec2::new(0.0, 5.0), Vec2::new(1.0, 5.0))
                .is_empty()
        );
    }

    #[test]
    fn barycentric_and_shoelace() {
        let (a, b, c) = (
            Vec2::new(0.0, 0.0),
            Vec2::new(6.0, 0.0),
            Vec2::new(0.0, 3.0),
        );
        let centroid = (a + b + c) / 3.0;
        let [w0, w1, w2] = barycentric(centroid, a, b, c).expect("non-degenerate");
        assert!(close(w0, 1.0 / 3.0) && close(w1, 1.0 / 3.0) && close(w2, 1.0 / 3.0));
        assert!(point_in_triangle(centroid, a, b, c));
        assert!(point_in_triangle(a, a, b, c));
        assert!(!point_in_triangle(Vec2::new(4.0, 3.0), a, b, c));
        // Shoelace: CCW positive, CW negative.
        assert!(close(polygon_signed_area(&[a, b, c]), 9.0));
        assert!(close(polygon_signed_area(&[c, b, a]), -9.0));
        // Unit square.
        let sq = [
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 0.0),
            Vec2::new(2.0, 2.0),
            Vec2::new(0.0, 2.0),
        ];
        assert!(close(polygon_signed_area(&sq), 4.0));
    }
}
