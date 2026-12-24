struct Camera {
  center: vec2f, zoom: f32, alpha: f32, screen: vec2f, world: vec2f,
  time: f32, capacity: u32, water_w: u32, water_h: u32, water_offset: u32, selected: u32, pad: vec2u,
}
@group(0) @binding(0) var<uniform> C: Camera;
@group(0) @binding(1) var<storage, read> cells: array<Cell>;
@group(0) @binding(2) var<storage, read> list: array<u32>;
@group(0) @binding(3) var<storage, read> water: array<i32>;
@group(0) @binding(4) var<storage, read> species: array<Species>;
@group(0) @binding(5) var<storage, read> ground: array<u32>;

fn corner(v: u32) -> vec2f {
  return vec2f(f32((0x1au >> v) & 1u), f32((0x34u >> v) & 1u)) * 2.0 - 1.0;
}
// The sea is joined at its sides, so a cell is drawn at whichever of its places is nearer.
fn place(c: Cell) -> vec2f {
  let p = mix(c.prev, c.pos, C.alpha);
  return vec2f(p.x - C.world.x * round((p.x - C.center.x) / C.world.x), p.y);
}
fn clip(p: vec2f) -> vec4f {
  let q = (p - C.center) * C.zoom * 2.0 / C.screen;
  return vec4f(q.x, -q.y, 0.0, 1.0);
}
fn hue(h: f32) -> vec3f {
  let c = 0.5 + 0.5 * cos(6.2831853 * (vec3f(0.0, 0.33, 0.67) + h));
  return c * c * 1.3 + 0.02;
}

