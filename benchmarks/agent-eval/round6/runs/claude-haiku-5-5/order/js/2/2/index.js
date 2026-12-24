// Orders. Each action takes an order and answers the new one, or throws.

const CREATED = 0;
const SETTLED = 1;
const SHIPPED = 2;
const DELIVERED = 3;
const CLOSED = 4;

function check(value, low, high) {
  if (!Number.isInteger(value) || value < low || value > high) {
    throw new RangeError(`out of range: ${value}`);
  }
}

function checkOrder(stage, price, paid, refunded) {
  check(stage, CREATED, CLOSED);
  check(price, 1, 10000000);
  check(paid, 0, 10000000);
  check(refunded, 0, paid);
  if (stage === CREATED && paid !== 0) throw new RangeError("a created order is not paid");
  if (stage !== CREATED && stage !== CLOSED && paid !== price) throw new RangeError("not paid in full");
  if (refunded > 0 && refunded < 100) throw new RangeError("too small a refund");
  if (stage < DELIVERED && refunded !== 0) throw new RangeError("refunded too early");
}

function only(stage, ...allowed) {
  if (!allowed.includes(stage)) throw new RangeError(`not possible in stage ${stage}`);
}

export function pay(stage, price, paid, refunded, amount) {
  checkOrder(stage, price, paid, refunded);
  only(stage, CREATED);
  if (amount !== price) throw new RangeError("the amount must be the price");
  return { stage: SETTLED, price, paid: amount, refunded };
}

export function ship(stage, price, paid, refunded) {
  checkOrder(stage, price, paid, refunded);
  only(stage, SETTLED);
  return { stage: SHIPPED, price, paid, refunded };
}

export function deliver(stage, price, paid, refunded) {
  checkOrder(stage, price, paid, refunded);
  only(stage, SHIPPED);
  return { stage: DELIVERED, price, paid, refunded };
}

/** Before shipping: everything paid goes back. From shipped or delivered: the unrefunded part goes back less a 3000 fee. */
export function cancel(stage, price, paid, refunded) {
  checkOrder(stage, price, paid, refunded);
  only(stage, CREATED, SETTLED, SHIPPED, DELIVERED);
  if (stage === SHIPPED || stage === DELIVERED) {
    const part = paid - refunded;
    const give = part > 3000 ? part - 3000 : 0;
    const total = refunded + give;
    if (give > 0 && total < 100) throw new RangeError(`refunded total ${total} is too small`);
    return { stage: CLOSED, price, paid, refunded: total };
  }
  if (paid > 0 && paid < 100) throw new RangeError("too small a refund");
  return { stage: CLOSED, price, paid, refunded: paid };
}

export function refund(stage, price, paid, refunded, amount) {
  checkOrder(stage, price, paid, refunded);
  only(stage, DELIVERED);
  check(amount, 1, paid - refunded);
  const total = refunded + amount;
  if (total < 100) throw new RangeError(`refunded total ${total} is too small`);
  const left = paid - total;
  return { stage: left < 1000 ? CLOSED : DELIVERED, price, paid, refunded: total };
}
