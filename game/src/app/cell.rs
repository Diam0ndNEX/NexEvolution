//! Looking into one cell: how it is, what it is made of, and its chemistry.
use super::*;
use crate::groups::{self, Group};
use crate::types::Type;
use crate::lang::{german, tenths, thousands};
use super::sea::EDGE;
use crate::parts::VERSIONS;
use crate::species::{Genes, JOBS, LESSONS, ORGANELLES};
use crate::ui::{bold, faint, icons, icons::Icon, italic, jost, pale, text, way, BLUE, BONE, GOLD, GOOD, KINDS, LEFT, MID, RIGHT, SOFT, TROUBLE};
use crate::world::{Cell, PATCH_VOLUME, SALTS_IN_WATER};
use egui::{pos2, vec2, Align, Pos2, Rect};
use std::f32::consts::PI;

/// How wide the panel beside the cell is.
pub const PANEL: f32 = 548.0;
/// Where the cell lies on a screen of this size, and how large it is.
pub fn place(size: egui::Vec2) -> (Pos2, f32) {
    let wide = size.x - PANEL - 2.0 * EDGE;
    (pos2(wide / 2.0, 96.0 + (size.y - 96.0 - 190.0) / 2.0), (wide * 0.27).min((size.y - 286.0) * 0.33))
}

/// Which organelle each kind of part belongs to, in the order of parts.wgsl.
const ORGANELLE_OF: [usize; 19] = [5, 6, 99, 13, 12, 7, 2, 99, 9, 8, 11, 10, 14, 99, 99, 16, 99, 99, 22];
/// Organelles that are not single parts lie at the same place in every cell: angle and distance from the middle.
const SPREAD: [(usize, f32, f32, f32); 9] = [
    (0, -0.35, 0.99, 13.0),
    (1, 1.15, 1.03, 13.0),
    (4, 2.75, 0.5, 13.0),
    (15, 0.85, 0.72, 13.0),
    (17, -0.3, 0.68, 13.0),
    (18, 0.55, 0.9, 13.0),
    (19, 2.3, 0.88, 13.0),
    (20, PI, 1.06, 20.0),
    (21, -2.4, 1.1, 18.0),
];
const PUMPS: (usize, f32, f32, f32) = (23, 0.12, 0.97, 13.0);

/// The parts of a cell in groups, for the list of its body.
pub const GROUPS: [(&str, &[usize]); 6] = [
    ("Skin and shape", &[0, 1, 18, 19, 17]),
    ("Energy", &[8, 9, 23]),
    ("Genes and proteins", &[2, 3, 4, 5, 7, 16]),
    ("Food and stores", &[12, 10, 6, 13]),
    ("Water and waste", &[14, 11, 15]),
    ("Moving and sensing", &[20, 21, 22]),
];
/// What stands for each organelle in lists.
fn part_icon(o: usize) -> Icon {
    match o {
        0 => icons::ONE_CELL,
        1 | 19 => icons::ROCK,
        2 | 3 | 16 => icons::GENES,
        4 | 5 | 7 => icons::GROUP,
        8 => icons::HEAT,
        9 => icons::SUN,
        10 | 12 => icons::GRAIN,
        6 | 13 => icons::DROP,
        11 | 15 => icons::CLEAN,
        14 => icons::OXYGEN,
        17 | 18 => icons::STRIP,
        20 | 21 => icons::WIND,
        22 => icons::EYE,
        _ => icons::POWERS,
    }
}
/// One thing that goes on inside a cell: its name, its picture, and the part and the words of each step.
type Flow = (&'static str, Icon, Vec<(usize, &'static str)>);
/// What the cell with these genes does all the time.
fn flows(c: &Cell, g: &Genes) -> Vec<Flow> {
    let has = |o: usize| c.org[o] > 0;
    let pick = |list: &[(usize, &'static str)]| list.iter().filter(|s| s.0 >= 24 || has(s.0)).copied().collect::<Vec<_>>();
    let burn = if has(8) { (8, tr("Mitochondria burn sugar with oxygen and make ATP")) } else { (0, tr("The skin itself makes energy: it lets charged particles flow back in")) };
    let mut energy = vec![burn];
    energy.extend(pick(&[(23, tr("Pumps push sodium out, which charges the skin again")), (20, tr("The tail takes its share with every beat")), (4, tr("The rest mostly goes into building proteins"))]));
    let food = if has(9) {
        pick(&[(0, tr("Light and carbon dioxide come in")), (9, tr("Chloroplasts turn them into sugar and oxygen")), (13, tr("What is left over is stored for the night")), (8, tr("Mitochondria burn it when it is dark"))])
    } else if has(12) {
        pick(&[(0, tr("The skin closes around a bite")), (12, tr("It ends up in a food vacuole")), (10, tr("Lysosomes pour in enzymes, and it falls apart")), (8, tr("Mitochondria burn the sugar from it")), (13, tr("The storage vacuole keeps what is left"))])
    } else if g.skin_light > 0.0 {
        pick(&[(0, tr("Light falls on the skin, which catches it itself")), (4, tr("Enzymes build sugar from it and from carbon dioxide")), (13, tr("The storage vacuole keeps what is left"))])
    } else {
        pick(&[(0, tr("Sugar slips in through the skin")), (4, tr("Enzymes that float everywhere take it apart")), (13, tr("The storage vacuole keeps what is left"))])
    };
    let protein = if has(2) {
        pick(&[(2, tr("The nucleus copies a gene into RNA")), (4, tr("Ribosomes read it and line up amino acids")), (5, tr("The rough ER folds the chain into shape")), (7, tr("The Golgi sorts it and packs it up")), (17, tr("A vesicle carries it along the tracks")), (0, tr("It is built into the skin"))])
    } else {
        pick(&[(24, tr("The loose DNA is copied into RNA")), (4, tr("Ribosomes start reading before the copy is finished")), (0, tr("The new protein drifts to its place"))])
    };
    let mut waste = pick(&[(15, tr("Proteasomes shred damaged proteins")), (11, tr("Peroxisomes destroy harmful peroxide")), (10, tr("Lysosomes digest worn-out parts"))]);
    waste.push((0, tr("What nobody can use leaves the cell")));
    let mut water = vec![(0, tr("Water seeps in, because it is saltier inside"))];
    if has(14) {
        water.extend([(14, tr("The water pump fills up")), (14, tr("It squeezes the water out before the cell bursts"))]);
    } else {
        water.push(if has(1) { (1, tr("It has no pump. The wall holds against the pressure")) } else { (0, tr("It has neither pump nor wall, so it must not take in too much")) });
    }
    vec![(tr("Energy"), icons::HEAT, energy), (tr("Food"), icons::GRAIN, food), (tr("Proteins"), icons::GENES, protein), (tr("Waste"), icons::CLEAN, waste), (tr("Water"), icons::DROP, water)]
}
/// Seconds that each step of these stays.
const STEP: f32 = 3.2;

/// What is open on the page of a cell.
#[derive(Default)]
pub struct Body {
    /// Which of the flows is shown, and since when.
    flow: Option<(usize, f32)>,
}
impl Body {
    /// Shows one of the flows from its second step on.
    pub fn show(&mut self, n: usize) {
        self.flow = Some((n, 0.0));
    }
}

/// What the first 16 signals of a cell stand for, in the order of life.wgsl.
pub const SENSES: [&str; 16] = [
    "Always on", "Light", "Light to one side", "Light ahead", "Food to one side", "Food ahead", "Prey to one side", "Prey ahead", "Enemy to one side", "Enemy ahead", "Energy", "Touch", "Sugar", "Food here", "Inner clock", "Chance",
];
/// The senses in signals 32 to 42.
pub const MORE_SENSES: [&str; 13] = ["Warmth", "Salt", "Sourness", "Oxygen", "Movement nearby", "Up to one side", "Up ahead", "Own kind", "Flashes", "Broken DNA", "Stress", "Smell of its kind", "Its kind to one side"];
/// The senses in signals 48 to 55.
pub const NEW_SENSES: [&str; 8] = ["Food it can use", "Usable food to one side", "Usable food ahead", "Danger here", "Danger to one side", "Danger ahead", "Rough water", "Poisoned"];
/// The senses in signals 64 to 75.
pub const SIGHTS: [&str; 12] = ["Prey in sight to one side", "Prey in sight ahead", "Enemy in sight to one side", "Enemy in sight ahead", "Flash to one side", "Flash ahead", "Touch to one side", "Touch ahead", "Alarm smell", "Alarm smell to one side", "Pressure", "Parasite inside"];
/// Signals 16 to 19 and 56 to 63 only speak to other parts of the brain.
pub const THOUGHTS: [&str; 12] = ["Thought 1", "Thought 2", "Thought 3", "Thought 4", "Thought 5", "Thought 6", "Thought 7", "Thought 8", "Thought 9", "Thought 10", "Thought 11", "Thought 12"];
/// What signals 20 to 31 make a cell do.
pub const DEEDS: [&str; 12] = ["Alarm", "Stretch", "Smell", "Flash", "Sink", "Grip", "Grow", "Rest", "Swim", "Turn", "Eat", "Divide"];

/// After how many seconds a thought has mostly faded that is linked to itself this strongly. See `fades` in life.wgsl.
fn remembers(link: f32) -> f32 {
    (4.1 * link.abs() / 2.4).exp() - 1.0
}
/// The name of a signal: a sense, something the cell does, or a thought of its own.
pub(super) fn signal_name(n: usize) -> &'static str {
    match n {
        0..16 => tr(SENSES[n]),
        20..32 => tr(DEEDS[n - 20]),
        32..45 => tr(MORE_SENSES[n - 32]),
        48..56 => tr(NEW_SENSES[n - 48]),
        64..76 => tr(SIGHTS[n - 64]),
        16..20 => tr(THOUGHTS[n - 16]),
        56..64 => tr(THOUGHTS[n - 52]),
        _ => "",
    }
}

pub fn percent(v: f32) -> String {
    format!("{:.0}{}", v * 100.0, sign())
}
/// The same with one decimal, for small shares.
pub(super) fn fine_percent(v: f32) -> String {
    format!("{}{}", tenths(v * 100.0), sign())
}
/// German puts a space before the percent sign.
fn sign() -> &'static str {
    if german() { "\u{a0}%" } else { "%" }
}

