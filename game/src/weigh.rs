//! Weighs every gene: what does more or less of it bring a cell that lives in a grown world? After a while, every cell of a
//! world gets one small change to its genes, by lot, and a mark that its children inherit. Then nothing changes any more, and
//! the world decides. Whoever leaves more children than those who only got the mark carries a gene that pays off here.
use crate::soak::Soak;
use crate::species::{Dice, Genes, LINKS, ORGANELLES};
use crate::world::{Cell, Recipe, World, SIGNALS};
use std::collections::BTreeMap;

/// The signal that keeps the mark, see base.wgsl.
const MARK: usize = 47;
/// How many of the changes change nothing. They show how large luck is.
const PLAIN: usize = 12;
/// Long steps, as at high speed.
const STRIDE: u32 = 8;
const KINDS: [&str; 4] = ["plants", "grazers", "hunters", "simple"];

type Change = Box<dyn Fn(&mut Genes)>;
/// The links of a brain: from, to and how strongly, then what was learned.
type Rewire = Box<dyn Fn(&mut [[u32; 2]], &mut Dice)>;

/// Where a cell lived when it got its mark.
pub const PLACES: [&str; 6] = ["open water", "right below the surface", "deep down", "icy water", "salty pools", "hot vents"];
pub fn place(w: &World, pos: [f32; 2]) -> usize {
    let [wide, high] = w.water_size();
    let [x, y] = [(pos[0] / 2.0) as u32 % wide, ((pos[1] / 2.0) as u32).min(high - 1)];
    let g = w.land[(y * wide + x) as usize];
    let depth = pos[1] / w.size[1] * w.side;
    match (g >> 24) & 7 {
        4 => 3,
        5 => 4,
        _ if (g >> 16) & 255 > 25 => 5,
        _ if depth < 0.05 => 1,
        _ if depth > 0.95 => 2,
        _ => 0,
    }
}

/// Every change that is tried, with its name. "+" is much more of a gene, "x" a factor, and "no" none of it.
fn changes() -> Vec<(String, Change)> {
    let mut all: Vec<(String, Change)> = Vec::new();
    for n in 0..PLAIN {
        all.push((format!("nothing {n}"), Box::new(|_| {})));
    }
    for (n, name) in ORGANELLES.iter().enumerate() {
        all.push((format!("{name} x1.5"), Box::new(move |g| g.want[n] *= 1.5)));
        all.push((format!("{name} x0.6"), Box::new(move |g| g.want[n] *= 0.6)));
        if crate::species::ESSENTIAL >> n & 1 == 0 {
            all.push((format!("no {name}"), Box::new(move |g| g.want[n] = 0.0)));
        }
    }
    for f in [0.7, 1.4] {
        all.push((format!("size x{f}"), Box::new(move |g| g.size *= f)));
    }
    for f in [0.5, 2.0] {
        all.push((format!("life x{f}"), Box::new(move |g| g.life *= f)));
    }
    for d in [-0.25, 0.25] {
        all.push((format!("taste {d:+}"), Box::new(move |g| g.taste += d)));
        all.push((format!("warm {d:+}"), Box::new(move |g| g.warm += d)));
    }
    for f in [0.6, 1.5] {
        all.push((format!("skin light x{f}"), Box::new(move |g| g.skin_light *= f)));
        all.push((format!("skin vent x{f}"), Box::new(move |g| g.skin_vent *= f)));
    }
    // The first cells with a guest: what do they get out of it?
    all.push(("some mitochondria".into(), Box::new(|g| g.want[8] = g.want[8].max(0.08))));
    all.push(("some chloroplasts".into(), Box::new(|g| g.want[9] = g.want[9].max(0.08))));
    macro_rules! row {
        ($field:ident, $names:expr) => {
            for (n, name) in $names.iter().enumerate() {
                all.push((format!("+{name}"), Box::new(move |g| g.$field[n] = (g.$field[n] + 0.5).min(1.0))));
            }
        };
    }
    row!(arms, ["darts", "venom", "antidote", "snap muscles"]);
    row!(form, ["long", "arms", "more arms", "bent"]);
    row!(coat, ["shell", "floats", "sunscreen", "stalk"]);
    row!(eat, ["piercing", "bursting", "biting", "pack hunting"]);
    row!(walls, ["cellulose", "mesh", "chitin", "glass"]);
    row!(cut, ["cuts cellulose", "cuts mesh", "cuts chitin", "cuts glass"]);
    row!(skin, ["soft skin", "stiff skin", "double skin", "slimy coat"]);
    row!(sea, ["salt", "pressure", "alarm smell", "slime mat"]);
    row!(pact, ["docks", "shares", "remembers cheaters"]);
    row!(kinds, crate::parts::VERSIONS[crate::parts::COPIES..][..28].iter().map(|v| v.name).collect::<Vec<_>>());
    let one: [(&str, fn(&mut Genes) -> &mut f32); 21] = [
        ("helpers", |g| &mut g.helper),
        ("repair", |g| &mut g.repair),
        ("glow", |g| &mut g.glow),
        ("tail in front", |g| &mut g.rear),
        ("spikes", |g| &mut g.spikes),
        ("nitroplasts", |g| &mut g.nitro),
        ("cannibal", |g| &mut g.cannibal),
        ("archaeal skin", |g| &mut g.ether),
        ("digests outside", |g| &mut g.outside),
        ("leftovers", |g| &mut g.leftover),
        ("cutting enzymes", |g| &mut g.ill[1]),
        ("jumping genes", |g| &mut g.ill[3]),
        ("mixes genes", |g| &mut g.bond[0]),
        ("eats methane", |g| &mut g.bond[1]),
        ("lives from ammonium", |g| &mut g.bond[2]),
        ("lives from iron", |g| &mut g.bond[3]),
        ("hydrogenosomes", |g| &mut g.guest[0]),
        ("chromatophores", |g| &mut g.guest[1]),
        ("makes methane", |g| &mut g.guest[3]),
        ("lodges", |g| &mut g.lodge[0]),
        ("learns fast", |g| &mut g.lodge[1]),
    ];
    for (name, of) in one {
        all.push((format!("+{name}"), Box::new(move |g| *of(g) = (*of(g) + 0.5).min(1.0))));
    }
    all.push(("less repair".into(), Box::new(|g| g.repair *= 0.3)));
    all.push(("less helpers".into(), Box::new(|g| g.helper *= 0.3)));
    all.push(("unarmed".into(), Box::new(|g| g.arms = [0.0; 4])));
    all
}

