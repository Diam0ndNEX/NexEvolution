//! Worlds on disk. Every world has a folder with the moments it can be rewound to.
use crate::{
    map::{MapPlan, Wish},
    pack,
    species::{Genes, Start, GENES_3, GENES_4, GENES_7, GENES_9, OLDER_GENES, PLAIN},
    tale::Tale,
    tree::{Event, Line, Tree},
    world::{rows, Balance, Export, Recipe, MUTATION},
};
use bytemuck::{Pod, Zeroable};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

const MAGIC: [u8; 8] = *b"NEXWORLD";
/// Goes up whenever a change to the game would make older saves behave wrongly.
/// Version 1, without genes and family tree, and version 2, with fewer senses and no gene switches, can still be read.
/// Seas that change by themselves and have landmarks came with version 6, nitrate, methane, rust and chalk with version 7,
/// genes for living together with version 8, and brains with more senses and thoughts with version 9. With version 12 cells
/// remember more: their tank of nitrate, and how used they are to light, heat and stress. With version 13 water holds hydrogen. Since version 11 a
/// world can have more species than fit into the first table, and more slots than it began with.
const VERSION: u32 = 13;
/// Marks a sea without landmarks since version 7, where only the kind of file no longer tells.
const CLASSIC: u32 = 1 << 31;
/// This bit of the version number tells that everything behind the header is packed as in pack.rs.
/// Older games then see a version that is too new for them.
const PACKED: u32 = 1 << 31;
/// The largest world on the card that is read, so that a damaged file can't ask for all memory.
const MOST_RAW: u64 = 1 << 33;
/// The most bytes the notes about a world may have.
const MOST_TALE: u64 = 1 << 30;
/// How many moments a world keeps.
const KEEP: usize = 12;
/// The file with the name that the player gave a world.
const NAME: &str = "name.txt";
/// How much space the moments of one world may take, as long as three of them are left.
const MOST_BYTES: u64 = 2_000_000_000;
const CHUNK: usize = 4 << 20;

/// The step it was taken at, then plants, grazers, hunters and simple cells.
pub type Count = [u32; 5];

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
/// What version 2 added.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct More {
    lines: u32,
    mutation: f32,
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
    /// Empty for worlds that were saved before species could change.
    pub tree: Tree,
    pub tale: Tale,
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

/// Where the player's pictures go. A test with a home of its own keeps them there.
pub fn pictures(home: &Path) -> PathBuf {
    let own = std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Pictures")).filter(|p| cfg!(windows) && p.is_dir() && home == self::home());
    own.map_or_else(|| home.join("pictures"), |p| p.join("NexEvolution"))
}

/// Where films go, beside the player's other videos.
pub fn films(home: &Path) -> PathBuf {
    let own = std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Videos")).filter(|p| cfg!(windows) && p.is_dir() && home == self::home());
    own.map_or_else(|| home.join("films"), |p| p.join("NexEvolution"))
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

/// The header, and whether the rest of the file is packed.
fn head(file: &mut impl Read) -> io::Result<(Head, bool)> {
    let mut h = Head::zeroed();
    file.read_exact(bytemuck::bytes_of_mut(&mut h))?;
    let packed = h.version & PACKED != 0;
    h.version &= !PACKED;
    if h.magic != MAGIC || !(1..=VERSION).contains(&h.version) {
        return Err(bad("made by another version of the game"));
    }
    Ok((h, packed))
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
            let (h, _) = head(&mut fs::File::open(&path).ok()?).ok()?;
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

/// How many worlds can't be shown because a newer version of the game made them.
pub fn from_newer(home: &Path) -> usize {
    let newer = |p: &Path| {
        let mut h = Head::zeroed();
        fs::File::open(p).and_then(|mut f| f.read_exact(bytemuck::bytes_of_mut(&mut h))).is_ok() && h.magic == MAGIC && h.version & !PACKED > VERSION
    };
    let made = |folder: &Path| fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "nex")).any(|p| newer(&p));
    fs::read_dir(home.join("worlds")).into_iter().flatten().flatten().map(|e| e.path()).filter(|w| moments(w).is_empty() && made(w)).count()
}

