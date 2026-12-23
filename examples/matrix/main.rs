//! `matrix` — standalone interactive 2-D linear transformation explorer.
//!
//! Explore how different 2x2 matrix entries (`a11, a12, a21, a22`) warp the
//! coordinate grid and basis vectors in real time.
//!
//! ```text
//! cargo run --example matrix
//! ```
//!
//! Click `TRANSFORMATION` to open the preset menu (`Horizontal shear`,
//! `Rotation 45 DEG`, `Anisotropic scale`, `Reflection (y=x)`, `Squeeze
//! mapping`, `Projection (x-axis)`, `Custom matrix`), adjust `a11..a22` with
//! sliders, `-`/`+` buttons, or direct numeric typing, or drag `i-hat`,
//! `j-hat`, and `v` directly on the grid.

#[path = "../gui/mod.rs"]
mod gui;
mod math;

use std::f32::consts::FRAC_PI_4;

use gui::{Color, Frame, key};
use math::{CUSTOM_PRESET, Mat2, PRESETS, ROTATION_PRESET, Vec2, clip_poly_rect, clip_seg};

const W: f64 = 1040.0;
const H: f64 = 680.0;

const BG: Color = Color::rgb(0.05, 0.06, 0.09);
const PANEL: Color = Color::rgb(0.09, 0.10, 0.15);
const CARD: Color = Color::rgb(0.12, 0.14, 0.20);
const CARD_HI: Color = Color::rgb(0.17, 0.20, 0.28);
const EDGE: Color = Color::rgb(0.24, 0.27, 0.37);
const ACCENT: Color = Color::rgb(0.30, 0.62, 1.00);
const INK: Color = Color::rgb(0.90, 0.92, 0.97);
const DIM: Color = Color::rgb(0.50, 0.54, 0.65);

const REF_GRID: Color = Color::rgb(0.11, 0.13, 0.18);
const REF_AXIS: Color = Color::rgb(0.26, 0.29, 0.38);
const WARP_GRID: Color = Color::rgb(0.13, 0.32, 0.42);
const WARP_AXIS: Color = Color::rgb(0.28, 0.58, 0.78);

const I_COLOR: Color = Color::rgb(1.00, 0.36, 0.38);
const J_COLOR: Color = Color::rgb(0.24, 0.90, 0.52);
const V_COLOR: Color = Color::rgb(1.00, 0.84, 0.26);

const POS_FILL: Color = Color::rgb(0.09, 0.24, 0.30);
const NEG_FILL: Color = Color::rgb(0.34, 0.12, 0.16);

const ENTRY_MIN: f32 = -2.5;
const ENTRY_MAX: f32 = 2.5;
const WORLD_HALF: f32 = 4.2;

/// Asymmetric F-glyph inside `[0, 1]^2` so rotations and reflections are obvious.
const GLYPH_F: [Vec2; 10] = [
    Vec2::new(0.18, 0.12),
    Vec2::new(0.36, 0.12),
    Vec2::new(0.36, 0.46),
    Vec2::new(0.70, 0.46),
    Vec2::new(0.70, 0.62),
    Vec2::new(0.36, 0.62),
    Vec2::new(0.36, 0.78),
    Vec2::new(0.84, 0.78),
    Vec2::new(0.84, 0.93),
    Vec2::new(0.18, 0.93),
];

/// Which interactive control is currently being dragged.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Drag {
    None,
    Entry(usize),
    Morph,
    IHat,
    JHat,
    VecV,
}

/// Interactive state of the standalone matrix explorer.
struct State {
    preset: usize,
    clockwise: bool,
    menu_open: bool,
    target: Mat2,
    t: f32,
    playing: bool,
    show_v: bool,
    vec_v: Vec2,
    drag: Drag,
    /// Optional index (`0..4`) currently being edited via keyboard input.
    editing: Option<usize>,
    edit_buf: String,
}

impl State {
    fn new() -> State {
        State {
            preset: 0,
            clockwise: false,
            menu_open: false,
            target: PRESETS[0].matrix.unwrap_or(Mat2::IDENTITY),
            t: 1.0,
            playing: false,
            show_v: true,
            vec_v: Vec2::new(1.5, 1.0),
            drag: Drag::None,
            editing: None,
            edit_buf: String::new(),
        }
    }

    /// Select a preset from the dropdown menu.
    fn pick_preset(&mut self, index: usize) {
        self.preset = index % PRESETS.len();
        self.menu_open = false;
        self.editing = None;
        if self.preset == ROTATION_PRESET {
            self.target = if self.clockwise {
                Mat2::rotation_cw(FRAC_PI_4)
            } else {
                Mat2::rotation_ccw(FRAC_PI_4)
            };
            self.t = 0.0;
            self.playing = true;
        } else if let Some(m) = PRESETS[self.preset].matrix {
            self.target = m;
            self.t = 0.0;
            self.playing = true;
        } else {
            self.t = 1.0;
            self.playing = false;
        }
    }

    /// Switch rotation direction (`CW` or `CCW`) and animate the 45-degree turn.
    fn set_rotation_dir(&mut self, clockwise: bool) {
        self.clockwise = clockwise;
        self.pick_preset(ROTATION_PRESET);
    }

    /// Mark the matrix as custom whenever the user directly edits entries.
    fn sync_preset_tag(&mut self) {
        if self.target.approx_eq(Mat2::rotation_ccw(FRAC_PI_4)) {
            self.preset = ROTATION_PRESET;
            self.clockwise = false;
        } else if self.target.approx_eq(Mat2::rotation_cw(FRAC_PI_4)) {
            self.preset = ROTATION_PRESET;
            self.clockwise = true;
        } else if let Some(found) = PRESETS
            .iter()
            .position(|p| p.matrix.is_some_and(|m| m.approx_eq(self.target)))
        {
            self.preset = found;
        } else {
            self.preset = CUSTOM_PRESET;
        }
    }

