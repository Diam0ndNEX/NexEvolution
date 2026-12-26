//! What is known about a species or a cell, in blocks for narrow panels. Each draws itself below `y` and returns where it ends.
use super::book::{cause, changes, whole_percent, SOURCE_COLORS};
use crate::groups::SOURCES;
use crate::lang::{thousands, tr};
use crate::tale::{self, Folk, Tale};
use crate::tree::Tree;
use crate::ui::{bold, faint, jost, text, Kit, BONE, KINDS, LEFT, RIGHT, SOFT};
use egui::{pos2, vec2, Rect};

/// A place in a panel: its left side, how wide it is, and how far down the next thing goes.
#[derive(Clone, Copy)]
pub struct Spot {
    pub x: f32,
    pub wide: f32,
    pub y: f32,
}
impl Spot {
    fn end(&self) -> f32 {
        self.x + self.wide
    }
    pub fn title(&mut self, k: &mut Kit, t: &str) {
        self.y += 20.0;
        k.plain(pos2(self.x, self.y), LEFT, t, jost(22.0), BONE);
        self.y += 30.0;
    }
    /// A name on the left, and what it is on the right.
    pub fn row(&mut self, k: &mut Kit, name: &str, value: String) {
        let left = k.plain(pos2(self.end(), self.y), RIGHT, value, text(18.0), BONE).left();
        k.fitted(pos2(self.x, self.y), LEFT, name, 18.0, left - self.x - 12.0, SOFT);
        self.y += 28.0;
    }
    /// The same with a bar between them.
    fn share(&mut self, k: &mut Kit, name: &str, share: f32, color: egui::Color32) {
        k.dot(pos2(self.x + 6.0, self.y), 5.0, color);
        k.fitted(pos2(self.x + 20.0, self.y), LEFT, name, 17.0, self.wide * 0.5, SOFT);
        k.meter(Rect::from_min_size(pos2(self.x + self.wide * 0.6, self.y - 3.0), vec2(self.wide * 0.24, 6.0)), share, color);
        k.plain(pos2(self.end(), self.y), RIGHT, whole_percent(share), bold(17.0), BONE);
        self.y += 25.0;
    }

    /// How many there were, from the first ones to now.
    pub fn numbers(&mut self, k: &mut Kit, folk: &Folk, now: u32, kind: usize) {
        let mut values: Vec<f32> = folk.samples.iter().map(|s| s.count as f32).collect();
        values.push(now as f32);
        if values.len() < 3 {
            return;
        }
        self.title(k, tr("How many there were"));
        let r = Rect::from_min_size(pos2(self.x, self.y - 10.0), vec2(self.wide, 70.0));
        k.plate(r, 10.0);
        k.graph(r.shrink(6.0), &values, KINDS[kind]);
        self.y += 74.0;
    }
    pub fn diet(&mut self, k: &mut Kit, title: &str, diet: &[f32]) {
        let sum: f32 = diet.iter().sum();
        if sum <= 0.0 {
            return;
        }
        self.title(k, title);
        let mut all: Vec<(usize, f32)> = diet.iter().map(|d| d / sum).enumerate().filter(|d| d.1 >= 0.03).collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (source, share) in all.into_iter().take(5) {
            self.share(k, tr(SOURCES[source]), share, SOURCE_COLORS[source]);
        }
    }
    /// Whom it eats, or who eats it. Returns whom the player clicked.
    pub fn meals(&mut self, k: &mut Kit, tree: &Tree, tale: &Tale, line: usize, prey: bool) -> Option<usize> {
        let list: Vec<(usize, f32)> = tale.table(line as u32, prey).into_iter().map(|(o, share)| (o as usize, share)).filter(|o| o.0 < tree.lines.len()).take(4).collect();
        if list.is_empty() {
            return None;
        }
        self.title(k, if prey { tr("Eats") } else { tr("Eaten by") });
        let mut go = None;
        for (o, share) in list {
            let l = &tree.lines[o];
            if k.press(("fact", prey, o), Rect::from_min_size(pos2(self.x, self.y - 12.0), vec2(self.wide, 25.0))).clicked() {
                go = Some(o);
            }
            self.share(k, l.name(), share, KINDS[l.genes.kind as usize % 4]);
        }
        go
    }
    pub fn deaths(&mut self, k: &mut Kit, folk: &Folk) {
        let sum = folk.deaths();
        if sum == 0 {
            return;
        }
        self.title(k, tr("How its cells die"));
        let mut all: Vec<(usize, u32)> = folk.fates.iter().copied().enumerate().filter(|f| tale::deadly(f.0) && f.1 > 0).collect();
        all.sort_by_key(|f| std::cmp::Reverse(f.1));
        for (c, count) in all.into_iter().take(5) {
            self.share(k, cause(c), count as f32 / sum as f32, faint(BONE, 0.7));
        }
    }
    /// What is different about it since its ancestor.
    pub fn changed(&mut self, k: &mut Kit, was: &crate::species::Genes, now: &crate::species::Genes) {
        let list = changes(was, now);
        if list.is_empty() {
            return;
        }
        self.title(k, tr("Changed since its ancestor"));
        for (what, from, to) in list {
            self.row(k, what, format!("{from}  \u{203a}  {to}"));
        }
    }
    /// What a species counted in its whole time, and how its cells are now.
    pub fn sums(&mut self, k: &mut Kit, folk: &Folk, peak: u32) {
        self.title(k, tr("In numbers"));
        self.row(k, tr("Most at once"), thousands(peak));
        self.row(k, tr("Born"), thousands(folk.fates[tale::BORN]));
        if let Some(s) = folk.samples.last() {
            self.row(k, tr("Generation"), thousands(s.traits[7] as u32));
            self.row(k, tr("Top speed"), crate::lang::tenths(s.traits[1]));
            let deep = if s.traits[3] < 0.2 {
                tr("Near the surface")
            } else if s.traits[3] < 0.55 {
                tr("In the middle water")
            } else {
                tr("In the deep")
            };
            self.row(k, tr("Where it lives"), deep.into());
        }
    }

