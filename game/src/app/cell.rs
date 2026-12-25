//! Looking into one cell: how it is, what it is made of, and its chemistry.
use super::*;
use crate::groups::{self, Group};
use crate::types::Type;
use crate::lang::{german, tenths, thousands};
use crate::species::{JOBS, LESSONS, ORGANELLES};
use crate::ui::{bold, faint, icons, italic, jost, text, way, BONE, KINDS, LEFT, RIGHT, SOFT, TROUBLE};
use crate::world::{Cell, PATCH_VOLUME, SALTS_IN_WATER};
use egui::{pos2, vec2, Pos2, Rect};
use std::f32::consts::PI;

/// How large the cell is on the screen, in points.
pub const RADIUS: f32 = 335.0;
/// How far down its middle lies on a screen of this height.
pub fn middle(high: f32) -> f32 {
    high * 0.455
}

/// Which organelle each kind of part belongs to, in the order of parts.wgsl.
const ORGANELLE_OF: [usize; 19] = [5, 6, 99, 13, 12, 7, 2, 99, 9, 8, 11, 10, 14, 99, 99, 16, 99, 99, 22];
/// Organelles that are not single parts lie at the same place in every cell: angle and distance from the middle.
const SPREAD: [(usize, f32, f32, f32); 9] = [
    (0, -0.35, 0.99, 13.0),
    (1, 1.15, 1.03, 13.0),
    (4, 2.75, 0.5, 13.0),
    (15, 0.85, 0.72, 13.0),
    (17, -0.3, 0.68, 13.0),
    (18, 0.55, 0.9, 13.0),
    (19, 2.3, 0.88, 13.0),
    (20, PI, 1.06, 20.0),
    (21, -2.4, 1.1, 18.0),
];
const PUMPS: (usize, f32, f32, f32) = (23, 0.12, 0.97, 13.0);

/// Where the names around the cell stand. They only move when the cell has turned a lot.
#[derive(Default)]
pub struct Labels {
    /// Organelle, whether it stands on the left, and its row.
    list: Vec<(usize, bool, usize)>,
    angle: f32,
    /// What the cell was made of when they were laid out.
    made: Vec<usize>,
}

/// What the first 16 signals of a cell stand for, in the order of life.wgsl.
pub const SENSES: [&str; 16] = [
    "Always on", "Light", "Light to one side", "Light ahead", "Food to one side", "Food ahead", "Prey to one side", "Prey ahead", "Enemy to one side", "Enemy ahead", "Energy", "Touch", "Sugar", "Food here", "Inner clock", "Chance",
];
/// The senses in signals 32 to 42.
pub const MORE_SENSES: [&str; 13] = ["Warmth", "Salt", "Sourness", "Oxygen", "Movement nearby", "Up to one side", "Up ahead", "Own kind", "Flashes", "Broken DNA", "Stress", "Smell of its kind", "Its kind to one side"];
/// What signals 20 to 31 make a cell do.
pub const DEEDS: [&str; 12] = ["Alarm", "Stretch", "Smell", "Flash", "Sink", "Grip", "Grow", "Rest", "Swim", "Turn", "Eat", "Divide"];

/// The name of a signal: a sense, something the cell does, or a thought of its own.
pub(super) fn signal_name(n: usize) -> &'static str {
    match n {
        0..16 => tr(SENSES[n]),
        20..32 => tr(DEEDS[n - 20]),
        32..45 => tr(MORE_SENSES[n - 32]),
        _ => tr("Own signal"),
    }
}

pub fn percent(v: f32) -> String {
    format!("{:.0}{}", v * 100.0, sign())
}
/// The same with one decimal, for small shares.
pub(super) fn fine_percent(v: f32) -> String {
    format!("{}{}", tenths(v * 100.0), sign())
}
/// German puts a space before the percent sign.
fn sign() -> &'static str {
    if german() { "\u{a0}%" } else { "%" }
}

pub(super) fn live_name(live: Option<&Live>) -> Option<String> {
    live?.world.tale.pet.as_ref().map(|p| p.name.clone())
}

