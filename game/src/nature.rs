//! What changes in a sea by itself: storms, the moon and its tides, ice, eruptions, hot vents that move, earthquakes,
//! and very rarely a meteor. All of it follows from the seed and the age of the world, so a world that is rewound meets the
//! same weather again, and nothing about it has to be saved.
use crate::map::{light_up, Map, MapPlan, DEEP, ICE, KIND_A, KIND_B, ROCK, VENTS};
use crate::species::Dice;
use crate::tree::{self, Event};
use crate::world::{Sky, DAY, YEAR};

/// How much happens by itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wild {
    Off,
    Calm,
    Normal,
    Wild,
}
impl Wild {
    pub const ALL: [Self; 4] = [Self::Off, Self::Calm, Self::Normal, Self::Wild];
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Off => ("Nothing", "Only day and night and the seasons. The sea itself stays as it is"),
            Self::Calm => ("Calm", "Weather, tides, drifting ice, and hot vents that slowly move"),
            Self::Normal => ("Normal", "Also eruptions, earthquakes, ice ages, and very rarely a meteor"),
            Self::Wild => ("Wild", "All of it, and much more often"),
        }
    }
    fn calm(self) -> bool {
        matches!(self, Self::Off | Self::Calm)
    }
    /// How often something comes, compared with the normal pace.
    fn pace(self) -> f64 {
        match self {
            Self::Off | Self::Normal => 1.0,
            Self::Calm => 0.5,
            Self::Wild => 2.4,
        }
    }
}

// Seconds between two of a kind, at the normal pace.
const STORMS: f64 = 420.0;
const ERUPTIONS: f64 = 1500.0;
const MOVES: f64 = 2700.0;
const QUAKES: f64 = 2600.0;
const CLIMATES: f64 = 9000.0;
const METEORS: f64 = 24_000.0;
const ECLIPSES: f64 = 3600.0;
/// Seconds from one new moon to the next.
pub const MONTH: f64 = 6.0 * DAY;
const ERUPTION_LASTS: f64 = 80.0;
/// How long a vent takes to go out or to open.
const FADE: f64 = 60.0;
/// How long dust darkens the sky after a meteor.
const DUST: f64 = 2.6 * DAY;
/// Seconds that a meteor can be seen before it hits.
pub const FALL: f64 = 7.0;
/// How many patches a volcano can grow.
pub const GROWS: f32 = 13.0;

/// A place where a hot vent is, or could open one day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vent {
    pub x: f32,
    /// The patch above its chimney.
    pub y: f32,
    pub strong: f32,
    pub white: bool,
    /// One vent of each group is open at a time. The first `volcanoes` groups belong to volcanoes and stay.
    pub group: usize,
}
/// A volcano and the patches that its lava can turn to stone, with how far each is from the rock of today.
#[derive(Clone, Debug, PartialEq)]
pub struct Volcano {
    pub at: [f32; 2],
    pub lava: Vec<(u32, f32)>,
}
/// A mountain between two basins, with a way through it that is open at first and another one that is not.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Pass {
    pub at: [[f32; 2]; 2],
    /// The rock that has to fall to close the first way, and the rock in the second one.
    pub ways: [Vec<u32>; 2],
}
/// Everything in a sea that can change.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sites {
    pub vents: Vec<Vent>,
    pub volcanoes: Vec<Volcano>,
    pub passes: Vec<Pass>,
    /// The middle of the ice and half its width in an average year, in patches.
    pub ice: Option<(f32, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sheet {
    at: f32,
    half: f32,
    thick: f32,
    /// How far the sheet has moved since the beginning, so that its shape moves along.
    moved: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Berg {
    x: f32,
    half: f32,
    deep: f32,
    seed: u32,
}
/// How the changing parts of a sea are at one moment.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct State {
    vents: Vec<f32>,
    grown: Vec<f32>,
    open: Vec<[bool; 2]>,
    sheet: Option<Sheet>,
    bergs: Vec<Berg>,
}

/// The weather and the sky at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Weather {
    /// From 0 to 1.
    pub storm: f32,
    pub rain: f32,
    /// 0 is a new moon and 0.5 a full one.
    pub moon: f32,
    /// Which way the tide runs, and how strongly: from -1 to 1.
    pub tide: f32,
    /// How much of the sun is covered by the moon.
    pub eclipse: f32,
    /// How much dust is in the air.
    pub dust: f32,
    /// 1 in an ice age, -1 in a warm age.
    pub climate: f32,
    /// Seconds since a meteor came into sight, or below 0, and where it comes down, from 0 to 1.
    pub meteor: f32,
    pub meteor_at: f32,
    /// How strongly the wind blows over the sea, about 1 most of the time, and how far its pattern has moved around the world.
    /// In lazy years it hardly blows, and less food comes up from the deep.
    pub wind: f32,
    pub wind_at: f32,
    /// How strongly the ground shakes.
    pub quake: f32,
    /// How strongly a volcano erupts right now.
    pub eruption: f32,
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn near(v: f64, step: f32) -> f32 {
    (v as f32 / step).round() * step
}

/// When things happen in one world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nature {
    seed: u32,
    wild: Wild,
    /// Seas from before there were landmarks only get the weather.
    classic: bool,
}
// Numbers that keep the dice of different things apart.
const K_STORM: u32 = 1;
const K_ERUPT: u32 = 100;
const K_MOVE: u32 = 200;
const K_QUAKE: u32 = 400;
const K_CLIMATE: u32 = 500;
const K_METEOR: u32 = 501;
const K_ECLIPSE: u32 = 502;
const K_WIND: u32 = 503;
const K_BERG: u32 = 600;

