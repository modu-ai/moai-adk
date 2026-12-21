---
id: SPEC-20261210-card-check-actions
title: "카드 검사를 GitHub Actions로 돌리기: candidate/** 푸시 → Linux 카드 검사 → 로컬 수신증 모양의 결과"
status: approved
revision: 1
created: 2026-12-10
branch: spec/card-check-actions-20261210
approval: {by: user, at: 2026-12-10, basis: "리더의 USER-DECISION 노트 14307(결정 로그 206행): 권한 변경이라 사용자가 리더 채팅에서 직접 승인(2026-12-10 21:07 KST)하고 사용자 결정 199이 함께 근거예요. 승인 digest는 리더가 워크트리 c960-actions-card-check의 head 75bae864dc45fa7e76bf75f5428bca2e9502fd74 spec.md로 `moai spec show`를 돌려 읽은 값이고, 작성 레인이 같은 head에서 같은 값을 다시 읽어 이 블록으로 옮겨 적었어요.", digest: "sha256:3ba53f803a23b2cc186c214f58acf0b06c01e34396e432d6fa235ca822bf3c0e"}
---

# 카드 검사를 GitHub Actions로 돌리기: candidate/** 푸시 → Linux 카드 검사 → 로컬 수신증 모양의 결과

## Intent

사용자 결정 199(2026-12-10 17:2x KST): "슬롯 개수를 더 늘리거나 효율적으로 사용할 수가 없나? 병목 대기가 너무 많다" → "카드 검사를 Actions로". 리더 측정(17:22 KST): heavy slot 최대 5개 중 3개만 실행, 나머지는 부하 기준(max_load_pct 250 = 부하 40)에 막혀 799~876초 대기. 병목은 슬롯 수가 아니라 Mac 한 대의 CPU예요. 저장소는 공개(modu-ai/moai-adk)라 표준 러너는 무료예요.

이 SPEC은 카드 검사(`moai check affected --card`)를 GitHub Actions의 Linux 러너로 옮기고, 레인이 그 결과를 로컬 수신증과 같은 모양으로 받아 다시 쓰게 해요. 검사의 성질(카드 세트, 게이트 완화 금지, 증거 없는 PASS 없음)은 그대로예요.

### Sources

