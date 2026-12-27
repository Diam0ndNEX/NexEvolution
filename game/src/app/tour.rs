//! Walks through every screen in both languages and saves a picture of each, to check the menus.
use super::*;
use crate::god::{Act, Cells};
use crate::ui::palette::{set_palette, Palette};

#[derive(Default)]
pub struct Tour {
    step: usize,
    /// Pictures drawn of this step so far.
    drawn: u32,
    /// When this step began. Some screens fade in by the clock.
    began: Option<Instant>,
    target: Option<wgpu::Texture>,
}

const STEPS: [&str; 117] = [
    "main-menu", "new-world", "new-landmarks", "new-wonders", "new-shape", "type-code", "own-pick", "division", "world", "chosen", "powers", "species", "one-species", "ways", "counters", "events", "until", "sky", "menu", "keys", "find", "moment", "narrator", "hint", "red-green", "maps", "map-food", "map-currents", "map-wind", "map-salt", "map-methane", "map-hydrogen", "camera-menu", "rules", "stained", "dark-field", "x-ray", "documentary", "filming", "wheel", "brush", "shape-sea", "gene-bank", "cell-life", "cell-body", "cell-flow", "cell-parts", "cell-brain", "cell-ideas", "cell-shape", "cell-skin", "cell-moving", "cell-eating", "cell-defence", "cell-sight", "cell-inside", "cell-hardy", "cell-children", "genes-changed", "cell-stained", "cell-senses", "cell-peek", "book-species", "library", "library-typed", "library-shelf", "library-parts", "library-album", "library-light", "book-evolution", "book-web", "atlas", "atlas-two", "book-stories", "book-compare", "book-traits", "stats-large", "stats-births", "stats-causes", "stats-ways", "stats-size", "stats-air", "stats-weather", "stats-world", "stats-buoys", "stats-old", "stats-late", "book-records", "book-finds", "book-bets", "book-race", "pet", "book-pet", "film-start", "film-later", "film-saved", "poster", "newspaper", "newspaper-first", "overnight", "asleep", "night-title", "night-sea", "night-change", "night-pet", "night-news", "night-end", "history", "history-earlier", "family-tree", "story-over", "fossil", "book-gone", "away", "main-menu-again", "your-worlds", "settings",
];
/// Pictures until everything has faded in and all answers of the card have arrived.
const SETTLE: u32 = 14;

