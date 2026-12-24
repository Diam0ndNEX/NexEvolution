//! Challenges: seas with a goal. Nobody has to play them.
use crate::map::{MapPlan, Wish};
use crate::save::Count;
use crate::species::Start;
use crate::tree::{Tree, JOINED, NONE};
use crate::world::{Recipe, Stats, BALANCE, MUTATION};
use std::{fs, io, path::Path};

/// Steps that make a second of a world's age.
const SECOND: f64 = 30.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Goal {
    /// This many cells live at once.
    Cells(u32),
    /// These kinds stay alive for so many hours without a break.
    Keep([bool; 4], f64),
    /// This many species that came about here live at once.
    Branches(u32),
    /// A swallowed cell lives on inside its eater.
    Joined,
}

pub struct Challenge {
    /// Its name in files. It never changes.
    pub id: &'static str,
    pub name: &'static str,
    /// What to do, for the list.
    pub about: &'static str,
    pub goal: Goal,
    seed: u32,
    one_cell: bool,
    start: Start,
    areas: [Wish; 6],
    mutation: f32,
}
impl Challenge {
    pub fn recipe(&self) -> Recipe {
        Recipe { scale: 20_000, one_cell: self.one_cell, start: self.start, map: MapPlan { areas: self.areas }, seed: self.seed, balance: BALANCE, mutation: self.mutation }
    }
}

const NO: Wish = Wish::Never;
const ANY: Wish = Wish::Any;
const YES: Wish = Wish::Always;

/// From gentle to hard.
pub const ALL: [Challenge; 6] = [
    Challenge {
        id: "one-cell",
        name: "The first thousand",
        about: "A single cell is alone in the sea. Bring its family to 1,000 cells.",
        goal: Goal::Cells(1000),
        seed: 11,
        one_cell: true,
        start: Start::Full,
        areas: [YES, ANY, ANY, NO, NO, ANY],
        mutation: MUTATION,
    },
    Challenge {
        id: "joined",
        name: "Two become one",
        about: "Wait for a swallowed cell to live on inside its eater, as mitochondria once did.",
        goal: Goal::Joined,
        seed: 12,
        one_cell: false,
        start: Start::Full,
        areas: [YES, ANY, ANY, ANY, NO, ANY],
        mutation: 0.1,
    },
    Challenge {
        id: "branches",
        name: "Many branches",
        about: "Let 10 species that evolved in your sea live at the same time.",
        goal: Goal::Branches(10),
        seed: 13,
        one_cell: false,
        start: Start::Full,
        areas: [YES, YES, YES, YES, ANY, YES],
        mutation: MUTATION,
    },
    Challenge {
        id: "table",
        name: "Room for everyone",
        about: "Keep plants, grazers, hunters and simple cells alive for 10 hours.",
        goal: Goal::Keep([true; 4], 10.0),
        seed: 14,
        one_cell: false,
        start: Start::Full,
        areas: [YES, ANY, YES, ANY, ANY, ANY],
        mutation: MUTATION,
    },
    Challenge {
        id: "ice",
        name: "Hunters in the ice",
        about: "An icy sea without warm shallows. Keep its hunters alive for 5 hours.",
        goal: Goal::Keep([false, false, true, false], 5.0),
        seed: 15,
        one_cell: false,
        start: Start::Full,
        areas: [NO, YES, NO, YES, ANY, ANY],
        mutation: MUTATION,
    },
    Challenge {
        id: "dark",
        name: "Life without the sun",
        about: "Only hot springs feed this dark sea. Keep its grazers alive for 3 hours.",
        goal: Goal::Keep([false, true, false, false], 3.0),
        seed: 16,
        one_cell: false,
        start: Start::Full,
        areas: [NO, YES, YES, NO, ANY, ANY],
        mutation: MUTATION,
    },
];

/// How far a goal is, from 0 to 1, and in its own numbers: cells, seconds or species.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Progress {
    pub part: f64,
    pub now: f64,
    pub all: f64,
    /// What it asks to keep alive is gone.
    pub lost: bool,
}

