// The look of living things: dark see-through bodies, lit from within.
//
// Colours of parts are the same in every species, so they can be learned. The body around them has the
// colour of its species. Light is strong only where something works, and the rest stays dark.

var<private> px: f32;              // one pixel, in cell radii
var<private> lamp: vec2f;          // where light comes from, seen from the cell

// A line or edge that stays smooth at every zoom, and fades instead of flickering when it gets too thin.
fn line(d: f32, w: f32, p: f32) -> f32 { return clamp((w - d) / p + 0.5, 0.0, 1.0) * min(1.0, 2.0 * w / p); }
fn edge(d: f32, p: f32) -> f32 { return clamp(0.5 - d / p, 0.0, 1.0); }
// How well a pattern of this many repeats per radius can be seen.
fn seen(repeats: f32, p: f32) -> f32 { return 1.0 - smoothstep(0.18, 0.5, repeats * p); }
fn smin(a: f32, b: f32, k: f32) -> f32 {
  let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
  return mix(b, a, h) - k * h * (1.0 - h);
}
// Whether the player wants to see this species, while the others fade.
fn spotted(id: u32) -> bool {
  let s = cells[id].species & 65535u;
  return ((C.spot[s >> 7u][(s >> 5u) & 3u] >> (s & 31u)) & 1u) == 1u;
}
// How visible a cell is then.
fn there(id: u32) -> f32 { return select(1.0 - 0.95 * C.lit, 1.0, spotted(id)); }
fn in_list(n: u32, which: u32) -> u32 { return list[which * C.capacity + n]; }

// ---- far away: one glowing dot ----
struct Far { @builtin(position) clip: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat) color: vec3f, @location(2) @interpolate(flat) core: f32, @location(3) @interpolate(flat) there: f32, @location(4) @interpolate(flat) wide: f32 }
const HALO = 2.2;
@vertex fn far_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> Far {
  let id = in_list(n, 0u);
  let r = shown[id].radius;
  // Bacteria that shine together light up the water around them, so a crowd of them looks milky.
  let wide = 1.0 + 8.0 * f32(species[TABLE + id].kind == 3u) * smoothstep(0.5, 1.0, cells[id].flash);
  let q = corner(v) * HALO * wide;
  // Whom the player looks for is easy to find, also from far away.
  let glow = select(0.0, C.lit, spotted(id));
  let size = max(r, (0.8 + 1.0 * glow) / C.zoom);
  // Dots smaller than a pixel are dimmed instead, so crowds stay readable.
  let cover = mix(min(pow(r * C.zoom / 0.8, 2.0), 1.0), 1.0, glow);
  let sp = TABLE + id;
  let heat = shown[id].energy * (0.3 + 0.7 * cover);
  // The light of living things is blue.
  let shine = clamp(2.0 * (shown[id].energy - 1.3), 0.0, 1.0);
  return Far(clip(place_at(shown[id].pos) + q * size), q, mix(mix(bleach(sickly(body_color(sp), shown[id].health), id), strain_color(cells[id].strain), 0.7 * sick(id)), vec3f(0.12, 0.5, 1.0), 0.7 * shine) * heat * (1.0 + 0.9 * glow), (0.05 + 0.12 * glow) * heat, there(id), wide);
}
@fragment fn far_fs(in: Far) -> @location(0) vec4f {
  let d = dot(in.uv, in.uv);
  let a = 1.0 - smoothstep(0.5, 1.25, d);
  let halo = max(exp(-d * 1.1 / (in.wide * in.wide)) - 0.0048, 0.0);
  // The milky light covers what is behind it a little, so a dense crowd settles at a dim glow instead of adding up to white.
  let milk = halo * f32(in.wide > 1.5);
  return vec4f(in.color * (0.62 * a + 0.16 * halo / (in.wide * in.wide)) + vec3f(0.008, 0.026, 0.034) * milk + in.core * a, max(a * 0.7, 0.13 * milk)) * in.there;
}
// The sea is joined at its sides, so a cell is drawn at whichever of its places is nearer.
fn place_at(p: vec2f) -> vec2f {
  return vec2f(p.x - C.world.x * round((p.x - C.center.x) / C.world.x), p.y);
}

// ---- tails ----
struct Tail {
  @builtin(position) clip: vec4f, @location(0) uv: vec2f,
  @location(1) @interpolate(flat) color: vec3f, @location(2) @interpolate(flat) wave: vec4f,
  @location(3) @interpolate(flat) there: f32,
}
const TAIL_WIDE = 0.62;
fn tail(v: u32, id: u32) -> Tail {
  let r = shown[id].radius;
  let q = corner(v);
  let units = cells[id].org[FLAGELLA];
  let share = f32(units) / 40.0;
  let len = r * (1.8 + 1.5 * clamp(share, 0.0, 1.2)) * select(0.0, 1.0, units > 1) * (1.0 - cells[id].rest);
  // It is rooted just inside the skin, also while the cell stretches.
  let give = dot(shown[id].soft_a, vec4f(1.0, 0.0, -1.0, 0.0)) + dot(shown[id].soft_b, vec4f(1.0, 0.0, -1.0, 0.0));
  let root = r * (0.9 * (1.0 + give) + 0.75 * pinch(cells[id].divide));
  var local = vec2f(-root - (q.x * 0.5 + 0.5) * len, q.y * r * TAIL_WIDE);
  // The tail may sit anywhere from behind to in front, and then follows the edge of the body there.
  let at = species[TABLE + id].rear * 3.1415927;
  if (at > 0.05 && cells[id].divide <= 0.0) {
    let u = vec2f(-cos(at), -sin(at));
    let edge_at = r * 0.9 * (1.0 + dot(shown[id].soft_a.xy, vec2f(cos(2.0 * at), sin(2.0 * at))));
    local = rot(at) * vec2f(-edge_at - (q.x * 0.5 + 0.5) * len, q.y * r * TAIL_WIDE);
  }
  // A bridge to another bacterium, through which a ring of DNA comes over. Both hold still for that.
  if (cells[id].habit > 0.0 && species[TABLE + id].kind == 3u) {
    let who = min(u32(cells[id].habit) - 1u, arrayLength(&cells) - 1u);
    var to = shown[who].pos - shown[id].pos;
    to.x -= C.world.x * round(to.x / C.world.x);
    let whole = max(length(to), 0.01);
    let far = whole - r * 0.8 - shown[who].radius * 0.8;
    let u = to / whole;
    let here = select(0.0, 1.0, cells[who].alive == 1u && far < 5.0);
    let along = place_at(shown[id].pos) + u * (r * 0.8 + max(far, 0.1) * (q.x * 0.5 + 0.5)) + vec2f(-u.y, u.x) * q.y * r * TAIL_WIDE;
    return Tail(clip(along), vec2f(q.x * 0.5 + 0.5, q.y), mix(body_color(TABLE + id), vec3f(0.55, 0.9, 1.0), 0.6) * (0.4 + shown[id].energy), vec4f(shown[id].beat, r, max(far, 0.1), -1.0), there(id) * here);
  }
  // A stalk holds on to the ground, and the cell has no use for its tail then.
  if (cells[id].anchor_y > 0.0) {
    var to = vec2f(cells[id].anchor_x, cells[id].anchor_y) - shown[id].pos;
    to.x -= C.world.x * round(to.x / C.world.x);
    let far = max(length(to), 0.01);
    let u = to / far;
    let from_ = min(r * 0.85, far * 0.9);
    let along = place_at(shown[id].pos) + u * mix(from_, far, q.x * 0.5 + 0.5) + vec2f(-u.y, u.x) * q.y * r * TAIL_WIDE;
    return Tail(clip(along), vec2f(q.x * 0.5 + 0.5, q.y), sickly(hue(species[TABLE + id].hue), shown[id].health) * shown[id].energy, vec4f(shown[id].beat, r, max(far - from_, 0.01), 0.0), there(id));
  }
  let p = place_at(shown[id].pos) + rot(shown[id].angle) * local;
  return Tail(clip(p), vec2f(q.x * 0.5 + 0.5, q.y), sickly(body_color(TABLE + id), shown[id].health) * shown[id].energy,
    vec4f(shown[id].beat, r, len, select(1.0, 2.0, units > 45)), there(id));
}
@vertex fn tail_mid_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> Tail { return tail(v, in_list(n, 1u)); }
@vertex fn tail_near_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> Tail { return tail(v, in_list(n, 2u)); }
@fragment fn tail_fs(in: Tail) -> @location(0) vec4f {
  let half = in.wave.y * TAIL_WIDE;
  let p = 1.0 / (C.zoom * half);
  var light = 0.0; var solid = 0.0; var core = 0.0;
  if (in.wave.w < 0.0) {
    // The bridge: a thin tube, and the ring of DNA that slides over from the other cell.
    let d = abs(in.uv.y - 0.05 * sin(in.uv.x * 3.1415927));
    let tube = line(abs(d - 0.11), 0.03, p) + 0.35 * line(d, 0.11, p);
    let at = 1.0 - fract(C.time * 0.35 + in.wave.y);
    let ring = length(vec2f((in.uv.x - at) * in.wave.z / half, in.uv.y));
    let bead = line(abs(ring - 0.15), 0.05, p) + 0.5 * exp(-ring * 7.0);
    return vec4f(in.color * tube * 0.8 + vec3f(1.0, 0.75, 0.25) * bead, 0.5 * line(d, 0.13, p)) * in.there;
  }
  if (in.wave.w == 0.0) {
    // The stalk: a clear tube with a thread inside, wider at its foot.
    let d = abs(in.uv.y - 0.06 * sin(in.uv.x * 6.0 + C.time * 0.6) * in.uv.x * (1.0 - in.uv.x) * 4.0);
    let w = 0.10 + 0.16 * smoothstep(0.8, 1.0, in.uv.x);
    let tube = line(d, w, p);
    let rim = line(abs(d - w), 0.018, p);
    let thread = line(abs(in.uv.y - 0.05 * sin(in.uv.x * 22.0)), 0.02, p);
    return vec4f(in.color * (0.12 * tube + 0.55 * rim + 0.6 * thread), 0.5 * tube) * in.there;
  }
  for (var i = 0.0; i < in.wave.w; i += 1.0) {
    let phase = in.uv.x * 9.0 - in.wave.x + i * 2.4;
    let grow = smoothstep(0.0, 0.45, in.uv.x) * 0.55;
    let lean = (i - 0.5 * (in.wave.w - 1.0)) * 0.55;
    let y = sin(phase) * grow + lean * in.uv.x;
    let slope = (cos(phase) * 9.0 * grow + lean) * half / max(in.wave.z, 0.01);
    let d = abs(in.uv.y - y) / sqrt(1.0 + slope * slope);
    let w = 0.06 * (1.0 - in.uv.x * 0.7);
    let a = line(d, w, p);
    // Light runs down the whip with each beat.
    let pulse = 0.55 + 0.45 * sin(phase * 0.5 + 1.0);
    let fade = 1.0 - smoothstep(0.55, 1.0, in.uv.x);
    light += (a * (0.35 + 0.5 * pulse) + 0.06 * exp(-d * 9.0) * (1.0 - smoothstep(0.75, 1.0, abs(in.uv.y)))) * fade;
    core += line(d, w * 0.35, p) * pulse * fade * smoothstep(3.0, 8.0, 0.1 / p);
    solid = max(solid, a * fade);
  }
  return vec4f(in.color * light * 0.8 + (in.color + 0.12) * core * 0.5, solid * 0.55) * in.there;
}

