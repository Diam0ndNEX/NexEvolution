//! What the game says to the player: the lines of the narrator, and a few hints the first time.
use super::*;
use crate::narrator::Glance;
use crate::ui::{faint, icons, jost, BONE, SOFT};
use crate::voice::Voice;
use egui::{pos2, vec2, Align, Pos2, Rect};

/// How the narrator tells the story.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Telling {
    #[default]
    Written,
    Spoken,
    Off,
}

/// Where the first-time guide is.
#[derive(Default)]
pub struct Guide {
    /// The next hint. Beyond the last one, the guide is over.
    pub step: usize,
    since: Option<Instant>,
    /// How things were when this hint appeared: zoom, speed and pause.
    start: (f32, u32, bool),
    /// The player has done it.
    done: Option<Instant>,
}
/// How many hints there are.
pub const HINTS: usize = 8;

/// How far above the lower edge the narrator's words are.
const LOW: f32 = 252.0;

impl App {
    /// The narrator and the guide, over a world. The guide goes first.
    pub(super) fn talk(&mut self, k: &mut Kit) {
        if self.menus.clean || !matches!(self.page, Page::World | Page::Cell) || self.next.is_some() || self.recap.is_some() {
            return;
        }
        self.narrate();
        if self.menus.bare || self.menus.wheel.is_some() || self.menus.brush.is_some() {
            // The hint about the wheel is hidden behind it, but learned by it.
            if self.menus.guide.step == 5 && self.learned(5) {
                self.menus.guide.done.get_or_insert_with(Instant::now);
            }
            return;
        }
        if self.menus.guide.step < HINTS && self.options.bench.is_none() {
            self.guide(k);
        } else {
            self.subtitle(k);
        }
    }

    fn narrate(&mut self) {
        let now = self.clock.elapsed().as_secs_f64();
        if self.menus.telling == Telling::Off || self.menus.guide.step < HINTS || self.paused || now < self.menus.listen_at || self.options.bench.is_some() {
            return;
        }
        self.menus.listen_at = now + 1.0;
        let Some(live) = &self.live else { return };
        let Some(stats) = &live.now else { return };
        let watched = self.follow || self.page == Page::Cell;
        let glance = Glance {
            age: live.world.age(),
            stats,
            tree: &live.world.tree,
            history: &live.history,
            mutation: live.world.recipe.mutation,
            vents: live.world.has[2],
            cell: live.looked_at.as_ref().filter(|_| watched),
            ways: &live.world.tale.firsts,
            ill: live.world.tale.fates[crate::tale::LYSED],
            trades: live.world.tale.trades,
        };
        let new = self.menus.narrator.look(now, &glance);
        if self.menus.telling != Telling::Spoken {
            return;
        }
        let voice = self.menus.voice.get_or_insert_with(Voice::new);
        if let (true, Some(l)) = (new, self.menus.narrator.line(now)) {
            voice.say(&l.text, crate::lang::german());
        }
        if voice.failed() {
            self.menus.telling = Telling::Written;
            self.tell(tr("Windows has no voice for this language, so the narrator only writes."), SOFT);
        }
    }

    /// Ends a line that is being spoken.
    pub(super) fn hush(&self) {
        if let Some(v) = &self.menus.voice {
            v.hush();
        }
    }

    /// The middle of the water that no panel covers.
    fn middle(&self, k: &Kit) -> f32 {
        if self.page == Page::Cell { (k.size.x - super::cell::PANEL - super::sea::EDGE) / 2.0 } else { k.size.x / 2.0 }
    }

