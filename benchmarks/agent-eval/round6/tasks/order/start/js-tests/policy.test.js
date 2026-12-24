// node --test: every policy in POLICY.md, on random orders.
import test from "node:test";
import assert from "node:assert/strict";
import * as orders from "./index.js";

const pick = (low, high) => low + Math.floor(Math.random() * (high - low + 1));
const actions = Object.keys(orders).filter((name) => typeof orders[name] === "function");

function sound({ stage, price, paid, refunded }, at) {
  assert(refunded >= 0 && refunded <= paid, `policy 1: ${at}`);
  if (stage === 0) assert.equal(paid, 0, `policy 2: ${at}`);
  else if (stage === 4) assert(paid === 0 || paid === price, `policy 2: ${at}`);
  else assert.equal(paid, price, `policy 2: ${at}`);
  assert(refunded === 0 || refunded >= 100, `policy 5: ${at}`);
  assert(refunded === 0 || stage >= 3, `policy 3: ${at}`);
}

test("policies hold after every action on 100,000 random orders", () => {
  for (let i = 0; i < 100000; i++) {
    const stage = pick(0, 4);
    const price = [pick(1, 200), pick(1, 9000), pick(1, 10000000)][pick(0, 2)];
    const paid = stage === 0 ? 0 : price;
    const refunded = stage >= 3 && paid >= 100 && pick(0, 1) ? pick(100, paid) : 0;
    const amount = [price, pick(0, price + 1), pick(0, 200)][pick(0, 2)];
    for (const name of actions) {
      const at = `${name}(${[stage, price, paid, refunded, amount]})`;
      let next;
      try {
        next = orders[name](stage, price, paid, refunded, amount);
      } catch {
        continue; // refused
      }
      assert.notEqual(stage, 4, `policy 4: ${at}`);
      sound(next, at);
    }
  }
});
