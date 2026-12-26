//! The sound of the game. All of it is made while it plays: there are no recordings.
//!
//! `music.rs` makes the music from the styles in `places.rs`, `water.rs` the water, and `taps.rs` answers the player. `ears.rs` finds out what happens in view,
//! `mood.rs` how a world is doing, and `out.rs` brings the result to the speakers.
pub mod demo;
pub mod ears;
pub mod mood;
mod music;
mod out;
mod places;
#[cfg(test)]
mod tests;
mod taps;
mod tone;
mod water;

pub use tone::smooth;

use music::Music;
use std::sync::{
    mpsc::{sync_channel, Receiver, SyncSender},
    Arc, Mutex,
};
use taps::Taps;
use water::Water;

/// Samples that are made in one go.
const BLOCK: usize = 64;

/// Where the player is. Each place has music and sounds of its own. The first seven have the numbers of the areas on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Place {
    #[default]
    Open,
    Shallows,
    Deep,
    Vents,
    Ice,
    Brine,
    Caves,
    Menu,
}
impl Place {
    /// The areas of a map, by their numbers.
    pub const AREAS: [Self; 7] = [Self::Open, Self::Shallows, Self::Deep, Self::Vents, Self::Ice, Self::Brine, Self::Caves];
}

/// How everything is right now. Changes are eased, so this can be set at any time.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    /// From 0, where nothing lives, to 1. The music grows with it.
    pub life: f32,
    /// Plants, grazers, hunters and simple cells, each from 0 to 1.
    pub kinds: [f32; 4],
    /// How much was lost lately. The music thins out with it.
    pub loss: f32,
    pub place: Place,
    /// From 0, full daylight, to 1.
    pub night: f32,
    /// Hunters are taking over, from 0 to 1.
    pub danger: f32,
    /// How much swims in view, on which side, and how many strokes it makes in a second.
    pub swim: f32,
    pub swim_pan: f32,
    pub strokes: f32,
    /// Each world has a tune of its own.
    pub seed: u32,
    /// How much water is heard at all.
    pub water: f32,
    /// How near the camera is, from 0 to 1.
    pub close: f32,
    /// 0 at the surface and 1 at the seabed.
    pub depth: f32,
    /// How strong the hot vents in view are, and on which side.
    pub vent: f32,
    pub vent_pan: f32,
    /// From 0, calm, to 1.
    pub storm: f32,
    /// How loud the player wants the music and the water, from 0 to 1.
    pub volume: [f32; 2],
}
impl Default for Scene {
    fn default() -> Self {
        Self {
            life: 0.0,
            kinds: [0.0; 4],
            loss: 0.0,
            place: Place::Open,
            night: 0.0,
            danger: 0.0,
            swim: 0.0,
            swim_pan: 0.0,
            strokes: 1.0,
            seed: 1,
            water: 0.0,
            close: 0.0,
            depth: 0.3,
            vent: 0.0,
            vent_pan: 0.0,
            storm: 0.0,
            volume: [0.0; 2],
        }
    }
}

/// Something that happens once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// `size` is the radius of the cell, `pan` its side from -1 to 1, and `wait` the seconds until it is heard.
    Swallow { size: f32, pan: f32, loud: f32, wait: f32 },
    Divide { size: f32, pan: f32, loud: f32, wait: f32 },
    NewSpecies,
    /// A swallowed cell lives on inside its eater.
    Joined,
    /// Viruses spread.
    Outbreak,
    /// Cells of different species began to feed each other.
    Bond,
    /// How bad a loss was, from 0 to 1.
    Loss(f32),
    /// The player did something.
    Tap(Tap),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tap {
    Press,
    Open,
    Back,
    Pause,
    Resume,
    Heal,
    Breed,
    Remove,
    Place,
    Copy,
    Edit,
    Keep,
    Photo,
}

enum Message {
    Scene(Scene),
    Event(Event),
}

