//! A species on the big screen: the film of its evolution, and a glowing poster with its family.
use super::*;
use crate::lang::{cells, tenths, thousands};
use crate::species::{founders, Genes};
use crate::tree::Line;
use crate::ui::{faint, icons, italic, jost, text, BONE, KINDS, LEFT, MID, RIGHT, SOFT};
use egui::{pos2, vec2, Rect};

struct Stage {
    name: String,
    genes: Genes,
    when: String,
    /// What is new compared with the stage before.
    news: Vec<String>,
}
/// One species, from the first cell to today.
pub struct Evolution {
    pub line: usize,
    stages: Vec<Stage>,
    /// Where the film is, in seconds.
    at: f32,
    playing: bool,
    /// It is being written to disk. Then every picture counts 1/30 s, however long it takes.
    pub saving: bool,
}
impl Evolution {
    /// Seconds from one species to the next: the whole film takes about half a minute to a minute.
    fn step(&self) -> f32 {
        let n = (self.stages.len() - 1).max(1) as f32;
        (32.0 / n).clamp((54.0 / n).min(4.0), 9.0)
    }
    const END: f32 = 4.0;
    fn long(&self) -> f32 {
        self.step() * (self.stages.len() - 1) as f32 + Self::END
    }
    /// How much of the film is over, from 0 to 1. The music grows with it.
    pub fn share(&self) -> f32 {
        self.at / self.long()
    }
    /// Starts again.
    pub fn play_from_start(&mut self) {
        (self.at, self.playing) = (0.0, true);
    }
    /// The stage, and how far the cell has changed into the next one.
    fn now(&self) -> (usize, f32) {
        let p = self.at / self.step();
        let n = (p as usize).min(self.stages.len() - 1);
        if n + 1 == self.stages.len() {
            return (n, 0.0);
        }
        let t = ((p.fract() - 0.28) / 0.72).clamp(0.0, 1.0);
        (n, t * t * (3.0 - 2.0 * t))
    }
}

impl App {
    pub(super) fn open_film(&mut self, line: usize) {
        let Some(live) = &self.live else { return };
        let tree = &live.world.tree;
        let mut chain = vec![line];
        while let Some(p) = tree.real_parent(*chain.last().unwrap()) {
            chain.push(p);
        }
        chain.reverse();
        let mut stages: Vec<Stage> = Vec::new();
        let first = &tree.lines[chain[0]];
        // A world that began with finished cells has no beginnings to show, so the film borrows them.
        if first.genes.kind != Kind::Simple as u32 {
            if let Some(f) = founders(live.world.recipe.seed, Start::Early).into_iter().find(|f| f.genes.skin_light > 0.0) {
                stages.push(Stage { name: tr("The first cells").into(), genes: f.genes, when: tr("Long before this world").into(), news: Vec::new() });
            }
        }
        for n in chain {
            let l = &tree.lines[n];
            let news = stages.last().map_or(Vec::new(), |s| {
                // New parts are the big steps. What only grew or shrank comes after them.
                let is_new = |i: &usize| s.genes.want[*i] < 0.002 && l.genes.want[*i] > 0.004;
                let new = (0..crate::species::PARTS).filter(is_new).map(|i| fill("New: {}", &[&tr(crate::species::ORGANELLES[i])]));
                let rest = book::changes(&s.genes, &l.genes).into_iter().filter(|c| !(0..crate::species::PARTS).any(|i| is_new(&i) && tr(crate::species::ORGANELLES[i]) == c.0));
                new.chain(rest.map(|(what, from, to)| fill("{}: from {} to {}", &[&what, &from, &to]))).take(6).collect()
            });
            stages.push(Stage { name: l.name().into(), genes: l.genes, when: clock(l.born), news });
        }
        self.menus.evolution = Some(Evolution { line, stages, at: 0.0, playing: true, saving: false });
        self.go(Page::Film);
    }

    /// Moves the film on. While it is saved, the disk sets the pace.
    pub(super) fn play(&mut self, dt: f32) {
        if let (Page::Morning, Some(m)) = (self.page, &mut self.menus.morning) {
            m.play(dt.min(0.1));
        }
        let Some(e) = &mut self.menus.evolution else { return };
        if self.page == Page::Film && e.playing && !e.saving {
            e.at = (e.at + dt.min(0.1)).min(e.long());
        }
    }

