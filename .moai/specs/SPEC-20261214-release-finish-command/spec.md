---
id: SPEC-20261214-release-finish-command
title: "릴리스 마무리: main 머지 커밋을 통합 브랜치에 기록하고 로컬 main을 맞춰요"
status: approved
revision: 1
created: 2026-12-14
approval: {by: user, at: 2026-12-14, basis: "기본값대로 승인 (권장)", digest: "sha256:e8b40067656bd3d4447a603bfa50c03f2712ca37fac565961c9354fc85148d20"}
---

# 릴리스 마무리: main 머지 커밋을 통합 브랜치에 기록하고 로컬 main을 맞춰요

## Intent

릴리스 풀 리퀘스트가 머지되면 `origin/main`에는 통합 브랜치가 모르는 머지 커밋이 생겨요. 지금은 손으로 머지하고, 다른 세션이 리뷰하고, 배치로 랜딩해요. 사용자 결정(결정 기록 330행)에 따라 명령 하나가 세 가지를 해요. (1) `origin/main`의 트리가 릴리스 head의 트리와 같은지 확인하고, 다르면 차이를 보여주며 거절해요. (2) 그 머지 커밋을 통합 브랜치에 내용 변화가 없는 기록 머지로 남겨요. (3) 로컬 `main`을 `origin/main`과 같게 해요.

명령: `moai card release-finish --head <40 hex> --by leader`

## Docs

- `flows/landing-release`의 릴리스 뒤 기록 절을 이 명령 기준으로 다시 써요. 거절되는 경우와 그때 할 일을 적어요.
- 리더 워크플로의 land-sync 문장은 로컬 브랜치에 대한 말로 좁혀요.
- 이 SPEC은 `SPEC-20261212-release-main-sync`의 열린 질문 Q1(명령으로 자동화할지)에 대한 답이에요.

## Non-goals

