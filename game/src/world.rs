//! The living world on the graphics card.
use crate::happen::ZONES;
use crate::god::TRAY_HEAD;
use crate::map::MapPlan;
use crate::nature::{FLOATS, Fresh, Nature, Sites, State, Weather, Wild};
use crate::species::{Genes, Start, GENES_3, GENES_4, GENES_7, GENES_9, LINKS, OLDER_GENES, MOST_KINDS, PARTS, PLAIN, TABLE};
use crate::tale::{Life, Tale, DUG, FIRST_CHILD, PET, ROW, SEATS, S_DISSOLVED, S_DUG, S_LODGERS, S_MEALS, S_ROWS, S_SILICA, S_SEA, S_WATCHED};
use crate::tree::{Line, Stray, Tree, NONE};
use bytemuck::{Pod, Zeroable};
use std::{mem::offset_of, sync::{mpsc, Arc}, thread::JoinHandle, time::Instant};

pub const COMMON: &str = include_str!("shaders/common.wgsl");
pub const STEPS_PER_SECOND: f64 = 30.0;
/// Neighbours find each other by numbers of 20 bits. So many cells need about 4 GB on the card.
pub const MAX_CELLS: u32 = (1 << 20) - 64;
/// How many cells fit into the memory of a new world for `scale` cells. When they become more, it gets more memory, see `grow`.
pub fn slots(scale: u32) -> u32 {
    // As it was when worlds could not grow, so that they still open.
    let most = if scale > 200_000 { (1 << 19) - 64 } else { (1 << 18) - 64 };
    (scale * 5 / 2).clamp(1024, most).next_multiple_of(64)
}
/// The same in worlds that were saved when memory was tight, and stopped growing.
pub fn older_slots(scale: u32) -> u32 {
    (scale + scale / 4).clamp(1024, 1 << 18).next_multiple_of(64)
}
/// How many places the table of species has in a world with so many slots. Every species needs a living cell.
fn kinds_for(slots: u32) -> u64 {
    (slots as u64).clamp(TABLE as u64, MOST_KINDS as u64)
}
/// How many numbers the counts take, laid out as in base.wgsl.
fn stats_for(slots: u32) -> u64 {
    (S_ROWS + ROW * kinds_for(slots) as usize) as u64
}
/// The number of slots of a saved world that has grown, from the size of its copy.
pub fn slots_in(recipe: &Recipe, raw: usize) -> Option<u32> { slots_with(recipe, raw, size_of::<Cell>(), CHANNELS as usize) }
/// The same for cells and water of another size, as in saves of older versions.
fn slots_with(recipe: &Recipe, raw: usize, cell: usize, channels: usize) -> Option<u32> {
    let patches = sea_size(recipe.scale, &recipe.map).map(|n| n as usize).iter().product::<usize>();
    let each = cell + SIGNALS * 4 + LINKS * 8 + 4 + size_of::<Genes>();
    let rest = 4 + 32 + TABLE * size_of::<Genes>() + AIR as usize + patches * (channels * 4 + 4);
    // Seas that change also keep their ground without the changes.
    [rest, rest + patches * 4].into_iter().filter_map(|r| raw.checked_sub(r)).find_map(|all| {
        let n = all / each;
        (all % each == 0 && n % 64 == 0 && n >= slots(recipe.scale) as usize && n <= MAX_CELLS as usize).then_some(n as u32)
    })
}
const S_BORN: usize = 528;
use crate::tale::S_STRAY_GENES;
const S_STRAYS: usize = 536;
const STRAYS: usize = 6;
/// The most steps that go to the card at once.
pub const BATCH: u32 = 64;
/// Settings for each half of a step: its own, and those for the extra turn of the water.
const SLOTS: u32 = 2;
/// How much room each cell gets. The seas of today hold more rock and deep dark water, so they are larger.
const ROOM: f32 = 13.0;
const MORE_ROOM: f32 = 1.5;
const MOST_WATER: f32 = 4.0 * 9_000_000.0;
/// Seconds of the world, and of the player, that pass at least before the ground is laid out anew.
const LAY_EVERY: f64 = 4.0;
const LAY_WAIT: f32 = 0.25;
/// Width and height of a sea in patches.
pub fn sea_size(scale: u32, plan: &MapPlan) -> [u32; 2] {
    let area = scale as f32 * ROOM * if plan.classic { 1.0 } else { MORE_ROOM * plan.size.side().powi(2) };
    // More water than this doesn't fit into one piece of the card's memory.
    let area = if plan.size == crate::map::Size::Ocean { area.min(MOST_WATER) } else { area };
    // Wide like an ocean, with a seam where left meets right.
    let wide = plan.form.wide();
    // Both halves of a mirrored sea are equally wide.
    let even = |w: u32| if plan.form == crate::map::Form::Mirror { w + w % 2 } else { w };
    [even(((area * wide).sqrt() / 2.0).ceil() as u32), ((area / wide).sqrt() / 2.0).ceil() as u32]
}
/// Patches of open, sunny water that each cell of the chosen number gets at the start of a large sea.
const HOME: f32 = 1.5;
/// Where the first cells of a large sea start, from 0 to 1 across: from where, and how wide. In the whole sea they would be
/// too far apart, and most grazers would starve before they find a plant. From its sunniest part, life spreads.
fn home(ground: &[u32], w: usize, scale: usize, deep: Option<f32>) -> [f32; 2] {
    let Some(deep) = deep else { return [0.0, 1.0] };
    let rows = (ground.len() / w) as f32 * deep;
    let (mut sun, mut open) = (vec![0; w], vec![0; w]);
    for (i, g) in ground[..rows as usize * w].iter().enumerate().filter(|(_, g)| *g & crate::map::ROCK == 0) {
        sun[i % w] += g & 255;
        open[i % w] += 1;
    }
    let part = |from: usize| (0..w / 5).map(|x| sun[(from + x) % w]).sum::<u32>();
    let mid = (0..w).step_by(4).max_by_key(|x| part(*x)).unwrap_or(0) + w / 10;
    let mut half = w / 16;
    while half < w / 2 && (mid + w - half..=mid + w + half).map(|x| open[x % w]).sum::<usize>() < (scale as f32 * HOME) as usize {
        half += 1;
    }
    [((mid + w - half) % w) as f32 / w as f32, (2 * half) as f32 / w as f32]
}
/// Planets with less sunlight than this let life begin at a hot vent.
const DIM: f32 = 0.45;
/// Where the very first cell of a world of one cell begins, from 0 to 1. All life hangs on it, so it needs open water with what it lives
/// from: sunlight a little below the surface, not in the shade of rock or ice, or else the ground beside a hot vent.
fn cradle(ground: &[u32], w: usize, vents: bool, sun: f32) -> [f32; 2] {
    let h = ground.len() / w;
    let good = |x: usize, y: usize| {
        let g = ground[y * w + x % w];
        if g & crate::map::ROCK != 0 { -1.0 } else { (if vents { g >> 16 & 255 } else { g & 255 }) as f32 / 255.0 }
    };
    // Currents carry it about, so the water around counts as well.
    let (low, high, wide) = if vents { (h / 3, h.saturating_sub(4), 3) } else { ((h / 16).max(4), (h / 4).max(8), 14) };
    // Under a bright sun it begins further down.
    let depth = 0.12 + 0.12 * (sun - 1.0).clamp(0.0, 0.7);
    let mut best = ([0.5, depth], f32::MIN);
    for y in (low..high).step_by(3) {
        for x in (0..w).step_by(3).filter(|x| good(*x, y) > 0.0) {
            let mut sum = 0.0;
            for j in (0..=2 * wide).step_by(wide / 3) {
                for i in (0..=2 * wide).step_by(wide / 3) {
                    sum += good(x + w + i - wide, (y + j).saturating_sub(wide).min(h - 1));
                }
            }
            // Right below the surface the sun burns, and further down light fades. Of equal places, the one closest to the middle.
            let sum = if vents { sum } else { sum * (1.0 - 8.0 * (y as f32 / h as f32 - depth).abs()) } - 0.5 * (x as f32 / w as f32 - 0.5).abs();
            if sum > best.1 { best = ([(x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32], sum); }
        }
    }
    best.0
}
/// The mouth of the river: where the middle of its stream is, how strongly it pushes to the right, and how far it reaches.
pub fn river(sites: &Sites, w: &Weather, high: f32) -> [f32; 4] {
    let far = (high * 0.03).clamp(8.0, 40.0);
    sites.river.map_or([0.0, 0.0, 0.0, far], |([x, y], side)| [(x + side * far * 0.25) * 2.0, y * 2.0, 5.0 * side * w.river, far])
}
/// Uniform data must start at multiples of this.
const SLOT: u64 = 768;
/// Bytes for the air above the sea: carbon dioxide, oxygen, nitrogen and methane.
const AIR: u64 = 16;
/// Numbers in each patch of water.
pub const CHANNELS: u64 = 28;
/// The same in saves of versions 10 to 12, which had no hydrogen in front of the last two numbers.
pub const CHANNELS_12: usize = 26;
/// The same in saves of versions 7 to 9, which had no alarm smell and no silica in front of the last two numbers.
pub const CHANNELS_9: usize = 24;
/// The same in saves before version 7, which had no nitrate, methane, rust and chalk in front of the last two numbers.
pub const CHANNELS_6: usize = 20;
/// The same in saves before version 4.
const OLDER_CHANNELS: usize = 12;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    capacity: u32,
    grid_w: u32,
    grid_h: u32,
    water_w: u32,
    water_h: u32,
    water_side: u32,
    tick: u32,
    time: f32,
    world: [f32; 2],
    pick: [f32; 2],
    founders: u32,
    species: u32,
    seed: u32,
    drift: f32,
    balance: Balance,
    dt: f32,
    stride: f32,
    hop: u32,
    leak: f32,
    mutation: f32,
    day: f32,
    season: f32,
    sink: f32,
    storm: f32,
    tide: f32,
    uv: f32,
    green: f32,
    wind: f32,
    wind_at: f32,
    reactor: f32,
    magnet: f32,
    slide: [f32; 4],
    fall: [f32; 4],
    /// The first row of the deep water, far below the ground in seas without it. Then, as the bits of a float: how many times deeper than a small sea it is, and
    /// where the first cells start, see `home`.
    deep: [u32; 4],
    giant: [f32; 4],
    river: [f32; 4],
    /// Where the cold end of the world is, how much warmer the other one is, how cold the deep is, how strongly seasons are felt.
    climes: [f32; 4],
    /// Where something goes on: place, reach and how fast it turns. Then how much warmer it is there, and the methane,
    /// sulfide and food that come up. See `Zone` in happen.rs.
    zones: [[f32; 4]; ZONES],
    brews: [[f32; 4]; ZONES],
    /// Comet rain, how strongly the ground shakes, how much spray the storm throws up.
    sky: [f32; 4],
    floats: [[f32; 4]; FLOATS],
    more: [f32; 4],
}

/// The few numbers that decide whether plants, grazers and hunters can live side by side:
/// cost, grip and crowding for grazers and hunters, then prey smell and shade. See common.wgsl.
pub type Balance = [f32; 8];
/// The chance that a newborn cell carries a changed gene.
pub const MUTATION: f32 = 0.3;
/// Oxygen in the air above each patch of the surface in a sea with plants.
const FRESH_AIR: f32 = 96.0;
/// Carbon dioxide and nitrogen, too.
const FRESH_CO2: f32 = 9.5;
const NITROGEN_AIR: f32 = 380.0;
pub const BALANCE: Balance = [1.05, 0.75, 0.03, 0.12, 100.0, 60.0, 50.0, 150.0];

/// Seconds from one midnight to the next, and days in a year.
pub const DAY: f64 = 180.0;
pub const YEAR: f64 = 12.0;
/// After how many seconds spores may hatch, see `hatch`.
const HATCH_EVERY: f64 = 600.0;
/// How much more dead matter spreads down than up in a normal step.
const SINK: f32 = 0.28;
/// What share of a patch moves on in a normal step where the water streams one patch a second.
const DRIFT: f32 = 1.0 / STEPS_PER_SECOND as f32;

/// Where the cold end of the world lies, in world units, how much warmer the other end is, how cold the deep is, and how
/// strongly seasons are felt. The cold end is where the ice is. See `climate_at` in base.wgsl.
fn climes(sites: &Sites, plan: MapPlan, seed: u32, water: [u32; 2]) -> [f32; 4] {
    let wide = water[0] as f32 * 2.0;
    if plan.planet.still() {
        // The sun stands over the middle for ever.
        return [0.0, 0.5, 0.35, 0.6];
    }
    let cold = sites.ice.map_or_else(|| crate::species::Dice(seed ^ 0xc01d).roll() * wide, |i| i.0 * 2.0);
    [cold, 0.3, 0.42, 1.5]
}

/// Light and warmth at one moment. Both are 1 on average, so the sea gets as much energy as without them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    /// Brightness of the daylight. A little moonlight is left at night.
    pub day: f32,
    /// The time of day: 0 is midnight and 0.5 is noon.
    pub hour: f32,
    /// How warm the season is.
    pub season: f32,
    /// Spring, summer, autumn and winter.
    pub quarter: usize,
    /// Counted from 1.
    pub date: u32,
    pub night: bool,
}
impl Sky {
    /// How much brighter the season makes a day than the average.
    pub fn sunny(age: f64) -> f32 {
        (1.0 + 0.4 * ((age / DAY / YEAR).fract() * std::f64::consts::TAU).sin()) as f32
    }
    pub fn at(age: f64) -> Self {
        // A world begins on a spring morning.
        let days = age / DAY + 0.25;
        let height = -(days.fract() * std::f64::consts::TAU).cos();
        let shine = |h: f64| {
            let t = ((h + 0.5) / 1.15).clamp(0.0, 1.0);
            0.06 + t * t * (3.0 - 2.0 * t)
        };
        let year = (age / DAY / YEAR).fract();
        // The average of `shine` over a whole day.
        const MEAN: f64 = 0.5352;
        Self {
            day: (shine(height) / MEAN * Self::sunny(age) as f64) as f32,
            hour: days.fract() as f32,
            // Water warms up and cools down later than the light changes.
            season: (1.0 + 0.14 * ((year - 0.06) * std::f64::consts::TAU).sin()) as f32,
            quarter: (year * 4.0) as usize % 4,
            date: days as u32 + 1,
            night: height < -0.15,
        }
    }
}

/// All that is needed to make the same world again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recipe {
    /// The number of cells the water can feed, roughly.
    pub scale: u32,
    pub one_cell: bool,
    pub start: Start,
    pub map: MapPlan,
    pub seed: u32,
    pub balance: Balance,
    pub mutation: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, Default)]
