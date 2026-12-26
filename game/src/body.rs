//! What a body with certain genes can do, worked out with the same formulas as in life.wgsl for a grown, healthy cell in
//! good water. Whoever changes a formula there changes it here, too.
use crate::species::Genes;
use crate::world::BALANCE;

/// The number of flagella and so on is always a share of the body.
const SKIN: usize = 0;
const WALL: usize = 1;
const RIBOSOMES: usize = 4;
const MITOCHONDRIA: usize = 8;
const CHLOROPLASTS: usize = 9;
const LYSOSOMES: usize = 10;
const FOOD_VACUOLES: usize = 12;
const ACTIN: usize = 18;
const FILAMENTS: usize = 19;
const FLAGELLA: usize = 20;
const CILIA: usize = 21;
const EYE: usize = 22;

fn dot<const N: usize>(a: [f32; N], b: [f32; N]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}
fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// How much chalk a cell carries around in the long run, for each part of its body.
fn shell(g: &Genes) -> f32 {
    0.25 * g.coat[0]
}
pub fn eats(g: &Genes) -> bool {
    g.want[FOOD_VACUOLES] > 0.01
}

/// The share of its outer membrane that is free for each way to make sugar. See `film` in `live`.
fn film(g: &Genes) -> f32 {
    1.0 / (2.0 * g.skin_light + g.skin_vent + g.bond[1] + g.bond[2] + g.bond[3]).max(1.0)
}

/// How much a cell both makes its own food and has a mouth, from 0 to 1. See `torn` in `live`.
fn torn(g: &Genes) -> f32 {
    let w = &g.want;
    let outside = film(g) * w[SKIN].min(0.4) * (130.0 / g.size.max(40.0)).sqrt().min(1.0);
    let maker = ((w[CHLOROPLASTS] + g.skin_light * outside) / 0.03).max(2.0 * (g.skin_vent + g.bond[1] + g.bond[2] + g.bond[3])).clamp(0.0, 1.0);
    maker * (25.0 * w[LYSOSOMES].min(1.5 * w[FOOD_VACUOLES])).clamp(0.0, 1.0)
}