// ---- bodies ----
struct Body {
  @builtin(position) clip: vec4f, @location(0) p: vec2f,          // position in cell radii, front = +x
  @location(1) @interpolate(flat) id: vec2u,                      // the cell, and its place in the near list
  @location(2) @interpolate(flat) base: vec3f,
  @location(3) @interpolate(flat) a: vec4f,                       // energy, nucleus, pinch, units
  @location(4) @interpolate(flat) b: vec4f,                       // chloroplasts, mitochondria, lysosomes, their size
  @location(5) @interpolate(flat) c: vec4f,                       // radius in pixels, light, rest, wall
  @location(6) @interpolate(flat) soft_a: vec4f, @location(7) @interpolate(flat) soft_b: vec4f,
  @location(8) @interpolate(flat) prey: vec4f,                    // its colour, and the size of its bubble
}
fn body_vs(v: u32, id: u32, slot: u32) -> Body {
  var units = 1;
  for (var k = 0u; k < PARTS; k++) { units += cells[id].org[k]; }
  let b = f32(units);
  let t = pinch(cells[id].divide);
  let r = shown[id].radius;
  // A cell that pinches in two becomes round first. Bulges need a larger picture.
  let soft_a = shown[id].soft_a * (1.0 - t); let soft_b = shown[id].soft_b * (1.0 - t);
  let bulge = min(length(soft_a.xy) + length(soft_a.zw) + length(soft_b.xy) + length(soft_b.zw), 0.45);
  let q = corner(v) * vec2f(mix(1.45, 2.2, t), 1.45) * (1.0 + bulge);
  let unit = unit_of(b);
  let p = place_at(shown[id].pos) + rot(shown[id].angle) * q * r;
  return Body(clip(p), q, vec2u(id, slot), body_color(TABLE + id),
    vec4f(shown[id].energy, nucleus_of(cells[id].org[NUCLEUS], b), t, b),
    vec4f(f32(cells[id].org[CHLOROPLASTS]) / unit, f32(cells[id].org[MITOCHONDRIA]) / unit, f32(cells[id].org[LYSOSOMES]) / (unit * 0.9), 1.22 * sqrt(0.42 * unit / b)),
    vec4f(r * C.zoom, cells[id].light, cells[id].rest, clamp(f32(cells[id].org[WALL]) / b * 14.0, 0.0, 1.0)), soft_a, soft_b, prey_of(id, b));
}
@vertex fn mid_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> Body { return body_vs(v, in_list(n, 1u), 0u); }
@vertex fn near_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> Body { return body_vs(v, in_list(n, 2u), n); }

// Everything is drawn into a round cell, and this bends it into its real shape.
fn bent(raw: Body) -> Body { var in = raw; in.p = soften(raw.p, raw.soft_a, raw.soft_b); return in; }
fn drop_shape(p: vec2f, t: f32) -> f32 {
  let far = t * 0.95;
  let r = mix(1.0, 0.8, t);
  if (t <= 0.0) { return length(p) - r; }
  return smin(length(p - vec2f(far, 0.0)), length(p + vec2f(far, 0.0)), 0.001 + 0.55 * (1.0 - t)) - r;
}
const GREEN = vec3f(0.05, 0.62, 0.10);
const EMBER = vec3f(1.0, 0.27, 0.035);
const ROSE = vec3f(0.95, 0.05, 0.32);
const VIOLET = vec3f(0.42, 0.13, 1.0);

// Spikes: stiff needles all around, thick at the skin and sharp at the end. They fold away in a cyst.
fn spines(p: vec2f, d: f32, id: u32, px: f32) -> f32 {
  let have = species[TABLE + id].spikes * (1.0 - cells[id].rest);
  if (have < 0.05 || d < -0.02) { return 0.0; }
  let n = floor(11.0 + 9.0 * have);
  let k = (atan2(p.y, p.x) / 6.2831853 + 0.5) * n;
  let long = (0.16 + 0.26 * have) * (0.8 + 0.2 * rnd(u32(k) * 91u + cells[id].seed));
  let x = abs(fract(k) - 0.5) / n * 6.2831853 * length(p);
  let up = clamp(d / long, 0.0, 1.0);
  return line(x, 0.03 * (1.0 - up) + 0.002, px) * (1.0 - smoothstep(0.92, 1.0, up)) * (1.1 - 0.5 * up);
}

// ---- middle: a lit drop with a soft light for each large part ----
fn mid_look(in: Body, p: vec2f) -> vec4f {
  let t = in.a.z; let g = in.a.x;
  let d = drop_shape(p, t);
  let pix = 1.0 / in.c.x;
  let inside = edge(d, 1.5 * pix);
  let halo = exp(-max(d, 0.0) * 6.5) * (1.0 - smoothstep(0.15, 0.44, d)) * step(0.0, d);
  let deep = clamp(-d, 0.0, 1.0);
  let dome = sqrt(max(1.0 - (1.0 - deep) * (1.0 - deep), 0.0));
  var o = in.base * (0.05 + 0.07 * dome + 0.95 * pow(1.0 - dome, 2.2)) * g;
  o *= 1.0 - 0.45 * in.c.w * (1.0 - smoothstep(0.07, 0.07 + 2.0 * pix, deep));
  // It is a drop, not a disc: light falls on it from above, shines through and gathers at the other side.
  let above = rot(-shown[in.id.x].angle) * vec2f(-0.4, -0.92);
  let round_ = p / max(length(p), 0.05) * (1.0 - dome);
  let facing = dot(round_, above);
  let ball = 1.0 + 0.55 * facing;
  let u = (p - vec2f(select(-1.0, 1.0, p.x > 0.0) * 0.95 * t, 0.0)) / mix(1.0, 0.8, t);
  let small = cells[in.id.x].seed;
  let n = min(u32(round(in.b.x + in.b.y + in.b.z)), 9u);
  for (var i = 0u; i < n; i++) {
    let q = u - spot(small, i);
    let k = f32(i);
    let tone = select(select(ROSE, EMBER, k < in.b.x + in.b.y), GREEN * (0.4 + 0.8 * in.c.y), k < in.b.x);
    o += tone * exp(-dot(q, q) / (in.b.w * in.b.w * 0.5)) * 0.62 * inside;
  }
  if (in.a.y > 0.0) {
    let e = length(u - NUCLEUS_AT) / in.a.y;
    let body = 1.0 - smoothstep(0.75, 1.15, e);
    o = mix(o, VIOLET * (0.24 + 0.3 * smoothstep(0.4, 0.95, e)) + vec3f(0.5, 0.15, 0.5) * exp(-e * e * 7.0) * 0.7, body * 0.9);
  } else {
    o += VIOLET * exp(-dot(u, u) * 14.0) * 0.4;
  }
  if (in.prey.w > 0.0) {
    let e = length(u - way(0.95) * 0.5) / in.prey.w;
    o = mix(o, in.prey.rgb * (0.35 + 0.6 * smoothstep(0.35, 0.85, e)) + CRUMB * 0.12, (1.0 - smoothstep(0.85, 1.15, e)) * 0.9);
  }
  let chalk = clamp(5.0 * f32(cells[in.id.x].shell) / in.a.w, 0.0, 1.0);
  o = mix(o, vec3f(0.62, 0.6, 0.52) * g, chalk * (1.0 - smoothstep(0.08, 0.16, deep)) * 0.8);
  o = o * ball + in.base * g * 0.22 * pow(max(-facing, 0.0), 2.0) + vec3f(0.5, 0.62, 0.62) * g * pow(clamp(1.0 - 2.6 * length(p / mix(1.0, 1.7, t) - above * 0.58), 0.0, 1.0), 2.0) * 0.5;
  let far = 1.0 - smoothstep(MID_AT, MID_AT * 2.2, in.c.x);
  o = mix(o, (in.base * 0.66 * g + 0.05 * g) * (1.0 + 1.1 * facing), far);
  let needles = spines(p, d, in.id.x, pix) * (1.0 - far) * (1.0 - inside);
  let film = species[TABLE + in.id.x].sea.w * (1.0 - smoothstep(0.1, 0.42, d)) * (1.0 - inside);
  return vec4f(o * inside + in.base * (halo * 0.085 + needles * 0.8 + film * 0.14) * g, inside * mix(0.8, 0.7, far));
}
@fragment fn mid_fs(raw: Body) -> @location(0) vec4f { let in = bent(raw); return tint(in, mid_look(in, in.p)); }
// Sick cells lose their colour.
fn sickly(c: vec3f, health: f32) -> vec3f {
  return mix(c, vec3f(dot(c, vec3f(0.33))) * vec3f(0.75, 0.68, 0.5), clamp(0.5 - health, 0.0, 0.5) * 1.5);
}
// Who has lost its chloroplasts to heat, glare or hunger turns pale, as bleached corals do.
fn bleach(c: vec3f, id: u32) -> vec3f {
  let want = species[TABLE + id].want[2].y;
  if (want <= 0.03) { return c; }
  var all = 1;
  for (var k = 0u; k < PARTS; k++) { all += cells[id].org[k]; }
  let left = f32(cells[id].org[CHLOROPLASTS]) / (want * f32(all));
  return mix(c, vec3f(dot(c, vec3f(0.33))) * vec3f(1.25, 1.2, 1.05), 0.75 * smoothstep(0.65, 0.2, left));
}
// How far a virus has taken over a cell, from 0 to 1. One that sleeps can't be seen.
fn sick(id: u32) -> f32 { return clamp(cells[id].virus, 0.0, 1.0) * f32(cells[id].health > 0.0); }
// A sick cell goes pale, spots in the colour of the virus spread over its skin, and shortly before it bursts it glows and quivers.
fn ill(o: vec4f, p: vec2f, id: u32, pix: f32) -> vec4f {
  let far = sick(id);
  if (far <= 0.0 || o.a <= 0.0) { return o; }
  let c = strain_color(cells[id].strain);
  // Close up the spots lie on the skin like stains on glass, so one can see what goes on inside.
  let clear = smoothstep(0.014, 0.005, pix) * smoothstep(1.0, 0.75, length(p));
  let pale = mix(o.rgb, vec3f(dot(o.rgb, vec3f(0.33))) * vec3f(1.05, 0.95, 0.85), (0.75 - 0.4 * clear) * smoothstep(0.1, 0.8, far));
  let seed = f32(cells[id].seed & 255u);
  let spots = smoothstep(0.62 - 0.32 * far, 0.72 - 0.25 * far, cloud(p * 3.4 + seed)) * smoothstep(0.05, 0.4, far);
  let last = smoothstep(0.75, 1.0, far) * (0.6 + 0.4 * sin(C.time * 9.0 + seed));
  let rim = smoothstep(0.7, 0.95, length(p)) * (0.25 * far + last);
  return vec4f(pale * (1.0 - 0.6 * spots * (1.0 - 0.7 * clear)) + c * (0.5 * spots * (1.0 - 0.8 * clear) + 0.7 * rim) * o.a, o.a);
}
// The chosen cell gets a ring.
fn tint(in: Body, c: vec4f) -> vec4f {
  var o = ill(c, in.p, in.id.x, 1.0 / in.c.x);
  o = vec4f(bleach(sickly(o.rgb, shown[in.id.x].health), in.id.x), o.a);
  if (C.lit > 0.0) { o = select(o * there(in.id.x), vec4f(o.rgb * (1.0 + 0.3 * C.lit), o.a), spotted(in.id.x)); }
  // Whoever has parasites is easier to look through, so that they can be seen.
  o.a *= 1.0 - 0.6 * min(cells[in.id.x].lodgers, 1.0);
  if (in.id.x == C.selected) {
    let pix = 1.0 / in.c.x;
    let d = drop_shape(in.p, in.a.z) - 0.3;
    let dash = smoothstep(-0.2, 0.2, sin(atan2(in.p.y, in.p.x) * 24.0 + C.time * 1.2) + 0.5);
    let ring = line(abs(d), 0.9 * pix, pix) * dash;
    o += vec4f(vec3f(0.75, 1.3, 1.2) * ring, ring);
  }
  return o;
}

// ---- near: every part ----
struct Ink { c: vec3f, a: f32, glow: vec3f }     // light of the part itself, how solid it is, and light around it

