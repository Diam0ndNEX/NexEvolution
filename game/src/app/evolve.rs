//! The page of the field book about evolution itself: which genes help right now and why, whether life gets better,
//! and a race of today's cells against their first ancestor.
use super::*;
use crate::lang::tenths;
use crate::pick::Why;
use crate::tale;
use crate::race::{first, share, Race, LONG, ROUNDS};
use crate::ui::{bold, faint, icons, jost, text, BONE, KINDS, GOOD, LEFT, MID, RIGHT, SOFT, TROUBLE};
use egui::{pos2, vec2, Align, Rect};

pub(super) const NAMES: [&str; 4] = ["Plants", "Grazers", "Hunters", "Simple cells"];
/// How the ways to die change with a gene that helps, and with one that harms, in the order of `S_PICK`.
fn words(w: &Why) -> &'static str {
    let good = w.gain > 0.0;
    match (w.end, good) {
        (1, true) => tr("Fewer of them get eaten"),
        (1, false) => tr("More of them get eaten"),
        (2, true) => tr("Fewer of them starve"),
        (2, false) => tr("More of them starve"),
        (3, true) => tr("Fewer of them get old without a child"),
        (3, false) => tr("More of them get old without a child"),
        (4, true) => tr("Fewer of them fall to viruses"),
        (4, false) => tr("More of them fall to viruses"),
        (5, true) => tr("Fewer of them are poisoned"),
        (5, false) => tr("More of them are poisoned"),
        (6, true) => tr("Heat, cold, salt and pressure kill fewer of them"),
        (6, false) => tr("Heat, cold, salt and pressure kill more of them"),
        (_, true) => tr("They live more safely"),
        _ => tr("They live in more danger"),
    }
}
/// What a gene is called, unless nobody can feel it.
fn name(w: &Why) -> Option<&'static str> {
    (!matches!(w.gene, 25 | 27 | 31..=43 | 58 | 83 | 112)).then(|| change::name_of(w.gene)).flatten()
}
/// One line on why a species does better than its ancestor.
pub(super) fn edge(tale: &tale::Tale, was: &crate::species::Genes, now: &crate::species::Genes) -> Option<String> {
    let (w, more) = tale.pick.edge(was, now)?;
    let gene = tr(name(&w)?);
    // The phrase is about those with more of it.
    let helps = Why { gain: w.gain.abs(), ..w };
    Some(format!("{} {}.", if more { fill("It has more of this than its ancestor: {}.", &[&gene]) } else { fill("It has less of this than its ancestor: {}.", &[&gene]) }, words(&helps)))
}

impl App {
    /// Lets a race that was started go on, a little with every picture.
    pub(super) fn go_racing(&mut self) {
        let (Some(g), Some(r)) = (self.gfx.as_ref(), self.menus.race.as_mut()) else { return };
        if self.live.is_none() {
            self.menus.race = None;
        } else if !r.over() {
            r.run(&g.device, &g.queue, &g.life, 6);
        }
    }

    /// The most common living species of a kind.
    fn best_of(&self, kind: usize) -> Option<usize> {
        let tree = &self.live.as_ref()?.world.tree;
        (0..tree.lines.len()).filter(|n| tree.lines[*n].alive() && tree.lines[*n].now > 0 && tree.lines[*n].genes.kind as usize % 4 == kind).max_by_key(|n| tree.lines[*n].now)
    }