    /// Stops the film for a moment, goes on with it, or starts it again after its end.
    pub(super) fn pause_film(&mut self) {
        if let (Page::Morning, Some(m)) = (self.page, &mut self.menus.morning) {
            return m.pause();
        }
        match &mut self.menus.evolution {
            Some(e) if e.saving => {}
            Some(e) if e.at >= e.long() => e.play_from_start(),
            Some(e) => e.playing = !e.playing,
            None => {}
        }
    }

    pub(super) fn evolution(&mut self, k: &mut Kit) {
        let Some(e) = &self.menus.evolution else {
            self.go(Page::World);
            return;
        };
        let (n, t) = e.now();
        let (a, b) = (&e.stages[n], &e.stages[(n + 1).min(e.stages.len() - 1)]);
        let genes = a.genes.toward(&b.genes, t);
        // Growth shows, but small cells stay large enough to see.
        let most = e.stages.iter().map(|s| s.genes.size).fold(1.0, f32::max);
        let scale = (genes.size / most).powf(0.28);
        let (line, last) = (e.line, e.stages.len() - 1);
        let color = |g: &Genes| KINDS[g.kind as usize % 4];
        k.solid.push(k.whole());
        k.ui.painter().rect_filled(k.whole(), 0.0, INK);
        let low = (k.size.y - LEAST.y) * 0.5;
        let at = pos2(k.size.x / 2.0, 400.0 + low);
        stars(k);
        k.glow(at, vec2(720.0, 560.0), faint(color(&genes), 0.16), Color32::TRANSPARENT);
        self.pose(0, genes, line as u32 + 7);
        if let Some(p) = &mut self.menus.portraits[0] {
            p.scale = scale * 0.7;
            p.float(k, at, 470.0, 0.72);
        }
        let e = self.menus.evolution.as_ref().unwrap();
        // Names and news cross over in the middle of the change.
        let s = if t < 0.5 { &e.stages[n] } else { &e.stages[n + 1] };
        let seen = ((t - 0.5).abs() * 5.0).min(1.0);
        k.words(pos2(at.x, 768.0 + low * 1.5), MID, &s.name, italic(48.0), faint(BONE, seen));
        k.words(pos2(at.x, 812.0 + low * 1.5), MID, &s.when, text(21.0), faint(SOFT, seen));
        for (i, t) in s.news.iter().enumerate() {
            let mut size = 22.0;
            while k.wide(t, text(size)) > k.size.x - at.x - 380.0 - 48.0 && size > 14.0 {
                size -= 0.5;
            }
            k.words(pos2(at.x + 380.0, 400.0 + low + 38.0 * (i as f32 - (s.news.len() - 1) as f32 / 2.0)), LEFT, t, text(size), faint(BONE, seen));
        }
        // The way so far, with a dot for each species.
        let y = k.size.y - 92.0;
        let (from, to) = (k.size.x * 0.2, k.size.x * 0.8);
        let place = |v: f32| pos2(from + (to - from) * v / last.max(1) as f32, y);
        k.line(vec![place(0.0), place(last.max(1) as f32)], 2.0, faint(BONE, 0.25));
        k.line(vec![place(0.0), place(n as f32 + t)], 3.0, color(&genes));
        for (i, s) in e.stages.iter().enumerate() {
            let past = i as f32 <= n as f32 + t + 0.01;
            k.dot(place(i as f32), if past { 7.0 } else { 5.0 }, if past { color(&s.genes) } else { faint(BONE, 0.4) });
        }
        if last > 0 {
            k.words(pos2(from, y + 28.0), LEFT, &e.stages[0].name, text(17.0), SOFT);
            k.words(pos2(to, y + 28.0), RIGHT, tr("Today"), text(17.0), SOFT);
        } else {
            k.words(pos2(at.x, y + 28.0), MID, tr("It has not changed into anything new yet. Come back when its line has grown."), text(19.0), SOFT);
        }
        if self.menus.clean {
            k.words(pos2(k.size.x - 48.0, 48.0), RIGHT, "NexEvolution", jost(22.0), faint(BONE, 0.6));
            // The buttons stay where they are, unseen. Otherwise a click between two pictures would get lost.
            k.ui.set_opacity(0.0);
        }
        let (over, saving, playing) = (e.at >= e.long(), e.saving, e.playing);
        let share = e.at / e.long();
        let back = k.back(tr("Evolution film"));
        if saving {
            k.words(pos2(k.size.x - 60.0, 54.0), RIGHT, fill("Saving the film: {}", &[&cell::percent(share)]), text(20.0), BONE);
        } else {
            let icon = if playing && !over { icons::PAUSE } else { icons::PLAY };
            if k.knob("play film", pos2(from - 70.0, y), 26.0, icon, crate::ui::Fill::Solid, "").clicked() {
                self.pause_film();
            }
            if k.act("save film", pos2(k.size.x - 110.0, k.size.y - 120.0), icons::SAVE, tr("Save as video"), false).clicked() {
                self.menus.evolution.as_mut().unwrap().play_from_start();
                self.record_evolution();
            }
        }
        if back {
            self.stop_film();
            self.open_species(line);
        }
    }
    /// Shows one moment of the film, for the walk through all screens.
    pub(super) fn play_to(&mut self, share: f32) {
        if let Some(e) = &mut self.menus.evolution {
            (e.at, e.playing) = (e.long() * share, false);
        }
    }
    /// Stops saving. What was filmed so far is kept. The page stays as it is while it fades away.
    pub(super) fn stop_film(&mut self) {
        if let Some(e) = self.menus.evolution.as_mut().filter(|e| e.saving) {
            (e.saving, e.playing) = (false, false);
            self.stop_recording();
        }
        if let Some(m) = self.menus.morning.as_mut().filter(|m| m.saving) {
            m.saving = false;
            self.stop_recording();
        }
    }
    /// Moves the film that is being saved to its next picture. Returns its number, or none after the last.
    pub(super) fn next_picture(&mut self) -> Option<u32> {
        if self.page == Page::Morning {
            return self.menus.morning.as_mut()?.next_picture();
        }
        let e = self.menus.evolution.as_mut()?;
        let n = (e.at * crate::film::RATE as f32).round() as u32;
        if e.at > e.long() {
            (e.saving, e.playing) = (false, false);
            return None;
        }
        e.at = (n + 1) as f32 / crate::film::RATE as f32;
        Some(n)
    }

