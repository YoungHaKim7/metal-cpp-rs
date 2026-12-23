//! 2-D matrix math and presets for the standalone `examples/matrix` explorer.
//!
//! ```text
//! A = | a11  a12 |       i-hat = (a11, a21)  (column 1: image of (1, 0))
//!     | a21  a22 |       j-hat = (a12, a22)  (column 2: image of (0, 1))
//!
//! A * (x, y) = (a11 * x + a12 * y,  a21 * x + a22 * y)
//!            = x * i-hat + y * j-hat
//! det(A)     = a11 * a22 - a12 * a21
//! trace(A)   = a11 + a22
//! ```

use std::f32::consts::FRAC_1_SQRT_2;
use std::ops::{Add, Mul, Sub};

/// A 2-D point or vector (world space: y points up).
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Vec2 {
        Vec2 { x, y }
    }

    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    pub fn normalize(self) -> Vec2 {
        let len = self.length();
        if len > 1e-9 {
            Vec2::new(self.x / len, self.y / len)
        } else {
            Vec2::ZERO
        }
    }

    pub fn perp(self) -> Vec2 {
        Vec2::new(-self.y, self.x)
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, rhs: Vec2) -> Vec2 {
        Vec2::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, rhs: Vec2) -> Vec2 {
        Vec2::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, s: f32) -> Vec2 {
        Vec2::new(self.x * s, self.y * s)
    }
}

/// A 2x2 transformation matrix stored by its textbook entries `a11, a12, a21, a22`:
/// ```text
/// | a11  a12 |
/// | a21  a22 |
/// ```
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Mat2 {
    pub a11: f32,
    pub a12: f32,
    pub a21: f32,
    pub a22: f32,
}

impl Mat2 {
    /// Identity matrix `[[1, 0], [0, 1]]`.
    pub const IDENTITY: Mat2 = Mat2 {
        a11: 1.0,
        a12: 0.0,
        a21: 0.0,
        a22: 1.0,
    };

    pub const fn new(a11: f32, a12: f32, a21: f32, a22: f32) -> Mat2 {
        Mat2 { a11, a12, a21, a22 }
    }

    /// Counter-clockwise rotation by `angle` radians:
    /// `[[cos, -sin], [sin, cos]]`.
    pub fn rotation_ccw(angle: f32) -> Mat2 {
        let (s, c) = angle.sin_cos();
        Mat2::new(c, -s, s, c)
    }

    /// Clockwise rotation by `angle` radians:
    /// `[[cos, sin], [-sin, cos]]`.
    pub fn rotation_cw(angle: f32) -> Mat2 {
        let (s, c) = angle.sin_cos();
        Mat2::new(c, s, -s, c)
    }

    /// Column 1 (`i-hat`), where `(1, 0)` lands.
    pub const fn i_hat(self) -> Vec2 {
        Vec2::new(self.a11, self.a21)
    }

    /// Column 2 (`j-hat`), where `(0, 1)` lands.
    pub const fn j_hat(self) -> Vec2 {
        Vec2::new(self.a12, self.a22)
    }

    /// Apply `A * v`.
    pub fn transform(self, v: Vec2) -> Vec2 {
        Vec2::new(
            self.a11 * v.x + self.a12 * v.y,
            self.a21 * v.x + self.a22 * v.y,
        )
    }

    /// Determinant `a11 * a22 - a12 * a21`.
    pub fn determinant(self) -> f32 {
        self.a11 * self.a22 - self.a12 * self.a21
    }

    /// Trace `a11 + a22`.
    pub fn trace(self) -> f32 {
        self.a11 + self.a22
    }

    /// Component-wise linear interpolation from `self` to `other`.
    pub fn lerp(self, other: Mat2, t: f32) -> Mat2 {
        Mat2::new(
            self.a11 + (other.a11 - self.a11) * t,
            self.a12 + (other.a12 - self.a12) * t,
            self.a21 + (other.a21 - self.a21) * t,
            self.a22 + (other.a22 - self.a22) * t,
        )
    }

    /// Read an entry by index `0..4` (`0=a11, 1=a12, 2=a21, 3=a22`).
    pub fn get(self, idx: usize) -> f32 {
        match idx {
            0 => self.a11,
            1 => self.a12,
            2 => self.a21,
            _ => self.a22,
        }
    }

    /// Write an entry by index `0..4` (`0=a11, 1=a12, 2=a21, 3=a22`).
    pub fn set(&mut self, idx: usize, val: f32) {
        match idx {
            0 => self.a11 = val,
            1 => self.a12 = val,
            2 => self.a21 = val,
            _ => self.a22 = val,
        }
    }

    /// True if all entries match `other` within `1e-3`.
    pub fn approx_eq(self, other: Mat2) -> bool {
        (self.a11 - other.a11).abs() < 1e-3
            && (self.a12 - other.a12).abs() < 1e-3
            && (self.a21 - other.a21).abs() < 1e-3
            && (self.a22 - other.a22).abs() < 1e-3
    }
}

