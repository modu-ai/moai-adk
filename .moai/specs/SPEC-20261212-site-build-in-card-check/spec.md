---
id: SPEC-20261212-site-build-in-card-check
title: "카드 체크가 사이트 빌드를 골라 돌린다"
status: approved
revision: 1
created: 2026-12-12
approval:
  by: user
  at: 2026-12-13
  basis: "리더의 USER-DECISION 노트 14847(결정 로그 281행): 사용자가 리더 채팅의 SPEC 재승인 질문에서 '승인'을 골랐어요(2026-12-13 02:09 KST). 승인 digest는 리더가 head fa300cc7b6에서 `moai spec show`로 직접 읽은 값이에요"
  digest: "sha256:5bb5b90f437abc5c984b835a5b7d3af43f6c41cfa0aba05d87e5a76b25dc6c51"
---

# 카드 체크가 사이트 빌드를 골라 돌린다

## Intent

한 카드에서 `docs-site/astro.config.mjs`에 변이 테스트 잔재(zh 로케일 `lang`을 `'zh-CN'`에서 `'zh'`로 바꾼 줄)가 남은 채 카드 체크가 PASS로 제출됐어요. `moai check affected`는 Rust 테스트와 린트만 고르고 사이트 빌드는 고르지 않아서, 사이트가 깨져도 체크가 PASS로 읽혀요. 그 카드는 tier 1이라 리뷰 없이 랜딩됐다면 운영 사이트(Vercel, `main`)의 빌드가 깨졌을 거예요. 같은 날 두 번째 사례예요(앞선 docs 링크 오류도 빌드로만 드러났어요). 이 SPEC은 범위가 `docs-site/`나 사이트가 복사하는 설치 스크립트를 바꾸면 카드 체크가 사이트를 호스트와 같은 방식(Node 24, `npm ci`, `npm run build`)으로 빌드해 그 결과를 수신증의 한 단계로 남기게 하고, Node가 없거나 맞지 않으면 PASS로 읽히지 않게 해요. 로컬 레인, 리더, GitHub의 카드 체크가 같은 단계를 돌려요.

## Docs

- 레인과 리더가 읽는 수신증(`summary.txt`)에 `site=<종료 코드>` 단어가 생겨요. 범위에 `docs-site/**`, `install/install.sh`, `install/install.ps1` 중 하나가 있을 때만 있어요. 예: `... clippy=0 windows_clippy=0 site=0 test=0 ... result=PASS`.
- Node 24가 없거나 다른 주 버전이면 `site`가 0이 아니고 로그(`<out>/NN-site.log`)에 이유(`site: Node is not found ...` 또는 `site: Node v22.x found, docs-site needs Node 24`)가 한 줄로 남아요. 이 경우 체크는 FAIL이에요.

## Non-goals

- 사이트 빌드를 모든 카드 체크에 넣지 않아요. 범위가 위 경로를 바꾸지 않으면 계획도 수신증도 그대로예요.
- 사이트의 링크 검사나 시각 검사 같은 빌드 밖의 확인은 이 SPEC 밖이에요.
- `release.yml`의 `docs` 모드 빌드 작업은 그대로예요(릴리스용이에요).
- Windows 호스트에서 `sh`가 없을 때의 대체 경로는 만들지 않아요: 그때는 단계가 시작하지 못해 실패로 읽혀요(PASS가 아니에요).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
<!-- This SPEC adds a check that blocks, by the leader's card and because the same class of defect reached a card check twice in one day. Observe-first: the Result records the would-block count of the first runs, and any later move away from blocking is a recorded decision. -->
- REQ-1: When the range changes a path under `docs-site/` or `install/install.sh` or `install/install.ps1`, the plan shall hold a `site` step that builds `docs-site/` with `npm ci` and `npm run build`. · failure: none — a range that changes none of them plans no such step, and a failing build is REQ-3.
- REQ-2: IF the range changes none of those paths, THEN the plan, the summary line and the receipt shall stay as they were.
- REQ-3: IF the `site` step exits non-zero, THEN the check shall fail with `site=<code>` in its summary line and `result=FAIL`.
- REQ-4: IF `node` is not found or its major version differs from the one `docs-site/package.json` `engines.node` requires, THEN the `site` step shall exit non-zero with that reason in its log, so that it reads as a failure and never as `not_run` or PASS.
- REQ-5: The `site` step shall read the required Node major from `docs-site/package.json` of the checked tree and use 24 when the file names none.
- REQ-6: The GitHub card check and land gate (`candidate.yml` and `land-gate.yml` on Linux, `candidate-os.yml` on macOS and Windows) shall install Node 24 before they run `check affected`.

## Acceptance

- AC-1 (REQ-1, REQ-2): the plan of a range that changes `docs-site/astro.config.mjs`, `install/install.sh` or `install/install.ps1` holds a heavy `site` step before `test`, and the plan of a range that changes only a `.rs` file holds none · verify: `cargo nextest run --locked --no-fail-fast -E 'test(check_affected::site)'`
- AC-2 (REQ-3, REQ-4): run with a stand-in `node` of another major, no `node` at all, a failing `npm ci` and a failing `npm run build`, the step script exits non-zero and says why; with a stand-in `node` of the required major and passing `npm`, it exits 0 and calls `npm ci` then `npm run build` in `docs-site/` · verify: `cargo nextest run --locked --no-fail-fast -E 'test(check_affected::site)'`
- AC-3 (REQ-5): the required major is read from `engines.node` (`^24` reads 24, `>=22 <25` reads 22 as its first number is the lower bound, a missing file or key reads 24) · verify: `cargo nextest run --locked --no-fail-fast -E 'test(check_affected::site)'`
- AC-4 (REQ-6): the three workflow files set up Node 24 with a pinned `actions/setup-node` before the card check step · verify: `cargo nextest run --locked --no-fail-fast --test workflow_ci_steps -E 'test(card_check_workflows_install_node)'`
- AC-5 (REQ-3): a mutant of the step that swallows the build exit code makes the AC-2 test fail · verify: the mutant line of the READY note

