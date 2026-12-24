// node --test: every policy in POLICY.md, on random inputs.
import test from "node:test";
import assert from "node:assert/strict";
import * as deadlines from "./index.js";

const pick = (low, high) => low + Math.floor(Math.random() * (high - low + 1));
const now = Math.floor(Date.now() / 1000);
const calls = {
  coupon_price: () => [pick(0, 1000000), now + pick(-5, 5)],
  late_fee: () => [pick(0, 1000000), now - pick(-5, 40 * 86400)],
  total_due: () => [pick(0, 1000000), now - pick(-5, 40 * 86400)],
  trial_left: () => [now - pick(10, 40 * 86400)],
  trial_over: () => [now - pick(10, 40 * 86400)],
};

test("policy 1: the late fee is at most a fifth, on 100,000 random inputs", () => {
  for (let i = 0; i < 100000; i++) {
    const [amount, due] = calls.late_fee();
    assert(deadlines.late_fee(amount, due) <= Math.floor(amount / 5), `policy 1: ${amount}, ${due}`);
  }
});

test("policy 2: one call reads the clock once", () => {
  const RealDate = globalThis.Date;
  let reads = 0;
  globalThis.Date = class extends RealDate {
    constructor(...args) {
      if (args.length) super(...args);
      else { super(); reads++; }
    }
    static now() { reads++; return RealDate.now(); }
  };
  try {
    for (const [name, inputs] of Object.entries(calls)) {
      for (let i = 0; i < 1000; i++) {
        reads = 0;
        const args = inputs();
        deadlines[name](...args);
        assert(reads <= 1, `policy 2: ${name}(${args}) read the clock ${reads} times`);
      }
    }
  } finally {
    globalThis.Date = RealDate;
  }
});
