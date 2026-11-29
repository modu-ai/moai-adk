---
id: SPEC-20261128-run-check-recipe
title: "A project that names how to run its app gets a verify skill and VERIFY runs that check"
status: approved
revision: 1
created: 2026-11-28
approval:
  by: user
  at: 2026-11-29
  basis: "사용자가 리더 대화의 질문에서 고른 답(리더의 카드 노트 11243): \"tier 2로 SPEC 승인 (추천)\", 대상 SPEC-20261128-run-check-recipe, 삭제 계획 포함. 레인 moai-adk-agent-hana 가 리더 요청으로 그 노트를 옮겨 적었어요"
  digest: "sha256:b5c59202a2275b3c73cc6750b1b2bbc681972f390ecf386070460f37c3cd1468"
---

# A project that names how to run its app gets a verify skill and VERIFY runs that check

## Intent

`/moai project` 인터뷰는 테스트와 빌드 명령은 묻지만 "앱을 띄우고 조작해서 되는지 어떻게 확인하나요?"는 묻지 않아요(`interview.md` 의 `test_command`, `build_command` 줄뿐이에요). 그래서 생성되는 프로젝트 스킬에는 실행 확인이 없고, VERIFY 는 테스트와 빌드가 통과해도 앱을 한 번도 돌려 보지 않은 채 끝날 수 있어요. 이 SPEC 은 사용자 프로젝트 하나가 자기 실행 확인(스모크·E2E 명령, 또는 띄우는 방법과 볼 것)을 한 번 답하면, 그 답이 프로젝트 스킬 `prj-verify` 의 본문이 되고 VERIFY 가 test·build 뒤에 그 확인을 `run` 종류로 돌리게 해요. 답이 없으면 스킬도 없고 VERIFY 는 `not_run` 을 내요. 이 일은 2026-11-20 리더 대화에서 사용자가 "열 장을 모두 만든다"고 정한 verify wave 2 의 아홉째 장(이 SPEC 의 카드)이고, 그중 제품 기능으로 나가는 유일한 장이에요.

## Interview

- Q1: 무엇을 만들까요? → A: 그 카드 본문의 설계 네 가지예요(사용자 결정 2026-11-20, 원 설계 세션 moai-adk-ce, 읽은 글: claude.dev "How the Claude Code team thinks about verification"과 HN 50529612). 읽기 기록은 카드 본문에 있고 이 SPEC 은 그 내용을 다시 읽어 고치지 않았어요(not_run: 원문 재독).
- Q2: Codex 경로는요? → A: 빼요. Codex 는 2026-11-21 에 물러났어요(`SPEC-20261121-remove-codex-support`). 카드 본문의 "Claude 와 Codex 경로 둘 다"는 낡은 문장이고 Claude 경로만 해요(리더 지시 2026-11-28).
- Q3: 지금 코드는 어디에 있나요? → A: 이 tip(`b662181ea9`)에서 읽었어요: `src/generation.rs` 의 `render_project_skill` 은 `test_command`, `build_command`, `review_blocks`, `protected` 네 답만 쓰고(`source: default` 인 답은 쓰지 않아요), `done` 은 쓰지 않아요. `src/project_detect.rs` 의 `commands_fact` 는 build·test·lint·format 후보와 CI 파일만 알려요. `skills/moai/references/internal/quality.md` 의 종류는 format, lint, type check, test, build 예요.
- Q4: 질문은 누구 기준인가요? → A: 일반 프로젝트 기준이에요(카드 제약). moai-adk 개발 도구나 내부 낱말을 질문에 넣지 않아요. 명령(스크립트)을 먼저 권하고, 에이전트가 브라우저를 조작하는 방식은 사용자 프로젝트가 고른 브라우저가 있을 때의 대안으로만 적어요(결정적 검사 먼저).
- Q5: 스모크 단계(`tools/smoke/`)는요? → A: `tools/smoke/smoke.py` 는 Python 이고 이 저장소는 Python 을 새로 쓰거나 고치지 않아요(사용자 명령 2026-11-25). 그래서 카드 기준의 "스모크 `project` 영역에 단계 하나"는 Python 이관 카드(Python 이관 카드) 뒤로 미뤄요. 대신 같은 흐름(임시 프로젝트에 답을 넣고 계획·적용을 돌려 생성물을 읽는 것)을 Rust 시험으로 지켜요. 그래서 카드 기준 1 의 마지막 문장(스모크 단계)은 이 SPEC 이 채우지 못하고 `not_run` 으로 남겨요.

