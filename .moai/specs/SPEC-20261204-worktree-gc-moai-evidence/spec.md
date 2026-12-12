---
id: SPEC-20261204-worktree-gc-moai-evidence
title: "워크트리 정리가 moai 증거를 이동하고 완료 워크트리의 빌드 산출물과 실패 실행 임시 폴더를 정리하게 해요"
status: approved
revision: 1
created: 2026-12-04
approval:
  by: user
  at: 2026-12-05
  basis: "리더 결정 노트 12806(2026-12-05): 사용자가 리더 창의 선택 질문에서 \"승인 (추천)\"을 골랐어요. 세 가지(랜딩된 워크트리의 moai 증거를 옮긴 뒤 삭제 후보, 랜딩 뒤 선언된 빌드 출력만 자동 정리, 실패 검사 임시 폴더는 표식과 14일 규칙)와 Decisions 7건의 기본값 전부예요. 승인 대상 digest sha256:45b23fa7e25e029871fa35f06fd4cf2d4c0b27437c3cc4d6811ef5ef1681066f는 레인이 노트 12797에 기록한 값이에요."
  digest: "sha256:45b23fa7e25e029871fa35f06fd4cf2d4c0b27437c3cc4d6811ef5ef1681066f"
---

# 워크트리 정리가 moai 증거를 이동하고 완료 워크트리의 빌드 산출물과 실패 실행 임시 폴더를 정리하게 해요

## Interview

- Q1: 무엇이 문제예요? → A: `moai worktree-remove-plan`이 통합 브랜치에 이미 머지된(랜딩된) 워크트리를 전부 skip으로 보여요. 사유는 `untracked_files`와 `ignored_files_outside_build_output`인데, 남은 파일은 moai 자신이 만든 영수증과 증거(`target/check-affected-<head12>/`, `target/submit-<head12>/`, 감사 절차의 `target/audit-*/findings.json`)뿐이에요. 결정 코드 `decide()`의 꼬리 집계(src/worktree_gc.rs:220-230)가 `target/` 아래 보존 항목을 폴더째 한 건으로 세서 그래요.
- Q2: 왜 tier 2예요? → A: 파일을 지우고(워크트리 remove, trim) 다른 폴더로 옮기는(사용자 HOME 아래 reports 폴더) 경로를 바꿔요. 삭제·이동 경로라 이 SPEC의 사용자 승인이 먼저예요.
- Q3: 이 카드가 함께 다루는 것은? → A: 사용자 후속 요청(카드 노트 12740, 2026-12-04)으로 완료된 워크트리의 재생성 가능 빌드 산출물 자동 정리가 이 카드에 합쳐졌어요. 기준선은 리더가 사용자 허락으로 265개 랜딩 워크트리에 돌린 `cargo clean --profile dev / --release / --target x86_64-pc-windows-msvc`(rm 없음, `target/` 아래 노트·로그 보존)이에요. 노트 12742가 더한 세 번째 조각은 실패·중단된 `check affected` 실행의 시스템 임시 폴더(`moai-affected-*`)의 정리 주체와 시점이에요.
- Q4: 사용자가 금지한 것은? → A: 사용자가 쓴 파일, 커밋하지 않은 변경, 진행 중이거나 실패한 조사, 보류, 리뷰 증거, 공유 캐시(sccache 등), 다른 레인·브랜치·워크트리 전체, 업데이트·출시용 보관 빌드는 절대 지우지 않아요. `process_in_use`·`file_open_in_use` 보존은 지금 그대로 유지해요.
- Q5: 승인 뒤 순서는? → A: RED 픽스처 테스트 → 인식 규칙 → 계획 꼬리 변경 → apply 이동·삭제 → 랜딩 스윕 → 임시 폴더 표식·스윕 → GREEN → 게이트·영수증. READY에는 위험 경로를 throwaway에서 직접 실행한 증거가 들어가요.

## Intent

