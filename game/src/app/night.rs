//! The overnight run: the world at full speed behind a dark, silent screen, and in the morning a film of what changed.
use super::*;
use crate::drops::{paint, Look};
use crate::lang::{cells, thousands};
use crate::night::{self, on_battery, stay_awake, Fates, Night, Scene as Part};
use crate::ui::{bold, faint, icons, italic, jost, text, Fill, BONE, KINDS, LEFT, MID, RIGHT, SOFT, TROUBLE};
use crate::world::{DAY, YEAR};
use egui::{pos2, vec2, Align, Rect};

/// How long a night may be, in hours. 0 is until the player ends it.
const HOURS: [u32; 5] = [0, 4, 6, 8, 10];
/// Seconds after which the screen gets dark again when nobody moves the mouse.
const DIM: f32 = 12.0;

/// A night that is going on.
pub struct Vigil {
    night: Night,
    began: Instant,
    pictured: Instant,
    checked: Instant,
    /// When the time is up.
    until: Option<Instant>,
    pub stirred: Instant,
    /// The speed to go back to.
    speed: u32,
    battery: bool,
    /// It is over, and the world waits for the player.
    rests: bool,
}
impl Vigil {
    /// Whether the screen is dark because nobody is there.
    pub fn dark(&self) -> bool {
        self.stirred.elapsed().as_secs_f32() > DIM + 2.0
    }
}

/// The film of a night.
pub struct Morning {
    night: Night,
    fates: Fates,
    /// The pet of that night, as it was in the morning.
    pet: Option<crate::tale::Pet>,
    script: Vec<(Part, f32)>,
    seas: Vec<Option<Arc<Sea>>>,
    at: f32,
    playing: bool,
    pub saving: bool,
}
impl Morning {
    fn long(&self) -> f32 {
        self.script.iter().map(|s| s.1).sum()
    }
    pub fn share(&self) -> f32 {
        self.at / self.long()
    }
    pub fn play(&mut self, dt: f32) {
        if self.playing && !self.saving {
            self.at = (self.at + dt).min(self.long());
        }
    }
    pub fn pause(&mut self) {
        if self.saving {
        } else if self.at >= self.long() {
            (self.at, self.playing) = (0.0, true);
        } else {
            self.playing = !self.playing;
        }
    }
    /// Moves on to the next picture for the file. Returns its number, or none after the last.
    pub fn next_picture(&mut self) -> Option<u32> {
        let n = (self.at * crate::film::RATE as f32).round() as u32;
        if self.at > self.long() {
            (self.saving, self.playing) = (false, false);
            return None;
        }
        self.at = (n + 1) as f32 / crate::film::RATE as f32;
        Some(n)
    }
    /// Shows the first scene of a kind, or the end if there is none.
    pub fn show_part(&mut self, kind: impl Fn(Part) -> bool, share: f32) {
        let n = self.script.iter().position(|s| kind(s.0)).unwrap_or(self.script.len() - 1);
        let before: f32 = self.script[..n].iter().map(|s| s.1).sum();
        (self.at, self.playing) = (before + self.script[n].1 * share, false);
    }
    /// Shows one moment, for the walk through all screens.
    pub fn play_to(&mut self, share: f32) {
        (self.at, self.playing) = (self.long() * share, false);
    }
}

