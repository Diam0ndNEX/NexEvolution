//! The library: everything that species can be searched by, collected and compared. A `Trait` is one thing that a
//! species can have, such as a way of life, a home or an organelle. The search, the categories, the tags, the
//! library of parts and the album all go through the same list, so a new trait shows up everywhere by itself.
use crate::groups::{Group, SOURCES};
use crate::lang::both;
use crate::map::AREAS;
use crate::species::{Genes, JOBS, ORGANELLES};
use crate::tale::{self, Folk, Tale, TRAITS};
use crate::tree::{Line, Tree, NONE};
use crate::parts::{self, VERSIONS};
use crate::types::Type;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

/// The groups that traits stand in, in this order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Life,
    Cell,
    Food,
    Movement,
    Home,
    Guard,
    Build,
    Part,
    Variant,
    Tag,
}
impl Section {
    pub const ALL: [Section; 10] = [Section::Life, Section::Cell, Section::Food, Section::Movement, Section::Home, Section::Guard, Section::Build, Section::Part, Section::Variant, Section::Tag];
    pub fn name(self) -> &'static str {
        match self {
            Section::Life => "Way of life",
            Section::Cell => "Cell type",
            Section::Food => "Food",
            Section::Movement => "Movement",
            Section::Home => "Home",
            Section::Guard => "Weapons and defences",
            Section::Build => "Size and build",
            Section::Part => "Organelles",
            Section::Variant => "Kinds of parts",
            Section::Tag => "Stands out",
        }
    }
}

/// How to find out whether a species has a trait.
#[derive(Clone, Copy)]
enum Test {
    Group(Group),
    /// It gets at least a tenth of its food from this one of the `SOURCES`.
    Source(usize),
    /// It lives in this one of the `AREAS`.
    Area(usize),
    /// It builds this organelle.
    Part(usize),
    /// It is a cell of this type.
    Type(Type),
    /// It has this one of the `VERSIONS` of a part.
    Version(usize),
    /// Something that the genes alone decide.
    Genes(fn(&Genes) -> bool),
    Seen(fn(&Sight) -> bool),
}
pub struct Trait {
    pub section: Section,
    pub name: &'static str,
    /// What it is good for, or nothing.
    pub about: &'static str,
    /// Other words for it in both languages, in small letters.
    words: &'static str,
    test: Test,
    /// It has a place in the album.
    pub album: bool,
}
/// The least share of the body that counts as having an organelle.
const LEAST: f32 = 0.004;
impl Trait {
    /// Whether genes alone tell who has it, so that it can be followed through the tree of life.
    pub fn inherited(&self) -> bool {
        matches!(self.test, Test::Part(_) | Test::Type(_) | Test::Version(_) | Test::Genes(_))
    }
    pub fn in_genes(&self, g: &Genes) -> bool {
        match self.test {
            Test::Part(n) => g.want[n] > LEAST,
            Test::Genes(f) => f(g),
            Test::Type(t) => Type::of(g) == t,
            Test::Version(n) => {
                // Nitroplasts live on their own. Every other kind needs the part that it is a kind of.
                let v = &VERSIONS[n];
                (v.part == parts::WHOLE || v.name == "Nitroplasts" || g.want[v.part] > LEAST) && (v.of)(g) > SOME
            }
            _ => false,
        }
    }
    fn on(&self, s: &Sight) -> bool {
        match self.test {
            Test::Group(g) => s.group == g,
            Test::Source(n) => s.folk.diet[n] >= 0.1,
            Test::Area(n) => s.areas[n],
            Test::Seen(f) => f(s),
            _ => self.in_genes(&s.line.genes),
        }
    }
}

/// Everything that a test can look at.
struct Sight<'a> {
    line: &'a Line,
    folk: &'a Folk,
    group: Group,
    /// How its cells are on average, or none if nobody has looked yet. In the order of census.wgsl.
    traits: Option<[f32; TRAITS]>,
    areas: [bool; 6],
    /// How many of the 96 fields of the map it lives in.
    fields: u32,
    age: f64,
    all: &'a Crowd,
}
/// The living species together, to tell what is a lot.
#[derive(Default)]
struct Crowd {
    /// A quarter of them have less than the first number, and a quarter more than the last. The middle is the median.
    size: [f32; 3],
    speed: [f32; 3],
    fastest: f32,
    most: u32,
}
impl Sight<'_> {
    fn speed(&self) -> f32 {
        self.traits.map_or(0.0, |t| t[1])
    }
    fn deep(&self) -> f32 {
        self.traits.map_or(-1.0, |t| t[3])
    }
}

