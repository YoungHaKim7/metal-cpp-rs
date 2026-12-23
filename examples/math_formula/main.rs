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

#[path = "../gui/mod.rs"]
mod gui;

mod bezier_curve;
mod circle_ellipse;
mod easing;
mod geometry;
mod spline_curve;
mod trigonometry;
mod vector2;
mod wave;

use gui::{self, Color, Frame};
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
const PAGES: [Page; 8] = [
    Page {
        tab: "BEZIER",
        title: "BEZIER CURVES",
        modes: ["QUADRATIC", "CUBIC", "DE CASTELJAU", "SPLIT + LENGTH"],
        option: None,
        slider: "T",
        points: || {
            vec![
                Vec2::new(1.0, 1.5),
                Vec2::new(2.5, 8.5),
                Vec2::new(8.5, 8.5),
                Vec2::new(10.5, 1.5),
            ]
        },
        used: [0b0111, 0b1111, 0b1111, 0b1111],
        world: |_| [Vec2::new(-1.0, -1.0), Vec2::new(11.5, 10.0)],
        page: bezier_curve::page,
    },
    Page {
        tab: "SPLINE",
        title: "SPLINE CURVES",
        modes: ["CATMULL-ROM", "NATURAL CUBIC", "B-SPLINE", "CHAIKIN"],
        option: Some(("KNOT SPACING", &spline_curve::SPACINGS)),
        slider: "DOT",
        points: || {
            vec![
                Vec2::new(1.0, 2.0),
                Vec2::new(3.0, 8.0),
                Vec2::new(5.5, 3.0),
                Vec2::new(8.0, 8.5),
                Vec2::new(10.0, 2.0),
                Vec2::new(12.0, 6.0),
            ]
        },
        used: [0b11_1111; 4],
        world: |_| [Vec2::new(-1.0, -1.0), Vec2::new(13.5, 10.0)],
        page: spline_curve::page,
    },
    Page {
        tab: "CIRCLE",
        title: "CIRCLES, ELLIPSES AND ARCS",
        modes: ["CIRCLE + ELLIPSE", "ARC", "BEZIER ARC", "3-POINT CIRCLE"],
        option: Some(("STEP", &circle_ellipse::STEPS)),
        slider: "ANGLE",
        points: || {
            vec![
                Vec2::new(0.0, 0.0),
                Vec2::new(4.0, 2.5),
                Vec2::new(-1.32, 2.11),
            ]
        },
        used: [0b0111, 0b0111, 0b0001, 0b0111],
        world: |_| [Vec2::new(-7.0, -6.5), Vec2::new(7.0, 6.5)],
        page: circle_ellipse::page,
    },
    Page {
        tab: "WAVE",
        title: "WAVES",
        modes: ["TRAVELING", "STANDING", "DAMPED", "FOURIER SERIES"],
        option: Some(("LEVEL", &wave::LEVELS)),
        slider: "PHASE",
        points: || vec![],
        used: [0; 4],
        world: |_| [Vec2::new(-0.4, -2.4), Vec2::new(8.4, 2.4)],
        page: wave::page,
    },
    Page {
        tab: "EASING",
        title: "EASING",
        modes: ["ALL", "EASE IN", "EASE OUT", "EASE IN-OUT"],
        option: Some(("CURVE", &easing::NAMES)),
        slider: "TIME",
        points: || vec![],
        used: [0; 4],
        world: |_| [Vec2::new(-0.25, -0.6), Vec2::new(1.25, 1.5)],
        page: easing::page,
    },
    Page {
        tab: "TRIG",
        title: "TRIGONOMETRY",
        modes: ["UNIT CIRCLE", "TANGENT", "TRIANGLE", "CIRCLE TO WAVE"],
        option: None,
        slider: "ANGLE",
        points: || {
            vec![
                Vec2::new(0.8, 0.6),
                Vec2::new(4.0, 0.0),
                Vec2::new(1.5, 3.0),
            ]
        },
        used: [0b0001, 0b0001, 0b0111, 0],
        world: |mode| match mode {
            2 => [Vec2::new(-1.0, -1.2), Vec2::new(5.6, 4.2)],
            3 => [Vec2::new(-4.4, -3.7), Vec2::new(4.4, 2.6)],
            _ => [Vec2::new(-1.7, -1.6), Vec2::new(1.7, 1.6)],
        },
        page: trigonometry::page,
    },
    Page {
        tab: "VECTOR",
        title: "2-D VECTORS",
        modes: ["ADD + SUB", "DOT", "CROSS", "REFLECT + ROTATE"],
        option: None,
        slider: "",
        points: || {
            vec![Vec2::new(5.0, 1.5), Vec2::new(1.5, 4.0)]
        },
        used: [0b11; 4],
        world: |_| [Vec2::new(-7.0, -6.5), Vec2::new(7.0, 7.0)],
        page: vector2::page,
    },
    Page {
        tab: "GEOMETRY",
        title: "GEOMETRY",
        modes: ["DISTANCE", "INTERSECTION", "CIRCLES", "TRIANGLE"],
        option: None,
        slider: "",
        points: || {
            vec![
                Vec2::new(3.0, 3.5),
                Vec2::new(11.0, 5.0),
                Vec2::new(6.0, 0.5),
                Vec2::new(7.5, 6.5),
                Vec2::new(6.0, 3.0),
                Vec2::new(3.0, 2.0),
                Vec2::new(5.0, 2.0),
                Vec2::new(5.5, 3.0),
                Vec2::new(7.0, 3.0),
            ]
        },
        used: [0b1_0011, 0b1111, 0b11_1100_0011, 0b1_0111],
        world: |_| [Vec2::new(-1.0, -1.0), Vec2::new(12.0, 9.0)],
        page: geometry::page,
    },
];

