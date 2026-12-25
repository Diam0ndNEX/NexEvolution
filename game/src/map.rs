//! Makes the sea: its floor, rocks and caves, and the areas with their own light and warmth.
use crate::species::Dice;

pub const AREAS: [&str; 6] = ["Sunny shallows", "Dark deep", "Hot vents", "Icy water", "Salty pools", "Rocks and caves"];
pub const ABOUT: [&str; 6] = [
    "Bright and warm. Plants grow fastest here",
    "Cold and nearly dark. Food only sinks in from above",
    "Hot springs on the seabed feed life that needs no light",
    "Under the ice, all life runs slower",
    "Heavy brine in hollows of the seabed pulls the water out of cells",
    "Shelter, narrow tunnels and dark corners",
];

/// What the player wants to see of an area.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wish {
    Any,
    Always,
    Never,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MapPlan {
    pub areas: [Wish; 6],
}
impl Default for MapPlan {
    fn default() -> Self {
        Self { areas: [Wish::Any; 6] }
    }
}

// Numbers of the areas on the map. 0 is open sea.
const SHALLOWS: usize = 1;
const DEEP: usize = 2;
const VENTS: usize = 3;
pub const ICE: usize = 4;
const BRINE: usize = 5;
const CAVES: usize = 6;

pub const ROCK: u32 = 1 << 28;
/// With `ROCK`: crumbly rock. Without: a white vent. `KIND_B` with `ROCK`: rock full of minerals. Neither: hard rock, black vents.
pub const KIND_A: u32 = 1 << 27;
pub const KIND_B: u32 = 1 << 31;
/// Set by the player: keeps most light from what lies below, or lets it in anew.
pub const SHADE: u32 = 1 << 29;
pub const LAMP: u32 = 1 << 30;

/// One number for each patch of water: light (bits 0 to 7), warmth (8 to 15), vent (16 to 23), area (24 to 26), rock (28), its kind (27 and 31),
/// and the player's shade (29) and light (30).
pub struct Map {
    pub ground: Vec<u32>,
    /// Which of the six areas this map has.
    pub has: [bool; 6],
}
impl Map {
    /// The middle of each area, from 0 to 1 across and down, for pointing at it. Across, the sea is a ring.
    pub fn spots(&self, w: u32) -> [Option<[f32; 2]>; 6] {
        let h = self.ground.len() / w as usize;
        let mut sums = [[0.0f64; 4]; 7];
        for (i, g) in self.ground.iter().enumerate().filter(|(_, g)| *g >> 28 & 1 == 0) {
            let a = (i % w as usize) as f64 / w as f64 * std::f64::consts::TAU;
            let s = &mut sums[(g >> 24 & 7) as usize % 7];
            for (s, v) in s.iter_mut().zip([a.sin(), a.cos(), (i / w as usize) as f64 / h as f64, 1.0]) {
                *s += v;
            }
        }
        std::array::from_fn(|n| {
            let [s, c, v, all] = sums[n + 1];
            (all > 0.0).then(|| [(s.atan2(c) / std::f64::consts::TAU).rem_euclid(1.0) as f32, (v / all) as f32])
        })
    }
}

/// Which of the six areas cover a good part of each of the 16 by 6 fields that the census counts in, one bit each.
/// `ground` is `w` patches wide.
pub fn fields(ground: &[u32], w: u32) -> [u8; 96] {
    let w = w as usize;
    let h = ground.len() / w;
    let mut sums = [[0u32; 7]; 96];
    for (i, g) in ground.iter().enumerate().filter(|(_, g)| *g & ROCK == 0) {
        sums[i / w * 6 / h * 16 + i % w * 16 / w][(g >> 24 & 7) as usize % 7] += 1;
    }
    sums.map(|s| (0..6).filter(|a| s[a + 1] * 4 >= s.iter().sum::<u32>().max(1)).fold(0, |bits, a| bits | 1 << a))
}

