//! The newspaper of the world, lying over the water. What it says is written in `paper.rs`.
use super::*;
use crate::lang::{german, thousands};
use crate::paper::{self, Paper, Sources, Story};
use crate::ui::{bold, faint, icons, italic, jost_medium, text, Fill, BONE, KINDS, LEFT, MID, RIGHT};
use egui::{pos2, vec2, Align, FontId, Galley, Pos2, Rect, Stroke, StrokeKind};

/// The paper keeps its width on every screen.
const WIDE: f32 = 1130.0;
const EDGE: f32 = 38.0;
/// The two parts below the title.
const MAIN: f32 = 686.0;
const SIDE: f32 = 332.0;
/// Printer's ink that has faded a little.
const GREY: Color32 = Color32::from_rgb(84, 92, 96);

pub struct Press {
    paper: Paper,
    german: bool,
    world: String,
    /// Where the sheet lies, in points.
    sheet: Rect,
}
impl Press {
    /// The part of the screen that a saved picture shows, in pixels: its corner and its size.
    pub fn place(&self, point: f32, screen: [u32; 2]) -> ([u32; 2], [u32; 2]) {
        let at = [self.sheet.left(), self.sheet.top()].map(|v| (v * point).max(0.0) as u32);
        let at = [at[0].min(screen[0] - 1), at[1].min(screen[1] - 1)];
        let size = [self.sheet.width(), self.sheet.height()].map(|v| (v * point) as u32);
        (at, [size[0].clamp(1, screen[0] - at[0]), size[1].clamp(1, screen[1] - at[1])])
    }
}

fn rule(k: &Kit, from: Pos2, long: f32, width: f32) {
    k.line(vec![from, from + vec2(long, 0.0)], width, INK);
}
fn block(k: &Kit, width: f32, t: &str, font: FontId, color: Color32) -> Arc<Galley> {
    k.ui.painter().layout_job(egui::text::LayoutJob::simple(t.into(), font, color, width))
}
fn set(k: &Kit, at: Pos2, g: Arc<Galley>) -> f32 {
    let low = at.y + g.size().y;
    k.ui.painter().galley(at, g, INK);
    low
}

impl App {
    /// Opens the newest issue.
    pub(super) fn open_paper(&mut self) {
        if self.page == Page::Paper {
            return self.go(Page::World);
        }
        (self.menus.press, self.menus.issue) = (None, None);
        self.go(Page::Paper);
    }
    /// Goes some issues back or forward.
    pub(super) fn leaf(&mut self, step: i32) {
        let Some(p) = &self.menus.press else { return };
        let last = self.live.as_ref().map_or(0, |l| paper::newest(l.world.age()));
        self.menus.issue = Some((p.paper.issue as i32 + step).clamp(0, last as i32) as u32);
    }

    /// The button in the world. A dot shows that a new issue is out.
    pub(super) fn paper_button(&mut self, k: &mut Kit) {
        let at = pos2(630.0, k.size.y - 168.0);
        if k.act("paper", at, icons::PAPER, tr("Newspaper"), false).on_hover_text(tr("What everyone down there is talking about (N)")).clicked() {
            self.open_paper();
        }
        let new = self.live.as_ref().map_or(0, |l| paper::newest(l.world.age()) + 1);
        if new > self.menus.read {
            k.dot(at + vec2(23.0, -23.0), 8.0, INK);
            k.dot(at + vec2(23.0, -23.0), 5.5, BONE);
        }
    }

    /// Has the wanted issue written, if it isn't there yet. An open paper does not change while it is read.
    fn print_issue(&mut self) {
        let Some(live) = &self.live else { return };
        let old = self.menus.press.as_ref().filter(|p| p.german == german());
        if old.is_some_and(|p| self.menus.issue.is_none_or(|n| n == p.paper.issue)) {
            return;
        }
        let w = &live.world;
        let kinds = live.now.as_ref().map_or([0; 4], |s| s.kinds);
        let s = Sources { seed: w.recipe.seed, age: w.age(), tree: &w.tree, tale: &w.tale, history: &live.history, kinds };
        let paper = paper::write(&s, self.menus.issue.unwrap_or(u32::MAX));
        self.menus.issue = Some(paper.issue);
        self.menus.read = self.menus.read.max(paper.issue + 1);
        let world = live.folder.as_deref().map_or(String::new(), save::name);
        self.menus.press = Some(Press { paper, german: german(), world, sheet: Rect::NOTHING });
    }

