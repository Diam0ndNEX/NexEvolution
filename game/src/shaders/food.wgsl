// Food and gases, drawn so that they are easy to see: clouds of sugar, crumbs of dead matter, bubbles of
// oxygen, pieces of dead cells and prey inside its eater. All of it shows amounts that are really there.
@group(0) @binding(9) var<storage, read> scraps: array<Scrap>;
@group(0) @binding(10) var<storage, read> bites: array<Bite>;

const CRUMB = vec3f(1.0, 0.56, 0.16);
const SUGARY = vec3f(0.16, 1.0, 0.72);

// One layer of crumbs on a grid with so many squares per unit. They sink slowly and sway.
fn crumbs(p: vec2f, much: f32, fine: f32, seed: u32) -> f32 {
  // Whole squares around the world, so nothing jumps at the seam.
  let around = max(round(C.world.x * fine), 1.0);
  var g = vec2f(p.x * around / C.world.x, p.y * fine);
  g += vec2f(0.22 * sin(C.time * 0.31 + p.y * 0.5), -C.time * 0.22);
  // The rows wave and each is shifted by its own amount, so that no grid shows.
  let wave = 6.2832 * round(C.world.x * 0.1) / C.world.x;
  g.y += 0.6 * sin(p.x * wave + f32(seed)) + 0.25 * sin(p.x * wave * 3.0);
  g.x += rnd(pcg(u32(i32(floor(g.y)) + 40000) + seed * 977u));
  let at = vec2i(floor(g));
  let w = i32(around);
  let h = pcg(u32((at.x % w + w) % w) * 7919u + u32(at.y + 40000) + seed * 104729u);
  let there = smoothstep(0.0, 0.10, much - rnd(h + 2u));
  if (there <= 0.0) { return 0.0; }
  let size = 0.09 + 0.15 * rnd(h + 3u) * rnd(h + 4u);
  var v = fract(g) - 0.5 - (vec2f(rnd(h), rnd(h + 1u)) - 0.5) * (0.84 - 3.0 * size);
  if (dot(v, v) > (1.6 * size + 0.2) * (1.6 * size + 0.2)) { return 0.0; }
  // Broken bits, not balls: each has its own shape and turns slowly.
  v = rot(rnd(h + 5u) * 6.28 + C.time * (rnd(h + 6u) - 0.5) * 0.7) * v;
  let a = atan2(v.y, v.x);
  let d = length(v * vec2f(1.0, 1.0 + 0.6 * rnd(h + 8u))) * (1.0 + 0.20 * sin(a * 2.0 + rnd(h + 9u) * 6.28) + 0.10 * sin(a * 3.0 + rnd(h + 10u) * 6.28) + 0.05 * sin(a * 5.0 + rnd(h + 11u) * 6.28));
  let p1 = fine / C.zoom;
  let small = min(size / (0.8 * p1), 1.0);
  let inner = clamp(d / size, 0.0, 1.0);
  return there * small * (0.35 + 0.65 * rnd(h + 7u)) * (edge(d - size, max(p1, 0.012)) * (0.5 + 0.5 * inner * inner) + 0.26 * exp(-max(d - size, 0.0) * 16.0) * (1.0 - smoothstep(0.05, 0.13, d - size)));
}
// What sugar (x) and dead matter (y) look like here, both from 0 to 1.
fn food_light(p: vec2f, dim: vec2f) -> vec3f {
  // A patch usually holds less than 20 atoms of each, so this tells small amounts apart: 14 look half as strong as very many.
  let much = dim / (dim + (1.0 - dim) * 0.233);
  let t = C.time;
  // From far away only the amounts count, and nothing has to be worked out for each point of the screen.
  let detail = smoothstep(1.5, 9.0, C.zoom) * C.detail;
  var soft = 0.5;
  if (detail > 0.0 && much.x + much.y > 0.02) {
    // Billows, each finer layer turned against the one before, so that no grid shows.
    let q = rot(0.5) * p * 0.09;
    let bend = 0.5 + 0.35 * vec2f(sin(q.y * 2.1 + t * 0.03) + 0.6 * sin(q.x * 3.7 + 1.0), sin(q.x * 1.9 - t * 0.035) + 0.6 * sin(q.y * 4.1 + 2.0));
    let billow = cloud(q * 1.7 + 1.9 * bend) * 0.62 + cloud(rot(0.9) * q * 4.6 + 2.6 * bend + vec2f(t * 0.02, 0.0)) * 0.38;
    soft = mix(0.5, smoothstep(0.25, 0.78, billow), detail);
  }
  var c = SUGARY * 0.026 * much.x * (0.10 + 1.1 * soft);
  let near = smoothstep(4.0, 11.0, C.zoom);
  c += CRUMB * 0.036 * much.y * (0.25 + 0.9 * (1.0 - soft)) * (1.0 - 0.45 * near);
  if (near > 0.0 && much.y > 0.0) {
    // As many of the squares hold a crumb as the matter in them asks for.
    let k = much.y;
    var bits = crumbs(p, k * 0.62, 0.8, 1u);
    let nearer = smoothstep(11.0, 24.0, C.zoom) * C.detail;
    if (nearer > 0.0) { bits += nearer * 0.8 * crumbs(p + vec2f(3.7, 1.3), k * 0.6, 1.7, 2u); }
    c += mix(CRUMB, vec3f(0.75, 0.62, 0.20), cloud(p * 0.7)) * bits * near * 0.62;
  }
  return c;
}

