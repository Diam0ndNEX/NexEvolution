// The water as it is drawn. It glides after the real water like the cells do, so that what a cell lets go
// spreads as a soft cloud in fast-forward instead of flashing up. The world itself knows nothing about it.
@group(0) @binding(0) var<uniform> C: Camera;
@group(0) @binding(1) var<storage, read> water: array<i32>;
@group(0) @binding(2) var<storage, read_write> sea: array<Sea>;

fn part(have: i32, half: f32) -> f32 { let h = f32(max(have, 0)); return h / (h + half); }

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
  // From little to much, in the order of MAPS in watch.rs.
  var heat = 0.0;
  switch (C.map) {
    case 1u: { heat = part(water[a + SUGAR] + water[a + DEBRIS_C], 90.0); }
    case 2u: { heat = clamp((f32(water[a + OXYGEN]) - 100.0) / 700.0, 0.0, 1.0); }
    case 4u: { heat = clamp((f32(water[a + HEAT]) / 1000.0 - 0.5) / 1.1, 0.0, 1.0); }
    case 5u: { heat = part(water[a + NITROGEN], 90.0); }
    case 6u: { heat = part(water[a + SCENT_PLANT], 90.0); }
    case 7u: { heat = part(water[a + SCENT_GRAZER], 50.0); }
    case 8u: { heat = part(water[a + SCENT_HUNTER], 50.0); }
    case 9u: { heat = clamp((f32(water[a + CO2]) - 100.0) / 900.0, 0.0, 1.0); }
    case 10u: { heat = part(water[a + IRON], 8.0); }
    case 11u: { heat = part(water[a + SULFIDE], 100.0); }
    case 12u: { heat = part(bitcast<i32>(bitcast<u32>(water[a + VIRUS]) & 0xffffu), 60.0); }
    default: {}
  }
  s.heat = mix(s.heat, heat, C.ease);
  sea[i] = s;
}
