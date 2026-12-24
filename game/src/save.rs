//! Worlds on disk. Every world has a folder with the moments it can be rewound to.
use crate::{
    map::{MapPlan, Wish},
    species::Start,
    world::{Balance, Export, Recipe},
};
use bytemuck::{Pod, Zeroable};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const MAGIC: [u8; 8] = *b"NEXWORLD";
/// Goes up whenever a change to the game would make older saves behave wrongly.
const VERSION: u32 = 1;
/// How many moments a world keeps.
const KEEP: usize = 12;
const CHUNK: usize = 4 << 20;

/// The step it was taken at, then plants, grazers, hunters and simple cells.
pub type Count = [u32; 5];

/// Something worth telling, with the age of the world when it happened.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, PartialEq, Debug)]
pub struct Event {
    pub age: f64,
    pub what: u32,
    pub species: u32,
}
pub const SPECIES_GONE: u32 = 0;
pub const LIFE_GONE: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Head {
    magic: [u8; 8],
    age: f64,
    /// Seconds since 1970.
    when: u64,
    raw: u64,
    version: u32,
    tick: u32,
    scale: u32,
    one_cell: u32,
    start: u32,
    picked: u32,
    areas: [u32; 6],
    seed: u32,
    balance: Balance,
    kinds: [u32; 4],
    history: u32,
    history_every: u32,
    events: u32,
}

/// Everything about a world except what is on the graphics card.
#[derive(Clone, Debug, PartialEq)]
pub struct Story {
    pub recipe: Recipe,
    pub age: f64,
    pub tick: u32,
    pub kinds: [u32; 4],
    pub history: Vec<Count>,
    pub history_every: u32,
    pub events: Vec<Event>,
}

/// One saved moment, as shown in lists.
#[derive(Clone, Debug)]
pub struct Moment {
    pub path: PathBuf,
    pub age: f64,
    pub when: u64,
    pub alive: u32,
    pub bytes: u64,
}

/// A saved world, newest moment last.
#[derive(Clone, Debug)]
pub struct Saved {
    pub folder: PathBuf,
    pub moments: Vec<Moment>,
}
impl Saved {
    pub fn bytes(&self) -> u64 {
        self.moments.iter().map(|m| m.bytes).sum()
    }
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The game's own folder for saves and settings.
pub fn home() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    };
    base.unwrap_or_else(std::env::temp_dir).join("NexEvolution")
}

/// A folder name that is not taken yet.
pub fn new_folder(home: &Path) -> PathBuf {
    let mut n = now();
    loop {
        let p = home.join("worlds").join(n.to_string());
        if !p.exists() {
            return p;
        }
        n += 1;
    }
}

fn bad(e: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e.to_string())
}

fn head(file: &mut impl Read) -> io::Result<Head> {
    let mut h = Head::zeroed();
    file.read_exact(bytemuck::bytes_of_mut(&mut h))?;
    if h.magic != MAGIC || h.version != VERSION {
        return Err(bad("made by another version of the game"));
    }
    Ok(h)
}

/// The moments of one world, oldest first. Files that can't be read are left out.
pub fn moments(folder: &Path) -> Vec<Moment> {
    let mut found: Vec<(u32, Moment)> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            if path.extension()? != "nex" {
                return None;
            }
            let number = path.file_stem()?.to_str()?.parse().ok()?;
            let h = head(&mut fs::File::open(&path).ok()?).ok()?;
            Some((number, Moment { age: h.age, when: h.when, alive: h.kinds.iter().sum(), bytes: e.metadata().ok()?.len(), path }))
        })
        .collect();
    found.sort_by_key(|m| m.0);
    found.into_iter().map(|m| m.1).collect()
}

