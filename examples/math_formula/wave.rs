//! Waves — the sine as a function of place and time, and how any periodic
//! shape is built out of sines.
//!
//! ```text
//! traveling wave  Y(X, T) = A SIN(K X - W T + PHI)
//!                 A = amplitude    L = wavelength    PHI = phase
//!                 K = 2 PI / L             the wavenumber
//!                 W = 2 PI / T0 = 2 PI F   the angular frequency (T0 period, F frequency)
//!                 V = W / K = L / T0 = L F   the phase speed: a crest travels at V
//! standing wave   Y = 2 A SIN(K X) COS(W T), which is A SIN(KX - WT) + A SIN(KX + WT):
//!                 two identical waves going opposite ways add up to one that only bobs
//!                 in place. Nodes (still) at X = N L / 2, antinodes (2 A) between them
//! damped          Y(T) = A E^(-L T) SIN(2 PI F T)      it decays inside the envelope +-A E^(-L T)
//! sums            SIN A + SIN B = 2 SIN((A + B) / 2) COS((A - B) / 2)      where beats come from
//! Fourier series  every periodic wave is a sum of sines at whole multiples of a base frequency:
//!                 square    F(X) = 4/PI   SUM K = 1..INF   SIN((2K-1) X) / (2K-1)
//!                 sawtooth  F(X) = 2/PI   SUM K = 1..INF   (-1)^(K+1) SIN(K X) / K
//!                 triangle  F(X) = 8/PI^2 SUM K = 0..INF   (-1)^K SIN((2K+1) X) / (2K+1)^2
//! ```
//!
//! `X` is an angle for the series: one turn, `2 PI`, is one period of the wave.

use std::f32::consts::{FRAC_2_PI, FRAC_PI_2, PI, TAU};

use crate::{
    INK, Plot, Ui, dot, formula, graph, grid,
    gui::{Color, Frame},
    seg, sweep,
    trigonometry::wrap_2pi,
    vector2::Vec2,
};

/// Decay rates for the up / down option.
pub const DECAYS: [&str; 6] = ["0.15", "0.30", "0.45", "0.60", "0.75", "0.90"];

/// Wavelengths for the up / down option.
pub const LENGTHS: [&str; 4] = ["2", "3", "4", "5"];

/// The waves the Fourier mode draws.
pub const SHAPES: [&str; 3] = ["SQUARE", "SAWTOOTH", "TRIANGLE"];

/// How fast the traveling wave moves, in plot units per second.
const SPEED: f32 = 1.5;

/// `A e^(-decay t) sin(2 pi f t)`: a sine dying away inside its envelope.
pub fn damped(time: f32, amplitude: f32, decay: f32, frequency: f32) -> f32 {
    amplitude * (-decay * time).exp() * (TAU * frequency * time).sin()
}

/// The sawtooth `x / pi` on `-pi..pi` as a Fourier series of `harmonics` sines.
pub fn fourier_sawtooth(x: f32, harmonics: usize) -> f32 {
    let mut sum = 0.0;
    for k in 1..=harmonics {
        let sign = if k.is_multiple_of(2) { -1.0 } else { 1.0 };
        sum += sign * (k as f32 * x).sin() / k as f32;
    }
    FRAC_2_PI * sum
}

/// The square wave, +1 and -1 by halves, as a Fourier series of `harmonics` odd sines.
pub fn fourier_square(x: f32, harmonics: usize) -> f32 {
    let mut sum = 0.0;
    for k in 1..=harmonics {
        let n = (2 * k - 1) as f32;
        sum += (n * x).sin() / n;
    }
    2.0 * FRAC_2_PI * sum
}

/// The triangle wave as a Fourier series of `harmonics` odd sines.
pub fn fourier_triangle(x: f32, harmonics: usize) -> f32 {
    let mut sum = 0.0;
    for k in 0..harmonics {
        let n = (2 * k + 1) as f32;
        let sign = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
        sum += sign * (n * x).sin() / (n * n);
    }
    8.0 / (PI * PI) * sum
}

