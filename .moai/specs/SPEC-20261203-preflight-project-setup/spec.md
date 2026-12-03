---
id: SPEC-20261203-preflight-project-setup
title: "bypass 세션의 프로젝트 셋업 git 명령을 좁게 허용해요"
status: approved
revision: 1
created: 2026-12-03
approval:
  by: user
  at: 2026-12-03
  basis: "리더 세션의 선택 질문에서 사용자가 \"승인 (추천)\" 을 골랐어요. 리더가 장부 결정 노트 12559 에 질문과 답, 대상 digest 를 그대로 적었고 레인은 digest 를 다시 읽어 같은 값을 확인한 뒤 이 블록을 옮겨 적었어요."
  digest: "sha256:c8084b0a4b55fe85569ea5ecc66927f8d1d266fb52ee756cd45d38ed50a6d2e7"
---

# bypass 세션의 프로젝트 셋업 git 명령을 좁게 허용해요

## Intent

bypass 세션에서는 아무도 확인에 답하지 않으므로 tool-preflight가 bash 경계 판정을 deny로 전환해요(SPEC-20261125-tool-preflight-bypass-guards, 코드: src/hook_engine.rs:640 의 bypass 분기와 bypass_boundary_deny). 그런데 /moai project 루트의 8단계(마무리 커밋 뒤 `git switch -c spec/<slug>`)와 9단계(보호 훅 설치 전 `git branch <integration> <tip>`)는 우회 경로가 없는 초기 셋업의 자기 브랜치 생성이에요. leader-fortune-factory 의 결함 보고(2026-12-03)와 리더 재현: `git switch -c spec/x` 는 bypass에서 git-state 거절, default에서는 허용 — 절차 문서대로 하면 bypass 리더는 반드시 막혀요. 같은 재현에서 세 가지가 더 나왔어요: `git -C <리터럴>` 도 거절되는데 git-state 문구는 그걸 권하고, main 커밋이 protected-ref로 거절되는 것(흐름의 통합 브랜치는 NeXT인데도)은 의도인지 판단이 필요하고, 셸 변수가 든 읽기 명령은 bypass에서 unreadable 거절이에요. 가드 코드(src/hook*)라 tier 2이고 사용자 승인이 먼저예요.

## Docs

셋업이 끝나지 않은 프로젝트에서는 브랜치를 새로 만드는 git 명령이 허용돼요: 통합 브랜치 기록이 아직 없고, 만들려는 이름의 브랜치가 아직 없고, 명령이 지우거나 옮기거나 고르지 않을 때뿐이에요. 지우기·이름 바꾸기·보호된 이름·이미 있는 브랜치로의 전환은 지금과 똑같이 거절되고, 통합 브랜치 기록이 생긴 뒤에는 이 허용이 아예 사라져요. git-state 거절 문구는 실제로 가능한 다음 행동을 말해요(틀린 git -C 안내는 없애요). 기본 브랜치(main) 커밋 보호는 유지하기로 기록해요.

## Non-goals

- 경계의 나머지 판정(protected-ref 전반, unreadable, path boundary, write boundary)은 한 줄도 안 바뀌어요.
- default 모드의 동작은 그대로예요(호스트가 묻는 절차 유지).
- 보호 훅(reference-transaction)의 설치 시점과 절차는 그대로예요.
- 워크플로 문서(skills/moai/workflows/project.md)의 단계 순서는 이 SPEC에서 바뀌지 않아요 — 훅 설치를 8·9단계 뒤로 옮기는 대안은 채택하지 않아요(1~7단계의 bypass 보호가 순서 때문에 사라지는 건 가드 약화예요).
- 셸 변수가 든 읽기 명령의 unreadable 거절은 그대로예요(재현 관찰일 뿐, 이 SPEC이 고치지 않아요).

## Requirements

- REQ-1: When a bypass session in a MoAI project whose integration record does not exist yet runs a git command that only creates a branch named like no existing branch and no protected ref, the boundary shall allow that command. · failure: none — the allowance adds no refusal.
- REQ-2 (REQ-1): IF the command deletes, renames, copies or moves a ref, names a protected ref, or its target branch already exists, THEN the gate shall refuse exactly as it does today.
- REQ-3 (REQ-1): IF the project's integration record exists, THEN the allowance shall not apply and every checkout-state change refuses exactly as it does today.
- REQ-4 (REQ-1): IF the session is not in bypass mode, THEN the gate shall behave exactly as it does today.
- REQ-5: While the gate refuses a checkout-state change, its refusal wording shall name only what actually works in that state. · failure: none — the wording is display only.
- REQ-6 (REQ-1): While the boundary judges, everything outside the name-freedom allowance and the wording shall stay exactly as before. · failure: none — the preservation is what the tests pin.

