//! The challenges: the page to pick one, and its goal over a running world.
use super::*;
use crate::challenge::{self, progress, Goal, Progress, ALL};
use crate::drops::{paint, Look};
use crate::god::Act;
use crate::lang::thousands;
use crate::ui::{faint, jost, text, BONE, LEFT, MID, SOFT, TROUBLE};
use egui::{pos2, vec2, Align, Rect};

/// The challenge of the running world.
pub struct Trial {
    pub n: usize,
    /// It was met, now or long ago. Then the world is free.
    pub met: bool,
    /// The count it was last checked with.
    tick: u32,
    progress: Option<Progress>,
}
impl Trial {
    pub fn new(n: usize, met: bool) -> Self {
        Self { n, met, tick: u32::MAX, progress: None }
    }
}

/// How far it is, in words.
fn words(goal: Goal, p: &Progress) -> String {
    let (now, all) = (p.now as u32, p.all as u32);
    match goal {
        Goal::Cells(_) | Goal::Kind(..) => fill("{} of {} cells", &[&thousands(now), &thousands(all)]),
        Goal::Branches(_) => fill("{} of {} species", &[&now, &all]),
        Goal::Keep(..) => fill("{} of {}", &[&clock(p.now), &clock(p.all)]),
    }
}

impl App {
    pub(super) fn challenges(&mut self, k: &mut Kit) {
        let (mid, low) = (k.size.x / 2.0, (k.size.y - LEAST.y) / 2.0);
        if k.back(tr("Challenges")) {
            self.go(Page::Menu);
        }
        k.words(pos2(108.0, 118.0), LEFT, tr("Seas with a goal. You may heal, remove and change genes, but not add or divide cells."), text(20.0), SOFT);
        // One sea is made with each picture, so the page opens at once.
        if self.menus.trials.len() < ALL.len() {
            let sea = self.look_at_sea(ALL[self.menus.trials.len()].recipe());
            self.menus.trials.push((Instant::now(), sea));
        }
        let mut chosen = None;
        for (n, c) in ALL.iter().enumerate() {
            let at = pos2(mid + (n % 3) as f32 * 490.0 - 490.0, 290.0 + low + (n / 3) as f32 * 400.0);
            let a = k.press(("challenge", n), Rect::from_min_max(at - vec2(200.0, 125.0), at + vec2(200.0, 245.0)));
            let hot = k.ui.ctx().animate_bool_with_time(a.id.with("hot"), a.hovered() || a.has_focus(), 0.2);
            if let Some((born, sea)) = self.menus.trials.get(n) {
                let seen = (born.elapsed().as_secs_f32() / 0.5).min(1.0);
                k.add(paint(sea, sea, at, 112.0 + 7.0 * hot, Look { turn: k.time * 0.01 + n as f32, time: k.time, alpha: k.opacity() * seen, life: 1.0, change: 1.0 }));
            }
            let met = self.menus.records[n];
            k.words(at + vec2(0.0, 152.0), MID, tr(c.name), jost(30.0), faint(BONE, 0.88 + 0.12 * hot));
            k.lines(at + vec2(0.0, 176.0), 350.0, tr(c.about), text(19.0), SOFT, Align::Center);
            if let Some(age) = met {
                k.words(at + vec2(0.0, 240.0), MID, fill("Done in {}", &[&clock(age)]), text(19.0), BONE);
                k.ring(at, 119.0 + 7.0 * hot, 2.0, BONE);
            }
            if a.clicked() {
                chosen = Some(n);
            }
        }
        if let (Some(n), None) = (chosen, self.next) {
            let turn = Some(0.0);
            self.draft_of(ALL[n].recipe(), turn);
            self.menus.trial = Some(n);
            self.go(Page::Split);
        }
    }

    /// The picture of a new sea.
    fn look_at_sea(&self, recipe: Recipe) -> Arc<Sea> {
        let g = self.gfx.as_ref().unwrap();
        let world = World::new(&g.device, &g.queue, &g.life, recipe);
        let strip = Strip::new(&g.device, &g.drops, &g.view, &world);
        let mut enc = g.device.create_command_encoder(&Default::default());
        strip.draw(&g.queue, &mut enc, &g.drops, &g.view, &world);
        g.queue.submit([enc.finish()]);
        strip.sea
    }

    /// Whether the challenge forbids this power. Without an act, it is about shaping the sea.
    pub(super) fn forbidden(&mut self, act: Option<&Act>) -> bool {
        let no = matches!(act, None | Some(Act::Breed(_) | Act::Copy { .. } | Act::Place { .. })) && self.live.as_ref().is_some_and(|l| l.trial.as_ref().is_some_and(|t| !t.met));
        if no {
            self.tell(tr("Not in a challenge: here, life has to multiply on its own"), SOFT);
        }
        no
    }

    /// Looks at the goal after each new count.
    pub(super) fn judge(&mut self) {
        let Some(live) = &mut self.live else { return };
        let (Some(t), Some(now)) = (&mut live.trial, &live.now) else { return };
        if t.met || t.tick == now.tick {
            return;
        }
        t.tick = now.tick;
        let p = progress(ALL[t.n].goal, now, &live.history, &live.world.tree);
        t.progress = Some(p);
        if p.part < 1.0 {
            return;
        }
        t.met = true;
        let (n, age) = (t.n, live.world.age());
        if let Some(f) = &live.folder {
            let _ = challenge::mark(f, n, true);
        }
        let better = challenge::record(&self.home, n, age).unwrap_or(false);
        self.menus.records = challenge::records(&self.home);
        let t = if better { "{}: done in {}, your best time! All powers are free again." } else { "{}: done in {}! All powers are free again." };
        self.tell(fill(t, &[&tr(ALL[n].name), &clock(age)]), BONE);
    }

    /// The goal at the top of the screen. A note or the sign of a film takes its place.
    pub(super) fn goal(&self, k: &mut Kit) {
        let Some(t) = self.live.as_ref().and_then(|l| l.trial.as_ref()).filter(|t| !t.met) else { return };
        let Some(p) = t.progress.filter(|_| self.menus.note.is_none() && self.menus.recording.is_none()) else { return };
        let c = &ALL[t.n];
        let mid = k.size.x / 2.0;
        k.glow(pos2(mid, 110.0), vec2(460.0, 100.0), faint(INK, 0.85), Color32::TRANSPARENT);
        k.words(pos2(mid, 104.0), MID, tr(c.name), jost(22.0), BONE);
        if p.lost {
            k.words(pos2(mid, 130.0), MID, tr("Lost. Go back in the history, or begin the challenge again."), text(17.0), TROUBLE);
            return;
        }
        k.words(pos2(mid, 130.0), MID, words(c.goal, &p), text(17.0), SOFT);
        let line = |to: f32| vec![pos2(mid - 110.0, 150.0), pos2(mid - 110.0 + 220.0 * to, 150.0)];
        k.line(line(1.0), 3.0, faint(BONE, 0.25));
        if p.part > 0.0 {
            k.line(line(p.part as f32), 3.0, BONE);
        }
    }
}
