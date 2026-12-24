// node --test: every policy in POLICY.md, on random orders.
import test from "node:test";
import assert from "node:assert/strict";
import * as shop from "./shop.js";

const TIERS = 2; // tiers 0 to 2
const COUPONS = 2; // coupons 0 to 2
const pick = (low, high) => low + Math.floor(Math.random() * (high - low + 1));

test("policies hold on 100,000 random orders", () => {
  for (let i = 0; i < 100000; i++) {
    const price = pick(0, 1) ? pick(0, 100000) : pick(0, 10000);
    const qty = pick(0, 1) ? pick(1, 100) : pick(1, 3);
    const tier = pick(0, TIERS);
    const coupon = pick(0, COUPONS);
    const remote = pick(0, 1);
    const days = pick(0, 60);
    const months = pick(2, 24);
    const order = [price, qty, tier, coupon];
    const at = JSON.stringify({ price, qty, tier, coupon, remote, days, months });
    const total = shop.order_total(...order, remote);
    const paid = shop.paid_goods(...order);
    assert(shop.member_off(price, qty, tier) + shop.coupon_off(...order) <= shop.goods(price, qty), `policy 1: ${at}`);
    const lower = pick(0, tier);
    assert(paid <= shop.paid_goods(price, qty, lower, coupon), `policy 2, lower tier ${lower}: ${at}`);
    assert(shop.points(...order) <= shop.commission(...order), `policy 3: ${at}`);
    assert(shop.refund(...order, days) <= paid, `policy 4: ${at}`);
    assert(shop.points_back(...order, days) <= shop.points(...order), `policy 5: ${at}`);
    const monthly = shop.monthly(...order, remote, months);
    assert(monthly * (months - 1) <= total, `policy 6: ${at}`);
    assert(shop.late_fee(...order, remote, days) <= Math.floor(total / 10), `policy 7: ${at}`);
    assert.equal(shop.seller_pay(...order) + shop.commission(...order), paid, `policy 8: ${at}`);
    assert.equal(shop.first_month(...order, remote, months) + monthly * (months - 1), total, `policy 9: ${at}`);
  }
});