/// UP / DOWN: the wavelength, the decay rate, or which wave the series builds.
pub fn option(mode: usize) -> Option<(&'static str, &'static [&'static str])> {
    match mode {
        0 | 1 => Some(("WAVELENGTH", &LENGTHS)),
        2 => Some(("DECAY", &DECAYS)),
        _ => Some(("WAVE", &SHAPES)),
    }
}

/// Page — four ways a sine gets bent. The slider is the phase while a wave
/// moves, and the number of harmonics on the last mode.
pub fn page(f: &mut Frame, plot: &Plot, _pts: &mut [Vec2], ui: &mut Ui) {
    grid(f, plot, 1.0);
    let value = if ui.mode == 3 {
        ui.value
    } else {
        sweep(ui, f, 0.08)
    };
    match ui.mode {
        0 => traveling_page(f, plot, ui.opt, value),
        1 => standing_page(f, plot, ui.opt, value),
        2 => damped_page(f, plot, ui.opt, value),
        _ => series_page(f, plot, ui.opt, value),
    }
}

/// Nothing to drag on this page.
pub fn points() -> Vec<Vec2> {
    vec![]
}

/// The slider is the phase while a wave moves, the harmonic count otherwise.
pub fn slider(mode: usize) -> &'static str {
    if mode == 3 { "HARMONICS" } else { "PHASE" }
}

/// `2 A sin(kx) cos(wt)`: two waves of wavelength `wavelength` going
/// opposite ways at `speed`, added.
pub fn standing(x: f32, time: f32, amplitude: f32, wavelength: f32, speed: f32) -> f32 {
    let k = TAU / wavelength;
    2.0 * amplitude * (k * x).sin() * (k * speed * time).cos()
}

/// Nothing to drag on this page.
pub fn used(_mode: usize) -> u16 {
    0
}

/// `A sin(k x - w t + phi)`: a wave of wavelength `wavelength` moving at `speed`.
pub fn wave(x: f32, time: f32, amplitude: f32, wavelength: f32, speed: f32, phase: f32) -> f32 {
    let k = TAU / wavelength;
    amplitude * (k * x - k * speed * time + phase).sin()
}

/// The wave a series adds up to: 0 square, 1 sawtooth, 2 triangle.
pub fn wave_shape(kind: usize, x: f32) -> f32 {
    match kind {
        0 => {
            if x.sin() >= 0.0 {
                1.0
            } else {
                -1.0
            }
        }
        // Rises from -1 to 1 over each turn.
        1 => wrap_2pi(x + PI) / PI - 1.0,
        // Climbs to 1 at a quarter turn and back down.
        _ => FRAC_2_PI * x.sin().asin(),
    }
}

/// The same wave as a Fourier series of `harmonics` sines.
pub fn wave_series(kind: usize, x: f32, harmonics: usize) -> f32 {
    match kind {
        0 => fourier_square(x, harmonics),
        1 => fourier_sawtooth(x, harmonics),
        _ => fourier_triangle(x, harmonics),
    }
}

pub fn world(_mode: usize) -> [Vec2; 2] {
    [Vec2::new(-0.4, -2.4), Vec2::new(8.4, 2.4)]
}

/// Mode 2 — a sine dying away, with the curve that bounds it.
fn damped_page(f: &mut Frame, plot: &Plot, opt: usize, value: f32) {
    let (amplitude, frequency, decay) = (1.0, 1.0, 0.15 + 0.15 * opt as f32);
    for sign in [1.0, -1.0] {
        graph(f, plot, 0.0, 8.0, 160, 2.0, Color::GRAY, |t| {
            sign * amplitude * (-decay * t).exp()
        });
    }
    graph(f, plot, 0.0, 8.0, 600, 5.0, Color::CYAN, |t| {
        damped(t, amplitude, decay, frequency)
    });
    // A point riding the curve as time runs along the slider.
    let t = value * 8.0;
    dot(
        f,
        plot,
        Vec2::new(t, damped(t, amplitude, decay, frequency)),
        9.0,
        Color::WHITE,
    );
    formula(
        f,
        &[
            "# DAMPED OSCILLATION",
            "",
            "Y(T) = A E^(-L T) SIN(2 PI F T)",
            "",
            "> A SINE (CYAN) MULTIPLIED BY A DECAYING EXPONENTIAL,",
            "> SO IT SHRINKS INSIDE THE ENVELOPE +-A E^(-L T) (GRAY).",
            "> L IS THE DECAY RATE, F THE FREQUENCY.",
            "",
            "ENVELOPE:  E^(-L T) = E / E^L AFTER 1 SECOND",
            "Q = 2 PI F / L    THE QUALITY FACTOR: TURNS PER DECAY",
            &format!("A = {amplitude:.1}    F = {frequency:.1}    L = {decay:.2}"),
            &format!("AFTER 1 SECOND THE ENVELOPE IS AT {:.2}", (-decay).exp()),
            &format!("Q = {:.2}", TAU * frequency / decay),
            "",
            "> A PENDULUM, A PLUCKED STRING, A SPRING WITH FRICTION.",
        ],
    );
}