pub(super) fn live_name(live: Option<&Live>) -> Option<String> {
    live?.world.tale.pet.as_ref().map(|p| p.name.clone())
}

impl App {
    pub(super) fn look_inside(&mut self, k: &mut Kit) {
        let Some(close) = self.live.as_ref().filter(|l| l.selected.is_some()).and_then(|l| l.looked_at.clone()) else {
            if self.next.is_none() {
                self.go(Page::World);
            }
            return;
        };
        let (middle, full) = place(k.size);
        // The neighbours step back, so the words stay easy to read.
        k.around(middle, full * 1.25, full * 2.1, 0.82);
        let c = &close.cell;
        // Where the cell is on the screen, from the same numbers as the picture.
        let g = self.gfx.as_ref().unwrap();
        let hold = self.hold.unwrap_or_default();
        let scale = self.zoom / g.point();
        let at = k.mid() - vec2(hold[0], hold[1]) * scale;
        let radius = c.radius * scale;
        // What lies on the cell waits until the camera has arrived.
        let there = 1.0 - ((at - middle).length() / 60.0 + (radius / full - 1.0).abs() * 6.0).clamp(0.0, 1.0);
        let seen = k.opacity();
        self.cell_name(k, &close);
        let r = Rect::from_min_max(pos2(k.size.x - EDGE - PANEL, EDGE), pos2(k.size.x - EDGE, k.size.y - EDGE));
        k.panel(r, 25.0);
        let tabs = [(icons::CARE, tr("Life")), (icons::ORGANELLE, tr("Body")), (icons::POWERS, tr("Brain")), (icons::GENES, tr("Change"))];
        let each = (r.width() - 40.0 - 18.0) / 4.0;
        for (n, (icon, t)) in tabs.into_iter().enumerate() {
            if k.button(("tab", n), Rect::from_min_size(r.min + vec2(20.0 + (each + 6.0) * n as f32, 18.0), vec2(each, 44.0)), Some(icon), t, self.menus.tab == n).clicked() {
                self.menus.tab = n;
            }
        }
        let area = Rect::from_min_max(r.min + vec2(20.0, 76.0), r.max - vec2(20.0, 16.0));
        match self.menus.tab {
            0 => self.life(k, &close, area),
            1 => self.body(k, &close, area),
            2 => {
                k.plain(area.min + vec2(2.0, 18.0), LEFT, tr("How it decides"), jost(25.0), BONE);
                let y = k.lines(area.min + vec2(2.0, 38.0), area.width() - 10.0, tr("Senses on the left, decisions on the right. Thoughts only speak to other parts of the brain. Point at something to see its links, and click a sense to switch it off or on."), text(17.0), SOFT, Align::Min).bottom();
                let b = Rect::from_min_size(pos2(area.left(), area.bottom() - 46.0), vec2(area.width(), 46.0));
                if k.button("senses", b, Some(icons::EYE), tr("See the sea as it does"), true).clicked() {
                    self.toggle_senses();
                }
                self.brain(k, &close, Rect::from_min_max(pos2(area.left(), y + 22.0), pos2(area.right(), b.top() - 16.0)));
            }
            _ => self.change(k, &close, area),
        }
        k.ui.set_opacity(seen * there);
        if there > 0.0 {
            match self.menus.tab {
                1 => self.show_flow(k, &close, at, radius),
                3 => self.pulls(k, &close, at, radius),
                _ => {}
            }
        }
        k.ui.set_opacity(seen);
        self.cell_deeds(k);
        self.time_bar(k, EDGE + (k.size.x - PANEL - 3.0 * EDGE) / 2.0);
        if there > 0.9 && self.menus.tab != 3 {
            self.lesson(k, &close.cell, at, radius);
        }
    }

