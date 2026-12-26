//! Following the life of the chosen cell, and the player's marks: favourite cells and places, one click away.
use super::*;
use crate::tale::{self, Mark, MARKS};
use crate::ui::{bold, faint, icons, italic, text, BONE, KINDS, MID, RIGHT, SOFT};
use egui::{pos2, vec2, Pos2, Rect};

/// Writes down what happens to the chosen cell, as far as it can be seen from outside.
pub fn follow_life(live: &mut Live, queue: &wgpu::Queue, close: &Closeup) {
    let c = &close.cell;
    let age = live.world.age();
    let Some(line) = live.world.tree.lines.iter().position(|l| l.slot == c.species) else { return };
    let tale = &mut live.world.tale;
    let n = match tale.lives.iter().position(|l| !l.over && l.seed == c.seed) {
        Some(n) => n,
        // It has just divided, and the news of that is still on its way.
        None if tale.lives.iter().any(|l| !l.over && l.slot == close.slot && l.seed == c.parent) => return,
        None => {
            (live.fear, live.resting) = (None, None);
            tale.watch(c.seed, close.slot, line as u32, age, c.generation)
        }
    };
    tale.lives[n].line = line as u32;
    let body = c.body().max(1) as f32;
    tale.lives[n].body = Some(tale::Body { genes: bytemuck::bytes_of(&close.genes).to_vec(), org: c.org.to_vec(), health: c.health.clamp(0.0, 1.0), energy: (c.atp / (body * 1.2)).clamp(0.0, 1.0), age: c.age });
    // An enemy ahead or to one side, which goes away again without a meal.
    let enemy = close.signals.get(9).copied().unwrap_or(0.0).max(close.signals.get(8).copied().unwrap_or(0.0).abs());
    match live.fear {
        None if enemy > 0.5 => live.fear = Some(age),
        Some(since) if enemy < 0.12 => {
            live.fear = None;
            if age - since > 1.5 {
                tale.note(n, age, tale::ESCAPED);
            }
        }
        _ => {}
    }
    let rests = c.rest > 0.0;
    match live.resting {
        Some((seed, before)) if seed == c.seed && before != rests => tale.note(n, age, if rests { tale::RESTED } else { tale::WOKE }),
        _ => {}
    }
    live.resting = Some((c.seed, rests));
    live.world.watch(queue, n);
    pet::keep_up(live, queue, close, line as u32);
}

/// What a buoy measures right now.
fn readings(v: &[f32; tale::PROBES]) -> String {
    fill("{}°, oxygen {}, ammonium {}, {} cells", &[&crate::lang::tenths(v[1]), &(v[2].round() as u32), &(v[4].round() as u32), &(v[0] as u32)])
}

