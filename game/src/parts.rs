//! Parts that come in several versions, as in real cells.
use crate::species::Genes;

/// One version of an organelle, and how much of it a cell has, from 0 to 1.
pub struct Version {
    /// Its number in `ORGANELLES`, or `WHOLE` if it belongs to the cell as a whole.
    pub part: usize,
    pub name: &'static str,
    pub about: &'static str,
    pub of: fn(&Genes) -> f32,
}
pub const WHOLE: usize = usize::MAX;
/// Where the ones begin that lie in `Genes::kinds`, in the same order.
pub const COPIES: usize = 10;
/// Where those begin that came from guests, and behind them what has to do with sickness and sex.
pub const GUESTS: usize = 39;
/// How much of each kind the wall holds, if there is one.
fn wall(g: &Genes, kind: usize) -> f32 {
    if g.want[1] > 0.0 { g.wall_kinds()[kind] } else { 0.0 }
}
pub const VERSIONS: [Version; 52] = [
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
    Version { part: 20, name: "Whip tail", about: "Beats like a whip instead of turning like a screw. Good for large cells, bad for small ones", of: |g| g.kinds[0] },
    Version { part: 20, name: "Wavy skin", about: "The tail bends the whole skin in waves. Slower, but it steers well", of: |g| g.kinds[1] },
    Version { part: 21, name: "Hairs in rows", about: "Cilia beat in rows, like oars. Faster, but hungry", of: |g| g.kinds[2] },
    Version { part: 21, name: "Hair legs", about: "Cilia fused into little legs. They walk on rock and on others, and swim worse", of: |g| g.kinds[3] },
    Version { part: 22, name: "Cup eye", about: "The eye lies in a cup, so it tells much better where light comes from", of: |g| g.kinds[4] },
    Version { part: 19, name: "Armor plates", about: "Plates under the skin. Hard to swallow, but too stiff to crawl well", of: |g| g.kinds[5] },
    Version { part: 2, name: "Large second nucleus", about: "A small nucleus keeps the genes, a large one works. Large cells grow faster, but copying the DNA takes longer", of: |g| g.kinds[6] },
    Version { part: 2, name: "Many nuclei", about: "For giant cells: faster growth and spare copies of every gene, but much more DNA to copy", of: |g| g.kinds[7] },
    Version { part: 8, name: "Thrifty mitochondria", about: "Slower, but they get more out of every bite and make less peroxide", of: |g| g.kinds[8] },
    Version { part: 14, name: "Many small pumps", about: "Many bubbles instead of one. They get rid of more water, for more energy", of: |g| g.kinds[9] },
    Version { part: 13, name: "Oil stores", about: "Keeps more fat, which gives more energy in bad times", of: |g| g.kinds[10] },
    Version { part: 13, name: "Nitrogen stores", about: "Hoards ammonium for times when there is none", of: |g| g.kinds[11] },
    Version { part: WHOLE, name: "Breathes nitrate", about: "Breathes without oxygen wherever there is nitrogen in the water, which then goes into the air", of: |g| g.kinds[12] },
    Version { part: WHOLE, name: "Breathes sulfate", about: "Breathes without oxygen and leaves sulfide behind. Works anywhere, but gives less", of: |g| g.kinds[13] },
    Version { part: WHOLE, name: "Makes alcohol", about: "Ferments faster, and stands what others leave behind", of: |g| g.kinds[14] },
    Version { part: WHOLE, name: "Makes gas", about: "Fermenting gives more energy, but only while others take the leftovers away", of: |g| g.kinds[15] },
    Version { part: WHOLE, name: "Thorough feeding", about: "Finds food even in poor water, but is slow in rich water", of: |g| g.kinds[16] },
    Version { part: WHOLE, name: "Exact sugar maker", about: "Catches carbon dioxide even where it is rare, but works more slowly", of: |g| g.kinds[17] },
    Version { part: 10, name: "Protein enzymes", about: "Digest flesh faster and plants more slowly", of: |g| g.kinds[18] },
    Version { part: 10, name: "Fat enzymes", about: "Get more fat and energy out of food", of: |g| g.kinds[19] },
    Version { part: WHOLE, name: "Tough spore", about: "Its cyst is a spore that outlasts heat, cold, acid and hunger", of: |g| g.kinds[20] },
    Version { part: 16, name: "Careful division", about: "Divides slowly and makes fewer copying mistakes", of: |g| g.kinds[21] },
    Version { part: 16, name: "Hasty division", about: "Divides fast and makes more copying mistakes", of: |g| g.kinds[22] },
    Version { part: WHOLE, name: "Small brain", about: "Uses fewer links, which saves energy. A big brain can do more", of: |g| g.kinds[23] },
    Version { part: WHOLE, name: "Clock for day and night", about: "Its inner clock follows the day and runs a little ahead, so it is ready before the light changes", of: |g| g.kinds[24] },
    Version { part: WHOLE, name: "Learns from fear", about: "What it did just before it got hurt, it does less", of: |g| g.kinds[25] },
    Version { part: WHOLE, name: "Glides on slime", about: "Slides over rock and other cells, even with a wall", of: |g| g.kinds[26] },
    Version { part: 18, name: "Inching", about: "Long cells crawl like an inchworm, which is faster", of: |g| g.kinds[27] },
    Version { part: WHOLE, name: "Lives on leftovers", about: "Feeds on the acids and alcohol that fermenting cells leave behind. It needs oxygen for that", of: |g| g.leftover },
    Version { part: 8, name: "Hydrogenosomes", about: "Mitochondria that changed. They get energy out of food without oxygen, which even poisons them", of: |g| g.guest[0] },
    Version { part: 9, name: "Chromatophores", about: "A second kind of chloroplast, from another guest. They make more of dim light and less of bright light", of: |g| g.guest[1] },
    Version { part: 8, name: "Mitosomes", about: "Tiny leftovers of mitochondria. They give no energy, but take up almost no room", of: |g| g.guest[2] },
    Version { part: WHOLE, name: "Cutting enzymes", about: "Cut the DNA of viruses to pieces before it does harm. Some cells keep a piece and remember that virus", of: |g| g.ill[1] },
    Version { part: WHOLE, name: "Jumping genes", about: "Pieces of DNA that copy themselves. They cause more changes, and now and then one breaks free as a new virus", of: |g| g.ill[3] },
    Version { part: WHOLE, name: "Mixing genes", about: "When life gets hard, it mixes its genes with those of a relative before it divides. That is how sex began", of: |g| g.bond[0] },
    Version { part: WHOLE, name: "Eats methane", about: "Lives from the gas that rises out of foul water and the seabed. It needs oxygen for that", of: |g| g.bond[1] },
    Version { part: WHOLE, name: "Lives from ammonium", about: "Turns ammonium into nitrate and makes sugar with the energy, even in the dark. It needs oxygen for that", of: |g| g.bond[2] },
    Version { part: WHOLE, name: "Lives from iron", about: "Turns dissolved iron into rust and makes sugar with the energy, even in the dark. It needs oxygen for that", of: |g| g.bond[3] },
    Version { part: WHOLE, name: "Makes methane", about: "Turns acids into methane where there is no oxygen, which poisons it. The gas keeps the world warm", of: |g| g.guest[3] },
    Version { part: WHOLE, name: "Docks to partners", about: "Holds on to cells of other species that dock, too, and spares those that give something. What it gives goes straight to them", of: |g| g.pact[0] },
    Version { part: WHOLE, name: "Shares", about: "Gives its partner what it has plenty of, such as sugar from light or ammonium from food", of: |g| g.pact[1] },
    Version { part: WHOLE, name: "Remembers cheaters", about: "Gives less to partners that take without giving", of: |g| g.pact[2] },
];
