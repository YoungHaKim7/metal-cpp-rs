//! Easing — the functions that map time to progress, for UI animation and
//! for moving things along a path.
//!
//! ```text
//! lerp          LERP(A, B, T) = A + (B - A) T                    the straight one
//! inverse       INVLERP(A, B, X) = (X - A) / (B - A)            where X sits between A and B
//! remap         REMAP(X, A, B, C, D) = LERP(C, D, INVLERP(A, B, X))
//! smoothstep    3T^2 - 2T^3                  the cubic ease-in-out, at rest at both ends
//! smootherstep  6T^5 - 15T^4 + 10T^3         ...and with no acceleration at the ends either
//! sine          in: 1 - COS(T PI / 2)        out: SIN(T PI / 2)        in-out: -(COS(PI T) - 1) / 2
//! quad          in: T^2                      out: 1 - (1 - T)^2
//!               in-out: 2T^2 up to T = 1/2,  1 - (-2T + 2)^2 / 2 after
//! cubic         in: T^3                      out: 1 - (1 - T)^3
//!               in-out: 4T^3 up to T = 1/2,  1 - (-2T + 2)^3 / 2 after
//! expo          in: 2^(10T - 10)             out: 1 - 2^(-10T)
//!               in-out: 2^(20T - 10) / 2 up to T = 1/2,  (2 - 2^(-20T + 10)) / 2 after
//! back          overshoots and comes back:  C3 T^3 - C1 T^2,  C1 = 1.70158,  C3 = C1 + 1
//! elastic       springs past the end:  -2^(10T - 10) SIN((10T - 10.75) 2PI / 3)
//! bounce        a falling ball: four parabolas of shrinking height
//! ```
//!
//! Every curve takes `T` in `0..=1` and returns a progress: 0 at the start,
//! 1 at the end. An "in" starts slow, an "out" ends slow, an "in-out" does
//! both — and each in is the mirror of its out: `IN(T) = 1 - OUT(1 - T)`.
//! (These are Robert Penner's equations.)

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::{
    AXIS, DIM, INK, Plot, Ui, dot, formula, graph, grid,
    gui::{Color, Frame},
    seg, sweep,
    vector2::Vec2,
};

/// The overshoot of the back curves, and `C1 + 1`.
const BACK: (f32, f32) = (1.70158, 2.70158);

/// `C1 * 1.525`: the overshoot of the in-out back curve.
const BACK_IN_OUT: f32 = 1.70158 * 1.525;

/// Each curve's formula, in the order of `NAMES`.
const FORMULAS: [&str; 24] = [
    "F(T) = T",
    "F(T) = T^2 (3 - 2T) = 3T^2 - 2T^3",
    "F(T) = T^3 (T (6T - 15) + 10)",
    "F(T) = 1 - COS(T * PI / 2)",
    "F(T) = SIN(T * PI / 2)",
    "F(T) = -(COS(PI * T) - 1) / 2",
    "F(T) = T^2",
    "F(T) = 1 - (1 - T)^2",
    "F(T) = 2T^2                  FOR T < 1/2\n      1 - (-2T + 2)^2 / 2          AFTER",
    "F(T) = T^3",
    "F(T) = 1 - (1 - T)^3",
    "F(T) = 4T^3                  FOR T < 1/2\n      1 - (-2T + 2)^3 / 2          AFTER",
    "F(T) = 2^(10T - 10)          (0 AT T = 0)",
    "F(T) = 1 - 2^(-10T)          (1 AT T = 1)",
    "F(T) = 2^(20T - 10) / 2      FOR T < 1/2\n      (2 - 2^(-20T + 10)) / 2      AFTER",
    "F(T) = C3 T^3 - C1 T^2\n      C1 = 1.70158      C3 = C1 + 1",
    "F(T) = 1 + C3 (T - 1)^3 + C1 (T - 1)^2\n      C1 = 1.70158      C3 = C1 + 1",
    "F(T) = (2T)^2 ((C2+1) 2T - C2) / 2          FOR T < 1/2\n      ((2T-2)^2 ((C2+1)(2T-2) + C2) + 2) / 2   AFTER\n      C2 = C1 * 1.525",
    "F(T) = -2^(10T - 10) SIN((10T - 10.75) 2PI / 3)",
    "F(T) = 2^(-10T) SIN((10T - 0.75) 2PI / 3) + 1",
    "F(T) = -2^(20T-10) SIN((20T-11.125) 2PI/4.5) / 2   FOR T < 1/2\n      2^(-20T+10) SIN((20T-11.125) 2PI/4.5) / 2 + 1   AFTER",
    "F(T) = 1 - BOUNCE OUT(1 - T)",
    "F(T) = 7.5625 (T - D)^2 + H, IN FOUR PIECES\n      D = 0, 0.545, 0.818, 0.955      H = 0, 0.75, 0.9375, 0.984",
    "F(T) = (1 - BOUNCE OUT(1 - 2T)) / 2          FOR T < 1/2\n      (1 + BOUNCE OUT(2T - 1)) / 2            AFTER",
];

