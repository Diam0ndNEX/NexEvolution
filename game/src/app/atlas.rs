//! The page of the field book with all places of the sea: a map, who lives where, what happened there, and two places
//! side by side.
use super::*;
use crate::atlas::{places, Kind, Place};
use crate::census::{Here, PARTS_OF_SEA};
use crate::lang::{cells, thousands};
use crate::ui::{bold, faint, icons, icons::Icon, italic, jost, pale, text, BONE, GOLD, KINDS, LEFT, RIGHT, SOFT};
use egui::{pos2, vec2, Align, Mesh, Pos2, Rect};

#[derive(Default)]
pub struct Atlas {
    /// All places, and the sea they belong to.
    pub all: Vec<Place>,
    of: Option<(u32, [u32; 2], usize)>,
    pub chosen: usize,
    /// The place it is compared with.
    pub with: Option<usize>,
    /// The next click chooses that one.
    picking: bool,
    /// A picture of the ground, and the age of the world in it.
    map: Option<(f64, egui::TextureHandle)>,
}

/// What a place is called, with its own name.
pub(super) fn title(p: &Place) -> String {
    let n = &p.name;
    match p.kind {
        Kind::Basin => fill("{} Basin", &[n]),
        Kind::Mountain => fill("{} Mountains", &[n]),
        Kind::Volcano => fill("Mount {}", &[n]),
        Kind::Vents => fill("{} Vents", &[n]),
        Kind::Ice => fill("{} Ice", &[n]),
        Kind::Reactor => fill("{} Reactor", &[n]),
        Kind::Seep => fill("{} Seep", &[n]),
        Kind::Lagoon => fill("{} Lagoon", &[n]),
        Kind::Land(1) => fill("{} Islands", &[n]),
        Kind::Land(2) => fill("{} Trench", &[n]),
        Kind::Land(3) => fill("{} Hidden Sea", &[n]),
        Kind::Land(4) => fill("{} Glowing Caves", &[n]),
        Kind::Land(6) => fill("{} Reefs", &[n]),
        Kind::Land(8) => fill("{} Lost City", &[n]),
        Kind::Land(9) => fill("{} Atoll", &[n]),
        Kind::Land(10) => fill("{} Kelp Forest", &[n]),
        Kind::Land(11) => fill("{} Blue Hole", &[n]),
        Kind::Land(12) => fill("{} River of Brine", &[n]),
        Kind::Land(13) => fill("{} Crater", &[n]),
        Kind::Land(_) => fill("{} Pillars", &[n]),
    }
}
fn about(p: &Place) -> &'static str {
    match p.kind {
        Kind::Basin => tr("A part of the open sea. Life in it can go its own way"),
        Kind::Mountain => tr("Rock from the seabed to the surface, with a narrow way through that earthquakes can move"),
        Kind::Volcano => tr(crate::land::ABOUT_LANDS[5]),
        Kind::Vents => tr("Hot water full of minerals. Vents go out, and others open nearby"),
        Kind::Ice => tr("The ice moves, grows and shrinks. Below it, it is dark and cold"),
        Kind::Reactor => tr("Ore in the rock heats itself. It warms the water and breaks DNA"),
        Kind::Seep => tr("Cold water full of methane bubbles out of the seabed. Some microbes live from it"),
        Kind::Lagoon => tr("A shallow shelf by the shore: a river, tide pools, and a calm lagoon behind a rim of rock"),
        Kind::Land(n) => tr(if n < 8 { crate::land::ABOUT_LANDS[n] } else { crate::land::ABOUT_WONDERS[(n - 8) % 6] }),
    }
}
pub(super) fn sign(p: &Place) -> (Icon, Color32) {
    match p.kind {
        Kind::Basin => (icons::SEA, Color32::from_rgb(120, 200, 226)),
        Kind::Mountain => (icons::ROCK, Color32::from_rgb(186, 176, 166)),
        Kind::Volcano | Kind::Vents => (icons::VENT, Color32::from_rgb(246, 130, 86)),
        Kind::Ice => (icons::ICE, Color32::from_rgb(170, 214, 240)),
        Kind::Reactor => (icons::HEAT, Color32::from_rgb(190, 236, 110)),
        Kind::Seep => (icons::DROP, Color32::from_rgb(150, 190, 180)),
        Kind::Lagoon => (icons::SEA, Color32::from_rgb(140, 226, 196)),
        Kind::Land(_) => (icons::AREA, GOLD),
    }
}

