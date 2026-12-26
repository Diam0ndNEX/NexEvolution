// Slots are handed out from the lowest number up, and returned ones are used again first. So no cell ever
// lies above the most slots that were in use at once, and a step only has to look that far. Empty memory
// for later cells then costs no time.
struct Extent {
  // Groups to start for passes of 64 and of 256 cells, then the number of slots they cover.
  small: array<u32, 3>,
  large: array<u32, 3>,
  high: u32,
  capacity: u32,
}
@group(0) @binding(0) var<storage, read> free: array<i32>;   // [0] how many, then empty slots
@group(0) @binding(1) var<storage, read_write> extent: Extent;

@compute @workgroup_size(1)
fn extent_of() {
  let used = extent.capacity - u32(clamp(free[0], 0, i32(extent.capacity)));
  let high = max(extent.high, used);
  extent.high = high;
  // Both cover the same slots, since one pass writes the list that others go by, see `in_order`.
  let groups = (high + 255u) / 256u;
  extent.small = array<u32, 3>(groups * 4u, 1u, 1u);
  extent.large = array<u32, 3>(groups, 1u, 1u);
}
