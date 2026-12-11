---
id: SPEC-20261211-candidate-os-check
title: "카드 검사를 랜딩 전에 Windows·macOS 러너에서 한 번: candidate-os/** 푸시 워크플로와 card ci-check --os"
status: approved
revision: 1
created: 2026-12-11
approval:
  by: user
  at: 2026-12-11
  basis: "리더의 USER-DECISION 노트 14488(결정 로그 214행): 사용자가 리더 채팅에서 직접 '승인'을 골랐어요(2026-12-11 11:21 KST). 승인 digest는 리더가 head 92c1ef08f9692d7784cf650fdd84817779bcdd9c에서 `moai spec show`로 직접 읽은 값이에요"
  digest: "sha256:0e806540e69f09f0fc1e544b919e9cf64b628cd8e0b6d37a9228ce03bd824cd9"
---

# 카드 검사를 랜딩 전에 Windows·macOS 러너에서 한 번: candidate-os/** 푸시 워크플로와 card ci-check --os

## Intent

오늘 리뷰의 가장 큰 사각은 Windows·Linux·macOS에서 실제로 돌려 본 결과예요. 두 릴리스 실행의 Windows 실패 555~580개 중 약 36%는 그 OS에서 실행해야만 드러났고, 약 41%는 코드만 읽어도 잡을 수 있었고, 약 22%는 분류하지 못했어요. 같은 head를 랜딩 전에 한 번만 그 OS에서 돌렸다면 실패는 전부 그대로 나왔을 거예요(조사 노트 14486).

이 SPEC은 SPEC-20261210-card-check-actions가 만든 `candidate/**` 푸시 경로(Linux 카드 검사)를 Windows와 macOS까지 넓히되, 이미 있는 파일과 가드를 건드리지 않는 길을 골라요. 레인이 `candidate/os-<card>-<head12>-from-<base12>` 이름으로 푸시하면 두 번째 워크플로가 `windows-2025`와 `macos-15`에서 같은 범위의 카드 검사를 돌리고, 같은 범위를 베이스 트리에서도 돌려 "head에서만 새로 생긴 실패"를 가려요. 지금 Windows 기준선은 약 500개 빨강이라 이 비교가 없으면 레인이 남의 실패까지 떠안아요. 이 결과는 증거를 더할 뿐이고, 게이트 수신증(Linux 카드 검사의 `summary.txt`)을 대신하지 않아요.

### Sources

- 조사 노트 14486: 실패 묶음 분류, 공식 문서 확인, 권고안. 읽은 때 2026-12-11.
- GitHub 공식 문서(2026-12-11 읽음): 푸시 이벤트는 기본 브랜치에 병합되지 않은 워크플로도 돌려요. `workflow_dispatch`는 기본 브랜치에 파일이 있어야 처음 디스패치할 수 있고, 이 저장소의 `main`에는 `.github/workflows`가 없어요(관측). 공개 저장소의 표준 러너는 무료이고, macOS 동시 잡은 5개까지예요. `GITHUB_TOKEN`으로 한 푸시는 워크플로를 시작하지 않아요.
- `candidate/**` 푸시 경로: SPEC-20261210-card-check-actions의 `.github/workflows/candidate.yml`, `src/card/ci_check.rs`, `src/hook_guards.rs`의 `lane_push_guard`(허용 문자는 영문·숫자·`.`·`_`·`/`·`-`이라 `candidate/os-…` 이름이 그대로 통과해요). 2026-12-11에 브랜치 `spec/card-check-actions-20261210` head 72bc9cb77b5f에서 읽었어요. 이 SPEC은 그 브랜치가 랜딩된 뒤의 모양을 전제로 해요.
- 러너 라벨·nextest 고정값: `release.yml`과 `candidate-target.yml`(`windows-2025`, `macos-15`)이에요.

## Docs

- 사용자가 읽는 텍스트: `moai card ci-check`의 도움말 문구(`--os` 옵션), `skills/moai/references/flows/next-flow.md`의 검사 단계(언제 `--os`를 쓰는지, 결과가 게이트 수신증이 아니라는 점). CLAUDE.md는 바꾸지 않아요.

## Non-goals

