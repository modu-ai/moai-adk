---
id: SPEC-20261201-card-input-followups
title: "카드 명령의 --project 통일, 비밀 검사의 자리표시 값 허용과 거절 위치 안내"
status: approved
revision: 2
created: 2026-12-01
approval:
  by: user
  at: 2026-12-01
  basis: "원장 노트 12042(리더 기록): 사용자가 리더 세션의 질문 도구에서 답했어요. 'D-6: 비밀 값 자리표시(예: <redacted>) 뒤에 띄어 쓴 다른 낱말은 어떻게 할까요?' 질문(작업 번호만 빼고 적음)에 '지금처럼 낱말 단위 (추천)', 이어서 '위 D-6이 낱말 단위일 때 SPEC-20261201-card-input-followups 개정 2를 digest sha256:b8a4fd303e7611d580ad5ecc4baf1162b6eb4e11738c5e677d18842da0349a62 로 승인할까요?' 질문에 '이 digest로 승인 (추천)'. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:b8a4fd303e7611d580ad5ecc4baf1162b6eb4e11738c5e677d18842da0349a62"
---

# 카드 명령의 --project 통일, 비밀 검사의 자리표시 값 허용과 거절 위치 안내

## Intent

카드 명령을 쓰는 레인과 리더가 겪는 세 가지를 고쳐요(2026-12-01, NeXT `3cfda4f05a` 에서 코드로 확인). 첫째, `card list·withdraw·fold·next·inbox` 와 `card orchestrate plan` 여섯 개만 프로젝트를 위치 인자로 받아 `--project` 를 쓰면 사용법 오류예요(`moai card list --project .` 로 확인). 둘째, 비밀 모양 검사는 값이 `<value>` 같은 자리표시여도 거절하고, 거절 문구는 단어 개수만 말해서 어느 단어인지 찾아야 해요. 셋째, `card inbox` 는 제출 노트 가운데 `LANE-READY-INTEGRATION` 만 보여 주고 `READY`·`REPAIRED`·`MERGE-READY`·`CANDIDATE` 로 시작하는 노트는 보여 주지 않아요.

같은 내용의 이전 구현(`654c466725`, SPEC-20261121-card-project-flag)은 랜딩되지 않았어요. 그 구현은 꺾쇠로 감싼 값 전부와 `$` 로 시작하는 값 전부를 통과시키고, 통과시킬 때 나머지 검사도 건너뛰어서 실제 비밀이 지나갈 수 있어요. 이 SPEC 은 그 코드를 옮기지 않고 범위를 좁혀 새로 만들어요.

## Docs

- 여섯 명령이 다른 카드 명령처럼 `--project <폴더>` 를 받아요. 지금처럼 위치 인자로 써도 돼요. 둘을 함께 쓰면 거절해요.
- 카드 글에 비밀이 아닌 예시를 적을 때는 값을 자리표시로 써요. 예: `token=<value>`, `password=$DB_PASSWORD`, `secret=***`. 거절되면 문구가 몇 번째 줄 몇 번째 단어인지와 다시 쓰는 방법을 알려 줘요. 단어 자체는 다시 보여 주지 않아요.
- `moai card inbox` 가 `READY`·`REPAIRED` 노트를 제출 노트로, `MERGE-READY`·`CANDIDATE` 노트를 따로 보여 줘요.

## Non-goals

