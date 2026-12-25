//! Living portraits: one cell alone in a quiet sea, drawn by the same shaders as the world, for the pages of the menus.
use super::Gfx;
use crate::map::MapPlan;
use crate::pictures::grown;
use crate::species::{Genes, Start};
use crate::tree::{Line, NONE};
use crate::ui::{faint, way, Kit, BONE};
use crate::view::{Camera, Screen, View};
use crate::world::{Cell, Recipe, World, BALANCE};
use egui::{pos2, vec2, Color32, Mesh, Pos2, Shape};
use std::f32::consts::TAU;

const SIZE: u32 = 1200;

pub struct Portrait {
    /// A small sea in which time stands still.
    world: World,
    view: View,
    screen: Screen,
    target: wgpu::TextureView,
    pub id: egui::TextureId,
    cell: Cell,
    shown: Option<(u32, Genes)>,
    /// How large the cell is in the picture. 1 fills it well.
    pub scale: f32,
    /// Somebody looks at it in this picture.
    wanted: bool,
}
impl Portrait {
    pub fn new(g: &mut Gfx) -> Self {
        let recipe = Recipe { scale: 1000, one_cell: false, start: Start::Full, map: MapPlan::default(), seed: 1, balance: BALANCE, mutation: 0.0 };
        let world = World::new(&g.device, &g.queue, &g.life, recipe);
        let view = View::new(&g.device, &g.view, &world);
        view.alive.set(true);
        let target = g
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("portrait"),
                size: wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: g.config.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let id = g.egui_render.register_native_texture(&g.device, &target, wgpu::FilterMode::Linear);
        Self { screen: Screen::new(&g.device, &g.view, SIZE, SIZE), world, view, target, id, cell: Cell::default(), shown: None, scale: 1.0, wanted: false }
    }

    /// Shows a grown cell with these genes. The seed decides how its parts lie.
    pub fn sit(&mut self, g: &Gfx, genes: Genes, seed: u32) {
        self.wanted = true;
        if self.shown == Some((seed, genes)) {
            return;
        }
        let first = self.shown.replace((seed, genes)).is_none();
        let line = Line::new("", genes, NONE, 0, 0.0);
        self.cell = grown(&line, 0, seed.wrapping_mul(7919) | 1, [self.world.size[0] * 0.5, self.world.size[1] * 0.2], -0.5, 0.95);
        self.world.tree.lines[0].genes = genes;
        if first {
            // Nobody else lives here.
            let mut all = vec![Cell::default(); self.world.capacity() as usize];
            all[0] = self.cell;
            g.queue.write_buffer(&self.world.cells, 0, bytemuck::cast_slice(&all));
        }
        self.world.give_genes(&g.queue, &[self.cell]);
    }

    /// Draws it, if one of the menus asked for it.
    pub fn draw(&mut self, g: &Gfx, enc: &mut wgpu::CommandEncoder, time: f32) {
        if !std::mem::take(&mut self.wanted) {
            return;
        }
        self.cell.angle = -0.5 + 0.05 * (time * 0.23).sin();
        g.queue.write_buffer(&self.world.cells, 0, bytemuck::bytes_of(&self.cell));
        let cam = Camera {
            center: self.cell.pos,
            zoom: SIZE as f32 * 0.31 * self.scale / self.cell.radius,
            alpha: 1.0,
            screen: [SIZE as f32; 2],
            time: time + 3.0,
            selected: u32::MAX,
            focus: u32::MAX,
            ..bytemuck::Zeroable::zeroed()
        };
        self.view.draw(&g.queue, enc, &g.view, &self.screen, &self.world, cam, false, &self.target);
    }

    /// Puts the picture into a round window with a soft edge.
    pub fn show(&self, k: &Kit, at: Pos2, r: f32) {
        self.float(k, at, r, 0.9);
        k.ring(at, r * 0.985, 1.5, faint(BONE, 0.35));
    }
    /// The picture without a window: it fades out from this share of its radius on.
    pub fn float(&self, k: &Kit, at: Pos2, r: f32, edge: f32) {
        const N: u32 = 96;
        let mut m = Mesh::with_texture(self.id);
        let seen = k.opacity();
        let mut point = |p: Pos2, f: egui::Vec2, a: f32| m.vertices.push(egui::epaint::Vertex { pos: p, uv: pos2(0.5, 0.5) + f * 0.5, color: Color32::WHITE.gamma_multiply(a * seen) });
        point(at, vec2(0.0, 0.0), 1.0);
        for (size, a) in [(edge, 1.0), (1.0, 0.0)] {
            for i in 0..N {
                let d = way(i as f32 / N as f32 * TAU);
                point(at + d * r * size, d * size, a);
            }
        }
        for i in 0..N {
            let j = (i + 1) % N;
            m.indices.extend([0, 1 + i, 1 + j, 1 + i, 1 + N + i, 1 + N + j, 1 + i, 1 + N + j, 1 + j]);
        }
        // The painter fades everything by itself, except the colours of a mesh.
        k.ui.painter().add(Shape::mesh(m));
    }
}
