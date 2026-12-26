// How a cell decides. Here the water is only read, so it needs no atomics, which would keep the card from remembering it.
@group(0) @binding(8) var<storage, read_write> water: array<i32>;
fn wet(i: u32) -> i32 { return water[i]; }

// What the network wants, kept in the cell itself: living and swimming need it in every step, and fetching it from
// the signals takes much longer. Two numbers of four bytes each: how to stretch, smell, dive, and flash or fire | grip,
// grow, rest and divide.
fn pack_acts(base: u32) -> vec2u {
  let a = vec4f(signals[base + STRETCH], signals[base + SMELL], signals[base + DIVE], 0.6 * f32(signals[base + FLASH] > 0.6) + 0.3 * f32(signals[base + FIRE] > 0.6));
  let b = vec4f(signals[base + GRIP], signals[base + GROW], signals[base + REST], signals[base + SPLIT_NOW]);
  return vec2u(pack4x8snorm(a), pack4x8snorm(b));
}
// ---- 4. chemical signals: how a cell decides ----
// How much a cell finds here that it can live from: the chemicals its enzymes are for, each counted against the amount
// that feeds it half as fast as can be, and for plants the salts they grow from.
fn usable(at: u32, fuel: vec4f, soup: f32, green: f32) -> f32 {
  let chem = vec4f(look(at, SULFIDE), look(at, METHANE), look(at, NITROGEN), look(at, IRON));
  return dot(fuel, chem) + soup * look(at, BROTH) + green * (look(at, NITROGEN) + look(at, NITRATE)) / 50.0;
}
// How much harms it here: sour water, too much ammonium, viruses, harsh light, warmth it isn't made for, and for those
// who breathe, water without oxygen. From 1 on it is in real trouble.
fn danger(at: u32, p: vec2f, breathes: f32, warm: f32) -> f32 {
  let sick = viruses_at(at).x;
  return sourness(at) + max(look(at, NITROGEN) / 450.0 - 1.0, 0.0) + sick / (sick + 20.0) + 2.0 * burns(p, 0.0, 0.0)
    + max(abs(look(at, HEAT) / 1000.0 - warm) - 0.25, 0.0) + breathes * max(1.0 - look(at, OXYGEN) / 60.0, 0.0);
}
// The twelve signals that neither sense nor move anything.
fn is_thought(n: u32) -> bool { return n < 20u || n >= 56u; }
// A thought comes up at once, and fades after a time that its link to itself sets: not at all without one, and after a
// minute with the strongest. The brain page shows the same time, see `remembers` in cell.rs.
fn fades(was: f32, now: f32, hold: f32, settles: f32, since: f32) -> f32 {
  if (hold <= 0.0 || abs(now) >= abs(was)) { return settles; }
  return min(settles, 1.0 - exp(-since / max(exp(4.1 * hold) - 1.0, 0.01)));
}
// Links only lead to the signals 16 to 31 and 56 to 63. Their sums lie close together: short lists are what the card can
// keep at hand. The first eight seats are for links that lead anywhere else, which count for nothing.
fn seat(to: u32) -> u32 { return select(select(0u, to - 48u, to >= 56u), to, to >= 16u && to < 32u); }
@compute @workgroup_size(64)
fn decide(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= P.capacity) { return; }
  // In the longest steps each cell decides in every second one, 64 neighbours in the list together, because deciding
  // takes long. In between, it goes on with what it was doing.
  let halves = P.stride > 4.0;
  if (halves && (((id.x >> 6u) + P.tick) & 1u) == 1u) { return; }
  let since = P.dt * select(1.0, 2.0, halves);
  var c = cells[id.x];
  if (c.alive == 0u) { return; }
  if (c.rest > 0.0) {
    cells[id.x].thrust = 0.0; cells[id.x].turn = 0.0; cells[id.x].mouth = -1.0;
    // The wish to rest fades, so nobody sleeps for ever.
    signals[id.x * SIGNALS + REST] *= exp(-0.03 * since);
    cells[id.x].acts = pack_acts(id.x * SIGNALS);
    return;
  }
  dice = pcg(c.seed ^ (P.tick * 2654435769u));
  let b = f32(max(body(&c), 1));
  let base = id.x * SIGNALS;
  var s: array<f32, SIGNALS>;
  for (var n = 16u; n < 32u; n++) { s[n] = signals[base + n]; }
  for (var n = 56u; n < 64u; n++) { s[n] = signals[base + n]; }
  let fwd = vec2f(cos(c.angle), sin(c.angle));
  let side = vec2f(-fwd.y, fwd.x);
  let reach = c.radius + 2.5;
  let pl = c.pos + (fwd + side) * reach;
  let pr = c.pos + (fwd - side) * reach;
  let here = spot(c.pos); let l = spot(pl); let r = spot(pr);
  let seen = species[TABLE + id.x].kinds[1]; let mind = species[TABLE + id.x].kinds[6]; let small_brain = species[TABLE + id.x].kinds[5].w;
  // An eye that lies in a cup tells directions better than a flat spot.
  let eye = clamp(f32(c.org[EYESPOT]) / b * 100.0, 0.0, 1.0) * (1.0 + 1.5 * seen.x);
  let light = sun(c.pos);
  let ll = sun(pl) / light - 1.0;
  let lr = sun(pr) / light - 1.0;
  let steep = P.world.y * 0.1;
  let food = look(here, SUGAR) + look(here, DEBRIS_C);
  let fl = look(l, SUGAR) + look(l, DEBRIS_C); let fr = look(r, SUGAR) + look(r, DEBRIS_C);
  // Everyone follows the smell of what it eats, plants, animals or both, and notices who hunts it.
  let kind = species[TABLE + id.x].kind;
  let likes = diet(species[TABLE + id.x].taste);
  let foe = select(SCENT_HUNTER, SCENT_GRAZER, kind == 0u || kind == 3u);
  let gh = prey_at(here, likes); let gl = prey_at(l, likes); let gr = prey_at(r, likes);
  let hh = look(here, foe); let hl = look(l, foe); let hr = look(r, foe);
  s[0] = 1.0;
  // Night falls on everyone, so cells can feel the time of day here too.
  s[1] = light * 2.0 - 1.0 + 0.3 * (P.day - 1.0);
  s[2] = clamp((ll - lr) * steep, -1.0, 1.0) * eye;
  s[3] = clamp((ll + lr) * steep * 0.5, -1.0, 1.0) * eye;
  s[4] = clamp((fl - fr) / (fl + fr + 12.0) * 3.0, -1.0, 1.0);
  s[5] = clamp((fl + fr - 2.0 * food) / (fl + fr + 24.0) * 2.0, -1.0, 1.0);
  s[6] = clamp((gl - gr) / (gl + gr + 30.0) * 3.0, -1.0, 1.0);
  s[7] = clamp((gl + gr - 2.0 * gh) / (gl + gr + 45.0) * 2.0, -1.0, 1.0);
  s[8] = clamp((hl - hr) / (hl + hr + 6.0) * 3.0, -1.0, 1.0);
  s[9] = clamp((hl + hr - 2.0 * hh) / (hl + hr + 12.0) * 2.0, -1.0, 1.0);
  s[10] = clamp(c.atp / b, 0.0, 1.0) * 2.0 - 1.0;
  s[11] = min(c.touched, 1.0);
  s[12] = clamp(f32(c.sugar) / b, 0.0, 1.0) * 2.0 - 1.0;
  s[13] = clamp(food / 60.0, 0.0, 1.0);
  // The inner clock ticks fast in everyone, until it learns to follow day and night. Then it runs a little ahead.
  s[14] = select(sin(P.time * 1.7 + f32(c.seed & 1023u) * 0.0061), sin(P.time * (6.2831853 / 180.0) + 0.5), mind.x > 0.3);
  s[15] = roll() * 2.0 - 1.0;
  s[32] = clamp((look(here, HEAT) / 1000.0 - 1.0) * 1.5, -1.0, 1.0);
  s[33] = clamp(look(here, SALT) / 300.0 - 1.0, -1.0, 1.0);
  // Carbon dioxide makes water sour.
  s[34] = clamp(look(here, CO2) / 450.0 - 1.0, -1.0, 1.0);
  s[35] = clamp(look(here, OXYGEN) / 400.0 - 1.0, -1.0, 1.0);
  s[36] = c.shaken;
  // Heavy grains inside the cell show it which way is up.
  s[37] = -side.y;
  s[38] = -fwd.y;
  s[39] = c.kin;
  s[40] = c.seen;
  s[41] = min(c.harm, 1.0);
  s[42] = clamp(c.stress * 3.0, -1.0, 1.0);
  // The smell of its own kind, here and more to one side.
  let odor = species[TABLE + id.x].odor;
  s[43] = familiar(here, odor);
  s[44] = clamp((familiar(l, odor) - familiar(r, odor)) * 3.0, -1.0, 1.0);
  // What it can live from in the water, and what harms it there. Each cell smells both by what its own genes make of
  // them, here, to the left and to the right. So the same senses serve on every kind of water.
  let green = f32(c.org[CHLOROPLASTS] > 0);
  let fuel = vec4f(species[TABLE + id.x].skin_vent / 60.0, species[TABLE + id.x].bond.y / 8.0, species[TABLE + id.x].bond.z / 50.0, species[TABLE + id.x].bond.w / 6.0);
  let soup = species[TABLE + id.x].leftover / 40.0;
  let uh = usable(here, fuel, soup, green); let ul = usable(l, fuel, soup, green); let ur = usable(r, fuel, soup, green);
  s[48] = uh / (1.0 + uh);
  s[49] = clamp((ul - ur) / (ul + ur + 0.4) * 3.0, -1.0, 1.0);
  s[50] = clamp((ul + ur - 2.0 * uh) / (ul + ur + 0.8) * 2.0, -1.0, 1.0);
  let breathes = f32(c.org[MITOCHONDRIA] > 0);
  let made_for = species[TABLE + id.x].warm;
  let dh = danger(here, c.pos, breathes, made_for); let dl = danger(l, pl, breathes, made_for); let dr = danger(r, pr, breathes, made_for);
  s[51] = min(dh, 1.0);
  s[52] = clamp((dl - dr) / (dl + dr + 0.2) * 3.0, -1.0, 1.0);
  s[53] = clamp((dl + dr - 2.0 * dh) / (dl + dr + 0.4) * 2.0, -1.0, 1.0);
  // Storms churn the upper water.
  s[54] = clamp(P.storm * exp(-7.0 * depth_of(c.pos.y)) * 1.5, 0.0, 1.0);
  // Poison of others in its body.
  s[55] = min(c.venom, 1.0);
  // Eyes see who is near, as long as there is some light: prey and enemies, to one side and ahead. A cup sees sharper.
  let whom = push[id.x * 3u + 2u];
  let lit = eye * min(light * 4.0 + c.seen, 1.0);
  let food_at = unpack2x16snorm(bitcast<u32>(whom.x)) * lit; let foe_at = unpack2x16snorm(bitcast<u32>(whom.y)) * lit;
  s[64] = clamp(dot(food_at, side), -1.0, 1.0); s[65] = clamp(dot(food_at, fwd), -1.0, 1.0);
  s[66] = clamp(dot(foe_at, side), -1.0, 1.0); s[67] = clamp(dot(foe_at, fwd), -1.0, 1.0);
  // Everyone notices where a flash comes from, and where something touches the skin.
  let flash_at = unpack2x16snorm(bitcast<u32>(whom.z)); let touch_at = unpack2x16snorm(bitcast<u32>(whom.w));
  s[68] = dot(flash_at, side); s[69] = dot(flash_at, fwd);
  s[70] = dot(touch_at, side); s[71] = dot(touch_at, fwd);
  // The alarm of others, the pressure of the deep, and parasites inside.
  let ah = look(here, ALARM); let al = look(l, ALARM); let ar = look(r, ALARM);
  s[72] = ah / (ah + 10.0);
  s[73] = clamp((al - ar) / (al + ar + 4.0) * 3.0, -1.0, 1.0);
  s[74] = clamp(depth_of(c.pos.y) - 1.0, -1.0, 1.0);
  s[75] = min(c.lodgers * 0.5, 1.0);
  // What flows into each thought and each wish, at its `seat`.
  var acc: array<f32, 32>;
  // A link from a thought to itself says how long the thought remembers, see `fades`.
  var hold: array<f32, 32>;
  let first = id.x * LINKS;
  // A small brain uses only the first of its links.
  let used = LINKS - u32(small_brain * 6.8) * 16u;
  // Links learn on every eighth step, and eight times as much at once.
  // Cells that the card works on side by side take their turn together, or nothing would be saved.
  if ((((id.x >> 6u) + P.tick) & 7u) == 0u) {
    // What it did is kept up when things got better since it last learned: more energy than before, or less harm
    // around it. When they got worse, it is weakened. Being well fed counts a little by itself, and what hurts teaches
    // those who can be afraid.
    let energy = c.atp / b;
    let harm = min(dh, 2.0);
    let better = clamp((energy - signals[base + HAD_ENERGY]) * 12.0, -1.0, 1.0) + clamp((signals[base + HAD_DANGER] - harm) * 6.0, -1.0, 1.0);
    signals[base + HAD_ENERGY] = energy;
    signals[base + HAD_DANGER] = harm;
    let mood = (1.0 + 2.0 * species[TABLE + id.x].lodge.y) * (0.04 * clamp(better, -1.0, 1.0) + 0.004 * clamp(energy - 0.4, -1.0, 1.0) - 0.04 * mind.y * min(c.spark + 2.0 * c.venom, 1.0));
    for (var n = first; n < first + used; n++) {
      let q = links[n];
      let learned = unpack2x16snorm(q.y);
      let dst = (q.x >> 8u) & 63u;
      let src = q.x & 127u;
      let v = s[min(src, SIGNALS - 1u)];
      let strength = unpack2x16snorm(q.x).y * 2.0 + learned.x * 0.3;
      if (src == dst && is_thought(dst)) { hold[seat(dst)] = max(hold[seat(dst)], abs(strength) / 2.4); } else { acc[seat(dst)] += strength * v; }
      let trace = learned.y * 0.43 + 0.57 * v * s[dst];
      links[n].y = pack2x16snorm(vec2f(clamp(learned.x * 0.992 + mood * trace, -1.0, 1.0), trace));
    }
    shorten(id.x);
  } else {
    let at = (P.capacity * 2u + id.x) * (LINKS / 2u);
    for (var n = at; n < at + used / 2u; n++) {
      let q = links[n];
      let src = q & vec2u(127u); let dst = (q >> vec2u(8u)) & vec2u(63u);
      let strength = vec2f(bitcast<vec2i>(q) >> vec2u(16u)) / 32767.0;
      if (src.x == dst.x && is_thought(dst.x)) { hold[seat(dst.x)] = max(hold[seat(dst.x)], abs(strength.x)); } else { acc[seat(dst.x)] += 2.4 * strength.x * s[min(src.x, SIGNALS - 1u)]; }
      if (src.y == dst.y && is_thought(dst.y)) { hold[seat(dst.y)] = max(hold[seat(dst.y)], abs(strength.y)); } else { acc[seat(dst.y)] += 2.4 * strength.y * s[min(src.y, SIGNALS - 1u)]; }
    }
  }
  // Senses are only kept for gene switches and for those who watch. In long steps, each cell writes them down
  // in every eighth step, 64 neighbours in the list at once, because writing takes long.
  if (P.stride < 2.0 || (((id.x >> 6u) + P.tick) & 7u) == 0u) {
    for (var n = 0u; n < 16u; n++) { signals[base + n] = s[n]; }
    for (var n = 32u; n < 45u; n++) { signals[base + n] = s[n]; }
    for (var n = 48u; n < 56u; n++) { signals[base + n] = s[n]; }
    for (var n = 64u; n < 76u; n++) { signals[base + n] = s[n]; }
  }
  let settles = min(0.5 * P.stride, 1.0);
  for (var n = 16u; n < 32u; n++) { signals[base + n] = mix(s[n], tanh(acc[seat(n)]), fades(s[n], tanh(acc[seat(n)]), hold[seat(n)], settles, since)); }
  for (var n = 56u; n < 64u; n++) { signals[base + n] = mix(s[n], tanh(acc[seat(n)]), fades(s[n], tanh(acc[seat(n)]), hold[seat(n)], settles, since)); }
  cells[id.x].acts = pack_acts(base);
  // Flagella and cilia need a moment to change their beat.
  let ready = 1.0 - exp(-8.0 * since);
  cells[id.x].thrust = mix(c.thrust, clamp(signals[base + 28u], 0.0, 1.0), ready);
  cells[id.x].turn = mix(c.turn, clamp(signals[base + 29u], -1.0, 1.0), ready);
  cells[id.x].mouth = signals[base + 30u] + 0.3;
}

