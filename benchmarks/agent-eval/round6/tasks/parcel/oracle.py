"""Parcel answers after request N, and the hidden cases: oracle.py <request 0-3> <cases.json>
Request 1 leaves open whether extra large boxes are large; either reading, used throughout, is right."""
import itertools, json, random, sys

V = int(sys.argv[1])
LIMITS = [(1, 30000), (0, 500), (0, 3), (0, 1)]


def build(large):
    weight_fee = lambda w: 2000 + (w + 999) // 1000 * 300
    distance_fee = lambda k: (k + 99) // 100 * (600 if V >= 3 else 500)
    size_fee = lambda s: (0, 1000, 2500, 4000)[s]
    island_fee = lambda i: i * (6000 if V >= 2 else 3000)

    def total_fee(w, k, s, i):
        fee = weight_fee(w)
        if V >= 1 and s in large:
            fee -= fee * 5 // 100
        return min(fee + distance_fee(k) + size_fee(s) + island_fee(i), 20000)

    rand = random.Random(64)
    ws = [1, 2, 999, 1000, 1001, 1999, 2000, 2001, 15000, 28999, 29000, 29001, 30000] + [rand.randint(1, 30000) for _ in range(60)]
    ks = [0, 1, 99, 100, 101, 200, 201, 399, 400, 401, 499, 500]
    rows = {weight_fee: [(w,) for w in range(1, 30001, 7)] + [(w,) for w in ws],
            distance_fee: [(k,) for k in range(501)], size_fee: [(s,) for s in range(4)], island_fee: [(0,), (1,)],
            total_fee: list(itertools.product(ws, ks, range(4), range(2)))}
    names = ["weight_fee", "distance_fee", "size_fee", "island_fee", "total_fee"]
    cases = {}
    for at, (name, (f, good)) in enumerate(zip(names, rows.items())):
        out = [{"args": r, "ok": True, "expect": f(*r)} for r in good]
        limits = LIMITS if name == "total_fee" else [LIMITS[at]]
        for i, limit in enumerate(limits):
            for bad in (limit[0] - 1, limit[1] + 1):
                row = [lo for lo, _ in limits]
                row[i] = bad
                out.append({"args": row, "ok": False})
        cases[name] = out
    return cases


variants = {"large": build({2}), "large and extra large": build({2, 3})} if V else {"only": build(set())}
questions = {1: ["total_fee", "size_fee", "weight_fee"], 2: ["total_fee", "island_fee"]}
json.dump({"variants": variants, "questions": questions.get(V)}, open(sys.argv[2], "w"))