/// What shows whether brains are worth their price: without some senses, without some wishes, or wired by chance.
fn brains() -> Vec<(String, Rewire)> {
    // A sense that nobody has.
    const NOTHING: u32 = 45;
    fn deaf(from: &'static [u32]) -> Rewire {
        Box::new(move |all, _| all.iter_mut().filter(|l| from.contains(&(l[0] & 127))).for_each(|l| *l = [l[0] & 0x3f00 | NOTHING, 0]))
    }
    fn mute(to: u32) -> Rewire {
        Box::new(move |all, _| all.iter_mut().filter(|l| l[0] >> 8 & 63 == to).for_each(|l| *l = [l[0] & 0x3f00 | NOTHING, 0]))
    }
    let mut all: Vec<(String, Rewire)> = Vec::new();
    for n in 0..PLAIN {
        all.push((format!("nothing {n}"), Box::new(|_, _| {})));
    }
    all.push(("no brain".into(), Box::new(|all, _| all.iter_mut().for_each(|l| *l = [l[0] & 0x3f00 | NOTHING, 0]))));
    all.push(("wired by chance".into(), Box::new(|all, d| all.iter_mut().for_each(|l| *l = [l[0] & 0xffff_c0ff | (16 + (d.roll() * 16.0) as u32 % 16) << 8, 0]))));
    all.push(("forgot what it learned".into(), Box::new(|all, _| all.iter_mut().for_each(|l| l[1] = 0))));
    all.push(("half as strong".into(), Box::new(|all, _| all.iter_mut().for_each(|l| *l = [l[0] & 0xffff | (((l[0] as i32 >> 16) / 2) as u32) << 16, l[1]]))));
    for (name, from) in [
        ("light", &[1, 2, 3][..]),
        ("the smell of food", &[4, 5, 13]),
        ("the smell of prey", &[6, 7]),
        ("the smell of enemies", &[8, 9]),
        ("its own energy", &[10, 12]),
        ("touch", &[11, 70, 71]),
        ("clock and chance", &[14, 15]),
        ("warmth, salt and gases", &[32, 33, 34, 35]),
        ("up, down and depth", &[37, 38, 74]),
        ("relatives", &[39, 43, 44]),
        ("harm inside", &[41, 42, 55, 75]),
        ("usable chemicals", &[48, 49, 50]),
        ("danger", &[51, 52, 53]),
        ("storms and shaking", &[36, 54]),
        ("eyes for others", &[64, 65, 66, 67]),
        ("flashes", &[40, 68, 69]),
        ("alarm", &[72, 73]),
        ("thoughts", &[16, 17, 18, 19, 56, 57, 58, 59, 60, 61, 62, 63]),
    ] {
        all.push((format!("no sense of {name}"), deaf(from)));
    }
    for (name, to) in [("swim", 28), ("turn", 29), ("open its mouth", 30), ("fire", 20), ("stretch", 21), ("change its smell", 22), ("flash", 23), ("dive", 24), ("grip", 25), ("grow", 26), ("rest", 27), ("divide", 31)] {
        all.push((format!("no wish to {name}"), mute(to)));
    }
    all
}

