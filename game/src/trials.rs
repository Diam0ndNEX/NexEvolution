//! Tries things out on whole worlds: every power and event on copies of one grown world, and every kind of world there is.
//! It shows what helps life, what harms it, and what does nothing at all.
use crate::god::{Act, Cells};
use crate::map::{Form, MapPlan, Size};
use crate::nature::Wild;
use crate::planet::Planet;
use crate::shape::Shape;
use crate::soak::Soak;
use crate::tale::{self, FATES};
use crate::tree;
use crate::world::{Cell, Recipe, World};

const STRIDE: u32 = 8;
/// How large the ring of a brush is, in world units, and how often it touches while someone holds it for three seconds.
const RING: f32 = 12.0;
const TOUCHES: u32 = 24;
const CAUSES: [(usize, &str); 12] = [
    (tale::EATEN, "eaten"), (tale::STARVED, "starved"), (2, "old"), (tale::POISONED, "poison"), (tale::BURST, "burst or dried"), (tale::CROWDED, "crowded"),
    (tale::SUNBURN, "sunburn"), (tale::WEATHER, "heat or cold"), (tale::BROKEN, "DNA"), (tale::VENOM, "venom"), (tale::ACID, "acid"), (tale::LYSED, "virus"),
];

/// How many died of what so far.
fn ends(w: &World) -> [u32; FATES] {
    let mut all = [0; FATES];
    w.tale.folks.iter().for_each(|f| all.iter_mut().zip(f.fates).for_each(|(a, b)| *a += b));
    all
}
fn died(before: [u32; FATES], after: [u32; FATES]) -> String {
    let all: Vec<(u32, &str)> = CAUSES.iter().map(|(k, name)| (after[*k].saturating_sub(before[*k]), *name)).collect();
    let sum = all.iter().map(|a| a.0).sum::<u32>().max(1);
    let mut most: Vec<_> = all.into_iter().filter(|a| a.0 * 200 > sum).collect();
    most.sort_by_key(|a| std::cmp::Reverse(a.0));
    most.iter().map(|(n, name)| format!("{name} {:.0}%", 100.0 * *n as f64 / sum as f64)).collect::<Vec<_>>().join(", ")
}
fn inside(cells: &[Cell], at: [f32; 2], wide: f32) -> (usize, f32) {
    let near: Vec<f32> = cells.iter().filter(|c| c.alive == 1).filter(|c| {
        let x = c.pos[0] - at[0];
        (x - wide * (x / wide).round()).hypot(c.pos[1] - at[1]) < RING
    }).map(|c| c.health).collect();
    (near.len(), near.iter().sum::<f32>() / near.len().max(1) as f32)
}

enum Try {
    Nothing,
    Brush(Shape),
    Act(fn(Cells) -> Act),
    Call(u32),
    Weather(fn(&mut crate::nature::Weather)),
}

