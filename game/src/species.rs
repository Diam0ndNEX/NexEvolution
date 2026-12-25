//! The founders of a world: what their genes ask for and how their signals are wired.
use bytemuck::{Pod, Zeroable};

pub const PARTS: usize = 24;
/// In the same order as the numbers in common.wgsl.
pub const ORGANELLES: [&str; PARTS] = [
    "Cell membrane",
    "Cell wall",
    "Nucleus",
    "Nucleolus",
    "Ribosomes",
    "Rough ER",
    "Smooth ER",
    "Golgi",
    "Mitochondria",
    "Chloroplasts",
    "Lysosomes",
    "Peroxisomes",
    "Food vacuoles",
    "Storage vacuole",
    "Water pump",
    "Proteasomes",
    "Centrosome",
    "Microtubules",
    "Actin",
    "Tough filaments",
    "Flagella",
    "Cilia",
    "Eyespot",
    "Ion pumps",
];
/// What each organelle does for the cell, shown in the inspector.
pub const JOBS: [&str; PARTS] = [
    "Lets oxygen and water through, holds everything else in",
    "Stiff shell that resists bursting and being swallowed",
    "Keeps the DNA safe and copies its genes into RNA",
    "Makes new ribosomes, inside the nucleus",
    "Read RNA and string amino acids into proteins",
    "Folds new proteins into shape",
    "Turns sugar into the fats that membranes are made of",
    "Sorts proteins and packs them into vesicles",
    "Burn fuel with oxygen for most of the cell's energy",
    "Turn light, water and carbon dioxide into sugar and oxygen",
    "Digest food and worn-out parts",
    "Destroy harmful peroxide and break down fat",
    "Wrap around swallowed food",
    "Stores fat, starch and water for hard times",
    "Contractile vacuole: squeezes out water that seeps in",
    "Shred damaged proteins so they can be used again",
    "Builds the spindle that pulls the DNA copies apart",
    "Tracks on which vesicles travel through the cell",
    "Thin fibres that move the skin and grip prey",
    "Ropes that keep the cell from tearing",
    "Long whips for fast swimming, at a high cost",
    "Short hairs for turning and gentle swimming",
    "Senses where the light comes from",
    "Push sodium out and potassium in, which makes the voltage",
];
const MEMBRANE: u32 = 1 << 0;
const RIBOSOMES: u32 = 1 << 4;
/// No cell can live without these.
pub const ESSENTIAL: u32 = MEMBRANE | RIBOSOMES;

/// Which organelles the first cells of a world have.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Start {
    /// Simple cells like the first life on Earth: a membrane, ribosomes and loose DNA.
    Early,
    Full,
    /// One bit for each organelle that is allowed.
    Pick(u32),
}
pub const LINKS: usize = 128;
/// How many species can live at the same time.
pub const TABLE: usize = 512;
/// How far genes may drift before a cell counts as another species. The same number is in life.wgsl.
pub const SPLIT: f32 = 0.35;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Plant,
    Grazer,
    Hunter,
    Simple,
}
impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Plant, Kind::Grazer, Kind::Hunter, Kind::Simple];
    pub fn name(self) -> &'static str {
        match self {
            Kind::Plant => "Plant-like",
            Kind::Grazer => "Grazer",
            Kind::Hunter => "Hunter",
            Kind::Simple => "Simple cell",
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, PartialEq, Debug)]
pub struct Genes {
    pub want: [f32; PARTS],
    pub size: f32,
    pub hue: f32,
    pub life: f32,
    pub kind: u32,
    /// Light-catching membranes, as in the first cells that lived from sunlight.
    pub skin_light: f32,
    pub skin_vent: f32,
    /// What an eater hunts: plants below a half, grazers above.
    pub taste: f32,
    /// In the table of species: the slot of the parent species, or -1.
    pub home: f32,
    /// See `Switch`.
    pub switches: [Switch; 3],
    /// The warmth it is made for. 1 is the average sea.
    pub warm: f32,
    /// Proteins that keep others in shape in heat and cold, from 0 to 1.
    pub helper: f32,
    /// Effort for mending DNA, from 0 to 1.
    pub repair: f32,
    /// Light that startles an attacker, from 0 to 1.
    pub glow: f32,
    /// Darts, venom, antidote and snap muscles, each from 0 to 1.
    pub arms: [f32; 4],
    /// The shape at rest: how long, how large its arms, how many of them, how bent. Each from 0 to 1.
    pub form: [f32; 4],
    /// Chalk shell, floats, sunscreen and stalk.
    pub coat: [f32; 4],
    /// Where the tail sits: 0 behind, 1 in front.
    pub rear: f32,
    /// For later genes.
    pub room: [f32; 3],
}
/// How many bytes of the genes came before the switches, as in saves of version 2.
pub const OLDER_GENES: usize = 128;

