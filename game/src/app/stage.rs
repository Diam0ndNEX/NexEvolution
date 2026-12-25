//! The living cell behind the main menu.
use super::Gfx;
use crate::map::MapPlan;
use crate::pictures::grown;
use crate::species::{Kind, Start};
use crate::view::{Camera, Part, View};
use crate::world::{Cell, Recipe, World, BALANCE};
use egui::{pos2, vec2, Pos2};

/// Seconds the division takes that begins a new world.
pub const SPLIT: f32 = 2.6;

/// It lies so that its tail does not cross the name of the game.
const ANGLE: f32 = -0.63;

pub struct Stage {
    /// A small sea in which time stands still, with one cell in it.
    world: World,
    view: View,
    cell: Cell,
    /// Its parts, seen from its middle and measured in its radius.
    parts: Vec<Part>,
    /// Where it is on the screen and how large, in points.
    at: Pos2,
    radius: f32,
    /// When it began to divide.
    split: Option<f32>,
    last: f32,
}
impl Stage {
    pub fn new(g: &Gfx) -> Self {
        let recipe = Recipe { scale: 2000, one_cell: false, start: Start::Full, map: MapPlan { wild: crate::nature::Wild::Off, ..MapPlan::classic([crate::map::Wish::Any; 6]) }, seed: 1, balance: BALANCE, mutation: 0.0 };
        let world = World::new(&g.device, &g.queue, &g.life, recipe);
        let n = world.tree.lines.iter().enumerate().filter(|l| l.1.genes.kind == Kind::Plant as u32).nth(1).map_or(0, |l| l.0);
        let cell = grown(&world.tree.lines[n], n as u32, 7 * 7919, [world.size[0] * 0.5, world.size[1] * 0.2], ANGLE, 0.95);
        let mut all = vec![Cell::default(); world.capacity() as usize];
        all[0] = cell;
        g.queue.write_buffer(&world.cells, 0, bytemuck::cast_slice(&all));
        world.give_genes(&g.queue, &[cell]);
        let size = vec2(g.config.width as f32, g.config.height as f32) / g.point();
        let view = View::new(&g.device, &g.view, &world);
        view.alive.set(true);
        Self { view, world, cell, parts: Vec::new(), at: Self::home(size), radius: 360.0, split: None, last: 0.0 }
    }
    fn home(size: egui::Vec2) -> Pos2 {
        pos2(size.x - 552.0, size.y / 2.0 + 20.0)
    }
    pub fn divide(&mut self, time: f32) {
        self.split = Some(time);
    }
    /// How far the division is, from 0 to 1.
    pub fn divided(&self, time: f32) -> f32 {
        self.split.map_or(0.0, |t| ((time - t) / SPLIT).clamp(0.0, 1.0))
    }
    pub fn rest(&mut self) {
        self.split = None;
    }

    /// The part of this kind that is nearest to a place, with its size.
    pub fn part(&self, kind: u32, from: Pos2) -> Option<(Pos2, f32)> {
        let near = |p: &Pos2| p.distance_sq(from);
        self.parts.iter().filter(|p| p.kind == kind && p.fade > 0.5).map(|p| (self.at + vec2(p.at[0], p.at[1]) * self.radius, p.size * self.radius)).min_by(|a, b| near(&a.0).total_cmp(&near(&b.0)))
    }
    /// Where the tail begins.
    pub fn tail(&self) -> Pos2 {
        self.at - vec2(self.cell.angle.cos(), self.cell.angle.sin()) * self.radius * 0.99
    }

    /// Returns whether an answer about its parts is on its way.
    pub fn draw(&mut self, g: &Gfx, enc: &mut wgpu::CommandEncoder, out: &wgpu::TextureView, time: f32) -> bool {
        let point = g.point();
        let size = vec2(g.config.width as f32, g.config.height as f32) / point;
        let k = 1.0 - (-(time - self.last).clamp(0.0, 0.1) * 3.0).exp();
        self.last = time;
        let (at, radius) = if self.split.is_some() { (size.to_pos2() / 2.0, 290.0) } else { (Self::home(size), 360.0) };
        self.at += (at - self.at) * k;
        self.radius += (radius - self.radius) * k;
        self.cell.angle = ANGLE + 0.035 * (time * 0.23).sin();
        let t = self.divided(time);
        self.cell.divide = if self.split.is_some() { 0.08 + 0.9 * t } else { 0.0 };
        self.cell.dna = if self.split.is_some() { 48 } else { 24 };
        g.queue.write_buffer(&self.world.cells, 0, bytemuck::bytes_of(&self.cell));
        let zoom = self.radius * point / self.cell.radius;
        let off = (size.to_pos2() / 2.0 - self.at) * point / zoom;
        let cam = Camera {
            center: [self.cell.pos[0] + off.x, self.cell.pos[1] + off.y],
            zoom,
            alpha: 1.0,
            screen: [g.config.width as f32, g.config.height as f32],
            time: time + 3.0,
            selected: u32::MAX,
            focus: 0,
            day: 1.0,
            ..bytemuck::Zeroable::zeroed()
        };
        self.view.draw(&g.queue, enc, &g.view, &g.screen, &self.world, cam, false, out);
        self.view.ask(enc)
    }
    pub fn listen(&mut self) {
        self.view.listen(0);
        self.hear();
    }
    /// Takes in where the parts were, once that has arrived.
    pub fn hear(&mut self) {
        if let Some((_, parts)) = self.view.focus() {
            self.parts = parts;
        }
    }
}