랜딩된 워크트리에 moai의 영수증·증거만 남았다면, 정리 계획이 그 사실을 기록으로 알아보고, apply가 증거를 바이트 검증과 함께 사용자 HOME 아래 reports 폴더로 옮긴 뒤 워크트리를 지우게 해요. 사람이 만든 파일이 하나라도 있으면 지금처럼 skip이에요. 이와 함께 랜딩 정리가 선언된 cargo 출력 디렉터리만 재생성 가능 산출물로 비우게 하고(노트·로그 보존), 실패·중단된 실행의 임시 폴더는 표식과 나이·pid 생존 판정으로 다음 실행이 정리하게 해요. 알아보지 못한 것은 무엇이든 지금처럼 막아요(fail-closed).

## Docs

`moai check affected`는 빌드 폴더 아래 `check-affected-<head12>/`에 단계 로그(`NN-<label>.log`), `heavy-slot.log`, 필요하면 `flaky.txt`, 그리고 한 줄짜리 `summary.txt`를 남겨요. 요약 줄은 `check-affected base=<12hex> head=<12hex> targets=… … result=PASS|FAIL|not_run|STALE` 꼴이고 쓰는 곳은 src/card/ready_receipt.rs:218-231, 줄을 만드는 곳은 src/check_affected.rs:3984-4007이에요. `moai card submit`은 `submit-<head12>/`에 게이트 로그 `01-diff_check.log`부터 `05-trailers.log`까지 남기고(src/card/submit.rs:193-197) 이후 읽는 곳이 없어요. 감사 절차(스킬 문단)는 감사 세션이 폴더당 하나의 스캐치 폴더에 `findings.json`을 쓰게 하고, 그 스키마는 `moai review-check`가 stdin에서 읽는 `{"schema_version":1,"findings":[…]}`(src/ops/review_check.rs:8-10)와 같아요. moai가 직접 쓰는 감사 파일은 `target/audit-prep-<card>.log`과 `.heavy-slot.log`(src/audit_prep.rs:173-174)이고, 이들은 확장자 규칙으로 이미 안전해요. 영수증 어디에도 digest는 없고 READY 게이트는 내용 재파싱 방식이라 모듈 스스로 "보안 경계가 아니다"라고 밝혀요. 보고서 목적지는 단일 정의 `home_workdir::reports_dir`(src/home_workdir.rs:94-98)의 사용자 HOME 상태 아래 reports 폴더이고, 이동 선례는 src/reports_move.rs의 규칙(상대 경로 보존, 같은 이름 대체 금지, 폴더 0700, 파일 create_new 0600, 목적지가 같은 바이트를 담은 뒤에만 원본 삭제)이에요. 기존 trim 경계 `split_target()`(src/worktree_gc.rs:249-284)는 cargo 소유(`tmp` 디렉터리, `.cargo-lock`·`CACHEDIR.TAG`을 품은 프로필·타깃 디렉터리, `CACHEDIR.TAG`, `.rustc_info.json`)만 재생성 가능으로 보고, 그 외 보존 항목은 `agent<숫자>`·`lane<숫자>` 이름의 레인 임시 폴더만 안전하게 훑어요.

## Non-goals

- `check-fast-<head12>` 폴더와 낱개 바이너리(예: AC-8 바이너리)는 이 카드에서 알아보지 않아요. 기록이 전혀 없어 인식 규칙을 만들 수 없어요 — 그 워크트리는 지금처럼 skip이고 기록을 더하는 뒤카드에서 다뤄요.
- `worktree_cleanup`의 `Trigger::Verdict` 연결은 이 카드 밖이에요(호출자가 감사 판정 명령 파일에 있어요 — 뒤카드).
- 공유 캐시(sccache 등), 출시·업데이트 보관 빌드, `target/` 전체 삭제는 영역 밖이에요. cargo-gc 세부 다듬기는 C-662가 다뤄요(그 레인이 살아 있으면 제5단계 전에 물어요).
- 제출 폴더의 원장 인용 검증(노트에서 경로를 찾는 읽기 함수)은 기본안에서 하지 않아요 — src/ledger/ 확장이 필요해요(D-2 잔여 위험으로 남겨요).