/// Mode 3 — the shapes built out of sines, one harmonic at a time.
fn series_page(f: &mut Frame, plot: &Plot, opt: usize, value: f32) {
    let kind = opt % SHAPES.len();
    let harmonics = 1 + (value * 15.0).round() as usize;
    // Eight units of x are two full turns of the angle.
    let angle = |x: f32| x * FRAC_PI_2;
    graph(f, plot, 0.0, 8.0, 600, 5.0, Color::CYAN, |x| {
        wave_series(kind, angle(x), harmonics)
    });
    // The target shape on top, thin: the wiggle left over is the error.
    graph(f, plot, 0.0, 8.0, 800, 2.0, INK, |x| {
        wave_shape(kind, angle(x))
    });
    formula(
        f,
        &[
            "# FOURIER SERIES",
            "",
            "SQUARE    F(X) = 4/PI    SUM SIN((2K-1) X) / (2K-1)",
            "SAWTOOTH  F(X) = 2/PI    SUM (-1)^(K+1) SIN(K X) / K",
            "TRIANGLE  F(X) = 8/PI^2  SUM (-1)^K SIN((2K+1) X) / (2K+1)^2",
            "> K = 1 .. HARMONICS. X IS AN ANGLE: 2 PI IS ONE PERIOD.",
            "",
            "> EVERY PERIODIC WAVE IS A SUM OF SINES AT WHOLE",
            "> MULTIPLES OF ITS BASE FREQUENCY. THE AMPLITUDES",
            "> FALL AS 1, 1/K, 1/K^2: THE SHARPER THE CORNERS,",
            "> THE SLOWER THE SERIES SETTLES.",
            "",
            &format!("{} WAVE, {} HARMONICS", SHAPES[kind], harmonics),
            "",
            "> CYAN: THE SERIES. WHITE: THE WAVE IT ADDS UP TO.",
            "> THE RINGING AT A JUMP IS THE GIBBS PHENOMENON: IT",
            "> NARROWS WITH MORE HARMONICS BUT NEVER GOES AWAY.",
            "> UP/DOWN PICKS THE WAVE, THE SLIDER THE HARMONICS.",
        ],
    );
}

/// Mode 1 — two waves going opposite ways, added.
fn standing_page(f: &mut Frame, plot: &Plot, opt: usize, value: f32) {
    let (amplitude, wavelength) = (0.5, 2.0 + opt as f32);
    // Two wavelengths pass per sweep of the slider, so the wrap-around is seamless.
    let time = value * 2.0 * wavelength / SPEED;
    let k = TAU / wavelength;
    // The envelope the wave bobs inside.
    for sign in [1.0, -1.0] {
        graph(f, plot, 0.0, 8.0, 200, 2.0, Color::GRAY, |x| {
            sign * 2.0 * amplitude * (k * x).sin()
        });
    }
    graph(f, plot, 0.0, 8.0, 400, 5.0, Color::CYAN, |x| {
        standing(x, time, amplitude, wavelength, SPEED)
    });
    // The nodes: the still points on the axis, half a wavelength apart.
    let nodes = (8.0 / (wavelength * 0.5)).floor() as usize;
    for n in 0..=nodes {
        dot(
            f,
            plot,
            Vec2::new(n as f32 * wavelength * 0.5, 0.0),
            6.0,
            Color::YELLOW,
        );
    }
    formula(
        f,
        &[
            "# STANDING WAVE",
            "",
            "Y = 2 A SIN(K X) COS(W T)",
            "",
            "> TWO IDENTICAL WAVES TRAVELLING OPPOSITE WAYS, ADDED:",
            "SIN(A - B) + SIN(A + B) = 2 SIN A COS B",
            "WITH A = K X AND B = W T. THE SUM ONLY BOBS IN PLACE.",
            "",
            "NODES:     SIN(K X) = 0     X = N L / 2        (YELLOW)",
            "ANTINODES: X = (N + 1/2) L / 2                  (2 A)",
            "",
            &format!(
                "L = {wavelength:.0}    A = {amplitude:.1}    2 A = {}",
                2.0 * amplitude
            ),
            "> GRAY: THE ENVELOPE +-2 A SIN(K X). A GUITAR STRING",
            "> HOLDS ONE OF THESE SHAPES: BOTH ENDS ARE NODES.",
        ],
    );
}