## Acceptance

- AC-1 (REQ-1): bypass 세션의 초기 셋업 프로젝트에서 `git switch -c spec/x` 와 `git branch NeXT HEAD`(NeXT가 아직 없음)가 허용돼요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test hook_bash_boundary_cli -E 'test(the_setup_allowance_admits_branch_creation_in_bypass)'`
- AC-2 (REQ-2): 같은 자리에서 이미 있는 브랜치로의 전환, 삭제·이름 바꾸기·복사, 보호된 이름, main 커밋은 지금과 같이 거절돼요. 고치기 전에도 통과해요. · verify: `cargo nextest run --offline --locked --test hook_bash_boundary_cli -E 'test(the_setup_allowance_keeps_every_other_refusal)'`
- AC-3 (REQ-3, REQ-4): 통합 브랜치 기록이 있는 프로젝트에서는 허용이 사라져 같은 명령도 거절되고, bypass가 아닌 모드는 지금과 같아요. 고치기 전에도 통과해요. · verify: `cargo nextest run --offline --locked --test hook_bash_boundary_cli -E 'test(the_allowance_needs_the_setup_state_and_bypass)'`
- AC-4 (REQ-5): git-state 거절 문구에 `git -C` 대안 문장이 없는지 시험이 고정해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test hook_bash_boundary_cli -E 'test(the_git_state_wording_names_no_denied_alternative)'`
- AC-5 (REQ-6): 경계의 기존 시험 전체가 무변경으로 통과해요. · verify: `cargo nextest run --offline --locked --test hook_bash_boundary_cli`

## Scope

- write: `src/hook_bash_boundary.rs`
- write: `src/hook_engine.rs`
- write: `tests/hook_bash_boundary_cli.rs`
- write: `.moai/specs/SPEC-20261203-preflight-project-setup/**`
- read-only: `src/card/guard.rs` (통합 브랜치 기록 경로)
- read-only: `skills/moai/workflows/project.md` (8·9단계 절차 근거)
- forbidden: `CLAUDE.md`
- forbidden: `.moai/project.yaml`
- forbidden: `skills/moai/workflows/project.md` (절차 순서 변경 없음)

## Plan

1. RED: AC-1·AC-4 의 시험을 먼저 써서 베이스에서 실패를 기록하고, AC-2·AC-3·AC-5 의 보존 시험을 같이 놓고 커밋해요.
2. GREEN: bypass deny 앞의 셋업 판정(기록 부재·대상 브랜치 부재·순수 생성)과 문구 갱신을 구현해요.
3. READY: `cargo fmt --all`, `cargo clippy`, `moai check affected --card`, 새 가드 시험의 뮤턴트. 위험 경로 실측은 임시 프로젝트에서만 해요.

## Risks

- 허용 조건이 넓어지면 공유 체크아웃 보호가 약해져요: 조건을 (기록 부재 + 대상 브랜치 부재 + 순수 생성) 세 가지로 못 박고, 하나라도 안 맞으면 지금 거절을 유지해요.
- 대상 브랜치의 존재 확인이 git을 부르면 훅이 느려져요: 존재 확인은 실패가 기본인 좁은 질의(한 번의 git rev-parse 실패 = 없음)로만 해요.
- 기본 브랜치 보호를 푸는 것은 결정 사항이라 이 SPEC이 임의로 하지 않아요(REQ-5 보존).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 방향은 ① 좁은 셋업 허용 + ③ 문구 정정이에요. ② 훅 설치 순서 이동은 채택하지 않아요 — 1~7단계의 bypass 보호가 순서 때문에 사라지는 건 가드 약화예요. | 리더의 방향 후보 셋과 가드 유지 요건(배차 지시). | 개정 |
| D-2 | 셋업 증명은 세 가지: 통합 브랜치 기록 부재, 만들려는 브랜치의 부재, 명령이 순수 생성이라는 것. | 카드 본문의 재현표(초기 셋업 상태에서만 허용·나머지는 deny)와 가드 유지 요건. | 개정 |
| D-3 | 기본 브랜치(main) 커밋 보호는 유지예요 — 통합 브랜치가 NeXT여도 변하지 않아요. | 결함 4 의 판단: 보호를 푸는 것은 사용자 결정 사항이라 이 SPEC은 유지로 기록하고 승인으로 확정해요. | 개정 |
| D-4 | 조사 출처: src/hook_engine.rs:640-681(bypass 분기·deny), src/hook_bash_boundary.rs:68(git-state 문구)과 분류 지점들, skills/moai/workflows/project.md 8·9단계, 카드 본문의 재현표. 읽은 시각 2026-12-03. | Research first 원칙. | 개정 |

