use crate::tale::unpair;
use crate::world::Closeup;
use crate::{
    groups::Group,
    god::{Act, Cells, Who},
    map::{generate, MapPlan, Wish, KIND_A, KIND_B, ROCK},
    shape::Shape,
    soak::Soak,
    species::{Genes, Start, ESSENTIAL, GENES_3, GENES_4, GENES_7, GENES_9, LINKS, OLDER_GENES, TABLE},
    tree::Tree,
    world::{older_slots, CELL_9, CELL_11, CHANNELS, CHANNELS_12, CHANNELS_6, CHANNELS_9, Cell, Recipe, Sky, Stats, World, BALANCE, DAY, MUTATION, NEWER_CELL, NEW_IN_3, NEW_IN_5, OLDER_SIGNALS, SIGNALS, SIGNALS_7, SIGNALS_9, YEAR},
};

fn world(s: &Soak, cells: u32, one: bool, start: Start, seed: u32) -> World {
    let w = World::new(&s.device, &s.queue, &s.pipes, Recipe { scale: cells, one_cell: one, start, map: MapPlan::classic([Wish::Any; 6]), seed, balance: BALANCE, mutation: MUTATION });
    s.wait();
    w
}

#[test]
fn matter_is_never_made_or_lost() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 4000, false, Start::Full, 3);
    let a = s.count(&mut w);
    assert!(a.alive > 1000 && a.carbon > 0 && a.nitrogen > 0);
    for _ in 0..6 {
        s.steps(&mut w, 300, 1);
        let b = s.count(&mut w);
        assert_eq!(a.matter(), b.matter());
        // Everyone alive was a founder or was born, and has not died.
        assert_eq!(b.alive, a.alive + b.born - b.starved - b.eaten - b.old);
    }
    let b = s.count(&mut w);
    assert!(b.born > 100 && b.eaten > 100, "life happens: {b:?}");
}

#[test]
fn a_saved_world_goes_on_as_before() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, false, Start::Full, 5);
    s.steps(&mut w, 601, 1);
    let a = s.count(&mut w);
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    let raw = copy.read().unwrap();
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, w.recipe, w.age(), w.tick(), w.tree.clone(), &raw).unwrap();
    let b = s.count(&mut back);
    assert_eq!((a.matter(), a.alive, a.species, a.born), (b.matter(), b.alive, b.species, b.born));
    // Saving the restored world gives the same bytes, so nothing was left behind.
    let again = back.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    assert!(again.read().unwrap() == raw);
    s.steps(&mut back, 600, 1);
    let c = s.count(&mut back);
    assert_eq!(a.matter(), c.matter());
    assert_eq!(c.alive, c.born + a.alive - a.born - (c.starved - a.starved) - (c.eaten - a.eaten) - (c.old - a.old));
    assert!(c.born > a.born);
    assert!(World::restore(&s.device, &s.queue, &s.pipes, w.recipe, 0.0, 0, w.tree.clone(), &raw[4..]).is_none());
}

/// How long a cell was in version 3.
const CELL_3: usize = CELL_9 - NEW_IN_5;

/// A saved world as version 9 kept it, without glass, alarm and parasites.
fn before_the_glass(w: &World, raw: &[u8]) -> Vec<u8> {
    let n = w.capacity() as usize;
    let patches = w.water_cells();
    let cut = |raw: &[u8], size: usize, to: usize| raw.chunks(size).flat_map(|c| &c[..to]).copied().collect::<Vec<u8>>();
    let (cells, rest) = raw.split_at(n * size_of::<Cell>());
    // Nobody had a tank yet, so its nitrate counts as the ammonium and oxygen that it is made of.
    let mut cells: Vec<Cell> = bytemuck::pod_collect_to_vec(cells);
    cells.iter_mut().for_each(|c| (c.ammonium, c.o2, c.tank) = (c.ammonium + c.tank, c.o2 + c.tank, 0));
    let cells: &[u8] = bytemuck::cast_slice(&cells);
    let (signals, rest) = rest.split_at(n * SIGNALS * 4);
    let (links, rest) = rest.split_at(n * LINKS * 8);
    let size = CHANNELS as usize * 4;
    let (water, rest) = rest.split_at(patches * size);
    let (rest, end) = rest.split_at(rest.len() - 16 - patches * 4);
    let (same, genes) = rest.split_at(rest.len() - (TABLE + n) * size_of::<Genes>());
    let water: Vec<u8> = water.chunks(size).flat_map(|c| [&c[..size - 24], &c[size - 8..]].concat()).collect();
    [&cut(cells, size_of::<Cell>(), CELL_9), &cut(signals, SIGNALS * 4, SIGNALS_9 * 4), links, &water, same, &cut(genes, size_of::<Genes>(), GENES_9), end].concat()
}
/// A saved world with the fewer signals that each cell had before version 9.
fn before_the_thoughts(w: &World, raw: &[u8]) -> Vec<u8> {
    let n = w.capacity() as usize;
    let (cells, rest) = raw.split_at(n * CELL_9);
    let (signals, rest) = rest.split_at(n * SIGNALS_9 * 4);
    let signals: Vec<u8> = signals.chunks(SIGNALS_9 * 4).flat_map(|c| &c[..SIGNALS_7 * 4]).copied().collect();
    [cells, &signals, rest].concat()
}

/// A saved world as version 7 kept it, without genes for living together.
fn before_the_pacts(w: &World, raw: &[u8]) -> Vec<u8> {
    let end = raw.len() - 16 - w.water_cells() * 4;
    let genes = end - (TABLE + w.capacity() as usize) * GENES_9;
    let fewer = raw[genes..end].chunks(GENES_9).flat_map(|g| &g[..GENES_7]).copied();
    raw[..genes].iter().copied().chain(fewer).chain(raw[end..].iter().copied()).collect()
}
/// A saved world as version 6 kept it, without nitrate, methane, rust and chalk.
fn before_the_salts(w: &World, raw: &[u8]) -> Vec<u8> {
    let raw = &before_the_thoughts(w, &before_the_pacts(w, &before_the_glass(w, raw)))[..];
    let (n, patches) = (w.capacity() as usize, w.water_cells());
    let (cells, rest) = raw.split_at(n * (CELL_9 + SIGNALS_7 * 4 + LINKS * 8));
    let (water, rest) = rest.split_at(patches * CHANNELS_9 * 4);
    let water: Vec<u8> = water.chunks(CHANNELS_9 * 4).flat_map(|c| {
        let mut v: Vec<i32> = bytemuck::pod_collect_to_vec(c);
        // What they are made of goes back into ammonium, oxygen, sugar, iron and carbon dioxide.
        (v[2], v[1], v[3], v[13], v[0]) = (v[2] + v[18], v[1] + v[18], v[3] + v[19], v[13] + v[20], v[0] + v[21]);
        v.drain(18..22);
        bytemuck::pod_collect_to_vec::<i32, u8>(&v)
    }).collect();
    [cells, &water, rest].concat()
}
/// A saved world as version 3 kept it: less in the water, no air above it, fewer genes, and not the ground.
fn before_the_air(w: &World, raw: &[u8]) -> Vec<u8> {
    let raw = &before_the_salts(w, raw)[..];
    let (n, patches) = (w.capacity() as usize, w.water_cells());
    let (cells, rest) = raw.split_at(n * (CELL_9 + SIGNALS_7 * 4 + LINKS * 8));
    let (water, rest) = rest.split_at(patches * CHANNELS_6 * 4);
    let rest = &rest[..rest.len() - 16 - patches * 4];
    let (same, genes) = rest.split_at(rest.len() - (TABLE + n) * GENES_7);
    // Nobody could be ill.
    let (cells, inner) = cells.split_at(n * CELL_9);
    let mut old: Vec<u8> = cells.chunks(CELL_9).flat_map(|c| &c[..CELL_3]).copied().collect();
    old.extend_from_slice(inner);
    // What fermenting left and the fibers of walls are newer, too. They count as scraps here.
    old.extend(water.chunks(CHANNELS_6 * 4).flat_map(|c| {
        let mut v: Vec<i32> = bytemuck::pod_collect_to_vec(c);
        v[4] += v[15] + v[16];
        bytemuck::pod_collect_to_vec::<i32, u8>(&v[..12])
    }));
    old.extend_from_slice(same);
    old.extend(genes.chunks(GENES_7).flat_map(|c| &c[..GENES_3]));
    old
}
/// What must stay the same when an older world gets its air and its iron.
fn older_matter(s: &Stats) -> [u32; 4] {
    [s.carbon - s.air[0] - s.sea.air_methane, s.phosphorus, s.sodium, s.potassium]
}

/// A saved world as version 2 kept it, with `less` bytes missing from every cell.
fn shrunk(w: &World, raw: &[u8], less: usize) -> Vec<u8> {
    let (n, size) = (w.capacity() as usize, CELL_3);
    let (cells, rest) = raw.split_at(n * size);
    let (signals, rest) = rest.split_at(n * SIGNALS_7 * 4);
    let (same, genes) = rest.split_at(rest.len() - (TABLE + n) * GENES_3);
    // Shells of chalk came later, so their carbon dioxide goes back into the cell.
    let before = |c: &[u8]| {
        let mut c: Cell = bytemuck::pod_read_unaligned(&[c, &[0; size_of::<Cell>() - CELL_3]].concat());
        c.co2 += std::mem::take(&mut c.shell);
        bytemuck::bytes_of(&c)[..size - less].to_vec()
    };
    let mut old: Vec<u8> = cells.chunks(size).flat_map(before).collect();
    old.extend(signals.chunks(SIGNALS_7 * 4).flat_map(|c| c[..OLDER_SIGNALS * 4].to_vec()));
    old.extend_from_slice(same);
    old.extend(genes.chunks(GENES_3).flat_map(|c| c[..OLDER_GENES].to_vec()));
    old
}

#[test]
fn worlds_saved_before_gene_switches_open() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, false, Start::Full, 5);
    s.steps(&mut w, 300, 1);
    let a = s.count(&mut w);
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    let raw = copy.read().unwrap();
    let old = shrunk(&w, &before_the_air(&w, &raw), NEW_IN_3);
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, w.recipe, w.age(), w.tick(), w.tree.clone(), &old).unwrap();
    let b = s.count(&mut back);
    assert_eq!((older_matter(&a), a.alive, a.kinds, a.species), (older_matter(&b), b.alive, b.kinds, b.species));
    s.steps(&mut back, 300, 1);
    let c = s.count(&mut back);
    assert!(c.matter() == b.matter() && c.alive > a.alive / 2);
    // And one from before there was air above the sea.
    let old = before_the_air(&w, &raw);
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, w.recipe, w.age(), w.tick(), w.tree.clone(), &old).unwrap();
    let b = s.count(&mut back);
    assert_eq!((older_matter(&a), a.alive, a.kinds, a.species), (older_matter(&b), b.alive, b.kinds, b.species));
    s.steps(&mut back, 300, 1);
    assert_eq!(s.count(&mut back).matter(), b.matter());
}

