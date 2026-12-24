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
