//! Parts that come in several versions, as in real cells.
use crate::species::Genes;

/// One version of an organelle, and how much of it a cell has, from 0 to 1.
pub struct Version {
    /// Its number in `ORGANELLES`.
    pub part: usize,
    pub name: &'static str,
    pub about: &'static str,
    pub of: fn(&Genes) -> f32,
}
/// How much of each kind the wall holds, if there is one.
fn wall(g: &Genes, kind: usize) -> f32 {
    if g.want[1] > 0.0 { g.wall_kinds()[kind] } else { 0.0 }
}
pub const VERSIONS: [Version; 10] = [
    Version { part: 0, name: "Soft skin", about: "Stays supple in the cold, but melts sooner in the heat and lets more salt through", of: |g| g.skin[0] },
    Version { part: 0, name: "Stiff skin", about: "Holds together in the heat and is harder to grip, but takes up less", of: |g| g.skin[1] },
    Version { part: 0, name: "Double skin", about: "A second membrane keeps poison out. It costs energy, and less food gets through", of: |g| g.skin[2] },
    Version { part: 0, name: "Slimy coat", about: "Slips out of every grip, but brakes the cell and costs energy", of: |g| g.skin[3] },
    Version { part: 0, name: "Archaeal skin", about: "Lipids of another kind, which hold in great heat, salt and acid", of: |g| g.ether },
    Version { part: 1, name: "Cellulose", about: "Tough fibers, as in plants. Only few enzymes cut them", of: |g| wall(g, 0) },
    Version { part: 1, name: "Bacterial mesh", about: "A thin net of sugar and protein, light and cheap", of: |g| wall(g, 1) },
    Version { part: 1, name: "Chitin", about: "Tough but flexible, as in mushrooms and beetles", of: |g| wall(g, 2) },
    Version { part: 1, name: "Glass", about: "The hardest wall, as in diatoms. It is heavy, so the cell sinks", of: |g| wall(g, 3) },
    Version { part: 9, name: "Nitroplasts", about: "Turn nitrogen from the air into ammonium, which is food for building proteins. That costs much energy", of: |g| g.nitro },
];