#[test]
fn worlds_saved_before_evolution_open() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, false, Start::Full, 5);
    s.steps(&mut w, 60, 1);
    let a = s.count(&mut w);
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    let raw = copy.read().unwrap();
    // Those worlds had smaller cells, fewer signals and counters, and no genes for each cell.
    let old = shrunk(&w, &before_the_air(&w, &raw), NEW_IN_3 + NEWER_CELL);
    let old = &old[..old.len() - (TABLE + w.capacity() as usize) * OLDER_GENES - 16];
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, w.recipe, w.age(), w.tick(), Tree::default(), old).unwrap();
    let b = s.count(&mut back);
    assert_eq!((older_matter(&a), a.alive, a.species), (older_matter(&b), b.alive, b.species));
}

#[test]
fn bodies_bend_where_they_are_pressed() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, false, Start::Full, 5);
    s.steps(&mut w, 900, 1);
    let cells = s.cells(&mut w);
    let genes = s.genes(&mut w);
    // Only cells that are round by nature show what bends them.
    let cells: Vec<Cell> = cells.into_iter().zip(genes).filter(|(_, g)| g.form[..2].iter().all(|v| *v < 0.05)).map(|c| c.0).collect();
    let bent = |c: &Cell| c.soft.iter().flat_map(|w| [*w as i16, (*w >> 16) as i16]).map(|v| (v as f32 / 32767.0).powi(2)).sum::<f32>().sqrt();
    let mean = |pressed: bool| {
        let v: Vec<f32> = cells.iter().filter(|c| c.alive == 1 && (c.touched > 0.3) == pressed && c.thrust < 0.5).map(bent).collect();
        assert!(v.len() > 10, "{} cells", v.len());
        v.iter().sum::<f32>() / v.len() as f32
    };
    let (pressed, alone) = (mean(true), mean(false));
    assert!(pressed > alone * 1.3 && pressed > 0.02, "{pressed} {alone}");
    assert!(cells.iter().any(|c| c.alive == 1 && c.grab > 0.3), "some hold on to others");
}

#[test]
fn the_player_can_change_cells() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, false, Start::Full, 5);
    s.steps(&mut w, 30, 1);
    let look = |w: &mut World, slot: u32| {
        w.ask_cell(&s.device, &s.queue, slot, [0.0; 2]);
        s.wait();
        w.cell().unwrap()
    };
    let slot = (0..200).find(|n| look(&mut w, *n).cell.alive == 1).unwrap();
    let Closeup { cell, genes, .. } = look(&mut w, slot);
    let who = Who::new(slot, &cell);
    let act = |w: &mut World, a: Act| w.act(&s.device, &s.queue, &s.pipes, a);
    let before = s.count(&mut w);
    // Healing, editing and removing never make matter.
    act(&mut w, Act::Heal(Cells::One(who)));
    let healed = look(&mut w, slot).cell;
    assert!(healed.health == 1.0 && healed.atp == cell.body() as f32 && healed.virus == 0.0);
    let lines = w.tree.lines.len();
    let mut wish = genes;
    wish.want[20] += 0.3;
    wish.want[9] = 0.0;
    wish.size *= 1.5;
    act(&mut w, Act::Edit(who, wish));
    let Closeup { cell: c, genes: g, .. } = look(&mut w, slot);
    assert_eq!((w.tree.lines.len(), g), (lines + 1, wish.tidy()));
    assert_eq!(w.tree.lines[lines].slot, c.species, "a very different cell is a species of its own");
    act(&mut w, Act::Heal(Cells::One(Who { seed: who.seed + 1, ..who })));
    // Copies and new cells do.
    let middle = [w.size[0] / 2.0, w.size[1] * 0.2];
    act(&mut w, Act::Copy { who, at: middle, radius: 8.0, count: 5 });
    act(&mut w, Act::Place { genes, brain: Vec::new(), parent: None, at: middle, radius: 8.0, count: 20 });
    let more = s.count(&mut w);
    assert_eq!(more.alive, before.alive + 25);
    assert!(more.matter() != before.matter());
    act(&mut w, Act::Breed(Cells::One(who)));
    assert!(look(&mut w, slot).cell.divide > 0.0);
    act(&mut w, Act::Remove(Cells::Around { at: middle, radius: 9.0 }));
    s.steps(&mut w, 2, 1);
    let after = s.count(&mut w);
    assert!(after.alive + 24 <= more.alive, "{} {}", after.alive, more.alive);
    assert_eq!(after.matter(), more.matter());
    s.steps(&mut w, 600, 1);
    assert_eq!(s.count(&mut w).matter(), more.matter());
}

/// "Whole species" in the gene page: every living cell of it gets the new genes, and nobody else does.
#[test]
fn a_whole_species_can_get_new_genes() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, false, Start::Full, 5);
    s.steps(&mut w, 30, 1);
    let look = |w: &mut World, slot: u32| {
        w.ask_cell(&s.device, &s.queue, slot, [0.0; 2]);
        s.wait();
        w.cell().unwrap()
    };
    let slot = (0..200).find(|n| look(&mut w, *n).cell.alive == 1).unwrap();
    let Closeup { cell, genes, .. } = look(&mut w, slot);
    let before = s.count(&mut w);
    let old: Vec<(u32, bool)> = (0..200).map(|n| (n, look(&mut w, n).cell)).filter(|c| c.1.alive == 1).map(|c| (c.0, c.1.species == cell.species)).collect();
    assert!(old.iter().any(|c| c.1) && old.iter().any(|c| !c.1), "both kinds are there");
    let mut wish = genes;
    wish.want[20] += 0.3;
    wish.size *= 1.5;
    w.act(&s.device, &s.queue, &s.pipes, Act::Reform(Who::new(slot, &cell), wish));
    let new = look(&mut w, slot).cell.species;
    assert_ne!(new, cell.species);
    for (n, same) in old {
        let c = look(&mut w, n);
        assert_eq!(c.cell.species == new, same, "cell {n}");
        assert_eq!(c.genes == wish.tidy(), same, "cell {n}");
    }
    let after = s.count(&mut w);
    assert_eq!((after.alive, after.matter()), (before.alive, before.matter()));
}

/// Nobody is told whom to eat: taste, size, bite and skin decide.
#[test]
fn every_diet_is_possible() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 3000, false, Start::Full, 5);
    let line = |k: u32| w.tree.lines.iter().find(|l| l.genes.kind == k).unwrap().genes;
    let (plant, grazer, hunter) = (line(0), Genes { coat: [0.0; 4], ..line(1) }, line(2));
    let mut omnivore = Genes { taste: 0.45, ..grazer };
    omnivore.size = 1150.0;
    // Who takes both bites plants less well, and most walls need a strong bite.
    omnivore.want[10] += 0.08;
    let mut green = Genes { hue: 0.6, ..grazer };
    green.want[9] = 0.14;
    green.want[10] += 0.12;
    green.want[12] += 0.04;
    let top = Genes { size: 1150.0, hue: 0.5, ..hunter };
    let small = Genes { size: 420.0, hue: 0.35, ..hunter };
    let cannibal = Genes { cannibal: 1.0, taste: 0.9, hue: 0.7, ..grazer };
    let names = [omnivore, green, cannibal, hunter, plant].map(|g| Group::likely(&g.tidy()));
    assert_eq!(names, [Group::Omnivore, Group::GreenGrazer, Group::Cannibal, Group::Hunter, Group::Plant]);
    let who = [omnivore, green, cannibal, top, small].map(|genes| {
        for k in 0..4 {
            let at = [w.size[0] * (0.1 + 0.2 * k as f32), w.size[1] * 0.2];
            w.act(&s.device, &s.queue, &s.pipes, Act::Place { genes, brain: Vec::new(), parent: None, at, radius: 16.0, count: 12 });
            // Smaller ones of the same species.
            w.act(&s.device, &s.queue, &s.pipes, Act::Place { genes: Genes { size: genes.size * 0.6, ..genes }, brain: Vec::new(), parent: None, at, radius: 16.0, count: 8 });
        }
        let slot = w.settle(&s.queue, &genes.tidy(), None).unwrap();
        w.tree.lines.iter().position(|l| l.slot == slot).unwrap() as u32
    });
    assert!(who[0] != who[1] && who[1] != who[2] && who[3] != who[4], "species of their own: {who:?}");
    // What its cells remember of their food, once they had time to eat and before many of them starve.
    let mut cells = Vec::new();
    for n in 0..60 {
        s.steps(&mut w, 60, 1);
        s.count(&mut w);
        if n < 20 && n % 3 == 2 {
            cells.extend(s.cells(&mut w));
        }
    }
    let kind = |l: u32| w.tree.lines[l as usize].genes.kind;
    let ate = |by: &dyn Fn(u32, u32) -> bool| w.tale.web.iter().filter(|m| by(unpair(*m.0).0, unpair(*m.0).1)).map(|m| m.1[0]).sum::<f32>();
    let meals = [
        ate(&|e, p| e == who[0] && kind(p) == 0),
        ate(&|e, p| e == who[0] && matches!(kind(p), 1 | 2)),
        ate(&|e, p| e == who[1] && kind(p) == 0),
        ate(&|e, p| e == who[2] && p == e),
        ate(&|e, p| kind(e) == 2 && kind(p) == 2 && e != p),
    ];
    assert!(meals.iter().all(|m| *m > 0.0), "omnivores ate plants and animals, green cells plants, cannibals each other, hunters hunters: {meals:?}");
    let lived = |n: usize| {
        let all: Vec<_> = cells.iter().filter(|c| c.alive == 1 && w.tree.lines[who[n] as usize].slot == c.species).map(|c| crate::groups::remembered(c.food)).collect();
        all.iter().fold([0.0; 8], |sum: [f32; 8], d| std::array::from_fn(|k| sum[k] + d[k] / all.len() as f32))
    };
    let [o, g] = [0, 1].map(lived);
    println!("{meals:?} {o:?} {g:?}");
    assert!(o[4] > 0.05 && o[5] + o[6] > 0.05, "{o:?}");
    assert!(g[0] > 0.03 && g[4] > 0.02, "{g:?}");
}

