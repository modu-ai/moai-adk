---
id: SPEC-20261215-check-selection-floor
title: "the tier 2 floor names the files that decide what check affected runs and how it judges"
status: approved
revision: 1
created: 2026-12-15
approval: {by: user, at: 2026-12-15, basis: "사용자 결정(리더 채팅 6개 접두사 승인, 2026-12-15 11:35 KST; 리더 USER-DECISION 노트 15344, 결정 로그 346행)", digest: "sha256:a80a504d4482333e04251a5fc2659a458d33b955079ff281fd8ec2066c3a4a52"}
---

# the tier 2 floor names the files that decide what check affected runs and how it judges

## Intent

`moai check affected`는 카드 체크와 랜딩 검사가 무엇을 돌리고 어떻게 판정할지 정해요. 그 코드가 tier 2 바닥에 없어서, 검사를 좁히거나 실패를 통과로 바꾸는 변경이 tier 1로 읽혀 리뷰 없이 랜딩될 수 있어요. 랜딩 게이트(`.github/workflows/land-gate.yml`)는 조인에서 빌드한 moai로 검사하므로, 그런 head는 자기 게이트 검사까지 바꿔요. 이 SPEC은 그 파일들을 바닥에 더해요. 더하기만 하고 어떤 항목도 빼거나 좁히지 않아요.

## Docs

리뷰 계약(`skills/moai/references/audit.md`)의 "Audit tiers" tier 2 목록이 접두사 6개만큼 길어져요. 레인과 리뷰어에게 달라지는 점은 하나예요: 이 경로를 바꾸는 head는 tier 2라서 승인된 SPEC과 다른 세션의 리뷰가 필요해요.

## Non-goals

- 랜딩 게이트가 어떤 moai를 빌드하는지는 바꾸지 않아요(D-3).
- `tests/areas.toml`, `src/check_fix.rs`, `src/check_tree.rs`는 바닥에 올리지 않아요(D-2).
- 기존 항목, `FLOOR_OUTSIDE`, 게이트 동작은 바꾸지 않아요.

## Requirements

- REQ-1: When the gate judges a changed path that starts with one of the six prefixes of D-1, the floor shall be tier 2 for that path whatever tier the body or the READY note states · failure: none — a prefix lookup in a constant table
- REQ-2: The floor table `FLOOR_CLASSES` shall name each of those six prefixes once, with the class Gates.
- REQ-3: When `moai bundle check`, the landing floor or `audit-gate` judges a head that changes a file under one of those prefixes, its answer shall be tier 2 · failure: none — they read the one floor table
- REQ-4: The "Audit tiers" list of the audit contract shall name every prefix of `TIER2_PREFIXES` exactly as the code does.
- REQ-5: The floor shall keep every entry it held before this change with the class it had.
- REQ-6: The audit contract shall stay at most 8192 bytes.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-5): a file under each of the six prefixes is tier 2 and on the floor, the table holds each once with the class Gates, and `src/check_fix.rs`, `src/check_tree.rs` and `tests/areas.toml` stay below tier 2 · verify: `cargo test --locked --offline --test card check_selection_floor`
- AC-2 (REQ-3): a head that changes one file under each new prefix is judged tier 2 by `bundle check`, the landing floor and `audit-gate` · verify: `cargo test --locked --offline --test gate_registry_tier check_selection`
- AC-3 (REQ-4, REQ-6): the contract's list and `TIER2_PREFIXES` agree and the file is at most 8192 bytes · verify: `cargo test --locked --offline --test next_flow_skill_scan refs_audit`

## Scope

- write: `src/gate.rs`, `skills/moai/references/audit.md`, `skills/moai/references/source-manifest.json` (the sha256 line of audit.md, through `card line-lease`), `tests/card/card_check_selection_floor.rs` (new), `tests/card/main.rs` (its module line), `tests/gate_registry_tier.rs`, and the tests that use a path under a new prefix as an ordinary example (named in the READY note; only the example path moves)
- read-only: `src/check_affected.rs`, `src/check_affected/`, `src/check_flaky.rs`, `src/check_fast.rs`, `src/repo_scans.rs`, `src/ops/check.rs`, `.config/nextest.toml`, `.github/workflows/land-gate.yml`
- forbidden: removing, narrowing or renaming an existing floor entry, raising the size limit of the audit contract, any change of a gate's behaviour

