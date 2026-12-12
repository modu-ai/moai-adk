---
id: SPEC-20261210-early-card-gates
title: "card take and scope judge the range early: wide globs are refused, overlaps name the blocker, and a tier 2 floor path asks for the SPEC first"
status: approved
revision: 1
created: 2026-12-10
approval:
  by: user
  at: 2026-12-10
  basis: "사용자 선택(리더 채팅, 사용자 결정 202-2·위임 결정 131), 결정 로그 204행, 카드 노트 14275: 전부 기본값대로 승인, head 1bcf16e4bc08ab2e195f7ef9d2bcaa1f78671ccd"
  digest: sha256:ecfd5b506eb387bce79705d9d49c0fe3b03b5c34b35f47da986fb49247676f4b
---

# card take and scope judge the range early: wide globs are refused, overlaps name the blocker, and a tier 2 floor path asks for the SPEC first

## Intent

오늘 두 가지가 같은 자리에서 시간을 잃었어요. ① 세 레인(hannah C-943 노트 14195, eve C-949 노트 14250, lydia C-893 노트 14264)이 테스트 파일 하나를 쓰려다 뒤로 미룬 카드(C-920·C-921·C-923)의 `tests/*.rs` 넓은 글롭 예약에 막혀 리더에게 범위를 요청하고 기다렸어요(오늘 card.scope 이벤트 225건). ② C-948이 구현 커밋 4개와 수신증을 만든 뒤에야 submit 게이트가 tier 2 바닥 경로를 가리키며 SPEC을 요구했어요(카드 노트 14266) — take 때 알았다면 구현 순서가 달라졌어요. 사용자 질문(2026-12-10 17:5x KST, "카드 로직이 병목인가")에서 온 카드예요.

## Docs

카드를 잡는 사람에게: 넓은 글롭은 처음부터 거절되고 구체 경로를 쓰라고 안내돼요. 범위가 다른 카드와 겹치면 거절 글에 그 카드와 보유자가 바로 보여요. 범위에 tier 2 바닥 경로(권한·삭제·게이트·HOME 등 `gate::on_floor`)가 있으면 SPEC이 없는 한 take가 바로 알려줘요 — submit 때 처음 아는 일이 없어요.

## Non-goals

- 이미 열린 카드의 넓은 범위는 바뀌지 않아요 — 데이터 변경 없이 경고만 남겨요(기준 3).
- 이미 잡힌 범위를 줄이는 자동 동작과 게이트·권한 완화는 없어요(카드 본문의 금지).
- 랜딩 게이트(submit의 tier 판정)는 바뀌지 않아요 — take·scope가 같은 판정을 미리 보여줄 뿐이에요.

## Requirements

- REQ-1: `card take`, `card scope`, `card add` shall refuse a scope entry whose glob expands past the entry limit (20 files), naming the limit and asking for concrete paths instead.
- REQ-2: The range-conflict refusal of `card take` and `card scope` shall name the blocking card and its holder session, so the asker reaches the holder without the leader's lookup · failure: none — today's refusal names neither, which is the gap
- REQ-3: An already-open card whose reserved scope holds a wide glob shall stay as it is, with a warning in the take·scope answer and no data change
- REQ-4: `card take` and `card scope` (widening included) shall judge the tier of the scope paths the way `gate::on_floor` does · failure: a tier 2 floor path without an approved SPEC is refused with the paths named — never discovered at submit
- REQ-5: The widening branch of `card scope` shall apply the same overlap and floor judgments as `card take`, with the same refusal wording

## Acceptance

- AC-1 (REQ-1): RED→GREEN — `tests/*.rs` 같은 넓은 글롭 scope의 take·scope·add가 거절되고 거절 글이 상한과 구체 경로 안내를 적어요 · verify: `cargo nextest run --locked --offline --test card take_scope::`
- AC-2 (REQ-2): RED→GREEN — 범위 충돌 거절 글에 막는 카드 번호와 보유자 세션이 보여요 · verify: `cargo nextest run --locked --offline --test card card_overlap_cli::`
- AC-3 (REQ-3): 열린 카드의 넓은 범위가 경고만 남기고 유지돼요 · verify: `cargo nextest run --locked --offline --test card`
- AC-4 (REQ-4): RED→GREEN — tier 2 바닥 경로가 scope에 있고 승인된 SPEC이 없으면 take·scope가 거절하고 경로를 적어요 · verify: `cargo nextest run --locked --offline --test card`
- AC-5 (REQ-5): 넓히기가 같은 규칙을 써요(overlap·floor) · verify: `cargo nextest run --locked --offline --test card`

## Scope

- write: `.moai/specs/SPEC-20261210-early-card-gates/spec.md`, `src/card/take_scope.rs`, `src/card/dispatch.rs`, `src/card/work.rs`, `src/ledger/reservation.rs`, `tests/card/card_take_scope_cli.rs`, `tests/card/card_overlap_cli.rs`, `tests/card/card_scope_widen_cli.rs`
- read_only: `src/gate.rs`, `src/card/mod.rs`, `src/ledger/open.rs`
- forbidden: `src/hook*`, `src/program.rs`, `src/audit_clone.rs`, `src/card/cleanup.rs`, `src/update.rs`

## Plan

1. 판정 로직은 `src/card/take_scope.rs`에 둔다(글롭 펼치기·상한·floor 판정 헬퍼) — `dispatch.rs`는 호출 한 줄 수준만 바꿔 C-897(solomon, worktree 인자 정규화 한 자리)과의 합치기 충돌을 작게 유지해요.
2. `src/ledger/reservation.rs`는 넓히기 판정(reservation 쪽 조회)만 — C-953(gideon)이 해제 쪽을 바꾸니 그 함수는 건드리지 않아요.
3. 테스트는 `tests/card/`의 기존 스위트에 RED 먼저, `src/gate.rs`의 판정은 read_only로 재사용해요.

## Risks

- take 거절이 새로 생겨 넓은 범위를 쓰던 기존 습관이 막혀요 — 거절 글이 구체 경로 안내로 바로 풀리게 하는 것이 절반이에요.
- `reservation.rs`는 공유 파일 겹침(C-953 gideon)이 있어요 — 조회 함수만 쓰고 해제·renew 쪽은 건드리지 않아요.

## Interview

- none: 모든 기본값은 리더 디스패치(C-962, 2026-12-10)와 사용자 결정 202-2가 정했어요 — take·scope에서 tier·overlap·글롭을 판정하고 열린 카드는 그대로 둬요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 글롭 펼치기가 상한(20 파일)을 넘으면 take·scope·add가 거절하고 구체 경로를 안내해요 | 리더 디스패치(기준 1); 세 레인의 병목이 같은 원인이었어요 | 상한을 올려요 |
| D-2 | 충돌 거절 글에 막는 카드 번호·보유자 세션을 보여요 | 리더 디스패치(기준 2); later.md overlaps 줄의 해결 | 옛 문구로 되돌려요 |
| D-3 | tier 판정은 `gate::on_floor`를 재사용해 take·scope에서 하고, 바닥 경로 + SPEC 없음은 거절해요 | 리더 디스패치(기준 4, 결정 202-2); C-948이 submit 때 처음 알았어요 | take에서 알림만으로 바꿔요 |
| D-4 | 넓히기도 take와 같은 규칙으로 overlap·floor를 판정해요 | 리더 디스패치(기준 5) | take만 판정해요 |
