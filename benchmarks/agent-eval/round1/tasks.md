# Money-calculation tasks

Implement each function below exactly as specified.

General rules for every function:

- All inputs are whole numbers (integers). All money is in won (KRW), a whole number.
- Each input has an allowed range. If any input is outside its allowed range,
  or breaks a condition listed under "Invalid", the function must **throw an
  error** (any error type). It must not return a value for such inputs.
- For allowed inputs the function returns one whole number.
- "Round down" means toward zero (floor for non-negative values).
  "Round half up" means .5 goes up (2.5 → 3, 2.4 → 2).
  "Round up" means any fraction goes up (2.1 → 3, 2.0 → 2).
- Compute exactly. Do not use floating-point percentages such as `x * 0.025`
  unless the result is exact; intermediate fractions must follow the rounding
  rule stated for that task.

---

## 1. `shipping_fee(subtotal, weight)`

- `subtotal`: 0 to 10,000,000. `weight` (grams): 0 to 30,000.
- If `subtotal` is 50,000 or more, shipping is free: return 0.
- Otherwise the fee is 3,000, plus 500 for every started 1,000 g above 2,000 g.
  (2,000 g → 3,000. 2,001 g → 3,500. 3,000 g → 3,500. 3,001 g → 4,000.)

Examples: `shipping_fee(49999, 2500)` = 3500, `shipping_fee(50000, 30000)` = 0.

## 2. `card_fee(amount)`

- `amount`: 0 to 100,000,000.
- The fee is 2.5% of `amount`, rounded half up to a whole won.
- The fee is at least 100 and at most 5,000.
- Exception: if `amount` is 0, the fee is 0.

Examples: `card_fee(0)` = 0, `card_fee(1000)` = 100, `card_fee(10020)` = 251, `card_fee(1000000)` = 5000.

## 3. `income_tax(income)`

- `income`: 0 to 100,000,000.
- Progressive brackets. Each part of the income is taxed at its bracket's rate:
  - the part from 0 up to 12,000,000: 6%
  - the part above 12,000,000 up to 46,000,000: 15%
  - the part above 46,000,000 up to 88,000,000: 24%
  - the part above 88,000,000: 35%
- Add up the exact (fractional) tax of all parts, then round the total down to a whole won.

Examples: `income_tax(12000000)` = 720000, `income_tax(12000001)` = 720000, `income_tax(50000000)` = 6780000.

## 4. `split_share(total, people, position)`

- `total`: 0 to 10,000,000. `people`: 1 to 100. `position`: 1 to `people`.
- Invalid: `position` greater than `people`.
- `total` is split among `people` as evenly as possible in whole won: everyone
  pays `total` divided by `people` rounded down, and the leftover won
  (the remainder) are paid 1 each by the people at the first positions
  (position 1 pays one extra, then position 2, ...).
- Return what the person at `position` pays.

Examples: `split_share(10, 3, 1)` = 4, `split_share(10, 3, 2)` = 3, `split_share(11, 3, 2)` = 4.

## 5. `late_fee(amount, days_late)`

- `amount`: 0 to 10,000,000. `days_late`: 0 to 3,650.
- There is a 3-day grace period: if `days_late` is 3 or less, the fee is 0.
- Otherwise the fee is 1% of `amount` for each day after the grace period
  (`days_late - 3` days), computed as `amount × days / 100` rounded down,
- but the fee is never more than 30% of `amount` (`amount × 30 / 100` rounded down).

Examples: `late_fee(10000, 3)` = 0, `late_fee(10000, 4)` = 100, `late_fee(999, 5)` = 19, `late_fee(10000, 100)` = 3000.

## 6. `points_earned(amount, tier)`

- `amount`: 0 to 50,000,000. `tier`: 0 (basic), 1 (silver) or 2 (gold).
- Points are earned only on whole 1,000-won units: first round `amount` down to a multiple of 1,000.
- Rates: basic 1%, silver 2%, gold 5% of that rounded amount, rounded down.
- Gold members also get a bonus of 500 points when the original `amount` is 100,000 or more.

Examples: `points_earned(1999, 0)` = 10, `points_earned(100000, 2)` = 5500, `points_earned(99999, 2)` = 4950.

## 7. `bulk_total(unit_price, qty)`

- `unit_price`: 0 to 100,000. `qty`: 0 to 400.
- Discount rate by quantity: 100 or more → 15%; 50 to 99 → 10%; 10 to 49 → 5%; fewer than 10 → 0%.
- Return `unit_price × qty` with the discount applied, rounded half up to a whole won
  (that is, `unit_price × qty × (100 − rate) / 100`, rounded half up).

Examples: `bulk_total(1001, 10)` = 9510 (10010 × 0.95 = 9509.5 → 9510), `bulk_total(100000, 400)` = 34000000.

## 8. `coupon_total(subtotal, kind, value)`

- `subtotal`: 0 to 10,000,000. `kind`: 0, 1 or 2. `value`: 0 to 10,000,000.
- Invalid: `kind` is 2 and `value` is not between 1 and 90 (inclusive).
- `kind` 0 (no coupon): return `subtotal`; `value` is ignored.
- `kind` 1 (fixed amount off): only applies when `subtotal` is 10,000 or more;
  then subtract `value`, but never go below 0. Below 10,000 the coupon is ignored.
- `kind` 2 (percent off): the discount is `subtotal × value / 100` rounded down,
  capped at 20,000. Return `subtotal` minus the discount.

Examples: `coupon_total(9999, 1, 500)` = 9999, `coupon_total(10000, 1, 50000)` = 0, `coupon_total(1000000, 2, 10)` = 980000.

## 9. `refund_amount(price, total_days, used_days)`

- `price`: 0 to 10,000,000. `total_days`: 1 to 366. `used_days`: 0 to `total_days`.
- Invalid: `used_days` greater than `total_days`.
- If `used_days` is 7 or less, refund the full `price`.
- Otherwise refund `price` minus the used part, where the used part is
  `price × used_days / total_days` rounded half up.

Examples: `refund_amount(30000, 30, 7)` = 30000, `refund_amount(30000, 30, 8)` = 22000, `refund_amount(100, 3, 2)` = 100 (used_days ≤ 7).

## 10. `last_installment(total, months)`

- `total`: 0 to 100,000,000. `months`: 1 to 36.
- Every month except the last pays the same amount: `total / months` rounded down
  to a multiple of 10 won (first divide and round down to a whole won, then round
  that down to a multiple of 10).
- The last month pays the rest: `total − (months − 1) × monthly`.
- Return the last month's payment.

Examples: `last_installment(1000, 3)` = 340 (monthly 330), `last_installment(5, 1)` = 5, `last_installment(100000000, 36)` = 2778050.