impl App {
    pub(super) fn look_inside(&mut self, k: &mut Kit) {
        let Some(close) = self.live.as_ref().filter(|l| l.selected.is_some()).and_then(|l| l.looked_at.clone()) else {
            if self.next.is_none() {
                self.go(Page::World);
            }
            return;
        };
        let (wide, high) = (k.size.x, k.size.y);
        // The neighbours step back, so the words stay easy to read.
        k.around(pos2(wide / 2.0, middle(high)), RADIUS * 1.12, RADIUS * 1.5, 0.8);
        k.shade(Rect::from_min_size(Pos2::ZERO, vec2(540.0, high)), [0.9, 0.0, 0.0, 0.9]);
        k.shade(Rect::from_min_size(pos2(wide - 580.0, 0.0), vec2(580.0, high)), [0.0, 0.9, 0.9, 0.0]);
        k.shade(Rect::from_min_max(pos2(0.0, high - 210.0), pos2(wide, high)), [0.0, 0.0, 0.94, 0.94]);
        let live = self.live.as_ref().unwrap();
        let end = live.history.last().map_or(1.0, |h| h[0] as f64);
        k.layers(Rect::from_min_max(pos2(0.0, high - 34.0), pos2(wide, high)), &live.history, 0.0, end, 0.75);
        let c = &close.cell;
        // Where the cell is on the screen, from the same numbers as the picture.
        let g = self.gfx.as_ref().unwrap();
        let hold = self.hold.unwrap_or_default();
        let scale = self.zoom / g.point();
        let at = k.mid() - vec2(hold[0], hold[1]) * scale;
        let radius = c.radius * scale;
        // The names wait until the camera has arrived.
        let seen = k.opacity();
        let there = 1.0 - ((at - pos2(wide / 2.0, middle(high))).length() / 60.0 + (radius / RADIUS - 1.0).abs() * 6.0).clamp(0.0, 1.0);
        k.ui.set_opacity(seen * there);
        match self.menus.tab {
            0 => self.life(k, &close),
            1 => self.organelles(k, c, at, radius),
            3 => self.genes(k, &close),
            4 => self.story(k, &close),
            _ => chemistry(k, &close),
        }
        k.ui.set_opacity(seen);

        let line = self.live.as_ref().and_then(|l| l.world.tree.lines.iter().find(|l| l.slot == c.species)).map_or("?", |l| l.name()).to_string();
        // A pet has a name of its own.
        let pet = self.is_pet().then(|| live_name(self.live.as_ref())).flatten();
        let line = pet.unwrap_or(line);
        let kind = close.genes.kind as usize % 4;
        let name = k.wide(&line, italic(50.0));
        let back = k.press("back", Rect::from_min_size(pos2(46.0, 36.0), vec2(name + 64.0, 64.0)));
        k.icon(icons::BACK, pos2(71.0, 70.0), 30.0, BONE);
        k.words(pos2(100.0, 68.0), LEFT, &line, italic(50.0), BONE);
        k.dot(pos2(108.0, 119.0), 6.0, KINDS[kind]);
        k.words(pos2(124.0, 119.0), LEFT, fill("{}, generation {}, {} old", &[&tr(Group::of(&groups::remembered(c.food), &close.genes).name()), &thousands(c.generation), &clock(c.age as f64)]), text(20.0), BONE);
        let b = c.body().max(1) as f32;
        let food = super::meals::eating(self.live.as_ref().unwrap(), &close);
        let doing = if c.rest > 0.0 {
            tr("Resting in a cyst until food comes")
        } else if c.divide > 0.0 {
            tr("Dividing")
        } else if c.atp <= b * 0.02 {
            tr("Starving")
        } else if let Some(food) = &food {
            food
        } else if c.thrust > 0.4 {
            tr("Swimming")
        } else {
            tr("Drifting")
        };
        let r = k.words(pos2(102.0, 147.0), LEFT, format!("{doing}  \u{b7}  "), text(19.0), SOFT);
        // What type of cell it is. The reasons show when the mouse rests on it.
        let r = k.words(pos2(r.right(), 147.0), LEFT, tr(Type::of(&close.genes).name()), text(19.0), BONE);
        k.ui.interact(r.expand(4.0), egui::Id::unique("type of cell"), egui::Sense::hover()).on_hover_text(Type::why(&close.genes).join("\n"));
        // Further left than the name, so that long words don't reach the ring.
        let mut x = 60.0;
        k.glow(pos2(290.0, 190.0), vec2(480.0, 84.0), faint(INK, 0.95), Color32::TRANSPARENT);
        for (n, t) in [tr("Life"), tr("Organelles"), tr("Chemistry"), tr("Genes"), tr("Story")].into_iter().enumerate() {
            let on = self.menus.tab == n;
            let w = k.wide(t, jost(18.5));
            let a = k.press(("tab", n), Rect::from_min_size(pos2(x - 8.0, 170.0), vec2(w + 16.0, 44.0)));
            k.words(pos2(x, 190.0), LEFT, t, jost(18.5), if on || a.hovered() { BONE } else { SOFT });
            if on {
                k.line(vec![pos2(x, 209.0), pos2(x + w, 209.0)], 2.0, BONE);
            }
            if a.clicked() {
                self.menus.tab = n;
            }
            x += w + 14.0;
        }
        if self.menus.tab != 3 {
            self.deeds(k);
        }
        if back.clicked() {
            self.go(Page::World);
        }
        if there > 0.9 && self.menus.tab != 3 {
            self.lesson(k, &close.cell, at, radius);
        }
    }

