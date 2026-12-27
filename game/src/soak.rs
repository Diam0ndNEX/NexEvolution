//! Runs a world without a window, to check that life lasts and that no matter is made or lost.
use crate::groups::{self, Group};
use crate::species::Dice;
use crate::world::{best_adapter, open_device, Balance, Cell, LifePipelines, Recipe, Stats, World};
use std::{io::Write, time::Instant};

pub struct Soak {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub pipes: LifePipelines,
    pub card: String,
}
impl Soak {
    pub fn new() -> Result<Self, String> {
        // `--through dx12` also counts here, to compare the two ways to the card.
        let backends = match std::env::args().skip_while(|a| a != "--through").nth(1).as_deref() {
            Some("dx12") => wgpu::Backends::DX12,
            Some("vulkan") => wgpu::Backends::VULKAN,
            _ => wgpu::Backends::all(),
        };
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(best_adapter(&instance, backends, None)).ok_or("No graphics card found.")?;
        let (device, queue) = pollster::block_on(open_device(&adapter))?;
        Ok(Self { pipes: LifePipelines::new(&device), device, queue, card: format!("{} through {:?}", adapter.get_info().name, adapter.get_info().backend) })
    }
    pub fn wait(&self) {
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("graphics card stopped responding");
    }
    /// Runs `n` normal steps' worth of time, in steps that each stand for `stride` of them.
    pub fn steps(&self, w: &mut World, n: u32, stride: u32) {
        let mut left = n / stride;
        while left > 0 {
            let now = left.min(16);
            w.steps(&self.device, &self.queue, &self.pipes, now, stride as f32);
            self.wait();
            left -= now;
        }
    }
    pub fn bytes(&self, from: &wgpu::Buffer) -> Vec<u8> {
        let back = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: from.size(), usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(from, 0, &back, 0, back.size());
        self.queue.submit([enc.finish()]);
        back.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.wait();
        let raw = back.slice(..).get_mapped_range().map(|r| r.to_vec());
        raw.unwrap_or_default()
    }
    /// What must never happen: squares that still count cells after a step, and cells whose numbers are none.
    fn wrongs(&self, w: &World) -> String {
        let left: Vec<_> = self.bytes(&w.counts).chunks_exact(4).map(bytemuck::pod_read_unaligned::<i32>).enumerate().filter(|(_, n)| *n != 0).collect();
        let odd: Vec<_> = self.bytes(&w.cells).chunks_exact(size_of::<Cell>()).map(bytemuck::pod_read_unaligned::<Cell>).filter(|c| c.alive == 1 && ![c.pos[0], c.pos[1], c.radius, c.angle, c.turn, c.thrust, c.atp].iter().all(|x| x.is_finite())).collect();
        let first = odd.first().map(|c| format!(" (place {:?}, radius {}, angle {}, turn {}, thrust {}, atp {}, age {})", c.pos, c.radius, c.angle, c.turn, c.thrust, c.atp, c.age)).unwrap_or_default();
        format!("{} squares miscounted {:?}, {} cells with broken numbers{first}", left.len(), &left[..left.len().min(4)], odd.len())
    }
    /// How tightly cells sit together: each has to look at everyone in the squares around it.
    fn crowds(&self, w: &World) -> String {
        let raw = self.bytes(&w.cells);
        let [wide, high] = w.size.map(|s| (s / 3.2) as i32);
        let square = |p: [f32; 2]| [((p[0] / 3.2) as i32).min(wide - 1), ((p[1] / 3.2) as i32).min(high - 1)];
        let mut squares = vec![0u32; (wide * high) as usize];
        let places: Vec<_> = raw.chunks_exact(size_of::<Cell>()).map(bytemuck::pod_read_unaligned::<Cell>).filter(|c| c.alive == 1).map(|c| square(c.pos)).collect();
        for [x, y] in &places {
            squares[(y * wide + x) as usize] += 1;
        }
        let mut looks: Vec<u32> = places.iter().map(|[x, y]| ((y - 1).max(0)..(y + 2).min(high)).map(|y| (x - 1..x + 2).map(|x| squares[(y * wide + x.rem_euclid(wide)) as usize]).sum::<u32>()).sum()).collect();
        looks.sort_unstable();
        let at = |q: f64| looks.get((looks.len() as f64 * q) as usize).copied().unwrap_or(0);
        let all = looks.iter().map(|n| *n as u64).sum::<u64>() as f64;
        format!("neighbours  {:.1} on average, half up to {}, 99% up to {}, most {}\n", all / looks.len().max(1) as f64, at(0.5), at(0.99), looks.last().unwrap_or(&0))
    }
    pub fn cells(&self, w: &mut World) -> Vec<Cell> {
        let copy = w.export(&self.device, &self.queue, &self.pipes);
        self.wait();
        let raw = copy.read().unwrap();
        bytemuck::pod_collect_to_vec(&raw[..w.capacity() as usize * size_of::<Cell>()])
    }
    pub fn genes(&self, w: &mut World) -> Vec<crate::species::Genes> {
        let copy = w.export(&self.device, &self.queue, &self.pipes);
        self.wait();
        let raw = copy.read().unwrap();
        bytemuck::pod_collect_to_vec(&raw[w.genes_in_export()])
    }
    pub fn count(&self, w: &mut World) -> Stats {
        assert!(w.ask_stats(&self.device, &self.queue, &self.pipes, None));
        self.wait();
        w.stats(&self.queue).expect("stats")
    }
}

