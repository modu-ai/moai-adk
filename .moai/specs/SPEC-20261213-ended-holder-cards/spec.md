---
id: SPEC-20261213-ended-holder-cards
branch: spec/ended-holder-cards-20261216
title: "끝난 보유자가 잡은 카드를 종류별로 분류해 리더가 처리하기"
status: approved
revision: 1
created: 2026-12-13
approval: {by: user, at: 2026-12-13, basis: "사용자 선택(리더 채팅 질문, 승인·추천값 그대로, 2026-12-13 14:22 KST; 리더 USER-DECISION 노트 14925, 결정 로그 295행)", digest: "sha256:27f11dd137a16653a7776bdccda22aca263d558fbb732abead8229d856c72807"}
---

# 끝난 보유자가 잡은 카드를 종류별로 분류해 리더가 처리하기

## Intent

레인 세션이 끝나도 그 세션이 잡은 카드는 장부에 남아요. 레인을 새로 띄우면 `ended holders hold cards here` 경고만 나오고, 그 카드로 무엇을 해야 하는지는 아무도 정해 주지 않아요. 리더가 2026-12-13에 손으로 분류해 보니 끝난 보유자의 카드 54장이 모두 `review`였고, 41장은 랜딩됐는데 닫히지 않았고, 6장은 PASS인데 랜딩 전이었고, 7장은 충돌이거나 FAIL이었어요(작업 카드 본문). `moai card stats`는 lease가 살아 있는 끝난 보유자만 세요. 같은 날 `card stats`는 `ended_reservations: 0`을 답했고, `card query --reservations`에는 lease가 끝난 `held` 예약이 32건 중 23건이었어요.

읽기만 하는 명령 하나가 이 카드들을 종류별로 근거와 함께 답하고, 리더가 라운드마다 종류대로 처리해요. 사용자에게는 버리거나 해제하는 판단만 물어요. 레인 시작 경고도 같은 분류를 써요. moai를 쓰는 모든 프로젝트에 같아요.

## Docs

리더에게 보이는 변화: `moai card stats --ended-holders`가 끝난 보유자의 카드를 `needs_decision`, `fail`, `landed_open`, `needs_rejoin`, `pass_unlanded`, `awaiting_audit`, `active_abandoned`로 나눠 보여 주고, 카드마다 보유자가 끝난 근거, head, 다음에 할 일을 적어요. 리더 라운드 절차가 이 답을 읽어 처리해요. 레인을 띄울 때의 경고는 레인이 이어서 할 수 있는 카드만 세요. 옵션 없는 `card stats`의 답은 그대로예요.

## Non-goals

- 이 명령은 해제, 이어받기, 랜딩, 마감을 실행하지 않아요. 할 일을 글로만 보여 줘요.
- 옵션 없는 `card stats`의 항목(`ended_reservations`, `landed_open_criteria`, `waiting_to_land`)은 바꾸지 않아요.
- 기준 문장에서 낱말을 찾아 "릴리스에서 재는 기준"이라고 추측하지 않아요. 문장과 verify를 그대로 보여 줘요.
- `leader.md`의 바이트 상한(10880)은 올리지 않아요.
- `skills/moai/references/flows/next-flow.md`는 고치지 않아요(다른 카드가 쥐고 있어요).

## Requirements

