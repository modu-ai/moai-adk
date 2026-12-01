---
id: SPEC-20261201-force-push-confirm-text
title: "tool-preflight 의 force push 확인 문구가 확인 방법과 삭제를 바르게 말해요"
status: approved
revision: 1
created: 2026-12-01
approval:
  by: user
  at: 2026-12-01
  basis: "원장 노트 11823(리더 기록): 사용자가 리더 세션의 질문 도구에서 답했어요. Q1 에 해당하는 질문에 '(가) 새 카드로 (추천)', 이어서 '… SPEC-20261201-force-push-confirm-text 개정 1(head 157e610936, digest sha256:66b9564f…d13f1)을 승인할까요?' 질문에 '승인 (추천)'. 승인 질문은 권한 우회 거절 문구에 확인 방법을 덧붙이는 것, 명시적 삭제를 'rewrites' 대신 'deletes' 로 적는 것, 묻고 거절하는 범위는 그대로라는 것을 말했어요. 승인 대상 head 는 157e6109368a82afd3529a713cadd813002ee7b6 이에요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:66b9564ff4df9c6df1f96484eaa577fb76d4b7d4cf12499d296f1738dafd13f1"
---

# tool-preflight 의 force push 확인 문구가 확인 방법과 삭제를 바르게 말해요

## Intent

2026-12-01 에 다른 프로젝트의 리더 세션이 보고했어요: 사용자가 승인한 리스 삭제(`git push origin --force-with-lease=refs/heads/X:<sha> :refs/heads/X`)가 권한 우회 세션에서 "a force push rewrites the remote branch; confirm it." 로 거절됐어요. 그 세션에서는 확인할 방법이 없는데 문구가 어떻게 확인하는지 알려 주지 않고, 삭제를 "rewrites" 라고 말해요. 거절 문구를 읽는 에이전트와 사용자가 대상이에요.

2026-12-01 에 읽은 코드(NeXT `02b9857d93`): 문구는 `src/hook_guards.rs` 의 `CONFIRM_FORCE_PUSH` 하나이고 질문(Ask)이에요. `src/hook_engine.rs` 의 `tool_preflight` 는 권한 우회(`bypassPermissions`)에서 같은 문장으로 거절(Deny)해요.

## Docs

- 권한 우회 세션에서 force push 가 거절되면, 거절 문구가 "이 세션에서는 확인할 수 없고, 사용자가 권한 확인이 있는 세션에서 확인한다" 고 말해요.
- 원격의 브랜치나 태그를 지우는 force push(`:ref`, `--delete`, `-d`)는 "rewrites" 대신 "deletes" 라고 말해요.
- 어떤 명령을 묻고 거절하는지는 바뀌지 않아요.
- 예: 권한 우회 세션의 `git push -f origin :old` 는 거절되고, 문구가 삭제라는 것과 확인 방법을 말해요.
- 속하는 개념: tool-preflight 의 확인 단계.

## Non-goals

- 묻거나 거절하는 명령의 범위 변경(force 가 아닌 삭제 `git push origin :ref` 포함).
- 한 줄에 확인 대상이 여럿일 때 어느 것을 먼저 판단하는지의 변경(Risks 와 Interview Q1).
- `--prune`, `--mirror`, 홑 `:` 가 지울 수 있는 ref 를 따로 설명하는 것. 이 셋은 지금 문장을 그대로 써요.
- `git reset --hard`, `git clean`, 직접 머지의 문구.

## Requirements

- REQ-1: When a session that skips permission prompts is refused a forced push, the refusal shall say that this session cannot confirm it and that the user confirms it in a session with permission prompts · failure: none — the call stays refused whatever the sentence says.
- REQ-2: When a forced push names an explicit deletion (a refspec with an empty source and a non-empty ref, `--delete` or `-d`), the confirmation shall say that the push deletes a branch or tag on the remote · failure: none — a push the check does not read as a deletion keeps today's sentence and is still asked or refused.
- REQ-3: The tool-preflight hook shall ask about and refuse exactly the same commands as before, in every permission mode.

## Acceptance

- AC-1 (REQ-1): 권한 우회에서 force push 거절 문구가 지금 문장 뒤에 확인 방법("session with permission prompts")을 말하고, 확인을 묻는 모드의 문구에는 그 말이 없어요. 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test hooks_cli -E 'test(force_push_refusal_in_bypass_names_the_way_to_confirm)'`
- AC-2 (REQ-2): 리스 삭제, `:ref`, `+:ref`, `--delete`, `-d` 를 담은 force push 가 확인 모드에서 질문, 권한 우회에서 거절이고, 두 문구 모두 "deletes" 를 말하며 "rewrites the remote branch" 를 말하지 않아요. 홑 `:` 는 지금 문장이에요. 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test hooks_cli -E 'test(forced_delete_is_asked_and_refused_with_the_delete_sentence)'`
- AC-3 (REQ-3): 정해 둔 명령 표(질문·거절·통과)의 판단이 확인 모드와 권한 우회에서 고치기 전과 후에 같아요(고치기 전에도 통과) · verify: `cargo nextest run --locked --offline --test hooks_cli -E 'test(force_push_decisions_are_unchanged)'`
- AC-4 (REQ-3): 기존 확인 단계의 단위 테스트가 통과해요. 삭제 형태를 담은 줄은 기대 문장만 삭제 문장으로 바꿔요 · verify: `cargo nextest run --locked --offline --lib -E 'test(push_confirm_) | test(the_confirmation_class_is_read_like_git_reads_it)'`

