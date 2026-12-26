//! The library of the field book: searching species by what they have, the player's collections, the story of
//! each part, the album, and the light that shows matching cells in the sea.
use super::book::Tab;
use super::portrait::{number, Gallery};
use super::*;
use crate::hall::Hall;
use crate::lang::{cells, tenths, thousands};
use crate::library::{self, traits, Card, Double, Order, Search, Section, Shelf, Spread, Term, SHELVES};
use crate::species::MOST_KINDS;
use crate::tree::NONE;
use crate::ui::{bold, faint, icons, italic, jost, jost_medium, text, BONE, KINDS, LEFT, MID, RIGHT, SOFT, TROUBLE};
use egui::{pos2, vec2, Align, Pos2, Rect, Vec2};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Room {
    #[default]
    Search,
    Parts,
    Album,
}
/// What the light in the sea falls on.
pub struct Spot {
    pub search: Search,
    label: String,
    lines: Vec<usize>,
    cells: u32,
    /// Which of the lines the camera goes to next.
    turn: usize,
}
/// The answer to a search, kept until the question or the world changes.
#[derive(Default)]
struct Answer {
    to: Option<(Search, Order, u64)>,
    found: Vec<Card>,
    terms: Vec<Term>,
    /// How many of the found species have each trait.
    counts: Vec<u32>,
}
impl Answer {
    /// The collections changed, so the same question may have another answer.
    fn again(&mut self) {
        if let Some(t) = &mut self.to {
            t.2 = u64::MAX;
        }
    }
}
#[derive(Default)]
pub struct Library {
    pub room: Room,
    pub search: Search,
    pub order: Order,
    /// The chosen species, by its place in the tree of life.
    pub chosen: Option<usize>,
    /// The chosen part, as its place in `traits()`.
    pub part: Option<usize>,
    /// The collection whose name is being typed.
    pub naming: Option<(usize, String)>,
    /// The collection whose delete button was pressed once.
    doomed: Option<usize>,
    /// Put the cursor into the search box.
    pub ask: bool,
    pub gallery: Gallery,
    pub spot: Option<Spot>,
    /// How far everything else fades, and the species that shine, as the shaders want them.
    pub lit: f32,
    pub mask: Vec<u32>,
    /// The camera looks for a cell of this species.
    pub going: Option<usize>,
    cards: Vec<Card>,
    /// Goes up with every new look at the world.
    stamp: u64,
    /// How many lines the tree had at the last look, and how often they had moved.
    known: (usize, u32),
    answer: Answer,
    kin: Option<Kin>,
    spread: Option<((usize, u64), Spread)>,
}
/// Relatives of a species with their steps through the family, and its doubles.
struct Kin {
    /// The species, and the look at the world that this came from.
    of: (usize, u64),
    near: Vec<(usize, usize)>,
    doubles: Vec<Double>,
}
/// Where a click in the library leads.
enum Go {
    Species(usize),
    Visit(usize),
    Shine(Search),
}

impl Library {
    /// Another world begins. The question may stay, but not what belongs to species of the old one.
    pub fn forget(&mut self) {
        *self = Self { room: self.room, order: self.order, part: self.part, gallery: std::mem::take(&mut self.gallery), search: Search { shelf: None, only: None, ..std::mem::take(&mut self.search) }, stamp: self.stamp + 1, ..Default::default() };
    }

    /// Looks at the species anew after a census, or when their places in the tree changed.
    pub fn refresh(&mut self, world: &mut World, census: bool) {
        let (moves, place) = &world.tale.moves;
        if *moves != self.known.1 {
            let one = *moves == self.known.1 + 1;
            let new = |n: &mut Option<usize>| *n = n.filter(|_| one).and_then(|n| place.get(n)).filter(|p| **p != NONE).map(|p| *p as usize);
            new(&mut self.chosen);
            new(&mut self.going);
            for s in [&mut self.search].into_iter().chain(self.spot.as_mut().map(|s| &mut s.search)) {
                let had = s.only.is_some();
                new(&mut s.only);
                if had && s.only.is_none() {
                    // It is forgotten, so nobody is meant any more.
                    s.only = Some(usize::MAX);
                }
            }
        }
        if !census && self.known == (world.tree.lines.len(), *moves) {
            return;
        }
        self.known = (world.tree.lines.len(), *moves);
        self.stamp += 1;
        self.cards = library::catalog(&world.tree, &world.tale, &world.fields, world.age());
        if census {
            let age = world.age();
            library::collect(&mut world.tale, &world.tree, &self.cards, age);
        }
        self.shine(world);
    }
    /// Finds out which species the light falls on now.
    fn shine(&mut self, world: &World) {
        let Some(s) = &mut self.spot else { return };
        let mut found: Vec<&Card> = library::find(&self.cards, &world.tree, &world.tale, &s.search).into_iter().filter(|c| c.now > 0).collect();
        library::sort(&mut found, &world.tree, Order::Number);
        s.cells = found.iter().map(|c| c.now).sum();
        s.lines = found.iter().map(|c| c.line).collect();
        self.mask = vec![0; MOST_KINDS / 32];
        for slot in s.lines.iter().map(|n| world.tree.lines[*n].slot).filter(|s| *s < MOST_KINDS as u32) {
            self.mask[slot as usize / 32] |= 1 << (slot % 32);
        }
    }
    /// The light comes and goes softly. The page of a cell needs none.
    pub fn breathe(&mut self, dt: f32, here: bool) {
        let to = if self.spot.is_some() && here { 1.0 } else { 0.0 };
        self.lit += (to - self.lit) * (1.0 - (-6.0 * dt).exp());
        if (self.lit - to).abs() < 0.004 {
            self.lit = to;
        }
    }
}

fn percent(v: f32) -> String {
    super::cell::percent(v)
}
fn part_of(section: Section) -> bool {
    matches!(section, Section::Part | Section::Variant | Section::Guard | Section::Movement)
}
fn shelf_name(s: &Shelf, n: usize) -> String {
    if n == 0 {
        tr("Favorites").into()
    } else {
        s.name.clone()
    }
}
/// A search in a few words.
fn label(s: &Search, world: &World) -> String {
    if let Some(n) = s.only {
        return world.tree.lines.get(n).map_or(String::new(), |l| l.name().into());
    }
    let mut all: Vec<String> = s.picked.iter().map(|(n, yes)| if *yes { tr(traits()[*n].name).into() } else { fill("not {}", &[&tr(traits()[*n].name)]) }).collect();
    if let Some((n, l)) = s.shelf.and_then(|n| world.tale.shelves.get(n).map(|l| (n, l))) {
        all.insert(0, shelf_name(l, n));
    }
    if !s.text.trim().is_empty() {
        all.push(format!("“{}”", s.text.trim()));
    }
    if all.is_empty() {
        return tr("All species").into();
    }
    let mut t = all.join(" + ");
    if t.chars().count() > 44 {
        t = t.chars().take(42).collect::<String>() + "…";
    }
    t
}

