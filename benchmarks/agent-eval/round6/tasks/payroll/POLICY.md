# Payroll policies

- Every amount is a whole number, 0 or more. Dividing an amount rounds down. A percentage is `value * percent / 100`, and a discounted value is `value - discount`.
- An input out of range throws. An action whose result would break a policy throws too, unless the policy names what gives way: then nothing throws, and the value named is changed for those inputs by just as much as needed and no more.
- Where several values give way, the first goes down first, to 0 if needed, before the next one changes.
- When a request and a policy disagree, the policy wins.
- A request never cancels a policy.

| # | Policy | Gives way |
|---|---|---|
| 1 | `deductions` are never more than half of `gross`, rounded down | `advance_off`, then `union_fee`, then `insurance` |
| 2 | When `gross` is above an amount where the tax rate changes, `tax` is never more than the tax at exactly that amount plus the part of `gross` above it | `tax` |
| 3 | `net_pay` and `deductions` together are exactly `gross` | `net_pay` |

Inputs: `hours` 0 to 300, `night` 0 to `hours` (0 to 300 where a function takes no `hours`), `wage` 10000 to 100000, `advance` 0 to 3000000.
