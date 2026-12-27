//! Drawing the world, and the glow around everything bright.
use crate::motion::Meter;
use crate::world::{bind, storage, uniform, Readback, World, COMMON};
use bytemuck::{Pod, Zeroable};
use std::cell::Cell;
use std::time::Instant;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// For what lies in the ground, see relief.wgsl.
const LOOKS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const GLOW_LEVELS: usize = 6;
const PARTS: &str = include_str!("shaders/parts.wgsl");
const COLORS: &str = include_str!("shaders/colors.wgsl");
/// These match parts.wgsl.
const MAX_NEAR: u64 = 2048;
const PART_BYTES: u64 = 96 * 32;
pub const SHOWN_BYTES: u64 = 80;
pub const SEA_BYTES: u64 = 32;
/// Dead cells that are falling to pieces at the same time.
const SCRAPS: u32 = 2048;
const SCRAP_BYTES: u64 = 48;
const BITE_BYTES: u64 = 32;
const TILE_BYTES: u64 = 12 * 12 * 16;

/// One part of a cell as it was last drawn, as laid out in parts.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Part {
    /// Seen from the middle of the cell, in cell radii.
    pub at: [f32; 2],
    pub size: f32,
    pub angle: f32,
    pub kind: u32,
    pub fade: f32,
    pub lit: f32,
    pub seed: u32,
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
    pub capacity: u32,
    pub water_w: u32,
    pub water_h: u32,
    pub water_code: u32,
    pub selected: u32,
    /// Filled in by `View::draw`.
    pub ease: f32,
    pub passed: f32,
    /// The cell whose parts the menus want to know, or `u32::MAX`.
    pub focus: u32,
    /// How bright the day looks. If 0, `View::draw` finds out.
    pub day: f32,
    /// Which heat map lies over the water, or 0.
    pub map: u32,
    pub season: f32,
    /// The colours of life. Filled in by `View::draw`.
    pub palette: u32,
    /// How far everything fades except the species in `spot`, from 0 to 1.
    pub lit: f32,
    /// Whether food, bubbles and pieces of dead cells are easy to see: 1 or 0.
    pub food: u32,
    /// How finely food in the water is drawn: 1 at calm speeds, 0 in fast-forward. Filled in by `View::draw`.
    pub detail: f32,
    /// The time of day, and how well days can be told apart at this pace. Filled in by `View::draw`.
    pub hour: f32,
    pub clear: f32,
    /// How stormy the sky looks, from 0 to 1.
    pub storm: f32,
    // The rest of the weather, see nature.rs. All of it is filled in by `View::draw`.
    pub moon: f32,
    pub tide: f32,
    pub dust: f32,
    pub eclipse: f32,
    pub rain: f32,
    pub meteor: f32,
    pub meteor_at: f32,
    pub climate: f32,
    pub wind: f32,
    pub wind_at: f32,
    pub reactor: f32,
    pub magnet: f32,
    pub layer: f32,
    pub slide: [f32; 4],
    /// One bit for each place in the table of species.
    pub spot: [u32; crate::species::MOST_KINDS / 32],
    /// How many times deeper than a small sea it is, then room for more. Filled in by `View::draw`.
    pub more: [f32; 4],
    /// A dead giant and the mouth of the river, as the simulation knows them.
    pub giant: [f32; 4],
    pub river: [f32; 4],
    /// Where something goes on in the sea, see `laid` in happen.rs, and comet rain, a solar storm and desert dust.
    pub zones: [[f32; 4]; crate::happen::ZONES],
    pub brews: [[f32; 4]; crate::happen::ZONES],
    pub sky: [f32; 4],
}

/// How the microscope shows the world.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Lens {
    /// Living light, the look of the game.
    #[default]
    Glow,
    Stained,
    DarkField,
    XRay,
}

/// What one cell senses, for drawing the world as it knows it. The same as `Senses` in post.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Senses {
    pub mid: [f32; 2],
    pub radius: f32,
    pub peek: f32,
    pub fwd: [f32; 2],
    pub time: f32,
    pub touch: f32,
    pub light: [f32; 4],
    pub food: [f32; 4],
    pub prey: [f32; 4],
    pub foe: [f32; 4],
    pub more: [f32; 4],
    pub paint: [[f32; 4]; 3],
}

