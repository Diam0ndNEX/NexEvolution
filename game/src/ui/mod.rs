//! The look of the menus: words, round buttons and thin lines, drawn straight over the water.
//! Everything is measured in points, and a screen always has at least 1600 by 1000 of them.
pub mod icons;
pub mod palette;

use crate::save::Count;
use egui::{pos2, vec2, Align2, Color32, FontFamily, FontId, Galley, Mesh, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Vec2};
use icons::Icon;
use std::{
    f32::consts::TAU,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

pub const INK: Color32 = Color32::from_rgb(7, 20, 32);
pub const BONE: Color32 = Color32::from_rgb(246, 239, 224);
pub const SOFT: Color32 = Color32::from_rgb(185, 198, 200);
pub const TROUBLE: Color32 = Color32::from_rgb(255, 138, 92);
/// Plants, grazers, hunters and simple cells, as `KINDS[n]`. No other thing in the menus has these colours.
pub static KINDS: palette::Kinds = palette::Kinds;
/// The smallest size of the screen in points.
pub const LEAST: Vec2 = vec2(1600.0, 1000.0);
/// How large the menus can be, as shares of the largest size that still fits on every screen.
pub const SIZES: [f32; 3] = [0.74, 0.84, 1.0];
static SIZE: AtomicUsize = AtomicUsize::new(1);
/// The chosen size of the menus, as a place in `SIZES`.
pub fn size() -> usize {
    SIZE.load(Ordering::Relaxed)
}
pub fn set_size(n: usize) {
    SIZE.store(n.min(SIZES.len() - 1), Ordering::Relaxed);
}
/// How many pixels a point takes on a screen of this size. Small windows need every pixel for the words.
pub fn point(wide: f32, high: f32) -> f32 {
    let whole = (wide / LEAST.x).min(high / LEAST.y).max(0.25);
    (whole * SIZES[size()]).max(whole.min(1.0))
}
/// Pale water, for the edges and the ground of panels and buttons.
pub fn pale(alpha: f32) -> Color32 {
    faint(Color32::from_rgb(178, 228, 228), alpha)
}
pub const GOLD: Color32 = Color32::from_rgb(255, 216, 79);
pub const GOOD: Color32 = Color32::from_rgb(63, 240, 192);
pub const BLUE: Color32 = Color32::from_rgb(111, 195, 255);

pub const MID: Align2 = Align2::CENTER_CENTER;
pub const LEFT: Align2 = Align2::LEFT_CENTER;
pub const RIGHT: Align2 = Align2::RIGHT_CENTER;

/// Large words.
pub fn jost(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Jost".into()))
}
pub fn jost_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Jost medium".into()))
}
/// Names of species.
pub fn italic(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Jost italic".into()))
}
/// Everything else.
pub fn text(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Barlow bold".into()))
}
pub fn faint(c: Color32, alpha: f32) -> Color32 {
    c.gamma_multiply(alpha.clamp(0.0, 1.0))
}
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}
pub fn way(a: f32) -> Vec2 {
    vec2(a.cos(), a.sin())
}