/// The ease-in curve names, in the order of `Easing::IN`.
pub const IN_NAMES: [&str; 7] = [
    "SINE IN",
    "QUAD IN",
    "CUBIC IN",
    "EXPO IN",
    "BACK IN",
    "ELASTIC IN",
    "BOUNCE IN",
];

/// The ease-in-out curve names, in the order of `Easing::IN_OUT`.
pub const IN_OUT_NAMES: [&str; 10] = [
    "LINEAR",
    "SMOOTHSTEP",
    "SMOOTHERSTEP",
    "SINE IN-OUT",
    "QUAD IN-OUT",
    "CUBIC IN-OUT",
    "EXPO IN-OUT",
    "BACK IN-OUT",
    "ELASTIC IN-OUT",
    "BOUNCE IN-OUT",
];

/// The ease-out curve names, in the order of `Easing::OUT`.
pub const OUT_NAMES: [&str; 7] = [
    "SINE OUT",
    "QUAD OUT",
    "CUBIC OUT",
    "EXPO OUT",
    "BACK OUT",
    "ELASTIC OUT",
    "BOUNCE OUT",
];

/// The curve names, in the order UP / DOWN visits them.
pub const NAMES: [&str; 24] = [
    "LINEAR",
    "SMOOTHSTEP",
    "SMOOTHERSTEP",
    "SINE IN",
    "SINE OUT",
    "SINE IN-OUT",
    "QUAD IN",
    "QUAD OUT",
    "QUAD IN-OUT",
    "CUBIC IN",
    "CUBIC OUT",
    "CUBIC IN-OUT",
    "EXPO IN",
    "EXPO OUT",
    "EXPO IN-OUT",
    "BACK IN",
    "BACK OUT",
    "BACK IN-OUT",
    "ELASTIC IN",
    "ELASTIC OUT",
    "ELASTIC IN-OUT",
    "BOUNCE IN",
    "BOUNCE OUT",
    "BOUNCE IN-OUT",
];

/// An easing curve.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Easing {
    /// Time in, progress out, unchanged.
    Linear,
    /// `3t^2 - 2t^3`: at rest at both ends.
    Smoothstep,
    /// `6t^5 - 15t^4 + 10t^3`: at rest, and not accelerating, at both ends.
    Smootherstep,
    SineIn,
    SineOut,
    SineInOut,
    QuadIn,
    QuadOut,
    QuadInOut,
    CubicIn,
    CubicOut,
    CubicInOut,
    ExpoIn,
    ExpoOut,
    ExpoInOut,
    /// Overshoots backwards before it sets off.
    BackIn,
    /// Overshoots past the end and settles back.
    BackOut,
    BackInOut,
    /// Springs in from ahead of the start.
    ElasticIn,
    /// Springs past the end and settles.
    ElasticOut,
    ElasticInOut,
    /// A ball falling on to the end.
    BounceIn,
    /// A ball bouncing to rest.
    BounceOut,
    BounceInOut,
}