/// Makes a cell build more or less of one organelle while a signal is strong or weak enough.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, PartialEq, Debug)]
pub struct Switch {
    /// The number of the signal + 1, below zero if a low signal turns it on, or 0 for no switch.
    pub signal: f32,
    pub from: f32,
    pub part: f32,
    /// In doublings: 1 is twice as much, -1 is half.
    pub change: f32,
}
impl Switch {
    pub const NONE: Self = Self { signal: 0.0, from: 0.0, part: 0.0, change: 0.0 };
    const fn below(signal: usize, from: f32, part: usize, change: f32) -> Self {
        Self { signal: -(signal as f32 + 1.0), from, part: part as f32, change }
    }
    fn tidy(self) -> Self {
        let ok = [self.signal, self.from, self.part, self.change].iter().all(|v| v.is_finite()) && self.signal.abs() >= 1.0;
        if !ok {
            return Self::NONE;
        }
        Self { signal: self.signal.trunc().clamp(-43.0, 43.0), from: self.from.clamp(-1.0, 1.0), part: self.part.trunc().clamp(0.0, PARTS as f32 - 1.0), change: self.change.clamp(-2.0, 2.0) }
    }
}
/// How cells react that were saved before they could.
pub const PLAIN: Reactions = Reactions { switches: [Switch::NONE; 3], warm: 1.0, helper: 0.15, repair: 0.3, glow: 0.0, arms: [0.0; 4], form: [0.0; 4], coat: [0.0; 4], rear: 0.0, room: [0.0; 3] };
/// The end of `Genes`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Reactions {
    pub switches: [Switch; 3],
    pub warm: f32,
    pub helper: f32,
    pub repair: f32,
    pub glow: f32,
    pub arms: [f32; 4],
    pub form: [f32; 4],
    pub coat: [f32; 4],
    pub rear: f32,
    pub room: [f32; 3],
}
impl Genes {
    /// Makes genes livable, whatever was asked for: every cell needs a membrane and ribosomes, all shares
    /// together make one body, and the way of life follows from the parts. The end of `mutate` in life.wgsl
    /// does the same.
    pub fn tidy(mut self) -> Self {
        let number = |v: f32| if v.is_finite() { v } else { 0.0 };
        self.want = self.want.map(|w| number(w).clamp(0.0, 1.0));
        self.want[0] = self.want[0].max(0.05);
        self.want[4] = self.want[4].max(0.04);
        let total: f32 = self.want.iter().sum();
        self.want.iter_mut().for_each(|w| *w /= total);
        self.size = number(self.size).clamp(40.0, 1150.0);
        self.hue = number(self.hue).rem_euclid(1.0);
        self.life = number(self.life).clamp(30.0, 5000.0);
        self.skin_light = number(self.skin_light).clamp(0.0, 0.5);
        self.skin_vent = number(self.skin_vent).clamp(0.0, 1.0);
        self.taste = number(self.taste).clamp(0.0, 1.0);
        self.kind = if self.want[12] > 0.03 && self.want[10] > 0.03 {
            if self.taste > 0.5 { 2 } else { 1 }
        } else if self.want[9] > 0.01 {
            0
        } else {
            3
        };
        self.switches = self.switches.map(Switch::tidy);
        self.warm = number(self.warm).clamp(0.4, 2.0);
        self.helper = number(self.helper).clamp(0.0, 1.0);
        self.repair = number(self.repair).clamp(0.0, 1.0);
        self.glow = number(self.glow).clamp(0.0, 1.0);
        self.arms = self.arms.map(|v| number(v).clamp(0.0, 1.0));
        self.form = self.form.map(|v| number(v).clamp(0.0, 1.0));
        self.coat = self.coat.map(|v| number(v).clamp(0.0, 1.0));
        self.rear = number(self.rear).clamp(0.0, 1.0);
        self.room = self.room.map(number);
        self.home = -1.0;
        self
    }
}

pub struct Founder {
    pub name: String,
    pub genes: Genes,
    pub links: Vec<[u32; 2]>,
}

