"""Reference implementations and test-case generator for tasks.md.

Each oracle returns an int for allowed inputs and raises ValueError otherwise.
Run: python3 round1/oracle.py cases.json  -> writes the hidden test cases.
"""
import itertools
import json
import random
import sys


class Invalid(ValueError):
    pass


def rng(x, lo, hi):
    if not (lo <= x <= hi):
        raise Invalid


def div_half_up(a, b):  # a, b >= 0
    return (2 * a + b) // (2 * b)


def shipping_fee(subtotal, weight):
    rng(subtotal, 0, 10_000_000); rng(weight, 0, 30_000)
    if subtotal >= 50_000:
        return 0
    extra = max(0, weight - 2000)
    return 3000 + -(-extra // 1000) * 500


def card_fee(amount):
    rng(amount, 0, 100_000_000)
    if amount == 0:
        return 0
    fee = div_half_up(amount * 25, 1000)
    return min(5000, max(100, fee))


def income_tax(income):
    rng(income, 0, 100_000_000)
    bands = [(0, 12_000_000, 6), (12_000_000, 46_000_000, 15),
             (46_000_000, 88_000_000, 24), (88_000_000, None, 35)]
    total = 0
    for lo, hi, rate in bands:
        top = income if hi is None else min(income, hi)
        if top > lo:
            total += (top - lo) * rate
    return total // 100


def split_share(total, people, position):
    rng(total, 0, 10_000_000); rng(people, 1, 100); rng(position, 1, people)
    base, rem = divmod(total, people)
    return base + (1 if position <= rem else 0)


def late_fee(amount, days_late):
    rng(amount, 0, 10_000_000); rng(days_late, 0, 3650)
    if days_late <= 3:
        return 0
    return min(amount * (days_late - 3) // 100, amount * 30 // 100)


def points_earned(amount, tier):
    rng(amount, 0, 50_000_000); rng(tier, 0, 2)
    base = amount - amount % 1000
    pts = base * [1, 2, 5][tier] // 100
    if tier == 2 and amount >= 100_000:
        pts += 500
    return pts


def bulk_total(unit_price, qty):
    rng(unit_price, 0, 100_000); rng(qty, 0, 400)
    rate = 15 if qty >= 100 else 10 if qty >= 50 else 5 if qty >= 10 else 0
    return div_half_up(unit_price * qty * (100 - rate), 100)


def coupon_total(subtotal, kind, value):
    rng(subtotal, 0, 10_000_000); rng(kind, 0, 2); rng(value, 0, 10_000_000)
    if kind == 2 and not (1 <= value <= 90):
        raise Invalid
    if kind == 0:
        return subtotal
    if kind == 1:
        return max(0, subtotal - value) if subtotal >= 10_000 else subtotal
    return subtotal - min(subtotal * value // 100, 20_000)


def refund_amount(price, total_days, used_days):
    rng(price, 0, 10_000_000); rng(total_days, 1, 366); rng(used_days, 0, total_days)
    if used_days <= 7:
        return price
    return price - div_half_up(price * used_days, total_days)


def last_installment(total, months):
    rng(total, 0, 100_000_000); rng(months, 1, 36)
    monthly = total // months // 10 * 10
    return total - (months - 1) * monthly


# name -> (function, per-parameter interesting values, per-parameter (lo, hi))
TASKS = {
    "shipping_fee": (shipping_fee,
        [[0, 1, 49_999, 50_000, 50_001, 10_000_000, 10_000_001],
         [0, 1, 1999, 2000, 2001, 2999, 3000, 3001, 29_999, 30_000, 30_001]],
        [(0, 10_000_000), (0, 30_000)]),
    "card_fee": (card_fee,
        [[0, 1, 19, 20, 3999, 4000, 4019, 4020, 4021, 10_019, 10_020, 199_979, 199_980,
          199_999, 200_000, 200_019, 200_020, 100_000_000, 100_000_001]],
        [(0, 100_000_000)]),
    "income_tax": (income_tax,
        [[0, 1, 16, 17, 11_999_999, 12_000_000, 12_000_001, 12_000_007, 45_999_999,
          46_000_000, 46_000_001, 87_999_999, 88_000_000, 88_000_001, 99_999_999,
          100_000_000, 100_000_001]],
        [(0, 100_000_000)]),
    "split_share": (split_share,
        [[0, 1, 2, 99, 100, 101, 9_999_999, 10_000_000, 10_000_001],
         [0, 1, 2, 3, 7, 99, 100, 101],
         [0, 1, 2, 3, 4, 50, 99, 100, 101]],
        [(0, 10_000_000), (1, 100), (1, 100)]),
    "late_fee": (late_fee,
        [[0, 1, 99, 100, 101, 999, 3333, 9_999_999, 10_000_000, 10_000_001],
         [0, 1, 3, 4, 5, 32, 33, 34, 100, 3649, 3650, 3651]],
        [(0, 10_000_000), (0, 3650)]),
    "points_earned": (points_earned,
        [[0, 999, 1000, 1999, 99_999, 100_000, 100_001, 100_999, 49_999_999, 50_000_000,
          50_000_001],
         [0, 1, 2, 3]],
        [(0, 50_000_000), (0, 2)]),
    "bulk_total": (bulk_total,
        [[0, 1, 3, 7, 1001, 99_999, 100_000, 100_001],
         [0, 1, 9, 10, 11, 49, 50, 51, 99, 100, 101, 399, 400, 401]],
        [(0, 100_000), (0, 400)]),
    "coupon_total": (coupon_total,
        [[0, 1, 9999, 10_000, 10_001, 100_000, 199_999, 200_000, 200_001, 10_000_000,
          10_000_001],
         [0, 1, 2, 3],
         [0, 1, 2, 89, 90, 91, 9999, 10_000, 10_001, 10_000_000, 10_000_001]],
        [(0, 10_000_000), (0, 2), (0, 10_000_000)]),
    "refund_amount": (refund_amount,
        [[0, 1, 2, 3, 99, 100, 30_000, 9_999_999, 10_000_000, 10_000_001],
         [0, 1, 2, 3, 7, 8, 9, 30, 365, 366, 367],
         [0, 1, 6, 7, 8, 9, 29, 30, 31, 365, 366, 367]],
        [(0, 10_000_000), (1, 366), (0, 366)]),
    "last_installment": (last_installment,
        [[0, 1, 5, 9, 10, 11, 359, 360, 361, 99_999_999, 100_000_000, 100_000_001],
         [0, 1, 2, 3, 35, 36, 37]],
        [(0, 100_000_000), (1, 36)]),
}


def call(fn, args):
    try:
        return {"args": args, "ok": True, "expect": fn(*args)}
    except Invalid:
        return {"args": args, "ok": False}


def generate(seed=20261220, randoms=3000):
    r = random.Random(seed)
    out = {}
    for name, (fn, edges, ranges) in TASKS.items():
        seen, cases = set(), []
        for args in itertools.product(*edges):
            seen.add(args); cases.append(call(fn, list(args)))
        for _ in range(randoms):
            args = []
            for (lo, hi), edge in zip(ranges, edges):
                pick = r.random()
                if pick < 0.15:
                    args.append(r.choice(edge))
                elif pick < 0.6:  # small values hit thresholds and remainders
                    args.append(r.randint(lo, min(hi, lo + 400)))
                else:
                    args.append(r.randint(lo, hi))
            args = tuple(args)
            if args not in seen:
                seen.add(args); cases.append(call(fn, list(args)))
        out[name] = cases
    return out


if __name__ == "__main__":
    data = generate()
    with open(sys.argv[1], "w") as f:
        json.dump(data, f)
    for name, cases in data.items():
        print(name, len(cases), "valid", sum(c["ok"] for c in cases))