/// A list that can be longer than its place. `draw` gets the top of the list and returns where it ends.
fn scroll(k: &mut Kit, id: &str, area: Rect, draw: impl FnOnce(&mut Kit, Rect) -> f32) {
    let time = k.time;
    k.ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
            let r = Rect::from_min_size(ui.next_widget_position(), vec2(area.width() - 16.0, 0.0));
            let low = draw(&mut Kit::new(ui, time), r);
            ui.allocate_rect(Rect::from_min_max(r.min, pos2(r.right(), low)), egui::Sense::hover());
        });
    });
}

/// How a small word to press looks.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    Plain,
    On,
    /// Not wanted.
    Off,
    /// There is nothing behind it now.
    Empty,
}
/// Puts small words to press beside each other, and below each other where the room ends.
struct Flow {
    r: Rect,
    at: Pos2,
}
const CHIP: f32 = 29.0;
impl Flow {
    fn new(r: Rect, y: f32) -> Self {
        Self { r, at: pos2(r.left(), y) }
    }
    fn chip(&mut self, k: &mut Kit, id: impl std::hash::Hash + std::fmt::Debug, t: &str, count: Option<u32>, look: Look) -> egui::Response {
        let count = count.map(|c| c.to_string()).unwrap_or_default();
        let more = if count.is_empty() { 0.0 } else { k.wide(&count, bold(14.0)) + 7.0 };
        let wide = k.wide(t, text(17.0)) + more + 22.0;
        if self.at.x + wide > self.r.right() && self.at.x > self.r.left() {
            self.at = pos2(self.r.left(), self.at.y + CHIP + 6.0);
        }
        let r = Rect::from_min_size(self.at, vec2(wide, CHIP));
        self.at.x += wide + 6.0;
        let a = k.press(id, r);
        let hot = a.hovered();
        let (back, words, number) = match look {
            Look::On => (BONE, INK, faint(INK, 0.65)),
            Look::Off => (faint(TROUBLE, 0.16), TROUBLE, TROUBLE),
            Look::Plain => (faint(BONE, if hot { 0.24 } else { 0.11 }), BONE, SOFT),
            Look::Empty => (faint(BONE, if hot { 0.12 } else { 0.04 }), faint(SOFT, 0.55), faint(SOFT, 0.45)),
        };
        k.ui.painter().rect_filled(r, CHIP / 2.0, back);
        let e = k.plain(pos2(r.left() + 11.0, r.center().y), LEFT, t, text(17.0), words);
        if look == Look::Off {
            k.line(vec![pos2(e.left(), r.center().y + 1.0), pos2(e.right(), r.center().y + 1.0)], 1.5, TROUBLE);
        }
        k.plain(pos2(r.right() - 11.0, r.center().y), RIGHT, count, bold(14.0), number);
        a
    }
    /// Where the next thing below can begin.
    fn low(&self) -> f32 {
        if self.at.x > self.r.left() {
            self.at.y + CHIP
        } else {
            self.at.y
        }
    }
}
/// Shortens a name until it fits.
fn fit(k: &Kit, t: &str, font: egui::FontId, wide: f32) -> String {
    if k.wide(t, font.clone()) <= wide {
        return t.into();
    }
    let mut c: Vec<char> = t.chars().collect();
    while c.len() > 1 && k.wide(c.iter().collect::<String>() + "…", font.clone()) > wide {
        c.pop();
    }
    c.into_iter().collect::<String>().trim_end().to_string() + "…"
}

impl App {
    /// Opens the search, ready to type.
    pub(super) fn open_library(&mut self) {
        self.menus.book.tab = Tab::Library;
        self.menus.library.room = Room::Search;
        self.menus.library.ask = true;
        self.go(Page::Book);
    }

    pub(super) fn library(&mut self, k: &mut Kit) {
        self.keep_book();
        // The pages change both the library and the world, so it is taken out for a moment.
        let mut l = std::mem::take(&mut self.menus.library);
        let mut x = 90.0;
        for (room, t) in [(Room::Search, tr("Search")), (Room::Parts, tr("Parts")), (Room::Album, tr("Album"))] {
            let a = k.pill(("library", t), pos2(x, 112.0), t, 19.0, l.room == room);
            x = a.rect.right() + 7.0;
            if a.clicked() {
                l.room = room;
                l.naming = None;
            }
        }
        let mut go = None;
        match l.room {
            Room::Search => self.search_room(k, &mut l, &mut go),
            Room::Parts => self.parts_room(k, &mut l, &mut go),
            Room::Album => self.album_room(k, &mut l),
        }
        self.menus.library = l;
        match go {
            Some(Go::Species(n)) => self.open_species(n),
            Some(Go::Visit(n)) => {
                self.menus.library.going = Some(n);
                self.go(Page::World);
            }
            Some(Go::Shine(s)) => self.show_in_world(s),
            None => {}
        }
    }

    /// Lets the cells of matching species shine in the sea.
    pub(super) fn show_in_world(&mut self, search: Search) {
        let Some(live) = &self.live else { return };
        let label = label(&search, &live.world);
        self.menus.library.spot = Some(Spot { search, label, lines: Vec::new(), cells: 0, turn: 0 });
        self.menus.library.shine(&live.world);
        // From here, all of them can be seen.
        let g = self.gfx.as_ref().unwrap();
        self.goal = (g.config.width as f32 / live.world.size[0]).max(g.config.height as f32 / live.world.size[1]);
        self.follow = false;
        self.menus.map = 0;
        self.go(Page::World);
    }

    // ---- the search ----

    fn search_room(&mut self, k: &mut Kit, l: &mut Library, go: &mut Option<Go>) {
        let live = self.live.as_mut().unwrap();
        let to = Some((l.search.clone(), l.order, l.stamp));
        if l.answer.to != to {
            let (tree, tale) = (&live.world.tree, &live.world.tale);
            let mut found = library::find(&l.cards, tree, tale, &l.search);
            library::sort(&mut found, tree, l.order);
            // While the mouse is on the cards, nobody moves away under it.
            let same = l.answer.to.as_ref().is_some_and(|t| t.0 == l.search && t.1 == l.order);
            if same && k.mouse().is_some_and(|m| m.x > 520.0 && m.x < k.size.x - 430.0 && m.y > 200.0) {
                let before: HashMap<usize, usize> = l.answer.found.iter().enumerate().map(|(i, c)| (c.line, i)).collect();
                found.sort_by_key(|c| before.get(&c.line).copied().unwrap_or(usize::MAX));
            }
            let counts = (0..traits().len()).map(|n| found.iter().filter(|c| c.bits.has(n)).count() as u32).collect();
            let terms = library::read(&l.search.text, tree.lines.iter().filter(|l| l.now > 0 || l.notable()).map(|l| l.name()));
            l.answer = Answer { to, found: found.into_iter().cloned().collect(), terms, counts };
        }
        let low = k.size.y - 26.0;
        self.question(k, l, Rect::from_min_max(pos2(90.0, 162.0), pos2(500.0, low)));
        let right = k.size.x - 40.0;
        let side = Rect::from_min_max(pos2(right - 372.0, 112.0), pos2(right, low));
        self.shelf_of_cards(k, l, Rect::from_min_max(pos2(540.0, 112.0), pos2(side.left() - 30.0, low)), go);
        self.one_card(k, l, side, go);
    }