impl App {
    /// The buoys in the water: a float with its number, on a line to a weight below.
    pub(super) fn buoys(&mut self, k: &mut Kit) {
        let (Some(g), Some(live)) = (&self.gfx, &self.live) else { return };
        let wide = live.world.size[0];
        for (n, b) in live.world.tale.buoys.iter().enumerate().filter_map(|(n, b)| Some((n, b.as_ref()?))) {
            let mut d = b.at[0] - self.center[0];
            d -= wide * (d / wide).round();
            let foot = k.mid() + vec2(d, b.at[1] - self.center[1]) * self.zoom / g.point();
            // It rocks in the swell.
            let top = foot - vec2(3.0 * (k.time * 0.9 + n as f32).sin(), 26.0);
            if !k.whole().expand(40.0).contains(foot) {
                continue;
            }
            k.line(vec![foot, top], 1.5, faint(BONE, 0.7));
            k.dot(foot, 3.0, BONE);
            k.dot(top, 11.0, INK);
            k.ring(top, 11.0, 2.0, stats::own_color(n));
            k.words(top, MID, (n + 1).to_string(), bold(14.0), BONE);
        }
    }
    /// The imprints of species that died out, in the rock. A click opens the page of the species.
    pub(super) fn fossils(&mut self, k: &mut Kit) {
        let (Some(g), Some(live)) = (&self.gfx, &self.live) else { return };
        let zoom = self.zoom / g.point();
        // From afar they are too small to see.
        if zoom < 1.6 {
            return;
        }
        let w = &live.world;
        let (wide, mid) = (w.size[0], k.mid());
        let mut open = None;
        for f in crate::fossils::fossils(&w.tree, &w.land, w.water_size()[0] as usize, w.age()) {
            let mut d = f.at[0] - self.center[0];
            d -= wide * (d / wide).round();
            let at = mid + vec2(d, f.at[1] - self.center[1]) * zoom;
            let r = f.size * zoom;
            if !k.whole().expand(r).contains(at) {
                continue;
            }
            let l = &w.tree.lines[f.line];
            let a = k.press(("fossil", f.line), Rect::from_center_size(at, vec2(r, r) * 1.7));
            let form = l.genes.form;
            // The outline of its body, as it was at rest.
            let edge = |t: f32, share: f32| {
                let arms = [2.0, 3.0, 4.0][((form[2] * 3.0) as usize).min(2)];
                let r = r * 0.72 * share * (1.0 + 0.34 * form[0] * (2.0 * t).cos() + 0.24 * form[1] * (arms * t).cos() + 0.1 * form[3] * (3.0 * t).sin());
                let p = crate::ui::way(t + f.angle) * r;
                at + p
            };
            let ring = |share: f32, shift: f32| -> Vec<Pos2> { (0..=40).map(|n| edge(n as f32 / 40.0 * std::f32::consts::TAU, share) + vec2(shift, shift)).collect() };
            let warm = if a.hovered() { 1.0 } else { 0.0 };
            let (dark, pale) = (Color32::from_rgba_unmultiplied(8, 7, 8, 150), Color32::from_rgba_unmultiplied(206, 188, 156, 150 + (90.0 * warm) as u8));
            let thin = (r * 0.05).clamp(0.8, 4.0);
            // Pressed into the stone: dark above, lit below.
            for share in [1.0, 0.8] {
                k.line(ring(share, -thin * 0.6), thin * 1.3, dark);
                k.line(ring(share, thin * 0.3), thin, if share == 1.0 { pale } else { faint(pale, 0.45) });
            }
            for n in 0..14 {
                let t = n as f32 / 14.0 * std::f32::consts::TAU;
                k.line(vec![edge(t, 0.34), edge(t + 0.12, 0.74)], thin * 0.8, faint(pale, 0.5));
            }
            k.line(ring(0.3, 0.0), thin, faint(pale, 0.8));
            // Its tail, if it had flagella.
            if l.genes.want[20] > 0.01 {
                let tail = (0..=16).map(|n| { let s = n as f32 / 16.0; let p = edge(std::f32::consts::PI, 1.0 + 0.9 * s); p + crate::ui::way(f.angle + std::f32::consts::FRAC_PI_2) * (s * 9.0).sin() * r * 0.1 }).collect();
                k.line(tail, thin, faint(pale, 0.8));
            }
            if a.hovered() {
                let day = |t: f64| (t / crate::world::DAY) as u32 + 1;
                let low = at + vec2(0.0, r * 0.9 + 16.0);
                k.words(low, MID, l.name(), italic(20.0), BONE);
                k.words(low + vec2(0.0, 22.0), MID, fill("A fossil. It lived from day {} to day {}", &[&day(l.born), &day(l.ended)]), text(15.0), SOFT);
            }
            if a.clicked() {
                open = Some(f.line);
            }
        }
        if let Some(line) = open {
            self.open_species(line);
        }
    }
    /// Marks the chosen cell, or this place if none is chosen.
    pub(super) fn mark_here(&mut self) {
        let Some(live) = &mut self.live else { return };
        let cell = live.looked_at.as_ref().filter(|_| live.selected.is_some()).map(|l| l.cell.seed);
        let tale = &mut live.world.tale;
        let new = match cell.and_then(|s| tale.lives.iter().position(|l| !l.over && l.seed == s)) {
            Some(n) => Mark::Cell(n),
            None => Mark::Place { at: self.center, zoom: self.goal },
        };
        if tale.marks.contains(&new) {
            tale.marks.retain(|m| *m != new);
            self.tell(tr("The mark is gone"), SOFT);
        } else if tale.marks.len() >= MARKS {
            self.tell(fill("There is room for {} marks. Right-click one to remove it.", &[&MARKS]), SOFT);
        } else {
            let t = if matches!(new, Mark::Cell(_)) { tr("This cell is marked") } else { tr("A buoy floats here now. The statistics show what it measures") };
            tale.marks.push(new);
            tale.moor();
            self.tell(t, BONE);
        }
    }
    /// Marks a place in the water.
    pub(super) fn mark_place(&mut self, at: [f32; 2], zoom: f32) {
        let Some(live) = &mut self.live else { return };
        let marks = &mut live.world.tale.marks;
        if marks.len() >= MARKS {
            return self.tell(fill("There is room for {} marks. Right-click one to remove it.", &[&MARKS]), SOFT);
        }
        marks.push(Mark::Place { at, zoom });
        live.world.tale.moor();
        self.tell(tr("A buoy floats here now. The statistics show what it measures"), BONE);
    }
    /// Whether the chosen cell is marked.
    pub(super) fn is_marked(&self) -> bool {
        let Some(live) = &self.live else { return false };
        let tale = &live.world.tale;
        live.looked_at.as_ref().is_some_and(|l| tale.marks.iter().any(|m| matches!(m, Mark::Cell(n) if tale.lives.get(*n).is_some_and(|f| f.seed == l.cell.seed))))
    }

