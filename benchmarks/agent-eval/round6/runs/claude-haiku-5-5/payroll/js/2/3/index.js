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
  const overtime = Math.max(0, hours - 200);
  return hours * wage + Math.floor((overtime * wage) / 2);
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

/**
 * Deductions and advance with policy 1 applied: deductions are at most half
 * of gross; if they are more, advance_off, then union_fee, then insurance
 * give way, each going to 0 before the next one changes.
 * insurance and union_fee are 9% and 1% of gross with the old night pay
 * (half the wage); insurance is at least 30,000 and union_fee is at least
 * 15,000 when gross is above 0; advance_off is 50% of gross.
 */
function settle(hours, night, wage, advance) {
  const pay = gross(hours, night, wage);
  check(advance, 0, 3000000);
  const old = base_pay(hours, wage) + Math.floor((night * wage) / 2);
  let ins = Math.floor((old * 9) / 100);
  if (pay > 0 && ins < 30000) ins = 30000;
  let uni = Math.floor(old / 100);
  if (pay > 0 && uni < 15000) uni = 15000;
  const tx = tax(hours, night, wage);
  let adv = Math.min(advance, Math.floor((pay * 50) / 100));
  let excess = ins + uni + tx + adv - Math.floor(pay / 2);
  if (excess > 0) {
    let cut = Math.min(excess, adv);
    adv -= cut;
    excess -= cut;
    cut = Math.min(excess, uni);
    uni -= cut;
    excess -= cut;
    cut = Math.min(excess, ins);
    ins -= cut;
    excess -= cut;
  }
  return { pay, ins, uni, tx, adv };
}

/** insurance and union_fee take no advance, so they are settled at advance 0. */
export function insurance(hours, night, wage) {
  return settle(hours, night, wage, 0).ins;
}

export function union_fee(hours, night, wage) {
  return settle(hours, night, wage, 0).uni;
}

/**
 * Nothing up to 2,000,000; above it 5% of everything, 12% above 5,000,000,
 * and 20% above 10,000,000. Policy 2 caps the tax at each threshold passed:
 * tax at the threshold (5% at 2,000,000 is 0; 5% at 5,000,000 is 250,000;
 * 12% at 10,000,000 is 1,200,000) plus the part of gross above it.
 */
export function tax(hours, night, wage) {
  const pay = gross(hours, night, wage);
  if (pay <= 2000000) return 0;
  const rate = pay > 10000000 ? 20 : pay > 5000000 ? 12 : 5;
  let t = Math.min(Math.floor((pay * rate) / 100), pay - 2000000);
  if (pay > 5000000) t = Math.min(t, 250000 + (pay - 5000000));
  if (pay > 10000000) t = Math.min(t, 1200000 + (pay - 10000000));
  return t;
}

/** What is taken back of money paid in advance. */
export function advance_off(hours, night, wage, advance) {
  check(advance, 0, 3000000);
  return settle(hours, night, wage, advance).adv;
}

export function deductions(hours, night, wage, advance) {
  const s = settle(hours, night, wage, advance);
  return s.ins + s.uni + s.tx + s.adv;
}

export function net_pay(hours, night, wage, advance) {
  return gross(hours, night, wage) - deductions(hours, night, wage, advance);
}

export function employer_cost(hours, night, wage) {
  return gross(hours, night, wage) + insurance(hours, night, wage);
}
