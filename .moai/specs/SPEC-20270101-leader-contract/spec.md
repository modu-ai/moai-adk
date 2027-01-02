---
id: SPEC-20270101-leader-contract
title: "1단계: 리더는 프로젝트 루트의 기준 브랜치에서만 일을 시작하고, 정해진 간격과 사건마다 우선순위를 다시 매겨요"
status: approved
revision: 3
created: 2027-01-01
approval: {by: user, at: 2027-01-01, basis: "2027-01-01 19:16 KST 사용자 선택, 리더 채팅", digest: "sha256:38d3224b5fb4a3a732c3167afc5c73dcacf4b9fc6f3f3eea4baad8fbe6e176b1"}
---

# 1단계: 리더는 프로젝트 루트의 기준 브랜치에서만 일을 시작하고, 정해진 간격과 사건마다 우선순위를 다시 매겨요

## Intent

### 배경

- 사용자는 2027-01-01에 정했어요. 리더는 오케스트레이션만 하고 루트의 기준 브랜치에 있어요. 리더는 재촉 없이 정기와 사건 때마다 우선순위 목록 하나를 갱신해요(초기 권장 10분).
- 같은 날 다른 프로젝트의 리더가 카드 워크트리에서 시작하거나 재개됐고, 보호 훅이 루트 복귀를 거부했어요(정본 rev42).
- 뒤의 2단계는 `SPEC-20270101-leader-priority`예요. 1단계만 따로 승인하고 구현할 수 있어요.

### 지금 동작

NeXT `e08854c491`에서 읽었어요. 재현은 하지 않았어요.

| 확인한 것 | 지금 | 근거 |
| --- | --- | --- |
| `-l` 새 시작과 재개의 자리 확인 | 없음 | `src/main.rs:1381`, `src/session.rs:1429-1442` |
| 리더 등록·갱신 | 세션 id와 다른 리더만 확인. 위치, 브랜치, 카드 예약은 안 봄 | `src/leader_round/registration.rs:110` |
| 등록이 거절됐을 때 | 리더 글은 `conflict`에서만 멈춤 | `skills/moai/workflows/leader.md` |
| `stale_base` 안내 | 리더에게 "네 워크트리에서" 풀라고 해서 워크트리로 보냄 | `skills/moai/workflows/leader.md:33` |
| 리더 창 찾기 | 이름이 정확히 `leader`인 항목만. `leader-<project>`는 `none` | `src/card/orchestrate.rs:524` |
| 라운드 간격 | 20분 | `skills/moai/references/internal/loop.md:14` |
| 우선순위 목록 | 리더 글에 없음 | `skills/moai/workflows/leader.md` |

## Docs

- 리더 일은 프로젝트의 기본 체크아웃, 프로필의 통합 브랜치, 카드 예약이 없는 세션에서만 시작해요. 런처는 `-l` 새 시작과 재개를 이름을 잡기 전에 거절해요. 일반 세션에서 `/moai leader`를 친 경우와 워크트리로 돌아가는 재개는 등록·갱신이 거절하고, 리더는 거기서 멈춰요. 통합 브랜치를 적지 않은 프로젝트는 브랜치를 확인하지 않아요.
- 잘못 시작된 리더의 복구 순서예요. 지금 있는 명령만 써요.
  1. 위치를 확인해요: `git rev-parse --git-dir --git-common-dir`, `git branch --show-current`, `moai card next`.
  2. 미커밋 변경이 있으면 그 워크트리에서 경로를 지정해 커밋해요. 훅이 거절하면 거기서 멈춰요. `stash`와 `reset`은 쓰지 않아요.
  3. 카드가 있으면 상태를 `moai card note`로 남겨요.
  4. 카드를 가졌으면 받을 레인에 `moai card handoff`로 넘기고, 받을 레인이 없으면 `moai card release`로 돌려놓아요.
  5. `moai session-register --show`로 instance를 읽고 `--release`로 등록을 풀어요.
  6. `/exit`로 끝내요. 워크트리를 지울지 물으면 유지해요.
  7. 루트에서 브랜치를 확인하고 `moai cc -l`을 `-r`, `-c` 없이 새로 시작해요. 루트가 다른 브랜치면 사용자가 변경을 확인한 뒤 전환해요.
  8. 이미 죽은 세션의 예약은 새 리더가 지금의 `moai card release --by leader`(미커밋이 있으면 먼저 `moai card rescue`)로 정리해요. 지우거나 옮기지 않아요.
