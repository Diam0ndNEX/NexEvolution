@group(0) @binding(0) var<uniform> C: Camera;
@group(0) @binding(1) var<storage, read> cells: array<Cell>;
@group(0) @binding(2) var<storage, read> list: array<u32>;
@group(0) @binding(3) var<storage, read> sea: array<Sea>;
@group(0) @binding(4) var<storage, read> species: array<Species>;
@group(0) @binding(5) var<storage, read> ground: array<u32>;
@group(0) @binding(6) var<storage, read> parts: array<Part>;
@group(0) @binding(7) var<storage, read> tiles: array<vec4u>;
@group(0) @binding(8) var<storage, read> shown: array<Shown>;
// How the ground looks, see relief.wgsl: rounded rock, how much of it is around, daylight and brine. Then what lies where.
@group(0) @binding(11) var shape: texture_2d<f32>;
@group(0) @binding(12) var looks: texture_2d_array<f32>;
@group(0) @binding(13) var smooth_: sampler;
@group(0) @binding(14) var noise: texture_2d<f32>;
@group(0) @binding(15) var around_: sampler;

fn corner(v: u32) -> vec2f {
  return vec2f(f32((0x1au >> v) & 1u), f32((0x34u >> v) & 1u)) * 2.0 - 1.0;
}
fn clip(p: vec2f) -> vec4f {
  let q = (p - C.center) * C.zoom * 2.0 / C.screen;
  return vec4f(q.x, -q.y, 0.0, 1.0);
}
// ---- water ----
// Soft clouds from 0 to 1.
fn cloud(p: vec2f) -> f32 {
  let i = floor(p);
  return textureSampleLevel(noise, around_, (i + smoothstep(vec2f(0.0), vec2f(1.0), p - i) + 0.5) / 256.0, 0.0).x;
}
struct Bg { @builtin(position) clip: vec4f, @location(0) p: vec2f }
@vertex fn water_vs(@builtin(vertex_index) v: u32) -> Bg {
  let q = vec2f(f32((v << 1u) & 2u), f32(v & 2u)) * 2.0 - 1.0;
  return Bg(vec4f(q, 0.0, 1.0), C.center + vec2f(q.x, -q.y) * C.screen * 0.5 / C.zoom);
}
fn patch_id(x: i32, y: i32) -> u32 {
  let w = i32(C.water_w);
  return u32(clamp(y, 0, i32(C.water_h) - 1) * w + (x % w + w) % w);
}
fn shape_at(p: vec2f) -> vec4f { return textureSampleLevel(shape, smooth_, p / C.world, 0.0); }
fn looks_at(p: vec2f, layer: i32) -> vec4f { return textureSampleLevel(looks, smooth_, p / C.world, layer, 0.0); }
// Two layers of soft noise, turned against each other, so that no straight edges show.
fn mist(p: vec2f) -> f32 { return 0.62 * cloud(rot(0.6) * p) + 0.38 * cloud(rot(1.9) * p * 2.3 + 17.0); }
// Layers of stone that were laid down one after the other: each has its own thickness and shade, and all of them bend.
fn strata(p: vec2f) -> f32 {
  let bend = 9.0 * cloud(p * 0.013 + 5.0) + 2.5 * cloud(p * 0.06 + 9.0);
  return 0.65 * cloud(vec2f(p.x * 0.006, p.y * 0.16 + bend)) + 0.35 * cloud(vec2f(p.x * 0.012 + 30.0, p.y * 0.55 + 2.6 * bend));
}
// The dead giant: its color, and how much of it covers this place. First it is all flesh, and in the end only bones.
fn giant_at(p: vec2f, light: f32) -> vec4f {
  var q = vec2f(p.x - C.giant.x - C.world.x * round((p.x - C.giant.x) / C.world.x), p.y - C.giant.y + 6.0) / 36.0;
  if (abs(q.x) > 1.4 || abs(q.y) > 0.8) { return vec4f(0.0); }
  if (C.giant.w > 0.5) { q.x = -q.x; }
  let lean = 0.2 * (C.giant.w - 0.5);
  q = vec2f(q.x - q.y * lean, q.y + q.x * lean);
  // Head to the left, tail to the right. The back is rounder than the belly.
  let along = clamp(q.x, -1.0, 1.0);
  let bend = 0.06 * along * along;
  let y = q.y - bend;
  let half = 0.27 * sqrt(max(1.0 - along * along, 0.0)) * (1.0 - 0.72 * smoothstep(-0.25, 0.95, along)) * select(1.0, 0.8, y > 0.0);
  let px = 1.0 / (36.0 * C.zoom);
  var body = smoothstep(px, -px, abs(y) - half) * f32(abs(q.x) < 1.0);
  // The fluke of its tail.
  let far = q.x - 0.84;
  body = max(body, smoothstep(px, -px, abs(abs(y) - 0.55 * far) - 0.05 * (1.0 - far * 2.0)) * f32(far > 0.0 && far < 0.42));
  let left = C.giant.z;
  let lumps = cloud(p * 0.35) * 0.6 + cloud(p * 1.1 + 5.0) * 0.4;
  let flesh = body * smoothstep(-0.05, 0.12, left * 1.15 - lumps * 0.95 + 0.05);
  let skin = mix(vec3f(0.045, 0.05, 0.062), vec3f(0.11, 0.105, 0.1), smoothstep(-0.04, 0.14, y)) * (0.7 + 0.6 * lumps) + vec3f(0.05, 0.012, 0.012) * (1.0 - left);
  // Its spine, its ribs, its skull and the hole of an eye.
  let spine = smoothstep(0.022 + px, 0.022, abs(y + 0.03) - 0.008 * sin(along * 60.0)) * f32(along > -0.6 && along < 1.0);
  let rib = smoothstep(0.16 + px * 13.0, 0.16, abs(fract((q.x + 0.35 * abs(y)) * 13.0) - 0.5)) * f32(along > -0.5 && along < 0.42 && abs(y) < half * 0.94);
  let skull = smoothstep(0.02, -0.02, length(vec2f((q.x + 0.76) / 1.6, y)) - 0.13) * (1.0 - smoothstep(0.045 + px, 0.045, length(vec2f(q.x + 0.68, y + 0.04))));
  let bone = max(max(spine, rib), skull);
  let c = mix(skin, vec3f(0.17, 0.165, 0.14) * (0.75 + 0.4 * lumps), bone * (1.0 - 0.92 * flesh));
  return vec4f(c * (0.35 + 1.2 * light), max(flesh * 0.96, bone * smoothstep(0.0, 0.03, left)));
}
// Dark for little, bright for much. The same colours as HEAT in watch.rs.
fn heat_color(v: f32) -> vec3f {
  let k = clamp(v, 0.0, 1.0) * 4.0;
  var c = mix(vec3f(0.002, 0.003, 0.016), vec3f(0.045, 0.012, 0.11), clamp(k, 0.0, 1.0));
  c = mix(c, vec3f(0.26, 0.03, 0.10), clamp(k - 1.0, 0.0, 1.0));
  c = mix(c, vec3f(0.55, 0.16, 0.02), clamp(k - 2.0, 0.0, 1.0));
  return mix(c, vec3f(0.62, 0.52, 0.14), clamp(k - 3.0, 0.0, 1.0));
}
fn heat_at(x: i32, y: i32) -> f32 { return sea[patch_id(x, y)].heat; }
// What the chosen map shows in the air, where that says anything: how much, and whether it blows.
fn air_map(p: vec2f) -> vec2f {
  let gases = sea[C.water_w * C.water_h + C.water_w];
  let high = -p.y / (0.3 * C.world.y);
  let thin = exp(-1.4 * high);
  switch (C.map) {
    case 2u: { return vec2f(0.75 * min(gases.shown.x, 1.3) * thin, 0.0); }
    // It gets colder the higher one goes.
    case 4u: {
      // The air takes its warmth from a wide stretch of water. Over ice and rock it is cold.
      let f = p.x * 0.5 / 6.0;
      var sum = vec2f(0.0001, 0.0);
      for (var k = -5; k <= 5; k++) {
        let at = floor(f) + f32(k);
        let warm = max(heat_at(i32(at) * 6, 0), 0.14);
        let near = max(1.0 - abs(at - f) / 5.0, 0.0);
        sum += vec2f(near, near * warm);
      }
      return vec2f(clamp(sum.y / sum.x - 0.75 * high, 0.0, 1.0), 0.0);
    }
    case 9u: { return vec2f(0.6 * min(gases.shown.y, 1.6) * thin, 0.0); }
    case 14u: { return vec2f(0.0, 1.0); }
    case 19u: { return vec2f(gases.heat / (gases.heat + 0.5) * thin, 0.0); }
    case 23u: { return vec2f(clamp((C.day - 0.6) * clamp(2.4 - 1.4 * sqrt(gases.shown.x), 0.8, 2.2) + 0.5 * high * C.day, 0.0, 1.0), 0.0); }
    default: { return vec2f(-1.0, 0.0); }
  }
}
// Which way the water or the wind runs, for the maps that show it.
fn stream(p: vec2f) -> vec2f {
  if (p.y < 0.0) {
    let high = -p.y / (0.3 * C.world.y);
    let x = p.x + 60.0 * high;
    return vec2f(wind_over(x, C.world, C.wind, C.wind_at) * (1.0 + 0.7 * high), 0.18 * sin(p.x / C.world.x * 6.2831853 * 5.0 + high * 7.0 + C.time * 0.2) * C.wind) * 0.75;
  }
  let f = p * 0.5 - 0.5;
  let i = vec2i(floor(f)); let t = fract(f);
  let a = sea[patch_id(i.x, i.y)]; let b = sea[patch_id(i.x + 1, i.y)]; let c = sea[patch_id(i.x, i.y + 1)]; let d = sea[patch_id(i.x + 1, i.y + 1)];
  return mix(mix(vec2f(a.heat, a.pad), vec2f(b.heat, b.pad), t.x), mix(vec2f(c.heat, c.pad), vec2f(d.heat, d.pad), t.x), t.y) * 1.6;
}
// Small arrows that glide along with it: how bright this pixel is.
fn arrows(p: vec2f) -> f32 {
  // They stay about as large on the screen, whatever the zoom.
  let size = 30.0 * exp2(ceil(log2(max(1.3 / C.zoom, 0.0001))));
  let n = max(round(C.world.x / size), 4.0);
  let step_ = vec2f(C.world.x / n, size);
  let row = floor(p.y / size);
  let q = vec2f(p.x / step_.x + 0.5 * (row - 2.0 * floor(row * 0.5)), p.y / size);
  let mid = (floor(q) + 0.5 - vec2f(0.5 * (row - 2.0 * floor(row * 0.5)), 0.0)) * step_;
  if (p.y >= 0.0 && C.map == 14u) { return 0.0; }
  let way = stream(mid);
  let fast = length(way);
  if (fast < 0.02) { return 0.0; }
  let u = way / fast;
  let go = fract(C.time * (0.15 + 0.35 * min(fast, 1.5)) + rnd(pcg(u32(i32(floor(q.x)) + 9000) * 31u + u32(i32(row) + 9000))));
  var v = (p - mid) / size;
  v = vec2f(dot(v, u), dot(v, vec2f(-u.y, u.x))) - vec2f((go - 0.5) * 0.5, 0.0);
  let long = 0.12 + 0.2 * min(fast, 1.0);
  let wide = 1.2 / (size * C.zoom);
  let shaft = smoothstep(0.022 + wide, 0.022, abs(v.y)) * smoothstep(-long - wide, -long, v.x) * smoothstep(long, long - wide, v.x) * smoothstep(-long, long, v.x);
  let head = smoothstep(wide, 0.0, abs(v.y) - 0.45 * (long + 0.1 - v.x)) * smoothstep(long - 0.07 - wide, long - 0.07, v.x) * smoothstep(long + 0.1, long + 0.1 - wide, v.x);
  return max(shaft, head) * sin(3.1415927 * go) * (0.35 + 0.65 * min(fast, 1.0));
}
// How thick the viruses are here, and which skin they fit.
fn germs_at(p: vec2f) -> vec3f {
  let f = p * 0.5 - 0.5;
  let i = vec2i(floor(f)); let t = fract(f);
  let a = sea[patch_id(i.x, i.y)]; let b = sea[patch_id(i.x + 1, i.y)]; let c = sea[patch_id(i.x, i.y + 1)]; let d = sea[patch_id(i.x + 1, i.y + 1)];
  let nearest = select(select(a.mark, b.mark, t.x > 0.5), select(c.mark, d.mark, t.x > 0.5), t.y > 0.5);
  let thick = mix(mix(a.germs, b.germs, t.x), mix(c.germs, d.germs, t.x), t.y);
  // The last number is the mean of all four, so that a veil has no edges.
  let mean = mix(mix(a.germs * a.mark, b.germs * b.mark, t.x), mix(c.germs * c.mark, d.germs * d.mark, t.x), t.y) / max(thick, 0.0001);
  return vec3f(thick, nearest, mean);
}
// The drawn water between four patches: how much sugar and dead matter show, from 0 to 1, then the two numbers of the map.
fn sea_at(p: vec2f) -> vec4f {
  let f = p * 0.5 - 0.5;
  let i = vec2i(floor(f)); let t = smoothstep(vec2f(0.0), vec2f(1.0), fract(f));
  let a = sea[patch_id(i.x, i.y)]; let b = sea[patch_id(i.x + 1, i.y)]; let c = sea[patch_id(i.x, i.y + 1)]; let d = sea[patch_id(i.x + 1, i.y + 1)];
  return mix(mix(vec4f(1.0 - a.shown, a.heat, a.pad), vec4f(1.0 - b.shown, b.heat, b.pad), t.x), mix(vec4f(1.0 - c.shown, c.heat, c.pad), vec4f(1.0 - d.shown, d.heat, d.pad), t.x), t.y);
}
// Round holes in crumbly rock, some large and some small: how far this place is from the edge of the nearest (x, below 0
// inside), and whether it lies on its lower side (y).
fn pits(p: vec2f) -> vec2f {
  let i = vec2i(floor(p));
  var best = vec2f(9.0, 0.0);
  for (var k = 0; k < 9; k++) {
    let c = i + vec2i(k % 3 - 1, k / 3 - 1);
    let h = pcg(u32(c.x + 40000) * 7919u + u32(c.y + 40000));
    let v = p - vec2f(c) - 0.5 - (vec2f(rnd(h), rnd(h + 1u)) - 0.5) * 0.7;
    let d = length(v * vec2f(0.85, 1.1)) - (0.12 + 0.34 * rnd(h + 2u) * rnd(h + 2u));
    if (d < best.x) { best = vec2f(d, clamp(v.y * 4.0, 0.0, 1.0)); }
  }
  return best;
}
// Tiny things that drift in the water, nearer and further away than the cells. They keep their size on the screen.
fn drifting(p: vec2f, layer: f32) -> f32 {
  let size = 34.0 * exp2(ceil(log2(max(1.0 / C.zoom, 0.0001)))) * (1.0 + 0.6 * layer);
  // Further away they move less when the view does.
  let q = (p - C.center * (0.25 + 0.2 * layer) + vec2f(0.35 * sin(C.time * 0.21 + layer), 0.5 * C.time * (0.4 + 0.3 * layer))) / size + 311.0 * layer;
  let i = vec2i(floor(q));
  let h = pcg(u32(i.x + 90000) * 7919u + u32(i.y + 90000));
  let v = fract(q) - 0.5 - (vec2f(rnd(h), rnd(h + 1u)) - 0.5) * 0.8;
  let d = length(v) * size * C.zoom;
  let r = 0.7 + 1.3 * rnd(h + 2u) * rnd(h + 3u);
  return (exp(-d * d / (r * r)) + 0.12 * exp(-d * d / (r * r * 14.0))) * (0.3 + 0.7 * rnd(h + 4u)) * (0.75 + 0.25 * sin(C.time * 0.8 + 6.28 * rnd(h + 5u)));
}
// Hills of rock far behind, in the haze: they move only half as much as the view, which makes the sea look deep.
fn hills(p: vec2f, far: f32) -> f32 {
  let k = 6.2831853 / (0.5 * C.world.x);
  let x = (p.x - 0.5 * C.center.x) * k + far * 2.1;
  let y = (p.y - 0.25 * (C.center.y - 0.5 * C.world.y)) / C.world.y;
  let top = 0.62 + 0.12 * far + 0.09 * sin(3.0 * x + 1.0) + 0.06 * sin(7.0 * x + 2.0 * far) + 0.018 * sin(13.0 * x + 4.0) + 0.004 * sin(31.0 * x + far);
  return smoothstep(top - 0.012, top + 0.03, y);
}
@fragment fn water_fs(in: Bg) -> @location(0) vec4f {
  var uv = in.p / C.world;
  // Above the surface: sky, and in front of it waves and whatever floats on the water.
  var air = vec3f(0.0); var open = 0.0; var under = 1000.0; var land = vec2f(0.0);
  if (uv.y < 0.0) {
    land = column(in.p.x);
    under = shore(in.p.x, land) + in.p.y;
    open = 1.0 - smoothstep(-0.7, 0.7, under * C.zoom);
    if (open > 0.0) {
      air = sky(in.p) * select(1.0, 0.3, C.map > 0u);
      if (C.map > 0u) {
        let v = air_map(in.p);
        if (v.y > 0.0) { air = air * 0.6 + heat_color(0.85 * length(stream(in.p))) * 0.42 + vec3f(0.5, 0.75, 0.8) * arrows(in.p); }
        else if (v.x >= 0.0) { air = air * 0.6 + heat_color(v.x) * 0.42; }
      }
    }
    if (open >= 1.0) { return vec4f(air, 1.0); }
    uv.y = 0.0;
  }
  if (uv.y > 1.0) { return vec4f(0.004, 0.0035, 0.004, 1.0); }
  let f = uv * vec2f(f32(C.water_w), f32(C.water_h)) - 0.5;
  let place = uv * C.world;
  let seen_ = sea_at(place);
  let w = seen_.xy;
  let e = shape_at(place);
  let px = 1.0 / C.zoom;
  // The rock is rounded, and rough where one looks closely.
  let near_rock = e.x > 0.02 && e.x < 0.98;
  var rough = 0.0;
  if (near_rock) {
    rough = (cloud(in.p * 0.42 + 3.0) - 0.5) * 0.26 + (cloud(in.p * 1.3 + 8.0) - 0.5) * 0.12 * smoothstep(1.5, 5.0, C.zoom) + (cloud(in.p * 4.1) - 0.5) * 0.06 * smoothstep(5.0, 14.0, C.zoom);
  }
  let body = e.x + rough;
  let cover = smoothstep(-1.0, 1.0, (body - 0.46) / clamp(0.2 * px, 0.012, 0.25));
  // At night only a little moonlight is left, and the sea turns a deeper blue.
  let bright = clamp(0.16 + 0.74 * C.day, 0.0, 1.45);
  let sun = exp(-2.2 * uv.y) * bright;
  var c = mix(vec3f(0.0011, 0.0045, 0.0165), vec3f(0.002, 0.02, 0.038), sun);
  // Other suns and other air color the light in the water.
  let tint = array(vec3f(1.0), vec3f(0.75, 1.0, 1.25), vec3f(1.5, 0.95, 0.5), vec3f(2.6, 0.62, 0.62), vec3f(1.3, 1.1, 0.95), vec3f(1.8, 0.85, 0.6), vec3f(0.7, 1.25, 1.0))[u32(C.more.y)];
  c *= mix(vec3f(1.0), tint, min(sun * 1.5, 1.0));
  // Haze far away, with hills in it. It is lighter near the surface.
  if (cover < 1.0) {
    let haze = vec3f(0.004, 0.017, 0.032) * tint * (0.3 + sun);
    c = mix(c, haze * 0.95, 0.75 * hills(in.p, 0.0));
    c = mix(c, haze * 0.28, 0.8 * hills(in.p, 1.0));
    // Beams of light, wide and narrow ones. Whole waves around the world, so nothing jumps at the seam.
    let slant = uv.x * 6.2831853 + uv.y * 0.7;
    let sway = 0.35 * sin(slant * 3.0 + C.time * 0.05);
    let wide = pow(0.5 + 0.5 * sin(slant * 5.0 + C.time * 0.12 + sway), 5.0) + 0.6 * pow(0.5 + 0.5 * sin(slant * 11.0 - C.time * 0.09), 6.0);
    let fine = pow(0.5 + 0.5 * sin(slant * 37.0 + C.time * 0.21 + 3.0 * sway), 3.0) * (0.5 + 0.5 * sin(slant * 23.0 - C.time * 0.16));
    // Under a roof of rock there are none.
    let clear_ = smoothstep(0.25, 0.95, e.z);
    c += vec3f(0.0055, 0.021, 0.026) * tint * (wide + 0.55 * max(fine, 0.0) * exp(-3.0 * uv.y)) * sun * sun / max(bright, 1.0) * clear_;
    // Right under the surface the light is strongest.
    c += vec3f(0.006, 0.03, 0.036) * tint * bright * exp(-uv.y * C.world.y / 26.0) * e.z;
  }
  // In a drought the sea turns pale and milky with salt, and white crystals glitter below its surface.
  if (C.sky.w > 0.02) {
    let brine = min(C.sky.w, 2.0) * exp(-4.0 * uv.y);
    c = mix(c, vec3f(0.085, 0.088, 0.07) * (0.15 + 0.85 * bright), 0.45 * brine);
    c += vec3f(0.5, 0.48, 0.42) * smoothstep(0.72, 0.9, cloud(in.p * 0.9 + vec2f(C.time * 0.15, -C.time * 0.1))) * brine * 0.12 * (0.2 + 0.8 * bright) * smoothstep(1.5, 5.0, C.zoom);
  }
  if (C.food == 0u) {
    c += vec3f(0.02, 0.015, 0.003) * w.y;
    c += vec3f(0.0, 0.014, 0.012) * w.x;
  }
  // What is in the water gives it a color: a bloom turns it green, rust red, and chalk milky.
  if (C.map == 0u) {
    let v = seen_.zw;
    let soft = 0.7 + 0.6 * cloud(in.p * 0.05 + vec2f(C.time * 0.03, 0.0));
    c = mix(c, vec3f(0.004, 0.034, 0.012) * (0.12 + sun), 0.75 * smoothstep(0.35, 0.95, v.x * soft));
    c = mix(c, vec3f(0.05, 0.014, 0.006) * (0.15 + sun), 0.8 * smoothstep(0.12, 0.8, -v.y * soft));
    c = mix(c, vec3f(0.04, 0.075, 0.08) * (0.12 + sun), 0.8 * smoothstep(0.12, 0.8, v.y * soft));
  }
  c *= (0.25 + 0.75 * e.z) * (1.0 - 0.45 * smoothstep(0.1, 0.7, e.y));
  // Hot vents shimmer. Their clouds billow, so they have no straight edges.
  let warp = vec2f(mist(vec2f(in.p.x * 0.07, in.p.y * 0.05 + C.time * 0.25)), mist(vec2f(in.p.x * 0.07 + 40.0, in.p.y * 0.05 + C.time * 0.25))) - 0.5;
  let cave = looks_at(place + warp * vec2f(16.0, 9.0), 0);
  let heat = cave.xy;
  if (heat.x + heat.y > 0.004) {
    let rising = vec2f(in.p.x * 0.3, in.p.y * 0.13 + C.time * 0.7) + 1.5 * warp;
    let shimmer = 0.25 + 1.0 * cloud(rising + cloud(rising * 2.1)) * (0.5 + 0.8 * cloud(rising * 3.0));
    let soft = heat * smoothstep(vec2f(0.0), vec2f(0.12), heat);
    c += (vec3f(0.16, 0.045, 0.012) * soft.x + vec3f(0.06, 0.082, 0.095) * soft.y) * shimmer;
    // Close to a hot opening the rock itself glows, and sparks fly up.
    if (heat.x > 0.4) {
      let hot = smoothstep(0.4, 0.9, heat.x);
      let row = floor(in.p.y * 0.5 + C.time * 5.0);
      let q = vec2f(in.p.x * 0.9 + 7.0 * rnd(pcg(u32(i32(row) + 90000))), in.p.y * 0.5 + C.time * 5.0);
      let ember = smoothstep(0.35, 0.0, length(fract(q) - vec2f(0.5) - 0.3 * vec2f(sin(C.time * 2.0 + floor(q.y)), 0.0))) * f32(rnd(pcg(u32(i32(floor(q.x)) + 9000) * 31u + u32(i32(floor(q.y)) + 90000))) > 0.86);
      c += vec3f(0.42, 0.1, 0.015) * hot * hot * (0.7 + 0.3 * shimmer) + vec3f(1.0, 0.45, 0.1) * ember * hot;
    }
  }
  let plain_cave = looks_at(place, 0);
  let lamp = plain_cave.z;
  let extra = looks_at(place, 2);
  // Water next to working ore shines blue, as in the pool of a reactor.
  if (extra.w > 0.004) { c += vec3f(0.004, 0.045, 0.1) * C.reactor * extra.w * (0.7 + 0.5 * cloud(in.p * 0.15 + vec2f(0.0, C.time * 0.3))); }
  // An icicle of brine: a white crust around a thin stream.
  let icicle = plain_cave.w;
  if (icicle > 0.02) { c = mix(c, vec3f(0.16, 0.26, 0.3) * (0.35 + 0.5 * bright) * (0.7 + 0.5 * cloud(in.p * vec2f(1.6, 0.35))), smoothstep(0.25, 0.6, icicle)); }
  // Events that fill a place: heat glows red, cold water is pale and still, gas bubbles up, sulfide clouds the water,
  // and around a whirlpool the water runs in long arms.
  var fizz = 0.0;
  for (var i = 0u; i < ZONES; i++) {
    let zone = C.zones[i];
    if (zone.z <= 0.0) { continue; }
    let off = vec2f(in.p.x - zone.x - C.world.x * round((in.p.x - zone.x) / C.world.x), in.p.y - zone.y) / zone.z;
    let near = exp(-dot(off, off));
    let brew = C.brews[i];
    // A floating meadow: dusk below it, and brown, tangled branches with little gas balls that hang from the surface.
    if (brew.z < 0.0 && abs(off.x) < 2.0) {
      let cover = min(-brew.z, 1.0) * exp(-off.x * off.x * off.x * off.x);
      c *= 1.0 - 0.6 * cover;
      let wave = in.p + vec2f(0.7 * sin(in.p.y * 0.5 + C.time * 0.8), 0.0);
      let hang = (5.0 + 20.0 * cloud(vec2f(in.p.x * 0.12, 3.0))) * cover;
      let twigs = cloud(wave * vec2f(0.9, 0.35)) + 0.5 * cloud(wave * vec2f(2.3, 1.1) + 7.0);
      let there = smoothstep(0.62, 0.78, twigs + 0.35 * (1.0 - in.p.y / max(hang, 0.1))) * smoothstep(hang, hang * 0.7, in.p.y) * smoothstep(0.05, 0.3, cover);
      c = mix(c, vec3f(0.12, 0.08, 0.018) * (0.25 + 0.8 * sun) * (0.5 + 0.8 * twigs), 0.95 * there);
      let ball = fract(wave * 0.55) - 0.5;
      c += vec3f(0.2, 0.13, 0.03) * (0.2 + sun) * there * smoothstep(0.24, 0.12, length(ball)) * f32(rnd(pcg(u32(i32(floor(wave.x * 0.55)) + 9000) * 7919u + u32(i32(floor(wave.y * 0.55)) + 900))) > 0.6);
    }
    if (near < 0.02) { continue; }
    let haze = cloud(in.p * 0.06 + vec2f(C.time * 0.05, C.time * 0.12)) * 0.6 + 0.6;
    c += (vec3f(0.16, 0.065, 0.014) * max(brew.x, 0.0) + vec3f(0.03, 0.1, 0.17) * max(-brew.x, 0.0)) * near * haze;
    c = mix(c, vec3f(0.03, 0.036, 0.022) * (0.4 + sun), 0.75 * clamp(brew.z * near * haze, 0.0, 1.0));
    fizz = max(fizz, max(brew.y, -1.4 * brew.y) * near);
    // Choking water is grey and dull.
    c = mix(c, vec3f(0.035, 0.042, 0.046) * (0.35 + sun), 0.55 * clamp(-0.6 * brew.y * near * haze, 0.0, 1.0));
    if (zone.w != 0.0) {
      let r = length(off);
      let arm = sin(atan2(off.y, off.x) * 3.0 + sign(zone.w) * (r * 7.0 - C.time * 1.3) + 1.5 * cloud(in.p * 0.08));
      c += vec3f(0.03, 0.12, 0.14) * smoothstep(0.2, 1.0, arm) * near * smoothstep(0.03, 0.25, r) * min(abs(zone.w) / 14.0, 1.3);
      c *= 1.0 - 0.45 * near * min(abs(zone.w) / 14.0, 1.0);
    }
  }
  // A landslide drags a cloud of mud along.
  if (C.slide.z > 0.01) {
    let off = vec2f(in.p.x - C.slide.x - C.world.x * round((in.p.x - C.slide.x) / C.world.x), in.p.y - C.slide.y) / C.slide.w;
    let puff = cloud(in.p * 0.09 + vec2f(0.0, -C.time * 1.5)) * 0.6 + cloud(in.p * 0.25 + vec2f(3.0, -C.time * 2.2)) * 0.4;
    c = mix(c, vec3f(0.03, 0.019, 0.011) * (0.6 + sun), C.slide.z * clamp(1.5 * exp(-0.6 * dot(off, off)) * (0.35 + puff) - 0.15, 0.0, 0.92));
  }
  // Bubbles of methane from a cold seep, larger near the surface.
  // They thin out towards the sides and the top.
  let gas = max(extra.z, min(fizz, 1.0));
  if (gas > 0.01) {
    let size = 0.55;
    let q = vec2f(in.p.x + 0.8 * sin(in.p.y * 0.35 + C.time), in.p.y + C.time * 5.0) * size;
    let h = pcg(u32(i32(floor(q.x)) + 9000) * 7919u + u32(i32(floor(q.y)) + 90000));
    let r = 0.1 + 0.2 * rnd(h);
    let d = length(fract(q) - 0.5 - (vec2f(rnd(h + 1u), rnd(h + 2u)) - 0.5) * 0.4);
    let px = size / C.zoom;
    let there = smoothstep(0.0, 0.35, gas) * gas * f32(rnd(h + 3u) > 1.0 - 0.6 * gas);
    c += there * (vec3f(0.1, 0.16, 0.17) * smoothstep(0.05 + px, 0.02, abs(d - r)) + vec3f(0.012, 0.022, 0.025) * smoothstep(r + px, r, d));
    c += vec3f(0.006, 0.014, 0.016) * gas * gas * gas;
  }
  // Kelp: long stalks that sway together, with leaves in turns and a gas ball at the foot of each.
  let forest = looks_at(place, 3).y;
  if (forest > 0.02) {
    c *= 1.0 - 0.25 * forest;
    for (var k = 0; k < 2; k++) {
      let near_ = f32(k);
      let gap = 15.0 - 3.0 * near_;
      let sway = (1.0 - uv.y) * (3.0 + 2.0 * near_) * sin(C.time * 0.35 + in.p.x * 0.012 + in.p.y * 0.018 + near_ * 2.0) + 2.2 * sin(in.p.y * 0.05 + near_ * 4.0);
      let q = in.p.x + sway + near_ * 5.0;
      let column_ = floor(q / gap);
      let h = pcg(u32(i32(column_) + 90000) * 31u + u32(k));
      let off = q - (column_ + 0.3 + 0.4 * rnd(h)) * gap;
      let step_ = 4.4 + 1.6 * rnd(h + 1u);
      let turn = in.p.y / step_ + rnd(h + 2u) * 7.0;
      let side = select(-1.0, 1.0, (i32(floor(turn)) & 1) == 0);
      let along = off * side;
      // Each leaf hangs a little, is broad in its middle, and has a wavy edge.
      let across_ = (fract(turn) - 0.45) * step_ - 0.3 * along - 0.18 * sin(along * 1.7 + C.time * 0.8 + f32(h & 7u));
      let long = 6.5 + 2.5 * rnd(h + 3u);
      let t = clamp(along / long, 0.0, 1.0);
      let leaf = smoothstep(px, -px, abs(across_) - 2.1 * sqrt(t) * (1.0 - t)) * step(0.0, along) * step(along, long);
      let stalk = smoothstep(px, -px, abs(off) - 0.22);
      let ball = smoothstep(px, -px, length(vec2f(along - 0.45, across_)) - 0.36);
      // A leaf is there as a whole, or not at all. What counts is the place where it is rooted.
      let root = looks_at(vec2f(place.x - off, place.y - across_), 3).y;
      let there = smoothstep(0.38, 0.42, root) * f32(rnd(h + 4u) > 0.15) * mix(0.55, 0.9, near_);
      let shine = (0.22 + 1.1 * sun) * mix(0.55, 1.0, near_) * (0.7 + 0.3 * cloud(in.p * 0.7));
      let green = mix(vec3f(0.045, 0.085, 0.012), vec3f(0.14, 0.12, 0.018), 0.5 + 0.5 * sin(f32(h & 63u)));
      c = mix(c, green * shine * (1.0 + 0.8 * smoothstep(0.12, 0.0, abs(across_))), leaf * there);
      c = mix(c, vec3f(0.045, 0.034, 0.008) * shine, stalk * there);
      c = mix(c, vec3f(0.13, 0.11, 0.03) * shine, ball * there);
    }
  }
  // The river is brown with what it washed off the land.
  if (C.river.z != 0.0) {
    let off = vec2f(in.p.x - C.river.x - C.world.x * round((in.p.x - C.river.x) / C.world.x), in.p.y - C.river.y) / C.river.w;
    let side = off.x * sign(C.river.z);
    let plume = exp(-off.y * off.y * 3.0 - max(-side - 0.2, 0.0) * 4.0 - max(side, 0.0) * 0.55) * smoothstep(-1.6, -0.3, side);
    let swirl = 0.45 + 0.75 * cloud(in.p * 0.08 - vec2f(C.time * 0.9 * sign(C.river.z), 0.0));
    c = mix(c, vec3f(0.036, 0.034, 0.016) * (0.25 + sun), clamp(0.9 * plume * swirl * min(abs(C.river.z) / 5.0, 1.2), 0.0, 0.85));
  }
  if (C.giant.z > 0.0) {
    let g = giant_at(in.p, sun);
    c = mix(c, g.rgb, g.a);
  }
  if (lamp > 0.01) {
    // Crystals: shards that point down from the roof, each with its own glow that swells slowly.
    let q = vec2f(in.p.x * 0.7 + 0.12 * in.p.y, in.p.y * 0.16);
    let shard = rnd(pcg(u32(i32(floor(q.x)) + 9000)));
    let facet = smoothstep(0.5, 0.05, abs(fract(q.x) - 0.5)) * (0.4 + 0.6 * smoothstep(0.62, 0.38, fract(q.x)));
    let tint = mix(vec3f(0.03, 0.2, 0.24), vec3f(0.14, 0.07, 0.26), smoothstep(0.35, 0.65, cloud(in.p * 0.02 + 11.0)));
    c += tint * smoothstep(0.1, 0.9, lamp * (0.55 + 0.75 * cloud(in.p * vec2f(0.11, 0.07)))) * (0.55 + 1.5 * facet * smoothstep(0.2, 0.9, lamp + 0.4 * shard)) * (0.8 + 0.2 * sin(C.time * 0.5 + shard * 6.28));
  }
  // Brine lies like a second, heavier sea: with a skin that shines, slow billows, and dark at its bottom.
  if (e.w > 0.02) {
    let lap = 0.05 * sin(in.p.x * 0.35 + C.time * 0.5) + 0.03 * sin(in.p.x * 0.83 - C.time * 0.7);
    let salty = smoothstep(0.42, 0.5, e.w + lap * f32(e.x < 0.1));
    let over = shape_at(place - vec2f(0.0, 3.0));
    let far_over = shape_at(place - vec2f(0.0, 16.0));
    let skin = salty * smoothstep(0.75, 0.3, over.w) * f32(over.x < 0.3);
    let billow = mist(in.p * vec2f(0.05, 0.09) + vec2f(C.time * 0.03, 0.0));
    let brew = mix(vec3f(0.003, 0.014, 0.019), vec3f(0.012, 0.052, 0.045), clamp(0.25 + 0.55 * billow + 0.4 * (1.0 - far_over.w), 0.0, 1.0));
    c = mix(c, brew, salty * 0.85) + vec3f(0.03, 0.14, 0.12) * skin * (0.7 + 0.5 * billow);
  }
  if (C.map > 0u) {
    var v = seen_.z;
    if (C.map == 3u) { v = C.day * e.z * caught(uv.y, 0.0) / 1.5; }
    if (C.map == 13u) { v = 0.7 * length(stream(in.p)); }
    // Where the wind reaches down, it stirs the water.
    if (C.map == 14u) { v = 0.8 * abs(wind_over(in.p.x, C.world, C.wind, C.wind_at)) * exp(-in.p.y / wind_deep(C.world, C.more.x)); }
    c = c * 0.25 + heat_color(v) * 0.42;
    if (C.map == 13u) { c += vec3f(0.5, 0.75, 0.8) * arrows(in.p); }
  }
  // Scraps of dead matter drift as faint specks when you look closely.
  let near = smoothstep(6.0, 16.0, C.zoom);
  if (C.food == 1u) { if (cover < 1.0) { c += food_light(in.p, w); let germs = germs_at(place); c += germ_light(in.p, germs); } }
  else if (near > 0.0) {
    let g = in.p * 1.6 + vec2f(sin(C.time * 0.1 + in.p.y * 0.2), cos(C.time * 0.08 + in.p.x * 0.2)) * 0.25;
    let id = vec2u(vec2i(floor(g)) + 4096);
    let h = pcg(id.x * 7919u + id.y);
    let d = length(fract(g) - 0.5 - (vec2f(rnd(h), rnd(h + 1u)) - 0.5) * 0.6);
    let dirt = w.y / (1.5 - 0.5 * w.y) - rnd(h + 2u);
    let there = smoothstep(0.0, 0.06, dirt);
    c += vec3f(0.14, 0.1, 0.045) * near * there * (1.0 - smoothstep(0.03, 0.09, d));
  }
  if (cover < 1.0) {
    // Dust in the light. In fast-forward nobody could follow it.
    if (C.detail > 0.0) {
      let dust = drifting(in.p, 0.0) + 0.7 * drifting(in.p, 1.0);
      c += C.detail * vec3f(0.035, 0.075, 0.08) * tint * dust * (0.1 + 0.9 * sun * e.z) * select(1.0, 0.3, C.map > 0u);
    }
    // Lightning lights up the upper water, and rain rings its surface.
    c += vec3f(0.05, 0.08, 0.11) * flash().x * exp(-uv.y * 9.0);
    c += vec3f(0.02, 0.05, 0.06) * C.rain * exp(-under * 0.8) * rnd(pcg(u32(i32(floor(in.p.x * 1.5)) + 9000) + u32(C.time * 9.0) * 7919u));
    // The rim of the water catches the light.
    c += vec3f(0.03, 0.11, 0.13) * (0.15 + bright) * exp(-under * 1.6);
  }
  if (cover > 0.0) {
    // Rock: layered stone, lit from above. Ice is rock that lets light through.
    let icy = smoothstep(0.35, 0.65, looks_at(place, 3).x) * f32(uv.y < 0.3);
    // The kinds of rock run into each other in tongues.
    let tongue = (vec2f(mist(in.p * 0.09 + 70.0), mist(in.p * 0.09 + 90.0)) - 0.5) * 15.0;
    let kind = looks_at(place + tongue, 1);
    let speck = rnd(pcg(u32(i32(floor(in.p.x * 1.5)) + 9000) * 7919u + u32(i32(floor(in.p.y * 1.5)) + 9000))) * smoothstep(2.0, 6.0, C.zoom);
    let grain = strata(in.p);
    let lumps = mist(in.p * 0.16) * 0.65 + cloud(in.p * 0.55) * 0.35;
    // How the surface leans: down to the open water at its edge, and up and down with its lumps.
    let wide_ = 2.4;
    let right = shape_at(place + vec2f(wide_, 0.0)); let left = shape_at(place - vec2f(wide_, 0.0));
    let below = shape_at(place + vec2f(0.0, wide_)); let above_ = shape_at(place - vec2f(0.0, wide_));
    let bump = vec2f(mist((in.p + vec2f(1.6, 0.0)) * 0.16) * 0.65 + cloud((in.p + vec2f(0.5, 0.0)) * 0.55) * 0.35, mist((in.p + vec2f(0.0, 1.6)) * 0.16) * 0.65 + cloud((in.p + vec2f(0.0, 0.5)) * 0.55) * 0.35) - lumps;
    let high = vec2f(right.x - left.x, below.x - above_.x) * 0.55 + vec2f(right.y - left.y, below.y - above_.y) * 2.2;
    let lean = -high - bump * 1.6 - vec2f(0.0, 0.5 * (strata(in.p + vec2f(0.0, 1.2)) - grain));
    let normal = normalize(vec3f(lean, 0.75));
    // Light falls from above, and a little of it comes back from below.
    let lit = max(dot(normal, vec3f(-0.33, -0.76, 0.56)), 0.0);
    let relief_ = (0.32 + 1.25 * lit) * mix(1.12, 0.6, smoothstep(0.45, 1.0, e.y));
    var stone = mix(vec3f(0.0042, 0.0062, 0.0105), vec3f(0.0175, 0.0145, 0.0135), smoothstep(0.25, 0.75, grain)) * (0.6 + 0.8 * lumps + 0.15 * speck) * (0.6 + 1.0 * sun);
    // Bright sand covers the shallows.
    stone = mix(stone, vec3f(0.05, 0.038, 0.02) * (0.35 + 0.6 * grain + 0.45 * lumps + 0.3 * speck), 0.55 * sun * (1.0 - smoothstep(0.4, 0.62, uv.y + 0.08 * lumps)));
    // Crumbly rock is lighter and full of holes, and minerals glint in green and gold. The kinds run into each other.
    let kinds = kind.xy;
    let soft = smoothstep(0.3, 0.6, kinds.x + 0.3 * (lumps - 0.5));
    // From afar the holes melt into one shade. Near, each is a pit with a dark roof and a bright lower lip.
    var hole = 0.0; var lip = 0.0;
    if (soft > 0.0) {
      let far = smoothstep(2.5, 8.0, C.zoom);
      let pit = pits(in.p * 0.55);
      hole = mix(0.3, smoothstep(0.05, -0.05, pit.x), far);
      lip = far * smoothstep(0.16, 0.02, abs(pit.x - 0.03)) * pit.y;
    }
    stone = mix(stone, mix(stone * 1.7 + vec3f(0.005, 0.0035, 0.001), vec3f(0.0015, 0.004, 0.007), hole) * (1.0 + 0.8 * lip), soft);
    let rich = smoothstep(0.35, 0.65, kinds.y + 0.3 * (lumps - 0.5));
    let bend = 9.0 * cloud(in.p * 0.013 + 5.0) + 2.5 * cloud(in.p * 0.06 + 9.0);
    let vein = smoothstep(0.045, 0.0, abs(cloud(vec2f(in.p.x * 0.035, in.p.y * 0.14 + 0.9 * bend) + 7.0) - 0.5)) * smoothstep(0.35, 0.6, cloud(in.p * 0.11 + 50.0)) * mix(0.35, 1.0, smoothstep(1.5, 5.0, C.zoom));
    let glint = smoothstep(0.93, 1.0, speck) * smoothstep(0.5, 0.1, length(fract(in.p * 1.5) - 0.5)) * smoothstep(5.0, 12.0, C.zoom);
    stone += (vec3f(0.03, 0.022, 0.004) + vec3f(-0.022, 0.016, 0.012) * cloud(in.p * 0.07)) * (vein + 3.0 * glint) * (0.5 + sun) * rich;
    // Chalk is pale and soft, in even layers. Where cells dug into it, it is full of holes.
    let chalk = smoothstep(0.3, 0.7, kind.z + 0.35 * (lumps - 0.5));
    let pale = vec3f(0.05, 0.05, 0.044) * (0.35 + 0.8 * smoothstep(0.2, 0.8, grain) + 0.4 * lumps + 0.12 * speck) * (0.35 + 0.9 * sun);
    stone = mix(stone, mix(pale, vec3f(0.004, 0.006, 0.007), 0.85 * hole * soft), chalk);
    // A reef: knobs and folds in the colors of what grows on it.
    let reef = extra.x;
    if (reef > 0.1) {
      let tone = cloud(in.p * 0.06 + 31.0);
      var coral = mix(vec3f(0.16, 0.035, 0.06), vec3f(0.17, 0.075, 0.02), smoothstep(0.35, 0.5, tone));
      coral = mix(coral, vec3f(0.07, 0.035, 0.15), smoothstep(0.52, 0.66, tone));
      let knob = max(pits(in.p * 0.5 + 0.8 * cloud(in.p * 0.3)).x, 0.0);
      let fold = clamp(1.0 - 2.2 * knob, 0.0, 1.0);
      let polyp = smoothstep(0.3, 0.12, length(fract(in.p * 1.3) - 0.5)) * smoothstep(5.0, 12.0, C.zoom);
      stone = mix(stone, coral * (0.35 + 0.75 * sqrt(fold) + 0.5 * polyp) * (0.3 + 0.9 * sun), smoothstep(0.1, 0.6, reef));
    }
    // The dust of the last meteor: a thin dark line with metal in it, which follows the ground of that time.
    if (C.layer > 0.0) {
      let up = in.p.y - C.layer * (0.85 + 0.3 * cloud(in.p * vec2f(0.05, 0.0) + 3.0));
      let film = smoothstep(0.4, 0.55, shape_at(vec2f(in.p.x, up + 0.35)).x) * smoothstep(0.6, 0.45, shape_at(vec2f(in.p.x, up - 0.35)).x);
      stone = mix(stone, vec3f(0.0012, 0.001, 0.0014) + vec3f(0.12, 0.11, 0.14) * f32(speck > 0.965), 0.9 * film);
    }
    // Mud is brown and smooth, in thin wavy layers.
    let mud = smoothstep(0.3, 0.7, kind.w + 0.3 * (lumps - 0.5));
    stone = mix(stone, vec3f(0.021, 0.0135, 0.0085) * (0.7 + 0.35 * grain + 0.4 * lumps + 0.15 * speck) * (0.55 + sun), mud);
    // Ore has yellow veins that glow green while its reactor works.
    let ore = smoothstep(0.3, 0.7, extra.y);
    if (ore > 0.0) {
      let thread = smoothstep(0.09, 0.0, abs(mist(in.p * 0.2 + 21.0) - 0.5)) + 0.6 * smoothstep(0.06, 0.0, abs(mist(in.p * 0.45 + 3.0) - 0.5));
      stone = mix(stone, stone * 0.8 + thread * (vec3f(0.05, 0.042, 0.006) + C.reactor * vec3f(0.05, 0.3, 0.09) * (0.8 + 0.2 * sin(C.time * 1.7 + in.p.x * 0.4))), ore);
    }
    stone *= relief_;
    // Sunlight that waves have bent plays on whatever faces up.
    let net = 1.0 - abs(mist(in.p * 0.11 + vec2f(C.time * 0.09, 0.03 * C.time)) - mist(in.p * 0.1 + vec2f(9.0 - C.time * 0.07, 4.0))) * 5.0;
    let up_ = smoothstep(0.15, 0.7, -normal.y);
    stone += stone * 1.6 * pow(clamp(net, 0.0, 1.0), 3.0) * up_ * sun * exp(-uv.y * 3.0) * e.z;
    if (icy > 0.0) {
      // Ice glows from within, most where it is thin, and cracks run through it.
      let crack = smoothstep(0.05, 0.0, abs(mist(in.p * vec2f(0.05, 0.09) + 60.0) - 0.5)) * (0.4 + 0.6 * cloud(in.p * 0.08));
      let thin = 1.0 - smoothstep(0.35, 1.0, e.y);
      let glass = mix(vec3f(0.028, 0.095, 0.135), vec3f(0.10, 0.23, 0.27), thin) * (0.7 + 0.45 * lumps + 0.25 * grain) * (0.75 + 0.5 * lit) + vec3f(0.10, 0.15, 0.16) * crack;
      stone = mix(stone, glass * (0.25 + 0.75 * min(bright, 1.0)), icy);
    }
    // A thin bright line where the rock meets the water, brighter on top.
    let rim = (1.0 - smoothstep(0.46, 0.72, body)) * (0.35 + 0.9 * lit);
    stone += mix(vec3f(0.006, 0.026, 0.027), vec3f(0.08, 0.16, 0.18), icy) * rim * (0.25 + sun);
    // Hot openings and working ore throw their light on the rock around them.
    stone += vec3f(0.11, 0.028, 0.006) * heat.x * (0.3 + lit) + stone * 2.0 * heat.y * lit;
    // Snow lies on the ice.
    let snow = max(land.y, 0.0) * (1.0 - smoothstep(0.3, 0.55, under / (under - in.p.y + 0.01) + 0.15 * lumps));
    stone = mix(stone, vec3f(0.3, 0.36, 0.42) * (0.1 + 0.62 * bright) * (0.85 + 0.3 * lumps), snow);
    // An island: wet dark stone at the water line, dry and bright above, and snow on top in an ice age.
    if (in.p.y < 0.0 && land.y < 0.0) {
      let dry = smoothstep(1.0, 5.0, -in.p.y);
      let layers = 0.75 + 0.25 * sin(in.p.y * 0.9 + 5.0 * lumps);
      stone = mix(stone, vec3f(0.085, 0.066, 0.048) * layers * (0.5 + 0.7 * lumps + 0.2 * speck) * (0.08 + 0.9 * bright), dry);
      stone += vec3f(0.1, 0.085, 0.06) * bright * exp(-under * 0.9);
      stone = mix(stone, vec3f(0.3, 0.36, 0.42) * (0.1 + 0.62 * bright), max(C.climate, 0.0) * exp(-under * 0.35) * 0.9);
    }
    // Where water steams away, salt grows on the rock in white crusts, the thicker the longer it lasts.
    if (C.sky.w > 0.05) {
      let reach = 0.07 * C.sky.w * (0.6 + 0.8 * cloud(vec2f(in.p.x * 0.06, 2.0)));
      let crust = smoothstep(reach, 0.4 * reach, uv.y) * smoothstep(0.42, 0.75, 0.45 * cloud(in.p * 0.35) + 0.35 * cloud(in.p * 1.4) + 0.12 * min(C.sky.w, 4.0));
      stone = mix(stone, vec3f(0.27, 0.255, 0.22) * (0.15 + 0.85 * bright) * (0.18 + 1.1 * smoothstep(0.0, 0.09, dot(stone, vec3f(0.33)))) * (0.7 + 0.5 * cloud(in.p * 0.9 + 5.0)), 0.8 * (1.0 - 0.8 * icy) * crust);
    }
    c = mix(c, stone, cover);
  }
  return vec4f(mix(c, air, open) * (1.0 - 0.5 * C.lit), 1.0);
}
