---
id: SPEC-20261213-landing-pipeline-waste
title: "GitHub 랜딩 게이트를 나눠 돌려 빠르게 하기"
status: approved
revision: 3
approval:
  by: user
  at: 2026-12-14
  basis: "카드 노트 15260과 결정 기록 658행(리더 기록): 2026-12-14 17:44 KST에 사용자가 리더 채팅에서 개정 3에 대해 '승인 (권장)'을 골랐어요. 레인은 옮기기 전에 head 33550c1837에서 moai spec show 로 같은 approval_digest 를 확인했어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:7fa3dcf02131df33972bb2c13b8462197989d112baa20e95942cb688a6fc79d2"
created: 2026-12-13
---

# GitHub 랜딩 게이트를 나눠 돌려 빠르게 하기

## Intent

개정 1은 게이트의 반복 실패를 줄였고(카드 `C-1077`, 랜딩됨), 개정 2는 랜딩을 Mac 검사로 바꾸려 했어요. 로컬 게이트가 실제 랜딩에서 임시 폴더 워크숍·리더 세션 환경 때문에 늘 실패해, 사용자가 2026-12-14에 GitHub 게이트 유지·가속을 골랐어요(결정 기록 647행).

- GitHub 랜딩 게이트(`land-gate.yml`)를 그대로 쓰고, Windows부터 테스트를 나눠 돌려요. Linux는 영수증이 약해지지 않게 `check affected`를 part와 파티션으로 나눠요.
- Linux job이 실패하면 나머지를 취소해요(카드 기준 2).
- 빌드는 OS마다 한 번만 하고 샤드가 archive를 다시 써요(결정 633·634, 사용자 선택 2026-12-14 17:35). 단, 벽시계가 줄어드는지 실제 run으로 재고 켜요(D-10).
- 범위는 `land-gate.yml`의 Linux·Windows 게이트예요. 릴리스 CI 샤딩과 레인 카드 체크 병렬화는 이 개정에서 뺐어요.

## Docs

랜딩은 GitHub 게이트가 조인을 Linux와 Windows에서 검사해요(기본값). Windows 검사는 여러 러너에 나눠 동시에 돌고, Linux 검사는 part와 파티션으로 나눠 돌린 뒤 하나의 검사 영수증으로 합쳐요. Linux가 실패하면 게이트가 남은 job을 취소해요. 게이트에서 떨어진 head를 기억하는 `gate_red:`(개정 1)는 그대로예요.

## Non-goals

- 랜딩을 Mac 검사로 바꾸는 것, `tip-check.yml`, `land-gate.yml` 삭제(개정 2에서 버렸어요).
- 느린 테스트 두 개를 빠르게 만드는 것(작업 한도가 풀리면 따로 카드, 결정 340).
- 새 `moai` 명령.
- `rust-cache` 저장을 고치는 것(`C-1099`)과 게이트 전 로컬 사전 컴파일·같은 실패 두 번이면 큐 멈춤(`C-1100`). 같은 파일(`land-gate.yml`)이라도 캐시 단계 줄은 건드리지 않아요.
- 릴리스 CI(`release.yml`) 샤딩, 레인 카드 체크 병렬화(결정 341)와 candidate part(다른 카드).
- 개정 1의 Non-goals(기록 지우기 명령, `card land` 단독 랜딩 기록, triage 규칙).

## Interview

- Q1: `SPEC-20261213-landing-pipeline-waste` revision 1을 승인할까요? 리더 채팅의 질문이에요. Decisions 표의 D-1부터 D-7까지는 승인 대상에 든 추천안 그대로예요. -> A: '추천안대로 승인' (2026-12-13 22:35 KST, 결정 기록 321번, 노트 15072)
- Q2: 개정 2를 승인할까요? Decisions 표의 D-8부터 D-22까지는 승인 대상에 든 추천안 그대로예요. -> A: '승인 (권장)' (2026-12-14 10:10 KST, 결정 기록 638행, 노트 15168)
- Q3: 로컬 게이트가 랜딩을 막을 때 어떻게 할까요? -> A: '되돌려라', 그리고 'GitHub 게이트 유지·가속 (권장)' (2026-12-14 12:29·13:25 KST, 결정 기록 647행). 이어 사용자가 샤딩·빌드 재사용 개정 3 진행을 골랐어요(2026-12-14 17:35 KST, 결정 기록 657행)

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
REQ-1~8, 12~15는 개정 1의 것이고 랜딩됐어요. REQ-16~20, 27, 30~33, 35, 36(로컬 게이트와 사후 검사)은 없앴어요.

