---
id: SPEC-20261212-card-gate-floor
title: "the tier 2 floor names the card submit, receipt, verdict and ownership gate code under src/card"
status: approved
revision: 1
created: 2026-12-12
approval: {by: user, at: 2026-12-12, basis: "사용자 결정(이 SPEC의 승인, 2026-12-12 19:01 KST; 리더 USER-DECISION 노트 14783, 결정 로그 268행)", digest: "sha256:e0d77f667a762715cfad139b605209435791b025b92519949607d64af46811c4"}
---

# the tier 2 floor names the card submit, receipt, verdict and ownership gate code under src/card

## Intent

tier 0·1 head는 체크 결과와 테스트 약화 검사만으로 리뷰 없이 랜딩해요(결정 244, moai 128부터 켜짐). 그런데 바닥 목록(`src/gate.rs` `FLOOR_CLASSES`)에서 `src/card` 아래는 `src/card/land` 하나뿐이라, READY 체크 결과 확인(`ready_receipt.rs`), 제출(`submit.rs`), 판정(`verdict.rs`), 리뷰 이동·tier 0·1 랜딩 경로(`work.rs`), 예약 소유권(`dispatch.rs`)처럼 "무엇이 랜딩될 수 있는지"를 거르는 코드를 바꾼 head도 tier 0·1로 읽혀 리뷰 없이 랜딩될 수 있어요. v4 릴리스 리뷰가 1순위로 짚은 빈틈이에요. 이 SPEC은 `src/card` 전체를 파일별로 읽고 게이트 역할을 하는 파일만 바닥에 더해요. 더하기만 하고 어떤 항목도 빼거나 좁히지 않아요.

## Docs

리뷰 계약(`skills/moai/references/audit.md`)의 "Audit tiers" 절이 tier 2 바닥 경로 목록을 말해요. 이 목록이 아래 D-2의 접두사 19개만큼 길어져요. 리뷰어와 레인에게 달라지는 점은 하나예요: 그 파일을 바꾸는 head는 tier 2라서 승인된 SPEC과 다른 세션의 리뷰가 필요해요. `src/card`의 나머지 파일(목록은 D-3)은 그대로 변경으로 판단해요.

## Non-goals

- `src/ledger/` 아래(`workflow.rs`·`reservation.rs`·`close.rs`·`sweep.rs`·`adopt.rs`)의 게이트 규칙, `src/ops/card.rs`, `src/landcore.rs`, `src/scope.rs`는 이 SPEC이 읽지 않아요. 같은 방식의 조사가 필요하면 별도 카드로 해요(D-4).
- 바닥 경로를 프로필 키로 옮기는 일과 `FLOOR_OUTSIDE`, `check affected`의 `NARROWED_FLOOR`는 건드리지 않아요.
- 기존 항목을 빼거나 좁히거나 다른 클래스로 옮기지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the gate judges a changed path that starts with one of the nineteen prefixes of D-2, the floor shall be tier 2 for that path whatever tier the body or the READY note states · failure: none — a prefix lookup in a constant table
- REQ-2: The floor table `FLOOR_CLASSES` shall name each of those nineteen prefixes once, with the class D-2 gives it.
- REQ-3: When `moai bundle check` judges a head that changes a file under one of those prefixes, its answer shall give `audit_floor` 2 · failure: none — it reads the one floor table
- REQ-4: When the landing floor or `audit-gate` judges such a head, it shall give the same tier 2 as `bundle check` · failure: none — it reads the one floor table
- REQ-5: The "Audit tiers" list of the audit contract shall name every prefix of `TIER2_PREFIXES` exactly as the code does, the nineteen included.
- REQ-6: The floor shall keep every entry it held before this change with the class it had.
- REQ-7: The list `FLOOR_OUTSIDE` shall stay as it is.
- REQ-8: When a file is added under `src/card`, the classification test shall fail unless that file is on the floor or on the named off list with a reason · failure: none — a test over the folder listing

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-6, REQ-7): `tier_of(Some(0), …)` and `on_floor` give tier 2 and true for a file under each of the nineteen prefixes, the table holds each prefix once with its class, and every entry of the earlier table is still there with its class · verify: `cargo test --locked --offline --test card card_gate_floor`
- AC-2 (REQ-3, REQ-4): a head that changes one file under each new prefix gets `audit_floor` 2 from `bundle check`, the same from the landing floor and from `audit-gate`, and `src/card/command.rs` (off the floor) stays below 2 · verify: `cargo test --locked --offline --test gate_registry_tier card_gate_code`
- AC-3 (REQ-5): the audit contract's tier 2 list and `TIER2_PREFIXES` agree (the existing equality test) and the list names the nineteen · verify: `cargo test --locked --offline --test next_flow_skill_scan refs_audit_tier_list`
- AC-4 (REQ-8): every file under `src/card` is on the floor or on the off list of the test, each off entry exists and is off the floor, and the test names the file it would refuse · verify: `cargo test --locked --offline --lib card_floor_walk`

