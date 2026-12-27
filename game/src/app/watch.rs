//! What happens in a world: the news, short notes, what the player missed, and the family tree.
use super::*;
use crate::lang::thousands;
use crate::ui::{bold, faint, italic, jost, text, BONE, KINDS, LEFT, MID, RIGHT, SOFT, TROUBLE};
use egui::{pos2, vec2, Rect, Stroke};

/// Which events are told as they happen.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Alerts {
    #[default]
    Important,
    All,
    Off,
}

/// Something that just happened in the world.
pub struct News {
    pub at: Instant,
    pub species: String,
    /// Its place in the tree of life, if it is about one species.
    pub line: Option<usize>,
    /// Where it happened, from 0 to 1 across and down, if it has a place.
    pub place: Option<[f32; 2]>,
    pub text: String,
    pub color: Color32,
}
/// Seconds that news stay on the screen.
pub(super) const NEWS: f32 = 14.0;

pub fn kind_name(k: usize) -> &'static str {
    [tr("Plants"), tr("Grazers"), tr("Hunters"), tr("Simple cells")][k % 4]
}

/// Heat maps, in the order that sea.wgsl and draw.wgsl know them.
pub const MAPS: [&str; 30] = [
    "No map", "Food", "Oxygen", "Light", "Warmth", "Ammonium", "Plants", "Grazers", "Hunters", "Carbon dioxide", "Iron", "Sulfide", "Viruses", "Currents", "Wind", "Salt", "Sourness", "Phosphate", "Nitrate", "Methane", "Rust", "Chalk",
    "Acids and alcohol", "Harsh light", "Scraps", "Potassium", "Silica", "Alarm smell", "Pressure", "Hydrogen",
];
/// The same maps in the groups of the menu.
pub(crate) const MAP_GROUPS: [(&str, &[usize]); 4] = [("Life", &[6, 7, 8, 12, 27, 1, 24]), ("Sea and air", &[13, 14, 4, 3, 23, 28, 15, 16]), ("Gases", &[2, 9, 19, 29, 11]), ("Salts and metals", &[5, 18, 17, 25, 10, 20, 21, 26, 22])];
/// What each of them means for cells.
pub(crate) const MAP_NOTES: [&str; 30] = [
    "",
    "Sugar and scraps, which many cells live on",
    "Needed for breathing. It poisons a few old kinds of cells",
    "Feeds plants. Red is lost first, blue reaches deepest",
    "Every kind of cell is made for some warmth",
    "Makes plants grow and feeds a few microbes. Very much of it is poison",
    "The smell of plants",
    "The smell of grazers",
    "The smell of hunters",
    "Plants build sugar from it. Very much of it makes the water sour",
    "Plants need a little, and a few microbes live on it. With oxygen it rusts",
    "Food for cells at vents, bad for the breath of others",
    "They make cells ill and burst them",
    "They carry food, gases and cells along",
    "It blows above the sea and drags the upper water along. Where it parts, food comes up",
    "Draws water out of cells that aren't made for it",
    "Eats chalk shells, costs energy and can kill. Chalk weakens it",
    "Every cell needs it for its DNA",
    "Feeds plants like ammonium, but they need energy to use it. Some breathe it",
    "Food for a few microbes. In the air it keeps the world warm",
    "Shields from harsh light, but clogs the filters of those who filter food",
    "What dead shells leave. It weakens sour water",
    "Left over by those who live without oxygen. Food for others, harmful in masses",
    "Breaks DNA and burns the skin. Oxygen in the air, rust and walls keep it out",
    "What the dead leave behind. It sinks and feeds the deep",
    "Cells swap it for salt to stay under tension",
    "What glass is made of. Only cells with glass walls take it in",
    "Whoever is attacked can warn its kin with it. It fades quickly",
    "The weight of the water above. In the deep it squeezes cells that aren't made for it",
    "Comes from vents, foul mud and cells that live without oxygen. Methane makers and some bacteria live from it",
];
/// From little to much, as they look on the screen. See `heat_color` in draw.wgsl.
pub(super) const HEAT: [Color32; 5] = [Color32::from_rgb(12, 14, 38), Color32::from_rgb(58, 28, 92), Color32::from_rgb(142, 46, 88), Color32::from_rgb(206, 112, 38), Color32::from_rgb(222, 202, 106)];

