@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var<storage, read_write> cells: array<Cell>;
@group(0) @binding(2) var<storage, read_write> push: array<vec4f>;      // contact push xy, touch, eater slot + 1
@group(0) @binding(3) var<storage, read_write> counts: array<atomic<u32>>;
@group(0) @binding(4) var<storage, read_write> starts: array<u32>;
@group(0) @binding(5) var<storage, read_write> sorted: array<vec4f>;    // xy, slot|species|radius bits, power|defence bits
@group(0) @binding(6) var<storage, read_write> signals: array<f32>;     // 32 per cell
@group(0) @binding(7) var<storage, read_write> links: array<vec2u>;     // 128 per cell: from|to|strength, learned
@group(0) @binding(8) var<storage, read_write> water: array<atomic<i32>>;
@group(0) @binding(9) var<storage, read_write> meals: array<atomic<i32>>; // carbon and nitrogen swallowed, per slot
@group(0) @binding(10) var<storage, read_write> free: array<atomic<i32>>; // [0] how many, then empty slots
@group(0) @binding(11) var<storage, read_write> stats: array<atomic<u32>>;
@group(0) @binding(12) var<storage, read_write> species: array<Species>;
@group(0) @binding(13) var<storage, read_write> founder_links: array<vec2u>;

const SIGNALS = 32u;
const LINKS = 128u;
const GRID = 3.2;
const ANIMAL_SMELL = 0.25;
const PREY_SMELL = 70.0;        // how much prey must be near before a hungry animal goes hunting
const DT = 0.0333333;
const S_BORN = 80u; const S_STARVED = 81u; const S_EATEN = 82u; const S_OLD = 83u;

var<private> dice: u32;
fn roll() -> f32 { dice = pcg(dice); return f32(dice >> 8u) / 16777216.0; }
// Turns a rate into whole atoms, right on average.
fn whole(x: f32) -> i32 { return i32(floor(max(x, 0.0) + roll())); }

fn body(c: ptr<function, Cell>) -> i32 {
  var b = 0;
  for (var k = 0u; k < 12u; k++) { b += (*c).org[k]; }
  return b;
}
fn radius_of(b: i32) -> f32 { return clamp(0.045 * sqrt(f32(max(b, 1))), 0.25, 1.59); }

fn patches() -> u32 { return P.water_w * P.water_h; }
fn patch_of(p: vec2f) -> u32 {
  let f = clamp(p / P.world, vec2f(0.0), vec2f(0.99999)) * vec2f(f32(P.water_w), f32(P.water_h));
  return u32(f.y) * P.water_w + u32(f.x);
}
fn spot(p: vec2f) -> u32 { return (P.water_side * patches() + patch_of(p)) * 8u; }
fn look(at: u32, what: u32) -> f32 { return f32(max(atomicLoad(&water[at + what]), 0)); }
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
  dice = pcg(i * 7919u + 17u + P.pad.x);
  // Founders: mostly plants, some grazers, a few hunters.
  let want_kind = select(select(2u, 1u, roll() < 0.8), 0u, roll() < 0.78);
  var s = u32(roll() * f32(P.species)) % P.species;
  if (P.founders > 1u) {
    for (var t = 0u; t < P.species; t++) { if (species[s].kind == want_kind) { break; } s = (s + 1u) % P.species; }
  } else { s = 0u; }
  let sp = species[s];
  var c: Cell;
  c.pos = vec2f(roll(), roll() * select(0.85, 0.35, sp.kind == 0u)) * (P.world - 8.0) + 4.0;
  if (P.founders == 1u) { c.pos = P.world * vec2f(0.5, 0.12); }
  c.prev = c.pos;
  c.angle = roll() * 6.2831853;
  c.alive = 1u; c.species = s; c.seed = dice; c.health = 1.0; c.generation = 1u;
  let b = sp.size * (0.5 + 0.35 * roll());
  for (var k = 0u; k < 12u; k++) { c.org[k] = i32(b * sp.want[k / 4u][k % 4u]); }
  c.sugar = i32(b * 0.5); c.nitro = i32(b * 0.2); c.atp = b * 0.6;
  c.age = roll() * 60.0;
  c.radius = radius_of(body(&c));
  cells[i] = c;
  for (var n = 0u; n < LINKS; n++) { links[i * LINKS + n] = founder_links[s * LINKS + n]; }
}
@compute @workgroup_size(256)
fn init_water(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= patches()) { return; }
  let a = (P.water_side * patches() + id.x) * 8u;
  dice = pcg(id.x + 99u);
  atomicStore(&water[a + CO2], i32(420.0 + 60.0 * roll()));
  atomicStore(&water[a + OXYGEN], i32(380.0 + 40.0 * roll()));
  atomicStore(&water[a + NITROGEN], i32(85.0 + 20.0 * roll()));
  atomicStore(&water[a + SUGAR], i32(30.0 * roll()));
}