impl App {
    /// Draws one picture of the walk.
    pub(super) fn tour(&mut self, mut t: Tour, alpha: f32, event_loop: &ActiveEventLoop) {
        // With the word "Deutsch" in `--only`, German comes first.
        let german = (t.step >= STEPS.len()) != self.options.only.contains("Deutsch");
        let Some(name) = STEPS.get(t.step % STEPS.len()).filter(|_| t.step < STEPS.len() * 2) else {
            event_loop.exit();
            return;
        };
        let dir = self.options.tour.clone().unwrap();
        if t.drawn == 0 {
            set_german(german);
            if t.step == STEPS.len() {
                // It was said in the other language.
                self.menus.note = None;
            }
            self.stand(name);
            t.began = Some(Instant::now());
        }
        if self.next.is_none() {
            // Nothing waits for a fade here.
            self.since = Instant::now().checked_sub(Duration::from_secs(9)).unwrap_or(self.since);
        }
        if *name == "cell-body" || *name == "chosen" || *name == "cell-life" {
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
        self.print_pages(alpha, event_loop);
        let g = self.gfx.as_ref().unwrap();
        let _ = g.device.poll(wgpu::PollType::wait_indefinitely());
        t.drawn += 1;
        // With `--only`, the walk hurries through all other screens. Several words are parted by commas.
        let wanted = self.options.only.split(',').any(|w| name.contains(w));
        if !wanted && t.drawn >= 3 && self.next.is_none() {
            // Behind the last wanted screen there is nothing to hurry through.
            let n = STEPS.len();
            let more = STEPS[t.step % n..].iter().any(|s| self.options.only.split(',').any(|w| s.contains(w)));
            // The book needs nothing of the screens before it but the world.
            let here = t.step % n;
            let book = STEPS.iter().position(|s| *s == "book-species").unwrap_or(0);
            let skip = *name == "chosen" && !STEPS[here..book].iter().any(|s| self.options.only.split(',').any(|w| s.contains(w)));
            (t.step, t.drawn) = (if skip { t.step - here + book } else if more { t.step + 1 } else { (t.step / n + 1) * n }, 0);
        } else if t.drawn >= SETTLE && t.began.is_some_and(|b| b.elapsed().as_secs_f32() > 1.5) && self.next.is_none() {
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

    /// The living species with the most ancestors.
    fn newest(&self) -> usize {
        let tree = &self.live.as_ref().unwrap().world.tree;
        let deep = |mut n: usize| {
            let mut d = 0;
            while let Some(p) = tree.real_parent(n) {
                (n, d) = (p, d + 1);
            }
            d
        };
        (0..tree.lines.len()).filter(|n| tree.lines[*n].now > 0).max_by_key(|n| deep(*n)).unwrap_or(0)
    }

    /// Gives a young world a long line of ancestors, so that there is a film to show.
    fn grow_line(&mut self) {
        let live = self.live.as_mut().unwrap();
        let first = crate::species::founders(3, Start::Early)[0].genes;
        let last = crate::species::founders(3, Start::Full)[2].genes;
        let age = live.world.age();
        let (tree, tale) = (&mut live.world.tree, &mut live.world.tale);
        const NAMES: [&str; 6] = ["Mirothrix", "Mirothrix alba", "Mirothrix velox", "Auremorpha", "Auremorpha robusta", "Auremorpha lucens"];
        for (n, name) in NAMES.into_iter().enumerate() {
            let parent = if n == 0 { crate::tree::NONE } else { tree.lines.len() as u32 - if n == 5 { 2 } else { 1 } };
            let mut l = crate::tree::Line::new(name, first.toward(&last, n as f32 / 5.0), parent, crate::tree::NONE, age * n as f64 / 8.0);
            (l.peak, l.now) = (90 + 40 * n as u32, 30 * n as u32 + 12);
            tree.lines.push(l);
            tale.folks.push(tale.folks[0].clone());
        }
    }

    /// Adopts a cell and gives it a life worth telling.
    fn grow_pet(&mut self) {
        use crate::tale::{Kin, ATE, EATEN, SPLIT};
        let live = self.live.as_mut().unwrap();
        let queue = &self.gfx.as_ref().unwrap().queue;
        let Some(life) = live.world.tale.lives.last().cloned() else { return };
        live.world.adopt(queue, life.clone(), "Momo".into(), None);
        live.world.adopt(queue, life, "Pip".into(), Some("Momo".into()));
        let Some(p) = &mut live.world.tale.pet else { return };
        let moment = |age: f64, what, who, times| crate::tale::Moment { age, what, who, times };
        p.life.over = false;
        p.life.moments.extend([moment(260.0, ATE, Some(0), 3), moment(410.0, SPLIT, None, 1), moment(655.0, SPLIT, None, 1), moment(700.0, ATE, Some(1), 1), moment(910.0, SPLIT, None, 1)]);
        for number in 1..=3 {
            let mut life = p.life.clone();
            life.moments = if number == 1 { vec![moment(600.0, EATEN, Some(1), 1)] } else { vec![moment(890.0, SPLIT, None, 1); 3 - number] };
            life.over = number == 1;
            p.kin.push(Kin { number: number as u32, life });
        }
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
            "new-landmarks" => {
                self.show(Page::New);
                self.menus.side = nature::Side::Lands;
            }
            "new-wonders" => {
                self.show(Page::New);
                self.menus.side = nature::Side::Wonders;
            }
            "new-shape" => {
                self.show(Page::New);
                self.menus.side = nature::Side::Shape;
            }
            "type-code" => self.menus.typed = Some("7K2M-9".into()),
            "own-pick" => {
                self.menus.typed = None;
                self.plan = Start::Pick(0x0fff_f3ff);
                self.menus.picking = true;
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
                self.stand("look for one");
                self.mark_here();
                (self.goal, self.zoom) = (26.0, 26.0);
                let l = self.live.as_mut().unwrap();
                (l.selected, l.looked_at) = (None, None);
                self.follow = false;
                self.mark_here();
            }
            "narrator" => {
                self.menus.moment = None;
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
            "shape-sea" => {
                self.menus.brush = Some(powers::Brush::new(powers::Hand::Sea(crate::shape::Shape::Rock)));
                for x in 0..12 {
                    self.cursor = PhysicalPosition::new(500.0 + 40.0 * x as f64, 420.0 + 6.0 * (x as f64 - 5.0).powi(2));
                    self.paint_life();
                }
                self.menus.brush = Some(powers::Brush::new(powers::Hand::Sea(crate::shape::Shape::Vent)));
                self.cursor = PhysicalPosition::new(700.0, 620.0);
                self.paint_life();
            }
            "maps" => {
                set_palette(Palette::Species);
                self.menus.note = None;
                (self.menus.map, self.menus.hud.drawer) = (3, Some(sea::Drawer::View));
            }
            "map-currents" => (self.menus.map, self.menus.hud.drawer) = (13, None),
            "map-wind" => (self.menus.map, self.menus.hud.drawer) = (14, None),
            "map-salt" => (self.menus.map, self.menus.hud.drawer) = (15, None),
            "map-methane" => (self.menus.map, self.menus.hud.drawer) = (19, None),
            "map-hydrogen" => (self.menus.map, self.menus.hud.drawer) = (29, None),
            "map-food" => (self.menus.map, self.menus.hud.drawer) = (1, None),
            "rules" => {
                self.menus.hud.drawer = Some(sea::Drawer::Rules);
                let l = self.live.as_mut().unwrap();
                let mut r = crate::rules::Rules { mutation: Some(0.55), food: 2.0, warm: 4.0, ..Default::default() };
                r.set_events(l.world.age(), 2);
                l.world.rule(r, l.now.as_ref());
            }
            "camera-menu" => (self.menus.map, self.menus.hud.drawer) = (0, Some(sea::Drawer::Camera)),
            "stained" => {
                self.menus.hud.drawer = None;
                self.menus.lens = crate::view::Lens::Stained;
            }
            "dark-field" => self.menus.lens = crate::view::Lens::DarkField,
            "x-ray" => self.menus.lens = crate::view::Lens::XRay,
            "documentary" => {
                self.menus.lens = Default::default();
                self.start_documentary();
                self.paused = true;
            }
            "cell-stained" => self.menus.lens = crate::view::Lens::Stained,
            "gene-bank" => self.show(Page::Bank),
            "filming" => {
                self.stop_documentary();
                self.record(None);
            }
            "wheel" => {
                self.stop_recording();
                self.menus.wheel = Some(egui::pos2(900.0, 520.0));
                self.menus.hud.probe = Some((self.center, None));
            }
            "cell-life" | "look for one" => {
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
            "chosen" => {
                let l = self.live.as_ref().unwrap();
                if let Some(Some(n)) = l.look.as_ref().map(|c| c.pick(crate::census::Pick::Largest).copied()) {
                    self.visit(n.slot, n.seed, 30.0);
                    self.follow = true;
                }
            }
            "powers" => self.menus.hud.drawer = Some(sea::Drawer::Powers),
            "species" => (self.menus.hud.drawer, self.menus.hud.life) = (Some(sea::Drawer::Life), 0),
            "one-species" => self.menus.hud.line = Some(self.newest()),
            "ways" => (self.menus.hud.life, self.menus.hud.line) = (1, None),
            "counters" => {
                // Two buoys that measure the water from here on.
                let size = self.live.as_ref().unwrap().world.size;
                for x in [0.4, 0.55] {
                    self.mark_place([size[0] * x, size[1] * 0.08], self.goal);
                }
                self.menus.hud.life = 2
            }
            "events" => self.menus.hud.drawer = Some(sea::Drawer::Story),
            "until" => (self.menus.hud.drawer, self.menus.hud.over) = (None, Some(sea::Over::Until)),
            "sky" => self.menus.hud.over = Some(sea::Over::Sky),
            "menu" => self.menus.hud.over = Some(sea::Over::Menu),
            "keys" => self.menus.hud.over = Some(sea::Over::Keys),
            "find" => {
                self.menus.hud.over = Some(sea::Over::Find);
                self.menus.hud.find = find::Find::typed("sa");
            }
            "moment" => {
                self.menus.hud.over = None;
                self.menus.moment = Some(self.moments.len() / 3);
            }
            "cell-body" => self.menus.tab = 1,
            "cell-flow" => self.menus.body.show(1),
            "cell-parts" => {
                self.menus.body = Default::default();
                self.menus.organelle = 0;
            }
            "cell-brain" => self.menus.tab = 2,
            "cell-ideas" => {
                self.menus.tab = 3;
                self.menus.change.group = 0;
                self.keep_genes();
            }
            "cell-shape" => self.menus.change.group = 1,
            "cell-skin" => self.menus.change.group = 2,
            "cell-moving" => self.menus.change.group = 3,
            "cell-eating" => self.menus.change.group = 4,
            "cell-defence" => self.menus.change.group = 5,
            "cell-sight" => self.menus.change.group = 6,
            "cell-inside" => self.menus.change.group = 7,
            "cell-hardy" => self.menus.change.group = 8,
            "cell-children" => self.menus.change.group = 9,
            "genes-changed" => {
                self.menus.change.group = 5;
                if let Some(l) = &self.live.as_ref().unwrap().looked_at {
                    let mut g = l.genes.tidy();
                    g.taste = 0.9;
                    g.spikes = 0.8;
                    g.form[0] = 0.7;
                    g.hue = 0.7;
                    self.menus.wish = Some((l.cell.seed, g));
                }
            }
            "cell-senses" => {
                self.menus.wish = None;
                self.menus.lens = Default::default();
                self.menus.tab = 0;
                self.toggle_senses();
                self.menus.sense.as_mut().unwrap().peek = 0.0;
            }
            "cell-peek" => self.menus.sense.as_mut().unwrap().open = true,
            "book-species" => {
                self.menus.book.tab = book::Tab::Species;
                self.show(Page::Book);
            }
            "library" => {
                self.menus.library.forget();
                self.menus.library.search = Default::default();
                self.open_library();
                self.show(Page::Book);
            }
            "library-typed" => self.menus.library.search.text = if crate::lang::german() { "Pflanzen oder Weidegänger mit Stacheln" } else { "plants or grazers with spikes" }.into(),
            "library-shelf" => {
                let live = self.live.as_mut().unwrap();
                let alive: Vec<u32> = (0..live.world.tree.lines.len() as u32).filter(|n| live.world.tree.lines[*n as usize].now > 0).collect();
                live.world.tale.shelves = vec![crate::library::Shelf { name: String::new(), lines: alive.iter().copied().step_by(3).collect() }, crate::library::Shelf { name: tr("Took in a lodger").into(), lines: alive.iter().copied().take(4).collect() }];
                self.menus.library.search = crate::library::Search { shelf: Some(0), gone: true, ..Default::default() };
            }
            "library-parts" => self.menus.library.room = library::Room::Parts,
            "library-album" => self.menus.library.room = library::Room::Album,
            "library-light" => {
                let spikes = crate::library::traits().iter().position(|t| t.name == "Spikes").unwrap();
                self.show_in_world(crate::library::Search { picked: vec![(spikes, true)], ..Default::default() });
                self.show(Page::World);
            }
            "book-web" => {
                self.menus.library.spot = None;
                self.menus.book.tab = book::Tab::Web;
                self.show(Page::Book);
            }
            "atlas" => {
                self.menus.library.spot = None;
                self.menus.book.tab = book::Tab::Atlas;
                self.show(Page::Book);
            }
            "atlas-two" => self.menus.atlas.with = Some(1),
            "book-evolution" => {
                self.menus.library.spot = None;
                self.menus.book.tab = book::Tab::Evolution;
                self.show(Page::Book);
            }
            "book-compare" => self.menus.book.tab = book::Tab::Compare,
            "book-traits" => {
                self.menus.library.spot = None;
                self.menus.book.tab = book::Tab::Traits;
                self.show(Page::Book);
            }
            "stats-large" => {
                self.menus.book.board.open = Some("Births and deaths");
                self.cursor = PhysicalPosition::new(1100.0, 600.0);
            }
            "stats-births" => (self.menus.book.board.open, self.menus.book.board.topic) = (None, crate::ledger::TURNOVER),
            "stats-causes" => self.menus.book.board.open = Some("What cells die of"),
            "stats-ways" => (self.menus.book.board.open, self.menus.book.board.topic) = (None, crate::ledger::WAYS),
            "stats-size" => self.menus.book.board.open = Some("Size"),
            "stats-air" => (self.menus.book.board.open, self.menus.book.board.topic) = (None, crate::ledger::WATER),
            "stats-weather" => (self.menus.book.board.open, self.menus.book.board.topic) = (None, crate::ledger::WEATHER),
            "stats-buoys" => (self.menus.book.board.open, self.menus.book.board.topic) = (None, crate::ledger::BUOYED),
            "stats-world" => (self.menus.book.board.open, self.menus.book.board.topic) = (None, crate::ledger::PLANET),
            // A world from before most of the numbers were kept.
            "stats-old" => {
                self.menus.book.board.topic = 0;
                let l = self.live.as_mut().unwrap();
                let age = l.world.age();
                l.world.tale.ledger.whole.forget(age * 0.8);
            }
            "stats-late" => self.menus.book.board.late = true,
            "book-records" => self.menus.book.tab = book::Tab::Records,
            "book-finds" => self.menus.book.tab = book::Tab::Finds,
            "book-bets" => {
                self.menus.book.tab = book::Tab::Bets;
                self.menus.book.goal = 2;
                self.menus.book.guess = (0..self.live.as_ref().unwrap().world.tree.lines.len()).find(|n| self.live.as_ref().unwrap().world.tree.lines[*n].now > 0);
            }
            "book-race" => {
                let tale = &mut self.live.as_mut().unwrap().world.tale;
                let field = vec![(0, 300, 420), (1, 200, 260), (2, 340, 130), (3, 60, 0)];
                tale.bet = Some(crate::tale::Bet { line: 1, field, since: 0.0, until: None, from: 0.0, goal: 10 });
            }
            "pet" => {
                self.grow_pet();
                self.show(Page::World);
            }
            "book-pet" => {
                self.menus.book.tab = book::Tab::Pet;
                self.show(Page::Book);
            }
            "film-start" => {
                self.grow_line();
                self.open_film(self.newest());
            }
            "film-later" => self.play_to(0.62),
            "poster" => {
                self.stop_film();
                self.menus.poster = self.newest();
                self.menus.print = true;
                self.show(Page::Poster);
            }
            "newspaper" => {
                self.menus.print = true;
                self.open_paper();
                self.show(Page::Paper);
            }
            "overnight" => self.show(Page::Night),
            "asleep" => {
                self.begin_night(8);
                // A very short night, but long enough for a film in the morning.
                for _ in 0..36 {
                    let (g, l) = (self.gfx.as_ref().unwrap(), self.live.as_mut().unwrap());
                    l.world.steps(&g.device, &g.queue, &g.life, 5, 8.0);
                    let _ = g.device.poll(wgpu::PollType::wait_indefinitely());
                    self.listen();
                    self.hurry_night();
                    self.watch_over();
                }
            }
            "night-title" => {
                self.end_night();
                self.show(Page::Morning);
                self.menus.morning.as_mut().unwrap().play_to(0.06);
            }
            "night-sea" => self.menus.morning.as_mut().unwrap().show_part(|s| s == crate::night::Scene::Sea, 0.6),
            "night-change" => self.menus.morning.as_mut().unwrap().show_part(|s| matches!(s, crate::night::Scene::Change(_)), 0.8),
            "night-pet" => self.menus.morning.as_mut().unwrap().show_part(|s| s == crate::night::Scene::Pet, 0.8),
            "night-news" => self.menus.morning.as_mut().unwrap().show_part(|s| s == crate::night::Scene::News, 0.5),
            "night-end" => {
                self.menus.morning.as_mut().unwrap().play_to(1.0);
                self.paused = true;
            }
            "newspaper-first" => self.leaf(-1000),
            "book-stories" => self.menus.book.tab = book::Tab::Stories,
            "film-saved" => {
                self.menus.evolution.as_mut().unwrap().play_from_start();
                self.record_evolution();
            }
            "history" => {
                self.show(Page::Past);
                // This world is too young to have had any ages.
                if let Some(l) = &mut self.live {
                    let end = l.world.age();
                    l.ages = [(17, 0.0, 0.1), (13, 0.1, 0.34), (4, 0.34, 0.5), (2, 0.5, 0.8), (15, 0.8, 1.0)].map(|(kind, from, to)| crate::ages::Age { from: from * end, to: to * end, kind, nth: 0 }).to_vec();
                }
            }
            "history-earlier" => self.menus.moment = Some(self.moments.len() / 3),
            "family-tree" => self.show(Page::Tree),
            "story-over" => {
                // A disaster, so that there are endings to tell.
                let live = self.live.as_mut().unwrap();
                let (half, high) = (live.world.size[0] / 2.0, live.world.size[1]);
                for n in 0..3 {
                    self.act(Act::Remove(Cells::Around { at: [half * n as f32 * 0.6, high * 0.2], radius: half * 0.3 }));
                }
                for _ in 0..6 {
                    let (g, l) = (self.gfx.as_ref().unwrap(), self.live.as_mut().unwrap());
                    l.world.steps(&g.device, &g.queue, &g.life, 5, 1.0);
                    for _ in 0..2 {
                        let _ = self.gfx.as_ref().unwrap().device.poll(wgpu::PollType::wait_indefinitely());
                        self.listen();
                    }
                }
                self.menus.book.tab = book::Tab::Stories;
                self.menus.book.life = Some(0);
                self.show(Page::Book);
            }
            "fossil" => {
                self.show(Page::World);
                let w = &self.live.as_ref().unwrap().world;
                let all = crate::fossils::fossils(&w.tree, &w.land, w.water_size()[0] as usize, w.age());
                if let Some(f) = all.first() {
                    (self.follow, self.center, self.goal, self.zoom) = (false, f.at, 22.0, 22.0);
                }
            }
            "book-gone" => {
                self.show(Page::Book);
                self.menus.book.tab = book::Tab::Species;
                (self.menus.book.gone, self.menus.book.line) = (true, None);
            }
            "away" => {
                self.show(Page::World);
                if let Some(m) = &mut self.mark {
                    m.at = Instant::now().checked_sub(Duration::from_secs(4000)).unwrap_or(m.at);
                    m.age = 1.0;
                }
                self.touched();
            }
            "main-menu-again" => {
                self.menus.note = None;
                self.show(Page::Menu);
            }
            "your-worlds" => self.show(Page::Worlds),
            "settings" => self.show(Page::Settings),
            _ => {}
        }
    }
}
