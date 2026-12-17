---
id: SPEC-20261213-leader-round-health
title: "리더 라운드가 막힌 흐름을 스스로 짚어요"
status: approved
revision: 2
created: 2026-12-13
approval:
  by: user
  at: 2026-12-14
  basis: "카드 결정 노트 15116과 결정 기록 327행(리더 기록): 사용자가 revision 2를 승인했어요. 레인은 옮기기 전에 head 53c5cb7154에서 moai spec show 로 같은 approval_digest 를 확인했어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:489d550bc4e72cba1440aa0672a96cffc6708063e8df45df54c16be9fc57ad28"
---

# 리더 라운드가 막힌 흐름을 스스로 짚어요

## Intent

리더는 매 라운드 `moai card orchestrate plan`을 읽지만, 지금 그 `attention`은 사용자 답을 기다리는 일과 호스트 상태만 말해요. 오늘 장부를 재 보니 리뷰는 READY 뒤 중간값 약 8분인데 PASS 뒤 랜딩은 1~2시간을 넘겨 기다렸고, 랜딩 게이트는 12번 중 9번 같은 테스트 때문에 빨갛게 끝났는데 같은 원인이 묶음에 계속 다시 들어갔고, 선행 카드가 랜딩됐는데 아무도 이어받지 않은 카드가 있었고, 랜딩됐는데 열린 채 남은 카드가 열 장이었어요. 사람이 짚기 전에 리더가 이걸 잡지 못했어요. 이 SPEC은 `attention`에 읽기 전용 신호 7개를 더하고, 리더 워크플로의 round 단계가 그 신호를 매 라운드 처리하고 라운드 끝에 신호별 한 줄을 남기게 해요.

## Docs

- 사용자 문서가 없어요. 이 변경은 리더 세션이 읽는 계획 출력과 워크플로 글이에요.
- `moai card orchestrate plan`의 `attention` 항목에 `pass_unlanded`, `gate_repeat_red`, `prerequisite_landed`, `lane_silent`, `landed_open`, `needs_rejoin`, `queue_long` 종류가 생겨요. 각 항목은 카드, 근거, 리더가 할 일을 담아요.
- 속하는 개념: 리더 라운드, 카드 장부 읽기 전용 점검.

## Non-goals

- 신호가 카드를 쓰거나 메시지를 보내거나 랜딩하는 것. 계획은 계속 읽기 전용이에요.
- 신호의 기준 시간을 설정 파일로 빼는 것. 기준은 코드의 상수예요.
- 게이트 실행기, 랜딩 명령, 장부 스키마를 바꾸는 것.
- 비공개 운영 문서(`docs/leader-rules.md`)의 내용을 제품 파일에 옮기는 것.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a card's current head holds a `PASS` that no landing contains and the `PASS` is older than 20 minutes, `card orchestrate plan` shall list a `pass_unlanded` attention item with the card, the head, the reviewer and the age in seconds. · failure: none — 읽기 전용 항목이라 장부는 그대로예요.
- REQ-2: When the same failing test appears in the kept land-gate failure lists of two or more different gate runs, `card orchestrate plan` shall list one `gate_repeat_red` attention item that names the test, the number of runs and the cards whose queued head changes the test file. · failure: none — 읽기 전용 항목이고 목록 폴더가 없으면 항목이 없어요.
- REQ-3: When a card that is not done has every `blocks` prerequisite done and the newest prerequisite landing is newer than the newest note by a session that holds or held the card and than the newest reservation start of the card, `card orchestrate plan` shall list a `prerequisite_landed` attention item with the card and that prerequisite. · failure: none — 읽기 전용 항목이에요.
- REQ-4: When a card held by a lane has no note on it for 60 minutes after the reservation began, `card orchestrate plan` shall list a `lane_silent` attention item with the card, the holder and the silent seconds. · failure: none — 읽기 전용 항목이에요.
- REQ-5: When a card that is not done has a landing older than 20 minutes and no reopen after it, `card orchestrate plan` shall list a `landed_open` attention item with the card, the landing time and its open criteria count. · failure: none — 읽기 전용 항목이에요.
- REQ-6: When a queued head does not merge cleanly into the integration tip, `card orchestrate plan` shall list a `needs_rejoin` attention item with the card, the head and the conflicting paths. · failure: none — 읽기 전용 항목이고 git이 판정하지 못하면 항목이 없어요.
- REQ-7: When the landing queue is not empty and its oldest `PASS` is older than 30 minutes, `card orchestrate plan` shall list one `queue_long` attention item with the queue length, the oldest card and its age. · failure: none — 읽기 전용 항목이에요.
- REQ-8: The plan shall carry for every new attention item a `kind`, a `card` (or none), an `evidence` object, `answer: null`, an `answered_at` line that names what the leader does and a stable `key`.
- REQ-9: The plan shall give two runs on an unchanged ledger the same new attention items in the same order.
- REQ-10: The plan shall write no ledger row, no ref, no index and no file for the new items.
- REQ-11: The leader workflow's round step shall require the leader to handle every `attention` item of these seven kinds in the round and to leave one line per kind at the end of the round that names the cards or says none.
- REQ-12: The leader workflow shall stay within its byte cap.