/// Reads the progress from the world itself, so it is right after any trip through time.
pub fn progress(goal: Goal, now: &Stats, history: &[Count], tree: &Tree) -> Progress {
    let (done, all, lost) = match goal {
        Goal::Cells(n) => (now.alive as f64, n as f64, now.alive == 0),
        Goal::Branches(n) => {
            let found = tree.lines.iter().filter(|l| l.alive() && l.parent != NONE && l.notable()).count();
            (found as f64, n as f64, now.alive == 0)
        }
        Goal::Joined => (tree.events.iter().any(|e| e.what == JOINED) as u32 as f64, 1.0, now.alive == 0),
        Goal::Keep(kinds, hours) => {
            let gone = |k: &[u32]| kinds.iter().zip(k).any(|(must, n)| *must && *n == 0);
            let lost = gone(&now.kinds);
            let since = history.iter().filter(|h| h[0] <= now.tick).rev().take_while(|h| !gone(&h[1..])).last().map_or(now.tick, |h| h[0]);
            // The first count comes a moment after the start.
            let time = if lost { 0.0 } else { (now.tick - since) as f64 / SECOND };
            (time, hours * 3600.0, lost)
        }
    };
    Progress { part: (done / all).clamp(0.0, 1.0), now: done.min(all), all, lost }
}

// ---- files ----

const FILE: &str = "challenge.txt";

/// Remembers in a world's folder which challenge it is, and whether it was met.
pub fn mark(folder: &Path, n: usize, met: bool) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    fs::write(folder.join(FILE), format!("{}{}", ALL[n].id, if met { " met" } else { "" }))
}
/// The challenge that a saved world belongs to, and whether it was met.
pub fn marked(folder: &Path) -> Option<(usize, bool)> {
    let t = fs::read_to_string(folder.join(FILE)).ok()?;
    let mut words = t.split_whitespace();
    let id = words.next()?;
    Some((ALL.iter().position(|c| c.id == id)?, words.next() == Some("met")))
}
pub fn unmark(folder: &Path) {
    let _ = fs::remove_file(folder.join(FILE));
}

const MET: &str = "challenges.txt";

/// The shortest time, in seconds of a world's age, in which each challenge was met.
pub fn records(home: &Path) -> [Option<f64>; ALL.len()] {
    let t = fs::read_to_string(home.join(MET)).unwrap_or_default();
    std::array::from_fn(|n| {
        let times = t.lines().filter_map(|l| l.split_once(' ')).filter(|(id, _)| *id == ALL[n].id).filter_map(|(_, s)| s.trim().parse::<f64>().ok());
        times.filter(|s| s.is_finite() && *s >= 0.0).min_by(f64::total_cmp)
    })
}
/// Keeps the best time. Returns whether this one is better than an earlier one.
pub fn record(home: &Path, n: usize, age: f64) -> io::Result<bool> {
    let mut all = records(home);
    let before = all[n];
    all[n] = Some(before.map_or(age, |b| b.min(age)));
    fs::create_dir_all(home)?;
    let text: String = ALL.iter().zip(all).filter_map(|(c, t)| Some(format!("{} {:.0}\n", c.id, t?))).collect();
    fs::write(home.join(MET), text)?;
    Ok(before.is_some_and(|b| age < b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_break_starts_the_time_again() {
        let goal = Goal::Keep([false, false, true, false], 1.0);
        let tree = Tree::default();
        let mut history: Vec<Count> = (0..=60).map(|m| [m * 1800, 9, 9, 3, 0]).collect();
        let mut now = Stats { tick: 60 * 1800, alive: 21, kinds: [9, 9, 3, 0], ..Default::default() };
        assert_eq!(progress(goal, &now, &history, &tree).part, 1.0);
        // They were gone after 40 minutes, and came back.
        history[40][3] = 0;
        let p = progress(goal, &now, &history, &tree);
        assert_eq!((p.now, p.lost), (19.0 * 60.0, false));
        // Back to the time before: what came later does not count.
        now.tick = 30 * 1800;
        assert_eq!(progress(goal, &now, &history, &tree).now, 1800.0);
        now.kinds[2] = 0;
        assert!(progress(goal, &now, &history, &tree).lost);
    }

    #[test]
    fn files_remember_challenges() {
        let home = std::env::temp_dir().join(format!("nex-challenge-{}", std::process::id()));
        let world = home.join("worlds").join("1");
        assert_eq!(marked(&world), None);
        mark(&world, 4, false).unwrap();
        assert_eq!(marked(&world), Some((4, false)));
        mark(&world, 4, true).unwrap();
        assert_eq!(marked(&world), Some((4, true)));
        unmark(&world);
        assert_eq!(marked(&world), None);
        assert!(!record(&home, 0, 700.0).unwrap());
        assert!(record(&home, 0, 600.0).unwrap());
        assert!(!record(&home, 0, 650.0).unwrap());
        assert!(!record(&home, 3, 9000.0).unwrap());
        assert_eq!(records(&home), [Some(600.0), None, None, Some(9000.0), None, None]);
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn every_challenge_has_a_code() {
        for c in &ALL {
            assert!(crate::share::code(&c.recipe()).is_some(), "{}", c.id);
        }
    }
}
