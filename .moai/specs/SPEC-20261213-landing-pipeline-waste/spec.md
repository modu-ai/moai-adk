---
id: SPEC-20261213-landing-pipeline-waste
title: "랜딩을 게이트에서 기다리지 않게 하고 사후 검사를 샤딩하기"
status: approved
revision: 2
created: 2026-12-13
approval:
  by: user
  at: 2026-12-14
  basis: "카드 노트 15168과 결정 기록 638행(리더 기록): 2026-12-14 10:10 KST에 사용자가 리더 채팅에서 '승인 (권장)'을 골랐어요. 레인은 옮기기 전에 head 93a24da22f에서 moai spec show 로 같은 approval_digest 를 확인했어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:6657eddb76faed47ef44b69277ee2c1ab9d271abdef237c2b9f42d1fe817d402"
---

# 랜딩을 게이트에서 기다리지 않게 하고 사후 검사를 샤딩하기

## Intent

개정 1은 랜딩 게이트의 반복 실패를 줄였어요(카드 `C-1077`). 그 슬라이스(빨간 head 기억, floor walk 고정, 취소 판정)는 구현했어요. 2026-12-14에 사용자가 게이트 설계를 바꿨어요(결정 337~339, 결정 335는 337이 대체).

- 랜딩은 Mac 검사로 해요. 레인 카드 체크 receipt와 조인 차이분의 로컬 검사가 통과하면 바로 랜딩하고 Actions를 기다리지 않아요.
- 랜딩된 팁은 Actions가 뒤따라 Linux와 Windows를 병렬로 검사해요. 랜딩을 막지 않고, 빨간불이면 리더 라운드가 알고 수정 카드를 열어요.
- 뒤따르는 검사와 릴리스 CI는 `cargo nextest` 파티션(`slice:k/N`)으로 나눠 돌리고, 빌드는 OS마다 한 번 해서 archive를 샤드가 다시 써요.

## Docs

랜딩은 Mac의 카드 체크와 로컬 조인 검사로 해요. 랜딩된 팁은 GitHub Actions(`tip-check.yml`)가 Linux와 Windows에서 다시 검사해요. 이 검사는 랜딩을 막지 않고, 실패하면 리더 라운드가 실패한 테스트와 팁으로 수정 카드를 열어요. 게이트에서 떨어진 head를 기억하는 `gate_red:`(개정 1)는 로컬 검사의 실패에도 그대로 동작해요.

## Non-goals

- 느린 테스트 두 개를 빠르게 만드는 것(작업 한도가 풀리면 따로 카드를 열어요, 결정 340).
- 제품 기본값 `work_flow.land_gate: actions`와 그 경로(`ci_gate.rs`)를 없애는 것. 이 저장소 프로필만 `local`로 바꿔요.
- `check affected` 안의 `--partition`. 사후 검사는 receipt가 필요 없어서 워크플로에서 나눠요.
- 새 `moai` 명령. 리더는 `gh`와 `moai card remote-copy`로 읽어요.
- 레인 카드 체크(`card_check: actions`)를 Mac으로 옮기는 것.
- 개정 1의 Non-goals(기록 지우기 명령, `card land` 단독 랜딩 기록, triage 규칙, `check_affected.rs`).

## Interview

- Q1: `SPEC-20261213-landing-pipeline-waste` revision 1을 승인할까요? 리더 채팅의 질문이에요. Decisions 표의 D-1부터 D-7까지는 승인 대상에 든 추천안 그대로예요. -> A: '추천안대로 승인' (2026-12-13 22:35 KST, 결정 기록 321번, 노트 15072)
- Q2: 개정 2를 승인할까요? Decisions 표의 D-8부터 D-22까지는 승인 대상에 든 추천안 그대로예요. -> A: '승인 (권장)' (2026-12-14 10:10 KST, 결정 기록 638행, 노트 15168)

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
REQ-1~8, REQ-12~15는 개정 1의 것이고 구현돼 있어요. REQ-9~11(`stop-on-red` job)은 없앴어요.

