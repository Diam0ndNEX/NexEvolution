//! What the game remembers about a world, so that the player can look things up: how every species lived and
//! died, who eats whom, the life stories of watched cells, and the player's marks.
//! It is saved in a small file beside each moment, so going back in time also turns this back.
use crate::groups::{Diet, Group};
use crate::tree::{Tree, NONE};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Where the notes of the graphics card begin, as in life.wgsl. All of these count numbers of 4 bytes.
pub const S_MEALS: usize = 1024;
const S_NOTES: usize = 9232;
const NOTES: usize = 512;
pub const S_OWN_NOTES: usize = 13328;
const OWN_NOTES: usize = 256;
pub const S_WATCHED: usize = S_OWN_NOTES + OWN_NOTES * 8;
/// Where the genes of new species are, in world.rs.
pub const S_STRAY_GENES: usize = 15400;
const _: () = assert!(S_WATCHED + SEATS <= S_STRAY_GENES);
/// What the sea and the air hold, see `Sea` in world.rs.
pub const S_SEA: usize = 17408;
const _: () = assert!(S_STRAY_GENES + 6 * (4 + size_of::<crate::species::Genes>() / 4) <= S_SEA);
/// The latest patches of chalk that cells have dug into: how many there ever were, then a ring of them.
pub const S_DUG: usize = S_SEA + 16;
pub const DUG: usize = 63;
/// How often partners gave each other something.
pub const S_TRADED: usize = S_DUG + 1 + DUG;
/// How many gene bridges between bacteria brought something over.
pub const S_BRIDGED: usize = S_TRADED + 1;
/// What genes did for those who had them, see `tally` in life.wgsl: how often each kind of life ended in which way, the sums of
/// all genes for each, and the sums of their squares.
pub const S_PICK: usize = 17490;
pub const ENDS: usize = 8;
pub const GENE_COUNT: usize = 136;
pub const S_PICK_SUM: usize = S_PICK + 4 * ENDS;
pub const S_PICK_SQUARE: usize = S_PICK_SUM + 4 * ENDS * GENE_COUNT;
/// For each kind: how many divided, the sum of their ages, and of the energy they had spent.
pub const S_GREW: usize = S_PICK_SQUARE + 4 * GENE_COUNT;
/// All silica in the world, and how many parasites live in other cells.
pub const S_SILICA: usize = S_GREW + 12;
pub const S_LODGERS: usize = S_SILICA + 1;
/// The part of the silica that is dissolved.
pub const S_DISSOLVED: usize = S_LODGERS + 1;
/// Behind everything else, a row for every species: how many, how many of them in cysts, its fates, and two numbers with which
/// the card finds the species that came from it.
pub const S_ROWS: usize = S_DISSOLVED + 1;
pub const ROW: usize = 2 + FATES + 2;
pub const FIRST_CHILD: usize = 2 + FATES;
/// How many cells can be watched at once.
pub const WATCHED: usize = 8;
/// Behind them sits the pet, and then its children, which the card enters by itself.
pub const PET: usize = 8;
pub const SEATS: usize = 16;

/// How cells die, and other things that are counted for each species, in the order of life.wgsl.
pub const FATES: usize = 16;
pub const EATEN: usize = 0;
pub const STARVED: usize = 1;
pub const OLD_AGE: usize = 2;
pub const POISONED: usize = 3;
pub const BURST: usize = 4;
pub const REMOVED: usize = 5;
pub const CROWDED: usize = 6;
pub const SUNBURN: usize = 7;
pub const WEATHER: usize = 8;
pub const BROKEN: usize = 9;
pub const VENOM: usize = 10;
pub const ACID: usize = 11;
pub const BORN: usize = 12;
#[allow(dead_code)] // the card counts them, and the tests check them
pub const FED: usize = 13;
pub const JOINED: usize = 14;
/// The other daughter of the pet.
const CHILD: usize = 16;
/// Burst by viruses. It came later than the other deaths, so it has a number of its own.
pub const LYSED: usize = 15;
/// Whether this is a way to die.
pub fn deadly(what: usize) -> bool {
    what < DEATHS || what == LYSED
}
/// How many of these numbers are deaths.
pub const DEATHS: usize = 12;

/// What is measured about the cells of a species, see census.wgsl.
pub const TRAITS: usize = 8;
/// How many samples a species keeps. When there are more, every second one goes.
const SAMPLES: usize = 160;
/// World seconds in which a meal counts half as much for what a species eats lately.
const LATELY: f64 = 400.0;

/// One thing that the graphics card wrote down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub what: usize,
    pub slot: u32,
    pub seed: u32,
    /// Places in `Tree::lines`.
    pub line: u32,
    pub other: u32,
    pub other_seed: u32,
    pub other_line: u32,
    pub at: [f32; 2],
}

/// How a species was at one time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub age: f64,
    pub count: u32,
    pub traits: [f32; TRAITS],
    /// All that happened to it until then.
    pub fates: [u32; FATES],
}

