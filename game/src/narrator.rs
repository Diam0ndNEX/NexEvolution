//! The narrator: short lines about what is happening in a world. It speaks seldom, and never says the same thing twice in a row.
use crate::{
    groups::Group,
    lang::{fill, thousands, tr},
    save::Count,
    tree::{self, Tree},
    world::{Closeup, Stats, DAY},
};
use std::collections::VecDeque;

/// What the narrator can see.
pub struct Glance<'a> {
    /// Age of the world in seconds.
    pub age: f64,
    pub stats: &'a Stats,
    pub tree: &'a Tree,
    pub history: &'a [Count],
    pub mutation: f32,
    pub vents: bool,
    /// The cell that the player follows or looks into.
    pub cell: Option<&'a Closeup>,
    /// The age at which each way of life was first seen, in the order of `Group::ALL`.
    pub ways: &'a [Option<f64>],
    /// How many cells viruses have burst so far, and how often partners gave each other something.
    pub ill: u64,
    pub trades: u64,
}

pub struct Line {
    pub text: String,
    /// When it began, in seconds on the player's clock.
    pub at: f64,
    pub lasts: f64,
}

/// Each topic rests for a while after it was used.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Topic {
    Welcome,
    End,
    Joined,
    Nature(u32),
    Way(usize),
    KindGone(usize),
    Gone,
    New,
    Few(usize),
    Boom(usize),
    Crash(usize),
    Most(u32),
    Hunger,
    Meals,
    Cysts,
    Lead,
    Outbreak,
    Partners,
    Lodgers,
    Cell(u32),
    Fact,
}
impl Topic {
    /// Seconds until it may come up again.
    fn rest(self) -> f64 {
        match self {
            Topic::Fact | Topic::New | Topic::Gone => 75.0,
            Topic::Welcome | Topic::Joined | Topic::Way(_) | Topic::Most(_) => f64::INFINITY,
            Topic::End | Topic::Nature(tree::ERUPTION | tree::PASS_SHUT | tree::PASS_OPEN) => 600.0,
            Topic::Lead | Topic::Partners | Topic::Lodgers => 900.0,
            _ => 300.0,
        }
    }
    /// Things that may cut into the quiet between two lines.
    fn urgent(self) -> bool {
        matches!(self, Topic::Welcome | Topic::End | Topic::Joined | Topic::Nature(_) | Topic::Way(_) | Topic::KindGone(_) | Topic::Outbreak | Topic::Cell(_))
    }
}

/// Quiet seconds between two lines.
const QUIET: f64 = 22.0;
/// How far back the narrator compares, in seconds of the player.
const MEMORY: f64 = 45.0;
/// Round numbers of cells worth a word.
const MARKS: [u32; 6] = [1_000, 5_000, 10_000, 50_000, 100_000, 200_000];

#[derive(Default)]
pub struct Narrator {
    line: Option<Line>,
    said: Vec<(Topic, f64)>,
    seen: VecDeque<(f64, Stats)>,
    /// The time, the deaths by viruses and the gifts of partners at the last looks.
    sums: VecDeque<(f64, u64, u64)>,
    /// Events of the world that were taken in.
    told: Option<usize>,
    facts: usize,
}
impl Narrator {
    /// The line that is on the screen right now.
    pub fn line(&self, now: f64) -> Option<&Line> {
        self.line.as_ref().filter(|l| now < l.at + l.lasts)
    }
    fn rested(&self, t: Topic, now: f64) -> bool {
        self.said.iter().rev().find(|s| s.0 == t).is_none_or(|s| now - s.1 > t.rest())
    }

