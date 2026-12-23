//! `math_formula` — a visual formula sheet for the math behind smooth curves.
//!
//! Every other file in this directory is one family of formulas: its `//!`
//! header states them, its functions implement them, its `page` draws them
//! and its tests pin them down. This file is the shell that tabs between the
//! pages and owns what they share — the world-to-screen `Plot`, the
//! draggable handles, the mode / option keys and the formula panel.
//!
//! ```text
//! cargo run --example math_formula
//! ```
//!
//! LEFT / RIGHT or a click on the tab row turns the page, `1`-`4` pick the
//! page's mode, UP / DOWN change its option, the round handles and the
//! slider drag, `R` puts the handles back and ESC quits.

#![allow(dead_code)]

#[path = "../gui/mod.rs"]
mod gui;

mod bezier_curve;
mod circle_ellipse;
mod easing;
mod geometry;
mod matrix2d;
mod matrix3d;
mod spline_curve;
mod trigonometry;
mod vector2;
mod wave;

use gui::{Color, Frame};
use vector2::Vec2;

const ACCENT: Color = Color::rgb(0.30, 0.62, 1.0);
const AXIS: Color = Color::rgb(0.36, 0.38, 0.48);
const BG: Color = Color::rgb(0.05, 0.05, 0.08);
const DIM: Color = Color::rgb(0.45, 0.47, 0.57);
const DIGITS: [u16; 4] = [
    gui::key::NUM_1,
    gui::key::NUM_2,
    gui::key::NUM_3,
    gui::key::NUM_4,
];
const GRAB: f32 = 26.0;
const GRID: Color = Color::rgb(0.12, 0.13, 0.19);
const H: f64 = 680.0;
const INK: Color = Color::rgb(0.88, 0.90, 0.96);
const MARGIN: f32 = 24.0;
const PANEL: Color = Color::rgb(0.10, 0.11, 0.16);
const PANEL_EDGE: Color = Color::rgb(0.23, 0.25, 0.34);
const PLOT_X: f32 = 880.0;
const ROW_Y: f32 = 168.0;
const TEXT: f32 = 2.5;
const W: f64 = 1000.0;

/// The folder, in tab order.
const PAGES: [Page; 10] = [
    Page {
        tab: "BEZIER",
        title: "BEZIER CURVES",
        modes: ["QUADRATIC", "CUBIC", "DE CASTELJAU", "SPLIT + LENGTH"],
        option: bezier_curve::option,
        slider: bezier_curve::slider,
        points: bezier_curve::points,
        used: bezier_curve::used,
        world: bezier_curve::world,
        page: bezier_curve::page,
    },
    Page {
        tab: "SPLINE",
        title: "SPLINE CURVES",
        modes: ["CATMULL-ROM", "NATURAL CUBIC", "B-SPLINE", "CHAIKIN"],
        option: spline_curve::option,
        slider: spline_curve::slider,
        points: spline_curve::points,
        used: spline_curve::used,
        world: spline_curve::world,
        page: spline_curve::page,
    },
    Page {
        tab: "CIRCLE",
        title: "CIRCLES, ELLIPSES AND ARCS",
        modes: ["CIRCLE + ELLIPSE", "ARC", "BEZIER ARC", "3-POINT CIRCLE"],
        option: circle_ellipse::option,
        slider: circle_ellipse::slider,
        points: circle_ellipse::points,
        used: circle_ellipse::used,
        world: circle_ellipse::world,
        page: circle_ellipse::page,
    },
    Page {
        tab: "WAVE",
        title: "WAVES",
        modes: ["TRAVELING", "STANDING", "DAMPED", "FOURIER SERIES"],
        option: wave::option,
        slider: wave::slider,
        points: wave::points,
        used: wave::used,
        world: wave::world,
        page: wave::page,
    },
    Page {
        tab: "EASING",
        title: "EASING",
        modes: ["ALL", "EASE IN", "EASE OUT", "EASE IN-OUT"],
        option: easing::option,
        slider: easing::slider,
        points: easing::points,
        used: easing::used,
        world: easing::world,
        page: easing::page,
    },
    Page {
        tab: "TRIG",
        title: "TRIGONOMETRY",
        modes: ["UNIT CIRCLE", "TANGENT", "TRIANGLE", "CIRCLE TO WAVE"],
        option: trigonometry::option,
        slider: trigonometry::slider,
        points: trigonometry::points,
        used: trigonometry::used,
        world: trigonometry::world,
        page: trigonometry::page,
    },
    Page {
        tab: "VECTOR",
        title: "2-D VECTORS",
        modes: ["ADD + SUB", "DOT", "CROSS", "REFLECT + ROTATE"],
        option: vector2::option,
        slider: vector2::slider,
        points: vector2::points,
        used: vector2::used,
        world: vector2::world,
        page: vector2::page,
    },
    Page {
        tab: "GEOMETRY",
        title: "GEOMETRY",
        modes: ["DISTANCE", "INTERSECTION", "CIRCLES", "TRIANGLE"],
        option: geometry::option,
        slider: geometry::slider,
        points: geometry::points,
        used: geometry::used,
        world: geometry::world,
        page: geometry::page,
    },
    Page {
        tab: "2D MAT",
        title: "2-D MATRICES",
        modes: ["T * R * S", "ROTATION", "SCALE", "BASIS / SHEAR"],
        option: matrix2d::option,
        slider: matrix2d::slider,
        points: matrix2d::points,
        used: matrix2d::used,
        world: matrix2d::world,
        page: matrix2d::page,
    },
    Page {
        tab: "3D VIEW",
        title: "3-D MATRICES AND GRAPHICS",
        modes: ["MODEL T*R*S", "ROTATE X/Y/Z", "PROJECTION", "3D SCENE MVP"],
        option: matrix3d::option,
        slider: matrix3d::slider,
        points: matrix3d::points,
        used: matrix3d::used,
        world: matrix3d::world,
        page: matrix3d::page,
    },
];

