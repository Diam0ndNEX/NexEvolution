//! The statistics page of the field book: charts of everything that `ledger` keeps, over the same time.
use super::*;
use crate::lang::{german, tenths, thousands};
use crate::ledger::{self, kind_of, per_minute, round_step, round_top, trait_of, Card, Paint, Unit, TOPICS, WHILE};
use crate::tree;
use crate::ui::{bold, faint, icons, jost, text, BONE, KINDS, LEFT, MID, RIGHT, SOFT, TROUBLE};
use egui::{pos2, vec2, Align, Mesh, Pos2, Rect, Stroke};

/// What the statistics page shows.
#[derive(Default)]
pub struct Board {
    pub topic: usize,
    /// The chart that fills the page.
    pub open: Option<&'static str>,
    /// Only the last while, instead of the whole time.
    pub late: bool,
    /// The time under the mouse, on all charts.
    at: Option<f64>,
    /// From where to where the open chart reaches, so that the line of time below it fits.
    span: std::cell::Cell<Option<(f32, f32)>>,
}

/// Colours for lines that are no kind of life. They differ for every kind of eye, and from the night of the sea.
const OWN: [Color32; 5] = [Color32::from_rgb(51, 140, 237), Color32::from_rgb(231, 102, 36), Color32::from_rgb(152, 135, 239), Color32::from_rgb(210, 142, 5), Color32::from_rgb(0, 168, 136)];
pub(super) fn own_color(n: usize) -> Color32 {
    OWN[n % OWN.len()]
}
fn color(p: Paint) -> Color32 {
    match p {
        Paint::Kind(n) => KINDS[n % 4],
        Paint::Own(n) => OWN[n % 5],
    }
}

/// A number with its unit.
fn value(u: Unit, v: f64) -> String {
    match u {
        Unit::Count => thousands(v.max(0.0).round() as u32),
        Unit::PerMinute if v > 0.0 && v < 9.95 => tenths(v as f32),
        Unit::PerMinute => thousands(v.max(0.0).round() as u32),
        Unit::Percent if v < 0.0995 => cell::fine_percent(v as f32),
        Unit::Percent => cell::percent(v as f32),
        Unit::Amount if v < 99.5 => tenths(v as f32),
        Unit::Amount => thousands(v.round() as u32),
        Unit::Degrees => format!("{}°", tenths(v as f32)),
        Unit::Trait(n) => annals::trait_value(n, v as f32),
    }
}
/// The same, but short, for the lines behind a chart.
fn short(u: Unit, v: f64) -> String {
    match u {
        Unit::Count | Unit::PerMinute if v >= 10000.0 => fill("{}k", &[&if v % 1000.0 < 1.0 { thousands((v / 1000.0) as u32) } else { tenths((v / 1000.0) as f32) }]),
        Unit::Percent if v > 0.0 && v < 0.0095 => cell::fine_percent(v as f32),
        Unit::Percent => cell::percent(v as f32),
        Unit::Degrees if v.fract().abs() < 1e-6 => format!("{}°", v.round()),
        _ => value(u, v),
    }
}

type Points = Vec<(f64, f64)>;

/// The value at the time closest to this one.
fn near(line: &Points, age: f64) -> Option<(f64, f64)> {
    let n = line.partition_point(|p| p.0 < age);
    [n.checked_sub(1), Some(n)].into_iter().flatten().filter_map(|n| line.get(n)).min_by(|a, b| (a.0 - age).abs().total_cmp(&(b.0 - age).abs())).copied()
}

/// Something that happened, marked on the line of time.
struct Mark {
    age: f64,
    text: String,
    color: Color32,
}

impl App {
    /// Opens the page at one chart.
    pub(super) fn open_chart(&mut self, name: Option<&'static str>) {
        let b = &mut self.menus.book.board;
        b.open = name;
        b.topic = 0;
        self.menus.book.tab = book::Tab::Traits;
        self.go(Page::Book);
    }