## Acceptance

- AC-1 (REQ-1): 장부 사본에 20분 넘게 랜딩되지 않은 PASS head가 있으면 항목이 나오고, 19분이면 안 나와요 · verify: `cargo test --locked --offline --test card orchestrate_health::pass_unlanded`
- AC-2 (REQ-2): 서로 다른 두 게이트 폴더에 같은 실패 테스트가 있으면 항목 하나가 나오고, 한 폴더뿐이면 안 나와요 · verify: `cargo test --locked --offline --test card orchestrate_health::gate_repeat_red`
- AC-3 (REQ-3): 선행 카드가 랜딩된 뒤 보유자나 옛 보유자의 노트도 새 예약도 없는 카드(draft·ready·active·review)에 항목이 나오고, 그 뒤 보유자의 노트나 새 예약이 있으면 안 나와요. 리더나 리뷰어의 노트와 임대 갱신은 활동이 아니라서 항목이 그대로 나와요 · verify: `cargo test --locked --offline --test card orchestrate_health::prerequisite_landed`
- AC-4 (REQ-4): 잡은 카드에 60분 넘게 노트가 없으면 항목이 나오고, 최근 노트가 있으면 안 나와요 · verify: `cargo test --locked --offline --test card orchestrate_health::lane_silent`
- AC-5 (REQ-5): 랜딩됐는데 열린 카드에 항목이 나오고, 닫혔거나 랜딩 뒤 다시 열렸다면 안 나와요 · verify: `cargo test --locked --offline --test card orchestrate_health::landed_open`
- AC-6 (REQ-6): 팁과 충돌하는 큐 head에 충돌 경로가 든 항목이 나오고, 깨끗이 합쳐지면 안 나와요 · verify: `cargo test --locked --offline --test card orchestrate_health::needs_rejoin`
- AC-7 (REQ-7): 큐의 가장 오래된 PASS가 30분을 넘으면 항목 하나가 나와요 · verify: `cargo test --locked --offline --test card orchestrate_health::queue_long`
- AC-8 (REQ-8, REQ-9, REQ-10): 모든 항목에 필드가 다 있고, 같은 장부로 두 번 부른 출력이 같고, 장부 파일이 그대로예요 · verify: `cargo test --locked --offline --test card orchestrate_health::items_are_complete_stable_and_read_only`
- AC-9 (REQ-11): 리더 워크플로 round 단계가 일곱 종류와 라운드 끝 신호 줄을 요구해요 · verify: `cargo test --locked --offline --test leader_route the_round_step_handles_the_health_signals`
- AC-10 (REQ-12): 리더 워크플로가 바이트 상한 안에 있어요 · verify: `cargo test --locked --offline --test leader_route end_workflow_stays_within_its_byte_budget`
- AC-11 (REQ-3, REQ-1): 오늘 장부 사본에서 선행 카드가 랜딩된 뒤 멈춘 카드와 PASS 뒤 랜딩되지 않은 카드를 실제로 찾아내요(사본은 `sqlite3`와 복사로 만든 임시 HOME, 사용자 장부는 읽기만 해요) · verify: `moai card orchestrate plan` 결과를 Result에 인용해요

## Scope

- write: `src/card/health.rs` (새 파일)
- write: `src/card/orchestrate.rs`
- write: `src/card/mod.rs`
- write: `src/gate.rs` (새 파일을 `card_floor_walk`의 읽기 전용 목록에 올려요)
- write: `tests/card/orchestrate_health.rs` (새 파일)
- write: `tests/card/orchestrate_cli.rs` (기존 픽스처의 시각을 현재로, 새 나이 신호가 옛 픽스처에서 울리지 않게)
- write: `tests/card/main.rs`
- write: `skills/moai/workflows/leader.md`
- write: `tests/leader_route.rs`
- write: `.moai/specs/SPEC-20261213-leader-round-health/spec.md`
- shared (line lease): `skills/moai/references/source-manifest.json`
- read-only: `src/card/land/ci_gate.rs`, `src/card/overlap.rs`, `src/ledger/schema.rs`
- forbidden: `tests/areas.toml`, `src/ops/card.rs`, `src/ledger/**`, `src/card/land/**`