fn years(s: f64) -> u32 {
    (s / DAY / YEAR) as u32
}
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl App {
    fn generation(&self) -> f32 {
        self.live.as_ref().and_then(|l| l.world.tale.whole.last()).map_or(0.0, |s| s.traits[7])
    }

    /// The button beside the speeds.
    pub(super) fn night_button(&mut self, k: &mut Kit, at: egui::Pos2) {
        if k.knob("overnight", at, 22.0, icons::MOON, Fill::Hollow, tr("Overnight run: the world runs at full speed while you sleep, and shows you a film in the morning")).clicked() {
            self.go(Page::Night);
        }
    }

    pub(super) fn begin_night(&mut self, hours: u32) {
        let generation = self.generation();
        self.stop_recording();
        self.stop_documentary();
        let Some(live) = &mut self.live else { return };
        let Some(s) = &live.now else { return };
        if let Some(f) = &live.folder {
            Night::forget(f);
        }
        let now = Instant::now();
        self.menus.vigil = Some(Vigil {
            night: Night::new(live.world.age(), s, generation),
            began: now,
            pictured: now,
            checked: now,
            until: (hours > 0).then(|| now + Duration::from_secs(hours as u64 * 3600)),
            stirred: now,
            speed: self.speed,
            battery: on_battery(),
            rests: false,
        });
        (self.speed, self.paused, self.owed) = (TURBO, false, 0.0);
        stay_awake(!on_battery());
        self.watch_over();
    }

    /// Looks after a night that is going on: takes pictures of the sea, and ends it when it is time.
    pub(super) fn watch_over(&mut self) {
        let generation = self.generation();
        let (Some(v), Some(live), Some(g)) = (&mut self.menus.vigil, &mut self.live, &self.gfx) else { return };
        if v.rests {
            return;
        }
        let Some(s) = live.now.clone() else { return };
        v.night.note(v.began.elapsed().as_secs_f64(), live.world.age(), &s, generation);
        if v.checked.elapsed().as_secs() > 20 {
            v.checked = Instant::now();
            // An unplugged laptop should fall asleep, and not run empty.
            v.battery = on_battery();
            stay_awake(!v.battery);
        }
        let over = v.until.is_some_and(|u| Instant::now() >= u) || s.alive == 0 && v.night.sights.len() > 1;
        if v.night.due(v.pictured.elapsed().as_secs_f64()) || over {
            v.pictured = Instant::now();
            if let Some(folder) = live.folder.clone() {
                let (new, gone) = v.night.add();
                let mut enc = g.device.create_command_encoder(&Default::default());
                live.strip.draw(&g.queue, &mut enc, &g.drops, &g.view, &live.world);
                let mut shot = live.strip.shot(&g.device, &mut enc);
                g.queue.submit([enc.finish()]);
                shot.start();
                if over {
                    v.night.end();
                }
                let night = v.night.clone();
                std::thread::spawn(move || {
                    let done = std::fs::create_dir_all(&folder).and_then(|_| shot.write(&Night::picture(&folder, new))).and_then(|_| night.write(&folder));
                    if let Err(e) = done {
                        crate::report_error(&e.to_string());
                    }
                    for n in gone {
                        let _ = std::fs::remove_file(Night::picture(&folder, n));
                    }
                });
            }
        }
        if over {
            // The PC may sleep now, too. Nothing gets lost: the world is saved.
            (v.rests, self.paused) = (true, true);
            stay_awake(false);
            self.save();
        }
    }

    /// Makes the next picture due, for the walk through all screens. The evening moves back, so that something has changed since.
    pub(super) fn hurry_night(&mut self) {
        self.menus.note = None;
        if let Some(v) = &mut self.menus.vigil {
            v.night.from = v.night.to * 0.2;
            v.pictured = v.pictured.checked_sub(Duration::from_secs(20)).unwrap_or(v.pictured);
        }
    }

    /// The player is awake.
    pub(super) fn end_night(&mut self) {
        let Some(mut v) = self.menus.vigil.take() else { return };
        stay_awake(false);
        self.speed = v.speed.min(SPEEDS[SPEEDS.len() - 1].0);
        self.mark = None;
        if v.night.over == 0 {
            v.night.end();
        }
        self.save();
        if let Some(f) = self.live.as_ref().and_then(|l| l.folder.as_ref()) {
            let _ = v.night.write(f);
        }
        self.menus.last_night = None;
        self.wake_up(v.night);
    }
    /// Leaves everything as it is when the world is closed at night.
    pub(super) fn drop_night(&mut self) {
        if self.menus.vigil.take().is_some() {
            stay_awake(false);
        }
        (self.menus.morning, self.menus.last_night) = (None, None);
    }

    /// Opens the film of a night.
    pub(super) fn wake_up(&mut self, night: Night) {
        let Some(live) = &self.live else { return };
        if night.to - night.from < 30.0 || night.sights.is_empty() {
            return self.go(Page::World);
        }
        let fates = night::fates(&live.world.tree, &night);
        // The newest one, if there were several.
        let tale = &live.world.tale;
        let pet = tale.pet.iter().chain(tale.pets.iter().rev()).find(|p| p.since < night.to && p.until.is_none_or(|u| u >= night.from)).cloned();
        let script = night::script(night.sights.len(), &fates, pet.is_some());
        self.menus.morning = Some(Morning { seas: vec![None; night.sights.len()], night, fates, pet, script, at: 0.0, playing: true, saving: false });
        self.go(Page::Morning);
    }
    /// The last night of this world, if there was one and it still fits: the player may have gone back in time since.
    fn last_night(&self) -> Option<Night> {
        let live = self.live.as_ref()?;
        Night::read(live.folder.as_ref()?).filter(|n| n.from < live.world.age() && n.to < live.world.age() + 7200.0)
    }

    pub(super) fn night(&mut self, k: &mut Kit) {
        k.solid.push(k.whole());
        k.ui.painter().rect_filled(k.whole(), 0.0, Color32::BLACK);
        if self.menus.vigil.is_some() {
            return self.sleep(k);
        }
        let Some(live) = &self.live else { return };
        let (mid, low) = (k.size.x / 2.0, (k.size.y - LEAST.y) / 2.0);
        k.glow(pos2(mid, 330.0 + low), vec2(760.0, 460.0), Color32::from_rgb(14, 36, 54), Color32::TRANSPARENT);
        k.icon(icons::MOON, pos2(mid, 190.0 + low), 92.0, BONE);
        k.words(pos2(mid, 300.0 + low), MID, tr("Overnight run"), jost(58.0), BONE);
        k.lines(pos2(mid, 350.0 + low), 760.0, tr("The world runs at full speed while you sleep. The screen stays dark and silent. In the morning, a short film shows what has changed."), text(23.0), SOFT, Align::Center);
        k.words(pos2(mid, 480.0 + low), MID, tr("For how long?"), text(21.0), SOFT);
        let names = HOURS.map(|h| if h == 0 { tr("Until I wake up").to_string() } else { fill("{} hours", &[&h]) });
        let wide: f32 = names.iter().map(|n| k.wide(n, bold(22.0)) + 22.0 + 10.0).sum();
        let mut x = mid - wide / 2.0;
        for (n, t) in names.iter().enumerate() {
            let a = k.pill(("hours", n), pos2(x, 504.0 + low), t, 22.0, self.menus.hours == n);
            x += k.wide(t, bold(22.0)) + 32.0;
            if a.clicked() {
                self.menus.hours = n;
            }
        }
        let alive = live.now.as_ref().is_some_and(|s| s.alive > 0);
        let begin = alive && k.drop("good night", pos2(mid, 680.0 + low), 84.0, Fill::Solid, None, tr("Good night")).clicked();
        let (t, color) = if !alive {
            (tr("Nothing lives here. Bring life back first, with the gene bank."), TROUBLE)
        } else if on_battery() {
            (tr("Please plug in your PC. On battery, it goes to sleep as usual, and the world waits."), TROUBLE)
        } else {
            (tr("The PC stays awake for it. Leave a laptop open and plugged in. The screen may turn itself off."), SOFT)
        };
        k.words(pos2(mid, 812.0 + low), MID, t, text(19.0), color);
        // Reading the disk once is enough.
        if self.menus.last_night.is_none() {
            self.menus.last_night = Some(self.last_night());
        }
        if let Some(Some(n)) = &self.menus.last_night {
            let t = if n.over > 0 { fill("Show the film of the last night ({})", &[&ago(n.over)]) } else { tr("Show the film of the last night").to_string() };
            if k.quiet("last night", pos2(mid, 872.0 + low), MID, &t, 21.0, BONE).clicked() {
                let n = n.clone();
                self.wake_up(n);
            }
        }
        if begin {
            self.begin_night(HOURS[self.menus.hours % HOURS.len()]);
        }
        if k.back(tr("Overnight run")) {
            self.go(Page::World);
        }
    }

    /// The dark screen.
    fn sleep(&mut self, k: &mut Kit) {
        let (Some(v), Some(live)) = (&self.menus.vigil, &self.live) else { return };
        let still = v.stirred.elapsed().as_secs_f32();
        let bright = 1.0 - 0.8 * ease((still - DIM) / 2.0);
        // The words wander slowly, so that they don't burn into the screen.
        let drift = vec2(130.0 * (k.time * 0.0021).sin(), 90.0 * (k.time * 0.0013).cos());
        let at = k.mid() + drift;
        let color = |c: Color32| faint(c, bright);
        k.icon(icons::MOON, at - vec2(0.0, 170.0), 60.0, color(BONE));
        let real = clock(v.night.real);
        k.words(at - vec2(0.0, 90.0), MID, if v.rests { tr("The world waits for you").to_string() } else { fill("{} asleep", &[&real]) }, jost(44.0), color(BONE));
        let span = v.night.to - v.night.from;
        k.words(at - vec2(0.0, 40.0), MID, fill("{} have passed in the sea. {} live there now.", &[&clock(span), &cells(v.night.after.iter().sum())]), text(21.0), color(SOFT));
        if live.now.as_ref().is_some_and(|s| s.alive == 0) {
            k.words(at - vec2(0.0, 8.0), MID, tr("All life has died. The water lives on."), text(19.0), color(TROUBLE));
        } else if v.battery && !v.rests {
            k.words(at - vec2(0.0, 8.0), MID, tr("Running on battery: the PC may fall asleep"), text(19.0), color(TROUBLE));
        }
        let seen = k.opacity();
        k.ui.set_opacity(seen * bright);
        let wake = k.drop("good morning", at + vec2(0.0, 120.0), 78.0, if v.rests && still < DIM { Fill::Solid } else { Fill::Hollow }, None, tr("Good morning")).clicked();
        k.ui.set_opacity(seen);
        if still > DIM {
            k.ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        }
        if wake {
            self.end_night();
        }
    }

    pub(super) fn morning(&mut self, k: &mut Kit) {
        let Some(mut m) = self.menus.morning.take() else {
            self.go(Page::World);
            return;
        };
        if self.live.is_none() {
            return;
        }
        k.solid.push(k.whole());
        k.ui.painter().rect_filled(k.whole(), 0.0, INK);
        let (part, share, [gone, left]) = night::at(&m.script, m.at);
        let whole = k.opacity();
        // Each scene fades in and out. The last one stays.
        let seen = ease(gone / 0.6) * if part == Part::End { 1.0 } else { ease(left / 0.6) };
        k.ui.set_opacity(whole * seen);
        match part {
            Part::Title => title(k, &m.night, share),
            Part::Sea => self.sea_scene(k, &mut m, share),
            Part::Change(n) => self.change_scene(k, &m, n, share),
            Part::Pet => self.pet_scene(k, &m, share),
            Part::News => self.news_scene(k, &m),
            Part::End => end_scene(k, &m),
        }
        k.ui.set_opacity(whole);
        if self.menus.clean {
            k.words(pos2(k.size.x - 48.0, 48.0), RIGHT, "NexEvolution", jost(22.0), faint(BONE, 0.6));
            // The buttons stay where they are, unseen. Otherwise a click between two pictures would get lost.
            k.ui.set_opacity(0.0);
        }
        let (over, saving) = (m.at >= m.long(), m.saving);
        let playing = m.playing;
        let share = m.share();
        // The way through the film.
        let y = k.size.y - 40.0;
        let (from, to) = (150.0, k.size.x - 230.0);
        k.line(vec![pos2(from, y), pos2(to, y)], 2.0, faint(BONE, 0.25));
        k.line(vec![pos2(from, y), pos2(from + (to - from) * share, y)], 3.0, faint(BONE, 0.8));
        let bar = Rect::from_min_max(pos2(from, y - 14.0), pos2(to, y + 14.0));
        if !saving && k.press("morning bar", bar).clicked() {
            if let Some(p) = k.mouse() {
                m.at = ((p.x - from) / (to - from)).clamp(0.0, 1.0) * m.long();
            }
        }
        let mut save = false;
        if saving {
            k.words(pos2(k.size.x - 60.0, 54.0), RIGHT, fill("Saving the film: {}", &[&cell::percent(share)]), text(20.0), BONE);
        } else {
            if k.knob("play morning", pos2(100.0, y), 24.0, if playing && !over { icons::PAUSE } else { icons::PLAY }, Fill::Solid, "").clicked() {
                m.pause();
            }
            save = k.act("save morning", pos2(k.size.x - 100.0, k.size.y - 120.0), icons::SAVE, tr("Save as video"), false).clicked();
        }
        let back = k.back(tr("Good morning")) || part == Part::End && !saving && k.bar("keep watching", Rect::from_center_size(pos2(k.size.x / 2.0, k.size.y - 112.0), vec2(260.0, 58.0)), tr("Keep watching")).clicked();
        if save {
            (m.at, m.playing) = (0.0, true);
        }
        self.menus.morning = Some(m);
        k.ui.set_opacity(whole);
        if save {
            self.stop_recording();
            self.record(None);
            if let (Some(r), Some(m)) = (&mut self.menus.recording, &mut self.menus.morning) {
                (r.page, m.saving) = (true, true);
            }
        }
        if back {
            self.stop_film();
            self.go(Page::World);
        }
    }

    /// The whole sea, from the evening to the morning.
    fn sea_scene(&self, k: &mut Kit, m: &mut Morning, share: f32) {
        let Some(live) = &self.live else { return };
        let (n, last) = (&m.night, m.night.sights.len() - 1);
        // The first and the last picture stay a little longer.
        let p = ((share - 0.05) / 0.88).clamp(0.0, 1.0) * last as f32;
        let i = (p as usize).min(last);
        let j = (i + 1).min(last);
        for s in [i, j] {
            if m.seas[s].is_none() {
                let g = self.gfx.as_ref().unwrap();
                let read = live.folder.as_ref().and_then(|f| Sea::open(&g.device, &g.queue, &g.drops, &Night::picture(f, n.sights[s].number)));
                m.seas[s] = Some(read.map_or_else(|| g.plain.clone(), Arc::new));
            }
        }
        let t = ease(p - i as f32);
        let (a, b) = (&n.sights[i], &n.sights[j]);
        let age = a.age + (b.age - a.age) * t as f64;
        let kinds: [f32; 4] = std::array::from_fn(|k| a.kinds[k] as f32 * (1.0 - t) + b.kinds[k] as f32 * t);
        let low = (k.size.y - LEAST.y) * 0.5;
        let at = pos2(k.size.x * 0.36, 400.0 + low * 0.8);
        k.glow(at, vec2(620.0, 520.0), faint(Color32::from_rgb(60, 150, 180), 0.25), Color32::TRANSPARENT);
        if let (Some(old), Some(new)) = (&m.seas[i], &m.seas[j]) {
            let alive = kinds.iter().sum::<f32>() > 0.0;
            k.add(paint(old, new, at, 350.0, Look { turn: 0.04 * share, time: k.time, alpha: k.opacity(), life: f32::from(u8::from(alive)), change: t }));
        }
        let x = k.size.x * 0.64;
        let mut y = at.y - 170.0;
        k.words(pos2(x, y), LEFT, clock(n.real * ((age - n.from) / (n.to - n.from)).clamp(0.0, 1.0)), jost(64.0), BONE);
        y += 56.0;
        k.words(pos2(x, y), LEFT, fill("Year {} of the sea", &[&thousands(years(age) + 1)]), text(23.0), SOFT);
        y += 64.0;
        for (c, v) in kinds.into_iter().enumerate() {
            k.dot(pos2(x + 9.0, y), 9.0, KINDS[c]);
            k.words(pos2(x + 32.0, y), LEFT, watch::kind_name(c), text(26.0), BONE);
            k.words(pos2(x + 330.0, y), RIGHT, thousands(v.round() as u32), bold(26.0), BONE);
            y += 44.0;
        }
        let band = Rect::from_min_max(pos2(0.0, k.size.y - 190.0), pos2(k.size.x, k.size.y - 80.0));
        let step = |age: f64| age * STEPS_PER_SECOND;
        k.layers(band, &live.history, step(n.from), step(n.to), 0.9);
        let x = band.width() * ((age - n.from) / (n.to - n.from)) as f32;
        k.ui.painter().rect_filled(Rect::from_min_max(pos2(x, band.top() - 6.0), band.max), 0.0, faint(INK, 0.72));
        k.line(vec![pos2(x, band.top() - 14.0), pos2(x, band.bottom())], 2.5, BONE);
    }

    /// One family, from its ancestor in the evening to its youngest species.
    fn change_scene(&mut self, k: &mut Kit, m: &Morning, n: usize, share: f32) {
        let Some(live) = &self.live else { return };
        let tree = &live.world.tree;
        let c = &m.fates.changes[n];
        // The world may have been pruned since the film was opened.
        let (Some(old), Some(new)) = (tree.lines.get(c.old), tree.lines.get(c.line)) else { return };
        let [a, b] = night::genes(tree, c);
        let t = ease((share - 0.22) / 0.5);
        let g = a.toward(&b, t);
        let (old, new) = (old.name().to_string(), new.name().to_string());
        let scale = 0.7 * (g.size / a.size.max(b.size)).powf(0.28);
        let low = (k.size.y - LEAST.y) * 0.5;
        let at = pos2(k.size.x * 0.36, 440.0 + low);
        k.glow(at, vec2(720.0, 560.0), faint(KINDS[g.kind as usize % 4], 0.16), Color32::TRANSPARENT);
        self.pose(0, g, c.old as u32 + 7);
        if let Some(p) = &mut self.menus.portraits[0] {
            p.scale = scale;
            p.float(k, at, 430.0, 0.72);
        }
        let x = k.size.x * 0.62;
        let mut y = at.y - 190.0;
        k.words(pos2(x, y), LEFT, tr("In the evening"), text(22.0), faint(SOFT, 1.0 - 0.5 * t));
        k.words(pos2(x, y + 38.0), LEFT, old, italic(40.0), faint(BONE, 1.0 - 0.55 * t));
        y += 118.0;
        k.words(pos2(x, y), LEFT, tr("In the morning"), text(22.0), faint(SOFT, t));
        k.words(pos2(x, y + 38.0), LEFT, new, italic(40.0), faint(BONE, t));
        y += 100.0;
        for (i, (what, from, to)) in c.what.iter().take(4).enumerate() {
            let seen = ease((share - 0.45 - 0.05 * i as f32) / 0.12);
            k.words(pos2(x, y), LEFT, fill("{}: from {} to {}", &[what, from, to]), text(23.0), faint(BONE, seen));
            y += 36.0;
        }
        if c.steps > 1 {
            k.words(pos2(x, y + 12.0), LEFT, fill("{} new species, one after the other", &[&c.steps]), text(20.0), faint(SOFT, ease((share - 0.7) / 0.1)));
        }
    }

    /// The pet: how it looks, and what it did last.
    fn pet_scene(&mut self, k: &mut Kit, m: &Morning, share: f32) {
        let (Some(live), Some(p)) = (&self.live, &m.pet) else { return };
        let tree = &live.world.tree;
        let rows: Vec<String> = p.life.moments.iter().filter(|x| x.age >= m.night.from && x.age <= m.night.to).rev().take(6).map(|x| format!("{}   {}", clock(x.age), book::tell_moment(tree, x))).collect();
        let low = (k.size.y - LEAST.y) * 0.5;
        let at = pos2(k.size.x * 0.36, 440.0 + low);
        if let Some(g) = crate::paper::pet_genes(tree, &p.life) {
            k.glow(at, vec2(720.0, 560.0), faint(KINDS[g.kind as usize % 4], 0.16), Color32::TRANSPARENT);
            self.pose(0, g, p.life.seed);
            if let Some(o) = &mut self.menus.portraits[0] {
                o.scale = 0.7;
                o.float(k, at, 430.0, 0.72);
            }
        }
        let x = k.size.x * 0.62;
        let mut y = at.y - 190.0;
        k.words(pos2(x, y), LEFT, tr("Your pet"), text(22.0), SOFT);
        k.words(pos2(x, y + 46.0), LEFT, &p.name, jost(56.0), BONE);
        // Only what was true in the morning: the film can be seen again later.
        let (t, color) = match p.until.filter(|u| *u <= m.night.to) {
            Some(_) if p.life.over => (tr("did not live to see the morning"), TROUBLE),
            Some(_) => (tr("free again"), SOFT),
            None => (tr("is alive and well"), KINDS[0]),
        };
        k.words(pos2(x, y + 96.0), LEFT, t, text(25.0), color);
        y += 160.0;
        // The latest is at the bottom, as in a diary.
        for (i, t) in rows.iter().rev().enumerate() {
            k.words(pos2(x, y), LEFT, t, text(21.0), faint(BONE, ease((share - 0.12 - 0.06 * i as f32) / 0.1)));
            y += 36.0;
        }
        if rows.is_empty() {
            k.words(pos2(x, y), LEFT, tr("A quiet night. Nothing happened to it."), text(21.0), BONE);
        }
    }

    /// Who came and who went.
    fn news_scene(&self, k: &mut Kit, m: &Morning) {
        let Some(live) = &self.live else { return };
        let (tree, tale) = (&live.world.tree, &live.world.tale);
        let low = (k.size.y - LEAST.y) * 0.5;
        let f = &m.fates;
        let columns = [(k.size.x * 0.27, fill("New species: {}", &[&thousands(f.counts[0] as u32)]), &f.born, true), (k.size.x * 0.73, fill("Died out: {}", &[&thousands(f.counts[1] as u32)]), &f.gone, false)];
        for (x, head, list, new) in columns {
            let mut y = 210.0 + low;
            k.words(pos2(x, y), MID, head, jost(44.0), BONE);
            y += 44.0;
            k.words(pos2(x, y), MID, if new { tr("The largest that are still here") } else { tr("The largest from before the night") }, text(20.0), SOFT);
            y += 70.0;
            for n in list.iter().take(6) {
                let Some(l) = tree.lines.get(*n) else { continue };
                k.dot(pos2(x - 270.0, y), 8.0, KINDS[l.genes.kind as usize % 4]);
                k.words(pos2(x - 250.0, y), LEFT, l.name(), italic(28.0), BONE);
                let t = if new { cells(l.now) } else { tale.folks.get(*n).and_then(|f| f.end.as_ref()).map_or(String::new(), |e| book::cause(e.cause).to_string()) };
                k.words(pos2(x + 270.0, y), RIGHT, t, text(21.0), SOFT);
                y += 54.0;
            }
            if list.is_empty() {
                k.words(pos2(x, y), MID, tr("none"), text(22.0), SOFT);
            }
        }
    }
}

