// Money-calculation functions. All inputs and results are integers (KRW).
// Any input outside its allowed range (or not an integer) throws.

function assertInt(name, value, min, max) {
  if (typeof value !== 'number' || !Number.isInteger(value) || value < min || value > max) {
    throw new RangeError(`${name} must be an integer in [${min}, ${max}], got ${value}`);
  }
}

// Round n/d to nearest integer, .5 up. n, d >= 0, d > 0.
function divRoundHalfUp(n, d) {
  return Math.floor((2 * n + d) / (2 * d));
}

// 1. shipping_fee(subtotal, weight)
export function shipping_fee(subtotal, weight) {
  assertInt('subtotal', subtotal, 0, 10000000);
  assertInt('weight', weight, 0, 30000);
  if (subtotal >= 50000) return 0;
  const extraKg = weight > 2000 ? Math.ceil((weight - 2000) / 1000) : 0;
  return 3000 + 500 * extraKg;
}

// 2. card_fee(amount)
export function card_fee(amount) {
  assertInt('amount', amount, 0, 100000000);
  if (amount === 0) return 0;
  const fee = divRoundHalfUp(amount * 25, 1000); // 2.5%, half up
  return Math.min(5000, Math.max(100, fee));
}

// 3. income_tax(income)
export function income_tax(income) {
  assertInt('income', income, 0, 100000000);
  const p1 = Math.min(income, 12000000);
  const p2 = Math.min(Math.max(income - 12000000, 0), 34000000);
  const p3 = Math.min(Math.max(income - 46000000, 0), 42000000);
  const p4 = Math.max(income - 88000000, 0);
  // rates in percent: tax*100 = 6*p1 + 15*p2 + 24*p3 + 35*p4 (exact integer)
  const scaled = 6 * p1 + 15 * p2 + 24 * p3 + 35 * p4;
  return Math.floor(scaled / 100);
}

// 4. split_share(total, people, position)
export function split_share(total, people, position) {
  assertInt('total', total, 0, 10000000);
  assertInt('people', people, 1, 100);
  assertInt('position', position, 1, people);
  const base = Math.floor(total / people);
  const remainder = total % people;
  return position <= remainder ? base + 1 : base;
}

// 5. late_fee(amount, days_late)
export function late_fee(amount, days_late) {
  assertInt('amount', amount, 0, 10000000);
  assertInt('days_late', days_late, 0, 3650);
  if (days_late <= 3) return 0;
  const days = days_late - 3;
  const fee = Math.floor((amount * days) / 100);
  const cap = Math.floor((amount * 30) / 100);
  return Math.min(fee, cap);
}

// 6. points_earned(amount, tier)
export function points_earned(amount, tier) {
  assertInt('amount', amount, 0, 50000000);
  assertInt('tier', tier, 0, 2);
  const rounded = Math.floor(amount / 1000) * 1000;
  const rates = [1, 2, 5]; // percent for basic, silver, gold
  let points = Math.floor((rounded * rates[tier]) / 100);
  if (tier === 2 && amount >= 100000) points += 500;
  return points;
}

// 7. bulk_total(unit_price, qty)
export function bulk_total(unit_price, qty) {
  assertInt('unit_price', unit_price, 0, 100000);
  assertInt('qty', qty, 0, 400);
  let rate;
  if (qty >= 100) rate = 15;
  else if (qty >= 50) rate = 10;
  else if (qty >= 10) rate = 5;
  else rate = 0;
  return divRoundHalfUp(unit_price * qty * (100 - rate), 100);
}

// 8. coupon_total(subtotal, kind, value)
export function coupon_total(subtotal, kind, value) {
  assertInt('subtotal', subtotal, 0, 10000000);
  assertInt('kind', kind, 0, 2);
  assertInt('value', value, 0, 10000000);
  if (kind === 0) return subtotal;
  if (kind === 1) {
    if (subtotal < 10000) return subtotal;
    return Math.max(0, subtotal - value);
  }
  // kind 2: percent off
  if (value < 1 || value > 90) {
    throw new RangeError(`value must be in [1, 90] when kind is 2, got ${value}`);
  }
  const discount = Math.min(Math.floor((subtotal * value) / 100), 20000);
  return subtotal - discount;
}

// 9. refund_amount(price, total_days, used_days)
export function refund_amount(price, total_days, used_days) {
  assertInt('price', price, 0, 10000000);
  assertInt('total_days', total_days, 1, 366);
  assertInt('used_days', used_days, 0, total_days);
  if (used_days <= 7) return price;
  const used = divRoundHalfUp(price * used_days, total_days);
  return price - used;
}

// 10. last_installment(total, months)
export function last_installment(total, months) {
  assertInt('total', total, 0, 100000000);
  assertInt('months', months, 1, 36);
  const monthly = Math.floor(Math.floor(total / months) / 10) * 10;
  return total - (months - 1) * monthly;
}
