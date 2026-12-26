//! The field book: a page for every species, the food web, and the life stories of watched cells.
use std::f32::consts::TAU;
use super::cell::fine_percent;
use super::*;
use crate::census::MAP_SIZE;
use crate::groups::{Group, SOURCES};
use crate::types::{became_complex, Type};
use crate::drops::{paint, place, Look};
use crate::lang::{cells, thousands};
use crate::species::{Genes, ORGANELLES, PARTS};
use crate::tale::{self, End, Life, Mark};
use crate::ui::{bold, faint, italic, jost, jost_medium, text, BONE, KINDS, LEFT, MID, RIGHT, SOFT, TROUBLE};
use egui::{pos2, vec2, Align, Mesh, Pos2, Rect};

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Tab {
    #[default]
    Species,
    Library,
    Web,
    Atlas,
    Stories,
    Compare,
    Traits,
    Records,
    Finds,
    Bets,
    Pet,
    Evolution,
}
/// Where the field book is open.
#[derive(Default)]
pub struct Book {
    pub tab: Tab,
    /// The chosen species, by its place in the tree of life.
    pub line: Option<usize>,
    /// The list shows species that died out.
    pub gone: bool,
    /// The species with the most cysts come first.
    pub by_cysts: bool,
    pub life: Option<usize>,
    pub name: Option<String>,
    /// Which cells are compared, counted from the one that was chosen last.
    pub pair: [usize; 2],
    /// Which trait is shown over time.
    pub trait_n: usize,
    pub board: super::stats::Board,
    pub record: usize,
    /// For predictions: the chosen species, after how many generations, and whether a new one is being made.
    pub guess: Option<usize>,
    pub goal: usize,
    pub new_bet: bool,
    /// The kind of life on the page about evolution.
    pub kind: usize,
}

/// How cells die, in words, in the order of `tale::FATES`.
pub fn cause(k: usize) -> &'static str {
    match k {
        tale::EATEN => tr("Eaten"),
        tale::STARVED => tr("Starved"),
        tale::OLD_AGE => tr("Old age"),
        tale::POISONED => tr("Poisoned"),
        tale::BURST => tr("Burst"),
        tale::REMOVED => tr("Removed by you"),
        tale::CROWDED => tr("Worn down in the crowd"),
        tale::SUNBURN => tr("Sunburn"),
        tale::WEATHER => tr("Heat or cold"),
        tale::BROKEN => tr("Broken DNA"),
        tale::VENOM => tr("Venom"),
        tale::ACID => tr("Sour water"),
        tale::LYSED => tr("Viruses"),
        _ => tr("Other causes"),
    }
}

pub(super) fn whole_percent(v: f32) -> String {
    super::cell::percent(v)
}

/// Why a species died out, in one or two plain sentences.
pub fn why(tree: &Tree, n: usize, e: &End) -> String {
    let name = |l: u32| tree.lines.get(l as usize).map_or("?", |l| l.name()).to_string();
    let kind = tree.lines[n].genes.kind;
    let mut t = match e.cause {
        tale::EATEN => match e.eater {
            Some((l, _)) => fill("{} of its last cells were swallowed, most of them by {}.", &[&whole_percent(e.share), &name(l)]),
            None => fill("{} of its last cells were swallowed.", &[&whole_percent(e.share)]),
        },
        tale::STARVED => match e.prey {
            Some(p) if p < 0.6 => fill("It starved because its prey had run low: only {} was left.", &[&whole_percent(p)]),
            _ if kind == 0 || kind == 3 => tr("It starved. Others took the light and food around it.").to_string(),
            _ => tr("It starved. It caught too little prey.").to_string(),
        },
        tale::OLD_AGE => tr("Its cells grew old and had too few children.").to_string(),
        tale::POISONED => tr("Its cells were poisoned, by peroxide from breathing or by the water around them.").to_string(),
        tale::BURST => tr("Its cells burst because too much water seeped in.").to_string(),
        tale::REMOVED => tr("You removed its last cells.").to_string(),
        tale::CROWDED => tr("The sea was too full, and waste and touch wore it down.").to_string(),
        tale::SUNBURN => tr("The harsh light near the surface burned its cells.").to_string(),
        tale::WEATHER => tr("The water got too warm or too cold for it.").to_string(),
        tale::BROKEN => tr("Its DNA broke faster than its cells could mend it.").to_string(),
        tale::ACID => tr("Carbon dioxide made the water too sour for it.").to_string(),
        tale::VENOM => tr("The venom of its enemies killed its cells.").to_string(),
        tale::LYSED => tr("Viruses burst its cells faster than they could divide.").to_string(),
        _ => tr("Many things came together.").to_string(),
    };
    if let Some(h) = e.heir {
        t += " ";
        t += &fill("Its descendant {} took its place.", &[&name(h)]);
    }
    t
}