    /// The left side: what to look for.
    fn question(&mut self, k: &mut Kit, l: &mut Library, area: Rect) {
        let tale = &mut self.live.as_mut().unwrap().world.tale;
        // The search box, with a magnifying glass.
        let r = Rect::from_min_size(area.min, vec2(area.width() - 8.0, 44.0));
        k.ui.painter().rect_filled(r, 22.0, faint(BONE, 0.12));
        let glass = pos2(r.left() + 24.0, r.center().y - 2.0);
        k.ring(glass, 7.0, 2.0, SOFT);
        k.line(vec![glass + vec2(5.0, 5.0), glass + vec2(11.0, 11.0)], 2.5, SOFT);
        let inner = Rect::from_min_max(pos2(r.left() + 46.0, r.top() + 8.0), pos2(r.right() - 40.0, r.bottom() - 4.0));
        let edit = egui::TextEdit::singleline(&mut l.search.text).font(text(20.0)).text_color(BONE).char_limit(80).frame(egui::Frame::NONE).desired_width(inner.width()).hint_text(egui::RichText::new(tr("green hunters with spikes")).font(text(20.0)).color(faint(SOFT, 0.6)));
        let a = k.ui.put(inner, edit);
        if std::mem::take(&mut l.ask) {
            a.request_focus();
        }
        let asks = !l.search.text.is_empty() || !l.search.picked.is_empty() || l.search.shelf.is_some() || l.search.only.is_some();
        if asks && k.knob("clear search", pos2(r.right() - 22.0, r.center().y), 14.0, icons::CLOSE, crate::ui::Fill::Hollow, tr("Clear")).clicked() {
            l.search = Search { gone: l.search.gone, ..Default::default() };
        }
        // What was understood.
        let mut y = r.bottom() + 8.0;
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = area.width() - 20.0;
        let mut say = |t: String, color| job.append(&t, 0.0, egui::TextFormat { font_id: text(16.0), color, ..Default::default() });
        for (i, t) in l.answer.terms.iter().enumerate() {
            if i > 0 {
                say("  +  ".into(), faint(SOFT, 0.7));
            }
            match t {
                Term::Any(v, not) => {
                    let mut names: Vec<&str> = v.iter().map(|n| tr(traits()[*n].name)).collect();
                    names.dedup();
                    let more = names.len() > 3;
                    names.truncate(3);
                    let mut t = names.join(&format!(" {} ", tr("or")));
                    if more {
                        t += " …";
                    }
                    say(if *not { fill("not {}", &[&t]) } else { t }, BONE);
                }
                Term::Name(n, not) => {
                    let t = fill("name with “{}”", &[n]);
                    say(if *not { fill("not {}", &[&t]) } else { t }, BONE);
                }
                Term::Unknown(w) => say(fill("“{}” is unknown", &[w]), TROUBLE),
            }
        }
        if !l.answer.terms.is_empty() {
            let g = k.ui.painter().layout_job(job);
            let high = g.size().y;
            k.ui.painter().galley(pos2(r.left() + 14.0, y), g, BONE);
            y += high + 8.0;
        }

        let list = Rect::from_min_max(pos2(area.left(), y + 4.0), area.max);
        scroll(k, "traits", list, |k, r| {
            let mut y = r.top();
            // The player's collections.
            let title = |k: &Kit, y: f32, t: &str| {
                k.words(pos2(r.left(), y + 14.0), LEFT, t, jost(21.0), BONE);
                y + 34.0
            };
            y = title(k, y, tr("Your collections"));
            let mut flow = Flow::new(r, y);
            let none = Shelf::default();
            for n in 0..tale.shelves.len().max(1) {
                let s = tale.shelves.get(n).unwrap_or(&none);
                let on = l.search.shelf == Some(n);
                let look = if on { Look::On } else if s.lines.is_empty() { Look::Empty } else { Look::Plain };
                if flow.chip(k, ("shelf", n), &shelf_name(s, n), Some(s.lines.len() as u32), look).clicked() {
                    l.search.shelf = if on { None } else { Some(n) };
                    // Those that died out belong to it too.
                    l.search.gone |= !on;
                    (l.naming, l.doomed) = (None, None);
                }
            }
            if tale.shelves.len() < SHELVES && flow.chip(k, "new shelf", tr("+ New"), None, Look::Empty).on_hover_text(tr("A new collection with a name of your own")).clicked() {
                l.naming = Some((new_shelf(&mut tale.shelves), String::new()));
            }
            y = flow.low() + 8.0;
            y = name_shelf(k, l, &mut tale.shelves, pos2(r.left(), y), r.width());
            if let Some(n) = l.search.shelf.filter(|n| *n > 0 && *n < tale.shelves.len() && l.naming.is_none()) {
                let a = k.quiet("rename shelf", pos2(r.left() + 4.0, y + 10.0), LEFT, tr("Rename"), 17.0, SOFT);
                if a.clicked() {
                    l.naming = Some((n, tale.shelves[n].name.clone()));
                }
                let sure = l.doomed == Some(n);
                if k.quiet("delete shelf", pos2(a.rect.right() + 16.0, y + 10.0), LEFT, if sure { tr("Really delete?") } else { tr("Delete") }, 17.0, if sure { TROUBLE } else { SOFT }).clicked() {
                    if sure {
                        tale.shelves.remove(n);
                        l.search.shelf = None;
                    }
                    l.doomed = if sure { None } else { Some(n) };
                }
                y += 30.0;
            }
            for section in Section::ALL {
                y = title(k, y + 10.0, tr(section.name()));
                let mut flow = Flow::new(r, y);
                for (n, t) in traits().iter().enumerate().filter(|t| t.1.section == section) {
                    let picked = l.search.picked.iter().position(|p| p.0 == n);
                    let count = l.answer.counts.get(n).copied().unwrap_or(0);
                    let look = match picked.map(|p| l.search.picked[p].1) {
                        Some(true) => Look::On,
                        Some(false) => Look::Off,
                        None if count == 0 => Look::Empty,
                        None => Look::Plain,
                    };
                    let mut a = flow.chip(k, ("trait chip", n), tr(t.name), (look != Look::Off).then_some(count), look);
                    if !t.about.is_empty() {
                        a = a.on_hover_text(tr(t.about));
                    }
                    let (yes, no) = (a.clicked(), a.secondary_clicked());
                    if yes || no {
                        let was = picked.map(|p| l.search.picked.remove(p).1);
                        if was != Some(yes) {
                            l.search.picked.push((n, yes));
                        }
                    }
                }
                y = flow.low() + 6.0;
            }
            k.lines(pos2(r.left(), y + 6.0), r.width(), tr("Click what a species should have. A click with the right button picks what it should not have."), text(16.0), faint(SOFT, 0.8), Align::Min).bottom() + 20.0
        });
    }

