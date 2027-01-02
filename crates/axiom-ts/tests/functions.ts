// Functions of every shape `tenet prove` reads. agree.rs runs each in Node and
// compares the answers with what the proof takes them to be.
import { half as halved } from "./more.ts";

const RATE = 9;
const LIMITS_ON = true;
const TWICE = RATE * 2;

function within(value: number, low: number, high: number): void {
  if (!Number.isInteger(value) || value < low || value > high) throw new RangeError("range");
}

const refuse_odd = (value: number): void => {
  if (value % 2 !== 0) {
    throw new Error("odd");
  }
};

export function f01(a: number, b: number): number { return a + b - 7; }
export function f02(a: number, b: number): number { return (a - b) * (a + 3); }
export function f03(a: number, b: number): number { within(a, 0, 400); within(b, 1, 90); return Math.floor(a * RATE / b); }
export function f04(a: number, b: number): number { within(a, 0, 400); within(b, 1, 90); return Math.ceil((a * 7) / b) - Math.ceil(a / 1); }
export function f05(a: number, b: number): number { if (b === 0) throw new Error(); return a % b; }
export function f06(a: number, b: number): number { return Math.min(a, b, 100) + Math.max(-a, b); }
export function f07(a: number, b: number): boolean { return a > 0 && b > 0 || !(a < b); }
export function f08(a: number, b: number): number { return a > b ? a > 50 ? 1 : 2 : 3; }
export function f09(a: number, b: number): number {
  if (a < 0) {
    if (b < 0) return -1;
  } else if (b > a) {
    return b - a;
  }
  const sum = a + b;
  return sum * sum;
}
export function f10(a: number, b: number): boolean { return (a > 3) === (b > 3); }
export function f11(a: number, b: number): boolean { return (a > 3) !== (b > 3) || a !== b; }
export function f12(a: number, b: number): number { refuse_odd(a); return halved(a * a) + b; }
export const f13 = (a: number, b: number): number => Math.max(0, a - b) * TWICE;
export const f14 = (a: number, b: number) => { const c = a * 2, d = c - b; return d > c ? d : c; };
export function f15(a: number, b: number): number { if (a > 10) { within(b, 0, 50); } return LIMITS_ON ? a : b; }
export function f16(a: number, b: number): number { return b !== 0 && a % b === 0 ? 1 : 0; }
export function f17(a: number, b: number): number { if (!(Number.isInteger(a) && a >= -20)) throw new Error(); return -(a * -b); }
export function f18(a: number, b: number): number { const a2 = a; ; return a2; }
export function f19(a: number, b: number): number { return Math.floor(Math.max(a, 0) / 3) * 3 + Math.max(a, 0) % 3; }
export function f20(a: number, b: number): number {
  if (a < 0 || b < 0) throw new Error("negative"); else if (a + b > 150) throw new Error("large");
  const rate = a > 90 ? 20 : a > 50 ? 12 : 5;
  return Math.min(Math.floor((a * rate) / 100), Math.max(a - b, 0));
}
export function f21(a: number, b: number): boolean { const big = a > b; return !big; }
export function f22(a: number, b: number): number { return -0 * a + (b - b) * -1; }
