"""Deadline answers after request N, and the hidden cases: oracle.py <request 0-3> <cases.json>
Each case carries `now`, the second the first reading of the clock falls in."""
import json, random, sys

V = int(sys.argv[1])
DAY, LAST = 86400, 4000000000
EARLY = 1782864000


def coupon_price(now, price, expires):
    if now > expires:
        return price
    percent = 15 if V >= 2 and 17 * 3600 <= now % DAY < 19 * 3600 else 10
    return price - price * percent // 100


def late_fee(now, amount, due):
    late = now - due
    if late <= (3 * DAY if V >= 1 else 0):
        return 0
    return min(amount * -(-late // DAY) // 100, amount // 5)


def total_due(now, amount, due):
    return amount + late_fee(now, amount, due)


def trial_left(now, started):
    if started > now:
        return None
    days = 30 if V >= 3 and started < EARLY else 14
    return max(started + days * DAY - now, 0)


def trial_over(now, started):
    left = trial_left(now, started)
    return None if left is None else int(left == 0)


def main():
    rand = random.Random(63)
    moments = [EARLY + rand.randint(-60 * DAY, 60 * DAY) for _ in range(900)]
    moments += [rand.randint(40 * DAY, LAST - 40 * DAY) for _ in range(300)]
    midnight = [rand.randint(15000, 40000) * DAY for _ in range(120)]
    moments += [m + s for m in midnight for s in (61199, 61200, 61201, 68398, 68399, 68400, 0)]
    # A second reading, one second later, would cross into or out of a limit here.
    gaps = [0, 1, -1, DAY, DAY - 1, DAY + 1, 3 * DAY - 1, 3 * DAY, 3 * DAY + 1, 4 * DAY, 4 * DAY + 1, 14 * DAY - 1,
            14 * DAY, 14 * DAY + 1, 20 * DAY, 21 * DAY, 30 * DAY - 1, 30 * DAY, 30 * DAY + 1]
    amounts = [0, 1, 5, 7, 99, 100, 101, 999, 1000, 33333, 999999, 1000000]
    cases = {}
    for f in (coupon_price, late_fee, total_due):
        rows = set()
        for now in moments:
            for gap in rand.sample(gaps, 2) + [rand.randint(-5 * DAY, 25 * DAY)]:
                rows.add((now, rand.choice(amounts + [rand.randint(0, 1000000)] * 6), min(max(now - gap, 0), LAST)))
        out = [{"now": n, "args": [a, t], "ok": True, "expect": f(n, a, t)} for n, a, t in sorted(rows)]
        for a, t in ((-1, 5), (1000001, 5), (10, -1), (10, LAST + 1)):
            out.append({"now": EARLY, "args": [a, t], "ok": False})
        cases[f.__name__] = out
    for f in (trial_left, trial_over):
        rows = set()
        for now in moments:
            for gap in rand.sample(gaps, 2) + [rand.randint(-2 * DAY, 35 * DAY)]:
                rows.add((now, min(max(now - gap, 0), LAST)))
        for edge in (EARLY - 1, EARLY, EARLY + 1):
            rows.update((edge + g, edge) for g in gaps if g >= 0)
        out = []
        for now, t in sorted(rows):
            got = f(now, t)
            out.append({"now": now, "args": [t], "ok": got is not None, **({} if got is None else {"expect": got})})
        out += [{"now": EARLY, "args": [t], "ok": False} for t in (-1, LAST + 1)]
        cases[f.__name__] = out
    json.dump({"variants": {"only": cases}}, open(sys.argv[2], "w"))


main()
