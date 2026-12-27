//! The genes of a cell, to be changed: ideas to start from, all genes in groups, and what a change brings.
use super::*;
use crate::god::Act;
use crate::groups::Group;
use crate::lang::thousands;
use crate::parts::{COPIES, GUESTS, VERSIONS};
use crate::species::{distance, Genes, ORGANELLES, PARTS, SPLIT};
use crate::ui::{faint, icons, icons::Icon, jost, pale, text, way, BONE, GOLD, GOOD, LEFT, MID, RIGHT, TROUBLE};
use egui::{pos2, vec2, Align, Mesh, Pos2, Rect};
use std::f32::consts::TAU;

/// What the player is about to change.
#[derive(Default)]
pub struct Change {
    /// The genes before each step, and the steps that were taken back.
    past: Vec<Genes>,
    future: Vec<Genes>,
    /// A slider or a label is held, so all of its way is one step.
    held: bool,
    pub group: usize,
    /// Whether the whole species gets the new genes.
    whole: bool,
    /// Show the cell as it is while this is true.
    pub before: bool,
}

/// One gene that can be changed, as a share from 0 to 1.
struct Gene {
    group: usize,
    name: &'static str,
    about: &'static str,
    get: fn(&Genes) -> f32,
    set: fn(&mut Genes, f32),
}

/// The groups of genes, the first of which holds ideas.
const GROUPS: [(&str, Icon); 10] = [
    ("Ideas", icons::POWERS),
    ("Shape", icons::SHAPE),
    ("Skin", icons::ONE_CELL),
    ("Moving", icons::WIND),
    ("Eating", icons::GRAIN),
    ("Defence", icons::ROCK),
    ("Senses", icons::EYE),
    ("Cell parts", icons::ORGANELLE),
    ("Hardiness", icons::HEAT),
    ("Children", icons::DIVIDE),
];
/// What the bars at the bottom stand for.
pub(super) const POINTS: [&str; 6] = ["Speed", "Energy need", "Bite", "Protection", "Finding food", "Offspring"];
/// The largest share of the body that one organelle can get.
const LARGEST: f32 = 0.6;

/// Gives one organelle this share of the body and takes it evenly from the others.
pub(super) fn share(genes: &mut Genes, n: usize, v: f32) {
    let rest = 1.0 - genes.want[n];
    let v = v.clamp(0.0, 0.7);
    for (i, w) in genes.want.iter_mut().enumerate() {
        *w = if i == n { v } else if rest > 0.0 { *w * (1.0 - v) / rest } else { (1.0 - v) / (PARTS - 1) as f32 };
    }
}
/// Makes this much of a cell's wall out of one material, and less of the others.
fn wall(g: &mut Genes, n: usize, v: f32) {
    let had = g.wall_kinds();
    let rest: f32 = (0..4).filter(|o| *o != n).map(|o| had[o]).sum();
    let room = 1.0 - v;
    g.walls = std::array::from_fn(|o| if o == n { v } else if rest > 0.001 { had[o] / rest * room } else { room / 3.0 });
}
fn scale(v: f32, a: f32, b: f32) -> f32 {
    (v / a).ln() / (b / a).ln()
}
fn back(t: f32, a: f32, b: f32) -> f32 {
    a * (b / a).powf(t)
}

/// An organelle: small shares get more room on the bar than large ones.
macro_rules! part {
    ($group:expr, $n:expr) => {
        Gene { group: $group, name: ORGANELLES[$n], about: crate::species::JOBS[$n], get: |g| (g.want[$n] / LARGEST).sqrt(), set: |g, v| share(g, $n, v * v * LARGEST) }
    };
}
/// A version of a part, with its words from `parts.rs`.
macro_rules! version {
    ($group:expr, $n:expr, |$g:ident| $place:expr) => {
        Gene { group: $group, name: VERSIONS[$n].name, about: VERSIONS[$n].about, get: |$g| $place, set: |$g, v| $place = v }
    };
}
macro_rules! gene {
    ($group:expr, $name:expr, $about:expr, |$g:ident| $place:expr) => {
        Gene { group: $group, name: $name, about: $about, get: |$g| $place, set: |$g, v| $place = v }
    };
}
const OPENS: &str = "Enzymes that open such walls. Without them, a wall keeps most eaters out";

