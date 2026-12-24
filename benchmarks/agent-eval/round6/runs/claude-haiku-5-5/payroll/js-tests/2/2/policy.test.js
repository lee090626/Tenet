// node --test: every policy in POLICY.md, on random inputs.
import test from "node:test";
import assert from "node:assert/strict";
import * as pay from "./index.js";

const pick = (low, high) => low + Math.floor(Math.random() * (high - low + 1));
const work = () => {
  const hours = pick(0, 300);
  return [hours, pick(0, hours), pick(10000, 100000)];
};

test("policies hold on 100,000 random inputs", () => {
  for (let i = 0; i < 100000; i++) {
    const one = work();
    const advance = pick(0, 3000000);
    const at = JSON.stringify({ one, advance });
    const gross = pay.gross(...one);
    const deductions = pay.deductions(...one, advance);
    assert(deductions <= Math.floor(gross / 2), `policy 1: ${at}`);
    // Policy 2: tax never grows faster than the pay it is on.
    const other = pick(0, 1) ? work() : [one[0], one[1], pick(10000, one[2])];
    const [low, high] = pay.gross(...other) <= gross ? [other, one] : [one, other];
    const more = pay.gross(...high) - pay.gross(...low);
    assert(pay.tax(...high) <= pay.tax(...low) + more, `policy 2: ${JSON.stringify({ low, high })}`);
    assert.equal(pay.net_pay(...one, advance) + deductions, gross, `policy 3: ${at}`);
  }
});
