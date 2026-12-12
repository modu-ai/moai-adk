---
id: SPEC-20261201-merge-confirm-same-line
title: "다른 확인이 있는 줄에서도 직접 PR 머지 확인을 판단해요"
status: completed
revision: 1
created: 2026-12-01
approval:
  by: user
  at: 2026-12-01
  basis: "원장 노트 11909(리더 기록, 2026-12-01 05:50:20 UTC): 사용자가 리더 세션의 질문 도구에서 개정 1(head 855bfb6be9, digest sha256:3e47ff25…fce52)을 승인할지 묻는 질문에 '이 digest로 승인 (추천)'을 골랐어요. 같은 노트의 Q1 답은 '(가) 두 문장 함께 (추천)', Q2 답은 '(가) 기록 + 두 문장 (추천)'이에요. 질문은 reset --hard·강제 clean·force push 확인과 PR 직접 머지가 한 줄에 있으면 머지 확인도 판단하는 것, 기록 모드는 질문 그대로에 기록 한 줄이 느는 것, enforce 는 앞 문장 뒤에 머지 문장을 붙여 한 번 묻는 것, 지금 거절·질문되는 줄은 그대로인 것, 고치는 소스는 src/hook_engine.rs 뿐인 것을 함께 말했어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:3e47ff258351c93524efcc3c29f48896cbe7c7a1925a562b25cdeadfd20fce52"
---

# 다른 확인이 있는 줄에서도 직접 PR 머지 확인을 판단해요

## Intent

`tool-preflight` 는 Bash 줄에 확인 대상(`git reset --hard`, 강제 `git clean`, force push)이 있으면 그 문장을 바로 돌려줘서(`src/hook_engine.rs:595-606`) 직접 PR 머지 확인(`merge_confirm`, 607줄)까지 가지 않아요. 그래서 `git reset --hard && gh pr merge 5` 는 observe 모드에서 `would_block` 기록이 남지 않고, enforce 모드에서 앞 명령 문장만 물어요. 줄 번호는 NeXT `39beac6436` 의 코드를 읽은 것이고, 실행 결과는 `## Result` 에 적어요. 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

## Docs

- 다른 확인을 묻는 줄에 직접 PR 머지가 함께 있으면 `merge_confirm` 모드대로 판단해요.
- observe: 질문은 지금 그대로이고 `would_block` 한 줄이 남아요.
- enforce: 한 번 묻고, 앞 확인 문장 뒤에 머지 문장이 붙어요.
- 거절되는 줄과 `off`, MoAI 프로젝트가 아닌 곳은 지금과 같아요.
- 예: enforce 에서 `git reset --hard && gh pr merge 5` 는 두 경고가 담긴 질문 하나예요.
- 속하는 개념: tool-preflight 의 확인 단계.

## Non-goals

- 무엇을 reset, clean, force push, 직접 머지로 읽는지의 변경(`src/hook_guards.rs` 는 바꾸지 않아요).
- `merge_confirm` 이 거절하게 만드는 일. 권한 우회에서도 질문이고, 호스트가 그 질문을 어떻게 처리하는지는 unverified 예요.
- `curl`, 스크립트 파일, MCP 도구, `cd` 로 옮긴 다른 폴더의 머지(SPEC-20261119-enforce-merge-confirm 의 Non-goals).
- `reset --hard` 와 강제 `clean` 이 함께 있을 때 두 문장을 모두 넣는 일. 지금처럼 먼저 나온 하나예요.
- 새 로그 종류나 필드, `docs/rust-product-path.md` 변경.

## Requirements