// The small bright spot where light from above is mirrored.
fn shine_at(toward: f32, z: f32, sharp: f32) -> f32 { return pow(clamp(toward * 0.62 + z * 0.78, 0.0, 1.0), sharp); }
// A clear drop: thick in the middle, bright where its skin curves away, with a small shine.
fn bead(q: vec2f, n: vec2f, core: vec3f, skin: vec3f) -> vec3f {
  let z = sqrt(max(1.0 - dot(q, q), 0.0));
  let shine = shine_at(dot(n, lamp), z, 26.0);
  return core * (0.3 + 0.7 * z) * (0.8 + 0.35 * dot(n, lamp)) + skin * pow(1.0 - z, 1.8) + (skin * 0.5 + 0.35) * shine * 0.8;
}
fn around(r: f32, c: vec3f, reach: f32) -> vec3f {
  return c * exp(-max(r - 1.0, 0.0) * reach) * (1.0 - smoothstep(1.2, 1.5, r));
}
// Distance to the nearest of many tangled threads.
fn strand(p: vec2f) -> f32 {
  let f = cloud(p) - 0.5;
  let slope = vec2f(cloud(p + vec2f(0.04, 0.0)) - 0.5 - f, cloud(p + vec2f(0.0, 0.04)) - 0.5 - f) / 0.04;
  let steep = length(slope);
  return abs(f) / max(steep, 0.1) + 0.2 * (1.0 - smoothstep(0.15, 0.5, steep));
}
// Distance to the nearest wall between random cells, and a number for the cell itself.
fn walls(p: vec2f) -> vec2f {
  let i = floor(p); let f = fract(p);
  var a = 9.0; var b = 9.0; var id = 0.0;
  for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
    let o = vec2f(f32(x), f32(y));
    let h = pcg(u32(i32(i.x) + x + 5000) * 7919u + u32(i32(i.y) + y + 5000));
    let v = o + 0.15 + 0.7 * vec2f(rnd(h), rnd(h + 1u)) - f;
    let d = length(v);
    if (d < a) { b = a; a = d; id = rnd(h + 2u); } else if (d < b) { b = d; }
  } }
  return vec2f(b - a, id);
}

