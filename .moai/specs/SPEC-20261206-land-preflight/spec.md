---
id: SPEC-20261206-land-preflight
title: "랜딩이 자격을 체크 전에 보고 바로 알리게: 미리보기와 즉시 알림"
status: approved
revision: 2
created: 2026-12-06
branch: spec/land-preflight-20261206
approval: {by: user, at: 2026-12-06, basis: "개정 2: 사용자 결정 2026-12-06 22:29 KST, 리더 대화에서 개정 2를 승인 (추천)으로 골랐어요(결정 노트 13245, 결정 기록 같은 시각 줄). 내용의 선택은 노트 13243(22:26 KST)이고 질문은 노트 13241이에요. 대상은 개정 2 draft 커밋 696d5cf1b4이고, digest는 moai spec show로 다시 읽은 approval_digest이며 리더가 읽은 값과 같아요.", digest: "sha256:7ba3115ce5225839202672c4c04316aaeaaf4323237ee5394f9e9844d15251b9"}
---

# 랜딩이 자격을 체크 전에 보고 바로 알리게: 미리보기와 즉시 알림

## Intent

랜딩에서 거절되는 head는 무거운 체크가 시작되기 전에 이미 알 수 있는데, 지금은 그 사실이 명령이 끝난 뒤에야 답에 나와요. 2026-12-06 하루에만 SPEC 연결 없는 tier 2 head 둘(체크를 시작하기 전에 `attach_specs`가 빼고, 묶음이 끝날 때 알려졌어요), 살아 있는 예약 때문에 끝내지 못한 카드 셋, 커밋 트레일러 때문에 거절된 카드 둘이 랜딩에서 빠졌고, 한 번은 체크가 한 시간 돈 뒤에야 알았어요. 이 SPEC은 (1) 체크 전에 빠지는 head를 그 자리에서 한 줄로 알리고, (2) 체크도 쓰기도 없이 같은 판정을 돌려주는 미리보기(`--preflight`)를 만들고, (3) READY 단계에서 tier 2 바닥 경로를 바꾸는데 승인된 SPEC이 없는 카드를 체크 전에 거절해요. 랜딩 게이트는 약해지지 않고, 판정은 한 곳의 함수(`land_preflight`)에서 나와요.

## Docs

리더는 묶음을 시작하기 전에 `moai card land-batch <card>=<head> <card>=<head> --by leader --preflight`로 어느 head가 들어가고 어느 head가 어떤 이유로 빠지는지 몇 초 만에 봐요. 체크도 쓰기도 없어요. 예: `would_land: <card>`, `dropped: <card> no_spec: a verdict of the card states tier 2 ...`. 묶음을 실제로 돌릴 때도 체크 전에 빠지는 head는 그 순간 표준 오류에 `drop <card> <short head>: no_spec ...` 한 줄로 나와서, 한 시간 뒤 답을 기다리지 않아도 돼요. `moai card land C-n --head <head> --by leader --preflight`는 한 카드의 같은 판정만 돌려줘요. 레인은 `card submit` 때 tier 2 바닥 경로를 바꾸는데 승인된 SPEC이 없으면 체크를 돌리기 전에 거절돼요. 제출 단계의 SPEC 확인은 레인 워크트리의 SPEC 파일을 읽는 이른 안내이고 게이트가 아니에요. 랜딩이 같은 판정을 다시 해요.

## Non-goals

