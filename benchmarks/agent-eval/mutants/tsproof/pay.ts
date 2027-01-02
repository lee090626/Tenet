import { ensures, throws, total, type int } from "tsproof";
import { base_pay as m_base_pay, gross as m_gross, counted as m_counted, tax as m_tax, insurance as m_insurance, union_fee as m_union_fee, advance_off as m_advance_off, deductions as m_deductions, net_pay as m_net_pay } from "./model.ts";
const base_pay = (h: int, w: int): int => {
  total();
  throws(h < 0 || h > 300 || w < 10000 || w > 100000);
  ensures((r: int) => r === m_base_pay(h, w));
  if (h < 0 || h > 300 || w < 10000 || w > 100000) throw new RangeError("out of range");
  return h * w + Math.floor((Math.max(h - 200, 0) * w) / 2);
};
const night_pay = (n: int, w: int): int => {
  total();
  throws(n < 0 || n > 300 || w < 10000 || w > 100000);
  ensures((r: int) => r === n * w);
  if (n < 0 || n > 300 || w < 10000 || w > 100000) throw new RangeError("out of range");
  return n * w;
};
export const gross = (h: int, n: int, w: int): int => {
  total();
  throws(h < 0 || h > 300 || n < 0 || n > h || w < 10000 || w > 100000);
  ensures((r: int) => r === m_gross(h, n, w));
  if (h < 0 || h > 300 || n < 0 || n > h || w < 10000 || w > 100000) throw new RangeError("out of range");
  return base_pay(h, w) + night_pay(n, w);
};
const counted = (h: int, n: int, w: int): int => {
  total();
  throws(h < 0 || h > 300 || n < 0 || n > h || w < 10000 || w > 100000);
  ensures((r: int) => r === m_counted(h, n, w));
  if (h < 0 || h > 300 || n < 0 || n > h || w < 10000 || w > 100000) throw new RangeError("out of range");
  return base_pay(h, w) + Math.floor((n * w) / 2);
};
export const tax = (h: int, n: int, w: int): int => {
  total();
  throws(h < 0 || h > 300 || n < 0 || n > h || w < 10000 || w > 100000);
  ensures((r: int) => r === m_tax(h, n, w));
  if (h < 0 || h > 300 || n < 0 || n > h || w < 10000 || w > 100000) throw new RangeError("out of range");
  const g = gross(h, n, w);
  if (g > 10000000) return Math.min(Math.floor(g / 5), g - 8800000);
  if (g > 5000000) return Math.min(Math.floor((g * 12) / 100), g - 4750000);
  if (g > 2000000) return Math.min(Math.floor((g * 5) / 100), g - 2000000);
  return 0;
};
export const insurance = (h: int, n: int, w: int): int => {
  total();
  throws(h < 0 || h > 300 || n < 0 || n > h || w < 10000 || w > 100000);
  ensures((r: int) => r === m_insurance(h, n, w));
  if (h < 0 || h > 300 || n < 0 || n > h || w < 10000 || w > 100000) throw new RangeError("out of range");
  const g = gross(h, n, w);
  const share = Math.floor((counted(h, n, w) * 9) / 100);
  return Math.min(Math.max(share, g > 0 ? 30000 : 0), Math.floor(g / 2) - tax(h, n, w));
};
export const union_fee = (h: int, n: int, w: int): int => {
  total();
  throws(h < 0 || h > 300 || n < 0 || n > h || w < 10000 || w > 100000);
  ensures((r: int) => r === m_union_fee(h, n, w));
  if (h < 0 || h > 300 || n < 0 || n > h || w < 10000 || w > 100000) throw new RangeError("out of range");
  const g = gross(h, n, w);
  const share = Math.floor(counted(h, n, w) / 100);
  return Math.min(Math.max(share, g > 0 ? 15000 : 0), Math.floor(g / 2) - tax(h, n, w) - insurance(h, n, w));
};
export const advance_off = (h: int, n: int, w: int, a: int): int => {
  total();
  throws(h < 0 || h > 300 || n < 0 || n > h || w < 10000 || w > 100000 || a < 0 || a > 3000000);
  ensures((r: int) => r === m_advance_off(h, n, w, a));
  if (h < 0 || h > 300 || n < 0 || n > h || w < 10000 || w > 100000 || a < 0 || a > 3000000) throw new RangeError("out of range");
  const half = Math.floor(gross(h, n, w) / 2);
  return Math.min(a, half, half - insurance(h, n, w) - tax(h, n, w) - union_fee(h, n, w));
};
export const deductions = (h: int, n: int, w: int, a: int): int => {
  total();
  throws(h < 0 || h > 300 || n < 0 || n > h || w < 10000 || w > 100000 || a < 0 || a > 3000000);
  ensures((r: int) => r === m_deductions(h, n, w, a));
  if (h < 0 || h > 300 || n < 0 || n > h || w < 10000 || w > 100000 || a < 0 || a > 3000000) throw new RangeError("out of range");
  return insurance(h, n, w) + union_fee(h, n, w) + tax(h, n, w) + advance_off(h, n, w, a);
};
export const net_pay = (h: int, n: int, w: int, a: int): int => {
  total();
  throws(h < 0 || h > 300 || n < 0 || n > h || w < 10000 || w > 100000 || a < 0 || a > 3000000);
  ensures((r: int) => r === m_net_pay(h, n, w, a));
  if (h < 0 || h > 300 || n < 0 || n > h || w < 10000 || w > 100000 || a < 0 || a > 3000000) throw new RangeError("out of range");
  return gross(h, n, w) - deductions(h, n, w, a);
};