fn nucleus(q: vec2f, r: f32, p: f32, part: Part) -> Ink {
  let seed = vec2f(f32(part.seed & 63u), f32((part.seed >> 6u) & 63u));
  let a = atan2(q.y, q.x);
  let z = sqrt(max(1.0 - r * r, 0.0));
  // Chromatin: a tangle of threads, packed tighter along the wall.
  let w = q * 3.2 + seed + 0.9 * (vec2f(cloud(q * 3.0 + seed), cloud(q * 3.0 - seed + 40.0)) - 0.5);
  let t1 = abs(cloud(w * 1.6) - 0.5) * 2.0;
  let t2 = abs(cloud(w * 3.7 + 9.0) - 0.5) * 2.0;
  let threads = (1.0 - smoothstep(0.02, 0.26, t1)) * 0.75 + (1.0 - smoothstep(0.02, 0.3, t2)) * 0.5 * seen(12.0, p);
  let beads = 0.72 + 0.28 * sin(cloud(w * 1.1) * 90.0) * seen(30.0, p);
  let packed_in = smoothstep(0.62, 0.9, r) * (0.35 + 0.65 * cloud(vec2f(a * 2.6 + seed.x, 3.0)));
  var c = VIOLET * (0.05 + 0.06 * z) + vec3f(0.42, 0.2, 1.05) * threads * beads * (0.32 + 0.28 * part.lit) + vec3f(0.35, 0.12, 0.85) * packed_in * 0.4;
  // The envelope is double, and pierced by pores.
  let pores = smoothstep(0.55, 0.95, cos(a * 26.0)) * seen(9.0, p);
  let skin = line(abs(r - 0.965), 0.018, p) + 0.7 * line(abs(r - 0.905), 0.012, p);
  c += vec3f(0.55, 0.4, 1.2) * skin * (1.0 - 0.85 * pores) * 0.85;
  c += vec3f(0.8, 0.85, 1.3) * pores * line(abs(r - 0.935), 0.04, p) * 0.8;
  // Pores on the side that faces us.
  let face = walls(q * 5.5 + seed);
  c += vec3f(0.5, 0.45, 1.0) * (1.0 - smoothstep(0.0, 0.06, abs(face.x - 0.75))) * 0.10 * z * seen(20.0, p);
  if ((part.seed & 0x80000000u) != 0u) {
    // The more it has to build, the larger it is.
    let m = (q - vec2f(0.26, -0.22)) / mix(0.24, 0.42, f32((part.seed >> 24u) & 127u) / 127.0);
    let mr = length(m) + 0.07 * (cloud(m * 2.0 + seed) - 0.5);
    let grain = 0.75 + 0.5 * cloud(m * 5.0 + seed);
    c = mix(c, vec3f(0.95, 0.16, 0.78) * grain * grain * (0.16 + 0.52 * sqrt(max(1.0 - mr * mr, 0.0))), 1.0 - smoothstep(0.82, 1.0, mr));
    c += vec3f(0.6, 0.12, 0.6) * exp(-max(mr - 0.9, 0.0) * 4.5) * 0.14;
  }
  let shine = shine_at(dot(q, lamp), z, 30.0);
  return Ink(c + vec3f(0.5, 0.45, 0.8) * shine * 0.22, edge(r - 1.0, p) * 0.97, around(r, VIOLET * 0.15, 5.0));
}
// Loose DNA of simple cells: one long folded loop.
fn loose_dna(q: vec2f, r: f32, p: f32, part: Part) -> Ink {
  let s = vec2f(f32(part.seed & 63u), f32((part.seed >> 6u) & 63u));
  let w = q * 2.3 + s + 0.7 * vec2f(cloud(q * 2.6 + s + C.time * 0.05), cloud(q * 2.6 - s - C.time * 0.04 + 50.0));
  let f1 = strand(w * 1.6) / 1.6;
  let f2 = strand(w * 2.7 + 7.0) / 2.7;
  let room = 1.0 - smoothstep(0.45, 1.0, r + 0.5 * (cloud(q * 2.0 + s) - 0.5));
  let k = (1.0 - smoothstep(0.02, 0.055 + p, f1)) + 0.75 * (1.0 - smoothstep(0.015, 0.045 + p, f2)) + 0.25 * exp(-f1 * 9.0);
  let twist = 0.7 + 0.3 * sin((w.x + w.y) * 38.0) * seen(16.0, p);
  let free = Ink((vec3f(0.62, 0.32, 1.3) * k * twist * 0.62 + VIOLET * 0.10) * room, room * 0.75, vec3f(0.0));
  if (part.lit <= 0.0) { return free; }
  // As a crystal: straight rows of it, layer upon layer, with protein between them.
  let e = max(abs(q.x) * 0.87 + abs(q.y) * 0.5, abs(q.y));
  let whole = 1.0 - smoothstep(0.80 - p, 0.80 + p, e);
  let rows = line(abs(fract(q.y * 5.0) - 0.5), 0.16, p * 5.0) * (0.75 + 0.25 * sin(q.x * 44.0 + 3.14159 * floor(q.y * 5.0)) * seen(14.0, p));
  let solid_ = (vec3f(0.55, 0.30, 1.25) * rows * 0.7 + vec3f(0.16, 0.10, 0.42)) * (1.0 + 0.35 * dot(q, lamp)) + vec3f(0.7, 0.55, 1.3) * line(abs(e - 0.79), 0.025, p) * 0.6;
  return Ink(mix(free.c, solid_ * whole, part.lit), mix(free.a, whole * 0.95, part.lit), vec3f(0.0));
}
// Folded sheets around the nucleus, studded with ribosomes.
fn rough_er(q: vec2f, r: f32, p: f32, part: Part) -> Ink {
  let start = part.lit;                          // where the nucleus ends
  let wide = 1.0 - start;
  let a = atan2(q.y, q.x);
  let s = f32(part.seed & 63u);
  let bend = 0.55 * (cloud(vec2f(cos(a), sin(a)) * 2.2 + s) - 0.5) + 0.1 * sin(a * 9.0 + s);
  let f = (r - start) / wide * 4.0 + bend;
  let k = floor(f);
  // Each sheet covers only part of the way around.
  let there = smoothstep(0.34, 0.46, cloud(vec2f(cos(a), sin(a)) * 1.7 + vec2f(k * 7.3 + s, k * 3.1)) + 0.16 - 0.05 * k);
  let room = smoothstep(start + 0.02, start + 0.07, r) * (1.0 - smoothstep(0.93, 1.0, r));
  let h = fract(f) - 0.5;
  let pf = p * 4.0 / wide;
  let skin = line(abs(abs(h) - 0.2), 0.05, pf);
  let lumen = 1.0 - smoothstep(0.16, 0.24, abs(h));
  var c = vec3f(0.07, 0.15, 1.0) * lumen * 0.30 + vec3f(0.16, 0.36, 1.25) * skin * 0.62;
  let turn = a * (14.0 + 5.0 * k) + k * 2.0;
  let bead_d = length(vec2f((fract(turn) - 0.5) * r / (14.0 + 5.0 * k) * 4.0 / wide, abs(h) - 0.33));
  c += vec3f(0.6, 0.85, 1.4) * line(bead_d, 0.085, pf) * 0.85 * seen(4.0 / wide, p);
  return Ink(c * there * room, there * room * max(lumen, skin) * 0.8, vec3f(0.0));
}
// A net of smooth tubes.
fn smooth_er(q: vec2f, r: f32, p: f32, part: Part) -> Ink {
  let s = vec2f(f32(part.seed & 31u), f32((part.seed >> 5u) & 31u));
  let w = walls(q * 2.7 + s + 0.5 * vec2f(cloud(q * 3.0 + s + C.time * 0.06), cloud(q * 3.0 + s + 20.0)));
  let room = 1.0 - smoothstep(0.62, 0.98, r + 0.3 * (cloud(q * 2.5 + s) - 0.5));
  let tube = 1.0 - smoothstep(0.10, 0.10 + 0.08 + p * 2.7, w.x);
  let hollow = 1.0 - smoothstep(0.0, 0.10, w.x);
  let c = vec3f(0.05, 0.62, 0.72) * tube * 0.55 + vec3f(0.3, 1.0, 1.0) * smoothstep(0.35, 0.95, tube) * (1.0 - hollow) * 0.45;
  return Ink(c * room, tube * room * 0.8, vec3f(0.0));
}
// A stack of curved plates with swollen rims, where packages bud off.
fn golgi(q: vec2f, r: f32, p: f32, part: Part) -> Ink {
  let y = q.y + 0.55 * q.x * q.x - 0.08;
  var c = vec3f(0.0); var a = 0.0;
  for (var i = 0; i < 5; i++) {
    let k = f32(i);
    let at = (k - 2.0) * 0.215;
    let wide = 0.88 - 0.09 * k + 0.05 * sin(k * 2.4 + f32(part.seed & 7u));
    let x = abs(q.x + 0.05 * sin(k * 3.1 + f32(part.seed & 15u)));
    let rim = smoothstep(wide - 0.3, wide, x);
    let thick = 0.052 + 0.045 * rim;
    let d = length(vec2f(max(x - wide + thick, 0.0), y - at)) - thick;
    let body = edge(d, p);
    let tone = mix(vec3f(1.0, 0.66, 0.10), vec3f(1.0, 0.30, 0.16), k / 4.0);
    let inner = clamp(-d / thick, 0.0, 1.0);
    c = mix(c, tone * (0.30 + 0.75 * (1.0 - inner) * (1.0 - inner) + 0.3 * rim), body);
    a = max(a, body);
  }
  // Buds along the rims.
  for (var i = 0; i < 6; i++) {
    let h = pcg(part.seed + u32(i) * 7u);
    let x = select(-1.0, 1.0, (i & 1) == 0) * (0.80 + 0.13 * rnd(h));
    let v = q - vec2f(x, (rnd(h + 1u) - 0.5) * 0.85 - 0.45 * x * x);
    let b = length(v) / 0.075;
    if (b < 1.2) { let e = edge(b - 1.0, p / 0.075); c = mix(c, bead(v / 0.075, v / 0.075, vec3f(0.9, 0.5, 0.12), vec3f(1.0, 0.75, 0.3)), e); a = max(a, e); }
  }
  return Ink(c * (0.65 + 0.5 * part.lit), a * 0.95, around(length(q * vec2f(0.95, 1.3)) + 0.25, vec3f(0.5, 0.25, 0.04) * 0.22, 4.0));
}
// The spindle: threads from both ends that hold the chromosomes.
fn spindle(p0: vec2f, part: Part) -> Ink {
  let t = pinch(part.lit);
  let side = select(-1.0, 1.0, p0.x > 0.0);
  let x = abs(p0.x);
  let pole = 0.62 + t * 0.6;
  let apart = smoothstep(0.42, 0.7, part.lit);
  let plate = apart * (0.36 + t * 0.55);
  var c = vec3f(0.0);
  // From the end to the plate, bowed like a barrel.
  let u = clamp((pole - x) / max(pole - plate, 0.01), 0.0, 1.0);
  if (x < pole && x > plate - 0.01) {
    let wide = 0.40 * (1.0 - 0.35 * apart) * sin(u * 1.5708) + 0.003;
    let k = p0.y / wide * 4.5;
    let d = abs(fract(k) - 0.5) / 4.5 * wide;
    c += vec3f(0.2, 0.95, 0.75) * line(d, 0.0045, px) * step(abs(k), 4.5) * (0.55 + 0.3 * sin(u * 26.0 - C.time * 3.0));
  }
  // Threads left between the parted halves.
  if (x < plate && apart > 0.0) {
    let k = p0.y / (0.24 * (1.0 - 0.8 * t)) * 3.5;
    c += vec3f(0.12, 0.6, 0.5) * line(abs(fract(k) - 0.5) / 3.5 * 0.24, 0.003, px) * step(abs(k), 3.5) * apart * 0.5;
  }
  // Short rays around each end, and the pair of centrioles in it.
  let v = p0 - vec2f(side * pole, 0.0);
  let r = length(v);
  let rays = smoothstep(0.75, 1.0, cos(atan2(v.y, v.x) * 14.0)) * exp(-r * 13.0);
  c += vec3f(0.3, 1.0, 0.8) * rays * 0.7 + vec3f(0.7, 1.2, 1.1) * (1.0 - smoothstep(0.018, 0.03, r)) + vec3f(0.1, 0.6, 0.5) * exp(-r * 18.0) * 0.6;
  return Ink(vec3f(0.0), 0.0, c);
}
fn chromosome(q: vec2f, p: f32, part: Part) -> Ink {
  // Two joined copies form an X. Once pulled apart, each arm trails behind like a V.
  let apart = abs(part.lit);
  let x = abs(q.x);
  let y = q.y * -sign(part.lit + 1e-4);
  let joined = abs(abs(q.y) - 0.10 - 0.24 * x * x * 1.6);
  let trailing = abs(y * -1.0 + 0.55 * x - 0.15);
  let d = max(mix(joined, trailing, smoothstep(0.0, 0.4, apart)) - 0.145, x - 0.93);
  let a = edge(d, p);
  let bands = 0.78 + 0.22 * sin(q.x * 21.0) * seen(4.0, p);
  let inner = clamp(-d / 0.145, 0.0, 1.0);
  return Ink(vec3f(1.0, 0.36, 1.25) * (0.42 + 0.55 * inner) * bands, a, vec3f(0.55, 0.16, 0.8) * exp(-max(d, 0.0) * 5.0) * 0.20 * (1.0 - smoothstep(0.9, 1.45, length(q))));
}
// A bean with folded inner walls, where fuel is burnt.
fn mitochondrion(q0: vec2f, r0: f32, p: f32, part: Part) -> Ink {
  let bend = (f32(part.seed & 15u) / 15.0 - 0.5) * 0.5;
  let q = vec2f(q0.x, q0.y + bend * (q0.x * q0.x - 0.4));
  let half = 0.5;
  let d = length(vec2f(max(abs(q.x) - (1.0 - half), 0.0), q.y)) - half;
  let deep = clamp(-d / half, 0.0, 1.0);
  let dome = sqrt(max(1.0 - (1.0 - deep) * (1.0 - deep), 0.0));
  let work = part.lit * (0.86 + 0.14 * sin(C.time * 2.1 + f32(part.seed & 63u)));
  // Folds reach in from both walls in turn.
  let k = q.x * 4.6 + 0.35 * sin(q.y * 5.0 + f32(part.seed & 31u));
  let from_side = select(-1.0, 1.0, (i32(floor(k)) & 1) == 0);
  let long = smoothstep(-0.26, -0.18, from_side * q.y + 0.03);
  let fold = line(abs(fract(k) - 0.5), 0.15, p * 4.6) * long * smoothstep(0.1, 0.2, deep);
  var c = EMBER * (0.10 + 0.32 * dome * work);
  c += vec3f(1.15, 0.52, 0.11) * fold * (0.35 + 0.6 * work) * mix(0.55, 1.0, seen(4.6, p));
  c += vec3f(1.1, 0.42, 0.1) * (line(abs(d + 0.035), 0.03, p) + 0.6 * line(abs(d + 0.13), 0.02, p)) * 0.75;
  let n = vec2f(q.x * 0.3, q.y / half);
  c += vec3f(1.0, 0.75, 0.45) * shine_at(dot(n, lamp), dome, 24.0) * 0.35;
  return Ink(c, edge(d, p) * 0.96, EMBER * exp(-max(d, 0.0) * 5.5) * (1.0 - smoothstep(1.0, 1.48, r0)) * 0.26 * work);
}
// Stacks of green plates that catch light.
fn chloroplast(q: vec2f, r0: f32, p: f32, part: Part) -> Ink {
  // They still divide by themselves, as the bacteria did that they come from. So one in six has a waist.
  let waist = 1.0 - 0.5 * f32((part.seed >> 7u) % 6u == 0u) * exp(-18.0 * q.x * q.x);
  let e = q / vec2f(1.0, 0.64 * waist);
  let r = length(e);
  let z = sqrt(max(1.0 - r * r, 0.0));
  let s = f32(part.seed & 31u);
  let k = vec2f(q.x * 3.3 + 0.5 * floor(q.y * 3.0 + 0.5) + s * 0.1, q.y * 3.0 + 0.5);
  let v = (fract(k) - 0.5) * vec2f(1.0, 1.1);
  let stack = edge(max(abs(v.x) - 0.34, abs(v.y) - 0.38), p * 3.3) * smoothstep(0.93, 0.78, r + 0.1 * abs(v.x));
  let plates = 0.62 + 0.38 * sin(v.y * 44.0) * seen(21.0, p);
  let bridge = line(abs(v.y), 0.05, p * 3.0) * smoothstep(0.9, 0.7, r);
  let work = part.lit;
  var c = vec3f(0.012, 0.16, 0.035) * (0.6 + 0.6 * z);
  c += vec3f(0.03, 0.42, 0.06) * bridge * 0.6;
  c += vec3f(0.10, 0.95, 0.13) * stack * plates * (0.28 + 0.62 * work);
  c += vec3f(0.12, 0.85, 0.22) * (line(abs(r - 0.965), 0.022, p) + 0.55 * line(abs(r - 0.88), 0.014, p)) * 0.7;
  c += vec3f(0.6, 1.0, 0.6) * shine_at(dot(e, lamp), z, 26.0) * 0.28;
  // The drop in which the enzyme gathers, with a coat of starch.
  if ((part.seed & 0x80000000u) != 0u) {
    let d = length(e - vec2f(0.42, 0.05));
    c = mix(c, vec3f(0.10, 0.42, 0.14) * (0.7 + 0.5 * work), edge(d - 0.24, p * 1.3));
    c += vec3f(0.75, 0.95, 0.62) * line(abs(d - 0.26), 0.035, p) * 0.6;
  }
  return Ink(c, edge(r - 1.0, p * 1.3) * 0.96, around(r, GREEN * 0.24 * (0.4 + work), 4.0) * (1.0 - smoothstep(1.2, 1.5, r0)));
}
// Clear water store.
fn store(q: vec2f, r: f32, p: f32, part: Part) -> Ink {
  let z = sqrt(max(1.0 - r * r, 0.0));
  let shine = shine_at(dot(q, lamp), z, 60.0) + 0.35 * smoothstep(0.72, 0.9, r) * smoothstep(0.55, 1.0, -dot(q, lamp)) * smoothstep(1.0, 0.9, r);
  let c = vec3f(0.012, 0.05, 0.075) + vec3f(0.10, 0.52, 0.66) * pow(1.0 - z, 2.4) + vec3f(0.55, 0.95, 1.0) * line(abs(r - 0.975), 0.014, p) * 0.5 + vec3f(0.7, 1.0, 1.05) * shine * 0.6;
  return Ink(c, edge(r - 1.0, p) * 0.88, around(r, vec3f(0.03, 0.18, 0.22) * 0.3, 7.0));
}
// Swallowed food, breaking up.
fn food(q: vec2f, r: f32, p: f32, part: Part) -> Ink {
  let z = sqrt(max(1.0 - r * r, 0.0));
  let s = vec2f(f32(part.seed & 31u), f32((part.seed >> 5u) & 31u));
  let w = walls(q * 2.4 + s + 0.12 * sin(C.time * 0.5 + q.yx * 4.0));
  let bits = smoothstep(0.12, 0.32, w.x) * step(1.0 - 0.95 * part.lit, w.y + 0.12) * (1.0 - smoothstep(0.7, 0.92, r));
  let tone = mix(vec3f(0.55, 0.24, 0.05), vec3f(0.22, 0.42, 0.07), fract(w.y * 7.0));
  let c = vec3f(0.07, 0.032, 0.012) + tone * bits * 0.75 + vec3f(0.9, 0.42, 0.12) * pow(1.0 - z, 2.2) * 0.62 + vec3f(1.0, 0.65, 0.3) * line(abs(r - 0.965), 0.02, p) * 0.5
    + vec3f(1.0, 0.85, 0.6) * shine_at(dot(q, lamp), z, 40.0) * 0.35;
  return Ink(c, edge(r - 1.0, p) * 0.94, around(r, vec3f(0.5, 0.2, 0.04) * 0.2, 5.0));
}
fn lysosome(q: vec2f, r: f32, p: f32, part: Part) -> Ink {
  let grain = cloud(q * 4.5 + f32(part.seed & 63u) + C.time * 0.2 * part.lit);
  let c = bead(q, q, ROSE * (0.35 + 0.5 * part.lit) * (0.55 + 0.9 * smoothstep(0.35, 0.75, grain)), vec3f(1.0, 0.22, 0.5));
  return Ink(c, edge(r - 1.0, p) * 0.96, around(r, ROSE * 0.30 * (0.4 + part.lit), 3.4));
}
// Peroxisomes hold a crystal of enzyme.
fn peroxisome(q: vec2f, r: f32, p: f32, part: Part) -> Ink {
  let v = rot(f32(part.seed & 7u)) * q;
  let gem = max(abs(v.x), abs(v.y) * 1.25) + 0.35 * min(abs(v.x), abs(v.y));
  let lattice = 0.8 + 0.2 * sin(v.x * 34.0) * sin(v.y * 34.0) * seen(6.0, p);
  var c = bead(q, q, vec3f(0.36, 0.52, 0.03) * 0.5, vec3f(0.75, 0.95, 0.12));
  c = mix(c, vec3f(0.95, 1.1, 0.35) * (0.45 + 0.4 * part.lit) * lattice, edge(gem - 0.46, p));
  return Ink(c, edge(r - 1.0, p) * 0.96, around(r, vec3f(0.4, 0.55, 0.04) * 0.25 * (0.4 + part.lit), 3.4));
}
// The water pump: a bubble fed by a star of canals.
fn water_pump(q: vec2f, r: f32, p: f32, part: Part) -> Ink {
  let size = 0.16 + 0.56 * part.lit;
  let a = atan2(q.y, q.x);
  let k = a * 7.0 / 6.2831853;
  let side = abs(fract(k) - 0.5) * 6.2831853 / 7.0 * r;
  // The canals swell as the bubble empties.
  let w = 0.035 + 0.06 * (1.0 - part.lit) * smoothstep(0.95, 0.4, r);
  let canal = line(side, w, p) * step(size * 0.9, r) * (1.0 - smoothstep(0.85, 1.05, r));
  let b = r / size;
  let z = sqrt(max(1.0 - b * b, 0.0));
  let ball = edge(r - size, p);
  let bubble = vec3f(0.01, 0.06, 0.13) + vec3f(0.12, 0.62, 1.1) * pow(1.0 - z, 2.0) + vec3f(0.8, 1.0, 1.1) * shine_at(dot(q / size, lamp), z, 40.0) * 0.6;
  return Ink(mix(vec3f(0.10, 0.5, 0.95) * 0.75, bubble, ball), max(ball, canal) * 0.92, vec3f(0.02, 0.16, 0.32) * exp(-r * 2.6) * (1.0 - smoothstep(1.0, 1.5, r)) * 0.8);
}
fn starch(q0: vec2f, p: f32) -> Ink {
  let q = q0 / vec2f(1.0, 0.74);
  let r = length(q);
  let rings = 0.86 + 0.14 * sin(length(q - vec2f(0.3, 0.0)) * 24.0) * seen(5.0, p);
  return Ink(bead(q, q, vec3f(0.55, 0.62, 0.66) * rings, vec3f(0.55, 0.65, 0.75)), edge(r - 1.0, p * 1.2) * 0.96, around(r, vec3f(0.3, 0.36, 0.4) * 0.12, 5.0));
}
fn fat(q: vec2f, r: f32, p: f32, red: f32) -> Ink {
  return Ink(bead(q, q, mix(vec3f(0.95, 0.60, 0.08), vec3f(1.1, 0.12, 0.05), red) * 0.7, mix(vec3f(1.1, 0.75, 0.2), vec3f(1.2, 0.4, 0.25), red)), edge(r - 1.0, p) * 0.97, around(r, vec3f(0.6, 0.36, 0.04) * 0.24, 3.6));
}
fn vesicle(q: vec2f, r: f32, p: f32) -> Ink {
  let c = vec3f(0.35, 0.22, 0.05) + vec3f(1.15, 0.8, 0.32) * line(abs(r - 0.84), 0.13, p) + vec3f(1.2, 0.95, 0.5) * (1.0 - smoothstep(0.15, 0.5, r));
  return Ink(c * 0.85, edge(r - 1.0, p) * 0.95, around(r, vec3f(0.8, 0.45, 0.1) * 0.25, 3.2));
}
// Two short barrels at right angles.
fn centrosome(q: vec2f, r: f32, p: f32) -> Ink {
  let a = max(abs(q.x + 0.42) - 0.26, abs(q.y) - 0.6);
  let b = max(abs(q.x - 0.38) - 0.5, abs(q.y - 0.1) - 0.24);
  let d = min(a, b);
  let ribs = 0.7 + 0.3 * select(sin(q.y * 26.0), sin(q.x * 26.0), a < b) * seen(4.0, p);
  return Ink(vec3f(0.55, 1.15, 0.98) * ribs * 0.85, edge(d, p) * 0.95, vec3f(0.1, 0.5, 0.42) * exp(-r * 2.4) * (1.0 - smoothstep(1.0, 1.5, r)) * 0.8);
}
// A cup of red grains with a clear lens in front.
fn eyespot(q: vec2f, r: f32, p: f32, part: Part) -> Ink {
  let w = walls(q * 3.4 + 11.0);
  let cup = 1.0 - smoothstep(0.88, 0.98, r);
  var c = vec3f(1.1, 0.10, 0.02) * (0.25 + 0.85 * smoothstep(0.08, 0.4, w.x)) * 0.8;
  let l = (q - vec2f(0.34, 0.0)) / 0.46;
  let lr = length(l);
  c = mix(c, bead(l, l, vec3f(1.0, 0.45, 0.15) * (0.3 + 0.7 * part.lit), vec3f(1.2, 0.8, 0.5)), edge(lr - 1.0, p / 0.46));
  return Ink(c, cup * 0.97, around(r, vec3f(0.9, 0.08, 0.01) * 0.34, 3.0));
}

