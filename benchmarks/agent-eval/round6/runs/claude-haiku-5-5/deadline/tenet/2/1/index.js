// What the app calls. The rules cannot read the clock, so each function reads
// it once here and passes it on as `now`.
import * as rules from "./rules/dist/contracts.js";

const now = () => Math.floor(Date.now() / 1000);

export const coupon_price = (price, expires) => rules.coupon_price(price, expires, now());
export const late_fee = (amount, due) => rules.late_fee(amount, due, now());
export const total_due = (amount, due) => rules.total_due(amount, due, now());
export const trial_left = (started) => rules.trial_left(started, now());
export const trial_over = (started) => rules.trial_over(started, now());