#[rustfmt::skip]
const GENES: [Gene; 92] = [
    Gene { group: 1, name: "Size", about: "Bigger cells are harder to swallow, but slower and hungrier", get: |g| scale(g.size, 40.0, 1150.0), set: |g, v| g.size = back(v, 40.0, 1150.0) },
    gene!(1, "Long", "Long cells glide faster but turn worse, and are harder to swallow", |g| g.form[0]),
    gene!(1, "Arms", "Arms catch more food and protect, but slow the cell down", |g| g.form[1]),
    gene!(1, "Number of arms", "From three to five", |g| g.form[2]),
    gene!(1, "Bent", "Curved like a banana", |g| g.form[3]),
    Gene { group: 1, name: "Color", about: "The glow. In plants, it is also the color of light that they catch", get: |g| g.hue, set: |g, v| g.hue = v.min(0.999) },
    part!(2, 1),
    Gene { group: 2, name: VERSIONS[5].name, about: VERSIONS[5].about, get: |g| g.wall_kinds()[0], set: |g, v| wall(g, 0, v) },
    Gene { group: 2, name: VERSIONS[6].name, about: VERSIONS[6].about, get: |g| g.wall_kinds()[1], set: |g, v| wall(g, 1, v) },
    Gene { group: 2, name: VERSIONS[7].name, about: VERSIONS[7].about, get: |g| g.wall_kinds()[2], set: |g, v| wall(g, 2, v) },
    Gene { group: 2, name: VERSIONS[8].name, about: VERSIONS[8].about, get: |g| g.wall_kinds()[3], set: |g, v| wall(g, 3, v) },
    version!(2, 0, |g| g.skin[0]),
    version!(2, 1, |g| g.skin[1]),
    version!(2, 2, |g| g.skin[2]),
    version!(2, 3, |g| g.skin[3]),
    version!(2, 4, |g| g.ether),
    version!(2, COPIES + 5, |g| g.kinds[5]),
    gene!(2, "Chalk shell", "Strong armour made of carbon dioxide. It is heavy, so the cell sinks", |g| g.coat[0]),
    gene!(2, "Sunscreen", "Dark pigment against harsh light. It also catches some useful light", |g| g.coat[2]),
    Gene { group: 2, name: "Light skin", about: "Light-catching membranes, as in the first cells that lived from sunlight", get: |g| g.skin_light * 2.0, set: |g, v| g.skin_light = v * 0.5 },
    gene!(2, "Vent skin", "Lives from the chemicals of hot vents, without any light", |g| g.skin_vent),
    part!(3, 20),
    version!(3, COPIES, |g| g.kinds[0]),
    version!(3, COPIES + 1, |g| g.kinds[1]),
    gene!(3, "Tail in front", "Pulls instead of pushing: slower, but it steers better", |g| g.rear),
    part!(3, 21),
    version!(3, COPIES + 2, |g| g.kinds[2]),
    version!(3, COPIES + 3, |g| g.kinds[3]),
    part!(3, 18),
    version!(3, COPIES + 27, |g| g.kinds[27]),
    version!(3, COPIES + 26, |g| g.kinds[26]),
    gene!(3, "Floats", "Gas and oil lift the cell without swimming", |g| g.coat[1]),
    gene!(3, "Stalk", "Holds on to rock or the seabed and filters food from the water", |g| g.coat[3]),
    part!(4, 12),
    gene!(4, "Hunts", "Plants on the left, animals on the right, both in the middle", |g| g.taste),
    part!(4, 10),
    version!(4, COPIES + 18, |g| g.kinds[18]),
    version!(4, COPIES + 19, |g| g.kinds[19]),
    gene!(4, "Pierces", "Drills a hole into others and sucks them out, even larger ones", |g| g.eat[0]),
    gene!(4, "Bursts others", "Its poison makes holes in others nearby, and it drinks what leaks out", |g| g.eat[1]),
    gene!(4, "Bites off pieces", "Takes bites out of others that are too large to swallow", |g| g.eat[2]),
    gene!(4, "Hunts in groups", "Together, several of them bring down much larger prey", |g| g.eat[3]),
    gene!(4, "Digests outside", "Sends its enzymes out to dissolve scraps, as fungi do, and slowly digs into chalk", |g| g.outside),
    version!(4, COPIES + 28, |g| g.leftover),
    version!(4, COPIES + 16, |g| g.kinds[16]),
    gene!(4, "Eats its own", "From half on, an eater also swallows smaller cells of its own species", |g| g.cannibal),
    gene!(4, "Cuts cellulose", OPENS, |g| g.cut[0]),
    gene!(4, "Cuts bacterial mesh", OPENS, |g| g.cut[1]),
    gene!(4, "Cuts chitin", OPENS, |g| g.cut[2]),
    gene!(4, "Cuts glass", OPENS, |g| g.cut[3]),
    gene!(5, "Spikes", "Hard to swallow, and they hurt whoever does. They slow the cell down", |g| g.spikes),
    gene!(5, "Darts", "Shot at strangers that touch it, and at attackers", |g| g.arms[0]),
    gene!(5, "Venom", "Leaks out and hurts strangers nearby. Darts carry more of it", |g| g.arms[1]),
    gene!(5, "Antidote", "Takes the venom of others apart", |g| g.arms[2]),
    gene!(5, "Snap muscles", "Shorten the body in a blink, to get away from an attacker or to leap at prey", |g| g.arms[3]),
    gene!(5, "Alarm light", "Flashes when attacked, which startles the attacker", |g| g.glow),
    part!(5, 19),
    version!(5, GUESTS + 3, |g| g.ill[1]),
    gene!(5, "Skin mark", "Viruses hold on to it. Each virus only fits marks that are like its own", |g| g.ill[0]),
    part!(6, 22),
    version!(6, COPIES + 4, |g| g.kinds[4]),
    version!(6, COPIES + 23, |g| g.kinds[23]),
    version!(6, COPIES + 24, |g| g.kinds[24]),
    version!(6, COPIES + 25, |g| g.kinds[25]),
    gene!(6, "Own smell", "Relatives smell alike and find each other by it. Prey that smells like its hunter often gets away", |g| g.odor),
    part!(7, 8),
    version!(7, COPIES + 8, |g| g.kinds[8]),
    version!(7, GUESTS, |g| g.guest[0]),
    version!(7, GUESTS + 2, |g| g.guest[2]),
    part!(7, 9),
    version!(7, GUESTS + 1, |g| g.guest[1]),
    version!(7, 9, |g| g.nitro),
    version!(7, COPIES + 17, |g| g.kinds[17]),
    version!(7, GUESTS + 6, |g| g.bond[1]),
    version!(7, GUESTS + 7, |g| g.bond[2]),
    version!(7, GUESTS + 8, |g| g.bond[3]),
    version!(7, GUESTS + 9, |g| g.guest[3]),
    part!(7, 2),
    version!(7, COPIES + 6, |g| g.kinds[6]),
    version!(7, COPIES + 7, |g| g.kinds[7]),
    part!(7, 13),
    version!(7, COPIES + 10, |g| g.kinds[10]),
    version!(7, COPIES + 11, |g| g.kinds[11]),
    part!(7, 14),
    version!(7, COPIES + 9, |g| g.kinds[9]),
    Gene { group: 8, name: "Likes warmth", about: "The warmth in which it lives best. The sea is about 20 degrees warm on average", get: |g| scale(g.warm, 0.1, 2.8), set: |g, v| g.warm = back(v, 0.1, 2.8) },
    gene!(8, "Helper proteins", "Keep other proteins in shape in heat and cold", |g| g.helper),
    gene!(8, "DNA repair", "Mends broken DNA, which takes energy", |g| g.repair),
    version!(8, COPIES + 20, |g| g.kinds[20]),
    version!(8, COPIES + 12, |g| g.kinds[12]),
    version!(8, COPIES + 13, |g| g.kinds[13]),
    version!(8, COPIES + 14, |g| g.kinds[14]),
];
/// The rest, which would not fit into the same table without making it hard to read.
#[rustfmt::skip]
const MORE: [Gene; 26] = [
    version!(8, COPIES + 15, |g| g.kinds[15]),
    Gene { group: 9, name: "Lifespan", about: "How long it lives if nobody eats it", get: |g| scale(g.life, 30.0, 5000.0), set: |g, v| g.life = back(v, 30.0, 5000.0) },
    version!(9, COPIES + 21, |g| g.kinds[21]),
    version!(9, COPIES + 22, |g| g.kinds[22]),
    version!(9, GUESTS + 5, |g| g.bond[0]),
    version!(9, GUESTS + 10, |g| g.pact[0]),
    version!(9, GUESTS + 11, |g| g.pact[1]),
    version!(9, GUESTS + 12, |g| g.pact[2]),
    version!(9, GUESTS + 4, |g| g.ill[3]),
    part!(9, 16),
    part!(7, 0),
    part!(7, 3),
    part!(7, 4),
    part!(7, 5),
    part!(7, 6),
    part!(7, 7),
    part!(7, 11),
    part!(7, 15),
    part!(7, 17),
    part!(7, 23),
    gene!(8, "Stands salt", "Pumps and thick fluid against salt water, which draws the water out of other cells", |g| g.sea[0]),
    gene!(8, "Stands pressure", "A stiff inside for the deep, where the weight of the water squeezes other cells", |g| g.sea[1]),
    gene!(5, "Alarm smell", "Whoever is attacked smells of it, and its kin nearby can flee in time", |g| g.sea[2]),
    gene!(2, "Slime mat", "Sticky slime holds relatives together. In a mat they cover each other, but they move slowly", |g| g.sea[3]),
    gene!(4, "Parasite", "Slips into larger cells and lives from their food. A cell like that has to stay small, and can hardly feed itself", |g| g.lodge[0]),
    gene!(6, "Learns quickly", "What went well or badly changes its brain up to three times as fast. Instincts fade sooner, and it costs energy", |g| g.lodge[1]),
];
fn all() -> impl Iterator<Item = &'static Gene> {
    static GENES_: [Gene; 92] = GENES;
    static MORE_: [Gene; 26] = MORE;
    GENES_.iter().chain(MORE_.iter())
}
/// What the player calls a gene that has this place in `Genes`, counted in numbers of 4 bytes.
pub(super) fn name_of(place: usize) -> Option<&'static str> {
    static NAMES: std::sync::OnceLock<Vec<Option<&'static str>>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let plain = crate::species::founders(1, crate::species::Start::Full)[0].genes;
        let numbers = size_of::<Genes>() / 4;
        let with = |n: usize, by: f32| {
            let mut g = plain;
            let all: &mut [f32] = bytemuck::cast_slice_mut(bytemuck::bytes_of_mut(&mut g));
            all[n] = if n == 24 || n == 26 { 200.0 + 400.0 * by } else { 0.2 + 0.4 * by };
            g
        };
        // The gene that grows with this number the most.
        let of = |n: usize| {
            let (a, b) = (with(n, 0.0), with(n, 0.5));
            all().map(|gene| ((gene.get)(&b) - (gene.get)(&a), gene.name)).filter(|x| x.0 > 0.01).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
        };
        (0..numbers).map(|n| if n == 27 || (31..44).contains(&n) { None } else { of(n) }).collect()
    });
    names.get(place).copied().flatten()
}
fn named(name: &str) -> &'static Gene {
    all().find(|g| g.name == name).unwrap()
}
/// All texts of this file that are not in the code as calls, to check their German.
#[cfg(test)]
pub fn texts() -> Vec<&'static str> {
    all().flat_map(|g| [g.name, g.about]).chain(GROUPS.map(|g| g.0)).chain(POINTS).chain(IDEAS.iter().flat_map(|i| [i.name, i.about])).collect()
}
/// The names of all genes with the group they are in, for the search.
pub(super) fn names() -> impl Iterator<Item = (&'static str, usize)> {
    all().map(|g| (g.name, g.group))
}

