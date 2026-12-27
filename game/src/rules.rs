//! The rules of a running world, which the player can change at any time: how fast genes change, how much food there is, how
//! warm it is and so on. They are kept with the notes about the world, so going back in time also turns them back.
use crate::shape::VIRUS;
use crate::world::{LifePipelines, Stats, World, CHANNELS};
use serde::{Deserialize, Serialize};

/// How often things happen by themselves: never, as the world was made, twice as often, and four times as often.
pub const QUIET: u8 = 0;
pub const AS_MADE: u8 = 1;

/// 1 is always as the game is balanced.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    /// The chance that a newborn cell carries a changed gene, or none if it is still the one that the world was made with.
    pub mutation: Option<f32>,
    /// How much food there is, compared with what there was before the player changed it.
    pub food: f32,
    /// How much energy eaters need, and how easily they catch their prey.
    pub hunger: f32,
    pub luck: f32,
    /// How old cells get, and how easily viruses get into them.
    pub life: f32,
    pub virus: f32,
    /// How bright the days are, and how harsh the light.
    pub sun: f32,
    pub harsh: f32,
    /// How many degrees warmer the sea is.
    pub warm: f32,
    pub salt: f32,
    /// From which age on things happened how often. Before the first entry it is as the world was made.
    pub pace: Vec<(f64, u8)>,
    /// All phosphorus of this world before its food was changed, and how much there shall be, while it is on its way.
    pub plain: Option<u32>,
    pub goal: Option<u32>,
}
impl Default for Rules {
    fn default() -> Self {
        Self { mutation: None, food: 1.0, hunger: 1.0, luck: 1.0, life: 1.0, virus: 1.0, sun: 1.0, harsh: 1.0, warm: 0.0, salt: 1.0, pace: Vec::new(), plain: None, goal: None }
    }
}
impl Rules {
    /// How often things happen from the last change on.
    pub fn events(&self) -> u8 {
        self.pace.last().map_or(AS_MADE, |p| p.1)
    }
    /// From this age on, things happen this often.
    pub fn set_events(&mut self, age: f64, often: u8) {
        self.pace.retain(|p| p.0 < age);
        if self.events() != often {
            self.pace.push((age, often));
        }
    }
    /// Whether everything is as the world was made.
    pub fn usual(&self) -> bool {
        Self { pace: Vec::new(), plain: None, goal: None, ..self.clone() } == Self::default() && self.events() == AS_MADE
    }
}

/// Seconds of the world in which food for one more atom of phosphorus in each patch comes in. A fresh sea has about 24.
const EACH: f64 = 4.0;
/// What comes with that atom, in the order of common.wgsl, about as in a fresh sea.
const MEAL: [(usize, i32); 6] = [(0, 10), (2, 4), (3, 3), (4, 3), (6, 1), (8, 1)];
const IRON: usize = 13;

impl World {
    /// The chance that a newborn cell carries a changed gene, before weather and planet add to it.
    pub fn mutation(&self) -> f32 {
        self.tale.rules.mutation.unwrap_or(self.recipe.mutation)
    }
    /// Lets the world run by other rules from now on. `now` is the last count.
    pub fn rule(&mut self, mut new: Rules, now: Option<&Stats>) {
        if let (true, Some(s)) = (new.food != self.tale.rules.food, now) {
            let plain = *new.plain.get_or_insert(s.phosphorus);
            new.goal = Some((plain as f64 * new.food as f64).min(u32::MAX as f64) as u32);
            if self.tale.rules.goal.is_none() {
                self.fed = self.age();
            }
        }
        self.tale.rules = new;
        self.obey();
        // It shows at once, also while time stands still.
        self.weather = self.nature.weather(&self.sites, self.age());
    }
    /// Tells the weather about the rules.
    pub(crate) fn obey(&mut self) {
        self.nature.obey(&self.tale.rules);
    }
    /// Brings food into the whole sea, or takes it out, until there is as much as the player wants. Nothing is taken from
    /// living cells, so less food takes until enough of them have died. Returns whether the amount of matter has changed.
    pub fn feed(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &LifePipelines, now: &Stats) -> bool {
        let Some(goal) = self.tale.rules.goal else { return false };
        let open = self.open_patches().max(1) as f64;
        let gap = (goal as f64 - now.phosphorus as f64) / open;
        if gap.abs() < 1.0 {
            self.tale.rules.goal = None;
            return false;
        }
        let due = ((self.age() - self.fed) / EACH).floor();
        if due < 1.0 {
            return false;
        }
        // Never more than a part of what is missing, since the last count is a moment old.
        let much = due.min((gap.abs() / 2.0).ceil()).min(8.0) as i32;
        let turn = (self.age() / EACH) as i64;
        self.fed = self.age();
        let sign = gap.signum() as i32;
        let mut all = [0i32; CHANNELS as usize];
        MEAL.iter().for_each(|(n, each)| all[*n] = each * much * sign);
        all[IRON] = sign * (much / 3 + (turn % 3 < (much % 3) as i64) as i32);
        debug_assert!(all[VIRUS] == 0);
        // So wide that every patch gets the same.
        self.pour_all(device, queue, p, all, [0.0; 2], 1e9, false);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules_are_kept_and_older_worlds_have_the_usual_ones() {
        let mut r = Rules { mutation: Some(0.0), food: 2.0, ..Default::default() };
        r.set_events(50.0, 3);
        r.set_events(80.0, 0);
        assert_eq!((r.events(), r.pace.len(), r.usual()), (0, 2, false));
        assert_eq!(serde_json::from_slice::<Rules>(&serde_json::to_vec(&r).unwrap()).unwrap(), r);
        assert!(serde_json::from_str::<crate::tale::Tale>("{}").unwrap().rules.usual());
        r = Rules::default();
        r.set_events(5.0, 2);
        r.set_events(9.0, AS_MADE);
        assert!(r.usual());
    }
}