/// Which moment to give up when there are too many. The first and the last always stay, and
/// recent moments stay closer together than old ones.
fn least_useful(when: &[u64], now: u64, keep: usize) -> Option<usize> {
    if when.len() <= keep {
        return None;
    }
    let gap = |i: usize| when[i + 1].saturating_sub(when[i - 1]) as f64 / (now.saturating_sub(when[i]) as f64 + 1.0);
    (1..when.len() - 1).min_by(|a, b| gap(*a).total_cmp(&gap(*b)))
}

/// Where the picture of a saved moment lies.
pub fn picture_of(moment: &Path) -> PathBuf {
    moment.with_extension("png")
}

/// Where the game's notes about the world at this moment lie.
fn tale_of(moment: &Path) -> PathBuf {
    moment.with_extension("tale")
}
fn write_tale(path: &Path, tale: &Tale) -> io::Result<()> {
    fs::write(path, pack::text(&serde_json::to_vec(tale).map_err(bad)?)?)
}
/// What a file with notes says. Older ones were packed in another way.
fn open_tale(raw: &[u8]) -> Option<Vec<u8>> {
    if pack::is_text(raw) {
        return pack::text_back(raw, MOST_TALE);
    }
    // The size comes from the file, so it is not trusted with memory.
    raw.first_chunk().filter(|n| u32::from_le_bytes(**n) < 1 << 28)?;
    lz4_flex::decompress_size_prepended(raw).ok()
}
/// Worlds from before there were notes, or with damaged ones, begin new ones.
fn read_tale(path: &Path) -> Tale {
    fs::read(path).ok().and_then(|r| open_tale(&r)).and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
}

/// The name a world goes by. Until the player picks one, its folder decides.
pub fn name(folder: &Path) -> String {
    if let Some(n) = fs::read_to_string(folder.join(NAME)).ok().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) {
        return n;
    }
    const FIRST: [&str; 24] = ["Kyma", "Vela", "Thalo", "Miro", "Nyxo", "Lumi", "Aure", "Coro", "Oru", "Zeli", "Elio", "Sira", "Naia", "Brisa", "Tethys", "Lacuna", "Halia", "Meri", "Undine", "Calypso", "Doris", "Galene", "Ondra", "Pelagia"];
    let n: u64 = folder.file_name().and_then(|n| n.to_str()).and_then(|n| n.parse().ok()).unwrap_or(0);
    FIRST[(n.wrapping_mul(2654435761) >> 7) as usize % FIRST.len()].to_string()
}
pub fn rename(folder: &Path, name: &str) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    fs::write(folder.join(NAME), name.trim())
}

/// Held while the files of a world are swapped or deleted.
static CHANGING: Mutex<()> = Mutex::new(());

/// Everything behind the header: the lists, then the parts of the world that have rows, then the rest of it.
fn write_rest(f: &mut impl Write, lists: &[u8], raw: &[u8], rows: &[(usize, usize)]) -> io::Result<()> {
    pack::write(f, lists, 0)?;
    let mut rest = raw;
    for (size, wide) in rows {
        let (part, after) = rest.split_at((*size).min(rest.len()));
        pack::write(f, part, *wide)?;
        rest = after;
    }
    pack::write(f, rest, 0)
}
/// How many bytes one line of the tree has in a file.
fn line_size(version: u32) -> usize {
    size_of::<Line>() - size_of::<Genes>() + genes_size(version)
}
/// Species had fewer genes, and before version 3 no gene switches.
fn genes_size(version: u32) -> usize {
    match version {
        10.. => size_of::<Genes>(),
        8.. => GENES_9,
        5.. => GENES_7,
        4 => GENES_4,
        3 => GENES_3,
        _ => OLDER_GENES,
    }
}
/// Undoes `write_rest`, also for files from before it. Gives the lists and the world.
fn read_rest(f: &mut impl Read, h: &Head, lines: u32, packed: bool) -> io::Result<(Vec<u8>, Vec<u8>)> {
    let size = h.history as u64 * size_of::<Count>() as u64 + h.events as u64 * size_of::<Event>() as u64 + lines as u64 * line_size(h.version) as u64;
    let (mut lists, mut raw) = (Vec::new(), Vec::new());
    if packed {
        pack::read(f, &mut lists, size)?;
        while (raw.len() as u64) < h.raw {
            pack::read(f, &mut raw, h.raw.min(MOST_RAW))?;
        }
    } else {
        f.take(size).read_to_end(&mut lists)?;
        let mut bytes = Vec::new();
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
    }
    if lists.len() as u64 != size {
        return Err(bad("the saved world is damaged"));
    }
    Ok((lists, raw))
}

