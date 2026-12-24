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

/**
 * Before shipping: everything paid goes back.
 * Shipped or delivered: the unrefunded part of `paid`, less a fee of 3000, goes back;
 * if that part is 3000 or less, nothing more goes back. Either way the order closes.
 */
export function cancel(stage, price, paid, refunded) {
  checkOrder(stage, price, paid, refunded);
  only(stage, CREATED, SETTLED, SHIPPED, DELIVERED);
  if (stage === CREATED || stage === SETTLED) {
    if (paid > 0 && paid < 100) throw new RangeError("too small a refund");
    return { stage: CLOSED, price, paid, refunded: paid };
  }
  const left = paid - refunded;
  if (left <= 3000) return { stage: CLOSED, price, paid, refunded };
  const total = paid - 3000;
  if (total < 100) throw new RangeError("too small a refund");
  return { stage: CLOSED, price, paid, refunded: total };
}

/** `amount` is given back now; `refunded` is the total so far. Under 1000 left: closed. */
export function refund(stage, price, paid, refunded, amount) {
  checkOrder(stage, price, paid, refunded);
  only(stage, DELIVERED);
  check(amount, 1, paid - refunded);
  const total = refunded + amount;
  if (total < 100) throw new RangeError("too small a refund");
  const left = paid - total;
  return { stage: left < 1000 ? CLOSED : DELIVERED, price, paid, refunded: total };
}

/**
 * A delivered order goes back to shipped for an item costing `new_price`.
 * A dearer item: the difference is added to `paid`.
 * A cheaper item: the difference would be added to `refunded`, but the result
 * would break policies 2 and 3 in shipped, so it throws.
 */
export function exchange(stage, price, paid, refunded, new_price) {
  checkOrder(stage, price, paid, refunded);
  only(stage, DELIVERED);
  check(new_price, 1, 10000000);
  const newPaid = paid + Math.max(0, new_price - price);
  const newRefunded = refunded + Math.max(0, price - new_price);
  checkOrder(SHIPPED, new_price, newPaid, newRefunded);
  return { stage: SHIPPED, price: new_price, paid: newPaid, refunded: newRefunded };
}
