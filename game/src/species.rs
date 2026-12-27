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
/// What is known about each organelle in real cells.
pub const LESSONS: [&str; PARTS] = [
    "Real cell membranes are two molecules thick. Stacked, ten thousand of them would be as thick as a sheet of paper.",
    "Plants build theirs from cellulose, the stuff of wood, cotton and paper. Most bacteria have one too.",
    "Stretched out, the DNA in the nucleus of one human cell would be about two meters long.",
    "It has no skin of its own. It is simply the busiest place in the nucleus.",
    "Every living thing on Earth has them, so our last common ancestor must have had them too.",
    "It looks rough under the microscope because it is studded with ribosomes.",
    "In your liver, it also breaks down poisons such as alcohol.",
    "Named after Camillo Golgi, who found it in 1898. Many thought it was only a flaw of his method.",
    "They were once free bacteria that a larger cell swallowed. They still have their own DNA.",
    "They come from swallowed cyanobacteria. The two together make nearly all the oxygen we breathe.",
    "Inside they are about as sour as coffee or tomatoes, and only there do their enzymes work well.",
    "Fireflies glow with an enzyme that sits in their peroxisomes.",
    "An amoeba flows around its prey and closes its skin behind it. White blood cells catch bacteria the same way.",
    "In a grown plant cell it can fill nine tenths of the space. When it runs empty, the plant wilts.",
    "A Paramecium in fresh water empties its pumps every few seconds. Without them it would burst.",
    "Cells mark old proteins with a small tag, ubiquitin. Finding that out won a Nobel Prize in 2004.",
    "Animal cells have one, but most plants divide well without it.",
    "Motor proteins walk along them step by step and carry their load behind them.",
    "The same protein moves your muscles.",
    "Your hair and nails are made of filaments of this family.",
    "Sperm cells swim with one. Those of bacteria are built quite differently and spin like a propeller.",
    "Your airways are lined with them. They sweep dust and germs up and out.",
    "Green algae such as Chlamydomonas have one. Eyes in animals began with simple light spots, too.",
    "They use about a fifth of all the energy your body needs at rest.",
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
/// The most species that can live at once. All behind the first `TABLE` lie behind the genes of the cells.
pub const MOST_KINDS: usize = 1 << 16;
/// How far genes may drift before a cell counts as another species. The same number is in life.wgsl.
pub const SPLIT: f32 = 0.35;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Plant,
    Grazer,
    Hunter,
    Simple,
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
    /// Hard to swallow, from 0 to 1.
    pub spikes: f32,
    /// Nitroplasts, which make ammonium from the nitrogen of the air.
    pub nitro: f32,
    /// Above a half it also swallows its own species.
    pub cannibal: f32,
    /// Other ways to eat: piercing, bursting, biting off pieces, hunting in groups. Each from 0 to 1, as all that follow.
    pub eat: [f32; 4],
    /// What its cell wall is made of: cellulose, bacterial mesh, chitin, glass. All zero is cellulose.
    pub walls: [f32; 4],
    /// Enzymes against each of these walls.
    pub cut: [f32; 4],
    /// Its membrane: soft, stiff, double, slimy.
    pub skin: [f32; 4],
    /// The tough lipids of archaea.
    pub ether: f32,
    /// Digests scraps outside its body, as fungi do.
    pub outside: f32,
    /// How well it lives from what others leave when they ferment.
    pub leftover: f32,
    /// What it smells of. Relatives smell alike, and prey can copy its hunter.
    pub odor: f32,
    /// Second versions of parts, in the order of `parts::VERSIONS` behind the first ten. Each is a share from 0 to 1.
    pub kinds: [f32; 28],
    /// The mark on its skin that viruses hold on to, enzymes that cut foreign DNA, the strain of the last virus that it cut
    /// up (or 0), and jumping genes.
    pub ill: [f32; 4],
    /// How often it mixes its genes with another of its kind, and how well it lives from methane, ammonium and iron.
    pub bond: [f32; 4],
    /// Guests that changed: the share of its mitochondria that are hydrogenosomes, whether its chloroplasts are of the second
    /// kind (chromatophores), and whether its mitochondria shrank to mitosomes. The last number is
    /// no guest: how well it lives from turning acids into methane.
    pub guest: [f32; 4],
    /// Living together: how well it docks to partners of other species that dock, too, how much it gives them, and how much
    /// less it gives to those who give nothing. The last one is free.
    pub pact: [f32; 4],
    /// Life in hard places and with its own kind: against salty water, against the pressure of the deep, the smell of alarm,
    /// and slime that holds relatives together.
    pub sea: [f32; 4],
    /// How well it lives inside other cells, and how quickly it learns. The others are free.
    pub lodge: [f32; 4],
}
/// How many bytes of the genes came before the switches, as in saves of version 2.
pub const OLDER_GENES: usize = 128;
/// The same for saves of version 3.
pub const GENES_3: usize = 256;
/// The same for saves of version 4, and of versions 5 to 7.
pub const GENES_4: usize = 448;
pub const GENES_7: usize = 496;
/// And for versions 8 and 9.
pub const GENES_9: usize = 512;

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
        Self { signal: self.signal.trunc().clamp(-80.0, 80.0), from: self.from.clamp(-1.0, 1.0), part: self.part.trunc().clamp(0.0, PARTS as f32 - 1.0), change: self.change.clamp(-2.0, 2.0) }
    }
}
/// How cells react that were saved before they could.
pub const PLAIN: Reactions = Reactions { switches: [Switch::NONE; 3], warm: 1.0, helper: 0.15, repair: 0.3, glow: 0.0, arms: [0.0; 4], form: [0.0; 4], coat: [0.0; 4], rear: 0.0, spikes: 0.0, nitro: 0.0, cannibal: 0.0, eat: [0.0; 4], walls: [0.0; 4], cut: [0.0; 4], skin: [0.0; 4], ether: 0.0, outside: 0.0, leftover: 0.0, odor: 0.0, kinds: [0.0; 28], ill: [0.0; 4], bond: [0.0; 4], guest: [0.0; 4], pact: [0.0; 4], sea: [0.0; 4], lodge: [0.0; 4] };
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
    pub spikes: f32,
    /// Nitroplasts, which make ammonium from the nitrogen of the air.
    pub nitro: f32,
    pub cannibal: f32,
    pub eat: [f32; 4],
    pub walls: [f32; 4],
    pub cut: [f32; 4],
    pub skin: [f32; 4],
    pub ether: f32,
    pub outside: f32,
    pub leftover: f32,
    pub odor: f32,
    pub kinds: [f32; 28],
    /// The mark on its skin that viruses hold on to, enzymes that cut foreign DNA, the strain of the last virus that it cut
    /// up (or 0), and jumping genes.
    pub ill: [f32; 4],
    /// How often it mixes its genes with another of its kind, and how well it lives from methane, ammonium and iron.
    pub bond: [f32; 4],
    /// Guests that changed: the share of its mitochondria that are hydrogenosomes, whether its chloroplasts are of the second
    /// kind (chromatophores), and whether its mitochondria shrank to mitosomes. The last number is
    /// no guest: how well it lives from turning acids into methane.
    pub guest: [f32; 4],
    /// Living together: how well it docks to partners of other species that dock, too, how much it gives them, and how much
    /// less it gives to those who give nothing. The last one is free.
    pub pact: [f32; 4],
    /// Life in hard places and with its own kind: against salty water, against the pressure of the deep, the smell of alarm,
    /// and slime that holds relatives together.
    pub sea: [f32; 4],
    /// How well it lives inside other cells, and how quickly it learns. The others are free.
    pub lodge: [f32; 4],
}
/// Enzymes that common eaters have: most against cellulose, some against the mesh of bacteria.
const ENZYMES: [f32; 4] = [0.6, 0.35, 0.0, 0.0];
impl Genes {
    /// Reads genes that an earlier version may have saved, when there were fewer of them.
    /// Zero must mean "nothing special" for every number that is added later; otherwise fill it in here.
    pub fn from_saved(raw: &[u8]) -> Option<Self> {
        let mut g = Self::zeroed();
        bytemuck::bytes_of_mut(&mut g)[OLDER_GENES..].copy_from_slice(bytemuck::bytes_of(&PLAIN));
        let n = raw.len().min(size_of::<Self>());
        bytemuck::bytes_of_mut(&mut g)[..n].copy_from_slice(&raw[..n]);
        (raw.len() >= OLDER_GENES).then_some(g)
    }
    /// Eaters from before there were kinds of walls get the enzymes that they had without knowing.
    pub fn with_enzymes(mut self) -> Self {
        if (1..=2).contains(&self.kind) && self.cut == [0.0; 4] {
            self.cut = ENZYMES;
        }
        self.with_mark()
    }
    /// The same for the mark on the skin, which came with the viruses.
    pub fn with_mark(mut self) -> Self {
        // Every kind has another mark on its skin, or one virus would fit them all.
        if self.ill == [0.0; 4] {
            self.ill[0] = (self.hue * 13.0 + self.life * 0.37).fract();
        }
        self
    }
    /// Units of DNA in one full set of its genes. The same sum as `genome_of` in common.wgsl.
    pub fn genome(&self) -> i32 {
        4 + 2 * self.want.iter().filter(|w| **w > 0.0).count() as i32 + self.kinds.iter().filter(|v| **v > 0.0).count() as i32 + (8.0 * self.kinds[6] + 16.0 * self.kinds[7]) as i32 + (16.0 * self.ill[3]) as i32
    }
    /// The shares of each kind in its cell wall.
    pub fn wall_kinds(&self) -> [f32; 4] {
        let all: f32 = self.walls.iter().sum();
        if all < 0.01 { [1.0, 0.0, 0.0, 0.0] } else { self.walls.map(|w| w / all) }
    }
    /// Something between two sets of genes: 0 is this one, 1 the other.
    pub fn toward(&self, to: &Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let mut g = if t < 0.5 { *self } else { *to };
        g.want = std::array::from_fn(|n| mix(self.want[n], to.want[n]));
        g.size = mix(self.size, to.size);
        // Colors go the short way around.
        let turn = to.hue - self.hue;
        g.hue = (self.hue + (turn - turn.round()) * t).rem_euclid(1.0);
        g.skin_light = mix(self.skin_light, to.skin_light);
        g.skin_vent = mix(self.skin_vent, to.skin_vent);
        g.warm = mix(self.warm, to.warm);
        g.helper = mix(self.helper, to.helper);
        g.repair = mix(self.repair, to.repair);
        g.glow = mix(self.glow, to.glow);
        g.arms = std::array::from_fn(|n| mix(self.arms[n], to.arms[n]));
        g.form = std::array::from_fn(|n| mix(self.form[n], to.form[n]));
        g.coat = std::array::from_fn(|n| mix(self.coat[n], to.coat[n]));
        g.rear = mix(self.rear, to.rear);
        g.nitro = mix(self.nitro, to.nitro);
        g.spikes = mix(self.spikes, to.spikes);
        g.cannibal = mix(self.cannibal, to.cannibal);
        g.eat = std::array::from_fn(|n| mix(self.eat[n], to.eat[n]));
        g.walls = std::array::from_fn(|n| mix(self.walls[n], to.walls[n]));
        g.cut = std::array::from_fn(|n| mix(self.cut[n], to.cut[n]));
        g.skin = std::array::from_fn(|n| mix(self.skin[n], to.skin[n]));
        g.ether = mix(self.ether, to.ether);
        g.outside = mix(self.outside, to.outside);
        g.leftover = mix(self.leftover, to.leftover);
        g.odor = mix(self.odor, to.odor);
        g.kinds = std::array::from_fn(|n| mix(self.kinds[n], to.kinds[n]));
        g.ill = std::array::from_fn(|n| mix(self.ill[n], to.ill[n]));
        g.bond = std::array::from_fn(|n| mix(self.bond[n], to.bond[n]));
        g.guest = std::array::from_fn(|n| mix(self.guest[n], to.guest[n]));
        g.pact = std::array::from_fn(|n| mix(self.pact[n], to.pact[n]));
        g.sea = std::array::from_fn(|n| mix(self.sea[n], to.sea[n]));
        g.lodge = std::array::from_fn(|n| mix(self.lodge[n], to.lodge[n]));
        g
    }
    /// The kind that follows from the parts, by the same rule as at the end of `settle` in life.wgsl.
    pub fn way(&self) -> u32 {
        let number = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        let skin = self.want[0].min(0.4);
        let makes = (self.want[9] + self.skin_light * skin).max(0.15 * (self.skin_vent + self.bond[1..].iter().map(|v| number(*v)).sum::<f32>()).min(1.0));
        if self.want[12] > 0.015 && self.want[10] > 0.015 && self.want[12] + self.want[10].min(2.5 * self.want[12]) > 2.0 * makes {
            if self.taste > 0.5 { 2 } else { 1 }
        } else if self.want[9] > 0.01 {
            0
        } else {
            3
        }
    }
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
        self.kind = self.way();
        self.switches = self.switches.map(Switch::tidy);
        self.warm = number(self.warm).clamp(0.1, 2.8);
        self.helper = number(self.helper).clamp(0.0, 1.0);
        self.repair = number(self.repair).clamp(0.0, 1.0);
        self.glow = number(self.glow).clamp(0.0, 1.0);
        self.arms = self.arms.map(|v| number(v).clamp(0.0, 1.0));
        self.form = self.form.map(|v| number(v).clamp(0.0, 1.0));
        self.coat = self.coat.map(|v| number(v).clamp(0.0, 1.0));
        self.rear = number(self.rear).clamp(0.0, 1.0);
        self.nitro = number(self.nitro).clamp(0.0, 1.0);
        self.spikes = number(self.spikes).clamp(0.0, 1.0);
        self.cannibal = number(self.cannibal).clamp(0.0, 1.0);
        for v in [&mut self.eat, &mut self.walls, &mut self.cut, &mut self.skin].into_iter().flatten().chain([&mut self.ether, &mut self.outside, &mut self.leftover, &mut self.odor]).chain(&mut self.kinds).chain(&mut self.ill).chain(&mut self.bond).chain(&mut self.guest).chain(&mut self.pact).chain(&mut self.sea).chain(&mut self.lodge) {
            *v = number(*v).clamp(0.0, 1.0);
        }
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
    let react = a.switches.iter().zip(&b.switches).map(|(a, b)| 0.04 * (a.change - b.change).abs()).sum::<f32>() + 0.25 * (a.warm - b.warm).abs() + 0.06 * ((a.helper - b.helper).abs() + (a.repair - b.repair).abs())
        + 0.06 * (a.arms.iter().zip(&b.arms).map(|(a, b)| (a - b).abs()).sum::<f32>() + (a.glow - b.glow).abs())
        + 0.06 * (a.form.iter().chain(&a.coat).zip(b.form.iter().chain(&b.coat)).map(|(a, b)| (a - b).abs()).sum::<f32>() + (a.rear - b.rear).abs() + (a.spikes - b.spikes).abs())
        + 0.05 * ([(a.eat, b.eat), (a.walls, b.walls), (a.cut, b.cut), (a.skin, b.skin)].iter().flat_map(|(a, b)| a.iter().zip(b)).map(|(a, b)| (a - b).abs()).sum::<f32>() + 2.0 * (a.ether - b.ether).abs() + (a.outside - b.outside).abs() + (a.leftover - b.leftover).abs() + (a.odor - b.odor).abs() + (a.ill[1] - b.ill[1]).abs() + a.bond.iter().zip(&b.bond).map(|(a, b)| (a - b).abs()).sum::<f32>() + a.guest.iter().zip(&b.guest).chain(a.pact.iter().zip(&b.pact)).chain(a.sea.iter().zip(&b.sea)).chain(a.lodge.iter().zip(&b.lodge)).map(|(a, b)| (a - b).abs()).sum::<f32>())
        + 0.04 * a.kinds.iter().zip(&b.kinds).map(|(a, b)| (a - b).abs()).sum::<f32>();
    let food = 0.3 * (a.taste - b.taste).abs() + 0.15 * (a.cannibal - b.cannibal).abs();
    let time = 0.05 * (a.life.max(1.0) / b.life.max(1.0)).ln().abs();
    parts + react + food + time + 0.5 * (a.size.max(1.0) / b.size.max(1.0)).ln().abs() + 0.5 * ((a.skin_light - b.skin_light).abs() + (a.skin_vent - b.skin_vent).abs()) + life
}