    /// One curve of the ledger, or of what the game kept before there was one.
    fn curve(&self, key: &str, late: bool) -> Points {
        let Some(live) = &self.live else { return Vec::new() };
        let tale = &live.world.tale;
        if let (Some(t), false) = (trait_of(key), late) {
            return tale.whole.iter().map(|s| (s.age, s.traits[t] as f64)).collect();
        }
        if let (Some(kind), false) = (kind_of(key), late) {
            let of = |k: &[u32]| if kind == 4 { k.iter().sum::<u32>() } else { k[kind] } as f64;
            let mut all: Points = live.history.iter().map(|h| (h[0] as f64 / STEPS_PER_SECOND, of(&h[1..]))).collect();
            // In an old world the last of these can be hours ago.
            if let Some(s) = &live.now {
                let age = s.tick as f64 / STEPS_PER_SECOND;
                if all.last().is_some_and(|p| p.0 < age) {
                    all.push((age, of(&s.kinds)));
                }
            }
            return all;
        }
        if late { &tale.ledger.late } else { &tale.ledger.whole }.of(key)
    }
    fn curves(&self, c: &Card, late: bool) -> Vec<Points> {
        let all = c.curves.iter().map(|l| self.curve(l.key, late));
        if c.unit == Unit::PerMinute { all.map(|p| per_minute(&p)).collect() } else { all.collect() }
    }

    /// The numbers of the Life panel: name, chart, value now, and the last while.
    pub(super) fn tiles(&self) -> Vec<(&'static str, &'static str, String, Vec<f32>)> {
        let cards = ledger::cards();
        [("Births in a minute", "Births and deaths", 0), ("Deaths in a minute", "Births and deaths", 1), ("Species alive", "Species alive", 0), ("Resting in cysts", "Resting in cysts", 0), ("Oxygen in the air", "Gases in the air", 0), ("Warmth of the water", "Warmth of the water", 0)]
            .into_iter()
            .filter_map(|(name, chart, n)| {
                let c = cards.iter().find(|c| c.name == chart)?;
                let points = self.curves(c, true).into_iter().nth(n)?;
                Some((name, c.name, points.last().map_or("–".into(), |p| value(c.unit, p.1)), points.iter().map(|p| p.1 as f32).collect()))
            })
            .collect()
    }

    /// What happened in this world, for the line of time.
    fn happened(&self) -> Vec<Mark> {
        let Some(live) = &self.live else { return Vec::new() };
        let mut all: Vec<Mark> = live.world.tale.finds.iter().map(|f| Mark { age: f.age, text: format!("{} ({})", annals::discovery(f.what).0, f.name), color: KINDS[f.kind as usize % 4] }).collect();
        all.extend(live.world.tree.events.iter().filter(|e| e.what == tree::LIFE_GONE).map(|e| Mark { age: e.age, text: tr("All life died").into(), color: TROUBLE }));
        // Of what the sea does by itself, only what is felt everywhere or can kill many.
        all.extend(live.world.tree.events.iter().filter(|e| e.nature() && nature::deed_weight(e.what) >= 500).map(|e| Mark { age: e.age, text: nature::deed(e.what).into(), color: nature::deed_color(e.what) }));
        all.sort_by(|a, b| a.age.total_cmp(&b.age));
        all
    }