/// One line of a life story.
pub fn tell_moment(tree: &Tree, m: &tale::Moment) -> String {
    let who = m.who.and_then(|l| tree.lines.get(l as usize)).map_or("?", |l| l.name()).to_string();
    let many = m.times > 1;
    match m.what {
        tale::ATE if many => fill("Swallowed {} cells of {}", &[&m.times, &who]),
        tale::ATE => fill("Swallowed a cell of {}", &[&who]),
        tale::SPLIT if many => fill("Divided {} times", &[&m.times]),
        tale::SPLIT => tr("Divided and lived on as one of the daughters").into(),
        tale::ESCAPED if many => fill("Got away from an enemy {} times", &[&m.times]),
        tale::ESCAPED => tr("Got away from an enemy").into(),
        tale::RESTED => tr("Went hungry and rested in a cyst").into(),
        tale::WOKE => tr("Woke up from its cyst").into(),
        tale::HEALED => tr("You healed it").into(),
        tale::EDITED => tr("You changed its genes").into(),
        tale::JOINED => fill("A swallowed cell of {} lived on inside it", &[&who]),
        tale::EATEN => fill("Was swallowed by {}", &[&who]),
        tale::STARVED => tr("Starved").into(),
        tale::OLD_AGE => tr("Died of old age").into(),
        tale::POISONED => tr("Died of peroxide or poisonous water").into(),
        tale::BURST => tr("Burst because too much water seeped in").into(),
        tale::REMOVED => tr("You removed it").into(),
        tale::CROWDED => tr("Worn down in the crowd").into(),
        tale::SUNBURN => tr("Burned by the harsh light at the surface").into(),
        tale::WEATHER => tr("Died of heat or cold").into(),
        tale::BROKEN => tr("Died of broken DNA").into(),
        tale::ACID => tr("Died of sour water").into(),
        tale::VENOM => tr("Killed by venom").into(),
        tale::LYSED => tr("Burst by the viruses inside it").into(),
        _ => tr("Died").into(),
    }
}

/// The colors of the diet bar, in the order of `SOURCES`.
pub(super) const SOURCE_COLORS: [Color32; 8] = [
    Color32::from_rgb(240, 214, 110),
    Color32::from_rgb(232, 138, 76),
    Color32::from_rgb(205, 195, 235),
    Color32::from_rgb(160, 140, 120),
    Color32::from_rgb(92, 214, 150),
    Color32::from_rgb(92, 170, 236),
    Color32::from_rgb(232, 96, 170),
    Color32::from_rgb(228, 84, 84),
];

impl App {
    /// Opens the page of a species.
    pub(super) fn open_species(&mut self, line: usize) {
        self.menus.book.tab = Tab::Species;
        self.menus.book.line = Some(line);
        self.menus.book.name = None;
        if let Some(l) = &self.live {
            self.menus.book.gone = l.world.tree.lines.get(line).is_some_and(|l| !l.alive());
        }
        self.go(Page::Book);
    }
    /// Opens the story of a watched cell.
    pub(super) fn open_story(&mut self, life: usize) {
        self.menus.book.tab = Tab::Stories;
        self.menus.book.life = Some(life);
        self.go(Page::Book);
    }

    pub(super) fn book(&mut self, k: &mut Kit) {
        if self.live.is_none() {
            return;
        }
        let whole = k.whole();
        k.solid.push(whole);
        k.ui.painter().rect_filled(whole, 0.0, faint(INK, 0.95));
        let mut x = 100.0 + k.wide(tr("Field book"), jost(36.0)) + 40.0;
        let tabs = [(Tab::Species, tr("Species")), (Tab::Library, tr("Library")), (Tab::Evolution, tr("Evolution")), (Tab::Web, tr("Food web")), (Tab::Atlas, tr("Atlas")), (Tab::Stories, tr("Life stories")), (Tab::Compare, tr("Compare")), (Tab::Traits, tr("Statistics")), (Tab::Records, tr("Records")), (Tab::Finds, tr("Discoveries")), (Tab::Bets, tr("Predictions")), (Tab::Pet, tr("Pet"))];
        // Long words of some languages need smaller letters.
        let mut size = 19.0;
        while size > 12.0 && x + tabs.iter().map(|t| k.wide(t.1, bold(size)) + size + 7.0).sum::<f32>() > k.size.x - 30.0 {
            size -= 0.5;
        }
        for (tab, t) in tabs {
            let a = k.pill(("book", t), pos2(x, 67.0 - size * 0.9), t, size, self.menus.book.tab == tab);
            x = a.rect.right() + 7.0;
            if a.clicked() {
                self.menus.book.tab = tab;
                self.menus.book.name = None;
            }
        }
        match self.menus.book.tab {
            Tab::Species => self.species_page(k),
            Tab::Library => self.library(k),
            Tab::Web => self.food_web(k),
            Tab::Atlas => self.atlas(k),
            Tab::Stories => self.stories(k),
            Tab::Compare => self.compare(k),
            Tab::Traits => self.statistics(k),
            Tab::Records => self.records(k),
            Tab::Finds => self.discoveries(k),
            Tab::Bets => self.bets(k),
            Tab::Pet => self.pet_page(k),
            Tab::Evolution => self.progress(k),
        }
        if k.back(tr("Field book")) {
            self.go(Page::World);
        }
    }

