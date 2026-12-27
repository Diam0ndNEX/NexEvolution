// Organelle numbers, used everywhere. The order matches ORGANELLES in species.rs.
const MEMBRANE = 0u; const WALL = 1u; const NUCLEUS = 2u; const NUCLEOLUS = 3u;
const RIBOSOMES = 4u; const ROUGH_ER = 5u; const SMOOTH_ER = 6u; const GOLGI = 7u;
const MITOCHONDRIA = 8u; const CHLOROPLASTS = 9u; const LYSOSOMES = 10u; const PEROXISOMES = 11u;
const FOOD_VACUOLES = 12u; const STORAGE_VACUOLE = 13u; const CONTRACTILE = 14u; const PROTEASOMES = 15u;
const CENTROSOME = 16u; const MICROTUBULES = 17u; const ACTIN = 18u; const FILAMENTS = 19u;
const FLAGELLA = 20u; const CILIA = 21u; const EYESPOT = 22u; const PUMPS = 23u;
const PARTS = 24u;

// Matter is counted in whole atoms, so it can be checked exactly.
// One unit of organelle is one protein (1 carbon, 1 nitrogen) and two lipids (2 carbon).
struct Cell {
  pos: vec2f, prev: vec2f,
  angle: f32, radius: f32, atp: f32, health: f32,
  alive: u32, species: u32, seed: u32, age: f32,
  divide: f32, thrust: f32, turn: f32, mouth: f32,
  squash: vec2f, touched: f32, light: f32,
  volume: f32, voltage: f32, peroxide: f32, rest: f32,
  org: array<i32, 24>,
  // Carbon: sugar, pyruvate, lactate, starch and lipid hold one atom each.
  sugar: i32, pyruvate: i32, lactate: i32, starch: i32,
  lipid: i32, amino: i32, ammonium: i32, phosphate: i32,     // amino acid = 1 C + 1 N
  nucleo: i32, mrna: i32, dna: i32, raw: i32,                // nucleotides = 1 C + 1 N + 1 P
  folded: i32, packed: i32, waste: i32, gut_c: i32,          // proteins on their way = 1 C + 1 N
  gut_n: i32, gut_p: i32, o2: i32, co2: i32,
  na: i32, k: i32, generation: u32, parent: u32,
  // The shape of the soft body: waves with 2 to 5 crests around it, each as cosine and sine.
  soft: array<u32, 4>,
  grab: f32,                       // how well it holds on to rock or other cells, for crawling
  meals: f32,                      // how many cells it has swallowed
  harm: f32,                       // breaks in its DNA that are not repaired yet
  stress: f32,                     // above 0 it is too hot for its proteins, below 0 too cold for its membrane
  flash: f32,                      // how brightly it flashes
  shaken: f32,                     // how strongly others swim nearby
  seen: f32,                       // how strongly others flash nearby
  kin: f32,                        // how many of its own species it touches
  spark: f32,                      // calcium: jumps to 1 on an alarm and fades. Sets off darts, light and snap muscles
  venom: f32,                      // poison of others in its body
  shell: i32,                      // chalk: carbon dioxide turned to stone
  anchor_x: f32, anchor_y: f32,    // where its stalk holds on to rock or the seabed, or 0
  iron: i32,                       // iron, which chloroplasts need
  acts: vec2u,                     // what its network wants it to do, see `pack_acts` in life.wgsl
  // What it lived from lately, one byte each: light, vents, dissolved sugar, scraps | plants, plant eaters, hunters, its own species.
  food_a: u32, food_b: u32,
  virus: f32,                      // below 0: a virus sleeps in its DNA. Above 0: how far new ones are, at 1 they burst the cell
  strain: f32,                     // which skin that virus fits, from 0 to 1
  glass: i32,                      // silica in its wall
  host: u32, host_seed: u32,       // the cell that this one lives inside, as its slot + 1 and its seed, or 0
  burnt: f32,                      // energy spent in this life
  lodgers: f32,                    // how many parasites live inside it, eased
  // The species that it caught last, as its number + 1. It has practice with that one. Below 0: the color of a venomous meal.
  // Simple cells don't hunt. For them it is the slot of the cell that a gene bridge leads to + 1, or 0.
  habit: f32,
  tank: i32,                       // nitrate in its storage vacuole = 1 N + 1 O
  idle: f32,                       // how much of its machines for light it has taken down in the dark, from 0 to 1
  stuck: f32,                      // how firmly its drops of protein have set after long stress, from 0 to 1
  used: f32,                       // how much warmth more or less than it was born for it has got used to
}
struct Species {
  want: array<vec4f, 6>,           // share of the body for each organelle
  size: f32, hue: f32, life: f32, kind: u32,
  skin_light: f32,                 // light-catching membranes, as in the first photosynthesisers
  skin_vent: f32,                  // lives from the chemicals of hot vents
  taste: f32,                      // what an eater hunts: plants below a half, grazers above
  home: f32,                       // in the table: slot of the parent species, or -1
  // Gene switches: which signal (its number + 1, below 0 when a low signal switches it on), from which strength on,
  // which organelle, and how much more or less of it the cell then builds, in doublings. 0 is no switch.
  switches: array<vec4f, 3>,
  warm: f32,                       // the warmth it is made for: 1 is the average sea
  helper: f32,                     // proteins that keep others in shape in heat and cold
  repair: f32,                     // effort for mending DNA
  glow: f32,                       // a flash of light when alarmed, which startles an attacker
  arms: vec4f,                     // darts, venom, antidote and snap muscles, each from 0 to 1
  form: vec4f,                     // the shape at rest: how long, how large its arms, how many of them (0 to 1: 3 to 5), how bent
  coat: vec4f,                     // chalk shell, floats, sunscreen and stalk, each from 0 to 1
  rear: f32,                       // where its tail sits: 0 behind, 1 in front
  spikes: f32,                     // hard to swallow, from 0 to 1
  nitro: f32,                      // nitroplasts, which make ammonium from the nitrogen of the air
  cannibal: f32,                   // above a half it also swallows its own species
  eat: vec4f,                      // other ways to eat: piercing, bursting, biting off pieces, hunting in groups
  walls: vec4f,                    // what its cell wall is made of: cellulose, bacterial mesh, chitin, glass
  cut: vec4f,                      // enzymes against each of these walls
  skin: vec4f,                     // its membrane: soft, stiff, double, slimy
  ether: f32,                      // the tough lipids of archaea
  outside: f32,                    // digests scraps outside its body, as fungi do
  leftover: f32,                   // how well it lives from what others leave when they ferment
  odor: f32,                       // what it smells of, from 0 to 1. Relatives smell alike, and prey can copy its hunter
  // Second versions of parts: a gene was copied by mistake, and the copy changed. Each is the share of the new version,
  // from 0 to 1. See `V_` below and parts.rs.
  kinds: array<vec4f, 7>,
  // The mark on its skin that viruses hold on to, enzymes that cut foreign DNA, the last virus that it cut up (its strain,
  // or 0), and bits of DNA that copy themselves inside its own.
  ill: vec4f,
  // How often it mixes its genes with another of its kind, then how well it lives from methane, from ammonium that it turns
  // into nitrate, and from iron that it turns into rust.
  bond: vec4f,
  // Guests that changed: the share of its mitochondria that are hydrogenosomes, chloroplasts of the second kind
  // (chromatophores), and mitochondria that shrank to mitosomes. The last number is no guest: how well it lives from
  // turning acids into methane, as some archaea do.
  guest: vec4f,
  // Living together: how well it docks to partners of other species that dock, too, how much it gives them, and how much less
  // it gives to those who give nothing. The last one is free.
  pact: vec4f,
  // Life in hard places and with its own kind: how much it does against salty water, how well its proteins stand the
  // pressure of the deep, how strongly it smells of alarm when attacked, and how much slime it makes to stick to its kin.
  sea: vec4f,
  // How well it lives inside other cells, and how quickly it learns. The others are free.
  lodge: vec4f,
}
// The first entries of the species buffer are the table of species. After it come the genes of every cell.
const TABLE = 512u;
const ZONES = 4u;
struct Params {
  capacity: u32, grid_w: u32, grid_h: u32, water_w: u32,
  water_h: u32, water_side: u32, tick: u32, time: f32,
  world: vec2f, pick: vec2f,
  founders: u32, species: u32, seed: u32, drift: f32,       // drift: the share that a stream of one patch a second carries on
  // The balance of the food chain, for grazers (x) and hunters (y).
  cost: vec2f,                     // how much hotter they run than plants
  grip: vec2f,                     // chance per 1/30 s to swallow prey that is within reach
  crowd: vec2f,                    // how much smell of their own kind halves their growth
  prey_smell: f32,                 // how much prey must be near before a hungry animal goes hunting
  shade: f32,                      // how strongly crowded plants shade each other: lower is stronger
  dt: f32, stride: f32,            // seconds in this step, and how many normal steps it stands for
  hop: u32, leak: f32,             // how many patches water spreads at once, and the share that goes to each side
  mutation: f32,                   // chance that a daughter gets a changed gene
  day: f32,                        // daylight now: 1 is the average over day and night
  season: f32,                     // how warm this time of the year is: 1 is the average
  sink: f32,                       // how much more dead matter spreads down than up, from 0 to 1
  storm: f32,                      // how rough the surface is, from 0 to 1
  tide: f32,                       // which way the tide runs, and how strongly: from -1 to 1
  uv: f32, green: f32,             // how much harsh light the air lets through, and how warm its gases keep the sea: 1 is the air of today
  wind: f32, wind_at: f32,         // how strongly the wind blows over the sea, and how far its pattern has moved, from 0 to 1
  reactor: f32,                    // how hard the reactor in the ore works, from 0 to 1
  magnet: f32,                     // how strong the magnetic field is, from 0 to 1
  slide: vec4f,                    // a landslide: where it is now, how strongly it rushes down, and how far it reaches
  fall: vec4f,                     // where a meteor just came down, how strongly it still works there, how far, and how much ash falls everywhere
  deep: vec4u,                     // x: the first row of the deep water, which hardly mixes with what lies above
  giant: vec4f,                    // a dead giant: where it is, how much of it is left, and a number of its own
  river: vec4f,                    // the mouth of a river: where, how strongly it pushes to the right, and how far
  climes: vec4f,                   // where the cold end of the world is, how much warmer the other end is, how cold the deep is, and how strongly seasons are felt
  zones: array<vec4f, ZONES>,      // where something goes on: its middle, how far it reaches, and how fast the water turns around it
  brews: array<vec4f, ZONES>,      // how much warmer it is there, and the methane, sulfide and food that come up
  sky: vec4f,                      // comet rain, how strongly the ground shakes, how much spray the storm throws up, and how much sulfide this planet's sea holds
  floats: array<vec4f, FLOATS>,    // what drifts on the sea: its middle, half its width, how deep it is, and how far it moved in this step
  more: vec4f,                     // how much saltier the sea is in a drought: 1 is twice as salty. How strong the wind of the sun is, how easily viruses get into cells, and how old cells get: 1 is as usual
}
const FLOATS = 8u;
// The wind right over the water: which way it blows, and how strongly. It meets in some places and parts in others.
// Where it parts, water comes up from below.
fn wind_over(x: f32, world: vec2f, wind: f32, at: f32) -> f32 {
  let around = 6.2831853 * x / world.x;
  return wind * (0.8 * sin(2.0 * around - 6.2831853 * at) + 0.35 * sin(3.0 * around + 6.2831853 * at));
}
// How deep it drags the water along. `side` is how many times deeper than a small sea this one is.
fn wind_deep(world: vec2f, side: f32) -> f32 { return 0.1 * world.y / side; }
// Water channels. Each patch of water holds 28 numbers. After both copies of the water comes the air, which
// holds carbon dioxide, oxygen and nitrogen in the same order, and methane as the fourth.
const CO2 = 0u; const OXYGEN = 1u; const NITROGEN = 2u; const SUGAR = 3u;
const DEBRIS_C = 4u; const DEBRIS_N = 5u; const PHOSPHATE = 6u; const SALT = 7u;
const POTASSIUM = 8u; const SCENT_PLANT = 9u; const SCENT_GRAZER = 10u; const SCENT_HUNTER = 11u;
const SULFIDE = 12u; const IRON = 13u;
const HEAT = 14u;                 // 1000 is the average sea
const BROTH = 15u;                // what fermenting leaves behind: acids and alcohol
const FIBER = 16u;                // tough fibers of dead walls
const ODOR = 17u;                 // all scents here, each times the `odor` of its owner
// Ammonium that microbes turned into nitrate: 1 N + 1 O2. Methane: 1 C. Rust: 1 iron, whose little oxygen isn't counted.
// Chalk of dead shells: 1 C + 1 O2.
const NITRATE = 18u; const METHANE = 19u; const RUST = 20u; const CHALK = 21u;
const ALARM = 22u;                // the smell of cells that are attacked
const SILICA = 23u;               // dissolved glass: counted as matter, only glass walls take it in
// Viruses come in families, by which skin they fit, see sick.rs. Copies change a little, so one family can turn into the next.
const THIEF = 0u; const LEAKER = 1u; const GIANT = 2u; const LANCER = 3u; const SLEEPER = 4u; const SINKER = 5u;
fn family(strain: f32) -> u32 { return min(u32(max(strain, 0.0) * 6.0), 5u); }
// Hydrogen from vents and from cells that live without oxygen. The sea is made of it, so it isn't counted as matter.
const HYDROGEN = 24u;             // the one after it is free
const VIRUS = 26u;                // free viruses: how many (lower 16 bits), and the sum of their strains (upper 16 bits)
const WAYS = 27u;                 // how the water moves here, see `ways_at` in life.wgsl
const CHANNELS = 28u;
// Where the numbers of a patch lie in the water buffer. `code` says on which side the upper water is (bit 0) and the deep
// (bit 1), and above that where the deep begins, see `water_code` in world.rs.
fn water_start(patch_id: u32, wide: u32, high: u32, code: u32) -> u32 {
  let side = (code >> u32(patch_id / wide >= (code >> 2u))) & 1u;
  return (side * wide * high + patch_id) * CHANNELS;
}
// Where the air lies: behind both sides, at the next multiple of 256 bytes. The same as `air_at` in world.rs.
fn air_start(patches: u32) -> u32 { return (2u * patches * CHANNELS + 63u) & ~63u; }
const PATCH_VOLUME = 600.0;       // turns amounts in a patch into concentrations

