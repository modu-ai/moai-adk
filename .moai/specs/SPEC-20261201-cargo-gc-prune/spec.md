---
id: SPEC-20261201-cargo-gc-prune
title: "Reclaim worktree build folders through the existing trim and do not adopt cargo-gc"
status: approved
revision: 2
created: 2026-12-01
approval:
  by: user
  at: 2026-12-02
  basis: "원장 노트 12105(리더 기록): 사용자가 리더 세션의 질문 도구에서 '고친 문장은 \"정리할 때 빌드 폴더(target/debug 같은 곳)는 통째로 지우고, 그 안에 둔 메모 파일도 함께 지워져요. target 폴더 자체와 빌드 폴더 밖의 메모는 남겨요.\"예요. 코드와 나머지 내용은 그대로예요. 이 수정본으로 승인할까요?'에 '이 수정본으로 승인 (추천)'을 골랐어요. 노트가 묶은 값은 revision 2, head d39d3928b3065e80ae401bb0f5514ad2601a660b 와 아래 digest 예요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:84f8da2c3a0c51062a73317c7f70531f85b7fd3c1e0f3311e1c7f34c2144ea22"
---

# Reclaim worktree build folders through the existing trim and do not adopt cargo-gc

## Intent

사용자는 `cargo-gc` 로 Rust 빌드 폴더가 디스크를 많이 쓰는 문제를 해결하라고 했어요(카드 본문). 2026-12-01 에 재 보니 `cargo-gc` 0.2.0 은 레인 워크트리에서 회수한 것이 없었고, 이미 있는 `moai worktree-gc-plan` 의 `trim` 후보가 270.4 GiB 였어요. 이 SPEC 은 `cargo-gc` 를 레인 흐름과 `moai` 명령에 넣지 않고, 이미 있는 `trim` 을 `.claude/worktrees` 로 좁혀 쓸 수 있게 해요. 사용자 지시의 도구를 쓰지 않는 선택이라서 D-1 은 사용자 승인이 있어야 해요.

### 측정 (2026-12-01, macOS, base `729693d93d`)

| 대상 | 명령 | 결과 |
|---|---|---|
| `windows-target-check` (`target/` 2.64 GB) | `cargo gc -n`, `cargo gc -n -u` | 지울 것 없음 (artifact 834, 645, generation 0) |
| `bundle-home-check` (`target/` 1.77 GB) | 같음 | 지울 것 없음 (970, 649, generation 0) |
| `docs-harness-v4` (`target/` 2.13 GB) | 같음 | 지울 것 없음 (1450, 648, generation 0) |
| 이 카드의 새 워크트리 | `cargo gc build --tests --locked --offline` 뒤 `cargo gc -u` | 실제 실행에서도 지울 것 없음 (675, generation 1) |
| 저장소 전체 | `moai worktree-gc-plan <primary> --integration-ref NeXT --budget-ms 540000 --max-checked 800` | remove 1, trim 205, skip 697, remaining 0. `trim_bytes` 290,327,883,776 (270.4 GiB). 지우지 않았어요 |

- 다시 빌드하는 시간(이 카드의 워크트리, `RUSTC_WRAPPER=sccache CARGO_INCREMENTAL=0`, 다른 빌드가 함께 도는 기계): 빈 `target/` 에서 첫 빌드 2분 27초(crate 93개), `src/lib.rs` 를 `touch` 한 뒤 4분 35초(CPU 여유 3%), 실제 `cargo gc -u` 뒤 0.44초.
- 이 워크트리의 `du -sk target/debug` 는 2,639,736 → 2,735,436(다시 빌드) → 2,698,716(`cargo gc -u` 직후) → 2,599,892 KB(아무것도 지우지 않고 나중에 다시 잼)였어요. `cargo-gc` 가 지운 것이 없다고 답했고 마지막 감소 사이에는 `cargo-gc` 를 돌리지 않았어요. 값이 줄어든 까닭은 확인하지 않았어요.
- `cargo-gc` 가 회수할 것이 없는 까닭: 이 저장소는 이미 `incremental = false`(`.cargo/config.toml`)이고 debug 정보를 줄였으며(`Cargo.toml` 의 profile), 카드마다 새 워크트리라서 낡은 unit 이 쌓일 시간이 짧아요. incremental 이 꺼진 object 파일은 덮어써져요(`cargo-gc` 0.2.0 `src/objects.rs` 머리 주석).
- 낡은 산출물이 쌓인 곳은 오래 쓰는 primary checkout 의 `target/`(11 GB)이에요. `debug/incremental` 3.38 GB(폴더 변경 시각 11-21, 최근 7일에 바뀐 하위 폴더 없음), 이름을 바꾸기 전 `moai-cli` 산출물 2.61 GB 가 있어요. `trim` 은 primary 를 건드리지 않아요.
- 디스크 여유는 `df -k .` 로 15.6% 였어요. 후보를 모두 비우면 계산상 약 22.9% 예요(추정, 실측 아님).
- 기존 워크트리 3곳의 `cargo gc` 실제 실행은 `not_run` 이에요. dry-run 이 지울 것 없음이었고, 승인 전에는 남의 워크트리에 삭제 도구를 돌리지 않았어요.

