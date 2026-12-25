//! Walks through every screen in both languages and saves a picture of each, to check the menus.
use super::*;
use crate::ui::palette::{set_palette, Palette};

#[derive(Default)]
pub struct Tour {
    step: usize,
    /// Pictures drawn of this step so far.
    drawn: u32,
    target: Option<wgpu::Texture>,
}

const STEPS: [&str; 29] = [
    "main-menu", "new-world", "type-code", "own-pick", "challenges", "division", "world", "world-counts", "narrator", "hint", "maps", "map-food", "red-green", "goal", "wheel", "brush", "gene-bank", "cell-life", "cell-organelles", "cell-chemistry", "cell-genes", "genes-changed", "history", "history-earlier", "family-tree", "away", "main-menu-again", "your-worlds", "settings",
];
/// Pictures until everything has faded in and all answers of the card have arrived.
const SETTLE: u32 = 14;

impl App {
    /// Draws one picture of the walk.
    pub(super) fn tour(&mut self, mut t: Tour, alpha: f32, event_loop: &ActiveEventLoop) {
        let german = t.step >= STEPS.len();
        let Some(name) = STEPS.get(t.step % STEPS.len()).filter(|_| t.step < STEPS.len() * 2) else {
            event_loop.exit();
            return;
        };
        let dir = self.options.tour.clone().unwrap();
        if t.drawn == 0 {
            set_german(german);
            self.stand(name);
        }
        if self.next.is_none() {
            // Nothing waits for a fade here.
            self.since = Instant::now().checked_sub(Duration::from_secs(9)).unwrap_or(self.since);
        }
        if *name == "cell-organelles" || *name == "cell-life" {
            self.zoom = self.goal;
        }
        let g = self.gfx.as_ref().unwrap();
        let target = t.target.get_or_insert_with(|| {
            g.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("tour"),
                size: wgpu::Extent3d { width: g.config.width, height: g.config.height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: g.config.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
        });
        let (target, view) = (target.clone(), target.create_view(&Default::default()));
        self.draw(&view, alpha, event_loop);
        let g = self.gfx.as_ref().unwrap();
        let _ = g.device.poll(wgpu::PollType::wait_indefinitely());
        t.drawn += 1;
        if t.drawn >= SETTLE && self.next.is_none() {
            let mut enc = g.device.create_command_encoder(&Default::default());
            let mut shot = Shot::new(&g.device, &mut enc, &target, 0);
            g.queue.submit([enc.finish()]);
            shot.start();
            let _ = g.device.poll(wgpu::PollType::wait_indefinitely());
            let path = dir.join(format!("{:02}-{name}-{}.png", t.step % STEPS.len() + 1, if german { "de" } else { "en" }));
            if let Err(e) = shot.write(&path) {
                crate::report_error(&e.to_string());
            }
            println!("{}", path.display());
            (t.step, t.drawn) = (t.step + 1, 0);
        }
        self.tour = Some(t);
    }

    /// Whether this cell is the one that was clicked, and no newer click waits for its answer.
    fn held_by(&self, slot: u32) -> bool {
        self.live.as_ref().is_some_and(|l| l.selected.is_some_and(|s| s.0 == slot))
    }

    /// Goes to one screen and puts something worth seeing there.
    fn stand(&mut self, name: &str) {
        self.menus.wheel = None;
        self.recap = None;
        match name {
            "main-menu" => {
                self.menus.guide.step = story::HINTS;
                self.leave();
                self.show(Page::Menu);
            }
            "new-world" => {
                self.show(Page::New);
                self.menus.seeds = vec![1];
            }
            "type-code" => self.menus.typed = Some("7K2M-9".into()),
            "own-pick" => {
                self.menus.typed = None;
                self.plan = Start::Pick(0x0fff_f3ff);
                self.menus.picking = true;
            }
            "challenges" => {
                let _ = crate::challenge::record(&self.home, 0, 512.0);
                self.show(Page::Challenges);
            }
            "division" => {
                self.plan = Start::Full;
                self.show(Page::Split);
            }
            "world" => {
                self.leave();
                self.menus.draft = None;
                let g = self.gfx.as_ref().unwrap();
                let world = World::new(&g.device, &g.queue, &g.life, self.recipe());
                self.enter(world, None);
                self.live.as_mut().unwrap().folder = Some(save::new_folder(&self.home));
                for n in 1..=self.options.warm / 40 {
                    let (g, l) = (self.gfx.as_ref().unwrap(), self.live.as_mut().unwrap());
                    l.world.steps(&g.device, &g.queue, &g.life, 5, 8.0);
                    let _ = g.device.poll(wgpu::PollType::wait_indefinitely());
                    self.listen();
                    let _ = self.gfx.as_ref().unwrap().device.poll(wgpu::PollType::wait_indefinitely());
                    self.listen();
                    if n % 12 == 0 {
                        self.save();
                        self.finish_saving();
                    }
                }
                self.paused = true;
                self.speed = 16;
                self.menus.alerts = watch::Alerts::All;
                self.menus.told = self.menus.told.saturating_sub(3);
                self.show(Page::World);
                self.stand("find");
                (self.goal, self.zoom) = (26.0, 26.0);
                let l = self.live.as_mut().unwrap();
                (l.selected, l.looked_at) = (None, None);
            }
            "narrator" => {
                // It only speaks while time runs.
                (self.paused, self.speed) = (false, 1);
                (self.menus.narrator, self.menus.listen_at) = Default::default();
            }
            "hint" => {
                (self.paused, self.speed) = (true, 16);
                self.menus.guide.step = 4;
            }
            "red-green" => {
                self.menus.map = 0;
                self.menus.guide.step = story::HINTS;
                set_palette(Palette::RedGreen);
            }
            "brush" => {
                self.menus.brush = Some(powers::Brush::new(powers::Hand::Heal));
                self.cursor = PhysicalPosition::new(700.0, 420.0);
                self.paint_life();
            }
            "maps" => (self.menus.map, self.menus.maps) = (3, true),
            "map-food" => (self.menus.map, self.menus.maps) = (1, false),
            "gene-bank" => self.show(Page::Bank),
            "goal" => {
                set_palette(Palette::Species);
                self.menus.note = None;
                self.live.as_mut().unwrap().trial = Some(goals::Trial::new(3, false));
            }
            "wheel" => {
                self.live.as_mut().unwrap().trial = None;
                self.menus.wheel = Some(egui::pos2(800.0, 480.0));
            }
            "cell-life" | "find" => {
                // Try one place after another until there is a cell.
                let size = self.live.as_ref().unwrap().world.size;
                let mut dice = crate::species::Dice(5);
                for n in 0..9000 {
                    if n % 8 == 0 {
                        self.click = Some([dice.roll() * size[0], dice.roll() * size[1] * 0.3]);
                    }
                    self.listen();
                    let _ = self.gfx.as_ref().unwrap().device.poll(wgpu::PollType::wait_indefinitely());
                    if let Some(l) = &self.live.as_ref().unwrap().looked_at {
                        if l.genes.kind == 1 && l.cell.radius > 0.7 && self.held_by(l.slot) {
                            self.center = l.cell.pos;
                            self.click = None;
                            break;
                        }
                    }
                }
                if name == "cell-life" {
                    self.menus.tab = 0;
                    self.show(Page::Cell);
                }
            }
            "cell-organelles" => self.menus.tab = 1,
            "cell-chemistry" => self.menus.tab = 2,
            "cell-genes" => {
                self.menus.tab = 3;
                self.keep_genes();
            }
            "genes-changed" => {
                if let Some(l) = &self.live.as_ref().unwrap().looked_at {
                    let mut g = l.genes.tidy();
                    g.taste = 0.9;
                    g.hue = 0.7;
                    self.menus.wish = Some((l.cell.seed, g));
                }
            }
            "history" => self.show(Page::Past),
            "history-earlier" => self.menus.moment = Some(self.moments.len() / 3),
            "family-tree" => self.show(Page::Tree),
            "away" => {
                self.show(Page::World);
                if let Some(m) = &mut self.mark {
                    m.at = Instant::now().checked_sub(Duration::from_secs(4000)).unwrap_or(m.at);
                    m.age = 1.0;
                }
                self.touched();
            }
            "main-menu-again" => self.show(Page::Menu),
            "your-worlds" => self.show(Page::Worlds),
            "settings" => self.show(Page::Settings),
            _ => {}
        }
    }
}
