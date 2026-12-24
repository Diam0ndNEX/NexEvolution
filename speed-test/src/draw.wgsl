struct Camera { center: vec2f, zoom: f32, alpha: f32, screen: vec2f, world: vec2f, time: f32, creatures: u32, field_w: u32, field_h: u32, field_offset: u32, pad: vec3u }
@group(0) @binding(0) var<uniform> C: Camera;
@group(0) @binding(1) var<storage, read> creatures: array<Creature>;
@group(0) @binding(2) var<storage, read> list: array<u32>;
@group(0) @binding(3) var<storage, read> pos: array<vec4f>;
@group(0) @binding(4) var<storage, read> info: array<vec4f>;
@group(0) @binding(5) var<storage, read> cells: array<Cell>;
@group(0) @binding(6) var<storage, read> field: array<vec4u>;
@group(0) @binding(7) var<storage, read> species: array<Species>;

fn corner(v: u32) -> vec2f {
  return vec2f(f32((0x1au >> v) & 1u), f32((0x34u >> v) & 1u)) * 2.0 - 1.0;
}
fn clip(p: vec2f, z: f32) -> vec4f {
  let q = (p - C.center) * C.zoom * 2.0 / C.screen;
  return vec4f(q.x, -q.y, z, 1.0);
}
fn depth(creature: u32, layer: f32) -> f32 { return (f32(creature) + layer) / f32(C.creatures + 1u); }
fn hue(h: f32) -> vec3f { return 0.5 + 0.5 * cos(6.2831853 * (vec3f(0.0, 0.33, 0.67) + h)); }
fn body_color(s: u32) -> vec3f {
  let green = species[s].chloro;
  return mix(mix(hue(species[s].hue), vec3f(0.85, 0.75, 0.8), 0.25), vec3f(0.35, 0.8, 0.3), clamp(green, 0.0, 1.0) * 0.75);
}
fn sunlight(y: f32) -> f32 { return exp(-1.5 * clamp(y / C.world.y, 0.0, 1.0)); }

// ---- water ----
struct Bg { @builtin(position) clip: vec4f, @location(0) p: vec2f }
@vertex fn water_vs(@builtin(vertex_index) v: u32) -> Bg {
  let q = vec2f(f32((v << 1u) & 2u), f32(v & 2u)) * 2.0 - 1.0;
  return Bg(vec4f(q, 0.99999, 1.0), C.center + vec2f(q.x, -q.y) * C.screen * 0.5 / C.zoom);
}
fn food_at(x: i32, y: i32) -> f32 {
  let c = vec2u(clamp(vec2i(x, y), vec2i(0), vec2i(i32(C.field_w) - 1, i32(C.field_h) - 1)));
  return unpack2x16float(field[C.field_offset + c.y * C.field_w + c.x].x).x;
}
@fragment fn water_fs(in: Bg) -> @location(0) vec4f {
  let uv = in.p / C.world;
  if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0))) { return vec4f(0.006, 0.012, 0.022, 1.0); }
  let f = uv * vec2f(f32(C.field_w), f32(C.field_h)) - 0.5;
  let i = vec2i(floor(f));
  let t = fract(f);
  let food = mix(mix(food_at(i.x, i.y), food_at(i.x + 1, i.y), t.x), mix(food_at(i.x, i.y + 1), food_at(i.x + 1, i.y + 1), t.x), t.y);
  let sun = sunlight(in.p.y);
  var c = mix(vec3f(0.006, 0.02, 0.05), vec3f(0.03, 0.17, 0.23), sun);
  let slant = uv.x * 14.0 + uv.y * 3.5;
  let rays = pow(0.5 + 0.5 * sin(slant + C.time * 0.12), 6.0) + 0.6 * pow(0.5 + 0.5 * sin(slant * 2.3 - C.time * 0.09), 8.0);
  c += vec3f(0.05, 0.11, 0.11) * rays * sun * sun * 0.6;
  c += vec3f(0.03, 0.075, 0.03) * food * (0.3 + sun);
  return vec4f(c, 1.0);
}

// ---- far away: one glowing shape per creature ----
struct Far { @builtin(position) clip: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat) color: vec3f }
@vertex fn far_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> Far {
  let id = list[n];
  let k = creatures[id];
  let q = corner(v);
  let r = max(k.radius, 1.1 / C.zoom);
  let sp = &species[k.species];
  let shape = rot(k.angle) * (q * vec2f(r, max(r * (*sp).b, 1.1 / C.zoom)));
  let p = mix(k.prev_c, k.c, C.alpha) + shape;
  return Far(clip(p, depth(id, 0.0)), q, body_color(k.species) * (0.45 + 0.75 * sunlight(k.c.y)));
}
@fragment fn far_fs(in: Far) -> @location(0) vec4f {
  let d = dot(in.uv, in.uv);
  if (d > 1.0) { discard; }
  return vec4f(in.color * (1.1 - 0.5 * d), 1.0);
}

// ---- tails ----
struct Tail { @builtin(position) clip: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat) color: vec3f, @location(2) @interpolate(flat) phase: f32 }
@vertex fn tail_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> Tail {
  let id = list[n];
  let k = creatures[id];
  let q = corner(v);
  let len = 2.0 + k.radius;
  let local = vec2f(-k.radius * 0.75 - (q.x * 0.5 + 0.5) * len, q.y * 0.9);
  let p = mix(k.prev_c, k.c, C.alpha) + rot(k.angle) * local;
  return Tail(clip(p, depth(id, 0.8)), vec2f(q.x * 0.5 + 0.5, q.y), body_color(k.species) * (0.35 + 0.6 * sunlight(k.c.y)), C.time * (6.0 + 9.0 * k.thrust) + f32(k.seed & 63u));
}
@fragment fn tail_fs(in: Tail) -> @location(0) vec4f {
  let y = sin(in.uv.x * 9.0 - in.phase) * 0.6 * smoothstep(0.0, 0.4, in.uv.x);
  let slope = cos(in.uv.x * 9.0 - in.phase) * 1.6;
  let d = abs(in.uv.y - y) / sqrt(1.0 + slope * slope);
  if (d > max(0.16 * (1.0 - in.uv.x * 0.7), 0.7 / C.zoom)) { discard; }
  return vec4f(in.color, 1.0);
}

