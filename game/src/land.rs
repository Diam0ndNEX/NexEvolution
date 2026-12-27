//! Makes the seas of new worlds: many regions side by side, each with its own floor, and landmarks between them.
//! Older worlds and their codes keep the maps of `classic` in map.rs. A sea must always come out the same for the same
//! choices, so changes here also change what the codes of today lead to.
use crate::map::{Form, noise, paint_rock, soften, Map, MapPlan, Wish, BRINE, CAVES, DEEP, ICE, KIND_A, LAMP, ROCK, SHALLOWS, VENTS};
use crate::nature::{lay, Nature, Pass, Sites, Vent, Volcano, GROWS};
use crate::species::Dice;

pub const LANDS: [&str; 8] = ["Separate basins", "Floating islands", "Deep trench", "Hidden sea", "Glowing caves", "Undersea volcano", "Coral maze", "Arches and pillars"];
pub const ABOUT_LANDS: [&str; 8] = [
    "Mountains part the sea, with only a narrow way through. Life on each side evolves on its own",
    "Rocks that hang in the open water and cast shade below",
    "A dark crack in the seabed, with hot vents at its bottom",
    "A closed sea under the seabed, with hot vents of its own and one way in",
    "Crystals light up caves far below, so plants can grow in the deep",
    "A mountain that brings hot vents up into the light",
    "Crumbly reefs full of small chambers, where the smallest can hide",
    "Tall pillars of rock, some of them joined by arches",
];
/// Rare places. A new sea has a few of them, but never one that is not wished for, so older seas have none. In `places` they
/// come after the landmarks.
pub const WONDERS: [&str; 6] = ["Lost City", "Coral atoll", "Kelp forest", "Blue hole", "Underwater river", "Impact crater"];
pub const ABOUT_WONDERS: [&str; 6] = [
    "White towers of lime, up to 60 meters high in the real Atlantic. Warm water seeps out of them for over 30,000 years, and there life may have begun",
    "A volcano sank, and its ring of corals kept growing toward the light. Inside lies a calm, bright lagoon, outside the wall drops into the deep",
    "Giant algae that grow half a meter in a day. Their leaves shade and calm the water, and the sugar that they leak feeds many",
    "A cave from an ice age whose roof fell in. It drops straight down, and at its bottom lies salty water without oxygen, full of sulfide",
    "Water so salty that it runs along the seabed in a bed of its own, with falls and pools. One in the Black Sea is 35 meters deep",
    "An asteroid struck here. Its heat fed hot springs, and life in the broken rock. Below the crater that ended the dinosaurs, they ran for over a million years",
];
const BASINS: usize = 0;
const ISLES: usize = 1;
const TRENCH: usize = 2;
const HIDDEN: usize = 3;
const GLOW: usize = 4;
const VOLCANO: usize = 5;
const MAZE: usize = 6;
const PILLARS: usize = 7;
const CITY: usize = 8;
const ATOLL: usize = 9;
const KELP: usize = 10;
const HOLE: usize = 11;
const STREAM: usize = 12;
const CRATER: usize = 13;
/// A region without a landmark.
const PLAIN: usize = 99;

/// The way through a rock must fit the largest cells, with room to spare. In patches, from its middle.
const WAY: f32 = 2.6;

/// Which landmarks a sea gets. Its size depends on this, so it only takes the plan and the seed.
pub fn chosen(seed: u32, plan: &MapPlan) -> [bool; 8] {
    let mut d = Dice(seed.wrapping_mul(2654435761).wrapping_add(11));
    d.roll();
    let rolls: [f32; 8] = std::array::from_fn(|_| d.roll());
    let mut has: [bool; 8] = std::array::from_fn(|i| match plan.lands[i] {
        Wish::Always => true,
        Wish::Never => false,
        Wish::Any => rolls[i] < 0.42,
    });
    // At least three, as long as the player allows it.
    let mut rest: Vec<usize> = (0..8).filter(|i| !has[*i] && plan.lands[*i] == Wish::Any).collect();
    rest.sort_by(|a, b| rolls[*a].total_cmp(&rolls[*b]));
    let free = plan.lands.contains(&Wish::Any);
    for i in rest {
        if free && has.iter().filter(|h| **h).count() < 3 {
            has[i] = true;
        }
    }
    has
}

/// Which wonders a sea gets: all that are wished for, and up to three of those that may be there.
fn wonders(w: u32, seed: u32, plan: &MapPlan) -> [bool; 6] {
    let mut d = Dice(seed.wrapping_mul(3266489917).wrapping_add(29));
    d.roll();
    let rolls: [f32; 6] = std::array::from_fn(|_| d.roll());
    let mut may: Vec<usize> = (0..6).filter(|i| plan.wonders[*i] == Wish::Any).collect();
    may.sort_by(|a, b| rolls[*a].total_cmp(&rolls[*b]));
    // A narrow sea has little room for them.
    may.truncate(if w < 600 { 1 } else if d.roll() < 0.5 { 2 } else { 3 });
    std::array::from_fn(|i| plan.wonders[i] == Wish::Always || may.contains(&i))
}

/// One stretch of the sea from left to right.
#[derive(Clone, Copy)]
struct Region {
    area: usize,
    /// Its landmark or wonder, or `PLAIN`.
    land: usize,
    /// Whether a hidden sea lies below.
    under: bool,
    floor: f32,
    /// How hilly its floor is.
    hills: f32,
    /// Where it lies, in patches.
    from: f32,
    wide: f32,
}
impl Region {
    fn mid(&self) -> f32 {
        self.from + self.wide / 2.0
    }
}

