---
id: SPEC-20261212-ledger-gate-floor
title: "the tier 2 floor names the ledger, the card command, the write-scope predicate and the landing git core"
status: approved
revision: 1
created: 2026-12-12
approval: {by: user, at: 2026-12-12, basis: "사용자 결정(이 SPEC의 승인, 2026-12-12 20:29 KST; 리더 USER-DECISION 노트 14804, 결정 로그 274행)", digest: "sha256:65f321aba6b20d24e36ae487cefec00dc7995fcf57be794516c24635ac5e1d66"}
---

# the tier 2 floor names the ledger, the card command, the write-scope predicate and the landing git core

## Intent

SPEC-20261212-card-gate-floor는 `src/card`의 게이트 파일 19개를 tier 2 바닥에 올렸어요. 그 SPEC의 D-4가 같은 종류의 규칙이 `src/ledger/`, `src/ops/card.rs`, `src/scope.rs`, 랜딩 git 코어에도 있어 보인다고 적어 두었고, 사용자가 별도 조사를 정했어요(결정 268). 이 SPEC은 그 조사의 결과예요. 읽어 보니 `src/card`의 파일들이 부르는 거래(예약의 울타리와 인수, 카드 종료, 랜딩 기록, 판정 작성자 규칙, 카드 상태 전이 트리거, 원장 교체)가 바로 이 파일들에 있어요. `card submit`·`verdict`·`dispatch`가 바닥인데 그 아래 거래가 바닥이 아니면, 같은 규칙을 한 칸 아래에서 느슨하게 바꾼 head가 tier 0·1로 읽혀 리뷰 없이 랜딩될 수 있어요. 더하기만 하고 어떤 항목도 빼거나 좁히지 않아요.

## Docs

리뷰 계약(`skills/moai/references/audit.md`)의 "Audit tiers" 절 tier 2 목록이 접두사 4개만큼 길어져요. 그 파일은 크기 한도 8192바이트에 딱 맞아 있어서, 한도는 그대로 두고 이 SPEC이 목록을 짧게 쓰는 방법을 정해요(D-1, D-4). 레인과 리뷰어에게 달라지는 점은 하나예요: 이 경로의 파일을 바꾸는 head는 tier 2라서 승인된 SPEC과 다른 세션의 리뷰가 필요해요.

## Non-goals

- `src/card` 아래는 건드리지 않아요(앞선 SPEC이 끝냈어요).
- 이 SPEC이 읽지 않은 파일은 판정하지 않아요: `src/ledger_recover.rs`와 `src/ops/ledger_recover_*`(원장 복구의 명령 계층), `src/ops/card_*.rs`의 다섯 얇은 래퍼, `src/trailers.rs`(`same_identity`가 리뷰 독립 검사의 동일인 판정을 해요). 읽지 않은 곳은 빈틈으로 기록하고 별도 카드가 읽어요(D-6).
- `FLOOR_OUTSIDE`, `NARROWED_FLOOR`, 바닥 경로를 프로필 키로 옮기는 일은 건드리지 않아요.
- 기존 항목을 빼거나 좁히거나 다른 클래스로 옮기지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the gate judges a changed path that starts with one of the four prefixes of D-2, the floor shall be tier 2 for that path whatever tier the body or the READY note states · failure: none — a prefix lookup in a constant table
- REQ-2: The floor table `FLOOR_CLASSES` shall name each of those four prefixes once, with the class Gates.
- REQ-3: When `moai bundle check` judges a head that changes a file under one of those prefixes, its answer shall give `audit_floor` 2 · failure: none — it reads the one floor table
- REQ-4: When the landing floor or `audit-gate` judges such a head, it shall give the same tier 2 as `bundle check` · failure: none — it reads the one floor table
- REQ-5: The "Audit tiers" list of the audit contract shall name every prefix of `TIER2_PREFIXES` exactly as the code does, the four included.
- REQ-6: The floor shall keep every entry it held before this change with the class it had, the nineteen `src/card` entries included.
- REQ-7: The list `FLOOR_OUTSIDE` shall stay as it is.
- REQ-8: The audit contract shall stay at most 8192 bytes.
- REQ-9: The entry for the card command shall be the exact file name `src/ops/card.rs`, so that the five `src/ops/card_*.rs` wrappers are not caught.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-6, REQ-7, REQ-9): `tier_of(Some(0), …)` and `on_floor` give tier 2 and true for a file under each of the four prefixes, the table holds each once with the class Gates, `src/ops/card_import_plan.rs` and `src/scopes.rs` stay below tier 2, and every earlier entry is still there with its class · verify: `cargo test --locked --offline --test card ledger_gate_floor`
- AC-2 (REQ-3, REQ-4): a head that changes one file under each new prefix gets `audit_floor` 2 from `bundle check`, the same from the landing floor and from `audit-gate` · verify: `cargo test --locked --offline --test gate_registry_tier ledger_gate_code`
- AC-3 (REQ-5, REQ-8): the audit contract's tier 2 list and `TIER2_PREFIXES` agree (the existing equality test), the list names the four, and the file is at most 8192 bytes · verify: `cargo test --locked --offline --test next_flow_skill_scan refs_audit`

