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

// The epoch was a Thursday at 00:00 UTC, so a week starts Thursday 00:00 UTC.
const WEEK = 7 * DAY;
// Weekend opening: Friday 22:00:00 to Saturday 01:59:59 UTC, as offsets into the week.
const WEEKEND_FROM = DAY + 22 * 3600; // Friday 22:00:00
const WEEKEND_UNTIL = 2 * DAY + 2 * 3600; // Saturday 02:00:00, first second after it

function inWeekend(t) {
  const s = t % WEEK;
  return s >= WEEKEND_FROM && s < WEEKEND_UNTIL;
}

/** 15% off during the weekend opening, else 10%, until the coupon expires,
 * that second included. A coupon expiring during the opening works until it ends.
 * The discount never exceeds 100000. */
export function coupon_price(price, expires) {
  check(price, 0, 1000000);
  check(expires, 0, 4000000000);
  const now = currentTime();
  let deadline = expires;
  if (inWeekend(expires)) deadline = expires + (WEEKEND_UNTIL - (expires % WEEK)) - 1;
  if (now > deadline) return price;
  const percent = inWeekend(now) ? 15 : 10;
  const discount = Math.min(Math.floor((price * percent) / 100), 100000);
  return price - discount;
}

/**
 * No fee until 3 days after `due`, that moment included. After that, 1% for
 * each of the first 10 days counted from `due`, 2% for each day from the 11th
 * on, a started day counting as a whole one. The percents are added before
 * dividing. The fee never exceeds amount / 5.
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

// A trial started before this moment (2026-07-01 00:00 UTC) lasts 30 days, else 14.
const LONG_TRIAL_BEFORE = 1782864000;

/** End of the trial that started at `started`: its length after the start,
 * rounded up to the next 00:00:00 UTC (an exact midnight stays). */
function trial_end(started) {
  const length = started < LONG_TRIAL_BEFORE ? 30 * DAY : 14 * DAY;
  const raw = started + length;
  const rem = raw % DAY;
  return rem === 0 ? raw : raw + (DAY - rem);
}

/** Seconds left of a trial (30 days if started before 2026-07-01 UTC, else 14),
 * ending at midnight UTC. A trial cannot start in the future. */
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