/// Named transformation preset for the dropdown menu.
#[derive(Copy, Clone, Debug)]
pub struct Preset {
    pub name: &'static str,
    pub note: &'static str,
    /// `None` for "Custom matrix" (keeps current entries).
    pub matrix: Option<Mat2>,
}

/// Index of `"Rotation 45 DEG"` in [`PRESETS`].
pub const ROTATION_PRESET: usize = 1;

/// Index of `"Custom matrix"` in [`PRESETS`].
pub const CUSTOM_PRESET: usize = 6;

/// The 7 transformation options in the `TRANSFORMATION` dropdown menu.
pub const PRESETS: [Preset; 7] = [
    Preset {
        name: "HORIZONTAL SHEAR",
        note: "SLANTS VERTICAL LINES RIGHT; AREA UNCHANGED (DET = 1).",
        matrix: Some(Mat2::new(1.0, 1.0, 0.0, 1.0)),
    },
    Preset {
        name: "ROTATION 45 DEG",
        note: "TURNS SPACE +45 DEG CCW; LENGTHS AND AREA FIXED.",
        matrix: Some(Mat2::new(
            FRAC_1_SQRT_2,
            -FRAC_1_SQRT_2,
            FRAC_1_SQRT_2,
            FRAC_1_SQRT_2,
        )),
    },
    Preset {
        name: "ANISOTROPIC SCALE",
        note: "STRETCHES X BY 1.8 AND SQUASHES Y BY 0.6.",
        matrix: Some(Mat2::new(1.8, 0.0, 0.0, 0.6)),
    },
    Preset {
        name: "REFLECTION (Y=X)",
        note: "SWAPS X AND Y AXES; FLIPS ORIENTATION (DET = -1).",
        matrix: Some(Mat2::new(0.0, 1.0, 1.0, 0.0)),
    },
    Preset {
        name: "SQUEEZE MAPPING",
        note: "STRETCHES X BY 2, HALVES Y; AREA PRESERVED (DET = 1).",
        matrix: Some(Mat2::new(2.0, 0.0, 0.0, 0.5)),
    },
    Preset {
        name: "PROJECTION (X-AXIS)",
        note: "FLATTENS ALL 2-D POINTS ONTO THE X-AXIS (DET = 0).",
        matrix: Some(Mat2::new(1.0, 0.0, 0.0, 0.0)),
    },
    Preset {
        name: "CUSTOM MATRIX",
        note: "EDIT A11, A12, A21, A22 OR DRAG I-HAT / J-HAT DIRECTLY.",
        matrix: None,
    },
];

/// Liang-Barsky clip a finite world segment `a..=b` against `[min, max]`.
pub fn clip_seg(a: Vec2, b: Vec2, min: Vec2, max: Vec2) -> Option<(Vec2, Vec2)> {
    let dir = b - a;
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    for (o, d, lo, hi) in [(a.x, dir.x, min.x, max.x), (a.y, dir.y, min.y, max.y)] {
        if d.abs() < 1e-9 {
            if o < lo || o > hi {
                return None;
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
                return None;
            }
        }
    }
    Some((a + dir * t0, a + dir * t1))
}

/// Sutherland-Hodgman clip a 2-D screen polygon against `rect = (x, y, w, h)`.
pub fn clip_poly_rect(pts: &[(f32, f32)], rect: (f32, f32, f32, f32)) -> Vec<(f32, f32)> {
    type Pt2 = (f32, f32);
    let (rx, ry, rw, rh) = rect;
    let (x_max, y_max) = (rx + rw, ry + rh);
    let mut poly = pts.to_vec();
    let clip_edge = |input: &[Pt2],
                     inside: fn(Pt2, f32) -> bool,
                     intersect: fn(Pt2, Pt2, f32) -> Pt2,
                     bound: f32|
     -> Vec<Pt2> {
        let mut out = Vec::with_capacity(input.len() + 1);
        if input.is_empty() {
            return out;
        }
        let mut prev = *input.last().unwrap();
        let mut prev_in = inside(prev, bound);
        for &curr in input {
            let curr_in = inside(curr, bound);
            if curr_in {
                if !prev_in {
                    out.push(intersect(prev, curr, bound));
                }
                out.push(curr);
            } else if prev_in {
                out.push(intersect(prev, curr, bound));
            }
            prev = curr;
            prev_in = curr_in;
        }
        out
    };
    let isect_x = |a: Pt2, b: Pt2, x: f32| {
        let t = (x - a.0) / (b.0 - a.0);
        (x, a.1 + (b.1 - a.1) * t)
    };
    let isect_y = |a: Pt2, b: Pt2, y: f32| {
        let t = (y - a.1) / (b.1 - a.1);
        (a.0 + (b.0 - a.0) * t, y)
    };
    poly = clip_edge(&poly, |p, b| p.0 >= b, isect_x, rx);
    poly = clip_edge(&poly, |p, b| p.0 <= b, isect_x, x_max);
    poly = clip_edge(&poly, |p, b| p.1 >= b, isect_y, ry);
    poly = clip_edge(&poly, |p, b| p.1 <= b, isect_y, y_max);
    poly
}