// ---- 1. sort living cells into a grid ----
fn grid_xy(p: vec2f) -> vec2u {
  return vec2u(clamp(p / GRID, vec2f(0.0), vec2f(f32(P.grid_w) - 1.0, f32(P.grid_h) - 1.0)));
}
fn grid_of(p: vec2f) -> u32 { let c = grid_xy(p); return c.y * P.grid_w + c.x; }
fn squares() -> u32 { return P.grid_w * P.grid_h; }
fn l1_base() -> u32 { return squares() + 1u; }
fn l1_len() -> u32 { return (squares() + 255u) / 256u; }
fn l2_base() -> u32 { return l1_base() + l1_len(); }
fn l2_len() -> u32 { return (l1_len() + 255u) / 256u; }

@compute @workgroup_size(256)
fn grid_count(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  if (cells[id.x].alive == 0u) { return; }
  atomicAdd(&counts[grid_of(cells[id.x].pos)], 1u);
}
@compute @workgroup_size(64)
fn sum1(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= l1_len()) { return; }
  var t = 0u;
  let e = min((id.x + 1u) * 256u, squares());
  for (var i = id.x * 256u; i < e; i++) { t += atomicLoad(&counts[i]); }
  starts[l1_base() + id.x] = t;
}
@compute @workgroup_size(64)
fn sum2(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= l2_len()) { return; }
  var t = 0u;
  let e = min((id.x + 1u) * 256u, l1_len());
  for (var i = id.x * 256u; i < e; i++) { t += starts[l1_base() + i]; }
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
  for (var i = id.x * 256u; i < e; i++) { let v = starts[l1_base() + i]; starts[l1_base() + i] = t; t += v; }
}
@compute @workgroup_size(64)
fn scan0(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= l1_len()) { return; }
  var t = starts[l1_base() + id.x];
  let e = min((id.x + 1u) * 256u, squares());
  for (var i = id.x * 256u; i < e; i++) { starts[i] = t; t += atomicLoad(&counts[i]); }
}
@compute @workgroup_size(256)
fn scatter(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  var c = cells[id.x];
  if (c.alive == 0u) { return; }
  let g = grid_of(c.pos);
  // Counting back down leaves every counter at zero for the next step.
  let at = starts[g] + atomicSub(&counts[g], 1u) - 1u;
  let b = f32(max(body(&c), 1));
  // Swallowing needs lysosomes and a cytoskeleton; membrane and cytoskeleton resist it.
  var power = 4.0 * f32(c.org[LYSOSOMES] + c.org[CYTOSKELETON]) / b;
  if (c.mouth < 0.0 || c.divide > 0.0 || f32(c.gut_c) > b * 0.3 || f32(c.sugar + c.fat) > b * 0.8) { power = 0.0; }
  // A resting cell sits in a tough shell and does not eat others.
  if (c.rest > 0.0) { power = 0.0; }
  let defence = 1.5 * c.rest + (2.6 * f32(c.org[MEMBRANE]) + 1.2 * f32(c.org[CYTOSKELETON])) / b;
  let key = id.x | (c.species << 18u) | (u32(clamp(c.radius * 100.0, 0.0, 255.0)) << 24u);
  sorted[at] = vec4f(c.pos, bitcast<f32>(key), bitcast<f32>(pack2x16float(vec2f(power, defence))));
}

