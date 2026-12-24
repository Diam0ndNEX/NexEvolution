//! Runs a world without a window, to check that life lasts and that no matter is made or lost.
use crate::world::{best_adapter, open_device, Balance, LifePipelines, Stats, World};
use crate::map::MapPlan;
use crate::species::{Dice, Start};
use std::{io::Write, time::Instant};

pub struct Soak {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub pipes: LifePipelines,
    pub card: String,
}
impl Soak {
    pub fn new() -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(best_adapter(&instance, wgpu::Backends::all(), None)).ok_or("No graphics card found.")?;
        let (device, queue) = pollster::block_on(open_device(&adapter))?;
        Ok(Self { pipes: LifePipelines::new(&device), device, queue, card: adapter.get_info().name })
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
    pub fn count(&self, w: &mut World) -> Stats {
        assert!(w.ask_stats(&self.device, &self.queue, &self.pipes, None));
        self.wait();
        w.stats().expect("stats")
    }
}

/// Returns false if life died out or matter changed.
pub fn run(cells: u32, minutes: f64, one_cell: bool, plan: Start, seed: u32, stride: u32, balance: Balance, out: Option<&std::path::Path>) -> Result<bool, String> {
    let mut file = out.map(std::fs::File::create).transpose().map_err(|e| e.to_string())?;
    let mut say = |line: String| {
        println!("{line}");
        if let Some(f) = &mut file {
            let _ = writeln!(f, "{line}");
        }
    };
    let s = Soak::new()?;
    let mut w = World::new(&s.device, &s.queue, &s.pipes, cells, one_cell, plan, &MapPlan::default(), seed, balance);
    s.wait();
    let start = s.count(&mut w);
    say(format!("{}, room for {} cells, {:.0} MB, seed {seed}", s.card, w.capacity(), w.bytes as f64 / 1e6));
    say("minute,alive,plants,grazers,hunters,simple,resting,species,born,starved,eaten,old,oxygen%,free_n%,matter,speed".into());
    let clock = Instant::now();
    let every = if minutes > 12.0 { 60.0 } else { 15.0 };
    let mut last = start.clone();
    while w.age() < minutes * 60.0 {
        s.steps(&mut w, (every * 30.0) as u32, stride);
        last = s.count(&mut w);
        let mut kinds = [0; 4];
        for (n, f) in last.species.iter().zip(&w.founders) {
            kinds[f.genes.kind as usize] += n;
        }
        let same = last.matter() == start.matter();
        say(format!(
            "{:.2},{},{},{},{},{},{},{},{},{},{},{},{:.0},{:.0},{},{:.1}x",
            w.age() / 60.0,
            last.alive,
            kinds[0],
            kinds[1],
            kinds[2],
            kinds[3],
            last.resting,
            last.species.iter().filter(|n| **n > 0).count(),
            last.born,
            last.starved,
            last.eaten,
            last.old,
            last.oxygen as f64 / last.gases as f64 * 100.0,
            last.free_nitrogen as f64 / last.nitrogen as f64 * 100.0,
            if same { "exact" } else { "CHANGED" },
            w.age() / clock.elapsed().as_secs_f64(),
        ));
        if !same {
            say(format!("{:?} -> {:?}", start.matter(), last.matter()));
            return Ok(false);
        }
        if last.alive == 0 {
            say("Life died out.".into());
            return Ok(false);
        }
    }
    let groups = |s: &Stats| {
        let mut k = [0u32; 4];
        for (n, f) in s.species.iter().zip(&w.founders) {
            k[f.genes.kind as usize] += n;
        }
        k.map(|n| n > 0)
    };
    if groups(&last) != groups(&start) {
        say("A whole group of life died out.".into());
        return Ok(false);
    }
    say(format!("Life survived {minutes} minutes with {} cells, and no matter was made or lost.", last.alive));
    Ok(true)
}

/// Runs one world and scores it. Up to 1 for the share of the time that all groups lived,
/// and above that for large and steady groups.
fn score(s: &Soak, o: &crate::Options, balance: Balance, seed: u32, minutes: u32) -> (f64, String) {
    let mut w = World::new(&s.device, &s.queue, &s.pipes, o.cells, false, o.plan, &MapPlan::default(), seed, balance);
    s.wait();
    let mut logs: [Vec<f64>; 3] = Default::default();
    let mut last = [0u32; 4];
    let mut resting = 0;
    for minute in 0..minutes {
        s.steps(&mut w, 1800, o.stride);
        let c = s.count(&mut w);
        last = [0; 4];
        for (n, f) in c.species.iter().zip(&w.founders) {
            last[f.genes.kind as usize] += n;
        }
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
