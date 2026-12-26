//! Tells the sound what is going on: how the world is doing, and what happens in view.
use super::*;
use crate::sound::{
    ears::{Around, Ears},
    mood::{Census, Mood},
    smooth, Event, Place, Scene as Mix, Sound, Tap,
};
use crate::ui::{pressed, BONE};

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
    place: Place,
    /// How much swims in view, on which side, and how hard.
    swim: [f32; 3],
    page: Page,
    paused: bool,
    /// The last thing the player did, so that a brush that is held doesn't rattle.
    tapped: Option<(Tap, Instant)>,
    /// How much of the music is left while the narrator talks.
    hush: f32,
}
/// The part of it that belongs to one world.
pub struct Listener {
    ears: Ears,
    mood: Mood,
    /// How many events of the world the music already knows.
    told: usize,
    /// Deaths by viruses and gifts of partners at the last look, and when it was.
    sums: Option<(Instant, u64, u64)>,
    /// When an outbreak and partners were last heard.
    news: [Option<Instant>; 2],
}
impl Listener {
    pub fn new(device: &wgpu::Device, world: &World) -> Self {
        Self { ears: Ears::new(device, world), mood: Mood::default(), told: world.tree.events.len(), sums: None, news: [None; 2] }
    }
    /// The memory of the world has moved.
    pub fn hear_anew(&mut self, device: &wgpu::Device, world: &World) {
        self.ears = Ears::new(device, world);
    }
}

/// How near the camera is, from 0 to 1, when a point of the world has this many points on the screen.
fn closeness(zoom: f32) -> f32 {
    // From cells that are dots to cells whose parts can be seen.
    smooth(2.5f32.ln(), 60f32.ln(), zoom.max(0.01).ln())
}

impl Hearing {
    pub fn new(on: bool) -> Self {
        Self { sound: Sound::new(on), volume: [7, 7], mute: false, asked: Instant::now(), room: HEARD, vent: [0.0; 2], place: Place::Open, swim: [0.0; 3], page: Page::Menu, paused: false, tapped: None, hush: 1.0 }
    }