- REQ-1: When a batch drops a head for a failed join check that names at least one failing test other than a machine failure, the batch shall record a `card.gate_red` event with the card, the full head, the tests and the reason.
- REQ-2 (REQ-1): IF the failed check names no such test, THEN the batch shall record no `card.gate_red` event.
- REQ-3: IF every head of a probed set of two or more fails one test alone, THEN the batch shall leave that test out of each head's `card.gate_red` record.
- REQ-4: IF the `card.gate_red` event cannot be written, THEN the batch shall keep its result and name the failure in its answer.
- REQ-5: While the chosen head of a card has a `card.gate_red` event, `card land-queue` shall keep that head out of every group.
- REQ-6: While the chosen head of a card has a `card.gate_red` event, `card land-queue` shall list the card in `exceptions` with a reason that starts with `gate_red:`.
- REQ-7: When the chosen head of a card differs from every recorded head, `card land-queue` shall judge it as any other head. · failure: none — no record means today's behaviour
- REQ-8: The `card land-batch` command shall judge a named head regardless of `card.gate_red` events.
- REQ-12: When a cancelled run has a `linux` job that ended in failure, the landing gate shall answer red.
- REQ-13 (REQ-12): IF the jobs of a cancelled run cannot be read, THEN the landing gate shall answer red.
- REQ-14: The landing gate shall answer green only for a `success` run whose `linux` and `windows` jobs both succeeded.
- REQ-15: When a range adds or deletes a Rust file under `src/card`, the card selection shall plan the `card_floor_walk` library tests. · failure: none — this behaviour holds today and is only pinned
- REQ-16: The repository profile shall set `work_flow.land_gate` to `local`.
- REQ-17: When `NeXT` is pushed, the tip check shall run the repository check set of the pushed commit on linux-x86_64 and windows-x86_64. · failure: none — a failed run is the signal REQ-30 reads
- REQ-18: The tip check shall start on no event other than a push of `NeXT`.
- REQ-19: The tip check shall execute at most one run at a time.
- REQ-20: The tip check shall hold a read-only token, read no secret, publish nothing and pin every action.
- REQ-21: When a target's legs are buckets, the check workflow shall compile that target's test binaries once, in a build job. · failure: none — REQ-22 covers the failed build
- REQ-22: IF the build job fails, THEN the check workflow shall fail the run without reporting any bucket as passed.
- REQ-23: Each bucket shall run its `slice:k/N` tests from the archive without compiling the crate.
- REQ-24: The build job shall run its target's doctests and smoke harness once.
- REQ-25: The check workflow shall upload only the bucket records and the test archive, each kept one day.
- REQ-26: The release and tip check workflows shall split the tests of linux-x86_64 into 6 sliced shards and of windows-x86_64 into 7, with macos-arm64 into 2 in the release, each target with one dedicated shard beside them.
- REQ-27: A tip check run shall hold at most 20 jobs at the same time.
- REQ-28: A release run shall hold at most 30 jobs at the same time.
- REQ-29: When a shard of a tip check or release target fails, the workflow shall cancel the other shards of that target. · failure: none — an uncancelled shard only ends later
- REQ-30: When the newest completed tip check run has failed, the leader round shall open one fix card naming the run, the tip and the failing tests.
- REQ-31 (REQ-30): IF an open card already names those tests, THEN the round shall note that card instead of opening another.
- REQ-32: When a leader round reads the tip check, it shall first run `moai card remote-copy`.
- REQ-33 (REQ-32): IF the copy answers `pending` or `hold`, THEN the round shall report the tip as unchecked.
- REQ-34: The check workflow shall leave `fail-fast` off unless the caller turns it on.
- REQ-35: When a landing answers a `remote_copy` state other than `done`, the leader round shall run `moai card remote-copy` in that round. · failure: none — REQ-33 covers a refused copy
- REQ-36: IF no tip check run names the local `NeXT` tip, THEN the leader round shall report the tip as unchecked.
- REQ-37: The check workflow shall run clippy for each target and the format check once, in jobs apart from the test shards.
- REQ-38: The dedicated shard shall run `random_interleavings_keep_the_two_invariants` and `past_failures_every_replayable_range_selects_the_failing_test`, which no sliced shard runs.

레인 카드 체크 병렬화(결정 341). 카드 선택 run만 두 갈래로 돌려요. 갈래 A는 `scan`·`first_fast`·`fast`, 갈래 B는 `clippy`·`first_slow`·`slow`예요.