/// A small repeatable random source.
pub struct Dice(pub u32);
impl Dice {
    pub fn roll(&mut self) -> f32 {
        let s = self.0.wrapping_mul(747796405).wrapping_add(2891336453);
        let w = ((s >> ((s >> 28) + 4)) ^ s).wrapping_mul(277803737);
        self.0 = (w >> 22) ^ w;
        (self.0 >> 8) as f32 / 16777216.0
    }
}

fn name(d: &mut Dice) -> String {
    const A: [&str; 16] = ["Lumi", "Vela", "Nyxo", "Aure", "Coro", "Thalo", "Miro", "Phae", "Oru", "Zeli", "Kyma", "Ruba", "Elio", "Sira", "Dino", "Hydra"];
    const B: [&str; 12] = ["monas", "phora", "cella", "spira", "theca", "plax", "nema", "cystis", "gyra", "morpha", "saria", "derma"];
    format!("{}{}", A[(d.roll() * 16.0) as usize % 16], B[(d.roll() * 12.0) as usize % 12])
}

/// A name for a new species. It keeps the first word of its parent, unless it changed its way of life.
pub fn descendant_name(parent: &str, new_life: bool, seed: u32, taken: impl Fn(&str) -> bool) -> String {
    const LAST: [&str; 48] = [
        "alba", "rubra", "viridis", "aurea", "minor", "major", "gracilis", "robusta", "velox", "lenta", "profunda", "alta", "pallida", "nigra", "lucens", "ornata", "simplex", "nova", "vaga", "ferox", "mitis", "rapax",
        "tenuis", "crassa", "maritima", "borealis", "australis", "cava", "rotunda", "elegans", "vivax", "parva", "magna", "serena", "ignea", "glacialis", "mira", "audax", "fulgens", "tarda", "levis", "densa", "vera", "bella",
        "callida", "umbra", "solaris", "salina",
    ];
    let mut d = Dice(seed.wrapping_mul(2654435761));
    let first = if new_life { name(&mut d) } else { parent.split(' ').next().unwrap_or("Vita").to_string() };
    for _ in 0..40 {
        let n = format!("{first} {}", LAST[(d.roll() * 48.0) as usize % 48]);
        if !taken(&n) {
            return n;
        }
    }
    (2..).map(|k| format!("{first} {} {k}", LAST[(d.roll() * 48.0) as usize % 48])).find(|n| !taken(n)).unwrap()
}

/// How different two sets of genes are. The graphics card uses the same sum, `far` in life.wgsl.
pub fn distance(a: &Genes, b: &Genes) -> f32 {
    let parts: f32 = a.want.iter().zip(&b.want).map(|(a, b)| (a - b).abs()).sum();
    let life = if a.kind == b.kind { 0.0 } else { 0.15 };
    let react = a.switches.iter().zip(&b.switches).map(|(a, b)| 0.04 * (a.change - b.change).abs()).sum::<f32>() + 0.15 * (a.warm - b.warm).abs() + 0.06 * ((a.helper - b.helper).abs() + (a.repair - b.repair).abs())
        + 0.06 * (a.arms.iter().zip(&b.arms).map(|(a, b)| (a - b).abs()).sum::<f32>() + (a.glow - b.glow).abs())
        + 0.06 * (a.form.iter().chain(&a.coat).zip(b.form.iter().chain(&b.coat)).map(|(a, b)| (a - b).abs()).sum::<f32>() + (a.rear - b.rear).abs());
    parts + react + 0.5 * (a.size.max(1.0) / b.size.max(1.0)).ln().abs() + 0.5 * ((a.skin_light - b.skin_light).abs() + (a.skin_vent - b.skin_vent).abs()) + life
}

