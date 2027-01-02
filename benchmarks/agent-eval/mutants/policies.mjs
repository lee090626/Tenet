// The same policies as policy.test.js and promises.ax, one function each: true when the policy holds.
// Inputs have the names and the order of promises.ax.
const ranges = {
  hours: [0, 300], wage: [10000, 100000], advance: [0, 3000000],
  price: [0, 100000], qty: [1, 100], tier: [0, 3], coupon: [0, 3], remote: [0, 1], days: [0, 365], months: [2, 24],
};

export const policies = {
  payroll: {
    policy_1: (m, h, n, w, a) => m.deductions(h, n, w, a) <= Math.floor(m.gross(h, n, w) / 2),
    policy_2: (m, h, n, w, h2, n2, w2) => {
      const more = m.gross(h2, n2, w2) - m.gross(h, n, w);
      return more < 0 || m.tax(h2, n2, w2) <= m.tax(h, n, w) + more;
    },
    policy_3: (m, h, n, w, a) => m.net_pay(h, n, w, a) + m.deductions(h, n, w, a) === m.gross(h, n, w),
  },
  shop: {
    policy_1: (m, p, q, t, c) => m.member_off(p, q, t) + m.coupon_off(p, q, t, c) <= m.goods(p, q),
    policy_2: (m, p, q, low, high, c) => low > high || m.paid_goods(p, q, high, c) <= m.paid_goods(p, q, low, c),
    policy_3: (m, p, q, t, c) => m.points(p, q, t, c) <= m.commission(p, q, t, c),
    policy_4: (m, p, q, t, c, d) => m.refund(p, q, t, c, d) <= m.paid_goods(p, q, t, c),
    policy_5: (m, p, q, t, c, d) => m.points_back(p, q, t, c, d) <= m.points(p, q, t, c),
    policy_6: (m, p, q, t, c, r, k) => m.monthly(p, q, t, c, r, k) * (k - 1) <= m.order_total(p, q, t, c, r),
    policy_7: (m, p, q, t, c, r, d) => m.late_fee(p, q, t, c, r, d) <= Math.floor(m.order_total(p, q, t, c, r) / 10),
    policy_8: (m, p, q, t, c) => m.seller_pay(p, q, t, c) + m.commission(p, q, t, c) === m.paid_goods(p, q, t, c),
    policy_9: (m, p, q, t, c, r, k) => m.first_month(p, q, t, c, r, k) + m.monthly(p, q, t, c, r, k) * (k - 1) === m.order_total(p, q, t, c, r),
  },
};

// The stronger test: half of the inputs at the ends of their range, and half of the payrolls just around
// the amounts where the tax rate changes, which policy 2 names.
const pick = (low, high) => low + Math.floor(Math.random() * (high - low + 1));
const edge = (low, high) => (pick(0, 1) ? pick(low, high) : Math.min(high, Math.max(low, [low, low + 1, high - 1, high][pick(0, 3)])));
const one = (name) => edge(...ranges[name]);

function work() {
  const hours = one("hours");
  const night = edge(0, hours);
  if (pick(0, 1)) return [hours, night, one("wage")];
  const units = hours + Math.max(hours - 200, 0) / 2 + night;
  const wage = Math.floor([2000000, 5000000, 10000000][pick(0, 2)] / units) + pick(-2, 2);
  return [hours, night, wage >= 10000 && wage <= 100000 ? wage : one("wage")];
}
const order = () => [pick(0, 1) ? one("price") : pick(0, 10000), pick(0, 1) ? one("qty") : pick(1, 3)];

export const edgeInputs = {
  payroll: () => {
    const first = work();
    const advance = one("advance");
    const other = pick(0, 1) ? work() : [first[0], first[1], pick(10000, first[2])];
    return { policy_1: [...first, advance], policy_2: [...other, ...first], policy_3: [...first, advance] };
  },
  shop: () => {
    const [p, q] = order();
    const [t, c, r, d, k] = ["tier", "coupon", "remote", "days", "months"].map(one);
    const o = [p, q, t, c];
    return {
      policy_1: o, policy_2: [p, q, pick(0, t), t, c], policy_3: o, policy_4: [...o, d], policy_5: [...o, d],
      policy_6: [...o, r, k], policy_7: [...o, r, d], policy_8: o, policy_9: [...o, r, k],
    };
  },
};
