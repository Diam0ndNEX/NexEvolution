//! The world on the graphics card: buffers, simulation passes and drawing.
use bytemuck::{Pod, Zeroable};
use std::sync::mpsc;

pub const FIELD_W: u32 = 2048;
pub const FIELD_H: u32 = 1152;
pub const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SPECIES: usize = 64;
const COMMON: &str = include_str!("common.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    creatures: u32,
    parts: u32,
    grid_w: u32,
    grid_h: u32,
    world: [f32; 2],
    field_w: u32,
    field_h: u32,
    tick: u32,
    field_side: u32,
    block_parts: u32,
    time: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Camera {
    pub center: [f32; 2],
    pub zoom: f32,
    pub alpha: f32,
    pub screen: [f32; 2],
    pub world: [f32; 2],
    pub time: f32,
    pub creatures: u32,
    pub field_w: u32,
    pub field_h: u32,
    pub field_offset: u32,
    pub pad: [u32; 7],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Species {
    count: u32,
    offset: u32,
    radius: f32,
    hue: f32,
    chloro: f32,
    speed: f32,
    a: f32,
    b: f32,
    rest: [[f32; 4]; 16],
}

fn hash(v: u32) -> f32 {
    let s = v.wrapping_mul(747796405).wrapping_add(2891336453);
    let w = ((s >> ((s >> 28) + 4)) ^ s).wrapping_mul(277803737);
    (((w >> 22) ^ w) >> 8) as f32 / 16777216.0
}

/// 64 species whose body sizes average exactly `avg` parts.
fn make_species(avg: u32) -> (Vec<Species>, u32) {
    let mut out = Vec::new();
    let mut offset = 0;
    let spread = (avg - 1).min(16 - avg).min(6) as i32;
    for s in 0..SPECIES as u32 {
        // Pairs of species balance each other, so the average stays exact.
        let d = (hash(s / 2 * 97 + 5) * (spread as f32 + 0.99)) as i32;
        let count = (avg as i32 + if s % 2 == 0 { d } else { -d }) as u32;
        let aspect = 1.0 + 2.2 * hash(s * 31 + 1).powi(2);
        let size = 0.72 + 0.26 * hash(s * 31 + 2);
        let gap = size * 1.45;
        let mut pts: Vec<[f32; 2]> = Vec::new();
        for y in -8i32..=8 {
            for x in -12i32..=12 {
                pts.push([(x as f32 + if y & 1 == 1 { 0.5 } else { 0.0 }) * gap, y as f32 * gap * 0.866]);
            }
        }
        let key = |p: &[f32; 2]| (p[0] / aspect).powi(2) + (p[1] * aspect.sqrt()).powi(2) + p[0] * 1e-4;
        pts.sort_by(|a, b| key(a).total_cmp(&key(b)));
        pts.truncate(count as usize);
        let n = count as f32;
        let c = pts.iter().fold([0.0, 0.0], |c, p| [c[0] + p[0] / n, c[1] + p[1] / n]);
        let reach = pts.iter().map(|p| (p[0] - c[0]).abs()).fold(0.0, f32::max);
        let half = pts.iter().map(|p| (p[1] - c[1]).abs()).fold(0.0, f32::max);
        let mut rest = [[0.0; 4]; 16];
        let mut radius: f32 = 0.0;
        for (i, p) in pts.iter().enumerate() {
            let q = [p[0] - c[0], p[1] - c[1]];
            let r = size * (1.0 - 0.22 * (q[0].abs() / (reach + 0.01)));
            rest[i] = [q[0], q[1], r, 0.0];
            radius = radius.max((q[0] * q[0] + q[1] * q[1]).sqrt() + r);
        }
        let plant = hash(s * 31 + 4) < 0.3;
        out.push(Species {
            count,
            offset,
            radius,
            hue: hash(s * 31 + 3),
            chloro: if plant { 0.6 + 0.4 * hash(s * 31 + 6) } else { 0.0 },
            speed: if plant { 0.35 } else { 0.7 + 0.6 * hash(s * 31 + 5) },
            a: aspect,
            b: ((half + size) / radius).min(1.0),
            rest,
        });
        offset += count;
    }
    (out, offset)
}

#[derive(Default, Clone, Copy)]
pub struct GpuTimes {
    pub sim_ms: f64,
    pub draw_ms: f64,
    pub half_steps: u32,
}

struct TimerSlot {
    buf: wgpu::Buffer,
    half_steps: u32,
    rx: Option<mpsc::Receiver<bool>>,
}

struct Timers {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    slots: Vec<TimerSlot>,
    period: f64,
}

pub struct Pipelines {
    sim_layout: wgpu::BindGroupLayout,
    cull_layout: wgpu::BindGroupLayout,
    draw_layout: wgpu::BindGroupLayout,
    init: Vec<wgpu::ComputePipeline>,
    grid: Vec<(&'static str, wgpu::ComputePipeline)>,
    live: Vec<(&'static str, wgpu::ComputePipeline)>,
    cull: [wgpu::ComputePipeline; 2],
    draw: Vec<wgpu::RenderPipeline>,
}

fn storage(binding: u32, read_only: bool, vis: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}
fn uniform(vis: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: vis,
        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    }
}

impl Pipelines {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let cs = wgpu::ShaderStages::COMPUTE;
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let layout = |label, entries: Vec<wgpu::BindGroupLayoutEntry>| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: &entries })
        };
        let sim_layout = layout("sim", std::iter::once(uniform(cs)).chain((1..=13).map(|i| storage(i, false, cs))).collect());
        let cull_layout = layout("cull", vec![uniform(cs), storage(1, true, cs), storage(2, false, cs), storage(3, false, cs)]);
        let draw_layout = layout("draw", std::iter::once(uniform(vf)).chain((1..=7).map(|i| storage(i, true, vf))).collect());
        let module = |label, src: &str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(format!("{COMMON}\n{src}").into()),
            })
        };
        let pl = |l: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(l)], immediate_size: 0 })
        };
        let sim = module("sim", include_str!("sim.wgsl"));
        let sim_pl = pl(&sim_layout);
        let compute = |m: &wgpu::ShaderModule, l: &wgpu::PipelineLayout, entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(l),
                module: m,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let named = |names: &[&'static str]| names.iter().map(|n| (*n, compute(&sim, &sim_pl, n))).collect::<Vec<_>>();
        let cull_m = module("cull", include_str!("cull.wgsl"));
        let cull_pl = pl(&cull_layout);
        let draw_m = module("draw", include_str!("draw.wgsl"));
        let draw_pl = pl(&draw_layout);
        let render = |name: &str, write_depth: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&draw_pl),
                vertex: wgpu::VertexState {
                    module: &draw_m,
                    entry_point: Some(&format!("{name}_vs")),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(write_depth),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &draw_m,
                    entry_point: Some(&format!("{name}_fs")),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            init: vec![compute(&sim, &sim_pl, "init_creatures"), compute(&sim, &sim_pl, "init_field")],
            grid: named(&["grid_count", "sum1", "sum2", "scan2", "scan1", "scan0", "scatter", "collide", "water"]),
            live: named(&["think", "organelles", "move_bodies"]),
            cull: [compute(&cull_m, &cull_pl, "reset"), compute(&cull_m, &cull_pl, "cull")],
            draw: vec![render("part", true), render("rim", true), render("tail", true), render("far", true), render("water", false)],
            sim_layout,
            cull_layout,
            draw_layout,
        }
    }
}

