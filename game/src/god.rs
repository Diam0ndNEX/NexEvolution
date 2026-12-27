//! What the player can do to living cells: heal them, change their genes, let them have children,
//! copy them, take them away and put new ones into the water.
use crate::{
    species::{instincts, Genes, LINKS},
    world::{Cell, LifePipelines, World},
};

/// One cell, as it was last seen. If another one lives in its place by now, nothing happens to that one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Who {
    pub slot: u32,
    pub seed: u32,
    /// The slot of its species.
    pub species: u32,
}
impl Who {
    pub fn new(slot: u32, cell: &Cell) -> Self {
        Self { slot, seed: cell.seed, species: cell.species }
    }
}

/// Which cells are meant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cells {
    One(Who),
    /// Everyone whose middle is within `radius` of this place.
    Around { at: [f32; 2], radius: f32 },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Full health and energy, without poison. Old cells become young again.
    Heal(Cells),
    /// They divide right away, whether they are ready or not.
    Breed(Cells),
    /// Rays change their genes, each cell in its own way, and break some of its DNA.
    Evolve(Cells),
    /// Lightning: whoever is close dies, the others are shaken and stunned.
    Shock(Cells),
    /// They all shut themselves in as cysts and rest.
    Sleep(Cells),
    /// They die, and all their matter goes back into the water.
    Remove(Cells),
    /// New genes. The cell rebuilds itself after them by and by, as its old parts wear out.
    Edit(Who, Genes),
    /// The same for every living cell of its species.
    Reform(Who, Genes),
    /// New links for its brain, as `Closeup::brain` holds them.
    Rewire(Who, Vec<u32>),
    /// Puts copies of a cell within `radius` of a place, with its genes and everything it has learned.
    Copy { who: Who, at: [f32; 2], radius: f32, count: u32 },
    /// Puts new cells with these genes within `radius` of a place. `parent` is the line in the tree
    /// of life that they come from, if they do. Without a `brain`, they get the instincts of their kind.
    Place { genes: Genes, brain: Vec<u32>, parent: Option<usize>, at: [f32; 2], radius: f32, count: u32 },
    /// The same for descendants of this line in the tree of life, but the cells take what they are made of from the water.
    Hatch { genes: Genes, line: usize, at: [f32; 2], radius: f32, count: u32 },
}
/// Most cells that one act can add.
pub const MOST: u32 = 800;
/// Numbers before the links in the shader's `tray`.
pub const TRAY_HEAD: usize = 4 + size_of::<Genes>() / 8;

impl World {
    /// Copies and placed cells bring new matter into the world. Nothing else here does.
    pub fn act(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, act: Act) {
        let mut tray = vec![[0u32; 2]; TRAY_HEAD + LINKS];
        let place = |tray: &mut [[u32; 2]], at: [f32; 2], radius: f32, count: u32| {
            tray[2] = at.map(f32::to_bits);
            tray[3] = [radius.max(0.0).to_bits(), count.min(MOST)];
        };
        let who = |tray: &mut [[u32; 2]], w: Who| (tray[0][1], tray[1]) = (w.slot, [w.seed, w.species]);
        let whole = matches!(act, Act::Reform(..));
        let (op, new) = match act {
            Act::Heal(c) | Act::Breed(c) | Act::Remove(c) | Act::Evolve(c) | Act::Shock(c) | Act::Sleep(c) => {
                match c {
                    Cells::One(w) => who(&mut tray, w),
                    Cells::Around { at, radius } => {
                        tray[0][1] = u32::MAX;
                        place(&mut tray, at, radius, 0);
                    }
                }
                let op = match act {
                    Act::Heal(_) => 1,
                    Act::Breed(_) => 2,
                    Act::Evolve(_) => 9,
                    Act::Shock(_) => 10,
                    Act::Sleep(_) => 11,
                    _ => 3,
                };
                (op, false)
            }
            Act::Edit(w, genes) | Act::Reform(w, genes) => {
                let genes = genes.tidy();
                let parent = self.tree.lines.iter().position(|l| l.slot == w.species);
                let species = self.settle(queue, &genes, parent);
                who(&mut tray, Who { species: species.unwrap_or(w.species), ..w });
                if whole {
                    (tray[0][1], tray[1][0]) = (u32::MAX - 1, w.species);
                }
                write_genes(&mut tray, &genes);
                (4, false)
            }
            Act::Rewire(w, brain) => {
                who(&mut tray, w);
                tray[TRAY_HEAD..].iter_mut().zip(&brain).for_each(|(t, b)| *t = [*b, 0]);
                (8, false)
            }
            Act::Copy { who: w, at, radius, count } => {
                who(&mut tray, w);
                place(&mut tray, at, radius, count);
                (5, true)
            }
            Act::Place { genes, brain, parent, at, radius, count } => {
                let genes = genes.tidy();
                let Some(species) = self.settle(queue, &genes, parent) else { return };
                tray[1][1] = species;
                place(&mut tray, at, radius, count);
                write_genes(&mut tray, &genes);
                write_brain(&mut tray, &genes, &brain);
                (6, true)
            }
            Act::Hatch { genes, line, at, radius, count } => {
                let genes = genes.tidy();
                let Some(species) = self.settle(queue, &genes, Some(line)) else { return };
                (tray[0][1], tray[1][1]) = (1, species);
                place(&mut tray, at, radius, count);
                write_genes(&mut tray, &genes);
                write_brain(&mut tray, &genes, &[]);
                (6, true)
            }
        };
        tray[0][0] = op;
        self.run_act(device, queue, p, &tray, new);
    }
}

fn write_brain(tray: &mut [[u32; 2]], genes: &Genes, brain: &[u32]) {
    if brain.len() == LINKS {
        tray[TRAY_HEAD..].iter_mut().zip(brain).for_each(|(t, b)| *t = [*b, 0]);
    } else {
        tray[TRAY_HEAD..].copy_from_slice(&instincts(genes.kind));
    }
}

fn write_genes(tray: &mut [[u32; 2]], genes: &Genes) {
    tray[4..TRAY_HEAD].copy_from_slice(bytemuck::cast_slice(bytemuck::bytes_of(genes)));
}