    /// The line of the narrator, like the subtitle of a film.
    pub(super) fn subtitle(&self, k: &mut Kit) {
        let now = self.clock.elapsed().as_secs_f64();
        let Some(l) = self.menus.narrator.line(now).filter(|_| self.menus.telling != Telling::Off) else { return };
        let seen = ((now - l.at) / 0.6).min((l.at + l.lasts - now) / 0.8).clamp(0.0, 1.0) as f32;
        // Beside the panel of a cell, right above its buttons.
        let cell = self.page == Page::Cell;
        let (x, y) = (self.middle(k), k.size.y - if cell { 204.0 } else { LOW });
        k.glow(pos2(x, y + 8.0), vec2(560.0, 78.0), faint(INK, 0.72 * seen), Color32::TRANSPARENT);
        k.lines(pos2(x, y - 14.0), if cell { k.size.x - super::cell::PANEL - 120.0 } else { 900.0 }, &l.text, jost(if cell { 22.0 } else { 26.0 }), faint(BONE, seen), Align::Center);
    }

    /// Whether the player has done what the hint asks for.
    fn learned(&self, step: usize) -> bool {
        let (zoom, speed, paused) = self.menus.guide.start;
        let here = self.menus.guide.since.map_or(0.0, |t| t.elapsed().as_secs_f32());
        match step {
            0 => (self.goal / zoom).ln().abs() > 0.4,
            // Zooming moves the middle too, so only the hand counts.
            1 => self.dragging && self.moved > 120.0,
            2 => self.live.as_ref().is_some_and(|l| l.looked_at.is_some()),
            // Whoever does not want to look inside can go on without.
            3 => self.page == Page::Cell || here > 20.0,
            4 => self.speed != speed || self.paused != paused,
            5 => self.menus.wheel.is_some(),
            // Only to know, not to do.
            6 => here > 14.0,
            _ => here > 9.0,
        }
    }

    fn guide(&mut self, k: &mut Kit) {
        let step = self.menus.guide.step;
        // Some hints only make sense on one screen.
        let on_cell = self.page == Page::Cell;
        if on_cell && step != 3 {
            return;
        }
        let g = &mut self.menus.guide;
        if g.since.is_none() {
            g.since = Some(Instant::now());
            g.start = (self.goal, self.speed, self.paused);
        }
        if self.menus.guide.done.is_none() && self.learned(step) {
            self.menus.guide.done = Some(Instant::now());
        }
        let shown = self.menus.guide.since.map_or(0.0, |t| t.elapsed().as_secs_f32());
        let gone = self.menus.guide.done.map_or(0.0, |t| t.elapsed().as_secs_f32());
        if gone > 0.7 {
            self.next_hint(step + 1);
            return;
        }
        let t = [
            tr("Scroll to dive into the water. Scroll back to see the whole sea."),
            tr("Hold the left mouse button and drag to move around."),
            tr("Click a cell to choose it. The buttons around it show what you can do."),
            tr("Inside shows how it lives, and Change gives it new genes. Esc always leads back."),
            tr("Time runs here. Pick a faster speed, or pause."),
            tr("Press the right mouse button in the water to see what it is like there, and to change it."),
            tr("These layers are the history of your world. Click them to travel back in time."),
            tr("That is all you need. This sea is yours now."),
        ][step.min(HINTS - 1)];
        let seen = (shown / 0.5).min(1.0) * (1.0 - gone / 0.7);
        let before = k.opacity();
        k.ui.set_opacity(before * seen);
        let mid = pos2(self.middle(k), k.size.y - if on_cell { 262.0 } else { LOW + 20.0 });
        let words = k.galley(t, jost(20.0), BONE);
        let r = Rect::from_center_size(mid, vec2(words.size().x + 108.0, 62.0));
        k.solid.push(r);
        k.ui.painter().rect_filled(r, 31.0, faint(INK, 0.92));
        k.ui.painter().rect_stroke(r, 31.0, egui::Stroke::new(1.5, faint(BONE, 0.55)), egui::StrokeKind::Inside);
        k.ui.painter().galley(pos2(r.left() + 34.0, mid.y - words.size().y / 2.0), words, BONE);
        let close = k.knob("end hints", pos2(r.right() - 32.0, mid.y), 17.0, icons::CLOSE, crate::ui::Fill::Hollow, tr("No more hints")).clicked();
        for n in 0..HINTS {
            let at = pos2(mid.x + (n as f32 - (HINTS - 1) as f32 / 2.0) * 13.0, r.top() - 13.0);
            k.dot(at, if n == step { 4.0 } else { 2.5 }, faint(BONE, if n <= step { 0.95 } else { 0.4 }));
        }
        // Some hints speak of a place right below them.
        if step == 4 || step == 6 {
            let y = r.bottom() + 14.0 + 4.0 * (k.time * 3.0).sin();
            let down = |at: Pos2| vec![at + vec2(-11.0, 0.0), at + vec2(0.0, 10.0), at + vec2(11.0, 0.0)];
            k.line(down(pos2(mid.x, y)), 2.5, BONE);
        }
        k.ui.set_opacity(before);
        if close {
            self.next_hint(HINTS);
            self.tell(tr("You can turn the hints on again in the settings."), SOFT);
        }
    }

