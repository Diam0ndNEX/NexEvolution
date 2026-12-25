//! Watching a world: the counts, the drop in the corner, the speeds, the news and the wheel of tools.
use super::*;
use super::powers::{Brush, Hand};
use super::cell::percent;
use crate::drops::{paint, place, place_under, Look};
use crate::lang::{cells, thousands};
use crate::ui::{bold, faint, icons, icons::Icon, italic, jost, jost_medium, text, way, Fill, BONE, KINDS, LEFT, MID, RIGHT, SOFT, TROUBLE};
use crate::world::Sky;
use egui::{pos2, vec2, Align, Mesh, Pos2, Rect, Stroke};
use std::f32::consts::TAU;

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
    at: Instant,
    age: f64,
    species: String,
    text: String,
    color: Color32,
}
/// Seconds that news stay on the screen.
const NEWS: f32 = 14.0;

pub fn kind_name(k: usize) -> &'static str {
    [tr("Plants"), tr("Grazers"), tr("Hunters"), tr("Simple cells")][k % 4]
}

/// Heat maps, in the order that sea.wgsl and draw.wgsl know them.
pub const MAPS: [&str; 13] = ["No map", "Food", "Oxygen", "Light", "Warmth", "Nitrogen", "Plants", "Grazers", "Hunters", "Carbon dioxide", "Iron", "Sulfide", "Viruses"];
/// From little to much, as they look on the screen. See `heat_color` in draw.wgsl.
const HEAT: [Color32; 5] = [Color32::from_rgb(12, 14, 38), Color32::from_rgb(58, 28, 92), Color32::from_rgb(142, 46, 88), Color32::from_rgb(206, 112, 38), Color32::from_rgb(222, 202, 106)];

/// What the wheel around the mouse can do.
#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Heal,
    Breed,
    Remove,
    Bank,
    Sea,
    Follow,
    Picture,
    Tree,
    Past,
    Hide,
}

