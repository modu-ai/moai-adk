---
id: SPEC-20261218-release-summary-record-merge
title: "릴리스 요약: release-finish 기록 머지를 REC 줄로, 수신증 랜딩 줄을 같은 문법으로"
status: approved
revision: 1
created: 2026-12-18
branch: spec/release-summary-rec-20261218
approval: {by: user, at: 2026-12-18, basis: "사용자 선택(리더 채팅 질문, 2026-12-18 10:53 KST): '승인 (Recommended)' — SPEC 1판 그대로 승인(REC 줄, event 0은 tier 0·1만). USER-DECISION 노트 15697", digest: "sha256:96c97f78fa82a058738e07a551eeaf6ce5bd0f65a7fef761f75fbcb59b64af16"}
---

# 릴리스 요약: release-finish 기록 머지를 REC 줄로, 수신증 랜딩 줄을 같은 문법으로

## Intent

4.2651.2 릴리스가 `audit-gate`에서 막혀요. 관측(2026-12-18, `release/v4.2651.2` = `b854d3e278`)으로 두 결함이 확인됐어요.

1. release-finish가 만드는 기록 머지 `3beb02aeec`("record origin/main in NeXT")는 트리가 첫 부모의 트리와 같고 둘째 부모가 `main`(`79ecc42987`)이에요. 장부에 랜딩 행이 없어서 요약 빌더(`src/release_audit_summary.rs`, `build`의 `no_landing_row` 가지)가 `NONE`으로 적어요. 게이트는 요약의 base가 PR base와 head의 merge base여야 해서(`src/audit_gate.rs`, rule `summary-base`) 이 커밋을 범위에서 뺄 수 없어요. 그래서 release-finish를 쓴 뒤의 모든 릴리스가 게이트를 통과하지 못해요. 이 커밋은 파일을 하나도 바꾸지 않고 이미 `main`에 있는 커밋만 들여오므로 감사할 내용이 없어요. 문법에 그런 커밋의 자리가 없는 게 결함이에요.
2. 판정 없이 수신증으로 랜딩한 tier 0·1 카드의 줄은 `PASS v=<card>:<head12>:<tier>:<sN>:<excluded>:0`(event 0)으로 적혀요. 4.2651.1 PR #3262에서 게이트가 이 줄을 `summary-malformed`로 거절했어요. 그런데 지금 NeXT의 파서 `parse_verdict`는 event 0을 읽어요(`number(event, 0)`, SPEC-20261216-release-procedure-cleanup REQ-5의 커밋 `09c7978916`, 이미 `main`에 있어요). 거절은 그 커밋이 `main`에 들어오기 전의 게이트가 한 일로 보여요: `audit-gate.yml`이 PR base(`main`)를 체크아웃해 그 코드로 게이트를 빌드하기 때문이에요. 남은 틈은 둘이에요. 파서가 event 0을 tier에 상관없이 읽어서 tier 2 줄도 event 0으로 통과하는 것, 그리고 event 0이 수신증 랜딩이라는 뜻이 문법에 이름 없이 숨어 있는 것이에요.

이 SPEC은 REC 줄 종류를 새로 넣고(결함 1), event 0을 tier 0·1 수신증 줄에만 허용해 렌더러와 파서가 같은 규칙을 쓰게 해요(결함 2). 게이트는 약해지지 않아요: REC는 트리 동일과 둘째 부모가 PR base 쪽에 이미 있다는 것이 게이트 쪽에서 증명될 때만 세고, 수신증 줄은 tier 0·1일 때만 읽어요.

먼저 밝혀 둘 한계가 하나 있어요: 게이트는 PR base 코드로 돌아요(`ref: ${{ github.event.pull_request.base.sha }}`, 게이트가 PR 안의 코드를 믿지 않게 하려는 의도적 설계예요). 그래서 이 SPEC의 게이트 쪽 변경은 이 SPEC이 `main`에 들어간 뒤의 릴리스 PR부터 효력이 있고, 지금 막힌 4.2651.2 PR은 `main`(4.2651.1) 코드의 게이트를 만나요. 4.2651.2를 어떻게 통과시킬지는 이 SPEC의 일이 아니에요(Decisions D-6, 사용자 선택이 필요해요).

## Docs