/// Measures which parts of a step cost the card the most, in a world that has filled up.
pub fn timing(recipe: Recipe, minutes: u32, out: Option<&std::path::Path>) -> Result<(), String> {
    let s = Soak::new()?;
    if !s.device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
        return Err(format!("{} has no clock.", s.card));
    }
    let mut w = World::new(&s.device, &s.queue, &s.pipes, recipe);
    s.steps(&mut w, minutes * 1800, 8);
    let alive = s.count(&mut w).alive;
    let mut sums = Vec::new();
    // Bundles as the game sends them, for a while, because a card that has rested runs faster at first.
    const BUNDLES: usize = 150;
    const STEPS: u32 = 8;
    let mut whole = 0.0;
    for i in 0..BUNDLES * 2 {
        if i == BUNDLES {
            (whole, sums) = (0.0, Vec::new());
        }
        whole += w.timed_steps(&s.device, &s.queue, &s.pipes, STEPS, 8.0, &mut sums);
    }
    let each = 1.0 / (BUNDLES as u32 * STEPS) as f64;
    let mut text = format!("{}, {alive} cells, milliseconds for each long step\n", s.card);
    for (name, t, after) in &sums {
        text += &format!("{name:<12}{:.4}, then {:.4}\n", t * each, after * each);
    }
    let parts = sums.iter().map(|t| t.1).sum::<f64>();
    text += &format!("{:<12}{:.4}\n{:<12}{:.4}\n", "between", (whole - parts) * each, "all", whole * each);
    // The same without the clock, all in one go.
    let clock = std::time::Instant::now();
    const PLAIN: u32 = 100;
    for _ in 0..PLAIN {
        w.steps(&s.device, &s.queue, &s.pipes, 16, 8.0);
        s.wait();
    }
    text += &format!("{:<12}{:.4}, with {} cells at the end\n", "plain", clock.elapsed().as_secs_f64() * 1000.0 / (PLAIN * 16) as f64, s.count(&mut w).alive);
    // What the game asks for beside the steps: a count of everything, and the census.
    let clock = std::time::Instant::now();
    for _ in 0..PLAIN {
        s.count(&mut w);
    }
    text += &format!("{:<12}{:.4}\n", "counting", clock.elapsed().as_secs_f64() * 1000.0 / PLAIN as f64);
    let pipes = crate::census::CensusPipelines::new(&s.device);
    let mut census = crate::census::Census::new(&s.device, &pipes, &w);
    let clock = std::time::Instant::now();
    for _ in 0..PLAIN {
        while census.finish().is_none() {
            census.step(&s.device, &s.queue, &pipes, &w);
            s.wait();
        }
    }
    text += &format!("{:<12}{:.4}\n", "census", clock.elapsed().as_secs_f64() * 1000.0 / PLAIN as f64);
    text += &s.crowds(&w);
    print!("{text}");
    out.map_or(Ok(()), |p| std::fs::write(p, &text).map_err(|e| e.to_string()))
}

/// Runs a world one part of a step at a time. The file always names the part that is running, so when the card gives up,
/// it says where. Every world minute it adds a line with the slowest part so far in that minute, and how crowded it is.
pub fn trace(recipe: Recipe, minutes: u32, out: &std::path::Path) -> Result<(), String> {
    use std::io::{Seek, SeekFrom};
    let failed = |e: std::io::Error| e.to_string();
    let s = Soak::new()?;
    let mut w = World::new(&s.device, &s.queue, &s.pipes, recipe);
    let mut file = std::fs::File::create(out).map_err(failed)?;
    let mut lines = format!("{}\n", s.card);
    for minute in 0..minutes {
        let (mut step, mut slowest) = (0u32, ("", 0.0, 0));
        for _ in 0..225 {
            let now = std::cell::Cell::new(step);
            w.traced_steps(
                &s.device,
                &s.queue,
                &s.pipes,
                1,
                8.0,
                |name| {
                    let _ = file.seek(SeekFrom::Start(lines.len() as u64)).and_then(|_| write!(file, "running: minute {minute}, step {}, {name}               ", now.get()));
                },
                |name, ms| {
                    if ms > slowest.1 {
                        slowest = (name, ms, now.get());
                    }
                },
            );
            step += 1;
        }
        lines += &format!("minute {minute}: {} cells, slowest {} with {:.2} ms in step {}, {}, {}", s.count(&mut w).alive, slowest.0, slowest.1, slowest.2, s.crowds(&w).lines().next().unwrap_or(""), s.wrongs(&w));
        lines.push('\n');
        file.seek(SeekFrom::Start(0)).and_then(|_| file.write_all(lines.as_bytes())).map_err(failed)?;
    }
    println!("{lines}");
    Ok(())
}

