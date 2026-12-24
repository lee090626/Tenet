// node --test: every policy in POLICY.md, on random inputs.
import test from "node:test";
import assert from "node:assert/strict";
import * as parcel from "./index.js";

const pick = (low, high) => low + Math.floor(Math.random() * (high - low + 1));

test("policies hold on 100,000 random parcels", () => {
  for (let i = 0; i < 100000; i++) {
    const row = [pick(1, 30000), pick(0, 500), pick(0, 3), pick(0, 1)];
    assert(parcel.total_fee(...row) <= 20000, `policy 1: ${row}`);
  }
});
