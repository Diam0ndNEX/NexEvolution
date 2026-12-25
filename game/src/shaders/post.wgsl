// The glow: bright light spreads into the water around it.
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var glow: texture_2d<f32>;

struct V { @builtin(position) clip: vec4f, @location(0) uv: vec2f }
@vertex fn vs(@builtin(vertex_index) v: u32) -> V {
  let q = vec2f(f32((v << 1u) & 2u), f32(v & 2u));
  return V(vec4f(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0, 0.0, 1.0), q);
}
@fragment fn down(in: V) -> @location(0) vec4f {
  let t = 1.0 / vec2f(textureDimensions(src));
  var c = textureSample(src, smp, in.uv) * 4.0;
  c += textureSample(src, smp, in.uv + t * vec2f(-1.0, -1.0));
  c += textureSample(src, smp, in.uv + t * vec2f(1.0, -1.0));
  c += textureSample(src, smp, in.uv + t * vec2f(-1.0, 1.0));
  c += textureSample(src, smp, in.uv + t * vec2f(1.0, 1.0));
  // One broken pixel must never spread over the whole picture.
  return vec4f(clamp(c.rgb / 8.0, vec3f(0.0), vec3f(200.0)), 1.0);
}
@fragment fn up(in: V) -> @location(0) vec4f {
  let t = 1.0 / vec2f(textureDimensions(src));
  var c = vec3f(0.0);
  for (var i = 0; i < 4; i++) {
    let s = vec2f(f32(i & 1), f32(i >> 1u)) * 2.0 - 1.0;
    c += textureSample(src, smp, in.uv + t * s * 0.5).rgb * 2.0;
  }
  c += textureSample(src, smp, in.uv + t * vec2f(1.0, 0.0)).rgb + textureSample(src, smp, in.uv - t * vec2f(1.0, 0.0)).rgb;
  c += textureSample(src, smp, in.uv + t * vec2f(0.0, 1.0)).rgb + textureSample(src, smp, in.uv - t * vec2f(0.0, 1.0)).rgb;
  return vec4f(c / 12.0 * 0.8, 1.0);
}
fn seen(uv: vec2f) -> vec3f {
  return textureSampleLevel(src, smp, uv, 0.0).rgb + textureSampleLevel(glow, smp, uv, 0.0).rgb * 0.055;
}
// Brightness is squeezed as a whole, so strong light keeps its colour and only the very brightest turns white.
fn tone(light: vec3f) -> vec3f {
  let c = light * 1.25;
  let top = max(max(c.r, c.g), max(c.b, 1e-5));
  let low = (top * (2.51 * top + 0.03)) / (top * (2.43 * top + 0.59) + 0.14);
  return mix(c / top, vec3f(1.0), 0.55 * smoothstep(1.0, 7.0, top)) * low;
}
fn print(c: vec3f, at: vec4f) -> vec4f {
  let n = fract(sin(dot(at.xy, vec2f(12.9898, 78.233))) * 43758.547) - 0.5;
  return vec4f(pow(clamp(c, vec3f(0.0), vec3f(1.0)), vec3f(1.0 / 2.2)) + n / 255.0, 1.0);
}
@fragment fn finish(in: V) -> @location(0) vec4f { return print(tone(seen(in.uv)), in.clip); }

// ---- looks of real microscopes ----
fn bright(c: vec3f) -> f32 { return dot(c, vec3f(0.3, 0.5, 0.2)); }
// How much light and dark change around a place, over `wide` pixels.
fn edge(uv: vec2f, wide: f32) -> f32 {
  let t = wide / vec2f(textureDimensions(src));
  let x = bright(tone(textureSampleLevel(src, smp, uv + vec2f(t.x, 0.0), 0.0).rgb)) - bright(tone(textureSampleLevel(src, smp, uv - vec2f(t.x, 0.0), 0.0).rgb));
  let y = bright(tone(textureSampleLevel(src, smp, uv + vec2f(0.0, t.y), 0.0).rgb)) - bright(tone(textureSampleLevel(src, smp, uv - vec2f(0.0, t.y), 0.0).rgb));
  return length(vec2f(x, y));
}
// Light from the side: only what scatters it is seen, on black.
@fragment fn dark_field(in: V) -> @location(0) vec4f {
  let c = tone(textureSample(src, smp, in.uv).rgb);
  let e = edge(in.uv, 1.0) * 1.1 + edge(in.uv, 2.5) * 0.6;
  let own = c / max(max(c.r, c.g), max(c.b, 0.05));
  let light = mix(vec3f(1.0, 0.93, 0.78), own, 0.45) * (pow(e, 1.2) * 1.5 + 0.1 * smoothstep(0.12, 0.6, bright(c)));
  return print(light, in.clip);
}
// Two dyes on a bright background: a blue one that clings to DNA, and a pink one for the rest of the body.
@fragment fn stained(in: V) -> @location(0) vec4f {
  let c = tone(textureSample(src, smp, in.uv).rgb);
  let deep = bright(c);
  let much = smoothstep(0.1, 0.75, deep) * 1.25 + edge(in.uv, 1.2) * 0.8;
  let top = max(max(c.r, c.g), max(c.b, 1e-3));
  let blue = smoothstep(0.12, 0.5, (min(c.b, c.r * 1.6) - c.g) / top);
  let pink_dye = vec3f(0.10, 0.95, 0.42);
  let blue_dye = vec3f(1.25, 1.65, 0.45);
  let paper = vec3f(0.93, 0.9, 0.86) * (1.0 - 0.35 * dot(in.uv - 0.5, in.uv - 0.5));
  return print(paper * exp(-much * mix(pink_dye, blue_dye * 1.5, blue)), in.clip);
}
// Rays go through everything, and thick parts hold back more of them, so everything overlaps in cold light.
@fragment fn x_ray(in: V) -> @location(0) vec4f {
  let c = tone(textureSample(src, smp, in.uv).rgb);
  let v = pow(smoothstep(0.03, 1.0, max(bright(c), 0.55 * max(c.r, max(c.g, c.b)))), 0.9) * 0.75 + edge(in.uv, 1.5) * 0.55;
  let cold = mix(vec3f(0.0, 0.006, 0.018), vec3f(0.2, 0.48, 0.72), smoothstep(0.0, 0.5, v));
  return print(mix(cold, vec3f(0.93, 0.98, 1.0), smoothstep(0.35, 1.05, v)), in.clip);
}
