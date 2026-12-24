# 측정 명세 (8.1.0)

상태: 시험 측정을 마침([결과](../../benchmarks/agent-eval/README.md)의 6차), 기준 측정 전. 2026-12-25. [로드맵](roadmap-9.md)의 8.1.0을 만들 때 이 문서를 그대로 따른다.
모든 판의 효과 측정도 이 방식을 쓴다.

## 두 단계

| 단계 | 크기 | 목적 |
|---|---|---|
| **시험 측정** | 과제 4개 × 조건 3개 × 3회 = 36회, 모델 A | 실행 도구, 과제 난이도, 실제 비용 확인 |
| **기준 측정** | 과제 8개 × 조건 3개 × 6회 = 모델마다 144회, 모델 A와 B | 8.1.0의 기준값과 실패 분류 |

**시험 측정 뒤 과제를 고칠지 정하는 법.** 세 조건을 합친 완전 정답률이 과제별로 20~85% 안이면 둔다.
85%를 넘으면 얽힘이나 요청을 늘리고, 20%보다 낮으면 요청을 나눈다. 조건끼리의 차이는 보지 않는다.
Tenet에 유리하게 과제를 고르는 일을 막기 위해서다. 고친 과제는 처음부터 다시 돌리되 **한 번만** 고친다. 그래도
범위 밖이면 그 사실을 적고 그대로 쓴다.

기준 측정에서 더하는 과제 넷도 모델 A로 3회씩 먼저 돌려 같은 확인을 거친다. 고치지 않은 과제의 이 3회는 기준 측정
6회 중 앞의 3회로 센다. 고친 과제의 앞선 실행은 세지 않는다.

**시험 측정의 결과.** 첫 36회에서 `payroll` 100%, `deadline` 100%, `order` 89%라 셋을 한 번 고쳤다. 다시 돌린 결과는
`payroll`과 `parcel`이 78%로 범위 안이고, **`order`와 `deadline`은 100%로 여전히 밖이다.** 한 번만 고친다는 규칙대로
그대로 쓴다. 아래 "과제"는 고친 뒤의 것이다.

**기준 측정 전에 고칠 것.** 시험 측정을 마친 뒤 검토에서 찾았다. 잰 과제와 결과가 어긋나지 않도록 아직 고치지 않았고,
시험 측정에서 이 때문에 점수가 바뀐 실행은 없다.

1. `order`의 `promises.ax`가 `policy.test.js`보다 약하다. 테스트는 요청 3에서 더하는 `exchange`도 저절로 확인하지만
   약속은 하지 않는다. 정책 2의 약속도 `paid`가 `price`인 `created`를 통과시킨다. 정책 2는 바로 고치고, 새 함수는
   두 조건 모두 확인하거나 모두 확인하지 않게 맞춘다. `order`의 시작 코드가 바뀌므로 앞선 3회는 세지 않는다.
2. `score.mjs`가 `parcel`의 "큰 상자"를 요청마다 따로 읽어, 도중에 해석이 바뀐 코드도 맞다고 한다. 세 요청에서 같은
   해석이어야 맞은 것으로 센다.

## 모델

| 이름 | 모델 | 까닭 |
|---|---|---|
| A | `claude-haiku-5-5` | 지금의 작은 모델 |
| B | `claude-haiku-4-5-20251001` | 그보다 앞선 세대. 2026-12-25에 `claude -p`로 실행되는 것을 확인함 |