- REQ-1: When a command line that the tool-preflight hook asks about for `git reset --hard` or a forced `git clean` also runs a direct pull request merge that `merge_confirm` in observe mode records, the hook shall ask with the same sentence as before and append one `merge_confirm` would_block line · failure: none — the line carries no command, path or content.
- REQ-2 (REQ-1): IF the would_block line cannot be appended, THEN the hook shall ask the same question · failure: none — the log never changes the answer.
- REQ-3: When such a line arrives while `merge_confirm` is in enforce mode, the hook shall ask once with the earlier sentence followed by the merge sentence · failure: none — both sentences are fixed.
- REQ-4 (REQ-3): IF the rule is off, the work tree is no MoAI project or the line runs no direct merge, THEN the hook shall answer exactly as before this SPEC and write no `merge_confirm` line · failure: none — nothing new is judged.
- REQ-5: When a command line that the hook asks about for a forced push also runs such a merge, the hook shall record it in observe mode as REQ-1 says and in enforce mode ask with the force-push sentence followed by the merge sentence · failure: none — the answer still starts with the force-push sentence.
- REQ-6 (REQ-1, REQ-3, REQ-5): IF the line is refused, by a guard or because the session skips permission prompts and the line holds a forced push, THEN the hook shall answer that refusal unchanged and write no `merge_confirm` line · failure: none — the call stays refused.
- REQ-7: The tool-preflight hook shall refuse or ask about every command line that it refused or asked about before this SPEC · failure: none — only a question's sentence grows and a log line is added.

## Acceptance

- AC-1 (REQ-1): observe(설정 없음, `observe`)에서 reset/clean 과 직접 머지가 함께 있는 줄이 모든 권한 모드에서 앞 문장 그대로 질문이고 `merge_confirm` `would_block` 이 호출마다 한 줄 늘어요. 기록에 명령, PR 번호, 경로가 없어요. 고치기 전에 실패해요 · verify: `cargo test --locked --offline --test hooks_cli mixed_line_merge_is_recorded_in_observe_after_reset_or_clean -- --exact`
- AC-2 (REQ-3): enforce 에서 같은 줄의 질문에 `moai gate-merge` 가 있어요. 고치기 전에 실패해요 · verify: `cargo test --locked --offline --test hooks_cli mixed_line_merge_is_asked_in_enforce_after_reset_or_clean -- --exact`
- AC-3 (REQ-3, REQ-7): 그 질문은 reset/clean 문장으로 시작해요(고치기 전에도 통과) · verify: `cargo test --locked --offline --test hooks_cli mixed_line_merge_question_keeps_the_reset_or_clean_warning -- --exact`
- AC-4 (REQ-5): observe 에서 force push(삭제 포함)와 머지가 함께 있는 줄이 권한 우회가 아닌 모드에서 force push 문장의 질문이고 `would_block` 이 한 줄 늘어요. 고치기 전에 실패해요 · verify: `cargo test --locked --offline --test hooks_cli mixed_line_merge_is_recorded_in_observe_after_a_force_push -- --exact`
- AC-5 (REQ-5): enforce 에서 같은 줄의 질문이 force push 문장으로 시작하고 `moai gate-merge` 가 있어요. 고치기 전에 실패해요 · verify: `cargo test --locked --offline --test hooks_cli mixed_line_merge_is_added_to_the_force_push_question -- --exact`
- AC-6 (REQ-2, REQ-4): `off`, `.moai` 없는 작업 트리, 머지가 없는 줄은 앞 문장의 질문이고 `merge_confirm` 줄이 없어요. 로그를 쓸 수 없어도 질문은 같아요(고치기 전에도 통과) · verify: `cargo test --locked --offline --test hooks_cli mixed_line_without_an_applying_merge_answers_as_before -- --exact`
- AC-7 (REQ-6, REQ-7): 보호 브랜치 force push 와 머지 줄, 권한 우회의 force push 와 머지 줄은 지금 문장의 거절이고 `merge_confirm` 줄이 없어요(고치기 전에도 통과) · verify: `cargo test --locked --offline --test hooks_cli mixed_line_merge_writes_nothing_for_a_refused_line -- --exact`
- AC-8 (REQ-4, REQ-7): 훅 CLI 테스트 전체가 통과해요 · verify: `cargo test --locked --offline --test hooks_cli`
- AC-9 (REQ-6, REQ-7): 권한 우회 테스트 전체가 통과해요 · verify: `cargo test --locked --offline --test hook_preflight_bypass_cli`

