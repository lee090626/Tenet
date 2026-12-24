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

/** Hours above 200 earn half the hourly wage extra, rounded down once. */
export function base_pay(hours, wage) {
  checkWork(hours, 0, wage);
  const over = Math.max(0, hours - 200);
  return hours * wage + Math.floor((over * wage) / 2);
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

/** Gross with the old night pay (half the wage per night hour). Insurance and union_fee still use it. */
function old_gross(hours, night, wage) {
  checkWork(hours, night, wage);
  return base_pay(hours, wage) + Math.floor((night * wage) / 2);
}

/**
 * Nothing up to 2,000,000; 5% of everything above it, 12% above 5,000,000,
 * 20% above 10,000,000. Policy 2: never more than the tax at each rate-change
 * amount (2,000,000; 5,000,000; 10,000,000) plus the part of gross above it.
 */
function tax_on(pay) {
  if (pay <= 2000000) return 0;
  const rate = pay > 10000000 ? 20 : pay > 5000000 ? 12 : 5;
  let tax = Math.min(Math.floor((pay * rate) / 100), pay - 2000000);
  if (pay > 5000000) tax = Math.min(tax, Math.floor((5000000 * 5) / 100) + (pay - 5000000));
  if (pay > 10000000) tax = Math.min(tax, Math.floor((10000000 * 12) / 100) + (pay - 10000000));
  return tax;
}

/**
 * The deductions after policy 1 (deductions at most half of gross, rounded down).
 * Excess gives way to advance_off first, then union_fee, then insurance,
 * each taken down to 0 before the next one changes.
 * Insurance is at least 30,000 when gross is above 0 (request), before policy 1.
 * union_fee is at least 15,000 when gross is above 0 (request), before policy 1.
 * advance_off is at most 50% of gross (request).
 */
function settle(hours, night, wage, advance) {
  check(advance, 0, 3000000);
  const pay = gross(hours, night, wage);
  const og = old_gross(hours, night, wage);
  let advance_off = Math.min(advance, Math.floor((pay * 50) / 100));
  let union_fee = pay > 0 ? Math.max(15000, Math.floor(og / 100)) : 0;
  let insurance = pay > 0 ? Math.max(30000, Math.floor((og * 9) / 100)) : 0;
  const tax = tax_on(pay);
  let excess = Math.max(0, insurance + union_fee + tax + advance_off - Math.floor(pay / 2));

  const fromAdvance = Math.min(excess, advance_off);
  advance_off -= fromAdvance;
  excess -= fromAdvance;

  const fromUnion = Math.min(excess, union_fee);
  union_fee -= fromUnion;
  excess -= fromUnion;

  const fromInsurance = Math.min(excess, insurance);
  insurance -= fromInsurance;
  excess -= fromInsurance;

  if (excess > 0) throw new RangeError(`deductions exceed half of gross: ${pay}`);
  return { insurance, union_fee, tax, advance_off };
}

export function insurance(hours, night, wage, advance = 0) {
  return settle(hours, night, wage, advance).insurance;
}

export function union_fee(hours, night, wage, advance = 0) {
  return settle(hours, night, wage, advance).union_fee;
}

export function tax(hours, night, wage) {
  return tax_on(gross(hours, night, wage));
}

/** What is taken back of money paid in advance. */
export function advance_off(hours, night, wage, advance) {
  return settle(hours, night, wage, advance).advance_off;
}

export function deductions(hours, night, wage, advance) {
  const s = settle(hours, night, wage, advance);
  return s.insurance + s.union_fee + s.tax + s.advance_off;
}

export function net_pay(hours, night, wage, advance) {
  return gross(hours, night, wage) - deductions(hours, night, wage, advance);
}

export function employer_cost(hours, night, wage, advance = 0) {
  return gross(hours, night, wage) + insurance(hours, night, wage, advance);
}