/// All traits. Their places in this list are only good while the game runs. What is saved goes by name.
pub fn traits() -> &'static [Trait] {
    static ALL: OnceLock<Vec<Trait>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = Vec::new();
        let mut add = |section, name, about, words, album, test| all.push(Trait { section, name, about, words, test, album });
        for g in Group::ALL {
            let words = match g {
                Group::Plant => "plant pflanze alga algae alge",
                Group::Hunter | Group::TopHunter | Group::GreenHunter | Group::Cannibal => "hunter jager predator rauber",
                Group::Grazer | Group::GreenGrazer => "grazer weideganger",
                _ => "",
            };
            add(Section::Life, g.name(), "", words, g != Group::Unknown, Test::Group(g));
        }
        use Section::*;
        for (name, words, test) in KINDS_OF_CELL {
            add(Cell, name, "", words, true, Test::Genes(test));
        }
        for t in Type::ALL {
            let words = match t {
                Type::GreenFlagellate => "euglena",
                Type::PlantCell => "pflanzenzelle",
                Type::AnimalLike => "animal tierzelle",
                Type::Fungus => "fungus fungi pilz pilze",
                _ => "",
            };
            add(Cell, t.name(), "", words, true, Test::Type(t));
        }
        const EAT: [&str; 8] = ["sun sunlight sonne sonnenlicht green grun photosynthesis fotosynthese", "sulfur schwefel", "", "carrion aas remains reste", "herbivore pflanzenfresser vegetarian", "carnivore fleischfresser", "", ""];
        for (n, s) in SOURCES.into_iter().enumerate() {
            add(Food, s, "", EAT[n], false, Test::Source(n));
        }
        add(Food, "Hunts others", "", "hunts jagt", false, Test::Seen(|s| s.folk.diet[4..].iter().sum::<f32>() >= 0.2 || s.folk.diet == [0.0; 8] && matches!(s.line.genes.kind, 1 | 2)));
        for (name, words, test) in MOVES {
            add(Movement, name, "", words, false, Test::Seen(test));
        }
        for (name, about, words, album, test) in GEAR {
            add(Movement, name, about, words, album, Test::Genes(test));
        }
        for (name, words, test) in PLACES {
            add(Home, name, "", words, false, Test::Seen(test));
        }
        const LIVE: [&str; 6] = ["", "", "vulcano vulkan springs quellen vent", "ice eis icy frozen arctic", "salt salz brine sole", "cave hohle rock fels"];
        for (n, a) in AREAS.into_iter().enumerate() {
            add(Home, a, "", LIVE[n], false, Test::Area(n));
        }
        for (name, about, words, album, test) in GUARDS {
            add(Guard, name, about, words, album, Test::Genes(test));
        }
        add(Guard, "Thick skin", "", "armor armour armored armoured panzer gepanzert", false, Test::Seen(|s| s.traits.is_some_and(|t| t[2] > 0.5)));
        for (name, words, test) in BUILDS {
            add(Build, name, "", words, false, Test::Seen(test));
        }
        const PARTS: [(usize, &str); 6] = [(1, "wall wand"), (2, "kern"), (9, "chloroplast green grun"), (20, "whip geissel tail schwanz"), (21, "hairs harchen wimpern"), (22, "eye eyes auge augen")];
        for (n, o) in ORGANELLES.into_iter().enumerate() {
            add(Part, o, JOBS[n], PARTS.iter().find(|p| p.0 == n).map_or("", |p| p.1), false, Test::Part(n));
        }
        for (n, v) in VERSIONS.iter().enumerate() {
            add(Variant, v.name, v.about, "", v.name == "Nitroplasts", Test::Version(n));
        }
        for (name, words, album, test) in TAGS {
            add(Tag, name, "", words, album, Test::Seen(test));
        }
        assert!(all.len() <= 64 * NUMBERS);
        all
    })
}
type Genetic = fn(&Genes) -> bool;
type Watched = fn(&Sight) -> bool;
fn nucleus(g: &Genes) -> bool {
    g.want[2] > LEAST
}
const KINDS_OF_CELL: [(&str, &str, Genetic); 2] = [
    ("Without a nucleus", "prokaryote prokaryot prokaryotic prokaryotisch bacteria bakterien kernlos", |g| !nucleus(g)),
    ("With a nucleus", "eukaryote eukaryot eukaryotic eukaryotisch", nucleus),
];
const MOVES: [(&str, &str, Watched); 3] = [
    ("Fast", "quick schnell fast flink", |s| s.speed() > 1.0 && s.speed() >= s.all.speed[2]),
    ("Slow", "langsam", |s| s.speed() >= 1.0 && s.speed() <= s.all.speed[0]),
    ("Only drifts", "drift drifts treibt still", |s| s.traits.is_some() && s.speed() < 1.0),
];
type Gear = (&'static str, &'static str, &'static str, bool, Genetic);
/// Genes of a tenth or less show no effect worth a word.
const SOME: f32 = 0.1;
const GEAR: [Gear; 3] = [
    ("Floats", "Gas and oil lift the cell without swimming", "float gas", true, |g| g.coat[1] > SOME),
    ("Stalk", "Holds on to rock or the seabed and filters food from the water", "anchor anker", true, |g| g.coat[3] > SOME),
    ("Tail in front", "Pulls instead of pushing: slower, but it steers better", "", false, |g| g.rear > 0.6 && g.want[20] > LEAST),
];
const PLACES: [(&str, &str, Watched); 5] = [
    ("Near the surface", "surface oberflache oben top", |s| (0.0..0.25).contains(&s.deep())),
    ("Middle water", "middle mitte", |s| (0.25..0.6).contains(&s.deep())),
    ("Deep down", "deep tief tiefe tiefsee unten bottom", |s| s.deep() >= 0.6),
    ("Nearly everywhere", "everywhere uberall", |s| s.fields >= 48),
    ("In one small place", "", |s| (1..=4).contains(&s.fields)),
];
const GUARDS: [Gear; 8] = [
    ("Spikes", "Hard to swallow, and they hurt whoever does. They slow the cell down", "spike spiky spines stachel stachelig", true, |g| g.spikes > SOME),
    ("Darts", "Shot at strangers that touch it, and at attackers", "dart pfeil", true, |g| g.arms[0] > SOME),
    ("Venom", "Leaks out and hurts strangers nearby. Darts carry more of it", "venomous poison poisonous toxic giftig", true, |g| g.arms[1] > SOME),
    ("Antidote", "Takes the venom of others apart", "", false, |g| g.arms[2] > SOME),
    ("Chalk shell", "Strong armour made of carbon dioxide. It is heavy, so the cell sinks", "shell schale kalk chalk", true, |g| g.coat[0] > SOME),
    ("Snap muscles", "Shorten the body in a blink, to get away from an attacker or to leap at prey", "muscles muskeln", true, |g| g.arms[3] > SOME),
    ("Alarm light", "Flashes when attacked, which startles the attacker", "flash flashes blitz leuchtet", true, |g| g.glow > SOME),
    ("Sunscreen", "Dark pigment against harsh light. It also catches some useful light", "pigment", false, |g| g.coat[2] > SOME),
];
const BUILDS: [(&str, &str, Watched); 4] = [
    ("Large", "big gross", |s| s.size() >= s.all.size[2]),
    ("Small", "little tiny klein winzig", |s| s.size() <= s.all.size[0]),
    ("Elongated", "long lang", |s| s.line.genes.form[0] > 0.4),
    ("With arms", "arm arms arme star stern", |s| s.line.genes.form[1] > 0.3),
];
const TAGS: [(&str, &str, bool, Watched); 11] = [
    ("Giant", "riese riesen", true, |s| s.size() >= 2.5 * s.all.size[1] && s.all.size[1] > 0.0),
    ("Dwarf", "zwerg", true, |s| s.size() <= s.all.size[1] / 2.5),
    ("Fastest", "schnellste", false, |s| s.line.now > 0 && s.speed() > 1.0 && s.speed() >= s.all.fastest),
    ("Most numerous", "", false, |s| s.line.now > 0 && s.line.now >= s.all.most),
    ("Nearly extinct", "rare selten endangered bedroht", false, |s| s.line.now > 0 && s.line.peak >= 40 && s.line.now <= (s.line.peak / 20).max(10)),
    ("Living fossil", "fossil", true, |s| s.line.now > 0 && s.age >= 1800.0 && s.age - s.line.born >= 0.8 * s.age),
    ("Newcomer", "new neu", false, |s| s.line.now > 0 && s.line.born > 0.0 && s.age - s.line.born < 600.0),
    ("On the rise", "rising growing wachst", false, |s| {
        let before = s.folk.samples.iter().rev().find(|p| s.age - p.age >= 300.0);
        s.line.now >= 40 && before.is_some_and(|b| s.line.now >= 2 * b.count)
    }),
    ("Eats its own", "", false, |s| s.line.genes.cannibal > 0.5 || s.folk.diet[7] >= 0.05),
    ("Took in a lodger", "lodger untermieter symbiosis symbiose", true, |s| s.folk.fates[tale::JOINED] > 0),
    ("Died out", "extinct dead tot", false, |s| s.line.now == 0),
];
impl Sight<'_> {
    fn size(&self) -> f32 {
        self.traits.map_or(self.line.genes.size, |t| t[0])
    }
}
#[cfg(test)]
pub fn texts() -> Vec<&'static str> {
    traits().iter().flat_map(|t| [t.name, t.about]).filter(|t| !t.is_empty()).chain(Section::ALL.map(Section::name)).collect()
}

