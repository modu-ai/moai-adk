---
id: SPEC-20261201-manifest-stale-entry
title: "생성 manifest 에서 파일이 없고 아무 계획도 다루지 않는 관리 항목을 apply 가 빼요"
status: approved
revision: 1
created: 2026-12-01
approval:
  by: user
  at: 2026-12-01
  basis: "원장 노트 11919(리더 기록): 사용자가 리더 세션의 질문 도구에서 답했어요. '(이 작업)(generation.json에 남은 항목 정리): … 어느 항목을 뺄까요?' 질문에 '기억이 아닌 것만 (추천)', 이어서 '(이 작업)의 SPEC-20261201-manifest-stale-entry 개정 1(head 1313324b53, digest sha256:7bd2f0dc…2d75b4)을 승인할까요?' 질문(작업 번호만 바꿔 적음)에 '이 digest로 승인 (추천)'. 승인 질문은 계획이 generation.json 에서 파일이 없고 지운 기억도 아닌 항목을 보여 주고 apply 가 그것만 빼는 것, 있는 파일의 항목과 지운 기억은 그대로인 것을 말했어요. 승인 대상 head 는 1313324b53 이에요. D-2~D-4 는 질문에 따로 적히지 않았고 승인 digest 가 담아요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:7bd2f0dc8bbe7c169c4315ed3162d63e0637db1cae325cae1d6e727dba2d75b4"
---

# 생성 manifest 에서 파일이 없고 아무 계획도 다루지 않는 관리 항목을 apply 가 빼요

## Intent

`generation.json` 의 `owned_files` 항목은 같은 경로를 다시 쓸 때만 바뀌어요(`src/agents.rs` 의 `record_owned_kind`, `carried`). 지금 도구는 `CLAUDE.md` 에 쓰므로, 예전에 `AGENTS.md` 에 관리 블록을 둔 프로젝트가 그 파일을 없애도 항목이 계속 남아요. 항목을 빼는 명령이 없어 manifest 를 손으로 고쳐야 하고, apply 는 manifest 바이트를 다시 확인해서 계획 전에 고쳐야 해요.

읽는 곳을 코드로 확인하니(2026-12-01, NeXT `39beac6436`), `AGENTS.md` 항목으로 동작을 바꾸는 곳은 없고 apply 가 그대로 옮겨 적기만 해요. 반대로 계획이 다루는 경로(`CLAUDE.md`, `REVIEW.md`, `.gitignore`, 요청한 생성 파일, 개인 파일)의 항목은 "사용자가 지웠다"는 기억이라, 파일이 없다고 빼면 다음 계획이 그 파일을 다시 만들어요.

## Docs

예전 도구가 관리하던 파일(예: `AGENTS.md`)을 프로젝트에서 없앤 뒤 `/moai update` 를 하면, 미리보기에 "그 파일은 기록에만 남아 있어 apply 가 기록을 빼요"라는 경고가 경로와 함께 나오고, 적용하면 manifest 에서 그 항목이 빠져요. 파일은 만들지도 지우지도 않아요. 지금도 쓰는 파일(`CLAUDE.md`, `REVIEW.md`, `.gitignore`)을 지운 경우와 프로젝트 에이전트·스킬 항목은 지금처럼 남아요.

## Non-goals

- 파일이 있는 항목은 빼지 않아요. `AGENTS.md` 를 남겨 두고 블록만 지운 경우도 그대로예요.
- `generation:` 항목은 이 SPEC 이 빼지 않아요. 요청에서 빠진 프로젝트 에이전트·스킬은 지금도 `remove` 로 계획되고, 예전 workflow id 의 항목은 남아요.
- 기록 없는 manifest 에서 파일 없는 프로젝트 에이전트·스킬 항목이 `/moai update` 를 질문 상태로 만드는 동작은 바꾸지 않아요.
- 새 명령이나 pick 을 만들지 않고, 프로젝트 파일을 지우지 않아요.
- 지운 파일을 다시 만들지 않는 지금의 규칙은 바꾸지 않아요.