/// Makes the sound, wherever it goes.
pub struct Engine {
    scene: Scene,
    music: Music,
    water: Water,
    taps: Taps,
    volume: [f32; 2],
    rate: f32,
    ready: [[f32; 2]; BLOCK],
    used: usize,
}
impl Engine {
    pub fn new(rate: f32) -> Self {
        Self { scene: Scene::default(), music: Music::new(rate), water: Water::new(rate), taps: Taps::new(rate), volume: [0.0; 2], rate, ready: [[0.0; 2]; BLOCK], used: BLOCK }
    }
    pub fn set(&mut self, scene: Scene) {
        self.scene = scene;
    }
    pub fn event(&mut self, e: Event) {
        // What happens while the sound is off is forgotten. Otherwise all of it would sound at once later.
        if self.scene.volume[0] > 0.0 {
            self.music.event(&e);
        }
        if self.scene.volume[1] > 0.0 {
            self.water.event(&e);
            if let Event::Tap(t) = e {
                self.taps.tap(t, self.music.chord());
            }
        }
    }
    /// The next sample, left and right.
    pub fn next(&mut self) -> [f32; 2] {
        if self.used == BLOCK {
            self.block();
            self.used = 0;
        }
        self.used += 1;
        self.ready[self.used - 1]
    }
    fn block(&mut self) {
        let mut parts = [[[0.0; 2]; BLOCK]; 2];
        // What is turned off takes no time.
        let on = [0, 1].map(|i| self.volume[i] > 1e-4 || self.scene.volume[i] > 0.0);
        if on[0] {
            self.music.add(&self.scene, &mut parts[0]);
        }
        if on[1] {
            self.water.add(&self.scene, &mut parts[1]);
            self.taps.add(&mut parts[1]);
        }
        let k = 1.0 - (-1.0 / (0.12 * self.rate)).exp();
        for (i, r) in self.ready.iter_mut().enumerate() {
            for (v, goal) in self.volume.iter_mut().zip(self.scene.volume) {
                // Ears hear loudness by its square, more or less.
                *v += (goal * goal - *v) * k;
            }
            for side in 0..2 {
                let x = parts[0][i][side] * self.volume[0] * MUSIC + parts[1][i][side] * self.volume[1] * WATER;
                r[side] = soft(x);
            }
        }
    }
}
const MUSIC: f32 = 1.2;
const WATER: f32 = 1.3;
/// Loud moments are rounded off instead of cracking.
fn soft(x: f32) -> f32 {
    let a = x.abs();
    if a < 0.6 {
        x
    } else {
        x.signum() * (0.6 + 0.38 * ((a - 0.6) / 0.38).tanh())
    }
}

/// The game's end of the sound: it tells the speakers what is going on.
pub struct Sound {
    to: SyncSender<Message>,
    /// Kept so that the speakers fall silent with the game.
    _open: Option<Arc<()>>,
}
impl Sound {
    /// Opens the speakers in the background. Without any, the game is simply silent.
    /// Speed tests and the walk through all menus keep them closed.
    pub fn new(on: bool) -> Self {
        let (to, from) = sync_channel(512);
        let open = on.then(|| Arc::new(()));
        if let Some(o) = &open {
            out::open(Arc::new(Mutex::new(from)), Arc::downgrade(o));
        }
        Self { to, _open: open }
    }
    pub fn set(&self, scene: Scene) {
        let _ = self.to.try_send(Message::Scene(scene));
    }
    pub fn event(&self, e: Event) {
        let _ = self.to.try_send(Message::Event(e));
    }
}
type Mail = Arc<Mutex<Receiver<Message>>>;
/// Takes in everything the game has said since the last time.
#[cfg_attr(not(windows), allow(dead_code))]
fn read(mail: &Mail, engine: &mut Engine) {
    let Ok(m) = mail.try_lock() else { return };
    while let Ok(m) = m.try_recv() {
        match m {
            Message::Scene(s) => engine.set(s),
            Message::Event(e) => engine.event(e),
        }
    }
}
