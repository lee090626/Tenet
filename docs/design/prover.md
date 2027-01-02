# 시제품 범위: `tenet prove`

상태: 설계, 구현 전. 2027-01-02. [로드맵](roadmap.md)의 1단계다. 0단계를 통과해야 만든다.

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
error: pay.policy.ts:5: policy at_most_half is broken
  for hours = 0, wage = 10000, advance = 1
  deductions(0, 10000, 1) is 1
  gross(0, 10000) is 0
  change pay.ts, not the policy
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

하나라도 `holds`가 아니면 전체가 실패한다. `--json`은 같은 내용을 필드로 낸다.

### 달라진 답

`tenet prove --base main`은 정책 결과에 더해, `main`의 코드와 답이 달라진 함수마다 입력 하나와 앞뒤 답을 보여 준다.
받는 입력이나 입력의 수가 달라진 것도 알린다. 알리기만 하고 실패로 세지 않는다.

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

## 숫자의 뜻

TypeScript의 `number`는 정수가 아니라 배정밀도 소수다. 여기서 틀리면 증명이 거짓이 된다.

- **정수만 다룬다.** 함수가 `Number.isInteger`로 막지 않는 입력은 "정수일 때만 증명함"이라고 결과에 적는다.
- **중간값까지 모두 2^53 - 1 이하**임을 증명한다. 넘을 수 있으면 그 줄과 입력을 보여 주고 실패한다. 이 안에서는
  `+ - *`가 정확하다.
- `Math.floor(a / b)`는 `a`가 0 이상이고 2^53 - 1 이하이며 `b`가 1 이상이면 정수 나눗셈과 같다. 엔진의 `/`로 옮긴다.
  `Math.ceil`도 같다. `a`가 음수일 수 있는 나눗셈은 첫 시제품에서 거절한다.
- 0으로 나눌 수 있으면 실패다.
- 정책에 나온 **모든 함수가 받아들이는 입력**만 본다. `throw`하는 입력은 정책이 다루지 않는다. AI가 입력을 거절해서
  정책을 피하는 일은 `--base`의 출력에서 드러난다.

## 만드는 법

증명 엔진은 이미 언어와 떨어져 있다. `.ax`를 읽은 결과인 `Contract`와 `SpecExpr`(`crates/axiom-parser/src/ast.rs`)만
받기 때문이다. TypeScript를 같은 모양으로 옮기면 나머지는 그대로 쓴다.

| 곳 | 할 일 |
|---|---|
| `crates/axiom-ts/` (새로 만듦) | TypeScript를 읽어 `Contract`로 옮긴다. 불린 함수는 펼친다. 읽는 데는 `oxc_parser`를 먼저 시험한다 |
| `crates/axiom-verify` | 정책은 `promise::check`, 달라진 답은 `diff::compare`. 64비트 정수(`wide`)를 쓰고 2^53 한도를 확인할 것으로 더한다 |
| `crates/axiom-cli` | `prove` 명령, 출력, `--json`, `--base` |
| `README.md`, `README.ko.md` | 저장소 구조에 새 크레이트. `readme_facts.rs`가 확인한다 |

만들 때 먼저 확인할 것:

1. 64비트로 물으면 32비트보다 증명이 느려진다. `payroll`의 정책 셋이 기본 작업량 안에 끝나는가.
2. 중간에 음수가 되는 뺄셈. 엔진은 음수가 있는 규칙과 없는 규칙을 섞지 못한다. `payroll`의 맞는 답에도
   `Math.max(hours - 200, 0)`이 있으므로 거절하고 넘어갈 수 없다.
3. 함수를 펼치면 식이 커진다. 지금 한도는 20만 노드다(`MAX_EXPR_NODES`).

## 믿는 것

| 부분 | 상태 |
|---|---|
| 정책이 모든 입력에서 지켜짐 | 증명 (Z3) |
| TypeScript를 엔진의 식으로 옮긴 것이 맞음 | **테스트.** 여기가 새로 믿어야 할 곳이다 |
| Z3, TypeScript 파서 | 신뢰 |

옮긴 것은 이렇게 확인한다: 시험용 함수마다 경계값과 무작위 입력을 Node로 실제 실행한 답과 엔진이 계산한 답을 비교한다.

## 다 됐다고 보는 기준

1. 6차 `payroll`의 맞는 답(`reference.js`의 세 요청 뒤)을 보통의 TypeScript 함수로 옮기면 정책 셋이 `holds`다.
2. 같은 코드를 정책이 깨지게 한 군데씩 바꾼 10개에서 모두 깨지는 입력이 나오고, Node로 돌려도 깨진다.
3. 위 표의 "거절한다"마다 테스트가 있고, 모두 `cannot read`와 줄 번호를 낸다.
4. 중간값이 2^53을 넘는 함수는 통과하지 못한다.
5. Node와 엔진의 답이 함수 20개, 함수마다 입력 1만 개에서 같다.
6. `payroll` 전체가 10초 안에 끝난다. 넘으면 AI가 기다리는 비용이 되므로 까닭을 적는다.

배포하지 않는다. 브랜치의 `tenet`으로 실험까지 마친 뒤 정한다.

## 다른 언어로 넓히기

언어마다 새로 만드는 것은 **읽는 부분과 숫자의 뜻**이다. 정책 검사, 반례 찾기, 비교, 출력은 함께 쓴다.

| | TypeScript | Python |
|---|---|---|
| 정수 | 2^53 - 1까지 정확. 넘는지 증명해야 한다 | 한도가 없다. 엔진의 64비트를 넘는지만 본다 |
| 내림 나눗셈 | `Math.floor(a / b)` | `a // b` |
| 거절 | `throw` | `raise` |
| 정책 파일 | `*.policy.ts` | 참과 거짓을 답하는 함수가 든 `.py` |

그래서 `axiom-verify`에는 TypeScript만의 것을 넣지 않는다. 2^53 같은 한도는 읽는 쪽이 정해 넘긴다.