// ---- water ----
// Soft clouds from 0 to 1.
fn cloud(p: vec2f) -> f32 {
  let i = vec2i(floor(p)); let t = smoothstep(vec2f(0.0), vec2f(1.0), fract(p));
  let a = vec2u(i + 40000);
  let h = vec4f(rnd(a.x * 7919u + a.y), rnd((a.x + 1u) * 7919u + a.y), rnd(a.x * 7919u + a.y + 1u), rnd((a.x + 1u) * 7919u + a.y + 1u));
  return mix(mix(h.x, h.y, t.x), mix(h.z, h.w, t.x), t.y);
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
// Rock, light, vent and brine of a patch.
fn ground_at(x: i32, y: i32) -> vec4f {
  let g = ground[patch_id(x, y)];
  return vec4f(rock_of(g), max(shade_of(g), rock_of(g) * 0.35), vent_of(g), f32(area_of(g) == AREA_BRINE));
}
fn patch_at(x: i32, y: i32) -> vec3f {
  let a = (C.water_offset + patch_id(x, y)) * CHANNELS;
  return vec3f(f32(water[a + SUGAR]), f32(water[a + DEBRIS_C]), f32(water[a + OXYGEN]));
}
@fragment fn water_fs(in: Bg) -> @location(0) vec4f {
  let uv = in.p / C.world;
  if (uv.y < 0.0) { return vec4f(vec3f(0.004, 0.012, 0.022) * exp(uv.y * 14.0) + vec3f(0.0012, 0.002, 0.005), 1.0); }
  if (uv.y > 1.0) { return vec4f(0.004, 0.0035, 0.004, 1.0); }
  let f = uv * vec2f(f32(C.water_w), f32(C.water_h)) - 0.5;
  let i = vec2i(floor(f));
  let t = smoothstep(vec2f(0.0), vec2f(1.0), fract(f));
  let w = mix(mix(patch_at(i.x, i.y), patch_at(i.x + 1, i.y), t.x), mix(patch_at(i.x, i.y + 1), patch_at(i.x + 1, i.y + 1), t.x), t.y);
  let sun = exp(-2.2 * uv.y);
  var c = mix(vec3f(0.0008, 0.0025, 0.009), vec3f(0.002, 0.018, 0.034), sun);
  // Whole waves around the world, so nothing jumps at the seam.
  let slant = uv.x * 6.2831853 * 5.0 + uv.y * 3.5;
  let rays = pow(0.5 + 0.5 * sin(slant + C.time * 0.12), 6.0) + 0.6 * pow(0.5 + 0.5 * sin(slant * 2.0 - C.time * 0.09), 8.0);
  c += vec3f(0.006, 0.02, 0.024) * rays * sun * sun;
  c += vec3f(0.02, 0.015, 0.003) * w.y / (w.y + 60.0);
  c += vec3f(0.0, 0.014, 0.012) * w.x / (w.x + 60.0);
  let e = mix(mix(ground_at(i.x, i.y), ground_at(i.x + 1, i.y), t.x), mix(ground_at(i.x, i.y + 1), ground_at(i.x + 1, i.y + 1), t.x), t.y);
  c *= 0.25 + 0.75 * e.y;
  // Hot vents shimmer, and brine lies like a second, heavier sea.
  let rising = vec2f(in.p.x * 0.3, in.p.y * 0.13 + C.time * 0.7);
  let shimmer = 0.35 + 0.9 * cloud(rising + cloud(rising * 2.1)) * (0.6 + 0.6 * cloud(rising * 3.0));
  c += vec3f(0.16, 0.045, 0.012) * e.z * shimmer;
  c = mix(c, vec3f(0.012, 0.045, 0.04) + 0.012 * sin(in.p.y * 2.0 + sin(in.p.x * 0.6 + C.time * 0.4)) * smoothstep(2.0, 6.0, C.zoom), smoothstep(0.45, 0.55, e.w) * 0.75);
  // Scraps of dead matter drift as faint specks when you look closely.
  let near = smoothstep(6.0, 16.0, C.zoom);
  if (near > 0.0) {
    let g = in.p * 1.6 + vec2f(sin(C.time * 0.1 + in.p.y * 0.2), cos(C.time * 0.08 + in.p.x * 0.2)) * 0.25;
    let id = vec2u(vec2i(floor(g)) + 4096);
    let h = pcg(id.x * 7919u + id.y);
    let d = length(fract(g) - 0.5 - (vec2f(rnd(h), rnd(h + 1u)) - 0.5) * 0.6);
    let there = step(rnd(h + 2u), w.y / (w.y + 90.0));
    c += vec3f(0.14, 0.1, 0.045) * near * there * (1.0 - smoothstep(0.03, 0.09, d));
  }
  if (e.x > 0.45) {
    // Rock: layered stone with a lit edge. Ice is rock that lets light through.
    let icy = area_of(ground[patch_id(i32(round(f.x)), i32(round(f.y)))]) == AREA_ICE && uv.y < 0.1;
    // Layers bend with the noise, so no two places look the same.
    let grain = 0.5 + 0.5 * sin(in.p.y * 0.55 + 9.0 * cloud(in.p * 0.035) + 2.0 * cloud(in.p * 0.2));
    let lumps = cloud(in.p * 0.12) * 0.6 + cloud(in.p * 0.5) * 0.4;
    let speck = rnd(pcg(u32(i32(floor(in.p.x * 1.5)) + 9000) * 7919u + u32(i32(floor(in.p.y * 1.5)) + 9000)));
    var stone = vec3f(0.0075, 0.0085, 0.012) * (0.55 + 0.25 * grain + 0.7 * lumps + 0.15 * speck) * (0.6 + 1.0 * sun);
    // Bright sand covers the shallows.
    stone = mix(stone, vec3f(0.05, 0.038, 0.02) * (0.6 + 0.5 * lumps + 0.3 * speck), 0.55 * sun * (1.0 - smoothstep(0.4, 0.62, uv.y + 0.08 * lumps)));
    if (icy) { stone = vec3f(0.07, 0.16, 0.2) * (0.8 + 0.3 * grain); }
    let edge = 1.0 - smoothstep(0.5, 0.78, e.x);
    stone += select(vec3f(0.006, 0.03, 0.03), vec3f(0.08, 0.16, 0.18), icy) * edge * (0.25 + sun);
    c = mix(c, stone, smoothstep(0.485, 0.515, e.x));
  }
  return vec4f(c, 1.0);
}

// ---- far away ----
struct Far { @builtin(position) clip: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat) color: vec3f }
fn glow(c: Cell) -> f32 { return 0.35 * (1.0 - 0.4 * c.rest) + 0.65 * clamp(c.atp / 300.0, 0.0, 1.0); }
@vertex fn far_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> Far {
  let c = cells[list[n]];
  let q = corner(v);
  let r = max(c.radius * 1.15, 1.0 / C.zoom);
  // Dots smaller than a pixel are dimmed instead, so crowds stay readable.
  let cover = min(pow(c.radius * 1.15 * C.zoom, 2.0), 1.0);
  let p = place(c) + q * r;
  return Far(clip(p), q, hue(species[c.species].hue) * glow(c) * (0.35 + 0.65 * cover));
}
@fragment fn far_fs(in: Far) -> @location(0) vec4f {
  let d = dot(in.uv, in.uv);
  let a = 1.0 - smoothstep(0.55, 1.0, d);
  return vec4f(in.color * a, a * 0.85);
}

