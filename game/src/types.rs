//! What kind of cell it is, as biologists sort them. Nothing in the world follows from a type: it only names what the
//! parts of a cell add up to.
use crate::{lang::tr, species::Genes, tree::Tree};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Type {
    Bacterium,
    Cyanobacterium,
    Archaeon,
    EarlyComplex,
    PlantCell,
    GreenFlagellate,
    Diatom,
    GreenEater,
    Fungus,
    AnimalLike,
    Unusual,
}
impl Type {
    pub const ALL: [Type; 11] = {
        use Type::*;
        [Bacterium, Cyanobacterium, Archaeon, EarlyComplex, PlantCell, GreenFlagellate, Diatom, GreenEater, Fungus, AnimalLike, Unusual]
    };
    pub fn name(self) -> &'static str {
        match self {
            Type::Bacterium => "Bacterium",
            Type::Cyanobacterium => "Cyanobacterium",
            Type::Archaeon => "Archaeon",
            Type::EarlyComplex => "Early complex cell",
            Type::PlantCell => "Plant cell",
            Type::GreenFlagellate => "Green cell without a wall",
            Type::Diatom => "Diatom",
            Type::GreenEater => "Green eater",
            Type::Fungus => "Fungus-like cell",
            Type::AnimalLike => "Animal-like cell",
            Type::Unusual => "Unusual cell",
        }
    }
    pub fn of(g: &Genes) -> Self {
        let has = |part: usize| g.want[part] > 0.0;
        let green = g.want[9] > 0.005;
        let walled = g.want[1] > 0.02;
        let [_, _, chitin, glass] = g.wall_kinds();
        if !complex(g) {
            match () {
                _ if has(8) || has(9) => Type::Unusual,
                _ if g.ether > 0.5 => Type::Archaeon,
                _ if g.skin_light > 0.05 => Type::Cyanobacterium,
                _ => Type::Bacterium,
            }
        } else if green {
            match () {
                _ if eats(g) => Type::GreenEater,
                _ if walled && glass > 0.5 => Type::Diatom,
                _ if walled => Type::PlantCell,
                _ => Type::GreenFlagellate,
            }
        } else if !has(8) {
            Type::EarlyComplex
        } else if walled && chitin > 0.5 || g.outside > 0.3 && !eats(g) {
            Type::Fungus
        } else if eats(g) && !walled {
            Type::AnimalLike
        } else {
            Type::Unusual
        }
    }
    /// Why a cell with these genes is of its type, in sentences.
    pub fn why(g: &Genes) -> Vec<&'static str> {
        let mut all = vec![tr(if complex(g) { "Its DNA lies in a nucleus, so it is a complex cell (eukaryote)." } else { "Its DNA floats freely, without a nucleus, so it is a simple cell (prokaryote)." })];
        all.extend(match Self::of(g) {
            Type::Bacterium => vec![tr("Its skin is made of ordinary lipids, unlike that of archaea.")],
            Type::Cyanobacterium => vec![tr("It catches light with its own skin. Such cells were the first to fill the air with oxygen.")],
            Type::Archaeon => vec![tr("Its skin is made of the tough lipids that only archaea have. They hold in great heat, salt and acid.")],
            Type::EarlyComplex => vec![tr("No guest has moved in yet that became mitochondria or chloroplasts.")],
            Type::PlantCell => vec![tr("It has chloroplasts, which were once a guest, and a firm wall, as plants and many algae do.")],
            Type::GreenFlagellate => vec![tr("It has chloroplasts but no wall, as Euglena does.")],
            Type::Diatom => vec![tr("It has chloroplasts and lives in a house of glass.")],
            Type::GreenEater => vec![tr("It has chloroplasts and can swallow others as well. Biologists call this mixotroph.")],
            Type::Fungus => {
                let mut v = Vec::new();
                if g.want[1] > 0.02 && g.wall_kinds()[2] > 0.5 {
                    v.push(tr("Its wall is of chitin, the stuff of mushrooms and beetles."));
                }
                if g.outside > 0.3 {
                    v.push(tr("It digests its food outside its body and drinks what comes loose."));
                }
                v
            }
            Type::AnimalLike => vec![tr("It has no wall and swallows its food, as the ancestors of all animals did.")],
            Type::Unusual if !complex(g) => vec![tr("Yet it carries guests that otherwise live only in complex cells.")],
            Type::Unusual => vec![tr("Its other parts fit no known kind of cell.")],
        });
        if complex(g) && g.want[8] > 0.0 {
            all.push(tr("Its mitochondria come from a bacterium that once moved in."));
            if g.guest[2] > 0.5 {
                all.push(tr("Only tiny leftovers of them remain, the mitosomes, as in some parasites."));
            } else if g.guest[0] > 0.5 {
                all.push(tr("Most of them have turned into hydrogenosomes, which work without oxygen."));
            }
        }
        if g.want[9] > 0.0 && g.guest[1] > 0.5 {
            all.push(tr("Its chloroplasts are chromatophores, from a green bacterium that moved in much later. The amoeba Paulinella has them, too."));
        }
        if complex(g) && g.nitro > 0.05 {
            all.push(tr("Its nitroplasts were once bacteria that live from the nitrogen of the air."));
        }
        all
    }
}
/// Whether the DNA lies in a nucleus: eukaryotic, not prokaryotic.
pub fn complex(g: &Genes) -> bool {
    g.want[2] > 0.0
}
/// Whether it can swallow others, also if it mostly makes its own food. The same limits as in `Genes::tidy`.
fn eats(g: &Genes) -> bool {
    g.want[12] > 0.015 && g.want[10] > 0.015
}
/// The first species with a nucleus among the ancestors of this one and itself, unless its family always had one.
pub fn became_complex(tree: &Tree, line: usize) -> Option<usize> {
    let mut n = line;
    if !complex(&tree.lines[n].genes) {
        return None;
    }
    while let Some(p) = tree.real_parent(n) {
        if !complex(&tree.lines[p].genes) {
            return Some(n);
        }
        n = p;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        species::{founders, Start},
        tree::{Line, NONE},
    };

    #[test]
    fn parts_make_the_type() {
        let of = |start| founders(3, start).iter().map(|f| Type::of(&f.genes)).collect::<Vec<_>>();
        let full = of(Start::Full);
        for t in [Type::PlantCell, Type::Diatom, Type::AnimalLike, Type::Fungus, Type::Bacterium, Type::Archaeon] {
            assert!(full.contains(&t), "{t:?} in {full:?}");
        }
        assert!(!full.contains(&Type::Unusual), "{full:?}");
        assert!(of(Start::Early).iter().all(|t| [Type::Bacterium, Type::Cyanobacterium, Type::Archaeon].contains(t)));
        let mut g = founders(3, Start::Early)[0].genes;
        g.want[2] = 0.05;
        assert_eq!(Type::of(&g), Type::EarlyComplex);
        assert!(Type::why(&g).len() == 2);
    }
    #[test]
    fn families_become_complex_once() {
        let old = founders(3, Start::Early)[0].genes;
        let mut new = old;
        new.want[2] = 0.05;
        let line = |g, parent| {
            let mut l = Line::new("Vela", g, parent, 0, 0.0);
            l.peak = 1000;
            l
        };
        let tree = Tree::new(vec![line(old, NONE), line(new, 0), line(new, 1), line(new, NONE)], vec![]);
        assert_eq!([0, 1, 2, 3].map(|n| became_complex(&tree, n)), [None, Some(1), Some(1), None]);
    }
}
