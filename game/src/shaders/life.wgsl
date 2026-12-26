@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var<storage, read_write> cells: array<Cell>;
@group(0) @binding(2) var<storage, read_write> push: array<vec4f>;      // three per cell: push xy, touch, eater slot + 1; then dents; then where prey, enemies, flashes and touch are
@group(0) @binding(3) var<storage, read_write> counts: array<atomic<u32>>;
@group(0) @binding(4) var<storage, read_write> starts: array<u32>;
@group(0) @binding(5) var<storage, read_write> sorted: array<vec4u>;    // what neighbours need to know of a cell, see `scatter`
@group(0) @binding(6) var<storage, read_write> signals: array<f32>;     // 80 per cell
@group(0) @binding(7) var<storage, read_write> links: array<vec2u>;     // 128 per cell: from|to|strength, learned
@group(0) @binding(8) var<storage, read_write> water: array<atomic<i32>>;
@group(0) @binding(9) var<storage, read_write> meals: array<atomic<i32>>; // eight per slot: carbon, nitrogen, phosphorus and sorts of what it swallowed | parasites that ask for food, the slot + 1 of one of them, 0, scratch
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
// Counts: 0 to 10 matter, 11 to 14 kinds, then every species, then what lasts for the whole life of a world.
const S_KINDS = 11u; const S_SPECIES = 16u;
const S_BORN = 528u; const S_STARVED = 529u; const S_EATEN = 530u; const S_OLD = 531u; const S_JOINED = 532u; const S_MATED = 533u;
// Cells that no longer fit their species: how many, then the slot of the old species and the genes.
const S_STRAYS = 536u; const STRAYS = 6u; const S_STRAY_GENES = 15400u;
const SPLIT = 0.35;
const S_AIR = 534u;               // carbon dioxide and oxygen in the air
// Notes for the watching tools, see notes.rs. Behind the counts lie the seeds of the cells that the player
// watches, then for every species how its cells died and how many were born, then the notes themselves:
// meals of anyone, and everything that happens to watched cells.
const S_MEALS = 1024u; const S_OWN = 1025u; const S_FATES = 1040u;
const FATES = 16u; const S_NOTES = 9232u; const NOTES = 512u; const S_OWN_NOTES = 13328u; const OWN_NOTES = 256u;
// The seeds of the watched cells. After those of the player come the pet and its children, which the card enters itself.
const S_WATCHED = 15376u; const PET = 8u; const WATCHED = 16u;
// How easily viruses find a cell: large ones more easily, and all of them more easily where many live close together.
const SPREAD = 0.04;
// Behind the genes of new species: how many cells of each species rest in cysts.
const S_CYSTS = 16896u;
const S_SEA = 17408u;              // what the sea and the air hold, right behind the cysts
const S_DUG = 17424u; const DUG = 63u; // the latest patches of chalk that cells have dug into, see `bore`
// What genes did for those who had them, by the four kinds of life and by how a life ended: divided, eaten, starved, old,
// virus, poison, body, other. First how many, then the sum of every gene, then for each kind the sum of all squares.
const S_PICK = 17490u; const ENDS = 8u; const S_PICK_SUM = 17522u; const GENES = 136u; const S_PICK_SQUARE = 21874u;
// For each kind how many divided, the sum of their ages, and of the energy spent for each part of the body.
const S_GREW = 22418u;
const S_SILICA = 22430u; const S_LODGERS = 22431u; // silica in the world and parasites inside cells, at each count
const S_TRADED = 17488u;           // how often partners gave each other something
const EATEN = 0u; const STARVED = 1u; const OLD_AGE = 2u; const POISONED = 3u; const BURST = 4u; const REMOVED = 5u; const CROWDED = 6u; const SUNBURN = 7u; const ACID = 11u; const WEATHER = 8u; const BROKEN = 9u; const VENOMOUS = 10u;
const BORN = 12u; const FED = 13u; const JOINED = 14u; const LYSED = 15u; const CHILD = 16u;

// What the network wants, kept in the cell itself: living and swimming need it in every step, and fetching it from
// the signals takes much longer. Two numbers of four bytes each: how to stretch, smell, dive, and flash or fire | grip,
// grow, rest and divide.
fn pack_acts(base: u32) -> vec2u {
  let a = vec4f(signals[base + STRETCH], signals[base + SMELL], signals[base + DIVE], 0.6 * f32(signals[base + FLASH] > 0.6) + 0.3 * f32(signals[base + FIRE] > 0.6));
  let b = vec4f(signals[base + GRIP], signals[base + GROW], signals[base + REST], signals[base + SPLIT_NOW]);
  return vec2u(pack4x8snorm(a), pack4x8snorm(b));
}
fn flashes(both: f32) -> bool { return both > 0.45; }
fn fires(both: f32) -> bool { return both > 0.75 || (both > 0.15 && both < 0.45); }

// All genes in a row, as `Genes` in species.rs has them.
fn in_a_row(g: ptr<function, Species>) -> array<f32, GENES> {
  var v: array<f32, GENES>;
  for (var k = 0u; k < 24u; k++) { v[k] = (*g).want[k / 4u][k % 4u]; }
  v[24] = (*g).size; v[25] = (*g).hue; v[26] = (*g).life; v[27] = bitcast<f32>((*g).kind);
  v[28] = (*g).skin_light; v[29] = (*g).skin_vent; v[30] = (*g).taste; v[31] = (*g).home;
  for (var k = 0u; k < 12u; k++) { v[32u + k] = (*g).switches[k / 4u][k % 4u]; }
  v[44] = (*g).warm; v[45] = (*g).helper; v[46] = (*g).repair; v[47] = (*g).glow;
  v[60] = (*g).rear; v[61] = (*g).spikes; v[62] = (*g).nitro; v[63] = (*g).cannibal;
  v[80] = (*g).ether; v[81] = (*g).outside; v[82] = (*g).leftover; v[83] = (*g).odor;
  for (var k = 0u; k < 28u; k++) { v[84u + k] = (*g).kinds[k / 4u][k % 4u]; }
  for (var k = 0u; k < 4u; k++) {
    v[48u + k] = (*g).arms[k]; v[52u + k] = (*g).form[k]; v[56u + k] = (*g).coat[k];
    v[64u + k] = (*g).eat[k]; v[68u + k] = (*g).walls[k]; v[72u + k] = (*g).cut[k]; v[76u + k] = (*g).skin[k];
    v[112u + k] = (*g).ill[k]; v[116u + k] = (*g).bond[k]; v[120u + k] = (*g).guest[k]; v[124u + k] = (*g).pact[k];
    v[128u + k] = (*g).sea[k]; v[132u + k] = (*g).lodge[k];
  }
  return v;
}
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
  return 0.2 + 0.8 * clamp(f32((*c).glass) / max(need, 1.0), 0.0, 1.0);
}
fn radius_of(b: i32) -> f32 { return clamp(0.045 * sqrt(f32(max(b, 1))), 0.25, 1.59); }

// How many times deeper than a small sea this one is, and how deep a place lies: 1 is the seabed of a small sea. Light,
// wind and waves reach as deep in every sea.
fn sea_side() -> f32 { return bitcast<f32>(P.deep.y); }
fn depth_of(y: f32) -> f32 { return y / P.world.y * sea_side(); }
fn patches() -> u32 { return P.water_w * P.water_h; }
fn patch_of(p: vec2f) -> u32 {
  // The left and right edges of the sea are joined.
  let q = p / P.world;
  let f = vec2f(min(fract(q.x), 0.99999), clamp(q.y, 0.0, 0.99999)) * vec2f(f32(P.water_w), f32(P.water_h));
  return u32(f.y) * P.water_w + u32(f.x);
}
fn spot(p: vec2f) -> u32 { return (P.water_side * patches() + patch_of(p)) * CHANNELS; }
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
  return ultraviolet(depth_of(p.y), P.day) * P.uv / (1.0 + look(spot(p), RUST) / 12.0) * shade_of(ground[patch_of(p)]) * (1.0 - 0.8 * clamp(wall * 12.0 + cover, 0.0, 1.0));
}
// How much the acid of carbon dioxide harms here: above 1 it kills. Chalk in the water takes some of the acid away.
fn sourness(at: u32) -> f32 { return clamp((look(at, CO2) - 0.5 * min(look(at, CHALK), 400.0)) / 350.0 - 1.8, 0.0, 2.0); }
// Where the air lies in the water buffer.
fn air() -> u32 { return 2u * patches() * CHANNELS; }
const AIR_METHANE = 3u;
fn sun(p: vec2f) -> f32 { return light_at(p, P.world, P.time) * shade_of(ground[patch_of(p)]) + 0.0001; }
fn look(at: u32, what: u32) -> f32 { return f32(max(atomicLoad(&water[at + what]), 0)); }
// How well a mouth with this taste takes plants (x) and animals (y). Who eats both is a little worse at each.
fn diet(taste: f32) -> vec2f { let meat = smoothstep(0.25, 0.75, taste); return vec2f(1.0 - meat * meat, meat * (2.0 - meat)); }
fn prey_at(at: u32, likes: vec2f) -> f32 { return look(at, SCENT_PLANT) * likes.x + look(at, SCENT_GRAZER) * likes.y; }
// How much the water there smells like a cell with this odor: 1 for its own kind only, below 0 for strangers only.
fn familiar(at: u32, odor: f32) -> f32 {
  let all = look(at, SCENT_PLANT) + look(at, SCENT_GRAZER) + look(at, SCENT_HUNTER);
  return clamp(1.0 - 4.0 * abs(look(at, ODOR) / max(all, 1.0) - odor), -1.0, 1.0) * all / (all + 20.0);
}
// Viruses are too small to count as matter.
fn viruses_at(at: u32) -> vec2f { let v = bitcast<u32>(atomicLoad(&water[at + VIRUS])); let n = f32(v & 0xffffu); return vec2f(n, f32(v >> 16u) / max(n, 1.0)); }
fn give(at: u32, what: u32, n: i32) { if (n > 0) { atomicAdd(&water[at + what], n); } }
// Takes up to n atoms. Safe when many cells drink from one patch: nothing is lost or made.
fn take(at: u32, what: u32, n: i32) -> i32 {
  if (n <= 0) { return 0; }
  let had = atomicSub(&water[at + what], n);
  let got = clamp(had, 0, n);
  if (got < n) { atomicAdd(&water[at + what], n - got); }
  return got;
}

// ---- creating a world ----
// A young cell with all its parts, and enough stores to begin with.
fn build(to: ptr<function, Cell>, sp: Species) {
  var c = *to;
  let b = sp.size * (0.5 + 0.35 * roll());
  for (var k = 0u; k < PARTS; k++) { c.org[k] = i32(b * sp.want[k / 4u][k % 4u] + 0.5); }
  c.sugar = i32(b * 0.4); c.lipid = i32(b * 0.3); c.amino = i32(b * 0.12); c.ammonium = i32(b * 0.05);
  c.phosphate = i32(b * 0.06); c.nucleo = i32(b * 0.05); c.mrna = i32(b * 0.04); c.dna = genome_of(sp.want, sp.kinds, sp.ill.w);
  c.k = i32(b * 0.4); c.na = i32(b * 0.05); c.o2 = i32(b * 0.3); c.co2 = i32(b * 0.3);
  c.atp = b * 0.6; c.volume = b; c.voltage = -50.0;
  *to = c;
}
@compute @workgroup_size(64)
fn init_cells(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= P.capacity) { return; }
  // Empty slots are stacked so that low numbers are used first.
  if (i >= P.founders) {
    atomicStore(&free[1u + (P.capacity - 1u - i)], i32(i));
    return;
  }
  if (i == 0u) { atomicStore(&free[0], i32(P.capacity - P.founders)); }
  dice = pcg(i * 7919u + 17u + P.seed);
  // Founders: mostly plants, some grazers, a few hunters.
  var want_kind = select(select(2u, 1u, roll() < 0.8), 0u, roll() < 0.78);
  if (roll() < 0.05) { want_kind = 3u; }
  var s = u32(roll() * f32(P.species)) % P.species;
  if (P.founders > 1u) {
    // Every species of a kind gets the same chance, so guessing comes before going through them.
    for (var t = 0u; t < 40u && species[s].kind != want_kind; t++) { s = u32(roll() * f32(P.species)) % P.species; }
    for (var t = 0u; t < P.species; t++) { if (species[s].kind == want_kind) { break; } s = (s + 1u) % P.species; }
  } else { s = 0u; }
  let sp = species[s];
  var c: Cell;
  c.pos = P.world * vec2f(0.5, 0.12);
  if (P.founders > 1u) {
    // Plants start in the light and vent cells at the vents, but nobody inside rock.
    // In a deep sea they all start in one part of it and above the border to the deep, close enough to find each other.
    let part = select(bitcast<vec2f>(P.deep.zw), vec2f(0.0, 1.0), sp.skin_vent > 0.0);
    let near = min(1.9 * f32(P.deep.x) / f32(P.water_h), 1.0);
    for (var t = 0u; t < 200u; t++) {
      c.pos = vec2f(fract(part.x + part.y * roll()), roll() * select(near * select(0.5, 0.35, sp.kind == 0u), 1.0, sp.skin_vent > 0.0)) * (P.world - 8.0) + 4.0;
      if (!solid(c.pos) && vent_of(ground[patch_of(c.pos)]) >= sp.skin_vent * 0.1) { break; }
    }
  }
  c.prev = c.pos;
  c.angle = roll() * 6.2831853;
  c.alive = 1u; c.species = s; c.seed = dice; c.health = 1.0; c.generation = 1u;
  build(&c, sp);
  species[TABLE + i] = sp;
  c.age = roll() * 60.0;
  c.radius = radius_of(body(&c));
  cells[i] = c;
  for (var n = 0u; n < LINKS; n++) { links[i * LINKS + n] = founder_links[s * LINKS + n]; }
}
@compute @workgroup_size(256)
fn init_water(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= patches()) { return; }
  let a = (P.water_side * patches() + id.x) * CHANNELS;
  dice = pcg(id.x + 99u);
  let g = ground[id.x];
  if (closed(g)) { return; }
  atomicStore(&water[a + CO2], i32(420.0 + 60.0 * roll()));
  atomicStore(&water[a + OXYGEN], i32((380.0 + 40.0 * roll()) * select(1.0, 0.1, area_of(g) == AREA_BRINE)));
  // The deep has little to live on.
  let poor = select(1.0, 0.12, id.x / P.water_w >= P.deep.x);
  atomicStore(&water[a + NITROGEN], i32((85.0 + 20.0 * roll()) * poor));
  atomicStore(&water[a + SUGAR], i32(30.0 * roll()));
  atomicStore(&water[a + PHOSPHATE], i32(20.0 + 8.0 * roll()));
  atomicStore(&water[a + SALT], i32((290.0 + 20.0 * roll()) * select(1.0, 3.5, area_of(g) == AREA_BRINE)));
  atomicStore(&water[a + POTASSIUM], i32(22.0 + 8.0 * roll()));
  atomicStore(&water[a + SULFIDE], i32(400.0 * vent_of(g)));
  atomicStore(&water[a + IRON], i32(7.0 + 3.0 * roll()));
  atomicStore(&water[a + SILICA], i32(12.0 + 6.0 * roll()));
  atomicStore(&water[a + HEAT], i32(1000.0 * warmth_of(g) * P.season));
  atomicStore(&water[a + WAYS], i32(0xcc000000u));
}

// ---- 1. sort living cells into a grid ----
// Looks at the bits, because compilers may drop comparisons that only matter for things that are no number.
fn is_number(x: f32) -> bool { return (bitcast<u32>(x) & 0x7f800000u) != 0x7f800000u; }
// The square that a place lies in. It takes a single multiplication, because cards may round longer sums differently in
// each shader. Then a cell is counted in one square and put into another, and the counts drift off.
fn grid_xy(p: vec2f) -> vec2u { return min(vec2u(max(p * (1.0 / SQUARE), vec2f(0.0))), vec2u(P.grid_w, P.grid_h) - 1u); }
fn grid_of(p: vec2f) -> u32 { let c = grid_xy(p); return c.y * P.grid_w + c.x; }
fn squares() -> u32 { return P.grid_w * P.grid_h; }
fn l1_base() -> u32 { return squares() + 1u; }
fn l1_len() -> u32 { return (squares() + 255u) / 256u; }
fn l2_base() -> u32 { return l1_base() + l1_len(); }
fn l2_len() -> u32 { return (l1_len() + 255u) / 256u; }

@compute @workgroup_size(256)
fn grid_count(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  // Whoever lives inside another cell meets nobody.
  if (cells[id.x].alive == 0u || cells[id.x].host != 0u) { return; }
  atomicAdd(&counts[grid_of(cells[id.x].pos)], 1u);
}
fn count_at(i: u32) -> u32 { return select(0u, atomicLoad(&counts[min(i, squares() - 1u)]), i < squares()); }
fn eight_counts(i: u32) -> array<vec4u, 2> {
  return array<vec4u, 2>(vec4u(count_at(i), count_at(i + 1u), count_at(i + 2u), count_at(i + 3u)), vec4u(count_at(i + 4u), count_at(i + 5u), count_at(i + 6u), count_at(i + 7u)));
}
fn sum_at(i: u32) -> u32 { return select(0u, starts[l1_base() + min(i, l1_len() - 1u)], i < l1_len()); }
fn eight_sums(i: u32) -> array<vec4u, 2> {
  return array<vec4u, 2>(vec4u(sum_at(i), sum_at(i + 1u), sum_at(i + 2u), sum_at(i + 3u)), vec4u(sum_at(i + 4u), sum_at(i + 5u), sum_at(i + 6u), sum_at(i + 7u)));
}
@compute @workgroup_size(64)
fn sum1(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= l1_len()) { return; }
  var t = 0u;
  let e = min((id.x + 1u) * 256u, squares());
  // Eight at a time: the card fetches them together instead of waiting for one after the other.
  for (var i = id.x * 256u; i < e; i += 8u) {
    let a = eight_counts(i);
    t += dot(a[0], vec4u(1u)) + dot(a[1], vec4u(1u));
  }
  starts[l1_base() + id.x] = t;
}
@compute @workgroup_size(64)
fn sum2(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= l2_len()) { return; }
  var t = 0u;
  let e = min((id.x + 1u) * 256u, l1_len());
  for (var i = id.x * 256u; i < e; i += 8u) {
    let a = eight_sums(i);
    t += dot(a[0], vec4u(1u)) + dot(a[1], vec4u(1u));
  }
  starts[l2_base() + id.x] = t;
}
@compute @workgroup_size(1)
fn scan2() {
  var t = 0u;
  for (var i = 0u; i < l2_len(); i++) { let v = starts[l2_base() + i]; starts[l2_base() + i] = t; t += v; }
  starts[squares()] = t;
}
@compute @workgroup_size(64)
fn scan1(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= l2_len()) { return; }
  var t = starts[l2_base() + id.x];
  let e = min((id.x + 1u) * 256u, l1_len());
  for (var i = id.x * 256u; i < e; i += 8u) {
    let a = eight_sums(i);
    for (var k = 0u; k < 8u; k++) { if (i + k < e) { starts[l1_base() + i + k] = t; } t += a[k / 4u][k % 4u]; }
  }
}
@compute @workgroup_size(64)
fn scan0(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= l1_len()) { return; }
  var t = starts[l1_base() + id.x];
  let e = min((id.x + 1u) * 256u, squares());
  for (var i = id.x * 256u; i < e; i += 8u) {
    let a = eight_counts(i);
    for (var k = 0u; k < 8u; k++) { if (i + k < e) { starts[i + k] = t; } t += a[k / 4u][k % 4u]; }
  }
}
@compute @workgroup_size(256)
fn scatter(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  var c = cells[id.x];
  if (c.alive == 0u || c.host != 0u) { return; }
  let g = grid_of(c.pos);
  // Counting back down leaves every counter at zero for the next step.
  let at = starts[g] + atomicSub(&counts[g], 1u) - 1u;
  let b = f32(max(body(&c), 1));
  // Swallowing needs actin to grip, food vacuoles to wrap and lysosomes to dissolve.
  // Membrane, cell wall and tough filaments resist it.
  var power = 4.0 * f32(c.org[LYSOSOMES] + c.org[ACTIN] + c.org[FOOD_VACUOLES]) / b;
  if (c.mouth < 0.0 || c.divide > 0.0 || c.rest > 0.0 || c.org[FOOD_VACUOLES] == 0 || f32(c.gut_c) > b * 0.3 || f32(c.sugar + c.lipid) > b * 1.1) { power = 0.0; }
  // Poison numbs the mouth. What it hunts, plants or animals, is a matter of taste: who takes both is good at neither.
  power *= 1.0 - 0.8 * min(c.venom, 1.0);
  let g_at = TABLE + id.x;
  let likes = diet(species[g_at].taste);
  // Venom leaks out all the time, and darts carry more of it while the cell fires them.
  let arms = species[g_at].arms;
  let weapon = (1.0 - c.rest) * (0.05 * arms.y + f32(c.spark > 0.5 && c.packed > 0) * arms.x * (0.25 + 0.75 * arms.y));
  let slimy = species[g_at].skin.w;
  let defence = 1.5 * c.rest + (1.4 * min(f32(c.org[MEMBRANE]), 0.3 * b) + 1.2 * f32(c.org[FILAMENTS]) + 1.5 * f32(c.shell)) / b + 0.12
    // Long bodies and arms are hard to get into a mouth.
    + 0.05 * species[g_at].form.x + 0.08 * species[g_at].form.y + 0.35 * species[g_at].spikes
    // Slime slips away, and stiff skin gives no hold.
    + 0.25 * slimy + 0.12 * species[g_at].skin.y
    // In a mat of slime relatives cover each other.
    + 0.5 * species[g_at].sea.w * c.kin;
  // Neighbours need all of this, and looking it up in the cells themselves would be slow. The place counts in parts of
  // the world, so that distances work across the seam. Its last bits are free: speed, cannibal, flash and docking go with x, and most
  // of the weapon with y. Then slot, kind, the rest of the weapon and radius. Then bites, defence and species.
  let place = vec2u(clamp(c.pos / P.world, vec2f(0.0), vec2f(0.9999999)) * 4294967296.0) & PLACE;
  let signs = u32(clamp(c.thrust * (1.0 - c.rest), 0.0, 1.0) * 3.0) | (u32(species[g_at].cannibal > 0.5) << 2u) | (u32(c.flash > 0.5) << 3u) | (u32(species[g_at].pact.x > 0.05 && c.rest == 0.0) << 4u);
  let armed = u32(min(weapon, 1.0) * 255.0 + 0.5);
  let key = id.x | (species[g_at].kind << 19u) | ((armed >> 5u) << 21u) | (u32(clamp(c.radius * 100.0, 0.0, 255.0)) << 24u);
  let more = vec3u(clamp(vec3f(power * likes, defence) / 4.0, vec3f(0.0), vec3f(1.0)) * vec3f(255.0, 127.0, 255.0) + 0.5);
  sorted[at] = vec4u(place.x | signs, place.y | (armed & 31u), key, more.x | (more.y << 8u) | (more.z << 15u) | (c.species << 23u));
  // Only those who touch need the rest: enzymes, walls, and other ways to eat.
  var wall = wall_kinds(species[g_at].walls) * TOUGH * min(f32(c.org[WALL]) / b, 0.3);
  wall.w *= glazed(&c, species[g_at].walls);
  wall += vec4f(0.0, 0.0, 0.0, 0.5) * species[g_at].kinds[1].y;   // armour plates under the skin
  let ways = species[g_at].eat * (1.0 - c.rest);
  sorted[P.capacity + at] = vec4u(pack4x8unorm(species[g_at].cut), pack4x8unorm(wall / 3.0), pack4x8unorm(ways),
    u32(species[g_at].want[0].z > 0.0) | (u32(lodges(id.x) && c.rest == 0.0) << 1u) | (u32(clamp(species[g_at].sea.w, 0.0, 1.0) * 255.0) << 8u) | (u32(clamp(species[g_at].taste, 0.0, 1.0) * 255.0) << 16u));
}