/// Mode 0 — the sine moving along.
fn traveling_page(f: &mut Frame, plot: &Plot, opt: usize, value: f32) {
    let (amplitude, wavelength) = (1.0, 2.0 + opt as f32);
    // Two wavelengths pass per sweep of the slider, so the wrap-around is seamless.
    let time = value * 2.0 * wavelength / SPEED;
    graph(f, plot, 0.0, 8.0, 400, 5.0, Color::CYAN, |x| {
        wave(x, time, amplitude, wavelength, SPEED, 0.0)
    });
    // One wavelength, measured from a fixed mark on the axis: the wave is
    // periodic, so a ruler of length L spans one of them wherever it starts.
    let (x0, y0, y1) = (0.3, -1.35, -1.6);
    for x in [x0, x0 + wavelength] {
        seg(
            f,
            plot,
            Vec2::new(x, y0),
            Vec2::new(x, y1),
            2.5,
            Color::YELLOW,
        );
    }
    seg(
        f,
        plot,
        Vec2::new(x0, y1),
        Vec2::new(x0 + wavelength, y1),
        2.5,
        Color::YELLOW,
    );
    // The amplitude at the first crest, and a dot riding it.
    let k = TAU / wavelength;
    let crest = (FRAC_PI_2 + k * SPEED * time) / k;
    let crest = crest + wavelength * ((x0 - crest) / wavelength).ceil();
    seg(
        f,
        plot,
        Vec2::new(crest, 0.0),
        Vec2::new(crest, amplitude),
        4.0,
        Color::MAGENTA,
    );
    dot(f, plot, Vec2::new(crest, amplitude), 8.0, Color::WHITE);
    let (period, speed) = (wavelength / SPEED, SPEED);
    let label = format!("L = {wavelength:.0}");
    let (lx, ly) = plot.pt(Vec2::new(x0 + wavelength * 0.5, y1));
    let x = lx - f.text_width(2.0, &label) * 0.5;
    f.text(x, ly + 6.0, 2.0, &label, Color::YELLOW);
    let label = format!("A = {amplitude:.1}");
    let (lx, ly) = plot.pt(Vec2::new(crest, amplitude * 0.5));
    f.text(lx + 10.0, ly - 7.0, 2.0, &label, Color::MAGENTA);
    formula(
        f,
        &[
            "# TRAVELING SINE WAVE",
            "",
            "Y(X, T) = A SIN(K X - W T + PHI)",
            "",
            "A = AMPLITUDE       L = WAVELENGTH       PHI = PHASE",
            "K = 2 PI / L                    WAVENUMBER",
            "W = 2 PI / T0 = 2 PI F          ANGULAR FREQUENCY",
            "V = W / K = L / T0 = L F        PHASE SPEED",
            "",
            "> A CREST SITS WHERE K X - W T = PI / 2, WHICH MOVES",
            "> FORWARD AT V. MINUS T: THE WAVE TRAVELS +X. PLUS T:",
            "> IT TRAVELS -X.",
            &format!("A = {amplitude:.1}    L = {wavelength:.0}    V = {speed:.1}"),
            &format!(
                "K = {k:.3}    W = {:.3}    T0 = L / V = {period:.2}",
                k * speed
            ),
            "",
            "> YELLOW: ONE WAVELENGTH. MAGENTA: THE AMPLITUDE,",
            "> MEASURED AT A CREST THAT RIDES THE WAVE.",
        ],
    );
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};

    use super::{
        damped, fourier_sawtooth, fourier_square, fourier_triangle, standing, wave, wave_series,
        wave_shape,
    };
    use crate::vector2::close;

    #[test]
    fn a_wave_is_periodic_in_space_and_in_time() {
        let (a, l, v) = (1.5, 3.0, 2.0);
        for k in 0..8 {
            let (x, t) = (k as f32 * 0.7, k as f32 * 0.31);
            assert!(close(
                wave(x, t, a, l, v, 0.0),
                wave(x + l, t, a, l, v, 0.0)
            ));
            // After one period, T0 = L / V, it is back where it was.
            assert!(close(
                wave(x, t, a, l, v, 0.0),
                wave(x, t + l / v, a, l, v, 0.0)
            ));
        }
        // The amplitude is the height of a crest.
        assert!(close(wave(l * 0.25, 0.0, a, l, v, 0.0), a));
    }

    #[test]
    fn a_crest_travels_at_the_phase_speed() {
        let (a, l, v) = (1.0, 4.0, 2.0);
        let crest = l * 0.25;
        assert!(close(wave(crest, 0.0, a, l, v, 0.0), a));
        // Half a second on, the crest has moved V * 0.5.
        assert!(close(wave(crest + v * 0.5, 0.5, a, l, v, 0.0), a));
        // A positive phase shifts the wave back by PHI / K.
        assert!(close(wave(crest - 0.5, 0.0, a, l, v, TAU * 0.5 / l), a));
    }

    #[test]
    fn a_standing_wave_is_two_waves_going_opposite_ways() {
        let (a, l, v) = (1.0, 3.0, 2.0);
        for k in 0..8 {
            let (x, t) = (k as f32 * 1.1, k as f32 * 0.37);
            let opposed = wave(x, t, a, l, v, 0.0) + wave(x, t, a, l, -v, 0.0);
            assert!(close(standing(x, t, a, l, v), opposed));
        }
        // The nodes never move, and the antinodes reach twice the amplitude.
        for n in 0..4 {
            assert!(close(standing(n as f32 * l * 0.5, 0.9, a, l, v), 0.0));
        }
        assert!(close(standing(l * 0.25, 0.0, a, l, v), 2.0 * a));
    }

    #[test]
    fn a_damped_wave_stays_inside_its_envelope() {
        for k in 0..50 {
            let t = k as f32 * 0.2;
            assert!(damped(t, 1.0, 0.3, 2.0).abs() <= (-0.3 * t).exp() + 1e-5);
            // With no decay it is still a plain sine.
            assert!(close(damped(t, 1.0, 0.0, 1.0), (TAU * t).sin()));
        }
    }

    #[test]
    fn the_series_add_up_to_their_waves() {
        // The quarter turn and the eighth, where these sums have exact values.
        assert!((fourier_square(FRAC_PI_2, 400) - 1.0).abs() < 0.01);
        assert!((fourier_sawtooth(FRAC_PI_2, 400) - 0.5).abs() < 0.01);
        assert!((fourier_triangle(FRAC_PI_2, 200) - 1.0).abs() < 2e-3);
        assert!((fourier_triangle(PI / 4.0, 20) - 0.5).abs() < 5e-4);
        // Odd functions, like the waves they build.
        for k in 1..9 {
            let x = k as f32 * 0.3;
            for kind in 0..3 {
                assert!(close(wave_series(kind, x, 30), -wave_series(kind, -x, 30)));
                assert!(close(wave_shape(kind, x), -wave_shape(kind, -x)));
            }
        }
        // More harmonics, closer to the shape (away from the jumps).
        let (x, target) = (PI / 4.0, wave_shape(0, PI / 4.0));
        let (few, many) = (
            (fourier_square(x, 2) - target).abs(),
            (fourier_square(x, 9) - target).abs(),
        );
        assert!(many < few);
    }

    #[test]
    fn the_shapes_are_what_their_names_say() {
        assert!(close(wave_shape(0, 1.0), 1.0) && close(wave_shape(0, -1.0), -1.0));
        assert!(close(wave_shape(0, PI / 4.0), 1.0) && close(wave_shape(0, PI + PI / 4.0), -1.0));
        // The sawtooth rises from -1 to 1 over each turn.
        assert!(close(wave_shape(1, 0.0), 0.0));
        assert!(close(wave_shape(1, FRAC_PI_2), 0.5));
        assert!(close(wave_shape(1, PI), -1.0));
        // The triangle climbs to 1 at a quarter turn and back down.
        assert!(close(wave_shape(2, FRAC_PI_2), 1.0));
        assert!(close(wave_shape(2, PI / 4.0), 0.5));
        assert!(close(wave_shape(2, PI), 0.0));
    }
}