/// Packs all worlds from before pack.rs, one file after the other. Every new file is read back and compared
/// before it takes the place of the old one. Runs beside the game. Returns how many bytes that saved.
pub fn repack(home: &Path) -> u64 {
    let mut saved = 0;
    sweep(home);
    for world in worlds(home) {
        for m in &world.moments {
            // A file that can't be packed stays as it is.
            for done in [repack_moment(&m.path), repack_tale(&tale_of(&m.path))] {
                saved += done.unwrap_or(0);
            }
        }
    }
    saved
}
/// Deletes what was half packed when the game was closed. Such a file lives for seconds, so one that is older
/// than a minute doesn't belong to another game that is packing now.
fn sweep(home: &Path) {
    for p in fs::read_dir(home.join("worlds")).into_iter().flatten().flatten().flat_map(|w| fs::read_dir(w.path()).into_iter().flatten().flatten()).map(|e| e.path()) {
        // Such as 000012.4711.tmp, see `swap`.
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let ours = matches!(name.split('.').collect::<Vec<_>>()[..], [n, id, "tmp"] if n.parse::<u32>().is_ok() && id.parse::<u32>().is_ok());
        let old = || fs::metadata(&p).ok()?.modified().ok()?.elapsed().ok().map(|t| t.as_secs() > 60);
        if ours && old() == Some(true) {
            let _ = fs::remove_file(&p);
        }
    }
}
/// Puts `new` in the place of a file, unless that is gone or was changed meanwhile.
fn swap(old: &Path, was: &[u8], new: &[u8], same: impl Fn(&[u8]) -> bool) -> io::Result<u64> {
    let half = old.with_extension(format!("{}.tmp", std::process::id()));
    let done = fs::File::create(&half).and_then(|mut f| f.write_all(new).and_then(|_| f.sync_all())).and_then(|_| {
        if new.len() >= was.len() || !same(&fs::read(&half)?) {
            return Err(bad("the packed file is not the same"));
        }
        let _alone = CHANGING.lock();
        let time = fs::metadata(old)?;
        if time.len() != was.len() as u64 {
            return Err(bad("the file has changed"));
        }
        if let Ok(t) = time.modified() {
            let _ = fs::File::options().write(true).open(&half).and_then(|f| f.set_modified(t));
        }
        fs::rename(&half, old)
    });
    if done.is_err() {
        let _ = fs::remove_file(&half);
    }
    done.map(|_| (was.len() - new.len()) as u64)
}
/// The header with what version 2 added, the lists and the world, just as they are in the file.
fn parts(mut f: &[u8]) -> io::Result<(Head, u32, Vec<u8>, Vec<u8>, bool)> {
    let (h, packed) = head(&mut f)?;
    let mut more = More::zeroed();
    if h.version > 1 {
        f.read_exact(bytemuck::bytes_of_mut(&mut more))?;
    }
    let (lists, raw) = read_rest(&mut f, &h, more.lines, packed)?;
    Ok((h, more.lines, lists, raw, packed))
}
fn repack_moment(path: &Path) -> io::Result<u64> {
    if head(&mut fs::File::open(path)?)?.1 {
        return Ok(0);
    }
    let was = fs::read(path)?;
    let (h, _, lists, raw, _) = parts(&was)?;
    let begins = size_of::<Head>() + if h.version > 1 { size_of::<More>() } else { 0 };
    let mut new = was[..begins].to_vec();
    new[std::mem::offset_of!(Head, version)..][..4].copy_from_slice(&(h.version | PACKED).to_le_bytes());
    write_rest(&mut new, &lists, &raw, &rows(h.version, h.scale, raw.len(), None))?;
    swap(path, &was, &new, |n| {
        // The bytes in front are the same but for the bit that tells that the rest is packed.
        let mut front = n[..begins.min(n.len())].to_vec();
        if front.len() < begins {
            return false;
        }
        front[std::mem::offset_of!(Head, version)..][..4].copy_from_slice(&h.version.to_le_bytes());
        front == was[..begins] && parts(n).is_ok_and(|p| p.2 == lists && p.3 == raw && p.4)
    })
}
fn repack_tale(path: &Path) -> io::Result<u64> {
    let was = fs::read(path)?;
    if pack::is_text(&was) {
        return Ok(0);
    }
    let text = open_tale(&was).ok_or_else(|| bad("the notes are damaged"))?;
    swap(path, &was, &pack::text(&text)?, |n| open_tale(n).is_some_and(|t| t == text))
}