    /// What has happened to it since the player looked at it.
    fn story(&mut self, k: &mut Kit, close: &Closeup) {
        let live = self.live.as_ref().unwrap();
        let tale = &live.world.tale;
        let Some(l) = tale.lives.iter().rev().find(|l| l.slot == close.slot && !l.over) else { return };
        k.words(pos2(102.0, 256.0), LEFT, super::book::summary(l), text(19.0), SOFT);
        super::book::tell_story(k, &live.world.tree, l, pos2(94.0, 300.0), k.size.y - 240.0);
        let line = l.line as usize;
        if k.quiet("its species", pos2(k.size.x - 48.0, 78.0), RIGHT, tr("Its species in the field book"), 20.0, BONE).clicked() {
            self.open_species(line);
        }
    }

    /// Every place of every organelle that this cell has, with its size on the screen.
    fn spots(&self, c: &Cell, at: Pos2, radius: f32) -> Vec<Vec<(Pos2, f32)>> {
        let on = |p: [f32; 2]| at + vec2(p[0], p[1]) * radius;
        let mut spots: Vec<Vec<(Pos2, f32)>> = vec![Vec::new(); 24];
        let parts = self.live.as_ref().map(|l| &l.parts[..]).unwrap_or_default();
        for p in parts.iter().filter(|p| p.fade > 0.3) {
            let o = ORGANELLE_OF.get(p.kind as usize).copied().unwrap_or(99);
            if o < 24 {
                spots[o].push((on(p.at), p.size * radius));
            }
            if o == 2 && p.seed >> 31 == 1 {
                let m = way(p.angle + c.angle);
                let d = [0.26 * m.x + 0.22 * m.y, 0.26 * m.y - 0.22 * m.x];
                spots[3].push((on([p.at[0] + d[0] * p.size, p.at[1] + d[1] * p.size]), p.size * radius * 0.33));
            }
        }
        for (o, a, r, size) in SPREAD.into_iter().chain([PUMPS]) {
            spots[o].push((at + way(a + c.angle) * r * radius, size));
        }
        spots
    }

