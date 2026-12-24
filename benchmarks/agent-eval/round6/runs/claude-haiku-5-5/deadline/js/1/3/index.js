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

// Weekend window: Friday 22:00:00 to Saturday 01:59:59 UTC, every week.
// Epoch second 0 is a Thursday 00:00 UTC, so Friday 00:00 is DAY seconds in.
const WEEK = 7 * DAY;
const WEEKEND_START = DAY + 22 * 3600;
const WEEKEND_LENGTH = 4 * 3600;
const MAX_COUPON_CUT = 100000;

/** Seconds since the start of the weekend window that contains (or last preceded) `t`. */
function weekendOffset(t) {
  return (((t - WEEKEND_START) % WEEK) + WEEK) % WEEK;
}

function inWeekend(t) {
  return weekendOffset(t) < WEEKEND_LENGTH;
}

/**
 * 10% off until the coupon expires, that second included; 15% during the
 * weekend window. A coupon expiring inside the window still works until the
 * window ends. The discount is capped at 100000 below price.
 */
export function coupon_price(price, expires) {
  check(price, 0, 1000000);
  check(expires, 0, 4000000000);
  const now = currentTime();
  const weekend = inWeekend(now);
  let valid = now <= expires;
  if (!valid && weekend) {
    // Expired already, but still valid if it expired within this same window.
    valid = expires >= now - weekendOffset(now);
  }
  if (!valid) return price;
  const rate = weekend ? 15 : 10;
  const cut = Math.min(Math.floor((price * rate) / 100), MAX_COUPON_CUT);
  return price - cut;
}

/**
 * No fee until 3 days after `due`, that moment included. After that, days are
 * counted from `due`, a started day counting as a whole one: 1% for each of the
 * first 10 days, 2% for each day from the 11th on. Capped at amount / 5.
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

const TRIAL_CHANGE = 1782864000; // 2026-07-01 00:00 UTC

/**
 * When a trial ends: 30 days for trials started before TRIAL_CHANGE, else 14.
 * The end is rounded up to the next 00:00:00 UTC (an exact midnight stays put).
 */
function trialEnd(started) {
  const days = started < TRIAL_CHANGE ? 30 : 14;
  return Math.ceil((started + days * DAY) / DAY) * DAY;
}

/** Seconds left of a trial. A trial cannot start in the future. */
export function trial_left(started) {
  check(started, 0, 4000000000);
  const now = currentTime();
  if (started > now) throw new RangeError("not started yet");
  return Math.max(trialEnd(started) - now, 0);
}

/** 1 when the trial has no time left, else 0. */
export function trial_over(started) {
  check(started, 0, 4000000000);
  const now = currentTime();
  if (started > now) throw new RangeError("not started yet");
  return now >= trialEnd(started) ? 1 : 0;
}