    pub(super) fn next_hint(&mut self, step: usize) {
        self.menus.guide = Guide { step, ..Default::default() };
        self.write_settings();
    }
}

/// The code of a world, to copy or to type.
impl App {
    pub(super) fn world_code(&mut self, k: &mut Kit) {
        let right = k.size.x - 48.0;
        let recipe = self.recipe();
        if let Some(t) = &mut self.menus.typed {
            let r = Rect::from_min_max(pos2(right - 380.0, 44.0), pos2(right, 88.0));
            k.solid.push(r);
            let edit = egui::TextEdit::singleline(t).font(jost(30.0)).text_color(BONE).char_limit(40).align(egui::Align2::RIGHT_CENTER).hint_text(tr("Type or paste a code")).frame(egui::Frame::NONE).desired_width(380.0);
            let a = k.ui.put(r, edit);
            k.line(vec![pos2(right - 380.0, 92.0), pos2(right, 92.0)], 2.0, BONE);
            // A code is taken as soon as it is complete.
            let found = crate::share::decode(t);
            let (enter, empty) = (a.lost_focus() && k.ui.ctx().input(|i| i.key_pressed(egui::Key::Enter)), t.trim().is_empty());
            if let Some(r) = found {
                self.menus.typed = None;
                // The seas before it were made with other choices.
                self.menus.seeds.clear();
                self.take_recipe(r);
                self.draft(None);
                self.tell(tr("Here is the world of this code"), BONE);
            } else if enter && !empty {
                a.request_focus();
                self.tell(tr("This code is not complete, or a letter is wrong"), crate::ui::TROUBLE);
            } else if a.lost_focus() {
                self.menus.typed = None;
            } else if !a.has_focus() {
                a.request_focus();
            }
            return;
        }
        if let Some(code) = crate::share::code(&recipe) {
            let a = k.quiet("code", pos2(right, 66.0), egui::Align2::RIGHT_CENTER, &code, 27.0, BONE);
            if a.on_hover_text(tr("The code of this world. Whoever types it gets the same sea with the same first cells. Click to copy")).clicked() {
                self.copy_code(k, code);
            }
        }
        if k.quiet("type code", pos2(right, 112.0), egui::Align2::RIGHT_CENTER, tr("Enter a code"), 17.0, BONE).clicked() {
            self.menus.typed = Some(String::new());
        }
    }
    pub(super) fn copy_code(&mut self, k: &Kit, code: String) {
        k.ui.ctx().copy_text(code.clone());
        self.tell(fill("{} is copied", &[&code]), BONE);
    }
    /// Sets the choices for new worlds to those of another one.
    pub(super) fn take_recipe(&mut self, r: Recipe) {
        (self.cells, self.one_cell, self.plan, self.map, self.seed, self.mutation) = (r.scale, r.one_cell, r.start, r.map, r.seed, r.mutation);
        if let Start::Pick(bits) = r.start {
            self.picked = bits;
        }
    }
}