    /// Tells about the part under the mouse: its name, its job, and what is known about it in real cells.
    fn lesson(&mut self, k: &mut Kit, c: &Cell, at: Pos2, radius: f32) {
        let Some(m) = k.mouse().filter(|m| !k.solid.iter().any(|r| r.contains(*m))) else { return };
        let away = (m - at).length() / radius;
        if away > 1.3 {
            return;
        }
        let spots = self.spots(c, at, radius);
        // The smallest part under the mouse, since small ones lie on top of large ones.
        let hit = (0..24)
            .filter(|o| c.org[*o] > 0)
            .flat_map(|o| spots[o].iter().map(move |s| (o, s.0, s.1)))
            .filter(|(_, p, size)| p.distance(m) < size.max(9.0))
            .min_by(|a, b| a.2.total_cmp(&b.2));
        let skin = if c.org[1] > 0 && away > 1.0 { 1 } else { 0 };
        let Some((o, ring)) = hit.map(|h| (h.0, Some((h.1, h.2)))).or(((0.94..1.05).contains(&away)).then_some((skin, None))) else { return };
        self.menus.organelle = o;
        if let Some((p, size)) = ring {
            k.ring(p, size + 5.0, 2.8, BONE);
        }
        let wide = 380.0;
        let words = |t: &'static str, size: f32| egui::text::LayoutJob::simple(t.into(), text(size), BONE, wide);
        let (job, more) = (k.ui.painter().layout_job(words(tr(JOBS[o]), 19.0)), k.ui.painter().layout_job(words(tr(LESSONS[o]), 17.0)));
        let high = 52.0 + job.size().y + 10.0 + more.size().y + 18.0;
        let x = if m.x + 30.0 + wide + 40.0 > k.size.x { m.x - 30.0 - wide - 40.0 } else { m.x + 30.0 };
        let r = Rect::from_min_size(pos2(x, (m.y - 40.0).clamp(20.0, k.size.y - high - 20.0)), vec2(wide + 40.0, high));
        k.ui.painter().rect_filled(r, 22.0, faint(INK, 0.95));
        k.plain(r.min + vec2(20.0, 28.0), LEFT, tr(ORGANELLES[o]), jost(26.0), BONE);
        let y = r.top() + 52.0;
        k.ui.painter().galley(pos2(r.left() + 20.0, y), job.clone(), BONE);
        k.ui.painter().galley_with_override_text_color(pos2(r.left() + 20.0, y + job.size().y + 10.0), more, SOFT);
    }

    fn life(&self, k: &mut Kit, close: &Closeup) {
        let c = &close.cell;
        let b = c.body().max(1) as f32;
        let at = pos2(k.size.x / 2.0, middle(k.size.y));
        const R: f32 = 430.0;
        // Four arcs around the body, each filling away from the side where its number stands.
        let values = [
            (tr("Energy (ATP)"), c.atp / b, 1.03, 1.46, vec2(-424.0, -196.0), RIGHT),
            (tr("Health"), c.health, 1.97, 1.54, vec2(424.0, -196.0), LEFT),
            (tr("Growth"), b / close.genes.size.max(1.0), 0.97, 0.64, vec2(-414.0, 206.0), RIGHT),
            (tr("DNA copied"), (c.dna - close.genes.genome()).max(0) as f32 / close.genes.genome() as f32, 0.03, 0.36, vec2(396.0, 206.0), LEFT),
        ];
        for (name, v, from, to, place, align) in values {
            let v = v.clamp(0.0, 1.0);
            k.arc(at, R, from * PI, to * PI, 9.0, faint(BONE, 0.2));
            if v > 0.004 {
                k.arc(at, R, from * PI, (from + (to - from) * v) * PI, 9.0, BONE);
            }
            k.words(at + place, align, percent(v), jost(40.0), BONE);
            k.words(at + place + vec2(0.0, 37.0), align, name, text(20.0), BONE);
        }
        let right = k.size.x - 48.0;
        let voltage = format!("{:.0} mV", c.voltage).replace('-', "\u{2212}");
        for (n, (name, v)) in [(tr("Water inside"), percent(c.volume / b)), (tr("Voltage"), voltage), (tr("Peroxide"), fine_percent(c.peroxide / b)), (tr("Broken DNA"), percent(c.harm.min(1.0))), (tr("Venom inside"), percent(c.venom.min(1.0)))].into_iter().enumerate() {
            let y = 52.0 + 29.0 * n as f32;
            k.words(pos2(right - 222.0, y), LEFT, name, text(19.0), BONE);
            k.words(pos2(right, y), RIGHT, v, bold(19.0), BONE);
        }
        self.brain(k, close, false);
    }