impl Nature {
    pub fn new(seed: u32, plan: &MapPlan) -> Self {
        Self { seed, wild: plan.wild, classic: plan.classic }
    }
    /// A number from 0 to 1 that belongs to the `n`th time something happens.
    fn roll(&self, what: u32, n: i64, more: u32) -> f64 {
        let mut d = Dice(self.seed ^ what.wrapping_mul(2654435761) ^ (n as u32).wrapping_mul(374761393) ^ more.wrapping_mul(668265263));
        d.roll();
        d.roll() as f64
    }
    /// When something happens for the `n`th time, if it does so once in every stretch of `every` seconds.
    fn time(&self, what: u32, every: f64, n: i64) -> f64 {
        (n as f64 + 0.25 + 0.6 * self.roll(what, n, 0)) * every
    }
    /// How often something has happened by now.
    fn count(&self, what: u32, every: f64, age: f64) -> i64 {
        let n = (age / every).floor() as i64;
        n + (n >= 0 && self.time(what, every, n) <= age) as i64
    }
    /// The last time it happened, and which one that was.
    fn last(&self, what: u32, every: f64, age: f64) -> Option<(i64, f64)> {
        let n = self.count(what, every, age) - 1;
        (n >= 0).then(|| (n, self.time(what, every, n)))
    }
    fn every(&self, seconds: f64) -> f64 {
        seconds / self.wild.pace()
    }

