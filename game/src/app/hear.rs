//! Tells the sound what is going on: how the world is doing, and what happens in view.
use super::*;
use crate::sound::{
    ears::{Around, Ears},
    mood::{Census, Mood},
    Event, Scene as Mix, Sound,
};
use crate::ui::BONE;

/// The most cells that are heard in a second. More would only be noise.
const HEARD: f32 = 7.0;
/// Seconds between two looks at the cells in view.
const LOOK: f64 = 1.0 / 15.0;

/// What is needed to turn a world into sound.
pub struct Hearing {
    sound: Sound,
    /// How loud music and water are, from 0 to 10.
    pub volume: [usize; 2],
    pub mute: bool,
    asked: Instant,
    /// How many cells may still be heard right now.
    room: f32,
    vent: [f32; 2],
    page: Page,
    /// How much of the music is left while the narrator talks.
    hush: f32,
}
/// The part of it that belongs to one world.
pub struct Listener {
    ears: Ears,
    mood: Mood,
    /// How many events of the world the music already knows.
    told: usize,
}
impl Listener {
    pub fn new(device: &wgpu::Device, world: &World) -> Self {
        Self { ears: Ears::new(device, world), mood: Mood::default(), told: world.tree.events.len() }
    }
}

/// How near the camera is, from 0 to 1, when a point of the world has this many points on the screen.
fn closeness(zoom: f32) -> f32 {
    // From cells that are dots to cells whose parts can be seen.
    crate::sound::smooth(2.5f32.ln(), 60f32.ln(), zoom.max(0.01).ln())
}

impl Hearing {
    pub fn new(on: bool) -> Self {
        Self { sound: Sound::new(on), volume: [7, 7], mute: false, asked: Instant::now(), room: HEARD, vent: [0.0; 2], page: Page::Menu, hush: 1.0 }
    }

    /// Cells that were heard become sounds.
    fn play(&mut self, around: Around, close: f32) {
        self.vent = [around.vent, around.vent_side];
        let mut heard = around.heard;
        // The largest and nearest to the middle come first.
        let weight = |h: &crate::sound::ears::Heard| h.size * (1.3 - 0.45 * h.at[0].hypot(h.at[1]));
        heard.sort_by(|a, b| weight(b).total_cmp(&weight(a)));
        for (i, h) in heard.iter().enumerate() {
            if self.room < 1.0 {
                break;
            }
            self.room -= 1.0;
            let loud = close * weight(h).clamp(0.25, 1.2);
            // They happened at some time since the last look, so they don't sound all at once.
            let wait = i as f32 * 0.037 + 0.05 * h.size.fract();
            let pan = h.at[0] * 0.8;
            self.sound.event(match h.what {
                1 => Event::Swallow { size: h.size, pan, loud, wait },
                _ => Event::Divide { size: h.size, pan, loud, wait },
            });
        }
    }
}

impl App {
    /// Brings the sound up to date. Called once per picture.
    pub(super) fn hear(&mut self, dt: f32) {
        let h = &mut self.hearing;
        h.room = (h.room + dt * HEARD).min(HEARD * 0.6);
        let changed = std::mem::replace(&mut h.page, self.page) != self.page;
        if changed && self.page == Page::Split {
            h.sound.event(Event::Divide { size: 1.3, pan: 0.0, loud: 1.2, wait: 0.5 });
        }
        let volume = if h.mute { [0.0; 2] } else { h.volume.map(|v| v as f32 / 10.0) };
        // The menus have a calm music of their own.
        let mut mix = Mix { life: 0.5, kinds: [0.8, 0.0, 0.0, 0.7], water: 0.35, volume, ..Default::default() };
        if let (Some(live), Some(g), false) = (self.live.as_mut(), self.gfx.as_ref(), self.page.menu()) {
            let l = &mut live.listener;
            let tree = &live.world.tree;
            if let Some(s) = &live.now {
                let room = live.world.recipe.scale;
                let mut lost = l.mood.count(Census { alive: s.alive, room, kinds: s.kinds, species: s.species }, dt);
                for e in tree.events.iter().skip(l.told) {
                    match e.what {
                        tree::SPECIES_NEW | tree::JOINED => h.sound.event(Event::NewSpecies),
                        tree::SPECIES_GONE => {
                            let peak = tree.lines.get(e.species as usize).map_or(0, |l| l.peak);
                            lost = lost.max(l.mood.grieve(peak as f32 / room as f32));
                        }
                        _ => {}
                    }
                }
                l.told = tree.events.len();
                if lost > 0.0 {
                    h.sound.event(Event::Loss(lost));
                }
            }
            let close = if self.page == Page::Cell { 1.0 } else { closeness(self.zoom / g.point()) };
            // At turbo speed there are only a few pictures a second, and nothing to follow.
            let watching = matches!(self.page, Page::World | Page::Cell) && self.speed != TURBO;
            if let Some(a) = l.ears.answer() {
                if watching && !self.paused {
                    h.play(a, close);
                } else {
                    h.vent = [a.vent, a.vent_side];
                }
            }
            if watching && close > 0.0 && h.volume[1] > 0 && !h.mute && h.asked.elapsed().as_secs_f64() > LOOK {
                h.asked = Instant::now();
                let reach = [g.config.width as f32 / self.zoom / 2.0, g.config.height as f32 / self.zoom / 2.0];
                l.ears.ask(&g.device, &g.queue, &live.world, self.center, reach);
            }
            mix = Mix {
                life: l.mood.life,
                kinds: l.mood.kinds,
                loss: l.mood.loss,
                seed: live.world.recipe.seed,
                water: if self.page == Page::World || self.page == Page::Cell { 1.0 } else { 0.4 },
                close,
                depth: (self.center[1] / live.world.size[1]).clamp(0.0, 1.0),
                // A few vents in a wide picture are heard as well.
                vent: if close > 0.0 { (h.vent[0] * 6.0).min(1.0).sqrt() } else { 0.0 },
                vent_pan: h.vent[1] * 0.8,
                storm: 0.0,
                volume,
            };
        }
        if let (Page::Film, Some(e)) = (self.page, &self.menus.evolution) {
            // It begins with glass alone, like life itself, and each new kind brings its part.
            let t = e.share();
            let from = |a: f32| crate::sound::smooth(a, a + 0.3, t);
            (mix.life, mix.kinds, mix.loss) = (0.12 + 0.88 * t, [from(0.1), from(0.35), from(0.6), 1.0], 0.0);
            // A film that is being saved runs at the speed of the disk.
            if e.saving {
                mix.volume = [0.0; 2];
            }
        }
        // Somebody sleeps here.
        if self.menus.vigil.is_some() {
            mix.volume = [0.0; 2];
        }
        if let (Page::Morning, Some(m)) = (self.page, &self.menus.morning) {
            mix.life = 0.2 + 0.8 * m.share();
            if m.saving {
                mix.volume = [0.0; 2];
            }
        }
        // While the narrator talks, the music steps back.
        let quiet = if crate::voice::speaking() { 0.45 } else { 1.0 };
        h.hush += (quiet - h.hush) * (1.0 - (-dt / 0.35).exp());
        mix.volume[0] *= h.hush;
        h.sound.set(mix);
    }

    pub(super) fn toggle_mute(&mut self) {
        self.hearing.mute = !self.hearing.mute;
        self.tell(if self.hearing.mute { tr("Sound off") } else { tr("Sound on") }, BONE);
    }
}
