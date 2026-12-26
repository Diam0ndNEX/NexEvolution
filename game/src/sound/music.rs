//! Music that is made up as the world goes on. Each part belongs to something that lives:
//! the harp to the plants, the wood to the grazers, the cello to the hunters and the glass to the
//! simplest cells. Without them only a deep tone and a lonely bell are left. Each part of the sea has
//! its own chords, pace and instruments for them, from `places.rs`.
use super::places::{melody, style, Style, ALARM};
use super::tone::{pitch, saw, smooth, Echo, Filter, Noise, Notes, Tone};
use super::{Event, Place, Scene};

/// Eighths until the next chord.
const SPAN: u32 = 16;
/// Seconds to be somewhere before its music begins.
const ARRIVE: f32 = 5.0;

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
    /// Whose music is playing, and for how many seconds the player has been somewhere else.
    place: Place,
    away: f32,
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
    night: f32,
    danger: f32,
    bright: f32,
    wet: f32,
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
            place: Place::Open,
            away: 0.0,
            chord: style(Place::Open).home,
            count: 0,
            wait: rate * 0.5,
            tune: [None; 16],
            seed: 0,
            bloom: 0.0,
            calm: 0.0,
            night: 0.0,
            danger: 0.0,
            bright: 1.0,
            wet: 0.42,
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

    fn style(&self) -> &'static Style {
        style(self.place)
    }
    /// The notes that fit right now.
    pub fn chord(&self) -> [f32; 5] {
        self.style().chords[self.chord].notes
    }
    /// Begins the music of another place, when the time has come.
    fn travel(&mut self, s: &Scene) {
        // Leaving or entering the menus is quick. Inside a world, a chord always ends first.
        let menu = s.place == Place::Menu || self.place == Place::Menu;
        let (rest, seconds) = if menu { (4, 0.0) } else { (SPAN, ARRIVE) };
        if s.place != self.place && self.count % rest == 0 && (self.away >= seconds || self.count == 0) {
            self.place = s.place;
            self.away = 0.0;
            self.chord = self.style().home;
            // All tunes begin at their beginning.
            self.count = self.count.next_multiple_of(24 * SPAN);
        } else if self.count % SPAN == 0 {
            let dead = s.life <= 0.0;
            let dark = dead || self.calm > 0.25 || self.noise.roll() < (0.45 * s.kinds[2] * s.kinds[2]).max(self.danger * 0.8);
            let list = self.style().chords[self.chord].next[usize::from(dark)];
            self.chord = list[(self.noise.roll() * list.len() as f32) as usize % list.len()];
            if dead {
                self.chord = self.style().home;
            }
        }
    }

    /// Something happened that the music answers.
    pub fn event(&mut self, e: &Event) {
        let chord = self.chord();
        let st = self.style();
        match e {
            Event::NewSpecies if self.count > self.last_new + 14 && self.calm < 0.3 => {
                self.last_new = self.count;
                // Three rising notes.
                for (i, n) in [chord[2], chord[3], chord[4]].into_iter().enumerate() {
                    self.notes.play_after(Tone::Glass, n + 12.0, 0.055, 0.3 * i as f32 - 0.3, 0.0, 0.16 * i as f32);
                }
            }
            Event::Joined => {
                // Two voices that start far apart and meet.
                for (from, pan) in [(0, -0.6), (4, 0.6)] {
                    self.notes.play(Tone::Glass, chord[from] + 12.0, 0.07, pan, 0.0);
                    self.notes.play_after(Tone::Bell, chord[from / 4 + 1], 0.08, pan * 0.5, 0.0, 0.5);
                    self.notes.play_after(Tone::Bell, chord[2], 0.09, 0.0, 0.0, 1.0);
                }
                self.notes.play_after(Tone::Choir, chord[2], 0.09, 0.0, 3.0, 0.8);
                self.notes.play_after(Tone::Choir, chord[4], 0.05, 0.0, 3.0, 1.0);
            }
            // A half step that rubs, quick and dry.
            Event::Outbreak => {
                for i in 0..6 {
                    let n = chord[4] + 12.0 + [0.0, 1.0][i % 2] - (i / 2) as f32;
                    self.notes.play_after(Tone::Glass, n, 0.05, 0.4 - 0.16 * i as f32, 0.0, 0.11 * i as f32);
                }
                self.notes.play_after(Tone::Bass, st.chords[st.home].bass + 1.0, 0.05, 0.0, 2.5, 0.2);
            }
            // A question and its answer.
            Event::Bond => {
                for (i, (n, pan)) in [(chord[1], -0.5), (chord[3], -0.4), (chord[2], 0.5), (chord[4], 0.4)].into_iter().enumerate() {
                    self.notes.play_after(Tone::Bell, n + 12.0, 0.06, pan, 0.0, 0.22 * i as f32 + if i > 1 { 0.3 } else { 0.0 });
                }
            }
            Event::Loss(size) if *size > 0.15 && self.count > self.last_loss + 14 => {
                self.last_loss = self.count;
                let loud = 0.07 + 0.09 * size;
                for (i, n) in [st.scale[4], st.scale[2], st.scale[0], st.scale[4] - 12.0].into_iter().take(if *size > 0.5 { 4 } else { 2 }).enumerate() {
                    self.notes.play_after(Tone::Bell, n, loud, 0.2 - 0.13 * i as f32, 0.0, 0.75 * i as f32);
                }
                if *size > 0.5 {
                    self.notes.play(Tone::Bass, st.chords[st.home].bass, 0.08, 0.0, 5.0);
                }
            }
            _ => {}
        }
    }
    fn eighth(&mut self, s: &Scene) {
        let dead = s.life <= 0.0;
        let bloom = self.bloom * (1.0 - 0.9 * self.calm);
        self.travel(s);
        let st = self.style();
        let chord = self.chord();
        let beat = self.count % SPAN;
        if beat == 0 {
            self.strings(bloom, dead);
            let hold = st.eighth * SPAN as f32 - 1.2;
            let bass = st.chords[self.chord].bass;
            self.notes.play(Tone::Bass, bass, if dead { 0.034 } else { 0.04 + 0.035 * bloom }, 0.0, hold);
            // The cello sings when hunters are about.
            let hunt = s.kinds[2] * smooth(0.3, 0.65, bloom);
            if self.noise.roll() < 0.35 + 0.6 * hunt {
                let n = chord[(self.noise.roll() * 3.0) as usize];
                self.notes.play(Tone::Cello, n - 12.0, 0.11 * hunt, -0.35, hold * 0.45);
                let n = chord[1 + (self.noise.roll() * 3.0) as usize];
                self.notes.play_after(Tone::Cello, n - 12.0, 0.085 * hunt, 0.25, hold * 0.45, hold * 0.5);
            }
            // A slow voice that sings two notes.
            let (tone, loud, often) = st.song;
            let loud = loud * smooth(0.2, 0.7, bloom) * (1.0 + 0.3 * self.night);
            if !dead && self.noise.roll() < often {
                let first = 2 + (self.noise.roll() * 3.0) as usize;
                let up = if tone == Tone::Flute { 12.0 } else { 0.0 };
                let wait = st.eighth * 4.0;
                self.notes.play_after(tone, chord[first] + up, loud, 0.35, hold * 0.4, wait);
                self.notes.play_after(tone, chord[first - 1] + up, loud * 0.85, 0.2, hold * 0.35, wait + hold * 0.42);
            }
        }
        let pulse = smooth(0.15, 0.5, bloom);
        let hit = (st.drum[beat as usize] * pulse * (1.0 - 0.5 * self.night)).max(ALARM[beat as usize] * smooth(0.1, 0.7, self.danger));
        if hit > 0.0 {
            self.notes.play(Tone::Drum, 38.0, 0.32 * hit, -0.05, 0.0);
        }
        if self.danger > 0.2 && beat % 2 == 0 {
            // Low wood that keeps coming nearer.
            let n = st.chords[self.chord].bass + if beat % 8 == 6 { 13.0 } else { 12.0 };
            self.notes.play(Tone::Wood, n, 0.17 * self.danger, 0.15, 0.0);
        }
        if self.place == Place::Menu {
            return self.piano(beat as usize);
        }
        if self.count % 256 == 128 {
            // The tune changes slowly, as everything here does.
            let i = (self.noise.roll() * 16.0) as usize % 16;
            self.tune[i] = self.tune[i].map(|n| (n + if self.noise.roll() < 0.5 { 1 } else { -1 }).clamp(0, 10));
        }
        if dead || bloom < 0.1 {
            // Almost nothing lives: a bell now and then, alone.
            if beat % 8 == 0 && self.noise.roll() < 0.4 {
                let n = [st.scale[4] - 12.0, st.scale[0], st.scale[2], st.scale[3], st.scale[4]][(self.noise.roll() * 5.0) as usize % 5];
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
        let plants = s.kinds[0] * smooth(0.12, 0.45, bloom) * (1.0 - 0.3 * self.night);
        // At night only some of the notes stay awake.
        let sleeps = beat % 8 != 0 && self.noise.roll() > st.notes * (1.0 - 0.45 * self.night);
        let phrase = self.count / 16 % 4;
        let turn = [0, 0, 1, -1][phrase as usize];
        match self.tune[(self.count % 16) as usize] {
            _ if sleeps => {}
            Some(n) if phrase < 3 || beat < 8 => {
                let mut note = st.step(n + turn + st.lift);
                if beat % 8 == 0 {
                    // Strong beats sit on the chord.
                    note = chord.iter().flat_map(|c| [*c, c + 12.0]).min_by(|a, b| (a - note).abs().total_cmp(&(b - note).abs())).unwrap_or(note);
                }
                let loud = 0.2 * plants * touch;
                self.notes.play(st.lead, note, loud, 0.25, 0.0);
                if st.answer > 0.0 {
                    self.notes.play_after(st.lead, note, loud * 0.42, -0.6, 0.0, st.answer * st.eighth);
                    self.notes.play_after(st.lead, note, loud * 0.18, 0.7, 0.0, 2.0 * st.answer * st.eighth);
                }
            }
            _ => {
                if self.noise.roll() < 0.75 * smooth(0.45, 0.9, bloom) * s.kinds[0] {
                    let n = chord[(self.count as usize * 3 + phrase as usize) % 5];
                    self.notes.play(st.lead, n, 0.1 * plants * touch, -0.3, 0.0);
                }
            }
        }
        // The wood of the grazers walks below it.
        let graze = s.kinds[1] * smooth(0.28, 0.6, bloom) * (1.0 - 0.6 * self.night);
        let walk = st.walk[beat as usize];
        if walk > 0.0 && self.noise.roll() < 0.9 {
            let n = chord[[0, 2, 1, 3][(beat / 3 + phrase) as usize % 4]];
            self.notes.play(st.low, n, 0.2 * graze * walk * touch, -0.45, 0.0);
        }
        // The simplest cells are glints of glass.
        let glint = s.kinds[3] * smooth(0.03, 0.3, bloom);
        if self.noise.roll() < 0.05 + 0.11 * glint + 0.06 * self.night {
            let n = st.step((self.noise.roll() * 6.0) as i32 + 6);
            let pan = self.noise.hiss() * 0.8;
            self.notes.play(st.glint, n, 0.085 * glint * touch, pan, 0.0);
        }
    }
    /// The song of the menus. Each third time only the left hand plays.
    fn piano(&mut self, beat: usize) {
        let st = self.style();
        let chord = self.chord();
        let touch = self.noise.between(0.8, 1.0);
        let pass = (self.count / (8 * SPAN)) % 3;
        let low = [st.chords[self.chord].bass + 12.0, chord[1], chord[2], chord[3], chord[2], chord[4], chord[3], chord[2]][beat % 8];
        self.notes.play(st.low, low, if beat % 8 == 0 { 0.085 } else { 0.05 } * touch, -0.25, 0.0);
        if let Some(n) = melody(self.chord, beat).filter(|_| pass < 2) {
            self.notes.play(st.lead, st.step(n), 0.19 * touch, 0.15, 0.0);
            if pass == 1 && beat % 4 == 0 {
                self.notes.play(st.glint, st.step(n) + 12.0, 0.03, 0.5, 0.0);
            }
        }
    }
    /// The strings move to a new chord.
    fn strings(&mut self, bloom: f32, dead: bool) {
        for p in &mut self.pads {
            p.on = false;
        }
        let (chord, all) = (self.chord(), self.style().strings);
        let many = if dead { 0 } else { (1.0 + bloom * 6.5) as usize };
        // From the middle outward, so few voices still make a chord.
        for (rank, i) in [1, 3, 0, 4, 2].into_iter().enumerate().take(many.min(5)) {
            self.string(chord[i], (0.074 - 0.006 * rank as f32) * all);
        }
        // In full bloom a high voice joins.
        let high = smooth(0.6, 0.95, bloom);
        if high > 0.05 {
            self.string(chord[4] + 12.0, 0.03 * high * all);
            self.string(chord[2] + 12.0, 0.024 * high * all);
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
        self.night += (s.night - self.night) * ease(5.0);
        self.danger += (s.danger - self.danger) * ease(4.0);
        self.away = if s.place == self.place { 0.0 } else { self.away + n / self.rate };
        self.bright += (self.style().bright * (1.0 - 0.35 * self.night) - self.bright) * ease(3.0);
        self.wet += (self.style().echo - self.wet) * ease(3.0);
        self.wait -= n;
        if self.wait <= 0.0 {
            self.eighth(s);
            self.wait += self.style().eighth * (1.0 + 0.12 * self.night) * self.rate;
            self.count += 1;
        }
        let mut dry = [[0.0f32; 2]; super::BLOCK];
        let dry = &mut dry[..out.len()];
        self.turn = (self.turn + n / self.rate * 0.045).fract();
        let bloom = self.bloom * (1.0 - 0.9 * self.calm);
        // Deep water swallows the bright part of the sound.
        let open = (420.0 + 1500.0 * bloom * bloom + 180.0 * (self.turn * std::f32::consts::TAU).sin()) * (1.0 - 0.45 * s.depth) * self.bright;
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
            o[0] += d[0] * 0.8 + e[0] * self.wet;
            o[1] += d[1] * 0.8 + e[1] * self.wet;
        }
    }
}
