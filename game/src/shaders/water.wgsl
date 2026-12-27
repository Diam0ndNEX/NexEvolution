// How the water moves, and what happens in it by itself. Here every patch is only written once, to the side that nobody
// reads meanwhile, so nothing needs to be atomic but the air. That lets the card remember what it has just read, and
// fetch two substances at once.
@group(0) @binding(8) var<storage, read_write> water: array<vec2i>;
@group(0) @binding(15) var<storage, read_write> sky: array<atomic<i32>>;
fn wet(i: u32) -> i32 { return water[i >> 1u][i & 1u]; }
fn in_air(what: u32) -> f32 { return f32(max(atomicLoad(&sky[what]), 0)); }
fn puff(what: u32, n: i32) { if (n > 0) { atomicAdd(&sky[what], n); } }
// Takes up to n atoms out of the air, like `take` in life.wgsl does from the water.
fn breathe(what: u32, n: i32) -> i32 {
  if (n <= 0) { return 0; }
  let had = atomicSub(&sky[what], n);
  let got = clamp(had, 0, n);
  if (got < n) { atomicAdd(&sky[what], n - got); }
  return got;
}
// What gases that come from elsewhere are made of: the carbon dioxide of the water around, since the air holds very little.
// Their oxygen stays in that water, or burning them later would drain the sea and fill the air.
fn spare(have: i32, want: i32) -> i32 { return clamp(have - 60, 0, max(want, 0)); }
const PAIRS = CHANNELS / 2u;