pub struct Cell {
    pub pos: [f32; 2],
    pub prev: [f32; 2],
    pub angle: f32,
    pub radius: f32,
    pub atp: f32,
    pub health: f32,
    pub alive: u32,
    pub species: u32,
    pub seed: u32,
    pub age: f32,
    pub divide: f32,
    pub thrust: f32,
    pub turn: f32,
    pub mouth: f32,
    pub squash: [f32; 2],
    pub touched: f32,
    pub light: f32,
    pub volume: f32,
    pub voltage: f32,
    pub peroxide: f32,
    pub rest: f32,
    pub org: [i32; PARTS],
    pub sugar: i32,
    pub pyruvate: i32,
    pub lactate: i32,
    pub starch: i32,
    pub lipid: i32,
    pub amino: i32,
    pub ammonium: i32,
    pub phosphate: i32,
    pub nucleo: i32,
    pub mrna: i32,
    pub dna: i32,
    pub raw: i32,
    pub folded: i32,
    pub packed: i32,
    pub waste: i32,
    pub gut_c: i32,
    pub gut_n: i32,
    pub gut_p: i32,
    pub o2: i32,
    pub co2: i32,
    pub na: i32,
    pub k: i32,
    pub generation: u32,
    pub parent: u32,
    /// The shape of the soft body, see common.wgsl.
    pub soft: [u32; 4],
    pub grab: f32,
    /// How many cells it has swallowed.
    pub meals: f32,
    /// Breaks in its DNA that are not repaired yet.
    pub harm: f32,
    /// Above 0 it is too hot, below 0 too cold.
    pub stress: f32,
    pub flash: f32,
    pub shaken: f32,
    pub seen: f32,
    pub kin: f32,
    /// Calcium: jumps to 1 on an alarm and fades.
    pub spark: f32,
    /// Poison of others in its body.
    pub venom: f32,
    /// Chalk, made of carbon dioxide.
    pub shell: i32,
    /// Where its stalk holds on, or 0.
    pub anchor: [f32; 2],
    /// Iron, which chloroplasts need.
    pub iron: i32,
    /// What its network wants it to do, short for the card.
    pub acts: [u32; 2],
    /// What it lived from lately, see `groups::remembered`.
    pub food: [u32; 2],
    /// Below 0 a virus sleeps in its DNA. Above 0 is how far new viruses are: at 1 they burst the cell.
    pub virus: f32,
    /// Which skin that virus fits, from 0 to 1.
    pub strain: f32,
    /// Silica in its wall.
    pub glass: i32,
    /// The cell that it lives inside, as its slot + 1 and its seed, or 0.
    pub host: u32,
    pub host_seed: u32,
    /// Energy spent in this life.
    pub burnt: f32,
    /// How many parasites live inside it.
    pub lodgers: f32,
    /// The species that it caught last, as its number + 1. For simple cells the slot + 1 of the cell that a gene bridge leads to.
    pub habit: f32,
    /// Nitrate in its storage vacuole.
    pub tank: i32,
    /// How much of its machines for light it has taken down in the dark, from 0 to 1.
    pub idle: f32,
    /// How firmly the drops of protein in it have set after long stress, from 0 to 1.
    pub stuck: f32,
    /// How much warmth more or less than it was born for it has got used to.
    pub used: f32,
}
/// How long a cell was in versions 10 and 11.
pub const CELL_11: usize = size_of::<Cell>() - 16;
/// The network of a cell: its senses and the signals of its own, see life.wgsl.
pub const SIGNALS: usize = 80;
/// How many signals saves of version 9 kept, and how long a cell was in versions 5 to 9.
pub const SIGNALS_9: usize = 64;
pub const CELL_9: usize = CELL_11 - 24;
/// How many signals saves of version 3 to 8 kept.
pub const SIGNALS_7: usize = 48;
/// Bytes at the end of a cell that saves of version 2 don't have, and how many signals those kept.
pub const NEW_IN_3: usize = 64;
/// The same for saves of version 3 and 4.
pub const NEW_IN_5: usize = 8;
pub const OLDER_SIGNALS: usize = 32;
/// Bytes at the end of a cell that the first saved worlds don't have.
pub const NEWER_CELL: usize = 24;
impl Cell {
    pub fn body(&self) -> i32 {
        self.org.iter().sum()
    }
    /// What it does for the mat that it lives in, as a place in `JOBS`: `job_of` in common.wgsl.
    pub fn job(&self, slime: f32) -> usize {
        if slime <= 0.1 || self.kin <= 0.4 {
            return 0;
        }
        match self.seed & 15 {
            1 | 9 => 1,
            2 => 2,
            3 | 4 => 3,
            5 => 4,
            _ => 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub tick: u32,
    pub alive: u32,
    pub carbon: u32,
    pub nitrogen: u32,
    /// Oxygen plus carbon dioxide. Photosynthesis and breathing only swap one for the other.
    pub gases: u32,
    pub phosphorus: u32,
    pub sodium: u32,
    pub potassium: u32,
    pub oxygen: u32,
    pub iron: u32,
    /// Carbon dioxide and oxygen in the air.
    pub air: [u32; 2],
    pub free_nitrogen: u32,
    /// Hungry cells waiting in cysts.
    pub resting: u32,
    /// The same for each species, by its slot in the table on the card.
    pub cysts: Vec<u32>,
    /// Plants, grazers, hunters and simple cells.
    pub kinds: [u32; 4],
    /// How much their bodies hold, all cells of a kind together. Simple cells are tiny, so their number alone misleads.
    pub weight: [u32; 4],
    /// Species with at least one living cell.
    pub species: u32,
    pub born: u32,
    pub starved: u32,
    pub eaten: u32,
    pub old: u32,
    /// Guests that moved in for good.
    pub joined: u32,
    /// How often a dividing cell took over genes of another of its kind.
    pub mated: u32,
    pub nearest: Option<u32>,
    pub sea: Sea,
    /// All silica, and the part of it that is in no glass wall.
    pub silica: u32,
    pub dissolved_silica: u32,
    /// Parasites that live inside other cells.
    pub lodgers: u32,
}
/// What the sea and the air are like, in the order in which life.wgsl counts it behind `S_SEA`. Sums over all open patches.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug)]
pub struct Sea {
    pub co2: u32,
    pub nitrate: u32,
    pub methane: u32,
    pub rust: u32,
    pub chalk: u32,
    pub sulfide: u32,
    /// Dissolved iron, without rust and what cells hold.
    pub iron: u32,
    /// What fermenting leaves behind.
    pub broth: u32,
    /// 100 in each patch of the average sea.
    pub heat: u32,
    pub patches: u32,
    /// Patches so sour that it harms, and patches with hardly any oxygen.
    pub sour: u32,
    pub airless: u32,
    /// Warmth and number of the patches at the surface.
    pub top_heat: u32,
    pub top: u32,
    /// Nitrogen and methane in the air.
    pub air_nitrogen: u32,
    pub air_methane: u32,
}
impl Sea {
    /// All that the air holds, of which `air` is the carbon dioxide and the oxygen.
    pub fn all_air(&self, air: [u32; 2]) -> f32 {
        (air[0] as f32 + air[1] as f32 + self.air_nitrogen as f32 + self.air_methane as f32).max(1.0)
    }
    /// How much a patch holds on average, for the reports of `--soak`.
    pub fn words(&self, patches: f32, air: [u32; 2]) -> String {
        let n = self.patches.max(1) as f32;
        let each = |v: u32| v as f32 / n;
        format!(
            "In a patch of the sea: carbon dioxide {:.0}, nitrate {:.1}, methane {:.2}, rust {:.2}, chalk {:.1}, sulfide {:.1}, iron {:.1}, acids {:.1}, warmth {:.2}, at the top {:.2}. Sour: {:.1}%, without oxygen: {:.1}%. Air: carbon dioxide {:.1}, oxygen {:.1}, nitrogen {:.1}, methane {:.2}",
            each(self.co2), each(self.nitrate), each(self.methane), each(self.rust), each(self.chalk), each(self.sulfide), each(self.iron), each(self.broth), each(self.heat) / 100.0,
            self.top_heat as f32 / self.top.max(1) as f32 / 100.0, each(self.sour) * 100.0, each(self.airless) * 100.0, air[0] as f32 / patches, air[1] as f32 / patches, self.air_nitrogen as f32 / patches, self.air_methane as f32 / patches,
        )
    }
}

pub fn storage(binding: u32, read_only: bool, vis: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only }, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    }
}
pub fn uniform(vis: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding: 0, visibility: vis, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }
}
/// Pieces of the shaders that a test replaces, with what stands there instead. See `rules` in trials.rs.
pub static SWAPS: std::sync::RwLock<Vec<(&str, &str)>> = std::sync::RwLock::new(Vec::new());

pub fn shader(device: &wgpu::Device, label: &str, mut text: String) -> wgpu::ShaderModule {
    for (old, new) in SWAPS.read().expect("the swaps").iter() {
        text = text.replace(old, new);
    }
    device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(text.into()) })
}
pub fn bind(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, bufs: &[&wgpu::Buffer]) -> wgpu::BindGroup {
    let entries: Vec<_> = bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &entries })
}

/// Does this for each of them at the same time, on several cores, and keeps their order.
pub fn side_by_side<A: Copy + Send, B: Send>(all: &[A], one: impl Fn(A) -> B + Sync) -> Vec<B> {
    std::thread::scope(|s| {
        let one = &one;
        let running: Vec<_> = all.iter().map(|a| { let a = *a; s.spawn(move || one(a)) }).collect();
        running.into_iter().map(|r| r.join().expect("a part of the start")).collect()
    })
}

/// Finds the dedicated card. Laptops have two graphics chips, and the default can be the slow one.
pub async fn best_adapter(instance: &wgpu::Instance, backends: wgpu::Backends, surface: Option<&wgpu::Surface<'_>>) -> Option<wgpu::Adapter> {
    let mut list = instance.enumerate_adapters(backends).await;
    list.retain(|a| surface.is_none_or(|s| a.is_surface_supported(s)));
    list.sort_by_key(|a| match a.get_info().device_type {
        wgpu::DeviceType::DiscreteGpu => 0,
        wgpu::DeviceType::IntegratedGpu => 1,
        wgpu::DeviceType::VirtualGpu => 2,
        _ => 3,
    });
    list.into_iter().next()
}
pub async fn open_device(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue), String> {
    let limits = adapter.limits();
    if limits.max_storage_buffers_per_shader_stage < 15 {
        return Err(format!("{} cannot run this game.", adapter.get_info().name));
    }
    // Clocks on the card, for measuring.
    let mut required_features = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
    // Counting adds up in groups, see `sum_up` in life.wgsl.
    if !adapter.features().contains(wgpu::Features::SUBGROUP) {
        return Err(format!("{} cannot run this game.", adapter.get_info().name));
    }
    required_features |= wgpu::Features::SUBGROUP;
    adapter.request_device(&wgpu::DeviceDescriptor { required_limits: limits, required_features, ..Default::default() }).await.map_err(|e| e.to_string())
}

pub struct LifePipelines {
    layout: wgpu::BindGroupLayout,
    extent_layout: wgpu::BindGroupLayout,
    extent: wgpu::ComputePipeline,
    init: Vec<wgpu::ComputePipeline>,
    first: Vec<(&'static str, wgpu::ComputePipeline)>,
    second: Vec<(&'static str, wgpu::ComputePipeline)>,
    flow: Vec<(&'static str, wgpu::ComputePipeline)>,
    count: Vec<(&'static str, wgpu::ComputePipeline)>,
    god: Vec<(&'static str, wgpu::ComputePipeline)>,
}
impl LifePipelines {
    pub fn new(device: &wgpu::Device) -> Self {
        Self::with(device, include_str!("shaders/life.wgsl"))
    }
    /// The same, but every cell counts its carbon while it lives, and notes down when some is missing. With `often` it does so
    /// at every comment of `live`, otherwise only at the end, which changes less about how the card works through it.
    pub fn counting(device: &wgpu::Device, often: bool) -> Self {
        let life = include_str!("shaders/life.wgsl");
        let start = life.find("fn live(").expect("the part where cells live");
        let begin = "  c.lodgers = mix(c.lodgers, lodgers, min(0.1 * P.stride, 1.0));\n";
        let end = "  cells[id.x] = c;\n}\n";
        let mut text = life[..start].replace("fn give(at: u32, what: u32, n: i32) {", "fn give(at: u32, what: u32, n: i32) { drunk_[what] -= max(n, 0);").replace("  return got;\n}", "  drunk_[what] += got;\n  return got;\n}");
        let own = life[start..].replace("  atomicAdd(&meals[to], gift.x);", "  drunk_[SUGAR] -= gift.x; atomicAdd(&meals[to], gift.x);");
        let mut counts = false;
        for (n, line) in own.split_inclusive('\n').enumerate() {
            let line_number = life[..start].lines().count() + n + 1;
            if counts && own.split_inclusive('\n').skip(n).take(2).collect::<String>() == end {
                text += &format!("  count_up(&c, {line_number}u);\n  tell_slip(&c, id.x, got_c);\n");
                counts = false;
            } else if counts && often && line.starts_with("  // ") {
                text += &format!("  count_up(&c, {line_number}u);\n");
            }
            text += line;
            if line == begin {
                text += "  had_ = all_carbon(&c);\n";
                counts = true;
            }
        }
        assert!(!counts && text.contains("tell_slip(&c"), "life.wgsl changed, so it can't count");
        Self::with(device, &(text + include_str!("shaders/count.wgsl")))
    }
    fn with(device: &wgpu::Device, life: &str) -> Self {
        let cs = wgpu::ShaderStages::COMPUTE;
        // Many steps go to the card at once, each with its own numbers.
        let mut per_step = uniform(cs);
        per_step.ty = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: None };
        let entries: Vec<_> = std::iter::once(per_step).chain((1..=15).map(|i| storage(i, false, cs))).collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("life"), entries: &entries });
        // What all cells can only change together goes through atomics, which is slow. The two parts that take longest don't need
        // them for the water, so they see it in another way than the rest does.
        const BASE: &str = include_str!("shaders/base.wgsl");
        let life = shader(device, "life", format!("{COMMON}\n{BASE}\n{life}"));
        let water = shader(device, "water", format!("{COMMON}\n{BASE}\n{}", include_str!("shaders/water.wgsl")));
        let decide = shader(device, "decide", format!("{COMMON}\n{BASE}\n{}", include_str!("shaders/decide.wgsl")));
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let make = |entry: &'static str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pl),
                module: match entry {
                    "flow" => &water,
                    "decide" => &decide,
                    _ => &life,
                },
                entry_point: Some(entry),
                // Every cell fills its room in the memory that a group shares before it reads it.
                compilation_options: wgpu::PipelineCompilationOptions { zero_initialize_workgroup_memory: false, ..Default::default() },
                cache: None,
            })
        };
        // Each on a core of its own, because the driver takes long to translate them.
        let named = |n: &[&'static str]| side_by_side(n, |e| (e, make(e)));
        // How far the cells reach, see extent.wgsl. It writes the numbers that other passes are started with,
        // so it has a group of its own.
        let extent_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("extent"), entries: &[storage(0, true, cs), storage(1, false, cs)] });
        let extent_module = shader(device, "extent", include_str!("shaders/extent.wgsl").into());
        let extent_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&extent_layout)], immediate_size: 0 });
        let extent = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("extent"), layout: Some(&extent_pl), module: &extent_module, entry_point: Some("extent_of"), compilation_options: Default::default(), cache: None });
        let init = ["init_cells", "init_water", "shorten_all"];
        let first = ["grid_count", "sum1", "sum2", "scan2", "scan1", "scan0", "scatter", "contacts", "flow"];
        let second = ["decide", "swallow", "live", "swim", "divide", "die"];
        let count = ["stats_clear", "stats_cells", "stats_water"];
        let god = ["touch_cells", "add_cells", "pour", "add_room", "hand_out"];
        let mut all = named(&[&init[..], &first, &second, &["flow"], &count, &god].concat()).into_iter();
        let mut next = |n: usize| all.by_ref().take(n).collect::<Vec<_>>();
        Self {
            init: next(init.len()).into_iter().map(|p| p.1).collect(),
            first: next(first.len()),
            second: next(second.len()),
            flow: next(1),
            count: next(count.len()),
            god: next(god.len()),
            layout,
            extent_layout,
            extent,
        }
    }
}