impl App {
    /// Collects what happened since the last look.
    pub(super) fn gather_news(&mut self) {
        let Some(live) = &self.live else { return };
        let tree = &live.world.tree;
        let first = |n: u32| tree.lines.len() > n as usize && crate::types::became_complex(tree, n as usize) == Some(n as usize);
        let events = &tree.events;
        for e in events.iter().skip(self.menus.told) {
            if self.menus.alerts == Alerts::Off || self.menus.alerts == Alerts::Important && (e.what == tree::SPECIES_NEW && !first(e.species) || e.what == tree::VENT) {
                continue;
            }
            if e.nature() {
                let place = e.at().filter(|_| e.local());
                self.menus.news.push(News { at: Instant::now(), line: None, place, species: String::new(), text: super::nature::deed(e.what).into(), color: super::nature::deed_color(e.what) });
                continue;
            }
            let line = live.world.tree.lines.get(e.species as usize);
            let color = line.map_or(BONE, |l| KINDS[l.genes.kind as usize % 4]);
            let name = line.map_or(String::new(), |l| l.name().to_string());
            let (species, text, color) = match e.what {
                tree::SPECIES_GONE => (name, tr("died out"), color),
                // A nucleus is rare news, so it is told even when new species are not.
                tree::SPECIES_NEW if first(e.species) => (name, tr("is the first of its family with a nucleus"), color),
                tree::SPECIES_NEW => (name, tr("is a new species"), color),
                tree::JOINED => (String::new(), tr("A swallowed cell lived on inside its eater"), BONE),
                _ => (String::new(), tr("The last living cell died"), TROUBLE),
            };
            self.menus.news.push(News { at: Instant::now(), line: (!species.is_empty()).then_some(e.species as usize), place: None, species, text: text.to_string(), color });
        }
        self.menus.told = events.len();
        self.menus.news.retain(|n| n.at.elapsed().as_secs_f32() < NEWS);
        let more = self.menus.news.len().saturating_sub(4);
        self.menus.news.drain(..more);
    }

    pub(super) fn toggle_follow(&mut self) {
        self.follow = !self.follow && self.live.as_ref().is_some_and(|l| l.selected.is_some());
        if self.page == Page::Cell && self.follow {
            self.go(Page::World);
        }
    }

    /// Short notes at the top, over every screen.
    pub(super) fn notes(&mut self, k: &mut Kit) {
        // Nothing lights up a dark screen, and the film has no room for them.
        if self.menus.clean || self.page.hides() && self.menus.vigil.is_some() {
            return;
        }
        let Some((at, t, color)) = &self.menus.note else { return };
        let left = 5.0 - at.elapsed().as_secs_f32();
        if left <= 0.0 {
            self.menus.note = None;
            return;
        }
        let seen = k.opacity();
        k.ui.set_opacity(left.min(1.0));
        // The field book has its tabs up there, and the history an explanation.
        let y = match self.page {
            Page::Book => k.size.y - 48.0,
            // Below the small ads.
            Page::Paper => k.size.y - 20.0,
            Page::Past => 122.0,
            // Below the bar with the sky.
            Page::World | Page::Cell => 108.0,
            _ => 48.0,
        };
        k.note(pos2(k.size.x / 2.0, y), t, *color);
        k.ui.set_opacity(seen);
    }

