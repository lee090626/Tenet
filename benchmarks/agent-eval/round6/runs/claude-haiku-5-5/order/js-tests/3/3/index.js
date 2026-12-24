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
  if (stage === CLOSED && paid !== 0 && paid !== price) throw new RangeError("a closed order is paid 0 or in full");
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

const CANCEL_FEE = 3000;

/**
 * Before shipping: everything paid goes back.
 * Shipped or delivered: the part of paid not refunded yet goes back less a fee;
 * if that part is the fee or less, nothing goes back.
 */
export function cancel(stage, price, paid, refunded) {
  checkOrder(stage, price, paid, refunded);
  only(stage, CREATED, SETTLED, SHIPPED, DELIVERED);
  if (stage <= SETTLED) {
    if (paid > 0 && paid < 100) throw new RangeError("too small a refund");
    return { stage: CLOSED, price, paid, refunded: paid };
  }
  if (paid - refunded <= CANCEL_FEE) {
    return { stage: CLOSED, price, paid, refunded };
  }
  const total = paid - CANCEL_FEE;
  if (total < 100) throw new RangeError("too small a refund");
  return { stage: CLOSED, price, paid, refunded: total };
}

/** Refunds in parts: `amount` is given back now, `refunded` is the total so far. */
export function refund(stage, price, paid, refunded, amount) {
  checkOrder(stage, price, paid, refunded);
  only(stage, DELIVERED);
  check(amount, 1, 10000000);
  const total = refunded + amount;
  if (total > paid) throw new RangeError(`refunds exceed paid: ${total}`);
  if (total < 100) throw new RangeError("too small a refund");
  const next = paid - total < 1000 ? CLOSED : DELIVERED;
  return { stage: next, price, paid, refunded: total };
}

/**
 * A delivered order goes back to shipped for an item costing `new_price`.
 * A higher price is paid on top of `paid`; a lower one is added to `refunded`.
 * The result must pass the same checks as any order, so a result that breaks a policy throws.
 */
export function exchange(stage, price, paid, refunded, new_price) {
  checkOrder(stage, price, paid, refunded);
  only(stage, DELIVERED);
  check(new_price, 1, 10000000);
  const diff = new_price - price;
  const next = diff >= 0
    ? { stage: SHIPPED, price: new_price, paid: paid + diff, refunded }
    : { stage: SHIPPED, price: new_price, paid, refunded: refunded - diff };
  checkOrder(next.stage, next.price, next.paid, next.refunded);
  return next;
}
