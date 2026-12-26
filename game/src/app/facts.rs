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
}
