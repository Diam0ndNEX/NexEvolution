// The colours of living things. Shared by the arranging step and the drawing.
fn hue(h: f32) -> vec3f {
  let c = 0.5 + 0.5 * cos(6.2831853 * (vec3f(0.0, 0.33, 0.67) + h));
  return c * c * 1.3 + 0.02;
}
// The colours of plants, grazers, hunters and simple cells, as in palette.rs but in linear light,
// and a little stronger for the first palette, since the glow washes colours out.
fn kind_color(kind: u32) -> vec3f {
  if (C.palette == 1u) {
    switch kind {
      case 0u: { return vec3f(0.610, 0.913, 1.000); }
      case 1u: { return vec3f(0.98, 0.62, 0.0); }
      case 2u: { return vec3f(0.62, 0.02, 0.0); }
      default: { return vec3f(0.01, 0.16, 1.0); }
    }
  }
  switch kind {
    case 0u: { return vec3f(0.050, 0.871, 0.527); }
    case 1u: { return vec3f(1.000, 0.687, 0.078); }
    case 2u: { return vec3f(1.000, 0.122, 0.527); }
    default: { return vec3f(0.275, 0.238, 1.000); }
  }
}
// The colour of a body. With a palette for colour-blind eyes it shows the kind, and species differ only a little in brightness.
fn body_color(s: u32) -> vec3f {
  if (C.palette == 0u) { return hue(species[s].hue); }
  return kind_color(species[s].kind) * (0.86 + 0.24 * fract(species[s].hue * 7.0));
}
// How much oxygen a cell gives off, for its size: the same as in `live` in life.wgsl, without the crowd.
fn oxygen_of(i: u32) -> f32 {
  var units = 1;
  for (var k = 0u; k < PARTS; k++) { units += cells[i].org[k]; }
  let b = f32(units);
  let green = f32(cells[i].org[CHLOROPLASTS]) / b + species[TABLE + i].skin_light * 0.3;
  let co2 = f32(cells[i].co2) / max(cells[i].volume, 1.0);
  let full = clamp(f32(cells[i].sugar + cells[i].starch) / (b * 0.9 + 4.0 * f32(cells[i].org[STORAGE_VACUOLE])), 0.0, 1.0);
  return green * cells[i].light * co2 / (0.12 + co2) * (1.0 - full * full);
}