#[test]
fn one_cell_fills_the_water() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, true, Start::Full, 1);
    assert_eq!(s.count(&mut w).alive, 1);
    // How fast the first ones divide is luck, so this gives them up to twelve minutes.
    for _ in 0..12 {
        s.steps(&mut w, 30 * 60, 1);
        if s.count(&mut w).alive > 20 { return; }
    }
    let b = s.count(&mut w);
    assert!(b.alive > 20, "only {} cells after twelve minutes", b.alive);
}

#[test]
fn a_cell_can_be_picked_and_read() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, true, Start::Full, 1);
    let at = [w.size[0] * w.cradle[0], w.size[1] * w.cradle[1]];
    assert!(w.ask_stats(&s.device, &s.queue, &s.pipes, Some(at)));
    s.wait();
    let slot = w.stats(&s.queue).unwrap().nearest.expect("a cell under the mouse");
    w.ask_cell(&s.device, &s.queue, slot, at);
    s.wait();
    let Closeup { slot: from, cell: c, signals, .. } = w.cell().unwrap();
    assert_eq!((from, c.alive, signals.len()), (slot, 1, SIGNALS));
    assert!(c.body() > 50 && (c.pos[0] - at[0]).abs() < 1.0);
}

#[test]
fn simple_cells_and_picked_cells_live() {
    let s = Soak::new().unwrap();
    // Without a nucleus, ER, Golgi or mitochondria, as bacteria do.
    let mut w = world(&s, 2000, false, Start::Early, 1);
    let a = s.count(&mut w);
    s.steps(&mut w, 30 * 90, 1);
    let b = s.count(&mut w);
    assert!(b.alive > a.alive && b.born > 100, "{b:?}");
    assert_eq!(a.matter(), b.matter());
    let w = world(&s, 2000, false, Start::Pick(0), 1);
    for f in &w.tree.lines {
        for (n, want) in f.genes.want.iter().enumerate() {
            assert_eq!(*want > 0.0, ESSENTIAL >> n & 1 == 1);
        }
    }
}

#[test]
fn maps_follow_the_wishes() {
    for seed in 0..40 {
        for area in 0..6 {
            let mut plan = MapPlan::classic([Wish::Any; 6]);
            plan.areas[area] = Wish::Always;
            assert!(generate(300, 116, seed, &plan).has[area], "area {area} missing with seed {seed}");
            plan.areas[area] = Wish::Never;
            assert!(!generate(300, 116, seed, &plan).has[area]);
        }
        // Most of the sea is water, and light reaches it.
        let map = generate(300, 116, seed, &MapPlan::classic([Wish::Any; 6]));
        let open = map.ground.iter().filter(|g| *g >> 28 & 1 == 0 && *g & 255 > 60).count();
        assert!(open * 2 > map.ground.len(), "seed {seed}: only {open} open patches");
    }
}

/// Prints how one cell develops: `cargo test --release peek -- --ignored --nocapture`.
#[test]
#[ignore]
fn peek_inside_one_cell() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, true, Start::Full, 1);
    for _ in 0..12 {
        s.steps(&mut w, 300, 1);
        w.ask_cell(&s.device, &s.queue, 0, [0.0; 2]);
        s.wait();
        let c = w.cell().unwrap().cell;
        let b = c.body() as f32;
        println!(
            "{:3.0}s gen {} body {b} atp {:.2} volume {:.2} light {:.2} sugar {} starch {} lipid {} pyruvate {} amino {} ammonium {} phosphate {} nucleotides {} rna {} dna {} raw {} folded {} packed {} co2 {} o2 {} {:?}",
            w.age(), c.generation, c.atp / b, c.volume / b, c.light, c.sugar, c.starch, c.lipid, c.pyruvate, c.amino, c.ammonium, c.phosphate, c.nucleo, c.mrna, c.dna, c.raw, c.folded, c.packed, c.co2, c.o2, c.org
        );
    }
}

#[test]
fn the_card_notes_what_happens() {
    use crate::census::{Census, CensusPipelines, Pick};
    use crate::tale::*;
    let s = Soak::new().unwrap();
    let mut w = world(&s, 4000, false, Start::Full, 3);
    let pipes = CensusPipelines::new(&s.device);
    let mut c = Census::new(&s.device, &pipes, &w);
    let a = s.count(&mut w);
    // Watch a few cells from the start.
    for slot in 0..WATCHED as u32 {
        w.ask_cell(&s.device, &s.queue, slot, [0.0; 2]);
        s.wait();
        let c = w.cell().unwrap().cell;
        let line = w.tree.lines.iter().position(|l| l.slot == c.species).unwrap();
        let n = w.tale.watch(c.seed, slot, line as u32, w.age(), c.generation);
        w.watch(&s.queue, n);
    }
    let mut look = None;
    for _ in 0..40 {
        s.steps(&mut w, 64, 4);
        s.count(&mut w);
        c.wish = 0;
        for _ in 0..4 {
            c.step(&s.device, &s.queue, &pipes, &w);
        }
        s.wait();
        let l = c.finish().unwrap();
        w.tale.measure(&w.tree, l.age, &l.all);
        look = Some(l);
    }
    let b = s.count(&mut w);
    let sum = |k: usize| w.tale.folks.iter().map(|f| f.fates[k]).sum::<u32>();
    assert_eq!((sum(EATEN), sum(BORN), sum(OLD_AGE)), (b.eaten, b.born, b.old));
    assert_eq!((1..FATES).filter(|k| crate::tale::deadly(*k)).filter(|k| *k != OLD_AGE).map(sum).sum::<u32>(), b.starved);
    assert_eq!(sum(FED), b.eaten);
    let web: f32 = w.tale.web.values().map(|v| v[0]).sum();
    assert!((web - b.eaten as f32).abs() < 1.0 + b.eaten as f32 * 0.01, "{web} meals in the web, {} eaten", b.eaten);
    for p in w.tale.web.keys() {
        let (eater, prey) = unpair(*p);
        let kind = |l: u32| w.tree.lines[l as usize].genes.kind;
        assert!(matches!(kind(eater), 1 | 2), "{} eats {}", kind(eater), kind(prey));
    }
    let look = look.unwrap();
    assert_eq!(look.all.iter().flatten().map(|m| m.count).sum::<u32>(), b.alive);
    assert_eq!(look.map.iter().sum::<u32>(), look.all[0].as_ref().map_or(0, |m| m.count));
    let mut whole = crate::census::Here::default();
    look.parts.iter().for_each(|p| whole.add(p));
    assert_eq!(whole.kinds, b.kinds);
    assert!(whole.patches > 100 && (500..2000).contains(&(whole.heat / whole.patches)), "{whole:?}");
    let big = look.pick(Pick::Largest).unwrap();
    w.ask_cell(&s.device, &s.queue, big.slot, [0.0; 2]);
    s.wait();
    let cell = w.cell().unwrap().cell;
    assert_eq!((cell.seed, cell.body() as u32), (big.seed, big.score));
    println!("{:?}", w.tale.lives);
    assert!(w.tale.lives.iter().any(|l| l.moments.iter().any(|m| m.what == SPLIT)), "one of them had children");
    // A story that goes on has the seed of the cell that lives there now.
    for l in w.tale.lives.clone().into_iter().filter(|l| !l.over) {
        w.ask_cell(&s.device, &s.queue, l.slot, [0.0; 2]);
        s.wait();
        let c = w.cell().unwrap().cell;
        assert_eq!((c.alive, c.seed, c.generation), (1, l.seed, l.generation));
    }
    assert_eq!(a.matter(), b.matter());
}

#[test]
fn the_card_follows_the_children_of_a_pet() {
    use crate::tale::{SEATS, SPLIT};
    let s = Soak::new().unwrap();
    let mut w = world(&s, 4000, false, Start::Full, 3);
    s.count(&mut w);
    let mut divided = 0;
    // Many die early, and no two runs are the same, so it goes on until there were enough children.
    for slot in 0..80 {
        if divided > 3 {
            break;
        }
        w.ask_cell(&s.device, &s.queue, slot, [0.0; 2]);
        s.wait();
        let c = w.cell().unwrap().cell;
        if c.alive == 0 {
            continue;
        }
        let n = w.tale.watch(c.seed, slot, 0, w.age(), c.generation);
        let life = w.tale.lives[n].clone();
        w.adopt(&s.queue, life, "Pip".into(), None);
        for _ in 0..30 {
            s.steps(&mut w, 64, 4);
            s.count(&mut w);
        }
        let p = w.tale.pet.clone().unwrap();
        divided += p.life.count(SPLIT);
        assert!(p.kin.len() as u32 <= p.life.count(SPLIT) && p.kin.iter().filter(|k| !k.life.over).count() < SEATS - 8);
        assert!(p.life.count(SPLIT) == 0 || !p.kin.is_empty());
        for l in std::iter::once(&p.life).chain(p.kin.iter().map(|k| &k.life)) {
            w.ask_cell(&s.device, &s.queue, l.slot, [0.0; 2]);
            s.wait();
            let c = w.cell().unwrap().cell;
            assert_eq!(c.alive == 1 && c.seed == l.seed, !l.over);
        }
    }
    assert!(divided > 3, "only {divided} divisions");
}

#[test]
fn day_and_season_bring_as_much_light_as_ever() {
    let year = DAY * YEAR;
    let all: Vec<Sky> = (0..100_000).map(|i| Sky::at(year * i as f64 / 100_000.0)).collect();
    let mean = |f: fn(&Sky) -> f32| all.iter().map(|s| f(s) as f64).sum::<f64>() / all.len() as f64;
    assert!((mean(|s| s.day) - 1.0).abs() < 0.01, "{}", mean(|s| s.day));
    assert!((mean(|s| s.season) - 1.0).abs() < 0.01);
    assert!(all.iter().any(|s| s.night && s.day < 0.15) && all.iter().any(|s| s.day > 1.4));
    assert!(!Sky::at(0.0).night);
}