none: 릴리스 감사 요약 문법(내부 도구와 게이트 사이의 약속)이에요. 제품 명령, 설치 절차, 산출물은 그대로예요. 문법 줄은 `src/release_audit_summary.rs` 머리 문서 주석에 적어요.

## Non-goals

- 4.2651.2 릴리스 PR 하나를 통과시키는 일: 게이트가 `main` 코드로 돌아서 이 변경으로는 그 PR을 풀 수 없어요(D-6). 그 선택은 사용자의 몫이에요.
- `audit-gate.yml`이 PR base 코드를 체크아웃하는 설계를 바꾸는 것: 게이트를 PR이 고칠 수 없게 하는 안전장치라서 건드리지 않아요.
- 파일을 바꾸는 머지, 둘째 부모가 `main` 쪽이 아닌 머지, 장부에 release-finish 기록이 없는 머지를 통과시키는 것: 모두 이전처럼 `NONE`이에요.
- release-finish 자체(`src/card/land/release_finish.rs`)의 동작 변경.
- tier 2 랜딩을 수신증으로 통과시키는 것: 수신증 줄은 tier 0·1 전용이에요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The summary grammar shall have a landing line kind `REC`, written `L <sha40> p=<first parent 12hex> REC m=<12hex>`, where `m` is the first 12 hex digits of the commit's second parent.
- REQ-2: The summary builder shall write a `REC` line for a first-parent commit only when the commit has exactly two parents, its tree equals the tree of its first parent, its second parent is an ancestor of the range's base, and the ledger holds a `card.synced` row of source `origin/main` whose `merge` is that commit.
- REQ-3: The summary builder shall write the line it wrote before this SPEC (`NONE`, `PRE`, `FAIL` or `PASS`) for every other commit, including a merge that changes any file and a merge whose second parent is not an ancestor of the base. · failure: none — a refusal of REC only keeps the earlier line.
- REQ-4: The audit gate shall count a `REC` line only when it has read, from GitHub, that the commit has two parents, that the first parent is the line's `p`, that the second parent starts with `m`, that the commit's tree id equals its first parent's tree id, and that the second parent is an ancestor of the merge base.
- REQ-5: IF the gate cannot read one of the facts of REQ-4 or one of them is false, THEN the gate shall list the `REC` line among the landings it does not count, so that the decision is `missing` like a `NONE` line (REQ-4).
- REQ-6: The `PASS` line grammar shall read a verdict with event `0` only at tier 0 or 1, a tier 2 verdict with event `0` being refused as `summary-malformed`.
- REQ-7: The summary builder shall write event `0` only for a landing whose own ledger row recorded a receipt verdict of tier 0 or 1, a line with that evidence missing staying a `NONE` line as before.
- REQ-8: The parser and the renderer shall round-trip every line kind, `REC` included, byte for byte, a part set over lines that hold a `REC` line keeping its set id.
- REQ-9: The guard tests of `release_audit_summary` and `audit_gate` shall fail when REQ-2, REQ-4, REQ-5, REQ-6 or REQ-7 is reverted.

## Acceptance

- AC-1 (REQ-1, REQ-8): a summary with a `REC` line renders and parses back to the same value, a malformed `REC` line (no `m=`, `m` not 12 hex, a second `REC` marker word) is refused by the parser, and a part set over such lines keeps its id · verify: `cargo nextest run --locked --offline --test card release_audit_summary`
- AC-2 (REQ-2, REQ-3): in a throwaway repository, a range whose first-parent chain holds a merge with the first parent's tree and `main` as second parent, plus a ledger `card.synced` row for it, gets a `REC` line and the summary is complete; the same merge without the ledger row, a merge that changes one file, and a merge whose second parent is not an ancestor of the base each get a `NONE` line · verify: `cargo nextest run --locked --offline --test card release_audit_summary`
- AC-3 (REQ-4, REQ-5): the gate decides `pass` for a summary whose `REC` line the fixture transport confirms, and `missing` when the fixture answers a different tree id, a one-parent commit, a second parent that is no ancestor of the merge base, a first parent that differs from `p`, or no answer at all · verify: `cargo nextest run --locked --offline --test card audit_gate`
- AC-4 (REQ-6, REQ-7): a `PASS` line with `v=<card>:<head12>:0:…:0` is read, a line with tier 2 and event 0 is refused as `summary-malformed` by the gate, and the builder writes event 0 only for a tier 0·1 landing with a recorded receipt verdict · verify: `cargo nextest run --locked --offline --test card release_audit_summary audit_gate`
- AC-5 (REQ-9): each of the guards named in the Result fails when its line is reverted (guard mutants with exit codes in the READY note) · verify: the mutant list of the READY note
- AC-6 (REQ-2, REQ-4): the summary of the first release PR whose base holds this change passes `audit-gate` with its record merge on a `REC` line · verify: the leader reads the `audit-gate` run of that PR