/// One line of the comparison: what it is, its value as a number, and in words.
type Row = (&'static str, f32, String);
fn rows(h: &Here, species: usize) -> Vec<Row> {
    let n = h.cells().max(1) as f32;
    let water = h.patches.max(1) as f32;
    let living = h.cells() > 0;
    let or = |v: String| if living { v } else { "–".into() };
    // Every sixteenth patch was tasted, and a patch is two units wide.
    let crowd = h.cells() as f32 / (water * 16.0) * 1000.0;
    vec![
        (tr("Cells"), h.cells() as f32, thousands(h.cells())),
        (tr("Cells in 1,000 patches of water"), crowd, thousands(crowd.round() as u32)),
        (tr("Species"), species as f32, species.to_string()),
        (tr("Size"), h.size as f32 / n, or(thousands((h.size as f32 / n).round() as u32))),
        (tr("Energy"), h.energy as f32 / n / 1000.0, or(cell::percent(h.energy as f32 / n / 1000.0))),
        (tr("Warmth"), h.heat as f32 / water, format!("{:.1}°", h.heat as f32 / water / 50.0)),
        (tr("Oxygen"), h.oxygen as f32 / water, thousands((h.oxygen as f32 / water).round() as u32)),
    ]
}

impl App {
    /// All places of this sea, in the order of the atlas.
    pub(super) fn named_places(&mut self) -> &[Place] {
        let a = &mut self.menus.atlas;
        if let Some(l) = &self.live {
            let w = &l.world;
            let of = (w.recipe.seed, w.water_size(), w.sites.passes.len());
            if a.of != Some(of) {
                let [wide, high] = of.1.map(|n| n as usize);
                *a = Atlas { all: places(of.0, &w.sites, &w.places, wide, high), of: Some(of), ..Default::default() };
            }
        }
        &a.all
    }

    /// The ground as a small picture. It is drawn anew when the world has changed for a while.
    fn sea_picture(&mut self, k: &Kit) -> Option<egui::TextureHandle> {
        let w = &self.live.as_ref()?.world;
        let age = w.age();
        let a = &mut self.menus.atlas;
        if a.map.as_ref().is_none_or(|m| (m.0 - age).abs() > 20.0) {
            let [ww, wh] = w.water_size().map(|n| n as usize);
            let (pw, ph) = (900.min(ww), (900.min(ww) * wh / ww).max(1));
            let pixels = (0..pw * ph).map(|i| {
                let v = (i / pw) as f32 / ph as f32;
                let g = w.land[i / pw * wh / ph * ww + i % pw * ww / pw];
                let tint = |c: [f32; 3], light: f32| Color32::from_rgb((c[0] * light) as u8, (c[1] * light) as u8, (c[2] * light) as u8);
                if g >> 28 & 1 == 1 {
                    return tint([92.0, 86.0, 82.0], 1.0 - 0.45 * v);
                }
                // Shallows, deep, vents, ice, brine and caves.
                let c = [[34.0, 104.0, 128.0], [54.0, 140.0, 140.0], [22.0, 66.0, 100.0], [112.0, 74.0, 70.0], [150.0, 190.0, 210.0], [108.0, 112.0, 74.0], [52.0, 66.0, 104.0]][(g >> 24 & 7) as usize % 7];
                tint(c, 1.05 - 0.75 * v)
            }).collect();
            let image = egui::ColorImage::new([pw, ph], pixels);
            match &mut a.map {
                Some((at, t)) => {
                    t.set(image, egui::TextureOptions::LINEAR);
                    *at = age;
                }
                None => a.map = Some((age, k.ui.ctx().load_texture("atlas", image, egui::TextureOptions::LINEAR))),
            }
        }
        a.map.as_ref().map(|m| m.1.clone())
    }

    pub(super) fn atlas(&mut self, k: &mut Kit) {
        let all = self.named_places().to_vec();
        if all.is_empty() {
            return;
        }
        let picture = self.sea_picture(k);
        let a = &mut self.menus.atlas;
        a.chosen = a.chosen.min(all.len() - 1);
        a.with = a.with.filter(|n| *n < all.len() && *n != a.chosen);
        let (chosen, with, picking) = (a.chosen, a.with, a.picking);
        let live = self.live.as_ref().unwrap();
        let none = Vec::new();
        let parts = live.look.as_ref().map_or(&none, |l| &l.parts);
        let side = k.size.x - 540.0;
        let (mut pick, mut go) = (None, None);

        // ---- the map ----
        let size = live.world.size;
        let wide = side - 40.0 - 96.0;
        let high = (wide * size[1] / size[0]).min(k.size.y * 0.44);
        let map = Rect::from_min_size(pos2(96.0, 124.0), vec2(wide, high));
        if let Some(t) = &picture {
            k.ui.painter().add(egui::epaint::RectShape::filled(map, 14.0, Color32::WHITE).with_texture(t.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
        }
        let spot = |p: [f32; 2]| map.min + vec2(p[0].rem_euclid(1.0) * map.width(), p[1] * map.height());
        // Who lives where, as dots that grow with the crowd.
        let most = parts.iter().map(|p| p.cells()).max().unwrap_or(0).max(8) as f32;
        let each = vec2(map.width() / PARTS_OF_SEA[0] as f32, map.height() / PARTS_OF_SEA[1] as f32);
        for (i, p) in parts.iter().enumerate().filter(|p| p.1.cells() > 0) {
            let at = map.min + vec2(((i % PARTS_OF_SEA[0]) as f32 + 0.5) * each.x, ((i / PARTS_OF_SEA[0]) as f32 + 0.5) * each.y);
            // One slice for each kind of life.
            let r = (p.cells() as f32 / most).sqrt() * each.x.min(each.y) * 0.5;
            pie(k, at, r.max(1.5), &p.kinds.map(|n| n as f32));
        }
        for (n, color) in [(Some(chosen), BONE), (with, GOLD)] {
            let Some(p) = n.and_then(|n| all.get(n)) else { continue };
            // A place on the edge of the map goes on at the other side.
            for off in [-1.0, 0.0, 1.0] {
                let (from, to) = ((p.wide[0] + off).max(0.0), (p.wide[1] + off).min(1.0));
                if to > from {
                    let r = Rect::from_min_max(map.min + vec2(from * map.width(), p.deep[0] * map.height()), map.min + vec2(to * map.width(), p.deep[1] * map.height()));
                    k.ui.painter().rect(r, 8.0, faint(color, 0.07), egui::Stroke::new(2.0, faint(color, 0.8)), egui::StrokeKind::Inside);
                }
            }
        }
        for (n, p) in all.iter().enumerate() {
            let on = n == chosen || Some(n) == with;
            let at = spot(p.at).clamp(map.min + vec2(14.0, 14.0), map.max - vec2(14.0, 14.0));
            let (icon, color) = sign(p);
            let r = k.press(("atlas pin", n), Rect::from_center_size(at, vec2(28.0, 28.0))).on_hover_text(title(p));
            k.dot(at, if r.hovered() { 15.0 } else { 13.0 }, if on { BONE } else { faint(INK, 0.8) });
            k.icon(icon, at, 16.0, if on { INK } else { color });
            if r.clicked() {
                pick = Some(n);
            }
        }

        // ---- the list ----
        let top = map.bottom() + 20.0;
        let area = Rect::from_min_max(pos2(90.0, top), pos2(side - 30.0, k.size.y - 24.0));
        k.scroll("atlas list", area, |k, r| {
            const ROW: f32 = 50.0;
            let columns = ((r.width() / 250.0) as usize).max(1);
            let each = (r.width() - 8.0 * (columns - 1) as f32) / columns as f32;
            for (n, p) in all.iter().enumerate() {
                let b = Rect::from_min_size(pos2(r.left() + (each + 8.0) * (n % columns) as f32, r.top() + (ROW + 6.0) * (n / columns) as f32), vec2(each, ROW));
                let (a, ink) = k.row(("atlas", n), b, n == chosen || Some(n) == with);
                let (icon, color) = sign(p);
                k.icon(icon, pos2(b.left() + 24.0, b.center().y), 24.0, if ink == BONE { color } else { ink });
                k.fitted(pos2(b.left() + 46.0, b.center().y - 9.0), LEFT, &title(p), 18.0, each - 58.0, ink);
                k.plain(pos2(b.left() + 46.0, b.center().y + 13.0), LEFT, cells(p.sum(parts).cells()), text(15.0), if ink == BONE { SOFT } else { faint(ink, 0.75) });
                if a.clicked() {
                    pick = Some(n);
                }
            }
            r.top() + (ROW + 6.0) * all.len().div_ceil(columns) as f32
        });

        // ---- one place, or two ----
        let tree = &live.world.tree;
        let range = |n: usize| live.world.tale.folks.get(n).map(|f| f.range);
        let p = &all[chosen];
        let end = k.size.x - 56.0;
        let (sum, home) = (p.sum(parts), p.residents(tree, range));
        let mut y = 146.0;
        let r = k.fitted(pos2(side, y), LEFT, &title(p), 34.0, end - side - 60.0, BONE);
        if k.small("atlas go", pos2(end - 20.0, y), 20.0, icons::FOLLOW, false, tr("Show it in the world")).clicked() {
            go = Some(p.at);
        }
        y = r.bottom() + 8.0;
        let other = with.map(|n| &all[n]);
        if let Some(o) = other {
            let r = k.fitted(pos2(side, y + 14.0), LEFT, &fill("compared with {}", &[&title(o)]), 20.0, end - side - 60.0, GOLD);
            y = r.bottom() + 16.0;
        } else {
            y = k.lines(pos2(side, y), end - side, about(p), text(17.0), SOFT, Align::Min).bottom() + 14.0;
        }
        let words = if picking { tr("Now choose the other place") } else if with.is_some() { tr("Stop comparing") } else { tr("Compare with another place") };
        let b = Rect::from_min_size(pos2(side, y), vec2(k.need(true, words), 40.0));
        let compare = k.button("atlas compare", b, Some(if with.is_some() { icons::CLOSE } else { icons::GROUP }), words, picking).clicked();
        y += 62.0;
        let theirs = other.map(|o| (o.sum(parts), o.residents(tree, range)));
        let (mine, more) = (rows(&sum, home.len()), theirs.as_ref().map(|t| rows(&t.0, t.1.len())));
        if live.look.is_none() {
            k.plain(pos2(side, y), LEFT, tr("Counting the cells …"), text(18.0), SOFT);
            y += 30.0;
        }
        for (n, (what, v, words)) in mine.iter().enumerate() {
            k.fitted(pos2(side, y), LEFT, what, 18.0, end - side - 220.0, SOFT);
            match more.as_ref().map(|m| &m[n]) {
                // The higher one is bright.
                Some(o) => {
                    k.plain(pos2(end - 110.0, y), RIGHT, words, bold(18.0), if *v >= o.1 { BONE } else { SOFT });
                    k.plain(pos2(end, y), RIGHT, &o.2, bold(18.0), if o.1 >= *v { GOLD } else { faint(GOLD, 0.6) });
                }
                None => drop(k.plain(pos2(end, y), RIGHT, words, bold(18.0), BONE)),
            }
            y += 27.0;
        }
        y += 6.0;
        for (h, color) in [Some((&sum, BONE)), theirs.as_ref().map(|t| (&t.0, GOLD))].into_iter().flatten() {
            let bar = Rect::from_min_size(pos2(side, y), vec2(end - side, 12.0));
            k.ui.painter().rect_filled(bar, 6.0, pale(0.1));
            let all = h.cells().max(1) as f32;
            let mut x = bar.left();
            for (kind, n) in h.kinds.iter().enumerate() {
                let w = bar.width() * *n as f32 / all;
                k.ui.painter().rect_filled(Rect::from_min_size(pos2(x, y), vec2(w, 12.0)), 0.0, KINDS[kind]);
                x += w;
            }
            if theirs.is_some() {
                k.dot(pos2(side - 14.0, y + 6.0), 4.0, color);
            }
            y += 20.0;
        }
        y += 18.0;
        // Who lives here. With two places, first of all what they share.
        let (heading, list): (String, Vec<usize>) = match &theirs {
            Some((_, t)) => {
                let both: Vec<usize> = home.iter().copied().filter(|n| t.contains(n)).collect();
                (fill("Species that live in both: {}", &[&both.len()]), both)
            }
            None => (tr("Who lives here").to_string(), home),
        };
        k.plain(pos2(side, y), LEFT, heading, jost(23.0), BONE);
        y += 30.0;
        let mut species = None;
        for n in list.iter().take(if k.size.y < 1060.0 { 4 } else { 7 }) {
            let l = &tree.lines[*n];
            k.dot(pos2(side + 7.0, y), 5.0, KINDS[l.genes.kind as usize % 4]);
            if k.quiet(("atlas species", *n), pos2(side + 22.0, y), LEFT, l.name(), 19.0, BONE).clicked() {
                species = Some(*n);
            }
            k.plain(pos2(end, y), RIGHT, tr(live.world.tale.group(tree, *n).name()), text(16.0), SOFT);
            y += 27.0;
        }
        if list.is_empty() {
            k.plain(pos2(side, y), LEFT, if theirs.is_some() { tr("No species lives in both") } else { tr("Nobody was seen here") }, italic(18.0), SOFT);
            y += 27.0;
        }
        y += 18.0;
        k.plain(pos2(side, y), LEFT, tr("What happened here"), jost(23.0), BONE);
        y += 20.0;
        let events = p.history(&tree.events);
        for e in &events {
            if y > k.size.y - 60.0 {
                break;
            }
            let line = tell(tree, e);
            k.dot(pos2(side + 7.0, y + 13.0), 5.0, super::nature::deed_color(e.what));
            y = k.lines(pos2(side + 22.0, y), end - side - 22.0, line, text(17.0), SOFT, Align::Min).bottom() + 6.0;
        }
        if events.is_empty() {
            k.plain(pos2(side, y + 12.0), LEFT, tr("Nothing worth telling yet"), italic(18.0), SOFT);
        }

        // Below that, what those who live here live from.
        let mut spot = super::facts::Spot { x: side, wide: end - side, y: y + 24.0 };
        if spot.y + 190.0 < k.size.y {
            let mut diet = [0.0; 8];
            for (l, f) in list.iter().filter_map(|n| Some((&tree.lines[*n], live.world.tale.folks.get(*n)?))) {
                diet.iter_mut().zip(&f.diet).for_each(|(s, d)| *s += d * l.now as f32);
            }
            spot.diet(k, tr("What its species live from"), &diet);
        }

        let a = &mut self.menus.atlas;
        if compare {
            (a.picking, a.with) = (with.is_none() && !picking, None);
        }
        if let Some(n) = pick {
            if picking {
                (a.picking, a.with) = (false, Some(n));
            } else {
                a.chosen = n;
            }
        }
        if let Some(at) = go {
            self.go_to(at);
        }
        if let Some(n) = species {
            self.open_species(n);
        }
    }
}

/// A small disc with a slice for each number.
fn pie(k: &Kit, at: Pos2, r: f32, parts: &[f32; 4]) {
    let all: f32 = parts.iter().sum();
    let mut from = -std::f32::consts::FRAC_PI_2;
    let mut m = Mesh::default();
    for (kind, p) in parts.iter().enumerate().filter(|p| *p.1 > 0.0) {
        let to = from + std::f32::consts::TAU * p / all;
        let steps = ((to - from) / 0.5).ceil() as u32;
        let first = m.vertices.len() as u32;
        let color = faint(KINDS[kind], 0.75);
        m.colored_vertex(at, color);
        for n in 0..=steps {
            m.colored_vertex(at + crate::ui::way(from + (to - from) * n as f32 / steps as f32) * r, color);
            if n > 0 {
                m.add_triangle(first, first + n, first + n + 1);
            }
        }
        from = to;
    }
    k.add(m);
}
