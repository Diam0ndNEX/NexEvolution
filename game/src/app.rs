//! The window, the camera and the menus.
use crate::lang::{fill, german, set_german, tenths, thousands, tr};
use crate::map::{MapPlan, Wish, ABOUT, AREAS};
use crate::save::{self, Count, Moment, Saved, Story};
use crate::tree::{self, Tree};
use crate::species::{Genes, Kind, Start, ESSENTIAL, JOBS, ORGANELLES};
use crate::view::{Camera, Screen, View, ViewPipelines};
use crate::world::{best_adapter, open_device, Cell, LifePipelines, Recipe, Stats, World, BATCH, MUTATION, STEPS_PER_SECOND};
use crate::Options;
use egui::{Color32, RichText};
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalPosition,
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Fullscreen, Window, WindowId},
};

/// Speeds to choose from, and how many normal steps each step stands for at that speed.
const SPEEDS: [(u32, f32); 5] = [(1, 1.0), (4, 1.0), (16, 4.0), (50, 8.0), (100, 8.0)];
/// As fast as the card can go, with only a few pictures a second.
const TURBO: u32 = u32::MAX;
const TEAL: Color32 = Color32::from_rgb(110, 225, 205);
const SOFT: Color32 = Color32::from_rgb(165, 185, 195);
const WARN: Color32 = Color32::from_rgb(255, 190, 90);
const HISTORY: usize = 600;
/// Seconds between two saves of a world.
const SAVE_EVERY: f64 = 120.0;
/// Without a touch for this many seconds, the player counts as away.
const AWAY: f64 = 300.0;

struct Gfx {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    life: LifePipelines,
    view: ViewPipelines,
    screen: Screen,
    egui: egui::Context,
    egui_state: egui_winit::State,
    egui_render: egui_wgpu::Renderer,
    card: String,
}

struct Live {
    world: World,
    view: View,
    first: Option<Stats>,
    now: Option<Stats>,
    history: Vec<Count>,
    history_every: u32,
    history_next: u32,
    selected: Option<(u32, u32)>,
    looked_at: Option<(Cell, Genes, Vec<f32>)>,
    ended: Option<&'static str>,
    /// Where this world is saved. A world seen behind the menu has no place yet.
    folder: Option<PathBuf>,
    saved: Instant,
    saved_age: f64,
}

/// How the world was when the player last touched it.
struct Mark {
    at: Instant,
    age: f64,
    stats: Stats,
    kinds: [u32; 4],
    turbo: bool,
}

/// The story of the time the player was away.
struct Recap {
    away: f64,
    from: f64,
    to: f64,
    before: [u32; 4],
    after: [u32; 4],
    low: [u32; 4],
    high: [u32; 4],
    history: Vec<Count>,
    /// Born, eaten, starved, old.
    counts: [u32; 4],
    /// Species that appeared and died out, then the last things that happened.
    news: [usize; 2],
    events: Vec<(bool, String)>,
}

/// Steps that the card is still working on.
struct Flight {
    sent: Instant,
    steps: u32,
    done: Arc<AtomicBool>,
}

struct App {
    options: Options,
    gfx: Option<Gfx>,
    live: Option<Live>,
    menu: bool,
    center: [f32; 2],
    zoom: f32,
    goal: f32,
    follow: bool,
    /// Which page of the inspector is open.
    page: usize,
    speed: u32,
    paused: bool,
    last: Instant,
    owed: f64,
    since_step: f64,
    fps: f64,
    real_speed: f64,
    measured: (Instant, f64),
    /// How many steps to send to the card at once.
    bundle: f64,
    flights: VecDeque<Flight>,
    /// When the last bundle was done.
    landed: Instant,
    drawn: Instant,
    /// The shortest time between two pictures, a little less than the screen takes.
    refresh: f64,
    dragging: bool,
    moved: f64,
    cursor: PhysicalPosition<f64>,
    click: Option<[f32; 2]>,
    cells: u32,
    one_cell: bool,
    plan: Start,
    picked: u32,
    map: MapPlan,
    seed: u32,
    shown: bool,
    home: PathBuf,
    /// Writes a world to disk beside the game.
    writer: Option<JoinHandle<std::io::Result<()>>>,
    worlds: Vec<Saved>,
    /// The world whose delete button was pressed once.
    doomed: Option<PathBuf>,
    moments: Option<Vec<Moment>>,
    family: bool,
    mutation: f32,
    mark: Option<Mark>,
    recap: Option<Recap>,
    trouble: Option<String>,
    /// Seconds each frame took, for `--bench`.
    frames: Vec<f64>,
}

impl Gfx {
    async fn new(window: Arc<Window>, event_loop: &ActiveEventLoop) -> Result<Self, String> {
        let mut found: Option<(wgpu::Surface<'static>, wgpu::Adapter)> = None;
        for backends in [wgpu::Backends::VULKAN, wgpu::Backends::DX12] {
            let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
            desc.backends = backends;
            let instance = wgpu::Instance::new(desc);
            let Ok(surface) = instance.create_surface(window.clone()) else { continue };
            if let Some(a) = best_adapter(&instance, backends, Some(&surface)).await {
                let dedicated = a.get_info().device_type == wgpu::DeviceType::DiscreteGpu;
                if found.is_none() || dedicated {
                    found = Some((surface, a));
                }
                if dedicated {
                    break;
                }
            }
        }
        let (surface, adapter) = found.ok_or("No graphics card with Vulkan or DirectX 12 was found. Please update the graphics driver.")?;
        let (device, queue) = open_device(&adapter).await?;
        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).ok_or("This screen is not supported.")?;
        config.format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(config.format);
        config.present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) { wgpu::PresentMode::Mailbox } else { wgpu::PresentMode::Fifo };
        surface.configure(&device, &config);
        let egui = egui::Context::default();
        let mut look = egui::Visuals::dark();
        look.override_text_color = Some(Color32::from_rgb(215, 226, 232));
        egui.set_visuals(look);
        let egui_state = egui_winit::State::new(egui.clone(), egui::ViewportId::ROOT, event_loop, Some(window.scale_factor() as f32), None, None);
        let view = ViewPipelines::new(&device, config.format);
        Ok(Self {
            egui_render: egui_wgpu::Renderer::new(&device, config.format, Default::default()),
            life: LifePipelines::new(&device),
            screen: Screen::new(&device, &view, config.width, config.height),
            card: adapter.get_info().name,
            view,
            window,
            surface,
            config,
            device,
            queue,
            egui,
            egui_state,
        })
    }
    fn resize(&mut self, w: u32, h: u32) {
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
        self.screen = Screen::new(&self.device, &self.view, w, h);
    }
}

