//! The building blocks of every sound: oscillators, filters, plucked notes and the echo of a large space.
use std::f32::consts::{PI, TAU};

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// The frequency of a note, where 69 is the A at 440 Hz and 12 steps are an octave.
pub fn pitch(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
}
/// How loud a sound is left and right, for a place from -1 to 1.
pub fn sides(pan: f32) -> [f32; 2] {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
    [a.cos(), a.sin()]
}
/// What to multiply with at each sample so that a sound has all but died away after `seconds`.
pub fn fading(seconds: f32, rate: f32) -> f32 {
    (-6.9 / (seconds * rate)).exp()
}

/// Random numbers, quick enough for one per sample.
pub struct Noise(pub u32);
impl Noise {
    /// From 0 to 1.
    pub fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    /// From -1 to 1.
    pub fn hiss(&mut self) -> f32 {
        self.roll() * 2.0 - 1.0
    }
    pub fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.roll()
    }
}

/// A filter that gives what is below, around and above a frequency.
#[derive(Clone, Copy, Default)]
pub struct Filter {
    a: f32,
    b: f32,
    g: f32,
    k: f32,
}
impl Filter {
    pub fn tune(&mut self, hertz: f32, narrow: f32, rate: f32) {
        self.g = (PI * (hertz / rate).min(0.45)).tan();
        self.k = 1.0 / narrow;
    }
    /// Low, middle and high.
    pub fn run(&mut self, x: f32) -> [f32; 3] {
        // The tiny offset keeps silence from becoming numbers that processors are slow with.
        let high = (x + 1e-18 - (self.g + self.k) * self.a - self.b) / (1.0 + self.g * (self.g + self.k));
        let mid = self.g * high + self.a;
        let low = self.g * mid + self.b;
        self.a = self.g * high + mid;
        self.b = self.g * mid + low;
        [low, mid * self.k, high]
    }
}

/// A sawtooth wave without the harsh overtones of a naive one. `phase` runs from 0 to 1.
pub fn saw(phase: &mut f32, step: f32) -> f32 {
    *phase += step;
    if *phase >= 1.0 {
        *phase -= 1.0;
    }
    let p = *phase;
    let edge = if p < step {
        let t = p / step;
        t + t - t * t - 1.0
    } else if p > 1.0 - step {
        let t = (p - 1.0) / step;
        t * t + t + t + 1.0
    } else {
        0.0
    };
    2.0 * p - 1.0 - edge
}

