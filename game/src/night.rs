//! A night in which the world runs at full speed: what is remembered of it, and what its film shows in the morning.
//! It is kept beside the saves of the world, so the film survives a restart of the PC.
use crate::{
    app::book::changes,
    save::now,
    species::Genes,
    tree::{Tree, NONE},
    world::Stats,
};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

const FILE: &str = "night.json";
/// When there are more pictures than this, every second one goes and new ones come half as often.
const MOST: usize = 48;
/// Seconds between the first pictures.
const FIRST: f64 = 15.0;

/// The whole sea at one moment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sight {
    pub number: u32,
    pub age: f64,
    pub kinds: [u32; 4],
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Night {
    /// Ages of the world in seconds.
    pub from: f64,
    pub to: f64,
    /// Seconds of the player's time.
    pub real: f64,
    pub before: [u32; 4],
    pub after: [u32; 4],
    /// Cells that were born, eaten, starved and died of old age: first the counters at the beginning, then what came since.
    start: [u32; 4],
    pub counts: [u32; 4],
    pub generation: [f32; 2],
    pub sights: Vec<Sight>,
    every: f64,
    next: u32,
    /// When it ended, in seconds since 1970, or 0 while it goes on.
    pub over: u64,
    pub seen: bool,
}
fn counters(s: &Stats) -> [u32; 4] {
    [s.born, s.eaten, s.starved, s.old]
}
impl Night {
    pub fn new(age: f64, s: &Stats, generation: f32) -> Self {
        Self { from: age, to: age, before: s.kinds, after: s.kinds, start: counters(s), generation: [generation; 2], every: FIRST, ..Default::default() }
    }
    /// Takes in how far the world has come.
    pub fn note(&mut self, real: f64, age: f64, s: &Stats, generation: f32) {
        (self.real, self.to, self.after, self.generation[1]) = (real, age, s.kinds, generation.max(self.generation[0]));
        let now = counters(s);
        self.counts = std::array::from_fn(|k| now[k].wrapping_sub(self.start[k]));
    }
    /// Whether it is time for another picture, `since` seconds after the last one.
    pub fn due(&self, since: f64) -> bool {
        self.sights.is_empty() || since >= self.every
    }
    /// Adds a picture. Returns its number, and the numbers of those that are no longer needed.
    pub fn add(&mut self) -> (u32, Vec<u32>) {
        let mut gone = Vec::new();
        if self.sights.len() >= MOST {
            let mut n = 0;
            self.sights.retain(|s| {
                n += 1;
                if n % 2 == 0 {
                    gone.push(s.number);
                }
                n % 2 == 1
            });
            self.every *= 2.0;
        }
        self.sights.push(Sight { number: self.next, age: self.to, kinds: self.after });
        self.next += 1;
        (self.next - 1, gone)
    }
    pub fn end(&mut self) {
        self.over = now();
    }

