// Keeps the camera exactly on one cell. Before this runs, the middle of the camera holds the
// distance from that cell, and the cell's own place is added here.
@group(0) @binding(0) var<storage, read_write> C: Camera;
@group(0) @binding(1) var<storage, read> cells: array<Cell>;
@group(0) @binding(2) var<storage, read> shown: array<Shown>;
fn real() -> vec2f { return mix(cells[C.focus].prev, cells[C.focus].pos, C.alpha); }
@compute @workgroup_size(1) fn lock() { C.center += real(); }
// The cell is drawn where it glides, which is only known after the cells were sorted for this picture.
@compute @workgroup_size(1) fn settle() { C.center += shown[C.focus].pos - real(); }
