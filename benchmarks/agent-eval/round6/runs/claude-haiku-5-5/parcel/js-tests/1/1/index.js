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
  return island * 3000;
}

export function total_fee(weight, km, size, island) {
  const weight_part = weight_fee(weight);
  // Large boxes (size 2) get 5% off the weight fee; rounded down, as policy requires.
  const discount = size === 2 ? Math.floor((weight_part * 5) / 100) : 0;
  const sum = (weight_part - discount) + distance_fee(km) + size_fee(size) + island_fee(island);
  return Math.min(sum, 20000);
}