    pub(super) fn newspaper(&mut self, k: &mut Kit) {
        self.print_issue();
        let (Some(live), Some(mut p)) = (&self.live, self.menus.press.take()) else {
            self.go(Page::World);
            return;
        };
        let last = paper::newest(live.world.age());
        k.solid.push(k.whole());
        k.ui.painter().rect_filled(k.whole(), 0.0, faint(INK, 0.82));
        // Room for the name of the page on the left.
        let sheet = Rect::from_min_max(pos2((k.size.x / 2.0).max(865.0) - WIDE / 2.0, 16.0), pos2((k.size.x / 2.0).max(865.0) + WIDE / 2.0, k.size.y - 16.0));
        p.sheet = sheet;
        for n in 1..6 {
            k.ui.painter().rect_filled(sheet.expand(n as f32 * 2.5).translate(vec2(0.0, 5.0)), 4.0 + n as f32 * 2.0, faint(Color32::BLACK, 0.1));
        }
        k.ui.painter().rect_filled(sheet, 0.0, BONE);
        let open = self.front_page(k, &p.paper, &p.world, sheet);
        let issue = p.paper.issue;
        self.menus.press = Some(p);
        if self.menus.clean {
            return;
        }
        if let Some(n) = open {
            self.open_species(n);
        }
        let y = k.size.y / 2.0;
        if issue > 0 && k.knob("older issue", pos2(sheet.left() - 54.0, y), 28.0, icons::LEFT, Fill::Hollow, tr("The issue before")).clicked() {
            self.leaf(-1);
        }
        if issue < last && k.knob("newer issue", pos2(sheet.right() + 54.0, y), 28.0, icons::RIGHT, Fill::Hollow, tr("The next issue")).clicked() {
            self.leaf(1);
        }
        if k.act("save paper", pos2(sheet.right() + 86.0, 90.0), icons::SAVE, tr("Save as picture"), false).clicked() {
            self.menus.print = true;
        }
        if k.back(tr("Newspaper")) {
            self.go(Page::World);
        }
    }