- 게이트 수신증은 그대로예요: `card submit`과 `card land-batch`는 지금처럼 Linux 카드 검사의 `target/check-affected-<head12>/summary.txt`를 읽어요. OS 결과가 게이트가 되는 일은 이 SPEC 밖이고 따로 사용자 결정이 필요해요.
- 푸시 가드(`src/hook_guards.rs`), `candidate.yml`, CLAUDE.md는 바꾸지 않아요. `NeXT`·`release/**`·`v4`·`main` 푸시와 force-push는 계속 거절이에요.
- 전체 검사 세트를 OS마다 돌리지 않아요: 범위가 건드리는 카드 세트(`selection=card`)만 돌려요.
- 자동으로 푸시하지 않아요: 레인이 diff를 보고 필요할 때 고르는 선택이에요.
- Docker·VM으로 Windows를 흉내 내는 길은 대상이 아니에요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
<!-- This SPEC adds no blocking gate: an OS result never blocks a landing, so the observe-first rule has nothing to switch. -->
- REQ-1: IF a branch whose name starts with `candidate/os-` is pushed, THEN a new workflow (`.github/workflows/candidate-os.yml`) shall run the card check of the range named in the branch (`candidate/os-<card>-<head12>-from-<base12>`) on a `windows-2025` runner and on a `macos-15` runner.
- REQ-2 (REQ-1): IF the checked-out commit is not the pushed commit, or the branch name's head12 or base12 does not match, or the base is not an ancestor of the head, THEN the workflow shall stop that job with the reason and run no check.
- REQ-3: IF the workflow runs the card check of the range for an OS, THEN it shall run the same selected tests on the range's base tree on the same OS.
- REQ-4: IF both sides of an OS have finished, THEN the workflow shall write a result for that OS with the failing test ids that fail at the head and not at the base as `new`, and those that fail on both sides as `known`.
- REQ-5 (REQ-4): IF a side did not finish or its failing test ids cannot be read, THEN the workflow shall write `result=UNKNOWN` with the reason and never `PASS`.
- REQ-6: IF a lane runs `moai card ci-check <card> --generation <g> --os win|mac|all`, THEN the command shall push its checked-out HEAD to `candidate/os-<card>-<head12>-from-<base12>` and wait for the runs of the named OS workflows of that push.
- REQ-7 (REQ-6): IF a named OS run is absent, fails to start, is unreachable or exceeds the timeout, THEN the command shall say so and record `result=UNKNOWN` for that OS while the lane's local receipt flow stays unchanged.
- REQ-8: IF the command reads the result of an OS, THEN it shall write `target/check-affected-<head12>/os-<windows|macos>.txt` with the line `runner=actions-<windows|macos> new=<n> known=<n> result=PASS|FAIL|UNKNOWN` and the new test ids below it.
- REQ-9: IF the command finishes or stops waiting, THEN it shall delete the pushed `candidate/os-…` branch.
- REQ-10: IF the workflow file is edited, THEN the tests shall pin its rules: the trigger is only a push of `candidate/os-**`, no `${{ }}` inside a `run:` script, no `concurrency`, every `uses` pinned to a full commit SHA, and a read-only token.
- REQ-11: IF `skills/moai/references/flows/next-flow.md` names the card check, THEN it shall say when a lane uses `--os` (the diff touches paths, files, processes, shells, install code or CRLF) and that an OS result is evidence only, never the gate receipt.

## Acceptance

- AC-1 (REQ-1): a real push of one `candidate/os-…` branch starts the Windows and macOS jobs of the new workflow on the pushed head · verify: `gh run list --workflow=candidate-os.yml --limit 1 --json headSha,conclusion,status`
- AC-2 (REQ-2): a push whose name's head12 does not match is refused by the workflow without running a check · verify: `cargo nextest run --test workflow_ci_steps`
- AC-3 (REQ-3, REQ-4): the compare keeps `new` and `known` apart on fixture failure lists, including a test failing on both sides, on the head only and on the base only · verify: `cargo nextest run --test card -E 'test(ci_check_os)'`
- AC-4 (REQ-5, REQ-7): an unreadable side or a missing run gives `UNKNOWN`, never `PASS` · verify: `cargo nextest run --test card -E 'test(ci_check_os)'`
- AC-5 (REQ-6, REQ-8, REQ-9): the command pushes the `candidate/os-…` name, writes the two result files and deletes the branch (run against a fake `gh` and `git` transport) · verify: `cargo nextest run --test card -E 'test(card_ci_check)'`
- AC-6 (REQ-10): the workflow rules are pinned · verify: `cargo nextest run --test workflow_ci_steps`
- AC-7 (REQ-11): the flow text names the rule and the text tests pass · verify: `cargo nextest run --test repo_claude_md`
- AC-8 (REQ-1, REQ-3, REQ-4): one real Windows and one real macOS run of a known Windows-sensitive head (the head of a Windows fix card) are observed and their result lines are quoted in the READY note · verify: `gh run view <run id> --json conclusion,jobs`

## Scope