// ---- tails ----
struct Tail {
  @builtin(position) clip: vec4f, @location(0) uv: vec2f,
  @location(1) @interpolate(flat) color: vec3f, @location(2) @interpolate(flat) wave: vec2f,
}
@vertex fn tail_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> Tail {
  let c = cells[list[n]];
  let q = corner(v);
  let share = f32(c.org[FLAGELLA]) / 40.0;
  let len = c.radius * (1.6 + 1.4 * clamp(share, 0.0, 1.2)) * select(0.0, 1.0, c.org[FLAGELLA] > 1);
  let local = vec2f(-c.radius * 0.93 - (q.x * 0.5 + 0.5) * len, q.y * c.radius * 0.55);
  let p = place(c) + rot(c.angle) * local;
  return Tail(clip(p), vec2f(q.x * 0.5 + 0.5, q.y), hue(species[c.species].hue) * glow(c),
    vec2f(C.time * (3.0 + 16.0 * c.thrust) + f32(c.seed & 63u), c.radius));
}
@fragment fn tail_fs(in: Tail) -> @location(0) vec4f {
  let y = sin(in.uv.x * 8.0 - in.wave.x) * 0.6 * smoothstep(0.0, 0.4, in.uv.x);
  let slope = cos(in.uv.x * 8.0 - in.wave.x) * 1.4;
  let d = abs(in.uv.y - y) / sqrt(1.0 + slope * slope);
  let px = 1.0 / (C.zoom * in.wave.y * 0.55);
  let w = 0.1 * (1.0 - in.uv.x * 0.8);
  let a = (1.0 - smoothstep(w, w + 1.6 * px, d)) * (1.0 - 0.5 * in.uv.x);
  return vec4f(in.color * a * 0.8, a * 0.5);
}