    /// The middle: all species that fit.
    fn shelf_of_cards(&mut self, k: &mut Kit, l: &mut Library, area: Rect, go: &mut Option<Go>) {
        let live = self.live.as_mut().unwrap();
        let count = l.answer.found.len();
        let head = k.words(pos2(area.left(), area.top() + 18.0), LEFT, if count == 1 { tr("1 species").to_string() } else { fill("{} species", &[&thousands(count as u32)]) }, jost(28.0), BONE);
        let alive: u32 = l.answer.found.iter().map(|c| c.now).sum();
        k.words(pos2(head.right() + 14.0, area.top() + 20.0), LEFT, cells(alive), text(18.0), SOFT);
        if alive > 0 {
            let wide = k.wide(tr("Show in the world"), jost_medium(24.0)) + 44.0;
            let r = Rect::from_min_size(pos2(area.right() - wide, area.top() - 4.0), vec2(wide, 44.0));
            if k.bar("shine", r, tr("Show in the world")).on_hover_text(tr("Matching cells shine in the sea, and all others fade")).clicked() {
                *go = Some(Go::Shine(l.search.clone()));
            }
        }
        let y = area.top() + 52.0;
        let mut x = area.left() - 8.0;
        for order in Order::ALL {
            let t = match order {
                Order::Number => tr("Number"),
                Order::Size => tr("Size"),
                Order::Speed => tr("Speed"),
                Order::Age => tr("Age"),
                Order::Name => tr("Name"),
            };
            let a = k.pill(("order", t), pos2(x, y), t, 17.0, l.order == order);
            x = a.rect.right() + 2.0;
            if a.clicked() {
                l.order = order;
            }
        }
        let t = tr("Also died out");
        let at = pos2(area.right() - k.wide(t, text(17.0)) - 10.0, y + 15.0);
        let a = k.quiet("also gone", at, LEFT, t, 17.0, if l.search.gone { BONE } else { SOFT });
        let dot = at - vec2(16.0, 0.0);
        k.ring(dot, 7.0, 1.5, BONE);
        if l.search.gone {
            k.dot(dot, 4.0, BONE);
        }
        if a.clicked() {
            l.search.gone = !l.search.gone;
        }

        if count == 0 {
            k.lines(pos2(area.left(), area.top() + 130.0), area.width(), if l.search.gone { tr("No species like that has lived here yet.") } else { tr("No living species is like that. Maybe one that died out was.") }, text(20.0), SOFT, Align::Min);
            return;
        }
        let tree = &live.world.tree;
        let tale = &mut live.world.tale;
        let grid = Rect::from_min_max(pos2(area.left() - 10.0, area.top() + 96.0), area.max);
        let across = ((grid.width() - 16.0) / 190.0).floor().max(2.0) as usize;
        let step = vec2((grid.width() - 16.0) / across as f32, 226.0);
        let mut changed = false;
        scroll(k, "cards", grid, |k, r| {
            let shown = k.ui.clip_rect();
            for (i, c) in l.answer.found.iter().enumerate() {
                let at = r.min + vec2(step.x * (i % across) as f32, step.y * (i / across) as f32);
                let place = Rect::from_min_size(at, step);
                let Some(line) = tree.lines.get(c.line) else { continue };
                if !shown.intersects(place) {
                    continue;
                }
                let a = k.press(("card", c.line), place.shrink(4.0));
                let on = l.chosen == Some(c.line);
                if on || a.hovered() {
                    k.ui.painter().rect_filled(place.shrink(4.0), 18.0, faint(BONE, if on { 0.16 } else { 0.08 }));
                }
                let color = KINDS[line.genes.kind as usize % 4];
                let mid = pos2(place.center().x, at.y + 76.0);
                l.gallery.show(k, &line.genes, mid, 60.0, color);
                if c.now == 0 {
                    k.dot(mid, 60.0, faint(INK, 0.45));
                }
                let name = fit(k, line.name(), italic(19.0), step.x - 24.0);
                k.words(pos2(mid.x, at.y + 153.0), MID, name, italic(19.0), BONE);
                let value = match l.order {
                    Order::Size => fill("Size {}", &[&(c.size as u32)]),
                    Order::Speed => fill("Speed {}", &[&tenths(c.speed)]),
                    Order::Age => clock(c.lived),
                    _ if c.now == 0 => fill("died out at {}", &[&clock(line.ended)]),
                    _ => cells(c.now),
                };
                k.words(pos2(mid.x, at.y + 176.0), MID, value, text(16.0), SOFT);
                // The first thing that makes it special.
                let tag = traits().iter().enumerate().find(|(n, t)| t.section == Section::Tag && c.bits.has(*n) && t.name != "Died out");
                if let Some((_, t)) = tag {
                    k.words(pos2(mid.x, at.y + 199.0), MID, fit(k, tr(t.name), bold(15.0), step.x - 24.0), bold(15.0), BONE);
                }
                let loved = tale.shelves.first().is_some_and(|s| s.lines.contains(&(c.line as u32)));
                if loved || a.hovered() || on {
                    let heart = pos2(place.right() - 28.0, at.y + 28.0);
                    let b = k.press(("love", c.line), Rect::from_center_size(heart, vec2(36.0, 36.0))).on_hover_text(tr("Favorites"));
                    star(k, heart, 10.0, loved, if b.hovered() || loved { BONE } else { SOFT });
                    if b.clicked() {
                        library::toggle(&mut tale.shelves, 0, c.line as u32);
                        changed = true;
                    }
                }
                if a.clicked() {
                    l.chosen = Some(c.line);
                }
                if a.double_clicked() {
                    *go = Some(Go::Species(c.line));
                }
            }
            r.top() + step.y * count.div_ceil(across) as f32 + 10.0
        });
        if changed {
            l.answer.again();
        }
    }

