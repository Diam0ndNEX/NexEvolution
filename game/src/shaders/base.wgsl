// What all parts of a step share: the memory of a world, and what is known about a place in it. How the water is read,
// `wet`, differs: see life.wgsl, water.wgsl and decide.wgsl.
@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var<storage, read_write> cells: array<Cell>;
@group(0) @binding(2) var<storage, read_write> push: array<vec4f>;      // three per cell: push xy, touch, eater slot + 1; then dents; then where prey, enemies, flashes and touch are
@group(0) @binding(3) var<storage, read_write> counts: array<atomic<u32>>;
@group(0) @binding(4) var<storage, read_write> starts: array<u32>;
@group(0) @binding(5) var<storage, read_write> sorted: array<vec4u>;    // what neighbours need to know of a cell, see `scatter`
@group(0) @binding(6) var<storage, read_write> signals: array<f32>;     // 80 per cell
@group(0) @binding(7) var<storage, read_write> links: array<vec2u>;     // 128 per cell: from|to|strength, learned
@group(0) @binding(9) var<storage, read_write> meals: array<atomic<i32>>; // eight per slot: carbon, nitrogen, phosphorus and sorts of what it swallowed | parasites that ask for food, the slot + 1 of one of them, the species it caught + 1, scratch
@group(0) @binding(10) var<storage, read_write> free: array<atomic<i32>>; // [0] how many, then empty slots
@group(0) @binding(11) var<storage, read_write> stats: array<atomic<u32>>;
@group(0) @binding(12) var<storage, read_write> species: array<Species>;
@group(0) @binding(13) var<storage, read_write> founder_links: array<vec2u>;
@group(0) @binding(14) var<storage, read_write> ground: array<u32>;

// Signals 0 to 15 are senses, 16 to 31 are worked out by the network, 32 to 55 are more senses, and 56 to 63 are
// worked out by the network too. 45 to 47 are no senses: the first two keep what learning compares with, and the last
// is a mark that children inherit, with which `brain_test` in tests.rs follows two families. 64 to 75 are senses again,
// and 76 to 79 are free.
const SIGNALS = 80u;
// What the network can do besides swim (28), turn (29) and eat (30). At 0 the body follows its reflexes.
const FIRE = 20u; const STRETCH = 21u; const SMELL = 22u; const FLASH = 23u; const DIVE = 24u;
const GRIP = 25u; const GROW = 26u; const REST = 27u; const SPLIT_NOW = 31u;
const LINKS = 128u;
const HAD_ENERGY = 45u; const HAD_DANGER = 46u;
// Counts: 0 to 10 matter, 11 to 14 kinds, and from S_BORN on what lasts for the whole life of a world.
const S_KINDS = 11u; const S_WEIGHT = 16u; // how many, and how many parts their bodies have
const S_BORN = 528u; const S_STARVED = 529u; const S_EATEN = 530u; const S_OLD = 531u; const S_JOINED = 532u; const S_MATED = 533u;
// Cells that no longer fit their species: how many, then the slot of the old species and the genes.
const S_STRAYS = 536u; const STRAYS = 6u; const S_STRAY_GENES = 15400u;
const SPLIT = 0.35;
const S_AIR = 534u;               // carbon dioxide and oxygen in the air
// Notes for the watching tools, see notes.rs. Behind the counts lie the seeds of the cells that the player
// watches, then the notes themselves:
// meals of anyone, and everything that happens to watched cells.
const S_MEALS = 1024u; const S_OWN = 1025u; 
const FATES = 16u; const S_NOTES = 9232u; const NOTES = 512u; const S_OWN_NOTES = 13328u; const OWN_NOTES = 256u;
// The seeds of the watched cells. After those of the player come the pet and its children, which the card enters itself.
const S_WATCHED = 15376u; const PET = 8u; const WATCHED = 16u;
// How easily viruses find a cell: large ones more easily, and all of them more easily where many live close together.
const SPREAD = 0.05;
// Behind everything else, a row for every species: how many cells, how many of them in cysts, how its cells died and how
// many were born, then the first species that came from it and the next one with the same parent, each as its number + 1.
const S_ROWS = 22433u; const ROW = 20u; const FIRST_CHILD = 18u; const NEXT_CHILD = 19u;
fn row_of(kind: u32) -> u32 { return S_ROWS + kind * ROW; }
fn fate_of(kind: u32, what: u32) -> u32 { return row_of(kind) + 2u + what; }
// Where the genes of a species are. The first ones lie before the genes of the cells, all others behind them.
fn entry_of(kind: u32) -> u32 { return select(kind, P.capacity + kind, kind >= TABLE); }
const S_SEA = 17408u;              // what the sea and the air hold
const S_DUG = 17424u; const DUG = 63u; // the latest patches of chalk that cells have dug into, see `bore`
// What genes did for those who had them, by the four kinds of life and by how a life ended: divided, eaten, starved, old,
// virus, poison, body, other. First how many, then the sum of every gene, then for each kind the sum of all squares.
const S_PICK = 17490u; const ENDS = 8u; const S_PICK_SUM = 17522u; const GENES = 136u; const S_PICK_SQUARE = 21874u;
// For each kind how many divided, the sum of their ages, and of the energy spent for each part of the body.
const S_GREW = 22418u;
const S_SILICA = 22430u; const S_LODGERS = 22431u; // silica in the world and parasites inside cells, at each count
const S_TRADED = 17488u;           // how often partners gave each other something
const S_BRIDGED = 17489u;          // how many gene bridges brought something over
const EATEN = 0u; const STARVED = 1u; const OLD_AGE = 2u; const POISONED = 3u; const BURST = 4u; const REMOVED = 5u; const CROWDED = 6u; const SUNBURN = 7u; const ACID = 11u; const WEATHER = 8u; const BROKEN = 9u; const VENOMOUS = 10u;
const BORN = 12u; const FED = 13u; const JOINED = 14u; const LYSED = 15u; const CHILD = 16u;

