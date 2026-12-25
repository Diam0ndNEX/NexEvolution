// The air above the sea. It is only drawn: the surface stays the top of the world for cells. All of it is a ring
// like the sea below, so patterns have a whole number of repeats around the world.

// How high the air reaches, seen from the surface, before it thins out into space.
fn air_high() -> f32 { return C.world.y * 0.3; }
// What the sky knows about a column of the sea: how thick the ice (or rock) at the surface is, and 1 if it is ice.
fn column(x: f32) -> vec2f {
  let f = x * 0.5 - 0.5;
  let w = i32(C.water_w);
  let i = i32(floor(f));
  let row = C.water_w * C.water_h;
  let a = sea[row + u32((i % w + w) % w)]; let b = sea[row + u32(((i + 1) % w + w) % w)];
  return mix(vec2f(a.heat, a.pad), vec2f(b.heat, b.pad), fract(f));
}
// Soft noise from 0 to 1 that repeats after `n` in x.
fn ring(p: vec2f, n: i32) -> f32 {
  let i = vec2i(floor(p)); let t = smoothstep(vec2f(0.0), vec2f(1.0), fract(p));
  let l = u32((i.x % n + n) % n) * 7919u; let r = u32(((i.x + 1) % n + n) % n) * 7919u;
  let y = u32(i.y + 4000);
  return mix(mix(rnd(l + y), rnd(r + y), t.x), mix(rnd(l + y + 1u), rnd(r + y + 1u), t.x), t.y);
}
// How far the water, the ice or a rock rises above the surface at rest. Ice is lighter than water, so a part
// of it always looks out. Waves are calm around it.
fn shore(x: f32, land: vec2f) -> f32 {
  let around = x / C.world.x * 6.2831853;
  let k = max(round(C.world.x / vec3f(74.0, 31.0, 12.0)), vec3f(1.0));
  let wave = 0.8 * sin(around * k.x + C.time * 0.5) + 0.4 * sin(around * k.y - C.time * 0.8) + 0.16 * sin(around * k.z + C.time * 1.4);
  let water = 1.5 + wave * (1.0 + 1.5 * C.storm) * (1.0 - smoothstep(0.0, 4.0, land.x));
  let n = i32(max(round(C.world.x / 17.0), 2.0));
  let rough = x / C.world.x * f32(n);
  let ice = min(land.x, C.world.y * 0.05) * (0.22 + 0.3 * ring(vec2f(rough, 3.0), n) + 0.1 * ring(vec2f(rough * 4.0, 9.0), n * 4));
  return max(water, ice + 0.5 * smoothstep(0.0, 3.0, land.x));
}
// Points that keep their size on the screen, in a grid of `size` units: how bright this pixel is.
fn points(p: vec2f, size: f32, share: f32, wide: f32) -> f32 {
  let n = max(round(C.world.x / size), 2.0);
  let q = vec2f(p.x / C.world.x * n, p.y / size);
  let i = vec2i(floor(q));
  let h = pcg(u32((i.x % i32(n) + i32(n)) % i32(n)) * 7919u + u32(i.y + 100000));
  if (rnd(h) > share) { return 0.0; }
  let at = 0.2 + 0.6 * vec2f(rnd(h + 1u), rnd(h + 2u));
  let d = length((fract(q) - at) * vec2f(C.world.x / n, size)) * C.zoom;
  return (1.0 - smoothstep(wide * 0.4, wide, d)) * (0.3 + 0.7 * rnd(h + 3u));
}

