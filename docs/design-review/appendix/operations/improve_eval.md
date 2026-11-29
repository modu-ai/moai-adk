# `improve-eval`

operation `improve.eval` · 코드 `src/ops/improve_eval.rs` · SPEC-20261121-self-improvement-loop (조각 S3, REQ-37~REQ-51, AC-19~AC-28)

`improve-eval <project> [--results <파일> --eval-digest <digest>] [--trigger <파일>]` 는 프로젝트의 평가 케이스를 digest 와 함께 보여 주고, 사람이나 세션이 미리 기록해 온 변경 전·후 실행 결과를 결정적 검사기로 판정하는 읽기 전용 명령이다. 아무것도 쓰지 않고(`writes:false`), 프로세스를 띄우지 않고, 모델을 부르지 않고, 네트워크를 쓰지 않는다. 판정이 무엇이든 종료 코드는 0 이고, 입력이 잘못된 경우만 `invalid_input`(`improve-eval refused: …`)이다.

**평가 폴더.** 프로젝트 상태 폴더의 `improve/evals/` 바로 아래 일반 파일 `*.json` 만 케이스다(다른 확장자와 하위 폴더 안은 보지 않는다). 최대 20개, 파일당 64 KiB. 폴더가 없으면 케이스 0개다. 21개 이상이면 거절한다. 폴더나 그 위(프로젝트 폴더 아래) 경로, 케이스 파일이 심볼릭 링크면 따라가지 않는다.

**케이스 파일 v1.**

```json
{"v":1,"id":"keep","kind":"regression","title":"…","input":"…","checks":[{"kind":"exit_code","equals":0}]}
```

- `id` 는 `[a-z0-9_-]` 40자 이하, `kind` 는 `regression` 또는 `trigger`, `title` 120자, `input` 4,096자, `checks` 1~8개. 모르는 필드는 거절한다.
- 검사 종류: `{"kind":"exit_code","equals":<정수>}`, `{"kind":"file","path":"<상대 경로>","state":"exists|absent"}`, `{"kind":"file","path":"<상대 경로>","sha256":"<hex>"}`, `{"kind":"output_line","equals":"…"}`, `{"kind":"output_line","contains":"…"}`. 상대 경로는 보통 경로 조각만 쓴다(`..`·`.`·절대 경로 없음).

**`eval_digest`.** 도메인 `improve-eval@1` 아래 (파일 이름 바이트, 파일 sha-256) 을 이름 순으로 해시한 `sha256:<hex>` 다. 같은 바이트면 어느 폴더에서나 같다.

**결과 파일 v1.** 일반 파일(링크 없음), 4 MiB 이하.

```json
{"v":1,"plan_digest":"sha256:<64 hex>","advice":"…","cases":[{"id":"keep","before":[{"exit_code":0,"files":{"out.txt":{"exists":true,"sha256":"<hex>"}},"output":["done"]}],"after":[]}]}
```

실행 하나의 `exit_code`·`files`·`output`(200줄 이하)은 각각 생략할 수 있고, 생략은 "기록하지 않음"이다(빈 `output` 은 기록한 것이다). 단계마다 최대 3번이다. 모르는 필드, 단계의 4번째 실행, 같은 id 두 번, 목록에도 트리거에도 없는 id 는 거절한다. 거절 메시지는 결과 파일의 값을 되풀이하지 않는다.

**검사기.** 기록한 값만 본다(경로를 열거나 명령을 돌리지 않는다). 검사 하나는 `pass`·`fail`·`undecided` 다. 필요한 값이 기록에 없으면 `undecided` 다(파일 sha-256 검사는 `exists:false` 면 `fail`, 있는데 sha-256 이 없으면 `undecided`). 실행은 검사 하나라도 실패하면 실패, 아니면 하나라도 미정이면 미정이다. 단계는 정확히 3번 실행했을 때 2번 이상 통과면 `pass`, 2번 이상 실패면 `fail`, 그 밖은 `undecided` 다.

**판정.**

| 판정 | 때 |
|------|----|
| `blocked` | 평가 폴더나 케이스가 링크·일반 파일 아님·64 KiB 초과·JSON 아님·모르는 검사 종류거나, `eval_digest` 가 다름. 결과 파일은 읽지 않는다 |
| `reject` | `regression` 케이스가 전에는 통과하고 후에는 실패했거나(`regression: <id>`), 트리거가 후에 통과로 확인되지 않음(`trigger_not_passed: <id>`). 다른 것이 미정이어도 거절하고 해당하는 이유를 모두 적는다 |
| `needs_human` | 위가 없고, 판정한 케이스가 하나도 없거나(`no_case: …`), 어느 단계가 미정이거나(`undecided: <id> <before\|after>`), 어느 실행에 값이 빠졌거나(`missing_observation: …`), `regression` 케이스가 전에도 후에도 실패함(`still_failing: <id>`) |
| `accept` | 케이스가 하나 이상이고, 모든 케이스의 두 단계가 값 빠짐 없이 결정되었고, 후에 실패한 케이스가 없음 |

`--trigger` 파일은 평가 폴더 밖의 케이스 파일 하나이고, 종류 필드와 무관하게 트리거로 본다. `eval_digest` 에 들어가지 않으며 sha-256 을 함께 보여 준다. 폴더 안의 `kind:"trigger"` 케이스도 트리거 규칙으로 판정한다. 트리거는 후 단계만 통과를 요구하므로 `undecided` 나 결과 누락도 `reject` 다. 전에도 실패한 `regression` 케이스는 회귀가 아니어서 `reject` 는 아니지만, 후에도 실패하면 `accept` 도 아니다.

**`blocked` 사유 코드.** `link`·`not_a_folder`·`not_a_file`·`case_too_large`·`invalid_case`(id 중복 포함)·`unknown_check`·`eval_digest_differs`. 파일을 고치거나 더하거나 지운 경우는 모두 `eval_digest_differs` 하나다. 결과 없이 목록만 볼 때 폴더가 이런 상태면 판정이 없으므로 `invalid_input` 으로 거절한다.

**거절.** 케이스 21개 이상, 트리거가 폴더 케이스와 같은 id, 트리거가 링크·일반 파일 아님·64 KiB 초과·케이스 모양 아님, 결과 파일 모양 위반, `--results` 와 `--eval-digest` 중 하나만 준 경우(인자 오류, 종료 코드 2). `--trigger` 는 폴더 판정보다 먼저 읽으므로 잘못된 트리거는 `blocked` 보다 먼저 거절된다.

**`advice`.** 결과 파일의 `advice` 는 어떤 규칙도 읽지 않는 곁 기록이다. 비밀 모양을 가린 뒤 200자로 잘라 보여 준다. 판정에 영향이 없다.

**출력.** 목록: `action:"list"`, `cases[{id,kind,checks,sha256}]`, `eval_digest`, `trigger`, `writes:false`. 판정: `action:"judge"`, `verdict`, `reasons`, `cases[{id,kind,trigger,before,after}]`, `plan_digest`(결과 파일이 담아 온 값), `eval_digest`, `trigger`, `advice`, `writes:false`. `blocked` 판정은 결과를 읽지 않았으므로 `verdict`·`reasons` 만 담고 케이스 결과와 `plan_digest` 가 없다.

**주의.** `plan_digest` 는 어떤 제안(`improve-plan`)의 결과를 쟀는지 적어 두는 값이고, 이 조각은 형식만 확인한다. 적용 조각(S4)이 대조한다.
