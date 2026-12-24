struct Camera { center: vec2f, zoom: f32, alpha: f32, screen: vec2f, world: vec2f, time: f32, creatures: u32, field_w: u32, field_h: u32, field_offset: u32, pad: vec3u }
@group(0) @binding(0) var<uniform> C: Camera;
@group(0) @binding(1) var<storage, read> creatures: array<Creature>;
@group(0) @binding(2) var<storage, read_write> list: array<u32>;   // far or near creatures, then visible parts
@group(0) @binding(3) var<storage, read_write> args: array<atomic<u32>>;

@compute @workgroup_size(1)
fn reset() {
  for (var i = 0u; i < 3u; i++) {
    atomicStore(&args[i * 4u], 6u);
    atomicStore(&args[i * 4u + 1u], 0u);
    atomicStore(&args[i * 4u + 2u], 0u);
    atomicStore(&args[i * 4u + 3u], 0u);
  }
}
@compute @workgroup_size(64)
fn cull(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= C.creatures) { return; }
  let k = creatures[id.x];
  let half = C.screen * 0.5 / C.zoom + k.radius * 3.0 + 1.0;
  if (any(abs(k.c - C.center) > half)) { return; }
  if (C.zoom < 1.6) {
    list[atomicAdd(&args[1], 1u)] = id.x;
  } else {
    list[atomicAdd(&args[5], 1u)] = id.x;
    let b = atomicAdd(&args[9], k.count);
    for (var j = 0u; j < k.count; j++) { list[C.creatures + b + j] = k.start + j; }
  }
}