- `stale_base`의 충돌 해결은 통합 담당 레인에 보내요. 리더는 그 결과 tree로 랜딩 명령만 쳐요. 검수와 관문은 그대로예요.
- 리더는 설정된 간격(없으면 10분)과 사건(운영 장애, 가까운 마감, 새 판정, 끝난 카드) 때 다시 판정해요. 타이머는 하나예요.
- 우선순위 목록은 하나예요. 긴급·지금·다음·보류로 나누고 담당, 막힘, 증빙, 다음 결정, 순서가 바뀐 이유를 적어요. 프로젝트 상태 폴더의 추적하지 않는 파일에 둬요. 순서는 운영 중단·데이터 보호·실사용 차단, 배포된 것의 작은 수정, 시한 있는 일, 독립 배포 가능한 완료 변경, 새 기능·구조 개선이에요.
- 역할 창(팩토리)이 켜진 프로젝트의 `ready` 기록, 배정 차단, 잘못된 자리의 인계, 되돌림 질문, 빌드 배정은 `SPEC-20270101-factory-role-start`의 REQ-52~59가 맡아요. 이 SPEC은 되풀이하지 않고, 팩토리를 켜지 않은 프로젝트와 시작·재개·등록 경로를 맡아요.

## Non-goals

- 우선순위 변경 명령, 마감·결함 표시, 릴리스 후보, 통합 역할과 `rescue`의 대상 변경은 2단계예요.
- 보호 훅을 바꾸지 않아요. 시작한 뒤의 `EnterWorktree`와 `git switch` 차단은 약속하지 않아요. `EnterWorktree`가 PreToolUse 훅을 타고 거절이 먹는지 실제 화면에서 잰 뒤(R1) 따로 정해요.
- 검증하지 않은 `--fork-session` 재개는 복구 절차에 넣지 않아요.
- 팩토리의 역할 창 배치와 역할 시작은 다루지 않아요.
- 독립 리뷰, 승인, 필수 관문은 바꾸지 않아요.

## Requirements

- REQ-1: The launcher shall refuse a leader start or resume run from a linked worktree or from a branch other than the profile's integration branch, before it claims a name or writes a file, naming the failed condition and the recovery steps.
- REQ-2: The leader registration and renewal shall refuse those two places and a session that holds a card reservation, with the failed condition and the recovery steps named and nothing written.
- REQ-3 (REQ-1, REQ-2): IF the checkout, the branch or the reservation cannot be read, THEN the launcher shall refuse and report it as unread, never as correct.
- REQ-4: Where the profile names no integration branch, the two refusals shall leave the branch unchecked and keep the other conditions.
- REQ-5: The leader guidance shall recover a leader that stands in the wrong place by keeping all work, changes and input, ending that session and its registration and starting the same role anew in the primary checkout, with no hook turned off, no forced move and no delete.
- REQ-6: Where the factory is off, the card ledger shall refuse `card take` and `card accept` from the confirmed leader session.
- REQ-7: The round plan shall find the leader entry by its mode and live lease, whatever its name.
- REQ-8: The round plan shall report, as an attention item, a registered leader whose window is no longer in the primary checkout on the integration branch.
- REQ-9: The leader guidance shall re-evaluate all active work at the profile's round interval, ten minutes when none is set and no other interval stated, before the first dispatch and at once on an operating failure, a near deadline, a new verdict or a finished card, with one timer and no second dispatch of the same work.
- REQ-10: The leader guidance shall keep one priority list of urgent, now, next and hold work that names the holder, the block, the evidence, the next decision and the reason of each order change.
- REQ-11: The leader guidance shall stop before any leader work on every refusal of the registration or the renewal, not on a conflict alone.
- REQ-12: The leader guidance shall send the conflict resolution of a moved tip to the integration lane and keep the leader out of every worktree.

