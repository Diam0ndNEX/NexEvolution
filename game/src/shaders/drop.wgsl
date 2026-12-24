// A sea as a round drop: the surface is the rim and the seabed is the middle. The left and right
// edges of a sea are joined, so it closes into a ring without a seam.
struct Drop {
  center: vec2f, half: f32, change: f32,   // in pixels; how far a new sea has grown over the old one
  turn: f32, time: f32, alpha: f32, pad: f32,
  tint: vec4f,
}
@group(0) @binding(0) var<uniform> D: Drop;
@group(0) @binding(1) var before: texture_2d<f32>;
@group(0) @binding(2) var after: texture_2d<f32>;
@group(0) @binding(3) var smp: sampler;

@vertex fn vs(@builtin(vertex_index) v: u32) -> @builtin(position) vec4f {
  let q = vec2f(f32((v << 1u) & 2u), f32(v & 2u));
  return vec4f(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0, 0.0, 1.0);
}

const TAU = 6.2831853;
// These match `place` in drops.rs.
const RIM = 0.84;
const CORE = 0.13;

fn look(p: vec2f, level: f32, grown: f32) -> vec3f {
  let a = textureSampleLevel(before, smp, p, level).rgb;
  let b = textureSampleLevel(after, smp, p, level).rgb;
  return mix(a, b, grown);
}
@fragment fn drop(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let p = (at.xy - D.center) / D.half;
  let r = length(p);
  if (r > 1.0) { discard; }
  let a = atan2(p.x, -p.y) / TAU;          // 0 at the top, clockwise
  let around = r - 0.0035 * sin(a * TAU * 5.0 + D.time * 0.7) - 0.0025 * sin(a * TAU * 9.0 - D.time * 1.1);
  let v = clamp((RIM - around) / (RIM - CORE), 0.012, 0.985);
  let uv = vec2f(a + D.turn, v);
  let size = vec2f(textureDimensions(after));
  let along = log2(size.x / (TAU * max(r, 0.05) * D.half));
  let level = max(max(along, log2(size.y / (RIM - CORE) / D.half * 0.6)), 0.0);
  // The new sea grows from the middle.
  let grown = select(1.0 - smoothstep(D.change * 1.25 - 0.25, D.change * 1.25, r / RIM), 1.0, D.change >= 1.0);
  var c = pow(max(look(uv, level, grown), vec3f(0.0)), vec3f(0.74)) * 1.22 + look(uv, max(along, 0.0) + 3.2, grown) * 0.7;
  // Daylight sinks in from the surface.
  c += vec3f(0.02, 0.17, 0.22) * exp(-v * 3.2) * (0.85 + 0.15 * sin(a * TAU * 7.0 + D.time * 0.25));
  c *= D.tint.rgb;
  c = mix(vec3f(0.075, 0.08, 0.105), c, smoothstep(CORE * 0.8, CORE * 1.5, r));
  let rim = smoothstep(RIM - 0.075, RIM - 0.004, around);
  c += vec3f(0.16, 0.42, 0.5) * rim * rim * 0.75;
  let shine = (p - vec2f(-0.42, -0.52)) * vec2f(1.0, 1.5);
  c += (1.0 - smoothstep(0.0, 0.34, length(shine))) * 0.1;
  let inside = 1.0 - smoothstep(RIM - 1.0 / D.half, RIM + 1.0 / D.half, around);
  let out = max(around - RIM, 0.0);
  let glow = (exp(-out * 15.0) * 0.55 + exp(-out * 55.0) * 0.5) * (1.0 - smoothstep(0.9, 1.0, r));
  return vec4f(mix(vec3f(0.22, 0.75, 0.85) * D.tint.rgb * glow, clamp(c, vec3f(0.0), vec3f(1.0)), inside), mix(glow * 0.45, 1.0, inside)) * D.alpha;
}

// Each smaller copy of the picture is the average of the one before.
@fragment fn halve(@builtin(position) at: vec4f) -> @location(0) vec4f {
  return textureSampleLevel(before, smp, at.xy * 2.0 / vec2f(textureDimensions(before)), 0.0);
}
