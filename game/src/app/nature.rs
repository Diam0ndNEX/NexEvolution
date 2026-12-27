//! What the sea does by itself, in words: news, the history, the search and the choices for a new world.
use crate::planet::Planet;
use super::*;
use crate::happen::{self, say, Happen};
use crate::land::{ABOUT_LANDS, ABOUT_WONDERS, LANDS, WONDERS};
use crate::map::{Form, Size, Wish, ABOUT, AREAS};
use crate::nature::Wild;
use crate::world::DAY;
use crate::ui::{bold, faint, jost, text, BONE, GOLD, LEFT, RIGHT, SOFT};
use egui::{pos2, vec2, Align, Rect};

/// What happened, in a few words.
pub(super) fn deed(what: u32) -> &'static str {
    if let Some((_, h)) = Happen::of(what) {
        return say(if tree::is_call(what) { h.called } else { h.deed });
    }
    match what {
        tree::ERUPTION => tr("An undersea volcano erupts"),
        tree::PASS_SHUT => tr("An earthquake closes the way between two basins"),
        tree::PASS_OPEN => tr("An earthquake opens a new way between two basins"),
        tree::VENT => tr("A hot vent goes out, and another one opens"),
        tree::ICE_AGE => tr("An ice age begins"),
        tree::WARM_AGE => tr("A warm age begins"),
        tree::AGE_OVER => tr("The climate is back to normal"),
        tree::SLIDE => tr("A slope breaks loose, and mud rushes into the deep"),
        tree::FLIP => tr("The magnetic poles change places"),
        tree::CALL_STORM => tr("You call up a storm"),
        tree::CALL_ERUPTION => tr("You wake an undersea volcano"),
        tree::CALL_QUAKE => tr("You make the ground shake, and the way through a mountain changes"),
        tree::CALL_SLIDE => tr("You break a slope loose"),
        tree::CALL_ICE => tr("You begin an ice age"),
        tree::CALL_WARM => tr("You begin a warm age"),
        tree::CALL_METEOR => tr("You send a meteor"),
        tree::GIANT => tr("A dead giant sinks down from the open ocean"),
        tree::HATCH => tr("Spores that slept in the mud for ages hatch"),
        _ => tr("A meteor hits the sea"),
    }
}
pub(super) fn deed_color(what: u32) -> Color32 {
    if let Some((_, h)) = Happen::of(what) {
        return Color32::from_rgb(h.color[0], h.color[1], h.color[2]);
    }
    match what {
        tree::ERUPTION | tree::METEOR | tree::CALL_ERUPTION | tree::CALL_METEOR => Color32::from_rgb(232, 116, 62),
        tree::FLIP => Color32::from_rgb(120, 214, 160),
        tree::CALL_STORM => Color32::from_rgb(150, 158, 206),
        tree::ICE_AGE | tree::CALL_ICE => Color32::from_rgb(150, 202, 232),
        tree::WARM_AGE | tree::AGE_OVER | tree::CALL_WARM => GOLD,
        _ => Color32::from_rgb(178, 152, 128),
    }
}
/// How much an event counts next to the size of a species, where there is no room for all.
pub(super) fn deed_weight(what: u32) -> u32 {
    match what {
        tree::METEOR => u32::MAX,
        tree::ICE_AGE | tree::WARM_AGE | tree::CALL_ICE | tree::CALL_WARM => 50_000,
        tree::PASS_SHUT | tree::PASS_OPEN | tree::CALL_QUAKE => 900,
        tree::FLIP => 20_000,
        tree::HATCH => 5_000,
        tree::HAPPEN.. => 1_500,
        tree::ERUPTION | tree::SLIDE | tree::CALL_ERUPTION | tree::CALL_SLIDE | tree::CALL_STORM => 500,
        _ => 100,
    }
}
/// What the player can call up, in the order of the powers.
pub const CALLS: [u32; 7 + happen::ALL.len()] = {
    let mut all = [tree::CALL_STORM; 7 + happen::ALL.len()];
    let old = [tree::CALL_STORM, tree::CALL_METEOR, tree::CALL_ERUPTION, tree::CALL_QUAKE, tree::CALL_SLIDE, tree::CALL_ICE, tree::CALL_WARM];
    let mut n = 0;
    while n < all.len() {
        all[n] = if n < 7 { old[n] } else { tree::calling(n - 7) };
        n += 1;
    }
    all
};
/// Calls that change the whole sea, so that there is no place to choose.
pub(super) fn for_all(call: u32) -> bool {
    matches!(call, tree::CALL_STORM | tree::CALL_ICE | tree::CALL_WARM) || Happen::of(call).is_some_and(|h| h.1.whole)
}
/// The name of a call, and what it does.
pub(super) fn call_words(call: u32) -> (&'static str, &'static str) {
    if let Some((_, h)) = Happen::of(call) {
        return (say(h.name), say(h.about));
    }
    match call {
        tree::CALL_STORM => (tr("Storm"), tr("Wind and waves stir the sea, bring food up from below and throw cells about")),
        tree::CALL_METEOR => (tr("Meteor"), tr("Click where a stone from the sky shall fall. It brings metals and simple food, and its dust hides the sun")),
        tree::CALL_ERUPTION => (tr("Eruption"), tr("Click near a volcano to wake it. Lava makes it grow, and its heat and minerals feed the deep")),
        tree::CALL_QUAKE => (tr("Earthquake"), tr("Click near a mountain between two basins. The ground shakes, and one way through it closes while another opens")),
        tree::CALL_SLIDE => (tr("Landslide"), tr("A slope breaks loose and buries what lies below. Each slope falls only once")),
        tree::CALL_ICE => (tr("Ice age"), tr("For about eight days, ice spreads over the surface and it grows cold")),
        _ => (tr("Warm age"), tr("For about eight days, the ice draws back and the sea grows warm")),
    }
}
/// What a call does, with what is good and what is bad about it.
pub(super) fn call_about(call: u32) -> String {
    if let Some((_, h)) = Happen::of(call) {
        return happen::about(h);
    }
    let name = match call {
        tree::CALL_STORM => "Storm",
        tree::CALL_METEOR => "Meteor",
        tree::CALL_ERUPTION => "Eruption",
        tree::CALL_QUAKE => "Earthquake",
        tree::CALL_SLIDE => "Landslide",
        tree::CALL_ICE => "Ice age",
        _ => "Warm age",
    };
    std::iter::once(call_words(call).1.to_string()).chain(crate::why::lines(name).map(|l| l.0)).collect::<Vec<_>>().join("\n")
}
pub(super) fn call_icon(call: u32) -> crate::ui::icons::Icon {
    use crate::ui::icons::*;
    if let Some((i, _)) = Happen::of(call) {
        // Its length is that of the list of events, so that nobody can add one without an icon.
        const ICONS: [Icon; happen::ALL.len()] = [HEAT, COOL, OXYGEN, SOUR, WIND, FEED, SUN, VIRUS, GRAIN, SEA, ICE, SUN, VENT, FEED, STORM, SEA, GRAIN, WIND, HEAT, VENT, STORM, WIND, VENT, OXYGEN, FEED, VIRUS, SALT, SALT];
        return ICONS[i];
    }
    match call {
        tree::CALL_STORM => STORM,
        tree::CALL_METEOR => METEOR,
        tree::CALL_ERUPTION => VENT,
        tree::CALL_QUAKE => QUAKE,
        tree::CALL_SLIDE => SLIDE,
        tree::CALL_ICE => ICE,
        _ => SUN,
    }
}

