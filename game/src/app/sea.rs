//! The sea and everything around it: the bar at the top, the places on the left, the chosen cell with its ring of
//! buttons, the small map, and time with its history at the bottom.
use super::powers::{Brush, Hand};
use super::watch::{kind_name, HEAT, MAPS, MAP_GROUPS, MAP_NOTES};
use super::*;
use crate::drops::{paint, place, place_under, Look};
use crate::god::{Act, Cells, Who};
use crate::groups::{self, Group};
use crate::hall::FINDS;
use crate::lang::{cells, german, thousands};
use crate::planet::Planet;
use crate::shape::Shape;
use crate::species::Genes;
use crate::ui::{bold, faint, icons, icons::Icon, italic, jost, pale, text, way, BLUE, BONE, GOLD, GOOD, KINDS, LEFT, MID, RIGHT, TROUBLE};
use crate::world::{CHANNELS, DAY, YEAR};
use egui::{pos2, vec2, Align, Mesh, Pos2, Rect, Stroke};
use std::f32::consts::TAU;

/// The places on the left.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Drawer {
    Powers,
    Life,
    Story,
    View,
    Camera,
    Rules,
}
/// Small windows over the sea. Only one is open at a time.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Over {
    Menu,
    Keys,
    Find,
    Until,
    Sky,
}
/// What the world runs toward, before it goes back to a speed for watching.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Until {
    /// Until the world is this old.
    Age(f64),
    /// Until something of this kind is written in the tree of life, after so many events.
    Event(u32, usize),
    /// Until the first cell with a nucleus.
    Nucleus(usize),
    /// An event of the sea itself, after this many events.
    Stir(usize),
    /// Until this many cells live.
    Cells(u32),
}
/// How something the player did can be taken back.
pub enum Undo {
    /// The ground before the last stroke of a brush.
    Land(Vec<u32>),
    Genes(Who, Genes),
}
/// What is open and typed on the sea screen.
#[derive(Default)]
pub struct Hud {
    pub drawer: Option<Drawer>,
    pub over: Option<Over>,
    /// The tab of the drawer for life, and its chosen species.
    pub life: usize,
    pub line: Option<usize>,
    pub group: Option<Group>,
    pub species: String,
    pub find: super::find::Find,
    pub until: Option<(Until, String, u32)>,
    pub undo: Option<Undo>,
    /// Whether the story shows more than its newest lines.
    pub old_news: bool,
    /// The place that was asked about with the right mouse button, and its water once that is known.
    /// When the sea was last clicked, to tell a double click.
    pub clicked: Option<Instant>,
    pub probe: Option<([f32; 2], Option<[i32; CHANNELS as usize]>)>,
}

/// The distance of all panels to the edge of the screen.
pub(super) const EDGE: f32 = 18.0;
/// How high the bar at the bottom and the one at the top are.
const DOCK: f32 = 118.0;
const TOP: f32 = 58.0;
/// Where the places on the left end, and how wide their panel is.
const RAIL: f32 = 88.0;
const WIDE: f32 = 420.0;

impl App {
    pub(super) fn watch(&mut self, k: &mut Kit) {
        self.gather_news();
        if self.live.is_none() {
            self.go(Page::Menu);
            return;
        }
        self.arrive();
        if self.menus.bare {
            self.brush(k);
            return;
        }
        self.fossils(k);
        self.buoys(k);
        self.around_cell(k);
        self.top(k);
        self.places(k);
        self.card(k);
        // An earlier moment shows its own sea in the same corner.
        if self.menus.moment.is_none() {
            self.small_map(k);
        }
        self.ticker(k);
        self.dock(k);
        self.trouble(k);
        self.spotlight(k);
        self.brush(k);
        self.legend(k);
        self.small_windows(k);
        if self.recap.is_some() {
            self.away(k);
        }
    }

    // ---- the top ----

    /// The world, its sky, the search and the menu.
    pub(super) fn top(&mut self, k: &mut Kit) {
        let live = self.live.as_ref().unwrap();
        let wide = k.size.x;
        let age = live.world.age();
        // The world and how many live in it.
        let name = live.folder.as_deref().map_or_else(|| tr("New world").to_string(), save::name);
        let (alive, kinds) = live.now.as_ref().map_or((0, [0; 4]), |n| (n.alive, n.kinds));
        let name = k.cut(&name, jost(20.0), 220.0);
        let count = cells(alive);
        let trend = trend(&live.history, alive).filter(|t| *t != 0);
        let more = trend.map_or(String::new(), |t| format!("{}{}{}", if t >= 0 { "+" } else { "\u{2212}" }, t.abs(), if german() { "\u{a0}%" } else { "%" }));
        let words = k.wide(&name, jost(20.0)).max(k.wide(&count, text(16.0)) + k.wide(&more, text(16.0)) + 8.0);
        let r = Rect::from_min_size(pos2(EDGE, EDGE - 2.0), vec2(words + 72.0 + 62.0, TOP));
        k.panel(r, TOP / 2.0);
        let a = k.press("numbers", r).on_hover_text(tr("How the world is doing, in numbers"));
        let look = Look { turn: 0.0, time: k.time, alpha: k.opacity(), life: if alive > 0 { 1.0 } else { 0.0 }, change: 1.0 };
        k.add(paint(&live.strip.sea, &live.strip.sea, pos2(r.left() + 32.0, r.center().y), 25.0, look));
        k.plain(pos2(r.left() + 64.0, r.center().y - 10.0), LEFT, &name, jost(20.0), BONE);
        let e = k.plain(pos2(r.left() + 64.0, r.center().y + 13.0), LEFT, &count, text(16.0), if alive > 0 { SOFT } else { TROUBLE }).right();
        k.plain(pos2(e + 8.0, r.center().y + 13.0), LEFT, more, text(16.0), if trend.unwrap_or(0) >= 0 { GOOD } else { TROUBLE });
        let most = kinds.iter().copied().max().unwrap_or(1).max(1) as f32;
        for (n, c) in kinds.into_iter().enumerate() {
            let x = r.right() - 52.0 + 10.0 * n as f32;
            let high = 4.0 + 26.0 * c as f32 / most;
            k.ui.painter().rect_filled(Rect::from_min_max(pos2(x, r.center().y + 15.0 - high), pos2(x + 7.0, r.center().y + 15.0)), 2.0, KINDS[n]);
        }
        let numbers = a.clicked();

        // The sky.
        let sky = crate::nature::sky(age, &live.world.weather);
        let (day, weather) = (date(age, live.world.weather.planet), fill("Water {}°, world is {} old", &[&crate::nature::degrees(&sky, &live.world.weather).round(), &clock(age)]));
        let span = k.wide(&day, text(18.0)).max(k.wide(&weather, text(16.0))) + 78.0;
        let r = Rect::from_center_size(pos2(wide / 2.0, EDGE - 2.0 + TOP / 2.0), vec2(span, TOP));
        k.panel(r, TOP / 2.0);
        let sky_open = k.press("sky", r).clicked();
        k.icon(if sky.night { icons::MOON } else { icons::SUN }, pos2(r.left() + 34.0, r.center().y), 30.0, if sky.night { BLUE } else { GOLD });
        k.plain(pos2(r.left() + 60.0, r.center().y - 10.0), LEFT, day, text(18.0), BONE);
        k.plain(pos2(r.left() + 60.0, r.center().y + 12.0), LEFT, weather, text(16.0), SOFT);

        // Search, language and menu.
        let y = EDGE - 2.0 + TOP / 2.0;
        let mut open = None;
        let menu = Rect::from_center_size(pos2(wide - EDGE - TOP / 2.0, y), vec2(TOP, TOP));
        let tongue = menu.translate(vec2(-TOP - 10.0, 0.0));
        let find = Rect::from_min_max(pos2(tongue.left() - 10.0 - 240.0, menu.top()), pos2(tongue.left() - 10.0, menu.bottom()));
        for r in [menu, tongue, find] {
            k.panel(r, TOP / 2.0);
        }
        if k.press("find", find).on_hover_text(tr("Species, powers, parts, genes and pages")).clicked() {
            open = Some(Over::Find);
        }
        k.icon(icons::FIND, pos2(find.left() + 32.0, y), 24.0, BONE);
        k.fitted(pos2(find.left() + 56.0, y), LEFT, tr("Find anything"), 18.0, 130.0, SOFT);
        k.dot(pos2(find.right() - 28.0, y), 12.0, pale(0.16));
        k.plain(pos2(find.right() - 28.0, y), MID, "/", bold(16.0), BONE);
        let speak = k.press("tongue", tongue).on_hover_text(if german() { "English" } else { "Deutsch" }).clicked();
        k.plain(tongue.center(), MID, if german() { "EN" } else { "DE" }, text(18.0), BONE);
        if k.press("menu", menu).on_hover_text(tr("Menu")).clicked() {
            open = Some(Over::Menu);
        }
        k.icon(icons::MENU, menu.center(), 26.0, BONE);
        if speak {
            self.speak(!german());
        }
        if sky_open {
            open = Some(Over::Sky);
        }
        if let Some(o) = open {
            self.toggle_over(o);
        }
        if numbers {
            if self.page != Page::World {
                self.go(Page::World);
            }
            let same = self.menus.hud.drawer == Some(Drawer::Life) && self.menus.hud.life == 2 && self.page == Page::World;
            self.menus.hud.drawer = (!same).then_some(Drawer::Life);
            self.menus.hud.life = 2;
        }
    }

    pub(super) fn toggle_over(&mut self, o: Over) {
        self.menus.wheel = None;
        self.menus.hud.over = (self.menus.hud.over != Some(o)).then_some(o);
        if o == Over::Find {
            self.menus.hud.find = Default::default();
        }
    }

    // ---- the places on the left ----

