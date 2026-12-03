# `improve-apply`

operation `improve.apply` · 코드 `src/ops/improve_apply.rs` · SPEC-20261121-self-improvement-loop (조각 S4, REQ-19~REQ-23, AC-29~AC-34)

`improve-apply <project> --plan-digest <digest> --permission-reference <참조> --picked apply [--confirm-home <확인>] < 저장계획.json` 은 저장된 `improve-plan` 답을 미리보기 뒤 사용자가 고른 대로 대상 파일에 적용하는 쓰기 명령이다. 표준 입력으로 저장 계획의 JSON 배열을 받고, 한 번의 적용이 REQ-22 의 한 round 이다. 모든 거절은 아무것도 쓰지 않는다.

**입력.** 세 가지가 모두 있어야 하고, 이 게이트는 파일을 읽기 전에 본다. 하나라도 빠지면 그 시점에 거절한다.

- `--plan-digest` 는 표준 입력 첫 계획의 `plan_digest` 와 비교한다. 다른 값은 낡거나 고쳐진 계획이다.
- `--permission-reference` 는 이 쓰기를 허락하는 참조(카드·결정 id)이고, 결정 기록 줄에 그대로 실린다.
- `--picked` 는 미리보기를 보고 나서 고른 값이고 문자 그대로 `apply` 여야 한다. 그 밖의 값과 생략은 거절이다.
- 표준 입력은 저장 계획 객체 1~3개의 JSON 배열이다(읽기 한도 16 MiB). 객체는 `improve-plan` 이 인쇄한 답 그대로다: `generation:"merge"`, `grade`(`A` 또는 `B`), `target`, `old_sha256`·`new_sha256`(64 hex), `new_lines`, `items` 1~3개(`op` 은 `add|replace|retire`, `add`·`replace` 는 줄을 담고 `retire` 는 `id` 만 담는다), `plan_digest`.

**검사 순서.** 게이트는 순서대로 보고 하나가 걸려도 다음을 계속 본다. 거절은 오류 종류 `invalid_input`, 메시지 `improve-apply refused: reasons=<사유,사유> · <사유>: <설명> …` 로 모든 실패 게이트의 사유를 알파벳 순으로 담는다. 설명은 항목 글을 되풀이하지 않는다.

1. 다이제스트: `--plan-digest` 가 첫 계획의 `plan_digest` 와 다르면 `stale_plan` 이다.
2. 드리프트: 대상의 실제 바이트 sha-256 이 계획의 `old_sha256` 과 다르면 등급 A 는 `stale_plan`, 등급 B 는 `conflict` 다. 대상은 유한한 상대 경로여야 하고, 없거나 UTF-8 이 아니면 같은 자리에서 걸린다.
3. 비밀: 항목의 줄이나 `id` 가 `redact_secret_shapes` 로 바뀌는 비밀 모양이면 `secret` 이고, 그 글은 결과와 오류에 싣지 않는다.
4. REQ-22 한도: 프로젝트 상태 폴더의 `improve/apply-log.jsonl`(읽기 한도 1 MiB, 링크는 따라가지 않음)을 읽어 아래 표로 판정한다. 각 한도는 N 에서 통과하고 N+1 에서 거절이다.

| 사유 | 걸리는 때 |
|------|-----------|
| `rounds` | 같은 UTC 날에 이미 round 를 적용했다(하루 한 round). 이 계획의 재생(replay, `plan_digest` 가 이미 로그에 있음)은 면제다 |
| `proposals` | round 의 계획이 0개나 4개 이상이다(1~3개) |
| `items` | 계획의 항목이 0개나 4개 이상이거나, 줄이 `- [<id>] <rule> | why: <reason> | source: <sources> | status: trial | helped: 0 | hurt: 0` 모양이 아니다 |
| `added_lines` | 계획이 20줄을 넘게 더한다(대상의 실제 줄 수와 `new_lines` 로 셈) |
| `days` | 같은 대상을 7일 안에 두 번 바꾼다. 되돌리기 줄은 변경이 아니고, 재생은 면제다 |
| `replays` | 같은 계획의 재생이 하루에 25번째에 이른다(24개까지 통과) |
| `target` | 대상이 유한한 상대 경로가 아니거나 읽을 수 없거나 UTF-8 이 아니다 |
| `stale_plan` | 다이제스트가 다르거나, 등급 A 대상이 계획이 읽은 바이트가 아니거나, 병합 결과의 sha-256 이 `new_sha256` 과 다르다 |
| `conflict` | 등급 B 대상이 계획이 읽은 바이트가 아니다. 블록 밖 바이트가 병합에서 달라지거나 마커가 병합을 허락하지 않으면 같은 사유다 |
| `secret` | 항목이 비밀 모양을 담는다 |
| `plan` | 표준 입력의 객체가 저장 계획 모양이 아니다 |
| `digest` | `--plan-digest` 가 없거나 빈 값이다 |
| `permission` | `--permission-reference` 가 없거나 빈 값·거절 규칙에 걸리는 값이다 |
| `picked` | `--picked` 가 없거나 `apply` 가 아니다 |

**적용과 부분 적용.** 모든 게이트가 지나면 계획마다 대상의 현재 바이트 위에 항목을 `improve-plan` 과 같은 결정적 병합으로 얹는다. 등급 B 는 블록 밖 바이트가 한 개도 달라지면 안 된다. 대상마다 적용 전 바이트를 영수증 옆에(`receipts/<id>.before/<상대 경로>`) 저장하고 교체 게시한다. 가운데 계획이 실패하면 지금까지의 적용은 그대로 남고 영수증 상태가 `partial` 이며, 거절 메시지가 어디까지 적용됐는지 적는다.

**결과.** `receipt`(영수증 id), `targets`, `items`, `ledger`(`improve/ledger.jsonl`), `writes:true`. 결정 기록 줄은 적용 한 번에 한 개이고 `what`·`options`·`default`·`reversible`·`category`·`deadline`·`decider` 필드에 `picked`·`permission_reference`·`receipt`·`plan_digest`·`at` 을 더해 갖춘다. 계획마다 REQ-22 줄 한 개(`kind:"apply"`, `plan_digest`·`targets`·`items`·`added_lines`)를 `improve/apply-log.jsonl` 에 더한다.

**주의.** 등급 B 인 `CLAUDE.local.md` 는 `moai-lessons` 관리 블록 안의 줄만 바뀌고 블록 밖 바이트는 그대로다. 대상이 진짜 HOME 파일이면 HOME 게이트(`confirm_home_writes`)가 첫 쓰기 전에 모든 대상을 읽고, 첫 실행이 막힐 때 이름 준 확인 값을 `--confirm-home` 으로 넘긴다. 상태 폴더·파일의 링크와 이름 붙은 파이프는 따라가지 않고 거절한다. 위험한 경로는 진짜 바이너리로 임시 프로젝트에서 돌리는 Rust 시험(`tests/improve_apply_cli.rs`)이 지킨다.
