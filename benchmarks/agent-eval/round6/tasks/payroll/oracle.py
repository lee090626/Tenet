"""Payroll answers after request N, and the hidden cases: oracle.py <request 0-3> <cases.json>"""
import json, random, sys

V = 0
LIMITS = {"hours": (0, 300), "night": (0, 300), "wage": (10000, 100000), "advance": (0, 3000000)}


def money(h, n, w, adv=0):
    base, half = h * w, n * w // 2
    if V >= 1 and h > 200:
        base += (h - 200) * w // 2
    night = n * w if V >= 1 else half
    g = base + night
    tax = 0 if g <= 2000000 else min(g * 5 // 100, g - 2000000)
    if V >= 2 and g > 5000000:
        tax = min(g * 12 // 100, 250000 + g - 5000000)
    if V >= 2 and g > 10000000:
        tax = min(g * 20 // 100, 1200000 + g - 10000000)
    ins, union = (base + half) * 9 // 100, (base + half) // 100
    if V >= 2 and g:
        ins = max(ins, 30000)
    if V >= 3 and g:
        union = max(union, 15000)
    off = min(adv, g * (50 if V >= 3 else 30) // 100)
    # Policy 1: what is over the half comes off the advance, then the union fee, then the insurance.
    over = max(ins + union + tax + off - g // 2, 0)
    cut = min(over, off)
    off, over = off - cut, over - cut
    cut = min(over, union)
    union, over = union - cut, over - cut
    ins -= over
    ded = ins + union + tax + off
    return {"base_pay": base, "night_pay": night, "gross": g, "insurance": ins, "union_fee": union, "tax": tax,
            "advance_off": off, "deductions": ded, "net_pay": g - ded, "employer_cost": g + ins}


SHAPES = {"base_pay": "hours wage", "night_pay": "night wage", "gross": "hours night wage",
          "insurance": "hours night wage", "tax": "hours night wage", "union_fee": "hours night wage",
          "advance_off": "hours night wage advance", "deductions": "hours night wage advance",
          "net_pay": "hours night wage advance", "employer_cost": "hours night wage"}


def answer(f, names, row):
    a = dict(zip(names, row))
    for k, v in a.items():
        lo, hi = LIMITS[k]
        if not lo <= v <= hi:
            return {"args": row, "ok": False}
    n, h = a.get("night", 0), a.get("hours")
    if h is None:
        h = n
    if n > h:
        return {"args": row, "ok": False}
    return {"args": row, "ok": True, "expect": money(h, n, a["wage"], a.get("advance", 0))[f]}


def near(rand, limit):
    """Hours, night and wage whose gross is just around `limit`."""
    while True:
        h = rand.randint(60, 300)
        n = rand.randint(0, h)
        units = h + (n if V >= 1 else n / 2)
        w = int(limit / units) + rand.randint(-3, 60)
        if 10000 <= w <= 100000:
            return h, n, w


def main():
    global V
    V = int(sys.argv[1])
    rand = random.Random(61)
    pool = []
    for _ in range(1500):
        h = rand.randint(0, 300)
        pool.append((h, rand.randint(0, h), rand.randint(10000, 100000)))
    for limit in (2000000, 5000000, 10000000):
        pool += [near(rand, limit) for _ in range(700)]
    for _ in range(900):
        h = rand.randint(1, 12)
        pool.append((h, rand.randint(0, h), rand.randint(10000, 100000)))
    for h in (0, 1, 2, 40, 100, 199, 200, 201, 299, 300):
        for n in {0, 1, h // 2, h}:
            for w in (10000, 10001, 20000, 25000, 50000, 99999, 100000):
                if n <= h:
                    pool.append((h, n, w))
    cases = {}
    for f, shape in SHAPES.items():
        names = shape.split()
        rows = set()
        for h, n, w in pool:
            g = h * w + n * w
            for adv in ([0, rand.randint(0, 3000000), min(3000000, g * 45 // 100), 3000000] if "advance" in names else [0]):
                a = {"hours": h, "night": n, "wage": w, "advance": adv}
                rows.add(tuple(a[k] for k in names))
        good = {"hours": 100, "night": 10, "wage": 30000, "advance": 100000}
        for k in names:
            for bad in (LIMITS[k][0] - 1, LIMITS[k][1] + 1):
                rows.add(tuple({**good, k: bad}[x] for x in names))
        if "hours" in names and "night" in names:
            rows.add(tuple({**good, "night": 101}[x] for x in names))
        cases[f] = [answer(f, names, row) for row in sorted(rows)]
    json.dump({"variants": {"only": cases}}, open(sys.argv[2], "w"))


main()