struct Maker {
    /// Whether left and right don't meet, because each will meet its own mirror image.
    cut: bool,
    w: usize,
    h: usize,
    seed: u32,
    d: Dice,
    rock: Vec<bool>,
    /// Rock that is always crumbly, and water lit by crystals.
    soft: Vec<bool>,
    lamp: Vec<bool>,
    /// Rock that corals have built, white lime, and kelp with how far it lies below the top of its forest.
    coral: Vec<bool>,
    lime: Vec<bool>,
    kelp: Vec<(u32, u16)>,
    /// The area of each patch, once a landmark has set it. 255 leaves it to the region.
    zone: Vec<u8>,
    vents: Vec<Vent>,
    /// Foot and crater of each volcano, for the lava that will flow there.
    cones: Vec<Cone>,
    passes: Vec<Pass>,
    river: Option<([f32; 2], f32)>,
}
struct Cone {
    x: f32,
    top: f32,
    crater: f32,
    wide: f32,
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Maker {
    /// The way from `b` to `a` around the ring.
    fn across(&self, a: f32, b: f32) -> f32 {
        let w = self.w as f32;
        let d = a - b;
        d - w * (d / w).round()
    }
    /// Noise whose waves are about `size` patches long.
    fn grain(&self, k: u32, x: f32, y: f32, size: f32) -> f32 {
        let n = (self.w as f32 / size).round().max(2.0);
        noise(self.seed.wrapping_add(k), x / self.w as f32 * n, y / size + 7.0, n as i32)
    }
    fn at(&self, x: i32, y: i32) -> usize {
        y as usize * self.w + x.rem_euclid(self.w as i32) as usize
    }
    /// Calls `f` for each patch in a box around a place.
    fn around(&mut self, x: f32, y: f32, wide: f32, high: f32, mut f: impl FnMut(&mut Self, usize, f32, f32)) {
        let (x0, x1) = ((x - wide).floor() as i32, (x + wide).ceil() as i32);
        let (y0, y1) = (((y - high).floor() as i32).max(0), ((y + high).ceil() as i32).min(self.h as i32 - 1));
        // A box wider than the world would meet itself.
        let x1 = x1.min(x0 + self.w as i32 - 1);
        for py in y0..=y1 {
            for px in x0..=x1 {
                let i = self.at(px, py);
                f(self, i, px as f32 + 0.5, py as f32 + 0.5);
            }
        }
    }
    fn is_rock(&self, x: f32, y: f32) -> bool {
        y >= self.h as f32 || y >= 0.0 && self.rock[self.at(x.floor() as i32, y as i32)]
    }
    /// The first rock below a place, as a row.
    fn ground_below(&self, x: f32, from: f32) -> f32 {
        let mut y = from.max(0.0);
        while y < self.h as f32 && !self.is_rock(x, y) {
            y += 1.0;
        }
        y
    }
    /// A round hole or a round lump with a rough edge.
    fn blob(&mut self, k: u32, x: f32, y: f32, wide: f32, high: f32, solid: bool) {
        self.around(x, y, wide * 1.4, high * 1.4, |m, i, px, py| {
            let far = (((px - x) / wide).powi(2) + ((py - y) / high).powi(2)).sqrt();
            if far + (m.grain(k, px, py, 14.0) - 0.5) * 0.7 < 1.0 {
                m.rock[i] = solid;
            }
        });
    }
    /// Digs a winding way from one place to another.
    fn dig(&mut self, from: [f32; 2], to: [f32; 2], wide: f32) {
        let dx = self.across(to[0], from[0]);
        let dy = to[1] - from[1];
        let long = dx.hypot(dy).max(1.0);
        let bend = (self.d.roll() - 0.5) * long * 0.35;
        let steps = (long / 1.2).ceil() as i32;
        for n in 0..=steps {
            let t = n as f32 / steps as f32;
            // A way that swings out once and wriggles a little.
            let out = (4.0 * t * (1.0 - t)) * bend + (self.grain(61, t * long, from[1], 9.0) - 0.5) * 7.0 * (4.0 * t * (1.0 - t)).min(1.0);
            let x = from[0] + dx * t - dy / long * out;
            let y = (from[1] + dy * t + dx / long * out).clamp(3.0, self.h as f32 - 4.0);
            self.around(x, y, wide, wide, |m, i, px, py| {
                if (px - x).hypot(py - y) < wide {
                    m.rock[i] = false;
                }
            });
        }
    }

    // ---- landmarks ----

    /// A mountain from the seabed to above the surface, with one way through it.
    fn wall(&mut self, x: f32, side: f32) {
        let h = self.h as f32;
        // In a deep sea they stay slim, so that there is more water between them.
        let thick = h / side.sqrt();
        let top = thick * (0.035 + 0.02 * self.d.roll()) + 5.0;
        let foot = (thick * (0.13 + 0.07 * self.d.roll())).min(self.w as f32 * 0.052);
        self.around(x, h / 2.0, foot * 1.7, h, |m, i, px, py| {
            let v = py / h;
            let lean = (m.grain(40, 0.0, py, 60.0) - 0.5) * h * 0.09;
            let rough = 0.62 + 0.76 * m.grain(41, px, py, 26.0) + 0.3 * (m.grain(42, px, py, 8.0) - 0.5);
            if m.across(px, x + lean).abs() < (top + (foot - top) * v.powf(1.5)) * rough {
                m.rock[i] = true;
            }
        });
        // One way is open from the beginning, and an earthquake may close it. The other one may break open.
        let first = 0.22 + 0.36 * self.d.roll();
        let second = if first > 0.4 { first - 0.17 - 0.08 * self.d.roll() } else { first + 0.17 + 0.1 * self.d.roll() };
        let reach = foot * 1.5;
        let whole = self.rock.clone();
        let mut pass = Pass::default();
        for (k, v) in [second, first].into_iter().enumerate() {
            let y = h * v;
            let off = h * 0.05 * (self.d.roll() - 0.5);
            self.rock.clone_from(&whole);
            self.dig([x - reach, y + off], [x + reach, y], WAY + 0.6);
            pass.at[1 - k] = [x.rem_euclid(self.w as f32), y];
            // The first way only has to be blocked at one place.
            let w = self.w;
            let near = |i: usize| self.across((i % w) as f32 + 0.5, x).abs() < 9.0;
            pass.ways[1 - k] = (0..self.rock.len()).filter(|i| whole[*i] && !self.rock[*i] && (k == 0 || near(*i))).map(|i| i as u32).collect();
        }
        self.passes.push(pass);
    }
    /// A shelf beside a mountain, just below the surface: a river, then tide pools, then a lagoon behind a low rim.
    fn lagoon(&mut self, x: f32) {
        let (h, wide) = (self.h as f32, self.h as f32 * 0.17);
        let shore = |m: &Self, side: f32| (0..m.w / 6).map(|k| x + side * k as f32).find(|x| !m.is_rock(*x, 2.0));
        // On the side with more open water.
        let room = |m: &Self, side: f32| (0..(wide * 1.6) as usize).filter(|k| !m.is_rock(shore(m, side).unwrap_or(x) + side * *k as f32, 6.0)).count();
        let side = if room(self, 1.0) >= room(self, -1.0) { 1.0 } else { -1.0 };
        let Some(from) = shore(self, side) else { return };
        for k in -6..=wide as i32 {
            let t = (k.max(0) as f32 / wide).min(1.0);
            let deep = if t < 0.42 {
                1.6 + 5.0 * (0.5 - 0.5 * (t / 0.42 * 3.0 * std::f32::consts::TAU).cos())
            } else if t < 0.92 {
                2.0 + h * 0.022 * ((t - 0.42) / 0.5 * std::f32::consts::PI).sin().max(0.0).powf(0.7)
            } else {
                2.0 + 40.0 * (t - 0.94).max(0.0)
            };
            let px = from + side * k as f32;
            let thick = 5.0 + h * 0.045 * (1.0 - t).powf(0.7) * (0.6 + 0.8 * self.grain(60, px, 0.0, 14.0));
            for y in deep.round() as usize..(deep + thick) as usize {
                let i = self.at(px.floor() as i32, y as i32);
                self.rock[i] = true;
            }
        }
        self.river = Some(([from + side, 1.5], side));
    }
    /// Rocks that hang in open water: broad above, ragged below.
    fn isle(&mut self, x: f32, y: f32, wide: f32) {
        let high = wide * (0.55 + 0.5 * self.d.roll());
        let k = 50 + (x as u32 % 64) * 4;
        self.around(x, y, wide * 1.3, high * 1.5, |m, i, px, py| {
            let t = m.across(px, x) / wide;
            let up = (py - y) / high;
            let rough = m.grain(k, px, py, 11.0) - 0.5;
            let body = if up < 0.0 { t.abs().powi(3) + ((up + 0.5 * (m.grain(k + 2, px, 0.0, 16.0) - 0.4)) / 0.34).powi(2) } else { t.abs() * (1.0 + 0.4 * up) + up * (0.75 + 0.9 * m.grain(k + 1, px, 0.0, 7.0)) };
            if body + rough * 0.45 < 0.92 {
                m.rock[i] = true;
            }
        });
    }
    fn trench(&mut self, x: f32, wide: f32) {
        let h = self.h as f32;
        let bottom = h * 0.955;
        self.around(x, h * 0.75, wide * 4.0, h * 0.3, |m, i, px, py| {
            let v = py / h;
            let lean = (m.grain(70, 0.0, py, 45.0) - 0.5) * wide * 1.6;
            let open = wide * (0.55 + 1.5 * (0.75 - v).max(0.0)) * (0.7 + 0.6 * m.grain(71, px, py, 16.0));
            if py < bottom + 3.0 * m.grain(72, px, 0.0, 9.0) && m.across(px, x + lean).abs() < open {
                m.rock[i] = false;
                if v > 0.6 {
                    m.zone[i] = DEEP as u8;
                }
            }
        });
        let lean = (self.grain(70, 0.0, bottom, 45.0) - 0.5) * wide * 1.6;
        self.vent_group(x + lean, h * 0.9, 0.9, 30.0);
    }
    fn hidden(&mut self, x: f32, wide: f32) {
        let h = self.h as f32;
        let (y, high) = (h * 0.76, h * 0.15);
        self.around(x, y, wide * 1.2, high * 1.25, |m, i, px, py| {
            let t = (m.across(px, x) / wide).abs();
            let up = (py - y) / high;
            let rough = (m.grain(80, px, py, 24.0) - 0.5) * 0.45 + (m.grain(81, px, py, 8.0) - 0.5) * 0.15;
            // A flat floor and a vaulted roof.
            let far = if up > 0.0 { t.powi(4) + up.powi(4) } else { t * t + up * up };
            if far + rough < 0.9 {
                m.rock[i] = false;
                m.zone[i] = CAVES as u8;
            } else if far < 1.5 && py < h * 0.97 {
                m.rock[i] = true;
            }
        });
        for t in [-0.5, 0.0, 0.5] {
            let strong = 0.7 + 0.3 * self.d.roll();
            let off = t + 0.12 * (self.d.roll() - 0.5);
            self.vent_group(x + wide * off, y, strong, wide * 0.24);
        }
    }
    fn glowing(&mut self, x: f32, wide: f32) {
        let h = self.h as f32;
        let n = (wide / 22.0).round().clamp(2.0, 7.0) as i32;
        let mut last = None;
        for c in 0..n {
            let px = x + wide * 0.85 * ((c as f32 + 0.5) / n as f32 * 2.0 - 1.0);
            let py = h * (0.6 + 0.28 * self.d.roll());
            let (a, b) = ((wide / n as f32 * (0.7 + 0.4 * self.d.roll())).max(7.0), (h * (0.055 + 0.03 * self.d.roll())).max(5.0));
            self.blob(90 + c as u32, px, py, a, b, false);
            self.around(px, py, a * 1.4, b * 1.4, |m, i, _, _| {
                if !m.rock[i] {
                    m.zone[i] = CAVES as u8;
                }
            });
            // Crystals sit under the roof.
            self.around(px, py - b * 0.5, a * 0.9, b * 0.9, |m, i, qx, qy| {
                if !m.rock[i] && m.is_rock(qx, qy - 1.0) && m.grain(96, qx, qy, 6.0) > 0.42 {
                    m.lamp[i] = true;
                }
            });
            if let Some(from) = last.replace([px, py]) {
                self.dig(from, [px, py], WAY);
            }
        }
        // Ways up into the sea on both sides.
        for side in [-0.75, 0.75] {
            let px = x + wide * side;
            let top = self.ground_below(px, h * 0.05);
            if let Some(p) = last.filter(|_| side > 0.0).or(Some([x + wide * 0.85 * (1.0 / n as f32 - 1.0), h * 0.74])) {
                self.dig([px, top - 2.0], p, WAY);
            }
        }
    }
    fn volcano(&mut self, x: f32, wide: f32) -> f32 {
        let h = self.h as f32;
        // As high as its foot can carry.
        let top = h * (0.3 + 0.08 * self.d.roll()).max(1.0 - 2.6 * wide / h);
        let crater = (wide * 0.17).max(7.0);
        self.around(x, (top + h) / 2.0, wide * 1.3, (h - top) / 2.0 + 4.0, |m, i, px, py| {
            let t = m.across(px, x).abs();
            // Steep near the top and flat at the foot.
            let down = ((py - top) / (h - top)).max(0.0);
            let reach = crater + (wide - crater) * down.powf(0.95) * (0.75 + 0.5 * m.grain(100, px, py, 22.0));
            let bowl = t < crater * 0.75 && py < top + crater * 0.55 * (1.0 - (t / crater).powi(2));
            if py > top + 2.0 * m.grain(101, px, 0.0, 5.0) && t < reach && !bowl {
                m.rock[i] = true;
            }
        });
        let y = top - 3.0;
        self.around(x, top, crater * 3.0, h * 0.14, |m, i, px, py| {
            if (m.across(px, x) / (crater * 3.0)).hypot((py - top) / (h * 0.14)) < 1.0 {
                m.zone[i] = VENTS as u8;
            }
        });
        // The vents of a volcano are one group, and come before all others.
        let group = self.cones.len();
        for (off, from, strong) in [(0.0, y, 1.0), (wide * 0.42, h * 0.3, 0.6), (-wide * 0.42, h * 0.3, 0.6)] {
            if let Some(v) = self.chimney(x + off, from, strong) {
                self.vents.push(Vent { group, ..v });
            }
        }
        self.cones.push(Cone { x: x.rem_euclid(self.w as f32), top, crater, wide });
        top / h
    }
    /// Winding walls with chambers between them.
    fn maze(&mut self, x: f32, wide: f32, floor: f32) {
        let h = self.h as f32;
        let top = h * (0.13 + 0.04 * self.d.roll());
        self.around(x, (top + floor * h) / 2.0, wide, (floor * h - top) / 2.0 + 3.0, |m, i, px, py| {
            let t = m.across(px, x).abs() / wide;
            // Highest in the middle, with lone towers toward the edge.
            let up = (floor * h - py) / (floor * h - top).max(1.0);
            let there = 1.0 - t.powi(2) - 0.75 * up + 0.7 * (m.grain(110, px, py, 30.0) - 0.5);
            let bx = px + 6.0 * (m.grain(111, px, py, 13.0) - 0.5);
            let by = py + 6.0 * (m.grain(112, px, py, 13.0) - 0.5);
            let walls = (m.grain(113, bx, by, 15.0) - 0.5).abs().min((m.grain(114, bx, by, 21.0) - 0.5).abs());
            if there > 0.12 && walls < 0.07 + 0.03 * there {
                m.rock[i] = true;
                m.soft[i] = m.grain(115, px, py, 20.0) > 0.4;
            }
        });
    }
    fn pillars(&mut self, x: f32, wide: f32) {
        let h = self.h as f32;
        let n = (wide * 2.0 / 44.0).round().clamp(2.0, 9.0) as i32;
        let mut last: Option<[f32; 2]> = None;
        for c in 0..n {
            let px = x + wide * ((c as f32 + 0.5 + 0.4 * (self.d.roll() - 0.5)) / n as f32 * 2.0 - 1.0);
            let top = h * (0.2 + 0.32 * self.d.roll());
            let thick = 3.0 + 4.5 * self.d.roll();
            self.around(px, (top + h) / 2.0, thick * 4.0, (h - top) / 2.0, |m, i, qx, qy| {
                let lean = (m.grain(120 + c as u32, 0.0, qy, 40.0) - 0.5) * 16.0;
                // Slim in the middle, wider at the foot and at the head.
                let v = (qy - top) / (h - top);
                let body = thick * (0.75 + 0.9 * (1.0 - v * 9.0).max(0.0) + 1.3 * (v - 0.55).max(0.0)) * (0.7 + 0.6 * m.grain(121, qx, qy, 9.0));
                if m.across(qx, px + lean).abs() < body {
                    m.rock[i] = true;
                }
            });
            let head = [px + (self.grain(120 + c as u32, 0.0, top, 40.0) - 0.5) * 16.0, top];
            if let Some(from) = last.replace(head).filter(|_| self.d.roll() < 0.55) {
                // An arch from one head to the next.
                let long = self.across(head[0], from[0]);
                let rise = long * 0.22;
                for s in 0..=long as i32 {
                    let t = s as f32 / long.max(1.0);
                    let (ax, ay) = (from[0] + long * t, from[1] + (head[1] - from[1]) * t + 4.0 - rise * 4.0 * t * (1.0 - t));
                    let r = 2.6 + 1.8 * (2.0 * t - 1.0).abs();
                    if ay > h * 0.07 {
                        self.around(ax, ay, r, r, |m, i, qx, qy| {
                            if (qx - ax).hypot(qy - ay) < r {
                                m.rock[i] = true;
                            }
                        });
                    }
                }
            }
        }
    }
    // ---- wonders ----

    /// Slim white towers, each with a mild vent on top that never goes out.
    fn city(&mut self, x: f32, wide: f32) -> f32 {
        let h = self.h as f32;
        let n = (wide / 9.0).round().clamp(3.0, 9.0) as i32;
        let mut top_of_all = h;
        for c in 0..n {
            let t = (c as f32 + 0.5 + 0.5 * (self.d.roll() - 0.5)) / n as f32 * 2.0 - 1.0;
            let px = x + wide * 0.8 * t;
            let ground = self.ground_below(px, h * 0.3);
            // The highest ones stand in the middle.
            let high = h * (0.07 + 0.17 * (1.0 - t * t) * (0.5 + 0.5 * self.d.roll()));
            let foot = (high * 0.055).max(2.5);
            let k = 160 + c as u32 * 2;
            let top = ground - high;
            self.around(px, ground - high / 2.0, foot * 2.4, high / 2.0 + 8.0, |m, i, qx, qy| {
                let down = (qy - top) / high;
                if !(0.0..1.3).contains(&down) {
                    return;
                }
                // Ledges like the hats of mushrooms, where the warm water drips upward.
                let hat = 1.0 + 0.7 * (down * high / 7.0 + m.grain(k, 0.0, qy, 9.0)).fract().powi(3);
                let body = (1.3 + foot * down.powf(0.8)) * hat * (0.75 + 0.5 * m.grain(k + 1, qx, qy, 6.0));
                if m.across(qx, px).abs() < body {
                    m.rock[i] = true;
                    m.lime[i] = true;
                }
            });
            if top > 8.0 {
                let group = 1000 + self.vents.len();
                self.vents.push(Vent { x: px.rem_euclid(self.w as f32), y: top - 1.0, strong: 0.55 + 0.3 * self.d.roll(), white: true, group });
            }
            top_of_all = top_of_all.min(top);
        }
        top_of_all / h
    }
    /// A ring of corals on a sunken volcano: seen from the side, two walls up to the light and a lagoon between them.
    fn atoll(&mut self, x: f32, wide: f32) {
        let h = self.h as f32;
        let shallow = (h * 0.045).clamp(6.0, 26.0);
        // One side carries an island, the other one lies below the waves.
        let island = if self.d.roll() < 0.5 { 1.0 } else { -1.0 };
        self.around(x, h / 2.0, wide, h / 2.0, |m, i, px, py| {
            let t = m.across(px, x) / wide;
            // Below the waves its walls have ledges and hollows, different on both sides.
            let far = t.abs() - 0.8 * (m.grain(173, if t < 0.0 { 0.0 } else { 40.0 }, py, 15.0) - 0.5) * smooth(py / h * 8.0 - 0.8);
            let bump = (m.grain(170, px, 0.0, 9.0) - 0.5) * 3.0;
            let rim = if t * island > 0.0 { -1.0 } else { 4.0 };
            let top = if far < 0.42 {
                shallow + bump
            } else if far < 0.5 {
                shallow + (rim + bump.abs() - shallow) * smooth((far - 0.42) / 0.08)
            } else if far < 0.62 {
                rim + bump.abs()
            } else {
                // Straight down first, then a slope of what broke off.
                rim + h * (0.26 * smooth((far - 0.62) / 0.12) + 0.75 * ((far - 0.68) / 0.32).max(0.0).powf(1.3))
            };
            let hang = 5.0 * (m.grain(171, px, py, 12.0) - 0.5);
            if py > top + if far > 0.62 { hang } else { 0.0 } {
                m.rock[i] = true;
                m.coral[i] = py < top.max(0.0) + 9.0 + hang && py < h * 0.3 && (far > 0.4 || m.grain(172, px, py, 11.0) > 0.62);
            }
            if far < 0.7 && py < h * 0.2 {
                m.zone[i] = SHALLOWS as u8;
            }
        });
    }
    /// A shaft straight down from a shallow floor, wider below, with foul brine at its bottom.
    fn hole(&mut self, x: f32, wide: f32) -> f32 {
        let h = self.h as f32;
        let mouth = (wide * 0.3).min(h * 0.09).max(5.0);
        let top = self.ground_below(x, h * 0.02);
        let end = h * 0.93;
        self.around(x, (top + end) / 2.0, wide.max(mouth * 2.5), (end - top) / 2.0 + 4.0, |m, i, px, py| {
            let down = (py - top) / (end - top);
            let bell = mouth * (0.85 + 1.1 * smooth((down - 0.45) / 0.4)) * (0.8 + 0.4 * m.grain(180, px, py, 17.0));
            let far = m.across(px, x).abs();
            if py < end - 3.0 * m.grain(181, px, 0.0, 8.0) && far < bell {
                m.rock[i] = false;
                m.zone[i] = if down > 0.8 { BRINE } else if down > 0.1 { CAVES } else { SHALLOWS } as u8;
            } else if far < bell + 5.0 && down > 0.05 {
                // Firm walls, or a cave beside it would let the brine out.
                m.rock[i] = true;
            }
        });
        (top + end) / 2.0 / h
    }
    /// Pools in steps down the seabed, joined by thin falls of brine.
    fn stream(&mut self, x: f32, wide: f32, floor: &[f32]) {
        let h = self.h as f32;
        let ground = floor[(x.max(0.0) as usize).min(self.w - 1)].clamp(0.6, 0.84);
        let side = if self.d.roll() < 0.5 { 1.0 } else { -1.0 };
        let steps = (wide / 14.0).round().clamp(3.0, 7.0);
        let drop = (0.945 - ground - 0.03) / steps;
        self.around(x, h * 0.8, wide, h * 0.26, |m, i, px, py| {
            let t = (m.across(px, x) / wide * side + 1.0) / 2.0;
            if !(0.0..1.0).contains(&t) {
                return;
            }
            let k = (t * steps).floor().min(steps - 1.0);
            let own = t * steps - k;
            let level = h * (ground + drop * k);
            // Each step is a trough whose lower rim is a little lower than its upper one.
            let bowl = level + h * 0.03 * (own * std::f32::consts::PI).sin().max(0.0).powf(0.6) + if own > 0.93 { 1.5 } else { -1.5 * (1.0 - own / 0.1).max(0.0) };
            // The water above stays open, and at both ends the land comes up to the seabed around it.
            if py > bowl {
                m.rock[i] = true;
            } else if py > level - h * 0.1 * smooth(t.min(1.0 - t) * 8.0) {
                m.rock[i] = false;
            }
            if py <= bowl && (py > level - 0.5 || own > 0.93 && py > bowl - 2.5) {
                m.zone[i] = BRINE as u8;
            }
        });
    }
    /// A wide bowl with a raised rim and a peak in its middle, cracked all through, with hot springs along the ring.
    fn crater(&mut self, x: f32, wide: f32, floor: &[f32]) {
        let h = self.h as f32;
        let ground = h * floor[(x.max(0.0) as usize).min(self.w - 1)].clamp(0.68, 0.76);
        let shape = |t: f32| {
            let t = t.abs();
            let bowl = 0.17 * smooth((0.74 - t) / 0.2);
            // Steep toward the bowl, and gentle on the outside.
            let rim = 0.17 * if t < 0.78 { smooth((t - 0.6) / 0.18) } else { smooth((1.02 - t) / 0.24) };
            let peak = 0.16 * (-(t / 0.17).powi(2)).exp();
            // As wide as real ones: never a pit between two towers.
            h.min(wide * 2.4) * (bowl - rim - peak)
        };
        self.around(x, h * 0.66, wide, h * 0.34, |m, i, px, py| {
            let t = m.across(px, x) / wide;
            let top = ground + shape(t) + 5.0 * (m.grain(190, px, 0.0, 9.0) - 0.5);
            if py > top {
                let bx = px + 5.0 * (m.grain(191, px, py, 9.0) - 0.5);
                let crack = (m.grain(192, bx, py, 13.0) - 0.5).abs().min((m.grain(193, bx, py, 19.0) - 0.5).abs());
                m.rock[i] = crack > 0.03 || py < top + 9.0 || py > top + h * 0.12 || py > h * 0.95;
                m.soft[i] = py < top + h * 0.12;
                if !m.rock[i] {
                    m.zone[i] = CAVES as u8;
                }
            } else if py > h * (0.36 + 0.3 * t.abs().powi(3)) + 14.0 * (m.grain(194, px, py, 20.0) - 0.5) {
                // The blast left nothing standing above it.
                m.rock[i] = false;
            }
        });
        for t in [-0.45, 0.45] {
            let strong = 0.3 + 0.1 * self.d.roll();
            self.vent_group(x + wide * t, h * 0.45, strong, wide * 0.06);
        }
    }
    /// A flat mountain whose top lies in the light, for kelp to stand on.
    fn shelf(&mut self, x: f32, wide: f32, top: f32) {
        let h = self.h as f32;
        self.around(x, h / 2.0, wide, h / 2.0, |m, i, px, py| {
            let t = m.across(px, x).abs() / wide;
            let edge = smooth((t - 0.8) / 0.2);
            let y = h * (top + 0.05 * (m.grain(201, px, 0.0, 24.0) - 0.5) + 0.5 * edge) + 6.0 * (m.grain(202, px, py, 12.0) - 0.5);
            // It stands on a narrower foot, with open water below its edges.
            let foot = 1.0 - 0.6 * smooth((py - y) / (h * 0.4)) - 0.6 * m.grain(204, if m.across(px, x) < 0.0 { 0.0 } else { 40.0 }, py, 13.0) * smooth((py - y) / (h * 0.06));
            if t < 1.0 {
                if py > y && t < foot {
                    m.rock[i] = true;
                } else if py <= y && t < 0.9 {
                    m.rock[i] = false;
                }
            }
        });
    }
    /// Kelp from the ground to the surface. It only grows where the ground is not too deep.
    fn forest(&mut self, x: f32, wide: f32) {
        let most = self.h as f32 * 0.5;
        let grounds: Vec<Option<i32>> = (-(wide as i32)..=wide as i32).map(|k| (2..self.h as i32).find(|y| self.rock[self.at((x + k as f32).floor() as i32, *y)]).filter(|y| (*y as f32) < most)).collect();
        for (n, k) in (-(wide as i32)..=wide as i32).enumerate() {
            let px = (x + k as f32).floor() as i32;
            let edge = 1.0 - (k as f32 / wide).abs();
            // Clearings let the light in.
            if self.grain(200, px as f32, 0.0, 21.0) + 1.5 * edge.min(0.3) < 0.52 {
                continue;
            }
            // Toward its edges, and where the ground falls away, the plants stay lower, each a little different.
            let Some(ground) = grounds[n] else { continue };
            let brink = (1..28).find(|d| n < *d || grounds.get(n + d).is_none_or(|g| g.is_none()) || grounds[n - d].is_none()).unwrap_or(28);
            let tall = smooth((edge / 0.45).min(brink as f32 / 28.0) + 0.1) * (0.35 + 1.1 * self.grain(203, px as f32, 0.0, 8.0));
            let start = (ground as f32 - (ground - 2) as f32 * tall.min(1.0)) as i32;
            for y in start..ground {
                self.kelp.push((self.at(px, y) as u32, (y - start) as u16));
            }
        }
    }

    // ---- shapes that change everything ----

    /// Water runs through all rock, between plates that no longer fit together, and pieces of them float free.
    fn shatter(&mut self) {
        let (wf, h) = (self.w as f32, self.h as f32);
        self.around(wf / 2.0, h * 0.5, wf / 2.0, h * 0.5, |m, i, px, py| {
            if !m.rock[i] || py > h * 0.95 || m.zone[i] == BRINE as u8 {
                return;
            }
            // Plates are what lies nearest to each of many scattered points. Between two of them runs a crack.
            let size = 30.0;
            let across = (wf / size).round().max(2.0);
            let (gx, gy) = (px / wf * across, py / size);
            let mut near = [9.0f32; 2];
            for j in -1..=1 {
                for k in -1..=1 {
                    let (cx, cy) = (gx.floor() as i32 + k, gy.floor() as i32 + j);
                    let mut d = Dice(m.seed ^ (cx.rem_euclid(across as i32) as u32).wrapping_mul(73856093) ^ (cy as u32).wrapping_mul(19349663));
                    d.roll();
                    let far = (cx as f32 + 0.1 + 0.8 * d.roll() - gx).hypot(cy as f32 + 0.1 + 0.8 * d.roll() - gy);
                    if far < near[0] {
                        near = [far, near[0]];
                    } else if far < near[1] {
                        near[1] = far;
                    }
                }
            }
            if (near[1] - near[0]) * size < 6.5 {
                m.rock[i] = false;
                if py > h * 0.5 {
                    m.zone[i] = CAVES as u8;
                }
            }
        });
        for k in 0..(wf / 26.0) as u32 {
            let (x, y, size) = (self.d.roll() * wf, h * (0.14 + 0.6 * self.d.roll()), 3.0 + 9.0 * self.d.roll().powi(2));
            let turn = self.d.roll() * 3.0;
            if self.is_rock(x, y + size * 1.6) || self.is_rock(x, y - size * 1.6) {
                continue;
            }
            // Pieces with corners, not round ones.
            self.around(x, y, size * 1.6, size * 1.6, |m, i, px, py| {
                let (dx, dy) = (px - x, py - y);
                let edge = (0..5).map(|n| turn + n as f32 * 1.2566 + 0.4 * ((k + n) % 3) as f32).map(|a| dx * a.cos() + dy * a.sin()).fold(0.0, f32::max);
                if edge < size * 0.85 && m.zone[i] != BRINE as u8 {
                    m.rock[i] = true;
                }
            });
        }
        for k in 0..(wf / 420.0).ceil() as i32 {
            let strong = 0.6 + 0.3 * self.d.roll();
            let x = (k as f32 + self.d.roll()) * 420.0;
            self.vent_group(x, h * 0.8, strong, 40.0);
        }
    }
    /// Ledges all the way down, with crystals below them.
    fn ledges(&mut self) {
        let (wf, h) = (self.w as f32, self.h as f32);
        let n = 26;
        for k in 0..n {
            let y = h * (0.1 + 0.82 * k as f32 / n as f32);
            // From side to side, so that there is always a way past them.
            let x = wf * (0.38 * k as f32 + 0.12 * self.d.roll()).fract();
            let wide = wf * (0.09 + 0.07 * self.d.roll());
            self.around(x, y, wide * 1.2, wide * 0.4, |m, i, px, py| {
                let t = m.across(px, x).abs() / wide;
                let up = (py - y) / (wide * 0.17);
                if t.powi(4) + up * up + 0.6 * (m.grain(210 + k, px, py, 9.0) - 0.5) < 0.9 {
                    m.rock[i] = true;
                }
            });
            self.around(x, y + wide * 0.22, wide * 0.75, wide * 0.3, |m, i, px, py| {
                if !m.rock[i] && m.is_rock(px, py - 1.0) && m.grain(211, px, py, 6.0) > 0.35 {
                    m.lamp[i] = true;
                }
            });
        }
    }
    /// A hot vent, and places nearby where the heat may break out later.
    fn vent_group(&mut self, x: f32, from: f32, strong: f32, near: f32) {
        let group = 1000 + self.vents.len();
        for k in 0..3 {
            let off = if k == 0 { 0.0 } else { near * (0.6 + 0.5 * self.d.roll()) * if (k == 1) == (group % 2 == 0) { 1.0 } else { -1.0 } };
            if let Some(v) = self.chimney(x + off, from, strong) {
                // Not where the water is so high that it would warm nothing but the surface.
                if k == 0 || v.y > self.h as f32 * 0.3 {
                    self.vents.push(Vent { group, ..v });
                }
            }
        }
    }
    /// Builds a chimney on the first ground below a place.
    fn chimney(&mut self, x: f32, from: f32, strong: f32) -> Option<Vent> {
        let x = x.rem_euclid(self.w as f32);
        let mut from = from;
        // Out of the rock first, if the place lies inside.
        while from > 2.0 && self.is_rock(x, from) {
            from -= 1.0;
        }
        let y = self.ground_below(x, from);
        if y < 6.0 {
            return None;
        }
        let high = (self.h as f32 * 0.04 * strong).clamp(3.0, 14.0);
        let foot = high * 0.45 + 1.5;
        let far = y - high;
        self.around(x, y - high / 2.0 + 1.0, foot, high / 2.0 + 2.0, |m, i, px, py| {
            if m.across(px, x).abs() < foot * ((py - far) / high).clamp(0.0, 1.0) {
                m.rock[i] = true;
            }
        });
        let white = self.d.roll() < 0.45;
        Some(Vent { x, y: y - high, strong, white, group: 0 })
    }

    /// Which patches the lava of a volcano reaches, by how far they are from the rock: up around the crater and down the sides.
    fn lava(&self, c: &Cone, base: &[u32]) -> Vec<(u32, f32)> {
        let mut far: Vec<f32> = base.iter().map(|g| if g & ROCK != 0 { 0.0 } else { 99.0 }).collect();
        let mut out = Vec::new();
        let (x0, x1) = ((c.x - c.wide) as i32, (c.x + c.wide) as i32);
        let y1 = (self.h as f32 * 0.8) as i32;
        let y0 = (c.top - GROWS * 1.6).max(self.h as f32 * 0.12) as i32;
        for turn in 0..4 {
            let row = |k: i32| if turn % 2 == 0 { y0 + k } else { y1 - k };
            let step = if turn % 2 == 0 { -1 } else { 1 };
            for y in (1..y1 - y0).map(row) {
                for x in x0..=x1 {
                    let x = if turn < 2 { x } else { x0 + x1 - x };
                    let i = self.at(x, y);
                    let near = [(x, y + step, 1.0), (x - 1, y + step, 1.41), (x + 1, y + step, 1.41), (x - 1, y, 1.0), (x + 1, y, 1.0)];
                    far[i] = near.iter().map(|n| far[self.at(n.0, n.1)] + n.2).fold(far[i], f32::min);
                }
            }
        }
        for y in y0..y1 {
            for x in x0..=x1 {
                let i = self.at(x, y);
                let t = self.across(x as f32 + 0.5, c.x).abs();
                // The throat of the crater stays open, and the lava runs out toward the foot.
                let throat = c.crater * 0.45 + 2.0;
                let d = far[i] * (0.7 + 0.6 * self.grain(150, x as f32, y as f32, 12.0)) + 5.0 * (t / c.wide).powi(3) + (throat + 2.0 - t).max(0.0) * 3.0;
                if far[i] > 0.0 && t > throat && d < GROWS {
                    out.push((i as u32, d));
                }
            }
        }
        out
    }

    // ---- making it fit ----

    /// Numbers all bodies of water (or of rock) and says how large each is.
    fn bodies(&self, of: bool) -> (Vec<u32>, Vec<u32>) {
        let mut mark = vec![0u32; self.rock.len()];
        let mut sizes = vec![0u32];
        let mut open = Vec::new();
        for start in 0..self.rock.len() {
            if mark[start] != 0 || self.rock[start] != of {
                continue;
            }
            let n = sizes.len() as u32;
            sizes.push(0);
            mark[start] = n;
            open.push(start);
            while let Some(i) = open.pop() {
                sizes[n as usize] += 1;
                for j in self.sides(i).into_iter().flatten() {
                    if mark[j] == 0 && self.rock[j] == of {
                        mark[j] = n;
                        open.push(j);
                    }
                }
            }
        }
        (mark, sizes)
    }
    fn sides(&self, i: usize) -> [Option<usize>; 4] {
        let (x, y, w) = (i % self.w, i / self.w, self.w);
        let round = |from: usize| !(self.cut && x == from);
        [round(w - 1).then_some(y * w + (x + 1) % w), round(0).then_some(y * w + (x + w - 1) % w), (y > 0).then(|| i.wrapping_sub(w)), (y + 1 < self.h).then_some(i + w)]
    }
    /// Fills tiny holes, clears crumbs of rock, and digs a way to every larger water that is closed off.
    fn join_up(&mut self) {
        let (mark, sizes) = self.bodies(true);
        for (i, n) in mark.iter().enumerate() {
            if *n > 0 && sizes[*n as usize] < 14 {
                self.rock[i] = false;
            }
        }
        let (mark, sizes) = self.bodies(false);
        for (i, n) in mark.iter().enumerate() {
            if *n > 0 && sizes[*n as usize] < 70 {
                self.rock[i] = true;
            }
        }
        // Each turn joins every closed water to its nearest neighbour.
        let mut seen = vec![0u32; self.rock.len()];
        let mut from = vec![0usize; self.rock.len()];
        let mut stamp = 0;
        for _ in 0..12 {
            let (mark, sizes) = self.bodies(false);
            let Some(main) = (1..sizes.len()).max_by_key(|n| sizes[*n]) else { return };
            if sizes.len() <= 2 {
                return;
            }
            let mut starts: Vec<Vec<usize>> = vec![Vec::new(); sizes.len()];
            for (i, n) in mark.iter().enumerate().filter(|(_, n)| **n > 0 && **n != main as u32) {
                starts[*n as usize].push(i);
            }
            for (lone, line) in starts.into_iter().enumerate().filter(|(_, l)| !l.is_empty()) {
                stamp += 1;
                let mut line = std::collections::VecDeque::from(line);
                for i in &line {
                    (from[*i], seen[*i]) = (*i, stamp);
                }
                let mut end = None;
                while let Some(i) = line.pop_front() {
                    if mark[i] != 0 && mark[i] != lone as u32 {
                        end = Some(i);
                        break;
                    }
                    for j in self.sides(i).into_iter().flatten() {
                        if seen[j] != stamp {
                            (from[j], seen[j]) = (i, stamp);
                            line.push_back(j);
                        }
                    }
                }
                let Some(end) = end else { return };
                let mut start = end;
                while from[start] != start {
                    start = from[start];
                }
                let w = self.w;
                let place = |i: usize| [(i % w) as f32 + 0.5, (i / w) as f32 + 0.5];
                self.dig(place(start), place(end), WAY);
                // The bend may have missed it, so there is always a straight way as well.
                let mut i = end;
                while from[i] != i {
                    let [x, y] = place(i);
                    self.around(x, y, 1.5, 1.5, |m, i, _, _| m.rock[i] = false);
                    i = from[i];
                }
            }
        }
    }
}

pub fn generate(w: u32, h: u32, seed: u32, plan: &MapPlan) -> Map {
    let mirror = plan.form == Form::Mirror;
    let wide = if mirror { w / 2 } else { w };
    let mut rare = wonders(wide, seed, plan);
    let mut raw = shape(wide, h, seed, plan, rare);
    // Where a small sea would be mostly rock, it goes without some of them.
    while raw.base.iter().filter(|g| **g & ROCK == 0).count() * 5 < raw.base.len() * 2 + raw.base.len() / 10 {
        let Some(n) = [KELP, ATOLL, HOLE, CITY, CRATER, STREAM].into_iter().find(|n| rare[n - CITY]) else { break };
        rare[n - CITY] = false;
        raw = shape(wide, h, seed, plan, rare);
    }
    if mirror {
        double(&mut raw, w as usize / 2);
    }
    finish(w, h, seed, plan, raw)
}

/// A sea before anything in it that needs to know all of it.
struct Raw {
    base: Vec<u32>,
    has: [bool; 6],
    places: Vec<(usize, [f32; 2])>,
    sites: Sites,
    /// Rock that turns to white lime.
    lime: Vec<u32>,
}

/// Puts the same sea next to itself, left and right swapped.
fn double(raw: &mut Raw, w: usize) {
    let twice = |i: u32| ((i as usize / w * 2 * w + i as usize % w) as u32, (i as usize / w * 2 * w + 2 * w - 1 - i as usize % w) as u32);
    let both = |all: &mut Vec<u32>| *all = all.iter().map(|i| twice(*i).0).chain(all.iter().map(|i| twice(*i).1)).collect();
    let far = |x: f32| 2.0 * w as f32 - x;
    raw.base = raw.base.chunks(w).flat_map(|row| row.iter().chain(row.iter().rev()).copied().collect::<Vec<_>>()).collect();
    both(&mut raw.lime);
    let s = &mut raw.sites;
    s.kelp = s.kelp.iter().map(|k| (twice(k.0).0, k.1)).chain(s.kelp.iter().map(|k| (twice(k.0).1, k.1))).collect();
    let fire = s.volcanoes.len();
    // The groups of all volcanoes still come first.
    let group = |g: usize, other: usize| if g < fire { g + other * fire } else { 2 * g + other };
    s.vents = s.vents.iter().map(|v| Vent { group: group(v.group, 0), ..*v }).chain(s.vents.iter().map(|v| Vent { x: far(v.x), group: group(v.group, 1), ..*v })).collect();
    s.vents.sort_by_key(|v| v.group);
    let old = std::mem::take(&mut s.volcanoes);
    s.volcanoes = old.iter().map(|v| Volcano { at: v.at, lava: v.lava.iter().map(|l| (twice(l.0).0, l.1)).collect() })
        .chain(old.iter().map(|v| Volcano { at: [far(v.at[0]), v.at[1]], lava: v.lava.iter().map(|l| (twice(l.0).1, l.1)).collect() }))
        .collect();
    let old = std::mem::take(&mut s.passes);
    for p in old {
        let mut other = Pass { at: p.at.map(|[x, y]| [far(x), y]), ways: p.ways.clone() };
        let mut own = p;
        own.ways.iter_mut().for_each(|w| w.iter_mut().for_each(|i| *i = twice(*i).0));
        other.ways.iter_mut().for_each(|w| w.iter_mut().for_each(|i| *i = twice(*i).1));
        s.passes.extend([own, other]);
    }
    // The ice lies over the seam, so both get the same share.
    // It is wider, because the mountains take the middle of it.
    if let Some((x, half)) = &mut s.ice {
        *x = w as f32;
        *half *= 1.7;
    }
    raw.places = raw.places.iter().flat_map(|(n, [x, y])| [(*n, [x / 2.0, *y]), (*n, [1.0 - x / 2.0, *y])]).collect();
}

fn shape(w: u32, h: u32, seed: u32, plan: &MapPlan, rare: [bool; 6]) -> Raw {
    let lands = chosen(seed, plan);
    let mut d = Dice(seed.wrapping_mul(747796405).wrapping_add(3));
    d.roll();
    let has = plan.areas.map(|a| match a {
        Wish::Always => true,
        Wish::Never => false,
        Wish::Any => d.roll() < 0.72,
    });
    let (wf, hf) = (w as f32, h as f32);
    let n = (w * h) as usize;
    let mut m = Maker { cut: plan.form == Form::Mirror, w: w as usize, h: h as usize, seed, d, rock: vec![false; n], soft: vec![false; n], lamp: vec![false; n], coral: vec![false; n], lime: vec![false; n], kelp: Vec::new(), zone: vec![255; n], vents: Vec::new(), cones: Vec::new(), passes: Vec::new(), river: None };

    // ---- which regions there are ----
    // What needs light lies as far below the surface in a deep sea as in a small one, or nearly so.
    let lift = plan.size.side().powf(0.75);
    let floor_of = |a: usize| match a {
        SHALLOWS => 0.44 / lift,
        DEEP => 0.95,
        VENTS => 0.88,
        BRINE => 0.8,
        CAVES => 0.46,
        _ => 0.84,
    };
    let hills_of = |a: usize| match a {
        DEEP => 0.06,
        BRINE => 0.03,
        SHALLOWS => 0.12,
        _ => 0.2,
    };
    let kinds: Vec<usize> = [SHALLOWS, DEEP, VENTS, BRINE, CAVES].into_iter().filter(|a| has[a - 1]).collect();
    let region = |area: usize, land: usize| Region { area, land, under: false, floor: floor_of(area), hills: hills_of(area), from: 0.0, wide: 1.0 };
    let mut all: Vec<Region> = Vec::new();
    // A large sea has everything more than once.
    let most = (wf / 95.0).floor().max(3.0) as usize;
    let least = ((wf / 165.0).round() as usize).clamp(4, most.max(4));
    let times = (wf / 1400.0).round().max(1.0) as usize;
    for _ in 0..times {
        all.extend(kinds.iter().map(|a| region(*a, PLAIN)));
        // Landmarks move into regions with a floor that suits them, or bring their own.
        for land in [GLOW, MAZE, VOLCANO, TRENCH, PILLARS].into_iter().filter(|l| lands[*l]) {
            let suits = |r: &Region| {
                r.land == PLAIN
                    && match land {
                        GLOW => r.area == CAVES,
                        MAZE => r.area == SHALLOWS,
                        TRENCH => r.area == DEEP,
                        VOLCANO => r.area == VENTS,
                        _ => r.area == 0,
                    }
            };
            match all.iter_mut().find(|r| suits(r)) {
                Some(r) => r.land = land,
                None => all.push(region(if land == MAZE && has[SHALLOWS - 1] { SHALLOWS } else { 0 }, land)),
            }
        }
        for land in (CITY..=CRATER).filter(|l| rare[*l - CITY]) {
            let floor = match land {
                KELP | HOLE if has[SHALLOWS - 1] => SHALLOWS,
                CITY | STREAM if has[DEEP - 1] => DEEP,
                _ => 0,
            };
            all.push(region(floor, land));
        }
        if lands[HIDDEN] {
            // A hidden sea needs a high seabed above it.
            match all.iter_mut().find(|r| !r.under && r.land != GLOW && ((r.area == SHALLOWS || r.land == MAZE) && r.land < CITY || r.area == SHALLOWS && r.land == PLAIN || r.area == CAVES && r.land == PLAIN)) {
                Some(r) => r.under = true,
                None => all.push(Region { under: true, ..region(0, PLAIN) }),
            }
        }
    }
    while all.len() < least {
        // More of what there is, and open sea in between.
        let k = (m.d.roll() * (kinds.len() * 2).max(1) as f32) as usize;
        all.push(region(kinds.get(k).copied().unwrap_or(0), PLAIN));
    }
    for r in &mut all {
        (r.floor, r.hills) = match r.land {
            GLOW => (0.42, 0.08),
            MAZE => (0.48 / lift, 0.05),
            TRENCH => (0.62, 0.05),
            VOLCANO => (0.86, 0.08),
            PILLARS => (r.floor.max(0.84), 0.06),
            CITY => (0.78, 0.05),
            ATOLL => (0.86, 0.06),
            KELP => (0.3 / lift, 0.04),
            HOLE => (0.2, 0.03),
            STREAM => (0.76, 0.03),
            CRATER => (0.74, 0.03),
            _ if r.under => (0.42, 0.07),
            _ => (r.floor + 0.08 * (m.d.roll() - 0.5), r.hills),
        };
    }
    if plan.form == Form::Shaft {
        // Deeper floors, or most of the well would be rock.
        all.iter_mut().for_each(|r| r.floor = 1.0 - (1.0 - r.floor) * 0.64);
    }
    // The best of a few orders: neighbours should differ.
    let same = |a: &Region, b: &Region| (a.area == b.area) as u32 * 3 + ((a.floor - b.floor).abs() < 0.15) as u32;
    let mut best = (u32::MAX, all.clone());
    for _ in 0..12 {
        for i in (1..all.len()).rev() {
            let j = (m.d.roll() * (i + 1) as f32) as usize % (i + 1);
            all.swap(i, j);
        }
        let bad = (0..all.len()).map(|i| same(&all[i], &all[(i + 1) % all.len()])).sum();
        if bad < best.0 {
            best = (bad, all.clone());
        }
    }
    let mut all = best.1;
    for r in &mut all {
        // In a large sea, most of the room is open water over the deep.
        let open = if r.land == PLAIN && !r.under && matches!(r.area, 0 | DEEP) { plan.size.side().powf(1.3) } else { 1.0 };
        r.wide = open * (0.75 + 0.6 * m.d.roll()) * if r.land == VOLCANO { 1.5 } else if r.under || matches!(r.land, GLOW | MAZE | PILLARS | STREAM) { 1.25 } else if matches!(r.land, CITY | ATOLL | KELP | CRATER) { 1.6 } else { 1.0 };
    }
    let sum: f32 = all.iter().map(|r| r.wide).sum();
    let mut from = 0.0;
    for r in &mut all {
        r.wide *= wf / sum;
        r.from = from;
        from += r.wide;
    }
    let count = all.len();

    // ---- the floor ----
    let mut area = vec![0usize; w as usize];
    let mut floor = vec![0.0f32; w as usize];
    for x in 0..w as usize {
        let fx = x as f32 + 0.5;
        let i = all.iter().rposition(|r| fx >= r.from).unwrap_or(0);
        let r = all[i];
        area[x] = r.area;
        let t = (fx - r.from) / r.wide - 0.5;
        let other = all[(i + if t > 0.0 { 1 } else { count - 1 }) % count];
        // How far from the border, in patches. Regions run into each other over a slope or a cliff.
        let near = (0.5 - t.abs()) * r.wide;
        let key = (if t > 0.0 { i } else { (i + count - 1) % count }) as u32;
        let slope = hf * (0.08 + 0.22 * Dice(seed ^ key.wrapping_mul(7919) ^ 0x51).roll()).min(r.wide / hf * 0.4);
        let k = 0.5 * (1.0 - smooth(near / slope));
        let k = if near < slope { k } else { 0.0 };
        let mix = |a: f32, b: f32| a * (1.0 - k) + b * k;
        let hills = mix(r.hills, other.hills);
        let bumps = (m.grain(1, fx, 0.0, 70.0) - 0.5) + 0.4 * (m.grain(2, fx, 0.0, 24.0) - 0.5);
        floor[x] = (mix(r.floor, other.floor) + bumps * hills + 0.02 * (m.grain(3, fx, 0.0, 7.0) - 0.5)).clamp(0.2, 0.975);
    }
    // Brine lies in a hollow, up to the height of its lower rim.
    let mut brine = vec![2.0f32; w as usize];
    for r in all.iter().filter(|r| r.area == BRINE) {
        let half = r.wide * 0.34;
        for x in 0..w as usize {
            let t = m.across(x as f32 + 0.5, r.mid()) / half;
            if t.abs() < 1.0 {
                floor[x] = 0.82 + 0.13 * (1.0 - t * t);
                brine[x] = 0.832;
            } else if t.abs() < 1.6 {
                // The land around it comes down to the rim.
                floor[x] = 0.82 + (floor[x] - 0.82) * smooth((t.abs() - 1.0) / 0.6);
            }
        }
    }
    for y in 0..h as usize {
        for x in 0..w as usize {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let v = fy / hf;
            // Ledges and overhangs, but not where brine must stay in its pool.
            let hang = if brine[x] < 1.0 { 0.0 } else { (m.grain(4, fx, fy, 30.0) - 0.5) * 0.09 + (m.grain(5, fx, fy, 11.0) - 0.5) * 0.03 };
            m.rock[y * w as usize + x] = if (v - floor[x]).abs() > 0.07 { v > floor[x] } else { v > floor[x] + hang };
        }
    }

    // ---- caves ----
    if has[CAVES - 1] {
        // A few cracks and hollows run through all thick rock.
        m.around(wf / 2.0, hf / 2.0, wf / 2.0, hf / 2.0, |m, i, px, py| {
            let x = px as usize % w as usize;
            let deep = py / hf - floor[x];
            if !m.rock[i] || deep < 0.03 || py > hf * 0.95 || brine[x] < 1.0 {
                return;
            }
            let bx = px + 14.0 * (m.grain(30, px, py, 17.0) - 0.5);
            let by = py + 14.0 * (m.grain(31, px, py, 17.0) - 0.5);
            let crack = (m.grain(33, bx, by * 1.3, 46.0) - 0.5).abs() < 0.022 && m.grain(34, px, py, 80.0) > 0.42;
            if crack || m.grain(35, bx, by * 1.5, 34.0) > 0.83 {
                m.rock[i] = false;
                m.zone[i] = CAVES as u8;
            }
        });
    }
    for r in all.iter().filter(|r| r.area == CAVES && r.land == PLAIN) {
        m.around(r.mid(), hf * 0.65, r.wide * 0.5, hf * 0.32, |m, i, px, py| {
            if py > hf * 0.95 || !m.rock[i] {
                return;
            }
            // Tunnels close toward the edge of the region, and run where soft noises cross their middle.
            let open = ((0.5 - (m.across(px, r.mid()) / r.wide).abs()) * 6.0 - (m.grain(22, px, py, 12.0) - 0.5) * 0.8).clamp(0.0, 1.0);
            let bx = px + 9.0 * (m.grain(20, px, py, 6.0) - 0.5);
            let by = py + 9.0 * (m.grain(21, px, py, 6.0) - 0.5);
            let a = m.grain(23, bx, by, 13.0) + 0.4 * m.grain(24, bx, by, 6.5);
            let b = m.grain(25, bx, by * 1.4, 13.0);
            // Halls between the tunnels.
            let hall = m.grain(26, px, py, 42.0);
            if (a - 0.7).abs() < 0.11 * open || (b - 0.5).abs() < 0.08 * open || hall > 1.25 - 0.5 * open {
                m.rock[i] = false;
            }
        });
    }

    // ---- landmarks ----
    let mut places: Vec<(usize, [f32; 2])> = Vec::new();
    for r in &all {
        let (x, half) = (r.mid(), r.wide / 2.0);
        if r.under {
            m.hidden(x, (half * 0.8).min(hf * 0.62));
            places.push((HIDDEN, [x / wf, 0.76]));
        }
        let y = match r.land {
            GLOW => {
                m.glowing(x, half * 0.8);
                0.74
            }
            MAZE => {
                m.maze(x, half * 0.95, floor[(x as usize).min(w as usize - 1)] + 0.03);
                0.34
            }
            TRENCH => {
                m.trench(x, (half * 0.3).clamp(7.0, (hf * 0.09).max(7.0)));
                0.82
            }
            VOLCANO => {
                m.volcano(x, (half * 0.95).min(hf * 0.5))
            }
            PILLARS => {
                m.pillars(x, half * 0.85);
                0.45
            }
            CITY => m.city(x, half * 0.9),
            ATOLL => {
                m.atoll(x, (half * 0.95).min(hf * 0.42));
                0.05
            }
            HOLE => m.hole(x, half * 0.9),
            STREAM => {
                m.stream(x, half * 0.95, &floor);
                0.84
            }
            // It strikes last, see below.
            CRATER => floor[(x.max(0.0) as usize).min(w as usize - 1)].clamp(0.68, 0.76),
            KELP => {
                m.shelf(x, half, 0.27 / lift);
                0.16
            }
            _ => continue,
        };
        places.push((r.land, [x / wf, y]));
    }
    if lands[ISLES] {
        // Over deep floors, in up to three layers.
        let n = (wf * hf / 26_000.0).round().clamp(3.0, 60.0) as usize;
        let mut first = None;
        let mut there: Vec<[f32; 3]> = Vec::new();
        for _ in 0..n * 8 {
            if there.len() >= n {
                break;
            }
            let size = hf * (0.035 + 0.075 * m.d.roll().powi(2)) + 6.0;
            let (x, y) = (m.d.roll() * wf, hf * (0.16 + 0.5 * m.d.roll()));
            let deep = floor[x as usize % w as usize] * hf;
            let alone = there.iter().all(|t| (m.across(t[0], x) / 1.35).hypot(t[1] - y) > t[2] + size + 6.0);
            let own = all.iter().rfind(|r| x >= r.from).is_some_and(|r| matches!(r.land, VOLCANO | PILLARS | MAZE | CITY | ATOLL | KELP | HOLE | STREAM | CRATER));
            if y + size * 1.3 < deep - 6.0 && alone && !own {
                m.isle(x, y, size);
                there.push([x, y, size]);
                if first.is_none_or(|f: [f32; 3]| size > f[2]) {
                    first = Some([x, y, size]);
                }
            }
        }
        if let Some([x, y, _]) = first {
            places.push((ISLES, [x / wf, y / hf]));
        }
    }
    if lands[BASINS] {
        // Mountains on borders between regions, as far apart as they get.
        let n = ((wf / 480.0).round() as usize).clamp(2, count.max(2));
        let turn = (m.d.roll() * count as f32) as usize;
        let mut taken: Vec<usize> = Vec::new();
        for k in 0..n {
            // Not on top of a rare place, if there is room elsewhere.
            let free = |i: &usize| [*i, *i + count - 1].iter().all(|i| all[i % count].land < CITY || all[i % count].land == PLAIN) && !taken.contains(&(i % count));
            let first = (turn + k * count / n) % count;
            let i = (first..first + count).find(free).unwrap_or(first) % count;
            taken.push(i);
            let r = all[i];
            // A mirrored sea gets its own mountain there.
            let r = if m.cut && r.from < 1.0 { all[count / 2] } else { r };
            m.wall(r.from, plan.size.side());
            // Small seas have no room for a lagoon.
            if k == 0 && plan.size != crate::map::Size::Small {
                m.lagoon(r.from);
            }
            if k == 0 {
                places.push((BASINS, [r.from / wf, 0.4]));
            }
        }
    }
    match plan.form {
        // Mountains at the seam keep the two halves apart, but for a narrow way.
        Form::Mirror => m.wall(0.0, plan.size.side()),
        Form::Shattered => m.shatter(),
        Form::Shaft => m.ledges(),
        _ => {}
    }
    for r in all.iter().filter(|r| r.land == CRATER) {
        m.crater(r.mid(), r.wide * 0.475, &floor);
    }
    for r in all.iter().filter(|r| r.area == VENTS && r.land != VOLCANO && r.land != CRATER) {
        for f in [0.22, 0.5, 0.78] {
            let strong = 0.7 + 0.3 * m.d.roll();
            m.vent_group(r.from + r.wide * f, hf * 0.25, strong, r.wide * 0.16);
        }
    }
    m.join_up();
    // Groups in order, those of the volcanoes first.
    m.vents.sort_by_key(|v| v.group);
    let mut last = usize::MAX;
    let mut count = m.cones.len();
    for v in m.vents.iter_mut().filter(|v| v.group >= 1000) {
        if std::mem::replace(&mut last, v.group) != v.group {
            count += 1;
        }
        v.group = count - 1;
    }

    // ---- the ice ----
    let ice = has[ICE - 1].then(|| {
        // Where the most open water lies at the surface.
        let half = wf * (0.09 + 0.07 * m.d.roll());
        let tries: [f32; 9] = std::array::from_fn(|_| m.d.roll() * wf);
        let open = |x: f32| (0..24).filter(|k| {
            let at = (x + half * (*k as f32 / 12.0 - 1.0)).rem_euclid(wf);
            // Corals and kelp need the sun.
            !m.is_rock(at, 2.0) && !all.iter().rfind(|r| at >= r.from).is_some_and(|r| matches!(r.land, ATOLL | KELP))
        }).count();
        (tries.into_iter().max_by_key(|x| open(*x)).unwrap_or(0.0), half)
    });
    let mut base = vec![0u32; n];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let i = y * w as usize + x;
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let v = fy / hf;
            // The areas run into each other without straight borders.
            let bend = |k: u32, size: f32| (m.grain(k, fx, fy, size) - 0.5) + 0.4 * (m.grain(k + 1, fx, fy, size * 0.3) - 0.5);
            let v_off = v + 0.09 * bend(142, 40.0);
            let x_off = (fx + 34.0 * bend(140, 50.0)).rem_euclid(wf) as usize % w as usize;
            // Brine stays in its pool, and nothing else gets in.
            let mut zone = if area[x] == BRINE || area[x_off] == BRINE { if area[x] == BRINE { BRINE } else { 0 } } else { area[x_off] };
            if zone == CAVES && v_off < floor[x] - 0.05 || zone == BRINE && v < brine[x] || zone == DEEP && v_off < 0.6 || zone == VENTS && v_off < 0.62 || zone == SHALLOWS && v_off > 0.55 {
                zone = 0;
            }
            if m.zone[i] < 8 {
                zone = m.zone[i] as usize;
            }
            let warm = match zone {
                SHALLOWS => 1.15,
                DEEP => 0.75,
                _ => 1.05 - 0.25 * v,
            };
            base[i] = ((warm / 2.0 * 255.0) as u32) << 8 | (zone as u32) << 24 | (m.rock[i] as u32) << 28 | if m.lamp[i] { LAMP } else { 0 };
        }
    }
    soften(&mut base, w as usize);
    // That may have closed a narrow way.
    m.rock = base.iter().map(|g| g & ROCK != 0).collect();
    m.join_up();
    base.iter_mut().zip(&m.rock).for_each(|(g, rock)| *g = *g & !ROCK | if *rock { ROCK } else { 0 });
    paint_rock(&mut base, w as usize, seed);
    for (g, soft) in base.iter_mut().zip(&m.soft) {
        if *soft && *g & ROCK != 0 {
            *g = *g & !crate::map::KIND_B | KIND_A;
        }
    }
    let mut passes = std::mem::take(&mut m.passes);
    for p in &mut passes {
        p.ways[0].retain(|i| base[*i as usize] & ROCK == 0);
        p.ways[1].retain(|i| base[*i as usize] & ROCK != 0);
        // A place that really opens and closes.
        for (at, way) in p.at.iter_mut().zip(&p.ways) {
            let far = |i: &u32| m.across((*i % w) as f32 + 0.5, at[0]).hypot((*i / w) as f32 + 0.5 - at[1]);
            if let Some(i) = way.iter().min_by(|a, b| far(a).total_cmp(&far(b))) {
                *at = [(*i % w) as f32 + 0.5, (*i / w) as f32 + 0.5];
            }
        }
    }
    for (g, _) in base.iter_mut().zip(&m.coral).filter(|(g, coral)| **coral && **g & ROCK != 0) {
        *g = *g & !(KIND_A | crate::map::KIND_B) | crate::nature::BUILT;
    }
    // An earthquake can only move a way that is there. In the newest shapes other landmarks may lie across it.
    if !matches!(plan.form, Form::Grand | Form::Broad | Form::Endless | Form::Abyss | Form::Trench | Form::Lagoon | Form::Murky) {
        passes.retain(|p| p.ways.iter().all(|w| !w.is_empty()));
    }
    // Kelp grows last, so that it stands on the ground as it is.
    for r in all.iter().filter(|r| r.land == KELP) {
        let before = m.kelp.len();
        m.forest(r.mid(), r.wide * 0.46);
        // Its sign stands in the middle of what really grew.
        let own = &m.kelp[before..];
        let off = own.iter().map(|k| m.across((k.0 % w) as f32, r.mid())).sum::<f32>() / own.len().max(1) as f32;
        if let Some(p) = places.iter_mut().find(|p| p.0 == KELP && p.1[0] == r.mid() / wf) {
            p.1[0] = ((r.mid() + off) / wf).rem_euclid(1.0);
        }
    }
    let volcanoes = m.cones.iter().map(|c| Volcano { at: [c.x, c.top], lava: m.lava(c, &base) }).collect();
    let sites = Sites { river: m.river, vents: m.vents, volcanoes, passes, ice, kelp: m.kelp, ..Default::default() };
    let lime = (0..n).filter(|i| m.lime[*i] && base[*i] & ROCK != 0).map(|i| i as u32).collect();
    Raw { base, has, places, sites, lime }
}

fn finish(w: u32, h: u32, seed: u32, plan: &MapPlan, raw: Raw) -> Map {
    let Raw { base, mut has, places, mut sites, lime } = raw;
    let n = (w * h) as usize;
    crate::nature::find_sites(&base, w as usize, seed, &mut sites);
    sites.chalk.extend(lime);
    let state = Nature::new(seed, plan).state(&sites, w as usize, 0.0);
    let ground = lay(&base, &sites, &state, w as usize, seed, plan);
    has[ICE - 1] = false;
    // What the regions brought along on their own counts too.
    let mut sums = [0; 8];
    ground.iter().filter(|g| **g & ROCK == 0).for_each(|g| sums[(*g >> 24 & 7) as usize] += 1);
    for a in 1..=6 {
        has[a - 1] |= sums[a] > n / 200;
    }
    Map { ground, has, places, base, sites }
}
