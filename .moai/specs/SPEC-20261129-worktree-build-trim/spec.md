---
id: SPEC-20261129-worktree-build-trim
title: "The worktree clean-up trims the build folders of landed worktrees under .claude/worktrees and never removes them"
status: approved
revision: 2
created: 2026-11-29
approval:
  by: user
  at: 2026-11-29
  basis: "사용자가 리더 대화의 질문에서 직접 고른 답(리더의 카드 노트 11319): \"승인, 위험 세 가지는 막기\", 대상 SPEC-20261129-worktree-build-trim. 위험 세 가지를 막도록 고친 revision 2 가 그 선택을 담았음을 리더가 확인했어요(카드 노트 11322). 레인 moai-adk-agent-hana 가 리더 요청으로 옮겨 적었어요"
  digest: "sha256:196dbbc54bf58fd2796766d3660297780608b93ca50f058ff3bfe4ed12075276"
parent: null
---

# The worktree clean-up trims the build folders of landed worktrees under .claude/worktrees and never removes them

## Intent

2026-11-29 에 디스크 여유가 테스트 하한(15%) 밑으로 두 번 떨어졌어요. `.claude/worktrees` 아래 빌드 결과물이 약 826GiB 였는데 `worktree-gc-plan` 은 그 자리를 `preserved_location` 과 `budget_spent` 로만 답하고 `trim` 후보를 0개 냈어요(리더 기록 `target/leader/gc-plan.json`: remove 1, trim 0, skip 788). 리더는 손으로 `cargo clean --profile dev` 를 67번 했어요.

이 SPEC 은 `SPEC-20261122-worktree-place` 의 후속이에요. `worktree-gc-plan` 과 `worktree-gc-apply` 가 랜딩된 `.claude/worktrees` 워크트리의 cargo 빌드 폴더만 지울 수 있게 해요. 워크트리와 브랜치, 노트와 로그는 남아요.

사용자는 revision 1 을 보고 "승인, 위험 세 가지는 막기"를 골랐어요(리더의 카드 노트 11319). 이 글(revision 2)은 그 세 가지를 막아요: 커밋이 없는 워크트리는 건너뛰고(REQ-11), 카드 예약이 있는 브랜치의 워크트리도 건너뛰고(REQ-3), 노트가 있을 수 있는 폴더에서는 cargo 가 만든 하위 폴더만 지워요(REQ-2).

이 SPEC 의 승인은 `SPEC-20261123-worktree-slots` D-8 의 선택지 (a)(이 저장소의 `.claude/worktrees/` 를 안전 기준 아래 대상으로 삼기)를 **trim 전용으로 좁혀** 사용자가 고르는 승인이에요. `.claude/worktrees` 아래 워크트리의 제거(`remove`)는 계속 하지 않아요.

지우는 대상을 넓히므로 tier 2 로 다뤄요(리더 결정, 2026-11-29). 도구가 답한 바닥은 이와 달라요: SPEC 만 든 head `e8d3809edc` 에 `moai bundle check` 는 `audit_floor: 0` 을 답했고, `skills/moai/references/audit.md` 의 경로 바닥 목록에는 `.moai/specs/` 도 `src/worktree_gc` 도 없어요. 코드 head 의 바닥은 제출 때 다시 재요.

## Interview

- Q1: 어느 SPEC 에 쓰나요? → A: 새 SPEC 으로 써요. `SPEC-20261122-worktree-place` 를 개정하면 승인된 개정 8 의 승인 블록이 빠지고, 리뷰 중인 같은 SPEC 의 다른 카드가 draft 를 보게 돼요(리더 결정, 2026-11-29).
- Q2: 랜딩의 자동 정리도 `.claude/worktrees` 를 trim 하나요? → A: 아니요. 자동 정리는 지금 그대로 두고 두 명령만 후보를 내요(리더 결정, 2026-11-29).
- Q3: revision 1 의 위험 세 가지(커밋이 없는 새 워크트리, `--worktree` 없이 예약한 카드의 워크트리, `--target-dir` 폴더 안의 노트)를 어떻게 하나요? → A: "승인, 위험 세 가지는 막기"(사용자 선택, 리더의 카드 노트 11319). 승인 대상은 세 가지를 막도록 고친 글이에요.

## Non-goals