실제 사용자 장부와 HOME은 쓰지 않아요. 테스트는 임시 HOME과 임시 git 프로젝트와 SQL로 넣은 행만 써요. AC-11의 장부 사본은 임시 폴더에 둬요.

## Plan

1. `tests/card/orchestrate_health.rs`에 신호마다 실패하는 픽스처 테스트를 먼저 써요(경계 두 쪽: 기준 안, 기준 밖).
2. `src/card/health.rs`에 신호 계산을 모아요. 입력은 장부 읽기 연결, 프로젝트 경로, 지금 시각, 랜딩 큐예요. 출력은 정렬된 `Vec<Value>`예요. 기준은 상수예요: 랜딩 안 된 PASS 20분, 침묵 60분, 랜딩 뒤 열림 20분, 큐 30분.
3. `src/card/orchestrate.rs`가 랜딩 큐를 만든 뒤 `health::signals`를 불러 `attention`에 붙여요. 파일 머리 설명의 시계 문장을 고쳐요.
4. `skills/moai/workflows/leader.md` round 단계에 처리 규칙과 라운드 끝 신호 줄을 넣고 바이트 상한에 맞춰 다른 문장을 줄여요(상한을 건드리는 다른 카드가 랜딩된 팁 위에서). 매니페스트는 줄 임대로 갱신해요.
5. AC-11을 장부 사본으로 확인하고, 카드 체크를 돌려요.

## Risks

- 게이트 실패 목록은 랜딩 명령이 `target/land-batch/*-failed*/gate-failed-tests.log`로 남긴 것을 읽어요. 형식(`FAIL [시간] (진행) <바이너리> <테스트>`)이 바뀌면 신호가 조용히 비어요. 형식 줄을 읽는 테스트가 그 변화를 잡아요.
- `needs_rejoin`은 큐 head마다 `git merge-tree`를 한 번 불러요. 큐가 길면 느려져서 앞 20개만 봐요.
- 기준 시간(20분 등)이 이 기계의 지금 속도에 맞춘 값이에요. 상수라서 코드 한 줄로 고쳐요.
- `leader.md`는 바이트 상한 10880에서 여유가 없어요. 다른 카드와 같은 파일이라 그 카드가 랜딩된 팁 위에서 문장을 줄여 맞춰요.

## Decisions

승인 대상에 아래 추천안이 들어 있어요. 다른 선택이면 승인 전에 고쳐요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 신호 계산은 새 파일 `src/card/health.rs`에 두고 `orchestrate.rs`는 한 줄 호출만 더해요 | 레인 추천. `orchestrate.rs`가 이미 800줄이고, 새 파일이면 다른 카드와 겹치지 않아요 | 호출 한 줄과 새 파일을 지워요 |
| D-2 | 기준 시간은 코드 상수: 랜딩 안 된 PASS 20분, 랜딩 뒤 열림 20분, 침묵 60분, 큐 30분 | 레인 추천. 오늘 리뷰 중간값이 8분이고 게이트 한 번이 30분 안쪽이에요 | 상수 값만 바꿔요 |
| D-3 | `gate_repeat_red`는 이미 남아 있는 `gate-failed-tests.log` 폴더를 읽어요(새 기록을 만들지 않아요) | 레인 추천. 장부와 랜딩 명령을 건드리지 않아요 | 읽기 함수만 지워요 |

| D-4 | revision 2: REQ-3·AC-3의 "활동"은 보유자나 옛 보유자의 노트와 새 예약이에요. 리더·리뷰어 노트와 임대 갱신은 활동이 아니에요 | 레인 추천, 리더 결정(리뷰 B3 답). 노트를 달았다는 이유로 막힌 카드가 사라지면 사람이 짚기 전에 잡는다는 목적이 깨져요. 코드는 이미 이 뜻이에요 | 활동 조건에 모든 노트를 넣어요 |
| D-5 | revision 2: `hold` 상태 카드도 "not done"에 들어가요. 오늘 장부 사본에서 선행이 모두 done인 `hold` 카드는 1장이고 draft·ready·active·review는 3장이라 잡음이 작아요 | 레인 측정(장부 사본 읽기 전용 질의, 2026-12-14). 상태를 거르는 일은 사용자 HOLD의 의미를 바꿔서 하지 않아요 | `hold`를 질의에서 빼요 |

