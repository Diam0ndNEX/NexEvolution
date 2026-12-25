//! The sounds of the water: its own murmur, bubbles, cells that swallow and divide, vents and storms.
use super::tone::{fading, sides, smooth, Echo, Filter, Noise};
use super::{Event, Place, Scene};
use std::f32::consts::TAU;

/// A bubble rings like a tiny bell. It rises as the bubble nears the surface.
struct Bubble {
    wait: f32,
    phase: f32,
    step: f32,
    /// How much the pitch changes with each sample.
    rise: f32,
    loud: f32,
    fade: f32,
    age: f32,
    sides: [f32; 2],
}
/// A sound whose pitch follows a curve: a gulp, or a cell that stretches until it splits.
struct Curve {
    wait: f32,
    age: f32,
    phase: f32,
    kind: Shape,
    hertz: f32,
    loud: f32,
    sides: [f32; 2],
    wet: Filter,
}
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Gulp,
    /// One half of a dividing cell. The number is where its pitch ends.
    Split(f32),
    /// Ice that cracks far away: a tone that falls quickly.
    Crack,
    /// Something large in the deep, that nobody ever sees.
    Call,
}
impl Shape {
    fn seconds(self) -> f32 {
        match self {
            Shape::Gulp => 0.3,
            Shape::Split(_) => 0.52,
            Shape::Crack => 0.5,
            Shape::Call => 3.4,
        }
    }
    /// Pitch, loudness and the hiss of water at a time in seconds.
    fn at(self, t: f32) -> [f32; 3] {
        match self {
            // The mouth closes, the throat opens.
            Shape::Gulp => [1.6 - 0.8 * smooth(0.0, 0.085, t) + 0.75 * smooth(0.085, 0.24, t), smooth(0.0, 0.03, t) * (1.0 - smooth(0.13, 0.29, t)), 1.1 * (1.0 - smooth(0.04, 0.22, t))],
            Shape::Crack => [0.25 + 3.2 * (-t * 14.0).exp(), smooth(0.0, 0.003, t) * (-t * 11.0).exp(), 0.7 * (-t * 45.0).exp()],
            Shape::Call => [1.0 + 0.5 * smooth(0.2, 1.4, t) - 0.62 * smooth(1.6, 3.2, t), smooth(0.0, 0.9, t) * (1.0 - smooth(2.0, 3.4, t)), 0.12 * smooth(0.3, 1.2, t) * (1.0 - smooth(1.6, 3.2, t))],
            Shape::Split(to) => {
                let s = smooth(0.08, 0.42, t);
                [1.0 - 0.18 * smooth(0.0, 0.12, t) + (to - 0.82) * s, 0.6 * smooth(0.0, 0.14, t) * (1.0 - smooth(0.3, 0.5, t)), 1.3 * smooth(0.03, 0.2, t) * (1.0 - smooth(0.36, 0.5, t))]
            }
        }
    }
}
const BUBBLES: usize = 90;
const CURVES: usize = 24;

pub struct Water {
    rate: f32,
    noise: Noise,
    bubbles: Vec<Bubble>,
    curves: Vec<Curve>,
    echo: Echo,
    murmur: [Filter; 2],
    lap: [Filter; 2],
    deep: [Filter; 2],
    hiss: [Filter; 2],
    roll: [Filter; 2],
    /// Slow turns that let the water swell and calm down, from 0 to 1.
    swell: [f32; 3],
    /// Soft steps toward what the scene asks for.
    vent: f32,
    vent_pan: f32,
    storm: f32,
    close: f32,
    level: f32,
    thunder: f32,
    thunder_goal: f32,
    next_thunder: f32,
    /// Seconds until the place makes a sound of its own.
    next_own: f32,
    swim: f32,
    swim_pan: f32,
    strokes: f32,
    /// Where the strokes are, from 0 to 1, for two swimmers that are never quite in step.
    beat: [f32; 2],
    swish: [Filter; 2],
}
impl Water {
    pub fn new(rate: f32) -> Self {
        Self {
            rate,
            noise: Noise(0x1234_5679),
            bubbles: Vec::with_capacity(BUBBLES),
            curves: Vec::with_capacity(CURVES),
            echo: Echo::new(rate, 1.7),
            murmur: Default::default(),
            lap: Default::default(),
            deep: Default::default(),
            hiss: Default::default(),
            roll: Default::default(),
            swell: [0.1, 0.5, 0.8],
            vent: 0.0,
            vent_pan: 0.0,
            storm: 0.0,
            close: 0.0,
            level: 0.0,
            thunder: 0.0,
            thunder_goal: 0.0,
            next_thunder: 3.0,
            next_own: 2.0,
            swim: 0.0,
            swim_pan: 0.0,
            strokes: 1.0,
            beat: [0.0, 0.4],
            swish: Default::default(),
        }
    }

