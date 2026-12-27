// The air above the sea. It is only drawn: the surface stays the top of the world for cells. All of it is a ring
// like the sea below, so patterns have a whole number of repeats around the world.

// How high the air reaches, seen from the surface, before it thins out into space.
fn air_high() -> f32 { return C.world.y * 0.3; }
// What the sky knows about a column of the sea: how thick the ice (or rock) at the surface is, and 1 if it is ice. Below 0 it
// is how high an island of rock rises there.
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
  let water = 1.5 + 1.3 * C.tide + wave * (1.0 + 1.5 * C.storm) * (1.0 - smoothstep(0.0, 4.0, land.x));
  let n = i32(max(round(C.world.x / 17.0), 2.0));
  let rough = x / C.world.x * f32(n);
  let ice = min(land.x, C.world.y * 0.05) * (0.22 + 0.3 * ring(vec2f(rough, 3.0), n) + 0.1 * ring(vec2f(rough * 4.0, 9.0), n * 4));
  let island = -land.y * (0.55 + 0.65 * ring(vec2f(rough * 1.3, 21.0), n * 13 / 10) + 0.22 * ring(vec2f(rough * 6.0, 33.0), n * 6)) - 1.0;
  return max(water, select(ice + 0.5 * smoothstep(0.0, 3.0, land.x), island, land.y < 0.0));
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

// Lightning: how brightly it flashes right now, and where in the view it strikes. It never comes more often than every
// few seconds, and not at all when days fly past.
fn flash() -> vec2f {
  let slot = floor(C.time / 3.1);
  let h = pcg(u32(slot) + 77u);
  if (C.storm < 0.3 || rnd(h) > C.storm * 0.75) { return vec2f(0.0); }
  let t = C.time - slot * 3.1 - 1.8 * rnd(h + 1u);
  if (t < 0.0) { return vec2f(0.0); }
  return vec2f((exp(-t * 7.0) + 0.5 * exp(-abs(t - 0.22) * 16.0)) * C.storm, rnd(h + 2u) - 0.5);
}
// Seconds from the moment a meteor comes into sight until it hits.
const FALL = 7.0;