// ---- 2. contacts, and who swallows whom ----
@compute @workgroup_size(256)
fn contacts(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity || id.x >= starts[squares()]) { return; }
  let me = sorted[id.x];
  let key = bitcast<u32>(me.z);
  let r = f32(key >> 24u) / 100.0;
  let mine = unpack2x16float(bitcast<u32>(me.w));
  let c = grid_xy(me.xy);
  let x0 = max(c.x, 1u) - 1u;
  let x1 = min(c.x + 1u, P.grid_w - 1u);
  let y0 = max(c.y, 1u) - 1u;
  let y1 = min(c.y + 1u, P.grid_h - 1u);
  var f = vec2f(0.0);
  var touch = 0.0;
  var eater = 0u;
  var strongest = 0.0;
  for (var y = y0; y <= y1; y++) {
    let e = starts[y * P.grid_w + x1 + 1u];
    for (var i = starts[y * P.grid_w + x0]; i < e; i++) {
      if (i == id.x) { continue; }
      let o = sorted[i];
      let ok = bitcast<u32>(o.z);
      let or = f32(ok >> 24u) / 100.0;
      let d = me.xy - o.xy;
      let l2 = dot(d, d);
      let reach = r + or;
      if (l2 >= reach * reach) { continue; }
      let l = sqrt(max(l2, 1e-8));
      let theirs = unpack2x16float(bitcast<u32>(o.w));
      let kin = ((ok >> 18u) & 63u) == ((key >> 18u) & 63u);
      let they_eat = !kin && or > r * 1.2 && theirs.x > mine.y;
      let i_eat = !kin && r > or * 1.2 && mine.x > theirs.y;
      touch += reach - l;
      if (they_eat && l < or) {
        if (theirs.x * or > strongest) { strongest = theirs.x * or; eater = (ok & 0x3ffffu) + 1u; }
      }
      if (they_eat || i_eat) { continue; }
      // Two cells in the very same place are pushed apart by their slot numbers.
      let away = select(d / l, vec2f(select(-1.0, 1.0, (key & 0x3ffffu) > (ok & 0x3ffffu)), 0.3), l2 < 1e-6);
      f += away * (reach - l) * 0.45;
    }
  }
  push[key & 0x3ffffu] = vec4f(clamp(f, vec2f(-0.6), vec2f(0.6)), touch, bitcast<f32>(eater));
}

// ---- 3. the water ----
// Every patch sends an eighth of what it holds to each side, in whole atoms.
// Both sides work out the same number, so matter only moves.
fn sent(from_patch: u32, base: u32, what: u32, side: u32) -> i32 {
  let v = max(atomicLoad(&water[(base + from_patch) * 8u + what]), 0);
  let h = pcg(from_patch * 8u + what + P.tick * 7919u);
  return (v >> 3u) + select(0, 1, (v & 7) > i32((h + side) & 7u));
}
@compute @workgroup_size(256)
fn flow(@builtin(global_invocation_id) id: vec3u) {
  let n = patches();
  if (id.x >= n) { return; }
  let w = P.water_w;
  let x = id.x % w;
  let y = id.x / w;
  let base = P.water_side * n;
  var v: array<i32, 8>;
  for (var k = 0u; k < 8u; k++) {
    var a = max(atomicLoad(&water[(base + id.x) * 8u + k]), 0);
    if (x > 0u) { a += sent(id.x - 1u, base, k, 1u) - sent(id.x, base, k, 0u); }
    if (x + 1u < w) { a += sent(id.x + 1u, base, k, 0u) - sent(id.x, base, k, 1u); }
    if (y > 0u) { a += sent(id.x - w, base, k, 3u) - sent(id.x, base, k, 2u); }
    if (y + 1u < P.water_h) { a += sent(id.x + w, base, k, 2u) - sent(id.x, base, k, 3u); }
    v[k] = a;
  }
  // Decay: dead matter dissolves, and part of it burns with oxygen.
  dice = pcg(id.x * 31u + P.tick * 104729u);
  let soft = min(whole(f32(v[4]) * 0.0025), v[4]);
  v[4] -= soft; v[3] += soft;
  let freed = min(whole(f32(v[5]) * 0.004), v[5]);
  v[5] -= freed; v[2] += freed;
  let burn = min(min(whole(f32(v[4]) * 0.0015), v[4]), v[1]);
  v[4] -= burn; v[1] -= burn; v[0] += burn;
  let burn2 = min(min(whole(f32(v[3]) * 0.0008), v[3]), v[1]);
  v[3] -= burn2; v[1] -= burn2; v[0] += burn2;
  // Scents fade. They are signals, not matter.
  v[6] -= min(whole(f32(v[6]) * 0.05), v[6]);
  v[7] -= min(whole(f32(v[7]) * 0.05), v[7]);
  let o = ((1u - P.water_side) * n + id.x) * 8u;
  for (var k = 0u; k < 8u; k++) { atomicStore(&water[o + k], v[k]); }
}