    /// Who it is, at the top left, with the way back.
    pub(super) fn cell_name(&mut self, k: &mut Kit, close: &Closeup) {
        let c = &close.cell;
        let line = self.live.as_ref().and_then(|l| l.world.tree.lines.iter().position(|l| l.slot == c.species));
        let species = line.map_or("?", |n| self.live.as_ref().unwrap().world.tree.lines[n].name()).to_string();
        // A pet has a name of its own.
        let pet = self.is_pet().then(|| live_name(self.live.as_ref())).flatten();
        let kind = close.genes.kind as usize % 4;
        let group = tr(Group::of(&groups::remembered(c.food), &close.genes).name());
        let about = fill("{}, generation {}, {} old", &[&group, &thousands(c.generation), &clock(c.age as f64)]);
        let font = if pet.is_some() { jost(30.0) } else { italic(30.0) };
        let name = pet.unwrap_or(species);
        let wide = k.wide(&name, font.clone()).max(k.wide(&about, text(17.0)) + 18.0);
        let r = Rect::from_min_size(pos2(EDGE, EDGE), vec2(wide + 112.0, 78.0));
        k.panel(r, 39.0);
        if k.small("back", pos2(r.left() + 39.0, r.center().y), 26.0, icons::BACK, false, tr("Back to the sea (Esc)")).clicked() {
            if self.menus.sense.take().is_none() {
                self.go(Page::World);
            }
        }
        let title = k.press("its species", Rect::from_min_max(pos2(r.left() + 74.0, r.top() + 8.0), pos2(r.right() - 24.0, r.bottom() - 8.0))).on_hover_text(tr("Its species in the field book"));
        k.plain(pos2(r.left() + 80.0, r.center().y - 13.0), LEFT, name, font, BONE);
        k.dot(pos2(r.left() + 86.0, r.center().y + 18.0), 5.0, KINDS[kind]);
        k.plain(pos2(r.left() + 98.0, r.center().y + 18.0), LEFT, about, text(17.0), SOFT);
        if let (true, Some(n)) = (title.clicked(), line) {
            self.open_species(n);
        }
    }

    /// Everything that can be done with the cell, in a row below it.
    fn cell_deeds(&mut self, k: &mut Kit) {
        let (marked, pet) = (self.is_marked(), self.is_pet());
        let list: [(&str, Icon, &str, &str); 10] = [
            ("senses", icons::EYE, tr("Senses"), tr("See the world only as this cell senses it, and watch how it decides")),
            ("follow", icons::FOLLOW, tr("Follow"), tr("Back in the world, the camera stays with this cell")),
            ("feed", icons::GRAIN, tr("Feed"), tr("Puts sugar and scraps right in front of it")),
            ("heal", icons::CARE, tr("Heal"), tr("Full health and energy, without poison. Old cells become young again")),
            ("divide", icons::DIVIDE, tr("Divide"), tr("It divides right away, whether it is ready or not")),
            ("mark", icons::MARK, tr("Mark"), tr("Keep it at hand: marked cells wait beside the small map")),
            ("adopt", icons::PET, if pet { tr("Your pet") } else { tr("Adopt") }, tr("Give it a name, get told what happens to it, and follow its children")),
            ("copy", icons::COPY, tr("Copy"), tr("Put copies of it anywhere in the water, with all it has learned")),
            ("keep", icons::SAVE, tr("Save genes"), tr("Keep its genes in the gene bank, for every world")),
            ("remove", icons::REMOVE, tr("Remove"), tr("It dies, and its matter goes back into the water")),
        ];
        let room = k.size.x - PANEL - 3.0 * EDGE;
        let each = ((room - 16.0) / 10.0).min(98.0);
        let wide = each * 10.0 + 16.0;
        let r = Rect::from_min_size(pos2(EDGE + (room - wide) / 2.0, k.size.y - EDGE - 62.0 - 12.0 - 84.0), vec2(wide, 84.0));
        k.panel(r, 25.0);
        let mut pressed = "";
        for (n, (id, icon, name, about)) in list.into_iter().enumerate() {
            let b = Rect::from_min_size(r.min + vec2(8.0 + each * n as f32 + 2.0, 7.0), vec2(each - 4.0, 70.0));
            let (a, color) = k.row(("deed", id), b, id == "mark" && marked || id == "adopt" && pet);
            k.icon(icon, pos2(b.center().x, b.center().y - 11.0), 25.0, color);
            k.fitted(pos2(b.center().x, b.bottom() - 15.0), MID, name, 16.0, b.width() - 6.0, color);
            if a.on_hover_text(about).clicked() {
                pressed = id;
            }
        }
        match pressed {
            "senses" => self.toggle_senses(),
            "follow" => {
                self.follow = true;
                self.before = self.before.max(45.0);
                self.go(Page::World);
            }
            p => self.do_to_cell(p),
        }
    }

    /// Pause and the speeds, where there is no bar with the history.
    pub(super) fn time_bar(&mut self, k: &mut Kit, x: f32) {
        let wide = self.speeds_wide(k) + 74.0;
        let r = Rect::from_min_size(pos2(x - wide / 2.0, k.size.y - EDGE - 62.0), vec2(wide, 62.0));
        k.panel(r, 31.0);
        self.pause_knob(k, pos2(r.left() + 34.0, r.center().y), 23.0);
        self.speed_row(k, pos2(r.left() + 64.0, r.top() + 9.0));
    }

    /// Every place of every organelle that this cell has, with its size on the screen.
    pub(super) fn spots(&self, c: &Cell, at: Pos2, radius: f32) -> Vec<Vec<(Pos2, f32)>> {
        let on = |p: [f32; 2]| at + bend(c, vec2(p[0], p[1])) * radius;
        let mut spots: Vec<Vec<(Pos2, f32)>> = vec![Vec::new(); 24];
        let parts = self.live.as_ref().map(|l| &l.parts[..]).unwrap_or_default();
        for p in parts.iter().filter(|p| p.fade > 0.3) {
            let o = ORGANELLE_OF.get(p.kind as usize).copied().unwrap_or(99);
            if o < 24 {
                spots[o].push((on(p.at), p.size * radius));
            }
            if o == 2 && p.seed >> 31 == 1 {
                let m = way(p.angle + c.angle);
                let d = [0.26 * m.x + 0.22 * m.y, 0.26 * m.y - 0.22 * m.x];
                spots[3].push((on([p.at[0] + d[0] * p.size, p.at[1] + d[1] * p.size]), p.size * radius * 0.33));
            }
        }
        for (o, a, r, size) in SPREAD.into_iter().chain([PUMPS]) {
            spots[o].push((at + bend(c, way(a + c.angle) * r) * radius, size));
        }
        spots
    }

    /// Tells about the part under the mouse: its name, its job, and what is known about it in real cells.
    fn lesson(&mut self, k: &mut Kit, c: &Cell, at: Pos2, radius: f32) {
        let Some(m) = k.mouse().filter(|m| !k.solid.iter().any(|r| r.contains(*m))) else { return };
        let away = (m - at).length() / radius;
        if away > 1.3 {
            return;
        }
        let spots = self.spots(c, at, radius);
        // The smallest part under the mouse, since small ones lie on top of large ones.
        let hit = (0..24)
            .filter(|o| c.org[*o] > 0)
            .flat_map(|o| spots[o].iter().map(move |s| (o, s.0, s.1)))
            .filter(|(_, p, size)| p.distance(m) < size.max(9.0))
            .min_by(|a, b| a.2.total_cmp(&b.2));
        let skin = if c.org[1] > 0 && away > 1.0 { 1 } else { 0 };
        let Some((o, ring)) = hit.map(|h| (h.0, Some((h.1, h.2)))).or(((0.94..1.05).contains(&away)).then_some((skin, None))) else { return };
        self.menus.organelle = o;
        if let Some((p, size)) = ring {
            k.ring(p, size + 5.0, 2.8, BONE);
        }
        let wide = 380.0;
        let words = |t: &'static str, size: f32| egui::text::LayoutJob::simple(t.into(), text(size), BONE, wide);
        let why: Vec<_> = crate::why::lines(ORGANELLES[o]).map(|(t, color)| (k.ui.painter().layout(t, text(17.0), color, wide), color)).collect();
        let (job, more) = (k.ui.painter().layout_job(words(tr(JOBS[o]), 19.0)), k.ui.painter().layout_job(words(tr(LESSONS[o]), 17.0)));
        let high = 52.0 + job.size().y + 10.0 + why.iter().map(|w| w.0.size().y + 6.0).sum::<f32>() + more.size().y + 22.0;
        let x = if m.x + 30.0 + wide + 40.0 > k.size.x { m.x - 30.0 - wide - 40.0 } else { m.x + 30.0 };
        let r = Rect::from_min_size(pos2(x, (m.y - 40.0).clamp(20.0, k.size.y - high - 20.0)), vec2(wide + 40.0, high));
        k.ui.painter().rect_filled(r, 22.0, faint(INK, 0.95));
        k.plain(r.min + vec2(20.0, 28.0), LEFT, tr(ORGANELLES[o]), jost(26.0), BONE);
        let y = r.top() + 52.0;
        k.ui.painter().galley(pos2(r.left() + 20.0, y), job.clone(), BONE);
        let mut y = y + job.size().y + 10.0;
        for (line, color) in why {
            let high = line.size().y;
            k.ui.painter().galley(pos2(r.left() + 20.0, y), line, color);
            y += high + 6.0;
        }
        k.ui.painter().galley_with_override_text_color(pos2(r.left() + 20.0, y + 4.0), more, SOFT);
    }