    /// Display name for the currently selected preset.
    fn preset_label(&self) -> &'static str {
        if self.preset == ROTATION_PRESET {
            if self.clockwise {
                "ROTATION 45 DEG (CW)"
            } else {
                "ROTATION 45 DEG (CCW)"
            }
        } else {
            PRESETS[self.preset].name
        }
    }

    /// Short description line under the dropdown.
    fn preset_note(&self) -> &'static str {
        if self.preset == ROTATION_PRESET {
            if self.clockwise {
                "CLOCKWISE -45 DEG: [COS, SIN; -SIN, COS]."
            } else {
                "COUNTER-CLOCKWISE +45 DEG: [COS, -SIN; SIN, COS]."
            }
        } else {
            PRESETS[self.preset].note
        }
    }

    /// Commit any in-progress typed numeric value.
    fn commit_edit(&mut self) {
        if let Some(idx) = self.editing.take()
            && let Ok(val) = self.edit_buf.trim().parse::<f32>()
            && val.is_finite()
        {
            self.target.set(idx, val.clamp(ENTRY_MIN, ENTRY_MAX));
            self.t = 1.0;
            self.playing = false;
            self.sync_preset_tag();
        }
        self.edit_buf.clear();
    }

    /// Begin typing a number into entry `idx`.
    fn begin_edit(&mut self, idx: usize) {
        self.commit_edit();
        self.editing = Some(idx);
        self.edit_buf = format!("{:.2}", self.target.get(idx));
    }

    /// Current interpolated matrix `lerp(I, target, t)`.
    fn current(&self) -> Mat2 {
        Mat2::IDENTITY.lerp(self.target, self.t)
    }
}

/// Square world-to-screen mapping for the right-hand canvas.
struct Canvas {
    rect: (f32, f32, f32, f32),
    cx: f32,
    cy: f32,
    scale: f32,
    min: Vec2,
    max: Vec2,
}

impl Canvas {
    fn fit(rect: (f32, f32, f32, f32), half_extent: f32) -> Canvas {
        let (x, y, w, h) = rect;
        let scale = w.min(h) / (2.0 * half_extent);
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let half_w = w * 0.5 / scale;
        let half_h = h * 0.5 / scale;
        Canvas {
            rect,
            cx,
            cy,
            scale,
            min: Vec2::new(-half_w, -half_h),
            max: Vec2::new(half_w, half_h),
        }
    }

    fn pt(&self, p: Vec2) -> (f32, f32) {
        (self.cx + p.x * self.scale, self.cy - p.y * self.scale)
    }

    fn world(&self, sx: f32, sy: f32) -> Vec2 {
        Vec2::new((sx - self.cx) / self.scale, (self.cy - sy) / self.scale)
    }

    fn seg(&self, f: &mut Frame, a: Vec2, b: Vec2, width: f32, color: Color) {
        if let Some((p, q)) = clip_seg(a, b, self.min, self.max) {
            let (s0, s1) = (self.pt(p), self.pt(q));
            f.line(s0.0, s0.1, s1.0, s1.1, width, color);
        }
    }

    fn arrow(&self, f: &mut Frame, from: Vec2, to: Vec2, width: f32, color: Color) {
        let dir = to - from;
        if dir.length() < 1e-4 {
            return;
        }
        self.seg(f, from, to, width, color);
        if !in_bounds(to, self.min, self.max) {
            return;
        }
        let u = dir.normalize();
        let head = 20.0 / self.scale;
        let half = 8.0 / self.scale;
        let back = to - u * head;
        let side = u.perp() * half;
        let tri = [self.pt(to), self.pt(back + side), self.pt(back - side)];
        let poly = clip_poly_rect(&tri, self.rect);
        for i in 1..poly.len().saturating_sub(1) {
            f.tri(poly[0], poly[i], poly[i + 1], color);
        }
    }

    fn handle(&self, f: &mut Frame, p: Vec2, label: &str, color: Color) {
        if !in_bounds(p, self.min, self.max) {
            return;
        }
        let (sx, sy) = self.pt(p);
        f.circle(sx, sy, 9.5, color);
        f.circle(sx, sy, 4.5, BG);
        let (rx, ry, rw, rh) = self.rect;
        if sx + 14.0 < rx + rw - 36.0 && sy - 10.0 > ry + 6.0 && sy + 10.0 < ry + rh - 6.0 {
            f.text(sx + 13.0, sy - 9.0, 2.2, label, color);
        }
    }
}

fn in_bounds(p: Vec2, min: Vec2, max: Vec2) -> bool {
    p.x >= min.x && p.x <= max.x && p.y >= min.y && p.y <= max.y
}

fn hit_rect(mx: f32, my: f32, r: (f32, f32, f32, f32)) -> bool {
    mx >= r.0 && mx <= r.0 + r.2 && my >= r.1 && my <= r.1 + r.3
}

fn ui_button(f: &mut Frame, r: (f32, f32, f32, f32), label: &str, active: bool) -> bool {
    let (mx, my) = f.mouse();
    let hover = hit_rect(mx, my, r);
    let fill = if active {
        ACCENT
    } else if hover {
        CARD_HI
    } else {
        CARD
    };
    f.rect(r.0, r.1, r.2, r.3, fill);
    f.frame_rect(r.0, r.1, r.2, r.3, 1.5, if active { ACCENT } else { EDGE });
    f.text_center_in(
        r.0 + r.2 * 0.5,
        r.1 + (r.3 - 7.0 * 2.2) * 0.5,
        r.2 - 12.0,
        2.2,
        label,
        if active { BG } else { INK },
    );
    hover && f.input.mouse_pressed()
}

