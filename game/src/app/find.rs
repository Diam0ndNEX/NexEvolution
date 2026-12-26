//! The search over everything: species, powers, maps, parts, genes, pages and things to do.
use super::powers::Hand;
use super::sea::{shape_color, shape_icon, Drawer, Over};
use super::*;
use crate::lang::cells;
use crate::shape::Shape;
use crate::species::ORGANELLES;
use crate::ui::{faint, icons, icons::Icon, text, BONE, KINDS, LEFT};
use egui::{pos2, vec2, Align, Rect};

/// What stands in the field of the search, and which line is chosen.
#[derive(Default)]
pub struct Find {
    text: String,
    at: usize,
}
impl Find {
    pub fn typed(t: &str) -> Self {
        Self { text: t.into(), at: 0 }
    }
}
#[derive(Clone)]
enum To {
    Species(usize),
    Power(Hand),
    Call(u32),
    Map(usize),
    Gene(usize),
    Part(usize),
    Page(Page),
    Tab(book::Tab),
    Drawer(Drawer, usize),
    Over(Over),
    Place([f32; 2]),
    Do(&'static str),
}
struct Hit {
    icon: Icon,
    color: Color32,
    name: String,
    about: String,
    to: To,
    rank: u32,
}

/// Letters for comparing: small, and without dots, so that "wurze" finds "Würze".
fn plain(t: &str) -> String {
    t.to_lowercase().chars().map(|c| match c {
        'ä' => 'a',
        'ö' => 'o',
        'ü' => 'u',
        'é' => 'e',
        c => c,
    }).collect()
}
/// How well a name fits what was typed, or none if it does not.
fn fit(name: &str, want: &str) -> Option<u32> {
    let n = plain(name);
    if n.starts_with(want) {
        Some(3)
    } else if n.split([' ', '-', '(']).any(|w| w.starts_with(want)) {
        Some(2)
    } else {
        (want.len() > 2 && n.contains(want)).then_some(1)
    }
}

impl App {
    fn hits(&self, want: &str) -> Vec<Hit> {
        let mut all: Vec<Hit> = Vec::new();
        let mut add = |icon: Icon, color: Color32, name: &str, about: String, to: To, more: u32| {
            if let Some(f) = fit(name, want) {
                all.push(Hit { icon, color, name: name.into(), about, to, rank: f * 100 + more });
            }
        };
        let Some(live) = &self.live else { return all };
        let tree = &live.world.tree;
        for (n, l) in tree.lines.iter().enumerate() {
            let about = if l.now > 0 { cells(l.now) } else { tr("died out").to_string() };
            let size = (l.now.max(1).ilog2() * 2).min(40);
            add(icons::ONE_CELL, KINDS[l.genes.kind as usize % 4], l.name(), format!("{}, {about}", tr("Species")), To::Species(n), if l.now > 0 { 40 + size } else { 5 });
        }
        let power = tr("Power");
        for (icon, name, hand) in [(icons::CARE, tr("Heal"), Hand::Heal), (icons::DIVIDE, tr("Divide"), Hand::Breed), (icons::REMOVE, tr("Remove"), Hand::Remove)] {
            add(icon, BONE, name, power.into(), To::Power(hand), 60);
        }
        for s in Shape::ALL {
            add(shape_icon(s), shape_color(s), tr(s.words().0), power.into(), To::Power(Hand::Sea(s)), 60);
        }
        for c in super::nature::CALLS {
            add(super::nature::call_icon(c), super::nature::deed_color(c), super::nature::call_words(c).0, power.into(), To::Call(c), 60);
        }
        for p in &self.menus.atlas.all {
            let (icon, color) = super::atlas::sign(p);
            add(icon, color, &super::atlas::title(p), tr("Place in the sea").into(), To::Place(p.at), 55);
        }
        for (n, at) in live.world.spots.iter().enumerate().filter(|s| live.world.has[s.0]) {
            if let Some(at) = at {
                add(icons::AREA, crate::ui::GOLD, tr(crate::map::AREAS[n]), tr("Place in the sea").into(), To::Place(*at), 54);
            }
        }
        for (n, m) in watch::MAPS.iter().enumerate() {
            add(icons::AREA, BONE, tr(m), tr("Heat map").into(), To::Map(n), 30);
        }
        for (n, o) in ORGANELLES.iter().enumerate() {
            add(icons::ORGANELLE, BONE, tr(o), tr("Part of a cell").into(), To::Part(n), 35);
        }
        for (name, group) in super::change::names().filter(|n| !ORGANELLES.contains(&n.0)) {
            add(icons::GENES, BONE, tr(name), tr("Gene").into(), To::Gene(group), 32);
        }
        let page = tr("Page");
        for (icon, name, to) in [
            (icons::BOOK, tr("Field book"), To::Page(Page::Book)),
            (icons::BOOK, tr("Library"), To::Tab(book::Tab::Library)),
            (icons::GENES, tr("Evolution"), To::Tab(book::Tab::Evolution)),
            (icons::GRAIN, tr("Food web"), To::Tab(book::Tab::Web)),
            (icons::MAPS, tr("Atlas"), To::Tab(book::Tab::Atlas)),
            (icons::HISTORY, tr("Life stories"), To::Tab(book::Tab::Stories)),
            (icons::GROUP, tr("Compare"), To::Tab(book::Tab::Compare)),
            (icons::CLOCK, tr("Statistics"), To::Tab(book::Tab::Traits)),
            (icons::FLAG, tr("Records"), To::Tab(book::Tab::Records)),
            (icons::FIND, tr("Discoveries"), To::Tab(book::Tab::Finds)),
            (icons::DICE, tr("Predictions"), To::Tab(book::Tab::Bets)),
            (icons::PET, tr("Your pet"), To::Tab(book::Tab::Pet)),
            (icons::TREE, tr("Family tree"), To::Page(Page::Tree)),
            (icons::HISTORY, tr("Go back in time"), To::Page(Page::Past)),
            (icons::GENES, tr("Gene bank"), To::Page(Page::Bank)),
            (icons::PAPER, tr("Newspaper"), To::Page(Page::Paper)),
            (icons::MOON, tr("Overnight run"), To::Page(Page::Night)),
            (icons::DROP, tr("Settings"), To::Page(Page::Settings)),
            (icons::HISTORY, tr("Your worlds"), To::Page(Page::Worlds)),
            (icons::EXIT, tr("Main menu"), To::Page(Page::Menu)),
            (icons::POWERS, tr("Powers"), To::Drawer(Drawer::Powers, 0)),
            (icons::LIFE, tr("Species"), To::Drawer(Drawer::Life, 0)),
            (icons::LIFE, tr("Ways of life"), To::Drawer(Drawer::Life, 1)),
            (icons::LIFE, tr("Numbers"), To::Drawer(Drawer::Life, 2)),
            (icons::CLOCK, tr("Story"), To::Drawer(Drawer::Story, 0)),
            (icons::EYE, tr("Microscope"), To::Drawer(Drawer::View, 0)),
            (icons::CAMERA, tr("Camera"), To::Drawer(Drawer::Camera, 0)),
            (icons::STRIP, tr("Time-lapse"), To::Drawer(Drawer::Camera, 0)),
            (icons::KEYS, tr("Keys"), To::Over(Over::Keys)),
            (icons::FLAG, tr("Run until …"), To::Over(Over::Until)),
            (icons::SUN, tr("Season"), To::Over(Over::Sky)),
        ] {
            add(icon, BONE, name, page.into(), to, 50);
        }
        let act = tr("Action");
        for (icon, name, what) in [
            (icons::FILM, tr("Documentary"), "documentary"),
            (icons::CAMERA, tr("Record a film"), "film"),
            (icons::PICTURE, tr("Take a picture"), "photo"),
            (icons::HIDE, tr("Hide menus"), "hide"),
            (icons::SAVE, tr("Save now"), "save"),
            (icons::MARK, tr("Mark this place"), "mark"),
            (icons::EYE, tr("See as a cell"), "senses"),
            (icons::PAUSE, tr("Pause"), "pause"),
        ] {
            add(icon, BONE, name, act.into(), To::Do(what), 45);
        }
        all.sort_by(|a, b| b.rank.cmp(&a.rank).then_with(|| a.name.len().cmp(&b.name.len())));
        all.truncate(9);
        all
    }

