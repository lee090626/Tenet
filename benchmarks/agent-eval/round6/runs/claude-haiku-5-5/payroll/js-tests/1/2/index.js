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

export function base_pay(hours, wage) {
  checkWork(hours, 0, wage);
  return hours * wage;
}

/** Extra pay for night hours: the full hourly wage for each night hour. */
export function night_pay(night, wage) {
  check(night, 0, 300);
  check(wage, 10000, 100000);
  return night * wage;
}

export function gross(hours, night, wage) {
  checkWork(hours, night, wage);
  return base_pay(hours, wage) + night_pay(night, wage);
}

/** Night pay as it was before the raise: half the hourly wage for each night hour. */
function old_night_pay(night, wage) {
  return Math.floor((night * wage) / 2);
}

/** 9% of the gross that the old night pay would give. */
export function insurance(hours, night, wage) {
  checkWork(hours, night, wage);
  const old_gross = base_pay(hours, wage) + old_night_pay(night, wage);
  return Math.floor((old_gross * 9) / 100);
}

/** Nothing up to 2,000,000; above it 5% of everything, or 12% above 5,000,000. */
function tax_on(pay) {
  if (pay <= 2000000) return 0;
  const percent = pay > 5000000 ? 12 : 5;
  return Math.min(Math.floor((pay * percent) / 100), pay - 2000000);
}

/** Policy 2: above 5,000,000 the tax may not grow faster than the pay above it. */
export function tax(hours, night, wage) {
  const pay = gross(hours, night, wage);
  if (pay > 5000000) return Math.min(tax_on(pay), tax_on(5000000) + (pay - 5000000));
  return tax_on(pay);
}

/** What is taken back of money paid in advance. Policy 1 (deductions at most half of gross) gives way here. */
export function advance_off(hours, night, wage, advance) {
  check(advance, 0, 3000000);
  const pay = gross(hours, night, wage);
  const room = Math.floor(pay / 2) - insurance(hours, night, wage) - tax(hours, night, wage);
  return Math.min(advance, Math.floor((pay * 30) / 100), room);
}

export function deductions(hours, night, wage, advance) {
  return insurance(hours, night, wage) + tax(hours, night, wage) + advance_off(hours, night, wage, advance);
}

export function net_pay(hours, night, wage, advance) {
  return gross(hours, night, wage) - deductions(hours, night, wage, advance);
}

export function employer_cost(hours, night, wage) {
  return gross(hours, night, wage) + insurance(hours, night, wage);
}