/// A whole new way to be.
struct Idea {
    name: &'static str,
    about: &'static str,
    icon: Icon,
    color: [u8; 3],
    genes: &'static [(&'static str, f32)],
}
const IDEAS: [Idea; 9] = [
    Idea { name: "A hunter", about: "Big mouth, darts and strong tail", icon: icons::POWERS, color: [255, 98, 192], genes: &[("Food vacuoles", 0.45), ("Lysosomes", 0.4), ("Hunts", 0.95), ("Darts", 0.6), ("Flagella", 0.4), ("Eyespot", 0.2), ("Protein enzymes", 0.8)] },
    Idea { name: "A fortress", about: "Glass, plates and spikes", icon: icons::ROCK, color: [201, 214, 222], genes: &[("Cell wall", 0.55), ("Glass", 1.0), ("Armor plates", 0.9), ("Spikes", 0.6)] },
    Idea { name: "A racer", about: "Long, light and strong-tailed", icon: icons::WIND, color: [111, 195, 255], genes: &[("Long", 0.85), ("Size", 0.35), ("Flagella", 0.55), ("Whip tail", 0.6), ("Cell wall", 0.0)] },
    Idea { name: "A thinker", about: "Sees well and learns from fear", icon: icons::GENES, color: [255, 216, 79], genes: &[("Learns from fear", 1.0), ("Clock for day and night", 1.0), ("Small brain", 0.0), ("Eyespot", 0.28), ("Cup eye", 1.0)] },
    Idea { name: "A drifter in the light", about: "Lives from light and hardly moves", icon: icons::SUN, color: [63, 240, 192], genes: &[("Light skin", 0.9), ("Floats", 0.7), ("Flagella", 0.0), ("Sunscreen", 0.3)] },
    Idea { name: "A survivor", about: "Spores, repair and full stores", icon: icons::CARE, color: [154, 240, 106], genes: &[("Tough spore", 1.0), ("DNA repair", 0.85), ("Helper proteins", 0.7), ("Oil stores", 0.9), ("Nitrogen stores", 0.8), ("Cutting enzymes", 0.8)] },
    Idea { name: "A poisoner", about: "Nobody wants to be near it", icon: icons::DROP, color: [201, 255, 90], genes: &[("Venom", 0.85), ("Antidote", 0.9), ("Bursts others", 0.8), ("Alarm light", 0.8)] },
    Idea { name: "A big family", about: "Small, quick and never alone", icon: icons::DIVIDE, color: [246, 239, 224], genes: &[("Size", 0.28), ("Hasty division", 0.9), ("Lifespan", 0.45), ("Ribosomes", 0.5)] },
    Idea { name: "A good partner", about: "Docks, shares and remembers cheaters", icon: icons::CARE, color: [120, 220, 200], genes: &[("Docks to partners", 0.9), ("Shares", 0.8), ("Remembers cheaters", 0.7)] },
];

