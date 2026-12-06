---
id: SPEC-20261206-reuse-ready-receipt
title: "재사용된 체크 결과도 READY 체크 결과로 읽기"
status: approved
revision: 1
created: 2026-12-06
approval: {by: user, at: 2026-12-06, basis: "사용자 결정 2026-12-06 18:26 KST: 리더 대화에서 승인 (추천)을 골랐어요(결정 노트 13215, 결정 기록 같은 시각 줄). 승인 질문은 노트 13213의 질문이고, 대상은 개정 1 커밋 adecd026b6이에요. digest는 moai spec show로 다시 읽은 approval_digest이고 리더가 읽은 값과 같아요.", digest: "sha256:64415c0686fd452d89a1e896253e4543b674b1e9beebf28251b00a2b643469d0"}
---

# 재사용된 체크 결과도 READY 체크 결과로 읽기

## Intent

`moai check affected`가 같은 입력의 앞선 결과를 재사용하면 요약 한 줄은 `result=PASS` 뒤에 `reused_of=<폴더>`가 붙고, `head=`는 처음 실행한 head 값이에요. READY 게이트(`src/card/ready_receipt.rs`의 `judge`)와 `card submit`(`src/card/submit.rs`의 `pass_summary`)은 마지막 낱말만 읽어서 이 줄을 "PASS가 아님"으로 보고, 새 HEAD에서는 head가 달라 그 head의 체크 결과로도 인정하지 않았어요. 그래서 재사용으로 아낀 무거운 실행을 READY 때 다시 돌려야 했어요. 요약을 읽는 곳이 `result=` 낱말을 위치와 상관없이 하나만 읽게 하고, 재사용 요약이 지금의 head를 말하게 해요.

## Docs

레인이 같은 입력으로 `check affected --card`를 두 번 돌리면 두 번째는 무거운 실행 없이 재사용돼요. 그 요약 줄은 지금의 head를 `head=`로 말하고 `reused_of=`로 원래 실행 폴더를 가리켜요. 예: `check-affected base=53ac3baff2e4 head=ec7538a92365 ... result=PASS reused_of=<폴더>`. 이 줄은 `card submit`과 READY 게이트에서 그 head의 체크 결과로 통과해요. `card land-batch`는 `reused_of=`가 있는 결과를 체크를 건너뛸 근거로 세지 않고 지금처럼 체크를 돌려요.

## Non-goals

- 재사용 조건 자체(같은 base·트리·선택·툴체인 키)는 바꾸지 않아요.
- `card land-batch`의 체크 생략 조건은 넓히지 않아요. 레인 체크 결과로 체크를 건너뛰는 것은 SPEC-20261206-batch-landing-reuse가 맡아요.
- `src/worktree_gc.rs`가 요약의 마지막 `result` 낱말을 읽는 곳은 이 SPEC 밖이에요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the READY gate or `card submit` reads a check summary, the reader shall take the one `result=` word of the line wherever it stands.
- REQ-2 (REQ-1): IF the line has no `result=` word or more than one, THEN the reader shall refuse it as a check result and say which of the two it is.
- REQ-3: When `check affected` answers with a reused result, the summary line shall carry the current HEAD in `head=` and keep `reused_of=` naming the run it stands on. · failure: none — a run that finds no earlier result is a normal run and writes its own summary.
- REQ-4: When a summary line carries `reused_of=`, `card land-batch` shall not count it as a result that covers a check. · failure: none — a result that is not counted only leaves the check to run.

## Acceptance

- AC-1 (REQ-1, REQ-2): a summary whose `result=PASS` is followed by other words is a check result of its head, a line with no result word or two of them is refused with that reason, and `card submit` quotes the reused line · verify: `cargo nextest run --offline --locked --lib -E 'test(a_reused_summary)'`
- AC-2 (REQ-1): `card submit` on a head whose receipt is a reused summary passes with no new run of the check · verify: `cargo nextest run --offline --locked --test card -E 'test(card_submit_cli::a_reused_summary)'`
- AC-3 (REQ-3): a second run on an amended commit with the same tree runs no second test pass, names the new head in `head=`, drops the old head, and keeps `reused_of=` and the first run's folder · verify: `cargo nextest run --offline --locked --test check_affected_defaults_cli -E 'test(a_reused_summary)'`
- AC-4 (REQ-4): a reused result that names the head still covers nothing in `card land-batch` · verify: `cargo nextest run --offline --locked --lib -E 'test(a_reused_result_covers_nothing)'`

## Scope

- write: `src/card/ready_receipt.rs`
- write: `src/card/submit.rs`
- write: `src/check_affected.rs`
- write: `src/card/land/batch.rs`
- write: `tests/check_affected_defaults_cli.rs`
- write: `tests/card/card_submit_cli.rs`
- write: `.moai/specs/SPEC-20261206-reuse-ready-receipt/**`

## Plan

1. (했어요) 재사용 요약을 읽는 두 곳의 차이 조사: `judge`(READY 게이트), `pass_summary`(`card submit`), `receipt_covers`(`land-batch`)가 마지막 낱말을 읽고 있어요.
2. (했어요) 먼저 RED 테스트: 재사용 요약이 READY 체크 결과가 되지 않음, 새 HEAD에서 `head=`가 옛 값임.
3. (했어요) `result_of`(`result=` 낱말을 하나만 읽고 없거나 둘이면 이유를 돌려줌)를 `ready_receipt.rs`에 두고 `judge`와 `pass_summary`가 쓰게 해요. `reuse_answer`가 `head=`를 지금 head로 바꾸고 `reused_of=`를 붙여요.
4. (했어요) `batch.rs`의 `land-batch` 회귀 테스트로 REQ-4를 고정해요(코드 변경 없음).
5. 새 SPEC 연결 뒤 `cargo fmt --all`과 AC-1~4 verify를 돌리고, READY에서 `moai check affected --card <base>..<head>`를 감싸지 않고 한 번 돌려요.

## Risks

- `src/card/land/batch.rs`는 tier 2 바닥 경로예요. 이 SPEC은 그 파일에 테스트만 더해서 `land-batch`의 동작은 바뀌지 않아요.
- 같은 두 파일(`ready_receipt.rs`, `batch.rs`)을 SPEC-20261206-batch-landing-reuse의 슬라이스 1도 고쳐요. 먼저 랜딩되는 쪽 뒤에 다른 쪽이 새 tip을 머지해요.

## Interview

- Q1: 이미 리뷰를 받은 코드에 SPEC과 승인을 뒤에 붙여도 되나요? → A: 사용자가 승인 (추천)을 골랐어요(2026-12-06 18:26 KST). 코드는 바뀌지 않고, 승인 뒤 이 SPEC 커밋 head로 READY를 새로 내서 다시 리뷰받아요.

## Decisions

| 결정 | 내용 | 근거 | 되돌리기 |
| --- | --- | --- | --- |
| D-1 | 코드는 이미 만들어졌고 리뷰를 받았어요(head `fe1615e429`). 이 SPEC은 같은 변경에 SPEC과 승인을 붙이는 것이고 코드를 바꾸지 않아요 | 리더 지시(2026-12-06): 리뷰 판정이 tier 2인데 카드에 SPEC 연결이 없어 land-batch가 `no_spec`으로 빼요 | 없음 |
| D-2 | `land-batch`의 체크 생략은 이 SPEC이 넓히지 않아요 | SPEC-20261206-batch-landing-reuse 개정 2가 그 조건을 정하고 있어요 | 없음 |