// ---- 4. chemical signals: how a cell decides ----
@compute @workgroup_size(64)
fn decide(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  var c = cells[id.x];
  if (c.alive == 0u) { return; }
  if (c.rest > 0.0) {
    cells[id.x].thrust = 0.0; cells[id.x].turn = 0.0; cells[id.x].mouth = -1.0;
    return;
  }
  dice = pcg(c.seed ^ (P.tick * 2654435769u));
  let b = f32(max(body(&c), 1));
  let base = id.x * SIGNALS;
  var s: array<f32, 32>;
  for (var n = 16u; n < SIGNALS; n++) { s[n] = signals[base + n]; }
  let fwd = vec2f(cos(c.angle), sin(c.angle));
  let side = vec2f(-fwd.y, fwd.x);
  let reach = c.radius + 2.5;
  let pl = c.pos + (fwd + side) * reach;
  let pr = c.pos + (fwd - side) * reach;
  let here = spot(c.pos); let l = spot(pl); let r = spot(pr);
  let eye = clamp(f32(c.org[EYESPOT]) / b * 100.0, 0.0, 1.0);
  let light = light_at(c.pos, P.world, P.time);
  let ll = light_at(pl, P.world, P.time) / light - 1.0;
  let lr = light_at(pr, P.world, P.time) / light - 1.0;
  let steep = P.world.y * 0.1;
  let food = look(here, SUGAR) + look(here, DEBRIS_C);
  let fl = look(l, SUGAR) + look(l, DEBRIS_C); let fr = look(r, SUGAR) + look(r, DEBRIS_C);
  let own = b * 0.05;
  let gh = look(here, SCENT_FOOD); let gl = look(l, SCENT_FOOD); let gr = look(r, SCENT_FOOD);
  let hh = look(here, SCENT_HUNTER); let hl = look(l, SCENT_HUNTER); let hr = look(r, SCENT_HUNTER);
  s[0] = 1.0;
  s[1] = light * 2.0 - 1.0;
  s[2] = clamp((ll - lr) * steep, -1.0, 1.0) * eye;
  s[3] = clamp((ll + lr) * steep * 0.5, -1.0, 1.0) * eye;
  s[4] = clamp((fl - fr) / (fl + fr + 12.0) * 3.0, -1.0, 1.0);
  s[5] = clamp((fl + fr - 2.0 * food) / (fl + fr + 24.0) * 2.0, -1.0, 1.0);
  s[6] = clamp((gl - gr) / (gl + gr + own + 60.0) * 3.0, -1.0, 1.0);
  s[7] = clamp((gl + gr - 2.0 * gh) / (gl + gr + own + 90.0) * 2.0, -1.0, 1.0);
  s[8] = clamp((hl - hr) / (hl + hr + 6.0) * 3.0, -1.0, 1.0);
  s[9] = clamp((hl + hr - 2.0 * hh) / (hl + hr + 12.0) * 2.0, -1.0, 1.0);
  s[10] = clamp(c.atp / b, 0.0, 1.0) * 2.0 - 1.0;
  s[11] = min(c.touched, 1.0);
  s[12] = clamp(f32(c.sugar) / b, 0.0, 1.0) * 2.0 - 1.0;
  s[13] = clamp(food / 60.0, 0.0, 1.0);
  s[14] = sin(P.time * 1.7 + f32(c.seed & 1023u) * 0.0061);
  s[15] = roll() * 2.0 - 1.0;
  var acc: array<f32, 32>;
  for (var n = 0u; n < LINKS; n++) {
    let q = links[id.x * LINKS + n];
    let learned = unpack2x16snorm(q.y);
    let src = q.x & 31u;
    let dst = (q.x >> 8u) & 31u;
    let v = s[src];
    acc[dst] += (unpack2x16snorm(q.x).y * 2.0 + learned.x * 0.3) * v;
    let trace = learned.y * 0.9 + 0.1 * v * s[dst];
    let change = clamp(learned.x * 0.999 + 0.002 * trace * clamp(c.atp / b - 0.4, -1.0, 1.0), -1.0, 1.0);
    links[id.x * LINKS + n].y = pack2x16snorm(vec2f(change, trace));
  }
  for (var n = 0u; n < 16u; n++) { signals[base + n] = s[n]; }
  for (var n = 16u; n < SIGNALS; n++) { signals[base + n] = mix(s[n], tanh(acc[n]), 0.5); }
  cells[id.x].thrust = clamp(signals[base + 28u], 0.0, 1.0);
  cells[id.x].turn = clamp(signals[base + 29u], -1.0, 1.0);
  cells[id.x].mouth = signals[base + 30u] + 0.3;
}

