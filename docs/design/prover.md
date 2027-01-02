# 시제품 범위: `tenet prove`

상태: 8.1.0에 시험판으로 배포한다. 2027-01-02. [로드맵](roadmap.md)의 1단계다.

## 한 줄로

> 평범한 TypeScript 계산 함수와 정책 파일을 읽고, 정책이 **모든 입력에서** 지켜지는지 증명하거나 깨지는 입력을 알려 준다.

코드를 만들지도 고치지도 않는다. 앱은 원래의 `.ts`를 그대로 쓴다.

## 쓰는 모습

계산 함수는 그대로 둔다. 새로 배울 문법이 없다.

```ts
// pay.ts
export function gross(hours: number, wage: number): number {
  if (!Number.isInteger(hours) || hours < 0 || hours > 300) throw new RangeError("hours");
  if (!Number.isInteger(wage) || wage < 10000 || wage > 100000) throw new RangeError("wage");
  return hours * wage;
}

export function deductions(hours: number, wage: number, advance: number): number {
  if (!Number.isInteger(advance) || advance < 0 || advance > 3000000) throw new RangeError("advance");
  return Math.floor((gross(hours, wage) * 9) / 100) + advance;
}
```

정책은 참이어야 할 것을 답하는 함수다. 사람이 정하고, AI는 고치지 않는다.

```ts
// pay.policy.ts
import { deductions, gross } from "./pay.ts";

/** 공제는 급여의 절반을 넘지 않는다. */
export function at_most_half(hours: number, wage: number, advance: number): boolean {
  return deductions(hours, wage, advance) <= Math.floor(gross(hours, wage) / 2);
}
```

```text
$ tenet prove pay.policy.ts
error: pay.policy.ts:4: policy at_most_half is broken
  for hours = 0, wage = 10000, advance = 1
  deductions(0, 10000, 1) is 1
  gross(0, 10000) is 0
  change the code the policy calls, not the policy
```

정책 파일도 평범한 TypeScript라서 테스트에서 그대로 부를 수 있다. 입력 사이의 조건은 `if (low > high) return true;`처럼
적는다.

## 결과

| 결과 | 뜻 | 종료 코드 |
|---|---|---|
| `holds` | 받아들이는 모든 정수 입력에서 증명됨 | 0 |
| `is broken` | 보여 준 입력에서 깨짐. 실제로 계산해 확인한 것만 이렇게 말한다 | 1 |
| `is not proven` | 깨지는 입력도 못 찾고 증명도 못 함 | 1 |
| `covers no input` | 받아들이는 입력이 하나도 없음 | 1 |
| `cannot read` | 범위 밖의 코드. 파일, 줄, 까닭을 말한다 | 1 |

하나라도 `holds`가 아니면 전체가 실패한다. `--json`은 같은 내용을 필드로 낸다. 정책은 정책 파일에서 `export`한 함수다.

### 달라진 답

`tenet prove --base main`은 정책 결과에 더해, `main`의 코드와 답이 달라진 함수마다 입력 하나와 앞뒤 답을 보여 준다.
받는 입력이나 입력의 수가 달라진 것도 알린다. 정책 파일이 달라진 것도 알린다. 알리기만 하고 실패로 세지 않는다.
비교하는 것은 정책이 쓰는 파일에서 `export`한 함수다.

까닭: 6차의 Tenet 실패 2번은 약속을 모두 지키면서 틀렸다. 하나는 함수에 입력을 더해 원래 호출이 안 되게 했고,
다른 하나는 낮춰야 할 값 대신 합계만 잘랐다. 정책 증명만으로는 둘 다 놓친다. 이 출력이 막아 준다는 보장은 없으며,
실험에서 확인한다.

## 읽는 TypeScript

