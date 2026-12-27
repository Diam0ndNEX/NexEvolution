@group(0) @binding(0) var<uniform> C: Camera;
@group(0) @binding(1) var<storage, read> cells: array<Cell>;
// Three lists, one after the other: dots, middle and near. Each has room for every cell.
@group(0) @binding(2) var<storage, read_write> list: array<u32>;
@group(0) @binding(3) var<storage, read_write> args: array<atomic<u32>>;
@group(0) @binding(4) var<storage, read_write> parts: array<Part>;
@group(0) @binding(5) var<storage, read_write> tiles: array<vec4u>;

@group(0) @binding(6) var<storage, read_write> shown: array<Shown>;
@group(0) @binding(7) var<storage, read> species: array<Species>;
@group(0) @binding(8) var<storage, read_write> scraps: array<Scrap>;
@group(0) @binding(9) var<storage, read_write> bites: array<Bite>;

// A cell just died where the player can see it: it leaves pieces. Later ones take the place of the oldest.
fn fall_apart(s: Shown, color: vec3f, green: f32) {
  if (C.food == 0u || s.radius * C.zoom < 1.5) { return; }
  var d = s.pos - C.center;
  d.x -= C.world.x * round(d.x / C.world.x);
  if (any(abs(d) > C.screen * 0.5 / C.zoom + 6.0)) { return; }
  let n = atomicAdd(&args[13], 1u) % SCRAPS;
  scraps[n] = Scrap(s.pos, s.radius, s.angle, color, C.time, s.seed, green, vec2f(0.0));
}
fn green_of(i: u32) -> f32 { return species[TABLE + i].want[2].y + species[TABLE + i].skin_light; }
// The slot of the cell that swallowed this one, or -1. `swallow` in life.wgsl leaves it there.
fn eater_of(i: u32) -> i32 { return select(-1, i32(cells[i].touched) - 1, cells[i].health > 0.0 && cells[i].touched >= 1.0); }

