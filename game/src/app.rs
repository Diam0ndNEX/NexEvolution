//! The window, the camera and the running of the world. The screens are in the files of this folder.
mod annals;
mod atlas;
mod bets;
pub mod book;
mod camera;
pub mod cell;
pub mod change;
mod cinema;
mod desk;
mod evolve;
mod facts;
mod find;
mod hear;
mod library;
mod marks;
mod meals;
mod menu;
pub mod nature;
mod night;
mod past;
mod pet;
pub mod sea;
mod sense;
mod portrait;
pub mod rules;
mod powers;
mod press;
mod stage;
mod stats;
mod story;
mod tour;
pub mod watch;

use crate::census::{self, Census, CensusPipelines};
use crate::drops::{Drops, Sea, Shot, Strip};
use crate::lang::{fill, set_german, tr};
use crate::map::MapPlan;
use crate::types::complex;
use crate::save::{self, Count, Moment, Saved, Story};
use crate::species::{Kind, Start};
use crate::tree::{self, Tree};
use crate::ui::{Kit, INK, LEAST, SOFT};
use crate::view::{Camera, Part, Screen, View, ViewPipelines};
use crate::world::{best_adapter, open_device, Closeup, LifePipelines, Recipe, Stats, World, BATCH, STEPS_PER_SECOND};
use crate::Options;
use egui::Color32;
use std::{
    collections::{HashMap, VecDeque},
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
    keyboard::{Key, KeyCode, PhysicalKey},
    window::{Fullscreen, Window, WindowId},
};

/// Speeds to choose from, and how many normal steps each step stands for at that speed.
const SPEEDS: [(u32, f32); 5] = [(1, 1.0), (4, 1.0), (16, 4.0), (50, 8.0), (100, 8.0)];
/// As fast as the card can go, with only a few pictures a second.
/// Slow motion, for hunts and divisions.
const SLOW: [f64; 2] = [0.1, 0.5];
/// How much sky can be seen above the sea, compared to its depth. It matches `air_high` in sky.wgsl.
const SKY: f32 = 0.3;
const TURBO: u32 = u32::MAX;
const HISTORY: usize = 600;
/// Seconds between two saves of a world.
const SAVE_EVERY: f64 = 120.0;
/// Without a touch for this many seconds, the player counts as away.
const AWAY: f64 = 300.0;

/// The screens of the game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Menu,
    New,
    Worlds,
    Settings,
    /// A cell divides, and a new world begins.
    Split,
    World,
    Cell,
    Past,
    Tree,
    Bank,
    Book,
    Film,
    Poster,
    Paper,
    Night,
    Morning,
}
/// What is behind the words of a screen.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scene {
    Stage,
    Water,
    World,
}
impl Page {
    fn scene(self) -> Scene {
        match self {
            Page::Menu | Page::Settings | Page::Split => Scene::Stage,
            Page::New | Page::Worlds => Scene::Water,
            _ => Scene::World,
        }
    }
    /// Whether it hides the water behind it, so that nobody has to draw it.
    fn hides(self) -> bool {
        matches!(self, Page::Night | Page::Morning)
    }
    /// Whether the player is in the menus and not in a world.
    fn menu(self) -> bool {
        self.scene() != Scene::World
    }
}
/// Seconds a screen takes to fade out, and to fade in.
const FADE: [f32; 2] = [0.14, 0.3];

struct Gfx {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    life: LifePipelines,
    census: CensusPipelines,
    view: ViewPipelines,
    screen: Screen,
    egui: egui::Context,
    egui_state: egui_winit::State,
    egui_render: egui_wgpu::Renderer,
    drops: Arc<Drops>,
    /// A sea without a picture.
    plain: Arc<Sea>,
    card: String,
}

struct Live {
    world: World,
    view: View,
    /// The whole world as a small picture, for the drop in the corner.
    strip: Strip,
    strip_drawn: Option<Instant>,
    first: Option<Stats>,
    /// The player brought in new matter: after this many counts, the next one is the new `first`.
    recount: u32,
    now: Option<Stats>,
    history: Vec<Count>,
    /// The ages of this world, see ages.rs.
    ages: Vec<crate::ages::Age>,
    history_every: u32,
    history_next: u32,
    selected: Option<(u32, u32)>,
    looked_at: Option<Closeup>,
    census: Census,
    /// The last answer of the census, and when it was asked for.
    look: Option<census::Look>,
    looked: Instant,
    /// When the cells were counted last.
    counted: Instant,
    /// The chosen cell: whether an enemy is near it, since when, and whether it rests in a cyst.
    fear: Option<f64>,
    resting: Option<(u32, bool)>,
    /// Where the parts of that cell were in the last picture.
    parts: Vec<Part>,
    /// Where this world is saved. A speed test has no place.
    folder: Option<PathBuf>,
    saved: Instant,
    saved_age: f64,
    listener: hear::Listener,
    /// The player knows that there is no room for new species.
    full: bool,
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
    page: Page,
    /// The screen that comes after the fade.
    next: Option<Page>,
    /// When this screen appeared, or began to fade.
    since: Instant,
    /// The background changes too, so the picture fades through dark.
    cover: bool,
    /// When the game started, for movement in the menus.
    clock: Instant,
    /// The place behind the icons of the desktop, for `--wallpaper`.
    desk: Option<desk::Desk>,
    /// Where the walk through all screens is, for `--tour`.
    tour: Option<tour::Tour>,
    /// Places in points where the mouse belongs to the menus.
    solid: Vec<egui::Rect>,
    menus: Menus,
    hearing: hear::Hearing,
    center: [f32; 2],
    zoom: f32,
    goal: f32,
    follow: bool,
    /// While the camera is held to a cell: how far its middle is from the cell.
    hold: Option<[f32; 2]>,
    /// The zoom before a cell was looked at.
    before: f32,
    speed: u32,
    /// Slow motion: below 1, the world runs at this share of its normal speed.
    slow: f64,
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
    /// How many saved worlds only a newer version of the game can open.
    newer: usize,
    moments: Vec<Moment>,
    mutation: f32,
    mark: Option<Mark>,
    recap: Option<Recap>,
    trouble: Option<String>,
    /// Seconds each frame took, for `--bench`.
    frames: Vec<f64>,
    /// What the processor does in a frame, for `--bench`.
    laps: Laps,
}