impl Easing {
    /// Every curve, in the order of `NAMES`.
    pub const ALL: [Easing; 24] = [
        Easing::Linear,
        Easing::Smoothstep,
        Easing::Smootherstep,
        Easing::SineIn,
        Easing::SineOut,
        Easing::SineInOut,
        Easing::QuadIn,
        Easing::QuadOut,
        Easing::QuadInOut,
        Easing::CubicIn,
        Easing::CubicOut,
        Easing::CubicInOut,
        Easing::ExpoIn,
        Easing::ExpoOut,
        Easing::ExpoInOut,
        Easing::BackIn,
        Easing::BackOut,
        Easing::BackInOut,
        Easing::ElasticIn,
        Easing::ElasticOut,
        Easing::ElasticInOut,
        Easing::BounceIn,
        Easing::BounceOut,
        Easing::BounceInOut,
    ];

    /// The ones that start slow.
    pub const IN: [Easing; 7] = [
        Easing::SineIn,
        Easing::QuadIn,
        Easing::CubicIn,
        Easing::ExpoIn,
        Easing::BackIn,
        Easing::ElasticIn,
        Easing::BounceIn,
    ];

    /// The ones that are slow at both ends (the symmetric ones included).
    pub const IN_OUT: [Easing; 10] = [
        Easing::Linear,
        Easing::Smoothstep,
        Easing::Smootherstep,
        Easing::SineInOut,
        Easing::QuadInOut,
        Easing::CubicInOut,
        Easing::ExpoInOut,
        Easing::BackInOut,
        Easing::ElasticInOut,
        Easing::BounceInOut,
    ];

    /// The ones that end slow.
    pub const OUT: [Easing; 7] = [
        Easing::SineOut,
        Easing::QuadOut,
        Easing::CubicOut,
        Easing::ExpoOut,
        Easing::BackOut,
        Easing::ElasticOut,
        Easing::BounceOut,
    ];

    /// The curve at `t`: progress, 0 at the start and 1 at the end.
    pub fn at(self, t: f32) -> f32 {
        let t = clamp01(t);
        let (sq, cu) = (|x: f32| x * x, |x: f32| x * x * x);
        match self {
            Easing::Linear => t,
            Easing::Smoothstep => sq(t) * (3.0 - 2.0 * t),
            Easing::Smootherstep => cu(t) * (t * (6.0 * t - 15.0) + 10.0),
            Easing::SineIn => 1.0 - (t * FRAC_PI_2).cos(),
            Easing::SineOut => (t * FRAC_PI_2).sin(),
            Easing::SineInOut => (1.0 - (PI * t).cos()) * 0.5,
            Easing::QuadIn => sq(t),
            Easing::QuadOut => 1.0 - sq(1.0 - t),
            Easing::QuadInOut => {
                if t < 0.5 {
                    2.0 * sq(t)
                } else {
                    1.0 - sq(-2.0 * t + 2.0) * 0.5
                }
            }
            Easing::CubicIn => cu(t),
            Easing::CubicOut => 1.0 - cu(1.0 - t),
            Easing::CubicInOut => {
                if t < 0.5 {
                    4.0 * cu(t)
                } else {
                    1.0 - cu(-2.0 * t + 2.0) * 0.5
                }
            }
            Easing::ExpoIn => {
                if t == 0.0 {
                    0.0
                } else {
                    (10.0 * t - 10.0).exp2()
                }
            }
            Easing::ExpoOut => {
                if t == 1.0 {
                    1.0
                } else {
                    1.0 - (-10.0 * t).exp2()
                }
            }
            Easing::ExpoInOut => {
                if t == 0.0 || t == 1.0 {
                    t
                } else if t < 0.5 {
                    (20.0 * t - 10.0).exp2() * 0.5
                } else {
                    (2.0 - (-20.0 * t + 10.0).exp2()) * 0.5
                }
            }
            Easing::BackIn => BACK.1 * cu(t) - BACK.0 * sq(t),
            Easing::BackOut => 1.0 + BACK.1 * cu(t - 1.0) + BACK.0 * sq(t - 1.0),
            Easing::BackInOut => {
                if t < 0.5 {
                    sq(2.0 * t) * ((BACK_IN_OUT + 1.0) * 2.0 * t - BACK_IN_OUT) * 0.5
                } else {
                    (sq(2.0 * t - 2.0) * ((BACK_IN_OUT + 1.0) * (2.0 * t - 2.0) + BACK_IN_OUT)
                        + 2.0)
                        * 0.5
                }
            }
            Easing::ElasticIn => {
                if t == 0.0 || t == 1.0 {
                    t
                } else {
                    -(2.0f32).powf(10.0 * t - 10.0) * ((10.0 * t - 10.75) * (TAU / 3.0)).sin()
                }
            }
            Easing::ElasticOut => {
                if t == 0.0 || t == 1.0 {
                    t
                } else {
                    (2.0f32).powf(-10.0 * t) * ((10.0 * t - 0.75) * (TAU / 3.0)).sin() + 1.0
                }
            }
            Easing::ElasticInOut => elastic_in_out(t),
            Easing::BounceIn => 1.0 - bounce_out(1.0 - t),
            Easing::BounceOut => bounce_out(t),
            Easing::BounceInOut => {
                if t < 0.5 {
                    (1.0 - bounce_out(1.0 - 2.0 * t)) * 0.5
                } else {
                    (1.0 + bounce_out(2.0 * t - 1.0)) * 0.5
                }
            }
        }
    }

