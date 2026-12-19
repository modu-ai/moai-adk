---
id: SPEC-20261219-rejoin-note-binding
title: "REJOIN 노트를 리더 세션에 묶어요: 조인 재사용은 리더 세션이 쓴 노트만, card note 는 리더가 아닌 세션의 REJOIN 본문을 거절해요"
status: approved
revision: 1
created: 2026-12-19
branch: spec/rejoin-note-binding-20261219
approval: {by: user, at: 2026-12-19, basis: "사용자 승인 2026-12-19 18:57 KST: SPEC-20261219-rejoin-note-binding 1판, D-1~D-4 기본안, 리더 채팅 AskUserQuestion '승인'", digest: "sha256:57dd806d2b369b3167c598d1faee51da2412e9ba0131a36ae3449c8d48fdcdaf"}
---

# REJOIN 노트를 리더 세션에 묶어요

## Interview

- Q1: 문제가 무엇이었나요? -> A: C-1086 리뷰(daniel, AUDIT 노트 15788)의 비차단 F1이에요. `src/card/land/rejoin.rs` 의 `newest_rejoin_note` 는 `REJOIN ` 으로 시작하는 노트 중 `author = 'leader'` 인 것을 재사용해요. 그런데 `author` 는 `card note --by leader` 로 누구나 정할 수 있는 이름이라, 레인이 REJOIN 노트를 위조해서 조인 재사용 경로에 태울 수 있어요. 조인 자체는 부모가 팁과 head 인지 다시 확인해서(`reused`) 다른 커밋을 가리키는 위조는 막히지만, 노트의 `audited=`·`paths:` 같은 자유 텍스트는 그대로 믿어요.
- Q2: 같은 구멍이 다른 곳에도 있나요? -> A: 있어요. `src/card/auditor_candidates.rs` 의 `ready_range` 는 `REJOIN ` 노트의 `head=`·`base=` 를 작성자 확인 없이 READY 범위로 읽어요. 그래서 위조된 노트는 감사 후보 계산에도 닿아요. 쓰는 쪽에서 막으면 두 읽기가 한꺼번에 닫혀요.
- Q3: 노트를 쓴 세션은 어디에 남나요? -> A: 노트 표(`card_note`)에는 세션 칸이 없고, `card.note` 이벤트의 payload 에 `session`(쓴 세션 id)이 남아요. `card rejoin` 은 `add_note(..., LEADER_BY, req.session, ...)` 로 쓰니, 리더가 쓴 노트는 이벤트에 리더 세션 id 가 있어요.
- Q4: 리더 세션은 어떻게 알아보나요? -> A: 세션 등록 항목 중 `mode=leader` 인 항목의 `session` 과 `previous_sessions` 예요. 랜딩 게이트(`src/card/land/batch.rs` 의 `leader_reason`)가 이미 같은 항목을 읽어요. 재시작한 리더의 옛 세션 id 는 `previous_sessions` 에 남아서, 옛 REJOIN 노트가 재시작 뒤에도 읽혀요.
- Q5: 이 SPEC 을 쓰면서 사용자에게 새로 물은 것은요? -> A: 없어요. Decisions 의 D-1~D-4 는 승인할 때 고르는 선택지예요.
- Q6: 왜 tier 2 인가요? -> A: 랜딩 큐의 조인 재사용 게이트와 `card note` 의 입력 규칙을 바꾸기 때문이에요(게이트 변경은 tier 2).

## Intent

`card rejoin` 이 만든 `REJOIN` 노트만 조인 재사용과 READY 범위 계산에 쓰이게 해요. 쓰는 쪽에서는 리더가 아닌 세션이 `REJOIN ` 으로 시작하는 노트를 `card note` 로 쓰지 못하게 하고, 읽는 쪽에서는 쓴 세션이 등록된 리더 항목의 세션(또는 그 `previous_sessions`)인 노트만 받아요. 읽는 사람: 레인, 리더, 감사자.

## Non-goals

- 이미 쓰인 노트를 지우거나 고치는 일. 노트는 그대로 두고, 읽을 때만 걸러요.
- `REJOIN` 말고 다른 노트 머리말(`AUDIT`, `LANE-READY-INTEGRATION` 등)의 작성자 묶기. 그 노트들은 이 SPEC 이 다루지 않아요.
- `card.note` 이벤트나 `card_note` 표의 스키마 변경. 이벤트에 이미 있는 `session` 을 읽기만 해요.
- 조인 재사용의 다른 확인(부모가 팁과 head 인지 보는 일, ref 가 남아 있는지 보는 일)의 변경.
- 리더 항목을 등록하는 방법이나 `leader_reason` 의 판단 규칙 변경.

## Requirements

