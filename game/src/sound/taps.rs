//! Answers to what the player does: soft drops for buttons, and small tunes for the powers.
//! They use the notes of the chord that is playing, so they always fit the music.
use super::tone::{fading, sides, Echo, Filter, Noise, Notes, Tone};
use super::Tap;

/// A breath of water that sweeps from one pitch to another.
struct Sweep {
    age: f32,
    seconds: f32,
    from: f32,
    to: f32,
    loud: f32,
    filter: [Filter; 2],
}
/// A drop: a short tone that jumps up.
struct Drop {
    wait: f32,
    phase: f32,
    hertz: f32,
    /// How many times higher it gets each second.
    rise: f32,
    loud: f32,
    fade: f32,
    age: f32,
    sides: [f32; 2],
}

pub struct Taps {
    rate: f32,
    noise: Noise,
    notes: Notes,
    drops: Vec<Drop>,
    sweeps: Vec<Sweep>,
    echo: Echo,
    /// Seconds of silence that are left before nothing has to be made.
    awake: f32,
}
impl Taps {
    pub fn new(rate: f32) -> Self {
        Self { rate, noise: Noise(0x5bd1_e995), notes: Notes::new(rate), drops: Vec::with_capacity(16), sweeps: Vec::with_capacity(6), echo: Echo::new(rate, 2.2), awake: 0.0 }
    }
    fn drop(&mut self, hertz: f32, loud: f32, wait: f32) {
        if self.drops.len() < 16 {
            let side = sides(self.noise.hiss() * 0.2);
            self.drops.push(Drop { wait, phase: 0.0, hertz: hertz * self.noise.between(0.96, 1.05), rise: 9.0, loud, fade: fading(0.13, self.rate), age: 0.0, sides: side });
        }
    }
    fn sweep(&mut self, from: f32, to: f32, seconds: f32, loud: f32) {
        if self.sweeps.len() < 6 {
            self.sweeps.push(Sweep { age: 0.0, seconds, from, to, loud, filter: Default::default() });
        }
    }
    /// Notes one after another.
    fn run(&mut self, tone: Tone, notes: &[f32], loud: f32, gap: f32) {
        for (i, n) in notes.iter().enumerate() {
            self.notes.play_after(tone, *n, loud, 0.25 * (i as f32 - 1.0), 0.0, gap * i as f32);
        }
    }

    pub fn tap(&mut self, t: Tap, chord: [f32; 5]) {
        self.awake = 9.0;
        let [a, b, c, d, e] = chord.map(|n| n + 12.0);
        match t {
            Tap::Press => self.drop(620.0, 0.13, 0.0),
            Tap::Open => {
                self.drop(520.0, 0.1, 0.0);
                self.drop(780.0, 0.1, 0.07);
                self.sweep(300.0, 1100.0, 0.4, 0.07);
            }
            Tap::Back => {
                self.drop(780.0, 0.1, 0.0);
                self.drop(520.0, 0.1, 0.07);
                self.sweep(1000.0, 280.0, 0.4, 0.07);
            }
            // Time slows down until it stands still, and starts again.
            Tap::Pause => {
                self.run(Tone::Glass, &[d, b], 0.075, 0.13);
                self.sweep(900.0, 160.0, 0.7, 0.13);
            }
            Tap::Resume => {
                self.run(Tone::Glass, &[b, d], 0.075, 0.13);
                self.sweep(180.0, 1000.0, 0.55, 0.13);
            }
            Tap::Heal => self.run(Tone::Harp, &[a, c, d, e, c + 12.0], 0.09, 0.075),
            Tap::Breed => {
                self.run(Tone::Thumb, &[c], 0.13, 0.0);
                self.notes.play_after(Tone::Thumb, b, 0.11, -0.6, 0.0, 0.22);
                self.notes.play_after(Tone::Thumb, e, 0.11, 0.6, 0.0, 0.22);
            }
            Tap::Remove => {
                self.run(Tone::Bell, &[c - 12.0, a - 12.0], 0.08, 0.16);
                self.sweep(700.0, 110.0, 0.8, 0.2);
            }
            Tap::Place => {
                for i in 0..5 {
                    self.drop(380.0 + 130.0 * i as f32, 0.09, 0.055 * i as f32);
                }
                self.run(Tone::Thumb, &[a, c, e], 0.08, 0.09);
            }
            Tap::Copy => self.run(Tone::Thumb, &[d, d], 0.1, 0.16),
            // One tone bends into another, like the genes.
            Tap::Edit => {
                self.run(Tone::Glass, &[b, c, b, e], 0.06, 0.09);
                self.notes.play(Tone::Choir, c - 12.0, 0.05, 0.0, 0.9);
            }
            Tap::Keep => self.run(Tone::Bell, &[c, e], 0.075, 0.12),
            Tap::Photo => {
                self.sweep(3400.0, 2600.0, 0.05, 0.5);
                self.sweep(2000.0, 1500.0, 0.09, 0.3);
                self.run(Tone::Glass, &[e + 12.0], 0.035, 0.0);
            }
        }
    }

    pub fn add(&mut self, out: &mut [[f32; 2]]) {
        if self.awake <= 0.0 {
            return;
        }
        self.awake -= out.len() as f32 / self.rate;
        let mut dry = [[0.0f32; 2]; super::BLOCK];
        let dry = &mut dry[..out.len()];
        self.notes.add(dry);
        let dt = 1.0 / self.rate;
        for d in &mut self.drops {
            for o in dry.iter_mut() {
                if d.wait > 0.0 {
                    d.wait -= dt;
                    continue;
                }
                d.age += dt;
                d.phase = (d.phase + d.hertz * (1.0 + d.rise * d.age) * dt).fract();
                d.loud *= d.fade;
                let x = (d.phase * std::f32::consts::TAU).sin() * d.loud * (d.age * 500.0).min(1.0);
                o[0] += x * d.sides[0];
                o[1] += x * d.sides[1];
            }
        }
        self.drops.retain(|d| d.loud > 1e-4);
        for s in &mut self.sweeps {
            let t = s.age / s.seconds;
            for f in &mut s.filter {
                f.tune(s.from * (s.to / s.from).powf(t.min(1.0)), 2.0, self.rate);
            }
            for o in dry.iter_mut() {
                s.age += dt;
                let t = (s.age / s.seconds).min(1.0);
                let loud = (t * std::f32::consts::PI).sin() * s.loud;
                for (o, f) in o.iter_mut().zip(&mut s.filter) {
                    *o += f.run(self.noise.hiss())[1] * loud;
                }
            }
        }
        self.sweeps.retain(|s| s.age < s.seconds);
        for (o, d) in out.iter_mut().zip(dry) {
            let e = self.echo.run(*d);
            o[0] += d[0] + e[0] * 0.3;
            o[1] += d[1] + e[1] * 0.3;
        }
    }
}
