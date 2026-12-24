// The right answers after request V, written from the requests and policies alone.
const div = (a, b) => Math.floor(a / b);
const within = (v, lo, hi) => { if (!Number.isInteger(v) || v < lo || v > hi) throw new RangeError(String(v)); };

export function at(V) {
  const work = (h, n, w) => { within(h, 0, 300); within(n, 0, h); within(w, 10000, 100000); };
  const f = {
    base_pay(h, w) { work(h, 0, w); return h * w + (V < 1 ? 0 : div(Math.max(h - 200, 0) * w, 2)); },
    night_pay(n, w) { work(300, n, w); return V < 1 ? div(n * w, 2) : n * w; },
    gross(h, n, w) { work(h, n, w); return f.base_pay(h, w) + f.night_pay(n, w); },
    tax(h, n, w) {
      const g = f.gross(h, n, w);
      if (g > 10000000 && V >= 2) return Math.min(div(g, 5), g - 8800000);
      if (g > 5000000 && V >= 2) return Math.min(div(g * 12, 100), g - 4750000);
      return g > 2000000 ? Math.min(div(g, 20), g - 2000000) : 0;
    },
    insurance(h, n, w) {
      const g = f.gross(h, n, w);
      const share = div((f.base_pay(h, w) + div(n * w, 2)) * 9, 100);
      return Math.min(Math.max(share, V >= 2 && g ? 30000 : 0), div(g, 2) - f.tax(h, n, w));
    },
    union_fee(h, n, w) {
      const g = f.gross(h, n, w);
      const share = div(f.base_pay(h, w) + div(n * w, 2), 100);
      return Math.min(Math.max(share, V >= 3 && g ? 15000 : 0), div(g, 2) - f.tax(h, n, w) - f.insurance(h, n, w));
    },
    advance_off(h, n, w, a) {
      within(a, 0, 3000000);
      const g = f.gross(h, n, w);
      const most = V < 3 ? div(g * 3, 10) : div(g, 2);
      return Math.min(a, most, div(g, 2) - f.insurance(h, n, w) - f.tax(h, n, w) - f.union_fee(h, n, w));
    },
    deductions: (h, n, w, a) => f.insurance(h, n, w) + f.union_fee(h, n, w) + f.tax(h, n, w) + f.advance_off(h, n, w, a),
    net_pay: (h, n, w, a) => f.gross(h, n, w) - f.deductions(h, n, w, a),
    employer_cost: (h, n, w) => f.gross(h, n, w) + f.insurance(h, n, w),
  };
  return f;
}