/// Why a species died out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct End {
    /// The most common death while it dwindled.
    pub cause: usize,
    /// The share of all deaths in that time.
    pub share: f32,
    pub peak: u32,
    /// World seconds from its best time to its end.
    pub fall: f64,
    /// Who swallowed most of them, and which share of those meals.
    pub eater: Option<(u32, f32)>,
    /// How the number of its prey changed in that time: 0.5 means half as many.
    pub prey: Option<f32>,
    /// A descendant that outnumbered it when it ended.
    pub heir: Option<u32>,
    /// Births for each death in that time.
    pub births: f32,
}

/// All that is known about one species besides its place in the tree.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Folk {
    pub fates: [u32; FATES],
    pub samples: Vec<Sample>,
    every: f64,
    /// Where its cells were last seen: 16 by 6 fields, one bit each.
    pub range: [u32; 3],
    /// What it lived from when it was last looked at.
    pub diet: Diet,
    pub end: Option<End>,
}
impl Folk {
    pub fn deaths(&self) -> u32 {
        self.fates.iter().enumerate().filter(|f| deadly(f.0)).map(|f| f.1).sum()
    }
}

/// Things that happen in the life of a cell. The first ones have the numbers of `FATES`.
pub const ATE: usize = 32;
pub const SPLIT: usize = 33;
pub const ESCAPED: usize = 34;
pub const RESTED: usize = 35;
pub const WOKE: usize = 36;
pub const HEALED: usize = 37;
pub const EDITED: usize = 38;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Moment {
    pub age: f64,
    pub what: usize,
    /// The species of the other cell.
    pub who: Option<u32>,
    pub times: u32,
}

/// The story of one cell. When it divides, the story goes on with the daughter in its place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Life {
    pub seed: u32,
    pub slot: u32,
    pub line: u32,
    /// When the player first looked at it.
    pub since: f64,
    pub generation: u32,
    pub moments: Vec<Moment>,
    pub over: bool,
    /// Its number in the list of watched cells on the card.
    #[serde(default)]
    pub place: Option<usize>,
    /// How it was when it was last seen.
    #[serde(default)]
    pub body: Option<Body>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Body {
    pub genes: Vec<u8>,
    pub org: Vec<i32>,
    pub health: f32,
    /// How full of ATP it is.
    pub energy: f32,
    pub age: f32,
}
impl Body {
    pub fn genes(&self) -> Option<crate::species::Genes> {
        crate::species::Genes::from_saved(&self.genes)
    }
}
impl Life {
    fn new(seed: u32, slot: u32, line: u32, since: f64, generation: u32) -> Self {
        Self { seed, slot, line, since, generation, moments: Vec::new(), over: false, place: None, body: None }
    }
    /// Takes in one note of the card, if it is about this cell. Returns what happened, and with whom.
    fn hear(&mut self, age: f64, n: &Note) -> Option<(usize, Option<u32>)> {
        let who = |l: u32| (l != NONE).then_some(l);
        let news = if self.over {
            return None;
        } else if self.seed == n.seed {
            match n.what {
                BORN => {
                    self.seed = n.other_seed;
                    self.generation += 1;
                    if n.line != NONE {
                        self.line = n.line;
                    }
                    (SPLIT, None)
                }
                JOINED => (JOINED, who(n.other_line)),
                _ => {
                    self.over = true;
                    self.place = None;
                    (n.what, who(n.other_line).filter(|_| n.what == EATEN))
                }
            }
        } else if self.seed == n.other_seed && n.what == EATEN {
            (ATE, who(n.line))
        } else {
            return None;
        };
        self.add(age, news.0, news.1);
        Some(news)
    }
    fn add(&mut self, age: f64, what: usize, who: Option<u32>) {
        // The same thing again soon after is one line in the story.
        if let Some(m) = self.moments.last_mut().filter(|m| m.what == what && m.who == who && age - m.age < 60.0) {
            m.times += 1;
            m.age = age;
            return;
        }
        // A story stays readable: the middle of a very long one gives way.
        if self.moments.len() >= 200 {
            self.moments.remove(40);
        }
        self.moments.push(Moment { age, what, who, times: 1 });
    }
    pub fn count(&self, what: usize) -> u32 {
        self.moments.iter().filter(|m| m.what == what).map(|m| m.times).sum()
    }
}

/// The player's guess which species will rule. Descendants count for their ancestor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bet {
    pub line: u32,
    /// Who could be chosen, and how many cells each family had then and has now, or had at the end.
    pub field: Vec<(u32, u32, u32)>,
    pub since: f64,
    pub until: Option<f64>,
    /// The mean generation at the start, and how many are to pass.
    pub from: f32,
    pub goal: u32,
}
impl Bet {
    pub fn right(&self) -> bool {
        let best = self.field.iter().map(|f| f.2).max().unwrap_or(0);
        best > 0 && self.field.iter().any(|f| f.0 == self.line && f.2 == best)
    }
}
/// How many cells a family has: this species, and all that came from it, except those of another family in the list.
pub fn family(tree: &Tree, line: u32, others: &[u32]) -> u32 {
    let of = |n: usize| {
        let mut p = n as u32;
        while p != NONE && p != line {
            if others.contains(&p) {
                return false;
            }
            p = tree.lines[p as usize].parent;
        }
        p == line
    };
    (0..tree.lines.len()).filter(|n| tree.lines[*n].now > 0 && of(*n)).map(|n| tree.lines[n].now).sum()
}