- REQ-39: While a card run holds a second heavy slot, the check shall run lane B at the same time as lane A.
- REQ-40: When a card run reaches its clippy step, the check shall ask for a second heavy slot without queueing. · failure: none — REQ-41 covers a refused slot
- REQ-41: IF no second slot can be taken at once, THEN the check shall run the steps one after the other on its own slot.
- REQ-42: The check shall give each lane the build jobs and test threads of one slot run.
- REQ-43: While the lanes run at once, the check shall run clippy in `target/clippy`.
- REQ-44: When a step or group fails without `--keep-going`, the check shall start no further step or group in either lane. · failure: none — this is the failure rule
- REQ-45: The check shall write the test step log in group order after both lanes have ended.
- REQ-46: The check shall write the same step words for the same step results, whether the lanes ran at once or in turn.
- REQ-47: Where `--part` is given, the check shall run only the steps of that part.
- REQ-48: Where `--part` is given, the check shall write its line with `part=<name>` to `part.txt` instead of `summary.txt`.
- REQ-49: Where `--part` is given, the check shall leave reuse records unread and unwritten.
- REQ-50: When `--combine` reads one line of each part for the same base, head and selection, the check shall write one `summary.txt` line with every part word and no `part=`. · failure: none — REQ-51 covers a missing or mismatched part
- REQ-51: IF a part line is missing, duplicated, or differs in base, head or selection, THEN the check shall exit non-zero without writing `summary.txt`.
- REQ-52: IF any part line does not end in `result=PASS`, THEN the check shall end the combined line in a result other than PASS.
- REQ-53: IF a line carries a `part=` word, THEN the receipt readers shall refuse it.
- REQ-54: When a `candidate/**` push starts a card check, the workflow shall run the parts `main`, `clippy` and `slow` as separate jobs with matrix fail-fast off. · failure: none — REQ-55 runs the receipt after a failed part
- REQ-55: IF a part job does not succeed, THEN the workflow shall still run the receipt job.
- REQ-56: The workflow shall upload `summary.txt` only from the receipt job, as the artifact `card-check`.

## Acceptance