    /// The right side: the chosen species with its collections, its family and its doubles.
    fn one_card(&mut self, k: &mut Kit, l: &mut Library, area: Rect, go: &mut Option<Go>) {
        let lines = self.live.as_ref().unwrap().world.tree.lines.len();
        let Some(n) = l.chosen.filter(|n| *n < lines).or(l.answer.found.first().map(|c| c.line)).filter(|n| *n < lines) else { return };
        let genes = self.live.as_ref().unwrap().world.tree.lines[n].genes;
        self.pose(0, genes, number(&genes) as u32);
        if l.kin.as_ref().is_none_or(|c| c.of != (n, l.stamp)) {
            let tree = &self.live.as_ref().unwrap().world.tree;
            let mut near = library::relatives(tree, &l.cards, n);
            let mut doubles = library::doubles(tree, &l.cards, n);
            near.truncate(4);
            doubles.truncate(4);
            l.kin = Some(Kin { of: (n, l.stamp), near, doubles });
        }
        let portrait = &self.menus.portraits[0];
        let world = &mut self.live.as_mut().unwrap().world;
        let (tree, tale) = (&world.tree, &mut world.tale);
        let line = &tree.lines[n];
        let color = KINDS[line.genes.kind as usize % 4];
        let bits = l.cards.iter().find(|c| c.line == n).map(|c| c.bits).unwrap_or_default();
        k.line(vec![pos2(area.left() - 16.0, area.top()), pos2(area.left() - 16.0, area.bottom())], 1.0, faint(BONE, 0.15));
        scroll(k, "one", area, |k, r| {
            let mid = r.center().x;
            if let Some(p) = portrait {
                p.show(k, pos2(mid, r.top() + 122.0), 118.0);
            }
            let loved = tale.shelves.first().is_some_and(|s| s.lines.contains(&(n as u32)));
            let heart = pos2(r.right() - 22.0, r.top() + 22.0);
            let a = k.press("love this", Rect::from_center_size(heart, vec2(44.0, 44.0))).on_hover_text(tr("Favorites"));
            star(k, heart, 13.0, loved, if a.hovered() || loved { BONE } else { SOFT });
            if a.clicked() {
                library::toggle(&mut tale.shelves, 0, n as u32);
                l.answer.again();
            }
            let mut y = r.top() + 268.0;
            k.words(pos2(mid, y), MID, fit(k, line.name(), italic(28.0), r.width()), italic(28.0), BONE);
            y += 30.0;
            let state = if line.now > 0 { cells(line.now) } else { fill("died out at {}", &[&clock(line.ended)]) };
            let t = format!("{}, {state}", tr(tale.group(tree, n).name()));
            let wide = k.wide(&t, text(18.0));
            k.dot(pos2(mid - wide / 2.0 - 12.0, y), 5.0, color);
            k.words(pos2(mid, y), MID, t, text(18.0), SOFT);
            y += 24.0;
            // What can be done with it.
            let mut acts = vec![(tr("Its page"), Go::Species(n))];
            if line.now > 0 {
                acts.push((tr("Visit one"), Go::Visit(n)));
                acts.push((tr("Light up"), Go::Shine(Search { only: Some(n), ..Default::default() })));
            }
            let wide: f32 = acts.iter().map(|a| k.wide(a.0, text(17.0)) + 28.0).sum::<f32>() - 6.0;
            let mut flow = Flow { r, at: pos2((mid - wide / 2.0).max(r.left()), y) };
            for (t, to) in acts {
                if flow.chip(k, ("card act", t), t, None, Look::Plain).clicked() {
                    *go = Some(to);
                }
            }
            y = flow.low() + 14.0;
            let title = |k: &Kit, y: f32, t: &str| {
                k.words(pos2(r.left(), y + 12.0), LEFT, t, jost(20.0), BONE);
                y + 32.0
            };
            // What it is like. Each word can be added to the search.
            y = title(k, y, tr("What it is like"));
            let mut flow = Flow::new(r, y);
            for (i, t) in traits().iter().enumerate().filter(|(i, t)| bits.has(*i) && !matches!(t.section, Section::Part | Section::Variant | Section::Food | Section::Life)) {
                let on = l.search.picked.contains(&(i, true));
                if flow.chip(k, ("like", i), tr(t.name), None, if on { Look::On } else { Look::Plain }).on_hover_text(tr("Find others like that")).clicked() {
                    l.search.picked.retain(|p| p.0 != i);
                    if !on {
                        l.search.picked.push((i, true));
                    }
                }
            }
            y = flow.low() + 14.0;
            y = title(k, y, tr("In your collections"));
            let mut flow = Flow::new(r, y);
            for s in 1..tale.shelves.len() {
                let on = tale.shelves[s].lines.contains(&(n as u32));
                let name = tale.shelves[s].name.clone();
                if flow.chip(k, ("put", s), &name, None, if on { Look::On } else { Look::Plain }).clicked() {
                    library::toggle(&mut tale.shelves, s, n as u32);
                    l.answer.again();
                }
            }
            if tale.shelves.len() < SHELVES && flow.chip(k, "put new", tr("+ New"), None, Look::Empty).on_hover_text(tr("A new collection with a name of your own")).clicked() {
                let s = new_shelf(&mut tale.shelves);
                library::toggle(&mut tale.shelves, s, n as u32);
                l.naming = Some((s, String::new()));
            }
            y = flow.low() + 14.0;

            let mut other = |k: &mut Kit, y: f32, o: usize, what: String, id: &str| {
                let Some(line) = tree.lines.get(o) else { return };
                let place = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 60.0));
                let a = k.press((id, o), place);
                if a.hovered() {
                    k.ui.painter().rect_filled(place, 30.0, faint(BONE, 0.1));
                }
                l.gallery.show(k, &line.genes, pos2(r.left() + 30.0, y + 30.0), 26.0, KINDS[line.genes.kind as usize % 4]);
                let x = r.left() + 68.0;
                k.words(pos2(x, y + 19.0), LEFT, fit(k, line.name(), italic(19.0), r.right() - x), italic(19.0), if line.now > 0 { BONE } else { SOFT });
                k.words(pos2(x, y + 41.0), LEFT, fit(k, &what, text(15.0), r.right() - x), text(15.0), SOFT);
                if a.clicked() {
                    l.chosen = Some(o);
                }
            };
            let Some(Kin { near, doubles, .. }) = &l.kin else { return y };
            if !near.is_empty() {
                y = title(k, y, tr("Close family"));
                for (o, steps) in near.iter().take(3) {
                    let what = if line.parent == *o as u32 {
                        tr("its ancestor").to_string()
                    } else if tree.lines.get(*o).is_some_and(|c| c.parent == n as u32) {
                        tr("its descendant").to_string()
                    } else {
                        fill("{} steps apart", &[steps])
                    };
                    other(k, y, *o, what, "near");
                    y += 62.0;
                }
                y += 10.0;
            }
            if !doubles.is_empty() {
                y = title(k, y, tr("Doubles that are not family"));
                for d in doubles.iter().take(3) {
                    let what = if d.same.is_empty() { tr("is built nearly the same").to_string() } else { fill("both came up with: {}", &[&d.same.iter().map(|t| tr(traits()[*t].name)).collect::<Vec<_>>().join(", ")]) };
                    other(k, y, d.line, what, "double");
                    y += 62.0;
                }
            }
            y + 20.0
        });
    }

    // ---- the parts ----

    fn parts_room(&mut self, k: &mut Kit, l: &mut Library, go: &mut Option<Go>) {
        let live = self.live.as_ref().unwrap();
        let (tree, tale, age) = (&live.world.tree, &live.world.tale, live.world.age());
        let all: Vec<usize> = traits().iter().enumerate().filter(|(_, t)| t.inherited() && part_of(t.section)).map(|t| t.0).collect();
        let what = l.part.filter(|n| all.contains(n)).unwrap_or_else(|| all.iter().copied().find(|n| traits()[*n].section == Section::Part && traits()[*n].name == "Chloroplasts").unwrap_or(all[0]));
        let living: Vec<&Card> = l.cards.iter().filter(|c| c.now > 0).collect();
        let area = Rect::from_min_max(pos2(90.0, 166.0), pos2(440.0, k.size.y - 26.0));
        let mut part = l.part;
        scroll(k, "parts", area, |k, r| {
            let mut y = r.top();
            for section in [Section::Part, Section::Variant, Section::Guard, Section::Movement] {
                k.words(pos2(r.left() + 6.0, y + 14.0), LEFT, tr(section.name()), jost(21.0), BONE);
                y += 34.0;
                for n in all.iter().copied().filter(|n| traits()[*n].section == section) {
                    let row = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 32.0));
                    let a = k.press(("part", n), row);
                    let on = n == what;
                    if on || a.hovered() {
                        k.ui.painter().rect_filled(row, 16.0, faint(BONE, if on { 0.18 } else { 0.09 }));
                    }
                    let count = living.iter().filter(|c| c.bits.has(n)).count();
                    let color = if count > 0 { BONE } else { faint(SOFT, 0.6) };
                    k.words(pos2(row.left() + 14.0, row.center().y), LEFT, tr(traits()[n].name), text(19.0), color);
                    k.words(pos2(row.right() - 12.0, row.center().y), RIGHT, thousands(count as u32), bold(16.0), if count > 0 { SOFT } else { faint(SOFT, 0.5) });
                    if a.clicked() {
                        part = Some(n);
                    }
                    y += 33.0;
                }
                y += 14.0;
            }
            y
        });
        l.part = part;
        if l.spread.as_ref().is_none_or(|s| s.0 != (what, l.stamp)) {
            l.spread = Some(((what, l.stamp), library::spread(tree, tale, what, age)));
        }
        let s = &l.spread.as_ref().unwrap().1;
        let t = &traits()[what];
        let (left, right) = (500.0, k.size.x - 420.0);
        k.words(pos2(left, 186.0), LEFT, tr(t.name), jost(42.0), BONE);
        let mut y = k.lines(pos2(left, 216.0), right - left - 20.0, tr(t.about), text(19.0), SOFT, Align::Min).bottom() + 8.0;
        for (line, color) in crate::why::lines(t.name) {
            y = k.lines(pos2(left, y), right - left - 20.0, line, text(18.0), color, Align::Min).bottom() + 6.0;
        }
        y += 22.0;
        let has: Vec<&&Card> = living.iter().filter(|c| c.bits.has(what)).collect();
        let (mine, whole): (u32, u32) = (has.iter().map(|c| c.now).sum(), living.iter().map(|c| c.now).sum());
        if let Some(f) = s.first {
            let e = k.words(pos2(left, y), LEFT, tr("First seen in"), text(20.0), SOFT);
            let a = k.quiet("first", pos2(e.right() + 8.0, y), LEFT, tree.lines[f].name(), 20.0, BONE);
            if a.clicked() {
                *go = Some(Go::Species(f));
            }
            let when = if tree.lines[f].born <= 0.0 { tr("from the very beginning").to_string() } else { fill("at {}", &[&clock(tree.lines[f].born)]) };
            k.words(pos2(a.rect.right(), y), LEFT, when, text(20.0), SOFT);
            y += 30.0;
            let share = mine as f32 / whole.max(1) as f32;
            let t = if s.lost == 0 { fill("{} of {} living species have it, and {} of all cells.", &[&has.len(), &living.len(), &percent(share)]) } else { fill("{} of {} living species have it, and {} of all cells. {} times it was lost again.", &[&has.len(), &living.len(), &percent(share), &s.lost]) };
            y = k.lines(pos2(left, y - 11.0), right - left - 20.0, t, text(20.0), SOFT, Align::Min).bottom() + 44.0;
        } else {
            k.words(pos2(left, y), LEFT, tr("Nobody in this world has ever had it."), text(20.0), SOFT);
            return;
        }
        k.words(pos2(left, y), LEFT, tr("How it spread"), jost(24.0), BONE);
        let room = Rect::from_min_max(pos2(left + 54.0, y + 34.0), pos2(right - 30.0, (k.size.y - 330.0).max(y + 170.0)));
        for i in 0..=2 {
            let v = i as f32 / 2.0;
            let y = room.bottom() - v * room.height();
            k.line(vec![pos2(room.left(), y), pos2(room.right(), y)], 1.0, faint(BONE, 0.12));
            k.words(pos2(room.left() - 12.0, y), RIGHT, percent(v), text(16.0), SOFT);
        }
        let end = age.max(1.0);
        for i in 0..=4 {
            let v = i as f32 / 4.0;
            k.words(pos2(room.left() + room.width() * v, room.bottom() + 20.0), MID, clock(end * v as f64), text(16.0), SOFT);
        }
        let points: Vec<Pos2> = s.share.iter().map(|(a, v)| pos2(room.left() + (*a / end) as f32 * room.width(), room.bottom() - v * room.height())).collect();
        let mut m = egui::Mesh::default();
        for p in &points {
            let n = m.vertices.len() as u32;
            m.colored_vertex(*p, faint(BONE, 0.2 * k.opacity()));
            m.colored_vertex(pos2(p.x, room.bottom()), faint(BONE, 0.03 * k.opacity()));
            if n > 0 {
                m.add_triangle(n - 2, n - 1, n);
                m.add_triangle(n - 1, n + 1, n);
            }
        }
        k.add(m);
        k.line(points, 2.5, BONE);
        // Who came up with it, also as marks on the time below.
        for n in &s.inventors {
            let x = room.left() + (tree.lines[*n].born / end) as f32 * room.width();
            k.dot(pos2(x, room.bottom()), 5.0, KINDS[tree.lines[*n].genes.kind as usize % 4]);
        }
        let y = room.bottom() + 58.0;
        let title = match s.inventors.len() {
            0 => tr("The first cells had it already. Nobody had to come up with it again.").to_string(),
            1 => tr("One species came up with it on its own").to_string(),
            n => fill("{} species came up with it on their own", &[&n]),
        };
        k.words(pos2(left, y), LEFT, title, jost(22.0), BONE);
        let step = 150.0;
        for (i, n) in s.inventors.iter().take(((right - left) / step) as usize).enumerate() {
            let line = &tree.lines[*n];
            let at = pos2(left + step * (i as f32 + 0.5), y + 76.0);
            let a = k.press(("inventor", *n), Rect::from_center_size(at + vec2(0.0, 22.0), vec2(step - 6.0, 150.0)));
            l.gallery.show(k, &line.genes, at, if a.hovered() { 46.0 } else { 43.0 }, KINDS[line.genes.kind as usize % 4]);
            k.words(at + vec2(0.0, 60.0), MID, fit(k, line.name(), italic(17.0), step - 10.0), italic(17.0), BONE);
            k.words(at + vec2(0.0, 82.0), MID, clock(line.born), text(15.0), SOFT);
            if a.clicked() {
                *go = Some(Go::Species(*n));
            }
        }

        // The right side: all living species that have it.
        let side = Rect::from_min_max(pos2(right + 20.0, 166.0), pos2(k.size.x - 40.0, k.size.y - 26.0));
        k.words(pos2(side.left(), side.top() + 16.0), LEFT, tr("Who has it"), jost(24.0), BONE);
        let mut top = side.top() + 44.0;
        if has.is_empty() {
            k.words(pos2(side.left(), top + 10.0), LEFT, tr("Nobody who is alive now."), text(19.0), SOFT);
            return;
        }
        if k.bar("shine part", Rect::from_min_size(pos2(side.left(), top), vec2(side.width() - 16.0, 44.0)), tr("Show in the world")).clicked() {
            *go = Some(Go::Shine(Search { picked: vec![(what, true)], ..Default::default() }));
        }
        top += 60.0;
        let mut has: Vec<&Card> = has.into_iter().copied().collect();
        library::sort(&mut has, tree, Order::Number);
        let gallery = &mut l.gallery;
        scroll(k, "owners", Rect::from_min_max(pos2(side.left(), top), side.max), |k, r| {
            let step = vec2(r.width() / 2.0, 170.0);
            for (i, c) in has.iter().enumerate() {
                let place = Rect::from_min_size(r.min + vec2(step.x * (i % 2) as f32, step.y * (i / 2) as f32), step);
                if !k.ui.clip_rect().intersects(place) {
                    continue;
                }
                let line = &tree.lines[c.line];
                let a = k.press(("owner", c.line), place.shrink(3.0));
                if a.hovered() {
                    k.ui.painter().rect_filled(place.shrink(3.0), 18.0, faint(BONE, 0.1));
                }
                let at = pos2(place.center().x, place.top() + 58.0);
                gallery.show(k, &line.genes, at, 46.0, KINDS[line.genes.kind as usize % 4]);
                k.words(at + vec2(0.0, 64.0), MID, fit(k, line.name(), italic(18.0), step.x - 16.0), italic(18.0), BONE);
                k.words(at + vec2(0.0, 87.0), MID, cells(c.now), text(15.0), SOFT);
                if a.clicked() {
                    *go = Some(Go::Species(c.line));
                }
            }
            r.top() + step.y * has.len().div_ceil(2) as f32
        });
    }

    // ---- the album ----

    fn album_room(&mut self, k: &mut Kit, l: &mut Library) {
        let mine = &self.live.as_ref().unwrap().world.tale.album;
        let none = Hall::default();
        let hall = self.menus.hall.as_ref().unwrap_or(&none);
        let slots: Vec<usize> = traits().iter().enumerate().filter(|t| t.1.album).map(|t| t.0).collect();
        let known = |n: &usize| traits()[*n].name;
        let count = |list: &[library::Found]| slots.iter().filter(|n| list.iter().any(|f| f.what == known(n))).count();
        k.words(pos2(420.0, 129.0), LEFT, fill("This world has filled {} of {} places. In all your worlds it is {}.", &[&count(mine), &slots.len(), &count(&hall.album)]), text(19.0), SOFT);
        let area = Rect::from_min_max(pos2(90.0, 166.0), pos2(k.size.x - 50.0, k.size.y - 20.0));
        let mut open = None;
        let gallery = &mut l.gallery;
        scroll(k, "album", area, |k, r| {
            const STEP: Vec2 = vec2(159.0, 158.0);
            let across = (r.width() / STEP.x).floor().max(1.0);
            let step = vec2(r.width() / across, STEP.y);
            let mut y = r.top();
            for section in Section::ALL {
                let list: Vec<usize> = slots.iter().copied().filter(|n| traits()[*n].section == section).collect();
                if list.is_empty() {
                    continue;
                }
                k.words(pos2(r.left() + 6.0, y + 14.0), LEFT, tr(section.name()), jost(22.0), BONE);
                y += 32.0;
                for (i, n) in list.iter().enumerate() {
                    let (x, row) = (i % across as usize, i / across as usize);
                    let at = pos2(r.left() + step.x * (x as f32 + 0.5), y + step.y * row as f32 + 50.0);
                    let t = &traits()[*n];
                    let place = Rect::from_center_size(at + vec2(0.0, 26.0), step - vec2(6.0, 4.0));
                    if !k.ui.clip_rect().intersects(place) {
                        continue;
                    }
                    let mut a = k.press(("slot", *n), place);
                    if !t.about.is_empty() {
                        a = a.on_hover_text(tr(t.about));
                    }
                    if a.hovered() {
                        k.ui.painter().rect_filled(place, 18.0, faint(BONE, 0.08));
                    }
                    let here = mine.iter().find(|f| f.what == t.name);
                    let there = hall.album.iter().find(|f| f.what == t.name);
                    let genes = here.and_then(|f| f.genes());
                    match &genes {
                        Some(g) => gallery.show(k, g, at, 44.0, KINDS[g.kind as usize % 4]),
                        None => outline(k, at, 38.0, *n as f32),
                    }
                    let mut size = 17.0;
                    while size > 12.0 && k.wide(tr(t.name), jost_medium(size)) > step.x - 6.0 {
                        size -= 0.5;
                    }
                    k.words(at + vec2(0.0, 61.0), MID, tr(t.name), jost_medium(size), faint(BONE, if here.is_some() { 1.0 } else { 0.6 }));
                    let low = at + vec2(0.0, 83.0);
                    match (here, there) {
                        (Some(f), _) => {
                            let when = clock(f.age);
                            let wide = k.wide(&when, text(14.0)) + 6.0;
                            let name = fit(k, &f.name, italic(15.0), step.x - 10.0 - wide);
                            let whole = k.wide(&name, italic(15.0)) + wide;
                            let e = k.words(low - vec2(whole / 2.0, 0.0), LEFT, name, italic(15.0), SOFT);
                            k.words(pos2(e.right() + 6.0, low.y), LEFT, when, text(14.0), faint(SOFT, 0.8));
                        }
                        (None, Some(f)) => {
                            k.words(low, MID, fit(k, &fill("already in {}", &[&f.world]), text(14.0), step.x - 8.0), text(14.0), faint(SOFT, 0.8));
                        }
                        _ => {}
                    }
                    if a.clicked() && here.is_some() {
                        open = Some(*n);
                    }
                }
                y += step.y * list.len().div_ceil(across as usize) as f32 + 6.0;
            }
            y
        });
        if let Some(n) = open {
            l.room = Room::Search;
            l.chosen = None;
            l.search = Search { picked: vec![(n, true)], gone: true, ..Default::default() };
        }
    }

    // ---- the light in the sea ----

    /// Says what shines in the sea, and leads to it.
    pub(super) fn spotlight(&mut self, k: &mut Kit) {
        self.seek();
        let Some(s) = &self.menus.library.spot else { return };
        let count = if s.lines.len() == 1 { tr("1 species").to_string() } else { fill("{} species", &[&s.lines.len()]) };
        let state = if s.lines.is_empty() { tr("nobody alive now").to_string() } else if s.search.only.is_some() { cells(s.cells) } else { format!("{count}, {}", cells(s.cells)) };
        let name = s.label.clone();
        let some = !s.lines.is_empty();
        let y = 100.0;
        let buttons = [("spot go", tr("Go to one")), ("spot film", tr("Film")), ("spot library", tr("Library"))];
        let buttons = &buttons[if some { 0 } else { 2 }..];
        let words = k.wide(&name, jost_medium(20.0)) + 12.0 + k.wide(&state, text(18.0));
        let wide = 46.0 + words + 14.0 + buttons.iter().map(|b| k.wide(b.1, bold(18.0)) + 22.0).sum::<f32>() + 44.0;
        let r = Rect::from_center_size(pos2(k.size.x / 2.0, y), vec2(wide, 46.0));
        k.solid.push(r);
        k.ui.painter().rect_filled(r, 23.0, faint(INK, 0.88));
        let glow = 0.6 + 0.4 * (k.time * 2.4).sin();
        k.glow(pos2(r.left() + 26.0, y), vec2(16.0, 16.0), faint(BONE, 0.5 * glow), Color32::TRANSPARENT);
        k.dot(pos2(r.left() + 26.0, y), 5.0, BONE);
        let e = k.plain(pos2(r.left() + 46.0, y), LEFT, name, jost_medium(20.0), BONE).right();
        let mut x = k.plain(pos2(e + 12.0, y), LEFT, state, text(18.0), SOFT).right() + 14.0 + 11.0;
        let mut pressed = "";
        for (id, t) in buttons {
            let a = k.quiet(*id, pos2(x, y), LEFT, t, 18.0, BONE);
            x += k.wide(*t, bold(18.0)) + 22.0;
            if a.clicked() {
                pressed = id;
            }
        }
        if k.knob("spot close", pos2(r.right() - 24.0, y), 14.0, icons::CLOSE, crate::ui::Fill::Hollow, tr("Everyone shines again")).clicked() {
            self.menus.library.spot = None;
        }
        match pressed {
            "spot go" => {
                let l = &mut self.menus.library;
                if let Some(s) = &mut l.spot {
                    l.going = s.lines.get(s.turn % s.lines.len().max(1)).copied();
                    s.turn += 1;
                }
            }
            "spot film" => self.record(None),
            "spot library" => {
                let l = &mut self.menus.library;
                l.room = Room::Search;
                if let Some(s) = &l.spot {
                    match s.search.only {
                        Some(n) => l.chosen = Some(n),
                        None => l.search = s.search.clone(),
                    }
                }
                self.menus.book.tab = Tab::Library;
                self.go(Page::Book);
            }
            _ => {}
        }
    }

    /// Takes the camera to a cell of the wanted species, once the census has found one.
    fn seek(&mut self) {
        let (Some(n), Some(live)) = (self.menus.library.going, &mut self.live) else { return };
        let slot = live.world.tree.lines.get(n).map_or(NONE, |l| l.slot);
        if slot == NONE {
            self.menus.library.going = None;
            return;
        }
        live.census.wish = slot;
        let Some(look) = live.look.as_ref().filter(|m| m.wish == slot) else { return };
        let found = look.pick(crate::census::Pick::Wish).copied();
        self.menus.library.going = None;
        if let Some(f) = found {
            self.visit(f.slot, f.seed, 45.0);
        }
    }
}