/// Smooth noise from 0 to 1 that repeats after `wrap` in x.
fn noise(seed: u32, x: f32, y: f32, wrap: i32) -> f32 {
    let at = |x: i32, y: i32| {
        let key = (x.rem_euclid(wrap) as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263) ^ seed.wrapping_mul(2246822519);
        let mut d = Dice(key);
        d.roll();
        d.roll()
    };
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (s(x - x.floor()), s(y - y.floor()));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(mix(at(ix, iy), at(ix + 1, iy), fx), mix(at(ix, iy + 1), at(ix + 1, iy + 1), fx), fy)
}

/// How freely the water can stream at the upper left corner of each patch: 0 at rock and at the seabed, 1 far from
/// them. These are the bits of numbers from 0 to 1.
pub fn calm(ground: &[u32], w: usize) -> Vec<u32> {
    let h = ground.len() / w;
    // Patches from the corner to the nearest rock, counted in two sweeps.
    const FAR: f32 = 24.0;
    let rock = |x: usize, y: usize| ground[y * w + x % w] >> 28 & 1 == 1;
    let mut d: Vec<f32> = (0..h * w).map(|i| {
        let (x, y) = (i % w, i / w);
        let above = y.saturating_sub(1);
        if [(x, y), (x + w - 1, y), (x, above), (x + w - 1, above)].iter().any(|p| rock(p.0, p.1)) { 0.0 } else { FAR.min((h - y) as f32) }
    }).collect();
    for turn in 0..4 {
        for i in 0..h * w {
            let i = if turn % 2 == 0 { i } else { h * w - 1 - i };
            let (x, y) = (i % w, i / w);
            let mut near = d[i];
            for (dx, dy) in [(0, 1), (1, 0), (1, 1), (w - 1, 1)] {
                let far = if dx > 0 && dy > 0 { 1.414 } else { 1.0 };
                let (l, r) = ((x + w - dx) % w, (x + dx) % w);
                if y >= dy { near = near.min(d[(y - dy) * w + l] + far); }
                if y + dy < h { near = near.min(d[(y + dy) * w + r] + far); }
            }
            d[i] = near;
        }
    }
    d.iter().map(|d| { let t = d / FAR; (t * t * (3.0 - 2.0 * t)).to_bits() }).collect()
}

/// Light falls from above and spreads a little sideways, so caves and overhangs are dark.
pub fn light_up(ground: &mut [u32], w: usize) {
    let mut row = vec![1.0f32; w];
    for line in ground.chunks_mut(w) {
        let old = row.clone();
        for x in 0..w {
            let g = line[x];
            let (l, r) = (old[(x + w - 1) % w], old[(x + 1) % w]);
            let through = if g & ROCK == 0 {
                1.0
            } else if g >> 24 & 7 == ICE as u32 {
                0.93
            } else {
                0.0
            };
            row[x] = if g & LAMP != 0 { through } else { (old[x] * 0.76 + (l + r) * 0.12) * through * if g & SHADE != 0 { 0.7 } else { 1.0 } };
            line[x] = g & !255 | (row[x].clamp(0.0, 1.0) * 255.0) as u32;
        }
    }
}

