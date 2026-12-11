---
id: SPEC-20261211-land-batch-eight-heads
title: "Raise the land-batch head limit from 4 to 8"
status: draft
revision: 1
created: 2026-12-11
---

# Raise the land-batch head limit from 4 to 8

## Intent

랜딩 처리량을 높이려고 한 묶음의 head 상한을 4에서 8로 올려요(사용자 지시 2026-12-11 21:36 KST, 결정 로그 237). 묶음 검사(합친 트리의 delta 검사, 실패 head만 빼고 나머지 랜딩), 리뷰 판정·receipt 게이트, 전체 세트 주기는 바뀌지 않아요.

## Docs

`land-batch`는 `C-n=<head>` 쌍을 2개에서 8개까지 받고(예: `moai card land-batch C-n=<head> C-n=<head> ... --by leader`, 쌍마다 카드가 달라요), `land-queue`는 한 번에 8개씩 묶어요. 규칙 문서(CLAUDE.md, 랜딩·리더 워크플로)의 "2 to 4"가 "2 to 8"이 돼요. 이 상한은 배치 크기만 정해요.

## Requirements

- REQ-1: The `card land-batch` command shall accept 2 to 8 `C-n=<head>` pairs.
- REQ-2 (REQ-1): IF the pair count is below 2 or above 8, THEN the `card land-batch` command shall refuse the call with a message that names 2 to 8 and write nothing.
- REQ-3: The `card land-queue` command shall group the qualifying heads at most 8 to a batch.
- REQ-4: The rule documents (`CLAUDE.md`, `skills/moai/references/flows/landing-release.md`, `skills/moai/workflows/leader.md`) shall name the batch size as 2 to 8 audited heads.
- REQ-5: The `card land-batch` help text shall name the batch size as 2 to 8.

## Acceptance

- AC-1 (REQ-1, REQ-2): 8쌍은 받고 9쌍은 `give 2 to 8` 문구로 거절해 아무것도 쓰지 않음을 테스트가 보여요 · verify: `cargo nextest run --locked --offline --test card -E 'test(/^card_land_batch_cli::/)'`
- AC-2 (REQ-3): 큐가 8개씩 묶는 것을 단위 테스트와 CLI 테스트가 보여요 · verify: `cargo nextest run --locked --offline --lib queue::tests`
- AC-3 (REQ-4, REQ-5): CLAUDE.md·스킬 문서와 help 문구가 2 to 8이고 매니페스트 해시가 맞아요 · verify: `cargo nextest run --locked --offline --test product_cli --test leader_route`

## Scope

- write: `src/card/land/batch.rs`, `src/card/land/queue.rs`, `tests/card/card_land_queue_cli.rs`, `tests/leader_route.rs`, `CLAUDE.md`, `skills/moai/references/flows/landing-release.md`, `skills/moai/workflows/leader.md`, `skills/moai/references/source-manifest.json`, `src/ops/card.rs`

## Plan

1. `MAX_HEADS`를 8로 바꾸고 오류 문구와 doc 주석을 맞춘다.
2. `queue.rs`의 그룹 나누기 주석·사유 문구와 테스트를 8에 맞춘다.
3. 규칙 문서 세 곳과 매니페스트 해시를 같은 커밋에서 바꾼다.
4. 공유 파일 `src/ops/card.rs`의 help 문구는 `card line-lease`로만 바꾼다.
5. `cargo fmt --all` 후 `check affected --card`를 실행하고 SPEC Result를 채운다.

## Interview

- Q1: 랜딩 묶음 상한을 4에서 8로 올리는 이 SPEC을 승인할까요? → A: (리더가 사용자의 선택을 받아 USER-DECISION 노트로 알려 줘요)
