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

/** 10% off until the coupon expires, that second included. */
export function coupon_price(price, expires) {
  check(price, 0, 1000000);
  check(expires, 0, 4000000000);
  if (currentTime() > expires) return price;
  return price - Math.floor((price * 10) / 100);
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