- AC-1 (REQ-1, REQ-5, REQ-6): 테스트 이름을 대며 떨어진 head는 다음 큐에서 빠지고 `gate_red:`로 적혀요 · verify: `cargo test --locked --offline --test card card_land_queue_cli::a_head_dropped_by_a_failed_check_is_not_queued_again -- --exact`
- AC-2 (REQ-7): 같은 카드의 새 head는 큐에 들어가요 · verify: `cargo test --locked --offline --test card card_land_queue_cli::a_new_head_of_a_gate_red_card_is_queued -- --exact`
- AC-3 (REQ-2): 테스트 이름이 없는 실패는 기록하지 않아요 · verify: `cargo test --locked --offline --test card card_land_queue_cli::a_failure_that_names_no_test_is_not_remembered -- --exact`
- AC-4 (REQ-1, REQ-8): triage가 떨어뜨린 head가 기록되고, 손으로 하는 `land-batch`는 그 head를 다시 판정해요 · verify: `cargo test --locked --offline --test card card_land_batch_cli::a_head_the_triage_drops_is_recorded_gate_red -- --exact`
- AC-5 (REQ-3): 모든 head가 혼자서 실패하는 테스트는 기록에 남지 않아요 · verify: `cargo test --locked --offline --test card card_land_batch_cli::a_test_every_head_fails_alone_records_no_gate_red -- --exact`
- AC-6 (REQ-4): 기록을 못 써도 batch 결과는 같고 실패가 답에 남아요 · verify: `cargo test --locked --offline --lib a_gate_red_record_that_cannot_be_written_is_named`
- AC-8 (REQ-12, REQ-13, REQ-14): 취소된 run에서 Linux 실패나 읽을 수 없는 job은 red예요 · verify: `cargo test --locked --offline --lib card::land::ci_gate::tests::a_cancelled_run_after_a_red_linux_job_is_red -- --exact`
- AC-10 (REQ-15): `src/card`의 새 파일과 삭제 파일이 `card_floor_walk`를 골라요 · verify: `cargo test --locked --offline --test check_affected_binary_tests a_new_or_deleted_src_card_file_selects_the_floor_walk -- --exact`
- AC-11 (REQ-8, REQ-14): 기존 랜딩 batch와 게이트 테스트가 통과해요 · verify: `cargo test --locked --offline --test card card_land_`
- AC-12 (REQ-16): 이 저장소 프로필이 `local`이에요 · verify: `cargo test --locked --offline --test repo_claude_md this_repository_lands_on_the_github_gate -- --exact`
- AC-13 (REQ-17, REQ-19, REQ-20): 사후 검사 워크플로의 모양과 규칙을 고정하고, 어긋난 사본은 거부해요 · verify: `cargo test --locked --offline --test card github_workflow_rules::tip_check_is_a_read_only_check_of_the_pushed_tip -- --exact`
- AC-14 (REQ-18): `NeXT` push에서만 시작해요 · verify: `cargo test --locked --offline --test card release_ci_v4::triggers_`
- AC-15 (REQ-21, REQ-22, REQ-25): 빌드 job, 버킷의 의존, 업로드와 다운로드를 고정해요 · verify: `cargo test --locked --offline --test card github_workflow_rules::a_bucketed_target_builds_once -- --exact`
- AC-16 (REQ-23, REQ-24): 검사 스크립트의 archive leg와 doctest 한 번 · verify: `cargo test --locked --offline --test repo_local_check local_check_archive`
- AC-17 (REQ-26, REQ-27, REQ-28): leg 수와 job 상한 · verify: `cargo test --locked --offline --test card release_ci_v4::release_ci_time_legs`
- AC-18 (REQ-29, REQ-34): 릴리스와 사후 검사 샤드는 fail-fast이고, 다른 호출은 꺼져 있어요 · verify: `cargo test --locked --offline --test card release_ci_v4::release_and_tip_check_shards_fail_fast -- --exact`
- AC-19 (REQ-30, REQ-31, REQ-32, REQ-33, REQ-35, REQ-36): `CLAUDE.md`가 리더 라운드의 읽기를 말해요 · verify: `cargo test --locked --offline --test repo_claude_md the_leader_round_reads_the_tip_check`
- AC-20 (REQ-21, REQ-22, REQ-23, REQ-24, REQ-29): `candidate/**` 프로브에서 초록과 단계별 시간을 기록하고, 심은 실패가 다른 Linux leg를 취소해요 · verify: manual: 실제 run에서만 볼 수 있어요. run id와 시간을 Result에 적어요.
- AC-21 (REQ-17): 이 랜딩 다음 첫 랜딩이 사후 검사를 시작해요 · verify: manual: 랜딩 뒤 `gh run list --workflow tip-check.yml`로 봐요.
- AC-22 (REQ-19, REQ-20, REQ-21, REQ-25, REQ-34): 기존 워크플로 테스트가 통과해요 · verify: `cargo test --locked --offline --test workflow_ci_steps`
- AC-23 (REQ-37): clippy와 fmt가 샤드와 따로 도는 job이에요 · verify: `cargo test --locked --offline --test card github_workflow_rules::clippy_and_fmt_run_apart_from_the_shards -- --exact`
- AC-24 (REQ-38): 느린 테스트 두 개는 전용 샤드에서만 돌아요 · verify: `cargo test --locked --offline --test card release_ci_v4::the_dedicated_shard_runs_the_slow_tests -- --exact`
- AC-25 (REQ-39, REQ-44, REQ-45, REQ-46): 두 갈래, 멈춤 규칙, 로그 순서, 같은 단어 · verify: `cargo test --locked --offline --test check_affected_fail_first lanes_`
- AC-26 (REQ-40, REQ-42, REQ-43): 두 번째 slot, 갈래별 상한, clippy 폴더 · verify: `cargo test --locked --offline --test check_affected_one_slot second_slot_`
- AC-27 (REQ-41): slot이 없거나 대기자·프로젝트 상한·부하 초과면 거절 · verify: `cargo test --locked --offline --lib heavy_slot::tests::try_hold`
- AC-28 (REQ-47, REQ-48, REQ-49): part는 `part.txt`만 쓰고 재사용 기록을 안 읽어요 · verify: `cargo test --locked --offline --test check_affected_cli part_`
- AC-29 (REQ-50, REQ-51, REQ-52): combine의 누락·중복·불일치·FAIL · verify: `cargo test --locked --offline --test check_affected_cli combine_`
- AC-30 (REQ-53): receipt 읽기가 `part=`를 거절해요 · verify: `cargo test --locked --offline --lib part_line`
- AC-31 (REQ-54, REQ-55, REQ-56): 카드 체크 워크플로 모양 · verify: `cargo test --locked --offline --test workflow_ci_steps candidate_`
- AC-32 (REQ-50, REQ-56): `ci-check`가 part 폴더 사이에서 합친 요약을 골라요 · verify: `cargo test --locked --offline --test card card_ci_check_cli::combined_`
- AC-33 (REQ-54): 바꾼 뒤 카드 체크 중앙값을 856초와 비교해요 · verify: manual: `gh run list --workflow=candidate.yml`에서 9번 이상 재고 Result에 표로 남겨요.
- AC-34 (REQ-39, REQ-43): 실패하는 갈래가 있는 실제 Mac 겹침 run 한 번과 `target/clippy` 크기 · verify: manual: 버리는 트리에서 돌리고 `du -sh target/clippy`를 Result에 적어요.