/// How many atoms of dead carbon lie in the upper and the lower half of the water.
#[test]
fn scraps_sink_at_every_speed() {
    let s = Soak::new().unwrap();
    let middle = |stride: u32| {
        let mut w = world(&s, 2000, true, Start::Full, 1);
        let [wide, high] = w.water_size();
        // Everything dead starts in one row, in a sea without rock.
        s.queue.write_buffer(&w.ground, 0, &vec![0x80ff_u32; (wide * high) as usize].iter().flat_map(|g| g.to_le_bytes()).collect::<Vec<_>>());
        let row = high / 4;
        for x in 0..wide {
            s.queue.write_buffer(&w.water, ((w.water_at(row * wide + x) * CHANNELS + 4) * 4) as u64, &300i32.to_le_bytes());
        }
        let before = s.count(&mut w).matter();
        s.steps(&mut w, 240, stride);
        assert_eq!(s.count(&mut w).matter(), before);
        let copy = w.export(&s.device, &s.queue, &s.pipes);
        s.wait();
        let raw = copy.read().unwrap();
        let from = w.capacity() as usize * (size_of::<Cell>() + SIGNALS * 4 + LINKS * 8);
        let water: Vec<[i32; CHANNELS as usize]> = bytemuck::pod_collect_to_vec(&raw[from..from + (wide * high) as usize * CHANNELS as usize * 4]);
        let (mut sum, mut all) = (0.0, 0.0);
        for (i, p) in water.iter().enumerate() {
            sum += p[4] as f64 * (i as u32 / wide) as f64;
            all += p[4] as f64;
        }
        assert!(all > 1000.0);
        sum / all - row as f64
    };
    let (slow, fast) = (middle(1), middle(8));
    assert!(slow > 4.0 && (slow - fast).abs() < slow * 0.2, "{slow} {fast} patches deeper");
}

/// A world saved in version 3 as it was when it had fewer slots.
fn narrowed(w: &World, raw: &[u8], to: usize) -> Vec<u8> {
    let n = w.capacity() as usize;
    let (mut out, mut rest) = (Vec::new(), raw);
    for size in [CELL_3, SIGNALS_7 * 4, LINKS * 8] {
        let (part, after) = rest.split_at(n * size);
        out.extend_from_slice(&part[..to * size]);
        rest = after;
    }
    let (water, after) = rest.split_at(rest.len() - (TABLE + n) * GENES_3 - 32 - (n + 1) * 4);
    out.extend_from_slice(water);
    let (stack, after) = after.split_at((n + 1) * 4);
    let stack: Vec<i32> = bytemuck::pod_collect_to_vec(stack);
    let mut left: Vec<i32> = stack[1..=stack[0] as usize].iter().copied().filter(|s| (*s as usize) < to).collect();
    left.insert(0, left.len() as i32);
    left.resize(to + 1, 0);
    out.extend_from_slice(bytemuck::cast_slice(&left));
    out.extend_from_slice(&after[..32 + (TABLE + to) * GENES_3]);
    out
}

#[test]
fn full_worlds_from_before_get_more_slots() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, false, Start::Full, 5);
    s.steps(&mut w, 300, 1);
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    let raw = copy.read().unwrap();
    let few = older_slots(2000) as usize;
    let cells: Vec<Cell> = bytemuck::pod_collect_to_vec(&raw[..w.capacity() as usize * size_of::<Cell>()]);
    assert!(few < cells.len() && cells[few..].iter().all(|c| c.alive == 0), "the test needs them empty");
    let a = s.count(&mut w);
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, w.recipe, w.age(), w.tick(), w.tree.clone(), &narrowed(&w, &before_the_air(&w, &raw), few)).unwrap();
    let b = s.count(&mut back);
    assert_eq!((older_matter(&a), a.alive, a.kinds, a.species), (older_matter(&b), b.alive, b.kinds, b.species));
    // Every slot is either taken or waits in the stack, once.
    let copy = back.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    let now = copy.read().unwrap();
    assert_eq!(now.len(), raw.len());
    let now = before_the_air(&back, &now);
    let stack = now.len() - (TABLE + cells.len()) * GENES_3 - 32 - (cells.len() + 1) * 4;
    let stack: Vec<i32> = bytemuck::pod_collect_to_vec(&now[stack..][..(cells.len() + 1) * 4]);
    let mut free: Vec<usize> = stack[1..=stack[0] as usize].iter().map(|n| *n as usize).collect();
    free.sort_unstable();
    assert!(free == (0..cells.len()).filter(|n| cells[*n].alive == 0).collect::<Vec<_>>());
    s.steps(&mut back, 300, 1);
    let c = s.count(&mut back);
    assert!(c.matter() == b.matter() && c.alive > a.alive / 2);
}

#[test]
fn the_player_can_shape_the_sea() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 3000, false, Start::Full, 6);
    s.steps(&mut w, 300, 1);
    let [wide, high] = w.water_size();
    let at = [w.size[0] - 1.0, w.size[1] * 0.4];
    let here = (at[1] / 2.0) as usize * wide as usize + wide as usize - 1;
    let shape = |w: &mut World, what: Shape, times: usize| (0..times).for_each(|_| w.shape(&s.device, &s.queue, &s.pipes, what, at, 14.0));
    // Rock, light and warmth bring in no matter, and nothing gets lost under rock.
    let before = s.count(&mut w).matter();
    for what in [Shape::Rock, Shape::Shade, Shape::Warm, Shape::Vent] {
        shape(&mut w, what, 3);
        s.steps(&mut w, 240, 8);
        assert_eq!(s.count(&mut w).matter(), before, "{what:?}");
    }
    assert!(w.land[here] >> 28 & 1 == 1 && w.land[here] >> 16 & 255 > 100);
    // Below the new rock it is dark.
    assert!((w.land[here + 5 * wide as usize] & 255) < 40);
    shape(&mut w, Shape::Open, 1);
    // What the player pours in counts, for each substance as it should.
    for (what, n) in [(Shape::Fertilizer, 1), (Shape::Food, 0), (Shape::Salt, 3), (Shape::Iron, 6)] {
        let before = s.count(&mut w).matter();
        shape(&mut w, what, 2);
        assert!(s.count(&mut w).matter()[n] > before[n], "{what:?}");
    }
    // A shaped sea is saved with the world.
    let a = s.count(&mut w);
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    let raw = copy.read().unwrap();
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, w.recipe, w.age(), w.tick(), w.tree.clone(), &raw).unwrap();
    assert!(back.land == w.land && back.land.len() == (wide * high) as usize);
    assert_eq!(s.count(&mut back).matter(), a.matter());
    shape(&mut w, Shape::Clean, 6);
    s.steps(&mut w, 240, 8);
    assert!(s.count(&mut w).alive > a.alive / 2);
}

/// The most slots a step looks at, as the card has it.
fn reach(s: &Soak, w: &World) -> u32 {
    let to = s.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 32, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let mut enc = s.device.create_command_encoder(&Default::default());
    enc.copy_buffer_to_buffer(&w.reach, 0, &to, 0, 32);
    s.queue.submit([enc.finish()]);
    to.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    s.wait();
    bytemuck::pod_collect_to_vec::<u8, u32>(&to.slice(..).get_mapped_range().unwrap())[6]
}

#[test]
fn steps_look_as_far_as_cells_reach() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, true, Start::Full, 5);
    let check = |w: &mut World| {
        let copy = w.export(&s.device, &s.queue, &s.pipes);
        s.wait();
        let raw = copy.read().unwrap();
        let cells: Vec<Cell> = bytemuck::pod_collect_to_vec(&raw[..w.capacity() as usize * size_of::<Cell>()]);
        let last = cells.iter().rposition(|c| c.alive == 1).map_or(0, |n| n + 1);
        let reach = reach(&s, w);
        assert!(last as u32 <= reach && reach < w.capacity(), "cells up to {last}, steps up to {reach}");
        (raw, reach)
    };
    let (_, first) = check(&mut w);
    let mut latest = first;
    for _ in 0..6 {
        s.steps(&mut w, 1500, 8);
        latest = check(&mut w).1;
    }
    assert!(latest > first, "no cell was born");
    let (raw, before) = check(&mut w);
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, w.recipe, w.age(), w.tick(), w.tree.clone(), &raw).unwrap();
    assert!(check(&mut back).1 <= before);
    s.steps(&mut back, 1500, 8);
    check(&mut back);
}

#[test]
fn nobody_stays_inside_ice() {
    let s = Soak::new().unwrap();
    let mut plan = MapPlan::classic([Wish::Any; 6]);
    plan.areas[3] = Wish::Always;
    let recipe = Recipe { scale: 8000, one_cell: false, start: Start::Full, map: plan, seed: 9, balance: BALANCE, mutation: MUTATION };
    let mut w = World::new(&s.device, &s.queue, &s.pipes, recipe);
    s.steps(&mut w, 60, 1);
    let [wide, high] = w.water_size().map(|n| n as i32);
    let map = generate(wide as u32, high as u32, recipe.seed, &plan);
    // Small cells may live in crumbly rock.
    let rock = |x: i32, y: i32| (map.ground[(y.clamp(0, high - 1) * wide + x.rem_euclid(wide)) as usize] & (ROCK | KIND_A) == ROCK) as u32 as f32;
    // The same soft corners as `solid` in life.wgsl.
    let solid = |p: [f32; 2]| {
        let [x, y] = p.map(|v| v * 0.5 - 0.5);
        let (i, j, t, u) = (x.floor() as i32, y.floor() as i32, x - x.floor(), y - y.floor());
        let row = |j: i32| rock(i, j) * (1.0 - t) + rock(i + 1, j) * t;
        row(j) * (1.0 - u) + row(j + 1) * u > 0.5
    };
    let read = |w: &mut World| -> Vec<Cell> {
        let copy = w.export(&s.device, &s.queue, &s.pipes);
        s.wait();
        bytemuck::pod_collect_to_vec(&copy.read().unwrap()[..w.capacity() as usize * size_of::<Cell>()])
    };
    let caught = |cells: &[Cell]| cells.iter().filter(|c| c.alive == 1 && c.rest <= 0.0 && solid(c.pos)).count();
    // Cysts may stay there until the ice melts.
    // Lock some cells into the ice, as older versions of the game did.
    let mut cells = read(&mut w);
    let ice: Vec<i32> = (0..wide).filter(|x| (0..3).all(|k| rock(x + k - 1, 0) > 0.0)).collect();
    for (n, c) in cells.iter_mut().filter(|c| c.alive == 1).take(300).enumerate() {
        c.pos = [ice[n % ice.len()] as f32 * 2.0 + 1.0, c.radius];
        c.prev = c.pos;
    }
    assert!(caught(&cells) >= 300, "{} of 300", caught(&cells));
    // Some of them sleep. They stay in there just as they are, until the ice melts.
    let asleep: Vec<usize> = (0..cells.len()).filter(|i| cells[*i].alive == 1 && solid(cells[*i].pos) && map.ground[(cells[*i].pos[0] / 2.0) as usize] & ROCK != 0).take(40).collect();
    asleep.iter().for_each(|i| cells[*i].rest = 1.0);
    s.queue.write_buffer(&w.cells, 0, bytemuck::cast_slice(&cells));
    s.steps(&mut w, 240, 1);
    let later = read(&mut w);
    assert_eq!(caught(&later), 0);
    let same = asleep.iter().filter(|i| later[**i].alive == 1 && later[**i].rest > 0.0 && later[**i].pos == cells[**i].pos && later[**i].atp == cells[**i].atp).count();
    assert!(asleep.len() == 40 && same > 30, "{same} of {} still sleep", asleep.len());
    // And nobody gets in, also when time runs fast.
    s.steps(&mut w, 7200, 8);
    let cells = read(&mut w);
    assert!(cells.iter().filter(|c| c.alive == 1).count() > 1000);
    assert_eq!(caught(&cells), 0);
}

