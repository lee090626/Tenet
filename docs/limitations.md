# Support scope and known limitations

This page describes what the current Tenet release supports and what it
does not. The language itself is described in
[writing-specs.md](writing-specs.md).

## Supported

- **Platforms:** CLI binaries for Linux x64, Windows x64, macOS arm64, and
  macOS x64. The VSCode extension bundles all four CLIs.
- **Install:** GitHub Release assets, npm (`npm install -g tenet-lang`),
  and the VSCode extension (see [setup.md](setup.md)).
- **Values:** whole numbers from 0 to 4294967295; negative numbers
  (`can be negative`), decimals with 1 to 6 places (`with 2 decimals`),
  fixed-size lists up to 16 items (`prices[3]`), and text answers. Arithmetic must be provably
  in range (see [writing-specs.md](writing-specs.md)).
- **Rules:** `need` lines, `condition -> value` lines read top to bottom, and a
  final `else -> value`.
- **Web target:** `tenet.toml` projects with pages, state, buttons,
  persisted state with schema migration, effects declared with `effect` (see
  writing-specs.md), and adapters through the application boundary. Start one
  with `tenet new <dir>`.

## Known limitations

- **Hard proofs stop at a fixed amount of work.** Promise checks and `tenet
  diff` count the solver's steps, so they stop at the same point on every
  computer. A promise that needs more fails as `is not proven`.
- **The rule decides what is correct.** Tenet proves the app computes
  exactly what the rule says; whether the rule matches your intent is for you
  to read and judge.
- **Old syntax removed from user files.** Property-only results (`ensures`)
  exist in the engine but have no simple syntax yet. Tables (`table of`) keep
  rows on the page but cannot be passed to a rule; add each row's numbers into
  running totals instead (see examples/group-settle).
- **A rule that repeats or recurses cannot be called from another rule.** It
  answers on its own (`repeat` in examples/repeat, self-calls in
  examples/recursion), but a rule that calls it fails with `unknown contract
  call`.
- **Some promises are true but cannot be proven.** Of a rule that repeats, the
  proof knows one step, so a promise can compare `n` steps with `n + 1` but not
  with any other number. Of a list of any length it knows the totals and how two
  totals compare item by item. A promise that needs more, or that the solver
  cannot decide in time, fails as `is not proven`. A promise cannot name a rule
  that answers a list or takes both a list and a record, and rules that can be negative do not mix with rules that
  cannot. `--lean` does not cover promises: they rest on Z3.
- **Some number forms do not mix.** A button passes values only to a rule with
  the same decimal places, and a rule uses a rule from another file only with
  the same places; pages calculate only with values that cannot be negative.
  Rules that repeat, call themselves or take a list of any length cannot have
  decimals.
- **Text answers are for pages.** A rule with text answers that are not in a
  `type` cannot be used by another rule, and `contracts.js` returns the answer's
  position, not the text. Texts in a `type` (`type Grade = "A" | "B"`) can be
  used by rules, and a page reaches them through a text state (see
  writing-specs.md). The browser maps that text to its place; the mapping is
  tested, not proven.
- **Settling is not the fewest transfers.** `settle` uses at most n - 1
  transfers, not always the fewest. Its proof is in Lean and covers the formula;
  that the generated code matches the formula is checked by tests, not proven.
- **Effects are unproven host calls.** An effect takes and answers `u32`,
  `i32`, or `bool` only, and runs only from a page's `when` line. Axiom checks
  the answer's type, not whether it is true; the build reports effects as
  `UNVERIFIED`. The language has no error values: a failed answer leaves the
  page unchanged, and the transition reads `FAILED`.
- **Headless runs need Node.js.** `tenet run <project> --action` runs the
  generated page under Node.js and rebuilds the project on each run.
- **Not validated with real users.** Ergonomics and error messages reflect
  internal testing only.