    /// Returns the species whose story was clicked.
    fn front_page(&mut self, k: &mut Kit, p: &Paper, world: &str, sheet: Rect) -> Option<usize> {
        let (left, right, mid) = (sheet.left() + EDGE, sheet.right() - EDGE, sheet.center().x);
        let wide = right - left;
        let mut open = None;

        // The title, with a small box on each side of it.
        const EAR: f32 = 186.0;
        for (x, title, t) in [(left, tr("Weather"), p.weather), (right - EAR, tr("Price"), tr("3 ATP. Daughters pay half."))] {
            let r = Rect::from_min_size(pos2(x, sheet.top() + 26.0), vec2(EAR, 84.0));
            k.ui.painter().rect_stroke(r, 0.0, Stroke::new(1.2, INK), StrokeKind::Inside);
            k.plain(pos2(r.center().x, r.top() + 18.0), MID, title, bold(17.0), INK);
            let mut job = egui::text::LayoutJob::simple(t.into(), text(16.0), INK, EAR - 16.0);
            job.halign = Align::Center;
            let g = k.ui.painter().layout_job(job);
            k.ui.painter().galley(pos2(r.center().x, r.top() + 31.0), g, INK);
        }
        let name = tr("The Daily Cell");
        let mut size = 70.0;
        while k.wide(name, jost_medium(size)) > wide - 2.0 * EAR - 40.0 {
            size -= 1.0;
        }
        k.plain(pos2(mid, sheet.top() + 52.0), MID, name, jost_medium(size), INK);
        k.plain(pos2(mid, sheet.top() + 109.0), MID, p.motto, italic(19.0), INK);
        let y = sheet.top() + 130.0;
        rule(k, pos2(left, y), wide, 3.0);
        let season = [tr("Spring"), tr("Summer"), tr("Autumn"), tr("Winter")][p.issue as usize % 4];
        k.plain(pos2(left, y + 17.0), LEFT, fill("Issue {}", &[&(p.issue + 1)]), text(17.0), INK);
        k.plain(pos2(mid, y + 17.0), MID, world, bold(17.0), INK);
        k.plain(pos2(right, y + 17.0), RIGHT, fill("{}, year {}", &[&season, &(p.issue / 4 + 1)]), text(17.0), INK);
        rule(k, pos2(left, y + 33.0), wide, 1.2);

        let top = y + 50.0;
        let ads = sheet.bottom() - 136.0;
        self.small_ads(k, p, Rect::from_min_max(pos2(left, ads), pos2(right, sheet.bottom() - 26.0)));
        let numbers = ads - 216.0;
        self.numbers(k, p, Rect::from_min_max(pos2(right - SIDE, numbers), pos2(right, ads - 14.0)));
        let gap = (left + MAIN + right - SIDE) / 2.0;
        k.line(vec![pos2(gap, top), pos2(gap, ads - 14.0)], 1.0, faint(INK, 0.4));

        // The biggest event.
        let Some((lead, rest)) = p.stories.split_first() else { return None };
        let mut size = 52.0;
        let head = loop {
            let g = block(k, MAIN, &lead.head, jost_medium(size), INK);
            if g.rows.len() <= if size > 40.0 { 1 } else { 2 } || size < 30.0 {
                break g;
            }
            size -= 1.0;
        };
        let mut y = set(k, pos2(left, top - 8.0), head) + 12.0;
        let begin = y;
        let photo = Rect::from_min_size(pos2(left, y), vec2(380.0, 268.0));
        // Newspapers without a picture take any other.
        let (face, caption) = match &lead.face {
            Some(f) => (Some(*f), lead.caption.clone()),
            None => match rest.iter().find(|s| s.face.is_some()) {
                Some(s) => (s.face, fill("Symbolic picture: {}", &[&s.line.and_then(|n| self.species_name(n)).unwrap_or_default()])),
                None => match self.live.as_ref().and_then(|l| l.world.tree.lines.iter().enumerate().max_by_key(|l| (l.1.now, l.1.peak))) {
                    Some((n, l)) => (Some(paper::Face { genes: l.genes, seed: n as u32 + 7 }), fill("Symbolic picture: {}", &[&l.name()])),
                    None => (None, String::new()),
                },
            },
        };
        k.ui.painter().rect_filled(photo, 0.0, INK);
        if let Some(f) = face {
            self.pose(0, f.genes, f.seed);
            if let Some(o) = &mut self.menus.portraits[0] {
                o.scale = 0.9;
                o.float(k, photo.center(), photo.height() / 2.0, 0.8);
            }
        }
        y = set(k, photo.left_bottom() + vec2(0.0, 5.0), block(k, photo.width(), &caption, text(15.0), GREY));
        let x = photo.right() + 24.0;
        let words = block(k, left + MAIN - x, &lead.text, text(23.0), INK);
        let low = set(k, pos2(x, begin - 5.0), words);
        y = y.max(low) + 12.0;
        if let Some(n) = self.link(k, 0, lead, Rect::from_min_max(pos2(left, top), pos2(left + MAIN, y - 12.0))) {
            open = Some(n);
        }
        rule(k, pos2(left, y), MAIN, 1.2);
        y += 12.0;

        // The others fill the columns, as long as there is room for them.
        let half = (MAIN - 28.0) / 2.0;
        let mut waiting: Vec<(usize, &Story)> = rest.iter().enumerate().collect();
        let columns = [(left, y, half, ads - 14.0), (right - SIDE, top, SIDE, numbers - 12.0), (left + half + 28.0, y, half, ads - 14.0)];
        // The first picture goes to the wide column at the side.
        let mut pictures = 1;
        const GAP: f32 = 20.0;
        for (c, (x, start, width, low)) in columns.into_iter().enumerate() {
            let mut chosen: Vec<(usize, &Story, bool, f32)> = Vec::new();
            let mut y = start;
            while let Some(i) = waiting.iter().position(|(_, s)| y + self.article(k, s, pos2(x, y), width, false, false) <= low) {
                let (n, s) = waiting.remove(i);
                let picture = c == 1 && pictures > 0 && s.face.is_some() && s.face != face && y + self.article(k, s, pos2(x, y), width, true, false) <= low;
                pictures -= usize::from(picture);
                let high = self.article(k, s, pos2(x, y), width, picture, false);
                chosen.push((n, s, picture, high));
                y += high + GAP;
            }
            // What is left of the column goes between the stories.
            let more = ((low - y + GAP) / chosen.len().max(2) as f32).clamp(0.0, 26.0);
            y = start;
            for (i, (n, s, picture, high)) in chosen.into_iter().enumerate() {
                if i > 0 {
                    rule(k, pos2(x, y + (more - GAP) / 2.0), width, 1.0);
                    y += more;
                }
                self.article(k, s, pos2(x, y), width, picture, true);
                if let Some(n) = self.link(k, n + 1, s, Rect::from_min_size(pos2(x, y), vec2(width, high))) {
                    open = Some(n);
                }
                y += high + GAP;
            }
        }
        open
    }

