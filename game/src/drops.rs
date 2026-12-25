//! Worlds as round drops of water, for the menus. The game takes a small picture of the whole sea
//! and bends it into a ring.
use crate::view::{Camera, Screen, View, ViewPipelines};
use crate::world::World;
use bytemuck::{Pod, Zeroable};
use std::{
    path::Path,
    sync::{mpsc, Arc},
};

/// Width of the picture of a sea.
const WIDE: u32 = 2048;
const RIM: f32 = 0.84;
const CORE: f32 = 0.13;

/// Where a place in the sea lies on a drop with this middle and half width. `u` runs around it and `v` goes down.
pub fn place(center: egui::Pos2, half: f32, turn: f32, u: f32, v: f32) -> egui::Pos2 {
    let a = (u - turn) * std::f32::consts::TAU;
    let r = (RIM - v * (RIM - CORE)) * half;
    center + egui::vec2(a.sin() * r, -a.cos() * r)
}
/// The place in the sea under a point of the drop, if there is one.
pub fn place_under(center: egui::Pos2, half: f32, turn: f32, at: egui::Pos2) -> Option<[f32; 2]> {
    let d = (at - center) / half;
    let r = d.length();
    (r < RIM).then(|| [(d.x.atan2(-d.y) / std::f32::consts::TAU + turn).rem_euclid(1.0), ((RIM - r) / (RIM - CORE)).clamp(0.0, 1.0)])
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Shape {
    center: [f32; 2],
    half: f32,
    change: f32,
    turn: f32,
    time: f32,
    alpha: f32,
    pad: f32,
    tint: [f32; 4],
}

pub struct Drops {
    layout: wgpu::BindGroupLayout,
    draw: wgpu::RenderPipeline,
    halve: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    nothing: wgpu::Buffer,
    format: wgpu::TextureFormat,
}
impl Drops {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let frag = wgpu::ShaderStages::FRAGMENT;
        let picture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: frag,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("drop"),
            entries: &[
                crate::world::uniform(frag),
                picture(1),
                picture(2),
                wgpu::BindGroupLayoutEntry { binding: 3, visibility: frag, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("drop"), source: wgpu::ShaderSource::Wgsl(include_str!("shaders/drop.wgsl").into()) });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let make = |entry, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            draw: make("drop", Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)),
            halve: make("halve", None),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            nothing: device.create_buffer(&wgpu::BufferDescriptor { label: None, size: size_of::<Shape>() as u64, usage: wgpu::BufferUsages::UNIFORM, mapped_at_creation: false }),
            layout,
            format,
        }
    }
    fn group(&self, device: &wgpu::Device, shape: &wgpu::Buffer, old: &wgpu::TextureView, new: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: shape.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(old) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(new) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        })
    }
}