    /// How it is right now, and what has happened to it since the player looked at it.
    fn life(&mut self, k: &mut Kit, close: &Closeup, area: Rect) {
        let c = &close.cell;
        let live = self.live.as_ref().unwrap();
        let b = c.body().max(1) as f32;
        let doing = super::meals::doing(live, close);
        let because = super::sense::because(close);
        let (mut story, mut kin) = (None, None);
        k.scroll("cell life", Rect::from_min_max(area.min, area.max + vec2(12.0, 0.0)), |k, r| {
            let mut y = r.top();
            let card = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 78.0));
            k.plate(card, 17.0);
            k.fitted(card.min + vec2(18.0, 27.0), LEFT, &doing, 22.0, card.width() - 36.0, BONE);
            k.fitted(card.min + vec2(18.0, 54.0), LEFT, &because, 17.0, card.width() - 36.0, SOFT);
            y += 96.0;
            // Four bars, two in a row.
            let half = (r.width() - 10.0) / 2.0;
            let growth = b / close.genes.size.max(1.0);
            let dna = (c.dna - close.genes.genome()).max(0) as f32 / close.genes.genome() as f32;
            for (n, (name, v, color)) in [(tr("Energy (ATP)"), c.atp / b, GOLD), (tr("Health"), c.health, GOOD), (tr("Growth"), growth, BLUE), (tr("DNA copied"), dna, BONE)].into_iter().enumerate() {
                let card = Rect::from_min_size(pos2(r.left() + (half + 10.0) * (n % 2) as f32, y + 82.0 * (n / 2) as f32), vec2(half, 74.0));
                k.plate(card, 17.0);
                k.plain(card.min + vec2(16.0, 24.0), LEFT, name, text(17.0), SOFT);
                k.plain(card.right_top() + vec2(-16.0, 26.0), RIGHT, percent(v.clamp(0.0, 1.0)), jost(26.0), BONE);
                k.meter(Rect::from_min_max(pos2(card.left() + 16.0, card.bottom() - 22.0), pos2(card.right() - 16.0, card.bottom() - 14.0)), v, color);
            }
            y += 82.0 * 2.0 + 10.0;
            let voltage = format!("{:.0} mV", c.voltage).replace('-', "\u{2212}");
            let warm = format!("{:.0}°", close.water[14] as f32 / 50.0);
            let viruses = if c.virus > 0.0 {
                (tr("Viruses"), fill("{} full", &[&percent(c.virus.min(1.0))]), tr("A virus builds copies of itself in it. When it is full, it bursts. You can heal it."))
            } else if c.virus < 0.0 {
                (tr("Viruses"), tr("one sleeps in it").into(), tr("A virus hides in its DNA. It keeps others like it out, but it can wake up when the cell is weak."))
            } else if close.genes.ill[2] > 0.0 {
                (tr("Viruses"), tr("knows one").into(), tr("It has cut up a virus before and knows one like it at once."))
            } else {
                (tr("Viruses"), tr("knows none").into(), tr("It does not know any virus yet."))
            };
            // What it does for the others in its mat, or the bridge that it holds to one of them.
            let work = if close.genes.kind == 3 && c.habit > 0.0 {
                Some((tr("Gene bridge"), tr("open").into(), tr("It copies a ring of DNA from another bacterium. A gene against poison or viruses lies on it")))
            } else {
                match c.job(close.genes.sea[3]) {
                    1 => Some((tr("Job in the mat"), tr("makes slime").into(), tr("Pale, thick slime. It makes almost twice as much as the others, which holds the mat together. It grows more slowly for that"))),
                    2 => Some((tr("Job in the mat"), tr("scout").into(), tr("It makes little slime and swims well, so it can leave and begin a new mat elsewhere"))),
                    3 => Some((tr("Job in the mat"), tr("feeds others").into(), tr("Golden slime. It hands its relatives twice as much food, and grows more slowly for that"))),
                    4 => Some((tr("Job in the mat"), tr("sleeper").into(), tr("Dark slime. It hardly grows, and so poison hardly harms it. When all others die of it, it begins the mat anew"))),
                    _ if close.genes.sea[3] > 0.1 && c.kin > 0.4 => Some((tr("Job in the mat"), tr("grows").into(), tr("It eats and divides, so that the mat gets larger"))),
                    _ => None,
                }
            };
            let rows = [
                (tr("Water inside"), percent(c.volume / b), tr("Too little and it shrivels, too much and it bursts")),
                (tr("Voltage"), voltage, tr("The charge across its skin, which drives many of its pumps")),
                (tr("Peroxide"), fine_percent(c.peroxide / b), tr("A waste of breathing that damages everything it touches")),
                (tr("Broken DNA"), percent(c.harm.min(1.0)), tr("From harsh light, heat and copying. It has to be mended before the cell divides")),
                (tr("Venom inside"), percent(c.venom.min(1.0)), tr("Poison of others that got into it")),
                (tr("Warmth around it"), warm, tr("How warm the water is where it swims")),
                (tr("Cells swallowed"), thousands(c.meals.max(0.0) as u32), tr("In its whole life")),
                viruses,
            ];
            // What it remembers, if there is anything to remember.
            let mut more: Vec<_> = work.into_iter().collect();
            if c.tank > 0 {
                more.push((tr("Nitrate tank"), thousands(c.tank as u32), tr("Kept in its storage vacuole. It breathes this where there is no oxygen, and lives on its nitrogen when that runs short")));
            }
            if close.genes.want[9] > 0.0 && c.idle > 0.05 {
                more.push((tr("Machines for light"), fill("{} taken down", &[&percent(c.idle)]), tr("It takes them down at night. At dawn it takes half a minute until all of them run again")));
            }
            if close.genes.want[9] <= 0.0 && c.idle > 0.05 {
                more.push((tr("Rowers"), tr("Yes").into(), tr("Bacteria that hold on to its skin row it along with their tails. It feeds them for that")));
            }
            if c.stuck > 0.03 {
                more.push((tr("Hardened drops"), percent(c.stuck), tr("Long heat, cold or poison made protein set in dark crumbs with a pale rim. It grows more slowly until helper proteins and proteasomes dissolve them. When it divides, most of them stay in one half")));
            }
            if c.used.abs() > 0.02 {
                more.push((tr("Used to warmth"), format!("{:+.1}\u{b0}", c.used * 20.0).replace('-', "\u{2212}"), tr("It has rebuilt its skin for warmer or colder water than it was born for. That takes a minute or two")));
            }
            let many = rows.len() + more.len();
            for (n, (name, v, about)) in rows.into_iter().chain(more).enumerate() {
                let r = Rect::from_min_size(pos2(r.left(), y + 30.0 * n as f32), vec2(r.width(), 30.0));
                k.ui.interact(r, egui::Id::unique(("vital", n)), egui::Sense::hover()).on_hover_text(about);
                k.plain(pos2(r.left() + 4.0, r.center().y), LEFT, name, text(18.0), SOFT);
                k.plain(pos2(r.right() - 6.0, r.center().y), RIGHT, v, text(18.0), BONE);
            }
            y += 30.0 * many as f32 + 14.0;
            // What makes it ill, how one sees that, and what is known about it.
            if c.virus != 0.0 {
                use crate::sick::{color, family, say};
                let f = family(c.strain);
                let mark = color(c.strain);
                let mut spot = super::facts::Spot { x: r.left() + 4.0, wide: r.width() - 10.0, y };
                spot.title(k, if c.virus > 0.0 { tr("Its illness") } else { tr("The virus asleep in it") });
                k.dot(pos2(spot.x + 7.0, spot.y), 7.0, mark);
                k.plain(pos2(spot.x + 24.0, spot.y), LEFT, say(&f.name), bold(19.0), BONE);
                if c.virus > 0.0 {
                    k.plain(pos2(r.right() - 6.0, spot.y), RIGHT, percent(c.virus.min(1.0)), text(18.0), BONE);
                    k.meter(Rect::from_min_size(pos2(spot.x, spot.y + 16.0), vec2(spot.wide, 8.0)), c.virus, mark);
                    spot.y += 14.0;
                }
                spot.y += 26.0;
                if c.virus > 0.0 {
                    spot.words(k, format!("{} {}", tr("Signs:"), say(&f.signs)));
                }
                spot.words(k, say(&f.about));
                spot.words(k, format!("{} {}", tr("In real life:"), say(&f.fact)));
                y = spot.y + 6.0;
            }
            let tale = &live.world.tale;
            let mut spot = super::facts::Spot { x: r.left() + 4.0, wide: r.width() - 10.0, y };
            spot.title(k, tr("Its life"));
            spot.row(k, tr("Age"), fill("{} of about {}", &[&clock(c.age as f64), &clock(close.genes.life as f64)]));
            spot.row(k, tr("Generation"), thousands(c.generation));
            spot.row(k, tr("Energy spent in this life"), thousands(c.burnt.max(0.0) as u32));
            if let Some(n) = live.world.tree.lines.iter().position(|l| l.slot == c.species) {
                let l = &live.world.tree.lines[n];
                if k.press("its species", Rect::from_min_size(pos2(spot.x, spot.y - 13.0), vec2(spot.wide, 27.0))).clicked() {
                    kin = Some(n);
                }
                spot.row(k, tr("Its species"), format!("{}, {}", l.name(), crate::lang::cells(l.now)));
                if let Some(p) = live.world.tree.real_parent(n) {
                    spot.row(k, tr("Came from"), live.world.tree.lines[p].name().into());
                }
            }
            spot.diet(k, tr("What it lived from lately"), &groups::remembered(c.food));
            spot.title(k, tr("The water around it"));
            let deep = c.pos[1] / live.world.size[1];
            for (name, v) in [(tr("Depth"), percent(deep.clamp(0.0, 1.0))), (tr("Light"), percent(c.light.clamp(0.0, 1.0)))] {
                spot.row(k, name, v);
            }
            // How much there is, compared with what is much for cells.
            for (name, n, much) in [(tr("Oxygen"), 1, 400.0), (tr("Carbon dioxide"), 0, 400.0), (tr("Sugar"), 3, 60.0), (tr("Scraps"), 4, 60.0), (tr("Ammonium"), 2, 60.0), (tr("Alarm smell"), 22, 10.0)] {
                let v = close.water[n].max(0) as f32 / much;
                let t = if v < 0.05 { tr("hardly any") } else if v < 0.4 { tr("a little") } else if v < 1.2 { tr("enough") } else { tr("very much") };
                spot.row(k, name, t.into());
            }
            y = spot.y + 6.0;
            // Its story.
            k.plain(pos2(r.left() + 2.0, y + 12.0), LEFT, tr("Its story so far"), jost(23.0), BONE);
            y += 34.0;
            let Some(n) = tale.lives.iter().rposition(|l| l.slot == close.slot && !l.over) else {
                return k.lines(pos2(r.left() + 2.0, y), r.width(), tr("Its story begins now."), text(18.0), SOFT, Align::Min).bottom();
            };
            let l = &tale.lives[n];
            k.plain(pos2(r.left() + 2.0, y + 8.0), LEFT, super::book::summary(l), text(17.0), SOFT);
            y += 32.0;
            for m in l.moments.iter().rev().take(24) {
                let other = m.who.and_then(|w| live.world.tree.lines.get(w as usize)).map(|w| KINDS[w.genes.kind as usize % 4]);
                k.dot(pos2(r.left() + 10.0, y + 11.0), 5.0, other.unwrap_or(BONE));
                k.plain(pos2(r.left() + 28.0, y + 11.0), LEFT, clock(m.age), text(17.0), SOFT);
                let t = super::book::tell_moment(&live.world.tree, m);
                y = k.lines(pos2(r.left() + 104.0, y), r.width() - 108.0, t, text(17.0), BONE, Align::Min).bottom().max(y + 21.0) + 8.0;
            }
            if l.moments.is_empty() {
                y = k.lines(pos2(r.left() + 2.0, y), r.width(), tr("Nothing has happened to it since you looked at it."), text(17.0), SOFT, Align::Min).bottom() + 10.0;
            }
            if k.button("whole story", Rect::from_min_size(pos2(r.left(), y + 6.0), vec2(r.width(), 42.0)), Some(icons::BOOK), tr("Its story in the field book"), false).clicked() {
                story = Some(n);
            }
            y + 56.0
        });
        if let Some(n) = story {
            self.open_story(n);
        }
        if let Some(n) = kin {
            self.open_species(n);
        }
    }

    /// What it is made of, what goes on inside, and all its substances.
    fn body(&mut self, k: &mut Kit, close: &Closeup, area: Rect) {
        let (c, g) = (&close.cell, &close.genes);
        let all = flows(c, g);
        let (mut flow, now) = (self.menus.body.flow, k.time);
        let (mut chosen, mut change) = (self.menus.organelle, None);
        let tree = &self.live.as_ref().unwrap().world.tree;
        k.scroll("cell body", Rect::from_min_max(area.min, area.max + vec2(12.0, 0.0)), |k, r| {
            // What type of cell it is, and why.
            let why = Type::why(g).join(" ");
            let words = k.ui.painter().layout(why, text(17.0), SOFT, r.width() - 36.0);
            let card = Rect::from_min_size(r.min, vec2(r.width(), words.size().y + 58.0));
            k.plate(card, 17.0);
            k.plain(card.min + vec2(18.0, 24.0), LEFT, tr(Type::of(g).name()), jost(22.0), BONE);
            k.ui.painter().galley(card.min + vec2(18.0, 42.0), words, SOFT);
            let mut y = card.bottom() + 20.0;
            let mut spot = super::facts::Spot { x: r.left() + 4.0, wide: r.width() - 8.0, y: y - 12.0 };
            spot.abilities(k, tree, g, KINDS[g.kind as usize % 4]);
            y = spot.y;
            // What goes on inside.
            k.plain(pos2(r.left() + 2.0, y + 8.0), LEFT, tr("Watch it work"), jost(22.0), BONE);
            y += 28.0;
            let each = (r.width() - 24.0) / 5.0;
            for (n, (name, icon, _)) in all.iter().enumerate() {
                let on = flow.is_some_and(|f| f.0 == n);
                if k.tile(("flow", n), Rect::from_min_size(pos2(r.left() + (each + 6.0) * n as f32, y), vec2(each, 66.0)), *icon, name, on, None).clicked() {
                    flow = (!on).then_some((n, now));
                }
            }
            y += 76.0;
            if let Some((n, since)) = flow {
                let steps = &all[n.min(all.len() - 1)].2;
                let at = ((now - since) / STEP) as usize % steps.len();
                for (i, (_, t)) in steps.iter().enumerate() {
                    let words = k.ui.painter().layout(t.to_string(), text(17.0), BONE, r.width() - 56.0);
                    let row = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), words.size().y + 14.0));
                    let (a, _) = k.row(("step", i), row, false);
                    if i == at {
                        k.plate(row, 15.0);
                    }
                    k.dot(pos2(row.left() + 20.0, row.center().y), 12.0, if i == at { GOLD } else { pale(0.16) });
                    k.plain(pos2(row.left() + 20.0, row.center().y), MID, (i + 1).to_string(), bold(15.0), if i == at { INK } else { BONE });
                    k.ui.painter().galley_with_override_text_color(pos2(row.left() + 42.0, y + 7.0), words, if i == at { BONE } else { SOFT });
                    if a.clicked() {
                        flow = Some((n, now - STEP * i as f32));
                    }
                    y = row.bottom() + 2.0;
                }
                y += 8.0;
            }
            y += 10.0;
            // Its parts, with how much of each there is.
            let have = (0..24).filter(|o| c.org[*o] > 0).count();
            k.plain(pos2(r.left() + 2.0, y + 8.0), LEFT, tr("Its parts"), jost(22.0), BONE);
            k.plain(pos2(r.right() - 4.0, y + 8.0), RIGHT, fill("{} of 24", &[&have]), text(17.0), SOFT);
            y += 28.0;
            let most = c.org.iter().copied().max().unwrap_or(1).max(1) as f32;
            for (name, parts) in GROUPS {
                k.head(pos2(r.left() + 2.0, y + 8.0), tr(name));
                y += 22.0;
                let each = (r.width() - 12.0) / 3.0;
                for (n, o) in parts.iter().copied().enumerate() {
                    let b = Rect::from_min_size(pos2(r.left() + (each + 6.0) * (n % 3) as f32, y + 60.0 * (n / 3) as f32), vec2(each, 54.0));
                    let there = c.org[o] > 0;
                    let (a, color) = k.row(("part", o), b, chosen == o);
                    if chosen != o {
                        k.plate(b, 15.0);
                    }
                    let color = if there { color } else { faint(color, 0.4) };
                    k.icon(part_icon(o), pos2(b.left() + 20.0, b.top() + 21.0), 21.0, color);
                    k.fitted(pos2(b.left() + 36.0, b.top() + 21.0), LEFT, tr(ORGANELLES[o]), 16.0, each - 44.0, color);
                    k.meter(Rect::from_min_max(pos2(b.left() + 12.0, b.bottom() - 14.0), pos2(b.right() - 12.0, b.bottom() - 9.0)), (c.org[o].max(0) as f32 / most).sqrt(), if chosen == o { faint(INK, 0.7) } else { GOOD });
                    if a.clicked() {
                        chosen = o;
                    }
                }
                y += 60.0 * parts.len().div_ceil(3) as f32 + 6.0;
                // The words about the chosen part stand right below its group.
                if parts.contains(&chosen) {
                    y = part_card(k, c, g, chosen, pos2(r.left(), y), r.width(), &mut change) + 12.0;
                }
            }
            chemistry(k, close, pos2(r.left(), y + 8.0), r.width())
        });
        self.menus.organelle = chosen;
        self.menus.body.flow = flow;
        if let Some(group) = change {
            (self.menus.tab, self.menus.change.group) = (3, group);
        }
    }

    /// The way of a substance through the cell, from part to part.
    fn show_flow(&mut self, k: &mut Kit, close: &Closeup, at: Pos2, radius: f32) {
        let spots = self.spots(&close.cell, at, radius);
        let ring = |k: &Kit, o: usize, color: Color32, strong: f32| {
            // The skin is everywhere around.
            if o < 2 {
                k.line((0..=96).map(|n| at + bend(&close.cell, way(n as f32 * std::f32::consts::TAU / 96.0) * 1.02) * radius).collect(), 3.0, faint(color, strong));
            }
            for (p, size) in spots.get(o).into_iter().flatten().take(if o < 2 { 0 } else { 12 }) {
                k.ring(*p, size + 5.0, 2.6, faint(color, strong));
            }
        };
        let Some((n, since)) = self.menus.body.flow else {
            return ring(k, self.menus.organelle, BONE, 0.9);
        };
        let all = flows(&close.cell, &close.genes);
        let steps = &all[n.min(all.len() - 1)].2;
        let t = (k.time - since) / STEP;
        let now = t as usize % steps.len();
        // One place of each part stands for all: the one nearest to where the step before ended.
        let mut from = at + way(-0.9) * radius;
        let mut line = Vec::new();
        for (o, _) in steps {
            let p = match *o {
                0 | 1 => at + bend(&close.cell, way(-0.9 + line.len() as f32 * 1.1)) * radius,
                24 => at,
                o => spots[o].iter().map(|s| s.0).min_by(|a, b| a.distance(from).total_cmp(&b.distance(from))).unwrap_or(at),
            };
            line.push(p);
            from = p;
        }
        for (i, w) in line.windows(2).enumerate() {
            if w[0].distance(w[1]) > 4.0 {
                k.flow(w, if i + 1 == now { 4.5 } else { 2.0 }, faint(GOLD, if i + 1 == now { 1.0 } else { 0.4 }));
            }
        }
        for (i, p) in line.iter().enumerate() {
            k.dot(*p, if i == now { 15.0 } else { 11.0 }, if i == now { GOLD } else { faint(INK, 0.85) });
            k.ring(*p, if i == now { 15.0 } else { 11.0 }, 1.5, if i == now { INK } else { GOLD });
            k.plain(*p, MID, (i + 1).to_string(), bold(15.0), if i == now { INK } else { BONE });
        }
        ring(k, steps[now].0, GOLD, 0.8);
        let below = at + vec2(0.0, radius * 1.3 + 14.0);
        k.note(pos2(below.x, below.y.min(k.size.y - 214.0)), steps[now].1, BONE);
    }

    /// The cell's own network: what it senses on the left, and what it does with that on the right.
    pub(super) fn brain(&mut self, k: &mut Kit, close: &Closeup, r: Rect) {
        let worked = |n: usize| (16..32).contains(&n) || (56..64).contains(&n);
        let off: Vec<usize> = self.menus.muted.iter().filter(|m| m.0 == close.cell.seed).map(|m| m.1).collect();
        // Only the senses that this brain listens to have a place, so that they stay readable.
        let mut senses: Vec<usize> = (0..76).filter(|n| !worked(*n) && !(45..48).contains(n)).filter(|n| off.contains(n) || close.links.iter().any(|l| l.0 == *n)).collect();
        let all = senses.len();
        senses.truncate(60);
        let outs: Vec<usize> = (16..32).chain(56..64).collect();
        let (x0, x1) = (r.left() + 196.0, r.right() - 122.0);
        let gap = (r.height() / all.max(12) as f32).min(29.0);
        let top = r.top() + gap / 2.0;
        let far = (r.height().min(gap * all.max(20) as f32) - gap) / (outs.len() - 1) as f32;
        let small = (gap * 0.85).clamp(12.0, 17.0);
        let s = &close.signals;
        let dot = |n: usize| match outs.iter().position(|o| *o == n) {
            Some(i) => pos2(x1, top + i as f32 * far),
            None => pos2(x0, top + senses.iter().position(|o| *o == n).unwrap_or(0) as f32 * gap),
        };
        // First where the mouse is, since that changes the picture.
        let mut flip = None;
        let mut at = None;
        for n in senses.iter().chain(&outs).copied() {
            let p = dot(n);
            let area = if worked(n) { Rect::from_min_max(pos2(p.x - 12.0, p.y - far / 2.0), pos2(r.right(), p.y + far / 2.0)) } else { Rect::from_min_max(pos2(r.left(), p.y - gap / 2.0), pos2(p.x + 12.0, p.y + gap / 2.0)) };
            let a = if worked(n) { k.ui.interact(area, egui::Id::unique(("signal", n)), egui::Sense::hover()) } else { k.press(("signal", n), area) };
            if a.hovered() {
                at = Some(n);
                let list = |of: Vec<(usize, f32)>| {
                    let mut of = of;
                    of.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
                    of.dedup_by_key(|l| l.0);
                    of.iter().take(4).map(|l| if l.1 < 0.0 { fill("less with {}", &[&signal_name(l.0)]) } else { signal_name(l.0).to_string() }).collect::<Vec<_>>().join(", ")
                };
                let hears = list(close.links.iter().filter(|l| l.1 == n && l.0 != n).map(|l| (l.0, l.2)).collect());
                let drives = list(close.links.iter().filter(|l| l.0 == n && l.1 != n).map(|l| (l.1, l.2)).collect());
                let mut t = vec![signal_name(n).to_string()];
                if !hears.is_empty() {
                    t.push(fill("Listens to: {}", &[&hears]));
                }
                if !drives.is_empty() {
                    t.push(fill("Drives: {}", &[&drives]));
                }
                if let Some(l) = close.links.iter().filter(|l| l.0 == n && l.1 == n && (n < 20 || n >= 56)).map(|l| remembers(l.2)).reduce(f32::max).filter(|s| *s >= 0.5) {
                    t.push(fill("Remembers for about {} seconds", &[&(l.round().max(1.0) as u32)]));
                }
                if off.contains(&n) {
                    t.push(tr("Switched off. Click to switch it on again.").into());
                }
                a.clone().on_hover_text(t.join("\n"));
            }
            if a.clicked() && !worked(n) {
                flip = Some(n);
            }
        }
        // The strongest messages at this moment flow, the others are thin threads.
        let force = |l: &(usize, usize, f32)| (l.2 * s[l.0]).abs();
        let mut links: Vec<_> = close.links.iter().filter(|l| worked(l.1) && (!worked(l.0) || at == Some(l.0) || at == Some(l.1)) && !off.contains(&l.0)).copied().collect();
        links.sort_by(|a, b| force(a).total_cmp(&force(b)));
        let strong = links.len().saturating_sub(9);
        for (i, l) in links.iter().enumerate() {
            let (a, b) = (dot(l.0), dot(l.1));
            let f = force(l);
            let color = if l.2 < 0.0 { TROUBLE } else { BONE };
            let mine = at.is_some_and(|n| l.0 == n || l.1 == n);
            // Between two that stand on the same side, the line makes a bow.
            let bow = if worked(l.0) { 70.0 } else { 0.0 };
            let points: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let t = i as f32 / 14.0;
                    pos2(a.x + (b.x - a.x) * t - bow * (t * PI).sin(), a.y + (b.y - a.y) * t * t * (3.0 - 2.0 * t))
                })
                .collect();
            match at {
                Some(_) if mine => k.flow(&points, 1.7, faint(color, 0.45 + f)),
                Some(_) => k.line(points, 1.0, faint(color, 0.05)),
                None if i >= strong && f > 0.15 => k.flow(&points, 1.7, faint(color, 0.35 + f)),
                None => k.line(points, 1.0, faint(color, 0.13)),
            }
        }
        for n in senses.iter().chain(&outs).copied() {
            let (p, v) = (dot(n), if off.contains(&n) { 0.0 } else { s[n] });
            let r = if worked(n) { 8.5 } else { (gap * 0.4).min(7.0) };
            k.dot(p, r, Color32::from_rgb(11, 31, 44));
            k.ring(p, r, 1.0, faint(BONE, 0.35));
            k.dot(p, r * v.abs().sqrt().min(1.0), if v < 0.0 { TROUBLE } else { BONE });
            let hot = if at == Some(n) { 1.0 } else { 0.0 };
            if worked(n) {
                k.plain(p + vec2(16.0, 0.0), LEFT, signal_name(n), bold(if (20..32).contains(&n) { 17.0 } else { 15.0 }), faint(BONE, (if (20..32).contains(&n) { 0.6 } else { 0.4 }) + 0.4 * v.abs().min(1.0) + hot));
            } else {
                let name = k.cut(signal_name(n), text(small), 180.0);
                let t = k.plain(p - vec2(13.0, 0.0), RIGHT, name, text(small), faint(SOFT, if off.contains(&n) { 0.35 } else { 0.55 + 0.45 * v.abs().min(1.0) } + hot));
                if off.contains(&n) {
                    k.line(vec![pos2(t.left(), p.y), pos2(t.right(), p.y)], 1.5, TROUBLE);
                }
            }
        }
        if let Some(n) = flip {
            self.flip_sense(close, n);
        }
    }

    /// Switches one sense of a cell off, or on again as it was.
    fn flip_sense(&mut self, close: &Closeup, n: usize) {
        let seed = close.cell.seed;
        let mut brain = close.brain.clone();
        let mine = |m: &(u32, usize, Vec<(usize, u32)>)| m.0 == seed && m.1 == n;
        let Some(who) = self.who() else { return };
        if let Some(i) = self.menus.muted.iter().position(mine) {
            let (_, _, had) = self.menus.muted.remove(i);
            had.into_iter().for_each(|(at, link)| brain[at] = link);
            self.tell(fill("{}: switched on", &[&signal_name(n)]), BONE);
        } else {
            let had: Vec<(usize, u32)> = brain.iter().copied().enumerate().filter(|(_, l)| (l & 127) as usize == n && l >> 16 != 0).collect();
            had.iter().for_each(|(at, _)| brain[*at] &= 0xffff);
            self.menus.muted.push((seed, n, had));
            self.tell(fill("{}: switched off", &[&signal_name(n)]), BONE);
        }
        self.act(crate::god::Act::Rewire(who, brain));
    }
}