/// The instruments that play single notes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone {
    Harp,
    Wood,
    Glass,
    Bell,
    /// Swells and holds until its time is over.
    Cello,
    Bass,
    Piano,
    /// Short metal tongues over a wooden box.
    Thumb,
    Flute,
    /// Voices without words, far away.
    Choir,
    Drum,
}
/// Overtones: how many times the frequency, how loud, and the seconds they ring.
type Overtones = [(f32, f32, f32); 6];
impl Tone {
    fn overtones(self) -> Overtones {
        let none = (1.0, 0.0, 0.1);
        match self {
            Tone::Harp => [(1.0, 1.0, 3.4), (2.0, 0.34, 2.0), (3.0, 0.15, 1.1), (4.01, 0.06, 0.6), none, none],
            Tone::Wood => [(1.0, 1.0, 1.3), (3.98, 0.2, 0.32), (9.2, 0.04, 0.09), none, none, none],
            Tone::Glass => [(1.0, 0.8, 5.5), (2.76, 0.16, 2.6), (5.4, 0.05, 1.2), none, none, none],
            Tone::Bell => [(1.0, 1.0, 7.0), (2.0, 0.32, 4.4), (3.0, 0.13, 2.4), (4.02, 0.05, 1.4), none, none],
            Tone::Cello => [(1.0, 1.0, 0.0), (2.0, 0.55, 0.0), (3.0, 0.34, 0.0), (4.0, 0.16, 0.0), (5.0, 0.09, 0.0), (6.0, 0.05, 0.0)],
            Tone::Bass => [(1.0, 1.0, 0.0), (2.0, 0.42, 0.0), (3.0, 0.16, 0.0), (4.0, 0.05, 0.0), none, none],
            Tone::Piano => [(1.0, 1.0, 3.6), (2.0, 0.46, 2.4), (3.0, 0.2, 1.5), (4.01, 0.11, 1.0), (5.03, 0.05, 0.6), (6.06, 0.025, 0.4)],
            Tone::Thumb => [(1.0, 1.0, 1.7), (2.0, 0.12, 0.7), (5.95, 0.13, 0.16), (9.8, 0.03, 0.06), none, none],
            Tone::Flute => [(1.0, 1.0, 0.0), (2.0, 0.16, 0.0), (3.0, 0.07, 0.0), (4.0, 0.015, 0.0), none, none],
            Tone::Choir => [(1.0, 0.7, 0.0), (1.004, 0.6, 0.0), (2.0, 0.42, 0.0), (2.993, 0.3, 0.0), (4.0, 0.1, 0.0), (5.01, 0.06, 0.0)],
            Tone::Drum => [(1.0, 1.0, 0.55), (1.59, 0.35, 0.28), (2.14, 0.16, 0.18), (3.6, 0.06, 0.07), none, none],
        }
    }
    /// Seconds to rise, and to fade once a held note ends.
    fn edges(self) -> (f32, f32) {
        match self {
            Tone::Harp | Tone::Wood => (0.004, 0.0),
            Tone::Glass => (0.018, 0.0),
            Tone::Bell => (0.012, 0.0),
            Tone::Cello => (1.7, 2.6),
            Tone::Bass => (1.4, 3.2),
            Tone::Piano | Tone::Thumb | Tone::Drum => (0.004, 0.0),
            Tone::Flute => (0.16, 0.5),
            Tone::Choir => (1.6, 2.4),
        }
    }
}

/// One note as it sounds.
#[derive(Clone, Copy)]
struct Voice {
    phase: [f32; 6],
    step: [f32; 6],
    level: [f32; 6],
    fade: [f32; 6],
    age: f32,
    rise: f32,
    /// When a held note ends, and how long that takes.
    end: f32,
    release: f32,
    sway: f32,
    /// How much higher a drum is in the moment it is hit.
    drop: f32,
    sides: [f32; 2],
}
impl Voice {
    fn left(&self) -> f32 {
        self.level.iter().sum()
    }
}
/// All single notes that sound at the moment.
pub struct Notes {
    rate: f32,
    voices: Vec<Voice>,
}
const MOST: usize = 56;
impl Notes {
    pub fn new(rate: f32) -> Self {
        Self { rate, voices: Vec::with_capacity(MOST) }
    }
    /// `hold` is how many seconds a cello or bass note lasts. The others ring by themselves.
    pub fn play(&mut self, tone: Tone, note: f32, loud: f32, pan: f32, hold: f32) {
        self.play_after(tone, note, loud, pan, hold, 0.0);
    }
    /// The same, but it begins only after `wait` seconds.
    pub fn play_after(&mut self, tone: Tone, note: f32, loud: f32, pan: f32, hold: f32, wait: f32) {
        if loud < 0.002 {
            return;
        }
        let hertz = pitch(note);
        // High notes ring shorter, as on real strings.
        let short = (hertz / 440.0).powf(-0.35).clamp(0.5, 1.6);
        let (rise, release) = tone.edges();
        let held = release > 0.0;
        let mut v = Voice {
            phase: [0.0; 6],
            step: [0.0; 6],
            level: [0.0; 6],
            fade: [1.0; 6],
            age: -wait,
            rise,
            end: if held { hold } else { f32::MAX },
            release,
            sway: match tone {
                Tone::Cello => 0.003,
                Tone::Flute => 0.0035,
                Tone::Choir => 0.0045,
                _ => 0.0,
            },
            drop: if tone == Tone::Drum { 0.9 } else { 0.0 },
            sides: sides(pan),
        };
        for (i, (times, level, ring)) in tone.overtones().into_iter().enumerate() {
            v.step[i] = hertz * times / self.rate;
            v.level[i] = if v.step[i] < 0.4 { level * loud } else { 0.0 };
            if !held {
                v.fade[i] = fading(ring * short, self.rate);
            }
        }
        if self.voices.len() == MOST {
            // The quietest makes room.
            if let Some(n) = (0..MOST).min_by(|a, b| self.voices[*a].left().total_cmp(&self.voices[*b].left())) {
                self.voices.swap_remove(n);
            }
        }
        self.voices.push(v);
    }
    /// Adds all notes to these samples, left and right in turn.
    pub fn add(&mut self, out: &mut [[f32; 2]]) {
        let dt = 1.0 / self.rate;
        for v in &mut self.voices {
            for o in out.iter_mut() {
                v.age += dt;
                if v.age < 0.0 {
                    continue;
                }
                let mut loud = smooth(0.0, v.rise, v.age);
                if v.age > v.end {
                    loud *= 1.0 - smooth(0.0, v.release, v.age - v.end);
                }
                let sway = if v.drop > 0.0 {
                    1.0 + v.drop * (-v.age * 38.0).exp()
                } else if v.sway > 0.0 { 1.0 + v.sway * smooth(0.6, 2.0, v.age) * (v.age * TAU * 4.7).sin() } else { 1.0 };
                let mut x = 0.0;
                for i in 0..6 {
                    if v.level[i] > 1e-5 {
                        v.phase[i] = (v.phase[i] + v.step[i] * sway).fract();
                        x += (v.phase[i] * TAU).sin() * v.level[i];
                        v.level[i] *= v.fade[i];
                    }
                }
                o[0] += x * loud * v.sides[0];
                o[1] += x * loud * v.sides[1];
            }
        }
        self.voices.retain(|v| v.left() > 2e-4 && (v.end == f32::MAX || v.age < v.end + v.release));
    }
}