/// A picture of a whole sea, with smaller copies of itself.
pub struct Sea {
    texture: wgpu::Texture,
    all: wgpu::TextureView,
    levels: Vec<wgpu::TextureView>,
    steps: Vec<wgpu::BindGroup>,
}
impl Sea {
    fn new(device: &wgpu::Device, d: &Drops, w: u32, h: u32) -> Self {
        let levels = w.min(h).ilog2().clamp(1, 9);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sea"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: d.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let levels: Vec<_> = (0..levels).map(|n| texture.create_view(&wgpu::TextureViewDescriptor { base_mip_level: n, mip_level_count: Some(1), ..Default::default() })).collect();
        // Both picture slots need something that is not being drawn to.
        let steps = levels[..levels.len() - 1].iter().map(|l| d.group(device, &d.nothing, l, l)).collect();
        Self { all: texture.create_view(&Default::default()), levels, steps, texture }
    }
    /// Makes the smaller copies after the picture has changed.
    fn shrink(&self, enc: &mut wgpu::CommandEncoder, d: &Drops) {
        for (group, to) in self.steps.iter().zip(&self.levels[1..]) {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: to,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&d.halve);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
    /// A sea without a picture: plain water over a dark floor.
    pub fn plain(device: &wgpu::Device, queue: &wgpu::Queue, d: &Drops) -> Self {
        let (w, h) = (64u32, 32u32);
        let rows = (0..h).flat_map(|y| {
            let v = y as f32 / h as f32;
            let light = (-2.2 * v).exp();
            let c = if v > 0.88 { [24, 26, 34] } else { [(6.0 + 6.0 * light) as u8, (16.0 + 44.0 * light) as u8, (30.0 + 52.0 * light) as u8] };
            (0..w).flat_map(move |_| c)
        });
        Self::from_rgb(device, queue, d, w, h, &rows.collect::<Vec<u8>>())
    }
    fn from_rgb(device: &wgpu::Device, queue: &wgpu::Queue, d: &Drops, w: u32, h: u32, rgb: &[u8]) -> Self {
        let sea = Self::new(device, d, w, h);
        let blue_first = blue_first(d.format);
        let pixels: Vec<u8> = rgb.chunks_exact(3).flat_map(|p| if blue_first { [p[2], p[1], p[0], 255] } else { [p[0], p[1], p[2], 255] }).collect();
        queue.write_texture(sea.texture.as_image_copy(), &pixels, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        let mut enc = device.create_command_encoder(&Default::default());
        sea.shrink(&mut enc, d);
        queue.submit([enc.finish()]);
        sea
    }
    /// Reads a picture that was saved with a world.
    pub fn open(device: &wgpu::Device, queue: &wgpu::Queue, d: &Drops, path: &Path) -> Option<Self> {
        let mut png = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).ok()?)).read_info().ok()?;
        let info = png.info();
        let (w, h) = (info.width, info.height);
        if info.color_type != png::ColorType::Rgb || info.bit_depth != png::BitDepth::Eight || !(16..=4096).contains(&w) || !(16..=4096).contains(&h) {
            return None;
        }
        let mut rgb = vec![0; png.output_buffer_size()?];
        png.next_frame(&mut rgb).ok()?;
        Some(Self::from_rgb(device, queue, d, w, h, &rgb))
    }
}
fn blue_first(f: wgpu::TextureFormat) -> bool {
    matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb)
}

/// A picture on its way from the graphics card to disk.
pub struct Shot {
    buf: wgpu::Buffer,
    rx: Option<mpsc::Receiver<bool>>,
    size: [u32; 2],
    row: u32,
    blue_first: bool,
}
impl Shot {
    /// Copies one level of a texture. Call `start` once the copy was sent to the card.
    pub fn new(device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, t: &wgpu::Texture, level: u32) -> Self {
        Self::part(device, enc, t, level, [0; 2], [(t.width() >> level).max(1), (t.height() >> level).max(1)])
    }
    /// The same for a part of the picture.
    pub fn part(device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, t: &wgpu::Texture, level: u32, at: [u32; 2], size: [u32; 2]) -> Self {
        let row = (size[0] * 4).next_multiple_of(256);
        let buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("picture"), size: (row * size[1]) as u64, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { mip_level: level, origin: wgpu::Origin3d { x: at[0], y: at[1], z: 0 }, ..t.as_image_copy() },
            wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
            wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        );
        Self { buf, rx: None, size, row, blue_first: blue_first(t.format()) }
    }
    pub fn start(&mut self) {
        let (tx, rx) = mpsc::channel();
        self.buf.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r.is_ok());
        });
        self.rx = Some(rx);
    }
    /// Waits for the picture: its bytes, the length of a row and whether blue comes first. Runs beside
    /// the game, which must keep polling the card.
    pub fn wait(self) -> std::io::Result<(Vec<u8>, usize, bool)> {
        let failed = || std::io::Error::other("no picture");
        if !self.rx.ok_or_else(failed)?.recv().unwrap_or(false) {
            return Err(failed());
        }
        let raw = self.buf.slice(..).get_mapped_range().map_err(|_| failed())?[..].to_vec();
        Ok((raw, self.row as usize, self.blue_first))
    }
    /// Waits for the picture and writes it.
    pub fn write(self, path: &Path) -> std::io::Result<()> {
        let [w, h] = self.size;
        let (raw, row, blue_first) = self.wait()?;
        let rgb: Vec<u8> = raw.chunks(row).flat_map(|r| r[..w as usize * 4].chunks(4)).flat_map(|p| if blue_first { [p[2], p[1], p[0]] } else { [p[0], p[1], p[2]] }).collect();
        let mut png = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path)?), w, h);
        png.set_color(png::ColorType::Rgb);
        png.write_header().and_then(|mut p| p.write_image_data(&rgb)).map_err(std::io::Error::other)
    }
}

