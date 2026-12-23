# Tenet

A rule:

```
# Half of the price, at most 5000.
half(price)
  need price <= 1000000
  price > 10000 -> 5000
  else -> price / 2
```

There is no other guide. The errors of `./tenet check` say what else is possible.