const NUMBERS: usize = 3;
/// Which traits a species has, one bit each.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Bits([u64; NUMBERS]);
impl Bits {
    pub fn has(&self, n: usize) -> bool {
        self.0[n / 64] >> (n % 64) & 1 == 1
    }
    fn set(&mut self, n: usize) {
        self.0[n / 64] |= 1 << (n % 64);
    }
}

/// One species as the library knows it.
#[derive(Clone, Debug)]
pub struct Card {
    /// Its place in the tree of life.
    pub line: usize,
    pub now: u32,
    pub size: f32,
    pub speed: f32,
    /// How long it has lived, or did live.
    pub lived: f64,
    pub bits: Bits,
}

/// Looks at all species. `fields` says which areas each field of the map has, see `Map::fields`.
pub fn catalog(tree: &Tree, tale: &Tale, fields: &[u8; 96], age: f64) -> Vec<Card> {
    let none = Folk::default();
    let folk = |n: usize| tale.folks.get(n).unwrap_or(&none);
    let mut all = Crowd::default();
    let living: Vec<usize> = (0..tree.lines.len()).filter(|n| tree.lines[*n].now > 0).collect();
    let quarters = |t: usize, or: fn(&Line) -> Option<f32>| {
        let mut v: Vec<f32> = living.iter().filter_map(|n| folk(*n).samples.last().map(|s| s.traits[t]).or(or(&tree.lines[*n]))).collect();
        v.sort_by(f32::total_cmp);
        [1, 2, 3].map(|q| v.get(v.len() * q / 4).copied().unwrap_or(0.0))
    };
    all.size = quarters(0, |l| Some(l.genes.size));
    all.speed = quarters(1, |_| None);
    // One odd cell sets no record for its species.
    all.fastest = living.iter().filter(|n| tree.lines[**n].now >= 5).filter_map(|n| folk(*n).samples.last()).map(|s| s.traits[1]).fold(0.0, f32::max);
    all.most = living.iter().map(|n| tree.lines[*n].now).max().unwrap_or(0);
    let known = |l: &Line| l.now > 0 || !l.alive() && l.notable() && l.peak > 0;
    tree.lines
        .iter()
        .enumerate()
        .filter(|(_, l)| known(l))
        .map(|(n, line)| {
            let folk = folk(n);
            let here: Vec<u8> = (0..96).filter(|i| folk.range[i / 32] >> (i % 32) & 1 == 1).map(|i| fields[i]).collect();
            let areas = std::array::from_fn(|a| !here.is_empty() && here.iter().filter(|f| *f >> a & 1 == 1).count() * 4 >= here.len());
            let s = Sight { line, folk, group: tale.group(tree, n), traits: folk.samples.last().map(|s| s.traits), areas, fields: here.len() as u32, age, all: &all };
            let mut bits = Bits::default();
            traits().iter().enumerate().filter(|(_, t)| t.on(&s)).for_each(|(k, _)| bits.set(k));
            Card { line: n, now: line.now, size: s.size(), speed: s.speed(), lived: if line.alive() { age - line.born } else { line.ended - line.born }, bits }
        })
        .collect()
}