/// How pictures follow the world.
#[derive(Clone, Copy)]
struct Pace {
    drawn: Instant,
    age: f64,
    /// How much faster than real time the world runs.
    rate: f64,
    /// Time for everything that sways and beats. It never runs wildly, also when the world does.
    calm: f64,
}

pub struct ViewPipelines {
    cull_layout: wgpu::BindGroupLayout,
    draw_layout: wgpu::BindGroupLayout,
    post_layout: wgpu::BindGroupLayout,
    lock_layout: wgpu::BindGroupLayout,
    sea_layout: wgpu::BindGroupLayout,
    sea: wgpu::ComputePipeline,
    relief_layout: wgpu::BindGroupLayout,
    /// The random numbers, then the ground.
    relief: [wgpu::ComputePipeline; 2],
    ground_sampler: wgpu::Sampler,
    noise_sampler: wgpu::Sampler,
    lock: [wgpu::ComputePipeline; 2],
    cull: [wgpu::ComputePipeline; 3],
    water: wgpu::RenderPipeline,
    far: wgpu::RenderPipeline,
    /// Tails and bodies of middle-sized cells, then of near ones.
    mid: [wgpu::RenderPipeline; 2],
    near: [wgpu::RenderPipeline; 2],
    bubbles: wgpu::RenderPipeline,
    pieces: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    /// One for each `Lens`.
    finish: [wgpu::RenderPipeline; 4],
    senses: wgpu::RenderPipeline,
    sense_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

impl ViewPipelines {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let cs = wgpu::ShaderStages::COMPUTE;
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let layout = |entries: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries });
        let cull_layout = layout(&[uniform(cs), storage(1, true, cs), storage(2, false, cs), storage(3, false, cs), storage(4, false, cs), storage(5, false, cs), storage(6, false, cs), storage(7, true, cs), storage(8, false, cs), storage(9, false, cs)]);
        let tex = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let sampler = |binding| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None };
        let mut layers = tex(12);
        if let wgpu::BindingType::Texture { view_dimension, .. } = &mut layers.ty {
            *view_dimension = wgpu::TextureViewDimension::D2Array;
        }
        let draw_layout = layout(&std::iter::once(uniform(vf)).chain((1..=10).map(|i| storage(i, true, vf))).chain([tex(11), layers, sampler(13), tex(14), sampler(15)]).collect::<Vec<_>>());
        let post_layout = layout(&[
            tex(0),
            sampler(1),
            tex(2),
        ]);
        let module = |label, src: String| crate::world::shader(device, label, src);
        let pl = |l: &wgpu::BindGroupLayout| device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(l)], immediate_size: 0 });
        let cull_m = module("cull", format!("{COMMON}\n{PARTS}\n{COLORS}\n{}", include_str!("shaders/cull.wgsl")));
        let cull_pl = pl(&cull_layout);
        let compute = |entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&cull_pl),
                module: &cull_m,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let lock_layout = layout(&[storage(0, false, cs), storage(1, true, cs), storage(2, true, cs)]);
        let lock_m = module("lock", format!("{COMMON}\n{PARTS}\n{}", include_str!("shaders/lock.wgsl")));
        let lock = ["lock", "settle"].map(|entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pl(&lock_layout)),
                module: &lock_m,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        });
        let sea_layout = layout(&[uniform(cs), storage(1, true, cs), storage(2, false, cs), storage(3, true, cs)]);
        let sea = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("flow"),
            layout: Some(&pl(&sea_layout)),
            module: &module("sea", format!("{COMMON}\n{PARTS}\n{}", include_str!("shaders/sea.wgsl"))),
            entry_point: Some("flow"),
            compilation_options: Default::default(),
            cache: None,
        });
        let image = |binding, format, view_dimension| wgpu::BindGroupLayoutEntry { binding, visibility: cs, ty: wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format, view_dimension }, count: None };
        let relief_layout = layout(&[uniform(cs), storage(1, true, cs), image(2, HDR, wgpu::TextureViewDimension::D2), image(3, LOOKS, wgpu::TextureViewDimension::D2Array), image(4, HDR, wgpu::TextureViewDimension::D2)]);
        let relief_m = module("relief", format!("{COMMON}\n{}", include_str!("shaders/relief.wgsl")));
        let relief = ["scatter", "relief"].map(|entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pl(&relief_layout)),
                module: &relief_m,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        });
        let render = |m: &wgpu::ShaderModule, l: &wgpu::PipelineLayout, vs: &str, fs: &str, format, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(l),
                vertex: wgpu::VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: m,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let draw_m = module("draw", format!("{COMMON}\n{PARTS}\n{COLORS}\n{}\n{}\n{}\n{}", include_str!("shaders/draw.wgsl"), include_str!("shaders/sky.wgsl"), include_str!("shaders/cells.wgsl"), include_str!("shaders/food.wgsl")));
        let draw_pl = pl(&draw_layout);
        let post_m = module("post", include_str!("shaders/post.wgsl").into());
        let post_pl = pl(&post_layout);
        let sense_layout = layout(&[uniform(wgpu::ShaderStages::FRAGMENT)]);
        let sense_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&post_layout), Some(&sense_layout)], immediate_size: 0 });
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        // Each on a core of its own, because the driver takes long to translate them.
        let over_sea = [("water_vs", "water_fs", None), ("far_vs", "far_fs", over), ("tail_mid_vs", "tail_fs", over), ("mid_vs", "mid_fs", over), ("tail_near_vs", "tail_fs", over), ("near_vs", "near_fs", over), ("bubble_vs", "bubble_fs", over), ("piece_vs", "piece_fs", over)];
        let (cull, drawn, after) = std::thread::scope(|s| {
            let cull = s.spawn(|| crate::world::side_by_side(&["reset", "cull", "arrange"], compute));
            let after = s.spawn(|| {
                crate::world::side_by_side(&["down", "up", "finish", "stained", "dark_field", "x_ray", "senses"], |f| match f {
                    "down" => render(&post_m, &post_pl, "vs", f, HDR, None),
                    "up" => render(&post_m, &post_pl, "vs", f, HDR, Some(wgpu::BlendState { color: add, alpha: add })),
                    "senses" => render(&post_m, &sense_pl, "vs", f, format, None),
                    _ => render(&post_m, &post_pl, "vs", f, format, None),
                })
            });
            let drawn = crate::world::side_by_side(&over_sea, |(vs, fs, blend)| render(&draw_m, &draw_pl, vs, fs, HDR, blend));
            (cull.join().expect("pipelines"), drawn, after.join().expect("pipelines"))
        });
        let [water, far, tail_mid, mid, tail_near, near, bubbles, pieces] = drawn.try_into().ok().expect("eight");
        let [down, up, finish, stained, dark_field, x_ray, senses] = after.try_into().ok().expect("seven");
        Self {
            cull: cull.try_into().ok().expect("three"),
            water,
            far,
            mid: [tail_mid, mid],
            near: [tail_near, near],
            bubbles,
            pieces,
            down,
            up,
            finish: [finish, stained, dark_field, x_ray],
            senses,
            sense_layout,
            relief_layout,
            relief,
            // The sea is joined at its sides.
            ground_sampler: device.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: wgpu::AddressMode::Repeat, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() }),
            noise_sampler: device.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: wgpu::AddressMode::Repeat, address_mode_v: wgpu::AddressMode::Repeat, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() }),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() }),
            lock_layout,
            sea_layout,
            sea,
            lock,
            cull_layout,
            draw_layout,
            post_layout,
        }
    }
}