// The other planets, see planet.rs.
const ICE_MOON = 1u; const HAZE = 2u; const RED_SUN = 3u; const TWINS = 4u; const FIRE = 5u; const MOONS = 6u;
const YOUNG = 7u; const WANDERER = 8u; const SNOWBALL = 9u; const HOTHOUSE = 10u; const SOUR = 11u; const PULSAR = 12u; const THICK = 13u; const WHITE = 14u;
const SLOW = 15u; const HYDROGEN_SKY = 16u; const FLARES = 17u;
// Those that came later, from the salt sea on: the color of the sky near the water and high up.
const LOWS = array(vec3f(0.34, 0.24, 0.16), vec3f(0.1, 0.24, 0.24), vec3f(0.22, 0.24, 0.1), vec3f(0.28, 0.09, 0.26), vec3f(0.18, 0.27, 0.3), vec3f(0.04, 0.16, 0.36), vec3f(0.17, 0.26, 0.09), vec3f(0.36, 0.26, 0.1), vec3f(0.3, 0.13, 0.07), vec3f(0.12, 0.28, 0.27), vec3f(0.3, 0.19, 0.03), vec3f(0.07, 0.2, 0.25), vec3f(0.28, 0.23, 0.17), vec3f(0.12, 0.18, 0.24));
const TOPS = array(vec3f(0.05, 0.08, 0.14), vec3f(0.01, 0.05, 0.12), vec3f(0.05, 0.04, 0.02), vec3f(0.06, 0.015, 0.08), vec3f(0.03, 0.08, 0.13), vec3f(0.004, 0.03, 0.18), vec3f(0.03, 0.07, 0.03), vec3f(0.14, 0.08, 0.02), vec3f(0.08, 0.03, 0.02), vec3f(0.01, 0.07, 0.13), vec3f(0.11, 0.06, 0.01), vec3f(0.01, 0.045, 0.1), vec3f(0.03, 0.09, 0.15), vec3f(0.02, 0.04, 0.08));
// A moon that is `size` large, `at` this place, seen at `q`: its brightness, with craters and a shaded side.
fn small_moon(q: vec2f, at: vec2f, size: f32) -> f32 {
  let d = (q - at) / size;
  return (1.0 - smoothstep(0.95, 1.05, length(d))) * (0.25 + 0.75 * smoothstep(-0.7, 0.5, d.x + d.y)) * (0.6 + 0.6 * cloud(d * 2.6 + at * 40.0 + 30.0));
}
fn high_up(up: f32) -> f32 { return clamp(up / air_high(), 0.0, 1.0); }
fn sky(p: vec2f) -> vec3f {
  let planet = u32(C.more.y);
  let up = -p.y;
  let t = up / air_high();
  let x = p.x / C.world.x;
  let view = C.screen / C.zoom;
  // The sun stands highest at noon. In fast-forward the days fly past, so the light settles and sun and stars fade.
  let high = -cos(C.hour * 6.2831853);
  // Where the sun never moves, each place has its own light for ever.
  let local = select(high, cos((p.x - C.more.z) / C.world.x * 6.2831853), planet == RED_SUN);
  let lit = select(smoothstep(0.1, 1.5, C.day), 0.75 * smoothstep(-0.45, 0.7, local), planet == RED_SUN);
  let night = (1.0 - smoothstep(-0.25, 0.15, local)) * C.clear;
  let dusk = exp(-local * local * 14.0) * C.clear;
  let thin = 1.0 - smoothstep(0.55, 1.35, t);

  // Without oxygen a haze of methane hangs in the air. Green life turns it blue.
  // Much methane paints even a sky with oxygen orange.
  let gases = sea[C.water_w * C.water_h + C.water_w];
  let blue = smoothstep(0.12, 0.75, gases.shown.x) * (1.0 - 0.75 * gases.heat / (gases.heat + 1.0));
  var low = mix(vec3f(0.27, 0.115, 0.04), vec3f(0.055, 0.17, 0.27), blue);
  var top = mix(vec3f(0.06, 0.02, 0.012), vec3f(0.006, 0.035, 0.11), blue);
  if (planet == ICE_MOON) { low = mix(low, vec3f(0.05, 0.1, 0.16), 0.7) * 0.7; top *= 0.25; }
  if (planet == HAZE) { low = vec3f(0.34, 0.17, 0.04); top = vec3f(0.13, 0.055, 0.012); }
  if (planet == RED_SUN) { low = mix(low, vec3f(0.3, 0.07, 0.045), 0.75); top = mix(top, vec3f(0.07, 0.012, 0.03), 0.75); }
  if (planet == TWINS) { low = mix(low, vec3f(0.2, 0.17, 0.13), 0.55); }
  if (planet == FIRE) { low = mix(low, vec3f(0.3, 0.085, 0.03), 0.8); top = mix(top, vec3f(0.05, 0.018, 0.016), 0.8); }
  if (planet == MOONS) { low = mix(low, vec3f(0.05, 0.16, 0.15), 0.7); top = mix(top, vec3f(0.008, 0.045, 0.06), 0.7); }
  if (planet == YOUNG) { low = mix(low, vec3f(0.26, 0.1, 0.075), 0.6); top = mix(top, vec3f(0.045, 0.02, 0.04), 0.6); }
  if (planet == WANDERER) { low = vec3f(0.004, 0.007, 0.014); top = vec3f(0.0); }
  if (planet == SNOWBALL) { low = mix(low, vec3f(0.24, 0.3, 0.36), 0.75); top = mix(top, vec3f(0.05, 0.1, 0.18), 0.6); }
  if (planet == HOTHOUSE) { low = mix(low, vec3f(0.3, 0.24, 0.12), 0.75); top = mix(top, vec3f(0.05, 0.11, 0.1), 0.6); }
  if (planet == SOUR) { low = mix(low, vec3f(0.24, 0.26, 0.06), 0.8); top = mix(top, vec3f(0.05, 0.075, 0.015), 0.8); }
  if (planet == PULSAR) { low = mix(low, vec3f(0.14, 0.07, 0.3), 0.7); top = mix(top, vec3f(0.02, 0.008, 0.07), 0.7); }
  if (planet == THICK) { low = mix(low, vec3f(0.04, 0.2, 0.36), 0.8); top = mix(top, vec3f(0.004, 0.05, 0.19), 0.8); }
  if (planet == WHITE) { low = mix(low, vec3f(0.26, 0.31, 0.42), 0.7); top = mix(top, vec3f(0.02, 0.06, 0.2), 0.6); }
  if (planet == SLOW) { low = mix(low, vec3f(0.2, 0.1, 0.24), 0.65); top = mix(top, vec3f(0.03, 0.014, 0.08), 0.6); }
  if (planet == HYDROGEN_SKY) { low = mix(low, vec3f(0.07, 0.24, 0.2), 0.8); top = mix(top, vec3f(0.012, 0.06, 0.07), 0.75); }
  if (planet == FLARES) { low = mix(low, vec3f(0.3, 0.06, 0.11), 0.75); top = mix(top, vec3f(0.06, 0.008, 0.035), 0.7); }
  if (planet > FLARES) { low = mix(low, LOWS[min(planet - 18u, 13u)], 0.75); top = mix(top, TOPS[min(planet - 18u, 13u)], 0.65); }
  var c = mix(top, low, exp(-3.2 * t)) * (0.03 + 0.72 * lit) * thin;
  c += vec3f(0.0008, 0.0014, 0.0045) + vec3f(0.001, 0.004, 0.009) * exp(-4.0 * t);

  // Sun and moon are far away, so they stay in view when the camera moves along the sea.
  let reach = min(air_high() * 0.85, view.y * 0.42);
  let from_middle = p.x - C.center.x;
  let sun_at = vec2f((C.hour - 0.5) * select(1.5 * view.x, min(1.5 * view.x, C.world.x), planet == RED_SUN), high * reach);
  let away = length(vec2f(from_middle, up) - sun_at) / reach;
  var warm = mix(vec3f(1.0, 0.36, 0.1), vec3f(1.0, 0.86, 0.62), smoothstep(0.0, 0.5, high));
  if (planet == RED_SUN) { warm = vec3f(0.95, 0.2, 0.06); }
  // The flare star flickers.
  if (planet == FLARES) { warm = vec3f(1.0, 0.24, 0.09) * (1.0 + 0.6 * pow(max(sin(C.time * 0.37) * sin(C.time * 0.113), 0.0), 4.0)); }
  if (planet == PULSAR || planet == WHITE) { warm = mix(warm, vec3f(0.7, 0.85, 1.25), 0.85); }
  // How large its disc is.
  let wide_ = array(1.0, 0.45, 0.9, 2.6, 0.85, 1.0, 1.0, 0.9, 0.0, 0.8, 1.2, 0.95, 0.12, 1.0, 1.9, 1.15, 0.7, 1.5, 1.1, 0.9, 0.9, 1.0, 1.05, 1.1, 1.0, 1.45, 0.65, 1.0, 0.3, 1.0, 1.0, 0.5)[min(planet, 31u)];
  c += vec3f(0.42, 0.12, 0.035) * dusk * exp(-5.0 * t) * (0.35 + 0.65 * exp(-pow((from_middle - sun_at.x) / view.x * 3.0, 2.0)));
  if (planet == ICE_MOON) {
    // The giant planet always hangs in the same place. Storms run around it, and it has a ring.
    let q = (vec2f(from_middle, up) - vec2f(-0.27 * view.x, reach * 0.62)) / reach;
    let tilt = vec2f(q.x * 0.95 + q.y * 0.3, q.y * 0.95 - q.x * 0.3);
    let r = length(q) / 0.3;
    let disc = 1.0 - smoothstep(0.985, 1.01, r);
    let line = tilt.y * 18.0 + 0.7 * cloud(vec2f(tilt.x * 9.0 + C.time * 0.01, tilt.y * 30.0) + 50.0);
    let bands = 0.5 + 0.5 * sin(line * 2.2) * (0.6 + 0.4 * sin(line * 5.3));
    let ball = mix(vec3f(0.24, 0.12, 0.06), vec3f(0.42, 0.31, 0.2), bands) * (0.12 + 0.95 * smoothstep(-0.5, 0.9, dot(q / 0.3, vec2f(0.75, 0.5)) + 0.4)) * sqrt(max(1.0 - r * r, 0.0) + 0.05);
    let e = length(vec2f(tilt.x, tilt.y * 5.5)) / 0.3;
    let ring_ = smoothstep(1.3, 1.36, e) * (1.0 - smoothstep(2.0, 2.06, e)) * (0.45 + 0.4 * sin(e * 34.0) * sin(e * 13.0) + 0.15);
    let front = f32(tilt.y < 0.0 || r > 1.0);
    c = mix(c, ball * (0.5 + 0.5 * C.clear), disc * 0.96 * thin);
    c = mix(c, vec3f(0.32, 0.27, 0.2) * 0.8, ring_ * front * 0.6 * thin);
  }
  if (planet == MOONS) {
    let q = vec2f(from_middle, up) / reach;
    let slow = 6.2831853 * vec2f(fract(C.moon + 0.15), fract(C.moon * 2.0 + 0.4));
    let seen = (0.12 + 0.88 * night) * thin * (1.0 - 0.95 * C.storm);
    c += vec3f(0.62, 0.42, 0.3) * seen * small_moon(q, vec2f(0.75 * cos(slow.x) * view.x / reach * 0.4, 0.52 + 0.2 * sin(slow.x)), 0.115);
    c += vec3f(0.34, 0.55, 0.52) * seen * small_moon(q, vec2f(0.8 * cos(slow.y) * view.x / reach * 0.4, 0.72 + 0.12 * sin(slow.y)), 0.04);
  }
  let shine = f32(planet != WANDERER) * smoothstep(-0.12, 0.05, high) * C.clear * (1.0 - 0.95 * C.storm) * (1.0 - 0.85 * C.dust);
  // In an eclipse the moon slides over the sun, and its crown of fire comes out.
  let shadow = length((vec2f(from_middle, up) - sun_at) / reach - vec2f(0.15 * (1.0 - C.eclipse), 0.03 * (1.0 - C.eclipse)));
  let covered = select(0.0, 1.0 - smoothstep(0.062, 0.067, shadow), C.eclipse > 0.0);
  let ray = 0.6 + 0.4 * sin(atan2(up - sun_at.y, from_middle - sun_at.x) * 9.0 + 3.0 * sin(C.time * 0.1));
  c += warm * shine * (0.22 * exp(-away * 5.0) * (1.0 - 0.8 * C.eclipse) + 2.6 * (1.0 - smoothstep(0.062 * wide_, 0.07 * wide_, away)) * select(1.0, 0.25, planet == HAZE) * (1.0 - covered));
  if (planet == TWINS) {
    // The smaller one goes around the larger one.
    let turn = C.time * 0.004 + C.moon * 6.2831853;
    let other = length(vec2f(from_middle, up) - sun_at - vec2f(0.3 * cos(turn), 0.09 * sin(turn)) * reach) / reach;
    c += vec3f(1.0, 0.46, 0.16) * shine * (0.13 * exp(-other * 7.0) + 2.0 * (1.0 - smoothstep(0.034, 0.04, other)));
  }
  if (planet == PULSAR) {
    // Two beams sweep over the sky like those of a lighthouse.
    let to = (vec2f(from_middle, up) - sun_at) / reach;
    let beam = abs(dot(normalize(to + 0.0001), vec2f(cos(C.time * 0.9), sin(C.time * 0.9))));
    c += vec3f(0.3, 0.4, 0.9) * shine * (0.35 * pow(beam, 90.0) + 0.6 * exp(-length(to) * 14.0)) * thin;
  }
  c += vec3f(0.75, 0.8, 0.95) * shine * smoothstep(0.75, 1.0, C.eclipse) * ray * exp(-max(away - 0.06, 0.0) * 13.0) * (1.0 - covered) * 0.8;
  let moon_hour = fract(C.hour + 0.5);
  let moon_at = vec2f((moon_hour - 0.5) * 1.5 * view.x, -high * reach);
  // Around the young Earth it was much nearer. The wanderer has none.
  let near_moon = select(select(1.0, 4.5, planet == YOUNG), 0.0001, planet == WANDERER);
  let to_moon = (vec2f(from_middle, up) - moon_at) / reach / near_moon;
  let disc = 1.0 - smoothstep(0.047, 0.052, length(to_moon));
  let moonlight = smoothstep(-0.05, 0.1, -high) * C.clear * (1.0 - 0.95 * C.storm) * (1.0 - 0.8 * C.dust);
  // It waxes and wanes. The dark part still shows a little of the light that the sea throws back.
  let at_moon = to_moon / 0.05;
  let turn = cos(C.moon * 6.2831853) * sqrt(max(1.0 - at_moon.y * at_moon.y, 0.0));
  let lit_side = select(smoothstep(-0.06, 0.06, -turn - at_moon.x), smoothstep(-0.06, 0.06, at_moon.x - turn), C.moon < 0.5);
  let full = 0.5 - 0.5 * cos(C.moon * 6.2831853);
  c += vec3f(0.6, 0.68, 0.8) * moonlight * (disc * (0.03 + 0.97 * lit_side) * (0.45 + 0.45 * cloud(to_moon * 45.0 + 30.0)) + 0.045 * full * exp(-length(to_moon) * 7.0));

  // Stars: many at night, and always where the air ends.
  let dark = max(night * (1.0 - 0.95 * C.storm), 1.0 - thin) * smoothstep(0.02, 0.25, t) * (1.0 - disc * moonlight);
  if (dark > 0.01) {
    let wide = max(C.screen.y / 1000.0, 0.8);
    c += dark * (vec3f(0.55, 0.65, 0.9) * points(p, 11.0, 0.45, wide * 1.3) + vec3f(1.1, 0.95, 0.75) * points(p + 5.0, 37.0, 0.4, wide * 2.0));
  }

  // Now and then a shooting star.
  let shot = floor(C.time / 9.0);
  let star = pcg(u32(shot) + 31u);
  let flying = (C.time - shot * 9.0) - 7.0 * rnd(star + 3u);
  if (night > 0.2 && flying > 0.0 && flying < 0.8 && C.storm < 0.3) {
    let from_ = vec2f((rnd(star) - 0.5) * view.x, (0.45 + 0.5 * rnd(star + 1u)) * min(reach * 1.2, air_high()));
    let way = normalize(vec2f(select(-1.0, 1.0, rnd(star + 2u) > 0.5), -0.45));
    let q = vec2f(from_middle, up) - from_ - way * flying * view.x * 0.3;
    let along = dot(q, -way) / (view.x * 0.07);
    c += vec3f(0.9, 0.95, 1.1) * night * step(0.0, along) * exp(-along * 4.0) * (1.0 - smoothstep(0.4, 1.4, abs(q.x * way.y - q.y * way.x) * C.zoom / max(C.screen.y / 900.0, 1.0))) * sin(flying / 0.8 * 3.14159);
  }

  // How icy it is around here, softly. In an ice age it snows everywhere.
  var cold = 0.35 * max(C.climate, 0.0);
  for (var i = -5; i <= 5; i++) { let l = column(p.x + f32(i) * C.world.x * 0.008); cold += f32(6 - abs(i)) / 36.0 * max(l.y, 0.0) * smoothstep(0.0, 3.0, l.x); }
  // Northern lights: curtains that hang over the ice at night. While the magnetic poles change places, they burn everywhere.
  let bare = 1.0 - C.magnet;
  cold = max(cold, 1.7 * bare);
  let glow = night * cold * smoothstep(0.12, 0.4, t) * (1.0 - smoothstep(0.7, 1.4, t)) * (1.0 - C.storm);
  if (glow > 0.005) {
    let bend = 1.6 * ring(vec2f(x * 24.0, C.time * 0.05), 24) + 0.5 * ring(vec2f(x * 70.0, C.time * 0.09 + 50.0), 70);
    let foot = 0.22 + 0.13 * bend;
    let rays = 0.45 + 0.55 * ring(vec2f(x * 420.0 + bend * 6.0, C.time * 0.25), 420);
    let curtain = smoothstep(foot - 0.03, foot + 0.05, t) * exp(-max(t - foot, 0.0) * 4.2);
    c += mix(vec3f(0.03, 0.5, 0.24), mix(vec3f(0.32, 0.08, 0.5), vec3f(0.62, 0.05, 0.12), bare), smoothstep(foot + 0.08, foot + 0.5, t)) * curtain * rays * glow * 0.75;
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
  let bolt = flash();
  let body = bright * (0.45 + 0.75 * smoothstep(0.2, 0.62, t) - 0.35 * thick) * (1.0 - 0.8 * C.storm);
  c = mix(c, max(body, vec3f(0.0)), min(thick * 0.85 + veil, 1.0));
  if (bolt.x > 0.004) {
    let strike = C.center.x + bolt.y * view.x * 0.85;
    let kinks = strike + view.x * 0.05 * (cloud(vec2f(up * 9.0 / air_high(), bolt.y * 50.0 + 90.0)) - 0.5) + view.x * 0.02 * (cloud(vec2f(up * 40.0 / air_high(), bolt.y * 90.0 + 190.0)) - 0.5);
    let off = abs(p.x - kinks) * C.zoom / max(C.screen.y / 900.0, 1.0);
    let height = 1.0 - smoothstep(0.24, 0.36, t);
    c += vec3f(0.75, 0.8, 1.2) * bolt.x * height * (2.2 * (1.0 - smoothstep(0.8, 2.2, off)) + 0.35 * exp(-off * 0.05));
    c += vec3f(0.16, 0.19, 0.3) * bolt.x * (0.25 + 1.6 * thick) * exp(-abs(p.x - strike) / view.x * 3.0);
  }
  if (C.rain > 0.02 && t < 0.4) {
    // Streaks that keep their size on the screen.
    let wide = max(C.screen.y / 95.0 / C.zoom, 0.5);
    let n2 = max(round(C.world.x / wide), 2.0);
    let q = (p.x + 0.16 * up) / C.world.x * n2;
    let line = u32((i32(floor(q)) % i32(n2) + i32(n2)) % i32(n2));
    let h = pcg(line * 7919u + 5u);
    let run = up / (wide * 14.0) + C.time * (3.2 + 1.2 * rnd(h + 1u)) + rnd(h + 2u) * 20.0;
    let drop = smoothstep(0.62, 0.95, fract(run)) * (1.0 - smoothstep(0.95, 1.0, fract(run)));
    c += (vec3f(0.07, 0.085, 0.1) * (0.25 + 0.75 * lit) + vec3f(0.2) * bolt.x) * f32(rnd(h) < 0.35 + 0.5 * C.rain) * drop * (1.0 - smoothstep(0.05, 0.16, abs(fract(q) - 0.5))) * C.rain * (1.0 - smoothstep(0.26, 0.4, t));
    c = mix(c, vec3f(0.05, 0.06, 0.07) * (0.1 + 0.9 * lit), 0.35 * C.rain * (1.0 - smoothstep(0.1, 0.4, t)));
  }
  // A waterspout reaches down from the clouds: a thin, swaying tube with a skirt of spray where it touches the sea.
  for (var i = 0u; i < ZONES; i++) {
    if (C.zones[i].w < 6.0 || C.zones[i].y > 1.0 || t > 0.8) { continue; }
    let strong = min(C.zones[i].w / 34.0, 1.0);
    let sway = air_high() * (0.05 * sin(t * 9.0 + C.time * 0.7) + 0.02 * sin(t * 23.0 - C.time * 1.1)) * smoothstep(0.0, 0.2, t);
    var aside = p.x - C.zones[i].x - sway;
    aside -= C.world.x * round(aside / C.world.x);
    let half = air_high() * (0.035 + 0.09 * t + 3.2 * pow(t, 3.2)) * (0.4 + 0.6 * strong);
    let off = aside / half;
    let twist = 0.5 + 0.5 * sin(off * 2.2 + t * 46.0 - C.time * 9.0);
    let reach_down = smoothstep(1.0 - 1.4 * strong, 1.15 - 1.4 * strong, t + 0.15);
    let tube = exp(-pow(off, 4.0)) * reach_down * (1.0 - smoothstep(0.42, 0.62, t));
    c = mix(c, vec3f(0.07, 0.09, 0.11) * (0.15 + 0.85 * lit) * (0.55 + 0.35 * twist + 0.7 * pow(min(abs(off), 1.0), 3.0)), 0.88 * tube);
    // The dark cloud that it hangs from.
    let flat_ = (p.x - C.zones[i].x - C.world.x * round((p.x - C.zones[i].x) / C.world.x)) / (air_high() * 0.9);
    let roof = exp(-flat_ * flat_) * exp(-pow((t - 0.5) / 0.13, 2.0)) * smoothstep(0.1, 0.5, puffs + 0.25);
    c = mix(c, vec3f(0.05, 0.06, 0.075) * (0.15 + 0.85 * lit) * (0.6 + puffs), 0.85 * roof * strong);
    let skirt = exp(-pow(aside / (air_high() * 0.13), 2.0)) * (1.0 - smoothstep(0.02, 0.16, t)) * strong;
    c += vec3f(0.2, 0.24, 0.27) * (0.12 + 0.88 * lit) * skirt * (0.4 + 0.9 * cloud(vec2f(aside * 0.5 + C.time * 4.0, up * 0.6 - C.time * 3.0)));
  }
  // A rainbow stands opposite the sun when rain and sunlight meet.
  let bow = C.rain * (1.0 - smoothstep(0.1, 0.45, C.storm)) * smoothstep(0.05, 0.3, high) * (1.0 - smoothstep(0.55, 0.9, high));
  if (bow > 0.02) {
    let r = (length(vec2f(from_middle + sun_at.x, up + high * reach * 0.5)) / reach - 1.05) / 0.09;
    let band = smoothstep(-0.55, -0.3, r) * (1.0 - smoothstep(0.3, 0.55, r));
    c += bow * 0.16 * band * max(vec3f(1.0 - abs(r - 0.35) * 3.0, 1.0 - abs(r) * 3.0, 1.0 - abs(r + 0.35) * 3.0), vec3f(0.0));
  }
  // Desert dust hangs in the air like yellow fog.
  c = mix(c, vec3f(0.2, 0.12, 0.045) * (0.1 + 0.9 * lit) * (0.6 + 0.7 * puffs), 0.7 * C.sky.z);
  // Over a sea that dries up the air is white with heat and salt, and it shimmers.
  let parched = min(C.sky.w, 2.0) * (0.35 + 0.65 * exp(-3.0 * high_up(up)));
  let haze = vec2f(from_middle * 0.02 + C.time * 0.02, up * 0.025);
  let soft = 0.5 * cloud(haze) + 0.3 * cloud(mat2x2f(1.4, 1.1, -1.1, 1.4) * haze + 7.0) + 0.2 * cloud(mat2x2f(0.8, 3.2, -3.2, 0.8) * haze + 19.0);
  c = mix(c, vec3f(0.36, 0.235, 0.11) * (0.06 + 0.94 * lit) * (0.8 + 0.3 * soft), 0.42 * parched);
  // In a solar storm the sky glows in curtains, at night and faintly by day.
  if (C.sky.y > 0.01) {
    let fold = sin(from_middle * 0.05 + 2.5 * cloud(vec2f(from_middle * 0.02, C.time * 0.08)) * 3.0 + C.time * 0.15);
    let hang = smoothstep(0.1, 0.35, high_up(up)) * (1.0 - smoothstep(0.5, 1.0, high_up(up)));
    c += (vec3f(0.35, 0.05, 0.12) * (0.5 + 0.5 * fold) + vec3f(0.03, 0.3, 0.12) * (0.5 - 0.5 * fold)) * hang * C.sky.y * (1.0 - 0.6 * lit);
  }
  // Pieces of a comet burn up as they fall.
  if (C.sky.x > 0.01) {
    let q = rot(0.5) * vec2f(p.x, p.y) * 0.05;
    let lane = floor(q.x * 3.0);
    let k = rnd(pcg(u32(i32(lane) + 9000)));
    let along = fract(q.y * 0.35 - C.time * (0.5 + 0.5 * k) + k * 7.0);
    let thin = 1.0 - smoothstep(0.0, 0.12, abs(fract(q.x * 3.0) - 0.5));
    c += vec3f(1.1, 1.0, 1.3) * thin * smoothstep(0.75, 1.0, along) * f32(k > 0.45) * C.sky.x;
  }
  // Dust of a meteor hides the sky for days.
  c = mix(c, vec3f(0.06, 0.028, 0.014) * (0.15 + 0.85 * lit) * (0.6 + 0.8 * puffs), 0.8 * C.dust);
  if (C.meteor >= 0.0) {
    var aside = p.x - C.meteor_at * C.world.x;
    aside -= C.world.x * round(aside / C.world.x);
    let size = air_high();
    let way = normalize(vec2f(0.55, -1.0));
    if (C.meteor < FALL) {
      let left = FALL - C.meteor;
      let q = vec2f(aside, up) + way * left * size * 0.3;
      let along = max(dot(q, -way), 0.0) / size;
      let wide = (0.012 + 0.05 * along) * size;
      let off = abs(q.x * way.y - q.y * way.x);
      let tail = exp(-along * 2.4) * exp(-pow(off / wide, 2.0)) * smoothstep(-0.02, 0.0, dot(q, -way) / size);
      c += vec3f(1.6, 0.75, 0.25) * tail * (0.7 + 0.6 * cloud(vec2f(along * 30.0 - C.meteor * 12.0, off / wide * 2.0) + 60.0));
      c += vec3f(3.0, 2.4, 1.8) * (1.0 - smoothstep(0.012, 0.02, length(q) / size)) + vec3f(0.5, 0.25, 0.1) * exp(-length(q) / size * 9.0);
    } else {
      let since = C.meteor - FALL;
      let d = length(vec2f(aside, up * 1.4)) / size;
      c += vec3f(2.4, 1.7, 1.0) * exp(-since * 1.1) * exp(-d * 1.6);
      // A column of steam and dust rises.
      let tall = min(since * 0.22, 1.2);
      let trunk = exp(-pow(aside / (size * (0.05 + 0.03 * since * exp(-since * 0.12)) * (0.6 + 0.8 * t)), 2.0)) * (1.0 - smoothstep(tall * 0.7, tall, t));
      c = mix(c, vec3f(0.2, 0.1, 0.045) * (0.3 + 0.9 * cloud(vec2f(aside, up - since * 6.0) * 14.0 / size + 80.0) + exp(-since * 0.5)), trunk * exp(-since * 0.06) * 0.9);
    }
  }

  // Snow falls over the ice.
  if (cold > 0.02 && t < 0.5) {
    let fall = p + vec2f(2.0 * sin(up * 0.1 + C.time * 0.4), -C.time * 4.0);
    let flake = max(0.32 * C.zoom, C.screen.y / 1100.0);
    c += vec3f(0.3, 0.36, 0.42) * (0.12 + 0.88 * lit) * cold * (1.0 - smoothstep(0.3, 0.5, t)) * (points(fall, 7.0, 0.5, flake) + points(fall * 1.0 + 3.5, 11.0, 0.5, flake * 1.4));
  }
  return c;
}
