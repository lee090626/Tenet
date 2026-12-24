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

/** Coupon 0: none. 1: 2,000 off from 20,000. 2: 10% off, at most 15,000. 3: 5,000 off. Policy 1 caps it at goods less member_off. */
export function coupon_off(price, qty, tier, coupon) {
  check(tier, 0, 3);
  check(coupon, 0, 3);
  if (tier === 3) return 0;
  const amount = goods(price, qty);
  let raw = 0;
  if (coupon === 1) raw = amount >= 20000 ? 2000 : 0;
  if (coupon === 2) raw = Math.min(Math.floor(amount / 10), 15000);
  if (coupon === 3) raw = 5000;
  return Math.min(raw, amount - member_off(price, qty, tier));
}

/** Goods amount after both discounts. Policy 2: tier 3 never pays more than tier 2 for the same order. */
export function paid_goods(price, qty, tier, coupon) {
  const own = goods(price, qty) - member_off(price, qty, tier) - coupon_off(price, qty, tier, coupon);
  if (tier === 3) return Math.min(own, paid_goods(price, qty, 2, coupon));
  return own;
}

export function shipping(price, qty, remote) {
  check(remote, 0, 1);
  const base = goods(price, qty) >= 50000 ? 0 : 3000;
  return remote === 1 ? base + 2500 : base;
}

export function order_total(price, qty, tier, coupon, remote) {
  return paid_goods(price, qty, tier, coupon) + shipping(price, qty, remote);
}

/** What the shop keeps from the seller: 10%, or 12% when paid_goods is 1,000,000 or more. */
export function commission(price, qty, tier, coupon) {
  const paid = paid_goods(price, qty, tier, coupon);
  const rate = paid >= 1000000 ? 12 : 10;
  return Math.floor((paid * rate) / 100);
}

export function seller_pay(price, qty, tier, coupon) {
  return paid_goods(price, qty, tier, coupon) - commission(price, qty, tier, coupon);
}

/** Tier 3 earns 2% of goods before discount, at most 10,000. Policy 3: never more than commission. */
export function points(price, qty, tier, coupon) {
  const earned =
    tier === 3
      ? Math.min(Math.floor((goods(price, qty) * 2) / 100), 10000)
      : Math.min(Math.floor(paid_goods(price, qty, tier, coupon) / 100), 5000);
  return Math.min(earned, commission(price, qty, tier, coupon));
}

/** Points taken back when the order is returned after `days`. */
export function points_back(price, qty, tier, coupon, days) {
  check(days, 0, 365);
  const given = points(price, qty, tier, coupon);
  if (days <= 7) return given;
  if (days <= 30) return Math.floor(given / 2);
  return 0;
}

/** Days 8 to 30: half of goods before discount, but never more than paid (policy 4). */
export function refund(price, qty, tier, coupon, days) {
  check(days, 0, 365);
  const paid = paid_goods(price, qty, tier, coupon);
  if (days <= 7) return paid;
  if (days <= 30) return Math.min(Math.floor(goods(price, qty) / 2), paid);
  return 0;
}

/** Each month after the first: total / months, rounded up to a multiple of 100. Policy 6: the months after the first never exceed the total. */
export function monthly(price, qty, tier, coupon, remote, months) {
  check(months, 2, 24);
  const total = order_total(price, qty, tier, coupon, remote);
  const rounded = Math.ceil(Math.ceil(total / months) / 100) * 100;
  return Math.min(rounded, Math.floor(total / (months - 1)));
}

/** The first month carries the remainder. */
export function first_month(price, qty, tier, coupon, remote, months) {
  const total = order_total(price, qty, tier, coupon, remote);
  return total - monthly(price, qty, tier, coupon, remote, months) * (months - 1);
}

/** 0.05% of the total for each day late, for at most 30 days; from the first day late, at least 1,000. Policy 7: at most a tenth of the total. */
export function late_fee(price, qty, tier, coupon, remote, days) {
  check(days, 0, 365);
  if (days === 0) return 0;
  const total = order_total(price, qty, tier, coupon, remote);
  const fee = Math.floor((total * Math.min(days, 30) * 5) / 10000);
  return Math.min(Math.max(fee, 1000), Math.floor(total / 10));
}