// ---- viruses ----
// Each strain has a colour of its own, the same in the water, in a sick cell and on its page.
fn strain_color(mark: f32) -> vec3f { return mix(hue(fract(mark * 0.83 + 0.72)), vec3f(0.9, 0.35, 0.75), 0.35); }
// One layer of free viruses, on squares that drift and jitter: a head with six sides, a neck and thin legs, as many real ones have.
fn germ_layer(p: vec2f, thick: f32, fine: f32, seed: u32) -> vec2f {
  let around_ = max(round(C.world.x * fine), 1.0);
  var g = vec2f(p.x * around_ / C.world.x, p.y * fine) + vec2f(0.3 * sin(C.time * 0.4 + p.y * 0.3), 0.25 * sin(C.time * 0.33 + p.x * 0.3));
  g.x += rnd(pcg(u32(i32(floor(g.y)) + 40000) + seed * 977u));
  let at = vec2i(floor(g)); let w = i32(around_);
  let h = pcg(u32((at.x % w + w) % w) * 6211u + u32(at.y + 40000) + seed * 88007u);
  if (rnd(h) > thick) { return vec2f(0.0); }
  // They shiver, since water knocks small things about.
  let shiver = 0.03 * vec2f(sin(C.time * 9.0 + 6.28 * rnd(h + 1u)), cos(C.time * 11.0 + 6.28 * rnd(h + 2u)));
  let v = rot(6.28 * rnd(h + 3u) + C.time * (rnd(h + 4u) - 0.5)) * (fract(g) - 0.5 - 0.5 * (vec2f(rnd(h + 5u), rnd(h + 6u)) - 0.5) + shiver);
  let size = 0.12;
  let px = max(fine / C.zoom, 0.004);
  let a = abs(v - vec2f(0.0, -0.07));
  let head = max(a.x * 0.866 + a.y * 0.5, a.y) - size;
  var body = edge(head, px) * 0.45 + line(abs(head + 0.02), 0.018, px);
  body += line(abs(v.x), 0.016, px) * f32(v.y > 0.05 && v.y < 0.2) * 0.8;
  let leg = abs(abs(v.x) - (v.y - 0.1) * 0.9);
  body += line(leg, 0.009, px) * f32(v.y > 0.12 && v.y < 0.27) * 0.6;
  return vec2f(body, exp(-dot(a, a) * 40.0));
}
fn germ_light(p: vec2f, germs: vec3f) -> vec3f {
  let thick = germs.x;
  if (thick < 0.01) { return vec3f(0.0); }
  let c = strain_color(germs.y);
  // From far away a cloud of them is a veil in their colour.
  var o = strain_color(germs.z) * 0.05 * thick * (0.4 + 0.9 * cloud(p * 0.11 + vec2f(C.time * 0.03, 0.0)));
  let near = smoothstep(7.0, 16.0, C.zoom) * C.detail;
  if (near > 0.0) {
    let one = germ_layer(p, thick * 0.8, 0.9, 5u) + germ_layer(p + vec2f(2.3, 5.1), thick * 0.7, 1.35, 6u);
    o += near * (c * 0.75 + 0.15) * one.x * 0.7 + near * c * one.y * 0.12;
  }
  return o;
}

