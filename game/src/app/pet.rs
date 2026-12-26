//! The pet: one cell that the player has adopted. The game tells what happens to it and follows its children.
use super::*;
use crate::lang::thousands;
use crate::tale::{self, Life, Pet};
use crate::ui::{faint, icons, italic, jost, text, BONE, KINDS, LEFT, MID, RIGHT, SOFT, TROUBLE};
use egui::{pos2, vec2, Pos2, Align, Rect};

const NAMES: [&str; 16] = ["Pip", "Momo", "Luna", "Bubbles", "Nemo", "Kiwi", "Flick", "Olive", "Pixel", "Juno", "Mochi", "Taro", "Dot", "Coco", "Wiggles", "Nori"];
/// Seconds between two messages about meals and births. Deaths don't wait.
const REST: f32 = 15.0;

/// Remembers how the pet looks, and catches up if it divided at the very moment it was adopted.
pub fn keep_up(live: &mut Live, queue: &wgpu::Queue, close: &Closeup, line: u32) {
    let tale = &mut live.world.tale;
    let Some(p) = tale.pet.as_mut().filter(|p| !p.life.over && p.life.slot == close.slot) else { return };
    if p.life.seed == close.cell.seed {
        p.late = 0;
        p.life.line = line;
        if let Some(l) = tale.lives.iter().find(|l| !l.over && l.seed == p.life.seed) {
            p.life.body = l.body.clone();
        }
    } else if p.life.seed == close.cell.parent {
        p.late += 1;
        // The news of a division takes a few pictures at most.
        if p.late > 60 {
            (p.late, p.life.seed, p.life.generation) = (0, close.cell.seed, close.cell.generation);
            live.world.seat_pet(queue);
        }
    }
}

fn species(tree: &Tree, l: &Life) -> (String, usize) {
    tree.lines.get(l.line as usize).map_or(("?".into(), 3), |s| (s.name().to_string(), s.genes.kind as usize % 4))
}
fn children(n: u32) -> String {
    match n {
        0 => tr("no children yet").into(),
        1 => tr("1 child").into(),
        _ => fill("{} children", &[&thousands(n)]),
    }
}

impl App {
    /// Whether the chosen cell is the pet.
    pub(super) fn is_pet(&self) -> bool {
        self.live.as_ref().is_some_and(|l| l.world.tale.pet.as_ref().is_some_and(|p| !p.life.over && l.looked_at.as_ref().is_some_and(|c| c.cell.seed == p.life.seed)))
    }
    pub(super) fn open_pet(&mut self) {
        self.menus.book.tab = book::Tab::Pet;
        self.menus.book.name = None;
        self.go(Page::Book);
    }

    /// Makes the chosen cell the pet.
    pub(super) fn adopt_here(&mut self) {
        let Some(live) = &self.live else { return };
        let Some(seed) = live.looked_at.as_ref().map(|c| c.cell.seed) else { return };
        let Some(life) = live.world.tale.lives.iter().find(|l| !l.over && l.seed == seed).cloned() else { return };
        self.adopt(life, None);
    }
    fn adopt(&mut self, life: Life, mother: Option<String>) {
        let (Some(live), Some(g)) = (&mut self.live, &self.gfx) else { return };
        let tale = &live.world.tale;
        let used = |n: &str| tale.pet.iter().chain(&tale.pets).any(|p| p.name == n);
        let first = life.seed as usize % NAMES.len();
        let name = (0..NAMES.len()).map(|n| NAMES[(first + n) % NAMES.len()]).find(|n| !used(n)).unwrap_or(NAMES[first]).to_string();
        let before = tale.pet.as_ref().filter(|p| !p.life.over).map(|p| p.name.clone());
        live.world.adopt(&g.queue, life, name.clone(), mother);
        self.menus.pet_told = None;
        match before {
            Some(b) => self.tell(fill("{} is your pet now, and {} is free again", &[&name, &b]), BONE),
            None => self.tell(fill("{} is your pet now. You can rename it in the field book.", &[&name]), BONE),
        }
    }

