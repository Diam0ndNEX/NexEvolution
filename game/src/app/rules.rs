//! The drawer with the settings of the running world: what the player may change about it at any time. See rules.rs.
use super::*;
use crate::rules::Rules;
use crate::ui::{bold, faint, icons, icons::Icon, text, BLUE, BONE, GOLD, GOOD, LEFT, RIGHT, SOFT, TROUBLE};
use crate::world::Stats;
use egui::{pos2, vec2, Align, Color32, Rect};

/// One setting: its name, what more and less of it do, and how to read and write it. The place on its bar runs from 0 to 1.
struct Knob {
    icon: Icon,
    color: Color32,
    name: &'static str,
    more: &'static str,
    less: &'static str,
    scale: Scale,
    get: fn(&Rules) -> f32,
    set: fn(&mut Rules, f32),
}
/// What a place on a bar stands for. The usual value lies in the middle of all but the first.
#[derive(Clone, Copy, PartialEq)]
enum Scale {
    /// From 0 to 1, finer near 0.
    Chance,
    /// From a quarter to four times.
    Times,
    /// From nothing to four times.
    Upto,
    /// From nothing to twice.
    Twice,
    /// From half to twice.
    Half,
    Degrees,
}
const WARMEST: f32 = 12.0;
impl Scale {
    fn value(self, t: f32) -> f32 {
        match self {
            Self::Chance => t * t,
            Self::Times => 4f32.powf(2.0 * t - 1.0),
            Self::Upto => (2.0 * t).powi(2),
            Self::Twice => 2.0 * t,
            Self::Half => 2f32.powf(2.0 * t - 1.0),
            Self::Degrees => (2.0 * t - 1.0) * WARMEST,
        }
    }
    fn place(self, v: f32) -> f32 {
        match self {
            Self::Chance => v.max(0.0).sqrt(),
            Self::Times => 0.5 + 0.5 * v.max(1e-3).log(4.0),
            Self::Upto => v.max(0.0).sqrt() / 2.0,
            Self::Twice => v / 2.0,
            Self::Half => 0.5 + 0.5 * v.max(1e-3).log2(),
            Self::Degrees => 0.5 + 0.5 * v / WARMEST,
        }.clamp(0.0, 1.0)
    }
    /// The value in whole steps, as it is shown.
    fn round(self, v: f32) -> f32 {
        if self == Self::Degrees { v.round() } else { (v * 100.0).round() / 100.0 }
    }
    fn words(self, v: f32) -> String {
        match self {
            Self::Degrees => format!("{}{}°", if v > 0.0 { "+" } else if v < 0.0 { "\u{2212}" } else { "" }, v.abs().round()),
            _ => super::cell::percent(v),
        }
    }
}

const LIFE: [Knob; 6] = [
    Knob { icon: icons::GENES, color: GOOD, name: "Mutations", more: "More: life changes faster, but more children are born worse than their parents", less: "Less: species stay as they are, and hardly find new ways", scale: Scale::Chance, get: |r| r.mutation.unwrap_or(0.0), set: |r, v| r.mutation = Some(v) },
    Knob { icon: icons::GRAIN, color: GOLD, name: "Food", more: "More: the sea slowly fills with nutrients and can feed more cells, which also takes more of your computer", less: "Less: nutrients leave the water, and many starve until the rest have enough", scale: Scale::Times, get: |r| r.food, set: |r, v| r.food = v },
    Knob { icon: icons::FEED, color: BONE, name: "Hunger of eaters", more: "More: grazers and hunters need more energy, so fewer of them can live", less: "Less: they get by with little, and can eat the plants away", scale: Scale::Times, get: |r| r.hunger, set: |r, v| r.hunger = v },
    Knob { icon: icons::FOLLOW, color: BONE, name: "Luck of hunters", more: "More: grazers and hunters catch what they chase, and defence is worth more", less: "Less: most prey gets away, and eaters go hungry", scale: Scale::Times, get: |r| r.luck, set: |r, v| r.luck = v },
    Knob { icon: icons::CLOCK, color: BLUE, name: "Length of life", more: "More: cells grow old later", less: "Less: cells die of old age sooner, and generations follow each other faster", scale: Scale::Times, get: |r| r.life, set: |r, v| r.life = v },
    Knob { icon: icons::VIRUS, color: TROUBLE, name: "Viruses", more: "More: they get into cells more easily, and outbreaks spread further", less: "Less: fewer fall ill. At 0 nobody catches one any more", scale: Scale::Upto, get: |r| r.virus, set: |r, v| r.virus = v },
];
const SEA: [Knob; 4] = [
    Knob { icon: icons::SUN, color: GOLD, name: "Sunlight", more: "More: brighter days, and plants grow faster and deeper down", less: "Less: dim days. Without sun, only life at the vents makes food", scale: Scale::Twice, get: |r| r.sun, set: |r, v| r.sun = v },
    Knob { icon: icons::HEAT, color: TROUBLE, name: "Warmth", more: "Warmer: everything runs faster, but heat harms those who aren't made for it. The deep hardly notices", less: "Colder: life slows down, and cold stiffens the skin of cells", scale: Scale::Degrees, get: |r| r.warm, set: |r, v| r.warm = v },
    Knob { icon: icons::WARN, color: BONE, name: "Harsh light", more: "More: sunburn and broken DNA near the surface", less: "Less: the surface becomes a safe place", scale: Scale::Upto, get: |r| r.harsh, set: |r, v| r.harsh = v },
    Knob { icon: icons::SALT, color: BONE, name: "Salt", more: "More: salty water draws water out of cells", less: "Less: fresher water, in which cells swell", scale: Scale::Half, get: |r| r.salt, set: |r, v| r.salt = v },
];
/// How often things happen by themselves, in the order of rules.rs.
const OFTEN: [&str; 4] = ["Never", "As made", "Twice as often", "4 times as often"];