## Docs

`worktree-gc-plan` 과 `worktree-gc-apply` 에 `--claude-place-only` 가 생겨요. 이 옵션을 주면 primary checkout 의 `.claude/worktrees/` 바로 아래 워크트리만 후보가 되고, 그 자리는 `trim`(cargo 빌드 폴더만 지움)과 `skip` 만 답해요. 예: 리더가 `moai worktree-gc-plan . --integration-ref NeXT --claude-place-only` 로 목록과 `plan_digest` 를 읽고, 사용자가 확인하면 같은 값에 `--plan-digest` 와 `--permission-reference` 를 붙여 `worktree-gc-apply` 를 돌려요. 워크트리, 브랜치, `target/` 폴더, 빌드 폴더 밖의 노트는 남아요. 빌드 폴더(`target/debug` 같은 곳)는 통째로 지워지고, 그 안에 둔 노트도 함께 지워져요.

## Requirements

- REQ-1: Where the option `--claude-place-only` is given, the commands `worktree-gc-plan` and `worktree-gc-apply` shall answer candidates only for linked worktrees directly in the primary checkout's `.claude/worktrees/` folder.
- REQ-2: Where the option `--claude-place-only` is given, the command `worktree-gc-apply` shall leave every worktree outside that place unchanged.
- REQ-3: Where the option `--claude-place-only` is not given, the commands `worktree-gc-plan` and `worktree-gc-apply` shall answer as they did before this change.
- REQ-4: The command `worktree-gc-apply` shall leave a trimmed worktree of that place able to complete a following `cargo build`.
- REQ-5: The command `worktree-gc-apply` shall remove each cargo build folder it trims in a worktree of that place as a whole, with any note inside it, and keep the `target/` folder itself and every note outside those build folders.
- REQ-6: While the `target` of a worktree of that place is a link, the commands `worktree-gc-plan` and `worktree-gc-apply` shall delete nothing through it.
- REQ-7: The document `docs/lane-rules.md` shall name the read-only plan, the user confirmation, the apply and the option `--claude-place-only` as the way a leader reclaims build folders of that place.
- REQ-8: The Result section of this SPEC shall record the free disk space and the `target/` sizes before and after the leader's apply on at least three worktrees of that place, with the time of one following build.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): in a temporary repository with one landed worktree in the place and one outside it that the plain plan answers `remove`, the plan with the option lists only the first, the apply with the option leaves the second and its files, and the plan without the option still lists both · verify: `cargo nextest run --locked --offline --test worktree_gc_claude_place -E 'test(/^only_/)'`
- AC-2 (REQ-4, REQ-5): in a temporary repository whose worktree holds a small crate built by a real offline cargo, the apply removes the build folders, `target/` and a note below it stay, an unmerged sibling keeps its build folder, and the next build succeeds · verify: `cargo nextest run --locked --offline --test worktree_gc_claude_place -E 'test(/^rebuild_/)'`
- AC-3 (REQ-6): a worktree whose `target` links to a folder outside is `skip` and the outside folder is unchanged after the apply · verify: `cargo nextest run --locked --offline --test worktree_gc_claude_place -E 'test(/^linked_/)'`
- AC-4 (REQ-3): the existing worktree clean-up tests pass unchanged · verify: `cargo nextest run --locked --offline --test worktree_gc_claude_place --test worktree_gc --test worktree_gc_apply --test worktree_gc_slots`
- AC-5 (REQ-7): the lane rules name the option · verify: `grep -c claude-place-only docs/lane-rules.md`
- AC-6 (REQ-8): the Result section holds the measured before and after of the leader's apply, one line per worktree · verify: `grep -c "trim 실측" .moai/specs/SPEC-20261201-cargo-gc-prune/spec.md`