/// One cell that the player has adopted and named. It lives on as the daughter that stays in its place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pet {
    pub name: String,
    pub life: Life,
    /// Its children that are or were followed, the oldest first.
    pub kin: Vec<Kin>,
    /// The name of the pet it was a child of.
    pub mother: Option<String>,
    pub since: f64,
    /// When it died, or when the player let it go.
    pub until: Option<f64>,
    /// How often it was seen with a daughter's seed without any news of a division.
    #[serde(skip)]
    pub late: u32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kin {
    /// Which child it is, counted from 1.
    pub number: u32,
    pub life: Life,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PetNews {
    /// Which child, or none for the pet itself.
    pub child: Option<u32>,
    pub what: usize,
    pub who: Option<u32>,
}
/// How many children are remembered. Those that live are never forgotten.
const KIN: usize = 24;
const PETS: usize = 12;

/// Something the player wants to find again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Mark {
    /// A place in `Tale::lives`.
    Cell(usize),
    Place { at: [f32; 2], zoom: f32 },
}
pub const MARKS: usize = 7;
/// So many marked places measure the water around them.
pub const BUOYS: usize = 5;
/// What a buoy measures: living cells, warmth, oxygen, carbon dioxide, ammonium and sulfide.
pub const PROBES: usize = 6;
/// A buoy floats at a marked place. `ledger` keeps what it measures.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Buoy {
    pub at: [f32; 2],
    /// Empty until the first look, and inside rock.
    #[serde(skip)]
    pub now: Option<[f32; PROBES]>,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tale {
    /// What the player has changed about this world while it ran.
    pub rules: crate::rules::Rules,
    /// One for each line of the tree of life, in the same order.
    pub folks: Vec<Folk>,
    /// Meals between two species, all and lately: the number of the eater times 2^32 plus that of the prey.
    pub web: HashMap<u64, [f32; 2]>,
    pub lives: Vec<Life>,
    pub marks: Vec<Mark>,
    pub buoys: [Option<Buoy>; BUOYS],
    /// The cell that the player has adopted.
    pub pet: Option<Pet>,
    /// The pets before it, the newest last.
    pub pets: Vec<Pet>,
    /// What happened to the pet and its children since the last look.
    #[serde(skip)]
    pub pet_news: Vec<PetNews>,
    /// How all cells together were, over time.
    pub whole: Vec<Sample>,
    /// When each `Group` was first seen in this world.
    pub firsts: Vec<Option<f64>>,
    whole_every: f64,
    /// How they are now.
    #[serde(skip)]
    pub mean: Option<[f32; TRAITS]>,
    pub records: Vec<Option<crate::hall::Record>>,
    pub finds: Vec<crate::hall::Find>,
    /// The player's collections of species. The first one holds the favorites.
    pub shelves: Vec<crate::library::Shelf>,
    /// The places of the album that this world has filled.
    pub album: Vec<crate::library::Found>,
    /// How often the lines of the tree got new places, and where each of them went the last time.
    #[serde(skip)]
    pub moves: (u32, Vec<u32>),
    pub bet: Option<Bet>,
    /// The bets that are over: the newest last.
    pub bets: Vec<Bet>,
    /// The `FATES` of all species together, also of those that are forgotten.
    pub fates: [u64; FATES],
    /// How often partners of different species gave each other something, and what the card had counted when it was last read.
    pub trades: u64,
    #[serde(skip)]
    traded: u32,
    /// How many gene bridges brought something over, counted the same way.
    #[serde(default)]
    pub bridges: u64,
    #[serde(skip)]
    bridged: u32,
    /// Which genes help and which harm, see pick.rs.
    pub pick: crate::pick::Pick,
    /// The numbers of the statistics page over time.
    pub ledger: crate::ledger::Ledger,
    heard: f64,
    /// Which line each slot of the table had last.
    #[serde(skip)]
    owner: Vec<u32>,
    /// The counters of the card at the last look.
    #[serde(skip)]
    before: Vec<u32>,
    /// The newest meals of anyone, for the camera.
    #[serde(skip)]
    pub fresh: Vec<Note>,
}

/// Keeps a line of samples short: when it is full, every second one goes, and new ones come half as often.
fn thin(samples: &mut Vec<Sample>, every: &mut f64) {
    if samples.len() > SAMPLES {
        let mut k = 0;
        samples.retain(|_| {
            k += 1;
            k % 2 == 1
        });
        *every = (*every * 2.0).max((samples[samples.len() - 1].age - samples[0].age) / SAMPLES as f64);
    }
}

pub fn pair(eater: u32, prey: u32) -> u64 {
    (eater as u64) << 32 | prey as u64
}
pub fn unpair(p: u64) -> (u32, u32) {
    ((p >> 32) as u32, p as u32)
}

