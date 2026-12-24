@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var<storage, read_write> pos: array<vec4f>;      // xy now, zw one step ago
@group(0) @binding(2) var<storage, read_write> info: array<vec4f>;     // rest xy, radius, creature id bits
@group(0) @binding(3) var<storage, read_write> push: array<vec4f>;     // collision push xy, touch
@group(0) @binding(4) var<storage, read_write> counts: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read_write> starts: array<u32>;     // cell starts, then two summary levels
@group(0) @binding(6) var<storage, read_write> sorted: array<vec4f>;   // xy, radius+creature bits, part id bits
@group(0) @binding(7) var<storage, read_write> creatures: array<Creature>;
@group(0) @binding(8) var<storage, read_write> neurons: array<f32>;
@group(0) @binding(9) var<storage, read_write> synapses: array<vec2u>; // src|dst|weight, learned change
@group(0) @binding(10) var<storage, read_write> cells: array<Cell>;
@group(0) @binding(11) var<storage, read_write> field: array<vec4u>;   // 8 half-float channels, two copies
@group(0) @binding(12) var<storage, read_write> eaten: array<atomic<u32>>;
@group(0) @binding(13) var<storage, read_write> species: array<Species>;

const NEURONS: u32 = 32u;
const SYNAPSES: u32 = 128u;
const CELL: f32 = 2.0;
const DT: f32 = 0.0333333;

fn cell_xy(p: vec2f) -> vec2u {
  return vec2u(clamp(p / CELL, vec2f(0.0), vec2f(f32(P.grid_w) - 1.0, f32(P.grid_h) - 1.0)));
}
fn cell_of(p: vec2f) -> u32 { let c = cell_xy(p); return c.y * P.grid_w + c.x; }
fn n_cells() -> u32 { return P.grid_w * P.grid_h; }
fn l1_base() -> u32 { return n_cells() + 1u; }
fn l1_len() -> u32 { return (n_cells() + 255u) / 256u; }
fn l2_base() -> u32 { return l1_base() + l1_len(); }
fn l2_len() -> u32 { return (l1_len() + 255u) / 256u; }

// ---- world creation ----
@compute @workgroup_size(64)
fn init_creatures(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= P.creatures) { return; }
  let s = i % 64u;
  let sp = &species[s];
  let seed = pcg(i * 7919u + 17u);
  let c = vec2f(rnd(seed), rnd(seed + 1u)) * (P.world - 12.0) + 6.0;
  let ang = rnd(seed + 2u) * 6.2831853;
  let start = (i / 64u) * P.block_parts + (*sp).offset;
  var k: Creature;
  k.start = start; k.count = (*sp).count; k.species = s; k.energy = 0.5 + 0.5 * rnd(seed + 3u);
  k.c = c; k.prev_c = c; k.angle = ang; k.radius = (*sp).radius; k.seed = seed;
  creatures[i] = k;
  let r = rot(ang);
  for (var j = 0u; j < k.count; j++) {
    let rest = (*sp).rest[j];
    let p = c + r * rest.xy;
    pos[start + j] = vec4f(p, p);
    info[start + j] = vec4f(rest.xyz, bitcast<f32>(i));
    let h = seed + 100u + j * 16u;
    var q: Cell;
    q.a = vec4f(0.4 + 0.6 * rnd(h), (*sp).chloro * (0.5 + 0.5 * rnd(h + 1u)), 0.5 + 0.5 * rnd(h + 2u), 0.5 + 0.5 * rnd(h + 3u));
    q.b = vec4f(0.5 + 0.5 * rnd(h + 4u), 0.3 + 0.7 * rnd(h + 5u), rnd(h + 6u), 1.0);
    q.c = vec4f(0.6, 0.5, 0.7, 0.2);
    q.d = vec4f(0.5, 0.3, 0.5, 0.1);
    cells[start + j] = q;
  }
  for (var n = 0u; n < NEURONS; n++) { neurons[i * NEURONS + n] = rnd(seed + 400u + n) - 0.5; }
  // Every brain is its own mutated copy of the brain of its species.
  for (var n = 0u; n < SYNAPSES; n++) {
    let base = pcg(s * 4099u + n * 13u);
    let own = pcg(seed + 1000u + n);
    let src = (base >> 3u) % NEURONS;
    let dst = 8u + (base >> 11u) % (NEURONS - 8u);
    let w = clamp((rnd(base) - 0.5) * 2.4 + (rnd(own) - 0.5) * 0.7, -1.9, 1.9);
    let packed = pack2x16snorm(vec2f(w * 0.5, 0.0)) & 0xffffu;
    synapses[i * SYNAPSES + n] = vec2u(src | (dst << 8u) | (packed << 16u), 0u);
  }
}
@compute @workgroup_size(256)
fn init_field(@builtin(global_invocation_id) id: vec3u) {
  let n = P.field_w * P.field_h;
  if (id.x >= n) { return; }
  let xy = vec2f(f32(id.x % P.field_w), f32(id.x / P.field_w));
  let food = clamp(0.5 + 0.5 * sin(xy.x * 0.021 + 3.0 * sin(xy.y * 0.013)) * sin(xy.y * 0.027 + 2.0 * sin(xy.x * 0.009)), 0.0, 1.0);
  let v = vec4u(pack2x16float(vec2f(food, 0.7)), pack2x16float(vec2f(0.3, 0.4)), pack2x16float(vec2f(0.1, 0.0)), pack2x16float(vec2f(0.5, 0.0)));
  field[id.x] = v;
  field[id.x + n] = v;
}

