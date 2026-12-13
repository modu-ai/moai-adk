---
id: SPEC-20261210-landed-reservations
title: "랜딩된 카드가 예약을 쥐지 않아요: 랜딩 시 해제와 레인 경고 정리"
status: approved
revision: 1
created: 2026-12-10
approval:
  by: user
  at: 2026-12-10
  basis: "사용자 결정 202-1(랜딩이 예약을 해제)과 결정 131의 위임으로 리더가 추천(기본값, 선택지 1)대로 승인했어요: USER-DECISION 노트 14288, 결정 로그 205행. 대상 SPEC-20261210-landed-reservations revision 1, head a2b5226854870ae950259ab2f8937f82c97693a7. 리더가 이 digest를 moai spec show로 직접 읽었고 레인 agent-gideon이 같은 값을 다시 읽어 옮겨 적었어요."
  digest: "sha256:d332db7a3582bad6e08fac0367d3b8779b2cf2c0a7c4ba7d86707ce43074ddc7"
---

# 랜딩된 카드가 예약을 쥐지 않아요: 랜딩 시 해제와 레인 경고 정리

## Intent

오늘 리더가 잰 것(2026-12-10 14:2x KST): review 카드 32장 중 23장이 랜딩된 채로 `held` 예약을 쥐고 있어요 — 랜딩 뒤 남은 것은 CI·릴리스 실측 같은 확인 기준뿐인데, 예약이 살아 있어 `take`·`scope`·`check`가 그 경로에서 겹침으로 막혀요(오늘 lydia는 C-897 예약에, hannah·eve는 `tests/*.rs` 예약에 막혔어요). 레인 시작 화면도 끝난 보유자의 카드 14장을 이어받을 후보로 세는데, 그중 12장은 PASS head가 이미 통합 팁 안에 있어(`git merge-base --is-ancestor`, `target/leader/finish-landed.log`) 이어서 할 일이 없어요(`src/card/resume_pick.rs`의 `scan`은 랜딩 여부를 보지 않아요).

사용자 결정 202-1(2026-12-10): 머리가 통합 브랜치에 랜딩되면 그 카드의 예약과 쓰기 범위를 풀어요. 확인 기준만 남은 카드는 "랜딩됨·확인 대기"로만 남아 다른 카드를 막지 않고, 확인 기준이 met이 되면 닫히고 FAIL이면 새 카드나 reopen으로 이어져요. 이 SPEC은 그 규칙을 레저에 넣어요 — 해제 기계는 이미 있어요(`src/ledger/reservation.rs`의 `release`, `status: released`), 오늘은 review 상태의 release를 거절할 뿐이에요(`reservation.rs:218`의 "the caller is the holder, but the card is `review`").

## Docs

레인을 띄우는 사람: 랜딩이 끝난 카드가 더는 "ended holders hold cards here" 경고에 나오지 않아요 — 남은 이어받을 후보만 세어 보여줘요. 리더: `card list`에 "랜딩됨, 기준 남음" 묶음이 보이고, 한 명령으로 랜딩된 채 예약을 쥔 카드들의 예약을 한 번에 풀어요. 카드를 랜딩하는 리더: 랜딩이 예약을 푸는 것이 기본이 돼요 — 확인 기준이 남으면 카드는 예약 없이 열려 있고, `card finish --head`가 기준을 다시 재어 닫거나 FAIL을 남겨요.

## Non-goals

- 소유 기록이 있는 정상 갈래의 예약 규칙(take·renew·handoff·fence)은 바뀌지 않아요.
- 랜딩되지 않은 review 카드의 예약은 건드리지 않아요 — C-886(PASS, 미랜딩)·C-757(리뷰 기록 없음) 같은 카드는 오늘과 같아요.
- 23장의 기존 카드에 스키마 이행은 없어요 — 기록이 이미 랜딩을 말하므로 리더의 한 명령이 그대로 적용해요(REQ-7).
- 확인 기준의 자동 측정은 없어요 — `card finish --head`가 오늘처럼 재며, CI 실측 기준은 사람이 기록해요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the launcher's resume scan reads a card whose ledger row carries a landed record (the `card.landed` event, or the card's `roles.lander` set), that card shall not qualify as a resume candidate · failure: none — the scan reads only.
- REQ-2 (REQ-1): IF no candidate qualifies, THEN the launcher shall plan a fresh name without the ended-holders notice and, when candidates remain, count and list only the qualifying cards in the notice · failure: none — the notice is stderr text.
- REQ-3: The leader-facing card listing shall show the cards that are landed and still carry open criteria as one named group (the card, its landed head and its open-criteria count), without adding them to the resume warning · failure: none — display only.
- REQ-4: When `card land` lands a head, the command shall release that card's reservation by the existing release rules (`status: released`, the worktree and branch handed over), so another card's take, scope or check no longer collides with the released paths · failure: none — the release is the outcome.
- REQ-5 (REQ-4): IF a card released at landing still carries open criteria, THEN the card shall stay open in `review` with its criteria and history intact and no held reservation · failure: none — the ledger keeps the record.
- REQ-6 (REQ-5): IF a verification criterion of such a card is later measured met by `card finish --head`, THEN the card shall close without a held reservation.
- REQ-7 (REQ-6): IF the measurement of such a criterion fails instead, THEN the outcome shall be recorded as a reopen or a new card, without holding a reservation.
- REQ-8: The ledger shall give the leader one command that releases the held reservations of every review-state card carrying a landed record and refuses a card without one.

