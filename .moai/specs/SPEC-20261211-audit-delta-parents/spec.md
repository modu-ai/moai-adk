---
id: SPEC-20261211-audit-delta-parents
title: "audit-delta가 card land의 조인 부모 순서(팁이 첫 부모)도 받아들여요"
status: approved
approval: {by: user, at: 2026-12-11, basis: "USER-DECISION C-929 — 리더가 사용자의 직접 선택(결정 로그 209, USER-DECISION 노트 14405)으로 승인, moai spec show의 digest를 직접 읽어 확인", digest: "sha256:5ae5c784bd27fd2851625e0bda01cc4e6800394c5ea8622d542d1a9f4fc1b5ff"}
revision: 1
created: 2026-12-11
parent: null
---

# audit-delta가 card land의 조인 부모 순서(팁이 첫 부모)도 받아들여요

## Intent

`moai audit-delta`는 후보 머지의 부모가 정확히 `[pass_head, tip]` 순서일 때만 통과해요(`src/audit_delta.rs`의 `inspect_scratch`). 그런데 `moai card land`가 만드는 조인 커밋은 첫 부모가 팁이고 둘째 부모가 통과 head예요(`src/card/land.rs` — 팁 먼저의 비교-교환 랜딩). 두 도구를 같은 머지 커밋으로 통과시킬 수 없어서(실측: exit 1, `parent_mismatch: head parents are not exactly [pass_head, tip] in that order`) 리뷰 게이트가 걸려요. 이 SPEC은 두 순서를 모두 받아들이도록 고쳐요 — 부모 집합이 {tip, pass_head}이기만 하면 비교 자체는 순서와 무관하기 때문이에요. 도움말은 `card land`의 순서(팁이 첫 부모)를 정본으로 적어요.

## Docs

audit-delta 사용자: 이제 `card land`가 만든 조인 커밋도 그대로 비교해요. 도움말이 기대하는 부모 순서 두 가지와 정본(팁이 첫 부모)을 알려줘요. 리뷰어: 머지 부모 순서는 더 이상 감사 증거의 자격 조건이 아니에요 — 부모 집합이 맞는지와 리플레이 결과만이 증거예요.

## Non-goals

- 리플레이 비교 로직(트리 비교·재현)은 한 줄도 바꾸지 않는다.
- 수신증·판정 형식은 바꾸지 않는다.
- `card land`의 조인 순서(첫 부모 = 팁)는 바꾸지 않는다.
- 부모가 {tip, pass_head} 외의 조합인 거절(NotMerge·Octopus·ParentMismatch)은 오늘 그대로 유지한다.

## Requirements

- REQ-1: When the candidate head is a two-parent merge whose parents are the tip and the pass head in either order, the command shall pass the parent check and report the replay comparison. · failure: none — the check is the outcome.
- REQ-2: When the head is a non-merge, an octopus, or a two-parent commit whose parents are not exactly the tip and the pass head, the command shall refuse with the same codes it uses today. · failure: none — the refusal is the outcome.
- REQ-3: The `audit-delta` help shall name the two accepted parent orders and say which order `card land` builds. · failure: none — the help is the outcome.

## Acceptance

- AC-1 (REQ-1): `card land`의 순서(첫 부모 팁)로 만든 머지가 부모 검사를 통과해요 · verify: `cargo test --locked --offline --test audit_delta_cli`
- AC-2 (REQ-1): 기존 순서(첫 부모 pass_head)도 계속 통과해요 · verify: `cargo test --locked --offline --test audit_delta_cli`
- AC-3 (REQ-2): 비머지·옥토푸스·엉뚱한 부모 조합은 오늘의 코드로 거절돼요 · verify: `cargo test --locked --offline --test audit_delta_cli`
- AC-4 (REQ-3): 도움말이 두 순서와 정본을 이름대요 · verify: `manual: moai audit-delta --help의 diff가 두 순서와 card land의 순서를 보인다`

## Scope

- write: `src/audit_delta.rs`(부모 검사), `src/ops/audit_delta.rs`(도움말 — 공유 파일 여부 확인 후 필요하면 `card line-lease`), `tests/audit_delta_cli.rs`(재고정과 새 테스트), `.moai/specs/SPEC-20261211-audit-delta-parents/`
- read-only: `src/card/land.rs`(조인 순서의 근거), `src/ops/card.rs`
- forbidden: 리플레이 로직 변경, 수신증·판정 형식 변경, `card land` 조인 순서 변경, 테스트 skip·게이트 완화

## Plan

1. SPEC 커밋(이 파일) → 승인 요청(digest) → 승인 대기. 승인 전 구현 커밋 없음.
2. `src/audit_delta.rs`: 2-parent 분기가 {tip, pass_head} 집합을 검사하게 바꾸고(두 순서 모두 통과), 그 외 조합의 거절 코드는 유지.
3. `src/ops/audit_delta.rs`: 도움말 문서 주석에 두 순서와 정본을 적음(공유 파일이면 line-lease).
4. `tests/audit_delta_cli.rs`: 뒤집힌 순서 핀을 양쪽 순서 통과로 재고정하고, card land 순서·엉뚱한 부모 조합 테스트를 더함.
5. `cargo fmt --all` → `moai check affected` 맨 채로 → SPEC Result → `card submit`.