    pub(super) fn find_window(&mut self, k: &mut Kit) {
        const ROW: f32 = 56.0;
        let mut f = std::mem::take(&mut self.menus.hud.find);
        self.named_places();
        let hits = self.hits(&plain(f.text.trim()));
        let r = Rect::from_min_size(pos2(k.size.x / 2.0 - 340.0, 130.0), vec2(680.0, 92.0 + ROW * hits.len().max(1) as f32 + 14.0));
        k.panel(r, 25.0);
        let field = Rect::from_min_size(r.min + vec2(18.0, 18.0), vec2(r.width() - 36.0, 54.0));
        let had = f.text.clone();
        k.field("find anything", field, &mut f.text, tr("A species, a power, a part, a page …"), 21.0, true);
        if f.text != had {
            f.at = 0;
        }
        let (up, down, enter) = k.ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::Enter)));
        let last = hits.len().saturating_sub(1);
        f.at = if down { f.at + 1 } else if up { f.at.saturating_sub(1) } else { f.at }.min(last);
        let mut chosen = enter.then_some(f.at);
        for (n, h) in hits.iter().enumerate() {
            let row = Rect::from_min_size(pos2(r.left() + 14.0, r.top() + 84.0 + ROW * n as f32), vec2(r.width() - 28.0, ROW - 3.0));
            if n == f.at {
                k.plate(row, 15.0);
            }
            if k.entry(("hit", n), row, Some(h.icon), &h.name, &h.about, Some(h.color)).clicked() {
                chosen = Some(n);
            }
        }
        if hits.is_empty() {
            k.plain(pos2(r.left() + 34.0, r.top() + 112.0), LEFT, tr("Nothing has this name"), text(18.0), SOFT);
        }
        // The first picture of an empty search says what can be found.
        let t = tr("Arrow keys choose, Enter opens, Esc closes.");
        k.lines(pos2(r.center().x, r.bottom() + 12.0), 640.0, t, text(16.0), faint(BONE, 0.8), Align::Center);
        self.menus.hud.find = f;
        if let Some(h) = chosen.and_then(|n| hits.get(n)) {
            self.menus.hud.over = None;
            self.follow_hit(h.to.clone());
        }
    }

    fn follow_hit(&mut self, to: To) {
        // Most of it lies in the sea.
        if self.page != Page::World && !matches!(to, To::Gene(_) | To::Part(_) | To::Page(_) | To::Tab(_)) {
            self.go(Page::World);
        }
        let some = self.live.as_ref().is_some_and(|l| l.selected.is_some());
        match to {
            To::Species(n) if self.live.as_ref().is_some_and(|l| l.world.tree.lines[n].now > 0) => {
                (self.menus.hud.drawer, self.menus.hud.life, self.menus.hud.line) = (Some(Drawer::Life), 0, Some(n));
                self.menus.library.going = Some(n);
            }
            To::Species(n) => self.open_species(n),
            To::Call(c) => self.pick_call(c),
            To::Power(h) => {
                self.menus.brush = None;
                self.hold_brush(h);
            }
            To::Place(at) => self.go_to(at),
            To::Map(n) => self.menus.map = n,
            To::Gene(group) if some => {
                (self.menus.tab, self.menus.change.group) = (3, group);
                self.go(Page::Cell);
            }
            To::Part(n) if some => {
                self.menus.tab = 1;
                self.go(Page::Cell);
                self.menus.start_part = Some(n);
            }
            To::Gene(_) | To::Part(_) => self.tell(tr("Click a cell first"), SOFT),
            To::Page(Page::Paper) => self.open_paper(),
            To::Page(Page::Menu) => self.open_menu(),
            To::Page(p) => {
                if p.menu() {
                    self.save();
                }
                self.go(p);
            }
            To::Tab(t) => {
                self.menus.book.tab = t;
                self.go(Page::Book);
            }
            To::Drawer(d, n) => {
                self.menus.hud.drawer = Some(d);
                if d == Drawer::Life {
                    (self.menus.hud.life, self.menus.hud.line, self.menus.hud.group) = (n, None, None);
                }
            }
            To::Over(o) => self.menus.hud.over = Some(o),
            To::Do("documentary") => self.start_documentary(),
            To::Do("film") => self.record(None),
            To::Do("photo") => self.menus.photo = true,
            To::Do("hide") => self.hide_menus(),
            To::Do("save") => {
                self.save();
                self.tell(tr("The world is saved"), BONE);
            }
            To::Do("mark") => self.mark_here(),
            To::Do("pause") => self.paused = true,
            To::Do(_) if some => self.enter_senses(),
            To::Do(_) => self.tell(tr("Click a cell first"), SOFT),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_of_a_word_counts_more_than_its_middle() {
        assert_eq!(fit("Food web", "foo"), Some(3));
        assert_eq!(fit("Food web", "web"), Some(2));
        assert_eq!(fit("Discoveries", "cover"), Some(1));
        assert_eq!(fit("Discoveries", "co"), None);
        assert_eq!(fit("Künftige Zahlen", "kunf"), Some(3));
    }
}