## Scope

- write: `src/gate.rs`, `skills/moai/references/audit.md`, `skills/moai/references/source-manifest.json` (the sha256 line of audit.md, through `card line-lease`), `tests/card/ledger_gate_floor.rs` (new), `tests/card/main.rs` (its module line), `tests/gate_registry_tier.rs`, and the tests that use a path under a new prefix as an ordinary example (named in the READY note once the first check shows them; only the example path moves)
- read-only: `src/ledger/`, `src/ops/card.rs`, `src/scope.rs`, `src/landcore/`, `src/check_affected.rs`, `src/bundle.rs`, `tests/next_flow_skill_scan.rs`
- forbidden: removing, narrowing or renaming an existing floor entry, changing `FLOOR_OUTSIDE` or `NARROWED_FLOOR`, raising the size limit of the audit contract, and any change of a gate's behaviour

## Plan

1. Write `tests/card/ledger_gate_floor.rs` and the new test of `tests/gate_registry_tier.rs` first and see them fail (RED).
2. Add the four entries to `FLOOR_CLASSES` in `src/gate.rs`, and fix the comment there that still names the walk test of the first SPEC at a path it no longer has.
3. Add the same prefixes to the tier 2 list of `skills/moai/references/audit.md`, shorten wording that no test pins until the file is at most 8192 bytes, and update the sha256 line of the manifest.
4. Run the targets of AC-1 to AC-3, then `cargo fmt --all` and `check affected --card`; move the example path of each test the check names.

## Risks

