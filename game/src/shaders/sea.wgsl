// The water as it is drawn. It glides after the real water like the cells do, so that what a cell lets go
// spreads as a soft cloud in fast-forward instead of flashing up. The world itself knows nothing about it.
@group(0) @binding(0) var<uniform> C: Camera;
@group(0) @binding(1) var<storage, read> water: array<i32>;
@group(0) @binding(2) var<storage, read_write> sea: array<Sea>;

@compute @workgroup_size(64)
fn flow(@builtin(global_invocation_id) id: vec3u) {
  // A row at a time, because one direction alone can't count all patches of a big world.
  if (id.x >= C.water_w || id.y >= C.water_h) { return; }
  let i = id.y * C.water_w + id.x;
  let a = (C.water_offset + i) * CHANNELS;
  // How clear it looks is what glides, not the amount: a heap of matter would light up at once.
  let now = 60.0 / (60.0 + max(vec2f(f32(water[a + SUGAR]), f32(water[a + DEBRIS_C])), vec2f(0.0)));
  var s = sea[i];
  if (s.shown.x == 0.0) { s = Sea(now, now, 0.0, 0.0); }
  // Two steps, so that a change neither starts nor ends suddenly.
  s.half = mix(s.half, now, C.ease);
  s.shown = mix(s.shown, s.half, C.ease);
  let have = array<f32, 9>(0.0, f32(water[a + SUGAR] + water[a + DEBRIS_C]) / 90.0, 0.0, 0.0, 0.0, f32(water[a + NITROGEN]) / 90.0,
    f32(water[a + SCENT_PLANT]) / 90.0, f32(water[a + SCENT_GRAZER]) / 50.0, f32(water[a + SCENT_HUNTER]) / 50.0)[min(C.map, 8u)];
  var heat = max(have, 0.0) / (1.0 + max(have, 0.0));
  if (C.map == 2u) { heat = clamp((f32(water[a + OXYGEN]) - 100.0) / 700.0, 0.0, 1.0); }
  s.heat = mix(s.heat, heat, C.ease);
  sea[i] = s;
}
