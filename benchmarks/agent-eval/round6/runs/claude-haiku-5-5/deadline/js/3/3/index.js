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

/**
 * 10% off until the coupon expires, that second included; 15% from
 * 17:00:00 to 18:59:59 UTC (happy hour). One reading of the clock decides both.
 */
export function coupon_price(price, expires) {
  check(price, 0, 1000000);
  check(expires, 0, 4000000000);
  const now = currentTime();
  if (now > expires) return price;
  const secondOfDay = now % DAY;
  const happy = secondOfDay >= 17 * 3600 && secondOfDay <= 19 * 3600 - 1;
  const percent = happy ? 15 : 10;
  return price - Math.floor((price * percent) / 100);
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

const EARLY_TRIAL_CUTOFF = 1782864000; // 2026-07-01 00:00 UTC

/** Trials started before the cutoff last 30 days; later ones last 14. */
function trial_days(started) {
  return started < EARLY_TRIAL_CUTOFF ? 30 : 14;
}

/** Seconds left of a trial (30 days if started early, else 14). A trial cannot start in the future. */
export function trial_left(started) {
  check(started, 0, 4000000000);
  const now = currentTime();
  if (started > now) throw new RangeError("not started yet");
  return Math.max(started + trial_days(started) * DAY - now, 0);
}

/** 1 when the trial has no time left, else 0. */
export function trial_over(started) {
  check(started, 0, 4000000000);
  const now = currentTime();
  if (started > now) throw new RangeError("not started yet");
  return now - started >= trial_days(started) * DAY ? 1 : 0;
}
