//! What selection does: which genes the cells had that divided, and which those had that died, and of what. The card adds this
//! up, see `tally` in life.wgsl. From it follows why a gene spreads. Older numbers fade, because the sea changes.
use crate::species::Genes;
use crate::tale::{ENDS, GENE_COUNT, S_GREW, S_PICK, S_PICK_SQUARE, S_PICK_SUM};
use serde::{Deserialize, Serialize};

/// World seconds in which what was counted loses half its weight, for the genes and for the curves.
const HALF: f64 = 1500.0;
const HALF_LATELY: f64 = 150.0;
/// The ways a life can end. The first is no death.
pub const DIVIDED: usize = 0;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pick {
    /// How many lives ended in each way, for each kind.
    ends: Vec<f32>,
    /// The sums of all genes for each of these, and the sums of squares for each kind.
    sums: Vec<f32>,
    squares: Vec<f32>,
    /// For each kind how many divided lately, the sum of their ages and of the energy that they had spent.
    grew: [f64; 12],
    age: f64,
    #[serde(skip)]
    before: Vec<u32>,
}
/// Why a gene spreads or gets lost.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Why {
    /// Its place in `Genes`, counted in numbers of 4 bytes.
    pub gene: usize,
    /// How much more often cells divide instead of dying that have clearly more of it than the average, from -1 up.
    pub gain: f32,
    /// How sure that is: how many times larger than chance.
    pub sure: f32,
    /// The way to end that makes the largest part of the difference.
    pub end: usize,
}
impl Pick {
    pub fn hear(&mut self, age: f64, v: &[u32]) {
        let now = &v[S_PICK..S_GREW + 12];
        self.before.resize(now.len(), 0);
        self.ends.resize(4 * ENDS, 0.0);
        self.sums.resize(4 * ENDS * GENE_COUNT, 0.0);
        self.squares.resize(4 * GENE_COUNT, 0.0);
        let past = (age - self.age).max(0.0);
        self.age = age;
        let (fade, quick) = (0.5f64.powf(past / HALF) as f32, 0.5f64.powf(past / HALF_LATELY));
        let mut more = now.iter().zip(&mut self.before).map(|(n, b)| n.wrapping_sub(std::mem::replace(b, *n)));
        let fine = |k: usize| if k < 24 { 65536.0 } else { 4096.0 };
        let finer = |k: usize| if k < 24 { 1048576.0 } else { 4096.0 };
        // Four digits are enough, and keep the file small.
        let short = |x: f32| if x.abs() < 1e-4 { 0.0 } else { x };
        self.ends.iter_mut().zip(&mut more).for_each(|(e, m)| *e = short(*e * fade + m as f32));
        self.sums.iter_mut().zip(&mut more).enumerate().for_each(|(n, (e, m))| *e = short(*e * fade + m as f32 / fine(n % GENE_COUNT)));
        self.squares.iter_mut().zip(&mut more).enumerate().for_each(|(n, (e, m))| *e = short(*e * fade + m as f32 / finer(n % GENE_COUNT)));
        self.grew.iter_mut().zip(&mut more).for_each(|(e, m)| *e = *e * quick + m as f64);
        debug_assert_eq!(S_PICK_SUM - S_PICK, 4 * ENDS);
        debug_assert_eq!(S_PICK_SQUARE - S_PICK_SUM, 4 * ENDS * GENE_COUNT);
    }
    /// How many lives of this kind it knows about.
    pub fn lives(&self, kind: usize) -> f32 {
        self.ends.get(kind * ENDS..(kind + 1) * ENDS).map_or(0.0, |e| e.iter().sum())
    }
    /// Seconds that a kind lives until it divides, and the energy that it spends for each part of its body, lately.
    pub fn growth(&self, kind: usize) -> Option<[f64; 2]> {
        let g = &self.grew[kind * 3..][..3];
        (g[0] >= 20.0).then(|| [g[1] / g[0], g[2] / 16.0 / g[0]])
    }
    /// What each gene does for one kind of life right now, the surest first.
    pub fn why(&self, kind: usize) -> Vec<Why> {
        if self.sums.len() < 4 * ENDS * GENE_COUNT {
            return Vec::new();
        }
        let n = &self.ends[kind * ENDS..][..ENDS];
        let (grown, died) = (n[DIVIDED], n[1..].iter().sum::<f32>());
        if grown < 200.0 || died < 200.0 {
            return Vec::new();
        }
        let sum = |end: usize, k: usize| self.sums[(kind * ENDS + end) * GENE_COUNT + k];
        let mut all: Vec<Why> = (0..GENE_COUNT)
            .filter_map(|k| {
                let (a, b) = (sum(DIVIDED, k) / grown, (1..ENDS).map(|e| sum(e, k)).sum::<f32>() / died);
                let mean = (a * grown + b * died) / (grown + died);
                let spread = (self.squares[kind * GENE_COUNT + k] / (grown + died) - mean * mean).max(0.0).sqrt();
                // Where all have the same, there is nothing to choose from.
                if spread < 0.002 || spread < 0.03 * mean {
                    return None;
                }
                let gain = (a - b) / spread;
                let sure = gain / (1.0 / grown + 1.0 / died).sqrt();
                // Those who died of this had less of it, or more if it does harm.
                let end = (1..ENDS).max_by(|x, y| {
                    let part = |e: usize| (a * n[e] - sum(e, k)) * gain.signum();
                    part(*x).total_cmp(&part(*y))
                })?;
                Some(Why { gene: k, gain: gain.clamp(-2.0, 2.0).exp() - 1.0, sure: sure.abs(), end })
            })
            .filter(|w| w.sure > 4.0 && w.gain.abs() > 0.04)
            .collect();
        all.sort_by(|a, b| b.sure.total_cmp(&a.sure));
        all
    }
    /// What gives a species an edge over its ancestor: the gene, and whether it has more or less of it.
    pub fn edge(&self, was: &Genes, now: &Genes) -> Option<(Why, bool)> {
        let (a, b): (&[f32], &[f32]) = (bytemuck::cast_slice(bytemuck::bytes_of(was)), bytemuck::cast_slice(bytemuck::bytes_of(now)));
        let all = self.why(now.kind as usize % 4).into_iter().filter_map(|w| {
            let step = match w.gene {
                24 | 26 => (b[w.gene] - a[w.gene]) / 500.0,
                _ => (b[w.gene] - a[w.gene]) * if w.gene < 24 { 6.0 } else { 1.0 },
            };
            let good = step * w.gain;
            (step.abs() > 0.05 && good > 0.0).then_some((good, w, step > 0.0))
        });
        all.max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, w, more)| (w, more))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tale::S_ROWS;

    #[test]
    fn a_gene_that_saves_lives_is_found() {
        let mut v = vec![0u32; S_ROWS];
        let mut p = Pick::default();
        let mut d = crate::species::Dice(5);
        // Plants with thick walls (gene 1) are eaten less often. Gene 2 does nothing.
        for _ in 0..4000 {
            let (wall, other) = (0.2 * d.roll(), 0.2 * d.roll());
            let end = if d.roll() < 0.3 + 2.0 * wall { 0 } else if d.roll() < 0.8 { 1 } else { 2 };
            v[S_PICK + end] += 1;
            for (k, x) in [(1, wall), (2, other)] {
                let at = S_PICK_SUM + end * GENE_COUNT + k;
                v[at] = v[at].wrapping_add((x * 65536.0) as u32);
                v[S_PICK_SQUARE + k] = v[S_PICK_SQUARE + k].wrapping_add((x * x * 1048576.0) as u32);
            }
        }
        p.hear(10.0, &v);
        let why = p.why(0);
        assert_eq!((why.len(), why[0].gene, why[0].end), (1, 1, 1), "{why:?}");
        assert!(why[0].gain > 0.3);
        // The same counts again say nothing new, and it survives a save.
        p.hear(11.0, &v);
        assert!((p.lives(0) - 4000.0).abs() < 5.0);
        let back: Pick = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(back.why(0), p.why(0));
        assert!(p.why(1).is_empty());
    }
}