/// How many numbers count.wgsl notes about a cell that lost carbon.
pub const SLIP: u64 = 80;

/// Where the air lies in the water buffer, in numbers of 4 bytes: behind both sides, where a binding may begin. The same as
/// `air_start` in common.wgsl.
fn air_at(patches: u64) -> u64 {
    (patches * CHANNELS * 2).next_multiple_of(64)
}
/// Which sides of the water change when it flows: the upper water always does, and the deep only when it is awake. See
/// `asleep` in water.wgsl.
fn turned(tick: u32) -> u32 {
    if tick >> 1 & 3 == 0 { 3 } else { 1 }
}

/// Parts of a step that share their settings.
#[derive(Clone, Copy)]
struct Work<'a> {
    /// Where the settings are.
    slot: u32,
    /// The sides of the water that change in it, see `turned`.
    turned: u32,
    parts: &'a [(&'static str, wgpu::ComputePipeline)],
}

impl<'a> Work<'a> {
    /// Each part by itself.
    fn single(self) -> impl Iterator<Item = Work<'a>> {
        self.parts.iter().map(move |one| Work { parts: std::slice::from_ref(one), ..self })
    }
}

/// A buffer copied back to the processor without making the picture wait.
pub struct Readback {
    pub buf: wgpu::Buffer,
    rx: Option<mpsc::Receiver<bool>>,
    pub tag: u32,
    /// How much of it is asked for.
    part: u64,
}
impl Readback {
    pub fn new(device: &wgpu::Device, size: u64) -> Self {
        let buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("readback"), size, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Self { buf, rx: None, tag: 0, part: size }
    }
    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }
    pub fn start(&mut self, tag: u32) {
        self.start_part(tag, self.buf.size());
    }
    /// The same for only so many bytes from the beginning.
    pub fn start_part(&mut self, tag: u32, part: u64) {
        self.part = part;
        let (tx, rx) = mpsc::channel();
        self.buf.slice(..part).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r.is_ok());
        });
        self.rx = Some(rx);
        self.tag = tag;
    }
    pub fn finish(&mut self) -> Option<Vec<u8>> {
        let ok = self.rx.as_ref()?.try_recv().ok()?;
        self.rx = None;
        if !ok {
            return None;
        }
        let out = self.buf.slice(..self.part).get_mapped_range().ok().map(|v| v[..].to_vec());
        self.buf.unmap();
        out
    }
}

/// Everything there is to know about one cell.
#[derive(Clone, Debug)]
pub struct Closeup {
    pub slot: u32,
    pub cell: Cell,
    pub genes: Genes,
    /// Its 16 senses, then its 16 decisions.
    pub signals: Vec<f32>,
    /// From which signal, to which one, and how strongly, with what the cell has learned.
    pub links: Vec<(usize, usize, f32)>,
    /// The links it was born with, as the card holds them, without what it has learned.
    pub brain: Vec<u32>,
    /// What is in the patch of water where it was looked for, for each channel.
    pub water: [i32; CHANNELS as usize],
}
/// Where to find sodium, potassium, oxygen and carbon dioxide in `Closeup::water`.
pub const SALTS_IN_WATER: [usize; 4] = [7, 8, 1, 0];
/// Turns amounts in a patch of water into concentrations.
pub const PATCH_VOLUME: f32 = 600.0;

/// The parts at the beginning of a saved world that have one row for each slot: how many bytes, and how many of
/// them make a row. It only helps to pack the world better, so a wrong guess does no harm.
pub fn rows(version: u32, scale: u32, raw: usize, known: Option<u32>) -> Vec<(usize, usize)> {
    let cell = if version > 11 { size_of::<Cell>() } else if version > 9 { CELL_11 } else { CELL_9 }
        - match version {
            5.. => 0,
            3 | 4 => NEW_IN_5,
            2 => NEW_IN_5 + NEW_IN_3,
            _ => NEW_IN_5 + NEW_IN_3 + NEWER_CELL,
        };
    let signals = match version {
        10.. => SIGNALS,
        9 => SIGNALS_9,
        3..=8 => SIGNALS_7,
        _ => OLDER_SIGNALS,
    } * 4;
    // Until version 3 a world had fewer slots, and then what is behind them is far too large for the sea.
    let row = cell + signals + LINKS * 8 + 4;
    let sea = |n: u32| raw.checked_sub(n as usize * row).map_or(usize::MAX, |rest| rest.abs_diff(scale as usize * 200));
    let n = if let Some(n) = known { n } else if version > 3 || sea(slots(scale)) <= sea(older_slots(scale)) { slots(scale) } else { older_slots(scale) } as usize;
    [cell, signals, LINKS * 8].map(|wide| (n * wide, wide)).to_vec()
}

/// A copy of a living world on its way from the graphics card.
pub struct Export {
    buf: wgpu::Buffer,
    rx: mpsc::Receiver<bool>,
    capacity: usize,
    base: Arc<Vec<u32>>,
}
impl Export {
    /// Waits for the copy. The game must keep polling the card meanwhile, so call this on another thread.
    pub fn read(self) -> Option<Vec<u8>> {
        if !self.rx.recv().ok()? {
            return None;
        }
        let mut raw = self.buf.slice(..).get_mapped_range().ok()?[..].to_vec();
        self.buf.unmap();
        // Empty slots hold leftovers of dead cells. Cleared, they take almost no room on disk.
        let (cell, signals, links) = (size_of::<Cell>(), SIGNALS * 4, LINKS * 8);
        for i in 0..self.capacity {
            let alive = i * cell + offset_of!(Cell, alive);
            if raw[alive..alive + 4] == [0; 4] {
                raw[i * cell..][..cell].fill(0);
                raw[self.capacity * cell + i * signals..][..signals].fill(0);
                raw[self.capacity * (cell + signals) + i * links..][..links].fill(0);
            }
        }
        raw.extend_from_slice(bytemuck::cast_slice(&self.base));
        Some(raw)
    }
}

/// Puts more empty slots behind the cells of a world saved in version 3.
fn add_slots(raw: &[u8], had: usize, now: usize) -> Vec<u8> {
    let more = now - had;
    let mut out = Vec::with_capacity(raw.len() / had * now);
    let mut rest = raw;
    for size in [CELL_9 - NEW_IN_5, SIGNALS_7 * 4, LINKS * 8] {
        let (part, after) = rest.split_at(had * size);
        out.extend_from_slice(part);
        out.resize(out.len() + more * size, 0);
        rest = after;
    }
    // The water, then the stack of empty slots. New ones go to its bottom, to be used last.
    let genes = (TABLE + had) * GENES_3;
    let (water, after) = rest.split_at(rest.len() - genes - 32 - (had + 1) * 4);
    out.extend_from_slice(water);
    let (stack, after) = after.split_at((had + 1) * 4);
    let free = i32::from_le_bytes(stack[..4].try_into().unwrap());
    out.extend((free.max(0) + more as i32).to_le_bytes());
    out.extend((had..now).rev().flat_map(|n| (n as i32).to_le_bytes()));
    out.extend_from_slice(&stack[4..]);
    out.extend_from_slice(after);
    out.resize(out.len() + more * GENES_3, 0);
    out
}

/// Hands the buffers of a world to the card, in the order of base.wgsl.
fn tie(device: &wgpu::Device, p: &LifePipelines, params: &wgpu::Buffer, bufs: [&wgpu::Buffer; 14], patches: u64) -> wgpu::BindGroup {
    let part = |buffer, offset, size| wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer, offset, size: wgpu::BufferSize::new(size) });
    let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: part(params, 0, size_of::<Params>() as u64) }];
    entries.extend(bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32 + 1, resource: b.as_entire_binding() }));
    entries.push(wgpu::BindGroupEntry { binding: 15, resource: part(bufs[7], air_at(patches) * 4, AIR) });
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("life"), layout: &p.layout, entries: &entries })
}

/// Tells the card how many slots a step has to look at, as extent.wgsl lays it out.
fn set_reach(queue: &wgpu::Queue, reach: &wgpu::Buffer, high: u32, capacity: u32) {
    queue.write_buffer(reach, 0, bytemuck::cast_slice(&[high.div_ceil(64), 1, 1, high.div_ceil(256), 1, 1, high, capacity]));
}

/// The most slots a saved world has had in use. Slots that never were still lie at the bottom of the stack of
/// empty ones, the highest first.
fn high_of(stack: &[u8]) -> u32 {
    let n: Vec<i32> = bytemuck::pod_collect_to_vec(stack);
    let capacity = n.len() - 1;
    let untouched = (0..n[0].clamp(0, capacity as i32) as usize).take_while(|k| n[1 + k] == (capacity - 1 - k) as i32).count();
    (capacity - untouched) as u32
}

/// Genes as version 7 kept them.
fn narrow(genes: &[Genes]) -> Vec<u8> {
    genes.iter().flat_map(|g| &bytemuck::bytes_of(g)[..GENES_7]).copied().collect()
}
/// Puts the same bytes behind every `size` bytes, for things that have grown since they were saved.
pub fn widen(raw: &[u8], size: usize, more: &[u8]) -> Vec<u8> {
    raw.chunks_exact(size).flat_map(|c| [c, more].concat()).collect()
}

pub struct World {
    pub recipe: Recipe,
    params: Params,
    params_buf: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// How many slots a step has to look at, and the group that finds it out. See extent.wgsl.
    pub(crate) reach: wgpu::Buffer,
    reach_group: wgpu::BindGroup,
    extent: wgpu::ComputePipeline,
    pub cells: wgpu::Buffer,
    /// How many cells sit in each square. Zero everywhere between two steps.
    pub counts: wgpu::Buffer,
    pub water: wgpu::Buffer,
    pub species: wgpu::Buffer,
    /// Where the first cell of a world of one cell begins, from 0 to 1.
    pub cradle: [f32; 2],
    pub ground: wgpu::Buffer,
    /// The ground as the player has shaped it, see map.rs.
    pub land: Vec<u32>,
    /// How many times wider and deeper than a small sea it is.
    pub side: f32,
    /// Which of the six areas this sea has.
    pub has: [bool; 6],
    /// The landmarks of this sea, and where they lie.
    pub places: Vec<(usize, [f32; 2])>,
    /// What changes by itself, see nature.rs: when it does, the ground without it, and where.
    pub nature: Nature,
    pub(crate) base: Arc<Vec<u32>>,
    pub sites: Arc<Sites>,
    pub weather: Weather,
    /// What drifts on the sea, as it was in the last step: which one it is, and where.
    drifts: Vec<(u32, f32)>,
    /// How many patches of chalk the cells had dug into when the stats were last read.
    dug: u32,
    /// How much harsh light the air would let through with a strong magnetic field.
    ozone: f32,
    /// How much light the clouds over living algae keep away, from 0 to 1.
    clouds: f32,
    /// How the changing parts lie in `land`, and the next ones, which are worked out beside the game.
    pub(crate) state: Option<State>,
    pub(crate) fresh: Option<JoinHandle<Fresh>>,
    laid: (f64, Instant),
    /// Up to which age the events are in the history.
    told: f64,
    /// Where each area lies, from 0 to 1 across and down.
    pub spots: [Option<[f32; 2]>; 6],
    /// Which areas each field of the census lies in, see map.rs.
    pub fields: [u8; 96],
    pub signals: wgpu::Buffer,
    links: wgpu::Buffer,
    /// Used once for the first cells, and after that as the tray for what the player does.
    founder_links: wgpu::Buffer,
    /// What only the steps need. Kept to move them when the world grows.
    push: wgpu::Buffer,
    starts: wgpu::Buffer,
    meals: wgpu::Buffer,
    /// Which species came from which, as the card knows it: `FIRST_CHILD` and the next one of each row.
    kin: Vec<[u32; 2]>,
    /// The card has no memory left for more cells.
    cramped: bool,
    free: wgpu::Buffer,
    stats: wgpu::Buffer,
    stats_back: Readback,
    cell_back: Readback,
    pub size: [f32; 2],
    pub bytes: u64,
    halfway: bool,
    age: f64,
    pub tree: Tree,
    /// What is remembered about its species and its watched cells.
    pub tale: Tale,
    /// The mark of the viruses that the player brings in.
    pub strain: f32,
    /// The age at which food came into the whole sea last, see `feed`.
    pub(crate) fed: f64,
    /// Weather that a test holds on to.
    pub force: Option<fn(&mut Weather)>,
}

impl Stats {
    /// How many cells of this species rest in cysts.
    pub fn cysts_of(&self, l: &Line) -> u32 {
        self.cysts.get(l.slot as usize).copied().unwrap_or(0).min(l.now)
    }
    /// The same for plants, grazers, hunters and simple cells, going by what their species is.
    pub fn cysts_by_kind(&self, tree: &Tree) -> [u32; 4] {
        let mut sums = [0; 4];
        for l in tree.lines.iter().filter(|l| l.now > 0) {
            sums[l.genes.kind as usize % 4] += self.cysts_of(l);
        }
        sums
    }
    /// Everything that can never change: carbon, nitrogen, phosphorus, sodium, potassium, the two gases together, iron and silica.
    pub fn matter(&self) -> [u32; 8] {
        [self.carbon, self.nitrogen, self.phosphorus, self.sodium, self.potassium, self.gases, self.iron, self.silica]
    }
}