// ---- searching ----

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Order {
    #[default]
    Number,
    Size,
    Speed,
    Age,
    Name,
}
impl Order {
    pub const ALL: [Order; 5] = [Order::Number, Order::Size, Order::Speed, Order::Age, Order::Name];
}

/// What the player looks for.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Search {
    pub text: String,
    /// Traits that were tapped, and whether they are wanted or not.
    pub picked: Vec<(usize, bool)>,
    /// Only species of this collection.
    pub shelf: Option<usize>,
    /// Only this species.
    pub only: Option<usize>,
    /// Show species that died out.
    pub gone: bool,
}
/// One thing that typed words ask for.
#[derive(Clone, PartialEq, Debug)]
pub enum Term {
    /// Any of these traits, or none of them.
    Any(Vec<usize>, bool),
    /// A part of a name, and whether it is not wanted.
    Name(String, bool),
    /// Nobody knows this word.
    Unknown(String),
}

/// Small letters without dots and accents, so that "Jäger" is also found as "jager" and "jaeger".
pub fn fold(t: &str) -> String {
    let mut o = String::new();
    for c in t.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' => o.push('a'),
            'ö' => o.push('o'),
            'ü' => o.push('u'),
            'ß' => o += "ss",
            'é' | 'è' => o.push('e'),
            _ => o.push(c),
        }
    }
    o.replace("ae", "a").replace("oe", "o").replace("ue", "u")
}
fn words_of(t: &str) -> Vec<String> {
    fold(t).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}
/// Whether two words are the same apart from their endings, as in "hunter" and "hunters".
fn alike(a: &str, b: &str) -> bool {
    let same = a.chars().zip(b.chars()).take_while(|(a, b)| a == b).count();
    let (a, b) = (a.chars().count(), b.chars().count());
    same == a.max(b) || same + 2 >= a.max(b) && (same >= 3 && same == a.min(b) || same >= 4 && same + 1 >= a.min(b))
}

struct Entry {
    /// Its name in both languages, as words.
    names: [Vec<String>; 2],
    other: Vec<String>,
}
fn dictionary() -> &'static [Entry] {
    static ALL: OnceLock<Vec<Entry>> = OnceLock::new();
    ALL.get_or_init(|| traits().iter().map(|t| Entry { names: both(t.name).map(words_of), other: words_of(t.words) }).collect())
}

/// Words that say nothing about a species.
const EMPTY: &str = "a an and the that who which with have has having is are in of on at by to live lives living all cell cells species und die der das den dem ein eine einen mit hat haben ist sind im in am an auf von zu leben lebt lebende alle zelle zellen art arten welche";
const NOT: [&str; 11] = ["without", "no", "not", "non", "never", "ohne", "kein", "keine", "keinen", "nicht", "nie"];
const EATS: [&str; 5] = ["eats", "eat", "eating", "frisst", "fressen"];
const OR: [&str; 2] = ["or", "oder"];