/// Textures that depend on the window size.
pub struct Screen {
    scene: wgpu::TextureView,
    glow: Vec<wgpu::TextureView>,
    down: Vec<wgpu::BindGroup>,
    up: Vec<wgpu::BindGroup>,
    finish: wgpu::BindGroup,
}
impl Screen {
    pub fn new(device: &wgpu::Device, p: &ViewPipelines, w: u32, h: u32) -> Self {
        let target = |w: u32, h: u32| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("scene"),
                    size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: HDR,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let scene = target(w, h);
        let glow: Vec<_> = (1..=GLOW_LEVELS).map(|i| target(w >> i, h >> i)).collect();
        let group = |src: &wgpu::TextureView, extra: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &p.post_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(src) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&p.sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(extra) },
                ],
            })
        };
        Self {
            down: (0..GLOW_LEVELS).map(|i| if i == 0 { group(&scene, &scene) } else { group(&glow[i - 1], &glow[i - 1]) }).collect(),
            up: (0..GLOW_LEVELS - 1).map(|i| group(&glow[i + 1], &glow[i + 1])).collect(),
            finish: group(&scene, &glow[0]),
            scene,
            glow,
        }
    }
}

/// The buffers that connect one world to the drawing.
pub struct View {
    camera: wgpu::Buffer,
    args: wgpu::Buffer,
    parts: wgpu::Buffer,
    focus: Readback,
    lock: wgpu::BindGroup,
    pace: Cell<Option<Pace>>,
    /// For films: seconds between pictures, instead of the real clock.
    pub beat: Cell<Option<f64>>,
    /// For scenes whose world stands still while its cell lives on, like the menu.
    pub alive: Cell<bool>,
    /// Slow motion: the speed of the world if it is below 1.
    pub slow: Cell<f64>,
    pub lens: Cell<Lens>,
    /// Instead of a lens, the world as one cell senses it.
    pub senses: Cell<Option<Senses>>,
    sensed: wgpu::Buffer,
    sense: wgpu::BindGroup,
    /// Where each cell is drawn, see parts.wgsl.
    pub shown: wgpu::Buffer,
    /// The water as it is drawn, see sea.wgsl.
    pub sea: wgpu::Buffer,
    flow: wgpu::BindGroup,
    /// How the ground looks, see relief.wgsl: its settings, and the next row to work out, or none yet.
    relief: wgpu::BindGroup,
    rows: wgpu::Buffer,
    next_row: Cell<Option<u32>>,
    meter: Option<Meter>,
    cull: wgpu::BindGroup,
    draw: wgpu::BindGroup,
}
impl View {
    pub fn new(device: &wgpu::Device, p: &ViewPipelines, w: &World) -> Self {
        let buf = |size, usage| device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false });
        let camera = buf(size_of::<Camera>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST);
        // Three lists, one for each level of detail, and one of cells that give off oxygen.
        let list = buf(w.capacity() as u64 * 4 * 4, wgpu::BufferUsages::STORAGE);
        let parts = buf((MAX_NEAR + 1) * PART_BYTES, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        let tiles = buf(MAX_NEAR * TILE_BYTES, wgpu::BufferUsages::STORAGE);
        let shown = buf(w.capacity() as u64 * SHOWN_BYTES, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        let [sea_w, sea_h] = w.water_size();
        let sea = buf((sea_w as u64 * (sea_h as u64 + 1) + 1) * SEA_BYTES, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        let sensed = buf(size_of::<Senses>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let scraps = buf(SCRAPS as u64 * SCRAP_BYTES, wgpu::BufferUsages::STORAGE);
        let bites = buf(w.capacity() as u64 * BITE_BYTES, wgpu::BufferUsages::STORAGE);
        let args = buf(96, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT);
        let texture = |[width, height]: [u32; 2], format, layers, dimension| {
            let size = wgpu::Extent3d { width, height, depth_or_array_layers: layers };
            let usage = wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING;
            let t = device.create_texture(&wgpu::TextureDescriptor { label: Some("relief"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[] });
            t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(dimension), ..Default::default() })
        };
        let shape = texture([sea_w, sea_h], HDR, 1, wgpu::TextureViewDimension::D2);
        let looks = texture([sea_w, sea_h], LOOKS, 4, wgpu::TextureViewDimension::D2Array);
        let noise = texture([256; 2], HDR, 1, wgpu::TextureViewDimension::D2);
        let rows = buf(16, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let bufs = [&camera, &w.cells, &list, &sea, &w.species, &w.ground, &parts, &tiles, &shown, &scraps, &bites];
        let mut entries: Vec<_> = bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
        entries.extend([wgpu::BindingResource::TextureView(&shape), wgpu::BindingResource::TextureView(&looks), wgpu::BindingResource::Sampler(&p.ground_sampler), wgpu::BindingResource::TextureView(&noise), wgpu::BindingResource::Sampler(&p.noise_sampler)].into_iter().zip(11..).map(|(resource, binding)| wgpu::BindGroupEntry { binding, resource }));
        Self {
            relief: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("relief"),
                layout: &p.relief_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: rows.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: w.ground.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&shape) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&looks) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&noise) },
                ],
            }),
            rows,
            next_row: Cell::new(None),
            sense: bind(device, &p.sense_layout, &[&sensed]),
            sensed,
            senses: Cell::new(None),
            focus: Readback::new(device, PART_BYTES),
            lock: bind(device, &p.lock_layout, &[&camera, &w.cells, &shown]),
            cull: bind(device, &p.cull_layout, &[&camera, &w.cells, &list, &args, &parts, &tiles, &shown, &w.species, &scraps, &bites]),
            draw: device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &p.draw_layout, entries: &entries }),
            flow: bind(device, &p.sea_layout, &[&camera, &w.water, &sea, &w.ground]),
            sea,
            camera,
            args,
            parts,
            pace: Cell::new(None),
            beat: Cell::new(None),
            alive: Cell::new(false),
            slow: Cell::new(1.0),
            lens: Cell::new(Lens::Glow),
            shown,
            meter: Meter::new(device, w.size[0], w.capacity()),
        }
    }
    /// Where the parts of each near cell are, as laid out for the last picture.
    pub fn parts(&self) -> &wgpu::Buffer {
        &self.parts
    }

    /// Asks for the parts of the cell in focus. Call `listen` after the picture was sent to the card.
    pub fn ask(&self, enc: &mut wgpu::CommandEncoder) -> bool {
        let free = !self.focus.busy();
        if free {
            enc.copy_buffer_to_buffer(&self.parts, MAX_NEAR * PART_BYTES, &self.focus.buf, 0, PART_BYTES);
        }
        free
    }
    pub fn listen(&mut self, slot: u32) {
        self.focus.start(slot);
    }
    /// The parts of the cell in this slot, once they have arrived.
    pub fn focus(&mut self) -> Option<(u32, Vec<Part>)> {
        let raw = self.focus.finish()?;
        Some((self.focus.tag, bytemuck::pod_collect_to_vec::<u8, Part>(&raw).into_iter().filter(|p| p.size > 0.0).collect()))
    }

    /// With `lock`, the camera stays on the cell in focus, and `center` is the distance from it.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, p: &ViewPipelines, s: &Screen, w: &World, mut cam: Camera, lock: bool, out: &wgpu::TextureView) {
        cam.world = w.size;
        cam.palette = crate::ui::palette::palette() as u32;
        cam.capacity = w.capacity();
        [cam.water_w, cam.water_h] = w.water_size();
        cam.more[0] = w.side;
        cam.water_code = w.water_code();
        let (now, age) = (Instant::now(), w.age());
        let mut pace = self.pace.get().unwrap_or(Pace { drawn: now, age, rate: 1.0, calm: cam.time as f64 });
        let dt = self.beat.get().unwrap_or((now - pace.drawn).as_secs_f64());
        if dt > 0.0 {
            pace.rate += ((age - pace.age) / dt - pace.rate) * (1.0 - (-3.0 * dt).exp());
        }
        // In slow motion the steps of the world come too seldom to measure its speed.
        if self.alive.get() {
            pace.rate = 1.0;
        } else if self.slow.get() < 1.0 {
            pace.rate = self.slow.get();
        }
        let passed = dt.min(0.1) * pace.rate.clamp(0.0, 1.5);
        // Starts over once an hour, since small numbers keep motion exact.
        pace.calm = (pace.calm + passed) % 3600.0;
        // The faster the world runs, the longer the glide.
        let glide = 0.07 * pace.rate.clamp(1.0, 16.0).powf(0.45);
        (cam.time, cam.passed, cam.ease) = (pace.calm as f32, passed as f32, (1.0 - (-dt / glide).exp()) as f32);
        (pace.drawn, pace.age) = (now, age);
        let weather = w.nature.weather(&w.sites, age);
        let sky = crate::nature::sky(age, &weather);
        cam.season = sky.season;
        // Days that fly past would flicker, so in fast-forward the light settles at its average.
        let seen = 1.0 / (1.0 + (pace.rate / 9.0).powi(3)) as f32;
        (cam.hour, cam.clear) = (sky.hour, seen);
        // The same goes for the weather, but not for what lasts long.
        (cam.storm, cam.rain, cam.tide, cam.eclipse) = (weather.storm * seen, weather.rain * seen, weather.tide * seen, weather.eclipse * seen);
        (cam.moon, cam.dust, cam.meteor, cam.meteor_at, cam.climate) = (weather.moon, weather.dust, weather.meteor, weather.meteor_at, weather.climate);
        (cam.wind, cam.wind_at) = (weather.wind, weather.wind_at);
        (cam.reactor, cam.magnet, cam.layer) = (weather.reactor, weather.magnet, weather.layer);
        // On a planet that always turns the same side to its sun, the time of day belongs to the place.
        let planet = w.recipe.map.planet;
        let noon = crate::nature::noon(&w.recipe.map, &w.sites, w.water_size()[0] as usize);
        (cam.more[1], cam.more[2]) = (planet as u32 as f32, noon.unwrap_or(0.0) * 2.0);
        if let Some(noon) = noon {
            cam.hour = (0.5 + noon * 2.0 / w.size[0] - cam.center[0] / w.size[0]).rem_euclid(1.0);
        }
        cam.giant = [weather.giant[0] * 2.0, weather.giant[1] * 2.0, weather.giant[2], weather.giant[3]];
        [cam.zones, cam.brews] = crate::happen::laid(&weather.zones, w.size);
        cam.sky = [weather.comet, weather.flare, weather.desert, weather.dry];
        cam.river = crate::world::river(&w.sites, &weather, w.size[1]);
        cam.slide = [weather.slide_at[0] * 2.0, weather.slide_at[1] * 2.0, weather.slide, (w.size[1] * 0.09).clamp(6.0, 60.0)];
        if weather.quake > 0.0 && cam.day == 0.0 {
            // The ground shakes by a few pixels.
            let much = weather.quake * seen * cam.screen[1] * 0.006 / cam.zoom;
            let t = pace.calm as f32;
            cam.center = [cam.center[0] + much * ((t * 41.0).sin() + 0.6 * (t * 67.0).sin()), cam.center[1] + much * ((t * 47.0).sin() + 0.6 * (t * 59.0).cos())];
        }
        if cam.day == 0.0 {
            cam.day = 1.0 + (sky.day - 1.0) * seen;
        }
        // Fast-forward needs the card for the world itself, and fine billows would only be a blur.
        cam.detail = (1.0 - (pace.rate as f32 - 8.0) / 12.0).clamp(0.0, 1.0);
        self.pace.set(Some(pace));
        // The rows of water in view. A locked camera only knows how far it is from its cell, so then it is all of them.
        let row = |side: f32| ((cam.center[1] + side * cam.screen[1] * 0.5 / cam.zoom) * 0.5 + side * 3.0).clamp(0.0, cam.water_h as f32) as u32;
        let (top, last) = if lock { (0, cam.water_h) } else { (row(-1.0), row(1.0)) };
        cam.more[3] = top as f32;
        queue.write_buffer(&self.camera, 0, bytemuck::bytes_of(&cam));
        // All of the ground for the first picture, then a sixteenth for each.
        let fresh = self.next_row.get().is_none();
        let first = self.next_row.get();
        let many = first.map_or(cam.water_h, |_| cam.water_h.div_ceil(64) * 4);
        let first = first.unwrap_or(0);
        self.next_row.set(Some(if first + many >= cam.water_h { 0 } else { first + many }));
        queue.write_buffer(&self.rows, 0, bytemuck::cast_slice(&[first, cam.water_w, cam.water_h, 0]));
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_bind_group(0, &self.relief, &[]);
            if fresh {
                pass.set_pipeline(&p.relief[0]);
                pass.dispatch_workgroups(16, 16, 1);
            }
            pass.set_pipeline(&p.relief[1]);
            pass.dispatch_workgroups(cam.water_w.div_ceil(16), many.div_ceil(4), 1);
            if lock {
                pass.set_bind_group(0, &self.lock, &[]);
                pass.set_pipeline(&p.lock[0]);
                pass.dispatch_workgroups(1, 1, 1);
            }
            pass.set_bind_group(0, &self.flow, &[]);
            pass.set_pipeline(&p.sea);
            pass.dispatch_workgroups((cam.water_w + 1).div_ceil(64), last - top + 1, 1);
            pass.set_bind_group(0, &self.cull, &[]);
            pass.set_pipeline(&p.cull[0]);
            pass.dispatch_workgroups(1, 1, 1);
            pass.set_pipeline(&p.cull[1]);
            pass.dispatch_workgroups(w.capacity().div_ceil(64), 1, 1);
            pass.set_pipeline(&p.cull[2]);
            pass.dispatch_workgroups(MAX_NEAR as u32 / 8, 1, 1);
            if lock {
                pass.set_bind_group(0, &self.lock, &[]);
                pass.set_pipeline(&p.lock[1]);
                pass.dispatch_workgroups(1, 1, 1);
            }
        }
        if let Some(m) = &self.meter {
            m.look(enc, &self.shown, &w.cells, dt, cam.alpha);
        }
        let full = |enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, keep: bool, work: &mut dyn FnMut(&mut wgpu::RenderPass)| {
            let load = if keep { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::BLACK) };
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })],
                ..Default::default()
            });
            work(&mut pass);
        };
        full(enc, &s.scene, false, &mut |pass| {
            pass.set_bind_group(0, &self.draw, &[]);
            pass.set_pipeline(&p.water);
            pass.draw(0..3, 0..1);
            if cam.food == 1 {
                pass.set_pipeline(&p.pieces);
                pass.draw_indirect(&self.args, 80);
            }
            for (pipe, offset) in [(&p.far, 0), (&p.mid[0], 16), (&p.mid[1], 16), (&p.near[0], 32), (&p.near[1], 32)] {
                pass.set_pipeline(pipe);
                pass.draw_indirect(&self.args, offset);
            }
            if cam.food == 1 {
                pass.set_pipeline(&p.bubbles);
                pass.draw_indirect(&self.args, 64);
            }
        });
        let mut step = |view: &wgpu::TextureView, keep: bool, pipe: &wgpu::RenderPipeline, group: &wgpu::BindGroup| {
            full(enc, view, keep, &mut |pass| {
                pass.set_pipeline(pipe);
                pass.set_bind_group(0, group, &[]);
                pass.draw(0..3, 0..1);
            });
        };
        for i in 0..GLOW_LEVELS {
            step(&s.glow[i], false, &p.down, &s.down[i]);
        }
        for i in (0..GLOW_LEVELS - 1).rev() {
            step(&s.glow[i], true, &p.up, &s.up[i]);
        }
        if let Some(sensed) = self.senses.get() {
            queue.write_buffer(&self.sensed, 0, bytemuck::bytes_of(&sensed));
            full(enc, out, false, &mut |pass| {
                pass.set_pipeline(&p.senses);
                pass.set_bind_group(0, &s.finish, &[]);
                pass.set_bind_group(1, &self.sense, &[]);
                pass.draw(0..3, 0..1);
            });
        } else {
            step(out, false, &p.finish[self.lens.get() as usize], &s.finish);
        }
    }
}