/// Lets a world grow for `first` minutes and then tries everything on copies of it.
pub fn powers(recipe: Recipe, first: u32, only: &str, out: Option<&std::path::Path>) -> Result<(), String> {
    let s = Soak::new()?;
    let mut w = World::new(&s.device, &s.queue, &s.pipes, recipe);
    for _ in 0..first {
        s.steps(&mut w, 1800, STRIDE);
        let alive = s.count(&mut w).alive;
        if w.crowded(alive) {
            w.grow(&s.device, &s.queue, &s.pipes);
        }
    }
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    let bytes = copy.read().ok_or("nothing came back from the card")?;
    let n = w.capacity() as usize;
    let cells: Vec<Cell> = bytemuck::pod_collect_to_vec(&bytes[..n * size_of::<Cell>()]);
    // Where most cells live: the ring of the brushes.
    let wide = w.size[0];
    let at = cells.iter().filter(|c| c.alive == 1).step_by(97).map(|c| c.pos).max_by_key(|p| inside(&cells, *p, wide).0).ok_or("nobody is alive")?;
    let mut all: Vec<(String, Try)> = vec![("nothing".into(), Try::Nothing), ("nothing again".into(), Try::Nothing)];
    all.extend(Shape::ALL.map(|b| (format!("brush: {}", b.words().0), Try::Brush(b))));
    all.push(("heal".into(), Try::Act(Act::Heal)));
    all.push(("divide".into(), Try::Act(Act::Breed)));
    all.push(("remove".into(), Try::Act(Act::Remove)));
    all.push(("evolve".into(), Try::Act(Act::Evolve)));
    all.push(("lightning".into(), Try::Act(Act::Shock)));
    all.push(("sleep".into(), Try::Act(Act::Sleep)));
    for (name, call) in [("storm", tree::CALL_STORM), ("eruption", tree::CALL_ERUPTION), ("earthquake", tree::CALL_QUAKE), ("landslide", tree::CALL_SLIDE), ("ice age", tree::CALL_ICE), ("warm age", tree::CALL_WARM), ("meteor", tree::CALL_METEOR)] {
        all.push((format!("call: {name}"), Try::Call(call)));
    }
    for (i, h) in crate::happen::ALL.iter().enumerate() {
        all.push((format!("call: {}", h.name[0]), Try::Call(tree::CALL_HAPPEN + i as u32)));
    }
    // These last for all of the test, much longer than in a real sea.
    all.push(("weather: no wind".into(), Try::Weather(|w| w.wind = 0.15)));
    all.push(("weather: strong wind".into(), Try::Weather(|w| w.wind = 1.5)));
    all.push(("weather: weak magnetic field".into(), Try::Weather(|w| w.magnet = 0.05)));
    all.push(("weather: rain".into(), Try::Weather(|w| (w.rain, w.storm) = (0.7, 0.0))));
    all.push(("weather: ash".into(), Try::Weather(|w| w.eruption = 1.0)));
    all.push(("weather: dust in the air".into(), Try::Weather(|w| w.dust = 1.0)));
    all.retain(|(name, _)| name.starts_with("nothing") || name.contains(only));
    let mut text = format!("{}, {} cells, ring at {at:.0?} with {} cells\n", s.card, recipe.scale, inside(&cells, at, wide).0);
    text += "what: cells in the ring (health) after 3 seconds, 1 and 4 minutes | plants/grazers/hunters/simple after 1, 4 and 12 minutes | deaths in 12 minutes, of what\n";
    for (name, what) in all {
        let mut w = World::restore(&s.device, &s.queue, &s.pipes, recipe, w.age(), w.tick(), w.tree.clone(), &bytes).ok_or("the copy does not open")?;
        s.count(&mut w);
        let before = ends(&w);
        let mut done = true;
        match what {
            Try::Brush(b) => {
                w.strain = cells.iter().find(|c| c.alive == 1 && inside(&[**c], at, wide).0 == 1).map_or(0.5, |c| w.tree.lines.iter().find(|l| l.slot == c.species).map_or(0.5, |l| l.genes.ill[0]));
                for _ in 0..TOUCHES {
                    w.shape(&s.device, &s.queue, &s.pipes, b, at, RING);
                    s.steps(&mut w, 4, 1);
                }
            }
            Try::Act(act) => {
                w.act(&s.device, &s.queue, &s.pipes, act(Cells::Around { at, radius: RING }));
                s.steps(&mut w, 4 * TOUCHES, 1);
            }
            Try::Call(call) => {
                done = w.call_up(call, at[0] / wide);
                s.steps(&mut w, 4 * TOUCHES, 1);
            }
            Try::Weather(force) => {
                w.force = Some(force);
                s.steps(&mut w, 4 * TOUCHES, 1);
            }
            Try::Nothing => s.steps(&mut w, 4 * TOUCHES, 1),
        }
        let mut ring = vec![inside(&s.cells(&mut w), at, wide)];
        let mut kinds = Vec::new();
        for minutes in [1, 3, 8] {
            for _ in 0..minutes {
                s.steps(&mut w, 1800, STRIDE);
                let alive = s.count(&mut w).alive;
                if w.crowded(alive) {
                    w.grow(&s.device, &s.queue, &s.pipes);
                }
            }
            kinds.push(s.count(&mut w).kinds.map(|n| n.to_string()).join("/"));
            if minutes < 8 {
                ring.push(inside(&s.cells(&mut w), at, wide));
            }
        }
        let after = ends(&w);
        let sum = CAUSES.iter().map(|(k, _)| after[*k].saturating_sub(before[*k])).sum::<u32>();
        text += &format!("{name}{}: {} | {} | {sum}: {}\n", if done { "" } else { " (not here)" }, ring.iter().map(|(n, h)| format!("{n} ({h:.2})")).collect::<Vec<_>>().join(" "), kinds.join(" "), died(before, after));
        eprintln!("{name} is done");
        if let Some(p) = out {
            std::fs::write(p, &text).map_err(|e| e.to_string())?;
        }
    }
    print!("{text}");
    Ok(())
}

