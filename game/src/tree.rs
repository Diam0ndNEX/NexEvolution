//! The tree of life: which species there are, where they came from and what became of them.
use crate::species::{descendant_name, distance, Genes, SPLIT};
use bytemuck::{Pod, Zeroable};

pub const NONE: u32 = u32::MAX;
/// A species counts as real once this many of its cells were alive together.
pub const NOTABLE: u32 = 20;
/// Seconds a newly found species has to get its first member.
const PATIENCE: f64 = 240.0;

/// Something worth telling, with the age of the world when it happened.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, PartialEq, Debug)]
pub struct Event {
    pub age: f64,
    pub what: u32,
    /// Its place in `Tree::lines`.
    pub species: u32,
}
impl Event {
    pub fn nature(&self) -> bool {
        self.what >= ERUPTION
    }
    /// It concerns one place, and not the whole sea.
    pub fn local(&self) -> bool {
        self.nature() && !matches!(self.what, ICE_AGE | WARM_AGE | AGE_OVER | FLIP | CALL_STORM | CALL_ICE | CALL_WARM) && !crate::happen::Happen::of(self.what).is_some_and(|h| h.1.whole)
    }
    /// The player called for it.
    pub fn called(&self) -> bool {
        (CALLED..=CALL_METEOR).contains(&self.what) || is_call(self.what)
    }
    /// Its place in `Tree::lines`, if it is about a species.
    pub fn line(&self) -> Option<usize> {
        (!self.nature() && self.species != NONE).then_some(self.species as usize)
    }
    /// Where it happened, from 0 to 1 across and down.
    pub fn at(&self) -> Option<[f32; 2]> {
        self.nature().then(|| [self.species & 0xffff, self.species >> 16].map(|v| v as f32 / 65535.0))
    }
}
pub const SPECIES_GONE: u32 = 0;
pub const LIFE_GONE: u32 = 1;
pub const SPECIES_NEW: u32 = 2;
/// A swallowed cell stayed alive inside its eater, for the first time.
pub const JOINED: u32 = 3;
// What the sea does by itself, see nature.rs. These say where instead of which species.
pub const ERUPTION: u32 = 4;
pub const PASS_SHUT: u32 = 5;
pub const PASS_OPEN: u32 = 6;
pub const VENT: u32 = 7;
pub const ICE_AGE: u32 = 8;
pub const WARM_AGE: u32 = 9;
pub const AGE_OVER: u32 = 10;
pub const METEOR: u32 = 11;
pub const SLIDE: u32 = 12;
/// The magnetic poles change places.
pub const FLIP: u32 = 13;
// What the player called up. The sea follows from these, too, so they are kept with everything else that happened.
pub const CALLED: u32 = 14;
pub const CALL_STORM: u32 = 14;
pub const CALL_ERUPTION: u32 = 15;
pub const CALL_QUAKE: u32 = 16;
pub const CALL_SLIDE: u32 = 17;
pub const CALL_ICE: u32 = 18;
pub const CALL_WARM: u32 = 19;
pub const CALL_METEOR: u32 = 20;
/// Something huge died far away and sinks into this sea.
pub const GIANT: u32 = 21;
/// Spores that slept in the mud hatch, of a way of life that had nearly died out. See `World::hatch`.
pub const HATCH: u32 = 22;
/// From here on the events of happen.rs, first by themselves and then as called by the player.
pub const HAPPEN: u32 = 40;
pub const CALL_HAPPEN: u32 = 60;
/// Room for more of them, since the numbers from 40 on are in saved worlds.
const MORE: u32 = 100;
const CALL_MORE: u32 = 140;
/// The number of the `i`th event of happen.rs when it comes by itself, and when the player calls it.
pub const fn happened(i: usize) -> u32 { if i < 20 { HAPPEN + i as u32 } else { MORE + i as u32 - 20 } }
pub const fn calling(i: usize) -> u32 { if i < 20 { CALL_HAPPEN + i as u32 } else { CALL_MORE + i as u32 - 20 } }
/// Whether it is a call for an event of happen.rs.
pub const fn is_call(what: u32) -> bool { what >= CALL_HAPPEN && what < MORE || what >= CALL_MORE }
/// Packs a place, from 0 to 1 across and down, into the room of a species.
pub fn place(x: f32, y: f32) -> u32 {
    let part = |v: f32| (v.clamp(0.0, 1.0) * 65535.0) as u32;
    part(x.rem_euclid(1.0)) | part(y) << 16
}