## Scope

- write: `src/card/land/batch.rs`
- write: `src/card/land/batch/gate_red.rs`
- write: `src/card/land/queue.rs`
- write: `src/card/land/ci_gate.rs`
- write: `.moai/project.yaml`
- write: `.github/workflows/tip-check.yml`
- write: `.github/workflows/land-gate.yml`
- write: `.github/workflows/candidate-target.yml`
- write: `.github/workflows/release.yml`
- write: `tools/local_check.sh`
- write: `CLAUDE.md`
- write: `tests/card/card_land_queue_cli.rs`
- write: `tests/card/card_land_batch_cli.rs`
- write: `tests/card/card_land_gate_cli.rs`
- write: `tests/card/github_workflow_rules.rs`
- write: `tests/card/release_ci_v4.rs`
- write: `tests/workflow_ci_steps.rs`
- write: `tests/repo_local_check.rs`
- write: `tests/repo_claude_md.rs`
- write: `tests/check_affected_binary_tests.rs`
- write: `.moai/specs/SPEC-20261213-landing-pipeline-waste/spec.md`
- write: `src/check_affected.rs`
- write: `src/ops/check.rs`
- write: `src/heavy_slot.rs`
- write: `src/card/ready_receipt.rs`
- write: `.github/workflows/candidate.yml`
- write: `tests/check_affected_cli.rs`
- write: `tests/check_affected_fail_first.rs`
- write: `tests/check_affected_one_slot.rs`
- write: `tests/card/card_ci_check_cli.rs`
- read-only: `src/gate.rs`, `src/card/ci_check.rs`, `tools/repo_scans.json`

테스트는 임시 저장소·임시 HOME·대역 run source만 써요. 원격에 닿지 않아요.

## Plan

1. (한 것) 개정 1 슬라이스: AC-1~6, 8, 10, 11. `3a6f8d1470`에 랜딩됐어요.
2. 프로필 전환(AC-12): `.moai/project.yaml`. 혼자 랜딩할 수 있어요.
3. `C-926`이 랜딩되고 `C-960`·`C-1026` 예약이 풀린 팁에서 fail-fast 입력(AC-18).
4. 게이트를 사후 검사로 바꿈(AC-13, AC-14): `tip-check.yml` 추가, `land-gate.yml` 삭제, 워크플로 테스트 수정.
5. 샤드 수(AC-17): `release.yml`, `tip-check.yml`. 빨라지는 효과의 대부분이 여기서 나와요.
6. archive 빌드(AC-15, AC-16): `local_check.sh`, `candidate-target.yml`.
7. 프로브(AC-20): `candidate/**`의 임시 워크플로로 재요. head에는 넣지 않아요. 5의 시간과 비교해 샤드 수를 확정해요.
8. 규칙 문장(AC-19): `CLAUDE.md` Flow 7·8·Verify·Leader rules. "Remote checks never block a landing"은 남겨요.
9. 카드 체크와 READY. 지운 테스트를 이유와 함께 적어요(약화 검사가 잡아요).

## Measurements