fn title(k: &Kit, n: &Night, share: f32) {
    let at = k.mid() - vec2(0.0, 40.0);
    // The sun comes up behind the words.
    k.glow(at + vec2(0.0, 420.0 - 160.0 * ease(share)), vec2(900.0, 520.0), faint(Color32::from_rgb(255, 176, 92), 0.55 * ease(share * 1.6)), Color32::TRANSPARENT);
    k.words(at - vec2(0.0, 80.0), MID, tr("While you slept"), jost(84.0), BONE);
    let t = match years(n.to - n.from) {
        0 | 1 => fill("{} passed in your room, and {} in the sea.", &[&clock(n.real), &clock(n.to - n.from)]),
        y => fill("{} passed in your room, and {} years in the sea.", &[&clock(n.real), &thousands(y)]),
    };
    k.words(at + vec2(0.0, 20.0), MID, t, text(27.0), BONE);
    if n.generation[1] >= n.generation[0] + 1.0 {
        k.words(at + vec2(0.0, 66.0), MID, fill("Cells of generation {} became cells of generation {}.", &[&thousands(n.generation[0] as u32), &thousands(n.generation[1] as u32)]), text(22.0), SOFT);
    }
}

fn end_scene(k: &Kit, m: &Morning) {
    let n = &m.night;
    let (mid, low) = (k.size.x / 2.0, (k.size.y - LEAST.y) * 0.5);
    let mut y = 210.0 + low;
    k.words(pos2(mid, y), MID, tr("The new morning"), jost(56.0), BONE);
    y += 100.0;
    let (a, b) = (mid + 60.0, mid + 260.0);
    k.words(pos2(a, y), RIGHT, tr("In the evening"), text(20.0), SOFT);
    k.words(pos2(b, y), RIGHT, tr("In the morning"), text(20.0), SOFT);
    for c in 0..4 {
        y += 50.0;
        k.dot(pos2(mid - 260.0, y), 9.0, KINDS[c]);
        k.words(pos2(mid - 238.0, y), LEFT, watch::kind_name(c), text(27.0), BONE);
        k.words(pos2(a, y), RIGHT, thousands(n.before[c]), text(27.0), SOFT);
        k.words(pos2(b, y), RIGHT, thousands(n.after[c]), bold(27.0), BONE);
    }
    y += 90.0;
    let [born, eaten, starved, old] = n.counts.map(thousands);
    k.words(pos2(mid, y), MID, fill("{} were born. {} were eaten, {} starved and {} died of old age.", &[&born, &eaten, &starved, &old]), text(23.0), BONE);
    let t = if n.after.iter().sum::<u32>() == 0 { tr("All life has died. The water lives on.") } else { tr("The world is saved, and waits for you.") };
    k.words(pos2(mid, y + 44.0), MID, t, text(21.0), SOFT);
}