- `main`에 푸시하거나 릴리스 브랜치·태그를 만들고 지우는 것.
- 트리가 다를 때 내용을 가져오는 것. 그 경우는 거절만 해요.
- `land-sync`의 규칙 변경과 `work_flow.sync_sources` 설정.
- release-audit-summary와 audit-gate의 기준점 계산 변경(Risks).
- `origin`과 `main` 이름을 설정으로 고르는 것.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line.
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason".
-->
- REQ-1: When `moai card release-finish` is called, the release-finish command shall go on only for `--by leader` from the session of the live registered leader entry.
- REQ-2 (REQ-1): IF the caller is anyone else or `--head` is not a full 40-hex commit id, THEN the release-finish command shall refuse before it reads the remote or writes anything.
- REQ-3 (REQ-1): IF the project has no NeXT-Flow integration branch or that branch is `main`, THEN the release-finish command shall refuse and name the branch it read.
- REQ-4: When the caller is accepted, the release-finish command shall read the commit that `refs/heads/main` names on the remote `origin` and fetch its objects with no credential prompt.
- REQ-5 (REQ-4): IF `origin` cannot be read or the fetch fails, THEN the release-finish command shall refuse with git's own answer and leave every local branch, every ledger row and the remote as they were.
- REQ-6: When the commit of `main` is known, the release-finish command shall accept it only when it has exactly two parents and the second parent is the commit `--head` names.
- REQ-7 (REQ-6): IF `main` has another shape, as after a squash merge or a later commit on `main`, THEN the release-finish command shall refuse and name the commit of `main`, its parents and the given head.
- REQ-8: When the parents match, the release-finish command shall require the tree of `main` to equal the tree of the release head.
- REQ-9 (REQ-8): IF the two trees differ, THEN the release-finish command shall refuse with the number of differing paths, the first 20 of them and the `git diff` command that shows the whole difference.
- REQ-10: When the two trees are equal and `main` is not inside the integration tip, the release-finish command shall make one merge commit whose tree is the tip tree, whose first parent is the tip and whose second parent is `main`.
- REQ-11 (REQ-10): IF the release head is not inside the integration tip or the three-way merge of the tip and `main` does not give the tip tree, THEN the release-finish command shall refuse and name the release head or the differing paths.
- REQ-12: When the merge commit exists, the release-finish command shall move the integration branch to it by one compare-and-swap through the intent record the protection hook accepts.
- REQ-13 (REQ-12): IF the tip moved or is drifted, the protection record cannot be read, a case variant of the branch exists or the worktree that holds the branch cannot follow, THEN the release-finish command shall refuse with the integration branch where it was.
- REQ-14: When the release-finish command moves the integration branch, the release-finish command shall write the card-less rows `card.sync_started` before the move and `card.synced` after it, naming `origin/main`, its commit, the old tip and the merge commit.
- REQ-15 (REQ-14): IF the `card.synced` row cannot be written after the move, THEN the release-finish command shall answer that the branch moved and that the same call closes the record.
- REQ-16: When `main` is already inside the integration tip, the release-finish command shall make no merge commit, close an open `card.sync_started` row of that tip and go on with the local `main`. · failure: none — 통합 브랜치는 바꾸지 않고, 행을 못 쓰면 오류로 답하며 다시 부르면 같은 단계를 해요.
- REQ-17: When the integration branch holds `main`, the release-finish command shall make `refs/heads/main` name the same commit, by creating it or by one compare-and-swap fast-forward.
- REQ-18 (REQ-17): IF `refs/heads/main` is a symbolic ref, a case variant of it exists, it holds a commit that `origin/main` lacks or a worktree has it checked out, THEN the release-finish command shall refuse the call before any write, the integration branch included.
- REQ-19 (REQ-17): IF `refs/heads/main` changes between the check and the write, THEN the release-finish command shall leave it as it is and answer that the integration record stands and the same call finishes the rest.
- REQ-20: When both local branches are done and the profile turns the remote copy on, the release-finish command shall run the remote copy of the integration branch even when this call moved nothing. · failure: none — 끝나지 않은 원격 복사는 상태를 답에 싣고 아무것도 되돌리지 않아요.
- REQ-21: The release-finish command shall write no local branch, ledger row or intent file until every check of REQ-6, REQ-8, REQ-11, REQ-13 and REQ-18 has passed.
- REQ-22: The release-finish command shall never push `main`, force a push or delete a reference.
- REQ-23: The release-finish command shall reach the same end state when it is run again after an interruption that follows any of its writes.
- REQ-24: The release-finish command shall run no check program for the record merge.
- REQ-25: When a card landing follows the record merge, the landing commands shall accept that merge as the expected tip. · failure: none — 원장 행이 없으면 지금처럼 drift로 거절해요.
- REQ-26: The landing and release reference shall name this command, what it refuses and what to do then.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): 레인 세션, 세션 id 없음, 잘못된 `--by`, 리더 없음, 짧은 head, 통합 브랜치가 `main`인 프로젝트는 아무것도 바꾸지 않고 거절돼요 · verify: `cargo test --locked --offline --test card -- card_release_finish_cli::ac1_`
- AC-2 (REQ-4, REQ-5): 원격 추적 ref가 낡아도 원격의 현재 `main`을 읽고, 읽을 수 없는 원격은 거절돼요 · verify: `cargo test --locked --offline --test card -- card_release_finish_cli::ac2_`
- AC-3 (REQ-6, REQ-7, REQ-21): 부모가 하나인 main, 다른 head, 릴리스 머지 뒤에 더 나아간 main은 거절되고 두 브랜치와 원장이 그대로예요 · verify: `cargo test --locked --offline --test card -- card_release_finish_cli::ac3_`
- AC-4 (REQ-8, REQ-9, REQ-21): 경로 25개가 다르면 전체 수 25, 처음 20개, `git diff` 명령을 보여주며 거절해요 · verify: `cargo test --locked --offline --test card -- card_release_finish_cli::ac4_`
- AC-5 (REQ-10, REQ-12, REQ-14, REQ-25): 보호 훅을 설치한 임시 저장소에서 `git merge-base --is-ancestor origin/main <통합 브랜치>`가 참이 되고, 트리는 그대로이고, 첫 부모는 옛 팁이고, 행 두 개가 남고, 다음 `card land`가 drift로 거절되지 않고, 손으로 옮기는 것은 여전히 거절돼요 · verify: `cargo test --locked --offline --test card -- card_release_finish_cli::ac5_`
- AC-6 (REQ-11, REQ-21): 통합 브랜치에 없는 커밋이 있는 릴리스 head와, 이전 main의 변경을 떨어뜨린 main은 거절돼요 · verify: `cargo test --locked --offline --test card -- card_release_finish_cli::ac6_`
- AC-7 (REQ-13, REQ-21): 머지 중인 워크트리, 움직인 팁, drift, 대소문자 변형 브랜치는 거절돼요 · verify: `cargo test --locked --offline --test card -- card_release_finish_cli::ac7_`
- AC-8 (REQ-17, REQ-18, REQ-19, REQ-21): 로컬 `main`이 없으면 만들고 뒤처졌으면 fast-forward해서 `origin/main`과 같아져요. 통합 브랜치를 가리키는 symbolic `main`, 갈라진 `main`, 워크트리에 체크아웃된 `main`은 두 브랜치를 바꾸지 않고 거절돼요. 확인 뒤에 바뀐 `main`은 그대로 둬요 · verify: `cargo test --locked --offline --test card -- card_release_finish_cli::ac8_`
- AC-9 (REQ-15, REQ-16, REQ-23): 쓰기 단계마다 중단한 뒤 다시 부르면 같은 결과가 되고, 열린 행이 닫히고, 한 번 더 부르면 아무것도 바뀌지 않아요 · verify: `cargo test --locked --offline --test card -- card_release_finish_cli::ac9_`
- AC-10 (REQ-20, REQ-22): bare 원격에서 통합 브랜치만 올라가고 원격 `main`은 그대로예요. 브랜치를 옮기지 않은 재실행도 복사해요. 기록한 git 호출에 `main` 푸시, `--force`, ref 삭제가 없어요 · verify: `cargo test --locked --offline --test card -- card_release_finish_cli::ac10_`
- AC-11 (REQ-24): 검사 프로그램을 걸어 둬도 한 번도 실행되지 않아요 · verify: `cargo test --locked --offline --test card -- card_release_finish_cli::ac11_`
- AC-12 (REQ-12): 새 git 호출도 `src/landcore` 안에만 있어요 · verify: `cargo test --locked --offline --test landcore_boundary_scan`
- AC-13 (REQ-25): 기존 랜딩, sync, guard 동작이 그대로 통과해요 · verify: `cargo test --locked --offline --test card -- card_land_cli card_land_sync_cli card_guard_cli`
- AC-14 (REQ-25): card 없는 원장 행의 drift 판정이 그대로 통과해요 · verify: `cargo test --locked --offline --lib -- card::drift`
- AC-15 (REQ-1): 새 명령 단어가 터미널에서 사람이 읽는 답을 내요 · verify: `cargo test --locked --offline --test cli_success_terminal every_enumerated_command_reads_human_at_a_terminal`
- AC-16 (REQ-26): 릴리스 절차 문서의 고정 문장이 맞아요 · verify: `cargo test --locked --offline --test next_flow_skill_scan`
- AC-17 (REQ-26): 리더 워크플로의 고정 문장과 바이트 상한이 맞아요 · verify: `cargo test --locked --offline --test leader_route`
- AC-18 (REQ-26): 바뀐 문서의 sync 표지 검사가 통과해요 · verify: `cargo test --locked --offline --test run_sync_text`
- AC-19 (REQ-26): 소스 매니페스트가 바뀐 문서와 맞아요 · verify: `cargo test --locked --offline --test product_cli source_manifest_covers_every_package_file`