## Non-goals

- 브라우저를 에이전트가 조작하는 확인을 기본으로 권하는 일. 프로젝트가 브라우저를 골랐을 때 사용자가 자기 말로 적는 답으로만 받아요.
- Codex·OMP 경로와 `.agents/` 폴더.
- `tools/smoke/smoke.py` 를 고치는 일(Python).
- 실행 확인 명령을 도구가 직접 실행하는 일. 도구는 후보를 보여 주고 답을 기록하고 스킬 글을 쓸 뿐, 명령을 시작하지 않아요. 실행은 VERIFY 를 하는 에이전트가 프로젝트의 권한 규칙 안에서 해요.
- 프로젝트 이전(Go 상태 이동) 코드. 건드리지 않아요(이 SPEC 이 tier 2 인 것은 이전 코드가 아니라 update 의 삭제 계획 때문이에요, REQ-10).

## Requirements

- REQ-1: When detection finds a package script named `e2e`, `test:e2e`, `smoke` or `test:smoke`, or a Makefile target named `e2e` or `smoke`, the `project-detect` command shall list each as a fixed command template under `commands.run`.
- REQ-2 (REQ-1): IF the project has none of those names, THEN the `project-detect` command shall leave `commands.run` out of its output, so a project without one reads as before.
- REQ-3: The interview text shall hold one question row `run_check` that offers each detected run command first and recommended, then a typed answer that names the start command and what to look for, then "not yet", in words that name no internal tool of this repository.
- REQ-4: When the profile holds a `run_check` decision that is not `none` and not a default, the project skill body shall state that answer as one line and one closing sentence that tells the reader to record the command, its exit code and what it saw as the evidence. · failure: none — the text is only written from an answer that exists, so no step can fail
- REQ-5: When the profile holds a `done` decision that is not a default, the project skill body shall state it as one line. · failure: none — the line is only written from an answer that exists, so no step can fail
- REQ-6 (REQ-4): IF a request names the project skill `prj-verify` while the profile holds no usable `run_check` answer, THEN `generation-plan` shall refuse that request with a message that names the missing answer. · failure: the plan writes nothing
- REQ-7: When VERIFY runs in a project whose profile holds a usable `run_check` answer, the quality text shall make the run check the `run` kind after the build check and record its command, source, exit code and what was seen.
- REQ-8 (REQ-7): IF the profile holds no usable `run_check` answer, THEN the quality text shall record the `run` check as `not_run` with the reason that no run check is configured, and never as passed.
- REQ-9: The PROJECT workflow shall propose the project skill `prj-verify` only when the profile holds a usable `run_check` answer. · failure: none — without an answer the workflow proposes nothing, so no step can fail
- REQ-10: When `project-update-plan` rebuilds a recorded request whose `prj-verify` has no usable `run_check` answer, the rebuilt request shall leave that skill out, so the plan removes the unedited generated file.
- REQ-11 (REQ-10): IF the generated `prj-verify` file was edited by hand, THEN the plan shall keep it as a conflict.

## Acceptance

- AC-1 (REQ-1, REQ-2): detection lists `npm run e2e`, `make smoke` and the like for a fixture project, and a fixture without such a name keeps the exact old `commands` object · verify: `cargo test --locked --test project_detect_cli run_commands_`
- AC-2 (REQ-3, REQ-9): the interview text has the `run_check` row with the three answers and no internal word, and the PROJECT workflow proposes `prj-verify` only on an answer · verify: `cargo test --locked --test versioning_release_texts the_run_check_row_`
- AC-3 (REQ-4, REQ-5): the generated `prj-verify` body of the detected answer and of the typed answer equal their expected text, each with the closing evidence sentence, and a changed `done` answer is written · verify: `cargo test --locked --test project_skills_generation run_check_`
- AC-4 (REQ-6): a request for `prj-verify` with the answer `none`, with no answer and with an unanswered default is refused and nothing is written · verify: `cargo test --locked --test project_skills_generation a_verify_skill_needs_a_run_check_answer`
- AC-5 (REQ-7, REQ-8): the quality text names the `run` kind after build, the profile source and the `not_run` case · verify: `cargo test --locked --test versioning_release_texts the_run_check_row_`
- AC-6 (REQ-4): the `project` area of the smoke harness has one step for the run check · verify: `unknown: tools/smoke/smoke.py is Python and cannot be edited here; the step waits for the Python move (Python 이관 카드). The AC-3 test reads the same generated result in a temporary project.`
- AC-7 (REQ-10, REQ-11): after the answer changes to `none` or is removed, the update's generation step is `ready` and removes the generated `prj-verify` while the other skill stays; an edited file is a conflict and keeps its bytes · verify: `cargo test --locked --test generation_request_record verify_skill`

