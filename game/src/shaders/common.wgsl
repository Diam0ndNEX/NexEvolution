// Organelle numbers, used everywhere.
const MEMBRANE = 0u; const NUCLEUS = 1u; const RIBOSOMES = 2u; const ER = 3u;
const GOLGI = 4u; const MITOCHONDRIA = 5u; const CHLOROPLASTS = 6u; const LYSOSOMES = 7u;
const VACUOLES = 8u; const CYTOSKELETON = 9u; const FLAGELLA = 10u; const EYESPOT = 11u;

// Matter is counted in whole atoms (carbon and nitrogen), so it can be checked exactly.
// One unit of organelle holds 3 carbon and 1 nitrogen.
struct Cell {
  pos: vec2f, prev: vec2f,
  angle: f32, radius: f32, atp: f32, health: f32,
  alive: u32, species: u32, seed: u32, age: f32,
  divide: f32, thrust: f32, turn: f32, mouth: f32,
  squash: vec2f, touched: f32, light: f32,
  org: array<i32, 12>,
  sugar: i32, nitro: i32, fat: i32, gut_c: i32,
  gut_n: i32, generation: u32, meals: u32, parent: u32,
}
struct Species {
  want: array<vec4f, 3>,           // share of the body for each organelle
  size: f32, hue: f32, life: f32, kind: u32,
}
struct Params {
  capacity: u32, grid_w: u32, grid_h: u32, water_w: u32,
  water_h: u32, water_side: u32, tick: u32, time: f32,
  world: vec2f, pick: vec2f,
  founders: u32, species: u32, pad: vec2u,
}
// Water channels. Each patch of water holds 8 numbers.
const CO2 = 0u; const OXYGEN = 1u; const NITROGEN = 2u; const SUGAR = 3u;
const DEBRIS_C = 4u; const DEBRIS_N = 5u; const SCENT_FOOD = 6u; const SCENT_HUNTER = 7u;

fn pcg(v: u32) -> u32 {
  let s = v * 747796405u + 2891336453u;
  let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
  return (w >> 22u) ^ w;
}
fn rnd(v: u32) -> f32 { return f32(pcg(v) >> 8u) / 16777216.0; }
fn rot(a: f32) -> mat2x2f { let c = cos(a); let s = sin(a); return mat2x2f(c, s, -s, c); }
fn light_at(p: vec2f, world: vec2f, time: f32) -> f32 {
  let uv = p / world;
  let rays = 0.85 + 0.15 * sin(uv.x * 23.0 + uv.y * 6.0 + time * 0.05);
  return exp(-1.9 * clamp(uv.y, 0.0, 1.0)) * rays;
}