pub fn set_up(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    let fallback = f.families[&FontFamily::Proportional].clone();
    let own: [(FontFamily, &'static [u8]); 5] = [
        (FontFamily::Proportional, include_bytes!("../../assets/Barlow.ttf")),
        (FontFamily::Name("Barlow bold".into()), include_bytes!("../../assets/Barlow-SemiBold.ttf")),
        (FontFamily::Name("Jost".into()), include_bytes!("../../assets/Jost.ttf")),
        (FontFamily::Name("Jost medium".into()), include_bytes!("../../assets/Jost-Medium.ttf")),
        (FontFamily::Name("Jost italic".into()), include_bytes!("../../assets/Jost-Italic.ttf")),
    ];
    for (family, bytes) in own {
        let name = format!("{family:?}");
        f.font_data.insert(name.clone(), Arc::new(egui::FontData::from_static(bytes)));
        f.families.insert(family, std::iter::once(name).chain(fallback.iter().cloned()).collect());
    }
    ctx.set_fonts(f);
    let mut look = egui::Visuals::dark();
    look.override_text_color = Some(BONE);
    look.selection.bg_fill = faint(BONE, 0.3);
    look.window_fill = INK;
    look.window_stroke = Stroke::NONE;
    look.extreme_bg_color = Color32::TRANSPARENT;
    look.text_cursor.stroke = Stroke::new(2.0, BONE);
    ctx.set_visuals(look);
    ctx.all_styles_mut(|s| {
        s.text_styles.insert(egui::TextStyle::Body, text(18.0));
        s.interaction.tooltip_delay = 0.25;
        s.spacing.menu_margin = egui::Margin::symmetric(14, 10);
    });
}

/// How a round button is filled.
#[derive(Clone, Copy, PartialEq)]
pub enum Fill {
    Hollow,
    Solid,
}

/// Where a click on any button is noted, for its sound.
pub fn pressed() -> egui::Id {
    egui::Id::unique("pressed")
}

/// Draws one screen of the menus and notes which places react to the mouse.
pub struct Kit<'a> {
    pub ui: &'a mut egui::Ui,
    pub size: Vec2,
    /// Seconds since the game started, for movement.
    pub time: f32,
    /// Places where a click does not reach the world.
    pub solid: Vec<Rect>,
}
impl<'a> Kit<'a> {
    pub fn new(ui: &'a mut egui::Ui, time: f32) -> Self {
        let size = ui.ctx().content_rect().size();
        Self { ui, size, time, solid: Vec::new() }
    }
    pub fn whole(&self) -> Rect {
        Rect::from_min_size(Pos2::ZERO, self.size)
    }
    pub fn mid(&self) -> Pos2 {
        self.whole().center()
    }
    pub fn add(&self, s: impl Into<Shape>) {
        self.ui.painter().add(s);
    }
    /// How visible the whole screen is while it fades in or out.
    pub fn opacity(&self) -> f32 {
        self.ui.painter().opacity()
    }
    pub fn mouse(&self) -> Option<Pos2> {
        self.ui.ctx().input(|i| i.pointer.hover_pos())
    }

    // ---- words ----
    pub fn galley(&self, t: impl Into<String>, font: FontId, color: Color32) -> Arc<Galley> {
        self.ui.painter().layout_no_wrap(t.into(), font, color)
    }
    pub fn wide(&self, t: impl Into<String>, font: FontId) -> f32 {
        self.galley(t, font, BONE).size().x
    }
    /// Words with a soft shadow, so they can be read over bright cells.
    pub fn words(&self, at: Pos2, align: Align2, t: impl Into<String>, font: FontId, color: Color32) -> Rect {
        let g = self.galley(t, font, color);
        let r = align.anchor_size(at, g.size());
        for (d, a) in [(vec2(0.0, 1.0), 0.5), (vec2(-1.5, 0.0), 0.3), (vec2(1.5, 0.0), 0.3), (vec2(0.0, -1.5), 0.3), (vec2(0.0, 3.0), 0.25)] {
            self.ui.painter().galley_with_override_text_color(r.min + d, g.clone(), faint(INK, a));
        }
        self.ui.painter().galley(r.min, g, color);
        r
    }
    /// The same without the shadow, for words on a bright button.
    pub fn plain(&self, at: Pos2, align: Align2, t: impl Into<String>, font: FontId, color: Color32) -> Rect {
        let g = self.galley(t, font, color);
        let r = align.anchor_size(at, g.size());
        self.ui.painter().galley(r.min, g, color);
        r
    }
    /// Words that break into lines. Returns the space they took.
    pub fn lines(&self, at: Pos2, width: f32, t: impl Into<String>, font: FontId, color: Color32, align: egui::Align) -> Rect {
        let mut job = egui::text::LayoutJob::simple(t.into(), font, color, width);
        job.halign = align;
        let g = self.ui.painter().layout_job(job);
        let r = g.rect.translate(at.to_vec2());
        self.ui.painter().galley_with_override_text_color(at + vec2(0.0, 1.0), g.clone(), faint(INK, 0.6));
        self.ui.painter().galley(at, g, color);
        r
    }