fn link(from: u32, to: u32, w: f32) -> [u32; 2] {
    let s = ((w / 2.0).clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16 as u32;
    [from | (to << 8) | (s << 16), 0]
}

/// Shares of the body for each organelle, in the order of `ORGANELLES`.
#[rustfmt::skip]
const PLANS: [(Kind, usize, f32, [f32; PARTS]); 7] = [
    //                          skin  wall  nucl  nlus  ribo  rER   sER   golg  mito  chlo  lyso  pero  food  stor  pump  prot  cent  tubu  acti  fila  flag  cili  eye   ions
    (Kind::Plant,  6, 370.0, [ 0.10, 0.10, 0.08, 0.02, 0.12, 0.06, 0.05, 0.04, 0.06, 0.18, 0.01, 0.02, 0.00, 0.05, 0.01, 0.01, 0.00, 0.02, 0.01, 0.01, 0.03, 0.00, 0.01, 0.03]),
    (Kind::Grazer, 6, 520.0, [ 0.12, 0.00, 0.08, 0.02, 0.12, 0.07, 0.05, 0.05, 0.11, 0.00, 0.12, 0.02, 0.06, 0.02, 0.03, 0.01, 0.01, 0.03, 0.06, 0.02, 0.04, 0.02, 0.01, 0.04]),
    (Kind::Hunter, 3, 980.0, [ 0.12, 0.00, 0.08, 0.02, 0.12, 0.07, 0.05, 0.05, 0.15, 0.00, 0.07, 0.02, 0.04, 0.02, 0.03, 0.01, 0.01, 0.03, 0.05, 0.03, 0.07, 0.01, 0.01, 0.04]),
    (Kind::Simple, 6,  95.0, [ 0.42, 0.08, 0.00, 0.00, 0.40, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.02, 0.00, 0.00, 0.00, 0.00, 0.03, 0.00, 0.00, 0.05]),
    // Lives at hot vents, in every kind of world.
    (Kind::Simple, 2, 100.0, [ 0.42, 0.08, 0.00, 0.00, 0.40, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.02, 0.00, 0.00, 0.00, 0.00, 0.03, 0.00, 0.00, 0.05]),
    // Like yeasts and moulds: a nucleus, but no chloroplasts and no mouth.
    (Kind::Simple, 2, 240.0, [ 0.13, 0.11, 0.08, 0.02, 0.14, 0.08, 0.06, 0.06, 0.12, 0.00, 0.00, 0.03, 0.00, 0.05, 0.01, 0.01, 0.01, 0.03, 0.02, 0.02, 0.00, 0.00, 0.00, 0.04]),
    // Live from methane, ammonium and iron, and one from what its large partner feeds it.
    (Kind::Simple, 4,  95.0, [ 0.42, 0.08, 0.00, 0.00, 0.40, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.02, 0.00, 0.00, 0.00, 0.00, 0.03, 0.00, 0.00, 0.05]),
];

// Signals 0 to 15 are senses, 28 swims, 29 turns, 30 opens the mouth.
const WIRING: [&[(u32, u32, f32)]; 4] = [
    &[(0, 28, 0.5), (2, 29, 0.12), (8, 29, -0.4), (15, 29, 0.3), (0, 30, -1.5)],
    &[(0, 28, 0.42), (7, 28, 0.4), (6, 29, 1.1), (8, 29, -0.4), (0, 30, 1.0), (15, 29, 0.2)],
    &[(0, 28, 0.6), (7, 28, 0.6), (6, 29, 1.6), (4, 29, 0.2), (0, 30, 1.2), (12, 28, -0.4), (15, 29, 0.6), (14, 29, 0.25)],
    &[(0, 28, 0.2), (1, 28, -0.6), (5, 28, 0.6), (4, 29, 0.8), (15, 29, 0.8)],
];

/// The control network that cells of a kind start with. The rest of it is weak and random: raw material for evolution.
fn wired(kind: usize, d: &mut Dice) -> Vec<[u32; 2]> {
    let mut links: Vec<[u32; 2]> = WIRING[kind].iter().map(|&(a, b, w)| link(a, b, w * (0.85 + 0.3 * d.roll()))).collect();
    // Everyone turns away from the side where more harms it. Those without chloroplasts or a mouth, which may live from
    // chemicals, turn toward what they can use.
    links.push(link(52, 29, -0.8 * (0.85 + 0.3 * d.roll())));
    if kind == 3 {
        links.push(link(49, 29, 0.8 * (0.85 + 0.3 * d.roll())));
    }
    // Who smells the alarm of others turns away. Eaters go after prey that they see, and everyone else away from enemies.
    links.push(link(73, 29, -0.8 * (0.85 + 0.3 * d.roll())));
    if kind == 1 || kind == 2 {
        // Like plankton in every real sea, they go down where it is bright and come up again in the dark.
        links.push(link(1, 24, 0.5 * (0.85 + 0.3 * d.roll())));
        links.push(link(64, 29, 1.2 * (0.85 + 0.3 * d.roll())));
        links.push(link(65, 28, 0.3 * (0.85 + 0.3 * d.roll())));
    }
    if kind != 2 {
        links.push(link(66, 29, -1.2 * (0.85 + 0.3 * d.roll())));
    }
    // Whoever smelled alarm keeps swimming for some seconds, and a few other thoughts remember, too. A link from a thought
    // to itself sets for how long.
    if kind != 0 {
        links.extend([link(72, 57, 1.2), link(57, 57, 0.8), link(57, 28, 0.5)]);
    }
    for n in [58, 60, 62] {
        links.push(link(n, n, d.roll()));
    }
    while links.len() < LINKS {
        // Any signal but the free ones, to any that the network works out.
        let (a, b) = ((d.roll() * 73.0) as u32 % 73, (d.roll() * 24.0) as u32 % 24);
        let (a, b) = (if a >= 45 { a + 3 } else { a }, if b >= 16 { 40 + b } else { 16 + b });
        links.push(link(a, b, (d.roll() - 0.5) * 0.25));
    }
    links
}
/// The same for cells that the player makes.
pub fn instincts(kind: u32) -> Vec<[u32; 2]> {
    wired(kind.min(3) as usize, &mut Dice(kind + 1))
}

/// The one gene switch that cells of a kind start with. More of them evolve.
fn reflex(kind: Kind, want: &[f32; PARTS]) -> Switch {
    match kind {
        // Plants in the shade build more chloroplasts.
        Kind::Plant => Switch::below(1, -0.3, 9, 0.4),
        // Hungry grazers build more of what they move with and go searching.
        Kind::Grazer => Switch::below(10, -0.4, [20, 21, 18].into_iter().find(|n| want[*n] > 0.0).unwrap_or(20), 0.4),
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
        // Real hunters shoot, and some of them leap as well.
        (Kind::Hunter, 1) => ([0.35, 0.1, 0.2, 0.25], 0.0),
        (Kind::Hunter, _) => ([0.35, 0.2, 0.2, 0.0], 0.0),
        // A few bacteria stood penicillin long before there was medicine, and others can get that gene from them.
        (Kind::Simple, 2) => ([0.0, 0.0, 0.5, 0.0], 0.0),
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
        (Kind::Grazer, 0) => ([0.0; 4], [0.0, 0.0, 0.0, 0.7], 0.0),
        (Kind::Grazer, 1) => ([0.5, 0.0, 0.0, 0.0], [0.0; 4], 0.0),
        (Kind::Grazer, 2) => ([0.3, 0.0, 0.0, 0.5], [0.0; 4], 0.8),
        (Kind::Hunter, 0) => ([0.6, 0.0, 0.0, 0.0], [0.0; 4], 0.0),
        (Kind::Hunter, 1) => ([0.2, 0.3, 0.4, 0.0], [0.0; 4], 0.0),
        (Kind::Simple, 1) => ([0.9, 0.0, 0.0, 0.0], [0.0; 4], 0.0),
        (Kind::Simple, 3) => ([0.8, 0.0, 0.0, 1.0], [0.0; 4], 0.0),
        _ => ([0.0; 4], [0.0; 4], 0.0),
    }
}

/// Ways to eat, walls, enzymes and membranes for the n-th species of a kind.
fn outfit(kind: Kind, n: usize) -> ([f32; 4], [f32; 4], [f32; 4], [f32; 4]) {
    const NO: [f32; 4] = [0.0; 4];
    match (kind, n) {
        // One alga lives in a house of glass, as diatoms do, and one in slime.
        (Kind::Plant, 3) => (NO, [0.0, 0.0, 0.0, 1.0], NO, NO),
        (Kind::Plant, 2) => (NO, [1.0, 0.0, 0.0, 0.0], NO, [0.0, 0.0, 0.0, 0.5]),
        (Kind::Plant, _) => (NO, [1.0, 0.0, 0.0, 0.0], NO, NO),
        // Some eaters crack glass. An amoeba drills holes into algae, as Vampyrella does.
        (Kind::Grazer, 1) => (NO, NO, [0.5, 0.3, 0.0, 0.6], NO),
        (Kind::Grazer, 2) => ([0.7, 0.0, 0.0, 0.0], NO, ENZYMES, NO),
        // Tiny flagellates that live from bacteria. In real seas they eat most of them. One is at home in the deep.
        (Kind::Grazer, 4 | 5) => (NO, NO, [0.0, 1.0, 0.0, 0.0], NO),
        // Hunters in packs, one with a poison that makes holes, and an amoeba that bites off pieces.
        (Kind::Hunter, 0) => ([0.0, 0.0, 0.0, 0.6], NO, NO, NO),
        (Kind::Hunter, 1) => ([0.0, 0.3, 0.0, 0.0], NO, ENZYMES, NO),
        (Kind::Hunter, 2) => ([0.0, 0.0, 0.6, 0.0], NO, NO, NO),
        // Bacteria: a cheap mesh, for some under a second membrane or in slime.
        (Kind::Simple, n) => (NO, [0.0, 1.0, 0.0, 0.0], NO, [0.0, 0.0, if n % 2 == 1 { 0.7 } else { 0.0 }, if n == 2 { 0.5 } else { 0.0 }]),
        _ => (NO, NO, ENZYMES, NO),
    }
}

/// Second versions of parts that the first species have, as their real relatives do. The numbers are those of `V_` in common.wgsl.
fn second(kind: Kind, n: usize, vents: bool, fungus: bool) -> [f32; 28] {
    let has: &[(usize, f32)] = match (kind, n) {
        (Kind::Plant, 0) => &[(0, 0.8), (17, 0.5)],
        (Kind::Plant, 1) => &[(16, 0.6), (24, 0.6)],
        (Kind::Plant, 3) => &[(0, 0.7), (10, 0.8)],
        (Kind::Plant, 5) => &[(2, 0.6)],
        // Like Paramecium: two nuclei and hairs in rows.
        (Kind::Grazer, 0) => &[(2, 0.7), (6, 0.8), (18, 0.4)],
        // Like Euglena and its relatives, with plates under the skin.
        (Kind::Grazer, 1) => &[(0, 0.7), (5, 0.5)],
        (Kind::Grazer, 3) => &[(4, 0.5), (0, 0.6)],
        (Kind::Hunter, 0) => &[(0, 0.8), (4, 0.6), (18, 0.5)],
        // Like Stylonychia, which walks on bundles of hairs.
        (Kind::Hunter, 1) => &[(3, 0.5), (6, 0.8), (18, 0.5)],
        // Like the giant amoeba Chaos.
        (Kind::Hunter, 2) => &[(7, 0.6), (19, 0.5)],
        (Kind::Simple, 0) if fungus => &[(14, 0.8)],
        (Kind::Simple, _) if fungus => &[(20, 0.7)],
        (Kind::Simple, 0) if vents => &[(13, 0.8), (23, 0.7)],
        (Kind::Simple, _) if vents => &[(15, 0.8), (23, 0.7)],
        (Kind::Simple, 0) => &[(23, 0.7), (22, 0.5)],
        (Kind::Simple, 1) => &[(23, 0.7), (26, 0.7)],
        (Kind::Simple, 3) => &[(23, 0.7), (12, 0.8)],
        (Kind::Simple, 4) => &[(23, 0.7), (20, 0.7)],
        (Kind::Simple, _) => &[(23, 0.7)],
        _ => &[],
    };
    let mut all = [0.0; 28];
    has.iter().for_each(|(n, v)| all[*n] = *v);
    all
}

/// How long the spikes of the n-th species of a kind are.
fn thorny(kind: Kind, n: usize) -> f32 {
    match (kind, n) {
        (Kind::Plant, 5) => 0.7,
        (Kind::Grazer, 3) => 0.5,
        _ => 0.0,
    }
}

/// How the n-th species of a kind gets around: its shares of actin, flagella and cilia, and how it uses its lightness.
/// Simple first cells only drift. Everything else has to evolve.
fn moves(kind: Kind, n: usize, start: Start) -> ([f32; 3], f32) {
    const NONE: f32 = 0.0;
    match (kind, n) {
        (Kind::Simple, _) if start == Start::Early => ([NONE; 3], 0.0),
        (Kind::Simple, 0) => ([NONE; 3], 0.0),
        (Kind::Simple, _) => ([NONE, 0.03, NONE], 0.0),
        // Two swim with flagella and one with cilia, two float up to the light and sink from too much of it, one drifts.
        (Kind::Plant, 0 | 3) => ([0.01, 0.03, NONE], 0.0),
        (Kind::Plant, 1 | 4) => ([0.01, NONE, NONE], -0.8),
        (Kind::Plant, 2) => ([0.01, NONE, NONE], 0.0),
        (Kind::Plant, _) => ([0.01, NONE, 0.05], 0.0),
        (Kind::Grazer, 0) => ([0.05, NONE, 0.09], 0.0),
        (Kind::Grazer, 1) => ([0.05, 0.05, NONE], 0.0),
        // An amoeba.
        (Kind::Grazer, 2) => ([0.12, NONE, NONE], 0.0),
        (Kind::Grazer, _) => ([0.05, 0.03, 0.04], 0.0),
        (Kind::Hunter, 0) => ([0.05, 0.07, NONE], 0.0),
        (Kind::Hunter, 1) => ([0.05, NONE, 0.14], 0.0),
        // An amoeba that can grow flagella, as Naegleria does.
        (Kind::Hunter, _) => ([0.09, 0.05, NONE], 0.0),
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
        let (vents, fungus, brewer) = (k == 4, k == 5, k == 6);
        let k = k.min(3);
        if !vents && (kind == Kind::Simple && !fungus && !brewer) != (start == Start::Early) {
            continue;
        }
        for i in 0..count {
            let mut want = share;
            let (ways, lift) = if fungus { ([0.02, 0.0, 0.0], 0.0) } else { moves(kind, i, start) };
            (want[18], want[20], want[21]) = (ways[0], ways[1], ways[2]);
            for (n, w) in want.iter_mut().enumerate() {
                *w *= (0.88 + 0.24 * d.roll()) * (allowed >> n & 1) as f32;
            }
            let total: f32 = want.iter().sum();
            want.iter_mut().for_each(|w| *w /= total);
            let mut links = wired(k, &mut d);
            if lift != 0.0 {
                // The more light, the less it wants to rise. This takes the place of a random link.
                (links[LINKS - 1], links[LINKS - 2]) = (link(1, 24, -0.25 * lift), link(0, 24, 0.02 * lift));
            }
            let spread = i as f32 / (count - 1) as f32;
            // Vent cells glow in a deep blue of their own.
            let hue = hues[k][0] + (hues[k][1] - hues[k][0]) * spread - if vents { 0.06 } else if fungus { 0.34 } else if brewer { 0.2 } else { 0.0 };
            // Every sort starts with a few weapons or defences, except in worlds of simple cells, where they must evolve.
            let (arms, glow) = if start == Start::Early { ([0.0; 4], 0.0) } else { arms(kind, i) };
            // Bacteria on sinking flakes shine in the dark, so that someone swallows the flake and carries them along.
            let glow = if brewer && i == 1 && start != Start::Early { 0.8 } else { glow };
            let nitro = if start != Start::Early && kind == Kind::Plant && i == 4 { 0.6 } else { 0.0 };
            let (form, coat, rear) = if start == Start::Early { (PLAIN.form, PLAIN.coat, 0.0) } else { build(kind, i) };
            // One sort of hunter eats plants as well, and one sort of grazer smaller animals.
            let taste = match (kind, i) {
                (Kind::Hunter, 1) => 0.58,
                (Kind::Hunter, _) => 0.85,
                (Kind::Grazer, 3) => 0.42,
                _ => 0.15,
            };
            let (eat, walls, cut, skin) = if fungus { ([0.0; 4], [0.0, 0.0, 1.0, 0.0], [0.7, 0.0, 0.4, 0.0], [0.0; 4]) } else { outfit(kind, i) };
            let eats = |n| if brewer && i == n { 0.9 } else { 0.0 };
            // Some sorts can live together, such as algae and fungi in lichens.
            let mat = vents && i % 2 == 0 || kind == Kind::Plant && i == 2;
            let docks = fungus || brewer && matches!(i, 0 | 3) || kind == Kind::Plant && matches!(i, 1 | 2) || kind == Kind::Grazer && matches!(i, 1 | 3);
            let pact = if docks && start != Start::Early { [0.7, 0.6, 0.5, 0.0] } else if mat && start != Start::Early { [0.0, 0.4, 0.0, 0.0] } else { PLAIN.pact };
            // What it can stand and how it sticks together. Vents lie deep down.
            let sea = if start == Start::Early { [0.0, if vents { 0.8 } else { 0.0 }, 0.0, 0.0] } else {
                match (kind, i) {
                    // White mats of bacteria cover the ground around real vents.
                    _ if vents => [0.1, 0.8, 0.0, if i % 2 == 0 { 0.6 } else { 0.0 }],
                    (Kind::Plant, 2) => [0.0, 0.0, 0.0, 0.5],
                    (Kind::Plant, 4) => [0.6, 0.0, 0.0, 0.0],
                    (Kind::Plant, 1) => [0.0, 0.0, 0.5, 0.0],
                    (Kind::Grazer, 1) => [0.0, 0.0, 0.4, 0.0],
                    (Kind::Grazer, 4) => [0.1, 0.8, 0.0, 0.0],
                    // One lives from the methane of salty pools, two from what the deep has: ammonium, and what sinks down.
                    _ if brewer && i == 0 => [0.9, 0.0, 0.0, 0.0],
                    _ if brewer && i == 1 => [0.0, 0.6, 0.0, 0.4],
                    _ if fungus && i == 1 => [0.0, 0.6, 0.0, 0.0],
                    _ => [0.0; 4],
                }
            };
            let size = if kind == Kind::Grazer && i > 3 { 300.0 } else { size };
            let mut n = name(&mut d);
            while out.iter().any(|f: &Founder| f.name == n) {
                n = name(&mut d);
            }
            out.push(Founder {
                name: n,
                genes: Genes { want, size: size * (0.85 + 0.3 * d.roll()), hue, life: 300.0 + 200.0 * d.roll(), kind: k as u32, skin_light: if kind == Kind::Simple && !vents && !fungus && !brewer { 0.45 } else { 0.0 }, skin_vent: if vents { 0.9 } else { 0.0 }, taste, home: -1.0, switches: [reflex(kind, &want), Switch::NONE, Switch::NONE], warm: if vents { 1.0 + 0.3 * i as f32 } else if fungus { [1.1, 0.9][i % 2] } else { [1.1, 1.35, 0.8, 1.2, 0.55, 1.0][i % 6] }, helper: PLAIN.helper, repair: PLAIN.repair, glow, arms, form, coat, rear, spikes: if start == Start::Early { 0.0 } else { thorny(kind, i) }, nitro, cannibal: 0.0, eat, walls, cut, skin, ether: if vents && i == 1 { 1.0 } else { 0.0 }, outside: if fungus { 0.8 } else { 0.0 }, leftover: if brewer && i == 3 { 0.6 } else { 0.0 }, odor: d.roll(), kinds: if start == Start::Early { [0.0; 28] } else { second(kind, i, vents, fungus) }, ill: [d.roll(), if kind == Kind::Simple { 0.3 } else { 0.05 }, 0.0, if kind == Kind::Simple { 0.0 } else { 0.1 + 0.2 * d.roll() }], bond: [if kind == Kind::Simple { 0.0 } else { 0.3 }, eats(0), eats(1), eats(2)], guest: [0.0, 0.0, 0.0, if vents && i == 1 { 0.6 } else { 0.0 }], pact, sea, lodge: [0.0; 4] },
                links,
            });
        }
    }
    out
}