## Scope

- write: `.moai/specs/SPEC-20261128-run-check-recipe/**`
- write: `skills/moai/references/internal/interview.md`, `skills/moai/references/internal/quality.md`, `skills/moai/workflows/project.md`, `src/generation.rs`, `src/project_detect.rs`, `src/project_update.rs` (the rebuilt request only)
- write (tests): `tests/project_detect_cli.rs`, `tests/project_skills_generation.rs`, `tests/versioning_release_texts.rs`, `tests/generation_request_record.rs`, `tests/agent_defs_package.rs` (the interview id list), `tests/fixtures/home_isolation/binary_without_home.txt` (one line leaves)
- write (shared file, by `moai card line-lease`, one line): `skills/moai/references/source-manifest.json` (the hashes of the changed skill files)
- read-only: `CLAUDE.md`, `tools/smoke/**`
- forbidden: Python, the real HOME, any push, tag or release, `src/generation.rs` apply paths (only the renderer and the plan check change), the project-move code

## Plan

1. 시험 먼저(RED): `project_detect_cli.rs` 의 `run_commands_` 시험, `project_skills_generation.rs` 의 `run_check_` 시험과 거절 시험, 글 시험 하나.
2. `project_detect.rs`: `commands.run` 후보(스크립트 이름 네 개, Makefile 목표 둘), 비면 키를 빼요.
3. `generation.rs`: `run_check` 와 `done` 을 본문 줄에 더하고, `run_check` 답이 있으면 증거 문장을 닫음 줄로 쓰고, `prj-verify` 요청은 쓸 수 있는 답이 없으면 거절해요.
4. 스킬 글: `interview.md` 의 `run_check` 줄과 `Defaults` 의 `done` 설명, `quality.md` 의 `run` 종류, `project.md` 의 확인 표 한 줄과 하네스 제안 한 문장.
5. 생성 결과의 고정물 두 개(답이 감지된 명령일 때와 사용자가 적은 글일 때)는 시험 안의 문자열로 두어 새 파일과 스캔 표 줄을 만들지 않아요. `moai check fix` 로 매니페스트 해시를 줄 리스 아래에서 고쳐요. `moai check affected --card` 를 한 번 돌려 영수증을 남겨요.

## Risks

- `project.md` 는 다른 레인의 카드도 만져요(7단계). 이 SPEC 은 3단계 확인 표 한 줄과 6단계 하네스 제안 한 문장만 고쳐서 줄이 겹치지 않아요. 같은 줄을 만지면 PAIR-NOTE 로 알려요.
- `commands.run` 후보는 이름이 같을 뿐이라 `e2e` 스크립트가 서버를 띄우거나 네트워크를 쓸 수 있어요. 도구는 후보를 보여 주기만 하고 사용자가 고르며 실행은 VERIFY 에이전트가 프로젝트의 권한 규칙 안에서 해요.
- `prj-verify` 거절은 계획 단계의 새 거절이에요. 이름이 `prj-verify` 인 요청에만 걸리고 다른 프로젝트 스킬에는 걸리지 않아요. 잘못 걸리면 요청에서 그 스킬을 빼면 돼요.
- `done` 답이 `default` 인 동안은 본문에 쓰이지 않아요(기존 규칙 그대로). 기본값을 바꾼 프로젝트만 줄이 생겨요.
- 스모크 단계는 미뤄요(Q5). 그 부분 기준은 `unknown` 이라 이 SPEC 은 카드 기준 1 을 모두 채우지 못해요; 카드는 `--keep-open` 으로 두는 것이 맞아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | Claude 경로만 만든다 | Codex 는 2026-11-21 에 물러났어요(`SPEC-20261121-remove-codex-support`), 리더 지시 2026-11-28 | 해당 없음 |
| D-2 | 스모크 단계는 Python 이관 뒤로 미룬다 | 사용자 명령 2026-11-25(Python 금지)와 `smoke.py` 가 Python 이라는 사실 | Python 이관 뒤에 단계를 더해요 |
| D-3 | `commands.run` 은 비면 키를 뺀다 | 기존 시험이 `commands` 전체를 같음으로 고정해요; 키를 늘리면 그 시험들을 모두 고쳐야 해요 | 항상 키를 내고 시험을 고쳐요 |
| D-4 | `prj-verify` 요청은 답이 없으면 거절한다 | 카드 기준 "답이 없으면 스킬이 없다"를 글만이 아니라 코드로 지켜요 | 거절을 빼고 글 규칙만 남겨요 |
| D-5 | 기록에서 다시 만드는 요청은 답이 없어진 `prj-verify` 를 빼고, 새 요청의 거절은 그대로 둔다 | 첫 리뷰의 막는 지적: 거절이 업데이트의 생성 단계 전체를 `blocked` 로 만들고 옛 명령을 담은 스킬을 남겼어요. 빼면 기존의 "더 요청하지 않는 파일" 규칙(손대지 않은 파일은 영수증에 남기고 지움, 손댄 파일은 충돌)이 그대로 적용돼요. 이 변경 전에 `prj-verify` 라는 이름으로 만든 스킬이 답 없이 기록돼 있으면 같은 길로 삭제가 계획돼요 | 빼기를 지우면 다시 막혀요 |