## Acceptance

- AC-1 (REQ-1, REQ-3, REQ-4): in temporary repositories with a fake host, `-l` starts in the primary checkout on the integration branch, whatever its name, and `-l`, `-l -r <id>` and `-l -c` are refused from a linked worktree, another branch and an unreadable git folder, with no name claim, registry entry, file or process · verify: `cargo nextest run --locked --offline --test leader_place_cli launch`
- AC-2 (REQ-2, REQ-3, REQ-4): registration and renewal are refused from a linked worktree, another branch and a session that holds a card, the entry stays as it was, and both succeed in the primary checkout · verify: `cargo nextest run --locked --offline --test leader_place_cli register`
- AC-3 (REQ-2, REQ-5, REQ-6): the confirmed leader's take and accept are refused with the ledger unchanged, a lane still starts with `-a`, takes a card and commits, and the hand-over, release and new registration in order keep the uncommitted change, the worktree and the branch · verify: `cargo nextest run --locked --offline --test leader_place_cli recovery`
- AC-4 (REQ-7, REQ-8): a leader registered as `leader-demo` is found, and after a branch switch the plan names the attention item · verify: `cargo nextest run --locked --offline --test leader_place_cli plan`
- AC-5 (REQ-5, REQ-9, REQ-10, REQ-11, REQ-12): the shipped texts carry the recovery steps in order, the events, the default interval, the list fields, the stop on any refusal and the hand-over of the resolution, and no text says 20 minutes, resolve in your own worktree or `--fork-session` · verify: `cargo nextest run --locked --offline --test leader_contract_text guidance`
- AC-6 (REQ-1, REQ-5): with the built binary in a temporary project on a real screen, a start from a card worktree prints the refusal and the steps and the start from the primary checkout that follows them succeeds · verify: manual — the captured output of both starts in `## Result`
- AC-7 (REQ-5, REQ-11): on a real screen, the folder a leader that ended in a worktree returns to on resume and that it stops after the refused registration (R2), whether it can leave the worktree (R3) and that the exit question keeps the worktree (R4) are each recorded as observed, and R1 is measured and recorded for the later choice · verify: manual — the captured screens of R1 to R4 in `## Result`

## Scope