    /// Tells the player what happened to the pet since the last count.
    pub(super) fn pet_news(&mut self) {
        let Some(live) = &mut self.live else { return };
        let age = live.world.age();
        if let Some((seed, _)) = self.menus.pet_lost.filter(|l| l.1.elapsed().as_secs() > 4) {
            // It died at the very moment it was adopted, before anyone could write that down.
            self.menus.pet_lost = None;
            live.world.tale.lose_pet(seed, age);
        }
        let news = std::mem::take(&mut live.world.tale.pet_news);
        let Some(p) = live.world.tale.pet.as_ref().filter(|_| !news.is_empty()) else { return };
        let tree = &live.world.tree;
        let who = |w: Option<u32>| w.and_then(|w| tree.lines.get(w as usize)).map_or("?", |l| l.name()).to_string();
        let quiet = self.speed == TURBO || self.menus.pet_told.is_some_and(|t| t.elapsed().as_secs_f32() < REST);
        // The most important thing that happened.
        let rank = |n: &tale::PetNews| match (n.child, n.what) {
            (None, w) if tale::deadly(w) => 4,
            (None, tale::JOINED) => 3,
            (None, tale::SPLIT) => 2,
            (Some(_), _) => 1,
            _ => 0,
        };
        let Some(n) = news.iter().max_by_key(|n| rank(n)) else { return };
        if quiet && rank(n) < 3 {
            return;
        }
        let name = &p.name;
        let (t, color) = match (n.child, n.what) {
            (None, tale::ATE) => (fill("{} swallowed a cell of {}", &[name, &who(n.who)]), BONE),
            (None, tale::SPLIT) => (fill("{} divided: {}", &[name, &children(p.life.count(tale::SPLIT))]), BONE),
            (None, tale::JOINED) => (fill("A swallowed cell of {} lives on inside {}", &[&who(n.who), name]), BONE),
            (None, tale::EATEN) => (fill("{} was swallowed by {}", &[name, &who(n.who)]), TROUBLE),
            (None, w) => (fill("{} has died: {}", &[name, &book::cause(w)]), TROUBLE),
            (Some(c), tale::EATEN) => (fill("Child {} of {} was swallowed by {}", &[&c, name, &who(n.who)]), SOFT),
            (Some(c), w) => (fill("Child {} of {} has died: {}", &[&c, name, &book::cause(w)]), SOFT),
        };
        self.menus.pet_told = Some(Instant::now());
        self.tell(t, color);
    }

    /// The pet on the world screen, to the left of this place.
    pub(super) fn pet(&mut self, k: &mut Kit, right: Pos2) {
        let live = self.live.as_ref().unwrap();
        let Some(p) = &live.world.tale.pet else { return };
        let (_, kind) = species(&live.world.tree, &p.life);
        let over = p.life.over;
        let last = match p.life.moments.last() {
            Some(m) => format!("{}, {}", clock(m.age), book::tell_moment(&live.world.tree, m)),
            None => children(0),
        };
        let wide = k.wide(&p.name, jost(22.0)).max(k.wide(&last, text(16.0))).min(230.0);
        let at = right - vec2(34.0 + 46.0 + wide, 0.0);
        let r = Rect::from_min_max(at - vec2(31.0, 31.0), at + vec2(50.0 + wide, 31.0));
        let about = if over { tr("Its story, and its children") } else { tr("Click to go to your pet. A right-click opens its page.") };
        let a = k.press("pet", r).on_hover_text(about);
        k.panel(r, 31.0);
        let color = if over { SOFT } else { KINDS[kind] };
        k.ring(at, 22.0, 2.4, color);
        k.icon(icons::PET, at, 24.0, color);
        k.words(at + vec2(36.0, -11.0), LEFT, &p.name, jost(22.0), BONE);
        let clip = Rect::from_min_max(r.min, r.max - vec2(8.0, 0.0));
        k.ui.painter().with_clip_rect(clip).text(at + vec2(36.0, 13.0), LEFT, last, text(16.0), if over { TROUBLE } else { SOFT });
        let (slot, seed) = (p.life.slot, p.life.seed);
        if a.secondary_clicked() || a.clicked() && over {
            self.menus.wheel = None;
            self.open_pet();
        } else if a.clicked() {
            self.visit(slot, seed, self.goal.max(45.0));
        }
    }

