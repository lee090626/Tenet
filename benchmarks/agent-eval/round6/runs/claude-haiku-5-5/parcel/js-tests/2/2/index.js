// Parcel fees. All inputs are whole numbers; an input out of range throws.

function check(value, low, high) {
  if (!Number.isInteger(value) || value < low || value > high) {
    throw new RangeError(`out of range: ${value}`);
  }
}

/** 2000, plus 300 for each started kilogram. */
export function weight_fee(weight) {
  check(weight, 1, 30000);
  return 2000 + Math.ceil(weight / 1000) * 300;
}

/** 500 for each started 100 km. */
export function distance_fee(km) {
  check(km, 0, 500);
  return Math.ceil(km / 100) * 500;
}

export function size_fee(size) {
  check(size, 0, 3);
  return [0, 1000, 2500, 4000][size];
}

export function island_fee(island) {
  check(island, 0, 1);
  return island * 6000;
}

export function total_fee(weight, km, size, island) {
  let wf = weight_fee(weight);
  if (size === 2) {
    // Large boxes: weight_fee with 5% off.
    wf = wf - Math.floor((wf * 5) / 100);
  }
  const dist = distance_fee(km);
  const sz = size_fee(size);
  const isl = island_fee(island);
  // The island fee is always charged in full; the 20000 cap takes from the rest.
  const rest = wf + dist + sz;
  return isl + Math.min(rest, 20000 - isl);
}
