function check(name, v, lo, hi) {
  if (typeof v !== 'number' || !Number.isInteger(v) || v < lo || v > hi) {
    throw new RangeError(`${name} must be an integer in [${lo}, ${hi}]`);
  }
  return BigInt(v);
}

export function deposit_interest(principal, rate_bp, days) {
  const p = check('principal', principal, 0, 1_000_000_000_000);
  const r = check('rate_bp', rate_bp, 0, 2000);
  const d = check('days', days, 0, 366);
  return Number((p * r * d) / 3_650_000n);
}

export function contract_total(unit_price, qty) {
  const u = check('unit_price', unit_price, 0, 1_000_000_000_000);
  const q = check('qty', qty, 0, 1000);
  return Number((u * q * 97n + 50n) / 100n);
}