- write: `src/main.rs`, `src/session.rs`, `src/lane_registry.rs`, `src/leader_round/registration.rs`, `src/ops/session_register.rs`, `src/card/orchestrate.rs`, `src/card/command.rs`, `src/card/dispatch.rs`, `src/ops/card.rs` (공유 파일)
- write: `skills/moai/workflows/leader.md`, `skills/moai/references/internal/loop.md`, `skills/moai/references/internal/leader-io.md`
- write: `tests/leader_place_cli.rs`, `tests/leader_contract_text.rs` (new), `tests/card/orchestrate_cli.rs`, `tests/launcher_role_flags.rs` (워크트리에서 `-l`을 허용하던 기대를 거절로 바꿔요), `tests/leader_registration_cli.rs`, `tests/fixtures/help/*.txt` (공유 파일)
- write: `src/leader.rs`, `src/profile.rs` (공유 파일), `tests/token_rules_text.rs`, `tests/leader_route.rs`
- write: `tests/worktree_landing_remove.rs`, `tests/card_cleanup_outbox_cli.rs`, `tests/gate_finish_verdict_cli.rs`, `tests/leader_lease_renew_cli.rs`, `tests/card/card_hold_gate_cli.rs`, `tests/card/card_next_self_pull_cli.rs`, `tests/card/card_land_sync_cli.rs`, `tests/card/card_land_batch_cli.rs`, `tests/card/card_wip_limit.rs` (리더가 서는 브랜치만 프로필에 맞춰요)
- write: `tests/card/card_finish_cli.rs`, `tests/card/card_small_cli_gaps_cli.rs`, `tests/card/card_land_docs_cli.rs`, `tests/card/card_review_brief_cli.rs`, `tests/card/land_overlap_notice_cli.rs` (리더가 서는 브랜치를 프로필에 맞추고, `card take`는 리더가 아닌 세션이 해요. 단언은 그대로예요)
- write: `tests/launcher_autocompact.rs`, `tests/session_adopt_windows_cli.rs`, `tests/session_id_source.rs`, `tests/session_registry_cli.rs` (리더를 세우는 준비만 새 규칙에 맞춰요. 단언은 그대로예요)
- write: `tools/repo_scans.json` (공유 파일, 새 글 테스트를 파일 읽기 검사에 등록해요)
- write: `.moai/specs/SPEC-20270101-leader-contract/spec.md`
- read-only: `src/hook_bash_boundary.rs`, `src/hook_guards.rs`, `CLAUDE.md`, `CLAUDE.local.md`
- forbidden: changing a protection hook; weakening a gate; a project name, a version or a machine path in the shipped texts

## Plan

새 카드를 만들지 않아요. 리더·레인 흐름 문서의 불일치를 맞추는 기존 초안 카드에 1단계를 연결해요.

1. 리더 창 찾기 결함(AC-4의 앞부분). 가장 작아요.
2. 등록·갱신의 관문, 그다음 런처의 거절과 `card take` 거절(AC-1~3). 시작을 막는 경로라 위험 경로 실행 증빙(AC-6)과 tier 2 리뷰가 필요해요.
3. 글: 거절 때 멈춤, 복구 순서, 통합 담당 레인, 간격, 사건, 목록(AC-5).
4. 실제 화면 확인(AC-6, 7).

## Risks

- 거절이 잘못되면 리더를 아예 시작하지 못해요. 거절 문장에 복구 절차를 넣고, 픽스처로 통과하는 경우를 함께 확인해요.
- 재개가 어느 폴더로 돌아갈지 런처가 미리 아는 방법은 코드에서 찾지 못했어요. 그 경우는 등록 거절과 글의 멈춤에 기대고, 세션 자체는 떠 있어요.
- 시작한 뒤 세션이 워크트리나 다른 브랜치로 옮겨 가는 것은 막지 않고 알리기만 해요.
- 지금 워크트리에서 `-l`을 쓰던 사람은 거절을 만나요. 이름은 계속 기본 체크아웃의 것이에요.

## Interview

- Q1: D-1부터 D-3의 기본값으로 진행할지 → A: 아직 답을 받지 않았어요.

## Decisions

답이 비어 있으면 기본값이에요.

| Id | Decision | Options and default | Basis |
| --- | --- | --- | --- |
| D-1 | 자리가 어긋난 리더를 어떻게 하나 | **A 시작·재개·등록을 거절해요(기본값)** / B 경고만 하고 새 배정을 멈춰요 | A는 사용자가 정한 "시작 전에 막기"예요. B는 지금 도는 흐름을 덜 막아요 |
| D-2 | 우선순위 목록의 자리 | **A 프로젝트 상태 폴더의 추적하지 않는 파일 하나(기본값)** / B 장부 노트 | A는 지금 코드 없이 시작할 수 있어요. 2단계의 `leader brief` 네 그룹이 이 파일의 원본이 돼요 |
| D-3 | 통합 브랜치를 적지 않은 프로젝트 | **A 브랜치는 확인하지 않고 워크트리와 예약만 봐요(기본값)** / B 기본 브랜치를 기준 브랜치로 봐요 | A는 설정하지 않은 프로젝트의 리더를 새로 막지 않아요 |