/// Waits for the graphics card to hand over the world, then writes it. Runs beside the game.
/// Returns the new file.
pub fn write(folder: &Path, story: &Story, export: Export) -> io::Result<PathBuf> {
    let raw = export.read().ok_or_else(|| bad("the graphics card did not hand over the world"))?;
    write_raw(folder, story, &raw)
}

fn write_raw(folder: &Path, story: &Story, raw: &[u8]) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let r = &story.recipe;
    let (start, picked) = match r.start {
        Start::Early => (0, 0),
        Start::Full => (1, 0),
        Start::Pick(bits) => (2, bits),
    };
    let areas = pack_map(&r.map);
    let h = Head {
        magic: MAGIC,
        age: story.age,
        when: now(),
        raw: raw.len() as u64,
        version: VERSION | PACKED,
        tick: story.tick,
        scale: r.scale,
        one_cell: r.one_cell as u32,
        start,
        picked,
        areas,
        seed: r.seed,
        balance: r.balance,
        kinds: story.kinds,
        history: story.history.len() as u32,
        history_every: story.history_every,
        events: story.tree.events.len() as u32,
    };
    let more = More { lines: story.tree.lines.len() as u32, mutation: r.mutation };
    let last = fs::read_dir(folder)?.flatten().filter_map(|e| e.path().file_stem()?.to_str()?.parse::<u32>().ok()).max().unwrap_or(0);
    // Written under another name first, so a crash never leaves half a world behind.
    let half = folder.join("writing.tmp");
    let mut f = io::BufWriter::new(fs::File::create(&half)?);
    f.write_all(bytemuck::bytes_of(&h))?;
    f.write_all(bytemuck::bytes_of(&more))?;
    let lists: [&[u8]; 3] = [bytemuck::cast_slice(&story.history), bytemuck::cast_slice(&story.tree.events), bytemuck::cast_slice(&story.tree.lines)];
    write_rest(&mut f, &lists.concat(), raw, &rows(VERSION, r.scale, raw.len(), crate::world::slots_in(r, raw.len())))?;
    f.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    let path = folder.join(format!("{:06}.nex", last + 1));
    let _alone = CHANGING.lock();
    // The notes come first: a moment without them would lose them.
    write_tale(&tale_of(&path), &story.tale)?;
    fs::rename(&half, &path)?;
    let mut all = moments(folder);
    // Large worlds keep fewer moments, so that they don't fill the disk.
    let room = |all: &[Moment]| if all.iter().map(|m| m.bytes).sum::<u64>() > MOST_BYTES { 3.max(all.len() - 1) } else { KEEP };
    while let Some(n) = least_useful(&all.iter().map(|m| m.when).collect::<Vec<_>>(), now(), room(&all).min(KEEP)) {
        fs::remove_file(&all[n].path)?;
        let _ = fs::remove_file(picture_of(&all[n].path));
        let _ = fs::remove_file(tale_of(&all[n].path));
        all.remove(n);
    }
    Ok(path)
}

