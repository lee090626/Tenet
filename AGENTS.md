# synthetix

Run `scripts/check.sh` before finishing a change (fmt + `cargo test --locked --workspace`, doctests included; stops at the first failure, exit ≠ 0). Give it to the `implementer` agent as its check command.
