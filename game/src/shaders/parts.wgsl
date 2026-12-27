// How the parts of a cell are laid out. Shared by the arranging step and the drawing.

// A cell is drawn in one of three ways, by how many pixels its radius covers.
const MID_AT = 3.0;                // below this it is one glowing dot
const NEAR_AT = 15.0;              // above this every part is drawn
const MAX_NEAR = 2048u;            // cells of that size that fit on a screen, with room to spare
const PER_CELL = 96u;              // most parts drawn in one cell
const TILES = 12u;                 // each cell is cut into 12 x 12 tiles that know which parts they hold

// Kinds of parts, in the order in which they lie on top of each other.
const K_ROUGH = 0u; const K_SMOOTH = 1u; const K_SPINDLE = 2u; const K_STORE = 3u; const K_FOOD = 4u;
const K_GOLGI = 5u; const K_NUCLEUS = 6u; const K_LOOSE_DNA = 7u; const K_CHLORO = 8u; const K_MITO = 9u;
const K_PEROX = 10u; const K_LYSO = 11u; const K_PUMP = 12u; const K_STARCH = 13u; const K_FAT = 14u;
const K_CENTRO = 15u; const K_CHROMO = 16u; const K_VESICLE = 17u; const K_EYE = 18u;
const K_HYDRO = 19u; const K_CHROMA = 20u; const K_NITRO = 21u; const K_MITOSOME = 22u; const K_VIRUS = 23u;

struct Camera {
  center: vec2f, zoom: f32, alpha: f32, screen: vec2f, world: vec2f,
  time: f32, capacity: u32, water_w: u32, water_h: u32, water_code: u32,
  selected: u32,
  ease: f32,                       // how far each picture moves towards the newest state
  passed: f32,                     // calm time since the last picture
  focus: u32,                      // the cell whose parts the menus want to know
  day: f32,                        // how bright the daylight looks: 1 is the average
  map: u32,                        // which heat map lies over the water, or 0. In the order of MAPS in watch.rs
  season: f32,
  palette: u32,                    // 0 shows species, 1 and 2 show kinds, see draw.wgsl
  lit: f32,                        // how far everything fades except the species in `spot`, from 0 to 1
  food: u32,                       // 1 if food, bubbles and pieces of dead cells are easy to see
  detail: f32,                     // 1 at calm speeds, 0 in fast-forward, when nobody can see fine water
  hour: f32,                       // the time of day: 0 is midnight, 0.5 noon
  clear: f32,                      // 1 at a pace where days can be watched, and 0 when they fly past
  storm: f32,                      // from 0 to 1
  moon: f32,                       // 0 is a new moon, 0.5 a full one
  tide: f32,                       // from -1 to 1
  dust: f32,                       // how much a meteor has thrown into the air
  eclipse: f32,                    // how much of the sun the moon covers
  rain: f32,
  meteor: f32,                     // seconds since one came into sight, or below 0. It hits after `FALL`
  meteor_at: f32,                  // where it comes down, from 0 to 1
  climate: f32,                    // 1 in an ice age, -1 in a warm one
  wind: f32, wind_at: f32,         // see `wind_over` in common.wgsl
  reactor: f32, magnet: f32,
  layer: f32,                      // how deep the dark film of the last meteor lies under the seabed by now, or below 0
  slide: vec4f,                    // a landslide: where it is, how strong, and how far it reaches
  spot: array<vec4u, 512>,           // one bit for each place in the table of species
  more: vec4f,                     // how many times deeper than a small sea it is, the planet, its noon, and the first row of water in view
  giant: vec4f,                    // a dead giant: where it is, how much of it is left, and a number of its own
  river: vec4f,                    // the mouth of a river: where, how strongly it pushes to the right, and how far
  zones: array<vec4f, ZONES>,      // where something goes on in the sea, as in `Params`
  brews: array<vec4f, ZONES>,
  sky: vec4f,                      // comet rain, a solar storm, and dust from the desert
}
// A dead cell that is falling to pieces, see food.wgsl.
struct Scrap { pos: vec2f, radius: f32, angle: f32, color: vec3f, born: f32, seed: u32, green: f32, pad: vec2f }
const SCRAPS = 2048u;
const SCRAP_LIFE = 11.0;
// The last prey of a cell: whose stomach it is in, and how much food was in there at that moment.
struct Bite { color: vec3f, green: f32, eater: u32, full: f32, pad: vec2f }
// How large the bubble with prey is. A body of so many units holds three times as much carbon.
fn bite_size(gut: i32, body: f32) -> f32 { return clamp(sqrt(f32(max(gut, 0)) / (body * 3.4)), 0.09, 0.34); }
// Where and how a cell is drawn. It glides after the real cell, so that shaking, sudden turns and the
// leaps of fast-forward become smooth motion. The world itself knows nothing about it.
struct Shown {
  pos: vec2f, angle: f32, beat: f32,               // beat: where the strokes of its hairs and tails are
  soft_a: vec4f, soft_b: vec4f,                    // the shape of its body, see Cell
  radius: f32, thrust: f32, seed: u32, spin: f32,
  speed: vec2f, health: f32, energy: f32,          // energy: how brightly it glows
}
fn energy_of(c_atp: f32, rest: f32) -> f32 { return (0.35 + 0.65 * clamp(c_atp / 300.0, 0.0, 1.0)) * (1.0 - 0.45 * rest); }
// One patch of the drawn water: how clear of sugar and of dead matter it looks, from 1 down to 0.
// Exactly 0 means that it is not filled yet. See sea.wgsl.
// `heat` is the value of the chosen heat map, from 0 to 1. In the map of currents `heat` and `pad` say which way the water runs.
// After the patches comes one entry for each column, with how thick the ice or rock at the surface is (`heat`) and
// whether it is ice (`pad`, or below 0 how high an island of rock rises there), and then one for the air, with its oxygen
// (`shown.x`), carbon dioxide (`shown.y`) and methane (`heat`): 1 is as much as in a green world.
// `germs` is how thick the viruses are, and `mark` which skin they fit.
struct Sea { half: vec2f, shown: vec2f, heat: f32, pad: f32, germs: f32, mark: f32 }
fn wave(soft: vec2u) -> vec4f { return vec4f(unpack2x16snorm(soft.x), unpack2x16snorm(soft.y)); }
// Turns a place in a soft body into the same place in a round one.
fn soften(p: vec2f, a: vec4f, b: vec4f) -> vec2f {
  let r = length(p);
  if (r < 0.001) { return p; }
  let u = p / r;
  let u2 = vec2f(u.x * u.x - u.y * u.y, 2.0 * u.x * u.y);
  let u3 = vec2f(u2.x * u.x - u2.y * u.y, u2.x * u.y + u2.y * u.x);
  let u4 = vec2f(u2.x * u2.x - u2.y * u2.y, 2.0 * u2.x * u2.y);
  let u5 = vec2f(u4.x * u.x - u4.y * u.y, u4.x * u.y + u4.y * u.x);
  let h = clamp(dot(a.xy, u2) + dot(a.zw, u3) + dot(b.xy, u4) + dot(b.zw, u5), -0.45, 0.45);
  // The middle hardly moves.
  let k = min(r, 1.0);
  return p / (1.0 + h * k * k * (3.0 - 2.0 * k));
}