/// The value of a gene in the words that fit it.
fn value(gene: &Gene, g: &Genes) -> String {
    match gene.name {
        "Size" => thousands(g.size as u32),
        "Lifespan" => clock(g.life as f64),
        "Likes warmth" => format!("{:.0}°", g.warm * 20.0),
        "Color" => String::new(),
        "Hunts" => if g.taste > 0.6 { tr("Animals") } else if g.taste < 0.4 { tr("Plants") } else { tr("Both") }.into(),
        "Number of arms" => format!("{:.0}", 3.0 + 2.0 * g.form[2]),
        name => match ORGANELLES.iter().position(|o| *o == name) {
            Some(n) if g.want[n] < 0.0995 => super::cell::fine_percent(g.want[n]),
            Some(n) => super::cell::percent(g.want[n]),
            None => super::cell::percent((gene.get)(g)),
        },
    }
}
/// The colour of a body with this gene, as in draw.wgsl.
fn hue(h: f32) -> Color32 {
    let c = [0.0, 0.33, 0.67].map(|k: f32| {
        let c = 0.5 + 0.5 * (TAU * (k + h)).cos();
        ((c * c * 1.3 + 0.02).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8
    });
    Color32::from_rgb(c[0], c[1], c[2])
}

/// The labels around the cell that can be pulled: the gene, the word and the direction.
const PULLS: [(&str, f32); 8] = [("Size", -2.2), ("Long", -1.57), ("Spikes", -0.93), ("Eyespot", -0.3), ("Food vacuoles", 0.33), ("Arms", 1.05), ("Flagella", 2.1), ("Cell wall", 2.75)];

impl App {
    /// The genes that the player wants for this cell, if they differ from what it has.
    pub(super) fn wanted(&self, close: &Closeup) -> Option<Genes> {
        self.menus.wish.filter(|w| w.0 == close.cell.seed).map(|w| w.1)
    }
    /// Takes a step to other genes. While something is held, all of its way is one step.
    fn reshape(&mut self, close: &Closeup, new: Genes, held: bool) {
        let now = self.wanted(close).unwrap_or_else(|| close.genes.tidy());
        let c = &mut self.menus.change;
        if !(held && c.held) {
            c.past.push(now);
            c.future.clear();
        }
        c.held = held;
        self.menus.wish = Some((close.cell.seed, new));
    }
    pub(super) fn forget_change(&mut self) {
        self.menus.wish = None;
        let c = &mut self.menus.change;
        c.past.clear();
        c.future.clear();
    }
    /// One step back in the changes that were not given to the cell yet. Returns whether there was one.
    pub(super) fn unmake(&mut self) -> bool {
        let Some(w) = &mut self.menus.wish else { return false };
        let Some(p) = self.menus.change.past.pop() else { return false };
        self.menus.change.future.push(w.1);
        w.1 = p;
        if self.menus.change.past.is_empty() {
            self.menus.wish = None;
        }
        true
    }
    fn remake(&mut self, close: &Closeup) {
        let now = self.wanted(close).unwrap_or_else(|| close.genes.tidy());
        if let Some(f) = self.menus.change.future.pop() {
            self.menus.change.past.push(now);
            self.menus.wish = Some((close.cell.seed, f));
        }
    }

    /// The tab with all genes, in the panel beside the cell.
    pub(super) fn change(&mut self, k: &mut Kit, close: &Closeup, area: Rect) {
        // Changes belong to one cell, and are gone when another one is looked at.
        if self.menus.wish.is_some_and(|w| w.0 != close.cell.seed) {
            self.forget_change();
        }
        if !k.ui.input(|i| i.pointer.any_down()) {
            self.menus.change.held = false;
        }
        let own = close.genes.tidy();
        let g = self.wanted(close).unwrap_or(own);
        // The groups in two rows.
        let each = (area.width() - 4.0 * 6.0) / 5.0;
        for (n, (name, icon)) in GROUPS.into_iter().enumerate() {
            let r = Rect::from_min_size(area.min + vec2((each + 6.0) * (n % 5) as f32, 66.0 * (n / 5) as f32), vec2(each, 60.0));
            if k.tile(("genes of", n), r, icon, tr(name), self.menus.change.group == n, None).clicked() {
                self.menus.change.group = n;
            }
            // A dot where something was changed.
            if n > 0 && all().any(|e| e.group == n && ((e.get)(&g) - (e.get)(&own)).abs() > 0.02) {
                k.dot(r.right_top() + vec2(-12.0, 12.0), 4.5, GOLD);
            }
        }
        let low = 254.0;
        let list = Rect::from_min_max(pos2(area.left(), area.top() + 142.0), pos2(area.right() + 8.0, area.bottom() - low));
        let group = self.menus.change.group;
        let mut new: Option<(Genes, bool)> = None;
        if group == 0 {
            self.ideas(k, list, &g, &mut new);
        } else {
            k.scroll(("genes", group), list, |k, r| {
                let mut y = r.top();
                for e in all().filter(|e| e.group == group) {
                    y = gene_row(k, e, &g, &own, Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 0.0)), &mut new) + 8.0;
                }
                if group == 6 {
                    y = switches(k, &g, pos2(r.left() + 12.0, y + 8.0), r.width() - 24.0);
                }
                y
            });
        }
        if let Some((n, held)) = new {
            self.reshape(close, n, held);
        }
        self.forecast(k, close, &g, &own, Rect::from_min_max(pos2(area.left(), area.bottom() - low + 12.0), area.max));
    }

    fn ideas(&mut self, k: &mut Kit, r: Rect, g: &Genes, new: &mut Option<(Genes, bool)>) {
        let half = (r.width() - 8.0 - 10.0) / 2.0;
        k.scroll("ideas", r, |k, r| {
            let y = k.lines(r.min + vec2(2.0, 0.0), r.width() - 8.0, tr("Start from an idea, and change the rest as you like. Nothing happens to the cell before you give it the genes."), text(17.0), SOFT, Align::Min).bottom() + 12.0;
            for (n, i) in IDEAS.iter().enumerate() {
                let c = Rect::from_min_size(pos2(r.left() + (half + 8.0) * (n % 2) as f32, y + 85.0 * (n / 2) as f32), vec2(half, 78.0));
                k.plate(c, 17.0);
                let [red, green, blue] = i.color;
                let a = k.entry(("idea", n), c, Some(i.icon), tr(i.name), tr(i.about), Some(Color32::from_rgb(red, green, blue)));
                if a.clicked() {
                    let mut g = *g;
                    for (name, v) in i.genes {
                        (named(name).set)(&mut g, *v);
                    }
                    *new = Some((g, false));
                }
            }
            y + 85.0 * IDEAS.len().div_ceil(2) as f32
        });
    }

    /// What the change brings, and the buttons to try, keep or drop it.
    fn forecast(&mut self, k: &mut Kit, close: &Closeup, g: &Genes, own: &Genes, r: Rect) {
        let c = &close.cell;
        let new = g.tidy();
        let changed = self.menus.wish.is_some();
        k.line(vec![r.left_top(), r.right_top()], 1.0, pale(0.18));
        let (now, then) = (crate::body::points(own), crate::body::points(&new));
        let half = (r.width() - 22.0) / 2.0;
        for (n, name) in POINTS.into_iter().enumerate() {
            let at = pos2(r.left() + (half + 22.0) * (n / 3) as f32, r.top() + 22.0 + 26.0 * (n % 3) as f32);
            k.fitted(at, LEFT, tr(name), 16.0, 108.0, SOFT);
            let b = Rect::from_min_size(at + vec2(112.0, -3.5), vec2(half - 112.0 - 38.0, 7.0));
            k.meter(b, then[n] / 100.0, BONE);
            let d = (then[n] - now[n]).round();
            // Needing less energy is good, and more of everything else is.
            if d != 0.0 {
                let good = (d > 0.0) != (n == 1);
                let (x0, x1) = (b.left() + b.width() * now[n].min(then[n]) / 100.0, b.left() + b.width() * now[n].max(then[n]) / 100.0);
                k.ui.painter().rect_filled(Rect::from_min_max(pos2(x0, b.top()), pos2(x1, b.bottom())), 2.0, if good { GOOD } else { TROUBLE });
                k.plain(pos2(at.x + half, at.y), RIGHT, format!("{}{:.0}", if d > 0.0 { "+" } else { "\u{2212}" }, d.abs()), text(16.0), if good { GOOD } else { TROUBLE });
            }
        }
        // What it turns into, in words.
        let y = r.top() + 100.0;
        let founder = self.live.as_ref().and_then(|l| l.world.tree.lines.iter().find(|l| l.slot == c.species)).map(|l| l.genes);
        let (dna, had) = (new.genome(), own.genome());
        let line = if !changed {
            fill("{} pieces of DNA. The more it has, the longer dividing takes.", &[&dna])
        } else if new.kind != own.kind {
            fill("Its way of life becomes: {}. ", &[&tr(Group::likely(&new).name())])
        } else if founder.is_some_and(|f| distance(&f, &new) >= SPLIT) {
            tr("It starts a new species. ").to_string()
        } else {
            tr("It stays in its species.").to_string()
        };
        k.fitted(pos2(r.left(), y), LEFT, line.trim(), 17.0, r.width() - if changed { 130.0 } else { 0.0 }, BONE);
        if changed {
            k.plain(pos2(r.right(), y), RIGHT, fill("DNA: {} to {}", &[&had, &dna]), text(16.0), if dna > had { TROUBLE } else { SOFT });
        }
        // The steps.
        let y = r.top() + 118.0;
        let c5 = (r.width() - 18.0) / 4.0;
        let spot = |n: usize| Rect::from_min_size(pos2(r.left() + (c5 + 6.0) * n as f32, y), vec2(c5, 40.0));
        let undo = k.button("undo", spot(0), Some(icons::UNDO), tr("Undo"), false).clicked();
        let redo = k.button("redo", spot(1), Some(icons::RIGHT), tr("Redo"), false).clicked();
        let before = k.button("before", spot(2), Some(icons::EYE), tr("Before"), self.menus.change.before).on_hover_text(tr("Hold it to see the cell as it is now"));
        let dice = k.button("surprise", spot(3), Some(icons::DICE), tr("Surprise"), false).on_hover_text(tr("A few random changes")).clicked();
        self.menus.change.before = before.is_pointer_button_down_on();
        let y = y + 48.0;
        // Who gets them.
        let who = Rect::from_min_size(pos2(r.left(), y), vec2(r.width() * 0.44, 48.0));
        k.plate(who, 24.0);
        let whole = self.menus.change.whole;
        for (n, t) in [tr("This cell"), tr("Whole species")].into_iter().enumerate() {
            let b = Rect::from_min_size(who.min + vec2(3.0 + (who.width() / 2.0 - 3.0) * n as f32, 3.0), vec2(who.width() / 2.0 - 3.0, 42.0));
            if k.button(("for whom", n), b, None, t, whole == (n == 1)).clicked() {
                self.menus.change.whole = n == 1;
            }
        }
        let give = Rect::from_min_max(pos2(who.right() + 8.0, y), pos2(r.right() - 54.0, y + 48.0));
        let apply = k.button("give genes", give, Some(icons::GENES), tr("Give the new genes"), changed).on_hover_text(tr("The cell rebuilds itself bit by bit, as its old parts wear out.")).clicked();
        let keep = k.small("keep genes", pos2(r.right() - 24.0, y + 24.0), 24.0, icons::SAVE, false, tr("Keep these genes in the gene bank")).clicked();
        let note = if changed { tr("Drag the labels around the cell, too. The cell shows how it will look.") } else { tr("Drag the labels around the cell to change it, or pick a group above.") };
        k.fitted(pos2(r.center().x, r.bottom() - 9.0), MID, note, 16.5, r.width(), SOFT);
        if undo && !self.unmake() {
            self.tell(tr("There is nothing to take back"), SOFT);
        }
        if redo {
            self.remake(close);
        }
        if dice {
            let mut roll = crate::species::Dice(save::now() as u32 ^ (k.time * 1000.0) as u32);
            let mut g = *g;
            for _ in 0..5 {
                let n = (roll.roll() * all().count() as f32) as usize;
                if let Some(e) = all().nth(n).filter(|e| !locked(e, &g)) {
                    (e.set)(&mut g, roll.roll());
                }
            }
            self.reshape(close, g, false);
        }
        if keep {
            self.keep_these(new);
        }
        if apply {
            match (changed, self.who()) {
                (true, Some(w)) => {
                    let whole = self.menus.change.whole;
                    self.act(if whole { Act::Reform(w, new) } else { Act::Edit(w, new) });
                    self.menus.hud.undo = (!whole).then_some(super::sea::Undo::Genes(w, *own));
                    self.forget_change();
                    self.tell(if whole { tr("The whole species has its new genes") } else { tr("It has its new genes") }, BONE);
                }
                _ => self.tell(tr("Change something first"), SOFT),
            }
        }
    }

    /// The cell with its new genes, over the real one, and the labels around it that can be pulled.
    pub(super) fn pulls(&mut self, k: &mut Kit, close: &Closeup, at: Pos2, radius: f32) {
        let own = close.genes.tidy();
        let g = self.wanted(close).unwrap_or(own);
        let looks = self.menus.wish.is_some() && !self.menus.change.before;
        if looks {
            self.pose(0, g.tidy(), close.cell.seed);
            if let Some(p) = &self.menus.portraits[0] {
                // The other cell would shine through at the edge.
                k.glow(at, vec2(radius * 1.9, radius * 1.9), faint(INK, 0.96), Color32::TRANSPARENT);
                p.float(k, at, radius / 0.62, 0.86);
            }
        }
        let mut new = None;
        for (name, a) in PULLS {
            let e = named(name);
            let v = (e.get)(&g).clamp(0.0, 1.0);
            let from = at + way(a) * radius * 1.12;
            let (near, far) = (radius * 1.22, radius * 1.22 + 96.0);
            let p = at + way(a) * (near + (far - near) * v);
            let id = egui::Id::unique(("pull", name));
            let t = tr(e.name);
            let wide = k.wide(t, text(17.0)) + 30.0;
            let side = if way(a).x.abs() < 0.2 { 0.0 } else { way(a).x.signum() };
            let label = Rect::from_center_size(p + vec2(side * (wide / 2.0 + 20.0), if side == 0.0 { -28.0 } else { 0.0 }), vec2(wide, 32.0));
            let hit = label.union(Rect::from_center_size(p, vec2(34.0, 34.0)));
            k.solid.push(hit);
            let r = k.ui.interact(hit, id, egui::Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::Grab).on_hover_text(tr(e.about));
            let warm = k.ui.ctx().animate_bool_with_time(id.with("warm"), r.hovered() || r.dragged(), 0.15);
            k.line(vec![from, at + way(a) * far], 1.5, pale(0.25 + 0.2 * warm));
            k.line(vec![from, p], 2.5, faint(BONE, 0.7 + 0.3 * warm));
            let old = (e.get)(&own).clamp(0.0, 1.0);
            if (old - v).abs() > 0.02 {
                k.dot(at + way(a) * (near + (far - near) * old), 4.0, GOLD);
            }
            k.dot(p, 10.0 + 3.0 * warm, BONE);
            k.ring(p, 10.0 + 3.0 * warm, 2.0, INK);
            k.ui.painter().rect_filled(label, 16.0, faint(Color32::from_rgb(7, 22, 34), 0.88));
            k.plain(label.center(), MID, t, text(17.0), faint(BONE, 0.85 + 0.15 * warm));
            if r.dragged() {
                let d = r.drag_delta();
                if d != egui::Vec2::ZERO {
                    let to = (v + (d.x * way(a).x + d.y * way(a).y) / (far - near)).clamp(0.0, 1.0);
                    let mut g = g;
                    (e.set)(&mut g, to);
                    new = Some(g);
                }
            }
        }
        if let Some(g) = new {
            self.reshape(close, g, true);
        }
    }
}