/// Keeps a picture of a living world up to date.
pub struct Strip {
    pub sea: Arc<Sea>,
    screen: Screen,
    view: View,
    size: [u32; 2],
}
impl Strip {
    pub fn new(device: &wgpu::Device, d: &Drops, p: &ViewPipelines, w: &World) -> Self {
        let size = [WIDE, (WIDE as f32 * w.size[1] / w.size[0]).round() as u32];
        Self { sea: Arc::new(Sea::new(device, d, size[0], size[1])), screen: Screen::new(device, p, size[0], size[1]), view: View::new(device, p, w), size }
    }
    pub fn draw(&self, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, d: &Drops, p: &ViewPipelines, w: &World) {
        let cam = Camera {
            center: [w.size[0] / 2.0, w.size[1] / 2.0],
            zoom: self.size[0] as f32 / w.size[0],
            alpha: 1.0,
            screen: self.size.map(|s| s as f32),
            time: (w.age() % 100_000.0) as f32,
            selected: u32::MAX,
            focus: u32::MAX,
            day: 1.0,
            ..Zeroable::zeroed()
        };
        self.view.draw(queue, enc, p, &self.screen, w, cam, false, &self.sea.levels[0]);
        self.sea.shrink(enc, d);
    }
    /// The picture that is saved with a world, half as large.
    pub fn shot(&self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder) -> Shot {
        Shot::new(device, enc, &self.sea.texture, 1)
    }
}

/// How a drop looks right now.
#[derive(Clone, Copy)]
pub struct Look {
    pub turn: f32,
    pub time: f32,
    pub alpha: f32,
    /// 1 for a living world. Dead ones are grey.
    pub life: f32,
    pub change: f32,
}

struct Paint {
    old: Arc<Sea>,
    new: Arc<Sea>,
    center: egui::Pos2,
    half: f32,
    look: Look,
    group: std::sync::OnceLock<wgpu::BindGroup>,
}
/// A drop as a shape for the menus.
pub fn paint(old: &Arc<Sea>, new: &Arc<Sea>, center: egui::Pos2, half: f32, look: Look) -> egui::PaintCallback {
    let p = Paint { old: old.clone(), new: new.clone(), center, half, look, group: Default::default() };
    egui_wgpu::Callback::new_paint_callback(egui::Rect::from_center_size(center, egui::Vec2::splat(half * 2.0)), p)
}
impl egui_wgpu::CallbackTrait for Paint {
    fn prepare(&self, device: &wgpu::Device, queue: &wgpu::Queue, screen: &egui_wgpu::ScreenDescriptor, _: &mut wgpu::CommandEncoder, r: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        let Some(d) = r.get::<Arc<Drops>>() else { return Vec::new() };
        let k = screen.pixels_per_point;
        let l = &self.look;
        let dim = [0.5, 0.58, 0.62].map(|c| c + (1.0 - c) * l.life);
        let shape = Shape { center: [self.center.x * k, self.center.y * k], half: self.half * k, change: l.change, turn: l.turn, time: l.time, alpha: l.alpha, pad: 0.0, tint: [dim[0], dim[1], dim[2], 1.0] };
        let buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("drop"), size: size_of::<Shape>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        queue.write_buffer(&buf, 0, bytemuck::bytes_of(&shape));
        let _ = self.group.set(d.group(device, &buf, &self.old.all, &self.new.all));
        Vec::new()
    }
    fn paint(&self, _: egui::PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, r: &egui_wgpu::CallbackResources) {
        if let (Some(d), Some(g)) = (r.get::<Arc<Drops>>(), self.group.get()) {
            pass.set_pipeline(&d.draw);
            pass.set_bind_group(0, g, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_on_the_drop_finds_the_place_again() {
        let c = egui::pos2(300.0, 200.0);
        for (u, v, turn) in [(0.1, 0.2, 0.0), (0.95, 0.7, 0.4), (0.5, 0.0, 0.9)] {
            let [a, b] = place_under(c, 110.0, turn, place(c, 109.999, turn, u, v)).unwrap();
            assert!((a - u).abs() < 1e-3 && (b - v).abs() < 1e-3, "{u} {v} became {a} {b}");
        }
        assert!(place_under(c, 110.0, 0.0, c + egui::vec2(105.0, 0.0)).is_none());
    }
}