## Requirements

- REQ-1: When a kept entry under the worktree's `target/` is a receipt or evidence folder, the worktree cleaner shall recognize it by its record before its name: a `check-affected-<12hex>` folder only when its `summary.txt` parses with the receipt word rules and its `head=` equals the folder's 12-hex suffix; an `audit-<name>` folder only when its `findings.json` parses to the review-check schema; a `submit-<12hex>` folder only when its 12-hex suffix is an ancestor of the integration tip and its contents are exactly the five gate-log shapes. Every entry that fails its rule stays a human kept entry. · failure: none
- REQ-2: When every kept entry of a merged worktree is recognized evidence and the worktree has no untracked file, the plan shall show the worktree as a `remove` candidate carrying `evidence_moves` with one record per entry naming its kind, source and destination, with destinations under the project's reports folder as `worktree-evidence/<worktree-folder-name>/<original relative path>` and every move pair bound into the plan digest. · failure: none
- REQ-3: When the user confirms with one permission reference and the plan digest, apply shall re-check fresh, move every evidence entry with the reports-move semantics (destination folders 0700; file copied or hard-linked `create_new` 0600; an existing destination name refuses that entry; the source is removed only after the destination holds the same bytes), run the HOME write check once before the first move, and then remove the worktree with `git worktree remove` without force. A failed move leaves the worktree and its evidence in place and fails that entry; a half-done move is recovered by re-preview. · failure: none
- REQ-4: The behavior shall be strictly additive: a worktree may become a remove candidate only when, before this change, it skipped with `untracked_files` or `ignored_files_outside_build_output` caused by moai evidence alone; a human-made untracked or kept file, a tracked change, a live claim, a process or open file, an install folder or an unknown entry keeps today's skip. · failure: none
- REQ-5: When the landing cleanup runs, it shall additionally make one bounded trim-only sweep pass over the preserved place with the same guards and the same automatic permission reference, freeing only the cargo-owned build output classes the `split_target` boundary names — locked profile and target-triple directories, `tmp`, `CACHEDIR.TAG` and `.rustc_info.json` — while keeping every other `target/` entry. · failure: none
- REQ-6: When a test step exits non-zero, `check affected` shall keep the temp folder as REQ-20 of SPEC-20261124-home-guard-flake does and write inside it a keep marker holding the creation time, the pid and the reason, written mode 0600. · failure: none
- REQ-7: The cleanup shall never delete user-written files, uncommitted changes, in-progress or failed investigations, holds, review evidence, shared caches, other lanes' worktrees or release and update archive builds; a retention or preservation the user names always wins. · failure: none
- REQ-8: When the landing cleanup sweep runs, its answer shall record the freed bytes, the freed file count and the skip reasons of the pass. · failure: none
- REQ-9: When `check affected` prepares a temp root for its test step, it shall remove, without following links and only inside that one chosen root, exactly the folders whose name is `moai-affected-<digits>-<digits>`, whose canonical path re-verifies, whose recorded pid is dead — an unknown pid keeps the folder — and whose age is at least the retention period. · failure: none

## Acceptance