## Scope

- write: `.moai/specs/SPEC-20261201-merge-confirm-same-line/`
- write: `src/hook_engine.rs`
- write: `tests/hooks_cli.rs`
- write: `docs/guide/_inbox/SPEC-20261201-merge-confirm-same-line.md`(`moai docs-inbox` 가 만드는 `## Docs` 사본)
- read-only: `src/hook_guards.rs`, `src/hook_config.rs`, `src/claim_verify.rs`, `tests/hook_preflight_bypass_cli.rs`
- forbidden: 어떤 settings 파일, 실제 HOME, 판단 대상 명령의 실행

## Plan

1. 실패하는 테스트를 `tests/hooks_cli.rs` 에 먼저 넣고 AC-1, 2, 4, 5 의 실패와 AC-3, 6, 7 의 통과를 기록해요(승인 전에 하는 것은 여기까지예요).
2. 승인 뒤 `moai tdd red` 를 기록해요. `src/hook_engine.rs` 를 같이 바꾼 `SPEC-20261201-harness-behind-notice` 는 이 브랜치의 base(`39beac6436`)에 이미 들어 있어요.
3. `tool_preflight`: 권한 우회의 force push 거절을 먼저 돌려줘요. 그 뒤 `merge_confirm` 을 `apply_rule_mode` 로 판단해요. 앞 확인이 있으면 결과가 질문일 때 문장을 뒤에 붙이고, 아니면 앞 문장 그대로예요. 앞 확인이 없으면 지금과 같아요. `apply_rule_mode` 의 observe 답(`Allow`)이 앞 질문을 대신하면 안 돼요.
4. `CONFIRM_MODES` 에 "다른 확인이 묻는 줄은 observe 에서도 그 질문이 그대로" 라는 한 절을 더해요.
5. 가드 뮤턴트(합친 판단 제거, 우회 거절보다 먼저 판단, 앞 문장을 머지 문장으로 대체, observe 에서 앞 질문 버림), clippy, `moai check affected --card`.

## Risks

- 질문 하나에 대한 승인은 줄 전체를 실행해요.
- 권한 우회에서 훅 `ask` 의 처리는 unverified 예요.
- `SPEC-20261201-force-push-line-continuation` 이 명령 읽기를 바꾸면 두 확인이 읽는 줄이 함께 늘어요.
- 테스트의 임시 프로젝트에는 `project.yaml` 이 없어 권한 우회의 경계 판정은 타지 않아요.
- 실제 `claude` 세션, Linux, Windows 는 확인하지 않아요.

## Interview