    /// Looks at the world, about once a second. Returns whether there is a new line.
    pub fn look(&mut self, now: f64, g: &Glance) -> bool {
        let first = self.told.is_none();
        let events = &g.tree.events;
        let from = self.told.replace(events.len()).unwrap_or(events.len()).min(events.len());
        let fresh = &events[from..];
        let before = self.seen.front().map_or_else(|| g.stats.clone(), |s| s.1.clone());
        self.seen.push_back((now, g.stats.clone()));
        self.sums.push_back((now, g.ill, g.trades));
        while self.sums.front().is_some_and(|s| now - s.0 > MEMORY) {
            self.sums.pop_front();
        }
        while self.seen.front().is_some_and(|s| now - s.0 > MEMORY) {
            self.seen.pop_front();
        }
        let wait = self.line.as_ref().map_or(f64::NEG_INFINITY, |l| l.at + l.lasts);
        if now < wait + 1.0 {
            // News that came in while a line was up is looked at again after it.
            self.told = Some(from);
            return false;
        }
        let calm = now > wait + QUIET;
        let found = self.topics(first, now, g, fresh, &before).into_iter().find(|t| self.rested(t.0, now) && (t.0.urgent() || calm));
        let Some((topic, text)) = found else {
            if !calm {
                self.told = Some(from);
            }
            return false;
        };
        if topic == Topic::Fact {
            self.facts += 1;
        }
        self.said.retain(|s| s.0 != topic);
        self.said.push((topic, now));
        // Long enough to read it twice.
        let lasts = (2.5 + text.chars().count() as f64 * 0.065).clamp(4.5, 11.0);
        self.line = Some(Line { text, at: now, lasts });
        // Changes are counted from here on.
        self.seen.drain(..self.seen.len().saturating_sub(1));
        if matches!(topic, Topic::Outbreak | Topic::Partners) {
            self.sums.drain(..self.sums.len().saturating_sub(1));
        }
        true
    }