## Result

구현 커밋은 RED `66cbc2770ffa0763003deb1ef4ef56cde57f869b`(시험 넷), GREEN `a42d95238f647887942b2b6d1dbcf566bd574861`(셋업 허용 + 문구 갱신)이고 고치지 않은 베이스는 `f06c937c2e5809c0e37cba579a8b44d3c280b006`(승인 기록 커밋)이에요. RED 둘은 각자 명시된 전제에서 실패했어요: 초기 셋업의 브랜치 생성이 git-state·protected-ref 거절(3472), git-state 문구에 git -C 힌트(3572). 보존 둘은 베이스에서 통과했어요.

검증 기록이에요. AC-1 의 verify 명령은 exit 0, `1 test run: 1 passed`(플립)이고, AC-2·AC-3 의 verify 명령은 exit 0, `2 tests run: 2 passed`(보존)이고, AC-4 의 verify 명령은 exit 0, `1 test run: 1 passed`(플립)이고, AC-5 의 verify 명령(--test hook_bash_boundary_cli 전체)은 exit 0, `42 tests run: 42 passed` 이에요. cargo fmt --all 과 cargo clippy --offline --locked --all-targets -- -D warnings 은 exit 0 이에요(한 번의 clippy::question_mark 지적은 lint 자체 제안으로 수리하고 최종 바이트에서 전부 재실행했어요).

새 가드 시험 넷의 뮤턴트예요.

- guard-mutant: the_setup_allowance_admits_branch_creation_in_bypass | the setup_creation_allowed gate replaced with an unconditional true (every bypass boundary deny suppressed) | exit 100
- guard-mutant: the_setup_allowance_keeps_every_other_refusal | the pure_creation_branch catch-all replaced to accept any git command shape | exit 100
- guard-mutant: the_allowance_needs_the_setup_state_and_bypass | the integration-record proof removed (false && recorded_branch) | exit 100
- guard-mutant: the_git_state_wording_names_no_denied_alternative | the GitState wording reverted to the old git -C text | exit 100

첫 뮤턴트의 첫 형태는 중괄호 하나를 남겨 컴파일 실패(TOOL_FAILURE)였고, 컴파일되는 형태로 수리해 exit 100 을 관찰했어요. 뮤턴트는 매번 실행 뒤 git restore 로 되돌렸고 git status --short 로 트리를 확인했어요.

위험 경로 실측이에요. 네 시험이 임시 디렉터리의 실제 저장소와 실제 바이너리(moai hook-dispatch --host claude --event tool-preflight 경로)에서 돌아요: 판정만 관찰하고 어떤 재현 명령도 실행하지 않아요. 실제 HOME·원장·세션 원장은 만지지 않았어요.

설계와 다른 점과 남은 것이에요.

- AC-2 의 한 행은 베이스에서 다른 가드의 문장으로 거절돼요: `git branch -D main` 은 bypass 경계 앞의 mode 무관 강제 삭제 가드(src/hook_guards.rs 의 BRANCH_DELETE)가 먼저 거절해요. 시험은 그 실제 문장을 핀으로 옮기고, 경계 수준의 protected-ref 삭제는 NeXT 이름으로 고정했어요(단언 약화 없음).
- git-state 문구의 옛 문장을 핀하던 시험은 없었어요(grep으로 출처 줄 하나만 확인) — 문구 갱신은 무충돌이었어요.
- 셋업 증명의 git 질의 한 번은 거절일 때만 실행돼요(구현 주석에 비용 기록).
- Windows 는 이 세션에서 not_run 이에요.

- AC-1: met
- AC-2: met
- AC-3: met
- AC-4: met
- AC-5: met

## Interview

- Q1: bypass preflight가 /moai project 8·9단계를 막는 결함을 어떻게 다룰까요? → A: 가드 코드(src/hook*)라 tier 2, SPEC 초안부터. 2026-12-03 리더 배차(C-713).
- Q2: 방향은? → A: D-1 대로 ①+③ — 셋업 증명 세 가지를 만족하는 순수 브랜치 생성만 좁게 허용하고 문구를 정정하며, 기본 브랜치 보호 유지(D-3)를 승인으로 확정해요. 2026-12-03 리더 배차 지시에 따른 초안이에요.