    /// Answers something that the player did.
    pub fn tap(&mut self, tap: Tap) {
        if self.tapped.is_some_and(|(t, when)| t == tap && when.elapsed().as_secs_f32() < if tap == Tap::Press { 0.03 } else { 0.5 }) {
            return;
        }
        self.tapped = Some((tap, Instant::now()));
        self.sound.event(Event::Tap(tap));
    }
    /// Remembers what is around the camera.
    fn look(&mut self, a: &Around, still: bool) {
        self.vent = [a.vent, a.vent_side];
        self.place = a.place;
        self.swim = if still { [0.0; 3] } else { [a.swim, a.swim_side, a.effort] };
    }
    /// Cells that were heard become sounds.
    fn play(&mut self, around: Around, close: f32) {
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
        let before = std::mem::replace(&mut h.page, self.page);
        let changed = before != self.page;
        if changed && self.page == Page::Split {
            h.sound.event(Event::Divide { size: 1.3, pan: 0.0, loud: 1.2, wait: 0.5 });
        } else if changed && before != Page::Split {
            h.tap(if matches!(self.page, Page::Menu | Page::World) { Tap::Back } else { Tap::Open });
        }
        if self.gfx.as_ref().is_some_and(|g| g.egui.data_mut(|d| d.remove_temp::<bool>(pressed())).is_some()) {
            h.tap(Tap::Press);
        }
        if std::mem::replace(&mut h.paused, self.paused) != self.paused && self.page == Page::World && !changed {
            h.tap(if self.paused { Tap::Pause } else { Tap::Resume });
        }
        let volume = if h.mute { [0.0; 2] } else { h.volume.map(|v| v as f32 / 10.0) };
        // The menus have a calm music of their own.
        let mut mix = Mix { life: 0.5, kinds: [0.8, 0.0, 0.0, 0.7], place: Place::Menu, water: 0.35, volume, ..Default::default() };
        if let (Some(live), Some(g), false) = (self.live.as_mut(), self.gfx.as_ref(), self.page.menu()) {
            let l = &mut live.listener;
            let tree = &live.world.tree;
            if let Some(s) = &live.now {
                let room = live.world.recipe.scale;
                let mut lost = l.mood.count(Census { alive: s.alive, room, kinds: s.kinds, species: s.species }, dt);
                for e in tree.events.iter().skip(l.told) {
                    match e.what {
                        tree::METEOR => lost = lost.max(0.8),
                        _ if e.nature() => {}
                        tree::SPECIES_NEW => h.sound.event(Event::NewSpecies),
                        tree::JOINED => h.sound.event(Event::Joined),
                        tree::SPECIES_GONE => {
                            let peak = tree.lines.get(e.species as usize).map_or(0, |l| l.peak);
                            lost = lost.max(l.mood.grieve(peak as f32 / room as f32));
                        }
                        _ => {}
                    }
                }
                l.told = tree.events.len();
                let tale = &live.world.tale;
                let (ill, gifts) = (tale.fates[crate::tale::LYSED], tale.trades);
                let (when, was_ill, had) = *l.sums.get_or_insert((Instant::now(), ill, gifts));
                if when.elapsed().as_secs() >= 8 {
                    l.sums = Some((Instant::now(), ill, gifts));
                    // Each of them only now and then, or it would get on the nerves.
                    let loud = [ill > was_ill + 15 + s.alive as u64 / 200, had == 0 && gifts > 0];
                    for (n, e) in [Event::Outbreak, Event::Bond].into_iter().enumerate() {
                        if loud[n] && l.news[n].is_none_or(|t| t.elapsed().as_secs() > 180) {
                            l.news[n] = Some(Instant::now());
                            h.sound.event(e);
                        }
                    }
                }
                if lost > 0.0 {
                    h.sound.event(Event::Loss(lost));
                }
            }
            let close = if self.page == Page::Cell { 1.0 } else { closeness(self.zoom / g.point()) };
            // At turbo speed there are only a few pictures a second, and nothing to follow.
            let watching = matches!(self.page, Page::World | Page::Cell) && self.speed != TURBO;
            if let Some(a) = l.ears.answer() {
                h.look(&a, self.paused);
                if watching && !self.paused {
                    h.play(a, close);
                }
            }
            // From far away only the place matters, and that changes slowly.
            let gap = if close > 0.0 && h.volume[1] > 0 { LOOK } else { 1.0 };
            let reach = [g.config.width as f32 / self.zoom / 2.0, g.config.height as f32 / self.zoom / 2.0];
            if watching && h.volume != [0; 2] && !h.mute && h.asked.elapsed().as_secs_f64() > gap {
                h.asked = Instant::now();
                l.ears.ask(&g.device, &g.queue, &live.world, self.center, reach);
            }
            // A day passes in seconds when the world runs fast. Then the music keeps to the average.
            let night = 1.0 - smooth(0.25, 1.0, crate::nature::sky(live.world.age(), &live.world.weather).day);
            let fast = if self.speed == TURBO { 1.0 } else { smooth(5.0, 12.0, self.speed as f32) };
            let [swim, swim_side, effort] = h.swim;
            // A picture of nearly the whole sea is no place in particular.
            let wide = reach[1] * 2.0 > live.world.size[1] * 0.7;
            mix = Mix {
                place: if wide { Place::Open } else { h.place },
                night: night * (1.0 - fast),
                danger: l.mood.danger,
                swim: (swim * 0.3).min(1.0).sqrt(),
                swim_pan: swim_side * 0.8,
                // As fast as the oars are drawn.
                strokes: (3.0 + 16.0 * effort) / std::f32::consts::TAU,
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
                // Eruptions, earthquakes and meteors roll like thunder far below.
                storm: (live.world.weather.storm.max(live.world.weather.quake * 0.8).max(live.world.weather.rain * 0.3)) * (1.0 - fast),
                volume,
            };
        }
        if let (Page::Film, Some(e)) = (self.page, &self.menus.evolution) {
            // It begins with glass alone, like life itself, and each new kind brings its part.
            let t = e.share();
            let from = |a: f32| smooth(a, a + 0.3, t);
            (mix.life, mix.kinds, mix.loss) = (0.12 + 0.88 * t, [from(0.1), from(0.35), from(0.6), 1.0], 0.0);
            (mix.place, mix.night, mix.danger, mix.swim) = (Place::Open, 0.0, 0.0, 0.0);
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
            (mix.place, mix.night, mix.danger, mix.swim) = (Place::Open, 0.0, 0.0, 0.0);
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
