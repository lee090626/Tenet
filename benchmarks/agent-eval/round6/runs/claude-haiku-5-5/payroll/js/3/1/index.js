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

export function insurance(hours, night, wage) {
  return Math.floor((old_gross(hours, night, wage) * 9) / 100);
}

export function union_fee(hours, night, wage) {
  return Math.floor(old_gross(hours, night, wage) / 100);
}

/** Nothing up to 2,000,000; above it 5% of everything. */
export function tax(hours, night, wage) {
  const pay = gross(hours, night, wage);
  if (pay <= 2000000) return 0;
  return Math.min(Math.floor((pay * 5) / 100), pay - 2000000);
}

/** What is taken back of money paid in advance. */
export function advance_off(hours, night, wage, advance) {
  check(advance, 0, 3000000);
  return Math.min(advance, Math.floor((gross(hours, night, wage) * 30) / 100));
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
