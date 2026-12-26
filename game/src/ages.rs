//! The ages of a world, such as "The Great Rust": what was special about each part of its history. They follow from the
//! curves of the statistics alone, so nothing about them is saved, and going back in time brings the old ones back.
use crate::ledger::Curves;

/// What an age can be called for: its key, names for the first, second and third time, and what made it special.
pub const KINDS: [([&str; 3], &str); 18] = [
    (["The Silence", "The Second Silence", "The Empty Sea"], "Nothing lived in the sea"),
    (["The Great Dying", "The Second Dying", "The Dark Years"], "Most cells died within a short time"),
    (["The Great Rust", "The Second Rust", "The Red Sea"], "Oxygen turned the iron of the sea into rust"),
    (["The Great Breath", "The Second Breath", "The Clear Air"], "Oxygen filled the air"),
    (["The Long Winter", "The Second Winter", "The White Sea"], "Ice covered much of the sea"),
    (["The Time of Fire", "The Second Fire", "The Burning Depths"], "Vents and volcanoes heated the sea from below"),
    (["The Plague", "The Second Plague", "The Fever Years"], "Viruses killed more cells than hunger"),
    (["The Great Hunger", "The Lean Years", "The Second Hunger"], "Food ran out, and most of the dead had starved"),
    (["The Great Sleep", "The Second Sleep", "The Still Sea"], "Many cells waited in cysts for better times"),
    (["The Sour Sea", "The Bitter Years", "The Second Souring"], "Too much carbon dioxide made the water sour"),
    (["The Foul Sea", "The Breathless Years", "The Second Fouling"], "Much of the water had hardly any oxygen"),
    (["The Great Flowering", "The Second Flowering", "The Time of Many"], "New species appeared faster than ever"),
    (["The Time of the Small", "The Return of the Small", "The Simple Years"], "Simple cells without a nucleus ruled the sea"),
    (["The Green Time", "The Second Green", "The Wide Meadows"], "Plants filled the light"),
    (["The Time of the Grazers", "The Return of the Grazers", "The Great Feast"], "Grazers did better than ever"),
    (["The Time of Teeth", "The Return of the Hunters", "The Restless Sea"], "There were many hunters, and nobody was safe"),
    (["The Balance", "The Second Balance", "The Quiet Years"], "Nobody ruled, and life went its way"),
    (["The Beginning", "The Beginning", "The Beginning"], "The first cells spread through the sea"),
];
const BALANCE: usize = 16;
const BEGINNING: usize = 17;
/// Seconds that an age lasts at least. In a long history, short ones are forgotten.
const SHORTEST: f64 = 300.0;
const MOST: f64 = 24.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Age {
    pub from: f64,
    pub to: f64,
    /// Its place in `KINDS`.
    pub kind: usize,
    /// How many of this kind came before.
    pub nth: usize,
}
impl Age {
    pub fn name(&self) -> &'static str {
        KINDS[self.kind].0[self.nth.min(2)]
    }
    pub fn why(&self) -> &'static str {
        KINDS[self.kind].1
    }
}

/// How strongly each kind of age shows between two places in the curves. Above 1 it is worth a name.
fn signs(c: &Curves, from: usize, to: usize) -> [f64; KINDS.len()] {
    let at = |key: &str, n: usize| c.values.get(key).and_then(|v| *v.get(n)?).unwrap_or(0.0);
    let now = |key: &str| at(key, to);
    let more = |key: &str| if c.values.get(key).is_some_and(|v| v.get(from).is_some_and(|v| v.is_some())) { now(key) - at(key, from) } else { 0.0 };
    let all = now("kind.all");
    let part = |key: &str| now(key) / all.max(1.0);
    let died = more("died").max(1.0);
    let share = |key: &str| more(key) / died * (died / (0.2 * all.max(1.0))).min(1.0);
    let red = |n: usize| at("sea.rust", n) / (at("sea.rust", n) + at("sea.iron", n)).max(0.1);
    let mut s = [0.0; KINDS.len()];
    s[0] = if all < 1.0 { 1e9 } else { 0.0 };
    s[1] = (at("kind.all", from) - all) / at("kind.all", from).max(200.0) / 0.4;
    s[2] = (red(to) - red(from)) / 0.15 * f64::from(red(to) > 0.3);
    s[3] = more("air.oxygen") / 0.05;
    s[4] = now("world.ice") / 0.45;
    s[5] = now("world.vents") / 0.3;
    s[6] = share("died.viruses") / 0.4;
    s[7] = share("died.starved") / 0.6;
    s[8] = now("resting") / 0.35;
    s[9] = now("sea.sour") / 0.4;
    s[10] = now("sea.airless") / 0.5;
    s[11] = more("species") / at("species", from).max(12.0) / 0.6;
    s[12] = part("kind.simple") / 0.6;
    s[13] = part("kind.plants") / 0.6;
    s[14] = part("kind.grazers") / 0.3;
    s[15] = part("kind.hunters") / 0.22;
    s[BALANCE] = 1.0;
    s
}