## Non-goals

- `cargo-gc` 를 `moai` 명령, check 단계나 레인의 cargo 명령에 넣는 일.
- primary checkout 의 `target/` 정리.
- 레인 워크트리 안의 중첩 감사 워크트리, 병합되지 않은 워크트리, 자기 커밋이 없는 체크아웃을 `trim` 후보로 넓히는 일.
- `trim` 의 안전 확인(예약, 프로세스, 열린 파일, 최근 변경, 병합, 자기 커밋)을 바꾸는 일.
- 설치된 `cargo-gc` 바이너리를 지우는 일.

## Scope

- write: `src/worktree_gc.rs`, `src/ops/worktree_gc_plan.rs`, `src/ops/worktree_gc_apply.rs`
- write: `tests/worktree_gc_claude_place.rs`
- write: `docs/design-review/appendix/operations/worktree_gc_plan.md`, `docs/design-review/appendix/operations/worktree_gc_apply.md`, `docs/lane-rules.md`
- write: `.moai/specs/SPEC-20261201-cargo-gc-prune/spec.md`
- write: `docs/guide/_inbox/SPEC-20261201-cargo-gc-prune.md`
- forbidden: `Cargo.toml`, `Cargo.lock`, `.cargo/config.toml`, `src/check_affected.rs`, `src/heavy_slot.rs`, `CLAUDE.md`, `skills/**`, 실제 HOME 읽기와 쓰기, `CARGO_TARGET_DIR`, 레인이 실제 저장소에 `worktree-gc-apply` 를 돌리는 것, 워크트리나 브랜치 삭제, push·태그·릴리스, Python

## Plan

1. 이 SPEC 초안(승인 블록 없이). 선택지와 digest 를 카드 노트로 보내요.
2. 승인 뒤: 실패하는 `only_` 테스트, 옵션 구현, `rebuild_`·`linked_` 테스트(지금 동작을 고정하는 테스트), 문서.
3. READY 에는 임시 저장소에서 실제 `worktree-gc-apply --claude-place-only` 를 돌린 결과와 guard-mutant 줄을 적어요.
4. 랜딩 뒤: 리더가 계획을 새로 뽑고, 사용자 확인을 받아 `--worktree` 로 고른 3곳부터 적용해요. 전후 `du -sk`, `df -k .`, 다시 빌드 시간을 Result 에 "trim 실측" 줄로 적어요.

### 정리 목록 (리더 요청, 레인은 지우지 않아요)

- `.claude/worktrees/bundle-home-check/.claude/worktrees/audit-c652-18fe8aab` — 계획의 답: `skip preserved_location`. 바깥 `bundle-home-check` 를 `nested_worktree` 로 막아요.
- `.claude/worktrees/windows-target-check/.claude/worktrees/audit-c651-37a96c1c` — `skip preserved_location, not_merged, recent_change`. 바깥 `windows-target-check` 를 막아요. 안에 cargo 빌드 결과물이 있어요.
- `.claude/worktrees/audit-c651-55e832f3` — `skip no_build_output`.
- `.claude/worktrees/audit-c633-8c490d15`, `.claude/worktrees/audit-c221-7bd3d749` — `skip no_own_commit`.
- `.claude/worktrees/audit-c221-5e77d2d5` — `skip no_build_output`. (`audit-c221` 두 곳은 리더가 계획을 보고 처리한다고 했어요.)

## Interview