// ---- cells ----
struct Body {
  @builtin(position) clip: vec4f, @location(0) p: vec2f,          // position in cell radii, front = +x
  @location(1) @interpolate(flat) id: u32,
}
const ROOM = 1.75;
@vertex fn cell_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> Body {
  let id = list[n];
  let c = cells[id];
  let q = corner(v) * ROOM;
  let p = place(c) + rot(c.angle) * q * c.radius;
  return Body(clip(p), q, id);
}
fn smin(a: f32, b: f32, k: f32) -> f32 {
  let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
  return mix(b, a, h) - k * h * (1.0 - h);
}
// How far the cell has pinched in two. The chromosomes line up and part first.
fn pinch(divide: f32) -> f32 { return smoothstep(0.42, 1.0, divide); }
// Distance to the membrane: one soft drop that stretches and pinches into two.
fn outline(p: vec2f, c: Cell) -> f32 {
  let a = atan2(p.y, p.x);
  let s = f32(c.seed & 255u);
  let loose = 0.035 * (1.2 - clamp(f32((c.org[ACTIN] + c.org[MICROTUBULES] + c.org[FILAMENTS])) / 60.0, 0.0, 1.0));
  let wob = loose * (sin(a * 3.0 + C.time * 1.3 + s) + 0.7 * sin(a * 5.0 - C.time * 1.7 + s * 1.7));
  let press = transpose(rot(c.angle)) * c.squash;
  let flat_side = 0.12 * clamp(dot(normalize(p + 1e-5), -press), 0.0, 1.0);
  let swim = 0.05 * c.thrust * (p.y * p.y - 0.6 * p.x * p.x);
  let t = pinch(c.divide);
  let far = t * 0.95;
  let r = mix(1.0, 0.8, t);
  let d = smin(length(p - vec2f(far, 0.0)), length(p + vec2f(far, 0.0)), 0.001 + 0.55 * (1.0 - t) * step(0.001, t)) - r;
  // A wall keeps the shape stiff and a little angular.
  let stiff = clamp(f32(c.org[WALL]) / 12.0, 0.0, 1.0);
  return d - wob * (1.0 - 0.8 * stiff) + flat_side * (1.0 - 0.6 * stiff) + swim * (1.0 - stiff) + stiff * 0.018 * cos(a * 6.0 + s);
}
fn blob(p: vec2f, at: vec2f, size: vec2f, a: f32) -> f32 {
  let q = transpose(rot(a)) * (p - at) / size;
  return 1.0 - smoothstep(0.72, 1.0, length(q));
}
@fragment fn cell_fs(in: Body) -> @location(0) vec4f {
  let c = cells[in.id];
  let px = 1.0 / (C.zoom * c.radius);
  let d = outline(in.p, c);
  let glow_out = exp(-max(d, 0.0) * 7.0) * step(0.0, d) * (1.0 - smoothstep(0.3, 0.7, d));
  let base = hue(species[c.species].hue);
  let g = glow(c);
  let inside = 1.0 - smoothstep(-px, px, d);
  if (inside <= 0.0 && glow_out < 0.01 && d > 0.2) { discard; }
  // See-through body: dim in the middle, bright where the membrane curves away.
  let deep = clamp(-d, 0.0, 1.0);
  let rim = exp(-deep * 9.0);
  var o = base * (0.07 + 0.16 * exp(-deep * 2.6)) * g;
  var solid = 0.4 + 0.25 * rim;
  let thick = 0.05 + 0.1 * clamp(f32(c.org[MEMBRANE]) / 90.0, 0.0, 1.0);
  let wall = smoothstep(thick + px, thick * 0.3, deep);
  o += (base * 0.9 + 0.06) * wall * g * 0.75;
  // A resting cell has a second, thick wall.
  o += (base * 0.35 + vec3f(0.12, 0.1, 0.07)) * c.rest * (1.0 - smoothstep(0.05, 0.05 + 2.0 * px, abs(deep - 0.2)));

  // Cell wall: a stiff second layer around the membrane.
  let around = atan2(in.p.y, in.p.x);
  if (c.org[WALL] > 0) {
    let layer = 1.0 - smoothstep(0.035, 0.035 + 1.5 * px, abs(deep - 0.035));
    o = mix(o, (base * 0.8 + vec3f(0.1, 0.13, 0.07)) * g, layer * inside * 0.75);
    o *= 1.0 - 0.55 * (1.0 - smoothstep(0.0, 0.014 + px, abs(deep - 0.085)));
  }

  let detail = smoothstep(9.0, 22.0, 1.0 / px);
  // Cilia: short hairs that beat in waves.
  var hairs = 0.0;
  if (c.org[CILIA] > 0 && d > 0.0 && d < 0.2) {
    let beat = around * 42.0 + d * 5.0 * sin(C.time * 9.0 * (0.3 + c.thrust) + around * 6.0);
    hairs = smoothstep(0.55, 0.95, sin(beat)) * (1.0 - smoothstep(0.1, 0.17, d)) * detail;
  }
  if (detail > 0.0 && inside > 0.0) {
    // While dividing, organelles are shared out between both halves.
    let t = pinch(c.divide);
    let half = select(-1.0, 1.0, in.p.x > 0.0);
    let u = (in.p - vec2f(half * t * 0.95, 0.0)) / mix(1.0, 0.8, t);
    var bi = 1;
    for (var k = 0u; k < PARTS; k++) { bi += c.org[k]; }
    let b = f32(bi);
    var l = vec3f(0.0);
    var cover = 0.0;
    let nuc = sqrt(f32(c.org[NUCLEUS]) / b) * 0.95;
    let nd = length(u - vec2f(0.05, 0.0));
    let mitosis = smoothstep(0.0, 0.12, c.divide) * (1.0 - smoothstep(0.88, 1.0, c.divide));
    // Cytoskeleton: faint threads from the nucleus to the membrane.
    let ang = atan2(u.y, u.x);
    let thread = smoothstep(0.93, 1.0, sin(ang * 11.0 + sin(nd * 7.0 + f32(c.seed & 31u)) * 0.7)) * smoothstep(nuc, nuc + 0.1, nd);
    l += base * thread * 0.16 * clamp(f32((c.org[ACTIN] + c.org[MICROTUBULES] + c.org[FILAMENTS])) / b * 12.0, 0.0, 1.0);
    // Actin: a fine net just under the membrane. Ion pumps: gates set into it.
    let act = clamp(f32(c.org[ACTIN]) / b * 18.0, 0.0, 1.0);
    l += base * act * 0.22 * smoothstep(0.75, 1.0, sin(around * 34.0) * sin(deep * 70.0 + around * 4.0)) * step(deep, 0.26) * step(thick, deep);
    // Smooth ER: branching tubes without ribosomes.
    let ser = clamp(f32(c.org[SMOOTH_ER]) / b * 16.0, 0.0, 1.0);
    let sp = u - vec2f(0.34, -0.46);
    let tubes = abs(sin(sp.x * 24.0 + 2.0 * sin(sp.y * 13.0)) * sin(sp.y * 24.0 + 2.0 * sin(sp.x * 11.0)));
    l += vec3f(0.62, 0.42, 0.12) * (1.0 - smoothstep(0.08, 0.2, tubes)) * (1.0 - smoothstep(0.2 * ser, 0.3 * ser + 0.01, length(sp * vec2f(0.8, 1.2)))) * 0.6;
    // ER: folded sheets around the nucleus, dotted with ribosomes.
    let er = clamp(f32(c.org[ROUGH_ER]) / b * 10.0, 0.0, 1.0);
    let shell = smoothstep(nuc + 0.02, nuc + 0.06, nd) * (1.0 - smoothstep(nuc + 0.12 + 0.12 * er, nuc + 0.18 + 0.14 * er, nd));
    let fold = smoothstep(0.35, 0.9, sin(nd * 62.0 + 2.2 * sin(ang * 3.0 + f32(c.seed & 15u))));
    l += vec3f(0.16, 0.2, 0.62) * shell * fold * er;
    let dot_id = vec2u(vec2i(floor(u * 21.0)) + 64);
    let dh = pcg(dot_id.x * 131u + dot_id.y * 17u + c.seed);
    let dd = length(fract(u * 21.0) - 0.5 - (vec2f(rnd(dh), rnd(dh + 1u)) - 0.5) * 0.5);
    l += vec3f(0.3, 0.42, 0.75) * (1.0 - smoothstep(0.1, 0.22, dd)) * step(rnd(dh + 2u), f32(c.org[RIBOSOMES]) / b * 3.2) * step(nd, 0.86) * 0.5;
    // Vacuole: a clear drop, larger when it holds more.
    let vs = sqrt(f32(c.org[STORAGE_VACUOLE]) / b) * (0.75 + 0.5 * clamp(f32((c.lipid + c.starch)) / b, 0.0, 1.0));
    let vp = vec2f(-0.45, 0.32);
    let vd = length(u - vp) / max(vs, 0.01);
    let vac = 1.0 - smoothstep(0.92, 1.0, vd);
    l = mix(l, vec3f(0.03, 0.12, 0.16) + vec3f(0.12, 0.34, 0.4) * smoothstep(0.7, 1.0, vd), vac * 0.85);
    cover = max(cover, vac * 0.3);
    // Golgi: a small stack of curved plates.
    let gp = u - vec2f(-0.12, -0.5);
    let gr = length(gp + vec2f(0.0, 0.35));
    let gs = clamp(f32(c.org[GOLGI]) / b * 14.0, 0.0, 1.0);
    let stack = smoothstep(0.2, 0.8, sin(gr * 78.0)) * step(0.33, gr) * step(gr, 0.52) * (1.0 - smoothstep(0.15 * gs, 0.22 * gs + 0.01, abs(gp.x)));
    l = mix(l, vec3f(0.85, 0.55, 0.12), stack * 0.85);
    // Chloroplasts, mitochondria and lysosomes: as many as the cell has built.
    let chl = i32(round(f32(c.org[CHLOROPLASTS]) / 11.0));
    let mit = i32(round(f32(c.org[MITOCHONDRIA]) / 9.0));
    let lys = i32(round(f32(c.org[LYSOSOMES]) / 9.0));
    let per = i32(ceil(f32(c.org[PEROXISOMES]) / 6.0));
    let total = min(chl + mit + lys + per, 28);
    for (var i = 0; i < total; i++) {
      let h = pcg((c.seed & 0xffffu) * 31u + u32(i));
      let a = 2.3999632 * f32(i) + 0.12 * sin(C.time * 0.5 + f32(i) * 1.7);
      let far = 0.5 + 0.33 * sqrt(rnd(h));
      let at = vec2f(cos(a), sin(a)) * far;
      if (abs(u.x - at.x) > 0.2 || abs(u.y - at.y) > 0.2) { continue; }
      let along = vec2f(-sin(a), cos(a));
      if (i < chl) {
        let s = blob(u, at, vec2f(0.15, 0.09), a + 1.5708);
        let grana = 0.65 + 0.35 * sin(dot(u - at, along) * 85.0);
        l = mix(l, vec3f(0.05, 0.52, 0.07) * grana * (0.5 + c.light), s); cover = max(cover, s);
      } else if (i < chl + mit) {
        let s = blob(u, at, vec2f(0.12, 0.058), a + 1.2 + rnd(h + 1u));
        let folds = 0.6 + 0.4 * sin(dot(u - at, along) * 95.0);
        l = mix(l, vec3f(0.95, 0.3, 0.05) * folds, s); cover = max(cover, s);
      } else if (i < chl + mit + lys) {
        let s = blob(u, at, vec2f(0.06), 0.0);
        l = mix(l, vec3f(0.75, 0.07, 0.35), s); cover = max(cover, s);
      } else {
        let s = blob(u, at, vec2f(0.045), 0.0);
        l = mix(l, vec3f(0.55, 0.6, 0.08), s); cover = max(cover, s);
      }
    }
    // A meal being digested.
    let meal = sqrt(clamp(f32(c.gut_c) / (b * 3.0), 0.0, 0.25));
    if (meal > 0.03) { let s = blob(u, vec2f(0.45, 0.3), vec2f(meal), 0.0); l = mix(l, vec3f(0.3, 0.2, 0.05), s * 0.8); cover = max(cover, s * 0.7); }
    // Drops of fat, and white grains of starch in cells that live from light.
    let drops = i32(clamp(f32(c.lipid) / b * 9.0, 0.0, 6.0));
    let grains = i32(clamp(f32(c.starch) / b * 9.0, 0.0, 6.0));
    for (var i = 0; i < drops + grains; i++) {
      let h = pcg((c.seed & 0xffffu) * 17u + u32(i) + 400u);
      let a = 6.2831853 * rnd(h) + 0.1 * sin(C.time * 0.4 + f32(i));
      let at = vec2f(cos(a), sin(a)) * (0.44 + 0.36 * rnd(h + 1u));
      if (i < drops) {
        let s = blob(u, at, vec2f(0.034 + 0.02 * rnd(h + 2u)), 0.0);
        l = mix(l, vec3f(1.0, 0.72, 0.2), s); cover = max(cover, s * 0.9);
      } else {
        let s = blob(u, at, vec2f(0.05, 0.034), a);
        l = mix(l, vec3f(0.75, 0.8, 0.75), s); cover = max(cover, s * 0.9);
      }
    }
    // Vesicles carry finished proteins from the Golgi to the places where parts are missing.
    let trips = i32(clamp(f32(c.packed + c.folded) / b * 90.0, 0.0, 9.0)) * i32(c.org[GOLGI] > 0);
    for (var i = 0; i < trips; i++) {
      let when = C.time * 0.22 + f32(i) / 9.0 + rnd(c.seed + u32(i));
      let h = pcg(c.seed + u32(i) * 77u + u32(floor(when)));
      let a = 6.2831853 * rnd(h);
      let go = fract(when);
      let to = vec2f(cos(a), sin(a)) * 0.88;
      let bend = vec2f(-to.y, to.x) * sin(go * 3.14159) * 0.22 * (rnd(h + 3u) - 0.5);
      let at = mix(vec2f(-0.12, -0.42), to, go * go * (3.0 - 2.0 * go)) + bend;
      let vr = length(u - at);
      let s = 1.0 - smoothstep(0.022, 0.032, vr);
      l = mix(l, vec3f(1.0, 0.8, 0.45), s); cover = max(cover, s);
    }
    // Water pump: it fills slowly, then squeezes its water out.
    if (c.org[CONTRACTILE] > 0) {
      let turn = fract(C.time * 0.3 + rnd(c.seed + 9u));
      let fill = select(smoothstep(0.0, 0.82, turn), 1.0 - smoothstep(0.82, 1.0, turn), turn > 0.82);
      let q = u - vec2f(-0.66, -0.12);
      let arms = 0.02 * (1.0 - fill) * cos(atan2(q.y, q.x) * 7.0);
      let pr = length(q) - (0.035 + clamp(sqrt(f32(c.org[CONTRACTILE]) / b) * 0.55, 0.0, 0.13) * fill + arms);
      let s = 1.0 - smoothstep(-px, px, pr);
      l = mix(l, vec3f(0.05, 0.3, 0.5) + vec3f(0.2, 0.6, 0.8) * smoothstep(-0.03, 0.0, pr), s * 0.9); cover = max(cover, s * 0.7);
    }
    // Centrosome: the point where the microtubules start.
    if (c.org[CENTROSOME] > 0 && mitosis < 0.5) {
      let s = max(blob(u, vec2f(0.05 + nuc + 0.07, 0.07), vec2f(0.045, 0.016), 0.5), blob(u, vec2f(0.05 + nuc + 0.07, 0.07), vec2f(0.045, 0.016), 2.07));
      l = mix(l, vec3f(0.6, 1.0, 0.9), s); cover = max(cover, s);
    }
    if (c.org[NUCLEUS] > 0) {
      // Nucleus with pores, threads of DNA and the nucleolus. It dissolves while the cell divides.
      let whole = 1.0 - mitosis;
      let n1 = (1.0 - smoothstep(nuc - 0.02, nuc + 0.01, nd)) * whole;
      let pores = 0.55 + 0.45 * smoothstep(-0.3, 0.3, sin(atan2(u.y, u.x - 0.05) * 22.0));
      let edge = smoothstep(nuc - 0.07, nuc - 0.01, nd) * n1 * pores;
      l = mix(l, vec3f(0.13, 0.05, 0.3), n1); l += vec3f(0.35, 0.2, 0.75) * edge * 0.8;
      let q = u * 26.0;
      let strands = 1.0 - smoothstep(0.1, 0.35, abs(sin(q.x + 1.7 * sin(q.y * 0.8 + f32(c.seed & 7u))) + 0.6 * sin(q.y * 1.3 + q.x * 0.4)));
      l += vec3f(0.3, 0.14, 0.6) * strands * n1 * 0.5 * f32(c.dna) / 24.0;
      if (c.org[NUCLEOLUS] > 0) { l = mix(l, vec3f(0.55, 0.3, 0.95), blob(u, vec2f(0.05 + nuc * 0.25, -nuc * 0.2), vec2f(nuc * 0.36), 0.0) * whole); }
      cover = max(cover, n1);
    } else {
      // Loose DNA: one folded loop in the middle of the cell.
      let a = atan2(u.y, u.x);
      let loop_r = 0.27 + 0.1 * sin(a * 5.0 + f32(c.seed & 15u)) + 0.05 * sin(a * 9.0 + C.time * 0.4);
      let s = max(1.0 - smoothstep(0.015, 0.04, abs(length(u) - loop_r)), 0.8 * (1.0 - smoothstep(0.012, 0.035, abs(length(u) - loop_r * 0.55))));
      l = mix(l, vec3f(0.6, 0.35, 1.0), s * (1.0 - mitosis)); cover = max(cover, s * 0.9);
    }
    // Division: chromosomes thicken, line up in the middle, and the spindle pulls the copies apart.
    if (mitosis > 0.0) {
      let lined = smoothstep(0.12, 0.34, c.divide);
      let apart = smoothstep(0.42, 0.7, c.divide);
      let side = select(-1.0, 1.0, in.p.x > 0.0);
      let pole = vec2f(side * (0.62 + t * 0.6), 0.0);
      let plate = apart * (0.36 + t * 0.55);
      for (var i = 0; i < 6; i++) {
        let h = pcg(c.seed + u32(i) * 13u);
        let start = (vec2f(rnd(h), rnd(h + 1u)) - 0.5) * 0.5;
        let at = mix(start, vec2f(side * (plate + 0.02), (f32(i) - 2.5) * 0.13 * (1.0 - 0.35 * apart)), lined);
        let tilt = mix(6.28 * rnd(h + 2u), 1.35, lined);
        let s = blob(in.p, at, vec2f(0.075, 0.024), tilt) * mitosis;
        l = mix(l, vec3f(0.8, 0.45, 1.3), s); cover = max(cover, s);
        // Spindle fibre from the pole to this chromosome.
        let v = at - pole;
        let along = clamp(dot(in.p - pole, v) / dot(v, v), 0.0, 1.0);
        let fd = length(in.p - pole - v * along);
        l += vec3f(0.25, 0.75, 0.65) * (1.0 - smoothstep(0.003, 0.012 + px, fd)) * lined * mitosis * 0.6;
      }
      let s = blob(in.p, pole, vec2f(0.035), 0.0) * mitosis;
      l = mix(l, vec3f(0.6, 1.0, 0.9), s); cover = max(cover, s);
    }
    // Eyespot: a red dot at the front.
    if (c.org[EYESPOT] > 0) { let e = blob(u, vec2f(0.8, 0.12), vec2f(0.075), 0.0); l = mix(l, vec3f(1.6, 0.1, 0.04), e); cover = max(cover, e); }
    // Ion pumps sit in the membrane itself.
    let gate = smoothstep(0.9, 0.98, sin(around * 30.0 + f32(c.seed & 3u))) * (1.0 - smoothstep(0.015, 0.035, abs(deep - select(0.05, 0.11, c.org[WALL] > 0))));
    o += vec3f(0.35, 0.75, 1.1) * gate * detail * step(0.5, f32(c.org[PUMPS])) * inside * 0.7;
    let keep = 1.0 - smoothstep(-0.1, -0.03, d);
    o = mix(o, o * (1.0 - cover * 0.8) + l * (0.45 + 0.55 * g), detail * keep);
    solid = max(solid, cover * detail * keep * 0.92);
  }
  if (c.health < 0.5) { o = mix(o, vec3f(dot(o, vec3f(0.33))) * vec3f(0.8, 0.7, 0.5), (0.5 - c.health) * 1.4); }
  var a = inside * solid;
  var rgb = o * inside + base * glow_out * 0.12 * g + base * hairs * 0.5 * g;
  if (in.id == C.selected) {
    let ring = 1.0 - smoothstep(0.0, 1.5 * px, abs(d - 0.22) - 0.8 * px);
    rgb += vec3f(0.6, 1.3, 1.2) * ring; a = max(a, ring);
  }
  return vec4f(rgb, a);
}