    pub(super) fn statistics(&mut self, k: &mut Kit) {
        let mut cards = ledger::cards();
        let Some(live) = &self.live else { return };
        // Only the buoys that are out there.
        for c in cards.iter_mut().filter(|c| c.topic == ledger::BUOYED) {
            c.curves.retain(|l| live.world.tale.ledger.late.values.contains_key(l.key));
        }
        let end = live.world.age().max(1.0);
        let b = &self.menus.book.board;
        let (late, topic, open) = (b.late && end > WHILE, b.topic, b.open);
        // The topics on the left, and how much time is shown on the right.
        let mut x = 94.0;
        for (n, t) in TOPICS.into_iter().enumerate().filter(|(n, _)| *n == 0 || cards.iter().any(|c| c.topic == *n)) {
            let a = k.pill(("topic", n), pos2(x, 112.0), tr(t), 19.0, n == topic && open.is_none());
            x = a.rect.right() + 7.0;
            if a.clicked() {
                (self.menus.book.board.topic, self.menus.book.board.open) = (n, None);
            }
        }
        // The large view of a trait has a line for each species, and those are only kept for the whole time.
        let traits = open.is_some_and(|o| cards.iter().any(|c| c.name == o && matches!(c.unit, Unit::Trait(_))));
        if end > WHILE && !traits {
            let names = [tr("Whole time"), tr("Last 15 minutes")];
            let mut x = k.size.x - 60.0 - names.iter().map(|t| k.wide(*t, bold(19.0)) + 26.0).sum::<f32>();
            for (n, t) in names.into_iter().enumerate() {
                let a = k.pill(("how long", n), pos2(x, 112.0), t, 19.0, late == (n == 1));
                x = a.rect.right() + 7.0;
                if a.clicked() {
                    self.menus.book.board.late = n == 1;
                }
            }
        }
        let time = (if late { end - WHILE } else { 0.0 }, end);
        let mut at = None;
        let whole = Rect::from_min_max(pos2(94.0, 172.0), pos2(k.size.x - 60.0, k.size.y - 100.0));
        if let Some(c) = open.and_then(|name| cards.iter().find(|c| c.name == name)) {
            if k.button("all charts", Rect::from_min_size(whole.min, vec2(k.need(true, tr("All charts")), 40.0)), Some(icons::BACK), tr("All charts"), false).clicked() {
                self.menus.book.board.open = None;
            }
            let x = whole.left() + k.need(true, tr("All charts")) + 22.0;
            let e = k.words(pos2(x, whole.top() + 20.0), LEFT, tr(c.name), jost(28.0), BONE).right();
            if !c.about.is_empty() {
                k.words(pos2(e + 20.0, whole.top() + 22.0), LEFT, tr(c.about), text(18.0), SOFT);
            }
            if let Unit::Trait(n) = c.unit {
                self.menus.book.trait_n = n;
                self.traits(k);
                return;
            }
            let r = Rect::from_min_max(whole.min + vec2(0.0, 62.0), whole.max);
            k.plate(r, 20.0);
            at = self.chart(k, c, r.shrink2(vec2(26.0, 20.0)), time, late, true);
        } else {
            let mut list: Vec<&Card> = cards.iter().filter(|c| if topic == 0 { c.first } else { c.topic == topic }).collect();
            if topic == ledger::WAYS {
                // Only the ways of life that this world has seen, the most common first.
                let now = |c: &Card| self.curve(c.curves[0].key, late).last().map_or(0.0, |p| p.1);
                list.retain(|c| self.curve(c.curves[0].key, late).iter().any(|p| p.1 > 0.0));
                list.sort_by(|a, b| now(b).total_cmp(&now(a)));
            }
            list.retain(|c| !c.curves.is_empty());
            if list.is_empty() && topic == ledger::BUOYED && live.world.tale.buoys.iter().all(|b| b.is_none()) {
                k.words(whole.min + vec2(4.0, 20.0), LEFT, tr("Mark a place in the sea (B), and a buoy measures the water around it from then on."), text(21.0), SOFT);
            } else if list.is_empty() {
                k.words(whole.min + vec2(4.0, 20.0), LEFT, tr("Give the world a little time, and the first lines appear here."), text(21.0), SOFT);
            }
            const GAP: f32 = 12.0;
            // As large as they fit, but never so flat that a line can't rise.
            let across = if list.len() < 5 { 2 } else { 3 };
            let down = list.len().div_ceil(across).max(1);
            let high = ((whole.height() - GAP * (down - 1) as f32) / down as f32).clamp(236.0, 440.0);
            let mut chosen = None;
            k.scroll(("charts", topic), Rect::from_min_max(whole.min, whole.max + vec2(14.0, 0.0)), |k, area| {
                let wide = (area.width() - GAP * (across - 1) as f32) / across as f32;
                for (n, c) in list.iter().enumerate() {
                    let r = Rect::from_min_size(area.min + vec2((wide + GAP) * (n % across) as f32, (high + GAP) * (n / across) as f32), vec2(wide, high));
                    let a = k.press(("chart", c.name), r);
                    k.plate(r, 17.0);
                    if a.hovered() {
                        k.ui.painter().rect_stroke(r, 17.0, Stroke::new(1.5, faint(BONE, 0.35)), egui::StrokeKind::Inside);
                    }
                    if a.clicked() {
                        chosen = Some(c.name);
                    }
                    at = self.chart(k, c, r.shrink2(vec2(18.0, 13.0)), time, late, false).or(at);
                }
                area.top() + (high + GAP) * down as f32 - GAP
            });
            if chosen.is_some() {
                self.menus.book.board.open = chosen;
            }
        }
        let (left, right) = self.menus.book.board.span.take().unwrap_or((whole.left(), whole.right()));
        let strip = Rect::from_min_max(pos2(left, k.size.y - 84.0), pos2(right, k.size.y - 28.0));
        self.menus.book.board.at = self.time_line(k, strip, time).or(at);
    }

