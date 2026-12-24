//! Runs a world without a window, to check that life lasts and that no matter is made or lost.
use crate::world::{best_adapter, open_device, LifePipelines, Stats, World};
use crate::species::Start;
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
    pub fn steps(&self, w: &mut World, n: u32) {
        for i in 0..n {
            w.half_step(&self.device, &self.queue, &self.pipes);
            w.half_step(&self.device, &self.queue, &self.pipes);
            if i % 8 == 7 {
                self.wait();
            }
        }
        self.wait();
    }
    pub fn count(&self, w: &mut World) -> Stats {
        assert!(w.ask_stats(&self.device, &self.queue, &self.pipes, None));
        self.wait();
        w.stats().expect("stats")
    }
}

/// Returns false if life died out or matter changed.
pub fn run(cells: u32, minutes: f64, one_cell: bool, plan: Start, seed: u32, out: Option<&std::path::Path>) -> Result<bool, String> {
    let mut file = out.map(std::fs::File::create).transpose().map_err(|e| e.to_string())?;
    let mut say = |line: String| {
        println!("{line}");
        if let Some(f) = &mut file {
            let _ = writeln!(f, "{line}");
        }
    };
    let s = Soak::new()?;
    let mut w = World::new(&s.device, &s.queue, &s.pipes, cells, one_cell, plan, seed);
    s.wait();
    let start = s.count(&mut w);
    say(format!("{}, room for {} cells, {:.0} MB, seed {seed}", s.card, w.capacity(), w.bytes as f64 / 1e6));
    say("minute,alive,plants,grazers,hunters,simple,resting,species,born,starved,eaten,old,oxygen%,free_n%,matter,speed".into());
    let clock = Instant::now();
    let every = if minutes > 12.0 { 60.0 } else { 15.0 };
    let mut last = start.clone();
    while w.age() < minutes * 60.0 {
        s.steps(&mut w, (every * 30.0) as u32);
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