@compute @workgroup_size(1)
fn reset() {
  for (var i = 0u; i < 3u; i++) {
    atomicStore(&args[i * 4u], 6u);
    atomicStore(&args[i * 4u + 1u], 0u);
    atomicStore(&args[i * 4u + 2u], 0u);
    atomicStore(&args[i * 4u + 3u], 0u);
  }
  atomicStore(&args[12], 0u);
  // Bubbles of oxygen: five for each cell that makes any.
  atomicStore(&args[16], 30u);
  atomicStore(&args[17], 0u);
  atomicStore(&args[18], 0u);
  atomicStore(&args[19], 0u);
  // Pieces of dead cells: as many places of the ring as have been used.
  atomicStore(&args[20], 54u);
  atomicStore(&args[21], min(atomicLoad(&args[13]), SCRAPS));
  atomicStore(&args[22], 0u);
  atomicStore(&args[23], 0u);
}
// Each cell is drawn with only as much detail as its size on the screen can show.
@compute @workgroup_size(64)
fn cull(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= C.capacity) { return; }
  let i = id.x;
  var s = shown[i];
  if (cells[i].alive == 0u) {
    // The dead shrink away instead of vanishing.
    if (s.radius <= 0.0) { return; }
    let eater = eater_of(i);
    if (s.seed != 0u) {
      if (eater >= 0) { bites[eater] = Bite(body_color(TABLE + i), green_of(i), cells[eater].seed, f32(max(cells[eater].gut_c, 1)), vec2f(0.0)); }
      else { fall_apart(s, body_color(TABLE + i), green_of(i)); }
      s.seed = 0u;
    }
    if (eater >= 0) {
      // Pulled into its eater.
      var go = shown[eater].pos - s.pos;
      go.x -= C.world.x * round(go.x / C.world.x);
      s.pos += go * C.ease;
    }
    s.radius = s.radius * (1.0 - 0.5 * C.ease) - 0.002;
    s.health = mix(s.health, 0.0, C.ease);
    if (s.radius < 0.06) { s.radius = 0.0; }
  } else if (s.seed != cells[i].seed) {
    // Another cell may have died here since the last picture. The mother of this one lives on in it.
    if (s.seed != 0u && s.radius > 0.0 && s.health < 0.3 && cells[i].parent != s.seed) { fall_apart(s, vec3f(0.5, 0.42, 0.3), 0.0); }
    // New here. Daughters start as large as the half that they were.
    s.seed = cells[i].seed;
    s.pos = cells[i].pos; s.angle = cells[i].angle; s.thrust = cells[i].thrust;
    s.speed = vec2f(0.0); s.spin = 0.0;
    s.health = cells[i].health; s.energy = energy_of(cells[i].atp, cells[i].rest) + 1.6 * cells[i].flash + 0.3 * cells[i].spark;
    s.beat = f32(s.seed & 1023u) * 0.0122;
    s.radius = cells[i].radius * select(1.0, 1.13, cells[i].age < 1.0);
    s.soft_a = wave(vec2u(cells[i].soft[0], cells[i].soft[1]));
    s.soft_b = wave(vec2u(cells[i].soft[2], cells[i].soft[3]));
  } else {
    // The sea is joined at its sides: take the short way.
    var go = mix(cells[i].prev, cells[i].pos, C.alpha) - s.pos;
    go.x -= C.world.x * round(go.x / C.world.x);
    // Pulled along by a spring that never swings over, so neither place nor speed ever jumps.
    let k = 1.0 - C.ease;            // e^(-time / glide)
    let x = -log(max(k, 1e-6));      // time in glides
    let pull = s.speed - go;
    s.speed = (s.speed - x * pull) * k;
    s.pos += go - (go - x * pull) * k;
    s.pos.x -= C.world.x * floor(s.pos.x / C.world.x);
    let turn = cells[i].angle - s.angle;
    let left = turn - 6.2831853 * round(turn / 6.2831853);
    let twist = s.spin - left;
    s.spin = (s.spin - x * twist) * k;
    s.angle += left - (left - x * twist) * k;
    s.radius = mix(s.radius, cells[i].radius, C.ease * 0.5);
    // Colours change as calmly as places do.
    s.health = mix(s.health, clamp(cells[i].health, 0.0, 1.0), C.ease);
    s.energy = mix(s.energy, energy_of(cells[i].atp, cells[i].rest) + 1.6 * cells[i].flash + 0.3 * cells[i].spark, C.ease);
    s.thrust = mix(s.thrust, cells[i].thrust * (1.0 - cells[i].rest), C.ease * 0.6);
    s.beat += C.passed * (3.0 + 16.0 * s.thrust);
    s.beat -= 12.5663706 * floor(s.beat / 12.5663706);
    s.soft_a = mix(s.soft_a, wave(vec2u(cells[i].soft[0], cells[i].soft[1])), C.ease);
    s.soft_b = mix(s.soft_b, wave(vec2u(cells[i].soft[2], cells[i].soft[3])), C.ease);
  }
  shown[i] = s;
  if (s.radius <= 0.0) { return; }
  let half = C.screen * 0.5 / C.zoom + s.radius * 5.0 + 1.0;
  var d = s.pos - C.center;
  d.x -= C.world.x * round(d.x / C.world.x);
  if (any(abs(d) > half)) { return; }
  let size = s.radius * C.zoom;
  if (C.food == 1u && size > MID_AT && cells[i].alive == 1u && cells[i].light > 0.03) {
    if (oxygen_of(i) > 0.004) { list[3u * C.capacity + atomicAdd(&args[17], 1u)] = i; }
  }
  var which = select(1u, 0u, size < MID_AT);
  if (size >= NEAR_AT) {
    let n = atomicAdd(&args[12], 1u);
    if (n < MAX_NEAR) {
      atomicMax(&args[9], n + 1u);
      list[2u * C.capacity + n] = id.x;
      return;
    }
    which = 1u;
  }
  list[which * C.capacity + atomicAdd(&args[which * 4u + 1u], 1u)] = id.x;
}

