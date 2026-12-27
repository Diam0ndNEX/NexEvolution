//! Brushes that shape the sea itself: rock, warmth, light, and what is dissolved in the water.
use crate::map::{light_up, ICE, KIND_A, KIND_B, LAMP, ROCK, SHADE};
use crate::world::{LifePipelines, World, CHANNELS};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Rock,
    Open,
    Warm,
    Cold,
    Vent,
    Light,
    Shade,
    Food,
    Oxygen,
    Fertilizer,
    Iron,
    Salt,
    Sour,
    Clean,
    Silica,
    Virus,
}
/// The place of viruses among the substances. Their count and their mark share one number.
pub const VIRUS: usize = 26;
/// A substance of the water, in the order of common.wgsl, and how much of it.
type Dose = (usize, i32);

impl Shape {
    pub const ALL: [Self; 16] = {
        use Shape::*;
        [Rock, Open, Warm, Cold, Vent, Light, Shade, Food, Oxygen, Fertilizer, Iron, Salt, Sour, Clean, Silica, Virus]
    };
    /// A short name, and what it does.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Rock => ("Rock", "Builds rock, for walls, caves and closed seas"),
            Self::Open => ("Dig", "Takes rock away"),
            Self::Warm => ("Heat", "Warms the ground here for good"),
            Self::Cold => ("Cool", "Cools the ground here for good, and puts out hot vents"),
            Self::Vent => ("Hot vent", "Opens a hot vent, which gives off heat and sulfide"),
            Self::Light => ("Light", "Lets light in, even under rock"),
            Self::Shade => ("Shade", "Keeps light from everything below"),
            Self::Food => ("Food", "Adds sugar and scraps"),
            Self::Oxygen => ("Oxygen", "Adds oxygen for breathing"),
            Self::Fertilizer => ("Fertilizer", "Adds ammonium, phosphate and potassium, which make plants bloom"),
            Self::Iron => ("Iron", "Adds iron, which chloroplasts need"),
            Self::Salt => ("Salt", "Adds salt, which draws water out of cells"),
            Self::Sour => ("Sour", "Adds carbon dioxide. Plants live on it, but much of it makes the water sour"),
            Self::Silica => ("Silica", "Adds silica, which glass walls are made of"),
            Self::Virus => ("Viruses", "Starts an outbreak. They fit the chosen cell and its kin, or else the most common species"),
            Self::Clean => ("Clean", "Brings the water back to that of a fresh sea"),
        }
    }
    /// What it adds to each patch of water with every touch.
    fn adds(self) -> &'static [Dose] {
        match self {
            Self::Food => &[(3, 90), (4, 80), (5, 16)],
            Self::Oxygen => &[(1, 280)],
            Self::Fertilizer => &[(2, 70), (6, 24), (8, 18)],
            Self::Iron => &[(13, 20)],
            Self::Salt => &[(7, 220)],
            Self::Sour => &[(0, 420)],
            Self::Warm => &[(14, 260)],
            Self::Cold => &[(14, -260)],
            Self::Vent => &[(14, 260), (12, 200)],
            Self::Silica => &[(23, 80)],
            Self::Virus => &[(VIRUS, 140)],
            _ => &[],
        }
    }
    /// What the water comes closer to with every touch.
    fn leads(self) -> &'static [Dose] {
        if self == Self::Clean { &[(0, 300), (1, 400), (2, 60), (3, 10), (4, 0), (5, 0), (6, 15), (7, 300), (8, 25), (12, 0), (13, 8), (22, 0), (23, 15)] } else { &[] }
    }
}

