//! Takes pictures of the world without a window, to check how it looks at every zoom.
use crate::map::MapPlan;
use crate::soak::Soak;
use crate::species::{Dice, Kind, Start};
use crate::tree::Line;
use crate::view::{Camera, Screen, View, ViewPipelines};
use crate::world::{Cell, Recipe, World, BALANCE, MUTATION};
use std::path::Path;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

struct Studio {
    soak: Soak,
    pipes: ViewPipelines,
    /// Which heat map lies over the pictures.
    map: std::cell::Cell<u32>,
}
impl Studio {
    fn draw(&self, world: &World, view: &View, center: [f32; 2], zoom: f32, time: f32, size: [u32; 2]) -> wgpu::Texture {
        self.shot(world, view, center, zoom, time, 1.0, size)
    }
    #[allow(clippy::too_many_arguments)]
    fn shot(&self, world: &World, view: &View, center: [f32; 2], zoom: f32, time: f32, alpha: f32, size: [u32; 2]) -> wgpu::Texture {
        let d = &self.soak.device;
        let target = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let screen = Screen::new(d, &self.pipes, size[0], size[1]);
        let cam = Camera { center, zoom, alpha, screen: size.map(|s| s as f32), time, selected: u32::MAX, focus: u32::MAX, food: 1, map: self.map.get(), ..bytemuck::Zeroable::zeroed() };
        let mut enc = d.create_command_encoder(&Default::default());
        view.draw(&self.soak.queue, &mut enc, &self.pipes, &screen, world, cam, false, &target.create_view(&Default::default()));
        self.soak.queue.submit([enc.finish()]);
        target
    }
    fn read(&self, bytes: u64, copy: impl FnOnce(&mut wgpu::CommandEncoder, &wgpu::Buffer)) -> Vec<u8> {
        let d = &self.soak.device;
        let buf = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: bytes, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut enc = d.create_command_encoder(&Default::default());
        copy(&mut enc, &buf);
        self.soak.queue.submit([enc.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("picture"));
        self.soak.wait();
        let out = buf.slice(..).get_mapped_range().expect("picture")[..].to_vec();
        out
    }
    fn save(&self, t: &wgpu::Texture, path: &Path) -> Result<(), String> {
        let (w, h) = (t.width(), t.height());
        let row = (w * 4).next_multiple_of(256);
        let raw = self.read((row * h) as u64, |enc, buf| {
            enc.copy_texture_to_buffer(
                t.as_image_copy(),
                wgpu::TexelCopyBufferInfo { buffer: buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
                t.size(),
            )
        });
        let pixels: Vec<u8> = raw.chunks(row as usize).flat_map(|r| r[..w as usize * 4].chunks(4).flat_map(|p| [p[0], p[1], p[2]])).collect();
        let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
        let mut png = png::Encoder::new(std::io::BufWriter::new(file), w, h);
        png.set_color(png::ColorType::Rgb);
        png.write_header().and_then(|mut p| p.write_image_data(&pixels)).map_err(|e| e.to_string())
    }
}

/// A healthy grown cell, built from the genes of its species.
pub fn grown(f: &Line, species: u32, seed: u32, pos: [f32; 2], angle: f32, size: f32) -> Cell {
    let b = f.genes.size * size;
    let part = |share: f32| (b * share) as i32;
    let mut c = Cell { pos, prev: pos, angle, species, seed, alive: 1, health: 1.0, light: 0.8, atp: b * 1.2, volume: b, dna: 24, thrust: 0.4, peroxide: b * 0.02, ..Default::default() };
    for (o, w) in c.org.iter_mut().zip(f.genes.want) {
        *o = (b * w + 0.5) as i32;
    }
    (c.sugar, c.lipid, c.starch) = (part(0.3), part(0.35), if f.genes.kind == Kind::Plant as u32 { part(0.35) } else { 0 });
    (c.packed, c.folded, c.gut_c) = (part(0.04), part(0.04), if f.genes.kind == Kind::Plant as u32 { 0 } else { part(0.3) });
    c.radius = (0.045 * (c.body() as f32).sqrt()).clamp(0.25, 1.59);
    // The shape at rest and the full shell, as in life.wgsl.
    let g = &f.genes;
    c.shell = part(0.2 * g.coat[0]);
    let mut waves = [[0.34 * g.form[0], 0.06 * g.form[3]], [0.0, 0.13 * g.form[3]], [0.0; 2], [0.0; 2]];
    waves[1 + ((g.form[2] * 3.0) as usize).min(2)][0] += 0.24 * g.form[1];
    c.soft = waves.map(|w| w.map(|v| (v.clamp(-0.38, 0.38) * 32767.0) as i16 as u16 as u32)).map(|[a, b]| a | b << 16);
    c
}

/// The sky through a day, over the ice and over open water, and that of a young world without oxygen.
fn sky(s: &Studio, cells: u32, seed: u32, size: [u32; 2], dir: &Path) -> Result<(), String> {
    let mut map = MapPlan::classic([crate::map::Wish::Any; 6]);
    map.areas[crate::map::ICE - 1] = crate::map::Wish::Always;
    for (start, name) in [(Start::Full, "sky"), (Start::Early, "sky-early")] {
        let recipe = Recipe { scale: cells, one_cell: false, start, map, seed, balance: BALANCE, mutation: MUTATION };
        let mut w = World::new(&s.soak.device, &s.soak.queue, &s.soak.pipes, recipe);
        let ice = w.spots[crate::map::ICE - 1].map_or(0.5, |p| p[0]) * w.size[0];
        let fit = size[0] as f32 / w.size[0];
        // A world begins in the morning, a quarter of a day after midnight.
        for hour in ["noon", "evening", "midnight"] {
            s.soak.steps(&mut w, (crate::world::DAY * 30.0) as u32 / 4 - if hour == "evening" { 200 } else { 0 }, 8);
            for (place, x, zoom) in [("whole", w.size[0] / 2.0, fit), ("ice", ice, fit * 3.0), ("shore", ice + w.size[0] * 0.1, fit * 9.0), ("sea", ice + w.size[0] * 0.5, fit * 3.0)] {
                let view = size[1] as f32 / zoom;
                let y = if place == "whole" { w.size[1] / 2.0 } else { view * 0.5 - (w.size[1] * 0.3).min(view * 0.65) };
                let t = s.draw(&w, &View::new(&s.soak.device, &s.pipes, &w), [x, y], zoom, w.age() as f32, size);
                s.save(&t, &dir.join(format!("{name}-{hour}-{place}.png")))?;
            }
        }
    }
    Ok(())
}

/// The whole sea with each heat map, once it has settled.
fn maps(s: &Studio, mut w: World, warm: u32, size: [u32; 2], dir: &Path) -> Result<(), String> {
    s.soak.steps(&mut w, warm, 8);
    let zoom = size[0] as f32 / w.size[0];
    for (n, name) in crate::app::watch::MAPS.iter().enumerate() {
        s.map.set(n as u32);
        let t = s.draw(&w, &View::new(&s.soak.device, &s.pipes, &w), [w.size[0] / 2.0, w.size[1] * 0.42], zoom, w.age() as f32, size);
        s.save(&t, &dir.join(format!("map-{n}-{}.png", name.replace(' ', "-"))))?;
    }
    Ok(())
}

/// What the sea does by itself: each kind of weather and upheaval at the moment when most of it can be seen.
fn nature(s: &Studio, mut w: World, only: &str, size: [u32; 2], dir: &Path) -> Result<(), String> {
    use crate::nature::{sky, Weather, FALL};
    s.soak.steps(&mut w, 60, 1);
    let day = |age: f64, a: &Weather| sky(age, a).day;
    let (nature, sites, wide) = (w.nature.clone(), w.sites.clone(), w.water_size()[0] as usize);
    // Lowest when the ice is thickest.
    let winter = |age: f64| ((age / crate::world::DAY / crate::world::YEAR - 0.1) * std::f64::consts::TAU).sin() as f32;
    let list: [(&str, &dyn Fn(f64, &Weather) -> f32); 23] = [
        ("planet", &|t, a| day(t, a) * 0.3 - (sky(t, a).hour - 0.36).abs() * 9.0 - a.storm * 9.0 - a.rain * 9.0 - a.dust * 9.0 - a.climate.abs()),
        ("calm", &|t, a| day(t, a) - a.storm * 9.0 - a.rain * 9.0 - a.dust * 9.0 - a.climate.abs() * 9.0),
        ("storm", &|_, a| a.storm),
        ("rainbow", &|t, a| if a.storm < 0.12 && (0.3..0.36).contains(&sky(t, a).hour) { a.rain } else { 0.0 }),
        ("full-moon", &|t, a| (a.moon * std::f32::consts::PI).sin() * 2.0 - day(t, a) - a.storm * 3.0),
        ("half-moon", &|t, a| -(a.moon - 0.25).abs() * 4.0 - day(t, a) - a.storm * 3.0),
        ("eclipse", &|_, a| a.eclipse - a.storm),
        ("ice-age", &|t, a| a.climate * 9.0 + day(t, a) - winter(t) - a.storm - a.dust * 9.0),
        ("falling", &|_, a| -(a.meteor - FALL as f32 + 1.6).abs()),
        ("impact", &|_, a| -(a.meteor - FALL as f32 - 2.2).abs()),
        ("dust", &|t, a| a.dust * 3.0 + day(t, a)),
        ("eruption", &|_, a| a.eruption),
        ("landslide", &|t, a| a.slide + 0.3 * day(t, a)),
        ("reactor", &|_, a| a.reactor),
        ("poles", &|t, a| 4.0 * (1.0 - a.magnet) - day(t, a) - 3.0 * a.storm),
        ("icicles", &|t, _| nature.state(&sites, wide, t).icicle_sum()),
        ("chalk", &|t, a| day(t, a) - a.storm * 9.0 - a.dust * 9.0 - a.climate.abs() * 9.0),
        ("giant", &|_, a| 0.0001 * a.giant[1] - (a.giant[2] - 0.75).abs()),
        ("bones", &|_, a| 0.0001 * a.giant[1] - (a.giant[2] - 0.16).abs()),
        ("lagoon", &|t, a| day(t, a) + a.river - a.storm * 9.0 - a.dust * 9.0),
        ("seep", &|t, a| day(t, a) - a.dust * 9.0),
        ("reef", &|t, a| day(t, a) - a.storm * 9.0 - a.dust * 9.0),
        ("raft", &|t, a| nature.drifting(&sites, wide, t).iter().filter(|d| d.0 >> 24 == 1).map(|d| d.1[1]).sum::<f32>() + 3.0 * day(t, a)),
    ];
    for (name, how) in list.into_iter().filter(|l| only.is_empty() || only.contains(l.0)) {
        let ages = (0..60_000).map(|n| n as f64 * 0.7).map(|t| (t, how(t, &w.nature.weather(&w.sites, t))));
        let Some((age, much)) = ages.max_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
        w.wait_until(&s.soak.device, &s.soak.queue, &s.soak.pipes, age);
        let a = w.weather;
        println!("{name}: at {age:.0}, {much:.2}, {a:?}");
        let fit = (size[0] as f32 / w.size[0]).min(size[1] as f32 / (w.size[1] * 1.25));
        let x = if a.meteor >= 0.0 { a.meteor_at } else { w.spots[crate::map::ICE - 1].map_or(0.5, |p| p[0]) } * w.size[0];
        let zoom = size[1] as f32 / (w.size[1] * 0.42);
        let mut shots = vec![("whole", [w.size[0] / 2.0, w.size[1] * 0.42], fit), ("sky", [x, -w.size[1] * 0.04], zoom)];
        if name == "eruption" {
            let v = w.sites.volcanoes.first().map_or([0.0; 2], |v| v.at);
            shots.push(("near", [v[0] * 2.0, v[1] * 2.0], zoom * 1.5));
        }
        let close = match name {
            "landslide" => Some([a.slide_at[0] * 2.0, a.slide_at[1] * 2.0]),
            "reactor" => w.sites.ore_at.map(|p| p.map(|v| v * 2.0)),
            // Where it meets the water.
            "chalk" => w.sites.chalk.iter().map(|i| *i as usize).filter(|i| *i > wide * 20 && w.land[*i - wide] & crate::map::ROCK == 0).min_by_key(|i| (*i % wide).abs_diff(wide / 2)).map(|i| [(i % wide) as f32 * 2.0, (i / wide) as f32 * 2.0]),
            "giant" | "bones" => Some([a.giant[0] * 2.0, a.giant[1] * 2.0]),
            "lagoon" => w.sites.river.map(|([x, _], side)| [(x + side * w.size[1] * 0.04) * 2.0, w.size[1] * 0.03]),
            "seep" => w.sites.seeps.first().map(|p| [p[0] * 2.0, p[1] * 2.0 - 30.0]),
            "reef" => w.sites.reefs.get(w.sites.reefs.len() / 2).map(|i| i.0 as usize).map(|i| [(i % wide) as f32 * 2.0, (i / wide) as f32 * 2.0]),
            "icicles" => w.sites.ice.map(|i| [i.0 * 2.0, w.size[1] * 0.12]),
            "raft" => w.nature.drifting(&w.sites, w.water_size()[0] as usize, age).iter().find(|d| d.0 >> 24 == 1).map(|d| [d.1[0] * 2.0, 10.0]),
            _ => None,
        };
        if let Some(at) = close {
            shots.push(("near", at, zoom * 1.4));
        }
        for (place, center, zoom) in shots {
            // Lightning comes and goes, so a storm needs a moment with some.
            let time = if name == "storm" { (0..4000).map(|n| 100.0 + n as f32 * 0.05).max_by(|a, b| crate::nature::flash(*a, w.weather.storm).total_cmp(&crate::nature::flash(*b, w.weather.storm))).unwrap() } else { 40.0 };
            let t = s.draw(&w, &View::new(&s.soak.device, &s.pipes, &w), center, zoom, time, size);
            s.save(&t, &dir.join(format!("{name}-{place}.png")))?;
        }
    }
    Ok(())
}

/// Each event of happen.rs at its height, and the sickest cells after an outbreak.
fn befalls(s: &Studio, new: impl Fn() -> World, only: &str, size: [u32; 2], dir: &Path) -> Result<(), String> {
    use crate::happen::{ALL, DROUGHT, PLAGUE};
    for (i, h) in ALL.iter().enumerate().filter(|(_, h)| only.is_empty() || only.contains(h.name[0])) {
        let mut w = new();
        s.soak.steps(&mut w, 900, 8);
        w.call_up(crate::tree::calling(i), 0.7);
        // Salt builds up slowly in a drought.
        let wait = if i >= DROUGHT { h.lasts * 16.0 } else { h.lasts.min(90.0) * 12.0 + 300.0 };
        s.soak.steps(&mut w, wait as u32, 8);
        let name = h.name[0].replace(' ', "-");
        let shoot = |at: [f32; 2], zoom: f32, place: &str| {
            let v = View::new(&s.soak.device, &s.pipes, &w);
            let t = s.draw(&w, &v, at, zoom, w.age() as f32, size);
            s.save(&t, &dir.join(format!("befall-{name}-{place}.png")))
        };
        shoot([w.size[0] / 2.0, w.size[1] * 0.42], (size[0] as f32 / w.size[0]).min(size[1] as f32 / (w.size[1] * 1.25)), "whole")?;
        if i == PLAGUE {
            let bytes = s.read(w.capacity() as u64 * size_of::<Cell>() as u64, |enc, buf| enc.copy_buffer_to_buffer(&w.cells, 0, buf, 0, buf.size()));
            let cells: Vec<Cell> = bytemuck::pod_collect_to_vec(&bytes);
            println!("{} of {} cells are sick", cells.iter().filter(|c| c.alive == 1 && c.virus > 0.0).count(), cells.iter().filter(|c| c.alive == 1).count());
            for (n, far) in [0.35f32, 0.65, 0.95].into_iter().enumerate() {
                if let Some(c) = cells.iter().filter(|c| c.alive == 1 && c.virus > 0.0 && c.radius > 0.6).min_by(|a, b| (a.virus - far).abs().total_cmp(&(b.virus - far).abs())) {
                    shoot(c.pos, 34.0, &format!("sick-{n}"))?;
                    shoot(c.pos, 110.0, &format!("close-{n}"))?;
                }
            }
        }
    }
    Ok(())
}

/// The whole sea, and each of its rare places from near.
fn wonders(s: &Studio, mut w: World, warm: u32, size: [u32; 2], dir: &Path) -> Result<(), String> {
    s.soak.steps(&mut w, warm, 8);
    let whole = (size[0] as f32 / w.size[0]).min(size[1] as f32 / (w.size[1] * 1.25));
    let form = format!("{:?}", w.recipe.map.form).to_lowercase();
    let mut shots = vec![(format!("form-{form}"), [w.size[0] / 2.0, w.size[1] * 0.42], whole)];
    for (n, [x, y]) in w.places.iter().filter(|p| p.0 >= 8) {
        let name = crate::land::WONDERS[(n - 8) % 6].to_lowercase().replace(' ', "-");
        let at = [x * w.size[0], y * w.size[1]];
        shots.push((format!("wonder-{name}"), at, size[1] as f32 / (w.size[1] * 0.4)));
        shots.push((format!("wonder-{name}-near"), at, 5.0));
    }
    let v = View::new(&s.soak.device, &s.pipes, &w);
    for (name, at, zoom) in shots {
        s.save(&s.draw(&w, &v, at, zoom, w.age() as f32, size), &dir.join(format!("{name}.png")))?;
    }
    Ok(())
}

/// Pictures of single cells, of a division, and of a living world from far to near.
/// `only` limits it to pictures whose name contains that text.
pub fn run(dir: &Path, map: MapPlan, cells: u32, seed: u32, warm: u32, only: &str, size: [u32; 2]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let soak = Soak::new()?;
    let pipes = ViewPipelines::new(&soak.device, FORMAT);
    let s = Studio { soak, pipes, map: Default::default() };
    let new = |cells, start| {
        let recipe = Recipe { scale: cells, one_cell: false, start, map: map, seed, balance: BALANCE, mutation: MUTATION };
        World::new(&s.soak.device, &s.soak.queue, &s.soak.pipes, recipe)
    };
    if let Some(only) = only.strip_prefix("befall") {
        return befalls(&s, || new(cells, Start::Full), only.trim_start_matches('-'), size, dir);
    }
    let shoot = |name: &str, w: &World, v: &View, center, zoom, time| {
        let clock = std::time::Instant::now();
        let t = s.draw(w, v, center, zoom, time, size);
        s.save(&t, &dir.join(format!("{name}.png")))?;
        println!("{name}: {:.2} s", clock.elapsed().as_secs_f64());
        Ok::<(), String>(())
    };

    if only == "cost" {
        return cost(&s, new(cells, Start::Full), warm, size, dir);
    }
    if only == "food" {
        return food(&s, new(cells, Start::Full), warm, size, dir);
    }
    if only.starts_with("film") {
        return film(&s, new(cells, Start::Full), warm, size, dir, only.trim_start_matches("film").parse().unwrap_or(1));
    }
    if only == "sky" {
        return sky(&s, cells, seed, size, dir);
    }
    if only == "wonders" {
        return wonders(&s, new(cells, Start::Full), warm, size, dir);
    }
    if only == "maps" {
        return maps(&s, new(cells, Start::Full), warm, size, dir);
    }
    if let Some(only) = only.strip_prefix("nature") {
        return nature(&s, new(cells, Start::Full), only, size, dir);
    }
    let full = new(2000, Start::Full);
    let early = new(2000, Start::Early);
    let find = |w: &World, k: Kind, n: usize| w.tree.lines.iter().enumerate().filter(|f| f.1.genes.kind == k as u32).nth(n).map(|f| f.0).unwrap_or(0);
    let middle = [full.size[0] * 0.5, full.size[1] * 0.2];
    let short = size[0].min(size[1]) as f32;
    // Puts these cells into an otherwise empty world.
    let stage = |w: &World, list: &[Cell]| {
        let mut all = vec![Cell::default(); w.capacity() as usize];
        all[..list.len()].copy_from_slice(list);
        s.soak.queue.write_buffer(&w.cells, 0, bytemuck::cast_slice(&all));
        w.give_genes(&s.soak.queue, list);
        View::new(&s.soak.device, &s.pipes, w)
    };
    if "shapes".contains(only) {
        // One cell of every founding species, the last row on stalks if they have one.
        let list: Vec<Cell> = (0..full.tree.lines.len().min(15))
            .map(|k| {
                let place = [middle[0] + ((k % 5) as f32 - 2.0) * 4.2, middle[1] + ((k / 5) as f32 - 1.0) * 4.0];
                let mut c = grown(&full.tree.lines[k], k as u32, k as u32 * 7919 + 5, place, -0.5, 0.95);
                if full.tree.lines[k].genes.coat[3] > 0.1 {
                    c.anchor = [place[0] + 0.4, place[1] + 2.3 * c.radius];
                }
                c
            })
            .collect();
        shoot("shapes", &full, &stage(&full, &list), middle, short / 13.0, 3.0)?;
    }
    for (name, w, kind, n, seed) in [
        ("plant", &full, Kind::Plant, 1, 7u32),
        ("grazer", &full, Kind::Grazer, 1, 12),
        ("hunter", &full, Kind::Hunter, 1, 5),
        ("early", &early, Kind::Simple, 2, 9),
        ("vent", &full, Kind::Simple, 0, 3),
    ] {
        if !name.contains(only) && !"parts".contains(only) {
            continue;
        }
        let k = find(w, kind, n);
        let c = grown(&w.tree.lines[k], k as u32, seed * 7919, middle, 0.35, 0.95);
        let v = stage(w, &[c]);
        if name.contains(only) {
            shoot(name, w, &v, middle, short * 0.36 / c.radius, 3.0)?;
            // The same cell at sizes where it changes its level of detail.
            for px in [60.0, 28.0, 15.5, 14.5, 6.0] {
                if only.contains("levels") || only == name {
                    shoot(&format!("{name}-{px}px"), w, &v, middle, px / c.radius, 3.0)?;
                }
            }
        }
        if "parts".contains(only) {
            // Where each part ended up, as numbers from 0 to 1 across the picture, for writing labels.
            drop(s.draw(w, &v, middle, short * 0.36 / c.radius, 3.0, size));
            let raw = s.read(96 * 32, |enc, buf| enc.copy_buffer_to_buffer(v.parts(), 0, buf, 0, 96 * 32));
            let mut text = String::new();
            for p in raw.chunks(32) {
                let f = |i: usize| f32::from_le_bytes(p[i * 4..i * 4 + 4].try_into().unwrap());
                let kind = f(4).to_bits();
                if f(2) > 0.0 {
                    let (x, y) = (f(0) * c.angle.cos() - f(1) * c.angle.sin(), f(0) * c.angle.sin() + f(1) * c.angle.cos());
                    text += &format!("{kind} {x:.4} {y:.4} {:.4} {:.2}\n", f(2), f(5));
                }
            }
            std::fs::write(dir.join(format!("{name}-parts.txt")), text).map_err(|e| e.to_string())?;
        }
    }
    // What happens to a cell shows inside it: a virus, old age, a full store, glaring light, an alarm.
    for (name, kind) in [("state-sick", Kind::Grazer), ("state-old", Kind::Grazer), ("state-fed", Kind::Plant), ("state-glare", Kind::Plant), ("state-alarm", Kind::Hunter), ("state-hot", Kind::Hunter), ("state-stuck", Kind::Grazer), ("state-dawn", Kind::Plant), ("state-oil", Kind::Plant), ("state-dry", Kind::Plant), ("state-dying", Kind::Grazer), ("state-starved", Kind::Simple), ("state-red", Kind::Plant), ("state-hunger", Kind::Hunter), ("state-magnet", Kind::Simple), ("state-mould", Kind::Simple), ("state-ready", Kind::Simple), ("state-iron", Kind::Grazer)] {
        if !name.contains(only) {
            continue;
        }
        let k = find(&full, kind, 1);
        let k = if name == "state-magnet" { full.tree.lines.iter().position(|l| l.genes.bond[3] > 0.1).unwrap_or(k) } else if name == "state-mould" { full.tree.lines.iter().position(|l| l.genes.outside > 0.5).unwrap_or(k) } else { k };
        let mut c = grown(&full.tree.lines[k], k as u32, 12 * 7919, middle, 0.35, 0.95);
        let body = c.org.iter().sum::<i32>() as f32;
        match name {
            "state-sick" => (c.virus, c.strain) = (0.75, 0.6),
            "state-old" => (c.waste, c.harm, c.peroxide) = ((body * 0.13) as i32, 1.0, body * 0.06),
            "state-fed" => (c.phosphate, c.mrna, c.light) = ((body * 0.3) as i32, (body * 0.06) as i32, 0.4),
            "state-glare" => c.light = 2.4,
            "state-oil" => (c.lipid, c.ammonium, c.amino) = ((body * 1.1) as i32, 0, 0),
            "state-dry" => c.volume = body * 0.62,
            "state-stuck" => c.stuck = 0.8,
            "state-dawn" => (c.idle, c.light) = (0.6, 0.3),
            "state-dying" => c.health = 0.08,
            "state-starved" => c.atp = 0.0,
            "state-red" => (c.lipid, c.light) = ((body * 1.1) as i32, 2.0),
            "state-hunger" => (c.atp, c.lipid) = (body * 0.1, (body * 0.5) as i32),
            "state-mould" => c.age = 60.0,
            "state-iron" => (c.iron, c.raw) = ((body * 0.022) as i32, (body * 0.08) as i32),
            "state-ready" => c.dna = 46,
            "state-magnet" => c.iron = (body * 0.02) as i32 + 1,
            "state-hot" => (c.stress, c.age) = (0.4, 5000.0),
            _ => c.spark = 0.55,
        }
        shoot(name, &full, &stage(&full, &[c]), middle, short * 0.36 / c.radius, 3.0)?;
    }
    // A mat in which each cell has its job, and two bacteria with a gene bridge.
    if "state-mat".contains(only) || "state-bridge".contains(only) {
        let k = find(&full, Kind::Simple, 0);
        let mat: Vec<Cell> = (0..19u32)
            .map(|n| {
                let (ring, at) = if n == 0 { (0.0, 0.0) } else if n < 7 { (1.0, n as f32 / 6.0) } else { (2.0, n as f32 / 12.0) };
                let r = grown(&full.tree.lines[k], k as u32, 0, middle, 0.0, 0.95).radius * 2.15 * ring;
                let place = [middle[0] + r * (at * std::f32::consts::TAU).cos(), middle[1] + r * (at * std::f32::consts::TAU).sin()];
                Cell { kin: 0.8, ..grown(&full.tree.lines[k], k as u32, 7919 * 16 * (n + 1) + n % 16, place, at * 5.0, 0.95) }
            })
            .collect();
        shoot("state-mat", &full, &stage(&full, &mat), middle, short / (12.0 * mat[0].radius), 3.0)?;
        let mut pair = [mat[0], mat[1]];
        pair[1].pos = [middle[0] + 3.6 * mat[0].radius, middle[1] + 0.5];
        (pair[0].habit, pair[0].kin, pair[1].kin) = (2.0, 0.0, 0.0);
        shoot("state-bridge", &full, &stage(&full, &pair), [middle[0] + 1.8 * mat[0].radius, middle[1]], short / (6.0 * mat[0].radius), 3.0)?;
    }
    // Bacteria that shine together, from far away.
    if "state-milky".contains(only) {
        let k = full.tree.lines.iter().position(|l| l.genes.glow > 0.7).unwrap_or(find(&full, Kind::Simple, 0));
        let crowd: Vec<Cell> = (0..400u32)
            .map(|n| {
                let (far, at) = (60.0 * (n as f32 / 400.0).sqrt() * (0.7 + 0.3 * (n as f32 * 1.7).sin()), n as f32 * 2.4);
                Cell { flash: (n % 5 != 0) as u32 as f32, ..grown(&full.tree.lines[k], k as u32, 7919 * (n + 1), [middle[0] + 1.6 * far * at.cos(), middle[1] + 0.6 * far * at.sin()], at, 0.8) }
            })
            .collect();
        shoot("state-milky", &full, &stage(&full, &crowd), middle, short / 160.0, 0.0)?;
    }
    for (i, divide) in [0.08, 0.22, 0.4, 0.52, 0.66, 0.8, 0.94].into_iter().enumerate() {
        let name = format!("division-{}", i + 1);
        if name.contains(only) {
            let k = find(&full, Kind::Grazer, 1);
            let mut c = grown(&full.tree.lines[k], k as u32, 12 * 7919, middle, 0.0, 1.0);
            c.divide = divide;
            c.dna = 48;
            let v = stage(&full, &[c]);
            shoot(&name, &full, &v, middle, short * 0.29 / c.radius, 3.0)?;
        }
    }

    if ["world", "crowd", "near", "close"].iter().any(|n| n.contains(only)) {
        let mut w = new(cells, Start::Full);
        s.soak.steps(&mut w, warm, 1);
        let n = s.soak.count(&mut w);
        println!("{} cells alive after {warm} steps", n.alive);
        let v = View::new(&s.soak.device, &s.pipes, &w);
        let fit = (size[0] as f32 / w.size[0]).max(size[1] as f32 / w.size[1]);
        // Look where it is most crowded, away from the edges.
        let raw = s.read(w.cells.size(), |enc, buf| enc.copy_buffer_to_buffer(&w.cells, 0, buf, 0, w.cells.size()));
        let all: Vec<Cell> = bytemuck::pod_collect_to_vec(&raw);
        let mut best = ([w.size[0] / 2.0, w.size[1] / 2.0], 0.0);
        for c in all.iter().filter(|c| c.alive == 1).step_by(37) {
            let near = |o: &&Cell| o.alive == 1 && (o.pos[0] - c.pos[0]).abs() < 14.0 && (o.pos[1] - c.pos[1]).abs() < 8.0;
            let score: f32 = all.iter().filter(near).map(|o| o.radius * if o.org[2] > 0 { 1.0 } else { 0.3 }).sum();
            if score > best.1 && c.pos[1] > 20.0 && c.pos[1] < w.size[1] - 20.0 {
                best = (c.pos, score);
            }
        }
        let time = w.age() as f32;
        for (name, zoom) in [("world", fit), ("crowd", 7.0), ("near", 24.0), ("close", 75.0)] {
            if name.contains(only) {
                let scale = if zoom == fit { 1.0 } else { size[0] as f32 / 1920.0 };
                shoot(name, &w, &v, if zoom == fit { [w.size[0] / 2.0, w.size[1] / 2.0] } else { best.0 }, zoom * scale, time)?;
            }
        }
    }
    Ok(())
}

/// Food at work: watches a busy place for ten seconds, so that cells eat and die in view, and then looks closer.
fn food(s: &Studio, mut w: World, warm: u32, size: [u32; 2], dir: &Path) -> Result<(), String> {
    s.soak.steps(&mut w, warm, 1);
    let v = View::new(&s.soak.device, &s.pipes, &w);
    v.beat.set(Some(1.0 / 30.0));
    let read = |w: &World| -> Vec<Cell> { bytemuck::pod_collect_to_vec(&s.read(w.cells.size(), |enc, buf| enc.copy_buffer_to_buffer(&w.cells, 0, buf, 0, w.cells.size()))) };
    let all = read(&w);
    let near = |a: &Cell| all.iter().filter(|o| o.alive == 1 && o.org[12] > 0 && (o.pos[0] - a.pos[0]).abs() < 30.0 && (o.pos[1] - a.pos[1]).abs() < 16.0).count();
    let mut died = [0.0; 2];
    let center = all.iter().filter(|c| c.alive == 1 && c.pos[1] > 14.0).step_by(11).max_by_key(|c| near(c)).map_or([w.size[0] / 2.0, 20.0], |c| c.pos);
    for n in 0..300 {
        if n == 200 {
            // Some of them die, so that there are pieces to see.
            let mut all = read(&w);
            let here = |c: &&mut Cell| c.alive == 1 && (c.pos[0] - center[0]).abs() < 24.0 && (c.pos[1] - center[1]).abs() < 13.0;
            all.iter_mut().filter(here).step_by(9).for_each(|c| c.health = -1.0);
            died = all.iter().filter(|c| c.health < 0.0 && c.org[2] > 0).max_by(|a, b| a.pos[1].total_cmp(&b.pos[1])).map_or(center, |c| c.pos);
            s.soak.queue.write_buffer(&w.cells, 0, bytemuck::cast_slice(&all));
        }
        w.steps(&s.soak.device, &s.soak.queue, &s.soak.pipes, 1, 1.0);
        drop(s.shot(&w, &v, center, 6.0, 0.0, 1.0, [480, 270]));
    }
    // Where the most food is in the water, and what is usual.
    let raw = s.read(w.water.size(), |enc, buf| enc.copy_buffer_to_buffer(&w.water, 0, buf, 0, w.water.size()));
    let water: Vec<i32> = bytemuck::pod_collect_to_vec(&raw);
    let [wide, high] = w.water_size().map(|n| n as usize);
    let per = crate::world::CHANNELS as usize;
    for (name, k) in [("sugar", 3), ("dead matter", 4), ("oxygen", 1)] {
        let mut a: Vec<i32> = (0..wide * high).map(|i| water[w.water_at(i as u32) as usize * per + k]).collect();
        a.sort_unstable();
        println!("{name}: {:?} at 10, 50, 90, 99 and 100 percent", [10, 50, 90, 99, 100].map(|p| a[(a.len() - 1) * p / 100]));
    }
    let cells = read(&w);
    let seen = |c: &&Cell| c.alive == 1 && (c.pos[0] - center[0]).abs() < 38.0 && (c.pos[1] - center[1]).abs() < 21.0;
    let eater = cells.iter().filter(seen).max_by_key(|c| c.gut_c * 100 / c.body().max(1)).map_or(center, |c| c.pos);
    let plant = cells.iter().filter(seen).filter(|c| c.org[9] > 0).max_by(|a, b| a.light.total_cmp(&b.light)).map_or(center, |c| c.pos);
    let scale = size[0] as f32 / 1920.0;
    for (name, at, zoom) in [("eater", eater, 260.0), ("meal", eater, 90.0), ("bubbles", plant, 60.0), ("died", died, 70.0), ("near", center, 24.0), ("far", center, 9.0), ("sea", [w.size[0] / 2.0, w.size[1] / 2.0], size[0] as f32 / w.size[0] / scale)] {
        let t = s.shot(&w, &v, at, zoom * scale, 0.0, 1.0, size);
        s.save(&t, &dir.join(format!("food-{name}.png")))?;
    }
    Ok(())
}

/// Films five seconds at 60 pictures a second, at 1x or a faster speed, and measures how steadily cells move in it.
fn film(s: &Studio, mut w: World, warm: u32, size: [u32; 2], dir: &Path, speed: u32) -> Result<(), String> {
    s.soak.steps(&mut w, warm, 1);
    let v = View::new(&s.soak.device, &s.pipes, &w);
    v.beat.set(Some(1.0 / 60.0));
    let cells = |w: &World| -> Vec<Cell> { bytemuck::pod_collect_to_vec(&s.read(w.cells.size(), |enc, buf| enc.copy_buffer_to_buffer(&w.cells, 0, buf, 0, w.cells.size()))) };
    let all = cells(&w);
    let alive: Vec<&Cell> = all.iter().filter(|c| c.alive == 1).collect();
    let top = alive.iter().filter(|c| c.pos[1] < 4.0).count();
    println!("{} cells, {top} of them right below the surface", alive.len());
    // Look at a busy place below the surface.
    let near = |a: &Cell| alive.iter().filter(|o| (o.pos[0] - a.pos[0]).abs() < 12.0 && (o.pos[1] - a.pos[1]).abs() < 8.0).map(|o| o.radius).sum::<f32>();
    let center = alive.iter().step_by(7).filter(|c| c.pos[1] > 12.0).max_by(|a, b| near(a).total_cmp(&near(b))).map_or([w.size[0] / 2.0, 12.0], |c| c.pos);
    let mut paths: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut real = Vec::new();
    let mut seas: Vec<[Vec<f32>; 2]> = Vec::new();
    for frame in 0..300u32 {
        if speed == 1 {
            if frame % 2 == 0 {
                w.steps(&s.soak.device, &s.soak.queue, &s.soak.pipes, 1, 1.0);
            }
        } else {
            let due = |f: u32| f * speed / 2 / 8;
            for _ in due(frame)..due(frame + 1) {
                w.steps(&s.soak.device, &s.soak.queue, &s.soak.pipes, 1, 8.0);
            }
        }
        // The first half of each step is drawn on the way.
        let alpha = if speed == 1 { [0.5, 1.0][frame as usize % 2] } else { 1.0 };
        let t = s.shot(&w, &v, center, size[0] as f32 / 45.0, w.age() as f32, alpha, size);
        s.save(&t, &dir.join(format!("film-{frame:03}.png")))?;
        let raw = s.read(v.shown.size(), |enc, buf| enc.copy_buffer_to_buffer(&v.shown, 0, buf, 0, v.shown.size()));
        real.push(cells(&w).iter().map(|c| [0, 1].map(|i| c.prev[i] + (c.pos[i] - c.prev[i]) * alpha)).collect::<Vec<[f32; 2]>>());
        // How much dead matter (DEBRIS_C) shows in the water, as it is and as it is drawn.
        let raw_sea = s.read(v.sea.size(), |enc, buf| enc.copy_buffer_to_buffer(&v.sea, 0, buf, 0, v.sea.size()));
        let raw_water = s.read(w.water.size(), |enc, buf| enc.copy_buffer_to_buffer(&w.water, 0, buf, 0, w.water.size()));
        const SEA: usize = crate::view::SEA_BYTES as usize;
        let water: Vec<i32> = bytemuck::pod_collect_to_vec(&raw_water);
        let patches = w.water_size().iter().product::<u32>() as usize;
        let drawn: Vec<f32> = raw_sea.chunks(SEA).take(patches).map(|c| 1.0 - bytemuck::pod_read_unaligned::<f32>(&c[12..])).collect();
        seas.push([(0..drawn.len()).map(|i| water[(w.water_at(i as u32) * crate::world::CHANNELS) as usize + 4].max(0) as f32).map(|n| n / (n + 60.0)).collect(), drawn]);
        paths.push(raw.chunks(80).map(|c| bytemuck::pod_read_unaligned(&c[..8])).collect());
    }
    for (k, name) in ["water", "picture of the water"].into_iter().enumerate() {
        let (mut most, mut sum) = (0.0f64, 0.0);
        for f in 31..seas.len() {
            for i in 0..seas[f][k].len() {
                let d = (seas[f][k][i] - seas[f - 1][k][i]).abs() as f64;
                most = most.max(d);
                sum += d;
            }
        }
        println!("flicker of the {name}: {:.5} on average, {most:.3} at most", sum / ((seas.len() - 31) * seas[0][k].len()) as f64);
    }
    // How much the speed changes from one picture to the next, compared to the speed itself.
    for (name, paths) in [("cells", real), ("picture", paths)] {
        let (mut change, mut speed) = (0.0f64, 0.0f64);
        for t in paths.windows(3).skip(30) {
            for i in 0..t[0].len() {
                let go = |a: [f32; 2], b: [f32; 2]| [(b[0] - a[0]) as f64, (b[1] - a[1]) as f64];
                let (a, b) = (go(t[0][i], t[1][i]), go(t[1][i], t[2][i]));
                // Leaps are births and the seam.
                if a[0].hypot(a[1]) < 5.0 && b[0].hypot(b[1]) < 5.0 {
                    change += (b[0] - a[0]).hypot(b[1] - a[1]);
                    speed += b[0].hypot(b[1]);
                }
            }
        }
        println!("jerkiness of the {name}: {:.2}", change / speed.max(1e-9));
    }
    Ok(())
}

/// Measures how long the card takes to draw a full world at each zoom, without its simulation.
fn cost(s: &Studio, mut w: World, warm: u32, size: [u32; 2], dir: &Path) -> Result<(), String> {
    s.soak.steps(&mut w, warm, 1);
    let raw = s.read(w.cells.size(), |enc, buf| enc.copy_buffer_to_buffer(&w.cells, 0, buf, 0, w.cells.size()));
    let mut all: Vec<Cell> = bytemuck::pod_collect_to_vec(&raw);
    // Every place is filled with a copy of a living cell, so the world is as full as it can get.
    let alive: Vec<Cell> = all.iter().filter(|c| c.alive == 1).copied().collect();
    let mut dice = Dice(7);
    for c in all.iter_mut().filter(|c| c.alive == 0) {
        *c = alive[(dice.roll() * alive.len() as f32) as usize % alive.len()];
        c.pos = [dice.roll() * w.size[0], dice.roll() * w.size[1] * 0.7];
        c.prev = c.pos;
        c.seed = (dice.roll() * 1e9) as u32;
    }
    s.soak.queue.write_buffer(&w.cells, 0, bytemuck::cast_slice(&all));
    let mut v = View::new(&s.soak.device, &s.pipes, &w);
    let mut text = format!("{}, {} x {}, {} cells\n", s.soak.card, size[0], size[1], all.len());
    let fit = (size[0] as f32 / w.size[0]).max(size[1] as f32 / w.size[1]);
    let middle = [w.size[0] / 2.0, w.size[1] * 0.35];
    let big = all.iter().filter(|c| c.org[2] > 0 && c.pos[1] > 20.0).max_by(|a, b| a.radius.total_cmp(&b.radius)).unwrap_or(&all[0]);
    let ice = w.spots[crate::map::ICE - 1].map_or(0.5, |p| p[0]) * w.size[0];
    // Zooms around the points where the level of detail changes are the hardest ones.
    for (name, center, zoom) in [
        ("whole world", [w.size[0] / 2.0, w.size[1] / 2.0], fit),
        ("dots turn into bodies", middle, 4.0),
        ("only bodies", middle, 10.0),
        ("parts appear", middle, 20.0),
        ("only near cells", middle, 35.0),
        ("close", middle, 90.0),
        ("one cell fills the screen", big.pos, size[1] as f32 * 0.6 / big.radius),
        ("whole world with its sky", [w.size[0] / 2.0, w.size[1] / 2.0], size[0] as f32 / w.size[0]),
        ("only sky", [ice, -0.17 * w.size[1]], size[1] as f32 / (0.3 * w.size[1])),
        ("only sky, at midnight", [ice, -0.17 * w.size[1]], size[1] as f32 / (0.3 * w.size[1])),
    ] {
        if name.ends_with("midnight") {
            // The northern lights and stars cost the most. A world begins a quarter of a day after midnight.
            let left = (0.75 * crate::world::DAY - w.age()).max(0.0) * 30.0;
            s.soak.steps(&mut w, left as u32, 8);
            // A new view, or it would take the leap for fast-forward and leave them out.
            v = View::new(&s.soak.device, &s.pipes, &w);
        }
        drop(s.draw(&w, &v, center, zoom, 1.0, size));
        s.soak.wait();
        let (mut frames, clock) = (0, std::time::Instant::now());
        while clock.elapsed().as_secs_f64() < 2.0 {
            for i in 0..8 {
                drop(s.draw(&w, &v, center, zoom, 1.0 + (frames + i) as f32 * 0.016, size));
            }
            s.soak.wait();
            frames += 8;
        }
        text += &format!("{name}: {:.2} ms per picture\n", clock.elapsed().as_secs_f64() * 1000.0 / frames as f64);
    }
    print!("{text}");
    std::fs::write(dir.join("cost.txt"), text).map_err(|e| e.to_string())
}