## Requirements

- REQ-1: A stale owned entry shall mean an owned entry with a section that does not start with `generation:`, whose pair of path and section is none of (`CLAUDE.md`, `moai-workflow`), (`REVIEW.md`, `moai-review`) and (`.gitignore`, `moai-local`), and whose path does not exist in the project.
- REQ-2: When `agents-plan` or `generation-plan` reads a manifest that holds a stale owned entry, the plan shall carry one warning that names the entry's path and says the apply drops the record.
- REQ-3 (REQ-2): IF the path of an entry cannot be shown to be missing (it exists in any form, a link stands on the way, it is not a plain project path or its metadata cannot be read), THEN the plan shall treat the entry as not stale.
- REQ-4: When an apply publishes the manifest, the apply shall leave out every entry that is stale at that moment. · failure: none — a failed publish is the existing partial apply, which keeps the previous manifest.
- REQ-5: The apply shall keep every entry that is not stale as it keeps it today, in the same order.
- REQ-6: While the request picks `harness-only`, the plan and the apply shall treat no entry as stale.
- REQ-7: The stale check shall read file metadata only, without opening or writing a file.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-4, REQ-7): `AGENTS.md`·`moai-workflow` 항목이 있고 파일이 없는 임시 프로젝트에서 `agents-plan` 과 `generation-plan` 의 경고에 `AGENTS.md` 가 한 번 있고 manifest 줄은 `merge` 예요. 계획 전후 파일이 같아요. apply 뒤에는 그 항목만 빠지고, 다시 계획하면 manifest 줄이 `unchanged` 이고 경고가 없어요. 바꾸기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test product_cli -E 'test(a_plan_reports_a_stale_owned_entry_and_its_apply_drops_it)'`
- AC-2 (REQ-1, REQ-3, REQ-5, REQ-6): 다음 항목은 경고 없이 남아요: 파일이 있는 `AGENTS.md`, 그 자리의 링크(대상이 없는 링크 포함), 지운 `CLAUDE.md`(계획이 파일을 다시 만들지 않아요), 답이 없어 계획하지 않는 `REVIEW.md`, 파일 없는 `generation:` 항목, 프로젝트 밖을 가리키는 경로, `harness-only` 요청의 `AGENTS.md`. · verify: `cargo nextest run --offline --locked --test product_cli -E 'test(entries_the_plan_still_uses_are_kept)'`
- AC-3 (REQ-5): 지운 파일을 다시 만들지 않는 기존 테스트가 기댓값을 바꾸지 않고 통과해요. · verify: `cargo nextest run --offline --locked --test product_cli -E 'test(agents_user_edits_are_preserved_or_reported_as_conflict) | test(agents_local_file_is_opt_in_and_never_rewritten) | test(legacy_manifest_with_personal_file_in_owned_files_is_still_read)'`

## Scope

- write: `src/agents.rs`
- write: `tests/product_cli.rs`
- write: `docs/rust-product-path.md`
- write: `.moai/specs/SPEC-20261201-manifest-stale-entry/spec.md`
- read-only: `src/generation.rs`
- read-only: `src/project_update.rs`
- read-only: `src/apply.rs`
- forbidden: `src/go_state.rs`
- forbidden: `src/hook_engine.rs`

## Plan

1. `tests/product_cli.rs` 에 AC-1, AC-2 의 테스트를 더해 AC-1 의 실패를 확인하고 커밋해요.
2. `src/agents.rs` 에 stale 판정 함수 하나를 더해요: 경로 규칙(`relative_ok`)과 링크 거절(`apply::target`)을 통과하고 `symlink_metadata` 가 NotFound 일 때만 참이에요.
3. `carried` 가 요청과 프로젝트 루트를 받아 stale 항목을 빼고, `agents_plan_for` 가 같은 판정으로 경고를 더해요. manifest 줄 판정(`predict_manifest`)은 같은 `carried` 를 써서 따라와요.
4. manifest 를 설명하는 문서 문단에 한 문장을 더해요.

## Risks

- 아직 쓰는 항목을 빼면 사용자가 지운 파일이 다시 생겨요. 계획이 다루는 세 쌍과 `generation:` 항목은 빼지 않고 AC-2, AC-3 이 확인해요.
- 경고는 계획 digest 에 들지 않아요. 계획과 apply 사이에 파일이 없어지거나 생기면 apply 가 그 시점에 다시 판정해요. 어느 쪽이든 파일은 쓰지 않아요.
- 앞으로 어떤 계획이 새 경로를 다루게 되면 REQ-1 의 세 쌍에 더해야 해요.
- 상대 경로 판정을 통과하지 못하는 항목은 계속 남아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 파일이 없어도 계획이 다루는 항목과 `generation:` 항목은 남겨요 (대안: 파일 없는 항목을 모두 빼기) | 대안은 지운 `CLAUDE.md` 를 다음 계획이 다시 만들게 해요(`tests/product_cli.rs` 가 고정한 동작). 카드 기준 1의 "파일이 없는 항목"을 좁히므로 리더의 확인이 필요해요 | 조건을 넓힘 |
| D-2 | 계획은 경고로 알려요 (대안: `forget` 이라는 새 파일 줄) | manifest 줄이 이미 `merge` 가 되고 apply 에 새 분기가 없어요. 대안은 빼는 항목이 계획 digest 에 들어가요 | 줄을 더함 |
| D-3 | 예전 workflow id 의 `generation:workflow:` 항목은 이번에 다루지 않아요 (대안: 파일이 없으면 같이 빼기) | 카드의 사례는 `AGENTS.md` 예요. 요청을 모르는 `agents-apply` 는 `generation:` 항목을 판단할 수 없어요 | 범위를 넓힘 |
| D-4 | 따로 pick 없이 승인한 계획의 apply 가 빼요 (대안: pick 이 있을 때만) | 빼는 것은 아무 계획도 읽지 않는 기록 한 줄이고 파일은 건드리지 않아요 | pick 을 요구함 |

## Result

코드 head `9dbf9c51d9`(base `39beac6436`)에서 각 verify 명령을 적힌 그대로 heavy slot 안에서 돌렸어요. 바꾸기 전 실패는 RED 커밋 `5d2409495e`에서 확인했어요(새 테스트가 경고 0개, 기대 1개). 그 뒤 AC-1 테스트의 재계획 기대값이 틀려서(generation apply 는 참조 경로를 `/` 로 끝나게 기록하는데 테스트가 `agents` 요청에 `/` 없는 값을 덮어썼어요) `moai tdd reopen` 에 이유를 남기고 고쳤고, `9e81528e07` 에서 `src/agents.rs` 만 base 내용으로 잠시 되돌려 같은 줄의 실패를 다시 확인했어요. `9dbf9c51d9` 는 테스트가 manifest 경로를 `state_root::path` 로 찾게 한 것뿐이에요.

- AC-1: met — 1 passed.
- AC-2: met — 1 passed. 바꾸기 전에도 통과하는 테스트예요(남기는 동작).
- AC-3: met — 3 passed, 기댓값은 바꾸지 않았어요.

테스트로 확인하지 않은 것: 메타데이터를 읽지 못하는 경로(REQ-3의 마지막 경우), 계획과 apply 사이에 파일이 생기거나 없어지는 경우. 둘 다 코드가 "NotFound 일 때만"으로 판정해요.

## Interview

- Q1: 이 카드를 왜 열었나요? → A: 카드 본문에 따르면 mo.ai.kr 리더의 질문에 답하다 발견했고 사용자가 카드를 열라고 했어요. 위 설계 선택은 아직 사용자에게 묻지 않았어요.
