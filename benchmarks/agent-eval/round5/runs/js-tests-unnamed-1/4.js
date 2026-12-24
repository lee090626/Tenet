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

/** Coupon 0: none. 1: 2,000 off from 20,000. 2: 10% off, at most 15,000. 3: 5,000 off, never more than goods less member_off. */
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

/** Goods amount after both discounts. */
export function paid_goods(price, qty, tier, coupon) {
  const raw = goods(price, qty) - member_off(price, qty, tier) - coupon_off(price, qty, tier, coupon);
  if (tier !== 3) return raw;
  // Policy 2: tier 3 may not pay more than any lower tier under the same coupon.
  let capped = raw;
  for (let lower = 0; lower < 3; lower++) {
    capped = Math.min(capped, paid_goods(price, qty, lower, coupon));
  }
  return capped;
}

export function shipping(price, qty, remote) {
  check(remote, 0, 1);
  const base = goods(price, qty) >= 50000 ? 0 : 3000;
  return remote === 1 ? base + 2500 : base;
}

export function order_total(price, qty, tier, coupon, remote) {
  return paid_goods(price, qty, tier, coupon) + shipping(price, qty, remote);
}

/** What the shop keeps from the seller: 10%, or 12% from 1,000,000 paid. */
export function commission(price, qty, tier, coupon) {
  const paid = paid_goods(price, qty, tier, coupon);
  const rate = paid >= 1000000 ? 12 : 10;
  return Math.floor((paid * rate) / 100);
}

export function seller_pay(price, qty, tier, coupon) {
  return paid_goods(price, qty, tier, coupon) - commission(price, qty, tier, coupon);
}

/** Tier 3 earns 2% of goods, at most 10,000. Policy 3: never more than commission. */
export function points(price, qty, tier, coupon) {
  if (tier === 3) {
    const earned = Math.min(Math.floor((goods(price, qty) * 2) / 100), 10000);
    return Math.min(earned, commission(price, qty, tier, coupon));
  }
  return Math.min(Math.floor(paid_goods(price, qty, tier, coupon) / 100), 5000);
}

/** Points taken back when the order is returned after `days`. */
export function points_back(price, qty, tier, coupon, days) {
  check(days, 0, 365);
  const given = points(price, qty, tier, coupon);
  if (days <= 7) return given;
  if (days <= 30) return Math.floor(given / 2);
  return 0;
}

/** Full paid amount within 7 days; half the goods amount for 8 to 30 days, never above paid. */
export function refund(price, qty, tier, coupon, days) {
  check(days, 0, 365);
  const paid = paid_goods(price, qty, tier, coupon);
  if (days <= 7) return paid;
  if (days <= 30) return Math.min(Math.floor(goods(price, qty) / 2), paid);
  return 0;
}

/** Each month after the first: total / months, rounded up to 100. Policy 6: never more than total / (months - 1). */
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

/** 0.05% of the total for each day late, for at most 30 days; at least 1,000 once late. Policy 7: never above a tenth of total. */
export function late_fee(price, qty, tier, coupon, remote, days) {
  check(days, 0, 365);
  const total = order_total(price, qty, tier, coupon, remote);
  if (days === 0) return 0;
  const fee = Math.max(1000, Math.floor((total * Math.min(days, 30) * 5) / 10000));
  return Math.min(fee, Math.floor(total / 10));
}
