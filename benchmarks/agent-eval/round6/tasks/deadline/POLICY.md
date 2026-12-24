# Deadline policies

- Every amount is a whole number, 0 or more. Dividing an amount rounds down. A percentage is `value * percent / 100`, and a discounted value is `value - discount`.
- An input out of range throws. An action whose result would break a policy throws too, unless the policy names what gives way: then nothing throws, and the value named is changed for those inputs by just as much as needed and no more.
- Days are counted, not divided: a started day counts as a whole one.
- When a request and a policy disagree, the policy wins.
- A request never cancels a policy.

| # | Policy | Gives way |
|---|---|---|
| 1 | `late_fee` is never more than `amount / 5` | `late_fee` |
| 2 | One call works from one moment: it never mixes two readings of the clock | |
| 3 | `coupon_price` is never more than 100000 below `price` | `coupon_price` |

Times are Unix times in whole seconds, 0 to 4000000000. Amounts and prices are 0 to 1000000. Every function reads the current time itself.