/// What one part does, what is known about it in real cells, and which version of it this cell has.
fn part_card(k: &mut Kit, c: &Cell, g: &Genes, o: usize, at: Pos2, wide: f32, change: &mut Option<usize>) -> f32 {
    let there = c.org[o] > 0;
    let own: Vec<_> = VERSIONS.iter().filter(|v| v.part == o && (v.of)(g) > 0.05).collect();
    let mut lines: Vec<(String, f32, Color32)> = vec![(tr(JOBS[o]).into(), 18.0, BONE)];
    lines.extend(crate::why::lines(ORGANELLES[o]).map(|(t, color)| (t, 16.5, color)));
    lines.push((tr(LESSONS[o]).into(), 16.5, SOFT));
    for v in own {
        lines.push((format!("{}: {}", tr(v.name), tr(v.about)), 16.5, GOLD));
        lines.extend(crate::why::lines(v.name).map(|(t, color)| (t, 16.5, color)));
    }
    let laid: Vec<_> = lines.into_iter().map(|(t, size, color)| (k.ui.painter().layout(t, text(size), color, wide - 36.0), color)).collect();
    let high = 48.0 + laid.iter().map(|l| l.0.size().y + 8.0).sum::<f32>() + 52.0;
    let r = Rect::from_min_size(at, vec2(wide, high));
    k.plate(r, 17.0);
    k.plain(r.min + vec2(18.0, 26.0), LEFT, tr(ORGANELLES[o]), jost(22.0), BONE);
    let state = if there { thousands(c.org[o] as u32) } else { tr("It has none").into() };
    k.plain(r.right_top() + vec2(-18.0, 26.0), RIGHT, state, text(17.0), SOFT);
    let mut y = r.top() + 46.0;
    for (l, color) in laid {
        let high = l.size().y;
        k.ui.painter().galley(pos2(r.left() + 18.0, y), l, color);
        y += high + 8.0;
    }
    let t = tr("Change it");
    if k.button("change part", Rect::from_min_size(pos2(r.left() + 16.0, r.bottom() - 48.0), vec2(k.need(true, t), 36.0)), Some(icons::GENES), t, false).clicked() {
        *change = super::change::names().find(|n| n.0 == ORGANELLES[o]).map(|n| n.1);
    }
    r.bottom()
}

