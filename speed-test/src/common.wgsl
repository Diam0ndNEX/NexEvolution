struct Params {
  creatures: u32, parts: u32, grid_w: u32, grid_h: u32,
  world: vec2f, field_w: u32, field_h: u32,
  tick: u32, field_side: u32, block_parts: u32, time: f32,
}
struct Creature {
  start: u32, count: u32, species: u32, energy: f32,
  c: vec2f, prev_c: vec2f,
  angle: f32, radius: f32, thrust: f32, turn: f32,
  wave: f32, touched: f32, seed: u32, pad: u32,
}
struct Species {
  count: u32, offset: u32, radius: f32, hue: f32,
  chloro: f32, speed: f32, a: f32, b: f32,
  rest: array<vec4f, 16>,
}
// Organelle amounts (a, b) and chemical pools (c, d) of one body part.
struct Cell {
  a: vec4f, // mitochondria, chloroplasts, ribosomes, ER
  b: vec4f, // Golgi, lysosomes, vacuole, membrane
  c: vec4f, // ATP, sugar, oxygen, carbon dioxide
  d: vec4f, // nitrogen, fat, protein, waste
}
fn pcg(v: u32) -> u32 {
  let s = v * 747796405u + 2891336453u;
  let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
  return (w >> 22u) ^ w;
}
fn rnd(v: u32) -> f32 { return f32(pcg(v) >> 8u) / 16777216.0; }
fn rot(a: f32) -> mat2x2f { let c = cos(a); let s = sin(a); return mat2x2f(c, s, -s, c); }