    pub fn weather(&self, sites: &Sites, age: f64) -> Weather {
        let month = (age / MONTH + 0.2).fract();
        let mut w = Weather { moon: month as f32, meteor: -1.0, ..Default::default() };
        if self.wild == Wild::Off {
            return w;
        }
        // Tides turn four times a day, and run strongest at new and full moon.
        let spring = 0.6 + 0.4 * (month * 2.0 * std::f64::consts::TAU).cos();
        w.tide = ((age / DAY * 2.0 * std::f64::consts::TAU).sin() * spring) as f32;
        let every = self.every(STORMS);
        if let Some((n, at)) = self.last(K_STORM, every, age) {
            // Autumn and winter are the stormy half of the year.
            let rough = 0.5 - 0.5 * ((at / DAY / YEAR).fract() * std::f64::consts::TAU).sin();
            let much = (0.15 + 0.6 * self.roll(K_STORM, n, 1) + 0.45 * rough).min(1.0);
            let lasts = 60.0 + 70.0 * self.roll(K_STORM, n, 2);
            let t = age - at;
            let shape = smooth(t / 18.0) * smooth((lasts - t) / 25.0);
            w.rain = (shape * much.max(0.35)) as f32;
            // Weak ones are only rain.
            w.storm = (shape * smooth((much - 0.25) / 0.6)) as f32;
        }
        if let Some(at) = self.eclipse(age) {
            let t = (age - at) / 16.0;
            w.eclipse = (1.0 - smooth(t.abs())) as f32;
        }
        if !self.classic {
            w.wind = self.wind(age) as f32 * (1.0 + 0.3 * w.climate) + 0.6 * w.storm;
            w.wind_at = (age / (5.0 * DAY)).fract() as f32;
        }
        w.climate = self.climate(age) as f32;
        if self.wild.calm() || self.classic {
            return w;
        }
        if let Some((n, at)) = self.meteor(age + FALL) {
            w.meteor_at = self.roll(K_METEOR, n, 1) as f32;
            let t = age - at;
            if t < 40.0 {
                w.meteor = (t + FALL) as f32;
            }
            if t > 0.0 {
                w.dust = (smooth(t / 12.0) * smooth((DUST - t) / (DUST * 0.6))) as f32;
                w.quake = (1.0 - t / 9.0).max(0.0) as f32;
            }
        }
        for (k, _) in sites.passes.iter().enumerate() {
            if let Some((_, at)) = self.last(K_QUAKE + k as u32, self.every(QUAKES), age) {
                w.quake = w.quake.max((0.8 * (1.0 - (age - at) / 8.0)).max(0.0) as f32);
            }
        }
        for k in 0..sites.volcanoes.len() {
            w.eruption = w.eruption.max(self.eruption(k, age) as f32);
        }
        w.quake = w.quake.max(0.12 * w.eruption);
        w
    }
    /// The middle of the last or the coming eclipse. That takes a new moon, and the sun stands high for it.
    fn eclipse(&self, age: f64) -> Option<f64> {
        let k = (age / MONTH + 0.2).round() as i64;
        let often = MONTH / self.every(ECLIPSES);
        let noon = (((k as f64 - 0.2) * MONTH / DAY - 0.25).round() + 0.25) * DAY;
        (noon > 0.0 && self.roll(K_ECLIPSE, k, 0) < often).then_some(noon)
    }
    /// The wind without storms. It blows harder in winter, and every few years it goes to sleep.
    fn wind(&self, age: f64) -> f64 {
        let year = age / DAY / YEAR;
        let of = |n: i64| if self.lazy(n) { 0.15 } else { 0.75 + 0.35 * self.roll(K_WIND, n, 1) };
        let n = year.floor() as i64;
        let much = of(n) + (of(n + 1) - of(n)) * smooth((year.fract() - 0.8) / 0.2);
        much * (1.0 - 0.2 * (year * std::f64::consts::TAU).sin())
    }
    /// Whether the wind sleeps in this year.
    fn lazy(&self, year: i64) -> bool {
        !self.wild.calm() && year > 0 && self.roll(K_WIND, year, 0) < 0.24
    }
    fn meteor(&self, age: f64) -> Option<(i64, f64)> {
        self.last(K_METEOR, self.every(METEORS), age)
    }
    /// From -1, a warm age, to 1, an ice age.
    fn climate(&self, age: f64) -> f64 {
        if self.wild.calm() || self.classic {
            return 0.0;
        }
        let every = self.every(CLIMATES);
        let Some((n, at)) = self.last(K_CLIMATE, every, age) else { return 0.0 };
        let (cold, lasts) = self.age_of(n);
        let t = age - at;
        let much = smooth(t / 300.0) * smooth((lasts + 300.0 - t) / 300.0);
        if cold { much } else { -much }
    }
    /// Whether this age is a cold one, and how long it lasts.
    fn age_of(&self, n: i64) -> (bool, f64) {
        (self.roll(K_CLIMATE, n, 1) < 0.62, (0.16 + 0.12 * self.roll(K_CLIMATE, n, 2)) * CLIMATES / self.wild.pace())
    }
    /// How strongly the `k`th volcano erupts.
    fn eruption(&self, k: usize, age: f64) -> f64 {
        if self.wild.calm() || self.classic {
            return 0.0;
        }
        self.last(K_ERUPT + k as u32, self.every(ERUPTIONS), age).map_or(0.0, |(_, at)| {
            let t = age - at;
            smooth(t / 5.0) * smooth((ERUPTION_LASTS - t) / 45.0)
        })
    }

    /// Light and warmth with the weather in them, as factors of what they would be without.
    pub fn light(w: &Weather) -> f32 {
        (1.0 - 0.45 * w.storm - 0.12 * w.rain) * (1.0 - 0.9 * w.eclipse) * (1.0 - 0.72 * w.dust)
    }
    pub fn warmth(w: &Weather) -> f32 {
        1.0 - 0.05 * w.climate - 0.04 * w.dust
    }