    pub(super) fn poster(&mut self, k: &mut Kit) {
        let line = self.menus.poster;
        let Some(live) = self.live.as_ref().filter(|l| line < l.world.tree.lines.len()) else {
            self.go(Page::World);
            return;
        };
        let l = live.world.tree.lines[line];
        let color = KINDS[l.genes.kind as usize % 4];
        k.solid.push(k.whole());
        k.ui.painter().rect_filled(k.whole(), 0.0, INK);
        stars(k);
        let low = (k.size.y - LEAST.y) * 0.5;
        let at = pos2(430.0, 500.0 + low);
        k.glow(at, vec2(760.0, 700.0), faint(color, 0.22), Color32::TRANSPARENT);
        self.pose(0, l.genes, line as u32 + 7);
        if let Some(p) = &mut self.menus.portraits[0] {
            p.scale = 0.72;
            p.float(k, at, 470.0, 0.72);
        }
        let live = self.live.as_ref().unwrap();
        let x = 860.0;
        let mut size = 72.0;
        while k.wide(l.name(), italic(size)) > k.size.x - x - 60.0 {
            size -= 2.0;
        }
        let mut y = 190.0 + low * 0.6;
        k.words(pos2(x, y), LEFT, l.name(), italic(size), BONE);
        y += 62.0;
        k.dot(pos2(x + 8.0, y), 7.0, color);
        let state = if l.alive() { cells(l.now) } else { fill("died out at {}", &[&clock(l.ended)]) };
        k.words(pos2(x + 26.0, y), LEFT, format!("{}, {state}", tr(live.world.tale.group(&live.world.tree, line).name())), text(24.0), BONE);
        y += 66.0;
        if let Some(s) = live.world.tale.folks.get(line).and_then(|f| f.samples.last()) {
            let facts = [(tr("Size"), thousands(s.traits[0] as u32)), (tr("Top speed"), tenths(s.traits[1])), (tr("Armor"), cell::percent(s.traits[2])), (tr("Generation"), thousands(s.traits[7] as u32))];
            for (i, (name, v)) in facts.into_iter().enumerate() {
                let x = x + 160.0 * i as f32;
                k.words(pos2(x, y), LEFT, v, jost(34.0), BONE);
                k.words(pos2(x, y + 32.0), LEFT, name, text(18.0), SOFT);
            }
        }
        y += 92.0;
        k.words(pos2(x, y), LEFT, tr("Its family"), jost(24.0), BONE);
        family(k, &live.world.tree, line, live.world.age(), Rect::from_min_max(pos2(x, y + 34.0), pos2(k.size.x - 60.0, k.size.y - 110.0)));
        let world = live.folder.as_deref().map_or(String::new(), save::name);
        k.words(pos2(x, k.size.y - 52.0), LEFT, fill("From the world {}, at {}", &[&world, &clock(live.world.age())]), text(18.0), SOFT);
        if self.menus.clean {
            k.words(pos2(k.size.x - 60.0, 54.0), RIGHT, "NexEvolution", jost(24.0), faint(BONE, 0.7));
            return;
        }
        if k.act("save poster", pos2(k.size.x - 110.0, 90.0), icons::SAVE, tr("Save as picture"), false).clicked() {
            self.menus.print = true;
        }
        if k.back(tr("Poster")) {
            self.open_species(line);
        }
    }
}