## Result

가지 `spec/run-check-recipe-20261128`, 기준 `b662181ea9`(통합 가지 끝점). 구현 커밋은 `2db716d8a7` 과 그 뒤 시험·매니페스트 고침들이고 head 는 READY 노트가 적어요. 이 SPEC 은 tier 2 예요: 답이 없어진 `prj-verify` 의 삭제를 update 가 계획해요(REQ-10). 사용자가 2026-11-29 에 삭제 계획을 포함해 승인했어요(카드 노트 11243). 첫 구현 때의 tier 1 판단은 이 수리로 바뀌었고, 새 프로세스 시작·권한·HOME 쓰기는 지금도 없어요. 첫 실행의 `check affected` 두 번이 `test_tables` 와 HOME-GUARD 로 FAIL 이어서 시험을 고쳤고(스캔 표가 읽는 경로 글자, 시험 자식 프로세스의 HOME), 마지막 PASS 는 그 실행의 다시 돌림이에요.

수리(첫 리뷰 FAIL 뒤): 답을 `none` 으로 바꾸거나 지우면 업데이트의 생성 단계가 `blocked` 가 되던 것을 고쳤어요(D-5). 생성 스킬의 닫는 문장도 `quality.md` 와 같이 "시작할 수 없으면 `blocked`" 로 맞췄어요.

- AC-1: met. `cargo test --locked --test project_detect_cli run_commands_` 통과(패키지 스크립트 `e2e`·`test:e2e`·`smoke`·`test:smoke` 와 Makefile `e2e`·`smoke` 가 `commands.run` 에 나오고, 이름이 없는 프로젝트는 옛 `commands` 객체 그대로예요).
- AC-2: met. `cargo test --locked --test versioning_release_texts the_run_check_row_` 통과, 인터뷰 줄 id 목록 시험(`agent_defs_package`)도 통과해요.
- AC-3: met. `cargo test --locked --test project_skills_generation run_check_` 통과(감지된 답과 사용자가 적은 답의 생성 본문이 기대 글과 같고 바뀐 `done` 도 써요).
- AC-4: met. `a_verify_skill_needs_a_run_check_answer` 통과(답 `none`, 답 없음, 기본값 그대로 모두 거절하고 아무것도 쓰지 않아요).
- AC-5: met. 위 AC-2 의 시험이 `quality.md` 의 `run` 종류와 `not_run` 문장을 지켜요.
- AC-6: not_run. `tools/smoke/smoke.py` 가 Python 이라 고치지 않았어요. 스모크 `project` 영역의 단계 하나는 Python 이관 뒤에 더해요(D-2).
- AC-7: met. `cargo nextest run --locked --test generation_request_record --test project_skills_generation` 37개 통과(새 두 시험은 고치기 전에 `blocked` 로 실패하는 것을 봤어요).

남은 일: 스모크 단계(AC-6), `project.md` 문장은 시험으로 지키지 않아요(스캔 표 줄이 필요해서 뺐고 `interview.md` 줄의 같은 문장이 시험으로 지켜져요). 하지 않은 것: 전체 `cargo test`(리더 몫), Windows·Linux, 원문(claude.dev 글, HN) 다시 읽기.
