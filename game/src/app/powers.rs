//! What the player can do to life: brushes for many cells, the genes of one cell, and the gene bank.
use super::*;
use crate::sound::Tap;
use crate::god::{Act, Cells, Who, MOST};
use super::cell::{fine_percent, percent, signal_name};
use crate::groups::Group;
use crate::parts::{COPIES, GUESTS, VERSIONS};
use crate::lang::{cells, thousands};
use crate::shape::Shape;
use crate::share::{self, read_bank, write_bank, Kept};
use crate::species::{distance, Genes, ORGANELLES, PARTS, SPLIT};
use crate::ui::palette::{palette, Palette};
use crate::ui::{bold, faint, icons, icons::Icon, italic, jost, text, way, BONE, KINDS, LEFT, RIGHT, SOFT};
use egui::{pos2, vec2, Mesh, Rect};
use std::f32::consts::TAU;

/// What a click in the water does while a brush is in the hand.
#[derive(Clone, Debug, PartialEq)]
pub enum Hand {
    Heal,
    Breed,
    Remove,
    Copy(Who),
    /// Genes from the bank, with the name of their species.
    Place(Kept),
    /// Rock, warmth, light or something in the water.
    Sea(Shape),
}
pub struct Brush {
    pub hand: Hand,
    /// On the screen, in points.
    pub radius: f32,
    /// The button is held down, and when it last did something.
    pub held: Option<Instant>,
}
impl Brush {
    pub fn new(hand: Hand) -> Self {
        let radius = if matches!(hand, Hand::Copy(_) | Hand::Place(..)) { 60.0 } else { 110.0 };
        Self { hand, radius, held: None }
    }
    fn icon(&self) -> Icon {
        match self.hand {
            Hand::Heal => icons::CARE,
            Hand::Breed => icons::BREED,
            Hand::Remove => icons::REMOVE,
            Hand::Copy(_) => icons::COPY,
            Hand::Place(..) => icons::EDIT,
            Hand::Sea(_) => icons::SHAPE,
        }
    }
}
/// What stands for each brush of the sea, in the order of `Shape::ALL`.
const SWATCHES: [[u8; 3]; 14] = [[122, 112, 104], [58, 66, 84], [236, 130, 66], [120, 186, 236], [240, 84, 52], [255, 238, 170], [40, 44, 72], [226, 176, 92], [150, 226, 255], [126, 206, 110], [196, 104, 72], [240, 240, 244], [190, 214, 74], [86, 206, 206]];
/// A ring that spreads where a brush was used.
pub struct Ripple {
    at: [f32; 2],
    radius: f32,
    since: Instant,
}
/// Room that each new cell gets, in world units.
const ROOM: f32 = 9.0;
/// How many cells are added within this radius.
fn crowd(radius: f32) -> u32 {
    ((radius * radius / ROOM) as u32).clamp(1, MOST.min(100))
}

