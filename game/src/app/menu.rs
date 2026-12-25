//! The main menu, new worlds, saved worlds and the settings.
use super::story::{Telling, HINTS};
use super::*;
use crate::drops::{paint, place, Look};
use crate::lang::{cells, german, thousands};
use crate::map::{Wish, ABOUT, AREAS};
use crate::share::{RATES, SIZES};
use crate::species::{Dice, ESSENTIAL, JOBS, ORGANELLES};
use crate::ui::palette::{palette, set_palette, Palette};
use crate::ui::{bold, faint, icons, jost, text, Fill, BONE, LEFT, MID, RIGHT, SOFT, TROUBLE};
use egui::{pos2, vec2, Align, Align2, Pos2, Rect};

/// Seconds until a new sea has grown over the old one.
const GROW: f32 = 1.3;

/// A new world that has not begun yet.
pub struct Draft {
    world: World,
    strip: Strip,
    /// The sea that was here before.
    old: Arc<Sea>,
    born: Instant,
    drawn: Option<Instant>,
    turn: f32,
}
impl Draft {
    pub fn draw(&mut self, g: &Gfx, enc: &mut wgpu::CommandEncoder) {
        if self.drawn.is_none_or(|t| t.elapsed().as_secs_f32() > 0.1) {
            self.drawn = Some(Instant::now());
            self.strip.draw(&g.queue, enc, &g.drops, &g.view, &self.world);
        }
    }
}