    pub(super) fn progress(&mut self, k: &mut Kit) {
        let kind = self.menus.book.kind;
        let mut x = 94.0;
        for (n, t) in NAMES.into_iter().enumerate() {
            let a = k.pill(("evolving", n), pos2(x, 112.0), tr(t), 19.0, n == kind);
            x = a.rect.right() + 7.0;
            if a.clicked() {
                self.menus.book.kind = n;
            }
        }
        let best = self.best_of(kind);
        let live = self.live.as_mut().unwrap();
        live.census.wish = best.map_or(crate::tree::NONE, |n| live.world.tree.lines[n].slot);
        let (left, right) = (100.0, k.size.x - 60.0);
        let half = ((right - left - 70.0) * 0.5).min(760.0);
        let bottom = k.size.y - 34.0;

        // What helps now.
        k.words(pos2(left, 186.0), LEFT, tr("What helps them right now"), jost(26.0), BONE);
        let mut y = k.lines(pos2(left, 206.0), half, tr("Each cell that divides or dies is counted with its genes. A gene that dividers have more of than the dead spreads."), text(17.0), SOFT, Align::Min).bottom() + 26.0;
        let tale = &live.world.tale;
        let mut each: Vec<(Why, &str)> = tale.pick.why(kind).into_iter().filter_map(|w| Some((w, name(&w)?))).collect();
        each.sort_by(|a, b| b.0.gain.total_cmp(&a.0.gain));
        // Genes that a whole species shares rise and fall together, and nobody can tell which of them does it. They get one line.
        let mut all: Vec<(Why, Vec<&str>)> = Vec::new();
        for (w, gene) in each {
            match all.last_mut().filter(|a| (a.0.gain - w.gain).abs() < 0.012 && a.0.end == w.end && (a.0.gain > 0.0) == (w.gain > 0.0)) {
                Some(a) => a.1.push(tr(gene)),
                None => all.push((w, vec![tr(gene)])),
            }
        }
        all.sort_by(|a, b| b.0.gain.abs().total_cmp(&a.0.gain.abs()));
        if all.is_empty() {
            let t = if tale.pick.lives(kind) < 400.0 { tr("Too few of them have lived and died so far. Give the world a little time.") } else { tr("Nothing stands out. Those that divide are just like those that die, so it is mostly luck now.") };
            k.lines(pos2(left, y), half, t, text(19.0), BONE, Align::Min);
        }
        let rows = (((bottom - y) / 52.0) as usize).min(12);
        // The best and the worst both have a place.
        let harm = all.iter().filter(|a| a.0.gain < 0.0).count().min(rows / 3);
        let mut shown: Vec<_> = all.iter().filter(|a| a.0.gain > 0.0).take(rows - harm).collect();
        shown.sort_by(|a, b| b.0.gain.total_cmp(&a.0.gain));
        let mut bad: Vec<_> = all.iter().filter(|a| a.0.gain < 0.0).take(rows - shown.len()).collect();
        bad.sort_by(|a, b| b.0.gain.total_cmp(&a.0.gain));
        let most = shown.iter().chain(&bad).map(|a| a.0.gain.abs()).fold(0.2, f32::max);
        for (w, genes) in shown.into_iter().chain(bad) {
            let good = w.gain > 0.0;
            let color = if good { GOOD } else { TROUBLE };
            let names = k.cut(&genes.join(", "), bold(19.0), half - 230.0);
            k.words(pos2(left, y), LEFT, names, bold(19.0), BONE);
            let about = if genes.len() > 1 { format!("{}. {}", words(w), tr("They come together, so it may be any of them")) } else { words(w).to_string() };
            k.fitted(pos2(left, y + 21.0), LEFT, &about, 16.0, half - 230.0, SOFT);
            let bar = Rect::from_min_max(pos2(left + half - 210.0, y + 4.0), pos2(left + half - 78.0, y + 12.0));
            k.ui.painter().rect_filled(bar, 4.0, faint(BONE, 0.12));
            k.ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2((bar.width() * w.gain.abs() / most).clamp(4.0, bar.width()), 8.0)), 4.0, color);
            k.words(pos2(left + half, y + 8.0), RIGHT, format!("{}{}", if good { "+" } else { "−" }, super::cell::percent(w.gain.abs())), bold(19.0), color);
            y += 52.0;
        }

        // Does life get better?
        let at = left + half + 70.0;
        let wide = right - at;
        k.words(pos2(at, 186.0), LEFT, tr("Do they get better?"), jost(26.0), BONE);
        let keys = [(["grow.time.0", "grow.time.1", "grow.time.2", "grow.time.3"][kind], tr("Time until they divide")), (["grow.cost.0", "grow.cost.1", "grow.cost.2", "grow.cost.3"][kind], tr("Energy for a new cell"))];
        let each = (wide - 40.0) / 2.0;
        for (n, (key, t)) in keys.into_iter().enumerate() {
            let x = at + n as f32 * (each + 40.0);
            k.words(pos2(x, 222.0), LEFT, t, text(17.0), SOFT);
            let line: Vec<f32> = tale.ledger.whole.of(key).into_iter().map(|p| p.1 as f32).collect();
            if line.len() < 3 {
                k.lines(pos2(x, 240.0), each, tr("Give the world a little time, and the first lines appear here."), text(16.0), SOFT, Align::Min);
                continue;
            }
            k.graph(Rect::from_min_size(pos2(x, 278.0), vec2(each, 62.0)), &line, KINDS[kind]);
            // Single values jump around, so a few of them stand for the beginning and for today.
            let few = (line.len() / 5).clamp(1, 12);
            let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
            let (was, is) = (mean(&line[..few]), mean(&line[line.len() - few..]));
            let show = |v: f32| if n == 0 { clock(v as f64) } else { tenths(v) };
            let r = k.words(pos2(x, 252.0), LEFT, show(is), bold(24.0), BONE);
            let step = is / was.max(1e-6) - 1.0;
            let t = if step.abs() < 0.03 { tr("as in the beginning").to_string() } else if step < 0.0 { fill("{} less than in the beginning", &[&super::cell::percent(-step)]) } else { fill("{} more than in the beginning", &[&super::cell::percent(step)]) };
            k.fitted(pos2(r.right() + 12.0, 254.0), LEFT, &t, 16.0, each - r.width() - 12.0, if step < -0.03 { GOOD } else { SOFT });
        }

        // The race.
        let top = 392.0;
        k.words(pos2(at, top), LEFT, tr("Race against the first cells"), jost(26.0), BONE);
        let y = k.lines(pos2(at, top + 20.0), wide, tr("Today's cells and their first ancestor share a small new sea. If evolution made them better, they take it over. Three rounds, because one could be luck."), text(17.0), SOFT, Align::Min).bottom() + 16.0;
        let r = self.menus.race.as_ref().filter(|r| r.kind == kind);
        let low = bottom - 58.0;
        if let Some(r) = r {
            let gap = 22.0;
            let each = (wide - gap * (ROUNDS - 1) as f32) / ROUNDS as f32;
            let area = |n: usize| Rect::from_min_max(pos2(at + n as f32 * (each + gap), y + 34.0), pos2(at + n as f32 * (each + gap) + each, (low - 96.0).max(y + 90.0)));
            k.dot(pos2(at + 6.0, y + 8.0), 5.0, KINDS[kind]);
            let a = k.words(pos2(at + 18.0, y + 8.0), LEFT, fill("{}, today", &[&r.names[1]]), text(17.0), BONE);
            k.dot(pos2(a.right() + 28.0, y + 8.0), 5.0, SOFT);
            k.words(pos2(a.right() + 40.0, y + 8.0), LEFT, fill("{}, the first of them", &[&r.names[0]]), text(17.0), BONE);
            let shares = r.shares();
            for n in 0..ROUNDS {
                let a = area(n);
                k.ui.painter().rect_filled(a, 10.0, faint(BONE, 0.05));
                k.line(vec![pos2(a.left(), a.center().y), pos2(a.right(), a.center().y)], 1.0, faint(BONE, 0.2));
                if let Some(round) = r.rounds.get(n).filter(|r| r.len() > 1) {
                    let points: Vec<_> = round.iter().filter_map(|l| Some(pos2(a.left() + a.width() * (l.0 / LONG).min(1.0) as f32, a.bottom() - a.height() * share(round[0].1, l.1)?))).collect();
                    k.line(points, 2.5, KINDS[kind]);
                }
                let t = match shares.get(n) {
                    Some(Some(s)) => fill("{} for today's cells", &[&super::cell::percent(*s)]),
                    Some(None) => tr("Both died out").into(),
                    None if r.rounds.len() == n + 1 => tr("On its way").into(),
                    None => String::new(),
                };
                k.fitted(pos2(a.center().x, a.bottom() + 16.0), MID, &t, 17.0, each, BONE);
            }
            if r.over() {
                let all: Vec<f32> = shares.into_iter().flatten().collect();
                let mean = all.iter().sum::<f32>() / all.len().max(1) as f32;
                let wins = all.iter().filter(|s| **s > 0.5).count();
                let (t, color) = match (wins, mean) {
                    _ if all.is_empty() => (tr("Neither could live in the small sea, so this says nothing."), SOFT),
                    (ROUNDS, m) if m > 0.6 => (tr("Clearly better: today's cells won every round."), GOOD),
                    (_, m) if m > 0.55 => (tr("Somewhat better, but not in every round."), GOOD),
                    (_, m) if m > 0.45 => (tr("About equal. So far evolution changed them, but made them no better."), BONE),
                    _ => (tr("Worse in a young sea. They are made for the world they live in now, not for this one."), TROUBLE),
                };
                k.lines(pos2(at, area(0).bottom() + 36.0), wide, t, bold(20.0), color, Align::Min);
            } else {
                k.meter(Rect::from_min_size(pos2(at, area(0).bottom() + 46.0), vec2(wide, 6.0)), r.done(), KINDS[kind]);
            }
        }
        // Before a race, there is room for what evolution has done to the largest species.
        if let (None, Some(n)) = (r, best) {
            let live = self.live.as_ref().unwrap();
            let tree = &live.world.tree;
            let (root, _) = first(tree, n, &live.world.recipe);
            let mut spot = super::facts::Spot { x: at, wide: wide.min(560.0), y: y + 14.0 };
            if root != n {
                k.words(pos2(at, spot.y), LEFT, fill("From {} to {}, today's most common", &[&tree.lines[root].name(), &tree.lines[n].name()]), text(19.0), BONE);
                spot.y += 14.0;
                spot.changed(k, &tree.lines[root].genes, &tree.lines[n].genes);
            } else {
                k.words(pos2(at, spot.y), LEFT, fill("{} is the most common, and it is still one of the first species.", &[&tree.lines[n].name()]), text(19.0), BONE);
                spot.y += 24.0;
                spot.abilities(k, tree, &tree.lines[n].genes, KINDS[kind]);
            }
        }
        let busy = self.menus.race.as_ref().is_some_and(|r| !r.over());
        let found = self.live.as_ref().and_then(|l| l.look.as_ref().filter(|m| m.wish == l.census.wish)?.pick(crate::census::Pick::Wish).copied());
        let ready = !busy && best.is_some() && found.is_some();
        if k.button("race", Rect::from_min_size(pos2(at, low), vec2(270.0, 48.0)), Some(icons::FLAG), if busy { tr("The race is on") } else if r.is_some() { tr("Race again") } else { tr("Start the race") }, ready).clicked() && ready {
            let (g, live, line) = (self.gfx.as_ref().unwrap(), self.live.as_ref().unwrap(), best.unwrap());
            let tree = &live.world.tree;
            if let Some(today) = live.world.runner(&g.device, &g.queue, found.unwrap().slot).filter(|r| r.genes.kind as usize % 4 == kind) {
                let (root, old) = first(tree, line, &live.world.recipe);
                let names = [tree.lines[root].name().to_string(), tree.lines[line].name().to_string()];
                self.menus.race = Some(Race::new(names, [old, today], live.world.recipe));
            }
        }
        if best.is_none() {
            k.words(pos2(at + 290.0, low + 24.0), LEFT, tr("Nobody of this kind is alive."), text(17.0), SOFT);
        }
    }
}
