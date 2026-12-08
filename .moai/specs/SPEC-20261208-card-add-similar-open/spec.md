---
id: SPEC-20261208-card-add-similar-open
title: "card add가 비슷한 열린 카드를 찾아 거절하고, 다른 카드라는 이유를 남기면 만들어요"
status: approved
revision: 1
created: 2026-12-08
branch: card/card-add-similar-open-20261208
approval: {by: user, at: 2026-12-08, basis: "리더의 USER-DECISION 노트 note:860:13576과 결정 로그 92·93(2026-12-08 09:5x KST): 사용자가 '동작 그대로면 승인'을 골랐어요. 승인 digest는 리더가 head b9508b30ab의 spec.md로 `moai spec show`를 돌려 읽은 값이고, 작성 레인이 같은 head에서 같은 값을 다시 읽어 확인하고 옮겨 적었어요.", digest: "sha256:86cadf35f76866fd93c973133fd63d62c33afa432b2cb95f64d77f9d83a28ac2"}
---

# card add가 비슷한 열린 카드를 찾아 거절하고, 다른 카드라는 이유를 남기면 만들어요

## Intent

카드를 만들기 전에 같은 결과를 덮는 열린 카드가 있는지 보라는 규칙 문장은 여러 번 놓쳤어요(사용자 지시 2026-12-07 23:5x KST). 규칙이 문장뿐이라 `moai card add`는 아무것도 비교하지 않았고, 비교는 `card take`가 쓰기 범위 겹침만 봤어요. 이 SPEC은 이미 구현해 리뷰를 마친 동작(branch `card/card-add-similar-open-20261208`, head acc7e55b0a, 리뷰 PASS)을 그대로 적어요. 구현은 바꾸지 않고, 문서가 동작과 같은지만 맞춰요.

동작은 이래요. `card add`가 새 카드를 열린 카드와 견줘서 비슷한 카드가 있으면 아무것도 쓰지 않고 후보와 함께 거절해요. 그래도 다른 카드가 맞으면 후보마다 `--differs-from`을 붙이고 `--differs-because`로 이유를 남기면 만들어지고, 이유는 `card.add` 이벤트에 남아요. 읽는 사람은 카드를 만드는 리더와 레인, 그리고 이 규칙을 가르치는 스킬 문서예요.

## Docs

- `moai card add`는 새 카드의 제목과 본문, 쓰기 범위(`--scope`)를 열린 카드(done이 아니고, 철회되거나 접히지 않은 카드)와 견줘요. 비슷한 카드가 있으면 카드와 `card.add` 이벤트를 쓰지 않고 거절해요. 거절문은 후보를 최대 다섯 개까지 이름, 상태, 제목, 비슷하다고 본 신호(`title`, `words`, `scope`, `mentions`)와 함께 보여 주고, 두 길을 알려 줘요: 후보 카드를 읽고 그 카드를 고치거나(노트, 기준 추가, 범위 넓히기), 다른 카드가 맞으면 다시 `--differs-from <카드>`(후보마다 하나씩)와 `--differs-because "<왜 다른 카드인가>"`를 붙여요.
- 예: `moai card add --title "…" --differs-from <첫째 후보> --differs-from <둘째 후보> --differs-because "다른 명령의 같은 증상이에요"`. 이유는 한 줄, 300자까지이고 `card.add` 이벤트의 `differs_from`과 `differs_because`에 그대로 남아요. 후보 하나라도 빼면 다시 거절해요.
- 제목이 세 낱말(서로 다른 낱말) 미만인 카드는 어느 쪽이든 비교하지 않아요. 검사는 낱말이 겹치는 글자 비교라서 두 카드가 하나라는 판단이 아니라 읽어 볼 카드를 알려 주는 일이에요.
- `card split`처럼 다른 명령이 만드는 카드는 이 검사를 거치지 않아요(`card add`만).
- 스킬의 AGENT 워크플로(`skills/moai/workflows/agent.md`)가 같은 순서를 레인에게 알려 줘요: 먼저 덮는 열린 카드를 찾아 고치고, 거절되면 후보를 읽고, 다른 카드가 맞을 때만 두 옵션을 써요.
- 읽은 자료: 카드 본문, `src/card/similar.rs`, `src/card/command.rs`(`insert_card`), `src/ops/card.rs`(`Add`), `tests/card/card_add_similar_cli.rs`, 리뷰 노트 13567.

## Non-goals