    /// How the sea itself is at this age. The numbers are rounded, so that nothing is laid out anew for a hair.
    pub fn state(&self, sites: &Sites, w: usize, age: f64) -> State {
        let fixed = self.wild == Wild::Off;
        let age = if fixed { 0.0 } else { age };
        let groups = sites.vents.iter().map(|v| v.group + 1).max().unwrap_or(0);
        let mut vents = vec![0.0f32; sites.vents.len()];
        for g in 0..groups {
            let own: Vec<usize> = (0..vents.len()).filter(|i| sites.vents[*i].group == g).collect();
            if g < sites.volcanoes.len() {
                own.iter().for_each(|i| vents[*i] = near(0.6 + 0.9 * self.eruption(g, age), 0.05));
                continue;
            }
            if own.is_empty() {
                continue;
            }
            let last = if fixed || own.len() < 2 { None } else { self.last(K_MOVE + g as u32, self.every(MOVES), age) };
            match last {
                None => vents[own[0]] = 1.0,
                Some((n, at)) => {
                    let t = age - at;
                    vents[own[n as usize % own.len()]] = near(1.0 - smooth(t / FADE), 0.05);
                    vents[own[(n as usize + 1) % own.len()]] = near(smooth((t - FADE * 0.5) / FADE), 0.05);
                }
            }
        }
        let rough = !self.wild.calm();
        let grown = (0..sites.volcanoes.len()).map(|k| {
            let every = self.every(ERUPTIONS);
            let n = if rough { self.count(K_ERUPT + k as u32, every, age) } else { 0 };
            // The last one is still growing while it erupts.
            let new = if n > 0 { 1.0 - ((age - self.time(K_ERUPT + k as u32, every, n - 1)) / ERUPTION_LASTS).clamp(0.0, 1.0) } else { 0.0 };
            near((n as f64 - new) * 1.3, 0.25).min(GROWS)
        });
        let open = (0..sites.passes.len()).map(|k| Self::ways(if rough { self.count(K_QUAKE + k as u32, self.every(QUAKES), age) } else { 0 }));
        let (sheet, bergs) = sites.ice.map_or((None, Vec::new()), |ice| self.ice(ice, w as f64, age, fixed));
        State { vents, grown: grown.collect(), open: open.collect(), sheet, bergs }
    }
    /// Which ways through a mountain are open after so many earthquakes.
    fn ways(quakes: i64) -> [bool; 2] {
        [[true, false], [false, false], [false, true], [true, true]][quakes.rem_euclid(4) as usize]
    }
    fn sheet(&self, (at, half): (f32, f32), w: f64, age: f64) -> Sheet {
        let year = age / DAY / YEAR;
        // Ice is thickest at the end of winter.
        let cold = -((year - 0.1) * std::f64::consts::TAU).sin();
        let climate = self.climate(age);
        let half = half as f64 * (1.0 + 0.28 * cold) * if climate > 0.0 { 1.0 + 1.6 * climate } else { 1.0 + 0.8 * climate };
        let moved = w * 0.1 * (year / 5.0 * std::f64::consts::TAU).sin();
        Sheet { at: near(at as f64 + moved, 0.5), half: near(half.min(w * 0.4), 0.5), thick: near((1.0 + 0.35 * cold + if climate > 0.0 { 0.9 * climate } else { 0.6 * climate }).max(0.2), 0.04), moved: near(moved, 0.5) }
    }
    fn ice(&self, ice: (f32, f32), w: f64, age: f64, fixed: bool) -> (Option<Sheet>, Vec<Berg>) {
        if fixed {
            return (Some(Sheet { at: ice.0, half: ice.1, thick: 1.0, moved: 0.0 }), Vec::new());
        }
        let mut bergs = Vec::new();
        let long = DAY * YEAR;
        let year = (age / long).floor() as i64;
        for y in (year - 1).max(0)..=year {
            for k in 0..4 {
                let roll = |n: u32| self.roll(K_BERG + k, y, n);
                // They break off in spring and summer.
                let born = (y as f64 + 0.04 + 0.38 * roll(1)) * long;
                let lasts = 500.0 + 700.0 * roll(2);
                let t = age - born;
                if t < 0.0 || t > lasts {
                    continue;
                }
                let from = self.sheet(ice, w, born);
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                let left = 1.0 - (t / lasts).powi(2);
                let half = (5.0 + 9.0 * roll(3)) * left;
                if half < 2.0 {
                    continue;
                }
                let x = from.at as f64 + side * (from.half as f64 * 0.9 + (0.05 + 0.09 * roll(4)) * t) + 3.0 * (t * 0.02).sin();
                bergs.push(Berg { x: near(x, 0.5), half: near(half, 0.5), deep: near(half * (0.6 + 0.7 * roll(5)), 0.5), seed: self.seed ^ (y as u32 * 8 + k) });
            }
        }
        (Some(self.sheet(ice, w, age)), bergs)
    }

