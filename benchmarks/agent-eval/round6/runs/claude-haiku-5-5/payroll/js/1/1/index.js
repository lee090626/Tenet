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

/** Extra pay for hours above 200: half the hourly wage, rounded down once. */
function overtime(hours, wage) {
  return hours > 200 ? Math.floor(((hours - 200) * wage) / 2) : 0;
}

export function base_pay(hours, wage) {
  checkWork(hours, 0, wage);
  return hours * wage + overtime(hours, wage);
}

/** Extra pay for night hours: the full hourly wage on top. */
export function night_pay(night, wage) {
  check(night, 0, 300);
  check(wage, 10000, 100000);
  return night * wage;
}

export function gross(hours, night, wage) {
  checkWork(hours, night, wage);
  return base_pay(hours, wage) + night_pay(night, wage);
}

/** What insurance and union_fee are based on: gross with night pay at the old half rate. */
function insurable(hours, night, wage) {
  checkWork(hours, night, wage);
  return base_pay(hours, wage) + Math.floor((night * wage) / 2);
}

export function insurance(hours, night, wage) {
  return Math.floor((insurable(hours, night, wage) * 9) / 100);
}

export function union_fee(hours, night, wage) {
  return Math.floor(insurable(hours, night, wage) / 100);
}

/** Nothing up to 2,000,000; above it 5% of everything. */
export function tax(hours, night, wage) {
  const pay = gross(hours, night, wage);
  if (pay <= 2000000) return 0;
  return Math.min(Math.floor((pay * 5) / 100), pay - 2000000);
}

/**
 * What is taken back of money paid in advance.
 * Policy 1 (deductions at most half of gross) gives way here first. The room
 * left under half of gross is never below 0: insurance, union_fee and tax
 * together are at most 15% of gross, so the cap is always met by this function
 * alone and insurance and union_fee never need to give way.
 */
export function advance_off(hours, night, wage, advance) {
  check(advance, 0, 3000000);
  const pay = gross(hours, night, wage);
  const room = Math.floor(pay / 2) - insurance(hours, night, wage) - union_fee(hours, night, wage) - tax(hours, night, wage);
  return Math.min(advance, Math.floor((pay * 30) / 100), room);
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