    fn places(&mut self, k: &mut Kit) {
        let top = EDGE + TOP + 14.0;
        let list: [(&str, Option<Drawer>, Icon, &str); 7] = [
            ("powers", Some(Drawer::Powers), icons::POWERS, tr("Powers")),
            ("book", None, icons::BOOK, tr("Book")),
            ("life", Some(Drawer::Life), icons::LIFE, tr("Life")),
            ("story", Some(Drawer::Story), icons::CLOCK, tr("Story")),
            ("view", Some(Drawer::View), icons::EYE, tr("View")),
            ("camera", Some(Drawer::Camera), icons::CAMERA, tr("Camera")),
            ("rules", Some(Drawer::Rules), icons::SEA, tr("World")),
        ];
        const EACH: f32 = 76.0;
        let r = Rect::from_min_size(pos2(EDGE, top), vec2(RAIL, EACH * list.len() as f32 + 16.0));
        k.panel(r, 25.0);
        let new = self.live.as_ref().map_or(0, |l| crate::paper::newest(l.world.age()) + 1) > self.menus.read;
        for (n, (id, drawer, icon, name)) in list.into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(EDGE + 8.0, top + 8.0 + EACH * n as f32), vec2(RAIL - 16.0, EACH - 4.0));
            let on = drawer.is_some() && self.menus.hud.drawer == drawer;
            let (a, color) = k.row(("place", id), r, on);
            k.icon(icon, pos2(r.center().x, r.center().y - 11.0), 29.0, color);
            k.fitted(pos2(r.center().x, r.bottom() - 16.0), MID, name, 16.0, r.width() - 4.0, color);
            if id == "story" && new {
                k.dot(pos2(r.right() - 16.0, r.top() + 13.0), 5.0, GOLD);
            }
            if a.clicked() {
                match drawer {
                    Some(d) => self.open_drawer(d),
                    None => self.go(Page::Book),
                }
            }
        }
        let Some(d) = self.menus.hud.drawer else { return };
        // The panel is as high as what stands in it, up to the bar at the bottom.
        let most = k.size.y - DOCK - EDGE - 16.0 - top;
        let high = match d {
            Drawer::Powers => 920.0,
            Drawer::Life | Drawer::Story | Drawer::Rules => most,
            Drawer::View => 900.0,
            Drawer::Camera => 660.0,
        };
        let r = Rect::from_min_size(pos2(EDGE + RAIL + 12.0, top), vec2(WIDE, high.min(most)));
        k.panel(r, 25.0);
        let name = match d {
            Drawer::Powers => tr("Powers"),
            Drawer::Life => tr("Life"),
            Drawer::Story => tr("Story"),
            Drawer::View => tr("View"),
            Drawer::Camera => tr("Camera"),
            Drawer::Rules => tr("World settings"),
        };
        k.plain(pos2(r.left() + 22.0, r.top() + 38.0), LEFT, name, jost(26.0), BONE);
        if k.small("close drawer", pos2(r.right() - 38.0, r.top() + 38.0), 20.0, icons::CLOSE, false, "").clicked() {
            self.menus.hud.drawer = None;
        }
        let area = Rect::from_min_max(pos2(r.left() + 20.0, r.top() + 72.0), pos2(r.right() - 8.0, r.bottom() - 14.0));
        match d {
            Drawer::Powers => self.power_drawer(k, area),
            Drawer::Life => self.life_drawer(k, area),
            Drawer::Story => self.story_drawer(k, area),
            Drawer::View => self.view_drawer(k, area),
            Drawer::Camera => self.camera_drawer(k, area),
            Drawer::Rules => self.rule_drawer(k, area),
        }
    }
    pub(super) fn open_drawer(&mut self, d: Drawer) {
        self.menus.hud.over = None;
        self.menus.wheel = None;
        self.menus.hud.drawer = (self.menus.hud.drawer != Some(d)).then_some(d);
    }

    fn power_drawer(&mut self, k: &mut Kit, area: Rect) {
        let mut pick = None;
        let mut bank = false;
        let mut call = None;
        let hand = self.menus.brush.as_ref().map(|b| b.hand.clone());
        k.scroll("powers", area, |k, r| {
            let mut y = r.top() + 8.0;
            let each = (r.width() - 4.0 * 7.0) / 5.0;
            let spot = |n: usize, y: f32| Rect::from_min_size(pos2(r.left() + (each + 7.0) * (n % 5) as f32, y + 68.0 * (n / 5) as f32), vec2(each, 61.0));
            k.head(pos2(r.left() + 2.0, y), tr("Cells"));
            y += 18.0;
            for (n, (h, icon, name, about)) in powers::deeds().into_iter().enumerate() {
                if k.tile(("power", n), spot(n, y), icon, name, hand.as_ref() == Some(&h), None).on_hover_text(about).clicked() {
                    pick = Some(h);
                }
            }
            let placing = matches!(hand, Some(Hand::Place(_) | Hand::Copy(_)));
            bank = k.tile("power bank", spot(6, y), icons::GENES, tr("Gene bank"), placing, None).on_hover_text(tr("Choose genes, then click in the water to put new cells there.")).clicked();
            y += 68.0 + 61.0;
            y += 22.0;
            k.head(pos2(r.left() + 2.0, y), tr("Events"));
            y += 18.0;
            for (n, c) in nature::CALLS.into_iter().enumerate() {
                let (name, about) = (nature::call_words(c).0, nature::call_about(c));
                if k.tile(("call", n), spot(n, y), nature::call_icon(c), name, hand == Some(Hand::Call(c)), Some(nature::deed_color(c))).on_hover_text(about).clicked() {
                    call = Some(c);
                }
            }
            y += 68.0 * nature::CALLS.len().div_ceil(5) as f32 - 7.0;
            for (name, shapes) in SHAPES {
                y += 22.0;
                k.head(pos2(r.left() + 2.0, y), tr(name));
                y += 18.0;
                for (n, s) in shapes.iter().enumerate() {
                    let on = hand == Some(Hand::Sea(*s));
                    if k.tile(("sea power", name, n), spot(n, y), shape_icon(*s), tr(s.words().0), on, Some(shape_color(*s))).on_hover_text(tr(s.words().1)).clicked() {
                        pick = Some(Hand::Sea(*s));
                    }
                }
                y += 68.0 * shapes.len().div_ceil(5) as f32 - 7.0;
            }
            y
        });
        if let Some(c) = call {
            self.pick_call(c);
        }
        if bank {
            self.go(Page::Bank);
        }
        if let Some(h) = pick {
            self.hold_brush(h);
        }
    }
    /// Takes a brush into the hand, or puts it away if it is there already.
    pub(super) fn hold_brush(&mut self, h: Hand) {
        let had = self.menus.brush.take();
        if had.as_ref().is_some_and(|b| b.hand == h) {
            return;
        }
        let radius = had.map(|b| b.radius);
        let mut b = Brush::new(h);
        b.radius = radius.unwrap_or(b.radius);
        self.menus.brush = Some(b);
        if self.page != Page::World {
            self.go(Page::World);
        }
    }

    /// The living species, their ways of life, and the numbers of the world.
    fn life_drawer(&mut self, k: &mut Kit, area: Rect) {
        let names = [tr("Species"), tr("Ways of life"), tr("Numbers")];
        let now = self.menus.hud.life;
        let (new, low) = k.choices("life tabs", area.min, area.width() - 12.0, &names, Some(now));
        if let Some(n) = new {
            (self.menus.hud.life, self.menus.hud.line, self.menus.hud.group) = (n, None, None);
        }
        let area = Rect::from_min_max(pos2(area.left(), low + 12.0), area.max);
        match self.menus.hud.life {
            0 => match self.menus.hud.line.filter(|n| self.live.as_ref().is_some_and(|l| *n < l.world.tree.lines.len())) {
                Some(n) => self.one_line(k, area, n),
                None => self.all_lines(k, area),
            },
            1 => self.ways_of_life(k, area),
            _ => self.counters(k, area),
        }
    }

    fn all_lines(&mut self, k: &mut Kit, area: Rect) {
        let field = Rect::from_min_size(area.min, vec2(area.width() - 12.0, 42.0));
        let mut typed = std::mem::take(&mut self.menus.hud.species);
        k.field("find species", field, &mut typed, tr("Find a species"), 18.0, false);
        let want = typed.to_lowercase();
        self.menus.hud.species = typed;
        let mut y = field.bottom() + 8.0;
        if let Some(g) = self.menus.hud.group {
            if k.button("no group", Rect::from_min_size(pos2(area.left(), y), vec2(k.need(true, tr(g.name())), 36.0)), Some(icons::CLOSE), tr(g.name()), false).clicked() {
                self.menus.hud.group = None;
            }
            y += 44.0;
        }
        let live = self.live.as_ref().unwrap();
        let (tree, tale) = (&live.world.tree, &live.world.tale);
        let group = self.menus.hud.group;
        let mut list: Vec<(usize, Group)> = (0..tree.lines.len()).filter(|n| tree.lines[*n].now > 0).map(|n| (n, tale.group(tree, n))).filter(|(n, g)| group.is_none_or(|w| w == *g) && (tree.lines[*n].name().to_lowercase().contains(&want) || tr(g.name()).to_lowercase().contains(&want))).collect();
        list.sort_by_key(|(n, _)| std::cmp::Reverse(tree.lines[*n].now));
        let most = list.first().map_or(1, |(n, _)| tree.lines[*n].now).max(1) as f32;
        let gallery = &mut self.menus.library.gallery;
        let mut chosen = None;
        k.scroll("species list", Rect::from_min_max(pos2(area.left(), y), area.max), |k, r| {
            const ROW: f32 = 60.0;
            let clip = k.ui.clip_rect();
            for (i, (n, g)) in list.iter().enumerate() {
                let r = Rect::from_min_size(pos2(r.left(), r.top() + ROW * i as f32), vec2(r.width(), ROW - 2.0));
                if !clip.intersects(r) {
                    continue;
                }
                let l = &tree.lines[*n];
                let color = KINDS[l.genes.kind as usize % 4];
                let (a, _) = k.row(("line", *n), r, false);
                gallery.show(k, &l.genes, pos2(r.left() + 32.0, r.center().y), 25.0, color);
                let name = k.cut(l.name(), italic(19.0), r.width() - 190.0);
                k.plain(pos2(r.left() + 68.0, r.center().y - 10.0), LEFT, name, italic(19.0), BONE);
                k.plain(pos2(r.left() + 68.0, r.center().y + 13.0), LEFT, tr(g.name()), text(16.0), SOFT);
                k.plain(pos2(r.right() - 12.0, r.center().y - 9.0), RIGHT, thousands(l.now), text(18.0), BONE);
                k.meter(Rect::from_min_size(pos2(r.right() - 92.0, r.center().y + 10.0), vec2(80.0, 5.0)), (l.now as f32 / most).sqrt(), color);
                if a.clicked() {
                    chosen = Some(*n);
                }
            }
            if list.is_empty() {
                k.lines(r.min + vec2(4.0, 8.0), r.width() - 8.0, tr("Nobody fits"), text(18.0), SOFT, Align::Min);
            }
            r.top() + ROW * list.len() as f32
        });
        if chosen.is_some() {
            self.menus.hud.line = chosen;
        }
    }

    /// One species, with what can be done about it from here.
    fn one_line(&mut self, k: &mut Kit, area: Rect, n: usize) {
        if k.button("all species", Rect::from_min_size(area.min, vec2(k.need(true, tr("All species")), 38.0)), Some(icons::BACK), tr("All species"), false).clicked() {
            self.menus.hud.line = None;
        }
        let live = self.live.as_ref().unwrap();
        let (tree, tale) = (&live.world.tree, &live.world.tale);
        let l = &tree.lines[n];
        let color = KINDS[l.genes.kind as usize % 4];
        let group = tale.group(tree, n);
        let at = pos2(area.left() + 70.0, area.top() + 122.0);
        self.menus.library.gallery.show(k, &l.genes, at, 66.0, color);
        let x = at.x + 84.0;
        let name = k.cut(l.name(), italic(24.0), area.right() - x - 12.0);
        k.plain(pos2(x, at.y - 34.0), LEFT, name, italic(24.0), BONE);
        k.plain(pos2(x, at.y - 6.0), LEFT, tr(group.name()), text(18.0), color);
        k.plain(pos2(x, at.y + 18.0), LEFT, if l.now > 0 { cells(l.now) } else { fill("died out at {}", &[&clock(l.ended.max(0.0))]) }, text(18.0), SOFT);
        let g = &l.genes;
        let folk = tale.folks.get(n).cloned().unwrap_or_default();
        let half = (area.width() - 12.0 - 8.0) / 2.0;
        let buttons = [("line go", icons::FOLLOW, tr("Go to one")), ("line light", icons::SUN, tr("Show all in the sea")), ("line place", icons::PLACE, tr("Place more")), ("line page", icons::BOOK, tr("Its page in the book")), ("line film", icons::STRIP, tr("Evolution film")), ("line tree", icons::TREE, tr("Family tree"))];
        let (mut pressed, mut other) = ("", None);
        k.scroll(("one line", n), Rect::from_min_max(pos2(area.left(), at.y + 78.0), area.max), |k, r| {
            let about = match tree.real_parent(n) {
                Some(p) => fill("Came from {} at {}", &[&tree.lines[p].name(), &clock(l.born)]),
                None => tr("One of the first").to_string(),
            };
            let mut y = k.lines(pos2(r.left() + 4.0, r.top() + 2.0), r.width() - 20.0, about, text(18.0), SOFT, Align::Min).bottom() + 14.0;
            // How it is built, as shares of what the most extreme cells have.
            let points = crate::body::points(g);
            for (name, v) in [(tr("Size"), (g.size / 1150.0).sqrt()), (tr("Speed"), points[0] / 100.0), (tr("Energy need"), points[1] / 100.0), (tr("Bite"), points[2] / 100.0), (tr("Protection"), points[3] / 100.0), (tr("Finding food"), points[4] / 100.0)] {
                k.plain(pos2(r.left() + 4.0, y + 8.0), LEFT, name, text(18.0), BONE);
                k.meter(Rect::from_min_size(pos2(r.left() + 150.0, y + 5.0), vec2(area.width() - 170.0, 7.0)), v, color);
                y += 28.0;
            }
            y += 10.0;
            for (i, (id, icon, t)) in buttons.into_iter().enumerate() {
                if l.now == 0 && i < 2 {
                    continue;
                }
                let r = Rect::from_min_size(pos2(r.left() + (half + 8.0) * (i % 2) as f32, y + 50.0 * (i / 2) as f32), vec2(half, 43.0));
                if k.button(id, r, Some(icon), t, false).clicked() {
                    pressed = id;
                }
            }
            let mut spot = super::facts::Spot { x: r.left() + 4.0, wide: area.width() - 24.0, y: y + 158.0 };
            spot.numbers(k, &folk, l.now, g.kind as usize % 4);
            if let Some(t) = tree.real_parent(n).filter(|_| l.now > 0).and_then(|p| super::evolve::edge(tale, &tree.lines[p].genes, g)) {
                spot.title(k, tr("Why it spreads"));
                spot.y = k.lines(pos2(spot.x, spot.y - 12.0), spot.wide, t, text(17.0), SOFT, Align::Min).bottom() + 8.0;
            }
            spot.sums(k, &folk, l.peak);
            spot.diet(k, tr("What it lives from"), &folk.diet);
            other = spot.meals(k, tree, tale, n, true);
            other = spot.meals(k, tree, tale, n, false).or(other);
            spot.deaths(k, &folk);
            if let Some(p) = tree.real_parent(n) {
                spot.changed(k, &tree.lines[p].genes, g);
            }
            spot.y + 10.0
        });
        let l = l.clone();
        if other.is_some() {
            self.menus.hud.line = other;
        }
        match pressed {
            "line go" => self.menus.library.going = Some(n),
            "line light" => self.show_in_world(crate::library::Search { only: Some(n), ..Default::default() }),
            "line place" => self.hold_brush(Hand::Place(crate::share::Kept { name: l.name().to_string(), genes: l.genes, brain: Vec::new(), file: None })),
            "line page" => self.open_species(n),
            "line film" => self.open_film(n),
            "line tree" => self.go(Page::Tree),
            _ => {}
        }
    }

    fn ways_of_life(&mut self, k: &mut Kit, area: Rect) {
        let live = self.live.as_ref().unwrap();
        let (tree, tale) = (&live.world.tree, &live.world.tale);
        let mut all: Vec<(Group, u32, usize, usize)> = Vec::new();
        for n in (0..tree.lines.len()).filter(|n| tree.lines[*n].now > 0) {
            let (g, l) = (tale.group(tree, n), &tree.lines[n]);
            match all.iter_mut().find(|a| a.0 == g) {
                Some(a) => (a.1, a.2) = (a.1 + l.now, a.2 + 1),
                None => all.push((g, l.now, 1, l.genes.kind as usize % 4)),
            }
        }
        all.sort_by_key(|a| std::cmp::Reverse(a.1));
        let total = all.iter().map(|a| a.1).sum::<u32>().max(1) as f32;
        let missing: Vec<Group> = Group::ALL.into_iter().filter(|g| !all.iter().any(|a| a.0 == *g) && *g != Group::Unknown).collect();
        let mut chosen = None;
        k.scroll("ways", area, |k, r| {
            let mut y = k.lines(r.min + vec2(4.0, 0.0), r.width() - 8.0, tr("What everyone lives from right now. Click one to see its species."), text(17.0), SOFT, Align::Min).bottom() + 10.0;
            for (g, count, species, kind) in &all {
                let t = k.ui.painter().layout(tr(g.about()).into(), text(16.0), SOFT, r.width() - 24.0);
                let r = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 64.0 + t.size().y));
                let (a, _) = k.row(("way", *g as usize), r, false);
                k.ui.painter().galley(pos2(r.left() + 12.0, y + 54.0), t, SOFT);
                k.plain(pos2(r.left() + 12.0, y + 17.0), LEFT, tr(g.name()), text(18.0), BONE);
                let many = if *species == 1 { tr("1 species").to_string() } else { fill("{} species", &[species]) };
                k.plain(pos2(r.right() - 12.0, y + 17.0), RIGHT, format!("{}, {many}", thousands(*count)), text(16.0), SOFT);
                k.meter(Rect::from_min_max(pos2(r.left() + 12.0, y + 38.0), pos2(r.right() - 12.0, y + 46.0)), (*count as f32 / total).sqrt(), KINDS[*kind]);
                if a.clicked() {
                    chosen = Some(*g);
                }
                y = r.bottom() + 4.0;
            }
            let mut spot = super::facts::Spot { x: r.left() + 12.0, wide: r.width() - 24.0, y };
            spot.all_food(k, tree, tale);
            spot.food_chain(k, tree, tale);
            if !missing.is_empty() {
                spot.title(k, tr("Nobody lives like this now"));
                for g in &missing {
                    k.plain(pos2(spot.x, spot.y), LEFT, tr(g.name()), text(18.0), BONE);
                    if let Some(t) = tale.firsts.get(*g as usize).copied().flatten() {
                        k.plain(pos2(spot.x + spot.wide, spot.y), RIGHT, fill("first seen at {}", &[&clock(t)]), text(16.0), SOFT);
                    }
                    spot.y += 24.0;
                    spot.words(k, tr(g.about()));
                }
            }
            spot.y
        });
        if chosen.is_some() {
            (self.menus.hud.group, self.menus.hud.life) = (chosen, 0);
        }
    }

    /// Whether the world is well, as lines through its history and what its counters say.
    fn counters(&mut self, k: &mut Kit, area: Rect) {
        let live = self.live.as_ref().unwrap();
        let Some(s) = &live.now else { return };
        let first = live.first.as_ref().unwrap_or(s);
        let same = s.matter() == first.matter();
        let cysts = s.cysts_by_kind(&live.world.tree);
        let tiles = self.tiles();
        let (mut bring, mut open) = (false, None);
        k.scroll("numbers", area, |k, r| {
            let mut y = r.top();
            // The first thing that is wrong, if there is something.
            let warn = if s.alive == 0 {
                Some(tr("All life has died. The water lives on."))
            } else if s.kinds[0] + s.kinds[3] == 0 {
                Some(tr("Nobody makes food any more. The others will starve."))
            } else if s.kinds[1] > 0 && s.kinds[1] < 40 && s.alive > 2000 {
                Some(tr("Grazers are getting rare"))
            } else if s.kinds[2] > 0 && s.kinds[2] < 25 && s.alive > 2000 {
                Some(tr("Hunters are getting rare"))
            } else {
                None
            };
            if let Some(t) = warn {
                let b = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 48.0));
                k.ui.painter().rect_filled(b, 15.0, faint(TROUBLE, 0.16));
                k.icon(icons::WARN, pos2(b.left() + 26.0, b.center().y), 24.0, TROUBLE);
                k.fitted(pos2(b.left() + 50.0, b.center().y), LEFT, t, 18.0, b.width() - 60.0, BONE);
                y += 60.0;
            }
            if s.alive == 0 {
                bring = k.button("bring back", Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 44.0)), Some(icons::PLACE), tr("Bring life back"), true).clicked();
                y += 58.0;
            }
            let part = live.history.len().saturating_sub(160);
            for n in 0..4 {
                let values: Vec<f32> = live.history[part..].iter().map(|h| h[n + 1] as f32).collect();
                k.dot(pos2(r.left() + 10.0, y + 20.0), 6.0, KINDS[n]);
                k.plain(pos2(r.left() + 26.0, y + 11.0), LEFT, kind_name(n), text(18.0), BONE);
                if cysts[n] > 0 {
                    k.plain(pos2(r.left() + 26.0, y + 32.0), LEFT, fill("{} in cysts", &[&thousands(cysts[n])]), text(15.5), SOFT);
                }
                let g = Rect::from_min_size(pos2(r.left() + 150.0, y + 4.0), vec2(94.0, 32.0));
                k.plate(g.expand(3.0), 6.0);
                k.graph(g, &values, KINDS[n]);
                k.plain(pos2(r.right() - 6.0, y + 11.0), RIGHT, thousands(s.kinds[n]), bold(18.0), BONE);
                let share = s.weight[n] as f32 * 100.0 / s.weight.iter().map(|w| *w as f32).sum::<f32>().max(1.0);
                k.plain(pos2(r.right() - 6.0, y + 32.0), RIGHT, fill("{}% by weight", &[&if share > 0.0 && share < 1.0 { "<1".into() } else { format!("{share:.0}") }]), text(15.5), SOFT);
                let a = k.press(("kind", n), Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 44.0))).on_hover_text(tr("How many there are, and their part of all living weight. Simple cells are tiny, so there can be many that weigh little"));
                if a.clicked() {
                    open = Some(Some(["Plants", "Grazers", "Hunters", "Simple cells"][n]));
                }
                y += 52.0;
            }
            y += 8.0;
            // The numbers of the last while. Each opens its chart.
            let half = (r.width() - 8.0) / 2.0;
            for (n, (name, chart, v, points)) in tiles.iter().enumerate() {
                let b = Rect::from_min_size(pos2(r.left() + (half + 8.0) * (n % 2) as f32, y + 88.0 * (n / 2) as f32), vec2(half, 80.0));
                let (a, color) = k.row(("number", *name), b, false);
                k.plate(b, 15.0);
                k.fitted(pos2(b.left() + 13.0, b.top() + 19.0), LEFT, tr(name), 16.0, half - 26.0, SOFT);
                k.plain(pos2(b.left() + 13.0, b.bottom() - 25.0), LEFT, v, bold(22.0), color);
                if half > 150.0 {
                    k.graph(Rect::from_min_max(pos2(b.right() - 78.0, b.bottom() - 40.0), pos2(b.right() - 13.0, b.bottom() - 14.0)), points, BLUE);
                }
                if a.clicked() {
                    open = Some(Some(*chart));
                }
            }
            y += 88.0 * tiles.len().div_ceil(2) as f32 + 4.0;
            if k.button("statistics", Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 44.0)), Some(icons::CLOCK), tr("All statistics"), false).clicked() {
                open = Some(None);
            }
            let mut spot = super::facts::Spot { x: r.left() + 4.0, wide: r.width() - 12.0, y: y + 50.0 };
            spot.all_deaths(k, &live.world.tale);
            if let Some(m) = live.world.tale.mean {
                spot.title(k, tr("The average cell"));
                for n in [0, 1, 2, 3, 4, 7] {
                    spot.row(k, tr(crate::ledger::TRAITS[n].0), super::annals::trait_value(n, m[n]));
                }
            }
            spot.title(k, tr("Since the beginning"));
            let fates = &live.world.tale.fates;
            let many = |v: u64| thousands(v.min(u32::MAX as u64) as u32);
            spot.row(k, tr("Born"), many(fates[crate::tale::BORN]));
            spot.row(k, tr("Died"), many(fates.iter().enumerate().filter(|f| crate::tale::deadly(f.0)).map(|f| f.1).sum()));
            spot.row(k, tr("Genes swapped by partners"), thousands(s.mated));
            spot.row(k, tr("Guests that moved in for good"), thousands(s.joined));
            spot.row(k, tr("Parasites inside others now"), thousands(s.lodgers));
            spot.title(k, tr("The sea right now"));
            let n = s.sea.patches.max(1) as f32;
            let part = |v: u32| super::cell::fine_percent(v as f32 / n);
            spot.row(k, tr("Water with hardly any oxygen"), part(s.sea.airless));
            spot.row(k, tr("Water so sour that it harms"), part(s.sea.sour));
            spot.row(k, tr("Warmth at the surface"), format!("{}\u{b0}", crate::lang::tenths(s.sea.top_heat as f32 / s.sea.top.max(1) as f32 / 100.0)));
            y = spot.y + 14.0;
            let (t, c) = if same { (tr("Matter: every atom accounted for"), SOFT) } else { (tr("Matter: the count has changed"), TROUBLE) };
            k.lines(pos2(r.left() + 4.0, y), r.width() - 8.0, t, text(16.0), c, Align::Min).bottom() + 6.0
        });
        if let Some(chart) = open {
            self.open_chart(chart);
        }
        if bring {
            self.go(Page::Bank);
        }
    }

    /// What happened, the newest first, and where it is written down.
    fn story_drawer(&mut self, k: &mut Kit, area: Rect) {
        let half = (area.width() - 12.0 - 8.0) / 2.0;
        let new = self.live.as_ref().map_or(0, |l| crate::paper::newest(l.world.age()) + 1) > self.menus.read;
        for (n, (id, icon, t)) in [("story paper", icons::PAPER, tr("Newspaper")), ("story past", icons::HISTORY, tr("Go back in time")), ("story finds", icons::PET, tr("Discoveries")), ("story bets", icons::DICE, tr("Predictions"))].into_iter().enumerate() {
            let r = Rect::from_min_size(area.min + vec2((half + 8.0) * (n % 2) as f32, 50.0 * (n / 2) as f32), vec2(half, 43.0));
            let a = k.button(id, r, Some(icon), t, false);
            if n == 0 && new {
                k.dot(pos2(r.right() - 14.0, r.top() + 10.0), 5.0, GOLD);
            }
            if a.clicked() {
                match n {
                    0 => self.open_paper(),
                    1 => self.go(Page::Past),
                    _ => {
                        self.menus.book.tab = if n == 2 { super::book::Tab::Finds } else { super::book::Tab::Bets };
                        self.go(Page::Book);
                    }
                }
            }
        }
        let weather = self.weather_words();
        let coming = self.almanac();
        let world = &self.live.as_ref().unwrap().world;
        let (tree, tale) = (&world.tree, &world.tale);
        let some = if self.menus.hud.old_news { 80 } else { 9 };
        let list: Vec<&tree::Event> = tree.events.iter().rev().take(some).collect();
        let (mut chosen, mut spot) = (None, None);
        let (mut more, mut open) = (false, None);
        k.scroll("events", Rect::from_min_max(pos2(area.left(), area.top() + 112.0), area.max), |k, r| {
            let mut y = r.top();
            if let Some(t) = &weather {
                k.head(pos2(r.left() + 4.0, y + 8.0), tr("Right now"));
                y = k.lines(pos2(r.left() + 4.0, y + 20.0), r.width() - 8.0, t, text(18.0), BONE, Align::Min).bottom() + 18.0;
            }
            k.head(pos2(r.left() + 4.0, y + 8.0), tr("What happened"));
            y += 22.0;
            for (n, e) in list.iter().enumerate() {
                let line = e.line().and_then(|n| tree.lines.get(n));
                let color = match e.what {
                    w if e.nature() => super::nature::deed_color(w),
                    tree::LIFE_GONE => TROUBLE,
                    tree::JOINED => GOLD,
                    _ => line.map_or(BONE, |l| KINDS[l.genes.kind as usize % 4]),
                };
                let g = k.ui.painter().layout(tell(tree, e), text(17.0), BONE, r.width() - 40.0);
                let r = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), g.size().y + 14.0));
                let (a, _) = k.row(("event", n), r, false);
                if e.what == tree::SPECIES_GONE { k.ring(pos2(r.left() + 14.0, y + 17.0), 5.0, 2.0, color) } else { k.dot(pos2(r.left() + 14.0, y + 17.0), 5.5, color) }
                k.ui.painter().galley(pos2(r.left() + 30.0, y + 7.0), g, BONE);
                if a.clicked() && e.local() {
                    spot = e.at();
                }
                if a.clicked() && line.is_some() && e.what != tree::JOINED && e.what != tree::LIFE_GONE {
                    chosen = Some(e.species as usize);
                }
                y = r.bottom() + 2.0;
            }
            if list.is_empty() {
                y = k.lines(pos2(r.left() + 4.0, y), r.width() - 8.0, tr("Nothing has happened yet. Let time run for a while."), text(18.0), SOFT, Align::Min).bottom();
                y += 8.0;
            }
            if list.len() == 9 && tree.events.len() > 9 {
                more = k.button("old news", Rect::from_min_size(pos2(r.left(), y + 6.0), vec2(r.width(), 40.0)), None, tr("Show older news"), false).clicked();
                y += 50.0;
            }
            let mut at = super::facts::Spot { x: r.left() + 4.0, wide: r.width() - 12.0, y: y + 4.0 };
            if !coming.is_empty() {
                at.title(k, tr("What is to come"));
                for (what, when) in &coming {
                    at.row(k, what, when.clone());
                }
            }
            // The newest inventions, and a few that are still missing.
            at.title(k, tr("Discoveries"));
            k.meter(Rect::from_min_size(pos2(at.x, at.y - 4.0), vec2(at.wide * 0.7, 8.0)), tale.finds.len() as f32 / FINDS as f32, GOLD);
            k.plain(pos2(at.x + at.wide, at.y), RIGHT, fill("{} of {}", &[&tale.finds.len(), &FINDS]), bold(17.0), BONE);
            at.y += 26.0;
            for f in tale.finds.iter().rev().take(4) {
                at.row(k, super::annals::discovery(f.what).0, clock(f.age));
            }
            let missing: Vec<usize> = (0..FINDS).filter(|n| !tale.finds.iter().any(|f| f.what == *n)).take(3).collect();
            if !missing.is_empty() {
                at.y += 8.0;
                k.head(pos2(at.x, at.y), tr("Still to be invented"));
                at.y += 26.0;
                for n in missing {
                    let (name, about) = super::annals::discovery(n);
                    k.plain(pos2(at.x, at.y), LEFT, name, text(18.0), faint(BONE, 0.75));
                    at.y += 24.0;
                    at.words(k, about);
                }
            }
            if tale.records.iter().flatten().next().is_some() {
                at.title(k, tr("Records of this world"));
                for (n, r) in tale.records.iter().enumerate().filter_map(|r| Some((r.0, r.1.as_ref()?))) {
                    if k.press(("story record", n), Rect::from_min_size(pos2(at.x, at.y - 13.0), vec2(at.wide, 27.0))).clicked() {
                        open = Some(n);
                    }
                    at.row(k, super::annals::record_name(n), super::annals::record_value(n, r.value));
                }
            }
            if let Some(b) = &tale.bet {
                at.title(k, tr("Your prediction"));
                let name = tree.lines.get(b.line as usize).map_or("?", |l| l.name());
                at.words(k, fill("You chose {}. Generation {} of {}.", &[&name, &thousands((tale.passed() as u32).min(b.goal)), &thousands(b.goal)]));
            }
            at.y
        });
        if more {
            self.menus.hud.old_news = true;
        }
        if let Some(n) = open {
            (self.menus.book.tab, self.menus.book.record) = (super::book::Tab::Records, n);
            self.go(Page::Book);
        }
        if let Some(p) = spot {
            self.go_to(p);
        }
        if let Some(n) = chosen {
            (self.menus.hud.drawer, self.menus.hud.life, self.menus.hud.line) = (Some(Drawer::Life), 0, Some(n));
        }
    }

    fn view_drawer(&mut self, k: &mut Kit, area: Rect) {
        let mut act = None;
        let (map, lens, clear) = (self.menus.map, self.menus.lens, self.menus.clear);
        let written = self.menus.telling != story::Telling::Off;
        let some = self.live.as_ref().is_some_and(|l| l.selected.is_some());
        k.scroll("view", area, |k, r| {
            let mut y = r.top() + 8.0;
            k.head(pos2(r.left() + 2.0, y), tr("Heat maps"));
            let mut low = y + 14.0;
            for (g, (name, maps)) in MAP_GROUPS.iter().enumerate() {
                k.plain(pos2(r.left() + 2.0, low + 12.0), LEFT, tr(name), text(15.0), BONE);
                let names: Vec<&str> = maps.iter().map(|m| tr(MAPS[*m])).collect();
                let (new, end) = k.choices(["map a", "map b", "map c", "map d"][g], pos2(r.left(), low + 26.0), r.width(), &names, maps.iter().position(|m| *m == map));
                if let Some(n) = new {
                    // A second click takes it away again.
                    act = Some((0, if maps[n] == map { 0 } else { maps[n] }));
                }
                low = end + 8.0;
            }
            y = low + 22.0;
            k.head(pos2(r.left() + 2.0, y), tr("Microscope"));
            let names: Vec<&str> = camera::LENSES.iter().map(|l| camera::lens_name(*l)).collect();
            let (new, low) = k.choices("lens", pos2(r.left(), y + 14.0), r.width(), &names, camera::LENSES.iter().position(|l| *l == lens));
            if let Some(n) = new {
                act = Some((1, n));
            }
            y = low + 18.0;
            let line = |y: f32| Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 44.0));
            if k.switch("food", line(y), tr("Visible food"), !clear).clicked() {
                act = Some((2, 0));
            }
            if k.switch("telling", line(y + 46.0), tr("Narrator"), written).clicked() {
                act = Some((3, 0));
            }
            y += 98.0;
            let half = (r.width() - 8.0) / 2.0;
            if k.button("see as", Rect::from_min_size(pos2(r.left(), y), vec2(half, 44.0)), Some(icons::EYE), tr("See as a cell"), false).on_hover_text(if some { tr("See the world only as this cell senses it, and watch how it decides") } else { tr("Click a cell first") }).clicked() {
                act = Some((4, 0));
            }
            if k.button("bare", Rect::from_min_size(pos2(r.left() + half + 8.0, y), vec2(half, 44.0)), Some(icons::HIDE), tr("Hide menus"), false).on_hover_text(tr("Press Tab to see the menus again")).clicked() {
                act = Some((5, 0));
            }
            y + 44.0
        });
        match act {
            Some((0, n)) => self.menus.map = n,
            Some((1, n)) => self.menus.lens = camera::LENSES[n],
            Some((2, _)) => {
                self.menus.clear = !clear;
                self.write_settings();
            }
            Some((3, _)) => {
                self.menus.telling = if written { story::Telling::Off } else { story::Telling::Written };
                self.write_settings();
            }
            Some((4, _)) if some => self.enter_senses(),
            Some((4, _)) => self.tell(tr("Click a cell first"), SOFT),
            Some(_) => self.hide_menus(),
            None => {}
        }
    }
    pub(super) fn hide_menus(&mut self) {
        self.menus.bare = true;
        self.tell(tr("Press Tab to see the menus again"), BONE);
    }
    /// Goes to the chosen cell and into its senses.
    pub(super) fn enter_senses(&mut self) {
        if self.live.as_ref().is_some_and(|l| l.selected.is_some()) {
            self.go(Page::Cell);
            self.menus.start_senses = true;
        }
    }

    // ---- the chosen cell ----

    /// Where the chosen cell is on the screen, and how large.
    fn seen_cell(&self) -> Option<(Pos2, f32)> {
        let (live, g) = (self.live.as_ref()?, self.gfx.as_ref()?);
        live.selected.filter(|s| s.0 != u32::MAX)?;
        let c = &live.looked_at.as_ref().filter(|l| live.selected.is_some_and(|s| s.0 == l.slot))?.cell;
        let size = vec2(g.config.width as f32, g.config.height as f32) / g.point();
        let scale = self.zoom / g.point();
        let d = match self.hold.filter(|_| self.held().is_some()) {
            Some(h) => vec2(-h[0], -h[1]),
            None => {
                let wide = live.world.size[0];
                let x = c.pos[0] - self.center[0];
                vec2(x - wide * (x / wide).round(), c.pos[1] - self.center[1])
            }
        };
        Some((size.to_pos2() / 2.0 + d * scale, c.radius * scale))
    }

    /// The ring of buttons around the chosen cell.
    fn around_cell(&mut self, k: &mut Kit) {
        if self.menus.wheel.is_some() || self.menus.brush.is_some() || self.recap.is_some() || self.menus.documentary.is_some() {
            return;
        }
        let Some((at, r)) = self.seen_cell() else { return };
        if !k.whole().expand(40.0).contains(at) || r > k.size.y * 0.7 {
            return;
        }
        let far = r.clamp(20.0, 190.0) + 62.0;
        for n in 0..3 {
            let a = 0.3 * k.time + n as f32 * TAU / 3.0;
            k.arc(at, r.max(16.0) + 9.0, a, a + 1.4, 2.5, faint(BONE, 0.9));
        }
        let list: [(&str, Icon, &str, &str); 7] = [
            ("follow", icons::FOLLOW, tr("Follow"), tr("The camera stays with this cell")),
            ("feed", icons::GRAIN, tr("Feed"), tr("Puts sugar and scraps right in front of it")),
            ("heal", icons::CARE, tr("Heal"), tr("Full health and energy, without poison. Old cells become young again")),
            ("change", icons::GENES, tr("Change"), tr("Change its body, its skin and what it can do")),
            ("divide", icons::DIVIDE, tr("Divide"), tr("It divides right away, whether it is ready or not")),
            ("inside", icons::ORGANELLE, tr("Inside"), tr("Look into the cell and watch it work")),
            ("senses", icons::EYE, tr("Senses"), tr("See the world only as this cell senses it, and watch how it decides")),
        ];
        let mut pressed = "";
        let grown = k.ui.ctx().animate_bool_with_time(egui::Id::unique(("ring", self.live.as_ref().and_then(|l| l.selected).map_or(0, |s| s.0))), true, 0.25);
        for (n, (id, icon, t, about)) in list.into_iter().enumerate() {
            let p = at + way(-TAU / 4.0 + n as f32 * TAU / 7.0) * far * (0.6 + 0.4 * grown);
            if ring_button(k, ("ring", id), p, 33.0, icon, t, id == "follow" && self.follow).on_hover_text(about).clicked() {
                pressed = id;
            }
        }
        self.do_to_cell(pressed);
    }

    /// One of the things that can be done with the chosen cell, by name.
    pub(super) fn do_to_cell(&mut self, what: &str) {
        let Some(who) = self.who() else { return };
        match what {
            "follow" => self.toggle_follow(),
            "feed" => {
                let c = self.live.as_ref().unwrap().looked_at.as_ref().unwrap().cell;
                self.shape(Shape::Food, c.pos, c.radius * 2.5 + 1.5);
                self.tell(tr("Food is in the water around it"), BONE);
            }
            "heal" => {
                self.act(Act::Heal(Cells::One(who)));
                self.tell(tr("Healed"), BONE);
            }
            "divide" => self.act(Act::Breed(Cells::One(who))),
            "remove" => self.act(Act::Remove(Cells::One(who))),
            "copy" => {
                self.menus.brush = Some(Brush::new(Hand::Copy(who)));
                self.go(Page::World);
            }
            "keep" => self.keep_genes(),
            "mark" => self.mark_here(),
            "adopt" if self.is_pet() => self.open_pet(),
            "adopt" => self.adopt_here(),
            "inside" => {
                self.menus.tab = 0;
                self.go(Page::Cell);
            }
            "change" => {
                self.menus.tab = 3;
                self.go(Page::Cell);
            }
            "senses" => self.enter_senses(),
            _ => {}
        }
    }

    /// Who the chosen cell is, how it is, and what it does.
    fn card(&mut self, k: &mut Kit) {
        let Some(close) = self.live.as_ref().filter(|l| l.selected.is_some()).and_then(|l| l.looked_at.clone()) else { return };
        let live = self.live.as_ref().unwrap();
        let (c, g) = (&close.cell, &close.genes);
        let line = live.world.tree.lines.iter().position(|l| l.slot == c.species);
        let species = line.map_or("?", |n| live.world.tree.lines[n].name()).to_string();
        let pet = self.is_pet().then(|| super::cell::live_name(self.live.as_ref())).flatten();
        let (wide, high) = (318.0, 296.0);
        let r = Rect::from_min_size(pos2(k.size.x - EDGE - wide, EDGE + TOP + 14.0), vec2(wide, high));
        k.panel(r, 25.0);
        let color = KINDS[g.kind as usize % 4];
        let look = line.map_or(*g, |n| live.world.tree.lines[n].genes);
        self.menus.library.gallery.show(k, &look, pos2(r.left() + 47.0, r.top() + 48.0), 31.0, color);
        let x = r.left() + 90.0;
        let name = pet.clone().unwrap_or_else(|| species.clone());
        let font = if pet.is_some() { jost(23.0) } else { italic(22.0) };
        let title = Rect::from_min_size(pos2(x - 6.0, r.top() + 18.0), vec2(wide - 104.0, 58.0));
        let a = k.press("card species", title).on_hover_text(tr("Its species"));
        let name = k.cut(&name, font.clone(), wide - 110.0);
        k.plain(pos2(x, r.top() + 37.0), LEFT, name, font, BONE);
        let group = Group::of(&groups::remembered(c.food), g);
        k.fitted(pos2(x, r.top() + 63.0), LEFT, &if pet.is_some() { species } else { tr(group.name()).to_string() }, 16.0, wide - 110.0, if pet.is_some() { SOFT } else { color });
        let b = c.body().max(1) as f32;
        let doing = super::meals::doing(live, &close);
        k.fitted(pos2(r.left() + 20.0, r.top() + 98.0), LEFT, &doing, 18.0, wide - 40.0, BONE);
        k.fitted(pos2(r.left() + 20.0, r.top() + 120.0), LEFT, &super::sense::because(&close), 16.0, wide - 40.0, SOFT);
        for (n, (name, v, color)) in [(tr("Energy"), c.atp / b, GOLD), (tr("Health"), c.health, GOOD), (tr("Water"), c.volume / b / 1.4, BLUE)].into_iter().enumerate() {
            let y = r.top() + 149.0 + 26.0 * n as f32;
            k.plain(pos2(r.left() + 20.0, y), LEFT, name, text(17.0), BONE);
            k.meter(Rect::from_min_max(pos2(r.left() + 108.0, y - 4.0), pos2(r.right() - 20.0, y + 4.0)), v, color);
        }
        k.fitted(pos2(r.left() + 20.0, r.top() + 226.0), LEFT, &fill("Generation {}, {} old", &[&thousands(c.generation), &clock(c.age as f64)]), 16.0, wide - 40.0, SOFT);
        let mut pressed = "";
        let buttons = [("adopt", icons::PET, tr("Adopt it as your pet"), self.is_pet()), ("mark", icons::MARK, tr("Mark it, to find it again"), self.is_marked()), ("copy", icons::COPY, tr("Put copies of it into the water"), false), ("keep", icons::SAVE, tr("Keep its genes in the gene bank"), false), ("remove", icons::REMOVE, tr("Remove it"), false)];
        let gap = (wide - 40.0 - 40.0) / 5.0;
        for (n, (id, icon, about, on)) in buttons.into_iter().enumerate() {
            if k.small(("card", id), pos2(r.left() + 40.0 + gap * n as f32, r.bottom() - 34.0), 20.0, icon, on, about).clicked() {
                pressed = id;
            }
        }
        if k.small("card close", pos2(r.right() - 34.0, r.bottom() - 34.0), 20.0, icons::CLOSE, false, tr("Let go of this cell")).clicked() {
            let l = self.live.as_mut().unwrap();
            (l.selected, l.looked_at) = (None, None);
            self.follow = false;
        }
        if let (true, Some(n)) = (a.clicked(), line) {
            (self.menus.hud.drawer, self.menus.hud.life, self.menus.hud.line) = (Some(Drawer::Life), 0, Some(n));
        }
        self.do_to_cell(pressed);
    }

    // ---- the ring in open water ----

    /// A ring of things to do with the water at the mouse.
    pub(super) fn wheel(&mut self, k: &mut Kit) {
        let Some(at) = self.menus.wheel else { return };
        let list: [(&str, Icon, &str, Option<Color32>); 10] = [
            ("feed", icons::GRAIN, tr("Feed"), Some(shape_color(Shape::Food))),
            ("cells", icons::PLACE, tr("Cells"), None),
            ("warm", icons::HEAT, tr("Heat"), Some(shape_color(Shape::Warm))),
            ("cool", icons::COOL, tr("Cool"), Some(shape_color(Shape::Cold))),
            ("light", icons::SUN, tr("Light"), Some(GOLD)),
            ("oxygen", icons::OXYGEN, tr("Oxygen"), Some(shape_color(Shape::Oxygen))),
            ("clean", icons::CLEAN, tr("Clean"), Some(shape_color(Shape::Clean))),
            ("rock", icons::ROCK, tr("Rock"), Some(shape_color(Shape::Rock))),
            ("mark", icons::MARK, tr("Mark"), None),
            ("more", icons::MORE, tr("More"), None),
        ];
        const FAR: f32 = 142.0;
        let at = pos2(at.x.clamp(FAR + 50.0, k.size.x - FAR - 50.0), at.y.clamp(FAR + 50.0, k.size.y - FAR - 50.0));
        let outside = k.press("wheel", k.whole()).on_hover_cursor(egui::CursorIcon::Default);
        k.glow(at, vec2(330.0, 330.0), faint(INK, 0.75), Color32::TRANSPARENT);
        k.panel(Rect::from_center_size(at, vec2(156.0, 156.0)), 78.0);
        // What the water is like here.
        let water = self.menus.hud.probe.as_ref().and_then(|p| p.1);
        if let Some(w) = water {
            let much = |v: i32, some: i32, a_lot: i32| if v >= a_lot { tr("a lot") } else if v >= some { tr("some") } else { tr("hardly any") };
            let rows = [(tr("Warmth"), format!("{:.0}°", w[14] as f32 / 50.0)), (tr("Oxygen"), much(w[1], 150, 420).into()), (tr("Food"), much(w[3] + w[4], 12, 60).into()), (tr("Fertilizer"), much(w[2], 20, 90).into())];
            for (n, (name, v)) in rows.into_iter().enumerate() {
                k.fitted(at + vec2(0.0, -34.0 + 23.0 * n as f32), MID, &format!("{name}: {v}"), 16.0, 128.0, BONE);
            }
        } else {
            k.plain(at, MID, "…", jost(26.0), SOFT);
        }
        let mut pressed = "";
        for (n, (id, icon, t, tint)) in list.into_iter().enumerate() {
            let p = at + way(-TAU / 4.0 + n as f32 * TAU / 10.0) * FAR;
            let r = ring_button(k, ("water", id), p, 36.0, icon, t, false);
            if let Some(c) = tint {
                k.icon(icon, p - vec2(0.0, 9.0), 24.0, c);
            }
            if r.clicked() {
                pressed = id;
            }
        }
        let place = self.menus.hud.probe.as_ref().map(|p| p.0);
        if pressed.is_empty() {
            if outside.clicked() {
                self.menus.wheel = None;
            }
            return;
        }
        self.menus.wheel = None;
        let Some(place) = place else { return };
        let radius = 90.0 * self.gfx.as_ref().map_or(1.0, |g| g.point()) / self.zoom;
        let shape = match pressed {
            "feed" => Some(Shape::Food),
            "warm" => Some(Shape::Warm),
            "cool" => Some(Shape::Cold),
            "light" => Some(Shape::Light),
            "oxygen" => Some(Shape::Oxygen),
            "clean" => Some(Shape::Clean),
            "rock" => Some(Shape::Rock),
            _ => None,
        };
        if let Some(s) = shape {
            self.remember_land();
            // Light and shade take turns with every touch, the rest adds up.
            for _ in 0..if matches!(s, Shape::Light | Shape::Rock) { 1 } else { 3 } {
                self.shape(s, place, radius);
            }
            self.menus.ripples.push(powers::Ripple::new(place, 90.0));
            return;
        }
        match pressed {
            "cells" => self.go(Page::Bank),
            "mark" => self.mark_place(place, self.goal),
            _ => self.menus.hud.drawer = Some(Drawer::Powers),
        }
    }

    // ---- the lower right ----

    /// The whole world as a drop, steps to zoom, and the pet and marks beside it.
    fn small_map(&mut self, k: &mut Kit) {
        let (wide, high) = (212.0, 252.0);
        let r = Rect::from_min_size(pos2(k.size.x - EDGE - wide, k.size.y - EDGE - DOCK - 14.0 - high), vec2(wide, high));
        k.panel(r, 25.0);
        let live = self.live.as_ref().unwrap();
        let (at, half) = (pos2(r.center().x, r.top() + 100.0), 104.0);
        let size = live.world.size;
        let dead = live.now.as_ref().is_some_and(|n| n.alive == 0);
        let look = Look { turn: 0.0, time: k.time, alpha: k.opacity(), life: if dead { 0.0 } else { 1.0 }, change: 1.0 };
        k.add(paint(&live.strip.sea, &live.strip.sea, at, half, look));
        let g = self.gfx.as_ref().unwrap();
        let seen = [g.config.width as f32 / self.zoom / size[0] / 2.0, g.config.height as f32 / self.zoom / size[1] / 2.0];
        let (u, v) = (self.center[0] / size[0], self.center[1] / size[1]);
        if seen[0] < 0.42 {
            let (top, low) = ((v - seen[1]).clamp(0.0, 0.94), (v + seen[1]).clamp(0.06, 1.0));
            let n = 2 + (seen[0] * 60.0) as usize;
            let along = |i: usize| u - seen[0] + 2.0 * seen[0] * i as f32 / n as f32;
            let mut edge: Vec<Pos2> = (0..=n).map(|i| place(at, half, 0.0, along(i), top)).collect();
            edge.extend((0..=n).rev().map(|i| place(at, half, 0.0, along(i), low)));
            // Too small a place would be hard to find.
            if seen[0] < 0.012 {
                k.ring(place(at, half, 0.0, u, v), 6.0, 2.0, BONE);
            } else {
                k.add(egui::Shape::closed_line(edge, Stroke::new(2.0, BONE)));
            }
        }
        let a = k.press("corner", Rect::from_center_size(at, vec2(1.7, 1.7) * half)).on_hover_text(tr("Click to go there"));
        if let (true, Some(p)) = (a.is_pointer_button_down_on(), k.mouse()) {
            if let Some([u, v]) = place_under(at, half, 0.0, p) {
                self.center = [u * size[0], v * size[1]];
                // From far away there would be nothing to go to.
                let far = self.gfx.as_ref().unwrap().config.width as f32 / size[0];
                self.goal = self.goal.max(far * 4.0);
                self.follow = false;
            }
        }
        // Steps from the inside of a cell to the whole sea.
        let g = self.gfx.as_ref().unwrap();
        let fit = (g.config.width as f32 / size[0]).max(g.config.height as f32 / size[1]);
        let p = g.point();
        let steps = [(icons::ORGANELLE, tr("Inside a cell"), 0.0), (icons::ONE_CELL, tr("One cell"), 62.0 * p), (icons::GROUP, tr("A group"), 20.0 * p), (icons::AREA, tr("An area"), (fit * 20.0 * p).sqrt()), (icons::SEA, tr("The whole sea"), fit)];
        let now = (1..5).min_by(|a, b| (steps[*a].2 / self.goal).ln().abs().total_cmp(&(steps[*b].2 / self.goal).ln().abs())).unwrap();
        let mut to = None;
        for (n, (icon, name, zoom)) in steps.into_iter().enumerate() {
            let at = pos2(r.left() + 26.0 + 40.0 * n as f32, r.bottom() - 30.0);
            if k.small(("zoom", n), at, 18.0, icon, n == now, name).clicked() {
                to = Some((n, zoom));
            }
        }
        match to {
            Some((0, _)) if self.live.as_ref().is_some_and(|l| l.selected.is_some()) => self.do_to_cell("inside"),
            Some((0, _)) => self.tell(tr("Click a cell first"), SOFT),
            Some((n, zoom)) => {
                self.goal = zoom;
                if n > 2 {
                    self.follow = false;
                }
            }
            None => {}
        }
        self.marks(k, pos2(r.left() - 34.0, r.bottom() - 28.0));
        self.pet(k, pos2(r.left() - 34.0, r.bottom() - 28.0));
    }

    /// The newest event, with a way to go there.
    fn ticker(&mut self, k: &mut Kit) {
        // The drawer would hide it.
        let Some(n) = self.menus.news.last() else { return };
        let t = n.at.elapsed().as_secs_f32();
        let seen = (t / 0.4).min(1.0) * ((super::watch::NEWS - t) / 1.5).clamp(0.0, 1.0);
        let left = EDGE + if self.menus.hud.drawer.is_some() { RAIL + WIDE + 26.0 } else { 0.0 };
        let r = k.wide(&n.species, italic(18.0)) + k.wide(&n.text, text(18.0)) + if n.species.is_empty() { 0.0 } else { 6.0 };
        let can = n.line.is_some() || n.place.is_some();
        let go = if can { k.wide(tr("Go there"), text(16.0)) + 26.0 } else { 0.0 };
        let r = Rect::from_min_size(pos2(left, k.size.y - EDGE - DOCK - 14.0 - 44.0), vec2(r + go + 60.0, 44.0));
        let before = k.opacity();
        k.ui.set_opacity(before * seen);
        k.panel(r, 22.0);
        let a = k.press("ticker", r);
        k.dot(pos2(r.left() + 22.0, r.center().y), 5.5, n.color);
        let mut x = r.left() + 38.0;
        if !n.species.is_empty() {
            x = k.plain(pos2(x, r.center().y), LEFT, &n.species, italic(18.0), BONE).right() + 6.0;
        }
        x = k.plain(pos2(x, r.center().y), LEFT, &n.text, text(18.0), BONE).right();
        if can {
            k.plain(pos2(x + 26.0, r.center().y), LEFT, tr("Go there"), text(16.0), if a.hovered() { BONE } else { SOFT });
        }
        k.ui.set_opacity(before);
        let (line, place) = (n.line, n.place);
        if let (true, Some(p)) = (a.clicked(), place) {
            self.go_to(p);
        }
        if let (true, Some(line)) = (a.clicked(), line) {
            let alive = self.live.as_ref().is_some_and(|l| l.world.tree.lines.get(line).is_some_and(|l| l.now > 0));
            if alive {
                self.menus.library.going = Some(line);
            } else {
                (self.menus.hud.drawer, self.menus.hud.life, self.menus.hud.line) = (Some(Drawer::Life), 0, Some(line));
            }
        }
    }

    // ---- time ----

    /// Pause, speeds, and the history of the world. The history can be dragged to go back.
    fn dock(&mut self, k: &mut Kit) {
        let r = Rect::from_min_max(pos2(EDGE, k.size.y - EDGE - DOCK), pos2(k.size.x - EDGE, k.size.y - EDGE));
        k.panel(r, 28.0);
        self.pause_knob(k, pos2(r.left() + 48.0, r.center().y), 30.0);
        let x = r.left() + 94.0;
        let wide = self.speed_row(k, pos2(x, r.top() + 12.0));
        // Running until something happens.
        let y = r.bottom() - 12.0 - 43.0;
        let night = 48.0;
        let b = Rect::from_min_size(pos2(x, y), vec2(wide - night - 6.0, 43.0));
        match self.menus.hud.until.as_ref().map(|u| u.1.clone()) {
            Some(t) => {
                if k.button("stop until", b, Some(icons::CLOSE), &fill("Until: {}", &[&t]), true).on_hover_text(tr("Click to stop waiting for it")).clicked() {
                    self.stop_until();
                }
            }
            None => {
                if k.button("until", b, Some(icons::FLAG), tr("Run until …"), self.menus.hud.over == Some(Over::Until)).on_hover_text(tr("Runs fast until something happens, and then goes back to normal speed")).clicked() {
                    self.toggle_over(Over::Until);
                }
            }
        }
        if k.small("overnight", pos2(x + wide - 22.0, y + 21.5), 21.5, icons::MOON, false, tr("Overnight run: the world runs at full speed while you sleep, and shows you a film in the morning")).clicked() {
            self.go(Page::Night);
        }
        self.history(k, Rect::from_min_max(pos2(x + wide + 22.0, r.top() + 12.0), pos2(r.right() - 172.0, r.bottom() - 12.0)), r);
    }

    pub(super) fn pause_knob(&mut self, k: &mut Kit, at: Pos2, r: f32) {
        let (icon, name) = if self.paused { (icons::PLAY, tr("Play")) } else { (icons::PAUSE, tr("Pause")) };
        if k.small("pause", at, r, icon, true, name).clicked() {
            self.paused = !self.paused;
        }
    }
    /// The speeds with their names.
    fn speed_names() -> Vec<(u32, f64, String)> {
        let slow = SLOW.iter().map(|s| (1, *s, format!("{}×", crate::lang::tenths(*s as f32))));
        slow.chain(SPEEDS.iter().map(|s| (s.0, 1.0, format!("{}×", s.0)))).chain([(TURBO, 1.0, tr("Turbo").to_string())]).collect()
    }
    /// How wide the row of speeds is.
    pub(super) fn speeds_wide(&self, k: &Kit) -> f32 {
        Self::speed_names().iter().map(|n| (k.wide(&n.2, text(18.0)) + 20.0).max(44.0)).sum::<f32>() + 4.0
    }
    /// All speeds in one row. Returns how wide it is.
    pub(super) fn speed_row(&mut self, k: &mut Kit, at: Pos2) -> f32 {
        let names = Self::speed_names();
        let widths: Vec<f32> = names.iter().map(|n| (k.wide(&n.2, text(18.0)) + 20.0).max(44.0)).collect();
        let whole = widths.iter().sum::<f32>() + 4.0;
        let r = Rect::from_min_size(at, vec2(whole, 44.0));
        k.plate(r, 22.0);
        let mut x = at.x + 2.0;
        for ((s, slow, t), wide) in names.into_iter().zip(widths) {
            let r = Rect::from_min_size(pos2(x, at.y + 2.0), vec2(wide, 40.0));
            let on = self.speed == s && self.slow == slow && !self.paused;
            let (mut a, color) = k.row(("speed", s, slow == 1.0, slow < 0.3), r, on);
            k.plain(r.center(), MID, t, text(18.0), color);
            if s == TURBO {
                a = a.on_hover_text(tr("As fast as your graphics card can go, for leaving the world alone. The picture updates 5 times a second."));
            }
            if a.clicked() {
                (self.speed, self.slow, self.paused, self.owed) = (s, slow, false, 0.0);
            }
            x += wide;
        }
        whole
    }

    fn history(&mut self, k: &mut Kit, r: Rect, dock: Rect) {
        let live = self.live.as_ref().unwrap();
        let now = live.world.age();
        let end = self.moments.last().map_or(now, |m| m.age.max(now)).max(1.0);
        let steps = |age: f64| age * STEPS_PER_SECOND;
        let band = Rect::from_min_max(pos2(r.left(), r.top() + 18.0), r.max);
        k.plate(band, 10.0);
        let x = |age: f64| band.left() + ((age / end) as f32 * band.width()).clamp(0.0, band.width());
        k.solid.push(r);
        let a = k.ui.interact(band, egui::Id::unique("time"), egui::Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
        k.layers(band, &live.history, 0.0, steps(end), 0.85);
        if let (true, Some(m)) = (a.is_pointer_button_down_on() || a.dragged() || a.clicked(), k.mouse()) {
            // The nearest saved moment. Close to the right end it is the present.
            let near = self.moments.iter().enumerate().min_by(|a, b| (x(a.1.age) - m.x).abs().total_cmp(&(x(b.1.age) - m.x).abs()));
            self.menus.moment = near.filter(|n| (x(n.1.age) - m.x).abs() < (x(now) - m.x).abs()).map(|n| n.0);
        } else if let (true, Some(m)) = (a.hovered(), k.mouse()) {
            k.line(vec![pos2(m.x, band.top()), pos2(m.x, band.bottom())], 1.0, faint(BONE, 0.5));
        }
        self.menus.moment = self.menus.moment.filter(|n| *n < self.moments.len());
        for m in &self.moments {
            k.dot(pos2(x(m.age), band.bottom() - 5.0), 1.8, faint(BONE, 0.65));
        }
        // What happened when. The most important things win where it gets crowded.
        let tree = &live.world.tree;
        let mut events: Vec<(u32, usize)> = tree.events.iter().enumerate().map(|(n, e)| {
            if e.nature() {
                return (super::nature::deed_weight(e.what), n);
            }
            let peak = tree.lines.get(e.species as usize).map_or(0, |l| l.peak);
            let first = e.what == tree::SPECIES_NEW && crate::types::became_complex(tree, e.species as usize) == Some(e.species as usize);
            (if first || e.what == tree::LIFE_GONE { u32::MAX } else if e.what == tree::JOINED { peak + 5000 } else { peak }, n)
        }).filter(|e| e.0 > 60).collect();
        events.sort_by_key(|e| std::cmp::Reverse(e.0));
        let mut pins: Vec<(f32, usize)> = Vec::new();
        for (_, n) in events {
            let px = x(tree.events[n].age);
            if pins.len() < 16 && pins.iter().all(|p| (p.0 - px).abs() > 19.0) {
                pins.push((px, n));
            }
        }
        let mut to = None;
        for (px, n) in pins {
            let e = &tree.events[n];
            let color = match e.what {
                w if e.nature() => super::nature::deed_color(w),
                tree::LIFE_GONE => TROUBLE,
                tree::JOINED => GOLD,
                _ => tree.lines.get(e.species as usize).map_or(BONE, |l| KINDS[l.genes.kind as usize % 4]),
            };
            let at = pos2(px, r.top() + 6.0);
            let a = k.press(("pin", n), Rect::from_center_size(at, vec2(18.0, 20.0))).on_hover_text(tell(tree, e));
            let big = if a.hovered() { 7.0 } else { 5.0 };
            if e.what == tree::SPECIES_GONE { k.ring(at, big - 0.5, 2.0, color) } else { k.dot(at, big, color) }
            if a.clicked() {
                to = Some(e.age);
            }
        }
        if let Some(age) = to {
            self.menus.moment = self.moments.iter().rposition(|m| m.age <= age).or((!self.moments.is_empty()).then_some(0));
        }
        let chosen = self.menus.moment.map(|n| self.moments[n].clone());
        let at = chosen.as_ref().map_or(now, |m| m.age);
        if chosen.is_some() {
            k.ui.painter().rect_filled(Rect::from_min_max(pos2(x(at), band.top()), band.max), 0.0, faint(INK, 0.6));
        }
        k.line(vec![pos2(x(at), band.top() - 5.0), pos2(x(at), band.bottom() + 5.0)], 3.0, BONE);

        // The day, and how fast it goes.
        let left = r.right() + 20.0;
        let room = dock.right() - left - 14.0;
        let sky = self.live.as_ref().map_or(Planet::Blue, |l| l.world.weather.planet).sky(at);
        k.fitted(pos2(left, dock.top() + 32.0), LEFT, &fill("Day {}", &[&sky.date]), 24.0, room, BONE);
        let y = dock.top() + 58.0;
        if self.writer.is_some() {
            k.plain(pos2(left, y), LEFT, tr("Saving"), text(16.0), SOFT);
        } else {
            k.plain(pos2(left, y), LEFT, if chosen.is_some() { tr("earlier") } else { tr("now") }, text(16.0), SOFT);
        }
        let slow = !self.paused && self.speed > 1 && self.speed != TURBO && self.real_speed < self.speed as f64 * 0.9;
        let t = if self.paused { tr("paused").to_string() } else if self.speed == TURBO || slow { fill("running at {}×", &[&self.real_speed.round()]) } else { format!("{:.0} fps", self.fps) };
        k.fitted(pos2(left, y + 24.0), LEFT, &t, 16.0, room, SOFT);
        if let Some(m) = chosen {
            self.earlier(k, &m, x(at), dock.top());
        }
    }

    /// The world at a saved moment, over the history.
    fn earlier(&mut self, k: &mut Kit, m: &Moment, x: f32, low: f32) {
        let (wide, high) = (430.0, 232.0);
        let r = Rect::from_min_size(pos2((x - wide / 2.0).clamp(EDGE, k.size.x - EDGE - wide), low - 14.0 - high), vec2(wide, high));
        k.panel(r, 25.0);
        let planet = self.live.as_ref().map_or(Planet::Blue, |l| l.world.weather.planet);
        let sea = self.sea_of(&m.path.clone(), &mut false);
        let at = pos2(r.left() + 112.0, r.center().y);
        if let Some(s) = sea {
            k.add(paint(&s, &s, at, 106.0, Look { turn: 0.0, time: k.time, alpha: k.opacity(), life: if m.alive > 0 { 1.0 } else { 0.0 }, change: 1.0 }));
        }
        let left = r.left() + 222.0;
        let room = r.right() - left - 16.0;
        k.fitted(pos2(left, r.top() + 38.0), LEFT, &date(m.age, planet), 20.0, room, BONE);
        k.plain(pos2(left, r.top() + 64.0), LEFT, cells(m.alive), text(18.0), BONE);
        k.fitted(pos2(left, r.top() + 88.0), LEFT, &fill("Saved {}", &[&ago(m.when)]), 16.0, room, SOFT);
        let ahead = self.live.as_ref().is_some_and(|l| m.age > l.world.age());
        let go = k.button("go back", Rect::from_min_size(pos2(left, r.top() + 116.0), vec2(room, 44.0)), Some(icons::HISTORY), if ahead { tr("Go there") } else { tr("Go back here") }, true).on_hover_text(tr("The present is saved first, so you can return to it")).clicked();
        let stay = k.button("to now", Rect::from_min_size(pos2(left, r.top() + 168.0), vec2(room, 44.0)), None, tr("Back to now"), false).clicked();
        if go {
            self.menus.moment = None;
            self.travel(&m.path);
        } else if stay {
            self.menus.moment = None;
        }
    }

    // ---- running until something happens ----

    pub(super) fn stop_until(&mut self) {
        if let Some((_, _, before)) = self.menus.hud.until.take() {
            self.speed = before;
        }
    }
    fn begin_until(&mut self, what: Until, name: String) {
        let before = if self.speed == TURBO { 1 } else { self.speed.min(4) };
        self.menus.hud.until = Some((what, name, before));
        (self.speed, self.slow, self.paused) = (100, 1.0, false);
        self.menus.hud.over = None;
    }
    /// Whether what the world runs toward has come.
    fn arrive(&mut self) {
        let (Some((what, name, _)), Some(live)) = (&self.menus.hud.until, &self.live) else { return };
        let tree = &live.world.tree;
        let nucleus = |n: usize| tree.events.iter().skip(n).find(|e| e.what == tree::SPECIES_NEW && crate::types::became_complex(tree, e.species as usize) == Some(e.species as usize));
        let line = match what {
            Until::Age(a) if live.world.age() >= *a => Some(None),
            Until::Event(w, n) => tree.events.iter().skip(*n).find(|e| e.what == *w).map(|e| Some(e.species as usize)),
            Until::Nucleus(n) => nucleus(*n).map(|e| Some(e.species as usize)),
            Until::Stir(n) => tree.events.iter().skip(*n).find(|e| e.nature() && !e.called() && e.what != tree::VENT).map(|_| None),
            Until::Cells(n) => live.now.as_ref().filter(|s| s.alive >= *n).map(|_| None),
            _ => None,
        };
        // Life that has ended waits for nothing.
        let over = live.now.as_ref().is_some_and(|n| n.alive == 0);
        if line.is_none() && !over {
            return;
        }
        let t = fill("Here it is: {}", &[name]);
        if !over {
            self.tell(t, GOLD);
        }
        self.stop_until();
        if let Some(Some(n)) = line {
            if self.live.as_ref().is_some_and(|l| l.world.tree.lines.get(n).is_some_and(|l| l.now > 0)) {
                self.menus.library.going = Some(n);
            }
        }
    }

    // ---- small windows ----

    /// The search, the menu and the like. They lie over everything.
    pub(super) fn small_windows(&mut self, k: &mut Kit) {
        let Some(o) = self.menus.hud.over else { return };
        let modal = matches!(o, Over::Find | Over::Keys);
        let outside = k.press("outside", k.whole()).on_hover_cursor(egui::CursorIcon::Default);
        if modal {
            k.ui.painter().rect_filled(k.whole(), 0.0, faint(INK, 0.55));
        }
        if outside.clicked() {
            self.menus.hud.over = None;
        }
        let below = EDGE + TOP + 10.0;
        match o {
            Over::Menu => self.menu_window(k, Rect::from_min_size(pos2(k.size.x - EDGE - 330.0, below), vec2(330.0, 436.0))),
            Over::Keys => self.keys_window(k),
            Over::Find => self.find_window(k),
            Over::Until => self.until_window(k),
            Over::Sky => self.sky_window(k, below),
        }
    }

    fn menu_window(&mut self, k: &mut Kit, r: Rect) {
        k.panel(r, 25.0);
        let list = [(icons::SAVE, tr("Save now")), (icons::KEYS, tr("Keys")), (icons::HISTORY, tr("Your worlds")), (icons::DROP, tr("Settings")), (icons::PICTURE, if self.hearing.mute { tr("Sound on") } else { tr("Sound off") }), (icons::EXIT, tr("Main menu"))];
        let mut pressed = None;
        for (n, (icon, t)) in list.into_iter().enumerate() {
            if k.entry(("menu", n), Rect::from_min_size(r.min + vec2(12.0, 12.0 + 50.0 * n as f32), vec2(r.width() - 24.0, 48.0)), Some(icon), t, "", None).clicked() {
                pressed = Some(n);
            }
        }
        let y = r.top() + 12.0 + 300.0 + 20.0;
        k.head(pos2(r.left() + 26.0, y), tr("Size of the menus"));
        let each = (r.width() - 40.0 - 12.0) / 3.0;
        for (n, t) in [tr("Small"), tr("Normal"), tr("Large")].into_iter().enumerate() {
            if k.button(("size", n), Rect::from_min_size(pos2(r.left() + 20.0 + (each + 6.0) * n as f32, y + 18.0), vec2(each, 42.0)), None, t, crate::ui::size() == n).clicked() {
                crate::ui::set_size(n);
                self.write_settings();
            }
        }
        if pressed.is_some() {
            self.menus.hud.over = None;
        }
        match pressed {
            Some(0) => {
                self.save();
                self.tell(tr("The world is saved"), BONE);
            }
            Some(1) => self.menus.hud.over = Some(Over::Keys),
            Some(2) => {
                self.save();
                self.go(Page::Worlds);
            }
            Some(3) => {
                self.save();
                self.go(Page::Settings);
            }
            Some(4) => self.toggle_mute(),
            Some(_) => self.open_menu(),
            None => {}
        }
    }

    fn keys_window(&mut self, k: &mut Kit) {
        let keys: [(&str, &str); 25] = [
            (tr("Pause and play"), tr("Space")),
            (tr("Find anything"), "/"),
            (tr("Powers"), "1"),
            (tr("Life"), "2"),
            (tr("Story"), "3"),
            (tr("View"), "4"),
            (tr("Camera"), "5"),
            (tr("World settings"), "6"),
            (tr("Next heat map"), "H"),
            (tr("Next microscope"), "L"),
            (tr("Visible food"), "E"),
            (tr("Hide menus"), "Tab"),
            (tr("Newspaper"), "N"),
            (tr("Follow the cell"), "F"),
            (tr("Look inside"), "Enter"),
            (tr("Change its genes"), "G"),
            (tr("Its senses"), "V"),
            (tr("Mark"), "B"),
            (tr("Take back"), "Z"),
            (tr("Search the library"), "S"),
            (tr("Documentary"), "C"),
            (tr("Record a film"), "R"),
            (tr("Take a picture"), "P"),
            (tr("Sound"), "M"),
            (tr("Full screen"), "F11"),
        ];
        let r = Rect::from_center_size(k.mid(), vec2(820.0, 13.0 * 41.0 + 118.0));
        k.panel(r, 25.0);
        k.plain(r.min + vec2(30.0, 42.0), LEFT, tr("Keys"), jost(27.0), BONE);
        k.plain(r.min + vec2(30.0, 74.0), LEFT, tr("Drag moves the sea, the wheel zooms, a click chooses a cell, and the right button asks the water."), text(16.0), SOFT);
        for (n, (t, key)) in keys.into_iter().enumerate() {
            let at = pos2(r.left() + 30.0 + 392.0 * (n / 13) as f32, r.top() + 112.0 + 41.0 * (n % 13) as f32);
            k.plain(at, LEFT, t, text(18.0), BONE);
            let wide = (k.wide(key, bold(16.0)) + 22.0).max(36.0);
            let b = Rect::from_min_size(pos2(at.x + 360.0 - wide, at.y - 15.0), vec2(wide, 30.0));
            k.ui.painter().rect_filled(b, 9.0, pale(0.14));
            k.plain(b.center(), MID, key, bold(16.0), BONE);
        }
        if k.small("close keys", pos2(r.right() - 38.0, r.top() + 40.0), 20.0, icons::CLOSE, false, "").clicked() {
            self.menus.hud.over = None;
        }
    }

    fn until_window(&mut self, k: &mut Kit) {
        let live = self.live.as_ref().unwrap();
        let (age, events, alive) = (live.world.age(), live.world.tree.events.len(), live.now.as_ref().map_or(0, |n| n.alive));
        // A world begins at a quarter past midnight of its first day.
        let day = ((age / DAY + 0.25).floor() + 1.0 + 0.02) * DAY;
        let season = ((age / DAY / YEAR * 4.0).floor() + 1.0) * DAY * YEAR / 4.0 + 1.0;
        let round = [1000, 5000, 10_000, 25_000, 50_000, 100_000, 200_000, 400_000].into_iter().find(|n| *n > alive + alive / 20).unwrap_or(800_000);
        let mut list = vec![
            (tr("The next morning").to_string(), Until::Age(day)),
            (tr("The next season").to_string(), Until::Age(season)),
            (tr("A new species").to_string(), Until::Event(tree::SPECIES_NEW, events)),
            (tr("A species dies out").to_string(), Until::Event(tree::SPECIES_GONE, events)),
            (tr("A guest moves in").to_string(), Until::Event(tree::JOINED, events)),
            (cells(round), Until::Cells(round)),
        ];
        // Seas that only have weather never come that far.
        if !live.world.recipe.map.classic && matches!(live.world.recipe.map.wild, crate::nature::Wild::Normal | crate::nature::Wild::Wild) {
            list.push((tr("Something big happens in the sea").to_string(), Until::Stir(events)));
        }
        if live.world.tree.lines.iter().all(|l| !complex(&l.genes)) {
            list.insert(4, (tr("The first nucleus").to_string(), Until::Nucleus(events)));
        }
        let high = 66.0 + 46.0 * list.len() as f32 + 14.0;
        let r = Rect::from_min_size(pos2(EDGE + 80.0, k.size.y - EDGE - DOCK - 14.0 - high), vec2(360.0, high));
        k.panel(r, 25.0);
        k.plain(r.min + vec2(24.0, 36.0), LEFT, tr("Run until …"), jost(25.0), BONE);
        let mut pick = None;
        for (n, (t, u)) in list.into_iter().enumerate() {
            if k.entry(("until", n), Rect::from_min_size(r.min + vec2(12.0, 62.0 + 46.0 * n as f32), vec2(r.width() - 24.0, 44.0)), None, &t, "", None).clicked() {
                pick = Some((u, t));
            }
        }
        if let Some((u, t)) = pick {
            self.begin_until(u, t);
        }
    }

    /// The day, the seasons and the air.
    fn sky_window(&mut self, k: &mut Kit, top: f32) {
        let live = self.live.as_ref().unwrap();
        let age = live.world.age();
        let sky = crate::nature::sky(age, &live.world.weather);
        let r = Rect::from_min_size(pos2(k.size.x / 2.0 - 220.0, top), vec2(440.0, 632.0));
        k.panel(r, 25.0);
        nature::moon(k, pos2(r.right() - 42.0, r.top() + 38.0), 15.0, live.world.weather.moon);
        k.plain(r.min + vec2(24.0, 38.0), LEFT, date(age, live.world.weather.planet), jost(25.0), BONE);
        // The way of the sun from midnight to midnight.
        let line = r.top() + 172.0;
        let (left, wide) = (r.left() + 30.0, r.width() - 60.0);
        let at = |t: f32| pos2(left + wide * t, line - 20.0 + (t * TAU).cos() * 62.0);
        k.line((0..=60).map(|n| at(n as f32 / 60.0)).collect(), 2.0, pale(0.35));
        k.line(vec![pos2(left, line - 20.0), pos2(left + wide, line - 20.0)], 1.5, pale(0.2));
        let p = at(sky.hour);
        k.dot(p, 12.0, if sky.night { BLUE } else { GOLD });
        k.glow(p, vec2(34.0, 34.0), faint(if sky.night { BLUE } else { GOLD }, 0.35), Color32::TRANSPARENT);
        let each = (r.width() - 40.0 - 18.0) / 4.0;
        for (n, t) in [tr("spring"), tr("summer"), tr("autumn"), tr("winter")].into_iter().enumerate() {
            let b = Rect::from_min_size(pos2(r.left() + 20.0 + (each + 6.0) * n as f32, r.top() + 246.0), vec2(each, 40.0));
            let on = n == sky.quarter;
            k.ui.painter().rect_filled(b, 20.0, if on { BONE } else { pale(0.08) });
            k.fitted(b.center(), MID, t, 18.0, each - 12.0, if on { INK } else { SOFT });
        }
        let next = YEAR / 4.0 - (age / DAY) % (YEAR / 4.0);
        k.plain(pos2(r.left() + 24.0, r.top() + 314.0), LEFT, if next <= 1.0 { tr("The next season begins within a day").to_string() } else { fill("The next season begins in {} days", &[&next.ceil()]) }, text(17.0), SOFT);
        if let Some(t) = self.weather_words() {
            k.fitted(pos2(r.left() + 24.0, r.top() + 366.0), LEFT, &t, 17.0, r.width() - 48.0, BONE);
        }
        if let Some(s) = &live.now {
            let part = |n: u32| super::cell::fine_percent(n as f32 / s.sea.all_air(s.air));
            k.plain(pos2(r.left() + 24.0, r.top() + 340.0), LEFT, fill("The air: {} nitrogen, {} oxygen, {} carbon dioxide", &[&part(s.sea.air_nitrogen), &part(s.air[1]), &part(s.air[0])]), text(17.0), SOFT);
        }
        let y = r.top() + 404.0;
        k.head(pos2(r.left() + 24.0, y), tr("Almanac"));
        for (n, (what, when)) in self.almanac().into_iter().enumerate() {
            let y = y + 30.0 + 28.0 * n as f32;
            let end = k.plain(pos2(r.right() - 24.0, y), RIGHT, &when, text(17.0), BONE).left();
            k.fitted(pos2(r.left() + 24.0, y), LEFT, what, 17.0, end - r.left() - 40.0, SOFT);
        }
    }

    /// What the colours of a heat map mean.
    fn legend(&mut self, k: &mut Kit) {
        if self.menus.map == 0 || self.menus.hud.moment_open(self.menus.moment) {
            return;
        }
        let r = Rect::from_center_size(pos2(k.size.x / 2.0, k.size.y - EDGE - DOCK - 14.0 - 23.0), vec2(560.0, 74.0)).translate(vec2(0.0, -14.0));
        k.panel(r, 23.0);
        k.fitted(pos2(r.center().x, r.bottom() - 21.0), MID, tr(MAP_NOTES[self.menus.map]), 16.0, r.width() - 40.0, SOFT);
        let r = Rect::from_min_max(r.min, pos2(r.right(), r.top() + 46.0));
        let e = k.fitted(pos2(r.left() + 22.0, r.center().y), LEFT, tr(MAPS[self.menus.map]), 18.0, 130.0, BONE).right().max(r.left() + 90.0);
        let e = k.plain(pos2(e + 18.0, r.center().y), LEFT, tr("Little"), text(16.0), SOFT).right();
        let much = k.plain(pos2(r.right() - 54.0, r.center().y), RIGHT, tr("Much"), text(16.0), SOFT).left();
        let bar = Rect::from_min_max(pos2(e + 10.0, r.center().y - 5.0), pos2(much - 10.0, r.center().y + 5.0));
        let mut m = Mesh::default();
        for (i, c) in HEAT.into_iter().enumerate() {
            let x = bar.left() + bar.width() * i as f32 / (HEAT.len() - 1) as f32;
            m.colored_vertex(pos2(x, bar.top()), c);
            m.colored_vertex(pos2(x, bar.bottom()), c);
            if i > 0 {
                let b = i as u32 * 2;
                m.add_triangle(b - 2, b - 1, b);
                m.add_triangle(b - 1, b + 1, b);
            }
        }
        k.add(m);
        if k.small("no map", pos2(r.right() - 25.0, r.center().y), 17.0, icons::CLOSE, false, tr("No map")).clicked() {
            self.menus.map = 0;
        }
    }

    fn trouble(&mut self, k: &mut Kit) {
        let Some(t) = &self.trouble else { return };
        k.note(pos2(k.size.x / 2.0, EDGE + TOP + 76.0), t, TROUBLE);
    }

    // ---- taking back ----

    /// Keeps the ground as it is now, before a brush changes it.
    pub(super) fn remember_land(&mut self) {
        if let Some(l) = &self.live {
            self.menus.hud.undo = Some(Undo::Land(l.world.sketch()));
        }
    }
    pub(super) fn take_back(&mut self) {
        if self.unmake() {
            return;
        }
        match self.menus.hud.undo.take() {
            Some(Undo::Land(land)) => {
                if let (Some(l), Some(g)) = (&mut self.live, &self.gfx) {
                    if l.world.sketch() == land {
                        return self.tell(tr("The water has mixed already, only the ground can be taken back"), SOFT);
                    }
                    l.world.redraw(&g.device, &g.queue, &g.life, land);
                }
                self.tell(tr("The ground is as it was before"), BONE);
            }
            Some(Undo::Genes(who, genes)) => {
                self.act(Act::Edit(who, genes));
                self.menus.hud.undo = None;
                self.tell(tr("It has its old genes back"), BONE);
            }
            None => self.tell(tr("There is nothing to take back"), SOFT),
        }
    }
}
impl Hud {
    /// Whether a saved moment is shown where other things would be.
    fn moment_open(&self, moment: Option<usize>) -> bool {
        moment.is_some()
    }
}