    /// Everything that could be said, the most important first.
    fn topics(&self, first: bool, now: f64, g: &Glance, fresh: &[tree::Event], before: &Stats) -> Vec<(Topic, String)> {
        let s = g.stats;
        let mut out: Vec<(Topic, String)> = Vec::new();
        if first {
            let t = if s.alive == 0 {
                tr("Nothing lives here any more. Only the water still moves.").into()
            } else if g.age > 120.0 {
                fill("This sea is {} old. Life goes on from where it stopped.", &[&crate::app::clock(g.age)])
            } else if s.alive == 1 {
                tr("One cell, alone in a whole sea. Everything begins with it.").into()
            } else {
                tr("A new sea. Nobody planned what will become of it.").into()
            };
            out.push((Topic::Welcome, t));
            return out;
        }
        if s.alive == 0 {
            if before.alive > 0 || fresh.iter().any(|e| e.what == tree::LIFE_GONE) {
                out.push((Topic::End, tr("The last cell is gone. The water keeps every atom of it.").into()));
            }
            return out;
        }
        for e in fresh.iter().filter(|e| e.what == tree::JOINED) {
            debug_assert_eq!(e.species, tree::NONE);
            out.push((Topic::Joined, tr("One cell swallowed another and did not digest it. Now the two live as one.").into()));
        }
        // Fast-forward brings many at once, and only the latest is still news.
        if let Some(e) = fresh.iter().rev().find(|e| e.nature()) {
            let t = match e.what {
                tree::ERUPTION | tree::CALL_ERUPTION => Some(tr("Down below, the seabed breaks open. The ash will feed whoever survives the heat.")),
                tree::PASS_SHUT => Some(tr("The ground shook, and rocks closed the way between two basins. From now on, life on each side goes its own way.")),
                tree::PASS_OPEN => Some(tr("The ground shook, and a new way opened between two basins. Strangers will meet.")),
                tree::VENT | tree::CALL_METEOR => None,
                tree::HAPPEN.. => crate::happen::Happen::of(e.what).map(|(_, h)| crate::happen::say(h.told)),
                tree::CALL_STORM => Some(tr("You have called, and the wind has come. Whoever floats near the surface will be somewhere else tomorrow.")),
                tree::CALL_QUAKE => Some(tr("You shake the ground, and a mountain gives in. Its way through is no longer where it was.")),
                tree::ICE_AGE | tree::CALL_ICE => Some(tr("It grows cold. The ice will spread from the edges and take the light away from the water below.")),
                tree::WARM_AGE | tree::CALL_WARM => Some(tr("The ice draws back. For a long time, this sea will be warm.")),
                tree::AGE_OVER => Some(tr("The climate settles. The sea looks almost like it used to.")),
                tree::SLIDE | tree::CALL_SLIDE => Some(tr("A slope gives way. Mud buries whoever lives below, and feeds the deep.")),
                tree::GIANT => Some(tr("Something huge has died far away, and now it sinks past us into the dark. Down there, its body is a feast that lasts for days.")),
                tree::HATCH => Some(tr("They were thought to be gone for good. But some of them had slept in the mud, and now they are back.")),
                tree::FLIP => Some(tr("North becomes south. While the sky has no shield, children will differ more from their mothers.")),
                _ => Some(tr("A stone from the sky has hit the sea. Dust will dim the sun for days, and the plants will feel it first.")),
            };
            out.extend(t.map(|t| (Topic::Nature(e.what), t.into())));
        }
        // Those of the first day were there all along.
        for (way, first) in Group::ALL.iter().zip(g.ways) {
            if first.is_some_and(|t| t > DAY && g.age - t < 120.0) {
                out.push((Topic::Way(*way as usize), fill("For the first time, this sea has a new way of life: {}.", &[&tr(way.name())])));
            }
        }
        for k in 0..4 {
            if before.kinds[k] > 0 && s.kinds[k] == 0 {
                let t = [
                    tr("The last plant has died. Grazers will have to find other food."),
                    tr("The last grazer has died. Whoever hunted them must look elsewhere."),
                    tr("The last hunter has died. The sea has become a little safer."),
                    tr("The last simple cell has died."),
                ][k];
                out.push((Topic::KindGone(k), t.into()));
            }
        }
        if let Some(c) = g.cell {
            self.about_cell(c, &mut out);
        }
        for e in fresh.iter().rev() {
            let Some(l) = e.line().and_then(|n| g.tree.lines.get(n)) else { continue };
            if e.what == tree::SPECIES_GONE && l.peak >= 100 {
                out.push((Topic::Gone, fill("{} has died out. At its height, this species had {} cells.", &[&l.name(), &thousands(l.peak)])));
            }
            if let (tree::SPECIES_NEW, Some(p)) = (e.what, g.tree.real_parent(e.species as usize)) {
                out.push((Topic::New, fill("{} has parted from {}. Many small changes made it a species of its own.", &[&l.name(), &g.tree.lines[p].name()])));
            }
        }
        let past = g.history.iter().map(|h| h[1..].iter().sum::<u32>()).max().unwrap_or(0).max(before.alive);
        if let Some(m) = MARKS.iter().rev().find(|m| s.alive > **m) {
            if past <= *m {
                out.push((Topic::Most(*m), fill("For the first time, more than {} cells live here.", &[&thousands(*m)])));
            }
        }
        for k in 0..4 {
            let (was, is) = (before.kinds[k], s.kinds[k]);
            let n = thousands(is);
            if (2..=30).contains(&is) && was > is && was >= 40 {
                let t = match k {
                    0 => fill("Only {} plants are left. Now each one counts.", &[&n]),
                    1 => fill("Only {} grazers are left. Now each one counts.", &[&n]),
                    2 => fill("Only {} hunters are left. Now each one counts.", &[&n]),
                    _ => fill("Only {} simple cells are left. Now each one counts.", &[&n]),
                };
                out.push((Topic::Few(k), t));
            } else if is > was + 100 && is as f32 > was as f32 * 1.4 {
                let t = match k {
                    0 => fill("The plants are spreading. There are {} of them now.", &[&n]),
                    1 => fill("The grazers are doing well. There are {} of them now.", &[&n]),
                    2 => fill("The hunters are multiplying. There are {} of them now.", &[&n]),
                    _ => fill("The simple cells are spreading. There are {} of them now.", &[&n]),
                };
                out.push((Topic::Boom(k), t));
            } else if was > is + 100 && (is as f32) < was as f32 * 0.65 {
                let t = match k {
                    0 => fill("The plants are dwindling. {} are left.", &[&n]),
                    1 => fill("The grazers are dwindling. {} are left.", &[&n]),
                    2 => fill("The hunters are dwindling. {} are left.", &[&n]),
                    _ => fill("The simple cells are dwindling. {} are left.", &[&n]),
                };
                out.push((Topic::Crash(k), t));
            }
        }
        let (ill, gifts) = self.sums.front().map_or((0, 0), |b| (g.ill.saturating_sub(b.1), g.trades.saturating_sub(b.2)));
        if ill > 40 && ill * 50 > s.alive as u64 {
            out.push((Topic::Outbreak, fill("A virus is going round. Lately, {} cells have burst and set new viruses free.", &[&thousands(ill as u32)])));
        }
        if s.lodgers >= 5 {
            out.push((Topic::Lodgers, fill("{} parasites live inside other cells. They eat with their hosts and weaken them.", &[&thousands(s.lodgers)])));
        }
        if gifts > 300 {
            out.push((Topic::Partners, tr("Cells of different species sit side by side and feed each other. Each has what the other lacks.").into()));
        }
        if s.resting > 50 && s.resting * 3 > s.alive {
            out.push((Topic::Cysts, fill("Food is scarce. {} cells rest in cysts and wait.", &[&thousands(s.resting)])));
        }
        if let Some(l) = g.tree.lines.iter().filter(|l| l.alive()).max_by_key(|l| l.now) {
            if s.alive > 200 && l.now * 2 > s.alive {
                out.push((Topic::Lead, fill("{} is everywhere. More than half of all cells belong to it.", &[&l.name()])));
            }
        }
        let (starved, eaten) = (s.starved.wrapping_sub(before.starved), s.eaten.wrapping_sub(before.eaten));
        if starved > 100 && starved > eaten.saturating_mul(2) {
            out.push((Topic::Hunger, tr("Lately, far more cells starve than get eaten.").into()));
        }
        if eaten > 100 && eaten > starved.saturating_mul(2) {
            out.push((Topic::Meals, tr("Lately, far more cells get eaten than starve.").into()));
        }
        // Something to think about, when nothing else happens.
        if self.line.as_ref().is_none_or(|l| now - l.at > 60.0) {
            let mut facts = vec![
                tr("Every cell here decides for itself, with 128 links between its signals."),
                tr("Nothing here is lost. When a cell dies, its atoms feed others."),
                tr("There is no goal here. What lives on, lives on."),
                tr("The light fades on its way down. In the depths, life waits for what sinks."),
            ];
            if g.mutation > 0.0 {
                facts.push(tr("Every division copies the genes. Now and then, one of them changes."));
            }
            if g.vents {
                facts.push(tr("Hot vents on the seabed feed cells that need no light."));
            }
            out.push((Topic::Fact, facts[self.facts % facts.len()].into()));
        }
        out
    }

