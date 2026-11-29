---
id: SPEC-20261129-batch-lands-specless-heads
title: "land-batch가 SPEC 없는 카드의 tier 0/1 head도 묶음에 넣어요"
status: draft
revision: 1
created: 2026-11-29
---

# land-batch가 SPEC 없는 카드의 tier 0/1 head도 묶음에 넣어요

## Interview

- none: 별도 사용자 인터뷰는 없었어요. 요구사항은 이 작업 카드의 본문·기준 세 개와 리더 배차(2026-11-29~30)가 정했어요. 승인 여부는 리더가 사용자에게 여쭤요.

## Intent

tier 0/1 카드는 SPEC 을 쓰지 않는데(`plan.md` Card branches), `moai card land-batch` 는 SPEC 없는 카드를 `no_spec` 으로 빼요. 이유는 join 커밋의 제목과 `Moai-Spec` 줄에 SPEC 이름이 필요해서예요. 그래서 그 카드는 `card land` 로 혼자 랜딩해야 하고, `card land` 는 tip 에서의 fast-forward 만 받아서 묶음이 이어지는 동안 계속 다시 머지하게 돼요(2026-11-29~30 에 같은 원인이 세 번 되풀이됐어요).

`SPEC-20261124-card-select-batch-land` 의 REQ-18("SPEC 없는 카드의 head 는 뺀다")을 tier 2 head 에만 남기고, 같은 SPEC 의 REQ-16(join 커밋 이름)은 SPEC 없는 head 의 이름 형식을 더해요. 그 SPEC 문서는 고치지 않아요.

## Non-goals

- 감사 verdict, self_verdict, lander_review, receipt, scan, docs, first-parent, tier floor 검사는 바꾸지 않아요. 묶음은 head 마다 지금과 같은 랜딩 검사를 불러요.
- `card land`(단독)와 `card land-sync` 는 바꾸지 않아요.
- 묶음의 크기, leader 확인, wide check, 나누기, tip 이동 처리는 그대로예요.
- 답의 키는 늘리지 않아요.

## Requirements

- REQ-1: When a batch pair names a card with no SPEC whose head changes no tier 2 floor path, the command shall join and land that head with the other heads of the batch. · failure: none — 판정할 수 없는 경우는 REQ-2 가 정해요.
- REQ-2: IF a card with no SPEC changes a tier 2 floor path or its floor cannot be read, THEN the command shall drop that head with the reason `no_spec: the card names no SPEC, so its join commit cannot name one`.
- REQ-3: The command shall name a join commit of a head with no SPEC `merge(next-flow): head <12 hex> into <branch>` with the `Moai-Session` and `Moai-Verified: none` trailers, no `Moai-Spec` trailer and no card number.
- REQ-4: The command shall keep every other refusal, drop reason, answer key, ledger event and the join message of a head with a SPEC unchanged.

## Acceptance

- AC-1 (REQ-1, REQ-3): SPEC 없는 tier 0/1 head 와 SPEC 있는 head 가 wide check 한 번으로 함께 랜딩되고, SPEC 없는 head 의 join 커밋 메시지가 REQ-3 의 형식이에요. 구현 전에 실패하는 것을 먼저 확인해요. verify: `cargo test --locked --offline --test card card_land_batch`
- AC-2 (REQ-2): tier 2 floor 경로를 바꾸는 SPEC 없는 head 는 지금과 같은 `no_spec` 문구로 빠지고 나머지 head 는 랜딩돼요. verify: `cargo test --locked --offline --test card card_land_batch`
- AC-3 (REQ-4): 랜딩 경계 characterization 테스트가 통과해요. 바뀌는 것은 SPEC 없는 픽스처 head 의 입력(floor 경로를 바꾸게 해서 `no_spec` 문구를 계속 고정)과 `land_batch_git_calls.txt` 의 floor 읽기 줄뿐이고, 기대 문구와 assert 는 줄이지 않아요. verify: `cargo test --locked --offline --test card card_land_boundary`
- AC-4 (REQ-1): `plan.md` 의 Card branches 안내가 새 동작을 말하고 그 문구를 고정한 테스트가 통과해요. verify: `cargo test --locked --offline --test sdd_guidance card_branch`