// ---- 1. sort body parts into a grid (counting sort) ----
@compute @workgroup_size(256)
fn grid_count(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.parts) { return; }
  atomicAdd(&counts[cell_of(pos[id.x].xy)], 1u);
}
@compute @workgroup_size(64)
fn sum1(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= l1_len()) { return; }
  var t = 0u;
  let e = min((id.x + 1u) * 256u, n_cells());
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
  starts[n_cells()] = t;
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
  let e = min((id.x + 1u) * 256u, n_cells());
  for (var i = id.x * 256u; i < e; i++) { starts[i] = t; t += atomicLoad(&counts[i]); }
}
@compute @workgroup_size(256)
fn scatter(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.parts) { return; }
  let p = pos[id.x].xy;
  let c = cell_of(p);
  // Counting back down leaves every counter at zero for the next step.
  let slot = starts[c] + atomicSub(&counts[c], 1u) - 1u;
  let f = info[id.x];
  let packed = (bitcast<u32>(f.w) << 10u) | u32(clamp(f.z, 0.0, 1.0) * 1023.0);
  sorted[slot] = vec4f(p, bitcast<f32>(packed), bitcast<f32>(id.x));
}

// ---- 2. contacts ----
@compute @workgroup_size(256)
fn collide(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.parts) { return; }
  let me = sorted[id.x];
  let mp = bitcast<u32>(me.z);
  let mr = f32(mp & 1023u) / 1023.0;
  let c = cell_xy(me.xy);
  let x0 = max(c.x, 1u) - 1u;
  let x1 = min(c.x + 1u, P.grid_w - 1u);
  let y0 = max(c.y, 1u) - 1u;
  let y1 = min(c.y + 1u, P.grid_h - 1u);
  var f = vec2f(0.0);
  var touch = 0.0;
  for (var y = y0; y <= y1; y++) {
    let e = starts[y * P.grid_w + x1 + 1u];
    for (var i = starts[y * P.grid_w + x0]; i < e; i++) {
      let o = sorted[i];
      let op = bitcast<u32>(o.z);
      if ((op >> 10u) == (mp >> 10u)) { continue; }
      let d = me.xy - o.xy;
      let r = mr + f32(op & 1023u) / 1023.0;
      let l2 = dot(d, d);
      if (l2 < r * r && l2 > 1e-8) {
        let l = sqrt(l2);
        f += d / l * (r - l) * 0.45;
        touch += r - l;
      }
    }
  }
  push[bitcast<u32>(me.w)] = vec4f(clamp(f, vec2f(-0.6), vec2f(0.6)), touch, 0.0);
}