    /// The curve's formula, as the page shows it.
    pub fn formula(self) -> &'static str {
        FORMULAS[self.rank()]
    }

    /// The curve's name.
    pub fn name(self) -> &'static str {
        NAMES[self.rank()]
    }

    /// Where the curve sits in `ALL`.
    fn rank(self) -> usize {
        Easing::ALL
            .iter()
            .position(|easing| *easing == self)
            .unwrap_or(0)
    }
}

/// `t` held to `0..=1`.
pub fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

/// Where `x` sits between `a` and `b`: 0 at `a`, 1 at `b`, linear outside.
pub fn inverse_lerp(a: f32, b: f32, x: f32) -> f32 {
    (x - a) / (b - a)
}

/// `a + (b - a) t`: a straight line from `a` to `b`.
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// UP / DOWN: the curve within the active family.
pub fn option(mode: usize) -> Option<(&'static str, &'static [&'static str])> {
    let names: &'static [&'static str] = match mode {
        0 => &NAMES,
        1 => &IN_NAMES,
        2 => &OUT_NAMES,
        _ => &IN_OUT_NAMES,
    };
    Some(("CURVE", names))
}

/// Page — the curves of the chosen family; the picked one is drawn bright
/// and followed by two dots, one on the clock and one on the curve.
pub fn page(f: &mut Frame, plot: &Plot, _pts: &mut [Vec2], ui: &mut Ui) {
    let family: &[Easing] = match ui.mode {
        0 => &Easing::ALL,
        1 => &Easing::IN,
        2 => &Easing::OUT,
        _ => &Easing::IN_OUT,
    };
    let picked = family[ui.opt % family.len()];
    grid(f, plot, 0.25);
    // The unit square: time along the bottom, progress up the side.
    let origin = plot.pt(Vec2::ZERO);
    let top = plot.pt(Vec2::new(0.0, 1.0)).1;
    f.frame_rect(origin.0, top, plot.scale, plot.scale, 2.5, AXIS);
    for easing in family {
        let on = *easing == picked;
        graph(
            f,
            plot,
            0.0,
            1.0,
            160,
            if on { 5.0 } else { 1.5 },
            if on { Color::CYAN } else { DIM },
            |t| easing.at(t),
        );
    }
    // The diagonal is the clock itself; the white dot on it is "now".
    seg(f, plot, Vec2::ZERO, Vec2::new(1.0, 1.0), 2.0, INK);
    let t = sweep(ui, f, 0.4);
    dot(f, plot, Vec2::new(t, t), 6.0, INK);
    dot(f, plot, Vec2::new(t, picked.at(t)), 9.0, Color::CYAN);
    let mut lines = vec![format!("# {}", picked.name())];
    lines.extend(picked.formula().lines().map(String::from));
    lines.extend(
        [
            "",
            "> F MAPS TIME T (ALONG THE BOTTOM) TO PROGRESS (UP THE",
            "> SIDE). THE CLOCK DOT WALKS THE DIAGONAL AT AN EVEN PACE;",
            "> THE CYAN DOT REACHES THE END WITH IT, EASED.",
            "",
            "# THE PIECES",
            "LERP(A, B, T) = A + (B - A) T",
            "INVLERP(A, B, X) = (X - A) / (B - A)",
            "REMAP(X, A, B, C, D) = LERP(C, D, INVLERP(A, B, X))",
            "",
            "SMOOTHSTEP:  FIRST T = INVLERP(E0, E1, X), THEN 3T^2 - 2T^3",
            &format!("T = {t:.2}    F(T) = {:.3}", picked.at(t)),
        ]
        .iter()
        .map(|line| (*line).to_string()),
    );
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    formula(f, &lines);
}

