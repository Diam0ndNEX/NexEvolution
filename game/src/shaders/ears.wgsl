// Listens to the cells in view: which of them have just swallowed something or divided.
struct Ear {
  center: vec2f, reach: vec2f,     // the middle of the picture, and half of its size
  world: vec2f,
  capacity: u32, water_w: u32,
  water_h: u32,
  fresh: u32,                      // only remember, because too much time has passed to compare
  meal: f32,                       // more carbon than this at once was a whole cell
  pad: u32,
}
struct Heard { at: vec2f, size: f32, what: u32 }
const MOST = 64u;
@group(0) @binding(0) var<uniform> E: Ear;
@group(0) @binding(1) var<storage, read> cells: array<Cell>;
@group(0) @binding(2) var<storage, read> ground: array<u32>;
@group(0) @binding(3) var<storage, read_write> memory: array<vec2u>;   // the seed of each cell, and the carbon in its gut
@group(0) @binding(4) var<storage, read_write> count: array<atomic<u32>, 16>;   // events, vents, vents times their side, swimming, that times its side, swimmers, then the areas
@group(0) @binding(5) var<storage, read_write> heard: array<Heard>;

@compute @workgroup_size(64)
fn listen(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= E.capacity) { return; }
  let old = memory[i];
  if (cells[i].alive == 0u) { memory[i] = vec2u(0u); return; }
  var d = cells[i].pos - E.center;
  d.x -= E.world.x * round(d.x / E.world.x);
  let seen = all(abs(d) <= E.reach);
  // Large cells push more water. Below this the oars hardly move.
  let push = cells[i].thrust * (1.0 - cells[i].rest);
  if (seen && push > 0.15) {
    let much = push * cells[i].radius;
    atomicAdd(&count[3], u32(much * 100.0));
    atomicAdd(&count[4], u32(much * 100.0 * (d.x / E.reach.x * 0.5 + 0.5)));
    atomicAdd(&count[5], u32(cells[i].radius * 100.0));
  }
  let now = vec2u(cells[i].seed, u32(max(cells[i].gut_c, 0)));
  memory[i] = now;
  if (E.fresh == 1u || old.x == 0u) { return; }
  var what = 0u;
  // The mother's place now holds one of her daughters.
  if (now.x != old.x) { if (cells[i].parent == old.x) { what = 2u; } }
  else if (f32(now.y) > f32(old.y) + E.meal) { what = 1u; }
  if (what == 0u || !seen) { return; }
  let n = atomicAdd(&count[0], 1u);
  if (n < MOST) { heard[n] = Heard(d / E.reach, cells[i].radius, what); }
}
// Looks at the ground in 32 x 16 places of the picture.
@compute @workgroup_size(32, 16)
fn vents(@builtin(global_invocation_id) id: vec3u) {
  let at = (vec2f(id.xy) + 0.5) / vec2f(16.0, 8.0) - 1.0;
  let p = (E.center + at * E.reach) / E.world;
  if (p.y < 0.0 || p.y >= 1.0) { return; }
  let x = min(u32(fract(p.x) * f32(E.water_w)), E.water_w - 1u);
  let g = ground[u32(p.y * f32(E.water_h)) * E.water_w + x];
  let vent = vent_of(g) * (1.0 - rock_of(g));
  // The middle of the picture counts more than its edge.
  atomicAdd(&count[6u + min(area_of(g), 6u)], u32(20.0 - 12.0 * length(at)));
  atomicAdd(&count[1], u32(vent * 1000.0));
  atomicAdd(&count[2], u32(vent * 1000.0 * (at.x * 0.5 + 0.5)));
}