/// A round button of a ring, with its word inside.
fn ring_button(k: &mut Kit, id: impl std::hash::Hash + std::fmt::Debug, at: Pos2, r: f32, icon: Icon, t: &str, on: bool) -> egui::Response {
    k.dot(at + vec2(0.0, 3.0), r + 3.0, faint(INK, 0.35));
    let a = k.press(id, Rect::from_center_size(at, vec2(r, r) * 2.0));
    let (body, color) = if on { (BONE, INK) } else if a.hovered() { (Color32::from_rgb(28, 68, 80), BONE) } else { (faint(Color32::from_rgb(7, 22, 34), 0.93), BONE) };
    k.dot(at, r, body);
    k.ring(at, r, 1.5, if on { BONE } else { pale(0.5) });
    k.icon(icon, at - vec2(0.0, 9.0), 24.0, color);
    k.fitted(at + vec2(0.0, 13.0), MID, t, 14.5, r * 1.75, color);
    a
}

/// The day of the world with its season and time of day.
pub(super) fn date(age: f64, planet: Planet) -> String {
    let sky = planet.sky(age);
    let season = [tr("spring"), tr("summer"), tr("autumn"), tr("winter")][sky.quarter];
    if planet.still() {
        return fill("Day {}, {}", &[&sky.date, &season]);
    }
    let hour = match (sky.hour * 24.0) as u32 {
        5..=9 => tr("morning"),
        10..=13 => tr("noon"),
        14..=17 => tr("afternoon"),
        18..=20 => tr("evening"),
        _ => tr("night"),
    };
    fill("Day {}, {}, {}", &[&sky.date, &season, &hour])
}
/// By how many percent the number of cells changed over the last twentieth of the history.
fn trend(history: &[Count], alive: u32) -> Option<i32> {
    let back = history.len().checked_sub(1 + (history.len() / 20).max(4))?;
    let before = history[back][1..].iter().sum::<u32>();
    (before > 0).then(|| ((alive as f64 / before as f64 - 1.0) * 100.0).round() as i32)
}

