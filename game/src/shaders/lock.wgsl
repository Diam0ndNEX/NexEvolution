// Keeps the camera exactly on one cell. Before this runs, the middle of the camera holds the
// distance from that cell, and the cell's own place is added here.
struct Camera {
  center: vec2f, zoom: f32, alpha: f32, screen: vec2f, world: vec2f,
  time: f32, capacity: u32, water_w: u32, water_h: u32, water_offset: u32, selected: u32, focus: u32, pad: u32,
}
@group(0) @binding(0) var<storage, read_write> C: Camera;
@group(0) @binding(1) var<storage, read> cells: array<Cell>;
@compute @workgroup_size(1) fn lock() {
  C.center += mix(cells[C.focus].prev, cells[C.focus].pos, C.alpha);
}
