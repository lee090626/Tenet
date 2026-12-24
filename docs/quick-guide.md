# Tenet in one page

A rule computes one answer from whole numbers. Tenet proves it for every
allowed input, or says what to change. This page is enough for most rules;
[writing-specs.md](writing-specs.md) has the rest.

```
# Delivery: free from 30000, else 2500 plus 100 for each started kilometer.
delivery(price, meters)
  need price <= 10000000
  need meters <= 50000
  steps = up(meters / 1000)
  price >= 30000 -> 0
  else -> 2500 + steps * 100
  promise answer <= 7500
  example delivery(29999, 1500) is 2700
```

A file holds any number of rules. Each starts with its name at the left edge;
its lines are indented, in this order:

| Line | Meaning |
|---|---|
| `need price <= 1000` | Inputs that break this are refused. Give every input a limit |
| `name = value` | Names a step for the lines below. All of these come before the first `->` line |
| `condition -> value` | The first line whose condition holds gives the answer |
| `else -> value` | The answer for the rest. Always the last answer line, also when it is the only one |
| `promise answer <= 7500` | Optional: proven for every input. Rules that call this one can count on it |
| `example fee(5) is 2` | Optional: a test |
| `# note` | Ignored |

## Values

| Write | Meaning |
|---|---|
| `+ - * ( )` | As usual |
| `a / b` | Divides and rounds down |
| `up(a / b)`, `round(a / b)` | Divides once and rounds up, or half up |
| `a mod b` | What is left after dividing |
| `min(a, b)`, `max(a, b)` | The smaller, the larger |
| `is`, `is not`, `<`, `<=`, `>`, `>=`, `and`, `or` | In conditions and `need` lines |
| `other_rule(a, b)` | The answer of another rule in the file |

A percent is `price * 3 / 100`; 2.5% is `price * 25 / 1000`. Steps of 100 are
`price / 100 * 100`.

There is no `if`, `return`, `? :`, loop or `{ }`. A value that depends on a
condition gets one answer line per case, or a rule of its own:

```
rate(level)
  need level <= 2
  level is 2 -> 10
  level is 1 -> 5
  else -> 0

member_price(price, level)
  need price <= 1000000
  need level <= 2
  else -> price - price * rate(level) / 100
```

## Numbers stay in range

Every step must fit, or the rule is refused:

- Values go from 0 to 4294967295. For larger ones put `with big numbers` at the
  end of the name line. It then reaches 18446744073709551615, and the rule can
  use only other rules with big numbers.
- `a - b` must not go below 0. Add `need b <= a`, or answer that case first:
  `b > a -> 0`. If answers may be negative, put `can be negative` at the end of
  the name line, and give each input a lower limit too.
  For both, write `can be negative with big numbers`, in this order.
- `a / b` needs `need b >= 1`, unless `b` is a number.

```
interest(amount, rate, days) with big numbers
  need amount <= 1000000000000
  need rate <= 2000
  need days <= 3650
  else -> amount * rate * days / 3650000

change(now, before) can be negative
  need now >= 0 and now <= 1000000
  need before >= 0 and before <= 1000000
  else -> now - before
```

## Checking

```bash
tenet check     # prove every rule; prints one example answer per line
tenet build     # prove, then write the library to dist/
```

`tenet check` lists every mistake it finds with the line and what to write
instead. Fix them all, then run it again.

[writing-specs.md](writing-specs.md) also has: lists (`prices[3]`,
`prices[n]`), decimals, choices and records (`type`), text answers, repeated
steps, several files, pages, and comparing two versions of a rule.