    /// The marks, in a column that grows upward from here.
    pub(super) fn marks(&mut self, k: &mut Kit, low: Pos2) {
        let live = self.live.as_ref().unwrap();
        let tale = &live.world.tale;
        let x = low.x;
        let mut y = low.y;
        if tale.marks.len() < MARKS {
            k.dot(low, 19.0, faint(INK, 0.8));
            k.ring(low, 19.0, 1.5, faint(BONE, 0.45));
            if k.small("mark here", low, 19.0, icons::PLUS, false, tr("Mark this place, or the chosen cell, to find it again (B)")).clicked() {
                self.mark_here();
                return;
            }
            y -= 50.0;
        }
        let (mut go, mut gone) = (None, None);
        let buoy_at = |m: &Mark| if let Mark::Place { at, .. } = m { tale.buoy(*at) } else { None };
        for (n, m) in tale.marks.iter().enumerate() {
            let at = pos2(x, y);
            let r = Rect::from_center_size(at, vec2(44.0, 44.0));
            let a = k.press(("mark", n), r);
            let hot = a.hovered();
            k.dot(at, 19.0, faint(INK, 0.7));
            let name = match m {
                Mark::Cell(n) => {
                    let l = &tale.lives[*n];
                    let (name, kind) = live.world.tree.lines.get(l.line as usize).map_or(("?", 3), |s| (s.name(), s.genes.kind as usize % 4));
                    k.ring(at, 19.0, if hot { 3.0 } else { 1.8 }, faint(KINDS[kind], if l.over { 0.45 } else { 1.0 }));
                    if !l.over {
                        k.dot(at, 7.0, KINDS[kind]);
                    }
                    if l.over { format!("{name} ({})", tr("died")) } else { name.to_string() }
                }
                Mark::Place { at: at_sea, .. } => {
                    k.ring(at, 19.0, if hot { 3.0 } else { 1.8 }, BONE);
                    match tale.buoy(*at_sea) {
                        Some(b) => {
                            k.words(at, MID, (b + 1).to_string(), bold(18.0), BONE);
                            tr(crate::ledger::BUOY_NAMES[b]).to_string()
                        }
                        None => {
                            k.dot(at, 5.0, BONE);
                            tr("Place").to_string()
                        }
                    }
                }
            };
            if hot {
                let r = k.words(at - vec2(32.0, 0.0), RIGHT, name, italic(20.0), BONE);
                let mut low = y + 20.0;
                if let Some(v) = buoy_at(m).and_then(|n| tale.buoys[n]?.now) {
                    k.words(pos2(r.right(), low), RIGHT, readings(&v), text(15.0), BONE);
                    low += 20.0;
                }
                k.words(pos2(r.right(), low), RIGHT, tr("Right-click removes it"), text(15.0), SOFT);
            }
            if a.clicked() {
                go = Some(m.clone());
            }
            if a.secondary_clicked() {
                gone = Some(n);
            }
            y -= 50.0;
        }
        if let Some(n) = gone {
            let tale = &mut self.live.as_mut().unwrap().world.tale;
            tale.marks.remove(n);
            tale.moor();
            self.menus.wheel = None;
        }
        match go {
            Some(Mark::Cell(n)) => {
                let l = self.live.as_ref().unwrap().world.tale.lives[n].clone();
                if l.over {
                    self.open_story(n);
                } else {
                    self.visit(l.slot, l.seed, self.goal.max(40.0));
                }
            }
            Some(Mark::Place { at, zoom }) => {
                self.follow = false;
                (self.center, self.goal) = (at, zoom);
            }
            None => {}
        }
    }
}
