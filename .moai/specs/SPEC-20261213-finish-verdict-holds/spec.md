---
id: SPEC-20261213-finish-verdict-holds
title: "card finish와 card done이 리뷰어의 보류 기준을 지키게 하기"
status: approved
revision: 1
created: 2026-12-13
approval:
  by: user
  at: 2026-12-13
  basis: "카드 결정 노트 14983과 결정 기록 308행(리더 기록): 2026-12-13 19:09 KST에 사용자가 리더 채팅 질문에서 '승인 (Recommended)' 를 골랐어요. 레인은 옮기기 전에 head 09ee741a20에서 moai spec show 로 같은 approval_digest 를 확인했어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:4dd57e7ee152ddc300831336928628c5433daa0639f3e7058ba018719b138477"
---

# card finish와 card done이 리뷰어의 보류 기준을 지키게 하기

## Intent

리뷰어가 PASS에 `--open <번호>`로 보류한 기준이 있어도 `moai card finish`는 `--met` 근거만으로 카드를 닫아요. `finish`가 보류 목록을 빈 채로 넘기기 때문이에요(`src/ledger/workflow.rs`, `b794f838ba` 기준). 2026-12-13 하루에 23장이 이렇게 닫혔어요(결정 기록 306행). `card done`도 보류를 보지 않아서, `card criterion --met` 뒤에 `card done`을 부르면 같은 결과가 나요. 이 SPEC은 보류가 풀리기 전에는 카드를 닫지 못하게 해요.

## Docs

카드를 닫는 명령은 리뷰어의 보류가 남아 있으면 `finish_held`로 거절해요.

- 보류: 한 리뷰어의 한 head에 대한 가장 새 PASS가 `open`에 적은 기준이에요. 철회한 기준은 빼요.
- 푸는 방법: 같은 리뷰어가 그 head, 또는 그 head를 품은 head에 PASS를 다시 기록하고 그 번호를 `--open`에서 빼요. `--open` 없는 PASS는 그 head와 조상 head의 보류를 모두 풀어요.
- 풀지 않는 것: 다른 리뷰어의 verdict, FAIL, 다른 갈래 head의 PASS, 체크 결과.
- 거절하면 아무것도 쓰지 않고, 메시지에 기준 번호, 리뷰어, verdict 번호, head를 적어요.
- 보류가 없는 카드의 `finish`와, 랜딩만 기록하는 `finish`는 그대로예요.

예: `card conflict in state: finish_held: criterion 2 held by reviewer <세션> (verdict 47035, head <40hex>)`.

## Non-goals

- `card land`, `land-batch`, `land-queue`가 더 늦은 head로 랜딩하면서 옛 head의 보류를 넘기는 좁은 구멍(후속 카드).
- 이미 `done`인 카드를 다시 여는 것.
- 리뷰어 세션이 끝났을 때의 우회 경로.
- 리뷰어 식별을 인증하는 것.

## Interview