- write: `.moai/specs/SPEC-20261211-candidate-os-check/**`, `.github/workflows/candidate-os.yml`, `src/card/ci_check.rs`, `src/card/ci_check_os.rs`, `src/ops/card.rs`, `tests/workflow_ci_steps.rs`, `tests/card/card_ci_check_cli.rs`, `skills/moai/references/flows/next-flow.md`, `skills/moai/references/source-manifest.json`
- read-only: `.github/workflows/candidate.yml`, `.github/workflows/candidate-target.yml`, `.github/workflows/release.yml`, `src/hook_guards.rs`, `tools/local_check.sh`, GitHub Actions 문서
- forbidden: `src/hook_guards.rs`, `CLAUDE.md`, `.github/workflows/candidate.yml`, NeXT·release/**·v4·main 푸시 허용, 증거 없는 PASS, 게이트 완화, 이 카드 범위 밖 파일

## Plan

1. SPEC 승인 뒤, PLAN에서 `check affected --card`가 남기는 실패 테스트 id의 모양(nextest JUnit이나 단계 로그)을 읽어 REQ-4의 입력 형식을 고정해요. 이 읽기가 안 되면 REQ-3·REQ-4를 raw 실패 목록 보고로 줄이고 사용자에게 알려요.
2. 읽기 전용으로 `candidate.yml`과 `ci_check.rs`의 푸시·대기·삭제·수신증 코드(그 SPEC이 랜딩된 뒤의 모양)를 읽고 `--os` 분기가 들어갈 자리를 정해요.
3. 순서대로 구현해요: 비교 로직과 결과 줄(`src/card/ci_check_os.rs`) → 명령의 `--os` 분기 → 워크플로(`candidate-os.yml`, 행렬 `{windows-2025, macos-15} × {head, base}`와 비교 잡) → 워크플로 규칙 테스트 → `next-flow.md`.
4. `cargo fmt --all`, `moai check affected --card`, 실제 푸시로 AC-8을 실측하고 `card submit`으로 READY를 내요.

## Risks

- SPEC-20261210-card-check-actions가 먼저 랜딩되어야 해요(`ci_check.rs`·푸시 가드·이름 문법을 공유해요). 그 모양이 바뀌면 이 SPEC의 PLAN 2가 다시 읽어요.
- Windows에서 `check affected`의 fmt 단계가 exit 127로 실패하는 문제가 먼저 고쳐지지 않으면 Windows 카드 검사가 스스로 빨강이에요. 기준선과 비교하는 REQ-4가 그 경우에도 `known`으로 분리하지만, 모든 테스트가 안 돌면 `UNKNOWN`이에요.
- 베이스 트리에서 같은 선택을 돌릴 때 새 테스트는 베이스에 없어서 "베이스에서 안 돌았다"로 보여요: 이런 테스트는 `known`이 아니라 `new`로 세요.
- macOS 동시 잡은 5개까지예요. 레인이 많이 쓰면 큐 대기가 길어질 수 있어요(문서에 큐 지연 숫자는 없어요).
- `candidate/os-…` 푸시는 같은 push로 `candidate.yml`(Linux)도 시작해요(두 워크플로가 같은 푸시를 받아요). 의도된 동작이지만 Linux 실행이 하나 늘어요(공개 저장소라 무료).
- 저장소가 비공개로 바뀌면 분당 비용이 Windows 약 1.7배, macOS 약 10배(Linux 대비, 문서 요율에서 제가 계산한 값)예요. 그때 이 길을 다시 판단해요.
- 푸시는 사람 세션의 토큰으로만 워크플로를 시작해요. 워크플로 자신의 토큰이 한 푸시는 시작하지 않아요.
- `.github/workflows`와 `src/card`가 tier 2 바닥 경로예요(확인은 `moai bundle check`로). 겹침: 그 SPEC의 랜딩 순서와 조인은 리더 몫이에요.

## Interview

- Q1: 설계(`candidate/os-…` 푸시, Windows·macOS에서 head와 base 비교, 새 실패만 보고)를 승인하나요? → A: 승인(사용자가 리더 채팅에서 직접 골랐어요, 2026-12-11 11:21 KST, 결정 로그 214행).
- Q2: OS 결과를 증거로만 두고 게이트 수신증은 바꾸지 않는 점(D-3)을 그대로 두나요? → A: 그대로 둬요. 같은 승인에 포함됐어요.
- Q3: 구현은 언제 시작하나요? → A: 승인 뒤에도 카드 검사 Actions SPEC이 랜딩되기 전에는 PLAN 읽기까지만 해요(리더 지시 2026-12-11).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 이름 접두사는 `candidate/os-`로 해요: 푸시 가드의 허용 문자 안이라 가드 변경이 없고 `candidate.yml`도 그대로예요 | 조사 노트 14486, 가드의 허용 문자 확인(2026-12-11) | 새 워크플로와 `--os`를 지우면 돼요 |
| D-2 | head와 base를 행렬의 두 변으로 나란히 돌려 벽시계 시간을 늘리지 않고, 비교 잡이 둘을 뺄셈해요 | Windows 기준선이 약 500 빨강이라 비교가 없으면 새 실패를 못 가려요(노트 14486) | 비교 잡과 base 변을 지우고 raw 실패 목록만 보고해요 |
| D-3 | OS 결과는 증거일 뿐 게이트 수신증이 아니에요 | 게이트 변경은 사용자 결정 몫이고 이 SPEC은 수신증 소비자를 건드리지 않아요 | 해당 없음 |
| D-4 | 러너 라벨은 릴리스와 같은 `windows-2025`·`macos-15`로 고정해요(`macos-latest`는 지금 macOS 26이라 달라요) | 릴리스 결과와 같은 환경이어야 해요(노트 14486 §2) | 라벨 한 줄을 바꿔요 |
| D-5 | 푸시는 레인이 고르는 선택이에요(자동 아님) | 비용·큐를 레인 수에 묶지 않으려는 이유 | 해당 없음 |