/// Handle keyboard shortcuts and direct numeric typing into a focused entry.
fn handle_keyboard(f: &Frame, state: &mut State) {
    if state.editing.is_some() {
        for ch in f.input.text().chars() {
            if (ch.is_ascii_digit() || ch == '-' || ch == '.') && state.edit_buf.len() < 7 {
                state.edit_buf.push(ch);
            }
        }
        if f.input.key_pressed(key::BACKSPACE) {
            state.edit_buf.pop();
        }
        if f.input.key_pressed(key::ENTER) || f.input.key_pressed(key::TAB) {
            state.commit_edit();
        }
        return;
    }

    if f.input.key_pressed(key::SPACE) {
        if state.playing {
            state.playing = false;
        } else {
            if state.t >= 0.99 {
                state.t = 0.0;
            }
            state.playing = true;
        }
    }
    if f.input.key_pressed(key::C) {
        state.set_rotation_dir(!state.clockwise);
    }
    if f.input.key_pressed(key::R) {
        state.target = Mat2::IDENTITY;
        state.t = 1.0;
        state.playing = false;
        state.vec_v = Vec2::new(1.5, 1.0);
        state.sync_preset_tag();
    }
    let step = i32::from(f.input.key_pressed(key::DOWN)) - i32::from(f.input.key_pressed(key::UP));
    if step != 0 {
        let next = (state.preset as i32 + step).rem_euclid(PRESETS.len() as i32) as usize;
        state.pick_preset(next);
    }
}

/// Draw the left control panel (dropdown, matrix `a11..a22`, morph bar, readout).
fn draw_controls(f: &mut Frame, state: &mut State, panel: (f32, f32, f32, f32)) {
    let (px, py, pw, ph) = panel;
    f.rect(px, py, pw, ph, PANEL);
    f.frame_rect(px, py, pw, ph, 2.0, EDGE);

    let x = px + 22.0;
    let w = pw - 44.0;
    let (mx, my) = f.mouse();

    // 1. TRANSFORMATION dropdown trigger.
    f.text(x, py + 20.0, 2.1, "TRANSFORMATION", DIM);
    let trig = (x, py + 48.0, w, 54.0);
    let trig_hover = hit_rect(mx, my, trig);
    f.rect(
        trig.0,
        trig.1,
        trig.2,
        trig.3,
        if trig_hover || state.menu_open {
            CARD_HI
        } else {
            CARD
        },
    );
    f.frame_rect(
        trig.0,
        trig.1,
        trig.2,
        trig.3,
        2.0,
        if state.menu_open { ACCENT } else { EDGE },
    );
    f.text(
        trig.0 + 18.0,
        trig.1 + 17.0,
        2.5,
        state.preset_label(),
        Color::WHITE,
    );
    let chevron = if state.menu_open { "^" } else { "V" };
    f.text(trig.0 + trig.2 - 34.0, trig.1 + 17.0, 2.5, chevron, ACCENT);

    let mut click_consumed = false;
    if trig_hover && f.input.mouse_pressed() {
        state.commit_edit();
        state.menu_open = !state.menu_open;
        click_consumed = true;
    }

    // When the dropdown menu is open, render the 7-item menu cleanly in the
    // middle zone (avoiding two-pass text bleed from covered controls).
    if state.menu_open {
        let item_h = 52.0;
        let menu_r = (
            x,
            trig.1 + trig.3 + 6.0,
            w,
            item_h * PRESETS.len() as f32 + 12.0,
        );
        f.rect(menu_r.0, menu_r.1, menu_r.2, menu_r.3, CARD);
        f.frame_rect(menu_r.0, menu_r.1, menu_r.2, menu_r.3, 2.0, ACCENT);
        for (i, preset) in PRESETS.iter().enumerate() {
            let row = (
                menu_r.0 + 6.0,
                menu_r.1 + 6.0 + i as f32 * item_h,
                menu_r.2 - 12.0,
                item_h - 4.0,
            );
            let hover = hit_rect(mx, my, row);
            let selected = i == state.preset;
            if selected {
                f.rect(row.0, row.1, row.2, row.3, ACCENT);
            } else if hover {
                f.rect(row.0, row.1, row.2, row.3, CARD_HI);
            }
            let text_col = if selected { BG } else { INK };
            f.text(row.0 + 16.0, row.1 + 14.0, 2.4, preset.name, text_col);
            if let Some(m) = preset.matrix {
                let m = if i == ROTATION_PRESET && state.clockwise {
                    Mat2::rotation_cw(FRAC_PI_4)
                } else {
                    m
                };
                let tag = format!("[{:.1},{:.1}; {:.1},{:.1}]", m.a11, m.a12, m.a21, m.a22);
                let tw = f.text_width(1.7, &tag);
                f.text(
                    row.0 + row.2 - tw - 14.0,
                    row.1 + 17.0,
                    1.7,
                    &tag,
                    if selected { BG } else { DIM },
                );
            }
            if hover && f.input.mouse_pressed() && !click_consumed {
                state.pick_preset(i);
                click_consumed = true;
            }
        }
        if f.input.mouse_pressed() && !click_consumed && !hit_rect(mx, my, menu_r) {
            state.menu_open = false;
        }
    } else {
        draw_matrix_editor(f, state, x, py + 116.0, w);
    }

    // 3. Morph T slider + action buttons (always visible below y = 760).
    let morph_y = py + 654.0;
    f.text(
        x,
        morph_y,
        2.0,
        "MORPH T (0 = IDENTITY -> 1 = MATRIX A)",
        DIM,
    );
    let track = (x, morph_y + 34.0, w - 102.0, 8.0);
    f.rect(track.0, track.1, track.2, track.3, CARD_HI);
    f.rect(track.0, track.1, track.2 * state.t, track.3, ACCENT);
    let knob_x = track.0 + state.t * track.2;
    let knob_y = track.1 + track.3 * 0.5;
    f.circle(
        knob_x,
        knob_y,
        11.0,
        if state.drag == Drag::Morph {
            Color::WHITE
        } else {
            ACCENT
        },
    );
    f.text(
        track.0 + track.2 + 18.0,
        morph_y + 28.0,
        2.4,
        &format!("{:.2}", state.t),
        INK,
    );
    let hit_morph = (track.0 - 14.0, track.1 - 18.0, track.2 + 28.0, 44.0);
    if !state.menu_open && f.input.mouse_pressed() && hit_rect(mx, my, hit_morph) {
        state.commit_edit();
        state.drag = Drag::Morph;
        state.playing = false;
    }
    if state.drag == Drag::Morph {
        if f.input.mouse_down() {
            state.t = ((mx - track.0) / track.2).clamp(0.0, 1.0);
        } else {
            state.drag = Drag::None;
        }
    }

    let btn_y = morph_y + 68.0;
    let gap = 12.0;
    let bw = (w - 2.0 * gap) / 3.0;
    let play_label = if state.playing { "PAUSE" } else { "ANIMATE" };
    if ui_button(f, (x, btn_y, bw, 46.0), play_label, state.playing) && !state.menu_open {
        state.commit_edit();
        if state.playing {
            state.playing = false;
        } else {
            if state.t >= 0.99 {
                state.t = 0.0;
            }
            state.playing = true;
        }
    }
    if ui_button(f, (x + bw + gap, btn_y, bw, 46.0), "IDENTITY", false) && !state.menu_open {
        state.commit_edit();
        state.target = Mat2::IDENTITY;
        state.t = 1.0;
        state.playing = false;
        state.sync_preset_tag();
    }
    let v_label = if state.show_v {
        "VEC V: ON"
    } else {
        "VEC V: OFF"
    };
    if ui_button(
        f,
        (x + 2.0 * (bw + gap), btn_y, bw, 46.0),
        v_label,
        state.show_v,
    ) && !state.menu_open
    {
        state.show_v = !state.show_v;
    }

    // 4. Live mathematical properties readout card.
    draw_readout(f, state, (x, btn_y + 66.0, w, py + ph - (btn_y + 84.0)));
}

