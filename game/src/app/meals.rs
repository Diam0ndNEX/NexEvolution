//! What a cell lives from at this moment, in words.
use super::*;
use crate::tale::ATE;

/// Seconds after a meal in which what is in its stomach is still that prey.
const FRESH: f64 = 90.0;

pub fn eating(live: &Live, close: &Closeup) -> Option<String> {
    let (c, g) = (&close.cell, &close.genes);
    let b = c.body().max(1) as f32;
    if c.gut_c as f32 > b * 0.04 {
        let life = live.world.tale.lives.iter().rev().find(|l| l.slot == close.slot && !l.over);
        let prey = life.and_then(|l| l.moments.iter().rev().find(|m| m.what == ATE)).filter(|m| live.world.age() - m.age < FRESH);
        let name = prey.and_then(|m| m.who).and_then(|w| live.world.tree.lines.get(w as usize)).map(|l| l.name());
        return Some(match name {
            Some(n) => fill("Eating: {}", &[&n]),
            // It swallowed this before the player looked, so nobody knows who it was.
            None if c.meals > 0.0 => tr("Digesting a meal").into(),
            None => tr("Eating scraps of dead cells").into(),
        });
    }
    if c.virus > 0.0 {
        return Some(fill("Full of viruses: {}", &[&super::cell::percent(c.virus.min(1.0))]));
    }
    let green = c.org[9] as f32 / b + 0.3 * g.skin_light;
    let words = if green * c.light > 0.02 {
        tr("Living on light")
    } else if g.skin_vent > 0.0 {
        tr("Living on the chemicals of hot vents")
    } else if green > 0.02 && c.starch as f32 > b * 0.05 {
        tr("Living on its stores of starch")
    } else if c.org[12] > 0 {
        tr("Looking for food")
    } else if close.water[3] > 2 {
        tr("Drinking sugar from the water")
    } else {
        return None;
    };
    Some(words.into())
}

/// What a cell does at this moment, in a few words.
pub fn doing(live: &Live, close: &Closeup) -> String {
    let c = &close.cell;
    if c.rest > 0.0 {
        tr("Resting in a cyst until food comes").into()
    } else if c.divide > 0.0 {
        tr("Dividing").into()
    } else if c.atp <= c.body().max(1) as f32 * 0.02 {
        tr("Starving").into()
    } else if let Some(food) = eating(live, close) {
        food
    } else if c.thrust > 0.4 {
        tr("Swimming").into()
    } else {
        tr("Drifting").into()
    }
}