- 비밀 이름 목록, 자격 증명 모양 검사(`src/redact.rs`)와 구분 문자 규칙은 바꾸지 않아요. 지금 거절되는 실제 모양은 계속 거절해요.
- 위치 인자를 없애지 않아요.
- `card inbox` 가 누구의 노트를 리더 답으로 치는지(`--leader`, 기본 `leader`)는 바꾸지 않아요. 등록된 리더 이름도 답으로 쳐 달라는 요청은 별도 작업이에요.
- `card note` 의 영수증 관문과 상태줄의 마커 판정은 바꾸지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: Every card command that takes a positional project word shall also accept `--project <path>` with the same meaning as that word (the six are `card list`, `card withdraw`, `card fold`, `card next`, `card inbox` and `card orchestrate plan`).
- REQ-2: IF one call gives both the positional project word and `--project`, THEN the command shall refuse the call as a usage error without reading or writing the ledger.
- REQ-3: A stand-in value shall mean a whole value, quotes around it stripped, that is exactly one of: `<` and `>` around 1 to 40 characters of ASCII lower-case letters, `-` and `_`; `$NAME` or `${NAME}` where NAME is an ASCII upper-case letter or `_` followed by upper-case letters, digits or `_`; three or more `*`; `...`; or `…`.
- REQ-4: The card text screen shall not refuse a secret-named assignment for its name when every secret-named equals sign of the word is followed by a stand-in value that ends the word, written joined (`name=value`) or spaced (`name = value`).
- REQ-5: The card text screen shall judge every other rule on such a word as it does today, so that a credential shape anywhere in the word is refused.
- REQ-6: The card text screen shall refuse an empty value, a value with anything before or after a stand-in, and every value that is not a stand-in, as it does today.
- REQ-7: When a card command refuses a text for the shape of a secret, the refusal shall name the position of each refused word as a line number and a word number, at most five of them and then the count of the rest. · failure: none — the position is computed from the text already screened
- REQ-8: When a card command refuses a text for the shape of a secret, the refusal shall suggest writing a stand-in value such as `<value>` or `$NAME`, or naming the field differently. · failure: none — fixed words in the message
- REQ-9: The refusal shall repeat no character of the screened text.
- REQ-10: The screen shall do work that grows linearly with the length of the text.
- REQ-11: `card inbox` shall list a note whose first line starts with a hand-back marker of `marker_of_line` as the family `ready_for_integration`.
- REQ-12: `card inbox` shall list a note whose first word is `MERGE-READY` as the family `merge_ready` and one whose first word is `CANDIDATE` as the family `candidate`.

## Acceptance

- AC-1 (REQ-1, REQ-2): 임시 HOME 에서 여섯 명령이 `--project` 만으로 위치 인자와 같은 답을 내고, 둘을 함께 주면 사용법 오류이며 원장이 그대로예요. 바꾸기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test card -E 'test(the_six_commands_take_the_project_flag_like_the_others)'`
- AC-2 (REQ-3, REQ-4, REQ-5, REQ-6): REQ-3 의 자리표시 형태는 붙여 쓰든 띄어 쓰든 `note`·`add`·`criterion-add` 에서 통과하고, 빈 값, 꺾쇠 안의 대문자·숫자 값, `$` 뒤 소문자 값, 자리표시 앞뒤에 글자가 붙은 값, 두 번째 값이 실제 값인 단어, 자리표시와 자격 증명 모양이 한 단어에 있는 경우는 거절돼요. 바꾸기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test card -E 'test(only_a_whole_stand_in_value_passes_the_screen)'`
- AC-3 (REQ-7, REQ-8, REQ-9): 여러 줄 글의 거절 문구가 줄·단어 번호와 다시 쓰기 제안을 담고, 여섯 번째부터는 개수만 말하며, 거절된 단어의 글자를 담지 않아요. 바꾸기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test card -E 'test(a_refusal_names_the_line_and_word_and_how_to_reword)'`
- AC-4 (REQ-6, REQ-10): 기존 비밀 검사 테스트가 거절 기대값을 바꾸지 않고 통과해요. · verify: `cargo nextest run --offline --locked --lib --test card -E 'test(secret_screen) | test(name_forms) | test(reclaim_reason_shares_the_one_screen)'`
- AC-5 (REQ-11, REQ-12): `card inbox` 가 다섯 가지 첫 줄을 각 family 로 보여 주고, 문장 중간의 같은 단어와 소문자는 보여 주지 않아요. 바꾸기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --lib --test card -E 'test(family_is_read_from_the_start_of_the_first_line_only) | test(inbox_family_follows_marker_of_line) | test(the_inbox_lists_every_hand_back_and_train_line)'`

## Scope

- write: `src/card/input.rs`
- write: `src/card/inbox.rs`
- write: `src/card/work.rs`
- write: `src/card/dispatch.rs`
- write: `src/card/offer.rs`
- write: `src/card/finish.rs`
- write: `src/card/verdict.rs`
- write: `src/ops/card.rs` (shared file, line lease)
- write: `tests/card/card_inbox_cli.rs`
- write: `tests/card/card_secret_followups.rs`
- write: `docs/design-review/appendix/operations/card.md` (shared file, line lease)
- write: `.moai/specs/SPEC-20261201-card-input-followups/spec.md`
- read-only: `src/card/ready_receipt.rs`
- forbidden: `src/redact.rs`

## Plan

