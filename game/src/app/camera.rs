//! The camera: a documentary that films itself, video clips and time-lapse, and the looks of real microscopes.
use super::*;
use crate::census::Pick;
use crate::film::{Film, RATE};
use crate::lang::{cells, thousands};
use crate::ui::{bold, faint, icons, italic, jost, text, BONE, LEFT, MID, SOFT, TROUBLE};
use crate::view::Lens;
use egui::{pos2, vec2, Align, Rect};
use std::sync::{atomic::AtomicUsize, mpsc};

/// What the documentary looks for, in this order, so that quiet scenes follow lively ones.
const ORDER: [Pick; 12] = [Pick::Hunting, Pick::Dividing, Pick::Rare, Pick::Fleeing, Pick::Largest, Pick::Hunting, Pick::Fastest, Pick::Dividing, Pick::Deadliest, Pick::Fleeing, Pick::Oldest, Pick::Resting];
/// Seconds from one scene to the next, in the dark.
const CUT: f32 = 0.45;

pub struct Documentary {
    turn: usize,
    scene: Option<Scene>,
    /// The camera moves on when this moment is reached.
    until: Instant,
    /// The scene fades out to make room for the next.
    leaving: bool,
    began: Instant,
    /// Cells that were shown already, and species that were shown because they are rare.
    seen: VecDeque<u32>,
    rare: VecDeque<u32>,
    /// The speed to go back to.
    speed: u32,
}
struct Scene {
    what: Pick,
    seed: u32,
    line: usize,
    text: String,
    ended: bool,
}

/// What is being filmed, and how.
pub struct Recording {
    texture: wgpu::Texture,
    screen: Screen,
    size: [u32; 2],
    to: Option<mpsc::Sender<(Shot, u32)>>,
    /// Pictures that are not in the file yet.
    waiting: Arc<AtomicUsize>,
    writer: JoinHandle<std::io::Result<PathBuf>>,
    began: Instant,
    last: Option<u32>,
    /// For time-lapse: seconds of the world between two pictures, when the next one is due, and the
    /// speed to go back to.
    lapse: Option<(f64, f64, u32)>,
    /// It films a page of the menus instead of the world.
    pub page: bool,
}
/// Films are at most this long, in seconds.
const LONGEST: u32 = 60;
const LAPSES: [f64; 3] = [1.0, 5.0, 20.0];
pub const LENSES: [Lens; 4] = [Lens::Glow, Lens::Stained, Lens::DarkField, Lens::XRay];

pub fn lens_name(l: Lens) -> &'static str {
    match l {
        Lens::Glow => tr("Living light"),
        Lens::Stained => tr("Stained"),
        Lens::DarkField => tr("Dark field"),
        Lens::XRay => tr("X-ray"),
    }
}

impl App {
    pub(super) fn next_lens(&mut self) {
        let n = LENSES.iter().position(|l| *l == self.menus.lens).unwrap_or(0);
        self.menus.lens = LENSES[(n + 1) % LENSES.len()];
        self.tell(lens_name(self.menus.lens), BONE);
    }

    // ---- the documentary ----

    pub(super) fn start_documentary(&mut self) {
        if self.live.is_none() {
            return;
        }
        self.menus.hud.drawer = None;
        self.menus.brush = None;
        self.menus.documentary = Some(Documentary { turn: 0, scene: None, until: Instant::now(), leaving: true, began: Instant::now(), seen: VecDeque::new(), rare: VecDeque::new(), speed: self.speed });
        // Hunts are too quick for the eye at higher speeds.
        self.speed = self.speed.min(1);
        self.paused = false;
        self.menus.bare = true;
    }
    pub(super) fn stop_documentary(&mut self) {
        if let Some(d) = self.menus.documentary.take() {
            if self.speed == 1 {
                self.speed = d.speed;
            }
            self.menus.bare = false;
        }
    }