- REQ-1: Where a holder's launcher has exited, its host process has exited, or its lease has ended while the holder is not alive, the command shall count that holder as ended.
- REQ-2: When `card stats --ended-holders` runs, the command shall list each card in `active` or `review` whose holder is ended under exactly one kind · failure: none — an unreadable source is REQ-3
- REQ-3: IF the ledger or the session registry cannot be read, THEN the command shall print `ended_holders` as null and name the unread part.
- REQ-4: Where a card in `review` is landed, still has an open criterion and holds no reservation, the command shall list it as `landed_open` with the holder `released`.
- REQ-5: The classification shall write no ledger row, ref, index or work tree.
- REQ-6: When a card matches the test of more than one kind, the command shall give it the first kind of the order needs_decision, fail, landed_open, needs_rejoin, pass_unlanded, awaiting_audit, active_abandoned · failure: none — a fixed order
- REQ-7: When the command lists a card, the command shall print its holder, the proof that the holder ended, its reservation, its head, the evidence of its kind and the next step · failure: none — display
- REQ-8: When a holder is neither alive nor proven ended while its lease runs, the command shall list the card under `unjudged` with the reason · failure: none — the reason is the answer
- REQ-9: When a card is `landed_open`, the command shall list each open criterion with its number, text, verify line and what it waits for · failure: none — display; an unread branch is REQ-10
- REQ-10: IF the integration branch cannot be read, THEN the command shall judge landing from the ledger records alone and name the git test as unchecked.
- REQ-11: When a passed head is not in the tip, the command shall judge its merge with the tip to tell `needs_rejoin` from `pass_unlanded`.
- REQ-12 (REQ-11): IF git cannot judge that merge, THEN the command shall keep the card `pass_unlanded` and print git's reason.
- REQ-13: When a card is `active_abandoned`, the command shall report one takeover state of reclaimable, rescue_first, worktree_gone or blocked.
- REQ-14 (REQ-13): IF the worktree or its branch cannot be read, THEN the command shall report `blocked` with the reason.
- REQ-15: When the launcher's resume scan judges a candidate, the scan shall offer only a card whose kind is `active_abandoned` or `fail`.
- REQ-16 (REQ-15): IF the kind of a candidate cannot be judged, THEN the scan shall keep the card as a candidate.
- REQ-17: The leader round shall run the classification once per round and handle each card by its kind.
- REQ-18: The leader round shall ask the user only before a card is discarded or released.
- REQ-19: When every open criterion of a `landed_open` card has evidence, the leader text shall direct `card finish` with that head and one `--met` evidence per criterion · failure: none — workflow text; a release criterion is REQ-20
- REQ-20: IF a criterion waits for a release, THEN the leader text shall allow closing it only with the id of a green release run whose head contains the card's landed head.
- REQ-21: When `card stats` runs without the flag, the command shall answer as before · failure: none — pinned by the existing golden

## Acceptance

- AC-1 (REQ-2, REQ-7): 종류마다 끝난 보유자 카드 하나를 둔 픽스처에서 각 카드가 한 번씩 근거와 함께 나와요 · verify: `cargo nextest run --offline --locked --test card -E 'test(card_wip_limit::ended_holders::)'`
- AC-2 (REQ-1, REQ-8): 살아 있는 보유자는 목록에 없고, 끝났다고 증명 못 한 보유자는 lease가 살아 있으면 `unjudged`, 끝났으면 끝난 것으로 세요 · verify: `cargo nextest run --offline --locked --test card -E 'test(card_wip_limit::ended_holders::)'`
- AC-3 (REQ-6): 결정 노트와 PASS, 랜딩 뒤 FAIL, 랜딩과 PASS, 옛 PASS가 있는 `active`가 정해진 순서의 첫 종류로 나와요 · verify: `cargo nextest run --offline --locked --test card -E 'test(card_wip_limit::ended_holders::)'`
- AC-4 (REQ-3, REQ-10): 세션 등록부를 못 읽으면 null과 못 읽은 부분이 나오고, 통합 브랜치가 없는 프로젝트는 git 확인을 unchecked로 적어요 · verify: `cargo nextest run --offline --locked --test card -E 'test(card_wip_limit::ended_holders::)'`
- AC-5 (REQ-4, REQ-9): 예약이 없는 랜딩된 카드가 `released`로 나오고, 열린 기준이 번호, 문장, verify, 기다리는 것과 함께 나와요 · verify: `cargo nextest run --offline --locked --test card -E 'test(card_wip_limit::ended_holders::)'`
- AC-6 (REQ-11, REQ-12): 충돌하는 head, 깨끗한 head, 관계없는 history의 head가 `needs_rejoin`과 `pass_unlanded`로 갈려요 · verify: `cargo nextest run --offline --locked --test card -E 'test(card_wip_limit::ended_holders::)'`
- AC-7 (REQ-13, REQ-14): 깨끗한, 고친 파일이 있는, 지워진, 다른 브랜치인 워크트리가 각각의 이어받기 상태로 나와요 · verify: `cargo nextest run --offline --locked --test card -E 'test(card_wip_limit::ended_holders::)'`
- AC-8 (REQ-5): 명령을 부른 뒤 장부, ref, index, 워크트리가 그대로예요 · verify: `cargo nextest run --offline --locked --test card -E 'test(card_wip_limit::ended_holders::)'`
- AC-9 (REQ-15, REQ-16): 랜딩됨과 PASS 카드는 레인 시작 경고에 세지 않고, 팁을 못 읽으면 후보로 남겨요 · verify: `cargo nextest run --offline --locked --test card -E 'test(card_resume_pick::)'` 그리고 `cargo nextest run --offline --locked --test launcher_resume_cli`
- AC-10 (REQ-17, REQ-18, REQ-19, REQ-20): 리더 절차에 라운드 처리, 사용자에게 묻는 조건, 마감 명령, 릴리스 run 조건이 있고 글 상한과 스캔이 통과해요 · verify: `cargo nextest run --offline --locked --test leader_route --test lane_limit_resume_cli --test source_manifest_facts --test skill_generalization_scan --test skill_references_scan`
- AC-11 (REQ-21): 옵션 없는 답이 그대로예요 · verify: `cargo nextest run --offline --locked --test cli_success_terminal` 그리고 `cargo nextest run --offline --locked --test card -E 'test(card_wip_limit::stats::)'`
- AC-12 (REQ-2): 카드 체크가 `result=PASS`예요 · verify: `moai card ci-check <card> --generation <g>`

