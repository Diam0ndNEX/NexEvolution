// The water as it is drawn. It glides after the real water like the cells do, so that what a cell lets go
// spreads as a soft cloud in fast-forward instead of flashing up. The world itself knows nothing about it.
@group(0) @binding(0) var<uniform> C: Camera;
@group(0) @binding(1) var<storage, read> water: array<i32>;
@group(0) @binding(2) var<storage, read_write> sea: array<Sea>;
@group(0) @binding(3) var<storage, read> ground: array<u32>;

// Oxygen, carbon dioxide and methane in the air. 1 is as much as in a green world, and for methane very much.
fn air_now() -> vec3f {
  let n = C.water_w * C.water_h;
  let at = air_start(n);
  return vec3f(vec3i(max(water[at + OXYGEN], 0), max(water[at + CO2], 0), max(water[at + 3u], 0))) / (vec3f(64.0, 9.5, 20.0) * f32(n));
}
// The last row, see `Sea`: what the sky needs to know.
fn above(x: u32) {
  let n = C.water_w * C.water_h;
  if (x == C.water_w) {
    let now = air_now();
    let old = sea[n + x];
    // `half` says whether it was filled yet.
    let next = select(now, mix(vec3f(old.shown, old.heat), now, C.ease), old.half.x > 0.0);
    sea[n + x] = Sea(vec2f(1.0), next.xy, next.z, 0.0, 0.0, 0.0);
  }
  if (x >= C.water_w) { return; }
  var deep = 0u;
  while (deep < C.water_h && rock_of(ground[deep * C.water_w + x]) > 0.0) { deep++; }
  let old = sea[n + x];
  var icy = select(0.0, 1.0, area_of(ground[x]) == AREA_ICE);
  if (deep > 0u && icy == 0.0) {
    // Rock that reaches the surface is the foot of an island. It rises with every step from its shore.
    var far = 1u;
    let w = C.water_w;
    while (far < 60u && rock_of(ground[(x + far) % w]) > 0.0 && rock_of(ground[(x + w - far) % w]) > 0.0) { far++; }
    icy = -min(pow(f32(far), 0.85) * 1.1, 0.08 * C.world.y);
  }
  let now = vec2f(f32(deep) * 2.0, select(old.pad, icy, deep > 0u));
  let next = select(now, mix(vec2f(old.heat, old.pad), now, C.ease), old.half.x > 0.0);
  sea[n + x] = Sea(vec2f(1.0), vec2f(1.0), next.x, next.y, 0.0, 0.0);
}

fn part(have: i32, half: f32) -> f32 { let h = f32(max(have, 0)); return h / (h + half); }

@compute @workgroup_size(64)
fn flow(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) groups: vec3u) {
  // A row at a time, because one direction alone can't count all patches of a big world. Only the rows in view are done, and
  // after them the one for the sky.
  if (id.y == groups.y - 1u) { above(id.x); return; }
  let y = id.y + u32(C.more.w);
  if (id.x >= C.water_w || y >= C.water_h) { return; }
  let i = y * C.water_w + id.x;
  let a = water_start(i, C.water_w, C.water_h, C.water_code);
  // How clear it looks is what glides, not the amount: a heap of matter would light up at once.
  let now = 60.0 / (60.0 + max(vec2f(f32(water[a + SUGAR]), f32(water[a + DEBRIS_C])), vec2f(0.0)));
  var s = sea[i];
  let first = s.shown.x == 0.0;
  if (first) { s = Sea(now, now, 0.0, 0.0, 0.0, 0.0); }
  let glide = select(C.ease, 1.0, first);
  // Two steps, so that a change neither starts nor ends suddenly.
  s.half = mix(s.half, now, C.ease);
  s.shown = mix(s.shown, s.half, C.ease);
  // From little to much, in the order of MAPS in watch.rs.
  var heat = 0.0;
  switch (C.map) {
    case 1u: { heat = part(water[a + SUGAR] + water[a + DEBRIS_C], 90.0); }
    case 2u: { heat = clamp((f32(water[a + OXYGEN]) - 100.0) / 700.0, 0.0, 1.0); }
    case 4u: { heat = clamp(f32(water[a + HEAT]) / 2000.0, 0.0, 1.0); }
    case 5u: { heat = part(water[a + NITROGEN], 90.0); }
    case 6u: { heat = part(water[a + SCENT_PLANT], 90.0); }
    case 7u: { heat = part(water[a + SCENT_GRAZER], 50.0); }
    case 8u: { heat = part(water[a + SCENT_HUNTER], 50.0); }
    case 9u: { heat = clamp((f32(water[a + CO2]) - 100.0) / 900.0, 0.0, 1.0); }
    case 10u: { heat = part(water[a + IRON], 8.0); }
    case 11u: { heat = part(water[a + SULFIDE], 100.0); }
    case 12u: { heat = part(bitcast<i32>(bitcast<u32>(water[a + VIRUS]) & 0xffffu), 60.0); }
    case 13u: {
      let w = bitcast<u32>(water[a + WAYS]);
      let out = vec4f(vec4u(w, w >> 6u, w >> 12u, w >> 18u) & vec4u(63u)) / 63.0;
      heat = out.y - out.x;
      s.pad = mix(s.pad, out.w - out.z, glide);
    }
    case 15u: { heat = clamp((f32(water[a + SALT]) * (1.0 + C.sky.w) - 200.0) / 600.0, 0.0, 1.0); }
    case 16u: { heat = clamp((f32(water[a + CO2]) - 0.5 * f32(min(water[a + CHALK], 400))) / 1000.0, 0.0, 1.0); }
    case 17u: { heat = part(water[a + PHOSPHATE], 20.0); }
    case 18u: { heat = part(water[a + NITRATE], 20.0); }
    case 19u: { heat = part(water[a + METHANE], 12.0); }
    case 20u: { heat = part(water[a + RUST], 12.0); }
    case 21u: { heat = part(water[a + CHALK], 40.0); }
    case 22u: { heat = part(water[a + BROTH], 60.0); }
    case 23u: {
      // The same as `burns` in life.wgsl.
      let ozone = clamp(2.4 - 1.4 * sqrt(air_now().x), 0.8, 2.2);
      heat = clamp(ultraviolet(f32(id.y) / f32(C.water_h) * C.more.x, C.day) * ozone * shade_of(ground[i]) / (1.0 + f32(max(water[a + RUST], 0)) / 12.0), 0.0, 1.0);
    }
    case 24u: { heat = part(water[a + DEBRIS_C] + water[a + FIBER], 60.0); }
    case 25u: { heat = part(water[a + POTASSIUM], 30.0); }
    case 26u: { heat = part(water[a + SILICA], 15.0); }
    case 27u: { heat = part(water[a + ALARM], 10.0); }
    case 29u: { heat = part(water[a + HYDROGEN], 30.0); }
    case 28u: { heat = clamp(0.5 * f32(id.y) / f32(C.water_h) * C.more.x, 0.0, 1.0); }
    default: {
      // Without a map: what colors the water. Green plants, and in the other number milky chalk (above 0) or red rust (below 0).
      heat = part(water[a + SCENT_PLANT], 90.0);
      s.pad = mix(s.pad, part(water[a + CHALK], 90.0) - part(water[a + RUST], 25.0), glide);
    }
  }
  let germs = bitcast<u32>(water[a + VIRUS]);
  s.germs = mix(s.germs, part(i32(germs & 0xffffu), 12.0), glide);
  if ((germs & 0xffffu) != 0u) { s.mark = f32(germs >> 16u) / f32(germs & 0xffffu); }
  s.heat = mix(s.heat, heat, glide);
  sea[i] = s;
}