1. `--project`: 테스트를 먼저 써서 실패를 확인하고, `src/ops/card.rs` 의 여섯 곳에 `--project` 를 더해요(위치 인자와 함께 쓰면 거절).
2. inbox: 테스트를 먼저 쓰고 `family_of` 에 두 family 와 제출 마커 전체를 더해요.
3. 비밀 검사: 테스트를 먼저 쓰고, `input.rs` 에 자리표시 판정과 거절 위치를 더해요. `secret_words` 는 위치 목록의 개수가 되고, 호출부는 위치를 거절 문구에 넘겨요.
4. 카드 문서의 해당 행을 고쳐요.

## Risks

- 자리표시 범위가 넓으면 실제 비밀이 원장에 남아요. REQ-3 은 값 전체가 한 형태일 때만 통과시키고 REQ-5 가 나머지 검사를 유지해요. 남는 틈: 실제 비밀번호가 소문자만으로 `<…>` 안에 있거나 `$` 뒤 대문자 이름 모양이면 통과해요.
- 검사는 낱말 단위라서, 값이 온전한 자리표시면 그 뒤에 띄어 쓴 글은 이름 때문에 거절되지 않고 저장돼요(D-6). 붙여 쓴 대입이나 띄어 쓴 대입 뒤의 낱말, 다음 줄의 글, 따옴표로 닫은 자리표시 뒤의 글이 그래요. 대입보다 앞 낱말에서 연 따옴표와 굽은 따옴표(ASCII 따옴표 세 가지만 봐요)도 보지 않아요. 바꾸기 전에는 모두 이름 때문에 거절했어요.
- 거절 문구가 바뀌어 기존 테스트의 문구 고정이 깨질 수 있어요. `shape of a secret` 부분은 유지해요.
- `inbox_family_follows_marker_of_line` 의 기대값이 바뀌어요: `READY`·`REPAIRED` 를 제출 노트로 세게 돼요. 지난 노트가 `done` 이 아닌 카드에 남아 있으면 수신함에 새로 보일 수 있어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 자리표시는 REQ-3 의 형태만이고 `x`·`xx`·`xxx` 는 넣지 않아요 (대안: 카드 본문의 예처럼 `x` 도 통과) | 기존 테스트 `name_forms_blanks_quotes_and_camel_are_refused_on_every_surface` 가 `"password" = x` 의 거절을 고정해요. 한 글자는 검사를 시험하려고 치는 값이기도 해요. 사용자 확인이 필요해요 | 목록에 더하고 그 테스트 기대값을 바꿈 |
| D-2 | 꺾쇠 안은 소문자·`-`·`_`, `$` 뒤는 대문자 이름만이에요 (대안: 모든 꺾쇠·`$` 값) | 넓은 형태는 `$` 로 시작하는 해시나 꺾쇠로 감싼 실제 값을 통과시켜요 | 문자 범위를 넓힘 |
| D-3 | 위치 인자와 `--project` 를 함께 주면 거절해요 (대안: `--project` 가 이김) | 둘이 다르면 어느 프로젝트의 원장을 읽는지 조용히 정해져요 | 우선순위를 정함 |
| D-4 | inbox 는 기준 글 그대로 `MERGE-READY`·`CANDIDATE` 도 보여 줘요 (대안: 옛 머지 열차 마커라서 빼기) | 카드 기준이 이름을 적고 있고 `flows/next-flow` 가 `MERGE-READY` 를 아직 제출 노트로 적어요. 읽기 전용 목록이라 잃는 것이 없어요 | 두 family 를 지움 |
| D-5 | 비밀 검사 완화가 있어 승인한 SPEC 과 전체 리뷰(tier 2 수준)로 다뤄요. 바뀌는 경로의 audit floor 는 1 이에요 | 게이트를 느슨하게 하는 변경은 사용자 승인이 필요해요 | 해당 없음 |
| D-6 | 자리표시 뒤에 띄어 쓴 글은 이름 때문에 거절하지 않아요(낱말 단위, Risks 의 틈) (대안: 자리표시 뒤 같은 줄에 글이 더 있으면 거절 — 자리표시를 넣은 설명 문장도 거절돼요) | 개정 1 승인 때 Risks 에 이 틈이 없었어요. 사용자 확인이 필요해요 | 거절 규칙을 더하고 REQ-4·REQ-6 을 바꿈 |

## Result