## Scope

- write: `src/gate.rs`, `skills/moai/references/audit.md`, `skills/moai/references/source-manifest.json` (the sha256 line of audit.md, through `card line-lease`), `tests/card/card_gate_floor.rs` (new), `tests/card/main.rs` (its module line), `tests/gate_registry_tier.rs`, `tests/bundle_check_cli.rs` and `tests/check_affected_card_select.rs` (their plain-path example moves from `src/card/work.rs` to `src/card/stats.rs`, which stays off the floor), `tools/repo_scans.json` (one scan entry, through `card line-lease`)
- read-only: every file under `src/card/`, `src/check_affected.rs`, `src/bundle.rs`, `src/ledger/`, `tests/next_flow_skill_scan.rs`
- forbidden: removing, narrowing or renaming an existing floor entry, changing `FLOOR_OUTSIDE` or `NARROWED_FLOOR`, and any change of a gate's behaviour

## Plan

1. Write `tests/card/card_gate_floor.rs`, the walk unit test of `src/gate.rs` and the new test of `tests/gate_registry_tier.rs` first and see them fail (RED).
2. Add the nineteen entries to `FLOOR_CLASSES` in `src/gate.rs`, with the doc comment that says why `src/card` is listed file by file.
3. Add the same prefixes to the tier 2 list of `skills/moai/references/audit.md` and update the sha256 line of the manifest.
4. Run the targets of AC-1 to AC-4, then `cargo fmt --all` and `check affected --card`.

## Risks

- Every later change of these files is tier 2: an approved SPEC linked at `card review` and an independent review. That is the intent, and the cost shows as more tier 2 cards under `src/card`.
- The installed `moai` reads the floor compiled in. Until the installed binary is rebuilt from a tip that holds this change (the stable channel, decision 245), `bundle check` and `land-queue` still judge these paths as before; heads that land in between are not caught.
- `check affected --card` names the new paths as `audit floor` in `card_wide` but keeps the card set (SPEC-20261207-lean-checks-auto-landing REQ-2, `tests/check_affected_card_areas.rs` AC-9); the full set runs at the landing check, as for `src/card/land.rs` today. A fixture in the tests that uses `src/card/work.rs` as an ordinary changed path would now be a floor path; the run of the affected targets shows which, and only the example path of such a fixture moves to another ordinary file, never an assertion.
- A reader of `src/card` files may judge a file differently (for example `take_scope.rs`, `wip_limit.rs`). The off list gives one reason per file, so the user can move a file onto the floor with one line.

## Interview