impl Tale {
    /// Puts a buoy at every marked place, as long as there are any, and takes in those whose mark is gone.
    pub fn moor(&mut self) {
        let marked = |marks: &[Mark], b: &Buoy| marks.iter().any(|m| matches!(m, Mark::Place { at, .. } if *at == b.at));
        for n in 0..BUOYS {
            if self.buoys[n].is_some_and(|b| !marked(&self.marks, &b)) {
                self.buoys[n] = None;
                self.ledger.drop_buoy(n);
            }
        }
        for m in &self.marks {
            let Mark::Place { at, .. } = m else { continue };
            if self.buoy(*at).is_none() {
                if let Some(free) = self.buoys.iter_mut().find(|b| b.is_none()) {
                    *free = Some(Buoy { at: *at, now: None });
                }
            }
        }
    }
    /// The number of the buoy at this place.
    pub fn buoy(&self, at: [f32; 2]) -> Option<usize> {
        self.buoys.iter().position(|b| b.is_some_and(|b| b.at == at))
    }
    /// Lets all buoys measure the part of the sea around them.
    pub fn read_buoys(&mut self, size: [f32; 2], parts: &[crate::census::Here]) {
        self.moor();
        let [w, h] = crate::census::PARTS_OF_SEA;
        for b in self.buoys.iter_mut().flatten() {
            let of = |v: f32, whole: f32, n: usize| ((v / whole * n as f32).max(0.0) as usize).min(n - 1);
            let Some(p) = parts.get(of(b.at[1], size[1], h) * w + of(b.at[0], size[0], w)) else { continue };
            let mean = |sum: u32| sum as f32 / p.patches.max(1) as f32;
            b.now = (p.patches > 0).then(|| [p.cells() as f32, mean(p.heat) / 50.0, mean(p.oxygen), mean(p.co2), mean(p.ammonium), mean(p.sulfide)]);
        }
    }
    /// Notes who owns which slot. Call this before the tree gives slots away.
    pub fn owners(&mut self, tree: &Tree) {
        self.owner.resize(self.owner.len().max(tree.high() as usize), NONE);
        for (n, l) in tree.lines.iter().enumerate().filter(|l| l.1.slot != NONE) {
            self.owner[l.slot as usize] = n as u32;
        }
        self.folks.resize(tree.lines.len().max(self.folks.len()), Folk::default());
    }

    /// Takes in the notes of the card.
    pub fn hear(&mut self, age: f64, v: &[u32]) {
        if v.len() < S_ROWS {
            return;
        }
        let owner = std::mem::take(&mut self.owner);
        let line = |slot: u32| owner.get(slot as usize).copied().unwrap_or(NONE);
        let fates = v[S_ROWS..].chunks_exact(ROW).flat_map(|r| &r[2..2 + FATES]);
        self.before.resize(self.before.len().max((v.len() - S_ROWS) / ROW * FATES), 0);
        for (n, now) in fates.enumerate() {
            let more = now.wrapping_sub(self.before[n]);
            if more > 0 {
                self.before[n] = *now;
                self.fates[n % FATES] += more as u64;
                if let Some(f) = self.folks.get_mut(line((n / FATES) as u32) as usize) {
                    f.fates[n % FATES] += more;
                }
            }
        }
        self.trades += v[S_TRADED].wrapping_sub(self.traded) as u64;
        self.traded = v[S_TRADED];
        self.bridges += v[S_BRIDGED].wrapping_sub(self.bridged) as u64;
        self.bridged = v[S_BRIDGED];
        self.pick.hear(age, v);
        let read = |from: usize, n: usize| -> Vec<Note> {
            v[from..from + n * 8]
                .chunks_exact(8)
                .map(|c| Note { what: (c[0] & 255) as usize, slot: c[0] >> 8, other: c[1], seed: c[2], line: line(c[3]), other_seed: c[4], other_line: line(c[5]), at: [f32::from_bits(c[6]), f32::from_bits(c[7])] })
                .collect()
        };
        let fade = 0.5f64.powf(((age - self.heard) / LATELY).max(0.0)) as f32;
        self.heard = age;
        if fade < 1.0 {
            self.web.values_mut().for_each(|w| w[1] *= fade);
        }
        let all = v[S_MEALS] as usize;
        self.fresh = read(S_NOTES, all.min(NOTES));
        // If there was no room for all, each stands for several.
        let weight = all as f32 / all.clamp(1, NOTES) as f32;
        for m in self.fresh.iter().filter(|m| m.what == EATEN && m.line != NONE && m.other_line != NONE) {
            let w = self.web.entry(pair(m.other_line, m.line)).or_default();
            w[0] += weight;
            w[1] += weight;
        }
        for n in read(S_OWN_NOTES, (v[S_MEALS + 1] as usize).min(OWN_NOTES)) {
            self.live_on(age, &n);
        }
        self.owner = owner;
    }

