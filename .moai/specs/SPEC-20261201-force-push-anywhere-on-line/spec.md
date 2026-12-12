---
id: SPEC-20261201-force-push-anywhere-on-line
title: "한 줄 어디에 있든 force push 는 force push 로 확인하고 권한 우회에서는 거절해요"
status: approved
revision: 2
created: 2026-12-01
approval: {by: leader, at: 2026-12-01, basis: "user pick relayed by the leader in card note 11873 (2026-12-01T04:14:20Z): 'approve at this digest' for revision 2 as committed in 68cc46ebb9, after the pick to keep the refusal in note 11869; revision 1 was approved in note 11829; quoted into this file by the lane that holds the card", digest: "sha256:23cfb112742e41521fde5abadd32dbc21fa4dc65c6aaef036a74bd8b15fb93b9"}
---

# 한 줄 어디에 있든 force push 는 force push 로 확인하고 권한 우회에서는 거절해요

## Intent

권한 우회(`bypassPermissions`) 세션의 force push 는 `tool-preflight` 가 거절하기로 정했어요(SPEC-20261125-tool-preflight-bypass-guards REQ-2). 그런데 같은 줄에서 `git reset --hard` 나 강제 `git clean` 이 앞서면 거절 대신 앞 명령의 질문이 돌아가요. 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

NeXT `894c213c14` 에서 읽은 코드: `src/hook_guards.rs` 의 `bash_confirm_at` 은 줄의 명령을 차례로 보다가 확인 대상 하나를 만나면 그 문장을 바로 돌려줘요. `src/hook_engine.rs` 의 `tool_preflight` 는 권한 우회에서 돌려받은 문장이 `CONFIRM_FORCE_PUSH` 일 때만 거절해요. 그래서 `git reset --hard && git push -f origin feature` 는 `reset --hard` 문장의 질문이 돼요. 보호 브랜치의 force push 는 앞 단계의 거절이 따로 막아요.

같은 base 에서 실행한 재현(`## Result`)이 이 동작을 보여 줘요.

