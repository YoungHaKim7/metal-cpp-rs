//! 3-D transformation matrices & software 3-D viewport — Model, View (LookAt),
//! and Perspective / Orthographic Projection (`v_clip = P * V * M * v_local`),
//! rendered with near-plane clipping, backface culling, Lambertian lighting,
//! painter's depth sort, and interactive mouse-drag 3-D camera orbit.
//!
//! ```text
//! 3-D point         v = (X, Y, Z, 1)              column vector (homogeneous)
//! translate         T(TX, TY, TZ)                 puts (TX, TY, TZ, 1) in column 3
//! scale             S(SX, SY, SZ)                 diagonal (SX, SY, SZ, 1)
//! rotate X          RX(A):  Y' = Y COS - Z SIN,   Z' = Y SIN + Z COS
//! rotate Y          RY(A):  X' = X COS + Z SIN,   Z' = -X SIN + Z COS
//! rotate Z          RZ(A):  X' = X COS - Y SIN,   Y' = X SIN + Y COS
//!
//! view (LookAt)     F = NORMALIZE(TARGET - EYE)   (camera looks down -Z)
//!                   S = NORMALIZE(F X UP)         (camera right +X)
//!                   U = S X F                     (camera up +Y)
//!
//! perspective       G = 1 / TAN(FOV / 2),   aspect = W / H   (Metal Z in [0, 1])
//!                   X_NDC = (G / ASPECT) X / (-Z),    Y_NDC = G Y / (-Z)
//!                   W_CLIP = -Z    (perspective divide shrinks distant objects)
//!
//! pipeline          V_CLIP = P * V * M * V_LOCAL
//!                   V_NDC  = V_CLIP.XYZ / V_CLIP.W
//!                   SCREEN = ((NDC.X + 1)/2 * W,  (1 - NDC.Y)/2 * H)
//! ```

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::ops::{Add, Mul, Neg, Sub};

use crate::{
    DIM, Plot, Ui, formula,
    gui::{Color, Frame},
    sweep,
    trigonometry::{deg_to_rad, rad_to_deg},
    vector2::Vec2,
};

/// Mesh choices for Mode 0.
pub const MESHES: [&str; 4] = ["CUBE", "TORUS", "PYRAMID", "PRISM"];

/// Rotation axis choices for Mode 1.
pub const AXES: [&str; 4] = ["Y-AXIS", "X-AXIS", "Z-AXIS", "XYZ EULER"];

/// Projection choices for Mode 2.
pub const PROJECTIONS: [&str; 2] = ["PERSPECTIVE", "ORTHOGRAPHIC"];

/// Render style choices for Mode 3.
pub const STYLES: [&str; 3] = ["SOLID + WIRE", "SOLID", "WIREFRAME"];

/// Near and far clipping planes in view space.
const NEAR: f32 = 0.25;
const FAR: f32 = 60.0;

/// Subtle floor grid color in 3-D space.
const FLOOR_COLOR: Color = Color::rgb(0.15, 0.17, 0.24);

/// Wireframe overlay color on shaded solids.
const WIRE_EDGE: Color = Color::rgb(0.06, 0.08, 0.12);

/// A 3-D vector or point.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    pub const X: Vec3 = Vec3 {
        x: 1.0,
        y: 0.0,
        z: 0.0,
    };
    pub const Y: Vec3 = Vec3 {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    };
    pub const Z: Vec3 = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 1.0,
    };

    pub const fn new(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3 { x, y, z }
    }

    pub fn dot(self, other: Vec3) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Vec3) -> Vec3 {
        Vec3::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    pub fn normalize(self) -> Vec3 {
        let len = self.length();
        if len > 1e-9 {
            self * (1.0 / len)
        } else {
            Vec3::ZERO
        }
    }

    pub fn lerp(self, other: Vec3, t: f32) -> Vec3 {
        self + (other - self) * t
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, rhs: Vec3) -> Vec3 {
        Vec3::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, rhs: Vec3) -> Vec3 {
        Vec3::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl Mul<f32> for Vec3 {
    type Output = Vec3;
    fn mul(self, s: f32) -> Vec3 {
        Vec3::new(self.x * s, self.y * s, self.z * s)
    }
}

impl Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        Vec3::new(-self.x, -self.y, -self.z)
    }
}

/// A 4-D homogeneous vector `(x, y, z, w)`.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Vec4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Vec4 {
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Vec4 {
        Vec4 { x, y, z, w }
    }

    pub const fn point(p: Vec3) -> Vec4 {
        Vec4::new(p.x, p.y, p.z, 1.0)
    }

    pub fn xyz(self) -> Vec3 {
        Vec3::new(self.x, self.y, self.z)
    }
}

/// Column-major 4x4 matrix (`cols[col][row]`), matching Metal / GLSL layout.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Mat4 {
    pub cols: [[f32; 4]; 4],
}

impl Mat4 {
    pub const IDENTITY: Mat4 = Mat4 {
        cols: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
    };