/// One species, living or extinct.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, PartialEq, Debug)]
pub struct Line {
    pub born: f64,
    /// Below zero while it lives.
    pub ended: f64,
    /// The genes of its first member. Others are compared with these.
    pub genes: Genes,
    name: [u8; 32],
    /// The species it came from, or `NONE` for the first ones.
    pub parent: u32,
    /// Its place in the table on the graphics card, or `NONE` when it is extinct.
    pub slot: u32,
    pub peak: u32,
    pub now: u32,
}
impl Line {
    pub fn new(name: &str, genes: Genes, parent: u32, slot: u32, born: f64) -> Self {
        let mut n = [0; 32];
        for (to, from) in n.iter_mut().zip(name.bytes()) {
            *to = from;
        }
        Self { born, ended: -1.0, genes, name: n, parent, slot, peak: 0, now: 0 }
    }
    pub fn name(&self) -> &str {
        let end = self.name.iter().position(|b| *b == 0).unwrap_or(32);
        std::str::from_utf8(&self.name[..end]).unwrap_or("?")
    }
    /// Gives it a name of the player's choice, as long as there is room for.
    pub fn rename(&mut self, name: &str) {
        let mut end = name.len().min(self.name.len());
        while !name.is_char_boundary(end) {
            end -= 1;
        }
        self.name = [0; 32];
        self.name[..end].copy_from_slice(&name.as_bytes()[..end]);
    }
    pub fn alive(&self) -> bool {
        self.ended < 0.0
    }
    pub fn notable(&self) -> bool {
        self.peak >= NOTABLE || self.parent == NONE
    }
}

/// A cell that no longer fits its species, as reported by the graphics card.
#[derive(Clone, Copy)]
pub struct Stray {
    pub slot: u32,
    pub genes: Genes,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Tree {
    pub lines: Vec<Line>,
    pub events: Vec<Event>,
    /// Slots that were just emptied. They are used again once nobody turned up in them.
    closing: Vec<u32>,
    joined: bool,
    over: bool,
    /// After forgetting some lines: where each of the old ones is now, or `NONE`.
    pub moved: Option<Vec<u32>>,
    /// A new species found no room at the last look.
    pub full: bool,
}
impl Tree {
    pub fn new(lines: Vec<Line>, events: Vec<Event>) -> Self {
        Self { joined: events.iter().any(|e| e.what == JOINED), over: events.iter().any(|e| e.what == LIFE_GONE), lines, events, closing: Vec::new(), moved: None, full: false }
    }

    fn in_slot(&self, slot: u32) -> Option<usize> {
        self.lines.iter().position(|l| l.slot == slot)
    }

    /// The table on the card is in use below this place.
    pub fn high(&self) -> u32 {
        self.lines.iter().map(|l| l.slot).filter(|s| *s != NONE).chain(self.closing.iter().copied()).max().map_or(0, |s| s + 1)
    }
    /// The first empty places in a table with this much room.
    fn empty(&self, room: usize) -> Vec<u32> {
        let mut used = vec![false; room];
        for s in self.lines.iter().map(|l| l.slot).chain(self.closing.iter().copied()) {
            if let Some(u) = used.get_mut(s as usize) {
                *u = true;
            }
        }
        (0..room as u32).filter(|n| !used[*n as usize]).take(16).collect()
    }