## Risks

- 두 순서를 모두 받아들이면 부모 순서로 무언가를 구분하던 소비자가 있을 수 있어요: 부모 순서는 리플레이 비교에 쓰이지 않는지 소스로 확인했어요(`inspect_scratch`의 비교는 트리만 봐요).
- 뒤집힌 순서 핀(`reversed_actual_parents_are_preserved_and_refused_without_replay`)은 이 SPEC이 의미를 바꾸는 자리라 재고정이 필수예요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 두 순서를 모두 받아들이고, `card land`의 순서(팁이 첫 부모)를 정본으로 도움말에 적는다 | 두 도구가 같은 머지를 서로 다른 면에서 만들고, 비교는 부모 순서와 무관 | 한 순서만 받으려면 다른 도구의 호출을 바꿔야 하고 게이트가 다시 걸려요 |

## Interview

- Q1: 반대 순서([pass_head, tip])도 계속 받아들일 것인가? → A: 받는다(D-1) — 기존 소비자가 있을 수 있고 비교는 순서와 무관이라 받아들이는 쪽이 게이트를 좁히지 않아요. 승인은 위임 결정 131이 아니라 사용자의 직접 선택이었어요("승인 (Recommended)", 결정 로그 209; USER-DECISION C-929 노트 14405, digest sha256:5ae5c784…를 리더가 직접 읽어 확인).

## Result

2026-12-11, 이 워크트리(`.claude/worktrees/c929-audit-delta-parents`, 브랜치 `spec/audit-delta-parents-20261211`, head 6dda2e0c92fd4caed7a3759de2218a3ce005486b — `git rev-parse HEAD`로 직접 읽어 적었어요)에서 측정했어요. `src/audit_delta.rs`의 2-parent 검사가 {tip, pass_head} 집합만 검사해 두 순서를 모두 받아들여요 — card land의 조인(첫 부모 팁)도, 기존 순서도 통과하고(REQ-1), ParentMismatch 코드·메시지는 그대로로 엉뚱한 조합만 거절해요(REQ-2). `@cc:careful` 주석이 D-1과 card land 조인 순서 근거를 못박아요. `src/ops/audit_delta.rs`의 도움말 문서 주석이 두 순서와 정본(팁이 첫 부모)을 이름대요(REQ-3). 리플레이 비교·수신증·판정 형식은 불변이에요.

테스트: `tests/audit_delta_cli.rs`의 뒤집힌 순서 핀을 재고정(reversed_actual_parents_are_preserved_and_accepted_without_refusal — 부모 보존 단언 유지), card land 순서 신설(card_land_join_order_tip_first_pass_head_second_passes_the_parent_check), 엉뚱한 부모 양쪽 슬롯 핀 신설(one_matching_parent_and_a_stranger_are_still_refused_as_parent_mismatch), 기존 not-merge·octopus 핀은 무수정 통과했어요.

측정한 검증(명령과 결과 그대로):

1. `cargo nextest run --locked --offline --test audit_delta_cli` → `Summary: 15 tests run: 15 passed, 0 skipped`, exit 0 (heavy slot, 최종 트리; clippy 수정 후 재실행)
2. `cargo clippy --offline --locked --all-targets -- -D warnings` → exit 0 (첫 실행은 nonminimal_bool 거절로 exit 101 — clippy 제안대로 불린 그룹화로 고친 뒤 통과)
3. `cargo fmt --all` → 변경 없음
4. TDD red 증거: 테스트만 선적용 시 재고정 핀 둘이 구 코드에서 FAILED(exit 100) — "audit-delta must compute pure_merge" 단언이 옛 거절을 잡아요

- AC-1: met — card land 순서 통과(신설 테스트)
- AC-2: met — 기존 순서 계속 통과(재고정 핀)
- AC-3: met — not-merge·octopus·엉뚱한 부모 거절 유지(기존·신설 핀)
- AC-4: met — 도움말 diff(`src/ops/audit_delta.rs:9-11`의 세 줄이 두 순서와 정본을 이름대요)

남는 것(비차단, 후속 후보): ParentMismatch 메시지가 여전히 "…in that order"라 오늘의 두 순서 허용과 어울리지 않는 문구 정밀도 — 수신증·판정 형식 불변(SPEC Non-goals)이라 이 카드에서 고치지 않아요.

승인 경위: 승인은 위임 결정 131이 아니라 사용자의 직접 선택이었어요("승인 (Recommended)", 결정 로그 209; USER-DECISION 노트 14405, sha256:5ae5c784…를 리더가 직접 읽어 확인) — 승인 전 구현 커밋은 없어요(SPEC 커밋 뒤 첫 구현 커밋).

범위 확장: SPEC 경로와 `src/ops/audit_delta.rs`(도움말 — 카드 범위 밖에서 확장, rev 7)이 스코프 확장으로 들어왔어요.