/// Draw the 2x2 bracketed matrix card and the 4 dedicated sliders/steppers for
/// `a11`, `a12`, `a21`, and `a22`.
fn draw_matrix_editor(f: &mut Frame, state: &mut State, x: f32, y: f32, w: f32) {
    let (mx, my) = f.mouse();
    f.text(x, y, 1.85, state.preset_note(), DIM);

    // Visual 2x2 bracketed matrix display with clickable direct-edit cells.
    let box_y = y + 32.0;
    let box_h = 114.0;
    f.rect(x, box_y, w, box_h, CARD);
    f.frame_rect(x, box_y, w, box_h, 1.5, EDGE);

    f.text(x + 18.0, box_y + 46.0, 2.7, "A =", Color::WHITE);

    // Draw crisp square brackets `[  ]` around the 2x2 entries.
    let bx0 = x + 106.0;
    let bx1 = x + w - 28.0;
    let by0 = box_y + 12.0;
    let by1 = box_y + box_h - 12.0;
    f.rect(bx0, by0, 4.0, by1 - by0, INK);
    f.rect(bx0, by0, 16.0, 4.0, INK);
    f.rect(bx0, by1 - 4.0, 16.0, 4.0, INK);
    f.rect(bx1 - 4.0, by0, 4.0, by1 - by0, INK);
    f.rect(bx1 - 16.0, by0, 16.0, 4.0, INK);
    f.rect(bx1 - 16.0, by1 - 4.0, 16.0, 4.0, INK);

    let cell_w = (bx1 - bx0 - 52.0) * 0.5;
    let cell_h = 40.0;
    let labels = ["A11", "A12", "A21", "A22"];
    let colors = [I_COLOR, J_COLOR, I_COLOR, J_COLOR];

    for idx in 0..4 {
        let col = idx % 2;
        let row = idx / 2;
        let cx = bx0 + 20.0 + col as f32 * (cell_w + 12.0);
        let cy = by0 + 4.0 + row as f32 * (cell_h + 6.0);
        let cell = (cx, cy, cell_w, cell_h);
        let active = state.editing == Some(idx);
        let hover = hit_rect(mx, my, cell);
        f.rect(
            cell.0,
            cell.1,
            cell.2,
            cell.3,
            if active || hover { CARD_HI } else { PANEL },
        );
        f.frame_rect(
            cell.0,
            cell.1,
            cell.2,
            cell.3,
            1.5,
            if active { ACCENT } else { EDGE },
        );
        f.text(cell.0 + 10.0, cell.1 + 13.0, 1.9, labels[idx], colors[idx]);
        let val_str = if active {
            format!("{}_", state.edit_buf)
        } else {
            format!("{:+.2}", state.target.get(idx))
        };
        let vw = f.text_width(2.3, &val_str);
        f.text(
            cell.0 + cell.2 - vw - 12.0,
            cell.1 + 11.0,
            2.3,
            &val_str,
            Color::WHITE,
        );
        if hover && f.input.mouse_pressed() {
            state.begin_edit(idx);
        }
    }

    // Four dedicated entry rows: A11, A12, A21, A22 sliders + '-' / '+' steppers.
    let rows_y = box_y + box_h + 24.0;
    let row_step = 76.0;
    for (idx, &col_color) in colors.iter().enumerate() {
        let ry = rows_y + idx as f32 * row_step;
        let val = state.target.get(idx);

        // Header label + column role hint.
        let role = match idx {
            0 => "A11  (I-HAT X)",
            1 => "A12  (J-HAT X)",
            2 => "A21  (I-HAT Y)",
            _ => "A22  (J-HAT Y)",
        };
        f.text(x, ry, 1.9, role, col_color);
        let val_text = format!("{val:+.2}");
        let vw = f.text_width(2.2, &val_text);
        f.text(x + w - vw, ry - 2.0, 2.2, &val_text, Color::WHITE);

        let ctrl_y = ry + 24.0;
        let minus_r = (x, ctrl_y, 44.0, 36.0);
        let plus_r = (x + w - 44.0, ctrl_y, 44.0, 36.0);
        if ui_button(f, minus_r, "-", false) {
            state.commit_edit();
            let next = ((val * 10.0).round() - 1.0) / 10.0;
            state.target.set(idx, next.clamp(ENTRY_MIN, ENTRY_MAX));
            state.t = 1.0;
            state.playing = false;
            state.sync_preset_tag();
        }
        if ui_button(f, plus_r, "+", false) {
            state.commit_edit();
            let next = ((val * 10.0).round() + 1.0) / 10.0;
            state.target.set(idx, next.clamp(ENTRY_MIN, ENTRY_MAX));
            state.t = 1.0;
            state.playing = false;
            state.sync_preset_tag();
        }

        // Slider track between '-' and '+'.
        let tx = x + 58.0;
        let tw = w - 116.0;
        let ty = ctrl_y + 15.0;
        f.rect(tx, ty, tw, 6.0, CARD_HI);

        // Subtle zero tick mark in the middle.
        let zero_x = tx + tw * (-ENTRY_MIN / (ENTRY_MAX - ENTRY_MIN));
        f.rect(zero_x - 1.0, ty - 6.0, 2.0, 18.0, EDGE);

        let frac = ((val - ENTRY_MIN) / (ENTRY_MAX - ENTRY_MIN)).clamp(0.0, 1.0);
        let fill_x = zero_x.min(tx + frac * tw);
        let fill_w = (tx + frac * tw - zero_x).abs();
        f.rect(fill_x, ty, fill_w, 6.0, col_color);

        let dragging = state.drag == Drag::Entry(idx);
        f.circle(
            tx + frac * tw,
            ty + 3.0,
            10.5,
            if dragging { Color::WHITE } else { col_color },
        );

        let hit_track = (tx - 10.0, ctrl_y - 4.0, tw + 20.0, 44.0);
        if f.input.mouse_pressed() && hit_rect(mx, my, hit_track) {
            state.commit_edit();
            state.drag = Drag::Entry(idx);
        }
        if dragging {
            if f.input.mouse_down() {
                let f_val = ((mx - tx) / tw).clamp(0.0, 1.0);
                let raw = ENTRY_MIN + f_val * (ENTRY_MAX - ENTRY_MIN);
                // Soft snap to 0.05 increments for crisp entries.
                let snapped = (raw * 20.0).round() / 20.0;
                state.target.set(idx, snapped.clamp(ENTRY_MIN, ENTRY_MAX));
                state.t = 1.0;
                state.playing = false;
                state.sync_preset_tag();
            } else {
                state.drag = Drag::None;
            }
        }
    }
}