// ---- 2. contacts, and who swallows whom ----
const PLACE = vec2u(0xffffffe0u, 0xffffffe0u);
// The bits of a slot number, see MAX_CELLS in world.rs.
const ID = 0x7ffffu;
// How well such a wall resists these enzymes.
fn holds_out(wall: u32, cut: u32) -> f32 { return 3.0 * dot(unpack4x8unorm(wall), 1.0 - 0.85 * unpack4x8unorm(cut)); }
// Bite for plants, bite for animals and defence of a cell in `sorted`.
fn strength_of(more: u32) -> vec3f { return vec3f(f32(more & 255u), f32((more >> 8u) & 127u) * 255.0 / 127.0, f32((more >> 15u) & 255u)) * (4.0 / 255.0); }
// Anyone can become prey: size, bite and skin decide. Only cannibals swallow their own species. `bite` is that of the eater for
// plants and for animals.
fn bites(bite: vec3f, size: f32, prey: u32, prey_size: f32, defence: f32) -> bool {
  return select(bite.x, bite.y, prey == 1u || prey == 2u) > defence && size > prey_size * 1.1;
}
fn times(a: vec2f, b: vec2f) -> vec2f { return vec2f(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x); }
// Presses a flat side into a round body: `deep` radii deep, on the side that `u` points to.
// The shape is kept as waves around the body, so this adds the waves that make up such a dent.
fn dent(waves: ptr<function, array<vec2f, 4>>, u: vec2f, deep: f32) {
  if (deep < 0.004) { return; }
  let w2 = 2.0 * deep;
  let much = deep * 0.63 * sqrt(w2);
  var turned = u;
  for (var i = 0u; i < 4u; i++) {
    let k = f32(i) + 2.0;
    turned = times(turned, u);
    let x = k * k * w2;              // narrow dents are made of more waves than wide ones
    (*waves)[i] -= turned * much / (1.0 + 0.1 * x + 0.01 * x * x);
  }
}
// In the last number of `push`: who swallows the cell (its slot + 1), and how strongly it is under fire.
// TORN says that the other one only takes pieces, and the top bits how much of its poison makes holes in the skin.
const TORN = 0x80000u;
fn eater_of(i: u32) -> u32 { return bitcast<u32>(push[i * 3u].w) & ID; }
fn is_torn(i: u32) -> bool { return (bitcast<u32>(push[i * 3u].w) & TORN) != 0u; }
fn hurt_of(i: u32) -> f32 { return f32((bitcast<u32>(push[i * 3u].w) >> 20u) & 255u) / 127.0; }
fn holes_of(i: u32) -> f32 { return f32(bitcast<u32>(push[i * 3u].w) >> 28u) / 15.0; }
const LOOKS = 160u;                // the most neighbours that one cell looks at
const ENTERS = 0.02;               // how often a parasite gets into a cell that it touches, per 1/30 s
const DARTS = 1.5;                 // how far darts fly beyond the skin
const SQUARE = 3.2;                // the side of a grid square, as in world.rs
@compute @workgroup_size(256)
fn contacts(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity || id.x >= starts[squares()]) { return; }
  let me = sorted[id.x];
  let key = me.z;
  let unit = P.world / 4294967296.0;
  let my_place = vec2f(me.xy & PLACE) * unit;
  let r = f32(key >> 24u) / 100.0;
  let mine = strength_of(me.w);
  let c = grid_xy(my_place);
  let y0 = max(c.y, 1u) - 1u;
  let y1 = min(c.y + 1u, P.grid_h - 1u);
  var f = vec2f(0.0);
  var touch = 0.0; var shaken = 0.0; var seen = 0.0; var kin = 0.0; var hurt = 0.0;
  var eater = 0u;
  var strongest = 0.0;
  let also = sorted[P.capacity + id.x];
  // Those who take pieces take turns: one of them, or of a group, is drawn by lot in each step.
  var tearer = 0u; var tearing = 0.0;
  // Where prey, enemies, flashes and touch come from.
  var to_prey = vec2f(0.0); var to_foe = vec2f(0.0); var to_flash = vec2f(0.0); var to_touch = vec2f(0.0);
  let taste = diet(f32((also.w >> 16u) & 255u) / 255.0); let sticky = f32((also.w >> 8u) & 255u) / 255.0;
  var member = 0u; var gang = 0.0; var heads = 0u;
  var holes = 0.0;
  var host = 0u;
  var dents: array<vec2f, 4>;
  // In a dense crowd it is enough to look at some of the others, each standing for several.
  var others = 0u;
  for (var y = y0; y <= y1; y++) { others += starts[y * P.grid_w + min(c.x + 1u, P.grid_w - 1u) + 1u] - starts[y * P.grid_w + max(c.x, 1u) - 1u]; }
  let skip = others / LOOKS + 1u;
  let many = f32(skip);
  var bodies = 0.0;                // how much room everyone around takes up
  var from_them = vec2f(0.0);      // and which way it is less crowded
  for (var n = 0u; n < (y1 - y0 + 1u) * 2u; n++) {
    let row = (y0 + n / 2u) * P.grid_w;
    // The second turn of each row is for cells at the seam, whose neighbours are on the other side.
    var from_x = max(c.x, 1u) - 1u;
    var to_x = min(c.x + 1u, P.grid_w - 1u);
    if ((n & 1u) == 1u) {
      if (c.x == 0u) { from_x = P.grid_w - 1u; to_x = from_x; }
      else if (c.x == P.grid_w - 1u) { from_x = 0u; to_x = 0u; }
      else { continue; }
    }
    // No row can hold more looks than there are in total. The limit keeps a wrong count from holding up the card for seconds.
    let first = starts[row + from_x] + (id.x + P.tick) % skip;
    let e = min(starts[row + to_x + 1u], first + skip * (LOOKS + 1u));
    for (var i = first; i < e; i += skip) {
      if (i == id.x) { continue; }
      let o = sorted[i];
      let ok = o.z;
      let or = f32(ok >> 24u) / 100.0;
      let d = vec2f(bitcast<vec2i>((me.xy & PLACE) - (o.xy & PLACE))) * unit;
      let l2 = dot(d, d);
      bodies += or * or * many;
      from_them += d * or * or * many;
      // Swimmers shake the water, and flashes light it up.
      let near = many / (1.0 + l2);
      shaken += near * or * f32(o.x & 3u) / 3.0;
      seen += near * 4.0 * f32((o.x >> 3u) & 1u);
      let there = -d * near / (1.0 + sqrt(l2));
      let my_kind = (key >> 19u) & 3u;
      let their_kind = (ok >> 19u) & 3u;
      if ((o.x & 8u) != 0u) { to_flash += there * 4.0; }
      if (o.w >> 23u != me.w >> 23u) {
        // Whom it can bite is prey, and who can bite it is an enemy. A thick wall is neither.
        let theirs = strength_of(o.w);
        let hunts_me = (their_kind == 2u || (their_kind == 1u && (my_kind == 0u || my_kind == 3u))) && bites(theirs, or, my_kind, r, mine.z);
        if (hunts_me) { to_foe += there * 4.0; }
        else if ((my_kind == 1u || my_kind == 2u) && bites(mine, r, their_kind, or, theirs.z)) { to_prey += there * 4.0 * select(taste.x, taste.y, their_kind == 1u || their_kind == 2u); }
      }
      let reach = r + or;
      // Darts and leaking venom reach a little further than the body.
      let armed = f32((o.y & 31u) | ((ok >> 16u) & 0xe0u)) / 255.0;
      let stranger = o.w >> 23u != me.w >> 23u;
      // Partners, which hold on to each other, don't hurt each other.
      let pals = stranger && ((me.x & o.x) & 16u) != 0u;
      let foe = stranger && !pals;
      if (foe && armed > 0.0 && l2 < (reach + DARTS) * (reach + DARTS)) {
        hurt += many * armed * clamp((reach + DARTS - sqrt(l2)) / DARTS, 0.0, 1.0);
      }
      // Partners pull each other close and hold on.
      if (pals && l2 > reach * reach && l2 < (reach + 2.0) * (reach + 2.0)) {
        let gap = sqrt(l2) - reach;
        f -= many * d / (gap + reach) * 0.05 * min(gap + 0.1, 1.0) * min(4.0 - 2.0 * gap, 1.0);
      }
      // Slime holds relatives together in mats.
      if (!stranger && sticky > 0.05 && l2 > reach * reach && l2 < (reach + 2.0) * (reach + 2.0)) {
        let gap = sqrt(l2) - reach;
        f -= many * sticky * d / (gap + reach) * 0.05 * min(gap + 0.1, 1.0) * min(4.0 - 2.0 * gap, 1.0);
      }
      if (l2 >= reach * reach) { continue; }
      let l = sqrt(max(l2, 1e-8));
      let theirs = strength_of(o.w);
      let other = sorted[P.capacity + i];
      let shell = mine.z + holds_out(also.y, other.x);
      let they_eat = (stranger || ((o.x >> 2u) & 1u) == 1u) && bites(theirs, or, my_kind, r, shell);
      let i_eat = (stranger || ((me.x >> 2u) & 1u) == 1u) && bites(mine, r, their_kind, or, theirs.z + holds_out(other.y, also.x));
      touch += (reach - l) * many;
      to_touch -= d / l * many * 0.5;
      if (!stranger) { kin += many; }
      // Soft bodies flatten where they meet. The flat side lies where both outlines cross.
      dent(&dents, -d / l, 1.0 - clamp((l2 + r * r - or * or) / (2.0 * l * r), 0.55, 1.0));
      if (they_eat && l < or) {
        let force = max(theirs.x, theirs.y) * or;
        if (force > strongest) { strongest = force; eater = (ok & ID) + 1u; }
      }
      if (foe && other.z != 0u) {
        let way = unpack4x8unorm(other.z);
        holes += many * way.y;
        // Piercing and biting need no larger mouth, only one that gets through the skin. A group can bring down anyone.
        let bite = select(theirs.x, theirs.y, my_kind == 1u || my_kind == 2u);
        let tool = max(way.x, way.z);
        let lot = rnd(ok ^ (P.tick * 2654435769u) ^ (key << 7u));
        if (tool > 0.1 && bite * (0.6 + 0.9 * tool) > shell && or > 0.35 * r) {
          tearing += tool * or;
          if (lot * tearing < tool * or) { tearer = (ok & ID) + 1u; }
        }
        if (way.w > 0.1 && bite > 0.7 * shell) {
          gang += way.w * or; heads += 1u;
          if (lot * gang < way.w * or) { member = (ok & ID) + 1u; }
        }
      }
      // Once in a very long time a bacterium slips into a larger cell and stays. See `move_in`.
      if (stranger && (also.w & 2u) != 0u && or > 1.3 * r && rnd(ok ^ (P.tick * 2246822519u) ^ (key << 5u)) < ENTERS * P.stride) { host = (ok & ID) + 1u; }
      if (stranger && (also.w & 1u) == 0u && or > 1.2 * r && other.z == 0u && rnd(ok ^ (P.tick * 2246822519u) ^ (key << 5u)) < SLIPS * P.stride) { host = (ok & ID) + 1u; }
      if (they_eat || i_eat) { continue; }
      // Two cells in the very same place are pushed apart by their slot numbers.
      let away = select(d / l, vec2f(select(-1.0, 1.0, (key & ID) > (ok & ID)), 0.3), l2 < 1e-6);
      // They give way at first, and push back hard when squeezed together.
      let give = 0.12 * min(r, or);
      f += many * away * (0.2 * min(reach - l, give) + 0.45 * max(reach - l - give, 0.0));
    }
  }
  if (eater == 0u) {
    if (heads > 1u && gang > 0.7 * r) { eater = member | TORN; } else if (tearer != 0u) { eater = tearer | TORN; }
    else if (host != 0u) { eater = host | TORN; }
  }
  let to = (key & ID) * 3u;
  // Bodies can't share one place. Where there are more than fit side by side, they are squeezed out
  // to where there is more room, faster the tighter it is.
  let tight = bodies * 3.1416 / (9.0 * SQUARE * SQUARE) - 0.75;
  var out = vec2f(0.0);
  if (tight > 0.0) {
    out = from_them / bodies * min(tight, 2.0) * min(4.0 * P.dt, 1.0);
    out *= min(1.0, 9.0 * P.dt / max(length(out), 1e-5));
  }
  // The last number never gets near 0 or 1, because its bits are kept as a float.
  let felt = pack4x8unorm(vec4f(touch / 4.0, shaken, seen, 0.1 + 0.2 * min(kin, 4.0)));
  push[to] = vec4f(clamp(f, vec2f(-0.6), vec2f(0.6)) + out, bitcast<f32>(felt), bitcast<f32>(eater | (u32(clamp(hurt, 0.0, 1.9) * 127.0) << 20u) | (u32(clamp(holes, 0.0, 1.0) * 15.0) << 28u)));
  push[to + 1u] = vec4f(bitcast<f32>(pack2x16snorm(dents[0])), bitcast<f32>(pack2x16snorm(dents[1])), bitcast<f32>(pack2x16snorm(dents[2])), bitcast<f32>(pack2x16snorm(dents[3])));
  push[to + 2u] = vec4f(short_way(to_prey), short_way(to_foe), short_way(to_flash), short_way(to_touch));
}
// A direction and how strong it is, in one number. It never comes near the bits that stand for no number.
fn short_way(v: vec2f) -> f32 { return bitcast<f32>(pack2x16snorm(v / max(length(v), 1.0) * 0.9)); }

// ---- 3. the water ----
// Slow swirls carry everything along, up to the light and down again. Whole waves fit around the world.
// The numbers say how fast two layers of swirls turn, across and down.
fn swirls() -> vec4f {
  let lap = 6.2831853 / P.world.x;
  return vec4f(lap * max(round(0.045 / lap), 1.0), 0.045, lap * max(round(0.0167 / lap), 1.0), 0.0184);
}
// Storms stir the upper water. Tides move all of it to and fro in two large rings.
fn stirred(y: f32) -> f32 { return 0.9 * (1.0 + 1.8 * P.storm * exp(-7.0 * depth_of(y))); }
fn tides() -> vec2f { return vec2f(12.5663706 / P.world.x, 3.1415927 / P.world.y); }
// The swirls as hills and valleys: water runs along lines of equal height, so as much flows into any place as
// flows out. The hills end at rock and at the seabed. The second half of `ground` says how near those are.
// A landslide: how far a place is from it, compared with its size.
fn from_slide(p: vec2f) -> vec2f { return vec2f(p.x - P.slide.x - P.world.x * round((p.x - P.slide.x) / P.world.x), p.y - P.slide.y) / P.slide.w; }
fn hill(x: u32, y: u32) -> f32 {
  if (y >= P.water_h) { return 0.0; }
  let k = swirls();
  let t = P.time * 0.02;
  let p = vec2f(f32(x), f32(y)) * 2.0;
  let calm = f32(ground[patches() + y * P.water_w + x % P.water_w] & 0xffffu) / 65535.0;
  // Warm water floats on the cold deep, and hardly any stream crosses the border. Only storms break through.
  let to_deep = (f32(y) - f32(P.deep.x)) / 14.0;
  let border = 1.0 - (0.95 - 0.5 * P.storm) * exp(-to_deep * to_deep);
  let far = tides();
  let off = from_slide(p);
  let rush = P.slide.z * P.slide.w * off.x * exp(-dot(off, off));
  // The river pushes fresh water out along the surface.
  let out = vec2f(p.x - P.river.x - P.world.x * round((p.x - P.river.x) / P.world.x), p.y - P.river.y) / P.river.w;
  let push = -P.river.z * P.river.w * out.y * exp(-dot(out, out));
  return -calm * border * (rush + push + stirred(p.y) * (sin(p.x * k.x + t) * sin(p.y * k.y) / k.y + sin(p.x * k.z - t) * sin(p.y * k.w) / k.w)
    + 0.7 * P.tide * sin(p.x * far.x) * sin(p.y * far.y) / max(far.x, far.y)
    - 0.8 * p.y * exp(-p.y / wind_deep(P.world, sea_side())) * wind_over(p.x, P.world, P.wind, P.wind_at));
}
// How the water leaves a patch, in one number: 6 bits each for how fast it streams out to the left, right, up
// and down, up to one patch a second, and 4 bits each for how much it mixes up and down.
// Warm water floats on cold and hardly mixes with it. Cold water on warm sinks, and brings food up.
fn ways_at(x: u32, y: u32, warmer: vec2i) -> u32 {
  let a = hill(x, y); let b = hill(x + 1u, y); let c = hill(x, y + 1u); let d = hill(x + 1u, y + 1u);
  let out = vec4u(clamp(vec4f(a - c, d - b, b - a, c - d) * 0.25 * 63.0, vec4f(0.0), vec4f(63.0)));
  let mix_ = vec2u(clamp(12 + warmer / 4, vec2i(0), vec2i(15)));
  return out.x | (out.y << 6u) | (out.z << 12u) | (out.w << 18u) | (mix_.x << 24u) | (mix_.y << 28u);
}
// Every patch sends a share of what it holds to each side, in whole atoms. The shares for left, right and up are laid end
// to end, in 1/65536, and the one for down ends where all ends. This says where the first three end and the last begins.
// All of it is worked out in whole numbers, because the sender and the receiver must get the very same result. Together they
// must never be more than all, or a patch would send what it doesn't have. So strong streams get weaker where storms and
// tides meet. `mixes` says how much goes up and down without a stream. The other side must use the same number, or stripes
// would grow out of nothing.
// Heavy things go down more than up: `light` of 65536 parts still go up.
fn ends(ways: u32, mixes: vec2u, light: u32) -> vec4u {
  let each = u32(P.leak * 65536.0);
  let drift = u32(P.drift * 65536.0);
  let up_down = each * mixes / 50u + each * 13u / 25u;
  let wish = min((vec4u(ways, ways >> 6u, ways >> 12u, ways >> 18u) & vec4u(63u)) * drift / 63u, vec4u(4900u));
  let room = 65500u - 2u * each - 2u * (each * 28u / 25u + 1u);
  let all = wish.x + wish.y + wish.z + wish.w;
  let stream = select(wish, wish * room / max(all, 1u), all > room);
  let heavy = 65536u - light;
  let l = each + stream.x;
  let r = l + each + stream.y;
  let up = ((up_down.x + stream.z) * light) >> 16u;
  let down = up_down.y + stream.w + (((each + stream.z) * heavy) >> 16u);
  return vec4u(l, r, r + up, 65536u - down);
}
// How much a patch mixes with the one above (x) and below (y), from 0 to 30.
fn mix_of(ways: u32) -> vec2u { return 2u * (vec2u(ways >> 24u, ways >> 28u) & vec2u(15u)); }
// One throw of the dice for each patch, moved on by the golden ratio for each substance.
fn throw_of(patch_id: u32) -> u32 { return pcg(patch_id * 18u + P.tick * 7919u) >> 8u; }
fn luck_of(thrown: u32, what: u32) -> u32 { return (thrown + what * 40503u) & 0xffffu; }
// Salts and solid flakes only move in every second step, half of them in each. That spares many looks at the water around.
const SLOW = (1u << PHOSPHATE) | (1u << DEBRIS_N) | (1u << SALT) | (1u << POTASSIUM) | (1u << IRON) | (1u << BROTH) | (1u << FIBER) | (1u << NITRATE) | (1u << METHANE) | (1u << RUST) | (1u << CHALK) | (1u << SILICA);
// What goes from one patch to a side whose share lies between these two ends. The sides round up at different
// times, so a patch never sends more than it has, and matter only moves.
fn share(have: i32, luck: u32, from_: u32, to: u32) -> i32 {
  let n = u32(clamp(have, 0, 60000));
  return i32(((luck + n * to) >> 16u) - ((luck + n * from_) >> 16u));
}
// The ends of the shares that matter to a patch: its own, and those of its neighbours toward it.
struct Trade { own: vec4u, left: vec2u, right: vec2u, above: vec2u, below: vec2u }
fn trade(own: u32, left: u32, right: u32, above: u32, below: u32, mixes: vec2u, light: u32) -> Trade {
  return Trade(ends(own, mixes, light), ends(left, mixes, light).xy, vec2u(0u, ends(right, mixes, light).x), vec2u(ends(above, mixes.yx, light).w, 65536u), ends(below, mixes.yx, light).yz);
}
// What water can't get through.
fn closed(g: u32) -> bool { return rock_of(g) > 0.0 && !crumbly(g); }
// Rock stops everything, unless it is full of pores. Brine is heavy, so its salt stays in its pool, and no oxygen gets in.
fn joined(a: u32, b: u32, what: u32) -> bool {
  if (closed(a) || closed(b)) { return false; }
  return what != SALT || (area_of(a) == AREA_BRINE) == (area_of(b) == AREA_BRINE);
}
// The dark water far below moves slowly, so its streams take their turn in two of eight steps. Nothing crosses the border
// to it in between. What happens inside each patch goes four times as fast in those two, so it is right on average.
fn asleep(y: u32) -> bool { return y >= P.deep.x && ((P.tick >> 1u) & 3u) != 0u; }
@compute @workgroup_size(256)
fn flow(@builtin(global_invocation_id) id: vec3u) {
  let n = patches();
  if (id.x >= n) { return; }
  let w = P.water_w;
  let x = id.x % w;
  let y = id.x / w;
  let base = P.water_side * n;
  let g = ground[id.x];
  // Nothing moves in hard rock and in water that sleeps.
  if (closed(g) || asleep(y)) {
    let from_ = (base + id.x) * CHANNELS;
    let to = ((1u - P.water_side) * n + id.x) * CHANNELS;
    for (var k = 0u; k < CHANNELS; k++) { atomicStore(&water[to + k], atomicLoad(&water[from_ + k])); }
    return;
  }
  let stride = P.stride * select(1.0, 4.0, y >= P.deep.x);
  let hop = P.hop;
  let left = y * w + (x + w - hop) % w;
  let right = y * w + (x + hop) % w;
  let up = y >= hop;
  let down = y + hop < P.water_h && !asleep(y + hop);
  let above = select(id.x, id.x - hop * w, up);
  let below = select(id.x, id.x + hop * w, down);
  // Halfway points of a longer jump. For a jump of one they are the patch itself.
  let ml = ground[y * w + (x + w - hop / 2u) % w];
  let mr = ground[y * w + (x + hop / 2u) % w];
  let ma = ground[select(id.x, id.x - hop / 2u * w, up)];
  let mb = ground[select(id.x, id.x + hop / 2u * w, down)];
  let gl = ground[left]; let gr = ground[right]; let ga = ground[above]; let gb = ground[below];
  let open_all = vec4<bool>(joined(g, ml, CO2) && joined(ml, gl, CO2), joined(g, mr, CO2) && joined(mr, gr, CO2), up && joined(g, ma, CO2) && joined(ma, ga, CO2), down && joined(g, mb, CO2) && joined(mb, gb, CO2));
  let open_salt = vec4<bool>(joined(g, ml, SALT) && joined(ml, gl, SALT), joined(g, mr, SALT) && joined(mr, gr, SALT), up && joined(g, ma, SALT) && joined(ma, ga, SALT), down && joined(g, mb, SALT) && joined(mb, gb, SALT));
  let here = (base + id.x) * CHANNELS;
  let sides = (vec4u(left, right, above, below) + base) * CHANNELS;
  let own_way = u32(atomicLoad(&water[here + WAYS]));
  let their = vec4u(u32(atomicLoad(&water[sides.x + WAYS])), u32(atomicLoad(&water[sides.y + WAYS])), u32(atomicLoad(&water[sides.z + WAYS])), u32(atomicLoad(&water[sides.w + WAYS])));
  // Both sides of a border must use the same number, so they take the middle of what each of them says.
  // In a jump over a patch, that patch alone says how much mixes.
  var mixes = (mix_of(own_way) + vec2u(mix_of(their.z).y, mix_of(their.w).x)) / 2u;
  if (hop == 2u) {
    let over = mix_of(u32(atomicLoad(&water[(select(id.x, id.x - w, up) + base) * CHANNELS + WAYS])));
    let under = mix_of(u32(atomicLoad(&water[(select(id.x, id.x + w, down) + base) * CHANNELS + WAYS])));
    mixes = vec2u(over.x + over.y, under.x + under.y) / 2u;
  }
  let plain = trade(own_way, their.x, their.y, their.z, their.w, mixes, 65536u);
  let scraps = trade(own_way, their.x, their.y, their.z, their.w, mixes, u32((1.0 - P.sink) * 65536.0));
  // Salty water is a little heavier. After rain it is fresher at the top.
  let brine = trade(own_way, their.x, their.y, their.z, their.w, mixes, 65536u - u32((0.12 + 0.3 * P.storm) * 65536.0) / P.water_h);
  // Iron sinks only a little, or none would be left in the light.
  let metal = trade(own_way, their.x, their.y, their.z, their.w, mixes, 65536u - 65536u / P.water_h);
  var v: array<i32, CHANNELS>;
  let thrown = throw_of(id.x);
  let theirs = vec4u(throw_of(left), throw_of(right), throw_of(above), throw_of(below));
  for (var k = 0u; k < VIRUS; k++) {
    let had = max(atomicLoad(&water[here + k]), 0);
    if (((SLOW >> k) & 1u) == 1u && ((P.tick ^ k) & 1u) == 0u) { v[k] = had; continue; }
    var a = had;
    let luck = luck_of(thrown, k);
    let open = select(open_all, open_salt, k == SALT || k == OXYGEN);
    var t = plain;
    if (k == DEBRIS_C || k == FIBER || k == RUST || k == CHALK) { t = scraps; } else if (k == IRON) { t = metal; } else if (k == SALT) { t = brine; }
    if (open.x) { a += share(atomicLoad(&water[sides.x + k]), luck_of(theirs.x, k), t.left.x, t.left.y) - share(had, luck, 0u, t.own.x); }
    if (open.y) { a += share(atomicLoad(&water[sides.y + k]), luck_of(theirs.y, k), t.right.x, t.right.y) - share(had, luck, t.own.x, t.own.y); }
    if (open.z) { a += share(atomicLoad(&water[sides.z + k]), luck_of(theirs.z, k), t.above.x, t.above.y) - share(had, luck, t.own.y, t.own.z); }
    if (open.w) { a += share(atomicLoad(&water[sides.w + k]), luck_of(theirs.w, k), t.below.x, t.below.y) - share(had, luck, t.own.w, 65536u); }
    v[k] = a;
  }
  // Two numbers share this one, so each half is shared out by itself.
  let brood = array<u32, 5>(bitcast<u32>(atomicLoad(&water[here + VIRUS])), bitcast<u32>(atomicLoad(&water[sides.x + VIRUS])), bitcast<u32>(atomicLoad(&water[sides.y + VIRUS])), bitcast<u32>(atomicLoad(&water[sides.z + VIRUS])), bitcast<u32>(atomicLoad(&water[sides.w + VIRUS])));
  var both = vec2i(0);
  if ((brood[0] | brood[1] | brood[2] | brood[3] | brood[4]) != 0u) {
    for (var h = 0u; h < 2u; h++) {
      let had = i32((brood[0] >> (16u * h)) & 0xffffu);
      let luck = luck_of(thrown, VIRUS);
      var a = had;
      if (open_all.x) { a += share(i32((brood[1] >> (16u * h)) & 0xffffu), luck_of(theirs.x, VIRUS), plain.left.x, plain.left.y) - share(had, luck, 0u, plain.own.x); }
      if (open_all.y) { a += share(i32((brood[2] >> (16u * h)) & 0xffffu), luck_of(theirs.y, VIRUS), plain.right.x, plain.right.y) - share(had, luck, plain.own.x, plain.own.y); }
      if (open_all.z) { a += share(i32((brood[3] >> (16u * h)) & 0xffffu), luck_of(theirs.z, VIRUS), plain.above.x, plain.above.y) - share(had, luck, plain.own.y, plain.own.z); }
      if (open_all.w) { a += share(i32((brood[4] >> (16u * h)) & 0xffffu), luck_of(theirs.w, VIRUS), plain.below.x, plain.below.y) - share(had, luck, plain.own.w, 65536u); }
      both[h] = a;
    }
  }
  v[WAYS] = i32(own_way);
  if (hop == 1u && (P.tick & 7u) == 0u) {
    let warm = vec3i(atomicLoad(&water[here + HEAT]), atomicLoad(&water[sides.z + HEAT]), atomicLoad(&water[sides.w + HEAT]));
    v[WAYS] = i32(ways_at(x, y, vec2i(warm.x - warm.y, warm.z - warm.x) * vec2i(i32(open_all.z), i32(open_all.w))));
  }
  // Decay: dead matter dissolves, and part of it burns with oxygen.
  dice = pcg(id.x * 31u + P.tick * 104729u);
  // Tough fibers fall apart slowly, and what fermenting left burns wherever there is oxygen.
  let frayed = min(whole(f32(v[FIBER]) * 0.0006 * stride), v[FIBER]);
  v[FIBER] -= frayed; v[4] += frayed;
  let stale = min(min(whole(f32(v[BROTH]) * 0.002 * stride), v[BROTH]), v[1]);
  v[BROTH] -= stale; v[1] -= stale; v[0] += stale;
  // On rock full of minerals it goes faster.
  let help = select(1.0, 4.0, mineral(gl) || mineral(gr) || mineral(ga) || mineral(gb));
  let soft = min(whole(f32(v[4]) * 0.0025 * help * stride), v[4]);
  v[4] -= soft; v[3] += soft;
  let freed = min(whole(f32(v[5]) * 0.004 * help * stride), v[5]);
  v[5] -= freed; v[2] += freed;
  let burn = min(min(whole(f32(v[4]) * 0.0015 * stride), v[4]), v[1]);
  v[4] -= burn; v[1] -= burn; v[0] += burn;
  let burn2 = min(min(whole(f32(v[3]) * 0.0008 * stride), v[3]), v[1]);
  v[3] -= burn2; v[1] -= burn2; v[0] += burn2;
  // Viruses fall apart, faster in harsh light. Those that are left keep their mean strain.
  if (both.x > 0) {
    let spoilt = min(whole(f32(both.x) * (0.001 + 0.002 * ultraviolet(depth_of(2.0 * f32(y)), P.day) * shade_of(g)) * stride), both.x);
    let last = min(both.x - spoilt, 30000);
    v[VIRUS] = last | (clamp(i32(f32(both.y) * f32(last) / f32(both.x) + roll()), 0, last) << 16u);
  } else { v[VIRUS] = 0; }
  // Scents fade. They are signals, not matter.
  v[ALARM] -= min(whole(f32(v[ALARM]) * 0.08 * stride), v[ALARM]);
  v[ODOR] -= min(whole(f32(v[ODOR]) * 0.05 * stride), v[ODOR]);
  for (var k = SCENT_PLANT; k <= SCENT_HUNTER; k++) { v[k] -= min(whole(f32(v[k]) * 0.05 * stride), v[k]); }
  if (!closed(g)) {
    // Heat comes from the sun and the ground, and leaves again.
    let sunny = 1.0 + 0.06 * (P.day - 1.0) * exp(-12.0 * depth_of(2.0 * f32(y)));
    v[HEAT] += i32(floor((1000.0 * warmth_of(g) * P.season * P.green * sunny - f32(v[HEAT])) * 0.0015 * stride + roll()));
    // An icicle of brine is far colder than ice, and ore that works heats the water around it.
    let more = stuff(g);
    if (more == ICICLE) { v[HEAT] -= whole(max(f32(v[HEAT]) - 200.0, 0.0) * 0.03 * min(stride, 8.0)); }
    if (more == RAYS) { v[HEAT] += whole(0.7 * P.reactor * stride); }
    // A meteor glows so hot that it turns the air into simple food, and its blast dissolves the rust below.
    if (P.fall.y > 0.0) {
      let off = (f32(x) * 2.0 - P.fall.x - P.world.x * round((f32(x) * 2.0 - P.fall.x) / P.world.x)) / P.fall.z;
      let near = P.fall.y * exp(-off * off);
      if (y < 4u && near > 0.02) {
        let made = take(air(), CO2, whole(4.0 * near * stride)); v[SUGAR] += made; v[OXYGEN] += made;
        v[NITROGEN] += take(air(), NITROGEN, whole(1.2 * near * stride));
      }
      let bare = min(whole(f32(v[RUST]) * 0.02 * near * stride), v[RUST]); v[RUST] -= bare; v[IRON] += bare;
    }
    // A dead giant falls apart: its flesh comes from far away, which is the air as far as this sea is concerned.
    if (P.giant.z > 0.0) {
      let off = vec2f(f32(x) * 2.0 - P.giant.x - P.world.x * round((f32(x) * 2.0 - P.giant.x) / P.world.x), f32(y) * 2.0 - P.giant.y + 6.0) / vec2f(34.0, 11.0);
      if (dot(off, off) < 1.0) {
        let meat = take(air(), CO2, whole(0.5 * P.giant.z * stride)); v[DEBRIS_C] += meat; give(air(), OXYGEN, meat);
        v[DEBRIS_N] += take(air(), NITROGEN, whole(0.12 * P.giant.z * stride));
      }
    }
    // The river brings what rain washed off the land.
    if (y < 5u && P.river.z != 0.0) {
      let off = f32(x) * 2.0 - P.river.x - P.world.x * round((f32(x) * 2.0 - P.river.x) / P.world.x);
      if (abs(off) < 0.4 * P.river.w) {
        let much = 0.2 * abs(P.river.z) * stride;
        let leaves = take(air(), CO2, whole(0.3 * much)); v[DEBRIS_C] += leaves; give(air(), OXYGEN, leaves);
        v[NITROGEN] += take(air(), NITROGEN, whole(0.12 * much));
      }
    }
    // Cold seeps: old methane bubbles out of the seabed, with some sulfide.
    let note = ground[n + id.x];
    if ((note & SEEP) != 0u) {
      let gas = take(air(), CO2, whole(0.5 * stride)); v[METHANE] += gas; give(air(), OXYGEN, gas);
      v[NITROGEN] += take(air(), NITROGEN, whole(0.02 * stride));
      v[SULFIDE] += whole(0.5 * stride);
    }
    // Where many shells pile up in the light, they grow together to a reef. The ground changes in world.rs.
    if (v[CHALK] > 40 && y > 4u && closed(gb) && shade_of(g) > 0.2 && roll() < 0.00004 * stride * f32(min(v[CHALK], 400)) / 100.0) {
      let n_ = atomicAdd(&stats[S_DUG], 1u);
      atomicStore(&stats[S_DUG + 1u + n_ % DUG], id.x | 0x40000000u);
    }
    // Vents give off sulfide, and so does rot where no oxygen is left. Oxygen turns it back into harmless sulfate,
    // of which the sea has more than enough, so sulfur isn't counted as matter.
    let rot = (1.0 - min(f32(v[OXYGEN]) / 60.0, 1.0)) * min(f32(v[DEBRIS_C]) / 60.0, 1.0);
    v[SULFIDE] += whole((select(2.5, 0.8, white(g)) * vent_of(g) + 0.4 * rot) * stride);
    // In the rock under white vents, water and carbon dioxide turn into simple food by themselves, and into some methane.
    if (white(g)) {
      let made = min(whole(0.5 * vent_of(g) * stride), v[0]); v[0] -= made; v[1] += made; v[BROTH] += made;
      let gas = min(whole(0.12 * vent_of(g) * stride), v[0]); v[0] -= gas; v[1] += gas; v[METHANE] += gas;
    }
    v[SULFIDE] -= min(whole(f32(v[SULFIDE]) * 0.004 * stride * (0.1 + f32(v[OXYGEN]) / (f32(v[OXYGEN]) + 150.0))), v[SULFIDE]);
    // Everywhere in the water live microbes too small to show. With oxygen some of them turn ammonium into nitrate, but
    // not in bright light. Without it others breathe that nitrate, and its nitrogen goes into the air.
    let fresh = f32(v[OXYGEN]) / (f32(v[OXYGEN]) + 150.0);
    let foul = 1.0 - min(f32(v[OXYGEN]) / 60.0, 1.0);
    let dim = 1.0 - 0.8 * shade_of(g) * exp(-3.0 * depth_of(2.0 * f32(y)));
    let salted = min(min(whole(f32(v[NITROGEN]) * 0.00012 * fresh * dim * stride), v[NITROGEN]), v[OXYGEN]);
    v[NITROGEN] -= salted; v[OXYGEN] -= salted; v[NITRATE] += salted;
    let lost = min(min(whole(f32(v[NITRATE]) * 0.003 * rot * stride), v[NITRATE]), v[DEBRIS_C]);
    if (lost > 0) { v[NITRATE] -= lost; v[DEBRIS_C] -= lost; v[CO2] += lost; give(air(), NITROGEN, lost); }
    // Where nothing else is left to breathe, acids turn into methane. It rises, and burns wherever it meets oxygen.
    let bubbles = min(whole(f32(v[BROTH]) * 0.0006 * foul * stride), v[BROTH]);
    v[BROTH] -= bubbles; v[METHANE] += bubbles;
    let flame = min(min(whole(f32(v[METHANE]) * 0.0012 * fresh * stride), v[METHANE]), v[OXYGEN]);
    v[METHANE] -= flame; v[OXYGEN] -= flame; v[CO2] += flame;
    // Water with oxygen holds little iron: the rest rusts and sinks. Black vents and foul water dissolve the rust again.
    let holds = 6.0 + 60.0 * foul;
    let rusting = min(whole(max(f32(v[IRON]) - holds, 0.0) * 0.0008 * fresh * stride), v[IRON]);
    let thawed = min(whole(f32(v[RUST]) * (0.0004 * max(1.0 - f32(v[IRON]) / holds, 0.0) + 0.002 * foul + 0.01 * vent_of(g) * f32(!white(g))) * stride), v[RUST]);
    v[IRON] += thawed - rusting; v[RUST] += rusting - thawed;
    // Chalk lies on the bottom for ages, unless the water is sour or a black vent melts it.
    let etched = min(whole(f32(v[CHALK]) * (0.00004 + 0.0006 * clamp(f32(v[CO2]) / 350.0 - 1.2, 0.0, 2.0) + 0.004 * vent_of(g) * f32(!white(g))) * stride), v[CHALK]);
    v[CHALK] -= etched; v[CO2] += etched;
    // The surface breathes: gases pass until the water holds as much as fits the air.
    if (y == 0u) {
      for (var k = CO2; k <= OXYGEN; k++) {
        // Cold water holds more gas.
        let gap = look(air(), k) / (0.25 * f32(n)) * clamp(1.25 - 0.25 * f32(v[HEAT]) / 1000.0, 0.8, 1.2) - f32(v[k]);
        // Waves mix more air into the water.
        let much = whole(abs(gap) * 0.02 * (1.0 + 2.5 * P.storm) * stride);
        if (gap > 0.0) { v[k] += take(air(), k, much); } else { let out = min(much, v[k]); v[k] -= out; give(air(), k, out); }
      }
      // Hardly any methane stays in the water.
      let bubble = min(whole(f32(v[METHANE]) * 0.04 * (1.0 + P.storm) * stride), v[METHANE]);
      v[METHANE] -= bubble; give(air(), AIR_METHANE, bubble);
      // Lightning burns the nitrogen of the air to nitrate, and rain washes it into the sea.
      if (P.storm > 0.3) {
        let struck = min(whole(0.015 * P.storm * stride), v[OXYGEN]);
        let got = take(air(), NITROGEN, struck);
        v[OXYGEN] -= got; v[NITRATE] += got;
      }
    }
  }
  // In the air methane burns within some hours, faster with much oxygen.
  if (id.x == 0u) {
    let some_ = look(air(), AIR_METHANE) * 0.00001 * stride * min(look(air(), OXYGEN) / (50.0 * f32(n)), 2.0);
    let burnt = take(air(), AIR_METHANE, min(whole(some_), i32(look(air(), OXYGEN) * 0.01)));
    let with_ = take(air(), OXYGEN, burnt);
    give(air(), CO2, with_); give(air(), AIR_METHANE, burnt - with_);
  }
  let o = ((1u - P.water_side) * n + id.x) * CHANNELS;
  for (var k = 0u; k < CHANNELS; k++) { atomicStore(&water[o + k], v[k]); }
}

