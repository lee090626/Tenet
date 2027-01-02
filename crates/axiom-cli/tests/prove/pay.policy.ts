// The three policies of round 6 `payroll`.
import { deductions, gross, net_pay, tax } from "./pay.ts";

/** Deductions are never more than half of the gross pay, rounded down. */
export function at_most_half(hours: number, night: number, wage: number, advance: number): boolean {
  return deductions(hours, night, wage, advance) <= Math.floor(gross(hours, night, wage) / 2);
}

/** Tax never grows by more than the pay does. */
export function tax_grows_slowly(
  hours: number, night: number, wage: number,
  more_hours: number, more_night: number, more_wage: number,
): boolean {
  const more = gross(more_hours, more_night, more_wage) - gross(hours, night, wage);
  if (more < 0) return true;
  return tax(more_hours, more_night, more_wage) <= tax(hours, night, wage) + more;
}

/** Net pay and deductions are together exactly the gross pay. */
export function adds_up(hours: number, night: number, wage: number, advance: number): boolean {
  return net_pay(hours, night, wage, advance) + deductions(hours, night, wage, advance) === gross(hours, night, wage);
}