impl World {
    /// Adds this much of each substance to the water around a place, or with `toward` brings the water closer to it.
    pub(crate) fn pour_all(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, all: [i32; CHANNELS as usize], at: [f32; 2], radius: f32, toward: bool) {
        let mut tray = vec![[0u32; 2]; 4 + CHANNELS as usize / 2];
        tray[0] = [7, toward as u32];
        tray[2] = at.map(f32::to_bits);
        tray[3][0] = radius.to_bits();
        all.chunks(2).zip(&mut tray[4..]).for_each(|(n, t)| *t = [n[0] as u32, n[1] as u32]);
        self.pour(device, queue, p, &tray);
    }
    /// How many patches are water and not rock.
    pub(crate) fn open_patches(&self) -> usize {
        self.land.iter().filter(|g| *g & ROCK == 0).count()
    }
    /// Does one touch of a brush. Only rock, warmth, vents and light leave the amount of matter as it is.
    pub fn shape(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, what: Shape, at: [f32; 2], radius: f32) {
        let [w, h] = self.water_size().map(|n| n as usize);
        // At least the patch under the mouse.
        let radius = radius.max(1.5);
        let doses = if what.leads().is_empty() { what.adds() } else { what.leads() };
        if !doses.is_empty() {
            let toward = !what.leads().is_empty();
            let mut all = [if toward { -1 } else { 0i32 }; CHANNELS as usize];
            doses.iter().for_each(|d| all[d.0] = if d.0 == VIRUS { d.1 | ((self.strain.clamp(0.0, 1.0) * 1000.0) as i32) << 16 } else { d.1 });
            self.pour_all(device, queue, p, all, at, radius, toward);
        }
        if what.adds().iter().any(|d| d.0 != 14 && d.0 != 12) || toward_water(what) {
            return;
        }
        let across = (radius / 2.0).ceil() as i32 + 1;
        let middle = at.map(|v| (v / 2.0).floor() as i32);
        for y in (middle[1] - across).max(0)..=(middle[1] + across).min(h as i32 - 1) {
            for x in middle[0] - across..=middle[0] + across {
                let far = ((x as f32 * 2.0 + 1.0 - at[0]).powi(2) + (y as f32 * 2.0 + 1.0 - at[1]).powi(2)) / (radius * radius);
                if far >= 1.0 {
                    continue;
                }
                let i = y as usize * w + x.rem_euclid(w as i32) as usize;
                touch(&mut self.land[i], what, 1.0 - far);
                if !self.base.is_empty() {
                    // The ground without what changes by itself, where two bits say what must stay as the player made it.
                    let g = &mut Arc::make_mut(&mut self.base)[i];
                    touch(g, what, 1.0 - far);
                    match what {
                        Shape::Rock | Shape::Open => *g |= 1,
                        Shape::Cold => *g |= 2,
                        Shape::Vent => *g &= !2,
                        _ => {}
                    }
                }
            }
        }
        // What is being worked out now knows nothing of this.
        (self.fresh, self.state) = (None, None);
        if matches!(what, Shape::Rock | Shape::Open | Shape::Light | Shape::Shade) {
            light_up(&mut self.land, w, &self.recipe.map, crate::nature::noon(&self.recipe.map, &self.sites, w));
        }
        self.lay_ground(queue, matches!(what, Shape::Rock | Shape::Open));
    }

    /// Puts back a ground that `sketch` gave.
    pub fn redraw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, land: Vec<u32>) {
        if self.base.is_empty() || self.recipe.map.wild == crate::nature::Wild::Off {
            if !self.base.is_empty() {
                let w = self.water_size()[0] as usize;
                self.land = crate::nature::lay(&land, &self.sites, &self.nature.state(&self.sites, w, 0.0), w, self.recipe.seed, &self.recipe.map);
                self.base = Arc::new(land);
            } else {
                self.land = land;
            }
            self.lay_ground(queue, true);
        } else {
            (self.base, self.fresh, self.state) = (Arc::new(land), None, None);
            self.change(device, queue, p, true);
        }
    }

    /// Sends the ground to the graphics card. How far the rock is matters for the streams.
    pub(crate) fn lay_ground(&self, queue: &wgpu::Queue, rock: bool) {
        queue.write_buffer(&self.ground, 0, bytemuck::cast_slice(&self.land));
        if rock {
            let calm = crate::nature::notes(&self.land, &self.base, &self.sites, self.water_size()[0] as usize);
            queue.write_buffer(&self.ground, self.land.len() as u64 * 4, bytemuck::cast_slice(&calm));
        }
    }
}
/// Changes one patch, by `much` from 0 to 1.
fn touch(g: &mut u32, what: Shape, much: f32) {
    let more = |g: &mut u32, from: u32, by: f32| {
        let v = ((*g >> from & 255) as f32 + by * much).round().clamp(0.0, 255.0) as u32;
        *g = *g & !(255 << from) | v << from;
    };
    match what {
        Shape::Rock => *g = *g & !(KIND_A | KIND_B) | ROCK,
        // Ice is rock too, and melts for good.
        Shape::Open => {
            if *g & ROCK != 0 && *g >> 24 & 7 == ICE as u32 {
                *g &= !(7 << 24);
            }
            if *g & ROCK != 0 {
                *g &= !(ROCK | KIND_A | KIND_B);
            }
        }
        Shape::Warm => more(g, 8, 28.0),
        Shape::Cold => {
            more(g, 8, -28.0);
            more(g, 16, -90.0);
        }
        Shape::Vent => {
            more(g, 16, 110.0);
            more(g, 8, 14.0);
        }
        Shape::Light => *g = if *g & SHADE != 0 { *g & !SHADE } else { *g | LAMP },
        Shape::Shade => *g = if *g & LAMP != 0 { *g & !LAMP } else { *g | SHADE },
        _ => {}
    }
}
fn toward_water(what: Shape) -> bool {
    !what.leads().is_empty()
}