    /// What happened after `from` and up to `to`, in order, for the history of the world.
    pub fn events(&self, sites: &Sites, w: usize, h: usize, from: f64, to: f64) -> Vec<Event> {
        let mut out = Vec::new();
        if self.wild == Wild::Off || to <= from {
            return out;
        }
        let size = [w as f32, h as f32];
        let mut each = |what: u32, every: f64, f: &mut dyn FnMut(i64, f64) -> Option<(u32, [f32; 2])>| {
            for n in self.count(what, every, from).max(0)..self.count(what, every, to) {
                let age = self.time(what, every, n);
                if let Some((kind, at)) = f(n, age) {
                    out.push(Event { age, what: kind, species: tree::place(at[0] / size[0], at[1] / size[1]) });
                }
            }
        };
        if !self.classic {
            for g in sites.volcanoes.len()..sites.vents.iter().map(|v| v.group + 1).max().unwrap_or(0) {
                let own: Vec<&Vent> = sites.vents.iter().filter(|v| v.group == g).collect();
                if own.len() > 1 {
                    each(K_MOVE + g as u32, self.every(MOVES), &mut |n, _| {
                        let v = own[(n as usize + 1) % own.len()];
                        Some((tree::VENT, [v.x, v.y]))
                    });
                }
            }
            if !self.wild.calm() {
                for (k, v) in sites.volcanoes.iter().enumerate() {
                    each(K_ERUPT + k as u32, self.every(ERUPTIONS), &mut |_, _| Some((tree::ERUPTION, v.at)));
                }
                for (k, p) in sites.passes.iter().enumerate() {
                    each(K_QUAKE + k as u32, self.every(QUAKES), &mut |n, _| {
                        let (old, new) = (Self::ways(n), Self::ways(n + 1));
                        let way = (0..2).find(|i| old[*i] != new[*i]).unwrap_or(0);
                        Some((if new[way] { tree::PASS_OPEN } else { tree::PASS_SHUT }, p.at[way]))
                    });
                }
                each(K_METEOR, self.every(METEORS), &mut |n, _| Some((tree::METEOR, [self.roll(K_METEOR, n, 1) as f32 * size[0], 0.0])));
                let at = sites.ice.map_or(0.0, |i| i.0);
                each(K_CLIMATE, self.every(CLIMATES), &mut |n, _| Some((if self.age_of(n).0 { tree::ICE_AGE } else { tree::WARM_AGE }, [at, 0.0])));
                // The end of an age comes a while after its beginning.
                for n in 0..=(to / self.every(CLIMATES)) as i64 {
                    let end = self.time(K_CLIMATE, self.every(CLIMATES), n) + self.age_of(n).1 + 300.0;
                    if end > from && end <= to {
                        out.push(Event { age: end, what: tree::AGE_OVER, species: tree::place(at / size[0], 0.0) });
                    }
                }
            }
        }
        out.sort_by(|a, b| a.age.total_cmp(&b.age));
        out
    }
}

/// Where a wave of a sheet or an iceberg is, from 0 to 1.
fn grain(seed: u32, x: f32, size: f32, w: usize) -> f32 {
    let n = (w as f32 / size).round().max(2.0);
    crate::map::noise(seed, x / w as f32 * n, 7.0, n as i32)
}

