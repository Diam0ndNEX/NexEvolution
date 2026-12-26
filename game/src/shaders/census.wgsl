// Looks at the cells for the watching tools: how each species is on average, where it lives, and which cells
// are worth a visit. It only reads the world and runs between steps, about once a second.
struct Ask {
  capacity: u32, phase: u32, wish: u32, rare: u32,       // wish: the species whose places are drawn in detail
  world: vec2f, luck: u32, code: u32,                  // code: where the water of this step begins
  water: vec2u,
}
@group(0) @binding(0) var<uniform> A: Ask;
@group(0) @binding(1) var<storage, read> cells: array<Cell>;
@group(0) @binding(2) var<storage, read> species: array<Species>;
@group(0) @binding(3) var<storage, read> signals: array<f32>;
@group(0) @binding(4) var<storage, read_write> out: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read> water: array<i32>;
@group(0) @binding(6) var<storage, read> ground: array<u32>;

// Every fourth cell is looked at in one go, so that no picture has to wait for all of them.
const PHASES = 4u;
// Behind everything else, a row for each species: how many, then sums of its traits, then where they are. The same numbers are in census.rs.
const EACH = 20u; const RANGE = 9u; const FOOD = 12u;
const PICKS = 0u;
const NPICKS = 12u;
const FOUND = 12u;                  // 8 numbers for each pick
const MAP = 108u;
const MAP_W = 96u; const MAP_H = 36u;
// What lives in each part of the sea and how its water is, for the atlas: plants, grazers, hunters, simple cells,
// the sums of their energy and of their size, then patches of open water and the sums of their warmth and oxygen.
const HERE = 3564u;                   // MAP + MAP_W * MAP_H
const HERE_W = 64u; const HERE_H = 16u; const HERE_N = 12u;
const ROWS = 15852u;                   // HERE + HERE_W * HERE_H * HERE_N
fn here(at: vec2f) -> u32 {
  let f = vec2u(clamp(at, vec2f(0.0), vec2f(0.9999)) * vec2f(f32(HERE_W), f32(HERE_H)));
  return HERE + (f.y * HERE_W + f.x) * HERE_N;
}

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3u) {
  if (id.x < arrayLength(&out)) { atomicStore(&out[id.x], 0u); }
}
fn vote(n: u32, score: f32, i: u32) {
  if (score > 0.0) { atomicMax(&out[PICKS + n], (u32(clamp(score * 0.5, 0.0, 4094.0) + 1.0) << 20u) | i); }
}
@compute @workgroup_size(64)
fn look(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x * PHASES + A.phase;
  if (i >= A.capacity) { return; }
  if (cells[i].alive == 0u) { return; }
  let c = cells[i];
  let g = species[TABLE + i];
  var body = 0;
  for (var k = 0u; k < PARTS; k++) { body += c.org[k]; }
  let b = f32(max(body, 1));
  let speed = 26.0 * sqrt((f32(c.org[FLAGELLA]) + 0.5 * f32(c.org[CILIA])) / b);
  let armour = (1.4 * min(f32(c.org[MEMBRANE]), 0.3 * b) + 0.5 * dot(wall_kinds(g.walls), TOUGH) * min(f32(c.org[WALL]), 0.3 * b) + 1.2 * f32(c.org[FILAMENTS])) / b;
  let deep = clamp(c.pos.y / A.world.y, 0.0, 1.0);
  let at = ROWS + c.species * EACH;
  atomicAdd(&out[at], 1u);
  atomicAdd(&out[at + 1u], u32(g.size));
  atomicAdd(&out[at + 2u], u32(speed * 100.0));
  atomicAdd(&out[at + 3u], u32(armour * 1000.0));
  atomicAdd(&out[at + 4u], u32(deep * 1000.0));
  atomicAdd(&out[at + 5u], u32((g.want[2].y + g.skin_light) * 10000.0));
  atomicAdd(&out[at + 6u], u32(g.want[5].z * 10000.0));                      // eyespots
  atomicAdd(&out[at + 7u], u32(clamp(c.atp / b, 0.0, 1.0) * 1000.0));
  atomicAdd(&out[at + 8u], min(c.generation, 16000u));
  let field = vec2u(clamp(c.pos / A.world, vec2f(0.0), vec2f(0.9999)) * vec2f(16.0, 6.0));
  let bit = field.y * 16u + field.x;
  atomicOr(&out[at + RANGE + bit / 32u], 1u << (bit % 32u));
  for (var k = 0u; k < 4u; k++) {
    atomicAdd(&out[at + FOOD + k], (c.food_a >> (8u * k)) & 255u);
    atomicAdd(&out[at + FOOD + 4u + k], (c.food_b >> (8u * k)) & 255u);
  }
  let part = here(c.pos / A.world);
  atomicAdd(&out[part + min(g.kind, 3u)], 1u);
  atomicAdd(&out[part + 4u], u32(clamp(c.atp / b, 0.0, 1.0) * 1000.0));
  atomicAdd(&out[part + 5u], u32(b));
  if (c.species == A.wish) {
    let f = vec2u(clamp(c.pos / A.world, vec2f(0.0), vec2f(0.9999)) * vec2f(f32(MAP_W), f32(MAP_H)));
    atomicAdd(&out[MAP + f.y * MAP_W + f.x], 1u);
  }

  // The most remarkable cells. Those for the camera are drawn by lot, so that it goes to new places.
  let lot = 1.0 + 3000.0 * rnd(c.seed ^ A.luck);
  let awake = c.rest <= 0.0;
  let eats = g.kind == 1u || g.kind == 2u;
  let s = i * 64u;
  vote(0u, b, i);
  vote(1u, speed * 400.0, i);
  vote(2u, c.age, i);
  vote(3u, c.meals, i);
  vote(4u, f32(c.generation), i);
  vote(5u, select(0.0, lot, c.divide > 0.02 && c.divide < 0.4), i);
  vote(6u, select(0.0, lot * (1.0 + 2.0 * f32(g.kind == 2u)), eats && awake && c.thrust > 0.4 && signals[s + 7u] > 0.35 && c.mouth > 0.0), i);
  vote(7u, select(0.0, lot, awake && c.thrust > 0.3 && signals[s + 9u] > 0.35), i);
  vote(8u, select(0.0, lot, c.species == A.rare), i);
  vote(9u, select(0.0, lot, c.species == A.wish), i);
  vote(10u, select(0.0, lot, c.rest > 0.0), i);
  vote(11u, armour * 5000.0, i);
}
// Tastes every fourth patch of water in both directions.
@compute @workgroup_size(16, 16)
fn taste(@builtin(global_invocation_id) id: vec3u) {
  let p = id.xy * 4u + 1u;
  if (any(p >= A.water)) { return; }
  let i = p.y * A.water.x + p.x;
  if (rock_of(ground[i]) > 0.0) { return; }
  let a = water_start(i, A.water.x, A.water.y, A.code);
  let part = here((vec2f(p) + 0.5) / vec2f(A.water));
  atomicAdd(&out[part + 6u], 1u);
  atomicAdd(&out[part + 7u], u32(clamp(water[a + HEAT], 0, 4000)));
  atomicAdd(&out[part + 8u], u32(clamp(water[a + OXYGEN], 0, 4000)));
  atomicAdd(&out[part + 9u], u32(clamp(water[a + CO2], 0, 4000)));
  atomicAdd(&out[part + 10u], u32(clamp(water[a + NITROGEN], 0, 4000)));
  atomicAdd(&out[part + 11u], u32(clamp(water[a + SULFIDE], 0, 4000)));
}
// Writes down who was picked, as long as they are still there.
@compute @workgroup_size(NPICKS)
fn find(@builtin(global_invocation_id) id: vec3u) {
  let v = atomicLoad(&out[PICKS + id.x]);
  let i = v & 0xfffffu;
  if (v == 0u || i >= A.capacity) { return; }
  if (cells[i].alive == 0u) { return; }
  let c = cells[i];
  let at = FOUND + id.x * 8u;
  atomicStore(&out[at], i); atomicStore(&out[at + 1u], c.seed); atomicStore(&out[at + 2u], c.species);
  atomicStore(&out[at + 3u], bitcast<u32>(c.pos.x)); atomicStore(&out[at + 4u], bitcast<u32>(c.pos.y));
  atomicStore(&out[at + 5u], bitcast<u32>(c.radius)); // The lot only needs a rough score. Those that are shown are exact.
  var score = ((v >> 20u) - 1u) * 2u;
  if (id.x == 0u) { score = 0u; for (var k = 0u; k < PARTS; k++) { score += u32(c.org[k]); } }
  if (id.x == 2u) { score = u32(c.age); }
  if (id.x == 3u) { score = u32(c.meals); }
  if (id.x == 4u) { score = c.generation; }
  atomicStore(&out[at + 6u], score);
  atomicStore(&out[at + 7u], 1u);
}