    /// What the player missed.
    pub(super) fn away(&mut self, k: &mut Kit) {
        let Some(r) = &self.recap else { return };
        let whole = k.whole();
        let outside = k.press("outside away", whole).on_hover_cursor(egui::CursorIcon::Default);
        k.ui.painter().rect_filled(whole, 0.0, faint(INK, 0.9));
        let (mid, low) = (k.size.x / 2.0, (k.size.y - LEAST.y) / 2.0);
        k.words(pos2(mid, 118.0 + low), MID, tr("While you were away"), jost(56.0), BONE);
        k.words(pos2(mid, 172.0 + low), MID, fill("{} passed in the world, in {} of your time.", &[&clock(r.to - r.from), &clock(r.away)]), text(22.0), SOFT);
        let steps = |age: f64| age * STEPS_PER_SECOND;
        k.layers(Rect::from_min_size(pos2(0.0, 216.0 + low), vec2(k.size.x, 170.0)), &r.history, steps(r.from), steps(r.to), 0.9);
        let mut y = 436.0 + low;
        let columns = [mid + 20.0, mid + 140.0, mid + 260.0, mid + 380.0];
        for (x, t) in columns.into_iter().zip([tr("Before"), tr("Now"), tr("Lowest"), tr("Highest")]) {
            k.words(pos2(x, y), RIGHT, t, text(18.0), SOFT);
        }
        for n in (0..4).filter(|n| r.high[*n] > 0) {
            y += 34.0;
            k.dot(pos2(mid - 372.0, y), 6.0, KINDS[n]);
            k.words(pos2(mid - 354.0, y), LEFT, kind_name(n), text(21.0), BONE);
            for (x, v) in columns.into_iter().zip([r.before[n], r.after[n], r.low[n], r.high[n]]) {
                k.words(pos2(x, y), RIGHT, thousands(v), bold(21.0), BONE);
            }
        }
        y += 52.0;
        let [born, eaten, starved, old] = r.counts.map(thousands);
        k.words(pos2(mid, y), MID, fill("{} were born. {} were eaten, {} starved and {} died of old age.", &[&born, &eaten, &starved, &old]), text(20.0), BONE);
        y += 30.0;
        k.words(pos2(mid, y), MID, fill("New species: {}. Species that died out: {}.", &[&r.news[0], &r.news[1]]), text(20.0), BONE);
        y += 12.0;
        for (sad, t) in r.events.iter().take(4) {
            y += 25.0;
            k.words(pos2(mid, y), MID, t, text(18.0), if *sad { TROUBLE } else { SOFT });
        }
        let y = k.size.y - 72.0 - low * 0.5;
        let close = k.bar("keep watching", Rect::from_center_size(pos2(mid - 8.0 - 130.0, y), vec2(260.0, 62.0)), tr("Keep watching")).clicked();
        let past = k.quiet("rewind", pos2(mid + 40.0, y), LEFT, tr("Go back to a saved moment"), 21.0, SOFT).clicked();
        if close || past || outside.clicked() {
            self.recap = None;
        }
        if past {
            self.go(Page::Past);
        }
    }

