//! Asks the graphics card how all species are, and which cells are worth a visit. See census.wgsl.
use crate::{
    species::TABLE,
    tale::{Measure, TRAITS},
    world::{storage, uniform, Readback, World, COMMON},
};
use bytemuck::{Pod, Zeroable};

const PHASES: u32 = 4;
const EACH: usize = 20;
const RANGE: usize = 9;
const FOOD: usize = 12;
const PICKS: usize = 12;
const FOUND: usize = TABLE * EACH + PICKS;
const MAP: usize = FOUND + PICKS * 8;
pub const MAP_SIZE: [usize; 2] = [96, 36];
const WORDS: usize = MAP + MAP_SIZE[0] * MAP_SIZE[1];

/// Cells that stand out, in the order of census.wgsl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)]
pub enum Pick {
    Largest,
    Fastest,
    Oldest,
    Deadliest,
    Generation,
    Dividing,
    Hunting,
    Fleeing,
    Rare,
    Wish,
    Resting,
    Armored,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Ask {
    capacity: u32,
    phase: u32,
    wish: u32,
    rare: u32,
    world: [f32; 2],
    luck: u32,
    pad: u32,
}

/// One of the picked cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub slot: u32,
    pub seed: u32,
    /// The slot of its species.
    pub species: u32,
    pub pos: [f32; 2],
    pub radius: f32,
    pub score: u32,
}

/// Everything from one look at the world.
pub struct Look {
    pub age: f64,
    pub all: Vec<Option<Measure>>,
    pub picks: [Option<Found>; PICKS],
    /// Which species the map shows, and how many of its cells are in each field.
    pub wish: u32,
    pub map: Vec<u32>,
}
impl Look {
    pub fn pick(&self, p: Pick) -> Option<&Found> {
        self.picks[p as usize].as_ref()
    }
}

pub struct CensusPipelines {
    layout: wgpu::BindGroupLayout,
    clear: wgpu::ComputePipeline,
    look: wgpu::ComputePipeline,
    find: wgpu::ComputePipeline,
}
impl CensusPipelines {
    pub fn new(device: &wgpu::Device) -> Self {
        let cs = wgpu::ShaderStages::COMPUTE;
        let entries = [uniform(cs), storage(1, true, cs), storage(2, true, cs), storage(3, true, cs), storage(4, false, cs)];
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("census"), entries: &entries });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("census"), source: wgpu::ShaderSource::Wgsl(format!("{COMMON}\n{}", include_str!("shaders/census.wgsl")).into()) });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipe = |entry| device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some(entry), layout: Some(&pl), module: &module, entry_point: Some(entry), compilation_options: Default::default(), cache: None });
        Self { clear: pipe("clear"), look: pipe("look"), find: pipe("find"), layout }
    }
}

pub struct Census {
    ask: [wgpu::Buffer; PHASES as usize],
    groups: [wgpu::BindGroup; PHASES as usize],
    out: wgpu::Buffer,
    back: Readback,
    /// Which quarter of the cells comes next, while a look is under way.
    phase: u32,
    age: f64,
    pub wish: u32,
    pub rare: u32,
    asked: u32,
    looks: u32,
}
impl Census {
    pub fn new(device: &wgpu::Device, p: &CensusPipelines, w: &World) -> Self {
        let buf = |size: u64, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some("census"), size, usage, mapped_at_creation: false });
        let ask = [0; PHASES as usize].map(|_| buf(size_of::<Ask>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST));
        let out = buf(WORDS as u64 * 4, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        let groups = std::array::from_fn(|n| crate::world::bind(device, &p.layout, &[&ask[n], &w.cells, &w.species, &w.signals, &out]));
        Self { ask, groups, back: Readback::new(device, WORDS as u64 * 4), out, phase: 0, age: 0.0, wish: u32::MAX, rare: u32::MAX, asked: u32::MAX, looks: 0 }
    }
    pub fn busy(&self) -> bool {
        self.phase > 0 || self.back.busy()
    }
    /// Looks at the next quarter of the cells. After the last one the answer is on its way.
    pub fn step(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &CensusPipelines, w: &World) {
        if self.back.busy() {
            return;
        }
        let n = self.phase as usize;
        if n == 0 {
            self.age = w.age();
            self.asked = self.wish;
            self.looks += 1;
        }
        let ask = Ask { capacity: w.capacity(), phase: self.phase, wish: self.asked, rare: self.rare, world: w.size, luck: self.looks.wrapping_mul(2654435761), pad: 0 };
        queue.write_buffer(&self.ask[n], 0, bytemuck::bytes_of(&ask));
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_bind_group(0, &self.groups[n], &[]);
            if n == 0 {
                pass.set_pipeline(&p.clear);
                pass.dispatch_workgroups((WORDS as u32).div_ceil(256), 1, 1);
            }
            pass.set_pipeline(&p.look);
            pass.dispatch_workgroups(w.capacity().div_ceil(64 * PHASES), 1, 1);
            if self.phase == PHASES - 1 {
                pass.set_pipeline(&p.find);
                pass.dispatch_workgroups(1, 1, 1);
            }
        }
        let last = self.phase == PHASES - 1;
        if last {
            enc.copy_buffer_to_buffer(&self.out, 0, &self.back.buf, 0, WORDS as u64 * 4);
        }
        queue.submit([enc.finish()]);
        if last {
            self.back.start(0);
        }
        self.phase = (self.phase + 1) % PHASES;
    }
    pub fn finish(&mut self) -> Option<Look> {
        let v: Vec<u32> = bytemuck::pod_collect_to_vec(&self.back.finish()?);
        let all = v[..TABLE * EACH]
            .chunks_exact(EACH)
            .map(|c| {
                let n = c[0];
                // What one unit of each sum stands for.
                const UNIT: [f32; TRAITS] = [1.0, 0.01, 0.001, 0.001, 0.0001, 0.0001, 0.001, 1.0];
                let food: f32 = c[FOOD..].iter().map(|v| *v as f32).sum::<f32>().max(1.0);
                (n > 0).then(|| Measure { count: n, traits: std::array::from_fn(|k| c[k + 1] as f32 / n as f32 * UNIT[k]), range: [c[RANGE], c[RANGE + 1], c[RANGE + 2]], diet: std::array::from_fn(|k| c[FOOD + k] as f32 / food) })
            })
            .collect();
        let picks = std::array::from_fn(|n| {
            let c = &v[FOUND + n * 8..][..8];
            (c[7] == 1).then(|| Found { slot: c[0], seed: c[1], species: c[2], pos: [f32::from_bits(c[3]), f32::from_bits(c[4])], radius: f32::from_bits(c[5]), score: c[6] })
        });
        Some(Look { age: self.age, all, picks, wish: self.asked, map: v[MAP..].to_vec() })
    }
}