## Scope

- write: `.moai/specs/SPEC-20261213-ended-holder-cards/`, `src/card/ended_holders.rs`, `src/card/mod.rs`, `src/card/stats.rs`, `src/card/resume_pick.rs`, `src/card/land/queue.rs`, `src/ops/card.rs`, `skills/moai/workflows/leader.md`, `skills/moai/references/flows/ended-holders.md`, `skills/moai/references/source-manifest.json`, `tests/card/card_wip_limit/ended_holders.rs`, `tests/card/card_wip_limit.rs`, `tests/card/card_resume_pick.rs`, `tests/leader_route.rs`, `tools/repo_scans.json`(스캔 표가 요구할 때만), `src/gate.rs`(새 card 모듈 파일을 바닥 밖 목록에 한 줄 올리기만), `tests/next_flow_skill_scan.rs`(flows 참고 폴더의 정확한 파일 목록에 새 문서 하나 더하기만)
- read-only: `src/card/early_reclaim.rs`, `src/card/wip_limit.rs`, `src/card/dispatch.rs`, `src/card/inbox.rs`, `src/card/landed.rs`, `src/card/overlap.rs`, `src/card/land/check.rs`, `src/card/land/receipt.rs`, `src/ledger/workflow.rs`, `src/ledger/partial.rs`, `src/ledger/reservation.rs`, `src/lane_registry.rs`, `src/main.rs`
- forbidden: 이 명령에서의 장부·git 쓰기, `leader.md` 상한 올리기, 기존 단언 삭제나 완화

## Plan

1. 빨간 분류 테스트: `tests/card/card_wip_limit/ended_holders.rs`와 `mod` 한 줄. 기존 끝난 보유자 픽스처를 다시 써요.
2. head 고르는 규칙을 `src/card/land/queue.rs`에서 꺼내 같이 써요. 동작은 그대로이고 `card_land_queue_cli`로 확인해요.
3. `src/card/ended_holders.rs`: 대상(끝난 보유자)과 종류 판정, 그다음 근거(열린 기준, 이어받기 상태).
4. `src/card/stats.rs`와 `src/ops/card.rs`에 `--ended-holders` 옵션과 도움말.
5. 리더 글: 빨간 `leader_route` 테스트, 새 `references/flows/ended-holders.md`, `leader.md`의 가리키는 문장, manifest. 글에는 프로젝트 이름, SPEC id, 카드 번호를 넣지 않아요.
6. 레인 시작 경고: 랜딩된 카드를 빼는 앞선 작업(`SPEC-20261210-landed-reservations`)이 랜딩된 뒤 그 팁에서 `tests/card/card_resume_pick.rs`를 먼저 빨갛게 하고 `src/card/resume_pick.rs`를 고쳐요. READY까지 랜딩되지 않으면 이 단계를 빼고 리더에게 후속 작업을 요청해요.
7. `cargo fmt --all`, AC 대상, guard mutant, 카드 체크, `## Result`.

## Risks

- 옵션 없는 `card stats`는 여전히 살아 있는 lease의 끝난 보유자에게 `release`를 제안해요. 리더 글에 새 답이 먼저라고 적어요.
- 레인 시작 때 git 읽기 두 번이 늘어요. 워크트리 읽기와 프로세스 확인은 하지 않아요.
- `moai cc|glm` 없이 띄운 세션은 런처 종료 근거가 없어서 `lease_ended`로만 잡혀요.
- macOS가 아닌 곳에서 프로세스 확인을 못 하면 `blocked`로 답해요. 안전하다고 답하지 않아요.
- `reclaimable`은 지금의 검사 결과로 한 예측이에요. 실제 `card reclaim`이 다시 확인해요.
- 병합 판정은 참조되지 않는 git tree 객체를 만들 수 있어요(기존 `card overlaps`와 같아요).

