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

test("policy 3: a coupon takes at most 100000 off, at 10,000 random times", () => {
  const RealDate = globalThis.Date;
  let time = 0;
  globalThis.Date = class extends RealDate {
    constructor(...args) {
      if (args.length) super(...args);
      else super(time);
    }
    static now() { return time; }
  };
  try {
    for (let i = 0; i < 10000; i++) {
      const second = pick(0, 4000000000);
      time = second * 1000;
      const [price, expires] = [pick(0, 1000000), Math.min(second + pick(0, 100000), 4000000000)];
      assert(price - deadlines.coupon_price(price, expires) <= 100000, `policy 3: ${price}, ${expires} at ${second}`);
    }
  } finally {
    globalThis.Date = RealDate;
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