리더 실측(2026-12-14 03:11~03:15 KST, 결정 340, 원본 `join-c939/target/ci-measure/`): 게이트 중앙값 31분은 Windows 단일 job(1838초, nextest 1233초, 테스트 컴파일 6분)이 정해요. Linux job은 921초예요. `rust-cache`는 한 번도 저장되지 않았어요(`gh cache list`가 비어 있고 로그마다 `No cache found.`). 캐시는 브랜치 범위라 `candidate/*`·`release/*`는 main 캐시만 읽어요. 그래서 run 안에서 한 번 빌드해 archive로 나눠 줘요. 러너 대기는 2~8초라 동시 한도는 병목이 아니에요. 릴리스는 레그를 나눠 33분이고 가장 느린 것은 macOS 레그(1763~1833초)예요. 추정으로 뒤따르는 검사 31분이 12분 안팎이에요. 추정이라 AC-20 프로브의 값을 Result에 표로 남겨요.

아래 표는 초 단위예요. run 48941360228(릴리스, 안 나눔), 49030046267(릴리스, 나눔), 49132686426·49103972126(게이트 Windows).

| OS | 테스트 컴파일 | 안 나눈 테스트 | 지금 샤드당 | job 준비 |
|---|---|---|---|---|
| Linux | 235·335·361 | 1285 | 724·445 (2샤드) | 42~52 |
| Windows | 330~433 | 1233~1574 | 709·797 (2샤드) | 61~63 |
| macOS | 411~663 | 3128 | 1112~1252 (3샤드) | 안 셈 |

가장 느린 샤드 추정은 `T × 1.2 / N`(T는 Linux 1285, Windows 1574)이에요. 30초 규칙만 보면 Linux 7, Windows 8이지만, 느린 테스트(240초 이상)가 바닥이라 전용 샤드로 빼고 잘린 샤드는 Linux 6, Windows 7, macOS 2를 시작값으로 둬요(macOS 동시 5 안). 동시 job 한도 60(Team 플랜, `gh api orgs/modu-ai --jq .plan.name` = `team`, docs.github.com/en/actions/reference/limits, 2026-12-14 읽음) 중 사후 검사 최대 20, 릴리스 30으로 두고 남겨요. 공개 저장소의 표준 러너는 무료예요. 다시 재는 법: `gh run view <id> --json jobs`, `gh run view <id> --log --job <job>`에서 `Finished`와 `Summary [`를 찾아요. archive 만들기·업로드·다운로드·풀기 시간은 재지 않았어요.

## Risks

- 병렬화의 이득은 넓은 run에서 약 1090초 → 850초 추정(미확인)이고 작은 run은 receipt job 빌드(약 2분) 때문에 거의 없어요. `slow` 358초는 최악 값이고 성공 run 12번의 중앙값은 51초예요.
- `clippy`는 지금 `fast` 뒤가 아니라 테스트 단계 전체보다 먼저 돌아요(`src/check_affected.rs`).
- Mac의 heavy slot 한도는 `max` 5·부하 250%예요(150%·auto가 아니에요).
- 겹친 run은 이 프로젝트의 slot 3개 중 2개를 쓰고, 두 nextest가 `spawning-moai` 한도를 두 배로 늘려 부하에서 느려질 수 있어요.
- 카드 push마다 job 3개를 써요. 사후 검사 20·릴리스 30과 함께면 카드 체크 3번쯤부터 대기해요.
- 랜딩 전에 Linux·Windows 전체를 돌리지 않아요. 팁이 움직인 뒤에야 실패를 알아요.
- 실제 run에서만 알 수 있는 것: archive에서 돌린 테스트(`CARGO_BIN_EXE_moai`, `CARGO_MANIFEST_DIR` 경로 의존), archive 크기와 전송 시간, fail-fast run의 결론.
- 빌드를 한 번만 해도 벽시계 시간은 덜 줄 수 있어요. 샤드마다 컴파일하는 지금은 컴파일이 병렬이고, archive는 컴파일·업로드·다운로드가 차례예요(Linux 7샤드 추정 630초 대 310+220+50+전송). 캐시가 저장된 적이 없어 지금은 모든 job이 처음부터 컴파일해요.
- 사후 검사의 트리거는 `NeXT` push뿐이라 원격 복사가 늦거나 빠지면 검사가 늦거나 안 돌아요. `schedule` 트리거는 기본 브랜치(`main`)에서만 돌아서 못 써요. 2026-12-14에 밤새 돌던 랜딩 큐 동안 origin/NeXT가 랜딩 두 번 뒤였고, 리더가 `remote-copy`로 맞췄어요(원인 미확인). 그래서 랜딩 답의 `remote_copy`와 팁을 리더 라운드가 확인해요(REQ-32·33·35·36).
- 랜딩이 몰리면 마지막 팁만 검사해요. 실패 범위는 마지막 초록부터 빨강까지예요.
- fail-fast는 취소된 샤드의 실패를 숨길 수 있어요. 플레이키 테스트는 수정 카드를 만들어요.
- 요구사항이 12개를 넘어 `spec check` 크기 경고가 나와요.