/// Counts all matter after every part of every long step, and says which part made or lost some. Slow, and only for that.
/// With `count`, the cells also look which of them it was: 1 looks at the end of the part where they live, 2 after each piece of it.
pub fn hunt(recipe: Recipe, minutes: u32, count: u32, out: &std::path::Path) -> Result<(), String> {
    let mut s = Soak::new()?;
    if count > 0 {
        s.pipes = LifePipelines::counting(&s.device, count > 1);
    }
    let mut w = World::new(&s.device, &s.queue, &s.pipes, recipe);
    let mut before: [u32; 7] = s.count(&mut w).matter()[..7].try_into().unwrap();
    let mut lines = format!("{}\n", s.card);
    for minute in 0..minutes {
        for step in 0..225 {
            let weather = w.weather;
            w.hunted_step(&s.device, &s.queue, &s.pipes, 8.0, |name, now, slips| {
                for slip in slips.chunks(crate::world::SLIP as usize).filter(|_| name == "live") {
                    lines += &format!("minute {minute}, step {step}, a cell lost carbon: {:?}\n", slip.iter().map(|n| *n as i32).collect::<Vec<_>>());
                }
                if now != before {
                    let off: Vec<i32> = now.iter().zip(before).map(|(a, b)| a.wrapping_sub(b) as i32).collect();
                    lines += &format!("minute {minute}, step {step}, {name}: carbon, nitrogen, phosphorus, sodium, potassium, gases, iron changed by {off:?}, {weather:?}\n");
                    before = now;
                }
            });
        }
        w.change(&s.device, &s.queue, &s.pipes, true);
        lines += &format!("minute {minute}: {} cells, {}\n", s.count(&mut w).alive, s.wrongs(&w));
        std::fs::write(out, &lines).map_err(|e| e.to_string())?;
    }
    println!("{lines}");
    Ok(())
}

/// Opens the newest moment of every saved world, without changing any, and says whether it works.
pub fn check_saves(out: Option<&std::path::Path>) -> Result<(), String> {
    let s = Soak::new()?;
    let home = crate::save::home();
    let mut text = format!("{}\n", home.display());
    for saved in crate::save::worlds(&home) {
        let Some(last) = saved.moments.last() else { continue };
        let result = crate::save::read(&last.path).map_err(|e| e.to_string()).and_then(|(story, raw)| {
            let mut w = World::restore(&s.device, &s.queue, &s.pipes, story.recipe, story.age, story.tick, story.tree, &raw).ok_or("its size does not fit")?;
            Ok(format!("opens, {} cells, {} when it was saved", s.count(&mut w).alive, last.alive))
        });
        text += &format!("{} ({} moments): {}\n", last.path.display(), saved.moments.len(), result.unwrap_or_else(|e| format!("DOES NOT OPEN: {e}")));
    }
    print!("{text}");
    out.map_or(Ok(()), |p| std::fs::write(p, &text).map_err(|e| e.to_string()))
}