## Scope

- write: `.moai/specs/SPEC-20261212-site-build-in-card-check/**`, `src/check_affected.rs`, `src/check_affected/site.rs`, `src/ops/check.rs` (the one doc paragraph that lists the steps), `.github/workflows/candidate.yml`, `.github/workflows/candidate-os.yml`, `.github/workflows/land-gate.yml`, `tests/workflow_ci_steps.rs`
- read-only: `docs-site/package.json`, `docs-site/vercel.json`, `.github/workflows/release.yml`, `.github/workflows/land-gate.yml`, `.github/workflows/candidate-target.yml`
- forbidden: `docs-site/**` content, the heavy slot, the ledger and clippy steps, any gate or permission weakening, GitHub settings

## Plan

1. SPEC 승인 digest를 리더에게 보내요(승인 전에도 준비는 해요).
2. `src/check_affected/site.rs`에 `plan`(범위 판단과 단계 삽입), 단계 스크립트(Node 확인, `npm ci`, `npm run build`), `engines.node` 읽기와 단위 테스트를 만들고, `plan_steps`가 `windows::plan` 옆에서 `site::plan`을 불러요.
3. `candidate.yml`, `candidate-os.yml`, `land-gate.yml`에 고정 SHA의 `actions/setup-node`(`release.yml`과 같은 SHA, Node 24)를 카드 체크 앞에 더하고, `workflow_ci_steps.rs`에 두 파일이 그 단계를 카드 체크 앞에 갖는지 확인하는 테스트를 더해요.
4. `src/ops/check.rs`의 단계 설명에 `site`를 더해요.
5. `cargo fmt --all` 뒤 `moai check affected --card`를 돌리고, 뮤턴트(빌드 종료 코드를 삼키기)를 한 번 돌려 READY를 내요.

## Risks

- tier 2 바닥 경로(검사 선택 코드와 워크플로)라 이 SPEC의 승인과 독립 리뷰가 필요해요.
- 사이트 빌드는 네트워크(`npm ci`)와 수 분의 시간이 들어요: 범위가 그 경로를 바꿀 때만 돌아요. 슬롯 하나를 잡고(`heavy`) 돌려요.
- Node 24가 없는 레인 머신에서 `docs-site/`를 바꾸면 체크가 FAIL이에요(원하는 동작이에요: PASS로 읽히지 않아요). 이 머신들의 Node 설치는 사용자의 몫이고 이 SPEC은 설치하지 않아요.
- 모든 카드 체크가 아니라 해당 범위에서만 느려져요.

## Interview

- Q1: 카드 체크가 `docs-site/**`와 설치 스크립트 변경에서 사이트 빌드를 단계로 돌리고, 실패나 Node 없음을 PASS로 읽지 않게 하며, GitHub 카드 체크에도 같은 단계가 돌게 하는 설계를 승인하나요? → A: (승인 대기)
- Q2: Node가 없을 때 `not_run`이 아니라 실패로 하나요? → A: 카드 본문이 그렇게 정했어요(체크가 PASS로 읽히면 이번과 같은 일이 또 생겨요).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 새 단계는 `check affected`에 한 번 구현하고, 로컬과 GitHub 카드 체크는 같은 명령을 돌려 같은 단계를 받아요 | 리더의 카드 지시와 `candidate.yml`이 `moai check affected --card`를 부르는 구조 | `site.rs`와 `plan_steps` 호출 줄, 두 워크플로의 Node 단계를 지워요 |
| D-2 | Node 없음과 주 버전 불일치는 `not_run`이 아니라 0이 아닌 종료 코드로 해요 | 카드 기준 2 | 해당 없음 |
| D-3 | 단계는 `test` 앞의 heavy 단계로 둬서 긴 테스트 전에 실패해요 | 빠른 실패가 더 싸요 | 위치를 바꿔요 |

## Result

- 구현: `src/check_affected/site.rs`의 `site` 단계가 범위에서 `docs-site/**`나 설치 스크립트 변경을 보면 `test` 앞에 계획돼요. Node 주 버전은 `docs-site/package.json`의 `engines.node` 첫 숫자(없으면 24)를 읽고, Node가 없거나 주 버전이 다르면 이유를 로그에 남기며 0이 아닌 코드로 끝나요(`not_run`이나 PASS로 읽히지 않아요). 이어서 `npm ci`, `npm run build`를 `docs-site/`에서 돌려요.
- GitHub: `candidate.yml`, `candidate-os.yml`, `land-gate.yml`이 `check affected` 앞에 `actions/setup-node`(release.yml과 같은 SHA, Node 24)를 넣어요.
- 테스트: `check_affected::site` 유닛 7개, `tests/check_affected_site.rs` 통합 4개, `tests/workflow_ci_steps.rs` 워크플로 2개가 통과해요.
- 뮤턴트: 빌드 종료 코드 삼키기, 잘못된 주 버전 통과, 워크플로의 setup-node 제거를 각각 넣으니 해당 테스트가 모두 실패했어요(exit 100).
- 카드 체크: 헤드 `b2b25676ea`에서 `result=PASS`(`selection=card`, `targets=112`, 모든 단계 0).