## Scope

- write: `src/card/land/batch.rs`
- write: `tests/card/card_land_batch_cli.rs`
- write: `tests/card/card_land_boundary_cli.rs`
- write: `tests/fixtures/land_boundary/**`
- write: `skills/moai/workflows/plan.md`
- write: `tests/sdd_guidance.rs`
- write: `.moai/specs/SPEC-20261129-batch-lands-specless-heads/spec.md`
- read-only: `src/card/land/check.rs`
- read-only: `src/card/land.rs`
- forbidden: `src/gate.rs`
- forbidden: `CLAUDE.md`

공유 파일 `skills/moai/references/source-manifest.json`(`plan.md` 의 해시)은 라인 리스로 써요.

## Plan

1. 여덟 번째 이후 묶음의 새 tip(랜딩 경계 `src/landcore` 포함)을 이 브랜치에 한 번 머지하고 `batch.rs` 와 characterization 테스트를 다시 읽어요.
2. AC-1·AC-2 의 실패하는 테스트를 먼저 커밋해요.
3. `attach_specs`: SPEC 없는 카드는 tip 을 읽어 `check::floor_tier(project, tip, head, 0)` 을 불러요(랜딩과 `bundle check` 가 쓰는 같은 규칙). 결과가 2 이거나 읽지 못하면 지금 문구로 빼고, 아니면 남겨요. `Item.spec` 은 `Option<String>` 이 되고 join 메시지와 trailer 가 REQ-3 을 따라요. 새 git 호출은 `src/landcore` 를 거쳐요.
4. 경계 characterization 의 픽스처 입력과 골든, `plan.md` 문장, `sdd_guidance` 문구, manifest 해시를 고쳐요.
5. 새 거절 판정 테스트의 guard 뮤턴트를 돌리고 카드 체크 후 READY 를 내요.

## Risks

- tier 2 인데 floor 경로를 바꾸지 않는 head(이 카드처럼 게이트 동작을 바꾸는 코드)는 SPEC 없이도 묶음에 들어갈 수 있어요. 지금도 `card land` 단독으로는 들어가요. D-3 에서 다뤄요.
- 쌓인 head(다른 head 의 커밋을 포함)는 floor 를 처음 tip 에서 재므로 더 넓게 보고 뺄 수 있어요. 안전한 쪽이에요.
- join 제목에 SPEC 이 없으면 그 랜딩을 SPEC 이름으로 찾을 수 없어요. head 12자리와 레저의 `landed` 이벤트로 찾아요.

## Docs

- `skills/moai/workflows/plan.md` 의 Card branches 2단계 문장.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 이 변경의 tier. 기본값: tier 2 로 보고 사용자 승인을 받아요. | floor 경로만 보면 1 이에요(`src/card/` 는 `gate::TIER2_PREFIXES` 에 없어요). 하지만 랜딩 명령의 거절 하나를 일부 head 에서 없애는 게이트 동작 변경이라 `plan.md` 의 "gates 를 바꾸면 tier 2" 에 걸려요. 반대 사실: 거절 이유는 커밋 이름뿐이고, head 마다 랜딩 검사는 그대로이며, 같은 head 는 이미 `card land` 단독으로 랜딩돼요. tier 판단은 리더가 해요 | 리더가 tier 1 로 정하면 승인 없이 구현해요 |
| D-2 | SPEC 없는 head 의 join 제목은 `merge(next-flow): head <12 hex> into <branch>` | 카드 번호는 커밋 메시지에 쓰지 않아요. `src` 에서 join 제목을 해석하는 곳은 없어요 | 제목 형식 한 줄과 테스트를 바꿔요 |
| D-3 | SPEC 없는 head 를 빼는 기준은 floor 경로만(기본값). 대안: verdict 가 말한 tier 가 2 여도 빼요(더 엄격, `card land` preflight 의 답에 tier 를 더해야 해요) | 카드 기준 2 가 "tier 2 바닥 경로"예요. 대안은 D-1 이 걱정하는 경우를 막아요 | 판정 함수 하나와 테스트를 바꿔요 |