/// What cells of this kind died of so far.
fn ends_of(w: &World, kind: u32) -> [u32; crate::tale::FATES] {
    let mut ends = [0u32; crate::tale::FATES];
    w.tale.folks.iter().zip(&w.tree.lines).filter(|(_, l)| l.genes.kind == kind).for_each(|(f, _)| ends.iter_mut().zip(f.fates).for_each(|(a, b)| *a += b));
    ends
}
/// Returns false if life died out or matter changed.
/// Goes on from a saved moment if there is one, which stays as it is.
pub fn run(recipe: Recipe, from: Option<&std::path::Path>, minutes: f64, stride: u32, only: &str, out: Option<&std::path::Path>) -> Result<bool, String> {
    let mut file = out.map(std::fs::File::create).transpose().map_err(|e| e.to_string())?;
    let mut say = |line: String| {
        println!("{line}");
        if let Some(f) = &mut file {
            let _ = writeln!(f, "{line}");
        }
    };
    let s = Soak::new()?;
    let mut w = match from {
        Some(path) => {
            let (story, raw) = crate::save::read(path).map_err(|e| e.to_string())?;
            World::restore(&s.device, &s.queue, &s.pipes, story.recipe, story.age, story.tick, story.tree, &raw).ok_or("The size of the saved world does not fit.")?
        }
        None => World::new(&s.device, &s.queue, &s.pipes, recipe),
    };
    let recipe = w.recipe;
    // Is it the water or the genes that keep an old world from recovering? "sow" lets fresh cells of every kind hatch
    // in it, and "swap" takes away all that lived there before.
    if only == "swap" {
        w.act(&s.device, &s.queue, &s.pipes, crate::god::Act::Remove(crate::god::Cells::Around { at: [0.0; 2], radius: 1e6 }));
        s.steps(&mut w, 8, 8);
    }
    if matches!(only, "swap" | "sow") {
        let fresh = crate::species::founders(5, crate::species::Start::Full);
        let mut dice = crate::species::Dice(77);
        let mut short = 0;
        for n in 0..240 {
            let genes = fresh[n % fresh.len()].genes;
            let at = [dice.roll() * w.size[0], (0.03 + 0.3 * dice.roll()) * w.size[1]];
            let had = s.count(&mut w);
            if w.crowded(had.alive) { w.grow(&s.device, &s.queue, &s.pipes); }
            w.act(&s.device, &s.queue, &s.pipes, crate::god::Act::Hatch { genes, line: 0, at, radius: 30.0, count: 50 });
            let now = s.count(&mut w);
            if now.alive - had.alive < 45 && short < 40 {
                short += 1;
                say(format!("Batch {n}: only {} of 50 hatched. Kind {}, size {:.0}, at {at:.0?}, {} species, {} cells, room {}", now.alive - had.alive, genes.kind, genes.size, now.species, now.alive, w.capacity()));
            }
            s.steps(&mut w, 8, 8);
        }
    }
    let end = w.age() + minutes * 60.0;
    s.wait();
    let start = s.count(&mut w);
    say(format!("{}, room for {} cells, {:.0} MB, seed {}", s.card, w.capacity(), w.bytes as f64 / 1e6, recipe.seed));
    say("minute,alive,plants,grazers,hunters,simple,resting,of these plants/grazers/hunters/simple,species,born,starved,eaten,old,oxygen%,free_n%,matter,speed,ill,asleep".into());
    let clock = Instant::now();
    let every = if minutes > 12.0 { 60.0 } else { 15.0 };
    let mut last = start.clone();
    let at_first: Vec<_> = (0..4).map(|k| ends_of(&w, k)).collect();

    while w.age() < end - 1.0 {
        s.steps(&mut w, (every * 30.0) as u32, stride);
        last = s.count(&mut w);
        if w.crowded(last.alive) && w.grow(&s.device, &s.queue, &s.pipes) {
            say(format!("Room for {} cells now, {:.0} MB", w.capacity(), w.bytes as f64 / 1e6));
            last = s.count(&mut w);
        }
        let kinds = last.kinds;
        let same = last.matter() == start.matter();
        // Cells that are full of viruses, and cells where one sleeps.
        let ill = s.cells(&mut w).iter().filter(|c| c.alive == 1).fold([0; 2], |n, c| [n[0] + (c.virus > 0.0) as u32, n[1] + (c.virus < 0.0) as u32]);
        say(format!(
            "{:.2},{},{},{},{},{},{},{},{},{},{},{},{},{:.0},{:.0},{},{:.1}x,{},{}",
            w.age() / 60.0,
            last.alive,
            kinds[0],
            kinds[1],
            kinds[2],
            kinds[3],
            last.resting,
            last.cysts_by_kind(&w.tree).map(|n| n.to_string()).join("/"),
            last.species,
            last.born,
            last.starved,
            last.eaten,
            last.old,
            last.oxygen as f64 / last.gases as f64 * 100.0,
            last.free_nitrogen as f64 / last.nitrogen as f64 * 100.0,
            if same { "exact" } else { "CHANGED" },
            (w.age() + minutes * 60.0 - end) / clock.elapsed().as_secs_f64(),
            ill[0],
            ill[1],
        ));
        // A world of one cell hangs on its first few, so say how they are. It began at `cradle`.
        if (1..=4).contains(&last.alive) && recipe.one_cell {
            for c in s.cells(&mut w).iter().filter(|c| c.alive == 1) {
                say(format!("A first cell, from {:.2?} in {:.0?}: body {}, health {:.2}, atp {:.0}, sugar {}, starch {}, fat {}, amino {}, ammonium {}, phosphate {}, bases {}, dna {}, light {:.2}, shell {:.1}, harm {:.2}, stress {:.2}, virus {:.2}, volume {:.0}, at {:.0?}, division {:.2}", w.cradle, w.size, c.org.iter().sum::<i32>(), c.health, c.atp, c.sugar, c.starch, c.lipid, c.amino, c.ammonium, c.phosphate, c.nucleo, c.dna, c.light, c.rest, c.harm, c.stress, c.virus, c.volume, c.pos, c.divide));
            }
        }
        if !same {
            say(format!("{:?} -> {:?}", start.matter(), last.matter()));
            return Ok(false);
        }
        if last.alive == 0 {
            say("Life died out.".into());
            return Ok(false);
        }
    }
    let [wide, high] = w.water_size().map(|n| n as usize);
    let events = w.nature.events(&w.sites, wide, high, end - minutes * 60.0, end);
    say(format!("Events: {}", events.iter().map(|e| format!("{} at {:.0}", crate::happen::Happen::of(e.what).map_or(e.what.to_string(), |(_, h)| h.name[0].into()), e.age / 60.0)).collect::<Vec<_>>().join(", ")));
    // New groups may well appear.
    if start.kinds.iter().zip(last.kinds).any(|(before, now)| *before > 0 && now == 0) {
        say("A whole group of life died out.".into());
        return Ok(false);
    }
    let new: Vec<_> = w.tree.lines.iter().filter(|l| l.parent != crate::tree::NONE && l.notable()).collect();
    say(last.sea.words(w.water_size().iter().product::<u32>() as f32, last.air));
    say(format!("{} new species, {} of them alive. {} found in all.", new.len(), new.iter().filter(|l| l.alive()).count(), w.tree.lines.len()));
    let cells = s.cells(&mut w);
    let genes = s.genes(&mut w);
    let copy = w.export(&s.device, &s.queue, &s.pipes);
    s.wait();
    let raw = copy.read().ok_or("The water can't be read.")?;
    let water: Vec<i32> = bytemuck::pod_collect_to_vec(&raw[w.water_in_export()]);
    let mut top: Vec<_> = w.tree.lines.iter().filter(|l| l.alive()).collect();
    top.sort_by_key(|l| std::cmp::Reverse(l.now));
    // What each species lives from, and how many cells each group has.
    let mut diets = vec![[0.0f32; 8]; w.room_for_kinds()];
    for c in cells.iter().filter(|c| c.alive == 1) {
        let food = groups::remembered(c.food);
        diets[c.species as usize].iter_mut().zip(food).for_each(|(d, f)| *d += f);
    }
    let group = |l: &crate::tree::Line| Group::of(&diets[l.slot as usize], &l.genes);
    for g in Group::ALL {
        let all: Vec<_> = top.iter().filter(|l| group(l) == g).collect();
        if !all.is_empty() {
            say(format!("{}: {} cells of {} species", g.name(), all.iter().map(|l| l.now).sum::<u32>(), all.len()));
        }
    }
    for t in crate::types::Type::ALL {
        let all: Vec<_> = top.iter().filter(|l| crate::types::Type::of(&l.genes) == t).collect();
        if !all.is_empty() {
            say(format!("{}: {} cells of {} species", t.name(), all.iter().map(|l| l.now).sum::<u32>(), all.len()));
        }
    }
    // Weapons of those who live from animals, and how armed and unarmed ones fare.
    let hunts = |c: &Cell| { let d = groups::remembered(c.food); d[5] + d[6] + d[7] > 0.5 };
    let own: Vec<_> = cells.iter().zip(&genes).filter(|(c, _)| c.alive == 1 && hunts(c)).collect();
    let arm = |what: fn(&crate::species::Genes) -> f32| own.iter().filter(|(_, g)| what(g) > 0.1).count();
    say(format!("{} cells live mostly from animals. With a nucleus {}, mitochondria {}, asleep {}, mean size {:.0}, darts {}, venom {}, snap muscles {}, piercing {}, bursting {}, biting {}, groups {}, cannibals {}", own.len(), arm(|g| g.want[2] * 100.0), arm(|g| g.want[8] * 100.0),
        own.iter().filter(|(c, _)| c.rest > 0.0).count(), own.iter().map(|(_, g)| g.size).sum::<f32>() / own.len().max(1) as f32, arm(|g| g.arms[0]), arm(|g| g.arms[1]), arm(|g| g.arms[3]), arm(|g| g.eat[0]), arm(|g| g.eat[1]), arm(|g| g.eat[2]), arm(|g| g.eat[3]), arm(|g| g.cannibal)));
    // Who hides where nobody can breathe, how much of all life each kind is by weight, and what mouths live from beside vent enzymes.
    let airless = |c: &Cell| (c.o2 as f32) < 0.05 * c.volume;
    let kinds: Vec<String> = (0..4).map(|k| {
        let own: Vec<_> = cells.iter().zip(&genes).filter(|(c, g)| c.alive == 1 && g.kind == k).map(|(c, _)| c).collect();
        format!("{:.0}% ({:.0}% without oxygen)", own.iter().map(|c| c.body() as f32).sum::<f32>() * 100.0 / cells.iter().filter(|c| c.alive == 1).map(|c| c.body() as f32).sum::<f32>().max(1.0), own.iter().filter(|c| airless(c)).count() as f32 * 100.0 / own.len().max(1) as f32)
    }).collect();
    say(format!("By weight, plants, grazers, hunters and simple cells are {}. With hydrogenosomes: {}", kinds.join(", "), cells.iter().zip(&genes).filter(|(c, g)| c.alive == 1 && g.guest[0] + g.guest[2] > 0.05).count()));
    for n in 0..6 {
        let own: Vec<_> = cells.iter().zip(&genes).filter(|(c, g)| c.alive == 1 && g.want[10] > 0.015 && g.want[12] > 0.015 && ((((g.skin_vent + g.bond[1..].iter().sum::<f32>()) * 10.0).ceil() as usize).min(5) == n)).map(|(c, g)| (groups::remembered(c.food), g.want[10] + g.want[12])).collect();
        if !own.is_empty() {
            let part = |what: fn(&groups::Diet) -> f32| own.iter().map(|(d, _)| what(d)).sum::<f32>() * 100.0 / own.len() as f32;
            say(format!("With a mouth and vent enzymes up to 0.{n}: {} cells, {:.0}% from chemicals, {:.0}% from prey, {:.0}% from light, mouth {:.3}", own.len(), part(|d| d[1]), part(|d| d[4] + d[5] + d[6] + d[7]), part(|d| d[0]), own.iter().map(|o| o.1).sum::<f32>() / own.len() as f32));
        }
    }
    let with = |part: usize| cells.iter().zip(&genes).filter(|(c, g)| c.alive == 1 && g.want[part] > 0.0).count();
    say(format!("{} guests moved in for good. Cells with a nucleus: {}, mitochondria: {}, chloroplasts: {}", last.joined, with(2), with(8), with(9)));
    let mean = |what: fn(&crate::species::Genes) -> f32| cells.iter().zip(&genes).filter(|(c, _)| c.alive == 1).map(|(_, g)| what(g)).sum::<f32>() / last.alive as f32;
    let burst: u32 = w.tale.folks.iter().map(|f| f.fates[crate::tale::LYSED]).sum();
    let docked: Vec<usize> = (0..4).map(|k| cells.iter().zip(&genes).filter(|(c, g)| c.alive == 1 && g.kind == k && g.pact[0] > 0.05).count()).collect();
    let sort = |k: u32| cells.iter().zip(&genes).filter(move |(c, g)| c.alive == 1 && g.kind == k);
    say(format!("Rowed by bacteria: {} grazers, {} hunters. In cysts: {} of {} grazers, {} of {} hunters", sort(1).filter(|(c, g)| c.idle > 0.0 && g.want[9] <= 0.0).count(), sort(2).filter(|(c, g)| c.idle > 0.0 && g.want[9] <= 0.0).count(), sort(1).filter(|(c, _)| c.rest > 0.0).count(), sort(1).count(), sort(2).filter(|(c, _)| c.rest > 0.0).count(), sort(2).count()));
    let docks = |k: std::ops::RangeInclusive<u32>| cells.iter().zip(&genes).filter(move |(c, g)| c.alive == 1 && c.rest <= 0.0 && k.contains(&g.kind) && g.pact[0] > 0.05);
    let gaps: Vec<f32> = docks(3..=3).filter(|(c, g)| c.org[20] > 0 && g.want[2] <= 0.0).map(|(c, _)| docks(1..=2).map(|(o, _)| (o.pos[0] - c.pos[0]).hypot(o.pos[1] - c.pos[1]) - o.radius - c.radius).fold(9999.0, f32::min).round()).collect();
    say(format!("Bacteria that hold on to a partner to row it: {}", cells.iter().filter(|c| c.alive == 1).filter(|c| c.anchor[1] < 0.0).count()));
    say(format!("Bacteria with tails that dock, and how far away their nearest large partner is: {gaps:?}"));
    say(format!("Partners gave each other food {} times. Cells that dock: {} plants, {} grazers, {} hunters, {} simple. Of all cells give: {:.3}, remember cheaters: {:.3}", w.tale.trades, docked[0], docked[1], docked[2], docked[3], mean(|g| f32::from(g.pact[1] > 0.05)), mean(|g| f32::from(g.pact[2] > 0.05))));
    let jobs = cells.iter().zip(&genes).filter(|(c, _)| c.alive == 1).fold([0u32; 5], |mut n, (c, g)| { n[c.job(g.sea[3])] += 1; n });
    let simple: Vec<_> = cells.iter().zip(&genes).filter(|(c, g)| c.alive == 1 && g.want[2] == 0.0).collect();
    let mats: Vec<f32> = cells.iter().zip(&genes).filter(|(c, g)| c.alive == 1 && g.sea[3] > 0.1).map(|(c, _)| c.kin).collect();
    say(format!("Jobs in mats ({} cells that make slime, {} of them close together): {} builders, {} scouts, {} givers, {} sleepers. Gene bridges: {}, now open: {}. Of {} cells without a nucleus have an antidote: {}", mats.len(), mats.iter().filter(|k| **k > 0.4).count(), jobs[1], jobs[2], jobs[3], jobs[4], w.tale.bridges, cells.iter().zip(&genes).filter(|(c, g)| c.alive == 1 && g.kind == 3 && c.habit > 0.0).count(), simple.len(), simple.iter().filter(|(_, g)| g.arms[2] > 0.1).count()));
    let living = || cells.iter().filter(|c| c.alive == 1);
    say(format!("Inside: {} hold a nitrate tank with {:.0} on average, {} have hardened drops, light machines are {:.2} down, used to {:.3} more or less warmth", living().filter(|c| c.tank > 0).count(), living().map(|c| c.tank as f32).sum::<f32>() / living().filter(|c| c.tank > 0).count().max(1) as f32, living().filter(|c| c.stuck > 0.05).count(), living().map(|c| c.idle).sum::<f32>() / last.alive.max(1) as f32, living().map(|c| c.used.abs()).sum::<f32>() / last.alive.max(1) as f32));
    say(format!("Burst by viruses: {burst}. Mixed their genes: {}. On average: cutting enzymes {:.2}, jumping genes {:.2}, mixing {:.2}. Remember a virus: {}", last.mated, mean(|g| g.ill[1]), mean(|g| g.ill[3]), mean(|g| g.bond[0]), genes.iter().zip(&cells).filter(|(g, c)| c.alive == 1 && g.ill[2] > 0.0).count()));
    // Where the scarce atoms are: what is left in the water, and what cells hold in reserve or in their DNA.
    let hold = |what: fn(&crate::world::Cell) -> i32| cells.iter().filter(|c| c.alive == 1).map(|c| what(c) as i64).sum::<i64>();
    let genetic = hold(|c| c.nucleo + c.mrna + c.dna);
    let phosphate = last.phosphorus as i64 - genetic - hold(|c| c.phosphate + c.gut_p);
    let patches = w.water_size().map(|n| n as f64).iter().product::<f64>();
    let bodies = hold(|c| c.body());
    say(format!("Phosphorus: {:.1} % in the water, which is {:.1} for each patch, {:.1} % in genes, {:.1} % in reserve. Nitrogen in cells: {:.1} %. Bodies: {bodies} parts, {:.0} for each cell. Abilities slow cells {:.2} times, and those that hunt {:.2} times",
        phosphate as f64 / last.phosphorus as f64 * 100.0, phosphate as f64 / patches, genetic as f64 / last.phosphorus as f64 * 100.0, hold(|c| c.phosphate + c.gut_p) as f64 / last.phosphorus as f64 * 100.0,
        (bodies + genetic + hold(|c| c.ammonium + c.gut_n + c.amino + c.raw + c.folded + c.packed + c.waste)) as f64 / last.nitrogen as f64 * 100.0, bodies as f64 / last.alive.max(1) as f64,
        mean(crate::body::slowed), cells.iter().zip(&genes).filter(|(c, g)| c.alive == 1 && matches!(g.kind, 1 | 2)).map(|(_, g)| crate::body::slowed(g)).sum::<f32>() / (last.kinds[1] + last.kinds[2]).max(1) as f32));
    let swell = |k: u32| { let own: Vec<f32> = cells.iter().zip(&genes).filter(|(c, g)| c.alive == 1 && g.kind == k).map(|(c, _)| c.volume / c.body().max(1) as f32).collect(); own.iter().sum::<f32>() / own.len().max(1) as f32 };
    say(format!("In a patch: salt {:.0}, potassium {:.1}, ammonium {:.1}. In cells: {:.1} % of the salt and {:.1} % of the potassium. Swollen, by kind: {:.2?}. Voltage: {:.0}",
        (last.sodium as i64 - hold(|c| c.na)) as f64 / patches, (last.potassium as i64 - hold(|c| c.k)) as f64 / patches, last.free_nitrogen as f64 / patches,
        hold(|c| c.na) as f64 / last.sodium as f64 * 100.0, hold(|c| c.k) as f64 / last.potassium as f64 * 100.0, [0, 1, 2, 3].map(swell), cells.iter().filter(|c| c.alive == 1).map(|c| c.voltage).sum::<f32>() / last.alive.max(1) as f32));
    // What holds them back: reserves for each part of the body, and how crowded the places are where they live.
    let mut full: std::collections::HashMap<(i32, i32), [f32; 2]> = Default::default();
    let square = |c: &crate::world::Cell| ((c.pos[0] / 16.0) as i32, (c.pos[1] / 16.0) as i32);
    for (c, g) in cells.iter().zip(&genes).filter(|(c, _)| c.alive == 1) {
        full.entry(square(c)).or_default()[(g.kind == 0 || g.kind == 3) as usize] += c.body() as f32;
    }
    for kind in 0..4 {
        let own: Vec<_> = cells.iter().zip(&genes).filter(|(c, g)| c.alive == 1 && c.rest <= 0.0 && g.kind == kind).collect();
        let each = |f: &dyn Fn(&crate::world::Cell, &crate::species::Genes) -> f32| own.iter().map(|(c, g)| f(c, g)).sum::<f32>() / own.len().max(1) as f32;
        let part = |f: &dyn Fn(&crate::world::Cell) -> f32| each(&|c, _| f(c) / c.body().max(1) as f32);
        say(format!("Awake, kind {kind}: {} cells, grown to {:.2} of their size, energy {:.2}, sugar {:.2}, starch {:.2}, fat {:.2}, amino {:.3}, ammonium {:.3}, phosphate {:.3}, letters {:.3}, iron {:.3}, oxygen {:.2}, light {:.2}, health {:.2}, venom {:.2}, stress {:.2}, harm {:.2}, virus {:.2}, kin {:.2}, voltage {:.0}, age {:.2} of their life, depth {:.2}, neighbours {:.0} parts of eaters and {:.0} of others",
            own.len(), each(&|c, g| c.body() as f32 / g.size), part(&|c| c.atp), part(&|c| c.sugar as f32), part(&|c| c.starch as f32), part(&|c| c.lipid as f32), part(&|c| c.amino as f32), part(&|c| c.ammonium as f32),
            part(&|c| c.phosphate as f32), part(&|c| (c.nucleo + c.mrna) as f32), part(&|c| c.iron as f32), part(&|c| c.o2 as f32), each(&|c, _| c.light), each(&|c, _| c.health), each(&|c, _| c.venom), each(&|c, _| c.stress), each(&|c, _| c.harm),
            each(&|c, _| c.virus), each(&|c, _| c.kin), each(&|c, _| c.voltage), each(&|c, g| c.age / g.life), each(&|c, _| c.pos[1] / w.size[1]), each(&|c, _| full[&square(c)][0]), each(&|c, _| full[&square(c)][1])));
    }
    // Is there anything left to grow from in the light, or did it all end up in the deep?
    let [wide, high] = w.water_size().map(|n| n as usize);
    let part = high.div_ceil(12);
    for band in 0..high.div_ceil(part) {
        let rows = band * part..((band + 1) * part).min(high);
        let n = (rows.len() * wide) as f32;
        let of = |what: usize| (rows.start * wide..rows.end * wide).map(|p| water[p * crate::world::CHANNELS as usize + what].max(0) as f32).sum::<f32>() / n;
        let living = cells.iter().filter(|c| c.alive == 1 && rows.contains(&((c.pos[1] / w.size[1] * high as f32) as usize))).map(|c| c.body() as f32).sum::<f32>() / n;
        say(format!("From {:.2} deep: bodies {living:.0}, carbon dioxide {:.0}, oxygen {:.0}, ammonium {:.1}, nitrate {:.1}, phosphate {:.1}, potassium {:.1}, iron {:.2}, rust {:.2}, dead matter {:.0}, sugar {:.0}, plant smell {:.0}, hydrogen {:.1}, methane {:.1}",
            band as f32 * part as f32 / high as f32, of(0), of(1), of(2), of(18), of(6), of(8), of(13), of(20), of(4), of(3), of(9), of(24), of(19)));
    }
    // What it dies of, only in this run.
    let died: Vec<[u32; crate::tale::FATES]> = (0..4).map(|k| ends_of(&w, k)).collect();
    say(format!("Deaths in this run (eaten, starved, old, poisoned, burst, removed, crowded, sunburn, weather, broken, venom, acid, then born, fed, joined, viruses): {:?}", died.iter().zip(&at_first).map(|(a, b)| std::array::from_fn::<u32, { crate::tale::FATES }, _>(|n| a[n].saturating_sub(b[n]))).collect::<Vec<_>>()));
    // For each kind: what it lives from, what it dies of, and which genes pay off.
    for k in 0..4 {
        let mut eaten = [0.0f32; 8];
        let mut green = 0;
        let own: Vec<_> = cells.iter().zip(&genes).filter(|(c, g)| c.alive == 1 && g.kind == k).collect();
        for (c, g) in &own {
            eaten.iter_mut().zip(groups::remembered(c.food)).for_each(|(a, b)| *a += b);
            green += (g.want[9] > 0.03 || g.skin_light > 0.1) as u32;
        }
        let mut ends = [0u32; crate::tale::FATES];
        w.tale.folks.iter().zip(&w.tree.lines).filter(|(_, l)| l.genes.kind == k).for_each(|(f, _)| ends.iter_mut().zip(f.fates).for_each(|(a, b)| *a += b));
        let all = eaten.iter().sum::<f32>().max(1e-6);
        say(format!("kind {k}: {} cells, {green} of them green, live from {:.2?}, ends {ends:?}, seconds to divide and cost {:.1?}", own.len(), eaten.map(|e| e / all), w.tale.pick.growth(k as usize)));
        for y in w.tale.pick.why(k as usize).iter().take(14) {
            say(format!("    gene {} {:+.0} % (sure {:.0}), end {}", y.gene, y.gain * 100.0, y.sure, y.end));
        }
    }
    let live = || cells.iter().zip(&genes).filter(|(c, _)| c.alive == 1);
    let moulds = live().filter(|(c, g)| g.outside > 0.1 && c.org[2] > 0 && c.org[9] == 0).count();
    let (safe, germs) = live().filter(|(c, _)| c.org[2] == 0).fold((0, 0), |(s, n), (_, g)| (s + (g.arms[2] > 0.3) as u32, n + 1));
    say(format!("{moulds} moulds, and {safe} of {germs} bacteria have an antidote"));
    for l in top.iter().take(12) {
        let sum = diets[l.slot as usize].iter().sum::<f32>().max(1.0);
        say(format!("{} is a {:?} and lives from {:.2?}", l.name(), group(l), diets[l.slot as usize].map(|d| d / sum)));
        let from = if l.parent == crate::tree::NONE { "founder" } else { w.tree.lines[l.parent as usize].name() };
        say(format!("{} x {}, {} of them cysts, from {from}, since minute {:.0}: kind {}, size {:.0}, sun {:.2}, vent {:.2}, bond {:.1?}, want {:.2?}", l.now, l.name(), last.cysts_of(l), l.born / 60.0, l.genes.kind, l.genes.size, l.genes.skin_light, l.genes.skin_vent, l.genes.bond, l.genes.want));
    }
    say(format!("Life survived {minutes} minutes with {} cells, and no matter was made or lost.", last.alive));
    Ok(true)
}

