//! What a species lives from, and what to call that. Nothing in the world follows from a group: it only names what
//! cells turned out to do, from what they took in lately.
use crate::species::Genes;

/// Where carbon can come from, in the order of `ate` in life.wgsl.
pub const SOURCES: [&str; 8] = ["Light", "Chemicals in the water", "Dissolved sugar", "Scraps of dead cells", "Plants and simple cells", "Plant eaters", "Hunters", "Its own species"];
/// The share of each of the `SOURCES`. All zero means that nobody knows yet.
pub type Diet = [f32; 8];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Plant,
    LightCatcher,
    ChemicalEater,
    SugarDrinker,
    Scavenger,
    FilterFeeder,
    Grazer,
    Hunter,
    TopHunter,
    Omnivore,
    GreenGrazer,
    GreenHunter,
    Cannibal,
    Unknown,
    // Last, since worlds remember these by their place.
    MixedFeeder,
}
impl Group {
    pub const ALL: [Group; 15] = {
        use Group::*;
        [Plant, LightCatcher, ChemicalEater, SugarDrinker, Scavenger, FilterFeeder, Grazer, Hunter, TopHunter, Omnivore, GreenGrazer, GreenHunter, Cannibal, Unknown, MixedFeeder]
    };
    pub fn name(self) -> &'static str {
        match self {
            Group::Plant => "Plant-like",
            Group::LightCatcher => "Light catcher",
            Group::ChemicalEater => "Chemical eater",
            Group::SugarDrinker => "Sugar drinker",
            Group::Scavenger => "Scavenger",
            Group::FilterFeeder => "Filter feeder",
            Group::Grazer => "Grazer",
            Group::Hunter => "Hunter",
            Group::TopHunter => "Top hunter",
            Group::Omnivore => "Omnivore",
            Group::GreenGrazer => "Green grazer",
            Group::GreenHunter => "Green hunter",
            Group::Cannibal => "Cannibal",
            Group::Unknown => "Unknown way of life",
            Group::MixedFeeder => "Mixed feeder",
        }
    }
    /// What it takes to live like this, for the list of the ways of life.
    pub fn about(self) -> &'static str {
        match self {
            Group::Plant => "Chloroplasts make sugar from sunlight. Everyone else lives from them in the end.",
            Group::LightCatcher => "No nucleus, but colors in the skin that catch light",
            Group::ChemicalEater => "Burns sulfide, methane or iron from the vents, even without sun",
            Group::SugarDrinker => "Soaks up sugar that others lose, through its skin",
            Group::Scavenger => "Lives from the scraps of the dead",
            Group::FilterFeeder => "Beating hairs drive scraps from the water into its mouth",
            Group::Grazer => "Swallows plants and simple cells",
            Group::Hunter => "Swallows those who eat plants",
            Group::TopHunter => "Lives mostly from other hunters",
            Group::Omnivore => "Eats plants and animals, whatever comes along",
            Group::GreenGrazer => "Catches light and eats plants as well",
            Group::GreenHunter => "Catches light and hunts as well",
            Group::Cannibal => "Eats its own species too",
            Group::Unknown => "It has not eaten enough yet to tell",
            Group::MixedFeeder => "Lives from a bit of everything: light, chemicals, sugar and scraps",
        }
    }
    /// The group of cells with these genes that live from this.
    pub fn of(diet: &Diet, genes: &Genes) -> Self {
        let all: f32 = diet.iter().sum();
        if all <= 0.0 {
            return Self::likely(genes);
        }
        let [light, vent, sugar, scraps, plants, grazers, hunters, own] = diet.map(|v| v / all);
        let animals = grazers + hunters + own;
        if own > 0.2 {
            Group::Cannibal
        } else if light > 0.2 && plants + animals > 0.2 {
            if animals > plants {
                Group::GreenHunter
            } else {
                Group::GreenGrazer
            }
        } else if light > 0.5 {
            if genes.want[9] > 0.01 {
                Group::Plant
            } else {
                Group::LightCatcher
            }
        } else if vent > 0.5 {
            Group::ChemicalEater
        } else if plants > 0.2 && animals > 0.2 {
            Group::Omnivore
        } else if hunters > 0.25 && hunters > grazers {
            Group::TopHunter
        } else if animals > 0.5 {
            Group::Hunter
        } else if plants > 0.5 {
            Group::Grazer
        } else if scraps > 0.5 {
            // Beating hairs drive the water with its scraps towards the mouth.
            if genes.want[21] > 0.03 {
                Group::FilterFeeder
            } else {
                Group::Scavenger
            }
        } else if sugar > 0.5 {
            Group::SugarDrinker
        } else {
            Group::MixedFeeder
        }
    }
    /// A first guess from the genes, for cells that have not lived yet.
    pub fn likely(g: &Genes) -> Self {
        let green = g.want[9] > 0.03 || g.skin_light > 0.1;
        match g.kind {
            0 => Group::Plant,
            1 | 2 if g.cannibal > 0.5 => Group::Cannibal,
            1 if green => Group::GreenGrazer,
            2 if green => Group::GreenHunter,
            1 | 2 if (0.4..=0.6).contains(&g.taste) => Group::Omnivore,
            1 => Group::Grazer,
            2 => Group::Hunter,
            _ if g.skin_vent > 0.2 || g.bond[1..].iter().chain(&g.guest[3..]).any(|v| *v > 0.2) => Group::ChemicalEater,
            _ if g.skin_light > 0.03 => Group::LightCatcher,
            _ if g.outside > 0.1 => Group::Scavenger,
            _ => Group::SugarDrinker,
        }
    }
}

