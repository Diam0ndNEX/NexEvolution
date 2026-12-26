//! The world as one cell senses it: only what reaches its brain, and what the brain makes of it at this moment.
use super::cell::{percent, signal_name};
use super::*;
use super::sea::EDGE;
use crate::ui::{bold, faint, icons, jost, text, way, BONE, KINDS, LEFT, SOFT, TROUBLE};
/// How far the words about its senses reach from the left.
const LEFT_WIDE: f32 = 430.0;
use crate::view::Senses;
use crate::world::Closeup;
use egui::{pos2, vec2, Color32, Pos2, Rect};
use std::f32::consts::PI;

/// The size of the cell on the screen. Around it there is room for its senses.
const RADIUS: f32 = 112.0;
/// Where the cell lies on a screen of this size, and how large it is.
pub(super) fn place(size: egui::Vec2) -> (Pos2, f32) {
    (pos2((LEFT_WIDE + size.x - super::cell::PANEL) / 2.0, size.y * 0.47), RADIUS)
}
/// How many moments of its decisions are shown, and the seconds between them.
const TRACE: (usize, f32) = (200, 0.06);
const SWIM: usize = 28;
const TURN: usize = 29;
const EAT: usize = 30;
/// From this strength on, a cell swims or turns noticeably.
const ENOUGH: f32 = 0.12;

/// What is on the screen about the senses of a cell. Its signals flicker, so the picture follows them softly.
#[derive(Default)]
pub(super) struct Sense {
    soft: Vec<f32>,
    angle: f32,
    trace: std::collections::VecDeque<[f32; 3]>,
    traced: Option<Instant>,
    /// How much of the real world shows.
    pub peek: f32,
    /// Show the real world without a held button, for pictures.
    pub open: bool,
}

/// Whether this signal comes from outside the network.
fn is_sense(n: usize) -> bool {
    !(16..32).contains(&n) && !(56..64).contains(&n)
}

/// The sense that pushes a signal most in the direction it has now, also through other nerve cells.
fn reason(links: &[(usize, usize, f32)], signals: &[f32], of: usize, up: bool) -> Option<usize> {
    let (mut at, mut up) = (of, up);
    for _ in 0..4 {
        let push = |l: &(usize, usize, f32)| l.2 * signals[l.0] * if up { 1.0 } else { -1.0 };
        let best = links.iter().filter(|l| l.1 == at && l.0 != at).max_by(|a, b| push(a).total_cmp(&push(b))).filter(|l| push(l) > 0.04)?;
        if is_sense(best.0) {
            return Some(best.0);
        }
        (at, up) = (best.0, signals[best.0] > 0.0);
    }
    None
}

/// Where something is, seen from the cell.
fn direction(right: f32, ahead: f32) -> &'static str {
    let n = (right.atan2(ahead) / (PI / 4.0)).round().rem_euclid(8.0) as usize % 8;
    [tr("ahead"), tr("ahead on the right"), tr("on the right"), tr("behind on the right"), tr("behind"), tr("behind on the left"), tr("on the left"), tr("ahead on the left")][n]
}

fn linear(c: Color32) -> [f32; 4] {
    let v = |c: u8| (c as f32 / 255.0).powf(2.2);
    [v(c.r()), v(c.g()), v(c.b()), 1.0]
}

/// One sense in words, with the side that it comes from right now.
fn told(n: usize, v: f32, kind: usize, taste: f32) -> String {
    if let 49 | 50 | 52 | 53 = n {
        let what = if n < 52 { tr("Food it can use") } else { tr("Danger") };
        return format!("{what} {}", if n == 49 || n == 52 { direction(v, 0.0) } else { direction(0.0, v) });
    }
    if let 64..=71 = n {
        let what = [tr("Prey in sight"), tr("Enemy in sight"), tr("A flash"), tr("A touch")][(n - 64) / 2];
        return format!("{what} {}", if n % 2 == 0 { direction(v, 0.0) } else { direction(0.0, v) });
    }
    if !(2..10).contains(&n) {
        return signal_name(n).to_string();
    }
    let kinds = [tr("Smell of plants"), tr("Smell of grazers"), tr("Smell of hunters")];
    let what = match n / 2 {
        1 => tr("Light"),
        2 => tr("Food"),
        3 => prey_name(taste),
        _ => kinds[smells(kind)[1]],
    };
    format!("{what} {}", if n % 2 == 0 { direction(v, 0.0) } else { direction(0.0, v) })
}