| 읽는다 | 첫 시제품에서는 거절한다 |
|---|---|
| `function`, 식 하나나 본문이 있는 화살표 함수 | 클래스, 제네릭, 클로저, `async` |
| `number`, `boolean` 입력과 답 | 문자열, 객체, 배열, `bigint`, `null`, `undefined` |
| `const`, `if`/`else`, `return`, 조건식 | `let`에 다시 넣기, 반복문, `switch`, `try` |
| `+ - *`, 비교, `===`, `!==`, `&& \|\| !` (참과 거짓에만) | `==`, 비트 연산, 숫자를 참과 거짓으로 쓰기 |
| `Math.floor(a / b)`, `Math.ceil(a / b)`, `%`, `Math.min`, `Math.max` | 묶지 않은 `/`, 소수, 그 밖의 `Math` |
| 맨 앞의 `if (...) throw` | 계산 도중의 `throw` |
| 같은 파일이나 상대 경로에서 가져온 함수 부르기 | 재귀, 패키지의 함수, `Date`, `Math.random`, 바깥 변수 |
| 숫자와 참, 거짓인 모듈의 `const` | `any`, 타입 단언 |

- 답 없이 `throw`만 하는 도우미(`check(value, low, high)`)도 읽는다. 6차 과제의 코드가 이 모양이다.
- 정책이 부르는 함수만 본다. 파일의 나머지에 읽지 못하는 코드가 있어도 된다.
- 거절할 때는 바꿔 쓸 말을 알려 준다. 짐작해서 넘어가지 않는다.
- 다시 넣지 않는 `let`은 `const`처럼 읽는다.

## 숫자의 뜻

TypeScript의 `number`는 정수가 아니라 배정밀도 소수다. 여기서 틀리면 증명이 거짓이 된다.

- **정수만 다룬다.** 함수가 `Number.isInteger`로 막지 않는 입력은 "정수일 때만 증명함"이라고 결과에 적는다.
- **중간값까지 모두 2^53 - 1 이하**임을 증명한다. 넘을 수 있으면 그 줄과 입력을 보여 주고 실패한다. 이 안에서는
  `+ - *`가 정확하다.
- `Math.floor(a / b)`는 `a`가 0 이상이고 2^53 - 1 이하이며 `b`가 1 이상이면 정수 나눗셈과 같다. 엔진의 `/`로 옮긴다.
  `Math.ceil`도 같다. `a`가 음수일 수 있는 나눗셈은 첫 시제품에서 `is not proven`으로 끝나고 그 입력을 보여 준다.
- 0으로 나눌 수 있으면 실패다.
- 정책에 나온 **모든 함수가 받아들이는 입력**만 본다. `throw`하는 입력은 정책이 다루지 않는다. AI가 입력을 거절해서
  정책을 피하는 일은 `--base`의 출력에서 드러난다.

## 만든 모양

증명 엔진은 언어와 떨어져 있다. 언어마다 다른 것은 읽는 크레이트에만 있다.

| 곳 | 하는 일 |
|---|---|
| `crates/axiom-ts` | TypeScript를 `oxc_parser`로 읽고, 불린 함수를 펼쳐 식으로 옮긴다. 찾은 입력으로 코드를 JavaScript처럼 실제로 계산해 본다 |
| `crates/axiom-prove` | 언어와 상관없는 부분. 계산이 정확한지, 정책이 지켜지는지, 두 판의 답이 같은지 정한다. 정확한 수의 한도는 읽는 쪽이 넘긴다 |
| `crates/axiom-verify` | 바꾸지 않았다. `promise::check`에 64비트 정수(`wide`)로 묻는다 |
| `crates/axiom-cli` | `prove` 명령, 출력, `--json`, `--base` |

순서는 이렇다.

1. 곱셈과 나눗셈 같은 연산마다 "한도를 넘지 않는다", "0으로 나누지 않는다"를 확인한다. 대부분은 입력의 범위만으로 정해지고,
   남은 것만 Z3에 묻는다. 하나라도 깨지면 정책은 묻지 않는다.