    /// Takes in a new count. Returns the table entries that must change on the graphics card.
    pub fn update(&mut self, age: f64, alive: u32, joined: u32, counts: &[u32], strays: &[Stray], room: usize) -> Vec<(u32, Genes)> {
        let mut writes = Vec::new();
        let before = self.lines.len();
        let count = |slot: u32| counts.get(slot as usize).copied().unwrap_or(0);
        for s in std::mem::take(&mut self.closing) {
            if count(s) > 0 {
                // Someone was born into it at the last moment.
                self.closing.push(s);
                continue;
            }
            // Children keep their place in the tree, but the card must not take the next owner of the slot for their parent.
            for l in self.lines.iter_mut().filter(|l| l.slot != NONE && l.genes.home == s as f32) {
                l.genes.home = -1.0;
                writes.push((l.slot, l.genes));
            }
        }
        for n in 0..self.lines.len() {
            let l = &mut self.lines[n];
            if l.slot == NONE {
                continue;
            }
            l.now = count(l.slot);
            let before = l.notable();
            l.peak = l.peak.max(l.now);
            if !before && l.notable() {
                self.events.push(Event { age, what: SPECIES_NEW, species: n as u32 });
            }
            if l.now == 0 && (l.peak > 0 || age - l.born > PATIENCE) {
                if l.notable() && l.peak > 0 {
                    self.events.push(Event { age, what: SPECIES_GONE, species: n as u32 });
                }
                l.ended = age;
                // A size of zero closes the entry.
                writes.push((l.slot, Genes { size: 0.0, ..l.genes }));
                self.closing.push(l.slot);
                l.slot = NONE;
            }
        }
        self.full = false;
        let mut empty = if strays.is_empty() { Vec::new() } else { self.empty(room) }.into_iter();
        for s in strays {
            let Some(parent) = self.in_slot(s.slot) else { continue };
            // The same news often comes from several cousins.
            if self.lines.iter().any(|l| l.slot != NONE && (l.slot == s.slot || l.parent == parent as u32) && distance(&l.genes, &s.genes) < SPLIT) {
                continue;
            }
            let Some(slot) = empty.next() else {
                self.full = true;
                break;
            };
            let genes = Genes { home: s.slot as f32, ..s.genes };
            let old = &self.lines[parent];
            let taken = |t: &str| self.lines.iter().any(|l| l.name() == t);
            let name = descendant_name(old.name(), old.genes.kind != genes.kind, self.lines.len() as u32 ^ genes.size.to_bits(), taken);
            self.lines.push(Line::new(&name, genes, parent as u32, slot, age));
            writes.push((slot, genes));
        }
        if joined > 0 && !self.joined {
            self.joined = true;
            self.events.push(Event { age, what: JOINED, species: NONE });
        }
        if alive == 0 && !self.over && !self.lines.is_empty() {
            self.events.push(Event { age, what: LIFE_GONE, species: NONE });
        }
        self.over = alive == 0;
        // Several species can come at once, so the length may jump over any single number.
        if self.lines.len() / 512 > before / 512 {
            self.prune();
        }
        writes
    }

    /// Finds the species for a cell that the player made: a living one that is close enough, or a new one.
    /// Returns its slot, and its table entry if it is new. None if the table is full.
    pub fn settle(&mut self, age: f64, genes: &Genes, parent: Option<usize>, room: usize) -> Option<(u32, Option<Genes>)> {
        let near = self.lines.iter().filter(|l| l.slot != NONE).map(|l| (distance(&l.genes, genes), l.slot)).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((d, slot)) = near {
            if d < SPLIT {
                return Some((slot, None));
            }
        }
        let slot = *self.empty(room).first()?;
        let parent = parent.filter(|n| *n < self.lines.len());
        let old = parent.map(|n| &self.lines[n]);
        let genes = Genes { home: old.filter(|l| l.slot != NONE).map_or(-1.0, |l| l.slot as f32), ..*genes };
        let taken = |t: &str| self.lines.iter().any(|l| l.name() == t);
        let name = descendant_name(old.map_or("", |l| l.name()), old.is_none_or(|l| l.genes.kind != genes.kind), self.lines.len() as u32 ^ genes.size.to_bits(), taken);
        self.lines.push(Line::new(&name, genes, parent.map_or(NONE, |n| n as u32), slot, age));
        Some((slot, Some(genes)))
    }

