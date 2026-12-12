---
id: SPEC-20261120-closing-commit-branch
title: "The closing commit never lands on the integration branch under the local work flow"
status: draft
revision: 3
created: 2026-11-20
---

# The closing commit never lands on the integration branch under the local work flow

## Intent

`/moai project` 를 돌린 사용자가 알려 준 일이에요(2026-11-19): 마지막 8단계가 "지금 브랜치에 커밋"을 권하는데 그 저장소에서 지금 브랜치는 직접 커밋하면 안 되는 통합 브랜치(`main`)였어요. 모든 MoAI 사용자에게 같은 문제예요.

지금 상태(tip `f95d60fcd1` 에서 읽음, 2026-11-29):

- `skills/moai/workflows/project.md` 8단계는 통합 브랜치인지 보지 않고 "Commit these changes (recommended)" 를 권해요.
- `skills/moai/workflows/update.md` 8단계는 규칙이 있지만 `work_flow.flow` 가 `m-flow` 일 때만이에요. 지금 설정이 기록하는 값은 `next-flow` 라서, 새로 설정한 프로젝트에는 걸리지 않아요.

규칙: 지금 흐름이 로컬 흐름(`next-flow`, 또는 같은 뜻으로 읽는 옛 값 `m-flow`)이고 체크아웃한 브랜치가 `work_flow.integration_branch` 이면, 마무리 커밋을 그 브랜치에 만들지 않아요. 새 브랜치를 만들어 거기에 커밋하거나, 커밋하지 않고 둬요. 이 판단은 글을 읽는 쪽이 값을 비교하지 않고 `moai work-flow-plan` 이 `on_integration_branch` 로 답해요.

## Non-goals

- 푸시, PR, 랜딩은 하지 않아요.
- 통합 브랜치를 알아내는 새 방법을 만들지 않아요: 프로필의 `work_flow.integration_branch` 만 봐요. 프로필에 없으면 지금 선택 그대로예요.
- github-flow, trunk-based, git-flow 의 마무리 커밋은 바꾸지 않아요.
- `project.md` 9단계(NeXT-Flow 설정)는 바꾸지 않아요.
- 새 브랜치에 SPEC 폴더를 만들지 않아요.

## Requirements

- REQ-1: The `work-flow-plan` command shall answer `on_integration_branch` true only when the profile's flow is the local flow (`next-flow` or `m-flow`) and the current branch is the profile's `work_flow.integration_branch`.
- REQ-2: If the profile cannot be read, then the `work-flow-plan` command shall answer `on_integration_branch` null.
- REQ-3: When `on_integration_branch` is true, the closing-commit step of the PROJECT route shall offer "Commit on a new branch (recommended)" and "Leave them uncommitted" as the only two choices.
- REQ-4: When the user picks the new branch, the closing-commit step shall create a branch named by the SPEC branch rule `spec/<slug>-<yyyymmdd>` from the current commit with `git switch -c` and commit there.
- REQ-5 (REQ-4): If creating the branch fails, then the closing-commit step shall show git's message and commit nothing.
- REQ-6 (REQ-3): If `work-flow-plan` fails or answers `on_integration_branch` null, then the closing-commit step shall leave the changes uncommitted and say why.
- REQ-7: While `on_integration_branch` is false, the closing-commit step shall keep the selection it has today.
- REQ-8: The closing-commit step shall treat a cancelled, empty or unanswered selection as leaving the changes uncommitted.
- REQ-9: The closing-commit step shall say, after a commit on the new branch, that the checkout stays on that branch and that the integration branch is unchanged.
- REQ-10: The closing-commit step of the UPDATE route shall follow REQ-3 to REQ-6, REQ-8 and REQ-9.

## Acceptance

- AC-1 (REQ-1, REQ-2): `next-flow`·`m-flow` 의 통합 브랜치에서 true, 다른 브랜치·다른 흐름·통합 브랜치 기록 없음에서 false, 읽을 수 없는 프로필에서 null 이에요.
  verify: `cargo nextest run --locked --offline --test work_flow_plan_cli -E 'test(/^on_integration_branch/)'`
- AC-2 (REQ-3, REQ-4, REQ-5, REQ-6, REQ-7, REQ-8, REQ-9): `project.md` 8단계가 `moai work-flow-plan` 의 `on_integration_branch` 를 읽고 세 경우(true, null 또는 실패, false)를 말해요.
  verify: `cargo nextest run --locked --offline --test project_flow_closing -E 'test(/^integration_branch/)'`
- AC-3 (REQ-10): `update.md` 8단계가 같은 값을 읽고, `m-flow` 라는 글자에 묶인 조건이 없어요.
  verify: `cargo nextest run --locked --offline --test update_closing_commit -E 'test(/integration_branch/)'`
- AC-4 (REQ-4, REQ-5): 임시 저장소에서 통합 브랜치 위의 변경에 `git switch -c` 와 `git commit -- <path>` 를 돌리면 통합 브랜치는 그대로이고, 이름이 이미 있으면 `git switch -c` 가 실패하고 아무것도 커밋되지 않아요.
  verify: `cargo nextest run --locked --offline --test project_flow_closing -E 'test(/^new_branch_commands/)'`