/// The brushes of the sea in groups.
pub const SHAPES: [(&str, &[Shape]); 4] = [
    ("Ground", &[Shape::Rock, Shape::Open, Shape::Vent, Shape::Warm, Shape::Cold]),
    ("Light", &[Shape::Light, Shape::Shade]),
    ("Water", &[Shape::Food, Shape::Oxygen, Shape::Fertilizer, Shape::Iron, Shape::Salt, Shape::Sour, Shape::Silica, Shape::Clean]),
    ("Trouble", &[Shape::Virus]),
];
pub(super) fn shape_icon(s: Shape) -> Icon {
    match s {
        Shape::Rock => icons::ROCK,
        Shape::Open => icons::DIG,
        Shape::Warm => icons::HEAT,
        Shape::Cold => icons::COOL,
        Shape::Vent => icons::VENT,
        Shape::Light => icons::SUN,
        Shape::Shade => icons::SHADE,
        Shape::Food => icons::GRAIN,
        Shape::Oxygen => icons::OXYGEN,
        Shape::Fertilizer => icons::FERTILIZER,
        Shape::Iron => icons::IRON,
        Shape::Salt => icons::SALT,
        Shape::Sour => icons::SOUR,
        Shape::Clean => icons::CLEAN,
        Shape::Silica => icons::GLASS,
        Shape::Virus => icons::VIRUS,
    }
}
pub(super) fn shape_color(s: Shape) -> Color32 {
    let [r, g, b] = match s {
        Shape::Rock => [186, 176, 166],
        Shape::Open => [170, 180, 200],
        Shape::Warm => [246, 150, 86],
        Shape::Cold => [120, 186, 236],
        Shape::Vent => [246, 110, 80],
        Shape::Light => [255, 226, 120],
        Shape::Shade => [150, 158, 206],
        Shape::Food => [226, 190, 110],
        Shape::Oxygen => [150, 226, 255],
        Shape::Fertilizer => [126, 206, 110],
        Shape::Iron => [216, 130, 96],
        Shape::Salt => [240, 240, 244],
        Shape::Sour => [204, 226, 94],
        Shape::Clean => [96, 214, 214],
        Shape::Silica => [201, 214, 222],
        Shape::Virus => [255, 98, 192],
    };
    Color32::from_rgb(r, g, b)
}
