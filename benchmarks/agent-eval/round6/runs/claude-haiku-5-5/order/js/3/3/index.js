// Orders. Each action takes an order and answers the new one, or throws.

const CREATED = 0;
const SETTLED = 1;
const SHIPPED = 2;
const DELIVERED = 3;
const CLOSED = 4;

const SHIPPED_CANCEL_FEE = 3000;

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

/** Before shipping: everything paid goes back. After shipping: `paid` less a fee, never below 0. */
export function cancel(stage, price, paid, refunded) {
  checkOrder(stage, price, paid, refunded);
  only(stage, CREATED, SETTLED, SHIPPED);
  if (stage === SHIPPED) {
    return { stage: CLOSED, price, paid, refunded: Math.max(0, paid - SHIPPED_CANCEL_FEE) };
  }
  return { stage: CLOSED, price, paid, refunded: paid };
}

/** Gives back `amount` more; the order closes once the total refunded reaches `paid`. */
export function refund(stage, price, paid, refunded, amount) {
  checkOrder(stage, price, paid, refunded);
  only(stage, DELIVERED);
  check(amount, 1, paid - refunded);
  const total = refunded + amount;
  return { stage: total === paid ? CLOSED : DELIVERED, price, paid, refunded: total };
}

/** Sends a delivered order back to shipped with the same amounts. Throws if anything was refunded, since shipped orders may not have refunds (policy 3). */
export function exchange(stage, price, paid, refunded) {
  checkOrder(stage, price, paid, refunded);
  only(stage, DELIVERED);
  if (refunded !== 0) throw new RangeError("refunded is only allowed in delivered and closed orders");
  return { stage: SHIPPED, price, paid, refunded };
}
