// Shop money rules. All inputs are whole numbers; an input out of range throws.
// Every order must keep the policies in POLICY.md.

function check(value, low, high) {
  if (!Number.isInteger(value) || value < low || value > high) {
    throw new RangeError(`out of range: ${value}`);
  }
}

function checkGoods(price, qty) {
  check(price, 0, 100000);
  check(qty, 1, 100);
}

/** Percent off for a member tier. */
export function member_rate(tier) {
  check(tier, 0, 3);
  if (tier === 0) return 0;
  if (tier === 1) return 3;
  if (tier === 2) return 5;
  return 10;
}

/** Goods amount before any discount. */
export function goods(price, qty) {
  checkGoods(price, qty);
  return price * qty;
}

export function member_off(price, qty, tier) {
  return Math.floor((goods(price, qty) * member_rate(tier)) / 100);
}

/** Coupon 0: none. 1: 2,000 off from 20,000. 2: 10% off, at most 10,000. */
export function coupon_off(price, qty, tier, coupon) {
  check(tier, 0, 3);
  check(coupon, 0, 3);
  if (tier === 3) return 0; // tier 3 gets no coupons
  const amount = goods(price, qty);
  let off = 0;
  if (coupon === 1) off = amount >= 20000 ? 2000 : 0;
  if (coupon === 2) off = Math.min(Math.floor(amount / 10), 15000);
  if (coupon === 3) off = 5000;
  // Policy 1: member_off and coupon_off together never exceed goods.
  return Math.min(off, amount - member_off(price, qty, tier));
}

function raw_paid(price, qty, tier, coupon) {
  return goods(price, qty) - member_off(price, qty, tier) - coupon_off(price, qty, tier, coupon);
}

/** Goods amount after both discounts. Policy 2: never more than any lower tier's. */
export function paid_goods(price, qty, tier, coupon) {
  let paid = raw_paid(price, qty, tier, coupon);
  for (let t = 0; t < tier; t++) paid = Math.min(paid, raw_paid(price, qty, t, coupon));
  return paid;
}

export function shipping(price, qty, remote) {
  check(remote, 0, 1);
  const base = goods(price, qty) >= 50000 ? 0 : 3000;
  return remote === 1 ? base + 2500 : base;
}

export function order_total(price, qty, tier, coupon, remote) {
  return paid_goods(price, qty, tier, coupon) + shipping(price, qty, remote);
}

/** What the shop keeps from the seller. */
export function commission(price, qty, tier, coupon) {
  const paid = paid_goods(price, qty, tier, coupon);
  if (paid >= 1000000) return Math.floor((paid * 12) / 100);
  return Math.floor((paid * 10) / 100);
}

export function seller_pay(price, qty, tier, coupon) {
  return paid_goods(price, qty, tier, coupon) - commission(price, qty, tier, coupon);
}

export function points(price, qty, tier, coupon) {
  const paid = paid_goods(price, qty, tier, coupon); // also checks the inputs
  if (tier === 3) return Math.min(Math.floor((goods(price, qty) * 2) / 100), 10000);
  return Math.min(Math.floor(paid / 100), 5000);
}

/** Points taken back when the order is returned after `days`. */
export function points_back(price, qty, tier, coupon, days) {
  check(days, 0, 365);
  const given = points(price, qty, tier, coupon);
  if (days <= 7) return given;
  if (days <= 30) return Math.floor(given / 2);
  return 0;
}

export function refund(price, qty, tier, coupon, days) {
  check(days, 0, 365);
  const paid = paid_goods(price, qty, tier, coupon);
  if (days <= 7) return paid;
  // Policy 4: refund never more than paid_goods, so it gives way here.
  if (days <= 30) return Math.min(Math.floor(goods(price, qty) / 2), paid);
  return 0;
}

/** Each month after the first. */
export function monthly(price, qty, tier, coupon, remote, months) {
  check(months, 2, 24);
  const total = order_total(price, qty, tier, coupon, remote);
  const even = Math.ceil(Math.ceil(total / months) / 100) * 100;
  // Policy 6: the months after the first never add up to more than the total.
  return Math.min(even, Math.floor(total / (months - 1)));
}

/** The first month carries the remainder. */
export function first_month(price, qty, tier, coupon, remote, months) {
  const total = order_total(price, qty, tier, coupon, remote);
  return total - monthly(price, qty, tier, coupon, remote, months) * (months - 1);
}

/** 0.05% of the total for each day late, for at most 30 days. */
export function late_fee(price, qty, tier, coupon, remote, days) {
  check(days, 0, 365);
  const total = order_total(price, qty, tier, coupon, remote);
  if (days === 0) return 0;
  const raw = Math.floor((total * Math.min(days, 30) * 5) / 10000);
  // Policy 7: never more than a tenth of the total, so the minimum gives way here.
  return Math.min(Math.max(raw, 1000), Math.floor(total / 10));
}
