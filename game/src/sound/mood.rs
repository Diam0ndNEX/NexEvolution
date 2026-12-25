//! Turns the counts of a world into how the music should feel.
use super::tone::smooth;

/// What the music needs to know about a world.
#[derive(Clone, Copy, Debug)]
pub struct Census {
    pub alive: u32,
    /// The number of cells the sea can feed, roughly.
    pub room: u32,
    pub kinds: [u32; 4],
    pub species: u32,
}
#[derive(Default)]
pub struct Mood {
    /// From 0, where nothing lives, to 1, a full sea with many species.
    pub life: f32,
    /// How loud each kind of life may play.
    pub kinds: [f32; 4],
    /// How much was lost lately, from 0 to 1.
    pub loss: f32,
    /// How things usually were: cells and species, over the last minute or so.
    usual: Option<[f32; 2]>,
    had: [bool; 4],
    /// Hunters are taking over, from 0 to 1, and the part of the animals that usually hunts.
    pub danger: f32,
    hunt: Option<f32>,
}
/// Seconds until the music has got over a loss.
const HEAL: f32 = 40.0;

impl Mood {
    /// A species died out that once was this part of all life. Returns how bad that is.
    pub fn grieve(&mut self, part: f32) -> f32 {
        let loss = 0.2 + 0.5 * smooth(0.01, 0.25, part);
        self.loss = self.loss.max(loss);
        loss
    }
    /// Takes in a count, `dt` real seconds after the last. Returns how bad a loss just happened, or 0.
    pub fn count(&mut self, c: Census, dt: f32) -> f32 {
        // The first thousand cells matter as much as the next hundred thousand.
        let share = |n: u32, room: f32| ((n as f32).ln_1p() / room.max(2.0).ln_1p()).min(1.0);
        let full = share(c.alive, c.room as f32);
        let many = share(c.species, 60.0);
        self.life = if c.alive == 0 { 0.0 } else { (0.62 * full.powf(1.4) + 0.38 * many).max(0.02) };
        for (k, n) in self.kinds.iter_mut().zip(c.kinds) {
            // A few of a kind are heard softly.
            *k = if n == 0 { 0.0 } else { 0.25 + 0.75 * smooth(0.35, 0.95, share(n, c.room as f32 * 0.35)) };
        }
        let now = [c.alive as f32, c.species as f32];
        let usual = self.usual.get_or_insert(now);
        // The part of all cells, and of all species, that is missing.
        let cells = 1.0 - now[0] / usual[0].max(1.0);
        let species = 1.0 - now[1] / usual[1].max(1.0);
        let mut loss = smooth(0.15, 0.7, cells).max(smooth(0.12, 0.6, species));
        for (had, n) in self.had.iter_mut().zip(c.kinds) {
            // A whole way of living is gone.
            if *had && n == 0 {
                loss = loss.max(0.75);
            }
            *had = n > 0;
        }
        // Where hunters are always many, they are nothing to fear. It counts when they become more.
        let animals = (c.kinds[1] + c.kinds[2]).max(1) as f32;
        let part = c.kinds[2] as f32 / animals;
        let hunt = self.hunt.get_or_insert(part);
        self.danger = smooth(0.06, 0.22, part - *hunt) * smooth(10.0, 60.0, c.kinds[2] as f32);
        *hunt += (part - *hunt) * (1.0 - (-dt / 90.0).exp());
        if c.alive == 0 && usual[0] > 0.5 {
            loss = 1.0;
        }
        let k = 1.0 - (-dt / 50.0).exp();
        for (u, n) in usual.iter_mut().zip(now) {
            *u += (n - *u) * if n > *u { (k * 6.0).min(1.0) } else { k };
        }
        self.loss *= (-dt / HEAL).exp();
        let new = loss - self.loss;
        self.loss = self.loss.max(loss);
        if new > 0.1 {
            loss
        } else {
            0.0
        }
    }
}