- Q1: `SPEC-20261213-finish-verdict-holds` revision 1을 승인할까요? 리더 채팅의 질문이에요. Decisions 표의 D-1부터 D-7까지는 승인 대상에 든 추천안 그대로예요. -> A: '승인 (Recommended)' (2026-12-13 19:09 KST, 결정 기록 308행, 노트 14983)

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card finish` would close a card that has a standing verdict hold, the command shall refuse with `finish_held`.
- REQ-2 (REQ-1): IF `card finish` refuses for a verdict hold, THEN the command shall leave every ledger table unchanged.
- REQ-3: When a command refuses for a verdict hold, the refusal shall name each held criterion number with its reviewer, verdict event and head. · failure: none — this line only sets the content of the refusal
- REQ-4: While a reviewer's newest PASS of a head lists a criterion that is not withdrawn under `open`, the ledger shall treat that criterion as held unless REQ-5 applies.
- REQ-5: When the same reviewer records a later PASS of that head, or of a head that contains it, that omits the number, the ledger shall treat the hold as lifted.
- REQ-6 (REQ-5): IF the only later records are another reviewer's verdict, a FAIL, a PASS of a head that does not contain the held head, or a check receipt, THEN the ledger shall keep the hold.
- REQ-7 (REQ-5): IF git cannot show that the later head contains the held head, THEN the command shall treat the hold as standing.
- REQ-8: When a command would close a card, the ledger shall evaluate the holds inside the write transaction that closes it. · failure: none — this line only sets where the holds are read
- REQ-9: While a card has no standing hold, `card finish` shall write and answer as before.
- REQ-10: While a `card finish` call only records a landing, the command shall write and answer as before.
- REQ-11: When `card done` would close a card that has a standing hold, the command shall refuse with `finish_held` before any write. · failure: none — this line is the refusal
- REQ-12: IF a standing hold names a met criterion, THEN `card split` shall refuse before its first write.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4): 보류 기준을 `--met`으로 닫으려 하거나 이미 `met`인 보류 기준이 있는 카드의 `finish`가 거절되고 장부가 그대로예요 · verify: `cargo test --locked --offline --test card card_land_open_criteria::finish_refuses_a_held_criterion_and_writes_nothing`
- AC-2 (REQ-5): 같은 head의 새 PASS 뒤, 그리고 후손 head의 새 PASS 뒤에 `finish`가 닫아요 · verify: `cargo test --locked --offline --test card card_land_open_criteria::finish_closes_after_the_holding_reviewers_newer_pass`
- AC-3 (REQ-4, REQ-6, REQ-7): 다른 리뷰어, FAIL, 다른 갈래 head, git에 없는 head는 풀지 못하고, 일부만 뺀 PASS는 남긴 번호를 계속 보류해요 · verify: `cargo test --locked --offline --test card card_land_open_criteria::finish_keeps_a_hold_its_reviewer_did_not_lift`
- AC-4 (REQ-9, REQ-10): 보류 없는 카드의 마감과, 보류가 있는 카드의 랜딩 기록만 하는 호출이 동작해요 · verify: `cargo test --locked --offline --test card card_land_open_criteria::finish_without_a_hold_and_a_record_only_finish_are_unchanged`
- AC-5 (REQ-9): 기존 `finish` 테스트가 고치지 않은 채 통과해요 · verify: `cargo test --locked --offline --test card card_finish_cli::`
- AC-6 (REQ-11): `card done`이 거절하고 아무것도 쓰지 않아요 · verify: `cargo test --locked --offline --test card card_land_open_criteria::done_refuses_a_held_criterion`
- AC-7 (REQ-12): `card split`이 거절하고 새 카드가 생기지 않아요 · verify: `cargo test --locked --offline --test card card_land_open_criteria::split_refuses_a_held_met_criterion_before_it_writes`
- AC-8 (REQ-9): 기존 랜딩·배치의 보류 동작 테스트가 통과해요 · verify: `cargo test --locked --offline --test card card_land_open_criteria::`

## Scope

- write: `src/ledger/workflow.rs`
- write: `src/card/finish.rs`
- write: `src/card/work.rs`
- write: `src/card/split.rs`
- write: `tests/card/card_land_open_criteria.rs`
- write: `skills/moai/references/audit.md`
- write: `skills/moai/references/source-manifest.json`
- write: `.moai/specs/SPEC-20261213-finish-verdict-holds/spec.md`
- read-only: `src/card/land.rs`, `src/card/land/check.rs`, `src/card/landed.rs`, `src/card/verdict.rs`
- forbidden: `tests/areas.toml`, `src/lib.rs`

`source-manifest.json`은 공유 파일이라 `card line-lease`로 한 줄만 바꿔요. 테스트는 임시 저장소와 임시 HOME만 써요.

## Plan

1. `tests/card/card_land_open_criteria.rs`에 `finish` 도우미와 새 테스트를 먼저 쓰고, 지금 코드에서 실패하는 것을 봐요.
2. `src/ledger/workflow.rs`: 카드의 모든 verdict head에서 남은 보류를 구하는 함수와 `finish_held` 거절을 더하고, 카드를 닫는 쓰기 트랜잭션 안에서 검사해요. `finish`, `done`, `finish_naming`의 시그니처는 그대로 두고, 조상 관계를 받지 않는 호출은 같은 head의 PASS만 인정해요. `card land`의 코드는 바뀌지 않아요.
3. `src/card/finish.rs`, `src/card/work.rs`: 보류 head와 더 늦은 head의 조상 관계를 git으로 구해 넘겨요. git이 실패하면 쌍을 넣지 않아요.
4. `src/card/split.rs`: `met` 기준에 남은 보류가 있으면 첫 쓰기 전에 거절해요.
5. `skills/moai/references/audit.md`의 보류 설명 문장과 매니페스트 해시를 고쳐요.
6. 새 가드 테스트마다 뮤턴트를 확인하고 카드 체크를 돌려요.

## Risks

- 지금 리뷰 중인 카드 8장에 남은 보류가 있어요(2026-12-13 장부 읽기). 설치 뒤에는 그 리뷰어의 새 PASS가 있어야 닫혀요. 한 장은 리뷰어 네 명의 PASS가 필요해요. 그 세션들이 살아 있는지는 확인하지 않았어요.
- 리뷰어 세션이 끝났거나 새 세션 id로 다시 시작했으면 그 보류를 풀 사람이 없어요. 남는 길은 기준 철회(기록이 남아요)나 사용자 결정이에요.
- 같은 verdict를 똑같이 다시 기록하면 쓰이지 않아서, 리뷰어는 더 새 head에 기록해야 할 수 있어요.
- `card done`과, `met` 보류 기준이 있는 `card split`도 새로 거절돼요. 오래된 안내가 제안하는 `card finish --met` 명령도 거절될 수 있어요.
- 설치된 `moai`는 랜딩 뒤 녹색 팁에서 다시 설치해야 바뀌어요.

## Decisions

승인 대상에 아래 추천안이 들어 있어요. 다른 선택이면 승인 전에 고쳐요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 같은 head 또는 그 head를 품은 head의 PASS가 보류를 풀어요 | 레인 추천. 같은 head만 인정하면 옛 head의 보류가 영영 남고, 아무 head나 인정하면 무관한 PASS가 풀어요 | 조상 조건 변경 |
| D-2 | 리뷰어 세션이 끝난 보류에 우회 경로를 두지 않아요 | 레인 추천. 리더의 해제, 다른 리뷰어의 해제, 세션 종료 시 만료는 모두 게이트를 약하게 해요 | 사용자 결정으로 해제 명령 추가 |
| D-3 | `card done`도 같은 검사를 해요 | 레인 추천. 빼면 `criterion --met` 뒤 `done`으로 우회해요 | 검사 제거 |
| D-4 | `card land`가 옛 head의 보류를 넘기는 것은 후속 카드로 해요 | 레인 추천. 배치와 큐의 동작이 바뀌어서 범위를 나눠요 | 이 SPEC에 범위 추가 |
| D-5 | 보류 기준이 아직 `open`이면 `card split`은 허용해요 | 레인 추천. 충족으로 표시하지 않아요. 보류는 새 카드로 따라가지 않아요 | 거절 조건 확대 |
| D-6 | 카드 보유자의 기준 철회가 보류를 푸는 것은 그대로 둬요 | 앞선 SPEC의 요구예요. 기록이 남는 우회 경로예요 | 철회 조건 추가 |
| D-7 | 거절 코드는 카드 문구대로 `finish_held`를 같이 써요 | 이 코드는 이미 "다른 세션의 살아 있는 임대"에도 써요. 메시지로 구분해요 | 새 코드 `finish_verdict_held` |

## Result

구현 커밋은 `6ba90eff6d`(브랜치 `spec/finish-held-20261213`, 베이스 `b794f838ba644a68a7fc1ad2038cf9be40c245ac`)예요. `src/ledger/workflow.rs`, `src/card/finish.rs`, `src/card/work.rs`, `src/card/split.rs`, `tests/card/card_land_open_criteria.rs`, `skills/moai/references/audit.md`와 매니페스트 해시 한 줄을 바꿨어요.

- 코드를 쓰기 전에 새 테스트 5개가 실패하는 것을 확인했어요(명령이 거절하지 않고 카드를 닫거나 나눴어요).
- 구현 트리에서 Acceptance의 verify 명령 8개를 적힌 그대로 돌렸고 모두 exit 0이에요.
- 커밋한 head의 verify 명령, 카드 체크, guard mutant 결과는 카드의 READY 노트에 기록해요.

계획과 다르거나 더해진 점이에요.

- `moai spec close <id> --card`는 `card done`을 거치므로 보류가 있으면 같이 거절돼요.
- report, note, merged PR 근거의 마감도 REQ-1대로 거절돼요.
- 이미 `met`인 보류 기준을 `--met`으로 다시 주면 `finish_held`가 아니라 "not an open criterion"으로 거절돼요. 아무것도 쓰지 않는 것은 같아요.
- `card finish`는 verdict 검사(PASS 없음, FAIL)를 보류 검사보다 먼저 해서, 둘 다 걸리면 앞의 메시지가 나와요.
- `references/audit.md`는 크기 상한 때문에 "또는 그 head를 품은 head" 한 구절만 더했어요. `card split`과 `finish_held`는 적지 않았어요.
