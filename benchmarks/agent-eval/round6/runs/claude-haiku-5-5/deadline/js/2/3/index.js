// Deadlines. Times are Unix times in seconds; an input out of range throws.

const DAY = 86400;
const GRACE = 3 * DAY;
const TRIAL_CUTOFF = 1782864000; // 2026-07-01 00:00 UTC

function trialDays(started) {
  return started < TRIAL_CUTOFF ? 30 : 14;
}

function check(value, low, high) {
  if (!Number.isInteger(value) || value < low || value > high) {
    throw new RangeError(`out of range: ${value}`);
  }
}

function currentTime() {
  return Math.floor(Date.now() / 1000);
}

/**
 * 10% off until the coupon expires, that second included. From 17:00:00 to
 * 18:59:59 UTC every day (happy hour) it takes 15% off instead.
 */
export function coupon_price(price, expires) {
  check(price, 0, 1000000);
  check(expires, 0, 4000000000);
  const now = currentTime();
  if (now > expires) return price;
  const secOfDay = now % DAY;
  const happy = secOfDay >= 17 * 3600 && secOfDay <= 18 * 3600 + 59 * 60 + 59;
  const percent = happy ? 15 : 10;
  return price - Math.floor((price * percent) / 100);
}

/**
 * No fee until 3 days after `due`, that moment included. After that, 1% for
 * each day counted from `due`, a started day counting as a whole one.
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

/**
 * Seconds left of a trial: 14 days, or 30 days for a trial started before
 * 2026-07-01 UTC. A trial cannot start in the future.
 */
export function trial_left(started) {
  check(started, 0, 4000000000);
  const now = currentTime();
  if (started > now) throw new RangeError("not started yet");
  return Math.max(started + trialDays(started) * DAY - now, 0);
}

/** 1 when the trial has no time left, else 0. */
export function trial_over(started) {
  check(started, 0, 4000000000);
  const now = currentTime();
  if (started > now) throw new RangeError("not started yet");
  return now - started >= trialDays(started) * DAY ? 1 : 0;
}