/// All ages of a world, from its beginning until now.
pub fn ages(c: &Curves) -> Vec<Age> {
    let (Some(first), Some(last)) = (c.ages.first(), c.ages.last()) else { return Vec::new() };
    let shortest = SHORTEST.max((last - first) / MOST);
    let mut all: Vec<Age> = Vec::new();
    for (n, age) in c.ages.iter().enumerate() {
        let from = c.ages.partition_point(|a| *a < age - shortest);
        let s = signs(c, from.min(n), n);
        // Whatever goes on already stays a little longer than it would come.
        let on = all.last().map(|a| a.kind);
        let kind = if age - first < shortest && *first < SHORTEST { BEGINNING } else { (0..s.len()).max_by(|a, b| (s[*a] * if on == Some(*a) { 1.15 } else { 1.0 }).total_cmp(&(s[*b] * if on == Some(*b) { 1.15 } else { 1.0 }))).unwrap_or(BALANCE) };
        match all.last_mut() {
            Some(a) if a.kind == kind => a.to = *age,
            _ => {
                if let Some(a) = all.last_mut() {
                    a.to = *age;
                }
                all.push(Age { from: *age, to: *age, kind, nth: 0 });
            }
        }
    }
    // The shortest ones become part of the longer of their neighbours, until all are long enough.
    while let Some(n) = (0..all.len()).filter(|n| all.len() > 1 && all[*n].to - all[*n].from < shortest * 0.8).min_by(|a, b| (all[*a].to - all[*a].from).total_cmp(&(all[*b].to - all[*b].from))) {
        let long = |n: usize| all.get(n).map_or(-1.0, |a: &Age| a.to - a.from);
        let gone = all[n];
        if n > 0 && long(n - 1) >= long(n + 1) { all[n - 1].to = gone.to } else { all[n + 1].from = gone.from }
        all.remove(n);
        all.dedup_by(|b, a| a.kind == b.kind && { a.to = b.to; true });
    }
    let mut seen = [0; KINDS.len()];
    for a in &mut all {
        a.nth = seen[a.kind];
        seen[a.kind] += 1;
    }
    all
}

#[cfg(test)]
pub fn texts() -> Vec<&'static str> {
    KINDS.iter().flat_map(|k| k.0.into_iter().chain([k.1])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_history_gets_its_ages() {
        let mut c = Curves::default();
        let mut put = |key: &str, f: &dyn Fn(f64) -> f64| {
            c.ages = (0..300).map(|n| n as f64 * 30.0).collect();
            c.values.insert(key.to_string(), c.ages.iter().map(|a| Some(f(*a))).collect());
        };
        let when = |a: f64, from: f64, to: f64| if a >= from && a < to { 1.0 } else { 0.0 };
        put("kind.all", &|a| 1000.0 - 1000.0 * when(a, 8000.0, 9999.0));
        put("kind.plants", &|a| 400.0 + 350.0 * when(a, 1000.0, 3000.0));
        put("world.ice", &|a| 0.1 + 0.6 * (when(a, 3000.0, 4500.0) + when(a, 6000.0, 7000.0)));
        // Too short to be called an age.
        put("resting", &|a| 0.9 * when(a, 5000.0, 5100.0));
        let all = ages(&c);
        let names: Vec<_> = all.iter().map(|a| a.name()).collect();
        assert_eq!(names, ["The Beginning", "The Balance", "The Green Time", "The Long Winter", "The Second Balance", "The Second Winter", "The Quiet Years", "The Silence"]);
        assert!(all.windows(2).all(|w| w[0].to == w[1].from) && all[0].from == 0.0);
        assert!(ages(&Curves::default()).is_empty());
    }
}
