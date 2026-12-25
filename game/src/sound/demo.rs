//! Plays short scenes into files, to listen to the sound without a world: `--sounds folder`.
use super::{
    mood::{Census, Mood},
    Engine, Event, Scene,
};
use std::{io::Write, path::Path};

pub const RATE: u32 = 48_000;
/// Moments between two looks at the scene.
const TICKS: u32 = 30;

/// Lets a scene play for some seconds. `direct` is called 30 times a second.
pub fn play(seconds: f32, mut direct: impl FnMut(f32, &mut Engine)) -> Vec<[f32; 2]> {
    let mut e = Engine::new(RATE as f32);
    let ticks = (seconds * TICKS as f32) as u32;
    let mut out = Vec::with_capacity((ticks * RATE / TICKS) as usize);
    for t in 0..ticks {
        direct(t as f32 / TICKS as f32, &mut e);
        for _ in 0..RATE / TICKS {
            out.push(e.next());
        }
    }
    out
}
/// A world that begins with one cell, fills up, loses nearly everything and recovers.
pub fn story(t: f32) -> Census {
    let grown = |from: f32, to: f32| ((t - from) / (to - from)).clamp(0.0, 1.0);
    let full = if t < 62.0 { grown(8.0, 50.0) } else { 0.45 + 0.5 * grown(80.0, 110.0) };
    let count = |share: f32, begin: f32| if full > begin { (100_000f32.powf((full - begin) / (1.0 - begin)) * share) as u32 } else { 0 };
    let kinds = [count(0.6, 0.15), count(0.22, 0.4), if t < 62.0 { count(0.06, 0.6) } else { count(0.06, 0.75) }, 1 + count(0.12, 0.0)];
    Census { alive: kinds.iter().sum(), room: 100_000, kinds, species: 1 + (full * full * 45.0) as u32 }
}
/// The music for a world with these counts.
pub fn follow(mood: &mut Mood, c: Census, e: &mut Engine) {
    let loss = mood.count(c, 1.0 / TICKS as f32);
    if loss > 0.0 {
        e.event(Event::Loss(loss));
    }
    e.set(Scene { life: mood.life, kinds: mood.kinds, loss: mood.loss, water: 1.0, volume: [0.7, 0.35], seed: 5, ..Default::default() });
}

fn write(path: &Path, sound: &[[f32; 2]]) -> std::io::Result<()> {
    let bytes = sound.len() as u32 * 4;
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + bytes).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    for v in [1u16, 2] {
        f.write_all(&v.to_le_bytes())?;
    }
    f.write_all(&RATE.to_le_bytes())?;
    f.write_all(&(RATE * 4).to_le_bytes())?;
    for v in [4u16, 16] {
        f.write_all(&v.to_le_bytes())?;
    }
    f.write_all(b"data")?;
    f.write_all(&bytes.to_le_bytes())?;
    for x in sound.iter().flatten() {
        f.write_all(&((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())?;
    }
    f.flush()
}

pub fn run(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut mood = Mood::default();
    write(&dir.join("music-life-loss-return.wav"), &play(125.0, |t, e| follow(&mut mood, story(t), e)))?;
    let empty = Scene { water: 1.0, volume: [0.7, 0.35], ..Default::default() };
    write(&dir.join("music-empty-sea.wav"), &play(40.0, |_, e| e.set(empty)))?;
    let menu = Scene { life: 0.5, kinds: [0.8, 0.0, 0.0, 0.7], water: 0.35, volume: [0.7, 0.7], ..Default::default() };
    write(&dir.join("music-menu.wav"), &play(40.0, |_, e| e.set(menu)))?;

    let near = Scene { life: 0.5, water: 1.0, close: 1.0, volume: [0.0, 0.7], ..Default::default() };
    let size = |n: u32| [0.45, 0.8, 1.4][n as usize % 3];
    let every = |t: f32, seconds: f32| (t % seconds < 0.5 / TICKS as f32).then_some((t / seconds) as u32);
    let swallow = |t: f32, e: &mut Engine| {
        e.set(near);
        if let Some(n) = every(t, 1.5) {
            e.event(Event::Swallow { size: size(n), pan: n as f32 % 3.0 * 0.6 - 0.6, loud: 1.0, wait: 0.2 });
        }
    };
    write(&dir.join("water-swallowing.wav"), &play(9.0, swallow))?;
    let divide = |t: f32, e: &mut Engine| {
        e.set(near);
        if let Some(n) = every(t, 1.5) {
            e.event(Event::Divide { size: size(n), pan: 0.0, loud: 1.0, wait: 0.2 });
        }
    };
    write(&dir.join("water-dividing.wav"), &play(9.0, divide))?;
    write(&dir.join("water-vent-zooming-in.wav"), &play(20.0, |t, e| e.set(Scene { vent: 0.9, vent_pan: 0.3 - t * 0.03, depth: 0.9, close: (t / 14.0).min(1.0), ..near })))?;
    write(&dir.join("water-storm.wav"), &play(40.0, |t, e| e.set(Scene { storm: (t / 12.0).min(1.0) * ((40.0 - t) / 8.0).min(1.0), depth: 0.1, close: 0.4, ..near })))
}
