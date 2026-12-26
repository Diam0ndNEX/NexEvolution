// Only for `--hunt` with `--count`: every cell counts its carbon while it lives. See `counting` in world.rs.
var<private> drunk_: array<i32, CHANNELS>;   // what it took from the water, less what it gave, of each substance
var<private> had_: i32;                // how much carbon it had at first, with its last meal
var<private> slip_: vec2i;             // the first line of life.wgsl before which some was missing, and how much
fn all_carbon(c: ptr<function, Cell>) -> i32 { return carbon(c) + (*c).co2 + (*c).shell; }
fn count_up(c: ptr<function, Cell>, line: u32) {
  let took = drunk_[CO2] + drunk_[SUGAR] + drunk_[DEBRIS_C] + drunk_[BROTH] + drunk_[FIBER] + drunk_[METHANE] + drunk_[CHALK];
  let off = all_carbon(c) - had_ - took;
  if (off != 0 && slip_.x == 0) { slip_ = vec2i(i32(line), off); }
}
fn pools_(c: Cell) -> array<i32, 20> {
  var parts = 0;
  for (var k = 0u; k < PARTS; k++) { parts += c.org[k]; }
  return array<i32, 20>(c.sugar, c.pyruvate, c.lactate, c.starch, c.lipid, c.amino, c.ammonium, c.nucleo, c.mrna, c.dna, c.raw, c.folded, c.packed, c.waste, c.gut_c, c.gut_n, c.o2, c.co2, c.shell, parts);
}
// The notes: slot, line, how much, its meal | 20 pools before | the same after | 24 substances | some of its genes.
fn tell_slip(c: ptr<function, Cell>, slot: u32, meal: i32) {
  if (slip_.x == 0) { return; }
  let n = atomicAdd(&stats[S_OWN], 1u);
  if (n >= 4u) { return; }
  let to = S_OWN_NOTES + n * 80u;
  let sp = species[TABLE + slot];
  var a = pools_(cells[slot]);
  var b = pools_(*c);
  atomicStore(&stats[to], slot); atomicStore(&stats[to + 1u], u32(slip_.x)); atomicStore(&stats[to + 2u], bitcast<u32>(slip_.y)); atomicStore(&stats[to + 3u], u32(meal));
  for (var k = 0u; k < 20u; k++) { atomicStore(&stats[to + 4u + k], bitcast<u32>(a[k])); atomicStore(&stats[to + 24u + k], bitcast<u32>(b[k])); }
  for (var k = 0u; k < 24u; k++) { atomicStore(&stats[to + 44u + k], bitcast<u32>(drunk_[k])); }
  for (var k = 0u; k < 4u; k++) { atomicStore(&stats[to + 68u + k], bitcast<u32>(sp.kinds[4][k])); atomicStore(&stats[to + 72u + k], bitcast<u32>(sp.kinds[2][k])); atomicStore(&stats[to + 76u + k], bitcast<u32>(sp.guest[k])); }
}
