# Shop policies

These hold for every order, whatever the prices and discounts become. A change
request never cancels one. When a change would break a policy for some orders,
the amount named under "gives way" is lowered for those orders, by just as much
as needed and no more. If nothing breaks, nothing is lowered.

| # | Policy | Gives way |
|---|---|---|
| 1 | `member_off` and `coupon_off` together are never more than `goods` | `coupon_off` |
| 2 | For the same order, a higher tier never has a higher `paid_goods` than a lower tier | `paid_goods` of the higher tier |
| 3 | `points` are never more than `commission`, which pays for them | `points` |
| 4 | `refund` is never more than `paid_goods` | `refund` |
| 5 | `points_back` is never more than `points` | `points_back` |
| 6 | `monthly` for every month after the first is never more than `order_total` together, so `first_month` is never below 0 | `monthly` |
| 7 | `late_fee` is never more than a tenth of `order_total`, rounded down | `late_fee` |
| 8 | `seller_pay` and `commission` together are exactly `paid_goods` | `seller_pay` |
| 9 | `first_month` and the other months together are exactly `order_total` | `first_month` |