/// Nothing to drag on this page.
pub fn points() -> Vec<Vec2> {
    vec![]
}

/// `x` moved from the range `a..b` onto the range `c..d`.
pub fn remap(x: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    lerp(c, d, inverse_lerp(a, b, x))
}

/// `6t^5 - 15t^4 + 10t^3` over the edge range `edge0..edge1`.
pub fn smootherstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    Easing::Smootherstep.at(inverse_lerp(edge0, edge1, x))
}

/// `3t^2 - 2t^3` over the edge range `edge0..edge1`.
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    Easing::Smoothstep.at(inverse_lerp(edge0, edge1, x))
}

/// The slider is the clock.
pub fn slider(_mode: usize) -> &'static str {
    "TIME"
}

/// Nothing to drag on this page.
pub fn used(_mode: usize) -> u16 {
    0
}

/// The world rectangle, the same in every mode.
pub fn world(_mode: usize) -> [Vec2; 2] {
    [Vec2::new(-0.25, -0.6), Vec2::new(1.25, 1.5)]
}

/// Penner's bounce: a ball losing height with every bounce.
fn bounce_out(t: f32) -> f32 {
    let (scale, span) = (7.5625, 2.75);
    if t < 1.0 / span {
        scale * t * t
    } else if t < 2.0 / span {
        scale * (t - 1.5 / span) * (t - 1.5 / span) + 0.75
    } else if t < 2.5 / span {
        scale * (t - 2.25 / span) * (t - 2.25 / span) + 0.9375
    } else {
        scale * (t - 2.625 / span) * (t - 2.625 / span) + 0.984375
    }
}

