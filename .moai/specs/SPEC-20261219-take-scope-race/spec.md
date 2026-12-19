---
id: SPEC-20261219-take-scope-race
title: "a failed take in the take and scope race test names its cause"
status: draft
revision: 1
created: 2026-12-19
---

# a failed take in the take and scope race test names its cause

## Intent

The Windows landing gate failed twice on `a_hundred_take_and_scope_races_never_reserve_a_scope_the_card_no_longer_has` with `take always succeeds here, got (take, scope) = (false, true)`, which names no cause, so no fix can be aimed at it. This slice makes the failure carry the exit status, stdout and stderr of both processes of the failing round; the product code is not changed.

## Docs

none: a test message changes; no reader of the product sees a difference.

## Requirements

- REQ-1: When a round of the take and scope race test ends with a failed `card take`, the test shall fail with the round's start order and the exit status, stdout and stderr of the take and of the scope process.
- REQ-2 (REQ-1): IF a process printed no output, THEN the failure message shall still name that process and its exit status.

## Acceptance

- AC-1 (REQ-1, REQ-2): the race test still passes on a machine where `take` always succeeds, and its panic arm names both processes · verify: `cargo test --test card a_hundred_take_and_scope_races`

## Scope

- write: `tests/card/card_dispatch_cli.rs`

## Plan

1. Build the failure text from the two process outputs the test already holds.
2. Run the test where it passes; read the panic arm for the fields it names.