impl World {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, recipe: Recipe) -> Self {
        Self::with(device, queue, p, recipe, crate::species::founders(recipe.seed, recipe.start))
    }
    /// The same with other first cells.
    pub fn with(device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, recipe: Recipe, founders: Vec<crate::species::Founder>) -> Self {
        Self::with_slots(device, queue, p, recipe, founders, slots(recipe.scale))
    }
    fn with_slots(device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, recipe: Recipe, founders: Vec<crate::species::Founder>, capacity: u32) -> Self {
        let Recipe { scale, one_cell, start, map: plan, seed, balance, mutation } = recipe;
        let [water_w, water_h] = sea_size(scale, &plan);
        let side = if plan.classic { 1.0 } else { plan.size.side() };
        let size = [water_w as f32 * 2.0, water_h as f32 * 2.0];
        let grid = size.map(|s| (s / 3.2) as u32);
        let squares = (grid[0] * grid[1]) as u64;
        let l1 = squares.div_ceil(256);
        let l2 = l1.div_ceil(256);
        let (n, w) = (capacity as u64, (water_w * water_h) as u64);
        let mut bytes = 0;
        let mut buf = |label: &str, size: u64, extra: wgpu::BufferUsages| {
            bytes += size;
            let usage = extra | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST;
            device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false })
        };
        let st = wgpu::BufferUsages::STORAGE;
        let params_buf = buf("params", SLOT * BATCH as u64 * 2 * SLOTS as u64, wgpu::BufferUsages::UNIFORM);
        let cells = buf("cells", n * size_of::<Cell>() as u64, st);
        let push = buf("contacts", n * 48, st);
        let counts = buf("grid counts", squares * 4, st);
        let starts = buf("grid starts", (squares + 1 + l1 + l2) * 4, st);
        let sorted = buf("sorted", n * 32, st);
        let signals = buf("signals", n * SIGNALS as u64 * 4, st);
        // The links, then a short copy of each, see `short` in life.wgsl.
        let links = buf("links", n * LINKS as u64 * 12, st);
        let water = buf("water", air_at(w) * 4 + AIR, st);
        let meals = buf("meals", n * 32, st);
        let free = buf("free slots", (n + 1) * 4, st);
        let stats = buf("stats", stats_for(capacity) * 4, st);
        let map = crate::map::generate(water_w, water_h, seed, &plan);
        let sun = plan.planet.traits().sun;
        let dim = sun < DIM;
        let cradle = cradle(&map.ground, water_w as usize, dim, sun);
        let home = if one_cell { cradle } else { home(&map.ground, water_w as usize, scale as usize, plan.size.deep().filter(|_| !plan.classic)) };
        let mut founders = founders;
        if let Some(n) = founders.iter().position(|f| f.genes.skin_vent > 0.2).filter(|_| one_cell && dim) { founders.swap(0, n); }
        let ground = buf("ground", w * 8, st);
        queue.write_buffer(&ground, 0, bytemuck::cast_slice(&map.ground));
        queue.write_buffer(&ground, w * 4, bytemuck::cast_slice(&crate::nature::notes(&map.ground, &map.base, &map.sites, water_w as usize)));
        // Most of the air is nitrogen, as on Earth. The sea holds five thirds as much oxygen as the air above
        // it, and fifty times as much carbon dioxide, so blooms and rot change what everyone breathes. Before there are plants,
        // there is hardly any oxygen.
        let (co2, o2) = if start == Start::Early { (10.0, 24.0) } else { (FRESH_CO2, FRESH_AIR) };
        let t = plan.planet.traits();
        let air = [co2 * t.air[0].sqrt(), o2 * t.air[1], NITROGEN_AIR, 100.0 * t.air[2]].map(|n| (n * w as f32) as i32);
        queue.write_buffer(&water, air_at(w) * 4, bytemuck::cast_slice(&air));
        let genes: Vec<Genes> = founders.iter().map(|f| f.genes).collect();
        // The table of species, then the genes of each cell, then the rest of the table.
        let species = buf("species", (kinds_for(capacity) + n) * size_of::<Genes>() as u64, st);
        queue.write_buffer(&species, 0, bytemuck::cast_slice(&genes));
        let lines = founders.iter().enumerate().map(|(n, f)| Line::new(&f.name, f.genes, NONE, n as u32, 0.0)).collect();
        let wiring: Vec<[u32; 2]> = founders.iter().flat_map(|f| f.links.iter().copied()).collect();
        let founder_links = buf("founder links", (wiring.len().max(TRAY_HEAD + LINKS) * 8) as u64, st);
        queue.write_buffer(&founder_links, 0, bytemuck::cast_slice(&wiring));
        let group = tie(device, p, &params_buf, [&cells, &push, &counts, &starts, &sorted, &signals, &links, &water, &meals, &free, &stats, &species, &founder_links, &ground], w);
        let reach = device.create_buffer(&wgpu::BufferDescriptor { label: Some("reach"), size: 32, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
        let reach_group = bind(device, &p.extent_layout, &[&free, &reach]);
        let founded = if one_cell { 1 } else { scale * 2 / 5 };
        set_reach(queue, &reach, founded, capacity);
        let sky = Sky::at(0.0);
        let params = Params {
            capacity,
            grid_w: grid[0],
            grid_h: grid[1],
            water_w,
            water_h,
            water_side: 0,
            tick: 0,
            time: 0.0,
            world: size,
            pick: [-1e6; 2],
            founders: founded,
            species: founders.len() as u32,
            seed,
            drift: DRIFT,
            balance,
            dt: (1.0 / STEPS_PER_SECOND) as f32,
            stride: 1.0,
            hop: 1,
            leak: 0.125,
            mutation,
            day: sky.day,
            season: sky.season,
            sink: SINK,
            storm: 0.0,
            tide: 0.0,
            uv: 1.0,
            green: 1.0,
            wind: 0.0,
            wind_at: 0.0,
            reactor: 0.0,
            magnet: 1.0,
            slide: [0.0, 0.0, 0.0, 1.0],
            fall: [0.0, 0.0, 1.0, 0.0],
            giant: [0.0; 4],
            river: [0.0; 4],
            climes: climes(&map.sites, plan, seed, [water_w, water_h]),
            zones: [[0.0; 4]; ZONES],
            // While the water is filled, these say what the planet puts into it. From the first step on they are places in the sea.
            brews: { let mut b = [[0.0; 4]; ZONES]; (b[0][1..4].copy_from_slice(&t.water[..3]), b[1][1..4].copy_from_slice(&t.water[3..])); b },
            sky: [0.0; 4],
            deep: [plan.size.deep().filter(|_| !plan.classic).map_or(4 * water_h, |d| (d * water_h as f32) as u32), side.to_bits(), home[0].to_bits(), home[1].to_bits()],
            floats: [[0.0; 4]; FLOATS],
            more: [0.0, 0.0, 1.0, 1.0],
        };
        queue.write_buffer(&params_buf, 0, bytemuck::bytes_of(&params));
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_bind_group(0, &group, &[0]);
            pass.set_pipeline(&p.init[0]);
            pass.dispatch_workgroups(capacity.div_ceil(64), 1, 1);
            pass.set_pipeline(&p.init[1]);
            pass.dispatch_workgroups((water_w * water_h).div_ceil(256), 1, 1);
            pass.set_pipeline(&p.init[2]);
            pass.dispatch_workgroups(capacity.div_ceil(64), 1, 1);
        }
        queue.submit([enc.finish()]);
        let mut world = Self {
            stats_back: Readback::new(device, stats_for(capacity) * 4),
            cell_back: Readback::new(device, size_of::<Cell>() as u64 + SIGNALS as u64 * 4 + size_of::<Genes>() as u64 + LINKS as u64 * 8 + CHANNELS * 4),
            params,
            params_buf,
            group,
            reach,
            reach_group,
            extent: p.extent.clone(),
            cells,
            push,
            starts,
            meals,
            kin: Vec::new(),
            cramped: false,
            counts,
            water,
            species,
            ground,
            spots: crate::map::Map::spots(&map.ground, water_w),
            fields: crate::map::fields(&map.ground, water_w),
            cradle,
            land: map.ground,
            side,
            has: map.has,
            places: map.places,
            nature: Nature::new(seed, &plan),
            base: Arc::new(map.base),
            sites: Arc::new(map.sites),
            weather: Weather::default(),
            drifts: Vec::new(),
            dug: 0,
            ozone: 1.0,
            clouds: 0.0,
            state: None,
            fresh: None,
            laid: (0.0, Instant::now()),
            told: 0.0,
            signals,
            links,
            founder_links,
            free,
            stats,
            size,
            recipe,
            bytes,
            halfway: false,
            age: 0.0,
            tree: Tree::new(lines, Vec::new()),
            tale: Tale::default(),
            strain: 0.5,
            fed: 0.0,
            force: None,
        };
        world.breathe([air[0], air[1], air[3]].map(|n| n as u32));
        world
    }

    /// The slot of the species that fits these genes. A new one goes into the tree of life and to the card.
    pub(crate) fn settle(&mut self, queue: &wgpu::Queue, genes: &Genes, parent: Option<usize>) -> Option<u32> {
        let (slot, new) = self.tree.settle(self.age, genes, parent, self.room_for_kinds())?;
        if let Some(g) = new {
            self.write_kind(queue, slot, &g);
            self.relate(queue);
        }
        Some(slot)
    }
    /// Carries out what god.rs has laid out in the tray.
    pub(crate) fn run_act(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, tray: &[[u32; 2]], new: bool) {
        self.run_tray(device, queue, p, tray, new as usize);
    }
    /// Changes what the water holds, see shape.rs.
    pub(crate) fn pour(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, tray: &[[u32; 2]]) {
        self.run_tray(device, queue, p, tray, 2);
    }
    fn run_tray(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, tray: &[[u32; 2]], pass: usize) {
        // Between two halves of a step, swallowed matter may be on its way.
        if self.halfway {
            self.half_step(device, queue, p);
        }
        queue.write_buffer(&self.founder_links, 0, bytemuck::cast_slice(tray));
        self.put(queue, 0);
        let mut enc = device.create_command_encoder(&Default::default());
        self.passes(&mut enc.begin_compute_pass(&Default::default()), Work { slot: 0, turned: 0, parts: std::slice::from_ref(&p.god[pass]) });
        queue.submit([enc.finish()]);
    }

    /// Gives cells the genes of their species, for cells that were put into the world by hand.
    pub fn give_genes(&self, queue: &wgpu::Queue, cells: &[Cell]) {
        let genes: Vec<Genes> = cells.iter().map(|c| self.tree.lines[c.species as usize].genes).collect();
        queue.write_buffer(&self.species, (TABLE * size_of::<Genes>()) as u64, bytemuck::cast_slice(&genes));
    }

    #[cfg(test)]
    pub fn water_cells(&self) -> usize {
        (self.params.water_w * self.params.water_h) as usize
    }
    /// How many species can live at once.
    pub fn room_for_kinds(&self) -> usize {
        kinds_for(self.params.capacity) as usize
    }
    /// Puts a species into the table on the card.
    fn write_kind(&self, queue: &wgpu::Queue, slot: u32, genes: &Genes) {
        let at = slot as u64 + if (slot as usize) < TABLE { 0 } else { self.params.capacity as u64 };
        queue.write_buffer(&self.species, at * size_of::<Genes>() as u64, bytemuck::bytes_of(genes));
    }
    /// Tells the card which species came from which, so that it finds the relatives of a newborn quickly.
    fn relate(&mut self, queue: &wgpu::Queue) {
        let mut kin = vec![[0u32; 2]; (self.tree.high() as usize).max(self.kin.len())];
        for l in self.tree.lines.iter().filter(|l| l.slot != NONE && l.genes.home >= 0.0) {
            let Some(first) = kin.get(l.genes.home as usize).map(|k| k[0]) else { continue };
            kin[l.slot as usize][1] = first;
            kin[l.genes.home as usize][0] = l.slot + 1;
        }
        self.kin.resize(kin.len(), [0; 2]);
        for (n, new) in kin.iter().enumerate().filter(|(n, new)| self.kin[*n] != **new) {
            queue.write_buffer(&self.stats, ((S_ROWS + n * ROW + FIRST_CHILD) * 4) as u64, bytemuck::bytes_of(new));
        }
        self.kin = kin;
    }
    /// Whether so many living cells need more memory soon.
    pub fn crowded(&self, alive: u32) -> bool {
        !self.cramped && self.params.capacity < MAX_CELLS && alive > self.params.capacity / 4 * 3
    }
    /// Moves the world to twice as much memory, without changing anything in it. Everything that looks at its buffers has to be
    /// made anew afterwards. False if the card has no memory left. Call it when no count is on its way.
    pub fn grow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines) -> bool {
        if self.stats_back.busy() {
            return false;
        }
        if self.halfway {
            self.half_step(device, queue, p);
        }
        let had = self.params.capacity;
        let now = if had > MAX_CELLS / 3 { MAX_CELLS } else { had * 2 };
        let (n, more) = (had as u64, (now - had) as u64);
        let genes = size_of::<Genes>() as u64;
        let front = (TABLE as u64 + n) * genes;
        let links = LINKS as u64 * 8;
        // For each buffer: its size, and which pieces move where.
        let cell = size_of::<Cell>() as u64;
        let signal = SIGNALS as u64 * 4;
        let plan: [(&wgpu::Buffer, &str, u64, Vec<[u64; 3]>); 8] = [
            (&self.cells, "cells", cell, vec![[0, 0, n * cell]]),
            (&self.push, "contacts", 48, vec![[0, 0, n * 48]]),
            (&self.signals, "signals", signal, vec![[0, 0, n * signal]]),
            (&self.links, "links", links / 2 * 3, vec![[0, 0, n * links], [n * links, (n + more) * links, n * links / 2]]),
            (&self.meals, "meals", 32, vec![[0, 0, n * 32]]),
            // New slots go to the bottom of the stack, to be used last.
            (&self.free, "free slots", 4, vec![[0, 0, 4], [4, 4 + more * 4, n * 4]]),
            (&self.species, "species", genes, vec![[0, 0, front], [front, front + more * genes, self.species.size() - front]]),
            (&self.stats, "stats", 0, vec![[0, 0, self.stats.size()]]),
        ];
        let usage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST;
        let make = |label: &str, size: u64| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false });
        let limits = device.limits();
        let most = plan.iter().map(|(old, _, each, _)| old.size() + more * each).max().unwrap_or(0) + MOST_KINDS as u64 * genes;
        if most > limits.max_buffer_size.min(limits.max_storage_buffer_binding_size as u64) {
            self.cramped = true;
            return false;
        }
        let scope = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let new = plan.each_ref().map(|(old, label, each, _)| {
            let kinds = kinds_for(now) - kinds_for(had);
            make(label, old.size() + more * each + match *label { "species" => kinds * genes, "stats" => kinds * ROW as u64 * 4, _ => 0 })
        });
        let sorted = make("sorted", now as u64 * 32);
        if pollster::block_on(scope.pop()).is_some() {
            self.cramped = true;
            return false;
        }
        let slots: Vec<i32> = (had..now).rev().map(|n| n as i32).collect();
        queue.write_buffer(&new[5], 4, bytemuck::cast_slice(&slots));
        let mut enc = device.create_command_encoder(&Default::default());
        for ((old, _, _, pieces), new) in plan.iter().zip(&new) {
            for [from, to, size] in pieces.iter().filter(|p| p[2] > 0) {
                enc.copy_buffer_to_buffer(old, *from, new, *to, *size);
            }
        }
        self.bytes += new.iter().map(|b| b.size()).sum::<u64>() - plan.iter().map(|p| p.0.size()).sum::<u64>() + more * 32;
        drop(plan);
        [self.cells, self.push, self.signals, self.links, self.meals, self.free, self.species, self.stats] = new;
        self.params.capacity = now;
        let patches = (self.params.water_w * self.params.water_h) as u64;
        self.group = tie(device, p, &self.params_buf, [&self.cells, &self.push, &self.counts, &self.starts, &sorted, &self.signals, &self.links, &self.water, &self.meals, &self.free, &self.stats, &self.species, &self.founder_links, &self.ground], patches);
        self.reach_group = bind(device, &p.extent_layout, &[&self.free, &self.reach]);
        self.stats_back = Readback::new(device, stats_for(now) * 4);
        queue.write_buffer(&self.reach, 28, bytemuck::bytes_of(&now));
        self.params.pick = [more as f32, 0.0];
        self.put(queue, 0);
        self.params.pick = [-1e6; 2];
        self.passes(&mut enc.begin_compute_pass(&Default::default()), Work { slot: 0, turned: 0, parts: &p.god[3..4] });
        queue.submit([enc.finish()]);
        true
    }
    pub fn capacity(&self) -> u32 {
        self.params.capacity
    }
    pub fn water_size(&self) -> [u32; 2] {
        [self.params.water_w, self.params.water_h]
    }
    /// Where the water of a patch lies now, counted in patches.
    pub fn water_at(&self, patch: u32) -> u64 {
        let side = self.params.water_side >> (patch / self.params.water_w >= self.params.deep[0]) as u32 & 1;
        (side * self.params.water_w * self.params.water_h + patch) as u64
    }
    /// The same in one number for other shaders, see `water_start` in common.wgsl.
    pub fn water_code(&self) -> u32 {
        self.params.deep[0] << 2 | self.params.water_side & 3
    }
    /// The event of happen.rs that goes on now.
    pub fn going_on(&self) -> Option<(usize, u32)> {
        self.weather.on.checked_sub(1).map(|i| (i as usize, self.weather.on))
    }
    /// Seconds that have passed inside the world.
    pub fn age(&self) -> f64 {
        self.age
    }

    /// Finds out how bright and warm it is now.
    fn look_up(&mut self) {
        self.weather = self.nature.weather(&self.sites, self.age);
        if let Some(change) = self.force {
            change(&mut self.weather);
        }
        let sky = crate::nature::sky(self.age, &self.weather);
        (self.params.day, self.params.season) = (sky.day * (1.0 - self.clouds), sky.season);
        (self.params.storm, self.params.tide, self.params.wind, self.params.wind_at) = (self.weather.storm, self.weather.tide, self.weather.wind, self.weather.wind_at);
        let a = self.weather;
        let [wide, high] = self.size;
        (self.params.reactor, self.params.magnet) = (a.reactor, a.magnet);
        // The magnetic field keeps the wind of the sun away. While its poles change places, more of that reaches the sea.
        let bare = 1.0 - a.magnet;
        let rules = &self.tale.rules;
        self.params.uv = rules.harsh * self.ozone * (1.0 + 1.5 * bare) * (1.0 + 9.0 * a.flare) * a.planet.traits().uv;
        self.params.mutation = (self.mutation() * (1.0 + 1.5 * bare) * (1.0 + 4.0 * a.flare) * a.planet.traits().rays).min(1.0);
        [self.params.zones, self.params.brews] = crate::happen::laid(&a.zones, self.size);
        self.params.sky = [a.comet, a.quake, a.storm * a.storm, a.planet.traits().water[3]];
        self.params.more = [(1.0 + a.dry) * rules.salt - 1.0, a.flare, rules.virus, rules.life];
        let b = self.recipe.balance;
        self.params.balance = [b[0] * rules.hunger, b[1] * rules.hunger, b[2] * rules.luck, b[3] * rules.luck, b[4], b[5], b[6], b[7]];
        self.params.slide = [a.slide_at[0] * 2.0, a.slide_at[1] * 2.0, 20.0 * a.slide, (high * 0.15).clamp(8.0, 100.0)];
        let since = a.meteor - crate::nature::FALL as f32;
        let hot = if a.meteor >= 0.0 && since > 0.0 { (1.0 - since / 30.0).max(0.0) } else { 0.0 };
        self.params.giant = [a.giant[0] * 2.0, a.giant[1] * 2.0, a.giant[2], a.giant[3]];
        self.params.river = river(&self.sites, &a, high);
        self.params.fall = [a.meteor_at * wide, hot, (wide * 0.05).max(12.0), Nature::ash(&a)];
        let now = self.nature.drifting(&self.sites, self.params.water_w as usize, self.age);
        self.params.floats = [[0.0; 4]; FLOATS];
        for (to, (id, [x, half, deep])) in self.params.floats.iter_mut().zip(&now) {
            // It carries cells only as far as it moved since the last step.
            let from = self.drifts.iter().find(|d| d.0 == *id).map_or(*x, |d| d.1);
            *to = [x * 2.0, half * 2.0, deep * 2.0, (x - from) * 2.0];
        }
        self.drifts = now.into_iter().map(|(id, at)| (id, at[0])).collect();
    }

    /// What the air does to the sea: with oxygen comes ozone, which keeps harsh light out, and carbon dioxide and methane keep
    /// the warmth in. Twice as much of them adds about two degrees.
    fn breathe(&mut self, [co2, oxygen, methane]: [u32; 3]) {
        let n = (self.params.water_w * self.params.water_h) as f32;
        self.ozone = (2.4 - 1.4 * (oxygen as f32 / (FRESH_AIR * n)).sqrt()).clamp(0.8, 2.2);
        self.params.green = (1.0 + 0.045 * ((co2 as f32 + 0.5 * methane as f32) / (FRESH_CO2 * n)).max(0.05).log2()).clamp(0.9, 1.1);
        // White ice throws the sunlight back, so ice brings more ice.
        let wide = self.params.water_w as usize;
        let top = &self.land[..wide.min(self.land.len())];
        let ice = top.iter().filter(|g| *g & crate::map::ROCK != 0 && (*g >> 24 & 7) as usize == crate::map::ICE).count() as f32 / wide.max(1) as f32;
        self.params.green *= 1.0 - 0.08 * ice;
    }

    /// The weather, the air and the ground in numbers, for the charts.
    pub fn outside(&self) -> [(&'static str, f64); 7] {
        let [w, _] = self.water_size().map(|n| n as usize);
        let share = |of: &[u32], f: &dyn Fn(u32) -> bool| of.iter().filter(|g| f(**g)).count() as f64 / of.len().max(1) as f64;
        let ice = |g: u32| g & crate::map::ROCK != 0 && (g >> 24 & 7) as usize == crate::map::ICE;
        [
            ("weather.wind", self.weather.wind as f64),
            ("weather.storm", self.weather.storm as f64),
            ("weather.day", self.params.day as f64),
            ("weather.uv", self.params.uv as f64),
            // In tenths, and never a zero with a minus.
            ("weather.green", (200.0 * (self.params.green as f64 - 1.0)).round() / 10.0 + 0.0),
            ("world.ice", share(&self.land[..w.min(self.land.len())], &ice)),
            ("world.vents", share(&self.land, &|g| g & crate::map::ROCK == 0 && g >> 16 & 255 > 12)),
        ]
    }

    /// Opens the chalk that cells have dug into since the last time: first to pores, then to water. And where many shells
    /// lie, a reef grows.
    fn dig(&mut self, ring: &[u32]) {
        let new = ring[0].wrapping_sub(self.dug).min(DUG as u32);
        self.dug = ring[0];
        let w = self.params.water_w as usize;
        if new == 0 || self.base.is_empty() || self.recipe.map.wild == Wild::Off {
            return;
        }
        let base = Arc::make_mut(&mut self.base);
        for n in ring[0].wrapping_sub(new)..ring[0] {
            let note = ring[1 + n as usize % DUG];
            let i = (note & 0x3fff_ffff) as usize;
            if note >> 30 & 1 == 1 {
                // Shells have piled up until they are rock. It never reaches the surface.
                if i >= 4 * w && i < base.len() && base[i] & (crate::map::ROCK | 1) == 0 {
                    base[i] = base[i] & !(crate::map::KIND_A | crate::map::KIND_B) | crate::map::ROCK | crate::nature::BUILT;
                    self.state = None;
                }
                continue;
            }
            // The seabed itself stays, and what the player built.
            if i + 2 * w >= base.len() || base[i] & crate::map::ROCK == 0 || base[i] & 1 != 0 {
                continue;
            }
            base[i] &= !(crate::map::KIND_A | crate::map::KIND_B);
            if note >> 31 == 0 {
                base[i] |= crate::map::KIND_A;
            } else {
                base[i] &= !(crate::map::ROCK | crate::nature::BUILT);
            }
            // The ground is laid out anew the next time.
            self.state = None;
        }
    }

    /// In real seas, spores of species that seem to have died out sleep in the mud for a very long time, and some hatch. So when
    /// hardly anyone is left who truly lives from light, from plants or from animals, someone who once did comes back. Nothing
    /// hatches that this world has never had.
    fn hatch(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines) {
        let pure = |g: &crate::species::Genes| match g.kind {
            0 => true,
            1 | 2 => g.want[9] == 0.0 && g.skin_light.max(g.skin_vent).max(g.bond[1]).max(g.bond[2]).max(g.bond[3]) < 0.05,
            _ => false,
        };
        let mut now = [0; 4];
        for l in self.tree.lines.iter().filter(|l| l.alive() && pure(&l.genes)) {
            now[l.genes.kind as usize] += l.now;
        }
        let all: u32 = self.tree.lines.iter().map(|l| l.now).sum();
        // Who eats needs someone to eat.
        let food = [all, all, now[1] * 20];
        for kind in (0..3).filter(|k| food[*k] > 1000 && now[*k] < all / 200) {
            let mut dice = crate::species::Dice((self.recipe.seed ^ (self.age / HATCH_EVERY) as u32).wrapping_mul(2654435761).wrapping_add(kind as u32));
            let had: Vec<usize> = (0..self.tree.lines.len()).filter(|n| self.tree.lines[*n].genes.kind as usize == kind && self.tree.lines[*n].notable()).collect();
            let Some(any) = had.get((dice.roll() * had.len() as f32) as usize) else { continue };
            // Those who carry little besides what they need get going soonest. Every second time, and if this world has had only
            // others of that kind, currents bring spores from another sea. In very old worlds the own ones often can't live any more.
            let light: Vec<usize> = had.iter().copied().filter(|n| pure(&self.tree.lines[*n].genes) && crate::body::slowed(&self.tree.lines[*n].genes) < 1.5).collect();
            // Only a sea that has lost what it once had gets them: a young one has to find its own way there.
            let lost = had.iter().any(|n| self.tree.lines[*n].peak > all / 200);
            let (genes, line) = match light.get((dice.roll() * light.len() as f32) as usize).filter(|_| !lost || (self.age / HATCH_EVERY) as u64 % 2 == 1) {
                Some(n) => (self.tree.lines[*n].genes, *n),
                None if !lost => continue,
                None => {
                    let others: Vec<_> = crate::species::founders(dice.0, crate::species::Start::Full).into_iter().filter(|f| f.genes.kind as usize == kind).collect();
                    // Of all that drift in, those get going that find something they can eat.
                    let prey: Vec<_> = self.tree.lines.iter().filter(|l| l.alive() && if kind == 1 { matches!(l.genes.kind, 0 | 3) } else { l.genes.kind == 1 }).collect();
                    let best = others.iter().map(|f| fitted(f.genes, &prey)).map(|(g, luck)| (g, luck * (0.7 + 0.6 * dice.roll()))).max_by(|a, b| a.1.total_cmp(&b.1));
                    (best.map_or(others[0].genes, |b| b.0), *any)
                }
            };
            // A current carries them up to where the light and most of the others are.
            let at = [dice.roll(), (0.06 + 0.16 * dice.roll()) / f32::from_bits(self.params.deep[1]).max(1.0)];
            self.tree.events.push(crate::tree::Event { age: self.age, what: crate::tree::HATCH, species: crate::tree::place(at[0], at[1]) });
            self.act(device, queue, p, crate::god::Act::Hatch { genes, line, at: [at[0] * self.size[0], at[1] * self.size[1]], radius: 20.0, count: (all / 400).clamp(40, 200) });
        }
    }

    /// Strangers from another sea arrive near the surface. Of all that could come, it is one that finds something to eat here.
    fn invade(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, x: f32) {
        let all: u32 = self.tree.lines.iter().map(|l| l.now).sum();
        let mut dice = crate::species::Dice(self.recipe.seed.wrapping_mul(2654435761) ^ (self.age as u32).wrapping_mul(40503));
        let hungry = 1 + (dice.roll() < 0.5) as usize;
        for kind in [hungry, 3 - hungry, 0] {
            let prey: Vec<_> = self.tree.lines.iter().filter(|l| l.alive() && if kind == 1 { matches!(l.genes.kind, 0 | 3) } else { l.genes.kind == 1 }).collect();
            // Hunters need a sea full of prey.
            if kind != 0 && prey.iter().map(|l| l.now).sum::<u32>() < all / 8 {
                continue;
            }
            let Some(line) = (0..self.tree.lines.len()).filter(|n| self.tree.lines[*n].genes.kind as usize == kind).max_by_key(|n| self.tree.lines[*n].now) else { continue };
            let strangers = crate::species::founders(dice.0, crate::species::Start::Full).into_iter().filter(|f| f.genes.kind as usize == kind);
            let Some((genes, _)) = strangers.map(|f| if kind == 0 { (f.genes, 1.0) } else { fitted(f.genes, &prey) }).map(|(g, luck)| (g, luck * (0.7 + 0.6 * dice.roll()))).max_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
            // Real invaders are tough generalists, larger than others of their kind, and nobody here has a remedy for their venom.
            let mut genes = crate::species::Genes { size: genes.size * 1.4, helper: 0.75, repair: 0.8, odor: (genes.odor + 0.5).fract(), hue: (genes.hue + 0.5).fract(), arms: [0.5, 0.6, 0.9, genes.arms[3]], ill: [(genes.ill[0] + 0.5).fract(), 0.7, 0.0, genes.ill[3]], ..genes };
            // Whoever is too much like someone here would count as one of them.
            for _ in 0..6 {
                if self.tree.lines.iter().filter(|l| l.slot != NONE).all(|l| crate::species::distance(&l.genes, &genes.tidy()) > 1.3 * crate::species::SPLIT) {
                    break;
                }
                genes.size *= 1.12;
                genes.life *= 1.2;
            }
            let at = [x * self.size[0], 0.12 / f32::from_bits(self.params.deep[1]).max(1.0) * self.size[1]];
            return self.act(device, queue, p, crate::god::Act::Hatch { genes, line, at, radius: 30.0, count: (all / 100).clamp(100, 800) });
        }
    }

    /// Lets viruses loose that fit the most common species, in clouds all over the upper sea.
    fn plague(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, seed: u32) {
        let Some(l) = self.tree.lines.iter().filter(|l| l.slot != NONE).max_by_key(|l| l.now) else { return };
        let before = std::mem::replace(&mut self.strain, l.genes.ill[0]);
        let mut dice = crate::species::Dice(seed ^ self.age as u32);
        for _ in 0..24 {
            let at = [dice.roll() * self.size[0], (0.02 + 0.5 * dice.roll()) / f32::from_bits(self.params.deep[1]).max(1.0) * self.size[1]];
            for _ in 0..3 {
                self.shape(device, queue, p, crate::shape::Shape::Virus, at, 16.0);
            }
        }
        self.strain = before;
    }

    /// Lets the sea change by itself, as far as it has not yet at this age. With `wait`, all of it is done at once.
    pub fn change(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, wait: bool) {
        let [w, h] = self.water_size().map(|n| n as usize);
        let from = std::mem::replace(&mut self.told, self.age);
        for e in self.nature.events(&self.sites, w, h, from, self.age) {
            self.tree.events.push(e);
            if e.what == crate::tree::HAPPEN + crate::happen::PLAGUE as u32 {
                self.plague(device, queue, p, e.species);
            }
            if let (true, Some(at)) = (e.what == crate::tree::happened(crate::happen::INVADER), e.at()) {
                self.invade(device, queue, p, at[0]);
            }
            if let (crate::tree::METEOR, Some(at)) = (e.what, e.at()) {
                let radius = (self.size[1] * 0.17).min(120.0);
                self.act(device, queue, p, crate::god::Act::Remove(crate::god::Cells::Around { at: [at[0] * self.size[0], 0.0], radius }));
            }
        }
        if self.recipe.map.wild != Wild::Off && (from / HATCH_EVERY).floor() < (self.age / HATCH_EVERY).floor() {
            self.hatch(device, queue, p);
        }
        if self.base.is_empty() || self.recipe.map.wild == Wild::Off {
            return;
        }
        if self.fresh.as_ref().is_some_and(|f| wait || f.is_finished()) {
            if let Some(f) = self.fresh.take().and_then(|f| f.join().ok()) {
                queue.write_buffer(&self.ground, 0, bytemuck::cast_slice(&f.ground));
                queue.write_buffer(&self.ground, f.ground.len() as u64 * 4, bytemuck::cast_slice(&f.calm));
                (self.land, self.spots, self.fields, self.state) = (f.ground, f.spots, f.fields, Some(f.state));
            }
        }
        if self.fresh.is_none() && (wait || (self.age - self.laid.0).abs() >= LAY_EVERY && self.laid.1.elapsed().as_secs_f32() > LAY_WAIT) {
            let state = self.nature.state(&self.sites, w, self.age);
            self.laid = (self.age, Instant::now());
            if self.state.as_ref() != Some(&state) {
                let (base, sites, seed, plan) = (self.base.clone(), self.sites.clone(), self.recipe.seed, self.recipe.map);
                self.fresh = Some(std::thread::spawn(move || Fresh::new(&base, &sites, state, w, seed, &plan)));
                if wait {
                    self.change(device, queue, p, true);
                }
            }
        }
    }
    /// Lets only the sea grow older, and nothing in it. For pictures of its weather.
    pub fn wait_until(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, age: f64) {
        self.age = age;
        self.look_up();
        self.change(device, queue, p, true);
    }
    pub fn may_call(&self, what: u32) -> bool {
        self.nature.may(&self.sites, what, self.age)
    }
    /// Lets something happen in the sea, at `x` from 0 to 1. Returns whether this sea has a place for it.
    pub fn call_up(&mut self, what: u32, x: f32) -> bool {
        if !self.may_call(what) {
            return false;
        }
        let [w, h] = self.water_size().map(|n| n as usize);
        let e = self.nature.call(&self.sites, w, h, what, self.age, x);
        self.tree.events.push(e);
        // It shows at once and not after the next look.
        self.laid.0 = f64::NEG_INFINITY;
        true
    }
    /// The ground as the player shaped it, without what changes by itself.
    pub fn sketch(&self) -> Vec<u32> {
        if self.base.is_empty() { self.land.clone() } else { self.base.to_vec() }
    }
    fn put(&self, queue: &wgpu::Queue, slot: u32) {
        queue.write_buffer(&self.params_buf, slot as u64 * SLOT, bytemuck::bytes_of(&self.params));
    }

    fn passes(&self, pass: &mut wgpu::ComputePass, Work { slot, turned, parts }: Work) {
        let squares = self.params.grid_w * self.params.grid_h;
        let l1 = squares.div_ceil(256);
        let l2 = l1.div_ceil(256);
        let water = |rows: u32| (self.params.water_w * rows.min(self.params.water_h)).div_ceil(256);
        pass.set_bind_group(0, &self.group, &[slot * SLOT as u32]);
        for (name, pipe) in parts {
            // These only go as far as cells have ever been.
            let from = match *name {
                "grid_count" | "scatter" | "contacts" => Some(12),
                "decide" | "swallow" | "live" | "swim" | "divide" | "die" => Some(0),
                _ => None,
            };
            let groups = match *name {
                "sum1" | "scan0" => l1.div_ceil(64),
                "sum2" | "scan1" => l2.div_ceil(64),
                "scan2" | "add_cells" | "add_room" => 1,
                "stats_clear" => (kinds_for(self.params.capacity) as u32).div_ceil(256),
                // The deep comes last, so nobody has to look at it while it sleeps.
                "flow" if turned == 1 => water(self.params.deep[0]),
                "flow" | "stats_water" | "pour" => water(self.params.water_h),
                _ => self.params.capacity.div_ceil(64),
            };
            pass.set_pipeline(pipe);
            match from {
                Some(from) => pass.dispatch_workgroups_indirect(&self.reach, from),
                None => pass.dispatch_workgroups(groups, 1, 1),
            }
            // Births and new cells may reach further than before. This has to be seen before cells die and
            // hand their slots back.
            if matches!(*name, "divide" | "add_cells" | "add_room") {
                self.measure(pass);
                pass.set_bind_group(0, &self.group, &[slot * SLOT as u32]);
            }
        }
    }
    /// Looks how far the cells reach now, after some may have been born.
    fn measure(&self, pass: &mut wgpu::ComputePass) {
        pass.set_bind_group(0, &self.reach_group, &[]);
        pass.set_pipeline(&self.extent);
        pass.dispatch_workgroups(1, 1, 1);
    }

    /// Runs `n` long steps one part at a time, and adds how many milliseconds the card took
    /// for each part, and how many passed until the next one began.
    /// Returns the milliseconds from start to end, which hold the time between the parts as well.
    pub fn timed_steps(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, n: u32, stride: f32, sums: &mut Vec<(&'static str, f64, f64)>) -> f64 {
        if self.halfway {
            self.half_step(device, queue, p);
        }
        let work: Vec<_> = (0..n * 2).flat_map(|i| self.half(queue, p, i * SLOTS, stride)).flat_map(Work::single).collect();
        let count = work.len() as u32 * 2;
        let marks = device.create_query_set(&wgpu::QuerySetDescriptor { label: None, ty: wgpu::QueryType::Timestamp, count });
        let buf = |usage| device.create_buffer(&wgpu::BufferDescriptor { label: None, size: count as u64 * 8, usage, mapped_at_creation: false });
        let (raw, back) = (buf(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC), buf(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST));
        let mut enc = device.create_command_encoder(&Default::default());
        for (i, one) in work.iter().enumerate() {
            let i = i as u32 * 2;
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: None,
                timestamp_writes: Some(wgpu::ComputePassTimestampWrites { query_set: &marks, beginning_of_pass_write_index: Some(i), end_of_pass_write_index: Some(i + 1) }),
            });
            self.passes(&mut pass, *one);
        }
        enc.resolve_query_set(&marks, 0..count, &raw, 0);
        enc.copy_buffer_to_buffer(&raw, 0, &back, 0, count as u64 * 8);
        queue.submit([enc.finish()]);
        back.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        let Ok(raw) = back.slice(..).get_mapped_range() else { return 0.0 };
        let times: Vec<u64> = bytemuck::pod_collect_to_vec(&raw[..]);
        let ms = |from: u64, to: u64| to.wrapping_sub(from) as f64 * queue.get_timestamp_period() as f64 / 1e6;
        sums.resize(work.len() / n as usize, ("", 0.0, 0.0));
        for (i, (one, t)) in work.iter().zip(times.chunks(2)).enumerate() {
            let sum = &mut sums[i % (work.len() / n as usize)];
            let next = times.get(i * 2 + 2).map_or(0.0, |next| ms(t[1], *next));
            *sum = (one.parts[0].0, sum.1 + ms(t[0], t[1]), sum.2 + next);
        }
        ms(times[0], times[times.len() - 1])
    }

    /// Runs half a step. Two halves make one step, which spreads the work over frames.
    /// Returns true when a whole step is done.
    pub fn half_step(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines) -> bool {
        let mut enc = device.create_command_encoder(&Default::default());
        let work = self.half(queue, p, 0, 1.0);
        self.run(&mut enc.begin_compute_pass(&Default::default()), work);
        queue.submit([enc.finish()]);
        if !self.halfway {
            self.change(device, queue, p, false);
        }
        !self.halfway
    }

    /// Sets up how the water spreads in this step. Scents and gases must reach as far in one long
    /// step as in many short ones, so a long step first lets everything jump two patches at once.
    fn spread<'a>(&mut self, queue: &wgpu::Queue, p: &'a LifePipelines, slot: u32, stride: f32) -> Option<Work<'a>> {
        let mut first = None;
        if stride <= 1.0 {
            (self.params.hop, self.params.leak, self.params.sink, self.params.drift) = (1, 0.125, SINK, DRIFT);
        } else {
            // A jump twice as far counts four times, so both turns together do the work of `stride` steps.
            // For sinking it counts only twice, so scraps lean down more to get as deep.
            self.params.sink = SINK / 0.6;
            // A stream carries things two patches far in the first turn and one in the second.
            self.params.drift = DRIFT * stride / 3.0;
            (self.params.hop, self.params.leak) = (2, stride / 40.0);
            self.params.stride = stride / 2.0;
            let tick = self.params.tick;
            // Other numbers for the dice.
            self.params.tick = !tick;
            self.put(queue, slot);
            first = Some(Work { slot, turned: turned(!tick), parts: &p.flow });
            self.params.tick = tick;
            self.params.water_side ^= turned(!tick);
            self.params.hop = 1;
        }
        self.params.stride = stride / if stride <= 1.0 { 1.0 } else { 2.0 };
        first
    }

    /// Writes down the settings for the next half of a step, and says what the card has to do for it.
    fn half<'a>(&mut self, queue: &wgpu::Queue, p: &'a LifePipelines, slot: u32, stride: f32) -> impl Iterator<Item = Work<'a>> + use<'a> {
        let mut first = None;
        if !self.halfway {
            first = self.spread(queue, p, slot + 1, stride);
        } else {
            self.params.stride = stride;
            self.params.dt = stride / STEPS_PER_SECOND as f32;
        }
        self.put(queue, slot);
        let rest = if self.halfway { Work { slot, turned: 0, parts: &p.second } } else { Work { slot, turned: turned(self.params.tick), parts: &p.first } };
        if self.halfway {
            self.params.tick += 1;
            self.age += self.params.stride as f64 / STEPS_PER_SECOND;
            // Kept small so that motion stays smooth in worlds that run for days.
            self.params.time = (self.age % 100_000.0) as f32;
            self.look_up();
        } else {
            self.params.water_side ^= rest.turned;
        }
        self.halfway = !self.halfway;
        first.into_iter().chain([rest])
    }
    fn run<'a>(&self, pass: &mut wgpu::ComputePass, work: impl Iterator<Item = Work<'a>>) {
        for one in work {
            self.passes(pass, one);
        }
    }

    /// Runs `n` long steps and waits after every part. `before` hears the name of each part before it starts, and `after`
    /// how many milliseconds it took. For finding out which part makes a card give up.
    pub fn traced_steps(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, n: u32, stride: f32, mut before: impl FnMut(&'static str), mut after: impl FnMut(&'static str, f64)) {
        for _ in 0..n * 2 {
            let work: Vec<_> = self.half(queue, p, 0, stride).collect();
            for one in work.into_iter().flat_map(Work::single) {
                before(one.parts[0].0);
                let clock = std::time::Instant::now();
                let mut enc = device.create_command_encoder(&Default::default());
                self.passes(&mut enc.begin_compute_pass(&Default::default()), one);
                queue.submit([enc.finish()]);
                let _ = device.poll(wgpu::PollType::wait_indefinitely());
                after(one.parts[0].0, clock.elapsed().as_secs_f64() * 1000.0);
            }
        }
    }

    /// Runs one long step and counts all matter after each part of it. For finding out which part makes or loses some.
    /// The seven numbers are in the order of `Stats::matter`.
    pub fn hunted_step(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, stride: f32, mut found: impl FnMut(&'static str, [u32; 7], &[u32])) {
        // A place for settings that no part of the step uses.
        const OWN: u32 = 8;
        for _ in 0..2 {
            let flows = !self.halfway;
            let work: Vec<_> = self.half(queue, p, 0, stride).collect();
            let runs = work.len();
            let parts: Vec<_> = work.iter().enumerate().flat_map(|(n, all)| all.single().map(move |one| (n, one))).collect();
            for (k, (n, one)) in parts.iter().enumerate() {
                // Water only counts once all of it has moved to the other side.
                let done = parts.get(k + 1).is_none_or(|next| next.0 != *n);
                let look = !flows || done;
                let kept = self.params.water_side;
                if flows && *n + 1 < runs {
                    self.params.water_side ^= work[*n + 1].turned;
                }
                self.put(queue, OWN);
                self.params.water_side = kept;
                let mut enc = device.create_command_encoder(&Default::default());
                {
                    let mut pass = enc.begin_compute_pass(&Default::default());
                    self.passes(&mut pass, *one);
                    if look {
                        self.passes(&mut pass, Work { slot: OWN, turned: 0, parts: &p.count });
                    }
                }
                // What `counting` has noted, see count.wgsl.
                let (own, notes) = (crate::tale::S_MEALS as u64 * 4 + 4, crate::tale::S_OWN_NOTES as u64 * 4);
                let back = device.create_buffer(&wgpu::BufferDescriptor { label: Some("hunt"), size: 68 + SLIP * 16, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
                enc.copy_buffer_to_buffer(&self.stats, 0, &back, 0, 64);
                enc.copy_buffer_to_buffer(&self.stats, own, &back, 64, 4);
                enc.copy_buffer_to_buffer(&self.stats, notes, &back, 68, SLIP * 16);
                enc.clear_buffer(&self.stats, own, Some(4));
                queue.submit([enc.finish()]);
                if look {
                    back.slice(..).map_async(wgpu::MapMode::Read, |_| {});
                    let _ = device.poll(wgpu::PollType::wait_indefinitely());
                    let v: Vec<u32> = bytemuck::pod_collect_to_vec(&back.slice(..).get_mapped_range().expect("a mapped buffer"));
                    found(one.parts[0].0, [v[1], v[2], v[8], v[9], v[10], v[3], v[15]], &v[17..][..(v[16] as usize).min(4) * SLIP as usize]);
                }
            }
        }
    }

    /// Sends up to `BATCH` whole steps to the card in one go. With a `stride` above 1 each step
    /// covers more time, which is how the world runs very fast.
    pub fn steps(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, n: u32, stride: f32) {
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            let mut slot = 0;
            if self.halfway {
                let work = self.half(queue, p, slot, 1.0);
                self.run(&mut pass, work);
                slot += SLOTS;
            }
            for _ in 0..n.min(BATCH - 1) * 2 {
                let work = self.half(queue, p, slot, stride);
                self.run(&mut pass, work);
                slot += SLOTS;
            }
        }
        queue.submit([enc.finish()]);
        self.change(device, queue, p, false);
    }

    /// What makes up a living world between two steps: the buffer, where to start and how much.
    fn parts(&self) -> [(&wgpu::Buffer, u64, u64); 10] {
        // The upper water and the deep each lie on a side of their own.
        let Params { water_w, water_h, deep: [deep, ..], .. } = self.params;
        let patches = (water_w * water_h) as u64;
        let high = (water_w * deep.min(water_h)) as u64;
        let line = CHANNELS * 4;
        let side = |bit: u32| (self.params.water_side >> bit & 1) as u64 * patches;
        let all = |b| (b, 0, wgpu::Buffer::size(b));
        // The stats count births and deaths, and the last parts are the air and the ground.
        [all(&self.cells), all(&self.signals), (&self.links, 0, self.links.size() / 3 * 2), (&self.water, side(0) * line, high * line), (&self.water, (side(1) + high) * line, (patches - high) * line), all(&self.free), (&self.stats, S_BORN as u64 * 4, 32), (&self.species, 0, (TABLE as u64 + self.params.capacity as u64) * size_of::<Genes>() as u64), (&self.water, air_at(patches) * 4, AIR), (&self.ground, 0, self.ground.size() / 2)]
    }

    /// Where the genes of all single cells lie in an export.
    pub fn genes_in_export(&self) -> std::ops::Range<usize> {
        let end = self.parts()[..8].iter().map(|p| p.2).sum::<u64>() as usize;
        end - self.params.capacity as usize * size_of::<Genes>()..end
    }

    /// Where the water lies in an export, patch after patch from the top.
    pub fn water_in_export(&self) -> std::ops::Range<usize> {
        let parts = self.parts();
        let from = parts[..3].iter().map(|p| p.2).sum::<u64>();
        from as usize..(from + parts[3].2 + parts[4].2) as usize
    }

    /// Copies the world as it is now, to be saved.
    pub fn export(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines) -> Export {
        if self.halfway {
            self.half_step(device, queue, p);
        }
        let parts = self.parts();
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("save"),
            size: parts.iter().map(|p| p.2).sum(),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.put(queue, 0);
        let mut enc = device.create_command_encoder(&Default::default());
        self.passes(&mut enc.begin_compute_pass(&Default::default()), Work { slot: 0, turned: 0, parts: &p.god[4..] });
        let mut at = 0;
        for (from, start, size) in parts {
            enc.copy_buffer_to_buffer(from, start, &buf, at, size);
            at += size;
        }
        queue.submit([enc.finish()]);
        let (tx, rx) = mpsc::channel();
        buf.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r.is_ok());
        });
        Export { buf, rx, capacity: self.params.capacity as usize, base: self.base.clone() }
    }

    /// Brings the parts of a world of an earlier version into the layout of version 9, from which
    /// `from_nine` goes on.
    fn up_to_nine(w: &mut Self, recipe: Recipe, tree: Tree, raw: &[u8], whole9: usize) -> Option<Vec<u8>> {
        // Version 8 had fewer signals for each cell. `whole` is the length of a world of that version.
        let less = w.params.capacity as usize * (SIGNALS_9 - SIGNALS_7) * 4;
        let whole = whole9 - less;
        // Before version 8 there were no genes for living together.
        let new_in_8 = GENES_9 - GENES_7;
        let whole7 = whole - (TABLE + w.params.capacity as usize) * new_in_8;
        let before_water = w.params.capacity as usize * (CELL_9 + SIGNALS_7 * 4 + LINKS * 8);
        // Before version 4 the water held fewer substances, and there was no air above it.
        let patches = (w.params.water_w * w.params.water_h) as usize;
        let now = w.params.capacity as usize;
        let whole5 = whole7 - patches * (CHANNELS_9 - CHANNELS_6) * 4;
        let more_genes = GENES_7 - GENES_3;
        let all = whole5 - AIR as usize - patches * 4 - patches * (CHANNELS_6 - OLDER_CHANNELS) * 4 - (TABLE + now) * more_genes - now * NEW_IN_5;
        // Bytes that each slot took in version 3: its cell, signals and links, a place in the stack of empty slots, and genes.
        let slot = CELL_9 - NEW_IN_5 + SIGNALS_7 * 4 + LINKS * 8 + 4 + GENES_3;
        let fits = |count: usize| {
            let whole = all - now * slot + count * slot;
            let less = count * (NEW_IN_3 + (SIGNALS_7 - OLDER_SIGNALS) * 4) + (TABLE + count) * (GENES_3 - OLDER_GENES);
            let first = whole - less - (count * NEWER_CELL + (TABLE + count) * OLDER_GENES + 16);
            [whole, whole - less, first].contains(&raw.len())
        };
        // Version 4 had no viruses in the water nor in the cells, and fewer genes.
        let new_genes = GENES_7 - GENES_4;
        let (cell4, water4) = (CELL_9 - NEW_IN_5, (CHANNELS_6 - 1) * 4);
        let from_4 = raw.len() + now * NEW_IN_5 + (TABLE + now) * new_genes + patches * 4 == whole5;
        // How many slots it had when it was saved.
        let count = if [whole5, whole7, whole].contains(&raw.len()) || from_4 { now } else { [now, older_slots(recipe.scale) as usize].into_iter().find(|n| fits(*n))? };
        let newest = whole;
        let whole = all - now * slot + count * slot;
        let mut older = Vec::new();
        if from_4 {
            let (cells, rest) = raw.split_at(now * cell4);
            let (inner, rest) = rest.split_at(now * (SIGNALS_7 * 4 + LINKS * 8));
            let (water, rest) = rest.split_at(patches * water4);
            let (rest, end) = rest.split_at(rest.len() - AIR as usize - patches * 4);
            let (same, genes) = rest.split_at(rest.len() - (TABLE + now) * GENES_4);
            // Where water may flow lies behind the viruses.
            let water: Vec<u8> = water.chunks_exact(water4).flat_map(|c| [&c[..water4 - 4], &[0; 4], &c[water4 - 4..]].concat()).collect();
            let mut genes: Vec<Genes> = bytemuck::pod_collect_to_vec(&widen(genes, GENES_4, &vec![0; size_of::<Genes>() - GENES_4]));
            genes.iter_mut().for_each(|g| *g = g.with_mark());
            older = [&widen(cells, cell4, &[0; NEW_IN_5]), inner, &water, same, &narrow(&genes), end].concat();
        }
        // What the parts were before version 3: cells, signals and genes grew, the rest is the same.
        let (cell2, inner2) = (CELL_9 - NEW_IN_5 - NEW_IN_3, OLDER_SIGNALS * 4);
        let (cell3, inner3) = (CELL_9 - NEW_IN_5, SIGNALS_7 * 4);
        let genes = (TABLE + count) * GENES_3;
        let between = whole - count * (cell3 + inner3) - genes;
        let whole2 = count * (cell2 + inner2) + between + (TABLE + count) * OLDER_GENES;
        if tree.lines.is_empty() {
            // Saved before cells had genes of their own: everyone gets those of their species.
            if raw.len() + count * NEWER_CELL + (TABLE + count) * OLDER_GENES + 16 != whole2 {
                return None;
            }
            // Bodies had no shape of their own yet.
            let old = cell2 - NEWER_CELL;
            for c in raw[..count * old].chunks_exact(old) {
                older.extend_from_slice(c);
                older.extend([0; NEWER_CELL]);
            }
            older.extend_from_slice(&raw[count * old..]);
            older.extend([0; 16]);
            let lines = &w.tree.lines;
            let mut table = vec![Genes::zeroed(); TABLE];
            for (t, l) in table.iter_mut().zip(lines) {
                *t = l.genes;
            }
            let short = |g: &Genes| bytemuck::bytes_of(g)[..OLDER_GENES].to_vec();
            older.extend(table.iter().flat_map(short));
            let kinds: Vec<u32> = older[..count * cell2].chunks_exact(cell2).map(|c| u32::from_le_bytes(c[offset_of!(Cell, species)..][..4].try_into().unwrap())).collect();
            for species in kinds {
                older.extend(short(&lines.get(species as usize)?.genes));
            }
        } else {
            w.tree = tree;
        }
        if older.len().max(raw.len()) == whole2 && whole2 != whole {
            let raw = if older.is_empty() { raw } else { &older };
            let mut new = Vec::with_capacity(whole);
            let (cells, rest) = raw.split_at(count * cell2);
            let (inner, rest) = rest.split_at(count * inner2);
            let (same, genes) = rest.split_at(between);
            new.extend(widen(cells, cell2, &[0; NEW_IN_3]));
            new.extend(widen(inner, inner2, &[0; (SIGNALS_7 - OLDER_SIGNALS) * 4]));
            new.extend_from_slice(same);
            new.extend(widen(genes, OLDER_GENES, &bytemuck::bytes_of(&PLAIN)[..GENES_3 - OLDER_GENES]));
            older = new;
        }
        if older.len().max(raw.len()) == whole {
            let raw = if older.is_empty() { raw } else { &older };
            let grown;
            let raw = if count < now {
                grown = add_slots(raw, count, now);
                &grown
            } else {
                raw
            };
            let (count, genes) = (now, (TABLE + now) * GENES_3);
            let before = count * (cell3 + inner3 + LINKS * 8);
            let (cells, rest) = raw.split_at(before);
            // Nobody was ill yet.
            let (cells, inner) = cells.split_at(count * cell3);
            let cells = [&widen(cells, cell3, &[0; NEW_IN_5])[..], inner].concat();
            let (water, rest) = rest.split_at(patches * OLDER_CHANNELS * 4);
            // No sulfide yet, some iron, average warmth, and nothing fermented or fibrous. The rest settles within seconds.
            let more: [i32; 8] = [0, 8, 1000, 0, 0, 0, 0, 0xcc00_0000u32 as i32];
            let (same, all) = rest.split_at(rest.len() - genes);
            let mut all: Vec<Genes> = bytemuck::pod_collect_to_vec(&widen(all, GENES_3, &vec![0; size_of::<Genes>() - GENES_3]));
            all.iter_mut().for_each(|g| *g = g.with_enzymes());
            let air = [112, 100, 100, 0].map(|n| n * patches as i32);
            older = [&cells[..], &widen(water, OLDER_CHANNELS * 4, bytemuck::bytes_of(&more)), same, &narrow(&all), bytemuck::bytes_of(&air), bytemuck::cast_slice(&w.land)].concat();
        }
        let raw = if older.is_empty() { raw } else { &older };
        let grown;
        let raw = if raw.len() == whole5 {
            // Before version 7 the water knew neither nitrate nor methane, rust or chalk.
            let (water, rest) = raw[before_water..].split_at(patches * CHANNELS_6 * 4);
            let last = CHANNELS_6 * 4 - 8;
            let water: Vec<u8> = water.chunks_exact(CHANNELS_6 * 4).flat_map(|c| [&c[..last], &[0; 16], &c[last..]].concat()).collect();
            grown = [&raw[..before_water], &water, rest].concat();
            &grown
        } else {
            raw
        };
        let wider;
        let raw = if raw.len() == whole7 {
            let (rest, end) = raw.split_at(raw.len() - AIR as usize - patches * 4);
            let (same, genes) = rest.split_at(rest.len() - (TABLE + now) * GENES_7);
            wider = [same, &widen(genes, GENES_7, &vec![0; new_in_8]), end].concat();
            &wider
        } else {
            raw
        };
        if raw.len() != newest {
            return None;
        }
        // The new signals start at rest.
        let had = now * SIGNALS_7 * 4;
        let begin = now * CELL_9;
        let signals = widen(&raw[begin..][..had], SIGNALS_7 * 4, &[0; (SIGNALS_9 - SIGNALS_7) * 4]);
        Some([&raw[..begin], &signals, &raw[begin + had..]].concat())
    }

    /// Brings a world of version 9 into the layout of today.
    fn from_nine(w: &mut Self, raw: &[u8]) -> Vec<u8> {
        let n = w.params.capacity as usize;
        let [wide, high] = w.water_size().map(|v| v as usize);
        let patches = wide * high;
        let (cells, rest) = raw.split_at(n * CELL_9);
        let (signals, rest) = rest.split_at(n * SIGNALS_9 * 4);
        let (links, rest) = rest.split_at(n * LINKS * 8);
        let (water, rest) = rest.split_at(patches * CHANNELS_9 * 4);
        let (rest, end) = rest.split_at(rest.len() - AIR as usize - patches * 4);
        let (same, genes) = rest.split_at(rest.len() - (TABLE + n) * GENES_9);
        let mut cells: Vec<Cell> = bytemuck::pod_collect_to_vec(&widen(cells, CELL_9, &[0; size_of::<Cell>() - CELL_9]));
        let mut genes: Vec<Genes> = bytemuck::pod_collect_to_vec(&widen(genes, GENES_9, &[0; size_of::<Genes>() - GENES_9]));
        let ground: Vec<u32> = bytemuck::pod_collect_to_vec(&end[AIR as usize..]);
        // Neither salt nor the weight of the water did harm until now, so whoever lives there gets the genes for it, and glass
        // walls get their glass.
        let mut deep = vec![[0.0f32; 3]; TABLE];
        for (c, g) in cells.iter_mut().zip(&mut genes[TABLE..]).filter(|(c, _)| c.alive == 1) {
            let i = (c.pos[1].max(0.0) as usize / 2).min(high - 1) * wide + (c.pos[0].max(0.0) as usize / 2).min(wide - 1);
            g.sea[0] = if (ground[i] >> 24 & 7) as usize == crate::map::BRINE { 1.0 } else { 0.0 };
            g.sea[1] = (c.pos[1] / w.size[1] * w.side - 0.7).clamp(0.0, 1.0);
            c.glass = (0.5 * g.wall_kinds()[3] * c.org[1] as f32) as i32;
            let of = &mut deep[c.species as usize % TABLE];
            *of = [of[0] + g.sea[0], of[1] + g.sea[1], of[2] + 1.0];
        }
        for (slot, [salt, down, many]) in deep.into_iter().enumerate().filter(|(_, d)| d[2] > 0.0) {
            genes[slot].sea = [salt / many, down / many, 0.0, 0.0];
            if let Some(l) = w.tree.lines.iter_mut().find(|l| l.now > 0 && l.slot as usize == slot) {
                l.genes.sea = genes[slot].sea;
            }
        }
        let water = water.chunks_exact(CHANNELS_9 * 4).zip(&ground).flat_map(|(c, g)| {
            let silica = if g & crate::map::ROCK == 0 { 15i32 } else { 0 };
            [&c[..CHANNELS_9 * 4 - 8], &[0; 4], &silica.to_le_bytes(), &[0; 8], &c[CHANNELS_9 * 4 - 8..]].concat()
        });
        let water: Vec<u8> = water.collect();
        [bytemuck::cast_slice(&cells), &widen(signals, SIGNALS_9 * 4, &[0; (SIGNALS - SIGNALS_9) * 4]), links, &water, same, bytemuck::cast_slice(&genes), end].concat()
    }

    /// The same world with less oxygen and more nitrogen, if its air is still the old one.
    fn fresh_air(w: &Self, raw: &[u8], patches: usize) -> Option<Vec<u8>> {
        let at = raw.len() - patches * 4 - AIR as usize;
        let mut air: [i32; 4] = bytemuck::pod_read_unaligned(&raw[at..at + 16]);
        let n = patches as f32;
        if air[2] as f32 > 0.5 * NITROGEN_AIR * n {
            return None;
        }
        // Its water held four times as much oxygen as its air, and now it is five thirds.
        let keep = (FRESH_AIR * n / air[1].max(1) as f32).min(1.0);
        air[1] = (air[1] as f32 * keep) as i32;
        air[2] = (NITROGEN_AIR * n) as i32;
        let mut raw = raw.to_vec();
        raw[at..at + 16].copy_from_slice(bytemuck::bytes_of(&air));
        let count = w.params.capacity as usize;
        let before = count * (size_of::<Cell>() + SIGNALS * 4 + LINKS * 8);
        for patch in raw[before..][..patches * CHANNELS as usize * 4].chunks_exact_mut(CHANNELS as usize * 4) {
            let had = i32::from_le_bytes(patch[4..8].try_into().unwrap());
            patch[4..8].copy_from_slice(&((had as f32 * keep * 0.42) as i32).to_le_bytes());
        }
        Some(raw)
    }

    /// Makes a world exactly as it was saved. Fails if the copy does not fit the recipe.
    pub fn restore(device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, recipe: Recipe, age: f64, tick: u32, tree: Tree, raw: &[u8]) -> Option<Self> {
        // Worlds of versions 10 to 12 only lack hydrogen in the water, and cells of versions 10 and 11 what they remember since then.
        let longer;
        let old = [size_of::<Cell>(), CELL_11].into_iter().find_map(|cell| Some((slots_with(&recipe, raw.len(), cell, CHANNELS_12)? as usize, cell)));
        let raw = match (slots_in(&recipe, raw.len()), old) {
            (None, Some((n, cell))) => {
                let (cells, rest) = raw.split_at(n * cell);
                let (minds, rest) = rest.split_at(n * (SIGNALS * 4 + LINKS * 8));
                let patches = sea_size(recipe.scale, &recipe.map).map(|n| n as usize).iter().product::<usize>();
                let (water, rest) = rest.split_at(patches * CHANNELS_12 * 4);
                let last = CHANNELS_12 * 4 - 8;
                let water: Vec<u8> = water.chunks_exact(CHANNELS_12 * 4).flat_map(|c| [&c[..last], &[0; 8], &c[last..]].concat()).collect();
                longer = [&widen(cells, cell, &vec![0; size_of::<Cell>() - cell])[..], minds, &water, rest].concat();
                &longer
            }
            _ => raw,
        };
        let slots = slots_in(&recipe, raw.len()).unwrap_or(slots(recipe.scale));
        let mut w = Self::with_slots(device, queue, p, recipe, crate::species::founders(recipe.seed, recipe.start), slots);
        // Seas that change also keep their ground without the changes.
        let (raw, base) = raw.split_at(raw.len().checked_sub(w.base.len() * 4)?);
        if !base.is_empty() {
            w.base = Arc::new(bytemuck::pod_collect_to_vec(base));
        }
        let newest_of_all = w.parts().iter().map(|p| p.2).sum::<u64>() as usize;
        let upgraded;
        let raw = if raw.len() == newest_of_all {
            w.tree = tree;
            raw
        } else {
            let n = w.params.capacity as usize;
            let grown = n * (size_of::<Cell>() - CELL_9 + (SIGNALS - SIGNALS_9) * 4) + (w.params.water_w * w.params.water_h) as usize * (CHANNELS as usize - CHANNELS_9) * 4 + (TABLE + n) * (size_of::<Genes>() - GENES_9);
            let whole9 = newest_of_all - grown;
            let nine;
            let raw = if raw.len() == whole9 {
                w.tree = tree;
                raw
            } else {
                nine = Self::up_to_nine(&mut w, recipe, tree, raw, whole9)?;
                &nine
            };
            upgraded = Self::from_nine(&mut w, raw);
            &upgraded
        };
        if raw.len() != newest_of_all {
            return None;
        }
        let patches = (w.params.water_w * w.params.water_h) as usize;
        // Until the third balance update the air was three quarters oxygen. Worlds from then get the air of today.
        let of_today = Self::fresh_air(&w, raw, patches);
        let mut raw = of_today.unwrap_or_else(|| raw.to_vec());
        // Cells only get their kind when their genes change, so many in old worlds still have the one that older rules gave them:
        // green cells that count as hunters, for one.
        let genes = raw.len() - patches * 4 - AIR as usize - (TABLE + w.params.capacity as usize) * size_of::<Genes>();
        for g in raw[genes..][..(TABLE + w.params.capacity as usize) * size_of::<Genes>()].chunks_exact_mut(size_of::<Genes>()) {
            let mut own: Genes = bytemuck::pod_read_unaligned(g);
            if own.size <= 0.0 {
                continue;
            }
            own.kind = own.way();
            g.copy_from_slice(bytemuck::bytes_of(&own));
        }
        w.tree.lines.iter_mut().filter(|l| l.now > 0).for_each(|l| l.genes.kind = l.genes.way());
        let parts = w.parts();
        let mut at = 0;
        for (to, start, size) in parts {
            queue.write_buffer(to, start, &raw[at..at + size as usize]);
            at += size as usize;
        }
        let free = parts[..5].iter().map(|p| p.2).sum::<u64>() as usize;
        set_reach(queue, &w.reach, high_of(&raw[free..][..parts[5].2 as usize]), w.params.capacity);
        w.land = bytemuck::pod_collect_to_vec(&raw[at - patches * 4..]);
        w.lay_ground(queue, true);
        let [wide, high] = w.water_size().map(|n| n as usize);
        w.nature.recall(&w.sites, wide, high, &w.tree.events);
        (w.age, w.told, w.laid.0) = (age, age, f64::NEG_INFINITY);
        let air = &raw[raw.len() - patches * 4 - AIR as usize..];
        let air: [u32; 4] = bytemuck::pod_read_unaligned(&air[..AIR as usize]);
        w.breathe([air[0], air[1], air[3]]);
        w.params.tick = tick;
        w.params.time = (age % 100_000.0) as f32;
        // The family tree knows the genes of the species behind the first ones.
        for l in w.tree.lines.iter().filter(|l| l.slot != NONE && l.slot as usize >= TABLE) {
            w.write_kind(queue, l.slot, &l.genes);
        }
        w.relate(queue);
        w.look_up();
        w.put(queue, 0);
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_bind_group(0, &w.group, &[0]);
            pass.set_pipeline(&p.init[2]);
            pass.dispatch_workgroups(w.params.capacity.div_ceil(64), 1, 1);
        }
        queue.submit([enc.finish()]);
        Some(w)
    }
    pub fn tick(&self) -> u32 {
        self.params.tick
    }

    pub fn ask_stats(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, pick: Option<[f32; 2]>) -> bool {
        // Between two halves nothing is being handed over, but swallowed matter may be: count only whole steps.
        if self.stats_back.rx.is_some() || self.halfway {
            return false;
        }
        self.params.pick = pick.unwrap_or([-1e6; 2]);
        self.put(queue, 0);
        let mut enc = device.create_command_encoder(&Default::default());
        self.passes(&mut enc.begin_compute_pass(&Default::default()), Work { slot: 0, turned: 0, parts: &p.count });
        let size = (S_ROWS + self.tree.high() as usize * ROW) as u64 * 4;
        enc.copy_buffer_to_buffer(&self.stats, 0, &self.stats_back.buf, 0, size);
        // Room for the next strays.
        enc.clear_buffer(&self.stats, S_STRAYS as u64 * 4, Some(4));
        enc.clear_buffer(&self.stats, S_MEALS as u64 * 4, Some(8));
        queue.submit([enc.finish()]);
        let tick = (self.age * STEPS_PER_SECOND) as u32;
        self.stats_back.start_part(tick, size);
        true
    }
    /// The latest count, if it has arrived. New and lost species go into the tree of life.
    pub fn stats(&mut self, queue: &wgpu::Queue) -> Option<Stats> {
        let raw = self.stats_back.finish()?;
        let v: Vec<u32> = bytemuck::pod_collect_to_vec(&raw);
        let [counts, cysts] = [0, 1].map(|k| v[S_ROWS..].chunks_exact(ROW).map(|r| r[k]).collect::<Vec<u32>>());
        let strays: Vec<Stray> = v[S_STRAY_GENES..]
            .chunks_exact(4 + size_of::<Genes>() / 4)
            .take(STRAYS.min(v[S_STRAYS] as usize))
            .map(|s| Stray { slot: s[0], genes: bytemuck::pod_read_unaligned(bytemuck::cast_slice(&s[4..])) })
            .collect();
        let age = self.stats_back.tag as f64 / STEPS_PER_SECOND;
        self.tale.owners(&self.tree);
        self.tale.hear(age, &v);
        let news = self.tree.update(age, v[0], v[S_BORN + 4], &counts, &strays, self.room_for_kinds());
        for (slot, genes) in &news {
            self.write_kind(queue, *slot, genes);
        }
        if !news.is_empty() {
            self.relate(queue);
        }
        self.tale.follow(&mut self.tree);
        let sea: Sea = bytemuck::pod_read_unaligned(bytemuck::cast_slice(&v[S_SEA..S_SEA + size_of::<Sea>() / 4]));
        self.breathe([v[S_BORN + 6], v[S_BORN + 7], sea.air_methane]);
        self.dig(&v[S_DUG..S_DUG + 1 + DUG]);
        // Algae give off a gas that smells of the sea. Drops form around it, so a large bloom makes its own clouds.
        self.clouds = 0.14 * (v[11] as f32 / self.recipe.scale.max(1) as f32 / 0.6).clamp(0.0, 1.0);
        Some(Stats {
            tick: self.stats_back.tag,
            alive: v[0],
            carbon: v[1],
            nitrogen: v[2],
            gases: v[3],
            phosphorus: v[8],
            sodium: v[9],
            potassium: v[10],
            oxygen: v[5],
            iron: v[15],
            air: [v[S_BORN + 6], v[S_BORN + 7]],
            free_nitrogen: v[6],
            resting: v[7],
            cysts,
            kinds: [v[11], v[12], v[13], v[14]],
            weight: [v[16], v[17], v[18], v[19]],
            species: counts.iter().filter(|n| **n > 0).count() as u32,
            born: v[S_BORN],
            starved: v[S_BORN + 1],
            eaten: v[S_BORN + 2],
            old: v[S_BORN + 3],
            joined: v[S_BORN + 4],
            mated: v[S_BORN + 5],
            sea,
            silica: v[S_SILICA],
            dissolved_silica: v[S_DISSOLVED],
            lodgers: v[S_LODGERS],
            nearest: (v[4] != u32::MAX).then_some(v[4] & 0xfffff),
        })
    }

    /// Lets the card note what happens to this cell of `Tale::lives` from now on.
    pub fn watch(&mut self, queue: &wgpu::Queue, life: usize) {
        if let Some(place) = self.tale.seat(life) {
            self.tell_seat(queue, place, self.tale.lives[life].seed);
        }
    }
    fn tell_seat(&self, queue: &wgpu::Queue, place: usize, seed: u32) {
        queue.write_buffer(&self.stats, (S_WATCHED + place) as u64 * 4, bytemuck::bytes_of(&seed));
    }
    /// Takes back what was remembered when this world was saved.
    pub fn remember(&mut self, queue: &wgpu::Queue, tale: Tale) {
        self.tale = tale;
        self.fed = self.age;
        self.obey();
        // The ground was laid out without these rules.
        (self.fresh, self.state) = (None, None);
        self.look_up();
        for l in &self.tale.lives {
            if let Some(place) = l.place {
                self.tell_seat(queue, place, l.seed);
            }
        }
        self.seat_pet(queue);
    }
    /// Tells the card about the pet and its children.
    pub fn seat_pet(&self, queue: &wgpu::Queue) {
        let mut seats = [0u32; SEATS - PET];
        if let Some(p) = &self.tale.pet {
            for l in std::iter::once(&p.life).chain(p.kin.iter().map(|k| &k.life)).filter(|l| !l.over) {
                if let Some(n) = l.place.and_then(|n| n.checked_sub(PET)).filter(|n| *n < seats.len()) {
                    seats[n] = l.seed;
                }
            }
        }
        queue.write_buffer(&self.stats, (S_WATCHED + PET) as u64 * 4, bytemuck::cast_slice(&seats));
    }
    pub fn adopt(&mut self, queue: &wgpu::Queue, life: Life, name: String, mother: Option<String>) {
        let age = self.age();
        self.tale.adopt(life, name, mother, age);
        self.seat_pet(queue);
    }

    /// Asks about a cell, and about the water at this place.
    pub fn ask_cell(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, slot: u32, at: [f32; 2]) {
        if self.cell_back.rx.is_some() {
            return;
        }
        let size = size_of::<Cell>() as u64;
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(&self.cells, slot as u64 * size, &self.cell_back.buf, 0, size);
        let inner = SIGNALS as u64 * 4;
        enc.copy_buffer_to_buffer(&self.signals, slot as u64 * inner, &self.cell_back.buf, size, inner);
        let genes = size_of::<Genes>() as u64;
        enc.copy_buffer_to_buffer(&self.species, (TABLE as u64 + slot as u64) * genes, &self.cell_back.buf, size + inner, genes);
        let links = LINKS as u64 * 8;
        enc.copy_buffer_to_buffer(&self.links, slot as u64 * links, &self.cell_back.buf, size + inner + genes, links);
        let [w, h] = self.water_size();
        let patch = (at[1].max(0.0) as u32 / 2).min(h - 1) * w + (at[0].max(0.0) as u32 / 2).min(w - 1);
        enc.copy_buffer_to_buffer(&self.water, self.water_at(patch) * CHANNELS * 4, &self.cell_back.buf, size + inner + genes + links, CHANNELS * 4);
        queue.submit([enc.finish()]);
        self.cell_back.start(slot);
    }
    /// The genes and the brain that a cell was born with. It waits for the card, so it is for rare moments.
    pub fn runner(&self, device: &wgpu::Device, queue: &wgpu::Queue, slot: u32) -> Option<crate::race::Runner> {
        let (g, l) = (size_of::<Genes>() as u64, LINKS as u64 * 8);
        let mut back = Readback::new(device, g + l);
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(&self.species, (TABLE as u64 + slot as u64) * g, &back.buf, 0, g);
        enc.copy_buffer_to_buffer(&self.links, slot as u64 * l, &back.buf, g, l);
        queue.submit([enc.finish()]);
        back.start(slot);
        device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        let raw = back.finish()?;
        let (genes, links) = raw.split_at(g as usize);
        Some(crate::race::Runner { genes: bytemuck::pod_read_unaligned(genes), brain: links.chunks_exact(8).map(|l| bytemuck::pod_read_unaligned(&l[..4])).collect() })
    }
    pub fn cell(&mut self) -> Option<Closeup> {
        let raw = self.cell_back.finish()?;
        let (cell, rest) = raw.split_at(size_of::<Cell>());
        let (signals, rest) = rest.split_at(SIGNALS * 4);
        let (genes, rest) = rest.split_at(size_of::<Genes>());
        let (links, water) = rest.split_at(LINKS * 8);
        let brain = links.chunks_exact(8).map(|l| bytemuck::pod_read_unaligned(&l[..4])).collect();
        let links = links.chunks_exact(8).map(|l| {
            let [x, y]: [u32; 2] = bytemuck::pod_read_unaligned(l);
            let part = |v: u32| v as u16 as i16 as f32 / 32767.0;
            ((x & 127) as usize, (x >> 8 & 63) as usize, part(x >> 16) * 2.0 + part(y) * 0.3)
        });
        Some(Closeup {
            slot: self.cell_back.tag,
            cell: bytemuck::pod_read_unaligned(cell),
            genes: bytemuck::pod_read_unaligned(genes),
            signals: bytemuck::pod_collect_to_vec(signals),
            links: links.filter(|l| l.2 != 0.0).collect(),
            brain,
            water: bytemuck::pod_read_unaligned(water),
        })
    }
}

