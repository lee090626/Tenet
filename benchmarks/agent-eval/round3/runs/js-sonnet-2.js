// Shop money rules. All inputs are whole numbers; an input out of range throws.

function check(value, low, high) {
  if (!Number.isInteger(value) || value < low || value > high) {
    throw new RangeError(`out of range: ${value}`);
  }
}

function checkOrder(price, qty, tier) {
  check(price, 0, 100000);
  check(qty, 1, 100);
  check(tier, 0, 3);
}

/** Percent off for a member tier. */
export function member_rate(tier) {
  check(tier, 0, 3);
  if (tier === 0) return 0;
  if (tier === 1) return 3;
  if (tier === 2) return 5;
  return 7;
}

/** Goods amount after the member discount. */
export function goods(price, qty, tier) {
  checkOrder(price, qty, tier);
  return Math.floor((price * qty * (100 - member_rate(tier))) / 100);
}

export function shipping(subtotal, remote) {
  check(subtotal, 0, 10000000);
  check(remote, 0, 1);
  const base = subtotal >= 50000 ? 0 : 3000;
  return remote === 1 ? base + 2500 : base;
}

export function order_total(price, qty, tier, remote) {
  const amount = Math.floor(goods(price, qty, tier) / 10) * 10;
  const fee = shipping(amount, remote);
  // Tiers 2 and 3 get free base shipping from 30,000; shipping() itself waives it from 50,000.
  const waived = tier >= 2 && amount >= 30000 && amount < 50000 ? 3000 : 0;
  return amount + fee - waived;
}

export function points(price, qty, tier) {
  const amount = goods(price, qty, tier);
  if (tier >= 2) return Math.min(Math.floor((amount * 2) / 100), 10000);
  return Math.min(Math.floor(amount / 100), 5000);
}

export function refund(price, qty, tier, days) {
  check(days, 0, 365);
  const amount = goods(price, qty, tier);
  if (days <= 7) return amount;
  if (days <= 14) return Math.floor((amount * 80) / 100);
  if (days <= 30) return Math.floor(amount / 2);
  return 0;
}

export function late_fee(amount, days) {
  check(amount, 0, 10000000);
  check(days, 0, 365);
  return Math.floor((amount * Math.min(Math.max(days - 3, 0), 30) * 5) / 10000);
}

/** The first installment carries the remainder. */
export function first_installment(amount, months) {
  check(amount, 0, 10000000);
  check(months, 1, 24);
  return amount - Math.floor(amount / months) * (months - 1);
}
