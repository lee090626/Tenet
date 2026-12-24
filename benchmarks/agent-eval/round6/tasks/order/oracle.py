"""Order answers after request N, and the hidden cases: oracle.py <request 0-3> <cases.json>"""
import json, random, sys

V = int(sys.argv[1])
CREATED, SETTLED, SHIPPED, DELIVERED, CLOSED = range(5)
TOP = 10000000


def sound(s, price, paid, back):
    """The ranges and every policy that speaks of an order at rest."""
    if not (0 <= s <= 4 and 1 <= price <= TOP and 0 <= paid <= TOP and 0 <= back <= paid):
        return False
    if s == CREATED and paid:
        return False
    if s in (SETTLED, SHIPPED, DELIVERED) and paid != price:
        return False
    if s == CLOSED and paid not in (0, price):
        return False
    return back == 0 or (back >= 100 and s in (DELIVERED, CLOSED))


def step(action, s, price, paid, back, amount=None):
    if not sound(s, price, paid, back) or s == CLOSED:
        return None
    new = None
    if action == "pay" and s == CREATED and amount == price:
        new = (SETTLED, price, amount, back)
    elif action == "ship" and s == SETTLED:
        new = (SHIPPED, price, paid, back)
    elif action == "deliver" and s == SHIPPED:
        new = (DELIVERED, price, paid, back)
    elif action == "cancel" and s in (CREATED, SETTLED):
        new = (CLOSED, price, paid, paid)
    elif action == "cancel" and s in (SHIPPED, DELIVERED) and V >= 2:
        new = (CLOSED, price, paid, back + max(paid - back - 3000, 0))
    elif action == "refund" and s == DELIVERED and amount >= 1:
        total = back + amount if V >= 1 else amount
        if total <= paid:
            new = (CLOSED if V == 0 or paid - total < 1000 else DELIVERED, price, paid, total)
    elif action == "exchange" and V >= 3 and s == DELIVERED and 1 <= amount <= TOP:
        new = (SHIPPED, amount, paid + max(amount - price, 0), back + max(price - amount, 0))
    return new if new and sound(*new) else None


def case(action, row):
    new = step(action, *row)
    if new is None:
        return {"args": row, "ok": False}
    return {"args": row, "ok": True, "expect": dict(zip(("stage", "price", "paid", "refunded"), new))}


def main():
    rand = random.Random(62)
    actions = ["pay", "ship", "deliver", "cancel", "refund"] + (["exchange"] if V >= 3 else [])
    prices = [1, 2, 99, 100, 101, 999, 1000, 1001, 1099, 1100, 2999, 3000, 3001, 3099, 3100, 3101, 5000, 9999, TOP - 1, TOP]
    cases = {}
    for action in actions:
        rows = set()
        def add(s, price, paid, back):
            if action in ("pay", "refund", "exchange"):
                left = max(paid - back, 0)
                for amount in {0, 1, back, left - 1, left, left + 1, 99, 100, left - 999, left - 1000, paid, paid + 1, price, rand.randint(0, max(price, 1)), price - 1, price + 1, rand.randint(1, TOP), TOP, TOP + 1}:
                    if amount >= 0:
                        rows.add((s, price, paid, back, amount))
            else:
                rows.add((s, price, paid, back))
        some = prices + [rand.choice([rand.randint(1, 10000), rand.randint(1, TOP)]) for _ in range(4500)]
        for price in some:
            for s in range(5):
                paid = 0 if s == CREATED else price
                back = rand.choice([0, rand.randint(0, paid), max(paid - rand.randint(2900, 3100), 0)]) if s >= DELIVERED else 0
                add(s, price, paid, back)
        for price in prices:
            for s in range(-1, 6):
                for paid in {0, 1, price - 1, price, price + 1}:
                    for back in {0, 1, 99, 100, paid, paid + 1, max(paid - 1, 0)}:
                        add(s, price, paid, back)
        for bad in ((0, 0, 0, 0), (0, TOP + 1, 0, 0), (1, TOP + 1, TOP + 1, 0), (3, TOP + 1, TOP + 1, 5), (3, 5, 5, -1), (0, 5, -1, 0)):
            add(*bad)
        cases[action] = [case(action, row) for row in sorted(rows)]
    walks = []
    for _ in range(2000):
        price = rand.choice([rand.randint(1, 9000), rand.randint(1, TOP)])
        now, walk = (CREATED, price, 0, 0), []
        for _ in range(rand.randint(1, 12)):
            likely = {0: ["pay"] * 4, 1: ["ship"] * 4, 2: ["deliver"] * 4, 3: ["refund"] * 4 + ["exchange"] * 2, 4: []}[now[0]]
            action = rand.choice([a for a in likely + actions if a in actions])
            args = []
            if action == "pay":
                args = [rand.choice([price, price, price, rand.randint(0, price + 1)])]
            if action == "refund":
                left = now[2] - now[3]
                args = [rand.choice([left, rand.randint(1, max(left, 1)), rand.randint(1, max(left, 1)), left + 1])]
            if action == "exchange":
                args = [rand.choice([now[1], now[1] + rand.randint(1, 5000), rand.randint(1, now[1])])]
            new = step(action, *now, *args)
            walk.append({"action": action, "args": args, "expect": list(new) if new else None})
            now = new or now
        walks.append({"price": price, "steps": walk})
    json.dump({"variants": {"only": cases}, "walks": walks}, open(sys.argv[2], "w"))


main()