- REQ-1: When `card note` is given a body whose first non-blank line starts with `REJOIN ` (the marker `is_rejoin_note` reads) and the call's session is not the session of a live registered leader entry (the entry's `session` or one of its `previous_sessions`), the command shall refuse with `card note refused: ...`, name the rule, and write no note and no event · failure: none — the refusal is the failure path and nothing changes.
- REQ-2: When `card note` gets such a body with no session id at all, the command shall refuse the same way · failure: none — the refusal is the failure path.
- REQ-3: The newest `REJOIN` note that `card rejoin` may reuse shall be the newest one whose `card.note` event names a `session` that is the `session` or a `previous_sessions` entry of a registered leader entry; a note written by another session, or by none (an event with `session` null), is skipped and the next older note is looked at · failure: none — with no qualifying note `card rejoin` builds the join again.
- REQ-4: The `author` column shall no longer decide on its own: a note signed `leader` by a session that is not a leader session is not reused (REQ-3) and cannot be written (REQ-1) · failure: none.
- REQ-5: The READY range that `ready_range` computes shall take a `REJOIN` note into account only when that note's `card.note` event names a leader session by the rule of REQ-3 · failure: none — a skipped note hides no older note.
- REQ-6 (REQ-1): A `REJOIN` text that is not the first non-blank line of the body (a quote inside a report, `see REJOIN note 15800`) shall be written as before · failure: none.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-4, REQ-6): `card note C-n --kind report --by leader` with a `REJOIN ...` body from a session that holds no leader entry is refused and `card show` has no new note; the same body from the registered leader session is written; a body with `REJOIN` only on a later line is written by any session · verify: `cargo test --locked --offline --test card rejoin_note_binding::write_`
- AC-2 (REQ-3, REQ-4): With one forged `REJOIN` note (event session = a lane) newer than a real one, `card rejoin` reuses the real one; with only the forged one it builds the join again; a note whose event session is in the leader entry's `previous_sessions` is reused · verify: `cargo test --locked --offline --test card rejoin_note_binding::reuse_`
- AC-3 (REQ-5): `card auditor-candidates` (the `ready_range` reader) ignores a forged `REJOIN` note and reads the older real hand-back note · verify: `cargo test --locked --offline --test card rejoin_note_binding::range_`
- AC-4 (REQ-1): Each guard has a mutant that makes a test fail: the write check removed, the session check replaced by the `author` check, the `previous_sessions` part removed · verify: the mutant file the READY note quotes, each `exit 101`

## Scope

- write: `.moai/specs/SPEC-20261219-rejoin-note-binding/**`
- write (승인 뒤): `src/card/work.rs`(`note_at` 의 REJOIN 본문 거절), `src/card/land/rejoin.rs`(`newest_rejoin_note` 의 세션 확인), `src/card/auditor_candidates.rs`(`ready_range` 의 세션 확인), `src/card/land/batch.rs`(리더 세션 목록을 돌려주는 작은 함수 하나, 기존 판단은 그대로), `src/card/review_brief.rs`·`src/card/wait.rs`·`src/card/roles.rs`(`ready_range` 호출처, 리더 세션 목록을 넘겨요; 구현 중 확인하고 리더가 2026-12-19 범위에 더했어요), `tests/card/land_rejoin_cli.rs`(`a_forged_rejoin_note_is_never_reused` 의 두 번째 반복 기대 한 줄, 승인된 REQ-3 이 옛 동작을 바꿔서 더했어요), `tests/card/card_rejoin_note_binding.rs`(새 파일; `tests/areas.toml` 이 첫 단어 `card` 만 아는 영역이라 이 이름이에요)와 `tests/card/main.rs`(모듈 한 줄, `tables` 게이트가 요구해요)
- shared (line lease): `src/main.rs` 와 `src/help.rs`·골든 도움말은 도움말이 바뀔 때만 (바뀌지 않을 계획이에요)
- read-only: `src/lane_registry.rs`(`session_entries`), `src/ledger/workflow.rs`(`add_note`)
- forbidden: 사용자의 설정 파일, `skills/**`, 세션 등록 항목 스키마, 이 목록 밖의 파일

## Docs

none: 명령 도움말과 사용자 문서가 바뀌지 않아요. `card note` 의 거절 문구가 늘 뿐이에요.

## Plan

1. 이 SPEC 초안을 커밋하고 `LANE-BLOCKED kind=decision` 노트에 `approval_digest` 를 담아 리더에게 알려요. 승인은 리더가 사용자 결정으로 기록해요. 레인은 승인을 기록하지 않아요.
2. 승인 뒤 범위를 넓혀요(`moai card scope`). RED: `tests/card/card_rejoin_note_binding.rs` 에 AC-1~AC-3 테스트를 먼저 써서 실패를 봐요(위조 노트가 지금은 재사용돼요).
3. GREEN: 리더 세션 id 목록(`mode=leader` 항목의 `session` 과 `previous_sessions`)을 돌려주는 함수 하나를 두고, `card note` 가 쓰기 전에, `newest_rejoin_note` 와 `ready_range` 가 읽을 때 그 목록과 `card.note` 이벤트의 `session` 을 맞춰 봐요.
4. 새 가드 테스트마다 뮤턴트 한 줄, `cargo fmt --all`, clippy, `moai check affected --card` 한 번, READY 노트. 게이트 변경이므로 감사는 tier 2 전체 감사예요.

## Risks