## Scope

- write: `.moai/specs/SPEC-20261201-force-push-confirm-text/`, `src/hook_guards.rs`, `src/hook_engine.rs`, `tests/hooks_cli.rs`

## Plan

1. AC-1~AC-3 의 테스트를 먼저 쓰고, AC-1·AC-2 의 실패와 AC-3 의 통과를 기록해요.
2. `src/hook_guards.rs` 에 삭제 문장을 더하고, 명시적 삭제를 담은 force push 에 그 문장을 돌려줘요.
3. 권한 우회에서 쓰는 문장(지금 문장 + 확인 방법)을 두 확인 문장에서 얻는 함수 하나로 두고, `src/hook_engine.rs` 는 그 함수가 답하는 모든 문장을 거절해요. 새 문장이 우회에서 질문으로 새지 않게 해요.
4. 기존 단위 테스트의 기대 문장을 맞추고, 가드 뮤턴트를 확인해요.

## Risks

- 새 삭제 문장이 우회 거절 목록에서 빠지면 지금 거절되는 명령이 통과해요. AC-2, AC-3 과 뮤턴트로 잡아요.
- 코드를 읽어 보이는 지금의 빈틈(실행해서 확인하지 않았어요): `bash_confirm_at` 은 줄에서 먼저 나온 확인 대상의 문장 하나만 돌려줘요. `git reset --hard && git push -f origin <branch>` 처럼 `reset --hard` 나 강제 `git clean` 이 앞서면, 권한 우회에서도 질문(Ask)이 돌아가 force push 가 거절되지 않아요. 보호 브랜치 force push 는 앞 단계의 거절이 따로 막아요. 이 SPEC 은 고치지 않아요(Q1). 확인용 실행은 워크트리 가드가 거절했어요.
- 한 줄에 force push 가 둘이면 첫 번째 것의 문장을 써요.
- hook 기록의 `reason` 값이 권한 우회에서 길어지고 삭제 문장이 새로 생겨요. 저장소 안에 그 글자를 읽는 곳은 테스트뿐이에요.

## Interview

- Q1: 앞의 `reset --hard`/`clean` 때문에 권한 우회에서 뒤의 force push 가 거절되지 않는 빈틈을 이 SPEC 에서 함께 고칠까요? 선택지: (기본안 가) 이 SPEC 은 문구만 고치고 빈틈은 새 카드로 / (나) 이 SPEC 에 넣어요(거절 범위가 넓어지는 변경이라 요구와 승인 digest 가 바뀌어요). -> A: (가) 새 카드로 (원장 노트 11823, 리더 세션의 질문 도구에서 사용자가 답함). 리더가 새 카드를 열었어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 확인 방법은 권한 우회 거절 문구에만 지금 문장 뒤에 덧붙여요 | 확인 모드에서는 바로 확인할 수 있고, 지금 문장을 찾는 테스트가 그대로 맞아요 | 덧붙인 문장을 빼요 |
| D-2 | 삭제 문장은 명시적 삭제(`:ref`, `+:ref`, `--delete`, `-d`)에만 써요 | 줄만 읽어 삭제가 확실한 형태예요 | 형태를 더하거나 빼요 |
| D-3 | 삭제와 다른 ref 가 섞이면 삭제 문장을 쓰고, 다른 ref 가 다시 쓰일 수 있다고 함께 말해요 | 확인하는 사람이 삭제를 놓치지 않아야 해요 | 문장을 나눠요 |

## Result

2026-12-01 에 구현 커밋 `4ae32f86e0` 에서 각 AC 의 verify 명령을 적힌 대로(슬롯 `--name kenan --max 2` 로 감싸) 돌렸어요. 로그는 카드 워크트리의 `target/c643/ac<n>.log` 예요.

- AC-1: met — 1 passed. 고치기 전에는 단정 실패(`target/c643/tdd-red.json`, exit 100).
- AC-2: met — 1 passed. 고치기 전 실패 기록 있음.
- AC-3: met — 1 passed. 고치기 전에도 통과했어요(`target/c643/red-probe.log`).
- AC-4: met — 7 passed. `--delete` 와 `-d` 두 줄의 기대 문장만 삭제 문장으로 바꾸고, 문장 선택과 거절 대응을 보는 단위 테스트 하나를 더했어요.

Non-goals 의 빈틈(앞선 `reset --hard`/`clean`)은 고치지 않았고 실행해서 확인하지 않았어요. 실제 host 의 권한 우회 세션에서의 표시는 재지 않았어요.