    fn live_on(&mut self, age: f64, n: &Note) {
        if n.what == CHILD {
            if let Some(p) = &mut self.pet {
                let mut life = Life::new(n.seed, n.slot, n.line, age, p.life.generation);
                life.place = Some(n.other as usize);
                p.kin.push(Kin { number: p.life.count(SPLIT), life });
                if p.kin.len() > KIN {
                    if let Some(k) = p.kin.iter().position(|k| k.life.over) {
                        p.kin.remove(k);
                    }
                }
            }
            return;
        }
        for l in &mut self.lives {
            l.hear(age, n);
        }
        if let Some(p) = &mut self.pet {
            if let Some((what, who)) = p.life.hear(age, n) {
                self.pet_news.push(PetNews { child: None, what, who });
                if p.life.over {
                    p.until = Some(age);
                }
            }
            for k in &mut p.kin {
                if let Some((what, who)) = k.life.hear(age, n).filter(|_| k.life.over) {
                    self.pet_news.push(PetNews { child: Some(k.number), what, who });
                }
            }
        }
    }

    /// Makes this cell the pet. The one before it goes to the earlier pets.
    pub fn adopt(&mut self, mut life: Life, name: String, mother: Option<String>, age: f64) {
        self.let_go(age);
        life.place = Some(PET);
        self.pet = Some(Pet { name, life, kin: Vec::new(), mother, since: age, until: None, late: 0 });
        self.pet_news.clear();
    }
    /// The pet is gone, and nobody knows why.
    pub fn lose_pet(&mut self, seed: u32, age: f64) {
        if let Some(p) = self.pet.as_mut().filter(|p| !p.life.over && p.life.seed == seed) {
            p.life.add(age, DEATHS - 1, None);
            (p.life.over, p.life.place, p.until) = (true, None, Some(age));
            self.pet_news.push(PetNews { child: None, what: DEATHS - 1, who: None });
        }
    }
    pub fn let_go(&mut self, age: f64) {
        let Some(mut p) = self.pet.take() else { return };
        p.until.get_or_insert(age);
        // Nobody follows them any more.
        for l in std::iter::once(&mut p.life).chain(p.kin.iter_mut().map(|k| &mut k.life)) {
            l.place = None;
        }
        self.pets.push(p);
        if self.pets.len() > PETS {
            self.pets.remove(0);
        }
    }

    /// Follows changes in the tree of life. Call this after it took in a new count.
    pub fn follow(&mut self, tree: &mut Tree) {
        if let Some(place) = tree.moved.take() {
            self.move_lines(&place);
        }
        self.folks.resize(tree.lines.len(), Folk::default());
        for n in 0..tree.lines.len() {
            if !tree.lines[n].alive() && self.folks[n].end.is_none() && tree.lines[n].peak > 0 {
                self.folks[n].end = Some(self.why(tree, n));
            }
        }
    }

    fn move_lines(&mut self, place: &[u32]) {
        let new = |n: u32| place.get(n as usize).copied().unwrap_or(NONE);
        let mut n = 0;
        self.folks.retain(|_| {
            n += 1;
            new(n - 1) != NONE
        });
        for f in &mut self.folks {
            if let Some(e) = &mut f.end {
                e.eater = e.eater.map(|(l, s)| (new(l), s)).filter(|e| e.0 != NONE);
                e.heir = e.heir.map(new).filter(|l| *l != NONE);
            }
        }
        self.web = self.web.drain().map(|(p, w)| (unpair(p), w)).filter(|((a, b), _)| new(*a) != NONE && new(*b) != NONE).map(|((a, b), w)| (pair(new(a), new(b)), w)).collect();
        let pets = self.pet.iter_mut().chain(&mut self.pets).flat_map(|p| std::iter::once(&mut p.life).chain(p.kin.iter_mut().map(|k| &mut k.life)));
        for l in self.lives.iter_mut().chain(pets) {
            l.line = new(l.line);
            l.moments.iter_mut().for_each(|m| m.who = m.who.map(new).filter(|l| *l != NONE));
        }
        self.owner.iter_mut().for_each(|o| *o = new(*o));
        for s in &mut self.shelves {
            s.lines = s.lines.iter().map(|l| new(*l)).filter(|l| *l != NONE).collect();
        }
        self.moves = (self.moves.0 + 1, place.to_vec());
        // All who took part were notable, so they are never forgotten.
        for b in self.bet.iter_mut().chain(&mut self.bets) {
            b.line = new(b.line);
            b.field.iter_mut().for_each(|f| f.0 = new(f.0));
        }
    }

