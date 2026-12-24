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

// Weekend opening: Friday 22:00:00 to Saturday 01:59:59 UTC, every week.
// Unix time 0 is a Thursday 00:00 UTC, so the window is a fixed span of the week.
const WEEK = 7 * DAY;
const WEEKEND_START = 165600; // Friday 22:00:00 within the week
const WEEKEND_END = 179999; // Saturday 01:59:59 within the week

/** Position of `t` within its week, 0 at Thursday 00:00 UTC. */
function weekPos(t) {
  return t % WEEK;
}

function inWeekend(t) {
  const pos = weekPos(t);
  return pos >= WEEKEND_START && pos <= WEEKEND_END;
}

/** When a coupon stops working: an expiry inside the weekend opening runs to its end. */
function effectiveExpiry(expires) {
  const pos = weekPos(expires);
  if (pos >= WEEKEND_START && pos <= WEEKEND_END) return expires - pos + WEEKEND_END;
  return expires;
}

/**
 * 10% off, or 15% during the weekend opening, until the coupon expires, that
 * second included. A coupon expiring during the weekend opening works until
 * the opening ends. The discount is at most 100000.
 */
export function coupon_price(price, expires) {
  check(price, 0, 1000000);
  check(expires, 0, 4000000000);
  const now = currentTime();
  if (now > effectiveExpiry(expires)) return price;
  const percent = inWeekend(now) ? 15 : 10;
  const discount = Math.min(Math.floor((price * percent) / 100), 100000);
  return price - discount;
}

/**
 * No fee until 3 days after `due`, that moment included. After that, days are
 * counted from `due`, a started day counting as a whole one: 1% for each of the
 * first 10 days, 2% for each day from the 11th on. The percents are added up
 * before dividing.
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

const TRIAL_LONGER_BEFORE = 1782864000; // 2026-07-01 00:00 UTC

/**
 * When a trial ends: 30 days if it started before TRIAL_LONGER_BEFORE, else 14
 * days, then run on to the next 00:00:00 UTC (an end at midnight stays there).
 */
function trialEnd(started) {
  const length = started < TRIAL_LONGER_BEFORE ? 30 * DAY : 14 * DAY;
  return Math.ceil((started + length) / DAY) * DAY;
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