#[cfg(test)]
pub fn texts() -> Vec<&'static str> {
    LIFE.iter().chain(&SEA).flat_map(|k| [k.name, k.more, k.less]).chain(OFTEN).collect()
}

/// Draws a setting and returns its new value.
fn knob(k: &mut Kit, r: Rect, n: &Knob, now: f32, usual: f32) -> Option<f32> {
    let changed = now != usual;
    k.icon(n.icon, pos2(r.left() + 13.0, r.top() + 14.0), 22.0, n.color);
    k.plain(pos2(r.left() + 34.0, r.top() + 14.0), LEFT, tr(n.name), text(18.0), BONE);
    k.plain(pos2(r.right(), r.top() + 14.0), RIGHT, n.scale.words(now), bold(18.0), if changed { GOLD } else { SOFT });
    let bar = Rect::from_min_max(pos2(r.left() + 8.0, r.top() + 27.0), pos2(r.right() - 8.0, r.top() + 49.0));
    let (at, home) = (n.scale.place(now), n.scale.place(usual));
    let new = k.slide(("rule", n.name), bar, at, changed.then_some(home));
    // The words lie above the bar, so they don't get in its way.
    let head = Rect::from_min_max(r.min, pos2(r.right(), bar.top()));
    k.ui.interact(head, egui::Id::unique(("about rule", n.name)), egui::Sense::hover()).on_hover_text(format!("{}\n{}", tr(n.more), tr(n.less)));
    let new = new.filter(|t| (t - at).abs() > 0.002)?;
    // Near the usual value it falls into place.
    let v = if (new - home).abs() < 0.02 { usual } else { n.scale.round(n.scale.value(new)) };
    (v != now).then_some(v)
}

impl App {
    /// The settings of the running world.
    pub(super) fn rule_drawer(&mut self, k: &mut Kit, area: Rect) {
        let Some(live) = &self.live else { return };
        let world = &live.world;
        let made = world.recipe.mutation;
        let old = Rules { mutation: Some(world.mutation()), ..world.tale.rules.clone() };
        let (mut new, age) = (old.clone(), world.age());
        let plain = Rules { mutation: Some(made), ..Default::default() };
        let still = world.recipe.map.classic || world.recipe.map.wild == crate::nature::Wild::Off;
        let on_its_way = old.goal.zip(live.now.as_ref()).map(|(goal, s)| goal > s.phosphorus);
        let mut back = false;
        k.scroll("rules", area, |k, r| {
            let mut y = k.lines(pos2(r.left() + 2.0, r.top()), r.width() - 4.0, tr("Changes work at once and are saved with this world. Point at a name to see what it does."), text(16.0), SOFT, Align::Min).bottom() + 20.0;
            for (name, knobs) in [(tr("Life"), &LIFE[..]), (tr("Sea and sky"), &SEA[..])] {
                k.head(pos2(r.left() + 2.0, y), name);
                y += 14.0;
                for n in knobs {
                    if let Some(v) = knob(k, Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 52.0)), n, (n.get)(&old), (n.get)(&plain)) {
                        (n.set)(&mut new, v);
                    }
                    y += 54.0;
                    if let (true, Some(up)) = (n.name == "Food", on_its_way) {
                        let t = if up { tr("Food is still coming in") } else { tr("Food is still leaving the water") };
                        k.plain(pos2(r.left() + 34.0, y + 2.0), LEFT, t, text(15.5), faint(GOLD, 0.9));
                        y += 20.0;
                    }
                }
                y += 14.0;
            }
            k.head(pos2(r.left() + 2.0, y), tr("Storms, eruptions and other events"));
            y += 14.0;
            if still {
                y = k.lines(pos2(r.left() + 2.0, y), r.width() - 4.0, tr("This sea was made to stand still, so nothing happens by itself."), text(16.0), SOFT, Align::Min).bottom();
            } else {
                let (n, low) = k.choices("often", pos2(r.left(), y), r.width(), &OFTEN.map(tr), Some(old.events() as usize));
                if let Some(n) = n {
                    new.set_events(age, n as u8);
                }
                y = low;
            }
            y += 20.0;
            if !(Rules { mutation: None, ..old.clone() }.usual() && old.mutation == plain.mutation) {
                back = k.button("usual rules", Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 44.0)), Some(icons::UNDO), tr("Everything as it was made"), false).clicked();
                y += 50.0;
            }
            y
        });
        if back {
            new = Rules { pace: old.pace.clone(), plain: old.plain, goal: old.goal, ..plain };
            new.set_events(age, crate::rules::AS_MADE);
        }
        if new != old {
            // Whoever leaves the genes alone keeps those of the world.
            if new.mutation == Some(made) {
                new.mutation = None;
            }
            let live = self.live.as_mut().unwrap();
            let now: Option<Stats> = live.now.clone();
            live.world.rule(new, now.as_ref());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_place_on_a_bar_has_its_value() {
        for s in [Scale::Chance, Scale::Times, Scale::Upto, Scale::Twice, Scale::Half, Scale::Degrees] {
            for n in 0..=20 {
                let t = n as f32 / 20.0;
                assert!((s.place(s.value(t)) - t).abs() < 1e-3);
            }
        }
        for n in LIFE.iter().chain(&SEA) {
            let mut r = Rules::default();
            let usual = (n.get)(&r);
            (n.set)(&mut r, n.scale.value(0.9));
            assert!((n.get)(&r) != usual, "{}", n.name);
            assert!(n.name == "Mutations" || (n.scale.value(0.5) - usual).abs() < 1e-3, "{}", n.name);
        }
    }
}