## Scope

- write: `src/card/land/release_finish.rs`, `src/card/land.rs`, `src/card/land/batch.rs`, `src/card/land/sync.rs`, `src/card/drift.rs`, `src/landcore/mod.rs`, `src/landcore/run.rs`, `tests/card/card_release_finish_cli.rs`, `tests/card/main.rs`, `tests/cli_success_terminal.rs`, `tests/leader_route.rs`, `tests/next_flow_skill_scan.rs`, `skills/moai/references/flows/landing-release.md`, `skills/moai/workflows/leader.md`, `.moai/specs/SPEC-20261214-release-finish-command/spec.md`
- shared through a line lease: `src/ops/card.rs`, `skills/moai/references/source-manifest.json`
- read-only: `src/card/follow.rs`, `src/card/guard.rs`, `src/card/landed.rs`, `src/card/remote_copy.rs`, `src/hook_bash_boundary.rs`
- forbidden: `main` 푸시, 강제 푸시, ref 삭제, `.github/`, `src/release_audit_summary.rs`

## Plan

1. 선행: `SPEC-20261213-integration-guard-modes`가 `drift.rs`, `sync.rs`, `land.rs`, `ops/card.rs`를 바꿔요. 그 랜딩 뒤의 팁에서 코드를 시작하고, 거기에 추가되는 `drift::landing_refusal`을 호출해요. `src/card`와 `tests/card`는 `SPEC-20261214-manifest-join-regen` 작업이 잡고 있어 순서를 리더와 맞춰요.
2. git 경계 함수 세 개(원격 ref 읽기, fetch, symbolic ref 읽기).
3. card 없는 원장 행의 SPEC을 선택 항목으로 바꿔요.
4. 아무것도 쓰지 않는 확인과 명령 연결.
5. 기록 머지와 원장 행.
6. 로컬 `main`.
7. 원격 복사.
8. 문서.
9. 카드 검사, 위험 경로 실행(AC-5, AC-8, AC-9)을 픽스처가 만든 임시 저장소에서 해요. Claude Code 훅이 손으로 치는 `main` 변경을 거절하므로 손으로 준비하거나 훅을 돌아가지 않아요.
10. 가드 뮤턴트: 리더 확인, 두 번째 부모 일치, 트리 일치, 릴리스 head가 팁 안, 머지 결과가 팁 트리, symbolic `main` 거절, `main` 조상 확인, 체크아웃 거절, 대소문자 변형 거절.