## Decisions

승인 대상에 아래 추천안이 들어 있어요. 다른 선택이면 승인 전에 고쳐요. 개정 1의 D-3~D-7은 그대로예요. D-1·D-2(`stop-on-red`)는 없앴어요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-8 | 이 저장소 프로필만 `land_gate: local`, 제품 기본값은 `actions` 그대로 | 결정 337의 로그가 기본값을 actions로 적어요. 다른 사용자의 동작을 바꾸지 않아요 | 프로필 줄 삭제 |
| D-9 | `land-gate.yml`은 지우고 `ci_gate.rs`의 actions 경로는 남겨요 | 이 저장소는 안 쓰고, 제품 옵션은 유지해요 | 워크플로 복원 |
| D-10 | 결정 339대로 OS마다 한 번 빌드해 archive를 써요. 다만 프로브(7단계)에서 샤드별 빌드보다 짧지 않으면 archive를 빼고 사용자에게 알려요 | 빌드 한 번은 러너 시간은 줄이지만 벽시계는 안 줄 수 있어요 | 샤드마다 빌드 |
| D-11 | 시작값: 잘린 샤드 Linux 6·Windows 7·macOS 2, 여기에 전용 샤드 하나씩. 사후 검사 동시 최대 20, 릴리스 30(Team 60 중 10 이상 남김). 프로브로 확정해요 | 아래 측정. 느린 테스트 240초 이상이 바닥이라 더 나눠도 줄지 않아요 | 숫자 변경 |
| D-12 | macOS도 릴리스에서 archive를 써요 | 코드 경로가 하나예요 | macOS만 기존 방식 |
| D-13 | 사후 검사는 한 번에 하나만 돌리고, 도는 run은 취소하지 않아요 | 뒤 push는 대기 하나만 남아요(GitHub concurrency) | 병렬 허용 |
| D-14 | 빨간불은 새 명령 없이 `CLAUDE.md` 문장과 `gh`로 읽어요 | 가장 작은 변경 | `moai` 명령 추가 |
| D-15 | 샤드 fail-fast는 사후 검사와 릴리스 모두, 같은 target의 샤드 사이에만이에요. 재시도는 릴리스처럼 없어요 | 결정 340의 "샤드 간 fail-fast". 릴리스에서는 취소된 샤드의 실패를 다음 run에서 봐요 | 릴리스만 끄기 |
| D-16 | 릴리스 CI 샤딩과 archive도 이 카드에 둬요(새 카드는 작업 한도 18/18이라 못 열어요). 5·6단계를 랜딩 전환과 나눠 슬라이스로 낼 수 있어요 | 리더 지시(2026-12-14) | 한도가 풀리면 카드 분리 |
| D-17 | Mac에서는 `try_hold`로 두 번째 slot을 기다리지 않고 잡을 때만 겹쳐요. 없으면 지금처럼 차례 | 한 slot을 나누면 slot 코드는 안 바뀌지만 얻는 게 적어요. 이 저장소의 카드 체크는 Actions라 Mac은 주로 폴백이에요 | 겹침 끄기 |
| D-18 | `--card` run만 겹쳐요. 전체 run과 랜딩 차이분은 차례 | 범위를 좁혀요 | 전체로 확대 |
| D-19 | 겹칠 때만 clippy는 `target/clippy`를 써요(`CARGO_TARGET_DIR`는 안 정해요). 디스크 추정 0.2~0.5 GB, 미확인 | 안 나누면 `.cargo-lock` 때문에 서로 기다려요 | 같은 폴더 |
| D-20 | 한 갈래가 실패하면 도는 단계는 끝내고 새 단계를 시작하지 않아요 | 죽이면 빠르지만 위험 경로 변경이 돼요 | 즉시 종료 |
| D-21 | part 합치기는 워크플로의 receipt job이 해요. 옛 설치 moai는 part를 receipt로 읽지 않아요 | `ci-check` 안에서 합치면 job 하나를 아끼지만 다음 설치 전까지 카드 체크가 깨져요 | ci-check에서 합치기 |
| D-22 | 병렬화는 개정 2에 두되 따로 슬라이스로 랜딩해요. `C-815`·`C-862`(check_affected.rs·heavy_slot.rs)·`C-960`(candidate.yml)이 랜딩되거나 풀린 뒤 시작해요 | 결정 341. 새 카드는 작업 한도 때문에 못 열어요 | 한도가 풀리면 분리 |