revision 2의 사유: 리뷰 FAIL의 세 번째 항목에서 REQ-3의 "newest note"가 보유자 노트만 세는 구현과 어긋났고, 리더가 문구를 구현에 맞추는 쪽으로 정했어요. 아래 Interview의 승인은 revision 1에 대한 것이라 revision 2는 새 승인이 필요해요.

## Interview

- Q1: `SPEC-20261213-leader-round-health` revision 1을 승인할까요(D-1 새 파일 분리, D-2 기준 시간 상수, D-3 기존 게이트 실패 목록 읽기)? 리더 채팅의 질문이에요. Decisions 표의 세 항목은 승인 대상에 든 추천안 그대로예요. -> A: '추천안대로 승인' (결정 기록 319행)

## Result

- 구현: `src/card/health.rs`(새 파일)가 일곱 신호를 읽기 전용으로 계산하고, `orchestrate.rs`가 한 곳에서 불러 `attention`에 붙여요. `src/gate.rs`의 `card_floor_walk` 읽기 전용 목록에 `health.rs`를 올렸어요. 큐가 비면 팁을 묻지 않아서 통합 브랜치가 없는 프로젝트의 `integration` 항목은 그대로예요.
- 기존 픽스처: 새 나이 신호가 1970년 시각 픽스처에서 울리지 않게 `tests/card/orchestrate_cli.rs`의 세 헬퍼가 현재 시각을 써요(기존 단언은 그대로 통과).
- 리더 워크플로: `skills/moai/workflows/leader.md` 2단계에 "attention 항목을 `answered_at`대로 처리하고 라운드 끝에 종류별 신호 한 줄"을 넣었고, 상한 10880 안(10867바이트)으로 다른 문장을 줄였어요. 매니페스트 해시는 줄 임대로 갱신했어요.
- 검증(직접 실행, 모두 통과): `cargo test --locked --offline --test card orchestrate_` 57개 통과(새 11개 포함), `cargo test --lib gate::card_floor_walk` 2개 통과, `cargo test --test leader_route` 21개 통과(`the_round_step_handles_the_health_signals`와 바이트 상한 포함), `cargo test --test product_cli skill_package` 13개 통과, `cargo test --test lane_limit_resume_cli` 12개 통과.
- 진짜 장부 사본(AC-11): `sqlite3 .backup`으로 만든 임시 HOME에서 `moai card orchestrate plan . --home <임시>`를 돌렸어요(사용자 장부는 읽기만). 결과 `prerequisite_landed` 1건은 C-926(선행 C-1050이 1797163752에 랜딩, 마지막 활동 1797147787)이고, `pass_unlanded` 16건에 C-965(head 246662470bb0…)가 들어 있어요. 이 사본에는 `lane_silent` 1건, `needs_rejoin` 10건, `queue_long` 1건, `landed_open` 23건도 나왔어요.
- 알려 둘 점: `landed_open`은 승인된 REQ-5대로 `hold` 상태 카드도 세서 오래된 HOLD 카드가 매 라운드 나와요(23건 중 다수). 상태를 거르는 일은 사용자 HOLD의 의미를 바꾸니 별도 결정으로 남겨요. `gate_repeat_red`는 이 사본의 `target/land-batch` 폴더가 없어 0건이고, 실제 로그 모양은 픽스처로 확인했어요.
- 리뷰 FAIL 반영(revision 2): `prerequisite_landed`는 이제 `done`이 아닌 모든 카드(draft·ready·review·active)를 보고(`health.rs` 질의의 상태 조건), `landed_open`은 `card.reopen`만 "다시 열림"으로 세요(새 예약은 숨기지 않아요). REQ-3·AC-3의 "활동"은 보유자나 옛 보유자의 노트와 새 예약으로 문구를 맞췄어요(D-4). 새 테스트 둘(`prerequisite_landed_names_a_card_that_is_not_done_in_any_working_state`, `landed_open_keeps_naming_a_card_that_was_reserved_again_after_its_landing`)을 더했고 각각 질의 조건을 되돌린 뮤턴트에서 exit 101로 실패해요. `cargo test --locked --offline --test card orchestrate_` 59개 통과.
- 장부 사본 재측정(읽기 전용 `sqlite3`, 2026-12-14): 선행이 모두 done인 카드 중 hold 1장, draft·ready·review·active 3장이에요(D-5). hold를 질의에서 빼는 건 질의 조건 한 줄이고 사용자 HOLD 의미를 바꾸므로 따로 정해요.
- not_run: Windows·Linux 실행.
