---
id: SPEC-20261203-nextflow-minimal-checks
title: "NeXT-Flow를 고르면 인터뷰가 최소 checks를 확인해 선언하고, 첫 카드 제출이 not_run으로 막히지 않아요"
status: approved
revision: 1
created: 2026-12-03
branch: spec/nextflow-minimal-checks-20261203
approval: {by: user, at: 2026-12-03, basis: "리더 결정 노트 12579: 사용자가 리더 창의 선택 질문에서 \"승인 (추천)\"을 골랐어요. 질문은 (a) 채택 — NeXT-Flow 후속 질문에 최소 checks 선택 행을 더하고 제안은 diff-check 한 개, 명령 텍스트를 보여 주고 사용자가 확인할 때만 기록, 제출·랜딩 게이트와 not_run 규칙 무변경, (b)안 기각을 담았어요. 승인 기록은 레인이 digest를 다시 읽어 같을 때 직접 한다고 노트가 정해요. 승인 대상 digest는 작성자가 spec show로 재판독한 이 개정 1의 값이에요.", digest: "sha256:4f02a66df3cad70de19e9feeab9e4d40d9c585ed06c25473ad53b34068c279c0"}
---

# NeXT-Flow를 고르면 인터뷰가 최소 checks를 확인해 선언하고, 첫 카드 제출이 not_run으로 막히지 않아요

## Intent

새 NeXT-Flow 프로젝트는 `/moai project`가 `checks`를 선언하지 않아(CI 단계는 인터뷰 밖의 별도 제안이라 "not now"면 아무것도 남지 않아요) `check affected`가 `result=not_run`을 내고, `card submit` 3단계가 result=PASS를 요구하므로 첫 카드부터 제출이 막혀요(other-project 리더 보고, 카드 본문 재현). 방향은 두 가지였어요: (a) NeXT-Flow를 고르면 인터뷰가 최소 checks를 사람의 확인으로 선언하게 하기(게이트 유지, 리더 추천)와 (b) tier 1·targets=0에서 not_run 허용. (a)를 골랐어요 — (b)는 승인된 SPEC-20261125-check-affected-non-rust가 고정한 "not_run은 절대 PASS가 아니다"와 그 게이트를 뒤집고, 노트 문장을 읽는 새 판독기까지 필요해요. (a)는 제품 코드가 명령을 추측하지 않게 유지해요: 제안 값은 인터뷰가 보여 주고 사용자가 확인해야만 프로필에 적혀요. 이 SPEC은 스킬 문안 변경이 본체예요(프로필 plan/apply는 이미 typed checks를 운반해요). 읽는 사람은 승인하는 사용자, 라우트를 돌리는 세션, 구현하는 레인이에요.

## Docs

- NeXT-Flow를 고른 프로젝트의 인터뷰 후속 질문에 최소 checks 선택이 추가돼요: 제안은 `{"id": "diff-check", "command": "git diff --check"}` 한 항목(커밋 예정 변경의 공백·충돌 표식 검사), "not now"를 고르면 아무것도 기록되지 않아요. 사용자가 확인한 항목만 `.moai/project.yaml`의 `checks`에 적혀요.
- checks가 선언된 비-Rust 체크아웃의 `check affected`는 그 명령을 상위 폴더에서 `sh -c`로 실행하고 0으로 끝나면 `result=PASS`에 도달해요 — 첫 카드 제출이 진짜 실행의 PASS를 읽어요. 제출 게이트의 요구(result=PASS)는 그대로예요.
- 후속 질문은 이제 두 번의 호출로 나눠져 각 호출이 세 개 이하를 유지해요: 통합 브랜치 + Remote copy, 최소 checks + Landing check.
- 근거(2026-12-03 코드 읽음): not_run은 프로필 부재·판독 불가·checks 공백의 세 상태에서만 나와요(src/check_affected.rs read_stack); declared 항목은 `sh -c <command>` 상위 폴더 실행이라 범위 인자를 못 받고(src/check_affected.rs other_steps), `git diff --check <base>..<head>` argv는 declared에 재사용 불가라 제안 명령은 범위 없는 형태예요.
- 속하는 개념: 인터뷰 후속 질문(interview.md NeXT-Flow follow-ups)과 프로필의 managed 키 `checks`.

## Non-goals

- 제출·랜딩 게이트의 변경 — result=PASS 요구, not_run 무영수증 규칙(SPEC-20261125-check-affected-non-rust AC-8), 랜딩의 독립 PASS 요구는 그대로예요.
- 제품 코드가 checks를 추측해 쓰는 일(Rust에서 work_flow를 보고 기본 항목 합성) — SPEC-20261125의 비목표(사람이 확인한 명령만 실행).
- CI 단계(ci_stack)의 변경 — 선택적 제안은 지금처럼 인터뷰 밖에서 offer돼요.
- 레인 워크트리에 공유 프로필을 전달하는 경로 — 본문 항목 2(C-710류)는 docs/later.md 한 줄로 기록하고 이 SPEC 밖이에요.

## Requirements