    fn bubble(&mut self, hertz: f32, loud: f32, pan: f32, wait: f32) {
        if self.bubbles.len() == BUBBLES {
            return;
        }
        // Small bubbles are high and short.
        let seconds = (55.0 / hertz).clamp(0.02, 0.3);
        let rise = self.noise.between(0.4, 2.2);
        self.bubbles.push(Bubble { wait, phase: 0.0, step: hertz / self.rate, rise: hertz / self.rate * rise / (seconds * 3.0 * self.rate), loud, fade: fading(seconds * 1.6, self.rate), age: 0.0, sides: sides(pan) });
    }
    fn curve(&mut self, kind: Shape, hertz: f32, loud: f32, pan: f32, wait: f32) {
        if self.curves.len() < CURVES {
            self.curves.push(Curve { wait, age: 0.0, phase: 0.0, kind, hertz, loud, sides: sides(pan), wet: Default::default() });
        }
    }

    pub fn event(&mut self, e: &Event) {
        match *e {
            Event::Swallow { size, pan, loud, wait } => {
                let hertz = 250.0 / size.clamp(0.2, 2.0).powf(0.6) * self.noise.between(0.9, 1.12);
                self.curve(Shape::Gulp, hertz, 0.3 * loud, pan, wait);
                // Some water escapes.
                for i in 0..2 + (self.noise.roll() * 3.0) as usize {
                    let (h, w) = (hertz * self.noise.between(2.4, 5.5), wait + 0.2 + 0.07 * i as f32 + self.noise.between(0.0, 0.05));
                    let side = pan + self.noise.hiss() * 0.15;
                    self.bubble(h, 0.075 * loud, side, w);
                }
            }
            Event::Divide { size, pan, loud, wait } => {
                let hertz = 330.0 / size.clamp(0.2, 2.0).powf(0.6) * self.noise.between(0.93, 1.08);
                // One tone becomes two that move apart.
                self.curve(Shape::Split(1.5), hertz, 0.15 * loud, pan - 0.3, wait);
                self.curve(Shape::Split(1.12), hertz, 0.15 * loud, pan + 0.3, wait);
                self.bubble(hertz * 2.0, 0.17 * loud, pan - 0.3, wait + 0.44);
                self.bubble(hertz * 2.67, 0.14 * loud, pan + 0.3, wait + 0.53);
            }
            _ => {}
        }
    }

    /// Each place has something that is heard only there.
    fn own(&mut self, s: &Scene, n: f32) {
        self.next_own -= n / self.rate;
        if self.next_own > 0.0 {
            return;
        }
        let pan = self.noise.hiss() * 0.8;
        // From far above it is only a hint.
        let loud = self.level * (0.45 + 0.55 * self.close);
        self.next_own = match s.place {
            Place::Shallows => {
                // Sand and pebbles that the waves turn over.
                for i in 0..5 + (self.noise.roll() * 8.0) as usize {
                    let (h, w) = (self.noise.between(2200.0, 4800.0), 0.05 * i as f32 + self.noise.between(0.0, 0.05));
                    self.bubble(h, 0.04 * loud, pan + 0.05 * i as f32, w);
                }
                self.noise.between(0.8, 2.4)
            }
            Place::Deep => {
                let h = self.noise.between(105.0, 165.0);
                self.curve(Shape::Call, h, 0.13 * loud, pan, 0.0);
                if self.noise.roll() < 0.5 {
                    // Another one answers from the other side.
                    self.curve(Shape::Call, h * 1.19, 0.045 * loud, -pan, 4.2);
                }
                self.noise.between(9.0, 18.0)
            }
            Place::Ice => {
                for i in 0..1 + (self.noise.roll() * 2.5) as usize {
                    let (h, w) = (self.noise.between(420.0, 900.0), i as f32 * self.noise.between(0.12, 0.4));
                    self.curve(Shape::Crack, h, 0.2 * loud / (1.0 + i as f32), pan, w);
                }
                self.noise.between(3.5, 9.0)
            }
            Place::Brine => {
                // Thick water lets go of its bubbles slowly.
                let h = self.noise.between(120.0, 190.0);
                for i in 0..3 + (self.noise.roll() * 3.0) as usize {
                    self.bubble(h * (1.0 + 0.13 * i as f32), 0.15 * loud, pan, 0.17 * i as f32);
                }
                self.noise.between(2.5, 6.0)
            }
            Place::Caves => {
                // A drop, and what the walls make of it.
                let h = self.noise.between(700.0, 1500.0);
                for (i, l) in [1.0, 0.42, 0.2, 0.09].into_iter().enumerate() {
                    self.bubble(h, 0.22 * l * loud, if i % 2 == 0 { pan } else { -pan }, 0.27 * i as f32);
                }
                self.noise.between(1.2, 4.0)
            }
            _ => 2.0,
        };
    }