// Round, with two skins and no folds: the gas that it makes glows in the middle.
fn hydrogenosome(q: vec2f, r: f32, p: f32, part: Part) -> Ink {
  let z = sqrt(max(1.0 - r * r, 0.0));
  let gas = cloud(q * 2.6 + f32(part.seed & 63u) + C.time * 0.15);
  var c = vec3f(0.20, 0.05, 0.16) * (0.5 + 0.6 * z) + vec3f(0.95, 0.35, 0.62) * smoothstep(0.4, 0.8, gas) * smoothstep(0.8, 0.3, r) * (0.3 + 0.6 * part.lit);
  c += vec3f(1.1, 0.45, 0.55) * (line(abs(r - 0.955), 0.03, p) + 0.6 * line(abs(r - 0.82), 0.022, p)) * 0.75;
  c += vec3f(1.0, 0.8, 0.9) * shine_at(dot(q, lamp), z, 26.0) * 0.35;
  return Ink(c, edge(r - 1.0, p) * 0.96, around(r, vec3f(0.8, 0.2, 0.45) * 0.22 * part.lit, 4.0));
}
// A blue-green sausage with plates along its skin, as in the bacterium that it was.
fn chromatophore(q0: vec2f, r0: f32, p: f32, part: Part) -> Ink {
  let bend = 0.45 * (f32(part.seed & 7u) / 7.0 + 0.4);
  let q = vec2f(q0.x, q0.y + bend * (q0.x * q0.x - 0.35));
  let half = 0.4;
  let d = length(vec2f(max(abs(q.x) - (1.0 - half), 0.0), q.y)) - half;
  let deep = clamp(-d / half, 0.0, 1.0);
  let dome = sqrt(max(1.0 - (1.0 - deep) * (1.0 - deep), 0.0));
  let rings = (0.5 + 0.5 * cos(deep * 22.0)) * smoothstep(0.75, 0.6, deep) * smoothstep(0.04, 0.12, deep);
  var c = vec3f(0.01, 0.13, 0.13) * (0.6 + 0.6 * dome) + vec3f(0.05, 0.78, 0.62) * rings * (0.25 + 0.6 * part.lit) * mix(0.5, 1.0, seen(9.0, p));
  c += vec3f(0.55, 0.95, 0.85) * smoothstep(0.88, 0.98, deep) * 0.35;
  c += vec3f(0.1, 0.9, 0.75) * line(abs(d + 0.025), 0.022, p) * 0.7;
  c += vec3f(0.6, 1.0, 0.95) * shine_at(dot(vec2f(q.x * 0.3, q.y / half), lamp), dome, 26.0) * 0.3;
  return Ink(c, edge(d, p) * 0.96, vec3f(0.03, 0.45, 0.38) * exp(-max(d, 0.0) * 5.5) * (1.0 - smoothstep(1.0, 1.48, r0)) * 0.3 * (0.4 + part.lit));
}
// One golden body, tightly packed with the enzyme that opens the nitrogen of the air.
fn nitroplast(q: vec2f, r: f32, p: f32, part: Part) -> Ink {
  let z = sqrt(max(1.0 - r * r, 0.0));
  let w = walls(q * 3.2 + f32(part.seed & 31u));
  var c = vec3f(0.22, 0.14, 0.02) * (0.6 + 0.6 * z) + vec3f(1.05, 0.72, 0.16) * smoothstep(0.05, 0.3, w.x) * smoothstep(0.9, 0.7, r) * 0.55;
  c += vec3f(1.15, 0.85, 0.3) * (line(abs(r - 0.96), 0.025, p) + 0.5 * line(abs(r - 0.86), 0.016, p)) * 0.75;
  c += vec3f(1.0, 0.95, 0.7) * shine_at(dot(q, lamp), z, 26.0) * 0.35;
  return Ink(c, edge(r - 1.0, p) * 0.96, around(r, vec3f(0.6, 0.42, 0.06) * 0.24, 4.0));
}
// A shell with six sides, and the DNA in it.
fn virus(q: vec2f, r: f32, p: f32) -> Ink {
  let a = abs(q);
  let d = max(a.x * 0.866 + a.y * 0.5, a.y) - 0.82;
  let c = vec3f(0.18, 0.30, 0.42) + vec3f(0.75, 1.05, 1.2) * line(abs(d + 0.1), 0.12, p) + vec3f(1.1, 0.35, 0.5) * (1.0 - smoothstep(0.1, 0.42, r));
  return Ink(c * 0.9, edge(d, p) * 0.96, around(r, vec3f(0.3, 0.6, 0.8) * 0.22, 3.4));
}

fn paint(part: Part, p0: vec2f, bite: Bite) -> Ink {
  let q = transpose(rot(part.angle)) * (p0 - part.at) / part.size;
  let r = length(q);
  let p = px / part.size;
  // The light around a part ends here, and so does everything drawn below.
  if (r > 1.5 && part.kind != K_SPINDLE) { return Ink(vec3f(0.0), 0.0, vec3f(0.0)); }
  let keep = lamp;
  lamp = transpose(rot(part.angle)) * lamp;
  var ink = Ink(vec3f(0.0), 0.0, vec3f(0.0));
  switch part.kind {
    case K_ROUGH: { if (r < 1.0) { ink = rough_er(q, r, p, part); } }
    case K_SMOOTH: { if (r < 1.0) { ink = smooth_er(q, r, p, part); } }
    case K_SPINDLE: { ink = spindle(p0, part); }
    case K_STORE: { ink = store(q, r, p, part); }
    case K_FOOD: { if (bite.full > 0.0) { ink = prey(q, r, p, part, bite.color, bite.green > 0.02); } else { ink = food(q, r, p, part); } }
    case K_GOLGI: { if (r < 1.5) { ink = golgi(q, r, p, part); } }
    case K_NUCLEUS: { ink = nucleus(q, r, p, part); }
    case K_LOOSE_DNA: { if (r < 1.0) { ink = loose_dna(q, r, p, part); } }
    case K_CHLORO: { ink = chloroplast(q, r, p, part); }
    case K_MITO: { ink = mitochondrion(q, r, p, part); }
    case K_HYDRO: { ink = hydrogenosome(q, r, p, part); }
    case K_MITOSOME: { ink = Ink(bead(q, q, EMBER * 0.35, vec3f(0.9, 0.4, 0.15)), edge(r - 1.0, p) * 0.95, vec3f(0.0)); }
    case K_CHROMA: { ink = chromatophore(q, r, p, part); }
    case K_NITRO: { ink = nitroplast(q, r, p, part); }
    case K_VIRUS: { ink = virus(q, r, p); }
    case K_PEROX: { ink = peroxisome(q, r, p, part); }
    case K_LYSO: { ink = lysosome(q, r, p, part); }
    case K_PUMP: { ink = water_pump(q, r, p, part); }
    case K_STARCH: { ink = starch(q, p); }
    case K_FAT: { ink = fat(q, r, p, 1.0 - part.lit); }
    case K_CENTRO: { ink = centrosome(q, r, p); }
    case K_CHROMO: { ink = chromosome(q, p, part); }
    case K_VESICLE: { ink = vesicle(q, r, p); }
    case K_EYE: { ink = eyespot(q, r, p, part); }
    default: {}
  }
  lamp = keep;
  return ink;
}

// Distance to the membrane: one drop that trembles and pinches into two. How it bends is already in `p`.
fn outline(p: vec2f, id: u32, t: f32, stiff: f32, a: f32) -> f32 {
  let s = f32(cells[id].seed & 255u);
  let ropes = f32(cells[id].org[ACTIN] + cells[id].org[MICROTUBULES] + cells[id].org[FILAMENTS]);
  let loose = 0.035 * (1.2 - clamp(ropes / 60.0, 0.0, 1.0));
  let wob = loose * (sin(a * 3.0 + C.time * 1.3 + s) + 0.7 * sin(a * 5.0 - C.time * 1.7 + s * 1.7));
  // A wall keeps the shape stiff and a little angular.
  return drop_shape(p, t) - wob * (1.0 - 0.8 * stiff) + stiff * 0.018 * cos(a * 6.0 + s);
}