    /// The cell's own network: what it senses on the left, and what it does with that on the right.
    /// `large` is for the screen where there is more room for it.
    pub(super) fn brain(&self, k: &mut Kit, close: &Closeup, large: bool) {
        let right = k.size.x;
        let (x0, x1) = (right - if large { 300.0 } else { 206.0 }, right - 132.0);
        let top = middle(k.size.y) - if large { 190.0 } else { 150.0 };
        let (gap, far) = if large { (18.0, 31.0) } else { (15.6, 27.0) };
        // All senses stand in one row, the later ones below the first.
        const ROWS: usize = SENSES.len() + MORE_SENSES.len();
        let sense = |n: usize| if n < 16 { n } else { n - 16 };
        k.words(pos2(right - 48.0, top - 84.0), RIGHT, tr("How it decides"), jost(26.0), BONE);
        k.words(pos2(right - 48.0, top - 57.0), RIGHT, tr("Senses in, decisions out"), text(17.0), SOFT);
        let s = &close.signals;
        // The strongest messages at this moment flow, the others are thin threads.
        let force = |l: &(usize, usize, f32)| (l.2 * s[l.0]).abs();
        let mut links: Vec<_> = close.links.iter().filter(|l| !(16..32).contains(&l.0) && l.1 >= 16).copied().collect();
        links.sort_by(|a, b| force(a).total_cmp(&force(b)));
        let strong = links.len().saturating_sub(9);
        let dot = |n: usize| if (16..32).contains(&n) { pos2(x1, top + (n - 16) as f32 * far) } else { pos2(x0, top + sense(n) as f32 * gap) };
        for (i, l) in links.iter().enumerate() {
            let (a, b) = (dot(l.0), dot(l.1));
            let f = force(l);
            let color = if l.2 < 0.0 { TROUBLE } else { BONE };
            let points: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let t = i as f32 / 14.0;
                    pos2(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t * t * (3.0 - 2.0 * t))
                })
                .collect();
            if i >= strong && f > 0.15 {
                k.flow(&points, 1.7, faint(color, 0.35 + f));
            } else {
                k.line(points, 1.0, faint(color, 0.13));
            }
        }
        for n in 0..16 + ROWS {
            let (p, v) = (dot(n), s[n]);
            let r = if (16..32).contains(&n) { 8.0 } else { 6.5 };
            k.dot(p, r, Color32::from_rgb(11, 31, 44));
            k.ring(p, r, 1.0, faint(BONE, 0.35));
            k.dot(p, r * v.abs().sqrt().min(1.0), if v < 0.0 { TROUBLE } else { BONE });
            if !(16..32).contains(&n) {
                k.words(p - vec2(13.0, 0.0), RIGHT, signal_name(n), text(13.5), faint(SOFT, 0.45 + 0.55 * v.abs().min(1.0)));
            }
        }
        for n in 20..32 {
            k.words(dot(n) + vec2(15.0, 0.0), LEFT, signal_name(n), bold(16.0), faint(BONE, 0.55 + 0.45 * s[n].abs().min(1.0)));
        }
    }

    fn organelles(&mut self, k: &mut Kit, c: &Cell, at: Pos2, radius: f32) {
        let spots = self.spots(c, at, radius);
        let made: Vec<usize> = (0..24).filter(|o| c.org[*o] > 0 && !spots[*o].is_empty()).collect();
        let turned = {
            let d = (c.angle - self.menus.labels.angle).rem_euclid(2.0 * PI);
            d.min(2.0 * PI - d) > 0.7
        };
        if made != self.menus.labels.made || turned {
            // Half of the names go left and half go right, in the order in which their lines leave the cell.
            let mut all: Vec<usize> = made.clone();
            let edge = |o: usize, left: bool| spots[o].iter().map(|s| s.0).min_by(|a, b| if left { a.x.total_cmp(&b.x) } else { b.x.total_cmp(&a.x) }).unwrap();
            all.sort_by(|a, b| edge(*a, true).x.total_cmp(&edge(*b, true).x));
            let mut list = Vec::new();
            for (left, side) in [(true, &all[..all.len() / 2]), (false, &all[all.len() / 2..])] {
                let mut side = side.to_vec();
                side.sort_by(|a, b| edge(*a, left).y.total_cmp(&edge(*b, left).y));
                list.extend(side.into_iter().enumerate().map(|(row, o)| (o, left, row)));
            }
            self.menus.labels = Labels { list, angle: c.angle, made };
        }
        let list = self.menus.labels.list.clone();
        if !list.iter().any(|l| l.0 == self.menus.organelle) {
            self.menus.organelle = list.iter().map(|l| l.0).find(|o| *o == 8).or(list.first().map(|l| l.0)).unwrap_or(0);
        }
        let most = c.org.iter().copied().max().unwrap_or(1).max(1) as f32;
        for (o, left, row) in list.iter().copied() {
            let rows = list.iter().filter(|l| l.1 == left).count() as f32;
            // The left side begins below the name of the cell.
            let (top, low) = if left { (270.0, 850.0) } else { (90.0, 850.0) };
            let gap = ((low - top) / rows).min(52.0);
            let start = if left { top + 20.0 } else { (top + low - gap * rows) / 2.0 };
            let y = start + gap * (row as f32 + 0.5) + (k.size.y - LEAST.y) * 0.4;
            let id = egui::Id::unique(("label", o));
            let y = k.ui.ctx().animate_value_with_time(id.with("y"), y, 0.5);
            let x = if left { k.size.x / 2.0 - 470.0 } else { k.size.x / 2.0 + 490.0 };
            let side = if left { -1.0 } else { 1.0 };
            let align = if left { RIGHT } else { LEFT };
            let hot = self.menus.organelle == o;
            let strong = k.ui.ctx().animate_bool_with_time(id.with("hot"), hot, 0.15);
            let color = faint(BONE, 0.8 + 0.2 * strong);
            let count = thousands(c.org[o].max(0) as u32);
            let name = tr(ORGANELLES[o]);
            let wide = k.wide(name, text(20.0)) + k.wide(&count, text(20.0)) + 46.0;
            let r = Rect::from_center_size(pos2(x + side * wide / 2.0, y), vec2(wide + 16.0, gap.min(42.0)));
            if k.press(("organelle", o), r).hovered() {
                self.menus.organelle = o;
            }
            k.gauge(pos2(x + side * 11.0, y), 8.5, c.org[o] as f32 / most);
            let n = k.words(pos2(x + side * 33.0, y), align, name, text(20.0), color);
            let end = if left { n.left() } else { n.right() };
            k.words(pos2(end + side * 11.0, y), align, count, text(20.0), faint(SOFT, 0.8 + 0.2 * strong));
            // The nearest one of its places gets the line, and all of them a ring while it is chosen.
            let Some((p, size)) = spots[o].iter().copied().min_by(|a, b| (a.0.x * -side).total_cmp(&(b.0.x * -side))) else { continue };
            let from = pos2(x - side * 12.0, y);
            let knee = from - vec2(side * 24.0, 0.0);
            let stop = p + (knee - p).normalized() * (size + 5.0) * strong;
            k.line(vec![from, knee, stop], 1.2 + 1.2 * strong, faint(BONE, 0.5 + 0.5 * strong));
            if hot {
                for (p, size) in &spots[o] {
                    k.ring(*p, size + 5.0, 2.8, faint(BONE, strong));
                }
            } else {
                k.dot(p, 3.5, BONE);
            }
        }
        k.note(pos2(k.size.x / 2.0, k.size.y - 186.0), tr(JOBS[self.menus.organelle]), BONE);
    }
}