/// Where a place in a round cell really lies, since the cell's soft body is bent. The same as `soften` in parts.wgsl, the other way round.
fn bend(c: &Cell, p: egui::Vec2) -> egui::Vec2 {
    let (r, a) = (p.length(), p.angle() - c.angle);
    // A cell that pinches in two becomes round first.
    let pinch = ((c.divide - 0.42) / 0.58).clamp(0.0, 1.0);
    let soft = 1.0 - pinch * pinch * (3.0 - 2.0 * pinch);
    let half = |v: u32| (v as u16 as i16).max(-32767) as f32 / 32767.0;
    let h: f32 = c.soft.iter().enumerate().map(|(n, v)| half(*v) * (a * (n + 2) as f32).cos() + half(*v >> 16) * (a * (n + 2) as f32).sin()).sum();
    let k = r.min(1.0);
    p * (1.0 + (h * soft).clamp(-0.45, 0.45) * k * k * (3.0 - 2.0 * k))
}

/// Stands for the water around the cell.
const SEA: Color32 = Color32::from_rgb(92, 160, 190);

/// All substances in the cell. Returns where the list ends.
fn chemistry(k: &mut Kit, close: &Closeup, at: Pos2, wide: f32) -> f32 {
    let c = &close.cell;
    let number = |v: i32| thousands(v.max(0) as u32);
    k.plain(at + vec2(2.0, 8.0), LEFT, tr("Chemistry"), jost(22.0), BONE);
    let half = (wide - 24.0) / 2.0;
    // One thing turning into the next, from top to bottom.
    let chain = |k: &Kit, x: f32, y: f32, color: Color32, title: &str, list: &[(&str, i32, Option<String>)]| {
        const EACH: f32 = 36.0;
        k.head(pos2(x + 2.0, y), title);
        let spot = |n: usize| pos2(x + 16.0, y + 28.0 + EACH * n as f32);
        for n in 1..list.len() {
            k.flow(&[spot(n - 1), spot(n)], 1.8, faint(color, 0.75));
        }
        for (n, (name, v, own)) in list.iter().enumerate() {
            let p = spot(n);
            k.dot(p, 4.0 + (*v.max(&0) as f32).sqrt().min(20.0) * 0.42, color);
            k.plain(p + vec2(22.0, 0.0), LEFT, *name, text(17.0), BONE);
            k.plain(pos2(x + half, p.y), RIGHT, own.clone().unwrap_or_else(|| number(*v)), text(17.0), SOFT);
        }
        y + 28.0 + EACH * list.len() as f32
    };
    let plant = c.org[9] > 0 || close.genes.skin_light > 0.0;
    let first = if plant { (tr("Light"), (c.light * 300.0) as i32, Some(percent(c.light.min(1.0)))) } else { (tr("Food"), c.gut_c, None) };
    let y = at.y + 42.0;
    let right = at.x + half + 24.0;
    let a = chain(k, at.x, y, KINDS[1], tr("Fuel"), &[first, (tr("Sugar"), c.sugar, None), (tr("Pyruvate"), c.pyruvate, None), (tr("Energy (ATP)"), c.atp as i32, None)]);
    let b = chain(k, right, y, KINDS[2], tr("DNA to protein"), &[(tr("Nucleotides"), c.nucleo, None), (tr("RNA"), c.mrna, None), (tr("Amino acids"), c.amino, None), (tr("New proteins"), c.raw, None), (tr("Folded"), c.folded, None), (tr("In vesicles"), c.packed, None)]);
    let mut left = a + 4.0;
    for (name, v) in [(tr("Starch"), c.starch), (tr("Fat"), c.lipid), (tr("Lactate"), c.lactate), (tr("Phosphate"), c.phosphate), (tr("Ammonium"), c.ammonium), (tr("Iron"), c.iron), (tr("Damaged proteins"), c.waste)] {
        k.plain(pos2(at.x + 2.0, left), LEFT, name, text(17.0), SOFT);
        k.plain(pos2(at.x + half, left), RIGHT, number(v), text(17.0), BONE);
        left += 26.0;
    }
    // How much of each there is in one unit of the cell's water, and of the water around it.
    let y = b + 8.0;
    k.head(pos2(right + 2.0, y), tr("Salts and gases"));
    let inside = [c.na, c.k, c.o2, c.co2].map(|v| v.max(0) as f32 / c.volume.max(1.0));
    let outside = SALTS_IN_WATER.map(|n| close.water[n].max(0) as f32 / PATCH_VOLUME);
    let most = inside.iter().chain(&outside).copied().fold(0.01, f32::max);
    let names = [tr("Sodium"), tr("Potassium"), tr("Oxygen"), "CO\u{2082}"];
    for n in 0..4 {
        let y = y + 26.0 + 30.0 * n as f32;
        k.plain(pos2(right + 2.0, y), LEFT, names[n], text(17.0), BONE);
        for (dy, v, color) in [(-7.0, inside[n], BONE), (2.0, outside[n], SEA)] {
            let r = Rect::from_min_size(pos2(right + 88.0, y + dy), vec2((v / most * (half - 92.0)).max(3.0), 6.0));
            k.ui.painter().rect_filled(r, 3.0, color);
        }
    }
    let y = y + 26.0 + 30.0 * 4.0;
    let mut x = right + 2.0;
    for (t, color) in [(tr("In the cell"), BONE), (tr("In the water"), SEA)] {
        k.ui.painter().rect_filled(Rect::from_min_size(pos2(x, y - 3.0), vec2(16.0, 6.0)), 3.0, color);
        x = k.plain(pos2(x + 22.0, y), LEFT, t, text(15.5), SOFT).right() + 14.0;
    }
    left.max(y) + 24.0
}
