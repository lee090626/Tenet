# Money-calculation tasks (corporate accounts)

Implement each function below exactly as specified.

General rules for every function:

- All inputs are whole numbers (integers). All money is in won (KRW), a whole number.
- Each input has an allowed range. If any input is outside its allowed range,
  the function must **throw an error** (any error type).
- For allowed inputs the function returns one whole number, exactly.
- "Round down" means floor. "Round half up" means .5 goes up (2.5 → 3).

---

## 1. `deposit_interest(principal, rate_bp, days)`

- `principal`: 0 to 1,000,000,000,000. `rate_bp` (annual rate in basis points,
  1 bp = 0.01%): 0 to 2,000. `days`: 0 to 366.
- Interest is `principal × rate_bp × days / (10,000 × 365)`, rounded down.

Examples: `deposit_interest(1000000, 350, 365)` = 35000,
`deposit_interest(123456789, 275, 31)` = 288347.

## 2. `contract_total(unit_price, qty)`

- `unit_price`: 0 to 1,000,000,000,000. `qty`: 0 to 1,000.
- A 3% volume discount applies to every order: return
  `unit_price × qty × 97 / 100`, rounded half up.

Examples: `contract_total(1000, 3)` = 2910, `contract_total(17, 1)` = 16 (16.49 → 16),
`contract_total(50, 1)` = 49 (48.5 → 49).