- REQ-1: When a batch drops a head for a failed join check that names at least one failing test other than a machine failure, the batch shall record a `card.gate_red` event with the card, the full head, the tests and the reason.
- REQ-2 (REQ-1): IF the failed check names no such test, THEN the batch shall record no `card.gate_red` event.
- REQ-3: IF every head of a probed set of two or more fails one test alone, THEN the batch shall leave that test out of each head's `card.gate_red` record.
- REQ-4: IF the `card.gate_red` event cannot be written, THEN the batch shall keep its result and name the failure in its answer.
- REQ-5: While the chosen head of a card has a `card.gate_red` event, `card land-queue` shall keep that head out of every group.
- REQ-6: While the chosen head of a card has a `card.gate_red` event, `card land-queue` shall list the card in `exceptions` with a reason that starts with `gate_red:`.
- REQ-7: When the chosen head of a card differs from every recorded head, `card land-queue` shall judge it as any other head. · failure: none — no record means today's behaviour
- REQ-8: The `card land-batch` command shall judge a named head regardless of `card.gate_red` events.
- REQ-9: When a `linux` check job of the land gate fails, the workflow shall cancel the run from a job that runs no repository code. · failure: none — a refused cancel leaves the run to end `failure`, which the gate already reads as red
- REQ-10: The land gate workflow shall grant `actions: write` to the cancelling job only.
- REQ-11: The cancelling job shall have no `uses` step.
- REQ-12: When a cancelled run has a `linux` job that ended in failure, the landing gate shall answer red.
- REQ-13 (REQ-12): IF the jobs of a cancelled run cannot be read, THEN the landing gate shall answer red.
- REQ-14: The landing gate shall answer green only for a `success` run whose `linux` and `windows` jobs both succeeded.
- REQ-15: When a range adds or deletes a Rust file under `src/card`, the card selection shall plan the `card_floor_walk` library tests. · failure: none — this behaviour holds today and is only pinned

빌드 한 번(archive)은 입력을 켠 곳에서만이에요(D-10).

- REQ-21: Where the archive input is on, when a target's legs are buckets, the check workflow shall compile that target's test binaries once, in a build job. · failure: none — REQ-22 covers the failed build
- REQ-22: Where the archive input is on, IF the build job fails, THEN the check workflow shall fail the run without reporting any bucket as passed.
- REQ-23: Where the archive input is on, each bucket shall run its `slice:k/N` tests from the archive without compiling the crate.
- REQ-24: Where the archive input is on, the build job shall run its target's doctests and smoke harness once.
- REQ-25: Where the archive input is on, the check workflow shall upload only the bucket records and the test archive, each kept one day.

검사 워크플로.

- REQ-34: The check workflow shall leave `fail-fast` off unless the caller turns it on.
- REQ-47: Where `--part` is given, the check shall run only the steps of that part.
- REQ-48: Where `--part` is given, the check shall write its line with `part=<name>` to `part.txt` instead of `summary.txt`.
- REQ-49: Where `--part` is given, the check shall leave reuse records unread and unwritten.
- REQ-50: When `--combine` reads one line of each part for the same base, head and selection, the check shall write one `summary.txt` line with every part word and no `part=`. · failure: none — REQ-51 covers a missing or mismatched part
- REQ-51: IF a part line is missing, duplicated, or differs in base, head or selection, THEN the check shall exit non-zero without writing `summary.txt`.
- REQ-52: IF any part line does not end in `result=PASS`, THEN the check shall end the combined line in a result other than PASS.
- REQ-53: IF a line carries a `part=` word, THEN the receipt readers shall refuse it.

랜딩 게이트.