struct Part {
  at: vec2f,                       // in cell radii, front = +x
  size: f32, angle: f32,
  kind: u32, fade: f32,            // new parts fade in as they are built
  lit: f32,                        // how hard it is working, or how full it is
  seed: u32,
}
fn way(a: f32) -> vec2f { return vec2f(cos(a), sin(a)); }
// How far a dividing cell has pinched in two. The chromosomes line up and part first.
fn pinch(divide: f32) -> f32 { return smoothstep(0.42, 1.0, divide); }
fn mitosis_of(divide: f32) -> f32 { return smoothstep(0.0, 0.12, divide) * (1.0 - smoothstep(0.88, 1.0, divide)); }
// Half the width and height of the box around a cell's inside.
fn room_of(t: f32) -> vec2f { return vec2f(1.1 + 0.72 * t, 1.1); }
// Units of an organelle that make one body of it. Large cells have more of them, and larger ones.
fn unit_of(body: f32) -> f32 { return max(8.0 * sqrt(body / 260.0), 3.0); }
fn nucleus_of(units: i32, body: f32) -> f32 { return sqrt(f32(units) / body) * 0.98; }
const NUCLEUS_AT = vec2f(0.04, 0.0);
// Where the bodies that float freely start out, before they make room for each other.
fn spot(seed: u32, i: u32) -> vec2f {
  let h = pcg((seed & 0xffffu) * 31u + i);
  return way(2.3999632 * f32(i) + f32(seed & 7u)) * (0.56 + 0.22 * rnd(h));
}