/// Lets every kind of world live for `minutes` and says who lives there, where, and of what they die.
pub fn worlds(recipe: Recipe, minutes: u32, only: &str, out: Option<&std::path::Path>) -> Result<(), String> {
    let s = Soak::new()?;
    let map = MapPlan::default();
    let mut all: Vec<(String, MapPlan)> = vec![("usual".into(), map), ("usual, other dice".into(), map)];
    all.extend(Planet::ALL.map(|p| (format!("planet: {}", p.words().0), MapPlan { planet: p, ..map })));
    all.extend(Form::ALL.map(|f| (format!("shape: {}", f.words().0), MapPlan { form: f, ..map })));
    all.extend(Size::ALL.map(|z| (format!("size: {}", z.words().0), MapPlan { size: z, ..map })));
    all.extend(Wild::ALL.map(|v| (format!("events: {}", v.words().0), MapPlan { wild: v, ..map })));
    all.retain(|(name, _)| name.contains(only));
    let mut text = format!("{}, {} cells, {minutes} minutes\nwhat: plants/grazers/hunters/simple after a third, two thirds and all of it | cells, and cells for 100 patches, in each place | deaths, of what\n", s.card, recipe.scale);
    for (name, map) in all {
        let mut w = World::new(&s.device, &s.queue, &s.pipes, Recipe { map, seed: recipe.seed + (name == "usual, other dice") as u32, ..recipe });
        let mut kinds = Vec::new();
        for minute in 1..=minutes {
            s.steps(&mut w, 1800, STRIDE);
            let c = s.count(&mut w);
            if w.crowded(c.alive) {
                w.grow(&s.device, &s.queue, &s.pipes);
            }
            if minute % (minutes / 3).max(1) == 0 {
                kinds.push(c.kinds.map(|n| n.to_string()).join("/"));
            }
        }
        let after = ends(&w);
        let [wide, high] = w.water_size();
        let mut room = [0u32; 6];
        for y in 0..high {
            for x in 0..wide {
                if w.land[(y * wide + x) as usize] & crate::map::ROCK == 0 {
                    room[crate::weigh::place(&w, [x as f32 * 2.0 + 1.0, y as f32 * 2.0 + 1.0])] += 1;
                }
            }
        }
        let mut home = [0u32; 6];
        for c in s.cells(&mut w).iter().filter(|c| c.alive == 1) {
            home[crate::weigh::place(&w, c.pos)] += 1;
        }
        let places: Vec<String> = (0..6).filter(|k| room[*k] > 0).map(|k| format!("{} {} ({:.0})", crate::weigh::PLACES[k], home[k], 100.0 * home[k] as f64 / room[k] as f64)).collect();
        text += &format!("{name}: {} | {} | {}\n", kinds.join(" "), places.join(", "), died([0; FATES], after));
        eprintln!("{name} is done");
        if let Some(p) = out {
            std::fs::write(p, &text).map_err(|e| e.to_string())?;
        }
    }
    print!("{text}");
    Ok(())
}