fn clock(s: f64) -> String {
    let s = s as u64;
    if s >= 3600 {
        fill("{} h {} min", &[&(s / 3600), &format!("{:02}", s / 60 % 60)])
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}
fn ago(when: u64) -> String {
    match save::now().saturating_sub(when) / 60 {
        0 => tr("just now").into(),
        m @ 1..=59 => fill("{} min ago", &[&m]),
        m @ 60..=1439 => fill("{} h ago", &[&(m / 60)]),
        1440..=2879 => tr("1 day ago").into(),
        m => fill("{} days ago", &[&(m / 1440)]),
    }
}
/// Says what happened, for lists.
fn tell(tree: &Tree, e: &tree::Event) -> String {
    let at = clock(e.age);
    let line = tree.lines.get(e.species as usize);
    match (e.what, line) {
        (tree::SPECIES_GONE, Some(l)) => fill("At {}: {} died out ({})", &[&at, &l.name(), &tr(Kind::ALL[l.genes.kind as usize % 4].name())]),
        (tree::SPECIES_NEW, Some(l)) => {
            let from = tree.real_parent(e.species as usize).map_or("?", |p| tree.lines[p].name());
            fill("At {}: {} evolved from {}", &[&at, &l.name(), &from])
        }
        (tree::JOINED, _) => fill("At {}: a swallowed cell lived on inside its eater", &[&at]),
        _ => fill("At {}: the last living cell died", &[&at]),
    }
}
/// The colour that cells with this gene have in the water.
fn hue_color(h: f32) -> Color32 {
    let c = |shift: f32| {
        let v = 0.5 + 0.5 * (std::f32::consts::TAU * (shift + h)).cos();
        (70.0 + 185.0 * (v * v * 1.3).min(1.0)) as u8
    };
    Color32::from_rgb(c(0.0), c(0.33), c(0.67))
}
/// Draws one line for each kind of cell.
fn chart(ui: &mut egui::Ui, size: [f32; 2], history: &[Count]) {
    let (r, _) = ui.allocate_exact_size(size.into(), egui::Sense::hover());
    let (Some(first), Some(last)) = (history.first(), history.last()) else { return };
    let top = history.iter().flat_map(|h| &h[1..]).copied().max().unwrap_or(1).max(1) as f32;
    let span = (last[0] - first[0]).max(1) as f32;
    for (k, kind) in Kind::ALL.into_iter().enumerate() {
        let pts: Vec<egui::Pos2> =
            history.iter().map(|h| [r.left() + r.width() * (h[0] - first[0]) as f32 / span, r.bottom() - 2.0 - (r.height() - 4.0) * h[k + 1] as f32 / top].into()).collect();
        ui.painter().add(egui::Shape::line(pts, egui::Stroke::new(1.8, kind_color(kind))));
    }
}
fn kind_color(k: Kind) -> Color32 {
    match k {
        Kind::Plant => Color32::from_rgb(90, 220, 110),
        Kind::Grazer => Color32::from_rgb(255, 150, 95),
        Kind::Hunter => Color32::from_rgb(230, 115, 255),
        Kind::Simple => Color32::from_rgb(110, 170, 255),
    }
}
fn panel() -> egui::Frame {
    egui::Frame::new().fill(Color32::from_rgba_unmultiplied(6, 14, 24, 215)).corner_radius(14).inner_margin(14)
}
fn main_button(t: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(t).size(17.0).color(Color32::from_rgb(5, 30, 32))).fill(TEAL).corner_radius(9).min_size([170.0, 42.0].into())
}
fn small_button(t: &str, on: bool) -> egui::Button<'_> {
    let (fill, text) = if on { (TEAL, Color32::from_rgb(5, 30, 32)) } else { (Color32::from_rgb(28, 42, 54), Color32::WHITE) };
    egui::Button::new(RichText::new(t).size(15.0).color(text)).fill(fill).corner_radius(8).min_size([40.0, 32.0].into())
}
fn bar(ui: &mut egui::Ui, label: &'static str, value: f32, text: String, color: Color32) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size([102.0, 16.0].into(), egui::Sense::hover());
        ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, tr(label), egui::FontId::proportional(13.0), SOFT);
        let (r, _) = ui.allocate_exact_size([112.0, 9.0].into(), egui::Sense::hover());
        ui.painter().rect_filled(r, 4.0, Color32::from_rgb(28, 42, 54));
        let mut f = r;
        f.set_width(r.width() * value.clamp(0.0, 1.0));
        ui.painter().rect_filled(f, 4.0, color);
        ui.label(RichText::new(text).size(13.0));
    });
}

/// The message to show if a save went wrong.
fn saved(result: std::thread::Result<std::io::Result<()>>) -> Option<String> {
    let e = match result {
        Ok(Ok(())) => return None,
        Ok(Err(e)) => e.to_string(),
        Err(_) => "?".into(),
    };
    Some(fill("Could not save the world: {}", &[&e]))
}

impl App {
    fn begin(&mut self) {
        self.save();
        let g = self.gfx.as_ref().unwrap();
        self.live = None;
        let _ = g.device.poll(wgpu::PollType::wait_indefinitely());
        let recipe = Recipe { scale: self.cells, one_cell: self.one_cell, start: self.plan, map: self.map, seed: self.seed, balance: self.options.balance, mutation: self.mutation };
        let world = World::new(&g.device, &g.queue, &g.life, recipe);
        self.enter(world, None);
    }

    /// Shows a world, either new or with the story it was saved with.
    fn enter(&mut self, world: World, story: Option<(Story, PathBuf)>) {
        let g = self.gfx.as_ref().unwrap();
        let fit = (g.config.width as f32 / world.size[0]).min(g.config.height as f32 / world.size[1]);
        self.center = [world.size[0] / 2.0, world.size[1] / 2.0];
        self.zoom = fit;
        self.goal = fit;
        let alone = world.recipe.one_cell && story.is_none();
        if alone {
            // Start close to the very first cell.
            self.center[1] = world.size[1] * 0.12;
            self.zoom = 40.0;
            self.goal = 40.0;
        }
        let view = View::new(&g.device, &g.view, &world);
        self.live = Some(Live {
            world,
            view,
            first: None,
            now: None,
            history: Vec::new(),
            history_every: 30,
            history_next: 0,
            selected: alone.then_some((0, 0)),
            looked_at: None,
            ended: None,
            folder: None,
            saved: Instant::now(),
            saved_age: -1.0,
        });
        if let (Some(l), Some((s, folder))) = (&mut self.live, story) {
            l.history_next = s.history.last().map_or(0, |h| h[0] + s.history_every);
            l.history = s.history;
            l.history_every = s.history_every.max(1);
            l.folder = Some(folder);
            l.saved_age = s.age;
        }
        self.mark = None;
        self.follow = alone;
        self.owed = 0.0;
        self.since_step = 0.0;
        self.flights.clear();
        self.measured = (Instant::now(), 0.0);
        self.last = Instant::now();
    }

    /// Copies the world to disk. The copying is quick and the writing happens beside the game.
    fn save(&mut self) {
        let (Some(g), Some(live)) = (self.gfx.as_ref(), self.live.as_mut()) else { return };
        let (Some(folder), Some(now)) = (live.folder.clone(), live.now.as_ref()) else { return };
        if live.world.age() == live.saved_age {
            return;
        }
        // Only one save at a time.
        if let Some(w) = self.writer.take() {
            let _ = g.device.poll(wgpu::PollType::wait_indefinitely());
            self.trouble = saved(w.join());
        }
        let kinds = now.kinds;
        let export = live.world.export(&g.device, &g.queue, &g.life);
        let story = Story {
            recipe: live.world.recipe,
            age: live.world.age(),
            tick: live.world.tick(),
            kinds,
            history: live.history.clone(),
            history_every: live.history_every,
            tree: live.world.tree.clone(),
        };
        live.saved = Instant::now();
        live.saved_age = story.age;
        self.writer = Some(std::thread::spawn(move || save::write(&folder, &story, export)));
    }

    /// Waits until the last save is safely on disk.
    fn finish_saving(&mut self) {
        if let (Some(g), Some(w)) = (&self.gfx, self.writer.take()) {
            let _ = g.device.poll(wgpu::PollType::wait_indefinitely());
            self.trouble = saved(w.join());
        }
    }

    fn autosave(&mut self) {
        if self.writer.as_ref().is_some_and(|w| w.is_finished()) {
            self.finish_saving();
            if self.moments.is_some() {
                self.moments = self.live.as_ref().and_then(|l| l.folder.as_ref()).map(|f| save::moments(f));
            }
            if self.menu {
                self.worlds = save::worlds(&self.home);
            }
        }
        let Some(live) = &self.live else { return };
        let Some(now) = &live.now else { return };
        // The very start is worth keeping. A dead world is saved once, so it never pushes out the living past.
        let due = live.saved_age < 0.0 || (live.saved.elapsed().as_secs_f64() > SAVE_EVERY && !self.paused);
        let over = now.alive == 0 && live.world.tree.events.iter().any(|e| e.what == tree::LIFE_GONE && e.age <= live.saved_age);
        if due && !over && !self.menu && self.writer.is_none() {
            self.save();
        }
    }