#[cfg(test)]
mod tests {
    use super::{CUSTOM_PRESET, Mat2, PRESETS, Vec2, clip_poly_rect, clip_seg};

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn all_seven_presets_have_expected_properties() {
        assert_eq!(PRESETS.len(), 7);
        assert!(PRESETS[CUSTOM_PRESET].matrix.is_none());

        // Horizontal shear: det = 1, maps (0, 1) -> (1, 1)
        let shear = PRESETS[0].matrix.unwrap();
        assert!(close(shear.determinant(), 1.0));
        assert!(close(shear.transform(Vec2::new(0.0, 1.0)).x, 1.0));

        // Rotation 45 deg: det = 1, preserves length
        let rot = PRESETS[1].matrix.unwrap();
        assert!(close(rot.determinant(), 1.0));
        assert!(close(rot.transform(Vec2::new(1.0, 0.0)).length(), 1.0));

        // Anisotropic scale: unequal axis scales
        let aniso = PRESETS[2].matrix.unwrap();
        assert!(close(aniso.a11, 1.8) && close(aniso.a22, 0.6));

        // Reflection (y=x): det = -1, swaps (x, y)
        let refl = PRESETS[3].matrix.unwrap();
        assert!(close(refl.determinant(), -1.0));
        let swapped = refl.transform(Vec2::new(2.0, 5.0));
        assert!(close(swapped.x, 5.0) && close(swapped.y, 2.0));

        // Squeeze mapping: det = 1, a11 * a22 = 1
        let squeeze = PRESETS[4].matrix.unwrap();
        assert!(close(squeeze.determinant(), 1.0));
        assert!(close(squeeze.a11, 2.0) && close(squeeze.a22, 0.5));

        // Projection (x-axis): det = 0, kills y
        let proj = PRESETS[5].matrix.unwrap();
        assert!(close(proj.determinant(), 0.0));
        let flat = proj.transform(Vec2::new(3.0, 7.0));
        assert!(close(flat.x, 3.0) && close(flat.y, 0.0));
    }

    #[test]
    fn rotation_ccw_and_cw_are_inverses() {
        let angle = std::f32::consts::FRAC_PI_4;
        let ccw = Mat2::rotation_ccw(angle);
        let cw = Mat2::rotation_cw(angle);
        // CCW maps (1, 0) into quadrant I (+x, +y); CW maps (1, 0) into quadrant IV (+x, -y).
        let p_ccw = ccw.transform(Vec2::new(1.0, 0.0));
        let p_cw = cw.transform(Vec2::new(1.0, 0.0));
        assert!(p_ccw.x > 0.0 && p_ccw.y > 0.0);
        assert!(p_cw.x > 0.0 && p_cw.y < 0.0);
        assert!(close(ccw.determinant(), 1.0) && close(cw.determinant(), 1.0));
        // Applying CW after CCW returns to the original vector.
        let v = Vec2::new(2.0, -1.0);
        let back = cw.transform(ccw.transform(v));
        assert!(close(back.x, v.x) && close(back.y, v.y));
    }

    #[test]
    fn mat2_lerp_and_get_set() {
        let mut m = Mat2::IDENTITY;
        m.set(0, 2.0);
        m.set(1, -1.0);
        m.set(2, 0.5);
        m.set(3, 3.0);
        assert!(close(m.get(0), 2.0));
        assert!(close(m.get(1), -1.0));
        assert!(close(m.get(2), 0.5));
        assert!(close(m.get(3), 3.0));
        assert!(close(m.determinant(), 6.5));
        assert!(close(m.trace(), 5.0));

        let mid = Mat2::IDENTITY.lerp(m, 0.5);
        assert!(close(mid.a11, 1.5) && close(mid.a12, -0.5));
        assert!(close(mid.a21, 0.25) && close(mid.a22, 2.0));
    }

    #[test]
    fn clippers_constrain_geometry_to_bounds() {
        let (a, b) = clip_seg(
            Vec2::new(-10.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(-4.0, -4.0),
            Vec2::new(4.0, 4.0),
        )
        .expect("crosses");
        assert!(close(a.x, -4.0) && close(b.x, 4.0));

        let quad = [(0.0, 0.0), (200.0, 0.0), (200.0, 200.0), (0.0, 200.0)];
        let clipped = clip_poly_rect(&quad, (10.0, 20.0, 100.0, 80.0));
        assert_eq!(clipped.len(), 4);
        for (x, y) in clipped {
            assert!((10.0 - 1e-4..=110.0 + 1e-4).contains(&x));
            assert!((20.0 - 1e-4..=100.0 + 1e-4).contains(&y));
        }
    }
}