/// Stands for the water around the cell.
const SEA: Color32 = Color32::from_rgb(92, 160, 190);

fn chemistry(k: &mut Kit, close: &Closeup) {
    let c = &close.cell;
    let low = (k.size.y - LEAST.y) * 0.4;
    let size = |v: i32| 5.0 + (v.max(0) as f32).sqrt().min(22.0) * 0.95;
    let number = |v: i32| thousands(v.max(0) as u32);
    // One thing turning into the next, from top to bottom.
    let chain = |k: &Kit, x: f32, y: f32, step: f32, color: Color32, left: bool, list: &[(&str, i32, Option<String>)]| {
        for n in 1..list.len() {
            k.flow(&[pos2(x, y + step * (n - 1) as f32), pos2(x, y + step * n as f32)], 2.0, faint(color, 0.75));
        }
        for (n, (name, v, own)) in list.iter().enumerate() {
            let p = pos2(x, y + step * n as f32);
            k.dot(p, size(*v), color);
            let (tx, align) = if left { (x - 40.0, RIGHT) } else { (x + 40.0, LEFT) };
            k.words(pos2(tx, p.y - 9.0), align, *name, text(21.0), BONE);
            k.words(pos2(tx, p.y + 14.0), align, own.clone().unwrap_or_else(|| number(*v)), text(17.0), SOFT);
        }
    };
    let plant = c.org[9] > 0 || close.genes.skin_light > 0.0;
    let x = k.size.x / 2.0 - 500.0;
    k.words(pos2(x + 22.0, 316.0 + low), RIGHT, tr("Fuel"), jost(26.0), BONE);
    let first = if plant { (tr("Light"), (c.light * 300.0) as i32, Some(percent(c.light.min(1.0)))) } else { (tr("Food"), c.gut_c, None) };
    chain(k, x, 372.0 + low, 88.0, KINDS[1], true, &[first, (tr("Sugar"), c.sugar, None), (tr("Pyruvate"), c.pyruvate, None), (tr("Energy (ATP)"), c.atp as i32, None)]);
    for (n, (name, v)) in [(tr("Starch"), c.starch), (tr("Fat"), c.lipid), (tr("Lactate"), c.lactate), (tr("Phosphate"), c.phosphate), (tr("Ammonium"), c.ammonium), (tr("Iron"), c.iron), (tr("Damaged proteins"), c.waste)].into_iter().enumerate() {
        let y = 714.0 + low + 30.0 * n as f32;
        let r = k.words(pos2(x + 22.0, y), RIGHT, number(v), bold(19.0), BONE);
        k.words(pos2(r.left().min(x - 14.0) - 10.0, y), RIGHT, name, text(19.0), SOFT);
    }
    let x = k.size.x / 2.0 + 502.0;
    k.words(pos2(x - 22.0, 64.0 + low), LEFT, tr("DNA to protein"), jost(26.0), BONE);
    chain(k, x, 118.0 + low, 74.0, KINDS[2], false, &[(tr("Nucleotides"), c.nucleo, None), (tr("RNA"), c.mrna, None), (tr("Amino acids"), c.amino, None), (tr("New proteins"), c.raw, None), (tr("Folded"), c.folded, None), (tr("In vesicles"), c.packed, None)]);
    // How much of each there is in one unit of the cell's water, and of the water around it.
    let y = 572.0 + low;
    k.words(pos2(x - 22.0, y), LEFT, tr("Salts and gases"), jost(26.0), BONE);
    let inside = [c.na, c.k, c.o2, c.co2].map(|v| v.max(0) as f32 / c.volume.max(1.0));
    let outside = SALTS_IN_WATER.map(|n| close.water[n].max(0) as f32 / PATCH_VOLUME);
    let most = inside.iter().chain(&outside).copied().fold(0.01, f32::max);
    let names = [tr("Sodium"), tr("Potassium"), tr("Oxygen"), "CO\u{2082}"];
    for n in 0..4 {
        let y = y + 48.0 + 46.0 * n as f32;
        k.words(pos2(x - 22.0, y), LEFT, names[n], text(20.0), BONE);
        for (dy, v, color) in [(-9.0, inside[n], BONE), (3.0, outside[n], SEA)] {
            let r = Rect::from_min_size(pos2(x + 88.0, y + dy), vec2((v / most * 150.0).max(3.0), 8.0));
            k.ui.painter().rect_filled(r, 4.0, color);
        }
    }
    let y = y + 48.0 + 46.0 * 4.0 + 4.0;
    let mut at = x - 22.0;
    for (t, color) in [(tr("In the cell"), BONE), (tr("In the water"), SEA)] {
        k.ui.painter().rect_filled(Rect::from_min_size(pos2(at, y - 4.0), vec2(22.0, 8.0)), 4.0, color);
        at = k.words(pos2(at + 30.0, y), LEFT, t, text(17.0), SOFT).right() + 20.0;
    }
}