    /// One line of time for all charts, with what happened. Returns the time under the mouse.
    fn time_line(&self, k: &mut Kit, r: Rect, (from, to): (f64, f64)) -> Option<f64> {
        let x = |age: f64| r.left() + 8.0 + ((age - from) / (to - from)) as f32 * (r.width() - 16.0);
        let y = r.top() + 14.0;
        k.line(vec![pos2(r.left(), y), pos2(r.right(), y)], 2.0, faint(BONE, 0.22));
        let mouse = k.mouse().filter(|m| r.contains(*m));
        let here = mouse.map(|m| from + ((m.x - r.left() - 8.0) / (r.width() - 16.0)).clamp(0.0, 1.0) as f64 * (to - from));
        let at = here.or(self.menus.book.board.at);
        let marks: Vec<Mark> = self.happened().into_iter().filter(|m| m.age >= from && m.age <= to).collect();
        for m in &marks {
            k.dot(pos2(x(m.age), y), 7.5, INK);
            k.dot(pos2(x(m.age), y), 5.0, m.color);
        }
        let low = y + 26.0;
        let Some(age) = at else {
            k.plain(pos2(r.left(), low), LEFT, clock(from), text(17.0), SOFT);
            k.plain(pos2(r.right(), low), RIGHT, tr("now"), text(17.0), SOFT);
            // A message has its place there, too.
            if self.menus.note.is_some() {
                return None;
            }
            k.plain(pos2(r.center().x, low), MID, if marks.is_empty() { tr("Point at a chart to read its numbers, or click it to see it large.") } else { tr("The dots are discoveries. Point at a chart to read its numbers, or click it to see it large.") }, text(17.0), SOFT);
            return None;
        };
        let p = x(age);
        k.line(vec![pos2(p, y - 12.0), pos2(p, y + 12.0)], 2.0, BONE);
        // What happened there, if the mouse is near a dot.
        let close = marks.iter().filter(|m| (x(m.age) - p).abs() < 9.0).min_by(|a, b| (x(a.age) - p).abs().total_cmp(&(x(b.age) - p).abs()));
        let mut t = format!("{} ({})", sea::date(age, self.live.as_ref().map_or(crate::planet::Planet::Blue, |l| l.world.weather.planet)), clock(age));
        if let Some(m) = close {
            t = format!("{t}: {}", m.text);
            k.ring(pos2(x(m.age), y), 8.0, 2.0, BONE);
        }
        let half = k.wide(&t, text(18.0)) / 2.0;
        k.plain(pos2(p.clamp(r.left() + half, (r.right() - half).max(r.left() + half)), low), MID, t, text(18.0), BONE);
        here
    }