// ---- 4. chemical signals: how a cell decides ----
// How much a cell finds here that it can live from: the chemicals its enzymes are for, each counted against the amount
// that feeds it half as fast as can be, and for plants the salts they grow from.
fn usable(at: u32, fuel: vec4f, soup: f32, green: f32) -> f32 {
  let chem = vec4f(look(at, SULFIDE), look(at, METHANE), look(at, NITROGEN), look(at, IRON));
  return dot(fuel, chem) + soup * look(at, BROTH) + green * (look(at, NITROGEN) + look(at, NITRATE)) / 50.0;
}
// How much harms it here: sour water, too much ammonium, viruses, harsh light, warmth it isn't made for, and for those
// who breathe, water without oxygen. From 1 on it is in real trouble.
fn danger(at: u32, p: vec2f, breathes: f32, warm: f32) -> f32 {
  let sick = viruses_at(at).x;
  return sourness(at) + max(look(at, NITROGEN) / 450.0 - 1.0, 0.0) + sick / (sick + 20.0) + 2.0 * burns(p, 0.0, 0.0)
    + max(abs(look(at, HEAT) / 1000.0 - warm) - 0.25, 0.0) + breathes * max(1.0 - look(at, OXYGEN) / 60.0, 0.0);
}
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
@compute @workgroup_size(64)
fn shorten_all(@builtin(global_invocation_id) id: vec3u) { if (id.x < P.capacity) { shorten(id.x); } }

// The twelve signals that neither sense nor move anything.
fn is_thought(n: u32) -> bool { return n < 20u || n >= 56u; }
// A thought comes up at once, and fades after a time that its link to itself sets: not at all without one, and after a
// minute with the strongest. The brain page shows the same time, see `remembers` in cell.rs.
fn fades(was: f32, now: f32, hold: f32, settles: f32, since: f32) -> f32 {
  if (hold <= 0.0 || abs(now) >= abs(was)) { return settles; }
  return min(settles, 1.0 - exp(-since / max(exp(4.1 * hold) - 1.0, 0.01)));
}
@compute @workgroup_size(64)
fn decide(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  // In the longest steps each cell decides in every second one, 64 neighbours in the list together, because deciding
  // takes long. In between, it goes on with what it was doing.
  let halves = P.stride > 4.0;
  if (halves && (((id.x >> 6u) + P.tick) & 1u) == 1u) { return; }
  let since = P.dt * select(1.0, 2.0, halves);
  var c = cells[id.x];
  if (c.alive == 0u) { return; }
  if (c.rest > 0.0) {
    cells[id.x].thrust = 0.0; cells[id.x].turn = 0.0; cells[id.x].mouth = -1.0;
    // The wish to rest fades, so nobody sleeps for ever.
    signals[id.x * SIGNALS + REST] *= exp(-0.03 * since);
    cells[id.x].acts = pack_acts(id.x * SIGNALS);
    return;
  }
  dice = pcg(c.seed ^ (P.tick * 2654435769u));
  let b = f32(max(body(&c), 1));
  let base = id.x * SIGNALS;
  var s: array<f32, SIGNALS>;
  for (var n = 16u; n < 32u; n++) { s[n] = signals[base + n]; }
  for (var n = 56u; n < 64u; n++) { s[n] = signals[base + n]; }
  let fwd = vec2f(cos(c.angle), sin(c.angle));
  let side = vec2f(-fwd.y, fwd.x);
  let reach = c.radius + 2.5;
  let pl = c.pos + (fwd + side) * reach;
  let pr = c.pos + (fwd - side) * reach;
  let here = spot(c.pos); let l = spot(pl); let r = spot(pr);
  let seen = species[TABLE + id.x].kinds[1]; let mind = species[TABLE + id.x].kinds[6]; let small_brain = species[TABLE + id.x].kinds[5].w;
  // An eye that lies in a cup tells directions better than a flat spot.
  let eye = clamp(f32(c.org[EYESPOT]) / b * 100.0, 0.0, 1.0) * (1.0 + 1.5 * seen.x);
  let light = sun(c.pos);
  let ll = sun(pl) / light - 1.0;
  let lr = sun(pr) / light - 1.0;
  let steep = P.world.y * 0.1;
  let food = look(here, SUGAR) + look(here, DEBRIS_C);
  let fl = look(l, SUGAR) + look(l, DEBRIS_C); let fr = look(r, SUGAR) + look(r, DEBRIS_C);
  // Everyone follows the smell of what it eats, plants, animals or both, and notices who hunts it.
  let kind = species[TABLE + id.x].kind;
  let likes = diet(species[TABLE + id.x].taste);
  let foe = select(SCENT_HUNTER, SCENT_GRAZER, kind == 0u || kind == 3u);
  let gh = prey_at(here, likes); let gl = prey_at(l, likes); let gr = prey_at(r, likes);
  let hh = look(here, foe); let hl = look(l, foe); let hr = look(r, foe);
  s[0] = 1.0;
  // Night falls on everyone, so cells can feel the time of day here too.
  s[1] = light * 2.0 - 1.0 + 0.3 * (P.day - 1.0);
  s[2] = clamp((ll - lr) * steep, -1.0, 1.0) * eye;
  s[3] = clamp((ll + lr) * steep * 0.5, -1.0, 1.0) * eye;
  s[4] = clamp((fl - fr) / (fl + fr + 12.0) * 3.0, -1.0, 1.0);
  s[5] = clamp((fl + fr - 2.0 * food) / (fl + fr + 24.0) * 2.0, -1.0, 1.0);
  s[6] = clamp((gl - gr) / (gl + gr + 30.0) * 3.0, -1.0, 1.0);
  s[7] = clamp((gl + gr - 2.0 * gh) / (gl + gr + 45.0) * 2.0, -1.0, 1.0);
  s[8] = clamp((hl - hr) / (hl + hr + 6.0) * 3.0, -1.0, 1.0);
  s[9] = clamp((hl + hr - 2.0 * hh) / (hl + hr + 12.0) * 2.0, -1.0, 1.0);
  s[10] = clamp(c.atp / b, 0.0, 1.0) * 2.0 - 1.0;
  s[11] = min(c.touched, 1.0);
  s[12] = clamp(f32(c.sugar) / b, 0.0, 1.0) * 2.0 - 1.0;
  s[13] = clamp(food / 60.0, 0.0, 1.0);
  // The inner clock ticks fast in everyone, until it learns to follow day and night. Then it runs a little ahead.
  s[14] = select(sin(P.time * 1.7 + f32(c.seed & 1023u) * 0.0061), sin(P.time * (6.2831853 / 180.0) + 0.5), mind.x > 0.3);
  s[15] = roll() * 2.0 - 1.0;
  s[32] = clamp((look(here, HEAT) / 1000.0 - 1.0) * 1.5, -1.0, 1.0);
  s[33] = clamp(look(here, SALT) / 300.0 - 1.0, -1.0, 1.0);
  // Carbon dioxide makes water sour.
  s[34] = clamp(look(here, CO2) / 450.0 - 1.0, -1.0, 1.0);
  s[35] = clamp(look(here, OXYGEN) / 400.0 - 1.0, -1.0, 1.0);
  s[36] = c.shaken;
  // Heavy grains inside the cell show it which way is up.
  s[37] = -side.y;
  s[38] = -fwd.y;
  s[39] = c.kin;
  s[40] = c.seen;
  s[41] = min(c.harm, 1.0);
  s[42] = clamp(c.stress * 3.0, -1.0, 1.0);
  // The smell of its own kind, here and more to one side.
  let odor = species[TABLE + id.x].odor;
  s[43] = familiar(here, odor);
  s[44] = clamp((familiar(l, odor) - familiar(r, odor)) * 3.0, -1.0, 1.0);
  // What it can live from in the water, and what harms it there. Each cell smells both by what its own genes make of
  // them, here, to the left and to the right. So the same senses serve on every kind of water.
  let green = f32(c.org[CHLOROPLASTS] > 0);
  let fuel = vec4f(species[TABLE + id.x].skin_vent / 60.0, species[TABLE + id.x].bond.y / 8.0, species[TABLE + id.x].bond.z / 50.0, species[TABLE + id.x].bond.w / 6.0);
  let soup = species[TABLE + id.x].leftover / 40.0;
  let uh = usable(here, fuel, soup, green); let ul = usable(l, fuel, soup, green); let ur = usable(r, fuel, soup, green);
  s[48] = uh / (1.0 + uh);
  s[49] = clamp((ul - ur) / (ul + ur + 0.4) * 3.0, -1.0, 1.0);
  s[50] = clamp((ul + ur - 2.0 * uh) / (ul + ur + 0.8) * 2.0, -1.0, 1.0);
  let breathes = f32(c.org[MITOCHONDRIA] > 0);
  let made_for = species[TABLE + id.x].warm;
  let dh = danger(here, c.pos, breathes, made_for); let dl = danger(l, pl, breathes, made_for); let dr = danger(r, pr, breathes, made_for);
  s[51] = min(dh, 1.0);
  s[52] = clamp((dl - dr) / (dl + dr + 0.2) * 3.0, -1.0, 1.0);
  s[53] = clamp((dl + dr - 2.0 * dh) / (dl + dr + 0.4) * 2.0, -1.0, 1.0);
  // Storms churn the upper water.
  s[54] = clamp(P.storm * exp(-7.0 * depth_of(c.pos.y)) * 1.5, 0.0, 1.0);
  // Poison of others in its body.
  s[55] = min(c.venom, 1.0);
  // Eyes see who is near, as long as there is some light: prey and enemies, to one side and ahead. A cup sees sharper.
  let whom = push[id.x * 3u + 2u];
  let lit = eye * min(light * 4.0 + c.seen, 1.0);
  let food_at = unpack2x16snorm(bitcast<u32>(whom.x)) * lit; let foe_at = unpack2x16snorm(bitcast<u32>(whom.y)) * lit;
  s[64] = clamp(dot(food_at, side), -1.0, 1.0); s[65] = clamp(dot(food_at, fwd), -1.0, 1.0);
  s[66] = clamp(dot(foe_at, side), -1.0, 1.0); s[67] = clamp(dot(foe_at, fwd), -1.0, 1.0);
  // Everyone notices where a flash comes from, and where something touches the skin.
  let flash_at = unpack2x16snorm(bitcast<u32>(whom.z)); let touch_at = unpack2x16snorm(bitcast<u32>(whom.w));
  s[68] = dot(flash_at, side); s[69] = dot(flash_at, fwd);
  s[70] = dot(touch_at, side); s[71] = dot(touch_at, fwd);
  // The alarm of others, the pressure of the deep, and parasites inside.
  let ah = look(here, ALARM); let al = look(l, ALARM); let ar = look(r, ALARM);
  s[72] = ah / (ah + 10.0);
  s[73] = clamp((al - ar) / (al + ar + 4.0) * 3.0, -1.0, 1.0);
  s[74] = clamp(depth_of(c.pos.y) - 1.0, -1.0, 1.0);
  s[75] = min(c.lodgers * 0.5, 1.0);
  var acc: array<f32, 64>;
  // A link from a thought to itself says how long the thought remembers, see `fades`.
  var hold: array<f32, 64>;
  let first = id.x * LINKS;
  // A small brain uses only the first of its links.
  let used = LINKS - u32(small_brain * 6.8) * 16u;
  // Links learn on every eighth step, and eight times as much at once.
  // Cells that the card works on side by side take their turn together, or nothing would be saved.
  if ((((id.x >> 6u) + P.tick) & 7u) == 0u) {
    // What it did is kept up when things got better since it last learned: more energy than before, or less harm
    // around it. When they got worse, it is weakened. Being well fed counts a little by itself, and what hurts teaches
    // those who can be afraid.
    let energy = c.atp / b;
    let harm = min(dh, 2.0);
    let better = clamp((energy - signals[base + HAD_ENERGY]) * 12.0, -1.0, 1.0) + clamp((signals[base + HAD_DANGER] - harm) * 6.0, -1.0, 1.0);
    signals[base + HAD_ENERGY] = energy;
    signals[base + HAD_DANGER] = harm;
    let mood = (1.0 + 2.0 * species[TABLE + id.x].lodge.y) * (0.04 * clamp(better, -1.0, 1.0) + 0.004 * clamp(energy - 0.4, -1.0, 1.0) - 0.04 * mind.y * min(c.spark + 2.0 * c.venom, 1.0));
    for (var n = first; n < first + used; n++) {
      let q = links[n];
      let learned = unpack2x16snorm(q.y);
      let dst = (q.x >> 8u) & 63u;
      let src = q.x & 127u;
      let v = s[min(src, SIGNALS - 1u)];
      let strength = unpack2x16snorm(q.x).y * 2.0 + learned.x * 0.3;
      if (src == dst && is_thought(dst)) { hold[dst] = max(hold[dst], abs(strength) / 2.4); } else { acc[dst] += strength * v; }
      let trace = learned.y * 0.43 + 0.57 * v * s[dst];
      links[n].y = pack2x16snorm(vec2f(clamp(learned.x * 0.992 + mood * trace, -1.0, 1.0), trace));
    }
    shorten(id.x);
  } else {
    let at = (P.capacity * 2u + id.x) * (LINKS / 2u);
    for (var n = at; n < at + used / 2u; n++) {
      let q = links[n];
      let src = q & vec2u(127u); let dst = (q >> vec2u(8u)) & vec2u(63u);
      let strength = vec2f(bitcast<vec2i>(q) >> vec2u(16u)) / 32767.0;
      if (src.x == dst.x && is_thought(dst.x)) { hold[dst.x] = max(hold[dst.x], abs(strength.x)); } else { acc[dst.x] += 2.4 * strength.x * s[min(src.x, SIGNALS - 1u)]; }
      if (src.y == dst.y && is_thought(dst.y)) { hold[dst.y] = max(hold[dst.y], abs(strength.y)); } else { acc[dst.y] += 2.4 * strength.y * s[min(src.y, SIGNALS - 1u)]; }
    }
  }
  // Senses are only kept for gene switches and for those who watch. In long steps, each cell writes them down
  // in every eighth step, 64 neighbours in the list at once, because writing takes long.
  if (P.stride < 2.0 || (((id.x >> 6u) + P.tick) & 7u) == 0u) {
    for (var n = 0u; n < 16u; n++) { signals[base + n] = s[n]; }
    for (var n = 32u; n < 45u; n++) { signals[base + n] = s[n]; }
    for (var n = 48u; n < 56u; n++) { signals[base + n] = s[n]; }
    for (var n = 64u; n < 76u; n++) { signals[base + n] = s[n]; }
  }
  let settles = min(0.5 * P.stride, 1.0);
  for (var n = 16u; n < 32u; n++) { signals[base + n] = mix(s[n], tanh(acc[n]), fades(s[n], tanh(acc[n]), hold[n], settles, since)); }
  for (var n = 56u; n < 64u; n++) { signals[base + n] = mix(s[n], tanh(acc[n]), fades(s[n], tanh(acc[n]), hold[n], settles, since)); }
  cells[id.x].acts = pack_acts(base);
  // Flagella and cilia need a moment to change their beat.
  let ready = 1.0 - exp(-8.0 * since);
  cells[id.x].thrust = mix(c.thrust, clamp(signals[base + 28u], 0.0, 1.0), ready);
  cells[id.x].turn = mix(c.turn, clamp(signals[base + 29u], -1.0, 1.0), ready);
  cells[id.x].mouth = signals[base + 30u] + 0.3;
}

// ---- 5. swallowed cells: all their matter goes to the eater ----
fn moving(c: ptr<function, Cell>) -> i32 { return (*c).amino + (*c).raw + (*c).folded + (*c).packed + (*c).waste; }
fn genetic(c: ptr<function, Cell>) -> i32 { return (*c).nucleo + (*c).mrna + (*c).dna; }
fn carbon(c: ptr<function, Cell>) -> i32 {
  return body(c) * 3 + (*c).sugar + (*c).pyruvate + (*c).lactate + (*c).starch + (*c).lipid + moving(c) + genetic(c) + (*c).gut_c;
}
fn nitrogen(c: ptr<function, Cell>) -> i32 { return body(c) + (*c).ammonium + moving(c) + genetic(c) + (*c).gut_n; }
fn phosphorus(c: ptr<function, Cell>) -> i32 { return (*c).phosphate + genetic(c) + (*c).gut_p; }
// Gases and salts of a dead cell mix straight into the water.
fn spill(c: ptr<function, Cell>, at: u32) {
  give(at, OXYGEN, (*c).o2); give(at, CO2, (*c).co2); give(at, CHALK, (*c).shell); give(at, SALT, (*c).na); give(at, POTASSIUM, (*c).k); give(at, IRON, (*c).iron); give(at, SILICA, (*c).glass);
}
fn watched(a: u32, b: u32) -> bool {
  for (var k = 0u; k < WATCHED; k++) {
    let s = atomicLoad(&stats[S_WATCHED + k]);
    if (s != 0u && (s == a || s == b)) { return true; }
  }
  return false;
}
fn write_note(at: u32, what: u32, slot: u32, seed: u32, kind: u32, other: u32, other_seed: u32, other_kind: u32, pos: vec2f) {
  atomicStore(&stats[at], what | (slot << 8u)); atomicStore(&stats[at + 1u], other);
  atomicStore(&stats[at + 2u], seed); atomicStore(&stats[at + 3u], kind);
  atomicStore(&stats[at + 4u], other_seed); atomicStore(&stats[at + 5u], other_kind);
  atomicStore(&stats[at + 6u], bitcast<u32>(pos.x)); atomicStore(&stats[at + 7u], bitcast<u32>(pos.y));
}
// Notes what happened to a cell, and with whom. Only whole-world counts are exact: when too much happens
// between two looks, the rest of the notes is dropped.
fn log_it(what: u32, slot: u32, seed: u32, kind: u32, other: u32, other_seed: u32, other_kind: u32, pos: vec2f) {
  atomicAdd(&stats[S_FATES + kind * FATES + what], 1u);
  if (what == EATEN || what == JOINED) {
    let n = atomicAdd(&stats[S_MEALS], 1u);
    if (n < NOTES) { write_note(S_NOTES + n * 8u, what, slot, seed, kind, other, other_seed, other_kind, pos); }
  }
  if (watched(seed, other_seed)) {
    if (what < BORN || what == LYSED) {
      // A dead child of the pet makes room for the next one.
      for (var k = PET + 1u; k < WATCHED; k++) { if (atomicLoad(&stats[S_WATCHED + k]) == seed) { atomicStore(&stats[S_WATCHED + k], 0u); } }
    }
    let n = atomicAdd(&stats[S_OWN], 1u);
    if (n < OWN_NOTES) { write_note(S_OWN_NOTES + n * 8u, what, slot, seed, kind, other, other_seed, other_kind, pos); }
  }
}
// Notes what became of a cell with these genes, so that the player can see which genes pay off.
fn tally(me: u32, end: u32) {
  var g = species[TABLE + me];
  var row = in_a_row(&g);
  row[24] /= 1000.0; row[26] /= 1000.0;
  let kind = min(g.kind, 3u);
  let sums = S_PICK_SUM + (kind * ENDS + end) * GENES;
  atomicAdd(&stats[S_PICK + kind * ENDS + end], 1u);
  for (var k = 0u; k < GENES; k++) {
    let v = select(max(row[k], 0.0), 0.0, k == 27u || (k >= 31u && k < 44u));
    atomicAdd(&stats[sums + k], u32(v * select(4096.0, 65536.0, k < 24u)));
    atomicAdd(&stats[S_PICK_SQUARE + kind * GENES + k], u32(v * v * select(4096.0, 1048576.0, k < 24u)));
  }
}
fn release_slot(i: u32) {
  cells[i].alive = 0u;
  cells[i].divide = 0.0;
  let at = atomicAdd(&free[0], 1);
  atomicStore(&free[1u + u32(at)], i32(i));
}
// Someone sucks out its fluids through a hole or bites off a piece. What the cell lost is what the other one got.
fn lose_a_piece(me: u32, cell: ptr<function, Cell>, eater: u32, prey_sort: u32) {
  var c = *cell;
  let had = vec3i(carbon(&c), nitrogen(&c), phosphorus(&c));
  let size = f32(max(body(&c), 1));
  let way = species[TABLE + eater].eat;
  let sucks = way.x > max(way.z, way.w);
  let fluid = select(0.12, 0.4, sucks);
  let pools = array<i32, 12>(c.sugar, c.starch, c.lipid, c.pyruvate, c.lactate, c.amino, c.raw, c.folded, c.packed, c.ammonium, c.phosphate, c.nucleo);
  var left = pools;
  for (var k = 0u; k < 12u; k++) { left[k] -= some(left[k], whole(f32(left[k]) * fluid)); }
  c.sugar = left[0]; c.starch = left[1]; c.lipid = left[2]; c.pyruvate = left[3]; c.lactate = left[4]; c.amino = left[5];
  c.raw = left[6]; c.folded = left[7]; c.packed = left[8]; c.ammonium = left[9]; c.phosphate = left[10]; c.nucleo = left[11];
  if (!sucks) { for (var k = 0u; k < PARTS; k++) { c.org[k] -= some(c.org[k] - 1, whole(f32(c.org[k]) * 0.15)); } }
  c.volume *= f32(max(body(&c), 1)) / size;
  c.health -= select(0.16, 0.12, sucks);
  let got = had - vec3i(carbon(&c), nitrogen(&c), phosphorus(&c));
  let lost = got / 8;
  let at = spot(c.pos);
  give(at, DEBRIS_C, lost.x); give(at, DEBRIS_N, lost.y); give(at, PHOSPHATE, lost.z);
  atomicAdd(&meals[eater * 8u], got.x - lost.x);
  atomicAdd(&meals[eater * 8u + 1u], got.y - lost.y);
  atomicAdd(&meals[eater * 8u + 2u], got.z - lost.z);
  atomicAdd(&meals[eater * 8u + 3u], i32(1u << (7u * prey_sort)));
  cells[me] = c;
}

