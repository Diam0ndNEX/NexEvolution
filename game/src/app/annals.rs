//! More pages of the field book: how traits changed over time, two cells side by side, records and discoveries.
use super::*;
use crate::hall::{Find, Hall, Record, FINDS, RECORDS};
use crate::groups::Group;
use crate::lang::{cells, tenths, thousands};
use crate::species::{Genes, ORGANELLES, PARTS};
use crate::tale::Sample;
use crate::ui::{bold, faint, icons, italic, jost, text, way, BONE, KINDS, LEFT, MID, RIGHT, SOFT};
use egui::{pos2, vec2, Align, Pos2, Rect};

pub fn trait_value(n: usize, v: f32) -> String {
    match n {
        0 | 7 => thousands(v.max(0.0) as u32),
        1 => tenths(v),
        4 | 5 => cell::fine_percent(v),
        _ => cell::percent(v),
    }
}
/// What was invented, and one sentence about it.
pub(super) fn discovery(n: usize) -> (&'static str, &'static str) {
    match n {
        0 => (tr("First nucleus"), tr("The DNA gets a room of its own")),
        1 => (tr("First power stations"), tr("Mitochondria burn sugar with oxygen")),
        2 => (tr("First chloroplasts"), tr("Sunlight turns into sugar")),
        3 => (tr("First grazer"), tr("Somebody begins to eat others")),
        4 => (tr("First hunter"), tr("The eaters are eaten")),
        5 => (tr("First shell"), tr("Thick skin against hungry mouths")),
        6 => (tr("First eye"), tr("A spot that tells light from dark")),
        7 => (tr("First whip"), tr("A flagellum to swim with")),
        8 => (tr("First oars"), tr("Hundreds of cilia that beat in waves")),
        9 => (tr("First cyst"), tr("Sleeping through hard times")),
        10 => (tr("First lodger"), tr("A swallowed cell lives on inside its eater")),
        11 => (tr("Life without sun"), tr("Living from the heat of the deep")),
        12 => (tr("First giant"), tr("Far bigger than all the others")),
        13 => (tr("First new species"), tr("Children that are no longer like their parents")),
        14 => (tr("First extinction"), tr("Not everyone makes it")),
        15 => (tr("Generation 100"), tr("A hundred mothers in a row")),
        16 => (tr("First parasite"), tr("Small cells that move into larger ones")),
        17 => (tr("First slime mat"), tr("Relatives stick together")),
        18 => (tr("First immunity"), tr("Enzymes that cut viruses to pieces")),
        19 => (tr("First partnership"), tr("Two species that feed each other")),
        20 => (tr("First glass house"), tr("A wall of silica")),
        21 => (tr("First warning"), tr("The attacked warn their kin with a smell")),
        22 => (tr("Life in brine"), tr("Pumps that hold out against salt")),
        _ => (tr("Life under pressure"), tr("Built for the weight of the deep")),
    }
}
pub(super) fn record_name(n: usize) -> &'static str {
    [tr("The largest"), tr("The fastest"), tr("The oldest"), tr("The deadliest"), tr("The longest line")][n % 5]
}
pub(super) fn record_value(n: usize, v: f32) -> String {
    match n {
        0 => fill("Size {}", &[&thousands(v as u32)]),
        1 => fill("Speed {}", &[&tenths(v)]),
        2 => fill("{} old", &[&clock(v as f64)]),
        3 => fill("{} swallowed", &[&cells(v as u32)]),
        _ if v < 2.0 => tr("1 generation").into(),
        _ => fill("{} generations", &[&thousands(v as u32)]),
    }
}

