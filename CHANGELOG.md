# Changelog

## 8.1.0 - 2027-01-02

Adds an early version of `tenet prove`, which checks policies about plain TypeScript calculation functions, and lets `promises.ax` cover lists, `repeat`, recursion and decimals. The Linux CLI starts on Ubuntu 24.04 again.

### Check before upgrading

- `up(...)` and `round(...)` take exactly one division. `up(a / b / c)`, `up(1 + a / b)`, `up(a / b * c)` and `round(a / b / c)` are now errors. 8.0.0 accepted them and could answer wrongly: `up(1 + 7 / 2)` gave 4 instead of 5. Write `up(a / (b * c))`, `up((a + b) / c)` or `up(a / b) + c`, whichever you meant (#305).

### Added

- `tenet prove <name.policy.ts>`, an early version: it proves that TypeScript functions keep a policy for every accepted integer input, or shows an input that breaks it. It reads a small part of TypeScript: numbers and booleans, no strings, objects, arrays or loops. `--base <git ref>` also shows where answers changed. Whether it helps an agent is not shown. See [what it reads](docs/design/prover.md) (Korean) (#315).
- `promises.ax` covers lists of any length, rules that repeat or call themselves, and decimals (#307).
- `tenet check <file>` also checks a file with several rules, with imports or with promises (#305).

### Changed

- Every mistake is reported in one run also in files with types, lists or `repeat` (#305).
- A rule's `promise` lines narrow the range of its answer where another rule uses it, and a rule that uses other rules may have ten times as many parts (#305).
- `tenet build --lean` proves split cases side by side, which fixes a proof that did not finish on Linux (#306).

### Fixed

- The Linux CLI needs glibc 2.39 or older, so it starts on Ubuntu 24.04; 8.0.0 did not (#310).
- The VS Code run button asks for each input of a rule by name, also in files without `contract` or `program` (#310).

## 8.0.0 - 2026-12-24

This release makes the language easier for small AI models and its checks the same on every computer. In a small test, Haiku writing ten rules without a guide had about 3 failed runs instead of 10; with a guide there were almost none before or after ([benchmarks/agent-eval](benchmarks/agent-eval)).

### Breaking

- `tenet check` and `tenet build` fail when the project folder has an `.ax` file whose rules nothing uses, and name it. Before, they passed without reading it. Import its rules, delete it, or move it out of the project folder. Hidden folders, `dist`, `target`, `node_modules` and folders with their own `tenet.toml` are left out; `tenet dev` only warns (#303).
- Generated code computes the answer as the rule writes it. The build no longer looks for a cheaper form, so `price * 8` stays a multiplication. Answers are the same; the code and the WebAssembly may differ from 7.2.3 (#303).
- Many error messages have new wording, and one run can report several, one after another. Tools that match the text need an update (#303).

### Added

- `tenet guide` prints the language on one page, also in `docs/quick-guide.md` (#303).
- Lines written the JavaScript or Python way (`==`, `&&`, `%`, `? :`, `if`, `return`, `let`, `Math.`) are answered with what to write instead, and a misspelled name with the nearest one (#303).

### Changed

- Every mistake found in a file is reported in one run. In files with types, lists or `repeat`, mistakes in how a line is written still come one at a time (#303).
- A rule with one answer can be written `else -> value`. `always -> value` still works (#303).
- Promise checks, `tenet diff` and `tenet analyze` stop after a fixed amount of work instead of a fixed time, so every computer gives the same result. `--timeout-ms` of `diff` and `analyze` now sets about that many milliseconds of work on a fast computer (#303).
- The error for a value that is not defined names the rule and its inputs (#303).

## 7.2.3 - 2026-12-23

A patch release for speed: `tenet build` is about four times faster on the examples in this repository. Rules, their answers and the generated code are the same as in 7.2.2.

### Changed

- `tenet build` rules out most of the cheaper code it could use before building it, and skips code that costs more than the rule's own answer (#299).
- `tenet build --lean` runs up to four `lean` processes at once, so a project with many rules is proven four to six times faster. It uses more memory while it runs. A single hard rule takes as long as before (#299).
- `tenet check` finds the example it shows for each `->` line faster (#299).
- Rules are proven on half of the processor's cores, or on up to four when there are fewer than eight. More only used processor time (#299).
- `tenet dev` notices a saved file, and reloads the page, sooner (#299).

### Fixed

- With `--lean`, two rules whose names differ only in case no longer write the same `.lean` file on macOS and Windows (#299).

## 7.2.2 - 2026-12-23

A patch release for speed: `tenet check` is about ten times faster on the rule files in this repository. Rules, their answers and the generated code are the same as in 7.2.1.

### Changed

- `tenet check` stops once a rule's written answer is proven. It no longer looks for cheaper code, which only a build needs (#297).
- A proof no longer asks the solver the same question again, and an `->` line that an example reaches is no longer checked for being unreachable (#297).
- Rules that `can be negative` are proven with integer arithmetic first, like other rules. A rule that took 4 seconds now takes well under 1 (#296).
- When a rule fails, the input shown as an example may differ from the one 7.2.1 showed. Both are real (#297).

### Fixed

- A build could fail on a rule whose answer was already proven, because a cheaper form of it could not be decided or the search ran out of memory budget. The proven answer is now used (#297).

## 7.2.1 - 2026-12-23

A patch release for checking promises. Rules, their answers and the generated code are the same as in 7.2.0. No broken promise was reported as holding.

### Fixed

- A broken promise about large rules could be reported as `is not proven` instead of `is broken`, because the search for an input that breaks it stopped too early. It now searches longer and shows the input (#292).
- A promise that holds could, rarely, fail as `is not proven`, because the time a proof took depended on the promises checked before it. Each promise is now proven on its own (#292).

## 7.2.0 - 2026-12-23

A minor release for what must stay true between rules: write it in `promises.ax`, and a change to the rules that breaks it does not pass. Rules that built in 7.1.0 build and give the same answers.

### Added

- `promises.ax` beside `tenet.toml` holds conditions over the answers of several rules, such as `refund(price, qty, tier, days) <= goods(price, qty, tier)`. `tenet check`, `tenet build` and `tenet dev` prove each one for every input the rules it names accept, and fail when one is broken, covers no input or cannot be decided. A broken promise shows an input that breaks it and what each rule answers. Promises add nothing to the generated code. See "Promises between rules" in `docs/writing-specs.md`, and `docs/limitations.md` for the rules a promise cannot name yet (#289).
- `tenet check --promises FILE` also checks the rules against another promises file. With the main branch's file, a pull request that deletes or loosens a promise is still held to it (#289).
- The `--report` JSON of `tenet check` names the promise that failed, with the inputs that break it and the rules' answers (#289).

### Changed

- A file named `promises.ax` beside `tenet.toml` is now read as promises. A project that uses that file for its rules works as before, but one that is there and not used by the project fails the build; rename it.

### Fixed

- The fast integer proof gave up on a rule such as `days <= 3 -> 0` followed by `else -> amount * (days - 3)`, because `days - 3` can go below 0 in the branch not taken. Only the branch taken counts now, so `tenet diff` and promises decide more of these rules (#288).

## 7.1.0 - 2026-12-22

A minor release for changing rules safely: `tenet diff` shows what a change to a rule changed, and `example` lines keep the answers that must not change. Rules that built in 7.0.0 build and give the same answers, except `repeat` rules with decimals; see Changed.

### Added

- `tenet diff old.ax new.ax` compares two versions of a rule file, rule by rule, including the rules of the files it imports. It proves that a rule answers the same, or shows an input whose answer changed, with the answer before and after. It also reports inputs only one version accepts, rules added or removed, and answer numbers or type names that changed in generated code. A rule it cannot decide is `not compared`, with the reason, and the command fails (#286).
- `example fee(50000) is 0` inside a rule: `tenet check`, `tenet build` and `tenet dev` fail when the rule answers something else, and list every wrong example with its line and the real answer. See "Examples" in `docs/writing-specs.md` for what is not covered yet (#286).

### Changed

- A `repeat` rule `with N decimals` is now refused. Its step count was scaled like an amount, so 3 steps ran 300 times and gave a wrong answer. Write amounts in the smallest unit, like cents.
- Generated JavaScript files start with "Generated by Tenet", as the other languages already did.

### Fixed

- A rule over a list of any length with a choice input named `decimal` was refused as if it had decimals.

## 7.0.0 - 2026-12-21

A major release: the product has one name, Tenet. Rules, their answers and the generated code are the same as in 6.2.0; what changed is what you type and install. During 7.x every old name below still works, except the binary names in GitHub release files and the VS Code command ids.

### Changed (breaking)

- The command is `tenet`, not `axiom`: `tenet init`, `tenet build`, `tenet check`, `tenet run`, `tenet dev`. GitHub release files are `tenet-<platform>` and contain a `tenet` binary; the VS Code extension bundles `tenet` (#275).
- The npm package is `tenet-lang` (`npm install -g tenet-lang`). It installs the `tenet` command and an `axiom` alias. `synthetix-cli` is still published during 7.x with the same binary and both commands.
- The project file is `tenet.toml`. A folder without one still uses `synthetix.toml`; when both are there, `tenet.toml` wins. `tenet init` and `tenet new` write `tenet.toml`, and the examples use it.
- VS Code: the commands are `tenet.run` ("Tenet: Run Contract") and `tenet.dev` ("Tenet: Start Web Dev Server"); keybindings to `synthetix.run` or `synthetix.dev` need the new ids. The settings are `tenet.cliPath` (was `synthetix.axiomPath`) and `tenet.runInput` (was `synthetix.runInput`); the old settings are still read when the new ones are not set. The language is shown as Tenet.
- Messages, generated-code headers ("Generated by Tenet") and the documentation use the new names.

### Unchanged

- `.ax` files, the `axiom` language id, the `axiom-*` crates, `AXIOM_*` environment variables, the Open VSX extension ID `synthetix-lang.synthetix-vscode`, the `.synthetix/` build folder and the web runtime's `window.synthetix`.

## 6.2.0 - 2026-12-21

A minor release: the range check now uses `or` in `need` lines, `is not`, and limits on whole expressions, so rules it used to refuse while they could not overflow now build. Rules that built in 6.1.3 build and give the same answers, except rules whose `need` lines contradict each other or compare an input with a number that wraps; see Changed.

### Added

- The range check uses `need a or b` (and a failed `a and b` from an earlier rule): when one side cannot hold, the other does; when both can, each input stays within what either side allows. For example, with `need kind is not 2 or (value >= 1 and value <= 90)`, a rule reached only when `kind` is 2 knows `value` is at most 90 (#270).
- `x is not N` takes `N` off the range of `x` when `N` is its lowest or highest value, so a failed `kind is 0` leaves `kind` at 1 or more.
- A condition on a whole expression bounds that expression, as `days - 3 <= 30` inside `min(days - 3, 30)`. The expression's own parts are still checked for overflow first.
- A branch that no input can reach is no longer range-checked.
- The VS Code extension has an icon.

### Changed

- `need` lines that no input can meet, such as `need d <= 0` with `need d is not 0`, are now refused with "no input meets every `need` line".
- A condition on an expression or number that can wrap, such as `need x > 1000000 * 1000000`, is not used as a range fact, because the generated code compares the wrapped value.
- A range error inside the addition that `round(a / b)` or `up(a / b)` becomes now says so, for example "`x * 3 + 50` can reach 4294967345 (...), from the rounding in `round(x * 3 / 100)`" (#272).
- The VS Code extension page was rewritten for users, with settings, links and keywords (#268).

## 6.1.3 - 2026-12-21

A patch release: range errors now say which expression goes out of range and how to fix it, and a very large product of numbers no longer crashes a debug build. Rules build and verify the same way as in 6.1.2; only the text of range errors changed.

### Fixed

- A range error used to name only the operator, such as "`*` may go outside 0 to 4294967295; add `need name <= limit` lines for its inputs", even when the inputs already had `need` limits or the rule had several `*`. It now also names the expression as written in the rule, the value it can reach and the range of each side, for example "`subtotal * value` can reach 100000000000000 (`subtotal` is 0 to 10000000, `value` is 0 to 10000000)". When every input has a limit, it names the limits to lower, and it offers `with big numbers` only for 32-bit rules without decimals, where that is allowed. An input already bounded by `min`, as `days` in `min(days, 30) * fee`, is no longer named as one to limit. The start of the message is unchanged (#265).
- Two numbers near 2^64 multiplied together, such as `18446744073709551615 * 18446744073709551615`, made the range check overflow: debug and test builds panicked, and release builds refused the rule with a wrong message. The rule is now refused with "can reach more than ...".

### Changed

- Documentation: the README was rewritten, with a Korean edition (`README.ko.md`) and a coding-agent experiment (`benchmarks/agent-eval`); a test checks the README's version, links, crate list and experiment numbers against their sources. Documentation examples and stale paths were fixed.

## 6.1.2 - 2026-12-12

A patch release: `axiom` now refuses very large inputs with a message instead of crashing or running for minutes. Rules within the new size limits build and verify the same way as in 6.1.1.

### Fixed

- `axiom` no longer crashes or runs without end on very large expressions. Deeply nested parentheses, negative signs (`-(-(...))`) or record calls, a long `x + x + ...`, or a long chain of tall rules that each use the next overflowed the stack and aborted the process, including `axiom dev`. Named values that double at each line (`b = a + a`), nested `min`/`max`/`round`/`up`, record answers passed through nested calls, and rules that use the previous rule twice grew exponentially and ran for minutes while using gigabytes of memory. Each now fails within milliseconds with a message that names the line or rule. The limits are listed under "Size limits" in `docs/writing-specs.md`: 200 levels and 390 open parentheses per expression, 65536 bytes once names, `min`, `max`, `round`, `up`, negative numbers and records passed to rules are written out, 20000 parts and 200 levels once used rules are written out in place, a chain of at most 64 rules that each use the next, at most 256 numbers in a record once records inside it are written out and records nested at most 16 deep, and a chain of at most 64 files that each name the next in a `from` line. Types where each record holds the one before twice no longer take time and memory that double at each level, and a chain of 2,000 files no longer overflows the stack. Each `->` line of a rule counts as a level, so a rule with about 200 `->` lines is now refused too. Rules within these limits build as before; a single expression of more than 199 levels, which built before, is now refused.
- In the old internal syntax (`AXIOM_LEGACY_SYNTAX=1`), a page whose components use one another several times no longer grows exponentially: a page may have at most 10000 parts once its components are written out, and at most 64 components may use one another in a chain.
- Checking a project with many rules no longer copies every earlier rule's range for each rule, which took time that grew with the square of the number of rules. Record calls are type-checked once per line instead of once per nesting level.
- In a file with `type` lines, a call left open (`q(p` with no `)`) no longer crashes `axiom`; it fails with "a `(` is not closed". Parentheses inside a text answer, such as `"a)"` or `"c\")"`, are no longer counted as open or closed. Looking up types and their values no longer scans every type, so a file with thousands of types checks in time that grows with its length.
- In a file with `type` lines, a rule that answers a record and whose name line has no `(`, such as `quote p) -> Bill`, no longer crashes `axiom`; it fails with "expected a name like `price(a, b)`", as other rules do.

### Changed

- Internal: rules that were written out in several places in the verifier, the CLI and the tests now live in one place. This also lines up a few internal paths that disagreed: the overflow check of signed division with 64-bit words and bitwise operators in the generated page runtime, both reachable only from the old internal syntax.
- Building from source: on Linux and macOS, Z3 is downloaded once per machine, checked against a pinned SHA-256, and shared by every checkout (`docs/setup.md`). A clean build takes about 12 seconds instead of 50, and macOS build folders no longer grow with every rebuild. Release binaries are unchanged.
- Internal: error handling follows one pattern, written in `docs/error-handling.md` and checked by a test: errors are messages returned with `Err`, only the CLI's `main` prints them, and a panic names the assumption it guards.

## 6.1.1 - 2026-12-07

A patch release that fixes how a call to a rule from another file is inlined in the old internal syntax, and removes repeated internal code. Rules in the current syntax build and verify the same way as in 6.1.0.

### Fixed

- Calling a rule from another file in the old internal syntax (`AXIOM_LEGACY_SYNTAX=1`) now inlines the call correctly. Before, a `let` in the called rule that reused a parameter name, or a `let`/`for` name that matched a name in the caller's argument, changed the meaning of the inlined body, so valid callers failed with COUNTEREXAMPLE. A call whose called rule reads `.length` of an array parameter reported `unknown identifier` instead of the real limitation, that arrays cannot be passed between rules yet. Rules in the current syntax were not affected.

### Changed

- Internal: the code that walks rule expressions is shared instead of repeated in each pass, and repeated code in the web build and in the CLI tests moved into shared helpers (about 960 fewer lines). Builds of every example produce byte-identical output to 6.1.0.

## 6.1.0 - 2026-12-07

A minor release that adds `axiom init`, which sets up proven rules inside an app you already have, in that app's language. Projects that build today build the same way, and the language's syntax and verification results are unchanged.

### Added

- `axiom init` sets up proven rules inside an app you already have. Run it in the app's root folder: it reads the app's language from `package.json`, `Cargo.toml`, `pyproject.toml`, `setup.py`, `requirements.txt` or `go.mod`, creates a `rules/` folder with two starter rules, and prints the import line for that language (with the app's Go module path). If it finds more than one language or none, it asks you to choose with `--emit`, and it never writes into a folder that is not empty.
- `emit = "js"` (or `rust`, `python`, `go`) in `[project]` of `synthetix.toml` sets the language `axiom build` writes library files for. `--emit` on the command line still wins. Projects without the setting build as before.

### Changed

- Lean export: a rule whose answer divides by an input with at most 64 possible values (for example `people` from 1 to 50), or multiplies such an input by a non-literal value, is now proven case by case from the start instead of only after the whole proof times out. In local measurements, `leftover` in `examples/split-bill` went from 319 s to 143 s. If a case-by-case proof is not PROVED, the whole proof decides the result, as before.
- CI and the release workflow run in parallel shards with shared caches; release tests run only on tags.

### Fixed

- Lean export: in a case-by-case proof, the case where a `need` line fails could stay unproven because `simp` rewrote the goal before using the assumption. It is now closed directly (seen in `share__core` of `examples/any-length` and `split__core`).

## 6.0.5 - 2026-12-06

A patch release that removes internal code nothing used. The language's syntax and verification results, the CLI, and the npm package behave the same as in 6.0.4.

### Removed

- Internal Rust APIs that only tests called: the `synthesize_wasm` wrappers, JSON helpers on `ApplicationValue`, `EffectRequest::from_extern`, and the `VerificationResult` alias. These crates are not published, so no external code depends on them.
- The internal metrics collection for synthesis and verification (solver call counts and timings). It was used only by tests and never shown by the CLI.

## 6.0.4 - 2026-12-02

A patch release. The language syntax is unchanged, and one verifier bug is fixed.

### Fixed

- In `fn` implementations, a comparison or division with an `i32` operand whose left side is a `u32` literal (for example `5 < x` or `10 / x`, with `x: i32`) was computed as unsigned. These expressions now use signed semantics, matching the specification and the reference evaluator. A program that compares or divides an `i32` value with a literal on the left can verify differently than before.

### Changed

- The verifier's type checking and evaluation now share one typed module. Other programs keep the same results.

## 6.0.3 - 2026-12-02

A patch release that changes only the VS Code extension's display name. The CLI, the npm package, and the language's syntax and verification rules are unchanged.

### Changed

- The VS Code extension's display name is now "Tenet". The extension ID (`synthetix-lang.synthetix-vscode`) is unchanged, so existing installs keep updating.

## 6.0.2 - 2026-12-01

6.0.1 이후의 패치 릴리스입니다. 문법과 검증 규칙은 바뀌지 않았습니다.

### 보안

- 개발 서버(`axiom dev`)의 `Host` 검사를 강화했습니다. `localhost`, `127.0.0.1`, `::1`과 숫자 포트만 허용하고, 그 밖의 형식(`[localhost]`, `localhost:`, `localhost:abc`, `[::1]x` 등)은 403 을 받습니다. 대괄호는 IPv6 주소에만 씁니다.
- 정적 파일 경로에서 가운데 `.` 요소도 거부합니다(400). 6.0.1 항목에 적은 "`.` 요소 거부"가 이제 실제 동작과 맞습니다.

### 수정

- 개발 서버가 요청을 한 번의 읽기로만 받아서, 여러 조각으로 도착한 요청의 `Host` 줄을 놓치고 정상적인 로컬 요청에 403 을 보내던 문제를 고쳤습니다. 이제 헤더 끝(`\r\n\r\n`)이나 8 KB 까지 읽습니다.

### 성능

- 합성 후보 검사 경로(후보 하나를 샘플 하나에 검사하는 부분)에서 힙 할당을 0으로 줄였습니다. 배열 값은 인라인으로 저장하고, `let` 바인딩은 스택에 두고, 명세 오류는 문자열 없이 만듭니다. 결과는 같습니다. 예제 12개 프로젝트의 산출물과 단일 파일 빌드 63개가 6.0.1과 바이트 단위로 같습니다.
- 시간 제한이 있을 때도 ABI 배치를 재사용합니다. 배치는 매개변수만으로 정해지므로 결과는 같습니다.
- 8단계를 넘게 중첩된 `let` 은 여전히 힙을 씁니다.

### 테스트

- 속성 테스트를 추가했습니다. 개발 서버의 Host·경로 검사, 빌드 캐시 키, 캐시 재사용 조건을 검사합니다.
- 적대적 퍼저를 추가했습니다(`SYNTHETIX_FUZZ_SECS` 로 시간 설정, 기본 실행에서는 제외). 60초 연속 실행에서 반례가 없었습니다.
- 합성 후보 검사 경로의 힙 할당을 세는 테스트와, 8단계를 넘는 `let` 중첩 테스트를 추가했습니다.

### 공개 API (`axiom-ami`)

- `Expr::eval_checked` 와 `Trap` 을 추가했습니다. 기존 `try_eval` 의 동작과 메시지는 그대로입니다.

## 6.0.1 - 2026-12-01

6.0.0 로 배포된 CLI, npm 패키지(`synthetix-cli`), VS Code 확장(`synthetix-vscode`)의 패치 릴리스입니다. 문법과 검증 규칙은 바뀌지 않았습니다.

### 보안

- 개발 서버(`axiom dev`)는 `Host` 헤더가 `localhost`, `127.0.0.1`, `::1` 인 요청에만 응답합니다. 다른 사이트가 자기 도메인을 `127.0.0.1` 로 연결해 서버를 읽는 DNS 재연결 공격을 막습니다. 다른 `Host` 로 들어온 요청은 403 을 받습니다.
- 정적 파일 경로에서 `.` 경로 요소와 드라이브 접두사(`C:`)를 거부합니다(400). Windows 에서 드라이브 접두사가 붙은 경로는 출력 폴더를 대신해 폴더 밖 파일을 읽을 수 있었고, 기존 검사(`..` 포함 여부)는 이를 막지 못했습니다.
- 생성된 JS 런타임이 계약 이름을 찾을 때 `Object.hasOwn` 을 씁니다. 이전에는 `toString` 같은 객체 내장 속성이 계약 테이블에서 찾아졌습니다. 이제 `Missing verified contract` 오류를 냅니다.

### 수정

- 목록 규칙의 생성 Rust 코드에서 빈 루프를 내지 않습니다. 사용하지 않는 인덱스 변수 경고가 사라져, 생성 코드를 `-D warnings` 로 빌드해도 실패하지 않습니다.
- `if` 식(`ite`)을 정수 증명 경로에서 처리합니다. 이전에는 이 경로가 실패해 비트벡터 솔버로 넘어갔습니다. 증명의 건전성 조건은 그대로입니다.

### 기능

- 다른 파일의 목록 규칙을 `from` 줄로 가져와 호출할 수 있습니다. 가져온 목록 규칙을 부르는 식은 가져온 쪽 파일의 내부 구현 규칙을 부르도록 다시 쓰입니다.

### 성능

- `axiom run` 페이지 실행은 소스, 설정, 컴파일러, 의미 버전, `AXIOM_LEGACY_SYNTAX` 가 같으면 이전 빌드를 다시 쓰고 검증을 건너뜁니다.
- 규칙마다 스레드를 하나씩 만들던 증명 작업을 코어 수만큼의 작업 스레드 풀로 바꿨습니다. 규칙이 많아도 스레드 수가 코어 수를 넘지 않습니다.
- 합성기: 후보 중복 제거가 식을 복사하지 않고 해시 버킷으로 비교합니다. 샘플 검사는 직전에 후보를 떨어뜨린 샘플을 먼저 봅니다.

### 증명과 테스트

- Lean: 재귀 `fn` 의 경계 증명(`unrolled_iff`, `proofs/lean/Repeat.lean`)과 정산 거래 수 상한(최대 n−1)을 추가했습니다(`proofs/lean/Settle.lean`). `sorry` 는 없습니다.
- 테스트: 재귀 깊이 경계(16 간선 허용, 17 간선 거부), 인코더와 평가기의 무작위 일치 검사, 정수 증명 경로가 비트벡터 결과와 어긋난 UNSAT 을 내지 않는지 무작위 검사를 추가했습니다.

### 문서

- `repeat` 나 재귀 `fn` 을 다른 규칙에서 부르면 `unknown contract call` 로 빌드가 멈춘다는 제한을 명시했습니다(`docs/limitations.md`, `docs/writing-specs.md`).
- 개발 서버 `Host` 검사로 인해 `localhost`, `127.0.0.1`, `::1` 이 아닌 이름(예: hosts 파일에 직접 추가한 이름)으로 접속하면 403 을 받습니다.
