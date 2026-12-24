#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! NexEvolution: a living world you watch as a god.
mod app;
mod soak;
mod species;
#[cfg(test)]
mod tests;
mod view;
mod world;

pub struct Options {
    cells: u32,
    one_cell: bool,
    plan: species::Start,
    seed: u32,
    windowed: bool,
    /// Skip the menu.
    start: bool,
    /// Run without a window for this many minutes of world time.
    soak: Option<f64>,
    out: Option<std::path::PathBuf>,
    /// Measure the frame rate for this many seconds, then close.
    bench: Option<f64>,
}

fn options() -> Options {
    let mut o = Options { cells: 100_000, one_cell: false, plan: species::Start::Full, seed: 1, windowed: false, start: false, soak: None, out: None, bench: None };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        match k.as_str() {
            "--one-cell" => o.one_cell = true,
            "--early" => o.plan = species::Start::Early,
            "--windowed" => o.windowed = true,
            "--start" => o.start = true,
            "--cells" => o.cells = it.next().and_then(|v| v.parse().ok()).unwrap_or(o.cells).clamp(1000, 200_000),
            "--seed" => o.seed = it.next().and_then(|v| v.parse().ok()).unwrap_or(o.seed),
            "--soak" => o.soak = it.next().and_then(|v| v.parse().ok()),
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
        match soak::run(o.cells, minutes, o.one_cell, o.plan, o.seed, o.out.as_deref()) {
            Ok(true) => {}
            Ok(false) => std::process::exit(1),
            Err(e) => {
                report_error(&e);
                std::process::exit(2);
            }
        }
        return;
    }
    app::run(o);
}
