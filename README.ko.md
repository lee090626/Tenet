# Tenet

[English](README.md) · 한국어

> **AI가 쓴 요금 계산 규칙의 실수를 저장할 때 바로 알려 줍니다.**

![VS Code의 Tenet: 나눠 내기 규칙이 0으로 나눌 수 있다는 오류가 뜨고, 한 줄을 더해 저장하면 사라진다](editors/vscode/images/demo.gif)

Tenet은 AI 코딩 에이전트가 쓰는 언어입니다. 가격, 수수료, 나눠 내기, 한도처럼 코드베이스에서
늘 같은 답이 나와야 하는 부분을 맡습니다. 에이전트가 규칙을 쓰면 `tenet`이 Z3 SMT 솔버로
**허용된 모든 입력에서** 증명하거나 거부합니다. 통과한 규칙은 JS/TS, Rust, Python, Go용
평범한 라이브러리나 WebAssembly가 됩니다.

**상태: 안정 버전 (8.0.0).** 처음부터 끝까지 동작하고 Linux, Windows, macOS용으로
배포되어 있습니다. [목적](#목적)을 아직 다 이루지는 못했고, 에이전트에게 도움이 되는지도
입증되지 않았습니다. [실험](#실험-코딩-에이전트에게-이게-필요한가)과 [배운 것](#배운-것)을 보세요.

> **7.0에서 이름이 Tenet으로 바뀌었습니다.** Synthetix와 `axiom` 명령은 이제 Tenet입니다: `tenet` 명령, `tenet.toml`, `tenet.*` VS Code 설정, npm 패키지 `tenet-lang`. 옛 이름도 아직 동작합니다: `axiom` 명령(npm으로 설치한 경우), `synthetix.toml`, `synthetix.*` 설정, `synthetix-cli` npm 패키지.

---

## 목적

**약한 AI도 고품질 결과를 내게 한다.** 작고 싼 모델이 "다 됐다"고 했을 때 정말 맞아야 합니다.
지금의 언어는 세 가지로 그 목적에 다가갑니다.

1. **결정론적이다.** 같은 입력이면 언제 어디서 돌려도 답이 같습니다. 규칙은 시계, 난수, 파일,
   네트워크를 읽을 수 없습니다.
2. **성능이 낮은 모델도 쉽게 쓴다.** 작고 싼 모델도 몇 번 만에 맞는 규칙을 쓸 수 있어야 합니다.
   그러려면 언어가 작고, 쓰는 방법이 하나이고, 오류가 무엇을 고칠지 말해줘야 합니다.
3. **속도와 메모리는 그다음이다.** 중요하지만 앞의 두 가지를 해치면서 얻지는 않습니다.

아직 모자란 점:

- **시험한 가장 약한 모델은 Haiku입니다.** 더 작은 모델로는 시험하지 않았습니다.
- **JS보다 낫다는 증거가 없습니다.** 그래서 방향을 바꿉니다. 다음은 새 언어를 키우는 것이 아니라, 에이전트가 이미 잘 쓰는
  TypeScript의 계산 함수를 같은 엔진으로 검사하는 것입니다. TypeScript는 첫 단계이고,
  Python을 비롯해 지원하는 언어와 코드를 계속 늘려 갑니다. 첫 시제품 `tenet prove`가 저장소에 있지만 아직 배포하지
  않았고, 에이전트에게 도움이 되는지도 아직 모릅니다. [읽는 범위](docs/design/prover.md)와 [로드맵](docs/design/roadmap.md)을
  보세요. 지금의 `.ax`는 계속 동작하고 버그도 고칩니다.

---

## 30초 예시

규칙:

```
# What each person pays: total split evenly, rounded up to 100 won.
per_person(total, people)
  need total <= 10000000
  need people >= 1 and people <= 50
  each = up(total / people)
  else -> up(each / 100) * 100
```

빌드:

```bash
cd my-app && tenet init rules --emit js && cd rules && tenet build
```

```
verified: per_person
proof_result: VERIFIED
```

앱에서는 다른 함수처럼 씁니다:

```js
import { per_person } from "./rules/dist/contracts.js";
per_person(10001, 3); // 3400
per_person(10001, 0); // throws RangeError: per_person: input violates a requires clause
```

`tenet`은 코드를 쓰기 전에, `need` 줄이 허용하는 모든 `total`과 `people`에서 답이
규칙의 답과 같고 어떤 단계도 넘치지 않는다는 것을 증명했습니다.

---

## 동작 원리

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

- **답을 직접 쓴 규칙** (`->` 줄): 쓴 답을 작은 비트벡터 식 트리인 AMI로 바꾸고
  규칙과 같다는 것을 증명합니다. 만들어지는 코드는 쓴 답을 그대로 계산하고, 다른 식으로 바꾸지 않습니다.
- **성질만 쓴 계약** (답을 쓰지 않음. 엔진의 자체 테스트에만 남아 있고 `.ax` 파일에는 쓸 수 없음): WASM 명령 비용 순서로 후보를 나열하고, Z3가
  찾은 반례를 다시 걸러내는 조건으로 넣습니다 (CEGIS). 예: `ensures result == x *% 8`
  에서 `x << 3`을 찾아 2³²개 입력 전부에서 같다고 증명합니다.
- **범위 안전성**: 모든 `+ - * /`가 허용된 모든 입력에서 0..2³²−1 안에
  머무는지 확인합니다 (`with big numbers`면 64비트 범위). 넘칠 수 있는 규칙은
  메시지와 함께 거부합니다.
- **SMT 너머**: 길이에 상관없는 리스트에 대한 사실(합, 최솟값/최댓값, 비례 배분),
  `repeat` 반복, 자기 재귀 규칙은 Lean 4에서 한 번 증명해 두었습니다
  ([proofs/lean](proofs/lean)). 각 규칙은 자기 단계만 SMT로 확인하면 됩니다.

언어에는 음수, 고정 소수, 리스트, 레코드, 선택 타입, 텍스트 답, 여러 파일 모듈도
있습니다. 에이전트는 [한 장 안내서](docs/quick-guide.md)(`tenet guide`로도 출력)부터 읽으면 되고, 전체는 [규칙 쓰는 법](docs/writing-specs.md)에 있습니다.

---

## 무엇이 증명이고 무엇이 테스트인가

| 부분 | 상태 | 방법 |
|---|---|---|
| 허용된 모든 입력에서 규칙의 답 | **증명** | Z3, 비트벡터 의미론 ([참조 평가기](crates/axiom-verify/src/reference.rs)) |
| 넘침 없음, 서로 모순인 `need` 줄 보고 | **증명** | Z3 |
| `promise` 줄, 리스트·반복·재귀에 대한 사실 | **증명** | Z3와 Lean 4 보조정리 |
| 생성된 JS, Python, Rust, Go, WASM이 증명된 식과 같음 | **테스트** | 차등 테스트: 예시 규칙을 `need` 경계값에서 AMI, WASM, JS, Python으로 돌려 결과가 같아야 함. Rust와 Go 출력은 컴파일하고 일부만 확인 |
| 파서 (`.ax` 소스 → contract IR) | 신뢰 | 단위 테스트, 예시 테스트 |
| SMT 인코딩 (`axiom-verify`) | 신뢰 | 단위 테스트와 참조 평가기 |
| Z3, Lean | 신뢰 | 외부 도구 |
| 페이지 effect (호스트 호출) | **검증 안 됨** | 모든 빌드 보고서에 `UNVERIFIED`로 표시 |

증명이 말해주는 것은 코드가 **규칙**대로 동작한다는 것입니다. 규칙이 의도와 같은지는
사람이 확인해야 합니다. 세 가지가 도와줍니다. 규칙 안에 `example fee(50000) is 0`처럼 적으면
답이 다를 때 빌드가 실패하고, `tenet diff old.ax new.ax`는 규칙을 고친 뒤 답이 달라진 입력을
보여주거나 달라진 답이 없음을 증명합니다. [`promises.ax`](docs/writing-specs.md#promises-between-rules)에는
"환불은 상품 금액을 넘지 않는다"처럼 규칙 사이에 늘 지켜야 할 것을 적습니다. 에이전트가 규칙을
어떻게 고치든 어기면 통과하지 못합니다.

---

## 실험: 코딩 에이전트에게 이게 필요한가?

이 프로젝트에 가장 중요한 가정을 시험했습니다. AI 코딩 에이전트가 JS를 직접 쓸 때보다
Tenet을 거칠 때 돈 계산을 더 정확하게 쓸까? ([benchmarks/agent-eval](benchmarks/agent-eval))

- 과제 12개: 배송비, 카드 수수료, 누진세, 나눠 내기, 연체료, 쿠폰, 일할 환불,
  그리고 중간값이 2⁵³을 넘는 과제 2개.
- 조건 4개: {Haiku, Sonnet} × {JS 직접 작성, `.ax` 작성 후 빌드}.
- 독립 오라클로 만든 숨겨진 경계값·무작위 케이스 34,662개로 채점.

**결과: 모든 조건이 100% 정답.** 명세가 분명하면 지금 모델은 Tenet이 막아주는
오류를 내지 않았습니다 (두 JS 에이전트 모두 2⁵³ 함정을 알아채고 `BigInt`를 썼습니다).
`.ax` 경로는 시간이 1.4–3배 걸렸습니다. 에이전트는 문서만 보고 언어를 익혀 2분 안에
모든 규칙을 검증받았습니다. 다만 1차에서 Haiku는 JS로는 도구를 2번, Tenet으로는 14번 썼습니다.
작은 모델에게 아직 충분히 쉽지 않다는 뜻입니다.

이어서 서로를 부르는 규칙 8개를 고치는 과제를 같은 모델로 조건마다 두 번씩 돌렸습니다.
8번 모두 정답이었고 어느 쪽도 회귀가 없었으며, `.ax`는 시간이 1.5–3배 걸렸습니다.

네 번째에는 오류 문구와 안내서를 고치고 `tenet guide`를 넣기 전과 뒤에, Haiku가 첫 과제를 몇 번 만에
쓰는지만 쟀습니다. 안내서를 주지 않았을 때 실패한 `tenet` 실행은 한 번 쓸 때 평균 10번에서 3번으로
줄었습니다. 안내서를 주면 전에도 거의 실패하지 않아 차이가 없었습니다. 조건마다 3회뿐이고, 같은 과제에서
나온 실수를 보고 고친 것입니다.

다섯 번째는 더 어려웠습니다. 서로를 부르는 함수 15개를 네 번 이어서 고치는데, 요청대로만 고치면
일부 주문에서 적어 둔 정책 9개 중 하나가 깨집니다. Haiku로만 조건마다 여섯 번 돌렸습니다.

| | 전부 맞은 횟수 |
|---|---|
| JS | 6번 중 4번 |
| JS와 무작위 정책 테스트 | 6번 중 4번 |
| Tenet 8.0 | 6번 중 3번 |
| Tenet 8.0 다음 판 | 6번 중 6번 |

8.0에서 틀린 세 번은 모두 언어의 함정 하나 때문이었습니다. `up(a / b / c)`가 예상과 다르게 반올림되는데도
빌드가 통과했습니다. 이제는 오류입니다. 마지막 줄은 그 함정을 찾은 과제로 다시 잰 것이고 횟수도 적으니,
증명이 아니라 좋은 신호 정도로 보세요. Tenet에서 정책이 깨진 일은 없었습니다. JS는 틀렸을 때도 에이전트가
다 맞았다고 했습니다. 도구 호출은 Tenet이 3분의 1쯤 많았습니다.

여섯 번째는 새 과제 4개로 한 시험 측정이고, Haiku로 조건마다 12번 돌렸습니다. 전부 맞은 것은 JS 10번,
JS와 정책 테스트 12번, Tenet 10번입니다. 차이를 가려내기에는 적은 횟수입니다. 코드가 틀린 것은 Tenet 2번뿐이었고,
둘 다 약속은 모두 증명됐는데 에이전트가 다 됐다고 했습니다. 도구 호출도 Tenet이 가장 많아, JS와 정책 테스트의 1.9배였습니다.

이 실험이 재지 못한 것: 모호하거나 틀린 명세, 큰 코드, 사람이 검토하는 비용.

---

## 빠른 시작

배포된 바이너리를 설치하거나 (`npm install -g tenet-lang`, GitHub Releases,
VS Code 확장, [설치](docs/setup.md) 참고) 소스에서 빌드합니다:

```bash
cargo build -p axiom-cli --release

# 규칙 하나를 증명하고 실행
./target/release/tenet run examples/rules/fit_price.ax -- 10 20 80   # result: 20

# 기존 앱에 증명된 규칙 추가 (JS/TS, Rust, Python, Go 자동 감지)
cd path/to/your-app && tenet init rules && cd rules && tenet build
```

더 많은 예시: [examples/](examples) (규칙, 길이 무관 리스트, 재귀, 모듈, 나눠 내기 앱).
제한 사항: [limitations](docs/limitations.md).

---

## 저장소 구조

```text
crates/
  axiom-parser/      .ax 렉서, 파서, 타입 검사, 범위 분석
  axiom-ami/         AMI 식 트리와 평가기
  axiom-verify/      SMT 인코딩, Z3 증명, 참조 평가기
  axiom-synth/       쓴 답을 식으로 바꾸기, 성질만 쓴 계약의 탐색
  axiom-wasm/        WASM 바이너리 직접 생성과 wasmi 런타임
  axiom-project/     여러 파일 프로젝트, import, 링크
  axiom-application/ 앱 값과 검증된 WASM으로 들어가는 경계
  axiom-prove/       다른 언어로 쓴 코드의 정책 증명: 정확한 계산인지, 깨지는 입력이 있는지
  axiom-ts/          `tenet prove`가 읽는 TypeScript
  axiom-cli/         `tenet` 명령, JS/Rust/Python/Go 출력기, Lean 내보내기
proofs/lean/         리스트, 반복, 정산에 대한 Lean 4 보조정리
editors/vscode/      .ax 문법과 명령
benchmarks/          에이전트 실험
docs/                언어 안내, 제한 사항, 설치, 오류 처리
```

크레이트 의존 방향은 [테스트](crates/axiom-cli/tests/crate_boundaries.rs)가 강제합니다.

---

## 만든 과정

Tenet은 AI 코딩 에이전트(Claude Code)가 구현을 함께 맡는 방식으로 만들었습니다.
저는 방향을 정하고, 설계와 합격 기준을 쓰고, 변경을 검토하고, 무엇을 내보낼지
결정했습니다.

이게 가능했던 건 에이전트를 믿지 않아도 되는 부분들 덕분입니다:

- **검증기가 에이전트를 검사한다.** 규칙은 증명되거나 거부될 뿐이고, 에이전트가
  말로 Z3를 넘어갈 수는 없습니다. 출력기 결과는 차등 테스트에서 증명된 식과 같아야
  합니다.
- **에이전트가 지킬 규칙은 적어두는 데서 끝나지 않고 강제된다.** 에이전트 지침의
  규칙마다 어기면 실패하는 검사가 짝지어져 있습니다. [CI](.github/workflows/ci.yml)가
  테스트, doctest, `cargo fmt`를 돌리고, [테스트 하나](crates/axiom-cli/tests/crate_boundaries.rs)가
  크레이트 의존 방향을, [또 하나](crates/axiom-cli/tests/readme_facts.rs)가 이 README의
  버전, 링크, 크레이트 목록, 실험 숫자를 원본과 대조합니다. 같은 실수를 두 번 고쳐야
  했을 때는 지침을 늘리지 않고 검사를 하나 더 만들었습니다.
- **작업은 이슈와 PR로 흐른다.** 명세는 GitHub Issues에 두고, 모든 변경은 CI를
  통과해야 하는 PR로 들어가며, 릴리스는 `main`에서 만듭니다.
- **빠져나간 버그는 기록한다.** 6.0.4의 부호 있는 비교 버그는 검증기에 있었고,
  검증기는 다른 무엇도 검사하지 않는 유일한 부분입니다. 그래서 위 표에서 Z3와 검증기를
  "증명"이 아니라 "신뢰"로 적었습니다.

위의 에이전트 실험은 같은 구성을 반대로 쓴 것입니다. 에이전트가 사용자이고, 도구가
시험 대상입니다.

---

## 배운 것

- **증명은 범위를 정하기 쉬운 부분이고, 누가 필요로 하는지는 그렇지 않다.**
  파이프라인은 동작하고 측정할 수 있었습니다. 하지만 메이저 버전 6개를 만들 때까지
  사용자를 찾지 못했고, 에이전트 실험은 가장 뻔한 쓰임새가 제가 가정한 것보다
  약하다는 것을 보여줬습니다.
- **무엇이 증명인지 정확히 말해야 한다.** 증명은 식을 덮고, 출력기는 테스트되며,
  검증기 자체는 신뢰합니다. 일부 부호 있는 비교를 부호 없는 비교로 다룬 검증기
  버그(6.0.4에서 수정)가 위 표가 왜 중요한지 보여줬습니다.

## 라이선스

[MIT](LICENSE-MIT) 또는 [Apache-2.0](LICENSE-APACHE) 중 원하는 쪽으로 사용할 수 있습니다.