- REQ-57: The repository profile shall keep the landing gate on GitHub.
- REQ-58: The land gate shall run the Windows check as at least four `p<k>of<N>` legs and one `rest` leg.
- REQ-59: The land gate shall turn `fail-fast` on for its Windows legs.
- REQ-60: The land gate shall give every job that runs a check a name containing `linux` or `windows`, and every other job a name with neither word.
- REQ-61: IF a Windows leg fails, THEN the land gate shall not cancel the Linux check jobs.
- REQ-62: When the land gate collects failing tests, the workflow shall keep the `TRY <n> PASS` lines beside the `FAIL` lines. · failure: none — no such line leaves the list as it is

Linux 검사 나누기.

- REQ-63: Where `--partition slice:k/N` is given with `--part main`, the check shall pass it to the nextest run of every test group.
- REQ-64: Where k of `--partition` is above 1, the check shall run no step outside the test groups.
- REQ-65: IF `--partition` is malformed, has k above N or comes without `--part main`, THEN the check shall exit non-zero before any step.
- REQ-66: Where `--partition` is given, the check shall write the bucket and each test group's run and skipped counts into `part.txt`.
- REQ-67: IF `--combine` finds a bucket missing, duplicated or differing in N, targets or scans, THEN the check shall exit non-zero without writing `summary.txt`.
- REQ-68: IF the buckets of a test group name different totals or run more than the total, THEN the check shall write no PASS summary.
- REQ-69: The combined summary line shall carry no `part=`, `partition=` or `selection=` word.
- REQ-70: The land gate shall upload `summary.txt` only from the combining job, in the artifact `land-gate-linux`.
- REQ-71: When a Linux part or bucket job fails, the job shall upload a `failed-tests.txt` in an artifact of its own name. · failure: none — no list leaves the halving triage
- REQ-72: When a Linux part or bucket job ends without the run being cancelled, the combining job named `linux` shall still run. · failure: none — REQ-51 and REQ-52 refuse a bad set
- REQ-73: Where the archive input is on, the landing shall download from a gate run only the artifacts named `land-gate-*`.
- REQ-74: Where the archive input is on, the land gate shall name the test archive outside `land-gate-*`.

## Acceptance

