//! Music that is made up as the world goes on. Each part belongs to something that lives:
//! the harp to the plants, the wood to the grazers, the cello to the hunters and the glass to the
//! simplest cells. Without them only a deep tone and a lonely bell are left.
use super::tone::{pitch, saw, smooth, Echo, Filter, Noise, Notes, Tone};
use super::{Event, Scene};

/// Seconds for an eighth note.
const EIGHTH: f32 = 0.46;
/// Eighths until the next chord.
const SPAN: u32 = 16;

struct Chord {
    bass: f32,
    notes: [f32; 5],
    /// Chords that can follow in bright times, then in dark ones.
    next: [&'static [usize]; 2],
}
/// All chords share the notes of D major, so any of them can follow while the mood turns.
const CHORDS: [Chord; 8] = [
    Chord { bass: 38.0, notes: [54.0, 57.0, 61.0, 64.0, 69.0], next: [&[1, 2, 4, 7], &[1, 2]] }, // D, open
    Chord { bass: 43.0, notes: [55.0, 59.0, 62.0, 66.0, 69.0], next: [&[0, 4, 6, 3], &[2, 3]] }, // G
    Chord { bass: 35.0, notes: [54.0, 57.0, 62.0, 64.0, 69.0], next: [&[1, 3, 7], &[1, 3, 5]] }, // B minor
    Chord { bass: 40.0, notes: [55.0, 59.0, 62.0, 66.0, 71.0], next: [&[4, 1, 7], &[2, 5]] },    // E minor
    Chord { bass: 45.0, notes: [55.0, 59.0, 62.0, 64.0, 69.0], next: [&[0, 1, 6], &[2, 1]] },    // A, waiting
    Chord { bass: 42.0, notes: [57.0, 61.0, 64.0, 66.0, 73.0], next: [&[1, 2], &[1, 2]] },       // F sharp minor
    Chord { bass: 42.0, notes: [57.0, 62.0, 64.0, 69.0, 74.0], next: [&[1, 3, 7], &[2, 1]] },    // D over F sharp
    Chord { bass: 43.0, notes: [59.0, 61.0, 66.0, 69.0, 73.0], next: [&[0, 4, 6], &[2, 5]] },    // G, floating
];
/// Five notes that sit well on every chord above.
const SCALE: [f32; 5] = [62.0, 64.0, 66.0, 69.0, 71.0];
fn step_of(n: i32) -> f32 {
    SCALE[n.rem_euclid(5) as usize] + 12.0 * n.div_euclid(5) as f32
}

/// One long note of the strings behind everything.
#[derive(Clone, Copy)]
struct Pad {
    step: f32,
    phase: [f32; 3],
    /// How loud it is, and whether it is still wanted.
    loud: f32,
    on: bool,
    dark: [Filter; 2],
    level: f32,
}

pub struct Music {
    rate: f32,
    noise: Noise,
    notes: Notes,
    pads: Vec<Pad>,
    echo: Echo,
    chord: usize,
    /// Eighths since the start, and samples until the next.
    count: u32,
    wait: f32,
    /// A short tune of its own for each world: steps on the scale, or rests.
    tune: [Option<i32>; 16],
    seed: u32,
    /// How far things are in full bloom, and how much of that is left after a loss.
    bloom: f32,
    calm: f32,
    last_new: u32,
    last_loss: u32,
    turn: f32,
}
impl Music {
    pub fn new(rate: f32) -> Self {
        let mut m = Self {
            rate,
            noise: Noise(0x9e37_79b9),
            notes: Notes::new(rate),
            pads: Vec::with_capacity(20),
            echo: Echo::new(rate, 5.5),
            chord: 2,
            count: 0,
            wait: rate * 0.5,
            tune: [None; 16],
            seed: 0,
            bloom: 0.0,
            calm: 0.0,
            last_new: 0,
            last_loss: 0,
            turn: 0.0,
        };
        m.compose(1);
        m
    }
    /// Makes up the tune of a world.
    fn compose(&mut self, seed: u32) {
        self.seed = seed;
        let mut n = Noise(seed.wrapping_mul(2_654_435_761) | 1);
        for _ in 0..8 {
            n.roll();
        }
        let mut at = (n.roll() * 5.0) as i32 + 3;
        for i in 0..16 {
            // Notes fall on the beat more often than beside it, and the second half answers the first.
            let often = if i % 4 == 0 { 0.9 } else if i % 2 == 0 { 0.6 } else { 0.28 };
            let step = [-2, -1, -1, 1, 1, 2, 3][(n.roll() * 7.0) as usize % 7];
            at = (at + step).clamp(0, 10);
            self.tune[i] = (n.roll() < often).then_some(at);
            if i >= 8 && n.roll() < 0.5 {
                self.tune[i] = self.tune[i - 8];
            }
        }
    }

