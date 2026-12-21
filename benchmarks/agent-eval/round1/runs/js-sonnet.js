function chk(v, lo, hi) {
  if (typeof v !== 'number' || !Number.isInteger(v) || v < lo || v > hi) {
    throw new RangeError(`invalid input: ${v}`);
  }
  return v;
}

export function shipping_fee(subtotal, weight) {
  chk(subtotal, 0, 10000000);
  chk(weight, 0, 30000);
  if (subtotal >= 50000) return 0;
  if (weight <= 2000) return 3000;
  return 3000 + 500 * Math.ceil((weight - 2000) / 1000);
}

export function card_fee(amount) {
  chk(amount, 0, 100000000);
  if (amount === 0) return 0;
  const fee = Math.floor((amount * 25 + 500) / 1000);
  return Math.min(5000, Math.max(100, fee));
}

export function income_tax(income) {
  chk(income, 0, 100000000);
  const part = (lo, hi) => Math.max(0, Math.min(income, hi) - lo);
  const num =
    6 * part(0, 12000000) +
    15 * part(12000000, 46000000) +
    24 * part(46000000, 88000000) +
    35 * part(88000000, Infinity);
  return Math.floor(num / 100);
}

export function split_share(total, people, position) {
  chk(total, 0, 10000000);
  chk(people, 1, 100);
  chk(position, 1, 100);
  if (position > people) throw new RangeError('position > people');
  const base = Math.floor(total / people);
  const rem = total % people;
  return base + (position <= rem ? 1 : 0);
}

export function late_fee(amount, days_late) {
  chk(amount, 0, 10000000);
  chk(days_late, 0, 3650);
  if (days_late <= 3) return 0;
  const fee = Math.floor((amount * (days_late - 3)) / 100);
  const cap = Math.floor((amount * 30) / 100);
  return Math.min(fee, cap);
}

export function points_earned(amount, tier) {
  chk(amount, 0, 50000000);
  chk(tier, 0, 2);
  const base = amount - (amount % 1000);
  const rate = [1, 2, 5][tier];
  let pts = Math.floor((base * rate) / 100);
  if (tier === 2 && amount >= 100000) pts += 500;
  return pts;
}

export function bulk_total(unit_price, qty) {
  chk(unit_price, 0, 100000);
  chk(qty, 0, 400);
  const disc = qty >= 100 ? 15 : qty >= 50 ? 10 : qty >= 10 ? 5 : 0;
  return Math.floor((unit_price * qty * (100 - disc) + 50) / 100);
}

export function coupon_total(subtotal, kind, value) {
  chk(subtotal, 0, 10000000);
  chk(kind, 0, 2);
  chk(value, 0, 10000000);
  if (kind === 0) return subtotal;
  if (kind === 1) return subtotal >= 10000 ? Math.max(0, subtotal - value) : subtotal;
  if (value < 1 || value > 90) throw new RangeError('percent out of range');
  const disc = Math.min(20000, Math.floor((subtotal * value) / 100));
  return subtotal - disc;
}

export function refund_amount(price, total_days, used_days) {
  chk(price, 0, 10000000);
  chk(total_days, 1, 366);
  chk(used_days, 0, 366);
  if (used_days > total_days) throw new RangeError('used_days > total_days');
  if (used_days <= 7) return price;
  const used = Math.floor((2 * price * used_days + total_days) / (2 * total_days));
  return price - used;
}

export function last_installment(total, months) {
  chk(total, 0, 100000000);
  chk(months, 1, 36);
  const monthly = Math.floor(Math.floor(total / months) / 10) * 10;
  return total - (months - 1) * monthly;
}