type Rule = (&'static str, &'static [(&'static str, &'static str)]);
/// Rules of the sea and of the inside of a cell that no gene stands for, each once weaker and once stronger.
#[rustfmt::skip]
const RULES: &[Rule] = &[
    ("nothing", &[]), ("nothing again", &[]),
    ("viruses find cells x0.5", &[("const SPREAD = 0.05", "const SPREAD = 0.025")]),
    ("viruses find cells x2.5", &[("const SPREAD = 0.05", "const SPREAD = 0.12")]),
    ("illness twice as fast", &[("P.dt / 25.0", "P.dt / 12.0")]),
    ("illness half as fast", &[("P.dt / 25.0", "P.dt / 50.0")]),
    ("viruses out of each cell x0.5", &[("clamp(b * 0.3, 15.0, 250.0)", "clamp(b * 0.15, 8.0, 125.0)")]),
    ("viruses out of each cell x2.5", &[("clamp(b * 0.3, 15.0, 250.0)", "clamp(b * 0.75, 40.0, 600.0)")]),
    ("more viruses sleep", &[("select(0.12, 0.8, clan", "select(0.4, 0.95, clan")]),
    ("viruses change faster", &[("(roll() + roll() - 1.0) * 0.07", "(roll() + roll() - 1.0) * 0.18")]),
    ("viruses last twice as long", &[("0.001 * exp2(1.4 *", "0.0005 * exp2(1.4 *"), ("0.004 * ultraviolet(depth_of(2.0", "0.002 * ultraviolet(depth_of(2.0")]),
    ("viruses begin x5", &[("P.dt * 0.0004 * (0.02 + sp.ill.w)", "P.dt * 0.002 * (0.02 + sp.ill.w)")]),
    ("parasites are digested x0.5", &[("P.dt * 0.014 * teeth", "P.dt * 0.007 * teeth")]),
    ("sunlight x0.7", &[("let shining = P.day *", "let shining = 0.7 * P.day *")]),
    ("sunlight x1.4", &[("let shining = P.day *", "let shining = 1.4 * P.day *")]),
    ("no nights", &[("let shining = P.day *", "let shining =")]),
    ("harsh light x0.4", &[("* P.uv /", "* 0.4 * P.uv /")]),
    ("harsh light x2.5", &[("* P.uv /", "* 2.5 * P.uv /")]),
    ("seasons x2.5", &[("P.climes.w * (P.season * P.green - 1.0)", "2.5 * P.climes.w * (P.season * P.green - 1.0)")]),
    ("no tides", &[("1.4 * P.tide", "0.0 * P.tide")]),
    ("tides x3", &[("1.4 * P.tide", "4.2 * P.tide")]),
    ("cost of living x0.7", &[("let upkeep = 0.045", "let upkeep = 0.0315")]),
    ("cost of living x1.4", &[("let upkeep = 0.045", "let upkeep = 0.063")]),
    ("sugar is split x0.5", &[("dt * 0.14 * bf * need", "dt * 0.07 * bf * need")]),
    ("sugar is split x2", &[("dt * 0.14 * bf * need", "dt * 0.28 * bf * need")]),
    ("mitochondria x0.5", &[("whole(dt * 1.1 * (1.0 - 0.55", "whole(dt * 0.55 * (1.0 - 0.55")]),
    ("mitochondria x2", &[("whole(dt * 1.1 * (1.0 - 0.55", "whole(dt * 2.2 * (1.0 - 0.55")]),
    ("genes are read x0.5", &[("whole(dt * 0.036 * bf * able(c.org[NUCLEUS]", "whole(dt * 0.018 * bf * able(c.org[NUCLEUS]")]),
    ("genes are read x2", &[("whole(dt * 0.036 * bf * able(c.org[NUCLEUS]", "whole(dt * 0.072 * bf * able(c.org[NUCLEUS]")]),
    ("ribosomes x0.5", &[("whole(dt * 1.8 * f32(c.org[RIBOSOMES])", "whole(dt * 0.9 * f32(c.org[RIBOSOMES])")]),
    ("ribosomes x2", &[("whole(dt * 1.8 * f32(c.org[RIBOSOMES])", "whole(dt * 3.6 * f32(c.org[RIBOSOMES])")]),
    ("folding and packing x0.3", &[("dt * 0.4 * f32(c.raw)", "dt * 0.2 * f32(c.raw)"), ("dt * 0.4 * f32(c.folded)", "dt * 0.2 * f32(c.folded)"), ("dt * 0.8 * f32(c.packed)", "dt * 0.25 * f32(c.packed)")]),
    ("folding and packing x3", &[("dt * 0.4 * f32(c.raw)", "dt * 1.8 * f32(c.raw)"), ("dt * 0.4 * f32(c.folded)", "dt * 1.8 * f32(c.folded)"), ("dt * 0.8 * f32(c.packed)", "dt * 2.4 * f32(c.packed)")]),
    ("parts wear out x0.3", &[("dt * 0.0011 * f32(PARTS)", "dt * 0.00025 * f32(PARTS)")]),
    ("parts wear out x3", &[("dt * 0.0011 * f32(PARTS)", "dt * 0.0024 * f32(PARTS)")]),
    ("peroxide x3", &[("f32(burn) * 0.055", "f32(burn) * 0.165")]),
    ("digestion x0.5", &[("whole(dt * 1.6 * (1.0 - 0.5 * torn)", "whole(dt * 0.8 * (1.0 - 0.5 * torn)")]),
    ("digestion x2", &[("whole(dt * 1.6 * (1.0 - 0.5 * torn)", "whole(dt * 3.2 * (1.0 - 0.5 * torn)")]),
    ("DNA is copied x0.5", &[("whole(dt * 3.5 *", "whole(dt * 1.75 *")]),
    ("DNA is copied x2", &[("whole(dt * 3.5 *", "whole(dt * 7.0 *")]),
    ("thin cells hold out x2", &[("whole(dt * bf * 0.006 * pace", "whole(dt * bf * 0.003 * pace"), ("digest_self(&c, whole(dt * bf * 0.006))", "digest_self(&c, whole(dt * bf * 0.003))")]),
    ("mistakes in copying x0.4", &[("P.mutation", "(0.4 * P.mutation)")]),
    ("mistakes in copying x2.5", &[("P.mutation", "(2.5 * P.mutation)")]),
    ("new species sooner", &[("const SPLIT = 0.35", "const SPLIT = 0.22")]),
    ("new species later", &[("const SPLIT = 0.35", "const SPLIT = 0.55")]),
];