// How much of the enzyme that catches carbon dioxide sits in dense drops, from the share of chloroplasts in the body.
fn pyrenoid(share: f32, nucleus: i32) -> f32 { return smoothstep(0.08, 0.18, share) * f32(nucleus > 0); }
// In a mat of relatives that can bind the nitrogen of the air, one in eight gives up catching light and makes ammonium for
// the others, who feed it with sugar. Chains of cyanobacteria do this.
fn is_nurse(seed: u32, nitro: f32, mat: f32, kin: f32) -> bool { return (seed & 7u) == 0u && nitro > 0.05 && mat > 0.1 && kin > 0.4; }
// The others in a mat share the work, too, though their genes are the same: chance decides at birth who does what. Films of
// real bacteria have makers of slime, scouts that swim off, givers, and sleepers that outlive a poison. Whoever drifts out
// of the mat is an ordinary cell again. body.rs has the same rule.
const JOB_NONE = 0u; const JOB_BUILDER = 1u; const JOB_SCOUT = 2u; const JOB_GIVER = 3u; const JOB_SLEEPER = 4u;
fn job_of(seed: u32, mat: f32, kin: f32) -> u32 {
  if (mat <= 0.1 || kin <= 0.4) { return JOB_NONE; }
  let lot = seed & 15u;
  return select(select(select(select(JOB_NONE, JOB_SLEEPER, lot == 5u), JOB_GIVER, lot == 3u || lot == 4u), JOB_SCOUT, lot == 2u), JOB_BUILDER, lot == 1u || lot == 9u);
}
// Which number of `kinds` stands for what, in the order of `VERSIONS` in parts.rs.
const V_WHIP = 0u; const V_WAVE = 1u; const V_ROWS = 2u; const V_LEGS = 3u;               // tails and hairs
const V_CUP = 4u; const V_PLATES = 5u; const V_SECOND = 6u; const V_MANY = 7u;            // eye, armour, nuclei
const V_THRIFTY = 8u; const V_BUBBLES = 9u; const V_OIL = 10u; const V_HOARD = 11u;       // mitochondria, water pumps, stores
const V_NITRATE = 12u; const V_SULFATE = 13u; const V_ALCOHOL = 14u; const V_GAS = 15u;   // breathing and fermenting
const V_THOROUGH = 16u; const V_EXACT = 17u; const V_PROTEIN = 18u; const V_FAT = 19u;    // feeding
const V_SPORE = 20u; const V_CAREFUL = 21u; const V_HASTY = 22u; const V_SMALL = 23u;     // resting, dividing, small brain
const V_CLOCK = 24u; const V_FEAR = 25u; const V_GLIDE = 26u; const V_INCH = 27u;         // mind, crawling