## Scope

Draft stage (this card, now): only the SPEC folder.

- write: `.moai/specs/SPEC-20261218-release-summary-record-merge/**`

After approval (the card's scope grows by these lines, recorded on the card):

- write: `src/release_audit_summary.rs` (the grammar, the `REC` kind, the builder, the event-0 rule)
- write: `src/audit_gate.rs` (the REC reads, `Input` field, the uncounted list, the event-0 rule)
- write: `tests/card/release_audit_summary.rs`, `tests/card/audit_gate.rs` (or the test files that hold these modules' tests; found at implementation start)
- read-only: `src/card/land/release_finish.rs`, `src/card/drift.rs` (the `card.synced` row), `.github/workflows/audit-gate.yml`
- forbidden: `.github/workflows/audit-gate.yml` and every other workflow file, `src/card/land/release_finish.rs`, `Cargo.toml`, `Cargo.lock`, `skills/`, `docs-site/`

## Plan

1. SPEC draft and the user's approval (the digest goes to the user through the leader).
2. After approval, tests first: the failing guard tests for REQ-1 to REQ-8.
3. The grammar and the builder (`release_audit_summary.rs`), then the gate's reads and rule (`audit_gate.rs`).
4. `cargo fmt`, the named test modules, the guard mutants, and the card check through `moai card ci-check` (this card touches a gate file, so tier 2 with an independent review).

## Risks

- The gate runs `main` code. A summary with a `REC` line that a `main` gate does not know is read as `summary-malformed` by that older gate (the parser refuses an unknown landing kind). So the builder must not write `REC` for a release PR whose base is a `main` older than this change. The builder cannot see which gate will read the summary; the leader sees the PR base. Mitigation: the builder takes the `REC` route only when `--rec` is given, or the written summary says nothing new when the base predates the change (D-5). Noticed by: the `audit-gate` run of the first PR that carries a `REC` line.
- Weakening the gate by a wrong proof. A `REC` line would hide a content change if the tree test were skipped. The gate therefore reads the tree ids from GitHub itself and never trusts the line's words (REQ-4); a second parent that is not an ancestor of the base would let unreleased commits in without a line each (REQ-4 last clause).
- A cap on API calls. Each `REC` line costs three reads (the commit, its first parent, one compare). A range holds at most a few record merges; the gate reads at most 8 and counts none beyond that (REQ-5).
- Tightening event 0 may refuse a summary the builder wrote before this change for a tier 2 landing that carried event 0. The builder never wrote that (REQ-7 keeps it that way); a hand-edited line is the only case.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | A new line kind `REC`, not an exemption for the commit in the range or the base. | The gate requires the summary base to be the merge base (`summary-base`); moving it breaks that proof. A kind of its own keeps the one-line-per-first-parent-commit chain unbroken (`check_chain`) and says what the commit is. | Remove the kind. |
| D-2 | The proof sits in the gate (git facts from GitHub), the ledger evidence sits in the builder (REQ-2). | The gate runs in CI and cannot read the ledger; it can read trees and ancestry from GitHub. The builder runs on the leader's machine with the ledger. Each side checks what it can see, and a line missing either proof is not counted. | None needed. |
| D-3 | `m=` carries only the second parent's 12 digits. | Every other field of the line is a 12-digit short form too (`p=`, `ABS`). The gate reads the full second parent from GitHub and compares the prefix. | Longer field. |
| D-4 | Event 0 stays the receipt mark of a `PASS` verdict, restricted to tier 0·1, instead of a new token. | The parser already reads it and every `main` after `09c7978916` knows it; a new token would not be read by a `main` gate that predates it. A tier test is a pure tightening. | Drop the test. |
| D-5 | Whether the builder writes `REC` by default or only on request is an open design point, settled at implementation. | See Risks: a `main` gate without this change refuses an unknown kind. | Either choice is reversible. |
| D-6 | This SPEC does not decide how the 4.2651.2 PR passes. | The gate of that PR is built from `main` at 4.2651.1 (the file `audit-gate.yml` checks out the base sha), which knows no `REC`. The leader and the user choose a route that does not weaken the gate, for example a landing row for the record merge that the old grammar already reads, or an explicit hand verdict. | n/a |

### Research of this draft

- The builder branch: `src/release_audit_summary.rs`, `build()`, the `else` arm for a commit with no landing row, writes `without_verdict(...)` and a `missing` entry with `why: no_landing_row`.
- The gate's reads: `src/audit_gate.rs`, `collect()` and `ancestor_forks()` already ask GitHub compare for `behind|identical`; REC adds a commit read and the same compare.
- The record merge: `src/card/land/release_finish.rs`, `record_merge()`, builds the merge from the tip's tree, the tip and `main` (a tree-equal two-parent commit by construction), and the command records `card.sync_started` and `card.synced` rows (`src/card/drift.rs`).
- The gate's own code: `.github/workflows/audit-gate.yml` checks out `github.event.pull_request.base.sha` and builds the gate there; this is why the gate-side change is read only after it reached `main`.
- Event 0: `parse_verdict` accepts it (`number(event, 0)`), `judge_card` writes it for a tier 0·1 receipt landing; no code refuses it for tier 2 today.

## Interview

- Q1: 이 SPEC 1판을 승인할까요? → A: 대기(리더가 사용자에게 물어요).
- Q2: 4.2651.2 PR은 어떤 길로 통과시킬까요(D-6)? → A: 대기(이 SPEC 밖의 선택이에요).

## Result

구현했어요(2026-12-18, 사용자 승인 노트 15697 뒤).

- 변경 경로: `src/release_audit_summary.rs`(문법 `REC m=<12hex>`, 파서·렌더러, 빌더의 기록 머지 판정, `PASS`의 event 0은 tier 0·1만), `src/audit_gate.rs`(`Input.release_recs`, GitHub에서 읽는 `confirmed_recs`, 최대 8줄, `uncounted`의 REC 규칙), `tests/card/release_audit_summary_cli.rs`, `tests/gate_registry_tier.rs`(필드 한 줄).
- D-5 결정: 빌더는 REC를 기본으로 써요. 옛 `main` 게이트는 알 수 없는 줄 종류를 `summary-malformed`로 거절하지만, REC 이전에는 같은 커밋이 `NONE`이라 어차피 같은 게이트에서 막혔어요. 기본으로 써도 통과하던 PR이 막히지는 않아요. 그래서 옵션 플래그는 만들지 않았어요(CLI 파일은 범위 밖이기도 해요).
- REQ-7: 빌더가 event 0을 쓰는 경로(`judge_card`의 수신증 판정)는 이전부터 tier 0·1에 한정돼 있었어요. 기존 테스트 `a_recorded_receipt_verdict_is_the_evidence_of_a_tier_0_landing`, `a_recorded_receipt_verdict_never_stands_for_a_tier_2_landing`가 그 동작을 잡고 있고, 새 코드는 파서 쪽 거절(REQ-6)만 더했어요.
- 검증(이 워크트리, 커밋 e69bd6455a): `cargo nextest run --locked --offline --lib release_audit_summary audit_gate` 69개 통과, `--test card release_audit_summary` 30개 통과, `--test audit_gate_cli --test gate_registry_tier` 45개 통과. 가드 뮤턴트 10개(A~J)가 모두 exit 100이었고 복원 뒤 `git diff`가 비었어요.
- 한계(바뀌지 않았어요): 게이트는 PR의 base 코드로 돌아서 이 변경은 `main`에 들어간 뒤의 릴리스 PR부터 효력이 있어요(AC-6은 그 PR의 `audit-gate` 실행을 리더가 읽어서 확인해요). 4.2651.2 PR을 어떻게 통과시킬지는 이 SPEC 밖이에요(D-6).