/// What the player can choose beside the drop.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Side {
    #[default]
    Areas,
    Lands,
    Wonders,
    Shape,
}

/// The moon as it looks tonight. 0 is a new moon and 0.5 a full one.
pub(super) fn moon(k: &mut Kit, at: egui::Pos2, r: f32, phase: f32) {
    use std::f32::consts::{PI, TAU};
    k.dot(at, r, faint(BONE, 0.16));
    // The lit half ends at the edge on one side and at the shadow on the other.
    let (side, bend) = (if phase < 0.5 { 1.0 } else { -1.0 }, (phase * TAU).cos());
    let mut m = egui::Mesh::default();
    for n in 0..=24 {
        let a = PI * n as f32 / 24.0;
        for x in [a.sin() * side, a.sin() * side * bend] {
            m.colored_vertex(at + vec2(x, -a.cos()) * r, BONE);
        }
        if n > 0 {
            let b = n * 2;
            m.add_triangle(b - 2, b - 1, b);
            m.add_triangle(b - 1, b + 1, b);
        }
    }
    k.add(m);
}

impl App {
    /// Whether this sea has a place for a call, and why not.
    fn no_place(&self, call: u32) -> Option<&'static str> {
        let w = &self.live.as_ref()?.world;
        if w.may_call(call) {
            return None;
        }
        Some(match call {
            tree::CALL_ERUPTION => tr("This sea has no volcano"),
            tree::CALL_QUAKE => tr("This sea has no mountains between basins"),
            tree::CALL_SLIDE => tr("No slope is left in this sea that could fall"),
            _ => tr("This sea was made without events"),
        })
    }
    /// Lets something happen in the sea, at `x` from 0 to 1. Returns whether it will.
    pub(super) fn call_up(&mut self, call: u32, x: f32) -> bool {
        if let Some(why) = self.no_place(call) {
            self.tell(why, SOFT);
            return false;
        }
        self.live.as_mut().is_some_and(|l| l.world.call_up(call, x))
    }
    /// The player picks a call among the powers: either it happens at once, or a place has to be chosen first.
    pub(super) fn pick_call(&mut self, call: u32) {
        if for_all(call) {
            let x = self.live.as_ref().map_or(0.0, |l| self.center[0] / l.world.size[0]);
            self.call_up(call, x);
        } else if let Some(why) = self.no_place(call) {
            self.tell(why, SOFT);
        } else {
            self.hold_brush(powers::Hand::Call(call));
        }
    }
    /// Shows a place in the sea, given from 0 to 1 across and down.
    pub(super) fn go_to(&mut self, at: [f32; 2]) {
        let (Some(live), Some(g)) = (&self.live, &self.gfx) else { return };
        let size = live.world.size;
        self.center = [at[0] * size[0], at[1] * size[1]];
        self.goal = self.goal.max(g.config.width as f32 / size[0] * 4.0);
        self.follow = false;
        if self.page != Page::World {
            self.go(Page::World);
        }
    }

    /// The choices beside the drop in "New world". Returns whether the sea has to be made again.
    pub(super) fn sea_choices(&mut self, k: &mut Kit, center: egui::Pos2, half: f32, turn: f32, grown: f32) -> bool {
        let (mid, low) = (center.x, center.y - 394.0);
        // Which of them, left above the drop.
        let mut x = 56.0;
        for (side, t) in [(Side::Areas, tr("Areas")), (Side::Lands, tr("Landmarks")), (Side::Wonders, tr("Wonders")), (Side::Shape, tr("Shape and events"))] {
            if k.pill(("side", t), pos2(x, 112.0), t, 18.0, self.menus.side == side).clicked() {
                self.menus.side = side;
            }
            x += k.wide(t, bold(18.0)) + 30.0;
        }
        if self.menus.side == Side::Shape {
            return self.shape_choices(k, mid, low);
        }
        let lands = self.menus.side == Side::Lands;
        let wonders = self.menus.side == Side::Wonders;
        let Some(d) = &self.menus.draft else { return false };
        let w = &d.world;
        let count = if lands { 8 } else { 6 };
        // Each one gets a place beside the drop, on the side where it lies.
        let spots: Vec<Option<egui::Pos2>> = (0..count)
            .map(|i| {
                let at = if lands || wonders { w.places.iter().find(|p| p.0 == if wonders { i + 8 } else { i }).map(|p| p.1) } else { w.spots[i].filter(|_| w.has[i]) };
                at.map(|p| crate::drops::place(center, half, turn, p[0], p[1]))
            })
            .collect();
        let rows = count / 2;
        let mut found: Vec<usize> = (0..count).filter(|i| spots[*i].is_some()).collect();
        found.sort_by(|a, b| spots[*a].unwrap().x.total_cmp(&spots[*b].unwrap().x));
        let cut = found.iter().filter(|i| spots[**i].unwrap().x < mid).count().clamp(found.len().saturating_sub(rows), rows).min(found.len());
        let mut sides = [found[..cut].to_vec(), found[cut..].to_vec()];
        for i in (0..count).filter(|i| spots[*i].is_none()) {
            let to = usize::from(sides[0].len() >= rows);
            sides[to].push(i);
        }
        let mut wish = None;
        for (side, list) in sides.iter_mut().enumerate() {
            let left = side == 0;
            list.sort_by(|a, b| spots[*a].map_or(9999.0, |p| p.y).total_cmp(&spots[*b].map_or(9999.0, |p| p.y)));
            for (row, i) in list.iter().copied().enumerate() {
                let x = if left { mid - 428.0 } else { mid + 428.0 };
                let y = low + if lands { 196.0 + 138.0 * row as f32 } else { 200.0 + 204.0 * row as f32 };
                let to = spots[i];
                if let Some(p) = to {
                    let start = if left { x + 16.0 } else { x - 16.0 };
                    let knee = if left { start + 46.0 } else { start - 46.0 };
                    k.line(vec![pos2(start, y - 16.0), pos2(knee, y - 16.0), p], 1.4, faint(BONE, 0.85 * grown));
                    k.dot(p, 5.0, faint(BONE, grown));
                }
                let (name, about) = if lands { (LANDS[i], ABOUT_LANDS[i]) } else if wonders { (WONDERS[i], ABOUT_WONDERS[i]) } else { (AREAS[i], ABOUT[i]) };
                let r = k.words(pos2(x, y - 16.0), if left { RIGHT } else { LEFT }, tr(name), jost(26.0), faint(BONE, if to.is_some() { 1.0 } else { 0.5 }));
                k.ui.interact(r, egui::Id::unique(("about", self.menus.side as u8, i)), egui::Sense::hover()).on_hover_text(tr(about));
                let now = if lands { self.map.lands[i] } else if wonders { self.map.wonders[i] } else { self.map.areas[i] };
                let choices = [(Wish::Any, tr("Random")), (Wish::Always, tr("Yes")), (Wish::Never, tr("No"))];
                let widths = choices.map(|c| k.wide(c.1, bold(17.0)) + 17.0 + 5.0);
                let mut at = if left { x - widths.iter().sum::<f32>() + 5.0 } else { x };
                for ((w, t), wide) in choices.into_iter().zip(widths) {
                    if k.pill(("wish", self.menus.side as u8, i, t), pos2(at, y + 8.0), t, 17.0, now == w).clicked() && now != w {
                        wish = Some((i, w));
                    }
                    at += wide;
                }
            }
        }
        let Some((i, w)) = wish else { return false };
        if lands {
            self.map.lands[i] = w;
            // Landmarks are only known to seas of today.
            self.map.classic = false;
        } else if wonders {
            self.map.wonders[i] = w;
            self.map.classic = false;
        } else {
            self.map.areas[i] = w;
        }
        true
    }

    /// How wide and deep the sea is, and how much happens in it.
    fn shape_choices(&mut self, k: &mut Kit, mid: f32, low: f32) -> bool {
        let before = self.map;
        k.words(pos2(mid - 428.0, 170.0 + low), RIGHT, tr("Shape of the sea"), jost(28.0), BONE);
        k.words(pos2(mid + 428.0, 170.0 + low), LEFT, tr("What happens by itself"), jost(28.0), BONE);
        for (n, f) in Form::ALL.into_iter().enumerate() {
            let words = f.words();
            let on = !before.classic && before.form == f;
            let r = Rect::from_min_size(pos2(mid - 742.0 + 168.0 * (n % 2) as f32, 206.0 + 50.0 * (n / 2) as f32 + low), vec2(162.0, 44.0));
            if k.button(("form", n), r, None, tr(words.0), on).on_hover_text(tr(words.1)).clicked() {
                (self.map.form, self.map.classic) = (f, false);
            }
            if on {
                k.lines(pos2(mid - 428.0, 512.0 + low), 314.0, tr(words.1), text(18.0), BONE, Align::Max);
            }
        }
        for (n, w) in Wild::ALL.into_iter().enumerate() {
            let words = w.words();
            let r = Rect::from_min_size(pos2(mid + 412.0 + 84.0 * n as f32, 206.0 + low), vec2(78.0, 42.0));
            if k.button(("wild", n), r, None, tr(words.0), before.wild == w).on_hover_text(tr(words.1)).clicked() {
                (self.map.wild, self.map.classic) = (w, false);
            }
            if before.wild == w {
                k.lines(pos2(mid + 428.0, 264.0 + low), 314.0, tr(words.1), text(18.0), BONE, Align::Min);
            }
        }
        // How large it is, below its shape.
        k.words(pos2(mid - 428.0, 660.0 + low), RIGHT, tr("Size of the sea"), jost(28.0), BONE);
        for (n, s) in Size::ALL.into_iter().enumerate() {
            let words = s.words();
            let r = Rect::from_min_size(pos2(mid - 742.0 + 84.0 * n as f32, 684.0 + low), vec2(78.0, 42.0));
            if k.button(("size", n), r, None, tr(words.0), !before.classic && before.size == s).on_hover_text(tr(words.1)).clicked() {
                (self.map.size, self.map.classic) = (s, false);
            }
        }
        // Which planet it is on.
        k.words(pos2(mid + 428.0, 350.0 + low), LEFT, tr("Planet"), jost(28.0), BONE);
        for (n, p) in Planet::ALL.into_iter().enumerate() {
            let words = p.words();
            let r = Rect::from_min_size(pos2(mid + 412.0 + 124.0 * (n % 3) as f32, 374.0 + 31.0 * (n / 3) as f32 + low), vec2(118.0, 28.0));
            if k.button(("planet", n), r, None, tr(words.0), !before.classic && before.planet == p).on_hover_text(tr(words.1)).clicked() {
                (self.map.planet, self.map.classic) = (p, false);
            }
            if !before.classic && before.planet == p {
                k.lines(pos2(mid + 428.0, 724.0 + low), 350.0, tr(words.1), text(16.0), BONE, Align::Min);
            }
        }
        self.map != before
    }

    /// The moon and the weather of right now, for the window about the sky.
    /// What is to come. The sky is known in advance, but the sea and the ground only give signs.
    pub(super) fn almanac(&self) -> Vec<(&'static str, String)> {
        let Some(l) = &self.live else { return Vec::new() };
        let o = l.world.nature.outlook(&l.world.sites, l.world.age());
        let day = |t: f64| match (t / DAY).ceil() as u32 {
            0 | 1 => tr("within a day").to_string(),
            n => fill("in {} days", &[&n]),
        };
        let sign = |t: Option<f64>| t.map(|t| match t / DAY {
            t if t < 1.0 => tr("very likely soon"),
            t if t < 3.0 => tr("likely in the next days"),
            t if t < 8.0 => tr("possible"),
            _ => tr("no signs of it"),
        }.to_string());
        [
            (tr("Full moon"), Some(day(o.full_moon))),
            (tr("New moon"), Some(day(o.new_moon))),
            (tr("Strongest tides"), Some(day(o.tide))),
            (tr("Next eclipse"), o.eclipse.map(day)),
            (tr("Storm"), sign(o.storm)),
            (tr("Eruption"), sign(o.eruption)),
            (tr("Earthquake"), sign(o.quake)),
        ].into_iter().filter_map(|(what, when)| Some((what, when?))).collect()
    }
    pub(super) fn weather_words(&self) -> Option<String> {
        let w = &self.live.as_ref()?.world;
        let a = &w.weather;
        let sky = if a.eclipse > 0.2 {
            tr("Eclipse")
        } else if a.dust > 0.15 {
            tr("Dust hides the sun")
        } else if let Some((i, _)) = w.going_on() {
            say(happen::ALL[i].name)
        } else if a.storm > 0.35 {
            tr("Storm")
        } else if a.rain > 0.1 {
            tr("Rain")
        } else {
            tr("Calm weather")
        };
        let moon = match (a.moon * 8.0 + 0.5) as u32 % 8 {
            0 => tr("new moon"),
            1..=3 => tr("waxing moon"),
            4 => tr("full moon"),
            _ => tr("waning moon"),
        };
        let age = if a.climate > 0.3 {
            Some(tr("ice age"))
        } else if a.climate < -0.3 {
            Some(tr("warm age"))
        } else {
            None
        };
        Some([Some(sky), Some(moon), age].into_iter().flatten().collect::<Vec<_>>().join(", "))
    }
}

#[cfg(test)]
pub fn texts() -> Vec<&'static str> {
    let both = |w: (&'static str, &'static str)| [w.0, w.1];
    LANDS.into_iter().chain(ABOUT_LANDS).chain(WONDERS).chain(ABOUT_WONDERS).chain(Form::ALL.iter().flat_map(|f| both(f.words()))).chain(Wild::ALL.iter().flat_map(|f| both(f.words()))).chain(Size::ALL.iter().flat_map(|f| both(f.words()))).chain(crate::planet::Planet::ALL.iter().flat_map(|f| both(f.words()))).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whole_seas_have_no_single_place() {
        let local = |what| tree::Event { age: 0.0, what, species: 0 }.local();
        assert!(local(tree::ERUPTION) && local(tree::CALL_METEOR) && !local(tree::ICE_AGE) && !local(tree::CALL_STORM));
        assert!(deed_weight(tree::METEOR) > deed_weight(tree::ICE_AGE));
    }
}