pub struct World {
    params: Params,
    params_buf: wgpu::Buffer,
    camera_buf: wgpu::Buffer,
    args: wgpu::Buffer,
    sim_bg: wgpu::BindGroup,
    cull_bg: wgpu::BindGroup,
    draw_bg: wgpu::BindGroup,
    timers: Option<Timers>,
    pub creatures: u32,
    pub parts: u32,
    pub size: [f32; 2],
    pub bytes: u64,
    second_half: bool,
    pub steps: u64,
    #[cfg_attr(not(test), allow(dead_code))]
    pub buffers: Vec<wgpu::Buffer>,
}

impl World {
    /// Largest single buffer this world needs, to check against the card's limit.
    pub fn largest_buffer(creatures: u32, avg_parts: u32) -> u64 {
        (creatures as u64 * 128 * 8).max(creatures as u64 * avg_parts as u64 * 64)
    }

    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, p: &Pipelines, creatures: u32, avg_parts: u32) -> Self {
        let creatures = creatures.div_ceil(64) * 64;
        let (species, block_parts) = make_species(avg_parts);
        let parts = creatures / 64 * block_parts;
        // 8 square units of water per body part keeps every world equally crowded.
        let area = parts as f32 * 8.0;
        let grid_w = ((area * 16.0 / 9.0).sqrt() / 2.0).ceil() as u32;
        let grid_h = ((area * 9.0 / 16.0).sqrt() / 2.0).ceil() as u32;
        let size = [grid_w as f32 * 2.0, grid_h as f32 * 2.0];
        let cells = (grid_w * grid_h) as u64;
        let l1 = cells.div_ceil(256);
        let l2 = l1.div_ceil(256);
        let (n, m, f) = (creatures as u64, parts as u64, (FIELD_W * FIELD_H) as u64);
        let mut bytes = 0;
        let mut buf = |label: &str, size: u64, usage: wgpu::BufferUsages| {
            bytes += size;
            device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false })
        };
        let st = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC;
        let un = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let params_buf = buf("params", size_of::<Params>() as u64, un);
        let camera_buf = buf("camera", size_of::<Camera>() as u64, un);
        let sim: Vec<wgpu::Buffer> = [
            ("positions", m * 16),
            ("part info", m * 16),
            ("contacts", m * 16),
            ("grid counts", cells * 4),
            ("grid starts", (cells + 1 + l1 + l2) * 4),
            ("sorted parts", m * 16),
            ("creatures", n * 64),
            ("neurons", n * 32 * 4),
            ("synapses", n * 128 * 8),
            ("organelles", m * 64),
            ("water", f * 16 * 2),
            ("eaten", f * 4),
        ]
        .into_iter()
        .map(|(l, s)| buf(l, s, st))
        .collect();
        let species_buf = buf("species", (SPECIES * size_of::<Species>()) as u64, st | wgpu::BufferUsages::COPY_DST);
        let list = buf("visible", (n + m) * 4, st);
        let args = buf("draw args", 48, st | wgpu::BufferUsages::INDIRECT);
        queue.write_buffer(&species_buf, 0, bytemuck::cast_slice(&species));

        let bind = |layout: &wgpu::BindGroupLayout, bufs: &[&wgpu::Buffer]| {
            let entries: Vec<_> = bufs
                .iter()
                .enumerate()
                .map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &entries })
        };
        let mut all: Vec<&wgpu::Buffer> = vec![&params_buf];
        all.extend(sim.iter());
        all.push(&species_buf);
        let sim_bg = bind(&p.sim_layout, &all);
        let cull_bg = bind(&p.cull_layout, &[&camera_buf, &sim[6], &list, &args]);
        let draw_bg = bind(&p.draw_layout, &[&camera_buf, &sim[6], &list, &sim[0], &sim[1], &sim[9], &sim[10], &species_buf]);

        let timers = device.features().contains(wgpu::Features::TIMESTAMP_QUERY).then(|| Timers {
            set: device.create_query_set(&wgpu::QuerySetDescriptor { label: None, ty: wgpu::QueryType::Timestamp, count: 6 }),
            resolve: device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 256,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            slots: (0..4)
                .map(|_| TimerSlot {
                    buf: device.create_buffer(&wgpu::BufferDescriptor {
                        label: None,
                        size: 48,
                        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }),
                    half_steps: 0,
                    rx: None,
                })
                .collect(),
            period: queue.get_timestamp_period() as f64,
        });

        let params = Params {
            creatures,
            parts,
            grid_w,
            grid_h,
            world: size,
            field_w: FIELD_W,
            field_h: FIELD_H,
            tick: 0,
            field_side: 0,
            block_parts,
            time: 0.0,
        };
        queue.write_buffer(&params_buf, 0, bytemuck::bytes_of(&params));
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_bind_group(0, &sim_bg, &[]);
            pass.set_pipeline(&p.init[0]);
            pass.dispatch_workgroups(creatures.div_ceil(64), 1, 1);
            pass.set_pipeline(&p.init[1]);
            pass.dispatch_workgroups((FIELD_W * FIELD_H).div_ceil(256), 1, 1);
        }
        queue.submit([enc.finish()]);
        Self {
            params,
            params_buf,
            camera_buf,
            args,
            sim_bg,
            cull_bg,
            draw_bg,
            timers,
            creatures,
            parts,
            size,
            bytes,
            second_half: false,
            steps: 0,
            buffers: sim,
        }
    }

    /// Runs half a simulation step. Two halves make one step of 1/30 second, so
    /// the work is spread evenly over frames. Returns true when a step is done.
    pub fn half_step(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &Pipelines, nth: u32) -> bool {
        // Each half step is its own submission, because its parameters differ. `nth` in
        // this frame (0 or 1) picks its pair of time marks.
        queue.write_buffer(&self.params_buf, 0, bytemuck::bytes_of(&self.params));
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let ts = self.timers.as_ref().map(|t| wgpu::ComputePassTimestampWrites {
                query_set: &t.set,
                beginning_of_pass_write_index: Some(2 + nth * 2),
                end_of_pass_write_index: Some(3 + nth * 2),
            });
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("simulate"), timestamp_writes: ts });
            pass.set_bind_group(0, &self.sim_bg, &[]);
            let cells = self.params.grid_w * self.params.grid_h;
            let l1 = cells.div_ceil(256);
            let l2 = l1.div_ceil(256);
            for (name, pipe) in if self.second_half { &p.live } else { &p.grid } {
                let groups = match *name {
                    "sum1" | "scan0" => l1.div_ceil(64),
                    "sum2" | "scan1" => l2.div_ceil(64),
                    "scan2" => 1,
                    "water" => (FIELD_W * FIELD_H).div_ceil(256),
                    "think" | "move_bodies" => self.creatures.div_ceil(64),
                    _ => self.parts.div_ceil(256),
                };
                pass.set_pipeline(pipe);
                pass.dispatch_workgroups(groups, 1, 1);
            }
        }
        queue.submit([enc.finish()]);
        if self.second_half {
            self.steps += 1;
            self.params.tick += 1;
            self.params.time += 1.0 / 30.0;
        } else {
            self.params.field_side ^= 1;
        }
        self.second_half = !self.second_half;
        !self.second_half
    }

    pub fn draw(
        &mut self,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        p: &Pipelines,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        mut cam: Camera,
    ) {
        cam.world = self.size;
        cam.creatures = self.creatures;
        cam.field_w = FIELD_W;
        cam.field_h = FIELD_H;
        cam.field_offset = self.params.field_side * FIELD_W * FIELD_H;
        queue.write_buffer(&self.camera_buf, 0, bytemuck::bytes_of(&cam));
        {
            let ts = self.timers.as_ref().map(|t| wgpu::ComputePassTimestampWrites {
                query_set: &t.set,
                beginning_of_pass_write_index: Some(0),
                end_of_pass_write_index: None,
            });
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("cull"), timestamp_writes: ts });
            pass.set_bind_group(0, &self.cull_bg, &[]);
            pass.set_pipeline(&p.cull[0]);
            pass.dispatch_workgroups(1, 1, 1);
            pass.set_pipeline(&p.cull[1]);
            pass.dispatch_workgroups(self.creatures.div_ceil(64), 1, 1);
        }
        let ts = self.timers.as_ref().map(|t| wgpu::RenderPassTimestampWrites {
            query_set: &t.set,
            beginning_of_pass_write_index: None,
            end_of_pass_write_index: Some(1),
        });
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("draw"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            timestamp_writes: ts,
            ..Default::default()
        });
        pass.set_bind_group(0, &self.draw_bg, &[]);
        for (pipe, offset) in [(0, 32), (1, 32), (2, 16), (3, 0)] {
            pass.set_pipeline(&p.draw[pipe]);
            pass.draw_indirect(&self.args, offset);
        }
        pass.set_pipeline(&p.draw[4]);
        pass.draw(0..3, 0..1);
    }

    /// Queues this frame's timings to be read back, if a slot is free.
    pub fn end_frame(&mut self, enc: &mut wgpu::CommandEncoder, half_steps: u32) -> Option<usize> {
        let t = self.timers.as_mut()?;
        let i = t.slots.iter().position(|s| s.rx.is_none())?;
        enc.resolve_query_set(&t.set, 0..2 + half_steps * 2, &t.resolve, 0);
        enc.copy_buffer_to_buffer(&t.resolve, 0, &t.slots[i].buf, 0, 48);
        t.slots[i].half_steps = half_steps;
        Some(i)
    }

    pub fn after_submit(&mut self, slot: Option<usize>) {
        if let (Some(t), Some(i)) = (self.timers.as_mut(), slot) {
            let (tx, rx) = mpsc::channel();
            t.slots[i].buf.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                let _ = tx.send(r.is_ok());
            });
            t.slots[i].rx = Some(rx);
        }
    }

    pub fn collect_times(&mut self) -> Vec<GpuTimes> {
        let mut out = Vec::new();
        let Some(t) = self.timers.as_mut() else { return out };
        for s in &mut t.slots {
            let Some(ok) = s.rx.as_ref().and_then(|rx| rx.try_recv().ok()) else { continue };
            if ok {
                {
                    let view = s.buf.slice(..).get_mapped_range().expect("mapped timer buffer");
                    let v: Vec<u64> = bytemuck::pod_collect_to_vec(&view[..]);
                    let ms = |a: u64, b: u64| b.saturating_sub(a) as f64 * t.period / 1e6;
                    let n = s.half_steps as usize;
                    out.push(GpuTimes {
                        draw_ms: ms(v[0], v[1]),
                        sim_ms: (1..=n).map(|k| ms(v[k * 2], v[k * 2 + 1])).sum(),
                        half_steps: s.half_steps,
                    });
                }
                s.buf.unmap();
            }
            s.rx = None;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read<T: Pod>(device: &wgpu::Device, queue: &wgpu::Queue, b: &wgpu::Buffer) -> Vec<T> {
        let copy = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: b.size(),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(b, 0, &copy, 0, b.size());
        queue.submit([enc.finish()]);
        copy.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let view = copy.slice(..).get_mapped_range().unwrap();
        bytemuck::pod_collect_to_vec(&view[..])
    }

    /// Runs a world and checks the grid, the bodies, the brains and the cell chemistry.
    fn check(creatures: u32, avg: u32, steps: u32) {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        })).unwrap();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .unwrap();
        let pipes = Pipelines::new(&device, wgpu::TextureFormat::Bgra8Unorm);
        let mut w = World::new(&device, &queue, &pipes, creatures, avg);
        assert_eq!(w.parts, w.creatures * avg, "average body size");
        let first: Vec<[f32; 4]> = read(&device, &queue, &w.buffers[0]);
        let synapses: Vec<[u32; 2]> = read(&device, &queue, &w.buffers[8]);
        for _ in 0..steps {
            w.half_step(&device, &queue, &pipes, 0);
            w.half_step(&device, &queue, &pipes, 0);
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        }
        w.half_step(&device, &queue, &pipes, 0);

        // The sorted list holds every part exactly once, in the cell the grid says.
        let pos: Vec<[f32; 4]> = read(&device, &queue, &w.buffers[0]);
        let counts: Vec<u32> = read(&device, &queue, &w.buffers[3]);
        assert!(counts.iter().all(|c| *c == 0), "grid counters return to zero");
        let starts: Vec<u32> = read(&device, &queue, &w.buffers[4]);
        let sorted: Vec<[f32; 4]> = read(&device, &queue, &w.buffers[5]);
        let cells = (w.params.grid_w * w.params.grid_h) as usize;
        assert_eq!(starts[cells], w.parts);
        let mut seen = vec![false; w.parts as usize];
        for c in 0..cells {
            for s in &sorted[starts[c] as usize..starts[c + 1] as usize] {
                let id = s[3].to_bits() as usize;
                assert!(!std::mem::replace(&mut seen[id], true), "part listed twice");
                assert_eq!([s[0], s[1]], [pos[id][0], pos[id][1]]);
                let at = (s[1] / 2.0) as usize * w.params.grid_w as usize + (s[0] / 2.0) as usize;
                assert_eq!(at, c, "part sorted into the wrong cell");
            }
        }
        assert!(seen.iter().all(|s| *s), "every part is sorted");

        // Contacts match a slow, simple search on the processor.
        let info: Vec<[f32; 4]> = read(&device, &queue, &w.buffers[1]);
        let push: Vec<[f32; 4]> = read(&device, &queue, &w.buffers[2]);
        let r = |i: usize| (info[i][2] * 1023.0).floor() / 1023.0;
        for i in (0..w.parts as usize).step_by((w.parts as usize / 200).max(1)) {
            let mut touch = 0.0;
            for j in 0..w.parts as usize {
                if info[i][3].to_bits() != info[j][3].to_bits() {
                    let d = ((pos[i][0] - pos[j][0]).powi(2) + (pos[i][1] - pos[j][1]).powi(2)).sqrt();
                    touch += (r(i) + r(j) - d).max(0.0);
                }
            }
            assert!((touch - push[i][2]).abs() < 0.01 + touch * 0.01, "part {i}: {touch} vs {}", push[i][2]);
        }

        // Bodies stay whole, inside the world, and actually move.
        let mut moved = 0;
        for (a, b) in first.iter().zip(&pos) {
            assert!(b.iter().all(|v| v.is_finite()));
            assert!(b[0] >= 0.0 && b[0] <= w.size[0] && b[1] >= 0.0 && b[1] <= w.size[1]);
            moved += ((a[0] - b[0]).hypot(a[1] - b[1]) > 0.005 * steps as f32) as u32;
        }
        assert!(moved > w.parts / 2, "only {moved} parts moved");
        let bodies: Vec<[f32; 16]> = read(&device, &queue, &w.buffers[6]);
        let mut torn = 0;
        for b in &bodies {
            let (start, n) = (b[0].to_bits() as usize, b[1].to_bits() as usize);
            torn += pos[start..start + n].iter().any(|p| (p[0] - b[4]).hypot(p[1] - b[5]) > b[9] * 1.6 + 1.0) as usize;
        }
        assert!(torn * 100 < bodies.len(), "{torn} of {} bodies torn", bodies.len());

        let neurons: Vec<f32> = read(&device, &queue, &w.buffers[7]);
        assert!(neurons.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        let after: Vec<[u32; 2]> = read(&device, &queue, &w.buffers[8]);
        assert!(synapses.iter().zip(&after).all(|(a, b)| a[0] == b[0]), "inherited wiring never changes");
        let learned = synapses.iter().zip(&after).filter(|(a, b)| a[1] != b[1]).count();
        assert!(learned > after.len() / 2, "synapses learn");
        let chem: Vec<f32> = read(&device, &queue, &w.buffers[9]);
        assert!(chem.iter().all(|v| v.is_finite() && *v >= 0.0 && *v <= 2.0));
        println!("{creatures} creatures: moved {moved}/{}, torn {torn}, learned {learned}/{}", w.parts, after.len());
    }

    #[test]
    fn small_world_is_correct() {
        check(2048, 10, 90);
    }
    #[test]
    fn small_cells_world_is_correct() {
        check(4096, 4, 60);
    }
    /// The most creatures a 128 MB buffer limit allows, which is what software drawing has.
    #[test]
    fn large_world_is_correct() {
        check(131_072, 10, 6);
    }
    #[test]
    #[ignore = "needs a real graphics card"]
    fn largest_world_is_correct() {
        check(400_000, 10, 30);
    }
}
