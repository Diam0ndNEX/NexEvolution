//! The founders of a world: what their genes ask for and how their signals are wired.
use bytemuck::{Pod, Zeroable};

pub const ORGANELLES: [&str; 12] = [
    "Membrane", "Nucleus", "Ribosomes", "ER", "Golgi", "Mitochondria", "Chloroplasts", "Lysosomes", "Vacuoles", "Cytoskeleton", "Flagella", "Eyespot",
];
/// What each organelle does for the cell, shown in the inspector.
pub const JOBS: [&str; 12] = [
    "Takes in food and protects the cell",
    "Holds the genes that direct building",
    "Build new parts from sugar and nitrogen",
    "Folds new parts so they work",
    "Packs and ships parts to their place",
    "Burn sugar with oxygen for energy",
    "Turn light into sugar and oxygen",
    "Digest prey and scraps",
    "Store sugar as fat for hard times",
    "Gives shape, and grips prey",
    "Swims, at a high energy cost",
    "Sees where the light comes from",
];
pub const LINKS: usize = 128;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Plant,
    Grazer,
    Hunter,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Plant => "Plant-like",
            Kind::Grazer => "Grazer",
            Kind::Hunter => "Hunter",
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Genes {
    pub want: [f32; 12],
    pub size: f32,
    pub hue: f32,
    pub life: f32,
    pub kind: u32,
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

pub fn founders(seed: u32) -> Vec<Founder> {
    let mut d = Dice(seed.wrapping_mul(2654435761).wrapping_add(7));
    let kinds = [
        (Kind::Plant, 6, 260.0, [0.15, 0.10, 0.12, 0.08, 0.05, 0.08, 0.25, 0.02, 0.07, 0.04, 0.03, 0.01]),
        (Kind::Grazer, 4, 520.0, [0.14, 0.10, 0.13, 0.09, 0.06, 0.14, 0.0, 0.11, 0.07, 0.08, 0.07, 0.01]),
        (Kind::Hunter, 3, 980.0, [0.13, 0.09, 0.11, 0.08, 0.06, 0.16, 0.0, 0.13, 0.05, 0.11, 0.08, 0.0]),
    ];
    // Signals 0 to 15 are senses, 28 swims, 29 turns, 30 opens the mouth.
    let wiring: [&[(u32, u32, f32)]; 3] = [
        &[(0, 28, 0.25), (1, 28, -0.8), (3, 28, 0.8), (2, 29, 1.8), (8, 29, -1.0), (15, 29, 0.5), (0, 30, -1.5)],
        &[(0, 28, 0.55), (13, 28, -0.4), (5, 28, 0.7), (7, 28, 0.5), (4, 29, 1.2), (6, 29, 1.0), (8, 29, -1.6), (9, 28, -0.7), (0, 30, 1.0), (15, 29, 0.5)],
        &[(0, 28, 0.75), (7, 28, 0.7), (6, 29, 1.9), (4, 29, 0.2), (0, 30, 1.2), (12, 28, -0.4), (15, 29, 0.6), (14, 29, 0.25)],
    ];
    let hues = [[0.30, 0.42], [0.08, 0.95], [0.78, 0.90]];
    let mut out = Vec::new();
    for (k, (kind, count, size, share)) in kinds.into_iter().enumerate() {
        for i in 0..count {
            let mut want = share;
            for w in &mut want {
                *w *= 0.88 + 0.24 * d.roll();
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
            // Hues run around the colour circle; grazers cross from yellow back to orange.
            let hue = match kind {
                Kind::Grazer => (0.95 + 0.17 * spread).fract(),
                _ => hues[k][0] + (hues[k][1] - hues[k][0]) * spread + if kind == Kind::Plant { 0.12 * spread } else { 0.0 },
            };
            let mut n = name(&mut d);
            while out.iter().any(|f: &Founder| f.name == n) {
                n = name(&mut d);
            }
            out.push(Founder {
                name: n,
                kind,
                genes: Genes { want, size: size * (0.85 + 0.3 * d.roll()), hue, life: 300.0 + 200.0 * d.roll(), kind: k as u32 },
                links,
            });
        }
    }
    out
}