#[test]
fn small_cells_live_in_crumbly_rock() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 6000, false, Start::Early, 4);
    const KINDS: u32 = ROCK | KIND_A | KIND_B;
    for kind in [ROCK, ROCK | KIND_A, ROCK | KIND_B] {
        assert!(w.land.iter().filter(|g| **g & KINDS == kind).count() > 50, "all three kinds of rock are there");
    }
    let before = s.count(&mut w);
    s.steps(&mut w, 3600, 8);
    assert_eq!(before.matter(), s.count(&mut w).matter());
    let wide = w.water_size()[0] as usize;
    // Only one or two cells are in there at a time, so look at several moments.
    let mut cells = s.cells(&mut w);
    for _ in 0..9 {
        s.steps(&mut w, 240, 8);
        cells.extend(s.cells(&mut w));
    }
    // Cells that have this kind of rock on all sides, because its corners are round.
    let inside = |kind: u32| -> Vec<&Cell> {
        let rock = |x: f32, y: f32| w.land.get((y / 2.0) as usize * wide + (x / 2.0) as usize % wide).is_some_and(|g| g & KINDS == kind);
        cells.iter().filter(|c| c.alive == 1 && c.pos[0] > 2.0 && rock(c.pos[0], c.pos[1]) && [-1.5, 1.5].iter().all(|dy| [-1.5, 1.5].iter().all(|dx| rock(c.pos[0] + dx, c.pos[1] + dy)))).collect()
    };
    let pores = inside(ROCK | KIND_A);
    println!("{} cells in crumbly rock", pores.len());
    assert!(!pores.is_empty() && pores.iter().filter(|c| c.radius > 0.55).count() * 10 <= pores.len(), "only small cells fit in");
    assert_eq!(inside(ROCK).len() + inside(ROCK | KIND_B).len(), 0, "nobody gets into the other kinds");
}

#[test]
fn worlds_saved_before_the_nitrate_tank_open() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, false, Start::Full, 5);
    s.steps(&mut w, 600, 1);
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    let raw = copy.read().unwrap();
    let a = s.count(&mut w);
    let n = w.capacity() as usize * size_of::<Cell>();
    // As version 12 kept it: no hydrogen in the water.
    let (minds, size) = (w.capacity() as usize * (SIGNALS * 4 + LINKS * 8), CHANNELS as usize * 4);
    let (water, end) = raw[n + minds..].split_at(w.water_cells() * size);
    let water: Vec<u8> = water.chunks(size).flat_map(|c| [&c[..CHANNELS_12 * 4 - 8], &c[size - 8..]].concat()).collect();
    let rest = [&raw[n..n + minds], &water, end].concat();
    let recipe = Recipe { scale: 2000, one_cell: false, start: Start::Full, map: MapPlan::classic([Wish::Any; 6]), seed: 5, balance: BALANCE, mutation: MUTATION };
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, recipe.clone(), w.age(), w.tick(), w.tree.clone(), &[&raw[..n], &rest].concat()).unwrap();
    assert_eq!(a.matter(), s.count(&mut back).matter());
    // As version 11 kept it: cells without what they remember since then, so the nitrate in their tanks is missing.
    let mut tanks = 0;
    let mut old: Vec<u8> = raw[..n].chunks(size_of::<Cell>()).flat_map(|c| {
        let cell: Cell = bytemuck::pod_read_unaligned(c);
        tanks += cell.tank;
        c[..CELL_11].to_vec()
    }).collect();
    assert!(tanks > 0, "somebody has filled its tank");
    old.extend_from_slice(&rest);
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, recipe, w.age(), w.tick(), w.tree.clone(), &old).unwrap();
    let b = s.count(&mut back);
    assert_eq!((a.alive, a.carbon, a.nitrogen - tanks as u32, a.phosphorus), (b.alive, b.carbon, b.nitrogen, b.phosphorus));
}

#[test]
fn worlds_saved_before_partners_open() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, false, Start::Full, 5);
    s.steps(&mut w, 300, 1);
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    // As version 7 kept it.
    let old = before_the_thoughts(&w, &before_the_pacts(&w, &before_the_glass(&w, &copy.read().unwrap())));
    let a = s.count(&mut w);
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, w.recipe, w.age(), w.tick(), w.tree.clone(), &old).unwrap();
    let b = s.count(&mut back);
    assert_eq!((&a.matter()[..7], a.alive, a.kinds, a.species), (&b.matter()[..7], b.alive, b.kinds, b.species));
    s.steps(&mut back, 600, 1);
    let c = s.count(&mut back);
    assert_eq!(b.matter(), c.matter());
    assert!(c.born > b.born);
}

#[test]
fn worlds_saved_before_viruses_open() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, false, Start::Full, 5);
    s.steps(&mut w, 300, 1);
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    let raw = copy.read().unwrap();
    // As version 4 kept it: nobody ill, no viruses in the water, and fewer genes.
    let raw = before_the_salts(&w, &raw);
    let (n, patches, size) = (w.capacity() as usize, w.water_cells(), CHANNELS_6 * 4);
    let (cells, rest) = raw.split_at(n * CELL_9);
    let (inner, rest) = rest.split_at(n * (SIGNALS_7 * 4 + LINKS * 8));
    let (water, rest) = rest.split_at(patches * size);
    let (rest, end) = rest.split_at(rest.len() - 16 - patches * 4);
    let (same, genes) = rest.split_at(rest.len() - (TABLE + n) * GENES_7);
    let mut old: Vec<u8> = cells.chunks(CELL_9).flat_map(|c| &c[..CELL_3]).copied().collect();
    old.extend_from_slice(inner);
    old.extend(water.chunks(size).flat_map(|c| c[..size - 8].iter().chain(&c[size - 4..])));
    old.extend_from_slice(same);
    old.extend(genes.chunks(GENES_7).flat_map(|c| &c[..GENES_4]));
    old.extend_from_slice(end);
    let a = s.count(&mut w);
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, w.recipe, w.age(), w.tick(), w.tree.clone(), &old).unwrap();
    let b = s.count(&mut back);
    assert_eq!((&a.matter()[..7], a.alive, a.kinds, a.species), (&b.matter()[..7], b.alive, b.kinds, b.species));
    s.steps(&mut back, 300, 1);
    let c = s.count(&mut back);
    assert!(c.matter() == b.matter() && c.alive > a.alive / 2);
}

#[test]
fn viruses_spread_and_burst_cells() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 3000, false, Start::Full, 5);
    let plant = w.tree.lines.iter().find(|l| l.genes.kind == 0).unwrap().genes;
    let genes = Genes { ill: [0.5, 0.0, 0.0, 0.0], hue: 0.1, ..plant };
    let at = [w.size[0] * 0.5, w.size[1] * 0.2];
    w.act(&s.device, &s.queue, &s.pipes, Act::Place { genes, brain: Vec::new(), parent: None, at, radius: 14.0, count: 120 });
    s.steps(&mut w, 2, 1);
    let start = s.count(&mut w);
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    let mut cells: Vec<Cell> = bytemuck::pod_collect_to_vec(&copy.read().unwrap()[..w.capacity() as usize * size_of::<Cell>()]);
    // Twenty of them are about to burst.
    let near = |c: &Cell| c.alive == 1 && (c.pos[0] - at[0]).hypot(c.pos[1] - at[1]) < 15.0;
    let sick: Vec<u32> = cells.iter_mut().filter(|c| near(c)).take(20).map(|c| { (c.virus, c.strain) = (0.95, 0.5); c.seed }).collect();
    s.queue.write_buffer(&w.cells, 0, bytemuck::cast_slice(&cells));
    s.steps(&mut w, 900, 1);
    let now = s.cells(&mut w);
    let caught = now.iter().filter(|c| c.alive == 1 && c.virus != 0.0 && !sick.contains(&c.seed)).count();
    assert!(caught > 5, "{caught} cells caught it");
    let end = s.count(&mut w);
    assert_eq!(start.matter(), end.matter());
    let burst: u32 = w.tale.folks.iter().map(|f| f.fates[crate::tale::LYSED]).sum();
    assert!(burst >= 10, "{burst} burst");
}

/// Parts that were guests work without making or losing matter, and are never there without what they came from.
#[test]
fn changed_guests_keep_the_rules() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 3000, false, Start::Full, 5);
    let line = |k: u32| w.tree.lines.iter().find(|l| l.genes.kind == k).unwrap().genes;
    let (plant, grazer) = (line(0), line(1));
    let all = [Genes { guest: [1.0, 0.0, 0.0, 0.0], hue: 0.1, ..grazer }, Genes { guest: [0.0, 0.0, 1.0, 0.0], hue: 0.3, ..grazer }, Genes { guest: [0.0, 1.0, 0.0, 0.0], nitro: 0.8, size: plant.size * 0.5, hue: 0.5, ..plant }];
    for (k, genes) in all.into_iter().enumerate() {
        w.act(&s.device, &s.queue, &s.pipes, Act::Place { genes, brain: Vec::new(), parent: None, at: [w.size[0] * (0.2 + 0.3 * k as f32), w.size[1] * 0.2], radius: 16.0, count: 60 });
    }
    s.steps(&mut w, 2, 1);
    let start = s.count(&mut w);
    s.steps(&mut w, 5400, 1);
    let end = s.count(&mut w);
    assert_eq!(start.matter(), end.matter());
    for l in &w.tree.lines {
        let [hydro, chroma, tiny, _] = l.genes.guest;
        assert!((l.genes.want[8] > 0.0 || hydro + tiny == 0.0) && (l.genes.want[9] > 0.0 || chroma == 0.0), "{:?}", l.genes.guest);
    }
    assert!(w.tree.lines.iter().any(|l| l.now > 0 && l.genes.guest[1] > 0.5), "green cells with chromatophores live on");
}