    fn species_page(&mut self, k: &mut Kit) {
        let gone = self.menus.book.gone;
        let mut chosen = self.menus.book.line;
        let live = self.live.as_ref().unwrap();
        let tree = &live.world.tree;
        let cysts = |n: usize| live.now.as_ref().map_or(0, |s| s.cysts_of(&tree.lines[n]));
        let by_cysts = self.menus.book.by_cysts && !gone;
        let mut list: Vec<usize> = (0..tree.lines.len()).filter(|n| if gone { !tree.lines[*n].alive() && tree.lines[*n].notable() && tree.lines[*n].peak > 0 } else { tree.lines[*n].now > 0 }).collect();
        if gone {
            list.sort_by(|a, b| tree.lines[*b].ended.total_cmp(&tree.lines[*a].ended));
        } else {
            list.sort_by_key(|n| std::cmp::Reverse((if by_cysts { cysts(*n) } else { 0 }, tree.lines[*n].now)));
        }
        chosen = chosen.filter(|n| *n < tree.lines.len()).or(list.first().copied());
        let mut side = None;
        let mut x = 90.0;
        for (is, t) in [(false, tr("Alive")), (true, tr("Died out"))] {
            let a = k.pill(("list", is), pos2(x, 118.0), t, 19.0, gone == is);
            x = a.rect.right() + 7.0;
            if a.clicked() {
                side = Some(is);
            }
        }
        let mut order = by_cysts;
        if !gone {
            let mut x = 90.0;
            for (is, t) in [(false, tr("Most cells")), (true, tr("Most cysts"))] {
                let a = k.pill(("order", is), pos2(x, 160.0), t, 16.0, by_cysts == is);
                x = a.rect.right() + 7.0;
                if a.clicked() {
                    order = is;
                }
            }
        }
        let area = Rect::from_min_max(pos2(90.0, if gone { 166.0 } else { 194.0 }), pos2(410.0, k.size.y - 30.0));
        const ROW: f32 = 40.0;
        k.ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical().id_salt(("species", gone)).auto_shrink([false, false]).show(ui, |ui| {
                for n in &list {
                    let (r, a) = ui.allocate_exact_size(vec2(area.width() - 14.0, ROW), egui::Sense::click());
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let a = a.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let l = &tree.lines[*n];
                    let on = chosen == Some(*n);
                    if on || a.hovered() {
                        ui.painter().rect_filled(r, ROW / 2.0, faint(BONE, if on { 0.18 } else { 0.09 }));
                    }
                    ui.painter().circle_filled(pos2(r.left() + 18.0, r.center().y), 6.0, KINDS[l.genes.kind as usize % 4]);
                    let right = if gone { clock(l.ended) } else { thousands(l.now) };
                    let resting = if gone { 0 } else { cysts(*n) };
                    let up = if resting > 0 { 8.0 } else { 0.0 };
                    let mut end = ui.painter().text(pos2(r.right() - 12.0, r.center().y - up), RIGHT, right, bold(16.0), SOFT);
                    if resting > 0 {
                        end = end.union(ui.painter().text(pos2(r.right() - 12.0, r.center().y + 9.0), RIGHT, fill("{} in cysts", &[&thousands(resting)]), text(14.0), faint(SOFT, 0.85)));
                    }
                    let name = ui.painter().layout_no_wrap(l.name().to_string(), italic(20.0), BONE);
                    let clip = Rect::from_min_max(r.min, pos2(end.left() - 8.0, r.max.y));
                    ui.painter().with_clip_rect(clip).galley(pos2(r.left() + 34.0, r.center().y - name.size().y / 2.0), name, BONE);
                    if a.clicked() {
                        chosen = Some(*n);
                    }
                }
            });
        });
        if list.is_empty() {
            k.words(pos2(100.0, 186.0), LEFT, if gone { tr("Nobody has died out yet.") } else { tr("Nobody is alive.") }, text(19.0), SOFT);
        }
        if chosen != self.menus.book.line {
            self.menus.book.name = None;
        }
        self.menus.book.line = chosen;
        self.menus.book.by_cysts = order;
        if let Some(is) = side {
            self.menus.book.gone = is;
            self.menus.book.line = None;
            return;
        }
        if let Some(n) = chosen {
            self.one_species(k, n);
        }
    }

    fn one_species(&mut self, k: &mut Kit, n: usize) {
        self.sit(n);
        let live = self.live.as_mut().unwrap();
        let slot = live.world.tree.lines[n].slot;
        live.census.wish = slot;
        let live = self.live.as_ref().unwrap();
        let (tree, l) = (&live.world.tree, &live.world.tree.lines[n]);
        let folk = live.world.tale.folks.get(n).cloned().unwrap_or_default();
        let kind = l.genes.kind as usize % 4;
        let left = 470.0;
        let right = (k.size.x - 60.0 - 400.0).max(left + 560.0);
        let mid = (left + right - 40.0) / 2.0;
        let mut go = None;

        // Its name, which the player can change.
        let mut rename = None;
        if let Some(name) = &mut self.menus.book.name {
            let r = Rect::from_min_size(pos2(left, 118.0), vec2(520.0, 60.0));
            k.solid.push(r);
            let edit = egui::TextEdit::singleline(name).font(italic(44.0)).text_color(BONE).char_limit(26).frame(egui::Frame::NONE).desired_width(520.0);
            let a = k.ui.put(r, edit);
            k.line(vec![pos2(left, 180.0), pos2(left + 440.0, 180.0)], 2.0, BONE);
            if a.lost_focus() {
                rename = Some(name.trim().to_string());
            } else if !a.has_focus() {
                a.request_focus();
            }
        } else {
            let r = k.words(pos2(left, 146.0), LEFT, l.name(), italic(44.0), BONE);
            if k.quiet("rename species", pos2(r.right() + 28.0, 150.0), LEFT, tr("Rename"), 18.0, SOFT).clicked() {
                self.menus.book.name = Some(l.name().to_string());
            }
        }
        k.dot(pos2(left + 7.0, 196.0), 6.0, KINDS[kind]);
        let resting = live.now.as_ref().map_or(0, |s| s.cysts_of(l));
        let state = if !l.alive() {
            fill("died out at {}", &[&clock(l.ended)])
        } else if resting > 0 {
            format!("{}, {}", cells(l.now), fill("{} in cysts", &[&thousands(resting)]))
        } else {
            cells(l.now)
        };
        k.words(pos2(left + 22.0, 196.0), LEFT, format!("{}, {state}", tr(live.world.tale.group(tree, n).name())), text(20.0), BONE);

        // The portrait, and below it where the species lives.
        let low = (k.size.y - LEAST.y) * 0.5;
        if let Some(p) = &self.menus.portraits[0] {
            p.show(k, pos2(mid, 420.0 + low * 0.6), 205.0);
        }
        let at = pos2(left + 132.0, 796.0 + low);
        let half = 132.0;
        let sea = live.strip.sea.clone();
        k.add(paint(&sea, &sea, at, half, Look { turn: 0.0, time: k.time, alpha: k.opacity() * 0.55, life: 0.0, change: 1.0 }));
        let fine = live.look.as_ref().filter(|m| l.alive() && m.wish == slot);
        let [w, h] = if fine.is_some() { MAP_SIZE } else { [16, 6] };
        let many = |i: usize| match fine {
            Some(m) => (m.map.get(i).copied().unwrap_or(0) as f32 * 3000.0 / l.now.max(1) as f32 / 30.0).sqrt().min(1.0),
            None => (folk.range[i / 32] >> (i % 32) & 1) as f32 * 0.6,
        };
        let mut m = Mesh::default();
        for i in (0..w * h).filter(|i| many(*i) > 0.0) {
            let (u, v) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
            let color = faint(KINDS[kind], (0.25 + 0.75 * many(i)) * k.opacity());
            // Wide fields are bent like the drop.
            let cuts = if w > 32 { 1 } else { 5 };
            for c in 0..cuts {
                let (a, b) = (u + c as f32 / (cuts * w) as f32, u + (c + 1) as f32 / (cuts * w) as f32);
                let first = m.vertices.len() as u32;
                for (u, v) in [(a, v), (b, v), (b, v + 1.0 / h as f32), (a, v + 1.0 / h as f32)] {
                    m.colored_vertex(place(at, half, 0.0, u, v), color);
                }
                m.add_triangle(first, first + 1, first + 2);
                m.add_triangle(first, first + 2, first + 3);
            }
        }
        k.add(m);
        let tx = at.x + half + 26.0;
        k.words(pos2(tx, at.y - 84.0), LEFT, tr("Where it lives"), jost(24.0), BONE);
        let last = folk.samples.last();
        if let Some(s) = last {
            let deep = s.traits[3];
            let t = if deep < 0.2 {
                tr("Near the surface")
            } else if deep < 0.55 {
                tr("In the middle water")
            } else {
                tr("In the deep")
            };
            k.words(pos2(tx, at.y - 52.0), LEFT, t, text(19.0), SOFT);
            for (i, (t, v)) in [(tr("Size"), thousands(s.traits[0] as u32)), (tr("Top speed"), crate::lang::tenths(s.traits[1])), (tr("Armor"), whole_percent(s.traits[2])), (tr("Generation"), thousands(s.traits[7] as u32))].into_iter().enumerate() {
                let y = at.y - 16.0 + 28.0 * i as f32;
                k.words(pos2(tx, y), LEFT, t, text(19.0), SOFT);
                k.words(pos2(tx + 220.0, y), RIGHT, v, bold(19.0), BONE);
            }
        }

        // The right side: its history, its food, and how it dies.
        let end = right + 400.0;
        let mut y = 146.0;
        let rows = [(tr("Appeared"), clock(l.born)), (tr("Most at once"), thousands(l.peak)), (tr("Born"), thousands(folk.fates[tale::BORN]))];
        for (t, v) in rows {
            k.words(pos2(right, y), LEFT, t, text(19.0), SOFT);
            k.words(pos2(end, y), RIGHT, v, bold(19.0), BONE);
            y += 28.0;
        }
        let parent = tree.real_parent(n);
        k.words(pos2(right, y), LEFT, tr("Came from"), text(19.0), SOFT);
        match parent {
            Some(p) => {
                if k.quiet("ancestor", pos2(end, y), RIGHT, tree.lines[p].name(), 19.0, BONE).clicked() {
                    go = Some(p);
                }
            }
            None => {
                k.words(pos2(end, y), RIGHT, tr("the first cells"), text(19.0), BONE);
            }
        }
        if let Some(t) = parent.filter(|_| l.alive()).and_then(|p| super::evolve::edge(&live.world.tale, &tree.lines[p].genes, &l.genes)) {
            y += 34.0;
            k.words(pos2(right, y), LEFT, tr("Why it spreads"), jost(24.0), BONE);
            y = k.lines(pos2(right, y + 18.0), 400.0, t, text(17.0), SOFT, Align::Min).bottom() - 8.0;
        }
        y += 44.0;
        let kind_of = Type::of(&l.genes);
        k.words(pos2(right, y), LEFT, tr(kind_of.name()), jost(24.0), BONE);
        let mut t = Type::why(&l.genes).join(" ");
        if let Some(first) = became_complex(tree, n) {
            t += " ";
            t += &fill("Its family became complex at {}, with {}.", &[&clock(tree.lines[first].born), &tree.lines[first].name()]);
        }
        y = k.lines(pos2(right, y + 20.0), 400.0, t, text(17.0), SOFT, Align::Min).bottom() + 28.0;
        if let Some(e) = &folk.end {
            k.words(pos2(right, y), LEFT, tr("Why it died out"), jost(24.0), BONE);
            let mut t = why(tree, n, e);
            if e.peak > 1 {
                t += " ";
                t += &fill("From its best time with {} it took {}.", &[&cells(e.peak), &clock(e.fall)]);
            }
            y = k.lines(pos2(right, y + 20.0), 400.0, t, text(19.0), TROUBLE, Align::Min).bottom() + 34.0;
        }
        let mut diet: Vec<(usize, f32)> = folk.diet.iter().copied().enumerate().filter(|d| d.1 >= 0.03).collect();
        diet.sort_by(|a, b| b.1.total_cmp(&a.1));
        if !diet.is_empty() {
            k.words(pos2(right, y), LEFT, tr("What it lives from"), jost(24.0), BONE);
            y += 30.0;
            // One bar for all of it, and below it the largest sources by name.
            let all: f32 = folk.diet.iter().sum();
            let mut x = right;
            for (source, share) in folk.diet.iter().enumerate() {
                let wide = 400.0 * share / all;
                if wide > 0.0 {
                    k.line(vec![pos2(x, y), pos2(x + wide, y)], 12.0, SOURCE_COLORS[source]);
                    x += wide;
                }
            }
            y += 24.0;
            for (source, share) in diet.into_iter().take(4) {
                k.dot(pos2(right + 6.0, y), 5.0, SOURCE_COLORS[source]);
                k.words(pos2(right + 20.0, y), LEFT, tr(SOURCES[source]), text(18.0), SOFT);
                k.words(pos2(end, y), RIGHT, whole_percent(share), bold(18.0), BONE);
                y += 24.0;
            }
            y += 14.0;
        }
        for (prey, title) in [(true, tr("Eats")), (false, tr("Eaten by"))] {
            let list = live.world.tale.table(n as u32, prey);
            if list.is_empty() {
                continue;
            }
            k.words(pos2(right, y), LEFT, title, jost(24.0), BONE);
            y += 32.0;
            for (o, share) in list.iter().take(3) {
                let Some(other) = tree.lines.get(*o as usize) else { continue };
                k.dot(pos2(right + 7.0, y), 5.0, KINDS[other.genes.kind as usize % 4]);
                if k.quiet(("meal", prey, *o), pos2(right + 22.0, y), LEFT, other.name(), 19.0, BONE).clicked() {
                    go = Some(*o as usize);
                }
                k.words(pos2(end, y), RIGHT, whole_percent(*share), bold(18.0), SOFT);
                y += 28.0;
            }
            y += 14.0;
        }
        let deaths = folk.deaths();
        if deaths > 0 {
            k.words(pos2(right, y), LEFT, tr("How its cells die"), jost(24.0), BONE);
            y += 30.0;
            let mut all: Vec<(usize, u32)> = folk.fates.iter().copied().enumerate().filter(|f| tale::deadly(f.0) && f.1 > 0).collect();
            all.sort_by_key(|f| std::cmp::Reverse(f.1));
            for (c, count) in all.into_iter().take(4) {
                let share = count as f32 / deaths as f32;
                k.words(pos2(right, y), LEFT, cause(c), text(18.0), SOFT);
                let bar = Rect::from_min_size(pos2(right + 206.0, y - 4.0), vec2(136.0, 8.0));
                k.ui.painter().rect_filled(bar, 4.0, faint(BONE, 0.15));
                k.ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2((136.0 * share).max(4.0), 8.0)), 4.0, BONE);
                k.words(pos2(end, y), RIGHT, whole_percent(share), bold(18.0), BONE);
                y += 26.0;
            }
            y += 16.0;
        }
        if let Some(p) = parent {
            let list = changes(&tree.lines[p].genes, &l.genes);
            if !list.is_empty() {
                k.words(pos2(right, y), LEFT, tr("Changed since its ancestor"), jost(24.0), BONE);
                y += 30.0;
                for (what, from, to) in list {
                    if y > k.size.y - 30.0 {
                        break;
                    }
                    k.words(pos2(right, y), LEFT, what, text(18.0), SOFT);
                    let r = k.words(pos2(end, y), RIGHT, to, bold(18.0), BONE);
                    k.icon(crate::ui::icons::RIGHT, pos2(r.left() - 15.0, y), 15.0, SOFT);
                    k.words(pos2(r.left() - 30.0, y), RIGHT, from, text(18.0), SOFT);
                    y += 26.0;
                }
            }
        }
        // What is left of the height tells how it does among the others, and how many there were.
        let mut spot = super::facts::Spot { x: right, wide: 400.0, y: y - 8.0 };
        if l.alive() && spot.y + 290.0 < k.size.y {
            spot.abilities(k, tree, &l.genes, KINDS[kind]);
        }
        if spot.y + 130.0 < k.size.y {
            spot.numbers(k, &folk, l.now, kind);
        }
        if l.alive() && k.act("visit", pos2(right - 90.0, 846.0 + low), crate::ui::icons::FOLLOW, tr("Visit one"), false).clicked() {
            if let Some(f) = fine.and_then(|m| m.pick(crate::census::Pick::Wish)).copied() {
                self.visit(f.slot, f.seed, 45.0);
                self.go(Page::World);
            }
        }
        // What can be made of it.
        let (film, poster) = {
            let y = 846.0 + low;
            let film = k.act("film", pos2(right - 90.0, y - 116.0), crate::ui::icons::FILM, tr("Evolution"), false).on_hover_text(tr("Watch it change from the first cell to today")).clicked();
            let poster = k.act("poster", pos2(right - 90.0, y - 232.0), crate::ui::icons::PICTURE, tr("Poster"), false).on_hover_text(tr("A glowing picture of it with its family, to keep")).clicked();
            (film, poster)
        };
        if film {
            return self.open_film(n);
        }
        if poster {
            self.menus.poster = n;
            return self.go(Page::Poster);
        }
        if let Some(name) = rename {
            self.menus.book.name = None;
            let tree = &mut self.live.as_mut().unwrap().world.tree;
            if !name.is_empty() && tree.lines.iter().any(|o| o.name() == name) && tree.lines[n].name() != name {
                self.tell(tr("Another species has this name already"), TROUBLE);
            } else if !name.is_empty() {
                tree.lines[n].rename(&name);
            }
        }
        if let Some(n) = go {
            self.open_species(n);
        }
    }

    /// Follows a cell, wherever it is.
    pub(super) fn visit(&mut self, slot: u32, seed: u32, zoom: f32) {
        let Some(live) = &mut self.live else { return };
        live.selected = Some((slot, seed));
        self.follow = true;
        self.goal = zoom;
        self.before = zoom;
        self.hold = None;
    }

    /// Lets a species sit for its portrait.
    fn sit(&mut self, n: usize) {
        let Some(line) = self.live.as_ref().and_then(|l| l.world.tree.lines.get(n)) else { return };
        self.pose(0, line.genes, n as u32 + 7);
    }
    /// Shows these genes in one of the two portraits.
    pub(super) fn pose(&mut self, which: usize, genes: Genes, seed: u32) {
        let mut p = self.menus.portraits[which].take().unwrap_or_else(|| portrait::Portrait::new(self.gfx.as_mut().unwrap()));
        p.sit(self.gfx.as_ref().unwrap(), genes, seed);
        p.scale = 1.0;
        self.menus.portraits[which] = Some(p);
    }

    /// Who eats whom: food at the bottom, and those that eat it above. Dots flow from the eaten to the eaters.
    fn food_web(&mut self, k: &mut Kit) {
        const EACH_ROW: usize = 7;
        let live = self.live.as_ref().unwrap();
        let (tree, tale) = (&live.world.tree, &live.world.tale);
        let mut alive: Vec<usize> = (0..tree.lines.len()).filter(|n| tree.lines[*n].now > 0).collect();
        alive.sort_by_key(|n| std::cmp::Reverse(tree.lines[*n].now));
        let row_of = |n: usize| match tree.lines[n].genes.kind {
            2 => 0,
            1 => 1,
            _ => 2,
        };
        let (top, low) = (250.0, k.size.y - 170.0);
        let mut spots: HashMap<u32, (Pos2, f32)> = HashMap::new();
        let mut hidden = 0;
        for row in 0..3 {
            let all: Vec<usize> = alive.iter().copied().filter(|n| row_of(*n) == row).collect();
            hidden += all.len().saturating_sub(EACH_ROW);
            let mut list: Vec<usize> = all.into_iter().take(EACH_ROW).collect();
            // In the order of their age, so nobody jumps around when the numbers change.
            list.sort_unstable();
            let step = (k.size.x - 280.0) / list.len().max(1) as f32;
            for (i, n) in list.iter().enumerate() {
                let r = 13.0 + 3.2 * (tree.lines[*n].now as f32).sqrt().min(180.0).powf(0.62);
                spots.insert(*n as u32, (pos2(140.0 + step * (i as f32 + 0.5), top + (low - top) * row as f32 / 2.0), r));
            }
        }
        k.words(pos2(100.0, 124.0), LEFT, tr("Dots flow from the eaten to their eaters. The larger they are, the more was eaten lately."), text(19.0), SOFT);
        if hidden > 0 {
            k.words(pos2(100.0, 150.0), LEFT, fill("Smaller species left out: {}", &[&hidden]), text(17.0), faint(SOFT, 0.8));
        }
        let mouse = k.mouse();
        let hot = spots.iter().find(|(_, (p, r))| mouse.is_some_and(|m| m.distance(*p) < r + 8.0)).map(|s| *s.0);
        let mut links: Vec<(u32, u32, f32)> = tale.web.iter().map(|(p, w)| (tale::unpair(*p), w[1])).filter(|((a, b), w)| *w > 0.5 && spots.contains_key(a) && spots.contains_key(b)).map(|((a, b), w)| (a, b, w)).collect();
        links.sort_by(|a, b| a.2.total_cmp(&b.2).then((a.0, a.1).cmp(&(b.0, b.1))));
        let most = links.last().map_or(1.0, |l| l.2);
        for (eater, prey, w) in &links {
            let ((a, ra), (b, rb)) = (spots[prey], spots[eater]);
            let on = hot.is_none_or(|h| h == *eater || h == *prey);
            if eater == prey {
                // Who eats its own kind gets a loop on its side.
                let mid = a + vec2(-ra, -ra) * 0.8;
                let points: Vec<Pos2> = (0..=24).map(|i| mid + vec2((i as f32 / 24.0 * TAU).cos(), (i as f32 / 24.0 * TAU).sin()) * (10.0 + ra * 0.3)).collect();
                let color = KINDS[tree.lines[*prey as usize].genes.kind as usize % 4];
                let share = (w / most).sqrt();
                k.line(points.clone(), 1.0 + 5.0 * share, faint(color, if on { 0.12 + 0.12 * share } else { 0.04 }));
                if on {
                    k.flow(&points, 1.4 + 2.2 * share, faint(color, 0.35 + 0.6 * share));
                }
                continue;
            }
            let share = (w / most).sqrt();
            let d = (b - a).normalized();
            // Bent a little, so lines between the same rows stay apart.
            let bend = vec2(-d.y, d.x) * (b.x - a.x).signum() * 22.0;
            let (from, to) = (a + d * (ra + 5.0), b - d * (rb + 7.0));
            let points: Vec<Pos2> = (0..=16).map(|i| i as f32 / 16.0).map(|t| from + (to - from) * t + bend * (4.0 * t * (1.0 - t))).collect();
            let color = KINDS[tree.lines[*prey as usize].genes.kind as usize % 4];
            k.line(points.clone(), 1.0 + 5.0 * share, faint(color, if on { 0.12 + 0.12 * share } else { 0.04 }));
            if on {
                k.flow(&points, 1.4 + 2.2 * share, faint(color, 0.35 + 0.6 * share));
            }
        }
        let mut go = None;
        for (n, (p, r)) in &spots {
            let l = &tree.lines[*n as usize];
            let color = KINDS[l.genes.kind as usize % 4];
            let on = hot.is_none_or(|h| h == *n || links.iter().any(|(a, b, _)| (*a == h && b == n) || (*b == h && a == n)));
            let a = k.press(("web", *n), Rect::from_center_size(*p, vec2(r * 2.0 + 12.0, r * 2.0 + 12.0)));
            k.glow(*p, vec2(r * 1.7, r * 1.7), faint(color, if on { 0.35 } else { 0.1 }), Color32::TRANSPARENT);
            k.dot(*p, *r, faint(INK, 0.9));
            k.dot(*p, *r, faint(color, if on { 0.4 } else { 0.12 }));
            k.ring(*p, *r, if a.hovered() { 3.5 } else { 2.0 }, faint(color, if on { 1.0 } else { 0.35 }));
            let bright = if on { 1.0 } else { 0.35 };
            // Where no line runs: above the hunters, beside the grazers and below the rest.
            let (name, count, side) = match row_of(*n as usize) {
                0 => (vec2(0.0, -r - 36.0), vec2(0.0, -r - 16.0), MID),
                1 => (vec2(r + 14.0, -10.0), vec2(r + 14.0, 11.0), LEFT),
                _ => (vec2(0.0, r + 18.0), vec2(0.0, r + 38.0), MID),
            };
            k.words(*p + name, side, l.name(), italic(18.0), faint(BONE, bright));
            let group = tale.group(tree, *n as usize).name();
            k.words(*p + count, side, format!("{}, {}", thousands(l.now), tr(group)), bold(16.0), faint(SOFT, bright));
            if a.clicked() {
                go = Some(*n as usize);
            }
        }
        if links.is_empty() {
            k.note(pos2(k.size.x / 2.0, (top + low) / 2.0 + 90.0), tr("Nobody has eaten anybody since this world was opened."), SOFT);
        }
        if let Some(n) = go {
            self.open_species(n);
        }
    }

    fn stories(&mut self, k: &mut Kit) {
        let live = self.live.as_ref().unwrap();
        let (tree, tale) = (&live.world.tree, &live.world.tale);
        if tale.lives.is_empty() {
            k.lines(pos2(100.0, 150.0), 620.0, tr("Click a cell, and its story begins: what it eats, whom it escapes, its children and how it dies."), text(21.0), SOFT, Align::Min);
            return;
        }
        let kept = |n: usize| tale.marks.contains(&Mark::Cell(n));
        let mut list: Vec<usize> = (0..tale.lives.len()).rev().collect();
        list.sort_by_key(|n| (!kept(*n), tale.lives[*n].over));
        let mut chosen = self.menus.book.life.filter(|n| *n < tale.lives.len()).unwrap_or(list[0]);
        let area = Rect::from_min_max(pos2(90.0, 130.0), pos2(450.0, k.size.y - 30.0));
        const ROW: f32 = 52.0;
        k.ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical().id_salt("stories").auto_shrink([false, false]).show(ui, |ui| {
                for n in &list {
                    let (r, a) = ui.allocate_exact_size(vec2(area.width() - 14.0, ROW), egui::Sense::click());
                    let a = a.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let l = &tale.lives[*n];
                    let (name, kind) = tree.lines.get(l.line as usize).map_or(("?", 3), |s| (s.name(), s.genes.kind as usize % 4));
                    let on = chosen == *n;
                    if on || a.hovered() {
                        ui.painter().rect_filled(r.shrink(2.0), ROW / 2.0, faint(BONE, if on { 0.18 } else { 0.09 }));
                    }
                    let dot = pos2(r.left() + 24.0, r.center().y);
                    if l.over {
                        ui.painter().circle_stroke(dot, 6.0, egui::Stroke::new(2.0, faint(KINDS[kind], 0.7)));
                    } else {
                        ui.painter().circle_filled(dot, 7.0, KINDS[kind]);
                    }
                    ui.painter().text(pos2(r.left() + 44.0, r.center().y - 10.0), LEFT, name, italic(20.0), BONE);
                    let state = match (l.over, kept(*n)) {
                        (true, _) => tr("died"),
                        (_, true) => tr("marked"),
                        _ => tr("alive"),
                    };
                    ui.painter().text(pos2(r.left() + 44.0, r.center().y + 12.0), LEFT, fill("Generation {}, {}", &[&thousands(l.generation), &state]), text(16.0), SOFT);
                    if a.clicked() {
                        chosen = *n;
                    }
                }
            });
        });
        self.menus.book.life = Some(chosen);
        let life = tale.lives[chosen].clone();
        let line = life.line as usize;
        let Some(species) = tree.lines.get(line) else { return };
        let left = 540.0;
        let kind = species.genes.kind as usize % 4;
        let name = species.name().to_string();
        let r = k.words(pos2(left, 146.0), LEFT, &name, italic(44.0), BONE);
        k.dot(pos2(left + 7.0, 196.0), 6.0, KINDS[kind]);
        k.words(pos2(left + 22.0, 196.0), LEFT, summary(&life), text(20.0), BONE);
        if k.quiet("its species", pos2(r.right() + 28.0, 150.0), LEFT, tr("Its species"), 18.0, SOFT).clicked() {
            return self.open_species(line);
        }
        let genes = life.body.as_ref().and_then(|b| b.genes()).unwrap_or(species.genes);
        let end = tell_story(k, tree, &life, pos2(left, 250.0), k.size.y - 60.0);
        let mut spot = super::facts::Spot { x: left + 8.0, wide: 520.0, y: end + 40.0 };
        if spot.y + 290.0 < k.size.y {
            spot.abilities(k, tree, &genes, KINDS[kind]);
        }
        if let Some(f) = tale.folks.get(line).filter(|_| spot.y + 220.0 < k.size.y) {
            spot.sums(k, f, species.peak);
        }
        self.sit(line);
        if let Some(p) = &self.menus.portraits[0] {
            p.show(k, pos2(k.size.x - 300.0, 420.0 + (k.size.y - LEAST.y) * 0.4), 215.0);
        }
        if !life.over && k.act("visit story", pos2(k.size.x - 300.0, 730.0 + (k.size.y - LEAST.y) * 0.4), crate::ui::icons::FOLLOW, tr("Go to it"), false).clicked() {
            self.visit(life.slot, life.seed, 45.0);
            self.go(Page::World);
        }
    }
}

