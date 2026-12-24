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

const OVERTIME_FROM = 200;

/** Hours plus half the wage for each hour above 200, rounded down once. */
export function base_pay(hours, wage) {
  checkWork(hours, 0, wage);
  const over = Math.max(0, hours - OVERTIME_FROM);
  return hours * wage + Math.floor((over * wage) / 2);
}

/** Extra pay for night hours: the full hourly wage for each. */
export function night_pay(night, wage) {
  check(night, 0, 300);
  check(wage, 10000, 100000);
  return night * wage;
}

export function gross(hours, night, wage) {
  checkWork(hours, night, wage);
  return base_pay(hours, wage) + night_pay(night, wage);
}

/** Gross with the old night pay (half the wage per night hour). Basis for insurance and union_fee. */
function gross_old_night(hours, night, wage) {
  checkWork(hours, night, wage);
  return base_pay(hours, wage) + Math.floor((night * wage) / 2);
}

/** Lowest insurance when gross is above 0. */
const MIN_INSURANCE = 30000;

/** Lowest union fee when gross is above 0. */
const MIN_UNION = 15000;

/** Largest share of gross that advance_off may take. */
const MAX_ADVANCE_OFF_PERCENT = 50;

/**
 * Deductions with the advance taken, after policy 1: advance_off goes down first,
 * then union_fee, then insurance, until deductions are at most half of gross.
 */
function deduction_parts(hours, night, wage, advance) {
  check(advance, 0, 3000000);
  const pay = gross(hours, night, wage);
  const old = gross_old_night(hours, night, wage);
  let insurance_fee = Math.floor((old * 9) / 100);
  if (pay > 0) insurance_fee = Math.max(MIN_INSURANCE, insurance_fee);
  let union = Math.floor((old * 1) / 100);
  if (pay > 0) union = Math.max(MIN_UNION, union);
  const taxed = tax(hours, night, wage);
  let off = Math.min(advance, Math.floor((pay * MAX_ADVANCE_OFF_PERCENT) / 100));
  let excess = Math.max(0, insurance_fee + union + taxed + off - Math.floor(pay / 2));
  const fromOff = Math.min(off, excess);
  off -= fromOff;
  excess -= fromOff;
  const fromUnion = Math.min(union, excess);
  union -= fromUnion;
  excess -= fromUnion;
  insurance_fee -= Math.min(insurance_fee, excess);
  return { insurance: insurance_fee, union, tax: taxed, advance_off: off };
}

/** Insurance when no advance is taken (the function takes no advance). */
export function insurance(hours, night, wage) {
  return deduction_parts(hours, night, wage, 0).insurance;
}

/** Union fee when no advance is taken (the function takes no advance). */
export function union_fee(hours, night, wage) {
  return deduction_parts(hours, night, wage, 0).union;
}

/** Tax rate bands: above each amount, the percent applies to all of gross. */
const TAX_BANDS = [
  [2000000, 5],
  [5000000, 12],
  [10000000, 20],
];

/** Tax on pay before the policy 2 cap: the rate of the highest band pay is above, on all of pay. */
function tax_uncapped(pay) {
  let percent = 0;
  for (const [above, rate] of TAX_BANDS) if (pay > above) percent = rate;
  return Math.floor((pay * percent) / 100);
}

/** Policy 2: above each band amount, never more than the tax at that amount plus the part of gross above it. */
export function tax(hours, night, wage) {
  const pay = gross(hours, night, wage);
  let limit = tax_uncapped(pay);
  for (const [above] of TAX_BANDS) {
    if (pay > above) limit = Math.min(limit, tax_uncapped(above) + pay - above);
  }
  return limit;
}

/** What is taken back of money paid in advance. */
export function advance_off(hours, night, wage, advance) {
  return deduction_parts(hours, night, wage, advance).advance_off;
}

export function deductions(hours, night, wage, advance) {
  const parts = deduction_parts(hours, night, wage, advance);
  return parts.insurance + parts.union + parts.tax + parts.advance_off;
}

export function net_pay(hours, night, wage, advance) {
  return gross(hours, night, wage) - deductions(hours, night, wage, advance);
}

export function employer_cost(hours, night, wage) {
  return gross(hours, night, wage) + insurance(hours, night, wage);
}