## Acceptance

- AC-1 (REQ-1, REQ-2): a landed review card disappears from the resume scan and the notice counts only the remaining candidates · verify: `cargo nextest run --locked --offline --test launcher_resume_cli`
- AC-2 (REQ-3): the leader listing shows the landed-unfinished group · verify: `cargo nextest run --locked --offline --test launcher_resume_cli`
- AC-3 (REQ-4, REQ-5): a landing in a temporary ledger releases the card's reservation and leaves the card open with its criteria · verify: `cargo nextest run --locked --offline --test prop_reservation`
- AC-4 (REQ-6, REQ-7): a later `card finish --head` on a released card closes it, and a failed measurement records the reopen · verify: `cargo nextest run --locked --offline --test reservation_repair_cli`
- AC-5 (REQ-8): the one-shot command releases every landed review card's reservation and refuses unlanded ones · verify: `cargo nextest run --locked --offline --test reservation_repair_cli`

## Scope

- write: `.moai/specs/SPEC-20261210-landed-reservations/`, `src/card/resume_pick.rs`, `src/ledger/reservation.rs`, `src/ledger/workflow.rs`, `src/card/finish.rs`, `src/card/land.rs`, `tests/launcher_resume_cli.rs`, `tests/prop_reservation.rs`, `tests/reservation_repair_cli.rs`
- write via `card line-lease`: `src/ops/card.rs` (the leader-facing group wiring in `card list`, one lease per edit)
- read-only: `src/ledger/close.rs`, `src/card/partial.rs` (the finish measurement), `tests/card/*` (the existing landing pins), `src/gate.rs`
- forbidden: the proven reservation rules for unlanded cards, a schema migration for the existing rows, any change to `src/hook*`, any gate weakening

## Plan

