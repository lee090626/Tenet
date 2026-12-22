#!/bin/sh
# Regenerate the hidden cases, rebuild the .ax runs and score every run.
# Usage: benchmarks/agent-eval/run.sh   (needs python3, node, and target/release/axiom)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
axiom="$here/../../target/release/tenet"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for round in round1 round2 round3; do
  python3 "$here/$round/oracle.py" "$work/$round-cases.json" >/dev/null
  for src in "$here/$round"/runs/* "$here/$round/reference.ax"; do
    name=$(basename "$src"); name=${name%.*}
    [ "$name" = reference ] && name=reference
    dir="$work/$round-$name"; mkdir -p "$dir/rules"
    echo '{"type":"module"}' > "$dir/package.json"
    case "$src" in
      *.js) cp "$src" "$dir/solution.js"; mod="$dir/solution.js" ;;
      *.ax)
        cp "$src" "$dir/rules/rules.ax"
        printf '[project]\nentry = "rules.ax"\nemit = "js"\n' > "$dir/rules/tenet.toml"
        (cd "$dir/rules" && "$axiom" build >/dev/null)
        mod="$dir/rules/dist/contracts.js" ;;
    esac
    printf '%s %-10s ' "$round" "$name"
    node "$here/score.mjs" "$work/$round-cases.json" "$mod" | grep SUMMARY
  done
done