## Plan

1. Write the two tests first and see them fail (RED).
2. Add the six entries to `FLOOR_CLASSES` in `src/gate.rs`.
3. Add the same prefixes to the tier 2 list of the audit contract, shorten wording no test pins until it is at most 8192 bytes (8155 today), and update the manifest line.
4. Run the targets of AC-1 to AC-3, then `cargo fmt --all` and `check affected --card`.

## Risks

- `src/check_affected.rs`는 2026-11-15 뒤로 커밋 100개가 바꾼 파일이에요. 이제 그런 변경은 모두 승인된 SPEC과 리뷰가 필요해요. 카드가 요구한 비용이에요.
- 감사 계약은 37바이트만 남아 있고 항목 6개는 약 125바이트예요. 고정 안 된 문장을 줄여도 안 되면 레인은 멈추고 결정 노트를 남겨요(목록을 별도 파일로 빼거나 한도를 올리는 선택은 사용자 몫).
- 설치된 `moai`는 컴파일된 바닥을 읽으므로, 초록 팁에서 다시 설치할 때까지 `bundle check`와 `land-queue`는 예전대로 판단해요.

## Interview

- Q1: 바닥에 올릴 범위는 `src/check_affected*`만인가요, 검사 결과를 좌우하는 6개 접두사인가요? → A: 이 SPEC은 6개를 권해요(D-1). 승인 때 사용자가 확인해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | Six prefixes, all Gates: `src/check_affected` (the file and its folder: selection, steps, verdict), `src/check_flaky` (which tests a rerun runs and which failures a retry turns into FLAKY), `src/check_fast` (the ledger step's test list and the end-line check), `src/repo_scans` (which repository scans a range needs), `src/ops/check.rs` (which pick the command runs and whether it goes on after a failure), `.config/nextest.toml` (the profile filters that decide which tests run at all) | each can shrink what runs or soften the result | remove the entry |
| D-2 | Off the floor: `tests/areas.toml` (32 commits since 2026-11-15, grows with each new test word; it narrows only the card set, and the landing check and the full set every Nth landing still run), `src/check_fix.rs` (writes table lines and asks the same judges again), `src/check_tree.rs` (warns only) | their weakest change is caught later or changes no verdict | add the entry |
| D-3 | The land gate keeps building moai from the join. With D-1 a head that changes the selection needs a review; a base-built binary would not exercise the new code and would fail a join that renames a test, because the ledger list is compiled in | `land-gate.yml` "Build moai"; `src/check_fast.rs` ledger list | a later card changes the workflow |

## Result

- 구현 커밋 `bfc90ede68`, 테스트 파일 이름 수정 `9a0dae7e12`.
- `src/gate.rs` FLOOR_CLASSES에 검사 선택 접두사 6개를 Gates로 더했고, `skills/moai/references/audit.md`의 tier 2 목록에도 같은 6개를 적었어요(파일 크기 한도 때문에 중복 문장을 줄였어요).
- `source-manifest.json`의 audit.md 항목에는 sha256 줄이 없어 바꾸지 않았어요.
- 새 테스트 파일은 영역 표 규칙 때문에 `tests/card/card_check_selection_floor.rs`가 됐어요.
- AC-1, AC-2, AC-3 통과. card 체크는 `9a0dae7e12`에서 result=PASS(diff_check, fmt, ledger, clippy, windows_clippy, test 모두 0).
- 뮤턴트: 접두사 6개 삭제 → card 101, gate 101. `src/check_affected`를 `src/check`로 넓힘 → card 101, gate 101.
- 첫 card 체크(`bfc90ede68`)는 옛 테스트 파일 이름 때문에 ledger 단계에서 FAIL이었고, 이름을 바꿔 고쳤어요.