#[test]
fn partners_trade_without_losing_an_atom() {
    let s = Soak::new().unwrap();
    let trades = |pact: [f32; 4]| {
        let mut w = world(&s, 3000, false, Start::Full, 7);
        let line = |k: u32| w.tree.lines.iter().find(|l| l.genes.kind == k).unwrap().genes;
        let pair = [Genes { pact, hue: 0.1, ..line(0) }, Genes { pact, hue: 0.3, ..line(1) }];
        for genes in pair {
            w.act(&s.device, &s.queue, &s.pipes, Act::Place { genes, brain: Vec::new(), parent: None, at: [w.size[0] * 0.5, w.size[1] * 0.1], radius: 14.0, count: 120 });
        }
        s.steps(&mut w, 2, 1);
        let start = s.count(&mut w);
        s.steps(&mut w, 1200, 1);
        let end = s.count(&mut w);
        assert_eq!(start.matter(), end.matter());
        w.tale.trades
    };
    let (some, many) = (trades([0.0; 4]), trades([1.0, 1.0, 1.0, 0.0]));
    assert!(many > 200 && 2 * many > 3 * some, "{some} trades without, {many} with the new pair");
}

#[test]
fn bacteria_hand_genes_over_a_bridge() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 3000, false, Start::Early, 7);
    let base = w.tree.lines.iter().find(|l| l.genes.kind == 3 && l.genes.skin_light > 0.0).unwrap().genes;
    for (antidote, hue) in [(0.0, 0.1), (1.0, 0.4)] {
        let genes = Genes { arms: [0.0, 0.0, antidote, 0.0], hue, ..base };
        w.act(&s.device, &s.queue, &s.pipes, Act::Place { genes, brain: Vec::new(), parent: None, at: [w.size[0] * 0.5, w.size[1] * 0.1], radius: 8.0, count: 200 });
    }
    s.steps(&mut w, 2, 1);
    let start = s.count(&mut w);
    s.steps(&mut w, 3600, 4);
    let end = s.count(&mut w);
    assert_eq!(start.matter(), end.matter());
    assert!(w.tale.bridges > 5, "{} bridges", w.tale.bridges);
}

#[test]
fn a_changing_sea_keeps_its_matter() {
    let s = Soak::new().unwrap();
    let plan = MapPlan { wild: crate::nature::Wild::Wild, ..Default::default() };
    let mut w = World::new(&s.device, &s.queue, &s.pipes, Recipe { scale: 5000, one_cell: false, start: Start::Full, map: plan, seed: 4, balance: BALANCE, mutation: MUTATION });
    s.wait();
    let first = w.land.clone();
    let a = s.count(&mut w);
    let mut back = None;
    for n in 0..40 {
        s.steps(&mut w, 1200, 8);
        w.change(&s.device, &s.queue, &s.pipes, true);
        if n == 20 {
            let b = s.count(&mut w);
            let copy = w.export(&s.device, &s.queue, &s.pipes);
            s.wait();
            let raw = copy.read().unwrap();
            let again = World::restore(&s.device, &s.queue, &s.pipes, w.recipe, w.age(), w.tick(), w.tree.clone(), &raw).unwrap();
            assert!(again.land == w.land && again.sketch() == w.sketch());
            back = Some((again, b.matter(), w.tree.events.len()));
        }
    }
    let b = s.count(&mut w);
    assert_eq!(a.matter(), b.matter());
    assert!(w.land != first && b.alive > 500, "{} alive", b.alive);
    let told = |w: &World| w.tree.events.iter().filter(|e| e.nature()).copied().collect::<Vec<_>>();
    assert!(told(&w).len() > 5);
    // A world that was rewound meets the same events again, and none of them twice.
    let (mut back, matter, _) = back.unwrap();
    while back.age() < w.age() - 0.1 {
        s.steps(&mut back, 1200, 8);
    }
    back.change(&s.device, &s.queue, &s.pipes, true);
    assert_eq!(told(&back), told(&w));
    assert_eq!(s.count(&mut back).matter(), matter);
    // What the player builds stays, whatever the sea does.
    let at = [w.size[0] * 0.5, w.size[1] * 0.2];
    w.shape(&s.device, &s.queue, &s.pipes, Shape::Rock, at, 9.0);
    let before = w.sketch();
    w.change(&s.device, &s.queue, &s.pipes, true);
    let here = (at[1] / 2.0) as usize * w.water_size()[0] as usize + (at[0] / 2.0) as usize;
    assert!(w.land[here] & ROCK != 0);
    w.shape(&s.device, &s.queue, &s.pipes, Shape::Open, at, 9.0);
    assert!(w.land[here] & ROCK == 0);
    w.redraw(&s.device, &s.queue, &s.pipes, before);
    assert!(w.land[here] & ROCK != 0);
}

#[test]
fn worlds_saved_before_the_new_senses_open() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, false, Start::Full, 5);
    s.steps(&mut w, 300, 1);
    // Silica is new since version 10.
    let a = s.count(&mut w).matter();
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    // As version 9 kept it, and version 8.
    let nine = before_the_glass(&w, &copy.read().unwrap());
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, w.recipe, w.age(), w.tick(), w.tree.clone(), &nine).unwrap();
    assert_eq!(a[..7], s.count(&mut back).matter()[..7]);
    let old = before_the_thoughts(&w, &nine);
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, w.recipe, w.age(), w.tick(), w.tree.clone(), &old).unwrap();
    assert_eq!(a[..7], s.count(&mut back).matter()[..7]);
    s.steps(&mut back, 60, 1);
    assert_eq!(a[..7], s.count(&mut back).matter()[..7]);
}

/// Whether brains really get better. A world runs for a while, then every second cell gets the brain that its kind
/// started with and the mark in signal 47, which its children inherit. If the others crowd them out, evolution has
/// found something. Run it on a real graphics card:
/// `cargo test --release -p nexevolution brain_test -- --ignored --nocapture`
#[test]
#[ignore]
fn brain_test() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 100_000, false, Start::Full, 9);
    let n = w.capacity() as usize;
    let (signals_at, links_at) = (n * size_of::<Cell>(), n * (size_of::<Cell>() + SIGNALS * 4));
    let marked = |raw: &[u8]| {
        let (mut old, mut all) = (0, 0);
        for i in 0..n {
            let c: Cell = bytemuck::pod_read_unaligned(&raw[i * size_of::<Cell>()..][..size_of::<Cell>()]);
            if c.alive == 1 {
                all += 1;
                let mark: f32 = bytemuck::pod_read_unaligned(&raw[signals_at + (i * SIGNALS + 47) * 4..][..4]);
                old += (mark > 0.5) as u32;
            }
        }
        old as f32 / all.max(1) as f32
    };
    // About an hour and a half of world time.
    for _ in 0..90 {
        s.steps(&mut w, 1800, 8);
    }
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    let mut raw = copy.read().unwrap();
    for i in (0..n).step_by(2) {
        let c: Cell = bytemuck::pod_read_unaligned(&raw[i * size_of::<Cell>()..][..size_of::<Cell>()]);
        let kind = w.tree.lines.get(c.species as usize).map_or(0, |l| l.genes.kind as u32);
        raw[signals_at + (i * SIGNALS + 47) * 4..][..4].copy_from_slice(&1f32.to_le_bytes());
        let brain = crate::species::instincts(kind);
        raw[links_at + i * LINKS * 8..][..LINKS * 8].copy_from_slice(bytemuck::cast_slice(&brain));
    }
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, w.recipe, w.age(), w.tick(), w.tree.clone(), &raw).unwrap();
    for minute in 0..=30 {
        if minute % 5 == 0 {
            let copy = back.export(&s.device, &s.queue, &s.pipes);
            s.wait();
            println!("after {minute} minutes, starting brains are in {:.1} % of the cells", 100.0 * marked(&copy.read().unwrap()));
        }
        s.steps(&mut back, 1800, 4);
    }
}

/// Cells that dissolve things outside their body dig homes in chalk, and at night a storm makes those flash that can glow.
#[test]
fn cells_dig_in_chalk_and_waves_glow() {
    let s = Soak::new().unwrap();
    let recipe = Recipe { scale: 5000, one_cell: false, start: Start::Full, map: MapPlan::default(), seed: 9, balance: BALANCE, mutation: MUTATION };
    let mut w = World::new(&s.device, &s.queue, &s.pipes, recipe);
    assert!(w.sites.chalk.len() > 200, "only {} patches of chalk", w.sites.chalk.len());
    let mut genes = s.genes(&mut w);
    genes.iter_mut().for_each(|g| (g.outside, g.glow) = (1.0, 1.0));
    let size = size_of::<crate::species::Genes>();
    s.queue.write_buffer(&w.species, (crate::species::TABLE * size) as u64, bytemuck::cast_slice(&genes));
    let soft = |w: &World| w.sketch().iter().filter(|g| **g & (ROCK | KIND_A) == ROCK | KIND_A).count();
    let before = soft(&w);
    // First a calm day, then a night with a storm.
    // Whoever is attacked flashes, too, which has nothing to do with the waves.
    let flashing = |w: &mut World| s.cells(w).iter().filter(|c| c.alive == 1 && c.flash > 0.9 && c.spark < 0.4).count();
    s.steps(&mut w, 240, 8);
    let calm = flashing(&mut w);
    // It is up to chance when the first of them meets chalk.
    for _ in 0..10 {
        s.steps(&mut w, 2400, 8);
        s.count(&mut w);
        if soft(&w) > before {
            break;
        }
    }
    assert!(soft(&w) > before, "nobody dug");
    let night = (0..40_000).map(|t| w.age().ceil() + f64::from(t)).find(|t| {
        let a = w.nature.weather(&w.sites, *t);
        a.storm > 0.7 && crate::nature::sky(*t, &a).day < 0.4
    });
    w.wait_until(&s.device, &s.queue, &s.pipes, night.expect("a storm at night"));
    s.steps(&mut w, 80, 8);
    let wild = flashing(&mut w);
    assert!(wild > 20 + 2 * calm, "{calm} flash on a calm day, {wild} in the storm");
}
/// Today's cells race against their ancestor in a sea of their own, for three rounds.
#[test]
fn a_race_shows_who_is_better() {
    let s = Soak::new().unwrap();
    let w = world(&s, 4000, false, Start::Full, 9);
    let (n, old) = crate::race::first(&w.tree, 0, &w.recipe);
    assert_eq!((n, old.brain.len()), (0, LINKS));
    // The same plant with far fewer chloroplasts.
    let mut lame = old.clone();
    lame.genes.want[9] *= 0.3;
    let mut r = crate::race::Race::new(["a".into(), "b".into()], [old, lame], w.recipe);
    while !r.over() && r.rounds.len() < 3 {
        r.run(&s.device, &s.queue, &s.pipes, 8);
        s.wait();
    }
    println!("{:?}, {:?}", r.shares(), r.rounds.iter().map(|r| r.iter().step_by(6).map(|l| l.1).collect::<Vec<_>>()).collect::<Vec<_>>());
    let all: Vec<f32> = r.shares().into_iter().flatten().collect();
    assert!(all.len() == 2 && all.iter().sum::<f32>() < 0.8, "{all:?}");
}

