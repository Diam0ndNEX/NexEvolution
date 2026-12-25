//! Finds out on the graphics card which cells in view swallow or divide, and where vents are.
use super::Place;
use crate::world::{bind, storage, uniform, Readback, World, COMMON};
use bytemuck::{Pod, Zeroable};

const MOST: usize = 64;
/// Numbers that are counted, and their size in bytes.
const COUNTS: usize = 16;
const BYTES: u64 = 4 * COUNTS as u64;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Ear {
    center: [f32; 2],
    reach: [f32; 2],
    world: [f32; 2],
    capacity: u32,
    water_w: u32,
    water_h: u32,
    fresh: u32,
    meal: f32,
    pad: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Heard {
    /// From -1 to 1 across and down the picture.
    pub at: [f32; 2],
    /// The radius of the cell.
    pub size: f32,
    /// 1 swallowed something, 2 divided.
    pub what: u32,
}
/// What was going on in view.
#[derive(Default, Debug)]
pub struct Around {
    /// How many events there were. Only the first 64 are listed.
    #[cfg_attr(not(test), allow(dead_code))]
    pub count: u32,
    pub heard: Vec<Heard>,
    /// How much of the picture is filled by vents, and on which side they are, from -1 to 1.
    pub vent: f32,
    pub vent_side: f32,
    /// The radius of everything that swims in view times its effort, where it is, and the usual effort.
    pub swim: f32,
    pub swim_side: f32,
    pub effort: f32,
    /// The part of the sea that fills most of the picture.
    pub place: Place,
}

pub struct Ears {
    settings: wgpu::Buffer,
    count: wgpu::Buffer,
    heard: wgpu::Buffer,
    group: wgpu::BindGroup,
    pipes: [wgpu::ComputePipeline; 2],
    back: Readback,
    /// The age of the world at the last look.
    last: Option<f64>,
}
/// After more world time than this, it is too late to tell what happened to a cell.
const LATE: f64 = 20.0;

impl Ears {
    pub fn new(device: &wgpu::Device, world: &World) -> Self {
        let cs = wgpu::ShaderStages::COMPUTE;
        let entries = [uniform(cs), storage(1, true, cs), storage(2, true, cs), storage(3, false, cs), storage(4, false, cs), storage(5, false, cs)];
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("ears"), entries: &entries });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("ears"), source: wgpu::ShaderSource::Wgsl(format!("{COMMON}\n{}", include_str!("../shaders/ears.wgsl")).into()) });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipes = ["listen", "vents"].map(|entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some(entry), layout: Some(&pl), module: &module, entry_point: Some(entry), compilation_options: Default::default(), cache: None })
        });
        let buf = |label, size: usize, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let st = wgpu::BufferUsages::STORAGE;
        let settings = buf("ears", size_of::<Ear>(), wgpu::BufferUsages::UNIFORM);
        let memory = buf("ears memory", world.capacity() as usize * 8, st);
        let count = buf("ears count", BYTES as usize, st | wgpu::BufferUsages::COPY_SRC);
        let heard = buf("ears heard", MOST * size_of::<Heard>(), st | wgpu::BufferUsages::COPY_SRC);
        let group = bind(device, &layout, &[&settings, &world.cells, &world.ground, &memory, &count, &heard]);
        Self { back: Readback::new(device, BYTES + heard.size()), settings, count, heard, group, pipes, last: None }
    }

    /// Asks what happened in this part of the world since the last look.
    /// `center` is its middle and `reach` half of its size.
    pub fn ask(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, world: &World, center: [f32; 2], reach: [f32; 2]) {
        if self.back.busy() {
            return;
        }
        let age = world.age();
        let passed = self.last.replace(age).map_or(f64::MAX, |l| age - l);
        let [water_w, water_h] = world.water_size();
        let ear = Ear {
            center,
            reach,
            world: world.size,
            capacity: world.capacity(),
            water_w,
            water_h,
            fresh: u32::from(!(0.0..LATE).contains(&passed)),
            // Cells also nibble at scraps, slowly. A swallowed cell comes at once.
            meal: 40.0 + 40.0 * passed.clamp(0.0, LATE) as f32,
            pad: 0,
        };
        queue.write_buffer(&self.settings, 0, bytemuck::bytes_of(&ear));
        let mut enc = device.create_command_encoder(&Default::default());
        enc.clear_buffer(&self.count, 0, None);
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_bind_group(0, &self.group, &[]);
            pass.set_pipeline(&self.pipes[0]);
            pass.dispatch_workgroups(ear.capacity.div_ceil(64), 1, 1);
            pass.set_pipeline(&self.pipes[1]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        enc.copy_buffer_to_buffer(&self.count, 0, &self.back.buf, 0, BYTES);
        enc.copy_buffer_to_buffer(&self.heard, 0, &self.back.buf, BYTES, self.heard.size());
        queue.submit([enc.finish()]);
        self.back.start(0);
    }
    /// The answer, once it has arrived.
    pub fn answer(&mut self) -> Option<Around> {
        let raw = self.back.finish()?;
        let n: [u32; COUNTS] = bytemuck::pod_read_unaligned(&raw[..BYTES as usize]);
        let heard = raw[BYTES as usize..].chunks_exact(size_of::<Heard>()).take(n[0] as usize).map(bytemuck::pod_read_unaligned).collect();
        // From -1 to 1, for a sum and the same sum times the side.
        let side = |all: u32, right: u32| if all > 0 { right as f32 / all as f32 * 2.0 - 1.0 } else { 0.0 };
        let most = (0..7).rev().max_by_key(|i| n[6 + i]).unwrap_or(0);
        Some(Around {
            count: n[0],
            heard,
            vent: n[1] as f32 / 512_000.0,
            vent_side: side(n[1], n[2]),
            swim: n[3] as f32 / 100.0,
            swim_side: side(n[3], n[4]),
            effort: n[3] as f32 / n[5].max(1) as f32,
            place: Place::AREAS[most],
        })
    }
}
