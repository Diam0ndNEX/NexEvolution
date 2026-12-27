//! Things to give to others: worlds as short codes, and cells as small files. The gene bank keeps its cells in the same form.
use crate::{
    map::{MapPlan, Wish},
    species::{Genes, Reactions, Start, LINKS, PARTS, PLAIN},
    world::{Recipe, BALANCE, MUTATION, SIGNALS},
};
use std::{
    io,
    path::{Path, PathBuf},
};

// ---- worlds as codes ----

/// The choices for a new world. A code holds only their places in these lists, so add new ones at the end.
pub const SIZES: [u32; 5] = [20_000, 50_000, 100_000, 200_000, 400_000];
pub const RATES: [f32; 4] = [0.0, 0.1, MUTATION, 0.9];

/// Letters and digits that can't be mistaken for each other, as Crockford chose them.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// Goes up when a world needs more than fits into the codes of today. Seas without landmarks still have the codes of
/// version 0, which are shorter.
const VERSION: u128 = 2;

/// Fills a number from its lowest bits up.
struct Bits(u128, u32);
impl Bits {
    fn put(&mut self, v: u32, bits: u32) {
        self.0 |= (v as u128) << self.1;
        self.1 += bits;
    }
    fn take(&mut self, bits: u32) -> u32 {
        let v = self.0 & ((1 << bits) - 1);
        self.0 >>= bits;
        v as u32
    }
}
/// Eight bits that notice a wrong letter.
fn check(v: u128) -> u32 {
    let mut h = 0x9e37_79b9u32;
    for n in 0..4 {
        h = (h ^ (v >> (32 * n)) as u32).wrapping_mul(0x85eb_ca6b).rotate_left(13);
    }
    (h ^ h >> 16) & 255
}

/// Letters that make the same sea with the same first cells anywhere: sixteen, or 21 with a choice of organelles.
/// None if the world was made with numbers that the menu doesn't offer.
pub fn code(r: &Recipe) -> Option<String> {
    let size = SIZES.iter().position(|s| *s == r.scale)? as u32;
    let rate = RATES.iter().position(|v| *v == r.mutation)? as u32;
    if r.balance != BALANCE {
        return None;
    }
    let (start, picked) = match r.start {
        Start::Early => (0, None),
        Start::Full => (1, None),
        Start::Pick(bits) => (2, Some(bits & 0xff_ffff)),
    };
    if r.map.classic && size > 3 {
        return None;
    }
    let mut b = Bits(if r.map.classic { 0 } else if usual(&r.map) { 1 } else { VERSION }, 3);
    b.put(start, 2);
    b.put(r.seed, 32);
    b.put(Wish::pack(&r.map.areas), 10);
    b.put(r.one_cell as u32, 1);
    b.put(size & 3, 2);
    b.put(rate, 2);
    if !r.map.classic {
        let map = r.map.pack();
        b.put((map & 0x1ffff) as u32, 17);
        // One bit for the largest worlds, and two for how large the sea is.
        b.put(size >> 2 | ((map >> 17 & 3) as u32) << 1, 3);
        // Only other planets and the newer shapes need a longer code.
        if !usual(&r.map) {
            b.put((map >> 19) as u32, 20);
        }
    }
    if let Some(p) = picked {
        b.put(p, 25);
    }
    b.put(check(b.0), 8);
    let letters: Vec<u8> = (0..b.1 / 5).map(|n| LETTERS[(b.0 >> (5 * n)) as usize & 31]).collect();
    Some(letters.chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join("-"))
}

/// Whether its plan fits into the short code.
fn usual(map: &MapPlan) -> bool { map.pack() >> 19 == 0 }

/// The world behind a code, however it was typed.
pub fn decode(text: &str) -> Option<Recipe> {
    let mut b = Bits(0, 0);
    for c in text.chars().filter(|c| !c.is_whitespace() && *c != '-') {
        let c = match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        if b.1 >= 125 {
            return None;
        }
        b.put(LETTERS.iter().position(|l| *l as char == c)? as u32, 5);
    }
    let long = b.1;
    let (start, body) = (b.0 >> 3 & 3, b.0 & ((1u128 << long.checked_sub(8)?) - 1));
    let version = b.0 & 7;
    if version > VERSION || long != if start == 2 { 85 } else { 60 } + 20 * version as u32 || (b.0 >> (long - 8)) as u32 != check(body) {
        return None;
    }
    b.take(5);
    let seed = b.take(32);
    let areas = Wish::unpack(b.take(10));
    let one_cell = b.take(1) == 1;
    let (size, mutation) = (b.take(2), RATES[b.take(2) as usize]);
    let (map, size) = if version == 0 { (MapPlan::classic(areas), size)
    } else {
        let (map, more) = (b.take(17), b.take(3));
        let planet = if version > 1 { b.take(20) } else { 0 };
        (MapPlan::unpack(areas, (map | (more >> 1) << 17) as u64 | (planet as u64) << 19), size | (more & 1) << 2)
    };
    let scale = *SIZES.get(size as usize)?;
    let start = match start {
        0 => Start::Early,
        1 => Start::Full,
        2 => Start::Pick(b.take(24)),
        _ => return None,
    };
    Some(Recipe { scale, one_cell, start, map, seed, balance: BALANCE, mutation })
}

