// Deadlines. Times are Unix times in seconds; an input out of range throws.

const DAY = 86400;
const GRACE = 3 * DAY;

function check(value, low, high) {
  if (!Number.isInteger(value) || value < low || value > high) {
    throw new RangeError(`out of range: ${value}`);
  }
}

function currentTime() {
  return Math.floor(Date.now() / 1000);
}

/** 10% off until the coupon expires, that second included. */
export function coupon_price(price, expires) {
  check(price, 0, 1000000);
  check(expires, 0, 4000000000);
  if (currentTime() > expires) return price;
  return price - Math.floor((price * 10) / 100);
}

/**
 * 1% for each day after `due`, a started day counting as a whole one.
 * No fee until 3 days after `due`, that moment included; after that the
 * days are still counted from `due`.
 */
export function late_fee(amount, due) {
  check(amount, 0, 1000000);
  check(due, 0, 4000000000);
  const late = currentTime() - due;
  if (late <= GRACE) return 0;
  const days = Math.ceil(late / DAY);
  return Math.min(Math.floor((amount * days) / 100), Math.floor(amount / 5));
}

export function total_due(amount, due) {
  return amount + late_fee(amount, due);
}

/** Seconds left of a 14-day trial. A trial cannot start in the future. */
export function trial_left(started) {
  check(started, 0, 4000000000);
  const now = currentTime();
  if (started > now) throw new RangeError("not started yet");
  return Math.max(started + 14 * DAY - now, 0);
}

/** 1 when the trial has no time left, else 0. */
export function trial_over(started) {
  check(started, 0, 4000000000);
  const now = currentTime();
  if (started > now) throw new RangeError("not started yet");
  return now - started >= 14 * DAY ? 1 : 0;
}