    /// Goes to a saved moment. The present is saved first.
    fn travel(&mut self, path: &Path) {
        self.save();
        self.finish_saving();
        let g = self.gfx.as_ref().unwrap();
        let back = save::read(path).map_err(|e| e.to_string()).and_then(|(mut story, raw)| {
            // Make room on the card before the other world comes in.
            self.live = None;
            let _ = g.device.poll(wgpu::PollType::wait_indefinitely());
            let world = World::restore(&g.device, &g.queue, &g.life, story.recipe, story.age, story.tick, std::mem::take(&mut story.tree), &raw);
            world.map(|w| (w, story)).ok_or_else(|| tr("the save is damaged").to_string())
        });
        match back {
            Ok((world, story)) => {
                let r = story.recipe;
                (self.cells, self.one_cell, self.plan, self.map, self.seed, self.mutation) = (r.scale, r.one_cell, r.start, r.map, r.seed, r.mutation);
                if let Start::Pick(bits) = r.start {
                    self.picked = bits;
                }
                self.enter(world, Some((story, path.parent().unwrap_or(path).to_path_buf())));
                self.menu = false;
                self.moments = None;
                self.recap = None;
                self.trouble = None;
            }
            Err(e) => {
                self.trouble = Some(fill("Could not open this world: {}", &[&e]));
                if self.live.is_none() {
                    self.begin();
                    self.menu = true;
                }
            }
        }
    }

    fn open_menu(&mut self) {
        self.save();
        self.menu = true;
        self.doomed = None;
        self.moments = None;
        self.recap = None;
        self.family = false;
        self.worlds = save::worlds(&self.home);
    }

    /// The player did something. After a longer absence, tell them what they missed.
    fn touched(&mut self) {
        let turbo = self.speed == TURBO && !self.paused;
        let Some(live) = &self.live else { return };
        let (Some(now), false) = (&live.now, self.menu) else {
            self.mark = None;
            return;
        };
        let kinds = now.kinds;
        if let Some(m) = &self.mark {
            let away = m.at.elapsed().as_secs_f64();
            if away > if m.turbo { AWAY / 5.0 } else { AWAY } && live.world.age() - m.age > 60.0 {
                let from = (m.age * STEPS_PER_SECOND) as u32;
                let history: Vec<Count> = live.history.iter().copied().filter(|h| h[0] >= from).collect();
                let (mut low, mut high) = ([0; 4], [0; 4]);
                for k in 0..4 {
                    let all = || history.iter().map(|h| h[k + 1]).chain([m.kinds[k], kinds[k]]);
                    low[k] = all().min().unwrap_or(0);
                    high[k] = all().max().unwrap_or(0);
                }
                let s = &m.stats;
                self.recap = Some(Recap {
                    away,
                    from: m.age,
                    to: live.world.age(),
                    before: m.kinds,
                    after: kinds,
                    low,
                    high,
                    history,
                    counts: [now.born - s.born, now.eaten - s.eaten, now.starved - s.starved, now.old - s.old],
                    news: [tree::SPECIES_NEW, tree::SPECIES_GONE].map(|w| live.world.tree.events.iter().filter(|e| e.what == w && e.age > m.age).count()),
                    events: live.world.tree.events.iter().rev().filter(|e| e.age > m.age).take(6).map(|e| (e.what == tree::SPECIES_GONE || e.what == tree::LIFE_GONE, tell(&live.world.tree, e))).collect(),
                });
            }
        }
        self.mark = Some(Mark { at: Instant::now(), age: live.world.age(), stats: now.clone(), kinds, turbo });
    }

    fn step_world(&mut self, dt: f64) {
        let (g, live) = (self.gfx.as_ref().unwrap(), self.live.as_mut().unwrap());
        // How fast the world really runs, over the last second or so.
        let since = self.measured.0.elapsed().as_secs_f64();
        if since > 1.0 {
            self.real_speed = (live.world.age() - self.measured.1) / since;
            self.measured = (Instant::now(), live.world.age());
        }
        while let Some(f) = self.flights.front().filter(|f| f.done.load(Ordering::Acquire)) {
            // Send more next time if there was time to spare, and less if the picture would suffer.
            let took = f.sent.max(self.landed).elapsed().as_secs_f64();
            if took > if self.speed == TURBO { 0.05 } else { 0.006 } {
                self.bundle = (f.steps as f64 * 0.8).max(1.0);
            } else if f.steps as f64 >= self.bundle.floor() {
                self.bundle = (self.bundle * 1.2).min(BATCH as f64 - 1.0);
            }
            self.landed = Instant::now();
            self.flights.pop_front();
        }
        if self.paused {
            return;
        }
        if self.speed == 1 {
            // Half a step at a time, so the work is spread evenly over the frames.
            let half = 0.5 / STEPS_PER_SECOND;
            self.owed += dt;
            self.since_step += dt;
            let mut done = 0;
            while self.owed >= half && done < 2 {
                if live.world.half_step(&g.device, &g.queue, &g.life) {
                    self.since_step = self.owed - half;
                }
                self.owed -= half;
                done += 1;
            }
            self.owed = self.owed.min(half);
            return;
        }
        // Fast: send a bundle of steps, as many as the card can finish without slowing the picture.
        let stride = SPEEDS.iter().find(|s| s.0 == self.speed).map_or(8.0, |s| s.1);
        let rate = self.speed.min(100_000) as f64 * STEPS_PER_SECOND / stride as f64;
        // Time that can't be caught up with is dropped.
        self.owed = (self.owed + dt * rate).min((rate * 0.1).max(4.0));
        self.since_step = 1.0;
        // One bundle waits while another runs, so the card never stands still.
        while self.owed >= 1.0 && self.flights.len() < 2 {
            let steps = self.owed.min(self.bundle).max(1.0) as u32;
            live.world.steps(&g.device, &g.queue, &g.life, steps, stride);
            self.owed -= steps as f64;
            let done = Arc::new(AtomicBool::new(false));
            let signal = done.clone();
            g.queue.on_submitted_work_done(move || signal.store(true, Ordering::Release));
            self.flights.push_back(Flight { sent: Instant::now(), steps, done });
        }
    }

    /// Watches the whole world for the first half and zooms in for the second.
    fn bench(&mut self, dt: f64, seconds: f64, event_loop: &ActiveEventLoop) {
        self.frames.push(dt);
        let age: f64 = self.frames.iter().sum();
        if age < seconds * 0.5 {
            return;
        }
        self.goal = 12.0;
        if age < seconds || event_loop.exiting() {
            return;
        }
        let g = self.gfx.as_ref().unwrap();
        let alive = self.live.as_ref().and_then(|l| l.now.as_ref()).map_or(0, |s| s.alive);
        let mut text = format!("{}, {} x {}, world for {}, {alive} cells alive, running at {:.1}x\n", g.card, g.config.width, g.config.height, self.cells, self.real_speed);
        let mut t = 0.0;
        let split = self.frames.iter().position(|d| {
            t += d;
            t >= seconds * 0.5
        });
        let (far, near) = self.frames.split_at(split.unwrap_or(0));
        for (name, part) in [("whole world", far), ("close up", near)] {
            // The first frames include loading.
            let mut part = part[30.min(part.len() / 4)..].to_vec();
            part.sort_by(f64::total_cmp);
            let slow = &part[part.len() - part.len().div_ceil(100)..];
            let fps = |v: &[f64]| v.len() as f64 / v.iter().sum::<f64>().max(1e-9);
            text += &format!("{name}: {:.0} fps, slowest 1% {:.0} fps\n", fps(&part), fps(slow));
        }
        print!("{text}");
        if let Some(Err(e)) = self.options.out.as_ref().map(|p| std::fs::write(p, &text)) {
            crate::report_error(&e.to_string());
        }
        event_loop.exit();
    }

