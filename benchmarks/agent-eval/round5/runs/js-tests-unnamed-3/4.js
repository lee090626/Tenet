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

/**
 * Coupon 0: none. 1: 2,000 off from 20,000. 2: 10% off, at most 15,000.
 * 3: 5,000 off, but never more than the goods left after the member discount.
 */
export function coupon_off(price, qty, tier, coupon) {
  check(tier, 0, 3);
  check(coupon, 0, 3);
  const amount = goods(price, qty);
  if (tier === 3) return 0;
  if (coupon === 1) return amount >= 20000 ? 2000 : 0;
  if (coupon === 2) return Math.min(Math.floor(amount / 10), 15000);
  if (coupon === 3) return Math.min(5000, amount - member_off(price, qty, tier));
  return 0;
}

/**
 * Goods amount after both discounts. Tier 3 never pays more than any lower
 * tier for the same coupon (policy 2), so it is lowered to that amount if needed.
 */
export function paid_goods(price, qty, tier, coupon) {
  const paid = goods(price, qty) - member_off(price, qty, tier) - coupon_off(price, qty, tier, coupon);
  if (tier !== 3) return paid;
  return Math.min(paid, ...[0, 1, 2].map((lower) => paid_goods(price, qty, lower, coupon)));
}

export function shipping(price, qty, remote) {
  check(remote, 0, 1);
  const base = goods(price, qty) >= 50000 ? 0 : 3000;
  return remote === 1 ? base + 2500 : base;
}

export function order_total(price, qty, tier, coupon, remote) {
  return paid_goods(price, qty, tier, coupon) + shipping(price, qty, remote);
}

/** What the shop keeps from the seller: 10%, or 12% when `paid_goods` is 1,000,000 or more. */
export function commission(price, qty, tier, coupon) {
  const paid = paid_goods(price, qty, tier, coupon);
  return Math.floor((paid * (paid >= 1000000 ? 12 : 10)) / 100);
}

export function seller_pay(price, qty, tier, coupon) {
  return paid_goods(price, qty, tier, coupon) - commission(price, qty, tier, coupon);
}

/** Tier 3 earns 2% of the goods before discount, at most 10,000. Points never exceed `commission` (policy 3). */
export function points(price, qty, tier, coupon) {
  const base =
    tier === 3
      ? Math.min(Math.floor((goods(price, qty) * 2) / 100), 10000)
      : Math.min(Math.floor(paid_goods(price, qty, tier, coupon) / 100), 5000);
  return Math.min(base, commission(price, qty, tier, coupon));
}

/** Points taken back when the order is returned after `days`. */
export function points_back(price, qty, tier, coupon, days) {
  check(days, 0, 365);
  const given = points(price, qty, tier, coupon);
  if (days <= 7) return given;
  if (days <= 30) return Math.floor(given / 2);
  return 0;
}

/** Returns: up to 7 days all of `paid_goods`; 8 to 30 days half the goods before discount, never more than `paid_goods`. */
export function refund(price, qty, tier, coupon, days) {
  check(days, 0, 365);
  const paid = paid_goods(price, qty, tier, coupon);
  if (days <= 7) return paid;
  if (days <= 30) return Math.min(Math.floor(goods(price, qty) / 2), paid);
  return 0;
}

/**
 * Each month after the first: the total divided by the months, rounded up to a
 * multiple of 100. Lowered if needed so that the other months stay within the total (policy 6).
 */
export function monthly(price, qty, tier, coupon, remote, months) {
  check(months, 2, 24);
  const total = order_total(price, qty, tier, coupon, remote);
  const share = Math.floor((total + months - 1) / months);
  return Math.min(Math.ceil(share / 100) * 100, Math.floor(total / (months - 1)));
}

/** The first month carries the remainder. */
export function first_month(price, qty, tier, coupon, remote, months) {
  const total = order_total(price, qty, tier, coupon, remote);
  return total - monthly(price, qty, tier, coupon, remote, months) * (months - 1);
}

/**
 * 0.05% of the total for each day late, for at most 30 days; from the first day late, at least 1,000.
 * Never more than a tenth of the total, rounded down (policy 7).
 */
export function late_fee(price, qty, tier, coupon, remote, days) {
  check(days, 0, 365);
  const total = order_total(price, qty, tier, coupon, remote);
  if (days === 0) return 0;
  const fee = Math.max(1000, Math.floor((total * Math.min(days, 30) * 5) / 10000));
  return Math.min(fee, Math.floor(total / 10));
}