/// Lets the same world live under each of the `RULES` in turn, to see which of them matter and which way they push.
pub fn rules(recipe: Recipe, minutes: u32, only: &str, out: Option<&std::path::Path>) -> Result<(), String> {
    let mut text = format!("{} cells, {minutes} minutes\nwhat: plants/grazers/hunters/simple after half and all of it | species alive | born | deaths, of what\n", recipe.scale);
    for (name, swaps) in RULES.iter().filter(|r| r.0.starts_with("nothing") || r.0.contains(only)) {
        *crate::world::SWAPS.write().expect("the swaps") = swaps.to_vec();
        let s = Soak::new()?;
        let mut w = World::new(&s.device, &s.queue, &s.pipes, recipe);
        let mut kinds = Vec::new();
        for minute in 1..=minutes {
            s.steps(&mut w, 1800, STRIDE);
            let c = s.count(&mut w);
            if w.crowded(c.alive) {
                w.grow(&s.device, &s.queue, &s.pipes);
            }
            if minute == minutes / 2 || minute == minutes {
                kinds.push(c.kinds.map(|n| n.to_string()).join("/"));
            }
        }
        let species = w.tree.lines.iter().filter(|l| l.alive()).count();
        let born: u32 = w.tale.folks.iter().map(|f| f.fates[tale::BORN]).sum();
        text += &format!("{name}: {} | {species} | {born} | {}\n", kinds.join(" "), died([0; FATES], ends(&w)));
        eprintln!("{name} is done");
        if let Some(p) = out {
            std::fs::write(p, &text).map_err(|e| e.to_string())?;
        }
    }
    print!("{text}");
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_rule_is_in_the_shaders() {
        let code = [include_str!("shaders/base.wgsl"), include_str!("shaders/life.wgsl"), include_str!("shaders/water.wgsl"), include_str!("shaders/decide.wgsl")].concat();
        for (name, swaps) in super::RULES {
            swaps.iter().for_each(|(old, _)| assert!(code.contains(old), "{name}: {old} is not there"));
        }
    }
}
