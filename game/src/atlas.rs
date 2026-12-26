//! The atlas of a sea: every basin, mountain, volcano and landmark with a name of its own, who lives there and what
//! happened there. All of it follows from the map and the seed, so a sea always has the same names.
use crate::census::{Here, PARTS_OF_SEA};
use crate::nature::Sites;
use crate::species::Dice;
use crate::tree::{Event, Tree};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Basin,
    Mountain,
    Volcano,
    Vents,
    /// One of `land::LANDS`.
    Land(usize),
    Ice,
    Reactor,
    Seep,
    Lagoon,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub kind: Kind,
    /// Only its own name, without what it is.
    pub name: String,
    /// From 0 to 1 across and down.
    pub at: [f32; 2],
    /// From the left to the right, where the right can lie beyond 1, since the sea goes around the world.
    pub wide: [f32; 2],
    pub deep: [f32; 2],
}
impl Place {
    pub fn holds(&self, p: [f32; 2]) -> bool {
        (p[0] - self.wide[0]).rem_euclid(1.0) <= self.wide[1] - self.wide[0] && (self.deep[0]..=self.deep[1]).contains(&p[1])
    }
    /// Everything the census found here.
    pub fn sum(&self, parts: &[Here]) -> Here {
        let [w, h] = PARTS_OF_SEA;
        let mut sum = Here::default();
        for (i, p) in parts.iter().enumerate() {
            if self.holds([((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32]) {
                sum.add(p);
            }
        }
        sum
    }
    /// Whether a species with this range, 16 by 6 bits, was seen here.
    pub fn home_of(&self, range: [u32; 3]) -> bool {
        (0..96).filter(|b| range[b / 32] >> (b % 32) & 1 == 1).any(|b| {
            let (x, y) = ((b % 16) as f32 / 16.0, (b / 16) as f32 / 6.0);
            // The middle of the field, or the middle of a place that is smaller than a field.
            let mid = [self.wide[0] + (self.wide[1] - self.wide[0]) * 0.5, (self.deep[0] + self.deep[1]) * 0.5];
            self.holds([x + 0.5 / 16.0, y + 0.5 / 6.0]) || (mid[0] - x).rem_euclid(1.0) < 1.0 / 16.0 && (0.0..1.0 / 6.0).contains(&(mid[1] - y))
        })
    }
    /// The living species that were seen here, the most common first.
    pub fn residents(&self, tree: &Tree, range: impl Fn(usize) -> Option<[u32; 3]>) -> Vec<usize> {
        let mut all: Vec<usize> = (0..tree.lines.len()).filter(|n| tree.lines[*n].now > 0 && range(*n).is_some_and(|r| self.home_of(r))).collect();
        all.sort_by_key(|n| std::cmp::Reverse(tree.lines[*n].now));
        all
    }
    /// What happened here, the latest first.
    pub fn history<'a>(&self, events: &'a [Event]) -> Vec<&'a Event> {
        events.iter().rev().filter(|e| e.local() && e.at().is_some_and(|p| self.holds(p))).collect()
    }
}