/// Draw the determinant, trace, basis vectors, and transformed vector `A*v`.
fn draw_readout(f: &mut Frame, state: &State, r: (f32, f32, f32, f32)) {
    f.rect(r.0, r.1, r.2, r.3, CARD);
    f.frame_rect(r.0, r.1, r.2, r.3, 1.5, EDGE);

    let cur = state.current();
    let det = cur.determinant();
    let trace = cur.trace();
    let i_hat = cur.i_hat();
    let j_hat = cur.j_hat();
    let av = cur.transform(state.vec_v);

    let (status, badge_col) = if det.abs() < 1e-3 {
        ("SINGULAR: SPACE COLLAPSES", Color::ORANGE)
    } else if det > 0.0 {
        ("ORIENTATION PRESERVED", J_COLOR)
    } else {
        ("ORIENTATION FLIPPED (MIRROR)", I_COLOR)
    };

    let x = r.0 + 18.0;
    let mut y = r.1 + 18.0;
    f.text(
        x,
        y,
        2.3,
        &format!("DET(A) = {det:+.2}     TRACE = {trace:+.2}"),
        Color::WHITE,
    );
    y += 30.0;
    f.text(x, y, 2.0, status, badge_col);
    y += 34.0;
    f.text(
        x,
        y,
        2.1,
        &format!("I-HAT = ({:+.2}, {:+.2})", i_hat.x, i_hat.y),
        I_COLOR,
    );
    y += 28.0;
    f.text(
        x,
        y,
        2.1,
        &format!("J-HAT = ({:+.2}, {:+.2})", j_hat.x, j_hat.y),
        J_COLOR,
    );
    y += 30.0;
    if state.show_v {
        f.text(
            x,
            y,
            2.0,
            &format!(
                "V = ({:+.2},{:+.2}) -> AV = ({:+.2},{:+.2})",
                state.vec_v.x, state.vec_v.y, av.x, av.y
            ),
            V_COLOR,
        );
    } else {
        f.text(x, y, 1.9, "CLICK ANY A11..A22 CELL TO TYPE A NUMBER.", DIM);
    }
    f.text(
        x,
        r.1 + r.3 - 26.0,
        1.8,
        "DRAG I, J OR V HANDLES ON THE GRID DIRECTLY.",
        DIM,
    );
}

