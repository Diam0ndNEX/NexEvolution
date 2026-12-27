// Works out how the ground looks: rounded where it is made of squares, how far away open water is, and what lies where.
// The pictures read it from textures, which the card can smooth by itself. Only some rows are done for each picture,
// because the ground changes slowly.
struct Rows { first: u32, wide: u32, high: u32, pad: u32 }
@group(0) @binding(0) var<uniform> R: Rows;
@group(0) @binding(1) var<storage, read> ground: array<u32>;
@group(0) @binding(2) var shape: texture_storage_2d<rgba16float, write>;
@group(0) @binding(3) var looks: texture_storage_2d_array<rgba8unorm, write>;

fn id_at(p: vec2i) -> u32 {
  let w = i32(R.wide);
  return u32(clamp(p.y, 0, i32(R.high) - 1) * w + (p.x % w + w) % w);
}
fn at(p: vec2i) -> u32 { return ground[id_at(p)]; }
fn has_note(p: vec2i, what: u32) -> f32 { return f32((ground[R.wide * R.high + id_at(p)] & what) != 0u); }
fn is(g: u32, what: u32) -> f32 { return f32(stuff(g) == what); }

// Random numbers for soft clouds, once for all pictures: one look at a texture is far cheaper than four throws of the dice.
@group(0) @binding(4) var noise: texture_storage_2d<rgba16float, write>;
@compute @workgroup_size(16, 16)
fn scatter(@builtin(global_invocation_id) id: vec3u) { textureStore(noise, vec2i(id.xy), vec4f(rnd(id.x * 7919u + id.y + 40000u))); }

@compute @workgroup_size(16, 4)
fn relief(@builtin(global_invocation_id) id: vec3u) {
  let p = vec2i(vec2u(id.x, id.y + R.first));
  if (id.x >= R.wide || u32(p.y) >= R.high) { return; }
  // Narrow walls must stay, so the patch itself counts most.
  let share = array<f32, 5>(0.03, 0.235, 0.47, 0.235, 0.03);
  var rock = 0.0; var kinds = vec4f(0.0); var more = vec4f(0.0); var cave = vec2f(0.0); var ice = 0.0; var brine = 0.0;
  for (var y = -2; y <= 2; y++) {
    for (var x = -2; x <= 2; x++) {
      let g = at(p + vec2i(x, y));
      let k = share[x + 2] * share[y + 2];
      let solid = rock_of(g);
      rock += k * solid;
      kinds += k * solid * vec4f(f32(crumbly(g)), f32(mineral(g)), is(g, CHALKY), is(g, MUD));
      more += k * vec4f(solid * has_note(p + vec2i(x, y), REEF), solid * is(g, ORE), has_note(p + vec2i(x, y), KELP), is(g, RAYS));
      cave += k * vec2f(is(g, LAMP), is(g, ICICLE));
      ice += k * solid * f32(area_of(g) == AREA_ICE);
      brine += k * f32(area_of(g) == AREA_BRINE) * (1.0 - solid);
    }
  }
  // Further around: how much rock there is, and how light and heat lie in the open water.
  var broad = 0.0; var all = 0.0; var open = 0.0001; var around = 0.0; var light = 0.0; var heat = vec2f(0.0);
  for (var y = -3; y <= 3; y++) {
    for (var x = -3; x <= 3; x++) {
      let g = at(p + vec2i(3 * x, 3 * y));
      let k = exp(-0.22 * f32(x * x + y * y));
      let free = 1.0 - rock_of(g);
      broad += k * (1.0 - free); all += k;
      let close = k * free * exp(-0.5 * f32(y * y));
      around += k * exp(-0.5 * f32(y * y)); open += close; light += close * shade_of(g);
      heat += close * vent_of(g) * select(vec2f(1.0, 0.0), vec2f(0.0, 1.0), white(g));
    }
  }
  let own = at(p);
  // Next to an opening the heat is right there and nowhere else.
  let bare = vent_of(own) * select(vec2f(1.0, 0.0), vec2f(0.0, 1.0), white(own));
  // It fades quickly inside the rock.
  heat = mix(heat / open, bare, 0.35) * (1.0 - rock_of(own)) + heat / around * rock_of(own);
  let gas = has_note(p, GAS) * (has_note(p - vec2i(0, 6), GAS) + has_note(p - vec2i(0, 12), GAS) + has_note(p - vec2i(0, 18), GAS) + has_note(p - vec2i(2, 0), GAS) + has_note(p + vec2i(2, 0), GAS)) / 5.0;
  var blue = 0.0;
  if (more.w > 0.0) {
    // Brightest at the ore, and gone where the rays end.
    var close = 0.0;
    for (var k = 0; k < 12; k++) {
      let way = vec2f(cos(f32(k) * 0.5236), sin(f32(k) * 0.5236));
      for (var far = 2.0; far < 9.0; far += 3.0) { close = max(close, is(at(p + vec2i(round(way * far))), ORE) * (1.0 - far / 10.0)); }
    }
    blue = more.w * close * close;
  }
  let solid = max(rock, 0.01);
  textureStore(shape, p, vec4f(rock, broad / all, select(light / open, 0.35, open < 0.01), brine));
  textureStore(looks, p, 0, vec4f(heat, cave));
  textureStore(looks, p, 1, kinds / solid);
  textureStore(looks, p, 2, vec4f(more.xy / solid, gas, blue));
  textureStore(looks, p, 3, vec4f(ice / solid, more.z, 0.0, 0.0));
}