- REQ-1: When the user picks NeXT-Flow in the interview, the follow-up call shall offer a minimal-checks selection whose suggested option declares one check — `{"id": "diff-check", "command": "git diff --check"}` — shown with its command text for the user to confirm, and a second option that records nothing · failure: none — a profile that already carries `checks` shows them in the confirmation and the row asks again only when the user marks them wrong.
- REQ-2 (REQ-1): IF the user confirms the suggested option, THEN the interview shall write that entry into the profile's `checks` so the profile plan saves it · failure: none — "not now" writes nothing and the CI step's later offer stays as it is.
- REQ-3 (REQ-1): The follow-up questions shall be asked in calls of three questions or fewer, split so the new selection never pushes a call over the cap · failure: none — the integration branch and Remote copy stay in the first call, the minimal checks joins the Landing check in the second.
- REQ-4: A non-Rust checkout whose profile carries the declared entry shall reach `result=PASS` on `check affected` · failure: none — the declared command runs through the existing path and its exit 0 decides, the submit gate is unchanged, and a `not_run` summary is still refused.
- REQ-5: The behavior of everything this SPEC does not touch shall stay exactly as before · failure: none — the gates, the CI step, `run_check` and the landing checks keep their rules, and the lane-profile propagation gap is recorded in docs/later.md instead.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): 스킬 문안 핀 시험이 후속 질문의 새 행(제안 명령 텍스트·not now 옵션·호출 분할)과 기존 행들의 문장을 각 1회 존재·제거·역전 변형 실패로 고정해요 · verify: `cargo nextest run --locked --offline --test interview_nextflow_checks`
- AC-2 (REQ-4): 임시 비-Rust 프로젝트에서 프로필이 그 항목을 가지면 `check affected`가 declared 경로로 실행해 PASS에 도달하고, checks가 없으면 not_run이 유지되는 것을 Rust 테스트가 보여 줘요 · verify: `cargo nextest run --locked --offline --test check_affected_non_rust`
- AC-3 (REQ-5): 스킬 문안의 나머지 문장과 게이트 관련 기존 시험들이 통과해요 · verify: `cargo nextest run --locked --offline --test plain_user_questions --test update_route --test project_interview_minimal`
- AC-4 (REQ-1..REQ-5): 카드 영수증이 최종 head에서 통과해요 · verify: `moai check affected --card <base>..HEAD`

## Scope

- write: `skills/moai/references/internal/interview.md`
- write: `skills/moai/workflows/project.md`
- write: `docs/later.md` via `card line-lease` (shared file — 본문 항목 2의 후속 한 줄)
- write: `tests/interview_nextflow_checks.rs` (신규 핀 시험, repo_scans.json 등록은 `tools/repo_scans.json` 라인 리스)
- write: `tools/repo_scans.json` via `card line-lease` (shared file, floor path — 핀 시험 등록)
- write: `.moai/specs/SPEC-20261203-nextflow-minimal-checks/`
- read-only: `src/check_affected.rs`(not_run·declared 경로 근거), `src/profile.rs`·`src/project_ci.rs`(checks 스키마·validate_checks), `src/ops/project_plan.rs`(typed checks 운반), `skills/moai/workflows/project.md`의 CI 단계 문안
- forbidden: 제출·랜딩 게이트 변경, Rust에서 checks 합성, not_run의 PASS 취급, CI 단계 문안 변경

## Plan

1. (했어요) 조사: submit 게이트와 not_run 세 상태(read_stack), checks 스키마와 validate_checks 제약, declared의 sh -c 실행 형태(범위 인자 불가), NeXT-Flow 후속 질문 앵커와 호출 cap, (b)의 기계적 비용(세 코드 지점+노트 판독기+승인된 AC 뒤집기).
2. 승인 뒤: 핀 시험 RED(새 행 문장·호출 분할) → interview.md 행 추가와 호출 분할, project.md 인터뷰 문단 한 절 → docs/later.md 후속 한 줄(리스) → repo_scans.json 등록(리스) → GREEN.
3. 임시 비-Rust 프로젝트에서 declared 경로 end-to-end 확인(AC-2)과 게이트 무변경 확인(REQ-5).
4. `moai check affected --card`, SPEC Result.

## Risks

- 제안 명령 `git diff --check`는 범위 없는 형태라 작업 트리 전체의 미커밋 변경을 검사해요 — declared 경로의 제약(범위 인자 불가)이 주는 한계로, 사용자가 확인하는 화면에 명령 텍스트가 그대로 보여요.
- 후속 호출 분할은 인터뷰 문안의 cap 문장도 함께 바꿔요 — 핀 시험이 두 호출 문단을 고정해요.
- 기존 프로젝트(checks 보유)는 확인에서만 보여요 — REQ-1의 failure 절이 유지하는 방향이에요.
- 게이트는 약해지지 않아요: PASS는 계속 실제 실행의 exit 0만 뜻해요(REQ-4·REQ-5).

## Interview

- none: 방향 선택은 리더 dispatch(추천 (a), 대안 (b))와 카드 본문이 정했고, 사용자의 최종 선택은 승인 질문으로 올라가요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 방향 (a) 채택 — NeXT-Flow 후속 질문에서 사람이 확인한 최소 checks를 프로필에 선언; (b) 기각 | SPEC-20261125-check-affected-non-rust의 비목표(명령 추측 금지·사람 확인 명령만 실행)와 게이트 의미 유지; (b)는 그 SPEC의 AC-8을 뒤집고 노트 판독기를 새로 만들어야 해요 | (b) 쪽으로 방향을 바꾸는 개정 |
| D-2 | 제안 항목은 `{"id": "diff-check", "command": "git diff --check"}` 한 개 | declared는 상위 폴더 `sh -c` 실행이라 범위 인자를 못 받아(check affected 자신의 argv 재사용 불가); diff-check는 새 프로젝트 최소 점검으로 카드 본문이 예시 | 다른 최소 명령이나 항목 수로 바꾸는 개정 |
| D-3 | 후속 질문 호출을 둘로 나눠 cap(≤3)을 유지 | interview.md의 cap 문언 유지; 새 행은 두 번째 호출에 합류 | cap 자체를 고쳐 한 호출로 모으는 개정(별도 승인) |
| D-4 | 레인 프로필 전달 격은 docs/later.md 한 줄(이 SPEC 밖) | 리더 dispatch(C-710류 같은 종류) | 도구나 문서 경로로 승격하는 개정 |
