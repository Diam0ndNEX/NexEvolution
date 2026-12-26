//! A race of today's cells against their first ancestor, to see whether evolution made them better: both start in equal numbers
//! in a small new sea with the same climate, among the first cells of the other kinds. Nobody changes there.
use crate::species::{founders, instincts, Genes};
use crate::tree::{Tree, NONE};
use crate::world::{LifePipelines, Recipe, World};

/// One round proves little, because luck is large among few cells.
pub const ROUNDS: usize = 3;
const SCALE: u32 = 5000;
/// Seconds of one round, and those between two looks.
pub const LONG: f64 = 240.0;
const LOOK: f64 = 5.0;
const STRIDE: f32 = 8.0;

/// Genes and the brain that a cell was born with.
#[derive(Clone)]
pub struct Runner {
    pub genes: Genes,
    pub brain: Vec<u32>,
}
/// How many of the first cells and of today's there are, with the time.
pub type Look = (f64, [u32; 2]);

pub struct Race {
    /// The species as the player knows them: the ancestor and today's.
    pub names: [String; 2],
    pub kind: usize,
    runners: [Runner; 2],
    recipe: Recipe,
    world: Option<Box<World>>,
    looked: f64,
    pub rounds: Vec<Vec<Look>>,
}

/// The first cell of a family as it was: the genes in the tree, and the brain that this kind began with.
pub fn first(tree: &Tree, line: usize, recipe: &Recipe) -> (usize, Runner) {
    let mut n = line;
    while tree.lines[n].parent != NONE {
        n = tree.lines[n].parent as usize;
    }
    let genes = tree.lines[n].genes;
    let like = |g: &Genes| g.want == genes.want && g.size == genes.size;
    let brain = founders(recipe.seed, recipe.start).into_iter().find(|f| like(&f.genes)).map_or(instincts(genes.kind).to_vec(), |f| f.links);
    (n, Runner { genes, brain: brain.iter().map(|l| l[0]).collect() })
}

/// The share of today's cells, measured by how many both had at the start.
pub fn share(start: [u32; 2], now: [u32; 2]) -> Option<f32> {
    let [a, b] = [0, 1].map(|n| now[n] as f32 / start[n].max(1) as f32);
    (a + b > 0.0).then(|| b / (a + b))
}

impl Race {
    pub fn new(names: [String; 2], runners: [Runner; 2], recipe: Recipe) -> Self {
        let recipe = Recipe { scale: SCALE, one_cell: false, mutation: 0.0, ..recipe };
        Self { names, kind: runners[0].genes.kind as usize % 4, runners, recipe, world: None, looked: 0.0, rounds: Vec::new() }
    }
    pub fn over(&self) -> bool {
        self.rounds.len() == ROUNDS && self.world.is_none()
    }
    /// How far it is, from 0 to 1.
    pub fn done(&self) -> f32 {
        let now = self.rounds.last().and_then(|r| r.last()).map_or(0.0, |l| l.0 / LONG).min(1.0);
        ((self.rounds.len().max(1) - 1) as f64 + now) as f32 / ROUNDS as f32
    }
    /// Which share of both belonged to today's cells at the end of each round. None where both died out.
    pub fn shares(&self) -> Vec<Option<f32>> {
        let whole = self.rounds.len() - self.world.is_some() as usize;
        self.rounds[..whole].iter().map(|r| r.last().and_then(|l| share(r[0].1, l.1))).collect()
    }
    /// Goes on by up to `n` long steps. The caller doesn't have to wait for the card.
    pub fn run(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, n: u32) {
        if self.over() {
            return;
        }
        let round = self.rounds.len();
        let Some(w) = &mut self.world else {
            let seed = self.recipe.seed.wrapping_add(round as u32 * 7919);
            // The two share the places that the first cells of their kind would have, turn by turn.
            let mut all = founders(seed, self.recipe.start);
            if all.iter().filter(|f| f.genes.kind as usize % 4 == self.kind).count() % 2 == 1 {
                let last = all.iter().rposition(|f| f.genes.kind as usize % 4 == self.kind).unwrap();
                all.remove(last);
            }
            let mut turn = round;
            for f in all.iter_mut().filter(|f| f.genes.kind as usize % 4 == self.kind) {
                let r = &self.runners[turn % 2];
                (f.genes, f.links) = (Genes { home: -1.0, ..r.genes }, r.brain.iter().map(|b| [*b, 0]).collect());
                f.name = ["first", "today"][turn % 2].into();
                turn += 1;
            }
            self.world = Some(Box::new(World::with(device, queue, p, Recipe { seed, ..self.recipe }, all)));
            self.looked = 0.0;
            self.rounds.push(Vec::new());
            return;
        };
        if w.stats(queue).is_some() {
            let mut now = [0; 2];
            for n in 0..w.tree.lines.len() {
                let mut root = n;
                while w.tree.lines[root].parent != NONE {
                    root = w.tree.lines[root].parent as usize;
                }
                if let Some(i) = ["first", "today"].iter().position(|t| w.tree.lines[root].name() == *t) {
                    now[i] += w.tree.lines[n].now;
                }
            }
            let age = self.looked;
            self.rounds.last_mut().unwrap().push((age, now));
            if age >= LONG || now[0] + now[1] == 0 {
                self.world = None;
                return;
            }
        }
        if w.age() - self.looked >= LOOK {
            if w.ask_stats(device, queue, p, None) {
                self.looked = w.age();
            }
        } else {
            w.steps(device, queue, p, n, STRIDE);
        }
    }
}
