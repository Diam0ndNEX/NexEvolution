//! What changes in a sea by itself: storms, the moon and its tides, ice, eruptions, hot vents that move, earthquakes,
//! and very rarely a meteor. All of it follows from the seed and the age of the world, so a world that is rewound meets the
//! same weather again, and nothing about it has to be saved.
use crate::happen::{Zone, ALL, BLACK, CALM, CHOKE, COLD, COMET, DROUGHT, DRYING, DUST as SANDS, FLARE, FLOOD, GAS as BURST, EDDY, FIELD, FIRE, HEAT, HURRICANE, ICEBERG, INVADER, NINO, NOVA, OIL, PLAGUE, RICH, SPOUT, WAVE, WEEDS, WHIRL, WINTER, ZONES};
use crate::map::{light_up, Form, Map, MapPlan, DEEP, ICE, KIND_A, KIND_B, ROCK, VENTS};
use crate::planet::Planet;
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
const SLIDES: f64 = 3100.0;
const FLIPS: f64 = 13_000.0;
const GIANTS: f64 = 1800.0;
/// How long a dead giant sinks, and how long it feeds the seabed.
const GIANT_SINKS: f64 = 90.0;
const GIANT_LASTS: f64 = 900.0;
/// How long the magnetic field is weak while its poles change places.
const FLIP_LASTS: f64 = 900.0;
/// How long a landslide rushes down.
const SLIDE_LASTS: f64 = 25.0;
/// The reactor in the rock runs for a while, boils its water away, and starts again when it has cooled down.
const REACTOR_ON: f64 = 100.0;
const REACTOR_OFF: f64 = 170.0;
/// How long an ice age or a warm age lasts when the player calls it.
const CALLED_AGE: f64 = 1500.0;
/// Things that drift on the sea: at most this many are on their way at once.
pub const FLOATS: usize = 8;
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
/// A slope that breaks loose one day: the rock that falls, and the open water below that it fills with mud.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Slope {
    pub at: [f32; 2],
    pub foot: [f32; 2],
    pub falls: Vec<u32>,
    pub fills: Vec<u32>,
}
/// Everything in a sea that can change.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sites {
    pub vents: Vec<Vent>,
    pub volcanoes: Vec<Volcano>,
    pub passes: Vec<Pass>,
    /// The middle of the ice and half its width in an average year, in patches.
    pub ice: Option<(f32, f32)>,
    pub slopes: Vec<Slope>,
    /// Rock full of uranium, and the middle of it.
    pub ore: Vec<u32>,
    pub ore_at: Option<[f32; 2]>,
    /// Soft white rock, built by the shells of long dead cells. Some cells dig into it.
    pub chalk: Vec<u32>,
    /// Where the seabed of the deep is flat, so that mud settles: a patch of rock at its top, and how thick the mud gets there.
    pub beds: Vec<(u32, u8)>,
    /// Where a reef grows on rock in the sun: the patch, and when the reef gets there, from 0 to `MUD_STEPS`.
    pub reefs: Vec<(u32, u8)>,
    /// Cold places in the seabed where methane bubbles out.
    pub seeps: Vec<[f32; 2]>,
    /// Where something large that sinks from above would come to rest.
    pub graves: Vec<[f32; 2]>,
    /// Where a river runs into the sea, and to which side of it the water flows.
    pub river: Option<([f32; 2], f32)>,
    /// The columns of the sea that are open at the surface, from left to right. What drifts goes around the islands
    /// between them.
    pub lanes: Vec<u32>,
    /// Water full of kelp, and how far each patch lies below the top of its forest.
    pub kelp: Vec<(u32, u16)>,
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
    /// Tells it from all others, for ever.
    id: u32,
    /// Foam of a volcano that floats, instead of ice.
    pumice: bool,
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
    /// How many slopes have come down.
    slid: usize,
    /// Icicles of freezing brine below the ice: where, and how long they are.
    icicles: Vec<(f32, f32)>,
    /// How far the mud on the seabed and the reefs have grown, from 0 to `MUD_STEPS`.
    mud: u8,
}
impl State {
    /// How long all icicles of brine are together. For pictures.
    pub fn icicle_sum(&self) -> f32 {
        self.icicles.iter().map(|i| i.1).sum()
    }
}
/// What sits at a patch besides rock and water. Shaders read it from bits 29 and 30 of the finished ground.
/// In rock: ore, chalk and mud. In water: next to ore, a lamp (`LAMP` stays as it is), and an icicle of brine.
pub const ORE: u32 = 1 << 29;
pub const CHALKY: u32 = 2 << 29;
pub const MUD: u32 = 3 << 29;
pub const RAYS: u32 = 1 << 29;
pub const ICICLE: u32 = 3 << 29;
pub const STUFF: u32 = 3 << 29;

// More of that has its place in the upper half of the second number of each patch, see `notes`.
/// Water where methane bubbles out of the seabed, and above it, where the bubbles rise.
pub const SEEP: u32 = 1 << 16;
pub const GAS: u32 = 1 << 17;
/// Rock that shells and corals have built.
pub const REEF: u32 = 1 << 18;
/// Water between the stalks of a kelp forest.
pub const KELP: u32 = 1 << 19;
/// The same rock in the ground that is saved, where light has not been worked out yet.
pub const BUILT: u32 = 4;
/// In how many steps mud settles, and seconds for all of them.
const MUD_STEPS: u8 = 16;
const MUD_TIME: f64 = 14_000.0;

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
    /// How deep the dark film that the last meteor left lies under the seabed by now, or below 0.
    pub layer: f32,
    /// How strongly the wind blows over the sea, about 1 most of the time, and how far its pattern has moved around the world.
    /// In lazy years it hardly blows, and less food comes up from the deep.
    pub wind: f32,
    pub wind_at: f32,
    /// How strongly the ground shakes.
    pub quake: f32,
    /// How strongly a volcano erupts right now.
    pub eruption: f32,
    /// How strong the magnetic field is, from 0 to 1, and whether its poles have changed places.
    pub magnet: f32,
    pub flipped: bool,
    /// How hard the reactor in the rock works.
    pub reactor: f32,
    /// How strongly a landslide rushes down right now, and where, from 0 to 1 across and down.
    pub slide: f32,
    pub slide_at: [f32; 2],
    /// A dead giant from the open ocean: where it is in patches, how much of it is left, and a number of its own.
    pub giant: [f32; 4],
    pub planet: Planet,
    /// How much water the river brings, about 1 in spring.
    pub river: f32,
    /// Places where something goes on, see happen.rs, and what comes from the sky over the whole sea.
    pub zones: [Zone; ZONES],
    pub comet: f32,
    pub flare: f32,
    /// Dust from the desert, which feeds the algae and dims the light a little.
    pub desert: f32,
    /// How much saltier the sea is because water steamed away: 1 is twice as salty.
    pub dry: f32,
    /// Which event of happen.rs is going on, counted from 1, or 0.
    pub on: u32,
    /// What the player changed: how much brighter the days are, where 1 is twice as bright, and how many degrees warmer it is.
    pub sun: f32,
    pub warm: f32,
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn near(v: f64, step: f32) -> f32 {
    (v as f32 / step).round() * step
}

/// When things happen in one world.
#[derive(Clone, Debug, PartialEq)]
pub struct Nature {
    planet: Planet,
    seed: u32,
    wild: Wild,
    /// Seas from before there were landmarks only get the weather.
    classic: bool,
    /// How strongly the moon pulls because of the shape of the sea.
    pull: f32,
    /// What the player called up, in order.
    calls: Vec<Call>,
    /// The part of rules.rs that is about the weather.
    sun: f32,
    warm: f32,
    pace: Vec<(f64, u8)>,
}
/// Something that happens because the player wants it: a `CALL_` of tree.rs.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Call {
    what: u32,
    age: f64,
    /// Where, from 0 to 1 around the world.
    x: f32,
    /// Which volcano or which mountain.
    which: usize,
}
/// What is to come, in seconds from now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outlook {
    pub full_moon: f64,
    pub new_moon: f64,
    /// When the tide runs strongest next.
    pub tide: f64,
    pub eclipse: Option<f64>,
    pub storm: Option<f64>,
    pub eruption: Option<f64>,
    pub quake: Option<f64>,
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
const K_SLIDE: u32 = 504;
const K_FLIP: u32 = 505;
const K_GIANT: u32 = 506;
const K_HAPPEN: u32 = 520;
const K_BERG: u32 = 600;
/// How far apart the numbers for more events are, and how many times more of them there can be.
const K_MORE: u32 = 10_000;
const MORE_DICE: u32 = 3;
const K_RAFT: u32 = 700;
const K_ICICLE: u32 = 800;