/// Draw the right-hand coordinate grid, warped grid, unit square, basis vectors,
/// and draggable handles.
fn draw_canvas(f: &mut Frame, state: &mut State, rect: (f32, f32, f32, f32)) {
    let canvas = Canvas::fit(rect, WORLD_HALF);
    let cur = state.current();

    f.rect(rect.0, rect.1, rect.2, rect.3, Color::rgb(0.04, 0.05, 0.08));

    // Reserve upper-left formula card hit area so clicking CCW/CW doesn't drag grid handles.
    let formula_card = (rect.0 + 16.0, rect.1 + 16.0, 560.0, 212.0);

    // Handle direct dragging of I-hat, J-hat, and V on the canvas.
    let (mx, my) = f.mouse();
    if !state.menu_open
        && f.input.mouse_pressed()
        && hit_rect(mx, my, rect)
        && !hit_rect(mx, my, formula_card)
    {
        state.commit_edit();
        let mut best_d = 30.0f32;
        let mut pick = Drag::None;
        let candidates = [
            (Drag::IHat, cur.i_hat(), true),
            (Drag::JHat, cur.j_hat(), true),
            (Drag::VecV, state.vec_v, state.show_v),
        ];
        for (kind, pos, enabled) in candidates {
            if !enabled {
                continue;
            }
            let (sx, sy) = canvas.pt(pos);
            let d = ((sx - mx) * (sx - mx) + (sy - my) * (sy - my)).sqrt();
            if d < best_d {
                best_d = d;
                pick = kind;
            }
        }
        if pick != Drag::None {
            state.drag = pick;
        }
    }
    match state.drag {
        Drag::IHat | Drag::JHat | Drag::VecV => {
            if f.input.mouse_down() {
                let w = canvas.world(mx, my);
                let snapped = Vec2::new(
                    ((w.x * 20.0).round() / 20.0).clamp(ENTRY_MIN, ENTRY_MAX),
                    ((w.y * 20.0).round() / 20.0).clamp(ENTRY_MIN, ENTRY_MAX),
                );
                match state.drag {
                    Drag::IHat => {
                        state.target.a11 = snapped.x;
                        state.target.a21 = snapped.y;
                        state.t = 1.0;
                        state.playing = false;
                        state.sync_preset_tag();
                    }
                    Drag::JHat => {
                        state.target.a12 = snapped.x;
                        state.target.a22 = snapped.y;
                        state.t = 1.0;
                        state.playing = false;
                        state.sync_preset_tag();
                    }
                    Drag::VecV => {
                        state.vec_v = Vec2::new(
                            ((w.x * 10.0).round() / 10.0).clamp(-3.5, 3.5),
                            ((w.y * 10.0).round() / 10.0).clamp(-3.5, 3.5),
                        );
                    }
                    _ => {}
                }
            } else {
                state.drag = Drag::None;
            }
        }
        _ => {}
    }

    let cur = state.current();

    // 1. Original fixed reference grid + numeric tick labels.
    let gx_lo = canvas.min.x.floor() as i32;
    let gx_hi = canvas.max.x.ceil() as i32;
    let gy_lo = canvas.min.y.floor() as i32;
    let gy_hi = canvas.max.y.ceil() as i32;
    for k in gx_lo..=gx_hi {
        let col = if k == 0 { REF_AXIS } else { REF_GRID };
        canvas.seg(
            f,
            Vec2::new(k as f32, canvas.min.y),
            Vec2::new(k as f32, canvas.max.y),
            if k == 0 { 2.0 } else { 1.5 },
            col,
        );
    }
    for k in gy_lo..=gy_hi {
        let col = if k == 0 { REF_AXIS } else { REF_GRID };
        canvas.seg(
            f,
            Vec2::new(canvas.min.x, k as f32),
            Vec2::new(canvas.max.x, k as f32),
            if k == 0 { 2.0 } else { 1.5 },
            col,
        );
    }
    // Axis numbers along x and y.
    for k in -3..=3 {
        if k == 0 {
            continue;
        }
        let (sx, sy) = canvas.pt(Vec2::new(k as f32, 0.0));
        f.text(sx - 8.0, sy + 8.0, 1.7, &format!("{k}"), REF_AXIS);
        let (sx, sy) = canvas.pt(Vec2::new(0.0, k as f32));
        f.text(sx + 8.0, sy - 7.0, 1.7, &format!("{k}"), REF_AXIS);
    }

    // 2. Warped coordinate grid under `cur`.
    let extent = 10;
    for k in -extent..=extent {
        let kf = k as f32;
        let is_axis = k == 0;
        let col = if is_axis { WARP_AXIS } else { WARP_GRID };
        let width = if is_axis { 2.5 } else { 1.5 };
        let a = cur.transform(Vec2::new(kf, -extent as f32));
        let b = cur.transform(Vec2::new(kf, extent as f32));
        canvas.seg(f, a, b, width, col);
        let c = cur.transform(Vec2::new(-extent as f32, kf));
        let d = cur.transform(Vec2::new(extent as f32, kf));
        canvas.seg(f, c, d, width, col);
    }

    // 3. Ghost original unit square & F-glyph.
    let unit = [
        Vec2::ZERO,
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(0.0, 1.0),
    ];
    for i in 0..4 {
        canvas.seg(f, unit[i], unit[(i + 1) % 4], 1.5, REF_AXIS);
    }
    for i in 0..GLYPH_F.len() {
        canvas.seg(
            f,
            GLYPH_F[i],
            GLYPH_F[(i + 1) % GLYPH_F.len()],
            1.5,
            REF_AXIS,
        );
    }

    // 4. Shaded transformed unit square (clipped to viewport).
    let det = cur.determinant();
    let p00 = Vec2::ZERO;
    let p10 = cur.i_hat();
    let p11 = cur.i_hat() + cur.j_hat();
    let p01 = cur.j_hat();
    let quad_screen = [
        canvas.pt(p00),
        canvas.pt(p10),
        canvas.pt(p11),
        canvas.pt(p01),
    ];
    let clipped = clip_poly_rect(&quad_screen, rect);
    let fill = if det >= 0.0 { POS_FILL } else { NEG_FILL };
    for i in 1..clipped.len().saturating_sub(1) {
        f.tri(clipped[0], clipped[i], clipped[i + 1], fill);
    }
    for (u, v) in [(p00, p10), (p10, p11), (p11, p01), (p01, p00)] {
        canvas.seg(f, u, v, 2.5, INK);
    }

    // Transformed asymmetric F-glyph.
    let glyph_col = if det.abs() < 1e-3 {
        Color::ORANGE
    } else if det > 0.0 {
        Color::CYAN
    } else {
        I_COLOR
    };
    for i in 0..GLYPH_F.len() {
        let a = cur.transform(GLYPH_F[i]);
        let b = cur.transform(GLYPH_F[(i + 1) % GLYPH_F.len()]);
        canvas.seg(f, a, b, 3.0, glyph_col);
    }

    // 5. Optional sample vector v and its image A*v with linear-combination guides.
    if state.show_v {
        let v = state.vec_v;
        let av = cur.transform(v);
        let x_part = cur.i_hat() * v.x;
        // Guide lines: 0 -> vx*i' -> vx*i' + vy*j' = A*v.
        canvas.seg(f, Vec2::ZERO, x_part, 2.0, Color::rgb(0.45, 0.25, 0.26));
        canvas.seg(f, x_part, av, 2.0, Color::rgb(0.18, 0.42, 0.28));
        // Original ghost vector v and transformed vector A*v.
        canvas.seg(f, Vec2::ZERO, v, 2.0, DIM);
        canvas.arrow(f, Vec2::ZERO, av, 4.5, V_COLOR);
        if in_bounds(av, canvas.min, canvas.max) {
            let (sx, sy) = canvas.pt(av);
            f.text(sx + 12.0, sy - 10.0, 2.2, "AV", V_COLOR);
        }
        canvas.handle(f, v, "V", V_COLOR);
    }

    // 6. Basis vectors i-hat (coral-red) and j-hat (emerald-green) + handles.
    if state.preset == ROTATION_PRESET {
        // Draw a directional sweep arc from +X to i-hat showing CCW vs CW turn.
        let sweep_angle = if state.clockwise {
            -FRAC_PI_4 * state.t
        } else {
            FRAC_PI_4 * state.t
        };
        let steps = 24;
        let arc_r = 0.62;
        for k in 0..steps {
            let a0 = sweep_angle * (k as f32 / steps as f32);
            let a1 = sweep_angle * ((k + 1) as f32 / steps as f32);
            canvas.seg(
                f,
                Vec2::new(arc_r * a0.cos(), arc_r * a0.sin()),
                Vec2::new(arc_r * a1.cos(), arc_r * a1.sin()),
                3.0,
                ACCENT,
            );
        }
    }
    canvas.arrow(f, Vec2::ZERO, p10, 5.5, I_COLOR);
    canvas.arrow(f, Vec2::ZERO, p01, 5.5, J_COLOR);
    canvas.handle(f, p10, "I", I_COLOR);
    canvas.handle(f, p01, "J", J_COLOR);

    // Canvas border, upper-left rotation matrix formula card, and top-right legend pill.
    f.frame_rect(rect.0, rect.1, rect.2, rect.3, 2.0, EDGE);
    draw_rotation_formula_card(f, state, formula_card);
    let leg = (rect.0 + rect.2 - 266.0, rect.1 + 16.0, 250.0, 102.0);
    f.rect(leg.0, leg.1, leg.2, leg.3, PANEL);
    f.frame_rect(leg.0, leg.1, leg.2, leg.3, 1.5, EDGE);
    f.rect(leg.0 + 14.0, leg.1 + 18.0, 18.0, 6.0, I_COLOR);
    f.text(leg.0 + 42.0, leg.1 + 13.0, 1.9, "I-HAT (A11, A21)", I_COLOR);
    f.rect(leg.0 + 14.0, leg.1 + 48.0, 18.0, 6.0, J_COLOR);
    f.text(leg.0 + 42.0, leg.1 + 43.0, 1.9, "J-HAT (A12, A22)", J_COLOR);
    f.rect(leg.0 + 14.0, leg.1 + 78.0, 18.0, 6.0, V_COLOR);
    f.text(leg.0 + 42.0, leg.1 + 73.0, 1.9, "V -> A * V", V_COLOR);
}

