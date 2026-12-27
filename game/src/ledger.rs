//! What the statistics page shows. The first half is a table of all charts, the second half measures the world
//! and keeps the numbers over time. A new number needs one line in `cards` and one in `measured`.
use crate::groups::Group;
use crate::tale;
use crate::world::{Stats, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What the charts are sorted by. A topic without charts is not shown.
pub const TOPICS: [&str; 9] = ["Overview", "Population", "Births and deaths", "Ways of life", "Bodies", "Air and water", "Weather", "World", "Buoys"];
pub const POPULATION: usize = 1;
pub const TURNOVER: usize = 2;
pub const WAYS: usize = 3;
pub const BODIES: usize = 4;
pub const WATER: usize = 5;
pub const WEATHER: usize = 6;
pub const PLANET: usize = 7;
pub const BUOYED: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unit {
    Count,
    /// The number is a sum that only grows, and what is shown is how much it grows in a minute.
    PerMinute,
    /// From 0 to 1.
    Percent,
    Degrees,
    /// How much of something is in one patch of water, or another number with one digit behind the point.
    Amount,
    /// One of the traits of `tale::Sample`.
    Trait(usize),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    /// Plants, grazers, hunters or simple cells.
    Kind(usize),
    /// One of the colours for everything else.
    Own(usize),
}
/// One line of a chart, or one bar.
#[derive(Clone, Debug)]
pub struct Curve {
    pub key: &'static str,
    pub name: &'static str,
    pub paint: Paint,
}
#[derive(Clone, Debug)]
pub struct Card {
    pub topic: usize,
    pub name: &'static str,
    pub about: &'static str,
    pub unit: Unit,
    pub curves: Vec<Curve>,
    /// Whether it is on the first page, too.
    pub first: bool,
    /// Bars that compare the sums, instead of lines over time.
    pub bars: bool,
}
impl Card {
    fn new(topic: usize, name: &'static str, about: &'static str, unit: Unit, curves: &[(&'static str, &'static str, Paint)]) -> Self {
        Self { topic, name, about, unit, curves: curves.iter().map(|c| Curve { key: c.0, name: c.1, paint: c.2 }).collect(), first: false, bars: false }
    }
    fn first(self) -> Self {
        Self { first: true, ..self }
    }
    fn bars(self) -> Self {
        Self { bars: true, ..self }
    }
}

/// The ways to die, with the numbers of `tale::FATES`.
const DEATHS: [(usize, &str, &str); 13] = [
    (tale::EATEN, "died.eaten", "Eaten"),
    (tale::STARVED, "died.starved", "Starved"),
    (tale::OLD_AGE, "died.old", "Old age"),
    (tale::POISONED, "died.poisoned", "Poisoned"),
    (tale::BURST, "died.burst", "Burst"),
    (tale::REMOVED, "died.removed", "Removed by you"),
    (tale::CROWDED, "died.crowded", "Worn down in the crowd"),
    (tale::SUNBURN, "died.sunburn", "Sunburn"),
    (tale::WEATHER, "died.weather", "Heat or cold"),
    (tale::BROKEN, "died.broken", "Broken DNA"),
    (tale::VENOM, "died.venom", "Venom"),
    (tale::ACID, "died.acid", "Sour water"),
    (tale::LYSED, "died.viruses", "Viruses"),
];
/// In the order of `Group::ALL`.
const WAY: [&str; 15] = ["way.plant", "way.light", "way.chemical", "way.sugar", "way.scavenger", "way.filter", "way.grazer", "way.hunter", "way.top", "way.omnivore", "way.green-grazer", "way.green-hunter", "way.cannibal", "way.unknown", "way.mixed"];
/// In the order of `tale::TRAITS`.
const TRAIT: [&str; tale::TRAITS] = ["trait.size", "trait.speed", "trait.armor", "trait.depth", "trait.light", "trait.eyes", "trait.energy", "trait.generation"];
pub const TRAITS: [(&str, &str); tale::TRAITS] = [
    ("Size", "How large the average cell is"),
    ("Top speed", "How fast the average cell can swim"),
    ("Armor", "How well the average cell is protected"),
    ("Depth", "How deep cells live, from the surface to the seabed"),
    ("Light gathering", "How much of the body catches light"),
    ("Eyespots", "How much of the body can see"),
    ("Energy", "How full the energy stores are"),
    ("Generation", "How many mothers in a row came before"),
];
/// The keys of the buoys: what they measure, then one for each buoy.
const BUOY: [[&str; tale::BUOYS]; tale::PROBES] = [
    ["buoy.0.cells", "buoy.1.cells", "buoy.2.cells", "buoy.3.cells", "buoy.4.cells"],
    ["buoy.0.warmth", "buoy.1.warmth", "buoy.2.warmth", "buoy.3.warmth", "buoy.4.warmth"],
    ["buoy.0.oxygen", "buoy.1.oxygen", "buoy.2.oxygen", "buoy.3.oxygen", "buoy.4.oxygen"],
    ["buoy.0.carbon", "buoy.1.carbon", "buoy.2.carbon", "buoy.3.carbon", "buoy.4.carbon"],
    ["buoy.0.ammonium", "buoy.1.ammonium", "buoy.2.ammonium", "buoy.3.ammonium", "buoy.4.ammonium"],
    ["buoy.0.sulfide", "buoy.1.sulfide", "buoy.2.sulfide", "buoy.3.sulfide", "buoy.4.sulfide"],
];
pub const BUOY_NAMES: [&str; tale::BUOYS] = ["Buoy 1", "Buoy 2", "Buoy 3", "Buoy 4", "Buoy 5"];
/// Which trait a key stands for.
pub fn trait_of(key: &str) -> Option<usize> {
    TRAIT.iter().position(|t| *t == key)
}
/// Which kind of life a key counts, or 4 for all together.
pub fn kind_of(key: &str) -> Option<usize> {
    ["kind.plants", "kind.grazers", "kind.hunters", "kind.simple", "kind.all"].iter().position(|k| *k == key)
}

/// All charts, in the order in which they are shown.
pub fn cards() -> Vec<Card> {
    use Paint::{Kind, Own};
    use Unit::*;
    let mut all = vec![
        Card::new(POPULATION, "Living cells", "All cells together", Count, &[("kind.all", "Living cells", Own(0))]).first(),
        Card::new(POPULATION, "Plants", "They make sugar from light", Count, &[("kind.plants", "Plants", Kind(0))]),
        Card::new(POPULATION, "Grazers", "They eat plants", Count, &[("kind.grazers", "Grazers", Kind(1))]),
        Card::new(POPULATION, "Hunters", "They eat other cells", Count, &[("kind.hunters", "Hunters", Kind(2))]),
        Card::new(POPULATION, "Simple cells", "They have no nucleus", Count, &[("kind.simple", "Simple cells", Kind(3))]),
        Card::new(POPULATION, "Species alive", "More species make a world harder to break", Count, &[("species", "Species alive", Own(0))]).first(),
        Card::new(POPULATION, "Resting in cysts", "The share of all cells that waits for better times", Percent, &[("resting", "Resting in cysts", Own(0))]),
        Card::new(TURNOVER, "Births and deaths", "Where the lines cross, life begins to grow or to shrink", PerMinute, &[("born", "Born", Own(0)), ("died", "Died", Own(1))]).first(),
        Card::new(TURNOVER, "What cells die of", "All deaths in the time you see", Count, &DEATHS.map(|d| (d.1, d.2, Own(1)))).first().bars(),
        Card::new(TURNOVER, "Eaten, starved or burst", "Hunters, hunger and too much water inside", PerMinute, &[("died.eaten", "Eaten", Own(0)), ("died.starved", "Starved", Own(1)), ("died.burst", "Burst", Own(2))]),
        Card::new(TURNOVER, "Sickness and poison", "Rises when viruses or venom spread", PerMinute, &[("died.viruses", "Viruses", Own(0)), ("died.venom", "Venom", Own(1)), ("died.poisoned", "Poisoned", Own(2))]),
        Card::new(TURNOVER, "Guests that moved in", "Swallowed cells that stayed alive and became a part of their eater", Count, &[("joined", "Guests that moved in", Own(0))]),
        Card::new(TURNOVER, "Time until they divide", "World seconds from birth to division. Shorter means better fed or quicker", Amount, &[("grow.time.0", "Plants", Kind(0)), ("grow.time.1", "Grazers", Kind(1)), ("grow.time.2", "Hunters", Kind(2)), ("grow.time.3", "Simple cells", Kind(3))]).first(),
        Card::new(TURNOVER, "Energy for a new cell", "How much energy they spend for each part of their body until they divide. Less means that life got more efficient", Amount, &[("grow.cost.0", "Plants", Kind(0)), ("grow.cost.1", "Grazers", Kind(1)), ("grow.cost.2", "Hunters", Kind(2)), ("grow.cost.3", "Simple cells", Kind(3))]).first(),
        Card::new(TURNOVER, "Parasites", "Small cells that live inside larger ones and eat with them", Count, &[("lodgers", "Parasites", Own(2))]),
        Card::new(TURNOVER, "Mixed genes", "Divisions that took over genes of another cell", PerMinute, &[("mated", "Mixed genes", Own(0))]),
        Card::new(TURNOVER, "Trade between partners", "How often docked cells of different species gave each other food", PerMinute, &[("traded", "Trade", Own(1))]),
        Card::new(TURNOVER, "Gene bridges", "How often bacteria handed a ring of DNA to a neighbor. Poison in the water makes them do it more", PerMinute, &[("bridged", "Gene bridges", Own(2))]),
    ];
    all.extend(Group::ALL.iter().zip(WAY).map(|(g, key)| Card::new(WAYS, g.name(), "", Count, &[(key, g.name(), Own(0))])));
    all.extend(TRAITS.iter().enumerate().map(|(n, (name, about))| {
        let c = Card::new(BODIES, name, about, Trait(n), &[(TRAIT[n], name, Own(0))]);
        if n == 0 { c.first() } else { c }
    }));
    all.extend([
        Card::new(WATER, "Gases in the air", "Plants turn carbon dioxide into oxygen, and all who breathe turn it back", Percent, &[("air.oxygen", "Oxygen", Own(0)), ("air.carbon", "Carbon dioxide", Own(1))]).first(),
        Card::new(WATER, "Warmth of the water", "Follows the seasons, hot vents, ice ages and the gases in the air", Degrees, &[("water.warmth", "Whole sea", Own(0)), ("water.top", "At the surface", Own(1))]),
        Card::new(WATER, "Gases in the water", "Carbon dioxide feeds plants, and too much of it makes the water sour", Amount, &[("sea.carbon", "Carbon dioxide", Own(1)), ("sea.sulfide", "Sulfide", Own(3))]),
        Card::new(WATER, "Methane", "It rises from vents and foul water, and some microbes eat it", Amount, &[("sea.methane", "Methane", Own(2))]),
        Card::new(WATER, "Nitrate", "Microbes make it from ammonium, and it feeds plants", Amount, &[("sea.nitrate", "Nitrate", Own(4))]),
        Card::new(WATER, "Iron and rust", "Oxygen turns iron into rust, which sinks to the seabed", Amount, &[("sea.iron", "Iron", Own(3)), ("sea.rust", "Rust", Own(1))]),
        Card::new(WATER, "Chalk and acids", "Shells of the dead become chalk. Fermenting leaves acids", Amount, &[("sea.chalk", "Chalk", Own(0)), ("sea.broth", "Acids and alcohol", Own(3))]),
        Card::new(WATER, "Silica", "What glass is made of. Glass walls take it out of the water, and it comes back when their owners die", Amount, &[("sea.silica", "Silica", Own(0))]),
        Card::new(WATER, "Dangerous water", "The share of the sea that is too sour, or has hardly any oxygen", Percent, &[("sea.sour", "Sour", Own(3)), ("sea.airless", "Without oxygen", Own(2))]),
        Card::new(WATER, "Free nitrogen", "The share of all nitrogen that no cell holds. It limits how much life there can be", Percent, &[("water.nitrogen", "Free nitrogen", Own(0))]),
        Card::new(WEATHER, "Storms and wind", "Storms stir the sea. When the wind sleeps, less food comes up from the deep", Percent, &[("weather.wind", "Wind", Own(0)), ("weather.storm", "Storm", Own(1))]),
        Card::new(WEATHER, "Daylight", "Days, seasons, clouds, dust and eclipses together", Percent, &[("weather.day", "Daylight", Own(3))]),
        Card::new(WEATHER, "Harsh light", "Oxygen in the air holds it back. It burns cells and breaks their DNA", Percent, &[("weather.uv", "Harsh light", Own(2))]),
        Card::new(WEATHER, "Warmth from the air", "Carbon dioxide and methane keep the sea warm. Zero is a common sky", Degrees, &[("weather.green", "Warmth from the air", Own(1))]),
        Card::new(PLANET, "Ice on the sea", "How much of the surface is frozen. Below it, it is dark and cold", Percent, &[("world.ice", "Ice on the sea", Own(0))]).first(),
        Card::new(PLANET, "Heat from below", "The share of the sea that hot vents and volcanoes warm", Percent, &[("world.vents", "Heat from below", Own(1))]),
    ]);
    let buoys = [
        ("Cells at the buoys", "How many cells live around each marked place", Count),
        ("Warmth at the buoys", "Vents, ice and seasons reach every place differently", Degrees),
        ("Oxygen at the buoys", "High where plants grow, low where much rots", Amount),
        ("Carbon dioxide at the buoys", "Plants need it, and too much makes the water sour", Amount),
        ("Ammonium at the buoys", "It feeds plants. Where it runs out, nothing grows", Amount),
        ("Sulfide at the buoys", "It comes from black vents and foul water", Amount),
    ];
    all.extend(buoys.into_iter().enumerate().map(|(p, (name, about, unit))| Card::new(BUOYED, name, about, unit, &std::array::from_fn::<_, { tale::BUOYS }, _>(|n| (BUOY[p][n], BUOY_NAMES[n], Own(n))))));
    all
}

/// All numbers that are kept over time, as they are now.
fn measured(world: &World, s: &Stats) -> Vec<(&'static str, f64)> {
    let tale = &world.tale;
    let part = |a: u32, b: u32| a as f64 / b.max(1) as f64;
    let all: u32 = s.kinds.iter().sum();
    let died = (0..tale::FATES).filter(|f| tale::deadly(*f)).map(|f| tale.fates[f]).sum::<u64>();
    let mut v = vec![
        ("kind.all", all as f64),
        ("kind.plants", s.kinds[0] as f64),
        ("kind.grazers", s.kinds[1] as f64),
        ("kind.hunters", s.kinds[2] as f64),
        ("kind.simple", s.kinds[3] as f64),
        ("species", s.species as f64),
        ("resting", part(s.resting, all)),
        ("born", tale.fates[tale::BORN] as f64),
        ("died", died as f64),
        ("joined", s.joined as f64),
        ("mated", s.mated as f64),
        ("traded", tale.trades as f64),
        ("bridged", tale.bridges as f64),
        ("lodgers", s.lodgers as f64),
        ("air.oxygen", s.air[1] as f64 / s.sea.all_air(s.air) as f64),
        ("air.carbon", s.air[0] as f64 / s.sea.all_air(s.air) as f64),
        ("water.warmth", 0.2 * part(s.sea.heat, s.sea.patches)),
        ("water.top", 0.2 * part(s.sea.top_heat, s.sea.top)),
        ("sea.carbon", part(s.sea.co2, s.sea.patches)),
        ("sea.sulfide", part(s.sea.sulfide, s.sea.patches)),
        ("sea.methane", part(s.sea.methane, s.sea.patches)),
        ("sea.nitrate", part(s.sea.nitrate, s.sea.patches)),
        ("sea.iron", part(s.sea.iron, s.sea.patches)),
        ("sea.rust", part(s.sea.rust, s.sea.patches)),
        ("sea.chalk", part(s.sea.chalk, s.sea.patches)),
        ("sea.broth", part(s.sea.broth, s.sea.patches)),
        ("sea.silica", part(s.dissolved_silica, s.sea.patches)),
        ("sea.sour", part(s.sea.sour, s.sea.patches)),
        ("sea.airless", part(s.sea.airless, s.sea.patches)),
        ("water.nitrogen", part(s.free_nitrogen, s.nitrogen)),
    ];
    v.extend(DEATHS.map(|(f, key, _)| (key, tale.fates[f] as f64)));
    if let Some(mean) = tale.mean {
        v.extend(TRAIT.iter().zip(mean).map(|(k, m)| (*k, m as f64)));
    }
    const GROW: [[&str; 4]; 2] = [["grow.time.0", "grow.time.1", "grow.time.2", "grow.time.3"], ["grow.cost.0", "grow.cost.1", "grow.cost.2", "grow.cost.3"]];
    for (kind, g) in (0..4).filter_map(|k| Some((k, tale.pick.growth(k)?))) {
        v.extend([(GROW[0][kind], g[0]), (GROW[1][kind], g[1])]);
    }
    v.extend(world.outside());
    for (n, now) in tale.buoys.iter().enumerate().filter_map(|(n, b)| Some((n, b.as_ref()?.now?))) {
        v.extend(BUOY.iter().zip(now).map(|(keys, v)| (keys[n], v as f64)));
    }
    let mut ways = [0u32; 15];
    for (n, l) in world.tree.lines.iter().enumerate().filter(|l| l.1.now > 0) {
        ways[tale.group(&world.tree, n) as usize] += l.now;
    }
    v.extend(WAY.iter().zip(ways).map(|(k, n)| (*k, n as f64)));
    v
}

/// Numbers over time. All curves have a place for every age, which is empty where nothing was known yet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Curves {
    pub ages: Vec<f64>,
    pub values: BTreeMap<String, Vec<Option<f64>>>,
}
impl Curves {
    fn add(&mut self, age: f64, new: &[(&'static str, f64)]) {
        // While going back in time, the future is not known yet.
        let known = self.ages.partition_point(|a| *a < age);
        self.ages.truncate(known);
        self.values.values_mut().for_each(|v| v.truncate(known));
        for (key, v) in new {
            let c = self.values.entry(key.to_string()).or_default();
            c.resize(known, None);
            // Four digits are more than anyone can see, and make the file small.
            c.push(v.is_finite().then(|| if v.fract() == 0.0 { *v } else { (v * 1e4).round() / 1e4 }));
        }
        self.ages.push(age);
        self.values.values_mut().for_each(|v| v.resize(known + 1, None));
    }
    /// Leaves out every second age.
    fn thin(&mut self) {
        fn half<T>(v: &mut Vec<T>) {
            let mut n = 0;
            v.retain(|_| {
                n += 1;
                n % 2 == 1
            });
        }
        half(&mut self.ages);
        self.values.values_mut().for_each(half);
    }
    /// Forgets what is older than this.
    pub fn forget(&mut self, before: f64) {
        let n = self.ages.partition_point(|a| *a < before);
        self.ages.drain(..n);
        self.values.values_mut().for_each(|v| drop(v.drain(..n)));
    }
    pub fn of(&self, key: &str) -> Vec<(f64, f64)> {
        self.values.get(key).map_or_else(Vec::new, |v| self.ages.iter().zip(v).filter_map(|(a, v)| v.map(|v| (*a, v))).collect())
    }
}

/// How many ages the curves of the whole time keep.
const LONG: usize = 360;
/// World seconds between two looks at the last while.
const OFTEN: f64 = 4.0;
/// How many world seconds the last while is.
pub const WHILE: f64 = 900.0;

/// The curves of a world: all of its time in few points, and the last while in many.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ledger {
    pub whole: Curves,
    pub late: Curves,
    every: f64,
}
impl Ledger {
    /// Forgets what a buoy has measured, so that its number can go to another one.
    pub fn drop_buoy(&mut self, n: usize) {
        for keys in BUOY {
            self.whole.values.remove(keys[n]);
            self.late.values.remove(keys[n]);
        }
    }
    fn note(&mut self, age: f64, new: &[(&'static str, f64)]) {
        self.late.add(age, new);
        self.late.forget(age - WHILE);
        if self.whole.ages.iter().rev().find(|a| **a < age).is_none_or(|a| age - a >= self.every) {
            self.whole.add(age, new);
            if self.whole.ages.len() > LONG {
                self.whole.thin();
                self.every = (self.every * 2.0).max((age - self.whole.ages[0]) / LONG as f64);
            }
        }
    }
}

/// Takes in how the world is now, if it is time for it. Tells whether it was.
pub fn look(world: &mut World, s: &Stats) -> bool {
    let age = s.tick as f64 / crate::world::STEPS_PER_SECOND;
    let last = world.tale.ledger.late.ages.last();
    let due = last.is_none_or(|a| age - a >= OFTEN || age < *a);
    if due {
        let new = measured(world, s);
        world.tale.ledger.note(age, &new);
    }
    due
}

/// How much a sum grew in each minute. Many points become few, or the line would only be noise.
pub fn per_minute(sums: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let step = sums.len().div_ceil(90).max(1);
    // From the end, so that the newest number is always there.
    let mut at: Vec<(f64, f64)> = sums.iter().rev().step_by(step).copied().collect();
    at.reverse();
    // A sum that got smaller began anew.
    at.windows(2).filter(|w| w[1].0 > w[0].0 && w[1].1 >= w[0].1).map(|w| (w[1].0, (w[1].1 - w[0].1) / (w[1].0 - w[0].0) * 60.0)).collect()
}

/// A round number at or above the highest value, and into how many parts it divides well.
pub fn round_top(v: f64) -> (f64, usize) {
    if v <= 0.0 {
        return (1.0, 2);
    }
    let ten = 10f64.powf(v.log10().floor());
    [(1.0, 2), (1.5, 3), (2.0, 2), (3.0, 3), (4.0, 2), (5.0, 2), (6.0, 3), (8.0, 2), (10.0, 2)].into_iter().map(|(m, n)| (m * ten, n)).find(|t| t.0 >= v * 0.9999).unwrap_or((10.0 * ten, 2))
}

/// A round distance between two lines behind a chart.
pub fn round_step(v: f64) -> f64 {
    let ten = 10f64.powf(v.max(1e-9).log10().floor());
    [1.0, 2.0, 5.0].into_iter().map(|m| m * ten).find(|t| *t >= v * 0.9999).unwrap_or(10.0 * ten)
}

#[cfg(test)]
pub fn texts() -> Vec<&'static str> {
    TOPICS.into_iter().chain(cards().into_iter().flat_map(|c| [c.name, c.about].into_iter().chain(c.curves.into_iter().map(|c| c.name)))).filter(|t| !t.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_stay_short_and_know_the_whole_time() {
        let mut l = Ledger::default();
        for n in 0..5000 {
            let age = n as f64 * 4.0;
            let mut new = vec![("born", n as f64 * 8.0)];
            // A number that the game began to measure later.
            if n >= 2500 {
                new.push(("late", 0.123456));
            }
            l.note(age, &new);
        }
        assert!(l.whole.ages.len() <= LONG && l.whole.ages.len() > LONG / 3, "{}", l.whole.ages.len());
        assert!(l.whole.ages[0] == 0.0 && l.whole.values.values().all(|v| v.len() == l.whole.ages.len()));
        assert!(l.late.ages.len() <= 227 && l.late.ages[0] >= 4999.0 * 4.0 - WHILE);
        let late = l.whole.of("late");
        assert!(late[0].0 >= 10000.0 && late[0].1 == 0.1235);
        // Thinning a sum doesn't change how fast it grows.
        assert!(per_minute(&l.whole.of("born")).iter().all(|p| (p.1 - 120.0).abs() < 1e-6));
        // It survives a save, and going back in time forgets the future.
        let mut l: Ledger = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        l.note(100.0, &[("born", 5.0)]);
        assert_eq!((l.late.ages.as_slice(), l.whole.ages.last().unwrap() <= &100.0), ([100.0].as_slice(), true));
    }

    #[test]
    fn every_chart_has_a_topic_and_names_of_its_own() {
        let all = cards();
        assert!(all.iter().all(|c| c.topic > 0 && c.topic < TOPICS.len() && !c.curves.is_empty()));
        let mut names: Vec<_> = all.iter().map(|c| c.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), all.len());
        for t in [0.3, 1.0, 7.0, 42.0, 123456.0] {
            let (top, _) = round_top(t);
            assert!(top >= t * 0.999 && top <= t * 2.1, "{t} {top}");
        }
    }
}