/// Reads what a cell remembers of its food: eight numbers of one byte each.
pub fn remembered(food: [u32; 2]) -> Diet {
    let bytes: [u8; 8] = bytemuck::cast(food);
    shares(bytes.map(u32::from), 1)
}
/// The same for many cells together. While they have taken in very little, as in the first minute of a world,
/// nobody knows yet: a grazer that has met no prey is no sugar drinker.
pub fn shares(sums: [u32; 8], cells: u32) -> Diet {
    const ENOUGH: u32 = 60;
    let all: u32 = sums.iter().sum();
    if all < ENOUGH * cells {
        return [0.0; 8];
    }
    sums.map(|v| v as f32 / all as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::{founders, Start};

    #[test]
    fn food_makes_the_group() {
        let g = founders(3, Start::Full)[7].genes;
        let of = |diet: Diet| Group::of(&diet, &Genes { taste: 0.15, ..g });
        assert_eq!(of([0.0; 8]), Group::Grazer, "a guess from the genes");
        assert_eq!(of([0.0, 0.0, 0.1, 0.1, 0.8, 0.0, 0.0, 0.0]), Group::Grazer);
        assert_eq!(of([0.0, 0.0, 0.0, 0.1, 0.0, 0.8, 0.1, 0.0]), Group::Hunter);
        assert_eq!(of([0.0, 0.0, 0.0, 0.0, 0.1, 0.3, 0.6, 0.0]), Group::TopHunter);
        assert_eq!(of([0.0, 0.0, 0.0, 0.0, 0.5, 0.5, 0.0, 0.0]), Group::Omnivore);
        assert_eq!(of([0.5, 0.0, 0.0, 0.0, 0.1, 0.4, 0.0, 0.0]), Group::GreenHunter);
        assert_eq!(of([0.0, 0.0, 0.0, 0.0, 0.3, 0.3, 0.0, 0.4]), Group::Cannibal);
        assert_eq!(of([0.1, 0.3, 0.3, 0.3, 0.0, 0.0, 0.0, 0.0]), Group::MixedFeeder);
        assert_eq!(remembered([0xff, 0]), [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(remembered([9 << 16, 0]), [0.0; 8], "too little to tell");
    }
}