// Units of DNA in one full set of genes: every part needs its own, and so does every second version of one. More
// nuclei hold more copies of it. The same sum as `Genes::genome` in species.rs.
fn genome_of(want: array<vec4f, 6>, kinds: array<vec4f, 7>, jumpers: f32) -> i32 {
  var n = 0.0;
  for (var k = 0u; k < 6u; k++) { n += dot(vec4f(want[k] > vec4f(0.0)), vec4f(1.0)); }
  var more = 0.0;
  for (var k = 0u; k < 7u; k++) { more += dot(vec4f(kinds[k] > vec4f(0.0)), vec4f(1.0)); }
  return 4 + 2 * i32(n) + i32(more) + i32(8.0 * kinds[1].z + 16.0 * kinds[1].w) + i32(16.0 * jumpers);
}

// A cell doesn't notice its own smell and shade, up to those of a body of this size. If that grew with the body for ever,
// large cells would hide in their own smell.
const OWN = 200.0;
// What each kind of wall holds out against someone without its enzyme.
const TOUGH = vec4f(6.8, 4.5, 5.6, 6.8);
// The shares of each kind in a wall. Without a gene for it, a wall is of cellulose.
fn wall_kinds(genes: vec4f) -> vec4f { let all = dot(genes, vec4f(1.0)); return select(genes / max(all, 0.01), vec4f(1.0, 0.0, 0.0, 0.0), all < 0.01); }

