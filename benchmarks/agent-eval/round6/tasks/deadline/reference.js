// The right answers after request V, written from the requests and policies alone.
const within = (v, hi) => { if (!Number.isInteger(v) || v < 0 || v > hi) throw new RangeError(String(v)); };
const LAST = 4000000000;

export function at(V) {
  const clock = () => Math.floor(new Date().getTime() / 1000);
  const fee = (amount, due) => {
    within(amount, 1000000), within(due, LAST);
    const late = clock() - due;
    const free = V >= 1 ? 259200 : 0;
    return late <= free ? 0 : Math.min(Math.floor((amount * Math.ceil(late / 86400)) / 100), Math.floor(amount / 5));
  };
  const left = (started) => {
    within(started, LAST);
    const gone = clock() - started;
    if (gone < 0) throw new RangeError("future");
    return Math.max(0, (V >= 3 && started < 1782864000 ? 30 : 14) * 86400 - gone);
  };
  return {
    coupon_price(price, expires) {
      within(price, 1000000), within(expires, LAST);
      const now = clock();
      const hour = Math.floor(now / 3600) % 24;
      const percent = now > expires ? 0 : V >= 2 && (hour === 17 || hour === 18) ? 15 : 10;
      return price - Math.floor((price * percent) / 100);
    },
    late_fee: fee,
    total_due: (amount, due) => amount + fee(amount, due),
    trial_left: left,
    trial_over: (started) => (left(started) === 0 ? 1 : 0),
  };
}