/// Understands what was typed. `names` are those of all species.
pub fn read<'a>(text: &str, names: impl Iterator<Item = &'a str>) -> Vec<Term> {
    let words = words_of(text);
    if words.is_empty() {
        return Vec::new();
    }
    let names: Vec<String> = names.map(fold).collect();
    // Somebody types a whole name, maybe one that the player gave.
    let whole = words.join(" ");
    let full: Vec<&String> = names.iter().filter(|n| **n == whole).collect();
    if !full.is_empty() {
        return vec![Term::Name(whole, false)];
    }
    let empty = words_of(EMPTY);
    let dictionary = dictionary();
    // After "eats" comes food. Otherwise a hunter is who hunts, not who eats hunters.
    let find = |food: bool, hit: &dyn Fn(&Entry) -> bool| -> Vec<usize> {
        let all: Vec<usize> = dictionary.iter().enumerate().filter(|(_, e)| hit(e)).map(|(n, _)| n).collect();
        let fits: Vec<usize> = all.iter().copied().filter(|n| (traits()[*n].section == Section::Food) == food).collect();
        if fits.is_empty() { all } else { fits }
    };
    let mut out: Vec<Term> = Vec::new();
    let (mut not, mut or, mut food) = (false, false, false);
    let mut i = 0;
    while i < words.len() {
        // The longest name that fits comes first, such as "green hunter" before "green".
        let phrase = (1..=5.min(words.len() - i)).rev().find_map(|n| {
            let part = &words[i..i + n];
            let same = |name: &[String]| name.len() == n && name.iter().zip(part).all(|(a, b)| alike(a, b));
            let single = n == 1 && !empty.contains(&part[0]);
            let v = find(food, &|e| (n > 1 || single) && (e.names.iter().any(|m| same(m)) || single && e.other.iter().any(|o| alike(o, &part[0]))));
            (!v.is_empty()).then_some((n, v))
        });
        let word = words[i].as_str();
        let (used, term) = if let Some((n, v)) = phrase {
            (n, Term::Any(v, not))
        } else if NOT.contains(&word) {
            not = true;
            i += 1;
            continue;
        } else if EATS.contains(&word) {
            food = true;
            i += 1;
            continue;
        } else if OR.contains(&word) {
            or = !out.is_empty();
            i += 1;
            continue;
        } else if empty.iter().any(|e| e == word) {
            i += 1;
            continue;
        } else if names.iter().any(|n| n.split(' ').any(|p| p.starts_with(word))) {
            (1, Term::Name(word.into(), not))
        } else {
            // One word of a longer name, or the beginning of a word that is still being typed.
            let begins = |w: &String| alike(w, word) || word.len() >= 3 && w.starts_with(word);
            let v = find(food, &|e| e.names.iter().flatten().chain(&e.other).any(begins));
            (1, if v.is_empty() { Term::Unknown(word.into()) } else { Term::Any(v, not) })
        };
        match (out.last_mut(), &term) {
            (Some(Term::Any(a, false)), Term::Any(b, false)) if or => a.extend(b),
            _ => out.push(term),
        }
        (not, or, food) = (false, false, false);
        i += used;
    }
    if food {
        // It eats, but nobody said whom.
        out.push(Term::Any(dictionary.iter().enumerate().filter(|e| traits()[e.0].name == "Hunts others").map(|e| e.0).collect(), not));
    }
    out
}

/// The species that fit. Traits that were tapped or typed all have to be there.
pub fn find<'a>(cards: &'a [Card], tree: &Tree, tale: &Tale, s: &Search) -> Vec<&'a Card> {
    let terms = read(&s.text, tree.lines.iter().filter(|l| l.now > 0 || l.notable()).map(|l| l.name()));
    let all = traits();
    let asks_gone = |v: &[usize]| v.iter().any(|n| all[*n].name == "Died out");
    let gone = s.gone || s.only.is_some() || s.picked.iter().any(|p| p.1 && asks_gone(&[p.0])) || terms.iter().any(|t| matches!(t, Term::Any(v, false) if asks_gone(v)));
    let shelf = s.shelf.and_then(|n| tale.shelves.get(n));
    let typed = fold(s.text.trim());
    cards
        .iter()
        .filter(|c| gone || c.now > 0)
        .filter(|c| s.only.is_none_or(|n| n == c.line))
        .filter(|c| shelf.is_none_or(|l| l.lines.contains(&(c.line as u32))))
        .filter(|c| s.picked.iter().all(|(n, yes)| c.bits.has(*n) == *yes))
        .filter(|c| {
            let name = fold(tree.lines.get(c.line).map_or("", |l| l.name()));
            !typed.is_empty() && name.contains(&typed)
                || terms.iter().all(|t| match t {
                    Term::Any(v, not) => v.iter().any(|n| c.bits.has(*n)) != *not,
                    Term::Name(n, not) => name.contains(n.as_str()) != *not,
                    Term::Unknown(_) => false,
                })
        })
        .collect()
}
pub fn sort(found: &mut [&Card], tree: &Tree, order: Order) {
    let name = |c: &Card| tree.lines.get(c.line).map_or("", |l| l.name()).to_string();
    match order {
        Order::Number => found.sort_by_key(|c| (std::cmp::Reverse(c.now), c.line)),
        Order::Size => found.sort_by(|a, b| b.size.total_cmp(&a.size)),
        Order::Speed => found.sort_by(|a, b| b.speed.total_cmp(&a.speed)),
        Order::Age => found.sort_by(|a, b| b.lived.total_cmp(&a.lived)),
        Order::Name => found.sort_by_key(|c| name(c)),
    }
}

// ---- collections ----

/// A collection of the player. The first one holds the favorites and has no name.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Shelf {
    pub name: String,
    /// Places in `Tree::lines`.
    pub lines: Vec<u32>,
}
pub const SHELVES: usize = 12;
/// Puts a species on a shelf, or takes it away.
pub fn toggle(shelves: &mut Vec<Shelf>, shelf: usize, line: u32) {
    if shelves.is_empty() {
        shelves.push(Shelf::default());
    }
    let Some(s) = shelves.get_mut(shelf) else { return };
    if s.lines.contains(&line) {
        s.lines.retain(|l| *l != line);
    } else {
        s.lines.push(line);
    }
}

// ---- relatives and doubles ----

