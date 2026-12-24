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

const WEEK = 7 * DAY;
// Weekend opening: Friday 22:00:00 to Saturday 01:59:59 UTC, as offsets from
// Friday 00:00 UTC of the same week (1970-01-02 was a Friday).
const WEEKEND_START = 22 * 3600;
const WEEKEND_END = WEEKEND_START + 4 * 3600; // exclusive
const EPOCH_FRIDAY = DAY;

/** Seconds since Friday 00:00 UTC of the week containing `t`. */
function week_offset(t) {
  return (((t - EPOCH_FRIDAY) % WEEK) + WEEK) % WEEK;
}

/**
 * 10% off until the coupon expires, that second included; 15% during the
 * weekend opening. A coupon expiring inside the weekend opening still works
 * until that opening ends. The discount is capped at 100000 (policy 3).
 */
export function coupon_price(price, expires) {
  check(price, 0, 1000000);
  check(expires, 0, 4000000000);
  const now = currentTime();
  const offset_now = week_offset(now);
  const weekend = offset_now >= WEEKEND_START && offset_now < WEEKEND_END;
  const offset_expires = week_offset(expires);
  const expires_in_weekend =
    offset_expires >= WEEKEND_START && offset_expires < WEEKEND_END;
  const last = expires_in_weekend
    ? expires + (WEEKEND_END - 1 - offset_expires)
    : expires;
  if (now > last) return price;
  const percent = weekend ? 15 : 10;
  const discount = Math.min(Math.floor((price * percent) / 100), 100000);
  return price - discount;
}

const GRACE = 3 * DAY;

/**
 * No fee until 3 days after `due`, that moment included. After that, 1% for
 * each of days 1 to 10 counted from `due`, and 2% for each day from the 11th on.
 * A started day counts as a whole one.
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

const EARLY_TRIAL_CUTOFF = 1782864000; // 2026-07-01 00:00 UTC

/**
 * When the trial ends: 30 days for trials started before the cutoff, else 14.
 * The end then moves on to the next 00:00:00 UTC (an end exactly at midnight
 * stays put).
 */
function trial_end(started) {
  const length = started < EARLY_TRIAL_CUTOFF ? 30 * DAY : 14 * DAY;
  return Math.ceil((started + length) / DAY) * DAY;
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