- Q1: `git reset --hard`(또는 강제 `git clean`)와 PR 직접 머지가 한 줄에 있고 머지 확인이 enforce 일 때, 질문에 어떤 문장을 넣을까요? (가, 추천) reset/clean 문장 뒤에 머지 문장을 붙여 두 위험을 함께 봐요. 질문이 길어져요. (나) 머지 문장만 물어요. 삭제 경고가 사라지고, 승인하면 reset/clean 도 실행돼요. 초안은 (가)예요. → A: "(가) 두 문장 함께 (추천)" (원장 노트 11909)
- Q2: force push 와 PR 직접 머지가 한 줄에 있으면 어떻게 할까요? 권한 우회 세션의 거절은 어느 답이든 그대로예요. (가, 추천) observe 는 기록을 남기고, enforce 질문은 force push 문장 뒤에 머지 문장을 붙여요. 승인된 force push SPEC 의 "force push 문장으로 답한다" 는 문장 시작으로 지켜요. (나) observe 기록만 더하고 enforce 질문은 지금 그대로예요. 질문에 머지가 안 보이고, 승인하면 머지도 실행돼요. (다) force push 줄은 이 SPEC 에서 빼요. 빈틈이 남아요. 초안은 (가)예요. → A: "(가) 기록 + 두 문장 (추천)" (원장 노트 11909)

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 두 판단은 `tool_preflight` 에서 합쳐요 | 확인 함수와 거절 문장을 안 바꾸고, 지금 다른 작업이 쓰는 `src/hook_guards.rs` 를 안 건드려요 | 확인 함수로 옮겨요 |
| D-2 | 거절되는 줄에는 `merge_confirm` `would_block` 을 남기지 않아요 | 기록은 통과시켰지만 enforce 였다면 물었을 호출이고, 머지 확인은 거절이 없을 때만 봐요 | 거절 경로마다 기록을 더해요 |
| D-3 | observe 와 off 에서는 질문 글자를 바꾸지 않아요 | 요구: 지금 묻는 줄은 그대로 | 문장을 더해요 |
| D-4 | 앞 문장, 공백, 머지 문장 순으로 전체 문장을 이어요 | 지금 문장을 찾는 테스트가 그대로 맞아요 | 순서를 바꿔요 |
| D-5 | `CONFIRM_MODES` 만 보충하고 `docs/rust-product-path.md` 의 행은 그대로 둬요 | 문서 행은 규칙 자체의 동작을 말해요 | 문서 한 문장을 더해요 |

## Result

구현은 `d285cf008f`(`src/hook_engine.rs`)예요. 아래 `verify:` 명령은 그 head 의 깨끗한 작업 트리에서 `moai heavy-slot-acquire --name moai-adk-agent-jade --max 2 --` 뒤에 글자 그대로 돌렸어요(2026-12-01).

- AC-1: met — `moai tdd green` 이 RED 검증을 다시 돌려 통과(green 기록 unix 1796105655, `d285cf008f`).
- AC-2: met — 같은 `moai tdd green` 에서 통과. 테스트는 "앞 문장 + 공백 + 머지 문장" 전체 일치를 요구해요(D-4).
- AC-3: met — exit 0, 1 passed(06:27:39Z 까지 끝남).
- AC-4: met — `moai tdd green` 에서 통과.
- AC-5: met — `moai tdd green` 에서 통과.
- AC-6: met — exit 0, 1 passed(06:27:39Z 까지 끝남).
- AC-7: met — exit 0, 1 passed(06:27:39Z 까지 끝남).
- AC-8: met — 06:26:18Z 에 시작, exit 0, 71 passed.
- AC-9: met — exit 0, 10 passed(06:27:39Z 까지 끝남).

고치기 전 재현:

- base `39beac6436` 위의 새 테스트, 소스 변경 없음: `cargo nextest run --offline --locked --no-fail-fast --test hooks_cli --test hook_preflight_bypass_cli --test state_folder_literal_scan --test windows_unix_gate_scan --test project_layer_follow_ups` → exit 100, 113개 중 109개 통과. 실패 4개: AC-1(84줄)·AC-4(36줄)는 `would_block` 이 늘지 않았고, AC-2(42줄)·AC-5(18줄)는 질문에 머지 문장이 없었어요. AC-3·6·7 의 테스트는 그 실행에서 통과했어요.
- RED 커밋 `e75c1dc9ad`: `moai tdd red` 가 AC-1·2·4·5 의 `verify:` 명령 넷이 실패하는 것을 기록했어요.

가드 뮤턴트(`src/hook_engine.rs`, 각각 되돌림): 새 테스트 7개마다 하나씩 넣었고, 7개 모두 의도한 테스트의 assert 에서 exit 101 로 실패했어요. AC-7 뮤턴트의 실패에는 observe 설정의 잘못된 `merge_confirm` 줄만 나왔어요(`apply_rule_mode` 는 enforce 에서 기록 줄을 쓰지 않아요).

확인하지 않은 것: 실제 `claude` 세션, 권한 우회에서 훅 `ask` 의 처리, Linux, Windows. `moai check affected` 는 이 절을 쓸 때까지 돌리지 않았어요.