- AC-1 (REQ-1, REQ-5, REQ-6): 테스트 이름을 대며 떨어진 head는 다음 큐에서 빠지고 `gate_red:`로 적혀요 · verify: `cargo test --locked --offline --test card card_land_queue_cli::a_head_dropped_by_a_failed_check_is_not_queued_again -- --exact`
- AC-2 (REQ-7): 같은 카드의 새 head는 큐에 들어가요 · verify: `cargo test --locked --offline --test card card_land_queue_cli::a_new_head_of_a_gate_red_card_is_queued -- --exact`
- AC-3 (REQ-2): 테스트 이름이 없는 실패는 기록하지 않아요 · verify: `cargo test --locked --offline --test card card_land_queue_cli::a_failure_that_names_no_test_is_not_remembered -- --exact`
- AC-4 (REQ-1, REQ-8): triage가 떨어뜨린 head가 기록되고, 손으로 하는 `land-batch`는 그 head를 다시 판정해요 · verify: `cargo test --locked --offline --test card card_land_batch_cli::a_head_the_triage_drops_is_recorded_gate_red -- --exact`
- AC-5 (REQ-3): 모든 head가 혼자서 실패하는 테스트는 기록에 남지 않아요 · verify: `cargo test --locked --offline --test card card_land_batch_cli::a_test_every_head_fails_alone_records_no_gate_red -- --exact`
- AC-6 (REQ-4): 기록을 못 써도 batch 결과는 같고 실패가 답에 남아요 · verify: `cargo test --locked --offline --lib a_gate_red_record_that_cannot_be_written_is_named`
- AC-7 (REQ-9, REQ-10, REQ-11, REQ-61): 취소 job의 `needs`·`if`·권한·`uses` 없음·이름을 고정하고, 어긋난 사본은 거부해요 · verify: `cargo test --locked --offline --test card github_workflow_rules::land_gate_stops_the_other_leg_when_linux_fails -- --exact`
- AC-8 (REQ-12, REQ-13, REQ-14): 취소된 run에서 Linux 실패나 읽을 수 없는 job은 red예요 · verify: `cargo test --locked --offline --lib card::land::ci_gate::tests::a_cancelled_run_after_a_red_linux_job_is_red -- --exact`
- AC-9 (REQ-9, REQ-10): 기존 워크플로 규칙 테스트가 통과해요 · verify: `cargo test --locked --offline --test card github_workflow_rules::`
- AC-10 (REQ-15): `src/card`의 새 파일과 삭제 파일이 `card_floor_walk`를 골라요 · verify: `cargo test --locked --offline --test check_affected_binary_tests a_new_or_deleted_src_card_file_selects_the_floor_walk -- --exact`
- AC-11 (REQ-8, REQ-14): 기존 랜딩 batch와 게이트 테스트가 통과해요 · verify: `cargo test --locked --offline --test card card_land_`
- AC-12 (REQ-57): 이 저장소 랜딩이 GitHub 게이트를 써요 · verify: `cargo test --locked --offline --test repo_claude_md this_repository_lands_on_the_github_gate -- --exact`
- AC-15 (REQ-21, REQ-22, REQ-25): 빌드 job, 버킷의 의존, 업로드와 다운로드를 고정해요 · verify: `cargo test --locked --offline --test card github_workflow_rules::a_bucketed_target_builds_once -- --exact`
- AC-16 (REQ-23, REQ-24): 검사 스크립트의 archive leg와 doctest 한 번 · verify: `cargo test --locked --offline --test repo_local_check local_check_archive`
- AC-20 (REQ-21, REQ-23, REQ-24, REQ-58): `candidate/**` 프로브와 실제 게이트 run의 시간을 재서 archive를 켤지 정해요 · verify: manual: run id와 단계별 시간을 Result에 적어요.
- AC-22 (REQ-25, REQ-34): 기존 워크플로 테스트가 통과해요 · verify: `cargo test --locked --offline --test workflow_ci_steps`
- AC-28 (REQ-47, REQ-48, REQ-49): part는 `part.txt`만 쓰고 재사용 기록을 안 읽어요 · verify: `cargo test --locked --offline --test check_affected_cli part_`
- AC-29 (REQ-50, REQ-51, REQ-52): combine의 누락·중복·불일치·FAIL · verify: `cargo test --locked --offline --test check_affected_cli combine_`
- AC-30 (REQ-53): receipt 읽기가 `part=`를 거절해요 · verify: `cargo test --locked --offline --lib part_line`
- AC-35 (REQ-58, REQ-59): 게이트 Windows는 버킷 leg와 `rest` leg이고 fail-fast예요 · verify: `cargo test --locked --offline --test card github_workflow_rules::land_gate_windows_runs_buckets_and_a_rest_leg -- --exact`
- AC-36 (REQ-34): 기본 leg와 fail-fast 기본값 false · verify: `cargo test --locked --offline --test card release_ci_v4::release_ci_time_default_leg -- --exact`
- AC-37 (REQ-60): 검사 job 이름만 `linux`·`windows`를 담아요 · verify: `cargo test --locked --offline --test card github_workflow_rules::land_gate_job_names_mark_checks_only -- --exact`
- AC-38 (REQ-62): 재시도 통과 줄을 모아요 · verify: `cargo test --locked --offline --test card github_workflow_rules::land_gate_keeps_flaky_pass_lines -- --exact`
- AC-39 (REQ-63, REQ-64, REQ-65, REQ-66): 파티션 옵션 · verify: `cargo test --locked --offline --test check_affected_cli partition_`
- AC-40 (REQ-67, REQ-68, REQ-69): 버킷 합치기 · verify: `cargo test --locked --offline --test check_affected_cli combine_bucket_`
- AC-41 (REQ-70, REQ-71, REQ-72): 게이트 Linux 영수증은 합치는 job에서만 나와요 · verify: `cargo test --locked --offline --test card github_workflow_rules::land_gate_linux_receipt_comes_from_the_combine -- --exact`
- AC-42 (REQ-73, REQ-74): 게이트 run에서 `land-gate-*`만 받아요 · verify: `cargo test --locked --offline --test card card_land_gate_cli::land_gate_downloads_only_its_artifacts -- --exact`

## Scope