/// One sheet of the folder.
struct Page {
    tab: &'static str,
    title: &'static str,
    /// What keys `1`-`4` pick.
    modes: [&'static str; 4],
    /// What UP / DOWN cycles through (`None` = the page has no option).
    option: Option<(&'static str, &'static [&'static str])>,
    /// Label of the slider under the plot (empty = no slider).
    slider: &'static str,
    /// The handles a fresh copy of the page starts with.
    points: fn() -> Vec<Vec2>,
    /// Bit `i` set: handle `i` is shown and can be dragged in that mode.
    used: [u16; 4],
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
    f.tri(plot.pt(to), plot.pt(back + side), plot.pt(back - side), color);
}

/// A small filled dot at a world point.
pub(crate) fn dot(f: &mut Frame, plot: &Plot, p: Vec2, radius: f32, color: Color) {
    let (x, y) = plot.pt(p);
    f.circle(x, y, radius, color);
}

/// The formula panel on the left, one line under another: `# heading` is
/// white, `> note` gray, anything else is a formula.
pub(crate) fn formula(f: &mut Frame, lines: &[&str]) {
    let mut y = ROW_Y + 6.0;
    for &line in lines {
        let (text, size, color) = match line.split_once(' ') {
            Some(("#", rest)) => (rest, 3.2, Color::WHITE),
            Some((">", rest)) => (rest, 2.0, DIM),
            _ => (line, TEXT, INK),
        };
        f.text(MARGIN, y, size, text, color);
        y += 9.0 * size + 5.0;
    }
}

/// Sample `g` over `x0..=x1` and draw the graph as a polyline.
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
fn help(f: &mut Frame, page: &Page, opt: usize) {
    let option = match page.option {
        Some((name, values)) => format!("UP/DOWN {} = {} - ", name, values[opt]),
        None => String::new(),
    };
    let line = format!(
        "LEFT/RIGHT PAGE - 1-4 MODE - {option}DRAG THE HANDLES - R RESET - ESC QUIT"
    );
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
        if let Some(mode) = mode_row(f, page, ui.mode) {
            ui.mode = mode;
        }
        if let Some(mode) = DIGITS.iter().position(|k| f.input.key_pressed(*k)) {
            ui.mode = mode;
        }
        if let Some((_, values)) = page.option {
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
        if !page.slider.is_empty()
            && let Some(value) = slider(f, ui, plot.x, slider_y, plot.w, page.slider)
        {
            ui.value = value;
            ui.scrub = true;
        }

        let pts = &mut points[current];
        drag(f, &plot, pts, page.used[ui.mode], ui);
        (page.page)(f, &plot, pts, ui);
        help(f, page, ui.opt);
    });
}
