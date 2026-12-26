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
  return textureSampleLevel(src, smp, uv, 0.0).rgb + textureSampleLevel(glow, smp, uv, 0.0).rgb * 0.062;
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
// A little more depth and colour, and corners that are a bit darker, as in a good lens.
fn graded(light: vec3f, uv: vec2f) -> vec3f {
  let off = uv - 0.5;
  let c = tone(light * (1.0 - 0.42 * dot(off, off)));
  let grey = dot(c, vec3f(0.3, 0.55, 0.15));
  let rich = max(mix(vec3f(grey), c, 1.13), vec3f(0.0));
  return mix(rich, rich * rich * (3.0 - 2.0 * rich), 0.12);
}
@fragment fn finish(in: V) -> @location(0) vec4f { return print(graded(seen(in.uv), in.uv), in.clip); }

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

// ---- the world as one cell senses it ----
// Only what reaches its brain is drawn here: how bright it is, what it smells and from where, and touch.
struct Senses {
  mid: vec2f, radius: f32,         // where the cell is on the screen, in pixels
  peek: f32,                       // how much of the real world shows, from 0 to 1
  fwd: vec2f, time: f32, touch: f32,
  light: vec4f,                    // how bright, how much more to its right, how much more ahead, its energy
  food: vec4f,                     // to its right, ahead, how much is here, its inner clock
  prey: vec4f, foe: vec4f,         // to its right, ahead
  more: vec4f,                     // warmth, how strongly others swim nearby, flashes
  paint: array<vec4f, 3>,          // the colours of food, prey and enemies
}
@group(1) @binding(0) var<uniform> S: Senses;

fn dice(p: vec2f) -> f32 { return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.547); }
fn cloud(p: vec2f) -> f32 {
  let i = floor(p); let f = fract(p);
  let t = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  return mix(mix(dice(i), dice(i + vec2f(1.0, 0.0)), t.x), mix(dice(i + vec2f(0.0, 1.0)), dice(i + 1.0), t.x), t.y);
}
// Two layers, turned against each other, so that no straight edges of the squares show.
fn mist(p: vec2f) -> f32 {
  let a = vec2f(0.8 * p.x - 0.6 * p.y, 0.6 * p.x + 0.8 * p.y);
  let b = vec2f(0.35 * p.x + 0.94 * p.y, 0.35 * p.y - 0.94 * p.x);
  return 0.6 * cloud(a) + 0.4 * cloud(b * 1.7 + 19.3);
}
fn toward(right: f32, ahead: f32) -> vec2f { return S.fwd * ahead + vec2f(-S.fwd.y, S.fwd.x) * right; }
// A smell that comes from one side. `p` is the place around the cell, in radii.
fn plume(p: vec2f, v: vec2f) -> f32 {
  let much = min(length(v), 1.4);
  if (much < 0.02) { return 0.0; }
  let d = max(length(p), 0.01);
  let there = 0.5 + 0.5 * dot(p / d, v / length(v));
  return much * pow(max(there, 0.0), 5.0) * exp(-0.42 * (d - 1.0)) * smoothstep(1.02, 1.5, d) * (0.45 + 0.9 * mist(p * 0.9 + v * S.time * 0.3));
}
@fragment fn senses(in: V) -> @location(0) vec4f {
  let p = (in.clip.xy - S.mid) / S.radius;
  let d = max(length(p), 0.01);
  let real = tone(seen(in.uv));
  // Light has no shapes for a cell. An eyespot only tells on which side there is more of it.
  let slope = clamp(1.0 + 0.45 * dot(p, toward(S.light.y, S.light.z)), 0.15, 2.6);
  // Warm water looks redder, cold water bluer.
  let warm = clamp(S.more.x, -1.0, 1.0);
  var c = (vec3f(0.045, 0.13, 0.17) + warm * vec3f(0.05, -0.012, -0.045)) * S.light.x * slope * (0.75 + 0.4 * mist(p * 0.5 + S.time * 0.06)) * exp(-0.13 * d);
  // Flashes of others reach the whole cell, and their strokes arrive as waves.
  c += vec3f(0.12, 0.3, 0.42) * S.more.z * exp(-0.3 * d);
  let wave = 0.5 + 0.5 * sin(d * 9.0 + S.time * 7.0);
  c += vec3f(0.1, 0.17, 0.2) * S.more.y * wave * wave * wave * exp(-0.9 * max(d - 1.1, 0.0)) * smoothstep(1.1, 1.3, d);
  // Food: fine grains.
  let food = S.food.z * 0.6 * exp(-0.5 * max(d - 1.0, 0.0)) + plume(p, toward(S.food.x, S.food.y));
  let g = p * 4.5 + toward(S.food.x, S.food.y) * S.time * 0.4 + vec2f(sin(S.time * 0.3 + p.y), cos(S.time * 0.25 + p.x)) * 0.2;
  let h = floor(g);
  let off = fract(g) - 0.5 - (vec2f(dice(h + 3.1), dice(h + 7.7)) - 0.5) * 0.6;
  let grain = step(dice(h), food * 1.3) * (1.0 - smoothstep(0.05, 0.15, length(off)));
  c += S.paint[0].rgb * (0.08 * food + 0.7 * grain * min(food * 2.0, 1.0));
  // Prey: soft bubbles.
  let prey = plume(p, toward(S.prey.x, S.prey.y));
  let b = p * 1.5 + toward(S.prey.x, S.prey.y) * S.time * 0.35;
  let bi = floor(b);
  let away = length(fract(b) - 0.5 - (vec2f(dice(bi + 1.7), dice(bi + 5.3)) - 0.5) * 0.2);
  // Small enough to stay within its square.
  let size = 0.16 + 0.15 * dice(bi + 9.0);
  c += S.paint[1].rgb * prey * (0.28 + 0.8 * (1.0 - smoothstep(0.0, 0.07, abs(away - size))) + 0.25 * (1.0 - smoothstep(size - 0.05, size, away)));
  // Enemies: sharp rays that beat.
  let foe = plume(p, toward(S.foe.x, S.foe.y));
  let ray = pow(mist(p / d * 13.0 + 40.0), 4.0) * 5.0;
  c += S.paint[2].rgb * foe * (0.16 + 0.6 * ray * (0.55 + 0.45 * sin(d * 6.0 + S.time * 6.0)));
  // The skin feels touch, but not where. Under it the inner clock beats.
  let from_skin = (d - 1.13) / 0.045;
  let skin = exp(-from_skin * from_skin);
  c += vec3f(0.75, 0.93, 1.0) * skin * (0.05 + 0.03 * S.food.w + 0.9 * S.touch);
  // Its own body is all that it knows from within.
  c = mix(c, real * (0.3 + 0.7 * S.light.w), 1.0 - smoothstep(1.02, 1.12, d));
  return print(mix(c, real, S.peek), in.clip);
}