## Result

2027-01-02, 레인 `agent-dev-06`. 기준 `2cb571e7ee93d50928f3e6a3728801e7dcf408b1`, 코드·테스트 head `afb5a5ddd131159d2c45fad982c34f91f3fcef3a`. 푸시하지 않았어요.

### 인수 기준

| AC | 상태 | 확인한 것 |
| --- | --- | --- |
| AC-1 | 충족 | `cargo nextest run --locked --offline --test leader_place_cli launch` exit 0, 3/3 (`b6cd714eca`) |
| AC-2 | 충족 | `... --test leader_place_cli register` exit 0, 2/2 (`c821831a6d`) |
| AC-3 | 충족 | `... --test leader_place_cli recovery` exit 0, 3/3. `card release`와 `card handoff` 두 경로를 모두 확인해요 (`afb5a5ddd1`의 테스트) |
| AC-4 | 충족 | `... --test leader_place_cli plan` exit 0, 1/1 (`c821831a6d`) |
| AC-5 | 충족 | `cargo nextest run --locked --offline --test leader_contract_text guidance` exit 0, 4/4 (`c821831a6d`) |
| AC-6 | not_run | 실제 화면에서 확인하지 않았어요. 보조 증빙만 있어요: 빌드한 바이너리로 임시 프로젝트에서 `moai cc -l --dry-run`을 실행하니 카드 워크트리는 exit 1(실패한 조건과 복구 절차 출력), 기본 체크아웃은 exit 0이었어요 |
| AC-7 | not_run | 실제 화면의 R1~R4를 관찰하지 않았어요 |

- AC-1: met — `cargo nextest run --locked --offline --test leader_place_cli launch` exit 0, 3/3 (`b6cd714eca`). `08c449bed4`의 GitHub 카드 검사(실행 53198846689, Linux)에서도 3/3 통과.
- AC-2: met — `... --test leader_place_cli register` exit 0, 2/2 (`c821831a6d`). 실행 53198846689에서도 2/2 통과.
- AC-3: met — `... --test leader_place_cli recovery` exit 0, 3/3 (`afb5a5ddd1`의 테스트). 실행 53198846689에서도 3/3 통과.
- AC-4: met — `... --test leader_place_cli plan` exit 0, 1/1 (`c821831a6d`). 실행 53198846689에서도 1/1 통과.
- AC-5: met — `cargo nextest run --locked --offline --test leader_contract_text guidance` exit 0, 4/4 (`c821831a6d`). 실행 53198846689에서도 4/4 통과.
- AC-6: not_run — 실제 화면에서 확인하지 않았어요. 임시 프로젝트의 `moai cc -l --dry-run` 결과(카드 워크트리 exit 1, 기본 체크아웃 exit 0)는 보조 증빙이에요.
- AC-7: not_run — 실제 화면의 R1~R4를 관찰하지 않았어요.

`afb5a5ddd1`에서 `--test leader_place_cli` 전체 9/9 exit 0, `cargo fmt --all -- --check` exit 0, `moai spec check` 오류 0·경고 0이에요. clippy(`-D warnings`)는 `b6cd714eca`에서 `--lib --bins --tests` exit 0, `afb5a5ddd1`에서 `--test leader_place_cli` exit 0이에요.

### 넓은 테스트

- `b26583e9ab`: `--test card`와 관련 대상 72개, 3865개 중 3840 통과, 25 실패, 4 건너뜀(exit 100). 25개는 준비 과정이 새 규칙과 어긋난 것 23개, 일반 폴더에서 리더 시작이 막힌 결함 2개였어요.
- 수정 뒤에는 실패한 테스트와 수정이 닿는 테스트만 다시 돌렸어요: 155개 중 153 통과(exit 100), 남은 2개를 고친 뒤 16개 중 15 통과(exit 100), 남은 1개를 고친 뒤 3/3 통과(exit 0). 72개 대상 전체는 다시 돌리지 않았어요.

