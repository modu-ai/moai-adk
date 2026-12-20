---
id: SPEC-20261214-card-audit-stats
title: "리뷰 효과를 명령 하나로 집계해요"
status: approved
revision: 1
created: 2026-12-14
approval:
  by: user
  at: 2026-12-15
  basis: "카드 결정 노트 15314(리더 기록)와 결정 기록 2026-12-15 03:08 KST 줄: 사용자가 승인 (권장)을 골랐어요. 레인은 두 곳의 approval_digest가 spec show 값과 같은지 확인했어요. 레인은 그 선택을 직접 보지 않았고 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:8399d1d8ac0b5b4d1e3498eca289b150877f8e13cec19db3044a1df0ea7952d8"
---

# 리뷰 효과를 명령 하나로 집계해요

## Intent

리뷰가 찾은 결함 수를 적는 곳이 없어서, 판정의 실패율만으로는 리뷰가 결함을 걸러내는지 알 수 없었어요. 이 SPEC은 판정에 결함 수와 "소견을 먼저 적었는지"를 기록하고, 통과 뒤 CI·릴리스 실행에서 드러난 결함을 적고, 장부만 읽어 기간별 수치를 내요. 이미 리뷰를 통과한 head `8426b79f1b1ed0a2ceca79a775499f1024c1efe3`의 동작을 그대로 적고 새 기능은 더하지 않아요.

## Docs