- write: `.github/workflows/land-gate.yml`
- write: `.github/workflows/candidate-target.yml`
- write: `tools/local_check.sh`
- write: `src/check_affected.rs`
- write: `src/ops/check.rs`
- write: `src/card/ready_receipt.rs`
- write: `src/card/land/ci_gate.rs`
- write: `tests/card/github_workflow_rules.rs`
- write: `tests/card/release_ci_v4.rs`
- write: `tests/card/card_land_gate_cli.rs`
- write: `tests/workflow_ci_steps.rs`
- write: `tests/check_affected_cli.rs`
- write: `tests/repo_local_check.rs`
- write: `tests/build_commit_cli.rs`
- write: `.moai/specs/SPEC-20261213-landing-pipeline-waste/spec.md`
- read-only: `src/card/land/batch.rs`, `src/gate.rs`, `tools/repo_scans.json`

테스트는 임시 저장소·임시 HOME·대역 run source만 써요. 원격에 닿지 않아요.

## Plan

각 단계는 그때의 NeXT 팁에서 시작해요.

1. Windows leg 나누기, fail-fast 입력, `TRY PASS` 줄(REQ-34, 57~60, 62). `C-1089`의 `tests/card` 범위가 풀려야 해요.
2. 취소 job(REQ-9~11, 61). `919783fa1e`가 들어간 `moai`를 설치한 뒤에만 랜딩해요.
3. `--part`·`--combine`(REQ-47~53).
4. `--partition`과 Linux 게이트 나누기(REQ-63~72). 1단계 게이트를 잰 뒤 버킷 수를 정해요.
5. archive 프로브. 벽시계가 짧아질 때만 REQ-21~25, 73, 74를 켜요.

## Measurements

리더 실측(2026-12-14 03:11~03:15 KST, 결정 340): 게이트 중앙값 31분은 Windows 단일 job이 정해요. `rust-cache`는 한 번도 저장되지 않았고 러너 대기는 2~8초, Team 플랜은 동시 60개(macOS 5)예요.

초록 게이트 다섯 번(run 49205840332, 49151230854, 49145929906, 49143128816, 49127867785): Windows 1976~2204초로 늘 가장 길었고 Linux 731~1247초예요. 49205840332의 Windows는 컴파일 351초, nextest 1604초(테스트 6775개), clippy 126초예요. Linux 그룹은 scan 6·first_fast 152·first_slow 3·fast 431·slow 150초(job 1157초)예요.

추정(미확인): Windows 4버킷이면 버킷당 약 895초라 게이트가 약 36분에서 19분으로 줄고, 그 뒤 Linux가 가장 길어져요. Linux를 나누면 650~830초, Windows를 6~7버킷으로 늘리면 게이트가 11~14분이에요. 가장 긴 테스트는 288초라 4버킷에서는 전용 버킷이 필요 없어요.

## Risks

- Windows `rest` leg는 지금 어느 워크플로에서도 안 돌아요. 시간과 결과를 몰라요.
- 취소 job을 설치 전 `moai`(`2a2e25dd`)가 있는 곳에서 랜딩하면, 취소된 Linux red를 "결과 없음"으로 읽고 Mac 검사로 넘어가 Linux 실패가 랜딩될 수 있어요. 그래서 2단계는 설치 뒤예요.
- 취소 run의 결론과 job 결과, matrix fail-fast run의 결론은 실제 run에서만 알 수 있어요.
- 워크플로 변경은 자기 랜딩에서 처음 확인돼요. 깨지면 Mac 폴백이나 red예요. Mac 폴백은 지금 늘 실패하는 환경 문제가 있어요.
- fail-fast면 실패 목록이 일부일 수 있고, Windows red는 여전히 목록이 없어요.
- `actions: write`는 게이트 워크플로의 새 권한이에요.
- "한 번만 빌드"는 compile·upload·download·test가 차례라 벽시계를 줄이지 못해요. 러너 시간만 줄고, 공개 저장소라 러너는 무료예요.
- archive를 켜면 `tests/build_commit_cli.rs`가 읽는 `OUT_DIR` 파일이 archive에 없어요.
- 요구사항이 12개를 넘어 `spec check` 크기 경고가 나와요.

## Decisions