impl Nature {
    pub fn new(seed: u32, plan: &MapPlan) -> Self {
        Self { seed, wild: plan.wild, classic: plan.classic, planet: if plan.classic { Planet::Blue } else { plan.planet }, pull: if plan.form == Form::Breathing { 4.0 } else { 1.0 }, calls: Vec::new(), sun: 0.0, warm: 0.0, pace: Vec::new() }
    }
    pub fn obey(&mut self, r: &crate::rules::Rules) {
        (self.sun, self.warm, self.pace) = (r.sun - 1.0, r.warm, r.pace.clone());
    }
    /// Whether something that comes by itself at this age does come. The player may want a quiet sea.
    fn comes(&self, what: u32, age: f64) -> bool {
        self.pace.is_empty() || matches!(what, K_MOVE..K_QUAKE | K_GIANT) || self.often(age) != crate::rules::QUIET
    }
    /// How often things happen at this age, see rules.rs.
    fn often(&self, age: f64) -> u8 {
        self.pace.iter().rev().find(|p| p.0 <= age).map_or(crate::rules::AS_MADE, |p| p.1)
    }
    /// The events of happen.rs come from several dice, and all but the first only roll while the player wants more of them.
    /// Returns the numbers of those that count at this age.
    fn dice(&self, i: usize, age: f64) -> impl Iterator<Item = u32> + '_ {
        let first = !self.wild.calm() && self.comes(K_HAPPEN, age);
        let more = match self.often(age) { 2 => 1, 3 => 3, _ => 0 };
        (0..=MORE_DICE).filter(move |j| if *j == 0 { first } else { *j <= more }).map(move |j| K_HAPPEN + i as u32 + j * K_MORE)
    }
    /// Which of these may happen in this sea when the player wants it.
    pub fn may(&self, sites: &Sites, what: u32, age: f64) -> bool {
        // Seas that stand still have only a sky that can change.
        let moves = self.wild != Wild::Off && !self.classic;
        match what {
            tree::CALL_ERUPTION => moves && !sites.volcanoes.is_empty(),
            tree::CALL_QUAKE => moves,
            tree::CALL_SLIDE => moves && (self.slides(age) as usize) < sites.slopes.len(),
            tree::CALL_ICE | tree::CALL_WARM => moves,
            what if tree::is_call(what) => moves,
            _ => true,
        }
    }
    /// Lets something happen from this age on, at `x` or as near to it as there is a place for it. Returns what to write
    /// into the history.
    pub fn call(&mut self, sites: &Sites, w: usize, h: usize, what: u32, age: f64, x: f32) -> Event {
        let (wf, hf) = (w as f32, h as f32);
        let near = |all: Vec<[f32; 2]>| {
            let far = |p: &[f32; 2]| { let d = p[0] / wf - x; (d - d.round()).abs() };
            all.into_iter().enumerate().min_by(|a, b| far(&a.1).total_cmp(&far(&b.1)))
        };
        let (which, at) = match what {
            tree::CALL_ERUPTION => near(sites.volcanoes.iter().map(|v| v.at).collect()),
            tree::CALL_QUAKE => near(sites.passes.iter().map(|p| p.at[0]).collect()),
            // They come down one after the other.
            tree::CALL_SLIDE => sites.slopes.get(self.slides(age) as usize).map(|s| (0, s.at)),
            _ => None,
        }.unwrap_or((0, [x * wf, 0.0]));
        self.calls.push(Call { what, age, x: x.rem_euclid(1.0), which });
        Event { age, what, species: tree::place(at[0] / wf, at[1] / hf) }
    }
    /// Takes up what the player called in a world that was saved.
    pub fn recall(&mut self, sites: &Sites, w: usize, h: usize, events: &[Event]) {
        self.calls.clear();
        for e in events.iter().filter(|e| e.what >= tree::CALLED) {
            self.call(sites, w, h, e.what, e.age, e.at().map_or(0.0, |p| p[0]));
        }
    }
    /// How long ago each call of this sort was, for this place.
    fn called(&self, what: u32, which: usize, age: f64) -> impl Iterator<Item = (f64, &Call)> {
        self.calls.iter().filter(move |c| c.what == what && c.which == which && c.age <= age).map(move |c| (age - c.age, c))
    }
    /// How many slopes have come down by now, and how many earthquakes a mountain has had.
    fn slides(&self, age: f64) -> i64 {
        let own = if self.wild.calm() || self.classic { 0 } else { self.came(K_SLIDE, self.every(SLIDES), age) };
        own + self.called(tree::CALL_SLIDE, 0, age).count() as i64
    }
    fn quakes(&self, k: usize, age: f64) -> i64 {
        let own = if self.wild.calm() || self.classic { 0 } else { self.came(K_QUAKE + k as u32, self.every(QUAKES), age) };
        own + self.called(tree::CALL_QUAKE, k, age).count() as i64
    }
    /// What is to come, for the almanac.
    pub fn outlook(&self, sites: &Sites, age: f64) -> Outlook {
        let to = |phase: f64| (phase - (age / MONTH + 0.2)).rem_euclid(1.0) * MONTH;
        let next = |what: u32, every: f64| (0..3).map(|k| self.time(what, every, (age / every).floor() as i64 + k)).find(|t| *t > age && self.comes(what, *t)).map(|t| t - age);
        let least = |all: Vec<Option<f64>>| all.into_iter().flatten().min_by(f64::total_cmp);
        let still = self.wild == Wild::Off;
        let rough = !self.wild.calm() && !self.classic;
        Outlook {
            full_moon: to(0.5),
            new_moon: to(0.0),
            tide: to(0.5).min(to(0.0)),
            eclipse: if still { None } else { (0..60).filter_map(|n| self.eclipse(age + n as f64 * MONTH)).find(|t| *t > age).map(|t| t - age) },
            storm: if still { None } else { next(K_STORM, self.every(STORMS / self.planet.traits().storms)) },
            eruption: if rough { least((0..sites.volcanoes.len()).map(|k| next(K_ERUPT + k as u32, self.every(ERUPTIONS / self.planet.traits().fire))).collect()) } else { None },
            quake: if rough { least((0..sites.passes.len()).map(|k| next(K_QUAKE + k as u32, self.every(QUAKES))).collect()) } else { None },
        }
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
        (0..self.count(what, every, age)).rev().map(|n| (n, self.time(what, every, n))).find(|(_, at)| self.comes(what, *at))
    }
    /// How often it has really come by now.
    fn came(&self, what: u32, every: f64, age: f64) -> i64 {
        let all = self.count(what, every, age).max(0);
        if self.pace.is_empty() { all } else { (0..all).filter(|n| self.comes(what, self.time(what, every, *n))).count() as i64 }
    }
    fn every(&self, seconds: f64) -> f64 {
        seconds / self.wild.pace()
    }

    pub fn weather(&self, sites: &Sites, age: f64) -> Weather {
        let mut w = self.own_weather(sites, age);
        for (t, _) in self.called(tree::CALL_STORM, 0, age) {
            let shape = (smooth(t / 14.0) * smooth((130.0 - t) / 30.0)) as f32;
            w.wind += 1.4 * (shape - w.storm).max(0.0);
            (w.storm, w.rain) = (w.storm.max(shape), w.rain.max(shape));
        }
        for (t, c) in self.called(tree::CALL_METEOR, 0, age) {
            let t = t - FALL;
            if t < 40.0 {
                (w.meteor, w.meteor_at) = ((t + FALL) as f32, c.x);
            }
            if t > 0.0 {
                w.layer = (0.8 + 7.0 * (t / METEORS).min(1.0)) as f32;
                w.dust = w.dust.max((smooth(t / 12.0) * smooth((DUST - t) / (DUST * 0.6))) as f32);
                w.quake = w.quake.max((1.0 - t / 9.0).max(0.0) as f32);
            }
        }
        if self.wild != Wild::Off && !self.classic {
            // Snow melts in spring, and rain swells the river, too.
            let spring = 0.5 + 0.5 * (((age / DAY / YEAR).fract() - 0.125) * std::f64::consts::TAU).cos();
            w.river = if sites.river.is_some() { 0.3 + 0.7 * spring as f32 + 0.7 * w.rain } else { 0.0 };
            if let Some((at, t, seed)) = self.giant(sites, age) {
                let down = smooth(t / GIANT_SINKS) as f32;
                let left = smooth(t / 4.0) * (1.0 - smooth((t - GIANT_SINKS) / GIANT_LASTS));
                w.giant = [at[0], at[1] * down, left as f32, seed];
            }
        }
        for k in 0..sites.passes.len().max(1) {
            for (t, _) in self.called(tree::CALL_QUAKE, k, age) {
                w.quake = w.quake.max((0.9 * (1.0 - t / 9.0)).max(0.0) as f32);
            }
        }
        if !self.classic && self.wild != Wild::Off {
            for k in 0..sites.volcanoes.len() {
                w.eruption = w.eruption.max(self.eruption(k, age) as f32);
            }
            w.quake = w.quake.max(0.12 * w.eruption);
            // The slope that came down last.
            let own = self.last(K_SLIDE, self.every(SLIDES), age).filter(|_| !self.wild.calm()).map(|(_, at)| age - at);
            let last = self.called(tree::CALL_SLIDE, 0, age).map(|c| c.0).chain(own).min_by(f64::total_cmp);
            if let Some((t, s)) = last.zip(sites.slopes.get((self.slides(age) - 1).max(0) as usize)) {
                w.slide = (smooth(t / 2.0) * smooth((SLIDE_LASTS - t) / 15.0)) as f32;
                // It runs from the top of the slope to its foot.
                let down = smooth(t / (SLIDE_LASTS * 0.6)) as f32;
                w.slide_at = [s.at[0] + (s.foot[0] - s.at[0]) * down, s.at[1] + (s.foot[1] - s.at[1]) * down];
                w.quake = w.quake.max(0.35 * w.slide);
            }
        }
        if self.wild != Wild::Off && !self.classic {
            self.happenings(sites, age, &mut w);
        }
        w
    }
    /// How long ago an event of happen.rs began, where, and a number of its own, for each that isn't over.
    fn going(&self, i: usize, age: f64) -> impl Iterator<Item = (f64, f32, f32)> + '_ {
        let own = (0..=if self.pace.is_empty() { 0 } else { MORE_DICE }).filter_map(move |j| {
            let k = K_HAPPEN + i as u32 + j * K_MORE;
            let (n, at) = self.last(k, self.every(ALL[i].every), age)?;
            self.dice(i, at).any(|d| d == k).then(|| (age - at, self.roll(k, n, 1) as f32, self.roll(k, n, 2) as f32))
        });
        self.called(tree::calling(i), 0, age).map(|(t, c)| (t, c.x, 0.5)).chain(own).filter(move |g| g.0 < ALL[i].lasts)
    }
    /// What the events of happen.rs do, and what eruptions and earthquakes do to the water around them.
    fn happenings(&self, sites: &Sites, age: f64, w: &mut Weather) {
        let mut zones: Vec<(f32, Zone)> = Vec::new();
        for (i, h) in ALL.iter().enumerate() {
            for (t, x, own) in self.going(i, age) {
                // Heat and cold spread slowly enough that some can swim away or get used to it.
                let rise = if i == HEAT || i == COLD { 0.3 * h.lasts } else { (0.12 * h.lasts).min(30.0) };
                let much = (smooth(t / rise) * smooth((h.lasts - t) / (0.25 * h.lasts))) as f32;
                let zone = |size: f32, y: f32| Zone { at: [x, y], size, ..Default::default() };
                let one = match i {
                    HEAT => Zone { heat: 0.5 * much, ..zone(0.17 + 0.07 * own, 0.0) },
                    COLD => Zone { heat: -0.6 * much, ..zone(0.16 + 0.06 * own, 0.05) },
                    BURST => Zone { methane: 2.5 * much, sulfide: 0.8 * much, heat: 0.15 * much, spin: 6.0 * much, ..zone(0.15, 0.6) },
                    BLACK => Zone { sulfide: 4.0 * much, ..zone(0.22, 0.4) },
                    WHIRL => Zone { at: [(x + (t / h.lasts) as f32 * 0.15 * (own - 0.4)).rem_euclid(1.0), 0.35], spin: 15.0 * much * if own > 0.3 { 1.0 } else { -1.0 }, ..zone(0.07, 0.35) },
                    // It runs around the whole sea.
                    WAVE => Zone { at: [(x + (t / h.lasts) as f32).rem_euclid(1.0), 0.4], spin: 48.0 * much, ..zone(0.11, 0.35) },
                    // It drifts slowly, melts and leaves a trail.
                    ICEBERG => Zone { at: [(x + (t / h.lasts) as f32 * 0.35).rem_euclid(1.0), 0.03], heat: -0.4 * much, food: 0.7 * much, ..zone(0.07, 0.0) },
                    OIL => Zone { food: -much, methane: 0.3 * much, ..zone(0.1, 0.75) },
                    RICH => Zone { heat: -0.2 * much, food: 0.8 * much, spin: 1.6 * much, ..zone(0.17, 0.1) },
                    // The trade winds grow weak, and nothing pushes the warm water aside any more.
                    NINO => {
                        w.wind *= 1.0 - 0.6 * much;
                        // Its middle lies above the water, so that only a thin layer on top gets really warm.
                        Zone { heat: 0.65 * much, ..zone(0.3, -0.5) }
                    }
                    // Ash rains down on a wide stretch of the sea, with iron and nitrogen from the burnt trees.
                    FIRE => {
                        w.dust = w.dust.max(0.12 * much);
                        w.desert = w.desert.max(0.45 * much);
                        Zone { food: 0.9 * much, ..zone(0.26, 0.0) }
                    }
                    // Whoever swims at the surface below it is thrown into the air, see `swim` in life.wgsl.
                    SPOUT => Zone { at: [(x + (t / h.lasts) as f32 * 0.25).rem_euclid(1.0), 0.0], spin: 34.0 * much, ..zone(0.03, 0.0) },
                    EDDY => Zone { at: [(x + (t / h.lasts) as f32 * 0.6).rem_euclid(1.0), 0.2], spin: 1.0 * much, heat: -0.1 * much, food: 0.7 * much, ..zone(0.12, 0.15) },
                    FIELD => Zone { sulfide: 3.5 * much, methane: 0.6 * much, heat: 0.7 * much, food: 0.5 * much, ..zone(0.085, 0.88) },
                    CHOKE => Zone { methane: -2.0 * much, spin: 3.0 * much, ..zone(0.13, 0.5) },
                    WEEDS => Zone { at: [(x + (t / h.lasts) as f32 * 0.2).rem_euclid(1.0), 0.0], sulfide: -much, food: 0.25 * much, ..zone(0.16, 0.0) },
                    HURRICANE => {
                        w.storm = w.storm.max(0.9 * much);
                        w.rain = w.rain.max(much);
                        Zone { at: [(x + (t / h.lasts) as f32 * 0.4).rem_euclid(1.0), 0.08], spin: 6.0 * much, heat: -0.06 * much, food: 0.45 * much, ..zone(0.11, 0.0) }
                    }
                    _ => {
                        match i {
                            // The ozone is gone for long, but the rays are weaker than those of a solar storm.
                            NOVA => w.flare = w.flare.max(0.35 * much),
                            WINTER => {
                                w.dust = w.dust.max(0.55 * much);
                                w.desert = w.desert.max(0.4 * much);
                            }
                            FLOOD => {
                                w.rain = w.rain.max(much);
                                if w.river > 0.0 {
                                    w.river += 1.6 * much;
                                }
                            }
                            CALM => {
                                w.wind *= 1.0 - 0.92 * much;
                                w.storm *= 1.0 - much;
                                w.rain *= 1.0 - much;
                            }
                            DROUGHT | DRYING => {
                                let worst = if i == DRYING { 4.0 } else { 1.4 };
                                // The brine builds up slowly, so that some can adapt or fall asleep.
                                let salty = (smooth(t / (0.45 * h.lasts)) * smooth((h.lasts - t) / (0.15 * h.lasts))) as f32;
                                w.dry = w.dry.max(worst * salty);
                                w.rain *= 1.0 - much;
                                w.river *= 1.0 - much;
                                // At the end of the great drying the ocean breaks back in.
                                if i == DRYING {
                                    let back = (smooth((t - 0.82 * h.lasts) / 20.0) * smooth((h.lasts - t) / 40.0)) as f32;
                                    zones.push((2.0 * back, Zone { at: [x, 0.35], size: 0.12, spin: 30.0 * back, food: 0.6 * back, ..Default::default() }));
                                }
                            }
                            COMET => w.comet = w.comet.max(much),
                            FLARE => w.flare = w.flare.max(much),
                            SANDS => w.desert = w.desert.max(much),
                            _ => {}
                        }
                        w.on = i as u32 + 1;
                        continue;
                    }
                };
                w.on = i as u32 + 1;
                zones.push((0.5 + much, one));
            }
        }
        // Eruptions boil the water above them and throw out gas.
        for (k, v) in sites.volcanoes.iter().enumerate() {
            let e = self.eruption(k, age) as f32;
            if e > 0.02 {
                zones.push((2.0 * e, Zone { at: v.at, in_patches: true, size: 0.12, heat: 1.1 * e, sulfide: 4.0 * e, methane: 0.6 * e, spin: 12.0 * e, food: 0.0 }));
            }
        }
        // An earthquake opens cracks that let out gas for a while, and sends a wave through the water.
        for k in 0..sites.passes.len().max(1) {
            let own = self.last(K_QUAKE + k as u32, self.every(QUAKES), age).filter(|_| !self.wild.calm() && !sites.passes.is_empty()).map(|(_, at)| (age - at, None));
            for (t, x) in self.called(tree::CALL_QUAKE, k, age).map(|(t, c)| (t, Some(c.x))).chain(own) {
                let much = (smooth(t / 3.0) * smooth((120.0 - t) / 60.0)) as f32;
                if much > 0.0 {
                    let (at, in_patches) = sites.passes.get(k).map_or(([x.unwrap_or(0.0), 0.8], false), |p| (p.at[0], true));
                    zones.push((much, Zone { at, in_patches, size: 0.09, methane: 0.7 * much, sulfide: 1.0 * much, spin: 20.0 * smooth((25.0 - t) / 15.0) as f32, ..Default::default() }));
                }
            }
        }
        zones.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (to, (_, z)) in w.zones.iter_mut().zip(zones) {
            *to = z;
        }
    }
    /// The weather without what the player called up.
    fn own_weather(&self, sites: &Sites, age: f64) -> Weather {
        let month = (age / MONTH + 0.2).fract();
        let mut w = Weather { planet: self.planet, sun: self.sun, warm: self.warm, moon: month as f32, meteor: -1.0, layer: -1.0, magnet: 1.0, ..Default::default() };
        if self.wild == Wild::Off {
            return w;
        }
        // Tides turn four times a day, and run strongest at new and full moon.
        let spring = 0.6 + 0.4 * (month * 2.0 * std::f64::consts::TAU).cos();
        w.tide = ((age / DAY * 2.0 * std::f64::consts::TAU).sin() * spring) as f32 * (self.planet.traits().tides * self.pull).min(8.0);
        let every = self.every(STORMS / self.planet.traits().storms);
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
        w.climate = self.climate(age) as f32;
        if !self.classic {
            w.wind = self.wind(age) as f32 * (1.0 + 0.5 * w.climate) + 1.4 * w.storm;
            w.wind_at = (age / (5.0 * DAY)).fract() as f32;
        }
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
                // New ground slowly covers it.
                w.layer = (0.8 + 7.0 * (t / METEORS).min(1.0)) as f32;
                w.dust = (smooth(t / 12.0) * smooth((DUST - t) / (DUST * 0.6))) as f32;
                w.quake = (1.0 - t / 9.0).max(0.0) as f32;
            }
        }
        for (k, _) in sites.passes.iter().enumerate() {
            if let Some((_, at)) = self.last(K_QUAKE + k as u32, self.every(QUAKES), age) {
                w.quake = w.quake.max((0.8 * (1.0 - (age - at) / 8.0)).max(0.0) as f32);
            }
        }
        if let Some((_, at)) = self.last(K_FLIP, self.every(FLIPS), age) {
            let t = (age - at) / FLIP_LASTS;
            w.magnet = (1.0 - 0.95 * smooth(t / 0.25) * smooth((1.0 - t) / 0.25)) as f32;
            w.flipped = (self.came(K_FLIP, self.every(FLIPS), age) % 2 == 1) == (t > 0.5);
        }
        if !sites.ore.is_empty() {
            let t = age.rem_euclid(REACTOR_ON + REACTOR_OFF);
            w.reactor = (smooth(t / 12.0) * smooth((REACTOR_ON - t) / 30.0)) as f32;
        }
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
    /// Where the last dead giant comes to rest, how long ago it appeared, and a number from 0 to 1 of its own.
    fn giant(&self, sites: &Sites, age: f64) -> Option<([f32; 2], f64, f32)> {
        let (n, at) = self.last(K_GIANT, self.every(GIANTS), age)?;
        self.grave(sites, n).map(|g| (g, age - at, self.roll(K_GIANT, n, 2) as f32))
    }
    fn grave(&self, sites: &Sites, n: i64) -> Option<[f32; 2]> {
        sites.graves.get((self.roll(K_GIANT, n, 1) * sites.graves.len() as f64) as usize).copied()
    }
    fn lazy(&self, year: i64) -> bool {
        !self.wild.calm() && year > 0 && self.roll(K_WIND, year, 0) < 0.24
    }
    fn meteor(&self, age: f64) -> Option<(i64, f64)> {
        self.last(K_METEOR, self.every(METEORS), age)
    }
    /// From -1, a warm age, to 1, an ice age.
    fn climate(&self, age: f64) -> f64 {
        let part = |what: u32| self.called(what, 0, age).map(|(t, _)| smooth(t / 200.0) * smooth((CALLED_AGE - t) / 300.0)).fold(0.0, f64::max);
        (self.own_climate(age) + part(tree::CALL_ICE) - part(tree::CALL_WARM)).clamp(-1.0, 1.0)
    }
    fn own_climate(&self, age: f64) -> f64 {
        let usual = self.planet.traits().ice;
        if self.wild.calm() || self.classic {
            return usual;
        }
        let every = self.every(CLIMATES);
        let Some((n, at)) = self.last(K_CLIMATE, every, age) else { return usual };
        let (cold, lasts) = self.age_of(n);
        let t = age - at;
        let much = smooth(t / 420.0) * smooth((lasts + 300.0 - t) / 300.0);
        usual + if cold { much } else { -much }
    }
    /// Whether this age is a cold one, and how long it lasts.
    fn age_of(&self, n: i64) -> (bool, f64) {
        (self.roll(K_CLIMATE, n, 1) < 0.62, (0.16 + 0.12 * self.roll(K_CLIMATE, n, 2)) * CLIMATES / self.wild.pace())
    }
    /// How strongly the `k`th volcano erupts.
    fn eruption(&self, k: usize, age: f64) -> f64 {
        let own = self.last(K_ERUPT + k as u32, self.every(ERUPTIONS / self.planet.traits().fire), age).filter(|_| !self.wild.calm() && !self.classic).map(|(_, at)| age - at);
        self.called(tree::CALL_ERUPTION, k, age).map(|c| c.0).chain(own).map(|t| smooth(t / 5.0) * smooth((ERUPTION_LASTS - t) / 45.0)).fold(0.0, f64::max)
    }

    /// Light and warmth with the weather in them, as factors of what they would be without.
    pub fn light(w: &Weather) -> f32 {
        (1.0 - 0.6 * w.storm - 0.12 * w.rain) * (1.0 - 0.95 * w.eclipse) * (1.0 - 0.82 * w.dust) * (1.0 - 0.35 * w.desert)
    }
    /// How much ash and dust falls into the sea, from 0 to 2. It darkens nothing by itself, but feeds the algae with iron:
    /// volcanoes throw it up, and in an ice age the wind carries it from dry land.
    pub fn ash(w: &Weather) -> f32 {
        (1.5 * w.eruption).max(0.5 * w.climate).max(0.8 * w.dust).max(2.0 * w.desert).clamp(0.0, 2.0)
    }
    pub fn warmth(w: &Weather) -> f32 {
        // The last ice age was about 6 degrees colder over the whole Earth, but the open sea hardly 2 to 3, so most of the cold lies near the ice.
        1.0 - w.climate * if w.climate > 0.0 { 0.08 } else { 0.2 } - 0.3 * w.dust - 0.08 * w.storm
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
            let every = self.every(ERUPTIONS / self.planet.traits().fire);
            let n = if rough { self.came(K_ERUPT + k as u32, every, age) } else { 0 };
            // The last one is still growing while it erupts.
            let new = self.last(K_ERUPT + k as u32, every, age).filter(|_| n > 0).map_or(0.0, |(_, at)| 1.0 - ((age - at) / ERUPTION_LASTS).clamp(0.0, 1.0));
            let called: f64 = self.called(tree::CALL_ERUPTION, k, age).map(|(t, _)| (t / ERUPTION_LASTS).min(1.0)).sum();
            near((n as f64 - new + called) * 1.3, 0.25).min(GROWS)
        });
        let open = (0..sites.passes.len()).map(|k| Self::ways(if fixed { 0 } else { self.quakes(k, age) }));
        let sheet = sites.ice.map(|ice| if fixed { Sheet { at: ice.0, half: ice.1, thick: 1.0, moved: 0.0 } } else { self.sheet(ice, w as f64, age) });
        let bergs = self.floats(sites, w, age).into_iter().map(|b| Berg { x: near(b.x as f64, 0.5), half: near(b.half as f64, 0.5), deep: near(b.deep as f64, 0.5), ..b }).filter(|b| b.half >= 1.0).collect();
        let slid = if fixed || self.classic { 0 } else { (self.slides(age) as usize).min(sites.slopes.len()) };
        let icicles = sites.ice.filter(|_| !fixed && !self.classic).map_or(Vec::new(), |ice| self.icicles(ice, w as f64, age));
        // Some mud is there from the beginning.
        let mud = if self.classic { 0 } else { (MUD_STEPS as f64 * (0.25 + 0.75 * age / MUD_TIME)).min(MUD_STEPS as f64) as u8 };
        State { vents, grown: grown.collect(), open: open.collect(), sheet, bergs, slid, icicles, mud }
    }
    /// Where everything is right now that drifts on the sea: which one it is, where its middle is, half its width and how
    /// deep it reaches, all in patches.
    pub fn drifting(&self, sites: &Sites, w: usize, age: f64) -> Vec<(u32, [f32; 3])> {
        self.floats(sites, w, age).into_iter().map(|b| (b.id, [b.x, b.half, b.deep])).collect()
    }
    /// Icebergs that break off the ice in spring and summer, and rafts of pumice after an eruption.
    fn floats(&self, sites: &Sites, w: usize, age: f64) -> Vec<Berg> {
        if self.wild == Wild::Off {
            return Vec::new();
        }
        let mut all = sites.ice.map_or(Vec::new(), |ice| self.bergs(ice, w as f64, age));
        if !self.classic && !self.wild.calm() {
            for (k, v) in sites.volcanoes.iter().enumerate() {
                let what = K_ERUPT + k as u32;
                let every = self.every(ERUPTIONS / self.planet.traits().fire);
                let Some((n, at)) = self.last(what, every, age) else { continue };
                for i in 0..3 {
                    let roll = |m: u32| self.roll(K_RAFT + k as u32, n, i * 8 + m);
                    let lasts = 700.0 + 500.0 * roll(1);
                    let t = age - at - 25.0 - 20.0 * i as f64;
                    if t < 0.0 || t > lasts {
                        continue;
                    }
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    // It grows from foam that comes up, and gets soaked and sinks in the end.
                    let much = smooth(t / 20.0) * smooth((lasts - t) / 120.0);
                    let x = v.at[0] as f64 + side * (0.09 + 0.13 * roll(2)) * t + 2.0 * (t * 0.03).sin();
                    all.push(Berg { id: 1 << 24 | (k as u32) << 20 | (n as u32 & 0xffff) << 4 | i, pumice: true, x: x as f32, half: ((4.0 + 6.0 * roll(3)) * much) as f32, deep: ((2.0 + 2.5 * roll(4)) * much) as f32, seed: self.seed ^ (n as u32 * 16 + i) });
                }
            }
        }
        if !sites.lanes.is_empty() {
            for b in &mut all {
                // The path runs through the open columns only, so a mountain takes no time.
                let from = if b.pumice { sites.volcanoes[(b.id >> 20 & 15) as usize].at[0] } else { b.x };
                let start = sites.lanes.partition_point(|x| (*x as f32) < from) as f32;
                let n = sites.lanes.len() as f32;
                let at = (start + b.x - from).rem_euclid(n);
                b.x = sites.lanes[(at as usize).min(sites.lanes.len() - 1)] as f32 + at.fract();
            }
        }
        all.truncate(FLOATS);
        all
    }
    /// In winter cold brine drips out of the ice and freezes the water around it on its way down.
    fn icicles(&self, ice: (f32, f32), w: f64, age: f64) -> Vec<(f32, f32)> {
        let long = DAY * YEAR;
        let year = (age / long - 0.5).floor() as i64;
        let mut all = Vec::new();
        for y in (year.max(0))..=(year + 1).max(0) {
            for k in 0..5 {
                let roll = |n: u32| self.roll(K_ICICLE + k, y, n);
                let born = (y as f64 + 0.62 + 0.3 * roll(1)) * long;
                let (t, lasts) = (age - born, 260.0 + 160.0 * roll(2));
                if t < 0.0 || t > lasts {
                    continue;
                }
                let from = self.sheet(ice, w, born);
                let x = from.at as f64 + (roll(3) * 1.5 - 0.75) * from.half as f64;
                // It grows to the seabed if that is near, and breaks off at once.
                all.push((near(x.rem_euclid(w), 0.5), near((14.0 + 34.0 * roll(4)) * smooth(t / 220.0), 1.0)));
            }
        }
        all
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
        let half = half as f64 * (1.0 + 0.28 * cold) * if climate > 0.0 { 1.0 + 0.7 * climate } else { 1.0 + 0.8 * climate };
        let moved = w * 0.1 * (year / 5.0 * std::f64::consts::TAU).sin();
        Sheet { at: near(at as f64 + moved, 0.5), half: near(half.min(w * 0.4), 0.5), thick: near((1.0 + 0.35 * cold + if climate > 0.0 { 0.6 * climate } else { 0.6 * climate }).max(0.2), 0.04), moved: near(moved, 0.5) }
    }
    /// Those of this year and of the last one, unless they have melted.
    fn bergs(&self, ice: (f32, f32), w: f64, age: f64) -> Vec<Berg> {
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
                bergs.push(Berg { id: (y as u32) << 3 | k, pumice: false, x: x as f32, half: half as f32, deep: (half * (0.6 + 0.7 * roll(5))) as f32, seed: self.seed ^ (y as u32 * 8 + k) });
            }
        }
        bergs
    }

    /// What happened after `from` and up to `to`, in order, for the history of the world.
    pub fn events(&self, sites: &Sites, w: usize, h: usize, from: f64, to: f64) -> Vec<Event> {
        let mut out = Vec::new();
        for c in &self.calls {
            // Some time passes between the wish and what comes of it.
            let (after, what) = match c.what {
                tree::CALL_METEOR => (FALL, tree::METEOR),
                tree::CALL_ICE | tree::CALL_WARM => (CALLED_AGE, tree::AGE_OVER),
                _ => continue,
            };
            if c.age + after > from && c.age + after <= to {
                out.push(Event { age: c.age + after, what, species: tree::place(c.x, 0.0) });
            }
        }
        // An outbreak begins a moment after the player wished for it.
        // So do strangers.
        for i in [PLAGUE, INVADER] {
            for c in self.calls.iter().filter(|c| c.what == tree::calling(i) && c.age + 1.0 > from && c.age + 1.0 <= to) {
                out.push(Event { age: c.age + 1.0, what: tree::happened(i), species: tree::place(c.x, 0.0) });
            }
        }
        if self.wild == Wild::Off || to <= from {
            return out;
        }
        let size = [w as f32, h as f32];
        let mut each = |what: u32, every: f64, f: &mut dyn FnMut(i64, f64) -> Option<(u32, [f32; 2])>| {
            for n in self.count(what, every, from).max(0)..self.count(what, every, to) {
                let age = self.time(what, every, n);
                if !self.comes(what, age) {
                    continue;
                }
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
            for (i, one) in ALL.iter().enumerate() {
                for k in (0..=if self.pace.is_empty() { 0 } else { MORE_DICE }).map(|j| K_HAPPEN + i as u32 + j * K_MORE) {
                    each(k, self.every(one.every), &mut |n, age| self.dice(i, age).any(|d| d == k).then(|| (tree::happened(i), [self.roll(k, n, 1) as f32 * size[0], 0.0])));
                }
            }
            each(K_GIANT, self.every(GIANTS), &mut |n, _| self.grave(sites, n).map(|g| (tree::GIANT, g)));
            if !self.wild.calm() {
                for (k, v) in sites.volcanoes.iter().enumerate() {
                    each(K_ERUPT + k as u32, self.every(ERUPTIONS / self.planet.traits().fire), &mut |_, _| Some((tree::ERUPTION, v.at)));
                }
                for (k, p) in sites.passes.iter().enumerate() {
                    each(K_QUAKE + k as u32, self.every(QUAKES), &mut |_, age| {
                        let n = self.came(K_QUAKE + k as u32, self.every(QUAKES), age) - 1 + self.called(tree::CALL_QUAKE, k, age).count() as i64;
                        let (old, new) = (Self::ways(n), Self::ways(n + 1));
                        let way = (0..2).find(|i| old[*i] != new[*i]).unwrap_or(0);
                        Some((if new[way] { tree::PASS_OPEN } else { tree::PASS_SHUT }, p.at[way]))
                    });
                }
                each(K_SLIDE, self.every(SLIDES), &mut |_, age| sites.slopes.get((self.slides(age) - 1).max(0) as usize).map(|s| (tree::SLIDE, s.at)));
                each(K_FLIP, self.every(FLIPS), &mut |_, _| Some((tree::FLIP, [0.0, 0.0])));
                each(K_METEOR, self.every(METEORS), &mut |n, _| Some((tree::METEOR, [self.roll(K_METEOR, n, 1) as f32 * size[0], 0.0])));
                let at = sites.ice.map_or(0.0, |i| i.0);
                each(K_CLIMATE, self.every(CLIMATES), &mut |n, _| Some((if self.age_of(n).0 { tree::ICE_AGE } else { tree::WARM_AGE }, [at, 0.0])));
                // The end of an age comes a while after its beginning.
                for n in 0..=(to / self.every(CLIMATES)) as i64 {
                    let end = self.time(K_CLIMATE, self.every(CLIMATES), n) + self.age_of(n).1 + 300.0;
                    if end > from && end <= to && self.comes(K_CLIMATE, self.time(K_CLIMATE, self.every(CLIMATES), n)) {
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
    let mut stuff: Vec<(usize, u32)> = Vec::new();
    // Mud settles on the flat seabed, soft enough for small cells to hide in.
    for (top, thick) in &sites.beds {
        for i in (0..(*thick as usize * state.mud as usize).div_ceil(MUD_STEPS as usize)).map(|k| *top as usize + k * w).take_while(|i| i + 2 * w < base.len()) {
            if !own(i) && ground[i] & ROCK != 0 {
                to_rock(&mut ground[i], KIND_A);
                stuff.push((i, MUD));
            }
        }
    }
    for i in sites.reefs.iter().filter(|r| r.1 <= state.mud).map(|r| r.0 as usize) {
        if !own(i) && ground[i] & ROCK == 0 {
            to_rock(&mut ground[i], 0);
            stuff.push((i, CHALKY));
        }
    }
    // Slopes that came down, and the mud that they left at their feet.
    for s in sites.slopes.iter().take(state.slid) {
        for i in s.falls.iter().map(|i| *i as usize).filter(|i| !own(*i)) {
            ground[i] &= !(ROCK | KIND_A | KIND_B);
        }
        for i in s.fills.iter().map(|i| *i as usize).filter(|i| !own(*i)) {
            to_rock(&mut ground[i], 0);
            stuff.push((i, MUD));
        }
    }
    // Hot water rises from each open vent and spreads.
    let mut hot = vec![[0.0f32; 2]; 0];
    let mut rows = (h, 0);
    let live = || sites.vents.iter().zip(&state.vents).filter(|(_, s)| **s > 0.02);
    // In a shaft that would heat everything up to the top.
    let high = if plan.form == Form::Shaft { hf * 0.035 } else { hf * 0.16 };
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
    let mut foam = vec![0.0f32; w];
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
            let to = &mut if b.pumice { &mut foam } else { &mut thick }[x.rem_euclid(w as i32) as usize];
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
    // Pumice is stone full of bubbles, so small cells live in it and travel along.
    for (x, deep) in foam.iter().enumerate() {
        for i in (0..(deep + 0.5) as usize).map(|y| y * w + x).take_while(|i| *i < base.len()) {
            if ground[i] & ROCK != 0 {
                break;
            }
            if !own(i) {
                to_rock(&mut ground[i], KIND_A);
                ground[i] &= !(7 << 24);
            }
        }
    }
    for (at, long) in &state.icicles {
        let x = *at as usize % w;
        let top = (0..h).find(|y| ground[y * w + x] & ROCK == 0).unwrap_or(h);
        // Only below ice.
        if top == 0 || top > h / 4 || ground[(top - 1) * w + x] >> 24 & 7 != ICE as u32 {
            continue;
        }
        for y in (top..h).take(*long as usize) {
            let i = y * w + x;
            if ground[i] & ROCK != 0 {
                break;
            }
            // It gets thinner on its way down, and bends with the water.
            let part = (y - top) as f32 / long.max(1.0);
            let bend = 3.0 * part * (crate::map::noise(seed ^ x as u32, x as f32, y as f32 / 9.0, 1 << 20) - 0.5) * 2.0;
            let wide = if part < 0.15 { 2 } else if part < 0.55 { 1 } else { 0 };
            for i in (0..=wide).map(|k| y * w + (x as i32 + k + bend.round() as i32).rem_euclid(w as i32) as usize) {
                if ground[i] & ROCK == 0 && !own(i) {
                    ground[i] = ground[i] & !(KIND_A | 0xffff << 8) | 40 << 8;
                    stuff.push((i, ICICLE));
                }
            }
        }
    }
    light_up(&mut ground, w, plan, noon(plan, sites, w));
    // Light is worked out, so its two bits are free to say what else is there. Only lamps in the water still have to glow.
    // Below the leaves it is dusky, though never quite dark.
    for (i, deep) in &sites.kelp {
        let g = &mut ground[*i as usize];
        *g = *g & !255 | ((*g & 255) as f32 * (1.0 - 0.6 * (*deep as f32 / 24.0).min(1.0))) as u32;
    }
    ground.iter_mut().for_each(|g| *g &= !if *g & ROCK != 0 { STUFF } else { crate::map::SHADE });
    for (i, what) in stuff {
        ground[i] |= what;
    }
    for i in (0..base.len()).filter(|i| base[*i] & (ROCK | BUILT) == ROCK | BUILT) {
        if ground[i] & (ROCK | STUFF) == ROCK {
            ground[i] |= CHALKY;
        }
    }
    for i in sites.chalk.iter().map(|i| *i as usize) {
        // Not where lava or mud lies over it.
        if ground[i] & (ROCK | STUFF) == ROCK && base[i] & (ROCK | KIND_A | KIND_B) == ground[i] & (ROCK | KIND_A | KIND_B) {
            ground[i] |= CHALKY;
        }
    }
    for i in sites.ore.iter().map(|i| *i as usize) {
        if ground[i] & ROCK != 0 {
            ground[i] = ground[i] & !STUFF | ORE;
        }
    }
    if let (Some([x, y]), false) = (sites.ore_at, sites.ore.is_empty()) {
        let far = ore_size(hf) + 6.0;
        for j in ((y - far).max(0.0) as usize)..((y + far) as usize).min(h) {
            for i in (x - far) as i32..=(x + far) as i32 {
                let k = j * w + i.rem_euclid(w as i32) as usize;
                if (i as f32 + 0.5 - x).hypot(j as f32 + 0.5 - y) < far && ground[k] & (ROCK | STUFF) == 0 {
                    ground[k] |= RAYS;
                }
            }
        }
    }
    ground
}
/// The column below the sun, if that never moves. The ice lies on the other side.
pub fn noon(plan: &MapPlan, sites: &Sites, w: usize) -> Option<f32> {
    plan.planet.still().then(|| (sites.ice.map_or(0.0, |i| i.0) + w as f32 / 2.0) % w as f32)
}
/// The second number of each patch: how freely the water streams there, and in its upper half what else is there.
pub fn notes(ground: &[u32], base: &[u32], sites: &Sites, w: usize) -> Vec<u32> {
    let mut out = crate::map::calm(ground, w);
    let h = ground.len() / w;
    for i in sites.kelp.iter().map(|k| k.0 as usize).filter(|i| ground[*i] & ROCK == 0) {
        // Stalks and leaves slow the water down to a third.
        out[i] = out[i] / 3 | KELP;
    }
    for (i, _) in base.iter().enumerate().filter(|(i, b)| **b & BUILT != 0 && ground[*i] & (ROCK | STUFF) == ROCK | CHALKY) {
        out[i] |= REEF;
    }
    for i in sites.reefs.iter().map(|r| r.0 as usize).filter(|i| base[*i] & ROCK == 0 && ground[*i] & (ROCK | STUFF) == ROCK | CHALKY) {
        out[i] |= REEF;
    }
    for [x, y] in &sites.seeps {
        for j in 0..34i32 {
            // The bubbles spread a little on their way up.
            let wide = 2 + j / 9;
            for i in -wide..=wide {
                let (px, py) = ((*x as i32 + i).rem_euclid(w as i32) as usize, *y as i32 + 1 - j);
                if py < 0 || py >= h as i32 || ground[py as usize * w + px] & ROCK != 0 {
                    continue;
                }
                out[py as usize * w + px] |= if j < 4 { SEEP | GAS } else { GAS };
            }
        }
    }
    out
}
/// How far the ore reaches from its middle, in patches.
fn ore_size(h: f32) -> f32 {
    (h * 0.035).clamp(3.0, 14.0)
}

/// Finds places for what doesn't belong to a landmark: slopes that will fall one day, ore, and the open ways for what drifts.
pub fn find_sites(base: &[u32], w: usize, seed: u32, sites: &mut Sites) {
    let h = base.len() / w;
    let (wf, hf) = (w as f32, h as f32);
    let rock = |x: i32, y: usize| base[y * w + x.rem_euclid(w as i32) as usize] & ROCK != 0;
    sites.lanes = (0..w as u32).filter(|x| !rock(*x as i32, 0)).collect();
    let mut d = Dice(seed ^ 0x51de);
    let floor = |x: i32, from: usize| (from..h).find(|y| rock(x, *y));
    // Nothing else that changes may be near.
    let mut taken: Vec<bool> = vec![false; base.len()];
    sites.volcanoes.iter().flat_map(|v| v.lava.iter().map(|l| l.0)).chain(sites.passes.iter().flat_map(|p| p.ways.iter().flatten().copied())).for_each(|i| taken[i as usize] = true);
    let vents: Vec<[f32; 2]> = sites.vents.iter().map(|v| [v.x, v.y]).collect();
    let round = |x: f32, y: f32, r: f32| {
        let r_ = r.ceil() as i32;
        (-r_..=r_).flat_map(move |j| (-r_..=r_).map(move |i| (i, j))).filter(move |(i, j)| (*i as f32).hypot(*j as f32) <= r).filter_map(move |(i, j)| {
            let y = y as i32 + j;
            (y >= 0 && y < h as i32).then(|| y as usize * w + (x as i32 + i).rem_euclid(w as i32) as usize)
        })
    };
    let away = |x: f32, y: f32, far: f32| vents.iter().all(|v| ((v[0] - x) - wf * ((v[0] - x) / wf).round()).hypot(v[1] - y) > far);
    let r = (hf * 0.04).clamp(2.5, 16.0);
    for _ in 0..900 {
        if sites.slopes.len() >= 8 {
            break;
        }
        let x = (d.roll() * wf) as i32;
        let side = if d.roll() < 0.5 { 1 } else { -1 };
        let Some(top) = floor(x, (hf * 0.12) as usize).filter(|y| *y as f32 > hf * 0.13 && (*y as f32) < hf * 0.7) else { continue };
        let foot = x + side * (r * 1.8) as i32;
        if rock(foot, top) {
            continue;
        }
        let Some(low) = floor(foot, top).filter(|y| *y as f32 > top as f32 + hf * 0.12) else { continue };
        let (at, to) = ([x as f32 + 0.5, top as f32 + 0.5], [foot as f32 + 0.5, low as f32 - 0.5]);
        // The water stays connected, because rock only goes away at the edge, and mud only covers the ground.
        let falls: Vec<u32> = round(at[0] + side as f32 * r * 0.4, at[1] + r * 0.3, r).filter(|i| base[*i] & ROCK != 0 && !taken[*i] && i / w + 2 < h).map(|i| i as u32).collect();
        let mut fills = Vec::new();
        for i in -(r as i32 * 2)..=(r as i32 * 2) {
            let Some(y) = floor(foot + i, top) else { continue };
            let high = (r * 0.9 * (1.0 - (i as f32 / (2.0 * r)).powi(2))) as usize;
            // Never up to a ceiling: at least twice as much water stays above it.
            let room = (0..y).rev().take_while(|y| !rock(foot + i, *y)).take(high * 3 + 3).count();
            let high = if room > high * 2 { high } else { 0 };
            fills.extend((y.saturating_sub(high)..y).map(|y| (y * w) as u32 + (foot + i).rem_euclid(w as i32) as u32));
        }
        if falls.len() < (r * r) as usize / 2 || fills.len() < (r * r) as usize / 2 || fills.iter().chain(&falls).any(|i| taken[*i as usize]) || !away(at[0], at[1], r * 2.5) || !away(to[0], to[1], r * 3.0) {
            continue;
        }
        fills.iter().chain(&falls).for_each(|i| taken[*i as usize] = true);
        sites.slopes.push(Slope { at, foot: to, falls, fills });
    }
    // Ore lies in the wall of a deep basin, away from the vents.
    let size = ore_size(hf);
    for n in 0..600 {
        let (x, y) = (d.roll() * wf, hf * (0.5 + 0.42 * d.roll()));
        let near: Vec<usize> = round(x, y, size).collect();
        let stone = near.iter().filter(|i| base[**i] & ROCK != 0).count() as f32 / near.len() as f32;
        if (0.45..0.75).contains(&stone) && away(x, y, size * if n < 400 { 4.0 } else { 2.0 }) && !near.iter().any(|i| taken[*i]) {
            sites.ore = near.into_iter().filter(|i| base[*i] & ROCK != 0).map(|i| i as u32).collect();
            sites.ore_at = Some([x, y]);
            break;
        }
    }
    // The floors of the deep, also in caves, where at least some water is above them.
    let floors: Vec<Vec<usize>> = (0..w as i32).map(|x| {
        let mut water = 0;
        (h * 45 / 100..h - 4).filter(|y| if rock(x, *y) { std::mem::take(&mut water) >= 12 } else { water += 1; false }).collect()
    }).collect();
    // Whether the floor goes on to both sides without steep steps.
    let flat = |x: usize, y: usize, far: usize, most: usize| (1..=far).all(|k| [x + k, x + w - k].iter().all(|x| floors[x % w].iter().any(|o| o.abs_diff(y) <= most * k / far + 1)));
    for x in 0..w {
        for y in floors[x].iter().copied().filter(|y| away(x as f32, *y as f32, hf * 0.05)) {
            // It thins out towards its edges.
            let Some(edge) = [9, 7, 5, 3].into_iter().find(|far| flat(x, y, *far, *far)) else { continue };
            let thick = 1.0 + (edge as f32 - 2.0) * (0.35 + 0.8 * crate::map::noise(seed ^ 0x3ad, x as f32 / 23.0, 0.5, (w as i32 / 23).max(2)));
            if (0..thick as usize).all(|k| y + k + 2 < h && !taken[(y + k) * w + x]) {
                sites.beds.push(((y * w + x) as u32, thick as u8));
            }
        }
    }
    // Heaps of mud from a landslide may cover what lies there.
    let buried = |x: usize, y: usize| (-14..=14).step_by(7).any(|i| (0..3).any(|k| taken[(y.max(3) - k) * w + (x as i32 + i).rem_euclid(w as i32) as usize]));
    // These have their own dice, so that the rest of the world stays the same.
    let mut own = Dice(seed ^ 0x5eeb);
    for n in 0..3000 {
        let x = (own.roll() * wf) as usize % w;
        let Some(y) = floors[x].get((own.roll() * floors[x].len() as f32) as usize).copied() else { continue };
        let at = [x as f32 + 0.5, y as f32 - 0.5];
        let apart = sites.seeps.iter().all(|o| ((o[0] - at[0]) - wf * ((o[0] - at[0]) / wf).round()).hypot(o[1] - at[1]) > hf * 0.15);
        // Where there is nothing flat, a slope will do.
        let steep = if n < 2000 { 5 } else { 12 };
        if sites.seeps.len() < 4 && !buried(x, y) && flat(x, y, 5, steep) && away(at[0], at[1], hf * 0.1) && apart {
            sites.seeps.push(at);
        }
    }
    // Whatever sinks from above comes to rest on the first rock below it, where that is flattest.
    let deep = |x: usize| floor((x % w) as i32, 0).unwrap_or(0);
    let mut beds: Vec<(usize, [f32; 2])> = (0..600).filter_map(|_| {
        let x = (own.roll() * wf) as usize % w;
        // With room for its whole body.
        let mut around = [x + w - 14, x + w - 7, x, x + 7, x + 14].map(deep);
        around.sort();
        let [first, _, top, _, low] = around;
        (top as f32 > hf * 0.3).then_some((low - first + if buried(x, top) { h } else { 0 }, [x as f32 + 0.5, top as f32 - 0.5]))
    }).collect();
    beds.sort_by_key(|b| b.0);
    for (steep, at) in beds {
        let apart = sites.graves.iter().all(|o| ((o[0] - at[0]) - wf * ((o[0] - at[0]) / wf).round()).abs() > 12.0);
        if apart && sites.graves.len() < if steep > 7.max(h / 40) { 2 } else { 10 } {
            sites.graves.push(at);
        }
    }
    // Reefs stand on rock near the surface, as stacks of many heights with gaps in between.
    for x in 0..w {
        let sunny = (hf * 0.2) as usize;
        let mut from = 6;
        while let Some(y) = floor(x as i32, from).filter(|y| *y < sunny) {
            let room = (0..y).rev().take_while(|y| !rock(x as i32, *y)).count().min(y.saturating_sub(5));
            let place = crate::map::noise(seed ^ 0xc0a1, x as f32 / 19.0, y as f32 / 30.0, (w as i32 / 19).max(2));
            let stack = crate::map::noise(seed ^ 0xc0a2, x as f32 / 2.6, 0.5, (w as f32 / 2.6) as i32);
            let high = ((place - 0.42).max(0.0) * 26.0 * (0.1 + 1.5 * stack)).min(room as f32 * 0.4) as usize;
            for k in 1..=high.min(9) {
                let i = (y - k) * w + x;
                if taken[i] || base[i] & ROCK != 0 {
                    break;
                }
                sites.reefs.push((i as u32, (k * MUD_STEPS as usize / 9) as u8));
            }
            let Some(under) = (y..h).find(|y| !rock(x as i32, *y)) else { break };
            from = under;
        }
    }
    // Hills and cliffs of chalk, in the upper half where shells once rained down.
    let n = |i: usize, size: f32| crate::map::noise(seed ^ 0xc4a1, (i % w) as f32 / wf * (wf / size).round().max(2.0), (i / w) as f32 / size, (wf / size).round().max(2.0) as i32);
    // It gets rarer on the way down.
    let rare = |i: usize| 0.58 + 0.5 * ((i / w) as f32 / hf - 0.35).max(0.0);
    sites.chalk = (0..w * (h * 3 / 4)).filter(|i| base[*i] & ROCK != 0 && !taken[*i] && n(*i, hf * 0.3) + 0.2 * (n(*i, 9.0) - 0.5) > rare(*i)).map(|i| i as u32).collect();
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
        let calm = notes(&ground, base, sites, w);
        Self { fields: crate::map::fields(&ground, w as u32), spots: Map::spots(&ground, w as u32), ground, calm, state }
    }
}

/// How warm the season is and how bright the day, with everything that the weather does to them.
/// Up to here it is the light of the moon and the stars.
const NIGHT: f32 = 0.2;
/// How warm the water is in degrees, as it is shown to the player.
pub fn degrees(s: &Sky, w: &Weather) -> f32 {
    20.0 * s.season + 0.4 * w.warm
}
pub fn sky(age: f64, w: &Weather) -> Sky {
    let mut s = w.planet.sky(age);
    let t = w.planet.traits();
    if w.planet.still() {
        (s.day, s.hour, s.night) = (1.1, 0.5, false);
    }
    // A full moon gives a little light, and life takes its time from it.
    let moon = if w.planet.still() { 0.0 } else { 0.14 * (0.5 - 0.5 * (w.moon * std::f32::consts::TAU).cos()).powi(2) * (1.0 - (s.day * 2.0).min(1.0)) };
    let day = (s.day + moon) * t.sun * Nature::light(w);
    // Nights stay as dark as they are. And the surface feels a season about one and a half times as strongly.
    let day = day.min(NIGHT) + (day - NIGHT).max(0.0) * (1.0 + w.sun);
    Sky { day, season: s.season * t.warmth * Nature::warmth(w) + 0.03 * w.warm, ..s }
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
    use crate::happen::Happen;
    use crate::map::{generate, Size, Wish};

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
    fn the_player_can_call_events() {
        let (w, h) = (1200usize, 460usize);
        let plan = MapPlan { wild: Wild::Calm, lands: [Wish::Always; 8], ..Default::default() };
        let m = generate(w as u32, h as u32, 4, &plan);
        let mut n = Nature::new(4, &plan);
        let (own, start) = (n.clone(), 1000.0);
        let mut events = Vec::new();
        for (k, what) in [tree::CALL_ERUPTION, tree::CALL_QUAKE, tree::CALL_SLIDE, tree::CALL_ICE, tree::CALL_METEOR, tree::CALL_STORM].into_iter().enumerate() {
            assert!(n.may(&m.sites, what, start), "{what}");
            let mut one = own.clone();
            events.push(n.call(&m.sites, w, h, what, start + k as f64, 0.4));
            one.call(&m.sites, w, h, what, start, 0.4);
            assert_eq!(one.weather(&m.sites, start - 1.0), own.weather(&m.sites, start - 1.0), "{what} changed the past");
            // What lies on the ground, or what is in the air.
            let after = [60.0, 400.0].map(|t| (one.state(&m.sites, w, start + t), one.weather(&m.sites, start + t)));
            let without = [60.0, 400.0].map(|t| (own.state(&m.sites, w, start + t), own.weather(&m.sites, start + t)));
            if what != tree::CALL_METEOR && what != tree::CALL_STORM {
                assert_ne!(after[1].0, without[1].0, "{what} does nothing to the ground");
            }
            if what != tree::CALL_QUAKE {
                assert_ne!(after[0].1, without[0].1, "{what} does nothing to the weather");
            }
        }
        // A saved world remembers them.
        let mut again = own.clone();
        again.recall(&m.sites, w, h, &events);
        for t in [10.0, 90.0, 500.0, 3000.0] {
            assert_eq!(again.weather(&m.sites, start + t), n.weather(&m.sites, start + t));
            assert_eq!(again.state(&m.sites, w, start + t), n.state(&m.sites, w, start + t));
        }
        assert_eq!(n.events(&m.sites, w, h, start, start + 60.0).iter().filter(|e| e.what == tree::METEOR).count(), 1);
        // Every slope falls only once.
        while n.may(&m.sites, tree::CALL_SLIDE, start + 9.0) {
            n.call(&m.sites, w, h, tree::CALL_SLIDE, start + 9.0, 0.0);
        }
        assert_eq!(n.slides(start + 10.0) as usize, m.sites.slopes.len());
    }
    /// Saved worlds and codes from before the wonders must find their sea unchanged.
    #[test]
    fn seas_without_wonders_stay_the_same() {
        let sums = [Form::Grand, Form::Lagoon, Form::Trench].map(|form| {
            let plan = MapPlan::unpack([Wish::Any; 6], Wish::pack(&[Wish::Always, Wish::Any, Wish::Always, Wish::Always, Wish::Any, Wish::Always, Wish::Always, Wish::Any]) as u64 | (form as u64 & 3) << 13 | (form as u64 >> 2) << 24 | 1 << 17);
            let [w, h] = crate::world::sea_size(20_000, &plan);
            hash(&generate(w, h, 77, &plan).ground)
        });
        assert_eq!(sums, [17234693865069158522, 16704276257139838522, 1445060501514391673]);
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
                    assert!(m.sites.vents.iter().any(|v| v.group >= m.sites.volcanoes.len()) && !m.sites.volcanoes.is_empty() && (form == Form::Shaft || m.sites.passes.len() >= 2));
                    let s = &m.sites;
                    println!("{form:?} {scale} {seed}: beds {}, seeps {}, graves {}, reefs {}, river {:?}", s.beds.len(), s.seeps.len(), s.graves.len(), s.reefs.len(), s.river);
                    assert!(!s.beds.is_empty() && !s.seeps.is_empty() && (form == Form::Shaft || !s.graves.is_empty()) && !s.reefs.is_empty() && s.river.is_some(), "{form:?} {scale} {seed}");
                    assert!(m.sites.passes.iter().all(|p| !p.ways[0].is_empty() && !p.ways[1].is_empty()), "{form:?} {scale} {seed}");
                }
            }
        }
        // The smallest worlds and any choice must work, too.
        let mut d = Dice(5);
        for seed in 0..60 {
            let mut any = |n: usize| (d.roll() * n as f32) as usize % n;
            let plan = MapPlan { areas: std::array::from_fn(|_| Wish::ALL[any(3)]), lands: std::array::from_fn(|_| Wish::ALL[any(3)]), wonders: std::array::from_fn(|_| Wish::ALL[any(3)]), form: Form::ALL[any(11)], size: Size::ALL[any(3)], planet: Planet::ALL[any(15)], wild: Wild::Wild, classic: false };
            let [w, h] = crate::world::sea_size([1000, 3000, 20_000][any(3)], &plan);
            let m = generate(w, h, seed, &plan);
            for land in (0..14).filter(|l| if *l < 8 { plan.lands[*l] } else { plan.wonders[*l - 8] } == Wish::Never) {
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
        for kind in [tree::SLIDE, tree::FLIP, tree::ERUPTION, tree::PASS_SHUT, tree::PASS_OPEN, tree::VENT, tree::METEOR, tree::AGE_OVER] {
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
        // What drifts gets past the islands and never sits inside one.
        assert!(m.sites.slopes.len() >= 3 && !m.sites.ore.is_empty(), "{} slopes, {} ore", m.sites.slopes.len(), m.sites.ore.len());
        let (mut rafts, mut crossed) = (0, 0);
        let mut before: Vec<(u32, [f32; 3])> = Vec::new();
        for age in (0..20_000).map(|n| n as f64) {
            let now = nature.drifting(&m.sites, w, age);
            for (id, [x, ..]) in &now {
                assert!(m.sites.lanes.contains(&(*x as u32)), "{x}");
                rafts += (id >> 24 == 1) as u32;
                if let Some(b) = before.iter().find(|b| b.0 == *id) {
                    let far = (x - b.1[0]).abs().min(w as f32 - (x - b.1[0]).abs());
                    crossed += (far > 3.0) as u32;
                }
            }
            before = now;
        }
        assert!(rafts > 100 && crossed > 0, "{rafts} {crossed}");
        // Nothing moves in a sea that is meant to stay as it is.
        let still = MapPlan { wild: Wild::Off, ..plan };
        let nature = Nature::new(4, &still);
        assert!(nature.events(&m.sites, w, h, 0.0, 50_000.0).is_empty());
        assert_eq!(nature.state(&m.sites, w, 0.0), nature.state(&m.sites, w, 40_000.0));
    }
    /// The player can stop what comes by itself, and get more of it, without changing what has been.
    #[test]
    fn the_player_decides_how_much_happens() {
        let plan = MapPlan { wild: Wild::Normal, ..Default::default() };
        let m = crate::map::generate(300, 150, 5, &plan);
        let many = |pace: &[(f64, u8)], from: f64, to: f64| {
            let mut n = Nature::new(5, &plan);
            n.obey(&crate::rules::Rules { pace: pace.to_vec(), ..Default::default() });
            n.events(&m.sites, 300, 150, from, to)
        };
        let (half, end) = (30_000.0, 60_000.0);
        let happens = |all: &[Event]| all.iter().filter(|e| Happen::of(e.what).is_some()).count() as f64;
        let usual = many(&[], half, end);
        for often in [0, 2, 3] {
            // What was before the change stays as it was.
            assert_eq!(many(&[(half, often)], 0.0, half), many(&[], 0.0, half));
        }
        assert_eq!(happens(&many(&[(half, 0)], half, end)), 0.0);
        assert!(many(&[(half, 0)], half, end).iter().all(|e| matches!(e.what, tree::VENT | tree::GIANT | tree::AGE_OVER)));
        let more = [2, 3].map(|o| happens(&many(&[(half, o)], half, end)) / happens(&usual));
        assert!((more[0] - 2.0).abs() < 0.25 && (more[1] - 4.0).abs() < 0.4, "{more:?}");
        let mut quiet = Nature::new(5, &plan);
        quiet.obey(&crate::rules::Rules { pace: vec![(half, 0)], sun: 0.5, ..Default::default() });
        // A while after the change even the last ones are over.
        for t in (0..2000).map(|t| half + 3000.0 + 10.0 * t as f64) {
            let w = quiet.weather(&m.sites, t);
            assert!(w.storm == 0.0 && w.on == 0 && w.eruption == 0.0 && w.quake < 0.01, "{t}: {w:?}");
        }
    }
}