// ---- arranging the parts of near cells ----
const LOOSE = 56u;
var<private> bag: array<Part, 56>;
var<private> count: u32;
// In a sleeping cell the fluid turns stiff like glass, and nothing in it drifts any more.
var<private> awake_: f32 = 1.0;
fn put(p: Part) { if (count < LOOSE && p.fade > 0.01 && p.size > 0.004) { bag[count] = p; count++; } }

// Parts of one kind: as many as the cell has built, the newest still growing.
fn several(kind: u32, units: i32, unit: f32, most: u32, size: f32, lit: f32, seed: u32, first: u32) -> u32 {
  let n = min(f32(units) / unit, f32(most));
  for (var i = 0u; i < u32(ceil(n)); i++) {
    let h = pcg((seed & 0xffffu) * 131u + kind * 977u + i);
    let at = spot(seed, first + i) + 0.02 * awake_ * vec2f(sin(C.time * 0.31 + f32(h & 63u)), cos(C.time * 0.27 + f32(h >> 26u)));
    let grown = smoothstep(0.0, 1.0, n - f32(i));
    put(Part(at, size * (0.86 + 0.28 * rnd(h + 1u)) * (0.4 + 0.6 * grown), atan2(at.y, at.x) + 1.5708 + (rnd(h + 2u) - 0.5) * 1.6 + 0.12 * awake_ * sin(C.time * 0.4 + f32(h & 31u)), kind, grown, lit, h));
  }
  return first + u32(ceil(n));
}
fn reach_of(p: Part) -> f32 {
  switch p.kind {
    case K_CHLORO, K_CHROMA: { return p.size * 0.8; }
    case K_MITO: { return p.size * 0.72; }
    case K_GOLGI: { return p.size * 0.7; }
    default: { return p.size; }
  }
}