- `moai card verdict`에 `--defects-blocking N`, `--defects-nonblocking N`, `--findings-first true|false`가 생겨요. 주지 않으면 판정 기록은 지금과 같아요.
- `moai card exposed <카드> --kind ci --run 4242 --defects 2`는 PASS 뒤 CI·릴리스 실행이 드러낸 결함을 장부에 적어요.
- `moai card audit-stats --days 28 --bucket week`는 기간별 판정, 결함 수, 소견 먼저 여부, 열린 기준, 드러난 실패를 JSON으로 내요. 사용자 문서 파일은 바뀌지 않고 안내는 명령 도움말에 있어요.
- 속하는 개념: 카드 장부, 리뷰 판정.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card verdict` is given both `--defects-blocking` and `--defects-nonblocking`, the command shall record the two counts as `defects.blocking` and `defects.non_blocking` in the verdict event payload.
- REQ-2 (REQ-1): IF `card verdict` is given only one of the two defect counts, THEN the command shall refuse the call and write nothing.
- REQ-3: When `card verdict` is given `--findings-first true|false`, the command shall record that value as `findings_first` in the verdict event payload. · failure: none — 옵션 값은 명령줄 파서가 먼저 거절해요.
- REQ-4: Where a `card verdict` call gives none of the new options, the command shall write the same payload keys as before, so a repeat of an earlier call writes nothing.
- REQ-5: The command `card audit-stats` shall print, for each period of the window (`--bucket day` or `week`, a week from Monday UTC, `--days` 1 to 3650, default 28) and as a total, the pass and fail verdicts (the newest verdict of each card, head and reviewer), the recorded and unrecorded defect counts, the findings-first counts, the criteria held open at landings, the criteria still open now and the exposed CI and release runs.
- REQ-6: While `card audit-stats` runs, the command shall write nothing to the ledger, the project or HOME.
- REQ-7: IF the project has no ledger, THEN `card audit-stats` shall print zeros with `ledger: "absent"`, exit 0 and create nothing.
- REQ-8: IF `--days` is outside 1 to 3650 or `--bucket` is neither `day` nor `week`, THEN `card audit-stats` shall refuse the call and write nothing.
- REQ-9: When `card exposed` is called for a card that has a PASS verdict, the command shall append one `card.exposed` event with the kind (`ci` or `release`), the run, the head (default: the newest passed head) and the defect count (default 1).
- REQ-10 (REQ-9): IF the card has no PASS verdict, the kind is neither `ci` nor `release`, the run is blank or has a secret-shaped word, or the head is not 40 lowercase hex, THEN `card exposed` shall refuse the call and write nothing.
- REQ-11: When `card exposed` names a card, kind and run that an earlier call recorded, the command shall write nothing and answer the first event. · failure: none — 반복 호출은 읽기만 해요.
- REQ-12: The help of `card audit-stats` and `card exposed` shall state first whether the command reads or writes the ledger, followed by its options.

## Acceptance

- AC-1 (REQ-1, REQ-3): 결함 수와 `findings_first`를 준 판정의 이벤트 payload에 그 값이 들어요 · verify: `cargo test --locked --offline --test card card_audit_stats_cli::ac1_verdict_records_defects_and_findings_first`
- AC-2 (REQ-4): 새 옵션 없는 판정의 payload 키가 그대로이고 반복 호출은 아무것도 쓰지 않아요 · verify: `cargo test --locked --offline --test card card_audit_stats_cli::ac1_verdict_without_new_flags_is_unchanged_and_repeat_writes_nothing`
- AC-3 (REQ-2): 결함 수 하나만 주거나 음수를 주면 거절하고 아무것도 쓰지 않아요 · verify: `cargo test --locked --offline --test card card_audit_stats_cli::ac1_defect_counts_must_come_together`
- AC-4 (REQ-5, REQ-6): 창 안의 판정·결함·열린 기준·드러난 실행만 기간별로 세고 합계를 내요 · verify: `cargo test --locked --offline --test card card_audit_stats_cli::ac2_audit_stats_counts_per_period`
- AC-5 (REQ-5): 같은 검토자·head의 판정을 다른 수로 다시 적으면 최신 하나만 세요 · verify: `cargo test --locked --offline --test card card_audit_stats_cli::ac2_a_verdict_repeated_with_other_counts_counts_once_by_newest`
- AC-6 (REQ-9, REQ-10, REQ-11): PASS 없는 카드와 잘못된 값은 거절하고, 실행은 한 번만 세고, 반복 호출은 쓰지 않아요 · verify: `cargo test --locked --offline --test card card_audit_stats_cli::ac2_exposed_ci_and_release_runs_are_counted_and_repeat_is_idempotent`
- AC-7 (REQ-6, REQ-7): 장부 없는 프로젝트는 0을 내고 아무것도 만들지 않아요 · verify: `cargo test --locked --offline --test card card_audit_stats_cli::ac2_audit_stats_on_absent_ledger_prints_zeros_and_creates_nothing`
- AC-8 (REQ-12): 새 명령과 바뀐 명령의 도움말이 옵션을 말해요 · verify: `cargo test --locked --offline --test card card_audit_stats_cli::ac3_help_of_new_and_changed_commands_names_the_flags`
- AC-9 (REQ-5, REQ-8): 기간 시작(월요일 UTC)과 옵션 한계를 지켜요 · verify: `cargo test --locked --offline --lib card::audit_stats::tests`

## Scope

- write: `src/card/audit_stats.rs` (새 파일)
- write: `src/card/verdict.rs`
- write: `src/card/mod.rs`
- write: `src/ledger/workflow.rs`
- write: `src/ops/card.rs`
- write: `tests/card/card_audit_stats_cli.rs` (새 파일)
- write: `tests/card/main.rs`
- write: `.moai/specs/SPEC-20261214-card-audit-stats/spec.md`
- forbidden: 장부 스키마 이행, 랜딩·게이트 판단 코드

`card exposed`는 기록 전용이라 어느 세션이든 쓸 수 있고 게이트·랜딩 판단에 쓰지 않아요.

## Plan

1. 리뷰를 통과한 head `8426b79f1b1ed0a2ceca79a775499f1024c1efe3`는 이미 구현돼 있어요. 코드는 바꾸지 않아요.
2. 이 SPEC을 사용자가 승인하면 카드에 연결하고 그 head를 랜딩해요.

## Interview

- none: 이미 구현되어 리뷰를 통과한 head의 동작을 그대로 적는 SPEC이라 별도 인터뷰를 하지 않았어요. 승인은 리더 채팅에서 사용자가 골랐어요.

## Result

구현 head `8426b79f1b1ed0a2ceca79a775499f1024c1efe3`(base `3fbe4eb280b0e0902c0b52775373d31d7e411e09`)의 READY 노트(작성자 레인 기록)에서 옮겨요. 이 SPEC을 쓰는 동안 다시 실행하지 않았어요.

- 카드 체크(macOS): `result=PASS`, `diff_check=0 fmt=0 ledger=0 clippy=0 windows_clippy=0 test=0`. Windows 대상은 컴파일만 했어요.
- 전: 이 값을 한 명령으로 내는 방법이 없었어요. 카드 본문의 2026-12-10 sqlite3 측정(pass 923 / fail 61, 랜딩 뒤 열린 기준 76)이 전부였어요.
- 후: `card audit-stats --days 28 --bucket week` 합계 pass 974 / fail 63, 결함 기록 0건·미기록 1037, 랜딩 871건 중 랜딩 시점에 붙든 기준 204, 지금 열린 기준 70, 드러난 CI 0·릴리스 0. 결함·소견 열은 이 변경이 랜딩된 뒤의 판정부터 쌓이고, 드러난 실행 0은 "측정 안 함"이에요.
- 실행 안 함: 전체 `cargo test`, Windows·Linux 실행.
