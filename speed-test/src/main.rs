#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! NexEvolution speed test: how many living creatures can this PC run at 60 fps?
mod gpu;

use egui::{Color32, RichText};
use gpu::{Camera, Pipelines, World};
use std::{path::PathBuf, sync::Arc, time::Instant};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalPosition,
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Fullscreen, Window, WindowId},
};

const STAGES: [(u32, u32); 6] = [(50_000, 10), (100_000, 10), (200_000, 10), (300_000, 10), (400_000, 10), (500_000, 4)];
const HALF_STEP: f64 = 1.0 / 60.0;
const WARMUP: f64 = 1.5;

struct Args {
    auto: bool,
    seconds: f64,
    stages: Vec<(u32, u32)>,
    out: Option<PathBuf>,
    windowed: bool,
}

fn parse_args() -> Args {
    let mut a = Args { auto: false, seconds: 10.0, stages: STAGES.to_vec(), out: None, windowed: false };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        match k.as_str() {
            "--auto" => a.auto = true,
            "--windowed" => a.windowed = true,
            "--seconds" => a.seconds = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.seconds),
            "--out" => a.out = it.next().map(PathBuf::from),
            "--stages" => {
                let v: Vec<(u32, u32)> = it
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .filter_map(|s| s.split_once('x').and_then(|(c, p)| Some((c.parse().ok()?, p.parse().ok()?))))
                    .filter(|(c, p)| *c > 0 && (2..=15).contains(p))
                    .collect();
                if !v.is_empty() {
                    a.stages = v;
                }
            }
            _ => {}
        }
    }
    a
}

#[derive(Clone)]
struct StageResult {
    creatures: u32,
    parts: u32,
    fps: f64,
    low: f64,
    speed: f64,
    sim_ms: f64,
    draw_ms: f64,
    memory_mb: f64,
}
impl StageResult {
    fn passed(&self) -> bool {
        self.fps >= 60.0 && self.low >= 50.0 && self.speed >= 0.95
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Start,
    Test,
    Done,
    Explore,
}

#[derive(Default)]
struct Measure {
    frames: Vec<f64>,
    wanted: f64,
    ran: f64,
    sim_ms: f64,
    sim_n: u32,
    draw_ms: f64,
    draw_n: u32,
}

struct View {
    center: [f32; 2],
    zoom: f32,
    goal: f32,
}

struct Gfx {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    depth: wgpu::TextureView,
    pipes: Pipelines,
    egui: egui::Context,
    egui_state: egui_winit::State,
    egui_render: egui_wgpu::Renderer,
    card: String,
    integrated: bool,
    max_buffer: u64,
}

struct App {
    args: Args,
    gfx: Option<Gfx>,
    world: Option<World>,
    mode: Mode,
    stage: usize,
    stage_start: Instant,
    results: Vec<StageResult>,
    note: String,
    measure: Measure,
    view: View,
    last: Instant,
    owed: f64,
    since_step: f64,
    paused: bool,
    dragging: bool,
    cursor: PhysicalPosition<f64>,
    began: Instant,
    pick: (u32, u32),
    fps: f64,
    saved: Option<PathBuf>,
}

fn depth_view(device: &wgpu::Device, w: u32, h: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: gpu::DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn thousands(n: u32) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(',');
        }
        o.push(c);
    }
    o
}