- AC-1 (REQ-1, REQ-2): a landed worktree whose only leftover is a genuine `check-affected-<head12>/` receipt shows a `remove` candidate with `evidence_moves` naming the destination, and the same worktree with one human file added skips with today's reasons. · verify: `cargo nextest run --locked --offline --test worktree_gc_moai_evidence`
- AC-2 (REQ-3): apply under one permission reference and digest moves the receipt bytes to the destination (read back byte-identical) and removes the worktree; an existing destination name refuses that entry and keeps the worktree. · verify: `cargo nextest run --locked --offline --test worktree_gc_moai_evidence`
- AC-3 (REQ-4): the two-sided and preservation pins hold — process in worktree, file held open, human file, unknown entry each skip; the existing skip-reason pin modules pass unchanged. · verify: `cargo nextest run --locked --offline --test worktree_gc_moai_evidence worktree_gc worktree_gc_apply worktree_remove_confirm worktree_gc_hygiene worktree_gc_slots worktree_gc_claude_place worktree_gc_install_dir`
- AC-4 (REQ-1): a `check-affected-` folder whose summary line names another head stays a skip. · verify: `cargo nextest run --locked --offline --test worktree_gc_moai_evidence`
- AC-5 (REQ-1): an `audit-` folder with a schema-valid `findings.json` moves, a malformed one keeps the skip. · verify: `cargo nextest run --locked --offline --test worktree_gc_moai_evidence`
- AC-6 (REQ-5, REQ-8): the five auto-cleanup fixtures pass — completed (declared build dirs freed, notes and receipts kept), active (`recent_change`), dirty (`tracked_changes`), in-review (`live_claim`), aborted-recovery (`not_merged`) — with freed bytes, file count and reasons in the answer. · verify: `cargo nextest run --locked --offline --test worktree_gc_moai_evidence`
- AC-7 (REQ-6, REQ-9): a failed test run keeps its folder with the keep marker; the sweep removes an aged folder of a dead pid, keeps folders of a live or unknown pid, and refuses links and wrong parents. · verify: `cargo nextest run --locked --offline --test check_affected_tmpdir`
- AC-8 (REQ-3, REQ-5, REQ-6): the dangerous path is exercised in a throwaway — a real `worktree-remove-apply` removal with a real evidence move and a real sweep deletion, plus one refused case, all in a temporary repository and HOME; the READY receipt names that run. · manual: the auditor reads the READY receipt and the throwaway log folder.
- AC-9 (REQ-2, REQ-3): the receipt for a change that adds the test file is taken with the join tree's own build, and the READY note quotes that line. · manual: the auditor reads the READY receipt's command lines.

## Scope

- write: `src/worktree_gc.rs`
- write: `src/worktree_cleanup.rs`
- write: `src/check_affected/tmp.rs`
- write: `src/ops/worktree_remove_plan.rs`
- write: `src/ops/worktree_remove_apply.rs`
- write: `src/ops/worktree_gc_plan.rs`
- write: `src/ops/worktree_gc_apply.rs`
- write: `tests/worktree_gc_moai_evidence.rs`
- write: `.moai/specs/SPEC-20261204-worktree-gc-moai-evidence/spec.md`

Shared files by line lease, never whole-file scope: `tests/fixtures/state_folder_literals/allow.tsv`, `tests/home_write_scan.rs`, `tests/home_env_readers.rs`, `src/reports_move.rs` (one visibility line so the verified move lives once), and their text-reading pin tests if a contract row must move in the same change.

## Plan

- The user approves this SPEC through the leader (tier 2: deletion and move paths). Implementation starts only after the approval block lands in this file (transplanted unchanged from the decision record).
- Step 1: RED fixture module `tests/worktree_gc_moai_evidence.rs` modeled on `tests/worktree_remove_confirm.rs` (real binary, temporary HOME git fixture, aged worktrees, process-table seam).
- Step 2: recognition core beside `ignored_split` in `src/worktree_gc.rs` — an evidence classifier returning (evidence entries, human kept), rules per REQ-1, re-implementing the ~15-line summary word rules locally (the receipt judge is private and its module is outside scope).
- Step 3: plan tail — an `evidence_only` fact, the remove arm in the `decide()` tail, `evidence_moves` + `evidence_kinds` in the candidate JSON, move pairs bound into the digest; home resolution at plan time, unresolvable HOME keeps the skip (fail-closed).
- Step 4: apply — thread the integration tip into the fresh re-check so evidence-only entries pass it; execute moves with the reports-move semantics under `home_write::check`, then remove; failure and half-move recovery per REQ-3.
- Step 5: landing cleanup sweep in `src/worktree_cleanup.rs` (bounded trim-only pass, same automatic reference, `trim_files` count added in the plan answer); before this step, ask C-662's holder if that lane is active.
- Step 6: temp-folder marker and sweep in `src/check_affected/tmp.rs` (REQ-6; in-module tests beside the existing keep tests).
- Step 7: GREEN — the two-sided cases, the five cleanup fixtures, the temp-folder cases; then `cargo fmt --all`, clippy, and the named modules in a heavy slot.
- Step 8: gates and receipt — `allow.tsv` row (counts regenerated with `MOAI_STATE_LITERALS_WRITE=1`), pin-row updates if the scan contracts flag them, then the READY receipt with the join tree's own build (`cargo build --bin moai`, then `./target/debug/moai check affected …`) and the throwaway dangerous-path run of AC-8.

