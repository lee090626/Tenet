# Tenet

AI 에이전트가 쓰는 규칙 언어(`.ax`). Rust로 만든 `tenet` CLI가 Z3로 규칙을 증명하고 JS/TS, Rust, Python, Go, WASM 코드를 만든다. 옛 이름은 Synthetix, `axiom`이며 크레이트 이름에 남아 있다.

## 명령

```bash
cargo fmt --all -- --check
cargo test --locked --workspace                       # 전체. CI는 nextest로 나눠 돌린다
cargo test --locked -p axiom-cli --test all <이름>    # 일부만
cargo build --release -p axiom-cli                    # target/release/tenet
```

- Linux와 macOS의 첫 빌드는 Z3를 내려받는다. 자세한 것은 `docs/setup.md`.
- Lean 증명 확인: `proofs/lean`에서 `lean <파일>`. CI가 예제도 `tenet build --lean`으로 확인한다.

## 구조

- `crates/`: `axiom-parser`(문법) → `axiom-synth`(답을 식으로) → `axiom-verify`(Z3 증명) → `axiom-wasm`. 식은 `axiom-ami`, 명령은 `axiom-cli`
- `tenet prove`: `axiom-ts`(TypeScript 읽기) → `axiom-prove`(언어와 상관없는 부분. 한 언어만의 것을 넣지 않는다) → `axiom-verify`. 범위는 `docs/design/prover.md`
- `proofs/lean/`: Lean 증명
- `examples/`: 예제. `tests/legacy/`: 옛 문법의 내부 시험 자료
- `editors/vscode/`: 확장. `npm/`, `scripts/`: npm 배포
- `benchmarks/agent-eval/`: 에이전트 실험과 결과
- `docs/design/`: 로드맵(쓰던 언어에 붙는 증명기), 시제품 범위, 비교 실험. 언어나 실험을 바꾸기 전에 읽는다
- `docs/agents/`: 이슈와 라벨 규칙

## 하면 안 되는 것

- main의 CI가 통과하기 전에 `v*` 태그를 올리지 않는다. 태그는 npm, Open VSX, GitHub Releases에 바로 배포되고, 배포한 npm 버전 번호는 다시 쓸 수 없다.
- `proofs/lean`에 `sorry`를 남기지 않는다.
- `benchmarks/agent-eval/round*/runs`의 결과를 고치지 않는다. 나쁜 결과도 그대로 둔다.
- 봉인용 과제는 공개 저장소에 올리지 않는다(`docs/design/experiment.md`).
- `.ax`에 새 문법을 더하지 않는다. 버그는 고친다(`docs/design/roadmap.md`).