/// How much of the prey a cell follows is animals, as `diet` in life.wgsl reads its taste.
fn meat(taste: f32) -> f32 {
    let t = ((taste - 0.25) / 0.5).clamp(0.0, 1.0);
    let m = t * t * (3.0 - 2.0 * t);
    m * (2.0 - m)
}

/// Which kind the prey it follows mostly is, and whether both plants and animals count.
fn prey(taste: f32) -> (usize, bool) {
    let animals = meat(taste);
    let t = ((taste - 0.25) / 0.5).clamp(0.0, 1.0);
    let m = t * t * (3.0 - 2.0 * t);
    let plants = 1.0 - m * m;
    (if animals > plants { 1 } else { 0 }, animals.min(plants) > 0.25)
}

/// What to call the smell of the prey.
fn prey_name(taste: f32) -> &'static str {
    match prey(taste) {
        (_, true) => tr("Smell of plants and grazers"),
        (0, _) => tr("Smell of plants"),
        _ => tr("Smell of grazers"),
    }
}

/// Which kinds a cell smells as prey and as enemies, as in `think` in life.wgsl.
fn smells(kind: usize) -> [usize; 2] {
    match kind {
        0 | 3 => [0, 1],
        1 => [0, 2],
        _ => [1, 2],
    }
}

/// What made this cell do what it does now, in a few words.
pub(super) fn because(close: &Closeup) -> String {
    let kind = close.genes.kind as usize % 4;
    if close.cell.rest > 0.0 {
        return tr("It waits for better times").into();
    }
    let v = &close.signals;
    let what = if v[SWIM] > ENOUGH && v[SWIM] >= v[TURN].abs() { (SWIM, true) } else { (TURN, v[TURN] > 0.0) };
    match reason(&close.links, v, what.0, what.1) {
        Some(0) => fill("Mostly because of: {}", &[&tr("Habit")]),
        Some(n) => fill("Mostly because of: {}", &[&told(n, v[n], kind, close.genes.taste)]),
        None => tr("For no strong reason").into(),
    }
}

impl App {
    pub(super) fn toggle_senses(&mut self) {
        self.menus.sense = match self.menus.sense {
            Some(_) => None,
            // The real world is there at first, and then falls away.
            None => Some(Sense { peek: 1.0, ..Default::default() }),
        };
        self.menus.wish = None;
    }

    /// What the card needs to draw the senses of the cell, if they are shown.
    pub(super) fn sensed(&self) -> Option<Senses> {
        let s = self.menus.sense.as_ref().filter(|s| self.page == Page::Cell && !s.soft.is_empty())?;
        let (live, g) = (self.live.as_ref()?, self.gfx.as_ref()?);
        let close = live.looked_at.as_ref()?;
        let hold = self.hold?;
        let (c, v) = (&close.cell, &s.soft);
        let mut eats = smells(close.genes.kind as usize % 4);
        eats[0] = prey(close.genes.taste).0;
        let m = way(s.angle);
        Some(Senses {
            mid: [g.config.width as f32 / 2.0 - hold[0] * self.zoom, g.config.height as f32 / 2.0 - hold[1] * self.zoom],
            radius: c.radius * self.zoom,
            peek: s.peek * s.peek * (3.0 - 2.0 * s.peek),
            fwd: [m.x, m.y],
            time: (self.clock.elapsed().as_secs_f64() % 3600.0) as f32,
            touch: v[11].max(0.0),
            light: [(v[1] * 0.5 + 0.5).clamp(0.0, 1.3), v[2], v[3], (v[10] * 0.5 + 0.5).clamp(0.0, 1.0)],
            food: [v[4], v[5], v[13], v[14]],
            prey: [v[6], v[7], 0.0, 0.0],
            foe: [v[8], v[9], 0.0, 0.0],
            more: [v[32], v[36].max(0.0), v[40].max(0.0), 0.0],
            paint: [linear(BONE), linear(KINDS[eats[0]]), linear(KINDS[eats[1]])],
        })
    }