승인 대상에 아래 추천안이 들어 있어요. 개정 1의 D-3~D-7, 개정 2의 D-11·D-12·D-15~D-21은 그대로예요. D-1·D-2·D-8·D-9·D-13·D-14·D-22는 없앴거나 아래로 바꿨어요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-23 | 취소 job `stop-on-red`를 되살려 `actions: write`를 그 job에만 줘요. 저장소 코드를 checkout·실행하지 않아요 | 카드 기준 2. 개정 1에서 승인했던 것과 같아요 | job 삭제 |
| D-24 | Linux 실패만 나머지를 취소해요. Windows 실패는 Linux를 안 끊어요 | Windows만 실패한 취소는 "결과 없음"이 되어 Mac 폴백이 Windows 실패를 통과시킬 수 있어요 | 양방향 취소와 `ci_gate.rs` 규칙 추가 |
| D-25 | Windows는 4버킷 + `rest`로 시작하고 Linux를 나눈 뒤 늘려요 | 지금 가장 큰 이득이고 `legs` 입력은 이미 있어요 | 버킷 수 변경 |
| D-26 | Linux는 `--part`·`--partition`·`--combine`으로 나눠 영수증 하나를 만들어요 | 영수증·전체 세트 기록·스캔 커버가 그대로예요. 릴리스식 검사로 바꾸면 영수증이 없어져 랜딩이 Mac으로 떨어져요 | 게이트 Linux를 단일 job으로 |
| D-10 | "한 번만 빌드"(결정 339)는 Windows에서 먼저 프로브하고, 짧지 않으면 빼고 알려요 | 벽시계가 안 줄어요 | 무조건 켜기 |

승인된 다른 SPEC의 변경: `SPEC-20261212-land-gate-ci` REQ-12(모든 job read)는 취소 job에서만 바뀌고, 4단계에서 REQ-5(실패 목록 artifact 하나)가 여러 artifact로 바뀌어요. `SPEC-20261212-release-ci-time` REQ-11(게이트가 `legs`를 넘김), archive를 켜면 REQ-23이 바뀌어요. `release.yml`은 이 개정이 바꾸지 않아요(archive 입력의 기본값은 꺼짐).

## Result

첫 슬라이스(리더 지시, 2026-12-14): 커밋 `2f69ff0c8d`(AC-10 고정 테스트)와 `919783fa1e`(빨간 head 기억과 취소 판정)예요. `3a6f8d1470`에 랜딩됐고 리뷰 노트 15144가 PASS예요.

- 구현: REQ-1~8, 12~15.
- 재시도(`TRY n PASS`)로 통과한 테스트는 실패로 세지 않아요. 손으로 랜딩했지만 `review`에 남은 카드의 기록된 head는 `landed_open` 대신 `gate_red:`로 보여요. 탈락 판정(probe) 목록이 잘리면 적게 기록해요.
- 2단계(개정 2)의 `land_gate: local`은 랜딩된 뒤 사용자 결정(12:29)으로 `e64a77d7ea`에서 되돌렸어요.
- docs-inbox 파일은 `/docs/`가 비공개라 커밋하지 않았어요(리더 결정).

1단계(Windows leg, 2026-12-14): `candidate-target.yml`에 `fail_fast` 입력(기본 false)을 달고 `strategy.fail-fast`가 그 입력을 읽어요. `land-gate.yml`의 Windows는 버킷 4개와 `rest` leg를 `fail_fast: true`로 불러요. 실패 목록 단계는 `TRY n PASS` 줄도 남겨요(파서는 그 줄을 실패로 세지 않아요). 이 단계는 REQ-34, 57~60, 62이고 AC-35·37·38과 `release_ci_time_default_leg`가 고정해요. `fail-fast` 표현식과 `rest` leg의 실제 동작은 첫 게이트 run에서만 확인돼요.

2단계(취소 job, 2026-12-14): `land-gate.yml`에 `stop-on-red` job을 더했어요. `linux`만 `needs`로 두고 Linux가 실패했을 때만 돌며, 이 job만 `actions: write`를 받아요. checkout도 `uses` 단계도 없고 `gh run cancel "$RUN_ID"`만 돌려요. Windows가 실패해도 Linux는 끊기지 않아요. 이 단계는 REQ-9~11, 61이고 AC-7(`land_gate_stops_the_other_leg_when_linux_fails`)과 `permissions_are_least_privilege`(허용 목록에 `land-gate.yml`의 `stop-on-red`·`actions` 추가)가 고정해요. `919783fa1e`가 들어간 `moai`를 설치한 뒤에만 랜딩해요. 취소 run의 실제 결론은 첫 게이트 run에서만 확인돼요.
