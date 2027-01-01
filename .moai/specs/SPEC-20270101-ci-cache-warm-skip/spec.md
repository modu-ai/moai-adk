---
id: SPEC-20270101-ci-cache-warm-skip
title: "cache-warm은 캐시가 정확히 적중하면 컴파일하지 않아요"
status: approved
revision: 2
created: 2027-01-01
approval: {by: user, at: 2027-01-01, basis: "2027-01-01 사용자 선택, 리더 채팅", digest: "sha256:499f232ebe75bd2c7cbc98ce26a2343d5a9de04f01cc2199152c26a0155fee84"}
---

# cache-warm은 캐시가 정확히 적중하면 컴파일하지 않아요

## Intent

사용자 승인(2027-01-01 21:32 KST, CI 개선 승인 기록)의 범위에서, 남는 것이 없는 컴파일을 없애요. `cache-warm.yml`은 매일 세 OS에서 `cargo build`·`cargo test --no-run`·`cargo clippy`를 돌리지만, 캐시 키가 정확히 같으면 캐시 액션은 저장을 건너뛰어요. `main` 범위 항목 3개는 2026-12-17에 만들어진 뒤 그대로예요. run 53056313295(2026-12-31 23:35Z)는 job 합 1,998초를 쓰고 `Cache up-to-date`로 끝났어요. 2026-12-18부터 2027-01-01까지 19회에 624 runner-min이에요.

## Docs

none: CI 내부 변경이에요. 제품 명령, 설치 절차, 릴리스 산출물은 바뀌지 않아요. 실행 요약에 “정확히 적중해서 컴파일을 건너뜀” 한 줄이 생겨요.

## Non-goals

- 트리거(예약·수동·push)와 캐시 키를 바꾸는 것.
- macOS job을 없애는 것: `SPEC-20261217-ci-speed` REQ-9는 측정(9분36초 → 8분12초)으로 유지 판정을 받았어요.
- 복원하는 워크플로(`candidate*.yml`, `land-gate-linux.yml`, `release*.yml`)를 바꾸는 것.
- 어떤 검사를 줄이는 것: `cache-warm`의 결과를 읽는 관문은 없어요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line.
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason".
-->
- REQ-1: When the `Dependency cache` step of a `cache-warm.yml` compile job reports an exact hit (`cache-hit` is `true`), that job shall skip its `Build moai`, `Build test binaries` and `Clippy` steps.
- REQ-2 (REQ-1): IF the step reports anything else (a miss, a restore by the prefix key, an error or an empty output), THEN the job shall run the three steps and let the cache action save as it does today.
- REQ-3: The jobs `linux`, `windows` and `macos` shall carry the same condition, `steps.cache.outputs.cache-hit != 'true'`, on each of the three steps. · failure: none — the guard test fails when one of the nine lines is missing or differs
- REQ-4: The job summary of each compile job shall say `compile skipped: exact cache hit` when the three steps were skipped. · failure: none — the summary step runs with `if: always()` and only reports
- REQ-5: The workflow shall keep its triggers, its `ref` expression, its read-only permissions, its pinned actions, its shared key and a cache step with no save condition. · failure: none — the existing guard tests hold these

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): 세 job의 세 단계가 같은 조건을 갖고, 줄 하나를 지우거나 `== 'true'`로 뒤집으면 테스트가 실패해요 · verify: `cargo nextest run --offline --locked --test card -E 'test(cache_warm_)'`
- AC-2 (REQ-4): 요약 단계가 건너뜀 문구를 갖고 있고, 지우면 테스트가 실패해요 · verify: `cargo nextest run --offline --locked --test card -E 'test(cache_warm_)'`
- AC-3 (REQ-5): 기존 워크플로 규칙 테스트가 통과해요 · verify: `cargo nextest run --offline --locked --test card -E 'test(github_workflow_rules) or test(release_ci_v4) or test(triggers_)'`
- AC-4 (REQ-1): 정확 적중한 첫 실행(`warm/<name>` push, 그리고 `main`에 올라간 뒤의 예약 실행)에서 세 job의 세 단계가 `skipped`이고 각 job이 120초 안에 끝나요. run id와 job별 초를 전(53056313295: 432·703·859)과 함께 Result에 적어요 · verify: none — `gh run view <run id> --json jobs`로 읽고 run id를 Result에 남겨요
- AC-5 (REQ-2): 키가 달라 적중이 없는 실행 하나(잠금 파일이나 toolchain이 바뀐 뒤의 첫 실행, 또는 버리는 `warm/<name>` 브랜치에만 올리고 랜딩하지 않는 임시 커밋: `[package.metadata]` 한 줄을 더하거나 job `env`에 `CARGO*` 값 하나를 더해요)에서 세 단계가 돌고, 저장 로그 `... Saving cache ...`가 찍히고 `gh cache list --ref <그 실행의 ref>`에 그 키의 항목이 보여요 · verify: none — run id와 로그 줄을 Result에 남겨요
- AC-6 (REQ-5): 변경 뒤의 랜딩 게이트 한 번이 여전히 `full match: true`로 복원해요 · verify: none — run id와 로그 줄을 Result에 남겨요