// ---- 5. swallowed cells: all their matter goes to the eater ----
fn carbon(c: ptr<function, Cell>) -> i32 { return body(c) * 3 + (*c).sugar + (*c).fat + (*c).gut_c; }
fn nitrogen(c: ptr<function, Cell>) -> i32 { return body(c) + (*c).nitro + (*c).gut_n; }
fn release_slot(i: u32) {
  cells[i].alive = 0u;
  cells[i].divide = 0.0;
  let at = atomicAdd(&free[0], 1);
  atomicStore(&free[1u + u32(at)], i32(i));
}
@compute @workgroup_size(64)
fn swallow(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  var c = cells[id.x];
  if (c.alive == 0u) { return; }
  let eater = bitcast<u32>(push[id.x].w);
  dice = pcg(c.seed ^ (P.tick * 83492791u));
  if (eater == 0u || roll() > 0.025) { return; }
  // Eating is messy: part of the prey spills into the water as scraps.
  let all_c = carbon(&c); let all_n = nitrogen(&c);
  let spill_c = all_c * 2 / 5; let spill_n = all_n * 2 / 5;
  let at = spot(c.pos);
  give(at, DEBRIS_C, spill_c); give(at, DEBRIS_N, spill_n);
  atomicAdd(&meals[(eater - 1u) * 2u], all_c - spill_c);
  atomicAdd(&meals[(eater - 1u) * 2u + 1u], all_n - spill_n);
  atomicAdd(&stats[S_EATEN], 1u);
  release_slot(id.x);
}

