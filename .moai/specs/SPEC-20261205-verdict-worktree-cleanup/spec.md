---
id: SPEC-20261205-verdict-worktree-cleanup
title: "Recording a verdict cleans up the audit worktree; nested and build-folder worktrees are refused"
status: draft
revision: 2
created: 2026-12-05
---

# Recording a verdict cleans up the audit worktree; nested and build-folder worktrees are refused

## Intent

감사 워크트리가 판정 기록 뒤에도 남는다(2026-12-05 측정: 워크트리 안의 워크트리 93개, 부모 40개, 미리보기 잔여 7개). `moai card verdict`가 기록될 때 감사 워크트리를 랜딩 때와 같은 안전 조건으로 정리하고(Trigger::Verdict — SPEC-20261123-worktree-slots REQ-11의 미접선 항목), 워크트리 안이나 빌드 폴더 안에 워크트리를 새로 만드는 시도는 거절한다. 결정 로그 2026-12-05 02:55Z 행(랜딩된 워크트리 자동 제거 조건)과 같은 조건이다.

## Docs

리뷰어 세션이 판정을 기록하면, 그 판정이 가리킨 감사 워크트리는 키트가 만든 것이고 머지됐으며 추적 변경과 사용자 파일이 없을 때 자동으로 지워진다. 하나라도 확인이 안 되면 남고, 무엇을 왜 남겼는지가 판정 응답의 목록으로 보인다. 워크트리 안에서 또 다른 워크트리를 만들거나 빌드 폴더(`target/`) 안에 만들려 하면 그 명령은 거절된다.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card verdict` records a verdict for a card, the command shall run the worktree cleanup for that card's audit worktrees with trigger `verdict`, under the same safe criteria the landing cleanup uses. · failure: none — the cleanup never fails its starter; a problem is reported in its answer value.
- REQ-2 (REQ-1): IF a worktree of that card cannot be removed because it was not made by the kit, is not merged into the integration branch, or holds tracked changes or user files, THEN the command shall keep that worktree and name it with the reason in the answer's list.
- REQ-3: When a worktree creation command would create a worktree inside another worktree or inside a build folder, the command shall refuse and name the reason. · failure: none — the refusal itself is the safe outcome; nothing is created.
- REQ-4: A verdict that records nothing (a refusal or an error) shall start no cleanup.
- REQ-5: When a reviewer creates an audit worktree for a card, the kit shall register that worktree for the card, so the verdict cleanup of REQ-1 knows it.
- REQ-6 (REQ-5): IF an audit worktree of a card is not registered, THEN the verdict cleanup shall keep it and name it in the answer's list.

## Acceptance

- AC-1 (REQ-1, REQ-2): a temp-repo fixture records a verdict for an audit worktree the kit made, merged and clean, and the worktree is gone; a twin fixture whose worktree holds a user file keeps it with the reason named · verify: `cargo test --offline --locked --test card_verdict_cli`
- AC-2 (REQ-3): a worktree creation inside a linked worktree and inside `target/` is refused with the reason named · verify: `cargo test --offline --locked --test worktree_new_cli`
- AC-3 (REQ-4): a refused verdict recording starts no cleanup · verify: `cargo test --offline --locked --test card_verdict_cli`

## Scope

- write: `src/worktree_cleanup.rs`
- write: `src/card/cleanup.rs`
- write: `src/ops/card.rs` (line-lease: shared file — the verdict command's cleanup call)
- write: `src/ops/worktree_new.rs`
- write: `src/card/land.rs` (the landing worktree creation carries the same refusal, if its resolution shares the helper)
- write: `tests/card/card_verdict_cli.rs`
- write: `tests/worktree_new_cli.rs`
- write: `.moai/specs/SPEC-20261205-verdict-worktree-cleanup/spec.md`
- forbidden: the real repositories of this machine — every test runs in temporary repositories; the landing cleanup's safe criteria are never widened by this change.

## Plan

1. RED: tests/card/card_verdict_cli.rs — a verdict for a clean kit-made audit worktree removes it; a user file keeps it with the reason; a refused verdict starts no cleanup.
2. RED: tests/worktree_new_cli.rs — a creation inside a linked worktree and inside `target/` is refused with the reason named.
3. Wire `Trigger::Verdict` into the verdict recording path (src/ops/card.rs Verdict, the shared file through card line-lease), reading the audited card's audit worktree the way the landing reads its own.
4. The creation refusal lives where the worktree target is resolved, so `worktree-new` and the landing's own creation share it without widening the landing cleanup.
5. The state-folder name scans and boundary goldens are checked before READY; the tier is 2 (a change that removes worktrees), so this SPEC gates the implementation.

## Interview

- none: 방향은 사용자가 2026-12-05에 v4 전략 항목 전부를 카드로 선택해 정했고, 안전 조건은 결정 로그 2026-12-05 02:55Z 행(랜딩된 워크트리 자동 제거)이 이미 정한다. 이 SPEC 문서의 승인 질문은 카드 경유로 전달된다.