    /// Lets the picture follow the newest signals.
    fn follow_senses(&mut self, close: &Closeup, dt: f32, peek: bool) {
        let running = !self.paused;
        let Some(s) = &mut self.menus.sense else { return };
        let c = &close.cell;
        let want: Vec<f32> = close.signals.iter().enumerate().map(|(n, v)| if c.rest > 0.0 && n != 10 { 0.0 } else { *v }).collect();
        if s.soft.len() != want.len() {
            (s.soft, s.angle) = (want.clone(), c.angle);
        }
        let k = 1.0 - (-7.0 * dt).exp();
        for (v, w) in s.soft.iter_mut().zip(&want) {
            *v += (w - *v) * k;
        }
        s.angle += ((c.angle - s.angle + PI).rem_euclid(2.0 * PI) - PI) * k;
        let goal = if peek || s.open { 1.0 } else { 0.0 };
        s.peek += (goal - s.peek).clamp(-dt * 1.6, dt * 4.0);
        if running && s.traced.is_none_or(|t| t.elapsed().as_secs_f32() > TRACE.1) {
            s.traced = Some(Instant::now());
            s.trace.push_back([want[SWIM], want[TURN], want[EAT]]);
            if s.trace.len() > TRACE.0 {
                s.trace.pop_front();
            }
        }
    }

    pub(super) fn see_as(&mut self, k: &mut Kit) {
        let Some(close) = self.live.as_ref().filter(|l| l.selected.is_some()).and_then(|l| l.looked_at.clone()) else {
            if self.next.is_none() {
                self.go(Page::World);
            }
            return;
        };
        self.cell_name(k, &close);
        // The button comes first, since the picture depends on it.
        let (at, _) = place(k.size);
        let t = tr("What is really there");
        let b = Rect::from_center_size(pos2(at.x, k.size.y - 124.0), vec2(k.need(true, t) + 20.0, 48.0));
        k.panel(b.expand(5.0), 29.0);
        let open = self.menus.sense.as_ref().is_some_and(|s| s.open);
        let real = k.button("peek", b, Some(icons::EYE), t, open).on_hover_text(tr("Hold to see the real world around it"));
        let dt = k.ui.input(|i| i.stable_dt).min(0.1);
        self.follow_senses(&close, dt, real.is_pointer_button_down_on());
        let left = Rect::from_min_max(pos2(EDGE, 110.0), pos2(EDGE + LEFT_WIDE - 40.0, (k.size.y - EDGE).min(110.0 + 760.0)));
        k.panel(left, 25.0);
        self.inputs(k, &close, left);
        self.outputs(k, &close, left);
        let right = Rect::from_min_max(pos2(k.size.x - EDGE - super::cell::PANEL, EDGE), pos2(k.size.x - EDGE, k.size.y - EDGE));
        k.panel(right, 25.0);
        k.plain(right.min + vec2(22.0, 36.0), LEFT, tr("How it decides"), jost(25.0), BONE);
        k.plain(right.min + vec2(22.0, 64.0), LEFT, tr("Senses in, decisions out"), text(17.0), SOFT);
        let half = (right.width() - 46.0) / 2.0;
        let out = k.button("leave senses", Rect::from_min_size(pos2(right.left() + 20.0, right.bottom() - 60.0), vec2(half, 44.0)), Some(icons::BACK), tr("Leave its senses"), false).clicked();
        let other = k.button("another", Rect::from_min_size(pos2(right.left() + 26.0 + half, right.bottom() - 60.0), vec2(half, 44.0)), Some(icons::DICE), tr("Another cell"), false).on_hover_text(tr("Jumps into the senses of someone else")).clicked();
        self.brain(k, &close, Rect::from_min_max(right.min + vec2(16.0, 88.0), pos2(right.right() - 12.0, right.bottom() - 76.0)));
        self.heading(k, &close);
        self.time_bar(k, place(k.size).0.x);
        if out {
            self.menus.sense = None;
        }
        if other {
            self.someone_else();
        }
    }

