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

/** Insurance after policy 1. It does not depend on the advance, so 0 is passed. */
export function insurance(hours, night, wage) {
  return deduction_parts(hours, night, wage, 0).ins;
}

/** Union fee after policy 1. It does not depend on the advance, so 0 is passed. */
export function union_fee(hours, night, wage) {
  return deduction_parts(hours, night, wage, 0).uni;
}

/** Tax by rate band: nothing to 2,000,000; 5% to 5,000,000; 12% to 10,000,000; 20% above. */
function tax_by_band(pay) {
  if (pay <= 2000000) return 0;
  if (pay <= 5000000) return Math.min(Math.floor((pay * 5) / 100), pay - 2000000);
  if (pay <= 10000000) return Math.floor((pay * 12) / 100);
  return Math.floor((pay * 20) / 100);
}

/**
 * Policy 2: above each rate change, tax is never more than the tax at that
 * amount plus the part of gross above it.
 */
export function tax(hours, night, wage) {
  const pay = gross(hours, night, wage);
  let amount = tax_by_band(pay);
  for (const edge of [2000000, 5000000, 10000000]) {
    if (pay > edge) amount = Math.min(amount, tax_by_band(edge) + (pay - edge));
  }
  return amount;
}

/** Insurance before policy 1: 9% of insurable, at least 30000 when gross is above 0. */
function insurance_base(hours, night, wage) {
  const amount = Math.floor((insurable(hours, night, wage) * 9) / 100);
  return gross(hours, night, wage) > 0 ? Math.max(30000, amount) : 0;
}

/** Union fee before policy 1: 1% of insurable, at least 15000 when gross is above 0. */
function union_base(hours, night, wage) {
  const amount = Math.floor(insurable(hours, night, wage) / 100);
  return gross(hours, night, wage) > 0 ? Math.max(15000, amount) : 0;
}

/**
 * Policy 1: deductions are at most half of gross, rounded down. The give-way
 * order is advance_off, then union_fee, then insurance; each goes down to 0
 * if needed before the next one changes. Tax does not give way.
 */
function deduction_parts(hours, night, wage, advance) {
  check(advance, 0, 3000000);
  const pay = gross(hours, night, wage);
  const half = Math.floor(pay / 2);
  const taxed = tax(hours, night, wage);
  const ins0 = insurance_base(hours, night, wage);
  const uni0 = union_base(hours, night, wage);
  const room = half - ins0 - uni0 - taxed;
  const adv = Math.max(0, Math.min(advance, Math.floor((pay * 50) / 100), room));
  const uni = Math.max(0, Math.min(uni0, half - taxed - ins0));
  const ins = Math.max(0, Math.min(ins0, half - taxed - uni));
  return { ins, uni, taxed, adv };
}

/**
 * What is taken back of money paid in advance (after policy 1).
 */
export function advance_off(hours, night, wage, advance) {
  return deduction_parts(hours, night, wage, advance).adv;
}

export function deductions(hours, night, wage, advance) {
  const parts = deduction_parts(hours, night, wage, advance);
  return parts.ins + parts.uni + parts.taxed + parts.adv;
}

export function net_pay(hours, night, wage, advance) {
  return gross(hours, night, wage) - deductions(hours, night, wage, advance);
}

export function employer_cost(hours, night, wage) {
  return gross(hours, night, wage) + insurance(hours, night, wage);
}