fn link(from: u32, to: u32, w: f32) -> [u32; 2] {
    let s = ((w / 2.0).clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16 as u32;
    [from | (to << 8) | (s << 16), 0]
}

/// Shares of the body for each organelle, in the order of `ORGANELLES`.
#[rustfmt::skip]
const PLANS: [(Kind, usize, f32, [f32; PARTS]); 5] = [
    //                          skin  wall  nucl  nlus  ribo  rER   sER   golg  mito  chlo  lyso  pero  food  stor  pump  prot  cent  tubu  acti  fila  flag  cili  eye   ions
    (Kind::Plant,  6, 260.0, [ 0.10, 0.13, 0.08, 0.02, 0.12, 0.06, 0.05, 0.04, 0.06, 0.18, 0.01, 0.02, 0.00, 0.05, 0.01, 0.01, 0.00, 0.02, 0.01, 0.01, 0.03, 0.00, 0.01, 0.03]),
    (Kind::Grazer, 4, 520.0, [ 0.12, 0.00, 0.08, 0.02, 0.12, 0.07, 0.05, 0.05, 0.11, 0.00, 0.12, 0.02, 0.06, 0.02, 0.03, 0.01, 0.01, 0.03, 0.06, 0.02, 0.04, 0.02, 0.01, 0.04]),
    (Kind::Hunter, 3, 980.0, [ 0.12, 0.00, 0.08, 0.02, 0.12, 0.07, 0.05, 0.05, 0.15, 0.00, 0.07, 0.02, 0.04, 0.02, 0.03, 0.01, 0.01, 0.03, 0.05, 0.03, 0.07, 0.01, 0.01, 0.04]),
    (Kind::Simple, 6, 110.0, [ 0.42, 0.08, 0.00, 0.00, 0.40, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.02, 0.00, 0.00, 0.00, 0.00, 0.03, 0.00, 0.00, 0.05]),
    // Lives at hot vents, in every kind of world.
    (Kind::Simple, 2, 130.0, [ 0.42, 0.08, 0.00, 0.00, 0.40, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.02, 0.00, 0.00, 0.00, 0.00, 0.03, 0.00, 0.00, 0.05]),
];

// Signals 0 to 15 are senses, 28 swims, 29 turns, 30 opens the mouth.
const WIRING: [&[(u32, u32, f32)]; 4] = [
    &[(0, 28, 0.25), (1, 28, -0.8), (3, 28, 0.8), (2, 29, 1.8), (8, 29, -1.0), (15, 29, 0.5), (0, 30, -1.5)],
    &[(0, 28, 0.55), (13, 28, -0.4), (5, 28, 0.7), (7, 28, 0.5), (4, 29, 1.2), (6, 29, 1.0), (8, 29, -1.6), (9, 28, -0.7), (2, 29, 0.6), (0, 30, 1.0), (15, 29, 0.5)],
    &[(0, 28, 0.75), (7, 28, 0.7), (6, 29, 1.9), (4, 29, 0.2), (2, 29, 0.5), (0, 30, 1.2), (12, 28, -0.4), (15, 29, 0.6), (14, 29, 0.25)],
    &[(0, 28, 0.2), (1, 28, -0.6), (5, 28, 0.6), (4, 29, 0.8), (15, 29, 0.8)],
];

/// The control network that cells of a kind start with. The rest of it is weak and random: raw material for evolution.
fn wired(kind: usize, d: &mut Dice) -> Vec<[u32; 2]> {
    let mut links: Vec<[u32; 2]> = WIRING[kind].iter().map(|&(a, b, w)| link(a, b, w * (0.85 + 0.3 * d.roll()))).collect();
    while links.len() < LINKS {
        let (a, b) = ((d.roll() * 32.0) as u32 % 32, 16 + (d.roll() * 16.0) as u32 % 16);
        links.push(link(a, b, (d.roll() - 0.5) * 0.25));
    }
    links
}
/// The same for cells that the player makes.
pub fn instincts(kind: u32) -> Vec<[u32; 2]> {
    wired(kind.min(3) as usize, &mut Dice(kind + 1))
}

/// The one gene switch that cells of a kind start with. More of them evolve.
fn reflex(kind: Kind) -> Switch {
    match kind {
        // Plants in the shade build more chloroplasts.
        Kind::Plant => Switch::below(1, -0.3, 9, 0.4),
        // Hungry grazers grow longer flagella and go searching.
        Kind::Grazer => Switch::below(10, -0.4, 20, 0.4),
        Kind::Hunter | Kind::Simple => Switch::NONE,
    }
}

/// Darts, venom, antidote and snap muscles, then light, for the n-th species of a kind.
fn arms(kind: Kind, n: usize) -> ([f32; 4], f32) {
    match (kind, n % 3) {
        (Kind::Plant, 0) => ([0.0, 0.35, 0.3, 0.0], 0.0),
        (Kind::Plant, 1) => ([0.0; 4], 0.6),
        (Kind::Grazer, 0) => ([0.3, 0.1, 0.2, 0.0], 0.0),
        (Kind::Grazer, _) => ([0.0, 0.0, 0.3, 0.4], 0.0),
        (Kind::Hunter, _) => ([0.35, 0.2, 0.2, 0.0], 0.0),
        _ => ([0.0; 4], 0.0),
    }
}

/// Shape, coat and the place of the tail for the n-th species of a kind.
fn build(kind: Kind, n: usize) -> ([f32; 4], [f32; 4], f32) {
    match (kind, n) {
        (Kind::Plant, 0) => ([0.8, 0.0, 0.0, 0.0], [0.0, 0.3, 0.0, 0.0], 0.0),
        (Kind::Plant, 1) => ([0.0, 0.7, 0.9, 0.0], [0.0, 0.0, 0.3, 0.0], 0.0),
        (Kind::Plant, 2) => ([0.0; 4], [0.6, 0.4, 0.0, 0.0], 0.0),
        (Kind::Plant, 3) => ([0.7, 0.0, 0.0, 0.8], [0.0; 4], 1.0),
        (Kind::Plant, 4) => ([0.0, 0.5, 0.0, 0.0], [0.0, 0.2, 0.0, 0.0], 0.0),
        (Kind::Grazer, 0) => ([0.5, 0.0, 0.0, 0.0], [0.0; 4], 0.0),
        (Kind::Grazer, 1) => ([0.0; 4], [0.0, 0.0, 0.0, 0.7], 0.0),
        (Kind::Grazer, 2) => ([0.3, 0.0, 0.0, 0.5], [0.0; 4], 0.8),
        (Kind::Hunter, 0) => ([0.6, 0.0, 0.0, 0.0], [0.0; 4], 0.0),
        (Kind::Hunter, 1) => ([0.2, 0.3, 0.4, 0.0], [0.0; 4], 0.0),
        (Kind::Simple, 1) => ([0.9, 0.0, 0.0, 0.0], [0.0; 4], 0.0),
        (Kind::Simple, 3) => ([0.8, 0.0, 0.0, 1.0], [0.0; 4], 0.0),
        _ => ([0.0; 4], [0.0; 4], 0.0),
    }
}

pub fn founders(seed: u32, start: Start) -> Vec<Founder> {
    let mut d = Dice(seed.wrapping_mul(2654435761).wrapping_add(7));
    let allowed = match start {
        Start::Pick(bits) => bits | ESSENTIAL,
        _ => u32::MAX,
    };
    // Around the colour circle: plants green to turquoise, grazers yellow to red, hunters violet to pink, simple cells blue.
    let hues = [[0.48, 0.72], [0.80, 0.97], [0.12, 0.24], [0.36, 0.50]];
    let mut out = Vec::new();
    for (k, (kind, count, size, share)) in PLANS.into_iter().enumerate() {
        let vents = k == 4;
        let k = k.min(3);
        if !vents && (kind == Kind::Simple) != (start == Start::Early) {
            continue;
        }
        for i in 0..count {
            let mut want = share;
            for (n, w) in want.iter_mut().enumerate() {
                *w *= (0.88 + 0.24 * d.roll()) * (allowed >> n & 1) as f32;
            }
            let total: f32 = want.iter().sum();
            want.iter_mut().for_each(|w| *w /= total);
            let links = wired(k, &mut d);
            let spread = i as f32 / (count - 1) as f32;
            // Vent cells glow in a deep blue of their own.
            let hue = hues[k][0] + (hues[k][1] - hues[k][0]) * spread - if vents { 0.06 } else { 0.0 };
            // Every sort starts with a few weapons or defences, except in worlds of simple cells, where they must evolve.
            let (arms, glow) = if start == Start::Early { ([0.0; 4], 0.0) } else { arms(kind, i) };
            let (form, coat, rear) = if start == Start::Early { (PLAIN.form, PLAIN.coat, 0.0) } else { build(kind, i) };
            let mut n = name(&mut d);
            while out.iter().any(|f: &Founder| f.name == n) {
                n = name(&mut d);
            }
            out.push(Founder {
                name: n,
                genes: Genes { want, size: size * (0.85 + 0.3 * d.roll()), hue, life: 300.0 + 200.0 * d.roll(), kind: k as u32, skin_light: if kind == Kind::Simple && !vents { 0.45 } else { 0.0 }, skin_vent: if vents { 0.9 } else { 0.0 }, taste: if kind == Kind::Hunter { 0.85 } else { 0.15 }, home: -1.0, switches: [reflex(kind), Switch::NONE, Switch::NONE], warm: if vents { 1.35 } else { PLAIN.warm }, helper: PLAIN.helper, repair: PLAIN.repair, glow, arms, form, coat, rear, room: PLAIN.room },
                links,
            });
        }
    }
    out
}