- `.github/workflows/candidate-target.yml`(workflow_call, 2026-12-10에 이 워크트리에서 읽음): 입력 sha·target·runner·timeout·nextest_asset·nextest_sha256, 단일 job `check`(runs-on: `${{ inputs.runner }}`), "Check set" 단계가 `LOCAL_CHECK_MODE=in-place … bash tools/local_check.sh`를 돌려요(C-924가 setup-python을 뺀 뒤). 요약(summary)과 `GITHUB_STEP_SUMMARY` 표를 남겨요.
- 리더 지시(msg_de8ee9990541, 2026-12-10): 레인 푸시는 candidate/** 한 가지, 실패·불통이면 지금처럼 로컬 check affected로 돌아감, 결과는 로컬 수신증 모양(selection=card, runner=actions-linux), READY 노트·land-batch 수신증 재사용(C-956)이 그대로 읽어요.
- 결정 199의 근거 수치: heavy slot 최대 5개 중 3개만 실행, 나머지 799~876초 대기, 부하 74~180/16코어, sccache 적중 94%.
- 푸시 권한의 현재 상태: `src/hook_guards.rs`의 훅이 레인 푸시를 전부 막아요(CLAUDE.md Flow 5: "A lane only commits: no push") — 이 SPEC이 candidate/** 예외를 더해요.
- 수신증 소비자: `moai card submit`과 `moai card land-batch`가 `target/check-affected-<head12>/summary.txt`의 요약 줄을 읽어요(C-956이 재사용을 만들었어요).

## Docs

- 사용자가 읽는 텍스트: CLAUDE.md의 Flow(레인 푸시 규칙), `skills/moai/references/flows/next-flow.md`의 검사 단계 설명, `/moai project`의 질문 문장(REQ-8), `moai card ci-check`의 도움말 문구. 모두 결정 199과 같아져요.

## Non-goals

- 리뷰·랜딩의 변화는 없어요: 감사(audit)는 그대로 사람이 아닌 세션이 head를 읽고, 랜딩은 리더가 compare-and-swap으로 해요. Actions 수신증은 랜딩 게이트가 읽는 증거일 뿐이에요.
- candidate/** 푸시는 HEAD 커밋 하나를 게시하는 것뿐이에요 — NeXT·release/**·v4·main 푸시와 force-push는 그대로 거절이고, 보호 훅과 규칙은 완화되지 않아요.
- Mac의 heavy slot 제거는 아니에요: 로컬 heavy slot과 `moai heavy-slot-acquire`는 그대로고(로컬 검사가 필요한 곳과 Actions가 닿지 않는 곳이 쓰는 길), 이 SPEC은 카드 검사의 기본 장소를 설정으로 바꿀 뿐이에요.
- 사용자 프로젝트의 기본은 로컬 검사예요(REQ-7) — 설정을 바꾼 프로젝트만 Actions로 돌아요.

## Requirements

- REQ-1: IF a branch whose name starts with `candidate/` is pushed, THEN a new workflow (`.github/workflows/candidate.yml`) shall run the card check on a standard Linux runner: it calls `candidate-target.yml` (workflow_call) with the pushed commit as `sha` and `runner: ubuntu-24.04`, runs `moai check affected --card <base>..<head>`, uploads the summary and every step log as workflow artifacts, and reports the run's conclusion on the pushed commit as a check run.
- REQ-2: IF a lane runs the new command `moai card ci-check <card> --generation <g>`, THEN it shall push its checked-out HEAD to `candidate/<card>-<head12>…` (REQ-3's permission), wait for the workflow run that handles that push, read the run's `check affected` summary and step logs, and leave them in `target/check-affected-<head12>/` in the same shape the local receipt has — the same `summary.txt` line (`selection=card`, `result=PASS|FAIL`), with the runner named `actions-linux` in the line, so `card submit` and `card land-batch` read it unchanged.
- REQ-3: IF a lane session pushes a branch, THEN the push guard (`src/hook_guards.rs`) shall allow only branch names under `candidate/**`, keeping every other branch (`NeXT`, `release/**`, `v4`, `main`, force-push and deletion) refused as today; CLAUDE.md's "A lane only commits: no push" gains the `candidate/**` exception in the same words.
- REQ-4: IF the workflow run ends (pass or fail), THEN the `ci-check` command shall delete the pushed `candidate/**` branch; a branch the run never picked up is deleted too when the command stops waiting.
- REQ-5: IF the Actions run fails, is unreachable, or the workflow file is absent from the pushed commit's tree, THEN the `ci-check` command shall say so and fall back to the local `moai check affected --card`, with no PASS recorded without a receipt from either path.
- REQ-6: IF the flow documents the card check, THEN CLAUDE.md and `skills/moai/references/flows/next-flow.md` shall match decision 199 (the card check runs on GitHub Actions' Linux runner for this repository's lanes, the local check is the fallback and the non-Actions default).
- REQ-7: IF the product installs into a user project, THEN the default shall stay the local card check (the Actions card check only when the project's `.moai/project.yaml` opts in — a `work_flow.card_check: actions` setting the `/moai project` interview writes; a project without the setting behaves as today).
- REQ-8: IF `/moai project` runs in a project that has a GitHub remote and a logged-in `gh`, THEN it may ask once, in plain words, whether the card checks should run on Actions (a public repository's standard runners are free; a private one costs minutes) and write that setting; it shall not ask when there is no remote, no `gh` login, or the user already chose.

## Acceptance

- AC-1 (REQ-1): a real push of one branch under `candidate/**` starts the workflow, the run id and its conclusion are in the card note · verify: the note quotes the run id, the check-run name and the run's result
- AC-2 (REQ-2): the command leaves the receipt in `target/check-affected-<head12>/` in the local shape and `card submit` accepts it · verify: the READY note quotes the receipt summary line with `runner=actions-linux` (or the fallback's local line) and `result=PASS`
- AC-3 (REQ-3): the guard's tests cover the allowed form and the refusals · verify: `cargo nextest run --test <guard target>` passes with the new guard-mutant lines quoted in the READY note
- AC-4 (REQ-4): after a finished run the pushed branch is gone · verify: `git ls-remote --heads origin 'candidate/*'` names no branch of this card, recorded in the note
- AC-5 (REQ-5, REQ-7): the fallback and the opt-in are fixed by tests · verify: the chosen test target passes, quoted in the READY note
- AC-6 (REQ-6, REQ-8): the text tests and the interview · verify: the text-scan tests pass and the READY note quotes what changed

## Scope

- write: `.moai/specs/SPEC-20261210-card-check-actions/**`, `.github/workflows/candidate.yml`, `.github/workflows/candidate-target.yml`, `src/card/**`, `src/main.rs`, `src/hook_guards.rs`, `src/hook_engine.rs`, `src/profile.rs` (the `card_check` key, through a line lease), `skills/moai/references/source-manifest.json` (the sha256 of the edited reference), `CLAUDE.md`, `skills/moai/references/flows/next-flow.md`, `tests/workflow_ci_steps.rs`, `tests/**` (the tests of the new command, the guard and the project interview)
- read-only: `.moai/project.yaml`의 스키마 문서, `src/profile.rs`(work_flow 읽는 곳의 참조), GitHub Actions 문서
- forbidden: NeXT·release/**·v4·main의 푸시 허용, 보호 훅의 완화, 증거 없는 PASS, 게이트 완화, 이 카드 범위 밖 파일

## Plan

1. (이 슬라이스) SPEC 초안을 커밋하고 approval digest를 `LANE-BLOCKED kind=decision` 노트로 보내요 — 리더가 결정 131·199로 승인하면 구현을 시작해요.
2. PLAN에서 `src/hook_guards.rs`의 푸시 가드 구조와 `moai card land-batch`의 수신증 재사용(C-956) 형태를 읽어 REQ-2·REQ-3의 정확한 자리를 정해요.
3. 구현을 조각으로 진행해요: 명령(`moai card ci-check`) → 워크플로(candidate.yml) → 푸시 가드·CLAUDE.md·next-flow.md 문서 → `/moai project` 질문(REQ-7·REQ-8).
4. `cargo fmt --all`, `moai check affected --card`(첫 실측은 로컬 — REQ-5의 폴백이 그것이에요), 실제 푸시 한 번으로 REQ-1을 실측하고, `card submit`으로 READY를 냅니다.

## Risks

- workflow_dispatch 없이 candidate/** 푸시만 트리거라면, 브랜치 삭제 명령이 run을 기다리는 동안 GitHub 쪽에 run이 없을 때(이벤트 유실, 리포 규칙) 명령이 기다리지 않도록 타임아웃과 폴백(REQ-5)을 함께 두어요.
- `check run` 상태는 push 이벤트에서만 만들 수 있어요 — 명령이 상태를 읽는 것(gh api)은 이벤트 뒤라서, run이 안 떴을 때의 대기·폴백이 REQ-5와 한 짝이에요.
- 푸시 권한의 완화는 tier 2의 위험 항목이에요 — 가드 테스트의 mutant 줄(REQ-3의 guard-mutant)과 CLAUDE.md 문장이 함께 바뀌는지가 AC-3이 고정해요.
- 겹침: src/card·CLAUDE.md·next-flow.md·hook_guards·main.rs가 C-931·C-953·C-956·C-959·C-962·C-963과 겹쳐요 — 랜딩 순서와 조인은 리더 몫이고, 이 카드는 겹치는 파일을 겹친 카드가 이미 바꾼 뒤의 모양에서 재판정해요.

## Interview

- Q1: 이 SPEC의 승인 절차는? → A: (리더 지시 msg_de8ee9990541, 결정 131·199 근거) rev 1 초안 커밋 뒤 approval digest를 `LANE-BLOCKED kind=decision` 노트로 보내면 리더가 그 라운드 안에 승인해요. 구현은 승인 통지 뒤에 시작해요.
- Q2: 증거 없는 PASS를 만들 여지가 있나요? → A: 없어요 — REQ-5가 폴백을 증거와 한 짝으로 묶고, 수신증 줄은 어느 경로에서 왔는지(runner 필드)를 남겨요.

## Decisions

- D-1: base는 브랜치 이름이 실어요 — `ci-check`가 `candidate/<card>-<head12>-from-<base12>`로 푸시하고 워크플로가 이름에서 base와 head를 읽어 `moai check affected --card <base>..<head>`를 만들어요. 커밋 메시지 대신 이름이 근거예요(푸시 전 커밋을 다시 쓰지 않으려는 이유).
- D-2: 수신증은 Actions의 것을 그대로 로컬 모양으로 남겨요 — summary 줄에 `runner=actions-linux` 필드가 더해지고(로컬 줄에는 없음), 그 외 필드와 소비자(submit·land-batch)는 무변경이에요. 수신증 재사용(C-956)의 규칙도 그대로 적용돼요.
- D-3: 푸시는 HEAD 하나만, 이름은 카드당 하나예요 — `candidate/<card>-<head12>-from-<base12>`의 이름이 이미 있으면 명령은 그 run을 기다리고, 없을 때만 푸시해요.
- D-4: Mac에서 남는 것은 개발자의 사전 확인일 뿐이고 수신증이 아니에요 — 카드 검사의 증거는 Actions 수신증이거나(REQ-2), 폴백의 로컬 수신증(REQ-5)이거나, 설정이 local일 때의 로컬 수신증(REQ-7)이에요.
- D-5: 설정 키는 `.moai/project.yaml`의 `work_flow.card_check: local|actions`예요 — 기본 local, 값이 다른 것은 `/moai project`와 `moai work-flow-plan`이 거절 이유를 남겨요.
- D-6: candidate/** 푸시의 예외는 레인 세션에만 열어요 — 세션 등록부의 lane 모드를 근거로 하고, 리더·일반 세션의 푸시는 지금처럼 전부 거절이에요.

## Result

슬라이스 1~3 구현 완료(커밋 099b945c2d, 247ce45c4d, f009cbc110, 보강 ac40de90f8). 기준 8(`/moai project` 질문)은 결정 200으로 C-961에 이관해요.

- REQ-1: `.github/workflows/candidate.yml`(`candidate card check`, Linux 24.04, `candidate/**` push만, 범위는 브랜치 이름에서 읽고 head·조상 관계를 확인, `check affected --card`, 수신증을 artifact `card-check`로 남김). 실측 run 48577420036이 푸시로 시작해 같은 shape의 수신증(`runner=actions-linux`)을 만들었어요. 그 run은 새 테스트 파일의 가드 없는 git 호출을 `ac_command_lint`로 잡아 FAIL이었고, 고친 뒤 다시 돌린 run은 카드 노트에 적어요.
- REQ-2: `moai card ci-check <card> --generation <g> [--timeout] [--base]`(`src/card/ci_check.rs`): 레인 세션·카드 보유(generation)·`card_check` 설정을 순서대로 확인한 뒤 `candidate/<card>-<head12>-from-<base12>`로 푸시, 해당 run을 기다려 요약을 `target/check-affected-<head12>/summary.txt`(`runner=actions-linux`가 `result=` 앞)로 받아요. `card submit`·`land-batch`는 코드 변경 없이 그 파일을 읽어요(D-2).
- REQ-3: `src/hook_guards.rs`의 `lane_push_guard`(훅 `tool_preflight_deny`에서 호출): 레지스트리가 live `agent` 항목으로 가진 세션은 `git push origin <ref>:candidate/<name>`만 허용하고 강제·삭제·태그·다른 원격·glob·허용 목록 밖 옵션·`GIT_CONFIG*`·`GIT_DIR` 줄을 거절해요. 레인이 아닌 세션은 판정하지 않아요. 프로젝트·레지스트리를 읽지 못하면 레인으로 판정(fail-closed). guard-mutant 10건 모두 exit 100(`target/c960/mutants.txt`).
- REQ-4: run이 끝나거나 대기가 멈추면 푸시한 브랜치를 지워요. 실측 뒤 `git ls-remote --heads origin 'candidate/*'`가 비어 있어요.
- REQ-5: 워크플로 파일이 푸시한 트리에 없거나 run이 없거나 수신증이 쓸 수 없거나 GitHub에 닿지 않거나 시간이 넘으면 이유를 말하고 로컬 `check affected --card`로 폴백해요(세션 id 제거). PASS는 수신증이 있을 때만 나가요.
- REQ-6: CLAUDE.md Flow 5·Verify와 `next-flow.md`가 결정 199와 같게 바뀌었고 `source-manifest.json`의 sha256도 맞췄어요(텍스트 테스트 `repo_claude_md`).
- REQ-7: `work_flow.card_check: local|actions`(기본 local)를 `src/profile.rs`가 검증해요. 이 저장소의 `.moai/project.yaml`에는 설치된 구버전이 알 수 없는 키로 프로필을 거절하므로, 새 moai 설치 뒤 한 줄로 켜요(리더 소관). 후속 카드 C-1157: 레인의 candidate/** 푸시 예외도 이 설정을 따라요 — `lane_push_guard`가 `card_check_setting`(`src/card/ci_check.rs`)을 읽어, `actions`가 아닌 프로젝트(키 없음·`local`·프로필 없음)는 레인의 candidate/** 푸시도 이유와 함께 거절하고(`LANE_PUSH_LOCAL`), `actions`는 그대로 허용해요. 다른 푸시의 거절과 레인이 아닌 세션 판정은 무변경이에요. 테스트: `tests/hook_lane_push_cli.rs` `a_lane_candidate_push_is_allowed_only_when_card_check_is_actions`(실제 훅 실행, 세 경우)와 `src/hook_guards.rs` `lane_candidate_push_needs_the_actions_setting`. guard-mutant 2건 exit 101.
- REQ-8: `/moai project` 질문 행(`skills/moai/references/internal/interview.md` Card check on Actions)과 호출 지점(`skills/moai/workflows/project.md`)이 SPEC-20261218-project-team-mode로 들어와 있고 `tests/project_team_mode.rs` `interview_lists_actions_row`가 고정해요.

AC 결과:

- AC-1: met — 실제 푸시 세 번의 run 48577420036, 48583855692, 48593161832가 candidate.yml을 시작해 카드 검사를 돌렸어요(C-960 READY 보충 노트 14392).
- AC-2: met — `build_receipt`가 `runner=actions-linux` 수신증을 `target/check-affected-<head12>/summary.txt`에 쓰고 `card submit`이 읽어요(`tests/card/card_ci_check_cli.rs`).
- AC-3: met — `tests/hook_lane_push_cli.rs` 4건이 통과했고(exit 0) guard-mutant 2건이 exit 101이에요(`target/c1157/mutants.txt`). 앞선 10건은 C-960 READY 노트에 있어요.
- AC-4: met — 실행 뒤 `git ls-remote --heads origin 'candidate/*'`가 비었어요(C-960 노트 14392).
- AC-5: met — 폴백은 `fallback_from_actions` 계열 테스트가, 옵트인은 `a_project_whose_card_check_is_not_actions_refuses_the_command`와 `lane_candidate_push_needs_the_actions_setting`·`a_lane_candidate_push_is_allowed_only_when_card_check_is_actions`가 고정해요.
- AC-6: met — `repo_claude_md`·`next_flow_skill_scan` 텍스트 테스트와 `interview_lists_actions_row`가 통과해요(C-960 READY 노트 14391).

남은 위험: git alias나 `git config`로 원격을 바꾸는 우회는 클라이언트 훅으로 완전히 막을 수 없어요. 근본 해결은 원격 쪽 규칙(브랜치 보호·rulesets)이에요.