    /// Moves the documentary on.
    pub(super) fn direct(&mut self) {
        let Some(mut d) = self.menus.documentary.take() else { return };
        // The player took the camera, or went somewhere else.
        let taken = d.scene.as_ref().is_some_and(|s| !s.ended && !d.leaving) && self.live.as_ref().is_some_and(|l| l.selected.is_some()) && !self.follow;
        if self.page != Page::World || self.next.is_some() || self.live.is_none() || taken || !self.menus.bare {
            self.menus.documentary = Some(d);
            return self.stop_documentary();
        }
        let live = self.live.as_mut().unwrap();
        let g = self.gfx.as_ref().unwrap();
        // The rarest species that was not shown yet.
        let tree = &live.world.tree;
        live.census.rare = tree.lines.iter().filter(|l| l.now > 0 && !d.rare.contains(&l.slot)).min_by_key(|l| l.now).map_or(u32::MAX, |l| l.slot);
        if let Some(s) = &mut d.scene {
            match live.selected {
                None if !s.ended && !d.leaving => {
                    s.ended = true;
                    s.text = tr("This cell has died").into();
                    d.until = d.until.min(Instant::now() + Duration::from_secs(3));
                }
                Some((_, seed)) if seed != 0 && seed != s.seed && !s.ended => {
                    s.seed = seed;
                    s.text = tr("Now there are two").into();
                    d.until = d.until.max(Instant::now() + Duration::from_secs(4));
                }
                _ => {}
            }
        }
        if !d.leaving && Instant::now() > d.until {
            d.leaving = true;
            d.until = Instant::now() + Duration::from_secs_f32(CUT);
        }
        if d.leaving && Instant::now() >= d.until {
            if let Some((what, turn, f)) = live.look.as_ref().and_then(|look| {
                (0..ORDER.len()).map(|i| (d.turn + i) % ORDER.len()).find_map(|i| look.pick(ORDER[i]).filter(|f| !d.seen.contains(&f.seed)).map(|f| (ORDER[i], i, *f)))
            }) {
                let line = tree.lines.iter().position(|l| l.slot == f.species).unwrap_or(0);
                let now = tree.lines.get(line).map_or(0, |l| l.now);
                let text = match what {
                    Pick::Hunting => tr("It senses prey and swims toward it").to_string(),
                    Pick::Dividing => tr("It is dividing. Soon there will be two.").into(),
                    Pick::Fleeing => tr("An enemy is near, and it tries to get away").into(),
                    Pick::Rare if now <= 1 => tr("The last one of its kind").into(),
                    Pick::Rare => fill("One of only {} of its kind", &[&thousands(now)]),
                    Pick::Largest => tr("The largest cell of this world").into(),
                    Pick::Fastest => tr("The fastest cell of this world").into(),
                    Pick::Deadliest => fill("It has swallowed {}, more than anyone else alive", &[&cells(f.score)]),
                    Pick::Oldest => fill("The oldest cell of this world: {} old", &[&clock(f.score as f64)]),
                    _ => tr("It went hungry, and rests in a cyst until food comes").into(),
                };
                d.turn = turn + 1;
                d.seen.push_back(f.seed);
                if what == Pick::Rare {
                    d.rare.push_back(f.species);
                }
                if d.seen.len() > 24 {
                    d.seen.pop_front();
                }
                if d.rare.len() > 6 {
                    d.rare.pop_front();
                }
                d.scene = Some(Scene { what, seed: f.seed, line, text, ended: false });
                d.until = Instant::now() + Duration::from_secs(if matches!(what, Pick::Hunting | Pick::Fleeing) { 17 } else { 11 });
                (d.leaving, d.began) = (false, Instant::now());
                live.selected = Some((f.slot, f.seed));
                live.looked_at = None;
                (self.center, self.hold, self.follow) = (f.pos, None, true);
                self.zoom = 0.0;
            } else if d.seen.len() > 3 {
                // Everybody was shown already.
                d.seen.drain(..d.seen.len() / 2);
            }
        }
        // A slow push in, wider for hunts, since others play a part in them.
        if let (Some(s), Some(c)) = (&d.scene, live.looked_at.as_ref()) {
            let t = d.began.elapsed().as_secs_f32();
            let wide = if matches!(s.what, Pick::Hunting | Pick::Fleeing) { 62.0 } else { 118.0 };
            self.goal = (wide * (1.0 + 0.035 * t) * g.point() / c.cell.radius.max(0.2)).clamp(4.0, 400.0);
            if self.zoom == 0.0 {
                self.zoom = self.goal;
            }
        } else if self.zoom == 0.0 {
            self.zoom = 60.0 * g.point();
            self.goal = self.zoom;
        }
        self.menus.documentary = Some(d);
    }