// ---- 3. the water ----
fn hill(x: u32, y: u32) -> f32 {
  if (y >= P.water_h) { return 0.0; }
  let k = swirls();
  let t = P.time * 0.02;
  let p = vec2f(f32(x), f32(y)) * 2.0;
  let calm = f32(ground[patches() + y * P.water_w + x % P.water_w] & 0xffffu) / 65535.0;
  // Warm water floats on the cold deep, and hardly any stream crosses the border. Only storms break through.
  let to_deep = (f32(y) - f32(P.deep.x)) / 14.0;
  let border = 1.0 - (0.95 - 0.8 * P.storm) * exp(-to_deep * to_deep);
  let far = tides();
  let off = from_slide(p);
  let rush = P.slide.z * P.slide.w * off.x * exp(-dot(off, off));
  // The river pushes fresh water out along the surface.
  let out = vec2f(p.x - P.river.x - P.world.x * round((p.x - P.river.x) / P.world.x), p.y - P.river.y) / P.river.w;
  let push = -P.river.z * P.river.w * out.y * exp(-dot(out, out));
  var turning = 0.0;
  for (var i = 0u; i < ZONES; i++) { if (P.zones[i].w != 0.0) { let z = zone_off(p, i); turning += P.zones[i].w * P.zones[i].z * exp(-dot(z, z)); } }
  return -calm * border * (turning + rush + push + stirred(p.y) * (sin(p.x * k.x + t) * sin(p.y * k.y) / k.y + sin(p.x * k.z - t) * sin(p.y * k.w) / k.w)
    + 1.4 * P.tide * sin(p.x * far.x) * sin(p.y * far.y) / max(far.x, far.y)
    - 1.2 * p.y * exp(-p.y / wind_deep(P.world, sea_side())) * wind_over(p.x, P.world, P.wind, P.wind_at));
}
// How the water leaves a patch, in one number: 6 bits each for how fast it streams out to the left, right, up
// and down, up to one patch a second, and 4 bits each for how much it mixes up and down.
// Warm water floats on cold and hardly mixes with it. Cold water on warm sinks, and brings food up.
fn ways_at(x: u32, y: u32, warmer: vec2i) -> u32 {
  let a = hill(x, y); let b = hill(x + 1u, y); let c = hill(x, y + 1u); let d = hill(x + 1u, y + 1u);
  let out = vec4u(clamp(vec4f(a - c, d - b, b - a, c - d) * 0.25 * 63.0, vec4f(0.0), vec4f(63.0)));
  let mix_ = vec2u(clamp(12 + warmer / 4, vec2i(0), vec2i(15)));
  return out.x | (out.y << 6u) | (out.z << 12u) | (out.w << 18u) | (mix_.x << 24u) | (mix_.y << 28u);
}
// Every patch sends a share of what it holds to each side, in whole atoms. The shares for left, right and up are laid end
// to end, in 1/65536, and the one for down ends where all ends. This says where the first three end and the last begins.
// All of it is worked out in whole numbers, because the sender and the receiver must get the very same result. Together they
// must never be more than all, or a patch would send what it doesn't have. So strong streams get weaker where storms and
// tides meet. `mixes` says how much goes up and down without a stream. The other side must use the same number, or stripes
// would grow out of nothing.
// Heavy things go down more than up: `light` of 65536 parts still go up.
fn ends(ways: u32, mixes: vec2u, light: u32) -> vec4u {
  let each = u32(P.leak * 65536.0);
  let drift = u32(P.drift * 65536.0);
  let up_down = each * mixes / 50u + each * 13u / 25u;
  let wish = min((vec4u(ways, ways >> 6u, ways >> 12u, ways >> 18u) & vec4u(63u)) * drift / 63u, vec4u(4900u));
  let room = 65500u - 2u * each - 2u * (each * 28u / 25u + 1u);
  let all = wish.x + wish.y + wish.z + wish.w;
  let stream = select(wish, wish * room / max(all, 1u), all > room);
  let heavy = 65536u - min(light, 65536u);
  let l = each + stream.x;
  let r = l + each + stream.y;
  // Above 65536 it rises: as much more goes up as less goes down.
  let rises = min((each * (max(light, 65536u) - 65536u)) >> 16u, up_down.y + stream.w);
  let up = (((up_down.x + stream.z) * min(light, 65536u)) >> 16u) + rises;
  let down = up_down.y + stream.w + (((each + stream.z) * heavy) >> 16u) - rises;
  return vec4u(l, r, r + up, 65536u - down);
}
// How much a patch mixes with the one above (x) and below (y), from 0 to 30.
fn mix_of(ways: u32) -> vec2u { return 2u * (vec2u(ways >> 24u, ways >> 28u) & vec2u(15u)); }
// One throw of the dice for each patch, moved on by the golden ratio for each substance.
fn throw_of(patch_id: u32) -> u32 { return pcg(patch_id * 18u + P.tick * 7919u) >> 8u; }
fn luck_of(thrown: u32, what: u32) -> u32 { return (thrown + what * 40503u) & 0xffffu; }
// Salts and solid flakes only move in every second step, half of them in each. That spares many looks at the water around.
const SLOW = (1u << PHOSPHATE) | (1u << DEBRIS_N) | (1u << SALT) | (1u << POTASSIUM) | (1u << IRON) | (1u << BROTH) | (1u << FIBER) | (1u << NITRATE) | (1u << METHANE) | (1u << RUST) | (1u << CHALK) | (1u << SILICA) | (3u << HYDROGEN);
// What goes from one patch to a side whose share lies between these two ends. The sides round up at different
// times, so a patch never sends more than it has, and matter only moves.
fn share(have: i32, luck: u32, from_: u32, to: u32) -> i32 {
  let n = u32(clamp(have, 0, 60000));
  return i32(((luck + n * to) >> 16u) - ((luck + n * from_) >> 16u));
}
// The ends of the shares that matter to a patch: its own, and those of its neighbours toward it.
struct Trade { own: vec4u, left: vec2u, right: vec2u, above: vec2u, below: vec2u }
fn trade(own: u32, left: u32, right: u32, above: u32, below: u32, mixes: vec2u, light: u32) -> Trade {
  return Trade(ends(own, mixes, light), ends(left, mixes, light).xy, vec2u(0u, ends(right, mixes, light).x), vec2u(ends(above, mixes.yx, light).w, 65536u), ends(below, mixes.yx, light).yz);
}
// Rock stops everything, unless it is full of pores. Brine is heavy, so its salt stays in its pool, and no oxygen gets in.
fn joined(a: u32, b: u32, what: u32) -> bool {
  if (closed(a) || closed(b)) { return false; }
  return what != SALT || (area_of(a) == AREA_BRINE) == (area_of(b) == AREA_BRINE);
}
// The dark water far below moves slowly, so its streams take their turn in two of eight steps. Nothing crosses the border
// to it in between. What happens inside each patch goes four times as fast in those two, so it is right on average.
fn asleep(y: u32) -> bool { return y >= P.deep.x && ((P.tick >> 1u) & 3u) != 0u; }
fn risen(iron: i32, y: u32) -> u32 { return select(65536u, 98304u, iron > 1 && y > P.water_h / 16u); }
@compute @workgroup_size(256)
fn flow(@builtin(global_invocation_id) id: vec3u) {
  let n = patches();
  if (id.x >= n) { return; }
  let w = P.water_w;
  let x = id.x % w;
  let y = id.x / w;
  let g = ground[id.x];
  // The same places in pairs of numbers, on the side to read from and on the other one.
  let here = start_of(id.x) / 2u;
  let to = ((1u - side_at(y)) * n + id.x) * PAIRS;
  // Water that sleeps stays on its side.
  if (asleep(y)) { return; }
  let rock = closed(g);
  let stride = P.stride * select(1.0, 4.0, y >= P.deep.x);
  let hop = P.hop;
  let left = y * w + (x + w - hop) % w;
  let right = y * w + (x + hop) % w;
  let up = y >= hop;
  let down = y + hop < P.water_h && !asleep(y + hop);
  let above = select(id.x, id.x - hop * w, up);
  let below = select(id.x, id.x + hop * w, down);
  // Halfway points of a longer jump. For a jump of one they are the patch itself.
  let ml = ground[y * w + (x + w - hop / 2u) % w];
  let mr = ground[y * w + (x + hop / 2u) % w];
  let ma = ground[select(id.x, id.x - hop / 2u * w, up)];
  let mb = ground[select(id.x, id.x + hop / 2u * w, down)];
  let gl = ground[left]; let gr = ground[right]; let ga = ground[above]; let gb = ground[below];
  // Nothing gets into hard rock. What was left at its edge, or lay there before it grew, seeps out again. Without that,
  // rock would swallow a little more of the sea in every hour.
  let hard = vec4<bool>(closed(gl), closed(gr), closed(ga), closed(gb));
  if (rock && all(hard)) {
    for (var q = 0u; q < PAIRS; q++) { water[to + q] = water[here + q]; }
    return;
  }
  let near_by = vec4<bool>(true, true, up, down);
  let seeps_out = vec4<bool>(rock) & !hard & near_by;
  let seeps_in = vec4<bool>(!rock) & hard & near_by;
  let open_all = vec4<bool>(joined(g, ml, CO2) && joined(ml, gl, CO2), joined(g, mr, CO2) && joined(mr, gr, CO2), up && joined(g, ma, CO2) && joined(ma, ga, CO2), down && joined(g, mb, CO2) && joined(mb, gb, CO2));
  let open_salt = vec4<bool>(joined(g, ml, SALT) && joined(ml, gl, SALT), joined(g, mr, SALT) && joined(mr, gr, SALT), up && joined(g, ma, SALT) && joined(ma, ga, SALT), down && joined(g, mb, SALT) && joined(mb, gb, SALT));
  let sides = vec4u(start_of(left), start_of(right), start_of(above), start_of(below)) / 2u;
  // The last pair holds the viruses and the ways of the water.
  let last_ = PAIRS - 1u;
  let mine = water[here + last_];
  let near_ = array<vec2i, 4>(water[sides.x + last_], water[sides.y + last_], water[sides.z + last_], water[sides.w + last_]);
  let own_way = u32(mine.y);
  let their = vec4u(u32(near_[0].y), u32(near_[1].y), u32(near_[2].y), u32(near_[3].y));
  // Both sides of a border must use the same number, so they take the middle of what each of them says.
  // In a jump over a patch, that patch alone says how much mixes.
  var mixes = (mix_of(own_way) + vec2u(mix_of(their.z).y, mix_of(their.w).x)) / 2u;
  if (hop == 2u) {
    let over = mix_of(u32(wet(start_of(select(id.x, id.x - w, up)) + WAYS)));
    let under = mix_of(u32(wet(start_of(select(id.x, id.x + w, down)) + WAYS)));
    mixes = vec2u(over.x + over.y, under.x + under.y) / 2u;
  }
  let plain = trade(own_way, their.x, their.y, their.z, their.w, mixes, 65536u);
  let scraps = trade(own_way, their.x, their.y, their.z, their.w, mixes, u32((1.0 - P.sink) * 65536.0));
  // Salty water is a little heavier. After rain it is fresher at the top.
  let brine = trade(own_way, their.x, their.y, their.z, their.w, mixes, 65536u - u32((0.12 + 0.3 * P.storm) * 65536.0) / P.water_h);
  var v: array<i32, CHANNELS>;
  let thrown = throw_of(id.x);
  let theirs = vec4u(throw_of(left), throw_of(right), throw_of(above), throw_of(below));
  for (var q = 0u; q < last_; q++) {
    let have = max(water[here + q], vec2i(0));
    let k = 2u * q;
    v[k] = have.x; v[k + 1u] = have.y;
    // Two slow substances that share a pair rest together, so that nobody has to look at the water around for them.
    let slow = vec2<bool>(((SLOW >> k) & 1u) == 1u, ((SLOW >> k) & 2u) == 2u);
    let rests = ((P.tick ^ q) & 1u) == 0u;
    if (rests && all(slow)) { continue; }
    let l = water[sides.x + q]; let r = water[sides.y + q]; let o = water[sides.z + q]; let u = water[sides.w + q];
    for (var i = 0u; i < 2u; i++) {
      if (rests && slow[i]) { continue; }
      let what = k + i;
      let had = have[i];
      var a = had;
      let luck = luck_of(thrown, what);
      let open = select(open_all, open_salt, what == SALT || what == OXYGEN);
      let gets = open | seeps_in; let gives = open | seeps_out;
      var t = plain;
      if (what == DEBRIS_C || what == FIBER || what == RUST || what == CHALK) { t = scraps; } else if (what == SALT) { t = brine; }
      else if (what == IRON) {
        // Plumes from the vents carry fine grains of iron up through the whole sea, wherever the water holds more than a
        // little of it. Otherwise it would all lie on the seabed one day, and the plants could make no more chlorophyll.
        // In worlds from one early cell it still got stuck half way up, and only the smallest cells could live from what was left above.
        t.own = ends(own_way, mixes, risen(had, y));
        t.above.x = ends(their.z, mixes.yx, risen(o[i], max(y, hop) - hop)).w;
        t.below = ends(their.w, mixes.yx, risen(u[i], y + hop)).yz;
      }
      if (gets.x) { a += share(l[i], luck_of(theirs.x, what), t.left.x, t.left.y); }
      if (gives.x) { a -= share(had, luck, 0u, t.own.x); }
      if (gets.y) { a += share(r[i], luck_of(theirs.y, what), t.right.x, t.right.y); }
      if (gives.y) { a -= share(had, luck, t.own.x, t.own.y); }
      if (gets.z) { a += share(o[i], luck_of(theirs.z, what), t.above.x, t.above.y); }
      if (gives.z) { a -= share(had, luck, t.own.y, t.own.z); }
      if (gets.w) { a += share(u[i], luck_of(theirs.w, what), t.below.x, t.below.y); }
      if (gives.w) { a -= share(had, luck, t.own.w, 65536u); }
      v[what] = a;
    }
  }
  // Two numbers share this one, so each half is shared out by itself.
  let brood = array<u32, 5>(bitcast<u32>(mine.x), bitcast<u32>(near_[0].x), bitcast<u32>(near_[1].x), bitcast<u32>(near_[2].x), bitcast<u32>(near_[3].x));
  var both = vec2i(0);
  if ((brood[0] | brood[1] | brood[2] | brood[3] | brood[4]) != 0u) {
    for (var h = 0u; h < 2u; h++) {
      let had = i32((brood[0] >> (16u * h)) & 0xffffu);
      let luck = luck_of(thrown, VIRUS);
      var a = had;
      if (open_all.x) { a += share(i32((brood[1] >> (16u * h)) & 0xffffu), luck_of(theirs.x, VIRUS), plain.left.x, plain.left.y) - share(had, luck, 0u, plain.own.x); }
      if (open_all.y) { a += share(i32((brood[2] >> (16u * h)) & 0xffffu), luck_of(theirs.y, VIRUS), plain.right.x, plain.right.y) - share(had, luck, plain.own.x, plain.own.y); }
      if (open_all.z) { a += share(i32((brood[3] >> (16u * h)) & 0xffffu), luck_of(theirs.z, VIRUS), plain.above.x, plain.above.y) - share(had, luck, plain.own.y, plain.own.z); }
      if (open_all.w) { a += share(i32((brood[4] >> (16u * h)) & 0xffffu), luck_of(theirs.w, VIRUS), plain.below.x, plain.below.y) - share(had, luck, plain.own.w, 65536u); }
      both[h] = a;
    }
  }
  v[WAYS] = i32(own_way);
  if (rock) {
    v[VIRUS] = 0; v[ALARM] = 0; v[ODOR] = 0;
    for (var k = SCENT_PLANT; k <= SCENT_HUNTER; k++) { v[k] = 0; }
    for (var q = 0u; q < PAIRS; q++) { water[to + q] = vec2i(v[2u * q], v[2u * q + 1u]); }
    return;
  }
  if (hop == 1u && (P.tick & 7u) == 0u) {
    let warm = vec3i(water[here + HEAT / 2u].x, water[sides.z + HEAT / 2u].x, water[sides.w + HEAT / 2u].x);
    v[WAYS] = i32(ways_at(x, y, vec2i(warm.x - warm.y, warm.z - warm.x) * vec2i(i32(open_all.z), i32(open_all.w))));
  }
  // Decay: dead matter dissolves, and part of it burns with oxygen.
  dice = pcg(id.x * 31u + P.tick * 104729u);
  // Tough fibers fall apart slowly, and what fermenting left burns wherever there is oxygen.
  let frayed = min(whole(f32(v[FIBER]) * 0.0006 * stride), v[FIBER]);
  v[FIBER] -= frayed; v[4] += frayed;
  let stale = min(min(whole(f32(v[BROTH]) * 0.004 * stride), v[BROTH]), v[1]);
  v[BROTH] -= stale; v[1] -= stale; v[0] += stale;
  // On rock full of minerals it goes faster.
  let help = select(1.0, 4.0, mineral(gl) || mineral(gr) || mineral(ga) || mineral(gb));
  let soft = min(whole(f32(v[4]) * 0.0025 * help * stride), v[4]);
  v[4] -= soft; v[3] += soft;
  let freed = min(whole(f32(v[5]) * 0.004 * help * stride), v[5]);
  v[5] -= freed; v[2] += freed;
  // Rot uses up oxygen, faster in warm water. In the cold it takes so long that much reaches the bottom.
  let warmly = exp2(1.4 * (f32(v[HEAT]) / 1000.0 - 1.0));
  let burn = min(min(whole(f32(v[4]) * 0.0021 * warmly * stride), v[4]), v[1]);
  v[4] -= burn; v[1] -= burn; v[0] += burn;
  let burn2 = min(min(whole(f32(v[3]) * 0.0008 * stride), v[3]), v[1]);
  v[3] -= burn2; v[1] -= burn2; v[0] += burn2;
  // Viruses fall apart, faster in harsh light and in the warmth. In cold deep water they last long. Those that are left keep their mean strain.
  if (both.x > 0) {
    let spoilt = min(whole(f32(both.x) * (0.001 * exp2(1.4 * (f32(v[HEAT]) / 1000.0 - 1.0)) + 0.004 * ultraviolet(depth_of(2.0 * f32(y)), P.day) * shade_of(g)) * stride), both.x);
    let last = min(both.x - spoilt, 30000);
    v[VIRUS] = last | (clamp(i32(f32(both.y) * f32(last) / f32(both.x) + roll()), 0, last) << 16u);
  } else { v[VIRUS] = 0; }
  // Hydrogen comes from hot rock that splits water, most of it at white vents, and from rot without oxygen. Microbes too small to
  // show burn it, and at the surface it leaves for good: Earth is too light to hold it.
  let airless = 1.0 - min(f32(v[OXYGEN]) / 60.0, 1.0);
  v[HYDROGEN] += whole((select(0.35, 1.4, white(g)) * vent_of(g) + 0.1 * airless * min(f32(v[DEBRIS_C]) / 60.0, 1.0)) * clamp(1.5 - f32(v[HYDROGEN]) / 200.0, 0.0, 1.0) * stride);
  v[HYDROGEN] -= min(whole(f32(v[HYDROGEN]) * (0.0008 + 0.006 * (1.0 - airless) + 0.06 * f32(y == 0u)) * stride), v[HYDROGEN]);
  // Scents fade. They are signals, not matter.
  v[ALARM] -= min(whole(f32(v[ALARM]) * 0.08 * stride), v[ALARM]);
  v[ODOR] -= min(whole(f32(v[ODOR]) * 0.05 * stride), v[ODOR]);
  for (var k = SCENT_PLANT; k <= SCENT_HUNTER; k++) { v[k] -= min(whole(f32(v[k]) * 0.05 * stride), v[k]); }
  {
    // Heat comes from the sun and the ground, and leaves again.
    let sunny = 1.0 + 0.16 * (P.day - 1.0) * exp(-9.0 * depth_of(2.0 * f32(y)));
    v[HEAT] += i32(floor((1000.0 * climate_at(g, vec2f(f32(x), f32(y)) * 2.0) * sunny - f32(v[HEAT])) * 0.0015 * stride + roll()));
    // An icicle of brine is far colder than ice, and ore that works heats the water around it.
    let more = stuff(g);
    if (more == ICICLE) { v[HEAT] -= whole(max(f32(v[HEAT]) - 200.0, 0.0) * 0.03 * min(stride, 8.0)); }
    if (more == RAYS) { v[HEAT] += whole(0.7 * P.reactor * stride); }
    // A meteor glows so hot that it turns the air into simple food, and its blast dissolves the rust below.
    if (P.fall.y > 0.0) {
      let off = (f32(x) * 2.0 - P.fall.x - P.world.x * round((f32(x) * 2.0 - P.fall.x) / P.world.x)) / P.fall.z;
      let near = P.fall.y * exp(-off * off);
      if (y < 4u && near > 0.02) {
        let made = spare(v[CO2], whole(4.0 * near * stride)); v[CO2] -= made; v[SUGAR] += made; v[OXYGEN] += made;
        v[NITROGEN] += breathe(NITROGEN, whole(1.2 * near * stride));
      }
      let bare = min(whole(f32(v[RUST]) * 0.02 * near * stride), v[RUST]); v[RUST] -= bare; v[IRON] += bare;
    }
    // Events that fill a place with gas or food, see happen.rs.
    for (var i = 0u; i < ZONES; i++) {
      if (any(P.brews[i].yzw != vec3f(0.0))) {
        let off = zone_off(vec2f(f32(x), f32(y)) * 2.0, i);
        let near = exp(-dot(off, off));
        if (near > 0.02) {
          let gas = spare(v[CO2], whole(1.6 * P.brews[i].y * near * stride * clamp(1.5 - f32(v[METHANE]) / 200.0, 0.0, 1.0))); v[CO2] -= gas; v[METHANE] += gas;
          // Its oxygen stays, or each burst and eruption would pump the sea empty. Burning the gas uses it up again.
          v[OXYGEN] += gas;
          // Where the deep turns over, carbon dioxide bubbles up and carries the oxygen off. What rots there uses up more of it.
          let choke = max(-P.brews[i].y, 0.0) * near * stride;
          let lost = min(whole(f32(v[OXYGEN]) * min(0.012 * choke, 0.5)), v[OXYGEN]); v[OXYGEN] -= lost; puff(OXYGEN, lost);
          let foul_ = min(whole(f32(v[DEBRIS_C]) * min(0.004 * choke, 0.5)), min(v[DEBRIS_C], v[OXYGEN])); v[DEBRIS_C] -= foul_; v[OXYGEN] -= foul_; v[CO2] += foul_;
          v[CO2] += breathe(CO2, whole(1.5 * choke));
          v[SULFIDE] += whole(5.0 * max(P.brews[i].z, 0.0) * near * stride * clamp(1.5 - f32(v[SULFIDE]) / 400.0, 0.0, 1.0));
          // Oil is made of carbon that was buried for ages, and has no nitrogen in it.
          let oil = spare(v[CO2], whole(-1.2 * P.brews[i].w * near * stride)); v[CO2] -= oil; v[DEBRIS_C] += oil; puff(OXYGEN, oil);
          // Food that wells up or melts out of ice: ammonium, and rust that dissolves again.
          v[NITROGEN] += breathe(NITROGEN, whole(0.03 * max(P.brews[i].w, 0.0) * near * stride));
          let freed = min(whole(f32(v[RUST]) * 0.02 * max(P.brews[i].w, 0.0) * near * stride), v[RUST]); v[RUST] -= freed; v[IRON] += freed;
        }
      }
    }
    // Pieces of a comet melt near the surface: food from far away, which is the air as far as this sea is concerned.
    if (P.sky.x > 0.0 && depth_of(2.0 * f32(y)) < 0.3) {
      let made = spare(v[CO2], whole(0.16 * P.sky.x * stride)); v[CO2] -= made; v[SUGAR] += made; v[OXYGEN] += made;
      v[NITROGEN] += breathe(NITROGEN, whole(0.07 * P.sky.x * stride));
    }
    // A dead giant falls apart: its flesh comes from far away, which is the air as far as this sea is concerned.
    if (P.giant.z > 0.0) {
      let off = vec2f(f32(x) * 2.0 - P.giant.x - P.world.x * round((f32(x) * 2.0 - P.giant.x) / P.world.x), f32(y) * 2.0 - P.giant.y + 6.0) / vec2f(34.0, 11.0);
      if (dot(off, off) < 1.0) {
        let meat = spare(v[CO2], whole(0.5 * P.giant.z * stride)); v[CO2] -= meat; v[DEBRIS_C] += meat; v[OXYGEN] += meat;
        v[DEBRIS_N] += breathe(NITROGEN, whole(0.12 * P.giant.z * stride));
      }
    }
    // The river brings what rain washed off the land.
    if (y < 5u && P.river.z != 0.0) {
      let off = f32(x) * 2.0 - P.river.x - P.world.x * round((f32(x) * 2.0 - P.river.x) / P.world.x);
      if (abs(off) < 0.4 * P.river.w) {
        let much = 0.2 * abs(P.river.z) * stride;
        let leaves = spare(v[CO2], whole(0.3 * much)); v[CO2] -= leaves; v[DEBRIS_C] += leaves; v[OXYGEN] += leaves;
        v[NITROGEN] += breathe(NITROGEN, whole(0.12 * much));
      }
    }
    // Cold seeps: old methane bubbles out of the seabed, with some sulfide.
    let note = ground[n + id.x];
    if ((note & SEEP) != 0u) {
      let gas = spare(v[CO2], whole(0.5 * stride * clamp(1.0 - f32(v[METHANE]) / 120.0, 0.0, 1.0))); v[CO2] -= gas; v[METHANE] += gas; v[OXYGEN] += gas;
      v[NITROGEN] += breathe(NITROGEN, whole(0.02 * stride));
      v[SULFIDE] += whole(0.5 * stride);
    }
    // Kelp leaks up to a third of the sugar that it makes, as slime. It feeds whoever lives between its leaves.
    if ((note & KELP) != 0u) {
      let sun = shade_of(g) * P.day * exp(-3.0 * depth_of(2.0 * f32(y)));
      let drips = spare(v[CO2], whole(0.3 * sun * stride * clamp(1.0 - f32(v[SUGAR]) / 90.0, 0.0, 1.0))); v[CO2] -= drips; v[SUGAR] += drips; v[OXYGEN] += drips;
      let flakes = spare(v[CO2], whole(0.06 * sun * stride * clamp(1.0 - f32(v[DEBRIS_C]) / 90.0, 0.0, 1.0))); v[CO2] -= flakes; v[DEBRIS_C] += flakes; v[OXYGEN] += flakes;
    }
    // Where many shells pile up in the light, they grow together to a reef. The ground changes in world.rs.
    if (v[CHALK] > 40 && y > 4u && closed(gb) && shade_of(g) > 0.2 && roll() < 0.00004 * stride * f32(min(v[CHALK], 400)) / 100.0) {
      let n_ = atomicAdd(&stats[S_DUG], 1u);
      atomicStore(&stats[S_DUG + 1u + n_ % DUG], id.x | 0x40000000u);
    }
    // Vents give off sulfide, and so does rot where no oxygen is left. Oxygen turns it back into harmless sulfate,
    // of which the sea has more than enough, so sulfur isn't counted as matter.
    let rot = (1.0 - min(f32(v[OXYGEN]) / 60.0, 1.0)) * min(f32(v[DEBRIS_C]) / 60.0, 1.0);
    // On some planets microbes in the whole seabed go on making sulfide, so all but the top of the sea stays full of it.
    v[SULFIDE] += whole(0.012 * stride * max(P.sky.w * smoothstep(0.02, 0.3, depth_of(2.0 * f32(y))) - f32(v[SULFIDE]), 0.0));
    v[SULFIDE] += whole((select(2.5, 0.8, white(g)) * vent_of(g) + 0.4 * rot) * stride);
    // In the rock under white vents, water and carbon dioxide turn into simple food by themselves, and into some methane.
    if (white(g)) {
      let made = min(whole(0.5 * vent_of(g) * stride), v[0]); v[0] -= made; v[1] += made; v[BROTH] += made;
      let gas = min(whole(0.12 * vent_of(g) * stride), v[0]); v[0] -= gas; v[1] += gas; v[METHANE] += gas;
    }
    // Brine pools lie on old salt, and what seeps through it feeds whoever can stand the salt.
    if (area_of(g) == AREA_BRINE) {
      let gas = min(whole(0.35 * stride), v[0]); v[0] -= gas; v[1] += gas; v[METHANE] += gas;
      v[SULFIDE] += whole(0.5 * stride);
    }
    // Without oxygen it slowly binds to iron and sinks into the ground as fool's gold, the more of it there is.
    v[SULFIDE] -= min(whole(f32(v[SULFIDE]) * 0.008 * stride * (0.1 + 0.4 * f32(v[SULFIDE]) / (f32(v[SULFIDE]) + 120.0) + f32(v[OXYGEN]) / (f32(v[OXYGEN]) + 70.0))), v[SULFIDE]);
    // Everywhere in the water live microbes too small to show. With oxygen some of them turn ammonium into nitrate, but
    // not in bright light. Without it others breathe that nitrate, and its nitrogen goes into the air.
    let fresh = f32(v[OXYGEN]) / (f32(v[OXYGEN]) + 70.0);
    let foul = 1.0 - min(f32(v[OXYGEN]) / 60.0, 1.0);
    let dim = 1.0 - 0.8 * shade_of(g) * exp(-3.0 * depth_of(2.0 * f32(y)));
    let salted = min(min(whole(f32(v[NITROGEN]) * (0.00012 + 0.0008 * clamp(f32(v[NITROGEN]) / 100.0 - 0.15, 0.0, 1.0)) * fresh * dim * stride), v[NITROGEN]), v[OXYGEN]);
    v[NITROGEN] -= salted; v[OXYGEN] -= salted; v[NITRATE] += salted;
    // Others live from ammonium and nitrate together. That sends about a third of what is lost in real seas into the air.
    let paired = min(min(whole(0.0015 * f32(min(v[NITROGEN], v[NITRATE] * 4)) * foul * stride), v[NITROGEN]), v[NITRATE]);
    if (paired > 0) { v[NITROGEN] -= paired; v[NITRATE] -= paired; puff(NITROGEN, 2 * paired); v[OXYGEN] += paired; }
    let lost = min(min(whole(f32(v[NITRATE]) * 0.003 * rot * stride), v[NITRATE]), v[DEBRIS_C]);
    if (lost > 0) { v[NITRATE] -= lost; v[DEBRIS_C] -= lost; v[CO2] += lost; puff(NITROGEN, lost); }
    // Walls rot too, but slowly.
    let crumbled = min(min(whole(f32(v[FIBER]) * 0.0002 * fresh * warmly * stride), v[FIBER]), v[OXYGEN]);
    v[FIBER] -= crumbled; v[OXYGEN] -= crumbled; v[CO2] += crumbled;
    // Where nothing else is left to breathe, acids turn into methane. It rises, and burns wherever it meets oxygen.
    let bubbles = min(whole(f32(v[BROTH]) * 0.0006 * foul * stride), v[BROTH]);
    v[BROTH] -= bubbles; v[METHANE] += bubbles;
    let flame = min(min(whole(f32(v[METHANE]) * 0.0012 * fresh * stride), v[METHANE]), v[OXYGEN]);
    v[METHANE] -= flame; v[OXYGEN] -= flame; v[CO2] += flame;
    // Without oxygen, pairs of microbes eat methane together with sulfate. In real seabeds that stops most of it on its way up.
    let paired_off = breathe(OXYGEN, min(whole(f32(v[METHANE]) * 0.0006 * foul * stride), v[METHANE]));
    v[METHANE] -= paired_off; v[CO2] += paired_off;
    // Water with oxygen holds little iron: the rest rusts and sinks. Black vents, foul water and
    // sunlight dissolve the rust again, so the plants near the surface don't run out of it.
    let holds = 6.0 + 60.0 * foul;
    let rusting = min(whole(max(f32(v[IRON]) - holds, 0.0) * 0.0008 * fresh * stride), v[IRON]);
    let thawed = min(whole(f32(v[RUST]) * (0.0004 * max(1.0 - f32(v[IRON]) / holds, 0.0) + 0.002 * foul + (0.003 * shade_of(g) + 0.008 * P.fall.w) * exp(-6.0 * depth_of(2.0 * f32(y))) + 0.01 * vent_of(g) * f32(!white(g))) * stride), v[RUST]);
    v[IRON] += thawed - rusting; v[RUST] += rusting - thawed;
    // Chalk lies on the bottom for ages, unless the water is sour or a black vent melts it.
    let etched = min(whole(f32(v[CHALK]) * (0.00004 + 0.0006 * clamp(f32(v[CO2]) / 350.0 - 1.2, 0.0, 2.0) + 0.004 * vent_of(g) * f32(!white(g))) * stride), v[CHALK]);
    v[CHALK] -= etched; v[CO2] += etched;
    // At the cold pole water gets so heavy that it sinks to the seabed and spreads out there. In nature nearly all the oxygen of the
    // deep came down that way. The rest of the deep stays foul. A quarter of the patches take their turn, for four times as much.
    if (y > 0u && roll() < 0.25) {
      let deep = depth_of(2.0 * f32(y));
      let pole = cos(6.2831853 * (f32(x) * 2.0 - P.climes.x) / P.world.x);
      let sinks = min(5.0 * P.climes.y, 1.0) * smoothstep(0.0, 0.15, pole - mix(0.9, 0.55, deep));
      let lacks = in_air(OXYGEN) / (0.6 * f32(n)) * 0.8 - f32(v[OXYGEN]);
      if (sinks > 0.0 && lacks > 0.0) { v[OXYGEN] += breathe(OXYGEN, whole(lacks * 0.012 * sinks * stride)); }
    }
    // The surface breathes: gases pass until the water holds as much as fits the air.
    if (y == 0u) {
      for (var k = CO2; k <= OXYGEN; k++) {
        // Cold water holds more gas. And the sea holds fifty times as much carbon dioxide as the air, as on Earth.
        let gap = in_air(k) / (select(0.6, 0.02, k == CO2) * f32(n)) * clamp(1.25 - 0.25 * f32(v[HEAT]) / 1000.0, 0.8, 1.2) - f32(v[k]);
        // Waves mix more air into the water.
        let much = whole(abs(gap) * 0.035 * (1.0 + 2.5 * P.storm) * stride);
        if (gap > 0.0) { v[k] += breathe(k, much); } else { let out = min(much, v[k]); v[k] -= out; puff(k, out); }
      }
      // Hardly any methane stays in the water.
      let bubble = min(whole(f32(v[METHANE]) * 0.04 * (1.0 + P.storm) * stride), v[METHANE]);
      v[METHANE] -= bubble; puff(AIR_METHANE, bubble);
      // Ash and dust bring nitrogen with them, and their acid dissolves the rust below, see `thawed`.
      v[NITROGEN] += breathe(NITROGEN, whole(0.012 * P.fall.w * stride));
      // Lightning burns the nitrogen of the air to nitrate, and rain washes it into the sea.
      if (P.storm > 0.3) {
        let struck = min(whole(0.015 * P.storm * stride), v[OXYGEN]);
        let got = breathe(NITROGEN, struck);
        v[OXYGEN] -= got; v[NITRATE] += got;
      }
    }
  }
  // In the air methane burns within some hours, faster with much oxygen.
  if (id.x == 0u) {
    let some_ = in_air(AIR_METHANE) * 0.00001 * stride * min(in_air(OXYGEN) / (48.0 * f32(n)), 2.0);
    let burnt = breathe(AIR_METHANE, min(whole(some_), i32(in_air(OXYGEN) * 0.01)));
    let with_ = breathe(OXYGEN, burnt);
    puff(CO2, with_); puff(AIR_METHANE, burnt - with_);
  }
  for (var q = 0u; q < PAIRS; q++) { water[to + q] = vec2i(v[2u * q], v[2u * q + 1u]); }
}

