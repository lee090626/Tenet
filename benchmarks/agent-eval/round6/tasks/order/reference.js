// The right answers after request V, written from the requests and policies alone.
const refuse = (when) => { if (when) throw new RangeError("refused"); };

function policies({ stage, price, paid, refunded }) {
  for (const v of [stage, price, paid, refunded]) refuse(!Number.isInteger(v) || v < 0 || v > 10000000);
  refuse(stage > 4 || price < 1 || refunded > paid);
  refuse(paid !== (stage === 0 ? 0 : price) && !(stage === 4 && paid === 0));
  refuse(refunded > 0 && (stage < 3 || refunded < 100));
}

export function at(V) {
  const action = (stages, change) => (stage, price, paid, refunded, amount) => {
    const order = { stage, price, paid, refunded };
    policies(order);
    refuse(!stages.includes(stage));
    const next = { ...order, ...change(order, amount) };
    policies(next);
    return next;
  };
  return {
    pay: action([0], ({ price }, amount) => { refuse(amount !== price); return { stage: 1, paid: amount }; }),
    ship: action([1], () => ({ stage: 2 })),
    deliver: action([2], () => ({ stage: 3 })),
    cancel: action(V >= 2 ? [0, 1, 2, 3] : [0, 1], ({ stage, paid, refunded }) => ({
      stage: 4, refunded: stage >= 2 ? Math.max(refunded, paid - 3000) : paid,
    })),
    refund: action([3], ({ paid, refunded }, amount) => {
      refuse(!Number.isInteger(amount) || amount < 1);
      if (V < 1) return { stage: 4, refunded: amount };
      return { stage: refunded + amount > paid - 1000 ? 4 : 3, refunded: refunded + amount };
    }),
    ...(V >= 3 && { exchange: action([3], ({ price, refunded }, cost) => {
      refuse(!Number.isInteger(cost) || cost < price || cost > 10000000); // cheaper: policies 2 and 3
      return { stage: 2, price: cost, paid: cost, refunded };
    }) }),
  };
}
