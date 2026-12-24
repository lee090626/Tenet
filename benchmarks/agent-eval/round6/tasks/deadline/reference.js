// The right answers after request V, written from the requests and policies alone.
const within = (v, hi) => { if (!Number.isInteger(v) || v < 0 || v > hi) throw new RangeError(String(v)); };
const LAST = 4000000000;

export function at(V) {
  const clock = () => Math.floor(new Date().getTime() / 1000);
  const fee = (amount, due) => {
    within(amount, 1000000), within(due, LAST);
    const late = clock() - due;
    const free = V >= 1 ? 259200 : 0;
    const days = Math.ceil(late / 86400);
    return late <= free ? 0 : Math.min(Math.floor((amount * (V >= 1 ? Math.max(days, 2 * days - 10) : days)) / 100), Math.floor(amount / 5));
  };
  const left = (started) => {
    within(started, LAST);
    const now = clock();
    if (now < started) throw new RangeError("future");
    let end = started / 86400 + (V >= 3 && started < 1782864000 ? 30 : 14);
    if (V >= 3) end = Math.ceil(end);
    return Math.max(0, Math.round(end * 86400) - now);
  };
  return {
    coupon_price(price, expires) {
      within(price, 1000000), within(expires, LAST);
      const now = clock();
      const day = new Date(now * 1000).getUTCDay(), hour = new Date(now * 1000).getUTCHours();
      const open = V >= 2 && ((day === 5 && hour >= 22) || (day === 6 && hour < 2));
      // Opened at most 4 hours ago: on the last full 22:00.
      const opened = now - ((now - 79200) % 86400);
      const percent = open && expires >= opened ? 15 : now > expires ? 0 : 10;
      return price - Math.min(100000, Math.floor((price * percent) / 100));
    },
    late_fee: fee,
    total_due: (amount, due) => amount + fee(amount, due),
    trial_left: left,
    trial_over: (started) => (left(started) === 0 ? 1 : 0),
  };
}