    pub(super) fn pet_page(&mut self, k: &mut Kit) {
        let live = self.live.as_ref().unwrap();
        let (tree, tale) = (&live.world.tree, &live.world.tale);
        let low = (k.size.y - LEAST.y) * 0.4;
        let right = k.size.x - 430.0;
        // Those before it, from the bottom up.
        let earlier = |k: &Kit, y: f32| {
            if tale.pets.is_empty() {
                return;
            }
            k.words(pos2(right, y), LEFT, tr("Earlier pets"), jost(24.0), BONE);
            for (n, p) in tale.pets.iter().rev().take(4).enumerate() {
                let y = y + 38.0 + 46.0 * n as f32;
                k.dot(pos2(right + 7.0, y), 5.0, KINDS[species(tree, &p.life).1]);
                k.words(pos2(right + 24.0, y), LEFT, &p.name, jost(20.0), BONE);
                let end = p.life.moments.last().filter(|m| tale::deadly(m.what) && p.life.over).map_or(tr("free again"), |m| book::cause(m.what));
                k.words(pos2(right + 24.0, y + 21.0), LEFT, format!("{} – {}, {end}", clock(p.since), clock(p.until.unwrap_or(p.since))), text(16.0), SOFT);
            }
        };
        let Some(p) = tale.pet.clone() else {
            k.words(pos2(100.0, 150.0), LEFT, tr("You have no pet yet"), jost(38.0), BONE);
            k.lines(pos2(100.0, 186.0), 640.0, tr("Click a cell in the world and press Adopt. It gets a name, the game tells you when it hunts, divides or dies, and you can follow its children."), text(21.0), SOFT, Align::Min);
            earlier(k, 146.0);
            return;
        };
        let (name, kind) = species(tree, &p.life);
        let genes = p.life.body.as_ref().and_then(|b| b.genes()).or_else(|| tree.lines.get(p.life.line as usize).map(|l| l.genes));
        let age = live.world.age();

        // Its children.
        let mut act = None;
        k.words(pos2(right, 146.0), LEFT, tr("Children"), jost(24.0), BONE);
        let split = p.life.count(tale::SPLIT);
        k.words(pos2(k.size.x - 70.0, 146.0), RIGHT, thousands(split), text(19.0), SOFT);
        let mut kin: Vec<&tale::Kin> = p.kin.iter().rev().collect();
        kin.sort_by_key(|c| c.life.over);
        let room = (((k.size.y - 190.0 - if tale.pets.is_empty() { 40.0 } else { 270.0 }) / 58.0) as usize).max(3);
        let mut y = 192.0;
        for c in kin.iter().take(room) {
            let (_, kind) = species(tree, &c.life);
            let dot = pos2(right + 9.0, y);
            if c.life.over { k.ring(dot, 7.0, 2.0, faint(KINDS[kind], 0.6)) } else { k.dot(dot, 8.0, KINDS[kind]) }
            k.words(pos2(right + 30.0, y - 10.0), LEFT, fill("Child {}", &[&c.number]), jost(20.0), if c.life.over { SOFT } else { BONE });
            let state = match c.life.moments.last().filter(|_| c.life.over) {
                Some(m) => format!("{}, {}", clock(m.age), book::cause(m.what)),
                None => children(c.life.count(tale::SPLIT)),
            };
            k.words(pos2(right + 30.0, y + 12.0), LEFT, state, text(16.0), SOFT);
            if !c.life.over {
                let r = k.quiet(("adopt child", c.number), pos2(k.size.x - 70.0, y), RIGHT, tr("Adopt"), 18.0, BONE);
                if r.clicked() {
                    act = Some((c.life.clone(), true));
                }
                if k.quiet(("visit child", c.number), pos2(r.rect.left() - 22.0, y), RIGHT, tr("Visit"), 18.0, BONE).clicked() {
                    act = Some((c.life.clone(), false));
                }
            }
            y += 58.0;
        }
        if kin.is_empty() {
            k.lines(pos2(right, 176.0), 340.0, tr("When it divides, one daughter stays your pet, and the other appears here."), text(19.0), SOFT, Align::Min);
        }
        earlier(k, k.size.y - 236.0);

        // Its name, which the player can change.
        let left = 500.0;
        let mut rename = None;
        if let Some(name) = &mut self.menus.book.name {
            let r = Rect::from_min_size(pos2(left, 118.0), vec2(420.0, 60.0));
            k.solid.push(r);
            let edit = egui::TextEdit::singleline(name).font(jost(44.0)).text_color(BONE).char_limit(16).frame(egui::Frame::NONE).desired_width(420.0);
            let a = k.ui.put(r, edit);
            k.line(vec![pos2(left, 180.0), pos2(left + 400.0, 180.0)], 2.0, BONE);
            if a.lost_focus() {
                rename = Some(name.trim().to_string());
            } else if !a.has_focus() {
                a.request_focus();
            }
        } else {
            let r = k.words(pos2(left, 146.0), LEFT, &p.name, jost(44.0), BONE);
            if k.quiet("rename pet", pos2(r.right() + 26.0, 150.0), LEFT, tr("Rename"), 18.0, SOFT).clicked() {
                self.menus.book.name = Some(p.name.clone());
            }
        }
        k.words(pos2(left, 196.0), LEFT, book::summary(&p.life), text(20.0), BONE);
        let time = match p.until {
            Some(t) => fill("Your pet from {} to {}", &[&clock(p.since), &clock(t)]),
            None => fill("Your pet for {}", &[&clock(age - p.since)]),
        };
        let time = p.mother.as_ref().map_or(time.clone(), |m| format!("{time}, {}", fill("child of {}", &[m])));
        k.words(pos2(left, 224.0), LEFT, time, text(18.0), SOFT);
        let end = book::tell_story(k, tree, &p.life, pos2(left - 8.0, 280.0), k.size.y - 60.0);
        let mut spot = super::facts::Spot { x: left, wide: 520.0, y: end + 40.0 };
        if let Some(g) = genes.as_ref().filter(|_| spot.y + 290.0 < k.size.y) {
            spot.abilities(k, tree, g, KINDS[kind]);
        }

        let mid = 260.0;
        if let Some(g) = genes {
            self.pose(0, g, p.life.seed);
            if let Some(o) = &self.menus.portraits[0] {
                o.show(k, pos2(mid, 370.0 + low), 185.0);
            }
        }
        let r = k.words(pos2(mid + 9.0, 590.0 + low), MID, &name, italic(24.0), BONE);
        k.dot(pos2(r.left() - 15.0, r.center().y), 6.0, KINDS[kind]);
        if p.life.over {
            k.words(pos2(mid, 622.0 + low), MID, tr("died"), text(19.0), TROUBLE);
        } else {
            k.words(pos2(mid, 622.0 + low), MID, fill("generation {}", &[&thousands(p.life.generation)]), text(19.0), SOFT);
            let y = 700.0 + low;
            if k.act("visit pet", pos2(mid - 62.0, y), icons::FOLLOW, tr("Go to it"), false).clicked() {
                act = Some((p.life.clone(), false));
            }
            if k.act("free pet", pos2(mid + 62.0, y), icons::CLOSE, tr("Let it go"), false).on_hover_text(tr("It stays in the world, but nobody follows it any more")).clicked() {
                self.free_pet();
            }
        }
        if let Some(name) = rename {
            self.menus.book.name = None;
            if let (false, Some(p)) = (name.is_empty(), self.live.as_mut().and_then(|l| l.world.tale.pet.as_mut())) {
                p.name = name;
            }
        }
        match act {
            Some((life, true)) => self.adopt(life, Some(p.name)),
            Some((life, false)) => {
                self.visit(life.slot, life.seed, 45.0);
                self.go(Page::World);
            }
            None => {}
        }
    }
    fn free_pet(&mut self) {
        let (Some(live), Some(g)) = (&mut self.live, &self.gfx) else { return };
        let age = live.world.age();
        live.world.tale.let_go(age);
        live.world.seat_pet(&g.queue);
        if let Some(Pet { name, .. }) = live.world.tale.pets.last() {
            let t = fill("{} is free again", &[name]);
            self.tell(t, BONE);
        }
    }
}