    /// Goes on to a cell that something is happening to.
    fn someone_else(&mut self) {
        use crate::census::Pick;
        let Some(live) = &mut self.live else { return };
        let had = live.selected.map_or(u32::MAX, |s| s.0);
        let picks = [Pick::Hunting, Pick::Fleeing, Pick::Fastest, Pick::Dividing, Pick::Rare, Pick::Largest, Pick::Oldest];
        let turn = (self.clock.elapsed().as_millis() / 7) as usize;
        let found = live.look.as_ref().and_then(|l| (0..picks.len()).filter_map(|n| l.pick(picks[(turn + n) % picks.len()])).find(|c| c.slot != had).copied());
        match found {
            Some(f) => {
                live.selected = Some((f.slot, f.seed));
                live.looked_at = None;
                self.hold = None;
                if let Some(s) = &mut self.menus.sense {
                    *s = Sense { peek: 0.6, ..Default::default() };
                }
            }
            None => self.tell(tr("Nobody else stands out right now"), SOFT),
        }
    }

    /// In words, what its senses tell it.
    fn inputs(&self, k: &mut Kit, close: &Closeup, r: Rect) {
        let Some(s) = &self.menus.sense else { return };
        let (c, v) = (&close.cell, &s.soft);
        let kind = close.genes.kind as usize % 4;
        let names = [tr("Smell of plants"), tr("Smell of grazers"), tr("Smell of hunters")];
        let mut eats = smells(kind);
        eats[0] = prey(close.genes.taste).0;
        let prey_name = prey_name(close.genes.taste);
        k.plain(r.min + vec2(22.0, 34.0), LEFT, tr("What reaches its brain"), jost(24.0), BONE);
        if c.rest > 0.0 {
            k.lines(r.min + vec2(22.0, 62.0), r.width() - 44.0, tr("It rests in a cyst and senses nothing until food comes"), text(19.0), SOFT, egui::Align::Min);
            return;
        }
        let smell = |side: f32, ahead: f32| match side.hypot(ahead) {
            0.0..0.08 => tr("The same everywhere").to_string(),
            0.08..0.4 => fill("A little stronger {}", &[&direction(side, ahead)]),
            _ => fill("Much stronger {}", &[&direction(side, ahead)]),
        };
        // The same for things that are counted in amounts.
        let more = |side: f32, ahead: f32| match side.hypot(ahead) {
            0.0..0.08 => tr("the same everywhere").to_string(),
            0.08..0.4 => fill("a little more {}", &[&direction(side, ahead)]),
            _ => fill("much more {}", &[&direction(side, ahead)]),
        };
        let level = match v[1] * 0.5 + 0.5 {
            0.6.. => tr("Bright"),
            0.25..0.6 => tr("Dim"),
            _ => tr("Dark"),
        };
        let light = if c.org[22] > 0 { format!("{level}, {}", more(v[2], v[3])) } else { fill("{}. Without an eyespot it can't tell from where", &[&level]) };
        let here = match v[13] {
            0.5.. => tr("Plenty here"),
            0.05..0.5 => tr("A little here"),
            _ => tr("None here"),
        };
        let touch = if v[39] > 0.15 {
            tr("Its own kind touches it")
        } else if v[11] > 0.1 {
            tr("Something touches it")
        } else if v[36] > 0.2 {
            tr("Something swims nearby")
        } else {
            tr("Nothing touches it")
        };
        let mut water = vec![if v[32] > 0.3 { tr("Warm") } else if v[32] < -0.3 { tr("Cold") } else { tr("Mild") }];
        for (n, much, little) in [(33, tr("salty"), tr("little salt")), (35, tr("much oxygen"), tr("little oxygen"))] {
            if v[n].abs() > 0.3 {
                water.push(if v[n] > 0.0 { much } else { little });
            }
        }
        let mut energy = fill("{} of its energy left", &[&percent((v[10] * 0.5 + 0.5).clamp(0.0, 1.0))]);
        if v[41] > 0.2 {
            energy = format!("{energy}, {}", tr("its DNA is damaged"));
        }
        let amount = |x: f32| match x {
            0.5.. => tr("Plenty here"),
            0.05..0.5 => tr("A little here"),
            _ => tr("None here"),
        };
        // Eyes see single cells, and a flash lights up whoever made it.
        let sees = |side: f32, ahead: f32| side.hypot(ahead) > 0.08;
        let sight = if c.org[22] == 0 {
            tr("Without an eyespot it sees nobody").to_string()
        } else if sees(v[66], v[67]) {
            fill("An enemy {}", &[&direction(v[66], v[67])])
        } else if sees(v[64], v[65]) {
            fill("Prey {}", &[&direction(v[64], v[65])])
        } else if sees(v[68], v[69]) {
            fill("A flash {}", &[&direction(v[68], v[69])])
        } else {
            tr("Nobody").to_string()
        };
        let rows = [
            (Color32::from_rgb(110, 190, 215), tr("Light"), light),
            (BONE, tr("Food"), format!("{here}, {}", more(v[4], v[5]))),
            (KINDS[eats[0]], prey_name, smell(v[6], v[7])),
            (KINDS[eats[1]], names[eats[1]], smell(v[8], v[9])),
            (SOFT, tr("Touch"), touch.to_string()),
            (SOFT, tr("Water"), water.join(", ")),
            (SOFT, tr("Energy"), energy),
            (BONE, tr("Food it can use"), format!("{}, {}", amount(v[48]), more(v[49], v[50]))),
            (KINDS[eats[0]], tr("In sight"), sight),
            (TROUBLE, tr("Danger"), if v[72] > 0.1 { fill("Its kin smell of alarm {}", &[&direction(v[73], 0.0)]) } else { format!("{}, {}", amount(v[51].max(v[54]).max(v[55])), more(v[52], v[53])) }),
        ];
        for (n, (color, name, words)) in rows.into_iter().enumerate() {
            let y = r.top() + 74.0 + 41.0 * n as f32;
            k.dot(pos2(r.left() + 30.0, y), 6.0, color);
            k.plain(pos2(r.left() + 46.0, y), LEFT, name, bold(18.0), BONE);
            k.fitted(pos2(r.left() + 46.0, y + 19.0), LEFT, &words, 16.5, r.width() - 64.0, SOFT);
        }
    }