/// Reads up to `n` things. The number comes from the file, so it is not trusted with memory.
fn list<T: Pod>(f: &mut impl Read, n: u32) -> io::Result<Vec<T>> {
    let size = size_of::<T>();
    let mut bytes = Vec::new();
    f.take(n as u64 * size as u64).read_to_end(&mut bytes)?;
    Ok(bytemuck::pod_collect_to_vec(&bytes[..bytes.len() / size * size]))
}

/// A world keeps the numbers of its food chain. Those that nobody chose follow the game, so that older worlds get what was
/// learned since.
fn today(balance: Balance) -> Balance {
    const BEFORE: [Balance; 3] = [[1.5, 1.7, 0.02, 0.008, 130.0, 60.0, 40.0, 150.0], [1.3, 1.3, 0.03, 0.03, 80.0, 40.0, 60.0, 150.0], [1.3, 1.1, 0.03, 0.07, 80.0, 40.0, 60.0, 150.0]];
    if BEFORE.contains(&balance) { crate::world::BALANCE } else { balance }
}
/// The plan of the sea. Its first 23 bits stand above the last wish, and the others above the one before.
fn pack_map(map: &MapPlan) -> [u32; 6] {
    let mut areas = map.areas.map(|w| w as u32);
    if map.classic {
        areas[5] |= CLASSIC;
    } else {
        areas[5] |= ((map.pack() & 0x7f_ffff) as u32) << 8;
        areas[4] |= ((map.pack() >> 23) as u32) << 8;
    }
    areas
}
fn unpack_map(from: [u32; 6], version: u32) -> MapPlan {
    let areas = from.map(|n| Wish::ALL[(n & 255) as usize % 3]);
    if version > 5 && from[5] & CLASSIC == 0 { MapPlan::unpack(areas, (from[5] >> 8) as u64 | ((from[4] >> 8) as u64) << 23) } else { MapPlan::classic(areas) }
}
/// The beginning of a file: what kind of world it holds.
fn begin(f: &mut impl Read) -> io::Result<(Head, More, Recipe, bool)> {
    let (h, packed) = head(f)?;
    let map = unpack_map(h.areas, h.version);
    // Worlds from before evolution start to evolve now.
    let mut more = More { lines: 0, mutation: MUTATION };
    if h.version > 1 {
        f.read_exact(bytemuck::bytes_of_mut(&mut more))?;
    }
    let start = match h.start {
        0 => Start::Early,
        1 => Start::Full,
        _ => Start::Pick(h.picked),
    };
    let recipe = Recipe { scale: h.scale, one_cell: h.one_cell != 0, start, map, seed: h.seed, balance: today(h.balance), mutation: more.mutation };
    Ok((h, more, recipe, packed))
}
/// How the world of this moment was made.
pub fn recipe(path: &Path) -> io::Result<Recipe> {
    begin(&mut fs::File::open(path)?).map(|b| b.2)
}

pub fn read(path: &Path) -> io::Result<(Story, Vec<u8>)> {
    let mut f = io::BufReader::new(fs::File::open(path)?);
    let (h, more, recipe, packed) = begin(&mut f)?;
    let (lists, raw) = read_rest(&mut f, &h, more.lines, packed)?;
    let mut f = &lists[..];
    let history: Vec<Count> = list(&mut f, h.history)?;
    let events: Vec<Event> = list(&mut f, h.events)?;
    let lines: Vec<Line> = if h.version > 9 {
        list(&mut f, more.lines)?
    } else {
        let had = genes_size(h.version);
        let missing = size_of::<Genes>() - had;
        let size = size_of::<Line>() - missing;
        let mut old = Vec::new();
        f.take(more.lines as u64 * size as u64).read_to_end(&mut old)?;
        let upto = std::mem::offset_of!(Line, genes) + had;
        let plain = bytemuck::bytes_of(&PLAIN);
        let new: Vec<u8> = old.chunks_exact(size).flat_map(|l| [&l[..upto], &plain[plain.len() - missing..], &l[upto..]].concat()).collect();
        let mut lines: Vec<Line> = bytemuck::pod_collect_to_vec(&new);
        if h.version < 5 {
            lines.iter_mut().for_each(|l| l.genes = l.genes.with_enzymes());
        }
        lines
    };
    Ok((Story { recipe, age: h.age, tick: h.tick, kinds: h.kinds, history, history_every: h.history_every, tree: Tree::new(lines, events), tale: read_tale(&tale_of(path)) }, raw))
}