2026-12-01 에 읽은 공식 문서(https://code.claude.com/docs/en/hooks, https://code.claude.com/docs/en/permission-modes)는 훅의 `deny` 가 도구 호출을 막는다고 적어요. 훅이 `ask` 를 답했을 때 권한 우회 모드에서 물음이 뜨는지 그냥 지나가는지는 읽은 범위에 적혀 있지 않아요(unverified, 페이지 일부는 요약으로 읽었어요). 앞선 SPEC 은 물음 없이 지나간다고 적었고, 이 SPEC 은 그것을 다시 재지 않았어요.

## Docs

- 한 줄에 확인 대상인 force push 가 있으면, 앞이나 뒤에 다른 확인 대상이 있어도 force push 로 판단해요.
- 권한 우회 세션에서는 그런 줄을 거절해요. 다른 모드에서는 force push 문장으로 물어요.
- force push 가 없는 줄의 답은 바뀌지 않아요. `reset --hard` 나 강제 `clean` 만 있는 줄은 지금처럼 질문이에요.
- 예: 권한 우회 세션의 `git clean -fd && git push origin +feature` 는 force push 문장으로 거절돼요.
- 속하는 개념: tool-preflight 의 확인 단계.

## Non-goals

- `reset --hard`, 강제 `git clean` 만 있는 줄을 권한 우회에서 거절하는 일(SPEC-20261125-tool-preflight-bypass-guards 의 알려진 틈이고 그대로 둬요).
- force push 를 읽는 방식(어떤 인자가 강제인지, 로컬 원격 예외, create-only lease)의 변경.
- 확인 문장의 글자 변경(SPEC-20261201-force-push-confirm-text 가 다뤄요).
- 직접 PR 머지 확인(`merge_confirm`)의 순서(Q2).

## Requirements

- REQ-1: When one command line holds a forced push that the confirmation asks about, the confirmation shall answer a force-push sentence whatever else on the line also needs a confirmation · failure: none — a line the check cannot read as a forced push keeps today's answer.
- REQ-2 (REQ-1): When a session that skips permission prompts sends such a line, the tool-preflight hook shall refuse it with that sentence · failure: none — the sentence names no command byte.
- REQ-3 (REQ-1): IF a command line holds no forced push that the confirmation asks about, THEN the confirmation shall answer exactly as before this SPEC · failure: none — nothing new is judged.
- REQ-4: The tool-preflight hook shall refuse or ask about every command line that it refused or asked about before this SPEC · failure: none — an answer only moves from ask to refuse in a session that skips permission prompts.

## Acceptance

- AC-1 (REQ-1, REQ-2): 권한 우회에서 force push 가 뒤에 있는 줄(`&&`, `;`, `||`, 줄바꿈, 확인 대상 둘 뒤)이 모두 force push 문장의 거절이에요. 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test hook_preflight_bypass_cli -E 'test(a_force_push_after_another_confirmation_is_denied_in_bypass_mode)'`
- AC-2 (REQ-1, REQ-4): 다른 모드(다섯 값과 값 없음)에서 같은 줄들, force push 가 앞선 줄, 같은 줄에서 만든 alias 뒤의 force push 가 force push 문장의 질문이에요. 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test hook_preflight_bypass_cli -E 'test(every_other_mode_asks_about_a_force_push_anywhere_on_the_line)'`
- AC-3 (REQ-3): force push 가 없는 줄(강제가 아닌 push 가 뒤에 있는 줄 포함)은 권한 우회에서 앞 확인 대상의 질문 그대로예요(고치기 전에도 통과) · verify: `cargo nextest run --locked --offline --test hook_preflight_bypass_cli -E 'test(a_line_without_a_force_push_keeps_its_first_confirmation_in_bypass_mode)'`
- AC-4 (REQ-4): 권한 우회에서 지금 거절되는 줄은 그대로 거절이에요: force push 가 앞선 줄은 force push 문장, 같은 줄에서 만든 alias 줄은 경계 판정의 `moai-boundary/unreadable`(고치기 전에도 통과) · verify: `cargo nextest run --locked --offline --test hook_preflight_bypass_cli -E 'test(a_line_refused_in_bypass_mode_before_stays_refused)'`
- AC-5 (REQ-3, REQ-4): 앞선 SPEC 의 테스트와 훅 CLI 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --test hook_preflight_bypass_cli --test hooks_cli`
- AC-6 (REQ-3, REQ-4): 확인 단계의 단위 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --lib -E 'test(push_confirm_) | test(the_confirmation_class_is_read_like_git_reads_it)'`

## Scope

- write: `.moai/specs/SPEC-20261201-force-push-anywhere-on-line/`
- write: `src/hook_guards.rs`
- write: `tests/hook_preflight_bypass_cli.rs`
- forbidden: `src/hook_bash_boundary.rs`, 어떤 settings 파일, 실제 원격으로의 push

## Plan

1. 재현 테스트를 먼저 넣고 AC-1, AC-2 의 실패와 AC-3, AC-4 의 통과를 기록해요(승인 전에 하는 것은 여기까지예요).
2. 승인 뒤, SPEC-20261201-force-push-confirm-text 가 랜딩된 tip 을 이 브랜치에 머지해요(`src/hook_guards.rs` 가 겹쳐요).
3. `bash_confirm_at` 이 줄 전체를 본 뒤 force push 문장을 앞세워 돌려줘요. 그 SPEC 이 더하는 force push 문장(삭제)도 같은 우선순위예요. 여럿이면 줄에서 먼저 나온 force push 문장을 써요.
4. 가드 뮤턴트를 확인하고 `moai check affected --card` 를 돌려요.

## Risks

- 한 줄에 다른 명령이 함께 있으면 원격 이름을 실행 폴더에서 읽지 않아요. 그래서 `git reset --hard && git push -f <로컬 원격 이름> feature` 처럼 지금은 질문(권한 우회에서 통과 여부 unverified)인 줄이 권한 우회에서 거절돼요. `cd x && git push -f <이름>` 이 지금 거절되는 것과 같은 성질이에요.
- 명령이 여럿인 줄에서는 원격 설정을 읽지 못해서 create-only lease push(`--force-with-lease=<ref>:`)도 force push 확인 대상이에요. 그래서 `git reset --hard && git push --force-with-lease=<ref>: origin <ref>` 는 권한 우회에서 거절돼요. 이 push 만 단독으로 쓰면 지금처럼 통과해요. 같은 push 가 앞에 있는 여러 명령 줄은 이 변경과 상관없이 거절돼요.
- 확인 모드에서 `reset --hard` 와 force push 가 함께 있으면 질문 문장에는 force push 만 나와요. 승인하면 두 명령이 함께 실행돼요(Q1).
- 확인 검사의 파서가 읽지 못하는 형태(스크립트 파일, 계산된 명령 낱말 등)는 이 SPEC 이 다루지 않아요.
- 실제 `claude` 세션에서는 확인하지 않아요. 증거는 실제 바이너리의 `hook-dispatch` 를 임시 월드에서 부르는 테스트예요. 판단 대상 명령은 실행하지 않아요.

## Interview

- Q1: 확인을 묻는 모드에서 한 줄에 `reset --hard`/`clean` 과 force push 가 함께 있으면 어느 문장으로 물을까요? 선택지: (기본안 가) 모든 모드에서 force push 문장 — 원격 이력을 덮는 쪽이 더 크고 고칠 곳이 확인 함수 하나예요 / (나) 확인 모드는 지금 답(앞선 문장) 그대로 두고 권한 우회 거절만 추가해요 — `src/hook_engine.rs` 도 바꿔야 하고, "reset 확인" 만 보고 승인하면 force push 도 실행돼요. -> A: (가) 강제 push 문장 (사용자, 2026-12-01, 카드 노트 11829).
- Q2: 같은 갈래의 이웃 빈틈을 이 SPEC 에 넣을까요? 확인 대상이 있는 줄에서는 `merge_confirm`(직접 PR 머지 확인)을 보지 않아요. `observe` 모드에서는 `would_block` 기록이 남지 않고, `enforce` 모드에서는 앞 확인 문장만 묻고 머지는 말하지 않아요. `merge_confirm` 은 거절하지 않으니 권한 우회의 답은 질문 그대로예요(코드에서 읽었고 실행하지 않았어요). 선택지: (기본안 가) 넣지 않고 새 카드나 `docs/later.md` 로 남겨요 / (나) 이 SPEC 에 넣어요(요구와 승인 digest 가 바뀌어요). -> A: (가) 넣지 않고 따로 (사용자, 2026-12-01, 카드 노트 11829). 리더가 새 카드로 열었어요.
- Q3: (구현 중에 찾음) 승인한 AC-3 괄호는 `reset --hard && git push --force-with-lease=<ref>: …` 를 질문 그대로라고 적었는데, REQ-1 대로면 권한 우회에서 거절이에요. 어느 쪽으로 맞출까요? -> A: (가) 거절 유지, 기준표만 고침 (사용자, 2026-12-01, 카드 노트 11869). AC-3 괄호와 Risks 를 고쳤어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 한 줄의 확인 대상 가운데 force push 를 가장 앞세워요 | 카드: "a force push anywhere on a line gets its own verdict" | 먼저 나온 대상 순서로 되돌려요 |
| D-2 | 우선순위는 확인 함수에 두고 `tool_preflight` 의 우회 거절 조건은 그대로 써요. 머지한 tip 에서 거절 조건의 모양이 바뀌었으면 그 조건이 모든 force push 문장을 거절하는지 확인해요 | 거절 조건이 한 곳이고, 문구를 바꾸는 SPEC 과 같은 줄을 고치지 않아요 | Q1 (나)를 고르면 갈래를 바꿔요 |
| D-3 | `reset --hard`/`clean` 만 있는 줄은 질문으로 둬요 | 레인 워크트리의 정상 작업이라 거절하면 흐름이 막혀요(SPEC-20261125-tool-preflight-bypass-guards Risks) | 거절 대상에 더하는 별도 SPEC |

## Result

구현했어요. `bash_confirm_at`(`src/hook_guards.rs`)이 줄의 명령을 차례로 보다가 우회 거절 문장이 있는 확인(force push)을 만나면 바로 그 문장을 답하고, 없으면 처음 만난 확인 문장을 답해요. `src/hook_engine.rs` 는 바꾸지 않았어요.

### 2026-12-01(UTC) 구현 뒤, head `033d044b0f`, NeXT `6aef34d8a5` 위, macOS

- AC-1: met — verify 명령 exit 0, 1 passed
- AC-2: met — verify 명령 exit 0, 1 passed
- AC-3: met — verify 명령 exit 0, 1 passed
- AC-4: met — verify 명령 exit 0, 1 passed
- AC-5: met — verify 명령 exit 0, 74 passed
- AC-6: met — verify 명령 exit 0, 7 passed
- `cargo clippy --locked --offline --all-targets -- -D warnings`: exit 0.
- 가드 뮤턴트(수정 커밋 뒤 한 줄씩 지우고 `hook_preflight_bypass_cli` 를 돌린 뒤 되돌림):
  - force push 문장의 조기 반환 제거 → exit 100, AC-1·AC-2 테스트 실패
  - 처음 확인 문장을 담는 줄 제거 → exit 100, AC-3 테스트 실패
  - `bypass_refusal` 의 `CONFIRM_FORCE_PUSH` 갈래 제거 → exit 100, AC-4·AC-1·AC-2 테스트와 앞선 SPEC 의 force push 테스트 실패
- RED: `a186d1df49` 에서 `moai tdd red` 로 기록(10개 중 2 failed). `moai tdd green` 은 AC-3 의 lease 줄 때문에 거부됐고, 결정(Q3) 뒤 `moai tdd reopen` 으로 잠금을 풀고 그 줄을 옮겼어요. 수정이 이미 있어서 새 RED 는 기록하지 않았고, 옮긴 줄이 든 AC-1 테스트의 실패는 위 첫 뮤턴트가 보여 줘요.
- 확인하지 않은 것: 실제 `claude` 세션, Linux, Windows 실행.

### 승인 전 재현

2026-12-01(UTC), base `894c213c14`(소스는 바꾸지 않음), macOS. `cargo nextest run --locked --offline --no-fail-fast --test hook_preflight_bypass_cli`(heavy-slot 안): exit 100, 10 tests run: 8 passed, 2 failed. 실패한 둘은 AC-1, AC-2 의 테스트이고 이유는 아래예요. 앞선 SPEC 의 테스트 6개와 AC-3, AC-4 의 테스트는 통과했어요.

- 권한 우회: force push 가 뒤에 있는 6줄이 모두 거절이 아니라 `reset --hard` 또는 강제 `clean` 문장의 질문(`ask`)이었어요.
- 다른 모드 6가지: 7줄씩 42건이 모두 앞 명령의 문장으로 물었어요.

테스트는 임시 월드(임시 HOME, `target/` 아래 임시 저장소)에서 실제 바이너리의 `hook-dispatch` 를 불러요. 판단 대상 명령은 실행하지 않았고 원격에 push 하지 않았어요.