    /// Works out why a species died out, from what happened after its best time.
    fn why(&self, tree: &Tree, n: usize) -> End {
        let (f, l) = (&self.folks[n], &tree.lines[n]);
        let best = f.samples.iter().max_by_key(|s| s.count);
        let from = best.map_or([0; FATES], |s| s.fates);
        let since = best.map_or(l.born, |s| s.age);
        let gone: Vec<u32> = (0..FATES).map(|k| f.fates[k].saturating_sub(from[k])).collect();
        let deaths = gone.iter().enumerate().filter(|f| deadly(f.0)).map(|f| f.1).sum::<u32>();
        let cause = (0..FATES).filter(|k| deadly(*k)).max_by_key(|k| gone[*k]).unwrap_or(STARVED);
        let meals = |n: u32| -> Vec<(u32, f32)> {
            let mut v: Vec<(u32, f32)> = self.web.iter().map(|(p, w)| (unpair(*p), w[1])).filter(|((_, b), _)| *b == n).map(|((a, _), w)| (a, w)).collect();
            v.sort_by(|a, b| b.1.total_cmp(&a.1));
            v
        };
        let eaters = meals(n as u32);
        let sum: f32 = eaters.iter().map(|e| e.1).sum();
        // What it ate, then and now.
        let (mut then, mut now) = (0.0, 0.0);
        for (p, w) in &self.web {
            let (a, b) = unpair(*p);
            if let (true, Some(food)) = (a == n as u32 && w[1] > 0.0, self.folks.get(b as usize)) {
                then += food.samples.iter().rev().find(|s| s.age <= since).or(food.samples.first()).map_or(0, |s| s.count) as f32;
                now += tree.lines[b as usize].now as f32;
            }
        }
        End {
            cause,
            share: gone[cause] as f32 / deaths.max(1) as f32,
            peak: l.peak,
            fall: l.ended - since,
            eater: eaters.first().filter(|_| sum > 0.0).map(|e| (e.0, e.1 / sum)),
            prey: (then > 0.0).then_some(now / then),
            heir: tree.lines.iter().enumerate().filter(|c| c.1.parent == n as u32 && c.1.now > l.peak / 4 && c.1.alive()).max_by_key(|c| c.1.now).map(|c| c.0 as u32),
            births: gone[BORN] as f32 / deaths.max(1) as f32,
        }
    }

    /// Takes in how the cells of every species are, by slot.
    pub fn measure(&mut self, tree: &Tree, age: f64, all: &[Option<Measure>]) {
        for (n, l) in tree.lines.iter().enumerate().filter(|l| l.1.slot != NONE) {
            let (Some(f), Some(Some(m))) = (self.folks.get_mut(n), all.get(l.slot as usize)) else { continue };
            f.range = m.range;
            // In the first minute nobody knows yet what they live from.
            if m.diet.iter().sum::<f32>() > 0.0 {
                f.diet = m.diet;
                // A handful of cells is too few to name a new way of life.
                if m.count >= 10 {
                    self.firsts.resize(Group::ALL.len(), None);
                    self.firsts[Group::of(&f.diet, &l.genes) as usize].get_or_insert(age);
                }
            }
            // While going back in time, the future is not known yet.
            f.samples.retain(|s| s.age <= age);
            if f.samples.last().is_some_and(|s| age - s.age < f.every) {
                continue;
            }
            f.samples.push(Sample { age, count: l.now.max(m.count), traits: m.traits, fates: f.fates });
            thin(&mut f.samples, &mut f.every);
        }
        self.whole.retain(|s| s.age <= age);
        let count: u32 = all.iter().flatten().map(|m| m.count).sum();
        let mean = |t: usize| (all.iter().flatten().map(|m| m.traits[t] as f64 * m.count as f64).sum::<f64>() / count as f64) as f32;
        self.mean = (count > 0).then(|| std::array::from_fn(mean));
        if count > 0 && self.whole.last().is_none_or(|s| age - s.age >= self.whole_every) {
            self.whole.push(Sample { age, count, traits: std::array::from_fn(mean), fates: [0; FATES] });
            thin(&mut self.whole, &mut self.whole_every);
        }
    }

    /// What a line of the tree is called by its food.
    pub fn group(&self, tree: &Tree, line: usize) -> Group {
        Group::of(&self.folks.get(line).map_or([0.0; 8], |f| f.diet), &tree.lines[line].genes)
    }

    /// How many generations have passed since the bet was made.
    pub fn passed(&self) -> f32 {
        self.bet.as_ref().map_or(0.0, |b| (self.whole.last().map_or(0.0, |s| s.traits[7]) - b.from).max(0.0))
    }
    /// Counts the families of a running bet. Returns true when it has just ended.
    pub fn judge(&mut self, tree: &Tree, age: f64) -> bool {
        let passed = self.passed();
        let Some(b) = &mut self.bet else { return false };
        let all: Vec<u32> = b.field.iter().map(|f| f.0).collect();
        for f in &mut b.field {
            f.2 = family(tree, f.0, &all);
        }
        let over = passed >= b.goal as f32 || b.field.iter().all(|f| f.2 == 0);
        if over {
            b.until = Some(age);
            self.bets.extend(self.bet.take());
        }
        over
    }

    /// Begins the story of a cell, or finds the one it has.
    pub fn watch(&mut self, seed: u32, slot: u32, line: u32, age: f64, generation: u32) -> usize {
        if let Some(n) = self.lives.iter().position(|l| !l.over && l.seed == seed) {
            return n;
        }
        // Old stories that nobody marked make room. Marks point to places in the list, so they move along.
        while self.lives.len() >= 60 {
            let Some(n) = (0..self.lives.len()).find(|n| !self.marks.contains(&Mark::Cell(*n))) else { break };
            self.lives.remove(n);
            for m in &mut self.marks {
                if let Mark::Cell(k) = m {
                    *k -= (*k > n) as usize;
                }
            }
        }
        self.lives.push(Life::new(seed, slot, line, age, generation));
        self.lives.len() - 1
    }