## Interview

- none: 승인 전이에요. 승인 선택에 D-2(대상), D-3(일곱 번째 종류), D-4(레인 경고 범위)를 함께 담아 물어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 새 명령 동작을 만들지 않고 `card stats`에 `--ended-holders` 옵션을 더해요 | 옵션 없는 답과 명령 표를 그대로 둬요 | `card ended` 동작으로 옮기기 |
| D-2 | lease가 끝나고 살아 있지 않은 보유자도 끝난 것으로 세고, 예약이 풀린 랜딩된 카드도 `landed_open`에 넣어요 | 런처 종료 증명만 쓰면 증명 못 하는 보유자가 숨고, `SPEC-20261210-landed-reservations`는 랜딩 때 예약을 풀어서 그 카드가 답에서 사라져요 | REQ-1에서 lease 조건 제거, REQ-4 제거 |
| D-3 | 여섯 종류에 `awaiting_audit`(READY head는 있고 판정이 없음)을 더해요 | 카드의 여섯 종류 어디에도 맞지 않고, `pass_unlanded`에 넣으면 PASS가 아닌데 PASS처럼 보여요 | `pass_unlanded`에 `waits: review`로 합치기 |
| D-4 | 레인 시작 경고는 `active_abandoned`와 `fail`만 세요 | 나머지는 리더의 일이고 레인이 이어서 할 것이 없어요. 랜딩된 카드만 빼는 `SPEC-20261210-landed-reservations`보다 좁아서, 자동으로 이어받는 카드 한 장의 선택도 달라져요 | 랜딩된 카드만 빼기 |
| D-5 | 릴리스에서 재는 기준은 추측하지 않고 리더 절차의 규칙으로 닫아요 | 기준에 그 표시가 없어요 | verify에 `release:` 접두어를 정하기 |
| D-6 | 자세한 리더 절차는 새 참고 문서에 두고 `leader.md`는 상한 안에서 가리켜요 | 상한까지 9바이트 남았고, 상한을 올리면 검사가 약해져요 | 상한 올리기 |
| D-7 | head를 고르는 규칙은 `land-queue`와 같이 써요 | 따로 두면 두 답이 어긋나요 | 복사해서 두기 |
| D-8 | 요구사항이 12개를 넘지만 SPEC 하나로 둬요 | 명령, 리더 절차, 레인 경고가 같은 분류를 써서 나누면 같은 정의가 두 곳에 생겨요 | 명령과 글·경고로 나눠 `parent`로 잇기 |

## Result

- 고침(`359e5325b9`): 분류 명령 `card stats --ended-holders`를 넣었어요. head를 고르는 규칙은 `card land-queue`와 같이 쓰고, 새 `src/card/ended_holders.rs`는 게이트 바닥 밖 목록에 올렸어요.
- 고침(`fdffe7b453`): 리더 라운드 글인 새 `references/flows/ended-holders.md`를 넣었어요. `leader.md`는 문장을 줄여 10880바이트 안에서 이 글을 가리키고, manifest와 `references/flows/` 파일 목록 핀을 맞췄어요.
- Scope: 승인 뒤에 `write:`에 `src/gate.rs`(바닥 순회의 밖 목록 한 줄)와 `tests/next_flow_skill_scan.rs`(`references/flows/`의 정확한 파일 목록 한 줄)를 더했고, 승인 digest는 그대로예요.
- 카드의 여섯 종류 기준은 일곱 종류 기준으로 바꾸며 철회했어요(결정 로그 295행).
- 고침(리뷰 FAIL 뒤): 리뷰어가 보류한 열린 기준은 출력하는 `card finish`의 `--met`에 넣지 않고, 그 리뷰어를 적어 새 PASS를 기다린다고 답해요. 열린 기준이 모두 보류이거나 보류된 기준이 이미 met이면(열린 기준이 없을 때도) 명령을 출력하지 않고, 보류를 모두 이름으로 적어요. 자리표시자는 `<ref>`예요. 리더 글에도 같은 규칙을 적었어요. `card finish` 자체는 보류를 보지 않아서(이 변경 전부터) 따로 작업이 만들어졌어요. `card_wip_limit::ended_holders::` 18/18, `leader_route`·`skill_generalization_scan`·`next_flow_skill_scan` 117/117, clippy exit 0.
- 고침(리뷰 노트 뒤): 보류는 `card land`처럼 head와 그 머지의 둘째 부모에서 모아요. 그래서 열린 기준이 없는 새 PASS가 머지 head에 있어도 둘째 부모의 보류 기준은 `--met`에 들어가지 않아요. `card_wip_limit::ended_holders::` 19/19.