- `.claude/worktrees` 아래 워크트리나 브랜치의 제거.
- 랜딩의 자동 정리(`card land` 가 확인 없이 부르는 정리)의 삭제 범위 변경. "랜딩이 자기 카드 워크트리의 빌드 결과물을 자동으로 trim" 은 사용자가 따로 고를 수 있는 선택지이고 이 SPEC 에 들어 있지 않아요.
- `worktree-gc-apply` 의 사용자 확인 절차, 권한 참조, digest 일치 확인의 변경.
- 다른 자리의 cargo 출력 판정 규칙(`split_target`) 변경.
- Go 세대 폴더, Codex 워크트리, 고정 슬롯의 취급 변경.
- `optimize.plan` 과 `hygiene` 이 쓰는 계획의 변경.

## Requirements

- REQ-1: Where a linked worktree sits directly in the primary checkout's `.claude/worktrees/` folder and is no fixed slot, the commands `worktree-gc-plan` and `worktree-gc-apply` shall answer it only `trim` or `skip` and never `remove`.
- REQ-2: When such a worktree is merged into the integration ref, has a commit of its own, is free of tracked changes, claims, locks, nesting, processes and open files, is unchanged within the recent-change window and holds a cargo build folder, the plan shall answer `trim` with no reason and with only its cargo build folders in `trim_paths`, a cargo build folder being a real folder that holds a `.cargo-lock` file at `target/<name>` or `target/<name>/<name>` with no link on the way.
- REQ-3 (REQ-2): If a live reservation names such a worktree by its path or by its checked-out branch, or it has a process working inside it, a file held open inside it, a tracked change or a HEAD the integration ref does not contain, then the plan shall answer `skip` with the reason of each condition that held.
- REQ-4: If the process table, the open-file table, the claim ledger, the ignored-file census or the HEAD log cannot be read, then the plan shall answer `skip` for such a worktree and name which check was unavailable.
- REQ-5: The plan shall keep answering `preserved_location` for every other worktree under a `.claude/worktrees/` path (a deeper path, a nested one or another folder's), for fixed slots, for the Go generation folder and for Codex worktrees.
- REQ-6: The landing cleanup shall keep answering `preserved_location` for every worktree under `.claude/worktrees/` and delete nothing there.
- REQ-7: While one run cannot examine every worktree, the commands `worktree-gc-plan` and `worktree-gc-apply` shall examine first the worktrees that hold a cargo build folder, the oldest change in whole days first and, within one day, the one with more entries in its `deps` folders first, keeping the listing order among equals.
- REQ-8: The commands `worktree-gc-plan` and `worktree-gc-apply` shall decide every worktree they examine before they measure any `trim_bytes`, so that measuring sizes never turns a worktree into `budget_spent`.
- REQ-9: Where a worktree in that place holds no cargo build folder, the plan shall answer `skip` with `no_build_output` without counting it against `--max-checked`.
- REQ-10: The worktree clean-up shall read a relative worktree path of a reservation against the primary checkout.
- REQ-11 (REQ-2): If the last line of the HEAD log of such a worktree that moved HEAD to another commit does not record a commit made in that worktree, then the plan shall answer `skip` with `no_own_commit`.
- REQ-12: The command `worktree-gc-apply` shall read the claims of such a worktree by its path and by its branch again right before it acts on it.

## Acceptance

- AC-1 (REQ-1, REQ-2): in a temporary repository, a landed, idle, unreserved worktree directly in `.claude/worktrees/` that made its own commit is planned `trim` with its cargo build folders only, also when it holds nothing else and also when the integration ref took its head by a fast-forward; the apply removes those folders and leaves a `target/<name>/` note, a note beside the build folder of a separate target folder, `target/tmp`, the top-level files of `target/`, an untracked file, the worktree and its branch · verify: `cargo nextest run --locked --offline --test worktree_gc_claude_place -E 'test(/^trim_/)'`
- AC-2 (REQ-3, REQ-4, REQ-10): in a temporary repository, each of a reservation that names the path (also recorded as a relative path, with the plan run from another folder), a reservation that names only the branch, a process inside, an open file, a tracked change, an unmerged HEAD and an unreadable process, open-file or claim table gives `skip` with its reason, and the apply deletes nothing there · verify: `cargo nextest run --locked --offline --test worktree_gc_claude_place -E 'test(/^skip_/)'`
- AC-3 (REQ-5): a deeper path under `.claude/worktrees/`, a fixed slot and a worktree under another folder's `.claude/worktrees/` stay `preserved_location` · verify: `cargo nextest run --locked --offline --test worktree_gc_claude_place -E 'test(/^keep_/)'`
- AC-4 (REQ-6): the three existing landing-cleanup tests of the preserved place pass unchanged · verify: `cargo nextest run --locked --offline --test card --test worktree_cleanup_triggers --test card_cleanup_outbox_cli -E 'test(/preserved_place|the_safe_criteria_keep/)'`
- AC-5 (REQ-12, REQ-1): a claim by path or by branch, a process or an open file that appears after the plan makes the apply refuse that worktree, and a changed set of build folders makes the plan stale · verify: `cargo nextest run --locked --offline --test worktree_gc_claude_place -E 'test(/^apply_/)'`
- AC-6 (REQ-7, REQ-8, REQ-9): with more worktrees than `--max-checked`, the ones with the oldest build folders are examined first, the larger of two of one day before the smaller, one without a build folder takes no examination, and a next run with `--cursor <next_cursor>` over unchanged worktrees starts after that path in the same order · verify: `cargo nextest run --locked --offline --test worktree_gc_claude_place -E 'test(/^budget_/)'`
- AC-7 (REQ-11, REQ-4): a new worktree without a commit, a worktree switched to a new branch at the integration tip, a checkout of a landed head in which no commit was made and a worktree whose HEAD log cannot be read are each `skip` with their reason · verify: `cargo nextest run --locked --offline --test worktree_gc_claude_place -E 'test(/^own_/)'`

## Scope

- write: `src/worktree_gc.rs` (the trim-only rule behind a plan option that is off by default, the build-folder list, the own-commit check, the branch claim, the open-file check, the examination order, the size pass, the relative reservation path), `src/ledger/reservation.rs` (one read-only query of the branches of live reservations), `src/ops/worktree_gc_plan.rs` and `src/ops/worktree_gc_apply.rs` (turn the option on), `tests/worktree_gc_claude_place.rs` (new), `tests/worktree_gc.rs`, `docs/design-review/appendix/operations/worktree_gc_plan.md`, `docs/design-review/appendix/operations/worktree_gc_apply.md`, `docs/rust-product-path.md`, `.moai/specs/SPEC-20261129-worktree-build-trim/spec.md`
- write: 승인받아 바꾸는 기존 테스트는 하나예요. `tests/worktree_gc.rs` 의 `a_worktree_under_claude_worktrees_is_preserved` 는 `.claude/worktrees` 의 새 워크트리(커밋 없음)를 `skip preserved_location` 으로 답한다고 못 박아요. 같은 픽스처에서 새 테스트는 `skip` 이고 `remove` 가 아니며 이유가 `no_own_commit` 임을 못 박아요.
- read-only: `src/worktree_cleanup.rs`, `src/optimize.rs`, `src/hygiene.rs` 는 바꾸지 않아요.
- read-only: 그대로 통과해야 하는 보존 테스트는 `tests/card/card_land_cli.rs` (`ac36_a_worktree_under_the_preserved_place_is_kept`), `tests/card_cleanup_outbox_cli.rs` (`ac3_a_worktree_under_the_preserved_place_stays_with_its_branch`), `tests/worktree_cleanup_triggers.rs` (`a_landing_on_the_real_clock_keeps_every_worktree_the_safe_criteria_keep`), `tests/worktree_gc_slots.rs` (`a_fixed_slot_names_fixed_slot_and_another_name_does_not`) 예요.

## Plan

1. 이 SPEC(승인 블록 없이). 리더가 글이 사용자 선택과 맞는지 확인해요.
2. 승인 블록을 옮겨 적은 뒤: 실패하는 테스트, 구현, 문서. 승인 전에는 tier 2 코드와 기존 테스트 변경을 커밋하지 않아요.
3. READY 에는 임시 저장소에서 실제 `worktree-gc-apply` 를 돌려 노트가 남고 아무 워크트리도 제거되지 않은 것을 적어요.

## Risks

- 덜 지우는 쪽의 한계: 커밋을 만든 적 없는 체크아웃(리뷰용으로 랜딩된 head 를 받아 빌드만 한 워크트리 등), 마지막으로 HEAD 를 옮긴 것이 `cherry-pick`·`rebase`·fast-forward `merge`·`checkout`·`reset` 인 워크트리, HEAD 로그가 만료되거나 꺼진 워크트리는 `trim` 후보가 되지 않아요. 그 빌드 결과물은 손으로 지워야 해요.
- 예약에 워크트리도 브랜치도 없으면 알아볼 수 없어요. 2026-11-29 에 읽은 살아 있는 예약 29개는 모두 워크트리가 있었고 브랜치가 없는 것이 1개였어요.
- 커밋을 만든 뒤 랜딩된 워크트리에서 레인이 새 커밋 없이 다음 일을 시작하면, 예약이 없고 120분 넘게 그대로일 때 후보가 될 수 있어요. 잃는 것은 다시 빌드할 수 있는 빌드 폴더예요.
- `.cargo-lock` 이 있는 폴더 안에 사람이 둔 파일은 같이 지워져요. cargo 의 profile 폴더 안이에요.
- 지우지 않고 남는 것(`target/tmp`, `target/doc`, `target/nextest`, `target/` 바로 아래 파일, `target/<name>/<name>` 보다 깊은 빌드 폴더) 때문에 `cargo clean` 보다 덜 비워져요.
- 열린 파일 확인은 계획에 `lsof` 한 번(바쁜 Mac 에서 0.7~6초)을 더해요. 적용은 지우기 직전마다 프로세스와 열린 파일을 다시 읽어서, 후보가 많으면 몇 분이 걸릴 수 있어요.
- digest 는 모든 후보의 판정과 이유를 묶어요. 레인이 많이 움직이는 기계에서는 계획과 적용 사이에 어느 한 워크트리만 바뀌어도 적용이 `stale` 로 거절해요. `--worktree` 로 좁혀 다시 할 수 있어요. 이 확인은 약하게 하지 않아요.
- 시간 예산이 계획과 적용에서 다르게 끊기면 digest 가 달라져요. 테스트는 시간이 아니라 `--max-checked` 로 확인해요.
- 빌드 폴더가 있는 워크트리를 먼저 보므로, 빌드한 적 없는 빈 워크트리의 `remove` 후보는 예산이 모자라면 뒤 실행(`--cursor`)에서 나와요.
- 보는 순서를 정하는 일(빌드 폴더가 있는 워크트리마다 git 한 번, 파일 시각, `deps` 목록)은 시간 예산 안에서 돌지만 예산에 맞춰 끊지 않아요. 실제 저장소 규모에서 걸리는 시간은 재지 않았어요.
- `.claude/worktrees` 바로 아래에서 빌드 폴더가 없는 워크트리는 git 검사 없이 `no_build_output` 으로 답해요(REQ-9). 함께 알려 주는 이유는 현재 폴더, 잠금, prunable, 중첩, 예약뿐이에요.

## Decisions

- D-1: `.claude/worktrees` 아래는 `trim` 만 해요. `SPEC-20261123-worktree-slots` D-8 의 선택지 (a)를 이 범위로 좁힌 것이고, 그 SPEC 의 D-17 과 `SPEC-20261123-cleanup-outbox` D-5 가 말하는 랜딩 정리의 보존은 그대로예요.
- D-2: 새 동작(trim 전용 규칙, 빌드 폴더 목록, 커밋 확인, 브랜치 예약 확인, 열린 파일 확인, 보는 순서, 크기 재기를 뒤로 미루기, 빌드 폴더가 없는 자리를 검사 수에서 빼기)은 계획의 선택 값(`Pace`) 하나 뒤에 두고 기본은 꺼짐이에요. `worktree-gc-plan` 과 `worktree-gc-apply` 두 명령만 켜서, 같은 계획을 부르는 랜딩 정리, `optimize`, `hygiene` 은 지금 그대로예요. 예약의 상대 경로 읽기(REQ-10)만 모든 호출에 적용해요. 건너뛰는 경우를 더할 뿐이에요.
- D-3: 대상은 primary checkout 의 `.claude/worktrees/` 바로 아래(분류 `claude`)뿐이에요. 그 밖의 `.claude/worktrees` 경로는 지금처럼 보존해요.
- D-4: "큰 것 먼저"는 파일 크기를 다 재지 않고 `deps` 폴더의 항목 수로 정해요. 826GiB 를 다 걷으면 예산을 크기 재기에 다 써요. 나이는 날 단위로 묶어야 크기가 순서에 영향을 줘요.
- D-5: 최근 변경 판정의 입력은 줄이지 않아요. 지금 보는 cargo 항목에 새 빌드 폴더를 더해 보고, 잃어도 되는 ignored 파일의 최신 시각도 지금처럼 세요. 그 조사는 비싸서, 앞의 확인(예약, 잠금, 병합, 자기 커밋, 추적 변경, 프로세스, 빌드 폴더)을 모두 통과한 워크트리에만 해요. 조사에 실패하면 `skip` 이에요. untracked·ignored 파일 개수는 `remove` 를 가르는 데 쓰는 값이라 이 자리의 판정과 이유에는 넣지 않아요.
- D-6: 확인은 지금 규칙(`recent_change` 120분)과 같고, 랜딩 정리의 "settled" 완화는 이 자리에 쓰지 않아요.
- D-7: `--cursor` 는 그 실행의 순서를 먼저 정한 뒤 그 경로 다음부터 돌려 봐요. 순서는 실행마다 다시 계산해서, 사이에 빌드 폴더나 나이가 바뀐 워크트리는 두 번 보거나 뒤 실행에서 볼 수 있어요. `trim` 한 워크트리는 빌드 폴더가 없어져 순서의 앞에서 빠지므로, cursor 없이 계획과 적용을 되풀이해도 다음 것으로 넘어가요.
- D-8: "커밋이 없는 새 워크트리"는 그 워크트리 자신의 HEAD 로그로 판정해요. HEAD 를 다른 커밋으로 옮긴 마지막 줄이 커밋을 만든 줄(`commit` 으로 시작하거나 `Merge made by` 를 담은 줄)이 아니면 건너뛰어요. 새로 만든 워크트리, 팁이나 남의 head 로 `checkout`·`reset` 한 워크트리가 걸려요. 랜딩은 레인의 HEAD 로그에 아무것도 쓰지 않아서, fast-forward 랜딩이든 머지 랜딩이든 커밋한 워크트리는 후보로 남아요. 통합 줄(first-parent)로 판정하지 않는 이유는 fast-forward 로 랜딩된 head 도 그 줄에 올라가기 때문이에요(2026-11-29 읽음: 11-21 이후 통합 줄의 머지 아닌 커밋 78개).
- D-9: 브랜치 예약은 살아 있는 예약(`held`, `expired_candidate`, `held_for_review`)의 `branch` 를 워크트리에 체크아웃된 브랜치와 비교해요. detached 워크트리는 브랜치로는 알아볼 수 없고 경로 비교만 해요.
- D-10: "cargo 가 만든 하위 폴더"는 `.cargo-lock` 이 든 profile 폴더(`debug`, `release`, 따로 만든 profile)로 읽어요. `target/<name>` 과 `target/<name>/<name>`(triple 이나 `--target-dir` 폴더 안)까지예요. `CACHEDIR.TAG` 만으로 폴더 전체를 지우지 않고, `target/tmp` 와 `target/` 바로 아래 파일은 남겨요.

## Result

코드는 `cde28ab18c`(구현)이고, 테스트를 보탠 커밋이 그 다음에 하나 있어요. 실패하는 테스트는 `177afccf11` 에 먼저 커밋했어요(32개 중 12개 실패, 보강한 뒤 새 테스트는 `keep_` 하나만 통과). 아래 명령은 Acceptance 에 적힌 그대로 슬롯에서 돌렸어요.

- AC-1: met — `trim_` 3개 통과. `trim_follows_no_link_to_a_build_folder` 는 실제 process·열린 파일 표로 실제 바이너리를 돌려요(링크 너머, 노트, 워크트리, 브랜치가 남아요). 단위 테스트 `a_place_entry_deletes_a_deep_build_folder_and_nothing_through_a_link` 도 통과.
- AC-2: met — `skip_` 8개 통과.
- AC-3: met — `keep_` 1개 통과.
- AC-4: met — 세 테스트 타깃의 기존 테스트 3개 통과, 파일은 바꾸지 않았어요.
- AC-5: met — `apply_` 1개 통과(계획 뒤에 생긴 것은 digest 가 달라져 전체가 거절돼요). 지우기 직전의 브랜치 예약 재확인은 단위 테스트 `a_place_entry_reads_the_branch_claim_again_right_before_it_acts` 가 확인해요.
- AC-6: met — `budget_` 1개 통과.
- AC-7: met — `own_` 4개 통과.

새 테스트 20개마다 코드를 하나씩 빼거나 바꾼 mutant 가 그 테스트를 실패시켰고(모두 exit 100), 크기 재기를 빼는 mutant 하나도 `trim_` 테스트를 실패시켰어요. clippy 경고 없음. 저장소 스캔 테스트 통과. Windows·Linux 에서는 돌리지 않았어요. 실제 저장소에 대고 계획이나 적용을 돌리지 않았어요.
