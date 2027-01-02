# Tenet

**Catch mistakes in your AI's price and fee rules when you save.**

![Tenet in VS Code: a bill-splitting rule may divide by zero, one added line fixes it, and saving clears the error](https://raw.githubusercontent.com/lee090626/Tenet/main/editors/vscode/images/demo.gif)

Let your AI agent write the rules for prices, fees, bill splitting or limits in
small `.ax` files. On every save, [Tenet](https://github.com/lee090626/Tenet)
checks the rule for every input it allows and shows what can go wrong, such as
divide-by-zero or overflow. A rule that passes becomes ordinary JS/TS, Python,
Rust, Go or WebAssembly code.

```
# What each person pays: total split evenly, rounded up to 100 won.
per_person(total, people)
  need total <= 10000000
  need people >= 1 and people <= 50
  each = up(total / people)
  else -> up(each / 100) * 100
```

## Features

- **Checks on save.** Saving an `.ax` file runs `tenet check`. Errors appear in
  the Problems panel, including range errors that name the expression that can
  overflow and the `need` lines to change. In a folder with `tenet.toml` the
  whole project is checked.
- **Syntax highlighting** for rules, `need` lines, `->` answers, modules, pages
  and records.
- **Completion** for keywords, types, the rule's inputs, operators and small
  snippets.
- **Hover** explains keywords and `->` lines, and shows the inputs of a rule.
  The explanations are in Korean.
- **Formatting** indents rule lines and lines up their `->` answers.
- **Run buttons** in the editor title bar:
  - `Tenet: Run Contract` proves and runs a single-rule file with the
    inputs you type.
  - `Tenet: Start Web Dev Server` runs `tenet dev` for a project with
    pages and opens it in the browser.

## Getting started

The extension includes the `tenet` tool for Linux x64, Windows x64 and macOS
(Intel and Apple silicon), so the features above work without a separate
install. To build rules into code from a terminal, install the command too:

```bash
npm install -g tenet-lang
```

Then add proven rules to an app (JS/TS, Rust, Python or Go is detected):

```bash
cd my-app && tenet init rules && cd rules && tenet build
```

Open `rules/rules.ax` in VS Code, edit the rule, and save to check it.

## Settings

| Setting | Default | What it does |
| --- | --- | --- |
| `tenet.cliPath` | `tenet` | The `tenet` used when no workspace build or included binary is found |
| `tenet.runInput` | `5` | The input shown first by `Tenet: Run Contract` |

The extension looks for `tenet` in this order: `target/debug/tenet` or
`target/release/tenet` in a parent folder (a Tenet checkout), then the
included binary, then `tenet.cliPath`.

## Learn more

- [Writing rules](https://github.com/lee090626/Tenet/blob/main/docs/writing-specs.md)
- [What is proven, and what is only tested](https://github.com/lee090626/Tenet#what-is-proven-and-what-is-only-tested)
- [Limitations](https://github.com/lee090626/Tenet/blob/main/docs/limitations.md)
- [Report a problem](https://github.com/lee090626/Tenet/issues)

## Developing this extension

From the repository root, build the CLI with `cargo build -p axiom-cli`, open
`editors/vscode` in VS Code and start the Extension Development Host. Because a
checkout's `target/debug/tenet` is found first, the host uses your current
build. A local VSIX needs the built CLI copied into `bin/<platform>/`; release
VSIX packages include the CLI binaries built by the release workflow.