fn pcg(v: u32) -> u32 {
  let s = v * 747796405u + 2891336453u;
  let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
  return (w >> 22u) ^ w;
}
fn rnd(v: u32) -> f32 { return f32(pcg(v) >> 8u) / 16777216.0; }
fn rot(a: f32) -> mat2x2f { let c = cos(a); let s = sin(a); return mat2x2f(c, s, -s, c); }
// Rays of light that wander, with whole waves around the world.
fn rays_at(uv: vec2f, time: f32) -> f32 { return 0.85 + 0.15 * sin(uv.x * 25.132741 + uv.y * 6.0 + time * 0.05); }
fn light_at(p: vec2f, world: vec2f, time: f32) -> f32 {
  let uv = p / world;
  return exp(-1.9 * clamp(uv.y, 0.0, 1.0)) * rays_at(uv, time);
}

// Colours of light. Red is lost near the surface and blue reaches deepest, so green chloroplasts do best at
// the top, and purple to red ones, which catch blue light, do best further down. The colour of a species is
// the colour of its chloroplasts.
fn rosy(hue: f32) -> f32 { return smoothstep(0.68, 0.86, hue) + 1.0 - smoothstep(0.0, 0.08, hue); }
fn caught(depth: f32, rose: f32) -> f32 {
  let v = clamp(depth, 0.0, 1.0);
  let red = exp(-5.0 * v);
  let blue = exp(-1.1 * v);
  return mix(0.6 * red + 0.52 * blue, 0.1 * red + 0.8 * blue, clamp(rose, 0.0, 1.0));
}
// Harsh light, just under the surface and only by day.
fn ultraviolet(depth: f32, day: f32) -> f32 { return max(day - 0.6, 0.0) * exp(-28.0 * max(depth, 0.0)); }