/// Penner's in-out elastic spring, `2PI / 4.5` per swing.
fn elastic_in_out(t: f32) -> f32 {
    if t == 0.0 || t == 1.0 {
        t
    } else if t < 0.5 {
        -(2.0f32).powf(20.0 * t - 10.0) * ((20.0 * t - 11.125) * (TAU / 4.5)).sin() * 0.5
    } else {
        (2.0f32).powf(-20.0 * t + 10.0) * ((20.0 * t - 11.125) * (TAU / 4.5)).sin() * 0.5 + 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::{Easing, inverse_lerp, lerp, remap, smootherstep, smoothstep};
    use crate::vector2::close;

    #[test]
    fn every_curve_starts_at_zero_and_ends_at_one() {
        for easing in Easing::ALL {
            assert!(close(easing.at(0.0), 0.0), "{easing:?}");
            assert!(close(easing.at(1.0), 1.0), "{easing:?}");
        }
    }

    #[test]
    fn the_curves_that_never_overshoot_climb_steadily() {
        let springy = |easing: Easing| {
            matches!(
                easing,
                Easing::BackIn
                    | Easing::BackOut
                    | Easing::BackInOut
                    | Easing::ElasticIn
                    | Easing::ElasticOut
                    | Easing::ElasticInOut
                    | Easing::BounceIn
                    | Easing::BounceOut
                    | Easing::BounceInOut
            )
        };
        for easing in Easing::ALL.iter().copied().filter(|e| !springy(*e)) {
            let mut last = -1.0f32;
            for k in 0..=50 {
                let v = easing.at(k as f32 / 50.0);
                assert!(
                    v >= last - 1e-4 && (0.0..=1.0).contains(&v),
                    "{easing:?} at {k}: {v}"
                );
                last = v;
            }
        }
    }

    #[test]
    fn an_in_is_the_mirror_of_its_out() {
        let pairs = [
            (Easing::SineIn, Easing::SineOut),
            (Easing::QuadIn, Easing::QuadOut),
            (Easing::CubicIn, Easing::CubicOut),
            (Easing::ExpoIn, Easing::ExpoOut),
            (Easing::BackIn, Easing::BackOut),
            (Easing::ElasticIn, Easing::ElasticOut),
            (Easing::BounceIn, Easing::BounceOut),
        ];
        for (ease_in, ease_out) in pairs {
            for k in 0..=20 {
                let t = k as f32 / 20.0;
                assert!(
                    close(ease_in.at(t), 1.0 - ease_out.at(1.0 - t)),
                    "{ease_in:?} at {t}"
                );
            }
        }
    }

    #[test]
    fn in_out_curves_are_symmetric() {
        for easing in Easing::IN_OUT {
            assert!(close(easing.at(0.5), 0.5), "{easing:?}");
            for k in 0..=20 {
                let t = k as f32 / 20.0;
                assert!(
                    close(easing.at(t), 1.0 - easing.at(1.0 - t)),
                    "{easing:?} at {t}"
                );
            }
        }
    }

    #[test]
    fn the_names_line_up_with_the_curves() {
        for easing in Easing::ALL {
            assert!(!easing.name().is_empty() && !easing.formula().is_empty());
        }
        assert_eq!(Easing::SineIn.name(), "SINE IN");
        assert_eq!(Easing::BounceInOut.name(), "BOUNCE IN-OUT");
        assert_eq!(Easing::Linear.formula(), "F(T) = T");
    }

    #[test]
    fn lerp_inverse_lerp_and_remap() {
        assert!(close(lerp(10.0, 20.0, 0.25), 12.5));
        assert!(close(inverse_lerp(10.0, 20.0, 12.5), 0.25));
        assert!(close(remap(12.5, 10.0, 20.0, 0.0, 100.0), 25.0));
        // Outside the range they keep going.
        assert!(close(lerp(10.0, 20.0, -1.0), 0.0));
        assert!(close(inverse_lerp(10.0, 20.0, 30.0), 2.0));
    }

    #[test]
    fn smoothstep_flattens_its_ends() {
        assert!(close(smoothstep(0.0, 1.0, 0.25), 0.15625));
        // The same curve over any edge range...
        assert!(close(smoothstep(0.0, 4.0, 1.0), 0.15625));
        // ...and flat outside it.
        assert!(close(smoothstep(0.0, 1.0, -1.0), 0.0));
        assert!(close(smoothstep(0.0, 1.0, 2.0), 1.0));
        assert!(close(smootherstep(0.0, 1.0, 0.5), 0.5));
        // Zero slope at the start: barely moves at first.
        assert!(smootherstep(0.0, 1.0, 0.01) < 1e-5);
        // Smoothstep is symmetric around (0.5, 0.5).
        assert!(close(
            Easing::Smoothstep.at(0.3) + Easing::Smoothstep.at(0.7),
            1.0
        ));
    }
}