// ---- cells ----

/// A cell that the player keeps, for every world.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub name: String,
    pub genes: Genes,
    /// The links it was born with, or nothing for the instincts of its kind.
    pub brain: Vec<u32>,
    /// Where it comes from, if it is not in the bank itself.
    pub file: Option<PathBuf>,
}
impl Kept {
    /// Tidying genes twice can shift them by a hair, so nearly equal is equal.
    pub fn same(&self, other: &Kept) -> bool {
        (&self.name, &self.brain) == (&other.name, &other.brain) && crate::species::distance(&self.genes, &other.genes) < 0.01 && (self.genes.hue - other.genes.hue).abs() < 1e-3
    }
    /// One line: the name, all numbers of the genes, and the brain.
    fn line(&self) -> String {
        let g = &self.genes;
        let numbers = g.want.iter().chain([&g.size, &g.hue, &g.life, &g.skin_light, &g.skin_vent, &g.taste]).copied().chain(bytemuck::cast::<_, [f32; 12]>(g.switches)).chain([g.warm, g.helper, g.repair, g.glow]).chain(g.arms).chain(g.form).chain(g.coat).chain([g.rear]).chain([g.spikes, g.nitro, g.cannibal]).chain(g.eat).chain(g.walls).chain(g.cut).chain(g.skin).chain([g.ether, g.outside, g.leftover, g.odor]).chain(g.kinds).chain(g.ill).chain(g.bond).chain(g.guest).chain(g.pact);
        let numbers = numbers.map(|v| v.to_string());
        let brain = (!self.brain.is_empty()).then(|| self.brain.iter().fold("b".to_string(), |t, l| t + &format!("{l:08x}")));
        std::iter::once(self.name.clone()).chain(numbers).chain(brain).collect::<Vec<_>>().join("\t")
    }
    /// Reads such a line. It may come from anyone, so nothing in it is trusted.
    fn read(line: &str) -> Option<Self> {
        let mut parts = line.split('\t');
        // The tree of life has room for 32 bytes.
        let name: String = parts.next()?.chars().filter(|c| c.is_ascii_alphanumeric() || " -'".contains(*c)).take(31).collect();
        let name = if name.trim().is_empty() { "Vita".to_string() } else { name.trim().to_string() };
        let v: Vec<f32> = parts.clone().map_while(|p| p.trim().parse().ok()).collect();
        let [size, hue, life, skin_light, skin_vent, taste] = *v.get(PARTS..)?.first_chunk()?;
        // Cells that were kept by an earlier version end here or somewhere behind.
        let mut more = PLAIN;
        let given = bytemuck::cast_slice(&v[PARTS + 6..]);
        let all = bytemuck::bytes_of_mut(&mut more);
        let n = given.len().min(all.len());
        all[..n].copy_from_slice(&given[..n]);
        let Reactions { switches, warm, helper, repair, glow, arms, form, coat, rear, spikes, nitro, cannibal, eat, walls, cut, skin, ether, outside, leftover, odor, kinds, ill, bond, guest, pact, sea, lodge } = more;
        let genes = Genes { want: *v.first_chunk()?, size, hue, life, kind: 0, skin_light, skin_vent, taste, home: -1.0, switches, warm, helper, repair, glow, arms, form, coat, rear, spikes, nitro, cannibal, eat, walls, cut, skin, ether, outside, leftover, odor, kinds, ill, bond, guest, pact, sea, lodge };
        let brain = parts.find_map(|b| b.trim().strip_prefix('b')).filter(|b| b.len() == LINKS * 8 && b.is_ascii());
        let link = |n: usize| u32::from_str_radix(&brain?[n * 8..][..8], 16).ok();
        // Each link starts at one of the signals and ends at one of those that a cell decides.
        let brain: Option<Vec<u32>> = (0..LINKS).map(|n| link(n).map(|l| {
            let to = l >> 8 & 63;
            let to = if (16..32).contains(&to) || to >= 56 { to } else { 16 + (to & 15) };
            l & 0xffff_0000 | to << 8 | (l & 0xff) % SIGNALS as u32
        })).collect();
        Some(Self { name, genes: if v.len() < PARTS + 6 + 64 { genes.tidy().with_enzymes() } else { genes.tidy() }, brain: brain.unwrap_or_default(), file: None })
    }
}

