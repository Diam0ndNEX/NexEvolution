//! Fossils: species that died out leave an imprint in the rock. The longer ago that was, the deeper it lies.
use crate::map::ROCK;
use crate::tree::Tree;

/// Only the most common species of their time are found again.
const MOST: usize = 60;
/// From how many patches below the seabed to how many.
const DEPTH: [f32; 2] = [5.0, 42.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fossil {
    /// The species in the tree.
    pub line: usize,
    /// Where it lies, in units of the world.
    pub at: [f32; 2],
    pub angle: f32,
    /// Half its length.
    pub size: f32,
}

/// All imprints in rock that is `w` patches wide.
pub fn fossils(tree: &Tree, ground: &[u32], w: usize, age: f64) -> Vec<Fossil> {
    let h = ground.len() / w;
    let mut gone: Vec<usize> = (0..tree.lines.len()).filter(|n| !tree.lines[*n].alive() && tree.lines[*n].notable()).collect();
    gone.sort_by_key(|n| std::cmp::Reverse(tree.lines[*n].peak));
    let mut all: Vec<Fossil> = Vec::new();
    for line in gone.into_iter().take(MOST) {
        let l = &tree.lines[line];
        // Its own place, which stays the same for as long as the rock does.
        let mut luck = l.born.to_bits() as u32 ^ (line as u32).wrapping_mul(2654435761);
        let mut roll = || {
            luck = luck.wrapping_mul(747796405).wrapping_add(2891336453);
            let v = (luck >> ((luck >> 28) + 4) ^ luck).wrapping_mul(277803737);
            ((v >> 22) ^ v) as f32 / u32::MAX as f32
        };
        let old = ((age - l.ended) / age.max(1.0)).clamp(0.0, 1.0) as f32;
        let deep = DEPTH[0] + (DEPTH[1] - DEPTH[0]) * old;
        let size = 3.0 + 3.5 * (l.genes.size / 900.0).clamp(0.0, 1.0);
        for _ in 0..12 {
            let x = (roll() * w as f32) as usize % w;
            let (level, angle) = (roll(), (roll() - 0.5) * 2.4);
            let solid = |x: usize, y: usize| y < h && ground[y * w + x % w] & ROCK != 0;
            // One of the floors in this column.
            let floors: Vec<usize> = (3..h).filter(|y| solid(x, *y) && !solid(x, y - 1)).collect();
            let Some(top) = floors.get((level * floors.len() as f32) as usize) else { continue };
            let y = top + deep as usize;
            let r = (size / 2.0).ceil() as usize + 1;
            let inside = y >= r && (0..=2 * r).all(|j| solid(x + w - r, y - r + j) && solid(x + r, y - r + j) && solid(x, y - r + j));
            let at = [x as f32 * 2.0 + 1.0, y as f32 * 2.0 + 1.0];
            if inside && all.iter().all(|f| (f.at[0] - at[0]).hypot(f.at[1] - at[1]) > 18.0) {
                all.push(Fossil { line, at, angle, size });
                break;
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::{Line, NONE};

    #[test]
    fn old_species_lie_deeper() {
        let (w, h) = (200usize, 100usize);
        let ground: Vec<u32> = (0..w * h).map(|i| if i / w >= 40 { ROCK } else { 0 }).collect();
        let genes = crate::species::founders(1, crate::species::Start::Full)[0].genes;
        let mut tree = Tree::default();
        for n in 0..5 {
            let mut l = Line::new(&format!("Old{n}"), genes, NONE, NONE, n as f64);
            (l.ended, l.peak) = (if n == 4 { -1.0 } else { 100.0 + 200.0 * n as f64 }, 500);
            tree.lines.push(l);
        }
        let all = fossils(&tree, &ground, w, 1000.0);
        assert_eq!(all, fossils(&tree, &ground, w, 1000.0));
        assert_eq!(all.len(), 4, "the one that lives has none");
        for n in 0..3 {
            let depth = |n: usize| all.iter().find(|f| f.line == n).unwrap().at[1];
            assert!(depth(n) > depth(n + 1));
        }
        assert!(all.iter().all(|f| ground[(f.at[1] / 2.0) as usize * w + (f.at[0] / 2.0) as usize] & ROCK != 0));
    }
}