/// All ancestors of a species, itself first.
fn ancestors(tree: &Tree, mut n: usize) -> Vec<usize> {
    let mut v = vec![n];
    while let Some(p) = tree.lines.get(n).map(|l| l.parent).filter(|p| *p != NONE && (*p as usize) < n) {
        n = p as usize;
        v.push(n);
    }
    v
}
/// The nearest relatives and how many steps through the family lie between, the nearest first.
pub fn relatives(tree: &Tree, cards: &[Card], n: usize) -> Vec<(usize, usize)> {
    let own: HashMap<usize, usize> = ancestors(tree, n).into_iter().enumerate().map(|(d, a)| (a, d)).collect();
    let mut v: Vec<(usize, usize)> = cards
        .iter()
        .filter(|c| c.line != n)
        .filter_map(|c| ancestors(tree, c.line).into_iter().enumerate().find_map(|(d, a)| own.get(&a).map(|e| (c.line, d + e))))
        .collect();
    // Among equally close ones, the living and numerous come first.
    v.sort_by_key(|(l, d)| (*d, std::cmp::Reverse(tree.lines[*l].now)));
    v
}

/// A species that looks like another one without being close family.
#[derive(Clone, Debug, PartialEq)]
pub struct Double {
    pub line: usize,
    /// The traits that both came up with on their own: their last common ancestor had none of them, or, without
    /// one, neither of their first ancestors did.
    pub same: Vec<usize>,
}
/// How different the genes of two species may be to look alike.
const SIMILAR: f32 = 0.5;
/// Fewer steps through the family than this are close family.
const FAR: usize = 4;
pub fn doubles(tree: &Tree, cards: &[Card], n: usize) -> Vec<Double> {
    let own = ancestors(tree, n);
    let known: Vec<usize> = traits().iter().enumerate().filter(|(_, t)| t.inherited() && matches!(t.section, Section::Part | Section::Variant | Section::Guard | Section::Movement)).map(|t| t.0).collect();
    let has = |t: usize, l: usize| traits()[t].in_genes(&tree.lines[l].genes);
    let mut v: Vec<(f32, Double)> = Vec::new();
    for c in cards.iter().filter(|c| c.line != n) {
        let other = ancestors(tree, c.line);
        let common = own.iter().enumerate().find_map(|(d, a)| other.iter().position(|b| a == b).map(|e| (d + e, *a)));
        if common.is_some_and(|(steps, _)| steps < FAR) {
            continue;
        }
        let before = common.map_or([own[own.len() - 1], other[other.len() - 1]], |(_, a)| [a, a]);
        let same: Vec<usize> = known.iter().copied().filter(|t| has(*t, n) && has(*t, c.line) && !before.iter().any(|b| has(*t, *b))).collect();
        let far = crate::species::distance(&tree.lines[n].genes, &tree.lines[c.line].genes);
        if !same.is_empty() || far < SIMILAR {
            v.push((far - 0.35 * same.len() as f32, Double { line: c.line, same }));
        }
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.into_iter().map(|d| d.1).collect()
}

// ---- parts ----

/// The story of one inherited trait in a world.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spread {
    /// The first species that had it.
    pub first: Option<usize>,
    /// Who came up with it on their own, the first ones first. Founders that had it from the start don't count.
    pub inventors: Vec<usize>,
    /// How many species lost it again.
    pub lost: usize,
    /// Age, and the share of all cells whose species has it.
    pub share: Vec<(f64, f32)>,
}
pub fn spread(tree: &Tree, tale: &Tale, what: usize, age: f64) -> Spread {
    let t = &traits()[what];
    let has: Vec<bool> = tree.lines.iter().map(|l| t.in_genes(&l.genes)).collect();
    // A single odd child is no invention yet.
    let real = |n: usize| tree.lines[n].peak >= 5;
    let mut s = Spread::default();
    for (n, l) in tree.lines.iter().enumerate().filter(|(n, _)| real(*n)) {
        let before = (l.parent != NONE).then(|| has[l.parent as usize]);
        if has[n] {
            if s.first.is_none_or(|f| l.born < tree.lines[f].born) {
                s.first = Some(n);
            }
            if before == Some(false) || before.is_none() && l.born > 0.0 {
                s.inventors.push(n);
            }
        } else if before == Some(true) {
            s.lost += 1;
        }
    }
    s.inventors.sort_by(|a, b| tree.lines[*a].born.total_cmp(&tree.lines[*b].born));
    const POINTS: usize = 120;
    let mut sums = vec![(0.0f64, 0.0f64); POINTS + 1];
    for (n, f) in tale.folks.iter().enumerate().take(tree.lines.len()) {
        let mut next = 0;
        for (i, sum) in sums.iter_mut().enumerate() {
            let at = age * i as f64 / POINTS as f64;
            while next < f.samples.len() && f.samples[next].age <= at {
                next += 1;
            }
            let (Some(b), Some(a)) = (f.samples.get(next).or(f.samples.last()), f.samples.get(next.saturating_sub(1))) else { break };
            let count = if at < a.age || !tree.lines[n].alive() && at > tree.lines[n].ended {
                0.0
            } else if b.age > a.age {
                a.count as f64 + (b.count as f64 - a.count as f64) * ((at - a.age) / (b.age - a.age)).min(1.0)
            } else {
                a.count as f64
            };
            sum.1 += count;
            sum.0 += if has[n] { count } else { 0.0 };
        }
    }
    s.share = sums.into_iter().enumerate().filter(|(_, s)| s.1 > 0.0).map(|(i, s)| (age * i as f64 / POINTS as f64, (s.0 / s.1) as f32)).collect();
    s
}

// ---- the album ----