// The ground: light (bits 0 to 7), warmth (8 to 15), vent (16 to 23), area (24 to 27) and rock (28) of a patch.
const AREA_ICE = 4u; const AREA_BRINE = 5u;
fn shade_of(g: u32) -> f32 { return f32(g & 255u) / 255.0; }
fn warmth_of(g: u32) -> f32 { return f32((g >> 8u) & 255u) / 127.5; }
fn vent_of(g: u32) -> f32 { return f32((g >> 16u) & 255u) / 255.0; }
fn area_of(g: u32) -> u32 { return (g >> 24u) & 7u; }
// Kinds of rock and of vents: crumbly rock has pores that water and small cells get into, rock full of minerals helps to
// break down what is dead, and white vents are mild and make food for microbes. The others are hard and black.
fn crumbly(g: u32) -> bool { return (g & 0x98000000u) == 0x18000000u; }
fn mineral(g: u32) -> bool { return (g & 0x98000000u) == 0x90000000u; }
fn white(g: u32) -> bool { return (g & 0x18000000u) == 0x08000000u; }
fn rock_of(g: u32) -> f32 { return f32((g >> 28u) & 1u); }
// What else is in a patch (bits 29 and 30), see `STUFF` in nature.rs. In rock: ore, chalk and mud. In water: rays of the
// ore, a lamp, and an icicle of freezing brine.
fn stuff(g: u32) -> u32 { return ((g >> 29u) & 3u) | ((g >> 26u) & 4u); }
// More notes, in the upper half of the second number of each patch: methane that comes out of the seabed, its bubbles above,
// and rock that shells have built.
const SEEP = 0x10000u; const GAS = 0x20000u; const REEF = 0x40000u; const KELP = 0x80000u;
const RAYS = 1u; const LAMP = 2u; const ICICLE = 3u; const ORE = 5u; const CHALKY = 6u; const MUD = 7u;