/// All saved worlds, the last one watched first.
pub fn worlds(home: &Path) -> Vec<Saved> {
    let mut all: Vec<Saved> = fs::read_dir(home.join("worlds"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| Saved { moments: moments(&e.path()), folder: e.path() })
        .filter(|w| !w.moments.is_empty())
        .collect();
    all.sort_by_key(|w| std::cmp::Reverse(w.moments.last().map(|m| m.when)));
    all
}

/// Which moment to give up when there are too many. The first and the last always stay, and
/// recent moments stay closer together than old ones.
fn least_useful(when: &[u64], now: u64) -> Option<usize> {
    if when.len() <= KEEP {
        return None;
    }
    let gap = |i: usize| when[i + 1].saturating_sub(when[i - 1]) as f64 / (now.saturating_sub(when[i]) as f64 + 1.0);
    (1..when.len() - 1).min_by(|a, b| gap(*a).total_cmp(&gap(*b)))
}

/// Waits for the graphics card to hand over the world, then writes it. Runs beside the game.
pub fn write(folder: &Path, story: &Story, export: Export) -> io::Result<()> {
    let raw = export.read().ok_or_else(|| bad("the graphics card did not hand over the world"))?;
    write_raw(folder, story, &raw)
}

fn write_raw(folder: &Path, story: &Story, raw: &[u8]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let r = &story.recipe;
    let (start, picked) = match r.start {
        Start::Early => (0, 0),
        Start::Full => (1, 0),
        Start::Pick(bits) => (2, bits),
    };
    let h = Head {
        magic: MAGIC,
        age: story.age,
        when: now(),
        raw: raw.len() as u64,
        version: VERSION,
        tick: story.tick,
        scale: r.scale,
        one_cell: r.one_cell as u32,
        start,
        picked,
        areas: r.map.areas.map(|w| w as u32),
        seed: r.seed,
        balance: r.balance,
        kinds: story.kinds,
        history: story.history.len() as u32,
        history_every: story.history_every,
        events: story.events.len() as u32,
    };
    let last = fs::read_dir(folder)?.flatten().filter_map(|e| e.path().file_stem()?.to_str()?.parse::<u32>().ok()).max().unwrap_or(0);
    // Written under another name first, so a crash never leaves half a world behind.
    let half = folder.join("writing.tmp");
    let mut f = io::BufWriter::new(fs::File::create(&half)?);
    f.write_all(bytemuck::bytes_of(&h))?;
    f.write_all(bytemuck::cast_slice(&story.history))?;
    f.write_all(bytemuck::cast_slice(&story.events))?;
    for part in raw.chunks(CHUNK) {
        let small = lz4_flex::block::compress(part);
        f.write_all(&(small.len() as u32).to_le_bytes())?;
        f.write_all(&small)?;
    }
    f.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    fs::rename(&half, folder.join(format!("{:06}.nex", last + 1)))?;
    let mut all = moments(folder);
    while let Some(n) = least_useful(&all.iter().map(|m| m.when).collect::<Vec<_>>(), now()) {
        fs::remove_file(&all[n].path)?;
        all.remove(n);
    }
    Ok(())
}

pub fn read(path: &Path) -> io::Result<(Story, Vec<u8>)> {
    let mut f = io::BufReader::new(fs::File::open(path)?);
    let h = head(&mut f)?;
    let mut areas = [Wish::Any; 6];
    for (a, n) in areas.iter_mut().zip(h.areas) {
        *a = [Wish::Any, Wish::Always, Wish::Never][n as usize % 3];
    }
    // The sizes come from the file, so read what is there rather than trust them with memory.
    let mut bytes = Vec::new();
    f.by_ref().take(h.history as u64 * size_of::<Count>() as u64).read_to_end(&mut bytes)?;
    let history: Vec<Count> = bytemuck::pod_collect_to_vec(&bytes[..bytes.len() / size_of::<Count>() * size_of::<Count>()]);
    bytes.clear();
    f.by_ref().take(h.events as u64 * size_of::<Event>() as u64).read_to_end(&mut bytes)?;
    let events: Vec<Event> = bytemuck::pod_collect_to_vec(&bytes[..bytes.len() / size_of::<Event>() * size_of::<Event>()]);
    let mut raw = Vec::new();
    while (raw.len() as u64) < h.raw {
        let mut size = [0; 4];
        f.read_exact(&mut size)?;
        bytes.clear();
        f.by_ref().take(u32::from_le_bytes(size) as u64).read_to_end(&mut bytes)?;
        let part = (h.raw - raw.len() as u64).min(CHUNK as u64) as usize;
        let got = lz4_flex::block::decompress(&bytes, part).map_err(bad)?;
        if got.len() != part {
            return Err(bad("the saved world is damaged"));
        }
        raw.extend(got);
    }
    let start = match h.start {
        0 => Start::Early,
        1 => Start::Full,
        _ => Start::Pick(h.picked),
    };
    let recipe = Recipe { scale: h.scale, one_cell: h.one_cell != 0, start, map: MapPlan { areas }, seed: h.seed, balance: h.balance };
    Ok((Story { recipe, age: h.age, tick: h.tick, kinds: h.kinds, history, history_every: h.history_every, events }, raw))
}

/// Removes a saved world. Only files that the game made are deleted.
pub fn delete(folder: &Path) -> io::Result<()> {
    for e in fs::read_dir(folder)?.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "nex" || x == "tmp") {
            fs::remove_file(p)?;
        }
    }
    fs::remove_dir(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_story_survives_the_disk() {
        let folder = std::env::temp_dir().join(format!("nex-test-{}", std::process::id()));
        let mut recipe = Recipe { scale: 5000, one_cell: true, start: Start::Pick(77), map: MapPlan::default(), seed: 9, balance: crate::world::BALANCE };
        recipe.map.areas[2] = Wish::Never;
        let story = Story {
            recipe,
            age: 1234.5,
            tick: 37035,
            kinds: [4, 3, 2, 1],
            history: vec![[0, 1, 2, 3, 4], [30, 5, 6, 7, 8]],
            history_every: 30,
            events: vec![Event { age: 60.0, what: SPECIES_GONE, species: 3 }],
        };
        let raw: Vec<u8> = (0..CHUNK + 12345).map(|n| (n / 7 % 251) as u8).collect();
        for _ in 0..KEEP + 3 {
            write_raw(&folder, &story, &raw).unwrap();
        }
        let all = moments(&folder);
        assert_eq!(all.len(), KEEP);
        assert!(all[0].path.ends_with("000001.nex") && all[KEEP - 1].path.ends_with(format!("{:06}.nex", KEEP + 3)));
        assert_eq!((all[0].alive, all[0].age), (10, 1234.5));
        let (back, bytes) = read(&all[0].path).unwrap();
        assert!(back == story && bytes == raw);
        // A cut-off file is an error, not a crash.
        let whole = fs::read(&all[1].path).unwrap();
        fs::write(&all[1].path, &whole[..whole.len() / 2]).unwrap();
        assert!(read(&all[1].path).is_err());
        delete(&folder).unwrap();
        assert!(!folder.exists());
    }

    #[test]
    fn old_moments_thin_out() {
        // A night of saving every two minutes.
        let mut when = Vec::new();
        for n in 0..300u64 {
            when.push(n * 120);
            if let Some(gone) = least_useful(&when, n * 120) {
                when.remove(gone);
            }
        }
        assert_eq!((when.len(), when[0], when[KEEP - 1]), (KEEP, 0, 299 * 120));
        assert!(299 * 120 - when[KEEP - 2] <= 600, "recent moments are close together: {when:?}");
        assert!(when[1] < 299 * 60, "old times are covered too: {when:?}");
    }
}
