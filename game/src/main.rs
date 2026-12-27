#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! NexEvolution: a living world you watch as a god.
mod ages;
mod app;
mod atlas;
mod body;
mod census;
mod drops;
mod film;
mod fossils;
mod god;
mod groups;
mod hall;
mod happen;
mod land;
mod lang;
mod ledger;
mod library;
mod map;
mod motion;
mod narrator;
mod nature;
mod night;
mod pack;
mod paper;
mod parts;
mod pick;
mod pictures;
mod planet;
mod race;
mod real;
mod rules;
mod save;
mod shape;
mod share;
mod sick;
mod soak;
mod sound;
mod species;
mod tale;
mod tree;
mod types;
mod ui;
#[cfg(test)]
mod tests;
mod trials;
mod view;
mod voice;
mod wallpaper;
mod weigh;
mod why;
mod world;

pub struct Options {
    cells: u32,
    one_cell: bool,
    plan: species::Start,
    seed: u32,
    balance: world::Balance,
    mutation: f32,
    /// How many normal steps each step of a soak stands for.
    stride: u32,
    windowed: bool,
    /// Speed to start at, 1 to 100, or 0 for turbo.
    speed: u32,
    /// Filters for the six areas of the map and for its landmarks, its shape, and how much it changes by itself.
    areas: map::MapPlan,
    /// Skip the menu.
    start: bool,
    /// Run without a window for this many minutes of world time.
    soak: Option<f64>,
    /// With a soak: go on from this saved moment, without changing it.
    from: Option<std::path::PathBuf>,
    out: Option<std::path::PathBuf>,
    /// Measure the frame rate for this many seconds, then close.
    bench: Option<f64>,
    /// Look for a stable food chain for this many minutes of real time.
    tune: Option<f64>,
    timing: Option<u32>,
    trace: Option<u32>,
    hunt: Option<u32>,
    count: u32,
    /// Weigh every gene: minutes before and after the change, and how many worlds.
    weigh: Option<[u32; 3]>,
    /// Try every power and event in a grown world, or every kind of world, after this many minutes.
    powers: Option<u32>,
    worlds: Option<u32>,
    rules: Option<u32>,
    check_saves: bool,
    /// Save pictures of cells and a world into this folder, without a window.
    pictures: Option<std::path::PathBuf>,
    /// Only the pictures whose name contains this.
    only: String,
    /// Walk through every screen in both languages and save pictures into this folder.
    tour: Option<std::path::PathBuf>,
    /// Save examples of the music and the water into this folder.
    sounds: Option<std::path::PathBuf>,
    size: [u32; 2],
    /// Run the world in this folder behind the icons of the desktop.
    wallpaper: Option<std::path::PathBuf>,
    /// Use only this way to the card: vulkan or dx12.
    through: Option<String>,
    /// Steps the world lives before its picture is taken.
    warm: u32,
}

impl Options {
    fn recipe(&self) -> world::Recipe {
        world::Recipe { scale: self.cells, one_cell: self.one_cell, start: self.plan, map: self.areas, seed: self.seed, balance: self.balance, mutation: self.mutation }
    }
}