/// How long the processor takes for each piece of a frame.
#[derive(Default)]
struct Laps {
    last: Option<Instant>,
    /// The name of each piece, its seconds in total, its longest time and how often it came.
    all: Vec<(&'static str, f64, f64, u32)>,
}
impl Laps {
    /// The time since the last call went into this piece.
    fn lap(&mut self, name: &'static str) {
        let now = Instant::now();
        if let Some(t) = self.last.replace(now).filter(|_| !name.is_empty()) {
            let t = (now - t).as_secs_f64();
            match self.all.iter_mut().find(|l| l.0 == name) {
                Some(l) => (l.1, l.2, l.3) = (l.1 + t, l.2.max(t), l.3 + 1),
                None => self.all.push((name, t, t, 1)),
            }
        }
    }
}

/// What the screens remember.
#[derive(Default)]
struct Menus {
    atlas: atlas::Atlas,
    stage: Option<stage::Stage>,
    draft: Option<menu::Draft>,
    /// Seas that were made before this one.
    seeds: Vec<u32>,
    /// The list of organelles to pick from is open.
    picking: bool,
    /// Which choices stand beside the drop of a new world.
    side: nature::Side,
    /// Pictures of saved moments.
    seas: HashMap<PathBuf, Arc<Sea>>,
    /// Which of the saved worlds is in the middle.
    world: usize,
    slide: f32,
    /// A new name being typed.
    naming: Option<String>,
    /// The world whose delete button was pressed once.
    doomed: Option<PathBuf>,
    /// The chosen saved moment, or none for the present.
    moment: Option<usize>,
    /// Which menu item the mouse was on last.
    item: usize,
    /// Life, organelles or chemistry.
    tab: usize,
    organelle: usize,
    body: cell::Body,
    /// The middle of the open tool wheel.
    wheel: Option<egui::Pos2>,
    /// What the mouse does to cells, instead of choosing one.
    brush: Option<powers::Brush>,
    ripples: Vec<powers::Ripple>,
    /// The seed of a cell and the genes that the player wants for it.
    wish: Option<(u32, crate::species::Genes)>,
    change: change::Change,
    race: Option<crate::race::Race>,
    /// Senses that the player switched off: the seed of the cell, the sense, and its links as they were.
    muted: Vec<(u32, usize, Vec<(usize, u32)>)>,
    /// The gene bank, once it was read.
    kept: Option<Vec<crate::share::Kept>>,
    /// The heat map over the water, or 0 for none.
    map: usize,
    hud: sea::Hud,
    /// The next cell page opens with the senses of the cell.
    start_senses: bool,
    /// The part that is chosen when the next cell page opens.
    start_part: Option<usize>,
    /// The water stays clear: food, bubbles and pieces of dead cells are hardly drawn.
    clear: bool,
    /// Everything but the world is hidden.
    bare: bool,
    news: Vec<watch::News>,
    /// How many events of the world were already told.
    told: usize,
    note: Option<(Instant, String, Color32)>,
    alerts: watch::Alerts,
    /// Take a picture of the world with the next frame.
    photo: bool,
    book: book::Book,
    library: library::Library,
    lens: crate::view::Lens,
    documentary: Option<camera::Documentary>,
    recording: Option<camera::Recording>,
    /// Films that are finished, but not on the disk yet.
    developing: Vec<JoinHandle<std::io::Result<PathBuf>>>,
    portraits: [Option<portrait::Portrait>; 2],
    /// The film of a species that is on.
    evolution: Option<cinema::Evolution>,
    /// Whose poster is shown, and whether it is to be saved.
    poster: usize,
    print: bool,
    /// The newspaper, and which of its issues is wanted. None is the newest.
    press: Option<press::Press>,
    issue: Option<u32>,
    /// How many issues the player has seen.
    read: u32,
    /// The night that is going on, its film, and the last night of this world once it was read from disk.
    vigil: Option<night::Vigil>,
    morning: Option<night::Morning>,
    last_night: Option<Option<crate::night::Night>>,
    /// Which length of a night is chosen.
    hours: usize,
    /// This picture is for a file, so it shows no buttons.
    clean: bool,
    /// The records and discoveries of all worlds, once they were read.
    hall: Option<crate::hall::Hall>,
    /// Open the page of the next cell that answers a click.
    enter: bool,
    telling: story::Telling,
    /// When the last message about the pet was shown.
    pet_told: Option<Instant>,
    /// The seed of the pet when it was last looked for and not found, and when.
    pet_lost: Option<(u32, Instant)>,
    /// The world is shown as the chosen cell senses it.
    sense: Option<sense::Sense>,
    narrator: crate::narrator::Narrator,
    /// When the narrator looks at the world again.
    listen_at: f64,
    voice: Option<crate::voice::Voice>,
    guide: story::Guide,
    /// The code of a world being typed.
    typed: Option<String>,
    /// A saved moment and the code of its world.
    code: Option<(PathBuf, Option<String>)>,
}

impl Gfx {
    async fn new(window: Arc<Window>, through: Option<&str>, event_loop: &ActiveEventLoop) -> Result<Self, String> {
        let mut found: Option<(wgpu::Surface<'static>, wgpu::Adapter)> = None;
        for backends in [wgpu::Backends::VULKAN, wgpu::Backends::DX12] {
            if through.is_some_and(|t| t != if backends == wgpu::Backends::DX12 { "dx12" } else { "vulkan" }) {
                continue;
            }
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
        crate::ui::set_up(&egui);
        let egui_state = egui_winit::State::new(egui.clone(), egui::ViewportId::ROOT, event_loop, Some(window.scale_factor() as f32), None, None);
        let (view, life, census) = std::thread::scope(|s| {
            let life = s.spawn(|| LifePipelines::new(&device));
            let census = s.spawn(|| CensusPipelines::new(&device));
            (ViewPipelines::new(&device, config.format), life.join().expect("pipelines"), census.join().expect("pipelines"))
        });
        let drops = Arc::new(Drops::new(&device, config.format));
        let mut egui_render = egui_wgpu::Renderer::new(&device, config.format, Default::default());
        egui_render.callback_resources.insert(drops.clone());
        Ok(Self {
            plain: Arc::new(Sea::plain(&device, &queue, &drops)),
            drops,
            egui_render,
            life,
            census,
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
    /// How many pixels a point of the menus takes, so that they fill screens of every size.
    fn point(&self) -> f32 {
        crate::ui::point(self.config.width as f32, self.config.height as f32)
    }
    fn resize(&mut self, w: u32, h: u32) {
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
        self.screen = Screen::new(&self.device, &self.view, w, h);
    }
}

pub fn clock(s: f64) -> String {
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
    if e.nature() {
        return fill("At {}: {}", &[&at, &nature::deed(e.what)]);
    }
    let line = e.line().and_then(|n| tree.lines.get(n));
    match (e.what, line) {
        (tree::SPECIES_GONE, Some(l)) => fill("At {}: {} died out ({})", &[&at, &l.name(), &tr(crate::groups::Group::likely(&l.genes).name())]),
        (tree::SPECIES_NEW, Some(l)) => {
            let from = tree.real_parent(e.species as usize).map_or("?", |p| tree.lines[p].name());
            if tree.real_parent(e.species as usize).is_some_and(|p| complex(&l.genes) && !complex(&tree.lines[p].genes)) {
                return fill("At {}: {} evolved from {} and is the first of its family with a nucleus", &[&at, &l.name(), &from]);
            }
            fill("At {}: {} evolved from {}", &[&at, &l.name(), &from])
        }
        (tree::JOINED, _) => fill("At {}: a swallowed cell lived on inside its eater", &[&at]),
        _ => fill("At {}: the last living cell died", &[&at]),
    }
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
    fn recipe(&self) -> Recipe {
        Recipe { scale: self.cells, one_cell: self.one_cell, start: self.plan, map: self.map, seed: self.seed, balance: self.options.balance, mutation: self.mutation }
    }

    /// Leaves the world that is running and frees its place on the card.
    fn leave(&mut self) {
        self.stop_recording();
        // What was said about this world is over with it.
        self.menus.note = None;
        self.save();
        let g = self.gfx.as_ref().unwrap();
        self.live = None;
        let _ = g.device.poll(wgpu::PollType::wait_indefinitely());
    }

    /// Fades over to another screen.
    fn go(&mut self, page: Page) {
        if self.next.unwrap_or(self.page) == page {
            return;
        }
        self.cover = page.scene() != self.page.scene();
        if self.next.is_none() {
            self.since = Instant::now();
        }
        self.next = Some(page);
        self.menus.wheel = None;
        self.menus.hud.over = None;
    }
    /// How visible the words of the screen are.
    fn fade(&mut self) -> f32 {
        let t = self.since.elapsed().as_secs_f32();
        if let Some(page) = self.next {
            if t < FADE[0] {
                return 1.0 - t / FADE[0];
            }
            self.show(page);
            return 0.0;
        }
        (t / FADE[1]).min(1.0)
    }
    /// Shows a screen at once.
    fn show(&mut self, page: Page) {
        let from = self.page;
        (self.page, self.next, self.since) = (page, None, Instant::now());
        if from == Page::New && page != Page::Split {
            self.menus.draft = None;
        }
        self.menus.picking = false;
        self.menus.doomed = None;
        self.menus.naming = None;
        self.menus.typed = None;
        self.menus.bare = false;
        self.menus.wish = None;
        self.menus.sense = None;
        if page == Page::Cell && std::mem::take(&mut self.menus.start_senses) {
            self.toggle_senses();
        }
        if page != Page::World {
            self.menus.brush = None;
        }
        if from == Page::Cell {
            self.goal = self.before;
        }
        match page {
            Page::Menu | Page::Worlds => {
                self.worlds = save::worlds(&self.home);
                self.newer = save::from_newer(&self.home);
            }
            Page::New => self.draft(None),
            Page::Past | Page::World => {
                self.find_moments();
                self.menus.moment = None;
            }
            Page::Bank => self.menus.kept = None,
            Page::Cell => {
                self.before = self.goal;
                self.menus.body = Default::default();
                self.menus.organelle = self.menus.start_part.take().unwrap_or(8);
            }
            _ => {}
        }
        if page.menu() {
            self.hush();
            self.mark = None;
            self.recap = None;
        }
        if !matches!(page, Page::Past | Page::World | Page::Worlds) {
            self.menus.seas.clear();
        }
        if page == Page::Worlds {
            self.menus.world = 0;
            self.menus.slide = 0.0;
        }
    }
    /// Reads which moments of this world are saved.
    fn find_moments(&mut self) {
        self.moments = self.live.as_ref().and_then(|l| l.folder.as_ref()).map(|f| save::moments(f)).unwrap_or_default();
        self.moments.sort_by(|a, b| a.age.total_cmp(&b.age));
    }
    fn tell(&mut self, text: impl Into<String>, color: Color32) {
        self.menus.note = Some((Instant::now(), text.into(), color));
    }

    /// Shows a world, either new or with the story it was saved with.
    fn enter(&mut self, world: World, story: Option<(Story, PathBuf)>) {
        self.drop_night();
        let g = self.gfx.as_ref().unwrap();
        let fit = (g.config.width as f32 / world.size[0]).min(g.config.height as f32 / world.size[1]);
        self.center = [world.size[0] / 2.0, world.size[1] / 2.0];
        self.zoom = fit;
        self.goal = fit;
        let alone = world.recipe.one_cell && story.is_none();
        if alone {
            // Start close to the very first cell.
            self.center = [world.size[0] * world.cradle[0], world.size[1] * world.cradle[1]];
            self.zoom = 40.0;
            self.goal = 40.0;
        }
        let view = View::new(&g.device, &g.view, &world);
        (self.menus.press, self.menus.issue, self.menus.read) = (None, None, crate::paper::newest(world.age()));
        self.live = Some(Live {
            strip: Strip::new(&g.device, &g.drops, &g.view, &world),
            strip_drawn: None,
            listener: hear::Listener::new(&g.device, &world),
            full: false,
            census: Census::new(&g.device, &g.census, &world),
            look: None,
            looked: Instant::now(),
            counted: Instant::now(),
            fear: None,
            resting: None,
            world,
            view,
            first: None,
            recount: 0,
            now: None,
            history: Vec::new(),
            ages: Vec::new(),
            history_every: 30,
            history_next: 0,
            selected: alone.then_some((0, 0)),
            looked_at: None,
            parts: Vec::new(),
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
        self.recap = None;
        self.follow = alone;
        self.hold = None;
        self.menus.news.clear();
        let drawer = self.menus.hud.drawer;
        self.menus.hud = sea::Hud { drawer, ..Default::default() };
        self.menus.moment = None;
        self.find_moments();
        self.menus.library.forget();
        self.menus.narrator = Default::default();
        self.menus.told = self.live.as_ref().map_or(0, |l| l.world.tree.events.len());
        self.owed = 0.0;
        self.since_step = 0.0;
        self.flights.clear();
        self.measured = (Instant::now(), 0.0);
        self.last = Instant::now();
    }

    /// Copies the world to disk. The copying is quick and the writing happens beside the game.
    fn save(&mut self) {
        self.keep_book();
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
        let mut enc = g.device.create_command_encoder(&Default::default());
        live.strip.draw(&g.queue, &mut enc, &g.drops, &g.view, &live.world);
        let mut picture = live.strip.shot(&g.device, &mut enc);
        g.queue.submit([enc.finish()]);
        picture.start();
        let story = Story {
            recipe: live.world.recipe,
            age: live.world.age(),
            tick: live.world.tick(),
            kinds,
            history: live.history.clone(),
            history_every: live.history_every,
            tree: live.world.tree.clone(),
            tale: live.world.tale.clone(),
        };
        live.saved = Instant::now();
        live.saved_age = story.age;
        self.writer = Some(std::thread::spawn(move || {
            let path = save::write(&folder, &story, export)?;
            // A moment without a picture is still a moment.
            let _ = picture.write(&save::picture_of(&path));
            Ok(())
        }));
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
            if self.page.menu() {
                self.worlds = save::worlds(&self.home);
            } else if self.page == Page::World {
                // The chosen moment keeps its place when an older one was dropped.
                let chosen = self.menus.moment.and_then(|n| self.moments.get(n)).map(|m| m.path.clone());
                self.find_moments();
                self.menus.moment = chosen.and_then(|p| self.moments.iter().position(|m| m.path == p));
            }
        }
        let Some(live) = &self.live else { return };
        let Some(now) = &live.now else { return };
        // The very start is worth keeping. A dead world is saved once, so it never pushes out the living past.
        // Hundreds of saves in one night would only wear out the disk.
        let every = if self.menus.vigil.is_some() { SAVE_EVERY * 5.0 } else { SAVE_EVERY };
        let due = live.saved_age < 0.0 || (live.saved.elapsed().as_secs_f64() > every && !self.paused);
        let over = now.alive == 0 && live.world.tree.events.iter().any(|e| e.what == tree::LIFE_GONE && e.age <= live.saved_age);
        if due && !over && self.writer.is_none() {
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
            let tale = std::mem::take(&mut story.tale);
            world.map(|mut w| {
                w.remember(&g.queue, tale);
                (w, story)
            }).ok_or_else(|| tr("the save is damaged").to_string())
        });
        match back {
            Ok((world, story)) => {
                self.take_recipe(story.recipe);
                self.enter(world, Some((story, path.parent().unwrap_or(path).to_path_buf())));
                self.trouble = None;
                self.go(Page::World);
            }
            Err(e) => {
                self.trouble = Some(fill("Could not open this world: {}", &[&e]));
                if self.live.is_none() {
                    self.go(Page::Menu);
                }
            }
        }
    }

    fn open_menu(&mut self) {
        self.menus.note = None;
        self.save();
        self.go(Page::Menu);
    }

    /// The player did something. After a longer absence, tell them what they missed.
    fn touched(&mut self) {
        let turbo = self.speed == TURBO && !self.paused;
        let Some(live) = &self.live else { return };
        let (Some(now), false) = (&live.now, self.page.menu()) else {
            self.mark = None;
            return;
        };
        let kinds = now.kinds;
        if let Some(m) = &self.mark {
            let away = m.at.elapsed().as_secs_f64();
            // A night has a film instead.
            let asleep = self.menus.vigil.is_some();
            if !asleep && away > if m.turbo { AWAY / 5.0 } else { AWAY } && live.world.age() - m.age > 60.0 {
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
                    events: live.world.tree.events.iter().rev().filter(|e| e.age > m.age).take(6).map(|e| (matches!(e.what, tree::SPECIES_GONE | tree::LIFE_GONE | tree::METEOR), tell(&live.world.tree, e))).collect(),
                });
            }
        }
        self.mark = Some(Mark { at: Instant::now(), age: live.world.age(), stats: now.clone(), kinds, turbo });
    }

    fn step_world(&mut self, dt: f64) {
        if self.live.is_none() {
            return;
        }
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
            let dt = dt * self.slow;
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
        for (name, sum, longest, times) in &self.laps.all {
            text += &format!("{name}: {:.2} ms of each picture, {:.2} ms at most, {:.0} times a second\n", sum / self.frames.len() as f64 * 1000.0, longest * 1000.0, *times as f64 / age);
        }
        print!("{text}");
        if let Some(Err(e)) = self.options.out.as_ref().map(|p| std::fs::write(p, &text)) {
            crate::report_error(&e.to_string());
        }
        event_loop.exit();
    }

    fn listen(&mut self) {
        let (Some(g), Some(live)) = (self.gfx.as_ref(), self.live.as_mut()) else { return };
        let had_click = self.click;
        // Counting takes the card about as long as a fifth of a step, so ten times a second is enough, except after a click.
        if (self.click.is_some() || live.counted.elapsed().as_secs_f64() > 0.1) && live.world.ask_stats(&g.device, &g.queue, &g.life, self.click) {
            live.counted = Instant::now();
            self.click = None;
        }
        if had_click.is_some() && self.click.is_none() {
            // The answer to this click arrives with the next count.
            live.selected = Some((u32::MAX, 0));
        }
        if let Some(s) = live.world.stats(&g.queue) {
            if let Some((u32::MAX, _)) = live.selected {
                live.selected = s.nearest.map(|n| (n, 0));
                self.menus.enter &= live.selected.is_some();
                if live.selected.is_none() {
                    live.looked_at = None;
                }
                // From close by, the camera goes with the cell that was chosen.
                let near = self.gfx.as_ref().is_some_and(|g| self.zoom > 9.0 * g.point());
                self.follow = live.selected.is_some() && (self.follow || near);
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
            // Food on its way into the sea, or out of it, is no mistake in the count.
            let g = self.gfx.as_ref().unwrap();
            if live.world.feed(&g.device, &g.queue, &g.life, &s) {
                live.recount = 2;
            }
            if live.recount > 0 {
                live.recount -= 1;
                live.first = None;
            } else {
                live.first.get_or_insert_with(|| s.clone());
            }
            let full = live.world.tree.full && !live.full;
            live.full |= full;
            let mut new_age = None;
            let room = live.world.room_for_kinds();
            if crate::ledger::look(&mut live.world, &s) || live.ages.is_empty() {
                let ages = crate::ages::ages(&live.world.tale.ledger.whole);
                // Told once, when an age has lasted long enough to deserve its name.
                let last = |all: &[crate::ages::Age]| all.last().map(|a| (a.kind, a.nth));
                new_age = ages.last().filter(|_| live.ages.len() < ages.len() && !live.ages.is_empty() && last(&live.ages) != last(&ages)).copied();
                live.ages = ages;
            }
            // Before the sea runs out of memory for cells, it gets more.
            let g = self.gfx.as_ref().unwrap();
            if live.world.crowded(s.alive) && live.world.grow(&g.device, &g.queue, &g.life) {
                live.view = View::new(&g.device, &g.view, &live.world);
                let (wish, rare) = (live.census.wish, live.census.rare);
                live.census = Census::new(&g.device, &g.census, &live.world);
                (live.census.wish, live.census.rare) = (wish, rare);
                live.listener.hear_anew(&g.device, &live.world);
            }
            live.now = Some(s);
            self.pet_news();
            if full {
                self.tell(fill("{} species live here at once, the most this sea can tell apart. New ones count as their ancestors until others die out.", &[&room]), crate::ui::BONE);
            }
            if let Some(a) = new_age {
                self.tell(fill("A new age: {}", &[&tr(a.name())]), crate::ui::BONE);
            }
        }
        let (Some(g), Some(live)) = (self.gfx.as_ref(), self.live.as_mut()) else { return };
        // The census takes about a second, or longer when the world hardly moves on.
        if live.census.busy() || live.looked.elapsed().as_secs_f64() > 1.0 && (live.look.as_ref().is_none_or(|l| l.age != live.world.age() || l.wish != live.census.wish)) {
            if !live.census.busy() {
                live.looked = Instant::now();
            }
            live.census.step(&g.device, &g.queue, &g.census, &live.world);
        }
        if let Some(look) = live.census.finish() {
            live.world.tale.measure(&live.world.tree, look.age, &look.all);
            if live.world.tale.judge(&live.world.tree, look.age) {
                let right = live.world.tale.bets.last().is_some_and(|b| b.right());
                self.menus.note = Some((Instant::now(), if right { tr("Your prediction came true. See the field book.") } else { tr("Your prediction is over. See the field book.") }.into(), crate::ui::BONE));
                if self.speed == TURBO && self.menus.vigil.is_none() {
                    self.speed = 1;
                }
            }
            crate::hall::look(&mut live.world.tale, &live.world.tree, &look);
            let size = live.world.size;
            live.world.tale.read_buoys(size, &look.parts);
            live.look = Some(look);
            self.menus.library.refresh(&mut live.world, true);
        } else {
            self.menus.library.refresh(&mut live.world, false);
        }
        // The open ring asks for the water at its place, whether a cell is chosen or not.
        let probe = self.menus.hud.probe.as_mut().filter(|_| self.menus.wheel.is_some());
        let some = live.selected.filter(|s| s.0 != u32::MAX);
        if let (Some(p), None) = (&probe, some) {
            live.world.ask_cell(&g.device, &g.queue, 0, p.0);
            if let (Some(p), Some(close)) = (self.menus.hud.probe.as_mut(), live.world.cell()) {
                p.1 = Some(close.water);
            }
        } else if let Some((slot, seed)) = some {
            live.world.ask_cell(&g.device, &g.queue, slot, probe.as_ref().map_or_else(|| live.looked_at.as_ref().map_or([0.0; 2], |l| l.cell.pos), |p| p.0));
            if let Some(close) = live.world.cell() {
                if let (Some(p), true) = (self.menus.hud.probe.as_mut(), self.menus.wheel.is_some()) {
                    p.1 = Some(close.water);
                }
                let c = &close.cell;
                if close.slot == slot {
                    let mut ended = c.alive == 0;
                    if seed == 0 {
                        live.selected = Some((slot, c.seed));
                    }
                    if ended {
                        // Nothing more to see here.
                    } else if seed != 0 && c.seed != seed {
                        // After a division, keep watching the daughter in the same place.
                        if c.parent == seed {
                            live.selected = Some((slot, c.seed));
                        } else {
                            ended = true;
                        }
                    }
                    if ended {
                        if live.world.tale.pet.as_ref().is_some_and(|p| !p.life.over && p.life.slot == slot && p.life.seed == seed) {
                            self.menus.pet_lost = Some((seed, Instant::now()));
                        }
                        live.selected = None;
                        live.looked_at = None;
                        if (self.follow || self.page == Page::Cell) && !self.page.menu() {
                            self.menus.note = Some((Instant::now(), tr("This cell has died.").into(), SOFT));
                        }
                        self.follow = false;
                        if self.page == Page::Cell {
                            // Its story has just ended, so it is told.
                            let life = live.world.tale.lives.iter().rposition(|l| l.slot == slot);
                            match life {
                                Some(n) => self.open_story(n),
                                None => self.go(Page::World),
                            }
                        }
                    } else {
                        // The documentary visits too many cells to keep all their stories.
                        if self.menus.documentary.is_none() || live.world.tale.lives.iter().any(|l| !l.over && l.slot == close.slot) {
                            marks::follow_life(live, &g.queue, &close);
                        }
                        live.looked_at = Some(close);
                        if std::mem::take(&mut self.menus.enter) && self.page == Page::World {
                            self.go(Page::Cell);
                        }
                    }
                }
            }
        }
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f64();
        self.last = now;
        self.laps.lap("");
        self.step_world(dt.min(0.1));
        self.laps.lap("sending steps");
        self.keep_painting();
        self.listen();
        self.go_racing();
        self.laps.lap("answers");
        if self.mark.is_none() {
            self.touched();
        }
        self.autosave();
        self.watch_over();
        self.laps.lap("saving");
        // Pictures nobody can see would only take power from the world. At high speeds the world
        // gets nearly everything, and turbo draws just now and then.
        let gap = match self.speed {
            _ if self.menus.vigil.as_ref().is_some_and(|v| v.dark()) => 1.0,
            _ if self.page.hides() => self.refresh,
            _ if self.paused || self.page.menu() || self.options.tour.is_some() || self.film_due() => self.refresh,
            TURBO => 0.2,
            16.. => 1.0 / 60.0,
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
        let alpha = (self.since_step * STEPS_PER_SECOND).clamp(0.0, 1.0) as f32;
        self.direct();
        self.play(dt as f32);
        self.menus.library.breathe(dt as f32, self.page == Page::World);
        // The walk through all screens doesn't wait for the camera to glide.
        self.move_camera(if self.options.tour.is_some() { 0.3 } else { dt as f32 });
        self.hear(dt as f32);
        if let Some(steps) = self.tour.take() {
            return self.tour(steps, alpha, event_loop);
        }

        self.laps.lap("camera");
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
        self.laps.lap("waiting for the screen");
        self.draw(&target.texture.create_view(&Default::default()), alpha, event_loop);
        self.print_pages(alpha, event_loop);
        self.laps.lap("sending the picture");
        let g = self.gfx.as_mut().unwrap();
        g.window.pre_present_notify();
        g.queue.present(target);
        let _ = g.device.poll(wgpu::PollType::Poll);
        self.laps.lap("showing it");
        if !self.shown {
            self.shown = true;
            g.window.set_visible(true);
        }
    }

    /// The slot of the cell that the camera is held to, if any.
    fn held(&self) -> Option<u32> {
        let live = self.live.as_ref()?;
        let on = self.follow || self.page == Page::Cell;
        live.selected.filter(|s| on && s.0 != u32::MAX && live.looked_at.as_ref().is_some_and(|l| l.slot == s.0)).map(|s| s.0)
    }

    fn move_camera(&mut self, dt: f32) {
        let held = self.held();
        let (Some(live), Some(g)) = (self.live.as_ref(), self.gfx.as_ref()) else { return };
        let size = live.world.size;
        self.center[0] = self.center[0].rem_euclid(size[0]);
        if let (Some(_), Some(l)) = (held, &live.looked_at) {
            let point = g.point();
            let c = &l.cell;
            let mut want = [0.0; 2];
            if self.page == Page::Cell {
                // The cell lies beside the panel.
                let screen = egui::vec2(g.config.width as f32, g.config.height as f32) / point;
                let (at, wide) = if self.menus.sense.is_some() { sense::place(screen) } else { cell::place(screen) };
                self.goal = wide * point / c.radius.max(0.1);
                want = [(screen.x / 2.0 - at.x) * point / self.zoom, (screen.y / 2.0 - at.y) * point / self.zoom];
            }
            let hold = self.hold.get_or_insert_with(|| {
                let d = self.center[0] - c.pos[0];
                [d - size[0] * (d / size[0]).round(), self.center[1] - c.pos[1]]
            });
            let k = 1.0 - (-7.0 * dt).exp();
            for (h, w) in hold.iter_mut().zip(want) {
                *h += (w - *h) * k;
            }
            self.center = [c.pos[0] + hold[0], c.pos[1] + hold[1]];
        } else {
            self.hold = None;
            // The world stays in view: it can be moved a little past its surface and seabed, not away from them.
            let view = g.config.height as f32 / self.zoom;
            // Above the surface there is as much sky to see as `air_high` in sky.wgsl says.
            let room = (size[1] / 2.0 - view * 0.25).max(0.0);
            let top = (view / 2.0 - size[1] * SKY).min(size[1] / 2.0 - room);
            self.center[1] = self.center[1].clamp(top, size[1] / 2.0 + room);
        }
        // Never show the same place twice.
        self.goal = self.goal.max(g.config.width as f32 / size[0]);
        self.zoom *= (self.goal / self.zoom).powf(1.0 - (-if self.hold.is_some() { 7.0 } else { 12.0 } * dt).exp());
    }

    fn camera(&self, alpha: f32) -> Option<(Camera, bool)> {
        let (live, g) = (self.live.as_ref()?, self.gfx.as_ref()?);
        let held = self.held();
        let ring = self.page != Page::Cell && !self.menus.photo && self.menus.documentary.is_none();
        Some((
            Camera {
                center: self.hold.filter(|_| held.is_some()).unwrap_or(self.center),
                zoom: self.zoom,
                alpha: if self.paused { 1.0 } else { alpha },
                screen: [g.config.width as f32, g.config.height as f32],
                time: (live.world.age() % 100_000.0) as f32 + if self.paused { 0.0 } else { self.since_step.min(0.1) as f32 },
                selected: live.selected.filter(|_| ring).map_or(u32::MAX, |s| s.0),
                focus: held.unwrap_or(u32::MAX),
                map: self.menus.map as u32,
                lit: self.menus.library.lit,
                spot: self.menus.library.mask[..].try_into().unwrap_or([0; crate::species::MOST_KINDS / 32]),
                food: u32::from(!self.menus.clear),
                ..bytemuck::Zeroable::zeroed()
            },
            held.is_some() && self.hold.is_some(),
        ))
    }

    /// Draws the world and the menus into this picture.
    fn draw(&mut self, view: &wgpu::TextureView, alpha: f32, event_loop: &ActiveEventLoop) {
        if self.menus.photo {
            self.take_picture(alpha);
            self.hearing.tap(crate::sound::Tap::Photo);
            self.menus.photo = false;
        }
        let g = self.gfx.as_mut().unwrap();
        let mut input = g.egui_state.take_egui_input(&g.window);
        let point = g.point();
        // The menus have their own measure, whatever the window system thinks of this screen.
        let zoom = point / g.window.scale_factor() as f32;
        input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(g.config.width as f32, g.config.height as f32) / point));
        let ctx = g.egui.clone();
        ctx.set_zoom_factor(zoom);
        let time = self.clock.elapsed().as_secs_f32();
        let out = ctx.run_ui(input, |ui| {
            let mut k = Kit::new(ui, time);
            self.ui(&mut k, event_loop);
            self.solid = k.solid;
        });
        self.laps.lap("menus");
        let cam = self.camera(alpha);
        let sensed = self.sensed();
        let scene = self.page.scene();
        let g = self.gfx.as_mut().unwrap();
        g.egui_state.handle_platform_output(&g.window, out.platform_output);
        let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
        let mut enc = g.device.create_command_encoder(&Default::default());
        let mut asked = false;
        if let (Some(l), true, Some((cam, lock))) = (&mut self.live, scene == Scene::World && !self.page.hides(), cam) {
            l.view.slow.set(if self.speed == 1 && !self.paused { self.slow } else { 1.0 });
            l.view.lens.set(self.menus.lens);
            l.view.senses.set(sensed);
            l.view.draw(&g.queue, &mut enc, &g.view, &g.screen, &l.world, cam, lock, view);
            asked = self.page == Page::Cell && lock && l.view.ask(&mut enc);
            // The drop in the corner needs no more than a few pictures a second.
            let gap = if self.speed == TURBO { 1.0 } else { 0.25 };
            if l.strip_drawn.is_none_or(|t| t.elapsed().as_secs_f64() > gap) && (self.page == Page::World || self.page == Page::Past) {
                l.strip_drawn = Some(Instant::now());
                l.strip.draw(&g.queue, &mut enc, &g.drops, &g.view, &l.world);
            }
        }
        for p in self.menus.portraits.iter_mut().flatten() {
            p.draw(g, &mut enc, time);
        }
        if matches!(self.page, Page::Book | Page::World | Page::Cell | Page::Bank) {
            self.menus.library.gallery.draw(g, time);
        }
        let mut staged = false;
        if let (Some(s), true) = (&mut self.menus.stage, scene == Scene::Stage) {
            staged = s.draw(g, &mut enc, view, time);
        }
        if let (Some(d), true) = (&mut self.menus.draft, self.page == Page::New) {
            d.draw(g, &mut enc);
        }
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
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: if scene == Scene::Water || self.page.hides() { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load }, store: wgpu::StoreOp::Store },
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
        if let (Some(l), true) = (&mut self.live, asked) {
            l.view.listen(cam.map_or(0, |c| c.0.focus));
        }
        if let (Some(s), true) = (&mut self.menus.stage, staged) {
            s.listen();
        }
        if let Some((slot, parts)) = self.live.as_mut().and_then(|l| l.view.focus()) {
            let l = self.live.as_mut().unwrap();
            if l.selected.is_some_and(|s| s.0 == slot) {
                l.parts = parts;
            }
        }
        self.film(alpha);
    }

    /// Saves what the player sees, without the menus.
    fn take_picture(&mut self, alpha: f32) {
        let (Some((cam, lock)), Some(live), Some(g)) = (self.camera(alpha), &self.live, &self.gfx) else { return };
        let t = g.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("photo"),
            size: wgpu::Extent3d { width: g.config.width, height: g.config.height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: g.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let mut enc = g.device.create_command_encoder(&Default::default());
        live.view.draw(&g.queue, &mut enc, &g.view, &g.screen, &live.world, cam, lock, &t.create_view(&Default::default()));
        let mut shot = Shot::new(&g.device, &mut enc, &t, 0);
        g.queue.submit([enc.finish()]);
        shot.start();
        self.keep_picture(shot);
    }
    /// Writes a picture into the player's folder for pictures.
    fn keep_picture(&mut self, shot: Shot) {
        let folder = save::pictures(&self.home);
        let path = folder.join(format!("NexEvolution {}.png", save::now()));
        let shown = folder.display().to_string();
        std::thread::spawn(move || {
            let done = std::fs::create_dir_all(&folder).and_then(|_| shot.write(&path));
            if let Err(e) = done {
                crate::report_error(&e.to_string());
            }
        });
        self.tell(fill("Picture saved in {}", &[&shown]), crate::ui::BONE);
    }

    fn ui(&mut self, k: &mut Kit, event_loop: &ActiveEventLoop) {
        let seen = self.fade();
        if self.cover && seen < 1.0 {
            k.ui.painter().rect_filled(k.whole(), 0.0, INK.gamma_multiply(1.0 - seen));
        }
        if self.page.scene() == Scene::Water {
            k.water();
            k.ui.painter().rect_filled(k.whole(), 0.0, INK.gamma_multiply(1.0 - seen));
        }
        k.ui.set_opacity(seen);
        if self.page.scene() == Scene::Stage && self.menus.stage.is_none() {
            self.menus.stage = Some(stage::Stage::new(self.gfx.as_ref().unwrap()));
        }
        match self.page {
            Page::Menu => self.main_menu(k, event_loop),
            Page::New => self.new_world(k),
            Page::Worlds => self.your_worlds(k, event_loop),
            Page::Settings => self.settings(k),
            Page::Split => self.split(k),
            Page::World => {
                self.watch(k);
                self.documentary(k);
                self.filming(k);
            }
            Page::Cell if self.menus.sense.is_some() => self.see_as(k),
            Page::Cell => self.look_inside(k),
            Page::Past => self.past(k),
            Page::Tree => self.family_tree(k),
            Page::Bank => self.bank(k),
            Page::Book => {
                self.book(k);
                self.filming(k);
            }
            Page::Film => self.evolution(k),
            Page::Poster => self.poster(k),
            Page::Paper => self.newspaper(k),
            Page::Night => self.night(k),
            Page::Morning => self.morning(k),
        }
        self.talk(k);
        self.wheel(k);
        self.notes(k);
    }

    /// The place in the world under the mouse.
    fn under_mouse(&self) -> Option<[f32; 2]> {
        let (live, g) = (self.live.as_ref()?, self.gfx.as_ref()?);
        Some([
            (self.center[0] + (self.cursor.x as f32 - g.config.width as f32 / 2.0) / self.zoom).rem_euclid(live.world.size[0]),
            self.center[1] + (self.cursor.y as f32 - g.config.height as f32 / 2.0) / self.zoom,
        ])
    }

    /// One step back, as the Escape key does.
    fn back(&mut self) {
        if self.menus.hud.over.take().is_some() || self.page == Page::World && self.menus.moment.take().is_some() {
            return;
        }
        if self.menus.wheel.take().is_some() || self.menus.brush.take().is_some() || self.menus.wish.take().is_some() || self.menus.book.name.take().is_some() || self.menus.library.naming.take().is_some() || self.menus.naming.take().is_some() || self.menus.typed.take().is_some() || std::mem::take(&mut self.menus.picking) || self.recap.take().is_some() {
            return;
        }
        if self.menus.documentary.is_some() {
            return self.stop_documentary();
        }
        if self.menus.sense.take().is_some() || std::mem::take(&mut self.menus.bare) {
            return;
        }
        match self.page {
            Page::World if self.menus.library.spot.take().is_some() => {}
            Page::World if self.menus.hud.drawer.take().is_some() => {}
            Page::World if self.live.as_ref().is_some_and(|l| l.selected.is_some()) => {
                let l = self.live.as_mut().unwrap();
                (l.selected, l.looked_at) = (None, None);
                self.follow = false;
            }
            Page::World => self.toggle_over(sea::Over::Menu),
            // Only the button ends a night, not a cat on the keyboard.
            Page::Night if self.menus.vigil.is_some() => {}
            Page::Morning => {
                self.stop_film();
                self.go(Page::World);
            }
            Page::Film | Page::Poster => {
                self.stop_film();
                self.go(Page::Book);
            }
            Page::Cell | Page::Past | Page::Tree | Page::Bank | Page::Book | Page::Paper | Page::Night => self.go(Page::World),
            Page::Menu if self.live.is_some() => self.go(Page::World),
            Page::Menu | Page::Split => {}
            _ => self.go(Page::Menu),
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        let mut attrs = Window::default_attributes().with_title("NexEvolution").with_visible(false).with_inner_size(if self.options.tour.is_some() { winit::dpi::Size::Physical(self.options.size.into()) } else { winit::dpi::LogicalSize::new(1280.0, 800.0).into() });
        // The icon of the exe, number 1 in it, for the corner of the window and for the taskbar.
        #[cfg(windows)]
        {
            use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
            let icon = |side: u32| winit::window::Icon::from_resource(1, Some(winit::dpi::PhysicalSize::new(side, side))).ok();
            attrs = attrs.with_window_icon(icon(32)).with_taskbar_icon(icon(256));
        }
        #[cfg(not(windows))]
        {
            let icon = || {
                let mut png = png::Decoder::new(std::io::Cursor::new(include_bytes!("../assets/icon-64.png"))).read_info().ok()?;
                let mut raw = vec![0; png.output_buffer_size()?];
                let size = png.next_frame(&mut raw).ok()?;
                winit::window::Icon::from_rgba(raw, size.width, size.height).ok()
            };
            attrs = attrs.with_window_icon(icon());
        }
        if self.options.wallpaper.is_some() {
            attrs = attrs.with_decorations(false);
            if let Some(m) = event_loop.primary_monitor() {
                attrs = attrs.with_inner_size(m.size());
            }
        } else if !self.options.windowed {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        self.laps.lap("");
        let gfx = event_loop.create_window(attrs).map_err(|e| e.to_string()).and_then(|w| pollster::block_on(Gfx::new(Arc::new(w), self.options.through.as_deref(), event_loop)));
        self.laps.lap("opening the window");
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
        if let Some(folder) = self.options.wallpaper.clone() {
            if let Err(e) = self.begin_desk(&folder) {
                crate::report_error(&e);
                event_loop.exit();
            }
            return;
        }
        if self.options.start {
            let g = self.gfx.as_ref().unwrap();
            let world = World::new(&g.device, &g.queue, &g.life, self.recipe());
            self.enter(world, None);
            if self.options.bench.is_none() {
                self.live.as_mut().unwrap().folder = Some(save::new_folder(&self.home));
            }
        }
        self.worlds = save::worlds(&self.home);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if self.options.wallpaper.is_some() {
            // A wallpaper is only looked at.
            match event {
                WindowEvent::Resized(s) if s.width > 0 && s.height > 0 => self.gfx.iter_mut().for_each(|g| g.resize(s.width, s.height)),
                WindowEvent::CloseRequested | WindowEvent::Destroyed => event_loop.exit(),
                _ => {}
            }
            return;
        }
        if matches!(event, WindowEvent::KeyboardInput { .. } | WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } | WindowEvent::CursorMoved { .. }) {
            self.touched();
            if let Some(v) = &mut self.menus.vigil {
                v.stirred = Instant::now();
            }
        }
        let Some(g) = self.gfx.as_mut() else { return };
        // Tab hides the menus instead of walking through them.
        let tab = matches!(&event, WindowEvent::KeyboardInput { event: k, .. } if k.physical_key == PhysicalKey::Code(KeyCode::Tab));
        if !(tab && self.page == Page::World) {
            let _ = g.egui_state.on_window_event(&g.window, &event);
        }
        let typing = g.egui.text_edit_focused();
        let point = g.point();
        let screen = [g.config.width as f32, g.config.height as f32];
        let mouse = egui::pos2(self.cursor.x as f32, self.cursor.y as f32) / point;
        let world = matches!(self.page, Page::World | Page::Cell) && self.next.is_none();
        let free = world && self.menus.wheel.is_none() && !self.solid.iter().any(|r| r.contains(mouse));
        match event {
            WindowEvent::DroppedFile(path) => self.dropped(&path),
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(s) if s.width > 0 && s.height > 0 => g.resize(s.width, s.height),
            // These two lie elsewhere on other keyboards, so what is printed on the key counts.
            WindowEvent::KeyboardInput { event: k, .. } if k.state == ElementState::Pressed && !k.repeat && !typing && world && matches!(k.logical_key.as_ref(), Key::Character("/" | "z" | "Z")) => {
                if k.logical_key == Key::Character("/".into()) {
                    self.toggle_over(sea::Over::Find);
                } else {
                    self.take_back();
                }
            }
            WindowEvent::KeyboardInput { event: k, .. } if k.state == ElementState::Pressed && !k.repeat => match k.physical_key {
                PhysicalKey::Code(KeyCode::Escape) => self.back(),
                PhysicalKey::Code(KeyCode::F11) => self.full_screen(None),
                _ if typing => {}
                PhysicalKey::Code(KeyCode::ArrowLeft) => self.arrow(-1),
                PhysicalKey::Code(KeyCode::ArrowRight) => self.arrow(1),
                PhysicalKey::Code(KeyCode::KeyM) => self.toggle_mute(),
                _ if self.page.menu() => {}
                PhysicalKey::Code(KeyCode::Space) if matches!(self.page, Page::Film | Page::Morning) => self.pause_film(),
                // At night, the keys do nothing.
                _ if self.page == Page::Night => {}
                PhysicalKey::Code(KeyCode::Space) => self.paused = !self.paused,
                PhysicalKey::Code(KeyCode::Digit1) if self.page == Page::World => self.open_drawer(sea::Drawer::Powers),
                PhysicalKey::Code(KeyCode::Digit2) if self.page == Page::World => self.open_drawer(sea::Drawer::Life),
                PhysicalKey::Code(KeyCode::Digit3) if self.page == Page::World => self.open_drawer(sea::Drawer::Story),
                PhysicalKey::Code(KeyCode::Digit4) if self.page == Page::World => self.open_drawer(sea::Drawer::View),
                PhysicalKey::Code(KeyCode::Digit5) if self.page == Page::World => self.open_drawer(sea::Drawer::Camera),
                PhysicalKey::Code(KeyCode::Digit6) if self.page == Page::World => self.open_drawer(sea::Drawer::Rules),
                PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) if self.page == Page::World => self.do_to_cell("inside"),
                PhysicalKey::Code(KeyCode::KeyG) if world => self.do_to_cell("change"),
                PhysicalKey::Code(KeyCode::KeyF) => self.toggle_follow(),
                PhysicalKey::Code(KeyCode::KeyB) => self.mark_here(),
                PhysicalKey::Code(KeyCode::KeyV) if self.page == Page::Cell => self.toggle_senses(),
                PhysicalKey::Code(KeyCode::KeyV) if self.page == Page::World => self.enter_senses(),
                PhysicalKey::Code(KeyCode::KeyL) if world => self.next_lens(),
                PhysicalKey::Code(KeyCode::KeyR) if self.page == Page::World => self.record(None),
                PhysicalKey::Code(KeyCode::KeyC) if self.page == Page::World => match self.menus.documentary {
                    Some(_) => self.stop_documentary(),
                    None => self.start_documentary(),
                },
                PhysicalKey::Code(KeyCode::KeyH) => self.menus.map = (self.menus.map + 1) % watch::MAPS.len(),
                PhysicalKey::Code(KeyCode::KeyE) => {
                    self.menus.clear = !self.menus.clear;
                    self.tell(if self.menus.clear { tr("The sea is clear") } else { tr("Food in the water is easy to see") }, crate::ui::BONE);
                    self.write_settings();
                }
                PhysicalKey::Code(KeyCode::KeyN) if matches!(self.page, Page::World | Page::Paper) => self.open_paper(),
                PhysicalKey::Code(KeyCode::KeyS) if self.page == Page::World || self.page == Page::Book => self.open_library(),
                PhysicalKey::Code(KeyCode::KeyP) => self.menus.photo = true,
                PhysicalKey::Code(KeyCode::Tab) if self.page == Page::World => self.menus.bare = !self.menus.bare,
                _ => {}
            },
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } if free && self.page == Page::World && self.menus.brush.is_some() => {
                if self.menus.brush.as_ref().is_some_and(|b| matches!(b.hand, powers::Hand::Sea(_))) {
                    self.remember_land();
                }
                self.paint_life();
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Right, .. } if world && self.page == Page::World && (free || self.menus.wheel.is_some()) => {
                self.menus.wheel = if self.menus.wheel.is_some() { None } else { Some(mouse) };
                let at = self.under_mouse();
                self.menus.hud.probe = at.map(|a| (a, None));
                self.menus.hud.over = None;
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let down = state == ElementState::Pressed;
                if let Some(b) = &mut self.menus.brush {
                    b.held = None;
                }
                if self.dragging && !down && self.moved < 5.0 && world && self.menus.sense.is_none() {
                    // The second click of two looks into the cell.
                    let twice = self.menus.hud.clicked.replace(Instant::now()).is_some_and(|t| t.elapsed().as_secs_f32() < 0.4);
                    self.menus.enter = self.page == Page::World && twice;
                    self.click = self.under_mouse();
                }
                self.dragging = down && free;
                self.moved = 0.0;
            }
            WindowEvent::CursorMoved { position, .. } => {
                if self.dragging {
                    let d = [position.x - self.cursor.x, position.y - self.cursor.y];
                    self.moved += d[0].abs() + d[1].abs();
                    if self.moved >= 5.0 && self.page == Page::World {
                        self.center[0] -= d[0] as f32 / self.zoom;
                        self.center[1] -= d[1] as f32 / self.zoom;
                        self.follow = false;
                    }
                }
                self.cursor = position;
            }
            WindowEvent::MouseWheel { delta, .. } if free => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                };
                if self.page == Page::Cell {
                    // Zooming out leads back to the world.
                    if d < 0.0 && self.menus.sense.take().is_none() {
                        self.go(Page::World);
                    }
                    return;
                }
                if let Some(b) = &mut self.menus.brush {
                    b.radius = (b.radius * 1.15f32.powf(d)).clamp(18.0, 420.0);
                    return;
                }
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
        self.finish_films();
        self.save();
        self.finish_saving();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.desk.is_some() {
            return self.desk(event_loop);
        }
        if let Some(g) = &self.gfx {
            // A hidden window gets no redraw events on some systems.
            if !self.shown {
                g.window.set_visible(true);
                self.shown = true;
            }
            g.window.request_redraw();
            // While the screen is off, some systems ask for no more pictures. The night goes on without them.
            if self.menus.vigil.is_some() && self.last.elapsed().as_secs_f32() > 0.25 {
                self.frame(event_loop);
            }
        }
    }
}

pub fn run(options: Options) {
    let home = options.tour.as_ref().map_or_else(save::home, |t| t.join("home"));
    let _ = std::fs::create_dir_all(&home);
    let language = std::fs::read_to_string(home.join("language.txt")).ok().or_else(sys_locale::get_locale);
    set_german(language.is_some_and(|l| l.trim().starts_with("de")));
    if options.tour.is_none() && options.bench.is_none() && options.wallpaper.is_none() {
        // Worlds from before saves were packed this well get smaller beside the game.
        let home = home.clone();
        std::thread::spawn(move || save::repack(&home));
    }
    let event_loop = EventLoop::new().expect("window system");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        cells: options.cells,
        one_cell: options.one_cell,
        plan: options.plan,
        speed: options.speed,
        slow: 1.0,
        picked: u32::MAX,
        map: options.areas,
        // Every visit begins with another sea, unless the player asked for one.
        seed: if options.start || options.seed != 1 { options.seed } else { save::now() as u32 },
        mutation: options.mutation,
        page: if options.start { Page::World } else { Page::Menu },
        next: None,
        since: Instant::now(),
        cover: true,
        clock: Instant::now(),
        solid: Vec::new(),
        menus: Menus::default(),
        desk: None,
        tour: options.tour.is_some().then(Default::default),
        hearing: hear::Hearing::new(options.tour.is_none() && options.bench.is_none() && options.wallpaper.is_none()),
        options,
        gfx: None,
        live: None,
        center: [0.0; 2],
        zoom: 1.0,
        goal: 1.0,
        follow: false,
        hold: None,
        before: 1.0,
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
        newer: 0,
        moments: Vec::new(),
        mark: None,
        recap: None,
        trouble: None,
        frames: Vec::new(),
        laps: Laps::default(),
    };
    app.read_settings();
    event_loop.run_app(&mut app).expect("event loop");
}