// ---- body parts ----
struct Part {
  @builtin(position) clip: vec4f, @location(0) uv: vec2f, @location(1) local: vec2f,
  @location(2) @interpolate(flat) id: u32, @location(3) @interpolate(flat) species: u32,
  @location(4) @interpolate(flat) light: f32, @location(5) @interpolate(flat) spin: vec2f,
  @location(6) @interpolate(flat) r: f32,
}
fn part(v: u32, n: u32, grow: f32, layer: f32) -> Part {
  let id = list[C.creatures + n];
  let f = info[id];
  let cid = bitcast<u32>(f.w);
  let k = creatures[cid];
  let q = corner(v);
  let r = f.z * 1.12 + grow;
  let p = mix(pos[id].zw, pos[id].xy, C.alpha) + q * r;
  let center = mix(k.prev_c, k.c, C.alpha);
  return Part(clip(p, depth(cid, layer)), q * r / (f.z * 1.12), (p - center) / k.radius, id, k.species,
    0.4 + 0.75 * sunlight(k.c.y), vec2f(cos(k.angle), sin(k.angle)), f.z);
}
@vertex fn rim_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> Part {
  return part(v, n, clamp(1.4 / C.zoom, 0.09, 0.4), 0.5);
}
@fragment fn rim_fs(in: Part) -> @location(0) vec4f {
  let edge = 1.0 + clamp(1.4 / C.zoom, 0.09, 0.4) / (in.r * 1.12);
  if (length(in.uv) > edge) { discard; }
  let c = body_color(in.species);
  let up = 0.75 - 0.45 * in.local.y;
  return vec4f((c * 0.55 + 0.45) * in.light * up, 1.0);
}
@vertex fn part_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> Part { return part(v, n, 0.0, 0.0); }
fn blob(p: vec2f, c: vec2f, size: vec2f, a: f32) -> f32 {
  let q = transpose(rot(a)) * (p - c) / size;
  return 1.0 - smoothstep(0.75, 1.0, length(q));
}
@fragment fn part_fs(in: Part) -> @location(0) vec4f {
  let d = length(in.uv);
  if (d > 1.0) { discard; }
  let base = body_color(in.species);
  // Soft light from above through a see-through body.
  let deep = clamp(1.0 - dot(in.local, in.local) * 0.55, 0.0, 1.0);
  var c = mix(base * 0.62, base * 0.3, deep);
  c += base * 0.35 * max(-in.local.y, 0.0);
  let px = in.r * C.zoom;
  let wall = smoothstep(0.82, 1.0, d) * smoothstep(5.0, 14.0, px);
  c = mix(c, base * 0.8 + 0.12, wall * 0.35);
  let detail = smoothstep(7.0, 18.0, px);
  if (detail > 0.0) {
    let q = cells[in.id];
    let m = mat2x2f(in.spin.x, -in.spin.y, in.spin.y, in.spin.x);
    let u = m * in.uv;
    var o = c;
    let vac = blob(u, vec2f(-0.38, 0.34), vec2f(0.12 + 0.17 * q.b.z), 0.0);
    o = mix(o, base * 0.45 + vec3f(0.16, 0.24, 0.3), vac * 0.75);
    // ER folds around the nucleus
    let nd = length(u - vec2f(0.08, -0.05));
    let folds = smoothstep(0.6, 0.95, sin(nd * 46.0 + 1.5 * sin(atan2(u.y, u.x) * 3.0))) * smoothstep(0.33, 0.38, nd) * (1.0 - smoothstep(0.52, 0.6, nd));
    o = mix(o, vec3f(0.55, 0.45, 0.85), folds * 0.55 * q.a.w);
    for (var i = 0u; i < 9u; i++) {
      let h = pcg(in.id * 31u + i);
      let a = 6.2831853 * (f32(i) + rnd(h)) / 9.0 + 0.15 * sin(C.time * 0.6 + f32(i));
      let at = vec2f(cos(a), sin(a)) * (0.6 + 0.17 * rnd(h + 1u));
      if (rnd(h + 2u) < q.a.y) {
        let g = blob(u, at, vec2f(0.15, 0.095), a + 1.3);
        o = mix(o, vec3f(0.16, 0.62, 0.17) + 0.12 * sin(dot(u - at, vec2f(cos(a), sin(a))) * 90.0), g);
      } else if (rnd(h + 3u) < q.a.x) {
        let g = blob(u, at, vec2f(0.125, 0.065), a + 1.2);
        o = mix(o, vec3f(0.95, 0.5, 0.22) + 0.18 * sin(dot(u - at, vec2f(-sin(a), cos(a))) * 80.0), g);
      } else {
        let g = blob(u, at, vec2f(0.05), 0.0);
        o = mix(o, vec3f(0.85, 0.3, 0.5), g * q.b.y);
      }
    }
    let nuc = blob(u, vec2f(0.08, -0.05), vec2f(0.31, 0.29), 0.0);
    o = mix(o, vec3f(0.36, 0.26, 0.62), nuc);
    o = mix(o, vec3f(0.17, 0.1, 0.36), blob(u, vec2f(0.13, -0.1), vec2f(0.12), 0.0));
    c = mix(c, o, detail);
  }
  return vec4f(c * in.light * 1.35, 1.0);
}
