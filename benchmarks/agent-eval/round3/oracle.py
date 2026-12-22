"""Round 3: changing working rules. Run: python3 round3/oracle.py cases.json [--before]

`--before` writes cases for the rules as they were (start.js, start.ax).
Each case also says whether the change moves its answer (`moved`).
"""
import itertools, json, random, sys


class Invalid(ValueError):
    pass


def rng(x, lo, hi):
    if not lo <= x <= hi:
        raise Invalid


def rules(new):
    top = 3 if new else 2
    rate = [0, 3, 5, 7]

    def member_rate(tier):
        rng(tier, 0, top)
        return rate[tier]

    def goods(price, qty, tier):
        rng(price, 0, 100_000); rng(qty, 1, 100)
        return price * qty * (100 - member_rate(tier)) // 100

    def shipping(subtotal, remote, free=50_000):
        rng(subtotal, 0, 10_000_000); rng(remote, 0, 1)
        return (0 if subtotal >= free else 3000) + 2500 * remote

    def order_total(price, qty, tier, remote):
        amount = goods(price, qty, tier)
        if not new:
            return amount + shipping(amount, remote)
        amount -= amount % 10
        return amount + shipping(amount, remote, 30_000 if tier >= 2 else 50_000)

    def points(price, qty, tier):
        percent, cap = (2, 10_000) if new and tier >= 2 else (1, 5000)
        return min(goods(price, qty, tier) * percent // 100, cap)

    def refund(price, qty, tier, days):
        rng(days, 0, 365)
        amount = goods(price, qty, tier)
        if days <= 7:
            return amount
        if new and days <= 14:
            return amount * 80 // 100
        return amount // 2 if days <= 30 else 0

    def late_fee(amount, days):
        rng(amount, 0, 10_000_000); rng(days, 0, 365)
        return amount * min(max(days - 3, 0) if new else days, 30) * 5 // 10_000

    def first_installment(amount, months):
        rng(amount, 0, 10_000_000); rng(months, 1, 24)
        return amount - amount // months * (months - 1)

    return [member_rate, goods, shipping, order_total, points, refund, late_fee, first_installment]


PRICE = [0, 1, 9, 99, 101, 9999, 10_000, 10_333, 30_000, 31_579, 32_258, 50_000, 51_547, 99_999, 100_000, 100_001]
QTY = [0, 1, 2, 3, 7, 10, 99, 100, 101]
TIER = [-1, 0, 1, 2, 3, 4]
REMOTE = [-1, 0, 1, 2]
DAYS = [-1, 0, 1, 2, 3, 4, 7, 8, 14, 15, 29, 30, 31, 32, 33, 34, 365, 366]
AMOUNT = [0, 1, 29_999, 30_000, 49_999, 50_000, 123_457, 9_999_999, 10_000_000, 10_000_001]
MONTHS = [0, 1, 2, 3, 7, 12, 24, 25]
INPUTS = {
    "member_rate": [TIER],
    "goods": [PRICE, QTY, TIER],
    "shipping": [AMOUNT, REMOTE],
    "order_total": [PRICE, QTY, TIER, REMOTE],
    "points": [PRICE, QTY, TIER],
    "refund": [PRICE, [0, 1, 3, 100, 101], TIER, DAYS],
    "late_fee": [AMOUNT, DAYS],
    "first_installment": [AMOUNT, MONTHS],
}


def answer(fn, args):
    try:
        return fn(*args)
    except Invalid:
        return None


if __name__ == "__main__":
    r = random.Random(11)
    before, after = ({f.__name__: f for f in rules(new)} for new in (False, True))
    asked = before if "--before" in sys.argv else after
    out = {}
    for name, edges in INPUTS.items():
        tried = set(itertools.product(*edges))
        if len(edges) > 1:
            for _ in range(2000):
                tried.add(tuple(r.choice(e) if r.random() < 0.3 else r.randint(max(e[0], 0), e[-1]) for e in edges))
        out[name] = []
        for args in sorted(tried):
            expect = answer(asked[name], args)
            case = {"args": list(args), "ok": expect is not None}
            if expect is not None:
                case["expect"] = expect
            case["moved"] = answer(before[name], args) != answer(after[name], args)
            out[name].append(case)
    json.dump(out, open(sys.argv[1], "w"))
    every = [c for cases in out.values() for c in cases]
    print(len(every), "cases,", sum(c["moved"] for c in every), "moved by the change")
    # The examples in tasks.md.
    for name, args, expect in [
        ("goods", (9999, 3, 3), 27897),
        ("order_total", (10333, 3, 2, 1), 34940),
        ("order_total", (9999, 3, 3, 0), 30890),
        ("points", (100000, 10, 3), 10000),
        ("refund", (9999, 1, 0, 14), 7999),
        ("late_fee", (1000000, 33), 15000),
    ]:
        assert after[name](*args) == expect, name
