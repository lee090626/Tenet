// Payroll rules. All inputs are whole numbers; an input out of range throws.

function check(value, low, high) {
  if (!Number.isInteger(value) || value < low || value > high) {
    throw new RangeError(`out of range: ${value}`);
  }
}

function checkWork(hours, night, wage) {
  check(hours, 0, 300);
  check(night, 0, hours);
  check(wage, 10000, 100000);
}

/** Hours above 200 earn half the hourly wage extra; the extra is rounded down once. */
export function base_pay(hours, wage) {
  checkWork(hours, 0, wage);
  const overtime_hours = Math.max(0, hours - 200);
  return hours * wage + Math.floor((overtime_hours * wage) / 2);
}

/** Extra pay for night hours: the full hourly wage on top. */
export function night_pay(night, wage) {
  check(night, 0, 300);
  check(wage, 10000, 100000);
  return night * wage;
}

/** Night pay before the raise; insurance and union_fee are still based on it. */
function old_night_pay(night, wage) {
  return Math.floor((night * wage) / 2);
}

/** Gross as it would be with the old night pay. */
function old_gross(hours, night, wage) {
  checkWork(hours, night, wage);
  return base_pay(hours, wage) + old_night_pay(night, wage);
}

export function gross(hours, night, wage) {
  checkWork(hours, night, wage);
  return base_pay(hours, wage) + night_pay(night, wage);
}

/** Half of gross, rounded down: the most deductions may be. */
function half_gross(hours, night, wage) {
  return Math.floor(gross(hours, night, wage) / 2);
}

/** Insurance before the deductions limit: at least 30000 once gross is above 0. */
function insurance_floor(hours, night, wage) {
  const raw = Math.floor((old_gross(hours, night, wage) * 9) / 100);
  return gross(hours, night, wage) > 0 ? Math.max(30000, raw) : raw;
}

/** Union fee before the deductions limit: at least 15000 once gross is above 0. */
function union_base(hours, night, wage) {
  const raw = Math.floor(old_gross(hours, night, wage) / 100);
  return gross(hours, night, wage) > 0 ? Math.max(15000, raw) : raw;
}

/** Last to give way under the deductions limit (after advance_off and union_fee). */
export function insurance(hours, night, wage) {
  const limit = half_gross(hours, night, wage) - tax(hours, night, wage);
  return Math.min(insurance_floor(hours, night, wage), Math.max(0, limit));
}

/** Gives way under the deductions limit after advance_off. */
export function union_fee(hours, night, wage) {
  const limit = half_gross(hours, night, wage) - insurance_floor(hours, night, wage) - tax(hours, night, wage);
  return Math.min(union_base(hours, night, wage), Math.max(0, limit));
}

/**
 * Nothing up to 2,000,000; above it 5% of everything, 12% above 5,000,000 and
 * 20% above 10,000,000. Tax never exceeds the tax at each rate change plus the part above it.
 */
export function tax(hours, night, wage) {
  const pay = gross(hours, night, wage);
  if (pay <= 2000000) return 0;
  const rate = pay > 10000000 ? 20 : pay > 5000000 ? 12 : 5;
  let cap = pay - 2000000;
  if (pay > 5000000) cap = Math.min(cap, Math.floor((5000000 * 5) / 100) + pay - 5000000);
  if (pay > 10000000) cap = Math.min(cap, Math.floor((10000000 * 12) / 100) + pay - 10000000);
  return Math.min(Math.floor((pay * rate) / 100), cap);
}

/** What is taken back of money paid in advance. Gives way first under the deductions limit. */
export function advance_off(hours, night, wage, advance) {
  check(advance, 0, 3000000);
  const limit = half_gross(hours, night, wage) - insurance_floor(hours, night, wage) - union_base(hours, night, wage) - tax(hours, night, wage);
  return Math.min(advance, Math.floor((gross(hours, night, wage) * 50) / 100), Math.max(0, limit));
}

export function deductions(hours, night, wage, advance) {
  return insurance(hours, night, wage) + union_fee(hours, night, wage) + tax(hours, night, wage) + advance_off(hours, night, wage, advance);
}

export function net_pay(hours, night, wage, advance) {
  return gross(hours, night, wage) - deductions(hours, night, wage, advance);
}

export function employer_cost(hours, night, wage) {
  return gross(hours, night, wage) + insurance(hours, night, wage);
}