// Gives a swallowed cell to its eater. Eating is messy: part of the prey spills into the water as scraps.
fn hand_over(c: ptr<function, Cell>, eater: u32, sorts: u32) {
  let all = vec3i(carbon(c), nitrogen(c), phosphorus(c));
  let lost = all / 4;
  let at = spot((*c).pos);
  give(at, DEBRIS_C, lost.x); give(at, DEBRIS_N, lost.y); give(at, PHOSPHATE, lost.z);
  spill(c, at);
  atomicAdd(&meals[eater * 8u], all.x - lost.x);
  atomicAdd(&meals[eater * 8u + 1u], all.y - lost.y);
  atomicAdd(&meals[eater * 8u + 2u], all.z - lost.z);
  atomicAdd(&meals[eater * 8u + 3u], i32(sorts));
}
// Whether this cell can take pieces of others at all.
fn tears(who: u32) -> bool { let way = species[TABLE + who].eat; return max(max(way.x, way.z), way.w) > 0.05; }
// How often a bacterium slips into a cell that it touches, per 1/30 s, and how often it then stays.
const SLIPS = 0.00003; const STAYS = 0.02;
// A living guest becomes a part of its host, as mitochondria and chloroplasts once did. There is no other way to
// get them. Those who breathe turn into mitochondria, light catchers into chloroplasts, and those who
// live from the nitrogen of the air into nitroplasts.
fn move_in(guest: u32, host: u32, pos: vec2f) -> bool {
  let e = TABLE + host;
  let g = species[TABLE + guest];
  if (cells[host].alive == 0u) { return false; }
  // A green guest in a cell that already lives from light is of more use for its breathing. The ancestors of
  // mitochondria may well have been bacteria that could do both.
  let breather = g.want[0].z == 0.0 && species[e].skin_light > 0.1 && species[e].want[2].x == 0.0;
  if (!breather && (g.want[2].y > 0.02 || g.skin_light > 0.1) && species[e].want[2].y == 0.0) {
    // One in three of the green bacteria keeps more of its own ways and becomes a chromatophore, as in Paulinella.
    species[e].want[2].y = 0.08;
    species[e].guest.y = select(g.guest.y, f32(pcg(cells[guest].seed ^ 0x5bd1u) % 3u == 0u), g.want[2].y <= 0.02);
  }
  else if ((g.want[2].x > 0.02 || g.want[0].z == 0.0) && species[e].want[2].x == 0.0) { species[e].want[2].x = 0.08; species[e].guest.x = g.guest.x; species[e].guest.z = 0.0; }
  else if (g.nitro > 0.1 && species[e].nitro == 0.0) { species[e].nitro = 0.3; }
  else { return false; }
  atomicAdd(&stats[S_JOINED], 1u);
  log_it(JOINED, host, cells[host].seed, cells[host].species, guest, cells[guest].seed, cells[guest].species, pos);
  return true;
}

// Two cells of different species that both have the proteins for it dock when they touch, and each hands over what it has
// plenty of: plants mostly sugar, animals ammonium. It goes straight from one to the other, so nobody else gets any of it.
fn partners(a: u32, b: u32) -> bool {
  return species[TABLE + a].pact.x > 0.05 && species[TABLE + b].pact.x > 0.05 && cells[a].species != cells[b].species;
}
fn trade_with_partner(me: u32) {
  dice = pcg(cells[me].seed ^ (P.tick * 39916801u));
  if (cells[me].rest > 0.0) { return; }
  // The first partner that it touches, from a random place in its square on.
  let at = grid_of(cells[me].pos);
  let from_ = starts[at]; let many = starts[at + 1u] - from_;
  let first = u32(roll() * f32(many));
  var who = me;
  for (var n = 0u; n < min(many, 12u); n++) {
    let other = sorted[from_ + (first + n) % many].z & ID;
    if (other == me || cells[other].alive == 0u || !partners(me, other) || cells[other].rest > 0.0) { continue; }
    let off = cells[me].pos - cells[other].pos;
    let reach = cells[me].radius + cells[other].radius + 0.5;
    if (dot(off, off) <= reach * reach) { who = other; break; }
  }
  if (who == me) { return; }
  // Whole numbers from here on, so that what leaves one cell is what reaches the other.
  let mine = vec3i(species[TABLE + me].pact.xyz * 16.0);
  let theirs = vec3i(species[TABLE + who].pact.xyz * 16.0);
  let trust = 16 - select(0, mine.z, theirs.y < 2);
  let part = min(mine.x, theirs.x) * mine.y * trust * clamp(i32(P.stride), 1, 4) * 12 / 4096;     // in 256ths
  if (part <= 0) { return; }
  var size = 1;
  for (var k = 0u; k < PARTS; k++) { size += cells[me].org[k]; }
  let sugar = (max(cells[me].sugar - size / 5, 0) * part) / 256;
  let nitro = (max(cells[me].ammonium - size / 40, 0) * part) / 256;
  let phos = (max(cells[me].phosphate - size / 20, 0) * part) / 256;
  if (sugar + nitro + phos == 0) { return; }
  cells[me].sugar -= sugar; cells[me].ammonium -= nitro; cells[me].phosphate -= phos;
  atomicAdd(&meals[who * 8u], sugar); atomicAdd(&meals[who * 8u + 1u], nitro); atomicAdd(&meals[who * 8u + 2u], phos);
  atomicAdd(&stats[S_TRADED], 1u);
}
// Parasites. They slip through the skin of a larger cell, and from then on live inside it and from what it has.
fn lodges(i: u32) -> bool { return species[TABLE + i].lodge.x > 0.25 && cells[i].host == 0u; }
fn move_inside(me: u32, host: u32) -> bool {
  let c = cells[me];
  if (cells[host].alive == 0u || cells[host].host != 0u || cells[host].rest > 0.0 || c.divide > 0.0) { return false; }
  // Walls and slime are hard to get through.
  let guard = clamp(f32(cells[host].org[WALL]) / f32(cells[host].org[MEMBRANE] + 1) * 1.5 + 0.4 * species[TABLE + host].skin.w, 0.0, 0.9);
  dice = pcg(c.seed ^ (P.tick * 49979687u));
  if (roll() > species[TABLE + me].lodge.x * (1.0 - guard)) { return false; }
  cells[me].host = host + 1u; cells[me].host_seed = cells[host].seed;
  cells[me].anchor_x = 0.0; cells[me].anchor_y = 0.0;
  for (var k = 0u; k < 3u; k++) { push[me * 3u + k] = vec4f(0.0); }
  return true;
}
// One step inside a host: is it still there, does it digest its guest, and if not, the guest asks for food.
fn stay_inside(me: u32) {
  let h = cells[me].host - 1u;
  let same = cells[h].seed == cells[me].host_seed;
  if (cells[h].alive == 0u || !(same || cells[h].parent == cells[me].host_seed)) { cells[me].host = 0u; cells[me].host_seed = 0u; return; }
  if (!same) { cells[me].host_seed = cells[h].seed; }
  dice = pcg(cells[me].seed ^ (P.tick * 83492791u));
  // Lysosomes hunt for whatever doesn't belong there. Good parasites hide from them.
  let teeth = min(f32(cells[h].org[LYSOSOMES]) / f32(cells[h].org[MEMBRANE] + 1), 1.0);
  if (roll() < P.dt * 0.03 * teeth * (1.05 - species[TABLE + me].lodge.x)) {
    var c = cells[me];
    let sort = c.species;
    let mine = species[TABLE + me].kind;
    hand_over(&c, h, 1u << (7u * select(0u, mine, mine == 1u || mine == 2u)));
    atomicAdd(&stats[S_EATEN], 1u);
    atomicAdd(&stats[S_FATES + cells[h].species * FATES + FED], 1u);
    tally(me, 1u);
    log_it(EATEN, me, c.seed, sort, h, cells[h].seed, cells[h].species, c.pos);
    release_slot(me);
    return;
  }
  atomicAdd(&meals[h * 8u + 4u], 1);
  atomicStore(&meals[h * 8u + 5u], i32(me) + 1);
}
@compute @workgroup_size(64)
fn swallow(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  // Most cells have nothing to do here, so look before fetching all of a cell.
  if (cells[id.x].alive == 0u) { return; }
  if (cells[id.x].host != 0u) { stay_inside(id.x); return; }
  if (species[TABLE + id.x].pact.x > 0.05 && ((id.x + P.tick / max(u32(P.stride), 1u)) & 3u) == 0u) { trade_with_partner(id.x); }
  let eater = eater_of(id.x);
  if (eater == 0u) { return; }
  var c = cells[id.x];
  dice = pcg(c.seed ^ (P.tick * 83492791u));
  if (is_torn(id.x) && lodges(id.x) && move_inside(id.x, eater - 1u)) { return; }
  if (is_torn(id.x) && !tears(eater - 1u)) {
    if (roll() < STAYS * P.mutation && move_in(id.x, eater - 1u, c.pos)) { hand_over(&c, eater - 1u, 0u); release_slot(id.x); }
    return;
  }
  // Scattered prey is hard to catch: below a certain density animals hardly feed (a type III response).
  // Plants don't run, so grazers find them more easily.
  let sort = species[TABLE + id.x].kind;
  let animal = sort == 1u || sort == 2u;
  let crowd = max(look(spot(c.pos), select(SCENT_PLANT, select(SCENT_GRAZER, SCENT_HUNTER, sort == 2u), animal)) - 0.25 * f32(body(&c)), 3.0) / (P.prey_smell * select(0.6, 1.0, animal));
  // A flash startles the attacker, and snap muscles jerk the body away.
  let escape = (1.0 - 0.4 * species[TABLE + id.x].spikes) * (1.0 - 0.5 * species[TABLE + id.x].glow * f32(c.flash > 0.4)) * (1.0 - 0.6 * species[TABLE + id.x].arms.w * f32(c.spark > 0.4) * (1.0 - c.rest));
  // Hunters spare what smells like their own children. Prey that copies their smell slips by.
  if (partners(id.x, eater - 1u) && !is_torn(id.x) && roll() > 0.1) { return; }
  let alike = 1.0 - clamp(abs(species[TABLE + id.x].odor - species[TABLE + eater - 1u].odor) * 12.0, 0.0, 1.0);
  let fooled = 1.0 - 0.7 * alike * f32(animal && cells[eater - 1u].species != c.species && species[TABLE + eater - 1u].cannibal < 0.5);
  // Where both are heading counts: prey that swims away often gets free, and a hunter that goes for it gets it sooner.
  let hunter = cells[eater - 1u];
  var away = c.pos - hunter.pos;
  away.x -= P.world.x * round(away.x / P.world.x);
  let apart = away / max(length(away), 0.01);
  let flees = c.thrust * max(dot(vec2f(cos(c.angle), sin(c.angle)), apart), 0.0);
  let chases = hunter.thrust * dot(vec2f(cos(hunter.angle), sin(hunter.angle)), apart);
  let chase = (1.0 - 0.6 * flees) * (1.0 + 0.5 * chases);
  if (roll() > P.grip[u32(animal)] * chase * fooled * escape * P.stride * crowd * crowd / (1.0 + crowd * crowd)) { return; }
  if (is_torn(id.x)) { lose_a_piece(id.x, &c, eater - 1u, select(select(0u, sort, animal), 3u, cells[eater - 1u].species == c.species)); return; }
  atomicAdd(&stats[S_EATEN], 1u);
  let winner = cells[eater - 1u].species;
  // What sort of prey it was, counted in one byte each.
  let prey_sort = select(select(0u, sort, animal), 3u, winner == c.species);
  // Spikes hurt the eater, which the bits above that say.
  hand_over(&c, eater - 1u, (1u << (7u * prey_sort)) + (u32(round(3.0 * species[TABLE + id.x].spikes)) << 28u));
  atomicAdd(&stats[S_FATES + winner * FATES + FED], 1u);
  tally(id.x, 1u);
  log_it(EATEN, id.x, c.seed, c.species, eater - 1u, cells[eater - 1u].seed, winner, c.pos);
  // Very rarely a swallowed cell stays alive inside and becomes part of its eater, as mitochondria
  // and chloroplasts once did.
  if (roll() < 0.002 * P.mutation) { move_in(id.x, eater - 1u, c.pos); }
  // The drawing shows the prey inside its eater.
  cells[id.x].touched = f32(eater);
  release_slot(id.x);
}

// ---- 6. the inside of a cell ----
// Amounts of each substance are tracked for each cell, and only organelles can change them.
// How well a job is done with too few of an organelle: small cells manage by diffusion, as bacteria do.
fn able(have: i32, share: f32, bf: f32) -> f32 {
  let alone = clamp(70.0 / bf, 0.02, 0.6);
  return alone + (1.0 - alone) * min(f32(have) / (bf * share), 1.3);
}
// How much of `n` a pool can really give.
fn some(pool: i32, n: i32) -> i32 { return clamp(n, 0, max(pool, 0)); }

// Starving: lysosomes digest the cell's own parts (autophagy), first those it has most of.
fn digest_self(c: ptr<function, Cell>, want: i32) {
  var most = 0u;
  var size = 0;
  for (var k = 0u; k < PARTS; k++) { if ((*c).org[k] > size) { size = (*c).org[k]; most = k; } }
  let n = clamp(want, 0, size - 1);
  (*c).org[most] -= n; (*c).lipid += n * 2; (*c).amino += n;
}

// Which part a gene switch changes right now, and how many times as much of it the cell then builds.
fn switched(w: vec4f, own: u32) -> vec2f {
  if (w.x == 0.0) { return vec2f(-1.0, 1.0); }
  let now = signals[own + min(u32(abs(w.x)) - 1u, SIGNALS - 1u)];
  if ((now > w.y) != (w.x > 0.0)) { return vec2f(-1.0, 1.0); }
  return vec2f(f32(min(u32(w.z), PARTS - 1u)), exp2(w.w));
}

// Fixes a number of atoms that leaves a pool and turns up somewhere else. Where such a number is only needed behind a
// condition, a graphics driver may work it out once for each place it goes to, and with a rounding error in between,
// one atom is lost. It can't do that with what comes out of an atomic.
fn sure(slot: u32, n: i32) -> i32 { atomicStore(&meals[slot * 8u + 7u], n); return atomicExchange(&meals[slot * 8u + 7u], 0); }