    /// Something happened that the music answers.
    pub fn event(&mut self, e: &Event) {
        let chord = CHORDS[self.chord].notes;
        match e {
            Event::NewSpecies if self.count > self.last_new + 14 && self.calm < 0.3 => {
                self.last_new = self.count;
                // Three rising notes.
                for (i, n) in [chord[2], chord[3], chord[4]].into_iter().enumerate() {
                    self.notes.play_after(Tone::Glass, n + 12.0, 0.055, 0.3 * i as f32 - 0.3, 0.0, 0.16 * i as f32);
                }
            }
            Event::Loss(size) if *size > 0.15 && self.count > self.last_loss + 14 => {
                self.last_loss = self.count;
                let loud = 0.07 + 0.09 * size;
                for (i, n) in [71.0, 66.0, 62.0, 59.0].into_iter().take(if *size > 0.5 { 4 } else { 2 }).enumerate() {
                    self.notes.play_after(Tone::Bell, n, loud, 0.2 - 0.13 * i as f32, 0.0, 0.75 * i as f32);
                }
                if *size > 0.5 {
                    self.notes.play(Tone::Bass, 35.0, 0.08, 0.0, 5.0);
                }
            }
            _ => {}
        }
    }
    fn eighth(&mut self, s: &Scene) {
        let dead = s.life <= 0.0;
        let bloom = self.bloom * (1.0 - 0.9 * self.calm);
        let beat = self.count % SPAN;
        if beat == 0 {
            let dark = dead || self.calm > 0.25 || self.noise.roll() < 0.45 * s.kinds[2] * s.kinds[2];
            let list = CHORDS[self.chord].next[usize::from(dark)];
            self.chord = list[(self.noise.roll() * list.len() as f32) as usize % list.len()];
            if dead {
                self.chord = 2;
            }
            self.strings(bloom, dead);
            let hold = EIGHTH * SPAN as f32 - 1.2;
            let bass = CHORDS[self.chord].bass;
            self.notes.play(Tone::Bass, bass, if dead { 0.034 } else { 0.04 + 0.035 * bloom }, 0.0, hold);
            // The cello sings when hunters are about.
            let hunt = s.kinds[2] * smooth(0.3, 0.65, bloom);
            if self.noise.roll() < 0.35 + 0.6 * hunt {
                let n = CHORDS[self.chord].notes[(self.noise.roll() * 3.0) as usize];
                self.notes.play(Tone::Cello, n - 12.0, 0.11 * hunt, -0.35, hold * 0.45);
                let n = CHORDS[self.chord].notes[1 + (self.noise.roll() * 3.0) as usize];
                self.notes.play_after(Tone::Cello, n - 12.0, 0.085 * hunt, 0.25, hold * 0.45, hold * 0.5);
            }
        }
        if self.count % 256 == 128 {
            // The tune changes slowly, as everything here does.
            let i = (self.noise.roll() * 16.0) as usize % 16;
            self.tune[i] = self.tune[i].map(|n| (n + if self.noise.roll() < 0.5 { 1 } else { -1 }).clamp(0, 10));
        }
        let chord = CHORDS[self.chord].notes;
        if dead || bloom < 0.1 {
            // Almost nothing lives: a bell now and then, alone.
            if beat % 8 == 0 && self.noise.roll() < 0.4 {
                let n = [59.0, 62.0, 66.0, 69.0, 71.0][(self.noise.roll() * 5.0) as usize % 5];
                let pan = self.noise.hiss() * 0.4;
                self.notes.play(Tone::Bell, n, 0.085, pan, 0.0);
            }
            if dead {
                return;
            }
        }
        // Notes are never quite even, so it sounds played and not counted.
        let touch = self.noise.between(0.75, 1.0) * if beat % 4 == 0 { 1.0 } else { 0.8 };
        // The harp of the plants carries the tune, and fills it in when they thrive.
        let plants = s.kinds[0] * smooth(0.12, 0.45, bloom);
        let phrase = self.count / 16 % 4;
        let turn = [0, 0, 1, -1][phrase as usize];
        match self.tune[(self.count % 16) as usize] {
            Some(n) if phrase < 3 || beat < 8 => {
                let mut note = step_of(n + turn);
                if beat % 8 == 0 {
                    // Strong beats sit on the chord.
                    note = chord.iter().flat_map(|c| [*c, c + 12.0]).min_by(|a, b| (a - note).abs().total_cmp(&(b - note).abs())).unwrap_or(note);
                }
                self.notes.play(Tone::Harp, note, 0.2 * plants * touch, 0.25, 0.0);
            }
            _ => {
                if self.noise.roll() < 0.75 * smooth(0.45, 0.9, bloom) * s.kinds[0] {
                    let n = chord[(self.count as usize * 3 + phrase as usize) % 5];
                    self.notes.play(Tone::Harp, n, 0.1 * plants * touch, -0.3, 0.0);
                }
            }
        }
        // The wood of the grazers walks below it.
        let graze = s.kinds[1] * smooth(0.28, 0.6, bloom);
        let walk = [1.0, 0.0, 0.0, 0.7, 0.0, 0.0, 0.8, 0.0, 0.0, 0.6, 0.0, 0.0, 0.9, 0.0, 0.5, 0.0][beat as usize];
        if walk > 0.0 && self.noise.roll() < 0.9 {
            let n = chord[[0, 2, 1, 3][(beat / 3 + phrase) as usize % 4]];
            self.notes.play(Tone::Wood, n, 0.2 * graze * walk * touch, -0.45, 0.0);
        }
        // The simplest cells are glints of glass.
        let glint = s.kinds[3] * smooth(0.03, 0.3, bloom);
        if self.noise.roll() < 0.05 + 0.11 * glint {
            let n = step_of((self.noise.roll() * 6.0) as i32 + 6);
            let pan = self.noise.hiss() * 0.8;
            self.notes.play(Tone::Glass, n, 0.085 * glint * touch, pan, 0.0);
        }
    }
    /// The strings move to a new chord.
    fn strings(&mut self, bloom: f32, dead: bool) {
        for p in &mut self.pads {
            p.on = false;
        }
        let many = if dead { 0 } else { (1.0 + bloom * 6.5) as usize };
        // From the middle outward, so few voices still make a chord.
        for (rank, i) in [1, 3, 0, 4, 2].into_iter().enumerate().take(many.min(5)) {
            self.string(CHORDS[self.chord].notes[i], 0.074 - 0.006 * rank as f32);
        }
        // In full bloom a high voice joins.
        let high = smooth(0.6, 0.95, bloom);
        if high > 0.05 {
            self.string(CHORDS[self.chord].notes[4] + 12.0, 0.03 * high);
            self.string(CHORDS[self.chord].notes[2] + 12.0, 0.024 * high);
        }
    }
    fn string(&mut self, note: f32, level: f32) {
        if self.pads.len() == 20 {
            self.pads.remove(0);
        }
        let phase = [self.noise.roll(), self.noise.roll(), self.noise.roll()];
        self.pads.push(Pad { step: pitch(note) / self.rate, phase, loud: 0.0, on: true, dark: Default::default(), level });
    }

