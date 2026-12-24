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
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Genes {
    pub want: [f32; PARTS],
    pub size: f32,
    pub hue: f32,
    pub life: f32,
    pub kind: u32,
    /// Light-catching membranes, as in the first cells that lived from sunlight.
    pub skin_light: f32,
    pub skin_vent: f32,
    pub pad: [f32; 2],
}

pub struct Founder {
    pub name: String,
    pub kind: Kind,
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

pub fn founders(seed: u32, start: Start) -> Vec<Founder> {
    let mut d = Dice(seed.wrapping_mul(2654435761).wrapping_add(7));
    let allowed = match start {
        Start::Pick(bits) => bits | ESSENTIAL,
        _ => u32::MAX,
    };
    // Signals 0 to 15 are senses, 28 swims, 29 turns, 30 opens the mouth.
    let wiring: [&[(u32, u32, f32)]; 4] = [
        &[(0, 28, 0.25), (1, 28, -0.8), (3, 28, 0.8), (2, 29, 1.8), (8, 29, -1.0), (15, 29, 0.5), (0, 30, -1.5)],
        &[(0, 28, 0.55), (13, 28, -0.4), (5, 28, 0.7), (7, 28, 0.5), (4, 29, 1.2), (6, 29, 1.0), (8, 29, -1.6), (9, 28, -0.7), (2, 29, 0.6), (0, 30, 1.0), (15, 29, 0.5)],
        &[(0, 28, 0.75), (7, 28, 0.7), (6, 29, 1.9), (4, 29, 0.2), (2, 29, 0.5), (0, 30, 1.2), (12, 28, -0.4), (15, 29, 0.6), (14, 29, 0.25)],
        &[(0, 28, 0.2), (1, 28, -0.6), (5, 28, 0.6), (4, 29, 0.8), (15, 29, 0.8)],
    ];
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
            let mut links: Vec<[u32; 2]> = wiring[k].iter().map(|&(a, b, w)| link(a, b, w * (0.85 + 0.3 * d.roll()))).collect();
            // The rest starts weak and random: raw material for evolution.
            while links.len() < LINKS {
                let (a, b) = ((d.roll() * 32.0) as u32 % 32, 16 + (d.roll() * 16.0) as u32 % 16);
                links.push(link(a, b, (d.roll() - 0.5) * 0.25));
            }
            let spread = i as f32 / (count - 1) as f32;
            // Vent cells glow in a deep blue of their own.
            let hue = hues[k][0] + (hues[k][1] - hues[k][0]) * spread - if vents { 0.06 } else { 0.0 };
            let mut n = name(&mut d);
            while out.iter().any(|f: &Founder| f.name == n) {
                n = name(&mut d);
            }
            out.push(Founder {
                name: n,
                kind,
                genes: Genes { want, size: size * (0.85 + 0.3 * d.roll()), hue, life: 300.0 + 200.0 * d.roll(), kind: k as u32, skin_light: if kind == Kind::Simple && !vents { 0.45 } else { 0.0 }, skin_vent: if vents { 0.9 } else { 0.0 }, pad: [0.0; 2] },
                links,
            });
        }
    }
    out
}