    /// The words of the documentary, and the dark between two scenes.
    pub(super) fn documentary(&mut self, k: &mut Kit) {
        let Some(d) = &self.menus.documentary else { return };
        let (wide, high) = (k.size.x, k.size.y);
        let since = d.began.elapsed().as_secs_f32();
        let left = (d.until.saturating_duration_since(Instant::now())).as_secs_f32();
        let dark = if d.leaving { 1.0 - left / CUT } else { 1.0 - since / 0.6 };
        if dark > 0.0 {
            k.ui.painter().rect_filled(k.whole(), 0.0, faint(INK, dark.min(1.0)));
        }
        const EDGE: f32 = 78.0;
        k.ui.painter().rect_filled(Rect::from_min_max(pos2(0.0, 0.0), pos2(wide, EDGE)), 0.0, INK);
        k.ui.painter().rect_filled(Rect::from_min_max(pos2(0.0, high - EDGE), pos2(wide, high)), 0.0, INK);
        if let (Some(s), Some(l)) = (&d.scene, &self.live) {
            let a = ((since - 0.7) / 0.6).clamp(0.0, 1.0) * if d.leaving { left / CUT } else { 1.0 };
            if let Some(line) = l.world.tree.lines.get(s.line) {
                k.shade(Rect::from_min_max(pos2(0.0, high - EDGE - 150.0), pos2(wide, high - EDGE)), [0.0, 0.0, 0.7 * a, 0.7 * a]);
                k.words(pos2(100.0, high - EDGE - 72.0), LEFT, line.name(), italic(40.0), faint(BONE, a));
                k.words(pos2(100.0, high - EDGE - 32.0), LEFT, &s.text, text(23.0), faint(BONE, a));
            }
        } else if since > 1.5 {
            k.words(k.mid(), MID, tr("Looking for something worth filming"), jost(24.0), SOFT);
        }
        if k.quiet("stop documentary", pos2(wide - 60.0, high - EDGE / 2.0), crate::ui::RIGHT, tr("Stop (Esc)"), 19.0, SOFT).clicked() {
            self.stop_documentary();
        }
    }

    // ---- films ----