/// An up/down option label and its list of values.
type OptionChoice = (&'static str, &'static [&'static str]);

/// One sheet of the folder.
struct Page {
    tab: &'static str,
    title: &'static str,
    /// What keys `1`-`4` pick.
    modes: [&'static str; 4],
    /// What UP / DOWN cycles through (`None` = the mode has no option).
    option: fn(mode: usize) -> Option<OptionChoice>,
    /// Label of the slider under the plot (empty = no slider).
    slider: fn(mode: usize) -> &'static str,
    /// The handles a fresh copy of the page starts with.
    points: fn() -> Vec<Vec2>,
    /// Bit `i` set: handle `i` is shown and can be dragged in that mode.
    used: fn(mode: usize) -> u16,
    /// The world rectangle each mode is drawn into.
    world: fn(mode: usize) -> [Vec2; 2],
    page: fn(&mut Frame, &Plot, &mut [Vec2], &mut Ui),
}

/// The plot area on the right: a world rectangle (y up) fitted into a
/// screen rectangle (y down) with one scale for both axes.
struct Plot {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    /// Screen position of the world origin, and screen units per world unit.
    ox: f32,
    oy: f32,
    scale: f32,
    min: Vec2,
    max: Vec2,
}

/// Per-page state that outlives a frame.
struct Ui {
    mode: usize,
    opt: usize,
    /// Slider position, `0.0..=1.0`; pages that animate advance it.
    value: f32,
    /// Is the mouse holding the slider this frame?
    scrub: bool,
    dragging: Option<usize>,
}

impl Plot {
    /// Fit the world rectangle `min..max` into screen rectangle `rect`:
    /// one scale for both axes, centered.
    fn fit(rect: (f32, f32, f32, f32), min: Vec2, max: Vec2) -> Plot {
        let (x, y, w, h) = rect;
        let size = max - min;
        let scale = (w / size.x).min(h / size.y);
        let ox = x + (w - size.x * scale) * 0.5;
        // Screen y of the *bottom* of the world rectangle.
        let oy = y + (h + size.y * scale) * 0.5;
        Plot {
            x,
            y,
            w,
            h,
            ox,
            oy,
            scale,
            min,
            max,
        }
    }

    /// Screen position of a world point.
    fn pt(&self, p: Vec2) -> (f32, f32) {
        (
            self.ox + (p.x - self.min.x) * self.scale,
            self.oy - (p.y - self.min.y) * self.scale,
        )
    }

    /// World position of a screen point.
    fn world(&self, sx: f32, sy: f32) -> Vec2 {
        Vec2::new(
            self.min.x + (sx - self.ox) / self.scale,
            self.min.y + (self.oy - sy) / self.scale,
        )
    }
}

impl Ui {
    fn fresh() -> Ui {
        Ui {
            mode: 0,
            opt: 0,
            value: 0.0,
            scrub: false,
            dragging: None,
        }
    }
}

/// An arc of a circle: `center`, `radius`, from angle `start` through
/// `sweep` radians (counter-clockwise).
#[allow(clippy::too_many_arguments)]
pub(crate) fn arc(
    f: &mut Frame,
    plot: &Plot,
    center: Vec2,
    radius: f32,
    start: f32,
    sweep: f32,
    width: f32,
    color: Color,
) {
    let segments = (sweep.abs() / 0.08).ceil().max(2.0) as usize;
    polyline(
        f,
        plot,
        &circle_ellipse::arc_points(center, radius, start, sweep, segments),
        width,
        color,
    );
}

/// A line from `from` to `to` with an arrow head at `to`.
pub(crate) fn arrow(f: &mut Frame, plot: &Plot, from: Vec2, to: Vec2, width: f32, color: Color) {
    seg(f, plot, from, to, width, color);
    let dir = to - from;
    if dir.length() < 1e-6 {
        return;
    }
    let dir = dir.normalize();
    // The head is a fixed size on screen whatever the zoom.
    let (head, half) = (18.0 / plot.scale, 7.0 / plot.scale);
    let side = dir.perp() * half;
    let back = to - dir * head;
    f.tri(
        plot.pt(to),
        plot.pt(back + side),
        plot.pt(back - side),
        color,
    );
}

/// A small filled dot at a world point.
pub(crate) fn dot(f: &mut Frame, plot: &Plot, p: Vec2, radius: f32, color: Color) {
    let (x, y) = plot.pt(p);
    f.circle(x, y, radius, color);
}

/// The formula panel on the left, one line under another: `# heading` is
/// white, `> note` gray, anything else is a formula.
pub(crate) fn formula(f: &mut Frame, lines: &[&str]) {
    let x = MARGIN + 14.0;
    let max_w = PLOT_X - 2.0 * MARGIN - 28.0;
    let mut y = ROW_Y + 14.0;
    for &line in lines {
        let (text, size, color) = match line.split_once(' ') {
            Some(("#", rest)) => (rest, 3.2, Color::WHITE),
            Some((">", rest)) => (rest, 2.0, DIM),
            _ => (line, TEXT, INK),
        };
        let w = f.text_width(size, text);
        let fitted = if w > max_w && w > 0.0 {
            (size * max_w / w).max(1.0)
        } else {
            size
        };
        f.text(x, y, fitted, text, color);
        y += 9.0 * fitted + 5.0;
    }
}

/// Sample `g` over `x0..=x1` and draw the graph as a polyline.
#[allow(clippy::too_many_arguments)]
pub(crate) fn graph(
    f: &mut Frame,
    plot: &Plot,
    x0: f32,
    x1: f32,
    samples: usize,
    width: f32,
    color: Color,
    g: impl Fn(f32) -> f32,
) {
    let samples = samples.max(1);
    let pts: Vec<Vec2> = (0..=samples)
        .map(|k| {
            let x = x0 + (x1 - x0) * k as f32 / samples as f32;
            Vec2::new(x, g(x))
        })
        .collect();
    polyline(f, plot, &pts, width, color);
}

/// A unit grid over the plot, with the axes drawn brighter.
pub(crate) fn grid(f: &mut Frame, plot: &Plot, step: f32) {
    let axis = |v: f32| v.abs() < step * 1e-3;
    let mut x = (plot.min.x / step).ceil() * step;
    while x <= plot.max.x {
        let color = if axis(x) { AXIS } else { GRID };
        let (a, b) = (
            plot.pt(Vec2::new(x, plot.min.y)),
            plot.pt(Vec2::new(x, plot.max.y)),
        );
        f.line(a.0, a.1, b.0, b.1, 1.5, color);
        x += step;
    }
    let mut y = (plot.min.y / step).ceil() * step;
    while y <= plot.max.y {
        let color = if axis(y) { AXIS } else { GRID };
        let (a, b) = (
            plot.pt(Vec2::new(plot.min.x, y)),
            plot.pt(Vec2::new(plot.max.x, y)),
        );
        f.line(a.0, a.1, b.0, b.1, 1.5, color);
        y += step;
    }
}

/// A draggable handle: a ring at a world point, named beside it.
pub(crate) fn handle(f: &mut Frame, plot: &Plot, p: Vec2, name: &str, color: Color) {
    let (x, y) = plot.pt(p);
    f.circle(x, y, 8.0, color);
    f.circle(x, y, 4.0, BG);
    f.text(x + 12.0, y - 8.0, 2.0, name, color);
}

/// Connected line segments through world points.
pub(crate) fn polyline(f: &mut Frame, plot: &Plot, pts: &[Vec2], width: f32, color: Color) {
    for pair in pts.windows(2) {
        seg(f, plot, pair[0], pair[1], width, color);
    }
}

/// The line segment between two world points.
pub(crate) fn seg(f: &mut Frame, plot: &Plot, a: Vec2, b: Vec2, width: f32, color: Color) {
    let (p, q) = (plot.pt(a), plot.pt(b));
    f.line(p.0, p.1, q.0, q.1, width, color);
}

/// The infinite line through `origin` along `dir`, clipped to the plot
/// rectangle so it never streaks into the formula panel.
pub(crate) fn through(
    f: &mut Frame,
    plot: &Plot,
    origin: Vec2,
    dir: Vec2,
    width: f32,
    color: Color,
) {
    let mut t_min = f32::NEG_INFINITY;
    let mut t_max = f32::INFINITY;
    for (o, d, lo, hi) in [
        (origin.x, dir.x, plot.min.x, plot.max.x),
        (origin.y, dir.y, plot.min.y, plot.max.y),
    ] {
        if d.abs() < 1e-9 {
            if o < lo || o > hi {
                return;
            }
        } else {
            let mut t0 = (lo - o) / d;
            let mut t1 = (hi - o) / d;
            if t0 > t1 {
                std::mem::swap(&mut t0, &mut t1);
            }
            t_min = t_min.max(t0);
            t_max = t_max.min(t1);
        }
    }
    if t_min <= t_max && t_min.is_finite() && t_max.is_finite() {
        seg(
            f,
            plot,
            origin + dir * t_min,
            origin + dir * t_max,
            width,
            color,
        );
    }
}

/// Advance `ui.value` by `speed` per second, wrapping at 1, unless the
/// slider is being dragged; returns it.
pub(crate) fn sweep(ui: &mut Ui, f: &Frame, speed: f32) -> f32 {
    if !ui.scrub {
        ui.value = (ui.value + speed * f.dt).rem_euclid(1.0);
    }
    ui.value
}

/// A filled button; `true` when the mouse pressed it this frame.
fn button(f: &mut Frame, rect: (f32, f32, f32, f32), label: &str, on: bool) -> bool {
    let (x, y, w, h) = rect;
    let (mx, my) = f.mouse();
    let hover = mx >= x && mx <= x + w && my >= y && my <= y + h;
    let fill = if on {
        ACCENT
    } else if hover {
        PANEL_EDGE
    } else {
        PANEL
    };
    f.rect(x, y, w, h, fill);
    f.text_center_in(
        x + w * 0.5,
        y + (h - 7.0 * TEXT) * 0.5,
        w - 10.0,
        TEXT,
        label,
        if on { BG } else { INK },
    );
    hover && f.input.mouse_pressed()
}

/// Move the handle under the mouse while the button is held.
fn drag(f: &Frame, plot: &Plot, points: &mut [Vec2], used: u16, ui: &mut Ui) {
    let (mx, my) = f.mouse();
    if f.input.mouse_pressed() {
        // The nearest handle inside the grab radius wins.
        ui.dragging = None;
        let mut best = GRAB;
        for (i, p) in points.iter().enumerate() {
            let (x, y) = plot.pt(*p);
            let d = ((x - mx) * (x - mx) + (y - my) * (y - my)).sqrt();
            if (used & (1 << i)) != 0 && d < best {
                best = d;
                ui.dragging = Some(i);
            }
        }
    }
    if let Some(i) = ui.dragging {
        if f.input.mouse_down() {
            points[i] = plot.world(mx, my);
        } else {
            ui.dragging = None;
        }
    }
}

/// The title strip and the tab row; returns the tab clicked this frame.
fn header(f: &mut Frame, current: usize) -> Option<usize> {
    f.text(MARGIN, 14.0, 5.0, PAGES[current].title, Color::WHITE);
    let counter = format!("{}/{}", current + 1, PAGES.len());
    let x = f.width - MARGIN - f.text_width(TEXT, &counter);
    f.text(x, 24.0, TEXT, &counter, DIM);
    let w = (f.width - 2.0 * MARGIN) / PAGES.len() as f32;
    let mut clicked = None;
    for (i, page) in PAGES.iter().enumerate() {
        let label = format!("{} {}", i + 1, page.tab);
        let rect = (MARGIN + i as f32 * w, 62.0, w - 8.0, 38.0);
        if button(f, rect, &label, i == current) {
            clicked = Some(i);
        }
    }
    clicked
}

/// The key hints along the bottom.
fn help(f: &mut Frame, page: &Page, mode: usize, opt: usize) {
    let option = match (page.option)(mode) {
        Some((name, values)) => format!("UP/DOWN {} = {} - ", name, values[opt % values.len()]),
        None => String::new(),
    };
    let line =
        format!("LEFT/RIGHT PAGE - 1-4 MODE - {option}DRAG THE HANDLES - R RESET - ESC QUIT");
    f.text(MARGIN, f.height - 34.0, 2.0, &line, DIM);
}

/// The row of mode buttons; returns the mode clicked this frame.
fn mode_row(f: &mut Frame, page: &Page, mode: usize) -> Option<usize> {
    let w = (f.width - 2.0 * MARGIN) / page.modes.len() as f32;
    let mut clicked = None;
    for (i, label) in page.modes.iter().enumerate() {
        let label = format!("{} {}", i + 1, label);
        let rect = (MARGIN + i as f32 * w, 110.0, w - 8.0, 38.0);
        if button(f, rect, &label, i == mode) {
            clicked = Some(i);
        }
    }
    clicked
}

/// The slider under the plot; returns the value under the mouse while the
/// row is pressed.
fn slider(f: &mut Frame, ui: &Ui, x: f32, y: f32, w: f32, label: &str) -> Option<f32> {
    let (mx, my) = f.mouse();
    f.text(x, y + 6.0, TEXT, label, DIM);
    // The track starts clear of the label.
    let (tx, tw) = (x + 140.0, w - 140.0);
    f.rect(tx, y + 13.0, tw, 6.0, PANEL_EDGE);
    let knob = if ui.scrub { Color::WHITE } else { ACCENT };
    f.circle(tx + ui.value * tw, y + 16.0, 10.0, knob);
    let inside = mx >= tx - GRAB && mx <= tx + tw + GRAB && my >= y - 8.0 && my <= y + 40.0;
    (inside && ui.dragging.is_none() && f.input.mouse_down())
        .then(|| ((mx - tx) / tw).clamp(0.0, 1.0))
}

fn main() {
    let app = gui::App::new("Math Formula", W, H);
    let mut current = 0usize;
    let mut points: Vec<Vec<Vec2>> = PAGES.iter().map(|page| (page.points)()).collect();
    let mut uis: Vec<Ui> = PAGES.iter().map(|_| Ui::fresh()).collect();
    app.run(move |f| {
        f.set_clear(BG);

        // Page: the arrow keys, or a click on the tab row.
        let turn = i32::from(f.input.key_pressed(gui::key::RIGHT))
            - i32::from(f.input.key_pressed(gui::key::LEFT));
        let mut next = (current as i32 + turn).rem_euclid(PAGES.len() as i32) as usize;
        if let Some(tab) = header(f, current) {
            next = tab;
        }
        current = next;

        let page = &PAGES[current];
        let ui = &mut uis[current];
        let prev_mode = ui.mode;
        if let Some(mode) = mode_row(f, page, ui.mode) {
            ui.mode = mode;
        }
        if let Some(mode) = DIGITS.iter().position(|k| f.input.key_pressed(*k)) {
            ui.mode = mode;
        }
        if ui.mode != prev_mode {
            ui.opt = 0;
        }
        if let Some((_, values)) = (page.option)(ui.mode) {
            let step = i32::from(f.input.key_pressed(gui::key::UP))
                - i32::from(f.input.key_pressed(gui::key::DOWN));
            ui.opt = (ui.opt as i32 + step).rem_euclid(values.len() as i32) as usize;
        }
        if f.input.key_pressed(gui::key::R) {
            points[current] = (page.points)();
        }

        // Layout: the plot on the right, the formula panel on the left.
        let plot_w = f.width - MARGIN - PLOT_X;
        let plot_h = f.height - 160.0 - ROW_Y;
        let [lo, hi] = (page.world)(ui.mode);
        let plot = Plot::fit((PLOT_X, ROW_Y, plot_w, plot_h), lo, hi);
        f.rect(MARGIN, ROW_Y, PLOT_X - 2.0 * MARGIN, plot_h, PANEL);
        f.frame_rect(plot.x, plot.y, plot.w, plot.h, 2.0, PANEL_EDGE);
        let slider_y = ROW_Y + plot_h + 20.0;

        // The slider is read first, so the page sees the value being dragged to.
        ui.scrub = false;
        let slider_label = (page.slider)(ui.mode);
        if !slider_label.is_empty()
            && let Some(value) = slider(f, ui, plot.x, slider_y, plot.w, slider_label)
        {
            ui.value = value;
            ui.scrub = true;
        }

        let pts = &mut points[current];
        drag(f, &plot, pts, (page.used)(ui.mode), ui);
        (page.page)(f, &plot, pts, ui);
        help(f, page, ui.mode, ui.opt);
    });
}
