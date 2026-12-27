// Many cells drink from the same patch at once, so here the water only changes in ways that can't get in each other's way.
@group(0) @binding(8) var<storage, read_write> water: array<atomic<i32>>;
fn wet(i: u32) -> i32 { return atomicLoad(&water[i]); }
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
  var sp = species[s];
  var c: Cell;
  c.pos = P.world * select(vec2f(0.5, 0.12), bitcast<vec2f>(P.deep.zw), P.founders <= 1u);
  // The very first cell is one that fits the water it lives in.
  if (P.founders <= 1u) { sp.warm = climate_at(ground[patch_of(c.pos)], c.pos); }
  if (P.founders > 1u) {
    // Plants start in the light and vent cells at the vents, but nobody inside rock.
    // In a deep sea they all start in one part of it and above the border to the deep, close enough to find each other.
    // Those made for the brine or for the deep start there, if there is such a place.
    let salty = sp.sea.x > 0.8; let low = sp.sea.y > 0.55 && sp.skin_vent == 0.0;
    let far_off = salty || low;
    let part = select(bitcast<vec2f>(P.deep.zw), vec2f(0.0, 1.0), sp.skin_vent > 0.0 || far_off);
    let near = min(1.9 * f32(P.deep.x) / f32(P.water_h), 1.0);
    // Most look for water as warm as they are made for, too.
    for (var t = 0u; t < select(200u, 900u, far_off); t++) {
      c.pos = vec2f(fract(part.x + part.y * roll()), roll() * select(near * select(0.5, 0.35, sp.kind == 0u), 1.0, sp.skin_vent > 0.0 || far_off)) * (P.world - 8.0) + 4.0;
      if (t < 800u && ((salty && area_of(ground[patch_of(c.pos)]) != AREA_BRINE) || (low && c.pos.y < 0.75 * P.world.y))) { continue; }
      if (t < 120u && !far_off && abs(climate_at(ground[patch_of(c.pos)], c.pos) - sp.warm) > 0.12) { continue; }
      if (!solid(c.pos) && vent_of(ground[patch_of(c.pos)]) >= sp.skin_vent * 0.1) { break; }
    }
  }
  c.prev = c.pos;
  c.angle = roll() * 6.2831853;
  c.alive = 1u; c.species = s; c.seed = dice; c.health = 1.0; c.generation = 1u;
  build(&c, sp);
  species[TABLE + i] = sp;
  c.age = roll() * 60.0;
  if (P.founders <= 1u) {
    // All life to come hangs on this one, so it brings food for its first days: starch, which sinks, and fat, which floats,
    // so that it stays in the light.
    let b = body(&c);
    c.age = 0.0; c.starch = 5 * b / 4; c.lipid += 5 * b / 4; c.amino += b / 10; c.ammonium += b / 10; c.phosphate += b / 12; c.iron = b / 50;
  }
  c.radius = radius_of(body(&c));
  cells[i] = c;
  for (var n = 0u; n < LINKS; n++) { links[i * LINKS + n] = founder_links[s * LINKS + n]; }
}
@compute @workgroup_size(256)
fn init_water(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= patches()) { return; }
  let a = start_of(id.x);
  dice = pcg(id.x + 99u);
  let g = ground[id.x];
  if (closed(g)) { return; }
  atomicStore(&water[a + CO2], i32(f32(max(wet(air() + CO2), 0)) / f32(patches()) * (47.0 + 6.0 * roll())));
  // On some planets the deep is cut off: heavier, without oxygen and full of sulfide.
  let cut_off = P.brews[1].w * smoothstep(0.3, 0.45, depth_of(f32(id.x / P.water_w) * 2.0));
  atomicStore(&water[a + OXYGEN], i32(f32(max(wet(air() + OXYGEN), 0)) / f32(patches()) * (1.6 + 0.13 * roll()) * select(1.0, 0.1, area_of(g) == AREA_BRINE) * (1.0 - 0.98 * cut_off)));
  // The deep has little to live on.
  let poor = select(1.0, 0.12, id.x / P.water_w >= P.deep.x);
  atomicStore(&water[a + NITROGEN], i32((85.0 + 20.0 * roll()) * poor * P.brews[0].z));
  atomicStore(&water[a + SUGAR], i32(30.0 * roll()));
  atomicStore(&water[a + PHOSPHATE], i32((20.0 + 8.0 * roll()) * P.brews[0].z));
  atomicStore(&water[a + SALT], i32((1.0 + 0.3 * cut_off) * P.brews[0].y * (290.0 + 20.0 * roll()) * select(1.0, 3.5, area_of(g) == AREA_BRINE)));
  atomicStore(&water[a + POTASSIUM], i32(22.0 + 8.0 * roll()));
  atomicStore(&water[a + SULFIDE], i32(400.0 * vent_of(g) + (P.brews[1].y + 130.0 * cut_off) * (0.7 + 0.6 * roll())));
  atomicStore(&water[a + IRON], i32((7.0 + 3.0 * roll()) * P.brews[0].w));
  atomicStore(&water[a + SILICA], i32((12.0 + 6.0 * roll()) * P.brews[1].z));
  atomicStore(&water[a + HEAT], i32(1000.0 * climate_at(g, vec2f(f32(id.x % P.water_w), f32(id.x / P.water_w)) * 2.0)));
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
  if (c.mouth < 0.0 || c.divide > 0.0 || c.rest > 0.0 || c.org[FOOD_VACUOLES] == 0 || f32(c.gut_c) > b * 0.3 || f32(c.sugar + c.lipid + c.starch / 2) > b * 1.2) { power = 0.0; }
  // The skin around each meal comes from the cell's own skin and has to go back first, so a full cell bites more weakly.
  power *= 1.0 - 0.25 * min(f32(c.gut_c) / (0.3 * b), 1.0);
  // Poison numbs the mouth. What it hunts, plants or animals, is a matter of taste: who takes both is good at neither.
  power *= 1.0 - 0.8 * min(c.venom, 1.0);
  let g_at = TABLE + id.x;
  let likes = diet(species[g_at].taste);
  // Venom leaks out all the time, and darts carry more of it while the cell fires them.
  let arms = species[g_at].arms;
  // Algae of red tides brew most poison where phosphate runs short, since they can't grow anyway.
  let bitter = 0.6 + 1.2 * clamp(1.0 - f32(c.phosphate) / (0.05 * b), 0.0, 1.0) * f32(c.org[CHLOROPLASTS] > 0);
  let weapon = (1.0 - c.rest) * (0.05 * bitter * arms.y + f32(c.spark > 0.5 && c.packed > 0) * arms.x * (0.25 + 0.75 * arms.y));
  let slimy = species[g_at].skin.w;
  let job = job_of(c.seed, species[g_at].sea.w, c.kin);
  let defence = 2.5 * c.rest + (1.4 * min(f32(c.org[MEMBRANE]), 0.3 * b) + 1.2 * f32(c.org[FILAMENTS]) + 0.8 * f32(c.shell)) / b + 0.12
    // Long bodies and arms are hard to get into a mouth.
    + 0.05 * species[g_at].form.x + 0.08 * species[g_at].form.y + 0.25 * species[g_at].spikes * bristling(c.pos)
    // Slime slips away, and stiff skin gives no hold.
    + 0.25 * slimy + 0.12 * species[g_at].skin.y
    // In a mat of slime relatives cover each other.
    + 0.5 * species[g_at].sea.w * slimes(job) * c.kin;
  // Neighbours need all of this, and looking it up in the cells themselves would be slow. The place counts in parts of
  // the world, so that distances work across the seam. Its last bits are free: speed, cannibal, flash, docking and three bits of
  // the species go with x, and the weapon with y. Then slot, kind, two more bits of the species and radius. Then bites,
  // defence and the first bits of the species, 14 in all. See `strangers`.
  let place = vec2u(clamp(c.pos / P.world, vec2f(0.0), vec2f(0.9999999)) * 4294967296.0) & PLACE;
  let signs = u32(clamp(c.thrust * (1.0 - c.rest), 0.0, 1.0) * 3.0) | (u32(species[g_at].cannibal > 0.5) << 2u) | (u32(c.flash > 0.5) << 3u) | (u32(species[g_at].pact.x > 0.05 && c.rest == 0.0) << 4u) | (((c.species >> 9u) & 7u) << 5u);
  let armed = u32(min(weapon, 1.0) * 255.0 + 0.5);
  let key = id.x | (species[g_at].kind << 20u) | (((c.species >> 12u) & 3u) << 22u) | (u32(clamp(c.radius * 100.0, 0.0, 255.0)) << 24u);
  let more = vec3u(clamp(vec3f(power * likes, defence) / 4.0, vec3f(0.0), vec3f(1.0)) * vec3f(255.0, 127.0, 255.0) + 0.5);
  sorted[at] = vec4u(place.x | signs, place.y | armed, key, more.x | (more.y << 8u) | (more.z << 15u) | (c.species << 23u));
  // Only those who touch need the rest: enzymes, walls, and other ways to eat.
  var wall = wall_kinds(species[g_at].walls) * TOUGH * min(f32(c.org[WALL]) / b, 0.3);
  wall.w *= glazed(&c, species[g_at].walls);
  wall += vec4f(0.0, 0.0, 0.0, 0.35) * species[g_at].kinds[1].y;   // armour plates under the skin
  let ways = species[g_at].eat * (1.0 - c.rest);
  // Moulds sweat out a poison that only harms the mesh in the wall of bacteria: penicillin. The dead become scraps, which they
  // drink. Bit 2 says who can be harmed by it, and the last byte how much of it comes out.
  let mould = species[g_at].outside * f32(c.org[NUCLEUS] > 0 && c.org[CHLOROPLASTS] == 0) * (1.0 - c.rest);
  let meshed = c.org[NUCLEUS] == 0 && c.rest == 0.0 && wall_kinds(species[g_at].walls).y > 0.4 && f32(c.org[WALL]) > 0.02 * b;
  sorted[P.capacity + at] = vec4u(pack4x8unorm(species[g_at].cut), pack4x8unorm(wall / 3.0), pack4x8unorm(ways),
    u32(species[g_at].want[0].z > 0.0) | (u32(lodges(id.x) && c.rest == 0.0) << 1u) | (u32(clamp(species[g_at].sea.w * slimes(job), 0.0, 1.0) * 255.0) << 8u) | (u32(clamp(species[g_at].taste, 0.0, 1.0) * 255.0) << 16u)
      | (u32(meshed) << 2u) | (u32(clamp(mould, 0.0, 1.0) * 255.0) << 24u));
}

// ---- 2. contacts, and who swallows whom ----
const PLACE = vec2u(0xffffff00u, 0xffffff00u);
// Whether two cells in `sorted` are of different species.
fn strangers(a: vec4u, b: vec4u) -> bool { let d = a ^ b; return ((d.w >> 23u) | (d.x & 0xe0u) | (d.z & 0xc00000u)) != 0u; }
// The bits of a slot number, see MAX_CELLS in world.rs.
const ID = 0xfffffu;
// How well such a wall resists these enzymes.
fn holds_out(wall: u32, cut: u32) -> f32 { return 3.0 * dot(unpack4x8unorm(wall), 1.0 - 0.85 * unpack4x8unorm(cut)); }
// What a mouth has to be stronger than. The more armour there already is, the less a further layer adds, so a mouth that is made
// for it gets through anything. Without that, long worlds end with cells that nobody can eat.
fn tight_skin(armour: f32) -> f32 { return 1.1 * (1.0 - exp(-armour / 1.1)); }
// Bite for plants, bite for animals and defence of a cell in `sorted`.
fn strength_of(more: u32) -> vec3f { return vec3f(f32(more & 255u), f32((more >> 8u) & 127u) * 255.0 / 127.0, f32((more >> 15u) & 255u)) * (4.0 / 255.0); }
// Anyone can become prey: size, bite and skin decide. Only cannibals swallow their own species. `bite` is that of the eater for
// plants and for animals.
fn bites(bite: vec3f, size: f32, prey: u32, prey_size: f32, defence: f32) -> bool {
  return select(bite.x, bite.y, prey == 1u || prey == 2u) > defence && size > prey_size * 1.1;
}
fn times(a: vec2f, b: vec2f) -> vec2f { return vec2f(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x); }
// How bright the moon is in the night, from 0 to 1. Corals and many others spawn around a full moon.
fn moonlit() -> f32 { return smoothstep(0.16, 0.22, P.day) * (1.0 - smoothstep(0.27, 0.32, P.day)); }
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
const TORN = 0x100000u;
fn eater_of(i: u32) -> u32 { return bitcast<u32>(push[i * 3u].w) & ID; }
fn is_torn(i: u32) -> bool { return (bitcast<u32>(push[i * 3u].w) & TORN) != 0u; }
// How near prey is, right in front of the cell: 0 for none, up to 0.9.
fn prey_ahead(i: u32) -> f32 {
  return dot(unpack2x16snorm(bitcast<u32>(push[i * 3u + 2u].x)), vec2f(cos(cells[i].angle), sin(cells[i].angle)));
}
fn hurt_of(i: u32) -> f32 { return f32((bitcast<u32>(push[i * 3u].w) >> 21u) & 127u) / 63.0; }
fn holes_of(i: u32) -> f32 { return f32(bitcast<u32>(push[i * 3u].w) >> 28u) / 15.0; }
const LOOKS = 160u;                // the most neighbours that one cell looks at
const ENTERS = 0.05;               // how often a parasite gets into a cell that it touches, per 1/30 s
const SEEPS = 3.0;                 // how far penicillin seeps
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
      let my_kind = (key >> 20u) & 3u;
      let their_kind = (ok >> 20u) & 3u;
      if ((o.x & 8u) != 0u) { to_flash += there * 4.0; }
      let stranger = strangers(o, me);
      if (stranger) {
        // Whom it can bite is prey, and who can bite it is an enemy. A thick wall is neither.
        let theirs = strength_of(o.w);
        let hunts_me = (their_kind == 2u || (their_kind == 1u && (my_kind == 0u || my_kind == 3u))) && bites(theirs, or, my_kind, r, mine.z);
        if (hunts_me) { to_foe += there * 4.0; }
        else if (bites(mine, r, their_kind, or, theirs.z)) { to_prey += there * 4.0 * select(taste.x, taste.y, their_kind == 1u || their_kind == 2u); }
      }
      let reach = r + or;
      // Darts and leaking venom reach a little further than the body.
      let armed = f32(o.y & 255u) / 255.0;
      // Partners, which hold on to each other, don't hurt each other.
      let pals = stranger && ((me.x & o.x) & 16u) != 0u;
      let foe = stranger && !pals;
      if (foe && armed > 0.0 && l2 < (reach + DARTS) * (reach + DARTS)) {
        hurt += many * armed * clamp((reach + DARTS - sqrt(l2)) / DARTS, 0.0, 1.0);
      }
      if (foe && (also.w & 4u) != 0u && l2 < (reach + SEEPS) * (reach + SEEPS)) {
        // The wall is what it breaks, so a wall is no help. What `live` takes off for one is added here.
        hurt += many * 0.5 * f32(sorted[P.capacity + i].w >> 24u) / 255.0 * clamp((reach + SEEPS - sqrt(l2)) / SEEPS, 0.0, 1.0);
      }
      // Partners pull each other close and hold on.
      if (pals && l2 > reach * reach && l2 < (reach + 2.0) * (reach + 2.0)) {
        let gap = sqrt(l2) - reach;
        f -= many * d / (gap + reach) * 0.05 * min(gap + 0.1, 1.0) * min(4.0 - 2.0 * gap, 1.0);
      }
      // Slime holds relatives together in mats.
      if (!stranger && sticky > 0.05 && l2 > reach * reach && l2 < (reach + 2.0) * (reach + 2.0)) {
        let gap = sqrt(l2) - reach;
        f -= many * sticky * d / (gap + reach) * 0.1 * min(gap + 0.1, 1.0) * min(4.0 - 2.0 * gap, 1.0);
      }
      if (l2 >= reach * reach) { continue; }
      let l = sqrt(max(l2, 1e-8));
      let theirs = strength_of(o.w);
      let other = sorted[P.capacity + i];
      let shell = tight_skin(mine.z + holds_out(also.y, other.x));
      // A mouth that is only just strong enough often slips, and a weak one gets lucky now and then. So every bit of bite or
      // defence counts, and none makes a cell safe all at once. Who has a chance at all doesn't push the other one away.
      // With luck it even gets hold of someone a little larger than itself, so growing large helps, but only so far.
      let grip = 0.65 + 0.7 * rnd(ok ^ (P.tick * 1540483477u) ^ (key << 3u));
      let may_eat = (stranger || ((o.x >> 2u) & 1u) == 1u) && bites(theirs * 1.35, or * 1.33, my_kind, r, shell);
      let they_eat = may_eat && bites(theirs * grip, or * (0.45 + 0.65 * grip), my_kind, r, shell);
      let i_eat = (stranger || ((me.x >> 2u) & 1u) == 1u) && bites(mine * 1.35, r * 1.33, their_kind, or, tight_skin(theirs.z + holds_out(other.y, also.x)));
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
        if (tool > 0.1 && bite * (0.4 + 0.7 * tool) > shell && or > 0.35 * r) {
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
      if (may_eat || i_eat) { continue; }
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
  push[to] = vec4f(clamp(f, vec2f(-0.6), vec2f(0.6)) + out, bitcast<f32>(felt), bitcast<f32>(eater | (u32(clamp(hurt, 0.0, 1.9) * 63.0) << 21u) | (u32(clamp(holes, 0.0, 1.0) * 15.0) << 28u)));
  push[to + 1u] = vec4f(bitcast<f32>(pack2x16snorm(dents[0])), bitcast<f32>(pack2x16snorm(dents[1])), bitcast<f32>(pack2x16snorm(dents[2])), bitcast<f32>(pack2x16snorm(dents[3])));
  push[to + 2u] = vec4f(short_way(to_prey), short_way(to_foe), short_way(to_flash), short_way(to_touch));
}
// A direction and how strong it is, in one number. It never comes near the bits that stand for no number.
fn short_way(v: vec2f) -> f32 { return bitcast<f32>(pack2x16snorm(v / max(length(v), 1.0) * 0.9)); }