    /// Whether something with this many turns a second happens within these samples.
    fn chance(&mut self, per_second: f32, n: f32) -> bool {
        self.noise.roll() < per_second * n / self.rate
    }

    pub fn add(&mut self, s: &Scene, out: &mut [[f32; 2]]) {
        let n = out.len() as f32;
        let ease = 1.0 - (-n / (0.7 * self.rate)).exp();
        self.vent += (s.vent - self.vent) * ease;
        self.vent_pan += (s.vent_pan - self.vent_pan) * ease;
        self.storm += (s.storm - self.storm) * ease * 0.4;
        self.close += (s.close - self.close) * ease;
        self.level += (s.water - self.level) * ease;
        self.swim += (s.swim - self.swim) * ease;
        self.swim_pan += (s.swim_pan - self.swim_pan) * ease;
        self.strokes += (s.strokes - self.strokes) * ease;
        // From far away a vent is a whisper, up close it roars.
        let vent = self.vent * (0.25 + 0.75 * self.close);
        let top = (1.0 - s.depth).clamp(0.0, 1.0);
        // Storms shake the top of the sea. The deep only hears them.
        let storm = self.storm * (0.2 + 0.8 * top * top);
        let speed = 1.0 + 1.6 * storm;
        for (w, seconds) in self.swell.iter_mut().zip([11.0, 7.3, 4.9]) {
            *w = (*w + speed * n / (seconds * self.rate)).fract();
        }
        let wave = |t: f32| 0.5 - 0.5 * (t * TAU).cos();
        let waves = [wave(self.swell[0]) * (0.4 + 0.6 * wave(self.swell[1])), wave(self.swell[1] + 0.3) * (0.4 + 0.6 * wave(self.swell[2]))];

        self.own(s, n);
        // Bubbles that come and go by themselves.
        if self.chance((0.35 + 1.1 * self.close) * self.level, n) {
            let (h, pan) = (self.noise.between(500.0, 1900.0), self.noise.hiss() * 0.9);
            for i in 0..1 + (self.noise.roll() * 2.6) as usize {
                self.bubble(h * (1.0 + 0.17 * i as f32), 0.022, pan, 0.085 * i as f32);
            }
        }
        if self.chance(46.0 * vent * self.level, n) {
            let low = self.noise.roll();
            let (h, pan) = (170.0 + 900.0 * low * low, self.vent_pan + self.noise.hiss() * 0.4);
            let loud = 0.075 * vent * self.noise.between(0.3, 1.0);
            self.bubble(h, loud, pan, 0.0);
        }
        if self.chance(150.0 * storm * top * self.level, n) {
            let (h, pan) = (self.noise.between(1800.0, 5200.0), self.noise.hiss());
            let loud = 0.034 * storm * self.noise.between(0.3, 1.0);
            self.bubble(h, loud, pan, 0.0);
        }
        self.next_thunder -= n / self.rate * self.storm;
        if self.next_thunder < 0.0 {
            self.next_thunder = self.noise.between(6.0, 15.0);
            self.thunder_goal = self.noise.between(0.6, 1.0);
        }
        // Thunder comes quickly and rolls away in waves.
        self.thunder += (self.thunder_goal * self.noise.between(0.4, 1.0) - self.thunder) * (1.0 - (-n / (0.16 * self.rate)).exp());
        self.thunder_goal *= (-n / (1.5 * self.rate)).exp();

        for i in 0..2 {
            self.murmur[i].tune((240.0 + 170.0 * waves[i] + 160.0 * self.close + 260.0 * storm) * (1.0 - 0.45 * s.depth), 0.6, self.rate);
            self.lap[i].tune(520.0 + 420.0 * waves[i] + 500.0 * storm, 0.8, self.rate);
            self.deep[i].tune(130.0, 0.9, self.rate);
            self.hiss[i].tune(900.0, 0.7, self.rate);
            self.roll[i].tune(150.0 + 260.0 * self.thunder, 0.6, self.rate);
        }
        let lap = (0.04 * top * top + 0.42 * storm) * self.level;
        let throb = 0.75 + 0.25 * wave(self.swell[2] * 3.0);
        let mut wet = [[0.0f32; 2]; super::BLOCK];
        let wet = &mut wet[..out.len()];
        for o in wet.iter_mut() {
            for i in 0..2 {
                let x = self.noise.hiss();
                let vent_side = if i == 0 { 1.0 - self.vent_pan.max(0.0) * 0.7 } else { 1.0 + self.vent_pan.min(0.0) * 0.7 };
                o[i] += self.murmur[i].run(x)[0] * 0.17 * self.level * (0.55 + 0.45 * waves[i]);
                o[i] += self.lap[i].run(x)[1] * lap * waves[i] * waves[i];
                if vent > 0.002 {
                    o[i] += (self.deep[i].run(x)[1] * 0.55 * throb + self.hiss[i].run(x)[1] * 0.035) * vent * vent_side * self.level;
                }
                if self.thunder > 0.002 {
                    o[i] += self.roll[i].run(x)[0] * 2.6 * self.thunder * self.storm * (0.35 + 0.65 * top) * self.level;
                }
            }
        }
        let dt = 1.0 / self.rate;
        let swim = self.swim * self.close * self.level;
        if swim > 0.002 {
            let sides = [sides(self.swim_pan - 0.25), sides(self.swim_pan + 0.25)];
            for i in 0..2 {
                // Each stroke pushes the water away, then lets it flow back.
                self.beat[i] = (self.beat[i] + self.strokes * [1.0, 0.83][i] * n * dt).fract();
                let push = wave(self.beat[i]);
                self.swish[i].tune(320.0 + 620.0 * push * push, 1.3, self.rate);
                for o in wet.iter_mut() {
                    let x = self.swish[i].run(self.noise.hiss())[1] * push * push * swim * 0.3;
                    o[0] += x * sides[i][0];
                    o[1] += x * sides[i][1];
                }
            }
        }
        for b in &mut self.bubbles {
            for o in wet.iter_mut() {
                if b.wait > 0.0 {
                    b.wait -= dt;
                    continue;
                }
                b.age += dt;
                b.step += b.rise;
                b.phase = (b.phase + b.step).fract();
                b.loud *= b.fade;
                let x = (b.phase * TAU).sin() * b.loud * (b.age * 700.0).min(1.0);
                o[0] += x * b.sides[0];
                o[1] += x * b.sides[1];
            }
        }
        self.bubbles.retain(|b| b.loud > 1e-4 && b.step < 0.4);
        for c in &mut self.curves {
            for o in wet.iter_mut() {
                if c.wait > 0.0 {
                    c.wait -= dt;
                    continue;
                }
                c.age += dt;
                let [pitch, loud, spray] = c.kind.at(c.age);
                let hertz = c.hertz * pitch;
                c.phase = (c.phase + hertz * dt).fract();
                let a = c.phase * TAU;
                // Overtones let small speakers carry the low tone.
                let tone = a.sin() + 0.3 * (2.0 * a).sin() + 0.06 * (3.0 * a).sin();
                // Water that is squeezed through a narrow place takes on the same pitch.
                c.wet.tune(hertz * 2.0, 6.0, self.rate);
                let x = (tone * loud + c.wet.run(self.noise.hiss())[1] * spray * smooth(0.0, 0.015, c.age)) * c.loud;
                o[0] += x * c.sides[0];
                o[1] += x * c.sides[1];
            }
        }
        self.curves.retain(|c| c.age < c.kind.seconds());
        for (o, w) in out.iter_mut().zip(wet) {
            let e = self.echo.run(*w);
            o[0] += w[0] + e[0] * 0.22;
            o[1] += w[1] + e[1] * 0.22;
        }
    }
}