- Every later change of these files is tier 2. `src/ops/card.rs` is almost all clap text and help (about 1,900 of 3,180 lines), so a help-only edit now needs an approved SPEC and a review; that is the cost of a whole-file entry, and a prefix cannot floor part of a file.
- The three files of `src/ledger/` that decide nothing (`import.rs`, `partial.rs`, `summary.rs`) become tier 2 with the folder. They are small and rarely change.
- The installed `moai` reads the floor compiled in. Until the installed binary is rebuilt from a tip that holds this change (the stable channel, decision 245), `bundle check` and `land-queue` still judge these paths as before.
- `check affected --card` names the new paths as `audit floor` in `card_wide` but keeps the card set (SPEC-20261207-lean-checks-auto-landing REQ-2); the full set runs at the landing check.
- If the shortened audit contract cannot hold the four entries without losing a sentence a test pins, the lane stops with a decision note (move the list to a file of its own, or raise the limit by the user's pick) and does not raise the limit itself (D-4).

## Interview

- Q1: `src/ledger/`를 파일별 16개 항목과 바닥 밖 3개 목록으로 올릴까요, 폴더 접두사 하나로 올릴까요? 파일별은 audit.md 한도(8192바이트)를 약 480바이트 넘고, 폴더 하나는 약 15바이트예요 → A: 이 SPEC은 폴더 하나를 권해요(D-1). 승인 때 사용자가 확인하고, 파일별을 고르면 이 SPEC을 고쳐 다시 승인받아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `src/ledger/` goes on the floor as one folder prefix (class Gates), not file by file. The survey read all 19 files: `workflow.rs`, `close.rs`, `reservation.rs`, `adopt.rs`, `scope_return.rs`, `sweep.rs`, `schema.rs`, `offer.rs` hold the reservation, close and landing transactions and the card state rules (Gates); `recover.rs`, `migrate.rs`, `open.rs`, `folders.rs`, `command.rs`, `location.rs`, `mod.rs` replace, upgrade, open or place the ledger file under HOME (State); `cleanup_outbox.rs` lists what `src/card/cleanup` later deletes (UserFiles). Only `import.rs` (inserts draft cards), `partial.rs` and `summary.rs` (read only) decide nothing, and they ride on the folder entry | 16 of 19 files are gate or ledger-state code; a folder entry costs about 15 bytes of the contract where 16 file entries cost about 480, and a ledger file added later cannot stay off the floor by being unnoticed. One class stands for the folder: Gates, the highest of the classes the files carry | replace the entry by the 16 file entries and a named off list |
| D-2 | Three more entries, all Gates: `src/ops/card.rs`, `src/scope.rs`, `src/landcore`. `src/ops/card.rs` carries gate rules of its own beyond thin dispatch: the `Verdict` arm writes the audit-worktree record that decides what cleanup may remove, `Land` builds the request with `internal_join: true`, `Guard` is the entry of the reference-transaction hook, the test seams keep an environment variable from replacing the check program in a release build, and `Spec` with no id unlinks. `src/scope.rs` holds `overlap` (the one predicate for who may write where, called by the reservation, the line lease check and `take`), the shared and generated path lists, and the refusal of absolute, `..` and symlink scope entries. `src/landcore/` holds the git operations of a landing: `update_ref` (the one compare-and-swap of the integration branch), `merge_tree`, `commit_tree`, the trailer read, `git_text` (a failed git read becomes an error), and `worktree.rs` (force remove, `read-tree -m -u`) | the files the floor already names (`src/card/land`, `src/card/guard`, `src/card/dispatch`) call these and rely on them; a weaker rule here is as bad as one there | remove the entry |
| D-3 | `src/ops/card.rs` is written as the exact file name and `src/scope.rs` with its extension. A bare `src/ops/card` would also catch `card_import_apply.rs`, `card_import_plan.rs`, `card_summary_apply.rs`, `card_summary_plan.rs` and `card_times.rs`, which are thin wrappers read only by their headers; a bare `src/scope` would catch `src/scopes.rs`, which only validates the profile's `scopes` key for a read-only preview. `src/scopes.rs` stays off the floor | an entry is a path prefix, so the spelling decides what it catches | rename the entry |
| D-4 | The size limit of the audit contract stays 8192. The four entries cost about 66 bytes, taken from wording that no test pins, as the first SPEC did. If no such wording is left, the lane stops with a decision note and the user picks: a file of its own for the list (the equality test then reads that file), or a higher limit. The lane never raises the limit itself | the limit moved before only by a SPEC the user approved (SPEC-20261125-audit-text-facts); this SPEC states the plan to stay inside it | none needed |
| D-5 | A test that uses a path under a new prefix as an ordinary example moves the example to a file that stays off the floor and keeps its assertions, as the first SPEC did with `src/card/work.rs` | the check shows them; the assertions are not weakened | restore the path |
| D-6 | Read while surveying and not judged here: `src/trailers.rs` (`same_identity` is the equality the independence checks use), `src/ledger_recover.rs` and `src/ops/ledger_recover_*`, the five `src/ops/card_*.rs` wrappers. The first SPEC's D-4 named a file `src/landcore.rs`; it is the folder `src/landcore/` | a gap is recorded for the user instead of guessed | none needed |

## Result

- AC-1 충족: `tests/card/ledger_gate_floor.rs`가 네 접두사(`src/ledger/`, `src/ops/card.rs`, `src/scope.rs`, `src/landcore`)를 한 번씩, 클래스 Gates와 함께 확인하고, 접두사마다 tier 2 예시 파일을 든 head가 어떤 tier를 말해도 2가 되는지 확인해요. 폴더 항목은 나중에 추가될 ledger 파일도 바닥으로 잡는지까지 봐요. 바닥 밖으로 남아야 하는 이웃(`src/ops/card_import_plan.rs` 등 `card_*` 래퍼, `src/scopes.rs`, `src/ledger_recover.rs`)은 2 미만이에요. 이전 `src/card` 항목 스무 개의 클래스와 `FLOOR_OUTSIDE`는 그대로예요. verify `cargo test --locked --offline --test card ledger_gate_floor`: 3개 중 3개 통과. 구현 전에는 추가 항목 테스트가 실패했어요(RED).
- AC-2 충족: `tests/gate_registry_tier.rs`의 `ledger_gate_code_is_tier_2_in_bundle_check_the_landing_floor_and_audit_gate`가 일곱 파일(`src/ledger`의 네 파일, `src/ops/card.rs`, `src/scope.rs`, `src/landcore/run.rs`)을 `bundle check`·랜딩 바닥·`audit-gate`에서 모두 2로 확인하고, 바닥 밖인 `src/scopes.rs`와 `src/ops/card_times.rs`는 2 미만이에요. verify `cargo test --locked --offline --test gate_registry_tier ledger_gate_code`: 1개 중 1개 통과.
- AC-3 충족: `skills/moai/references/audit.md`의 tier 2 목록이 네 접두사를 이름으로 담고, `refs_audit`이 통과했어요(`next_flow_skill_scan` 80개 중 80개). 크기는 8150바이트로 한도 8192 안이에요. 네 항목이 66바이트를 먹어서, 규칙을 말하지 않는 두 구절(검토 패키지 도구를 가리키는 문장 하나, 감사 에이전트가 증거만 돌려준다는 반복)만 줄였고 규칙 문장은 건드리지 않았어요. `source-manifest.json`의 해시를 다시 썼어요.
- 가드 뮤턴트(실제로 돌려서 모두 잡혔어요): `src/landcore` 항목을 뺀 것, `src/ops/card.rs`를 `src/ops/card`로 넓힌 것, `src/scope.rs` 항목을 뺀 것. 각각 해당 테스트가 exit 101로 실패했고 `src/gate.rs`는 원본으로 되돌렸어요.
- D-5 적용: 카드 체크의 첫 실행이 `check_affected_card_select`, `check_affected_card_areas`, `check_affected_selection`에서 실패했어요. 카드 선택은 바닥 경로를 `audit floor`로 넓게 잡는데, 이 테스트들이 `src/ledger/sweep.rs`, `src/ledger/reservation.rs`, `src/ledger/mod.rs`, `src/ops/card.rs`를 평범한 예시로 쓰고 있었어요. 픽스처의 예시를 바닥 밖 이름(`src/ledgers/…`, `src/card.rs`, `src/card/mod.rs`)으로 옮겼고 단언은 그대로예요. 고유한 실제 경로 단언(`ledger storage`로 분류되는 `src/ledger/schema.rs`, 실제 저장소를 읽는 테스트)은 건드리지 않았어요. 세 파일 33개 중 33개 통과.
- 이 SPEC에서 하지 않은 일(D-6): `src/trailers.rs`, `src/ledger_recover.rs`, `src/ops/ledger_recover_*`, 다섯 `src/ops/card_*.rs` 래퍼는 읽었지만 이번 판단 밖이에요. 별도 카드가 판단해요.
- 앞선 SPEC의 리뷰가 짚은 비차단 항목(`src/card/input.rs`의 비밀값 검사, `take_scope.rs`)도 이 SPEC의 승인된 네 항목 밖이라 바꾸지 않았어요. 별도 카드가 판단해요.
- 설치된 `moai`는 컴파일된 바닥을 읽으므로, 초록 팁에서 다시 빌드해 설치할 때까지 `bundle check`와 `land-queue`는 이 경로를 예전대로 판단해요.
