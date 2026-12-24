"""Deadline answers after request N, and the hidden cases: oracle.py <request 0-3> <cases.json>
Each case carries `now`, the second the first reading of the clock falls in."""
import json, random, sys

V = int(sys.argv[1])
DAY, LAST = 86400, 4000000000
EARLY = 1782864000


def coupon_price(now, price, expires):
    percent = 10 if now <= expires else 0
    if V >= 2:
        # 1970-01-01 was a Thursday, so Friday 22:00 is 1 day and 22 hours into each week.
        opens = (now // (7 * DAY)) * 7 * DAY + DAY + 22 * 3600
        if opens <= now < opens + 4 * 3600 and expires >= opens:
            percent = 15
    return price - min(price * percent // 100, 100000)


def late_fee(now, amount, due):
    late = now - due
    if late <= (3 * DAY if V >= 1 else 0):
        return 0
    days = -(-late // DAY)
    percent = sum(2 if V >= 1 and day > 10 else 1 for day in range(1, min(days, 40) + 1))
    return min(amount * percent // 100, amount // 5)


def total_due(now, amount, due):
    return amount + late_fee(now, amount, due)


def trial_left(now, started):
    if started > now:
        return None
    ends = started + (30 if V >= 3 and started < EARLY else 14) * DAY
    if V >= 3 and ends % DAY:
        ends += DAY - ends % DAY
    return max(ends - now, 0)


def trial_over(now, started):
    left = trial_left(now, started)
    return None if left is None else int(left == 0)


def main():
    rand = random.Random(63)
    moments = [EARLY + rand.randint(-60 * DAY, 60 * DAY) for _ in range(900)]
    moments += [rand.randint(40 * DAY, LAST - 40 * DAY) for _ in range(300)]
    fridays = [rand.randint(2200, 5700) * 7 * DAY + DAY for _ in range(150)]
    moments += [f + s for f in fridays for s in (79199, 79200, 79201, 86399, 86400, 93598, 93599, 93600, rand.randint(79200, 93599))]
    midnight = [rand.randint(15000, 40000) * DAY for _ in range(120)]
    moments += [m + s for m in midnight for s in (-1, 0, 1)]
    # A second reading, one second later, would cross into or out of a limit here.
    gaps = [0, 1, -1, DAY, DAY - 1, DAY + 1, 3 * DAY - 1, 3 * DAY, 3 * DAY + 1, 4 * DAY, 4 * DAY + 1, 10 * DAY, 10 * DAY + 1, 11 * DAY, 13 * DAY, 14 * DAY - 1,
            14 * DAY, 14 * DAY + 1, 20 * DAY, 21 * DAY, 30 * DAY - 1, 30 * DAY, 30 * DAY + 1]
    amounts = [0, 1, 5, 7, 99, 100, 101, 999, 1000, 33333, 999999, 1000000]
    cases = {}
    for f in (coupon_price, late_fee, total_due):
        rows = set()
        for now in moments:
            for gap in rand.sample(gaps, 2) + [rand.randint(-5 * DAY, 25 * DAY), rand.randint(0, 5 * 3600)]:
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
            rows.update((edge + g, edge) for g in gaps + [rand.randint(12 * DAY, 32 * DAY) for _ in range(200)] if g >= 0)
        out = []
        for now, t in sorted(rows):
            got = f(now, t)
            out.append({"now": now, "args": [t], "ok": got is not None, **({} if got is None else {"expect": got})})
        out += [{"now": EARLY, "args": [t], "ok": False} for t in (-1, LAST + 1)]
        cases[f.__name__] = out
    json.dump({"variants": {"only": cases}}, open(sys.argv[2], "w"))


main()