// ---- oxygen ----
struct Bubble { @builtin(position) clip: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat) look: vec2f }
const BUBBLES = 5u;
@vertex fn bubble_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> Bubble {
  let id = in_list(n, 3u);
  let k = v / 6u;
  let rate = oxygen_of(id) * 13.0;
  let h = pcg((shown[id].seed & 0xffffffu) * 5u + k * 977u);
  let turn = C.time * (0.17 + 0.07 * rnd(h)) + rnd(h + 1u);
  let age = fract(turn);
  let trip = pcg(h + u32(floor(turn)) * 31u);
  let r = shown[id].radius;
  var at = place_at(shown[id].pos) + vec2f((rnd(trip) - 0.5) * 1.3 * r, -0.75 * r);
  at += vec2f(0.16 * sin(age * 13.0 + rnd(trip + 1u) * 6.28) * age, -(age * 3.0 + age * age * 3.4));
  let size = (0.06 + 0.11 * rnd(trip + 2u)) * (0.6 + 0.5 * age);
  let there = clamp(rate - f32(k), 0.0, 1.0) * smoothstep(0.0, 0.08, age) * (1.0 - smoothstep(0.78, 1.0, age)) * smoothstep(MID_AT, MID_AT * 2.4, r * C.zoom);
  // They burst at the surface, and rock holds them back.
  let q = vec2i(floor(at / C.world * vec2f(f32(C.water_w), f32(C.water_h))));
  let free = at.y > size && rock_of(ground[patch_id(q.x, q.y)]) == 0.0;
  let wide = size * f32(free && there > 0.0);
  let uv = corner(v % 6u) * 1.5;
  return Bubble(clip(at + uv * wide), uv, vec2f(there, size * C.zoom));
}
@fragment fn bubble_fs(in: Bubble) -> @location(0) vec4f {
  let d = length(in.uv);
  let p = 1.0 / max(in.look.y, 0.5);
  let ring = line(abs(d - 0.90), 0.075, p);
  let shine = exp(-dot(in.uv - vec2f(-0.34, -0.4), in.uv - vec2f(-0.34, -0.4)) * 16.0);
  let c = vec3f(0.34, 0.86, 1.0) * (ring * 0.72 + 0.10 * (1.0 - smoothstep(0.8, 1.0, d))) + vec3f(0.9, 1.0, 1.0) * shine * 0.8;
  return vec4f(c * in.look.x, ring * 0.25 * in.look.x);
}

// ---- pieces of dead cells ----
struct Piece {
  @builtin(position) clip: vec4f, @location(0) uv: vec2f,
  @location(1) @interpolate(flat) color: vec3f, @location(2) @interpolate(flat) look: vec4f,
}
const PIECES = 9u;
@vertex fn piece_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> Piece {
  let s = scraps[n];
  let k = v / 6u;
  var age = C.time - s.born;
  // The clock starts over once an hour.
  if (age < -1.0) { age += 3600.0; }
  let h = pcg(s.seed + k * 131u);
  let last = SCRAP_LIFE * (0.6 + 0.4 * rnd(h));
  if (s.radius <= 0.0 || age > last) { return Piece(vec4f(2.0, 2.0, 0.0, 1.0), vec2f(0.0), vec3f(0.0), vec4f(0.0)); }
  let a = (f32(k) + 0.6 * rnd(h + 1u)) * 6.2831853 / f32(PIECES - 2u) + s.angle;
  let out = select(0.72, 0.25, k >= PIECES - 2u);
  // They come apart at first, and then sink, the large ones faster.
  let burst = 1.0 - exp(-max(age, 0.0) * 1.4);
  let size = s.radius * (0.24 + 0.2 * rnd(h + 2u));
  var at = place_at(s.pos) + way(a) * s.radius * (out + 0.75 * burst * (0.5 + rnd(h + 3u)));
  at += vec2f(0.25 * sin(age * 0.8 + 6.28 * rnd(h + 4u)) * burst, max(age, 0.0) * (0.22 + 0.5 * size));
  at.y = max(at.y, size);
  let there = smoothstep(0.0, 0.35, age) * (1.0 - smoothstep(0.45 * last, last, age));
  let uv = corner(v % 6u) * 1.5;
  // The skin keeps its colour for a while. Inside it are the parts: green, orange and violet.
  let inner = select(select(vec3f(1.0, 0.27, 0.035), vec3f(0.42, 0.13, 1.0), k == PIECES - 1u), vec3f(0.05, 0.62, 0.10), s.green > 0.02 && (k & 1u) == 0u);
  let skin = mix(s.color, CRUMB * 0.7, 0.25 + 0.6 * clamp(age / last, 0.0, 1.0));
  let turned = rot(a + age * (rnd(h + 5u) - 0.5)) * uv;
  return Piece(clip(at + turned * size), uv, select(skin, inner, k >= PIECES - 2u || rnd(h + 6u) < 0.3), vec4f(there, size * C.zoom, rnd(h + 7u) * 50.0, age / last));
}
@fragment fn piece_fs(in: Piece) -> @location(0) vec4f {
  let p = 1.0 / max(in.look.y, 0.5);
  // Ragged at the edge, and full of holes as it dissolves.
  let rough = cloud(in.uv * 2.4 + in.look.z) - 0.5;
  let d = length(in.uv * vec2f(1.0, 1.45)) + 0.75 * rough;
  let hole = smoothstep(0.0, 0.18, cloud(in.uv * 4.5 + in.look.z + 9.0) - in.look.w * 0.85 + 0.12);
  let body = edge(d - 0.8, max(p, 0.05)) * hole * in.look.x;
  let rim = line(abs(d - 0.74), 0.09, max(p, 0.05)) * hole * in.look.x;
  let halo = exp(-max(d - 0.8, 0.0) * 5.0) * (1.0 - smoothstep(1.2, 1.5, length(in.uv))) * 0.07 * in.look.x;
  return vec4f(in.color * (body * 0.34 + rim * 0.5 + halo), body * 0.62);
}