- none: 결정 244(tier 0·1 자동 랜딩)와 승인된 SPEC-20261207-lean-checks-auto-landing의 바닥 클래스를 그대로 따르고, 이 SPEC은 `src/card`의 파일 목록만 더해요. 사용자는 D-2 목록과 D-4(`src/ledger` 등은 별도 카드)를 읽고 승인했어요(USER-DECISION 노트 14783).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | Entries are path prefixes, one per file (`src/card/submit`), not exact names | the floor is prefix based (`on_floor`), and a file added later beside it (`submit_new.rs`) stays on the floor, as `src/card/land` does today | remove the entry from `FLOOR_CLASSES` and the audit contract list |
| D-2 | On the floor (19). Gates: `src/card/guard` (the `reference-transaction` hook that refuses every move of the integration branch the landing's intent record does not name; `guard.rs`, `guard/repoint.rs`), `src/card/ready_receipt` (a READY or REPAIRED note is kept only with the PASS receipt of its head), `src/card/submit` (the hand-in: fast gates, PASS summary, READY note, floor tier), `src/card/verdict` (the verdict event `card land` reads; reviewer is the host session id), `src/card/roles` and `src/card/auditor_candidates` (author, reviewer and lander roles, the independence rule of who may review a card), `src/card/work` (`card review`, `card done`, `lands_on_check_result` that lets a tier 0·1 head land on its check result, `review_spec_gate`, `card check`), `src/card/dispatch` (take, release, handoff and scope: the reservation, its generation and the write fence), `src/card/finish` (closes a card in the transaction landing uses, with proof of the landing head), `src/card/drift` (the integration branch against the ledger, the refusal `card land` makes), `src/card/spec_link` (the SPEC link and the approved-SPEC gate of `card review`), `src/card/ci_check` (the card check on Actions and on the Windows and macOS runners; it writes the `summary.txt` receipt that `submit` and landing read, and pushes `candidate/**`; `ci_check.rs`, `ci_check_os.rs`), `src/card/early_reclaim`, `src/card/adopt` and `src/card/repair` (taking over or correcting a reservation another session holds). Release: `src/card/remote_copy` (pushes the integration branch to its remote after a landing). UserFiles: `src/card/cleanup` (removes worktrees and branches of closed cards), `src/card/follow` (`git read-tree -m -u` moves the files of the worktree that has the integration branch checked out), `src/card/rescue` (`git add -A` and commit of what a gone holder left uncommitted) | read of every file of `src/card` for what it writes, deletes, pushes or lets land, against the five classes of SPEC-20261207-lean-checks-auto-landing REQ-10; `src/card/land` (with `land.rs`, `landed.rs`, `land/`) is already on the floor | remove the entry; it changes only the tier of heads that touch the file |
| D-3 | Off the floor, each judged by its change: `base_failures.rs` (reads a log and words a message, "decides nothing" by its own doc), `overlap.rs` (advice, nothing refuses), `wip_limit.rs` (a work cap on `take` and `add`; loosening it lands nothing), `take_scope.rs` (where a take gets its scope; the fence itself is `dispatch.rs` and the ledger), `ready_leftovers.rs` (the `leftovers:` line of a hand-back note), `note_terms.rs` (a word list), `split.rs` (composes `card reclaim`, `withdraw` and `finish`, every gate of which still holds), `sweep.rs` (reads input; the rules are `ledger::sweep`), `offer.rs`, `precheck.rs`, `stale.rs`, `stats.rs`, `orchestrate.rs`, `timeline.rs`, `wait.rs`, `query.rs`, `inbox.rs`, `hold_candidates.rs`, `similar.rs`, `resume_pick.rs`, `command.rs`, `input.rs`, `export_db.rs`, `export_dir.rs`, `export_format.rs`, `mod.rs` | the same read; each is read-only, a word list, advice or a composition of listed files | move it onto the floor by one entry and one line of the test |
| D-4 | `src/ledger/` (`workflow.rs`, `reservation.rs`, `close.rs`, `sweep.rs`, `adopt.rs`, `scope_return.rs`), `src/ops/card.rs`, `src/landcore.rs` and `src/scope.rs` are not on the floor and are not changed here; they hold the transactions the listed files call, so a separate card reads them the same way | keeps this SPEC to the stated `src/card` list and to additions only; the gap is recorded so the user decides | none needed |
| D-5 | A test walks `src/card` and fails for a file that is neither on the floor nor on its off list, so a gate file added later cannot stay off the floor by being unnoticed | the same class of gap (a new gate file under a folder that has one floor entry) would otherwise repeat | delete the test |

## Result

- AC-1 충족: `tests/card/card_gate_floor.rs`가 열아홉 접두사를 한 번씩, 클래스와 함께, 접두사마다 tier 2 예시 파일 하나로 확인하고, 이전 바닥 항목 전부가 클래스까지 그대로 있는지 확인해요. `FLOOR_OUTSIDE`는 바뀌지 않았어요. verify `cargo test --locked --offline --test card card_gate_floor`: 2개 중 2개 통과.
- AC-2 충족: `tests/gate_registry_tier.rs`의 `card_gate_code_is_tier_2_in_bundle_check_the_landing_floor_and_audit_gate`가 열아홉 접두사마다 파일 하나씩 `bundle check`·랜딩 바닥·`audit-gate`에서 `audit_floor` 2를 확인하고, 바닥 밖인 `src/card/command.rs`는 2 미만이에요. 카드 체크에서 통과했어요.
- AC-3 충족: `skills/moai/references/audit.md`의 tier 2 목록이 열아홉 접두사를 이름으로 담고, `refs_audit_tier_list`가 통과했어요(`next_flow_skill_scan` 80개 중 80개). 이 파일은 크기 한도 8192바이트 안(8177바이트)이에요. 한도를 맞추려고 규칙이 아닌 서술만 줄였고, 리뷰 FAIL 뒤에 보류 해제 규칙의 "그 리뷰어의 같은 head" 조건과 "바뀐 규칙은 그 규칙으로 판단받지 않는다", "작성한 세션은 별도 컨텍스트에 넘긴다" 문장을 원문 그대로 되돌렸어요.
- AC-4 충족: `src/gate.rs`의 `card_floor_walk`가 `src/card`를 훑어 바닥에도 바닥 밖 목록에도 없는 파일을 이름으로 거절하고, 바닥 밖 목록의 각 항목이 실제로 있고 바닥 밖인지 확인해요. verify `cargo test --locked --offline --lib card_floor_walk`: 2개 중 2개 통과. 훑기는 단위 테스트라서 저장소 스캔 훑기를 새로 만들지 않고, `tools/repo_scans.json`에 항목 하나로 올렸어요.
- 리뷰가 짚은 비차단 항목: D-3의 이유가 코드와 다른 파일이 있어요(`input.rs`는 카드 글의 비밀값 검사를 하고, `take_scope.rs`는 공유 파일 목록과 쓰기 범위를 다루며, `overlap.rs`는 모듈 문서만 조언이라고 해요). 이 SPEC의 승인된 요구는 열아홉 접두사로 고정돼 있어서 바꾸지 않았고, 별도 카드가 다시 판단해요.
- 카드 체크: base `143975bf320b` head `04940cfdb166`, `selection=card`, `card_deferred=audit-floor`, `diff_check=0 fmt=0 ledger=0 clippy=0 windows_clippy=0`, `result=PASS`. 앞선 head는 추가 테스트 표 검사(영역이 옮겨졌고 훑기에 스캔 항목이 필요함)와, `src/card/work.rs`를 평범한 경로로 쓰던 테스트 3개, 줄인 계약 문장 pin 1개에서 실패했고, 모두 테스트를 약하게 하지 않고 고쳤어요.
- 하지 않은 일(결정에 따라): `src/ledger/`, `src/ops/card.rs`, `src/landcore.rs`, `src/scope.rs`의 게이트 규칙은 바닥 밖이에요. 별도 카드가 조사해요.
- 설치된 `moai`는 컴파일된 바닥을 읽으므로, 초록 팁에서 다시 빌드해 설치할 때까지(결정 245) `bundle check`와 `land-queue`는 이 경로를 예전대로 판단해요.