/// The colour of a body with this gene, as in draw.wgsl.
fn hue(h: f32) -> Color32 {
    let c = [0.0, 0.33, 0.67].map(|k: f32| {
        let c = 0.5 + 0.5 * (TAU * (k + h)).cos();
        ((c * c * 1.3 + 0.02).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8
    });
    Color32::from_rgb(c[0], c[1], c[2])
}

/// The colour of a whole body, as `body_color` in draw.wgsl.
fn body(g: &Genes) -> Color32 {
    if palette() == Palette::Species { hue(g.hue) } else { KINDS[g.kind as usize % 4] }
}

/// Gives one organelle this share of the body and takes it evenly from the others.
fn share(genes: &mut Genes, n: usize, v: f32) {
    let rest = 1.0 - genes.want[n];
    let v = v.clamp(0.0, 0.7);
    for (i, w) in genes.want.iter_mut().enumerate() {
        *w = if i == n { v } else if rest > 0.0 { *w * (1.0 - v) / rest } else { (1.0 - v) / (PARTS - 1) as f32 };
    }
}

impl App {
    /// Sends a wish to the world. Some bring in new matter, so the count begins anew.
    pub(super) fn act(&mut self, act: Act) {
        if self.forbidden(Some(&act)) {
            return;
        }
        let (Some(g), Some(live)) = (&self.gfx, &mut self.live) else { return };
        if matches!(act, Act::Copy { .. } | Act::Place { .. }) {
            live.recount = 2;
        }
        self.hearing.tap(match &act {
            Act::Heal(_) => Tap::Heal,
            Act::Breed(_) => Tap::Breed,
            Act::Remove(_) => Tap::Remove,
            Act::Copy { .. } => Tap::Copy,
            Act::Place { .. } => Tap::Place,
            Act::Edit(..) => Tap::Edit,
        });
        // The story of the cell knows who meddled with it.
        let deed = match &act {
            Act::Heal(Cells::One(w)) => Some((w.seed, crate::tale::HEALED)),
            Act::Edit(w, _) => Some((w.seed, crate::tale::EDITED)),
            _ => None,
        };
        if let Some((seed, what)) = deed {
            let age = live.world.age();
            if let Some(n) = live.world.tale.lives.iter().position(|l| !l.over && l.seed == seed) {
                live.world.tale.note(n, age, what);
            }
        }
        live.world.act(&g.device, &g.queue, &g.life, act);
    }

    fn who(&self) -> Option<Who> {
        let live = self.live.as_ref()?;
        live.selected.and(live.looked_at.as_ref()).map(|l| Who::new(l.slot, &l.cell))
    }

    /// Shapes the sea at a place. What is poured in is new matter.
    fn shape(&mut self, what: Shape, at: [f32; 2], radius: f32) {
        if self.forbidden(None) {
            return;
        }
        let (Some(g), Some(live)) = (&self.gfx, &mut self.live) else { return };
        live.recount = 2;
        live.world.shape(&g.device, &g.queue, &g.life, what, at, radius);
    }

    /// The brushes of the sea in a row, to change between them.
    fn sea_brushes(&mut self, k: &mut Kit, chosen: Shape) {
        let wide: Vec<f32> = Shape::ALL.iter().map(|s| k.wide(tr(s.words().0), text(18.0)) + 50.0).collect();
        // Two rows where one is too long.
        let rows = if wide.iter().sum::<f32>() > k.size.x - 200.0 { 2 } else { 1 };
        let each = Shape::ALL.len().div_ceil(rows);
        for (row, (shapes, wide)) in Shape::ALL.chunks(each).zip(wide.chunks(each)).enumerate() {
            let y = k.size.y - 290.0 - 46.0 * (rows - 1 - row) as f32;
            let mut x = (k.size.x - wide.iter().sum::<f32>()) / 2.0;
            for (n, (s, w)) in shapes.iter().zip(wide).enumerate() {
                let r = Rect::from_min_size(pos2(x + 3.0, y - 19.0), vec2(w - 6.0, 38.0));
                x += w;
                let a = k.press(("sea brush", row, n), r).on_hover_text(tr(s.words().1));
                let on = *s == chosen;
                k.ui.painter().rect_filled(r, 19.0, if on { BONE } else { faint(INK, if a.hovered() { 1.0 } else { 0.85 }) });
                let [red, green, blue] = SWATCHES[row * each + n];
                k.dot(pos2(r.left() + 18.0, y), 8.0, Color32::from_rgb(red, green, blue));
                k.ring(pos2(r.left() + 18.0, y), 8.0, 1.0, faint(if on { INK } else { BONE }, 0.5));
                k.plain(pos2(r.left() + 32.0, y), LEFT, tr(s.words().0), text(18.0), if on { INK } else { BONE });
                if a.clicked() {
                    if let Some(b) = &mut self.menus.brush {
                        b.hand = Hand::Sea(*s);
                    }
                }
            }
        }
    }

    /// Does what the brush does at the mouse, if there is one.
    pub(super) fn paint_life(&mut self) {
        let (Some(g), Some(live), Some(b)) = (&self.gfx, &self.live, &mut self.menus.brush) else { return };
        let size = live.world.size;
        let screen = [g.config.width as f32, g.config.height as f32];
        let at = [
            (self.center[0] + (self.cursor.x as f32 - screen[0] / 2.0) / self.zoom).rem_euclid(size[0]),
            self.center[1] + (self.cursor.y as f32 - screen[1] / 2.0) / self.zoom,
        ];
        let radius = b.radius * g.point() / self.zoom;
        b.held = Some(Instant::now());
        let around = Cells::Around { at, radius };
        let mut sea = None;
        let act = match b.hand.clone() {
            Hand::Sea(s) => {
                sea = Some(s);
                Act::Heal(around)
            }
            Hand::Heal => Act::Heal(around),
            Hand::Breed => Act::Breed(around),
            Hand::Remove => Act::Remove(around),
            Hand::Copy(who) => Act::Copy { who, at, radius, count: crowd(radius) },
            Hand::Place(Kept { name, genes, brain, .. }) => {
                let parent = live.world.tree.lines.iter().position(|l| l.name() == name);
                Act::Place { genes, brain, parent, at, radius, count: crowd(radius) }
            }
        };
        if !(0.0..=size[1]).contains(&at[1]) {
            return;
        }
        // One at a time, or they pile up to a solid disc while the button is held.
        if self.menus.ripples.last().is_none_or(|r| r.since.elapsed().as_secs_f32() > 0.4) {
            self.menus.ripples.push(Ripple { at, radius: b.radius, since: Instant::now() });
        }
        match sea {
            Some(s) => self.shape(s, at, radius),
            None => self.act(act),
        }
    }

    /// Healing, removing and shaping go on while the button is held.
    pub(super) fn keep_painting(&mut self) {
        let again = self.menus.brush.as_ref().is_some_and(|b| matches!(b.hand, Hand::Heal | Hand::Remove | Hand::Sea(_)) && b.held.is_some_and(|t| t.elapsed().as_secs_f32() > 0.12));
        if again && self.page == Page::World && self.next.is_none() {
            self.paint_life();
        }
    }

    /// The ring around the mouse, and the ripples it leaves.
    pub(super) fn brush(&mut self, k: &mut Kit) {
        self.menus.ripples.retain(|r| r.since.elapsed().as_secs_f32() < 0.6);
        let (Some(g), Some(live)) = (&self.gfx, &self.live) else { return };
        let wide = live.world.size[0];
        for r in &self.menus.ripples {
            let t = r.since.elapsed().as_secs_f32() / 0.6;
            let mut d = r.at[0] - self.center[0];
            d -= wide * (d / wide).round();
            let p = k.mid() + vec2(d, r.at[1] - self.center[1]) * self.zoom / g.point();
            k.dot(p, r.radius, faint(BONE, 0.16 * (1.0 - t)));
            k.ring(p, r.radius * (1.0 + 0.12 * t), 2.0, faint(BONE, 0.8 * (1.0 - t)));
        }
        if let Some(Hand::Sea(s)) = self.menus.brush.as_ref().map(|b| b.hand.clone()) {
            self.sea_brushes(k, s);
        }
        let (Some(g), Some(b)) = (&self.gfx, &self.menus.brush) else { return };
        let count = crowd(b.radius * g.point() / self.zoom);
        let hint = match &b.hand {
            Hand::Sea(s) => tr(s.words().1).to_string(),
            Hand::Heal => tr("Click to heal the cells in the ring").to_string(),
            Hand::Breed => tr("Click, and the cells in the ring divide").to_string(),
            Hand::Remove => tr("Click to remove the cells in the ring").to_string(),
            Hand::Copy(_) | Hand::Place(..) if count == 1 => tr("Click to add 1 cell").to_string(),
            Hand::Copy(_) | Hand::Place(..) => fill("Click to add {} cells", &[&count]),
        };
        k.note(pos2(k.size.x / 2.0, k.size.y - 236.0), &format!("{hint}. {}", tr("Scroll changes the size, Esc puts it away.")), BONE);
        let Some(m) = k.mouse().filter(|m| self.menus.wheel.is_none() && !k.solid.iter().any(|r| r.contains(*m))) else { return };
        k.ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        k.dot(m, b.radius, faint(BONE, 0.05));
        // A slowly turning ring of dashes.
        for n in 0..24 {
            let a = (n as f32 + 0.15 * k.time) * TAU / 24.0;
            k.arc(m, b.radius, a, a + TAU / 24.0 * 0.6, 2.5, BONE);
        }
        k.dot(m, 3.0, BONE);
        k.icon(b.icon(), m + way(-TAU / 8.0) * (b.radius + 24.0), 28.0, BONE);
    }

    /// Everything that can be done with the cell in the middle.
    pub(super) fn deeds(&mut self, k: &mut Kit) {
        let y = k.size.y - 118.0;
        let marked = self.is_marked();
        let pet = self.is_pet();
        let list: [(&str, Icon, &str, &str); 9] = [
            ("senses", icons::LOOK, tr("Its senses"), tr("See the world only as this cell senses it, and watch how it decides")),
            ("follow", icons::FOLLOW, tr("Follow"), tr("Back in the world, the camera stays with this cell")),
            ("mark", icons::MARK, tr("Mark"), tr("Keep it at hand: marked cells wait at the right side of the world")),
            ("adopt", icons::PET, if pet { tr("Your pet") } else { tr("Adopt") }, tr("Give it a name, get told what happens to it, and follow its children")),
            ("heal", icons::CARE, tr("Heal"), tr("Full health and energy, without poison. Old cells become young again")),
            ("breed", icons::BREED, tr("Divide"), tr("It divides right away, whether it is ready or not")),
            ("copy", icons::COPY, tr("Copy"), tr("Put copies of it anywhere in the water, with all it has learned")),
            ("keep", icons::SAVE, tr("Save genes"), tr("Keep its genes in the gene bank, for every world")),
            ("remove", icons::REMOVE, tr("Remove"), tr("It dies, and its matter goes back into the water")),
        ];
        let gap = 118.0;
        let mut x = k.size.x / 2.0 - gap * 4.0;
        for (id, icon, name, about) in list {
            let pressed = k.act(id, pos2(x, y), icon, name, id == "mark" && marked || id == "adopt" && pet).on_hover_text(about).clicked();
            x += gap;
            let (true, Some(who)) = (pressed, self.who()) else { continue };
            match id {
                "senses" => self.toggle_senses(),
                "mark" => self.mark_here(),
                "adopt" if pet => self.open_pet(),
                "adopt" => self.adopt_here(),
                "heal" => {
                    self.act(Act::Heal(Cells::One(who)));
                    self.tell(tr("Healed"), BONE);
                }
                "breed" => self.act(Act::Breed(Cells::One(who))),
                "remove" => self.act(Act::Remove(Cells::One(who))),
                "copy" => {
                    self.menus.brush = Some(Brush::new(Hand::Copy(who)));
                    self.go(Page::World);
                }
                "keep" => self.keep_genes(),
                _ => {
                    self.follow = true;
                    self.before = self.before.max(45.0);
                    self.go(Page::World);
                }
            }
        }
    }

    pub(super) fn keep_genes(&mut self) {
        let Some(live) = &self.live else { return };
        let Some(close) = &live.looked_at else { return };
        let name = live.world.tree.lines.iter().find(|l| l.slot == close.cell.species).map_or("Vita", |l| l.name()).to_string();
        let kept = Kept { name: name.clone(), genes: close.genes.tidy(), brain: close.brain.clone(), file: None };
        let mut all = read_bank(&self.home);
        if !all.iter().any(|k| k.same(&kept)) {
            all.insert(0, kept);
        }
        self.hearing.tap(Tap::Keep);
        match write_bank(&self.home, &all) {
            Ok(()) => self.tell(fill("The genes of {} are in the gene bank", &[&name]), BONE),
            Err(e) => self.tell(fill("Could not save the genes: {}", &[&e]), crate::ui::TROUBLE),
        }
    }

    fn share_cell(&mut self, cell: &Kept) {
        let folder = share::cells(&self.home);
        match share::write_cell(&folder, cell) {
            Ok(path) => {
                self.tell(fill("Saved as {}", &[&path.display()]), BONE);
                share::open_folder(&folder);
            }
            Err(e) => self.tell(fill("Could not save the genes: {}", &[&e]), crate::ui::TROUBLE),
        }
    }

    /// A file was dropped on the game.
    pub(super) fn dropped(&mut self, path: &Path) {
        let Some(cell) = share::read_cell(path) else {
            self.tell(tr("This is not a cell file of NexEvolution"), crate::ui::TROUBLE);
            return;
        };
        let mut all = read_bank(&self.home);
        if !all.iter().any(|k| k.same(&cell)) {
            all.insert(0, Kept { file: None, ..cell.clone() });
        }
        self.menus.kept = None;
        match write_bank(&self.home, &all) {
            Ok(()) => self.tell(fill("The genes of {} are in the gene bank", &[&cell.name]), BONE),
            Err(e) => self.tell(fill("Could not save the genes: {}", &[&e]), crate::ui::TROUBLE),
        }
    }

    /// The genes of one cell, to be changed.
    pub(super) fn genes(&mut self, k: &mut Kit, close: &Closeup) {
        let c = &close.cell;
        let own = close.genes.tidy();
        // Changes belong to one cell, and are gone when another one is looked at.
        let wish = self.menus.wish.take().filter(|w| w.0 == c.seed).map(|w| w.1);
        let changed = wish.is_some();
        let mut g = wish.unwrap_or(own);
        let before = g;
        let row = |k: &mut Kit, x: f32, y: f32, name: &str, value: String, v: f32, id: usize, rainbow: bool| -> Option<f32> {
            const BAR: f32 = 112.0;
            let bar = Rect::from_min_size(pos2(x + 158.0, y - 2.0), vec2(BAR, 4.0));
            let hit = bar.expand2(vec2(9.0, 15.0));
            k.solid.push(hit);
            let a = k.ui.interact(hit, egui::Id::unique(("gene", id)), egui::Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            let warm = a.hovered() || a.dragged();
            let r = k.words(pos2(x + 146.0, y), RIGHT, name, text(19.0), if warm { BONE } else { faint(BONE, 0.85) });
            debug_assert!(r.left() > 0.0);
            if rainbow {
                let mut m = Mesh::default();
                for n in 0..=24u32 {
                    let t = n as f32 / 24.0;
                    for y in [bar.top() - 1.0, bar.bottom() + 1.0] {
                        m.colored_vertex(pos2(bar.left() + BAR * t, y), hue(t));
                    }
                    if n > 0 {
                        m.add_triangle(n * 2 - 2, n * 2 - 1, n * 2);
                        m.add_triangle(n * 2 - 1, n * 2 + 1, n * 2);
                    }
                }
                k.add(m);
            } else {
                k.ui.painter().rect_filled(bar, 2.0, faint(BONE, 0.22));
                k.ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(BAR * v.clamp(0.0, 1.0), 4.0)), 2.0, BONE);
            }
            let p = pos2(bar.left() + BAR * v.clamp(0.0, 1.0), y);
            k.dot(p, if warm { 9.0 } else { 7.0 }, if rainbow { hue(v) } else { BONE });
            k.ring(p, if warm { 9.0 } else { 7.0 }, 1.5, if rainbow { BONE } else { INK });
            k.words(pos2(bar.right() + 16.0, y), LEFT, value, bold(18.0), if warm { BONE } else { SOFT });
            let m = k.mouse()?;
            (a.is_pointer_button_down_on() || a.dragged()).then(|| ((m.x - bar.left()) / BAR).clamp(0.0, 1.0))
        };
        // Small shares get more room on the bar than large ones.
        const LARGEST: f32 = 0.6;
        let low = (k.size.y - LEAST.y) * 0.4;
        let (left, right) = (48.0, k.size.x - 48.0 - 362.0);
        let scale = |v: f32, a: f32, b: f32| (v / a).ln() / (b / a).ln();
        let back = |t: f32, a: f32, b: f32| a * (b / a).powf(t);
        // The right side has nine pages: what the body is made of, how it is built, what it can do, how it eats, its skin
        // and wall, and two rows below them the second versions of its parts, its guests, and its health.
        let side = self.menus.side;
        let mut x = right + 4.0;
        for (n, t) in [tr("Body"), tr("Shape"), tr("Abilities"), tr("Eating"), tr("Skin"), tr("Copies"), tr("Diet"), tr("Guests"), tr("Health")].into_iter().enumerate() {
            if n == 5 {
                x = right + 4.0;
            }
            let row = if n < 5 { 24.0 } else { 58.0 };
            let on = side == n;
            let w = k.wide(t, jost(19.0));
            let a = k.press(("genes of", n), Rect::from_min_size(pos2(x - 8.0, row - 17.0 + low), vec2(w + 16.0, 34.0)));
            k.words(pos2(x, row + low), LEFT, t, jost(19.0), if on || a.hovered() { BONE } else { SOFT });
            if on {
                k.line(vec![pos2(x, row + 15.0 + low), pos2(x + w, row + 15.0 + low)], 2.0, BONE);
            }
            if a.clicked() {
                self.menus.side = n;
            }
            x += w + 14.0;
        }
        for (n, name) in ORGANELLES.iter().enumerate().filter(|(n, _)| *n < 14 || side == 0) {
            let (x, y) = if n < 14 { (left, 256.0 + 39.0 * n as f32) } else { (right, 138.0 + 38.0 * (n - 14) as f32) };
            let v = g.want[n];
            let value = if v < 0.0995 { fine_percent(v) } else { percent(v) };
            if let Some(t) = row(k, x, y + low, tr(name), value, (v / LARGEST).sqrt(), n, false) {
                share(&mut g, n, t * t * LARGEST);
            }
        }
        // Rows for genes that go from 0 to 1, each with a word about what it does.
        let several = |k: &mut Kit, top: f32, id: usize, list: &mut [(&'static str, &'static str, &mut f32)]| {
            for (n, (name, about, v)) in list.iter_mut().enumerate() {
                let y = top + low + 38.0 * n as f32;
                if let Some(t) = row(k, right, y, tr(name), percent(**v), **v, id + n, false) {
                    **v = t;
                }
                let r = Rect::from_min_max(pos2(right, y - 17.0), pos2(right + 146.0, y + 17.0));
                k.ui.interact(r, egui::Id::unique(("about gene", id + n)), egui::Sense::hover()).on_hover_text(tr(about));
            }
        };
        if side == 1 {
            k.words(pos2(right + 146.0, 126.0 + low), RIGHT, tr("Shape"), jost(24.0), BONE);
            let [long, arms, many, bent] = &mut g.form;
            several(k, 172.0, 120, &mut [
                ("Long", "Long cells glide faster but turn worse, and are harder to swallow", long),
                ("Arms", "Arms catch more food and protect, but slow the cell down", arms),
                ("Number of arms", "From three to five", many),
                ("Bent", "Curved like a banana", bent),
                ("Tail in front", "Pulls instead of pushing: slower, but it steers better", &mut g.rear),
            ]);
            k.words(pos2(right + 146.0, 402.0 + low), RIGHT, tr("Outside and floats"), jost(24.0), BONE);
            let [shell, floats, screen, stalk] = &mut g.coat;
            several(k, 448.0, 130, &mut [
                ("Chalk shell", "Strong armour made of carbon dioxide. It is heavy, so the cell sinks", shell),
                ("Floats", "Gas and oil lift the cell without swimming", floats),
                ("Sunscreen", "Dark pigment against harsh light. It also catches some useful light", screen),
                ("Stalk", "Holds on to rock or the seabed and filters food from the water", stalk),
                ("Spikes", "Hard to swallow, and they hurt whoever does. They slow the cell down", &mut g.spikes),
            ]);
        } else if side == 2 {
            k.words(pos2(right + 146.0, 126.0 + low), RIGHT, tr("Weapons and defences"), jost(24.0), BONE);
            let [darts, venom, antidote, snap] = &mut g.arms;
            several(k, 172.0, 110, &mut [
                ("Darts", "Shot at strangers that touch it, and at attackers", darts),
                ("Venom", "Leaks out and hurts strangers nearby. Darts carry more of it", venom),
                ("Antidote", "Takes the venom of others apart", antidote),
                ("Snap muscles", "Shorten the body in a blink, to jerk away from an attacker", snap),
                ("Alarm light", "Flashes when attacked, which startles the attacker", &mut g.glow),
                ("Eats its own", "From half on, an eater also swallows smaller cells of its own species", &mut g.cannibal),
            ]);
            k.words(pos2(right + 146.0, 442.0 + low), RIGHT, tr("Hardiness"), jost(24.0), BONE);
            let y = |n: usize| 488.0 + low + 38.0 * n as f32;
            // The sea is about 20 degrees warm on average.
            if let Some(t) = row(k, right, y(0), tr("Likes warmth"), format!("{:.0} °C", g.warm * 20.0), scale(g.warm, 0.4, 2.0), 106, false) {
                g.warm = back(t, 0.4, 2.0);
            }
            if let Some(t) = row(k, right, y(1), tr("Helper proteins"), percent(g.helper), g.helper, 107, false) {
                g.helper = t;
            }
            if let Some(t) = row(k, right, y(2), tr("DNA repair"), percent(g.repair), g.repair, 108, false) {
                g.repair = t;
            }
            // What its gene switches do, in words.
            k.words(pos2(right + 146.0, 650.0 + low), RIGHT, tr("Gene switches"), jost(24.0), BONE);
            let on: Vec<_> = g.switches.iter().filter(|s| s.signal != 0.0 && s.change.abs() > 0.05).collect();
            if on.is_empty() {
                k.words(pos2(right + 158.0, 651.0 + low), LEFT, tr("none yet"), text(17.0), SOFT);
            }
            for (n, s) in on.into_iter().enumerate() {
                let (signal, part) = (signal_name(s.signal.abs() as usize - 1), tr(ORGANELLES[(s.part as usize).min(PARTS - 1)]));
                let line = match (s.signal > 0.0, s.change > 0.0) {
                    (true, true) => fill("{} high: more {}", &[&signal, &part]),
                    (true, false) => fill("{} high: less {}", &[&signal, &part]),
                    (false, true) => fill("{} low: more {}", &[&signal, &part]),
                    (false, false) => fill("{} low: less {}", &[&signal, &part]),
                };
                k.words(pos2(k.size.x - 48.0, 688.0 + low + 27.0 * n as f32), RIGHT, &line, text(17.0), SOFT);
            }
        } else if side == 3 {
            k.words(pos2(right + 146.0, 126.0 + low), RIGHT, tr("Ways to eat"), jost(24.0), BONE);
            let [pierce, burst, nibble, pack] = &mut g.eat;
            several(k, 172.0, 140, &mut [
                ("Pierces", "Drills a hole into others and sucks them out, even larger ones", pierce),
                ("Bursts others", "Its poison makes holes in others nearby, and it drinks what leaks out", burst),
                ("Bites off pieces", "Takes bites out of others that are too large to swallow", nibble),
                ("Hunts in groups", "Together, several of them bring down much larger prey", pack),
                ("Digests outside", "Sends its enzymes out to dissolve scraps, as fungi do", &mut g.outside),
            ]);
            k.words(pos2(right + 146.0, 402.0 + low), RIGHT, tr("Cuts through"), jost(24.0), BONE);
            let [cellulose, mesh, chitin, glass] = &mut g.cut;
            let about = "Enzymes that open such walls. Without them, a wall keeps most eaters out";
            several(k, 448.0, 150, &mut [("Cellulose", about, cellulose), ("Bacterial mesh", about, mesh), ("Chitin", about, chitin), ("Glass", about, glass)]);
        } else if side == 4 {
            k.words(pos2(right + 146.0, 126.0 + low), RIGHT, tr("Skin"), jost(24.0), BONE);
            let about = |n: usize| (VERSIONS[n].name, VERSIONS[n].about);
            let with = |n: usize, v| (about(n).0, about(n).1, v);
            let had = g.wall_kinds();
            let [soft, stiff, double, slime] = &mut g.skin;
            several(k, 172.0, 160, &mut [with(0, soft), with(1, stiff), with(2, double), with(3, slime), with(4, &mut g.ether)]);
            k.words(pos2(right + 146.0, 402.0 + low), RIGHT, tr("What its wall is made of"), jost(24.0), BONE);
            // More of one kind means less of the others.
            let mut kinds = had;
            let [cellulose, mesh, chitin, glass] = &mut kinds;
            several(k, 448.0, 170, &mut [with(5, cellulose), with(6, mesh), with(7, chitin), with(8, glass)]);
            if let Some(n) = (0..4).find(|n| kinds[*n] != had[*n]) {
                let rest: f32 = (0..4).filter(|o| *o != n).map(|o| had[o]).sum();
                let room = 1.0 - kinds[n];
                g.walls = std::array::from_fn(|o| if o == n { kinds[n] } else if rest > 0.001 { had[o] / rest * room } else { room / 3.0 });
            }
            if g.want[1] <= 0.0 {
                k.lines(pos2(right, 606.0 + low), 362.0, tr("It has no wall yet. Give it one with the slider on the left.").to_string(), text(17.0), SOFT, egui::Align::Min);
            }
        } else if side == 7 {
            k.words(pos2(right + 146.0, 120.0 + low), RIGHT, tr("Parts that were guests"), jost(24.0), BONE);
            let of = |n: usize| (VERSIONS[n].name, VERSIONS[n].about);
            let [hydro, chroma, tiny, _] = &mut g.guest;
            several(k, 166.0, 220, &mut [(of(9).0, of(9).1, &mut g.nitro), (of(GUESTS).0, of(GUESTS).1, hydro), (of(GUESTS + 1).0, of(GUESTS + 1).1, chroma), (of(GUESTS + 2).0, of(GUESTS + 2).1, tiny)]);
            k.lines(pos2(right, 326.0 + low), 362.0, tr("Mitochondria and chloroplasts have their sliders on the left. In the wild all of these only come from guests: cells that were swallowed or slipped in, and stayed.").to_string(), text(17.0), SOFT, egui::Align::Min);
            let need = if g.want[8] <= 0.0 && g.guest[0].max(g.guest[2]) > 0.0 { tr("Hydrogenosomes and mitosomes need mitochondria, or they do nothing.") } else if g.want[9] <= 0.0 && g.guest[1] > 0.0 { tr("Chromatophores need chloroplasts, or they do nothing.") } else { "" };
            if !need.is_empty() {
                k.lines(pos2(right, 440.0 + low), 362.0, need.to_string(), text(17.0), BONE, egui::Align::Min);
            }
        } else if side == 8 {
            k.words(pos2(right + 146.0, 120.0 + low), RIGHT, tr("Viruses and sex"), jost(24.0), BONE);
            let of = |n: usize| (VERSIONS[n].name, VERSIONS[n].about);
            let [mark, cutting, known, jumping] = &mut g.ill;
            several(k, 166.0, 230, &mut [("Skin mark", "Viruses hold on to it. Each virus only fits marks that are like its own", mark), (of(GUESTS + 3).0, of(GUESTS + 3).1, cutting), (of(GUESTS + 4).0, of(GUESTS + 4).1, jumping), (of(GUESTS + 5).0, of(GUESTS + 5).1, &mut g.bond[0])]);
            let t = if *known > 0.0 { tr("It has cut up a virus before and knows one like it at once.") } else { tr("It does not know any virus yet.") };
            k.lines(pos2(right, 326.0 + low), 362.0, t.to_string(), text(17.0), SOFT, egui::Align::Min);
        } else if side >= 5 {
            // Copied genes: what they changed into, and how much of the new version there is.
            let mut copies = |k: &mut Kit, top: f32, title: &'static str, list: &[usize]| {
                k.words(pos2(right + 146.0, top - 40.0 + low), RIGHT, tr(title), jost(24.0), BONE);
                for (row, n) in list.iter().enumerate() {
                    let v = &VERSIONS[COPIES + n];
                    let value = if *n < 28 { &mut g.kinds[*n] } else { &mut g.leftover };
                    several(k, top + 38.0 * row as f32, 180 + n, &mut [(v.name, v.about, value)]);
                }
            };
            if side == 5 {
                copies(k, 160.0, "Second versions of parts", &[0, 1, 2, 3, 26, 27, 4, 5, 6, 7, 8, 9, 10, 11]);
            } else {
                copies(k, 160.0, "Second ways to feed", &[16, 17, 18, 19, 12, 13, 14, 15, 28]);
                copies(k, 546.0, "Life and mind", &[20, 21, 22, 23, 24, 25]);
                several(k, 774.0, 210, &mut [("Own smell", "Relatives smell alike and find each other by it. Prey that smells like its hunter often gets away", &mut g.odor)]);
            }
        } else {
            k.words(pos2(right + 146.0, 94.0 + low), RIGHT, tr("Share of the body"), jost(24.0), BONE);
            k.words(pos2(right + 146.0, 542.0 + low), RIGHT, tr("The whole cell"), jost(24.0), BONE);
            let y = |n: usize| 588.0 + low + 38.0 * n as f32;
            if let Some(t) = row(k, right, y(0), tr("Size"), thousands(g.size as u32), scale(g.size, 40.0, 1150.0), 100, false) {
                g.size = back(t, 40.0, 1150.0);
            }
            if let Some(t) = row(k, right, y(1), tr("Lifespan"), clock(g.life as f64), scale(g.life, 30.0, 5000.0), 101, false) {
                g.life = back(t, 30.0, 5000.0);
            }
            if let Some(t) = row(k, right, y(2), tr("Color"), String::new(), g.hue, 102, true) {
                g.hue = t.min(0.999);
            }
            let prey = if g.taste > 0.6 { tr("Animals") } else if g.taste < 0.4 { tr("Plants") } else { tr("Both") };
            if let Some(t) = row(k, right, y(3), tr("Hunts"), prey.into(), g.taste, 103, false) {
                g.taste = t;
            }
            if let Some(t) = row(k, right, y(4), tr("Light skin"), percent(g.skin_light * 2.0), g.skin_light * 2.0, 104, false) {
                g.skin_light = t * 0.5;
            }
            if let Some(t) = row(k, right, y(5), tr("Vent skin"), percent(g.skin_vent), g.skin_vent, 105, false) {
                g.skin_vent = t;
            }
        }
        let changed = changed || g != before;
        if changed {
            self.menus.wish = Some((c.seed, g));
            let new = g.tidy();
            let founder = self.live.as_ref().and_then(|l| l.world.tree.lines.iter().find(|l| l.slot == c.species)).map(|l| l.genes);
            let mut t = String::new();
            if new.kind != own.kind {
                t = fill("Its way of life becomes: {}. ", &[&tr(Group::likely(&new).name())]);
            }
            if founder.is_some_and(|f| distance(&f, &new) >= SPLIT) {
                t += tr("It starts a new species. ");
            }
            t += tr("The cell rebuilds itself bit by bit, as its old parts wear out.");
            k.note(pos2(k.size.x / 2.0, k.size.y - 186.0), &t, BONE);
            let mid = pos2(k.size.x / 2.0, k.size.y - 114.0);
            let give = k.bar("give genes", Rect::from_center_size(mid - vec2(66.0, 0.0), vec2(250.0, 60.0)), tr("Give it these genes")).clicked();
            if k.quiet("old genes", mid + vec2(84.0, 0.0), LEFT, tr("Undo"), 21.0, SOFT).clicked() {
                self.menus.wish = None;
            }
            if let (true, Some(who)) = (give, self.who()) {
                self.act(Act::Edit(who, new));
                self.menus.wish = None;
                self.tell(tr("It has its new genes"), BONE);
            }
        } else {
            k.note(pos2(k.size.x / 2.0, k.size.y - 186.0), tr("Drag a line to change a gene"), SOFT);
            self.deeds(k);
        }
    }

    /// Genes to bring into this world: the ones that were kept, and every species that ever lived here.
    pub(super) fn bank(&mut self, k: &mut Kit) {
        let whole = k.whole();
        k.solid.push(whole);
        k.ui.painter().rect_filled(whole, 0.0, faint(INK, 0.93));
        let Some(live) = &self.live else { return };
        let kept = read_bank_once(&mut self.menus.kept, &self.home);
        // The dead come first, since they are the ones to bring back.
        let mut lines: Vec<(Kept, u32, f64)> = live.world.tree.lines.iter().filter(|l| l.notable()).map(|l| (Kept { name: l.name().to_string(), genes: l.genes, brain: Vec::new(), file: None }, if l.alive() { l.now } else { 0 }, l.ended)).collect();
        lines.sort_by(|a, b| (a.2 < 0.0).cmp(&(b.2 < 0.0)).then(b.2.total_cmp(&a.2)).then(b.1.cmp(&a.1)));
        let mut chosen = None;
        let mut gone = None;
        let mut shared = None;
        let area = |x: f32, k: &Kit| Rect::from_min_max(pos2(x, 226.0), pos2(x + k.size.x / 2.0 - 120.0, k.size.y - 40.0));
        const ROW: f32 = 58.0;
        k.words(pos2(102.0, 112.0), LEFT, tr("Choose genes, then click in the water to put new cells there."), text(20.0), SOFT);
        let second = k.size.x / 2.0 + 40.0;
        k.words(pos2(102.0, 186.0), LEFT, tr("Saved genes"), jost(28.0), BONE);
        k.words(pos2(second + 22.0, 186.0), LEFT, tr("Species of this world"), jost(28.0), BONE);
        if kept.is_empty() {
            k.lines(pos2(102.0, 236.0), 560.0, tr("Nothing here yet. Click a cell and save its genes."), text(20.0), SOFT, egui::Align::Min);
        }
        let all: [(f32, Vec<(Kept, Option<String>)>); 2] = [
            (80.0, kept.iter().map(|k| (k.clone(), k.file.is_some().then(|| tr("from a file").to_string()))).collect()),
            (second, lines.into_iter().map(|(k, now, ended)| {
                let about = if ended >= 0.0 { Some(fill("died out at {}", &[&clock(ended)])) } else { (now > 0).then(|| cells(now)) };
                (k, about)
            }).collect()),
        ];
        for (side, (x, list)) in all.into_iter().enumerate() {
            let area = area(x, k);
            k.ui.scope_builder(egui::UiBuilder::new().max_rect(area).id_salt(("bank", side)), |ui| {
                egui::ScrollArea::vertical().id_salt(("list", side)).auto_shrink([false, false]).show(ui, |ui| {
                    for (n, (g, about)) in list.iter().enumerate() {
                        let (r, a) = ui.allocate_exact_size(vec2(area.width() - 20.0, ROW), egui::Sense::click());
                        if !ui.is_rect_visible(r) {
                            continue;
                        }
                        let a = a.on_hover_cursor(egui::CursorIcon::PointingHand);
                        let cross = pos2(r.right() - 30.0, r.center().y);
                        let own = side == 0 && g.file.is_none();
                        let on = |p: egui::Pos2| own && ui.ctx().pointer_hover_pos().is_some_and(|m| m.distance(p) < 22.0);
                        let give = cross - vec2(52.0, 0.0);
                        let (on_cross, on_give) = (on(cross), on(give));
                        let a = if on_give { a.on_hover_text(tr("Save this cell as a small file, to share it")) } else { a };
                        let paint = ui.painter();
                        if a.hovered() {
                            paint.rect_filled(r, ROW / 2.0, faint(BONE, 0.12));
                        }
                        // A small cell in the colour and size of its body.
                        let at = pos2(r.left() + 42.0, r.center().y);
                        let size = 8.0 + 12.0 * (g.genes.size / 1150.0).sqrt();
                        paint.circle_filled(at, size, faint(body(&g.genes), 0.25));
                        paint.circle_stroke(at, size, egui::Stroke::new(3.0, body(&g.genes)));
                        let kind = g.genes.kind as usize % 4;
                        paint.circle_filled(at, 4.0, KINDS[kind]);
                        paint.text(pos2(r.left() + 80.0, r.center().y - 10.0), LEFT, &g.name, italic(23.0), BONE);
                        let mut t = tr(Group::likely(&g.genes).name()).to_string();
                        if let Some(more) = about {
                            t = format!("{t}, {more}");
                        }
                        paint.text(pos2(r.left() + 80.0, r.center().y + 14.0), LEFT, t, text(17.0), SOFT);
                        if own && a.hovered() {
                            for (width, points) in icons::SAVE {
                                let points = points.iter().map(|p| give + (vec2(p[0], p[1]) - vec2(14.0, 14.0)) * 0.8).collect();
                                paint.add(egui::Shape::line(points, egui::Stroke::new(width * 0.9, if on_give { BONE } else { SOFT })));
                            }
                            for d in [vec2(6.0, 6.0), vec2(6.0, -6.0)] {
                                paint.line_segment([cross - d, cross + d], egui::Stroke::new(2.0, if on_cross { BONE } else { SOFT }));
                            }
                        }
                        if a.clicked() {
                            if on_cross {
                                gone = Some(n);
                            } else if on_give {
                                shared = Some(g.clone());
                            } else {
                                chosen = Some(g.clone());
                            }
                        }
                    }
                });
            });
        }
        if let Some(n) = gone {
            let mut all = self.menus.kept.take().unwrap_or_default();
            all.remove(n);
            all.retain(|k| k.file.is_none());
            if let Err(e) = write_bank(&self.home, &all) {
                self.tell(fill("Could not save the genes: {}", &[&e]), crate::ui::TROUBLE);
            }
        }
        if let Some(g) = shared {
            self.share_cell(&g);
        }
        let folder = k.quiet("cell folder", pos2(k.size.x / 2.0 - 60.0, 186.0), RIGHT, tr("Open the folder of shared cells"), 19.0, SOFT);
        if folder.on_hover_text(tr("Put cell files from others in there, or drop them on the game. They appear in this list")).clicked() {
            share::open_folder(&share::cells(&self.home));
        }
        if let Some(g) = chosen {
            self.menus.brush = Some(Brush::new(Hand::Place(g)));
            self.go(Page::World);
        }
        if k.back(tr("Gene bank")) {
            self.go(Page::World);
        }
    }
}

fn read_bank_once<'a>(kept: &'a mut Option<Vec<Kept>>, home: &Path) -> &'a [Kept] {
    kept.get_or_insert_with(|| {
        let mut all = read_bank(home);
        // Files of cells that are in the bank anyway are not listed twice.
        let more: Vec<Kept> = share::read_cells(&share::cells(home)).into_iter().filter(|f| !all.iter().any(|k| k.same(f))).collect();
        all.extend(more);
        all
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_always_make_one_body() {
        let mut g = <Genes as bytemuck::Zeroable>::zeroed();
        g.want[3] = 1.0;
        for (n, v) in [(3, 0.2), (8, 0.5), (8, 0.0), (0, 0.6)] {
            share(&mut g, n, v);
            assert!((g.want.iter().sum::<f32>() - 1.0).abs() < 1e-4 && (g.want[n] - v).abs() < 1e-6);
        }
    }
}