@compute @workgroup_size(64)
fn live(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  let got_c = atomicExchange(&meals[id.x * 8u], 0);
  let got_n = atomicExchange(&meals[id.x * 8u + 1u], 0);
  let got_p = atomicExchange(&meals[id.x * 8u + 2u], 0);
  let prey_sorts = u32(atomicExchange(&meals[id.x * 8u + 3u], 0));
  let lodgers = f32(atomicExchange(&meals[id.x * 8u + 4u], 0));
  let lodger = u32(atomicExchange(&meals[id.x * 8u + 5u], 0));
  var c = cells[id.x];
  let at = spot(c.pos);
  if (c.alive == 0u) {
    // The eater was itself eaten in the same step: its meal spills into the water.
    give(at, DEBRIS_C, got_c); give(at, DEBRIS_N, got_n); give(at, PHOSPHATE, got_p);
    return;
  }
  // Whoever sleeps in ice or mud stays exactly as it is.
  if ((got_c | got_n | got_p) == 0 && c.virus < 1.0 && eater_of(id.x) == 0u && c.health > 0.0 && buried(&c)) { return; }
  dice = pcg(c.seed ^ (P.tick * 668265263u));
  // What partners and hosts give is ready to use. Prey has to be digested first.
  if (prey_sorts == 0u) { c.sugar += got_c; c.ammonium += got_n; c.phosphate += got_p; }
  else { c.gut_c += got_c; c.gut_n += got_n; c.gut_p += got_p; }
  c.lodgers = mix(c.lodgers, lodgers, min(0.1 * P.stride, 1.0));
  if (got_c > 0 && prey_sorts != 0u) { c.meals += 1.0; }     // meals in its life
  // Spikes of its prey hurt, but alone they don't kill.
  c.health = max(c.health - 0.05 * f32(prey_sorts >> 28u), min(c.health, 0.2));
  // What it takes in during this step: see food_a.
  var ate_a = vec4f(0.0);
  var ate_b = vec4f(0.0);
  if (got_c > 0) {
    ate_b = vec4f((vec4u(prey_sorts) >> vec4u(0u, 7u, 14u, 21u)) & vec4u(127u));
    ate_b *= f32(got_c) / max(dot(ate_b, vec4f(1.0)), 1.0);
  }
  let sp = species[TABLE + id.x];
  // Chemistry runs faster in warm water and slower in the cold.
  let here = ground[patch_of(c.pos)];
  let warmth = clamp(look(at, HEAT) / 1000.0, 0.2, 2.5);
  // The weight of the water above squeezes proteins out of shape. Those made for the deep are too loose further up.
  let press = clamp(depth_of(c.pos.y) - 0.7, 0.0, 1.0);
  let squeezed = clamp(press - sp.sea.y - 0.25, 0.0, 1.0);
  let loose_ = clamp(sp.sea.y - press - 0.4, 0.0, 1.0);
  let dt = P.dt * warmth * (1.0 - 0.6 * squeezed - 0.4 * loose_);
  let own = id.x * SIGNALS;
  // Every kind of life is made for some warmth. Helper proteins widen the range, but cost energy.
  let off = warmth - sp.warm;
  // Soft membranes stay supple in the cold, stiff ones and those of archaea hold together in the heat.
  let range = select(0.3 * sp.skin.x - 0.12 * sp.skin.y - 0.2 * sp.ether, 0.25 * sp.skin.y + 0.6 * sp.ether - 0.15 * sp.skin.x, off > 0.0);
  c.stress = sign(off) * max(abs(off) - max(0.3 + 0.35 * sp.helper + range, 0.1), 0.0);
  let heat = max(c.stress, 0.0);
  let cold = max(-c.stress, 0.0);
  let animal = sp.kind == 1u || sp.kind == 2u;
  // Between plants (0) and animals (1): who hunts pays for it, smells like it and needs more room, step by step.
  let meat = select(0.0, diet(sp.taste).y, animal);
  let hunts = meat > 0.5;
  let act_a = unpack4x8snorm(c.acts.x);
  let act_b = unpack4x8snorm(c.acts.y);
  let bf = f32(max(body(&c), 1));
  let atp_max = bf;
  let power = c.atp / (c.atp + 0.15 * atp_max);          // pumps and builders slow down without energy
  let hungry = clamp(1.0 - c.atp / atp_max, 0.0, 1.0);
  let awake = 1.0 - c.rest;
  let pace = select(1.0, 0.05, c.rest > 0.0);
  var spent = 0.0;
  // Skin compared with what is inside: small cells have more of it.
  // Cold makes it stiff, and then less gets through.
  let skin = c.radius * (0.5 + 4.0 * f32(c.org[MEMBRANE]) / bf) * (1.0 - min(cold, 0.7)) * (1.0 + 0.12 * sp.form.x + 0.18 * sp.form.y)
    * (1.0 + dot(sp.skin, vec4f(0.1, -0.12, -0.15, -0.08)) - 0.15 * sp.ether);
  let vol = max(c.volume, 1.0);

  // Ions leak through the membrane down their gradients. Pumps push them back: 3 sodium out, 2 potassium in.
  let na_out = look(at, SALT) / PATCH_VOLUME; let k_out = look(at, POTASSIUM) / PATCH_VOLUME;
  let leak = 0.05 * bf * pace * (1.0 + 0.3 * sp.skin.x) * (1.0 - 0.6 * sp.ether);
  c.na += take(at, SALT, whole(dt * leak * max(na_out - f32(c.na) / vol, 0.0)));
  let out_k = some(c.k, whole(dt * leak * max(f32(c.k) / vol - k_out, 0.0)));
  c.k -= out_k;
  give(at, POTASSIUM, out_k);
  let na_in = f32(c.na) / vol;
  var turns = whole(dt * 0.35 * f32(c.org[PUMPS]) * power * na_in / (na_in + 0.08) * clamp(1.6 - f32(c.k) / (0.4 * bf), 0.0, 1.0));
  turns = min(turns, c.na / 3);
  if (turns > 0) {
    c.na -= turns * 3; give(at, SALT, turns * 3);
    c.k += take(at, POTASSIUM, turns * 2);
    spent += f32(turns);
  }
  // The unequal ions make a voltage across the membrane (Goldman equation).
  let volts = 25.2 * log((k_out + 0.04 * na_out + 0.001) / (f32(c.k) / vol + 0.04 * f32(c.na) / vol + 0.001));
  c.voltage = mix(c.voltage, volts, min(0.2 * P.stride, 1.0));
  let drive = clamp(-c.voltage / 50.0, 0.15, 1.3);

  // Osmosis: water flows to the saltier side. A wall pushes back, a contractile vacuole pumps water out.
  let small = f32(c.sugar + c.pyruvate + c.lactate + c.amino + c.ammonium + c.phosphate + c.nucleo);
  let salty_out = na_out + k_out + 0.4 * look(at, SUGAR) / PATCH_VOLUME;
  let salty_own = (f32(c.na + c.k) + 0.4 * small + 0.2 * bf) / vol;
  // In salty water some fill up with harmless substances that hold the water back, which takes energy.
  let brined = sp.sea.x * max(salty_out - salty_own, 0.0);
  let salty_in = salty_own + 0.9 * brined;
  spent += dt * pace * bf * 0.012 * min(brined, 3.0);
  let swell = c.volume / bf;
  let turgor = 6.0 * f32(c.org[WALL]) / bf * max(swell - 1.0, 0.0);
  c.volume += dt * 0.6 * bf * pace * (salty_in - salty_out - turgor);
  let squeeze = dt * 7.0 * (1.0 + 0.7 * sp.kinds[2].y) * f32(c.org[CONTRACTILE]) * power * clamp((swell - 0.98) * 5.0, 0.0, 1.0);
  c.volume -= squeeze;
  spent += squeeze * 0.12 * (1.0 + 0.6 * sp.kinds[2].y);
  c.volume = clamp(c.volume, bf * 0.5, bf * 2.0);
  if (swell > 1.45 && c.rest == 0.0) { c.health -= dt * 0.25 * (swell - 1.45); }     // about to burst
  if (swell < 0.72 && c.rest == 0.0) { c.health -= dt * 0.12 * (0.72 - swell); }     // cause of death: dried out by salt

  // Oxygen and carbon dioxide seep through the membrane by themselves.
  let o_diff = look(at, OXYGEN) / PATCH_VOLUME - f32(c.o2) / vol;
  let seep = dt * 1.6 * bf;
  if (o_diff > 0.0) { c.o2 += take(at, OXYGEN, whole(seep * o_diff)); } else { let out_o2 = some(c.o2, whole(-seep * o_diff)); c.o2 -= out_o2; give(at, OXYGEN, out_o2); }
  let c_diff = look(at, CO2) / PATCH_VOLUME - f32(c.co2) / vol;
  if (c_diff > 0.0) { c.co2 += take(at, CO2, whole(seep * c_diff)); } else { let out_co2 = some(c.co2, whole(-seep * c_diff)); c.co2 -= out_co2; give(at, CO2, out_co2); }

  // Carrier proteins bring in sugar, ammonium and phosphate. The voltage drives them.
  // The shell of a cyst keeps food out, and shades what catches light. So a cyst lives on what it has, and not for ever.
  // Inside a host little of the sea comes in. And who is made for living in others has lost much of what it takes outside.
  let inside = f32(c.host != 0u);
  let open = (1.0 - 0.9 * c.rest) * (1.0 - 0.7 * inside) * (1.0 - 0.6 * sp.lodge.x * (1.0 - inside));
  // Around a large cell that only drifts, poor water is soon used up. Swimmers keep reaching fresh water.
  let stir = min(12.0 * c.thrust * sqrt((f32(c.org[FLAGELLA]) + 0.5 * f32(c.org[CILIA])) / bf), 1.0);
  let thin = 1.0 / (1.0 - 0.7 * min(bf / 260.0, 1.0) * (1.0 - stir));
  // Some hoard nitrogen for bad times.
  let hoard = 1.0 + 3.0 * sp.kinds[2].w;
  let sug = look(at, SUGAR); let nit = look(at, NITROGEN); let pho = look(at, PHOSPHATE);
  // Thorough carriers still find something in poor water, but are slow in rich water.
  let calm = 1.0 / (1.0 + 3.0 * sp.kinds[4].x); let hands = 1.0 - 0.45 * sp.kinds[4].x;
  let sipped = take(at, SUGAR, whole(dt * 14.0 * hands * skin * drive * open * sug / (40.0 * calm + sug) * clamp(1.0 - f32(c.sugar) / (0.7 * bf), 0.0, 1.0)));
  c.sugar += sipped;
  ate_a.z = f32(sipped);
  c.ammonium += take(at, NITROGEN, whole(dt * 20.0 * hands * skin * drive * nit / (12.0 * thin * calm + nit) * clamp(1.0 - f32(c.ammonium) / (0.15 * hoard * bf), 0.0, 1.0)));
  // Nitrate feeds everyone but animals, too, but it takes energy to turn it back into ammonium. Its oxygen is left over.
  let salts = look(at, NITRATE);
  if (!animal || c.org[CHLOROPLASTS] > 0) {
    let got = take(at, NITRATE, whole(dt * 14.0 * hands * skin * drive * salts / (14.0 * thin * calm + salts) * clamp(1.0 - f32(c.ammonium) / (0.1 * hoard * bf), 0.0, 1.0)));
    c.ammonium += got; c.o2 += got; spent += f32(got) * 0.8;
  }
  let ferr = look(at, IRON);
  c.iron += take(at, IRON, whole(dt * 1.5 * skin * drive * ferr / (3.0 * thin + ferr) * clamp(1.0 - f32(c.iron) / (0.015 * bf), 0.0, 1.0)));
  // Nitroplasts turn nitrogen from the air into ammonium. That costs much energy, so they only work when it is scarce.
  // Oxygen breaks their enzyme. Large cells with a nucleus shield it better.
  if (sp.nitro > 0.02) {
    let fixed = take(air(), NITROGEN, whole(dt * 0.034 * bf * sp.nitro * power / (1.0 + 5.0 * f32(c.o2) / vol * (1.0 - 0.6 * f32(c.org[NUCLEUS] > 0))) * clamp(1.0 - f32(c.ammonium) / (0.08 * bf), 0.0, 1.0)));
    c.ammonium += fixed; spent += f32(fixed) * 2.0 + dt * pace * bf * 0.002 * sp.nitro;
  }
  // Glass walls take silica, and give back what is too much.
  let glass_need = i32(0.5 * wall_kinds(sp.walls).w * f32(c.org[WALL]));
  if (c.glass < glass_need) { let sil = look(at, SILICA); c.glass += take(at, SILICA, min(whole(dt * 3.0 * skin * open * sil / (6.0 * thin + sil)), glass_need - c.glass)); }
  else if (c.glass > glass_need + 2) { let off_ = some(c.glass, whole(dt * 0.1 * f32(c.glass - glass_need))); c.glass -= off_; give(at, SILICA, off_); }
  c.phosphate += take(at, PHOSPHATE, whole(dt * 5.0 * hands * skin * drive * pho / (5.0 * thin * calm + pho) * clamp(1.0 - f32(c.phosphate) / (0.12 * bf), 0.0, 1.0)));

  // What others leave when they ferment is food for those who can breathe. Everyone finds a little use for it.
  let broth = look(at, BROTH);
  let drunk = take(at, BROTH, whole(dt * (1.0 + 9.0 * sp.leftover) * skin * open * broth / (30.0 + broth) * clamp(1.0 - f32(c.pyruvate) / (0.12 * bf), 0.0, 1.0)));
  c.pyruvate += drunk;
  ate_a.w += f32(drunk);

  // Methane is food for those who have the enzyme for it, but only together with oxygen.
  var gassy = 0.0;
  if (sp.bond.y > 0.02) {
    let gas = look(at, METHANE);
    gassy = 12.0 * sp.bond.y * skin * gas / (8.0 + gas) * f32(c.o2) / (f32(c.o2) + 0.1 * vol);
    let got = take(at, METHANE, whole(dt * gassy * open * clamp(1.0 - f32(c.sugar) / (0.7 * bf), 0.0, 1.0)));
    c.sugar += got; ate_a.y += f32(got);
  }

  // Chloroplasts: light + carbon dioxide make sugar and oxygen. A surplus is packed as starch.
  // Crowded plants shade each other.
  let depth = c.pos.y / P.world.y;
  let shining = P.day * shade_of(here) * rays_at(c.pos / P.world, P.time);
  let light = shining * caught(depth, rosy(sp.hue)) * (1.0 - 0.3 * sp.coat.z) / (1.0 + max(look(at, SCENT_PLANT) - select(0.0, 0.25 * bf, sp.kind == 0u), 0.0) / P.shade);
  c.light = light;
  // A plain membrane catches only what falls on the outside, which is little for a large cell.
  // The stacked membranes in chloroplasts fill the whole body.
  let outside = min(f32(c.org[MEMBRANE]), 0.4 * bf) * min(sqrt(130.0 / bf), 1.0);
  let green = f32(c.org[CHLOROPLASTS]) + sp.skin_light * outside;
  // Who lives from light shades others and is crowded like a plant, even if it can swallow, too.
  let leafy = clamp(green / (0.12 * bf), 0.0, 1.0);
  let fauna = animal && leafy < 0.4;
  // Chloroplasts need a little iron. The other way to live is from the sulfide that comes out of vents.
  let sulfide = look(at, SULFIDE);
  let by_vent = sp.skin_vent * outside * sulfide / (sulfide + 60.0);
  // Two more ways to live from a chemical: with oxygen, ammonium becomes nitrate, or dissolved iron becomes rust.
  let airy = f32(c.o2) / vol / (0.1 + f32(c.o2) / vol);
  let by_salt = 0.75 * sp.bond.z * outside * airy * nit / (nit + 50.0);
  let by_iron = 1.0 * sp.bond.w * outside * airy * ferr / (ferr + 6.0);
  let by_stone = by_vent + by_salt + by_iron;
  // Chromatophores make more of dim light, but bright light is wasted on them.
  let caught_light = green * light + f32(c.org[CHLOROPLASTS]) * sp.guest.y * (1.1 * light / (0.35 + light) - light);
  let work = caught_light * (0.4 + 0.6 * min(f32(c.iron) / (0.006 * bf), 1.0)) + by_stone;
  let co2 = f32(c.co2) / vol;
  let full = clamp(f32(c.sugar + c.starch) / (bf * 0.9 + 4.0 * f32(c.org[STORAGE_VACUOLE])), 0.0, 1.0);
  // The enzyme that catches carbon dioxide is quick and sloppy, or slow and exact.
  let fixed = 1.7 * (1.0 - 0.3 * sp.kinds[4].y) * work * co2 / (0.12 * (1.0 - 0.75 * sp.kinds[4].y) + co2);
  let made = some(c.co2, whole(dt * fixed * open * (1.0 - full * full)));
  c.co2 -= made;
  c.sugar += made; c.o2 += made;
  if (by_vent > 0.0) { let eaten = take(at, SULFIDE, whole(f32(made) * 0.9 * by_vent / work)); }
  if (by_salt > 0.0) { let turned = take(at, NITROGEN, min(whole(f32(made) * 0.3 * by_salt / work), c.o2)); c.o2 -= turned; give(at, NITRATE, turned); }
  if (by_iron > 0.0) { give(at, RUST, take(at, IRON, whole(f32(made) * 0.05 * by_iron / work))); }
  ate_a.x = f32(made) * caught_light / max(work, 1e-6);
  ate_a.y += f32(made) - ate_a.x;
  if (green + by_stone > 0.0) { let out_sugar = some(c.sugar, whole(dt * 0.4 * (f32(c.sugar) - 0.45 * bf))); c.sugar -= out_sugar; c.starch += out_sugar; }
  if (f32(c.sugar) < 0.2 * bf) { let out_starch = some(c.starch, whole(dt * 0.25 * bf)); c.starch -= out_starch; c.sugar += out_starch; }

  // Food vacuoles take in scraps. Lysosomes break food into sugar, fat and amino acids.
  let lyso = f32(c.org[LYSOSOMES]);
  let deb = look(at, DEBRIS_C);
  // A cell on a stalk whirls water past itself and filters it.
  let whirl = 1.0 + 2.5 * sp.coat.w * f32(c.anchor_y > 0.0) * min(f32(c.org[CILIA]) / bf * 40.0, 1.0);
  // Flakes of rust clog the filter.
  let clear = 1.0 / (1.0 + 0.5 * (whirl - 1.0) * look(at, RUST) / 20.0);
  let bite = take(at, DEBRIS_C, whole(dt * 1.2 * whirl * clear * open * f32(min(c.org[LYSOSOMES], c.org[FOOD_VACUOLES] * 2)) * deb / (110.0 + deb) * clamp(1.0 - f32(c.gut_c) / bf, 0.0, 1.0)));
  c.gut_c += bite;
  ate_a.w += f32(bite);
  // Those with enzymes for cellulose or chitin also get at the fibers of dead walls.
  let fibers = look(at, FIBER);
  let chewed = take(at, FIBER, whole(dt * 0.8 * open * max(sp.cut.x, sp.cut.z) * (f32(min(c.org[LYSOSOMES], c.org[FOOD_VACUOLES] * 2)) + 0.4 * bf * sp.outside) * fibers / (60.0 + fibers) * clamp(1.0 - f32(c.gut_c) / bf, 0.0, 1.0)));
  c.gut_c += chewed; ate_a.w += f32(chewed);
  c.gut_n += take(at, DEBRIS_N, whole(f32(bite) * look(at, DEBRIS_N) / max(deb, 1.0)));
  // Fungi send their enzymes out and drink what these dissolve. Others nearby get some of it, too.
  if (sp.outside > 0.02) {
    let near = look(at, DEBRIS_C);
    let loose = take(at, DEBRIS_C, whole(dt * 0.9 * bf * sp.outside * open * power * near / (70.0 + near) * clamp(1.0 - f32(c.sugar) / (0.7 * bf), 0.0, 1.0)));
    let loose_n = take(at, DEBRIS_N, whole(f32(loose) * look(at, DEBRIS_N) / max(near, 1.0)));
    give(at, SUGAR, loose / 4); c.sugar += loose - loose / 4;
    c.ammonium += loose_n;
    ate_a.w += f32(loose - loose / 4);
    spent += f32(loose) * 0.03 + dt * pace * bf * 0.003 * sp.outside;
  }
  // Enzymes made for protein or fat are quicker with flesh, and get more out of it.
  let flesh = clamp(3.0 * f32(c.gut_n) / f32(max(c.gut_c, 1)), 0.0, 1.0);
  let melt = some(c.gut_c, whole(dt * 1.6 * (lyso + 0.1 * bf * sp.outside * f32(chewed > 0)) * (1.0 + 0.6 * sp.kinds[4].z * (2.0 * flesh - 0.6)) * (0.3 + 0.7 * power)));
  c.gut_c -= melt;
  let melt_n = min(some(c.gut_n, whole(f32(melt) * f32(c.gut_n) / f32(max(c.gut_c + melt, 1)) + 0.02)), melt);
  c.gut_n -= melt_n;
  if (melt > 0 || melt_n > 0) {
    c.amino += melt_n;
    let fat = i32(f32(melt - melt_n) * (0.3 + 0.3 * sp.kinds[4].w));
    c.atp += f32(fat) * 0.5 * sp.kinds[4].w;
    c.lipid += fat; c.sugar += melt - melt_n - fat;
    spent += f32(melt) * 0.02;
  }
  if (c.gut_c == 0) { c.ammonium += c.gut_n; c.gut_n = 0; }
  let out_gut_p = some(c.gut_p, whole(f32(c.gut_p) * dt * 0.4));
  c.gut_p -= out_gut_p;
  c.phosphate += out_gut_p;

  // It remembers for some minutes what it lived from. Full bytes make room by halving all of them, so the shares stay.
  if (c.rest == 0.0 || got_c > 0) {
    let fade = exp(-P.dt / 90.0);
    let lot = vec4f(roll());
    var mem_a = unpack4x8unorm(c.food_a) * 255.0 * fade + ate_a * 100.0 / bf;
    var mem_b = unpack4x8unorm(c.food_b) * 255.0 * fade + ate_b * 100.0 / bf;
    let top = max(max(max(mem_a.x, mem_a.y), max(mem_a.z, mem_a.w)), max(max(mem_b.x, mem_b.y), max(mem_b.z, mem_b.w)));
    let fit = min(250.0 / max(top, 1.0), 1.0);
    c.food_a = pack4x8unorm(floor(mem_a * fit + lot) / 255.0);
    c.food_b = pack4x8unorm(floor(mem_b * fit + lot) / 255.0);
  }

  // Energy. Glycolysis in the cell fluid splits sugar without oxygen and gains a little.
  let need = hungry * pace + 0.02;
  let split = some(c.sugar, whole(dt * 0.14 * bf * need * clamp(1.3 - f32(c.pyruvate) / (0.1 * bf), 0.0, 1.0)));
  c.sugar -= split;
  c.pyruvate += split; c.atp += f32(split);
  // Fat becomes fuel in the peroxisomes when sugar is short.
  if (f32(c.sugar) < 0.1 * bf) { let out_lipid = some(c.lipid, whole(dt * (0.01 * bf + 1.2 * f32(c.org[PEROXISOMES])) * need)); c.lipid -= out_lipid; c.pyruvate += out_lipid; c.atp += f32(out_lipid) * sp.kinds[2].z; }
  // Mitochondria burn pyruvate with oxygen. Cells without them breathe slowly through the membrane.
  let oxy = f32(c.o2) / vol;
  // Sulfide chokes mitochondria. Life at the vents has learned to live with it.
  // Hydrogenosomes and mitosomes were mitochondria once, but no longer breathe.
  let changed = min(sp.guest.x + sp.guest.z, 1.0);
  let stoves = f32(c.org[MITOCHONDRIA]) * (1.0 - changed);
  let breath = (1.0 - 0.6 * (1.0 - min(sp.skin_vent, 1.0)) * sulfide / (sulfide + 400.0)) * (stoves + 0.2 * outside * (1.0 - min(stoves / (0.1 * bf), 1.0)));
  // They are fast and wasteful, or slow and thrifty.
  let thrift = sp.kinds[2].x * f32(stoves > 0.0);
  let burn = min(whole(dt * 1.1 * (1.0 - 0.4 * thrift) * breath * need * oxy / (0.08 + oxy)), min(c.pyruvate, c.o2));
  c.pyruvate -= burn; c.o2 -= burn; c.co2 += burn;
  c.atp += f32(burn) * (4.2 + 1.3 * thrift);
  // Hydrogenosomes get energy out of food without any oxygen, which even poisons them. What is left goes into the water.
  if (sp.guest.x > 0.02 && sp.guest.z < 0.5) {
    let split_up = some(c.pyruvate, whole(dt * 0.9 * f32(c.org[MITOCHONDRIA]) * sp.guest.x * need / (1.0 + 12.0 * oxy)));
    c.pyruvate -= split_up; give(at, BROTH, split_up);
    c.atp += f32(split_up) * 2.0;
  }
  // Where oxygen is missing, some breathe nitrate, which goes into the air as nitrogen, or sulfate, which leaves sulfide.
  let odd = sp.kinds[3];
  let choking = 1.0 - min(oxy / 0.12, 1.0);
  if (odd.x + odd.y > 0.02 && choking > 0.0) {
    let with_n = odd.x * salts / (salts + 6.0);
    let aired = some(c.pyruvate, whole(dt * 0.35 * bf * need * choking * (with_n + 0.7 * odd.y)));
    let part_n = with_n / max(with_n + 0.7 * odd.y, 1e-4);
    c.atp += f32(aired) * mix(1.5, 2.6, part_n);
    let lost = take(at, NITRATE, min(whole(f32(aired) * 0.15 * part_n), aired));
    give(air(), NITROGEN, lost); c.co2 += lost;
    c.pyruvate -= aired; give(at, BROTH, aired - lost);
    give(at, SULFIDE, whole(f32(aired) * 0.3 * (1.0 - part_n)));
  }
  // Without oxygen, pyruvate ferments to acid, which leaves the cell. Into alcohol it goes faster, and into gas it
  // gives more, but only as long as others take away what is left.
  // Some archaea turn acids into methane. That gives little, but nobody else can do it, and oxygen harms them.
  if (sp.guest.w > 0.02) {
    let gas = some(c.pyruvate, whole(dt * 0.4 * bf * sp.guest.w * need / (1.0 + 25.0 * oxy)));
    c.pyruvate -= gas; give(at, METHANE, gas);
    c.atp += f32(gas) * 1.9;
    c.health -= dt * 0.03 * sp.guest.w * clamp(oxy - 0.2, 0.0, 0.5);   // cause of death: poison
  }
  let stale = broth / PATCH_VOLUME;
  if (oxy < 0.06 || f32(c.pyruvate) > 0.15 * bf) { let f = some(c.pyruvate, whole(dt * 0.05 * bf * (1.0 + 0.8 * odd.z))); c.pyruvate -= f; c.lactate += f; c.atp += f32(f) * (0.5 + 0.7 * odd.w / (1.0 + 12.0 * stale)); }
  let acid = some(c.lactate, whole(dt * 0.3 * f32(c.lactate)));
  c.lactate -= acid;
  give(at, BROTH, acid);
  // Too much of it harms everyone who isn't made for it.
  c.health -= dt * 0.03 * clamp(stale - 0.8, 0.0, 2.0) * (1.0 - 0.9 * max(odd.z, sp.leftover)) * (1.0 - 0.8 * c.rest);   // cause of death: acid

  // Breathing leaves peroxide behind. Peroxisomes destroy it before it does damage.
  c.peroxide += f32(burn) * 0.04 * (1.0 - 0.6 * thrift);
  c.peroxide -= dt * c.peroxide * (0.05 + 40.0 * f32(c.org[PEROXISOMES]) / bf);
  let poison = c.peroxide / bf;
  if (poison > 0.03) { c.health -= dt * min(poison - 0.03, 0.1) * 0.4; }
  // The harsh light at the surface burns. A cell wall, a shell and sunscreen keep most of it out.
  // A spore outlasts almost anything.
  let tough = c.rest * sp.kinds[5].x;
  let burnt = (1.0 - inside) * burns(c.pos, f32(c.org[WALL]) / bf, c.rest + 4.0 * tough + 4.0 * f32(c.shell) / bf + sp.coat.z);
  c.health -= dt * 0.02 * burnt;   // cause of death: sunburn
  c.health -= dt * (1.0 - 0.85 * tough) * (0.25 * max(heat - 0.1, 0.0) + 0.1 * max(cold - 0.15, 0.0));   // cause of death: heat or cold
  // Harsh light and peroxide break DNA. Mending it costs energy, and what stays broken is copied wrongly.
  // More genes mean more that can break. A nucleus keeps most harm away, so only cells with one can carry many.
  let genome = genome_of(sp.want, sp.kinds, sp.ill.w);
  // Many nuclei hold spare copies of every gene.
  let at_risk = f32(genome) / 24.0 * (1.0 - 0.5 * sp.kinds[1].w) * (1.0 - 0.7 * min(f32(c.org[NUCLEUS]) / (0.06 * bf), 1.0));
  // The rays of ore break it, too. Dark pigment catches them, and some cells live from that, as fungi in Chernobyl do.
  let rays = f32(stuff(ground[patch_of(c.pos)]) == RAYS) * (0.15 + P.reactor);
  c.harm += dt * at_risk * 0.02 * rays * (1.0 - 0.8 * sp.coat.z);
  c.atp += dt * bf * 0.06 * rays * sp.coat.z * (1.0 - c.rest);
  c.harm += dt * at_risk * (0.025 * burnt + 0.4 * max(poison - 0.025, 0.0));
  let mend = min(c.harm, dt * pace * power * (0.004 + 0.05 * sp.repair));
  c.harm = min(c.harm - mend, 2.0);
  spent += mend * bf * 0.3 + dt * pace * bf * (0.001 * sp.repair + 0.002 * sp.helper);
  c.health -= dt * 0.05 * max(c.harm - 1.0, 0.0);   // cause of death: broken DNA

  // Venom of others comes in, less through a wall, and works weaker in a large body. Antidote takes it apart.
  let hurt = hurt_of(id.x) * (1.0 - 0.6 * clamp((f32(c.org[WALL]) * 12.0 + f32(c.shell) * 6.0) / bf, 0.0, 1.0)) * (1.0 - 0.9 * c.rest) * (1.0 - 0.9 * sp.arms.z) * (1.0 - 0.5 * sp.skin.z) * (1.0 - 0.3 * sp.skin.w);
  c.venom = min((c.venom + P.dt * 0.5 * hurt * min(sqrt(400.0 / bf), 2.0)) * exp(-P.dt * (0.4 + 0.6 * sp.arms.z)), 1.5);
  c.health -= P.dt * 0.12 * max(c.venom - 0.15, 0.0);   // cause of death: poison
  // Some poisons make holes. What leaks out feeds whoever is near. A second membrane and a wall keep them out.
  let holes = holes_of(id.x) * (1.0 - 0.7 * sp.skin.z) * (1.0 - 0.6 * clamp(f32(c.org[WALL]) * 8.0 / bf, 0.0, 1.0)) * (1.0 - 0.8 * c.rest);
  if (holes > 0.02) {
    let part = P.dt * 0.35 * holes;
    let leak_s = some(c.sugar, whole(f32(c.sugar) * part)); let leak_a = some(c.amino, whole(f32(c.amino) * part)); let leak_l = some(c.lipid, whole(f32(c.lipid) * part));
    let out_s = sure(id.x, leak_s); let out_a = sure(id.x, leak_a); let out_l = sure(id.x, leak_l);
    c.sugar -= out_s; c.amino -= out_a; c.lipid -= out_l;
    give(at, SUGAR, out_s); give(at, DEBRIS_C, out_a + out_l); give(at, DEBRIS_N, out_a);
    c.health -= P.dt * 0.1 * holes;   // cause of death: poison
    c.venom = max(c.venom, 0.25 * holes);
  }
  // An alarm lets calcium flood the cell: when someone tries to swallow it, when darts hit it, when a hunter
  // bumps into a stranger, or when its network wants to.
  let alarm = awake > 0.0 && c.atp > 0.1 * atp_max && (eater_of(id.x) != 0u || hurt > 0.1 || (hunts && sp.arms.x > 0.05 && c.touched > 0.05 && c.kin <= 0.0) || fires(act_a.w));
  c.spark = select(c.spark * exp(-2.5 * P.dt), 1.0, alarm);
  if (c.spark > 0.5) {
    // Darts are made of protein, which stays behind in the water.
    let shot = some(c.packed, whole(P.dt * 0.015 * bf * sp.arms.x));
    c.packed -= shot;
    give(at, DEBRIS_C, shot); give(at, DEBRIS_N, shot);
    spent += P.dt * bf * 0.02 * (sp.arms.w + sp.glow);
  }
  // Weapons and defences are paid for every second, whether they are used or not. Staying alive costs 0.045 on this scale.
  spent += dt * pace * bf * (dot(sp.arms, vec4f(0.005, 0.006, 0.003, 0.003)) + 0.0015 * sp.glow);
  // Whoever brews venom without an antidote poisons itself a little.
  c.health -= dt * pace * 0.004 * max(sp.arms.y - sp.arms.z - 0.2, 0.0);

  spent += dt * pace * bf * (0.001 * (sp.form.x + sp.form.y) + 0.002 * (sp.coat.y + sp.coat.z + sp.coat.w) + 0.004 * sp.spikes);
  // Salt, pressure, alarm, slime and hiding from a host.
  spent += dt * pace * bf * (dot(sp.sea, vec4f(0.001, 0.001, 0.001, 0.003)) + 0.003 * sp.lodge.x + 0.002 * sp.lodge.y);
  // Lasting long takes constant repair, and living fast is cheap.
  spent += dt * pace * bf * 0.0025 * log2(max(sp.life, 60.0) / 300.0);

  // Enzymes, tools and better skins all cost energy. A mesh is the cheapest wall, and glass needs little, too.
  let wall_cost = dot(wall_kinds(sp.walls), vec4f(0.012, 0.0, 0.016, 0.004)) * f32(c.org[WALL]);
  spent += dt * pace * (wall_cost + bf * (0.002 * dot(sp.cut, vec4f(1.0)) + dot(sp.eat, vec4f(0.004, 0.006, 0.004, 0.002)) + dot(sp.skin, vec4f(0.0006, 0.0012, 0.003, 0.004)) + 0.003 * sp.ether));

  // Second versions of parts have their price, too. Every link of the brain costs a little.
  let k0 = sp.kinds[0]; let k1 = sp.kinds[1]; let k5 = sp.kinds[5]; let k6 = sp.kinds[6];
  spent += dt * pace * bf * (0.0012 * (sp.kinds[2].z + sp.kinds[2].w + odd.z + odd.w + k6.z) + 0.0015 * (k1.x + k1.y + sp.kinds[4].z + sp.kinds[4].w + k5.x) + 0.001 * (k5.y + k6.x + k6.y + odd.x + odd.y + sp.leftover) + 0.002 * k6.z);
  spent += dt * pace * bf * (0.003 * sp.ill.y + 0.0005 * sp.bond.x + 0.001 * dot(sp.bond.yzw, vec3f(1.0)) + 0.001 * sp.guest.w + 0.0006 * dot(sp.pact.xyz, vec3f(1.0)) + 0.0015 * sp.guest.y * f32(c.org[CHLOROPLASTS] > 0));
  spent += dt * pace * 0.002 * (128.0 - 16.0 * floor(6.8 * k5.w));

  // Much carbon dioxide makes water sour. Pumps fight the acid, chalk dissolves in it, and too much of it kills.
  // Much ammonium poisons, because it takes the voltage from the membrane. Whoever lives from it is used to it.
  c.health -= dt * 0.03 * clamp(nit / 450.0 - 1.0, 0.0, 1.5) * (1.0 - 0.9 * sp.bond.z) * (1.0 - 0.8 * c.rest);   // cause of death: poison
  let sour = sourness(at) * (1.0 - 0.5 * sp.ether) * (1.0 - 0.85 * tough);
  let gone = some(c.shell, whole(dt * 0.01 * sour * f32(c.shell)));
  c.shell -= gone; c.co2 += gone;
  spent += dt * pace * bf * 0.006 * sour;
  c.health -= dt * 0.02 * max(sour - 1.0, 0.0);   // cause of death: acid

  if (awake > 0.0 && c.atp > 0.12 * atp_max && c.divide <= 0.0) {
    // Chalk grows from carbon dioxide until the shell is as thick as the genes ask for.
    let chalk = some(c.co2, whole(dt * 0.02 * bf * clamp(sp.coat.x - 5.0 * f32(c.shell) / bf, 0.0, 1.0) * (1.0 - 0.8 * min(sour, 1.0))));
    c.co2 -= chalk; c.shell += chalk; spent += f32(chalk) * 0.5;
    // Smooth ER turns sugar into lipids for membranes and stores.
    let fatty = clamp(1.0 - f32(c.lipid) / (0.45 * bf * (1.0 + 0.8 * sp.kinds[2].z) + 3.0 * f32(c.org[STORAGE_VACUOLE])), 0.0, 1.0);
    let lip = some(c.sugar, whole(dt * 0.16 * bf * able(c.org[SMOOTH_ER], 0.05, bf) * fatty * f32(c.sugar) / (f32(c.sugar) + 0.1 * bf)));
    c.sugar -= lip;
    c.lipid += lip; spent += f32(lip) * 0.15;
    // Sugar and ammonium become amino acids; with phosphate these become nucleotides.
    let aa = min(whole(dt * 0.1 * bf * clamp(1.2 - f32(c.amino) / (0.15 * bf), 0.0, 1.0)), min(c.sugar, c.ammonium));
    c.sugar -= aa; c.ammonium -= aa; c.amino += aa; spent += f32(aa) * 0.4;
    let nt = min(whole(dt * 0.02 * bf * clamp(1.2 - f32(c.nucleo) / (0.08 * bf), 0.0, 1.0)), min(c.amino, c.phosphate));
    c.amino -= nt; c.phosphate -= nt; c.nucleo += nt; spent += f32(nt) * 0.3;

    // DNA to RNA: genes in the nucleus are copied to messengers, which wear out again.
    var slow = clamp(1.4 - bf / sp.size, 0.0, 1.0) * clamp(1.0 + 0.6 * act_b.y, 0.4, 1.6);
    // Animals grow slower where their own kind is crowded.
    if (animal) { slow /= 1.0 + max(mix(look(at, SCENT_GRAZER), look(at, SCENT_HUNTER), meat) - bf * 0.2, 0.0) / mix(P.crowd.x, P.crowd.y, meat); }
    let tr = some(c.nucleo, whole(dt * 0.02 * bf * able(c.org[NUCLEUS], 0.08, bf) * (1.0 + 0.3 * k1.z * min(bf / 400.0, 1.5) + 0.35 * k1.w * min(bf / 700.0, 1.5)) * slow * f32(c.dna) / f32(genome)));
    c.nucleo -= tr;
    c.mrna += tr; spent += f32(tr) * 0.3;
    // RNA to protein: ribosomes string amino acids together.
    // Building pauses while finished proteins wait for fat to be delivered with.
    let queue = clamp(1.5 - f32(c.packed + c.folded) / (0.1 * bf), 0.0, 1.0);
    let message = f32(c.mrna) / (f32(c.mrna) + 0.03 * bf);
    let tl = some(c.amino, whole(dt * 0.95 * f32(c.org[RIBOSOMES]) * message * slow * power * queue));
    c.amino -= tl;
    c.raw += tl; spent += f32(tl) * 2.0;
    // Rough ER folds them. Some come out wrong and are thrown away.
    let fo = some(c.raw, whole(dt * 0.6 * f32(c.raw) * able(c.org[ROUGH_ER], 0.07, bf)));
    c.raw -= fo;
    let bad = whole(f32(fo) * 0.04);
    c.folded += fo - min(bad, fo); c.waste += min(bad, fo); spent += f32(fo) * 0.4;
    // Heat unfolds proteins.
    let undone = some(c.folded, whole(dt * 2.0 * heat * f32(c.folded)));
    c.folded -= undone; c.waste += undone;
    // Golgi sorts and packs them into vesicles.
    let pa = some(c.folded, whole(dt * 0.7 * f32(c.folded) * able(c.org[GOLGI], 0.045, bf)));
    c.folded -= pa;
    c.packed += pa; spent += f32(pa) * 0.2;
    // Vesicles travel along microtubules to where parts are missing, and fuse there.
    var go = min(whole(dt * 0.8 * f32(c.packed) * able(c.org[MICROTUBULES], 0.03, bf)), min(c.packed, c.lipid / 2));
    if (go > 0) {
      var best = 0u;
      var most = -1.0;
      // Gene switches: more or less of some parts while a signal is strong or weak enough.
      let a = switched(sp.switches[0], own); let b = switched(sp.switches[1], own); let d3 = switched(sp.switches[2], own);
      for (var k = 0u; k < PARTS; k++) {
        let want = sp.want[k / 4u][k % 4u] * select(1.0, a.y, a.x == f32(k)) * select(1.0, b.y, b.x == f32(k)) * select(1.0, d3.y, d3.x == f32(k));
        let d = want - f32(c.org[k]) / bf + roll() * 0.004;
        // New ribosomes come from the nucleolus.
        if (want > 0.0 && d > most && (k != RIBOSOMES || c.org[NUCLEOLUS] > 0 || sp.want[0].w == 0.0)) { most = d; best = k; }
      }
      c.org[best] += go; c.packed -= go; c.lipid -= go * 2; spent += f32(go) * 0.4;
    }
    // Before dividing, the whole DNA is copied.
    if (bf > 0.8 * sp.size && c.dna < 2 * genome) {
      let copy = min(some(c.nucleo, whole(dt * 3.5 * (1.0 + 0.6 * k5.z - 0.3 * k5.y))), 2 * genome - c.dna);
      c.nucleo -= copy;
      c.dna += copy; spent += f32(copy);
      c.harm += 0.012 * f32(copy) * max(at_risk - 0.8, 0.0);
    }
  }
  let out_mrna = some(c.mrna, whole(dt * 0.08 * f32(c.mrna) * pace));
  c.mrna -= out_mrna;
  c.nucleo += out_mrna;

  // Parts wear out. Proteasomes and lysosomes recycle them.
  let old = u32(roll() * f32(PARTS)) % PARTS;
  if (c.org[old] > 3) {
    let w = min(whole(dt * 0.0008 * f32(PARTS) * f32(c.org[old]) * pace * (1.0 + 20.0 * poison + 6.0 * heat)), c.org[old] - 3);
    c.org[old] -= w; c.waste += w; c.lipid += w * 2;
  }
  let out_waste = some(c.waste, whole(dt * f32(c.waste) * (0.02 + 12.0 * f32(c.org[PROTEASOMES]) / bf)));
  c.waste -= out_waste;
  c.amino += out_waste;
  if (f32(c.waste) > 0.12 * bf) { c.health -= dt * 0.03; }

  // Surplus protein is stripped for fuel, and the ammonium leaves through the membrane.
  let strip = some(c.amino, whole(dt * 0.6 * (f32(c.amino) - bf * select(0.25, 0.02, c.sugar + c.lipid < 8 && c.atp < 0.4 * atp_max))));
  c.amino -= strip;
  c.sugar += strip; c.ammonium += strip;
  let extra_n = some(c.ammonium, whole(dt * 0.8 * (f32(c.ammonium) - 0.2 * hoard * bf)));
  c.ammonium -= extra_n;
  give(at, NITROGEN, extra_n);
  let extra_p = some(c.phosphate, whole(dt * 0.8 * (f32(c.phosphate) - 0.16 * bf)));
  c.phosphate -= extra_p;
  give(at, PHOSPHATE, extra_p);
  let excess = some(c.sugar, whole(dt * (f32(c.sugar) - 0.9 * bf)));
  c.sugar -= excess;
  give(at, SUGAR, excess);

  // Hungry cells do what real ones do. First they live on their own body and go on looking for food.
  // Only when they have grown thin, they form a cyst and rest, almost without cost.
  // The smell of enough prey keeps them awake, or wakes them. That gives thinned-out prey time to recover.
  // Hunters are large, so a chase only pays off where prey is plentiful.
  let prey = animal && prey_at(at, diet(sp.taste)) > mix(1.0, 1.6, meat) * P.prey_smell;
  // Light, sulfide, dissolved sugar, scraps outside and what fermenting leaves keep others awake, or wake them,
  // where these bring in more than staying alive costs.
  let upkeep = 0.045 * bf * select(1.0, mix(P.cost.x, P.cost.y, meat), animal);
  let fare = 14.0 * hands * skin * drive * sug / (40.0 * calm + sug) + fixed + gassy + 0.9 * bf * sp.outside * power * deb / (70.0 + deb)
    + 0.5 * (1.0 + 9.0 * sp.leftover) * skin * broth / (30.0 + broth);
  let earns = fare + 4.2 * min(fare, 1.1 * breath * oxy / (0.08 + oxy));
  let starving = c.divide <= 0.0 && c.gut_c < 8 && f32(c.sugar) < bf * 0.05 && c.atp < atp_max * 0.2;
  // Hunters wait for prey without growing thin: a small one could not swallow any.
  let waits = animal && meat > 0.5 && !prey;
  // Is there anything to live from here? And does harsh light, heat or cold make a shell worth having?
  let good = prey || (!animal && earns > upkeep * (1.0 + 0.5 * c.rest));
  let harsh = burnt > 0.1 || abs(c.stress) > 0.1;
  // The network can hold out longer, or rest before it has to, but not in good times: worlds would fill up
  // with sleepers, whom nothing harms. A shell that is made early costs energy.
  let sleepy = act_b.z;
  let early = sleepy > 0.6 && (harsh || (!good && c.atp < 0.6 * atp_max));
  if (c.rest <= 0.0) {
    if (c.divide <= 0.0 && early) { c.rest = 1.0; spent += 0.1 * bf; }
    else if (starving && bf > 0.42 * sp.size && !waits) { digest_self(&c, whole(dt * bf * 0.006)); }
    else if (starving && !good && sleepy > -0.6) { c.rest = 1.0; }
  } else if (!early && (c.atp > 0.35 * atp_max || good)) { c.rest = 0.0; }
  // The brine that drips from the ice freezes everyone it touches. Whoever lives through it wakes up when it is gone.
  if (stuff(ground[patch_of(c.pos)]) == ICICLE) { c.rest = 1.0; c.health -= dt * 0.004; }   // cause of death: heat or cold

  // Waves shake those that can glow, and at night a stormy sea lights up.
  let tossed = sp.glow > 0.05 && P.day < 0.7 && roll() < (1.0 - exp(-P.dt * 1.2 * sp.glow)) * smoothstep(0.15, 0.6, P.storm) * exp(-9.0 * depth_of(c.pos.y));
  // Flashing, changing its smell and floating or sinking on purpose cost energy too.
  c.flash = select(c.flash * exp(-5.0 * P.dt), 1.0, awake > 0.0 && c.atp > 0.2 * atp_max && (flashes(act_a.w) || (c.spark > 0.5 && sp.glow > 0.05) || tossed));
  spent += dt * awake * bf * (0.03 * f32(c.flash > 0.5) + 0.003 * abs(act_a.y) + 0.004 * abs(act_a.z));

  // Everything costs energy: staying alive, and swimming most of all.
  let strokes = f32(c.org[FLAGELLA]) * (2.0 + 0.4 * k0.x + 0.2 * k0.y) + f32(c.org[CILIA]) * 1.2 * (1.0 + 0.4 * k0.z) + f32(c.org[ACTIN]) * c.grab;
  // Whoever is attacked smells of it, and its kin nearby notice.
  if (sp.sea.z > 0.05 && awake > 0.0 && (eater_of(id.x) != 0u || hurt > 0.1 || holes > 0.1)) { give(at, ALARM, whole(P.dt * 25.0 * sp.sea.z)); }
  // Parasites take their share, one after the other. Too many of them tear their host apart.
  if (lodger != 0u) {
    let share_ = min(P.dt * 0.012 * lodgers, 0.2);
    let gift = vec3i(sure(id.x, some(c.sugar, whole(f32(c.sugar) * share_))), sure(id.x, some(c.ammonium, whole(f32(c.ammonium) * share_))), sure(id.x, some(c.phosphate, whole(f32(c.phosphate) * share_))));
    c.sugar -= gift.x; c.ammonium -= gift.y; c.phosphate -= gift.z;
    let to = (lodger - 1u) * 8u;
    atomicAdd(&meals[to], gift.x); atomicAdd(&meals[to + 1u], gift.y); atomicAdd(&meals[to + 2u], gift.z);
    c.health -= P.dt * (0.002 * min(lodgers, 8.0) + 0.04 * max(lodgers - 8.0, 0.0));   // cause of death: parasites
  }
  let used = spent + dt * pace * (0.045 * bf * select(1.0, mix(P.cost.x, P.cost.y, meat), animal) + c.thrust * strokes);
  c.atp -= used; c.burnt += max(used, 0.0);
  if (c.atp <= 0.0) {
    c.atp = 0.0;
    // The cysts of animals outlast long times without prey, as those of real amoebas and ciliates do.
    c.health -= dt * select(0.12, select(0.006, 0.003, fauna), c.rest > 0.0);
    digest_self(&c, whole(dt * bf * 0.006 * pace * pace));
  } else if (c.atp > 0.25 * atp_max) {
    c.health = min(c.health + dt * 0.02, 1.0);
  }
  c.atp = min(c.atp, atp_max);
  // Viruses. They hold on to a mark on the skin, and only fit those whose mark is like their own.
  let catching = viruses_at(at);
  if (c.virus <= 0.0 && catching.x > 0.0) {
    let fits = 1.0 - 9.0 * abs(catching.y - sp.ill.x);
    let held = c.virus < 0.0 && abs(c.strain - catching.y) < 0.15;       // a sleeping virus keeps out others like it
    let reached = 1.0 - exp(-P.dt * SPREAD * catching.x * c.radius * open * (1.0 - 0.5 * sp.skin.w));
    if (fits > 0.0 && !held && roll() < reached * fits) {
      let known = sp.ill.y > 0.05 && sp.ill.z > 0.0 && abs(sp.ill.z - catching.y) < 0.07;
      if (known || roll() < 0.75 * sp.ill.y) {
        // Its enzymes cut the foreign DNA to pieces. Now and then the cell keeps one of them, and knows that virus from then on.
        if (roll() < 0.2) { species[TABLE + id.x].ill.z = max(catching.y, 0.001); }
      } else { c.strain = clamp(catching.y, 0.0, 1.0); c.virus = select(0.01, -1.0, roll() < 0.12); }
    }
  }
  // Jumping genes can break free when the DNA is damaged. That is how new viruses begin.
  if (c.virus == 0.0 && roll() < P.dt * 0.0004 * (0.02 + sp.ill.w) * (0.1 + min(c.harm, 1.5))) { c.virus = 0.01; c.strain = sp.ill.x; }
  if (c.virus < 0.0) {
    // It wakes up when its host is in trouble, or gets stuck in the DNA and only jumps around there.
    if (roll() < P.dt * (0.0006 + 0.02 * max(c.harm - 0.5, 0.0) + 0.01 * f32(c.health < 0.4))) { c.virus = 0.01; }
    else if (roll() < P.dt * 0.0003) { c.virus = 0.0; species[TABLE + id.x].ill.w = min(sp.ill.w + 0.15, 1.0); }
  } else if (c.virus > 0.0) {
    // The cell builds new viruses instead of itself.
    c.virus += P.dt / 25.0 * (0.4 + 0.6 * power) * pace;
    c.atp = max(c.atp - P.dt * bf * 0.02, 0.0);
    if (c.virus >= 1.0) { c.health = -0.2; }
  }
  // Time wears on cysts too, so that they don't wait for ever.
  c.age += dt * max(pace, 0.25);
  if (c.age > sp.life) { c.health -= dt * 0.05; }
  // In a sea that is nearly full, waste and touch wear everyone down, and the hungriest first.
  let packed = 1.0 - clamp(f32(atomicLoad(&free[0])) / (0.12 * f32(P.capacity)), 0.0, 1.0);
  // A shell keeps out only half of that, or cysts would be all that is left in the end.
  // Animals live thinly spread, so it hardly reaches them.
  c.health -= dt * 0.05 * packed * (0.35 + hungry) * max(pace, 0.5) * select(1.0, 0.2, fauna);

  // Division: chromosomes condense, line up on the spindle, are pulled apart, and the cell pinches in two.
  if (c.divide > 0.0) { c.divide += dt / 5.0 * (1.0 + 0.9 * k5.z - 0.4 * k5.y) * (0.6 + 0.4 * able(c.org[CENTROSOME], 0.01, bf)); }
  else if (bf >= sp.size * (1.0 - 0.2 * clamp(act_b.w, 0.0, 1.0)) && act_b.w > -0.6 && c.dna >= 2 * genome && c.atp > 0.35 * atp_max && c.health > 0.5 && c.rest == 0.0) { c.divide = 0.001; }

  let smell = pace * bf * 0.05 * P.stride * (1.0 + 0.4 * awake * act_a.y);
  give(at, ODOR, whole(smell * sp.odor));
  give(at, SCENT_PLANT, whole(smell * select(1.0, leafy, animal)));
  if (animal) { give(at, SCENT_GRAZER, whole(smell * (1.0 - meat) * (1.0 - 0.7 * leafy))); }
  if (meat > 0.0) { give(at, SCENT_HUNTER, whole(smell * meat)); }
  c.radius = mix(c.radius, radius_of(body(&c)) * sqrt(clamp(c.volume / bf, 0.6, 1.5)), min(0.1 * P.stride, 1.0));
  cells[id.x] = c;
}