- Q1: `cargo-gc` 는 어떻게 설치하나요? → A: "cargo install --locked"(사용자 선택, 리더의 카드 노트 12035). 설치된 판은 0.2.0 이에요(노트 12036).
- Q2: 무엇을 재나요? → A: 레인 워크트리에서 dry-run 을 먼저 하고 실제로 돌려 크기와 다시 빌드하는 시간을 재요. 이미 쌓인 몫과 앞으로 쌓이는 몫을 나눠요(리더 결정, 2026-12-01).
- Q3: 지키는 선은 무엇인가요? → A: 바쁘거나 예약된 워크트리는 건드리지 않고, `target/` 자체를 지우지 않고, `CARGO_TARGET_DIR` 을 설정하지 않아요(카드 Plan 과 리더 결정).
- Q4: `cargo-gc` 로 줄어드는 양이 0 이었는데 어떻게 하나요(D-1)? → A: "cargo-gc 없이 trim 강화 (추천)"(사용자 선택, 노트 12062).
- Q5: 카드 기준 3 의 "낡은 빌드 단위만 지운다" 문장은 어떻게 하나요(D-3)? → A: "문장 고치기 (추천)"(노트 12062). 리더가 기준 4 를 더했고 기준 3 은 withdraw 했어요.
- Q6: D-2·D-4·D-5 의 기본안(a)과 revision 1 digest 의 승인은요? → A: "이 digest로 승인 (추천)"(노트 12062).
- Q7: 빌드 폴더 안에 둔 노트도 폴더와 함께 지워지는데, REQ-5 문장과 코드 중 어느 쪽에 맞출까요? → A: "문서를 실제 동작에 맞추기 (추천)"(노트 12095). REQ-5 를 고친 revision 2 는 다시 승인이 필요해요.

## Risks

- `trim` 은 낡은 unit 만 지우지 않아요. 랜딩된 뒤 쉬는 워크트리의 `.cargo-lock` 이 든 profile 폴더를 통째로 지워요. 다시 쓰려면 그 profile 을 다시 빌드해요. 그 폴더 안에 둔 노트와 로그도 함께 지워져요.
- 워크트리 안에서 도는 긴 보조 프로세스(`rust-analyzer`, MCP 서버)가 있으면 `process_in_use` 로 건너뛰어요. 2026-12-01 에 이 레인 세션의 두 프로세스가 `docs-harness-v4` 와 `bundle-home-check` 를 그렇게 만들었어요. 덜 지우는 쪽이에요.
- 중첩 감사 워크트리는 바깥 워크트리까지 `trim` 을 막아요(계획에서 `nested_worktree` 32건).
- 계획의 digest 는 후보 전체를 묶어서, 레인이 움직이는 동안에는 `stale` 로 거절될 수 있어요. `--worktree` 로 좁혀 다시 해요.
- `cargo-gc` 를 나중에 들이면(D-1 의 (b), (c)) 코드를 읽어 찾은 위험이 있어요(실행으로 확인하지 않았어요): Cargo 가 테스트를 돌리는 동안에는 lock 이 풀려 테스트 바이너리가 지워질 수 있어요. 빌드 폴더 안의 링크를 따라가 바깥이 지워질 수 있어요. `-n` 도 cargo 명령을 붙이면 명령이 돌아요. 추적이 없는 폴더에서는 `-u` 만으로 아무것도 지우지 않고, 첫 wrapped 실행은 `-u` 없이도 일부를 지워요.

## Decisions

- D-1 (사용자 결정 필요): `cargo-gc` 를 들일지.
  - (a) 기본값: 들이지 않아요. 용량은 이미 있는 `trim` 으로 비워요. 설치된 바이너리는 그대로 둬요.
  - (b) 오래 쓰는 빌드 폴더용 `moai` 진입점을 새로 만들어요. 삭제 코드가 늘고, 레인 워크트리의 회수량은 잰 값이 0 이에요.
  - (c) 레인의 cargo 명령을 `cargo gc <명령>` 으로 감싸요. `check affected` 의 명령 줄과 nextest 재시도 설정, 그 줄을 고정한 테스트가 함께 바뀌어요.
- D-2: 카드 기준 2 의 "`.claude/worktrees` 아래만".
  - (a) 기본값: `--claude-place-only` 를 더해 명령이 지키게 해요. 지우는 대상은 줄기만 해요.
  - (b) 코드 없이 `--worktree` 로 좁혀 쓰는 문서만 둬요. 명령이 강제하지 않아서 감사가 기준 미충족으로 볼 수 있어요.
  - (c) 사용자가 기준 2 를 고쳐요.
- D-3 (사용자 결정 필요): 카드 기준 3 의 "removes only stale units".
  - (a) 기본값: "stale" 을 "랜딩된 뒤 쉬는 워크트리의 빌드 산출물" 로 고쳐 읽어요. 카드 기준 문장을 사용자가 고쳐요.
  - (b) 문장 그대로 둬요. unit 하나씩 지우는 도구가 필요해서 D-1 (a) 와 함께는 `not met` 이에요.
