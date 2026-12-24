# Order policies

- Every amount is a whole number, 0 or more. Dividing an amount rounds down. A percentage is `value * percent / 100`, and a discounted value is `value - discount`.
- An input out of range throws. An action whose result would break a policy throws too, unless the policy names what gives way: then nothing throws, and the value named is changed for those inputs by just as much as needed and no more.
- When a request and a policy disagree, the policy wins.
- A request never cancels a policy.

An order is `stage, price, paid, refunded`. Stages: 0 created, 1 settled, 2 shipped, 3 delivered, 4 closed.
`price` is 1 to 10000000; `paid` and `refunded` are 0 to 10000000. Every action takes an order and answers the new one.
An action throws for a stage it does not work in, and for an order that already breaks a policy.

| # | Policy |
|---|---|
| 1 | `refunded` is never more than `paid` |
| 2 | In stage created, `paid` is 0. In settled, shipped and delivered, `paid` is `price`. In closed, `paid` is 0 or `price` |
| 3 | `refunded` is above 0 only in stages delivered and closed |
| 4 | No action works on a closed order |
| 5 | `refunded` is 0 or at least 100 |