// ---- 3. light and chemistry of the water ----
struct Water { a: vec4f, b: vec4f }
fn load_water(i: u32) -> Water {
  let v = field[i];
  return Water(vec4f(unpack2x16float(v.x), unpack2x16float(v.y)), vec4f(unpack2x16float(v.z), unpack2x16float(v.w)));
}
@compute @workgroup_size(256)
fn water(@builtin(global_invocation_id) id: vec3u) {
  let n = P.field_w * P.field_h;
  if (id.x >= n) { return; }
  let x = id.x % P.field_w;
  let y = id.x / P.field_w;
  let s = P.field_side * n;
  let m = load_water(s + id.x);
  let l = load_water(s + y * P.field_w + max(x, 1u) - 1u);
  let r = load_water(s + y * P.field_w + min(x + 1u, P.field_w - 1u));
  let u = load_water(s + (max(y, 1u) - 1u) * P.field_w + x);
  let d = load_water(s + min(y + 1u, P.field_h - 1u) * P.field_w + x);
  let light = exp(-2.2 * f32(y) / f32(P.field_h));
  // food, oxygen, carbon dioxide, nitrogen | scent, poison, warmth, spare
  var a = m.a + (l.a + r.a + u.a + d.a - 4.0 * m.a) * vec4f(0.03, 0.18, 0.18, 0.1);
  var b = m.b + (l.b + r.b + u.b + d.b - 4.0 * m.b) * vec4f(0.15, 0.08, 0.2, 0.1);
  let bite = f32(atomicExchange(&eaten[id.x], 0u)) / 1024.0;
  let took = min(a.x, bite);
  a.x = a.x - took + 0.0012 * light * a.x * (1.0 - a.x) + 0.00002;
  a.y += 0.002 * (0.8 * light - a.y) ;
  a.z += 0.02 * took - 0.001 * a.z;
  b.x = b.x * 0.985 + 0.2 * took;
  b.z += 0.001 * (light - b.z);
  let o = (1u - P.field_side) * n + id.x;
  field[o] = vec4u(pack2x16float(a.xy), pack2x16float(a.zw), pack2x16float(b.xy), pack2x16float(b.zw));
}
fn field_index(p: vec2f) -> u32 {
  let f = clamp(p / P.world * vec2f(f32(P.field_w), f32(P.field_h)), vec2f(0.0), vec2f(f32(P.field_w) - 1.0, f32(P.field_h) - 1.0));
  return u32(f.y) * P.field_w + u32(f.x);
}
fn sense(p: vec2f) -> vec2f { return unpack2x16float(field[P.field_side * P.field_w * P.field_h + field_index(p)].x); }

// ---- 4. brains ----
@compute @workgroup_size(64)
fn think(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.creatures) { return; }
  var k = creatures[id.x];
  let base = id.x * NEURONS;
  var s: array<f32, 32>;
  for (var n = 8u; n < NEURONS; n++) { s[n] = neurons[base + n]; }
  let fwd = vec2f(cos(k.angle), sin(k.angle));
  let side = vec2f(-fwd.y, fwd.x);
  let reach = k.radius + 4.0;
  let here = sense(k.c);
  let left = sense(k.c + (fwd + side) * reach).x;
  let right = sense(k.c + (fwd - side) * reach).x;
  s[0] = 1.0;
  s[1] = here.x * 2.0 - 1.0;
  s[2] = clamp((left - right) * 12.0, -1.0, 1.0);
  s[3] = clamp((left + right - 2.0 * here.x) * 8.0, -1.0, 1.0);
  s[4] = exp(-2.2 * k.c.y / P.world.y) * 2.0 - 1.0;
  s[5] = k.energy * 2.0 - 1.0;
  s[6] = min(k.touched, 1.0);
  s[7] = sin(P.time * 3.0 + f32(k.seed & 1023u) * 0.0061);
  var acc: array<f32, 32>;
  for (var n = 0u; n < SYNAPSES; n++) {
    let q = synapses[id.x * SYNAPSES + n];
    let w = unpack2x16snorm(q.x).y * 2.0;
    let learned = unpack2x16snorm(q.y);
    let src = q.x & 31u;
    let dst = (q.x >> 8u) & 31u;
    let v = s[src];
    acc[dst] += (w + learned.x * 0.5) * v;
    // Synapses strengthen when both ends fire together, and slowly forget.
    let trace = learned.y * 0.9 + 0.1 * v * s[dst];
    let change = clamp(learned.x * 0.999 + 0.004 * trace * (k.energy - 0.4), -1.0, 1.0);
    synapses[id.x * SYNAPSES + n].y = pack2x16snorm(vec2f(change, trace));
  }
  for (var n = 8u; n < NEURONS; n++) {
    let v = tanh(acc[n]);
    s[n] = mix(s[n], v, 0.5);
    neurons[base + n] = s[n];
  }
  let sp = &species[k.species];
  creatures[id.x].thrust = clamp(0.55 + 0.45 * s[28], 0.05, 1.0) * (*sp).speed;
  creatures[id.x].turn = clamp(s[29] * 0.6 + s[2] * 0.8, -1.0, 1.0);
  creatures[id.x].wave = 0.5 + 0.5 * s[30];
  if (s[31] > -0.5) { atomicAdd(&eaten[field_index(k.c)], 4u + k.count); }
}