/// The menu word, the page it leads to, and the part of the cell it lights up.
type Item = (&'static str, Option<Page>, u32);

impl App {
    pub(super) fn main_menu(&mut self, k: &mut Kit, event_loop: &ActiveEventLoop) {
        let low = (k.size.y - LEAST.y) / 2.0;
        k.shade(Rect::from_min_size(Pos2::ZERO, vec2(900.0, k.size.y)), [0.8, 0.0, 0.0, 0.8]);
        k.wordmark(pos2(92.0, 92.0 + low * 0.6), 118.0);
        // The world that goes on where the player left it.
        let running = self.live.as_ref().and_then(|l| Some((l.folder.clone()?, l.world.age(), l.now.as_ref().map_or(0, |n| n.alive))));
        let last = running.or_else(|| self.worlds.first().and_then(|w| w.moments.last().map(|m| (w.folder.clone(), m.age, m.alive))));
        let newest = self.worlds.first().and_then(|w| w.moments.last()).map(|m| m.path.clone());
        let sea = match &self.live {
            Some(l) => Some(l.strip.sea.clone()),
            None => newest.and_then(|m| self.sea_of(&m, &mut false)),
        };
        let mut items: Vec<Item> = Vec::new();
        if self.worlds.is_empty() {
            self.newer_worlds(k);
        }
        if last.is_some() {
            items.push((tr("Continue"), None, 9));
        }
        items.push((tr("New world"), Some(Page::New), 6));
        if !self.worlds.is_empty() {
            items.push((tr("Your worlds"), Some(Page::Worlds), 8));
        }
        items.push((tr("Challenges"), Some(Page::Challenges), 0));
        items.push((tr("Settings"), Some(Page::Settings), 12));
        items.push((tr("Quit"), None, u32::MAX));
        self.menus.item = self.menus.item.min(items.len() - 1);
        if let Some(s) = &mut self.menus.stage {
            s.rest();
            s.hear();
        }
        let mut pressed = None;
        let mut y = 318.0 + low;
        for (i, (word, page, part)) in items.iter().enumerate() {
            let size = if i == 0 { 54.0 } else { 40.0 };
            let first = i == 0 && last.is_some();
            let word = *word;
            let wide = k.wide(word, jost(size));
            let r = Rect::from_min_size(pos2(80.0, y - 6.0), vec2((wide + 60.0).max(if first { 360.0 } else { 0.0 }), size * 1.25 + if first { 42.0 } else { 12.0 }));
            let a = k.press(("item", i), r);
            if a.hovered() || a.has_focus() {
                self.menus.item = i;
            }
            let hot = k.ui.ctx().animate_bool_with_time(a.id.with("hot"), self.menus.item == i, 0.2);
            let x = 96.0 + 12.0 * hot;
            let line = y + size * 0.6;
            let color = faint(BONE, 0.86 + 0.14 * hot);
            k.words(pos2(x, line), LEFT, word, jost(size), color);
            if let (true, Some((folder, age, alive))) = (first, &last) {
                k.words(pos2(x + 50.0, y + 84.0), LEFT, format!("{}, {}, {}", save::name(folder), clock(*age), cells(*alive)), text(18.0), SOFT);
                if let Some(s) = &sea {
                    k.add(paint(s, s, pos2(x + 18.0, y + 84.0), 21.0, Look { turn: 0.0, time: k.time, alpha: k.opacity(), life: if *alive > 0 { 1.0 } else { 0.0 }, change: 1.0 }));
                }
            }
            // A line from the word to the living part.
            let to = self.menus.stage.as_ref().and_then(|s| if *part == u32::MAX { Some((s.tail(), 20.0)) } else { s.part(*part, pos2(500.0, line)).map(|(p, r)| (p, r + 14.0)) });
            if let Some((to, r)) = to {
                let from = 96.0 + wide + 34.0;
                let bend = (from + ((to.x - from) * 0.28).max(40.0)).min(to.x - r - 30.0);
                let knee = pos2(bend, line);
                let color = faint(BONE, 0.34 + 0.66 * hot);
                k.line(vec![pos2(from, line), knee, to + (knee - to).normalized() * r], 1.4 + 0.8 * hot, color);
                k.ring(to, r, 1.4 + 1.2 * hot, color);
            }
            if a.clicked() {
                pressed = Some((i, *page));
            }
            y += if first { 132.0 } else if i == 0 { 104.0 } else { 74.0 };
        }
        let mut x = 80.0;
        for (de, name) in [(false, "English"), (true, "Deutsch")] {
            let a = k.pill(("language", de), pos2(x, k.size.y - 92.0), name, 19.0, german() == de);
            x = a.rect.right() + 8.0;
            if a.clicked() {
                self.speak(de);
            }
        }
        if let Some(t) = &self.trouble {
            k.lines(pos2(80.0, k.size.y - 150.0), 700.0, t, text(19.0), TROUBLE, Align::Min);
        }
        match pressed {
            Some((_, Some(page))) => self.go(page),
            Some((0, None)) if last.is_some() => {
                if self.live.is_some() {
                    self.go(Page::World);
                } else if let Some(p) = self.worlds.first().and_then(|w| w.moments.last()).map(|m| m.path.clone()) {
                    self.travel(&p);
                }
            }
            Some(_) => event_loop.exit(),
            None => {}
        }
    }

    pub(super) fn speak(&mut self, de: bool) {
        set_german(de);
        let _ = std::fs::create_dir_all(&self.home).and_then(|_| std::fs::write(self.home.join("language.txt"), if de { "de" } else { "en" }));
    }

    /// Makes a new sea from the player's wishes. The one before stays until the new one has grown over it.
    pub(super) fn draft(&mut self, turn: Option<f32>) {
        self.menus.trial = None;
        self.draft_of(self.recipe(), turn);
    }
    pub(super) fn draft_of(&mut self, recipe: Recipe, turn: Option<f32>) {
        let before = self.menus.draft.take();
        let g = self.gfx.as_ref().unwrap();
        let world = World::new(&g.device, &g.queue, &g.life, recipe);
        let strip = Strip::new(&g.device, &g.drops, &g.view, &world);
        let turn = turn.unwrap_or_else(|| before.as_ref().map_or(0.0, |b| b.turn));
        self.menus.draft = Some(Draft { world, strip, old: before.map_or_else(|| g.plain.clone(), |b| b.strip.sea), born: Instant::now(), drawn: None, turn });
    }
    fn another_seed(&mut self) {
        self.menus.seeds.push(self.seed);
        self.seed = self.seed.wrapping_mul(747796405).wrapping_add(2891336453) >> 1;
        let turn = Dice(self.seed ^ 77).roll();
        self.draft(Some(turn));
    }

    pub(super) fn new_world(&mut self, k: &mut Kit) {
        let (mid, low) = (k.size.x / 2.0, (k.size.y - LEAST.y) / 2.0);
        if k.back(tr("New world")) {
            self.go(Page::Menu);
        }
        let mut again = false;
        let center = pos2(mid, 394.0 + low);
        const HALF: f32 = 360.0;
        if let Some(d) = &self.menus.draft {
            let t = (d.born.elapsed().as_secs_f32() / GROW).min(1.0);
            let grown = 1.0 - (1.0 - t).powi(3);
            let turn = d.turn + (1.0 - grown) * 0.35;
            k.add(paint(&d.old, &d.strip.sea, center, HALF, Look { turn, time: k.time, alpha: k.opacity(), life: 1.0, change: grown }));
            // Each area gets a place beside the drop, on the side where it lies.
            let spot = |i: usize| d.world.spots[i].filter(|_| d.world.has[i]).map(|p| place(center, HALF, turn, p[0], p[1]));
            let mut found: Vec<usize> = (0..6).filter(|i| spot(*i).is_some()).collect();
            found.sort_by(|a, b| spot(*a).unwrap().x.total_cmp(&spot(*b).unwrap().x));
            let cut = found.iter().filter(|i| spot(**i).unwrap().x < mid).count().clamp(found.len().saturating_sub(3), 3);
            let mut sides = [found[..cut.min(found.len())].to_vec(), found[cut.min(found.len())..].to_vec()];
            for i in (0..6).filter(|i| spot(*i).is_none()) {
                let to = usize::from(sides[0].len() >= 3);
                sides[to].push(i);
            }
            let mut wish = None;
            for (side, list) in sides.iter_mut().enumerate() {
                let left = side == 0;
                list.sort_by(|a, b| spot(*a).map_or(9999.0, |p| p.y).total_cmp(&spot(*b).map_or(9999.0, |p| p.y)));
                for (row, i) in list.iter().copied().enumerate() {
                    let x = if left { mid - 428.0 } else { mid + 428.0 };
                    let y = [186.0, 394.0, 602.0][row] + low;
                    let to = spot(i);
                    if let Some(p) = to {
                        let start = if left { x + 16.0 } else { x - 16.0 };
                        let knee = if left { start + 46.0 } else { start - 46.0 };
                        let a = faint(BONE, 0.85 * grown);
                        k.line(vec![pos2(start, y - 16.0), pos2(knee, y - 16.0), p], 1.4, a);
                        k.dot(p, 5.0, faint(BONE, grown));
                    }
                    let name = tr(AREAS[i]);
                    let r = k.words(pos2(x, y - 16.0), if left { RIGHT } else { LEFT }, name, jost(26.0), faint(BONE, if to.is_some() { 1.0 } else { 0.5 }));
                    k.ui.interact(r, egui::Id::unique(("about", i)), egui::Sense::hover()).on_hover_text(tr(ABOUT[i]));
                    let choices = [(Wish::Any, tr("Random")), (Wish::Always, tr("Yes")), (Wish::Never, tr("No"))];
                    let widths = choices.map(|c| k.wide(c.1, bold(17.0)) + 17.0 + 5.0);
                    let mut at = if left { x - widths.iter().sum::<f32>() + 5.0 } else { x };
                    for ((w, t), wide) in choices.into_iter().zip(widths) {
                        if k.pill(("wish", i, t), pos2(at, y + 8.0), t, 17.0, self.map.areas[i] == w).clicked() && self.map.areas[i] != w {
                            wish = Some((i, w));
                        }
                        at += wide;
                    }
                }
            }
            if let Some((i, w)) = wish {
                self.map.areas[i] = w;
                // Only make another sea if this one does not fit the wish.
                let has = d.world.has[i];
                if w == Wish::Always && !has || w == Wish::Never && has {
                    again = true;
                }
                // The world must be made from the wishes that are shown.
                again |= d.world.recipe.map != self.map;
            }
        }
        let y = 885.0 + low;
        k.pane(Rect::from_center_size(pos2(mid, y), vec2(1500.0, 128.0)), 64.0);
        if !self.menus.seeds.is_empty() && k.quiet("previous", pos2(mid, 778.0 + low), MID, tr("Previous"), 17.0, BONE).clicked() {
            self.seed = self.menus.seeds.pop().unwrap();
            again = true;
        }
        if k.drop("generate", pos2(mid - 84.0, y), 74.0, Fill::Hollow, Some(icons::DICE), tr("Generate")).on_hover_text(tr("Makes another sea at random, within your filters")).clicked() {
            self.another_seed();
        }
        let start = k.drop("start", pos2(mid + 84.0, y), 74.0, Fill::Solid, None, tr("Start")).clicked();
        let row = |x: f32, wide: f32| Rect::from_center_size(pos2(x, y), vec2(wide, 78.0));
        let size = SIZES.iter().position(|s| *s == self.cells).unwrap_or(2);
        if let Some(n) = k.pick("size", row(mid - 610.0, 260.0), tr("Food for about"), &cells(self.cells), size, SIZES.len()) {
            self.cells = SIZES[n];
            again = true;
        }
        let rate = RATES.iter().position(|r| *r == self.mutation).unwrap_or(2);
        let names = [tr("Never"), tr("Slowly"), tr("Normal"), tr("Wildly")];
        if let Some(n) = k.pick("genes", row(mid - 325.0, 250.0), tr("How fast genes change"), names[rate], rate, RATES.len()) {
            self.mutation = RATES[n];
            again = true;
        }
        let names = [tr("One single cell"), tr("Many cells")];
        if let Some(n) = k.pick("begin", row(mid + 325.0, 280.0), tr("Life begins with"), names[usize::from(!self.one_cell)], usize::from(!self.one_cell), 2) {
            self.one_cell = n == 0;
            again = true;
        }
        let names = [tr("Early life"), tr("Full cells"), tr("My own pick")];
        let made = match self.plan {
            Start::Early => 0,
            Start::Full => 1,
            Start::Pick(_) => 2,
        };
        let place = row(mid + 610.0, 260.0);
        if let Some(n) = k.pick("made", place, tr("Made of"), names[made], made, 3) {
            self.plan = [Start::Early, Start::Full, Start::Pick(self.picked)][n];
            self.menus.picking = n == 2;
            again = true;
        }
        let about = [
            tr("Simple cells like the first on Earth: a membrane, ribosomes and loose DNA"),
            tr("Plants, grazers and hunters with every organelle they need"),
            tr("Choose which organelles the first cells have"),
        ][made];
        let word = Rect::from_center_size(place.center() + vec2(0.0, 18.0), vec2(180.0, 42.0));
        if made == 2 {
            if k.press("open picking", word).on_hover_text(about).clicked() {
                self.menus.picking = true;
            }
        } else {
            k.ui.interact(word, egui::Id::unique("about made"), egui::Sense::hover()).on_hover_text(about);
        }
        self.world_code(k);
        if self.menus.picking {
            again |= self.pick_organelles(k);
        }
        if again {
            self.draft(None);
        }
        if start && self.menus.draft.is_some() {
            self.go(Page::Split);
        }
    }

    /// The list of organelles the first cells may have. Returns whether something changed.
    fn pick_organelles(&mut self, k: &mut Kit) -> bool {
        let whole = k.whole();
        let away = k.press("outside picking", whole).clicked();
        k.ui.painter().rect_filled(whole, 0.0, faint(INK, 0.94));
        let (mid, top) = (k.size.x / 2.0, k.size.y / 2.0 - 330.0);
        k.words(pos2(mid, top), MID, tr("Choose which organelles the first cells have"), jost(34.0), BONE);
        let mut changed = false;
        for (n, name) in ORGANELLES.iter().enumerate() {
            let at = pos2(mid - 460.0 + 330.0 * (n / 8) as f32, top + 90.0 + 58.0 * (n % 8) as f32);
            let must = ESSENTIAL >> n & 1 == 1;
            let on = must || self.picked >> n & 1 == 1;
            let r = Rect::from_min_size(at - vec2(22.0, 24.0), vec2(300.0, 48.0));
            let a = k.press(("organelle", n), r).on_hover_text(tr(JOBS[n]));
            let color = faint(BONE, if must { 0.55 } else if on || a.hovered() { 1.0 } else { 0.7 });
            k.ring(at, 12.0, 2.0, color);
            if on {
                k.dot(at, 7.0, color);
            }
            k.words(at + vec2(26.0, 0.0), LEFT, tr(name), text(21.0), color);
            if a.clicked() && !must {
                self.picked ^= 1 << n;
                changed = true;
            }
        }
        if k.drop("done", pos2(mid, top + 620.0), 60.0, Fill::Solid, None, tr("Done")).clicked() || away {
            self.menus.picking = false;
        }
        if changed {
            self.plan = Start::Pick(self.picked);
        }
        changed
    }

    /// A cell divides, and the new world begins.
    pub(super) fn split(&mut self, k: &mut Kit) {
        let Some(s) = &mut self.menus.stage else { return };
        if s.divided(k.time) == 0.0 {
            s.divide(k.time);
        }
        if s.divided(k.time) < 0.93 || self.next.is_some() {
            return;
        }
        if let Some(d) = self.menus.draft.take() {
            self.leave();
            self.enter(d.world, None);
            let folder = save::new_folder(&self.home);
            let trial = self.menus.trial.take();
            if let Some(n) = trial {
                let _ = crate::challenge::mark(&folder, n, false);
            }
            let live = self.live.as_mut().unwrap();
            (live.folder, live.trial) = (Some(folder), trial.map(|n| super::goals::Trial::new(n, false)));
            self.menus.seeds.clear();
            self.paused = false;
        }
        self.go(Page::World);
    }

    /// The picture of a saved moment. One is read from disk with each frame, so nothing stutters.
    pub(super) fn sea_of(&mut self, moment: &Path, read: &mut bool) -> Option<Arc<Sea>> {
        if let Some(s) = self.menus.seas.get(moment) {
            return Some(s.clone());
        }
        if std::mem::replace(read, true) {
            return None;
        }
        let g = self.gfx.as_ref().unwrap();
        let sea = Sea::open(&g.device, &g.queue, &g.drops, &save::picture_of(moment)).map_or_else(|| g.plain.clone(), Arc::new);
        self.menus.seas.insert(moment.to_path_buf(), sea.clone());
        Some(sea)
    }

    /// Says that worlds from a newer version of the game are not lost.
    fn newer_worlds(&self, k: &mut Kit) {
        if self.newer > 0 {
            let t = if self.newer == 1 { tr("1 more world was made by a newer version of the game. It is safe, and will show up here after an update.").into() } else { fill("{} more worlds were made by a newer version of the game. They are safe, and will show up here after an update.", &[&self.newer]) };
            k.words(pos2(k.size.x / 2.0, k.size.y - 26.0), MID, t, text(18.0), SOFT);
        }
    }

    pub(super) fn your_worlds(&mut self, k: &mut Kit, event_loop: &ActiveEventLoop) {
        let (mid, low) = (k.size.x / 2.0, (k.size.y - LEAST.y) / 2.0);
        if k.back(tr("Your worlds")) {
            self.go(Page::Menu);
        }
        self.newer_worlds(k);
        if self.worlds.is_empty() {
            self.go(Page::Menu);
            return;
        }
        let n = self.menus.world.min(self.worlds.len() - 1);
        self.menus.world = n;
        let step = k.ui.ctx().input(|i| i.stable_dt).min(0.1);
        self.menus.slide += (n as f32 - self.menus.slide) * (1.0 - (-9.0 * step).exp());
        let list: Vec<Moment> = self.worlds.iter().filter_map(|w| w.moments.last().cloned()).collect();
        let mut read = false;
        // From the outside in, so the chosen one lies on top.
        let mut order: Vec<usize> = (0..list.len()).filter(|i| (*i as f32 - self.menus.slide).abs() < 4.5).collect();
        order.sort_by(|a, b| (*b as f32 - self.menus.slide).abs().total_cmp(&(*a as f32 - self.menus.slide).abs()));
        for i in order {
            let d = i as f32 - self.menus.slide;
            let along = |v: [f32; 6]| {
                let a = d.abs().min(4.99);
                v[a as usize] + (v[a as usize + 1] - v[a as usize]) * a.fract()
            };
            let size = along([520.0, 300.0, 190.0, 130.0, 90.0, 60.0]);
            let at = pos2(mid + d.signum() * along([0.0, 440.0, 660.0, 790.0, 880.0, 940.0]), 400.0 + low);
            let sea = self.sea_of(&list[i].path, &mut read);
            if let Some(s) = sea {
                let look = Look { turn: if i == n { k.time * 0.012 } else { 0.0 }, time: k.time, alpha: k.opacity() * along([1.0, 0.85, 0.6, 0.4, 0.3, 0.0]), life: if list[i].alive > 0 { 1.0 } else { 0.0 }, change: 1.0 };
                k.add(paint(&s, &s, at, size / 2.0, look));
            }
            if i != n && k.press(("world", i), Rect::from_center_size(at, vec2(size, size) * 0.84)).on_hover_text(save::name(&self.worlds[i].folder)).clicked() {
                self.menus.world = i;
                self.menus.doomed = None;
                self.menus.naming = None;
            }
        }
        let (folder, m) = (self.worlds[n].folder.clone(), &list[n]);
        let y = 708.0 + low;
        let mut renamed = false;
        if let Some(name) = &mut self.menus.naming {
            let r = Rect::from_center_size(pos2(mid, y), vec2(560.0, 84.0));
            k.solid.push(r);
            let edit = egui::TextEdit::singleline(name).font(jost(52.0)).text_color(BONE).char_limit(24).align(Align2::CENTER_CENTER).frame(egui::Frame::NONE).desired_width(560.0);
            let a = k.ui.put(r, edit);
            k.line(vec![pos2(mid - 200.0, y + 42.0), pos2(mid + 200.0, y + 42.0)], 2.0, BONE);
            if a.lost_focus() {
                renamed = true;
            } else if !a.has_focus() {
                a.request_focus();
            }
        } else {
            k.words(pos2(mid, y), MID, save::name(&folder), jost(54.0), BONE);
        }
        if renamed {
            if let Some(name) = self.menus.naming.take() {
                let _ = save::rename(&folder, &name);
            }
        }
        let about = if m.alive > 0 { fill("World age {}, {} cells", &[&clock(m.age), &thousands(m.alive)]) } else { tr("All life has died. The water lives on.").to_string() };
        k.words(pos2(mid, y + 54.0), MID, about, text(20.0), BONE);
        k.words(pos2(mid, y + 82.0), MID, fill("{}, {} MB on disk", &[&ago(m.when), &self.worlds[n].bytes().div_ceil(1_000_000)]), text(18.0), faint(SOFT, 0.8));
        if k.drop("continue", pos2(mid, y + 184.0), 74.0, Fill::Solid, None, tr("Continue")).clicked() {
            let running = self.live.as_ref().is_some_and(|l| l.folder.as_ref() == Some(&folder));
            if running {
                self.go(Page::World);
            } else {
                let path = m.path.clone();
                self.travel(&path);
            }
            return;
        }
        if k.quiet("rename", pos2(mid - 112.0, y + 184.0), RIGHT, tr("Rename"), 18.0, BONE).clicked() {
            self.menus.naming = Some(save::name(&folder));
        }
        let left = pos2(mid - 112.0 - k.wide(tr("Rename"), text(18.0)) - 34.0, y + 184.0);
        if let Some(code) = self.code_of(&m.path) {
            if k.quiet("copy code", left, RIGHT, tr("Copy code"), 18.0, BONE).on_hover_text(tr("Whoever types this code gets the same sea with the same first cells")).clicked() {
                self.copy_code(k, code);
            }
        }
        let sure = self.menus.doomed.as_ref() == Some(&folder);
        let (t, color) = if sure { (tr("Really delete?"), TROUBLE) } else { (tr("Delete"), BONE) };
        if k.quiet("delete", pos2(mid + 112.0, y + 184.0), LEFT, t, 18.0, color).on_hover_text(tr("Removes this world and all its saved moments for good")).clicked() {
            if sure {
                self.delete_world(&folder);
            }
            self.menus.doomed = (!sure).then_some(folder);
            return;
        }
        // Only Windows has a place behind the icons. The pictures of all screens show it too.
        let right = pos2(mid + 112.0 + k.wide(tr("Delete"), text(18.0)) + 34.0, y + 184.0);
        if (cfg!(windows) || self.options.tour.is_some())
            && !sure
            && k.quiet("wallpaper", right, LEFT, tr("As wallpaper"), 18.0, BONE).on_hover_text(tr("The game closes, and this world lives on behind the icons of your desktop. Start the game to bring it back.")).clicked()
        {
            self.to_desktop(&folder, event_loop);
            return;
        }
        for (step, x, icon) in [(-1, 60.0, icons::LEFT), (1, k.size.x - 60.0, icons::RIGHT)] {
            let to = n as i32 + step;
            if (0..self.worlds.len() as i32).contains(&to) && k.knob(if step < 0 { "earlier" } else { "later" }, pos2(x, 400.0 + low), 28.0, icon, Fill::Hollow, "").clicked() {
                self.arrow(step);
            }
        }
        if let Some(t) = &self.trouble {
            k.note(pos2(mid, 70.0), t, TROUBLE);
        }
    }

    /// The code of a saved world, read once.
    fn code_of(&mut self, moment: &Path) -> Option<String> {
        if self.menus.code.as_ref().is_none_or(|c| c.0 != moment) {
            self.menus.code = Some((moment.to_path_buf(), save::recipe(moment).ok().and_then(|r| crate::share::code(&r))));
        }
        self.menus.code.as_ref()?.1.clone()
    }

    fn delete_world(&mut self, folder: &Path) {
        // Nothing may still be writing into it.
        self.finish_saving();
        if self.live.as_ref().is_some_and(|l| l.folder.as_deref() == Some(folder)) {
            self.live.as_mut().unwrap().folder = None;
            self.leave();
        }
        if let Err(e) = save::delete(folder) {
            self.trouble = Some(e.to_string());
        }
        self.worlds = save::worlds(&self.home);
    }

    /// The arrow keys walk through worlds and moments.
    pub(super) fn arrow(&mut self, step: i32) {
        match self.page {
            Page::Worlds if !self.worlds.is_empty() => {
                self.menus.world = (self.menus.world as i32 + step).clamp(0, self.worlds.len() as i32 - 1) as usize;
                self.menus.doomed = None;
            }
            Page::Past => {
                let n = self.menus.moment.unwrap_or(self.moments.len()) as i32 + step;
                self.menus.moment = Some(n.max(0) as usize).filter(|n| *n < self.moments.len());
            }
            Page::Paper => self.leaf(step),
            _ => {}
        }
    }

    pub(super) fn settings(&mut self, k: &mut Kit) {
        if k.back(tr("Settings")) {
            self.go(Page::Menu);
        }
        let full = self.gfx.as_ref().is_some_and(|g| g.window.fullscreen().is_some());
        let alerts = self.menus.alerts as usize;
        let rows = [
            (tr("Language"), vec!["English", "Deutsch"], usize::from(german())),
            (tr("Size of the menus"), vec![tr("Small"), tr("Normal"), tr("Large")], crate::ui::size()),
            (tr("Screen"), vec![tr("Full screen"), tr("Window")], usize::from(!full)),
            (tr("Music"), vec![], self.hearing.volume[0]),
            (tr("Sounds"), vec![], self.hearing.volume[1]),
            (tr("Narrator"), vec![tr("Written"), tr("Written and spoken"), tr("Off")], self.menus.telling as usize),
            (tr("Alerts"), vec![tr("Important ones"), tr("All"), tr("Off")], alerts),
            (tr("Colors of life"), vec![tr("Each species its own"), tr("For red-green weakness"), tr("For blue-yellow weakness")], palette() as usize),
            (tr("Food in the water"), vec![tr("Easy to see"), tr("Clear sea")], usize::from(self.menus.clear)),
            (tr("Hints"), vec![tr("On"), tr("Off")], usize::from(self.menus.guide.step >= HINTS)),
        ];
        const ROW: f32 = 62.0;
        let r = Rect::from_min_size(pos2(40.0, 124.0), vec2(700.0, 40.0 + ROW * rows.len() as f32 + 54.0));
        k.panel(r, 25.0);
        for (i, (label, values, now)) in rows.into_iter().enumerate() {
            let y = r.top() + 20.0 + ROW * (i as f32 + 0.5);
            k.plain(pos2(r.left() + 34.0, y), LEFT, label, text(19.0), BONE);
            let at = Rect::from_min_max(pos2(r.left() + 270.0, y - 21.0), pos2(r.right() - 24.0, y + 21.0));
            let mut new = None;
            if let 3 | 4 = i {
                k.plain(pos2(at.right() - 12.0, y), RIGHT, super::cell::percent(now as f32 / 10.0), text(17.0), SOFT);
                let bar = Rect::from_min_max(pos2(at.left() + 14.0, at.top()), pos2(at.right() - 74.0, at.bottom()));
                new = k.slide(("volume", i), bar, now as f32 / 10.0, None).map(|v| (v * 10.0).round() as usize).filter(|n| *n != now);
            } else if let Some(n) = k.pick(["language", "size", "screen", "", "", "narrator", "alerts", "colors", "food", "hints"][i], at, "", values[now], now, values.len()) {
                new = Some(n);
            }
            let Some(n) = new else { continue };
            match i {
                0 => self.speak(n == 1),
                1 => crate::ui::set_size(n),
                2 => self.full_screen(Some(n == 0)),
                3 | 4 => {
                    self.hearing.volume[i - 3] = n;
                    self.hearing.mute = false;
                }
                5 => self.menus.telling = [Telling::Written, Telling::Spoken, Telling::Off][n],
                6 => self.menus.alerts = [watch::Alerts::Important, watch::Alerts::All, watch::Alerts::Off][n],
                7 => set_palette(Palette::ALL[n]),
                8 => self.menus.clear = n == 1,
                _ => self.next_hint(if n == 0 { 0 } else { HINTS }),
            }
            self.write_settings();
        }
        if let Some(g) = &self.gfx {
            k.plain(pos2(r.left() + 34.0, r.bottom() - 30.0), LEFT, &g.card, text(16.0), faint(SOFT, 0.7));
        }
    }

    /// Goes to full screen or to a window, or switches between them.
    pub(super) fn full_screen(&mut self, on: Option<bool>) {
        if let Some(g) = &self.gfx {
            let on = on.unwrap_or(g.window.fullscreen().is_none());
            g.window.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
            self.options.windowed = !on;
            self.write_settings();
        }
    }
    pub(super) fn write_settings(&self) {
        let text = format!(
            "alerts {}\nwindow {}\nnarrator {}\ncolors {}\nhint {}\nmusic {}\nwater {}\nclear {}\nsize {}\n",
            self.menus.alerts as u32,
            u32::from(self.options.windowed),
            self.menus.telling as u32,
            palette() as u32,
            self.menus.guide.step,
            self.hearing.volume[0],
            self.hearing.volume[1],
            u32::from(self.menus.clear),
            crate::ui::size()
        );
        let _ = std::fs::create_dir_all(&self.home).and_then(|_| std::fs::write(self.home.join("settings.txt"), text));
    }
    pub(super) fn read_settings(&mut self) {
        let text = std::fs::read_to_string(self.home.join("settings.txt")).unwrap_or_default();
        for (k, v) in text.lines().filter_map(|l| l.split_once(' ')) {
            match (k, v) {
                ("alerts", "1") => self.menus.alerts = watch::Alerts::All,
                ("alerts", "2") => self.menus.alerts = watch::Alerts::Off,
                ("window", "1") => self.options.windowed = true,
                ("music", v) => self.hearing.volume[0] = v.parse().unwrap_or(7).min(10),
                ("water", v) => self.hearing.volume[1] = v.parse().unwrap_or(7).min(10),
                ("narrator", "1") => self.menus.telling = Telling::Spoken,
                ("narrator", "2") => self.menus.telling = Telling::Off,
                ("colors", "1") => set_palette(Palette::RedGreen),
                ("colors", "2") => set_palette(Palette::BlueYellow),
                ("size", v) => crate::ui::set_size(v.parse().unwrap_or(1)),
                ("clear", v) => self.menus.clear = v == "1",
                ("hint", n) => self.menus.guide.step = n.parse().unwrap_or(0),
                _ => {}
            }
        }
    }
}
