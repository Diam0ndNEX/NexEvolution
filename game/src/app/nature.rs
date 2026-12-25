//! What the sea does by itself, in words: news, the history, the search and the choices for a new world.
use super::*;
use crate::land::{ABOUT_LANDS, LANDS};
use crate::map::{Form, Wish, ABOUT, AREAS};
use crate::nature::Wild;
use crate::ui::{bold, faint, jost, text, BONE, GOLD, LEFT, RIGHT, SOFT};
use egui::{pos2, vec2, Align, Rect};

/// What happened, in a few words.
pub(super) fn deed(what: u32) -> &'static str {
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
        _ => tr("A meteor hits the sea"),
    }
}
pub(super) fn deed_color(what: u32) -> Color32 {
    match what {
        tree::ERUPTION | tree::METEOR => Color32::from_rgb(232, 116, 62),
        tree::FLIP => Color32::from_rgb(120, 214, 160),
        tree::ICE_AGE => Color32::from_rgb(150, 202, 232),
        tree::WARM_AGE | tree::AGE_OVER => GOLD,
        _ => Color32::from_rgb(178, 152, 128),
    }
}
/// How much an event counts next to the size of a species, where there is no room for all.
pub(super) fn deed_weight(what: u32) -> u32 {
    match what {
        tree::METEOR => u32::MAX,
        tree::ICE_AGE | tree::WARM_AGE => 50_000,
        tree::PASS_SHUT | tree::PASS_OPEN => 900,
        tree::FLIP => 20_000,
        tree::ERUPTION | tree::SLIDE => 500,
        _ => 100,
    }
}
/// Events that concern one place, and not the whole sea.
pub(super) fn has_place(what: u32) -> bool {
    !matches!(what, tree::ICE_AGE | tree::WARM_AGE | tree::AGE_OVER | tree::FLIP)
}

/// What the player can choose beside the drop.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Side {
    #[default]
    Areas,
    Lands,
    Shape,
}

impl App {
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
        for (side, t) in [(Side::Areas, tr("Areas")), (Side::Lands, tr("Landmarks")), (Side::Shape, tr("Shape and events"))] {
            if k.pill(("side", t), pos2(x, 112.0), t, 18.0, self.menus.side == side).clicked() {
                self.menus.side = side;
            }
            x += k.wide(t, bold(18.0)) + 30.0;
        }
        if self.menus.side == Side::Shape {
            return self.shape_choices(k, mid, low);
        }
        let lands = self.menus.side == Side::Lands;
        let Some(d) = &self.menus.draft else { return false };
        let w = &d.world;
        let count = if lands { 8 } else { 6 };
        // Each one gets a place beside the drop, on the side where it lies.
        let spots: Vec<Option<egui::Pos2>> = (0..count)
            .map(|i| {
                let at = if lands { w.places.iter().find(|p| p.0 == i).map(|p| p.1) } else { w.spots[i].filter(|_| w.has[i]) };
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
                let (name, about) = if lands { (LANDS[i], ABOUT_LANDS[i]) } else { (AREAS[i], ABOUT[i]) };
                let r = k.words(pos2(x, y - 16.0), if left { RIGHT } else { LEFT }, tr(name), jost(26.0), faint(BONE, if to.is_some() { 1.0 } else { 0.5 }));
                k.ui.interact(r, egui::Id::unique(("about", lands, i)), egui::Sense::hover()).on_hover_text(tr(about));
                let now = if lands { self.map.lands[i] } else { self.map.areas[i] };
                let choices = [(Wish::Any, tr("Random")), (Wish::Always, tr("Yes")), (Wish::Never, tr("No"))];
                let widths = choices.map(|c| k.wide(c.1, bold(17.0)) + 17.0 + 5.0);
                let mut at = if left { x - widths.iter().sum::<f32>() + 5.0 } else { x };
                for ((w, t), wide) in choices.into_iter().zip(widths) {
                    if k.pill(("wish", lands, i, t), pos2(at, y + 8.0), t, 17.0, now == w).clicked() && now != w {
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
        let list = |k: &mut Kit, left: bool, n: usize, words: (&'static str, &'static str), on: bool| {
            let y = 204.0 + 108.0 * n as f32 + low;
            let wide = 330.0;
            let r = Rect::from_min_size(pos2(if left { mid - 412.0 - wide } else { mid + 412.0 }, y), vec2(wide, 100.0));
            let a = k.press(("shape", left, n), r);
            if on {
                k.plate(r, 18.0);
            } else if a.hovered() {
                k.ui.painter().rect_filled(r, 18.0, faint(BONE, 0.05));
            }
            let x = if left { r.right() - 16.0 } else { r.left() + 16.0 };
            k.words(pos2(x, y + 22.0), if left { RIGHT } else { LEFT }, tr(words.0), bold(20.0), BONE);
            k.lines(pos2(x, y + 38.0), wide - 32.0, tr(words.1), text(16.0), if on { BONE } else { SOFT }, if left { Align::Max } else { Align::Min });
            a.clicked()
        };
        for (n, f) in Form::ALL.into_iter().enumerate() {
            if list(k, true, n, f.words(), !before.classic && before.form == f) {
                (self.map.form, self.map.classic) = (f, false);
            }
        }
        for (n, w) in Wild::ALL.into_iter().enumerate() {
            if list(k, false, n, w.words(), before.wild == w) {
                (self.map.wild, self.map.classic) = (w, false);
            }
        }
        self.map != before
    }

    /// The moon and the weather of right now, for the window about the sky.
    pub(super) fn weather_words(&self) -> Option<String> {
        let w = &self.live.as_ref()?.world;
        let a = &w.weather;
        let sky = if a.eclipse > 0.2 {
            tr("Eclipse")
        } else if a.dust > 0.15 {
            tr("Dust hides the sun")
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
    LANDS.into_iter().chain(ABOUT_LANDS).chain(Form::ALL.iter().flat_map(|f| both(f.words()))).chain(Wild::ALL.iter().flat_map(|f| both(f.words()))).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whole_seas_have_no_single_place() {
        assert!(has_place(tree::ERUPTION) && !has_place(tree::ICE_AGE));
        assert!(deed_weight(tree::METEOR) > deed_weight(tree::ICE_AGE));
    }
}