/// Draw the upper-left Rotation Matrix Formula card showing both
/// counter-clockwise `[cos -sin; sin cos]` and clockwise `[cos sin; -sin cos]`
/// formulas with clickable `CCW` / `CW` buttons.
fn draw_rotation_formula_card(f: &mut Frame, state: &mut State, card: (f32, f32, f32, f32)) {
    let (cx, cy, cw, ch) = card;
    let is_rot = state.preset == ROTATION_PRESET;
    f.rect(cx, cy, cw, ch, PANEL);
    f.frame_rect(cx, cy, cw, ch, 2.0, if is_rot { ACCENT } else { EDGE });

    // Card header + CCW / CW direction buttons.
    f.text(cx + 16.0, cy + 16.0, 2.0, "ROTATION MATRIX", Color::WHITE);
    let ccw_btn = (cx + cw - 236.0, cy + 10.0, 110.0, 32.0);
    let cw_btn = (cx + cw - 120.0, cy + 10.0, 106.0, 32.0);
    let ccw_on = is_rot && !state.clockwise;
    let cw_on = is_rot && state.clockwise;
    if ui_button(f, ccw_btn, "CCW (+)", ccw_on) && !state.menu_open {
        state.set_rotation_dir(false);
    }
    if ui_button(f, cw_btn, "CW (-)", cw_on) && !state.menu_open {
        state.set_rotation_dir(true);
    }

    let (mx, my) = f.mouse();
    let row_w = cw - 28.0;
    let row_h = 68.0;

    // Row 1: Counter-Clockwise formula [ cos  -sin ; sin  cos ]
    let r_ccw = (cx + 14.0, cy + 52.0, row_w, row_h);
    let hover_ccw = hit_rect(mx, my, r_ccw);
    draw_rot_formula_row(
        f,
        r_ccw,
        "CCW (+TH)",
        "COS(TH)",
        "-SIN(TH)",
        "SIN(TH)",
        "COS(TH)",
        ccw_on,
        hover_ccw,
    );
    if hover_ccw && f.input.mouse_pressed() && !state.menu_open {
        state.set_rotation_dir(false);
    }

    // Row 2: Clockwise formula [ cos  sin ; -sin  cos ]
    let r_cw = (cx + 14.0, cy + 128.0, row_w, row_h);
    let hover_cw = hit_rect(mx, my, r_cw);
    draw_rot_formula_row(
        f,
        r_cw,
        "CW  (-TH)",
        "COS(TH)",
        " SIN(TH)",
        "-SIN(TH)",
        "COS(TH)",
        cw_on,
        hover_cw,
    );
    if hover_cw && f.input.mouse_pressed() && !state.menu_open {
        state.set_rotation_dir(true);
    }
}

