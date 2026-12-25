//! The living wallpaper: a world that goes on behind the icons of the desktop.
use super::*;
use crate::wallpaper::{covered, Place, Stop};
use std::f32::consts::TAU;

/// Pictures a second. Slow water needs no more, and it leaves power for other programs.
const RATE: f64 = 30.0;
/// Seconds between looks at the desktop.
const LOOK: f64 = 0.5;

pub struct Desk {
    place: Place,
    stop: Stop,
    looked: Instant,
    /// Seconds that the camera has been under way.
    way: f32,
}

impl App {
    /// Sends the world to the desktop. The game ends, because one world can't run twice.
    pub(super) fn to_desktop(&mut self, folder: &Path, event_loop: &ActiveEventLoop) {
        self.leave();
        self.finish_saving();
        if self.trouble.is_some() {
            return;
        }
        match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).arg("--wallpaper").arg(folder).spawn()) {
            Ok(_) => event_loop.exit(),
            Err(e) => self.trouble = Some(fill("Could not start the wallpaper: {}", &[&e])),
        }
    }

    /// Opens the world and takes the place behind the icons.
    pub(super) fn begin_desk(&mut self, folder: &Path) -> Result<(), String> {
        // It has to be known before the world opens, so that a game that starts now waits for it.
        let stop = Stop::new();
        let last = save::moments(folder).pop().ok_or("this world has no saved moment")?;
        self.travel(&last.path);
        if self.live.is_none() {
            return Err(self.trouble.take().unwrap_or_default());
        }
        self.show(Page::World);
        self.menus.bare = true;
        self.menus.telling = story::Telling::Off;
        (self.speed, self.paused) = (1, false);
        self.refresh = 0.8 / RATE;
        let g = self.gfx.as_ref().unwrap();
        let place = Place::take(&g.window).ok_or("the desktop has no place for a wallpaper")?;
        self.shown = true;
        self.desk = Some(Desk { place, stop, looked: Instant::now(), way: 0.0 });
        Ok(())
    }

    /// One picture, or a longer rest while nobody can see it.
    pub(super) fn desk(&mut self, event_loop: &ActiveEventLoop) {
        let Some(d) = &mut self.desk else { return };
        // Drawing into a window that is gone would crash, and the world would not be saved.
        if !d.place.there() {
            event_loop.exit();
            return;
        }
        if d.looked.elapsed().as_secs_f64() > LOOK {
            d.looked = Instant::now();
            if d.stop.asked() || !d.place.keep() {
                event_loop.exit();
                return;
            }
            let hidden = covered();
            if hidden && !self.paused {
                self.save();
            }
            self.paused = hidden;
        }
        if self.paused {
            self.last = Instant::now();
            self.autosave();
            event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_secs_f64(LOOK)));
            return;
        }
        let next = Instant::now() + Duration::from_secs_f64(1.0 / RATE);
        self.glide();
        self.frame(event_loop);
        event_loop.set_control_flow(ControlFlow::WaitUntil(next));
    }

    /// The camera drifts along slowly, sometimes closer and sometimes farther away.
    fn glide(&mut self) {
        let (Some(d), Some(live), Some(g)) = (&mut self.desk, &self.live, &self.gfx) else { return };
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        d.way += dt;
        let high = g.config.height as f32;
        let wave = |seconds: f32| (d.way / seconds * TAU).sin();
        // So much of the sea is visible from top to bottom.
        let view = 55.0 * (0.75 * wave(210.0)).exp();
        self.goal = high / view;
        if d.way <= dt {
            self.zoom = self.goal;
        }
        self.center[0] += view * 0.012 * dt;
        // Most life is near the light.
        self.center[1] = view * 0.45 + live.world.size[1] * 0.12 * (1.0 + wave(330.0));
    }
}