/// Lays the changing things over the ground that stays. `base` has no vents, no ice and no light.
/// The lowest bit of its light says that the player shaped the rock there, and the next one that the player put out the heat.
pub fn lay(base: &[u32], sites: &Sites, state: &State, w: usize, seed: u32, plan: &MapPlan) -> Vec<u32> {
    let h = base.len() / w;
    let (wf, hf) = (w as f32, h as f32);
    let across = |a: f32, b: f32| (a - b) - wf * ((a - b) / wf).round();
    let mut ground = base.to_vec();
    let own = |i: usize| base[i] & 1 != 0;
    let to_rock = |g: &mut u32, kind: u32| *g = *g & !(KIND_A | KIND_B) | ROCK | kind;
    for (v, grown) in sites.volcanoes.iter().zip(&state.grown) {
        for (i, far) in v.lava.iter().filter(|l| l.1 <= *grown) {
            if !own(*i as usize) {
                // Fresh lava is hard, and the oldest layers weather.
                to_rock(&mut ground[*i as usize], if *far < *grown - 5.0 { KIND_B } else { 0 });
            }
        }
    }
    for (p, open) in sites.passes.iter().zip(&state.open) {
        for i in p.ways[0].iter().map(|i| *i as usize).filter(|i| !open[0] && !own(*i)) {
            to_rock(&mut ground[i], KIND_A);
        }
        for i in p.ways[1].iter().map(|i| *i as usize).filter(|i| open[1] && !own(*i)) {
            ground[i] &= !(ROCK | KIND_A | KIND_B);
        }
    }
    // Hot water rises from each open vent and spreads.
    let mut hot = vec![[0.0f32; 2]; 0];
    let mut rows = (h, 0);
    let live = || sites.vents.iter().zip(&state.vents).filter(|(_, s)| **s > 0.02);
    let high = hf * 0.16;
    for (v, strong) in live() {
        let up = (high * (1.0 + 0.5 * (strong - 1.0).max(0.0)) * (v.strong * strong / 0.01).ln()).max(0.0);
        rows = (rows.0.min((v.y + 2.0 - up).max(0.0) as usize), rows.1.max((v.y + 2.0) as usize + 1));
    }
    if rows.1 > rows.0 {
        let rows = (rows.0, rows.1.min(h));
        hot.resize((rows.1 - rows.0) * w, [0.0; 2]);
        for (v, strong) in live() {
            // Eruptions reach further.
            let high = high * (1.0 + 0.5 * (strong - 1.0).max(0.0));
            let white = v.white && *strong <= 1.0;
            let strong = v.strong * strong;
            for y in rows.0..rows.1 {
                let up = v.y + 2.0 - (y as f32 + 0.5);
                let much = strong * (-up / high).exp();
                if up <= 0.0 || much < 0.01 {
                    continue;
                }
                let wide = 2.5 + up * 0.22;
                let reach = (wide * (much / 0.01).ln().sqrt()).min(wf / 2.0 - 1.0);
                for x in (v.x - reach).ceil() as i32..=(v.x + reach).floor() as i32 {
                    let off = (x as f32 + 0.5 - v.x) / wide;
                    let heat = much * (-off * off).exp();
                    let to = &mut hot[(y - rows.0) * w + x.rem_euclid(w as i32) as usize];
                    to[0] += heat;
                    to[1] += if white { heat } else { 0.0 };
                }
            }
        }
        for (k, [heat, mild]) in hot.iter().enumerate().filter(|(_, h)| h[0] > 0.004) {
            let i = rows.0 * w + k;
            let g = &mut ground[i];
            if base[i] & 2 != 0 {
                continue;
            }
            let white = *mild > heat * 0.5;
            let vent = heat.min(1.0);
            let more = |from: u32, by: f32| ((*g >> from & 255) as f32 + by * 255.0).min(255.0) as u32;
            let (warm, vented) = (more(8, if white { 0.1 } else { 0.25 } * vent), more(16, vent));
            *g = *g & !0xffff00 | warm << 8 | vented << 16;
            if *g & ROCK == 0 {
                *g |= if white { KIND_A } else { 0 };
                if vent > 0.2 && matches!((*g >> 24 & 7) as usize, 0 | DEEP) {
                    *g = *g & !(7 << 24) | (VENTS as u32) << 24;
                }
            }
        }
    }
    // The ice floats on top. Below it the water is cold.
    let cold = |g: &mut u32| *g = *g & !(7 << 24 | 255 << 8) | (ICE as u32) << 24 | 76 << 8;
    let mut thick = vec![0.0f32; w];
    if let Some(s) = state.sheet {
        for y in 0..(hf * 0.5) as usize {
            let v = (y as f32 + 0.5) / hf;
            for x in 0..w {
                let i = y * w + x;
                let fx = x as f32 + 0.5;
                let t = across(fx, s.at).abs() / s.half;
                if t > 1.1 {
                    continue;
                }
                let bend = 0.08 * (crate::map::noise(seed ^ 140, fx / 21.0, y as f32 / 21.0, (w as i32 / 21).max(2)) - 0.5);
                if y == 0 {
                    // A sheet with keels that hang down, and cracks where light gets in.
                    let own = fx - s.moved;
                    let keel = grain(seed.wrapping_add(130), own, 26.0, w);
                    let crack = grain(seed.wrapping_add(132), own, 40.0, w) > 0.8;
                    let deep = 0.012 + 0.03 * grain(seed.wrapping_add(131), own, 34.0, w) + 0.16 * (keel - 0.72).max(0.0);
                    thick[x] = if crack { 0.0 } else { deep * s.thick * (1.0 - t.powi(4)).max(0.0) * hf };
                }
                if t < 1.0 - 0.5 * v + bend && v < 0.42 + bend && base[i] & ROCK == 0 && ground[i] & ROCK == 0 {
                    cold(&mut ground[i]);
                }
            }
        }
    }
    for b in &state.bergs {
        for x in (b.x - b.half).floor() as i32..=(b.x + b.half).ceil() as i32 {
            let t = (x as f32 + 0.5 - b.x) / b.half;
            // Steep on one side, with a ragged foot.
            let lean = if b.seed & 1 == 0 { t } else { -t };
            let foot = 1.0 - t * t.abs().sqrt() * t.signum() + 0.25 * lean;
            let deep = b.deep * foot * (0.8 + 0.4 * Dice(b.seed ^ (x - b.x.floor() as i32) as u32 / 2).roll());
            let to = &mut thick[x.rem_euclid(w as i32) as usize];
            *to = to.max(if t.abs() < 1.0 { deep } else { 0.0 });
        }
    }
    for (x, deep) in thick.iter().enumerate() {
        for y in 0..(deep + 0.5) as usize {
            let i = y * w + x;
            if i >= ground.len() || ground[i] & ROCK != 0 {
                break;
            }
            if !own(i) {
                cold(&mut ground[i]);
                ground[i] = ground[i] & !(KIND_A | 255 << 16) | ROCK;
            }
        }
    }
    light_up(&mut ground, w, plan);
    ground
}