    /// Draws one chart. Returns the time under the mouse.
    fn chart(&self, k: &mut Kit, c: &Card, r: Rect, time: (f64, f64), late: bool, large: bool) -> Option<f64> {
        let lines = self.curves(c, late);
        // What the game began to count late, in an old world, has a scale of its own.
        let begun = lines.iter().filter_map(|l| l.first()).map(|p| p.0).fold(f64::MAX, f64::min);
        let short_time = begun < f64::MAX && begun - time.0 > (time.1 - time.0) * 0.15;
        let time = if short_time { (begun.min(time.1 - 1.0), time.1) } else { time };
        let mut note = if c.unit == Unit::PerMinute { tr("in a minute").to_string() } else { String::new() };
        if short_time {
            note = format!("{note}{}{}", if note.is_empty() { "" } else { ", " }, fill("since {}", &[&clock(begun)]));
        }
        if !large {
            let room = if note.is_empty() { 0.0 } else { k.plain(pos2(r.right(), r.top() + 12.0), RIGHT, &note, text(16.0), SOFT).width() + 12.0 };
            let name = k.cut(tr(c.name), text(19.0), r.width() - room);
            k.plain(pos2(r.left(), r.top() + 11.0), LEFT, name, text(19.0), BONE);
        }
        let top = if large { r.top() } else { r.top() + 28.0 };
        if lines.iter().all(|l| l.len() < 2) {
            k.lines(pos2(r.left(), top + 8.0), r.width(), tr("Give the world a little time, and the first lines appear here."), text(17.0), SOFT, Align::Min);
            return None;
        }
        if c.bars {
            self.bars(k, c, &lines, Rect::from_min_max(pos2(r.left(), top + 4.0), r.max), large);
            return None;
        }
        // The numbers of now, or of the time under the mouse.
        let at = self.menus.book.board.at.filter(|a| *a >= time.0 && *a <= time.1);
        let read = |l: &Points| at.map_or_else(|| l.last().copied(), |a| near(l, a));
        let number = if large { 34.0 } else { 27.0 };
        let mut x = r.left();
        let many = lines.len() > 1;
        for (l, points) in c.curves.iter().zip(&lines) {
            let v = read(points).map_or("–".into(), |p| value(c.unit, p.1));
            if many {
                k.line(vec![pos2(x, top + 17.0), pos2(x + 16.0, top + 17.0)], 4.0, color(l.paint));
                x += 23.0;
            }
            let e = k.words(pos2(x, top + 15.0), LEFT, v, jost(if many { number - 5.0 } else { number }), BONE).right() + 7.0;
            if many {
                x = k.fitted(pos2(e, top + 18.0), LEFT, tr(l.name), 16.0, r.right() - e, SOFT).right() + 20.0;
            } else {
                x = e;
            }
        }
        if large && !note.is_empty() {
            k.plain(pos2(r.right(), top + 18.0), RIGHT, &note, text(16.0), SOFT);
        }
        if let ([one], None) = (lines.as_slice(), at) {
            // How much it changed in the time that is shown.
            let (a, b) = (one[0].1, one[one.len() - 1].1);
            // From a handful of cells, every growth is a million times.
            if a >= 10.0 && b < a * 1000.0 && matches!(c.unit, Unit::Count) && ((b / a - 1.0) * 100.0).abs() >= 1.0 {
                let d = (b / a - 1.0) * 100.0;
                let t = if d >= 900.0 { fill("{} times as many", &[&thousands((b / a).round() as u32)]) } else { format!("{}{:.0}{}", if d > 0.0 { "+" } else { "\u{2212}" }, d.abs(), if german() { "\u{a0}%" } else { "%" }) };
                k.plain(pos2(x + 4.0, top + 19.0), LEFT, t, text(16.0), SOFT);
            }
        }

        // The scale begins at zero, except where zero means nothing special.
        let highest = lines.iter().flatten().map(|p| p.1).fold(f64::MIN, f64::max);
        let lowest = lines.iter().flatten().map(|p| p.1).fold(f64::MAX, f64::min);
        let (low, high, parts) = if matches!(c.unit, Unit::Degrees) || matches!(c.unit, Unit::Trait(_)) && lowest > highest * 0.5 {
            let step = round_step((highest - lowest).max(highest.abs() * 0.02).max(1e-3) / 3.0);
            let low = (lowest / step).floor() * step;
            let parts = ((highest - low) / step).ceil().max(1.0);
            (low, low + parts * step, parts as usize)
        } else {
            let (top, parts) = round_top(highest);
            (0.0, top, parts)
        };
        let parts = if large && parts == 2 { 4 } else { parts };
        // There are no half cells.
        let parts = if c.unit == Unit::Count && (high / parts as f64).fract() > 1e-6 { 1 } else { parts };
        let depth = c.unit == Unit::Trait(3);
        let side = (0..=parts).map(|n| k.wide(short(c.unit, low + (high - low) * n as f64 / parts as f64), text(15.5))).fold(0.0, f32::max) + 10.0;
        let g = Rect::from_min_max(pos2(r.left() + side, top + if large { 56.0 } else { 44.0 }), pos2(r.right() - 5.0, r.bottom() - if large { 30.0 } else { 8.0 }));
        if large && !short_time {
            self.menus.book.board.span.set(Some((g.left() - 8.0, g.right() + 8.0)));
        }
        let place = |p: &(f64, f64)| -> Pos2 {
            let v = ((p.1 - low) / (high - low)) as f32;
            // Depth grows downward, as in the sea.
            pos2(g.left() + ((p.0 - time.0) / (time.1 - time.0)) as f32 * g.width(), if depth { g.top() + v * g.height() } else { g.bottom() - v * g.height() })
        };
        for n in 0..=parts {
            let v = low + (high - low) * n as f64 / parts as f64;
            let y = place(&(time.0, v)).y;
            k.line(vec![pos2(g.left(), y), pos2(g.right(), y)], 1.0, faint(BONE, if n == 0 { 0.2 } else { 0.09 }));
            k.plain(pos2(g.left() - 9.0, y), RIGHT, short(c.unit, v), text(15.5), SOFT);
        }
        if large {
            for n in 0..=4 {
                let age = time.0 + (time.1 - time.0) * n as f64 / 4.0;
                let x = place(&(age, low)).x;
                k.plain(pos2(x.clamp(g.left() + 20.0, g.right() - 24.0), g.bottom() + 20.0), MID, clock(age), text(16.0), SOFT);
            }
        }
        for (l, points) in c.curves.iter().zip(&lines) {
            let color = color(l.paint);
            let p: Vec<Pos2> = points.iter().map(place).collect();
            if !many && p.len() > 1 && !depth {
                let mut m = Mesh::default();
                for q in &p {
                    m.colored_vertex(*q, faint(color, 0.2));
                    m.colored_vertex(pos2(q.x, g.bottom()), faint(color, 0.05));
                }
                for n in 0..p.len() as u32 - 1 {
                    m.add_triangle(2 * n, 2 * n + 1, 2 * n + 2);
                    m.add_triangle(2 * n + 1, 2 * n + 3, 2 * n + 2);
                }
                k.add(m);
            }
            k.line(p, if large { 2.5 } else { 2.0 }, color);
        }
        let mouse = k.mouse().filter(|m| r.contains(*m)).map(|m| time.0 + ((m.x - g.left()) / g.width()).clamp(0.0, 1.0) as f64 * (time.1 - time.0));
        if let Some(a) = at {
            let x = place(&(a, low)).x;
            k.line(vec![pos2(x, g.top()), pos2(x, g.bottom())], 1.0, faint(BONE, 0.5));
        }
        for (l, points) in c.curves.iter().zip(&lines) {
            if let Some(p) = read(points) {
                k.dot(place(&p), 6.0, INK);
                k.dot(place(&p), 4.0, color(l.paint));
            }
        }
        mouse
    }