    // ---- lines and pictures ----
    pub fn line(&self, points: Vec<Pos2>, width: f32, color: Color32) {
        self.add(Shape::line(points, Stroke::new(width, color)));
    }
    pub fn dot(&self, at: Pos2, r: f32, color: Color32) {
        self.ui.painter().circle_filled(at, r, color);
    }
    pub fn ring(&self, at: Pos2, r: f32, width: f32, color: Color32) {
        self.ui.painter().circle_stroke(at, r, Stroke::new(width, color));
    }
    /// A part of a circle with round ends.
    pub fn arc(&self, at: Pos2, r: f32, from: f32, to: f32, width: f32, color: Color32) {
        let n = ((to - from).abs() * r / 6.0).ceil().max(2.0) as usize;
        let points: Vec<Pos2> = (0..=n).map(|i| at + way(from + (to - from) * i as f32 / n as f32) * r).collect();
        if color.is_opaque() {
            self.dot(points[0], width / 2.0, color);
            self.dot(points[n], width / 2.0, color);
        }
        self.line(points, width, color);
    }
    /// Dots that travel along a line.
    pub fn flow(&self, points: &[Pos2], r: f32, color: Color32) {
        const GAP: f32 = 12.0;
        let mut at = self.time * 20.0 % GAP;
        for w in points.windows(2) {
            let d = w[1] - w[0];
            let long = d.length();
            while at < long {
                self.dot(w[0] + d * (at / long), r, color);
                at += GAP;
            }
            at -= long;
        }
    }
    pub fn icon(&self, i: Icon, at: Pos2, size: f32, color: Color32) {
        let k = size / 28.0;
        for (width, points) in i {
            let points: Vec<Pos2> = points.iter().map(|p| at + (vec2(p[0], p[1]) - vec2(14.0, 14.0)) * k).collect();
            if *width == 0.0 {
                self.add(Shape::convex_polygon(points, color, Stroke::NONE));
            } else {
                let w = width * k;
                self.dot(points[0], w / 2.0, color);
                self.dot(points[points.len() - 1], w / 2.0, color);
                self.line(points, w, color);
            }
        }
    }

