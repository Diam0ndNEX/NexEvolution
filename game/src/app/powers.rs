//! What the player can do to life: brushes for many cells, the genes of one cell, and the gene bank.
use super::*;
use crate::sound::Tap;
use crate::god::{Act, Cells, Who, MOST};
use crate::groups::Group;
use crate::lang::cells;
use crate::shape::Shape;
use crate::share::{self, read_bank, write_bank, Kept};
use crate::species::Genes;
use crate::ui::palette::{palette, Palette};
use crate::ui::{faint, icons, icons::Icon, italic, jost, text, way, BONE, KINDS, LEFT, RIGHT, SOFT};
use egui::{pos2, vec2, Rect};
use std::f32::consts::TAU;

/// What a click in the water does while a brush is in the hand.
#[derive(Clone, Debug, PartialEq)]
pub enum Hand {
    Heal,
    Breed,
    Remove,
    Evolve,
    Shock,
    Sleep,
    Copy(Who),
    /// Genes from the bank, with the name of their species.
    Place(Kept),
    /// Rock, warmth, light or something in the water.
    Sea(Shape),
    /// Something that happens at a place, a `CALL_` of tree.rs.
    Call(u32),
}
pub struct Brush {
    pub hand: Hand,
    /// On the screen, in points.
    pub radius: f32,
    /// The button is held down, and when it last did something.
    pub held: Option<Instant>,
}
impl Ripple {
    pub fn new(at: [f32; 2], radius: f32) -> Self {
        Self { at, radius, since: Instant::now() }
    }
}
impl Brush {
    pub fn new(hand: Hand) -> Self {
        let radius = if matches!(hand, Hand::Copy(_) | Hand::Place(..)) { 60.0 } else { 110.0 };
        Self { hand, radius, held: None }
    }
    fn icon(&self) -> Icon {
        match self.hand {
            Hand::Heal => icons::CARE,
            Hand::Breed => icons::DIVIDE,
            Hand::Remove => icons::REMOVE,
            Hand::Evolve => icons::GENES,
            Hand::Shock => icons::POWERS,
            Hand::Sleep => icons::MOON,
            Hand::Copy(_) => icons::COPY,
            Hand::Place(..) => icons::PLACE,
            Hand::Sea(s) => super::sea::shape_icon(s),
            Hand::Call(c) => super::nature::call_icon(c),
        }
    }
}
/// A ring that spreads where a brush was used.
pub struct Ripple {
    at: [f32; 2],
    radius: f32,
    since: Instant,
}
/// What can be done to living cells: the brush, its icon, its name and what it does.
pub fn deeds() -> [(Hand, Icon, &'static str, &'static str); 6] {
    [
        (Hand::Heal, icons::CARE, tr("Heal"), tr("Full health and energy, without poison or viruses, and from then on it knows the virus that it had. Old cells become young again")),
        (Hand::Breed, icons::DIVIDE, tr("Divide"), tr("It divides right away, whether it is ready or not")),
        (Hand::Remove, icons::REMOVE, tr("Remove"), tr("It dies, and its matter goes back into the water")),
        (Hand::Evolve, icons::GENES, tr("Rays"), tr("Changes several genes of each cell at once and breaks some of its DNA. Most changes harm, a few open a new way to live. In real life, breeders have made over 3,000 kinds of plants with rays")),
        (Hand::Shock, icons::POWERS, tr("Lightning"), tr("Kills whoever is close and stuns the rest. Real lightning spreads out at the surface of the sea, so only the nearest are in danger")),
        (Hand::Sleep, icons::MOON, tr("Sleep"), tr("The cells shut themselves in as cysts and rest until life outside looks good. Real cysts have woken up after hundreds of years in the mud")),
    ]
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

impl App {
    /// Sends a wish to the world. Some bring in new matter, so the count begins anew.
    pub(super) fn act(&mut self, act: Act) {
        let (Some(g), Some(live)) = (&self.gfx, &mut self.live) else { return };
        if matches!(act, Act::Copy { .. } | Act::Place { .. }) {
            live.recount = 2;
        }
        self.hearing.tap(match &act {
            Act::Heal(_) => Tap::Heal,
            Act::Breed(_) => Tap::Breed,
            Act::Remove(_) | Act::Shock(_) => Tap::Remove,
            Act::Evolve(_) => Tap::Edit,
            Act::Sleep(_) => Tap::Pause,
            Act::Copy { .. } => Tap::Copy,
            Act::Place { .. } | Act::Hatch { .. } => Tap::Place,
            Act::Edit(..) | Act::Reform(..) | Act::Rewire(..) => Tap::Edit,
        });
        // The story of the cell knows who meddled with it.
        let deed = match &act {
            Act::Heal(Cells::One(w)) => Some((w.seed, crate::tale::HEALED)),
            Act::Edit(w, _) | Act::Reform(w, _) | Act::Rewire(w, _) => Some((w.seed, crate::tale::EDITED)),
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

    pub(super) fn who(&self) -> Option<Who> {
        let live = self.live.as_ref()?;
        live.selected.and(live.looked_at.as_ref()).map(|l| Who::new(l.slot, &l.cell))
    }

    /// Shapes the sea at a place. What is poured in is new matter.
    pub(super) fn shape(&mut self, what: Shape, at: [f32; 2], radius: f32) {
        let (Some(g), Some(live)) = (&self.gfx, &mut self.live) else { return };
        if what == Shape::Virus {
            // Each virus only fits those with a mark like its own.
            let chosen = live.looked_at.as_ref().filter(|_| live.selected.is_some()).map(|c| c.genes.ill[0]);
            let common = || live.world.tree.lines.iter().filter(|l| l.alive()).max_by_key(|l| l.now).map_or(0.5, |l| l.genes.ill[0]);
            live.world.strain = chosen.unwrap_or_else(common);
        }
        live.recount = 2;
        live.world.shape(&g.device, &g.queue, &g.life, what, at, radius);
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
        // Once is enough for what shakes the whole sea.
        if let Hand::Call(call) = b.hand {
            self.menus.ripples.push(Ripple::new(at, b.radius));
            if self.call_up(call, at[0] / size[0]) {
                self.menus.brush = None;
            }
            return;
        }
        let around = Cells::Around { at, radius };
        let mut sea = None;
        let act = match b.hand.clone() {
            Hand::Call(_) => return,
            Hand::Sea(s) => {
                sea = Some(s);
                Act::Heal(around)
            }
            Hand::Heal => Act::Heal(around),
            Hand::Breed => Act::Breed(around),
            Hand::Remove => Act::Remove(around),
            Hand::Evolve => Act::Evolve(around),
            Hand::Shock => Act::Shock(around),
            Hand::Sleep => Act::Sleep(around),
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
            self.menus.ripples.push(Ripple::new(at, b.radius));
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
        let (Some(g), Some(b)) = (&self.gfx, &self.menus.brush) else { return };
        let count = crowd(b.radius * g.point() / self.zoom);
        let hint = match &b.hand {
            Hand::Sea(s) => tr(s.words().1).to_string(),
            Hand::Call(c) => super::nature::call_words(*c).1.to_string(),
            Hand::Heal => tr("Click to heal the cells in the ring").to_string(),
            Hand::Breed => tr("Click, and the cells in the ring divide").to_string(),
            Hand::Remove => tr("Click to remove the cells in the ring").to_string(),
            Hand::Evolve => tr("Click, and the genes of the cells in the ring change").to_string(),
            Hand::Shock => tr("Click, and lightning strikes the middle of the ring").to_string(),
            Hand::Sleep => tr("Click, and the cells in the ring shut themselves in and rest").to_string(),
            Hand::Copy(_) | Hand::Place(..) if count == 1 => tr("Click to add 1 cell").to_string(),
            Hand::Copy(_) | Hand::Place(..) => fill("Click to add {} cells", &[&count]),
        };
        let icon = b.icon();
        // What the brush does, how large it is, and how to put it away.
        let (radius, sea) = (b.radius, matches!(b.hand, Hand::Sea(_)));
        let size = |r: f32| (r / 18.0f32).ln() / (420.0f32 / 18.0).ln();
        let words = k.wide(&hint, text(18.0)).max(230.0);
        let wide = words + 60.0 + 200.0 + if sea { 150.0 } else { 0.0 } + 66.0;
        let r = Rect::from_center_size(pos2(k.size.x / 2.0, k.size.y - 212.0), vec2(wide, 62.0));
        k.panel(r, 31.0);
        k.icon(icon, pos2(r.left() + 34.0, r.center().y), 28.0, BONE);
        k.plain(pos2(r.left() + 60.0, r.center().y - 11.0), LEFT, &hint, text(18.0), BONE);
        k.plain(pos2(r.left() + 60.0, r.center().y + 12.0), LEFT, tr("Scroll changes the size, Esc puts it away."), text(16.0), SOFT);
        let mut x = r.left() + 60.0 + words + 24.0;
        let new = k.slide("brush size", Rect::from_min_size(pos2(x, r.center().y - 12.0), vec2(150.0, 24.0)), size(radius), None);
        x += 176.0;
        let undo = sea && k.button("undo brush", Rect::from_min_size(pos2(x, r.center().y - 20.0), vec2(136.0, 40.0)), Some(icons::UNDO), tr("Undo"), false).on_hover_text(tr("Takes back the last stroke on the ground")).clicked();
        let away = k.small("brush away", pos2(r.right() - 32.0, r.center().y), 19.0, icons::CLOSE, false, tr("Put it away")).clicked();
        if let (Some(v), Some(b)) = (new, &mut self.menus.brush) {
            b.radius = 18.0 * (420.0f32 / 18.0).powf(v);
        }
        if undo {
            self.take_back();
        }
        if away {
            self.menus.brush = None;
            return;
        }
        let Some(b) = &self.menus.brush else { return };
        let Some(m) = k.mouse().filter(|m| self.menus.wheel.is_none() && !k.solid.iter().any(|r| r.contains(*m))) else { return };
        k.ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        k.dot(m, b.radius, faint(BONE, 0.05));
        // A slowly turning ring of dashes.
        for n in 0..24 {
            let a = (n as f32 + 0.15 * k.time) * TAU / 24.0;
            k.arc(m, b.radius, a, a + TAU / 24.0 * 0.6, 2.5, BONE);
        }
        k.dot(m, 3.0, BONE);
        k.icon(icon, m + way(-TAU / 8.0) * (b.radius + 24.0), 28.0, BONE);
    }

    pub(super) fn keep_genes(&mut self) {
        if let Some(g) = self.live.as_ref().and_then(|l| l.looked_at.as_ref()).map(|l| l.genes.tidy()) {
            self.keep_these(g);
        }
    }
    /// Puts genes into the bank, with the name and the brain of the chosen cell.
    pub(super) fn keep_these(&mut self, genes: Genes) {
        let Some(live) = &self.live else { return };
        let Some(close) = &live.looked_at else { return };
        let name = live.world.tree.lines.iter().find(|l| l.slot == close.cell.species).map_or("Vita", |l| l.name()).to_string();
        let kept = Kept { name: name.clone(), genes, brain: close.brain.clone(), file: None };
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
