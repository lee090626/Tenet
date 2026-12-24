// node --test
import test from "node:test";
import assert from "node:assert/strict";
import * as shop from "./shop.js";

test("examples", () => {
  assert.equal(shop.member_off(9999, 3, 2), 1499);
  assert.equal(shop.coupon_off(20000, 1, 0, 1), 2000);
  assert.equal(shop.paid_goods(30000, 1, 1, 2), 26100);
  assert.equal(shop.order_total(30000, 1, 1, 2, 1), 31600);
  assert.equal(shop.commission(30000, 1, 1, 2), 2610);
  assert.equal(shop.points(30000, 1, 1, 2), 261);
  assert.equal(shop.refund(30000, 1, 1, 2, 8), 13050);
  assert.equal(shop.first_month(30000, 1, 1, 2, 1, 3), 10534);
  assert.equal(shop.late_fee(30000, 1, 1, 2, 1, 40), 474);
  assert.throws(() => shop.goods(-1, 1));
});
