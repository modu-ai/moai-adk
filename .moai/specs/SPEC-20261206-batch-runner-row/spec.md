---
id: SPEC-20261206-batch-runner-row
title: "land-batch는 체크 러너가 쓴 장부 행이 있을 때만 레인 체크 결과를 재사용"
status: approved
revision: 1
created: 2026-12-06
approval: {by: user, at: 2026-12-07, basis: "사용자 결정 2026-12-07: 리더 세션 질문 도구에서 승인 (Recommended)을 골랐어요(결정 노트 13303, 결정 기록 12-07 ⑬). 대상은 개정 1 커밋 a9c788a13e와 af7cd75250이고, digest는 moai spec show로 다시 읽은 approval_digest이며 리더가 읽은 값과 같아요.", digest: "sha256:7d955921b875a253176a859bf044ef0cc7ae0e75febfda746728507ed1f90563"}
---

# land-batch는 체크 러너가 쓴 장부 행이 있을 때만 레인 체크 결과를 재사용

## Intent

`card land-batch`는 묶음의 모든 head에 레인의 전체 실행 PASS 체크 결과(`target/check-affected-<head12>/summary.txt`)가 있으면 자기 넓은 체크를 건너뛰고(SPEC-20261206-batch-landing-reuse REQ-15) 그 파일에서 스캔 커버도 정해요. 이 파일은 레인이 쓰는 파일이라, 레인이 손으로 만든 PASS 한 줄로 넓은 체크를 건너뛸 수 있어요(게이트 무결성 문제, 사용자 결정 2026-12-07 06:4x KST: 재사용은 두고 체크 러너가 쓴 장부 행에 묶어요). 체크 러너(`moai check affected`)가 끝날 때 자기 결과 한 줄의 digest를 장부에 행으로 남기고, 묶음은 그 행이 있고 파일과 맞을 때만 파일을 재사용해요.

## Docs

`moai check affected`는 실행이 끝나면 `summary.txt`를 쓰고, 같은 순간 장부에 `check.run` 행 하나를 더해요(head, 요약 한 줄의 sha256 digest). `card land-batch`는 레인의 체크 결과를 그 행과 맞춰 본 뒤에만 넓은 체크를 건너뛰어요. 행이 없거나 파일이 행과 다르면 체크를 지금처럼 직접 돌리고, 답의 `receipts_refused`가 head마다 이유를 말해요. 예: `{"card": "<카드>", "head": "<40hex>", "why": "no_runner_row"}`. 레인이 손으로 쓴 `summary.txt`는 더는 체크를 건너뛰게 하지 못해요. 장부 행은 그 모양을 쓰는 사람을 막는 암호 서명이 아니에요(아래 Non-goals).

## Non-goals