/// Adds an empty collection and returns its place.
fn new_shelf(shelves: &mut Vec<Shelf>) -> usize {
    if shelves.is_empty() {
        shelves.push(Shelf::default());
    }
    let n = shelves.len();
    shelves.push(Shelf { name: fill("Collection {}", &[&n]), lines: Vec::new() });
    n
}
/// The line in which the name of a collection is typed. Returns where the next thing below can begin.
fn name_shelf(k: &mut Kit, l: &mut Library, shelves: &mut [Shelf], at: Pos2, wide: f32) -> f32 {
    let Some((n, name)) = &mut l.naming else { return at.y };
    let r = Rect::from_min_size(at, vec2(wide.min(300.0), 32.0));
    let edit = egui::TextEdit::singleline(name).font(text(20.0)).text_color(BONE).char_limit(24).frame(egui::Frame::NONE).desired_width(r.width()).hint_text(egui::RichText::new(tr("Name of the collection")).font(text(20.0)).color(faint(SOFT, 0.6)));
    let a = k.ui.put(r, edit);
    k.line(vec![r.left_bottom(), r.right_bottom()], 1.5, BONE);
    if a.lost_focus() {
        let name = name.trim();
        if let (Some(s), false) = (shelves.get_mut(*n), name.is_empty()) {
            s.name = name.into();
        }
        l.naming = None;
    } else if !a.has_focus() {
        a.request_focus();
    }
    r.bottom() + 8.0
}