- 랜딩 게이트를 약하게 하지 않아요: 어떤 head도 지금보다 쉽게 랜딩되지 않고, 미리보기가 통과해도 실제 랜딩은 같은 판정을 그 시점의 상태로 다시 해요.
- 체크를 건너뛰는 조건과 체크 뒤 판정의 순서는 이 SPEC이 바꾸지 않아요. 조인한 뒤 첫 체크 전에 판정을 돌리는 일은 SPEC-20261206-batch-landing-reuse의 REQ-1이 맡고, 미리보기는 그 판정을 불러 쓰기만 해요.
- `card verdict`의 기록 규칙은 바꾸지 않아요(리뷰어는 SPEC을 고칠 수 없어서 그 자리에서 거절하면 리뷰만 막혀요).
- 예약 때문에 끝내지 못한 카드의 원인 수리(리뷰 상태 전환 안내 등)는 이 SPEC 밖이에요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card land-batch` drops a head before the first check starts, the batch shall write one line with the card, the short head and the reason to standard error at that moment. · failure: none — a line that cannot be written changes nothing: the drop and its reason stay in the answer.
- REQ-2: When `card land-batch` is given `--preflight`, the batch shall judge every head with the refusals of the landing and answer for each head either `would_land` or the reason it would drop.
- REQ-3 (REQ-2): IF a refusal of a head cannot be read, THEN the preview shall answer that head as `unjudged` with the reason and never as `would_land`.
- REQ-4: While `--preflight` runs, the command shall start no check, write no ledger row and move no ref.
- REQ-5: When `card land` is given `--preflight`, the command shall run the refusals of the landing up to its first write and answer `would_land` or the refusal. · failure: none — a refusal is the answer.
- REQ-6: The reason of a refusal shall be the same text in the preview, in the notice and in the landing's own refusal.
- REQ-7: When `card submit` finds that the range changes a tier 2 floor path and the card names no approved SPEC, the command shall refuse before the check starts and name the paths and `moai card spec`. · failure: none — a range whose changed paths cannot be read is refused as it always was, before this check.

## Acceptance

- AC-1 (REQ-1): a batch with a head whose card names no SPEC and has a tier 2 verdict writes the drop line to standard error before the check program runs, and still lists the head in `dropped` of the answer · verify: `cargo nextest run --offline --locked --test card -E 'test(card_land_preflight_cli::notice_)'`
- AC-2 (REQ-2, REQ-3, REQ-4, REQ-6): `land-batch --preflight` over a head that would land, a head with no PASS and a head with no SPEC at tier 2 answers `would_land` for the first and the landing's own reason text for the others, a head whose refusal cannot be read is `unjudged`, the check program never ran, and the ledger event count and the integration ref are the same before and after · verify: `cargo nextest run --offline --locked --test card -E 'test(card_land_preflight_cli::batch_preview_)'`
- AC-3 (REQ-5, REQ-6): `card land --preflight` answers `would_land` for a landable head and the same refusal text as a real `card land` for a head with no PASS, and writes nothing · verify: `cargo nextest run --offline --locked --test card -E 'test(card_land_preflight_cli::single_preview_)'`
- AC-4 (REQ-7): `card submit` refuses a range that changes a tier 2 floor path when the card names no approved SPEC, before the check program runs · verify: `cargo nextest run --offline --locked --test card -E 'test(card_submit_cli::floor_spec_)'`
- AC-5 (REQ-2, REQ-4): the landing gate is not weaker: the existing landing refusals and the batch tests pass as they are, apart from the help text that lists the new option · verify: `cargo nextest run --offline --locked --test card -E 'test(card_land_cli) | test(card_land_batch_cli) | test(card_land_boundary_cli)'`

## Scope

- write: `src/card/land/batch.rs`
- write: `src/card/land.rs`
- write: `src/card/submit.rs`
- write: `tests/card/card_land_preflight_cli.rs`
- write: `tests/card/card_submit_cli.rs`
- write: `tests/card/card_land_boundary_cli.rs`
- write: `tests/fixtures/land_boundary/**`
- line-lease: `src/ops/card.rs` (the `--preflight` option of `land` and `land-batch`), `src/help.rs`, `tests/fixtures/help/*.txt`, `docs/design-review/appendix/operations/card.md`
- write: `.moai/specs/SPEC-20261206-land-preflight/**`
- forbidden: `src/check_affected.rs`, `src/heavy_slot.rs`: the check pipeline and the slot queue belong to other cards.

## Plan

1. (했어요, 코드 읽기) 판정의 자리: `land_inner`의 `preflight`는 첫 쓰기 전까지의 거절을 모두 읽기만 해요(`src/card/land.rs:398` `land_preflight`). `land_batch`는 SPEC 연결과 tier 판정(`attach_specs`, `src/card/land/batch.rs:128`, 빠지는 head는 `dropped`에 넣어 답에만 남겨요)을 체크 전에 하고, `land_preflight`는 체크가 통과한 뒤에야 불러요(`batch.rs:815`).
2. 알림: `attach_specs`와 `join`이 head를 `dropped`에 넣는 자리마다, 그리고 SPEC-20261206-batch-landing-reuse의 REQ-1이 만드는 체크 전 판정이 head를 빼는 자리마다 한 줄을 표준 오류에 써요. 답의 모양은 그대로예요.
3. 미리보기: `BatchRequest`에 `preflight: bool`을 두어 `land_batch`가 `attach_specs`와 조인(커밋 객체만 만들고 ref는 옮기지 않아요) 뒤 `land_preflight`를 head마다 `scans_by_run=true`로 부르고 `would_land[]`, `dropped[]`, `unjudged[]`만 답해요. 체크 호출 앞에서 끝내요. `card land --preflight`는 `land_preflight(parent=tip)`를 한 카드에 불러요.
4. 이유 문장: 세 자리(미리보기, 알림, 랜딩)가 같은 함수가 돌려준 문장을 그대로 써요(새 문장을 만들지 않아요).
5. READY 거절: `card submit`이 범위의 바뀐 경로를 읽어 `floor_tier`(`src/card/land/check.rs:550`)로 tier 2인지 보고, 카드의 SPEC 연결과 승인 상태가 없으면 체크 전에 거절해요. 경로를 못 읽으면 지금처럼 그 앞에서 거절해요.
6. 테스트: 새 모듈 `tests/card/card_land_preflight_cli.rs`(접두 `notice_`, `batch_preview_`, `single_preview_`)와 `card_submit_cli`의 `floor_spec_`로 AC-1~4를 핀하고, 기존 경계 핀과 도움말 골든 파일은 새 옵션 한 줄만 고쳐요.
7. 구현 순서: SPEC-20261206-batch-landing-reuse의 슬라이스 2가 랜딩된 뒤 그 위에서 해요. 그 슬라이스가 `batch.rs`의 같은 자리(체크 전 판정)를 바꾸기 때문이에요.
8. `cargo fmt --all` 뒤 AC-1~5의 verify를 적은 그대로 돌리고, READY에서 `moai check affected --card <base>..<head>`를 감싸지 않고 한 번 돌려요.

## Risks

- `src/card/land/batch.rs`와 `src/card/land.rs`는 tier 2 바닥 경로예요. 그래서 이 SPEC은 사용자 승인과 풀 리뷰가 필요하고, 미리보기와 알림은 읽기만 하며 판정 함수는 새로 쓰지 않아요.
- 미리보기가 `would_land`라도 실제 랜딩 사이에 상태가 바뀔 수 있어요(새 판정, 예약, tip 이동). 그래서 답은 "그 시점에 들어갈 수 있다"이고 실제 랜딩은 같은 판정을 다시 해요. 미리보기는 체크 결과도 스캔 영수증도 볼 수 없어서 스캔은 통과한 것으로 가정하고(`scans_by_run=true`), 그 단계는 체크 뒤 판정이 실제 값으로 다시 해요.
- `batch.rs`는 SPEC-20261206-batch-landing-reuse(체크 전 판정·자리·로그·의심 head)와 `ops/card.rs`는 다른 열린 카드와 겹쳐요. 이 SPEC의 구현은 그 SPEC의 슬라이스 2 뒤에, `ops/card.rs`는 `card line-lease`로만 써요.
- 새 테스트 모듈과 새 옵션은 여러 게이트에 걸려요: 경계 핀과 도움말 골든 파일, 상태 폴더 낱말 표, `tests/areas.toml`(모듈 이름의 낱말 `land`가 이미 있어요), `card line-lease`로 쓰는 공유 파일. 구현 때 READY 전에 한 번에 확인해요.
- `card submit`의 새 거절은 SPEC이 늦게 승인된 카드를 READY에서 멈춰 세워요. 그 카드는 SPEC을 먼저 승인받아야 하고, 이것이 이 SPEC이 노리는 시점(랜딩이 아니라 READY)이에요.

## Interview

- Q1: 레인이 READY를 낼 때 tier 2 바닥 경로를 바꾸는데 승인된 SPEC이 없는 카드를 체크 전에 거절하나요? → A: 거절해요(사용자 선택 "제출을 거절 (추천)", 2026-12-06 19:49 KST). 이유와 고칠 명령(`moai card spec`)을 알려요(REQ-7).
- Q2: 리뷰어가 판정을 기록할 때(`card verdict`)도 같은 거절이나 경고를 하나요? → A: 바꾸지 않아요(사용자 선택 "바꾸지 않기 (추천)", 같은 시각). 리뷰어는 SPEC을 고칠 수 없어서 거기서는 거절하지 않아요(D-2).
- Q3: 개정 2에서 `card submit`이 바뀐 경로를 못 읽을 때 "지금처럼 가고 못 판정했다고 말한다"는 문장을 어떻게 하나요? → A: 문장을 지워 코드에 맞춰요(사용자 선택 "A. 문장을 지워 코드에 맞춤 (추천)", 2026-12-06 22:26 KST, 결정 노트 13243). 동작은 지금 그대로 못 읽으면 거절이고, 그 문장은 REQ-8과 AC-4의 해당 절과 함께 없어져요.
- Q4: 개정 2에서 문장을 코드에 맞출 때 Docs에 두 줄을 더하나요? → A: 둘 다 넣어요(사용자 선택 "둘 다 넣기 (추천)", 같은 시각, 같은 결정 노트). Docs 예시에 짧은 head를 넣고, 제출 단계의 SPEC 확인은 이른 안내이고 판정은 랜딩이 다시 한다는 한 줄을 더해요.

## Decisions

| 결정 | 내용 | 근거 | 되돌리기 |
| --- | --- | --- | --- |
| D-1 | 옵션 이름은 `--preflight`로 한다 | 판정 함수의 이름(`land_preflight`)과 같아서 코드와 도움말이 한 낱말로 맞아요 | 이름을 바꾸는 개정 |
| D-2 | `card verdict`는 바꾸지 않는다. tier 2 SPEC 없음은 `card submit`에서만 거절한다 | 리뷰어는 SPEC을 고칠 수 없어서 기록 때 거절하면 리뷰만 막혀요. READY는 작성자가 SPEC을 낼 수 있는 시점이에요 | verdict 거절을 더하는 개정 |
| D-3 | 미리보기는 스캔을 통과한 것으로 가정한다 | 스캔 영수증은 체크 뒤에야 알 수 있어요. SPEC-20261206-batch-landing-reuse의 체크 전 판정도 같은 가정이에요 | 스캔 단계도 미리 읽는 개정 |