이 개정이 바꾸는 승인 요구: `SPEC-20261212-land-gate-ci` REQ-11·12·17은 `land-gate.yml`과 함께 없어져요. `SPEC-20261212-release-ci-time` REQ-1(수), REQ-3~6(doctest·smoke를 빌드 job으로), REQ-23(archive 업로드), REQ-21(archive 입력)이 바뀌고 REQ-11은 부를 곳이 없어져요. `SPEC-20261207-release-ci-v4` REQ-8("NeXT push는 run 없음")은 `NeXT`에서 뒤집히고 REQ-7("업로드 없음")은 넓어져요.

## Result

첫 슬라이스(리더 지시, 2026-12-14): 커밋 `2f69ff0c8d`(AC-10 고정 테스트)와 `919783fa1e`(빨간 head 기억과 취소 판정)예요. 베이스는 `1c6db3461d`예요.

- 구현: REQ-1~8(`card.gate_red` 기록과 `land-queue`의 `gate_red:` 예외), REQ-12~14(Linux 실패 뒤 취소된 run은 red), REQ-15(고정 테스트). 재시도(`TRY n PASS`)로 통과한 테스트는 실패로 세지 않아요.
- 알려진 동작: 손으로 랜딩했지만 `review`에 남은 카드의 기록된 head는 `landed_open` 대신 `gate_red:`로 보여요. 탈락 판정(probe) 목록이 잘리면 적게 기록해요.
- docs-inbox 파일은 `/docs/`가 비공개라 커밋하지 않았어요(리더 결정).
- 랜딩: `3a6f8d1470`(head `a16b19ae78`). 리뷰 노트 15144가 PASS이고 기준 2를 열어 뒀어요.
- 2단계(AC-12, 2026-12-14): `.moai/project.yaml`에 `work_flow.land_gate: local`을 넣고 `repo_claude_md`의 `this_repository_lands_on_the_local_check`로 고정했어요(저장소 파일 읽기가 이미 선택 표에 있는 파일이에요). 줄을 빼면 그 테스트가 실패해요. 설계의 나머지(워크플로, 카드 체크 병렬화)는 선행 카드가 랜딩된 뒤 이어요.
- **REQ-16·AC-12 대체(사용자 결정 2026-12-14 12:29 KST, 결정 기록 "되돌려라"):** `work_flow.land_gate: local` 줄을 지워 GitHub 랜딩 게이트(기본값)로 되돌렸어요. 로컬 게이트가 임시 폴더 워크숍과 리더 세션 환경에서 `hook_path_boundary_cli`·`hooks_cli`를 늘 실패시켜 2시간 동안 한 장도 랜딩하지 못했어요. AC-12의 verify는 새 테스트를 가리켜요. 요구 문장은 승인 digest에 묶여 있어 고치지 않았어요. 문장을 바꾸려면 새 승인이 필요해요.
- 이 결정 때문에 D-9(`land-gate.yml` 삭제)와 4단계(게이트를 사후 검사로 바꿈)는 그대로 실행하면 랜딩 게이트가 없어져요. 개정 3에서 다시 정할 때까지 시작하지 않아요.