/// Removes a saved world. Only files that the game made are deleted.
pub fn delete(folder: &Path) -> io::Result<()> {
    // Older versions noted here which challenge a world belonged to.
    let _ = fs::remove_file(folder.join("challenge.txt"));
    let _alone = CHANGING.lock();
    for e in fs::read_dir(folder)?.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "nex" || x == "tmp" || x == "png" || x == "tale") || p.ends_with(NAME) || crate::night::is_ours(&p) {
            fs::remove_file(p)?;
        }
    }
    fs::remove_dir(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sea_and_planet_survives_saving() {
        for form in crate::map::Form::ALL {
            for planet in crate::planet::Planet::ALL {
                let map = MapPlan { form, planet, ..Default::default() };
                assert_eq!(unpack_map(pack_map(&map), VERSION), map);
            }
        }
        let old = MapPlan::classic([Wish::Always; 6]);
        assert_eq!(unpack_map(pack_map(&old), VERSION), old);
    }
    #[test]
    fn a_story_survives_the_disk() {
        let folder = std::env::temp_dir().join(format!("nex-test-{}", std::process::id()));
        let mut recipe = Recipe { scale: 5000, one_cell: true, start: Start::Pick(77), map: MapPlan::classic([Wish::Any; 6]), seed: 9, balance: crate::world::BALANCE, mutation: 0.1 };
        recipe.map.areas[2] = Wish::Never;
        let mut story = Story {
            recipe,
            age: 1234.5,
            tick: 37035,
            kinds: [4, 3, 2, 1],
            history: vec![[0, 1, 2, 3, 4], [30, 5, 6, 7, 8]],
            history_every: 30,
            tree: Tree::new(vec![Line::new("Vela nova", bytemuck::Zeroable::zeroed(), 0, 1, 5.0)], vec![Event { age: 60.0, what: crate::tree::SPECIES_GONE, species: 0 }]),
            tale: Tale::default(),
        };
        story.tale.marks.push(crate::tale::Mark::Place { at: [1.0, 2.0], zoom: 3.0 });
        let raw: Vec<u8> = (0..CHUNK + 12345).map(|n| (n / 7 % 251) as u8).collect();
        for _ in 0..KEEP + 3 {
            let path = write_raw(&folder, &story, &raw).unwrap();
            fs::write(picture_of(&path), "picture").unwrap();
        }
        // Pictures and notes of forgotten moments go too.
        assert_eq!(fs::read_dir(&folder).unwrap().count(), KEEP * 3);
        rename(&folder, " Blue ").unwrap();
        assert_eq!(name(&folder), "Blue");
        let all = moments(&folder);
        assert_eq!(all.len(), KEEP);
        assert!(all[0].path.ends_with("000001.nex") && all[KEEP - 1].path.ends_with(format!("{:06}.nex", KEEP + 3)));
        assert_eq!((all[0].alive, all[0].age), (10, 1234.5));
        assert_eq!(super::recipe(&all[0].path).unwrap(), recipe);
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
    fn older_worlds_get_the_food_chain_of_today() {
        let own = [9.0; 8];
        assert_eq!((today([1.3, 1.1, 0.03, 0.07, 80.0, 40.0, 60.0, 150.0]), today(own)), (crate::world::BALANCE, own));
    }

    /// A file as the game wrote it before pack.rs.
    fn older(path: &Path) {
        let now = fs::read(path).unwrap();
        let (h, _, lists, raw, packed) = parts(&now).unwrap();
        assert!(packed);
        let mut old = now[..size_of::<Head>() + size_of::<More>()].to_vec();
        old[std::mem::offset_of!(Head, version)..][..4].copy_from_slice(&h.version.to_le_bytes());
        old.extend(lists);
        for part in raw.chunks(CHUNK) {
            let small = lz4_flex::block::compress(part);
            old.extend((small.len() as u32).to_le_bytes());
            old.extend(small);
        }
        fs::write(path, old).unwrap();
        let tale = tale_of(path);
        fs::write(&tale, lz4_flex::compress_prepend_size(&open_tale(&fs::read(&tale).unwrap()).unwrap())).unwrap();
    }

    #[test]
    fn older_worlds_are_packed_without_a_change() {
        let home = std::env::temp_dir().join(format!("nex-repack-{}", std::process::id()));
        let folder = home.join("worlds").join("1");
        let mut story = Story {
            recipe: Recipe { scale: 2000, one_cell: false, start: Start::Full, map: MapPlan::default(), seed: 3, balance: crate::world::BALANCE, mutation: 0.2 },
            age: 77.0,
            tick: 2310,
            kinds: [9, 8, 7, 6],
            history: vec![[0, 1, 2, 3, 4]; 50],
            history_every: 30,
            tree: Tree::new(vec![Line::new("Vela nova", bytemuck::Zeroable::zeroed(), 0, 1, 5.0)], Vec::new()),
            tale: Tale::default(),
        };
        story.tale.marks.extend((0..99).map(|n| crate::tale::Mark::Place { at: [n as f32, 2.0], zoom: 3.0 }));
        // Every third cell lives.
        let raw: Vec<u8> = (0..4_000_000u32).flat_map(|n| if n / 98 % 3 == 0 { n % 98 * 1000 + n / 98 % 50 } else { 0 }.to_le_bytes()).collect();
        let paths: Vec<PathBuf> = (0..2).map(|_| write_raw(&folder, &story, &raw).unwrap()).collect();
        paths.iter().for_each(|p| older(p));
        // One of them is damaged and has to stay as it is.
        let cut = fs::read(&paths[1]).unwrap();
        let cut = &cut[..cut.len() - 9];
        fs::write(&paths[1], cut).unwrap();
        let was = fs::metadata(&paths[0]).unwrap();
        assert!(read(&paths[0]).unwrap() == (story.clone(), raw.clone()));
        // Left behind by a game that was closed while it packed. The second one may still be in use.
        let left = [folder.join("000001.4711.tmp"), folder.join("000002.4711.tmp")];
        left.iter().for_each(|p| fs::write(p, "half").unwrap());
        fs::File::options().write(true).open(&left[0]).unwrap().set_modified(SystemTime::now() - std::time::Duration::from_secs(99)).unwrap();
        assert!(repack(&home) > 0);
        assert!(!left[0].exists() && left[1].exists());
        fs::remove_file(&left[1]).unwrap();
        assert!(read(&paths[0]).unwrap() == (story, raw));
        let is = fs::metadata(&paths[0]).unwrap();
        assert!(is.len() < was.len() && is.modified().unwrap() == was.modified().unwrap());
        assert!(fs::read(&paths[1]).unwrap() == cut && repack(&home) == 0);
        // Two moments with their notes, and nothing half done.
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 4);
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn worlds_of_newer_versions_are_counted() {
        let home = std::env::temp_dir().join(format!("nex-newer-{}", std::process::id()));
        for (n, version) in [(1, VERSION), (2, VERSION + 1), (3, VERSION + 5)] {
            let folder = home.join("worlds").join(n.to_string());
            fs::create_dir_all(&folder).unwrap();
            let h = Head { magic: MAGIC, version, ..Head::zeroed() };
            fs::write(folder.join("000001.nex"), bytemuck::bytes_of(&h)).unwrap();
        }
        assert_eq!((worlds(&home).len(), from_newer(&home)), (1, 2));
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn old_moments_thin_out() {
        // A night of saving every two minutes.
        let mut when = Vec::new();
        for n in 0..300u64 {
            when.push(n * 120);
            if let Some(gone) = least_useful(&when, n * 120, KEEP) {
                when.remove(gone);
            }
        }
        assert_eq!((when.len(), when[0], when[KEEP - 1]), (KEEP, 0, 299 * 120));
        assert!(299 * 120 - when[KEEP - 2] <= 600, "recent moments are close together: {when:?}");
        assert!(when[1] < 299 * 60, "old times are covered too: {when:?}");
    }
}