// ---- 7. movement ----
fn current(p: vec2f) -> vec2f {
  let k = swirls();
  let t = P.time * 0.02;
  let a = vec2f(-sin(p.x * k.x + t) * cos(p.y * k.y), k.x / k.y * cos(p.x * k.x + t) * sin(p.y * k.y));
  let b = vec2f(-sin(p.x * k.z - t) * cos(p.y * k.w), k.z / k.w * cos(p.x * k.z - t) * sin(p.y * k.w));
  let g = ground[patch_of(p)];
  let far = tides();
  let tide = 0.7 * P.tide * vec2f(-sin(p.x * far.x) * cos(p.y * far.y) * far.y, cos(p.x * far.x) * sin(p.y * far.y) * far.x) / max(far.x, far.y);
  // The wind drags the upper water along.
  let deep = wind_deep(P.world, sea_side());
  let push = 0.8 * exp(-p.y / deep) * vec2f((1.0 - p.y / deep) * wind_over(p.x, P.world, P.wind, P.wind_at), 0.0)
    - vec2f(0.0, 0.8 * p.y * exp(-p.y / deep) * (wind_over(p.x + 1.0, P.world, P.wind, P.wind_at) - wind_over(p.x - 1.0, P.world, P.wind, P.wind_at)) * 0.5);
  let off = from_slide(p);
  let rush = P.slide.z * exp(-dot(off, off)) * vec2f(2.0 * off.x * off.y, 1.0 - 2.0 * off.x * off.x);
  return ((a + b) * stirred(p.y) + tide + push + rush - vec2f(0.0, select(2.5, 0.8, white(g))) * vent_of(g)) * (1.0 - 0.8 * rock_of(g));     // hot water rises from vents
}
// Whether a cell sleeps inside ice or mud. There nothing touches it and it doesn't grow older, until the ice melts or its
// turn has come to work its way out of the mud.
fn buried(c: ptr<function, Cell>) -> bool {
  if ((*c).rest <= 0.0) { return false; }
  let g = ground[patch_of((*c).pos)];
  if (rock_of(g) == 0.0) { return false; }
  return area_of(g) == AREA_ICE || (stuff(g) == MUD && fract((P.time + f32((*c).seed & 4095u)) / 4096.0) > 0.03);
}
// The way to the nearest open water, for a cell that rock or ice has closed in. Ice floats on top, so its way out is down.
fn way_out(p: vec2f) -> vec2f {
  let icy = area_of(ground[patch_of(p)]) == AREA_ICE;
  for (var far = 1.0; far < 48.0; far *= 1.25) {
    for (var i = 0; i < 8; i++) {
      let a = f32(i) * 0.7853982;
      let way = vec2f(sin(a), cos(a)) * far;
      if (p.y + way.y > 0.0 && p.y + way.y < P.world.y && !solid(p + way)) { return way; }
      if (icy) { break; }
    }
  }
  return vec2f(0.0, select(-1.0, 1.0, icy));
}
// Some cells dig homes in chalk: those that dissolve things outside their body, and those that hold on to rock by a stalk.
// Dug chalk is full of pores that only small cells fit into. Later it falls apart and leaves open water. The ground itself
// changes in world.rs, which reads the patches that are noted here. Chalk is stone and isn't counted as matter.
fn bore(p: vec2f, wall: vec2f, skill: f32) {
  var at = patch_of(p);
  let home = stuff(ground[at]) == CHALKY && crumbly(ground[at]);
  // From inside it mostly digs on, and now and then its own home breaks.
  if (!home || roll() < 0.8) { at = patch_of(p + wall); }
  let g = ground[at];
  if (stuff(g) != CHALKY || roll() > skill * P.dt * select(0.002, 0.0005, crumbly(g))) { return; }
  let n = atomicAdd(&stats[S_DUG], 1u);
  atomicStore(&stats[S_DUG + 1u + n % DUG], at | (u32(crumbly(g)) << 31u));
}
// Which way a cell leans against rock or the seabed (xy), and how deep that presses into it (z).
fn leaning(p: vec2f, r: f32) -> vec3f {
  if (p.y > P.world.y - 1.1 * r) { return vec3f(0.0, 1.0, 0.1); }
  let near = ground[patch_of(p + vec2f(r, r))] | ground[patch_of(p + vec2f(-r, r))] | ground[patch_of(p + vec2f(r, -r))] | ground[patch_of(p - vec2f(r, r))];
  if (rock_of(near) == 0.0) { return vec3f(0.0); }
  var sum = vec2f(0.0);
  for (var i = 0; i < 8; i++) {
    let way = vec2f(cos(f32(i) * 0.7853982), sin(f32(i) * 0.7853982));
    if (solid(p + way * r * 1.05)) { sum += way; }
  }
  if (dot(sum, sum) < 0.01) { return vec3f(0.0); }
  let u = normalize(sum);
  var deep = 0.05;
  for (var i = 1; i <= 4; i++) { if (solid(p + u * r * (1.0 - 0.08 * f32(i)))) { deep = 0.08 * f32(i); } }
  return vec3f(u, deep);
}
@compute @workgroup_size(64)
fn swim(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  var c = cells[id.x];
  if (c.alive == 0u) { return; }
  // Parasites go where their host goes.
  if (c.host != 0u) {
    let h = cells[c.host - 1u];
    let a = f32(c.seed & 1023u) * 0.0061359 + P.time * 0.05;
    let in_ = vec2f(cos(a), sin(a)) * 0.45 * h.radius;
    let q = vec2f(h.pos.x + in_.x, clamp(h.pos.y + in_.y, 0.1, P.world.y - 0.1));
    let turned_ = -P.world.x * floor(q.x / P.world.x);
    if (is_number(q.x) && is_number(q.y)) {
      cells[id.x].pos = vec2f(clamp(q.x + turned_, 0.0, P.world.x - 0.001), q.y);
      cells[id.x].prev = vec2f(h.prev.x + in_.x + turned_, q.y - h.pos.y + h.prev.y);
    }
    cells[id.x].kin = 0.0; cells[id.x].seen = 0.0; cells[id.x].shaken = 0.0; cells[id.x].touched = 0.0;
    return;
  }
  // Icebergs and rafts of pumice carry along who sits in them or right below.
  var moved = 0.0;
  if (c.pos.y < 60.0) {
    for (var i = 0u; i < FLOATS; i++) {
      let f = P.floats[i];
      let off = c.pos.x - (f.x - f.w);
      if (f.w != 0.0 && c.pos.y < f.z + c.radius * 2.0 && abs(off - P.world.x * round(off / P.world.x)) < f.y) { moved = f.w; break; }
    }
  }
  if (moved != 0.0) { let x_ = c.pos.x + moved; c.pos.x = clamp(x_ - P.world.x * floor(x_ / P.world.x), 0.0, P.world.x - 0.001); cells[id.x].pos.x = c.pos.x; }
  if (buried(&c)) { cells[id.x].prev = c.pos; return; }
  dice = pcg(c.seed ^ (P.tick * 374761393u));
  let b = f32(max(body(&c), 1));
  let strong = c.atp / (c.atp + 0.1 * b);
  let act_a = unpack4x8snorm(c.acts.x);
  let act_b = unpack4x8snorm(c.acts.y);
  let awake = 1.0 - c.rest;
  // A long body swims faster and turns worse, a round one the other way round.
  let long = act_a.x * awake;
  // Thick water: speed follows effort at once. Small cells also jitter, as real ones do.
  // Long bodies glide well, and arms and shells hold them back. A tail in front pulls less but steers better.
  let shape_of = species[TABLE + id.x].form; let front = species[TABLE + id.x].rear;
  // Chalk shells weigh much, and glass walls half as much.
  let heavy = min(f32(c.shell + c.glass) / b, 0.3);
  // Cold water is thick, warm water thin.
  let thick = clamp(0.55 + 0.45 * look(spot(c.pos), HEAT) / 1000.0, 0.6, 1.3);
  let agile = (1.0 + 0.4 * species[TABLE + id.x].kinds[0].y) * (1.0 - 0.35 * shape_of.x) * (1.0 + 0.7 * front);
  // Tails spin like a screw, which suits small cells, whip, which suits large ones, or bend the whole skin in waves,
  // which steers well and works between others. Hairs that beat in rows push harder. Fused into legs, they walk.
  let k0 = species[TABLE + id.x].kinds[0]; let k6 = species[TABLE + id.x].kinds[6];
  let tail = 1.0 + 0.3 * k0.x * clamp((b - 200.0) / 300.0, -1.0, 1.0) - 0.15 * k0.y;
  let hairs = 0.5 * (1.0 + 0.7 * k0.z) * (1.0 - 0.6 * k0.w);
  let speed = (1.0 + 0.2 * shape_of.x - 0.25 * shape_of.y) * (1.0 - 0.2 * front) * (1.0 - 1.2 * heavy) * thick * 26.0 * sqrt((f32(c.org[FLAGELLA]) * tail * tail + hairs * f32(c.org[CILIA])) / b) * c.thrust * strong * (1.0 - 0.25 * species[TABLE + id.x].spikes - 0.15 * species[TABLE + id.x].skin.w - 0.2 * species[TABLE + id.x].sea.w) * (1.0 - 0.7 * min(c.divide * 4.0, 1.0)) * (1.0 + 0.15 * long) * (1.0 - clamp(-c.stress, 0.0, 0.7)) * (1.0 - 0.6 * min(c.venom, 1.0));
  // Snap muscles: the body shortens in a blink and shoots forward.
  let g_at = TABLE + id.x;
  let form = species[g_at].form; let coat = species[g_at].coat; let rear = species[g_at].rear;
  let snap = species[TABLE + id.x].arms.w * f32(eater_of(id.x) != 0u || hurt_of(id.x) > 0.1) * strong * awake;
  let bend = clamp(agile * c.turn * (0.13 + clamp(f32(c.org[CILIA]) / b, 0.0, 0.1)) * strong * P.stride * (1.0 - 0.3 * long), -1.2, 1.2);
  var turn = bend + (roll() - 0.5) * 0.1 * sqrt(P.stride);
  // A long step follows the middle of the curve that the cell swims.
  let heading = c.angle + 0.5 * bend * (1.0 - 1.0 / P.stride);
  let fwd = vec2f(cos(heading), sin(heading));
  let hit = push[id.x * 3u];
  let felt = unpack4x8unorm(bitcast<u32>(hit.z));
  let touch = felt.x * 4.0;
  let pressed = push[id.x * 3u + 1u];
  var dents = array<vec2f, 4>(unpack2x16snorm(bitcast<u32>(pressed.x)), unpack2x16snorm(bitcast<u32>(pressed.y)), unpack2x16snorm(bitcast<u32>(pressed.z)), unpack2x16snorm(bitcast<u32>(pressed.w)));
  slim = c.radius < PORE;
  let ground_at = leaning(c.pos, c.radius);
  if (ground_at.z > 0.0) { dent(&dents, ground_at.xy, ground_at.z); }
  // Crawling: actin pushes the skin forward and holds on to rock or to other cells. A wall prevents it.
  // Chitin bends, the other walls don't.
  let wall_is = wall_kinds(species[TABLE + id.x].walls);
  let stiff = clamp(f32(c.org[WALL]) / b * 14.0, 0.0, 1.0) * (1.0 - 0.7 * wall_is.z);
  let leans = clamp(max(touch / c.radius * 2.0, ground_at.z * 20.0), 0.0, 1.0);
  let hold = leans * (1.0 - 0.6 * species[TABLE + id.x].kinds[1].y) * clamp(f32(c.org[ACTIN]) / b * 25.0, 0.0, 1.0) * (1.0 - stiff) * (1.0 - c.rest) * clamp(1.0 + act_b.x, 0.0, 1.0);
  let grab = mix(c.grab, hold, 1.0 - exp(-4.0 * P.dt));
  // Gliding on slime works with a wall, too. Long cells can also inch along.
  let crawl = c.thrust * strong * (12.0 * sqrt(f32(c.org[ACTIN]) / b) * grab * (1.0 + 0.5 * k6.w * shape_of.x)
    + leans * awake * (6.0 * k6.z + 22.0 * k0.w * sqrt(f32(c.org[CILIA]) / b)));
  let jitter = (vec2f(roll(), roll()) - 0.5) * 0.05 * sqrt(P.stride) / c.radius;
  // Cysts of animals are light and drift up to where plants live, until they are near the surface.
  let rise = vec2f(0.0, -1.5) * c.rest * smoothstep(0.06, 0.2, depth_of(c.pos.y)) * f32(species[TABLE + id.x].kind == 1u || species[TABLE + id.x].kind == 2u);
  // Floats lift the cell, a shell drags it down, and with floats it changes depth faster when it wants to.
  let sinking = 1.5 * awake * strong * act_a.z * (1.0 + 1.5 * coat.y) + 5.0 * heavy * (1.0 - 0.5 * species[g_at].spikes)
    // Fat is lighter than water, starch heavier.
    + clamp(0.8 * f32(c.starch) / b - 0.7 * f32(c.lipid) / b, -0.6, 0.6) - 1.1 * coat.y * awake * smoothstep(0.05, 0.15, depth_of(c.pos.y));
  var p = c.pos + (fwd * (speed + crawl + 9.0 * snap) + current(c.pos) * (1.0 - 0.7 * grab) + rise + vec2f(0.0, sinking)) * P.dt + jitter + hit.xy;
  // A stalk grows where the cell leans on rock or the seabed, and holds it at a distance from there.
  var anchor = vec2f(c.anchor_x, c.anchor_y);
  if (anchor.y > 0.0) {
    if (coat.w < 0.1 || act_b.x < -0.6 || c.rest > 0.0 || c.divide > 0.5 || eater_of(id.x) != 0u) { anchor = vec2f(0.0); }
    else {
      var away = p - anchor;
      away.x -= P.world.x * round(away.x / P.world.x);
      let long_ = c.radius * (1.4 + 2.2 * coat.w);
      let l = max(length(away), 0.01);
      p -= away / l * max(l - long_, 0.0) * (1.0 - exp(-6.0 * P.dt));
    }
  } else if (coat.w >= 0.1 && ground_at.z > 0.0 && c.rest <= 0.0 && c.divide <= 0.0 && act_b.x > -0.5) {
    anchor = c.pos + ground_at.xy * c.radius;
    anchor = vec2f(clamp(anchor.x - P.world.x * floor(anchor.x / P.world.x), 0.0, P.world.x), clamp(anchor.y, 0.1, P.world.y));
  }
  cells[id.x].anchor_x = anchor.x; cells[id.x].anchor_y = anchor.y;
  let digs = (species[g_at].outside + 0.5 * coat.w) * awake * strong;
  if (digs > 0.1) {
    var wall = ground_at.xy;
    if (ground_at.z <= 0.0) { let a = roll() * 6.2831853; wall = vec2f(cos(a), sin(a)); }
    bore(c.pos, wall * (c.radius + 1.0), digs);
  }
  if (c.pos.y < 4.0 || c.pos.y > P.world.y - 4.0) {
    let home = vec2f(0.0, P.world.y * 0.5 - c.pos.y);
    turn += min(4.0 * P.dt, 1.0) * (fwd.x * home.y - fwd.y * home.x) / max(abs(home.y), 1.0);
  }
  // Rock is solid: slide along it, or stay.
  var to = vec2f(p.x, clamp(p.y, c.radius, P.world.y - c.radius));
  let nose = normalize(to - c.pos + 1e-5) * c.radius * 0.6;
  if (solid(to + nose) || solid(to)) {
    let caught = solid(c.pos);
    if (caught) { let out = way_out(c.pos); to = c.pos + out * min(1.0, 12.0 * P.dt / max(length(out), 0.01)); to.y = clamp(to.y, c.radius, P.world.y - c.radius); }
    else if (!solid(vec2f(to.x + nose.x, c.pos.y))) { to.y = c.pos.y; }
    else if (!solid(vec2f(c.pos.x, to.y + nose.y))) { to.x = c.pos.x; }
    else { to = c.pos; }
    // From open water nobody gets into rock or ice.
    if (!caught && solid(to)) { to = c.pos; }
    // It turns away, each cell to its own side.
    turn += min(3.5 * P.dt, 0.6) * select(-1.0, 1.0, (c.seed & 1u) == 0u);
  }
  // Swimming out on one side means coming in on the other.
  let lap = -P.world.x * floor(to.x / P.world.x);
  cells[id.x].prev = c.pos + vec2f(lap, 0.0);
  let there = vec2f(clamp(to.x + lap, 0.0, P.world.x - 0.001), max(to.y, c.radius));
  // A place that is no number would count into the wrong square, so such a cell stays where it was.
  cells[id.x].pos = select(c.pos, there, is_number(to.x) && is_number(to.y));
  cells[id.x].angle = c.angle + turn - 6.2831853 * floor((c.angle + turn) / 6.2831853);
  cells[id.x].touched = touch;
  cells[id.x].shaken = felt.y; cells[id.x].seen = felt.z; cells[id.x].kin = clamp((felt.w - 0.1) * 1.25, 0.0, 1.0);
  cells[id.x].squash = mix(c.squash, hit.xy * 3.0, 0.2);
  cells[id.x].grab = grab;
  // The soft body. Neighbours and rock press dents into it, swimming stretches it, and a crawling cell
  // sends out lobes. Then it springs back to round. Walls and ropes make it stiffer.
  let tough = clamp(max(stiff, f32(c.org[FILAMENTS]) / b * 8.0), 0.0, 0.8) + 0.15 * c.rest;
  let own = (1.0 - stiff) * (1.0 - c.rest);
  let effort = min(speed / 8.0, 1.0) * own;
  let bow = c.turn * strong * own;
  let beat = P.time * 2.4 + f32(c.seed & 1023u) * 0.0061;
  let lobe = grab * (0.3 + 0.7 * c.thrust);
  var shape: array<vec2f, 4>;
  shape[0] = vec2f(0.09 * effort + (0.1 * long - 0.16 * snap) * own + lobe * (0.09 + 0.05 * sin(beat)), 0.04 * bow);
  shape[1] = vec2f(-0.03 * effort + lobe * 0.06 * cos(beat * 0.7), 0.05 * bow + lobe * 0.07 * sin(beat));
  shape[2] = lobe * 0.05 * vec2f(sin(beat * 1.3), cos(beat * 0.9));
  shape[3] = lobe * 0.04 * vec2f(cos(beat * 1.1), sin(beat * 0.8));
  // The shape that its genes ask for. A cyst is round.
  let show = 1.0 - c.rest;
  shape[0].x += 0.34 * form.x * show;
  shape[1].y += 0.13 * form.w * show;
  shape[0].y += 0.06 * form.w * show;
  shape[1u + min(u32(form.z * 3.0), 2u)].x += 0.24 * form.y * show;
  let spring = 1.0 - exp(-P.dt * mix(7.0, 14.0, tough));
  // Dents are measured in the world, and the shape as seen from the cell.
  let back = vec2f(cos(c.angle), -sin(c.angle));
  var turned = back;
  for (var i = 0u; i < 4u; i++) {
    turned = times(turned, back);
    let goal = shape[i] + times(dents[i], turned) * (1.0 - 0.8 * tough);
    let now = mix(unpack2x16snorm(c.soft[i]), clamp(goal, vec2f(-0.38), vec2f(0.38)), spring);
    cells[id.x].soft[i] = pack2x16snorm(now);
  }
}