    /// Forgets extinct twigs that never got going, so that worlds can run for days.
    fn prune(&mut self) {
        let mut keep: Vec<bool> = self.lines.iter().map(|l| l.alive() || l.notable()).collect();
        // Everyone's ancestors stay. Parents always come before their children.
        for n in (0..self.lines.len()).rev() {
            if keep[n] && self.lines[n].parent != NONE {
                keep[self.lines[n].parent as usize] = true;
            }
        }
        let mut place = vec![NONE; keep.len()];
        let mut next = 0;
        for (p, k) in place.iter_mut().zip(&keep) {
            if *k {
                *p = next;
                next += 1;
            }
        }
        let new = |n: u32| if n == NONE { NONE } else { place[n as usize] };
        let mut n = 0;
        self.lines.retain(|_| {
            n += 1;
            keep[n - 1]
        });
        self.lines.iter_mut().for_each(|l| l.parent = new(l.parent));
        self.events.iter_mut().filter(|e| !e.nature()).for_each(|e| e.species = new(e.species));
        self.moved = Some(place);
    }

    /// The nearest ancestor that was more than a twig.
    pub fn real_parent(&self, n: usize) -> Option<usize> {
        let mut p = self.lines[n].parent;
        while p != NONE && !self.lines[p as usize].notable() {
            p = self.lines[p as usize].parent;
        }
        (p != NONE).then_some(p as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::TABLE;

    fn genes(size: f32) -> Genes {
        let mut g = Genes::zeroed();
        g.want[0] = 1.0;
        g.size = size;
        g.home = -1.0;
        g
    }

    #[test]
    fn species_split_and_die_out() {
        let mut t = Tree::new(vec![Line::new("Lumimonas", genes(100.0), NONE, 0, 0.0)], vec![]);
        let mut counts = vec![0; TABLE];
        counts[0] = 50;
        let stray = Stray { slot: 0, genes: genes(300.0) };
        let w = t.update(10.0, 50, 0, &counts, &[stray, stray], TABLE);
        assert_eq!((t.lines.len(), w.len(), w[0].0), (2, 1, 1), "cousins make one species, not two");
        assert!(t.lines[1].name().starts_with("Lumimonas ") && t.lines[1].parent == 0);
        // No members yet, but it gets some time.
        t.update(20.0, 50, 0, &counts, &[], TABLE);
        assert!(t.lines[1].alive() && t.events.is_empty());
        counts[1] = 30;
        t.update(30.0, 80, 0, &counts, &[], TABLE);
        assert_eq!(t.events, [Event { age: 30.0, what: SPECIES_NEW, species: 1 }]);
        // The first species dies out. Its slot is free again one count later, and its child forgets the slot.
        counts[0] = 0;
        let w = t.update(40.0, 30, 0, &counts, &[], TABLE);
        assert!(!t.lines[0].alive() && w == [(0, Genes { size: 0.0, ..genes(100.0) })]);
        let w = t.update(50.0, 30, 0, &counts, &[], TABLE);
        assert_eq!((w.len(), w[0].0, w[0].1.home), (1, 1, -1.0));
        t.update(60.0, 30, 0, &counts, &[Stray { slot: 1, genes: genes(900.0) }], TABLE);
        assert_eq!((t.lines[2].slot, t.lines[2].parent), (0, 1));
        // It never gets a member, and pruning forgets it.
        t.update(400.0, 30, 0, &counts, &[], TABLE);
        assert!(!t.lines[2].alive());
        t.prune();
        assert_eq!(t.lines.len(), 2);
        counts[1] = 0;
        t.update(500.0, 0, 0, &counts, &[], TABLE);
        assert_eq!(t.events.last().unwrap().what, LIFE_GONE);
    }
}