## Risks

- 잘못 알아본 손실은 설계로 막혀요: 인식은 오직 "먼저 검증 이동, 그 뒤 삭제"로만 승격하고, 사람 파일은 하나만 있어도 skip이고, 모르는 것은 fail-closed예요. 남는 위험은 기록이 없는 클래스(submit, audit findings)의 모방 폴더가 이동될 수 있다는 것인데 — 이동은 삭제가 아니라 바이트 보존이라 데이터 손실은 없어요(D-2).
- 이동 후 삭제가 실패하면 반쯤 옮겨진 상태가 남지만 다음 미리보기가 같은 내용을 다시 remove 후보로 계산해 회복돼요(SPEC이 이 회복을 이름 부름 — 감사자가 손실로 읽지 않게).
- apply 경로의 HOME 쓰기는 `home_write::check`으로 막고, 위험 경로 증거는 throwaway의 실제 삭제·이동·거절 세 가지를 보여요(AC-8).
- 새 guard 테스트(인식 규칙, 스윕 게이트)마다 READY에 `guard-mutant:` 줄이 필요해요(tier 2).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 인식 등급: 1등급 기록(check-affected 요약 줄 재파싱+head 접미사 일치), 2등급 스키마(audit findings.json), 3등급 모양+조상(submit 게이트 로그 5종+tip 조상) — `check-fast-`와 낱개 바이너리는 알아보지 않는다 | 리서치: 요약 줄만 폴더 안 기록이 있음; check-fast는 요약이 없음 | 뒤카드가 기록을 더하면 등급을 올린다 |
| D-2 | submit 폴더는 원장 인용 읽기 없이 조상+모양으로 알아본다 — src/ledger/ 확장(노트 검색 함수)은 이 카드가 하지 않는다 | 인용 읽기 함수가 오늘 없어 확장이 필요; 잔여 위험은 모방 폴더가 "이동"될 뿐 삭제도 손실도 없음 | 리더가 허용하면 인용 검증을 더하는 후속 변경 |
| D-3 | 목적지 배치: 보고서 폴더 아래 `worktree-evidence/<워크트리 폴더 이름>/<원래 상대 경로>` — 같은 이름이 있으면 그 항목을 거절하고 워크트리를 남긴다 | READY 노트가 인용한 `target/…` 접미사가 목적지에서도 읽히고, 워크트리 이름이 충돌을 나눠 줌 | 배치 상수를 바꾸는 후속 카드 |
| D-4 | 이동과 삭제는 하나의 apply(하나의 permission reference + plan digest)에서 순서대로 — 이동 실패는 그 항목의 삭제를 중단하고, 반쯤 옮겨진 상태는 재미리보기로 회복 | 두 번 확인은 확인 부담만 두 배이고 "옮겨졌는데 워크트리가 남는" 창을 만든다 | 분리형 두 단계 명령으로 되돌리는 카드 |
| D-5 | B(자동 정리)는 랜딩 정리(`worktree_cleanup::clean`)에 한 번의 bounded trim-only 스윕 패스로 연결하고, 같은 자동 permission reference를 쓴다; `Trigger::Verdict`는 연결하지 않는다(호출자가 스코프 밖 — 뒤카드) | 랜딩이 완료 사건이고 참조-트랜잭션 큐가 이미 재시도 증거를 남김 | Verdict 연결은 감사 판정 명령 스코프를 넓히는 뒤카드 |
| D-6 | 임시 폴더: 실패 keep 시 `moai-keep.json` 표식(0600: 생성 시각·pid·사유) + 다음 `prepare` 때 그 루트 안에서만 스윕(이름 정확 일치, 실제 폴더 재검증, pid가 죽었을 때만, 나이 14일 이상; 모르는 pid는 보존). 대안인 hygiene 확장(CACHEDIR.TAG 조건 불일치), 카드 종료 사건(폴더와 카드를 잇는 기록 없음), 표식 전용(죽은 실행은 표식을 못 남김)은 기각 | REQ-20의 실패 증거 보존을 유지하면서 다음 실행이 제거하게 함; 실측 132개 2.2GB | 보존 기간 변경(7/30일)이나 스윕 시점 변경은 상수·호출 위치만 고치는 후속 카드 |
| D-7 | 꼬리 변경은 공유된다: card land의 정리와 `worktree-gc-plan/-apply`도 증거 전용 워크트리를 같은 규칙으로 이동·삭제한다(엄격한 추가 변경) | 카드 본문이 "랜딩된 워크트리"일반으로 말하고, 사용자 결정 노트 12740의 흐름도 랜딩 뒤 자동 정리를 원함 | `remove_place` 한정으로 좁히는 후속 카드 |

