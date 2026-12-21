# Tenet

Editor support for [Synthetix](https://github.com/lee090626/synthetix) rules
(`.ax` files). In a rule you write what must hold, such as prices, fees, splits
or limits. The `axiom` tool proves the rule correct for every allowed input with
the Z3 SMT solver, then generates code for JS/TS, Rust, Python, Go or
WebAssembly.

```
# What each person pays: total split evenly, rounded up to 100 won.
per_person(total, people)
  need total <= 10000000
  need people >= 1 and people <= 50
  each = up(total / people)
  always -> up(each / 100) * 100
```

## Features

- **Checks on save.** Saving an `.ax` file runs `axiom check`. Errors appear in
  the Problems panel, including range errors that name the expression that can
  overflow and the `need` lines to change. In a folder with `synthetix.toml` the
  whole project is checked.
- **Syntax highlighting** for rules, `need` lines, `->` answers, modules, pages
  and records.
- **Completion** for keywords, types, the rule's inputs, operators and small
  snippets.
- **Hover** explains keywords and `->` lines, and shows the inputs of a rule.
  The explanations are in Korean.
- **Formatting** indents rule lines and lines up their `->` answers.
- **Run buttons** in the editor title bar:
  - `Synthetix: Run Contract` proves and runs a single-rule file with the
    inputs you type.
  - `Synthetix: Start Web Dev Server` runs `axiom dev` for a project with
    pages and opens it in the browser.

## Getting started

The extension includes the `axiom` tool for Linux x64, Windows x64 and macOS
(Intel and Apple silicon), so the features above work without a separate
install. To build rules into code from a terminal, install the command too:

```bash
npm install -g synthetix-cli
```

Then add proven rules to an app (JS/TS, Rust, Python or Go is detected):

```bash
cd my-app && axiom init rules && cd rules && axiom build
```

Open `rules/rules.ax` in VS Code, edit the rule, and save to check it.

## Settings

| Setting | Default | What it does |
| --- | --- | --- |
| `synthetix.axiomPath` | `axiom` | The `axiom` used when no workspace build or included binary is found |
| `synthetix.runInput` | `5` | The input shown first by `Synthetix: Run Contract` |

The extension looks for `axiom` in this order: `target/debug/axiom` or
`target/release/axiom` in a parent folder (a Synthetix checkout), then the
included binary, then `synthetix.axiomPath`.

## Learn more

- [Writing rules](https://github.com/lee090626/synthetix/blob/main/docs/writing-specs.md)
- [What is proven, and what is only tested](https://github.com/lee090626/synthetix#what-is-proven-and-what-is-only-tested)
- [Limitations](https://github.com/lee090626/synthetix/blob/main/docs/limitations.md)
- [Report a problem](https://github.com/lee090626/synthetix/issues)

## Developing this extension

From the repository root, build the CLI with `cargo build -p axiom-cli`, open
`editors/vscode` in VS Code and start the Extension Development Host. Because a
checkout's `target/debug/axiom` is found first, the host uses your current
build. A local VSIX needs the built CLI copied into `bin/<platform>/`; release
VSIX packages include the CLI binaries built by the release workflow.