/// Glass walls take their silica out of the water, and nothing of it gets lost.
#[test]
fn glass_walls_take_silica_out_of_the_water() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 3000, false, Start::Full, 5);
    let mut genes = w.tree.lines.iter().find(|l| l.genes.kind == 0).unwrap().genes;
    genes.walls = [0.0, 0.0, 0.0, 1.0];
    genes.want[1] = genes.want[1].max(0.1);
    let at = [w.size[0] * 0.5, w.size[1] * 0.15];
    w.act(&s.device, &s.queue, &s.pipes, Act::Place { genes, brain: Vec::new(), parent: None, at, radius: 16.0, count: 120 });
    s.steps(&mut w, 2, 1);
    let start = s.count(&mut w);
    s.steps(&mut w, 1800, 1);
    let end = s.count(&mut w);
    assert_eq!(start.matter(), end.matter());
    assert!(end.dissolved_silica < start.dissolved_silica, "{} of {} is left in the water", end.dissolved_silica, start.dissolved_silica);
}

/// Places the same plants twice in one spot, with and without a gene, and returns how many of each live after a while.
fn side_by_side(s: &Soak, w: &mut World, at: [f32; 2], change: impl Fn(&mut Genes), steps: u32) -> [usize; 2] {
    let plain = Genes { hue: 0.1, sea: [0.0; 4], ..w.tree.lines.iter().find(|l| l.genes.kind == 0).unwrap().genes };
    let mut other = Genes { hue: 0.6, ..plain };
    change(&mut other);
    for genes in [plain, other] {
        w.act(&s.device, &s.queue, &s.pipes, Act::Place { genes, brain: Vec::new(), parent: None, at, radius: 14.0, count: 80 });
    }
    s.steps(w, steps, 1);
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    let cells: Vec<Cell> = bytemuck::pod_collect_to_vec(&copy.read().unwrap()[..w.capacity() as usize * size_of::<Cell>()]);
    let mut n = [0; 2];
    for c in cells.iter().filter(|c| c.alive == 1) {
        let hue = w.tree.lines.iter().find(|l| l.slot == c.species).map_or(0.0, |l| l.genes.hue);
        n[0] += ((hue - 0.1).abs() < 0.04) as usize;
        n[1] += ((hue - 0.6).abs() < 0.04) as usize;
    }
    n
}

#[test]
fn salt_harms_cells_that_are_not_made_for_it() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, false, Start::Full, 5);
    let at = [w.size[0] * 0.5, w.size[1] * 0.12];
    (0..12).for_each(|_| w.shape(&s.device, &s.queue, &s.pipes, Shape::Salt, at, 30.0));
    let [plain, made] = side_by_side(&s, &mut w, at, |g| g.sea[0] = 1.0, 1800);
    assert!(made > plain + 10, "{plain} without and {made} with the gene");
}

/// The brain that a cell gets from the player is the one that it has, and its species keeps its genes.
#[test]
fn a_brain_can_be_wired_anew() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, false, Start::Full, 5);
    s.steps(&mut w, 30, 1);
    let look = |w: &mut World, slot: u32| {
        w.ask_cell(&s.device, &s.queue, slot, [0.0; 2]);
        s.wait();
        w.cell().unwrap()
    };
    let slot = (0..200).find(|n| look(&mut w, *n).cell.alive == 1).unwrap();
    let old = look(&mut w, slot);
    let mut brain = old.brain.clone();
    // The first link goes silent.
    brain[0] &= 0xffff;
    w.act(&s.device, &s.queue, &s.pipes, Act::Rewire(Who::new(slot, &old.cell), brain.clone()));
    let new = look(&mut w, slot);
    assert_eq!((new.brain, new.cell.species, new.genes == old.genes), (brain, old.cell.species, true));
}

/// Parasites get into larger cells, live there, and nobody loses an atom.
#[test]
fn parasites_live_in_larger_cells() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 3000, false, Start::Full, 5);
    let line = |k: u32| w.tree.lines.iter().find(|l| l.genes.kind == k).unwrap().genes;
    let host = Genes { hue: 0.1, ..line(1) };
    let mut tiny = Genes { hue: 0.6, size: 300.0, lodge: [1.0, 0.0, 0.0, 0.0], ..line(1) };
    tiny.want[1] = 0.0;
    let at = [w.size[0] * 0.5, w.size[1] * 0.15];
    for genes in [host, tiny] {
        w.act(&s.device, &s.queue, &s.pipes, Act::Place { genes, brain: Vec::new(), parent: None, at, radius: 12.0, count: 100 });
    }
    s.steps(&mut w, 2, 1);
    let start = s.count(&mut w);
    let mut most = 0;
    for _ in 0..6 {
        s.steps(&mut w, 300, 1);
        let now = s.count(&mut w);
        assert_eq!(start.matter(), now.matter());
        most = most.max(now.lodgers);
        // What hosts have just given to them is not lost when the world is saved.
        s.steps(&mut w, 80, 8);
        let copy = w.export(&s.device, &s.queue, &s.pipes);
        s.wait();
        let mut back = World::restore(&s.device, &s.queue, &s.pipes, w.recipe, w.age(), w.tick(), w.tree.clone(), &copy.read().unwrap()).unwrap();
        assert_eq!(start.matter(), s.count(&mut back).matter());
        assert_eq!(start.matter(), s.count(&mut w).matter());
    }
    assert!(most >= 5, "at most {most} lived in others");
}

/// The virus power starts an outbreak among the cells that it is made for.
#[test]
fn the_player_can_start_an_outbreak() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 3000, false, Start::Full, 5);
    let plant = w.tree.lines.iter().find(|l| l.genes.kind == 0).unwrap().genes;
    let at = [w.size[0] * 0.5, w.size[1] * 0.2];
    let genes = Genes { ill: [0.5, 0.0, 0.0, 0.0], hue: 0.1, ..plant };
    w.act(&s.device, &s.queue, &s.pipes, Act::Place { genes, brain: Vec::new(), parent: None, at, radius: 14.0, count: 120 });
    w.strain = 0.5;
    w.shape(&s.device, &s.queue, &s.pipes, Shape::Virus, at, 14.0);
    s.steps(&mut w, 300, 1);
    let sick = s.cells(&mut w).iter().filter(|c| c.alive == 1 && c.virus != 0.0).count();
    assert!(sick > 10, "{sick} caught it");
}

/// Two parents with different brains have children with links of both.
#[test]
fn brains_of_both_parents_mix() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, false, Start::Full, 5);
    let plant = w.tree.lines.iter().find(|l| l.genes.kind == 0).unwrap().genes;
    let genes = Genes { bond: [1.0, 0.0, 0.0, 0.0], hue: 0.1, ..plant };
    // One brain only listens to the first sense, the other one only to the third, both to no effect.
    let of = |sense: u32| (0..LINKS as u32).map(|_| sense | 40 << 8 | 0x0100_0000).collect::<Vec<u32>>();
    let at = [w.size[0] * 0.5, w.size[1] * 0.1];
    for brain in [of(1), of(3)] {
        w.act(&s.device, &s.queue, &s.pipes, Act::Place { genes, brain, parent: None, at, radius: 8.0, count: 100 });
    }
    let mut mixed = 0;
    // Who meets whom is chance, so some worlds need longer for the first child.
    for n in 0..5 * w.capacity() {
        if mixed > 0 { break; }
        let slot = n % w.capacity();
        if slot == 0 { s.steps(&mut w, 2400, 1); }
        w.ask_cell(&s.device, &s.queue, slot, [0.0; 2]);
        s.wait();
        let c = w.cell().unwrap();
        let has = |sense: u32| c.brain.iter().filter(|l| **l & 255 == sense).count();
        mixed += (c.cell.alive == 1 && c.brain.len() == LINKS && has(1) >= 8 && has(3) >= 8 && has(1) + has(3) > LINKS * 3 / 4) as u32;
    }
    assert!(mixed > 0, "no child has links of both");
}

/// A thought that is linked to itself stays for a while after its cause is gone, and others fade at once.
#[test]
fn thoughts_can_remember() {
    let s = Soak::new().unwrap();
    let left = |own: u32| {
        let mut w = world(&s, 2000, false, Start::Full, 5);
        let plant = w.tree.lines.iter().find(|l| l.genes.kind == 0).unwrap().genes;
        // The sense that is always on wakes thought 57, which may be linked to itself. All other links do nothing.
        let mut brain = vec![40u32 << 8; LINKS];
        brain[0] = 57 << 8 | 0x7000_0000;
        brain[1] = 57 | 57 << 8 | own << 16;
        w.act(&s.device, &s.queue, &s.pipes, Act::Place { genes: Genes { hue: 0.1, ..plant }, brain: brain.clone(), parent: None, at: [w.size[0] * 0.5, w.size[1] * 0.1], radius: 1.0, count: 1 });
        s.steps(&mut w, 60, 1);
        let c = (0..w.capacity()).map(|n| { w.ask_cell(&s.device, &s.queue, n, [0.0; 2]); s.wait(); w.cell().unwrap() }).find(|c| c.cell.alive == 1 && c.brain[1] == brain[1]).unwrap();
        assert!(c.signals[57] > 0.7, "{}", c.signals[57]);
        // Its cause goes away.
        brain[0] = 57 << 8;
        w.act(&s.device, &s.queue, &s.pipes, Act::Rewire(Who::new(c.slot, &c.cell), brain));
        s.steps(&mut w, 60, 1);
        w.ask_cell(&s.device, &s.queue, c.slot, [0.0; 2]);
        s.wait();
        w.cell().unwrap().signals[57]
    };
    let (short, long) = (left(0), left(0x7000));
    assert!(short < 0.05 && long > 0.5, "{short} without a memory, {long} with one");
}