/// Runs one world and scores it. Up to 1 for the share of the time that all groups lived,
/// and above that for large and steady groups.
fn score(s: &Soak, o: &crate::Options, balance: Balance, seed: u32, minutes: u32) -> (f64, String) {
    let mut w = World::new(&s.device, &s.queue, &s.pipes, Recipe { one_cell: false, seed, balance, ..o.recipe() });
    s.wait();
    let mut logs: [Vec<f64>; 3] = Default::default();
    let mut last = [0u32; 4];
    let mut resting = 0;
    for minute in 0..minutes {
        s.steps(&mut w, 1800, o.stride);
        let c = s.count(&mut w);
        last = c.kinds;
        resting = c.resting;
        if last[..3].contains(&0) {
            return (minute as f64 / minutes as f64, format!("lost a group in minute {minute}: {last:?}"));
        }
        if minute >= minutes / 3 {
            for (l, n) in logs.iter_mut().zip(last) {
                l.push((n as f64).ln());
            }
        }
    }
    let mut total = 1.0;
    for (l, goal) in logs.iter().zip([0.25, 0.06, 0.01]) {
        let mean = l.iter().sum::<f64>() / l.len() as f64;
        let swing = (l.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / l.len() as f64).sqrt();
        let low = l.iter().copied().fold(f64::MAX, f64::min).exp() / (o.cells as f64 * goal);
        total += low.min(1.0) + 0.5 * (1.0 - swing).max(0.0);
    }
    (total, format!("ends with {last:?}, {resting} resting"))
}