    /// How much each sum grew in the time that is shown, the largest first.
    fn bars(&self, k: &mut Kit, c: &Card, lines: &[Points], r: Rect, large: bool) {
        let mut all: Vec<(&'static str, f64, Color32)> = c.curves.iter().zip(lines).filter(|(_, l)| l.len() > 1).map(|(c, l)| (c.name, (l[l.len() - 1].1 - l[0].1).max(0.0), color(c.paint))).filter(|b| b.1 > 0.0).collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        let sum: f64 = all.iter().map(|b| b.1).sum();
        if all.is_empty() {
            k.plain(pos2(r.left(), r.top() + 14.0), LEFT, tr("Nobody has died yet"), text(17.0), SOFT);
            return;
        }
        let row = if large { 48.0 } else { 34.0 };
        let fit = ((r.height() / row) as usize).max(1);
        if all.len() > fit {
            // The rest shares the last bar.
            let rest = all.split_off(fit - 1);
            all.push(("Other causes", rest.iter().map(|b| b.1).sum(), SOFT));
        }
        let most = all.iter().map(|b| b.1).fold(1.0, f64::max);
        let size = if large { 19.0 } else { 17.0 };
        // Something that happened is never shown as nothing.
        let share = |v: f64| if v < 0.0005 { format!("< {}", value(Unit::Percent, 0.001)) } else { value(Unit::Percent, v) };
        let names = all.iter().map(|b| k.wide(tr(b.0), text(size))).fold(0.0, f32::max).min(r.width() * 0.45) + 14.0;
        let ends: Vec<String> = all.iter().map(|b| if large { format!("{} ({})", thousands(b.1 as u32), share(b.1 / sum)) } else { share(b.1 / sum) }).collect();
        let room = r.width() - names - ends.iter().map(|t| k.wide(t, text(size))).fold(0.0, f32::max) - 14.0;
        for (n, ((name, v, color), end)) in all.iter().zip(&ends).enumerate() {
            let y = r.top() + row * (n as f32 + 0.5);
            k.fitted(pos2(r.left(), y), LEFT, tr(name), size, names - 14.0, SOFT);
            let b = Rect::from_min_size(pos2(r.left() + names, y - row * 0.23), vec2(((v / most) as f32 * room).max(3.0), row * 0.46));
            k.ui.painter().rect_filled(b, egui::CornerRadius { nw: 0, sw: 0, ne: 4, se: 4 }, *color);
            k.plain(pos2(b.right() + 9.0, y), LEFT, end, text(size), BONE);
        }
    }
}