fn flashes(both: f32) -> bool { return both > 0.45; }
fn fires(both: f32) -> bool { return both > 0.75 || (both > 0.15 && both < 0.45); }

var<private> dice: u32;
fn roll() -> f32 { dice = pcg(dice); return f32(dice >> 8u) / 16777216.0; }
// Turns a rate into whole atoms, right on average.
fn whole(x: f32) -> i32 { return i32(floor(max(x, 0.0) + roll())); }

fn body(c: ptr<function, Cell>) -> i32 {
  var b = 0;
  for (var k = 0u; k < PARTS; k++) { b += (*c).org[k]; }
  return b;
}
// A glass wall is only as good as the silica that the cell could find for it.
fn glazed(c: ptr<function, Cell>, walls: vec4f) -> f32 {
  let need = 0.5 * wall_kinds(walls).w * f32((*c).org[WALL]);
  return 0.2 + 0.8 * clamp(f32((*c).glass) / max(need, 1.0), 0.0, 1.5);
}
fn radius_of(b: i32) -> f32 { return clamp(0.045 * sqrt(f32(max(b, 1))), 0.25, 1.59); }

// How many times deeper than a small sea this one is, and how deep a place lies: 1 is the seabed of a small sea. Light,
// wind and waves reach as deep in every sea.
fn sea_side() -> f32 { return bitcast<f32>(P.deep.y); }
fn depth_of(y: f32) -> f32 { return y / P.world.y * sea_side(); }
// How warm the water of a patch wants to be: warm at the top and icy in the deep, tropical on one side of the world and
// polar on the other, and hot where the ground is. Seasons and weather reach the surface most, and the poles more than
// the tropics. 1 is 20 degrees, and each 0.05 is one more.
fn climate_at(g: u32, p: vec2f) -> f32 {
  let deep = depth_of(p.y);
  let top = exp(-3.5 * deep);
  let pole = cos(6.2831853 * (p.x - P.climes.x) / P.world.x);
  let place = warmth_of(g) - P.climes.y * pole * top - P.climes.z * (1.0 - top) + 0.9 * vent_of(g);
  let felt = P.climes.w * (P.season * P.green - 1.0) * (0.12 + top * (1.0 + 0.6 * pole));
  var more = 0.0;
  for (var i = 0u; i < ZONES; i++) { if (P.brews[i].x != 0.0) { let off = zone_off(p, i); more += P.brews[i].x * exp(-dot(off, off)); } }
  // Where a meteor just fell, the water boils.
  if (P.fall.y > 0.0) { let off = around(p.x, P.fall.x) / P.fall.z; more += 6.0 * P.fall.y * exp(-off * off - 6.0 * deep); }
  return clamp(place + felt + more, 0.02, 3.9);
}
// How far a place lies to the right of another one, the short way around the world.
fn around(x: f32, from_: f32) -> f32 { return x - from_ - P.world.x * round((x - from_) / P.world.x); }
fn zone_off(p: vec2f, i: u32) -> vec2f { return vec2f(around(p.x, P.zones[i].x), p.y - P.zones[i].y) / max(P.zones[i].z, 1.0); }
// How the water runs around the middle of such places, as the same hills as `hill` in water.wgsl.
fn whirls(p: vec2f) -> vec2f {
  var v = vec2f(0.0);
  for (var i = 0u; i < ZONES; i++) { if (P.zones[i].w != 0.0) { let off = zone_off(p, i); v += 2.0 * P.zones[i].w * exp(-dot(off, off)) * vec2f(off.y, -off.x); } }
  return v;
}
fn patches() -> u32 { return P.water_w * P.water_h; }
fn patch_of(p: vec2f) -> u32 {
  // The left and right edges of the sea are joined.
  let q = p / P.world;
  let f = vec2f(min(fract(q.x), 0.99999), clamp(q.y, 0.0, 0.99999)) * vec2f(f32(P.water_w), f32(P.water_h));
  return u32(f.y) * P.water_w + u32(f.x);
}
// Each number of the water has two places, so that it can flow from one side to the other. The dark water far below mostly
// sleeps, so it has a side of its own: bit 0 is that of the upper water, and bit 1 that of the deep.
fn side_at(y: u32) -> u32 { return (P.water_side >> u32(y >= P.deep.x)) & 1u; }
fn start_of(patch_id: u32) -> u32 { return (side_at(patch_id / P.water_w) * patches() + patch_id) * CHANNELS; }
// Where a cell at this place takes from the water and gives to it. Rock has round corners, so someone at its edge may stand
// in a patch that counts as rock: then it is the nearest one with water.
fn spot(p: vec2f) -> u32 {
  let q = patch_of(p);
  if (!closed(ground[q])) { return start_of(q); }
  let f = fract(p * 0.5) - 0.5;
  let side = vec2f(select(-2.0, 2.0, f.x > 0.0), select(-2.0, 2.0, f.y > 0.0));
  let first = select(vec2f(0.0, side.y), vec2f(side.x, 0.0), abs(f.x) > abs(f.y));
  let a = patch_of(p + first);
  if (!closed(ground[a])) { return start_of(a); }
  let b = patch_of(p + side - first);
  if (!closed(ground[b])) { return start_of(b); }
  let c = patch_of(p + side);
  return start_of(select(c, q, closed(ground[c])));
}
// Rock with rounded corners: the same shape that is drawn.
const PORE = 0.5;                  // the radius of the biggest cells that fit into the pores of crumbly rock
var<private> slim: bool = false;   // whether this cell does
fn rock_at(x: i32, y: i32) -> f32 {
  let w = i32(P.water_w);
  let g = ground[u32(clamp(y, 0, i32(P.water_h) - 1) * w + (x + w) % w)];
  return select(rock_of(g), 0.0, slim && crumbly(g));
}
fn solid(p: vec2f) -> bool {
  let f = p * 0.5 - 0.5;
  let i = vec2i(floor(f));
  let t = fract(f);
  return mix(mix(rock_at(i.x, i.y), rock_at(i.x + 1, i.y), t.x), mix(rock_at(i.x, i.y + 1), rock_at(i.x + 1, i.y + 1), t.x), t.y) > 0.5;
}
// How strongly the light burns a cell there. A wall keeps most of it out, and so does any other cover.
fn burns(p: vec2f, wall: f32, cover: f32) -> f32 {
  // Rust in the water is red and swallows it, and so does the ozone that oxygen makes high up in the air.
  return ultraviolet(depth_of(p.y), P.day) * under_weeds(p) * P.uv / (1.0 + look(spot(p), RUST) / 12.0) * shade_of(ground[patch_of(p)]) * (1.0 - 0.8 * clamp(wall * 12.0 + cover, 0.0, 1.0));
}
// How much the acid of carbon dioxide harms here: above 1 it kills. Chalk in the water takes some of the acid away.
fn sourness(at: u32) -> f32 { return clamp((look(at, CO2) - 0.5 * min(look(at, CHALK), 400.0)) / 350.0 - 1.8, 0.0, 2.0); }
fn air() -> u32 { return air_start(patches()); }
const AIR_METHANE = 3u;
fn sun(p: vec2f) -> f32 { return light_at(p, P.world, P.time) * shade_of(ground[patch_of(p)]) * under_weeds(p) + 0.0001; }
// What light a floating meadow lets through.
fn under_weeds(p: vec2f) -> f32 {
  var open = 1.0;
  for (var i = 0u; i < ZONES; i++) { if (P.brews[i].z < 0.0) { let off = around(p.x, P.zones[i].x) / max(P.zones[i].z, 1.0); open -= 0.8 * min(-P.brews[i].z, 1.0) * exp(-off * off * off * off); } }
  return max(open, 0.15);
}
fn look(at: u32, what: u32) -> f32 { return f32(max(wet(at + what), 0)); }
// How well a mouth with this taste takes plants (x) and animals (y). Who eats both is only about half as good at each.
fn diet(taste: f32) -> vec2f { let meat = smoothstep(0.35, 0.65, taste); return vec2f(1.0 - meat, meat); }
fn prey_at(at: u32, likes: vec2f) -> f32 { return look(at, SCENT_PLANT) * likes.x + look(at, SCENT_GRAZER) * likes.y; }
// How much the water there smells like a cell with this odor: 1 for its own kind only, below 0 for strangers only.
fn familiar(at: u32, odor: f32) -> f32 {
  let all = look(at, SCENT_PLANT) + look(at, SCENT_GRAZER) + look(at, SCENT_HUNTER);
  return clamp(1.0 - 4.0 * abs(look(at, ODOR) / max(all, 1.0) - odor), -1.0, 1.0) * all / (all + 20.0);
}
// Viruses are too small to count as matter.
fn viruses_at(at: u32) -> vec2f { let v = bitcast<u32>(wet(at + VIRUS)); let n = f32(v & 0xffffu); return vec2f(n, f32(v >> 16u) / max(n, 1.0)); }