## Scope

- write: `.moai/specs/SPEC-20261120-closing-commit-branch/`, `src/work_flow.rs`, `skills/moai/workflows/project.md`(8단계), `skills/moai/workflows/update.md`(8단계), `tests/work_flow_plan_cli.rs`, `tests/project_flow_closing.rs`, `tests/update_closing_commit.rs`, `docs/design-review/appendix/operations/work_flow_plan.md`, `docs/rust-product-path.md`
- shared (line lease): `skills/moai/references/source-manifest.json`
- 바꾸는 기존 테스트: `tests/update_closing_commit.rs` 가 못 박은 "On an m-flow project (...)" 문장은 새 문장으로 바꿔요.
- read-only: `src/profile.rs`, `skills/moai/references/internal/interview.md`
- forbidden: 푸시·PR, 새 명령, 다른 흐름의 마무리 커밋, 9단계

## Plan

1. SPEC 커밋.
2. RED: AC-1 ~ AC-4 의 테스트를 먼저 써서 실패를 확인해요(AC-4 는 git 동작을 못 박는 테스트라 처음부터 통과해요).
3. GREEN: `work_flow.rs` 의 답에 `on_integration_branch` 를 더하고, 두 워크플로의 8단계와 문서를 고치고, 매니페스트를 갱신해요.
4. 확인: `moai check affected --card`, 가드 뮤턴트는 tier 1 이라 요구되지 않아요.

## Risks

- 새 브랜치에 커밋한 뒤 체크아웃은 그 브랜치에 남아요. 통합 브랜치로 돌아가면 방금 쓴 설정 파일이 작업 트리에서 사라져서, 9단계가 읽을 프로필이 없어져요. 그래서 돌아가지 않고 그 사실을 말해요(REQ-9).
- `spec/<slug>-<yyyymmdd>` 브랜치에서는 SPEC 이 생기기 전까지 `.moai/specs/` 밖의 도구 쓰기를 막는 훅이 있는 프로젝트가 있어요. 8단계는 이미 쓴 파일을 커밋만 해요.
- 9단계에서 보호 훅을 켜면 그 커밋은 랜딩으로만 통합 브랜치에 들어가요.
- 프로필에 `integration_branch` 가 없는 프로젝트는 지금처럼 통합 브랜치에 커밋할 수 있어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 판단은 `work-flow-plan` 의 `on_integration_branch` 가 해요 | 카드 기준이 판단 도우미의 테스트를 요구하고, 흐름 이름 둘을 글이 비교하면 update.md 처럼 어긋나요. revision 2 의 "새 도구 코드 없음"을 바꿔요 | 필드를 지우고 글에서 값을 비교 |
| D-2 | `update.md` 8단계도 같이 고쳐요 | 같은 규칙이 `m-flow` 글자에 묶여 지금 설정에는 걸리지 않아요 | 그 REQ-10 과 AC-3 을 빼요 |
| D-3 | 커밋 뒤에도 새 브랜치에 남아요 | 돌아가면 설정 파일이 작업 트리에서 사라져요 | `git switch <integration>` |

## Result

커밋: 테스트(RED) 다음에 구현 `7eac027316`, 매니페스트 해시 `77b20a0127`. AC 의 verify 명령은 `77b20a0127` 에서 적힌 그대로 슬롯 안에서 돌렸어요(2026-11-29).

- AC-1: met — 3 tests run, 3 passed (13 skipped).
- AC-2: met — 1 test run, 1 passed (`integration_branch_gets_no_project_closing_commit`).
- AC-3: met — 1 test run, 1 passed (`integration_branch_is_read_from_work_flow_plan`).
- AC-4: met — 1 test run, 1 passed (`new_branch_commands_leave_the_integration_branch_untouched`).

RED 확인: 구현 전에 새 테스트 6개 중 5개가 실패했고(필드 없음, 8단계 글 없음), git 동작을 못 박는 AC-4 만 통과했어요.

바뀐 것: `work-flow-plan` 의 `on_integration_branch`, `project.md`·`update.md` 8단계, `docs/design-review/appendix/operations/work_flow_plan.md`, 매니페스트의 두 해시. `docs/rust-product-path.md` 는 `work-flow-plan` 행이 없어 바꾸지 않았어요.

남은 것: 커밋이 하나도 없는 저장소에서 통합 브랜치 이름이 체크아웃 상태면 `on_integration_branch` 가 true 가 될 수 있어요(코드로 읽은 것이고 실행 확인은 안 했어요). 그때는 새 브랜치가 첫 커밋을 갖고, 통합 브랜치는 9단계의 `missing-target` 선택에서 만들어져요. 글을 읽는 세션이 8단계를 따르는지는 글 테스트까지만 확인했고 실제 `/moai project` 실행은 안 했어요.