// ---- 8. division: every pool is split between the two daughters ----
// Small mistakes in copying the genes. Which of them last is up to the world.
// A sense to listen to, or a signal of the network itself.
fn any_signal() -> u32 { let n = u32(roll() * 73.0) % 73u; return select(n, n + 3u, n >= 45u); }
// One of the 24 signals that the network works out.
fn a_thought() -> u32 { let n = u32(roll() * 12.0) % 12u; return select(16u + n, 52u + n, n >= 4u); }
// A whole thought is copied with what it listens to and drives, in place of another one. Both share the old work until the
// copy changes. Real brains won new skills like this. Each copied link takes the place of a weak one in the other half of
// the list. (A list of found links in a private array crashes the software driver of the cloud.)
fn copy_thought(slot: u32) {
  let a = a_thought(); let b = a_thought();
  if (a == b) { return; }
  let first = slot * LINKS;
  for (var n = 0u; n < LINKS; n++) {
    let q = links[first + n].x;
    let of_b = (q & 127u) == b || ((q >> 8u) & 63u) == b;
    links[first + n].x = select(q, q & 0xffffu, of_b);
  }
  for (var n = 0u; n < LINKS; n++) {
    let q = links[first + n].x;
    let to = first + (n ^ (LINKS / 2u));
    let there = links[to].x;
    let src = q & 127u; let dst = (q >> 8u) & 63u;
    let strength = unpack2x16snorm(q).y;
    let copied = (src == a || dst == a) && (there & 127u) != a && ((there >> 8u) & 63u) != a && abs(unpack2x16snorm(there).y) < max(abs(strength), 0.1);
    // What it drives is shared between the two.
    let half = select(strength, strength * 0.5, src == a && dst != a);
    let force = pack2x16snorm(vec2f(0.0, half)) & 0xffff0000u;
    links[first + n].x = select(q, (q & 0xffffu) | force, copied);
    links[to].x = select(there, select(src, b, src == a) | (select(dst, b, dst == a) << 8u) | force, copied);
  }
}
fn any_thought() -> u32 { let n = u32(roll() * 24.0) % 24u; return select(16u + n, 40u + n, n >= 16u); }
// Changes how genes are switched, and how a cell copes with heat, cold and broken DNA.
fn rewire(g: ptr<function, Species>) {
  let what = roll();
  if (what < 0.2) { (*g).warm = clamp((*g).warm + (roll() - 0.5) * 0.3, 0.4, 2.0); return; }
  if (what < 0.3) { (*g).helper = clamp((*g).helper + (roll() - 0.5) * 0.4, 0.0, 1.0); return; }
  if (what < 0.4) { (*g).repair = clamp((*g).repair + (roll() - 0.5) * 0.4, 0.0, 1.0); return; }
  let n = u32(roll() * 3.0) % 3u;
  var w = (*g).switches[n];
  let how = roll();
  if (w.x == 0.0 || how < 0.15) {
    w = vec4f(f32(any_signal() + 1u) * select(-1.0, 1.0, roll() < 0.5), roll() * 1.4 - 0.7, f32(u32(roll() * f32(PARTS)) % PARTS), (roll() + roll() - 1.0) * 1.5);
  } else if (how < 0.3) { w = vec4f(0.0); }
  else if (how < 0.6) { w.y = clamp(w.y + (roll() - 0.5) * 0.5, -1.0, 1.0); }
  else if (how < 0.9) { w.w = clamp(w.w + (roll() - 0.5) * 0.8, -2.0, 2.0); }
  else { w.z = f32(u32(roll() * f32(PARTS)) % PARTS); }
  (*g).switches[n] = w;
}
// Weapons and defences: darts, venom, antidote, snap muscles and light. They can appear out of nothing.
fn rearm(g: ptr<function, Species>) {
  let k = u32(roll() * 5.5);
  let by = (roll() - 0.45) * 0.4;
  if (k == 5u) { (*g).cannibal = clamp((*g).cannibal + by, 0.0, 1.0); return; }
  if (k == 4u) { (*g).glow = clamp((*g).glow + by, 0.0, 1.0); return; }
  (*g).arms[k] = clamp((*g).arms[k] + by, 0.0, 1.0);
}
// Shape, shell, floats, sunscreen, stalk, the place of the tail and spikes.
fn reshape(g: ptr<function, Species>) {
  let k = u32(roll() * 11.0) % 11u;
  let by = (roll() - 0.45) * 0.5;
  if (k < 4u) { (*g).form[k] = clamp((*g).form[k] + by, 0.0, 1.0); }
  else if (k < 8u) { (*g).coat[k - 4u] = clamp((*g).coat[k - 4u] + by, 0.0, 1.0); }
  else if (k < 9u) { (*g).rear = clamp((*g).rear + by, 0.0, 1.0); }
  // Bacteria can invent enzymes for the nitrogen of the air. Cells with a nucleus need a guest that has them.
  else if (k < 10u) { if ((*g).nitro > 0.0 || (*g).want[0].z == 0.0) { (*g).nitro = clamp((*g).nitro + by, 0.0, 1.0); } }
  else { (*g).spikes = clamp((*g).spikes + by, 0.0, 1.0); }
}
// Living from methane, ammonium or iron, and making methane.
fn brew(g: ptr<function, Species>) {
  // Only cells without a nucleus ever learned this.
  if ((*g).want[0].z > 0.0 && dot((*g).bond.yzw, vec3f(1.0)) + (*g).guest.w == 0.0) { return; }
  let by = (roll() - 0.45) * 0.6;
  let k = u32(roll() * 4.0) % 4u;
  if (k == 3u) { (*g).guest.w = clamp((*g).guest.w + by, 0.0, 1.0); }
  else { (*g).bond[k + 1u] = clamp((*g).bond[k + 1u] + by, 0.0, 1.0); }
}
// Other ways to eat, walls, enzymes, membranes.
fn retool(g: ptr<function, Species>) {
  let k = u32(roll() * 18.0) % 18u;
  let by = (roll() - 0.45) * 0.5;
  let n = k % 4u;
  if (k < 4u) { (*g).eat[n] = clamp((*g).eat[n] + by, 0.0, 1.0); }
  else if (k < 8u) { (*g).walls = wall_kinds((*g).walls); (*g).walls[n] = clamp((*g).walls[n] + by, 0.0, 1.0); }
  else if (k < 12u) { (*g).cut[n] = clamp((*g).cut[n] + by, 0.0, 1.0); }
  else if (k < 16u) { (*g).skin[n] = clamp((*g).skin[n] + by, 0.0, 1.0); }
  else if (k < 17u) { (*g).ether = clamp((*g).ether + by, 0.0, 1.0); }
  else { (*g).outside = clamp((*g).outside + by, 0.0, 1.0); }
}
// Genes lie in a row on the DNA: first those of the 24 parts, then those of their second versions, then the others. What lies
// close together is copied, lost and handed on together.
fn stretch_of(g: ptr<function, Species>) {
  let from_ = u32(roll() * 52.0) % 52u;
  let to = min(from_ + 2u + u32(roll() * 4.0), 52u);
  let lost = roll() < 0.5;
  for (var k = from_; k < to; k++) {
    if (k < 24u) {
      let had = (*g).want[k / 4u][k % 4u];
      if (!lost) { (*g).want[k / 4u][k % 4u] = min(had * 1.35, 1.0); }
      else if (had < 0.04 && k != MEMBRANE && k != RIBOSOMES) { (*g).want[k / 4u][k % 4u] = 0.0; }
    } else {
      let n = k - 24u;
      (*g).kinds[n / 4u][n % 4u] = select(min((*g).kinds[n / 4u][n % 4u] * 1.35, 1.0), 0.0, lost);
    }
  }
  settle(g);
}
// Two sets of genes swap one stretch, as chromosomes do.
fn cross_over(g: ptr<function, Species>, other: u32) {
  let o = species[other];
  let from_ = u32(roll() * 64.0) % 64u;
  let to = from_ + 6u + u32(roll() * 26.0);
  for (var i = from_; i < to; i++) {
    let k = i % 64u;
    if (k < 24u) { (*g).want[k / 4u][k % 4u] = o.want[k / 4u][k % 4u]; }
    else if (k < 52u) { let n = k - 24u; (*g).kinds[n / 4u][n % 4u] = o.kinds[n / 4u][n % 4u]; }
    else if (k == 52u) { (*g).size = o.size; (*g).life = o.life; }
    else if (k == 53u) { (*g).skin_light = o.skin_light; (*g).skin_vent = o.skin_vent; }
    else if (k == 54u) { (*g).taste = o.taste; (*g).cannibal = o.cannibal; }
    else if (k == 55u) { (*g).warm = o.warm; (*g).helper = o.helper; (*g).repair = o.repair; }
    else if (k == 56u) { (*g).arms = o.arms; (*g).glow = o.glow; }
    else if (k == 57u) { (*g).form = o.form; (*g).rear = o.rear; (*g).spikes = o.spikes; }
    else if (k == 58u) { (*g).coat = o.coat; }
    else if (k == 59u) { (*g).eat = o.eat; (*g).cut = o.cut; }
    else if (k == 60u) { (*g).walls = o.walls; (*g).skin = o.skin; }
    else if (k == 61u) { (*g).switches = o.switches; }
    else if (k == 62u) { (*g).ill = o.ill; (*g).bond = o.bond; }
    else { (*g).guest = o.guest; (*g).odor = o.odor; (*g).leftover = o.leftover; (*g).outside = o.outside; (*g).pact = o.pact; (*g).sea = o.sea; (*g).lodge = o.lodge; }
  }
  settle(g);
}
// How new things begin: the gene of a part is copied by mistake. The cell now owns two versions of it, and the copy
// can change. Copies that are of no use get lost again.
fn vary(g: ptr<function, Species>) {
  let k = u32(roll() * 41.0) % 41u;
  if (k >= 38u) {
    let n = k - 38u;
    (*g).pact[n] = clamp((*g).pact[n] + (roll() - 0.42) * 0.6, 0.0, 1.0);
    return;
  }
  if (k >= 36u) {
    // Only what was a mitochondrion can become a hydrogenosome, and from both only a mitosome can be left. There is no way back
    // from that: the genes for breathing are gone.
    if ((*g).want[2].x <= 0.0 || (*g).guest.z > 0.0) { return; }
    if (k == 36u) { (*g).guest.x = clamp((*g).guest.x + (roll() - 0.45) * 0.6, 0.0, 1.0); }
    else if (roll() < 0.3) { (*g).guest.z = 1.0; (*g).guest.x = 0.0; (*g).want[2].x = min((*g).want[2].x, 0.01); }
    return;
  }
  if (k >= 34u) { stretch_of(g); return; }
  if (k >= 30u) {
    let n = k - 30u;
    if (n == 0u) { (*g).ill.x = fract((*g).ill.x + (roll() - 0.5) * 0.5 + 1.0); }
    else if (n == 1u) { (*g).ill.y = clamp((*g).ill.y + (roll() - 0.45) * 0.5, 0.0, 1.0); }
    else if (n == 2u) { (*g).ill.w = clamp((*g).ill.w + (roll() - 0.6) * 0.4, 0.0, 1.0); }
    else { (*g).bond.x = clamp((*g).bond.x + (roll() - 0.45) * 0.5, 0.0, 1.0); }
    return;
  }
  if (k == 29u) { (*g).odor = clamp((*g).odor + (roll() - 0.5) * 0.3, 0.0, 1.0); return; }
  if (k == 28u) { (*g).leftover = clamp((*g).leftover + (roll() - 0.45) * 0.5, 0.0, 1.0); return; }
  // The part whose gene is copied.
  var from_ = array<u32, 28>(FLAGELLA, FLAGELLA, CILIA, CILIA, EYESPOT, MEMBRANE, NUCLEUS, NUCLEUS, MITOCHONDRIA, CONTRACTILE, STORAGE_VACUOLE, STORAGE_VACUOLE,
    MEMBRANE, MEMBRANE, RIBOSOMES, RIBOSOMES, MEMBRANE, RIBOSOMES, LYSOSOMES, LYSOSOMES, MEMBRANE, RIBOSOMES, RIBOSOMES, MEMBRANE, RIBOSOMES, MEMBRANE, MEMBRANE, ACTIN);
  let part = from_[k];
  let had = (*g).kinds[k / 4u][k % 4u];
  if ((*g).want[part / 4u][part % 4u] <= 0.0) { (*g).kinds[k / 4u][k % 4u] = 0.0; return; }
  (*g).kinds[k / 4u][k % 4u] = select(clamp(had + (roll() - 0.47) * 0.5, 0.0, 1.0), 0.1 + 0.25 * roll(), had == 0.0);
}
// A new part, unless it can only come from a guest. If it needs another part first, that one comes first.
fn invent(g: ptr<function, Species>, part: u32) {
  var k = part;
  if (k == MITOCHONDRIA || k == CHLOROPLASTS) { return; }
  if ((k == NUCLEOLUS || k == ROUGH_ER) && (*g).want[0].z == 0.0) { k = NUCLEUS; }
  if (k == CENTROSOME && (*g).want[4].y == 0.0) { k = MICROTUBULES; }
  if ((*g).want[k / 4u][k % 4u] == 0.0) { (*g).want[k / 4u][k % 4u] = 0.012; }
  // Swallowing only pays with both a food vacuole and enzymes in it, so they come together: the enzymes were there
  // before, to recycle the cell's own parts, and among them is the one that opens the mesh of bacteria. The bite has to be
  // stronger than the skin of simple cells, so it takes actin to grip, too, and a body that is bigger than its prey.
  if (k == FOOD_VACUOLES || k == LYSOSOMES) {
    if ((*g).want[2].z == 0.0 || (*g).want[3].x == 0.0) { (*g).size = min((*g).size * 1.5, 1150.0); }
    (*g).want[2].z = max((*g).want[2].z, 0.08); (*g).want[3].x = max((*g).want[3].x, 0.08); (*g).want[4].z = max((*g).want[4].z, 0.08);
    (*g).cut.y = max((*g).cut.y, 0.7);
  }
}
// Cells without a nucleus take up genes from others around them, alive or not related at all, as bacteria do.
fn pick_up(g: ptr<function, Species>, who: u32) {
  let from_ = species[TABLE + who];
  if (roll() < 0.25) {
    // Also what others made out of copied genes.
    let v = u32(roll() * 28.0) % 28u;
    if (v != V_SECOND && v != V_MANY && v != V_THRIFTY) { (*g).kinds[v / 4u][v % 4u] = max((*g).kinds[v / 4u][v % 4u], from_.kinds[v / 4u][v % 4u]); }
    return;
  }
  let k = u32(roll() * 35.0) % 35u;
  let n = k % 4u;
  if (k >= 32u) { let m = select(k - 32u, 3u, k == 34u); (*g).sea[m] = max((*g).sea[m], from_.sea[m]); }
  else if (k >= 29u) { (*g).bond[k - 28u] = max((*g).bond[k - 28u], from_.bond[k - 28u]); }
  else if (k == 28u) { (*g).guest.w = max((*g).guest.w, from_.guest.w); }
  else if (k < 4u) { (*g).eat[n] = max((*g).eat[n], from_.eat[n]); }
  else if (k < 8u) { (*g).cut[n] = max((*g).cut[n], from_.cut[n]); }
  else if (k < 12u) { (*g).skin[n] = max((*g).skin[n], from_.skin[n]); }
  else if (k < 16u) { (*g).arms[n] = max((*g).arms[n], from_.arms[n]); }
  else if (k == 16u) { (*g).skin_light = max((*g).skin_light, from_.skin_light); }
  else if (k == 17u) { (*g).skin_vent = max((*g).skin_vent, from_.skin_vent); }
  else if (k == 18u) { if (from_.want[0].z == 0.0) { (*g).nitro = max((*g).nitro, from_.nitro); } }
  else if (k == 19u) { (*g).outside = max((*g).outside, from_.outside); }
  else if (k == 20u) { (*g).helper = max((*g).helper, from_.helper); }
  else if (k == 21u) { (*g).repair = max((*g).repair, from_.repair); }
  else {
    // Small parts that no other part has to carry.
    var small = array<u32, 6>(WALL, PROTEASOMES, PUMPS, FLAGELLA, STORAGE_VACUOLE, FILAMENTS);
    let part = small[k - 22u];
    if (from_.want[part / 4u][part % 4u] > 0.0) { invent(g, part); }
  }
  settle(g);
}
// Someone near this place, by lot, or `me` if nobody is there.
fn neighbour(me: u32, pos: vec2f) -> u32 {
  let at = grid_of(pos);
  let from_ = starts[at]; let to = starts[at + 1u];
  if (to <= from_) { return me; }
  let who = sorted[from_ + u32(roll() * f32(to - from_)) % (to - from_)].z & ID;
  return select(me, who, cells[who].alive == 1u);
}
// Salt, pressure, alarm, slime mats, living in others, how fast it learns, and how long a life lasts.
fn harden(g: ptr<function, Species>) {
  let k = u32(roll() * 9.0) % 9u;
  let by = (roll() - 0.45) * 0.5;
  if (k < 4u) { (*g).sea[k] = clamp((*g).sea[k] + by, 0.0, 1.0); }
  else if (k == 4u) { if ((*g).size < 500.0 || (*g).lodge.x > 0.0) { (*g).lodge.x = clamp((*g).lodge.x + by, 0.0, 1.0); } }
  else if (k == 5u) { (*g).lodge.y = clamp((*g).lodge.y + by, 0.0, 1.0); }
  else { (*g).life = clamp((*g).life * exp((roll() - 0.5) * 0.6), 80.0, 3000.0); }
}
fn mutate(g: ptr<function, Species>) {
  if (roll() < 0.1) { harden(g); return; }
  if (roll() < 0.15) { rewire(g); return; }
  if (roll() < 0.12) { rearm(g); return; }
  if (roll() < 0.12) { reshape(g); return; }
  if (roll() < 0.15) { retool(g); return; }
  if (roll() < 0.18) { vary(g); return; }
  if (roll() < 0.06) { brew(g); return; }
  let what = roll();
  let k = u32(roll() * f32(PARTS)) % PARTS;
  let had = (*g).want[k / 4u][k % 4u];
  if (what < 0.62) {
    // More or less of one part. If the cell doesn't have it, nothing happens, as with most mistakes.
    (*g).want[k / 4u][k % 4u] = had * exp((roll() - 0.5) * 1.2);
  } else if (what < 0.74) {
    (*g).size = clamp((*g).size * exp((roll() - 0.5) * 0.5), 40.0, 1150.0);
  } else if (what < 0.80) {
    (*g).taste = clamp((*g).taste + (roll() - 0.5) * 0.5, 0.0, 1.0);
  } else if (what < 0.86) {
    // A copied gene that drifted apart makes something new.
    invent(g, k);
  } else if (what < 0.91) {
    if (had < 0.02) { (*g).want[k / 4u][k % 4u] = 0.0; }
  } else if (what < 0.955) {
    if ((*g).skin_light > 0.0) { (*g).skin_light = min((*g).skin_light * exp((roll() - 0.5) * 0.5), 0.5); }
    else if (roll() < 0.1) { (*g).skin_light = 0.06; }
  } else {
    if ((*g).skin_vent > 0.0) { (*g).skin_vent = min((*g).skin_vent * exp((roll() - 0.5) * 0.5), 1.0); }
    else if (roll() < 0.1) { (*g).skin_vent = 0.1; }
  }
  // The colour drifts. In plants it is that of the chloroplasts, and now and then it changes more.
  (*g).hue = fract((*g).hue + (roll() - 0.5) * select(0.02, 0.12, (*g).want[2].y > 0.01 && roll() < 0.3) + 1.0);
  settle(g);
}
// Makes a set of genes whole again after a change.
fn settle(g: ptr<function, Species>) {
  // The nucleolus lies in the nucleus, and the rough ER grows out of its skin. Spindles need tracks.
  if ((*g).want[0].z == 0.0) { (*g).want[0].w = 0.0; (*g).want[1].y = 0.0; }
  if ((*g).want[4].y == 0.0) { (*g).want[4].x = 0.0; }
  // What a guest turned into goes with it.
  if ((*g).want[2].x == 0.0) { (*g).guest.x = 0.0; (*g).guest.z = 0.0; }
  if ((*g).want[2].y == 0.0) { (*g).guest.y = 0.0; }
  // No cell lives without a membrane and ribosomes. All shares together make one body.
  (*g).want[0].x = max((*g).want[0].x, 0.05);
  (*g).want[1].x = max((*g).want[1].x, 0.04);
  var total = 0.0;
  for (var n = 0u; n < 6u; n++) { total += dot((*g).want[n], vec4f(1.0)); }
  for (var n = 0u; n < 6u; n++) { (*g).want[n] /= total; }
  // The way of life follows from the parts: eaters need food vacuoles and lysosomes.
  if ((*g).want[3].x > 0.03 && (*g).want[2].z > 0.03) { (*g).kind = select(1u, 2u, (*g).taste > 0.5); }
  else { (*g).kind = select(3u, 0u, (*g).want[2].y > 0.01); }
}
// How different two sets of genes are. The same sum as `distance` in species.rs.
fn far(a: ptr<function, Species>, t: u32) -> f32 {
  var d = select(0.15, 0.0, (*a).kind == species[t].kind);
  for (var n = 0u; n < 6u; n++) { d += dot(abs((*a).want[n] - species[t].want[n]), vec4f(1.0)); }
  d += 0.5 * abs(log(max((*a).size, 1.0) / max(species[t].size, 1.0)));
  for (var n = 0u; n < 3u; n++) { d += 0.04 * abs((*a).switches[n].w - species[t].switches[n].w); }
  d += 0.15 * abs((*a).warm - species[t].warm) + 0.06 * (abs((*a).helper - species[t].helper) + abs((*a).repair - species[t].repair));
  d += 0.06 * (dot(abs((*a).form - species[t].form), vec4f(1.0)) + dot(abs((*a).coat - species[t].coat), vec4f(1.0)) + abs((*a).rear - species[t].rear) + abs((*a).spikes - species[t].spikes));
  d += 0.06 * (dot(abs((*a).arms - species[t].arms), vec4f(1.0)) + abs((*a).glow - species[t].glow));
  d += 0.05 * (dot(abs((*a).eat - species[t].eat) + abs((*a).walls - species[t].walls) + abs((*a).cut - species[t].cut) + abs((*a).skin - species[t].skin), vec4f(1.0))
    + 2.0 * abs((*a).ether - species[t].ether) + abs((*a).outside - species[t].outside) + abs((*a).leftover - species[t].leftover) + abs((*a).odor - species[t].odor) + abs((*a).ill.y - species[t].ill.y) + dot(abs((*a).bond - species[t].bond), vec4f(1.0)) + dot(abs((*a).guest - species[t].guest) + abs((*a).pact - species[t].pact) + abs((*a).sea - species[t].sea) + abs((*a).lodge - species[t].lodge), vec4f(1.0)));
  d += 0.05 * abs(log(max((*a).life, 1.0) / max(species[t].life, 1.0)));
  for (var n = 0u; n < 7u; n++) { d += 0.04 * dot(abs((*a).kinds[n] - species[t].kinds[n]), vec4f(1.0)); }
  d += 0.3 * abs((*a).taste - species[t].taste) + 0.15 * abs((*a).cannibal - species[t].cannibal);
  return d + 0.5 * (abs((*a).skin_light - species[t].skin_light) + abs((*a).skin_vent - species[t].skin_vent));
}
// The species of a newborn: that of its mother, unless it drifted too far from it.
fn sort_out(g: ptr<function, Species>, mother: u32) -> u32 {
  if (far(g, mother) < SPLIT) { return mother; }
  var best = mother;
  var least = SPLIT;
  // Look at the parents of eight species at once, since the card waits for each look.
  for (var t = 0u; t < TABLE; t += 8u) {
    let near = vec4f(species[t].home, species[t + 1u].home, species[t + 2u].home, species[t + 3u].home) == vec4f(f32(mother));
    let next = vec4f(species[t + 4u].home, species[t + 5u].home, species[t + 6u].home, species[t + 7u].home) == vec4f(f32(mother));
    if (!any(near) && !any(next)) { continue; }
    for (var k = t; k < t + 8u; k++) {
      if (species[k].size > 0.0 && species[k].home == f32(mother)) {
        let d = far(g, k);
        if (d < least) { least = d; best = k; }
      }
    }
  }
  if (best == mother) {
    // Nobody like it yet: tell the tree of life.
    let n = atomicAdd(&stats[S_STRAYS], 1u);
    if (n < STRAYS) {
      let at = S_STRAY_GENES + n * (4u + GENES);
      atomicStore(&stats[at], mother);
      var row = in_a_row(g);
      row[31] = -1.0;
      for (var k = 0u; k < GENES; k++) { atomicStore(&stats[at + 4u + k], bitcast<u32>(row[k])); }
    }
  }
  return best;
}