- D-4: 카드 기준 1 의 실제 측정.
  - (a) 기본값: `cargo-gc` 의 실제 실행은 이 카드의 워크트리 기록(회수 0)으로 두고, "전후" 는 랜딩 뒤 리더가 사용자 확인을 받아 `trim` 후보 3곳에 적용해 재요.
  - (b) 기존 레인 워크트리 3곳에도 실제 `cargo gc -u` 를 돌려요. dry-run 답으로는 지울 것이 없어요.
- D-5: primary checkout 의 `target/`(11 GB).
  - (a) 기본값: 이 SPEC 은 건드리지 않아요. 리더나 사용자가 따로 정해요.
  - (b) 사용자가 직접 `cargo clean --profile dev` 를 primary 에서 한 번 돌려요.

## Result

검증한 코드 head 는 `d39d3928b3065e80ae401bb0f5514ad2601a660b` 이에요(2026-12-01 UTC, macOS, base `729693d93d`). 위 verify 명령을 적힌 그대로 heavy slot 안에서 돌렸어요.

- AC-1: met — `only_` 테스트 3개 통과, exit 0.
- AC-2: met — `rebuild_` 테스트 1개 통과, exit 0.
- AC-3: met — `linked_` 테스트 1개 통과, exit 0.
- AC-4: met — 테스트 파일 4개, 64개 통과, exit 0.
- AC-5: met — `grep -c claude-place-only docs/lane-rules.md` 가 1, exit 0.
- AC-6: not met — 리더의 실제 apply 는 랜딩 뒤의 일이라 아직 없어요. 위 verify 명령은 exit 0 으로 2 를 답하지만 인수 조건의 줄과 Plan 의 문장을 센 값이고 측정 줄이 아니에요.

### 그 밖의 실행

- TDD: `only_` 테스트를 먼저 커밋해 `moai tdd red` 로 실패(exit 100)를 기록하고(`25bdd04aeb`), 구현 커밋 `acbda1c1c1` 에서 `moai tdd green` 이 통과했어요. `rebuild_` 와 `linked_` 는 원래 있던 동작을 고정하는 테스트라 처음부터 통과해요.
- 위험 경로: 위 테스트는 임시 저장소와 임시 HOME 에서 실제 바이너리의 `worktree-gc-apply --claude-place-only` 를 돌려요. 바깥 워크트리와 그 파일은 그대로였고(`only_`), 링크인 `target` 너머의 폴더는 바뀌지 않았고(`linked_`), 정리한 워크트리는 다시 빌드됐고 `target/` 과 빌드 폴더 밖의 노트는 남았어요(`rebuild_`).
- 뮤턴트(코드를 잠깐 지우고 되돌림, head `c29bea008d` 의 코드): `retain` 필터 제거 → `only_` 3개 실패(exit 100). primary 제외 조건 제거 → `only_` 2개 실패, `--worktree` 테스트는 통과(exit 100). `build_folders` 의 `target` 링크 확인 제거 → `linked_` 실패(exit 100). `.cargo-lock` 조건 제거 → `rebuild_` 실패(exit 100).
- 미리 돌린 저장소 스캔(`--lib`, `--bin moai`, 스캔 테스트 16개 파일): 2487개 통과, 2개 skip. 전체 `moai check affected --card` 의 결과는 READY 노트에 적어요.
- 실제 저장소에는 `worktree-gc-plan --claude-place-only` 와 `worktree-gc-apply` 를 돌리지 않았어요. Windows 와 Linux 에서의 테스트 실행은 not_run 이에요.

### 알아 둘 한계

- `--claude-place-only` 없이 만든 계획과 후보가 같으면 digest 도 같아서, apply 에서 옵션을 빠뜨려도 거절되지 않아요. 후보가 같으니 바뀌는 대상은 같아요(코드를 읽어 확인, 실행하지 않음).
- `.claude/worktrees` 자체가 링크이면 이 옵션은 아무 워크트리도 후보로 내지 않아요. 덜 지우는 쪽이에요(코드를 읽어 확인, 실행하지 않음).
- 루트 `CLAUDE.md` 의 "the plan does not read claim leases or files held open elsewhere" 는 로컬 카드 예약에 대해서는 지금 코드와 달라요. 이 SPEC 의 쓰기 범위 밖이라 고치지 않았어요.
