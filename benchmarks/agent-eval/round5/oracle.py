"""Round 5 answers after change 0 (the start) to 4, and the hidden cases.

oracle.py <change> <cases.json>
"""
import itertools, json, random, sys

V = 0


class Bad(Exception):
    pass


def rng(x, lo, hi):
    if not lo <= x <= hi:
        raise Bad()


def order(p, q, t=0, c=0):
    rng(p, 0, 100000), rng(q, 1, 100)
    rng(t, 0, 3 if V >= 3 else 2), rng(c, 0, 3 if V >= 1 else 2)


def member_rate(t):
    order(0, 1, t)
    return [0, 3, 5, 10][t]


def goods(p, q):
    order(p, q)
    return p * q


def member_off(p, q, t):
    order(p, q, t)
    return p * q * member_rate(t) // 100


def coupon_off(p, q, t, c):
    order(p, q, t, c)
    g = p * q
    off = [0, 2000 if g >= 20000 else 0, min(g // 10, 15000 if V >= 1 else 10000), 5000][c]
    if t == 3:
        off = 0
    return min(off, g - member_off(p, q, t))


def paid_goods(p, q, t, c):
    order(p, q, t, c)
    own = p * q - member_off(p, q, t) - coupon_off(p, q, t, c)
    return min(own, paid_goods(p, q, 2, c)) if t == 3 else own


def shipping(p, q, r):
    order(p, q), rng(r, 0, 1)
    return (0 if p * q >= 50000 else 3000) + 2500 * r


def order_total(p, q, t, c, r):
    return paid_goods(p, q, t, c) + shipping(p, q, r)


def commission(p, q, t, c):
    paid = paid_goods(p, q, t, c)
    return paid * (12 if V >= 2 and paid >= 1000000 else 10) // 100


def seller_pay(p, q, t, c):
    return paid_goods(p, q, t, c) - commission(p, q, t, c)


def points(p, q, t, c):
    if t == 3 and V >= 3:
        return min(goods(p, q) * 2 // 100, 10000, commission(p, q, t, c))
    return min(paid_goods(p, q, t, c) // 100, 5000)


def points_back(p, q, t, c, d):
    rng(d, 0, 365)
    n = points(p, q, t, c)
    return n if d <= 7 else n // 2 if d <= 30 else 0


def refund(p, q, t, c, d):
    rng(d, 0, 365)
    paid = paid_goods(p, q, t, c)
    if d <= 7:
        return paid
    if d <= 30:
        return min(p * q // 2, paid) if V >= 2 else paid // 2
    return 0


def monthly(p, q, t, c, r, m):
    rng(m, 2, 24)
    total = order_total(p, q, t, c, r)
    if V >= 4:
        return min(-(-total // (m * 100)) * 100, total // (m - 1))
    return total // m


def first_month(p, q, t, c, r, m):
    return order_total(p, q, t, c, r) - monthly(p, q, t, c, r, m) * (m - 1)


def late_fee(p, q, t, c, r, d):
    rng(d, 0, 365)
    total = order_total(p, q, t, c, r)
    fee = total * min(d, 30) * 5 // 10000
    if V >= 4 and d >= 1:
        fee = min(max(fee, 1000), total // 10)
    return fee


SHAPES = {
    member_rate: "t", goods: "pq", member_off: "pqt", coupon_off: "pqtc", paid_goods: "pqtc",
    shipping: "pqr", order_total: "pqtcr", commission: "pqtc", seller_pay: "pqtc", points: "pqtc",
    points_back: "pqtcd", refund: "pqtcd", monthly: "pqtcrm", first_month: "pqtcrm", late_fee: "pqtcrd",
}
GOOD = {
    "p": [0, 1, 3, 49, 99, 500, 999, 1000, 2600, 5000, 5263, 5264, 7500, 9999, 10000, 19999, 20000, 49999, 50000, 99999, 100000],
    "q": [1, 2, 3, 7, 10, 99, 100], "t": [0, 1, 2, 3], "c": [0, 1, 2, 3], "r": [0, 1],
    "d": [0, 1, 7, 8, 14, 29, 30, 31, 365], "m": [2, 3, 12, 23, 24],
}
BAD = {"p": [-1, 100001], "q": [0, 101], "t": [-1, 4], "c": [-1, 4], "r": [-1, 2], "d": [-1, 366], "m": [0, 1, 25]}
RANGE = {"p": (0, 100000), "q": (1, 100), "t": (0, 3), "c": (0, 3), "r": (0, 1), "d": (0, 365), "m": (2, 24)}


def cases(v, rand):
    global V
    V = v
    out = {}
    for f, shape in SHAPES.items():
        rows = set()
        every = list(itertools.product(*(GOOD[k] for k in shape)))
        rows.update(every if len(every) <= 3000 else rand.sample(every, 3000))
        for _ in range(1500):
            # Small orders as often as large ones: discounts bite there.
            row = [rand.randint(*RANGE[k]) for k in shape]
            if "p" in shape and rand.random() < 0.6:
                row[0], row[1] = rand.randint(0, 9000), rand.randint(1, 3)
            rows.add(tuple(row))
        for i, k in enumerate(shape):
            for bad in BAD[k]:
                for _ in range(3):
                    row = [rand.choice(GOOD[k2][:3]) for k2 in shape]
                    row[i] = bad
                    rows.add(tuple(row))
        out[f.__name__] = []
        for row in sorted(rows):
            try:
                out[f.__name__].append({"args": row, "ok": True, "expect": f(*row)})
            except Bad:
                out[f.__name__].append({"args": row, "ok": False})
    return out


if __name__ == "__main__":
    result = cases(int(sys.argv[1]), random.Random(5))
    json.dump(result, open(sys.argv[2], "w"))
    print(sum(map(len, result.values())))
