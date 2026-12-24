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
// Brightness is squeezed as a whole, so strong light keeps its colour and only the very brightest turns white.
@fragment fn finish(in: V) -> @location(0) vec4f {
  var c = textureSample(src, smp, in.uv).rgb + textureSample(glow, smp, in.uv).rgb * 0.055;
  c *= 1.25;
  let top = max(max(c.r, c.g), max(c.b, 1e-5));
  let low = (top * (2.51 * top + 0.03)) / (top * (2.43 * top + 0.59) + 0.14);
  c = mix(c / top, vec3f(1.0), 0.55 * smoothstep(1.0, 7.0, top)) * low;
  c = pow(clamp(c, vec3f(0.0), vec3f(1.0)), vec3f(1.0 / 2.2));
  let n = fract(sin(dot(in.clip.xy, vec2f(12.9898, 78.233))) * 43758.547) - 0.5;
  return vec4f(c + n / 255.0, 1.0);
}