/// Tries many worlds and keeps the numbers that give the steadiest food chain.
pub fn tune(o: &crate::Options, minutes: f64) -> Result<(), String> {
    let s = Soak::new()?;
    let mut file = o.out.as_ref().map(std::fs::File::create).transpose().map_err(|e| e.to_string())?;
    let mut say = |line: String| {
        println!("{line}");
        if let Some(f) = &mut file {
            let _ = writeln!(f, "{line}");
        }
    };
    let clock = Instant::now();
    let mut dice = Dice(o.seed.wrapping_add(77));
    let mut best = (f64::MIN, o.balance);
    let mut n = 0;
    while clock.elapsed().as_secs_f64() < minutes * 60.0 {
        let mut b = if n % 6 == 5 { o.balance } else { best.1 };
        if n > 0 {
            let far = if n % 6 == 5 { 1.6 } else { 0.7 };
            for v in &mut b {
                if dice.roll() < 0.6 {
                    *v *= ((dice.roll() + dice.roll() - 1.0) * far * 1.2).exp();
                }
            }
        }
        let (mut points, note) = score(&s, o, b, 1 + n % 5, 60);
        // A new favourite must also do well in a second world.
        if points > best.0 && points > 1.0 {
            points = points.min(score(&s, o, b, 100 + n, 60).0);
        }
        if points > best.0 {
            best = (points, b);
        }
        say(format!("{n} {points:.2} (best {:.2}) {:.0}s {} | {note}", best.0, clock.elapsed().as_secs_f64(), b.map(|v| format!("{v:.4}")).join(",")));
        n += 1;
    }
    say(format!("Best {:.2}: {}", best.0, best.1.map(|v| format!("{v:.4}")).join(",")));
    Ok(())
}