impl Gfx {
    async fn new(window: Arc<Window>, event_loop: &ActiveEventLoop) -> Result<Self, String> {
        // Vulkan first, then DirectX 12. Laptops have two graphics chips, so the
        // dedicated card is picked by hand instead of trusting the system default.
        let mut found = None;
        for backends in [wgpu::Backends::VULKAN, wgpu::Backends::DX12] {
            let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
            desc.backends = backends;
            let instance = wgpu::Instance::new(desc);
            let Ok(surface) = instance.create_surface(window.clone()) else { continue };
            let mut list = instance.enumerate_adapters(backends).await;
            list.retain(|a| a.is_surface_supported(&surface));
            list.sort_by_key(|a| match a.get_info().device_type {
                wgpu::DeviceType::DiscreteGpu => 0,
                wgpu::DeviceType::IntegratedGpu => 1,
                wgpu::DeviceType::VirtualGpu => 2,
                _ => 3,
            });
            if let Some(a) = list.into_iter().next() {
                let discrete = a.get_info().device_type == wgpu::DeviceType::DiscreteGpu;
                if found.is_none() || discrete {
                    found = Some((surface, a));
                }
                if discrete {
                    break;
                }
            }
        }
        let (surface, adapter) = found.ok_or("No graphics card with Vulkan or DirectX 12 was found. Please update the graphics driver.")?;
        let info = adapter.get_info();
        let limits = adapter.limits();
        if limits.max_storage_buffers_per_shader_stage < 13 {
            return Err(format!("{} cannot run this test.", info.name));
        }
        let max_buffer = limits.max_buffer_size.min(limits.max_storage_buffer_binding_size as u64);
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: None,
                required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
                required_limits: limits,
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).ok_or("This screen is not supported.")?;
        config.format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(config.format);
        // Uncapped, so the test can see speeds above the screen's refresh rate.
        config.present_mode = [wgpu::PresentMode::Immediate, wgpu::PresentMode::Mailbox]
            .into_iter()
            .find(|m| caps.present_modes.contains(m))
            .unwrap_or(wgpu::PresentMode::Fifo);
        surface.configure(&device, &config);
        let egui = egui::Context::default();
        egui.set_visuals(egui::Visuals::dark());
        let egui_state = egui_winit::State::new(egui.clone(), egui::ViewportId::ROOT, event_loop, Some(window.scale_factor() as f32), None, None);
        let egui_render = egui_wgpu::Renderer::new(&device, config.format, Default::default());
        Ok(Self {
            depth: depth_view(&device, config.width, config.height),
            pipes: Pipelines::new(&device, config.format),
            card: format!("{} ({:?}, driver {} {})", info.name, info.backend, info.driver, info.driver_info),
            integrated: info.device_type != wgpu::DeviceType::DiscreteGpu,
            window,
            surface,
            config,
            device,
            queue,
            egui,
            egui_state,
            egui_render,
            max_buffer,
        })
    }
}