#[test]
fn a_full_world_gets_more_room() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 1000, false, Start::Full, 5);
    s.steps(&mut w, 240, 8);
    let before = s.count(&mut w);
    let (had, cells, reached) = (w.capacity(), s.cells(&mut w), reach(&s, &w));
    assert!(!w.crowded(before.alive) && w.crowded(had / 4 * 3 + 1));
    assert!(w.grow(&s.device, &s.queue, &s.pipes));
    assert_eq!(w.capacity(), had * 2);
    let after = s.count(&mut w);
    assert_eq!((after.matter(), after.alive, after.kinds, after.born), (before.matter(), before.alive, before.kinds, before.born));
    let now = s.cells(&mut w);
    assert!(bytemuck::cast_slice::<Cell, u8>(&now[..had as usize]) == bytemuck::cast_slice::<Cell, u8>(&cells) && now[had as usize..].iter().all(|c| c.alive == 0));
    assert_eq!(reach(&s, &w), reached, "empty memory costs no time");
    // Life goes on beyond the old limit.
    let who = now.iter().position(|c| c.alive == 1).unwrap();
    let who = Who::new(who as u32, &now[who]);
    for k in 0..(had / 50) as usize {
        let at = [(k % 20) as f32 / 20.0 * w.size[0], ((k / 20) % 8) as f32 / 10.0 * w.size[1] + 2.0];
        w.act(&s.device, &s.queue, &s.pipes, Act::Copy { who, at, radius: 5.0, count: 60 });
    }
    let many = s.count(&mut w);
    assert!(many.alive > had, "{} of {had}", many.alive);
    s.steps(&mut w, 240, 8);
    let b = s.count(&mut w);
    assert_eq!(b.matter(), many.matter());
    // It opens again with all its room.
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    let raw = copy.read().unwrap();
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, w.recipe, w.age(), w.tick(), w.tree.clone(), &raw).unwrap();
    assert_eq!((back.capacity(), s.count(&mut back).matter()), (had * 2, b.matter()));
    s.steps(&mut back, 240, 8);
    assert_eq!(s.count(&mut back).matter(), b.matter());
}

#[test]
fn a_sea_holds_more_than_512_species() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 1000, false, Start::Full, 5);
    // Cells that differ in so many genes that each is a species of its own.
    let base = w.tree.lines[0].genes;
    let mut dice = 1u32;
    let mut roll = || {
        dice = dice.wrapping_mul(1664525).wrapping_add(1013904223);
        (dice >> 16) as f32 / 65535.0
    };
    for k in 0..700 {
        let mut g = base;
        g.want.iter_mut().for_each(|w| *w = (*w * (0.4 + 1.2 * roll())).max(0.02 * roll()));
        [&mut g.arms, &mut g.form, &mut g.coat, &mut g.eat, &mut g.walls, &mut g.cut, &mut g.skin].into_iter().flatten().for_each(|v| *v = roll());
        let at = [roll() * w.size[0], (0.05 + 0.5 * roll()) * w.size[1]];
        w.act(&s.device, &s.queue, &s.pipes, Act::Place { genes: g.tidy(), brain: vec![], parent: Some(k % 3), at, radius: 4.0, count: 1 });
    }
    let c = s.count(&mut w);
    let far = |w: &World| w.tree.lines.iter().filter(|l| l.slot != crate::tree::NONE && l.slot as usize >= TABLE && l.now > 0).count();
    assert!(c.kinds.iter().sum::<u32>() == c.alive && far(&w) > 100, "{} behind the first table", far(&w));
    s.steps(&mut w, 480, 8);
    let c2 = s.count(&mut w);
    assert_eq!(c2.matter(), c.matter());
    assert!(far(&w) > 50, "{} are left", far(&w));
    // The card knows the genes of them all, also after loading.
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    let raw = copy.read().unwrap();
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, w.recipe, w.age(), w.tick(), w.tree.clone(), &raw).unwrap();
    for w in [&w, &back] {
        let table: Vec<Genes> = bytemuck::pod_collect_to_vec(&s.bytes(&w.species));
        for l in w.tree.lines.iter().filter(|l| l.slot != crate::tree::NONE && l.slot as usize >= TABLE) {
            assert!(table[w.capacity() as usize + l.slot as usize] == l.genes);
        }
    }
    assert_eq!(s.count(&mut back).matter(), c.matter());
    s.steps(&mut back, 240, 8);
    assert_eq!(s.count(&mut back).matter(), c.matter());
}

/// Needs a card with 8 GB: `cargo test --release -- --ignored a_million --nocapture`
#[test]
#[ignore]
fn a_million_places_fit() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 500_000, false, Start::Full, 5);
    s.steps(&mut w, 240, 8);
    let time = |s: &Soak, w: &mut World| {
        let from = std::time::Instant::now();
        s.steps(w, 1600, 8);
        from.elapsed().as_secs_f64() * 5.0
    };
    time(&s, &mut w);
    println!("{} places, {:.0} MB, {:.2} ms for a long step", w.capacity(), w.bytes as f64 / 1e6, time(&s, &mut w));
    let a = s.count(&mut w);
    let from = std::time::Instant::now();
    assert!(w.grow(&s.device, &s.queue, &s.pipes));
    let b = s.count(&mut w);
    println!("grew in {:.0} ms", from.elapsed().as_secs_f64() * 1e3);
    assert_eq!((b.matter(), b.alive, w.capacity()), (a.matter(), a.alive, crate::world::MAX_CELLS));
    println!("{} places, {:.0} MB, {:.2} ms for a long step", w.capacity(), w.bytes as f64 / 1e6, time(&s, &mut w));
    let b = s.count(&mut w);
    assert_eq!(b.matter(), a.matter());
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    let raw = copy.read().unwrap();
    println!("{} cells, {:.0} MB to save", b.alive, raw.len() as f64 / 1e6);
    let (recipe, age, tick, tree) = (w.recipe, w.age(), w.tick(), w.tree.clone());
    drop(w);
    let mut back = World::restore(&s.device, &s.queue, &s.pipes, recipe, age, tick, tree, &raw).unwrap();
    assert_eq!((back.capacity(), s.count(&mut back).matter()), (crate::world::MAX_CELLS, a.matter()));
}

/// Spores that hatch are made of what was in the water.
#[test]
fn spores_hatch_out_of_the_water() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, false, Start::Full, 3);
    s.steps(&mut w, 240, 8);
    let before = s.count(&mut w);
    let line = w.tree.lines.iter().position(|l| l.genes.kind == 1).unwrap();
    let at = [w.size[0] * 0.5, w.size[1] * 0.15];
    w.act(&s.device, &s.queue, &s.pipes, crate::god::Act::Hatch { genes: w.tree.lines[line].genes, line, at, radius: 20.0, count: 30 });
    let after = s.count(&mut w);
    assert!(after.alive >= before.alive + 20, "{} cells before and {} after", before.alive, after.alive);
    assert_eq!(before.matter(), after.matter());
}

/// A sea that has lost its grazers gets some back by itself, and they take hold.
#[test]
fn grazers_come_back() {
    let s = Soak::new().unwrap();
    let mut w = world(&s, 5000, false, Start::Full, 9);
    s.steps(&mut w, 3600, 8);
    s.count(&mut w);
    for (slot, c) in s.cells(&mut w).iter().enumerate().filter(|(_, c)| c.alive == 1) {
        if w.tree.lines.iter().any(|l| l.slot == c.species && matches!(l.genes.kind, 1 | 2)) {
            w.act(&s.device, &s.queue, &s.pipes, crate::god::Act::Remove(crate::god::Cells::One(crate::god::Who { slot: slot as u32, seed: c.seed, species: c.species })));
        }
    }
    s.steps(&mut w, 240, 8);
    let gone = s.count(&mut w);
    assert!(gone.kinds[1] < 10, "{:?}", gone.kinds);
    // Spores hatch every ten minutes.
    for _ in 0..13 {
        s.steps(&mut w, 1800, 8);
        println!("{:.0}: {:?}", w.age() / 60.0, s.count(&mut w).kinds);
    }
    let back = s.count(&mut w);
    assert!(back.kinds[1] > 30, "{:?}", back.kinds);
    assert_eq!(gone.matter(), back.matter());
}

/// What the player changes about a running world works at once, and the sea ends up with as much food as it should.
#[test]
fn the_rules_of_a_world_can_change() {
    use crate::rules::Rules;
    let s = Soak::new().unwrap();
    let mut w = world(&s, 2000, false, Start::Full, 7);
    s.steps(&mut w, 300, 1);
    let mut feed = |food: f32| {
        let now = s.count(&mut w);
        let (before, change) = (now.phosphorus as f64, food / w.tale.rules.food);
        w.rule(Rules { food, ..w.tale.rules.clone() }, Some(&now));
        for _ in 0..200 {
            s.steps(&mut w, 150, 1);
            let now = s.count(&mut w);
            w.feed(&s.device, &s.queue, &s.pipes, &now);
            if w.tale.rules.goal.is_none() {
                break;
            }
        }
        let now = s.count(&mut w);
        (now.phosphorus as f64 / before / change as f64, now)
    };
    let (more, a) = feed(1.5);
    assert!((more - 1.0).abs() < 0.06 && a.alive > 500, "{more}");
    let (less, b) = feed(1.0);
    assert!((less - 1.0).abs() < 0.06, "{less}");
    // From then on nothing is added or lost any more.
    w.rule(Rules { mutation: Some(0.0), virus: 0.0, sun: 0.5, warm: 5.0, life: 0.25, hunger: 2.0, luck: 2.0, harsh: 2.0, salt: 1.5, ..w.tale.rules.clone() }, Some(&b));
    s.steps(&mut w, 600, 1);
    let c = s.count(&mut w);
    assert_eq!(b.matter(), c.matter());
    assert!(c.old > b.old, "cells die of old age sooner");
}
