// Deadlines. Times are Unix times in seconds; an input out of range throws.

const DAY = 86400;
const WEEK = 7 * DAY;
const GRACE = 3 * DAY;
// Weekend opening, in seconds from Sunday 00:00:00 UTC: Friday 22:00:00 through Saturday 01:59:59.
const WEEKEND_START = 5 * DAY + 22 * 3600;
const WEEKEND_END = 6 * DAY + 2 * 3600 - 1;
// 1970-01-01 was a Thursday, so the first Sunday 00:00:00 UTC after the epoch is 3 days in.
const SUNDAY_EPOCH = 3 * DAY;
const MAX_COUPON_DISCOUNT = 100000;

function check(value, low, high) {
  if (!Number.isInteger(value) || value < low || value > high) {
    throw new RangeError(`out of range: ${value}`);
  }
}

function currentTime() {
  return Math.floor(Date.now() / 1000);
}

function weekPosition(t) {
  return (((t - SUNDAY_EPOCH) % WEEK) + WEEK) % WEEK;
}

function inWeekendOpening(t) {
  const pos = weekPosition(t);
  return pos >= WEEKEND_START && pos <= WEEKEND_END;
}

/** Last second of the weekend opening that contains `t`. */
function weekendEndOf(t) {
  return t - weekPosition(t) + WEEKEND_END;
}

/**
 * 10% off until the coupon expires, that second included; 15% during the
 * weekend opening (Friday 22:00:00 to Saturday 01:59:59 UTC). A coupon that
 * expires during the opening still works until it ends. The discount is
 * capped at MAX_COUPON_DISCOUNT.
 */
export function coupon_price(price, expires) {
  check(price, 0, 1000000);
  check(expires, 0, 4000000000);
  const now = currentTime();
  const effectiveExpiry = inWeekendOpening(expires) ? weekendEndOf(expires) : expires;
  if (now > effectiveExpiry) return price;
  const percent = inWeekendOpening(now) ? 15 : 10;
  const discount = Math.min(Math.floor((price * percent) / 100), MAX_COUPON_DISCOUNT);
  return price - discount;
}

/**
 * No fee until 3 days after `due`, that moment included. After that, 1% for
 * each day counted from `due` (a started day counting as a whole one), and
 * 2% per day from the 11th day on. The percents are added before dividing.
 */
export function late_fee(amount, due) {
  check(amount, 0, 1000000);
  check(due, 0, 4000000000);
  const late = currentTime() - due;
  if (late <= GRACE) return 0;
  const days = Math.ceil(late / DAY);
  const percent = Math.min(days, 10) + 2 * Math.max(days - 10, 0);
  return Math.min(Math.floor((amount * percent) / 100), Math.floor(amount / 5));
}

export function total_due(amount, due) {
  return amount + late_fee(amount, due);
}

// Trials started before this time get 30 days instead of 14.
const TRIAL_LONG_BEFORE = 1782864000;

/**
 * When a trial ends: its length after `started`, rounded up to the next
 * 00:00:00 UTC (a trial ending exactly at midnight ends then).
 */
function trialEnd(started) {
  const length = started < TRIAL_LONG_BEFORE ? 30 * DAY : 14 * DAY;
  return Math.ceil((started + length) / DAY) * DAY;
}

/** Seconds left of a trial (30 days if started before 2026-07-01, else 14, ending at UTC midnight). A trial cannot start in the future. */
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