fn sky(p: vec2f) -> vec3f {
  let up = -p.y;
  let t = up / air_high();
  let x = p.x / C.world.x;
  let view = C.screen / C.zoom;
  // The sun stands highest at noon. In fast-forward the days fly past, so the light settles and sun and stars fade.
  let high = -cos(C.hour * 6.2831853);
  let lit = smoothstep(0.1, 1.5, C.day);
  let night = (1.0 - smoothstep(-0.25, 0.15, high)) * C.clear;
  let dusk = exp(-high * high * 14.0) * C.clear;
  let thin = 1.0 - smoothstep(0.55, 1.35, t);

  // Without oxygen a haze of methane hangs in the air. Green life turns it blue.
  let blue = smoothstep(0.12, 0.75, sea[C.water_w * C.water_h + C.water_w].shown.x);
  let low = mix(vec3f(0.27, 0.115, 0.04), vec3f(0.055, 0.17, 0.27), blue);
  let top = mix(vec3f(0.06, 0.02, 0.012), vec3f(0.006, 0.035, 0.11), blue);
  var c = mix(top, low, exp(-3.2 * t)) * (0.03 + 0.72 * lit) * thin;
  c += vec3f(0.0008, 0.0014, 0.0045) + vec3f(0.001, 0.004, 0.009) * exp(-4.0 * t);

  // Sun and moon are far away, so they stay in view when the camera moves along the sea.
  let reach = min(air_high() * 0.85, view.y * 0.42);
  let from_middle = p.x - C.center.x;
  let sun_at = vec2f((C.hour - 0.5) * 1.5 * view.x, high * reach);
  let away = length(vec2f(from_middle, up) - sun_at) / reach;
  let warm = mix(vec3f(1.0, 0.36, 0.1), vec3f(1.0, 0.86, 0.62), smoothstep(0.0, 0.5, high));
  c += vec3f(0.42, 0.12, 0.035) * dusk * exp(-5.0 * t) * (0.35 + 0.65 * exp(-pow((from_middle - sun_at.x) / view.x * 3.0, 2.0)));
  let shine = smoothstep(-0.12, 0.05, high) * C.clear * (1.0 - 0.95 * C.storm);
  c += warm * shine * (0.22 * exp(-away * 5.0) + 2.6 * (1.0 - smoothstep(0.062, 0.07, away)));
  let moon_hour = fract(C.hour + 0.5);
  let moon_at = vec2f((moon_hour - 0.5) * 1.5 * view.x, -high * reach);
  let to_moon = (vec2f(from_middle, up) - moon_at) / reach;
  let disc = 1.0 - smoothstep(0.047, 0.052, length(to_moon));
  let moonlight = smoothstep(-0.05, 0.1, -high) * C.clear * (1.0 - 0.95 * C.storm);
  c += vec3f(0.6, 0.68, 0.8) * moonlight * (disc * (0.45 + 0.45 * cloud(to_moon * 45.0 + 30.0)) + 0.035 * exp(-length(to_moon) * 7.0));

  // Stars: many at night, and always where the air ends.
  let dark = max(night * (1.0 - 0.95 * C.storm), 1.0 - thin) * smoothstep(0.02, 0.25, t) * (1.0 - disc * moonlight);
  if (dark > 0.01) {
    let wide = max(C.screen.y / 1000.0, 0.8);
    c += dark * (vec3f(0.55, 0.65, 0.9) * points(p, 11.0, 0.45, wide * 1.3) + vec3f(1.1, 0.95, 0.75) * points(p + 5.0, 37.0, 0.4, wide * 2.0));
  }

  // How icy it is around here, softly.
  var cold = 0.0;
  for (var i = -5; i <= 5; i++) { let l = column(p.x + f32(i) * C.world.x * 0.008); cold += f32(6 - abs(i)) / 36.0 * l.y * smoothstep(0.0, 3.0, l.x); }
  // Northern lights: curtains that hang over the ice at night.
  let glow = night * cold * smoothstep(0.12, 0.4, t) * (1.0 - smoothstep(0.7, 1.4, t)) * (1.0 - C.storm);
  if (glow > 0.005) {
    let bend = 1.6 * ring(vec2f(x * 24.0, C.time * 0.05), 24) + 0.5 * ring(vec2f(x * 70.0, C.time * 0.09 + 50.0), 70);
    let foot = 0.22 + 0.13 * bend;
    let rays = 0.45 + 0.55 * ring(vec2f(x * 420.0 + bend * 6.0, C.time * 0.25), 420);
    let curtain = smoothstep(foot - 0.03, foot + 0.05, t) * exp(-max(t - foot, 0.0) * 4.2);
    c += mix(vec3f(0.03, 0.5, 0.24), vec3f(0.32, 0.08, 0.5), smoothstep(foot + 0.08, foot + 0.5, t)) * curtain * rays * glow * 0.75;
  }

  // Clouds drift around the world once an hour, the upper ones twice as fast.
  let lap = C.time / 3600.0;
  let n = i32(max(round(C.world.x / (C.world.y * 0.16)), 3.0));
  let nf = f32(n);
  // The noise bends itself, so that the edges curl.
  let flat_ = vec2f((x + lap) * nf, t * 4.2);
  let q = flat_ + 0.35 * vec2f(ring(flat_ * 3.0 + vec2f(0.0, 220.0), n * 3), ring(flat_ * 3.0 + vec2f(0.0, 260.0), n * 3)) - 0.17;
  let puffs = 0.5 * ring(q, n) + 0.26 * ring(q * 2.0 + vec2f(0.0, 40.0), n * 2) + 0.13 * ring(q * 4.0 + vec2f(0.0, 80.0), n * 4) + 0.07 * ring(q * 9.0 + vec2f(0.0, 170.0), n * 9) + 0.04 * ring(q * 21.0 + vec2f(0.0, 330.0), n * 21);
  let layer = smoothstep(0.12, 0.34, t) * (1.0 - smoothstep(0.5, 0.85, t));
  let thick = smoothstep(0.54 - 0.3 * C.storm, 0.76 - 0.2 * C.storm, puffs) * layer;
  let veil = smoothstep(0.35, 1.0, ring(vec2f((x + 2.0 * lap) * nf, t * 7.0 + 300.0), n) * (0.45 + ring(vec2f((x + 2.0 * lap) * nf * 3.0 + t * 6.0, t * 60.0 + 400.0), n * 3))) * smoothstep(0.55, 0.75, t) * (1.0 - smoothstep(0.85, 1.1, t)) * 0.25;
  // Bright above and shaded below, and red at dawn and dusk.
  let bright = mix(vec3f(0.012, 0.018, 0.034), mix(vec3f(0.42, 0.24, 0.13), vec3f(0.36, 0.4, 0.45), blue), lit) + vec3f(0.34, 0.1, 0.05) * dusk;
  let body = bright * (0.45 + 0.75 * smoothstep(0.2, 0.62, t) - 0.35 * thick) * (1.0 - 0.8 * C.storm);
  c = mix(c, max(body, vec3f(0.0)), min(thick * 0.85 + veil, 1.0));

  // Snow falls over the ice.
  if (cold > 0.02 && t < 0.5) {
    let fall = p + vec2f(2.0 * sin(up * 0.1 + C.time * 0.4), -C.time * 4.0);
    let flake = max(0.32 * C.zoom, C.screen.y / 1100.0);
    c += vec3f(0.3, 0.36, 0.42) * (0.12 + 0.88 * lit) * cold * (1.0 - smoothstep(0.3, 0.5, t)) * (points(fall, 7.0, 0.5, flake) + points(fall * 1.0 + 3.5, 11.0, 0.5, flake * 1.4));
  }
  return c;
}