// ---- 5. organelles ----
@compute @workgroup_size(256)
fn organelles(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.parts) { return; }
  var q = cells[id.x];
  let p = pos[id.x].xy;
  let w = sense(p);
  let light = exp(-2.2 * p.y / P.world.y);
  let breathe = q.a.x * q.c.y / (0.2 + q.c.y) * q.c.z / (0.15 + q.c.z);
  let photo = q.a.y * light * q.c.w / (0.1 + q.c.w);
  let digest = q.b.y * w.x / (0.3 + w.x);
  let build = q.a.z * q.a.w * q.c.x / (0.3 + q.c.x) * q.d.x / (0.2 + q.d.x);
  let ship = q.b.x * q.d.z / (0.4 + q.d.z);
  let upkeep = 0.12 + 0.1 * dot(q.a, vec4f(1.0)) * 0.25 + 0.1 * dot(q.b, vec4f(1.0)) * 0.25;
  q.c.x += DT * (1.6 * breathe - 0.5 * build - 0.2 * ship - upkeep * q.c.x);
  q.c.y += DT * (0.6 * photo + 0.5 * digest - 0.4 * breathe - 0.05 * q.c.y);
  q.c.z += DT * (0.5 * photo - 0.4 * breathe + 0.6 * (w.y - q.c.z));
  q.c.w += DT * (0.4 * breathe - 0.5 * photo + 0.5 * (0.2 - q.c.w));
  q.d.x += DT * (0.2 * digest - 0.15 * build + 0.05 * (0.5 - q.d.x));
  q.d.y += DT * (0.1 * ship - 0.08 * q.d.y);
  q.d.z += DT * (0.4 * build - 0.3 * ship - 0.05 * q.d.z);
  q.d.w += DT * (0.1 * breathe + 0.05 * digest - 0.3 * q.b.z * q.d.w);
  q.b.w += DT * (0.3 * ship - 0.1 * q.b.w - 0.2 * q.d.w * q.b.w);
  q.c = clamp(q.c, vec4f(0.0), vec4f(2.0));
  q.d = clamp(q.d, vec4f(0.0), vec4f(2.0));
  q.b.w = clamp(q.b.w, 0.2, 1.0);
  cells[id.x] = q;
}

// ---- 6. soft bodies: parts are pulled toward the shape the genes describe ----
@compute @workgroup_size(64)
fn move_bodies(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.creatures) { return; }
  var k = creatures[id.x];
  var c = vec2f(0.0);
  var atp = 0.0;
  var touch = 0.0;
  let e = k.start + k.count;
  for (var i = k.start; i < e; i++) { c += pos[i].xy; atp += cells[i].c.x; touch += push[i].z; }
  let inv = 1.0 / f32(k.count);
  c *= inv;
  var co = 0.0;
  var si = 0.0;
  let was = rot(k.angle);
  for (var i = k.start; i < e; i++) {
    let g = was * info[i].xy;
    let d = pos[i].xy - c;
    co += dot(g, d);
    si += g.x * d.y - g.y * d.x;
  }
  var ang = k.angle + k.turn * 0.09;
  if (abs(co) + abs(si) > 1e-5) { ang += clamp(atan2(si, co), -0.5, 0.5); }
  let r = rot(ang);
  // Thick water: speed follows effort at once, with no coasting.
  let step = r * vec2f(k.thrust * (0.4 + 0.6 * k.energy) * 5.0 * DT, 0.0);
  let phase = P.time * 7.0 + f32(k.seed & 255u);
  for (var i = k.start; i < e; i++) {
    let f = info[i];
    let bend = sin(phase - f.x * 1.1) * 0.16 * k.wave * (1.0 + abs(f.x) * 0.25);
    let goal = c + r * (f.xy + vec2f(0.0, bend)) + step;
    let p = pos[i].xy;
    let q = mix(p + step, goal, 0.45) + push[i].xy;
    pos[i] = vec4f(clamp(q, vec2f(f.z), P.world - f.z), p);
  }
  // Creatures that reach a wall turn back.
  let edge = vec2f(5.0);
  if (any(c < edge) || any(c > P.world - edge)) {
    let home = P.world * 0.5 - c;
    let fwd = vec2f(cos(ang), sin(ang));
    ang += 0.12 * sign(fwd.x * home.y - fwd.y * home.x);
  }
  creatures[id.x].prev_c = k.c;
  creatures[id.x].c = c + step;
  creatures[id.x].angle = ang - 6.2831853 * floor(ang / 6.2831853);
  creatures[id.x].touched = touch * inv;
  creatures[id.x].energy = clamp(mix(k.energy, atp * inv, 0.05), 0.0, 1.0);
}