    // ---- shades behind words ----
    /// A dark area whose corners have different strengths: left top, right top, right bottom, left bottom.
    pub fn shade(&self, r: Rect, corners: [f32; 4]) {
        let mut m = Mesh::default();
        for (p, a) in [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].into_iter().zip(corners) {
            m.colored_vertex(p, faint(INK, a));
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        self.add(m);
    }
    /// Darkens everything outside of a circle, softly between the two distances.
    pub fn around(&self, at: Pos2, clear: f32, dark: f32, strength: f32) {
        const N: u32 = 96;
        let mut m = Mesh::default();
        let far = self.size.length();
        for (ring, (r, a)) in [(clear, 0.0), (clear + (dark - clear) * 0.5, strength * 0.5), (dark, strength), (far, strength)].into_iter().enumerate() {
            for i in 0..N {
                m.colored_vertex(at + way(i as f32 / N as f32 * TAU) * r, faint(INK, a));
                if ring > 0 {
                    let (a, b) = (ring as u32 * N + i, ring as u32 * N + (i + 1) % N);
                    m.add_triangle(a - N, a, b);
                    m.add_triangle(a - N, b, b - N);
                }
            }
        }
        self.add(m);
    }
    /// A colour that fades out from a point.
    pub fn glow(&self, at: Pos2, r: Vec2, from: Color32, to: Color32) {
        const N: u32 = 48;
        const RINGS: u32 = 8;
        let mut m = Mesh::default();
        m.colored_vertex(at, from);
        for k in 1..=RINGS {
            let f = k as f32 / RINGS as f32;
            let c = mix(from, to, f * f * (3.0 - 2.0 * f));
            for i in 0..N {
                m.colored_vertex(at + way(i as f32 / N as f32 * TAU) * r * f, c);
                let (a, b) = (1 + (k - 1) * N + i, 1 + (k - 1) * N + (i + 1) % N);
                if k == 1 {
                    m.add_triangle(0, a, b);
                } else {
                    m.add_triangle(a - N, a, b);
                    m.add_triangle(a - N, b, b - N);
                }
            }
        }
        self.add(m);
    }
    /// The quiet water behind screens that show no cells.
    pub fn water(&self) {
        let deep = Color32::from_rgb(8, 24, 38);
        self.ui.painter().rect_filled(self.whole(), 0.0, deep);
        self.glow(pos2(self.size.x / 2.0, self.size.y * 0.42), self.size * 0.7, Color32::from_rgb(17, 51, 67), deep);
    }

    // ---- things to press ----
    /// Makes a place react to the mouse.
    pub fn press(&mut self, id: impl std::hash::Hash + std::fmt::Debug, r: Rect) -> Response {
        self.solid.push(r);
        let a = self.ui.interact(r, egui::Id::unique(id), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if a.has_focus() {
            self.ui.painter().rect_stroke(r.expand(4.0), 8.0, Stroke::new(2.0, BONE), StrokeKind::Outside);
        }
        if a.clicked() {
            self.ui.ctx().data_mut(|d| d.insert_temp(pressed(), true));
        }
        a
    }
    /// How far the mouse is on something, from 0 to 1, moving softly.
    fn warmth(&self, a: &Response, strength: f32) -> f32 {
        self.ui.ctx().animate_bool_with_time(a.id.with("warm"), a.hovered(), 0.14) * strength
    }
    /// The round shape that does something.
    fn round(&self, a: &Response, at: Pos2, r: f32, fill: Fill, turns: bool) -> (f32, Color32) {
        let warm = self.warmth(a, 1.0);
        let k = 1.0 + 0.06 * warm - if a.is_pointer_button_down_on() { 0.08 } else { 0.0 };
        let (body, words) = match fill {
            Fill::Solid => (mix(BONE, Color32::WHITE, warm), INK),
            Fill::Hollow if turns => (mix(faint(INK, 0.55), BONE, warm), mix(BONE, INK, warm)),
            Fill::Hollow => (mix(faint(INK, 0.55), Color32::from_rgba_unmultiplied(60, 70, 76, 190), warm), BONE),
        };
        self.dot(at, r * k, body);
        self.ring(at, r * k, if r > 40.0 { 2.0 } else { 1.5 }, BONE);
        (k, words)
    }
    /// A large round button with a word, and maybe a picture above it.
    pub fn drop(&mut self, id: &str, at: Pos2, r: f32, fill: Fill, icon: Option<Icon>, t: &str) -> Response {
        let a = self.press(id, Rect::from_center_size(at, Vec2::splat(r * 2.0)));
        let (k, color) = self.round(&a, at, r, fill, false);
        let mut size = if fill == Fill::Solid { 26.0 } else { 22.0 };
        while self.wide(t, jost_medium(size)) > r * 1.7 {
            size -= 1.0;
        }
        let low = if icon.is_some() { 26.0 } else { 0.0 };
        if let Some(i) = icon {
            self.icon(i, at - vec2(0.0, 16.0) * k, 38.0 * k, color);
        }
        self.plain(at + vec2(0.0, low * k), MID, t, jost_medium(size * k), color);
        a
    }
    /// A small round button with its word below.
    pub fn act(&mut self, id: &str, at: Pos2, icon: Icon, t: &str, on: bool) -> Response {
        let wide = self.wide(t, text(17.0)).max(64.0);
        let a = self.press(id, Rect::from_center_size(at + vec2(0.0, 14.0), vec2(wide + 8.0, 96.0)));
        let (k, color) = self.round(&a, at, 32.0, if on { Fill::Solid } else { Fill::Hollow }, true);
        self.icon(icon, at, 28.0 * k, color);
        self.words(at + vec2(0.0, 49.0), MID, t, text(17.0), BONE);
        a
    }
    /// A small round button without a word.
    pub fn knob(&mut self, id: &str, at: Pos2, r: f32, icon: Icon, fill: Fill, name: &str) -> Response {
        let a = self.press(id, Rect::from_center_size(at, Vec2::splat(r * 2.0)));
        let (k, color) = self.round(&a, at, r, fill, true);
        self.icon(icon, at, r * 0.86 * k, color);
        if name.is_empty() {
            a
        } else {
            a.on_hover_text(name)
        }
    }
    /// A word to press. It lies in a bright pill when it is chosen.
    pub fn pill(&mut self, id: impl std::hash::Hash + std::fmt::Debug, at: Pos2, t: &str, size: f32, on: bool) -> Response {
        let wide = self.wide(t, bold(size)) + size * 1.0;
        let r = Rect::from_min_size(at, vec2(wide, size * 1.8));
        let a = self.press(id, r);
        let warm = self.warmth(&a, 1.0);
        self.ui.painter().rect_filled(r, r.height() / 2.0, if on { BONE } else { pale(0.08 + 0.12 * warm) });
        self.plain(r.center(), MID, t, text(size), if on { INK } else { mix(BONE, Color32::WHITE, warm) });
        a
    }
    /// A long bright button.
    pub fn bar(&mut self, id: &str, r: Rect, t: &str) -> Response {
        let a = self.press(id, r);
        let warm = self.warmth(&a, 1.0);
        let r = r.expand(2.0 * warm - if a.is_pointer_button_down_on() { 3.0 } else { 0.0 });
        self.ui.painter().rect_filled(r, r.height() / 2.0, mix(BONE, Color32::WHITE, warm));
        self.plain(r.center(), MID, t, jost_medium(24.0), INK);
        a
    }
    /// Quiet words to press.
    pub fn quiet(&mut self, id: impl std::hash::Hash + std::fmt::Debug, at: Pos2, align: Align2, t: &str, size: f32, color: Color32) -> Response {
        let wide = self.wide(t, text(size));
        let r = align.anchor_size(at, vec2(wide, size * 1.3));
        let a = self.press(id, r.expand2(vec2(10.0, 8.0)));
        let warm = self.warmth(&a, 1.0);
        self.ui.painter().rect_filled(r.expand2(vec2(10.0, 3.0)), r.height() / 2.0 + 3.0, pale(0.08 + 0.12 * warm));
        self.plain(r.center(), MID, t, text(size), mix(color, Color32::WHITE, warm));
        a
    }
    /// The name of a screen at the top left, which leads back.
    pub fn back(&mut self, t: &str) -> bool {
        let wide = self.wide(t, jost(34.0));
        let a = self.press("back", Rect::from_min_size(pos2(40.0, 40.0), vec2(wide + 72.0, 56.0)));
        let warm = self.warmth(&a, 1.0);
        self.dot(pos2(66.0, 68.0), 26.0, pale(0.1 + 0.14 * warm));
        self.icon(icons::BACK, pos2(65.0 - 2.0 * warm, 68.0), 26.0, BONE);
        self.words(pos2(106.0, 67.0), LEFT, t, jost(34.0), BONE);
        a.clicked()
    }
    /// Chooses one of a few values with an arrow on each side. Returns the new choice.
    pub fn pick(&mut self, id: &str, r: Rect, label: &str, value: &str, now: usize, count: usize) -> Option<usize> {
        let mut new = None;
        let y = r.bottom() - 21.0;
        if !label.is_empty() {
            self.words(pos2(r.center().x, r.top() + 12.0), MID, label, text(19.0), SOFT);
        }
        for (step, x, icon) in [(count - 1, r.left() + 17.0, icons::LEFT), (1, r.right() - 17.0, icons::RIGHT)] {
            let a = self.press((id, step == 1), Rect::from_center_size(pos2(x, y), vec2(40.0, 44.0)));
            let warm = self.warmth(&a, 1.0);
            self.icon(icon, pos2(x, y), 24.0 + 3.0 * warm, mix(SOFT, Color32::WHITE, warm));
            if a.clicked() {
                new = Some((now + step) % count);
            }
        }
        let mut size = 25.0;
        while self.wide(value, jost(size)) > r.width() - 76.0 && size > 12.0 {
            size -= 0.5;
        }
        self.words(pos2(r.center().x, y), MID, value, jost(size), BONE);
        new
    }
    /// A short note in a dark pill.
    pub fn note(&self, at: Pos2, t: &str, color: Color32) {
        let g = self.galley(t, text(20.0), color);
        let r = Rect::from_center_size(at, g.size() + vec2(44.0, 16.0));
        self.ui.painter().rect_filled(r, r.height() / 2.0, faint(INK, 0.9));
        self.ui.painter().galley(r.center() - g.size() / 2.0, g, color);
    }

    // ---- panels and what lies on them ----
    /// A dark pane of water with a double edge. Nothing behind it can be clicked.
    pub fn panel(&mut self, r: Rect, round: f32) {
        self.solid.push(r);
        // It also keeps the mouse from things of the menus that lie below.
        self.ui.interact(r, egui::Id::unique(("panel", r.min.x as i32, r.min.y as i32)), Sense::hover());
        self.pane(r, round);
    }
    /// The look of a panel, for a page that is all menu.
    pub fn pane(&self, r: Rect, round: f32) {
        let p = self.ui.painter();
        for (grow, a) in [(9.0, 0.10), (5.0, 0.14), (2.0, 0.2)] {
            p.rect_filled(r.expand(grow).translate(vec2(0.0, 4.0)), round + grow, faint(INK, a));
        }
        p.rect_filled(r, round, faint(Color32::from_rgb(7, 22, 34), 0.9));
        p.rect_stroke(r, round, Stroke::new(1.5, pale(0.3)), StrokeKind::Inside);
        p.rect_stroke(r.shrink(5.0), (round - 5.0).max(0.0), Stroke::new(1.0, pale(0.1)), StrokeKind::Inside);
    }
    /// A soft ground under a part of a panel.
    pub fn plate(&self, r: Rect, round: f32) {
        self.ui.painter().rect_filled(r, round, pale(0.09));
    }
    /// The ground of a button: bright when it is chosen.
    fn ground(&mut self, id: impl std::hash::Hash + std::fmt::Debug, r: Rect, round: f32, on: bool, rest: f32) -> (Response, Color32) {
        let a = self.press(id, r);
        let warm = self.warmth(&a, 1.0);
        let r = r.shrink(if a.is_pointer_button_down_on() { 1.5 } else { 0.0 });
        let color = if on { BONE } else { pale(rest + (0.24 - rest) * warm) };
        if on || rest + warm > 0.0 {
            // A round button is drawn as a circle: a square with such round corners gets a seam at its side.
            if (r.width() - r.height()).abs() < 0.1 && round * 2.0 >= r.width() {
                self.dot(r.center(), r.width() / 2.0, color);
            } else {
                self.ui.painter().rect_filled(r, round, color);
            }
        }
        (a, if on { INK } else { BONE })
    }
    /// How wide a button with this word and picture has to be.
    pub fn need(&self, icon: bool, t: &str) -> f32 {
        self.wide(t, text(18.0)) + if icon { 58.0 } else { 28.0 }
    }
    /// A button with a word, and maybe a picture before it.
    pub fn button(&mut self, id: impl std::hash::Hash + std::fmt::Debug, r: Rect, icon: Option<Icon>, t: &str, on: bool) -> Response {
        let (a, color) = self.ground(id, r, r.height().min(44.0) / 2.0, on, 0.1);
        let mut size = 18.0;
        let room = r.width() - if icon.is_some() { 48.0 } else { 16.0 };
        while self.wide(t, text(size)) > room && size > 11.0 {
            size -= 0.5;
        }
        let all = self.wide(t, text(size)) + if icon.is_some() { 30.0 } else { 0.0 };
        let mut x = r.center().x - all / 2.0;
        if let Some(i) = icon {
            self.icon(i, pos2(x + 11.0, r.center().y), 21.0, color);
            x += 30.0;
        }
        self.plain(pos2(x, r.center().y), LEFT, t, text(size), color);
        a
    }
    /// A round button with only a picture.
    pub fn small(&mut self, id: impl std::hash::Hash + std::fmt::Debug, at: Pos2, r: f32, icon: Icon, on: bool, name: &str) -> Response {
        let (a, color) = self.ground(id, Rect::from_center_size(at, Vec2::splat(r * 2.0)), r, on, 0.1);
        self.icon(icon, at, r * 1.05, color);
        if name.is_empty() { a } else { a.on_hover_text(name) }
    }
    /// A square with a picture and its word below. `tint` colours the picture.
    pub fn tile(&mut self, id: impl std::hash::Hash + std::fmt::Debug, r: Rect, icon: Icon, t: &str, on: bool, tint: Option<Color32>) -> Response {
        let (a, color) = self.ground(id, r, 17.0, on, 0.08);
        self.icon(icon, pos2(r.center().x, r.center().y - 11.0), 25.0, if on { INK } else { tint.unwrap_or(color) });
        self.fitted(pos2(r.center().x, r.bottom() - 16.0), MID, t, 16.0, r.width() - 8.0, color);
        a
    }
    /// Words that get smaller until they fit.
    pub fn fitted(&self, at: Pos2, align: Align2, t: &str, size: f32, room: f32, color: Color32) -> Rect {
        let mut size = size;
        while self.wide(t, text(size)) > room && size > 10.0 {
            size -= 0.5;
        }
        self.plain(at, align, t, text(size), color)
    }
    /// The same in any font, from the left and over the open water.
    pub fn squeezed(&self, at: Pos2, t: &str, font: fn(f32) -> FontId, size: f32, room: f32, color: Color32) -> Rect {
        let mut size = size;
        while self.wide(t, font(size)) > room && size > 11.0 {
            size -= 0.5;
        }
        self.words(at, Align2::LEFT_CENTER, t, font(size), color)
    }
    /// The ground of a line in a list. What it says is drawn over it.
    pub fn row(&mut self, id: impl std::hash::Hash + std::fmt::Debug, r: Rect, on: bool) -> (Response, Color32) {
        self.ground(id, r, 15.0, on, 0.0)
    }
    /// A line in a list with a picture, a word and something about it.
    pub fn entry(&mut self, id: impl std::hash::Hash + std::fmt::Debug, r: Rect, icon: Option<Icon>, t: &str, about: &str, tint: Option<Color32>) -> Response {
        let (a, color) = self.row(id, r, false);
        let mut x = r.left() + 13.0;
        if let Some(i) = icon {
            self.icon(i, pos2(x + 13.0, r.center().y), 25.0, tint.unwrap_or(color));
            x += 40.0;
        }
        let room = r.right() - x - 10.0;
        if about.is_empty() {
            self.fitted(pos2(x, r.center().y), LEFT, t, 18.0, room, color);
        } else {
            self.fitted(pos2(x, r.center().y - 10.0), LEFT, t, 18.0, room, color);
            self.fitted(pos2(x, r.center().y + 11.0), LEFT, about, 16.5, room, SOFT);
        }
        a
    }
    /// Small words over a part of a panel.
    pub fn head(&self, at: Pos2, t: &str) {
        self.plain(at, LEFT, t, text(16.0), SOFT);
    }
    /// Words to choose from, in rows that break where the room ends. Returns the new choice and where they end.
    pub fn choices(&mut self, id: &str, at: Pos2, room: f32, names: &[&str], now: Option<usize>) -> (Option<usize>, f32) {
        let (mut p, mut new) = (at, None);
        for (n, t) in names.iter().enumerate() {
            let wide = self.need(false, t).min(room);
            if p.x + wide > at.x + room + 0.5 && p.x > at.x {
                p = pos2(at.x, p.y + 45.0);
            }
            if self.button((id, n), Rect::from_min_size(p, vec2(wide, 39.0)), None, t, now == Some(n)).clicked() {
                new = Some(n);
            }
            p.x += wide + 6.0;
        }
        (new, p.y + 39.0)
    }
    /// A bar that shows how much there is of something.
    pub fn meter(&self, r: Rect, v: f32, color: Color32) {
        let round = r.height() / 2.0;
        self.ui.painter().rect_filled(r, round, pale(0.16));
        let wide = r.width() * v.clamp(0.0, 1.0);
        if wide > 0.5 {
            self.ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(wide.max(r.height()), r.height())), round, color);
        }
    }
    /// A line to drag. Returns the new value while it is held.
    pub fn slide(&mut self, id: impl std::hash::Hash + std::fmt::Debug, r: Rect, v: f32, was: Option<f32>) -> Option<f32> {
        let bar = Rect::from_center_size(r.center(), vec2(r.width(), 6.0));
        self.solid.push(r);
        let a = self.ui.interact(r.expand2(vec2(8.0, 0.0)), egui::Id::unique(id), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        let warm = self.warmth(&a, 1.0);
        self.meter(bar, v, BONE);
        if let Some(w) = was {
            let x = bar.left() + bar.width() * w.clamp(0.0, 1.0);
            self.line(vec![pos2(x, bar.top() - 5.0), pos2(x, bar.bottom() + 5.0)], 3.0, GOLD);
        }
        let p = pos2(bar.left() + bar.width() * v.clamp(0.0, 1.0), bar.center().y);
        self.dot(p, 9.0 + 2.0 * warm, BONE);
        self.ring(p, 9.0 + 2.0 * warm, 1.5, INK);
        let m = self.mouse()?;
        (a.is_pointer_button_down_on() || a.dragged()).then(|| ((m.x - bar.left()) / bar.width()).clamp(0.0, 1.0))
    }
    /// A line with a switch at its right end.
    pub fn switch(&mut self, id: impl std::hash::Hash + std::fmt::Debug, r: Rect, t: &str, on: bool) -> Response {
        let (a, color) = self.row(id, r, false);
        let k = Rect::from_center_size(pos2(r.right() - 36.0, r.center().y), vec2(46.0, 26.0));
        self.fitted(pos2(r.left() + 13.0, r.center().y), LEFT, t, 18.0, r.width() - 84.0, color);
        let t = self.ui.ctx().animate_bool_with_time(a.id.with("on"), on, 0.14);
        self.ui.painter().rect_filled(k, 13.0, mix(pale(0.2), BONE, t));
        self.dot(pos2(k.left() + 13.0 + 20.0 * t, k.center().y), 9.0, mix(BONE, INK, t));
        a
    }
    /// A field to type into. Returns whether what stands in it changed.
    pub fn field(&mut self, id: &str, r: Rect, t: &mut String, hint: &str, size: f32, wanted: bool) -> Response {
        self.solid.push(r);
        self.ui.painter().rect_filled(r, r.height() / 2.0, pale(0.1));
        let inner = r.shrink2(vec2(r.height() * 0.4, 0.0));
        let edit = egui::TextEdit::singleline(t).id(egui::Id::unique(id)).font(text(size)).text_color(BONE).char_limit(80).align(egui::Align2::LEFT_CENTER).hint_text(egui::RichText::new(hint).color(SOFT)).frame(egui::Frame::NONE).desired_width(inner.width());
        let a = self.ui.put(inner, edit);
        if wanted && !a.has_focus() {
            a.request_focus();
        }
        a
    }
    /// A list that can be longer than its place. `draw` gets the top of the list and returns where it ends.
    pub fn scroll(&mut self, id: impl std::hash::Hash + std::fmt::Debug, area: Rect, draw: impl FnOnce(&mut Kit, Rect) -> f32) {
        let time = self.time;
        self.ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
                let r = Rect::from_min_size(ui.next_widget_position(), vec2(area.width() - 14.0, 0.0));
                let size = ui.ctx().content_rect().size();
                let low = draw(&mut Kit { ui, size, time, solid: Vec::new() }, r);
                ui.allocate_rect(Rect::from_min_max(r.min, pos2(r.right(), low)), Sense::hover());
            });
        });
    }
    /// Shortens words until they fit.
    pub fn cut(&self, t: &str, font: FontId, wide: f32) -> String {
        if self.wide(t, font.clone()) <= wide {
            return t.into();
        }
        let mut c: Vec<char> = t.chars().collect();
        while c.len() > 1 && self.wide(c.iter().collect::<String>() + "…", font.clone()) > wide {
            c.pop();
        }
        c.into_iter().collect::<String>().trim_end().to_string() + "…"
    }
    /// A line through values, stretched to fill its place.
    pub fn graph(&self, r: Rect, values: &[f32], color: Color32) {
        if values.len() < 2 {
            return;
        }
        let (low, high) = values.iter().fold((f32::MAX, f32::MIN), |m, v| (m.0.min(*v), m.1.max(*v)));
        let span = (high - low).max(high.abs() * 0.05).max(1e-6);
        let points = values.iter().enumerate().map(|(n, v)| pos2(r.left() + r.width() * n as f32 / (values.len() - 1) as f32, r.bottom() - (v - low) / span * r.height())).collect();
        self.line(points, 2.0, color);
    }

    /// The four kinds of life as layers, like sediment on a seabed. The picture spans the ages `from` to `to`.
    pub fn layers(&self, r: Rect, history: &[Count], from: f64, to: f64, strong: f32) {
        let Some(last) = history.last() else { return };
        let span = (to - from).max(1.0);
        const N: usize = 240;
        let mut next = 0;
        let mut rows: Vec<(f32, [f32; 4])> = Vec::with_capacity(N + 1);
        for i in 0..=N {
            let t = from + span * i as f64 / N as f64;
            // The last count is a moment old, but the layers still reach the present.
            if t > last[0] as f64 + span * 0.02 + 60.0 {
                break;
            }
            while next + 1 < history.len() && (history[next + 1][0] as f64) < t {
                next += 1;
            }
            let (a, b) = (history[next], history[(next + 1).min(history.len() - 1)]);
            let f = ((t - a[0] as f64) / (b[0] as f64 - a[0] as f64).max(1.0)).clamp(0.0, 1.0) as f32;
            let f = f * f * (3.0 - 2.0 * f);
            rows.push((r.left() + r.width() * i as f32 / N as f32, std::array::from_fn(|k| a[k + 1] as f32 * (1.0 - f) + b[k + 1] as f32 * f)));
        }
        if rows.len() < 2 {
            return;
        }
        let top = rows.iter().map(|q| q.1.iter().sum::<f32>()).fold(1.0, f32::max) * 1.02;
        let y = |v: f32| r.bottom() - v / top * r.height();
        let mut base = vec![0.0f32; rows.len()];
        for k in [3, 0, 1, 2] {
            let mut m = Mesh::default();
            let color = |y: f32| faint(KINDS[k], strong * (1.0 - 0.68 * ((y - r.top()) / r.height()).clamp(0.0, 1.0)));
            let mut edge = Vec::with_capacity(rows.len());
            for (i, (x, q)) in rows.iter().enumerate() {
                let (low, high) = (y(base[i]), y(base[i] + q[k]));
                m.colored_vertex(pos2(*x, high), color(high));
                m.colored_vertex(pos2(*x, low), color(low));
                edge.push(pos2(*x, high));
                base[i] += q[k];
                if i > 0 {
                    let n = i as u32 * 2;
                    m.add_triangle(n - 2, n - 1, n);
                    m.add_triangle(n - 1, n + 1, n);
                }
            }
            if rows.iter().any(|q| q.1[k] > 0.0) {
                self.add(m);
                self.line(edge, 2.0, KINDS[k]);
            }
        }
    }

    /// The name of the game, with living cells for its round letters.
    pub fn wordmark(&self, at: Pos2, size: f32) {
        let mut x = at.x;
        for (t, cell) in [("NexEv", Some(KINDS[0])), ("luti", Some(KINDS[2])), ("n", None)] {
            x = self.words(pos2(x, at.y), Align2::LEFT_TOP, t, jost(size), BONE).right();
            if let Some(c) = cell {
                // As large as the small letters, standing on the same line.
                let r = size * 0.243;
                let o = pos2(x + r + size * 0.045, at.y + size * 0.842);
                self.ring(o, r, size * 0.058, BONE);
                self.dot(o + vec2(r * 0.12, -r * 0.05), size * 0.09, c);
                x = o.x + r + size * 0.045;
            }
        }
    }
}