/// A filled place in the album.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Found {
    /// The English name of the trait.
    pub what: String,
    /// The first species that had it, as it was, since it may be gone.
    pub name: String,
    pub genes: Vec<u8>,
    pub age: f64,
    /// The name of the world. Only in the album of all worlds.
    #[serde(default)]
    pub world: String,
}
impl Found {
    pub fn genes(&self) -> Option<Genes> {
        Genes::from_saved(&self.genes)
    }
}
/// Fills places of the album with those that are alive.
pub fn collect(tale: &mut Tale, tree: &Tree, cards: &[Card], age: f64) {
    for (n, t) in traits().iter().enumerate().filter(|t| t.1.album) {
        if tale.album.iter().any(|f| f.what == t.name) {
            continue;
        }
        // Until somebody has eaten, a way of life is only a guess.
        let sure = |c: &&Card| t.section != Section::Life || tale.folks.get(c.line).is_some_and(|f| f.diet.iter().sum::<f32>() > 0.0);
        if let Some(c) = cards.iter().filter(|c| c.now >= 10 && c.bits.has(n)).filter(sure).max_by_key(|c| c.now) {
            let l = &tree.lines[c.line];
            tale.album.push(Found { what: t.name.into(), name: l.name().into(), genes: bytemuck::bytes_of(&l.genes).to_vec(), age, world: String::new() });
        }
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    use crate::species::{founders, Start};
    use crate::tale::{Sample, FATES};

    fn id(name: &str) -> usize {
        traits().iter().position(|t| t.name == name).unwrap_or_else(|| panic!("no trait {name}"))
    }
    /// Two plants, a grazer and a hunter as founders, all alive.
    fn world() -> (Tree, Tale) {
        let f = founders(3, Start::Full);
        let pick = [0, 1, 6, 10];
        let line = |n: usize| {
            let mut l = Line::new(&f[pick[n]].name, f[pick[n]].genes, NONE, n as u32, 0.0);
            (l.now, l.peak) = (100 + n as u32, 200);
            l
        };
        let lines = (0..4).map(line).collect();
        let mut tale = Tale::default();
        tale.folks = vec![Folk::default(); 4];
        for (n, f) in tale.folks.iter_mut().enumerate() {
            let sample = |age, count| Sample { age, count, traits: [100.0 * (n + 1) as f32, n as f32 * 2.0, 0.1, 0.15 + 0.2 * n as f32, 0.0, 0.0, 0.5, 5.0], fates: [0; FATES] };
            f.samples = vec![sample(0.0, 100), sample(1000.0, 100 + n as u32)];
            f.range = [if n == 3 { 1 } else { u32::MAX }, 0, 0];
        }
        (Tree::new(lines, vec![]), tale)
    }
    fn child(tree: &mut Tree, tale: &mut Tale, parent: usize, name: &str, change: impl Fn(&mut Genes)) -> usize {
        let mut g = tree.lines[parent].genes;
        change(&mut g);
        let mut l = Line::new(name, g, parent as u32, tree.lines.len() as u32, 500.0);
        (l.now, l.peak) = (30, 30);
        tree.lines.push(l);
        tale.folks.push(Folk::default());
        tree.lines.len() - 1
    }

    #[test]
    fn names_are_clear() {
        let all = traits();
        for (n, t) in all.iter().enumerate() {
            assert!(!all[..n].iter().any(|o| o.name == t.name), "{} is there twice", t.name);
        }
    }

    #[test]
    fn typed_words_are_understood() {
        let names = ["Lumimonas", "Kymanema velox"];
        let ask = |t: &str| read(t, names.into_iter());
        let any = |names: &[&str], not| Term::Any(names.iter().map(|n| id(n)).collect(), not);
        assert_eq!(ask("green hunters with spikes"), [any(&["Green hunter"], false), any(&["Spikes"], false)]);
        crate::lang::set_german(false);
        assert_eq!(ask("Grüne Jäger mit Stacheln"), ask("green hunters with spikes"), "in German, whatever the language of the menus");
        assert_eq!(ask("Gruene Jaeger ohne Zellkern"), [any(&["Green hunter"], false), any(&["Without a nucleus"], false)]);
        assert_eq!(ask("cells without a cell wall"), [any(&["Cell wall"], true)]);
        assert_eq!(ask("spikes or venom"), [any(&["Spikes", "Venom"], false)]);
        assert_eq!(ask("fast grazers"), [any(&["Fast"], false), any(&["Grazer", "Green grazer"], false)]);
        assert_eq!(ask("hunters"), [any(&["Hunter", "Top hunter", "Green hunter", "Cannibal"], false)]);
        assert_eq!(ask("eats hunters"), [any(&["Hunters"], false)]);
        assert_eq!(ask("frisst nicht"), [any(&["Hunts others"], true)]);
        assert_eq!(ask("kymanema"), [Term::Name("kymanema".into(), false)]);
        assert_eq!(ask("fluffy"), [Term::Unknown("fluffy".into())]);
        assert!(ask("the cells that").is_empty());
        // Every trait is found by its own name in both languages.
        for (n, t) in traits().iter().enumerate() {
            if t.name == "Its own species" {
                // "Eats its own" is a trait by itself.
                continue;
            }
            for name in both(t.name) {
                let name = &if t.section == Section::Food { format!("eats {name}") } else { name.to_string() };
                assert!(ask(name).iter().any(|t| matches!(t, Term::Any(v, false) if v.contains(&n))), "{name} finds {:?}", ask(name));
            }
        }
    }

    #[test]
    fn species_are_found() {
        let (mut tree, mut tale) = world();
        let spiky = child(&mut tree, &mut tale, 3, "Spiky", |g| g.spikes = 0.6);
        (tree.lines[1].now, tree.lines[1].ended) = (0, 900.0);
        // The deep lies under the lower half of the map.
        let fields = std::array::from_fn(|i| if i >= 48 { 2 } else { 1 });
        let cards = catalog(&tree, &tale, &fields, 1000.0);
        let find = |s: Search| find(&cards, &tree, &tale, &s).iter().map(|c| c.line).collect::<Vec<_>>();
        let typed = |t: &str| find(Search { text: t.into(), ..Default::default() });
        assert_eq!(find(Search::default()), [0, 2, 3, 4], "the dead are hidden");
        assert_eq!(find(Search { gone: true, ..Default::default() }).len(), 5);
        assert_eq!(typed("extinct"), [1]);
        assert_eq!(typed("spikes"), [spiky]);
        assert_eq!(typed("spik"), [spiky], "while typing");
        assert_eq!(typed("chloroplasts"), [0]);
        assert_eq!(typed("eyes without chloroplasts"), [2, 3, 4]);
        assert_eq!(typed("sunny shallows"), [0, 2, 3]);
        assert_eq!(typed("deep"), [3], "it lives at three quarters of the depth");
        assert_eq!(find(Search { picked: vec![(id("Spikes"), false), (id("Nucleus"), true)], ..Default::default() }), [0, 2, 3]);
        tale.shelves = Vec::new();
        toggle(&mut tale.shelves, 0, 2);
        toggle(&mut tale.shelves, 0, 3);
        toggle(&mut tale.shelves, 0, 2);
        assert_eq!(super::find(&cards, &tree, &tale, &Search { shelf: Some(0), ..Default::default() }).iter().map(|c| c.line).collect::<Vec<_>>(), [3]);
        let mut all: Vec<&Card> = cards.iter().collect();
        sort(&mut all, &tree, Order::Number);
        assert_eq!(all[0].line, 3);
    }

    #[test]
    fn no_two_traits_share_a_name() {
        // Collections and the album are saved by name.
        let mut names: Vec<_> = traits().iter().map(|t| t.name).collect();
        let all = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all);
    }
    #[test]
    fn family_and_doubles() {
        let (mut tree, mut tale) = world();
        let a = child(&mut tree, &mut tale, 2, "A", |g| g.spikes = 0.6);
        let b = child(&mut tree, &mut tale, 3, "B", |g| g.spikes = 0.5);
        let c = child(&mut tree, &mut tale, a, "C", |_| {});
        let cards = catalog(&tree, &tale, &[0; 96], 1000.0);
        assert_eq!(relatives(&tree, &cards, c), [(a, 1), (2, 2)]);
        let d = doubles(&tree, &cards, c);
        assert_eq!(d[0], Double { line: b, same: vec![id("Spikes")] }, "both grew spikes, and no ancestor had them");
        assert!(d.iter().all(|d| d.line != a && d.line != 2), "close family is not a double");
    }

    #[test]
    fn a_part_spreads() {
        let (mut tree, mut tale) = world();
        let a = child(&mut tree, &mut tale, 2, "A", |g| g.spikes = 0.6);
        child(&mut tree, &mut tale, a, "B", |g| g.spikes = 0.0);
        tale.folks[a].samples = vec![Sample { age: 500.0, count: 0, traits: [0.0; TRAITS], fates: [0; FATES] }, Sample { age: 1000.0, count: 406, traits: [0.0; TRAITS], fates: [0; FATES] }];
        let s = spread(&tree, &tale, id("Spikes"), 1000.0);
        assert_eq!((s.first, s.inventors, s.lost), (Some(a), vec![a], 1));
        assert_eq!((s.share[0].1, s.share[60].1), (0.0, 0.0));
        assert!((s.share.last().unwrap().1 - 0.5).abs() < 1e-3, "{:?}", s.share.last());
        let n = spread(&tree, &tale, id("Nucleus"), 1000.0);
        assert!(n.inventors.is_empty() && n.share.iter().all(|s| s.1 == 1.0), "the first cells had it");
    }

    #[test]
    fn the_album_fills_once() {
        let (tree, mut tale) = world();
        let cards = catalog(&tree, &tale, &[0; 96], 1000.0);
        collect(&mut tale, &tree, &cards, 1000.0);
        let has = |tale: &Tale, w: &str| tale.album.iter().any(|f| f.what == w);
        let first = Type::of(&tree.lines[0].genes).name();
        let last = Type::of(&tree.lines[3].genes).name();
        assert!(first != last && has(&tale, first) && has(&tale, last) && !has(&tale, "Hunter"), "nobody has eaten yet");
        tale.folks[3].diet = [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        let cards = catalog(&tree, &tale, &[0; 96], 1100.0);
        let before = tale.album.len();
        collect(&mut tale, &tree, &cards, 1100.0);
        assert_eq!(tale.album.len(), before + 1);
        assert_eq!(tale.album.last().unwrap().what, "Hunter");
        let back: Tale = serde_json::from_str(&serde_json::to_string(&tale).unwrap()).unwrap();
        assert_eq!(back.album, tale.album);
        assert!(back.album[0].genes().is_some());
    }
}
