// Money-calculation functions (KRW, whole numbers).
// Inputs are plain JS numbers; intermediate products can exceed 2^53,
// so the arithmetic is done with BigInt and the result returned as a Number.

function checkInt(name, value, min, max) {
  if (typeof value !== "number" || !Number.isInteger(value)) {
    throw new TypeError(`${name} must be an integer number`);
  }
  if (value < min || value > max) {
    throw new RangeError(`${name} must be between ${min} and ${max}`);
  }
  return BigInt(value);
}

/**
 * Deposit interest, rounded down (floor).
 * interest = principal * rate_bp * days / (10,000 * 365)
 * @param {number} principal  0 .. 1,000,000,000,000
 * @param {number} rate_bp    0 .. 2,000 (basis points, 1 bp = 0.01%)
 * @param {number} days       0 .. 366
 * @returns {number}
 */
export function deposit_interest(principal, rate_bp, days) {
  const p = checkInt("principal", principal, 0, 1_000_000_000_000);
  const r = checkInt("rate_bp", rate_bp, 0, 2_000);
  const d = checkInt("days", days, 0, 366);
  // All operands are non-negative, so BigInt division truncates = floor.
  const result = (p * r * d) / (10_000n * 365n);
  return Number(result);
}

/**
 * Contract total with a flat 3% volume discount, rounded half up.
 * total = unit_price * qty * 97 / 100
 * @param {number} unit_price  0 .. 1,000,000,000,000
 * @param {number} qty         0 .. 1,000
 * @returns {number}
 */
export function contract_total(unit_price, qty) {
  const u = checkInt("unit_price", unit_price, 0, 1_000_000_000_000);
  const q = checkInt("qty", qty, 0, 1_000);
  const numerator = u * q * 97n;
  // Round half up for non-negative values: floor((x + 50) / 100).
  const result = (numerator + 50n) / 100n;
  return Number(result);
}