const BANK: &str = "genes.txt";
pub fn write_bank(home: &Path, all: &[Kept]) -> io::Result<()> {
    std::fs::create_dir_all(home)?;
    // Written beside the old one first, so that nothing is lost if the power goes out.
    let half = home.join("genes.half");
    std::fs::write(&half, all.iter().filter(|k| k.file.is_none()).map(Kept::line).collect::<Vec<_>>().join("\n"))?;
    std::fs::rename(half, home.join(BANK))
}
pub fn read_bank(home: &Path) -> Vec<Kept> {
    std::fs::read_to_string(home.join(BANK)).unwrap_or_default().lines().filter_map(Kept::read).collect()
}

const FIRST_LINE: &str = "NexEvolution cell 1";
const ENDING: &str = "nexcell";
/// No honest cell file is larger than this.
const MOST_BYTES: u64 = 20_000;

/// The folder for cells to give away, and for those from others.
pub fn cells(home: &Path) -> PathBuf {
    let own = std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Documents")).filter(|p| cfg!(windows) && p.is_dir());
    own.map_or_else(|| home.join("cells"), |p| p.join("NexEvolution"))
}
/// Writes a cell as a file and returns its place. An older file stays as it is.
pub fn write_cell(folder: &Path, cell: &Kept) -> io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    let text = format!("{FIRST_LINE}\n{}\n", cell.line());
    let mut n = 1;
    loop {
        let path = folder.join(if n == 1 { format!("{}.{ENDING}", cell.name) } else { format!("{} {n}.{ENDING}", cell.name) });
        match std::fs::read_to_string(&path) {
            Ok(old) if old == text => return Ok(path),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return std::fs::write(&path, text).map(|_| path),
            _ => n += 1,
        }
        if n > 999 {
            return Err(io::Error::other(folder.display().to_string()));
        }
    }
}
pub fn read_cell(path: &Path) -> Option<Kept> {
    let small = std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= MOST_BYTES);
    let text = std::fs::read_to_string(path).ok().filter(|_| small)?;
    let mut lines = text.lines();
    let cell = lines.next()?.trim_start_matches('\u{feff}').trim_end() == FIRST_LINE;
    let kept = Kept::read(lines.next()?).filter(|_| cell)?;
    Some(Kept { file: Some(path.to_path_buf()), ..kept })
}
/// All cells in a folder, by name.
pub fn read_cells(folder: &Path) -> Vec<Kept> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == ENDING)).collect();
    paths.sort();
    paths.iter().take(500).filter_map(|p| read_cell(p)).collect()
}
/// Shows a folder in the file manager.
pub fn open_folder(folder: &Path) {
    let _ = std::fs::create_dir_all(folder);
    let program = if cfg!(windows) { "explorer" } else { "xdg-open" };
    if let Err(e) = std::process::Command::new(program).arg(folder).spawn() {
        crate::report_error(&e.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{map::{Form, Size}, nature::Wild, planet::Planet};

    #[test]
    fn a_code_makes_the_same_world() {
        let mut d = crate::species::Dice(3);
        let mut any = |n: u32| (d.roll() * n as f32) as u32 % n;
        for _ in 0..500 {
            let areas = std::array::from_fn(|_| Wish::ALL[any(3) as usize]);
            let new = MapPlan { areas, lands: std::array::from_fn(|_| Wish::ALL[any(3) as usize]), wonders: std::array::from_fn(|_| Wish::ALL[any(3) as usize]), form: Form::ALL[any(11) as usize], size: Size::ALL[any(4) as usize], planet: Planet::ALL[any(32) as usize], wild: Wild::ALL[any(4) as usize], classic: false };
            let map = if any(2) == 1 { new } else { MapPlan::classic(areas) };
            let r = Recipe {
                scale: SIZES[any(if map.classic { 4 } else { 5 }) as usize],
                one_cell: any(2) == 1,
                start: [Start::Early, Start::Full, Start::Pick(any(1 << 24))][any(3) as usize],
                map,
                seed: any(1 << 16) << 16 | any(1 << 16),
                balance: BALANCE,
                mutation: RATES[any(4) as usize],
            };
            let c = code(&r).unwrap();
            assert_eq!(c.len(), if matches!(r.start, Start::Pick(_)) { 21 } else { 14 } + if r.map.classic { 0 } else if usual(&r.map) { 5 } else { 10 });
            assert_eq!(decode(&c), Some(r), "{c}");
            assert_eq!(decode(&format!(" {} ", c.to_lowercase().replace('-', " ").replace('0', "o"))), Some(r));
            // One wrong letter is noticed nearly always, and a missing one always.
            assert!(decode(&c[1..]).is_none());
        }
        let r = Recipe { scale: 100_000, one_cell: false, start: Start::Full, map: MapPlan::classic([Wish::Any; 6]), seed: 7, balance: BALANCE, mutation: MUTATION };
        let c = code(&r).unwrap();
        let wrong = (0..c.len()).filter(|n| &c[*n..*n + 1] != "-").flat_map(|n| LETTERS.iter().map(move |l| (n, *l as char)));
        let missed = wrong.filter(|(n, l)| decode(&format!("{}{l}{}", &c[..*n], &c[n + 1..])).is_some_and(|w| w != r)).count();
        assert!(missed < 8, "{missed} of 372 wrong letters were not noticed");
        for t in ["", "-", "HELLO", "!!!!-!!!!-!!!!", "ZZZZ-ZZZZ-ZZZZ-ZZZZ-ZZZZ-ZZZZ-ZZZZ-ZZZZ"] {
            assert_eq!(decode(t), None);
        }
        assert_eq!(code(&Recipe { scale: 1234, ..r }), None);
    }

    fn some_cells() -> Vec<Kept> {
        let mut genes = <Genes as bytemuck::Zeroable>::zeroed();
        genes.want = [1.0 / PARTS as f32; PARTS];
        (genes.size, genes.hue, genes.life, genes.taste) = (300.0, 0.4, 900.0, 0.8);
        (genes.warm, genes.helper, genes.repair) = (1.2, 0.4, 0.6);
        let brain = (0..LINKS as u32).map(|n| n % 48 | (16 + n % 16) << 8 | (n * 500) << 16).collect();
        vec![Kept { name: "Vela mira".into(), genes: genes.tidy(), brain, file: None }, Kept { name: "Vela alta".into(), genes: Genes { hue: 0.1, ..genes }.tidy(), brain: vec![], file: None }]
    }

    #[test]
    fn genes_survive_the_bank() {
        let home = std::env::temp_dir().join(format!("nexevolution-bank-{}", std::process::id()));
        let all = some_cells();
        write_bank(&home, &all).unwrap();
        let back = read_bank(&home);
        assert_eq!(back.len(), 2);
        for (a, b) in all.iter().zip(&back) {
            assert!(a.same(b) && a.genes.kind == b.genes.kind && (a.genes.warm, a.genes.repair) == (b.genes.warm, b.genes.repair));
        }
        std::fs::write(home.join(BANK), "broken\t1\t2\n").unwrap();
        assert!(read_bank(&home).is_empty());
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn cells_travel_as_files() {
        let folder = std::env::temp_dir().join(format!("nexevolution-cells-{}", std::process::id()));
        let all = some_cells();
        for c in &all {
            let path = write_cell(&folder, c).unwrap();
            assert_eq!(write_cell(&folder, c).unwrap(), path, "the same cell needs no second file");
        }
        assert!(write_cell(&folder, &Kept { brain: vec![], ..all[0].clone() }).unwrap().ends_with("Vela mira 2.nexcell"));
        let back = read_cells(&folder);
        assert_eq!(back.len(), 3);
        assert!(back.iter().any(|c| c.same(&all[0])) && back.iter().any(|c| c.same(&all[1])));
        // Broken and hostile files do no harm.
        let odd = folder.join("odd.nexcell");
        for text in ["", "something else\nx", "NexEvolution cell 1\n", "NexEvolution cell 1\nx\t1\t2"] {
            std::fs::write(&odd, text).unwrap();
            assert!(read_cell(&odd).is_none());
        }
        std::fs::write(&odd, format!("{FIRST_LINE}\n../../evil:name|that goes on for much too long{}\tb{}", "\tNaN".repeat(PARTS + 6), "f".repeat(LINKS * 8))).unwrap();
        let c = read_cell(&odd).unwrap();
        assert!(c.name.len() <= 32 && !c.name.contains(['/', ':', '|']) && c.genes.want.iter().all(|w| w.is_finite()));
        assert!(c.brain.iter().all(|l| ((16..32).contains(&(l >> 8 & 0xff)) || (56..64).contains(&(l >> 8 & 0xff))) && l & 0xff < SIGNALS as u32));
        // A cell from before they had switches.
        std::fs::write(&odd, format!("{FIRST_LINE}\nVela{}\tb{}", "\t0.5".repeat(PARTS + 6), "00000105".repeat(LINKS))).unwrap();
        let c = read_cell(&odd).unwrap();
        assert!(c.brain == [0x1105; LINKS] && c.genes.helper == PLAIN.helper);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
