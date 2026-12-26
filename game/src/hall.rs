//! Records and discoveries: of one world, saved with its story, and of all worlds of the player.
use crate::census::{Look, Pick};
use crate::species::Genes;
use crate::tale::{self, Tale};
use crate::tree::Tree;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The records, and which cell of the census holds them.
pub const RECORDS: [Pick; 5] = [Pick::Largest, Pick::Fastest, Pick::Oldest, Pick::Deadliest, Pick::Generation];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub value: f32,
    /// The name and genes of the species as they were, since the species may be gone.
    pub name: String,
    pub kind: u32,
    pub genes: Vec<u8>,
    pub seed: u32,
    pub age: f64,
    /// The name of the world. Only in the book of all worlds.
    #[serde(default)]
    pub world: String,
}
impl Record {
    pub fn genes(&self) -> Option<Genes> {
        Genes::from_saved(&self.genes)
    }
}

/// Something that life invented for the first time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Find {
    pub what: usize,
    pub age: f64,
    /// Who invented it.
    pub name: String,
    pub kind: u32,
    #[serde(default)]
    pub world: String,
}
/// How many things there are to discover, in the order of `check`. New ones go to the end, since saves know their numbers.
pub const FINDS: usize = 24;

/// Whether this species has invented something.
fn check(what: usize, g: &Genes, f: &tale::Folk, born: f64) -> bool {
    let now = f.samples.last();
    let part = |n: usize, least: f32| g.want[n] > least;
    match what {
        0 => part(2, 0.01),
        1 => part(8, 0.01),
        2 => part(9, 0.01),
        3 => g.kind == 1,
        4 => g.kind == 2,
        5 => now.is_some_and(|s| s.traits[2] > 0.5),
        6 => part(22, 0.004),
        7 => part(20, 0.01),
        8 => part(21, 0.01),
        10 => f.fates[tale::JOINED] > 0,
        11 => g.skin_vent > 0.2,
        13 => born > 0.0,
        14 => f.end.is_some(),
        15 => now.is_some_and(|s| s.traits[7] >= 100.0),
        16 => g.lodge[0] > 0.3,
        17 => g.sea[3] > 0.3,
        18 => g.ill[1] > 0.3 && f.fates[tale::LYSED] > 0,
        19 => g.pact[0] > 0.3 && g.pact[1] > 0.3,
        20 => part(1, 0.03) && g.wall_kinds()[3] > 0.6,
        21 => g.sea[2] > 0.3,
        22 => g.sea[0] > 0.5,
        23 => g.sea[1] > 0.6,
        _ => false,
    }
}
/// The size at which a cell counts as a giant.
const GIANT: u32 = 1500;

/// Looks for new records and inventions.
pub fn look(tale: &mut Tale, tree: &Tree, look: &Look) {
    tale.records.resize(RECORDS.len(), None);
    let line = |slot: u32| tree.lines.iter().find(|l| l.slot == slot);
    for (n, pick) in RECORDS.iter().enumerate() {
        let Some(f) = look.pick(*pick) else { continue };
        let Some(l) = line(f.species) else { continue };
        let value = match pick {
            Pick::Fastest => f.score as f32 / 400.0,
            // The founders come with an age of their own.
            Pick::Oldest => (f.score as f32).min(look.age as f32),
            _ => f.score as f32,
        };
        if value > 0.0 && tale.records[n].as_ref().is_none_or(|r| value > r.value) {
            tale.records[n] = Some(Record { value, name: l.name().into(), kind: l.genes.kind, genes: bytemuck::bytes_of(&l.genes).to_vec(), seed: f.seed, age: look.age, world: String::new() });
        }
    }
    let find = |what: usize| -> Option<&crate::tree::Line> {
        match what {
            9 => look.pick(Pick::Resting).and_then(|f| line(f.species)),
            12 => look.pick(Pick::Largest).filter(|f| f.score >= GIANT).and_then(|f| line(f.species)),
            // A single odd child is no invention yet.
            _ => tree.lines.iter().zip(&tale.folks).filter(|(l, _)| l.peak >= 5).find(|(l, f)| check(what, &l.genes, f, l.born)).map(|l| l.0),
        }
    };
    let new: Vec<Find> = (0..FINDS).filter(|w| !tale.finds.iter().any(|f| f.what == *w)).filter_map(|what| find(what).map(|l| Find { what, age: look.age, name: l.name().into(), kind: l.genes.kind, world: String::new() })).collect();
    tale.finds.extend(new);
}

/// The best of all worlds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hall {
    pub records: Vec<Option<Record>>,
    pub finds: Vec<Find>,
    pub album: Vec<crate::library::Found>,
}
const FILE: &str = "book.json";
impl Hall {
    pub fn read(home: &Path) -> Self {
        std::fs::read(home.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    /// Takes in what one world achieved. Returns whether anything is new.
    pub fn add(&mut self, tale: &Tale, world: &str) -> bool {
        let mut new = false;
        self.records.resize(RECORDS.len(), None);
        for (all, one) in self.records.iter_mut().zip(&tale.records) {
            if let Some(r) = one.as_ref().filter(|r| all.as_ref().is_none_or(|a| r.value > a.value)) {
                *all = Some(Record { world: world.into(), ..r.clone() });
                new = true;
            }
        }
        for f in &tale.finds {
            if !self.finds.iter().any(|g| g.what == f.what) {
                self.finds.push(Find { world: world.into(), ..f.clone() });
                new = true;
            }
        }
        for f in &tale.album {
            if !self.album.iter().any(|g| g.what == f.what) {
                self.album.push(crate::library::Found { world: world.into(), ..f.clone() });
                new = true;
            }
        }
        new
    }
    pub fn write(&self, home: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(home)?;
        // First beside it, so that a crash never leaves half a book.
        let part = home.join("book.part");
        std::fs::write(&part, serde_json::to_vec(self)?)?;
        std::fs::rename(part, home.join(FILE))
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    #[test]
    fn the_best_of_all_worlds_is_kept() {
        let record = |value| Some(Record { value, name: "Alga".into(), kind: 0, genes: bytemuck::bytes_of(&<Genes as bytemuck::Zeroable>::zeroed()).to_vec(), seed: 1, age: 5.0, world: String::new() });
        let mut t = Tale::default();
        t.records = vec![record(3.0), None];
        t.finds.push(Find { what: 6, age: 9.0, name: "Alga".into(), kind: 0, world: String::new() });
        let mut h = Hall::default();
        assert!(h.add(&t, "Blue"));
        assert!(!h.add(&t, "Green"), "as good is not better");
        t.records[0] = record(4.0);
        assert!(h.add(&t, "Green"));
        assert_eq!((h.records[0].as_ref().unwrap().world.as_str(), h.finds[0].world.as_str()), ("Green", "Blue"));
        let home = std::env::temp_dir().join(format!("nexevolution-hall-{}", std::process::id()));
        h.write(&home).unwrap();
        assert_eq!(Hall::read(&home), h);
        assert!(h.records[0].as_ref().unwrap().genes().is_some());
        std::fs::remove_dir_all(&home).unwrap();
    }
}