    fn species_name(&self, n: usize) -> Option<String> {
        self.live.as_ref()?.world.tree.lines.get(n).map(|l| l.name().to_string())
    }
    /// A story leads to the page of its species.
    fn link(&self, k: &mut Kit, id: usize, s: &Story, r: Rect) -> Option<usize> {
        let line = s.line.filter(|_| !self.menus.clean)?;
        let a = k.press(("story", id), r);
        if a.hovered() {
            k.ui.painter().rect_filled(r.expand(6.0), 4.0, faint(INK, 0.06));
        }
        a.on_hover_text(tr("Open its page in the field book")).clicked().then_some(line)
    }

    /// One of the smaller stories. Returns how high it is, and draws it if asked to.
    fn article(&mut self, k: &Kit, s: &Story, at: Pos2, width: f32, picture: bool, draw: bool) -> f32 {
        const PHOTO: f32 = 112.0;
        let narrow = if picture { width - PHOTO - 14.0 } else { width };
        let head = block(k, narrow, &s.head, jost_medium(if picture { 23.0 } else { 25.0 }), INK);
        let words = block(k, width, &s.text, text(17.5), INK);
        let top = if picture { head.size().y.max(PHOTO) + 6.0 } else { head.size().y + 2.0 };
        let high = top + words.size().y;
        if draw {
            if let (true, Some(f)) = (picture, s.face) {
                let c = pos2(at.x + width - PHOTO / 2.0, at.y + PHOTO / 2.0 + 2.0);
                k.dot(c, PHOTO / 2.0, INK);
                self.pose(1, f.genes, f.seed);
                if let Some(o) = &mut self.menus.portraits[1] {
                    o.scale = 0.9;
                    o.float(k, c, PHOTO / 2.0 - 1.0, 0.85);
                }
            }
            set(k, at, head);
            set(k, at + vec2(0.0, top), words);
        }
        high
    }

    fn numbers(&self, k: &Kit, p: &Paper, r: Rect) {
        rule(k, r.min, r.width(), 3.0);
        k.plain(r.min + vec2(0.0, 20.0), LEFT, tr("The sea in numbers"), jost_medium(21.0), INK);
        if let Some(l) = &self.live {
            let step = |age: f64| age * STEPS_PER_SECOND;
            k.layers(Rect::from_min_size(r.min + vec2(0.0, 38.0), vec2(r.width(), 62.0)), &l.history, step(p.from), step(p.to), 0.9);
        }
        for (n, [a, b]) in p.counts.into_iter().enumerate() {
            let y = r.top() + 118.0 + 24.0 * n as f32;
            k.dot(pos2(r.left() + 7.0, y), 6.0, KINDS[n]);
            k.plain(pos2(r.left() + 22.0, y), LEFT, watch::kind_name(n), text(18.0), INK);
            k.plain(pos2(r.right() - 82.0, y), RIGHT, thousands(b), bold(18.0), INK);
            let change = match (a, b) {
                (0, 0) => String::new(),
                (0, _) => tr("new").into(),
                _ => {
                    let c = ((b as f32 / a as f32 - 1.0) * 100.0).round() as i32;
                    match c {
                        1000.. => format!("×{}", (b as f32 / a as f32).round()),
                        0 => "±0 %".into(),
                        _ => format!("{}{} %", if c > 0 { "+" } else { "−" }, c.abs()),
                    }
                }
            };
            k.plain(pos2(r.right(), y), RIGHT, change, text(17.0), GREY);
        }
    }

    fn small_ads(&self, k: &Kit, p: &Paper, r: Rect) {
        rule(k, r.min, r.width(), 3.0);
        const GAP: f32 = 16.0;
        let wide = (r.width() - 2.0 * GAP) / 3.0;
        for (n, (title, t)) in p.ads.into_iter().enumerate() {
            let a = Rect::from_min_size(pos2(r.left() + (wide + GAP) * n as f32, r.top() + 14.0), vec2(wide, r.height() - 14.0));
            k.ui.painter().rect_stroke(a, 0.0, Stroke::new(1.2, INK), StrokeKind::Inside);
            k.plain(a.min + vec2(14.0, 20.0), LEFT, title, jost_medium(20.0), INK);
            set(k, a.min + vec2(14.0, 35.0), block(k, wide - 28.0, t, text(17.0), INK));
        }
    }
}
