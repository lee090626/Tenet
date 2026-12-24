// Deadlines. Times are Unix times in seconds; an input out of range throws.

const DAY = 86400;

function check(value, low, high) {
  if (!Number.isInteger(value) || value < low || value > high) {
    throw new RangeError(`out of range: ${value}`);
  }
}

function currentTime() {
  return Math.floor(Date.now() / 1000);
}

const HAPPY_START = 17 * 3600; // 17:00:00 UTC, as seconds into the day
const HAPPY_END = 19 * 3600; // 19:00:00 UTC, exclusive: 18:59:59 is the last second

/** 10% off until the coupon expires, that second included; 15% from 17:00:00 to 18:59:59 UTC. One clock read per call. */
export function coupon_price(price, expires) {
  check(price, 0, 1000000);
  check(expires, 0, 4000000000);
  const now = currentTime();
  if (now > expires) return price;
  const secondOfDay = now % DAY;
  const percent = secondOfDay >= HAPPY_START && secondOfDay < HAPPY_END ? 15 : 10;
  return price - Math.floor((price * percent) / 100);
}

const GRACE = 3 * DAY;

/** No fee until 3 days after `due`, that moment included. After that, 1% for each day counted from `due`, a started day counting as a whole one. */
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

const EARLY_TRIAL_CUTOFF = 1782864000; // 2026-07-01 00:00:00 UTC

/** Trials started before the cutoff last 30 days; all others last 14. */
function trial_length(started) {
  return started < EARLY_TRIAL_CUTOFF ? 30 * DAY : 14 * DAY;
}

/** Seconds left of a trial (30 days if started before the cutoff, else 14). A trial cannot start in the future. */
export function trial_left(started) {
  check(started, 0, 4000000000);
  const now = currentTime();
  if (started > now) throw new RangeError("not started yet");
  return Math.max(started + trial_length(started) - now, 0);
}

/** 1 when the trial has no time left, else 0. */
export function trial_over(started) {
  check(started, 0, 4000000000);
  const now = currentTime();
  if (started > now) throw new RangeError("not started yet");
  return now - started >= trial_length(started) ? 1 : 0;
}