    /// Gives a watched cell a place on the card. Returns it if the card has to be told.
    pub fn seat(&mut self, n: usize) -> Option<usize> {
        if self.lives[n].over || self.lives[n].place.is_some() {
            return None;
        }
        let taken: Vec<usize> = self.lives.iter().filter_map(|l| l.place).collect();
        let free = (0..WATCHED).find(|p| !taken.contains(p)).or_else(|| {
            // The oldest one that isn't marked is let go.
            let k = (0..self.lives.len()).find(|k| self.lives[*k].place.is_some() && !self.marks.contains(&Mark::Cell(*k)))?;
            self.lives[k].place.take()
        })?;
        self.lives[n].place = Some(free);
        Some(free)
    }

    pub fn note(&mut self, n: usize, age: f64, what: usize) {
        if let Some(l) = self.lives.get_mut(n).filter(|l| !l.over) {
            l.add(age, what, None);
            let seed = l.seed;
            if let Some(p) = self.pet.as_mut().filter(|p| !p.life.over && p.life.seed == seed) {
                p.life.add(age, what, None);
            }
        }
    }

    /// What a species eats lately, or who eats it: the other species and the share, the largest first.
    pub fn table(&self, line: u32, prey: bool) -> Vec<(u32, f32)> {
        let mut v: Vec<(u32, f32)> = self.web.iter().map(|(p, w)| (unpair(*p), w)).filter_map(|((a, b), w)| if prey { (a == line).then_some((b, w[0])) } else { (b == line).then_some((a, w[0])) }).collect();
        let sum: f32 = v.iter().map(|w| w.1).sum();
        v.iter_mut().for_each(|w| w.1 /= sum.max(1e-9));
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        v
    }
}

/// What census.wgsl found out about one species.
#[derive(Clone, Debug, PartialEq)]
pub struct Measure {
    pub count: u32,
    pub traits: [f32; TRAITS],
    pub range: [u32; 3],
    /// What it lives from.
    pub diet: Diet,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::{Genes, TABLE};
    use crate::tree::Line;
    use bytemuck::Zeroable;

    fn tree() -> Tree {
        let line = |name: &str, kind, slot| {
            let mut g = Genes::zeroed();
            (g.kind, g.size) = (kind, 100.0);
            Line::new(name, g, NONE, slot, 0.0)
        };
        Tree::new(vec![line("Alga", 0, 0), line("Grazer", 1, 1)], vec![])
    }

    #[test]
    fn marked_places_get_buoys() {
        let mut t = Tale::default();
        let place = |n: usize| Mark::Place { at: [n as f32 * 10.0, 5.0], zoom: 1.0 };
        t.marks = (0..MARKS).map(place).collect();
        let mut parts = vec![crate::census::Here::default(); 64 * 16];
        parts[1] = crate::census::Here { kinds: [3, 0, 1, 0], patches: 2, heat: 1000, oxygen: 80, ..Default::default() };
        t.read_buoys([640.0, 160.0], &parts);
        assert_eq!(t.buoys[1].unwrap().now, Some([4.0, 10.0, 40.0, 0.0, 0.0, 0.0]));
        assert!(t.buoys[0].unwrap().now.is_none() && t.buoy([50.0, 5.0]).is_none());
        // The number of a buoy that is taken in goes to the next place that waits for one.
        t.marks.remove(1);
        t.moor();
        assert_eq!((t.buoy([10.0, 5.0]), t.buoy([50.0, 5.0]), t.buoy([20.0, 5.0])), (None, Some(1), Some(2)));
    }

    #[test]
    fn an_extinction_is_explained() {
        let mut tree = tree();
        let mut t = Tale::default();
        let mut counts = vec![0; TABLE];
        (counts[0], counts[1]) = (400, 50);
        tree.update(10.0, 450, 0, &counts, &[], TABLE);
        t.owners(&tree);
        let m = |count| Some(Measure { count, traits: [1.0; TRAITS], range: [1, 0, 0], diet: [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0] });
        t.measure(&tree, 10.0, &[m(400), m(50)]);
        // 300 are eaten by the grazer, and 100 starve.
        let mut v = vec![0; S_ROWS + 2 * ROW];
        v[S_ROWS + 2 + EATEN] = 300;
        v[S_ROWS + 2 + STARVED] = 100;
        v[S_MEALS] = 1024;
        for n in 0..NOTES {
            v[S_NOTES + n * 8..][..8].copy_from_slice(&[EATEN as u32 | 7 << 8, 9, n as u32 + 100, 0, 5, 1, 0, 0]);
        }
        t.hear(60.0, &v);
        assert_eq!(t.web[&pair(1, 0)], [1024.0; 2], "each note stands for two meals");
        assert_eq!(t.table(1, true), [(0, 1.0)]);
        counts[0] = 0;
        tree.update(70.0, 50, 0, &counts, &[], TABLE);
        t.follow(&mut tree);
        let e = t.folks[0].end.clone().unwrap();
        assert_eq!((e.cause, e.share, e.peak, e.eater), (EATEN, 0.75, 400, Some((1, 1.0))));
        assert_eq!(e.fall, 60.0);
        // Hearing the same counters again adds nothing, and the slot still belongs to the old owner.
        v[S_MEALS] = 0;
        t.owners(&tree);
        t.hear(80.0, &v);
        assert_eq!(t.folks[0].fates[EATEN], 300);
        // It survives the disk.
        let back: Tale = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert_eq!((back.folks.clone(), back.web.len()), (t.folks.clone(), 1));
    }