    /// Words over the whole width, and a little space below them.
    pub fn words(&mut self, k: &mut Kit, t: impl Into<String>) {
        self.y = k.lines(pos2(self.x, self.y - 12.0), self.wide, t, text(17.0), SOFT, egui::Align::Min).bottom() + 16.0;
    }
    /// How a cell does in what counts, and among how many of all cells it is the better one. It needs the living species.
    pub fn abilities(&mut self, k: &mut Kit, tree: &Tree, genes: &crate::species::Genes, color: egui::Color32) {
        self.title(k, tr("What it can do"));
        let mine = crate::body::points(genes);
        let others: Vec<([f32; 6], u32)> = tree.lines.iter().filter(|l| l.now > 0).map(|l| (crate::body::points(&l.genes), l.now)).collect();
        let sum = others.iter().map(|o| o.1).sum::<u32>().max(1) as f32;
        for (n, name) in super::change::POINTS.into_iter().map(tr).enumerate() {
            k.fitted(pos2(self.x, self.y), LEFT, name, 18.0, self.wide * 0.3, BONE);
            let r = Rect::from_min_size(pos2(self.x + self.wide * 0.32, self.y - 3.5), vec2(self.wide * 0.4, 7.0));
            k.meter(r, mine[n] / 100.0, color);
            // Where the average of all living cells stands.
            let mean = others.iter().map(|o| o.0[n] * o.1 as f32).sum::<f32>() / sum;
            let x = r.left() + r.width() * (mean / 100.0).clamp(0.0, 1.0);
            k.line(vec![pos2(x, self.y - 9.0), pos2(x, self.y + 9.0)], 2.0, BONE);
            let below = others.iter().filter(|o| o.0[n] < mine[n] - 0.5).map(|o| o.1).sum::<u32>() as f32 / sum;
            let t = crate::lang::fill("more than {}", &[&whole_percent(below)]);
            k.fitted(pos2(self.end(), self.y), RIGHT, &t, 16.0, self.wide * 0.25, SOFT);
            self.y += 28.0;
        }
        self.y += 4.0;
        self.words(k, tr("The line marks the average of all living cells. On the right is how many of them have less."));
    }
    /// What all life together lives from.
    pub fn all_food(&mut self, k: &mut Kit, tree: &Tree, tale: &Tale) {
        let mut sum = [0.0; 8];
        for (l, f) in tree.lines.iter().zip(&tale.folks).filter(|l| l.0.now > 0) {
            sum.iter_mut().zip(&f.diet).for_each(|(s, d)| *s += d * l.now as f32);
        }
        self.diet(k, tr("What all of them together live from"), &sum);
    }
    /// Which ways of life eat which others lately.
    pub fn food_chain(&mut self, k: &mut Kit, tree: &Tree, tale: &Tale) {
        let mut all: Vec<((usize, usize), f32)> = Vec::new();
        for (p, w) in &tale.web {
            let (a, b) = tale::unpair(*p);
            if (a.max(b) as usize) >= tree.lines.len() {
                continue;
            }
            let pair = (tale.group(tree, a as usize) as usize, tale.group(tree, b as usize) as usize);
            match all.iter_mut().find(|o| o.0 == pair) {
                Some(o) => o.1 += w[1],
                None => all.push((pair, w[1])),
            }
        }
        let sum: f32 = all.iter().map(|a| a.1).sum();
        if sum <= 0.0 {
            return;
        }
        all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        self.title(k, tr("Who eats whom lately"));
        for ((a, b), meals) in all.into_iter().filter(|a| a.1 / sum >= 0.01).take(7) {
            let name = |n: usize| tr(crate::groups::Group::ALL[n].name());
            self.row(k, &format!("{}  \u{203a}  {}", name(a), name(b)), whole_percent(meals / sum));
        }
    }
    /// How all cells of this world died, from its first day on.
    pub fn all_deaths(&mut self, k: &mut Kit, tale: &Tale) {
        let mut all: Vec<(usize, u64)> = tale.fates.iter().copied().enumerate().filter(|f| tale::deadly(f.0) && f.1 > 0).collect();
        let sum: u64 = all.iter().map(|a| a.1).sum();
        if sum == 0 {
            return;
        }
        self.title(k, tr("How cells die here"));
        all.sort_by_key(|f| std::cmp::Reverse(f.1));
        for (c, count) in all.into_iter().take(6) {
            self.share(k, cause(c), count as f32 / sum as f32, faint(BONE, 0.7));
        }
    }
}
