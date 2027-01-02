// Round 6 `payroll` after its three requests (benchmarks/agent-eval/round6), as plain TypeScript.
function within(value: number, low: number, high: number): void {
  if (!Number.isInteger(value) || value < low || value > high) throw new RangeError(String(value));
}

function check(hours: number, night: number, wage: number): void {
  within(hours, 0, 300);
  within(night, 0, hours);
  within(wage, 10000, 100000);
}

export function base_pay(hours: number, wage: number): number {
  check(hours, 0, wage);
  return hours * wage + Math.floor((Math.max(hours - 200, 0) * wage) / 2);
}

export function night_pay(night: number, wage: number): number {
  check(300, night, wage);
  return night * wage;
}

export function gross(hours: number, night: number, wage: number): number {
  check(hours, night, wage);
  return base_pay(hours, wage) + night_pay(night, wage);
}

export function tax(hours: number, night: number, wage: number): number {
  const pay = gross(hours, night, wage);
  if (pay > 10000000) return Math.min(Math.floor(pay / 5), pay - 8800000);
  if (pay > 5000000) return Math.min(Math.floor((pay * 12) / 100), pay - 4750000);
  return pay > 2000000 ? Math.min(Math.floor(pay / 20), pay - 2000000) : 0;
}

// Night hours count at half for insurance and the union fee.
function counted(hours: number, night: number, wage: number): number {
  return base_pay(hours, wage) + Math.floor((night * wage) / 2);
}

export function insurance(hours: number, night: number, wage: number): number {
  const pay = gross(hours, night, wage);
  const share = Math.floor((counted(hours, night, wage) * 9) / 100);
  return Math.min(Math.max(share, pay > 0 ? 30000 : 0), Math.floor(pay / 2) - tax(hours, night, wage));
}

export function union_fee(hours: number, night: number, wage: number): number {
  const pay = gross(hours, night, wage);
  const share = Math.floor(counted(hours, night, wage) / 100);
  const room = Math.floor(pay / 2) - tax(hours, night, wage) - insurance(hours, night, wage);
  return Math.min(Math.max(share, pay > 0 ? 15000 : 0), room);
}

export function advance_off(hours: number, night: number, wage: number, advance: number): number {
  within(advance, 0, 3000000);
  const half = Math.floor(gross(hours, night, wage) / 2);
  const room = half - insurance(hours, night, wage) - tax(hours, night, wage) - union_fee(hours, night, wage);
  return Math.min(advance, half, room);
}

export function deductions(hours: number, night: number, wage: number, advance: number): number {
  return (
    insurance(hours, night, wage) +
    union_fee(hours, night, wage) +
    tax(hours, night, wage) +
    advance_off(hours, night, wage, advance)
  );
}

export function net_pay(hours: number, night: number, wage: number, advance: number): number {
  return gross(hours, night, wage) - deductions(hours, night, wage, advance);
}