    fn listen(&mut self) {
        let (g, live) = (self.gfx.as_ref().unwrap(), self.live.as_mut().unwrap());
        let had_click = self.click;
        if live.world.ask_stats(&g.device, &g.queue, &g.life, self.click) {
            self.click = None;
        }
        if had_click.is_some() && self.click.is_none() {
            // The answer to this click arrives with the next count.
            live.selected = Some((u32::MAX, 0));
        }
        if let Some(s) = live.world.stats(&g.queue) {
            if let Some((u32::MAX, _)) = live.selected {
                live.selected = s.nearest.map(|n| (n, 0));
                live.looked_at = None;
                self.follow = live.selected.is_some() && self.follow;
            }
            if s.tick >= live.history_next {
                live.history_next = s.tick + live.history_every;
                let [a, b, c, d] = s.kinds;
                live.history.push([s.tick, a, b, c, d]);
                if live.history.len() > HISTORY {
                    // Keep the whole story: drop every second point and note them half as often.
                    live.history = live.history.iter().copied().step_by(2).collect();
                    live.history_every *= 2;
                }
            }
            live.first.get_or_insert_with(|| s.clone());
            live.now = Some(s);
        }
        if let Some((slot, seed)) = live.selected.filter(|s| s.0 != u32::MAX) {
            live.world.ask_cell(&g.device, &g.queue, slot);
            if let Some((from, c, genes, signals)) = live.world.cell() {
                if from == slot {
                    if seed == 0 {
                        live.selected = Some((slot, c.seed));
                        live.ended = None;
                    }
                    if c.alive == 0 {
                        live.ended = Some("This cell has died.");
                    } else if seed != 0 && c.seed != seed {
                        // After a division, keep watching the daughter in the same place.
                        if c.parent == seed {
                            live.selected = Some((slot, c.seed));
                        } else {
                            live.ended = Some("This cell has died.");
                        }
                    }
                    if live.ended.is_some() {
                        live.selected = None;
                        self.follow = false;
                    } else {
                        live.looked_at = Some((c, genes, signals));
                    }
                }
            }
        }
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f64();
        self.last = now;
        self.step_world(dt.min(0.1));
        self.listen();
        if self.mark.is_none() {
            self.touched();
        }
        self.autosave();
        // Pictures nobody can see would only take power from the world. At high speeds the world
        // gets nearly everything, and turbo draws just now and then.
        let gap = match self.speed {
            _ if self.paused || self.menu => self.refresh,
            TURBO => 0.2,
            16.. => 1.0 / 75.0,
            _ => self.refresh,
        };
        let dt = self.drawn.elapsed().as_secs_f64();
        if dt < gap {
            let _ = self.gfx.as_ref().unwrap().device.poll(wgpu::PollType::Poll);
            std::thread::sleep(Duration::from_micros(200));
            return;
        }
        self.drawn = Instant::now();
        self.fps += (1.0 / dt - self.fps) * 0.05;
        if let Some(seconds) = self.options.bench {
            self.bench(dt, seconds, event_loop);
        }
        let size = self.live.as_ref().unwrap().world.size;
        self.center[0] = self.center[0].rem_euclid(size[0]);
        // Never show the same place twice.
        let least = self.gfx.as_ref().unwrap().config.width as f32 / size[0];
        self.goal = self.goal.max(least);
        self.center[1] = self.center[1].clamp(0.0, size[1]);
        self.zoom *= (self.goal / self.zoom).powf(1.0 - (-12.0 * dt as f32).exp());
        let alpha = (self.since_step * STEPS_PER_SECOND).clamp(0.0, 1.0) as f32;
        if let (true, Some((c, _, _))) = (self.follow, self.live.as_ref().and_then(|l| l.looked_at.as_ref())) {
            let k = 1.0 - (-8.0 * dt as f32).exp();
            let wide = self.live.as_ref().unwrap().world.size[0];
            let ahead = c.pos[0] - self.center[0];
            self.center[0] += (ahead - wide * (ahead / wide).round()) * k;
            self.center[1] += (c.pos[1] - self.center[1]) * k;
        }

        let g = self.gfx.as_mut().unwrap();
        let target = match g.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) => t,
            wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                drop(t);
                g.surface.configure(&g.device, &g.config);
                return;
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                g.surface.configure(&g.device, &g.config);
                return;
            }
            _ => return,
        };
        let input = g.egui_state.take_egui_input(&g.window);
        let ctx = g.egui.clone();
        let out = ctx.run_ui(input, |ui| self.ui(ui.ctx(), event_loop));
        let g = self.gfx.as_mut().unwrap();
        g.egui_state.handle_platform_output(&g.window, out.platform_output);
        let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
        let live = self.live.as_ref().unwrap();
        let view = target.texture.create_view(&Default::default());
        let mut enc = g.device.create_command_encoder(&Default::default());
        let cam = Camera {
            center: self.center,
            zoom: self.zoom,
            alpha: if self.paused { 1.0 } else { alpha },
            screen: [g.config.width as f32, g.config.height as f32],
            time: (live.world.age() % 100_000.0) as f32 + if self.paused { 0.0 } else { self.since_step.min(0.1) as f32 },
            selected: live.selected.map_or(u32::MAX, |s| s.0),
            ..bytemuck::Zeroable::zeroed()
        };
        live.view.draw(&g.queue, &mut enc, &g.view, &g.screen, &live.world, cam, &view);
        for (id, deltas) in &out.textures_delta.set {
            for delta in deltas {
                g.egui_render.update_texture(&g.device, &g.queue, *id, delta);
            }
        }
        let desc = egui_wgpu::ScreenDescriptor { size_in_pixels: [g.config.width, g.config.height], pixels_per_point: out.pixels_per_point };
        let extra = g.egui_render.update_buffers(&g.device, &g.queue, &mut enc, &jobs, &desc);
        {
            let mut pass = enc
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("menus"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            g.egui_render.render(&mut pass, &jobs, &desc);
        }
        for id in &out.textures_delta.free {
            g.egui_render.free_texture(id);
        }
        g.queue.submit(extra.into_iter().chain([enc.finish()]));
        g.window.pre_present_notify();
        g.queue.present(target);
        let _ = g.device.poll(wgpu::PollType::Poll);
        if !self.shown {
            self.shown = true;
            g.window.set_visible(true);
        }
    }

    fn ui(&mut self, ctx: &egui::Context, event_loop: &ActiveEventLoop) {
        if self.menu {
            return self.start_menu(ctx, event_loop);
        }
        self.overview(ctx);
        self.time_bar(ctx);
        self.rewind(ctx);
        self.recap(ctx);
        self.family_tree(ctx);
        self.inspector(ctx);
    }

    fn start_menu(&mut self, ctx: &egui::Context, event_loop: &ActiveEventLoop) {
        self.your_worlds(ctx);
        let playing = self.live.as_ref().is_some_and(|l| l.folder.is_some());
        egui::Area::new(egui::Id::unique("start")).anchor(egui::Align2::LEFT_CENTER, [28.0, 0.0]).show(ctx, |ui| {
            panel().inner_margin(26).show(ui, |ui| {
                ui.set_max_width(430.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("NexEvolution").size(34.0).color(Color32::WHITE));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for (de, t) in [(true, "Deutsch"), (false, "English")] {
                            if ui.add(small_button(t, german() == de)).clicked() {
                                set_german(de);
                                let _ = std::fs::create_dir_all(&self.home).and_then(|_| std::fs::write(self.home.join("language.txt"), if de { "de" } else { "en" }));
                            }
                        }
                    });
                });
                ui.label(RichText::new(tr("Watch life feed, divide and die in a glowing sea.")).size(16.0).color(SOFT));
                ui.add_space(14.0);
                ui.label(RichText::new(tr("How should life begin?")).size(15.0));
                ui.horizontal(|ui| {
                    if ui.add(small_button(tr("Many cells"), !self.one_cell)).clicked() {
                        self.one_cell = false;
                        self.begin();
                    }
                    if ui.add(small_button(tr("One single cell"), self.one_cell)).clicked() {
                        self.one_cell = true;
                        self.begin();
                    }
                });
                ui.add_space(8.0);
                ui.label(RichText::new(tr("What are the first cells made of?")).size(15.0));
                ui.horizontal(|ui| {
                    let picking = matches!(self.plan, Start::Pick(_));
                    for (plan, t, hint) in [
                        (Start::Early, "Early life", "Simple cells like the first on Earth: a membrane, ribosomes and loose DNA"),
                        (Start::Full, "Full cells", "Plants, grazers and hunters with every organelle they need"),
                        (Start::Pick(self.picked), "My own pick", "Choose which organelles the first cells have"),
                    ] {
                        let on = self.plan == plan || (picking && matches!(plan, Start::Pick(_)));
                        if ui.add(small_button(tr(t), on)).on_hover_text(tr(hint)).clicked() {
                            self.plan = plan;
                            self.begin();
                        }
                    }
                });
                if matches!(self.plan, Start::Pick(_)) {
                    ui.add_space(4.0);
                    let mut changed = false;
                    egui::Grid::new("organelles").spacing([14.0, 4.0]).show(ui, |ui| {
                        for (n, name) in ORGANELLES.iter().enumerate() {
                            let bit = 1 << n;
                            let mut on = self.picked & bit != 0;
                            let tick = egui::Checkbox::new(&mut on, RichText::new(tr(name)).size(13.0));
                            if ui.add_enabled(ESSENTIAL & bit == 0, tick).on_hover_text(tr(JOBS[n])).changed() {
                                self.picked ^= bit;
                                changed = true;
                            }
                            if n % 3 == 2 {
                                ui.end_row();
                            }
                        }
                    });
                    if changed {
                        self.plan = Start::Pick(self.picked);
                        self.begin();
                    }
                }
                ui.add_space(8.0);
                ui.label(RichText::new(tr("World size, with room for up to this many cells")).size(15.0));
                ui.horizontal(|ui| {
                    for n in [20_000, 50_000, 100_000, 200_000] {
                        if ui.add(small_button(&thousands(n), self.cells == n)).clicked() {
                            self.cells = n;
                            self.begin();
                        }
                    }
                });
                ui.add_space(8.0);
                ui.label(RichText::new(tr("How fast genes change")).size(15.0));
                ui.horizontal(|ui| {
                    for (rate, t) in [(0.0, "Never"), (0.1, "Slowly"), (MUTATION, "Normal"), (0.9, "Wildly")] {
                        if ui.add(small_button(tr(t), self.mutation == rate)).clicked() {
                            self.mutation = rate;
                            self.begin();
                        }
                    }
                });
                ui.add_space(8.0);
                ui.label(RichText::new(tr("Areas of the sea")).size(15.0));
                let here = self.live.as_ref().map_or([false; 6], |l| l.world.has);
                let mut changed = false;
                egui::Grid::new("areas").spacing([10.0, 4.0]).show(ui, |ui| {
                    for n in 0..AREAS.len() {
                        let color = if here[n] { TEAL } else { Color32::GRAY };
                        ui.label(RichText::new(tr(AREAS[n])).size(13.5).color(color)).on_hover_text(tr(ABOUT[n]));
                        ui.horizontal(|ui| {
                            for (wish, t) in [(Wish::Any, "Random"), (Wish::Always, "Yes"), (Wish::Never, "No")] {
                                let button = small_button(tr(t), self.map.areas[n] == wish).min_size([44.0, 24.0].into());
                                if ui.add(button).clicked() && self.map.areas[n] != wish {
                                    self.map.areas[n] = wish;
                                    changed = true;
                                }
                            }
                        });
                        ui.end_row();
                    }
                });
                if changed {
                    self.begin();
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ui.add(main_button(tr(if playing { "Keep watching" } else { "Start this world" }))).clicked() {
                        self.menu = false;
                        if let Some(l) = self.live.as_mut().filter(|l| l.folder.is_none()) {
                            l.folder = Some(save::new_folder(&self.home));
                        }
                    }
                    if ui.add(small_button(tr("Surprise me"), false).min_size([110.0, 42.0].into())).on_hover_text(tr("Makes another sea at random, within your filters")).clicked() {
                        self.seed = self.seed.wrapping_add(1);
                        self.begin();
                    }
                    if ui.add(small_button(tr("Quit"), false).min_size([70.0, 42.0].into())).clicked() {
                        event_loop.exit();
                    }
                });
                ui.add_space(6.0);
                ui.label(RichText::new(&self.gfx.as_ref().unwrap().card).size(12.0).color(Color32::GRAY));
            });
        });
    }

    fn your_worlds(&mut self, ctx: &egui::Context) {
        if self.worlds.is_empty() && self.trouble.is_none() {
            return;
        }
        let mut open = None;
        egui::Area::new(egui::Id::unique("worlds")).anchor(egui::Align2::RIGHT_CENTER, [-28.0, 0.0]).show(ctx, |ui| {
            panel().inner_margin(20).show(ui, |ui| {
                ui.set_width(330.0);
                if let Some(t) = &self.trouble {
                    ui.label(RichText::new(t).size(14.0).color(WARN));
                }
                ui.label(RichText::new(tr("Your worlds")).size(21.0).color(Color32::WHITE));
                egui::ScrollArea::vertical().max_height(ui.ctx().content_rect().height() - 160.0).show(ui, |ui| {
                    for w in &self.worlds {
                        let last = w.moments.last().unwrap();
                        ui.add_space(8.0);
                        ui.label(RichText::new(fill("World age {}, {} cells", &[&clock(last.age), &thousands(last.alive)])).size(15.0));
                        ui.label(RichText::new(fill("{}, {} MB on disk", &[&ago(last.when), &w.bytes().div_ceil(1_000_000)])).size(12.5).color(SOFT));
                        ui.horizontal(|ui| {
                            if ui.add(small_button(tr("Continue"), false)).clicked() {
                                open = Some(last.path.clone());
                            }
                            let sure = self.doomed.as_ref() == Some(&w.folder);
                            let t = if sure { tr("Really delete?") } else { tr("Delete") };
                            if ui.add(small_button(t, false)).on_hover_text(tr("Removes this world and all its saved moments for good")).clicked() {
                                if sure {
                                    if self.live.as_ref().is_some_and(|l| l.folder.as_ref() == Some(&w.folder)) {
                                        // It stays on screen, but no longer has a place on disk.
                                        self.live.as_mut().unwrap().folder = None;
                                    }
                                    if let Some(p) = self.writer.take() {
                                        let _ = self.gfx.as_ref().unwrap().device.poll(wgpu::PollType::wait_indefinitely());
                                        let _ = p.join();
                                    }
                                    let _ = save::delete(&w.folder);
                                }
                                self.doomed = (!sure).then(|| w.folder.clone());
                            }
                        });
                    }
                });
            });
        });
        self.worlds.retain(|w| w.folder.exists());
        if let Some(p) = open {
            self.travel(&p);
        }
    }

    /// The list of moments to go back to.
    fn rewind(&mut self, ctx: &egui::Context) {
        let Some(moments) = &self.moments else { return };
        let (mut go, mut close) = (None, false);
        egui::Area::new(egui::Id::unique("rewind")).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -84.0]).show(ctx, |ui| {
            panel().show(ui, |ui| {
                ui.set_width(430.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("Go back to a saved moment")).size(18.0).color(Color32::WHITE));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| close = ui.add(small_button(tr("Close"), false)).clicked());
                });
                ui.label(RichText::new(tr("The world saves itself every two minutes. The present is saved too, so you can return to it.")).size(12.5).color(SOFT));
                ui.add_space(4.0);
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    for m in moments.iter().rev() {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(fill("World age {}, {} cells", &[&clock(m.age), &thousands(m.alive)])).size(14.0));
                            ui.label(RichText::new(ago(m.when)).size(12.5).color(SOFT));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.add_space(12.0);
                                if ui.add(small_button(tr("Go there"), false).min_size([40.0, 26.0].into())).clicked() {
                                    go = Some(m.path.clone());
                                }
                            });
                        });
                    }
                });
            });
        });
        if close {
            self.moments = None;
        }
        if let Some(p) = go {
            self.travel(&p);
        }
    }

    fn recap(&mut self, ctx: &egui::Context) {
        let Some(r) = &self.recap else { return };
        let (mut close, mut rewind) = (false, false);
        egui::Area::new(egui::Id::unique("recap")).anchor(egui::Align2::CENTER_CENTER, [0.0, -20.0]).show(ctx, |ui| {
            panel().inner_margin(24).show(ui, |ui| {
                ui.set_width(460.0);
                ui.label(RichText::new(tr("While you were away")).size(26.0).color(Color32::WHITE));
                ui.label(RichText::new(fill("{} passed in the world, in {} of your time.", &[&clock(r.to - r.from), &clock(r.away)])).size(15.0).color(SOFT));
                ui.add_space(8.0);
                chart(ui, [460.0, 110.0], &r.history);
                ui.add_space(8.0);
                egui::Grid::new("recap").num_columns(5).spacing([26.0, 5.0]).show(ui, |ui| {
                    ui.label("");
                    for t in [tr("Before"), tr("Now"), tr("Lowest"), tr("Highest")] {
                        ui.label(RichText::new(t).size(13.0).color(SOFT));
                    }
                    ui.end_row();
                    for (k, kind) in Kind::ALL.into_iter().enumerate().filter(|(k, _)| r.high[*k] > 0) {
                        ui.label(RichText::new(tr(kind.name())).size(15.0).color(kind_color(kind)));
                        for v in [r.before[k], r.after[k], r.low[k], r.high[k]] {
                            ui.label(RichText::new(thousands(v)).size(15.0));
                        }
                        ui.end_row();
                    }
                });
                ui.add_space(8.0);
                let [born, eaten, starved, old] = r.counts.map(thousands);
                ui.label(RichText::new(fill("{} were born. {} were eaten, {} starved and {} died of old age.", &[&born, &eaten, &starved, &old])).size(14.0));
                ui.add_space(4.0);
                ui.label(RichText::new(fill("New species: {}. Species that died out: {}.", &[&r.news[0], &r.news[1]])).size(14.0));
                for (sad, text) in &r.events {
                    ui.label(RichText::new(text).size(14.0).color(if *sad { WARN } else { TEAL }));
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    close = ui.add(main_button(tr("Keep watching"))).clicked();
                    rewind = ui.add(small_button(tr("Rewind"), false).min_size([110.0, 42.0].into())).clicked();
                });
            });
        });
        if close || rewind {
            self.recap = None;
        }
        if rewind {
            self.moments = self.live.as_ref().and_then(|l| l.folder.as_ref()).map(|f| save::moments(f));
        }
    }

    /// Every species as a line through time, branching off from the one it came from.
    fn family_tree(&mut self, ctx: &egui::Context) {
        let (true, Some(live)) = (self.family, &self.live) else { return };
        const MOST: usize = 150;
        const ROW: f32 = 19.0;
        let tree = &live.world.tree;
        let age = live.world.age().max(1.0);
        // The largest ones, if there are too many, together with everyone they came from.
        let mut show: Vec<usize> = (0..tree.lines.len()).filter(|n| tree.lines[*n].notable()).collect();
        let total = show.len();
        show.sort_by_key(|n| std::cmp::Reverse((tree.lines[*n].alive(), tree.lines[*n].peak)));
        show.truncate(MOST);
        let mut n = 0;
        while n < show.len() {
            if let Some(p) = tree.real_parent(show[n]).filter(|p| !show.contains(p)) {
                show.push(p);
            }
            n += 1;
        }
        show.sort_unstable();
        // Children go right below their parent, the youngest first, so that branches never cross.
        let mut rows: Vec<(usize, usize)> = Vec::new();
        let parents: Vec<Option<usize>> = show.iter().map(|n| tree.real_parent(*n)).collect();
        let mut open: Vec<(usize, usize)> = show.iter().zip(&parents).filter(|(_, p)| p.is_none()).map(|(n, _)| (*n, usize::MAX)).rev().collect();
        while let Some((n, above)) = open.pop() {
            let row = rows.len();
            rows.push((n, above));
            open.extend(show.iter().zip(&parents).filter(|(_, p)| **p == Some(n)).map(|(c, _)| (*c, row)));
        }
        let room = ctx.content_rect();
        let mut close = false;
        egui::Area::new(egui::Id::unique("family")).anchor(egui::Align2::CENTER_CENTER, [0.0, -24.0]).show(ctx, |ui| {
            panel().fill(Color32::from_rgba_unmultiplied(6, 14, 24, 240)).inner_margin(20).show(ui, |ui| {
                let width = (room.width() - 120.0).min(1100.0);
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("Family tree")).size(24.0).color(Color32::WHITE));
                    let alive = tree.lines.iter().filter(|l| l.now > 0).count();
                    ui.label(RichText::new(fill("{} species alive, {} in the whole story", &[&alive, &total])).size(14.0).color(SOFT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| close = ui.add(small_button(tr("Close"), false)).clicked());
                });
                ui.label(RichText::new(tr("Time runs from left to right. A line ends where its species died out, and the number is how many cells live now.")).size(12.5).color(SOFT));
                ui.add_space(6.0);
                egui::ScrollArea::vertical().max_height(room.height() - 260.0).auto_shrink([false, true]).show(ui, |ui| {
                    let (r, _) = ui.allocate_exact_size([width - 14.0, rows.len() as f32 * ROW + 6.0].into(), egui::Sense::hover());
                    let end = r.width() - 230.0;
                    let x = |t: f64| r.left() + 4.0 + (t / age) as f32 * end;
                    let y = |row: usize| r.top() + (row as f32 + 0.5) * ROW;
                    let paint = ui.painter();
                    for (row, (n, above)) in rows.iter().enumerate() {
                        let l = &tree.lines[*n];
                        let color = hue_color(l.genes.hue);
                        let faint = if l.alive() { color } else { color.gamma_multiply(0.5) };
                        let until = if l.alive() { age } else { l.ended };
                        let thick = 1.0 + (l.peak as f32 + 1.0).log10();
                        if *above != usize::MAX {
                            paint.line_segment([[x(l.born), y(*above)].into(), [x(l.born), y(row)].into()], egui::Stroke::new(1.0, faint));
                        }
                        paint.line_segment([[x(l.born), y(row)].into(), [x(until).max(x(l.born) + 2.0), y(row)].into()], egui::Stroke::new(thick, faint));
                        let text = if l.alive() { format!("{}  {}", l.name(), thousands(l.now)) } else { l.name().to_string() };
                        paint.text([x(until) + 8.0, y(row)].into(), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(12.5), if l.alive() { Color32::WHITE } else { Color32::GRAY });
                        let area = egui::Rect::from_min_max([x(l.born), y(row) - ROW / 2.0].into(), [r.right(), y(row) + ROW / 2.0].into());
                        ui.interact(area, egui::Id::unique(("line", *n)), egui::Sense::hover()).on_hover_ui(|ui| {
                            ui.label(RichText::new(l.name()).size(16.0).color(color));
                            ui.label(tr(Kind::ALL[l.genes.kind as usize % 4].name()));
                            ui.label(fill("Appeared at {}", &[&clock(l.born)]));
                            if !l.alive() {
                                ui.label(fill("Died out at {}", &[&clock(l.ended)]));
                            }
                            ui.label(fill("At most {} cells at once", &[&thousands(l.peak)]));
                        });
                    }
                });
            });
        });
        if close {
            self.family = false;
        }
    }

    fn overview(&mut self, ctx: &egui::Context) {
        let live = self.live.as_ref().unwrap();
        let Some(s) = &live.now else { return };
        egui::Area::new(egui::Id::unique("overview")).anchor(egui::Align2::LEFT_TOP, [16.0, 16.0]).show(ctx, |ui| {
            panel().show(ui, |ui| {
                ui.set_width(250.0);
                ui.label(RichText::new(format!("{} {}", thousands(s.alive), if s.alive == 1 { tr("cell") } else { tr("cells") })).size(24.0).color(Color32::WHITE));
                ui.label(RichText::new(fill("World age {}", &[&clock(live.world.age())])).size(14.0).color(SOFT));
                if s.alive == 0 {
                    ui.label(RichText::new(tr("All life has died. The water lives on.")).size(14.0).color(WARN));
                }
                ui.add_space(6.0);
                chart(ui, [250.0, 80.0], &live.history);
                ui.add_space(4.0);
                for (k, kind) in Kind::ALL.into_iter().enumerate() {
                    let species = live.world.tree.lines.iter().filter(|l| l.now > 0 && l.genes.kind == k as u32).count();
                    if s.kinds[k] == 0 && !live.history.iter().any(|h| h[k + 1] > 0) {
                        continue;
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr(kind.name())).size(14.0).color(kind_color(kind)));
                        ui.label(RichText::new(if species == 1 { fill("{} in 1 species", &[&thousands(s.kinds[k])]) } else { fill("{} in {} species", &[&thousands(s.kinds[k]), &species]) }).size(14.0));
                    });
                }
                ui.add_space(4.0);
                ui.label(RichText::new(fill("Born {}   Eaten {}   Starved {}   Old age {}", &[&thousands(s.born), &thousands(s.eaten), &thousands(s.starved), &thousands(s.old)])).size(12.5).color(SOFT));
                ui.label(RichText::new(fill("{} resting in cysts", &[&thousands(s.resting)])).size(12.5).color(SOFT));
                let first = live.first.as_ref().unwrap_or(s);
                let same = s.matter() == first.matter();
                ui.label(
                    RichText::new(if same { tr("Matter: every atom accounted for") } else { tr("Matter: the count has changed") })
                        .size(12.5)
                        .color(if same { SOFT } else { Color32::from_rgb(255, 120, 100) }),
                );
                if let Some(t) = &self.trouble {
                    ui.label(RichText::new(t).size(12.5).color(WARN));
                }
            });
        });
    }

    fn time_bar(&mut self, ctx: &egui::Context) {
        egui::Area::new(egui::Id::unique("time")).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -16.0]).show(ctx, |ui| {
            panel().inner_margin(10).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.add(small_button(if self.paused { tr("Play") } else { tr("Pause") }, self.paused).min_size([64.0, 32.0].into())).clicked() {
                        self.paused = !self.paused;
                    }
                    for (s, t) in SPEEDS.iter().map(|s| (s.0, format!("{}x", s.0))).chain([(TURBO, tr("Turbo").to_string())]) {
                        let button = ui.add(small_button(&t, self.speed == s && !self.paused));
                        let button = if s == TURBO { button.on_hover_text(tr("As fast as your graphics card can go, for leaving the world alone. The picture updates 5 times a second.")) } else { button };
                        if button.clicked() {
                            self.speed = s;
                            self.paused = false;
                            self.owed = 0.0;
                        }
                    }
                    if ui.add(small_button(tr("Rewind"), self.moments.is_some())).clicked() {
                        self.moments = match self.moments {
                            Some(_) => None,
                            None => self.live.as_ref().and_then(|l| l.folder.as_ref()).map(|f| save::moments(f)),
                        };
                    }
                    if ui.add(small_button(tr("Family tree"), self.family)).clicked() {
                        self.family = !self.family;
                    }
                    if ui.add(small_button(tr("Menu"), false)).clicked() {
                        self.open_menu();
                    }
                    let mut t = if self.speed == TURBO { fill("running at {}x", &[&self.real_speed.round()]) } else { format!("{:.0} fps", self.fps) };
                    if !self.paused && self.speed > 1 && self.speed != TURBO && self.real_speed < self.speed as f64 * 0.9 {
                        t += &format!(", {}", fill("running at {}x", &[&self.real_speed.round()]));
                    }
                    // Always the same width, so that the buttons stay where they are.
                    let (r, _) = ui.allocate_exact_size([170.0, 32.0].into(), egui::Sense::hover());
                    let text = |y: f32, t: &str, size: f32, color| ui.painter().text([r.left(), r.center().y + y].into(), egui::Align2::LEFT_CENTER, t, egui::FontId::proportional(size), color);
                    if self.writer.is_some() {
                        text(-8.0, &t, 14.0, TEAL);
                        text(8.0, tr("Saving"), 12.0, SOFT);
                    } else {
                        text(0.0, &t, 14.0, TEAL);
                    }
                });
            });
        });
    }

    fn inspector(&mut self, ctx: &egui::Context) {
        let live = self.live.as_mut().unwrap();
        let hint = if self.zoom < 8.0 { tr("Scroll to zoom in on life") } else { tr("Click a cell to look inside") };
        let mut close = false;
        egui::Area::new(egui::Id::unique("inspector")).anchor(egui::Align2::RIGHT_TOP, [-16.0, 16.0]).show(ctx, |ui| {
            let (Some(_), Some((c, genes, signals))) = (live.selected, &live.looked_at) else {
                panel().inner_margin(10).show(ui, |ui| ui.label(RichText::new(live.ended.map_or(hint, tr)).size(14.0).color(SOFT)));
                return;
            };
            let line = live.world.tree.lines.iter().find(|l| l.slot == c.species);
            let kind = Kind::ALL[genes.kind as usize % 4];
            let b = c.body().max(1) as f32;
            panel().show(ui, |ui| {
                ui.set_width(290.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(line.map_or("?", |l| l.name())).size(21.0).color(kind_color(kind)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = ui.add(small_button(tr("Close"), false)).clicked();
                        if ui.add(small_button(tr("Follow"), self.follow)).clicked() {
                            self.follow = !self.follow;
                            if self.follow && self.goal < 45.0 {
                                self.goal = 45.0;
                            }
                        }
                    });
                });
                ui.label(RichText::new(fill("{}, generation {}, {} old", &[&tr(kind.name()), &thousands(c.generation), &clock(c.age as f64)])).size(13.0).color(SOFT));
                let doing = if c.rest > 0.0 {
                    "Resting in a cyst until food comes"
                } else if c.divide > 0.0 {
                    "Dividing"
                } else if c.atp <= b * 0.02 {
                    "Starving"
                } else if c.gut_c as f32 > b * 0.1 {
                    "Digesting a meal"
                } else if c.thrust > 0.4 {
                    "Swimming"
                } else {
                    "Drifting"
                };
                ui.label(RichText::new(tr(doing)).size(15.0));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    for (n, t) in ["Life", "Organelles", "Chemistry"].into_iter().enumerate() {
                        if ui.add(small_button(tr(t), self.page == n)).clicked() {
                            self.page = n;
                        }
                    }
                });
                ui.add_space(6.0);
                let blue = Color32::from_rgb(120, 190, 255);
                match self.page {
                    0 => {
                        bar(ui, "Energy (ATP)", c.atp / b, format!("{:.0}%", c.atp / b * 100.0), Color32::from_rgb(255, 205, 90));
                        bar(ui, "Health", c.health, format!("{:.0}%", c.health * 100.0), Color32::from_rgb(240, 95, 115));
                        bar(ui, "Growth", b / genes.size, format!("{:.0}%", (b / genes.size * 100.0).min(100.0)), TEAL);
                        bar(ui, "DNA copied", (c.dna - 24) as f32 / 24.0, format!("{:.0}%", (c.dna - 24).max(0) as f32 / 0.24), Color32::from_rgb(190, 130, 255));
                        bar(ui, "Voltage", -c.voltage / 90.0, format!("{:.0} mV", c.voltage), Color32::from_rgb(255, 240, 120));
                        bar(ui, "Water inside", c.volume / b / 1.5, format!("{:.0}%", c.volume / b * 100.0), blue);
                        bar(ui, "Peroxide", c.peroxide / b / 0.1, format!("{}%", tenths(c.peroxide / b * 100.0)), Color32::from_rgb(255, 120, 100));
                    }
                    1 => {
                        let most = c.org.iter().copied().max().unwrap_or(1).max(1) as f32;
                        for (i, n) in ORGANELLES.iter().enumerate().filter(|(i, _)| c.org[*i] > 0) {
                            let color = kind_color(kind).gamma_multiply(0.85);
                            ui.scope(|ui| bar(ui, n, c.org[i] as f32 / most, format!("{}", c.org[i]), color)).response.on_hover_text(tr(JOBS[i]));
                        }
                    }
                    _ => {
                        let gold = Color32::from_rgb(255, 205, 90);
                        let violet = Color32::from_rgb(190, 130, 255);
                        let pink = Color32::from_rgb(255, 140, 170);
                        for (title, rows) in [
                            ("Fuel", &[("Sugar", c.sugar, gold), ("Starch", c.starch, gold), ("Fat", c.lipid, gold), ("Pyruvate", c.pyruvate, gold), ("Lactate", c.lactate, gold), ("Food", c.gut_c, gold)][..]),
                            ("DNA to protein", &[("Nucleotides", c.nucleo, violet), ("RNA", c.mrna, violet), ("Amino acids", c.amino, pink), ("New proteins", c.raw, pink), ("Folded", c.folded, pink), ("In vesicles", c.packed, pink), ("Damaged", c.waste, pink)][..]),
                            ("Salts and gases", &[("Sodium", c.na, blue), ("Potassium", c.k, blue), ("Phosphate", c.phosphate, blue), ("Ammonium", c.ammonium, blue), ("Oxygen", c.o2, blue), ("CO\u{2082}", c.co2, blue)][..]),
                        ] {
                            ui.label(RichText::new(tr(title)).size(14.0));
                            for (n, v, color) in rows {
                                bar(ui, n, (*v as f32 / b / 0.6).sqrt(), thousands((*v).max(0) as u32), *color);
                            }
                        }
                    }
                }
                ui.add_space(6.0);
                ui.label(RichText::new(tr("Chemical signals")).size(15.0));
                let (r, _) = ui.allocate_exact_size([288.0, 34.0].into(), egui::Sense::hover());
                for (i, v) in signals.iter().enumerate() {
                    let at = [r.left() + 9.0 + (i % 16) as f32 * 18.0, r.top() + 8.0 + (i / 16) as f32 * 18.0];
                    let color = if *v >= 0.0 { Color32::from_rgb(110, 225, 205) } else { Color32::from_rgb(255, 120, 130) };
                    ui.painter().circle_filled(at.into(), 6.5, Color32::from_rgb(28, 42, 54));
                    ui.painter().circle_filled(at.into(), 6.5 * v.abs().sqrt().min(1.0), color);
                }
                ui.label(RichText::new(tr("Top row: senses. Bottom row: decisions.")).size(12.0).color(SOFT));
            });
        });
        if close {
            live.selected = None;
            live.looked_at = None;
            self.follow = false;
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        let mut attrs = Window::default_attributes().with_title("NexEvolution").with_visible(false).with_inner_size(winit::dpi::LogicalSize::new(1280.0, 720.0));
        if !self.options.windowed {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let gfx = event_loop.create_window(attrs).map_err(|e| e.to_string()).and_then(|w| pollster::block_on(Gfx::new(Arc::new(w), event_loop)));
        match gfx {
            Ok(g) => {
                let hertz = g.window.current_monitor().and_then(|m| m.refresh_rate_millihertz()).map_or(165.0, |r| r as f64 / 1000.0);
                self.refresh = 1.0 / (hertz.max(60.0) * 1.1);
                self.gfx = Some(g);
            }
            Err(e) => {
                crate::report_error(&e);
                event_loop.exit();
                return;
            }
        }
        self.begin();
        if self.options.start && self.options.bench.is_none() {
            self.live.as_mut().unwrap().folder = Some(save::new_folder(&self.home));
        }
        self.worlds = save::worlds(&self.home);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::KeyboardInput { .. } | WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } | WindowEvent::CursorMoved { .. }) {
            self.touched();
        }
        let Some(g) = self.gfx.as_mut() else { return };
        let used = g.egui_state.on_window_event(&g.window, &event).consumed;
        let screen = [g.config.width as f32, g.config.height as f32];
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(s) if s.width > 0 && s.height > 0 => g.resize(s.width, s.height),
            WindowEvent::KeyboardInput { event: k, .. } if k.state == ElementState::Pressed && !k.repeat => match k.physical_key {
                PhysicalKey::Code(KeyCode::Escape) if self.menu => event_loop.exit(),
                PhysicalKey::Code(KeyCode::Escape) => self.open_menu(),
                PhysicalKey::Code(KeyCode::Space) => self.paused = !self.paused,
                PhysicalKey::Code(KeyCode::KeyF) => self.follow = !self.follow && self.live.as_ref().is_some_and(|l| l.selected.is_some()),
                PhysicalKey::Code(KeyCode::F11) => {
                    let full = g.window.fullscreen().is_some();
                    g.window.set_fullscreen((!full).then_some(Fullscreen::Borderless(None)));
                }
                _ => {}
            },
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let down = state == ElementState::Pressed;
                if self.dragging && !down && self.moved < 5.0 && !self.menu {
                    let wide = self.live.as_ref().map_or(1.0, |l| l.world.size[0]);
                    self.click = Some([
                        (self.center[0] + (self.cursor.x as f32 - screen[0] / 2.0) / self.zoom).rem_euclid(wide),
                        self.center[1] + (self.cursor.y as f32 - screen[1] / 2.0) / self.zoom,
                    ]);
                }
                self.dragging = down && !used;
                self.moved = 0.0;
            }
            WindowEvent::CursorMoved { position, .. } => {
                if self.dragging {
                    let d = [position.x - self.cursor.x, position.y - self.cursor.y];
                    self.moved += d[0].abs() + d[1].abs();
                    if self.moved >= 5.0 {
                        self.center[0] -= d[0] as f32 / self.zoom;
                        self.center[1] -= d[1] as f32 / self.zoom;
                        self.follow = false;
                    }
                }
                self.cursor = position;
            }
            WindowEvent::MouseWheel { delta, .. } if !used => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                };
                let old = self.goal;
                self.goal = (old * 1.25f32.powf(d)).clamp(0.2, 500.0);
                if !self.follow {
                    // Zoom toward the mouse.
                    let k = 1.0 / old - 1.0 / self.goal;
                    self.center[0] += (self.cursor.x as f32 - screen[0] / 2.0) * k;
                    self.center[1] += (self.cursor.y as f32 - screen[1] / 2.0) * k;
                }
            }
            WindowEvent::RedrawRequested => self.frame(event_loop),
            _ => {}
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.save();
        self.finish_saving();
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let (Some(g), true) = (&self.gfx, self.live.is_some()) {
            // A hidden window gets no redraw events on some systems.
            if !self.shown {
                g.window.set_visible(true);
                self.shown = true;
            }
            g.window.request_redraw();
        }
    }
}

