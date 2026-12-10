---
id: SPEC-20261210-disk-floor-tests
title: "Slot tests stop reading the host disk floor"
status: draft
revision: 1
created: 2026-12-10
---

# Slot tests stop reading the host disk floor

## Intent

The `worktree-slot` and `audit-slot` tests that add a slot run with the default free-disk floor of 10 percent, so they read this machine's real disk and fail whenever the host drops below the floor. The tests must not depend on the host disk, and the refusal under the floor must stay pinned.

## Docs

none: a test-only change; no behavior a user reads changes.

## Requirements

- REQ-1: When a test adds or warms a slot and does not test the floor, the test runner shall pass a floor of 0 percent to `ensure` and `prep`.
- REQ-2 (REQ-1): IF a test passes its own `--min-free-percent`, THEN the test runner shall keep that value unchanged.
- REQ-3: When a test pins the refusal under the floor, the test shall pass a floor of 100 percent so the refusal holds on any host disk. · failure: none — the test only passes a flag, and a missing refusal fails the test itself

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): the slot tests pass whatever share of this disk is free, and the tests that pin the refusal under the floor still pass with an injected floor · verify: `cargo test --locked --test worktree_slot_cli --test audit_slot_cli`

## Scope

- write: `tests/worktree_slot_cli.rs`
- write: `tests/audit_slot_cli.rs`

## Plan

1. Inject `--min-free-percent 0` in the two test runners for `ensure` and `prep` unless a test passes its own value.
2. Keep the refusal tests on their injected floor of 100 percent.
3. Prove the host independence with a fake `df` that reports 9 percent free: the floor of 10 refuses it, the injected floor of 0 adds the slot.