pub fn generate(w: u32, h: u32, seed: u32, plan: &MapPlan) -> Map {
    let mut d = Dice(seed.wrapping_mul(747796405).wrapping_add(3));
    d.roll();
    let mut has = plan.areas.map(|a| match a {
        Wish::Always => true,
        Wish::Never => false,
        Wish::Any => d.roll() < 0.65,
    });
    // Life needs either light or vents, and the surface always has light, so any choice can work.
    let mut parts: Vec<usize> = [SHALLOWS, DEEP, VENTS, BRINE, CAVES].into_iter().filter(|a| has[a - 1]).collect();
    while parts.len() < 4 {
        parts.push(0);
    }
    if h < 60 {
        // Tiny worlds have no room for everything.
        parts.truncate(5);
    }
    for i in (1..parts.len()).rev() {
        parts.swap(i, (d.roll() * (i + 1) as f32) as usize % (i + 1));
    }
    let n = parts.len();
    let floor_of = |a: usize| match a {
        SHALLOWS => 0.42,
        DEEP => 0.97,
        VENTS => 0.88,
        BRINE => 0.8,
        CAVES => 0.45,
        _ => 0.86,
    };
    let ice_at = d.roll() * w as f32;
    let ice_wide = w as f32 * (0.16 + 0.12 * d.roll());
    let chimneys: Vec<(f32, f32)> = parts
        .iter()
        .enumerate()
        .filter(|(_, a)| **a == VENTS)
        .flat_map(|(i, _)| [0.25, 0.5, 0.75].map(|f| ((i as f32 + f) / n as f32 * w as f32, 0.7 + 0.3 * d.roll())))
        .collect();
    let across = |a: f32, b: f32| {
        let t = (a - b).abs();
        t.min(w as f32 - t)
    };
    let (wf, hf) = (w as f32, h as f32);
    // Height of the sea floor and the area for each column.
    let mut floor = vec![0.0f32; w as usize];
    let mut area = vec![0usize; w as usize];
    for x in 0..w as usize {
        let f = (x as f32 + 0.5) / wf * n as f32;
        let i = f as usize % n;
        area[x] = parts[i];
        let near = f - f.floor() - 0.5;
        let other = parts[(i + if near > 0.0 { 1 } else { n - 1 }) % n];
        // Areas run into each other over a third of their width.
        let t = ((near.abs() - 0.33) / 0.34).clamp(0.0, 0.5);
        let t = t * t * (3.0 - 2.0 * t);
        let base = floor_of(parts[i]) * (1.0 - t) + floor_of(other) * t;
        let u = x as f32 / wf;
        let rough = (noise(seed, u * 12.0, 0.0, 12) - 0.5) * 0.12 + (noise(seed + 1, u * 40.0, 0.0, 40) - 0.5) * 0.05 + (noise(seed + 2, u * 130.0, 0.0, 130) - 0.5) * 0.02;
        floor[x] = (base + rough).clamp(0.25, 0.985);
        for (cx, s) in &chimneys {
            floor[x] -= 0.07 * s * (1.0 - across(x as f32, *cx) / (hf * 0.03 + 1.5)).max(0.0);
        }
    }
    // Brine lies in a hollow, up to the height of its lower rim.
    let mut brine = vec![2.0f32; w as usize];
    for (i, _) in parts.iter().enumerate().filter(|(_, a)| **a == BRINE) {
        let mid = (i as f32 + 0.5) / n as f32 * wf;
        let half = wf / n as f32 * 0.32;
        let level = 0.82;
        for x in 0..w as usize {
            let t = (x as f32 - mid) / half;
            if t.abs() < 1.0 {
                floor[x] = level + 0.13 * (1.0 - t * t);
                brine[x] = level + 0.012;
            }
        }
    }
    let cells_x = (wf / 9.0) as i32;
    let mut ground = vec![0u32; (w * h) as usize];
    let mut rock = vec![false; (w * h) as usize];
    let mut iced = false;
    for y in 0..h as usize {
        for x in 0..w as usize {
            let v = (y as f32 + 0.5) / hf;
            let mut solid = v > floor[x];
            let mut zone = area[x];
            if zone == CAVES && solid && v < 0.96 {
                // Tunnels run where two soft noises cross their middle.
                let bend = |k: u32| noise(seed + k, x as f32 / wf * cells_x as f32 * 1.7, y as f32 / 5.5, (cells_x as f32 * 1.7) as i32) - 0.5;
                let (nx, ny) = (x as f32 / wf * cells_x as f32 + bend(20) * 1.1, y as f32 / 9.0 + bend(21) * 1.1);
                // Tunnels close toward the edge of the area.
                let f = (x as f32 + 0.5) / wf * n as f32;
                let open = ((0.5 - (f - f.floor() - 0.5).abs()) * 6.0 - bend(22) * 0.8).clamp(0.0, 1.0);
                let a = noise(seed + 5, nx, ny, cells_x) + 0.4 * noise(seed + 6, nx * 2.0, ny * 2.0, cells_x * 2);
                let b = noise(seed + 7, nx, ny * 1.4, cells_x);
                if (a - 0.7).abs() < 0.11 * open || (b - 0.5).abs() < 0.08 * open || a > 1.4 - 0.4 * open {
                    solid = false;
                }
            }
            if zone == CAVES && v < floor[x] - 0.05 || zone == BRINE && v < brine[x] {
                zone = 0;
            }
            if zone == DEEP && v < 0.6 || zone == VENTS && v < 0.62 || zone == SHALLOWS && v > 0.5 {
                zone = 0;
            }
            let under_ice = has[ICE - 1] && across(x as f32, ice_at) < ice_wide * (1.0 - 0.5 * v) && v < 0.42 && !solid;
            if under_ice {
                zone = ICE;
                iced = true;
                let thick = 0.012 + 0.028 * noise(seed + 9, x as f32 / wf * 30.0, 0.0, 30);
                if v < thick * (1.0 - (across(x as f32, ice_at) / ice_wide).powi(4)) {
                    solid = true;
                }
            }
            rock[y * w as usize + x] = solid;
            let mut vent = 0.0f32;
            let mut mild = 0.0f32;
            for (cx, s) in &chimneys {
                let top = floor[(*cx as usize).min(w as usize - 1)];
                let up = (top + 0.02 - v) * hf;
                if up > 0.0 {
                    let wide = 2.5 + up * 0.22;
                    let hot = s * (-(across(x as f32, *cx) / wide).powi(2)).exp() * (-up / (hf * 0.16)).exp();
                    vent += hot;
                    mild += if Dice(seed ^ cx.to_bits()).roll() < 0.45 { hot } else { 0.0 };
                }
            }
            let white = mild > vent * 0.5;
            let vent = vent.min(1.0);
            let warm = match zone {
                SHALLOWS => 1.15,
                DEEP => 0.75,
                ICE => 0.6,
                _ => 1.05 - 0.25 * v,
            } + if white { 0.2 } else { 0.5 } * vent;
            let byte = |f: f32| (f.clamp(0.0, 1.0) * 255.0) as u32;
            ground[y * w as usize + x] = byte(warm / 2.0) << 8 | byte(vent) << 16 | (zone as u32) << 24 | (solid as u32) << 28 | if white { KIND_A } else { 0 };
        }
    }
    // Round off corners: a patch follows the majority of its neighbours.
    for _ in 0..2 {
        let old = rock.clone();
        for y in 1..h as usize - 1 {
            for x in 0..w as usize {
                let i = y * w as usize + x;
                if ground[i] >> 24 & 7 == ICE as u32 {
                    continue;
                }
                let mut near = 0;
                for dy in [y - 1, y, y + 1] {
                    for dx in [w as usize - 1, 0, 1] {
                        near += old[dy * w as usize + (x + dx) % w as usize] as u32;
                    }
                }
                rock[i] = near >= 5;
                ground[i] = ground[i] & !(1 << 28) | (rock[i] as u32) << 28;
            }
        }
    }
    // The rock has layers and lumps of different kinds.
    for (i, g) in ground.iter_mut().enumerate().filter(|(_, g)| **g & ROCK != 0) {
        let (x, y) = (i % w as usize, i / w as usize);
        // Bent, so that the lumps are round and not boxes.
        let bend = |k: u32| (noise(seed + k, x as f32 / wf * 64.0, y as f32 / hf * 20.0, 64) - 0.5) * 1.3;
        let lump = noise(seed + 31, x as f32 / wf * 32.0 + bend(32), y as f32 / hf * 10.0 + bend(33), 32);
        let kind = if *g >> 24 & 7 == ICE as u32 { 0 } else if lump > 0.64 { KIND_A } else if lump < 0.32 { KIND_B } else { 0 };
        *g = *g & !(KIND_A | KIND_B) | kind;
    }
    light_up(&mut ground, w as usize);
    has[ICE - 1] = iced;
    Map { ground, has }
}