/// Faint lights in the dark, always in the same places.
fn stars(k: &Kit) {
    let mut dice = crate::species::Dice(77);
    for _ in 0..90 {
        let at = pos2(dice.roll() * k.size.x, dice.roll() * k.size.y);
        let r = 0.8 + 1.8 * dice.roll() * dice.roll();
        k.dot(at, r, faint(BONE, 0.1 + 0.25 * dice.roll()));
    }
}

/// The relatives of a species along time, with itself and its ancestors lit up.
fn family(k: &Kit, tree: &Tree, line: usize, age: f64, r: Rect) {
    let mut own = vec![line];
    while let Some(p) = tree.real_parent(*own.last().unwrap()) {
        own.push(p);
    }
    let root = *own.last().unwrap();
    let from = |n: usize| {
        let mut p = Some(n);
        while let Some(q) = p {
            if q == root {
                return true;
            }
            p = tree.real_parent(q);
        }
        false
    };
    let most = (r.height() / 27.0) as usize;
    let mut all: Vec<usize> = (0..tree.lines.len()).filter(|n| (tree.lines[*n].notable() && from(*n)) || own.contains(n)).collect();
    all.sort_by_key(|n| (!own.contains(n), std::cmp::Reverse(tree.lines[*n].peak)));
    all.truncate(most.max(own.len().min(most)));
    // Children come right below their parents, the oldest first.
    let mut order: Vec<usize> = Vec::new();
    let mut open = vec![root];
    while let Some(n) = open.pop() {
        order.push(n);
        let mut children: Vec<usize> = all.iter().copied().filter(|c| *c != n && nearest(tree, *c, &all) == Some(n)).collect();
        children.sort_by(|a, b| tree.lines[*b].born.total_cmp(&tree.lines[*a].born));
        open.extend(children);
    }
    let names = 190.0;
    let first = tree.lines[root].born;
    let x = |t: f64| r.left() + 8.0 + (r.width() - names) * ((t - first) / (age - first).max(1.0)) as f32;
    let gap = (r.height() / order.len().max(1) as f32).min(34.0);
    let spot = |n: usize| order.iter().position(|o| *o == n).map(|i| r.top() + gap * (i as f32 + 0.5));
    for n in &order {
        let l: &Line = &tree.lines[*n];
        let y = spot(*n).unwrap();
        let lit = own.contains(n);
        let color = faint(KINDS[l.genes.kind as usize % 4], if lit { 1.0 } else { 0.42 });
        let wide: f32 = if *n == line { 4.0 } else if lit { 2.6 } else { 1.6 };
        let end = pos2(x(if l.alive() { age } else { l.ended }), y);
        if let Some(p) = nearest(tree, *n, &all).and_then(spot).filter(|_| *n != root) {
            k.line(vec![pos2(x(l.born), p), pos2(x(l.born), y)], wide.min(2.6), color);
        }
        k.line(vec![pos2(x(l.born), y), end], wide, color);
        k.dot(end, if *n == line { 7.0 } else { 4.0 }, color);
        let size = if *n == line { 21.0 } else { 17.0 };
        let bright = if lit { BONE } else { faint(SOFT, 0.75) };
        k.words(end + vec2(14.0, 0.0), LEFT, l.name(), italic(size), bright);
    }
    if order.len() == 1 {
        k.words(pos2(r.left(), r.top() + 58.0), LEFT, tr("It stands at the beginning of its line."), text(18.0), SOFT);
    }
}
/// The nearest ancestor that is shown.
fn nearest(tree: &Tree, n: usize, all: &[usize]) -> Option<usize> {
    let mut p = tree.real_parent(n);
    while let Some(q) = p {
        if all.contains(&q) {
            return Some(q);
        }
        p = tree.real_parent(q);
    }
    None
}