### 뮤턴트

| 테스트 (`leader_place_cli`, M12는 lib) | 뺀 코드 | exit |
| --- | --- | --- |
| launch_is_refused_from_a_worktree_another_branch_and_an_unreadable_folder | M1 런처의 자리 확인 | 100 |
| register_and_renewal_are_refused_off_the_place_and_keep_the_entry | M2 링크 워크트리 비교 | 100 |
| register_and_renewal_are_refused_off_the_place_and_keep_the_entry | M3 브랜치 비교 | 100 |
| launch_is_refused_from_a_worktree_another_branch_and_an_unreadable_folder | M4 읽지 못하면 통과. 처음에는 살아남아(exit 0) `check_place` 단언을 더했어요 | 100 |
| register_and_renewal_are_refused_off_the_place_and_keep_the_entry | M5 등록의 자리 확인 | 100 |
| register_is_refused_for_a_session_that_holds_a_card_or_when_unread | M6 카드 예약 확인 | 100 |
| recovery_the_leader_takes_and_accepts_no_card_and_a_lane_does | M7 `take` 거절 | 100 |
| recovery_the_leader_takes_and_accepts_no_card_and_a_lane_does | M8 `accept` 거절 | 100 |
| plan_finds_a_leader_by_mode_and_names_it_after_a_branch_switch | M9 mode 대신 이름으로 찾기 | 100 |
| plan_finds_a_leader_by_mode_and_names_it_after_a_branch_switch | M10 주의 항목 | 100 |
| launch_without_an_integration_branch_leaves_only_the_branch_unchecked | M11 저장소가 아닌 폴더의 통과 | 100 |
| profile::leader_round_interval_is_optional_and_never_zero | M12 간격 0 거절 | 100 |

`leader_contract_text`의 `guidance_` 4개는 글을 고정하는 테스트라 코드 관문 뮤턴트가 없어요.

### 남은 것과 어긋남

- `tests/card_cleanup_outbox_cli.rs`와 `tests/worktree_landing_remove.rs`는 `08c449bed4`에서 리더 등록 준비만 고쳤고(단언 그대로), 실행 53198846689에서 37/37, 55/55 통과했어요. 같은 실행의 카드 검사는 result=PASS예요. not_run: AC-6, AC-7, windows_clippy, Windows·macOS.
- `CLAUDE.md`의 "pins a card to a lane" 문장: 이 문장과 어긋남, 사용자 결정 대기. `skills/moai/workflows/leader.md` 3단계의 "pin (`card offer --to`)"도 같아요. REQ-6에서 리더는 카드를 가질 수 없어 핀을 할 수 없어요.
- REQ-6은 `take`와 `accept`만 막아요. `card handoff`·`adopt`·`reclaim`으로 리더가 카드를 받으면 다음 등록 갱신이 REQ-2로 거절돼요.
- `leader.round_interval_secs`를 적은 프로필은 이 키를 모르는 이전 바이너리가 거절해요(`deny_unknown_fields`를 코드로 확인, 실행하지 않음).
- 위에 `.git`이 하나도 없는 폴더에는 확인할 체크아웃이 없어 리더를 시작할 수 있어요. `.git`이 깨졌거나 읽을 수 없으면 거절해요.
- 테스트 준비를 바꾼 파일은 리더가 서는 브랜치나 폴더, 카드를 잡는 세션만 바꿨어요. 단언은 지우거나 느슨하게 하지 않았어요. `launcher_role_flags`의 워크트리 `-l` 기대는 REQ-1대로 거절로 바꿨어요.
- `launcher_autocompact`, `session_adopt_windows_cli`, `session_id_source`, `session_registry_cli`는 범위에 적기 전에 고쳐 커밋했고, 뒤에 Scope와 카드 범위에 더했어요. 승인 digest는 그대로예요.