@compute @workgroup_size(64)
fn shorten_all(@builtin(global_invocation_id) id: vec3u) { if (id.x < P.capacity) { shorten(id.x); } }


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
  give(at, OXYGEN, (*c).o2); give(at, CO2, (*c).co2); give(at, CHALK, (*c).shell); give(at, SALT, (*c).na); give(at, POTASSIUM, (*c).k); give(at, IRON, (*c).iron); give(at, SILICA, (*c).glass); give(at, NITRATE, (*c).tank);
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
  atomicAdd(&stats[fate_of(kind, what)], 1u);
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
  // Much of what flows out of a wound is lost.
  let lost = got * 2 / 5;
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
// How much sulfide, ammonium and iron one atom of sugar costs.
const FUEL = vec3f(7.0, 10.0, 5.0);
// How often a bacterium slips into a cell that it touches, per 1/30 s, and how often it then stays.
const SLIPS = 0.00003; const STAYS = 0.05;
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
    // Some genes of the guest move into the host's DNA. Plants got the one for cellulose that way, and with it their wall.
    if (species[e].kind == 0u || species[e].kind == 3u) { species[e].want[0].y = max(species[e].want[0].y, 0.08); species[e].walls.x = max(species[e].walls.x, 0.6); }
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
// Relatives in one slime mat share, too, as cells of a biofilm feed each other through their slime. Who holds on but gives
// nothing is a cheater: it grows at the cost of the others, until too few are left who give.
fn mates(a: u32, b: u32) -> bool {
  return species[TABLE + a].sea.w > 0.1 && species[TABLE + b].sea.w > 0.1 && cells[a].species == cells[b].species;
}
// The large partner that a bacterium holds on to, or itself. It keeps the number of that one where others keep the foot of a stalk.
fn held(me: u32) -> u32 {
  if (cells[me].anchor_y >= 0.0) { return me; }
  let host = min(u32(max(cells[me].anchor_x, 0.0)), P.capacity - 1u);
  if (cells[host].alive == 0u || cells[host].host != 0u || cells[me].rest > 0.0 || cells[host].radius < 1.3 * cells[me].radius || species[TABLE + host].want[2].y > 0.0 || !partners(me, host)) { return me; }
  let off = cells[host].pos - cells[me].pos;
  if (length(off) > cells[host].radius + cells[me].radius + 5.0) { return me; }
  return host;
}
// Bacteria with tails swim to the nearest large partner that they can reach. Once they sit on it, they push on and row it along.
fn row_partner(me: u32) {
  let pos = cells[me].pos;
  if (held(me) != me) {
    let host = held(me);
    let to = cells[host].pos - pos;
    cells[me].angle = atan2(to.y, to.x);
    cells[host].idle = 1.0;
    // So that the host knows whom to feed. Only those without a stalk have room for the number.
    if (cells[host].anchor_y == 0.0) { cells[host].anchor_x = f32(me + 1u); }
    return;
  }
  var best = 1e9; var goal = vec2f(0.0); var who = me;
  for (var k = 0u; k < 25u; k++) {
    let p = pos + vec2f(f32(k % 5u) - 2.0, f32(k / 5u) - 2.0) * SQUARE;
    if (p.x < 0.0 || p.y < 0.0 || p.x >= P.world.x || p.y >= P.world.y) { continue; }
    let at = grid_of(p);
    let from_ = starts[at]; let many = min(starts[at + 1u] - from_, 6u);
    for (var n = 0u; n < many; n++) {
      let other = sorted[from_ + n].z & ID;
      if (cells[other].alive == 0u || cells[other].rest > 0.0 || cells[other].radius < 1.5 * cells[me].radius || species[TABLE + other].want[2].y > 0.0 || !partners(me, other)) { continue; }
      let off = cells[other].pos - pos;
      let gap = length(off) - cells[other].radius;
      if (gap < best) { best = gap; goal = off; who = other; }
    }
  }
  if (who == me) { return; }
  cells[me].angle = atan2(goal.y, goal.x);
  if (best < cells[me].radius + 0.8 && cells[me].anchor_y <= 0.0) { cells[me].anchor_x = f32(who); cells[me].anchor_y = -1.0; }
}
fn trade_with_partner(me: u32) {
  dice = pcg(cells[me].seed ^ (P.tick * 39916801u));
  if (cells[me].rest > 0.0) { return; }
  // The first partner that it touches, from a random place in its square on.
  // Large cells also look at a random place just outside their skin, since small ones that sit there have their middle in
  // another square.
  let way = roll() * 6.2831853;
  let at = grid_of(cells[me].pos + vec2f(cos(way), sin(way)) * select(0.0, cells[me].radius + 1.5, cells[me].radius > 2.0 && roll() < 0.5));
  let from_ = starts[at]; let many = starts[at + 1u] - from_;
  let first = u32(roll() * f32(many));
  var who = me;
  if (species[TABLE + me].pact.x > 0.05 && cells[me].org[NUCLEUS] == 0 && cells[me].org[FLAGELLA] > 0) { row_partner(me); }
  // Whoever rows it comes first, half of the time.
  if (cells[me].anchor_y == 0.0 && cells[me].anchor_x > 0.0) {
    let rower = min(u32(cells[me].anchor_x) - 1u, P.capacity - 1u);
    if (cells[rower].alive == 0u || held(rower) != me) { cells[me].anchor_x = 0.0; }
    else if (roll() < 0.5) { who = rower; }
  }
  for (var n = 0u; n < select(0u, min(many, 12u), who == me); n++) {
    let other = sorted[from_ + (first + n) % many].z & ID;
    if (other == me || cells[other].alive == 0u || !(partners(me, other) || mates(me, other)) || cells[other].rest > 0.0) { continue; }
    let off = cells[me].pos - cells[other].pos;
    let reach = cells[me].radius + cells[other].radius + 0.5;
    if (dot(off, off) <= reach * reach) { who = other; break; }
  }
  if (who == me) { return; }
  // Whole numbers from here on, so that what leaves one cell is what reaches the other.
  let mine = vec3i(species[TABLE + me].pact.xyz * 16.0);
  let theirs = vec3i(species[TABLE + who].pact.xyz * 16.0);
  // Whoever gives nothing gets half at most, and less from those who remember it.
  let trust = 16 - select(0, 8 + mine.z / 2, theirs.y < 2);
  let dock = select(min(mine.x, theirs.x), i32(16.0 * min(species[TABLE + me].sea.w, species[TABLE + who].sea.w)), cells[me].species == cells[who].species);
  let gives = select(1, 2, cells[me].species == cells[who].species && job_of(cells[me].seed, species[TABLE + me].sea.w, cells[me].kin) == JOB_GIVER);
  // Who rows gets the best of what its large partner has, since it is seldom found among all that touch that one.
  let rows = cells[who].org[NUCLEUS] == 0 && cells[who].org[FLAGELLA] > 0 && cells[me].radius > 1.5 * cells[who].radius;
  let part = min(dock * mine.y * trust * clamp(i32(P.stride), 1, 4) * 12 * gives * select(1, 8, rows) / 4096, 128);     // in 256ths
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
// How much slime cells with a job in the mat make, compared with the others.
fn slimes(job: u32) -> f32 { return select(select(1.0, 0.3, job == JOB_SCOUT), 1.8, job == JOB_BUILDER); }
// Bacteria reach for each other with a thin hair and pull a bridge across, through which a ring of DNA is copied. It takes
// a few seconds, and if they drift apart before that, nothing arrives. Poison in the water makes them do it much more often.
fn build_bridge(me: u32) {
  let c = cells[me];
  if (c.habit == 0.0 && (c.org[NUCLEUS] > 0 || c.rest > 0.0 || c.divide > 0.0)) { return; }
  dice = pcg(c.seed ^ (P.tick * 23456789u + 7u));
  var who = me;
  if (c.habit > 0.0) { who = min(u32(c.habit) - 1u, P.capacity - 1u); }
  else {
    let pressed = c.venom > 0.05 || holes_of(me) > 0.02;
    if (roll() >= P.dt * select(0.0015, 0.05, pressed)) { return; }
    for (var t = 0; t < 3 && (who == me || cells[who].org[NUCLEUS] > 0); t++) { who = neighbour(me, c.pos); }
    let from_ = species[TABLE + who]; let own = species[TABLE + me];
    if (who == me || cells[who].org[NUCLEUS] > 0 || cells[who].rest > 0.0 || cells[who].host != 0u || max(from_.arms.z - own.arms.z, from_.ill.y - own.ill.y) < 0.1) { return; }
  }
  var off = cells[who].pos - c.pos;
  off.x -= P.world.x * round(off.x / P.world.x);
  let far = length(off) - c.radius - cells[who].radius;
  if (who == me || c.habit < 0.0 || cells[who].alive == 0u || c.rest > 0.0 || far > 4.0) { cells[me].habit = 0.0; return; }
  if (c.habit == 0.0) { if (far < 3.0) { cells[me].habit = f32(who + 1u); } return; }
  if (roll() < P.dt * 0.2) {
    species[TABLE + me].arms.z = max(species[TABLE + me].arms.z, species[TABLE + who].arms.z);
    species[TABLE + me].ill.y = max(species[TABLE + me].ill.y, species[TABLE + who].ill.y);
    cells[me].habit = 0.0;
    atomicAdd(&stats[S_BRIDGED], 1u);
  }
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
// Spines grow when the water smells of grazers. Where there are none, they stay short.
fn bristling(pos: vec2f) -> f32 { return 0.6 + 0.8 * smoothstep(0.0, 40.0, look(spot(pos), SCENT_GRAZER)); }
// How much iron and other metal a cell has to spare, from 0 to 1.
fn metal_of(i: u32) -> f32 { return clamp(f32(cells[i].iron) / (0.012 * pow(max(cells[i].radius, 0.1) / 0.045, 2.0)), 0.0, 1.0); }
fn ate_a_plant(sorts: vec4f) -> bool { return sorts.x > 0.0; }
// One step inside a host: is it still there, does it digest its guest, and if not, the guest asks for food.
fn stay_inside(me: u32) {
  let h = cells[me].host - 1u;
  let same = cells[h].seed == cells[me].host_seed;
  if (cells[h].alive == 0u || !(same || cells[h].parent == cells[me].host_seed)) { cells[me].host = 0u; cells[me].host_seed = 0u; return; }
  if (!same) { cells[me].host_seed = cells[h].seed; }
  dice = pcg(cells[me].seed ^ (P.tick * 83492791u));
  // Lysosomes hunt for whatever doesn't belong there. Good parasites hide from them.
  let teeth = min(f32(cells[h].org[LYSOSOMES]) / f32(cells[h].org[MEMBRANE] + 1), 1.0);
  if (roll() < P.dt * 0.014 * teeth * (1.05 - species[TABLE + me].lodge.x)) {
    var c = cells[me];
    let sort = c.species;
    let mine = species[TABLE + me].kind;
    hand_over(&c, h, 1u << (7u * select(0u, mine, mine == 1u || mine == 2u)));
    atomicAdd(&stats[S_EATEN], 1u);
    atomicAdd(&stats[fate_of(cells[h].species, FED)], 1u);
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
  if ((species[TABLE + id.x].pact.x > 0.05 || (species[TABLE + id.x].sea.w > 0.1 && species[TABLE + id.x].pact.y > 0.05)) && ((id.x + P.tick / max(u32(P.stride), 1u)) & 3u) == 0u) { trade_with_partner(id.x); }
  if (species[TABLE + id.x].kind == 3u) { build_bridge(id.x); }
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
  let crowd = max(look(spot(c.pos), select(SCENT_PLANT, select(SCENT_GRAZER, SCENT_HUNTER, sort == 2u), animal)) - 0.25 * min(f32(body(&c)), OWN), 3.0) / (P.prey_smell * select(0.6, 1.0, animal));
  // A flash startles the attacker, and snap muscles jerk the body away, unless a wall holds it stiff.
  let escape = (1.0 - 0.25 * species[TABLE + id.x].spikes) * (1.0 - 0.75 * species[TABLE + id.x].glow * f32(c.flash > 0.4) * (1.0 - 0.75 * min(c.light, 1.0))) * (1.0 - 0.3 * species[TABLE + id.x].arms.w * f32(c.spark > 0.4) * (1.0 - c.rest) * (1.0 - 0.8 * clamp(f32(c.org[WALL]) / f32(max(body(&c), 1)) * 14.0, 0.0, 1.0)));
  // Hunters spare what smells like their own children. Prey that copies their smell slips by.
  // Partners are spared for what they give. Who only takes is prey like anyone else.
  // Who sits tight on the skin of a large partner is hard to pick off.
  if (cells[id.x].anchor_y < 0.0 && !is_torn(id.x) && roll() < 0.8 && held(id.x) != id.x) { return; }
  if (partners(id.x, eater - 1u) && !is_torn(id.x) && roll() < 0.9 * min(2.0 * species[TABLE + id.x].pact.y, 1.0)) { return; }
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
  // Eaters get practice with what they caught last, and are clumsy with anything else. So whoever is common is eaten more
  // often, and rare species get a chance.
  // A large body is hit more easily than a small one, and more worth the trouble.
  // Beating hairs sweep small prey into the mouth, as in the ciliates that live from bacteria, thousands of them each hour.
  var mouth_of = hunter;
  let sweeps = 0.8 * min(20.0 * f32(hunter.org[CILIA]) / f32(max(body(&mouth_of), 1)), 1.0) * f32(!animal);
  let bulk = max(0.3 + min(c.radius / max(hunter.radius, 0.1), 1.2), sweeps);
  let practice = select(select(0.65, 1.5, hunter.habit == f32(c.species + 1u)), 1.0, hunter.habit <= 0.0);
  // Who got sick from a venomous meal avoids everything of that color, until it has caught something else. So harmless cells of the
  // same color are spared, too, as long as there are not too many of them.
  let warned = select(1.0, 0.25, hunter.habit < 0.0 && abs(fract(species[TABLE + id.x].hue - (-hunter.habit - 1.0) * 0.001 + 1.5) - 0.5) < 0.07);
  // Holes and pieces are easier to get out of soft bodies than out of plants, and a large grazer turns to each plant more
  // slowly, so neither is best for everyone.
  let torn_grip = select(1.0, select(0.35, 0.6, animal), is_torn(id.x));
  let nimble = select(clamp(pow(500.0 / max(species[TABLE + eater - 1u].size, 40.0), 0.4), 0.6, 1.2), 1.0, animal);
  // A hunter that has found one of the few grazers of a young sea doesn't let go just because there are no others.
  let known = max(crowd * crowd / (1.0 + crowd * crowd), 0.03 * f32(animal));
  if (roll() > P.grip[u32(animal)] * chase * practice * warned * bulk * torn_grip * nimble * fooled * escape * P.stride * known) { return; }
  let toxic = species[TABLE + id.x].arms.y > 0.25;
  if (toxic || roll() < 0.5) { atomicStore(&meals[(eater - 1u) * 8u + 6u], select(i32(c.species + 1u), -1 - i32(species[TABLE + id.x].hue * 1000.0), toxic)); }
  if (is_torn(id.x)) { lose_a_piece(id.x, &c, eater - 1u, select(select(0u, sort, animal), 3u, cells[eater - 1u].species == c.species)); return; }
  // Cysts, slime and chalk can last until the eater spits them out again. Metal that is pumped into the stomach kills most of
  // what would survive the acid.
  let lasts = max(c.rest, 0.5 * species[TABLE + id.x].skin.w + clamp(2.0 * f32(c.shell) / f32(max(body(&c), 1)), 0.0, 0.5));
  if (c.health > 0.3 && roll() < 0.4 * lasts * (1.0 - 0.7 * metal_of(eater - 1u))) { cells[id.x].health = c.health - 0.1; return; }
  atomicAdd(&stats[S_EATEN], 1u);
  let winner = cells[eater - 1u].species;
  // What sort of prey it was, counted in one byte each.
  let prey_sort = select(select(0u, sort, animal), 3u, winner == c.species);
  // Spikes hurt the eater, which the bits above that say.
  hand_over(&c, eater - 1u, (1u << (7u * prey_sort)) + (u32(round(3.0 * species[TABLE + id.x].spikes)) << 28u));
  atomicAdd(&stats[fate_of(winner, FED)], 1u);
  tally(id.x, 1u);
  log_it(EATEN, id.x, c.seed, c.species, eater - 1u, cells[eater - 1u].seed, winner, c.pos);
  // Very rarely a swallowed cell stays alive inside and becomes part of its eater, as mitochondria
  // and chloroplasts once did.
  if (roll() < 0.012 * P.mutation) { move_in(id.x, eater - 1u, c.pos); }
  // The drawing shows the prey inside its eater.
  cells[id.x].touched = f32(eater);
  release_slot(id.x);
}

// ---- 6. the inside of a cell ----
// Amounts of each substance are tracked for each cell, and only organelles can change them.
// How well a job is done with too few of an organelle: small cells manage by diffusion, as bacteria do.
fn able(have: i32, share: f32, bf: f32) -> f32 {
  let alone = clamp(55.0 / bf, 0.02, 0.5);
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
  let caught_kind = atomicExchange(&meals[id.x * 8u + 6u], 0);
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
  if (caught_kind != 0) { c.habit = f32(caught_kind); }
  // A venomous meal makes sick, unless the eater has the antidote.
  if (caught_kind < 0) { c.venom = min(c.venom + 0.5 * (1.0 - species[TABLE + id.x].arms.z), 1.5); }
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
  // Chemistry runs about twice as fast with each ten degrees more, in all that lives: growing, moving and starving.
  let here = ground[patch_of(c.pos)];
  // Dense mats keep their own warmth a little, as rising dough does, and dark cells catch the sun.
  let warmth = clamp(look(at, HEAT) / 1000.0 + 0.05 * min(c.kin, 1.0) + 0.05 * min(c.light, 1.0) * f32(c.org[CHLOROPLASTS]) / f32(max(body(&c), 1)) * 5.0, 0.0, 3.4);
  let quick = clamp(exp2(1.4 * (warmth - 1.0)), 0.4, 2.1);
  // The weight of the water above squeezes proteins out of shape. Those made for the deep are too loose further up.
  let press = clamp(depth_of(c.pos.y) - 0.7, 0.0, 1.0);
  let squeezed = clamp(press - sp.sea.y - 0.25, 0.0, 1.0);
  let loose_ = clamp(sp.sea.y - press - 0.4, 0.0, 1.0);
  let dt = P.dt * quick * (1.0 - 0.6 * squeezed - 0.4 * loose_);
  let own = id.x * SIGNALS;
  // Every kind of life is made for some warmth. Helper proteins widen the range, but cost energy.
  // Within a minute or two it gets used to a little more or less, by building other fats into its skin, as fish do in winter.
  if (c.rest == 0.0) { c.used += clamp(clamp(warmth - sp.warm, -0.15, 0.15) - c.used, -P.dt * 0.0015, P.dt * 0.0015); }
  let off = warmth - sp.warm - c.used;
  // Soft membranes stay supple in the cold, stiff ones and those of archaea hold together in the heat.
  let range = select(0.3 * sp.skin.x - 0.12 * sp.skin.y - 0.2 * sp.ether, 0.25 * sp.skin.y + 0.6 * sp.ether - 0.15 * sp.skin.x, off > 0.0);
  // In the cold, stored fat keeps membranes supple, so whoever ate well before an ice age gets through it better.
  let larder = 0.14 * min(f32(c.lipid) / (0.3 * f32(max(body(&c), 1))), 1.0) * f32(off < 0.0);
  let width = max(0.26 + 0.35 * sp.helper + range + larder, 0.1);
  // The weight of deep water stiffens membranes just as cold does, and guests stand less heat than their host: corals bleach
  // for that reason.
  c.stress = sign(off) * max(abs(off) - width * (1.0 - 0.3 * min(c.lodgers, 1.0) * f32(off > 0.0) - 0.3 * squeezed * f32(off < 0.0)), 0.0);
  // Even within that range enzymes work best at the warmth they are made for.
  let fitting = 1.0 - 0.6 * min(off * off / (width * width), 1.0);
  // Each part of a cell has a warmth of its own that it works best in, as in real cells.
  // Catching light hardly speeds up with warmth, while eating and breathing do, and chloroplasts are the first to break in heat.
  let green_warm = pow(quick, -0.5) * (1.0 - 0.8 * smoothstep(0.5, 1.3, off / width));
  // Warm water makes the enzyme that catches carbon dioxide mistake oxygen for it. The slow, exact kind isn't fooled.
  let fooled = 0.45 * clamp(warmth - 1.15, 0.0, 1.0);
  // The tubes that carry things and pull chromosomes apart fall to pieces in the cold, unless a cell is made for it.
  let icy = clamp((0.6 - warmth) / 0.5, 0.0, 1.0) * (1.0 - 0.8 * clamp(1.3 - 1.4 * sp.warm + 0.6 * sp.helper, 0.0, 1.0));
  let tubes = 1.0 - 0.75 * icy;
  // Ribosomes stall in the cold, so cells there need more of them.
  let stalled = exp2(1.1 * min(warmth - 1.0, 0.0));
  // In warm water cells divide while they are still small, about a fortieth smaller for each degree. Cold seas have giants.
  // Glass walls can't grow. So in each division one daughter gets the smaller half of the box, and diatoms shrink until
  // they build a new large one. Here that is every tenth time.
  let boxed = 1.0 - 0.04 * f32(c.generation % 10u) * sp.walls.w * clamp(f32(c.org[WALL]) / (0.05 * sp.size), 0.0, 1.0);
  // Well fed bacteria divide at a larger size than hungry ones.
  let plump = select(1.0, 0.92 + 0.16 * min(f32(c.sugar + c.amino) / (0.4 * f32(max(body(&c), 1))), 1.0), c.org[NUCLEUS] == 0);
  let aim = sp.size * boxed * plump * clamp(1.0 + 0.5 * (1.0 - warmth), 0.65, 1.4);
  // Under heat, cold or poison proteins gather in drops to wait. Short stress leaves no trace, but after long stress the drops
  // set and hardly melt again. Helper proteins and shredders take them apart.
  let strained = clamp(2.5 * abs(c.stress) + c.venom - 0.2, 0.0, 1.0) * (1.0 - c.rest);
  c.stuck = clamp(c.stuck + P.dt * (0.012 * strained - (0.001 + 0.006 * sp.helper + 0.12 * f32(c.org[PROTEASOMES]) / f32(max(body(&c), 1))) * (1.0 - strained)), 0.0, 1.0);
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
  let skin = c.radius * (0.5 + 4.0 * f32(c.org[MEMBRANE]) / bf) * (1.0 - min(cold, 0.7)) * (1.0 + 0.12 * sp.form.x + 0.18 * sp.form.y * (0.6 + 0.8 * sp.form.z))
    * (1.0 + dot(sp.skin, vec4f(0.1, -0.06, -0.15, -0.08)) - 0.15 * sp.ether);
  let vol = max(c.volume, 1.0);

  // Ions leak through the membrane down their gradients. Pumps push them back: 3 sodium out, 2 potassium in.
  // When a sea dries up, its salt stays behind in less water.
  let na_out = look(at, SALT) / PATCH_VOLUME * (1.0 + P.more.x); let k_out = look(at, POTASSIUM) / PATCH_VOLUME;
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
  // A storage vacuole swallows the salt, so the fluid around it stays milder, as in the plants of a salt marsh.
  let mild = 1.0 - 0.6 * min(6.0 * f32(c.org[STORAGE_VACUOLE]) / bf, 1.0);
  let small = f32(c.sugar + c.pyruvate + c.lactate + c.amino + c.ammonium + c.phosphate + c.nucleo);
  let salty_out = na_out + k_out + 0.4 * look(at, SUGAR) / PATCH_VOLUME;
  let salty_own = (f32(c.na + c.k) + 0.4 * (small - max(f32(c.ammonium) - 0.2 * bf, 0.0)) + 0.2 * bf) / vol;   // hoarded nitrogen lies there as grains
  // In salty water some fill up with harmless substances that hold the water back, which takes energy.
  let brined = sp.sea.x * max(salty_out - salty_own, 0.0);
  let salty_in = salty_own + 0.9 * brined;
  spent += dt * pace * bf * 0.012 * min(brined, 3.0);
  let swell = c.volume / bf;
  let turgor = 6.0 * f32(c.org[WALL]) / bf * max(swell - 1.0, 0.0);
  c.volume += dt * 0.6 * bf * pace * (salty_in - salty_out - turgor);
  let squeeze = dt * 7.0 * (1.0 + 0.7 * sp.kinds[2].y) * f32(c.org[CONTRACTILE]) * power * clamp((swell - 0.98) * 5.0, 0.0, 1.0);
  c.volume -= squeeze;
  spent += squeeze * 0.12 * (1.0 + 0.25 * sp.kinds[2].y);
  c.volume = clamp(c.volume, bf * 0.5, bf * 2.0);
  if (swell > 1.45 && c.rest == 0.0) { c.health -= dt * 0.25 * (swell - 1.45); }     // about to burst
  // Sugar turns to glass around the parts of a drying cell and holds them in shape. Dry yeast in a packet lives on that.
  let glazed = 1.0 - 0.5 * smoothstep(0.05, 0.3, f32(c.starch) / bf);
  if (swell < 0.75 && c.rest == 0.0) { c.health -= dt * 0.25 * (0.75 - swell) * glazed; }     // cause of death: dried out by salt

  // Oxygen and carbon dioxide seep through the membrane by themselves.
  let o_diff = look(at, OXYGEN) / PATCH_VOLUME - f32(c.o2) / vol;
  let seep = dt * 1.6 * bf;
  if (o_diff > 0.0) { c.o2 += take(at, OXYGEN, whole(seep * o_diff)); } else { let out_o2 = some(c.o2, whole(-seep * o_diff)); c.o2 -= out_o2; give(at, OXYGEN, out_o2); }
  // In a mat, bacteria that live from chemicals join up to living wires. Those in the airless mud pass their electrons along to
  // the ones above, where there is oxygen. So it is used up there, and not where they are.
  if (sp.skin_vent > 0.2 && sp.sea.w > 0.2 && c.kin > 0.3 && c.rest == 0.0 && f32(c.o2) / vol < 0.12) {
    for (var k = 1; k < 4; k++) {
      let top = c.pos - vec2f(0.0, 8.0 * f32(k));
      if (top.y < 4.0) { break; }
      let there = spot(top);
      let more_ = look(there, OXYGEN) / PATCH_VOLUME - f32(c.o2) / vol;
      if (more_ > 0.1) { c.o2 += take(there, OXYGEN, whole(0.6 * seep * more_)); break; }
    }
  }
  let c_diff = look(at, CO2) / PATCH_VOLUME - f32(c.co2) / vol;
  if (c_diff > 0.0) { c.co2 += take(at, CO2, whole(seep * c_diff)); } else { let out_co2 = some(c.co2, whole(-seep * c_diff)); c.co2 -= out_co2; give(at, CO2, out_co2); }

  // Carrier proteins bring in sugar, ammonium and phosphate. The voltage drives them.
  // The shell of a cyst keeps food out, and shades what catches light. So a cyst lives on what it has, and not for ever.
  // Inside a host little of the sea comes in. And who is made for living in others has lost much of what it takes outside.
  let inside = f32(c.host != 0u);
  let open = (1.0 - 0.9 * c.rest) * (1.0 - 0.7 * inside) * (1.0 - 0.2 * sp.lodge.x * (1.0 - inside));
  // Light still falls into a host, so a green guest goes on feeding itself, as algae in corals do.
  let lit = (1.0 - 0.9 * c.rest) * (1.0 - 0.45 * inside) * (1.0 - 0.15 * sp.lodge.x * (1.0 - inside));
  // Around a large cell that only drifts, poor water is soon used up. Swimmers keep reaching fresh water.
  let stir = min(12.0 * c.thrust * sqrt((f32(c.org[FLAGELLA]) + 0.5 * f32(c.org[CILIA])) / bf), 1.0);
  let thin = 1.0 / (1.0 - 0.7 * min(bf / 260.0, 1.0) * (1.0 - stir));
  // Some hoard nitrogen for bad times, and a large vacuole has room for it, too.
  let hoard = 1.0 + 3.0 * sp.kinds[2].w + min(12.0 * f32(c.org[STORAGE_VACUOLE]) / bf, 1.5);
  let sug = look(at, SUGAR); let nit = look(at, NITROGEN); let pho = look(at, PHOSPHATE);
  // Thorough carriers still find something in poor water, but are slow in rich water.
  let calm = 1.0 / (1.0 + 3.0 * sp.kinds[4].x); let hands = 1.0 - 0.6 * sp.kinds[4].x;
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
  // Diatoms and giant bacteria fill their vacuole with nitrate where there is plenty. In airless mud or in the dark they live on
  // its oxygen for a while, and the nitrogen feeds them as well.
  let vat = 1.2 * f32(c.org[STORAGE_VACUOLE]);
  if (vat > 1.0 && salts > 8) { c.tank += take(at, NITRATE, whole(dt * 6.0 * skin * open * power * f32(salts) / (30.0 + f32(salts)) * clamp(1.0 - f32(c.tank) / vat, 0.0, 1.0))); }
  if (c.tank > 0) {
    let airless = 1.0 - min(f32(c.o2) / vol / 0.1, 1.0);
    let poor = clamp(1.0 - f32(c.ammonium) / (0.04 * bf), 0.0, 1.0);
    let drawn = some(c.tank, whole(dt * bf * (0.08 * airless + 0.04 * poor) * (1.0 - 0.8 * c.rest) + max(f32(c.tank) - 1.3 * vat, 0.0)));
    c.tank -= drawn; c.o2 += drawn;
    if (f32(c.ammonium) > 0.25 * hoard * bf) { give(at, NITROGEN, drawn); } else { c.ammonium += drawn; }
  }
  let ferr = look(at, IRON);
  // Cells with a nucleus lock iron up in little cages of protein, ferritin, so they can store more of it without harm.
  let caged = f32(c.org[NUCLEUS] > 0);
  c.iron += take(at, IRON, whole(dt * 1.5 * skin * drive * ferr / (3.0 * thin + ferr) * clamp(1.0 - f32(c.iron) / ((0.015 + 0.007 * caged) * bf), 0.0, 1.0)));
  // Nitroplasts turn nitrogen from the air into ammonium. That costs much energy, so they only work when it is scarce.
  // They work best at about 27 degrees, which is why their kind blooms in the tropics.
  // Oxygen breaks their enzyme. Large cells with a nucleus shield it better.
  let nurse = is_nurse(c.seed, sp.nitro, sp.sea.w, c.kin);
  // Work for the mat leaves less for growing. A sleeper hardly grows at all, and so a poison finds little to break in it.
  let job = job_of(c.seed, sp.sea.w, c.kin);
  let effort = select(select(1.0, 0.85, job == JOB_BUILDER || job == JOB_GIVER), 0.3, job == JOB_SLEEPER);
  let dozes = select(1.0, 0.2, job == JOB_SLEEPER);
  // Every copy of the ring with the antidote has to be paid for, so it only pays off where there is poison.
  let ringed = 1.0 - 0.12 * sp.arms.z * (1.0 - caged);
  if (sp.nitro > 0.02) {
    let fixed = take(air(), NITROGEN, whole(dt * 0.034 * select(1.0, 5.0, nurse) * bf * sp.nitro * max(exp(-pow((warmth - 1.35) / 0.55, 2.0)), 0.6 * sp.ether) * power / (1.0 + select(5.0, 0.5, nurse) * f32(c.o2) / vol * (1.0 - 0.6 * f32(c.org[NUCLEUS] > 0))) * clamp(1.0 - f32(c.ammonium) / (select(0.08, 0.18, nurse) * bf), 0.0, 1.0)));
    c.ammonium += fixed; spent += f32(fixed) * 5.0 + dt * pace * bf * 0.002 * sp.nitro;
  }
  // Glass walls take silica, and give back what is too much.
  // Where there is plenty, the glass grows half as thick again.
  let glass_need = i32((0.5 + 0.25 * smoothstep(25.0, 90.0, look(at, SILICA))) * wall_kinds(sp.walls).w * f32(c.org[WALL]));
  if (c.glass < glass_need) { let sil = look(at, SILICA); c.glass += take(at, SILICA, min(whole(dt * 3.0 * skin * open * sil / (6.0 * thin + sil)), glass_need - c.glass)); }
  else if (c.glass > glass_need + 2) { let off_ = some(c.glass, whole(dt * 0.1 * f32(c.glass - glass_need))); c.glass -= off_; give(at, SILICA, off_); }
  // Stores also hold phosphate, packed as shining grains, so that one feast lasts through the next famine.
  let grains = 1.2 * f32(c.org[STORAGE_VACUOLE]);
  c.phosphate += take(at, PHOSPHATE, whole(dt * 5.0 * hands * skin * drive * pho / (5.0 * thin * calm + pho) * clamp(1.0 - f32(c.phosphate) / (0.12 * bf + grains), 0.0, 1.0)));

  // What others leave when they ferment is food for those who can breathe. Everyone finds a little use for it.
  let broth = look(at, BROTH);
  let drunk = take(at, BROTH, whole(dt * (1.0 + 9.0 * sp.leftover) * skin * open * broth / (30.0 + broth) * clamp(1.0 - f32(c.pyruvate) / (0.12 * bf), 0.0, 1.0)));
  c.pyruvate += drunk;
  ate_a.w += f32(drunk);
  // Soft cells with a mouth throw up folds of skin with threads of actin, and swallow whole gulps of water with what is in it.
  // It is a small meal for a hunter between two prey.
  if (c.org[FOOD_VACUOLES] > 0 && c.org[NUCLEUS] > 0 && c.rest == 0.0) {
    let folds_ = min(20.0 * f32(c.org[ACTIN]) / bf, 1.0) * (1.0 - min(12.0 * f32(c.org[WALL]) / bf, 1.0));
    let sip = take(at, BROTH, whole(dt * 0.03 * bf * folds_ * open * power * broth / (60.0 + broth) * clamp(1.0 - f32(c.pyruvate) / (0.12 * bf), 0.0, 1.0)));
    let sweet = look(at, SUGAR);
    let sip2 = take(at, SUGAR, whole(dt * 0.03 * bf * folds_ * open * power * sweet / (60.0 + sweet) * clamp(1.0 - f32(c.sugar) / (0.5 * bf), 0.0, 1.0)));
    c.pyruvate += sip; c.sugar += sip2; ate_a.w += f32(sip); ate_a.z += f32(sip2);
    spent += f32(sip + sip2) * 0.15;
  }

  // Methane is food for those who have the enzyme for it, but only together with oxygen.
  // A plain membrane catches only what falls on the outside, which is little for a large cell.
  // The stacked membranes in chloroplasts fill the whole body.
  let outside = min(f32(c.org[MEMBRANE]), 0.4 * bf) * min(sqrt(130.0 / bf), 1.0);
  // Nobody is a master of everything. Who makes its own food and has a mouth as well needs the machines for both, and
  // enzymes that digest prey also gnaw at its own workshops. Each half works worse, so such a cell is at its best where
  // neither way alone is enough.
  // Light, sulfide, methane, ammonium and iron all need machines in the same membrane. Who wants all of them has little of each.
  let film = outside / max(2.0 * sp.skin_light + sp.skin_vent + dot(sp.bond.yzw, vec3f(1.0)), 1.0);
  let mouthy = clamp(25.0 * min(f32(c.org[LYSOSOMES]), 1.5 * f32(c.org[FOOD_VACUOLES])) / bf, 0.0, 1.0);
  // A few chloroplasts are guests that hardly get in the way of a mouth, as in the many real plankton cells that do both. A cell full
  // of them has no room to eat.
  let maker = clamp(max((0.35 * f32(c.org[CHLOROPLASTS]) * f32(sp.want[2].y > 0.0) + sp.skin_light * film) / (0.03 * bf), 2.0 * sp.skin_vent + 2.0 * dot(sp.bond.yzw, vec3f(1.0))), 0.0, 1.0);
  let torn = maker * mouthy;
  var gassy = 0.0;
  if (sp.bond.y > 0.02) {
    let gas = look(at, METHANE);
    gassy = 12.0 * (1.0 - 0.85 * torn) * sp.bond.y * skin * film / max(outside, 1.0) * gas / (8.0 + gas) * f32(c.o2) / (f32(c.o2) + 0.1 * vol);
    let got = take(at, METHANE, whole(dt * gassy * open * clamp(1.0 - f32(c.sugar) / (0.7 * bf), 0.0, 1.0)));
    c.sugar += got; ate_a.y += f32(got);
  }

  // Chloroplasts: light + carbon dioxide make sugar and oxygen. A surplus is packed as starch.
  // Crowded plants shade each other.
  let depth = c.pos.y / P.world.y;
  let shining = P.day * shade_of(here) * rays_at(c.pos / P.world, P.time) * under_weeds(c.pos);
  let light = shining * caught(depth, rosy(sp.hue)) * (1.0 - 0.15 * sp.coat.z) / (1.0 + max(look(at, SCENT_PLANT) - select(0.0, 0.25 * min(bf, OWN), sp.kind == 0u), 0.0) / P.shade);
  c.light = light;
  // Too much light breaks the machines that catch it faster than they are mended. Pigment that screens them helps.
  // With threads of actin to pull on, chloroplasts also turn their narrow side to the glare and hide along the walls.
  let dodge = 0.4 * clamp(30.0 * f32(c.org[ACTIN]) / bf, 0.0, 1.0) * f32(c.org[CHLOROPLASTS] > 0);
  // Algae full of oil dissolve a red pigment in it, which shades their chloroplasts. That colours old snow red, and salmon.
  let red_oil = smoothstep(0.5, 1.1, f32(c.lipid) / bf) * f32(c.org[CHLOROPLASTS] > 0);
  let dazed = 0.65 * (1.0 - 0.6 * red_oil) * smoothstep(1.3, 2.4, light) * (1.0 - 0.8 * sp.coat.z) * (1.0 - dodge);
  let green = f32(c.org[CHLOROPLASTS]) + sp.skin_light * film;
  // In dim light algae give each of their machines a larger antenna. That takes more iron, and helps little in the dark.
  let dim = smoothstep(0.02, 0.12, light) * (1.0 - smoothstep(0.2, 0.7, light));
  // Who lives from light shades others and is crowded like a plant, even if it can swallow, too.
  let leafy = clamp(green / (0.12 * bf), 0.0, 1.0);
  let fauna = animal && leafy < 0.4;
  // Chloroplasts need a little iron. The other way to live is from the sulfide that comes out of vents.
  let sulfide = look(at, SULFIDE);
  // Those who live from it burn hydrogen as well, wherever it comes together with oxygen.
  let spark_gas = look(at, HYDROGEN) * min(f32(c.o2) / vol / 0.1, 1.0);
  let by_vent = (1.0 - 0.85 * torn) * sp.skin_vent * film * (sulfide + spark_gas) / (sulfide + spark_gas + 60.0);
  // Two more ways to live from a chemical: with oxygen, ammonium becomes nitrate, or dissolved iron becomes rust.
  let airy = f32(c.o2) / vol / (0.1 + f32(c.o2) / vol);
  let by_salt = (1.0 - 0.85 * torn) * 0.75 * sp.bond.z * film * airy * nit / (nit + 50.0);
  let by_iron = (1.0 - 0.85 * torn) * sp.bond.w * film * airy * ferr / (ferr + 6.0);
  let by_stone = by_vent + by_salt + by_iron;
  
  // Chromatophores make more of dim light, but bright light is wasted on them.
  // At night the machines for light are taken down and their parts are used elsewhere. At dawn it takes half a minute until they run.
  // In cells that never build any, the same number tells how hard partners outside row them along.
  if (sp.want[2].y <= 0.0) { c.idle = max(c.idle - P.dt * 0.3, 0.0); }
  else if (c.rest == 0.0) { c.idle = clamp(c.idle + P.dt * select(-0.02 - 0.03 * power, 0.01, light < 0.04), 0.0, 0.6); }
  let caught_light = (1.0 - 0.6 * c.idle * f32(sp.want[2].y > 0.0)) * green * light + f32(c.org[CHLOROPLASTS]) * sp.guest.y * (0.95 * light / (0.5 + light) - light);
  // Viruses of the first family bring genes for photosynthesis with them, so the light goes on working for them until the end.
  let lent = 1.0 + 0.5 * max(c.virus, 0.0) * f32(family(c.strain) == THIEF);
  let shone = select(1.0, 0.1, nurse) * lent * caught_light * (1.0 + 0.25 * dim) * (1.0 - dazed) * (0.4 + 0.6 * min(f32(c.iron) / (0.004 * (1.0 + dim) * bf), 1.0)) * (1.0 - 0.85 * torn);
  let work = shone + by_stone;
  let co2 = f32(c.co2) / vol;
  let full = clamp(f32(c.sugar + c.starch) / (bf * 0.9 + 4.0 * f32(c.org[STORAGE_VACUOLE])), 0.0, 1.0);
  // The enzyme that catches carbon dioxide is quick and sloppy, or slow and exact.
  // In an alga with plenty of chloroplasts, that enzyme gathers in dense drops, where carbon dioxide is pumped to. So it works
  // on when there is little of it. A third of all carbon that life on Earth takes up goes through such drops.
  let drops = pyrenoid(f32(c.org[CHLOROPLASTS]) / bf, c.org[NUCLEUS]);
  // Peroxisomes and mitochondria side by side with the chloroplasts win back much of what that mistake costs.
  let rescue = min(60.0 * f32(c.org[PEROXISOMES]) / bf, 1.0) * min(25.0 * f32(c.org[MITOCHONDRIA]) / bf, 1.0);
  let fixed = 1.7 * (1.0 - 0.3 * sp.kinds[4].y) * (1.0 - fooled * (1.0 - sp.kinds[4].y) * (1.0 - 0.6 * rescue)) * green_warm * work * co2 / (0.12 * (1.0 - 0.4 * drops) * (1.0 - 0.75 * sp.kinds[4].y) + co2);
  let could = some(c.co2, whole(dt * fixed * lit * (1.0 - full * full)));
  var made = could;
  if (by_stone > 0.0) {
    // Stones and gases hold far less energy than light, so each atom of sugar uses up much of them, and without them there
    // is none. That is why such cells crowd around the places where their food comes from.
    let each = f32(could) / max(work, 1e-6);
    var by_dark = 0.0;
    if (by_vent > 0.0) {
      let burns_gas = spark_gas / max(sulfide + spark_gas, 1.0);
      by_dark += (f32(take(at, SULFIDE, whole(each * by_vent * (1.0 - burns_gas) * FUEL.x))) + f32(take(at, HYDROGEN, whole(each * by_vent * burns_gas * FUEL.x)))) / FUEL.x;
    }
    if (by_salt > 0.0) { let turned = take(at, NITROGEN, min(whole(each * by_salt * FUEL.y), c.o2)); c.o2 -= turned; give(at, NITRATE, turned); by_dark += f32(turned) / FUEL.y; }
    if (by_iron > 0.0) { let rusty = take(at, IRON, whole(each * by_iron * FUEL.z)); give(at, RUST, rusty); by_dark += f32(rusty) / FUEL.z; }
    made = sure(id.x, min(whole(each * shone + by_dark), c.co2));
    ate_a.x = min(each * shone, f32(made));
  } else { ate_a.x = f32(made); }
  c.co2 -= made;
  c.sugar += made; c.o2 += made;
  ate_a.y += f32(made) - ate_a.x;
  // Too much sugar draws water in until a cell bursts, so everyone packs it away as starch, or glycogen in animals.
  let room = clamp(3.0 - 2.0 * f32(c.starch) / (0.5 * bf + 4.0 * f32(c.org[STORAGE_VACUOLE])), 0.0, 1.0);
  let out_sugar = some(c.sugar, whole(dt * 0.4 * select(room, 1.0, green + by_stone > 0.0) * (f32(c.sugar) - 0.45 * bf)));
  c.sugar -= out_sugar; c.starch += out_sugar;
  if (f32(c.sugar) < 0.2 * bf) { 
    // With an inner clock it shares out its starch so that it lasts until morning, as plants do almost to the minute.
    let share = 1.0 - 0.6 * sp.kinds[6].x * leafy * smoothstep(0.7, 0.4, P.day);
    let out_starch = some(c.starch, whole(dt * 0.25 * share * bf)); c.starch -= out_starch; c.sugar += out_starch; }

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
  let chewed = take(at, FIBER, whole(dt * 0.8 * open * max(sp.cut.x, sp.cut.z) * (f32(min(c.org[LYSOSOMES], c.org[FOOD_VACUOLES] * 2)) + 0.4 * bf * sp.outside * mouthy) * fibers / (60.0 + fibers) * clamp(1.0 - f32(c.gut_c) / bf, 0.0, 1.0)));
  c.gut_c += chewed; ate_a.w += f32(chewed);
  c.gut_n += take(at, DEBRIS_N, whole(f32(bite) * look(at, DEBRIS_N) / max(deb, 1.0)));
  // Fungi send their enzymes out and drink what these dissolve. Others nearby get some of it, too.
  if (sp.outside > 0.02) {
    let near = look(at, DEBRIS_C);
    // Threads of a mould grow right into the scraps, so it finds them even where there are few.
    let threads = f32(c.org[NUCLEUS] > 0 && c.org[CHLOROPLASTS] == 0) * (1.0 - mouthy);
    let loose = take(at, DEBRIS_C, whole(dt * 0.18 * (1.0 + 1.5 * threads) * (1.0 - 0.75 * mouthy) * bf * sp.outside * open * power * near / (70.0 - 45.0 * threads + near) * clamp(1.0 - f32(c.sugar) / (0.7 * bf), 0.0, 1.0)));
    let loose_n = take(at, DEBRIS_N, whole(f32(loose) * look(at, DEBRIS_N) / max(near, 1.0)));
    give(at, SUGAR, loose / 3); c.sugar += loose - loose / 3;
    c.ammonium += loose_n;
    if (threads > 0.0) {
      // Its threads reach far beyond the cell. With the right enzymes it also lives from the fibers of dead walls. Before
      // there were fungi that could, wood piled up for millions of years and became coal.
      let rate = dt * 0.45 * threads * bf * sp.outside * open * power * clamp(1.0 - f32(c.sugar) / (0.7 * bf), 0.0, 1.0);
      for (var i = 0u; i < 5u; i++) {
        let a = f32(i) * 1.5707963;
        let there = spot(c.pos + select(vec2f(0.0), vec2f(cos(a), sin(a)) * 2.0, i < 4u));
        let old_ = look(there, FIBER); let soft_ = select(0.0, look(there, DEBRIS_C), i < 4u);
        let wood = take(there, FIBER, whole(rate * 0.5 * max(sp.cut.x, sp.cut.z) * old_ / (30.0 + old_)));
        let bits_ = take(there, DEBRIS_C, whole(rate * 0.5 * soft_ / (30.0 + soft_)));
        c.ammonium += take(there, DEBRIS_N, whole(f32(bits_) * look(there, DEBRIS_N) / max(soft_, 1.0)));
        c.sugar += wood + bits_; ate_a.w += f32(wood + bits_);
      }
    }
    ate_a.w += f32(loose - loose / 3);
    spent += f32(loose) * 0.03 + dt * pace * bf * 0.005 * sp.outside;
  }
  // Who sucks out algae can keep their chloroplasts for a while instead of digesting them, as some hairy one-celled hunters and
  // a sea slug do. Without the genes to mend them they fade within minutes. Each part is made of protein and fat.
  if (sp.eat.x > 0.1 && ate_a_plant(ate_b) && f32(c.org[CHLOROPLASTS]) < 0.08 * sp.eat.x * bf && sp.want[2].y <= 0.0) {
    let kept = min(min(whole(0.15 * sp.eat.x * f32(got_c) / 3.0), c.gut_c / 3), c.gut_n);
    c.gut_c -= 3 * kept; c.gut_n -= kept; c.org[CHLOROPLASTS] += kept;
  }
  // Enzymes made for protein or fat are quicker with flesh, and get more out of it.
  let flesh = clamp(3.0 * f32(c.gut_n) / f32(max(c.gut_c, 1)), 0.0, 1.0);
  // Food turns into sugar and amino acids, which draw in water. So whoever is swollen already digests more
  // slowly, and a big meal feeds it for longer instead of bursting it. Our stomach waits for the gut in the same way.
  // Flesh holds more fat and protein and less sugar, so it hardly needs that.
  let sated = mix(clamp((1.5 - swell) / 0.15, 0.1, 1.0), 1.0, flesh);
  let melt = some(c.gut_c, whole(dt * 1.6 * sated * (1.0 - 0.5 * torn) * (lyso + 0.1 * bf * sp.outside * f32(chewed > 0)) * (1.0 + 0.6 * sp.kinds[4].z * (2.0 * flesh - 0.6)) * (0.3 + 0.7 * power) * (0.92 + 0.16 * min(f32(c.iron) / (0.012 * bf), 1.0))));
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
  // Much sulfide kills whoever breathes, within minutes, as in a sewer. Large bodies hold out longer.
  let gassed = clamp(sulfide / 250.0 - 0.8, 0.0, 1.2) * (1.0 - min(sp.skin_vent, 1.0)) * (1.0 - 0.8 * sp.kinds[3].y) * (1.0 - 0.8 * c.rest) * (1.0 - 0.7 * sp.guest.z);
  c.health -= dt * 0.014 * gassed * min(sqrt(250.0 / bf), 1.0) * f32(c.org[MITOCHONDRIA] > 0);   // cause of death: poison
  // For a sprint, animals split sugar three times as fast and don't wait for oxygen. That can't last, and it leaves acid behind.
  let sprint = 1.0 + 2.0 * c.spark * f32(animal);
  let split = some(c.sugar, whole(dt * 0.14 * bf * need * sprint * clamp(1.3 - f32(c.pyruvate) / (0.1 * bf), 0.0, 1.0)));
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
  // Each mitochondrion keeps a few genes of its own, which nobody mends, so they tire with age. Lysosomes and shredders clear
  // the broken ones away.
  let cleaned = clamp((8.0 * f32(c.org[LYSOSOMES]) + 25.0 * f32(c.org[PROTEASOMES])) / bf, 0.0, 1.0);
  let tired = 0.3 * smoothstep(0.4, 1.2, c.age / max(sp.life * P.more.w, 60.0)) * (1.0 - 0.8 * cleaned) * f32(stoves > 0.0);
  let breath = (1.0 - tired) * (1.0 - 0.85 * (1.0 - min(sp.skin_vent, 1.0)) * sulfide / (sulfide + 250.0)) * (stoves + 0.2 * outside * (1.0 - min(stoves / (0.1 * bf), 1.0)));
  // They are fast and wasteful, or slow and thrifty.
  let thrift = sp.kinds[2].x * f32(stoves > 0.0);
  // The calcium of an alarm also wakes the mitochondria, so the energy to flee or fight is there within a moment.
  // It comes out of the smooth ER, so a cell with little of that is slow to wake.
  let roused = 1.0 + 1.5 * c.spark * f32(stoves > 0.0) * (0.3 + 0.7 * min(30.0 * f32(c.org[SMOOTH_ER]) / bf, 1.0));
  let burn = min(whole(dt * 1.1 * (1.0 - 0.55 * thrift) * roused * breath * need * oxy / (0.08 + oxy)), min(c.pyruvate, c.o2));
  c.pyruvate -= burn; c.o2 -= burn; c.co2 += burn;
  // A hungry cell joins its mitochondria to long tubes that share what they have and waste less. It takes tubes to pull them together.
  let joined = smoothstep(0.6, 0.85, hungry) * min(20.0 * f32(c.org[MICROTUBULES]) / bf, 1.0) * f32(stoves > 0.0) * (1.0 - min(8.0 * c.peroxide / bf + c.venom, 1.0));
  c.atp += f32(burn) * (4.2 + 0.4 * thrift + 0.4 * joined);
  // Hydrogenosomes get energy out of food without any oxygen, which even poisons them. They split it into acetate, carbon
  // dioxide and hydrogen. Where hydrogen piles up they stall, unless someone nearby eats it: methane makers do.
  if (sp.guest.x > 0.02 && sp.guest.z < 0.5) {
    let split_up = some(c.pyruvate, whole(dt * 0.9 * f32(c.org[MITOCHONDRIA]) * sp.guest.x * need / (1.0 + 12.0 * oxy) * 1.25 / (1.0 + look(at, HYDROGEN) / 60.0)));
    // The oxygen in that carbon dioxide was bound in the food, which the matter count keeps in the air.
    let fumes = take(air(), OXYGEN, whole(f32(split_up) / 3.0));
    c.co2 += min(fumes, split_up); if (fumes > split_up) { give(air(), OXYGEN, fumes - split_up); }
    c.pyruvate -= split_up; give(at, BROTH, split_up - min(fumes, split_up)); give(at, HYDROGEN, split_up);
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
    c.atp += f32(gas) * 2.4;
    // Hydrogen is food for them: with it, they turn carbon dioxide into methane, and need no light, no prey and no oxygen.
    // This may be the oldest way to live on Earth. It comes from vents, and from hydrogenosomes, which run better for it.
    let gas_h = look(at, HYDROGEN);
    if (gas_h > 0.0) {
      let light_gas = take(at, HYDROGEN, whole(dt * 0.5 * bf * sp.guest.w * gas_h / (gas_h + 30.0) / (1.0 + 12.0 * oxy)));
      let made = take(at, CO2, light_gas);
      // A part of it becomes part of the cell. The oxygen that is left over stays in the water.
      let own_ = min(some(made, whole(f32(made) * 0.3)), max(i32(0.5 * bf) - c.sugar, 0));
      c.sugar += own_; give(at, METHANE, made - own_); give(at, OXYGEN, made);
      c.atp += f32(made - own_) * 1.6;
    }
    c.health -= dt * 0.012 * sp.guest.w * clamp(oxy - 0.2, 0.0, 0.5);   // cause of death: poison
  }
  let stale = broth / PATCH_VOLUME;
  if (oxy < 0.06 || f32(c.pyruvate) > 0.15 * bf) { let f = some(c.pyruvate, whole(dt * 0.05 * bf * (1.0 + 0.8 * odd.z))); c.pyruvate -= f; c.lactate += f; c.atp += f32(f) * (0.5 + 0.7 * odd.w / (1.0 + 12.0 * stale)); }
  let acid = some(c.lactate, whole(dt * 0.3 * f32(c.lactate)));
  c.lactate -= acid;
  give(at, BROTH, acid);
  // Too much of it harms everyone who isn't made for it.
  c.health -= dt * 0.016 * clamp(stale - 0.8, 0.0, 2.0) * (1.0 - 0.9 * max(odd.z, sp.leftover)) * (1.0 - 0.8 * c.rest) * min(sqrt(250.0 / bf), 1.0);   // cause of death: acid

  // Algae go on catching light while they are digested, and make poisonous oxygen in the stomach. So a green meal in bright
  // light is hard on its eater.
  c.peroxide += 0.02 * ate_b.x * smoothstep(0.8, 1.6, light);
  // Breathing leaves peroxide behind. Peroxisomes destroy it before it does damage.
  // In warm water their membranes leak more of it.
  // When air comes back after a time without it, what piled up burns all at once, and far more leaks. That is what harms a heart
  // after an attack.
  let gasp = smoothstep(0.004, 0.03, f32(c.lactate) / bf) * smoothstep(0.06, 0.2, oxy);
  c.peroxide += f32(burn) * 0.055 * (1.0 + 1.5 * gasp) * (1.0 - 0.6 * thrift) * (1.0 + 0.8 * clamp(warmth - 1.2, 0.0, 1.0));
  c.peroxide -= dt * c.peroxide * (0.05 + 40.0 * f32(c.org[PEROXISOMES]) / bf);
  let poison = c.peroxide / bf;
  if (poison > 0.03) { c.health -= dt * min(poison - 0.03, 0.1) * 0.4; }
  // The harsh light at the surface burns. A cell wall, a shell and sunscreen keep most of it out.
  // A spore outlasts almost anything.
  let tough = c.rest * sp.kinds[5].x;
  let burnt = (1.0 - inside) * burns(c.pos, f32(c.org[WALL]) / bf, c.rest + 4.0 * tough + 4.0 * f32(c.shell) / bf + max(sp.coat.z, 0.6 * red_oil));
  c.health -= dt * 0.04 * burnt;   // cause of death: sunburn
  // Where water is about to freeze, ice crystals pierce the skin of whoever has no proteins against them.
  let crystals = clamp(1.0 - warmth / 0.08, 0.0, 1.0) * clamp(sp.warm * 1.5 - 0.3 - sp.helper, 0.0, 1.0);
  c.health -= dt * (1.0 - 0.85 * tough) * (0.2 * max(heat - 0.05, 0.0) + 0.03 * max(cold - 0.1, 0.0) + 0.04 * crystals);   // cause of death: heat or cold
  // The mud of a landslide smothers and grinds. A wall and a shell help.
  let mud = from_slide(c.pos);
  c.health -= P.dt * 0.012 * P.slide.z * exp(-dot(mud, mud)) * (1.0 - 0.7 * clamp((f32(c.org[WALL]) * 6.0 + f32(c.shell) * 6.0) / bf, 0.0, 1.0)) * (1.0 - 0.6 * c.rest);   // cause of death: heat or cold
  // In great heat, or full of poison, lysosomes burst, and their acid eats the cell that made them.
  let spill = clamp(3.0 * (heat - 0.15), 0.0, 1.0) + clamp(8.0 * (poison - 0.05), 0.0, 1.0) + clamp(2.0 * (c.venom - 0.6), 0.0, 1.0);
  c.health -= dt * 0.15 * min(spill, 1.0) * min(f32(c.org[LYSOSOMES]) / bf, 0.15);   // cause of death: poison
  // Harsh light and peroxide break DNA. Mending it costs energy, and what stays broken is copied wrongly.
  // More genes mean more that can break. A nucleus keeps most harm away, so only cells with one can carry many.
  let genome = genome_of(sp.want, sp.kinds, sp.ill.w);
  // Many nuclei hold spare copies of every gene.
  let at_risk = f32(genome) / 24.0 * (1.0 - 0.5 * sp.kinds[1].w) * (1.0 - 0.7 * min(f32(c.org[NUCLEUS]) / (0.06 * bf), 1.0))
    // A sleeping cell winds its DNA up tight, where little can reach it. A starving bacterium packs it into a crystal.
    * (1.0 - 0.6 * max(c.rest, f32(c.org[NUCLEUS] == 0) * smoothstep(0.75, 0.92, hungry)));
  // The rays of ore break it, too. Dark pigment catches them, and some cells live from that, as fungi in Chernobyl do.
  let rays = f32(stuff(ground[patch_of(c.pos)]) == RAYS) * (0.15 + P.reactor);
  c.harm += dt * at_risk * 0.02 * rays * (1.0 - 0.8 * sp.coat.z);
  c.atp += dt * bf * 0.06 * rays * sp.coat.z * (1.0 - c.rest);
  c.harm += dt * at_risk * (0.025 * burnt + 0.4 * max(poison - 0.025, 0.0)
    // Iron turns peroxide into something far worse, so a full store of it is a risk without peroxisomes.
    + 0.25 * (1.0 - 0.6 * caged) * min(poison, 0.1) * min(f32(c.iron) / (0.012 * bf), 1.5));
  // One of the repair enzymes runs on light itself, so harm heals faster by day.
  let mend = min(c.harm, dt * pace * power * (0.004 + 0.05 * sp.repair) * (0.7 + 0.8 * min(light, 1.0)));
  c.harm = min(c.harm - mend, 2.0);
  spent += mend * bf * 0.3 + dt * pace * bf * (0.001 * sp.repair + 0.002 * sp.helper);
  c.health -= dt * 0.05 * max(c.harm - 1.0, 0.0);   // cause of death: broken DNA

  // Venom of others comes in, less through a wall, and works weaker in a large body. Antidote takes it apart.
  let hurt = hurt_of(id.x) * (1.0 - 0.6 * clamp((f32(c.org[WALL]) * 12.0 + f32(c.shell) * 6.0) / bf, 0.0, 1.0)) * (1.0 - 0.9 * c.rest) * (1.0 - 0.9 * sp.arms.z) * (1.0 - 0.5 * sp.skin.z) * (1.0 - 0.3 * sp.skin.w) * dozes;
  c.venom = min((c.venom + P.dt * 0.5 * hurt * min(sqrt(400.0 / bf), 2.0)) * exp(-P.dt * (0.4 + 0.6 * sp.arms.z
    // Smooth ER takes poisons apart, as in the cells of a liver.
    + 0.4 * min(12.0 * f32(c.org[SMOOTH_ER]) / bf, 1.0))), 1.5);
  c.health -= P.dt * 0.12 * max(c.venom - 0.15, 0.0);   // cause of death: poison
  // Some poisons make holes. What leaks out feeds whoever is near. A second membrane and a wall keep them out.
  let holes = holes_of(id.x) * dozes * (1.0 - 0.7 * sp.skin.z) * (1.0 - 0.6 * clamp(f32(c.org[WALL]) * 8.0 / bf, 0.0, 1.0)) * (1.0 - 0.8 * c.rest)
    // Fat stores patch holes within seconds.
    * (1.0 - 0.5 * clamp(4.0 * f32(c.lipid) / bf - 0.4, 0.0, 1.0))
    // Lysosomes rush to the hole, melt into the skin and close it.
    * (1.0 - 0.4 * min(20.0 * f32(c.org[LYSOSOMES]) / bf, 1.0));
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
  let alarm = awake > 0.0 && c.atp > 0.1 * atp_max && (eater_of(id.x) != 0u || hurt > 0.1 || (hunts && sp.arms.x > 0.05 && c.touched > 0.05 && c.kin <= 0.0) || fires(act_a.w)
    // With snap muscles a pure hunter also leaps at prey right in front of it. Plants don't run, so nobody else needs to. After each leap the calcium has to be pumped back first.
    || (sp.arms.w > 0.05 && c.spark < 0.15 && c.org[FOOD_VACUOLES] > 0 && c.mouth >= 0.0 && prey_ahead(id.x) > 0.6 && diet(sp.taste).y > 0.8));
  c.spark = select(c.spark * exp(-2.5 * P.dt), 1.0, alarm);
  if (c.spark > 0.5) {
    // Darts are made of protein, which stays behind in the water.
    let shot = some(c.packed, whole(P.dt * 0.015 * bf * sp.arms.x));
    c.packed -= shot;
    give(at, DEBRIS_C, shot); give(at, DEBRIS_N, shot);
    spent += P.dt * bf * (0.008 * sp.arms.w + 0.02 * sp.glow);
  }
  // Weapons and defences are paid for every second, whether they are used or not. Staying alive costs 0.045 on this scale.
  spent += dt * pace * bf * (dot(sp.arms, vec4f(0.004, 0.004, 0.002, 0.007)) + 0.0015 * sp.glow);
  // Whoever brews venom without an antidote poisons itself a little.
  c.health -= dt * pace * 0.004 * max(sp.arms.y - sp.arms.z - 0.2, 0.0);

  spent += dt * pace * bf * (0.001 * (sp.form.x + sp.form.y) + 0.002 * (sp.coat.y + sp.coat.z + sp.coat.w) + 0.008 * sp.spikes + 0.07 * f32(c.shell) / bf);
  // Salt, pressure, alarm, slime and hiding from a host.
  spent += dt * pace * bf * (dot(sp.sea, vec4f(0.001, 0.001, 0.001, 0.0015)) + 0.002 * sp.lodge.x + 0.002 * sp.lodge.y);
  // Lasting long takes constant repair, and living fast is cheap.
  spent += dt * pace * bf * 0.004 * log2(max(sp.life, 60.0) / 300.0);

  // Enzymes, tools and better skins all cost energy. A mesh is the cheapest wall, and glass needs little, too.
  let wall_cost = dot(wall_kinds(sp.walls), vec4f(0.008, 0.0, 0.01, 0.006)) * f32(c.org[WALL]);
  spent += dt * pace * (wall_cost + bf * (0.002 * dot(sp.cut, vec4f(1.0)) + dot(sp.eat, vec4f(0.015, 0.006, 0.02, 0.002)) + dot(sp.skin, vec4f(0.0006, 0.0012, 0.002, 0.006)) + 0.003 * sp.ether));

  spent += dt * pace * bf * (0.02 * torn + 0.004 * sp.kinds[4].x);
  // Second versions of parts have their price, too. Every link of the brain costs a little.
  let k0 = sp.kinds[0]; let k1 = sp.kinds[1]; let k5 = sp.kinds[5]; let k6 = sp.kinds[6];
  spent += dt * pace * bf * (0.0012 * (sp.kinds[2].z + sp.kinds[2].w + odd.z + odd.w + k6.z) + 0.005 * k1.y + 0.0015 * (k1.x + sp.kinds[4].z + sp.kinds[4].w + k5.x) + 0.001 * (k5.y + k6.x + k6.y + odd.x + odd.y + sp.leftover) + 0.002 * k6.z);
  spent += dt * pace * bf * (0.003 * sp.ill.y + 0.0005 * sp.bond.x + 0.001 * dot(sp.bond.yzw, vec3f(1.0)) + 0.001 * sp.guest.w + 0.0006 * dot(sp.pact.xyz, vec3f(1.0)) + 0.0015 * sp.guest.y * f32(c.org[CHLOROPLASTS] > 0));
  spent += dt * pace * 0.001 * (128.0 - 16.0 * floor(6.8 * k5.w));

  // Much carbon dioxide makes water sour. Pumps fight the acid, chalk dissolves in it, and too much of it kills.
  // Much ammonium poisons, because it takes the voltage from the membrane. Whoever lives from it is used to it.
  c.health -= dt * 0.03 * clamp(nit / 450.0 - 1.0, 0.0, 1.5) * (1.0 - 0.9 * sp.bond.z) * (1.0 - 0.8 * c.rest);   // cause of death: poison
  let sour = sourness(at) * (1.0 - 0.5 * sp.ether) * (1.0 - 0.85 * tough);
  let gone = some(c.shell, whole(dt * 0.01 * sour * f32(c.shell)));
  c.shell -= gone; c.co2 += gone;
  spent += dt * pace * bf * 0.006 * sour;
  // A large body holds more against it.
  c.health -= dt * 0.016 * max(sour - 1.0, 0.0) * min(sqrt(250.0 / bf), 1.0) * (1.0 - 0.8 * c.rest);   // cause of death: acid

  if (awake > 0.0 && c.atp > 0.12 * atp_max && c.divide <= 0.0) {
    // Chalk grows from carbon dioxide until the shell is as thick as the genes ask for.
    let chalk = some(c.co2, whole(dt * 0.02 * bf * clamp(sp.coat.x - 5.0 * f32(c.shell) / bf, 0.0, 1.0) * (1.0 - 0.8 * min(sour, 1.0))));
    c.co2 -= chalk; c.shell += chalk; spent += f32(chalk) * 0.5;
    // Smooth ER turns sugar into lipids for membranes and stores.
    // Algae that catch light but find no nitrogen can't build protein, so they turn their sugar into oil. Most crude oil began
    // that way.
    let oily = 1.2 * leafy * f32(c.org[NUCLEUS] > 0) * smoothstep(0.05, 0.01, f32(c.ammonium + c.amino) / bf);
    let fatty = clamp(1.0 - f32(c.lipid) / (0.45 * bf * (1.0 + 0.8 * sp.kinds[2].z + oily) + 3.0 * f32(c.org[STORAGE_VACUOLE])), 0.0, 1.0);
    let lip = some(c.sugar, whole(dt * 0.16 * bf * able(c.org[SMOOTH_ER], 0.05, bf) * fatty * f32(c.sugar) / (f32(c.sugar) + 0.1 * bf)));
    c.sugar -= lip;
    c.lipid += lip; spent += f32(lip) * 0.15;
    // Sugar and ammonium become amino acids; with phosphate these become nucleotides.
    // Chloroplasts drive it with light, so plants build by day, and hardly at night or in the dark.
    let sunny = mix(1.0, 0.6 + 2.0 * light / (0.6 + light) * (1.0 - 0.5 * dazed), leafy);
    let aa = min(whole(dt * 0.1 * bf * sunny * clamp(1.2 - f32(c.amino) / (0.15 * bf), 0.0, 1.0)), min(c.sugar, c.ammonium));
    c.sugar -= aa; c.ammonium -= aa; c.amino += aa; spent += f32(aa) * 0.4;
    let nt = min(whole(dt * 0.02 * bf * clamp(1.2 - f32(c.nucleo) / (0.08 * bf), 0.0, 1.0)), min(c.amino, c.phosphate));
    c.amino -= nt; c.phosphate -= nt; c.nucleo += nt; spent += f32(nt) * 0.3;

    // DNA to RNA: genes in the nucleus are copied to messengers, which wear out again.
    var slow = clamp(1.4 - bf / aim, 0.0, 1.0) * clamp(1.0 + 0.6 * act_b.y, 0.4, 1.6);
    // Whatever a cell can do besides living takes up ribosomes that could build its body, and the more of it there is, the
    // more they get in each other's way. So nobody can have everything. The same sum as `load` in body.rs.
    let load = dot(sp.arms, vec4f(0.05, 0.05, 0.03, 0.07)) + 0.04 * sp.glow + 0.125 * sp.spikes + 0.02 * (sp.helper + sp.repair)
      + dot(sp.form.xy, vec2f(0.01, 0.025)) + dot(sp.coat, vec4f(0.18, 0.025, 0.01, 0.02)) + dot(sp.eat, vec4f(0.16, 0.05, 0.15, 0.03))
      + 0.015 * dot(sp.cut, vec4f(1.0)) + dot(sp.skin, vec4f(0.015, 0.008, 0.03, 0.075)) + 0.04 * sp.ether + 0.045 * sp.outside + 0.02 * sp.leftover
      + 0.38 * sp.nitro + 0.03 * sp.ill.y + dot(sp.bond, vec4f(0.01, 0.02, 0.07, 0.06)) + 0.02 * sp.guest.w + dot(sp.pact.xyz, vec3f(0.09, 0.01, 0.01))
      + dot(sp.sea, vec4f(0.02, 0.02, 0.015, 0.02)) + 0.04 * sp.lodge.x + 0.02 * sp.lodge.y + 0.125 * k1.y + 0.26 * k6.z + 0.06 * (sp.kinds[2].x + sp.kinds[4].x)
      + 0.01 * dot(k0 + k1 + sp.kinds[2] + odd + sp.kinds[4] + k5 + k6, vec4f(1.0));
    slow *= 1.5 * fitting / (1.0 + load * (1.0 + 2.0 * load));
    // Building a kitchen and a mouth at once holds up the rest. Energy alone would be no price for who has both. In a small
    // cell that lives from light both are close together, so the first eaters and the first plants can get through this.
    let stony = clamp(2.0 * sp.skin_vent + 2.0 * dot(sp.bond.yzw, vec3f(1.0)), 0.0, 1.0);
    slow *= 1.0 - 0.5 * torn * max(min(bf / 600.0, 1.0), 0.8 * stony);
    // Who is made to live fast builds fast, and who is made to last builds with care.
    slow *= pow(400.0 / max(sp.life, 60.0), 0.3);
    // The DNA fills a small cell and leaves less room for ribosomes. In a large one everything has further to go. Eaters make
    // up for that with what they swallow.
    // Loose DNA takes more room than DNA that a nucleus packs.
    // In a giant everything has far to go, unless threads of actin keep its fluid streaming in circles.
    slow *= 1.0 - 0.2 * smoothstep(500.0, 1200.0, bf) * (1.0 - min(20.0 * f32(c.org[ACTIN]) / bf, 1.0));
    // When salt draws the water out, everything inside gets so crowded that hardly anything finds its partner.
    slow *= clamp(1.0 - 1.5 * mild * (0.85 - swell), 0.4, 1.0);
    // Viruses take over the ribosomes, so hardly anything is built for the cell itself any more.
    slow *= 1.0 - 0.8 * min(2.0 * max(c.virus, 0.0), 1.0);
    // Drops of protein that have set hard hold on to messages and helpers that the cell needs.
    slow *= 1.0 - 0.45 * c.stuck;
    let spare_room = max(1.0 - f32(genome) * select(1.5, 1.0, c.org[NUCLEUS] > 0) / bf, 0.3);
    slow *= spare_room * spare_room * select(min(pow(320.0 / bf, 1.4), 1.15), 1.0, animal);
    // Half of all algae can't make vitamin B12 and get it from bacteria. Where microbes work on leftovers, there is enough of it.
    if (sp.kind == 0u && c.org[NUCLEUS] > 0) { slow *= 0.88 + 0.2 * broth / (8.0 + broth); }
    // Animals grow slower where their own kind is crowded.
    if (animal) { slow /= 1.0 + max(mix(look(at, SCENT_GRAZER), look(at, SCENT_HUNTER), meat) - bf * 0.2, 0.0) / mix(P.crowd.x, P.crowd.y, meat); }
    // While its chromosomes are wound up tight for a division, a cell with a nucleus can't read them.
    slow *= 1.0 - 0.6 * f32(c.divide > 0.0 && c.org[NUCLEUS] > 0);
    let tr = some(c.nucleo, whole(dt * 0.036 * bf * able(c.org[NUCLEUS], 0.08, bf) * (1.0 + 0.3 * k1.z * min(bf / 400.0, 1.5) + 0.6 * k1.w * min(bf / 500.0, 1.5)) * slow * f32(c.dna) / f32(genome)));
    c.nucleo -= tr;
    c.mrna += tr; spent += f32(tr) * 0.3;
    // RNA to protein: ribosomes string amino acids together.
    // Building pauses while finished proteins wait for fat to be delivered with.
    // When spoilt protein piles up, the cell stops building and tidies up first.
    let queue = clamp(1.5 - f32(c.raw + c.packed + c.folded) / (0.1 * bf), 0.0, 1.0) * (1.0 - 0.6 * smoothstep(0.05, 0.12, f32(c.waste) / bf));
    let message = 1.2 * f32(c.mrna) / (f32(c.mrna) + 0.045 * bf);
    // Ribosomes only hold together with plenty of potassium, which is why every cell on Earth pumps it in.
    let held_ = 0.4 + 0.6 * smoothstep(0.02, 0.2, f32(c.k) / bf);
    let tl = some(c.amino, whole(dt * 1.8 * f32(c.org[RIBOSOMES]) * held_ * message * slow * stalled * power * queue * effort * ringed));
    c.amino -= tl;
    c.raw += tl; spent += f32(tl) * 2.0;
    // Rough ER folds them. Some come out wrong and are thrown away.
    let fo = some(c.raw, whole(dt * 0.6 * f32(c.raw) * able(c.org[ROUGH_ER], 0.07, bf)));
    c.raw -= fo;
    // Heat, cold and salt inside make more of them come out wrong. Helper proteins hold them in shape while they fold.
    // Long chains of phosphate do that, too, and did it perhaps before there were any proteins for it.
    let chained = 1.0 - 0.35 * smoothstep(0.08, 0.25, f32(c.phosphate) / bf);
    let bad = whole(f32(fo) * min(0.06 + 0.5 * heat + 0.2 * cold + 0.15 * max(na_in * mild - 0.3, 0.0), 0.5) * (1.0 - 0.7 * sp.helper) * chained);
    c.folded += fo - min(bad, fo); c.waste += min(bad, fo); spent += f32(fo) * 0.4;
    // Heat unfolds proteins.
    let undone = some(c.folded, whole(dt * 2.0 * heat * f32(c.folded)));
    c.folded -= undone; c.waste += undone;
    // Golgi sorts and packs them into vesicles.
    let pa = some(c.folded, whole(dt * 0.6 * f32(c.folded) * able(c.org[GOLGI], 0.045, bf)));
    c.folded -= pa;
    c.packed += pa; spent += f32(pa) * 0.2;
    // Vesicles travel along microtubules to where parts are missing, and fuse there.
    var go = min(whole(dt * 0.8 * f32(c.packed) * able(c.org[MICROTUBULES], 0.03, bf) * tubes), min(c.packed, c.lipid / 2));
    if (go > 0) {
      var best = 0u;
      var most = -1.0;
      // Gene switches: more or less of some parts while a signal is strong or weak enough.
      let a = switched(sp.switches[0], own); let b = switched(sp.switches[1], own); let d3 = switched(sp.switches[2], own);
      // A cell rebuilds itself to suit the place where it lives: larger antennas in dim light, more ovens when it is hungry and
      // there is oxygen, more smooth ER after poison, and more of whatever clears away what has piled up.
      let bright = 1.0 + 0.3 * dim - 0.2 * dazed;
      let ovens = select(0.7, 1.0 + 0.3 * smoothstep(0.5, 0.9, hungry), oxy > 0.05);
      let detox = 1.0 + 0.8 * min(2.0 * c.venom, 1.0);
      let clears = 1.0 + 0.6 * smoothstep(0.02, 0.05, poison);
      let shreds = 1.0 + 0.6 * smoothstep(0.04, 0.1, f32(c.waste) / bf);
      let solves = 1.0 + 0.3 * smoothstep(0.2, 0.6, f32(c.gut_c) / bf);
      // Proteins that wait to be folded make the rough ER grow.
      let folds = 1.0 + 0.5 * smoothstep(0.02, 0.07, f32(c.raw) / bf) + 0.3 * smoothstep(0.05, 0.12, f32(c.waste) / bf);
      let pumped = 1.0 + 0.4 * smoothstep(0.2, 0.5, na_in);
      for (var k = 0u; k < PARTS; k++) {
        let suits = select(1.0, bright, k == CHLOROPLASTS) * select(1.0, ovens, k == MITOCHONDRIA) * select(1.0, detox, k == SMOOTH_ER) * select(1.0, clears, k == PEROXISOMES)
          * select(1.0, shreds, k == PROTEASOMES) * select(1.0, solves, k == LYSOSOMES) * select(1.0, pumped, k == PUMPS) * select(1.0, folds, k == ROUGH_ER);
        let want = suits * sp.want[k / 4u][k % 4u] * select(1.0, a.y, a.x == f32(k)) * select(1.0, b.y, b.x == f32(k)) * select(1.0, d3.y, d3.x == f32(k));
        let d = want - f32(c.org[k]) / bf + roll() * 0.004;
        // New ribosomes come from the nucleolus.
        if (want > 0.0 && d > most && (k != RIBOSOMES || c.org[NUCLEOLUS] > 0 || sp.want[0].w == 0.0)) { most = d; best = k; }
      }
      // Ribosomes hold much of the phosphorus of a cell. Where it is rare, those that grow fast feel it first.
      if (best == RIBOSOMES) { go = min(whole(f32(go) * (0.25 + 0.75 * clamp(f32(c.phosphate) / (0.03 * bf), 0.0, 1.0))), go); }
      // Proteins of the skin are threaded into it while they are built, which in cells with a nucleus only the rough ER does.
      if (best == MEMBRANE && c.org[NUCLEUS] > 0) { go = min(whole(f32(go) * (0.6 + 0.4 * min(f32(c.org[ROUGH_ER]) / (0.03 * bf), 1.0))), go); }
      c.org[best] += go; c.packed -= go; c.lipid -= go * 2; spent += f32(go) * 0.4;
    }
    // Before dividing, the whole DNA is copied.
    // Bacteria begin with the next copy before the last one is done when there is plenty to eat, and so divide twice as fast as
    // the copying takes. Those with a nucleus have to wait until they are nearly grown.
    let early = select(0.8, 0.8 - 0.35 * min(f32(c.nucleo) / (0.08 * bf), 1.0), c.org[NUCLEUS] == 0);
    if (bf > early * aim && c.dna < 2 * genome) {
      let copy = min(some(c.nucleo, whole(dt * 3.5 * (1.0 + 0.6 * k5.z - 0.15 * k5.y))), 2 * genome - c.dna);
      c.nucleo -= copy;
      c.dna += copy; spent += f32(copy);
      c.harm += 0.012 * f32(copy) * max(at_risk - 0.8, 0.0);
      // Harsh light harms DNA most while it lies open to be copied, so many algae wait for the night.
      // With an inner clock it knows when that is.
      c.harm += 0.02 * (1.0 - 0.7 * k6.x) * f32(copy) * min(burnt, 2.0);
    }
  }
  // In sleep and under heat, messages are packed into grains and kept, so that work can go on at once later.
  let out_mrna = some(c.mrna, whole(dt * 0.08 * f32(c.mrna) * pace * (1.0 - 0.8 * max(c.rest, min(4.0 * heat, 1.0)))));
  c.mrna -= out_mrna;
  c.nucleo += out_mrna;

  // Parts wear out. Proteasomes and lysosomes recycle them.
  // Those that work hardest wear out first: chloroplasts in glaring light, and mitochondria when they burn the most.
  let old = u32(roll() * f32(PARTS)) % PARTS;
  // In heat a few degrees above what suits it, a cell throws its chloroplasts out and turns pale, as corals do.
  let bleached = 14.0 * smoothstep(0.55, 1.2, off / width) + 25.0 * f32(sp.want[2].y <= 0.0)
    // Without nitrogen it takes its own green apart to live on it, so blooms fade before they end.
    + 5.0 * f32(sp.kind == 0u) * smoothstep(0.02, 0.0, f32(c.ammonium + c.amino) / bf);
  // Without energy the fluid sets like glass. Nothing moves in it any more, and so little breaks: yeast outlasts hunger that way.
  let set_ = 1.0 - 0.4 * smoothstep(0.88, 0.98, hungry) * (1.0 - c.rest);
  // When building blocks run out, ribosomes are the first to be taken apart: there are thousands, and they have nothing to do.
  // Bacteria lay most of theirs to sleep in pairs instead, and are the first to grow again when food comes.
  let scarce = select(10.0, 2.0, c.org[NUCLEUS] == 0) * smoothstep(0.015, 0.003, f32(c.amino) / bf) * f32(f32(c.org[RIBOSOMES]) > 0.5 * sp.want[1].x * bf);
  let strain = select(0.0, scarce, old == RIBOSOMES) + select(0.0, 12.0 * dazed + bleached, old == CHLOROPLASTS) + select(0.0, 2.5 * need * (1.0 - 0.5 * thrift), old == MITOCHONDRIA) + select(0.0, 1.5 * icy, old == MICROTUBULES);
  if (c.org[old] > 3) {
    let w = min(whole(dt * 0.0011 * f32(PARTS) * f32(c.org[old]) * pace * (1.0 + 20.0 * poison + 6.0 * heat + strain) * set_), c.org[old] - 3);
    c.org[old] -= w; c.waste += w; c.lipid += w * 2;
  }
  let out_waste = some(c.waste, whole(dt * f32(c.waste) * (0.008 + 12.0 * f32(c.org[PROTEASOMES]) / bf) * (1.0 + smoothstep(0.05, 0.12, f32(c.waste) / bf))));
  c.waste -= out_waste;
  c.amino += out_waste;
  // What piles up clumps together and gets in the way of everything, as in the nerve cells of old people.
  // A storage vacuole takes some of it in, where it harms nobody.
  c.health -= dt * min(0.6 * max(f32(c.waste) / bf - 0.1 - 0.5 * min(f32(c.org[STORAGE_VACUOLE]) / bf, 0.08), 0.0), 0.08);   // cause of death: old age

  // Surplus protein is stripped for fuel, and the ammonium leaves through the membrane.
  let strip = some(c.amino, whole(dt * 0.6 * (f32(c.amino) - bf * select(0.25, 0.02, c.sugar + c.lipid < 8 && c.atp < 0.4 * atp_max))));
  c.amino -= strip;
  c.sugar += strip; c.ammonium += strip;
  let extra_n = some(c.ammonium, whole(dt * 0.8 * (f32(c.ammonium) - 0.2 * hoard * bf)));
  c.ammonium -= extra_n;
  give(at, NITROGEN, extra_n);
  let extra_p = some(c.phosphate, whole(dt * 0.8 * (f32(c.phosphate) - 0.16 * bf - 1.3 * grains)));
  c.phosphate -= extra_p;
  give(at, PHOSPHATE, extra_p);
  let excess = some(c.sugar, whole(dt * (f32(c.sugar) - 0.9 * bf)));
  c.sugar -= excess;
  give(at, SUGAR, excess);

  // Hungry cells do what real ones do. First they live on their own body and go on looking for food.
  // Only when they have grown thin, they form a cyst and rest, almost without cost.
  // The smell of enough prey keeps them awake, or wakes them. That gives thinned-out prey time to recover.
  // Hunters notice it at less smell than would feed them well. Any lower, and too few would be left in cysts for a winter.
  let prey = animal && prey_at(at, diet(sp.taste)) > mix(1.0, 0.8, meat) * P.prey_smell;
  // Light, sulfide, dissolved sugar, scraps outside and what fermenting leaves keep others awake, or wake them,
  // where these bring in more than staying alive costs.
  // Large bodies burn less for each part, as in all real life (Kleiber's law).
  // Moulds live slowly.
  let mould = f32(c.org[NUCLEUS] > 0 && c.org[CHLOROPLASTS] == 0) * (1.0 - mouthy) * sp.outside;
  let upkeep = 0.045 * bf * pow(180.0 / max(bf, 40.0), 0.2) * select(1.0, mix(P.cost.x, P.cost.y, meat), animal) * (1.0 - 0.35 * mould);
  let fare = 14.0 * hands * skin * drive * sug / (40.0 * calm + sug) + fixed + gassy + 0.18 * (1.0 - 0.75 * mouthy) * bf * sp.outside * power * (deb + 2.0 * mould * max(sp.cut.x, sp.cut.z) * fibers) / (70.0 - 45.0 * mould + deb + mould * fibers) * (1.0 + 1.5 * mould)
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
    // Without energy its pumps stand still. Before the water bursts it, a starving cell shuts itself in.
    else if (starving && swell > 1.3 && sleepy > -0.6) { c.rest = 1.0; }
    else if (starving && bf > 0.42 * sp.size && !waits) { digest_self(&c, whole(dt * bf * 0.006)); }
    else if (starving && !good && sleepy > -0.6) {
      // When a slime mould starves, one in five of its cells dies in the stalk that lifts the spores of the others.
      if (sp.sea.w > 0.1 && c.kin > 0.3 && (c.seed >> 5u) % 5u == 0u) { c.health = -0.2; } else { c.rest = 1.0; }
    }
  } else if (!early && (c.atp > 0.35 * atp_max || good)) { c.rest = 0.0; }
  // The brine that drips from the ice freezes everyone it touches. Whoever lives through it wakes up when it is gone.
  if (stuff(ground[patch_of(c.pos)]) == ICICLE) { c.rest = 1.0; c.health -= dt * 0.004; }   // cause of death: heat or cold

  // Waves shake those that can glow, and at night a stormy sea lights up.
  // Bacteria that can glow do it together, once enough of their kind are around. At night they turn whole seas milky.
  // The first ones set off their neighbours, and all of them shine on until it gets light. Their enzyme uses up oxygen that
  // would turn into peroxide.
  let milky = sp.kind == 3u && sp.glow > 0.05 && c.org[NUCLEUS] == 0 && c.light < 0.25 && (c.kin > 0.3 || c.seen > 0.3);
  if (milky) { c.peroxide *= exp(-P.dt * 0.6 * sp.glow); }
  let tossed = milky || sp.glow > 0.05 && P.day < 0.7 && roll() < (1.0 - exp(-P.dt * 1.2 * sp.glow)) * smoothstep(0.15, 0.6, P.storm) * exp(-9.0 * depth_of(c.pos.y));
  // Flashing, changing its smell and floating or sinking on purpose cost energy too.
  c.flash = select(c.flash * exp(-5.0 * P.dt), 1.0, awake > 0.0 && c.atp > 0.2 * atp_max && (flashes(act_a.w) || (c.spark > 0.5 && sp.glow > 0.05) || tossed));
  spent += dt * awake * bf * (select(0.03, 0.004, milky) * f32(c.flash > 0.5) + 0.003 * abs(act_a.y) + 0.004 * abs(act_a.z));

  // Everything costs energy: staying alive, and swimming most of all.
  // The tail of a bacterium is driven by salt that flows in, not by fuel, so salty water carries a part of the cost.
  let salt_drive = 1.0 - 0.4 * f32(c.org[NUCLEUS] == 0) * min(na_out / 0.6, 1.0);
  let strokes = salt_drive * f32(c.org[FLAGELLA]) * (0.8 + 0.2 * k0.x + 0.1 * k0.y) + f32(c.org[CILIA]) * 0.5 * (1.0 + 0.4 * k0.z) + 0.6 * f32(c.org[ACTIN]) * c.grab;
  // Whoever is attacked smells of it, and its kin nearby notice.
  if (sp.sea.z > 0.05 && awake > 0.0 && (eater_of(id.x) != 0u || hurt > 0.1 || holes > 0.1)) {
    give(at, ALARM, whole(P.dt * 25.0 * sp.sea.z));
    // The smell of bitten algae also leads hunters to whoever is grazing there.
    if (!animal) { give(at, SCENT_GRAZER, whole(P.dt * 12.0 * sp.sea.z)); }
  }
  // Parasites take their share, one after the other. Too many of them tear their host apart.
  if (lodger != 0u) {
    // A bacterium has no lysosomes to defend itself. Whoever gets into one eats it empty from within and leaves the shell.
    let small_host = f32(c.org[NUCLEUS] == 0);
    let share_ = min(P.dt * (0.02 + 0.1 * small_host) * lodgers, 0.2);
    // Amino acids count as the sugar and the ammonium they are made of.
    let meat_ = sure(id.x, some(c.amino, whole(f32(c.amino) * share_)));
    c.amino -= meat_; c.sugar += meat_; c.ammonium += meat_;
    let gift = vec3i(sure(id.x, meat_ + some(c.sugar - meat_, whole(f32(c.sugar - meat_) * share_))), sure(id.x, meat_ + some(c.ammonium - meat_, whole(f32(c.ammonium - meat_) * share_))), sure(id.x, some(c.phosphate, whole(f32(c.phosphate) * share_))));
    c.sugar -= gift.x; c.ammonium -= gift.y; c.phosphate -= gift.z;
    let to = (lodger - 1u) * 8u;
    atomicAdd(&meals[to], gift.x); atomicAdd(&meals[to + 1u], gift.y); atomicAdd(&meals[to + 2u], gift.z);
    c.health -= P.dt * (0.025 * small_host + 0.002 * min(lodgers, 8.0) + 0.04 * max(lodgers - 8.0, 0.0));   // cause of death: parasites
  }
  let used = spent + dt * pace * (upkeep + c.thrust * strokes);
  c.atp -= used; c.burnt += max(used, 0.0);
  if (c.atp <= 0.0) {
    c.atp = 0.0;
    // The cysts of animals outlast long times without prey, as those of real amoebas and ciliates do.
    c.health -= dt * select(0.12, select(0.006, 0.003, fauna), c.rest > 0.0);
    digest_self(&c, whole(dt * bf * 0.006 * pace * pace));
  } else if (c.atp > 0.25 * atp_max) {
    // Wounds close with fat for new skin.
    // Giants with a nucleus in reach of every place grow whole parts again, as the trumpet animalcule does from a hundredth of
    // itself.
    let regrows = 1.0 + (0.6 + 0.9 * sp.kinds[1].w) * smoothstep(500.0, 900.0, bf) * f32(c.org[NUCLEUS] > 0);
    c.health = min(c.health + dt * 0.02 * regrows * (0.7 + 0.7 * min(4.0 * f32(c.lipid) / bf, 1.0)), 1.0);
  }
  c.atp = min(c.atp, atp_max);
  // Viruses. They hold on to a mark on the skin, and only fit those whose mark is like their own.
  // Slime holds many of them back before they reach the skin.
  // Eaters digest most viruses that they swallow, as the small grazers of real seas do. Hunters live too far apart for most of them.
  let catching = viruses_at(at);
  if (c.virus <= 0.0 && catching.x > 0.0) {
    let clan = family(catching.y);
    // Real algae that are a little too warm no longer let viruses in, and giant viruses need a large host.
    let fits = (1.0 - 9.0 * abs(catching.y - sp.ill.x)) * (1.0 - 0.7 * smoothstep(0.02, 0.15, c.stress)) * select(1.0, 1.5 * smoothstep(70.0, 200.0, bf), clan == GIANT);
    let held = c.virus < 0.0 && abs(c.strain - catching.y) < 0.15;       // a sleeping virus keeps out others like it
    let reached = 1.0 - exp(-P.dt * SPREAD * P.more.z * catching.x * c.radius * open * (1.0 - 0.5 * sp.skin.w) * (1.0 - 0.35 * sp.sea.w) * select(1.0, 0.15 * (1.0 - 0.5 * diet(sp.taste).y), fauna));
    if (fits > 0.0 && !held && roll() < reached * fits) {
      let known = sp.ill.y > 0.05 && sp.ill.z > 0.0 && abs(sp.ill.z - catching.y) < 0.07;
      if (known || roll() < 0.75 * sp.ill.y) {
        // Its enzymes cut the foreign DNA to pieces. Now and then the cell keeps one of them, and knows that virus from then on.
        if (roll() < 0.2) { species[TABLE + id.x].ill.z = max(catching.y, 0.001); }
      } else { c.strain = clamp(catching.y, 0.0, 1.0); c.virus = select(0.01, -1.0, roll() < select(0.12, 0.8, clan == SLEEPER));
        // Some sleepers bring a poison along, and the means to stand it. The poison of cholera came to its bacteria that way.
        if (c.virus < 0.0 && clan == SLEEPER && c.org[NUCLEUS] == 0 && roll() < 0.3) {
          species[TABLE + id.x].arms.y = max(sp.arms.y, 0.35); species[TABLE + id.x].arms.z = max(sp.arms.z, 0.4);
        }
      }
    }
  }
  // Jumping genes can break free when the DNA is damaged. That is how new viruses begin.
  if (c.virus == 0.0 && roll() < P.more.z * P.dt * 0.0004 * (0.02 + sp.ill.w) * (0.1 + min(c.harm, 1.5))) { c.virus = 0.01; c.strain = sp.ill.x; }
  if (c.virus < 0.0) {
    // It wakes up when its host is in trouble, or gets stuck in the DNA and only jumps around there.
    if (roll() < P.dt * (0.0006 + 0.03 * max(c.harm - 0.3, 0.0) + 0.02 * f32(c.health < 0.4) + 0.03 * smoothstep(0.05, 0.3, abs(c.stress)))) { c.virus = 0.01; }
    else if (roll() < P.dt * 0.0003) { c.virus = 0.0; species[TABLE + id.x].ill.w = min(sp.ill.w + 0.15, 1.0); }
  } else if (c.virus > 0.0) {
    // The cell builds new viruses instead of itself. Everything in it runs faster in the warmth, and so does this.
    let clan = family(c.strain);
    // New viruses need building blocks for their DNA, so in a starving cell they are ready late.
    let blocks = 0.5 + 0.5 * min(f32(c.nucleo) / (0.03 * bf), 1.0);
    c.virus += P.dt / 25.0 * blocks * (0.4 + 0.6 * power) * pace * select(select(1.0, 1.4, clan == THIEF), 0.4, clan == GIANT);
    c.atp = max(c.atp - P.dt * bf * select(0.02, 0.008, clan == LEAKER), 0.0);
    if (clan == LEAKER && c.virus > 0.6) {
      // These don't burst their cell. New ones leave through the skin all the time, and it stays weak.
      c.virus = 0.6;
      let out = whole(P.dt * pace * bf * 0.006);
      if (out > 0) { atomicAdd(&water[at + VIRUS], out | (i32(f32(out) * c.strain + roll()) << 16u)); }
      c.health -= P.dt * 0.022;
      if (roll() < P.dt * 0.03 * sp.ill.y) { c.virus = 0.0; }
    }
    // Some give themselves up before the viruses are ready. It saves their relatives nearby, so it comes with the gene that warns them.
    if (c.virus < 0.6 && roll() < P.dt * 0.12 * sp.sea.z * smoothstep(0.05, 0.3, c.virus) * c.kin) { c.health = -0.2; }
    if (c.virus >= 1.0) { c.health = -0.2; }
  }
  // Time wears on cysts too, so that they don't wait for ever.
  // Bacteria and archaea, without a nucleus, keep their few genes in order more easily and wear out half as fast.
  // Whoever eats little clears away its old parts and lives longer, as yeast, worms and mice do.
  c.age += dt * (1.0 - 0.18 * smoothstep(0.4, 0.8, hungry)) * max(pace, 0.25) * select(0.5, 1.0, c.org[NUCLEUS] > 0);
  if (c.age > sp.life * P.more.w) { c.health -= dt * 0.05; }
  // In a sea that is nearly full, waste and touch wear everyone down, and the hungriest first.
  let packed = 1.0 - clamp(f32(atomicLoad(&free[0])) / (0.12 * f32(P.capacity)), 0.0, 1.0);
  // A shell keeps out only half of that, or cysts would be all that is left in the end.
  // Animals live thinly spread, so it hardly reaches them.
  c.health -= dt * 0.05 * packed * (0.35 + hungry) * max(pace, 0.5) * select(1.0, 0.2, fauna);

  // Division: chromosomes condense, line up on the spindle, are pulled apart, and the cell pinches in two.
  if (c.divide > 0.0) { c.divide += dt / 5.0 * (1.0 + 0.9 * k5.z - 0.4 * k5.y) * (0.6 + 0.4 * able(c.org[CENTROSOME], 0.01, bf)) * tubes
    // A ring of actin pulls the two halves apart.
    * (0.8 + 0.3 * min(25.0 * f32(c.org[ACTIN]) / bf, 1.0)); }
  // Most algae divide at night, when no harsh light can break the DNA that they pull apart.
  else if (bf >= aim * (1.0 + 0.1 * leafy * smoothstep(0.5, 1.1, P.day)) * (1.0 - 0.2 * clamp(act_b.w, 0.0, 1.0)) && act_b.w > -0.6 && c.dna >= 2 * genome && c.atp > 0.35 * atp_max && c.health > 0.5 && c.rest == 0.0
    // Cells with a nucleus check their DNA first and wait until it is mended. Those that skip this divide with broken genes.
    && (c.org[NUCLEUS] == 0 || c.harm < 1.2 - sp.repair)) { c.divide = 0.001; }

  let smell = pace * bf * 0.05 * P.stride * (1.0 + 0.4 * awake * act_a.y);
  give(at, ODOR, whole(smell * sp.odor));
  give(at, SCENT_PLANT, whole(smell * select(1.0, leafy, animal)));
  if (animal) { give(at, SCENT_GRAZER, whole(smell * (1.0 - meat) * (1.0 - 0.7 * leafy))); }
  if (meat > 0.0) { give(at, SCENT_HUNTER, whole(smell * meat)); }
  c.radius = mix(c.radius, radius_of(body(&c)) * sqrt(clamp(c.volume / bf, 0.6, 1.5)) * (1.0 + 0.22 * clamp(c.virus, 0.0, 1.0)), min(0.1 * P.stride, 1.0));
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
  let tide = 1.4 * P.tide * vec2f(-sin(p.x * far.x) * cos(p.y * far.y) * far.y, cos(p.x * far.x) * sin(p.y * far.y) * far.x) / max(far.x, far.y);
  // The wind drags the upper water along.
  let deep = wind_deep(P.world, sea_side());
  let push = 1.2 * exp(-p.y / deep) * vec2f((1.0 - p.y / deep) * wind_over(p.x, P.world, P.wind, P.wind_at), 0.0)
    - vec2f(0.0, 1.2 * p.y * exp(-p.y / deep) * (wind_over(p.x + 1.0, P.world, P.wind, P.wind_at) - wind_over(p.x - 1.0, P.world, P.wind, P.wind_at)) * 0.5);
  let off = from_slide(p);
  // An earthquake shakes everything to and fro, near the ground most.
  let shaken = P.sky.y * (0.3 + 0.7 * depth_of(p.y)) * vec2f(9.0 * sin(P.time * 11.0 + p.y * 0.05), 3.0 * sin(P.time * 7.0 + p.x * 0.05));
  let rush = P.slide.z * exp(-dot(off, off)) * vec2f(2.0 * off.x * off.y, 1.0 - 2.0 * off.x * off.x);
  return ((a + b) * stirred(p.y) + tide + push + rush + whirls(p) + shaken - vec2f(0.0, select(2.5, 0.8, white(g))) * vent_of(g)) * (1.0 - 0.8 * rock_of(g));     // hot water rises from vents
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
  // A flash nearby makes small swimmers freeze for a moment.
  let thick = clamp(0.45 + 0.55 * look(spot(c.pos), HEAT) / 1000.0, 0.5, 1.35) * (1.0 - 0.5 * min(c.seen, 1.0) * min(sqrt(150.0 / b), 1.0) * f32(species[TABLE + id.x].kind != 3u));
  let agile = (1.0 + 0.5 * shape_of.w) * (1.0 + 0.4 * species[TABLE + id.x].kinds[0].y) * (1.0 - 0.35 * shape_of.x) * (1.0 + 0.7 * front);
  // Tails spin like a screw, which suits small cells, whip, which suits large ones, or bend the whole skin in waves,
  // which steers well and works between others. Hairs that beat in rows push harder. Fused into legs, they walk.
  let k0 = species[TABLE + id.x].kinds[0]; let k6 = species[TABLE + id.x].kinds[6];
  let tail = 1.0 + 0.3 * k0.x * clamp((b - 200.0) / 300.0, -1.0, 1.0) - 0.15 * k0.y;
  let hairs = 0.5 * (1.0 + 0.7 * k0.z) * (1.0 - 0.6 * k0.w);
  // The tail of a bacterium is a motor that ions turn on their way in, so a good voltage drives it even when energy is short.
  let spins = select(strong, max(strong, clamp(-c.voltage / 70.0, 0.0, 0.8)), c.org[NUCLEUS] == 0);
  let speed = (1.0 + 0.2 * shape_of.x - 0.25 * shape_of.y * (0.6 + 0.8 * shape_of.z) - 0.12 * shape_of.w) * (1.0 - 0.2 * front) * (1.0 - 0.8 * heavy) * thick * (1.0 - 0.6 * clamp(c.virus, 0.0, 1.0)) * 26.0 * sqrt((f32(c.org[FLAGELLA]) * tail * tail + hairs * f32(c.org[CILIA])) / b + 0.03 * c.idle * f32(species[TABLE + id.x].want[2].y <= 0.0)) * c.thrust * spins * (1.0 - 0.25 * species[TABLE + id.x].spikes - 0.15 * species[TABLE + id.x].skin.w - 0.2 * species[TABLE + id.x].sea.w + 0.35 * f32(job_of(c.seed, species[TABLE + id.x].sea.w, c.kin) == JOB_SCOUT)) * (1.0 - 0.7 * min(c.divide * 4.0, 1.0)) * (1.0 + 0.15 * long) * (1.0 - clamp(-c.stress, 0.0, 0.7)) * (1.0 - 0.6 * min(c.venom, 1.0));
  // Snap muscles: the body shortens in a blink and shoots forward.
  let g_at = TABLE + id.x;
  let form = species[g_at].form; let coat = species[g_at].coat; let rear = species[g_at].rear;
  let snap = (1.0 - 0.8 * clamp(f32(c.org[WALL]) / b * 14.0, 0.0, 1.0)) * species[TABLE + id.x].arms.w * strong * awake
    * max(f32(eater_of(id.x) != 0u || hurt_of(id.x) > 0.1), 2.0 * f32(c.spark > 0.6 && c.org[FOOD_VACUOLES] > 0 && prey_ahead(id.x) > 0.6 && diet(species[TABLE + id.x].taste).y > 0.8));
  let bend = clamp(agile * c.turn * (0.13 + clamp(f32(c.org[CILIA]) / b, 0.0, 0.1)) * strong * P.stride * (1.0 - 0.3 * long), -1.2, 1.2);
  var turn = bend + (roll() - 0.5) * 0.1 * sqrt(P.stride);
  // A long step follows the middle of the curve that the cell swims.
  let heading = c.angle + 0.5 * bend * (1.0 - 1.0 / P.stride);
  let fwd = vec2f(cos(heading), sin(heading));
  // Bacteria that live from chemicals taste how much oxygen they get and drift toward the edge where the food from below meets
  // the oxygen from above. Those that live from iron also build a chain of tiny magnets out of it, as bacteria of the mud
  // do. It lines them up with the field of the planet, so they get there straight. In a solar storm the field shakes, and
  // the compass leads them anywhere.
  let mine_ = species[TABLE + id.x];
  if (c.org[NUCLEUS] == 0 && mine_.skin_vent + mine_.bond.y + mine_.bond.z + mine_.bond.w > 0.2) {
    let chain = f32(c.iron) >= 0.008 * b && mine_.bond.w > 0.1;
    let air_ = f32(c.o2) / max(c.volume, 1.0);
    let down = smoothstep(0.2, 0.5, air_) - smoothstep(0.08, 0.02, air_);
    let north = 1.5707963 + f32(chain) * P.more.y * 3.0 * sin(P.time * 0.7 + c.pos.x * 0.02);
    turn += min(P.dt, 0.5) * awake * strong * (sin(north) * cos(c.angle) - cos(north) * sin(c.angle)) * down * select(0.25, 1.0, chain);
  }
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
    + leans * awake * (4.5 * k6.z + 22.0 * k0.w * sqrt(f32(c.org[CILIA]) / b)));
  let jitter = (vec2f(roll(), roll()) - 0.5) * 0.05 * sqrt(P.stride) / c.radius;
  // The spores of a mat are thrown up. Cysts of animals are light and drift up to where plants live, until they are near the surface.
  let rise = vec2f(0.0, -1.5) * c.rest * smoothstep(0.06, 0.2, depth_of(c.pos.y)) * f32(species[TABLE + id.x].kind == 1u || species[TABLE + id.x].kind == 2u || species[TABLE + id.x].sea.w > 0.1);
  // Some parasites steer their host up into the light, where it is seen and eaten, as a fluke does with ants on blades of grass.
  let driven = -1.6 * awake * smoothstep(1.5, 5.0, c.lodgers) * smoothstep(0.03, 0.12, depth_of(c.pos.y));
  // Floats lift the cell, a shell drags it down, and with floats it changes depth faster when it wants to.
  let sinking = 1.5 * awake * strong * act_a.z * (1.0 + 1.5 * coat.y) + 9.0 * max(c.virus, 0.0) * f32(family(c.strain) == SINKER) + 5.0 * heavy * (1.0 - 0.5 * species[g_at].spikes) * (1.0 - 0.6 * form.y * (0.4 + 0.6 * form.z))
    // Salty water is heavy, so everyone floats up in it, as bathers do in the Dead Sea.
    - 1.2 * clamp(look(spot(c.pos), SALT) * (1.0 + P.more.x) / 600.0 - 0.8, 0.0, 1.0) * smoothstep(0.03, 0.12, depth_of(c.pos.y))
    // Fat is lighter than water, starch heavier.
    + clamp(0.8 * f32(c.starch) / b - 0.7 * f32(c.lipid) / b, -0.6, 0.6) - 1.1 * coat.y * awake * smoothstep(0.12, 0.35, depth_of(c.pos.y))
      // The weight of deep water crushes the bubbles.
      * (1.0 - 0.9 * smoothstep(0.6, 0.85, depth_of(c.pos.y)));
  var p = c.pos + (fwd * (speed + crawl + 4.0 * snap) + current(c.pos) * (1.0 - 0.7 * grab) + rise + vec2f(0.0, sinking + driven)) * P.dt + jitter + hit.xy;
  // A stalk grows where the cell leans on rock or the seabed, and holds it at a distance from there.
  var anchor = vec2f(c.anchor_x, c.anchor_y);
  if (anchor.y < 0.0) {
    // A bacterium that rows a partner moves along with it. Its daughters stay there, too.
    let host = held(id.x);
    if (host == id.x) { anchor = vec2f(0.0); }
    else {
      let off = p - cells[host].pos;
      let l = max(length(off), 0.01);
      p -= off / l * max(l - cells[host].radius - c.radius, 0.0) * (1.0 - exp(-6.0 * P.dt));
    }
  } else if (anchor.y > 0.0) {
    if (coat.w < 0.1 || act_b.x < -0.6 || c.rest > 0.0 || c.divide > 0.5 || eater_of(id.x) != 0u) { anchor = vec2f(0.0); }
    else {
      var away = p - anchor;
      away.x -= P.world.x * round(away.x / P.world.x);
      // On an alarm it coils up faster than almost anything alive, and pulls the cell away.
      let long_ = c.radius * (1.4 + 2.2 * coat.w * (1.0 - 0.85 * smoothstep(0.1, 0.5, c.spark)));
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
  // Waves throw small cells into the air as spray. The wind carries them far, and they rain down in other waters, half dried
  // out, unless a tough shell keeps them wet. In calm weather bursting bubbles do the same now and then.
  var spout = 0.0;
  for (var i = 0u; i < ZONES; i++) { if (P.zones[i].w > 25.0 && P.zones[i].y < 1.0) { let off = zone_off(c.pos, i); spout += 0.2 * exp(-dot(off, off)); } }
  if (to.y < 2.0 + 8.0 * spout && roll() < P.dt * (spout + 0.0015 + 0.05 * P.sky.z) * min(0.5 / c.radius, 1.5) && !solid(to)) {
    let far = P.world.x * (0.04 + 0.4 * roll()) * select(-1.0, 1.0, wind_over(c.pos.x, P.world, 1.0, P.wind_at) + 0.3 * (roll() - 0.5) > 0.0);
    let land = vec2f(fract((to.x + far) / P.world.x) * P.world.x, c.radius + 0.5);
    if (!solid(land)) {
      let wet = max(c.rest, 0.8 * clamp(f32(c.org[WALL]) / b * 12.0, 0.0, 1.0));
      cells[id.x].pos = land; cells[id.x].prev = land;
      cells[id.x].volume *= mix(0.7, 1.0, wet);
      cells[id.x].health -= 0.35 * (1.0 - wet) * (0.5 + roll());
      return;
    }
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
  if (what < 0.2) { (*g).warm = clamp((*g).warm + (roll() - 0.5) * 0.45, 0.1, 2.8); return; }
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
  // Genes against poison and viruses lie on small rings of their own, which are handed on most easily. That is how germs
  // learn to live with medicine.
  if (roll() < 0.3) { (*g).arms.z = max((*g).arms.z, from_.arms.z); (*g).ill.y = max((*g).ill.y, from_.ill.y); return; }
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
  if (k < 4u) {
    // Whoever begins to live in a mat also begins to share there. That can get lost again.
    if (k == 3u && (*g).sea.w == 0.0 && by > 0.0) { (*g).pact.y = max((*g).pact.y, 0.4); }
    (*g).sea[k] = clamp((*g).sea[k] + by, 0.0, 1.0);
  }
  else if (k == 4u) { if ((*g).size < 500.0 || (*g).lodge.x > 0.0) { (*g).lodge.x = clamp((*g).lodge.x + by, 0.0, 1.0); } }
  else if (k == 5u) { (*g).lodge.y = clamp((*g).lodge.y + by, 0.0, 1.0); }
  else { (*g).life = clamp((*g).life * exp((roll() - 0.5) * 0.6), 80.0, 3000.0); }
}
fn mutate(g: ptr<function, Species>) {
  // Very rarely all of the DNA stays in one daughter. She is a giant, with a spare copy of every gene that can become something
  // new. That happened twice among the ancestors of all animals with a backbone, and wheat has six copies.
  if ((*g).want[0].z > 0.0 && roll() < 0.004) {
    (*g).size = min((*g).size * 1.7, 1150.0);
    for (var n = 0u; n < 7u; n++) { (*g).kinds[n] = min((*g).kinds[n] * 1.6, vec4f(1.0)); }
    for (var n = 0u; n < 3u; n++) { let v = u32(roll() * 28.0) % 28u; (*g).kinds[v / 4u][v % 4u] = max((*g).kinds[v / 4u][v % 4u], 0.3 + 0.3 * roll()); }
    settle(g); return;
  }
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
    // Now and then the taste turns round at once. Who eats a bit of both is good at neither, so few would ever get across.
    if (roll() < 0.25) { (*g).taste = 1.0 - (*g).taste; }
    (*g).taste = clamp((*g).taste + (roll() - 0.5) * 0.5, 0.0, 1.0);
  } else if (what < 0.86) {
    // A copied gene that drifted apart makes something new.
    invent(g, k);
  } else if (what < 0.91) {
    // Losing a gene is the easiest mistake of all. A small part goes at once, and a large one now and then.
    let lost = roll();
    if (lost < 0.25) { (*g).skin_light = 0.0; }
    else if (lost < 0.35) { (*g).skin_vent = 0.0; }
    else if (had < 0.02 || lost < 0.5) { (*g).want[k / 4u][k % 4u] = 0.0; }
  } else if (what < 0.955 && (*g).want[2].y > 0.02 && (*g).want[3].x > 0.0 && roll() < 0.3) {
    // Who has got chloroplasts can lose the whole mouth at once. Halfway there it would be good at neither, so few would ever
    // get across. The ancestors of all algae and plants went this way, and some algae still swallow bacteria today.
    lose_mouth(g);
  } else if (what < 0.955) {
    // Many that found something better have lost the way to live from light, as parasites and fungi did.
    if ((*g).skin_light > 0.0) { (*g).skin_light = select(min((*g).skin_light * exp((roll() - 0.5) * 0.5), 0.5), 0.0, roll() < 0.35); }
    else if (roll() < 0.1) { (*g).skin_light = 0.06; }
  } else {
    if ((*g).skin_vent > 0.0) { (*g).skin_vent = select(min((*g).skin_vent * exp((roll() - 0.5) * 0.5), 1.0), 0.0, roll() < 0.35); }
    else if (roll() < 0.1) { (*g).skin_vent = 0.1; }
  }
  // The colour drifts. In plants it is that of the chloroplasts, and now and then it changes more.
  (*g).hue = fract((*g).hue + (roll() - 0.5) * select(0.02, 0.12, (*g).want[2].y > 0.01 && roll() < 0.3) + 1.0);
  settle(g);
}
fn lose_mouth(g: ptr<function, Species>) {
  // The chloroplasts take the room of what it ate with, up to what plants have.
  let room = (*g).want[3].x + max((*g).want[2].z - 0.012, 0.0);
  (*g).want[2].y = max((*g).want[2].y, min((*g).want[2].y + room, 0.18)); (*g).want[3].x = 0.0; (*g).want[2].z = min((*g).want[2].z, 0.012);
  // Who no longer swallows can afford a stiff skin. The gene for cellulose came with the guest, see `move_in`.
  // It is as thick as in other plants, and the cell keeps its size, since most of the first plants get eaten.
  (*g).want[0].y = max((*g).want[0].y, 0.11); (*g).walls.x = max((*g).walls.x, 0.6);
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
  // The way of life follows from the parts: eaters need food vacuoles and lysosomes, and twice as much of them as of what makes food.
  // More lysosomes than the food vacuoles can use make nobody an eater.
  let mouth = (*g).want[3].x + min((*g).want[2].z, 2.5 * (*g).want[3].x);
  let skin = min((*g).want[0].x, 0.4);
  // Whoever has the enzymes for the food of the vents lives mostly from that, even with a mouth, so it is no hunter yet.
  let makes = max((*g).want[2].y + (*g).skin_light * skin, 0.15 * min((*g).skin_vent + dot((*g).bond.yzw, vec3f(1.0)), 1.0));
  if ((*g).want[3].x > 0.015 && (*g).want[2].z > 0.015 && mouth > 2.0 * makes) { (*g).kind = select(1u, 2u, (*g).taste > 0.5); }
  else { (*g).kind = select(3u, 0u, (*g).want[2].y > 0.01); }
}
// How different two sets of genes are. The same sum as `distance` in species.rs.
fn far(a: ptr<function, Species>, t: u32) -> f32 {
  var d = select(0.15, 0.0, (*a).kind == species[t].kind);
  for (var n = 0u; n < 6u; n++) { d += dot(abs((*a).want[n] - species[t].want[n]), vec4f(1.0)); }
  d += 0.5 * abs(log(max((*a).size, 1.0) / max(species[t].size, 1.0)));
  for (var n = 0u; n < 3u; n++) { d += 0.04 * abs((*a).switches[n].w - species[t].switches[n].w); }
  d += 0.25 * abs((*a).warm - species[t].warm) + 0.06 * (abs((*a).helper - species[t].helper) + abs((*a).repair - species[t].repair));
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
  if (far(g, entry_of(mother)) < SPLIT) { return mother; }
  var best = mother;
  var least = SPLIT;
  // The species that came from the same mother hang together. So many come from one only when something is wrong.
  var next = atomicLoad(&stats[row_of(mother) + FIRST_CHILD]);
  for (var n = 0u; n < 1024u && next != 0u; n++) {
    let kind = next - 1u;
    let at = entry_of(kind);
    if (species[at].size > 0.0 && species[at].home == f32(mother)) {
      let d = far(g, at);
      if (d < least) { least = d; best = kind; }
    }
    next = atomicLoad(&stats[row_of(kind) + NEXT_CHILD]);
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
  // Tubes pull the guests to both sides. Without them chance decides, and one daughter may get few chloroplasts or mitochondria.
  let fair = min(20.0 * f32(c.org[MICROTUBULES]) / f32(max(body(&c), 1)), 1.0);
  // Bacteria without a wall and without threads just wobble apart, so their halves are seldom alike.
  let loose = f32(c.org[NUCLEUS] == 0) * (1.0 - min(30.0 * f32(c.org[WALL] + c.org[FILAMENTS]) / f32(max(body(&c), 1)), 1.0));
  let uneven = (rnd(pcg(c.seed + 99u)) - 0.5) * 0.4 * loose;
  for (var k = 0u; k < PARTS; k++) {
    var part = 0.5 + uneven;
    if (k == CHLOROPLASTS || k == MITOCHONDRIA) { part += (rnd(pcg(c.seed + k)) - 0.5) * 0.7 * (1.0 - fair); }
    d.org[k] = clamp(i32(f32(c.org[k]) * part), 0, c.org[k]); c.org[k] -= d.org[k];
  }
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
  // One daughter keeps most of what is broken, and the other starts fresh. Real bacteria and yeast grow old that way.
  d.waste = c.waste / 4; c.waste -= d.waste;
  d.gut_c = c.gut_c / 2; c.gut_c -= d.gut_c;
  d.gut_n = c.gut_n / 2; c.gut_n -= d.gut_n;
  d.gut_p = c.gut_p / 2; c.gut_p -= d.gut_p;
  d.o2 = c.o2 / 2; c.o2 -= d.o2;
  d.co2 = c.co2 / 2; c.co2 -= d.co2;
  d.shell = c.shell / 2; c.shell -= d.shell; d.iron = c.iron / 2; c.iron -= d.iron;
  if (c.anchor_y >= 0.0) { d.anchor_x = 0.0; d.anchor_y = 0.0; }
  d.na = c.na / 2; c.na -= d.na;
  d.k = c.k / 2; c.k -= d.k;
  c.volume *= 0.5; d.volume = c.volume; c.peroxide *= 0.5; d.peroxide = c.peroxide; c.flash = 0.0; d.flash = 0.0;
  // A second nucleus that is only for children stays clean while the first one does the daily work, as in ciliates.
  let heir = 1.0 - 0.8 * species[TABLE + id.x].kinds[1].z;
  c.harm *= heir;
  d.harm = 0.3 * c.harm; c.harm *= 0.7; c.venom *= 0.7; d.venom = c.venom; c.spark = 0.0; d.spark = 0.0;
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
  if (species[TABLE + id.x].kind == 3u) { c.habit = 0.0; d.habit = 0.0; }
  d.glass = c.glass / 2; c.glass -= d.glass;
  d.tank = c.tank / 2; c.tank -= d.tank;
  // Clumps that no longer dissolve stay with the mother, so that her daughter starts clean. Yeast does the same.
  d.stuck = 0.2 * c.stuck;
  // Whoever divides inside another cell stays there with both daughters. Nothing out there touches the new one.
  if (c.host != 0u) { push[slot * 3u] = vec4f(0.0); push[slot * 3u + 1u] = vec4f(0.0); push[slot * 3u + 2u] = vec4f(0.0); }
  // One daughter keeps the genes as they were, the other may carry a mistake.
  var g = species[TABLE + id.x];
  var other_brain = id.x;
  // In hard times it takes over a stretch of the DNA of another cell of its kind, so good ideas can meet.
  // What the mother went through shows in her daughters, too: they are made a bit more for the warmth that she lived in, as in
  // corals and algae. So the ice, the vents and the tropics soon have races of their own.
  g.warm = clamp(g.warm + 0.2 * clamp(look(spot(mid), HEAT) / 1000.0 - g.warm, -1.0, 1.0), 0.1, 2.8);
  let hard = clamp(d.harm + 2.0 * abs(d.stress) + 0.3 * abs(d.virus), 0.0, 1.0);
  if (g.bond.x > 0.0 && roll() < g.bond.x * (0.1 + 0.6 * hard) * (1.0 + 3.0 * moonlit())) {
    let mate = neighbour(id.x, mid);
    if (mate != id.x && cells[mate].species == c.species) { cross_over(&g, TABLE + mate); other_brain = mate; atomicAdd(&stats[S_MATED], 1u); }
  }
  // Where there is no air to breathe, mitochondria turned into hydrogenosomes again and again, in ciliates alone several
  // times. With them, eaters reach the bacteria that hide in the dead zones.
  if (g.want[2].x > 0.0 && g.guest.x + g.guest.z < 0.05 && f32(d.o2) / max(d.volume, 1.0) < 0.05 && roll() < 0.03 * P.mutation) { g.guest.x = 0.3 + 0.4 * roll(); }
  // The same the other way round: whose mother had her mouth full may never build the machines for light or sulfide in its skin.
  // Both in one small body hinder each other, so the first eaters among bacteria hardly get anywhere while they keep them.
  if (g.want[3].x > 0.0 && g.want[2].y == 0.0 && g.skin_light + g.skin_vent > 0.0 && f32(d.gut_c) > 0.03 * f32(max(body(&d), 1)) && roll() < 0.3 * P.mutation) { g.skin_light = 0.0; g.skin_vent = 0.0; settle(&g); }
  // In good light, a child with green guests that already feed it may never build its mouth. All algae and plants came from eaters
  // that stopped eating. Only few of them make it, since they also have to do without the prey.
  if (g.want[2].y > 0.02 && g.want[3].x > 0.0 && d.org[CHLOROPLASTS] > 1 && d.light > 0.25 && roll() < 0.3 * P.mutation) { lose_mouth(&g); settle(&g); }
  // Jumping genes copy themselves, unless the cell keeps its DNA in good order. Each jump can break something.
  if (g.ill.w > 0.0) { g.ill.w = clamp(g.ill.w + 0.02 * roll() - 0.025 * g.repair * roll(), 0.0, 1.0); }
  // Broken DNA is copied wrongly, so cells that divide before they have mended it make more mistakes.
  // Without a nucleus DNA is copied less carefully.
  if (roll() < P.mutation * select(1.25, 0.9, g.want[0].z > 0.0) * (1.0 + 3.0 * d.harm + 2.0 * min(abs(d.stress), 1.0)) * (1.0 + 1.5 * g.kinds[5].z - 0.7 * g.kinds[5].y) * (1.0 + g.ill.w)) { mutate(&g); mutate(&g); }
  // Without a centrosome, chromosomes now and then end up on the wrong side. Most such daughters are misfits, and a few win.
  if (g.want[0].z > 0.0 && g.want[4].y > 0.0 && d.org[CENTROSOME] == 0 && roll() < 0.02 * P.mutation) { for (var n = 0; n < 5; n++) { mutate(&g); } }
  // Where many have just died, loose DNA lies around.
  if (g.want[0].z == 0.0 && roll() < P.mutation * (1.0 - 0.8 * g.ill.y) * (0.8 + 0.8 * min(look(spot(mid), DEBRIS_N) / 30.0, 1.0))) { let who = neighbour(id.x, mid); if (who != id.x) { pick_up(&g, who); } }
  // A small ring of DNA sometimes stays behind in one half, so a gene that nobody needs is lost again. Who brews venom can't
  // lose the antidote and live.
  if (g.want[0].z == 0.0 && g.arms.z > 0.0 && g.arms.y < 0.05 && c.venom < 0.05 && roll() < 0.12) { g.arms.z = 0.0; }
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
  atomicAdd(&stats[fate_of(c.species, BORN)], 1u);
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
  let old = c.age > species[TABLE + id.x].life * P.more.w;
  if (c.virus >= 1.0) {
    // Its viruses are out. Copies are never perfect, so they slowly come to fit other skins.
    dice = pcg(c.seed ^ (P.tick * 961748941u));
    // A host in poor water has little to build them from.
    let n = clamp(b * 0.3, 15.0, 250.0) * clamp(0.35 + 8.0 * f32(c.nucleo + c.amino) / b, 0.35, 1.3) * select(1.0, 2.0 * (1.0 - 0.9 * min(2.0 * species[TABLE + id.x].ill.w, 1.0)), family(c.strain) == GIANT);
    // Some jumping genes are small viruses that live off giant ones. When a giant moves in, they wake up and use its workshop,
    // so hardly any giants come out. The host still dies, but its relatives are saved.
    let strain = clamp(c.strain + (roll() + roll() - 1.0) * 0.07, 0.0, 1.0);
    atomicAdd(&water[at + VIRUS], i32(n) | (i32(n * strain) << 16u));
  }
  let killer = select(0u, eater_of(id.x), is_torn(id.x) && tears(max(eater_of(id.x), 1u) - 1u));
  atomicAdd(&stats[select(select(S_STARVED, S_OLD, old), S_EATEN, killer != 0u)], 1u);
  // The likeliest cause, from the state it was in.
  var cause = CROWDED;
  if (c.health < -0.5) { cause = REMOVED; }
  else if (c.virus >= 1.0 || (c.virus > 0.05 && c.atp > 0.0 && killer == 0u && !old)) { cause = LYSED; }
  else if (killer != 0u) { cause = EATEN; }
  else if (old) { cause = OLD_AGE; }
  else if (c.venom > 0.2 || holes_of(id.x) > 0.3) { cause = VENOMOUS; }
  else if (c.atp <= 0.0) { cause = STARVED; }
  else if (look(at, SULFIDE) > 260 && c.org[MITOCHONDRIA] > 0 && species[TABLE + id.x].skin_vent < 0.5) { cause = POISONED; }
  else if (sourness(at) > 1.0 || stale > 0.9) { cause = ACID; }
  else if ((c.volume / b > 1.45 || c.volume / b < 0.72) && c.rest == 0.0) { cause = BURST; }
  else if (c.peroxide / b > 0.03 || nit > 500.0 || (species[TABLE + id.x].guest.w > 0.3 && oxy > 0.25)) { cause = POISONED; }
  else if (burns(c.pos, f32(c.org[WALL]) / b, c.rest + 4.0 * f32(c.shell) / b + species[TABLE + id.x].coat.z) > 0.3) { cause = SUNBURN; }
  else if (c.stress > 0.1 || c.stress < -0.15 || P.slide.z * exp(-dot(from_slide(c.pos), from_slide(c.pos))) > 2.0) { cause = WEATHER; }
  else if (c.harm > 1.0) { cause = BROKEN; }
  var ends = array<u32, 16>(1u, 2u, 3u, 5u, 6u, 7u, 7u, 6u, 6u, 6u, 5u, 5u, 7u, 7u, 7u, 4u);
  if (cause != REMOVED) { tally(id.x, ends[cause]); }
  if (killer != 0u) {
    let by = cells[killer - 1u].species;
    atomicAdd(&stats[fate_of(by, FED)], 1u);
    log_it(cause, id.x, c.seed, c.species, killer - 1u, cells[killer - 1u].seed, by, c.pos);
  } else { log_it(cause, id.x, c.seed, c.species, 0xffffffffu, 0u, 0u, c.pos); }
  release_slot(id.x);
}

// ---- counting everything ----
// ---- what the player does, see god.rs ----
// The tray lies where the links of the first cells were: what to do and to whom, a place, genes, then links.
const HEAL = 1u; const BREED = 2u; const REMOVE = 3u; const EDIT = 4u; const COPY = 5u; const REWIRE = 8u; const EVOLVE = 9u; const SHOCK = 10u; const SLEEP = 11u;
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
  var near = 1.0;
  if (slot == 0xffffffffu) {
    var d = cells[i].pos - bitcast<vec2f>(founder_links[2]);
    d.x -= P.world.x * round(d.x / P.world.x);
    near = 1.0 - length(d) / max(bitcast<f32>(founder_links[3].x), 0.001);
    if (near < 0.0) { return; }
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
    // It learns to know the virus that made it ill, like after a vaccination.
    if (c.virus != 0.0) { species[TABLE + i].ill.z = max(c.strain, 0.001); species[TABLE + i].ill.y = max(species[TABLE + i].ill.y, 0.2); }
    cells[i].virus = 0.0;
    cells[i].rest = 0.0;
    cells[i].age = min(c.age, 0.3 * species[TABLE + i].life);
  } else if (what == BREED) {
    if (c.divide <= 0.0 && b >= 40) { cells[i].divide = 0.001; cells[i].rest = 0.0; }
  } else if (what == EVOLVE) {
    dice = pcg(c.seed ^ (P.tick * 961748941u));
    var g = species[TABLE + i];
    for (var n = 0u; n < 4u; n++) { mutate(&g); }
    species[TABLE + i] = g;
    cells[i].harm = min(c.harm + 0.35, 0.95);
  } else if (what == SHOCK) {
    // Water carries the current away quickly, so only those close to the strike die.
    cells[i].health = c.health - 1.7 * near;
    cells[i].spark = 1.0; cells[i].flash = 1.0;
    cells[i].atp = c.atp * (1.0 - 0.6 * near);
    cells[i].harm = min(c.harm + 0.5 * near, 2.0);
  } else if (what == SLEEP) {
    if (c.divide <= 0.0) { cells[i].rest = 1.0; }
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
  let at = start_of(id.x);
  for (var k = 0u; k < WAYS; k++) {
    let n = bitcast<i32>(founder_links[4u + k / 2u][k % 2u]);
    if (k == VIRUS) {
      // Two numbers in one: how many, and the sum of the marks that they fit.
      let many = min(whole(f32(n & 0xffff) * much), 20000);
      if (n > 0 && wet(at + k) < 0x10000 * 20000) { atomicAdd(&water[at + k], many | (i32(f32(many) * f32(n >> 16u) / 1000.0) << 16u)); }
      continue;
    }
    let had = max(wet(at + k), 0);
    var more = f32(n) * much;
    if (founder_links[0].y == 1u) { more = select(f32(n - had) * 0.35 * much, 0.0, n < 0); }
    atomicStore(&water[at + k], max(had + i32(floor(more + roll())), 0));
  }
}
// Takes all atoms of a new cell out of the water, a little from each of many places. If there isn't enough, everything goes back.
var<private> tries: u32;             // how many places all of them have asked so far, so that the card never takes too long
fn pay_for(c: ptr<function, Cell>) -> bool {
  var need = array<i32, 7>(carbon(c), nitrogen(c), phosphorus(c), (*c).o2, (*c).co2, (*c).na, (*c).k);
  let whole_ = need;
  var at = 0u;
  for (var t = 0u; t < 4000u && tries < 60000u; t++) {
    tries += 1u;
    let place = u32(roll() * f32(patches())) % patches();
    if (closed(ground[place])) { continue; }
    at = start_of(place);
    // The oxygen of carbon dioxide is left over, and so is that of nitrate.
    let gas = take(at, CO2, min(need[0], (wet(at + CO2) + 1) / 2)); need[0] -= gas; give(at, OXYGEN, gas);
    let ammo = take(at, NITROGEN, min(need[1], (wet(at + NITROGEN) + 1) / 2)); need[1] -= ammo;
    let salts = take(at, NITRATE, min(need[1], (wet(at + NITRATE) + 1) / 2)); need[1] -= salts; give(at, OXYGEN, salts);
    need[2] -= take(at, PHOSPHATE, min(need[2], (wet(at + PHOSPHATE) + 1) / 2));
    need[3] -= take(at, OXYGEN, min(need[3], (wet(at + OXYGEN) + 1) / 2));
    need[4] -= take(at, CO2, min(need[4], (wet(at + CO2) + 1) / 2));
    need[5] -= take(at, SALT, min(need[5], (wet(at + SALT) + 1) / 2));
    need[6] -= take(at, POTASSIUM, min(need[6], (wet(at + POTASSIUM) + 1) / 2));
    if (need[0] + need[1] + need[2] + need[3] + need[4] + need[5] + need[6] <= 0) { return true; }
  }
  give(at, SUGAR, whole_[0] - need[0]); give(at, NITROGEN, whole_[1] - need[1]); give(at, PHOSPHATE, whole_[2] - need[2]);
  give(at, OXYGEN, whole_[3] - need[3]); give(at, CO2, whole_[4] - need[4]); give(at, SALT, whole_[5] - need[5]); give(at, POTASSIUM, whole_[6] - need[6]);
  return false;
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
      // Spores that come down on rock drift on until they find water.
      let wide = radius * select(1.0, 1.0 + 0.5 * f32(t), !copy && source == 1u);
      p = at + vec2f(cos(a), sin(a)) * wide * sqrt(roll());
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
      // Spores are made of what is in the water, so nothing comes from nowhere.
      if (source == 1u && !pay_for(&c)) { atomicStore(&free[u32(atomicAdd(&free[0], 1)) + 1u], i32(slot)); return; }
    }
    c.pos = p; c.prev = p;
    c.alive = 1u; c.health = 1.0; c.divide = 0.0; c.rest = 0.0; c.age = 0.0; c.meals = 0.0;
    c.angle = roll() * 6.2831853;
    c.host = 0u; c.host_seed = 0u; c.lodgers = 0.0; c.burnt = 0.0;
    c.generation = 1u; c.parent = model.seed;
    c.seed = pcg(dice + n);
    // Of many spores only those wake up that fit the warmth of the water they fell into.
    var own = genes;
    if (!copy && source == 1u) { own.warm = clamp(mix(own.warm, look(spot(p), HEAT) / 1000.0, 0.8), 0.1, 2.8); }
    species[TABLE + slot] = own;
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

// What hosts gave to their parasites arrives with the next step. Before a world is saved, it arrives right away.
@compute @workgroup_size(64)
fn hand_out(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= P.capacity) { return; }
  let gift = vec3i(atomicExchange(&meals[i * 8u], 0), atomicExchange(&meals[i * 8u + 1u], 0), atomicExchange(&meals[i * 8u + 2u], 0));
  if (cells[i].alive == 0u) {
    let at = spot(cells[i].pos);
    give(at, DEBRIS_C, gift.x); give(at, DEBRIS_N, gift.y); give(at, PHOSPHATE, gift.z);
  } else { cells[i].sugar += gift.x; cells[i].ammonium += gift.y; cells[i].phosphate += gift.z; }
}
// New empty slots were put under the stack, see `grow` in world.rs.
@compute @workgroup_size(1)
fn add_room() { atomicAdd(&free[0], i32(P.pick.x)); }
@compute @workgroup_size(256)
fn stats_clear(@builtin(global_invocation_id) id: vec3u) {
  // The rest lasts for the whole life of a world.
  if (id.x < 4u) { atomicStore(&stats[S_WEIGHT + id.x], 0u); }
  if (id.x < 16u) { atomicStore(&stats[id.x], select(0u, 0xffffffffu, id.x == 4u)); atomicStore(&stats[S_SEA + id.x], 0u); }
  if (id.x == 16u) { atomicStore(&stats[S_SILICA], 0u); atomicStore(&stats[S_LODGERS], 0u); atomicStore(&stats[S_SILICA + 2u], 0u); }
  let row = row_of(id.x);
  if (row + ROW <= arrayLength(&stats)) { atomicStore(&stats[row], 0u); atomicStore(&stats[row + 1u], 0u); }
}
// Adds to a count that everybody adds to. The card works on some cells or patches side by side, 32 of them on Nvidia cards.
// They add theirs up among themselves first, and one of them writes the sum down, so the rest needn't queue for it.
var<private> lane: u32;
fn sum_up(at: u32, n: u32) {
  let all = subgroupAdd(n);
  if (subgroupBroadcastFirst(lane) == lane) { atomicAdd(&stats[at], all); }
}
@compute @workgroup_size(64)
fn stats_cells(@builtin(global_invocation_id) id: vec3u, @builtin(subgroup_invocation_id) own_lane: u32) {
  lane = own_lane;
  if (id.x >= P.capacity) { return; }
  // What was swallowed in this step and hasn't arrived yet. Between whole steps these are only gifts to parasites.
  let way = vec3i(atomicLoad(&meals[id.x * 8u]), atomicLoad(&meals[id.x * 8u + 1u]), atomicLoad(&meals[id.x * 8u + 2u]));
  if (any(way != vec3i(0))) { sum_up(1, u32(way.x)); sum_up(2, u32(way.y)); sum_up(8, u32(way.z)); }
  var c = cells[id.x];
  if (c.alive == 0u) { return; }
  sum_up(0, 1u);
  sum_up(1, u32(carbon(&c)));
  sum_up(2, u32(nitrogen(&c) + c.tank));
  sum_up(1, u32(c.co2 + c.shell));
  sum_up(3, u32(c.o2 + c.co2 + c.shell + c.tank));
  sum_up(8, u32(phosphorus(&c)));
  sum_up(9, u32(c.na));
  sum_up(10, u32(c.k));
  sum_up(15, u32(c.iron));
  sum_up(S_SILICA, u32(c.glass)); sum_up(S_LODGERS, u32(c.host != 0u));
  atomicAdd(&stats[row_of(c.species)], 1u);
  let kind = species[TABLE + id.x].kind; let weight = u32(max(body(&c), 0));
  for (var k = 0u; k < 4u; k++) { sum_up(S_KINDS + k, u32(kind == k)); sum_up(S_WEIGHT + k, select(0u, weight, kind == k)); }
  if (c.rest > 0.0) { sum_up(7, 1u); atomicAdd(&stats[row_of(c.species) + 1u], 1u); }
  // The cell nearest to where the player clicked.
  let d = distance(c.pos, P.pick) - c.radius;
  if (d < 6.0) { atomicMin(&stats[4], (u32((d + 2.0) * 500.0) << 20u) | id.x); }
}
@compute @workgroup_size(256)
fn stats_water(@builtin(global_invocation_id) id: vec3u, @builtin(subgroup_invocation_id) own_lane: u32) {
  lane = own_lane;
  if (id.x >= patches()) { return; }
  let a = start_of(id.x);
  sum_up(1, u32(wet(a + CO2) + wet(a + SUGAR) + wet(a + DEBRIS_C) + wet(a + BROTH) + wet(a + FIBER) + wet(a + METHANE) + wet(a + CHALK)));
  sum_up(2, u32(wet(a + NITROGEN) + wet(a + DEBRIS_N) + wet(a + NITRATE)));
  sum_up(3, u32(wet(a + OXYGEN) + wet(a + CO2) + wet(a + NITRATE) + wet(a + CHALK)));
  sum_up(5, u32(wet(a + OXYGEN)));
  sum_up(8, u32(wet(a + PHOSPHATE)));
  sum_up(9, u32(wet(a + SALT)));
  sum_up(10, u32(wet(a + POTASSIUM)));
  sum_up(6, u32(wet(a + NITROGEN)));
  sum_up(15, u32(wet(a + IRON) + wet(a + RUST)));
  sum_up(S_SILICA, u32(wet(a + SILICA))); sum_up(S_SILICA + 2u, u32(wet(a + SILICA)));
  // What the sea is like, in the order of `Sea` in world.rs.
  if (!closed(ground[id.x])) {
    var all = array<u32, 8>(CO2, NITRATE, METHANE, RUST, CHALK, SULFIDE, IRON, BROTH);
    for (var k = 0u; k < 8u; k++) { sum_up(S_SEA + k, u32(max(wet(a + all[k]), 0))); }
    sum_up(S_SEA + 8u, u32(max(wet(a + HEAT), 0)) / 10u);
    sum_up(S_SEA + 9u, 1u);
    sum_up(S_SEA + 10u, u32(sourness(a) > 0.0));
    sum_up(S_SEA + 11u, u32(look(a, OXYGEN) < 60.0));
    if (id.x < P.water_w) { sum_up(S_SEA + 12u, u32(max(wet(a + HEAT), 0)) / 10u); sum_up(S_SEA + 13u, 1u); }
  }
  if (id.x == 0u) {
    let co2 = u32(wet(air() + CO2)); let o2 = u32(wet(air() + OXYGEN)); let n2 = u32(wet(air() + NITROGEN));
    let gas = u32(wet(air() + AIR_METHANE));
    atomicStore(&stats[S_SEA + 14u], n2); atomicStore(&stats[S_SEA + 15u], gas);
    atomicAdd(&stats[1], co2 + gas); atomicAdd(&stats[2], n2); atomicAdd(&stats[3], co2 + o2);
    atomicStore(&stats[S_AIR], co2); atomicStore(&stats[S_AIR + 1u], o2);
  }
}