// ---- 6. organelles at work ----
@compute @workgroup_size(64)
fn live(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  let got_c = atomicExchange(&meals[id.x * 2u], 0);
  let got_n = atomicExchange(&meals[id.x * 2u + 1u], 0);
  var c = cells[id.x];
  let at = spot(c.pos);
  if (c.alive == 0u) {
    // The eater was itself eaten in the same step: its meal spills into the water.
    give(at, DEBRIS_C, got_c);
    give(at, DEBRIS_N, got_n);
    return;
  }
  dice = pcg(c.seed ^ (P.tick * 668265263u));
  c.gut_c += got_c; c.gut_n += got_n;
  let sp = species[c.species];
  let b = body(&c);
  let bf = f32(max(b, 1));
  let atp_max = bf;
  let hungry = clamp(1.0 - c.atp / atp_max, 0.0, 1.0);
  let sugar_room = bf * 0.6 + f32(c.org[VACUOLES]) * 5.0;
  let full = clamp(f32(c.sugar) / sugar_room, 0.0, 1.0);

  // Membrane: takes in dissolved sugar and nitrogen, more through a larger surface.
  let skin = c.radius * (0.5 + 4.0 * f32(c.org[MEMBRANE]) / bf);
  let sug = look(at, SUGAR);
  c.sugar += take(at, SUGAR, whole(DT * 14.0 * skin * sug / (40.0 + sug) * (1.0 - full)));
  let nit = look(at, NITROGEN);
  let n_full = clamp(f32(c.nitro) / (bf * 0.35), 0.0, 1.0);
  c.nitro += take(at, NITROGEN, whole(DT * 16.0 * skin * nit / (12.0 + nit) * (1.0 - n_full)));

  // Chloroplasts: light + carbon dioxide make sugar and oxygen.
  let light = light_at(c.pos, P.world, P.time);
  c.light = light;
  let co2 = look(at, CO2);
  let made = take(at, CO2, whole(DT * 1.5 * f32(c.org[CHLOROPLASTS]) * light * co2 / (80.0 + co2) * (1.0 - full * full)));
  c.sugar += made;
  give(at, OXYGEN, made);

  // Mitochondria: sugar + oxygen make carbon dioxide and energy.
  let oxy = look(at, OXYGEN);
  let burn = take(at, OXYGEN, min(whole(DT * 0.9 * f32(c.org[MITOCHONDRIA]) * hungry * oxy / (60.0 + oxy)), c.sugar));
  c.sugar -= burn;
  give(at, CO2, burn);
  c.atp += f32(burn) * 5.0;

  // Lysosomes: digest the gut, and take up scraps of dead matter.
  let lyso = f32(c.org[LYSOSOMES]);
  let deb = look(at, DEBRIS_C);
  let room = clamp(1.0 - f32(c.gut_c) / bf, 0.0, 1.0);
  let bite = take(at, DEBRIS_C, whole(DT * 1.1 * lyso * deb / (110.0 + deb) * room));
  c.gut_c += bite;
  c.gut_n += take(at, DEBRIS_N, whole(f32(bite) * look(at, DEBRIS_N) / max(deb, 1.0)));
  let melt = min(whole(DT * 2.2 * lyso), c.gut_c);
  let melt_n = min(whole(f32(melt) * f32(c.gut_n) / f32(max(c.gut_c, 1)) + 0.02), c.gut_n);
  c.gut_c -= melt; c.sugar += melt;
  c.gut_n -= melt_n; c.nitro += melt_n;

  // Vacuoles: store spare sugar as fat and give it back when food is short.
  let spare = f32(c.sugar) - bf * 0.5;
  let fat_room = i32(bf * 0.3 + f32(c.org[VACUOLES]) * 6.0) - c.fat;
  if (spare > 0.0) { let n = clamp(whole(DT * 0.5 * spare), 0, max(fat_room, 0)); c.sugar -= n; c.fat += n; }
  if (f32(c.sugar) < bf * 0.12) { let n = min(whole(DT * bf * 0.15), c.fat); c.fat -= n; c.sugar += n; }
  // What does not fit leaks out and feeds others.
  let leak = clamp(whole(DT * (f32(c.sugar) - sugar_room)), 0, max(c.sugar, 0));
  c.sugar -= leak; give(at, SUGAR, leak);
  let extra = clamp(whole(DT * 0.8 * (f32(c.nitro) - bf * 0.4)), 0, max(c.nitro, 0));
  c.nitro -= extra; give(at, NITROGEN, extra);

  // Ribosomes read the genes in the nucleus and build; ER folds and Golgi ships the parts.
  if (c.divide <= 0.0 && c.rest <= 0.0 && c.atp > atp_max * 0.15) {
    let genes = clamp(f32(c.org[NUCLEUS]) / bf * 14.0, 0.1, 1.0);
    let fold = clamp(f32(c.org[ER]) / bf * 14.0, 0.1, 1.1);
    let ship = clamp(f32(c.org[GOLGI]) / bf * 22.0, 0.1, 1.1);
    let slow = clamp(1.4 - bf / sp.size, 0.0, 1.0);
    var n = whole(DT * 0.32 * f32(c.org[RIBOSOMES]) * genes * fold * ship * slow * c.atp / (c.atp + 0.2 * atp_max));
    n = min(min(n, c.nitro), min(c.sugar / 3, 4));
    if (n > 0) {
      var best = 0u;
      var need = -1.0;
      for (var k = 0u; k < 12u; k++) {
        let d = sp.want[k / 4u][k % 4u] - f32(c.org[k]) / bf + roll() * 0.004;
        if (sp.want[k / 4u][k % 4u] > 0.0 && d > need) { need = d; best = k; }
      }
      c.org[best] += n; c.sugar -= n * 3; c.nitro -= n;
      c.atp -= f32(n) * 4.0;
    }
  }

  // Hungry cells do what real ones do: they form a cyst and rest, almost without cost.
  // The smell of enough prey keeps them awake, or wakes them. That gives thinned-out prey time to recover.
  let prey = sp.kind > 0u && look(at, SCENT_FOOD) > PREY_SMELL;
  if (c.rest <= 0.0) {
    if (!prey && c.divide <= 0.0 && c.gut_c == 0 && c.sugar < i32(bf * 0.05) && c.atp < atp_max * 0.2) { c.rest = 1.0; }
  } else if (c.atp > 0.35 * atp_max || prey) { c.rest = 0.0; }
  let pace = select(1.0, 0.05, c.rest > 0.0);

  // Everything costs energy: staying alive, and swimming most of all.
  c.atp -= DT * pace * (0.06 * bf + 2.0 * c.thrust * f32(c.org[FLAGELLA]) + 0.02 * f32(c.org[CYTOSKELETON]));
  if (c.atp <= 0.0) {
    // Starving: the cell digests its own parts to stay alive.
    c.atp = 0.0;
    c.health -= DT * 0.12 * pace;
    var most = 0u;
    var size = 0;
    for (var k = 0u; k < 12u; k++) { if (c.org[k] > size) { size = c.org[k]; most = k; } }
    let n = min(whole(DT * bf * 0.006 * pace * pace), size - 1);
    if (n > 0) { c.org[most] -= n; c.sugar += n * 3; c.nitro += n; }
  } else if (c.atp > 0.25 * atp_max) {
    c.health = min(c.health + DT * 0.02, 1.0);
  }
  c.atp = min(c.atp, atp_max);
  c.age += DT * pace;
  if (c.age > sp.life) { c.health -= DT * 0.05; }

  // Growing up: a cell that has doubled its parts copies its genes and divides.
  if (c.divide > 0.0) { c.divide += DT / 2.5; }
  else if (bf >= sp.size && c.atp > 0.35 * atp_max && c.health > 0.5) { c.divide = 0.001; }

  // Plants smell strongest, so a hungry swarm of grazers is not kept awake by its own smell.
  give(at, SCENT_FOOD, whole(pace * bf * 0.05 * select(ANIMAL_SMELL, 1.0, c.org[CHLOROPLASTS] > 0)));
  give(at, SCENT_HUNTER, whole(pace * max(4.0 * f32(c.org[LYSOSOMES] + c.org[CYTOSKELETON]) - 0.8 * bf, 0.0) * 0.15));
  c.radius = mix(c.radius, radius_of(body(&c)), 0.1);
  cells[id.x] = c;
}