// ---- swallowed prey ----
// Prey in its food vacuole. `lit` is how much of it is left, from 1 down to 0.
fn prey(q: vec2f, r: f32, p: f32, part: Part, skin: vec3f, green: bool) -> Ink {
  let z = sqrt(max(1.0 - r * r, 0.0));
  let s = vec2f(f32(part.seed & 31u), f32((part.seed >> 5u) & 31u));
  // It lies in there a little squeezed, and shrinks as it is digested.
  let left = clamp(part.lit, 0.0, 1.0);
  let v = rot(0.4 * sin(C.time * 0.5 + s.x)) * q * vec2f(1.0, 1.12) / (0.55 + 0.33 * left);
  let e = length(v) + 0.10 * (cloud(v * 2.0 + s) - 0.5) * (2.0 - left);
  // Lysosomes eat holes into it, more and more.
  let grain = cloud(v * 3.1 + s + 0.15 * sin(C.time * 0.6)) * 0.65 + cloud(v * 7.0 + s) * 0.35;
  let whole = smoothstep(0.0, 0.12, grain - (1.0 - left) * 0.72);
  let body = edge(e - 0.95, p) * whole;
  let rim = line(abs(e - 0.88), 0.07, p) * whole;
  var c = vec3f(0.05, 0.022, 0.012) + skin * (0.20 + 0.10 * z) * body + skin * rim * 0.9;
  for (var i = 0u; i < 5u; i++) {
    let d = v - 0.6 * way(f32(i) * 1.2566 + s.y);
    c += select(EMBER, GREEN * 1.3, green && i < 3u) * exp(-dot(d, d) * 34.0) * body * 0.7;
  }
  c = mix(c, VIOLET * 0.55 + vec3f(0.3, 0.1, 0.3) * exp(-dot(v, v) * 30.0), edge(length(v) - 0.34, p) * whole * 0.9);
  // Crumbs of what has come loose.
  let w = walls(q * 4.0 + s + 0.12 * sin(C.time * 0.5 + q.yx * 4.0));
  c += mix(skin, CRUMB, 0.5) * smoothstep(0.12, 0.32, w.x) * step(0.72, w.y) * (1.0 - body) * (1.0 - smoothstep(0.75, 0.92, r)) * (0.2 + 0.5 * (1.0 - left));
  // The bubble around it.
  c += vec3f(0.9, 0.42, 0.12) * pow(1.0 - z, 2.4) * 0.5 + vec3f(1.0, 0.65, 0.3) * line(abs(r - 0.965), 0.02, p) * 0.6 + vec3f(1.0, 0.85, 0.6) * shine_at(dot(q, lamp), z, 40.0) * 0.3;
  return Ink(c, edge(r - 1.0, p) * 0.97, around(r, skin * 0.16, 5.0));
}
// Colour of the prey in a cell, and the size of the bubble it is in. Nothing if it has none.
fn prey_of(id: u32, body: f32) -> vec4f {
  let b = bites[id];
  if (b.eater != cells[id].seed || cells[id].gut_c <= 0) { return vec4f(0.0); }
  return vec4f(b.color, bite_size(cells[id].gut_c, body));
}