- 체크 결과 재사용을 끄지 않아요. 행이 맞으면 지금처럼 재사용해요.
- 키(HMAC)나 서명은 쓰지 않아요. 장부 파일에 직접 쓸 수 있는 세션은 이 행도 만들 수 있고, 그것을 막는 일은 이 SPEC 밖이에요.
- `card submit`과 READY 게이트가 요약을 읽는 방식은 바꾸지 않아요(SPEC-20261206-reuse-ready-receipt).
- 묶음이 자기 넓은 체크를 돌릴 때 쓰는 요약과 `reused_of=` 요약의 처리는 바꾸지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card land-batch` finds a lane receipt for a head and no `check.run` row of the check runner for that head, the batch shall run its own wide check instead of reusing the file. · failure: none — a check that runs is the normal path.
- REQ-2: When the receipt of a head qualifies today and the `check.run` row of that head holds the digest of the file's bytes, the batch shall reuse the receipt as it does now. · failure: none — a receipt that is not reused only leaves the check to run (REQ-3).
- REQ-3 (REQ-2): IF a `check.run` row names the head but its digest differs from the file's bytes, THEN the batch shall run its own wide check and name the head and the reason in `receipts_refused` of its answer.
- REQ-4: When `moai check affected` has written its `summary.txt`, the command shall append one `check.run` row to the ledger with the head, the base and the sha256 digest of the summary line. · failure: none — a run whose row cannot be written reports it in its answer and its result is unchanged, so only the later reuse is lost.

## Acceptance

- AC-1 (REQ-1): a full-run PASS `summary.txt` written by hand, with no row, lands the batch through its own wide check and `receipts_refused` names `no_runner_row` · verify: `cargo nextest run --offline --locked --test card -E 'test(receipt_a_hand_made_receipt_without_a_runner_row)'`
- AC-2 (REQ-2): a stack whose receipts each have a matching row lands with no check run and `receipts_used` lists them · verify: `cargo nextest run --offline --locked --test card -E 'test(receipt_a_stack_with_full_run_receipts_lands_without_a_check)'`
- AC-3 (REQ-3): a file changed after its row was written is not reused, the check runs and `receipts_refused` names `digest_differs` · verify: `cargo nextest run --offline --locked --test card -E 'test(receipt_a_file_that_differs_from_its_row)'`
- AC-4 (REQ-4): the runner's row holds the head, the base and the digest of the summary line, and a second row for the same file is not added · verify: `cargo nextest run --offline --locked --test card -E 'test(receipt_the_runner_row_holds_the_head_the_base_and_the_digest)'`

## Scope

- write: `src/card/land/batch.rs`
- write: `src/card/land/runner_row.rs`
- write: `src/card/land.rs`
- write: `src/ops/check.rs`
- write: `tests/card/card_land_batch_cli.rs`
- write: `.moai/specs/SPEC-20261206-batch-runner-row/**`
- read-only: `src/card/ready_receipt.rs`
- read-only: `src/check_affected.rs`
- forbidden: `src/ledger/schema.rs`

## Plan

1. RED: tests of AC-1 and AC-3 and the changed `receipt` helper of the existing batch tests (it writes the row beside the file, as the runner does).
2. `runner_row.rs`: `record` (appends the `check.run` row; the event key names the head and the digest, so the same file adds one row) and `confirms` (reads the rows of a head and compares the digest of the file's bytes), with unit tests.
3. `ops/check.rs` calls `record` after `write_summary`; a failed write goes into the answer as `runner_row` and changes no result.
4. `receipts_cover` asks `confirms` for each receipt and returns the refusals; the batch answer carries `receipts_refused`.
5. After the approval line: `cargo fmt --all`, AC-1 to AC-4, and `moai check affected --card <base>..<head>` once at READY.

## Risks

- `src/card/land/batch.rs` and `src/ops/check.rs` are tier 2 floor paths; this SPEC is the reason for the change and its approval comes before the check.
- The same `batch.rs` and `tests/card` are held by other open cards; the one that lands first is joined by the other onto the new tip.
- A receipt written before this change has no row, so the first batches after the landing run their wide check once more; nothing else changes for them.
- The ledger is a file a session with write access can edit; the row raises the cost of a forged receipt, it does not make one impossible (Non-goals).

## Interview

- Q1: 레인이 쓰는 체크 결과 파일로 넓은 체크를 건너뛰는 일을 그대로 둘까요, 끌까요, 체크 러너가 쓴 장부 행이나 키에 묶을까요? → A: 사용자가 장부 행에 묶는 쪽(선택 (나))을 골랐어요(2026-12-07). 재사용은 두고 키(HMAC)는 이번 범위가 아니에요.
- Q2: 이 SPEC을 승인할까요? → A: 사용자가 승인 (Recommended)을 골랐어요(2026-12-07, 결정 노트 13303). 승인 뒤 코드의 빌드와 테스트, 카드 체크는 리더가 차례를 알린 뒤에 돌려요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | A lane receipt is reused only with a `check.run` row of the runner whose digest equals the file's bytes | 사용자 결정 2026-12-07 06:4x KST, 선택 (나): 재사용은 두고 체크 러너가 쓴 장부 행에 묶어요 | `receipts_cover`가 행을 묻지 않게 되돌려요 |
| D-2 | The digest is the sha256 of the summary line's bytes, the same `digest` the code uses elsewhere | one place for the digest; the row stays a few bytes | 같은 줄을 지우고 다른 값을 써요 |
| D-3 | The command line of `moai check affected` writes the row, not `run_with` | `run_with` is also called in-process by the batch for its own check, which needs no row | 호출을 `run_with` 안으로 옮겨요 |
| D-4 | No HMAC and no off switch | 사용자 결정 2026-12-07: 키는 이번 범위가 아니에요 | 새 SPEC으로 키를 더해요 |
