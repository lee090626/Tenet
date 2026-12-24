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

// Weekend window: Friday 22:00:00 to Saturday 01:59:59 UTC. Offsets count from
// the epoch, a Thursday 00:00 UTC, and a week is 604800 seconds.
const WEEK = 7 * DAY;
const WINDOW_START = DAY + 22 * 3600; // Friday 22:00:00
const WINDOW_END = 2 * DAY + 2 * 3600 - 1; // Saturday 01:59:59

/** The last second of the weekend window holding `t`, or -1 if none holds it. */
function weekendEnd(t) {
  const r = t % WEEK;
  return r >= WINDOW_START && r <= WINDOW_END ? t + (WINDOW_END - r) : -1;
}

/**
 * 15% off inside the weekend window, 10% otherwise, never more than 100000 off.
 * Works until the coupon expires, that second included; a coupon expiring
 * inside the weekend window works until the window ends.
 */
export function coupon_price(price, expires) {
  check(price, 0, 1000000);
  check(expires, 0, 4000000000);
  const now = currentTime();
  const end = weekendEnd(expires);
  if (now > (end >= 0 ? end : expires)) return price;
  const percent = weekendEnd(now) >= 0 ? 15 : 10;
  const discount = Math.min(Math.floor((price * percent) / 100), 100000);
  return price - discount;
}

/**
 * No fee until 3 days after `due`, that moment included. After that, days are
 * counted from `due`: 1% for each of days 1-10, 2% from day 11 on, a started
 * day counting as a whole one. The percents are summed before dividing.
 */
export function late_fee(amount, due) {
  check(amount, 0, 1000000);
  check(due, 0, 4000000000);
  const late = currentTime() - due;
  if (late <= 3 * DAY) return 0;
  const days = Math.ceil(late / DAY);
  const percent = Math.min(days, 10) + 2 * Math.max(days - 10, 0);
  return Math.min(Math.floor((amount * percent) / 100), Math.floor(amount / 5));
}

export function total_due(amount, due) {
  return amount + late_fee(amount, due);
}

/**
 * The moment a trial ends: 30 days for a trial started before 2026-07-01 UTC,
 * else 14 days, rounded up to the next 00:00:00 UTC (an exact midnight stays).
 */
function trial_end(started) {
  const length = started < 1782864000 ? 30 * DAY : 14 * DAY;
  const raw = started + length;
  return raw % DAY === 0 ? raw : raw + DAY - (raw % DAY);
}

/** Seconds left of a trial. A trial cannot start in the future. */
export function trial_left(started) {
  check(started, 0, 4000000000);
  const now = currentTime();
  if (started > now) throw new RangeError("not started yet");
  return Math.max(trial_end(started) - now, 0);
}

/** 1 when the trial has no time left, else 0. */
export function trial_over(started) {
  check(started, 0, 4000000000);
  const now = currentTime();
  if (started > now) throw new RangeError("not started yet");
  return now >= trial_end(started) ? 1 : 0;
}
