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

const CANCEL_FEE = 3000;

/**
 * Before shipping: everything paid goes back.
 * After shipping: the part of paid not refunded yet goes back less a fee of 3000;
 * nothing goes back when that part is 3000 or less. The order closes either way.
 */
export function cancel(stage, price, paid, refunded) {
  checkOrder(stage, price, paid, refunded);
  only(stage, CREATED, SETTLED, SHIPPED, DELIVERED);
  if (stage === CREATED || stage === SETTLED) {
    if (paid > 0 && paid < 100) throw new RangeError("too small a refund");
    return { stage: CLOSED, price, paid, refunded: paid };
  }
  const back = paid - refunded - CANCEL_FEE;
  if (back <= 0) return { stage: CLOSED, price, paid, refunded };
  const total = refunded + back;
  if (total < 100) throw new RangeError("too small a refund");
  return { stage: CLOSED, price, paid, refunded: total };
}

/** Refunds part of the money paid; closes the order once less than 1000 of paid is left. */
export function refund(stage, price, paid, refunded, amount) {
  checkOrder(stage, price, paid, refunded);
  only(stage, DELIVERED);
  check(amount, 1, paid - refunded);
  const total = refunded + amount;
  if (total < 100) throw new RangeError("too small a refund");
  return { stage: paid - total < 1000 ? CLOSED : DELIVERED, price, paid, refunded: total };
}

/**
 * Sends a delivered order back to shipped for an item costing new_price.
 * A dearer item adds the difference to paid; a cheaper one adds the difference to refunded.
 * The result is checked against the policies like any other order, so a result that
 * would refund money while shipped (or leave paid unequal to the price) throws.
 */
export function exchange(stage, price, paid, refunded, new_price) {
  checkOrder(stage, price, paid, refunded);
  only(stage, DELIVERED);
  check(new_price, 1, 10000000);
  const diff = new_price - price;
  const next =
    diff > 0
      ? { stage: SHIPPED, price: new_price, paid: paid + diff, refunded }
      : { stage: SHIPPED, price: new_price, paid, refunded: refunded - diff };
  checkOrder(next.stage, next.price, next.paid, next.refunded);
  return next;
}