// ---- 7. movement ----
@compute @workgroup_size(64)
fn swim(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  var c = cells[id.x];
  if (c.alive == 0u) { return; }
  dice = pcg(c.seed ^ (P.tick * 374761393u));
  let b = f32(max(body(&c), 1));
  let strong = c.atp / (c.atp + 0.1 * b);
  // Thick water: speed follows effort at once. Small cells also jitter, as real ones do.
  let speed = 16.0 * sqrt(f32(c.org[FLAGELLA]) / b) * c.thrust * strong * (1.0 - 0.7 * min(c.divide * 4.0, 1.0));
  let fwd = vec2f(cos(c.angle), sin(c.angle));
  let jitter = (vec2f(roll(), roll()) - 0.5) * 0.05 / c.radius;
  let hit = push[id.x];
  let p = c.pos + fwd * speed * DT + jitter + hit.xy;
  var turn = c.turn * 0.16 * strong + (roll() - 0.5) * 0.1;
  let edge = vec2f(4.0);
  if (any(c.pos < edge) || any(c.pos > P.world - edge)) {
    let home = P.world * 0.5 - c.pos;
    turn += 0.15 * sign(fwd.x * home.y - fwd.y * home.x);
  }
  cells[id.x].prev = c.pos;
  cells[id.x].pos = clamp(p, vec2f(c.radius), P.world - c.radius);
  cells[id.x].angle = c.angle + turn - 6.2831853 * floor((c.angle + turn) / 6.2831853);
  cells[id.x].touched = hit.z;
  cells[id.x].squash = mix(c.squash, hit.xy * 3.0, 0.2);
}

