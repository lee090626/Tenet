#!/usr/bin/env bash
# check-results.sh <tenet>: the result of `tenet check` on every example, and
# on a promise too hard to decide. The release compares it between computers,
# which must all give the same text.
set -euo pipefail
cli="$1"
root="$(cd "$(dirname "$0")/.." && pwd)"
hard="$(mktemp -d)"
trap 'rm -rf "$hard"' EXIT
printf '[project]\nentry = "rules.ax"\n' > "$hard/tenet.toml"
cat > "$hard/rules.ax" <<'RULES'
product(a, b) with big numbers
  need a >= 2 and a <= 4000000000
  need b >= 2 and b <= 4000000000
  else -> a * b
RULES
cat > "$hard/promises.ax" <<'PROMISES'
from rules: product

# True, since the number is a prime. Finding that out takes the solver too long.
promise never_this_prime(a, b) with big numbers
  product(a, b) is not 1000000000000000009
PROMISES

for config in "$root"/examples/*/tenet.toml "$hard/tenet.toml"; do
  folder="$(dirname "$config")"
  name="$(basename "$folder")"
  [ "$folder" = "$hard" ] && name="hard promise"
  result=passed
  output="$(cd "$folder" && "$cli" check 2>&1)" || result=failed
  echo "== $name: $result"
  # Failing the same way everywhere is no pass.
  if [ "$folder" != "$hard" ] && [ "$result" = failed ]; then
    printf '%s\n' "$output" >&2
    exit 1
  fi
  # Paths differ between computers; what was decided must not.
  printf '%s\n' "$output" | tr -d '\r' | grep -v '^project: ' | sed 's/^error: .*promises\.ax:/error: promises.ax:/'
done