- 리더 항목이 하나도 없는 프로젝트(리더 없이 도는 레인)에서는 REJOIN 노트를 `card note` 로 쓸 수 없어요. 그 경우 `card rejoin` 자신도 리더 세션이 필요해서(`--by leader`) 잃는 길은 없어요.
- 리더를 재시작하면 새 세션 id 로 등록되고 옛 id 는 `previous_sessions` 에 남아요. 그 목록이 잘리면 옛 REJOIN 노트는 재사용되지 않고 조인을 한 번 다시 만들어요. 위험은 조인이 한 번 더 만들어지는 것뿐이에요.
- `session` 이 비어 있는 옛 REJOIN 노트(이 변경 전에 쓰인 것 중 세션 없이 쓰인 것)는 재사용되지 않아요. 구현 때 `card rejoin` 이 항상 세션을 받는지 확인해요.
- 리더 항목의 임대가 끝난 동안에는 `card note` 의 REJOIN 본문이 거절돼요(REQ-1 은 live 항목을 요구해요). 리더가 `session-register` 로 임대를 갱신하면 풀려요.

## Decisions

승인 전 제안이에요. 기본값은 권장안이에요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 리더 세션의 뜻(기본): `mode=leader` 인 등록 항목의 `session` 과 `previous_sessions`. 대안: 이름이 `leader-<project>` 인 항목만 | 랜딩 게이트(`leader_reason`)는 이름이 아니라 `mode=leader` 항목을 읽어요(`the_leader_gate_accepts_a_live_leader_mode_entry_whatever_its_name` 테스트). 같은 기준을 써요 | 기준을 이름으로 바꿔요 |
| D-2 | 쓰기 거절의 범위(기본): 첫 비어 있지 않은 줄이 `REJOIN ` 으로 시작하는 본문만. 대안: 본문 어디에든 `REJOIN ` 이 있으면 | `is_rejoin_note` 가 읽는 모양과 같아서 읽는 쪽이 REJOIN 으로 보는 노트만 막아요. 보고서 안의 인용은 그대로 써져요(REQ-6) | 판단을 넓혀요 |
| D-3 | 읽기 걸러내기(기본): `card.note` 이벤트의 `session` 이 리더 세션 목록에 없으면 건너뛰고 더 오래된 노트를 봐요. 대안: 가장 새 REJOIN 노트 하나만 보고 아니면 재사용 없음 | 위조 노트가 진짜 노트를 가리지 못해요. 건너뛴 노트는 아무것도 숨기지 않아요(REQ-5) | 가장 새 노트 하나만 봐요 |
| D-4 | `ready_range` 도 같이 묶어요(기본): 포함. 대안: 이 SPEC 은 재사용만, `ready_range` 는 다른 카드 | 같은 위조 노트가 감사 후보 계산에 닿는 같은 뿌리의 구멍이라, 따로 두면 절반만 닫혀요 | `ready_range` 변경을 빼요 |

## Result

- REQ-1·REQ-2·REQ-6: `card note` 가 첫 비어 있지 않은 줄이 `REJOIN ` 으로 시작하는 본문을 라이브 리더 항목의 세션(`session` 과 `previous_sessions`)이 아니면 거절해요. 세션이 없거나 등록부를 읽을 수 없어도 거절해요. 인용·뒷줄의 마커는 그대로 써요(`src/card/work.rs`, `src/card/land/batch.rs::leader_session_ids`).
- REQ-3·REQ-4: `card rejoin` 은 `card.note` 이벤트의 `session` 이 리더 세션인 REJOIN 노트만 다시 쓰고, 건너뛴 노트 뒤의 더 오래된 노트를 봐요. `author` 는 판단에 쓰지 않아요(`src/card/land/rejoin.rs`).
- REQ-5: `ready_range` 가 `project` 를 받아 같은 규칙을 적용해요. 호출처 여섯 곳을 고쳤어요. 이 파일들은 승인된 Scope 밖이라 구현 중 리더가 2026-12-19 에 Scope 목록에 더했어요(요구와 결정은 그대로예요).
- 옛 테스트 `land_rejoin_cli::a_forged_rejoin_note_is_never_reused` 의 두 번째 반복 기대가 바뀌었어요. 옛 코드에서는 가장 새 위조 노트가 리더의 진짜 노트를 가려서 조인이 새로 만들어졌고, 이제는 위조 노트를 건너뛰고 리더의 진짜 조인을 다시 써요(REQ-3·D-3). 위조 노트를 읽지 않는다는 단언은 그대로이고 오히려 늘었어요: 다시 쓴 조인이 첫 호출의 조인과 같아야 해요. 약화가 아니에요.
- 검증: 새 모듈 `rejoin_note_binding` 7개 통과(AC-1~AC-3), 가드 뮤턴트 6개가 모두 실패(exit 101)로 잡혔어요.
- 남은 것: 이 변경 이전에 이미 저장된 위조 노트는 지우지 않아요. 이벤트에 리더 세션이 없으면 재사용되지 않으니 읽기 쪽에서 막혀요.