2. 깨지는 입력을 먼저 찾아본다. 비교의 결과가 바뀌는 자리(세율이 바뀌는 금액)로 입력을 하나씩 옮겨 간다.
3. 못 찾으면 Z3로 증명한다. 증명도 못 하면 더 오래 찾아본다.

만들며 확인한 것:

- 64비트로도 `payroll`의 정책 셋은 기본 작업량 안에 끝난다.
- 부호 있는 정수로 통일해서, 중간에 음수가 되는 뺄셈도 그대로 읽는다.
- 펼친 `payroll`은 한도(20만 노드) 안이다. 한도를 넘는 코드는 `is not proven`으로 끝난다.

## 믿는 것

| 부분 | 상태 |
|---|---|
| 정책이 모든 입력에서 지켜짐 | 증명 (Z3) |
| TypeScript를 엔진의 식으로 옮긴 것이 맞음 | **테스트.** 여기가 새로 믿어야 할 곳이다 |
| Z3, TypeScript 파서 | 신뢰 |

옮긴 것은 이렇게 확인한다: 시험용 함수마다 경계값과 무작위 입력을 Node로 실제 실행한 답과 엔진이 계산한 답을 비교한다.

## 다 됐다고 보는 기준

| 기준 | 결과(2027-01-02) |
|---|---|
| 1. 6차 `payroll`의 맞는 답을 보통의 TypeScript 함수로 옮기면 정책 셋이 `holds`다 | 됨 |
| 2. 정책이 깨지게 한 군데씩 바꾼 10개에서 모두 깨지는 입력이 나오고, Node로 돌려도 깨진다 | 됨. 12개 |
| 3. 위 표의 "거절한다"마다 테스트가 있고, 모두 `cannot read`와 줄 번호를 낸다 | 됨. 54가지 |
| 4. 중간값이 2^53을 넘는 함수는 통과하지 못한다 | 됨 |
| 5. Node와 엔진의 답이 함수 20개, 함수마다 입력 1만 개에서 같다 | 됨. 22개 |
| 6. `payroll` 전체가 10초 안에 끝난다 | 됨. 4코어에서 약 1.5초 |

시험은 `crates/axiom-cli/tests/prove.rs`와 `crates/axiom-ts/tests/agree.rs`에 있다. 무작위로 만든 함수와 정책에서
`holds`라고 한 것이 실제로 깨지지 않는지도 본다.

**남은 약점:**

- `payroll`을 45가지로 망가뜨려 보니, 세율이 바뀌는 금액을 1원 올린 3개는 정책 2가 `is not proven`으로 끝났다. 그중 5000000을
  5000001로 바꾼 것은 실제로 깨지는데 입력을 보여 주지 못한다. 급여가 정확히 5000001원과 5000002원일 때만 깨진다. 통과시키지는
  않지만 10~20초가 걸리고, AI에게 무엇이 틀렸는지 알려 주지 못한다.
- 다른 파일이 실행 중에 `Math`를 바꿔치기하는 코드는 알아채지 못한다. 같은 파일 안에서 바꾸면 거절한다.

8.1.0에 시험판으로 넣는다. 정식 배포는 실험 결과를 보고 정한다.

## 다른 언어로 넓히기

언어마다 새로 만드는 것은 **읽는 부분과 숫자의 뜻**이다. 정책 검사, 반례 찾기, 비교, 출력은 함께 쓴다.

| | TypeScript | Python |
|---|---|---|
| 정수 | 2^53 - 1까지 정확. 넘는지 증명해야 한다 | 한도가 없다. 엔진의 64비트를 넘는지만 본다 |
| 내림 나눗셈 | `Math.floor(a / b)` | `a // b` |
| 거절 | `throw` | `raise` |
| 정책 파일 | `*.policy.ts` | 참과 거짓을 답하는 함수가 든 `.py` |

그래서 `axiom-verify`에는 TypeScript만의 것을 넣지 않는다. 2^53 같은 한도는 읽는 쪽이 정해 넘긴다.
