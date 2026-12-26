//! Asks the graphics card how all species are, and which cells are worth a visit. See census.wgsl.
use crate::{
    tale::{Measure, TRAITS},
    world::{storage, uniform, Readback, World, COMMON},
};
use bytemuck::{Pod, Zeroable};

const PHASES: u32 = 4;
const EACH: usize = 20;
const RANGE: usize = 9;
const FOOD: usize = 12;
const PICKS: usize = 12;
const FOUND: usize = PICKS;
const MAP: usize = FOUND + PICKS * 8;
pub const MAP_SIZE: [usize; 2] = [96, 36];
const HERE: usize = MAP + MAP_SIZE[0] * MAP_SIZE[1];
/// Into how many parts the sea is divided for the atlas, across and down.
pub const PARTS_OF_SEA: [usize; 2] = [64, 16];
const HERE_N: usize = 12;
/// Where the rows of the species begin.
const ROWS: usize = HERE + PARTS_OF_SEA[0] * PARTS_OF_SEA[1] * HERE_N;

/// Who lives in a part of the sea, and how its water is. These are sums, so that parts can be put together.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Here {
    pub kinds: [u32; 4],
    /// Thousandths of a full store.
    pub energy: u32,
    pub size: u32,
    /// How many patches of water were tasted, and the sums of what is in them.
    pub patches: u32,
    pub heat: u32,
    pub oxygen: u32,
    pub co2: u32,
    pub ammonium: u32,
    pub sulfide: u32,
}
impl Here {
    pub fn add(&mut self, o: &Here) {
        (0..4).for_each(|k| self.kinds[k] += o.kinds[k]);
        self.energy += o.energy;
        self.size += o.size;
        self.patches += o.patches;
        self.heat += o.heat;
        self.oxygen += o.oxygen;
        self.co2 += o.co2;
        self.ammonium += o.ammonium;
        self.sulfide += o.sulfide;
    }
    pub fn cells(&self) -> u32 {
        self.kinds.iter().sum()
    }
}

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
    code: u32,
    water: [u32; 2],
    pad: [u32; 2],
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
    /// Row by row, see `PARTS_OF_SEA`.
    pub parts: Vec<Here>,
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
    taste: wgpu::ComputePipeline,
}
impl CensusPipelines {
    pub fn new(device: &wgpu::Device) -> Self {
        let cs = wgpu::ShaderStages::COMPUTE;
        let entries = [uniform(cs), storage(1, true, cs), storage(2, true, cs), storage(3, true, cs), storage(4, false, cs), storage(5, true, cs), storage(6, true, cs)];
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("census"), entries: &entries });
        let module = crate::world::shader(device, "census", format!("{COMMON}\n{}", include_str!("shaders/census.wgsl")));
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipe = |entry| device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some(entry), layout: Some(&pl), module: &module, entry_point: Some(entry), compilation_options: Default::default(), cache: None });
        Self { clear: pipe("clear"), look: pipe("look"), find: pipe("find"), taste: pipe("taste"), layout }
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
    /// How many species have a row in this look.
    high: usize,
}
impl Census {
    pub fn new(device: &wgpu::Device, p: &CensusPipelines, w: &World) -> Self {
        let buf = |size: u64, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some("census"), size, usage, mapped_at_creation: false });
        let ask = [0; PHASES as usize].map(|_| buf(size_of::<Ask>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST));
        let words = (ROWS + w.room_for_kinds() * EACH) as u64;
        let out = buf(words * 4, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        let groups = std::array::from_fn(|n| crate::world::bind(device, &p.layout, &[&ask[n], &w.cells, &w.species, &w.signals, &out, &w.water, &w.ground]));
        Self { ask, groups, back: Readback::new(device, words * 4), out, phase: 0, age: 0.0, wish: u32::MAX, rare: u32::MAX, asked: u32::MAX, looks: 0, high: 0 }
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
            self.high = w.tree.high() as usize;
        }
        let words = (ROWS + self.high * EACH) as u64;
        let ask = Ask { capacity: w.capacity(), phase: self.phase, wish: self.asked, rare: self.rare, world: w.size, luck: self.looks.wrapping_mul(2654435761), code: w.water_code(), water: w.water_size(), pad: [0; 2] };
        queue.write_buffer(&self.ask[n], 0, bytemuck::bytes_of(&ask));
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_bind_group(0, &self.groups[n], &[]);
            if n == 0 {
                pass.set_pipeline(&p.clear);
                pass.dispatch_workgroups((words as u32).div_ceil(256), 1, 1);
            }
            pass.set_pipeline(&p.look);
            pass.dispatch_workgroups(w.capacity().div_ceil(64 * PHASES), 1, 1);
            if self.phase == PHASES - 1 {
                pass.set_pipeline(&p.find);
                pass.dispatch_workgroups(1, 1, 1);
                pass.set_pipeline(&p.taste);
                pass.dispatch_workgroups(w.water_size()[0].div_ceil(64), w.water_size()[1].div_ceil(64), 1);
            }
        }
        let last = self.phase == PHASES - 1;
        if last {
            enc.copy_buffer_to_buffer(&self.out, 0, &self.back.buf, 0, words * 4);
        }
        queue.submit([enc.finish()]);
        if last {
            self.back.start_part(0, words * 4);
        }
        self.phase = (self.phase + 1) % PHASES;
    }
    pub fn finish(&mut self) -> Option<Look> {
        let v: Vec<u32> = bytemuck::pod_collect_to_vec(&self.back.finish()?);
        let all = v[ROWS..]
            .chunks_exact(EACH)
            .map(|c| {
                let n = c[0];
                // What one unit of each sum stands for.
                const UNIT: [f32; TRAITS] = [1.0, 0.01, 0.001, 0.001, 0.0001, 0.0001, 0.001, 1.0];
                (n > 0).then(|| Measure { count: n, traits: std::array::from_fn(|k| c[k + 1] as f32 / n as f32 * UNIT[k]), range: [c[RANGE], c[RANGE + 1], c[RANGE + 2]], diet: crate::groups::shares(std::array::from_fn(|k| c[FOOD + k]), n) })
            })
            .collect();
        let picks = std::array::from_fn(|n| {
            let c = &v[FOUND + n * 8..][..8];
            (c[7] == 1).then(|| Found { slot: c[0], seed: c[1], species: c[2], pos: [f32::from_bits(c[3]), f32::from_bits(c[4])], radius: f32::from_bits(c[5]), score: c[6] })
        });
        let parts = v[HERE..ROWS].chunks_exact(HERE_N).map(|c| Here { kinds: [c[0], c[1], c[2], c[3]], energy: c[4], size: c[5], patches: c[6], heat: c[7], oxygen: c[8], co2: c[9], ammonium: c[10], sulfide: c[11] }).collect();
        Some(Look { age: self.age, all, picks, wish: self.asked, map: v[MAP..HERE].to_vec(), parts })
    }
}