## Risks

- 기록 머지는 랜딩 행이 없어서 다음 릴리스의 release-audit-summary에서 `NONE` 줄이 돼요. 요약의 기준점도 `main`이 두 번째 부모가 되면 계산되지 않아요. 기준점은 릴리스 head(`main`의 두 번째 부모)여야 해요. "main이 합쳐진 커밋"을 기준으로 하면 그 앞의 랜딩이 빠져요(작성 시점에 18개). 이 SPEC 밖의 후속 작업이고, `main`의 audit-gate가 새 코드가 되기 전까지는 요약 없이 판정해요. 지금의 손 머지에도 같은 일이 생겨요.
- fetch에는 시간 제한이 없어요. 멈춘 원격은 쓰기 전에 명령을 붙잡아요.
- 랜딩 조인에서 파일을 다시 만드는 변경이 들어오면 이 기록 머지는 제외해야 해요.
- 중단 뒤 남은 intent 기록은 다음 이동이 바꿔 쓸 때까지 같은 이동 하나를 허용해요. 지금 랜딩과 같은 동작이에요.
- 설치된 moai에 이 명령이 들어가기 전까지는 지금 절차를 써요.
- Windows와 Linux 동작은 확인하지 않았어요.

## Decisions

- D-1: 새 하위 명령 `card release-finish`를 만들고 `land-sync`는 그대로 둬요. `land-sync`는 원격 추적 이름을 거절하고 SPEC과 넓은 검사를 요구해요.
- D-2: 릴리스 head는 `--head`로 반드시 받아요. 리뷰를 통과한 릴리스 head와 대조하기 위해서예요.
- D-3: 기록 머지에는 넓은 검사와 두 번째 세션의 리뷰를 하지 않아요. 지금 문서의 리뷰 규칙을 이 경우에 한해 없애는 선택이에요. 바뀌는 경로가 없고 팁은 랜딩 때 검사됐어요.
- D-4: 로컬 `main`은 명령이 만들거나 fast-forward만 해요. 워크트리에 체크아웃돼 있으면 호출 전체를 거절해요. 손으로 치는 git 명령을 막는 Claude Code 훅은 명령 안의 git 호출을 검사하지 않으므로, 이 명령이 `main`을 바꾸는 정해진 통로가 돼요.
- D-5: 명령이 `origin`의 `main`을 직접 fetch해요. 낡은 추적 ref를 믿지 않아요.
- D-6: 이름은 `origin`과 `main`으로 고정해요.
- D-7: 원격에 올리는 것은 통합 브랜치의 원격 복사뿐이에요. `main`에는 푸시하지 않아요.
- D-8: 릴리스 head가 통합 브랜치 밖이면 거절해요. 릴리스 브랜치에서 고친 커밋은 먼저 랜딩해요.
- D-9: 원장 행은 기존 sync 행을 SPEC 없이 다시 써요. drift 판정이 그대로 받아요.
- D-10: release-audit-summary의 기준점 수정은 별도 작업이에요.
- D-11: 리더 워크플로의 "`main` 같은 브랜치는 land-sync로만 들어온다"는 문장을 로컬 브랜치에 대한 말로 고쳐요.

## Interview

- none: 선택은 Decisions의 기본값이고 승인에서 바꿀 수 있어요.

## Result