@compute @workgroup_size(64)
fn divide(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  if (cells[id.x].alive == 0u || cells[id.x].divide < 1.0) { return; }
  var c = cells[id.x];
  let left = atomicSub(&free[0], 1);
  if (left <= 0) { atomicAdd(&free[0], 1); return; }
  let slot = u32(atomicLoad(&free[u32(left)]));
  var d = c;
  for (var k = 0u; k < PARTS; k++) { d.org[k] = c.org[k] / 2; c.org[k] -= d.org[k]; }
  d.sugar = c.sugar / 2; c.sugar -= d.sugar;
  d.pyruvate = c.pyruvate / 2; c.pyruvate -= d.pyruvate;
  d.lactate = c.lactate / 2; c.lactate -= d.lactate;
  d.starch = c.starch / 2; c.starch -= d.starch;
  d.lipid = c.lipid / 2; c.lipid -= d.lipid;
  d.amino = c.amino / 2; c.amino -= d.amino;
  d.ammonium = c.ammonium / 2; c.ammonium -= d.ammonium;
  d.phosphate = c.phosphate / 2; c.phosphate -= d.phosphate;
  d.nucleo = c.nucleo / 2; c.nucleo -= d.nucleo;
  d.mrna = c.mrna / 2; c.mrna -= d.mrna;
  d.dna = c.dna / 2; c.dna -= d.dna;
  d.raw = c.raw / 2; c.raw -= d.raw;
  d.folded = c.folded / 2; c.folded -= d.folded;
  d.packed = c.packed / 2; c.packed -= d.packed;
  d.waste = c.waste / 2; c.waste -= d.waste;
  d.gut_c = c.gut_c / 2; c.gut_c -= d.gut_c;
  d.gut_n = c.gut_n / 2; c.gut_n -= d.gut_n;
  d.gut_p = c.gut_p / 2; c.gut_p -= d.gut_p;
  d.o2 = c.o2 / 2; c.o2 -= d.o2;
  d.co2 = c.co2 / 2; c.co2 -= d.co2;
  d.shell = c.shell / 2; c.shell -= d.shell; d.iron = c.iron / 2; c.iron -= d.iron;
  d.anchor_x = 0.0; d.anchor_y = 0.0;
  d.na = c.na / 2; c.na -= d.na;
  d.k = c.k / 2; c.k -= d.k;
  c.volume *= 0.5; d.volume = c.volume; c.peroxide *= 0.5; d.peroxide = c.peroxide; c.flash = 0.0; d.flash = 0.0;
  c.harm *= 0.5; d.harm = c.harm; c.venom *= 0.7; d.venom = c.venom; c.spark = 0.0; d.spark = 0.0;
  c.atp *= 0.5; d.atp = c.atp;
  c.divide = 0.0; d.divide = 0.0;
  let age = c.age;
  c.age = 0.0; d.age = 0.0;
  c.meals = 0.0; d.meals = 0.0;
  c.generation += 1u; d.generation = c.generation;
  d.parent = c.seed; c.parent = c.seed;
  dice = pcg(c.seed ^ P.tick);
  d.seed = pcg(dice + 1u); c.seed = pcg(dice + 2u);
  // The daughters start where the two halves of the pinched cell were.
  let along = vec2f(cos(c.angle), sin(c.angle)) * c.radius * 0.95;
  let r = radius_of(body(&c));
  let mid = c.pos;
  c.pos = vec2f(mid.x + along.x, clamp(mid.y + along.y, r, P.world.y - r));
  d.pos = vec2f(mid.x - along.x, clamp(mid.y - along.y, r, P.world.y - r));
  slim = r < PORE;
  if (solid(c.pos)) { c.pos = mid; }
  if (solid(d.pos)) { d.pos = mid; }
  c.pos.x = clamp(c.pos.x - P.world.x * floor(c.pos.x / P.world.x), 0.0, P.world.x - 0.001);
  d.pos.x = clamp(d.pos.x - P.world.x * floor(d.pos.x / P.world.x), 0.0, P.world.x - 0.001);
  c.prev = c.pos; d.prev = d.pos;
  c.radius = r; d.radius = r;
  d.angle = c.angle + 3.1415927;
  for (var k = 0u; k < 4u; k++) { c.soft[k] = 0u; d.soft[k] = 0u; }
  tally(id.x, 0u);
  let grew = S_GREW + min(species[TABLE + id.x].kind, 3u) * 3u;
  atomicAdd(&stats[grew], 1u); atomicAdd(&stats[grew + 1u], u32(age)); atomicAdd(&stats[grew + 2u], u32(16.0 * c.burnt / f32(max(body(&c), 1))));
  c.burnt = 0.0; d.burnt = 0.0; d.lodgers = 0.0;
  d.glass = c.glass / 2; c.glass -= d.glass;
  // Whoever divides inside another cell stays there with both daughters. Nothing out there touches the new one.
  if (c.host != 0u) { push[slot * 3u] = vec4f(0.0); push[slot * 3u + 1u] = vec4f(0.0); push[slot * 3u + 2u] = vec4f(0.0); }
  // One daughter keeps the genes as they were, the other may carry a mistake.
  var g = species[TABLE + id.x];
  var other_brain = id.x;
  // In hard times it takes over a stretch of the DNA of another cell of its kind, so good ideas can meet.
  let hard = clamp(d.harm + 2.0 * abs(d.stress) + 0.3 * abs(d.virus), 0.0, 1.0);
  if (g.bond.x > 0.0 && roll() < g.bond.x * (0.1 + 0.6 * hard)) {
    let mate = neighbour(id.x, mid);
    if (mate != id.x && cells[mate].species == c.species) { cross_over(&g, TABLE + mate); other_brain = mate; atomicAdd(&stats[S_MATED], 1u); }
  }
  // Jumping genes copy themselves, unless the cell keeps its DNA in good order. Each jump can break something.
  if (g.ill.w > 0.0) { g.ill.w = clamp(g.ill.w + 0.02 * roll() - 0.025 * g.repair * roll(), 0.0, 1.0); }
  // Broken DNA is copied wrongly, so cells that divide before they have mended it make more mistakes.
  if (roll() < P.mutation * (1.0 + 3.0 * d.harm) * (1.0 + 1.5 * g.kinds[5].z - 0.7 * g.kinds[5].y) * (1.0 + g.ill.w)) { mutate(&g); mutate(&g); }
  if (g.want[0].z == 0.0 && roll() < P.mutation * (1.0 - 0.8 * g.ill.y)) { let who = neighbour(id.x, mid); if (who != id.x) { pick_up(&g, who); } }
  species[TABLE + slot] = g;
  d.species = sort_out(&g, c.species);
  cells[id.x] = c;
  cells[slot] = d;
  for (var n = 0u; n < SIGNALS; n++) { signals[slot * SIGNALS + n] = signals[id.x * SIGNALS + n]; }
  // The brains of both parents mix, too: one stretch of links comes from the other one.
  let part = u32(roll() * f32(LINKS)); let many = select(0u, LINKS / 8u + u32(roll() * f32(LINKS) * 0.4), other_brain != id.x);
  for (var n = 0u; n < LINKS; n++) {
    let from_ = select(id.x, other_brain, (n + LINKS - part) % LINKS < many);
    links[slot * LINKS + n] = vec2u(links[from_ * LINKS + n].x, 0u);
  }
  if (roll() < P.mutation) {
    // The control network changes too: a link gets stronger or weaker, or connects something else.
    // Most links are weak and change nothing that shows, so it is mostly the strongest of a few that changes. Another
    // one, any of them, may connect something new.
    var at = slot * LINKS + u32(roll() * f32(LINKS)) % LINKS;
    for (var t = 0u; t < 3u; t++) {
      let other = slot * LINKS + u32(roll() * f32(LINKS)) % LINKS;
      if (abs(unpack2x16snorm(links[other].x).y) > abs(unpack2x16snorm(links[at].x).y)) { at = other; }
    }
    let old = links[at].x;
    let strength = unpack2x16snorm(old).y + (roll() + roll() - 1.0) * 0.2;
    links[at].x = (old & 0xffffu) | (pack2x16snorm(vec2f(0.0, strength)) & 0xffff0000u);
    if (roll() < 0.35) {
      let new_at = slot * LINKS + u32(roll() * f32(LINKS)) % LINKS;
      let w = (roll() + roll() - 1.0) * 0.4;
      links[new_at].x = any_signal() | (any_thought() << 8u) | (pack2x16snorm(vec2f(0.0, w)) & 0xffff0000u);
    }
    // A thought learns to remember, or a whole thought is copied.
    if (roll() < 0.12) { let t = a_thought(); links[slot * LINKS + u32(roll() * f32(LINKS)) % LINKS].x = t | (t << 8u) | (pack2x16snorm(vec2f(0.0, 0.6 * roll())) & 0xffff0000u); }
    if (roll() < 0.12) { copy_thought(slot); }
  }
  shorten(slot);
  atomicAdd(&stats[S_BORN], 1u);
  // A watched cell lives on as the daughter that stays in its place.
  if (watched(c.parent, c.parent)) {
    let pet = atomicLoad(&stats[S_WATCHED + PET]) == c.parent;
    for (var k = 0u; k < WATCHED; k++) { if (atomicLoad(&stats[S_WATCHED + k]) == c.parent) { atomicStore(&stats[S_WATCHED + k], c.seed); } }
    let n = atomicAdd(&stats[S_OWN], 1u);
    if (n < OWN_NOTES) { write_note(S_OWN_NOTES + n * 8u, BORN, id.x, c.parent, c.species, slot, c.seed, d.species, mid); }
    if (pet) {
      // The other daughter of the pet is followed too, if there is a free seat.
      for (var k = PET + 1u; k < WATCHED; k++) {
        if (atomicLoad(&stats[S_WATCHED + k]) != 0u) { continue; }
        let n = atomicAdd(&stats[S_OWN], 1u);
        if (n < OWN_NOTES) {
          atomicStore(&stats[S_WATCHED + k], d.seed);
          write_note(S_OWN_NOTES + n * 8u, CHILD, slot, d.seed, d.species, k, c.seed, c.species, mid);
        }
        break;
      }
    }
  }
  atomicAdd(&stats[S_FATES + c.species * FATES + BORN], 1u);
}

// ---- 9. death: the body falls apart into the water ----
@compute @workgroup_size(64)
fn die(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  if (cells[id.x].alive == 0u || cells[id.x].health > 0.0) { return; }
  var c = cells[id.x];
  let at = spot(c.pos);
  // What the water around it was like, before its own insides spill into it.
  let stale = look(at, BROTH) / PATCH_VOLUME;
  let nit = look(at, NITROGEN);
  let oxy = f32(c.o2) / max(c.volume, 1.0);
  // Walls of cellulose and chitin leave tough fibers.
  let fibrous = wall_kinds(species[TABLE + id.x].walls);
  let strands = i32(f32(c.org[WALL]) * 2.0 * (fibrous.x + fibrous.z));
  give(at, FIBER, strands);
  give(at, DEBRIS_C, carbon(&c) - strands);
  give(at, DEBRIS_N, nitrogen(&c));
  give(at, PHOSPHATE, phosphorus(&c));
  spill(&c, at);
  let b = f32(max(body(&c), 1));
  let old = c.age > species[TABLE + id.x].life;
  if (c.virus >= 1.0) {
    // Its viruses are out. Copies are never perfect, so they slowly come to fit other skins.
    dice = pcg(c.seed ^ (P.tick * 961748941u));
    let n = clamp(b * 0.3, 15.0, 250.0);
    let strain = clamp(c.strain + (roll() + roll() - 1.0) * 0.07, 0.0, 1.0);
    atomicAdd(&water[at + VIRUS], i32(n) | (i32(n * strain) << 16u));
  }
  let killer = select(0u, eater_of(id.x), is_torn(id.x) && tears(max(eater_of(id.x), 1u) - 1u));
  atomicAdd(&stats[select(select(S_STARVED, S_OLD, old), S_EATEN, killer != 0u)], 1u);
  // The likeliest cause, from the state it was in.
  var cause = CROWDED;
  if (c.health < -0.5) { cause = REMOVED; }
  else if (c.virus >= 1.0) { cause = LYSED; }
  else if (killer != 0u) { cause = EATEN; }
  else if (old) { cause = OLD_AGE; }
  else if (c.venom > 0.2 || holes_of(id.x) > 0.3) { cause = VENOMOUS; }
  else if (c.atp <= 0.0) { cause = STARVED; }
  else if (sourness(at) > 1.0 || stale > 0.9) { cause = ACID; }
  else if (c.volume / b > 1.45 && c.rest == 0.0) { cause = BURST; }
  else if (c.peroxide / b > 0.03 || nit > 500.0 || (species[TABLE + id.x].guest.w > 0.3 && oxy > 0.25)) { cause = POISONED; }
  else if (burns(c.pos, f32(c.org[WALL]) / b, c.rest + 4.0 * f32(c.shell) / b + species[TABLE + id.x].coat.z) > 0.3) { cause = SUNBURN; }
  else if (c.stress > 0.1 || c.stress < -0.15) { cause = WEATHER; }
  else if (c.harm > 1.0) { cause = BROKEN; }
  var ends = array<u32, 16>(1u, 2u, 3u, 5u, 6u, 7u, 7u, 6u, 6u, 6u, 5u, 5u, 7u, 7u, 7u, 4u);
  if (cause != REMOVED) { tally(id.x, ends[cause]); }
  if (killer != 0u) {
    let by = cells[killer - 1u].species;
    atomicAdd(&stats[S_FATES + by * FATES + FED], 1u);
    log_it(cause, id.x, c.seed, c.species, killer - 1u, cells[killer - 1u].seed, by, c.pos);
  } else { log_it(cause, id.x, c.seed, c.species, 0xffffffffu, 0u, 0u, c.pos); }
  release_slot(id.x);
}

// ---- counting everything ----
// ---- what the player does, see god.rs ----
// The tray lies where the links of the first cells were: what to do and to whom, a place, genes, then links.
const HEAL = 1u; const BREED = 2u; const REMOVE = 3u; const EDIT = 4u; const COPY = 5u; const REWIRE = 8u;
const TRAY_HEAD = 72u;
fn tray_genes() -> Species {
  var v: array<f32, GENES>;
  for (var n = 0u; n < GENES / 2u; n++) { let q = founder_links[4u + n]; v[n * 2u] = bitcast<f32>(q.x); v[n * 2u + 1u] = bitcast<f32>(q.y); }
  var g: Species;
  for (var n = 0u; n < 6u; n++) { g.want[n] = vec4f(v[n * 4u], v[n * 4u + 1u], v[n * 4u + 2u], v[n * 4u + 3u]); }
  g.size = v[24]; g.hue = v[25]; g.life = v[26]; g.kind = bitcast<u32>(v[27]);
  g.skin_light = v[28]; g.skin_vent = v[29]; g.taste = v[30]; g.home = v[31];
  for (var n = 0u; n < 3u; n++) { g.switches[n] = vec4f(v[32u + n * 4u], v[33u + n * 4u], v[34u + n * 4u], v[35u + n * 4u]); }
  g.warm = v[44]; g.helper = v[45]; g.repair = v[46]; g.glow = v[47];
  g.arms = vec4f(v[48], v[49], v[50], v[51]);
  g.form = vec4f(v[52], v[53], v[54], v[55]); g.coat = vec4f(v[56], v[57], v[58], v[59]);
  g.rear = v[60]; g.spikes = v[61]; g.nitro = v[62]; g.cannibal = v[63];
  g.eat = vec4f(v[64], v[65], v[66], v[67]); g.walls = vec4f(v[68], v[69], v[70], v[71]);
  g.cut = vec4f(v[72], v[73], v[74], v[75]); g.skin = vec4f(v[76], v[77], v[78], v[79]);
  g.ether = v[80]; g.outside = v[81]; g.leftover = v[82]; g.odor = v[83];
  for (var n = 0u; n < 7u; n++) { g.kinds[n] = vec4f(v[84u + n * 4u], v[85u + n * 4u], v[86u + n * 4u], v[87u + n * 4u]); }
  g.ill = vec4f(v[112], v[113], v[114], v[115]); g.bond = vec4f(v[116], v[117], v[118], v[119]);
  g.guest = vec4f(v[120], v[121], v[122], v[123]); g.pact = vec4f(v[124], v[125], v[126], v[127]);
  g.sea = vec4f(v[128], v[129], v[130], v[131]); g.lodge = vec4f(v[132], v[133], v[134], v[135]);
  return g;
}
@compute @workgroup_size(64)
fn touch_cells(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= P.capacity) { return; }
  if (cells[i].alive == 0u) { return; }
  let what = founder_links[0].x;
  let slot = founder_links[0].y;
  if (slot == 0xffffffffu) {
    var d = cells[i].pos - bitcast<vec2f>(founder_links[2]);
    d.x -= P.world.x * round(d.x / P.world.x);
    if (length(d) > bitcast<f32>(founder_links[3].x)) { return; }
  } else if (slot == 0xfffffffeu) {
    // Everyone of one species.
    if (cells[i].species != founder_links[1].x) { return; }
  } else if (i != slot || cells[i].seed != founder_links[1].x) { return; }
  var c = cells[i];
  let b = body(&c);
  if (what == HEAL) {
    cells[i].health = 1.0;
    cells[i].atp = f32(b);
    cells[i].peroxide = 0.0;
    cells[i].harm = 0.0;
    cells[i].venom = 0.0;
    cells[i].virus = 0.0;
    cells[i].rest = 0.0;
    cells[i].age = min(c.age, 0.3 * species[TABLE + i].life);
  } else if (what == BREED) {
    if (c.divide <= 0.0 && b >= 40) { cells[i].divide = 0.001; cells[i].rest = 0.0; }
  } else if (what == REMOVE) {
    cells[i].health = -1.0;
  } else if (what == EDIT) {
    species[TABLE + i] = tray_genes();
    cells[i].species = founder_links[1].y;
  } else if (what == REWIRE) {
    for (var k = 0u; k < LINKS; k++) {
      let new_ = founder_links[TRAY_HEAD + k].x;
      let l = i * LINKS + k;
      // What it learned belongs to the old link.
      if (links[l].x != new_) { links[l] = vec2u(new_, 0u); }
    }
    shorten(i);
  }
}
// Pours something into the water, or leads it toward some amounts, see shape.rs. The numbers of all substances lie in the tray.
@compute @workgroup_size(256)
fn pour(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= patches() || rock_of(ground[id.x]) > 0.0) { return; }
  var d = (vec2f(vec2u(id.x % P.water_w, id.x / P.water_w)) + 0.5) * 2.0 - bitcast<vec2f>(founder_links[2]);
  d.x -= P.world.x * round(d.x / P.world.x);
  let much = 1.0 - dot(d, d) / pow(bitcast<f32>(founder_links[3].x), 2.0);
  if (much <= 0.0) { return; }
  dice = pcg(P.tick * 7919u + id.x);
  let at = (P.water_side * patches() + id.x) * CHANNELS;
  for (var k = 0u; k < WAYS; k++) {
    let n = bitcast<i32>(founder_links[4u + k / 2u][k % 2u]);
    if (k == VIRUS) {
      // Two numbers in one: how many, and the sum of the marks that they fit.
      let many = min(whole(f32(n & 0xffff) * much), 20000);
      if (n > 0 && atomicLoad(&water[at + k]) < 0x10000 * 20000) { atomicAdd(&water[at + k], many | (i32(f32(many) * f32(n >> 16u) / 1000.0) << 16u)); }
      continue;
    }
    let had = max(atomicLoad(&water[at + k]), 0);
    var more = f32(n) * much;
    if (founder_links[0].y == 1u) { more = select(f32(n - had) * 0.35 * much, 0.0, n < 0); }
    atomicStore(&water[at + k], max(had + i32(floor(more + roll())), 0));
  }
}
@compute @workgroup_size(1)
fn add_cells() {
  let copy = founder_links[0].x == COPY;
  let source = founder_links[0].y;
  var model: Cell;
  var genes: Species;
  if (copy) {
    if (source >= P.capacity) { return; }
    model = cells[source];
    if (model.alive == 0u || model.seed != founder_links[1].x) { return; }
    genes = species[TABLE + source];
  } else { genes = tray_genes(); }
  let at = bitcast<vec2f>(founder_links[2]);
  let radius = bitcast<f32>(founder_links[3].x);
  dice = pcg(P.tick * 2654435769u + founder_links[2].x + founder_links[2].y * 31u);
  for (var n = 0u; n < founder_links[3].y; n++) {
    var p = at;
    for (var t = 0u; t < 30u; t++) {
      let a = roll() * 6.2831853;
      p = at + vec2f(cos(a), sin(a)) * radius * sqrt(roll());
      p = vec2f(clamp(p.x - P.world.x * floor(p.x / P.world.x), 0.0, P.world.x - 0.001), clamp(p.y, 2.0, P.world.y - 2.0));
      if (!solid(p)) { break; }
    }
    // Nobody can live inside rock.
    if (solid(p)) { continue; }
    let left = atomicSub(&free[0], 1);
    if (left <= 0) { atomicAdd(&free[0], 1); return; }
    let slot = u32(atomicLoad(&free[u32(left)]));
    var c = model;
    if (!copy) {
      build(&c, genes);
      c.species = founder_links[1].y;
      c.radius = radius_of(body(&c));
    }
    c.pos = p; c.prev = p;
    c.alive = 1u; c.health = 1.0; c.divide = 0.0; c.rest = 0.0; c.age = 0.0; c.meals = 0.0;
    c.angle = roll() * 6.2831853;
    c.host = 0u; c.host_seed = 0u; c.lodgers = 0.0; c.burnt = 0.0;
    c.generation = 1u; c.parent = model.seed;
    c.seed = pcg(dice + n);
    species[TABLE + slot] = genes;
    cells[slot] = c;
    for (var k = 0u; k < SIGNALS; k++) { var v = 0.0; if (copy) { v = signals[source * SIGNALS + k]; } signals[slot * SIGNALS + k] = v; }
    for (var k = 0u; k < LINKS; k++) {
      var l = founder_links[TRAY_HEAD + k];
      if (copy) { l = links[source * LINKS + k]; }
      links[slot * LINKS + k] = l;
    }
    shorten(slot);
  }
}

@compute @workgroup_size(256)
fn stats_clear(@builtin(global_invocation_id) id: vec3u) {
  if (id.x == S_BORN + TABLE + 16u) { atomicStore(&stats[S_SILICA], 0u); atomicStore(&stats[S_LODGERS], 0u); atomicStore(&stats[S_SILICA + 2u], 0u); }
  if (id.x >= S_BORN + TABLE + 16u) { return; }
  // What lies between the counts and the cysts lasts for the whole life of a world.
  let at = select(id.x, S_CYSTS + id.x - S_BORN, id.x >= S_BORN);
  atomicStore(&stats[at], select(0u, 0xffffffffu, at == 4u));
}
@compute @workgroup_size(64)
fn stats_cells(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  // What was swallowed in this step and hasn't arrived yet. Between whole steps there is none.
  let way = vec3i(atomicLoad(&meals[id.x * 8u]), atomicLoad(&meals[id.x * 8u + 1u]), atomicLoad(&meals[id.x * 8u + 2u]));
  if (any(way != vec3i(0))) { atomicAdd(&stats[1], u32(way.x)); atomicAdd(&stats[2], u32(way.y)); atomicAdd(&stats[8], u32(way.z)); }
  var c = cells[id.x];
  if (c.alive == 0u) { return; }
  atomicAdd(&stats[0], 1u);
  atomicAdd(&stats[1], u32(carbon(&c)));
  atomicAdd(&stats[2], u32(nitrogen(&c)));
  atomicAdd(&stats[1], u32(c.co2 + c.shell));
  atomicAdd(&stats[3], u32(c.o2 + c.co2 + c.shell));
  atomicAdd(&stats[8], u32(phosphorus(&c)));
  atomicAdd(&stats[9], u32(c.na));
  atomicAdd(&stats[10], u32(c.k));
  atomicAdd(&stats[15], u32(c.iron));
  atomicAdd(&stats[S_SILICA], u32(c.glass)); atomicAdd(&stats[S_LODGERS], u32(c.host != 0u));
  atomicAdd(&stats[S_SPECIES + c.species], 1u);
  atomicAdd(&stats[S_KINDS + species[TABLE + id.x].kind], 1u);
  if (c.rest > 0.0) { atomicAdd(&stats[7], 1u); atomicAdd(&stats[S_CYSTS + c.species], 1u); }
  // The cell nearest to where the player clicked.
  let d = distance(c.pos, P.pick) - c.radius;
  if (d < 6.0) { atomicMin(&stats[4], (u32((d + 2.0) * 1000.0) << 19u) | id.x); }
}
@compute @workgroup_size(256)
fn stats_water(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) n: vec3u) {
  if (id.x >= patches()) { return; }
  let a = (P.water_side * patches() + id.x) * CHANNELS;
  atomicAdd(&stats[1], u32(atomicLoad(&water[a + CO2]) + atomicLoad(&water[a + SUGAR]) + atomicLoad(&water[a + DEBRIS_C]) + atomicLoad(&water[a + BROTH]) + atomicLoad(&water[a + FIBER]) + atomicLoad(&water[a + METHANE]) + atomicLoad(&water[a + CHALK])));
  atomicAdd(&stats[2], u32(atomicLoad(&water[a + NITROGEN]) + atomicLoad(&water[a + DEBRIS_N]) + atomicLoad(&water[a + NITRATE])));
  atomicAdd(&stats[3], u32(atomicLoad(&water[a + OXYGEN]) + atomicLoad(&water[a + CO2]) + atomicLoad(&water[a + NITRATE]) + atomicLoad(&water[a + CHALK])));
  atomicAdd(&stats[5], u32(atomicLoad(&water[a + OXYGEN])));
  atomicAdd(&stats[8], u32(atomicLoad(&water[a + PHOSPHATE])));
  atomicAdd(&stats[9], u32(atomicLoad(&water[a + SALT])));
  atomicAdd(&stats[10], u32(atomicLoad(&water[a + POTASSIUM])));
  atomicAdd(&stats[6], u32(atomicLoad(&water[a + NITROGEN])));
  atomicAdd(&stats[15], u32(atomicLoad(&water[a + IRON]) + atomicLoad(&water[a + RUST])));
  atomicAdd(&stats[S_SILICA], u32(atomicLoad(&water[a + SILICA]))); atomicAdd(&stats[S_SILICA + 2u], u32(atomicLoad(&water[a + SILICA])));
  // What the sea is like, in the order of `Sea` in world.rs.
  if (!closed(ground[id.x])) {
    var all = array<u32, 8>(CO2, NITRATE, METHANE, RUST, CHALK, SULFIDE, IRON, BROTH);
    for (var k = 0u; k < 8u; k++) { atomicAdd(&stats[S_SEA + k], u32(max(atomicLoad(&water[a + all[k]]), 0))); }
    atomicAdd(&stats[S_SEA + 8u], u32(max(atomicLoad(&water[a + HEAT]), 0)) / 10u);
    atomicAdd(&stats[S_SEA + 9u], 1u);
    atomicAdd(&stats[S_SEA + 10u], u32(sourness(a) > 0.0));
    atomicAdd(&stats[S_SEA + 11u], u32(look(a, OXYGEN) < 60.0));
    if (id.x < P.water_w) { atomicAdd(&stats[S_SEA + 12u], u32(max(atomicLoad(&water[a + HEAT]), 0)) / 10u); atomicAdd(&stats[S_SEA + 13u], 1u); }
  }
  if (id.x == 0u) {
    let co2 = u32(atomicLoad(&water[air() + CO2])); let o2 = u32(atomicLoad(&water[air() + OXYGEN])); let n2 = u32(atomicLoad(&water[air() + NITROGEN]));
    let gas = u32(atomicLoad(&water[air() + AIR_METHANE]));
    atomicStore(&stats[S_SEA + 14u], n2); atomicStore(&stats[S_SEA + 15u], gas);
    atomicAdd(&stats[1], co2 + gas); atomicAdd(&stats[2], n2); atomicAdd(&stats[3], co2 + o2);
    atomicStore(&stats[S_AIR], co2); atomicStore(&stats[S_AIR + 1u], o2);
  }
}