    fn about_cell(&self, close: &Closeup, out: &mut Vec<(Topic, String)>) {
        let c = &close.cell;
        let body = c.body().max(1) as f32;
        let topic = Topic::Cell(c.seed);
        if c.divide > 0.0 {
            out.push((topic, tr("It is dividing. In a moment there will be two of them.").into()));
        } else if c.host != 0 {
            out.push((topic, tr("It lives inside another cell and eats what its host has swallowed.").into()));
        } else if c.virus > 0.0 {
            out.push((topic, tr("A virus has taken over. Instead of itself, this cell builds new viruses, until it bursts.").into()));
        } else if c.lodgers >= 1.0 {
            out.push((topic, tr("It is not alone. A parasite lives inside it and takes a share of its food.").into()));
        } else if c.rest > 0.0 {
            out.push((topic, tr("It has wrapped itself in a cyst. It can wait like this for a long time.").into()));
        } else if c.atp < body * 0.08 {
            out.push((topic, tr("This one is running out of energy. It must find food or light soon.").into()));
        } else if c.gut_c as f32 > body * 0.15 {
            out.push((topic, tr("It has swallowed something, and now it takes its meal apart.").into()));
        } else if c.generation >= 5 {
            out.push((topic, fill("Behind this cell stand {} generations. Every one of them lived long enough to divide.", &[&thousands(c.generation)])));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{species::Genes, tree::{Event, NONE}};

    fn stats(kinds: [u32; 4]) -> Stats {
        Stats { kinds, alive: kinds.iter().sum(), ..Default::default() }
    }
    fn glance<'a>(stats: &'a Stats, tree: &'a Tree, history: &'a [Count]) -> Glance<'a> {
        Glance { age: 10.0, stats, tree, history, mutation: 0.3, vents: false, cell: None, ways: &[], ill: 0, trades: 0 }
    }