구현(커밋 `b854dc1a4496`): `moai card release-finish --head <40 hex> --by leader`를 추가했어요. 원격 `origin`의 `main`을 직접 fetch해 읽고(REQ-4), 두 부모 머지·트리 일치·팁 안 선행 검사를 모두 지나기 전엔 아무것도 쓰지 않으며(REQ-21), 지나면 트리가 그대로인 기록 머지를 intent 기록으로 compare-and-swap해 통합 브랜치에 남기고(`card.sync_started` → `card.synced` 행, REQ-10·REQ-12·REQ-14), 로컬 `main`을 만들거나 fast-forward해요(REQ-17). 새 파일은 `src/card/land/release_finish.rs`와 `tests/card/card_release_finish_cli.rs`이고, CLI 연결은 `src/ops/card.rs`, 모듈 등록은 `src/card/land.rs`, 리더 게이트 분기는 `src/card/land/batch.rs`, card 없는 장부 행을 위한 `SyncRow.spec: Option<String>`은 `src/card/drift.rs`(D-9, `src/card/land/sync.rs`가 거기에 맞춤), git 경계 함수는 `src/landcore/mod.rs`와 `src/landcore/run.rs`, `tests/card/main.rs` 등록과 `tests/cli_success_terminal.rs` 한 줄이 따라와요. 문서 두 개(`skills/moai/references/flows/landing-release.md`, `skills/moai/workflows/leader.md`)와 그 고정 테스트는 커밋 `135098407e`에서 썼어요. `source-manifest.json`은 그대로예요(파일 추가·삭제가 없고 AC-19 검사가 확인해요).

확인: AC-1~AC-19은 모두 met이에요. 각 verify 명령을 head `b854dc1a4496`에서 SPEC에 적힌 그대로 돌렸고 전부 exit 0이에요(레인이 heavy slot에서 직접 실행).
- AC-1: met — `card_release_finish_cli::ac1_` 2 passed
- AC-2: met — `card_release_finish_cli::ac2_` 2 passed
- AC-3: met — `ac3_` 1 passed
- AC-4: met — `ac4_` 1 passed
- AC-5: met — `ac5_` 1 passed
- AC-6: met — `ac6_` 2 passed
- AC-7: met — `ac7_` 4 passed
- AC-8: met — `ac8_` 6 passed
- AC-9: met — `ac9_` 1 passed
- AC-10: met — `ac10_` 1 passed
- AC-11: met — `ac11_` 1 passed
- AC-12: met — `landcore_boundary_scan` 4 passed
- AC-13: met — `card_land_cli card_land_sync_cli card_guard_cli` 126 passed
- AC-14: met — `--lib card::drift` 10 passed
- AC-15: met — `every_enumerated_command_reads_human_at_a_terminal` 1 passed
- AC-16: met — `next_flow_skill_scan` 81 passed
- AC-17: met — `leader_route` 27 passed
- AC-18: met — `run_sync_text` 10 passed
- AC-19: met — `source_manifest_covers_every_package_file` 1 passed

`cargo clippy --offline --locked --all-targets -- -D warnings` exit 0, `cargo fmt --all` 변화 없음, `git diff ac98e04bd4..b854dc1a4496 --check` 출력 없음(base `ac98e04bd4`).

가드 뮤턴트: 열 개를 각각 가드하던 검사를 하나씩 지우거나 뒤집은 복사에서 돌렸고, 그 가드 테스트가 설계대로 exit 101로 실패했어요. 리더 확인(`release_finish.rs:464` by-word → `if false`), 두 번째 부모 일치(:140 제거), 트리 일치(:153 → `if false`), 릴리스 head가 팁 안 확인(:265 → `if false`), `merged == tip_tree` 가드(:279 제거), symbolic `main` 거절(:176 → `if false`), 갈라진 `main` 조상 확인(:192 → `if false`), 체크아웃된 `main` 거절(:199 → `if false`), `main` 대소문자 변형 거절(:183 → `if false`), 통합 브랜치 대소문자 변형 거절(:504 → `if false`). 뮤턴트마다 `git restore`로 head를 되돌렸고 `git diff --quiet HEAD`가 깨끗했어요.

기준 표기: 카드 기준 세 개는 레인이 `moai card criterion`으로 장부 쪽에 표기해요; 이 Result는 그 표기를 대신하지 않아요.

남은 것: 카드 검사를 GitHub Actions에서 돌리는 중이에요(프로필 `work_flow.card_check: "actions"`). `moai card ci-check`(generation 3)의 체크 결과는 제출 head의 `target/check-affected-<head12>/summary.txt`에 `runner=actions-linux` 표지로 남고, READY 노트가 그 summary를 인용해요.