    /// What it decides at this moment, how that went lately, and which sense was behind it.
    fn outputs(&self, k: &mut Kit, close: &Closeup, r: Rect) {
        let Some(s) = self.menus.sense.as_ref().filter(|_| close.cell.rest <= 0.0) else { return };
        let v = &s.soft;
        let top = r.top() + 520.0;
        k.line(vec![pos2(r.left() + 20.0, top - 28.0), pos2(r.right() - 20.0, top - 28.0)], 1.0, crate::ui::pale(0.18));
        k.plain(pos2(r.left() + 22.0, top), LEFT, tr("What it does now"), jost(24.0), BONE);
        let rows = [
            (SWIM, v[SWIM] > ENOUGH, if v[SWIM] > ENOUGH { tr("Swims") } else { tr("Drifts") }),
            (TURN, v[TURN] > 0.0, if v[TURN] > ENOUGH { tr("Turns right") } else if v[TURN] < -ENOUGH { tr("Turns left") } else { tr("Keeps its direction") }),
            // The mouth opens a little below zero, see `think` in life.wgsl.
            (EAT, v[EAT] > -0.3, if v[EAT] > -0.3 { tr("Ready to eat") } else { tr("Doesn't eat") }),
        ];
        for (n, (signal, up, name)) in rows.into_iter().enumerate() {
            let y = top + 46.0 + 68.0 * n as f32;
            k.plain(pos2(r.left() + 22.0, y), LEFT, name, bold(18.0), BONE);
            let why = match reason(&close.links, v, signal, up) {
                Some(0) => fill("Mostly because of: {}", &[&tr("Habit")]),
                Some(n) => fill("Mostly because of: {}", &[&told(n, v[n], close.genes.kind as usize % 4, close.genes.taste)]),
                None => tr("For no strong reason").to_string(),
            };
            k.fitted(pos2(r.left() + 22.0, y + 27.0), LEFT, &why, 17.0, r.width() - 40.0, SOFT);
            // Its last seconds, with zero in the middle.
            let (x, w) = (r.right() - 172.0, 150.0);
            k.line(vec![pos2(x, y), pos2(x + w, y)], 1.0, faint(BONE, 0.2));
            let first = TRACE.0 - s.trace.len();
            let points: Vec<Pos2> = s.trace.iter().enumerate().map(|(i, t)| pos2(x + w * (first + i) as f32 / TRACE.0 as f32, y - 12.0 * t[n].clamp(-1.0, 1.0))).collect();
            if let Some(end) = points.last().copied() {
                k.line(points, 1.6, faint(BONE, 0.8));
                k.dot(end, 3.0, if s.trace.back().is_some_and(|t| t[n] < 0.0) { TROUBLE } else { BONE });
            }
        }
    }