    pub fn picture(folder: &Path, number: u32) -> PathBuf {
        folder.join(format!("night-{number}.png"))
    }
    pub fn read(folder: &Path) -> Option<Self> {
        std::fs::read(folder.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).filter(|n: &Self| n.to > n.from && !n.sights.is_empty())
    }
    pub fn write(&self, folder: &Path) -> std::io::Result<()> {
        // Each picture is saved beside the game, so two of them can get here at once, and in any order.
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        std::fs::create_dir_all(folder)?;
        if Self::read(folder).is_some_and(|n| (n.from - self.from).abs() < 0.001 && (n.over > 0, n.next) > (self.over > 0, self.next)) {
            return Ok(());
        }
        // First beside it, so that a crash never leaves half of it.
        let part = folder.join("night.tmp");
        std::fs::write(&part, serde_json::to_vec(self)?)?;
        std::fs::rename(part, folder.join(FILE))
    }
    /// Removes the night before, and its pictures.
    pub fn forget(folder: &Path) {
        for e in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if is_ours(&e.path()) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}
/// Whether a file in the folder of a world belongs to its last night.
pub fn is_ours(p: &Path) -> bool {
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name == FILE || name.starts_with("night-") && name.ends_with(".png")
}

/// A living species, and what its ancestors were when the night began.
pub struct Change {
    pub line: usize,
    pub old: usize,
    /// How many species lie between them, counting the new one.
    pub steps: usize,
    /// What, before and after: the largest differences.
    pub what: Vec<(&'static str, String, String)>,
}
/// The genes that one of these changes begins and ends with.
pub fn genes(tree: &Tree, c: &Change) -> [Genes; 2] {
    [tree.lines[c.old].genes, tree.lines[c.line].genes]
}

/// What became of the species in this time.
pub struct Fates {
    /// The families that changed most, the largest first, each from another ancestor if possible.
    pub changes: Vec<Change>,
    /// New species that are still here, and old ones that died out: the largest first.
    pub born: Vec<usize>,
    pub gone: Vec<usize>,
    /// How many new species came up, and how many died out.
    pub counts: [usize; 2],
}
pub fn fates(tree: &Tree, n: &Night) -> Fates {
    let lines = &tree.lines;
    let there = |l: usize| lines[l].born <= n.to && (lines[l].alive() || lines[l].ended > n.to);
    let new = |l: usize| lines[l].born > n.from && lines[l].born <= n.to;
    let size = |l: usize| (lines[l].now.max(1), lines[l].peak);
    let mut born: Vec<usize> = (0..lines.len()).filter(|l| new(*l) && there(*l) && lines[*l].notable() && lines[*l].parent != NONE).collect();
    born.sort_by_key(|l| std::cmp::Reverse(size(*l)));
    let died = |l: usize| !lines[l].alive() && lines[l].ended > n.from && lines[l].ended <= n.to && lines[l].notable() && lines[l].peak > 0;
    let mut gone: Vec<usize> = (0..lines.len()).filter(|l| died(*l) && !new(*l)).collect();
    gone.sort_by_key(|l| std::cmp::Reverse(lines[*l].peak));
    let counts = [(0..lines.len()).filter(|l| new(*l) && lines[*l].notable() && lines[*l].parent != NONE).count(), (0..lines.len()).filter(|l| died(*l)).count()];
    let mut changes_: Vec<Change> = born
        .iter()
        .filter_map(|&line| {
            let (mut old, mut steps) = (line, 0);
            while new(old) {
                old = tree.real_parent(old)?;
                steps += 1;
            }
            Some(Change { line, old, steps, what: changes(&lines[old].genes, &lines[line].genes) })
        })
        .filter(|c| !c.what.is_empty())
        .collect();
    // The largest family of each ancestor comes before the second largest of any.
    let mut seen: Vec<usize> = Vec::new();
    let mut order: Vec<(usize, Change)> = changes_
        .drain(..)
        .map(|c| {
            seen.push(c.old);
            (seen.iter().filter(|o| **o == c.old).count(), c)
        })
        .collect();
    order.sort_by_key(|o| o.0);
    Fates { changes: order.into_iter().map(|o| o.1).take(3).collect(), born, gone, counts }
}

/// The parts of the film.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Scene {
    Title,
    Sea,
    /// One of `Fates::changes`.
    Change(usize),
    /// What the pet did.
    Pet,
    News,
    End,
}
/// All scenes with their lengths in seconds.
pub fn script(sights: usize, f: &Fates, pet: bool) -> Vec<(Scene, f32)> {
    let mut s = vec![(Scene::Title, 5.0), (Scene::Sea, (sights as f32 * 0.55).clamp(8.0, 20.0))];
    s.extend((0..f.changes.len()).map(|n| (Scene::Change(n), 8.0)));
    if pet {
        s.push((Scene::Pet, 8.0));
    }
    if f.counts != [0; 2] {
        s.push((Scene::News, 8.0));
    }
    s.push((Scene::End, 7.0));
    s
}
/// Which scene is on, how far it is from 0 to 1, and how many seconds are gone and left in it.
pub fn at(script: &[(Scene, f32)], mut t: f32) -> (Scene, f32, [f32; 2]) {
    for (n, (s, long)) in script.iter().enumerate() {
        if t < *long || n + 1 == script.len() {
            let t = t.min(*long);
            return (*s, t / long, [t, long - t]);
        }
        t -= long;
    }
    (Scene::End, 1.0, [9.0, 0.0])
}

/// Keeps the PC awake while something runs, as long as it is plugged in. The screen may still turn itself off.
#[cfg(windows)]
pub fn stay_awake(on: bool) {
    use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
    unsafe {
        SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS });
    }
}
#[cfg(not(windows))]
pub fn stay_awake(_: bool) {}