/// A row of the comparison: what, both values as text, and as numbers.
type Row = (&'static str, [String; 2], [f32; 2]);

/// A cell or a species that can be compared.
#[derive(Clone)]
struct Sitter {
    name: String,
    about: String,
    kind: usize,
    genes: Genes,
    seed: u32,
    rows: Vec<(&'static str, String, f32)>,
    org: [f32; PARTS],
}

impl App {
    /// The world's best goes into the book of all worlds.
    pub(super) fn keep_book(&mut self) {
        let Some(live) = &self.live else { return };
        // A speed test has no place, and nothing to remember.
        let Some(folder) = &live.folder else { return };
        let world = save::name(folder);
        let hall = self.menus.hall.get_or_insert_with(|| Hall::read(&self.home));
        if hall.add(&live.world.tale, &world) {
            if let Err(e) = hall.write(&self.home) {
                crate::report_error(&e.to_string());
            }
        }
    }

    // ---- one trait of all large species over time ----

    pub(super) fn traits(&mut self, k: &mut Kit) {
        let what = self.menus.book.trait_n;
        let live = self.live.as_ref().unwrap();
        let (tree, tale) = (&live.world.tree, &live.world.tale);
        let r = Rect::from_min_max(pos2(180.0, 290.0), pos2(k.size.x - 330.0, k.size.y - 110.0));
        let end = live.world.age().max(1.0);
        // The species that matter most, now or in their best time.
        let mut list: Vec<usize> = (0..tree.lines.len().min(tale.folks.len())).filter(|n| tale.folks[*n].samples.len() > 1).collect();
        list.sort_by_key(|n| std::cmp::Reverse((tree.lines[*n].alive(), tree.lines[*n].peak.max(tree.lines[*n].now))));
        list.truncate(12);
        if list.is_empty() || tale.whole.len() < 2 {
            k.words(pos2(100.0, 290.0), LEFT, tr("Give the world a little time, and the first lines appear here."), text(21.0), SOFT);
            return;
        }
        let all = || list.iter().flat_map(|n| &tale.folks[*n].samples).chain(&tale.whole).map(|s| s.traits[what]);
        let (mut low, mut top) = (all().fold(f32::MAX, f32::min), all().fold(f32::MIN, f32::max));
        let step = crate::ledger::round_step(((top - low) as f64).max(top.abs() as f64 * 0.1).max(1e-4) / 4.0) as f32;
        (low, top) = ((low / step).floor() * step, (top / step).ceil() * step);
        let parts = ((top - low) / step).round().max(1.0) as usize;
        // Depth grows downward, as in the sea.
        let place = |s: &Sample| {
            let v = (s.traits[what] - low) / (top - low);
            pos2(r.left() + (s.age / end) as f32 * r.width(), if what == 3 { r.top() + v * r.height() } else { r.bottom() - v * r.height() })
        };
        for i in 0..=parts {
            let v = i as f32 / parts as f32;
            let y = if what == 3 { r.top() + v * r.height() } else { r.bottom() - v * r.height() };
            k.line(vec![pos2(r.left(), y), pos2(r.right(), y)], 1.0, faint(BONE, 0.12));
            k.words(pos2(r.left() - 14.0, y), RIGHT, trait_value(what, low + v * (top - low)), text(17.0), SOFT);
        }
        for i in 0..=4 {
            let v = i as f32 / 4.0;
            k.words(pos2(r.left() + r.width() * v, r.bottom() + 26.0), MID, clock(end * v as f64), text(17.0), SOFT);
        }
        let mouse = k.mouse().filter(|m| r.expand(12.0).contains(*m));
        let near = mouse.and_then(|m| list.iter().map(|n| (*n, tale.folks[*n].samples.iter().map(|s| place(s).distance(m)).fold(f32::MAX, f32::min))).min_by(|a, b| a.1.total_cmp(&b.1)).filter(|d| d.1 < 26.0)).map(|d| d.0);
        for n in list.iter().rev() {
            let line = &tree.lines[*n];
            let on = near.is_none_or(|h| h == *n);
            let color = faint(KINDS[line.genes.kind as usize % 4], if near == Some(*n) { 1.0 } else if on { 0.6 } else { 0.18 });
            let points: Vec<Pos2> = tale.folks[*n].samples.iter().map(place).collect();
            k.line(points.clone(), if near == Some(*n) { 3.5 } else { 1.8 }, color);
            if !line.alive() {
                k.icon(icons::CLOSE, *points.last().unwrap(), 11.0, color);
            }
        }
        let whole: Vec<Pos2> = tale.whole.iter().map(place).collect();
        k.line(whole.clone(), 4.5, faint(INK, 0.8));
        k.line(whole.clone(), 3.0, faint(BONE, if near.is_none() { 1.0 } else { 0.4 }));
        // Names at the right end, moved apart where they would touch.
        let mut names: Vec<(f32, String, Color32, Option<usize>)> = list.iter().filter(|n| tree.lines[**n].alive()).take(12).map(|n| (place(tale.folks[*n].samples.last().unwrap()).y, tree.lines[*n].name().to_string(), KINDS[tree.lines[*n].genes.kind as usize % 4], Some(*n))).collect();
        names.push((whole.last().unwrap().y, tr("All cells together").into(), BONE, None));
        names.sort_by(|a, b| a.0.total_cmp(&b.0));
        const GAP: f32 = 34.0;
        for _ in 0..40 {
            for i in 1..names.len() {
                let miss = GAP - (names[i].0 - names[i - 1].0);
                if miss > 0.0 {
                    names[i - 1].0 -= miss / 2.0;
                    names[i].0 += miss / 2.0;
                }
            }
        }
        let mut go = None;
        for (y, name, color, n) in names {
            k.dot(pos2(r.right() + 22.0, y), 5.0, color);
            match n {
                Some(n) => {
                    if k.quiet(("line", n), pos2(r.right() + 38.0, y), LEFT, &name, 19.0, if near == Some(n) { BONE } else { SOFT }).clicked() {
                        go = Some(n);
                    }
                }
                None => {
                    k.words(pos2(r.right() + 38.0, y), LEFT, name, bold(19.0), BONE);
                }
            }
        }
        if let Some(m) = mouse {
            let age = ((m.x - r.left()) / r.width()).clamp(0.0, 1.0) as f64 * end;
            k.line(vec![pos2(m.x, r.top()), pos2(m.x, r.bottom())], 1.0, faint(BONE, 0.35));
            let (samples, name) = match near {
                Some(n) => (&tale.folks[n].samples, tree.lines[n].name().to_string()),
                None => (&tale.whole, tr("All cells together").to_string()),
            };
            if let Some(s) = samples.iter().min_by(|a, b| (a.age - age).abs().total_cmp(&(b.age - age).abs())) {
                k.dot(place(s), 6.0, BONE);
                let t = format!("{name}: {} ({})", trait_value(what, s.traits[what]), clock(s.age));
                let half = k.wide(&t, text(18.0)) / 2.0 + 12.0;
                k.note(pos2(m.x.clamp(r.left() + half, r.right() - half), r.top() - 20.0), &t, BONE);
            }
        }
        if let Some(n) = go {
            self.open_species(n);
        }
    }

    // ---- two cells side by side ----

    fn sitters(&self) -> Vec<Sitter> {
        let live = self.live.as_ref().unwrap();
        let (tree, tale) = (&live.world.tree, &live.world.tale);
        let share = |org: &[f32; PARTS]| {
            let b = org.iter().sum::<f32>().max(1.0);
            org.map(|o| o / b)
        };
        let mut all: Vec<Sitter> = Vec::new();
        for l in tale.lives.iter().rev() {
            let (Some(b), Some(line)) = (&l.body, tree.lines.get(l.line as usize)) else { continue };
            let Some(genes) = b.genes() else { continue };
            let mut org = [0.0; PARTS];
            org.iter_mut().zip(&b.org).for_each(|(a, b)| *a = *b as f32);
            let whole: f32 = org.iter().sum();
            let org = share(&org);
            let rows = vec![
                (tr("Size"), thousands(whole as u32), whole),
                (tr("Health"), cell::percent(b.health), b.health),
                (tr("Energy"), cell::percent(b.energy), b.energy),
                (tr("Age"), clock(b.age as f64), b.age),
                (tr("Generation"), thousands(l.generation), l.generation as f32),
                (tr("Cells swallowed"), thousands(l.count(crate::tale::ATE)), l.count(crate::tale::ATE) as f32),
            ];
            let about = if l.over { tr("died") } else { tr("alive") };
            all.push(Sitter { name: line.name().into(), about: fill("Generation {}, {}", &[&thousands(l.generation), &about]), kind: genes.kind as usize % 4, genes, seed: l.seed, rows, org });
        }
        all
    }

    pub(super) fn compare(&mut self, k: &mut Kit) {
        let all = self.sitters();
        if all.len() < 2 {
            k.lines(pos2(100.0, 150.0), 640.0, tr("Click two cells in the world, one after the other. Then you can compare them here."), text(21.0), SOFT, Align::Min);
            return;
        }
        let mut pair = self.menus.book.pair.map(|n| n.min(all.len() - 1));
        if pair[0] == pair[1] {
            pair = [0, 1];
        }
        let (mid, low) = (k.size.x / 2.0, (k.size.y - LEAST.y) * 0.5);
        for side in 0..2 {
            let s = &all[pair[side]];
            let x = if side == 0 { 290.0 } else { k.size.x - 290.0 };
            self.pose(side, s.genes, s.seed);
            if let Some(p) = &self.menus.portraits[side] {
                p.show(k, pos2(x, 420.0 + low), 200.0);
            }
            k.words(pos2(x, 150.0 + low * 0.5), MID, &s.name, italic(38.0), BONE);
            let r = k.words(pos2(x + 9.0, 190.0 + low * 0.5), MID, &s.about, text(19.0), SOFT);
            k.dot(pos2(r.left() - 14.0, r.center().y), 5.5, KINDS[s.kind]);
            // The arrows leave out the cell on the other side.
            let step = |by: usize| {
                let mut n = pair[side];
                loop {
                    n = (n + by) % all.len();
                    if n != pair[1 - side] {
                        return n;
                    }
                }
            };
            let tree = &self.live.as_ref().unwrap().world.tree;
            super::facts::Spot { x: x - 205.0, wide: 410.0, y: 710.0 + low }.abilities(k, tree, &s.genes, KINDS[s.kind]);
            if all.len() > 2 {
                if k.knob(if side == 0 { "left before" } else { "right before" }, pos2(x - 60.0, 662.0 + low), 24.0, icons::LEFT, crate::ui::Fill::Hollow, "").clicked() {
                    self.menus.book.pair[side] = step(all.len() - 1);
                    self.menus.book.pair[1 - side] = pair[1 - side];
                }
                if k.knob(if side == 0 { "left after" } else { "right after" }, pos2(x + 60.0, 662.0 + low), 24.0, icons::RIGHT, crate::ui::Fill::Hollow, "").clicked() {
                    self.menus.book.pair[side] = step(1);
                    self.menus.book.pair[1 - side] = pair[1 - side];
                }
            }
        }
        let (a, b) = (&all[pair[0]], &all[pair[1]]);
        let mut rows: Vec<Row> = a.rows.iter().zip(&b.rows).map(|(a, b)| (a.0, [a.1.clone(), b.1.clone()], [a.2, b.2])).collect();
        rows.insert(0, (tr("Way of life"), [a, b].map(|s| tr(Group::likely(&s.genes).name()).to_string()), [a.kind as f32, b.kind as f32]));
        let mut parts: Vec<usize> = (0..PARTS).filter(|o| a.org[*o].max(b.org[*o]) > 0.004).collect();
        // What differs most comes first.
        let differ = |o: usize| (a.org[o] - b.org[o]).abs();
        parts.sort_by(|x, y| differ(*y).total_cmp(&differ(*x)));
        let split = rows.len();
        let room = ((k.size.y - 190.0) / 31.0) as usize;
        rows.extend(parts.into_iter().map(|o| (tr(ORGANELLES[o]), [a, b].map(|s| if s.org[o] > 0.0 { cell::fine_percent(s.org[o]) } else { tr("none").into() }), [a.org[o], b.org[o]])));
        rows.truncate(room.saturating_sub(2));
        let mut y = 150.0;
        for (n, (name, t, v)) in rows.into_iter().enumerate() {
            if n == split {
                y += 14.0;
                k.words(pos2(mid, y), MID, tr("What they are made of"), jost(22.0), SOFT);
                y += 34.0;
            }
            // A clear difference is marked: the larger side glows, and bars grow from the middle.
            let most = v[0].abs().max(v[1].abs()).max(1e-6);
            let far = (v[0] - v[1]).abs() / most > 0.2;
            k.words(pos2(mid, y), MID, name, text(19.0), if far { BONE } else { SOFT });
            for side in 0..2 {
                let out = if side == 0 { -1.0 } else { 1.0 };
                let bright = far && v[side] >= v[1 - side];
                let s = [a, b][side];
                if n > 0 {
                    let long = 64.0 * v[side].max(0.0) / most;
                    let from = mid + out * 104.0;
                    let bar = Rect::from_two_pos(pos2(from, y - 3.5), pos2(from + out * long, y + 3.5));
                    k.ui.painter().rect_filled(bar, 3.5, faint(KINDS[s.kind], if bright { 1.0 } else { 0.35 }));
                }
                k.words(pos2(mid + out * 184.0, y), if side == 0 { RIGHT } else { LEFT }, &t[side], if bright { bold(19.0) } else { text(19.0) }, if bright { BONE } else { SOFT });
            }
            y += 31.0;
        }
    }

    // ---- records ----

    pub(super) fn records(&mut self, k: &mut Kit) {
        self.keep_book();
        let live = self.live.as_ref().unwrap();
        let mine = live.world.tale.records.clone();
        let hall = self.menus.hall.clone().unwrap_or_default();
        let chosen = self.menus.book.record.min(RECORDS.len() - 1);
        let low = (k.size.y - LEAST.y) * 0.5;
        k.words(pos2(650.0, 132.0), LEFT, tr("In this world"), text(19.0), SOFT);
        k.words(pos2(1040.0, 132.0), LEFT, tr("In all your worlds"), text(19.0), SOFT);
        let mut y = 200.0;
        for n in 0..RECORDS.len() {
            let r = Rect::from_min_max(pos2(620.0, y - 42.0), pos2(1300.0, y + 62.0));
            let a = k.press(("record", n), r);
            if chosen == n || a.hovered() {
                k.ui.painter().rect_filled(r, 24.0, faint(BONE, if chosen == n { 0.1 } else { 0.05 }));
            }
            if a.clicked() || a.hovered() {
                self.menus.book.record = n;
            }
            let show = |x: f32, r: Option<&Record>, world: bool| {
                let Some(r) = r else {
                    k.words(pos2(x, y), LEFT, tr("nobody yet"), text(19.0), SOFT);
                    return;
                };
                k.words(pos2(x, y - 14.0), LEFT, record_value(n, r.value), jost(26.0), BONE);
                k.dot(pos2(x + 6.0, y + 18.0), 5.0, KINDS[r.kind as usize % 4]);
                k.words(pos2(x + 20.0, y + 18.0), LEFT, &r.name, italic(20.0), BONE);
                let at = if world { r.world.clone() } else { clock(r.age) };
                k.words(pos2(x + 20.0, y + 42.0), LEFT, at, text(17.0), SOFT);
            };
            show(650.0, mine.get(n).and_then(|r| r.as_ref()), false);
            show(1040.0, hall.records.get(n).and_then(|r| r.as_ref()), true);
            y += 116.0;
        }
        let first = mine.get(chosen).and_then(|r| r.clone()).or(hall.records.get(chosen).and_then(|r| r.clone()));
        if let Some((r, genes)) = first.and_then(|r| r.genes().map(|g| (r, g))) {
            self.pose(0, genes, r.seed);
            if let Some(p) = &self.menus.portraits[0] {
                p.show(k, pos2(330.0, 420.0 + low * 0.6), 225.0);
            }
            k.words(pos2(330.0, 690.0 + low * 0.6), MID, record_name(chosen), jost(30.0), BONE);
            k.words(pos2(330.0, 730.0 + low * 0.6), MID, &r.name, italic(24.0), BONE);
        }
        // And the species as a whole.
        let tree = &self.live.as_ref().unwrap().world.tree;
        let age = self.live.as_ref().unwrap().world.age();
        let lived = |l: &tree::Line| if l.alive() { age - l.born } else { l.ended - l.born };
        let tale = &self.live.as_ref().unwrap().world.tale;
        // The best of the living and the dead in each respect, and in words how good it was.
        let best = |v: &dyn Fn(usize) -> f64, t: &dyn Fn(f64) -> String| (0..tree.lines.len()).map(|n| (n, v(n))).filter(|b| b.1 > 0.0).max_by(|a, b| a.1.total_cmp(&b.1).then(tree.lines[a.0].peak.cmp(&tree.lines[b.0].peak))).map(|b| (b.0, t(b.1)));
        let mut young = vec![0u32; tree.lines.len()];
        (0..tree.lines.len()).filter_map(|n| tree.real_parent(n)).for_each(|p| young[p] += 1);
        let mut meals = vec![0.0; tree.lines.len()];
        for (p, w) in &tale.web {
            if let Some(m) = meals.get_mut(crate::tale::unpair(*p).0 as usize) {
                *m += w[0] as f64;
            }
        }
        let list = [
            (tr("Most numerous now"), best(&|n| tree.lines[n].now as f64, &|v| cells(v as u32))),
            (tr("Most numerous ever"), best(&|n| tree.lines[n].peak as f64, &|v| cells(v as u32))),
            (tr("Lived the longest"), best(&|n| lived(&tree.lines[n]), &|v| clock(v))),
            (tr("Most new species from it"), best(&|n| young[n] as f64, &|v| if v < 1.5 { tr("1 species").into() } else { fill("{} species", &[&v]) })),
            (tr("Ate the most"), best(&|n| meals[n], &|v| fill("{} swallowed", &[&cells(v as u32)]))),
            (tr("Most widely spread"), best(&|n| if tree.lines[n].alive() { tale.folks.get(n).map_or(0.0, |f| f.range.iter().map(|r| r.count_ones()).sum::<u32>() as f64 / 96.0) } else { 0.0 }, &|v| fill("in {} of the sea", &[&cell::percent(v as f32)]))),
        ];
        let x = 1340.0;
        k.words(pos2(x, 132.0), LEFT, tr("Among the species"), text(19.0), SOFT);
        let mut go = None;
        for (n, (what, b)) in list.into_iter().enumerate() {
            let y = 186.0 + 116.0 * n as f32;
            k.words(pos2(x, y - 14.0), LEFT, what, jost(21.0), BONE);
            let Some((line, t)) = b else {
                k.words(pos2(x, y + 14.0), LEFT, tr("nobody yet"), text(18.0), SOFT);
                continue;
            };
            let l = &tree.lines[line];
            k.dot(pos2(x + 6.0, y + 16.0), 5.0, KINDS[l.genes.kind as usize % 4]);
            if k.quiet(("record species", n), pos2(x + 20.0, y + 16.0), LEFT, l.name(), 20.0, BONE).clicked() {
                go = Some(line);
            }
            k.words(pos2(x + 20.0, y + 40.0), LEFT, t, text(17.0), SOFT);
        }
        if let Some(n) = go {
            self.open_species(n);
        }
    }

    // ---- discoveries ----

    pub(super) fn discoveries(&mut self, k: &mut Kit) {
        self.keep_book();
        let mine = &self.live.as_ref().unwrap().world.tale.finds;
        let none = Hall::default();
        let hall = self.menus.hall.as_ref().unwrap_or(&none);
        let of = |list: &[Find], n: usize| list.iter().find(|f| f.what == n).cloned();
        k.words(pos2(100.0, 132.0), LEFT, fill("This world has invented {} of {} things. In all your worlds it is {}.", &[&mine.len(), &FINDS, &hall.finds.len()]), text(20.0), SOFT);
        let (across, down) = (if k.size.x > 1500.0 { 6 } else { 5 }, FINDS.div_ceil(if k.size.x > 1500.0 { 6 } else { 5 }));
        let step = vec2((k.size.x - 160.0) / across as f32, (k.size.y - 210.0) / down as f32);
        for n in 0..FINDS {
            let at = pos2(80.0 + step.x * (n % across) as f32, 178.0 + step.y * (n / across) as f32);
            let (here, else_where) = (of(mine, n), of(&hall.finds, n));
            let (name, about) = discovery(n);
            let dot = at + vec2(44.0, 60.0);
            let strong = if here.is_some() { 1.0 } else { 0.5 };
            match &here {
                Some(f) => {
                    let color = KINDS[f.kind as usize % 4];
                    k.glow(dot, vec2(56.0, 56.0), faint(color, 0.35), Color32::TRANSPARENT);
                    k.dot(dot, 27.0, faint(INK, 0.9));
                    k.ring(dot, 27.0, 2.5, color);
                    // A small cell with a nucleus and a few parts, different for each.
                    k.dot(dot, 9.0, faint(color, 0.9));
                    for i in 0..5 {
                        k.dot(dot + way(i as f32 * 1.257 + n as f32) * 17.5, 2.0 + ((i * 7 + n * 3) % 4) as f32 * 0.7, faint(BONE, 0.75));
                    }
                }
                None => {
                    k.ring(dot, 27.0, 1.5, faint(BONE, 0.3));
                    k.words(dot, MID, "?", jost(24.0), faint(BONE, 0.4));
                }
            }
            let x = at.x + 88.0;
            let wide = step.x - 100.0;
            k.squeezed(pos2(x, at.y + 34.0), name, jost, 22.0, wide, faint(BONE, strong));
            let r = k.lines(pos2(x, at.y + 49.0), wide, about, text(17.0), faint(SOFT, strong), Align::Min);
            let y = r.bottom() + 16.0;
            match (&here, &else_where) {
                (Some(f), _) => {
                    let e = k.words(pos2(x, y), LEFT, clock(f.age), bold(16.0), SOFT);
                    k.squeezed(pos2(e.right() + 8.0, y), &f.name, italic, 17.0, x + wide - e.right() - 8.0, BONE);
                }
                (None, Some(f)) => {
                    k.words(pos2(x, y), LEFT, fill("already in {}", &[&f.world]), text(16.0), faint(SOFT, 0.8));
                }
                _ => {}
            }
        }
    }
}