    /// An arrow at its front: longer when it swims harder, and bent when it turns.
    fn heading(&self, k: &mut Kit, close: &Closeup) {
        let (Some(s), Some(g), Some(hold)) = (&self.menus.sense, &self.gfx, self.hold) else { return };
        let scale = self.zoom / g.point();
        let at = k.mid() - vec2(hold[0], hold[1]) * scale;
        let r = close.cell.radius * scale * 1.24;
        let (push, bend) = (s.soft[SWIM].clamp(0.0, 1.0), s.soft[TURN].clamp(-1.0, 1.0));
        let long = 26.0 + 70.0 * push;
        let mut p = at + way(s.angle) * r;
        let mut line = vec![p];
        for n in 1..=10 {
            p += way(s.angle + bend * 1.3 * n as f32 / 10.0) * long / 10.0;
            line.push(p);
        }
        let end = s.angle + bend * 1.3;
        k.line(line, 3.0, BONE);
        k.line(vec![p + way(end + 2.5) * 12.0, p, p + way(end - 2.5) * 12.0], 3.0, BONE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reason_is_a_sense_also_through_other_nerve_cells() {
        let mut s = vec![0.0; 48];
        (s[0], s[3], s[8], s[17]) = (1.0, 0.5, -0.8, -0.6);
        // Food ahead makes it swim, but an enemy on the left makes it turn right by way of signal 17.
        let links = [(0, SWIM, 0.2), (3, SWIM, 1.0), (8, 17, 1.0), (17, TURN, -1.0), (3, TURN, -0.5)];
        assert_eq!(reason(&links, &s, SWIM, true), Some(3));
        assert_eq!(reason(&links, &s, TURN, true), Some(8));
        assert_eq!(reason(&links, &s, EAT, true), None);
    }

    #[test]
    fn reasons_name_the_side() {
        assert_eq!(told(9, -0.5, 1, 0.1), "Smell of hunters behind");
        assert_eq!(told(2, 0.5, 0, 0.1), "Light on the right");
        assert_eq!(told(7, 0.5, 2, 0.9), "Smell of grazers ahead");
        assert_eq!(told(10, 0.5, 2, 0.9), "Energy");
        assert_eq!(told(6, 0.5, 2, 0.5), "Smell of plants and grazers on the right");
    }

    #[test]
    fn directions_are_seen_from_the_cell() {
        assert_eq!([direction(0.0, 1.0), direction(1.0, 0.0), direction(0.0, -1.0), direction(-1.0, 1.0)], ["ahead", "on the right", "behind", "ahead on the left"]);
    }
}