/// The ground as it is at some age, and what is worked out from it.
pub struct Fresh {
    pub ground: Vec<u32>,
    pub calm: Vec<u32>,
    pub fields: [u8; 96],
    pub spots: [Option<[f32; 2]>; 6],
    pub state: State,
}
impl Fresh {
    pub fn new(base: &[u32], sites: &Sites, state: State, w: usize, seed: u32, plan: &MapPlan) -> Self {
        let ground = lay(base, sites, &state, w, seed, plan);
        let calm = crate::map::calm(&ground, w);
        Self { fields: crate::map::fields(&ground, w as u32), spots: Map::spots(&ground, w as u32), ground, calm, state }
    }
}

/// How warm the season is and how bright the day, with everything that the weather does to them.
pub fn sky(age: f64, w: &Weather) -> Sky {
    let s = Sky::at(age);
    Sky { day: s.day * Nature::light(w), season: s.season * Nature::warmth(w), ..s }
}

/// How brightly lightning flashes at a time on the clock of the picture, as `flash` in sky.wgsl works it out.
pub fn flash(time: f32, storm: f32) -> f32 {
    let pcg = |v: u32| {
        let s = v.wrapping_mul(747796405).wrapping_add(2891336453);
        let w = ((s >> ((s >> 28) + 4)) ^ s).wrapping_mul(277803737);
        (w >> 22) ^ w
    };
    let rnd = |v: u32| (pcg(v) >> 8) as f32 / 16777216.0;
    let slot = (time / 3.1).floor();
    let h = pcg((slot as u32).wrapping_add(77));
    let t = time - slot * 3.1 - 1.8 * rnd(h.wrapping_add(1));
    if storm < 0.3 || rnd(h) > storm * 0.75 || t < 0.0 {
        return 0.0;
    }
    ((-t * 7.0).exp() + 0.5 * (-(t - 0.22).abs() * 16.0).exp()) * storm
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{generate, Form, Wish};

    fn hash(ground: &[u32]) -> u64 {
        ground.iter().fold(0xcbf2_9ce4_8422_2325, |h, g| (h ^ *g as u64).wrapping_mul(0x100_0000_01b3))
    }
    /// Worlds and codes from before there were landmarks must lead to the very same seas for ever.
    #[test]
    fn older_seas_stay_as_they_are() {
        let areas = [Wish::Always, Wish::Any, Wish::Never, Wish::Always, Wish::Any, Wish::Always];
        let all = [(1, 920, 354, [Wish::Any; 6]), (7, 412, 159, areas), (99, 130, 50, [Wish::Always; 6])];
        let found = all.map(|(seed, w, h, areas)| hash(&generate(w, h, seed, &MapPlan::classic(areas)).ground));
        assert_eq!(found, [0x1b66371832bb8a9d, 0x4038f4f99482703d, 0x9acb5e7c0becc7cb]);
    }
    /// How many patches of open water there are, and how many of them hang together.
    fn water(ground: &[u32], w: usize) -> (usize, usize) {
        let mut seen: Vec<bool> = ground.iter().map(|g| g & ROCK != 0).collect();
        let all = seen.iter().filter(|s| !**s).count();
        let mut most = 0;
        for start in 0..seen.len() {
            let mut line = vec![start];
            let mut n = 0;
            while let Some(i) = line.pop() {
                if std::mem::replace(&mut seen[i], true) {
                    continue;
                }
                n += 1;
                let (x, y) = (i % w, i / w);
                line.extend([y * w + (x + 1) % w, y * w + (x + w - 1) % w]);
                line.extend((y > 0).then(|| i - w));
                line.extend((i + w < seen.len()).then_some(i + w));
            }
            most = most.max(n);
        }
        (all, most)
    }
    #[test]
    fn one_sea_holds_everything() {
        for (n, form) in Form::ALL.into_iter().enumerate() {
            for (scale, seeds) in [(100_000, 5), (20_000, 3)] {
                let plan = MapPlan { form, ..Default::default() };
                let [w, h] = crate::world::sea_size(scale, &plan);
                for seed in 0..seeds {
                    let m = generate(w, h, seed * 31 + n as u32, &plan);
                    assert_eq!(m.has, [true; 6], "{form:?} {scale} {seed}");
                    for land in 0..8 {
                        assert!(m.places.iter().any(|p| p.0 == land), "{form:?} {scale} {seed} has no {}", crate::land::LANDS[land]);
                    }
                    let (open, joined) = water(&m.base, w as usize);
                    assert!(open * 5 > m.base.len() * 2, "{form:?} {scale} {seed}: only {open} of {} open", m.base.len());
                    assert!(joined * 100 >= open * 99, "{form:?} {scale} {seed}: {joined} of {open} hang together, places {:?}", m.places);
                    assert!(m.sites.vents.iter().any(|v| v.group >= m.sites.volcanoes.len()) && !m.sites.volcanoes.is_empty() && m.sites.passes.len() >= 2);
                    assert!(m.sites.passes.iter().all(|p| !p.ways[0].is_empty() && !p.ways[1].is_empty()), "{form:?} {scale} {seed}");
                }
            }
        }
        // The smallest worlds and any choice must work, too.
        let mut d = Dice(5);
        for seed in 0..60 {
            let mut any = |n: usize| (d.roll() * n as f32) as usize % n;
            let plan = MapPlan { areas: std::array::from_fn(|_| Wish::ALL[any(3)]), lands: std::array::from_fn(|_| Wish::ALL[any(3)]), form: Form::ALL[any(4)], wild: Wild::Wild, classic: false };
            let [w, h] = crate::world::sea_size([1000, 3000, 20_000][any(3)], &plan);
            let m = generate(w, h, seed, &plan);
            for land in (0..8).filter(|l| plan.lands[*l] == Wish::Never) {
                assert!(!m.places.iter().any(|p| p.0 == land));
            }
            assert!(water(&m.base, w as usize).0 * 4 > m.base.len());
        }
    }
    #[test]
    fn the_sea_changes_the_same_way_every_time() {
        let plan = MapPlan { wild: Wild::Wild, ..Default::default() };
        let [w, h] = crate::world::sea_size(20_000, &plan).map(|n| n as usize);
        let m = generate(w as u32, h as u32, 4, &plan);
        let nature = Nature::new(4, &plan);
        // Going through the time in small or large steps tells the same story, and nothing twice.
        let whole = nature.events(&m.sites, w, h, 0.0, 50_000.0);
        let mut parts = Vec::new();
        for n in 0..5000 {
            parts.extend(nature.events(&m.sites, w, h, n as f64 * 10.0, n as f64 * 10.0 + 10.0));
        }
        assert_eq!(whole, parts);
        for kind in [tree::ERUPTION, tree::PASS_SHUT, tree::PASS_OPEN, tree::VENT, tree::METEOR, tree::AGE_OVER] {
            assert!(whole.iter().any(|e| e.what == kind), "no event {kind}");
        }
        let at = |age: f64| lay(&m.base, &m.sites, &nature.state(&m.sites, w, age), w, 4, &plan);
        assert!(at(0.0) == m.ground && at(9000.0) == at(9000.0) && at(9000.0) != m.ground);
        // A way that an earthquake closes is closed, and a new one is open.
        for e in whole.iter().filter(|e| matches!(e.what, tree::PASS_SHUT | tree::PASS_OPEN)).take(8) {
            let [x, y] = e.at().expect("a place");
            let i = ((y * h as f32) as usize).min(h - 1) * w + ((x * w as f32) as usize).min(w - 1);
            assert_eq!(at(e.age + 5.0)[i] & ROCK != 0, e.what == tree::PASS_SHUT, "{e:?}");
        }
        for age in (0..400).map(|n| n as f64 * 120.0) {
            let sky = nature.weather(&m.sites, age);
            for v in [sky.storm, sky.rain, sky.moon, sky.eclipse, sky.dust, sky.quake, sky.eruption] {
                assert!((0.0..=1.0).contains(&v), "{sky:?} at {age}");
            }
            assert!(sky.tide.abs() <= 1.0 && sky.climate.abs() <= 1.0);
        }
        // Nothing moves in a sea that is meant to stay as it is.
        let still = MapPlan { wild: Wild::Off, ..plan };
        let nature = Nature::new(4, &still);
        assert!(nature.events(&m.sites, w, h, 0.0, 50_000.0).is_empty());
        assert_eq!(nature.state(&m.sites, w, 0.0), nature.state(&m.sites, w, 40_000.0));
    }
}