    #[test]
    fn it_tells_what_changed_and_then_is_quiet() {
        let tree = Tree::default();
        let past = [[0, 9000, 0, 0, 0]];
        let mut n = Narrator::default();
        let (many, few) = (stats([4000, 1000, 200, 0]), stats([4100, 1000, 0, 0]));
        assert!(n.look(0.0, &glance(&many, &tree, &past)) && n.line(1.0).unwrap().text.starts_with("A new sea"));
        assert!(!n.look(2.0, &glance(&many, &tree, &past)), "one line at a time");
        // The end of a kind can't wait.
        let after = n.line.as_ref().unwrap().lasts + 2.0;
        assert!(n.look(after, &glance(&few, &tree, &past)) && n.line(after).unwrap().text.starts_with("The last hunter"));
        for t in 1..20 {
            assert!(!n.look(after + t as f64, &glance(&few, &tree, &past)), "quiet after a line");
        }
        // With nothing new, there is a fact by and by, and not the same one again.
        let mut facts = Vec::new();
        for t in 20..400 {
            if n.look(after + t as f64, &glance(&few, &tree, &past)) {
                facts.push(n.line.as_ref().unwrap().text.clone());
            }
        }
        assert!((3..6).contains(&facts.len()), "{facts:?}");
        assert!(facts.windows(2).all(|w| w[0] != w[1]));
    }

    #[test]
    fn an_outbreak_is_told() {
        let tree = Tree::default();
        let s = stats([1000, 100, 20, 0]);
        let mut n = Narrator::default();
        let mut told = 0;
        for t in 0..100 {
            let mut g = glance(&s, &tree, &[]);
            g.ill = 5000 + t * 3;
            told += (n.look(t as f64, &g) && n.line.as_ref().unwrap().text.starts_with("A virus")) as u32;
        }
        assert_eq!(told, 1);
    }

    #[test]
    fn a_new_way_of_life_is_told_once() {
        let tree = Tree::default();
        let s = stats([400, 100, 20, 0]);
        let mut ways = vec![None; Group::ALL.len()];
        ways[Group::Grazer as usize] = Some(30.0);
        let mut n = Narrator::default();
        let at = |ways: &[Option<f64>], n: &mut Narrator, t: f64| {
            let mut g = glance(&s, &tree, &[]);
            (g.age, g.ways) = (1000.0 + t, ways);
            n.look(t, &g).then(|| n.line.as_ref().unwrap().text.clone())
        };
        at(&ways, &mut n, 0.0);
        ways[Group::Omnivore as usize] = Some(1020.0);
        let told: Vec<String> = (1..400).filter_map(|t| at(&ways, &mut n, t as f64)).filter(|t| t.contains("way of life")).collect();
        assert_eq!(told, ["For the first time, this sea has a new way of life: Omnivore."]);
    }

    #[test]
    fn news_that_come_during_a_line_are_not_lost() {
        let mut tree = Tree::default();
        let s = stats([4000, 10, 10, 0]);
        let mut n = Narrator::default();
        assert!(n.look(0.0, &glance(&s, &tree, &[])));
        tree.lines = vec![tree::Line::new("Vela alba", bytemuck::Zeroable::zeroed(), NONE, 0, 0.0); 1];
        tree.lines[0].genes = Genes { size: 100.0, ..bytemuck::Zeroable::zeroed() };
        tree.lines[0].peak = 1234;
        tree.events.push(Event { age: 11.0, what: tree::SPECIES_GONE, species: 0 });
        let mut told = false;
        for t in 1..60 {
            told |= n.look(t as f64, &glance(&s, &tree, &[])) && n.line.as_ref().unwrap().text == "Vela alba has died out. At its height, this species had 1,234 cells.";
        }
        assert!(told);
    }
}