## Result

- 작업: 랜딩된 워크트리의 moai 증거를 기록으로 알아보고 이동 뒤 삭제 후보로 보이게 했어요(인식 코어·계획 꼬리·apply 이동-삭제), 랜딩 정리에 bounded trim-only 스윕을 연결했고(자유 바이트·파일 수·사유 기록), 실패·중단 실행의 임시 폴더에 keep 표식과 다음 실행 스윕을 더했어요. 커밋은 SPEC 승인부터 RED·구현 슬라이스·재구성·팁 캐치업 머지까지 원장 노트 12791·12797·12823·12880에 순서대로 남아요.
- 검증: `env -u CLAUDE_CODE_SESSION_ID ./target/debug/moai check affected --card 2cb4cb2ada9d..1d0040af61c8`을 2026-12-05에 head 1d0040af61c8430c8e8646f0b7f61a9f9d432eb0(팁 2cb4cb2ada 캐치업 머지)에서 실행해 `result=PASS`, targets=151, 전 단계 exit 0이었어요. 이전 팁 빨간불(docs_scans·style_banner)은 별도 카드들이 랜딩한 수정으로 이 head에서 통과해요.
- AC-1: met — worktree_gc_moai_evidence 16/16(양면 픽스처·5케이스 포함)이 영수증 test 단계에서 통과했어요.
- AC-2: met — apply 이동·삭제와 거절 목적지 케이스가 같은 모듈에서 통과했어요.
- AC-3: met — 보존 핀 93건(worktree_gc 계열)과 home_write_scan 42건이 통과했어요.
- AC-4: met — 다른 head를 이름 부르는 영수증 폴더는 skip 유지 픽스처가 통과했어요.
- AC-5: met — audit 스키마 양면 픽스처가 통과했어요.
- AC-6: met — completed/active/dirty/in-review/aborted-recovery 다섯 픽스처가 통과했어요(completed만 trim, trim_bytes·trim_files 기록).
- AC-7: met — check_affected_tmpdir 8건이 통과했어요(keep 표식·스윕 게이트·기존 keep 핀).
- AC-8: met(manual) — 위험 경로는 temp repo+temp HOME에서 실제 바이너리로 이동·삭제·거절을 도는 픽스처 실행이 증거이고, 영수증의 해당 테스트들이 이 head에서 통과했어요.
- AC-9: met(manual) — 영수증은 조인 트리 자체 빌드(`cargo build --bin moai` 뒤 `./target/debug/moai check affected`)로 받았고 READY가 그 명령 줄을 인용해요.
- 남은 것: 없음 — 리뷰와 랜딩만 남아요. guard-mutant 12줄(11 사살·1 마스킹 생존)은 READY에 실려요.