/// Draw one bracketed 2x2 symbolic rotation matrix row inside the formula card.
#[allow(clippy::too_many_arguments)]
fn draw_rot_formula_row(
    f: &mut Frame,
    r: (f32, f32, f32, f32),
    tag: &str,
    a11: &str,
    a12: &str,
    a21: &str,
    a22: &str,
    active: bool,
    hover: bool,
) {
    let bg = if active {
        Color::rgb(0.14, 0.21, 0.32)
    } else if hover {
        CARD_HI
    } else {
        CARD
    };
    f.rect(r.0, r.1, r.2, r.3, bg);
    f.frame_rect(r.0, r.1, r.2, r.3, 1.5, if active { ACCENT } else { EDGE });

    let tag_col = if active { ACCENT } else { DIM };
    f.text(r.0 + 12.0, r.1 + 25.0, 2.0, tag, tag_col);

    // Bracketed 2x2 matrix `[ a11  a12 ; a21  a22 ]`
    let bx0 = r.0 + 150.0;
    let bx1 = r.0 + r.2 - 14.0;
    let by0 = r.1 + 8.0;
    let by1 = r.1 + r.3 - 8.0;
    let br_col = if active { Color::WHITE } else { DIM };
    f.rect(bx0, by0, 3.0, by1 - by0, br_col);
    f.rect(bx0, by0, 12.0, 3.0, br_col);
    f.rect(bx0, by1 - 3.0, 12.0, 3.0, br_col);
    f.rect(bx1 - 3.0, by0, 3.0, by1 - by0, br_col);
    f.rect(bx1 - 12.0, by0, 12.0, 3.0, br_col);
    f.rect(bx1 - 12.0, by1 - 3.0, 12.0, 3.0, br_col);

    let c1_col = if active { I_COLOR } else { INK };
    let c2_col = if active { J_COLOR } else { INK };
    let col1_x = bx0 + 24.0;
    let col2_x = bx0 + 196.0;
    f.text(col1_x, r.1 + 14.0, 2.1, a11, c1_col);
    f.text(col2_x, r.1 + 14.0, 2.1, a12, c2_col);
    f.text(col1_x, r.1 + 40.0, 2.1, a21, c1_col);
    f.text(col2_x, r.1 + 40.0, 2.1, a22, c2_col);
}

fn main() {
    let app = gui::App::new("Linear Transformation Explorer", W, H);
    let mut state = State::new();
    app.run(move |f| {
        f.set_clear(BG);

        handle_keyboard(f, &mut state);

        if state.playing {
            state.t += 0.85 * f.dt;
            if state.t >= 1.0 {
                state.t = 1.0;
                state.playing = false;
            }
        }

        // Top header.
        f.text(24.0, 18.0, 4.4, "LINEAR TRANSFORMATION EXPLORER", Color::WHITE);
        f.text(
            24.0,
            66.0,
            2.0,
            "EXPLORE HOW DIFFERENT MATRIX ENTRIES WARP THE GRID AND BASIS VECTORS IN REAL TIME",
            DIM,
        );

        let top = 104.0;
        let body_h = f.height - top - 56.0;
        let panel = (24.0, top, 696.0, body_h);
        let canvas = (744.0, top, f.width - 768.0, body_h);

        draw_canvas(f, &mut state, canvas);
        draw_controls(f, &mut state, panel);

        // Footer key hints.
        f.text(
            24.0,
            f.height - 34.0,
            1.9,
            "CLICK TRANSFORMATION OR A11..A22 - C TOGGLE CW/CCW - DRAG I/J/V - SPACE ANIMATE - UP/DOWN PRESET - R IDENTITY - ESC QUIT",
            DIM,
        );
    });
}
