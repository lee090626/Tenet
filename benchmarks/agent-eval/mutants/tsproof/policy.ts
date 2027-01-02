import { ensures, requires, total, type int } from "tsproof";
import { deductions, gross, net_pay, tax } from "./model.ts";
export const policy_1 = (h: int, n: int, w: int, a: int): boolean => {
  total();
  requires(0 <= h && h <= 300 && 0 <= n && n <= h && 10000 <= w && w <= 100000 && 0 <= a && a <= 3000000);
  ensures((r: boolean) => r === true && (deductions(h, n, w, a) <= Math.floor(gross(h, n, w) / 2)));
  return true;
};
export const policy_2 = (h: int, n: int, w: int, h2: int, n2: int, w2: int): boolean => {
  total();
  requires(0 <= h && h <= 300 && 0 <= n && n <= h && 10000 <= w && w <= 100000);
  requires(0 <= h2 && h2 <= 300 && 0 <= n2 && n2 <= h2 && 10000 <= w2 && w2 <= 100000);
  ensures((r: boolean) => r === true && (gross(h2, n2, w2) < gross(h, n, w) || tax(h2, n2, w2) <= tax(h, n, w) + gross(h2, n2, w2) - gross(h, n, w)));
  return true;
};
export const policy_3 = (h: int, n: int, w: int, a: int): boolean => {
  total();
  requires(0 <= h && h <= 300 && 0 <= n && n <= h && 10000 <= w && w <= 100000 && 0 <= a && a <= 3000000);
  ensures((r: boolean) => r === true && (net_pay(h, n, w, a) + deductions(h, n, w, a) === gross(h, n, w)));
  return true;
};
