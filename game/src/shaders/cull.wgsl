struct Camera {
  center: vec2f, zoom: f32, alpha: f32, screen: vec2f, world: vec2f,
  time: f32, capacity: u32, water_w: u32, water_h: u32, water_offset: u32, selected: u32, pad: vec2u,
}
@group(0) @binding(0) var<uniform> C: Camera;
@group(0) @binding(1) var<storage, read> cells: array<Cell>;
@group(0) @binding(2) var<storage, read_write> list: array<u32>;
@group(0) @binding(3) var<storage, read_write> args: array<atomic<u32>>;

@compute @workgroup_size(1)
fn reset() {
  for (var i = 0u; i < 2u; i++) {
    atomicStore(&args[i * 4u], 6u);
    atomicStore(&args[i * 4u + 1u], 0u);
    atomicStore(&args[i * 4u + 2u], 0u);
    atomicStore(&args[i * 4u + 3u], 0u);
  }
}
// Far away every cell is one dot. Up close it gets a tail and organelles.
@compute @workgroup_size(64)
fn cull(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= C.capacity) { return; }
  if (cells[id.x].alive == 0u) { return; }
  let half = C.screen * 0.5 / C.zoom + cells[id.x].radius * 5.0 + 1.0;
  var d = cells[id.x].pos - C.center;
  d.x -= C.world.x * round(d.x / C.world.x);
  if (any(abs(d) > half)) { return; }
  let which = select(1u, 0u, C.zoom < 3.0);
  list[atomicAdd(&args[which * 4u + 1u], 1u)] = id.x;
}
