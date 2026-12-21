"""Round 2: intermediates above 2**53. Run: python3 round2/oracle.py cases.json"""
import importlib.util, itertools, json, os, random, sys
_spec = importlib.util.spec_from_file_location("round1_oracle", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "round1", "oracle.py"))
_r1 = importlib.util.module_from_spec(_spec); _spec.loader.exec_module(_r1)
Invalid, rng, div_half_up, call = _r1.Invalid, _r1.rng, _r1.div_half_up, _r1.call

def deposit_interest(principal, rate_bp, days):
    rng(principal, 0, 10**12); rng(rate_bp, 0, 2000); rng(days, 0, 366)
    return principal * rate_bp * days // (10000 * 365)

def contract_total(unit_price, qty):
    rng(unit_price, 0, 10**12); rng(qty, 0, 1000)
    return div_half_up(unit_price * qty * 97, 100)

TASKS = {
    "deposit_interest": (deposit_interest,
        [[0, 1, 365, 999_999_999_999, 10**12, 10**12 + 1, 987_654_321_987],
         [0, 1, 275, 1999, 2000, 2001], [0, 1, 31, 365, 366, 367]],
        [(0, 10**12), (0, 2000), (0, 366)]),
    "contract_total": (contract_total,
        [[0, 1, 17, 50, 999_999_999_999, 10**12, 10**12 + 1, 123_456_789_017],
         [0, 1, 2, 999, 1000, 1001]],
        [(0, 10**12), (0, 1000)]),
}

if __name__ == "__main__":
    r = random.Random(7); out = {}
    for name, (fn, edges, ranges) in TASKS.items():
        seen, cases = set(), []
        for a in itertools.product(*edges):
            seen.add(a); cases.append(call(fn, list(a)))
        for _ in range(3000):
            a = tuple(r.choice(e) if r.random() < 0.15 else r.randint(lo, hi) for (lo, hi), e in zip(ranges, edges))
            if a not in seen: seen.add(a); cases.append(call(fn, list(a)))
        out[name] = cases
    json.dump(out, open(sys.argv[1], "w"))
    for n, c in out.items(): print(n, len(c), "valid", sum(x["ok"] for x in c))
    assert deposit_interest(1000000, 350, 365) == 35000
    assert deposit_interest(123456789, 275, 31) == 288347, deposit_interest(123456789, 275, 31)
    assert contract_total(1000, 3) == 2910 and contract_total(17, 1) == 16 and contract_total(50, 1) == 49
    print("examples ok")