@compute @workgroup_size(8)
fn arrange(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= atomicLoad(&args[9])) { return; }
  let c = cells[list[2u * C.capacity + id.x]];
  var units = 1;
  for (var k = 0u; k < PARTS; k++) { units += c.org[k]; }
  let b = f32(units);
  let unit = unit_of(b);
  let one = 1.22 * sqrt(0.42 * unit / b);        // size of one body that holds one unit
  let t = pinch(c.divide);
  let mitosis = mitosis_of(c.divide);
  let energy = clamp(c.atp / (b * 1.2), 0.0, 1.0);
  let nuc = nucleus_of(c.org[NUCLEUS], b);
  let s = c.seed;
  count = 0u;
  // Without energy it sets, too.
  awake_ = (1.0 - c.rest) * smoothstep(0.0, 0.06, energy);

  // Large parts have fixed places around the nucleus.
  // It swells when proteins wait in it to be folded.
  let er = clamp(f32(c.org[ROUGH_ER]) / b * 12.0 * (1.0 + 0.7 * smoothstep(0.02, 0.07, f32(c.raw) / b)), 0.0, 1.35);
  let er_out = nuc + 0.06 + 0.17 * er;
  if (c.org[NUCLEUS] > 0) { put(Part(NUCLEUS_AT, er_out, 0.0, K_ROUGH, smoothstep(0.0, 0.2, er), nuc / er_out, s)); }
  let ser = clamp(f32(c.org[SMOOTH_ER]) / b * 16.0, 0.0, 1.0);
  put(Part(way(-0.85) * 0.6, 0.27 * sqrt(ser), 0.3, K_SMOOTH, smoothstep(0.0, 0.2, ser), energy, s));
  let stored = clamp(f32(c.lipid + c.starch) / b, 0.0, 1.0);
  // Salt outside draws the water out of a cell with a wall. Its skin peels off, everything moves inward, and the vacuole
  // shrinks first, since it holds the most water.
  let peeled = smoothstep(0.92, 0.65, c.volume / b) * f32(c.org[WALL] > 3) * (1.0 - c.rest);
  let store = sqrt(f32(c.org[STORAGE_VACUOLE]) / b) * (0.75 + 0.5 * stored) * (1.0 - 0.4 * peeled);
  put(Part(way(2.45) * min(er_out + store * 0.85, 0.84 - 0.12 * peeled - store), store, 0.0, K_STORE, f32(c.org[STORAGE_VACUOLE] > 0), stored, s));
  // Swallowed food shrinks as it is digested.
  let meal = sqrt(clamp(f32(c.gut_c) / (b * 2.6), 0.0, 0.06));
  let bite = bites[list[2u * C.capacity + id.x]];
  let has_prey = c.gut_c > 0 && bite.eater == s;
  if (c.org[FOOD_VACUOLES] > 0) { let bag_size = select(0.07 + meal * 0.58, bite_size(c.gut_c, b), has_prey); put(Part(way(0.95) * min(er_out + bag_size * 0.85, 0.84 - bag_size), bag_size, f32(s & 7u), K_FOOD, 1.0, select(clamp(meal * 5.0, 0.0, 1.0), clamp(f32(c.gut_c) / bite.full, 0.0, 1.0), has_prey), s)); }
  let gs = clamp(f32(c.org[GOLGI]) / b * 16.0, 0.0, 1.0);
  // For a division it falls to pieces, so that both daughters get their share, and is put together again afterwards.
  if (mitosis > 0.25 && gs > 0.0) {
    for (var k = 0; k < 4; k++) { put(Part(way(-1.95 + 1.6 * f32(k)) * 0.6, 0.09 * sqrt(gs), 1.3 * f32(k), K_GOLGI, smoothstep(0.25, 0.4, mitosis), 0.0, s + u32(k))); }
  }
  put(Part(way(-1.95) * min(er_out + 0.15, 0.62), 0.23 * sqrt(gs) * (1.0 - smoothstep(0.1, 0.4, mitosis)), -1.95 - 1.5708, K_GOLGI, smoothstep(0.0, 0.1, gs), clamp(f32(c.packed + c.folded) / b * 20.0, 0.0, 1.0), s));
  let whole = 1.0 - mitosis;
  if (c.org[NUCLEUS] > 0) { // Viruses cut the DNA of their host to pieces and use them, so the nucleus shrinks and goes dark.
    let robbed = clamp(c.virus, 0.0, 1.0);
    put(Part(NUCLEUS_AT, nuc * (1.0 - 0.35 * robbed), 0.0, K_NUCLEUS, whole, f32(c.dna) / 24.0 * (1.0 - robbed), (s & 0xffffffu) | (u32(127.0 * clamp(f32(c.mrna) / (0.06 * b), 0.0, 1.0)) << 24u) | select(0u, 0x80000000u, c.org[NUCLEOLUS] > 0))); }
  else {
    // A starving bacterium packs its DNA into a small, tight crystal.
    let tight = smoothstep(0.25, 0.08, energy) * (1.0 - c.rest);
    put(Part(vec2f(0.0), mix(0.44, 0.25, tight), f32(s & 7u), K_LOOSE_DNA, whole, tight, s));
  }
  if (c.org[EYESPOT] > 0) { put(Part(way(0.18) * 0.79, 0.075, 0.18, K_EYE, 1.0, c.light, s)); }
  let big = count;

  // Everything else floats in what room is left.
  let g = species[TABLE + list[2u * C.capacity + id.x]];
  var n = several(select(K_CHLORO, K_CHROMA, g.guest.y > 0.5), c.org[CHLOROPLASTS], unit, 12u, one, (0.35 + 0.65 * c.light) * (1.0 - 0.6 * c.idle), s, 0u);
  // In glaring light chloroplasts hide along the walls. In dim light they spread out.
  if (pyrenoid(f32(c.org[CHLOROPLASTS]) / b, c.org[NUCLEUS]) > 0.4) { for (var i = big; i < count; i++) { bag[i].seed |= 0x80000000u; } }
  let glare = smoothstep(1.2, 2.0, c.light) * clamp(30.0 * f32(c.org[ACTIN]) / b, 0.0, 1.0);
  for (var i = big; i < count; i++) { bag[i].at *= mix(1.0, 0.86 / max(length(bag[i].at), 0.2), glare); }
  if (g.guest.z > 0.5) { n = several(K_MITOSOME, c.org[MITOCHONDRIA], unit * 0.25, 6u, one * 0.3, 0.3, s, n); }
  else {
    let hydro = i32(f32(c.org[MITOCHONDRIA]) * g.guest.x);
    // Mitochondria are a living net: poison, heat and age break it into many small pieces, and hunger joins them to long ones.
    let ill = clamp(12.0 * c.peroxide / b + 2.0 * abs(c.stress) + c.venom + max(c.virus, 0.0), 0.0, 1.0);
    let piece = mix(select(1.0, 1.5, energy < 0.25), 0.5, ill);
    let from_n = count;
    n = several(K_MITO, c.org[MITOCHONDRIA] - hydro, unit * piece, 14u, one * sqrt(piece), clamp(energy + 0.7 * c.spark, 0.15, 1.5), s, n);
    // In a fast swimmer they gather where the tail needs them.
    let tail = select(-1.0, 1.0, g.rear > 0.5) * 0.45 * clamp(c.thrust, 0.0, 1.0) * f32(c.org[FLAGELLA] > 0) * (1.0 - t);
    // In old cells that don't clear them away, the worn-out ones flicker.
    let worn = smoothstep(0.5, 1.1, c.age / max(g.life, 60.0)) * (1.0 - clamp((8.0 * f32(c.org[LYSOSOMES]) + 25.0 * f32(c.org[PROTEASOMES])) / b, 0.0, 0.8));
    for (var i = from_n; i < count; i++) {
      bag[i].at.x += tail;
      let h = bag[i].seed;
      if (rnd(h + 41u) < worn) { bag[i].lit *= 0.25 + 0.75 * step(0.45, rnd(h + u32(C.time * 5.0))); }
    }
    n = several(K_HYDRO, hydro, unit, 8u, one * 0.72, clamp(energy, 0.15, 1.0), s, n);
  }
  // In bacteria the enzymes for the nitrogen of the air float freely. Only a guest has a body of its own.
  if (c.org[NUCLEUS] > 0 && g.nitro > 0.02) { n = several(K_NITRO, i32(ceil(unit * select(2.0, 6.0, is_nurse(s, g.nitro, g.sea.w, c.kin)) * g.nitro)), unit, 6u, one * 0.95, 0.7, s, n); }
  n = several(K_PEROX, c.org[PEROXISOMES], unit * 0.6, 4u, one * 0.42, clamp(c.peroxide / b * 20.0, 0.2, 1.0), s, n);
  let from_l = count;
  n = several(K_LYSO, c.org[LYSOSOMES], unit * 0.9, 8u, one * 0.5, clamp(meal * 5.0, 0.25, 1.0), s, n);
  // Lysosomes crowd around a meal to pour their enzymes into it. In a starving cell they gather near the nucleus.
  for (var i = from_l; i < count; i++) {
    for (var j = 0u; j < big; j++) {
      if (bag[j].kind == K_FOOD) { bag[i].at = mix(bag[i].at, bag[j].at + normalize(bag[i].at - bag[j].at + 1e-4) * (bag[j].size + bag[i].size), 0.85 * smoothstep(0.02, 0.1, meal)); }
    }
    if (c.org[NUCLEUS] > 0) { bag[i].at = mix(bag[i].at, NUCLEUS_AT + normalize(bag[i].at - NUCLEUS_AT + 1e-4) * (er_out + bag[i].size), 0.8 * smoothstep(0.2, 0.05, energy) * (1.0 - smoothstep(0.02, 0.1, meal))); }
  }
  if (c.org[CONTRACTILE] > 0) {
    // It fills slowly, then squeezes its water out. The fresher the water outside, the more seeps in and the faster it beats.
    // In salty water it stands still.
    // Both beats run all the time and are mixed, so that nothing jumps when the water changes.
    let swollen = c.volume / b;
    let turn = fract(vec2f(0.3, 0.6) * C.time + rnd(s + 9u));
    let fills = select(smoothstep(vec2f(0.0), vec2f(0.82), turn), 1.0 - smoothstep(vec2f(0.82), vec2f(1.0), turn), turn > vec2f(0.82));
    let fill = mix(fills.x, fills.y, smoothstep(1.05, 1.2, swollen)) * smoothstep(0.85, 0.98, swollen) * (1.0 - c.rest);
    put(Part(way(3.25) * 0.72, 0.07 + clamp(sqrt(f32(c.org[CONTRACTILE]) / b) * 0.6, 0.0, 0.13), 0.0, K_PUMP, 1.0, fill, s));
  }
  n = several(K_STARCH, c.starch, b / 8.0, 5u, one * 0.36, 1.0, s, n);
  let from_f = count;
  let oily = smoothstep(0.5, 1.1, f32(c.lipid) / b);
  n = several(K_FAT, c.lipid, b / 8.0, 7u, one * (0.32 + 0.16 * oily), 1.0 - oily * f32(c.org[CHLOROPLASTS] > 0) * smoothstep(0.6, 1.4, c.light), s, n);
  // In hunger, fat drops go to the mitochondria that burn them, and stick to them.
  let burns_ = smoothstep(0.35, 0.15, energy);
  if (burns_ > 0.0) {
    for (var i = from_f; i < count; i++) {
      var best = 9.0; var to = bag[i].at;
      for (var j = big; j < from_f; j++) {
        let d = length(bag[j].at - bag[i].at);
        if (bag[j].kind == K_MITO && d < best) { best = d; to = bag[j].at + normalize(bag[i].at - bag[j].at + 1e-4) * (reach_of(bag[j]) + bag[i].size); }
      }
      bag[i].at = mix(bag[i].at, to, burns_);
    }
  }
  // New viruses, more and more of them until the cell bursts.
  if (c.virus > 0.0) { n = several(K_VIRUS, i32(c.virus * 160.0), 10.0, 16u, 0.05, 1.0, s, n); }

  // Push overlapping parts apart, and keep them inside.
  for (var round = 0; round < 12; round++) {
    for (var i = big; i < count; i++) {
      if (bag[i].kind == K_PUMP) { continue; }
      let mine = reach_of(bag[i]);
      var at = bag[i].at;
      for (var j = 0u; j < count; j++) {
        if (j == i || bag[j].kind == K_ROUGH) { continue; }
        let d = at - bag[j].at;
        let gap = length(d) - (mine + reach_of(bag[j])) - 0.012;
        if (gap < 0.0) { at -= (d + vec2f(1e-4, 0.0)) / (length(d) + 1e-4) * gap * select(0.5, 0.9, j < big); }
      }
      let far = length(at);
      bag[i].at = at * min(1.0, max(0.85 - 0.12 * peeled - mine, 0.1) / max(far, 1e-4));
    }
  }

  if (c.org[CENTROSOME] > 0) { put(Part(NUCLEUS_AT + way(0.35) * (nuc + 0.075), 0.05, 0.6, K_CENTRO, 1.0 - smoothstep(0.0, 0.5, mitosis), energy, s)); }
  // Vesicles carry finished proteins from the Golgi to the places where parts are missing.
  let trips = i32(clamp(f32(c.packed + c.folded) / b * 90.0, 0.0, 8.0) * clamp(energy * 4.0, 0.0, 1.0)) * i32(c.org[GOLGI] > 0);
  let from_at = way(-1.95) * min(er_out + 0.2, 0.68);
  for (var i = 0; i < trips; i++) {
    let when = C.time * 0.16 + f32(i) / 8.0 + rnd(s + u32(i));
    let h = pcg(s + u32(i) * 77u + u32(floor(when)));
    let go = fract(when);
    let to = way(6.2831853 * rnd(h)) * 0.88;
    let bend = vec2f(-to.y, to.x) * sin(go * 3.14159) * 0.4 * (rnd(h + 3u) - 0.5);
    var at = mix(from_at, to, go * go * (3.0 - 2.0 * go)) + bend;
    // They pass around the large bubbles.
    for (var j = 0u; j < big; j++) {
      if (bag[j].kind != K_STORE && bag[j].kind != K_FOOD && bag[j].kind != K_NUCLEUS) { continue; }
      let d = at - bag[j].at;
      at = bag[j].at + d / max(length(d), 1e-4) * max(length(d), bag[j].size + 0.035);
    }
    put(Part(at, 0.026 + 0.008 * rnd(h + 4u), 0.0, K_VESICLE, smoothstep(0.0, 0.08, go) * (1.0 - smoothstep(0.94, 1.0, go)), 1.0, h));
  }

  // While dividing, parts are shared out between both halves, and the large ones are doubled.
  let base = id.x * PER_CELL;
  var out = 0u;
  let shrink = mix(1.0, 0.8, t);
  let middle = vec2f(0.95 * t, 0.0);
  var masks: array<vec4u, 144>;
  let room = room_of(t);
  for (var i = 0u; i < count + 7u; i++) {
    // Chromosomes and their spindle come from here, not from the bag.
    if (i >= count && mitosis <= 0.01) { break; }
    for (var half = 0u; half < 2u; half++) {
      let side = select(1.0, -1.0, half == 1u);
      var p: Part;
      if (i < count) {
        p = bag[i];
        if (i < big) { if (half == 1u && t <= 0.0) { continue; } }
        else if ((i & 1u) != half) { continue; }
        p.at = p.at * shrink + middle * side;
        p.size *= shrink;
        if (half == 1u) { p.fade *= select(1.0, smoothstep(0.0, 0.25, t), i < big); }
      } else if (i == count) {
        if (half == 1u) { continue; }
        p = Part(vec2f(0.0), 1.0 + 0.8 * t, 0.0, K_SPINDLE, smoothstep(0.1, 0.34, c.divide) * mitosis, c.divide, s);
      } else {
        let k = i - count - 1u;
        let h = pcg(s + k * 13u);
        let lined = smoothstep(0.12, 0.34, c.divide);
        let apart = smoothstep(0.42, 0.7, c.divide);
        let start = (vec2f(rnd(h), rnd(h + 1u)) - 0.5) * 0.44;
        let plate = apart * (0.36 + t * 0.55);
        p = Part(mix(start, vec2f(side * (plate + 0.022), (f32(k) - 2.5) * 0.125 * (1.0 - 0.35 * apart)), lined),
          0.066, mix(6.28 * rnd(h + 2u), 1.5708 + 0.12 * (rnd(h + 3u) - 0.5), lined), K_CHROMO, mitosis, apart * side, h);
      }
      if (out >= PER_CELL) { break; }
      parts[base + out] = p;
      // Note the part in every tile that its glow can reach.
      let wide = p.size * select(1.5, 1.02, p.kind == K_ROUGH || p.kind == K_SPINDLE || p.kind == K_SMOOTH) + 0.02;
      let lo = vec2i(floor((p.at - wide + room) / (2.0 * room) * f32(TILES)));
      let hi = vec2i(floor((p.at + wide + room) / (2.0 * room) * f32(TILES)));
      for (var y = max(lo.y, 0); y <= min(hi.y, i32(TILES) - 1); y++) {
        for (var x = max(lo.x, 0); x <= min(hi.x, i32(TILES) - 1); x++) {
          masks[u32(y) * TILES + u32(x)][out / 32u] |= 1u << (out % 32u);
        }
      }
      out++;
    }
  }
  for (var i = 0u; i < TILES * TILES; i++) { tiles[id.x * TILES * TILES + i] = masks[i]; }
  // The menus point at the parts of one cell. It gets a copy behind all others, turned the way it lies.
  if (list[2u * C.capacity + id.x] == C.focus) {
    for (var i = 0u; i < PER_CELL; i++) {
      var p = parts[base + i];
      if (i >= out) { p.size = 0.0; }
      p.at = rot(c.angle) * p.at;
      parts[MAX_NEAR * PER_CELL + i] = p;
    }
  }
}