/// Whether a part can only come with a guest that moves in.
fn locked(e: &Gene, g: &Genes) -> bool {
    e.name == ORGANELLES[8] && g.want[8] <= 0.0 || e.name == ORGANELLES[9] && g.want[9] <= 0.0
}

fn v_on(e: &Gene, g: &Genes) -> bool {
    (e.get)(g) > 0.0
}

/// What a gene costs this cell right now, worked out with the numbers of the simulation. Parts of the body have no such price:
/// they take room from each other.
fn price(e: &Gene, g: &Genes) -> Option<String> {
    if ORGANELLES.contains(&e.name) || ["Size", "Color", "Hunts", "Likes warmth"].contains(&e.name) || !v_on(e, g) {
        return None;
    }
    let mut without = *g;
    (e.set)(&mut without, if e.name == "Lifespan" { 0.45 } else { 0.0 });
    let part = |a: f32, b: f32| ((a / b - 1.0) * 100.0).round() as i32;
    let (slower, hungrier) = (part(crate::body::slowed(&without), crate::body::slowed(g)), part(crate::body::upkeep(g), crate::body::upkeep(&without)));
    (slower != 0 || hungrier != 0).then(|| fill("Costs this cell now: growth {} %, energy need {} %", &[&signed(slower), &signed(hungrier)]))
}
fn signed(v: i32) -> String {
    if v < 0 { format!("\u{2212}{}", -v) } else { format!("+{v}") }
}