- AC-1: met — `the_six_commands_take_the_project_flag_like_the_others` 1/1 통과. RED 커밋 `ac4aa89bb3` 에서 실패를 확인했어요.
- AC-2: met — `only_a_whole_stand_in_value_passes_the_screen` 1/1 통과. 자리표시 표본은 통과하고, 실제 자격 증명 모양 표본(AWS·GitHub·OpenAI·Slack·Google·JWT, 맨몸·비밀 이름 대입·꺾쇠나 `$` 로 감싼 꼴·자리표시 옆)은 거절되며 원장이 그대로예요. RED 확인함.
- AC-3: met — `a_refusal_names_the_line_and_word_and_how_to_reword` 1/1 통과. RED 확인함.
- AC-4: met — 21/21 통과. 거절 기대값은 바꾸지 않았고, 단위 테스트 두 개(`secret_screen_messages_name_the_field`, `secret_screen_guards_title_body_and_criteria`)는 개수 필드가 위치 목록이 된 표현만 고쳤어요. 긴 글 작업량 최악값은 바이트당 18에서 19단위가 됐고 한도 20은 바꾸지 않았어요.
- AC-5: met — 3/3 통과. `inbox_family_follows_marker_of_line` 의 기대값은 REQ-11 대로 바꿨어요(`READY`·`REPAIRED` 도 제출 노트).

구현하며 확인한 점:

- 공용 검사(`redact_outgoing`)는 일부 `name=` 쌍을 이름만으로 거절해요. 자리표시 앞의 마지막 `=` 하나만 공백으로 바꿔 넘기고, 이름과 값은 계속 검사해요. `src/redact.rs` 는 바꾸지 않았어요.
- 공용 검사는 `$` 뒤를 보지 않아서 `$` 뒤의 이름을 따로 검사해요(대문자·숫자만인 접근 키 id 모양을 막아요).
- 따옴표가 짝지어 닫히지 않으면 자리표시로 보지 않아요. 연 따옴표 뒤에 자리표시와 다른 글이 이어지는 꼴이 저장되는 것을 테스트로 재현한 뒤 고쳤어요. REQ-6 쪽으로 좁힌 것이에요.
- 단어의 모든 대입을 면제하는 뮤턴트가 처음에는 살아남아서 표본 두 개를 더했어요(`54582ce977`).

리뷰 뒤 수리(`e0ae08afe1`):

- head `0951b77177` 의 전체 리뷰는 FAIL 이었어요. 따옴표를 종류별 짝수 개인지만 세서, 이름 쪽 따옴표가 값을 연 따옴표를 닫은 것으로 계산되어 자리표시 뒤의 글이 저장됐어요(REQ-6, AC-2 와 어긋남).
- 값을 연 따옴표는 값 끝에서 거꾸로 닫히고, 이름을 연 따옴표는 이름 바로 뒤나 대입 전체의 끝에서 닫히며, 그 밖의 자리에는 따옴표가 없을 때만 통과해요. 전에 거절하던 것 가운데 새로 통과하는 것은 없어요.
- 거절 표본 11개와 통과 표본 6개를 `only_a_whole_stand_in_value_passes_the_screen` 에 더했어요. RED 커밋 `b8d180d152` 에서 실패를 확인했고, 수리 뒤 통과해요.

남는 위험은 Risks 두 줄(D-2 의 자리표시 모양 틈, D-6 의 낱말 단위 틈)이에요.

## Interview

- Q1: 이 작업을 왜 열었나요? → A: 카드 본문에 따르면 사용자가 2026-11-21 에 카드 흐름의 문제를 모두 고치라고 지시했고, 이 작업은 inbox, `--project`, 비밀 검사 안내를 맡아요.
- Q2: 개정 1 은 무엇이 승인됐나요? → A: 원장 노트 11965(리더 기록)에 따르면 사용자가 리더 세션의 질문 도구에서 자리표시는 좁게(D-2), inbox 는 `MERGE-READY`·`CANDIDATE` 도 보이게(D-4) 고르고, digest `sha256:e21f8b4df2f683318d52e11b4c06bcef95a1b7201c4e113e471550d945029893` 를 승인했어요. 레인은 그 선택을 직접 보지 않았어요.
- Q3: D-6(자리표시 뒤에 띄어 쓴 글)은? → A: 원장 노트 12042(리더 기록)에 따르면 사용자가 낱말 단위로 두기로 고르고 개정 2 를 승인했어요. 레인은 그 선택을 직접 보지 않았어요.