impl App {
    fn load(&mut self, creatures: u32, parts: u32) {
        let g = self.gfx.as_ref().unwrap();
        // Free the old world before making the next one, so both never share the card.
        self.world = None;
        let _ = g.device.poll(wgpu::PollType::wait_indefinitely());
        let w = World::new(&g.device, &g.queue, &g.pipes, creatures, parts);
        let _ = g.device.poll(wgpu::PollType::wait_indefinitely());
        let fit = self.fit(&w);
        self.view = View { center: [w.size[0] / 2.0, w.size[1] / 2.0], zoom: fit, goal: fit };
        self.world = Some(w);
        self.owed = 0.0;
        self.since_step = 0.0;
        self.last = Instant::now();
    }
    fn fit(&self, w: &World) -> f32 {
        let c = &self.gfx.as_ref().unwrap().config;
        (c.width as f32 / w.size[0]).min(c.height as f32 / w.size[1])
    }
    fn begin_stage(&mut self, i: usize) {
        let (c, p) = self.args.stages[i];
        self.stage = i;
        self.load(c, p);
        self.measure = Measure::default();
        self.stage_start = Instant::now();
        self.mode = Mode::Test;
    }
    fn begin_test(&mut self) {
        self.results.clear();
        self.note.clear();
        self.saved = None;
        self.paused = false;
        self.begin_stage(0);
    }
    fn finish_stage(&mut self) {
        let m = std::mem::take(&mut self.measure);
        let w = self.world.as_ref().unwrap();
        let mut f = m.frames;
        if !f.is_empty() {
            let total: f64 = f.iter().sum();
            f.sort_by(f64::total_cmp);
            // The slowest 1% of frames, averaged.
            let worst = &f[f.len() - (f.len() / 100).max(1)..];
            self.results.push(StageResult {
                creatures: w.creatures,
                parts: w.parts,
                fps: f.len() as f64 / total,
                low: worst.len() as f64 / worst.iter().sum::<f64>(),
                speed: if m.wanted > 0.0 { (m.ran / m.wanted).min(1.0) } else { 1.0 },
                sim_ms: if m.sim_n > 0 { m.sim_ms / m.sim_n as f64 } else { 0.0 },
                draw_ms: if m.draw_n > 0 { m.draw_ms / m.draw_n as f64 } else { 0.0 },
                memory_mb: w.bytes as f64 / 1e6,
            });
        }
        let slow = self.results.last().is_some_and(|r| r.fps < 25.0);
        let next = self.stage + 1;
        if let Some(&(c, p)) = self.args.stages.get(next) {
            let too_big = World::largest_buffer(c, p) > self.gfx.as_ref().unwrap().max_buffer;
            if !slow && !too_big {
                return self.begin_stage(next);
            }
            self.note = if slow { "Stopped early because this PC reached its limit.".into() } else { "Larger worlds do not fit on this graphics card.".into() };
        }
        self.mode = Mode::Done;
        self.save();
    }
    fn verdict(&self) -> String {
        match self.results.iter().filter(|r| r.passed()).max_by_key(|r| r.creatures) {
            Some(r) => format!("{} creatures at 60 fps", thousands(r.creatures)),
            None => "Below 60 fps in every world".into(),
        }
    }
    fn report(&self) -> String {
        let g = self.gfx.as_ref().unwrap();
        let mut s = format!(
            "NexEvolution speed test {}\nResult: {}\nGraphics: {}\nWindow: {} x {}, {:?}\n\n",
            env!("CARGO_PKG_VERSION"),
            self.verdict(),
            g.card,
            g.config.width,
            g.config.height,
            g.config.present_mode
        );
        s += "creatures  body parts  avg fps  1% low  world speed  sim half-step ms  draw ms  memory MB  60 fps?\n";
        for r in &self.results {
            s += &format!(
                "{:>9}  {:>10}  {:>7.1}  {:>6.1}  {:>10.0}%  {:>16.2}  {:>7.2}  {:>9.0}  {}\n",
                r.creatures,
                r.parts,
                r.fps,
                r.low,
                r.speed * 100.0,
                r.sim_ms,
                r.draw_ms,
                r.memory_mb,
                if r.passed() { "yes" } else { "no" }
            );
        }
        s + &self.note + "\n"
    }
    fn save(&mut self) {
        let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("speedtest-result.txt")));
        let places = [self.args.out.clone(), beside, Some(std::env::temp_dir().join("speedtest-result.txt"))];
        let text = self.report();
        self.saved = places.into_iter().flatten().find(|p| std::fs::write(p, &text).is_ok());
    }

    /// The test looks at the whole world, dives in, then stays close.
    fn test_camera(&mut self, t: f64) {
        let fit = self.fit(self.world.as_ref().unwrap());
        let k = ((t / self.args.seconds - 0.35) / 0.4).clamp(0.0, 1.0) as f32;
        let k = k * k * (3.0 - 2.0 * k);
        self.view.zoom = fit * (22.0 / fit).powf(k);
        self.view.goal = self.view.zoom;
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f64();
        self.last = now;
        self.fps += (1.0 / dt.max(1e-4) - self.fps) * 0.05;

        if self.mode == Mode::Test {
            let t = self.stage_start.elapsed().as_secs_f64();
            if t > self.args.seconds + WARMUP {
                self.finish_stage();
                if self.mode == Mode::Done && self.args.auto {
                    print!("{}", self.report());
                }
                return;
            }
            self.test_camera((t - WARMUP).max(0.0));
            if t > WARMUP {
                self.measure.frames.push(dt);
            }
        } else {
            self.view.zoom *= (self.view.goal / self.view.zoom).powf(1.0 - (-12.0 * dt as f32).exp());
        }
        if self.args.auto && self.mode == Mode::Done {
            event_loop.exit();
            return;
        }

        // Advance the world in real time. A PC that can't keep up slows the world, not the picture.
        let mut halves = 0;
        let mut dropped = 0.0;
        if !self.paused {
            self.owed += dt;
            self.since_step += dt;
            while self.owed >= HALF_STEP && halves < 2 {
                let g = self.gfx.as_ref().unwrap();
                if self.world.as_mut().unwrap().half_step(&g.device, &g.queue, &g.pipes, halves) {
                    self.since_step = self.owed - HALF_STEP;
                }
                self.owed -= HALF_STEP;
                halves += 1;
            }
            if self.owed > HALF_STEP {
                dropped = self.owed - HALF_STEP;
                self.owed = HALF_STEP;
            }
        }
        let measuring = self.mode == Mode::Test && self.stage_start.elapsed().as_secs_f64() > WARMUP;
        if measuring {
            self.measure.ran += halves as f64 * HALF_STEP;
            self.measure.wanted += halves as f64 * HALF_STEP + dropped;
        }

        let g = self.gfx.as_mut().unwrap();
        let target = match g.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) => t,
            wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                drop(t);
                g.surface.configure(&g.device, &g.config);
                return;
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                g.surface.configure(&g.device, &g.config);
                return;
            }
            _ => return,
        };
        let input = g.egui_state.take_egui_input(&g.window);
        let ctx = g.egui.clone();
        let out = ctx.run_ui(input, |ui| self.ui(ui.ctx()));
        let g = self.gfx.as_mut().unwrap();
        g.egui_state.handle_platform_output(&g.window, out.platform_output);
        let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
        // A button may have replaced the world, so it is fetched only now.
        let Some(world) = self.world.as_mut() else { return };

        let view = target.texture.create_view(&Default::default());
        let mut enc = g.device.create_command_encoder(&Default::default());
        let cam = Camera {
            center: self.view.center,
            zoom: self.view.zoom,
            alpha: (self.since_step / (2.0 * HALF_STEP)).clamp(0.0, 1.0) as f32,
            screen: [g.config.width as f32, g.config.height as f32],
            time: self.began.elapsed().as_secs_f32(),
            ..bytemuck::Zeroable::zeroed()
        };
        world.draw(&g.queue, &mut enc, &g.pipes, &view, &g.depth, cam);
        for (id, deltas) in &out.textures_delta.set {
            for delta in deltas {
                g.egui_render.update_texture(&g.device, &g.queue, *id, delta);
            }
        }
        let desc = egui_wgpu::ScreenDescriptor { size_in_pixels: [g.config.width, g.config.height], pixels_per_point: out.pixels_per_point };
        let extra = g.egui_render.update_buffers(&g.device, &g.queue, &mut enc, &jobs, &desc);
        {
            let mut pass = enc
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("menus"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            g.egui_render.render(&mut pass, &jobs, &desc);
        }
        for id in &out.textures_delta.free {
            g.egui_render.free_texture(id);
        }
        let slot = world.end_frame(&mut enc, halves);
        g.queue.submit(extra.into_iter().chain([enc.finish()]));
        world.after_submit(slot);
        g.window.pre_present_notify();
        g.queue.present(target);
        let _ = g.device.poll(wgpu::PollType::Poll);
        for t in world.collect_times() {
            if measuring {
                self.measure.draw_ms += t.draw_ms;
                self.measure.draw_n += 1;
                self.measure.sim_ms += t.sim_ms;
                self.measure.sim_n += t.half_steps;
            }
        }
    }

    fn ui(&mut self, ctx: &egui::Context) {
        let panel = egui::Frame::new().fill(Color32::from_rgba_unmultiplied(8, 18, 28, 225)).corner_radius(14).inner_margin(22);
        let teal = Color32::from_rgb(110, 225, 205);
        let button = |t: &str| egui::Button::new(RichText::new(t).size(17.0).strong().color(Color32::from_rgb(5, 30, 32))).fill(teal).min_size([190.0, 42.0].into());
        let plain = |t: &str| egui::Button::new(RichText::new(t).size(16.0)).min_size([150.0, 42.0].into());
        match self.mode {
            Mode::Start => {
                egui::Area::new(egui::Id::unique("start")).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                    panel.show(ui, |ui| {
                        ui.set_max_width(470.0);
                        ui.label(RichText::new("NexEvolution speed test").size(28.0).strong().color(Color32::WHITE));
                        ui.add_space(6.0);
                        ui.label(RichText::new(format!("How many living creatures can this PC run at 60 fps? Takes about {:.0} seconds.", self.args.stages.len() as f64 * (self.args.seconds + WARMUP))).size(16.0));
                        ui.add_space(10.0);
                        let g = self.gfx.as_ref().unwrap();
                        ui.label(RichText::new(&g.card).size(13.0).color(Color32::GRAY));
                        if g.integrated {
                            ui.label(RichText::new("This is not a dedicated graphics card, so results will be low.").size(14.0).color(Color32::from_rgb(255, 190, 90)));
                        }
                        ui.label(RichText::new("Plug in the charger and close other games first.").size(14.0));
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            if ui.add(button("Start test")).clicked() {
                                self.begin_test();
                            }
                            if ui.add(plain("Just look around")).clicked() {
                                self.mode = Mode::Explore;
                            }
                        });
                    });
                });
            }
            Mode::Test => {
                let w = self.world.as_ref().unwrap();
                let t = self.stage_start.elapsed().as_secs_f64() / (self.args.seconds + WARMUP);
                egui::Area::new(egui::Id::unique("test")).anchor(egui::Align2::CENTER_TOP, [0.0, 18.0]).show(ctx, |ui| {
                    panel.inner_margin(14).show(ui, |ui| {
                        ui.set_max_width(400.0);
                        ui.label(RichText::new(format!("World {} of {}: {} creatures", self.stage + 1, self.args.stages.len(), thousands(w.creatures))).size(18.0).strong().color(Color32::WHITE));
                        ui.label(RichText::new(format!("{:.0} fps, {} body parts", self.fps, thousands(w.parts))).size(15.0));
                        ui.add(egui::ProgressBar::new(t as f32).fill(teal).desired_height(6.0));
                    });
                });
            }
            Mode::Done => {
                egui::Area::new(egui::Id::unique("done")).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                    panel.show(ui, |ui| {
                        ui.label(RichText::new(self.verdict()).size(28.0).strong().color(teal));
                        ui.add_space(8.0);
                        egui::Grid::new("table").num_columns(6).spacing([26.0, 8.0]).show(ui, |ui| {
                            for h in ["Creatures", "Body parts", "Average fps", "Slowest 1%", "World speed", "60 fps?"] {
                                ui.label(RichText::new(h).size(14.0).color(Color32::GRAY));
                            }
                            ui.end_row();
                            for r in &self.results {
                                for v in [thousands(r.creatures), thousands(r.parts), format!("{:.0}", r.fps), format!("{:.0}", r.low), format!("{:.0}%", r.speed * 100.0)] {
                                    ui.label(RichText::new(v).size(16.0));
                                }
                                let (t, c) = if r.passed() { ("Yes", teal) } else { ("No", Color32::from_rgb(255, 150, 120)) };
                                ui.label(RichText::new(t).size(16.0).strong().color(c));
                                ui.end_row();
                            }
                        });
                        if !self.note.is_empty() {
                            ui.label(RichText::new(&self.note).size(14.0));
                        }
                        if let Some(p) = &self.saved {
                            ui.label(RichText::new(format!("Saved to {}", p.display())).size(12.0).color(Color32::GRAY));
                        }
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if ui.add(button("Copy results")).clicked() {
                                ui.ctx().copy_text(self.report());
                            }
                            if ui.add(plain("Look around")).clicked() {
                                self.mode = Mode::Explore;
                            }
                            if ui.add(plain("Test again")).clicked() {
                                self.begin_test();
                            }
                        });
                    });
                });
            }
            Mode::Explore => {
                let mut load = None;
                egui::Area::new(egui::Id::unique("explore")).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -18.0]).show(ctx, |ui| {
                    panel.inner_margin(12).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.add(plain(if self.paused { "Play" } else { "Pause" })).clicked() {
                                self.paused = !self.paused;
                            }
                            egui::ComboBox::from_id_salt("size").width(190.0).selected_text(RichText::new(format!("{} creatures", thousands(self.pick.0))).size(16.0)).show_ui(ui, |ui| {
                                for s in STAGES {
                                    let ok = World::largest_buffer(s.0, s.1) <= self.gfx.as_ref().unwrap().max_buffer;
                                    if ok && ui.selectable_value(&mut self.pick, s, RichText::new(thousands(s.0)).size(16.0)).clicked() {
                                        load = Some(s);
                                    }
                                }
                            });
                            if ui.add(plain("Start test")).clicked() {
                                self.begin_test();
                            }
                            ui.label(RichText::new(format!("{:.0} fps", self.fps)).size(16.0).strong().color(teal));
                            ui.label(RichText::new("Scroll to zoom, drag to move").size(14.0).color(Color32::GRAY));
                        });
                    });
                });
                if let Some((c, p)) = load {
                    self.load(c, p);
                }
            }
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        let mut attrs = Window::default_attributes().with_title("NexEvolution speed test").with_inner_size(winit::dpi::LogicalSize::new(1280.0, 720.0));
        if !self.args.windowed {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let gfx = event_loop.create_window(attrs).map_err(|e| e.to_string()).and_then(|w| pollster::block_on(Gfx::new(Arc::new(w), event_loop)));
        match gfx {
            Ok(g) => self.gfx = Some(g),
            Err(e) => {
                let p = std::env::temp_dir().join("speedtest-error.txt");
                let _ = std::fs::write(&p, &e);
                eprintln!("{e}");
                event_loop.exit();
                return;
            }
        }
        if self.args.auto {
            self.begin_test();
        } else {
            self.load(self.pick.0, self.pick.1);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(g) = self.gfx.as_mut() else { return };
        let used = g.egui_state.on_window_event(&g.window, &event).consumed;
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(s) if s.width > 0 && s.height > 0 => {
                g.config.width = s.width;
                g.config.height = s.height;
                g.surface.configure(&g.device, &g.config);
                g.depth = depth_view(&g.device, s.width, s.height);
            }
            WindowEvent::KeyboardInput { event: k, .. } if k.state == ElementState::Pressed && !k.repeat => match k.physical_key {
                PhysicalKey::Code(KeyCode::Escape) => event_loop.exit(),
                PhysicalKey::Code(KeyCode::Space) if self.mode == Mode::Explore => self.paused = !self.paused,
                PhysicalKey::Code(KeyCode::F11) => {
                    let full = g.window.fullscreen().is_some();
                    g.window.set_fullscreen((!full).then_some(Fullscreen::Borderless(None)));
                }
                _ => {}
            },
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => self.dragging = state == ElementState::Pressed && !used,
            WindowEvent::CursorMoved { position, .. } => {
                if self.dragging && self.mode == Mode::Explore {
                    self.view.center[0] -= (position.x - self.cursor.x) as f32 / self.view.zoom;
                    self.view.center[1] -= (position.y - self.cursor.y) as f32 / self.view.zoom;
                }
                self.cursor = position;
            }
            WindowEvent::MouseWheel { delta, .. } if !used && self.mode == Mode::Explore => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                };
                let old = self.view.goal;
                self.view.goal = (old * 1.25f32.powf(d)).clamp(0.1, 400.0);
                // Zoom toward the mouse.
                let k = 1.0 / old - 1.0 / self.view.goal;
                self.view.center[0] += (self.cursor.x as f32 - g.config.width as f32 / 2.0) * k;
                self.view.center[1] += (self.cursor.y as f32 - g.config.height as f32 / 2.0) * k;
            }
            WindowEvent::RedrawRequested => self.frame(event_loop),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(g) = &self.gfx {
            g.window.request_redraw();
        }
    }
}

fn main() {
    let args = parse_args();
    let event_loop = EventLoop::new().expect("window system");
    event_loop.set_control_flow(ControlFlow::Poll);
    let now = Instant::now();
    let mut app = App {
        args,
        gfx: None,
        world: None,
        mode: Mode::Start,
        stage: 0,
        stage_start: now,
        results: vec![],
        note: String::new(),
        measure: Measure::default(),
        view: View { center: [0.0; 2], zoom: 1.0, goal: 1.0 },
        last: now,
        owed: 0.0,
        since_step: 0.0,
        paused: false,
        dragging: false,
        cursor: PhysicalPosition::new(0.0, 0.0),
        began: now,
        pick: STAGES[1],
        fps: 60.0,
        saved: None,
    };
    event_loop.run_app(&mut app).expect("event loop");
}