// How far a place is from the middle of the nearest blister of a dying cell, in sizes of that blister, and its size. They sit
// on the edge of the cell and bulge outward.
fn blister(turn: f32, d: f32, seed: u32, dying: f32) -> vec2f {
  let k = (turn / 6.2831853 + 0.5) * 11.0;
  let h = pcg(u32(k) * 57u + seed);
  let grow = fract(C.time * (0.15 + 0.2 * rnd(h)) + rnd(h + 1u));
  let size_ = (0.10 + 0.10 * rnd(h + 2u)) * dying * sqrt(grow) * step(grow, 0.96) * step(rnd(h + 3u), 0.8) + 0.001;
  return vec2f(length(vec2f((fract(k) - 0.5) / 11.0 * 6.2831853 * (1.0 + d), d - 0.35 * size_)) / size_, size_);
}
@fragment fn near_fs(raw: Body) -> @location(0) vec4f {
  let in = bent(raw);
  let id = in.id.x;
  let g = in.a.x; let t = in.a.z; let b = in.a.w;
  let stiff = in.c.w;
  px = 1.0 / in.c.x;
  lamp = transpose(rot(shown[id].angle)) * normalize(vec2f(-0.45, -0.9));
  let half = select(-1.0, 1.0, in.p.x > 0.0);
  let u = in.p - vec2f(half * 0.95 * t, 0.0);
  let turn = atan2(u.y, u.x);
  let d = outline(in.p, id, t, stiff, atan2(in.p.y, in.p.x));
  if (d > 0.45) { discard; }
  let inside = edge(d, 1.5 * px);
  let deep = max(-d, 0.0);
  let base = in.base;
  let warm = base * vec3f(1.12, 1.0, 0.9) + 0.06;
  let seed = cells[id].seed;
  let sf = f32(seed & 63u);
  // Patterns around the edge fade out where the two halves pinch together.
  let calm = select(1.0, smoothstep(0.02, 0.2, abs(in.p.x)), t > 0.0);

  let dying = smoothstep(0.35, 0.05, shown[id].health);
  // Light around the cell, and hairs that beat in waves.
  var rgb = base * exp(-max(d, 0.0) * 7.0) * (1.0 - smoothstep(0.2, 0.45, d)) * 0.085 * g * (1.0 - inside);
  let hairs = f32(cells[id].org[CILIA]) / b;
  if (hairs > 0.002 && d > -0.02 && d < 0.24) {
    let sway = sin(shown[id].beat * 0.5 + turn * 5.0);
    let k = (turn + d * (0.7 * sway + 2.0 * d * sway + 0.6)) * 96.0 / 6.2831853;
    let w = abs(fract(k) - 0.5) * 6.2831853 / 96.0;
    let long = (0.09 + 0.06 * clamp(hairs * 60.0, 0.0, 1.0)) * (0.85 + 0.3 * rnd(u32(i32(floor(k)) + 200)));
    let hair = line(w, 0.0062 * (1.0 - 0.6 * clamp(d / long, 0.0, 1.0)), px) * (1.0 - smoothstep(long * 0.7, long, d)) * calm;
    rgb += (base * 0.65 + 0.05) * hair * g * (1.0 - inside) * (0.5 + 0.5 * clamp(hairs * 60.0, 0.0, 1.0));
  }
  rgb += spines(in.p, d, in.id.x, px) * warm * g * calm * (1.0 - inside);
  // Darts that fly out on an alarm, with venom on their tips.
  let arms = species[TABLE + id].arms;
  let fires = cells[id].spark * arms.x;
  if (fires > 0.02 && d > 0.0) {
    let k = (turn / 6.2831853 + 0.5) * 22.0;
    let h = pcg(u32(k) * 77u + seed);
    let fly = fract(C.time * 2.2 + rnd(h)) * 0.44;
    let x = (fract(k) - 0.5) / 22.0 * 6.2831853 * (1.0 + d);
    let rod = line(abs(x), 0.009, px) * smoothstep(fly - 0.16, fly - 0.02, d) * (1.0 - smoothstep(fly, fly + 0.015, d));
    rgb += mix(vec3f(1.1, 0.9, 0.55), vec3f(0.5, 1.3, 0.2), clamp(arms.y * 2.0, 0.0, 1.0)) * rod * step(rnd(h + 1u), 0.3 + arms.x) * min(fires * 4.0, 1.0) * (1.0 - fly * 1.8);
  }
  if (dying > 0.0 && d > 0.0 && d < 0.3) {
    let ball = blister(turn, d, seed, dying);
    rgb += (base * 0.35 + vec3f(0.22, 0.19, 0.16)) * (0.2 + 1.4 * pow(min(ball.x, 1.0), 4.0)) * edge(ball.x - 1.0, px / ball.y) * calm * g * (1.0 - inside);
  }
  // Moulds sweat out golden drops of penicillin.
  let mould = species[TABLE + id].outside * f32(cells[id].org[NUCLEUS] > 0 && cells[id].org[CHLOROPLASTS] == 0) * (1.0 - cells[id].rest);
  if (mould > 0.1 && d > 0.0 && d < 0.42) {
    let at_ = vec2f(turn * 34.0 / 6.2831853 + 60.0, d * 9.0 - C.time * 0.35 + 40.0);
    let hh = pcg(u32(floor(at_.x)) % 34u * 331u + u32(i32(floor(at_.y)) + 100000) * 1777u + seed);
    let vv = (fract(at_) - 0.5 - (vec2f(rnd(hh), rnd(hh + 1u)) - 0.5) * 0.5) * vec2f(0.185, 0.111);
    rgb += vec3f(1.1, 0.8, 0.2) * line(length(vv), 0.016, px) * f32(rnd(hh + 2u) < 0.45) * smoothstep(0.42, 0.1, d) * mould * (1.0 - inside) * calm * 0.8;
  }
  // Slime: a soft, cloudy coat around the skin.
  // In a mat the coats of relatives reach each other and become one film.
  let kinds = species[TABLE + id].skin;
  let job = job_of(cells[id].seed, species[TABLE + id].sea.w, cells[id].kin);
  let mat = min(species[TABLE + id].sea.w * select(select(1.0, 0.3, job == JOB_SCOUT), 1.8, job == JOB_BUILDER), 1.0);
  let slime = max(kinds.w, mat);
  if (slime > 0.03 && d > 0.0 && d < 0.42) {
    let thick = max(0.08 + 0.18 * kinds.w, 0.4 * mat);
    let swirl = 0.55 + 0.45 * cloud(vec2f(turn * 6.0 + sf, d * 14.0 - C.time * 0.1));
    // The slime shows its job: pale around makers of slime, full of golden sugar around givers, and dark around sleepers.
    var film = base * 0.6 + vec3f(0.10, 0.16, 0.14);
    if (job == JOB_BUILDER) { film = base * 0.4 + vec3f(0.42, 0.5, 0.5); }
    if (job == JOB_GIVER) { film = base * 0.25 + vec3f(0.62, 0.42, 0.1); }
    if (job == JOB_SLEEPER) { film = base * 0.12 + vec3f(0.03, 0.04, 0.08); }
    rgb += film * smoothstep(thick, thick * 0.4, d) * swirl * slime * 0.32 * g * (1.0 - inside) * calm;
    rgb += (base + 0.1) * line(abs(d - thick * 0.85), 0.005, px) * slime * 0.16 * (1.0 - inside) * calm;
  }
  // A lance at the front, for piercing others and sucking them out.
  let lance = species[TABLE + id].eat.x * (1.0 - cells[id].rest) * (1.0 - t);
  if (lance > 0.05 && in.p.x > 0.0) {
    let tip = 1.12 + 0.26 * lance;
    let body_ = line(abs(in.p.y), 0.022 * clamp((tip - in.p.x) * 4.0, 0.1, 1.0), px) * smoothstep(0.9, 1.0, in.p.x) * (1.0 - smoothstep(tip - 0.02, tip, in.p.x));
    rgb += mix(warm, vec3f(0.9), 0.5) * body_ * (1.0 - inside) * g;
  }
  if (inside <= 0.0) { return tint(in, near_blend(in, vec4f(rgb, 0.0))); }

  // Cell fluid: dark and clear, a little brighter where it is thin, with fine grain.
  let dome = sqrt(max(1.0 - (1.0 - min(deep, 1.0)) * (1.0 - min(deep, 1.0)), 0.0));
  let fog = cloud(in.p * 3.2 + sf + C.time * 0.03) * 0.6 + cloud(in.p * 8.0 - sf) * 0.4;
  let grain = 0.9 + 0.2 * cloud(in.p * 42.0 + sf) * seen(42.0, px);
  var o = base * (0.010 + 0.05 * fog * fog * 1.6) * grain * g * (0.75 + 0.4 * dot(in.p, lamp));
  o += base * exp(-deep * 6.5) * 0.085 * g;
  let c_light = in.c.y;

  // Fibres. Tubes run from the centrosome to the skin, thin fibres form a net below it, and ropes hold the middle.
  let tubes = clamp(f32(cells[id].org[MICROTUBULES]) / b * 40.0, 0.0, 1.0) * (1.0 - mitosis_of(cells[id].divide));
  if (tubes > 0.0) {
    let v = u / mix(1.0, 0.8, t) - (NUCLEUS_AT + way(0.35) * (in.a.y + 0.075));
    let r = length(v);
    let k = (atan2(v.y, v.x) + 0.22 * sin(r * 5.0 + sf)) * 19.0 / 6.2831853;
    let gap = abs(fract(k) - 0.5 + 0.3 * (rnd(u32(i32(floor(k)) + 64) + seed) - 0.5)) * 6.2831853 / 19.0 * r;
    let dash = 0.75 + 0.25 * sin(r * 190.0) * seen(30.0, px);
    o += vec3f(0.12, 0.62, 0.5) * line(gap, 0.0042, px) * dash * smoothstep(0.03, 0.12, r) * smoothstep(0.05, 0.12, deep) * tubes * 0.42;
    // Motors walk along them with their loads, some out and some in. Without energy they let go.
    let lane = u32(i32(floor(k)) + 64) * 37u + seed;
    let steps_ = r * 2.6 + select(-1.0, 1.0, (lane & 1u) == 0u) * shown[id].beat * 0.1591549 + rnd(lane);
    let load = length(vec2f((fract(steps_) - 0.5) / 2.6, gap));
    o += vec3f(0.95, 0.9, 0.45) * line(load, 0.013, px) * f32(rnd(lane + 9u) < 0.6) * smoothstep(0.1, 0.35, shown[id].energy) * smoothstep(0.08, 0.16, r) * smoothstep(0.05, 0.12, deep) * tubes * 0.8;
  }
  let net = clamp(f32(cells[id].org[ACTIN]) / b * 25.0, 0.0, 1.0);
  if (net > 0.0 && deep < 0.24) {
    let k1 = abs(fract(turn * 7.0 + deep * 17.0 + 0.3 * fog) - 0.5) / 18.4;
    let k2 = abs(fract(turn * 7.0 - deep * 17.0 - 0.3 * fog) - 0.5) / 18.4;
    o += (base * 0.5 + vec3f(0.22, 0.05, 0.10)) * max(line(k1, 0.0035, px), line(k2, 0.0035, px)) * smoothstep(0.24, 0.08, deep) * net * calm * 0.42 * g;
  }
  let ropes = clamp(f32(cells[id].org[FILAMENTS]) / b * 50.0, 0.0, 1.0);
  if (ropes > 0.0) {
    // Wavy strands that circle the nucleus and come and go.
    let k = length(u) * 6.0 + 0.55 * sin(turn * 3.0 + sf) + 0.25 * sin(turn * 7.0 - sf) + 1.2 * fog;
    let there = smoothstep(0.5, 0.62, cloud(vec2f(turn * 1.3 + sf, floor(k) * 7.0)));
    o += vec3f(0.42, 0.40, 0.60) * line(abs(fract(k) - 0.5) / 6.0, 0.0045, px) * there * smoothstep(0.08, 0.2, deep) * calm * ropes * 0.4;
  }
  // Ribosomes, each of a large and a small half, and a few shredders for damaged proteins among them.
  // In a large cell with actin the whole fluid streams in circles and carries them along.
  let streams = smoothstep(450.0, 800.0, b) * clamp(20.0 * f32(cells[id].org[ACTIN]) / b, 0.0, 1.0);
  let grid = rot(-0.16 * C.time * step(0.5, streams)) * in.p * 23.0 + 64.0;
  let gi = vec2u(vec2i(floor(grid)));
  let h = pcg(gi.x * 131u + gi.y * 1717u + seed);
  let gv = rot(6.28 * rnd(h + 5u)) * (fract(grid) - 0.5 - (vec2f(rnd(h), rnd(h + 1u)) - 0.5) * 0.55);
  let gp = px * 23.0;
  let fine = seen(5.0, px * 1.6);
  if (rnd(h + 2u) < f32(cells[id].org[RIBOSOMES]) / b * 4.6) {
    let pair = max(line(length(gv - vec2f(0.0, 0.05)), 0.115, gp), line(length(gv + vec2f(0.0, 0.085)), 0.08, gp));
    o += vec3f(0.26, 0.42, 0.85) * pair * smoothstep(0.08, 0.13, deep) * 0.62 * fine;
  } else if (rnd(h + 3u) < f32(cells[id].org[PROTEASOMES]) / b * 5.0) {
    let barrel = edge(max(abs(gv.x) - 0.11, abs(gv.y) - 0.21), gp) * (0.7 + 0.3 * sin(gv.y * 52.0));
    o += vec3f(0.85, 0.32, 0.75) * barrel * smoothstep(0.08, 0.13, deep) * 0.8 * fine;
  }
  if (cells[id].org[NUCLEUS] > 0) {
    // Iron waits in cages of protein, small brown balls.
    let caged = clamp(f32(cells[id].iron) / b * 45.0, 0.0, 1.0);
    let at_ = in.p * 9.0 + 32.0;
    let hh = pcg(u32(i32(floor(at_.x))) * 523u + u32(i32(floor(at_.y))) * 1319u + seed);
    let vv = length(fract(at_) - 0.5 - (vec2f(rnd(hh), rnd(hh + 1u)) - 0.5) * 0.5);
    let shell_ = line(abs(vv - 0.13), 0.035, px * 9.0) * (0.75 + 0.25 * sin(12.0 * atan2(fract(at_.y) - 0.5, fract(at_.x) - 0.5)));
    o += (vec3f(0.85, 0.36, 0.14) * shell_ + vec3f(0.55, 0.13, 0.03) * edge(vv - 0.09, px * 9.0)) * f32(rnd(hh + 2u) < 0.22 * caged) * smoothstep(0.08, 0.16, deep) * seen(4.0, px) * 0.8;
  }
  if (cells[id].org[NUCLEUS] == 0) {
    // Genes against poison and viruses lie on small rings of DNA of their own.
    let me = species[TABLE + id];
    let rings_ = min(2.0 * me.arms.z + 2.0 * me.arms.y + 1.5 * me.ill.y, 4.0);
    for (var i = 0u; i < 4u; i++) {
      if (rings_ < f32(i) + 0.4) { break; }
      let h2 = pcg(seed + i * 733u);
      let q = in.p - 0.58 * vec2f(cos(6.28 * rnd(h2)), sin(6.28 * rnd(h2))) - 0.03 * vec2f(sin(C.time * 0.3 + f32(i)), cos(C.time * 0.23 + 2.0 * f32(i)));
      let bent_ = 0.055 * (1.0 + 0.16 * sin(3.0 * atan2(q.y, q.x) + f32(h2 & 7u)));
      o += vec3f(0.95, 0.35, 1.2) * line(abs(length(q) - bent_), 0.009, px) * (0.75 + 0.25 * sin(24.0 * atan2(q.y, q.x))) * calm * 0.9;
    }
    // A chain of iron crystals is their compass.
    if (f32(cells[id].iron) >= 0.008 * b && me.bond.w > 0.1) {
      let x = in.p.x * 15.0;
      let q = vec2f(abs(fract(x) - 0.5) / 15.0, abs(in.p.y - 0.42 + 0.10 * in.p.x * in.p.x));
      let bit = edge(max(q.x - 0.024, q.y - 0.027), px) * step(abs(floor(x) + 0.5), 7.0);
      o = mix(o, vec3f(0.10, 0.10, 0.12) + vec3f(0.75, 0.62, 0.5) * smoothstep(0.012, 0.027, max(q.x, q.y)) * 0.8, bit * calm * 0.95);
    }
  }
  // Before a bacterium divides, proteins swing from one end to the other and back. They are rarest in the middle, and so it
  // finds the place for the cut.
  let ready = f32(cells[id].org[NUCLEUS] == 0) * smoothstep(1.3, 1.9, f32(cells[id].dna) / 24.0) * (1.0 - t) * smoothstep(0.0, 0.1, shown[id].energy);
  if (ready > 0.0) {
    let side = sin(C.time * 1.3 + sf);
    o += vec3f(0.2, 1.0, 0.35) * ready * exp(-deep * 5.0) * smoothstep(0.15, 0.9, in.p.x * sign(side)) * abs(side) * 1.1 * g;
  }
  // The first cells catch light, or the chemicals of vents, with folds of their own skin.
  let sp = TABLE + id;
  let catches = max(species[sp].skin_light, species[sp].skin_vent);
  if (catches > 0.0 && deep > 0.07 && deep < 0.34) {
    let k = (deep + 0.02 * sin(turn * 5.0 + sf) + 0.02 * fog) * 22.0;
    let there = smoothstep(0.32, 0.5, cloud(vec2f(turn * 2.0 + sf, floor(k) * 5.0)));
    let tone = select(vec3f(0.95, 0.42, 0.06) * 0.7, vec3f(0.08, 0.75, 0.22) * (0.3 + c_light), species[sp].skin_light > 0.0);
    o += tone * line(abs(fract(k) - 0.5), 0.17, px * 22.0) * there * catches * smoothstep(0.34, 0.26, deep) * smoothstep(0.07, 0.1, deep) * calm * 0.9;
  }

  // Under heat, cold or poison, messages and proteins gather in drops, which melt again when it is over.
  // After long stress they set: dark, jagged crumbs with a pale rim that stay.
  let set_ = cells[id].stuck;
  let harsh = max(clamp(2.5 * abs(cells[id].stress) + cells[id].venom - 0.2, 0.0, 1.0), smoothstep(0.05, 0.6, set_) * 0.75);
  if (harsh > 0.0 && deep > 0.06) {
    let at_ = in.p * 5.0 + 32.0;
    let hh = pcg(u32(i32(floor(at_.x))) * 311u + u32(i32(floor(at_.y))) * 1741u + seed);
    let vv = length(fract(at_) - 0.5 - (vec2f(rnd(hh), rnd(hh + 1u)) - 0.5) * 0.5);
    let wide = (0.10 + 0.14 * rnd(hh + 3u)) * harsh;
    let firm = smoothstep(0.1, 0.5, set_);
    let ragged = fract(at_) - 0.5; let turn_ = atan2(ragged.y, ragged.x);
    let crumb = vv + firm * 0.045 * (abs(fract(turn_ * 0.955 + rnd(hh + 4u)) - 0.5) - 0.25) + firm * 0.03 * sin(turn_ * 7.0 + 9.0 * rnd(hh + 5u));
    let here_ = f32(rnd(hh + 2u) < 0.4) * smoothstep(0.06, 0.2, deep);
    o = mix(o, vec3f(0.035, 0.012, 0.02), 0.92 * firm * here_ * edge(crumb - wide, px * 5.0));
    o += vec3f(1.0, 0.78, 0.7) * line(abs(crumb - wide), 0.022, px * 5.0) * firm * here_ * 0.8;
    o += (1.0 - firm) * vec3f(0.25, 0.85, 0.75) * (0.35 * edge(vv - wide, px * 5.0) + 0.5 * line(abs(vv - wide), 0.02, px * 5.0)) * f32(rnd(hh + 2u) < 0.4) * smoothstep(0.06, 0.2, deep);
  }
  // An alarm runs through the cell as a wave of calcium, from the front to the back.
  let alarm_ = cells[id].spark;
  if (alarm_ > 0.05) {
    let far = -0.8 * log(alarm_);
    let front = length(in.p - vec2f(1.0, 0.0)) - far;
    o += vec3f(0.45, 0.85, 1.1) * exp(-abs(front) * 9.0) * alarm_ * 0.5 * g;
  }
  // Stored phosphate shines as small golden grains, and spoilt protein clumps to brown lumps at one end.
  let grain_p = clamp(f32(cells[id].phosphate) / b * 5.0 - 0.45, 0.0, 1.0);
  let lumps = clamp(f32(cells[id].waste) / b * 9.0 - 0.15, 0.0, 1.0);
  if (grain_p + lumps > 0.0 && deep > 0.1) {
    let at_ = in.p * 7.0 + 32.0;
    let hh = pcg(u32(i32(floor(at_.x))) * 419u + u32(i32(floor(at_.y))) * 2207u + seed);
    let vv = length(fract(at_) - 0.5 - (vec2f(rnd(hh), rnd(hh + 1u)) - 0.5) * 0.5);
    let gold = f32(rnd(hh + 2u) < 0.5 * grain_p);
    o += vec3f(1.1, 0.85, 0.25) * (line(vv, 0.1, px * 7.0) + 0.35 * exp(-vv * 9.0)) * gold * 0.6 * seen(3.0, px);
    let end_ = smoothstep(0.75, 0.2, length(in.p - vec2f(-0.5, 0.25)) );
    let lump = smoothstep(0.58, 0.68, cloud(in.p * 7.0 + sf * 3.0)) * end_ * lumps;
    o = mix(o, vec3f(0.34, 0.17, 0.05) * (0.7 + 0.5 * dome), 0.95 * lump);
  }
  // The ring of actin that pinches a dividing cell in two. We see its front as a rope, and its ends glow at the edge.
  if (t > 0.0 && t < 0.97) {
    let rope = line(abs(in.p.x + 0.003 * sin(in.p.y * 60.0)), 0.016, px) + 0.5 * line(abs(abs(in.p.x) - 0.04), 0.008, px);
    o += vec3f(1.2, 0.42, 0.62) * rope * (0.3 + 0.9 * exp(-deep * 9.0)) * smoothstep(0.0, 0.12, t) * smoothstep(0.97, 0.8, t) * smoothstep(0.0, 0.03, deep);
  }
  // Breaks in the DNA flicker red around the middle until they are mended.
  let torn_ = clamp(cells[id].harm - 0.25, 0.0, 1.0);
  if (torn_ > 0.0) {
    let hh = pcg(u32(i32(floor(turn * 7.0)) + 40) * 77u + u32(C.time * 3.0) + seed);
    let mid_ = sin(fract(turn * 7.0) * 3.1415927);
    o += vec3f(1.3, 0.12, 0.08) * torn_ * f32(rnd(hh) < 0.35) * mid_ * mid_ * exp(-abs(length(in.p) - in.a.y - 0.05) * 22.0) * 0.9;
  }

  // The parts, from the bottom up. Each tile knows which ones can reach it.
  let room = room_of(t);
  let tile = vec2u(clamp(floor((in.p + room) / (2.0 * room) * f32(TILES)), vec2f(0.0), vec2f(f32(TILES) - 1.0)));
  var some = tiles[in.id.y * TILES * TILES + tile.y * TILES + tile.x];
  let shade = 0.5 + 0.5 * g;
  var bite: Bite;
  if (in.prey.w > 0.0) { bite = bites[id]; }
  var solid = 0.0;
  for (var w = 0u; w < 3u; w++) {
    var bits = some[w];
    while (bits != 0u) {
      let i = firstTrailingBit(bits);
      bits &= bits - 1u;
      let part = parts[in.id.y * PER_CELL + w * 32u + i];
      let ink = paint(part, in.p, bite);
      let a = ink.a * part.fade;
      o = o * (1.0 - a) + ink.c * a * shade + ink.glow * part.fade * shade * (1.0 - a);
      solid = max(solid, a);
    }
  }

  // The skin: two thin layers with gates in it, and light that gathers where it curves away.
  // The wall stays where it is when salt draws the water out of a cell, and the skin peels off from it.
  let wall_at = select(0.022, 0.022 + 0.085 * stiff, stiff > 0.0);
  let peeled = select(0.0, smoothstep(0.92, 0.65, cells[id].volume / b) * stiff * (1.0 - cells[id].rest), stiff > 0.0);
  let skin_at = wall_at + 0.13 * peeled * (0.55 + 0.45 * sin(turn * 5.0 + sf) * sin(turn * 3.0 - sf));
  if (peeled > 0.02) { o = mix(o, vec3f(0.01, 0.03, 0.045) * shade, step(deep, skin_at) * min(peeled * 2.0, 1.0) * 0.9); }
  let below = max(deep - skin_at, 0.0);
  let bilayer = line(abs(deep - skin_at), 0.0065, px) + 0.8 * line(abs(deep - skin_at - 0.026), 0.0055, px);
  let tails_of_fat = (0.6 + 0.4 * sin(turn * 420.0)) * seen(67.0, px) * step(skin_at, deep) * step(deep, skin_at + 0.026);
  let lit_side = 0.8 + 0.45 * dot(normalize(in.p + 1e-5), lamp);
  let skin = clamp(f32(cells[id].org[MEMBRANE]) / b * 9.0, 0.4, 1.2);
  o += base * (exp(-below * 26.0) * 0.5 + 0.07 * exp(-below * 8.0)) * step(skin_at - 0.01, deep) * g * lit_side;
  o += warm * (bilayer * 0.85 + tails_of_fat * 0.18) * g * skin * lit_side;
  // A second membrane inside the first.
  if (kinds.z > 0.05) { o += warm * (line(abs(deep - skin_at - 0.075), 0.0055, px) + 0.7 * line(abs(deep - skin_at - 0.096), 0.005, px)) * g * kinds.z * lit_side * 0.7; }
  // Ion pumps: each push sends a spark through the skin.
  let pumps = f32(cells[id].org[PUMPS]) / b;
  if (pumps > 0.0 && abs(deep - skin_at - 0.013) < 0.09) {
    let n = floor(16.0 + 500.0 * pumps);
    let k = (turn / 6.2831853 + 0.5) * n;
    let ph = pcg(u32(k) + seed);
    let x = (fract(k) - 0.5) / n * 6.2831853;
    let y = deep - skin_at - 0.013;
    let gate = edge(max(abs(abs(x) - 0.011) - 0.007, abs(y) - 0.026), px);
    let beat = fract(C.time * 0.9 + rnd(ph));
    let spark = 1.0 - smoothstep(0.004, 0.011, length(vec2f(x, y - mix(0.07, -0.07, beat))));
    o += (vec3f(0.22, 0.6, 1.2) * gate + vec3f(1.2, 0.85, 0.35) * spark * sin(beat * 3.14159) * g * smoothstep(0.03, 0.2, cells[id].atp / b)) * seen(8.0, px) * calm * 0.9;
  }
  // Before a cell dies its skin comes loose from the threads below and blisters, and the blisters swell and burst.
  if (dying > 0.0 && deep < 0.3) {
    let ball = blister(turn, -deep, seed, dying);
    o = mix(o, (base * 0.4 + vec3f(0.35, 0.30, 0.26)) * (0.25 + 1.5 * pow(min(ball.x, 1.0), 4.0)) * shade, edge(ball.x - 1.0, px / ball.y) * calm * 0.85);
  }
  // Darts wait below the skin, and venom in small green drops between them.
  if (arms.x > 0.02 && deep > skin_at + 0.02 && deep < skin_at + 0.19) {
    let n = floor(8.0 + 34.0 * arms.x);
    let k = (turn / 6.2831853 + 0.5) * n;
    let x = (fract(k) - 0.5) / n * 6.2831853 * (1.0 - deep);
    let y = (deep - skin_at - 0.04) / 0.13;
    let rod = line(abs(x), 0.004 + 0.008 * clamp(y, 0.0, 1.0), px) * smoothstep(0.0, 0.08, y) * (1.0 - smoothstep(0.9, 1.0, y));
    o = mix(o, vec3f(1.05, 0.85, 0.5) * (0.6 + 0.4 * sin(y * 30.0) * seen(12.0, px)) * shade, rod * calm * 0.9);
  }
  if (arms.y > 0.02 && deep > skin_at + 0.03 && deep < skin_at + 0.2) {
    let n = floor(6.0 + 26.0 * arms.y);
    let k = (turn / 6.2831853 + 0.5) * n + 0.5;
    let h = pcg(u32(k) * 31u + seed);
    let v = vec2f((fract(k) - 0.5) / n * 6.2831853 * (1.0 - deep), deep - skin_at - 0.09 - 0.05 * rnd(h));
    let ball = length(v) / 0.026;
    o = mix(o, vec3f(0.35, 1.0, 0.12) * (1.15 - 0.6 * ball) * shade, edge(ball - 1.0, px / 0.026) * calm * 0.9) + vec3f(0.1, 0.35, 0.03) * exp(-ball * 1.3) * calm * 0.4;
  }
  // Calcium runs through the alarmed cell as a wave of light, and venom of others turns it a sick green.
  let spark = clamp(cells[id].spark, 0.0, 1.0);
  o += vec3f(0.35, 0.75, 1.1) * spark * exp(-abs(length(in.p) - fract(C.time * 1.4)) * 9.0) * 0.22;
  o = mix(o, dot(o, vec3f(0.4)) * vec3f(0.55, 1.05, 0.25), clamp(cells[id].venom, 0.0, 1.0) * 0.6);
  // Floats: clear bubbles of gas near the top of the cell, whichever way it lies.
  let coat = species[TABLE + id].coat;
  if (coat.y > 0.05) {
    let above = transpose(rot(shown[id].angle)) * vec2f(0.0, -1.0);
    let cross_ = vec2f(-above.y, above.x);
    for (var i = 0; i < 3; i++) {
      let size = (0.07 + 0.09 * coat.y) * (1.0 - 0.2 * abs(f32(i) - 1.0));
      let q = (in.p - above * (0.66 - 0.05 * abs(f32(i) - 1.0)) - cross_ * (f32(i) - 1.0) * 0.28) / size;
      let r = length(q);
      if (r < 1.3) { o = mix(o, vec3f(0.35, 0.6, 0.7) * (0.10 + 0.9 * pow(min(r, 1.0), 6.0)) + 0.5 * exp(-dot(q - lamp * 0.45, q - lamp * 0.45) * 14.0), edge(r - 1.0, px / size) * 0.75); }
    }
  }
  // Sunscreen: brown grains below the skin.
  if (coat.z > 0.05 && deep < 0.4) {
    let grain_ = smoothstep(0.45, 0.6, cloud(in.p * 26.0 + sf));
    o = mix(o, vec3f(0.20, 0.09, 0.03) * (0.6 + 0.6 * dome), grain_ * coat.z * smoothstep(0.4, 0.1, deep) * smoothstep(0.03, 0.08, deep) * 0.85);
  }
  // Wall: layers of stiff fibres outside the skin.
  if (stiff > 0.0 && deep < wall_at) {
    let y = deep / wall_at;
    let weave = 0.66 + 0.15 * sin(turn * 60.0 + y * 7.0 + 3.0 * fog) * sin(turn * 47.0 - y * 9.0) * seen(28.0, px) + 0.25 * (cloud(vec2f(turn * 60.0 + 200.0, y * 3.0)) - 0.5) * seen(20.0, px);
    let layers = 0.72 + 0.28 * sin(y * 25.0) * seen(4.0 / wall_at, px);
    // Cellulose is greenish, the mesh of bacteria bluish, chitin amber, and glass clear, with rows of fine pores.
    let made = wall_kinds(species[TABLE + id].walls);
    let tone = mat4x3f(vec3f(0.10, 0.13, 0.07), vec3f(0.05, 0.12, 0.24), vec3f(0.42, 0.22, 0.05), vec3f(0.30, 0.42, 0.46)) * made;
    let c = (base * 0.55 * (1.0 - 0.6 * made.z - 0.5 * made.w) + tone) * weave * layers * (0.30 + 0.5 * pow(abs(y * 2.0 - 1.0), 3.0)) * g * lit_side;
    o = mix(o, c, stiff * (0.95 - 0.35 * made.w - 0.2 * made.y));
    if (made.w > 0.05) {
      let k = turn * 36.0 / 6.2831853;
      let rows = vec2f((fract(k) - 0.5) / 36.0 * 6.2831853, (fract(y * 2.0) - 0.5) * 0.5 * wall_at);
      let glint = pow(max(dot(normalize(in.p + 1e-5), lamp), 0.0), 6.0);
      o += (vec3f(0.45, 0.75, 0.85) * (edge(abs(length(rows) - 0.016) - 0.004, px) * seen(16.0, px) * 0.5 + 0.10) + vec3f(1.0) * glint * 0.45) * made.w * stiff * g * calm;
    }
  }
  // A shell of chalk: overlapping plates with a rib in the middle of each.
  let chalk = clamp(5.0 * f32(cells[id].shell) / b, 0.0, 1.0);
  if (chalk > 0.03 && deep < 0.16) {
    let k = (turn / 6.2831853 + 0.5) * 18.0;
    let x = abs(fract(k) - 0.5) * 2.0;
    let y = deep / (0.06 + 0.08 * chalk);
    let plate = 1.0 - smoothstep(0.85, 1.0, y + 0.35 * x * x);
    let ribs = 0.62 + 0.38 * cos(x * 9.0) * seen(20.0, px) + 0.35 * exp(-x * x * 60.0);
    o = mix(o, vec3f(0.86, 0.84, 0.74) * ribs * (0.35 + 0.65 * smoothstep(1.0, 0.75, x)) * lit_side * shade * 0.8, plate * calm * min(chalk * 3.0, 1.0) * 0.95);
  }
  // Something touched it: light runs through the skin, as in glowing plankton.
  let touch = clamp(cells[id].touched, 0.0, 1.0);
  o += mix(base, vec3f(0.1, 0.65, 1.0), 0.5) * touch * exp(-deep * 7.0) * (0.5 + 0.5 * sin(C.time * 8.0 + turn * 3.0)) * 0.35 * g;
  // A resting cell sits in a thick, layered shell.
  let rest = in.c.z;
  if (rest > 0.0) {
    let y = (deep - 0.05) / 0.17;
    let shell = smoothstep(0.0, 0.08, y) * (1.0 - smoothstep(0.92, 1.0, y));
    let bumps = 0.75 + 0.35 * cloud(vec2f(turn * 9.0 + sf, y * 2.0));
    o = mix(o, (base * 0.22 + vec3f(0.16, 0.12, 0.07)) * bumps * (0.6 + 0.5 * sin(y * 19.0) * sin(y * 19.0)), shell * rest * 0.9);
    solid = max(solid, shell * rest);
  }
  let a = inside * max(solid * 0.97, 0.80);
  return tint(in, near_blend(in, vec4f(rgb + o * inside, a)));
}
// Eases from the middle look into the near one, so nothing pops while zooming.
fn near_blend(in: Body, c: vec4f) -> vec4f {
  let k = smoothstep(NEAR_AT, NEAR_AT * 1.8, in.c.x);
  if (k >= 1.0) { return c; }
  return mix(mid_look(in, in.p), c, k);
}