    /// Pure 3-D translation.
    pub const fn translation(t: Vec3) -> Mat4 {
        Mat4 {
            cols: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [t.x, t.y, t.z, 1.0],
            ],
        }
    }

    /// Pure 3-D scale.
    pub const fn scale(s: Vec3) -> Mat4 {
        Mat4 {
            cols: [
                [s.x, 0.0, 0.0, 0.0],
                [0.0, s.y, 0.0, 0.0],
                [0.0, 0.0, s.z, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    /// Rotation around the X axis by `angle` radians (right-hand rule).
    pub fn rotation_x(angle: f32) -> Mat4 {
        let (s, c) = angle.sin_cos();
        Mat4 {
            cols: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, c, s, 0.0],
                [0.0, -s, c, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    /// Rotation around the Y axis by `angle` radians (right-hand rule).
    pub fn rotation_y(angle: f32) -> Mat4 {
        let (s, c) = angle.sin_cos();
        Mat4 {
            cols: [
                [c, 0.0, -s, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [s, 0.0, c, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    /// Rotation around the Z axis by `angle` radians (right-hand rule).
    pub fn rotation_z(angle: f32) -> Mat4 {
        let (s, c) = angle.sin_cos();
        Mat4 {
            cols: [
                [c, s, 0.0, 0.0],
                [-s, c, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    /// Right-handed camera view matrix looking from `eye` toward `target`.
    pub fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Mat4 {
        let f = (target - eye).normalize();
        let s = f.cross(up).normalize();
        let u = s.cross(f);
        Mat4 {
            cols: [
                [s.x, u.x, -f.x, 0.0],
                [s.y, u.y, -f.y, 0.0],
                [s.z, u.z, -f.z, 0.0],
                [-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0],
            ],
        }
    }

    /// Right-handed perspective projection mapping depth into Metal `[0, 1]`.
    pub fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
        let g = 1.0 / (fov_y * 0.5).tan();
        let k = far / (near - far);
        Mat4 {
            cols: [
                [g / aspect, 0.0, 0.0, 0.0],
                [0.0, g, 0.0, 0.0],
                [0.0, 0.0, k, -1.0],
                [0.0, 0.0, near * k, 0.0],
            ],
        }
    }

    /// Right-handed orthographic projection mapping depth into Metal `[0, 1]`.
    pub fn orthographic(left: f32, right: f32, bottom: f32, top: f32, near: f32, far: f32) -> Mat4 {
        let rl = right - left;
        let tb = top - bottom;
        let nf = near - far;
        Mat4 {
            cols: [
                [2.0 / rl, 0.0, 0.0, 0.0],
                [0.0, 2.0 / tb, 0.0, 0.0],
                [0.0, 0.0, 1.0 / nf, 0.0],
                [-(right + left) / rl, -(top + bottom) / tb, near / nf, 1.0],
            ],
        }
    }

    /// Multiply `self * v`.
    pub fn mul_vec4(&self, v: Vec4) -> Vec4 {
        let c = &self.cols;
        Vec4::new(
            c[0][0] * v.x + c[1][0] * v.y + c[2][0] * v.z + c[3][0] * v.w,
            c[0][1] * v.x + c[1][1] * v.y + c[2][1] * v.z + c[3][1] * v.w,
            c[0][2] * v.x + c[1][2] * v.y + c[2][2] * v.z + c[3][2] * v.w,
            c[0][3] * v.x + c[1][3] * v.y + c[2][3] * v.z + c[3][3] * v.w,
        )
    }

    /// Multiply `self * rhs`.
    pub fn mul_mat4(&self, rhs: &Mat4) -> Mat4 {
        let mut out = [[0.0f32; 4]; 4];
        for col in 0..4 {
            let r = rhs.cols[col];
            let v = self.mul_vec4(Vec4::new(r[0], r[1], r[2], r[3]));
            out[col] = [v.x, v.y, v.z, v.w];
        }
        Mat4 { cols: out }
    }

    /// Transform a 3-D point with perspective divide.
    pub fn transform_point(&self, p: Vec3) -> Vec3 {
        let v = self.mul_vec4(Vec4::point(p));
        if v.w.abs() > 1e-9 {
            v.xyz() * (1.0 / v.w)
        } else {
            v.xyz()
        }
    }

    /// Format the 4x4 matrix into 4 aligned ASCII rows.
    pub fn rows_text(&self) -> [String; 4] {
        let c = &self.cols;
        [
            format!(
                "| {:+5.2} {:+5.2} {:+5.2} {:+5.2} |",
                c[0][0], c[1][0], c[2][0], c[3][0]
            ),
            format!(
                "| {:+5.2} {:+5.2} {:+5.2} {:+5.2} |",
                c[0][1], c[1][1], c[2][1], c[3][1]
            ),
            format!(
                "| {:+5.2} {:+5.2} {:+5.2} {:+5.2} |",
                c[0][2], c[1][2], c[2][2], c[3][2]
            ),
            format!(
                "| {:+5.2} {:+5.2} {:+5.2} {:+5.2} |",
                c[0][3], c[1][3], c[2][3], c[3][3]
            ),
        ]
    }
}

/// A triangle-list 3-D mesh with base face colors.
struct Mesh {
    verts: Vec<Vec3>,
    tris: Vec<([usize; 3], Color)>,
    edges: Vec<[usize; 2]>,
}

/// A triangle ready to be depth-sorted and drawn in screen space.
struct DrawTri {
    pts: [(f32, f32); 3],
    depth: f32,
    fill: Color,
    wire: bool,
}

/// 3-D software renderer targeting the right-hand `Plot` rectangle.
struct Viewport3D {
    rect: (f32, f32, f32, f32),
    view: Mat4,
    proj: Mat4,
    light_dir: Vec3,
    tris: Vec<DrawTri>,
}

impl Viewport3D {
    fn new(plot: &Plot, view: Mat4, proj: Mat4) -> Viewport3D {
        Viewport3D {
            rect: (plot.x, plot.y, plot.w, plot.h),
            view,
            proj,
            light_dir: Vec3::new(0.45, 0.80, 0.55).normalize(),
            tris: Vec::new(),
        }
    }

    /// Map NDC `(-1..1, -1..1)` to screen coordinates inside `self.rect`.
    fn ndc_to_screen(&self, ndc: Vec3) -> (f32, f32) {
        let (x, y, w, h) = self.rect;
        (x + (ndc.x + 1.0) * 0.5 * w, y + (1.0 - ndc.y) * 0.5 * h)
    }

    /// Project a single view-space point (must satisfy `p.z < -NEAR`) to `(screen, ndc)`.
    fn project_view(&self, p_view: Vec3) -> Option<((f32, f32), Vec3)> {
        let clip = self.proj.mul_vec4(Vec4::point(p_view));
        if clip.w.abs() < 1e-6 {
            return None;
        }
        let ndc = clip.xyz() * (1.0 / clip.w);
        Some((self.ndc_to_screen(ndc), ndc))
    }

    /// Draw a 3-D line segment in world space, clipped against the near plane
    /// and the 2-D viewport border.
    fn line_3d(&self, f: &mut Frame, a_world: Vec3, b_world: Vec3, width: f32, color: Color) {
        let mut a = self.view.mul_vec4(Vec4::point(a_world)).xyz();
        let mut b = self.view.mul_vec4(Vec4::point(b_world)).xyz();
        // Clip against view-space near plane z = -NEAR (points in front have z < -NEAR).
        let z_near = -NEAR;
        let a_in = a.z <= z_near;
        let b_in = b.z <= z_near;
        if !a_in && !b_in {
            return;
        }
        if a_in != b_in {
            let t = (z_near - a.z) / (b.z - a.z);
            let cut = a.lerp(b, t);
            if a_in {
                b = cut;
            } else {
                a = cut;
            }
        }
        let (Some((sa, _)), Some((sb, _))) = (self.project_view(a), self.project_view(b)) else {
            return;
        };
        if let Some((p0, p1)) = clip_line_rect(sa, sb, self.rect) {
            f.line(p0.0, p0.1, p1.0, p1.1, width, color);
        }
    }

    /// Draw a label at a 3-D world point if it projects inside the viewport.
    fn label_3d(&self, f: &mut Frame, p_world: Vec3, label: &str, color: Color) {
        let pv = self.view.mul_vec4(Vec4::point(p_world)).xyz();
        if pv.z > -NEAR {
            return;
        }
        let Some(((sx, sy), _)) = self.project_view(pv) else {
            return;
        };
        let (rx, ry, rw, rh) = self.rect;
        if sx > rx + 8.0 && sx < rx + rw - 24.0 && sy > ry + 8.0 && sy < ry + rh - 20.0 {
            f.text(sx + 6.0, sy - 8.0, 2.2, label, color);
        }
    }

    /// Draw a 3-D XZ floor grid and RGB world axes.
    fn draw_floor_and_axes(&self, f: &mut Frame, extent: i32, axis_len: f32) {
        let e = extent as f32;
        for k in -extent..=extent {
            let kf = k as f32;
            let color = if k == 0 { DIM } else { FLOOR_COLOR };
            self.line_3d(f, Vec3::new(kf, 0.0, -e), Vec3::new(kf, 0.0, e), 1.5, color);
            self.line_3d(f, Vec3::new(-e, 0.0, kf), Vec3::new(e, 0.0, kf), 1.5, color);
        }
        self.line_3d(
            f,
            Vec3::ZERO,
            Vec3::new(axis_len, 0.0, 0.0),
            3.0,
            Color::RED,
        );
        self.line_3d(
            f,
            Vec3::ZERO,
            Vec3::new(0.0, axis_len, 0.0),
            3.0,
            Color::GREEN,
        );
        self.line_3d(
            f,
            Vec3::ZERO,
            Vec3::new(0.0, 0.0, axis_len),
            3.0,
            Color::CYAN,
        );
        self.label_3d(f, Vec3::new(axis_len + 0.25, 0.0, 0.0), "+X", Color::RED);
        self.label_3d(f, Vec3::new(0.0, axis_len + 0.25, 0.0), "+Y", Color::GREEN);
        self.label_3d(f, Vec3::new(0.0, 0.0, axis_len + 0.25), "+Z", Color::CYAN);
    }

    /// Draw a 3-D ring in a coordinate plane (for Euler gimbal guides).
    fn draw_ring(&self, f: &mut Frame, center: Vec3, radius: f32, axis: usize, color: Color) {
        let segs = 48;
        for k in 0..segs {
            let a0 = k as f32 / segs as f32 * TAU;
            let a1 = (k + 1) as f32 / segs as f32 * TAU;
            let pt = |a: f32| match axis {
                0 => Vec3::new(0.0, a.cos() * radius, a.sin() * radius),
                1 => Vec3::new(a.cos() * radius, 0.0, a.sin() * radius),
                _ => Vec3::new(a.cos() * radius, a.sin() * radius, 0.0),
            };
            self.line_3d(f, center + pt(a0), center + pt(a1), 2.5, color);
        }
    }

    /// Queue a shaded 3-D mesh transformed by `model` into the painter list.
    fn push_mesh(&mut self, mesh: &Mesh, model: &Mat4, tint: Option<Color>, wire: bool) {
        let world_verts: Vec<Vec3> = mesh
            .verts
            .iter()
            .map(|&v| model.mul_vec4(Vec4::point(v)).xyz())
            .collect();
        let view_verts: Vec<Vec3> = world_verts
            .iter()
            .map(|&v| self.view.mul_vec4(Vec4::point(v)).xyz())
            .collect();

        for &([i0, i1, i2], base) in &mesh.tris {
            let (w0, w1, w2) = (world_verts[i0], world_verts[i1], world_verts[i2]);
            let (v0, v1, v2) = (view_verts[i0], view_verts[i1], view_verts[i2]);
            // Skip triangles that cross or sit behind the near plane.
            if v0.z > -NEAR || v1.z > -NEAR || v2.z > -NEAR {
                continue;
            }
            let (Some((s0, n0)), Some((s1, n1)), Some((s2, n2))) = (
                self.project_view(v0),
                self.project_view(v1),
                self.project_view(v2),
            ) else {
                continue;
            };
            // Backface culling in NDC (CCW front face has positive 2-D cross).
            let cross = (n1.x - n0.x) * (n2.y - n0.y) - (n1.y - n0.y) * (n2.x - n0.x);
            if cross <= 0.0 {
                continue;
            }
            // Lambertian directional shading + soft ambient fill.
            let normal = (w1 - w0).cross(w2 - w0).normalize();
            let diffuse = normal.dot(self.light_dir).max(0.0);
            let lit = 0.28 + 0.72 * diffuse;
            let c = tint.unwrap_or(base);
            let fill = Color::rgb(c.r * lit, c.g * lit, c.b * lit);
            // Average view-space depth (smaller / more negative = farther away).
            let depth = (v0.z + v1.z + v2.z) / 3.0;
            self.tris.push(DrawTri {
                pts: [s0, s1, s2],
                depth,
                fill,
                wire,
            });
        }
    }

    /// Draw a wireframe-only mesh transformed by `model`.
    fn draw_wire_mesh(&self, f: &mut Frame, mesh: &Mesh, model: &Mat4, width: f32, color: Color) {
        let world_verts: Vec<Vec3> = mesh
            .verts
            .iter()
            .map(|&v| model.mul_vec4(Vec4::point(v)).xyz())
            .collect();
        for &[a, b] in &mesh.edges {
            self.line_3d(f, world_verts[a], world_verts[b], width, color);
        }
    }

    /// Depth-sort queued triangles back-to-front and rasterize clipped to viewport.
    fn flush(&mut self, f: &mut Frame) {
        self.tris.sort_by(|a, b| {
            a.depth
                .partial_cmp(&b.depth)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for tri in &self.tris {
            let poly = clip_poly_rect(&tri.pts, self.rect);
            if poly.len() < 3 {
                continue;
            }
            for i in 1..poly.len() - 1 {
                f.tri(poly[0], poly[i], poly[i + 1], tri.fill);
            }
            if tri.wire {
                for i in 0..poly.len() {
                    let a = poly[i];
                    let b = poly[(i + 1) % poly.len()];
                    f.line(a.0, a.1, b.0, b.1, 1.5, WIRE_EDGE);
                }
            }
        }
        self.tris.clear();
    }
}

/// Liang-Barsky 2-D line clipping against `rect = (x, y, w, h)`.
fn clip_line_rect(
    a: (f32, f32),
    b: (f32, f32),
    rect: (f32, f32, f32, f32),
) -> Option<((f32, f32), (f32, f32))> {
    let (rx, ry, rw, rh) = rect;
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    for (o, d, lo, hi) in [(a.0, dx, rx, rx + rw), (a.1, dy, ry, ry + rh)] {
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
    Some((
        (a.0 + dx * t0, a.1 + dy * t0),
        (a.0 + dx * t1, a.1 + dy * t1),
    ))
}

/// Sutherland-Hodgman clip a 2-D polygon against `rect = (x, y, w, h)`.
fn clip_poly_rect(pts: &[(f32, f32)], rect: (f32, f32, f32, f32)) -> Vec<(f32, f32)> {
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
    let isect_x = |a: (f32, f32), b: (f32, f32), x: f32| {
        let t = (x - a.0) / (b.0 - a.0);
        (x, a.1 + (b.1 - a.1) * t)
    };
    let isect_y = |a: (f32, f32), b: (f32, f32), y: f32| {
        let t = (y - a.1) / (b.1 - a.1);
        (a.0 + (b.0 - a.0) * t, y)
    };
    poly = clip_edge(&poly, |p, b| p.0 >= b, isect_x, rx);
    poly = clip_edge(&poly, |p, b| p.0 <= b, isect_x, x_max);
    poly = clip_edge(&poly, |p, b| p.1 >= b, isect_y, ry);
    poly = clip_edge(&poly, |p, b| p.1 <= b, isect_y, y_max);
    poly
}

/// Procedural unit cube centered at the origin (side length `2 * half`).
fn cube_mesh(half: f32) -> Mesh {
    let h = half;
    let verts = vec![
        Vec3::new(-h, -h, -h), // 0
        Vec3::new(h, -h, -h),  // 1
        Vec3::new(h, h, -h),   // 2
        Vec3::new(-h, h, -h),  // 3
        Vec3::new(-h, -h, h),  // 4
        Vec3::new(h, -h, h),   // 5
        Vec3::new(h, h, h),    // 6
        Vec3::new(-h, h, h),   // 7
    ];
    let faces = [
        ([4, 5, 6, 7], Color::CYAN),    // +Z front
        ([1, 0, 3, 2], Color::BLUE),    // -Z back
        ([5, 1, 2, 6], Color::ORANGE),  // +X right
        ([0, 4, 7, 3], Color::MAGENTA), // -X left
        ([7, 6, 2, 3], Color::GREEN),   // +Y top
        ([0, 1, 5, 4], Color::YELLOW),  // -Y bottom
    ];
    let mut tris = Vec::with_capacity(12);
    for ([a, b, c, d], col) in faces {
        tris.push(([a, b, c], col));
        tris.push(([a, c, d], col));
    }
    let edges = vec![
        [0, 1],
        [1, 2],
        [2, 3],
        [3, 0],
        [4, 5],
        [5, 6],
        [6, 7],
        [7, 4],
        [0, 4],
        [1, 5],
        [2, 6],
        [3, 7],
    ];
    Mesh { verts, tris, edges }
}

/// Procedural square pyramid resting on `y = -0.8`, apex at `+1.1`.
fn pyramid_mesh() -> Mesh {
    let verts = vec![
        Vec3::new(-0.9, -0.8, -0.9),
        Vec3::new(0.9, -0.8, -0.9),
        Vec3::new(0.9, -0.8, 0.9),
        Vec3::new(-0.9, -0.8, 0.9),
        Vec3::new(0.0, 1.1, 0.0),
    ];
    let tris = vec![
        ([3, 2, 4], Color::CYAN),
        ([2, 1, 4], Color::ORANGE),
        ([1, 0, 4], Color::MAGENTA),
        ([0, 3, 4], Color::GREEN),
        ([0, 1, 2], Color::YELLOW),
        ([0, 2, 3], Color::YELLOW),
    ];
    let edges = vec![
        [0, 1],
        [1, 2],
        [2, 3],
        [3, 0],
        [0, 4],
        [1, 4],
        [2, 4],
        [3, 4],
    ];
    Mesh { verts, tris, edges }
}

/// Procedural asymmetric 3-D house/arrow prism so X/Y/Z orientation is unmistakable.
fn prism_mesh() -> Mesh {
    let verts = vec![
        Vec3::new(-0.7, -0.7, 0.9),  // 0 front-left-bottom
        Vec3::new(0.7, -0.7, 0.9),   // 1 front-right-bottom
        Vec3::new(0.7, 0.3, 0.9),    // 2 front-right-eave
        Vec3::new(0.0, 1.05, 0.9),   // 3 front-peak
        Vec3::new(-0.7, 0.3, 0.9),   // 4 front-left-eave
        Vec3::new(-0.7, -0.7, -0.9), // 5 back-left-bottom
        Vec3::new(0.7, -0.7, -0.9),  // 6 back-right-bottom
        Vec3::new(0.7, 0.3, -0.9),   // 7 back-right-eave
        Vec3::new(0.0, 1.05, -0.9),  // 8 back-peak
        Vec3::new(-0.7, 0.3, -0.9),  // 9 back-left-eave
    ];
    let tris = vec![
        // Front gable (+Z)
        ([0, 1, 2], Color::CYAN),
        ([0, 2, 4], Color::CYAN),
        ([4, 2, 3], Color::YELLOW),
        // Back gable (-Z)
        ([6, 5, 9], Color::BLUE),
        ([6, 9, 7], Color::BLUE),
        ([7, 9, 8], Color::MAGENTA),
        // Right wall (+X)
        ([1, 6, 7], Color::ORANGE),
        ([1, 7, 2], Color::ORANGE),
        // Right roof
        ([2, 7, 8], Color::RED),
        ([2, 8, 3], Color::RED),
        // Left roof
        ([3, 8, 9], Color::GREEN),
        ([3, 9, 4], Color::GREEN),
        // Left wall (-X)
        ([5, 0, 4], Color::MAGENTA),
        ([5, 4, 9], Color::MAGENTA),
        // Floor (-Y)
        ([5, 6, 1], Color::GRAY),
        ([5, 1, 0], Color::GRAY),
    ];
    let edges = vec![
        [0, 1],
        [1, 2],
        [2, 3],
        [3, 4],
        [4, 0],
        [5, 6],
        [6, 7],
        [7, 8],
        [8, 9],
        [9, 5],
        [0, 5],
        [1, 6],
        [2, 7],
        [3, 8],
        [4, 9],
    ];
    Mesh { verts, tris, edges }
}

/// Procedural UV torus centered at the origin (`major` radius, `minor` tube radius).
fn torus_mesh(major: f32, minor: f32, segs_u: usize, segs_v: usize) -> Mesh {
    let mut verts = Vec::with_capacity(segs_u * segs_v);
    for iu in 0..segs_u {
        let u = iu as f32 / segs_u as f32 * TAU;
        let (su, cu) = u.sin_cos();
        for iv in 0..segs_v {
            let v = iv as f32 / segs_v as f32 * TAU;
            let (sv, cv) = v.sin_cos();
            let r = major + minor * cv;
            verts.push(Vec3::new(r * cu, minor * sv, r * su));
        }
    }
    let mut tris = Vec::with_capacity(segs_u * segs_v * 2);
    let mut edges = Vec::with_capacity(segs_u * segs_v * 2);
    let idx = |iu: usize, iv: usize| (iu % segs_u) * segs_v + (iv % segs_v);
    for iu in 0..segs_u {
        let u = iu as f32 / segs_u as f32 * TAU;
        let col = Color::hsv(0.57 + 0.07 * u.sin(), 0.72, 0.95);
        for iv in 0..segs_v {
            let a = idx(iu, iv);
            let b = idx(iu + 1, iv);
            let c = idx(iu + 1, iv + 1);
            let d = idx(iu, iv + 1);
            // Winding chosen so normals point outward.
            tris.push(([a, c, b], col));
            tris.push(([a, d, c], col));
            edges.push([a, b]);
            edges.push([a, d]);
        }
    }
    Mesh { verts, tris, edges }
}

fn select_mesh(kind: usize) -> Mesh {
    match kind % 4 {
        1 => torus_mesh(0.85, 0.34, 18, 12),
        2 => pyramid_mesh(),
        3 => prism_mesh(),
        _ => cube_mesh(0.75),
    }
}

/// Update camera orbit `(yaw, pitch)` stored in `pts[0]` when dragging inside
/// the 3-D plot viewport. `pts[1]` tracks the previous mouse position and
/// `pts[2].x > 0.5` flags an active drag.
fn update_orbit_camera(f: &Frame, plot: &Plot, pts: &mut [Vec2], ui: &Ui) -> (f32, f32) {
    let (mx, my) = f.mouse();
    let inside = mx >= plot.x && mx <= plot.x + plot.w && my >= plot.y && my <= plot.y + plot.h;
    if f.input.mouse_pressed() && inside && !ui.scrub {
        pts[1] = Vec2::new(mx, my);
        pts[2].x = 1.0;
    }
    if pts[2].x > 0.5 {
        if f.input.mouse_down() && !ui.scrub {
            let dx = mx - pts[1].x;
            let dy = my - pts[1].y;
            pts[0].x -= dx * 0.006;
            pts[0].y = (pts[0].y + dy * 0.006).clamp(-1.35, 1.35);
            pts[1] = Vec2::new(mx, my);
        } else {
            pts[2].x = 0.0;
        }
    }
    (pts[0].x, pts[0].y)
}

/// Camera eye position on a sphere of radius `dist` around `target`.
fn orbit_eye(target: Vec3, dist: f32, yaw: f32, pitch: f32) -> Vec3 {
    let cp = pitch.cos();
    target
        + Vec3::new(
            dist * cp * yaw.sin(),
            dist * pitch.sin(),
            dist * cp * yaw.cos(),
        )
}

/// UP / DOWN options per 3-D mode.
pub fn option(mode: usize) -> Option<(&'static str, &'static [&'static str])> {
    match mode {
        0 => Some(("MESH", &MESHES)),
        1 => Some(("AXIS", &AXES)),
        2 => Some(("PROJ", &PROJECTIONS)),
        _ => Some(("STYLE", &STYLES)),
    }
}

/// Persistent camera orbit state (`pts[0] = (yaw, pitch)`). Resetting with `R`
/// snaps the 3-D camera back to the default 3/4 view.
pub fn points() -> Vec<Vec2> {
    vec![Vec2::new(0.62, 0.42), Vec2::ZERO, Vec2::ZERO]
}

/// Slider label per 3-D mode.
pub fn slider(mode: usize) -> &'static str {
    match mode {
        0 => "STAGE",
        1 => "ANGLE",
        2 => "FOV",
        _ => "TIME",
    }
}

/// 2-D handle dragging is disabled; `matrix3d` handles 3-D orbit drag itself.
pub fn used(_mode: usize) -> u16 {
    0
}

/// World rectangle (used only for the plot frame border).
pub fn world(_mode: usize) -> [Vec2; 2] {
    [Vec2::new(-1.0, -1.0), Vec2::new(1.0, 1.0)]
}

/// Page — interactive 3-D graphics powered by `Mat4` Model, View, and
/// Projection transforms. Drag inside the right viewport to orbit in 3-D.
pub fn page(f: &mut Frame, plot: &Plot, pts: &mut [Vec2], ui: &mut Ui) {
    let (yaw, pitch) = update_orbit_camera(f, plot, pts, ui);
    match ui.mode {
        0 => model_trs_page(f, plot, yaw, pitch, ui),
        1 => rotate_3d_page(f, plot, yaw, pitch, ui),
        2 => projection_page(f, plot, yaw, pitch, ui),
        _ => mvp_scene_page(f, plot, yaw, pitch, ui),
    }
}

/// Mode 0 — 3-D `Model = T * Ry * Rx * S` step-by-step animation on a solid mesh.
fn model_trs_page(f: &mut Frame, plot: &Plot, yaw: f32, pitch: f32, ui: &mut Ui) {
    let stage = sweep(ui, f, 0.14);
    let s_t = (stage * 3.0).clamp(0.0, 1.0);
    let r_t = (stage * 3.0 - 1.0).clamp(0.0, 1.0);
    let t_t = (stage * 3.0 - 2.0).clamp(0.0, 1.0);

    let target_s = Vec3::new(1.45, 0.75, 1.15);
    let target_r = Vec3::new(deg_to_rad(30.0), deg_to_rad(55.0), deg_to_rad(20.0));
    let target_t = Vec3::new(1.4, 0.85, -0.7);

    let cur_s = Vec3::new(1.0, 1.0, 1.0).lerp(target_s, s_t);
    let cur_r = target_r * r_t;
    let cur_t = target_t * t_t;

    let m_s = Mat4::scale(cur_s);
    let m_r = Mat4::rotation_z(cur_r.z)
        .mul_mat4(&Mat4::rotation_y(cur_r.y))
        .mul_mat4(&Mat4::rotation_x(cur_r.x));
    let m_t = Mat4::translation(cur_t);
    let model = m_t.mul_mat4(&m_r).mul_mat4(&m_s);

    let eye = orbit_eye(Vec3::new(0.4, 0.3, 0.0), 6.2, yaw, pitch);
    let view = Mat4::look_at(eye, Vec3::new(0.4, 0.3, 0.0), Vec3::Y);
    let proj = Mat4::perspective(deg_to_rad(48.0), plot.w / plot.h, NEAR, FAR);

    let mesh = select_mesh(ui.opt);
    let mut vp = Viewport3D::new(plot, view, proj);
    vp.draw_floor_and_axes(f, 4, 2.2);
    // Ghost wireframe at identity so the 3-D change is visible at a glance.
    vp.draw_wire_mesh(f, &mesh, &Mat4::IDENTITY, 1.5, DIM);
    vp.push_mesh(&mesh, &model, None, true);
    vp.flush(f);

    let phase = if stage < 1.0 / 3.0 {
        "STEP 1/3: SCALE S(1.45, 0.75, 1.15)"
    } else if stage < 2.0 / 3.0 {
        "STEP 2/3: ROTATE RZ * RY * RX"
    } else {
        "STEP 3/3: TRANSLATE T(1.4, 0.85, -0.7)"
    };
    let [r0, r1, r2, r3] = model.rows_text();
    formula(
        f,
        &[
            "# 3D MODEL MATRIX: T * R * S",
            "",
            "M = T(TX,TY,TZ) * RZ * RY * RX * S(SX,SY,SZ)",
            &format!("> {phase}"),
            &format!(
                "STAGE = {stage:.2}    MESH = {}",
                MESHES[ui.opt % MESHES.len()]
            ),
            "",
            "# LIVE 4X4 MODEL MATRIX",
            &r0,
            &r1,
            &r2,
            &r3,
            "",
            &format!("SCALE  ({:.2}, {:.2}, {:.2})", cur_s.x, cur_s.y, cur_s.z),
            &format!(
                "ROT    ({:.0}, {:.0}, {:.0}) DEG",
                rad_to_deg(cur_r.x),
                rad_to_deg(cur_r.y),
                rad_to_deg(cur_r.z)
            ),
            &format!("MOVE   ({:+.2}, {:+.2}, {:+.2})", cur_t.x, cur_t.y, cur_t.z),
            "",
            "> GRAY WIREFRAME: ORIGINAL MESH AT ORIGIN.",
            "> DRAG INSIDE THE 3D VIEWPORT TO ORBIT CAMERA!",
            "> UP/DOWN CHANGES MESH. R RESETS VIEW.",
        ],
    );
}

/// Mode 1 — 3-D rotations around X, Y, Z axes with glowing 3-D gimbal rings.
fn rotate_3d_page(f: &mut Frame, plot: &Plot, yaw: f32, pitch: f32, ui: &mut Ui) {
    let angle = sweep(ui, f, 0.12) * TAU;
    let axis = ui.opt % AXES.len();
    let model = match axis {
        0 => Mat4::rotation_y(angle),
        1 => Mat4::rotation_x(angle),
        2 => Mat4::rotation_z(angle),
        _ => Mat4::rotation_z(angle * 0.5)
            .mul_mat4(&Mat4::rotation_y(angle))
            .mul_mat4(&Mat4::rotation_x(angle * 0.7)),
    };

    let eye = orbit_eye(Vec3::ZERO, 5.4, yaw, pitch);
    let view = Mat4::look_at(eye, Vec3::ZERO, Vec3::Y);
    let proj = Mat4::perspective(deg_to_rad(46.0), plot.w / plot.h, NEAR, FAR);

    let mesh = prism_mesh();
    let mut vp = Viewport3D::new(plot, view, proj);
    vp.draw_floor_and_axes(f, 3, 2.0);
    // Draw the 3-D gimbal ring(s) for the active rotation axis.
    match axis {
        0 => vp.draw_ring(f, Vec3::ZERO, 1.85, 1, Color::GREEN),
        1 => vp.draw_ring(f, Vec3::ZERO, 1.85, 0, Color::RED),
        2 => vp.draw_ring(f, Vec3::ZERO, 1.85, 2, Color::CYAN),
        _ => {
            vp.draw_ring(f, Vec3::ZERO, 2.05, 0, Color::RED);
            vp.draw_ring(f, Vec3::ZERO, 1.90, 1, Color::GREEN);
            vp.draw_ring(f, Vec3::ZERO, 1.75, 2, Color::CYAN);
        }
    }
    vp.push_mesh(&mesh, &model, None, true);
    vp.flush(f);

    let [r0, r1, r2, r3] = model.rows_text();
    let eq = match axis {
        0 => "RY: X'=X COS + Z SIN,  Z'=-X SIN + Z COS",
        1 => "RX: Y'=Y COS - Z SIN,  Z'= Y SIN + Z COS",
        2 => "RZ: X'=X COS - Y SIN,  Y'= X SIN + Y COS",
        _ => "R = RZ(0.5 A) * RY(A) * RX(0.7 A)",
    };
    formula(
        f,
        &[
            &format!("# 3D ROTATION: {}", AXES[axis]),
            "",
            eq,
            &format!("ANGLE = {:5.1} DEG  ({angle:.3} RAD)", rad_to_deg(angle)),
            "",
            "# LIVE 4X4 ROTATION MATRIX",
            &r0,
            &r1,
            &r2,
            &r3,
            "",
            "> RIGHT-HAND RULE: THUMB ALONG +AXIS, FINGERS",
            "> CURL IN THE POSITIVE ROTATION DIRECTION.",
            "> RED RING = X, GREEN RING = Y, CYAN RING = Z.",
            "",
            "> UP/DOWN SWITCHES AXIS. DRAG VIEWPORT TO ORBIT.",
        ],
    );
}

/// Mode 2 — Perspective vs Orthographic projection and interactive FOV slider.
fn projection_page(f: &mut Frame, plot: &Plot, yaw: f32, pitch: f32, ui: &mut Ui) {
    let ortho = (ui.opt % PROJECTIONS.len()) == 1;
    // Slider scrubs FOV from 45 deg (natural) up to 110 deg (dramatic wide-angle).
    let fov_deg = 45.0 + ui.value * 65.0;
    let fov_rad = deg_to_rad(fov_deg);
    let aspect = plot.w / plot.h;

    let target = Vec3::new(0.0, 0.3, -1.5);
    let eye = orbit_eye(target, 6.8, yaw, pitch);
    let view = Mat4::look_at(eye, target, Vec3::Y);
    let half_h = 3.2;
    let proj = if ortho {
        Mat4::orthographic(
            -half_h * aspect,
            half_h * aspect,
            -half_h,
            half_h,
            NEAR,
            FAR,
        )
    } else {
        Mat4::perspective(fov_rad, aspect, NEAR, FAR)
    };

    let cube = cube_mesh(0.55);
    let mut vp = Viewport3D::new(plot, view, proj);
    vp.draw_floor_and_axes(f, 5, 2.5);
    // A row of identical cubes receding into -Z to make perspective foreshortening clear.
    for (i, z) in [1.5, -0.5, -2.5, -4.5].iter().enumerate() {
        let tint = Color::hsv(0.52 + i as f32 * 0.12, 0.72, 0.96);
        let left = Mat4::translation(Vec3::new(-1.5, 0.55, *z));
        let right = Mat4::translation(Vec3::new(1.5, 0.55, *z));
        vp.push_mesh(&cube, &left, Some(tint), true);
        vp.push_mesh(&cube, &right, Some(tint), true);
    }
    vp.flush(f);

    let [r0, r1, r2, r3] = proj.rows_text();
    let g = 1.0 / (fov_rad * 0.5).tan();
    formula(
        f,
        &[
            &format!("# 3D PROJECTION: {}", PROJECTIONS[ui.opt % 2]),
            "",
            if ortho {
                "ORTHO: PARALLEL RAYS, NO DEPTH SHRINKING"
            } else {
                "PERSPECTIVE: X_NDC = (G/ASPECT) * X / (-Z)"
            },
            if ortho {
                "W_CLIP = 1.0  (DISTANT CUBES STAY SAME SIZE)"
            } else {
                "W_CLIP = -Z   (DISTANT CUBES SHRINK BY 1/Z)"
            },
            "",
            &format!("FOV = {fov_deg:.1} DEG   G = 1/TAN(FOV/2) = {g:.2}"),
            &format!("ASPECT = {aspect:.2}   NEAR = {NEAR:.2}   FAR = {FAR:.0}"),
            "",
            "# LIVE 4X4 PROJECTION MATRIX P",
            &r0,
            &r1,
            &r2,
            &r3,
            "",
            "> ALL 8 CUBES ARE IDENTICAL IN WORLD SIZE.",
            "> UP/DOWN TOGGLES PERSPECTIVE VS ORTHOGRAPHIC.",
            "> SLIDER CHANGES FOV (TELEPHOTO <-> WIDE ANGLE).",
            "> DRAG VIEWPORT TO ORBIT IN 3D.",
        ],
    );
}

/// Mode 3 — Complete multi-object 3-D scene driven by `P * V * M`.
fn mvp_scene_page(f: &mut Frame, plot: &Plot, yaw: f32, pitch: f32, ui: &mut Ui) {
    let t = sweep(ui, f, 0.10) * TAU;
    let style = ui.opt % STYLES.len();
    let (solid, wire) = (style != 2, style != 1);

    let eye = orbit_eye(Vec3::new(0.0, 0.5, 0.0), 7.6, yaw, pitch);
    let view = Mat4::look_at(eye, Vec3::new(0.0, 0.5, 0.0), Vec3::Y);
    let proj = Mat4::perspective(deg_to_rad(48.0), plot.w / plot.h, NEAR, FAR);

    let torus = torus_mesh(0.85, 0.30, 18, 12);
    let cube = cube_mesh(0.48);
    let pyramid = pyramid_mesh();

    // Central spinning torus.
    let m_torus = Mat4::translation(Vec3::new(0.0, 1.15, 0.0))
        .mul_mat4(&Mat4::rotation_y(t))
        .mul_mat4(&Mat4::rotation_x(FRAC_PI_2 * 0.55 + 0.35 * t.sin()));

    // Orbiting cube and pyramid.
    let orbit_r = 2.4;
    let m_cube = Mat4::translation(Vec3::new(
        orbit_r * t.cos(),
        0.55 + 0.35 * (2.0 * t).sin(),
        orbit_r * t.sin(),
    ))
    .mul_mat4(&Mat4::rotation_y(-2.0 * t))
    .mul_mat4(&Mat4::rotation_z(t));

    let m_pyr = Mat4::translation(Vec3::new(
        orbit_r * (t + PI).cos(),
        0.65,
        orbit_r * (t + PI).sin(),
    ))
    .mul_mat4(&Mat4::rotation_y(t))
    .mul_mat4(&Mat4::scale(Vec3::new(0.62, 0.62, 0.62)));

    let mut vp = Viewport3D::new(plot, view, proj);
    vp.draw_floor_and_axes(f, 4, 3.0);
    if solid {
        vp.push_mesh(&torus, &m_torus, None, wire);
        vp.push_mesh(&cube, &m_cube, None, wire);
        vp.push_mesh(&pyramid, &m_pyr, None, wire);
        vp.flush(f);
    } else {
        vp.draw_wire_mesh(f, &torus, &m_torus, 2.0, Color::CYAN);
        vp.draw_wire_mesh(f, &cube, &m_cube, 2.0, Color::YELLOW);
        vp.draw_wire_mesh(f, &pyramid, &m_pyr, 2.0, Color::ORANGE);
    }

    let mvp = proj.mul_mat4(&view).mul_mat4(&m_torus);
    let [r0, r1, r2, r3] = mvp.rows_text();
    formula(
        f,
        &[
            "# 3D GRAPHICS PIPELINE (MVP)",
            "",
            "V_CLIP = P * V * M * V_LOCAL",
            "V_NDC  = V_CLIP.XYZ / V_CLIP.W",
            "",
            "> 1. MODEL (M): LOCAL -> WORLD SPACE",
            "> 2. VIEW  (V): WORLD -> CAMERA SPACE (LOOKAT)",
            "> 3. PROJ  (P): CAMERA -> CLIP FRUSTUM",
            "> 4. DIVIDE BY W -> SCREEN + DEPTH SORT + LIGHT",
            "",
            &format!(
                "STYLE: {}   EYE = ({:+.1}, {:+.1}, {:+.1})",
                STYLES[style], eye.x, eye.y, eye.z
            ),
            "",
            "# LIVE P * V * M (CENTRAL TORUS)",
            &r0,
            &r1,
            &r2,
            &r3,
            "",
            "> DRAG VIEWPORT TO ORBIT IN 3D. R RESETS CAMERA.",
            "> UP/DOWN: SOLID+WIRE / SOLID / WIREFRAME.",
        ],
    );
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::{Mat4, Vec3, Vec4, clip_line_rect, clip_poly_rect};
    use crate::trigonometry::deg_to_rad;
    use crate::vector2::close;

    fn near3(a: Vec3, b: Vec3) -> bool {
        close(a.x, b.x) && close(a.y, b.y) && close(a.z, b.z)
    }

    #[test]
    fn mat4_translation_scale_and_rotations() {
        let p = Vec3::new(1.0, 2.0, 3.0);
        assert!(near3(
            Mat4::translation(Vec3::new(10.0, -5.0, 2.0)).transform_point(p),
            Vec3::new(11.0, -3.0, 5.0)
        ));
        assert!(near3(
            Mat4::scale(Vec3::new(2.0, 3.0, 4.0)).transform_point(p),
            Vec3::new(2.0, 6.0, 12.0)
        ));
        // Right-hand rotations by +90 deg:
        // Rx: Y -> Z,  Z -> -Y
        assert!(near3(
            Mat4::rotation_x(FRAC_PI_2).transform_point(Vec3::Y),
            Vec3::Z
        ));
        // Ry: Z -> X,  X -> -Z
        assert!(near3(
            Mat4::rotation_y(FRAC_PI_2).transform_point(Vec3::Z),
            Vec3::X
        ));
        // Rz: X -> Y,  Y -> -X
        assert!(near3(
            Mat4::rotation_z(FRAC_PI_2).transform_point(Vec3::X),
            Vec3::Y
        ));
    }

    #[test]
    fn look_at_places_target_on_negative_z() {
        let eye = Vec3::new(0.0, 0.0, 5.0);
        let view = Mat4::look_at(eye, Vec3::ZERO, Vec3::Y);
        assert!(near3(view.transform_point(eye), Vec3::ZERO));
        assert!(near3(
            view.transform_point(Vec3::ZERO),
            Vec3::new(0.0, 0.0, -5.0)
        ));
        assert!(near3(
            view.transform_point(Vec3::X),
            Vec3::new(1.0, 0.0, -5.0)
        ));
    }

    #[test]
    fn perspective_maps_near_and_far_to_metal_depth_range() {
        let near = 1.0;
        let far = 100.0;
        let proj = Mat4::perspective(deg_to_rad(90.0), 1.0, near, far);
        // At z = -near: w = near, z_ndc = 0.0.
        let p_near = proj.mul_vec4(Vec4::point(Vec3::new(0.0, 0.0, -near)));
        assert!(close(p_near.w, near));
        assert!(close(p_near.z / p_near.w, 0.0));
        // At z = -far: w = far, z_ndc = 1.0.
        let p_far = proj.mul_vec4(Vec4::point(Vec3::new(0.0, 0.0, -far)));
        assert!(close(p_far.w, far));
        assert!(close(p_far.z / p_far.w, 1.0));
        // Perspective divide shrinks a point twice as far to half the NDC size.
        let close_pt = proj.transform_point(Vec3::new(1.0, 0.0, -2.0));
        let far_pt = proj.transform_point(Vec3::new(1.0, 0.0, -4.0));
        assert!(close(close_pt.x, 2.0 * far_pt.x));
    }

    #[test]
    fn orthographic_preserves_size_across_depth() {
        let proj = Mat4::orthographic(-2.0, 2.0, -2.0, 2.0, 1.0, 10.0);
        let a = proj.transform_point(Vec3::new(1.0, 1.0, -1.0));
        let b = proj.transform_point(Vec3::new(1.0, 1.0, -10.0));
        assert!(close(a.x, 0.5) && close(b.x, 0.5));
        assert!(close(a.z, 0.0) && close(b.z, 1.0));
    }

    #[test]
    fn viewport_clippers_stay_inside_rect() {
        let rect = (10.0, 20.0, 100.0, 80.0);
        let (p0, p1) = clip_line_rect((-50.0, 60.0), (200.0, 60.0), rect).expect("crosses");
        assert!(close(p0.0, 10.0) && close(p1.0, 110.0));
        assert!(clip_line_rect((-50.0, 0.0), (-10.0, 0.0), rect).is_none());

        let tri = [(0.0, 50.0), (60.0, 0.0), (60.0, 120.0)];
        let clipped = clip_poly_rect(&tri, rect);
        assert!(clipped.len() >= 3);
        for (x, y) in clipped {
            assert!(x >= 10.0 - 1e-4 && x <= 110.0 + 1e-4);
            assert!(y >= 20.0 - 1e-4 && y <= 100.0 + 1e-4);
        }
    }
}