/// Whether the PC runs on its battery right now.
#[cfg(windows)]
pub fn on_battery() -> bool {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut power = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut power).is_ok() && power.ACLineStatus == 0 }
}
#[cfg(not(windows))]
pub fn on_battery() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::Line;
    use bytemuck::Zeroable;

    #[test]
    fn a_long_night_keeps_few_pictures_and_covers_all_of_it() {
        let stats = |born| Stats { born, kinds: [5, 4, 3, 2], ..Default::default() };
        let mut n = Night::new(100.0, &stats(u32::MAX - 10), 7.0);
        let (mut last, mut kept) = (0.0, std::collections::HashSet::new());
        // Nine hours, looked at every five seconds.
        for t in (0..9 * 3600).step_by(5).map(|t| t as f64) {
            n.note(t, 100.0 + t * 80.0, &stats(20), 9.0);
            if n.due(t - last) {
                let (new, gone) = n.add();
                kept.insert(new);
                gone.iter().for_each(|g| assert!(kept.remove(g)));
                last = t;
            }
        }
        assert!((MOST / 2..=MOST).contains(&n.sights.len()) && kept.len() == n.sights.len(), "{}", n.sights.len());
        assert!(n.sights[0].age == 100.0 && n.to - n.sights.last().unwrap().age < (n.to - n.from) / 20.0);
        assert_eq!(n.counts[0], 31, "the counters of the card may begin again");
        let folder = std::env::temp_dir().join(format!("nexevolution-night-{}", std::process::id()));
        n.write(&folder).unwrap();
        std::fs::write(Night::picture(&folder, 3), "x").unwrap();
        std::fs::write(folder.join("000001.png"), "x").unwrap();
        assert_eq!(Night::read(&folder).unwrap(), n);
        // Many pictures at once, and the end of the night among them.
        let mut end = n.clone();
        end.end();
        std::thread::scope(|s| {
            for k in 0..40 {
                let one = if k == 20 { end.clone() } else { Night { next: k, ..n.clone() } };
                let folder = &folder;
                s.spawn(move || one.write(folder).unwrap());
            }
        });
        assert_eq!(Night::read(&folder).unwrap(), end, "the end of the night stays");
        Night::forget(&folder);
        assert!(Night::read(&folder).is_none() && std::fs::read_dir(&folder).unwrap().count() == 1);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_film_follows_each_family_back_to_the_evening() {
        let line = |parent, born, size: f32, now: u32| {
            let mut l = Line::new("Vela", Genes { size, ..Genes::zeroed() }, parent, 0, born);
            (l.now, l.peak) = (now, now.max(60));
            l
        };
        let mut tree = Tree::new(vec![line(NONE, 0.0, 100.0, 0), line(NONE, 0.0, 100.0, 50), line(0, 200.0, 200.0, 0), line(2, 300.0, 400.0, 90), line(2, 310.0, 300.0, 70), line(1, 320.0, 50.0, 40), line(3, 900.0, 900.0, 99)], vec![]);
        (tree.lines[0].ended, tree.lines[2].ended) = (250.0, 400.0);
        let n = Night { from: 100.0, to: 500.0, ..Default::default() };
        let f = fates(&tree, &n);
        assert_eq!(f.changes.iter().map(|c| (c.line, c.old, c.steps)).collect::<Vec<_>>(), [(3, 0, 2), (5, 1, 1), (4, 0, 2)]);
        assert_eq!((f.born, f.gone, f.counts), (vec![3, 4, 5], vec![0], [4, 2]), "what came after the night doesn't count");
        let f = fates(&tree, &n);
        assert!(script(30, &f, true).iter().any(|s| s.0 == Scene::Pet));
        let s = script(30, &f, false);
        let long: f32 = s.iter().map(|s| s.1).sum();
        assert!((40.0..70.0).contains(&long), "{long}");
        assert_eq!((at(&s, 0.0).0, at(&s, 6.0).0, at(&s, long + 5.0)), (Scene::Title, Scene::Sea, (Scene::End, 1.0, [7.0, 0.0])));
    }
}
