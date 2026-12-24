// The right answers after request V, written from the requests and policies alone.
// "Large" is read as size 2 only.
const within = (v, lo, hi) => { if (!Number.isInteger(v) || v < lo || v > hi) throw new RangeError(String(v)); };

export function at(V) {
  const f = {
    weight_fee(g) { within(g, 1, 30000); return 2000 + 300 * Math.ceil(g / 1000); },
    distance_fee(km) { within(km, 0, 500); return Math.ceil(km / 100) * (V >= 3 ? 600 : 500); },
    size_fee(s) { within(s, 0, 3); return [0, 1000, 2500, 4000][s]; },
    island_fee(i) { within(i, 0, 1); return i ? (V >= 2 ? 6000 : 3000) : 0; },
    total_fee(g, km, s, i) {
      const weight = f.weight_fee(g);
      const off = V >= 1 && s === 2 ? Math.floor((weight * 5) / 100) : 0;
      return Math.min(20000, weight - off + f.distance_fee(km) + f.size_fee(s) + f.island_fee(i));
    },
  };
  return f;
}