/// Units of the world in a second, at full strength in water of 20 degrees. See `swim`.
pub fn speed(g: &Genes) -> f32 {
    let (w, k) = (&g.want, &g.kinds);
    let heavy = (shell(g) + 0.5 * g.wall_kinds()[3] * w[WALL]).min(0.3);
    let tail = 1.0 + 0.3 * k[0] * ((g.size - 200.0) / 300.0).clamp(-1.0, 1.0) - 0.15 * k[1];
    let hairs = 0.5 * (1.0 + 0.7 * k[2]) * (1.0 - 0.6 * k[3]);
    let still = (1.0 + 0.2 * g.form[0] - 0.25 * g.form[1]) * (1.0 - 0.2 * g.rear) * (1.0 - 0.8 * heavy) * (1.0 - 0.25 * g.spikes - 0.15 * g.skin[3] - 0.2 * g.sea[3]);
    let swims = 26.0 * ((w[FLAGELLA] * tail * tail + hairs * w[CILIA]).max(0.0)).sqrt();
    // Those who hold on to the ground stay where they are.
    still.max(0.0) * swims * (1.0 - 0.8 * step(0.1, 0.5, g.coat[3])) / 1.1
}
/// Energy in a second for each part of the body, while it swims half the time. See `live`.
pub fn upkeep(g: &Genes) -> f32 {
    let (w, k) = (&g.want, &g.kinds);
    let meat = step(0.35, 0.65, g.taste);
    let calm = 0.045 * (180.0 / g.size.max(40.0)).powf(0.2) * if eats(g) { BALANCE[0] + (BALANCE[1] - BALANCE[0]) * meat } else { 1.0 };
    let strokes = w[FLAGELLA] * (0.8 + 0.2 * k[0] + 0.1 * k[1]) + w[CILIA] * 0.5 * (1.0 + 0.4 * k[2]);
    let weapons = dot(g.arms, [0.004, 0.004, 0.002, 0.010]) + 0.0015 * g.glow + 0.008 * g.spikes + 0.07 * shell(g) + 0.003 * g.ill[1];
    let build = 0.001 * (g.form[0] + g.form[1]) + 0.002 * (g.coat[1] + g.coat[2] + g.coat[3]) + 0.001 * g.repair + 0.002 * g.helper + dot(g.sea, [0.001, 0.001, 0.001, 0.0015]) + 0.002 * g.lodge[0] + 0.002 * g.lodge[1];
    let skins = dot(g.wall_kinds(), [0.008, 0.0, 0.01, 0.006]) * w[WALL] + dot(g.skin, [0.0006, 0.0012, 0.002, 0.006]) + 0.003 * g.ether;
    let mouth = 0.002 * g.cut.iter().sum::<f32>() + dot(g.eat, [0.015, 0.006, 0.02, 0.002]) + 0.004 * k[16] + 0.005 * g.outside + 0.001 * g.leftover;
    let versions = 0.0012 * (k[10] + k[11] + k[14] + k[15]) + 0.005 * k[5] + 0.0015 * (k[4] + k[18] + k[19] + k[20]) + 0.001 * (k[21] + k[24] + k[25] + k[12] + k[13]) + 0.0032 * k[26];
    let others = 0.0005 * g.bond[0] + 0.001 * (g.bond[1] + g.bond[2] + g.bond[3]) + 0.001 * g.guest[3] + 0.0006 * (g.pact[0] + g.pact[1] + g.pact[2]) + 0.002 * g.nitro;
    let long = 0.004 * (g.life.max(60.0) / 300.0).log2();
    let brain = 0.001 * (128.0 - 16.0 * (6.8 * k[23]).floor()) / g.size.max(40.0);
    (calm + 0.5 * strokes + weapons + build + skins + mouth + versions + others + long + brain + 0.02 * torn(g)).max(0.0)
}
/// How hard it bites, and the weapons that hurt without a bite. See `scatter`.
pub fn bite(g: &Genes) -> f32 {
    let w = &g.want;
    let mouth = if eats(g) { 4.0 * (w[LYSOSOMES] + w[ACTIN] + w[FOOD_VACUOLES]) } else { 0.0 };
    let helps = if eats(g) { 0.25 * g.eat[0] + 0.15 * g.eat[2] + 0.25 * g.eat[3] + 0.08 * g.cut.iter().sum::<f32>() } else { 0.0 };
    mouth + helps + 0.3 * g.eat[1] + g.arms[0] * (0.25 + 0.75 * g.arms[1]) * 0.5 + 0.1 * g.arms[1]
}
/// What a mouth has to be stronger than. See `scatter`.
pub fn defence(g: &Genes) -> f32 {
    let w = &g.want;
    let tough = dot(g.wall_kinds(), [6.8, 4.5, 5.6, 6.8]) * w[WALL].min(0.3);
    let armour = 1.4 * w[SKIN].min(0.3) + 1.2 * w[FILAMENTS] + 0.8 * shell(g) + 0.12 + 0.05 * g.form[0] + 0.08 * g.form[1] + 0.25 * g.spikes + 0.25 * g.skin[3] + 0.12 * g.skin[1] + 0.25 * g.sea[3]
        // Many have no enzyme for a wall, so it counts for half.
        + 0.5 * tough;
    1.1 * (1.0 - (-armour / 1.1).exp())
        // Weapons scare off, and who jerks away or startles gets out of a mouth.
        + 0.2 * g.arms[0] + 0.15 * g.arms[1] + 0.2 * g.arms[3] * (1.0 - 0.8 * (14.0 * w[WALL]).min(1.0)) + 0.15 * g.glow
        // Only larger ones can swallow it at all.
        + 0.25 * (g.size / 300.0).max(0.1).log2()
}
/// Sugar in a second for each part of the body, in good light or good hunting water. See `live`.
pub fn income(g: &Genes) -> f32 {
    let w = &g.want;
    let outside = film(g) * w[SKIN].min(0.4) * (130.0 / g.size.max(40.0)).sqrt().min(1.0);
    let light = 0.35 * (1.0 - 0.3 * g.coat[2]);
    let green = 1.7 * light * (w[CHLOROPLASTS] + g.skin_light * outside);
    let stone = 1.7 * outside * (0.4 * g.skin_vent + 0.3 * (g.bond[1] + g.bond[2] + g.bond[3]));
    let scraps = 0.15 * (0.12 * g.outside + 0.5 * g.leftover * w[SKIN]) + if eats(g) { 0.3 * w[LYSOSOMES].min(2.0 * w[FOOD_VACUOLES]) * (1.0 + 1.5 * g.coat[3]) } else { 0.0 };
    // What comes into reach of its mouth, and how well it knows where to go.
    let hunts = if eats(g) {
        let radius = 0.045 * g.size.sqrt() * (1.0 + 0.4 * g.form[1]);
        let sight = 1.0 + 8.0 * w[EYE] * (1.0 + g.kinds[4]) + 0.3 * g.eat[3];
        let mouth = (bite(g) / 0.6).min(1.6);
        0.022 * radius * (0.6 + 0.25 * speed(g)) * sight * mouth
    } else {
        0.0
    };
    (green + stone) * (1.0 - 0.85 * torn(g)) + scraps + hunts
}
/// How much of its ribosomes' work goes into abilities instead of its body. The same sum as `load` in `live`.
pub fn load(g: &Genes) -> f32 {
    let k = &g.kinds;
    dot(g.arms, [0.05, 0.05, 0.03, 0.09]) + 0.04 * g.glow + 0.125 * g.spikes + 0.02 * (g.helper + g.repair)
        + 0.01 * g.form[0] + 0.025 * g.form[1] + dot(g.coat, [0.18, 0.025, 0.01, 0.02]) + dot(g.eat, [0.16, 0.05, 0.15, 0.03])
        + 0.015 * g.cut.iter().sum::<f32>() + dot(g.skin, [0.015, 0.008, 0.03, 0.075]) + 0.04 * g.ether + 0.045 * g.outside + 0.02 * g.leftover
        + 0.38 * g.nitro + 0.03 * g.ill[1] + dot(g.bond, [0.01, 0.02, 0.07, 0.06]) + 0.02 * g.guest[3] + dot([g.pact[0], g.pact[1], g.pact[2], 0.0], [0.09, 0.01, 0.01, 0.0])
        + dot(g.sea, [0.02, 0.02, 0.015, 0.02]) + 0.04 * g.lodge[0] + 0.02 * g.lodge[1] + 0.125 * k[5] + 0.26 * k[26] + 0.06 * (k[8] + k[16])
        + 0.01 * k.iter().sum::<f32>()
}
/// How many times longer everything takes to build because of that.
pub fn slowed(g: &Genes) -> f32 {
    let load = load(g);
    1.0 + load * (1.0 + 2.0 * load)
}
/// Seconds from birth to division with enough food, and how many children there are for each. See `live`.
pub fn growing(g: &Genes) -> f32 {
    let w = &g.want;
    let k = &g.kinds;
    let genome = g.genome() as f32;
    let far = if eats(g) { 1.0 } else { (320.0 / g.size.max(40.0)).powf(1.4).min(1.15) };
    let packed = if g.want[2] > 0.0 { 1.0 } else { 1.5 };
    let quick = (400.0 / g.life.max(60.0)).powf(0.3) * (1.0 - genome * packed / g.size.max(40.0)).max(0.3).powi(2) * far * (1.0 - 0.5 * torn(g) * (g.size / 600.0).min(1.0).max(1.6 * (g.skin_vent + g.bond[1] + g.bond[2] + g.bond[3]).min(0.5))) / slowed(g);
    let build = 0.5 / (1.2 * w[RIBOSOMES].max(0.01) * 0.35 * quick);
    let copy = genome / (3.5 * (1.0 + 0.6 * k[22] - 0.15 * k[21]));
    let split = 5.0 / (1.0 + 0.9 * k[22] - 0.4 * k[21]);
    // Without power stations there is less energy to build with.
    let power = 0.7 + 0.3 * (w[MITOCHONDRIA] / 0.08).min(1.3);
    (build + copy) / power + split
}