    /// Begins to save the film of a species, picture by picture.
    pub(super) fn record_evolution(&mut self) {
        self.stop_recording();
        self.record(None);
        if let (Some(r), Some(e)) = (&mut self.menus.recording, &mut self.menus.evolution) {
            (r.page, e.saving) = (true, true);
        }
    }
    /// Draws a page once more for a file, without its buttons.
    pub(super) fn print_pages(&mut self, alpha: f32, event_loop: &ActiveEventLoop) {
        let film = match self.page {
            Page::Film => self.menus.evolution.as_ref().is_some_and(|e| e.saving),
            Page::Morning => self.menus.morning.as_ref().is_some_and(|m| m.saving),
            _ => false,
        };
        let print = std::mem::take(&mut self.menus.print) && matches!(self.page, Page::Poster | Page::Paper);
        if !film && !print {
            return;
        }
        let mut at = 0;
        if film {
            let r = self.menus.recording.as_ref();
            if r.is_none_or(|r| r.writer.is_finished()) {
                // Stopped, or the disk is full. The writer tells why.
                self.stop_film();
                return self.stop_recording();
            }
            // The writer takes its time, and the film waits for it.
            if r.is_some_and(|r| r.waiting.load(Ordering::Acquire) > 6) {
                return;
            }
            let Some(n) = self.next_picture() else { return self.stop_recording() };
            at = n;
        }
        let g = self.gfx.as_ref().unwrap();
        let t = match (&self.menus.recording, film) {
            (Some(r), true) => r.texture.clone(),
            _ => g.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("poster"),
                size: wgpu::Extent3d { width: g.config.width, height: g.config.height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: g.config.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            }),
        };
        self.menus.clean = true;
        self.draw(&t.create_view(&Default::default()), alpha, event_loop);
        self.menus.clean = false;
        let g = self.gfx.as_ref().unwrap();
        let mut enc = g.device.create_command_encoder(&Default::default());
        let mut shot = match self.menus.press.as_ref().filter(|_| print && self.page == Page::Paper) {
            Some(p) => {
                let (at, size) = p.place(g.point(), [t.width(), t.height()]);
                Shot::part(&g.device, &mut enc, &t, 0, at, size)
            }
            None => Shot::new(&g.device, &mut enc, &t, 0),
        };
        g.queue.submit([enc.finish()]);
        shot.start();
        if let (true, Some(r)) = (film, &mut self.menus.recording) {
            r.last = Some(at);
            r.waiting.fetch_add(1, Ordering::AcqRel);
            if let Some(to) = &r.to {
                let _ = to.send((shot, at));
            }
        } else if print {
            self.keep_picture(shot);
        }
    }

    pub(super) fn record(&mut self, lapse: Option<f64>) {
        if self.menus.recording.is_some() {
            return self.stop_recording();
        }
        // A page of the menus is filmed as large as it is.
        let page = matches!(self.page, Page::Film | Page::Morning);
        let (Some(live), Some(g)) = (&self.live, &self.gfx) else { return };
        // At most as wide as Full HD. Videos need even sides.
        let scale = if page { 1.0 } else { (1920.0 / g.config.width as f32).min(1.0) };
        let size = [g.config.width, g.config.height].map(|s| (((s as f32 * scale) as u32) & !1).max(16));
        let whole = if page { [g.config.width, g.config.height] } else { size };
        let texture = g.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("film"),
            size: wgpu::Extent3d { width: whole[0], height: whole[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: g.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let (to, from) = mpsc::channel::<(Shot, u32)>();
        let waiting = Arc::new(AtomicUsize::new(0));
        let folder = save::films(&self.home);
        let count = waiting.clone();
        let writer = std::thread::spawn(move || {
            std::fs::create_dir_all(&folder)?;
            let path = folder.join(format!("NexEvolution {}.mp4", save::now()));
            // Under another name until it is complete, since half a film can't be played.
            let part = path.with_extension("part");
            let write = || {
                let mut film = Film::new(&part, size)?;
                for (shot, at) in from {
                    let picture = shot.wait();
                    count.fetch_sub(1, Ordering::AcqRel);
                    let (raw, row, blue_first) = picture?;
                    film.add(&raw, row, blue_first, at)?;
                }
                film.finish()?;
                std::fs::rename(&part, &path)
            };
            write().inspect_err(|_| {
                let _ = std::fs::remove_file(&part);
            })?;
            Ok(folder)
        });
        let lapse = lapse.map(|hours| (hours * 3600.0 / (LONGEST * RATE) as f64, live.world.age(), self.speed));
        self.menus.recording = Some(Recording { screen: Screen::new(&g.device, &g.view, size[0], size[1]), texture, size, to: Some(to), waiting, writer, began: Instant::now(), last: None, lapse, page: false });
        self.menus.hud.drawer = None;
        if lapse.is_some() {
            self.speed = TURBO;
            self.paused = false;
        }
    }
    pub(super) fn stop_recording(&mut self) {
        let Some(mut r) = self.menus.recording.take() else { return };
        r.to = None;
        if let (Some((_, _, before)), TURBO) = (r.lapse, self.speed) {
            self.speed = before;
        }
        self.menus.developing.push(r.writer);
    }
    /// Whether the time-lapse waits for a picture.
    pub(super) fn film_due(&self) -> bool {
        let (Some(r), Some(l)) = (&self.menus.recording, &self.live) else { return false };
        r.lapse.is_some_and(|(_, next, _)| l.world.age() >= next)
    }

    /// Adds a picture to the film if it is time for one.
    pub(super) fn film(&mut self, alpha: f32) {
        let done = self.menus.developing.iter().position(|w| w.is_finished());
        if let Some(n) = done {
            match self.menus.developing.remove(n).join() {
                Ok(Ok(folder)) => self.tell(fill("Film saved in {}", &[&folder.display()]), BONE),
                Ok(Err(e)) => self.tell(fill("The film could not be saved: {}", &[&e]), TROUBLE),
                Err(_) => self.tell(fill("The film could not be saved: {}", &[&"?"]), TROUBLE),
            }
        }
        if self.menus.recording.as_ref().is_none_or(|r| r.page) {
            return;
        }
        let Some((mut cam, lock)) = self.camera(alpha) else { return self.stop_recording() };
        let (Some(live), Some(g), Some(r)) = (&self.live, &self.gfx, &mut self.menus.recording) else { return };
        if r.writer.is_finished() {
            // The disk is full, for example. The writer tells why.
            return self.stop_recording();
        }
        let at = match &mut r.lapse {
            Some((every, next, _)) => {
                if live.world.age() < *next {
                    return;
                }
                *next = (*next + *every).max(live.world.age() + *every * 0.5);
                r.last.map_or(0, |l| l + 1)
            }
            None => (r.began.elapsed().as_secs_f64() * RATE as f64) as u32,
        };
        if at >= LONGEST * RATE {
            return self.stop_recording();
        }
        // When the writer falls behind, a clip shows the picture before for longer.
        if r.last == Some(at) || r.waiting.load(Ordering::Acquire) > 24 {
            return;
        }
        r.last = Some(at);
        cam.selected = u32::MAX;
        cam.zoom *= r.size[0] as f32 / g.config.width as f32;
        cam.screen = r.size.map(|s| s as f32);
        let mut enc = g.device.create_command_encoder(&Default::default());
        live.view.draw(&g.queue, &mut enc, &g.view, &r.screen, &live.world, cam, lock, &r.texture.create_view(&Default::default()));
        let mut shot = Shot::new(&g.device, &mut enc, &r.texture, 0);
        g.queue.submit([enc.finish()]);
        shot.start();
        r.waiting.fetch_add(1, Ordering::AcqRel);
        if let Some(to) = &r.to {
            let _ = to.send((shot, at));
        }
    }
    /// Waits until all films are on the disk, before the game closes.
    pub(super) fn finish_films(&mut self) {
        self.stop_recording();
        let start = Instant::now();
        while self.menus.developing.iter().any(|w| !w.is_finished()) && start.elapsed().as_secs() < 30 {
            if let Some(g) = &self.gfx {
                let _ = g.device.poll(wgpu::PollType::Poll);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The red light while a film is made. It is never part of the film.
    pub(super) fn filming(&mut self, k: &mut Kit) {
        let Some(r) = self.menus.recording.as_ref().filter(|r| !r.page) else { return };
        let shot = r.last.unwrap_or(0) / RATE;
        let t = match r.lapse {
            Some(_) => fill("Time-lapse {} of {}", &[&clock(shot as f64), &clock(LONGEST as f64)]),
            None => fill("Film {} of {}", &[&clock(shot as f64), &clock(LONGEST as f64)]),
        };
        let wide = k.wide(&t, text(20.0)) + k.wide(tr("Stop"), bold(20.0)) + 100.0;
        let r = Rect::from_center_size(pos2(k.size.x / 2.0, 38.0), vec2(wide, 44.0));
        k.ui.painter().rect_filled(r, 22.0, faint(INK, 0.85));
        k.dot(pos2(r.left() + 26.0, 38.0), 7.0, faint(TROUBLE, 0.65 + 0.35 * (k.time * 4.0).sin()));
        let e = k.plain(pos2(r.left() + 44.0, 38.0), LEFT, t, text(20.0), BONE).right();
        if k.quiet("stop film", pos2(e + 24.0, 38.0), LEFT, tr("Stop"), 20.0, BONE).clicked() {
            self.stop_recording();
        }
    }

    // ---- the menu of the camera ----

    /// Films, pictures and what a player leaves running.
    pub(super) fn camera_drawer(&mut self, k: &mut Kit, area: Rect) {
        let mut pressed = ("", 0.0);
        let filming = self.menus.recording.is_some();
        k.scroll("camera", area, |k, r| {
            let mut y = r.top();
            let list = [
                ("documentary", icons::FILM, tr("Documentary"), tr("The camera finds hunts, births and rare cells by itself")),
                ("clip", icons::CAMERA, if filming { tr("Stop filming") } else { tr("Film") }, tr("Saves a video without the menus, up to a minute")),
                ("photo", icons::PICTURE, tr("Picture"), tr("Saves what you see, without the menus")),
                ("strip", icons::STRIP, tr("Evolution film"), tr("A species morphs from the first cell to today")),
                ("night", icons::MOON, tr("Overnight run"), tr("Full speed while you sleep, and a film in the morning")),
            ];
            for (id, icon, t, about) in list {
                if k.entry(("camera", id), Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 72.0)), Some(icon), t, about, None).clicked() {
                    pressed = (id, 0.0);
                }
                y += 76.0;
            }
            y += 18.0;
            k.head(pos2(r.left() + 2.0, y), tr("Time-lapse"));
            y = k.lines(pos2(r.left() + 2.0, y + 14.0), r.width() - 8.0, tr("The world runs in turbo, and one minute of video shows this much of its time:"), text(17.0), SOFT, Align::Min).bottom() + 10.0;
            let names = LAPSES.map(|h| if h == 1.0 { tr("1 hour").to_string() } else { fill("{} hours", &[&h]) });
            let names: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
            let (new, low) = k.choices("lapse", pos2(r.left(), y), r.width(), &names, None);
            if let Some(n) = new {
                pressed = ("lapse", LAPSES[n]);
            }
            low
        });
        match pressed.0 {
            "documentary" => self.start_documentary(),
            "clip" => self.record(None),
            "photo" => self.menus.photo = true,
            "strip" => match self.richest() {
                Some(n) => self.open_film(n),
                None => self.tell(tr("Nobody is alive to film"), SOFT),
            },
            "night" => self.go(Page::Night),
            "lapse" => self.record(Some(pressed.1)),
            _ => {}
        }
    }
    /// The largest living species that came from another one, or the largest of all.
    fn richest(&self) -> Option<usize> {
        let tree = &self.live.as_ref()?.world.tree;
        (0..tree.lines.len()).filter(|n| tree.lines[*n].now > 0).max_by_key(|n| (tree.real_parent(*n).is_some(), tree.lines[*n].now))
    }
}