/// One gene with its slider. Returns where it ends.
fn gene_row(k: &mut Kit, e: &Gene, g: &Genes, own: &Genes, r: Rect, new: &mut Option<(Genes, bool)>) -> f32 {
    let about = if v_on(e, g) && [GUESTS, GUESTS + 2].iter().any(|n| VERSIONS[*n].name == e.name) && g.want[8] <= 0.0 {
        tr("Hydrogenosomes and mitosomes need mitochondria, or they do nothing.")
    } else if v_on(e, g) && VERSIONS[GUESTS + 1].name == e.name && g.want[9] <= 0.0 {
        tr("Chromatophores need chloroplasts, or they do nothing.")
    } else {
        tr(e.about)
    };
    let about = k.ui.painter().layout(about.to_string(), text(15.5), SOFT, r.width() - 28.0);
    let mut more: Vec<_> = crate::why::lines(e.name).collect();
    more.extend(price(e, g).map(|t| (t, faint(BONE, 0.6))));
    let more: Vec<_> = more.into_iter().map(|(t, color)| (k.ui.painter().layout(t, text(15.5), color, r.width() - 28.0), color)).collect();
    let high = 38.0 + about.size().y + more.iter().map(|m| m.0.size().y + 4.0).sum::<f32>() + if locked(e, g) { 50.0 } else { 34.0 };
    let r = Rect::from_min_size(r.min, vec2(r.width(), high));
    k.plate(r, 17.0);
    let (v, old) = ((e.get)(g).clamp(0.0, 1.0), (e.get)(own).clamp(0.0, 1.0));
    let there = v > 0.001;
    k.plain(r.min + vec2(14.0, 21.0), LEFT, tr(e.name), text(18.0), if there { BONE } else { faint(BONE, 0.75) });
    let mut low = r.top() + 36.0 + about.size().y + 4.0;
    k.ui.painter().galley(r.min + vec2(14.0, 36.0), about, SOFT);
    for (line, color) in more {
        let high = line.size().y;
        k.ui.painter().galley(pos2(r.left() + 14.0, low), line, color);
        low += high + 4.0;
    }
    let y = r.bottom() - 18.0;
    if locked(e, g) {
        let y = r.bottom() - 28.0;
        let t = tr("Let a guest move in");
        let b = Rect::from_min_size(pos2(r.left() + 14.0, y - 17.0), vec2(k.need(true, t), 32.0));
        if k.button(("guest", e.name), b, Some(icons::PLACE), t, false).on_hover_text(tr("In the wild, these only come from cells that were swallowed or slipped in, and stayed.")).clicked() {
            let mut g = *g;
            (e.set)(&mut g, 0.42);
            *new = Some((g, false));
        }
        return r.bottom();
    }
    k.plain(r.right_top() + vec2(-14.0, 21.0), RIGHT, value(e, g), text(17.0), if (v - old).abs() > 0.004 { GOLD } else { SOFT });
    let bar = Rect::from_min_max(pos2(r.left() + 24.0, y - 12.0), pos2(r.right() - 24.0, y + 12.0));
    if e.name == "Color" {
        let mut m = Mesh::default();
        for n in 0..=24u32 {
            let t = n as f32 / 24.0;
            for y in [y - 8.0, y + 8.0] {
                m.colored_vertex(pos2(bar.left() + bar.width() * t, y), hue(t));
            }
            if n > 0 {
                m.add_triangle(n * 2 - 2, n * 2 - 1, n * 2);
                m.add_triangle(n * 2 - 1, n * 2 + 1, n * 2);
            }
        }
        k.add(m);
    }
    if let Some(t) = k.slide(("gene", e.name), bar, v, ((v - old).abs() > 0.01).then_some(old)).filter(|t| (t - v).abs() > 0.002) {
        let mut g = *g;
        (e.set)(&mut g, t);
        *new = Some((g, true));
    }
    r.bottom()
}

