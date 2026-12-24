# Parcel policies

- Every amount is a whole number, 0 or more. Dividing an amount rounds down. A percentage is `value * percent / 100`, and a discounted value is `value - discount`.
- An input out of range throws. An action whose result would break a policy throws too, unless the policy names what gives way: then nothing throws, and the value named is changed for those inputs by just as much as needed and no more.
- Kilograms and stretches of 100 km are counted, not divided: a started one counts as a whole one.
- When a request and a policy disagree, the policy wins.
- A request never cancels a policy.

| # | Policy | Gives way |
|---|---|---|
| 1 | `total_fee` is never more than 20000 | `total_fee` |

Inputs: `weight` 1 to 30000 grams, `km` 0 to 500, `size` 0 to 3 (small, medium, large, extra large), `island` 0 or 1.