// ---- 8. division: every pool is split between the two daughters ----
@compute @workgroup_size(64)
fn divide(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  var c = cells[id.x];
  if (c.alive == 0u || c.divide < 1.0) { return; }
  let left = atomicSub(&free[0], 1);
  if (left <= 0) { atomicAdd(&free[0], 1); return; }
  let slot = u32(atomicLoad(&free[u32(left)]));
  var d = c;
  for (var k = 0u; k < 12u; k++) { d.org[k] = c.org[k] / 2; c.org[k] -= d.org[k]; }
  d.sugar = c.sugar / 2; c.sugar -= d.sugar;
  d.nitro = c.nitro / 2; c.nitro -= d.nitro;
  d.fat = c.fat / 2; c.fat -= d.fat;
  d.gut_c = c.gut_c / 2; c.gut_c -= d.gut_c;
  d.gut_n = c.gut_n / 2; c.gut_n -= d.gut_n;
  c.atp *= 0.5; d.atp = c.atp;
  c.divide = 0.0; d.divide = 0.0;
  c.age = 0.0; d.age = 0.0;
  c.generation += 1u; d.generation = c.generation;
  d.parent = c.seed; c.parent = c.seed;
  dice = pcg(c.seed ^ P.tick);
  d.seed = pcg(dice + 1u); c.seed = pcg(dice + 2u);
  let r = radius_of(body(&c));
  let along = vec2f(cos(c.angle), sin(c.angle)) * r * 0.95;
  let mid = c.pos;
  c.pos = clamp(mid + along, vec2f(r), P.world - r);
  d.pos = clamp(mid - along, vec2f(r), P.world - r);
  c.prev = c.pos; d.prev = d.pos;
  c.radius = r; d.radius = r;
  d.angle = c.angle + 3.1415927;
  cells[id.x] = c;
  cells[slot] = d;
  for (var n = 0u; n < SIGNALS; n++) { signals[slot * SIGNALS + n] = signals[id.x * SIGNALS + n]; }
  for (var n = 0u; n < LINKS; n++) { links[slot * LINKS + n] = vec2u(links[id.x * LINKS + n].x, 0u); }
  atomicAdd(&stats[S_BORN], 1u);
}

// ---- 9. death: the body falls apart into the water ----
@compute @workgroup_size(64)
fn die(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  var c = cells[id.x];
  if (c.alive == 0u || c.health > 0.0) { return; }
  let at = spot(c.pos);
  give(at, DEBRIS_C, carbon(&c));
  give(at, DEBRIS_N, nitrogen(&c));
  atomicAdd(&stats[select(S_STARVED, S_OLD, c.age > species[c.species].life)], 1u);
  release_slot(id.x);
}

// ---- counting everything ----
@compute @workgroup_size(80)
fn stats_clear(@builtin(global_invocation_id) id: vec3u) {
  atomicStore(&stats[id.x], select(0u, 0xffffffffu, id.x == 4u));
}
@compute @workgroup_size(64)
fn stats_cells(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  var c = cells[id.x];
  if (c.alive == 0u) { return; }
  atomicAdd(&stats[0], 1u);
  atomicAdd(&stats[1], u32(carbon(&c)));
  atomicAdd(&stats[2], u32(nitrogen(&c)));
  atomicAdd(&stats[16u + c.species], 1u);
  if (c.rest > 0.0) { atomicAdd(&stats[7], 1u); }
  // The cell nearest to where the player clicked.
  let d = distance(c.pos, P.pick) - c.radius;
  if (d < 6.0) { atomicMin(&stats[4], (u32((d + 2.0) * 1000.0) << 18u) | id.x); }
}
@compute @workgroup_size(256)
fn stats_water(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) n: vec3u) {
  if (id.x >= patches()) { return; }
  let a = (P.water_side * patches() + id.x) * 8u;
  atomicAdd(&stats[1], u32(atomicLoad(&water[a + CO2]) + atomicLoad(&water[a + SUGAR]) + atomicLoad(&water[a + DEBRIS_C])));
  atomicAdd(&stats[2], u32(atomicLoad(&water[a + NITROGEN]) + atomicLoad(&water[a + DEBRIS_N])));
  atomicAdd(&stats[3], u32(atomicLoad(&water[a + OXYGEN]) + atomicLoad(&water[a + CO2])));
  atomicAdd(&stats[5], u32(atomicLoad(&water[a + OXYGEN])));
  atomicAdd(&stats[6], u32(atomicLoad(&water[a + NITROGEN])));
}