    /// Adds the next moment of music.
    pub fn add(&mut self, s: &Scene, out: &mut [[f32; 2]]) {
        if s.seed != self.seed {
            self.compose(s.seed);
        }
        let n = out.len() as f32;
        // Growth is slow and loss is quick.
        let ease = |seconds: f32| 1.0 - (-n / (seconds * self.rate)).exp();
        self.bloom += (s.life - self.bloom) * ease(if s.life > self.bloom { 6.0 } else { 2.5 });
        self.calm += (s.loss - self.calm) * ease(if s.loss > self.calm { 1.2 } else { 6.0 });
        self.wait -= n;
        if self.wait <= 0.0 {
            self.wait += EIGHTH * self.rate;
            self.eighth(s);
            self.count += 1;
        }
        let mut dry = [[0.0f32; 2]; super::BLOCK];
        let dry = &mut dry[..out.len()];
        self.turn = (self.turn + n / self.rate * 0.045).fract();
        let bloom = self.bloom * (1.0 - 0.9 * self.calm);
        // Deep water swallows the bright part of the sound.
        let open = (420.0 + 1500.0 * bloom * bloom + 180.0 * (self.turn * std::f32::consts::TAU).sin()) * (1.0 - 0.45 * s.depth);
        let (rise, fall) = (1.0 / (2.6 * self.rate), 1.0 / (4.2 * self.rate));
        for p in &mut self.pads {
            for f in &mut p.dark {
                f.tune(open + p.step * self.rate * 0.6, 0.75, self.rate);
            }
            for o in dry.iter_mut() {
                p.loud = (p.loud + if p.on { rise } else { -fall }).clamp(0.0, 1.0);
                let [a, b, c] = [saw(&mut p.phase[0], p.step * 0.9971), saw(&mut p.phase[1], p.step), saw(&mut p.phase[2], p.step * 1.0031)];
                let loud = p.loud * p.loud * p.level;
                o[0] += p.dark[0].run(a + 0.6 * b + 0.25 * c)[0] * loud;
                o[1] += p.dark[1].run(0.25 * a + 0.6 * b + c)[0] * loud;
            }
        }
        self.pads.retain(|p| p.on || p.loud > 0.0);
        self.notes.add(dry);
        for (o, d) in out.iter_mut().zip(dry) {
            let e = self.echo.run(*d);
            o[0] += d[0] * 0.8 + e[0] * 0.42;
            o[1] += d[1] * 0.8 + e[1] * 0.42;
        }
    }
}