## Scope

- write: `.github/workflows/cache-warm.yml`
- write: `tests/card/github_workflow_rules.rs`
- write: `.moai/specs/SPEC-20270101-ci-cache-warm-skip/spec.md`
- read-only: `.github/workflows/land-gate-linux.yml`
- read-only: `.github/workflows/candidate-target.yml`
- forbidden: every other file under `.github/`
- forbidden: `Cargo.toml`, `Cargo.lock`, `src/`, `tools/`, `skills/`, `docs-site/`

## Plan

1. RED: `cache_warm_` 가드 테스트에 조건 아홉 줄과 요약 문구를 먼저 고정해 실패를 확인해요.
2. `cache-warm.yml`에 `if:` 아홉 줄과 요약 문구를 더해요. `actionlint`를 돌려요.
3. `warm/<name>`을 push해 건너뜀(AC-4)을 먼저 보고, 같은 브랜치에 키를 바꾸는 임시 커밋(랜딩하지 않아요)을 push해 AC-5를 봐요.
4. 랜딩 뒤 AC-6을 보고, 릴리스로 `main`에 올라간 뒤 예약 실행의 시간을 재요.

## Risks

- 매일 NeXT를 세 OS에서 컴파일해 보던 부수 신호가 없어져요. 이 결과를 읽는 관문과 명령은 없어요(`src`에서 `cache-warm`을 읽는 곳은 테스트 목록 하나, `src/card/submit.rs:1267`).
- 항목이 지워지는 것: 7일 동안 읽히지 않으면 지워져요. 복원도 읽기이고, 랜딩 게이트와 카드 체크가 매일 읽어요. 지워지면 다음 실행이 미스라서 다시 컴파일해 저장해요.
- 예약 실행은 `main`의 파일을 써요. 릴리스가 `main`에 합쳐지기 전에는 효과가 없어요.
- `.github/`는 tier 2 바닥 경로라 독립 리뷰가 필요해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | job과 예약은 남기고 컴파일 단계만 건너뛰어요. | 키가 정확히 같으면 `save.ts`가 저장하지 않아 컴파일 산출물이 남지 않아요(`Swatinem/rust-cache` `d1527c8f67`, `src/restore.ts`·`src/save.ts`, 2027-01-01 21:54 KST에 읽음, sha256 `d96cec28…`·`0dfac139…`). 예약을 없애면 잠금 파일이 바뀐 뒤 캐시가 갱신되지 않아요. | `if:` 아홉 줄을 지워요 |
| D-2 | 조건은 `!= 'true'`예요. | 액션의 `cache-hit`은 키가 완전히 같을 때만 `true`이고 미스·부분 복원·오류는 `false`예요(`src/restore.ts`의 `setCacheHitOutput`). 값이 없거나 이상하면 컴파일하는 쪽이 안전해요. | 조건을 바꿔요 |
| D-3 | `SPEC-20261214-ci-build-cache` REQ-4와 `SPEC-20261217-ci-speed` REQ-3의 “컴파일한다”를 “적중하지 않으면 컴파일한다”로 좁혀요. | 두 요구의 목적은 캐시를 채우는 것이고, 적중한 실행은 채우지 않아요. 키에는 워크스페이스 `Cargo.toml`·`Cargo.lock`·toolchain 파일·`CARGO*`·`RUST*`·`CC*` 환경이 들어가요(`src/config.ts`, sha256 `69ec5531…`). 그중 하나가 바뀌면 키가 달라져 컴파일해요. | D-1의 Undo와 같아요 |

## Interview

- none: 레인은 사용자에게 직접 묻지 않았어요. 범위는 2027-01-01 CI 개선 승인과 리더의 카드 지시에서 왔고, 사용자의 선택은 리더 채팅에서 받은 revision 2 승인이에요(노트 16340, 16342).