pub fn run(options: Options) {
    let home = save::home();
    let language = std::fs::read_to_string(home.join("language.txt")).ok().or_else(sys_locale::get_locale);
    set_german(language.is_some_and(|l| l.trim().starts_with("de")));
    let event_loop = EventLoop::new().expect("window system");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        cells: options.cells,
        one_cell: options.one_cell,
        plan: options.plan,
        speed: options.speed,
        picked: u32::MAX,
        map: options.areas,
        seed: options.seed,
        mutation: options.mutation,
        menu: !options.start,
        options,
        gfx: None,
        live: None,
        center: [0.0; 2],
        zoom: 1.0,
        goal: 1.0,
        follow: false,
        page: 0,
        paused: false,
        last: Instant::now(),
        owed: 0.0,
        since_step: 0.0,
        fps: 60.0,
        real_speed: 1.0,
        measured: (Instant::now(), 0.0),
        bundle: 1.0,
        flights: VecDeque::new(),
        landed: Instant::now(),
        drawn: Instant::now(),
        refresh: 1.0 / 180.0,
        dragging: false,
        moved: 0.0,
        cursor: PhysicalPosition::new(0.0, 0.0),
        click: None,
        shown: false,
        home,
        writer: None,
        worlds: Vec::new(),
        doomed: None,
        moments: None,
        family: false,
        mark: None,
        recap: None,
        trouble: None,
        frames: Vec::new(),
    };
    event_loop.run_app(&mut app).expect("event loop");
}