1. SPEC approval first; no code before the leader records the digest.
2. `src/card/resume_pick.rs`: the scan's candidate query gains the landed exclusion (the `card.landed` event existence or `roles.lander`, in SQL), and the notice counts only the survivors; RED first in `tests/launcher_resume_cli.rs`.
3. `src/ledger/reservation.rs` + `src/card/land.rs`: the review-state release path opens for the landing caller only (`card land`'s success), releasing the reservation by the existing rules; RED in `tests/prop_reservation.rs` (a temporary ledger).
4. `src/card/finish.rs`: the released card's later close and the failed-measurement record; RED in `tests/reservation_repair_cli.rs`.
5. The leader one-shot command (the landed review cards' release) in the ledger command layer, wired in `src/ops/card.rs` through a line-lease.
6. `cargo fmt --all` → `env -u CLAUDE_CODE_SESSION_ID moai check affected --card <base>..<head>` bare when the v4 queue is clear (decision 182) → SPEC Result → `card submit`.

## Interview

- none: 대상과 방식은 리더 디스패치와 사용자 결정 202-1이 정했어요 — 해제 기계(`release`, `status: released`)와 랜딩 기록(`card.landed` 이벤트·`roles.lander`)은 이미 있고, 열린 선택(스캔 필터를 이벤트로 할지 git 조상 판정으로 할지)은 가장 싼 이벤트 판독으로 D-1에 두며, 승인 질문은 카드 노트(LANE-BLOCKED kind=decision)로 리더에게 전달돼요.

## Risks

- 랜딩 시 해제가 submit·review 흐름과 얽혀요: submit은 경로를 돌려주지만 예약 행을 held로 두고, release는 review 상태의 release를 오늘 거절해요 — 랜딩 성공 경로에서만 열리고(디스패치한 holder), `card review`·`card submit`의 기존 거절 텍스트 테스트가 온전히 남는지 확인해요.
- 한 명령의 대량 해제(23장)는 장부에 여러 쓰기예요 — 카드별로 하나의 이벤트, 부분 실패는 그 카드만 멈추고 나머지를 계속하며 답에 이름대요.
- 스캔 필터가 랜딩을 판독하는 비용: SQL EXISTS 한 번으로 충분해요 — git 조상 판정을 스캔에 넣지 않는 것이 D-1이에요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 랜딩 판정은 레저 안에서만: `card.landed` 이벤트 존재 또는 `roles.lander` 설정 | 스캔이 읽기 전용으로 남고 git 호출이 필요 없어요; PASS head의 조상 판정은 리더가 측정할 때 쓰는 도구 몫 | 개정으로 git 판정을 더함 |
| D-2 | 랜딩 시 해제는 `card land` 성공 경로에서만 열리고, 명시적 release 명령은 그대로 review release를 거절해요 | 기준 4가 정한 지점은 랜딩 하나예요; 다른 길의 해제는 오늘 규칙 유지 | 개정으로 넓힘 |
| D-3 | 기준 6은 리더의 한 명령(옵션 B)으로 충족 — 기존 행의 무이행은 없어요 | 카드 본문이 둘 중 하나를 허용하고, 한 명령이 되돌리기 쉬운 증거(카드별 이벤트)를 남겨요 | 개정으로 자동 규칙으로 전환 |
| D-4 | "랜딩됨·확인 대기" 묶음은 `card list` 출력의 새 그룹이고, `src/ops/card.rs`는 line-lease로 짧게 써요 | 리더가 읽는 명령이라는 카드 기준 3; 공유 파일 규칙 | 개정으로 별도 명령으로 분리 |

## Result

2026-12-10~11, 이 워크트리(`.claude/worktrees/c953-landed-releases`, 브랜치 `task/landed-releases-20261210`)에서 측정했어요. 슬라이스: SPEC 초안 `a2b5226854` → 승인 전사 `56b50f4bb5` → 스캔 필터 `5241570233`(진짜 RED 관측 — 랜딩된 카드가 resume되고 공지가 2를 셈) → 랜딩 해제 `34e52cc7f9` → finish/reopen 핀 `d37129edb0` → 리더 명령+묶음 `1540e41581`+`6dc40ca702`(ops/card.rs는 line-lease 창 안에서 편집·커밋) → 테스트 `d8a6845134` → fmt `39688a4a90`+`4d737734fe` → lint `d0a8f6c82b` → **판정-hold 조건** `3323c7104e`.

- REQ-1·2(스캔 필터): `scan`의 후보 질의에 `NOT EXISTS (… kind = 'card.landed')` 한 절 — 랜딩 기록 있는 카드는 이어받을 후보에서 빠지고 공지는 남은 후보만 세어요. 진짜 RED 관측: 수정 전 랜딩된 C-1이 resume되고 공지가 2를 셌어요(target/c953/red-run3.txt).
- REQ-3(리더 묶음): `card list --landed-unfinished`가 `landed_awaiting` 배열(카드·landed head·열린 기준 수)을 보여요 — `landed_awaiting`은 workflow.rs의 `landed_awaiting` 판독(이벤트 기반, D-1)이에요.
- REQ-4·5(랜딩 해제): `reservation::release_at_landing`(랜딩 자체가 권한 — 홀더 울타리·리스 검사 없음, 상태 전환 없음, not-held면 None)과 land.rs 성공 경로의 호출 한 자리(리더 지시대로 좁힘). **결정 보강(노트 14407, 선택지 1)**: 판정이 hold-open한 기준이 남으면(`held_open` 비어 있지 않으면) 예약을 유지해요 — 레인의 작업이 남은 카드를 풀면 레인의 기준 표시가 울타리에 걸리는 것을 check affected가 잡아 리더 결정으로 조건을 더했어요.
- REQ-6·7(마감·기록): 닫힘은 finish의 기존 경로(예약 해제 포함)가 처리하고, **해제된 카드의 마감**을 위해 `done()`에 released-reservation 경로를 더했어요 — 예약이 `released`이고 세대가 최신이면 홀더 울타리 없이 닫아요(REQ-6). FAIL의 기록은 기존 reopen·새 카드 명령으로 남아요(REQ-7 — reopen은 홀더 리스를 요구하므로 해제된 카드의 FAIL은 새 카드 경로가 맞아요).
- REQ-8(단일 명령): `card release-landed --by leader`(leader 단어 검사, 단일 트랜잭션 대량 해제, 랜딩 기록 없는 카드는 거절·무변경) — 기존 23장이 마이그레이션 없이 이 명령 한 번으로 풀려요.
- 기준 1·2: `launcher_resume_cli` 31/31(target/c953/green-run3.txt) · 기준 3: `the_leader_listing_shows_the_landed_unfinished_group` · 기준 4·5: `prop_reservation`의 두 테스트 + `reservation_repair_cli`의 두 테스트(마감·새 카드) · 기준 6: `release_landed_releases_only_the_landed_review_cards`.

측정한 검증(명령과 결과 그대로):

1. `cargo nextest run --locked --offline --test launcher_resume_cli` → `Summary [3.4s] 31 tests run: 31 passed` exit 0 (target/c953/green-run3.txt)
2. `cargo nextest run --locked --offline --test prop_reservation --test reservation_repair_cli --test launcher_resume_cli` → `Summary [8.1s] 52 tests run: 52 passed` exit 0 (target/c953/targets-run.txt)
3. `cargo clippy --locked --offline --all-targets -- -D warnings` → exit 0 (target/c953/clippy2.txt, needless_borrow 한 건 수정 커밋 `d0a8f6c82b` 뒤)
4. `cargo fmt --all -- --check` → exit 0
5. `env -u CLAUDE_CODE_SESSION_ID moai check affected --card 11fa6e813e…..3323c7104e…` → `result=PASS`, targets=174, 모든 단계 exit 0 (target/c953/check-card4b.txt) — 결정 182 조건(대기열에 v4 카드 검사 없음) 충족 시 실행했어요

not_run: Linux·Windows 실측(첫 릴리스 실행), 실제 23장 해제의 운영 실행(리더가 명령을 돌릴 때).