fn name(d: &mut Dice, taken: &[Place]) -> String {
    const FIRST: [&str; 28] = ["Ka", "Ve", "Tha", "Mi", "No", "Lu", "Au", "Co", "O", "Ze", "El", "Si", "Na", "Bri", "Te", "Ha", "Me", "U", "Ca", "Do", "Sel", "Ar", "Fen", "Gal", "Il", "Ny", "Pel", "Vor"];
    const MIDDLE: [&str; 14] = ["ri", "lo", "na", "ve", "ma", "ra", "li", "do", "sa", "ne", "tha", "mu", "", ""];
    const LAST: [&str; 14] = ["ra", "on", "nis", "mur", "vel", "lea", "ros", "mir", "len", "dia", "na", "tis", "rak", "wen"];
    let mut pick = |all: &[&'static str]| all[(d.roll() * all.len() as f32) as usize % all.len()];
    loop {
        let n = [pick(&FIRST), pick(&MIDDLE), pick(&LAST)].concat();
        if !taken.iter().any(|p| p.name == n) {
            return n;
        }
    }
}

/// All places of a sea that is `w` by `h` patches large. Basins come first, from left to right.
pub fn places(seed: u32, sites: &Sites, lands: &[(usize, [f32; 2])], w: usize, h: usize) -> Vec<Place> {
    let (wf, hf) = (w as f32, h as f32);
    let mut d = Dice(seed.wrapping_mul(2654435761).wrapping_add(77));
    d.roll();
    let mut all: Vec<Place> = Vec::new();
    let mut add = |kind, at: [f32; 2], wide: [f32; 2], deep: [f32; 2]| {
        let name = name(&mut d, &all);
        all.push(Place { kind, name, at: [at[0].rem_euclid(1.0), at[1]], wide, deep });
    };
    let around = |x: f32, half: f32| [x - half, x + half];
    let mut walls: Vec<f32> = sites.passes.iter().map(|p| p.at[0][0] / wf).collect();
    walls.sort_by(f32::total_cmp);
    if walls.len() < 2 {
        add(Kind::Basin, [0.5, 0.45], [0.0, 1.0], [0.0, 1.0]);
    }
    for k in 0..walls.len().max(1) * usize::from(walls.len() > 1) {
        let (from, to) = (walls[k], walls.get(k + 1).copied().unwrap_or(walls[0] + 1.0));
        add(Kind::Basin, [(from + to) / 2.0, 0.45], [from, to], [0.0, 1.0]);
    }
    for x in walls {
        add(Kind::Mountain, [x, 0.45], around(x, 44.0 / wf), [0.0, 1.0]);
    }
    for v in &sites.volcanoes {
        let (x, y) = (v.at[0] / wf, v.at[1] / hf);
        add(Kind::Volcano, [x, y], around(x, 0.28 * hf / wf), [(y - 0.12).max(0.0), 1.0]);
    }
    // Vents that lie close together are one field of vents.
    let mut fields: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut vents: Vec<[f32; 2]> = sites.vents.iter().filter(|v| v.group >= sites.volcanoes.len()).map(|v| [v.x / wf, v.y / hf]).collect();
    vents.sort_by(|a, b| a[0].total_cmp(&b[0]));
    for v in vents {
        match fields.last_mut().filter(|f| v[0] - f[f.len() - 1][0] < 0.5 * hf / wf) {
            Some(f) => f.push(v),
            None => fields.push(vec![v]),
        }
    }
    for f in fields {
        let (from, to) = (f[0][0], f[f.len() - 1][0]);
        let y = f.iter().map(|v| v[1]).sum::<f32>() / f.len() as f32;
        let edge = 0.08 * hf / wf;
        add(Kind::Vents, [(from + to) / 2.0, y], [from - edge, to + edge], [(y - 0.25).max(0.0), 1.0]);
    }
    for (land, at) in lands.iter().filter(|l| !matches!(l.0, 0 | 5)) {
        add(Kind::Land(*land), *at, around(at[0], 0.3 * hf / wf), [(at[1] - 0.25).max(0.0), (at[1] + 0.25).min(1.0)]);
    }
    if let Some((x, half)) = sites.ice {
        add(Kind::Ice, [x / wf, 0.03], around(x / wf, half / wf), [0.0, 0.12]);
    }
    if let Some(at) = sites.ore_at {
        add(Kind::Reactor, [at[0] / wf, at[1] / hf], around(at[0] / wf, 0.12 * hf / wf), [(at[1] / hf - 0.15).max(0.0), 1.0]);
    }
    for at in &sites.seeps {
        add(Kind::Seep, [at[0] / wf, at[1] / hf], around(at[0] / wf, 0.05 * hf / wf), [(at[1] / hf - 0.1).max(0.0), (at[1] / hf + 0.03).min(1.0)]);
    }
    if let Some(([x, _], side)) = sites.river {
        let x = (x + side * 0.085 * hf) / wf;
        add(Kind::Lagoon, [x, 0.02], around(x, 0.09 * hf / wf), [0.0, 0.06]);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{generate, MapPlan, Wish};
    #[test]
    fn every_place_has_its_own_name() {
        let plan = MapPlan { lands: [Wish::Always; 8], ..Default::default() };
        for seed in [4, 9] {
            let (w, h) = (1500usize, 560usize);
            let m = generate(w as u32, h as u32, seed, &plan);
            let all = places(seed, &m.sites, &m.places, w, h);
            assert_eq!(all, places(seed, &m.sites, &m.places, w, h));
            let mut names: Vec<_> = all.iter().map(|p| p.name.clone()).collect();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), all.len());
            assert!(all.iter().all(|p| p.holds(p.at)), "{all:?}");
            // Every spot lies in exactly one basin.
            for n in 0..200 {
                let p = [(n as f32 + 0.37) / 200.0, 0.5];
                assert_eq!(all.iter().filter(|a| a.kind == Kind::Basin && a.holds(p)).count(), 1, "{p:?}");
            }
            // All cells of the census are counted once.
            let parts = vec![Here { kinds: [1, 0, 0, 0], ..Default::default() }; PARTS_OF_SEA[0] * PARTS_OF_SEA[1]];
            assert_eq!(all.iter().filter(|a| a.kind == Kind::Basin).map(|a| a.sum(&parts).cells() as usize).sum::<usize>(), parts.len());
            for kind in [Kind::Mountain, Kind::Volcano, Kind::Vents, Kind::Ice] {
                assert!(all.iter().any(|p| p.kind == kind), "{kind:?} is missing");
            }
        }
    }
    #[test]
    fn a_species_lives_where_it_was_seen() {
        let place = |wide| Place { kind: Kind::Basin, name: String::new(), at: [0.0; 2], wide, deep: [0.0, 1.0] };
        // The first field of the top row, and the last one of the bottom row.
        assert!(place([0.9, 1.1]).home_of([1, 0, 0]));
        assert!(!place([0.3, 0.5]).home_of([1, 0, 0]));
        assert!(place([0.9, 1.1]).home_of([0, 0, 1 << 31]));
    }
}