// ---- how the water moves ----
// Slow swirls carry everything along, up to the light and down again. Whole waves fit around the world.
// The numbers say how fast two layers of swirls turn, across and down.
fn swirls() -> vec4f {
  let lap = 6.2831853 / P.world.x;
  return vec4f(lap * max(round(0.045 / lap), 1.0), 0.045, lap * max(round(0.0167 / lap), 1.0), 0.0184);
}
// Storms stir the upper water. Tides move all of it to and fro in two large rings.
fn stirred(y: f32) -> f32 { return 0.9 * (1.0 + 5.0 * P.storm * exp(-7.0 * depth_of(y))); }
fn tides() -> vec2f { return vec2f(12.5663706 / P.world.x, 3.1415927 / P.world.y); }
// The swirls as hills and valleys: water runs along lines of equal height, so as much flows into any place as
// flows out. The hills end at rock and at the seabed. The second half of `ground` says how near those are.
// A landslide: how far a place is from it, compared with its size.
fn from_slide(p: vec2f) -> vec2f { return vec2f(p.x - P.slide.x - P.world.x * round((p.x - P.slide.x) / P.world.x), p.y - P.slide.y) / P.slide.w; }
// What water can't get through.
fn closed(g: u32) -> bool { return rock_of(g) > 0.0 && !crumbly(g); }

// ---- links ----
// The second part of `links` holds a short copy of every link, two in a pair: where it starts and ends,
// and how strong it is with all it has learned. Deciding reads only these, which is half as much.
fn short(q: vec2u, learned: f32) -> u32 {
  let strength = f32(bitcast<i32>(q.x) >> 16u) * (2.0 / 32767.0) + learned * 0.3;
  return (q.x & 0x3f7fu) | (pack2x16snorm(vec2f(0.0, strength / 2.4)) & 0xffff0000u);
}
fn shorten(i: u32) {
  for (var n = 0u; n < LINKS; n += 2u) {
    let a = links[i * LINKS + n]; let b = links[i * LINKS + n + 1u];
    links[(P.capacity * 2u + i) * (LINKS / 2u) + n / 2u] = vec2u(short(a, unpack2x16snorm(a.y).x), short(b, unpack2x16snorm(b.y).x));
  }
}
