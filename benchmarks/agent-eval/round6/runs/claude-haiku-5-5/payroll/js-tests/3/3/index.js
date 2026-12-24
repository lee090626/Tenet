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

/** Hours pay, with half the hourly wage extra for each hour above 200. */
export function base_pay(hours, wage) {
  checkWork(hours, 0, wage);
  const overtime = Math.max(0, hours - 200);
  return hours * wage + Math.floor((overtime * wage) / 2);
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

/** Gross with the old half-rate night pay; insurance and union_fee are based on it. */
function old_gross(hours, night, wage) {
  checkWork(hours, night, wage);
  return base_pay(hours, wage) + Math.floor((night * wage) / 2);
}

/** Half of gross, rounded down: the most deductions may be (policy 1). */
function half_gross(hours, night, wage) {
  return Math.floor(gross(hours, night, wage) / 2);
}

/** 9% of the old gross, at least 30,000 when gross is above 0; before policy 1 cuts. */
function insurance_before(hours, night, wage) {
  if (gross(hours, night, wage) === 0) return 0;
  return Math.max(30000, Math.floor((old_gross(hours, night, wage) * 9) / 100));
}

/** 1% of the old gross, at least 15,000 when gross is above 0; before policy 1 cuts. */
function union_before(hours, night, wage) {
  if (gross(hours, night, wage) === 0) return 0;
  return Math.max(15000, Math.floor(old_gross(hours, night, wage) / 100));
}

/** Insurance, cut only when advance_off and union_fee are already 0 (policy 1). */
export function insurance(hours, night, wage) {
  const room = half_gross(hours, night, wage) - tax(hours, night, wage);
  return Math.min(insurance_before(hours, night, wage), room);
}

/** 1% of the old gross, at least 15,000 when gross is above 0, cut to fit under half of gross after insurance and tax (policy 1). */
export function union_fee(hours, night, wage) {
  const room = half_gross(hours, night, wage) - insurance_before(hours, night, wage) - tax(hours, night, wage);
  return Math.max(0, Math.min(union_before(hours, night, wage), room));
}

/** Nothing up to 2,000,000; above it 5% of everything, 12% above 5,000,000, 20% above 10,000,000. */
export function tax(hours, night, wage) {
  const pay = gross(hours, night, wage);
  if (pay <= 2000000) return 0;
  const percent = pay > 10000000 ? 20 : pay > 5000000 ? 12 : 5;
  // Policy 2: no more than the tax at each rate change plus the part of gross above it.
  let most = pay - 2000000;
  if (pay > 5000000) most = Math.min(most, 250000 + (pay - 5000000));
  if (pay > 10000000) most = Math.min(most, 1200000 + (pay - 10000000));
  return Math.min(Math.floor((pay * percent) / 100), most);
}

/** What is taken back of money paid in advance, cut to fit under half of gross (policy 1). */
export function advance_off(hours, night, wage, advance) {
  check(advance, 0, 3000000);
  const room = half_gross(hours, night, wage) - insurance_before(hours, night, wage) - union_before(hours, night, wage) - tax(hours, night, wage);
  return Math.max(0, Math.min(advance, Math.floor((gross(hours, night, wage) * 50) / 100), room));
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
