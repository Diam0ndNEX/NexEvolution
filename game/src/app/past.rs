//! The history of a world, with saved moments to go back to.
use super::*;
use crate::drops::{paint, Look};
use crate::lang::cells;
use crate::ui::{bold, faint, jost, text, BONE, GOLD, KINDS, LEFT, RIGHT, SOFT, TROUBLE};
use egui::{pos2, vec2, Align, Rect};

impl App {
    pub(super) fn past(&mut self, k: &mut Kit) {
        let Some(live) = &self.live else { return };
        let whole = k.whole();
        k.solid.push(whole);
        k.shade(Rect::from_min_max(whole.min, pos2(k.size.x, k.size.y * 0.4)), [0.5, 0.5, 0.75, 0.75]);
        k.shade(Rect::from_min_max(pos2(0.0, k.size.y * 0.4), pos2(k.size.x, k.size.y * 0.7)), [0.75, 0.75, 0.98, 0.98]);
        k.shade(Rect::from_min_max(pos2(0.0, k.size.y * 0.7), whole.max), [0.98; 4]);
        let now = live.world.age();
        // After going back, there can be saved moments that lie ahead.
        let end = self.moments.last().map_or(now, |m| m.age.max(now)).max(1.0);
        let steps = |age: f64| age * STEPS_PER_SECOND;
        let (wide, high) = (k.size.x, k.size.y);
        let x = |age: f64| ((age / end) as f32 * wide).clamp(9.0, wide - 9.0);
        // The layers can be dragged, and the nearest moment is shown.
        let ground = Rect::from_min_max(pos2(0.0, high - 280.0), whole.max);
        let a = k.ui.interact(ground, egui::Id::unique("scrub"), egui::Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        if let (true, Some(m)) = (a.is_pointer_button_down_on() || a.dragged() || a.clicked(), k.mouse()) {
            let near = self.moments.iter().enumerate().min_by(|a, b| (x(a.1.age) - m.x).abs().total_cmp(&(x(b.1.age) - m.x).abs()));
            self.menus.moment = near.filter(|n| (x(n.1.age) - m.x).abs() < (x(now) - m.x).abs()).map(|n| n.0);
        }
        self.menus.moment = self.menus.moment.filter(|n| *n < self.moments.len());
        let chosen = self.menus.moment.map(|n| self.moments[n].clone());
        let age = chosen.as_ref().map_or(now, |m| m.age);
        let at = x(age);
        let band = Rect::from_min_max(pos2(0.0, high - 190.0), whole.max);
        k.layers(band, &live.history, 0.0, steps(end), 0.95);
        if at < wide - 10.0 {
            k.ui.painter().rect_filled(Rect::from_min_max(pos2(at, high - 194.0), whole.max), 0.0, faint(INK, 0.68));
        }
        // The ages lie at the bottom of the layers, each with its name.
        let age_now = live.ages.iter().rev().find(|a| a.from <= age).copied();
        for a in &live.ages {
            let r = Rect::from_min_max(pos2((a.from / end) as f32 * wide, high - 44.0), pos2((a.to.max(if Some(a) == live.ages.last() { now } else { 0.0 }) / end) as f32 * wide, high));
            let on = Some(*a) == age_now;
            k.ui.painter().rect_filled(r.shrink2(vec2(1.0, 0.0)), 0.0, faint(INK, if on { 0.86 } else { 0.62 }));
            if r.width() > 60.0 {
                k.fitted(r.center(), egui::Align2::CENTER_CENTER, tr(a.name()), 18.0, r.width() - 14.0, if on { GOLD } else { SOFT });
            }
        }
        let mid = at.clamp(320.0, wide - 320.0);
        let y = 392.0 + (high - LEAST.y) * 0.4;
        k.line(vec![pos2(at, high), pos2(at, high - 258.0), pos2(mid, y + 248.0)], 2.5, BONE);
        for (n, m) in self.moments.iter().enumerate() {
            let on = self.menus.moment == Some(n);
            k.dot(pos2(x(m.age), high - 230.0), if on { 10.0 } else { 5.0 }, if on { BONE } else { faint(BONE, 0.55) });
        }
        let present = chosen.is_none();
        k.dot(pos2(x(now), high - 230.0), if present { 10.0 } else { 6.0 }, BONE);

        // That moment as a drop, with its numbers on the side that has room.
        let (counts, alive) = match &chosen {
            None => (live.now.as_ref().map(|n| n.kinds), live.now.as_ref().map_or(0, |n| n.alive)),
            Some(m) => (live.history.iter().min_by_key(|h| h[0].abs_diff(steps(m.age) as u32)).filter(|h| (h[0] as f64 - steps(m.age)).abs() < steps(end) * 0.02 + 60.0).map(|h| [h[1], h[2], h[3], h[4]]), m.alive),
        };
        let strip = live.strip.sea.clone();
        let sea = match &chosen {
            None => Some(strip),
            Some(m) => self.sea_of(&m.path.clone(), &mut false),
        };
        let center = pos2(mid, y);
        if let Some(s) = sea {
            k.add(paint(&s, &s, center, 280.0, Look { turn: 0.0, time: k.time, alpha: k.opacity(), life: if alive > 0 { 1.0 } else { 0.0 }, change: 1.0 }));
        }
        let left = mid > wide * 0.56;
        let (tx, align) = if left { (mid - 310.0, RIGHT) } else { (mid + 310.0, LEFT) };
        if let Some(a) = age_now {
            k.words(pos2(tx, y - 206.0), align, tr(a.name()), jost(28.0), GOLD);
            k.words(pos2(tx, y - 174.0), align, tr(a.why()), text(18.0), SOFT);
        }
        k.words(pos2(tx, y - 118.0), align, if present { tr("Now").to_string() } else { clock(age) }, jost(48.0), BONE);
        let when = chosen.as_ref().map_or_else(|| clock(now), |m| ago(m.when));
        k.words(pos2(tx, y - 80.0), align, when, text(19.0), SOFT);
        k.words(pos2(tx, y - 36.0), align, cells(alive), jost(26.0), BONE);
        for (n, count) in counts.into_iter().flatten().enumerate() {
            let y = y - 4.0 + 26.0 * n as f32;
            let from = if left { tx - 210.0 } else { tx };
            k.dot(pos2(from + 6.0, y), 6.0, KINDS[n]);
            k.words(pos2(from + 23.0, y), LEFT, watch::kind_name(n), text(19.0), BONE);
            k.words(pos2(from + 210.0, y), RIGHT, crate::lang::thousands(count), bold(19.0), BONE);
        }
        let r = Rect::from_min_size(pos2(if left { tx - 300.0 } else { tx }, y + 118.0), vec2(300.0, 64.0));
        let t = match &chosen {
            None => tr("Return to now"),
            Some(m) if m.age > now => tr("Go there"),
            Some(_) => tr("Go back here"),
        };
        let go = k.bar("go back", r, t).clicked();
        if let Some(t) = &self.trouble {
            k.lines(pos2(100.0, 100.0), 600.0, t, text(18.0), TROUBLE, Align::Min);
        }
        k.words(pos2(wide - 56.0, 69.0), RIGHT, tr("The world saves itself every two minutes. The present is saved too, so you can return to it."), text(18.0), SOFT);
        if k.back(tr("History")) || go && present {
            self.go(Page::World);
        } else if let (true, Some(m)) = (go, chosen) {
            self.travel(&m.path);
        }
    }
}