- `card split`, 작업 폴더 정리가 만드는 카드 등 `card add` 밖의 카드 생성 길에는 검사를 넣지 않아요.
- 닫힌(done), 철회된, 접힌 카드와의 비교는 하지 않아요.
- `--differs-from`이 실제 후보인지 판단하지 않아요. 그 카드가 있는지만 보고, 이유는 사람이 쓴 글 그대로 남겨요.
- 낱말 비교 말고 의미 비교(임베딩 등)는 쓰지 않아요.
- `leader.md`와 `next-flow.md`의 안내 문장은 이 SPEC 밖이에요(크기 상한 때문에 들어가지 못했어요, Interview Q3).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card add` gets a new card that looks like an open card, the command shall write no card and no event and refuse with the list of candidates. · failure: none — the refusal writes nothing, so it is the safe outcome.
- REQ-2: When `card add` gets `--differs-from` for every candidate and a `--differs-because` reason, the command shall create the card and keep both on its `card.add` event.
- REQ-3 (REQ-2): IF a candidate is left out of `--differs-from`, THEN the command shall refuse again, name the candidates still left and write nothing.
- REQ-4 (REQ-2): IF the options are not a pair, a named value is not a card name, the reason is not one line of at most 300 characters or fails the coinage screen, or a named card does not exist, THEN the command shall refuse before it writes anything.
- REQ-5: The screen shall compare a new card only with open cards, which are the cards that are not done and not withdrawn or folded.
- REQ-6: The screen shall name an open card when the title words overlap by 0.6, or the title and body words overlap by 0.4, or a shared scope path or a named card number comes with a word overlap of at least 0.2.
- REQ-7: The screen shall skip a card, on either side, whose title has fewer than three distinct words.
- REQ-8: The refusal shall list at most five candidates, each with name, state, title and the signals that named it, and give both ways on.
- REQ-9: The screen shall run inside the write transaction of `card add`, so a card added at the same moment is seen. · failure: none — a seen card only adds a candidate.
- REQ-10: When a card is created by another command than `card add`, the command shall not run the screen. · failure: none — the other command keeps its earlier behavior.
- REQ-11: The AGENT workflow of the skill shall tell a lane to look for and update a covering open card first, to read the candidates of a refusal, and to use `--differs-from` and `--differs-because` only for a different card.

## Acceptance

- AC-1 (REQ-1, REQ-5, REQ-6, REQ-8, REQ-9): 비슷한 열린 카드가 있으면 `card add`가 exit 0이 아니게 거절하고 후보와 신호와 두 길을 보여 주며 카드와 `card.add` 개수가 그대로예요 · verify: `cargo test --locked --test card card_add_similar_cli::ac1`
- AC-2 (REQ-2, REQ-3, REQ-4): 후보마다 `--differs-from`과 이유를 주면 카드가 만들어지고 `card.add` 페이로드에 `differs_from`과 `differs_because`가 남아요. 후보를 빼면 다시 거절하고, 옵션 쌍과 값과 없는 카드는 쓰기 전에 거절돼요 · verify: `cargo test --locked --test card card_add_similar_cli::ac2`
- AC-3 (REQ-5, REQ-7): done과 철회된 카드는 후보가 아니고, 다른 결과를 적은 카드 여덟 개는 거절되지 않아요. 제목이 세 낱말 미만이면 비교하지 않아요 · verify: `cargo test --locked --test card card_add_similar_cli::ac3` 그리고 `cargo test --locked --lib card::similar`
- AC-4 (REQ-6, REQ-8): 낱말 겹침, 범위 겹침, 카드 번호, 한글 제목의 신호와 거절문의 목록이 단위 테스트로 고정돼 있어요 · verify: `cargo test --locked --lib card::similar`
- AC-5 (REQ-10): `card split`은 검사를 거치지 않아요(코드에서 `add`가 검사 없는 경로로 카드를 만들어요). `card_split_cli`가 나눔 카드 생성이 그대로 통과하는 것을 보여 주지만, 비슷한 제목의 나눔 카드가 거절되지 않는다는 전용 테스트는 아직 없어요(unverified) · verify: `cargo test --locked --test card card_split_cli`
- AC-6 (REQ-11): AGENT 워크플로 문서가 읽을 순서와 두 옵션을 적고, 문서 크기와 참조 테스트가 통과해요 · verify: `cargo test --locked --test mode_cards_53 --test workflow_size_budget --test product_cli`

## Scope

- write: `.moai/specs/SPEC-20261208-card-add-similar-open/spec.md`
- write(구현, 이미 branch `card/card-add-similar-open-20261208`에 있어요): `src/card/similar.rs`, `src/card/mod.rs`, `src/card/command.rs`, `src/ops/card.rs`, `tests/card/card_add_similar_cli.rs`, `tests/card/main.rs`, `skills/moai/workflows/agent.md`, `skills/moai/references/source-manifest.json`
- write(기존 테스트 세 곳의 카드 제목과 `--differs-from` 조정): `tests/card/card_cli.rs`, `tests/card/card_secret_followups.rs`, `tests/e2e_temp_home_cli.rs`
- read-only: `src/ledger/close.rs`(`OPEN_CARD_WHERE`), `src/card/input.rs`
- forbidden: `.moai/project.yaml`, `CLAUDE.md`, `skills/moai/workflows/leader.md`, `skills/moai/references/flows/next-flow.md`

## Plan

1. 이 SPEC은 이미 구현된 동작을 적는 문서예요. 구현 단계는 없고 승인 뒤 랜딩만 남아요.
2. 승인 digest는 리더가 SPEC의 head에서 `moai spec show`로 읽고, 승인 줄은 작성 레인이 옮겨 적어요.
3. 랜딩은 SPEC 커밋이 먼저 팁에 들어간 뒤 구현 head를 `card land-batch`로 넣어요.

## Risks

- 임계값(제목 0.6, 본문 0.4, 보조 0.2)은 픽스처 몇 개로 정했어요. 실제 장부의 오탐 비율은 재지 못했어요(unverified). 쓰면서 오탐이 나오면 임계값이나 신호를 바꿔요.
- 막는 검사인데 관찰 단계 없이 처음부터 거절해요. 사용자 지시(2026-12-07)가 거절을 요구했고, 열린 길(`--differs-from`)이 있어요(Interview Q2).
- 아직 열려 있는 원본 카드를 가리키는 `--follow-up-of`나 `--split-of`는 원본 카드 번호를 본문에 적고 낱말도 겹쳐서 `mentions` 신호로 거절될 수 있어요. 길은 `--differs-from`이 열려 있어요(리뷰의 막지 않는 줄, Interview Q1).
- 기존 테스트 세 곳의 카드 제목을 바꿨어요. 낱말이 비슷한 제목으로 카드를 만드는 다른 테스트는 카드 체크의 33개 대상 밖이라 랜딩 배치의 넓은 체크가 잡을 거예요(돌려 보지 않았어요).
- 테스트와 체크는 Mac에서만 돌렸어요. Linux와 Windows 결과는 없어요.

## Interview

- Q1: 아직 열려 있는 원본 카드를 `--follow-up-of`나 `--split-of`로 가리킬 때, 원본 카드를 후보에서 자동으로 빼야 하나요? 지금은 빼지 않고 `--differs-from`으로 열어요. → A: (open) 기본값은 지금 동작(자동 제외는 나중 카드)이에요.
- Q2: 이 검사는 처음부터 거절해도 되나요, 아니면 한동안 후보만 보여 주고 쓰는 관찰 단계를 먼저 둘까요? → A: (open) 기본값은 지금 동작(사용자 지시 2026-12-07의 거절)이에요.
- Q3: 리더 워크플로(`leader.md`)와 `next-flow.md`에도 이 안내 문장이 필요한가요? 두 문서는 크기 상한에 닿아 있어서(`leader.md` 10879/10880바이트, `next-flow.md` 8164/8192바이트) 상한을 올려야 넣을 수 있어요. → A: (open) 기본값은 AGENT 워크플로 한 곳이에요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 제목이 세 낱말 미만인 카드는 어느 쪽이든 비교하지 않아요. | 기존 테스트 픽스처가 "fixture card"처럼 짧은 제목을 되풀이해서 이 하한이 없으면 242개가 실패했어요(작성 레인의 판단, 리뷰에서 확인). | `MIN_WORDS`를 0으로 두고 픽스처를 고쳐요. |
| D-2 | 검사는 `card add`에만 있고 `card split` 같은 다른 생성 길에는 없어요. | 나눈 카드는 원본과 낱말이 겹치는 것이 정상이에요(작성 레인의 판단). | `card split`이 부르는 함수에도 검사를 넣어요. |
| D-3 | 검사는 쓰기 트랜잭션 안에서 해요. | 같은 순간에 들어온 카드도 보고, 거절하면 아무것도 쓰지 않아요. | 트랜잭션 밖으로 옮겨요. |
| D-4 | 임계값은 코드의 상수로 두고 설정으로 열지 않아요. | 값을 쓰면서 보정해야 하고 설정 표면을 늘리지 않아요. | 설정 키를 만들어요. |