/// The largest differences between two sets of genes: what, before and after.
pub fn changes(a: &Genes, b: &Genes) -> Vec<(&'static str, String, String)> {
    let mut all: Vec<(f32, &'static str, String, String)> = (0..PARTS).map(|n| ((a.want[n] - b.want[n]).abs(), tr(ORGANELLES[n]), fine_percent(a.want[n]), fine_percent(b.want[n]))).collect();
    all.push(((a.size / b.size.max(1.0)).ln().abs() * 0.3, tr("Size"), format!("{:.0}", a.size), format!("{:.0}", b.size)));
    if a.kind != b.kind {
        all.push((9.0, tr("Way of life"), tr(Group::likely(a).name()).into(), tr(Group::likely(b).name()).into()));
    }
    if Type::of(a) != Type::of(b) {
        all.push((8.0, tr("Type"), tr(Type::of(a).name()).into(), tr(Type::of(b).name()).into()));
    }
    // A new version of a part counts more than one that only grew or shrank.
    all.extend(crate::parts::VERSIONS.iter().map(|v| (v, (v.of)(a), (v.of)(b))).filter(|(_, x, y)| (x - y).abs() > 0.1).map(|(v, x, y)| ((x - y).abs() * if x.min(y) < 0.05 { 0.4 } else { 0.15 }, tr(v.name), crate::app::cell::percent(x), crate::app::cell::percent(y))));
    all.retain(|c| c.0 > 0.012);
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.into_iter().take(5).map(|c| (c.1, c.2, c.3)).collect()
}

/// A life in one line.
pub fn summary(l: &Life) -> String {
    fill("Divided {}×, swallowed {}, got away {}×", &[&l.count(tale::SPLIT), &l.count(tale::ATE), &l.count(tale::ESCAPED)])
}

/// The moments of a life along a line, the newest on top. Returns where the text ends.
pub fn tell_story(k: &Kit, tree: &Tree, l: &Life, at: Pos2, low: f32) -> f32 {
    const ROW: f32 = 33.0;
    let mut rows: Vec<(f64, String, Color32, bool)> = l
        .moments
        .iter()
        .rev()
        .map(|m| {
            let other = m.who.and_then(|w| tree.lines.get(w as usize)).map(|w| KINDS[w.genes.kind as usize % 4]);
            let end = tale::deadly(m.what);
            (m.age, tell_moment(tree, m), other.unwrap_or(if end { TROUBLE } else { BONE }), end || matches!(m.what, tale::SPLIT | tale::JOINED))
        })
        .collect();
    rows.push((l.since, tr("You first looked at it").into(), SOFT, false));
    let room = (((low - at.y) / ROW) as usize).max(3);
    let cut = rows.len().saturating_sub(room);
    if cut > 0 {
        // The beginning stays, and the end too.
        rows.drain(room - 2..rows.len() - 1);
        rows.insert(room - 2, (f64::NAN, fill("and {} more moments", &[&(cut + 1)]), SOFT, false));
    }
    let x = at.x + 98.0;
    let last = at.y + ROW * (rows.len() - 1) as f32;
    k.line(vec![pos2(x, at.y), pos2(x, last)], 1.5, faint(BONE, 0.35));
    for (i, (age, t, color, big)) in rows.into_iter().enumerate() {
        let y = at.y + ROW * i as f32;
        if age.is_finite() {
            k.words(pos2(x - 22.0, y), RIGHT, clock(age), text(17.0), SOFT);
            k.dot(pos2(x, y), if big { 7.5 } else { 5.0 }, color);
        }
        let font = if big { jost_medium(20.0) } else { text(20.0) };
        // Beside a cell, long lines reach into it.
        let back = Rect::from_min_size(pos2(x + 14.0, y - 15.0), vec2(k.wide(&t, font.clone()) + 16.0, 30.0));
        k.ui.painter().rect_filled(back, 12.0, faint(INK, 0.72));
        k.words(pos2(x + 22.0, y), LEFT, t, font, if age.is_finite() { BONE } else { SOFT });
    }
    last
}