/// A star, filled for favorites.
fn star(k: &Kit, at: Pos2, r: f32, on: bool, color: Color32) {
    let points: Vec<Pos2> = (0..10).map(|i| at + crate::ui::way(i as f32 * std::f32::consts::PI / 5.0 - std::f32::consts::FRAC_PI_2) * if i % 2 == 0 { r } else { r * 0.45 }).collect();
    if on {
        let mut m = egui::Mesh::default();
        let color = faint(color, k.opacity());
        m.colored_vertex(at, color);
        points.iter().for_each(|p| m.colored_vertex(*p, color));
        (0..10).for_each(|i| m.add_triangle(0, 1 + i, 1 + (i + 1) % 10));
        k.add(m);
    }
    k.add(egui::Shape::closed_line(points, egui::Stroke::new(1.6, color)));
}
/// The dark outline of a cell that nobody has seen yet.
fn outline(k: &Kit, at: Pos2, r: f32, n: f32) {
    let points: Vec<Pos2> = (0..48)
        .map(|i| i as f32 / 48.0 * std::f32::consts::TAU)
        .map(|a| at + crate::ui::way(a) * r * (1.0 + 0.10 * (2.0 * a + n).sin() + 0.07 * (3.0 * a + n * 2.3).sin()))
        .collect();
    let mut m = egui::Mesh::default();
    let dark = faint(Color32::from_rgb(1, 6, 11), 0.9 * k.opacity());
    m.colored_vertex(at, dark);
    points.iter().for_each(|p| m.colored_vertex(*p, dark));
    (0..48).for_each(|i| m.add_triangle(0, 1 + i, 1 + (i + 1) % 48));
    k.add(m);
    k.add(egui::Shape::closed_line(points, egui::Stroke::new(1.5, faint(BONE, 0.28))));
    k.words(at, MID, "?", jost(26.0), faint(BONE, 0.3));
}