/// Reads filters such as ++?-??
fn wishes(all: &mut [map::Wish], text: &str) {
    for (a, c) in all.iter_mut().zip(text.chars()) {
        *a = match c {
            '+' => map::Wish::Always,
            '-' => map::Wish::Never,
            _ => map::Wish::Any,
        };
    }
}
fn options() -> Options {
    let mut o = Options { cells: 100_000, one_cell: false, plan: species::Start::Full, seed: 1, balance: world::BALANCE, mutation: world::MUTATION, stride: 1, windowed: false, speed: 1, areas: Default::default(), start: false, soak: None, from: None, trace: None, hunt: None, count: 0, out: None, bench: None, tune: None, timing: None, weigh: None, powers: None, worlds: None, rules: None, check_saves: false, pictures: None, only: String::new(), tour: None, sounds: None, size: [1920, 1200], wallpaper: None, through: None, warm: 300 };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        match k.as_str() {
            "--one-cell" => o.one_cell = true,
            "--stride" => o.stride = it.next().and_then(|v| v.parse().ok()).unwrap_or(1).clamp(1, 8),
            // Eight numbers for trying out the food chain.
            "--balance" => {
                let v: Vec<f32> = it.next().unwrap_or_default().split(',').filter_map(|v| v.parse().ok()).collect();
                if let Ok(v) = v.try_into() {
                    o.balance = v;
                }
            }
            "--mutation" => o.mutation = it.next().and_then(|v| v.parse().ok()).unwrap_or(o.mutation).clamp(0.0, 1.0),
            "--early" => o.plan = species::Start::Early,
            "--windowed" => o.windowed = true,
            "--areas" => {
                wishes(&mut o.areas.areas, &it.next().unwrap_or_default());
            }
            "--lands" => wishes(&mut o.areas.lands, &it.next().unwrap_or_default()),
            "--wonders" => wishes(&mut o.areas.wonders, &it.next().unwrap_or_default()),
            "--form" => o.areas.form = it.next().and_then(|v| map::Form::ALL.into_iter().find(|f| f.words().0.eq_ignore_ascii_case(&v))).unwrap_or(o.areas.form),
            "--sea" => o.areas.size = it.next().and_then(|v| map::Size::ALL.into_iter().find(|f| f.words().0.eq_ignore_ascii_case(&v))).unwrap_or(o.areas.size),
            "--wild" => o.areas.wild = it.next().and_then(|v| v.parse().ok()).and_then(|n: usize| nature::Wild::ALL.get(n).copied()).unwrap_or(o.areas.wild),
            "--planet" => o.areas.planet = it.next().and_then(|v| v.parse().ok()).and_then(|n: usize| planet::Planet::ALL.get(n).copied()).unwrap_or(o.areas.planet),
            // A sea as the first versions of the game made it.
            "--classic" => o.areas = map::MapPlan::classic([map::Wish::Any; 6]),
            "--speed" => o.speed = it.next().and_then(|v| v.parse().ok()).map_or(1, |v| if v == 0 { u32::MAX } else { v }),
            "--start" => o.start = true,
            "--cells" => o.cells = it.next().and_then(|v| v.parse().ok()).unwrap_or(o.cells).clamp(1000, 400_000),
            "--seed" => o.seed = it.next().and_then(|v| v.parse().ok()).unwrap_or(o.seed),
            "--soak" => o.soak = it.next().and_then(|v| v.parse().ok()),
            "--count" => o.count = it.next().and_then(|v| v.parse().ok()).unwrap_or(1),
            "--hunt" => o.hunt = it.next().and_then(|v| v.parse().ok()),
            "--trace" => o.trace = it.next().and_then(|v| v.parse().ok()),
            "--from" => o.from = it.next().map(Into::into),
            "--timing" => o.timing = it.next().and_then(|v| v.parse().ok()),
            "--weigh" => o.weigh = it.next().map(|v| { let mut n = v.split(',').filter_map(|v| v.parse().ok()); [n.next().unwrap_or(15), n.next().unwrap_or(10), n.next().unwrap_or(5)] }),
            "--powers" => o.powers = it.next().and_then(|v| v.parse().ok()),
            "--rules" => o.rules = it.next().and_then(|v| v.parse().ok()),
            "--worlds" => o.worlds = it.next().and_then(|v| v.parse().ok()),
            "--check-saves" => o.check_saves = true,
            "--tune" => o.tune = it.next().and_then(|v| v.parse().ok()),
            "--pictures" => o.pictures = it.next().map(Into::into),
            "--sounds" => o.sounds = it.next().map(Into::into),
            "--tour" => {
                o.tour = it.next().map(Into::into);
                o.windowed = true;
            }
            "--wallpaper" => o.wallpaper = it.next().map(Into::into),
            "--through" => o.through = it.next(),
            "--only" => o.only = it.next().unwrap_or_default(),
            "--warm" => o.warm = it.next().and_then(|v| v.parse().ok()).unwrap_or(o.warm),
            "--size" => {
                if let Some((w, h)) = it.next().and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))) {
                    o.size = [w, h];
                }
            }
            "--bench" => {
                o.bench = it.next().and_then(|v| v.parse().ok());
                o.start = true;
            }
            "--out" => o.out = it.next().map(Into::into),
            _ => {}
        }
    }
    o
}

/// The Windows program has no console, so problems go into a file.
pub fn report_error(e: &str) {
    eprintln!("{e}");
    let _ = std::fs::write(std::env::temp_dir().join("nexevolution-error.txt"), e);
}

fn main() {
    let o = options();
    if let Some(minutes) = o.soak {
        match soak::run(o.recipe(), o.from.as_deref(), minutes, o.stride, &o.only, o.out.as_deref()) {
            Ok(true) => {}
            Ok(false) => std::process::exit(1),
            Err(e) => {
                report_error(&e);
                std::process::exit(2);
            }
        }
        return;
    }
    let checked = match (o.timing, o.check_saves) {
        _ if o.hunt.is_some() => Some(soak::hunt(o.recipe(), o.hunt.unwrap(), o.count, o.out.as_deref().unwrap_or("hunt.txt".as_ref()))),
        _ if o.trace.is_some() => Some(soak::trace(o.recipe(), o.trace.unwrap(), o.out.as_deref().unwrap_or("trace.txt".as_ref()))),
        _ if o.weigh.is_some() => { let [first, then, worlds] = o.weigh.unwrap(); Some(weigh::run(o.recipe(), first, then, worlds, &o.only, o.out.as_deref())) }
        _ if o.rules.is_some() => Some(trials::rules(o.recipe(), o.rules.unwrap(), &o.only, o.out.as_deref())),
        _ if o.powers.is_some() => Some(trials::powers(o.recipe(), o.powers.unwrap(), &o.only, o.out.as_deref())),
        _ if o.worlds.is_some() => Some(trials::worlds(o.recipe(), o.worlds.unwrap(), &o.only, o.out.as_deref())),
        (Some(minutes), _) => Some(soak::timing(o.recipe(), minutes, o.out.as_deref())),
        (_, true) => Some(soak::check_saves(o.out.as_deref())),
        _ => None,
    };
    if let Some(done) = checked {
        if let Err(e) = done {
            report_error(&e);
            std::process::exit(2);
        }
        return;
    }
    if let Some(minutes) = o.tune {
        if let Err(e) = soak::tune(&o, minutes) {
            report_error(&e);
            std::process::exit(2);
        }
        return;
    }
    if let Some(dir) = &o.pictures {
        if let Err(e) = pictures::run(dir, o.areas, o.cells, o.seed, o.warm, &o.only, o.size) {
            report_error(&e);
            std::process::exit(2);
        }
        return;
    }
    if let Some(dir) = &o.sounds {
        if let Err(e) = sound::demo::run(dir) {
            report_error(&e.to_string());
            std::process::exit(2);
        }
        return;
    }
    // A world on the desktop comes back into the game.
    wallpaper::end_running();
    app::run(o);
}