    /// Every species as a line through time, branching off from the one it came from.
    pub(super) fn family_tree(&mut self, k: &mut Kit) {
        let Some(live) = &self.live else { return };
        const MOST: usize = 150;
        const ROW: f32 = 25.0;
        let whole = k.whole();
        k.solid.push(whole);
        k.ui.painter().rect_filled(whole, 0.0, faint(INK, 0.93));
        let tree = &live.world.tree;
        let mut chosen = None;
        let age = live.world.age().max(1.0);
        // The largest ones, if there are too many, together with everyone they came from.
        let mut show: Vec<usize> = (0..tree.lines.len()).filter(|n| tree.lines[*n].notable()).collect();
        let total = show.len();
        show.sort_by_key(|n| std::cmp::Reverse((tree.lines[*n].alive(), tree.lines[*n].peak)));
        show.truncate(MOST);
        let mut n = 0;
        while n < show.len() {
            if let Some(p) = tree.real_parent(show[n]).filter(|p| !show.contains(p)) {
                show.push(p);
            }
            n += 1;
        }
        show.sort_unstable();
        // Children go right below their parent, the youngest first, so that branches never cross.
        let mut rows: Vec<(usize, usize)> = Vec::new();
        let parents: Vec<Option<usize>> = show.iter().map(|n| tree.real_parent(*n)).collect();
        let mut open: Vec<(usize, usize)> = show.iter().zip(&parents).filter(|(_, p)| p.is_none()).map(|(n, _)| (*n, usize::MAX)).rev().collect();
        while let Some((n, above)) = open.pop() {
            let row = rows.len();
            rows.push((n, above));
            open.extend(show.iter().zip(&parents).filter(|(_, p)| **p == Some(n)).map(|(c, _)| (*c, row)));
        }
        let alive = tree.lines.iter().filter(|l| l.now > 0 && l.notable()).count();
        k.words(pos2(102.0, 112.0), LEFT, fill("{} species alive, {} in the whole story", &[&alive, &total]), text(20.0), SOFT);
        k.words(pos2(102.0, 138.0), LEFT, tr("Time runs from left to right. A line ends where its species died out, and the number is how many cells live now."), text(18.0), faint(SOFT, 0.8));
        let area = Rect::from_min_max(pos2(80.0, 172.0), pos2(k.size.x - 60.0, k.size.y - 24.0));
        let builder = egui::UiBuilder::new().max_rect(area);
        k.ui.scope_builder(builder, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(area.width() - 16.0, rows.len() as f32 * ROW + 6.0), egui::Sense::hover());
                let end = r.width() - 300.0;
                let x = |t: f64| r.left() + 24.0 + (t / age) as f32 * end;
                let y = |row: usize| r.top() + (row as f32 + 0.5) * ROW;
                for (row, (n, above)) in rows.iter().enumerate() {
                    let l = &tree.lines[*n];
                    let area = Rect::from_min_max(pos2(x(l.born), y(row) - ROW / 2.0), pos2(r.right(), y(row) + ROW / 2.0));
                    if !ui.is_rect_visible(area.expand2(vec2(0.0, if *above == usize::MAX { 0.0 } else { (row - above) as f32 * ROW }))) {
                        continue;
                    }
                    let a = ui.interact(area, egui::Id::unique(("line", *n)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                    if a.clicked() {
                        chosen = Some(*n);
                    }
                    let paint = ui.painter();
                    let color = KINDS[l.genes.kind as usize % 4];
                    let color = if l.alive() || a.hovered() { color } else { faint(color, 0.45) };
                    let until = if l.alive() { age } else { l.ended };
                    let thick = 1.0 + (l.peak as f32 + 1.0).log10() * 1.2;
                    if *above != usize::MAX {
                        paint.line_segment([pos2(x(l.born), y(*above)), pos2(x(l.born), y(row))], Stroke::new(1.2, faint(color, 0.7)));
                    }
                    let tip = pos2(x(until).max(x(l.born) + 2.0), y(row));
                    paint.line_segment([pos2(x(l.born), y(row)), tip], Stroke::new(thick, color));
                    if l.alive() {
                        paint.circle_filled(tip, thick * 0.5 + 2.5, color);
                    }
                    let name = paint.text(tip + vec2(13.0, 0.0), LEFT, l.name(), italic(17.0), if l.alive() { BONE } else { faint(SOFT, 0.7) });
                    if l.alive() {
                        paint.text(name.right_center() + vec2(9.0, 0.0), LEFT, thousands(l.now), bold(16.0), BONE);
                    }
                    a.on_hover_ui(|ui| {
                        ui.label(egui::RichText::new(l.name()).font(italic(22.0)));
                        ui.label(egui::RichText::new(tr(live.world.tale.group(&live.world.tree, *n).name())).color(KINDS[l.genes.kind as usize % 4]));
                        ui.label(fill("Appeared at {}", &[&clock(l.born)]));
                        if !l.alive() {
                            ui.label(fill("Died out at {}", &[&clock(l.ended)]));
                        }
                        ui.label(fill("At most {} cells at once", &[&thousands(l.peak)]));
                        let cysts = live.now.as_ref().map_or(0, |s| s.cysts_of(l));
                        if cysts > 0 {
                            ui.label(fill("{} in cysts", &[&thousands(cysts)]));
                        }
                        if let Some(e) = live.world.tale.folks.get(*n).and_then(|f| f.end.as_ref()) {
                            ui.set_max_width(380.0);
                            ui.label(super::book::why(tree, *n, e));
                        }
                    });
                }
            });
        });
        if k.back(tr("Family tree")) {
            self.go(Page::World);
        } else if let Some(n) = chosen {
            self.open_species(n);
        }
    }
}