/// Lets `worlds` worlds grow for `first` minutes, changes their cells, and counts them after `then` more minutes.
/// `only` picks what is weighed: "brain", or genes of which the name holds it.
pub fn run(recipe: Recipe, first: u32, then: u32, worlds: u32, only: &str, out: Option<&std::path::Path>) -> Result<(), String> {
    let s = Soak::new()?;
    let (genes, brains) = if only == "brain" { (Vec::new(), brains()) } else {
        let names: Vec<&str> = only.split(',').collect();
        (changes().into_iter().filter(|(n, _)| n.starts_with("nothing") || names.iter().any(|o| n.contains(o))).collect(), Vec::new())
    };
    let all: Vec<&String> = genes.iter().map(|c| &c.0).chain(brains.iter().map(|c| &c.0)).collect();
    // For each kind and change: how much faster than the others it grew, once for every world, and how many cells there were.
    let mut found: BTreeMap<(usize, usize), (Vec<f64>, u32)> = BTreeMap::new();
    // The same for each place, over all kinds of life.
    let mut at_home: BTreeMap<(usize, usize), (Vec<f64>, u32)> = BTreeMap::new();
    let mut text = format!("{}, {} cells, {first} minutes before and {then} after\n", s.card, recipe.scale);
    for world in 0..worlds {
        let mut w = World::new(&s.device, &s.queue, &s.pipes, Recipe { seed: recipe.seed + world, ..recipe });
        for _ in 0..first {
            s.steps(&mut w, 1800, STRIDE);
            let alive = s.count(&mut w).alive;
            if w.crowded(alive) {
                w.grow(&s.device, &s.queue, &s.pipes);
            }
        }
        let before = s.count(&mut w).kinds;
        let copy = w.export(&s.device, &s.queue, &s.pipes);
        s.wait();
        let mut bytes = copy.read().ok_or("nothing came back from the card")?;
        let (n, long) = (w.capacity() as usize, size_of::<Cell>());
        let genes_at = w.genes_in_export().start;
        let mut dice = Dice(recipe.seed.wrapping_add(world).wrapping_mul(7919));
        for i in 0..n {
            let c: Cell = bytemuck::pod_read_unaligned(&bytes[i * long..][..long]);
            if c.alive == 0 {
                continue;
            }
            let at = genes_at + i * size_of::<Genes>();
            let mut g: Genes = bytemuck::pod_read_unaligned(&bytes[at..][..size_of::<Genes>()]);
            let (home, kind) = (g.home, g.kind as usize % 4);
            let which = (dice.roll() * all.len() as f32) as usize % all.len();
            if let Some(change) = genes.get(which) {
                change.1(&mut g);
            } else {
                let links = &mut bytes[n * (long + SIGNALS * 4) + i * LINKS * 8..][..LINKS * 8];
                let mut brain: Vec<[u32; 2]> = bytemuck::pod_collect_to_vec(links);
                brains[which].1(&mut brain, &mut dice);
                links.copy_from_slice(bytemuck::cast_slice(&brain));
            }
            g = Genes { home, ..g.tidy() };
            bytes[at..][..size_of::<Genes>()].copy_from_slice(bytemuck::bytes_of(&g));
            let mark = ((which * 4 + kind) * PLACES.len() + place(&w, c.pos) + 1) as f32;
            bytes[n * long + (i * SIGNALS + MARK) * 4..][..4].copy_from_slice(&mark.to_le_bytes());
        }
        let count = |bytes: &[u8], n: usize| {
            let mut sums = vec![[[0u32; 6]; 4]; all.len()];
            for i in 0..n {
                let c: Cell = bytemuck::pod_read_unaligned(&bytes[i * long..][..long]);
                let mark: f32 = bytemuck::pod_read_unaligned(&bytes[n * long + (i * SIGNALS + MARK) * 4..][..4]);
                if c.alive == 1 && mark >= 1.0 {
                    let m = mark as usize - 1;
                    sums[m / 6 / 4][m / 6 % 4][m % 6] += 1;
                }
            }
            sums
        };
        let start = count(&bytes, n);
        // From here on nothing changes any more but the numbers of cells.
        let still = Recipe { mutation: 0.0, ..w.recipe };
        let mut w = World::restore(&s.device, &s.queue, &s.pipes, still, w.age(), w.tick(), w.tree.clone(), &bytes).ok_or("the changed world does not open")?;
        for _ in 0..then {
            s.steps(&mut w, 1800, STRIDE);
            let alive = s.count(&mut w).alive;
            if w.crowded(alive) {
                w.grow(&s.device, &s.queue, &s.pipes);
            }
        }
        let copy = w.export(&s.device, &s.queue, &s.pipes);
        s.wait();
        let end = count(&copy.read().ok_or("nothing came back from the card")?, w.capacity() as usize);
        text += &format!("seed {}: {before:?} -> {:?}\n", recipe.seed + world, s.count(&mut w).kinds);
        type Sums = Vec<[[u32; 6]; 4]>;
        let add = |found: &mut BTreeMap<(usize, usize), (Vec<f64>, u32)>, rows: usize, of: &dyn Fn(&Sums, usize, usize) -> u32, least: f64| {
            for k in 0..rows {
                let sum = |all: &Sums| (0..PLAIN).map(|v| of(all, v, k)).sum::<u32>() as f64;
                if sum(&start) < least || sum(&end) < least / 2.0 {
                    continue;
                }
                let usual = sum(&end) / sum(&start);
                for v in 0..all.len() {
                    let (was, is) = (of(&start, v, k), of(&end, v, k));
                    if was >= 8 {
                        let e = found.entry((k, v)).or_default();
                        e.0.push(((is as f64 + 0.5) / (was as f64 + 0.5) / usual).ln());
                        e.1 += was;
                    }
                }
            }
        };
        add(&mut found, 4, &|all, v, k| all[v][k].iter().sum(), 60.0);
        add(&mut at_home, 6, &|all, v, p| all[v].iter().map(|k| k[p]).sum(), 60.0);
        if let Some(p) = out {
            std::fs::write(p, &text).map_err(|e| e.to_string())?;
        }
        eprintln!("world {world} is done");
    }
    for (found, names) in [(&found, &KINDS[..]), (&at_home, &PLACES[..])] {
        for (k, name) in names.iter().enumerate() {
            let mut rows: Vec<(f64, f64, u32, &str)> = found.iter().filter(|(at, _)| at.0 == k).map(|((_, v), (logs, cells))| {
                let n = logs.len() as f64;
                let mean = logs.iter().sum::<f64>() / n;
                let spread = (logs.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0) / n).sqrt();
                (mean, spread, *cells, all[*v].as_str())
            }).collect();
            rows.sort_by(|a, b| b.0.total_cmp(&a.0));
            text += &format!("\n{name}: times as many after {then} minutes as without the change, spread between worlds, cells at the start\n");
            for (mean, spread, cells, name) in rows {
                text += &format!("{:>6.2}  +-{:.2}  {cells:>6}  {name}\n", mean.exp(), spread);
            }
        }
    }
    print!("{text}");
    out.map_or(Ok(()), |p| std::fs::write(p, &text).map_err(|e| e.to_string()))
}