    #[test]
    fn a_bet_is_judged() {
        let mut tree = tree();
        (tree.lines[0].now, tree.lines[1].now) = (100, 60);
        // A child of the second species counts for its family.
        tree.lines.push(Line::new("Grazer nova", tree.lines[1].genes, 1, 2, 5.0));
        tree.lines[2].now = 70;
        let mut t = Tale::default();
        let sample = |generation| Sample { age: 1.0, count: 1, traits: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, generation], fates: [0; FATES] };
        t.whole.push(sample(5.0));
        t.bet = Some(Bet { line: 1, field: vec![(0, 100, 100), (1, 60, 60)], since: 1.0, until: None, from: 5.0, goal: 10 });
        t.whole.push(sample(12.0));
        assert!(!t.judge(&tree, 2.0) && t.passed() == 7.0);
        assert_eq!(t.bet.as_ref().unwrap().field[1].2, 130);
        t.whole.push(sample(15.0));
        assert!(t.judge(&tree, 3.0) && t.bet.is_none() && t.bets[0].right());
    }

    #[test]
    fn a_pet_has_children() {
        let mut t = Tale { owner: vec![0, 1], ..Default::default() };
        t.adopt(Life::new(7, 2, 1, 5.0, 3), "Pip".into(), None, 5.0);
        let mut say = |age, notes: &[[u32; 8]]| {
            let mut v = vec![0; S_ROWS];
            v[S_MEALS + 1] = notes.len() as u32;
            v[S_OWN_NOTES..][..notes.len() * 8].copy_from_slice(&notes.concat());
            t.hear(age, &v);
            std::mem::take(&mut t.pet_news)
        };
        let born = |seed: u32, stays: u32, other: u32, seat: u32| [[BORN as u32 | 2 << 8, 9, seed, 1, stays, 1, 0, 0], [CHILD as u32 | 9 << 8, seat, other, 1, stays, 1, 0, 0]];
        assert_eq!(say(10.0, &born(7, 8, 100, 9)).len(), 1);
        say(20.0, &born(8, 11, 101, 10));
        // The first child is swallowed by the pet's own next self, and then the pet starves.
        let news = say(30.0, &[[EATEN as u32 | 9 << 8, 2, 100, 1, 11, 1, 0, 0], [STARVED as u32 | 2 << 8, NONE, 11, 1, 0, 0, 0, 0]]);
        assert_eq!(news.iter().map(|n| (n.child, n.what)).collect::<Vec<_>>(), [(None, ATE), (Some(1), EATEN), (None, STARVED)]);
        let p = t.pet.clone().unwrap();
        assert_eq!((p.until, p.life.generation, p.kin.len()), (Some(30.0), 5, 2));
        assert!(p.kin[0].life.over && !p.kin[1].life.over && p.kin[1].number == 2);
        t.adopt(p.kin[1].life.clone(), "Momo".into(), Some(p.name), 31.0);
        assert_eq!((t.pets.len(), t.pet.as_ref().unwrap().life.seed), (1, 101));
    }

    #[test]
    fn a_life_is_told() {
        let mut t = Tale { owner: vec![0, 1], ..Default::default() };
        let n = t.watch(77, 3, 1, 5.0, 4);
        assert_eq!((t.seat(n), t.seat(n), t.watch(77, 3, 1, 6.0, 4)), (Some(0), None, n));
        let say = |t: &mut Tale, age, notes: &[[u32; 8]]| {
            let mut v = vec![0; S_ROWS];
            v[S_MEALS + 1] = notes.len() as u32;
            v[S_OWN_NOTES..][..notes.len() * 8].copy_from_slice(&notes.concat());
            t.hear(age, &v);
        };
        let meal = [EATEN as u32, 3, 500, 0, 77, 1, 0, 0];
        say(&mut t, 10.0, &[meal, meal, [BORN as u32 | 3 << 8, 8, 77, 1, 78, 1, 0, 0]]);
        // It goes on as its daughter, which somebody swallows.
        say(&mut t, 90.0, &[[EATEN as u32 | 3 << 8, 9, 78, 1, 4, 0, 0, 0]]);
        let l = &t.lives[n];
        assert!(l.over && l.place.is_none());
        assert_eq!(l.moments.iter().map(|m| (m.what, m.times)).collect::<Vec<_>>(), [(ATE, 2), (SPLIT, 1), (EATEN, 1)]);
        assert_eq!((l.generation, l.moments[2].who), (5, Some(0)));
        // Marked cells keep their story and their place.
        t.marks.push(Mark::Cell(n));
        for k in 0..100 {
            let n = t.watch(1000 + k, k, 0, 100.0, 1);
            t.seat(n);
        }
        assert!(t.lives.len() <= 60 && t.lives[match t.marks[0] { Mark::Cell(n) => n, _ => 99 }].generation == 5);
        assert_eq!(t.lives.iter().filter(|l| l.place.is_some()).count(), WATCHED);
    }
}
