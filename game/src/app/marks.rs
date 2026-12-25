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

impl App {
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
            let t = if matches!(new, Mark::Cell(_)) { tr("This cell is marked") } else { tr("This place is marked") };
            tale.marks.push(new);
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
        self.tell(tr("This place is marked"), BONE);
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
                Mark::Place { .. } => {
                    k.ring(at, 19.0, if hot { 3.0 } else { 1.8 }, BONE);
                    k.words(at, MID, (n + 1).to_string(), bold(18.0), BONE);
                    tr("Place").to_string()
                }
            };
            if hot {
                let r = k.words(at - vec2(32.0, 0.0), RIGHT, name, italic(20.0), BONE);
                k.words(pos2(r.right(), y + 20.0), RIGHT, tr("Right-click removes it"), text(15.0), SOFT);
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
            self.live.as_mut().unwrap().world.tale.marks.remove(n);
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