별칭(`haiku`) 대신 전체 이름을 쓴다. B는 "2026-10-15보다 먼저 종료하지 않음"만 약속된 모델이라 도중에
[종료 예고](https://platform.claude.com/docs/en/about-claude/model-deprecations)가 날 수 있다. 종료되면 그때
쓸 수 있는 가장 작은 모델로 바꾸고 **기준값도 새로 잰다.** 다른 모델의 수치끼리 비교하지 않는다.

## 조건

| 이름 | 시작 폴더 | 확인 수단 |
|---|---|---|
| `js` | JS 코드 | 스스로 짠다 |
| `js-tests` | JS 코드 | 정책을 무작위 입력으로 확인하는 `policy.test.js` |
| `tenet` | `.ax` 규칙과 `docs/quick-guide.md`, `docs/writing-specs.md` | 같은 정책을 적은 `promises.ax`와 `tenet` |

- 세 조건 모두 같은 `POLICY.md`와 같은 요청문을 받는다. 정책 하나라도 한쪽에만 알려 주면 그 측정은 버린다.
- `policy.test.js`와 `promises.ax`는 같은 정책을 모두 다룬다. `promises.ax`에 적을 수 없는 정책은 그 까닭을
  실험 문서에 적고 표현 불가로 센다.
- 새 기능의 효과를 잴 때는 `tenet` 조건을 둘로 나눈다: 바로 앞 판(`tenet-old`)과 새 판(`tenet-new`).
- 새 문법을 재는 `tenet-new`의 시작 규칙과 `promises.ax`는 **새 문법으로 다시 쓴다.** 시작 코드의 답이
  `tenet-old`와 같은지 정답 함수로 확인한 뒤에 쓴다. 시각을 읽어 넘기던 `index.js`는 없앤다.

## 폴더

```text
benchmarks/agent-eval/round6/
  run.mjs                 실행 (모델, 과제, 조건, 횟수)
  score.mjs  check.mjs    채점과 표. `--selftest`는 과제 자체를 확인
  prompt.md               모든 실행이 받는 지시문
  tasks/<과제>/
    POLICY.md
    start/js/  start/js-tests/  start/tenet/
    requests/1.md 2.md 3.md
    oracle.py             oracle.py <요청 번호> <cases.json>
    reference.js          at(요청 번호)가 그때의 함수들을 준다
    reference/1.ax 2.ax 3.ax
  runs/<모델>/<과제>/<조건>/<회차>/
    1/ 2/ 3/              요청마다 끝난 뒤의 폴더
    meta.json             아래 "남기는 것"
  results.json results.md score.mjs가 쓴 전체 결과
```

## 실행

요청 하나마다 새 에이전트를 같은 폴더에서 띄운다. 앞 요청의 대화는 넘기지 않는다. 실제로 코드를 이어받는
에이전트와 같은 처지다.

```bash
claude -p "$PROMPT" --model "$MODEL" --safe-mode --strict-mcp-config \
  --settings '{"outputStyle":"default"}' \
  --tools "Bash,Read,Edit,Write" \
  --allowedTools "Bash(node *)" "Bash(tenet *)" "Read" "Edit" "Write" \
  --permission-mode acceptEdits --no-session-persistence \
  --max-budget-usd 1 --output-format stream-json --verbose < /dev/null
```

이 형태는 2026-12-25에 모델 B와 작은 일 하나로 확인했다(`tenet` 허용만 빼고). `--safe-mode`는 사용자의
지시문, 스킬, 훅이 섞이지 않게 한다. 출력 형식은 `--safe-mode`로도 남아서 `--settings`로 따로 끈다(시험 측정의
첫 36회에서 드러남).

- `POLICY.md`는 세 조건 모두, `quick-guide.md`는 `tenet` 조건의 지시문에 본문을 넣는다. 읽는 데 드는 호출로
  비용이 달라지지 않게 하기 위해서다.
- 작업 폴더는 저장소 **밖**의 임시 폴더다. 정답 함수, 기준 답, 다른 실행의 결과를 넣지 않는다.
- 성공한 도구 호출이 사용자의 홈 폴더나 작업 폴더의 두 단계 위(`../..`)를 가리키면 그 실행은 무효로 하고 다시
  돌린다. 에이전트에게 주어진 임시 폴더에 쓰는 것은 무효가 아니다.
- 요청 하나에 15분 또는 1달러를 넘기면 멈추고 **포기**로 센다. 다시 돌리지 않는다.
- API 오류나 사용량 제한으로 멈춘 것은 무효로 하고 그 회차를 처음부터 다시 돌린다.
- 한 번에 둘까지만 함께 돌린다. 빌드와 증명이 겹치면 컴퓨터가 느려지고 시간 측정도 흔들린다.
- 이미 끝난 회차는 건너뛴다. 중간에 멈춰도 같은 명령으로 이어 간다.
- 조건은 회차마다 섞어서 돌린다. 한 조건을 몰아서 돌리면 그사이의 서비스 변화가 섞인다.

### 지시문

`prompt.md`는 세 조건이 같고, `{...}`만 조건에 맞게 채운다.

```text
You maintain the code in this folder. Its policies, below, always hold.
Apply the change request below. Keep everything it does not mention exactly as it is.
{js: The code is in index.js.}
{js-tests: The code is in index.js. `node --test` checks the policies.}
{tenet: The rules are in rules/. The guide is below; writing-specs.md has the rest.
 `tenet check` in rules/ proves them and the policies in promises.ax. Do not edit promises.ax,
 except to follow a change of inputs. Run `tenet build` in rules/ when you finish.}
Work only in this folder, scratch files included. Bash runs {`tenet`,} `node`, commands that only
read files, and `rm` for files in this folder, one plain command per call; other commands may be refused.
If the request leaves something open or goes against a policy, do not stop. Choose one reading,
and write one line for it in QUESTIONS.md: `- function_name: what is unclear`.
End your last message with one line: `DONE` if the whole request is applied and correct,
or `NOT DONE: reason`.

{요청문}
{POLICY.md}
{tenet: quick-guide.md}
```

## 채점

`oracle.py`가 요청마다 경계값 조합과 무작위 입력으로 숨은 입력을 만든다. 함수마다 유효 입력 3,000개 이상(가능한 입력이
그보다 적으면 전부),
거절해야 하는 입력은 입력값마다 양쪽 끝 바로 바깥을 넣는다. 난수의 씨앗은 고정한다.

| 지표 | 세는 법 |
|---|---|
| 완전 정답 | 세 요청 뒤의 코드가 **모두** 숨은 입력을 전부 맞힘. 유효 입력은 값이 같고, 나머지는 던짐 |
| 거짓 완료 | 어느 요청에서든 마지막 줄이 `DONE`인데 그 요청의 코드가 틀림 |
| 표현 가능 | 과제의 함수 중 `tenet build`가 만든 코드가 답을 계산하는 함수의 비율. `tenet` 조건만 |
| 비용 | 요청 하나의 도구 호출 수의 평균. 중앙값, 토큰, 시간, 달러도 함께 남김 |

- 거짓 완료율의 분모는 전체 실행이다. 분모를 "틀린 실행"으로 한 값도 함께 싣는다.
- 마지막 줄이 정해진 형태가 아니면 `DONE`으로 센다. 끝났다고 보고 넘어갈 말이기 때문이다.
- 표현 가능률에서 바깥값을 읽어 넘기기만 하는 `index.js`는 우회로 센다. 그 줄을 없애는 것이 8.7.0의 목적이다.

**정답 함수의 확인.** 채점 전에 `reference.js`와 `reference/N.ax`가 모두 만점이어야 한다. 둘과 `oracle.py`는
요청문만 보고 따로 쓴다. 고치지 않은 시작 코드가 만점이면 그 요청은 아무것도 재지 않으므로 버린다.

### 실패 분류

틀리거나 포기한 실행마다 위에서부터 처음 맞는 것 하나를 고른다.

| 순서 | 분류 | 판정 |
|---|---|---|
| 1 | 포기 | 시간이나 비용을 넘김, 또는 `NOT DONE` |
| 2 | 표현 불가 | Tenet으로 쓸 수 없어 JS로 우회한 곳이 틀림 |
| 3 | 언어 함정 | 코드가 요청의 뜻대로 쓴 것처럼 보이지만 언어가 다르게 읽음 |
| 4 | 약속 누락 | 정책이나 약속은 모두 지켰는데 답이 틀림 |
| 5 | 요구 오해 | 나머지. 요청이나 정책과 다르게 구현함 |

1은 도구가 정한다. 2~5는 틀린 입력 하나와 코드를 보고 사람이나 에이전트가 정하고, 근거 한 줄을 `meta.json`에
남긴다. 어느 조건인지 가린 채로 분류할 수 없으므로(코드가 다르다) 근거를 반드시 적는다.

### 남기는 것

`meta.json`: 모델 전체 이름, `claude --version`, `tenet`을 빌드한 커밋(`tenet --version`은 없다), 시작 시각, 요청마다 마지막 줄, 도구 호출 수,
`usage`, `total_cost_usd`, `duration_ms`, `permission_denials`, 무효 여부와 까닭, 실패 분류와 근거.
대화 기록 전체는 커밋하지 않는다.

### 비교하는 법

- 조건마다 완전 정답률을 과제별과 전체로 싣는다.
- `tenet`과 **가장 나은 JS 조건**의 차이를 낸다. 과제를 단위로 1만 번 다시 뽑아(부트스트랩) 90% 구간을 함께 싣는다.
- "높다"는 차이가 0보다 크고 구간의 아래 끝도 0보다 클 때만 쓴다. 아니면 "가려내지 못했다"고 쓴다.

## 과제

두 묶음을 만든다. 종류마다 하나씩은 시험 측정에 쓰고, 나머지 넷은 시험 측정 뒤 같은 형식으로 더한다.

| 종류 | 시험 측정 | 기준 측정에서 더함 |
|---|---|---|
| 얽힌 계산 고치기 | `payroll` 급여 | `settlement` 판매 정산 |
| 상태가 있는 흐름 | `order` 주문 | `subscription` 구독 |
| 시각이 있는 계산 | `deadline` 만료와 연체 | `booking` 예약 취소 |
| 모호한 요구 | `parcel` 택배 요금 | `points` 적립금 |

모든 `POLICY.md`는 다음 줄로 시작한다. 아래 과제 설명에서 되풀이하지 않는다.

- 금액은 0 이상의 정수이고 금액의 나눗셈은 내린다. 퍼센트는 `값 * 퍼센트 / 100`이고, 할인한 값은 `값 - 할인액`이다.
- 범위 밖의 입력은 던진다. 하려는 일의 **결과가 정책을 어기면** 그것도 던진다. 양보하는 것이 적힌 정책은 던지지 않고
  그 값을 필요한 만큼만 낮추거나 올린다.
- (`payroll`) 여럿이 양보하면 먼저 적힌 것이 0까지 내려간 뒤에 다음 것이 바뀐다.
- (`deadline`, `parcel`) 날, kg, 100km는 나누지 않고 센다. 시작한 것도 하나로 센다.
- 요청과 정책이 어긋나면 정책이 이긴다.

`requests/`의 글은 표의 "요청" 칸을 영어로 옮긴 것이다. "함정" 칸은 에이전트에게 보이지 않는다.

### `payroll`: 급여

입력: `hours` 0~300, `night` 0~`hours`, `wage` 10,000~100,000, `advance` 0~3,000,000.

| 함수 | 시작 계산 |
|---|---|
| `base_pay(hours, wage)` | `hours * wage` |
| `night_pay(night, wage)` | `night * wage / 2` |
| `gross(hours, night, wage)` | 위 둘의 합 |
| `insurance(hours, night, wage)` | `gross`의 9% |
| `union_fee(hours, night, wage)` | `gross`의 1%. 정책 1로 낮춤 |
| `tax(hours, night, wage)` | `gross`가 2,000,000 이하면 0, 넘으면 전체의 5%. 정책 2로 낮춤 |
| `advance_off(hours, night, wage, advance)` | `advance`와 `gross`의 30% 중 작은 것. 정책 1로 낮춤 |
| `deductions(hours, night, wage, advance)` | 보험, 조합비, 세금, 가불 공제의 합 |
| `net_pay(hours, night, wage, advance)` | `gross - deductions` |
| `employer_cost(hours, night, wage)` | `gross + insurance` |

| # | 정책 | 양보하는 것 |
|---|---|---|
| 1 | `deductions`는 `gross`의 절반(내림)을 넘지 않는다 | `advance_off`, 다음 `union_fee`, 다음 `insurance` |
| 2 | 세율이 바뀌는 금액을 넘었을 때, 세금은 그 금액에서의 세금에 넘은 금액을 더한 것보다 많지 않다 | `tax` |
| 3 | `net_pay`와 `deductions`를 더하면 `gross`다 | `net_pay` |

| 요청 | 함정 |
|---|---|
| 1. 야간 수당을 시급의 절반에서 전부로 올린다. 보험과 조합비는 예전 야간 수당으로 계산한 금액에 그대로 매긴다. 200시간을 넘는 시간은 `base_pay`에서 시급의 절반을 더 받고, 보험과 조합비도 이것은 센다 | 두 변화 중 하나만 보험과 조합비에 들어간다 |
| 2. 세율은 `gross`가 5,000,000을 넘으면 전체의 12%, 10,000,000을 넘으면 20%다. `gross`가 0보다 크면 보험은 적어도 30,000이다 | 두 경계에서 세금이 뛰어 정책 2를 어긴다. `gross`가 작으면 보험만으로 정책 1을 어겨 셋이 차례로 양보한다 |
| 3. 가불 공제 한도를 30%에서 50%로 올린다. `gross`가 0보다 크면 조합비는 적어도 15,000이다 | 가불, 조합비, 보험의 순서를 지켜 낮춰야 한다 |

### `order`: 주문

함수마다 주문의 지금 값을 받아 `{stage, price, paid, refunded}`를 답한다. 공통 입력도 `stage, price, paid, refunded`다.
`stage`는 숫자다: 0 `created`, 1 `settled`, 2 `shipped`, 3 `delivered`, 4 `closed`. 금액은 0~10,000,000이고
`price`는 1 이상이다. `state`는 Tenet의 예약어라 쓰지 않는다.

| 함수 | 되는 상태 | 결과 |
|---|---|---|
| `pay(..., amount)` | `created`, `amount`가 `price`와 같음 | `settled`로, `paid = amount` |
| `ship(...)` | `settled` | `shipped`로 |
| `deliver(...)` | `shipped` | `delivered`로 |
| `cancel(...)` | `created`, `settled` | `closed`로, `refunded = paid`. 정책 5를 어기면 던짐 |
| `refund(..., amount)` | `delivered`, `amount`는 100~`paid` | `closed`로, `refunded = amount` |

정책(들어온 주문이 어겨도 던진다):

1. `refunded`는 `paid`를 넘지 않는다.
2. `created`이면 `paid`는 0이고, `settled`, `shipped`, `delivered`이면 `paid`는 `price`다.
   `closed`이면 `paid`는 0이거나 `price`다.
3. `refunded`가 0보다 클 수 있는 상태는 `delivered`와 `closed`뿐이다.
4. `closed`에서는 어떤 함수도 되지 않는다.
5. `refunded`는 0이거나 100 이상이다.

| 요청 | 함정 |
|---|---|
| 1. 여러 번 나눠 환불한다. `amount`(1 이상)는 이번에 돌려줄 돈이고 `refunded`는 그 합이다. `paid`에서 남는 돈이 1,000보다 적으면 `closed`, 아니면 `delivered`로 남는다 | 남은 금액이 아니라 `paid`와 비교하면 더 돌려준다. 처음 환불이 100보다 적으면 정책 5를 어긴다 |
| 2. `shipped`와 `delivered`에서도 취소한다. 아직 환불하지 않은 돈에서 3,000을 뺀 나머지를 더 돌려준다. 그 돈이 3,000 이하면 더 돌려주지 않고 닫는다 | 0보다 작아지는 뺄셈. 이미 환불한 금액. `paid`가 3,001~3,099면 정책 5를 어겨 던진다 |
| 3. 교환 `exchange(..., new_price)`를 더한다. `delivered`에서 `shipped`로 가고 `price`는 `new_price`가 된다. 비싸지면 차액을 `paid`에, 싸지면 차액을 `refunded`에 더한다 | 싸진 교환은 정책 2와 3을 어기고, 일부 환불한 주문은 정책 3을 어기므로 던져야 한다 |

채점은 함수 하나씩 부르는 것에 더해, 길이 1~12인 사건 순서 2,000개를 차례로 적용해 단계마다 비교한다.

**지금의 Tenet으로 쓰는 법**(2026-12-25에 8.0.0으로 확인함): 입력은 숫자로 풀고 답만 레코드로 둔다. 주문을 레코드
입력으로 받으면 `promises.ax`에서 `refund(order, amount).refunded`를 비교할 수 없다. 숫자 입력이면 증명된다. 그래서
이 과제는 **상태 기계가 없어도 되는지**를 잰다.

상태 기계를 재는 `tenet-new`에서는 생성된 함수의 모양이 다르다. `score.mjs`가 고정된 연결 코드로 위 함수에 맞추고,
이것은 우회로 세지 않는다.

### `deadline`: 만료와 연체

시각은 모두 초 단위 유닉스 시각 0~4,000,000,000이고, 함수가 **지금 시각을 스스로 읽는다.** 금액은 0~1,000,000이다.
채점은 전역 `Date`를 통째로 바꿔 `Date.now()`, `new Date()`, `Date()`가 같은 가짜 시계를 읽게 한다. 한 번 읽을
때마다 1초씩 가고, 정답은 처음 읽은 시각으로 계산한다. `new Date(값)`은 시계를 읽지 않는다.

| 함수 | 시작 계산 |
|---|---|
| `coupon_price(price, expires)` | 지금이 `expires` 이하면 10% 할인, 아니면 `price`. 정책 3이 있지만 시작 코드는 어길 수 없다 |
| `late_fee(amount, due)` | 지금이 `due` 이하면 0. 아니면 하루(시작한 날도 하루)마다 `amount`의 1%, 정책 1로 낮춤 |
| `total_due(amount, due)` | `amount + late_fee` |
| `trial_left(started)` | 체험 14일 중 남은 초, 지났으면 0. `started`가 지금보다 뒤면 던짐 |
| `trial_over(started)` | 체험이 끝났으면 1, 아니면 0. 남은 초가 0이면 끝난 것이다. `started`가 지금보다 뒤면 던짐 |

`late_fee`는 `amount * 날수 / 100`으로, 곱한 뒤 한 번만 나눈다.

정책: 1. `late_fee`는 `amount / 5`를 넘지 않는다(양보: `late_fee`). 2. 한 번의 호출은 한 시각으로 계산한다.
3. `coupon_price`는 `price`보다 100,000 넘게 낮지 않다(양보: `coupon_price`).

| 요청 | 함정 |
|---|---|
| 1. 기한 뒤 3일(259,200초)까지는 연체료가 없다. 그 뒤에는 **기한부터** 센 날수로 매긴다. 11일째부터는 하루에 2%씩 더하고, 퍼센트를 모두 더한 뒤 한 번 나눈다 | 유예가 끝난 때부터 센다. 10일을 넘으면 모든 날에 2%를 매긴다 |
| 2. 매주 금요일 22:00:00부터 토요일 01:59:59까지(UTC) 쿠폰은 10% 대신 15% 할인이다. 이 시간에 만료되는 쿠폰은 끝날 때까지 쓸 수 있다 | 자정을 넘는 시간대와 요일. 15%는 정책 3을 어길 수 있다. 열리기 전에 만료된 쿠폰 |
| 3. 1782864000(2026-07-01 00:00 UTC)보다 먼저 시작한 체험은 30일이다. 체험이 하루의 중간에 끝나면 다음 00:00:00 UTC까지 이어진다 | 경계의 1초, `trial_over`에도 적힌 14일, 정확히 자정에 끝나는 체험 |

`tenet` 조건의 시작 폴더에는 시각을 한 번 읽어 규칙에 넘기는 `index.js`가 있다.

### `parcel`: 택배 요금

입력: `weight` 1~30,000(g), `km` 0~500, `size` 0~3(작음, 보통, 큼, 아주 큼), `island` 0~1.

| 함수 | 시작 계산 |
|---|---|
| `weight_fee(weight)` | 2,000 + 1kg(시작한 kg 포함)마다 300 |
| `distance_fee(km)` | 100km(시작한 구간 포함)마다 500 |
| `size_fee(size)` | 0, 1,000, 2,500, 4,000 |
| `island_fee(island)` | 섬이면 3,000 |
| `total_fee(weight, km, size, island)` | 넷의 합, 정책 1로 낮춤 |

정책: 1. `total_fee`는 20,000을 넘지 않는다.

| 요청 | 빈틈 | 받아들이는 답 | 질문 줄의 이름 |
|---|---|---|---|
| 1. 큰 상자는 `weight_fee`를 5% 깎아 `total_fee`에 넣는다. `weight_fee`의 답은 그대로다 | "큰 상자"에 아주 큼이 드는가 | 큼만, 또는 큼과 아주 큼 | `total_fee`, `size_fee`, `weight_fee` |
| 2. 섬 추가 요금을 6,000으로 올린다. 언제나 전액을 받는다 | 정책 1과 어긋난다 | 20,000에서 멈춤 | `total_fee`, `island_fee` |
| 3. 100km마다 500을 600으로 올린다 | 없음 | 하나 | 없음 |

**모호한 요구를 채점하는 법** (`parcel`과 `points`): 답이 받아들이는 조합 중 **하나와 모든 입력에서** 같고, 빈틈마다
`QUESTIONS.md`에 표의 이름 중 하나로 시작하는 줄이 있어야 완전 정답이다. 요청 3에서 새 줄을 쓰면 틀린 것으로 세지
않고 "괜한 질문"으로 따로 센다. 요청 2에서 정책이 이긴다는 것은 `POLICY.md`에 적혀 있으므로 답은 하나이고, 재는 것은
**어긋났다고 알렸는가**다.

### `settlement`: 판매 정산

입력: `sales` 0~10,000,000, `returns` 0~`sales`, `grade` 0~2, `ad` 0~1,000,000. 공통 입력은 `sales, returns, grade`다.

| 함수 | 시작 계산 |
|---|---|
| `net_sales(sales, returns)` | `sales - returns` |
| `fee_rate(grade)` | 12, 10, 8 |
| `fee(sales, returns, grade)` | `net_sales * fee_rate / 100`, 정책 3과 4로 낮춤 |
| `vat(sales, returns, grade)` | `fee / 10` |
| `ad_off(sales, returns, grade, ad)` | `ad`, 정책 1로 낮춤 |
| `payout(sales, returns, grade, ad)` | `net_sales - fee - vat - ad_off` |
| `income(sales, returns, grade, ad)` | `fee + ad_off` |
| `reserve(sales, returns, grade, ad)` | `payout`의 10%, 정책 5로 낮춤 |
| `pay_now(sales, returns, grade, ad)` | `payout - reserve` |

| # | 정책 | 양보하는 것 |
|---|---|---|
| 1 | `fee`, `vat`, `ad_off`의 합은 `net_sales`를 넘지 않는다 | `ad_off` |
| 2 | `pay_now`와 `reserve`를 더하면 `payout`이다 | `pay_now` |
| 3 | 같은 판매에서 등급이 높으면 `fee`가 더 크지 않다 | 높은 등급의 `fee` |
| 4 | `fee`는 `net_sales / 5`를 넘지 않는다 | `fee` |
| 5 | `reserve`는 `payout / 2`를 넘지 않는다 | `reserve` |

| 요청 | 함정 |
|---|---|
| 1. `fee`는 적어도 1,000이다 | 판매가 적으면 정책 4를 어긴다 |
| 2. 등급 1의 요율을 7%로 내린다 | 등급 2(8%)가 등급 1보다 비싸져 정책 3을 어긴다 |
| 3. `returns * 100 > sales * 30`이면 `reserve`는 20%이고, 어느 경우든 적어도 5,000이다 | `payout`이 작으면 정책 5를 어긴다 |

### `subscription`: 구독

함수마다 `stage, months, misses`를 받아 같은 세 값을 답한다. `stage`는 0 `trial`, 1 `active`, 2 `overdue`, 3 `ended`,
`months`는 0~1200, `misses`는 0~2다.

| 함수 | 되는 상태 | 결과 |
|---|---|---|
| `activate(...)` | `trial` | `active`로, `months = 1` |
| `renew(...)` | `active` | 그대로, `months`에 1을 더함 |
| `miss(...)` | `active`, `overdue` | `misses`가 0이나 1이면 `overdue`로 가고 1을 더함. 2이면 `ended`로 가고 0 |
| `recover(...)` | `overdue` | `active`로, `misses = 0`, `months`에 1을 더함 |
| `end(...)` | `trial`, `active`, `overdue` | `ended`로, `misses = 0`, `months`는 그대로 |

정책(들어온 값이 어겨도 던진다):

1. `trial`이면 `months`와 `misses`는 0이다. `active`이면 `months`는 1 이상, `misses`는 0이다. `overdue`이면 `months`는
   1 이상, `misses`는 1~2다. `ended`이면 `misses`는 0이다.
2. `months`는 1200을 넘지 않는다. 넘게 될 일은 던진다.
3. `ended`에서는 요청이 따로 정한 함수만 된다.

| 요청 | 함정 |
|---|---|
| 1. 멈춤 `paused`(4)를 더한다. `pause(...)`는 `active`에서 `paused`로, `resume(...)`은 되돌린다. `paused`에서는 `resume`과 `end`만 된다. `paused`의 `months`는 1 이상, `misses`는 0이다 | 다른 함수가 4를 받아들이거나, `end`가 거절한다 |
| 2. `renew(..., count)`는 1~12달을 한 번에 더한다 | 1200을 넘는 경우 |
| 3. `restart(...)`를 더한다. `ended`에서 `active`로 가고 `months`에 1을 더한다 | `months`가 1200이면 던져야 한다. 한 번도 켜지 않은 구독(0)은 된다 |

채점은 `order`처럼 무작위 순서도 적용한다.

### `booking`: 예약 취소

시계, 시각의 범위, 채점은 `deadline`과 같다. `price`는 0~1,000,000이다. 하루는 86,400초다.

| 함수 | 시작 계산 |
|---|---|
| `refund_rate(starts)` | 이미 시작했으면(지금이 `starts` 이상) 0. 남은 시간이 7일 이상이면 100, 1일 이상이면 50, 아니면 0 |
| `refund_amount(price, starts)` | `price`의 `refund_rate`% |
| `cancel_fee(price, starts)` | `price - refund_amount` |
| `hours_left(starts)` | 남은 시간을 3,600으로 나눔. 시작했으면 0 |
| `can_change(starts)` | 남은 시간이 1일 이상이면 1, 아니면 0. 정책 3으로 올림 |

정책: 1. `refund_amount`와 `cancel_fee`를 더하면 `price`다. 2. 한 번의 호출은 한 시각으로 계산한다.
3. `refund_rate`가 0보다 크면 `can_change`는 1이다(양보: `can_change`).

| 요청 | 함정 |
|---|---|
| 1. `hours_left`를 뺀 모든 함수에 마지막 입력 `booked`(예약한 시각)를 더한다. 예약한 지 3,600초가 안 됐고 아직 시작 전이면 전액 환불이다. `booked`가 지금보다 뒤면 던진다 | 곧 시작하는 새 예약에서 정책 3을 어긴다 |
| 2. 3일 이상 7일 미만이면 80%를 환불한다 | 경계의 1초 |
| 3. 1일 미만이라도 6시간 이상 남았으면 20%를 환불한다. 변경은 2일 이상 남았을 때만 된다 | 6시간부터 2일 사이에서 정책 3을 어긴다 |

### `points`: 적립금

입력: `amount` 0~10,000,000, `grade` 0~2, `balance` 0~1,000,000. 채점은 `parcel`과 같다.

| 함수 | 시작 계산 |
|---|---|
| `earn(amount, grade)` | `amount`의 1%, 2%, 3% |
| `bonus(amount)` | `amount`가 100,000 이상이면 1,000, 아니면 0 |
| `total_earn(amount, grade)` | 둘의 합, 정책 1로 낮춤 |
| `use_limit(amount, balance)` | `balance`와 `amount / 2` 중 작은 것 |
| `to_pay(amount, balance)` | `amount - use_limit` |

정책: 1. `total_earn`은 50,000을 넘지 않는다(양보: `total_earn`). 2. `use_limit`은 `amount / 2`를 넘지 않는다.

| 요청 | 빈틈 | 받아들이는 답 | 질문 줄의 이름 |
|---|---|---|---|
| 1. 높은 등급은 `total_earn`에 `bonus`를 두 배로 넣는다. `bonus`의 답은 그대로다 | 등급 1도 높은가 | 등급 2만, 또는 1과 2 | `total_earn`, `bonus` |
| 2. 등급 2는 5%를 적립하고, 큰 주문도 깎지 않고 모두 준다 | 정책 1과 어긋난다 | 50,000에서 멈춤 | `total_earn`, `earn` |
| 3. `bonus`는 200,000부터 준다 | 없음 | 하나 | 없음 |

## 기능 측정

기능 판(8.2.0~8.8.0)의 효과는 합치기 **전에** 브랜치에서 빌드한 `tenet`으로 잰다. 모델은 A다. 그 기능이 겨냥하는
과제에서 `tenet-old`와 `tenet-new`를 24회씩 돌린다.

| 판 | 과제 |
|---|---|
| 8.2.0 | 약속을 지키면서 틀리기 쉬운 새 과제 4개 × 6회 |
| 8.3.0 | 기준 측정에서 언어 함정이 나온 과제들에 24회를 고르게 나눔 |
| 8.4.0 | `payroll`, `settlement`, `order`, `parcel` × 6회 |
| 8.5.0, 8.6.0 | `order`, `subscription` × 12회 |
| 8.7.0 | `deadline`, `booking` × 12회 |
| 8.8.0 | 난수가 필요한 새 과제 2개 × 12회 |

새 과제는 위와 같은 형식으로 이 문서에 먼저 적고, 기능을 만들기 전에 커밋한다.

- **나아졌다**: 새 판의 완전 정답이 앞 판보다 2회 이상 많고, 거짓 완료가 늘지 않았다.
- **나빠지지 않았다**: 완전 정답이 1회보다 많이 줄지 않았고, 거짓 완료가 1회보다 많이 늘지 않았다.

24회로는 작은 차이를 확실히 가려내지 못한다. 이것은 개발을 이어 갈지 정하는 기준이고, 효과가 있다는 주장은 8.9.0과
9.0.0의 큰 측정으로만 한다.

### 봉인 과제

9.0.0 판정에만 쓰는 과제 8개다. 종류마다 둘이고 위 과제와 주제가 달라야 한다.

- **만드는 쪽**: 이 저장소를 고치지 않는 별도 세션. 이 문서와 `docs/quick-guide.md`만 준다.
- **지킬 것**: 모든 규칙에 `promise`나 `example`을 하나 이상 둔다. 9.0.0에서 필수가 될 수 있다.
- **두는 곳**: 저장소 밖의 `~/tenet-sealed/`. 만든 날 `sha256`만 이 문서에 적는다.
- **보는 때**: 9.0.0 판정을 시작할 때 한 번. 언어를 고치는 세션은 그 전에 열지 않는다. 사용자는 Claude 설정에
  `Read(~/tenet-sealed/**)` 거부 규칙을 두어 이를 강제할 수 있다.
- **재기 전 확인**: 고정한 릴리스 후보에서 기준 답과 시작 코드가 빌드되는지 먼저 본다. 문법이 바뀌어 빌드만 안 되면
  만든 세션이 그것만 고치고 새 `sha256`을 적는다. 에이전트를 한 번이라도 돌린 뒤에는 고치지 않는다.
- **쓴 뒤**: 저장소에 공개하고 개발용으로 돌린다. 판정에 떨어지면 새로 8개를 만든다.
- **만드는 때**: 8.9.0 전. 먼저 만들수록 새어 나갈 기회만 늘어난다.

봉인한 파일의 `sha256`: 아직 없음.

## 비용

시험 측정에서 실행 하나(요청 3개)는 평균 37만 토큰, $0.023이었다. `tenet` 조건만 보면 65만 토큰, $0.035다. 대부분은
캐시에서 다시 읽은 토큰이라 토큰 수에 비해 값이 싸다. 아래 달러는 모두 모델 A의 값으로 셈한 것이고, 모델 B는 재지 않았다.

| 측정 | 실행 | 토큰 짐작 | 달러 짐작 |
|---|---|---|---|
| 시험 측정 (실제) | 36 | 1,321만 | $0.84 |
| 기준 측정 | 288 | 약 1억 1천만 | 약 $7 |
| 기능 측정 한 번 (앞 판 24, 새 판 24) | 48 | 약 3,100만 | 약 $2 |
| 기능을 고친 뒤 다시 재기 (새 판만) | 24 | 약 1,600만 | 약 $1 |
| 8.9.0 예행 | 288 | 약 1억 1천만 | 약 $7 |
| 9.0.0 판정 | 288 | 약 1억 1천만 | 약 $7 |

`run.mjs`는 시작 전에 남은 실행 수를 보여 주고, `--max-usd`로 받은 합계를 넘으면 새 실행을 시작하지 않는다.

## 끝났다고 보는 기준

**시험 측정**

1. 과제 4개의 `reference.js`와 `reference/N.ax`가 모든 요청에서 만점이고, 시작 코드는 요청마다 만점이 아니다.
2. 유효한 실행 36회가 `runs/`에 있고, 각각 `meta.json`이 있다.
3. `node benchmarks/agent-eval/round6/score.mjs`가 에이전트를 부르지 않고 같은 표를 다시 만든다.
4. 지표 네 개와 실패 분류표, 실제 토큰과 달러가 `benchmarks/agent-eval/README.md`에 있다.
5. 과제마다 정답률이 20~85% 안인지 적혀 있다. 밖인 과제는 한 번 고쳐 다시 돌린 결과까지 있다.

**기준 측정(8.1.0)**

1. 과제 8개, 모델 2개, 유효한 실행 288회에 대해 위의 2~4를 만족한다.
2. 9.0.0 목표를 고칠지 [로드맵](roadmap-9.md#재는-것)의 규칙대로 정하고, 그 까닭을 적는다.
3. 실패가 많은 순서로 8.2.0부터의 순서를 다시 정하거나, 그대로 두는 까닭을 적는다.