- AC-1: met — `fdffe7b453` 트리의 macOS에서 `card_wip_limit::ended_holders::` 14개 모두 통과.
- AC-2: met — AC-1과 같은 실행(14/14).
- AC-3: met — AC-1과 같은 실행(14/14).
- AC-4: met — AC-1과 같은 실행(14/14).
- AC-5: met — AC-1과 같은 실행(14/14).
- AC-6: met — AC-1과 같은 실행(14/14).
- AC-7: met — AC-1과 같은 실행(14/14).
- AC-8: met — AC-1과 같은 실행(14/14).
- AC-9: met — 후속 카드가 레인 시작 경고를 전달했어요. `src/card/resume_pick.rs`의 `judge_kinds`는 증명된 끝난 보유자 가운데 `active_abandoned`와 `fail` 카드만 후보로 내놓고, `landed_open`·`pass_unlanded`·`awaiting_audit`·`needs_decision`은 리더의 종류라 내놓지 않아요. 통합 팁을 못 읽으면 UNKNOWN으로 후보를 남기고(REQ-16), 장부를 못 읽으면 `Err`예요(REQ-2). `tests/card/card_resume_pick.rs`에 테스트 7개(4개는 먼저 빨강 — 팁이 이미 가진 head의 review 카드가 `One`으로 내놓인 버그 재현, 나머지는 fail·팁 못 읽음·FAIL 있는 active를 고정)와 `tests/launcher_resume_cli.rs`의 `the_notice_counts_only_cards_a_lane_can_resume`(먼저 빨강 "5 ended holders" → 통과 "2 ended holders", 이어받을 수 있는 보유자만 이름으로)를 넣었어요. verify 두 명령은 최종 트리에서 그대로 통과: `card_resume_pick::` 11/11, `launcher_resume_cli` 38/38(heavy slot). 카드 체크는 Actions run 49790211277(head 97de5ebdf92b) `runner=actions-linux result=PASS`, targets=188 `selection=card card_rule=2`, 영수증 `target/check-affected-97de5ebdf92b/summary.txt`.
- AC-10: met — `leader_route`, `lane_limit_resume_cli`, `source_manifest_facts`, `skill_generalization_scan`, `skill_references_scan` 63/63 통과.
- AC-11: met — `cli_success_terminal` 16/16, `card_wip_limit::stats::` 10/10 통과.
- AC-12: 여기에는 결과를 적지 않아요 — 제출하는 head의 카드 체크 결과는 카드 READY 노트에 적어요.

- 그 밖의 확인(`fdffe7b453` 코드): `clippy --all-targets -D warnings` exit 0. `moai card ci-check --os win`의 run 49078447775는 Windows `result=PASS`(card 테스트 바이너리와 card 라이브러리 테스트, 2641개 통과)이고 `flaky=1`이에요. 관계없는 테스트 `check_affected_selection_replay`가 한 번 시간 초과한 뒤 통과했어요. macOS head 결과는 `result=PASS`이고 거기서 `windows_clippy`는 not_run이에요.
- 가드 뮤턴트: 분류 뮤턴트 15개는 각각 지목한 테스트가 빨개졌고(exit 100) 되돌렸어요. 리더 글 테스트 5개는 글을 쓰기 전에 빨갰어요.

리뷰에서 볼 동작:

- lease가 살아 있는 동안에도 git이 랜딩을 증명하는 head의 `review` 카드는 리더가 `card finish`할 수 있어요(테스트로 확인). `card finish --help`에는 이 말이 없고, 이 변경 전부터 그래요.
- `fail`은 `review` 카드에만 해당해요. FAIL이 있는 `active` 카드는 `active_abandoned`이고, 후속 레인 경고에서 이 점이 중요해요.
- lease가 끝났어도 프로세스가 돌고 있으면 이어받기 상태는 `blocked`예요(안전한 쪽으로 틀려요).
- `--worktree` 없이 잡은 카드는 브랜치가 없어서 `blocked`예요.