/// The echo of a large, dark space.
pub struct Echo {
    lines: [Vec<f32>; 8],
    at: usize,
    length: [f32; 8],
    keep: [f32; 8],
    dull: [f32; 8],
    soften: f32,
    turn: f32,
    rate: f32,
}
impl Echo {
    pub fn new(rate: f32, seconds: f32) -> Self {
        let length = [1867.0, 2251.0, 2707.0, 3203.0, 3761.0, 4397.0, 5003.0, 5717.0].map(|n: f32| n * rate / 48_000.0);
        Self {
            lines: std::array::from_fn(|_| vec![0.0; (length[7] as usize + 64).next_power_of_two()]),
            at: 0,
            keep: length.map(|n| (-6.9 * n / (seconds * rate)).exp()),
            length,
            dull: [0.0; 8],
            soften: 1.0 - (-TAU * 3200.0 / rate).exp(),
            turn: 0.0,
            rate,
        }
    }
    pub fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        let mask = self.lines[0].len() - 1;
        self.turn = (self.turn + 0.31 / self.rate).fract();
        let mut out = [0.0; 8];
        for i in 0..8 {
            // The walls move a little, so no single tone rings on.
            let wave = (self.turn + i as f32 / 8.0).fract() * 4.0 - 2.0;
            let far = self.length[i] + 9.0 * (1.0 - wave.abs());
            let whole = far as usize;
            let part = far - whole as f32;
            let read = |d: usize| self.lines[i][(self.at + mask + 1 - d) & mask];
            let v = read(whole) * (1.0 - part) + read(whole + 1) * part;
            self.dull[i] += (v - self.dull[i]) * self.soften + 1e-18;
            out[i] = self.dull[i] * self.keep[i];
        }
        let all = out.iter().sum::<f32>() * 0.25;
        for i in 0..8 {
            self.lines[i][self.at] = out[i] - all + x[i & 1] * 0.35;
        }
        self.at = (self.at + 1) & mask;
        [out[0] + out[2] - out[4] + out[6], out[1] - out[3] + out[5] + out[7]]
    }
}