/// Speed, energy need, bite, protection, finding food and offspring, each from 0 to 100.
pub fn points(g: &Genes) -> [f32; 6] {
    // A large cell needs more as a whole, even though each part needs a little less.
    let need = upkeep(g) * g.size;
    let spare = income(g) / upkeep(g).max(0.01);
    [
        100.0 * speed(g) / 13.0,
        100.0 * (need / 2.5).max(1.0).ln() / 64f32.ln(),
        100.0 * bite(g) / 2.0,
        100.0 * defence(g) / 2.4,
        100.0 * (spare / 3.0).max(0.0).sqrt().min(1.0),
        100.0 * (14.0 / growing(g)).sqrt().min(1.0),
    ]
    .map(|v| v.clamp(2.0, 100.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::{founders, Kind, Start};

    #[test]
    fn bodies_do_what_their_genes_say() {
        let all = founders(9, Start::Full);
        for f in &all {
            println!("{:>12} {} {:?} speed {:.1} upkeep {:.3} bite {:.2} defence {:.2} income {:.3} growing {:.0}", f.name, f.genes.kind, points(&f.genes).map(|v| v.round()), speed(&f.genes), upkeep(&f.genes), bite(&f.genes), defence(&f.genes), income(&f.genes), growing(&f.genes));
        }
        let mean = |k: Kind, n: usize| {
            let v: Vec<f32> = all.iter().filter(|f| f.genes.kind == k as u32).map(|f| points(&f.genes)[n]).collect();
            v.iter().sum::<f32>() / v.len() as f32
        };
        assert!(mean(Kind::Hunter, 0) > mean(Kind::Plant, 0) && mean(Kind::Hunter, 2) > mean(Kind::Plant, 2) + 20.0 && mean(Kind::Hunter, 1) > mean(Kind::Plant, 1));
        // Whatever helps costs something.
        let plain = all[0].genes;
        for change in [|g: &mut Genes| g.arms[0] = 1.0, |g: &mut Genes| g.spikes = 1.0, |g: &mut Genes| g.skin[3] = 1.0, |g: &mut Genes| g.sea[3] = 1.0] {
            let mut g = plain;
            change(&mut g);
            assert!(defence(&g) > defence(&plain) && upkeep(&g) > upkeep(&plain));
        }
    }

    #[test]
    fn nobody_is_a_master_of_everything() {
        let all = founders(9, Start::Full);
        let first = |k: Kind| all.iter().find(|f| f.genes.kind == k as u32).unwrap().genes;
        let grazer = Genes { skin_light: 0.0, ..first(Kind::Grazer) };
        // A few chloroplasts in an eater don't make up for what they cost it.
        let mut green = grazer;
        green.want[CHLOROPLASTS] = 0.06;
        let green = green.tidy();
        assert_eq!(green.kind, Kind::Grazer as u32);
        assert!(torn(&green) > 0.5 && torn(&grazer) == 0.0 && upkeep(&green) > 1.1 * upkeep(&grazer));
        // Who makes most of its food counts by that, even with a mouth.
        let mut leafy = grazer;
        leafy.want[CHLOROPLASTS] = 0.3;
        assert_eq!(leafy.tidy().kind, Kind::Plant as u32);
        // Large bodies need less for each part.
        assert!(upkeep(&Genes { size: 1000.0, ..grazer }) < upkeep(&Genes { size: 300.0, ..grazer }));
    }
}