impl App {
    /// Collects what happened since the last look.
    fn gather_news(&mut self) {
        let Some(live) = &self.live else { return };
        let tree = &live.world.tree;
        let first = |n: u32| tree.lines.len() > n as usize && crate::types::became_complex(tree, n as usize) == Some(n as usize);
        let events = &tree.events;
        for e in events.iter().skip(self.menus.told) {
            if self.menus.alerts == Alerts::Off || self.menus.alerts == Alerts::Important && e.what == tree::SPECIES_NEW && !first(e.species) {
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
            self.menus.news.push(News { at: Instant::now(), age: e.age, species, text: text.to_string(), color });
        }
        self.menus.told = events.len();
        self.menus.news.retain(|n| n.at.elapsed().as_secs_f32() < NEWS);
        let more = self.menus.news.len().saturating_sub(4);
        self.menus.news.drain(..more);
    }

    pub(super) fn watch(&mut self, k: &mut Kit) {
        self.gather_news();
        if self.live.is_none() {
            self.go(Page::Menu);
            return;
        }
        if self.menus.bare {
            self.brush(k);
            return;
        }
        let (wide, high) = (k.size.x, k.size.y);
        k.glow(Pos2::ZERO, vec2(700.0, 440.0), faint(INK, 0.94), Color32::TRANSPARENT);
        if !self.menus.news.is_empty() {
            k.glow(pos2(wide, 0.0), vec2(700.0, 330.0), faint(INK, 0.9), Color32::TRANSPARENT);
        }
        k.shade(Rect::from_min_max(pos2(0.0, high - 330.0), pos2(wide, high - 170.0)), [0.0, 0.0, 0.76, 0.76]);
        k.shade(Rect::from_min_max(pos2(0.0, high - 170.0), pos2(wide, high)), [0.76, 0.76, 0.97, 0.97]);
        self.corner(k);
        self.counts(k);
        self.told(k);
        self.goal(k);
        // The story of the world so far, as layers on the seabed. It opens the history.
        let live = self.live.as_ref().unwrap();
        let ground = Rect::from_min_max(pos2(0.0, high - 66.0), pos2(wide, high));
        let a = k.press("layers", ground.expand2(vec2(0.0, 6.0))).on_hover_text(tr("History"));
        let end = live.history.last().map_or(1.0, |h| h[0] as f64);
        k.layers(Rect::from_min_max(pos2(0.0, high - 66.0 - if a.hovered() { 8.0 } else { 0.0 }), pos2(wide, high)), &live.history, 0.0, end, if a.hovered() { 1.0 } else { 0.8 });
        let mut to = a.clicked().then_some(Page::Past);
        if k.act("tools", pos2(100.0, high - 168.0), icons::LOOK, tr("Tools"), false).on_hover_text(tr("Or press the right mouse button anywhere")).clicked() {
            self.menus.wheel = Some(k.mid());
        }
        if k.act("tree", pos2(206.0, high - 168.0), icons::TREE, tr("Family tree"), false).clicked() {
            to = Some(Page::Tree);
        }
        if k.act("book", pos2(418.0, high - 168.0), icons::BOOK, tr("Field book"), false).on_hover_text(tr("Every species, who eats whom, and the lives you followed")).clicked() {
            to = Some(Page::Book);
        }
        self.paper_button(k);
        self.camera_menu(k);
        self.marks(k);
        self.pet(k);
        self.maps(k);
        self.speeds(k);
        if k.act("menu", pos2(wide - 104.0, high - 168.0), icons::MENU, tr("Menu"), false).clicked() {
            self.open_menu();
        }
        if let Some(p) = to {
            self.go(p);
        }
        self.spotlight(k);
        self.brush(k);
        if self.recap.is_some() {
            self.away(k);
        }
    }

    /// The whole world as a drop, with a mark where the player is.
    fn corner(&mut self, k: &mut Kit) {
        let live = self.live.as_ref().unwrap();
        let (at, half) = (pos2(130.0, 124.0), 112.0);
        let size = live.world.size;
        let dead = live.now.as_ref().is_some_and(|n| n.alive == 0);
        let look = Look { turn: 0.0, time: k.time, alpha: k.opacity(), life: if dead { 0.0 } else { 1.0 }, change: 1.0 };
        k.add(paint(&live.strip.sea, &live.strip.sea, at, half, look));
        let g = self.gfx.as_ref().unwrap();
        let seen = [g.config.width as f32 / self.zoom / size[0] / 2.0, g.config.height as f32 / self.zoom / size[1] / 2.0];
        let (u, v) = (self.center[0] / size[0], self.center[1] / size[1]);
        if seen[0] < 0.42 {
            let (top, low) = ((v - seen[1]).clamp(0.0, 0.94), (v + seen[1]).clamp(0.06, 1.0));
            let n = 2 + (seen[0] * 60.0) as usize;
            let along = |i: usize| u - seen[0] + 2.0 * seen[0] * i as f32 / n as f32;
            // Too small a place would be hard to find.
            let mut edge: Vec<Pos2> = (0..=n).map(|i| place(at, half, 0.0, along(i), top)).collect();
            edge.extend((0..=n).rev().map(|i| place(at, half, 0.0, along(i), low)));
            if seen[0] < 0.012 {
                k.ring(place(at, half, 0.0, u, v), 7.0, 2.0, BONE);
            } else {
                k.add(egui::Shape::closed_line(edge, Stroke::new(2.0, BONE)));
            }
        }
        let a = k.press("corner", Rect::from_center_size(at, vec2(1.7, 1.7) * half));
        let a = a.on_hover_text(tr("Click to go there"));
        if let (true, Some(p)) = (a.is_pointer_button_down_on(), k.mouse()) {
            if let Some([u, v]) = place_under(at, half, 0.0, p) {
                self.center = [u * size[0], v * size[1]];
                // From far away there would be nothing to go to.
                let far = self.gfx.as_ref().unwrap().config.width as f32 / size[0];
                self.goal = self.goal.max(far * 4.0);
                self.follow = false;
            }
        }
    }

    fn counts(&mut self, k: &mut Kit) {
        let live = self.live.as_ref().unwrap();
        let Some(s) = &live.now else { return };
        let x = 254.0;
        let r = Rect::from_min_size(pos2(x - 8.0, 30.0), vec2(250.0, 186.0));
        let open = k.ui.interact(r, egui::Id::unique("counts"), egui::Sense::hover()).hovered();
        let cysts = s.cysts_by_kind(&live.world.tree);
        k.words(pos2(x, 56.0), LEFT, cells(s.alive), jost(30.0), BONE);
        let species = |n: usize| live.world.tree.lines.iter().filter(|l| l.now > 0 && l.genes.kind == n as u32).count();
        let names: f32 = (0..4).map(|n| k.wide(kind_name(n), text(19.0))).fold(0.0, f32::max);
        let numbers = s.kinds.iter().map(|n| k.wide(thousands(*n), bold(19.0))).fold(0.0, f32::max);
        for (n, count) in s.kinds.into_iter().enumerate() {
            let y = 92.0 + 27.0 * n as f32;
            let color = if count > 0 { BONE } else { faint(SOFT, 0.7) };
            k.dot(pos2(x + 6.0, y), 6.0, faint(KINDS[n], if count > 0 { 1.0 } else { 0.4 }));
            k.words(pos2(x + 23.0, y), LEFT, kind_name(n), text(19.0), color);
            let right = x + 23.0 + names + 14.0 + numbers;
            k.words(pos2(right, y), RIGHT, thousands(count), bold(19.0), color);
            if open && count > 0 {
                let many = species(n);
                let mut t = if many == 1 { tr("1 species").to_string() } else { fill("{} species", &[&many]) };
                if cysts[n] > 0 {
                    t += &format!(", {}", fill("{} in cysts", &[&thousands(cysts[n])]));
                }
                k.words(pos2(right + 14.0, y), LEFT, t, text(17.0), SOFT);
            }
        }
        let mut y = 206.0;
        let mut to_bank = false;
        if s.alive == 0 {
            k.words(pos2(x, y), LEFT, tr("All life has died. The water lives on."), text(19.0), TROUBLE);
            y += 34.0;
            if k.quiet("bring back", pos2(x, y), LEFT, tr("Bring life back"), 21.0, BONE).clicked() {
                to_bank = true;
            }
            y += 34.0;
        }
        let first = live.first.as_ref().unwrap_or(s);
        let same = s.matter() == first.matter();
        let oxygen = s.air[1] as f32 / (s.air[0] + s.air[1]).max(1) as f32;
        if open || !same {
            for (t, color) in [
                (fill("Born {}   Eaten {}   Starved {}   Old age {}", &[&thousands(s.born), &thousands(s.eaten), &thousands(s.starved), &thousands(s.old)]), SOFT),
                (fill("{} resting in cysts", &[&thousands(s.resting)]), SOFT),
                (fill("Oxygen and carbon dioxide in the air: {} to {}", &[&percent(oxygen), &percent(1.0 - oxygen)]), SOFT),
                if same { (tr("Matter: every atom accounted for").into(), SOFT) } else { (tr("Matter: the count has changed").into(), TROUBLE) },
            ] {
                k.words(pos2(x, y), LEFT, t, text(17.0), color);
                y += 24.0;
            }
        }
        if let Some(t) = &self.trouble {
            k.lines(pos2(x, y), 420.0, t, text(18.0), TROUBLE, Align::Min);
        }
        if to_bank {
            self.go(Page::Bank);
        }
    }

    /// What happened lately, at the top right.
    fn told(&mut self, k: &mut Kit) {
        let mut y = 54.0;
        let right = k.size.x - 48.0;
        for n in self.menus.news.iter().rev() {
            let t = n.at.elapsed().as_secs_f32();
            let a = (t / 0.4).min(1.0) * ((NEWS - t) / 1.5).clamp(0.0, 1.0);
            let drop = (1.0 - (t / 0.4).min(1.0)) * 14.0;
            k.dot(pos2(right - 6.0, y + drop), 6.0, faint(n.color, a));
            let r = k.words(pos2(right - 24.0, y + drop), RIGHT, &n.text, text(21.0), faint(BONE, a));
            k.words(pos2(r.left() - 7.0, y + drop), RIGHT, &n.species, italic(22.0), faint(BONE, a));
            k.words(pos2(right - 24.0, y + 27.0 + drop), RIGHT, clock(n.age), text(18.0), faint(SOFT, a));
            y += 70.0;
        }
    }

    /// The button for heat maps, their list, and what the colours mean.
    fn maps(&mut self, k: &mut Kit) {
        let high = k.size.y;
        let on = self.menus.map > 0;
        if k.act("maps", pos2(312.0, high - 168.0), icons::MAPS, tr("Heat maps"), on).clicked() {
            self.menus.maps = !self.menus.maps;
        }
        let mut y = high - 240.0;
        if on {
            let bar = Rect::from_min_size(pos2(68.0, y - 6.0), vec2(280.0, 12.0));
            let mut m = Mesh::default();
            for (i, c) in HEAT.into_iter().enumerate() {
                let x = bar.left() + bar.width() * i as f32 / (HEAT.len() - 1) as f32;
                m.colored_vertex(pos2(x, bar.top()), c);
                m.colored_vertex(pos2(x, bar.bottom()), c);
                if i > 0 {
                    let b = i as u32 * 2;
                    m.add_triangle(b - 2, b - 1, b);
                    m.add_triangle(b - 1, b + 1, b);
                }
            }
            k.add(m);
            k.words(pos2(68.0, y - 24.0), LEFT, tr("Little"), text(17.0), SOFT);
            k.words(pos2(208.0, y - 24.0), MID, tr(MAPS[self.menus.map]), bold(18.0), BONE);
            k.words(pos2(348.0, y - 24.0), RIGHT, tr("Much"), text(17.0), SOFT);
            y -= 52.0;
        }
        if self.menus.maps {
            // Two columns, so that it also fits on low screens.
            let top = y - 34.0 * 6.0;
            let back = Rect::from_min_max(pos2(56.0, top - 10.0), pos2(368.0, y + 4.0));
            k.solid.push(back);
            k.ui.painter().rect_filled(back, 18.0, faint(INK, 0.86));
            for (n, name) in MAPS.into_iter().enumerate() {
                let at = pos2(68.0 + 150.0 * (n / 6) as f32, top + 34.0 * (n % 6) as f32);
                if k.pill(("map", n), at, tr(name), 18.0, self.menus.map == n).clicked() {
                    self.menus.map = n;
                    self.menus.maps = false;
                }
            }
            // The last place in the list: food itself, with or without a map.
            if k.pill("food", pos2(218.0, top + 34.0 * 4.0), tr("Visible food"), 18.0, !self.menus.clear).clicked() {
                self.menus.clear = !self.menus.clear;
                self.write_settings();
            }
        }
    }

    pub(super) fn speeds(&mut self, k: &mut Kit) {
        let y = k.size.y - 152.0;
        let slow = SLOW.iter().map(|s| (1, *s, format!("{}×", crate::lang::tenths(*s as f32))));
        let names: Vec<(u32, f64, String)> = slow.chain(SPEEDS.iter().map(|s| (s.0, 1.0, format!("{}×", s.0)))).chain([(TURBO, 1.0, tr("Turbo").to_string())]).collect();
        let widths: Vec<f32> = names.iter().map(|n| (k.wide(&n.2, bold(20.0)) + 26.0).max(50.0)).collect();
        // To the right of the round buttons on narrow screens.
        let mut x = (k.size.x / 2.0 - (widths.iter().sum::<f32>() + 72.0) / 2.0).max(706.0);
        let icon = if self.paused { icons::PLAY } else { icons::PAUSE };
        if k.knob("pause", pos2(x + 30.0, y), 30.0, icon, Fill::Solid, if self.paused { tr("Play") } else { tr("Pause") }).clicked() {
            self.paused = !self.paused;
        }
        x += 74.0;
        for ((s, slow, t), wide) in names.into_iter().zip(widths) {
            let r = Rect::from_min_size(pos2(x, y - 22.0), vec2(wide, 44.0));
            let on = self.speed == s && self.slow == slow && !self.paused;
            let mut a = k.press(("speed", s, slow == 1.0, slow < 0.3), r);
            if on {
                k.ui.painter().rect_filled(r, 22.0, BONE);
                k.plain(r.center(), MID, t, bold(20.0), INK);
            } else {
                if a.hovered() {
                    k.ui.painter().rect_filled(r, 22.0, faint(BONE, 0.16));
                }
                k.words(r.center(), MID, t, text(20.0), faint(BONE, 0.92));
            }
            if s == TURBO {
                a = a.on_hover_text(tr("As fast as your graphics card can go, for leaving the world alone. The picture updates 5 times a second."));
            }
            if a.clicked() {
                self.speed = s;
                self.slow = slow;
                self.paused = false;
                self.owed = 0.0;
            }
            x += wide + 2.0;
        }
        self.night_button(k, pos2(x + 28.0, y));
        // Anchored at its right end, so nothing else moves when it changes.
        let right = k.size.x - 158.0;
        let age = self.live.as_ref().map_or(0.0, |l| l.world.age());
        k.words(pos2(right, y - 30.0), RIGHT, clock(age), jost(27.0), BONE);
        let sky = Sky::at(age);
        let season = [tr("spring"), tr("summer"), tr("autumn"), tr("winter")][sky.quarter];
        let date = fill(if sky.night { "Night {}, {}" } else { "Day {}, {}" }, &[&sky.date, &season]);
        k.words(pos2(right, y - 60.0), RIGHT, date, text(18.0), SOFT);
        let slow = !self.paused && self.speed > 1 && self.speed != TURBO && self.real_speed < self.speed as f64 * 0.9;
        let t = if self.speed == TURBO || slow { fill("running at {}×", &[&self.real_speed.round()]) } else { format!("{:.0} fps", self.fps) };
        k.words(pos2(right, y), RIGHT, t, text(19.0), SOFT);
        if self.writer.is_some() {
            k.words(pos2(right, y + 25.0), RIGHT, tr("Saving"), text(17.0), faint(SOFT, 0.7));
        }
    }

    pub(super) fn toggle_follow(&mut self) {
        self.follow = !self.follow && self.live.as_ref().is_some_and(|l| l.selected.is_some());
        if self.page == Page::Cell && self.follow {
            self.go(Page::World);
        }
    }

    /// A ring of tools around the mouse. Each opens to one side, so the hand learns the directions.
    pub(super) fn wheel(&mut self, k: &mut Kit) {
        let Some(at) = self.menus.wheel else { return };
        let mut tools: Vec<(Tool, Icon, &str)> = vec![
            (Tool::Heal, icons::CARE, tr("Heal")),
            (Tool::Breed, icons::BREED, tr("Divide")),
            (Tool::Bank, icons::EDIT, tr("Gene bank")),
            (Tool::Sea, icons::SHAPE, tr("Shape the sea")),
            (Tool::Remove, icons::REMOVE, tr("Remove")),
            (Tool::Picture, icons::PICTURE, tr("Picture")),
            (Tool::Past, icons::HISTORY, tr("History")),
            (Tool::Tree, icons::TREE, tr("Family tree")),
            (Tool::Hide, icons::HIDE, tr("Hide menus")),
        ];
        if self.follow {
            tools.push((Tool::Follow, icons::FOLLOW, tr("Stop following")));
        }
        let whole = k.whole();
        let at = pos2(at.x.clamp(256.0, k.size.x - 256.0), at.y.clamp(256.0, k.size.y - 256.0));
        let a = k.press("wheel", whole).on_hover_cursor(egui::CursorIcon::Default);
        k.ui.painter().rect_filled(whole, 0.0, faint(INK, 0.4));
        let n = tools.len();
        let each = TAU / n as f32;
        let hot = k.mouse().map(|m| m - at).filter(|d| (60.0..290.0).contains(&d.length())).map(|d| ((d.angle() + TAU / 4.0 + each / 2.0).rem_euclid(TAU) / each) as usize % n);
        for (i, (_, icon, name)) in tools.iter().enumerate() {
            let middle = -TAU / 4.0 + i as f32 * each;
            let on = hot == Some(i);
            let (body, words) = if on { (BONE, INK) } else { (faint(INK, 0.94), BONE) };
            const STEPS: u32 = 24;
            let mut m = Mesh::default();
            for s in 0..=STEPS {
                let a = middle + each * (s as f32 / STEPS as f32 - 0.5);
                // The gaps between them are as wide inside as outside.
                let squeeze = |r: f32| (a - middle) * (1.0 - 2.0 * 2.5 / (r * each)) + middle;
                m.colored_vertex(at + way(squeeze(66.0)) * 66.0, body);
                m.colored_vertex(at + way(squeeze(238.0)) * 238.0, body);
                if s > 0 {
                    let b = s * 2;
                    m.add_triangle(b - 2, b - 1, b);
                    m.add_triangle(b - 1, b + 1, b);
                }
            }
            k.add(m);
            let p = at + way(middle) * 156.0;
            k.icon(icon, p - vec2(0.0, 14.0), 30.0, words);
            if k.wide(*name, jost_medium(19.0)) > 112.0 && name.contains(' ') {
                k.lines(p + vec2(0.0, 6.0), 112.0, *name, jost_medium(18.0), words, Align::Center);
            } else {
                let mut size = 19.0;
                while k.wide(*name, jost_medium(size)) > 112.0 {
                    size -= 0.5;
                }
                k.plain(p + vec2(0.0, 20.0), MID, *name, jost_medium(size), words);
            }
        }
        k.dot(at, 58.0, faint(INK, 0.7));
        k.ring(at, 58.0, 2.0, BONE);
        k.icon(icons::CLOSE, at, 32.0, BONE);
        if a.clicked() {
            self.menus.wheel = None;
            match hot.map(|i| tools[i].0) {
                Some(t @ (Tool::Heal | Tool::Breed | Tool::Remove | Tool::Sea)) => {
                    let hand = match t {
                        Tool::Heal => Hand::Heal,
                        Tool::Breed => Hand::Breed,
                        Tool::Sea => Hand::Sea(crate::shape::Shape::Rock),
                        _ => Hand::Remove,
                    };
                    self.menus.brush = Some(Brush::new(hand));
                    if self.page != Page::World {
                        self.go(Page::World);
                    }
                }
                Some(Tool::Bank) => self.go(Page::Bank),
                Some(Tool::Follow) => self.toggle_follow(),
                Some(Tool::Picture) => self.menus.photo = true,
                Some(Tool::Tree) => self.go(Page::Tree),
                Some(Tool::Past) => self.go(Page::Past),
                Some(Tool::Hide) => {
                    self.menus.bare = true;
                    self.tell(tr("Press Tab to see the menus again"), BONE);
                }
                None => {}
            }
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
            _ => 48.0,
        };
        k.note(pos2(k.size.x / 2.0, y), t, *color);
        k.ui.set_opacity(seen);
    }

    /// What the player missed.
    fn away(&mut self, k: &mut Kit) {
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