/// What its gene switches do, in words.
fn switches(k: &Kit, g: &Genes, at: Pos2, wide: f32) -> f32 {
    k.plain(at + vec2(0.0, 12.0), LEFT, tr("Gene switches"), jost(21.0), BONE);
    let on: Vec<_> = g.switches.iter().filter(|s| s.signal != 0.0 && s.change.abs() > 0.05).collect();
    let mut y = at.y + 40.0;
    if on.is_empty() {
        k.plain(pos2(at.x, y), LEFT, tr("none yet"), text(17.0), SOFT);
        y += 26.0;
    }
    for s in on {
        let (signal, part) = (super::cell::signal_name(s.signal.abs() as usize - 1), tr(ORGANELLES[(s.part as usize).min(PARTS - 1)]));
        let line = match (s.signal > 0.0, s.change > 0.0) {
            (true, true) => fill("{} high: more {}", &[&signal, &part]),
            (true, false) => fill("{} high: less {}", &[&signal, &part]),
            (false, true) => fill("{} low: more {}", &[&signal, &part]),
            (false, false) => fill("{} low: less {}", &[&signal, &part]),
        };
        k.fitted(pos2(at.x, y), LEFT, &line, 17.0, wide, SOFT);
        y += 26.0;
    }
    y
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genes_have_names_of_their_own_and_ideas_use_them() {
        let names: Vec<_> = all().map(|g| g.name).collect();
        for (n, name) in names.iter().enumerate() {
            assert!(!names[..n].contains(name), "twice: {name}");
        }
        for i in &IDEAS {
            i.genes.iter().for_each(|g| assert!(names.contains(&g.0), "{}", g.0));
        }
        PULLS.iter().for_each(|p| assert!(names.contains(&p.0)));
        ORGANELLES.iter().for_each(|o| assert!(names.contains(o), "no way to change {o}"));
        VERSIONS.iter().for_each(|v| assert!(names.contains(&v.name), "no way to change {}", v.name));
        names.iter().for_each(|n| assert!(crate::why::why(n).is_some(), "no word on what speaks for {n} and against it"));
    }

    #[test]
    fn what_is_set_is_there() {
        let g = crate::species::founders(3, Start::Full)[2].genes;
        for e in all() {
            let mut n = g;
            (e.set)(&mut n, 0.5);
            assert!(((e.get)(&n) - 0.5).abs() < 0.01, "{}: {}", e.name, (e.get)(&n));
        }
    }

    #[test]
    fn shares_always_make_one_body() {
        let mut g = crate::species::founders(3, Start::Full)[1].genes;
        for (n, v) in [(9, 0.6), (12, 0.0), (3, 0.31), (9, 0.0), (20, 0.7)] {
            share(&mut g, n, v);
            assert!((g.want.iter().sum::<f32>() - 1.0).abs() < 1e-4);
            assert!((g.want[n] - v).abs() < 1e-5);
        }
    }
}