/// An eater with the enzymes and the size for the most common prey here, and the share of all prey that it can get through to.
/// Plants stay as they are.
fn fitted(mut g: Genes, prey: &[&crate::tree::Line]) -> (Genes, f32) {
    let all = prey.iter().map(|l| l.now).sum::<u32>().max(1) as f32;
    if !matches!(g.kind, 1 | 2) {
        return (g, 1.0);
    }
    let mean = |f: &dyn Fn(&Genes) -> f32| prey.iter().map(|l| f(&l.genes) * l.now as f32).sum::<f32>() / all;
    let walled = mean(&|p| p.want[1]);
    for k in 0..4 {
        if walled > 0.02 && mean(&|p| p.want[1] * p.wall_kinds()[k]) > 0.2 * walled {
            g.cut[k] = g.cut[k].max(0.9);
        }
    }
    g.size = (1.6 * mean(&|p| p.size)).clamp(0.6 * g.size, 1.6 * g.size);
    let bite = crate::body::bite(&g);
    let gets = |p: &Genes| {
        let open: f32 = p.wall_kinds().iter().zip(g.cut).map(|(w, c)| w * c).sum();
        let size = 0.25 * (g.size / p.size.max(40.0)).log2().clamp(-2.0, 1.0);
        ((bite + size) / (crate::body::defence(p) * (1.0 - 0.4 * open)).max(0.05) - 0.5).clamp(0.0, 1.0)
    };
    let luck = mean(&gets);
    (g, luck)
}
