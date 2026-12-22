# Change request: shop money rules

The rules file you were given works and is in use. Apply the changes below to it.
**Everything not mentioned must keep answering exactly as before**, including
which inputs throw. Keep every exported function, its name and its inputs in the same order.
All amounts are whole won. "Round down" means floor.

1. **New tier 3.** Tier 3 gets 7% off. Every function that takes a `tier` now accepts 0 to 3.
2. **Cheaper free shipping for tiers 2 and 3.** In `order_total`, tiers 2 and 3 get free base
   shipping from 30,000 instead of 50,000. The remote surcharge does not change.
   `shipping(subtotal, remote)` called on its own does not change.
3. **Round the goods amount in order totals.** In `order_total` only, the discounted goods amount
   is rounded down to a multiple of 10. Use this rounded amount both in the total and to decide
   free shipping. `goods`, `points` and `refund` keep the unrounded amount.
4. **More points for tiers 2 and 3.** They earn 2% of the goods amount, rounded down, at most
   10,000 points. Tiers 0 and 1 do not change.
5. **Refund step.** For 8 to 14 days, refund 80% of the goods amount, rounded down.
   Other days do not change.
6. **Late fee grace period.** The first 3 days are free: `days` of 3 or less costs 0, and after
   that only the days past the third are charged, at most 30 charged days. The rate does not change.

Examples after the change: `goods(9999, 3, 3)` = 27897, `order_total(10333, 3, 2, 1)` = 34940,
`order_total(9999, 3, 3, 0)` = 30890, `points(100000, 10, 3)` = 10000,
`refund(9999, 1, 0, 14)` = 7999, `late_fee(1000000, 33)` = 15000.
