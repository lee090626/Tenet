# Tenet

English · [한국어](README.ko.md)

> **Catch mistakes in your AI's price and fee rules when you save.**

![Tenet in VS Code: a bill-splitting rule may divide by zero, one added line fixes it, and saving clears the error](editors/vscode/images/demo.gif)

Tenet is a language that AI coding agents write, for the parts of a codebase
that must always give the same answer: prices, fees, splits, limits. The agent
writes a rule, `tenet` proves it for **every allowed input** with the Z3 SMT
solver or refuses it, and the rule becomes an ordinary library for JS/TS, Rust,
Python or Go, or WebAssembly.

**Status: stable (8.0.0).** The tool works end to end and is released for
Linux, Windows and macOS. It does not meet all of [its goals](#what-it-is-for)
yet, and whether it helps agents is not shown: see
[the experiment](#an-experiment-do-coding-agents-need-this) and
[What I learned](#what-i-learned).

> **Renamed in 7.0:** Synthetix and the `axiom` command are now **Tenet**: the `tenet` command, `tenet.toml`, `tenet.*` VS Code settings and the npm package `tenet-lang`. The old names still work: the `axiom` command (installed by npm), `synthetix.toml`, `synthetix.*` settings and the `synthetix-cli` npm package.

---

## What it is for

**Good results from weak AI models.** When a small, cheap model says it is done,
it should be right. The language as it is today works toward that in three ways:

1. **Deterministic.** The same input gives the same answer, wherever and
   whenever it runs. A rule cannot read a clock, a random number, a file or the
   network.
2. **Easy for weak models.** A small, cheap model should be able to write a
   correct rule in a few tries: a small language, one way to write each thing,
   and errors that say what to change.
3. **Speed and memory come after that.** They matter, but never at the cost of
   the first two.

Where it falls short today:

- **The weakest model tested is Haiku.** Nothing smaller has been tried.
- **Nothing shows it beats plain JS.** So the direction is changing: instead of
  growing a new language, the next step is to check calculation functions in the
  TypeScript agents already write well, with the same engine. TypeScript
  is only the first step: Python comes next, then more languages and more kinds
  of code. A first version, `tenet prove`, is in this repository but not
  released, and nothing shows yet that it helps an agent; see
  [what it reads](docs/design/prover.md) and the [roadmap](docs/design/roadmap.md) (both Korean). `.ax` keeps working
  and its bugs still get fixed.

---

## 30 seconds

A rule:

```
# What each person pays: total split evenly, rounded up to 100 won.
per_person(total, people)
  need total <= 10000000
  need people >= 1 and people <= 50
  each = up(total / people)
  else -> up(each / 100) * 100
```

Build it:

```bash
cd my-app && tenet init rules --emit js && cd rules && tenet build
```

```
verified: per_person
proof_result: VERIFIED
```

Use it from the app like any other function:

```js
import { per_person } from "./rules/dist/contracts.js";
per_person(10001, 3); // 3400
per_person(10001, 0); // throws RangeError: per_person: input violates a requires clause
```

Before writing the code, `tenet` proved that the answer is the rule's answer for
every `total` and `people` the `need` lines allow, and that no step overflows.

---

## How it works

```text
 .ax rule ──► axiom-parser ──► contract IR
                                   │
                                   ▼
                  axiom-synth: the answer as the rule writes it
                                   │ expression (AMI)
                                   ▼
                  axiom-verify: Z3 query  ∃x. expression(x) ≠ rule(x)
                                   │ UNSAT = proven for all inputs
                                   ▼
            emitters: WASM (direct binary) · JS/TS · Rust · Python · Go
```

- **Rules with written answers** (`->` lines): the written answer is lowered to
  AMI, a small bit-vector expression tree, and proven against the rule. The
  generated code computes that answer as written; nothing rewrites it.
- **Property-only contracts** (no answer written; the engine keeps these for
  its own tests, and `.ax` files cannot write one): the search enumerates
  candidates by WASM instruction cost and feeds each Z3 counterexample back as a
  filter (CEGIS). Example: from `ensures result == x *% 8` it finds `x << 3`
  and proves it equal for all 2³² inputs.
- **Range safety**: every `+ - * /` is checked to stay inside 0..2³²−1 (or the
  64-bit range with `with big numbers`) for every allowed input. A rule that
  could overflow is refused with a message.
- **Beyond SMT**: facts about lists of any length (sums, min/max,
  proportional shares), `repeat` loops and self-recursive rules are proven once
  in Lean 4 ([proofs/lean](proofs/lean)); each rule then needs only an SMT check
  of its own step.

The language also has negative numbers, fixed decimals, lists, records, choice
types, text answers and multi-file modules. Agents
start with the [one-page guide](docs/quick-guide.md) (`tenet guide` prints it);
[writing specs](docs/writing-specs.md) has everything.

---

## What is proven, and what is only tested

| Part | Status | How |
|---|---|---|
| The rule's answer for every allowed input | **Proven** | Z3, bit-vector semantics ([reference evaluator](crates/axiom-verify/src/reference.rs)) |
| No overflow; contradictory `need` lines are reported | **Proven** | Z3 |
| `promise` lines; list, loop and recursion facts | **Proven** | Z3 plus Lean 4 lemmas |
| Generated JS, Python, Rust, Go and WASM equal the proven expression | **Tested** | Differential tests: example rules run at their `need` boundaries through AMI, WASM, JS and Python and must agree; Rust and Go output is compiled and spot-checked |
| Parser (`.ax` source to contract IR) | Trusted | Unit and example tests |
| SMT encoding (`axiom-verify`) | Trusted | Unit tests and a reference evaluator |
| Z3, Lean | Trusted | External tools |
| Page effects (host calls) | **Unverified** | Marked `UNVERIFIED` in every build report |

The proof says the code does what **the rule** says. Whether the rule says what
you meant is for you to check. Three things help: an `example fee(50000) is 0`
line fails the build when the rule answers something else, and `tenet diff
old.ax new.ax` shows an input whose answer a change moved, or proves that none
did. And [`promises.ax`](docs/writing-specs.md#promises-between-rules) keeps
what must stay true between rules, such as a refund that never exceeds the
price, however an agent rewrites them.

---

## An experiment: do coding agents need this?

I tested the idea that matters most for this project: will an AI coding agent
write money calculations more correctly through Tenet than by writing JS
directly? ([benchmarks/agent-eval](benchmarks/agent-eval))

- 12 tasks: shipping, card fees, progressive tax, bill splitting, late fees,
  coupons, prorated refunds, plus 2 tasks whose intermediates pass 2⁵³.
- 4 conditions: {Haiku, Sonnet} × {write JS, write `.ax` and build}.
- Scored against 34,662 hidden boundary and random cases from an
  independent oracle.

**Result: every condition was 100% correct.** With a clear spec, current models
did not make the errors Tenet prevents (both JS agents noticed the 2⁵³ trap
and used `BigInt`). The `.ax` route took 1.4–3× the time. Agents learned the
language from the docs alone and had every rule verified within two minutes.
Haiku needed 14 tool calls in the first round where plain JS took 2, so the
language is not yet as easy for a small model as it should be.

A later round asked the same models to change eight working rules that use one
another, twice per condition. All eight runs were correct again, with no
regressions either way, and `.ax` took 1.5–3× the time.

A fourth round measured only how easily Haiku writes the first task's rules,
before and after the errors, the guide and `tenet guide` were improved. With no
guide in hand, failed runs of `tenet` fell from about 10 to 3 per attempt; with
one, there were almost none before either. Three runs per condition, on tasks
the improvements were made from.

A fifth round was harder: four changes in a row to 15 functions that use one
another, where doing just what the request says breaks one of nine written
policies for some orders. Haiku only, six runs per condition:

| | Fully correct |
|---|---|
| JS | 4 of 6 |
| JS with random tests of the policies | 4 of 6 |
| Tenet 8.0 | 3 of 6 |
| Tenet after 8.0 | 6 of 6 |

All three failures on 8.0 were one trap in the language itself:
`up(a / b / c)` rounded in a way nobody would guess and still built. It is an
error now. The last row was measured on the same task that showed the trap, and
six runs are few, so read it as a good sign and not as proof. No Tenet run ever
broke a policy; when a JS run was wrong, the agent said it was done and correct.
Tenet took about a third more tool calls.

A sixth round was a pilot on four new tasks, Haiku only, 12 runs per condition.
Fully correct: JS 10, JS with policy tests 12, Tenet 10, too few runs to tell
them apart. The only wrong code was in two Tenet runs; every promise was proven,
and the agent said it was done. Tenet also took the most tool calls, 1.9× those
of JS with policy tests.

What this does not measure: ambiguous or wrong specs, large codebases, and the
cost of human review.

---

## Quick start

Install a release binary (`npm install -g tenet-lang`, GitHub Releases, or
the VS Code extension, see [setup](docs/setup.md)), or build from source:

```bash
cargo build -p axiom-cli --release

# Prove and run one rule
./target/release/tenet run examples/rules/fit_price.ax -- 10 20 80   # result: 20

# Add proven rules to an existing app (detects JS/TS, Rust, Python or Go)
cd path/to/your-app && tenet init rules && cd rules && tenet build
```

More examples: [examples/](examples) (rules, any-length lists, recursion,
modules, a bill-splitting app). Limits: [limitations](docs/limitations.md).

---

## Repository

```text
crates/
  axiom-parser/      .ax lexer, parser, type checks, range analysis
  axiom-ami/         AMI expression tree and evaluator
  axiom-verify/      SMT encoding, Z3 proofs, reference evaluator
  axiom-synth/       the expression to emit; search for property-only contracts
  axiom-wasm/        direct WASM binary emission and wasmi runtime
  axiom-project/     multi-file projects, imports, linking
  axiom-application/ application values and the boundary into verified WASM
  axiom-prove/       policies about code in other languages: exact arithmetic, inputs that break them
  axiom-ts/          reads TypeScript for `tenet prove`
  axiom-cli/         `tenet` command, JS/Rust/Python/Go emitters, Lean export
proofs/lean/         Lean 4 lemmas for lists, loops, settlement
editors/vscode/      .ax syntax and commands
benchmarks/          agent experiment
docs/                language guide, limitations, setup, error handling
```

Crate dependency direction is enforced by [a test](crates/axiom-cli/tests/crate_boundaries.rs).

---

## How this was built

I built Tenet with AI coding agents (Claude Code) doing implementation work
alongside me. I set the direction, wrote the design and the acceptance rules,
reviewed the changes, and decided what shipped.

What made that work was the parts that do not depend on trusting the agent:

- **The verifier checks the agent.** A rule is either proven or refused; an
  agent cannot talk its way past Z3. Emitter output has to agree with the proven
  expression in differential tests.
- **Rules agents must follow are enforced, not just written.** Each rule in the
  agents' instructions is paired with the check that fails when it is broken:
  [CI](.github/workflows/ci.yml) runs the tests, doctests and `cargo fmt`,
  [a test](crates/axiom-cli/tests/crate_boundaries.rs) enforces the crate
  dependency direction, and [another](crates/axiom-cli/tests/readme_facts.rs)
  checks this README's version, links, crate list and benchmark numbers against
  their sources. When I had to correct an agent twice for the same mistake, the
  fix was a new check, not a longer instruction.
- **Work goes through issues and pull requests.** Specs live in GitHub Issues,
  each change lands as a PR that CI must pass, and releases are cut from `main`.
- **The bugs that got through are written down.** The 6.0.4 signed-comparison
  bug was in the verifier, the one part that nothing else checks. That is why
  the table above lists Z3 and the verifier as trusted, not proven.

The agent experiment above used the same setup the other way around: agents as
the users, the tool as the thing under test.

---

## What I learned

- **Proving is the easy part to scope; knowing who needs it is not.** The
  pipeline works, and I could measure it. I did not find users before building
  six major versions, and the agent experiment showed the most obvious use case
  is weaker than I assumed.
- **Say what is proven, precisely.** The proof covers the expression; the
  emitters are tested, and the verifier itself is trusted. A verifier bug that
  treated some signed comparisons as unsigned (fixed in 6.0.4) showed why the
  table above matters.

## License

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
