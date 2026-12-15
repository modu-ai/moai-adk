---
id: SPEC-20261215-capacity-wip-limit
title: "Size the work-in-progress limit from the machine's cores and load"
status: draft
revision: 1
created: 2026-12-15
---

# Size the work-in-progress limit from the machine's cores and load

## Intent

The work-in-progress limit of `card take` and `card add` is a fixed number of cards per live lane. It should follow what the machine can carry: the free cores now, never more than the fixed limit.

## Docs

none: the refusal text of `card take` and `card add` now also names the cores, the load and the capacity that were read; nothing else changes for a reader.

## Requirements

- REQ-1: When the profile names no `work_flow.wip_limit`, the work-in-progress limit shall be the smaller of the fixed limit (2 per live lane) and the capacity, the machine's logical cores minus its 1-minute load average rounded down, at least 1.
- REQ-2 (REQ-1): IF the load average cannot be read, THEN the limit shall be the fixed limit.
- REQ-3: When a `work_flow.wip_limit` number is named in the profile, the limit shall be that number per live lane with no capacity applied. · failure: none — a number the profile names is read as it is.
- REQ-4: When `card take` or `card add` is refused at the limit, the refusal text shall name the cores, the load, the capacity and the fixed limit it read. · failure: none — the text is built from values already read.
- REQ-5: When the load rises, the limit shall apply only to new takes and adds. · failure: none — a limit that is not read leaves the take as it was.
- REQ-6 (REQ-5): IF a card is already open when the load rises, THEN the card shall stay open, held and unblocked.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): cores and load injected, the limit is the smaller value, the fixed value without a load reading, and the named number with an explicit profile value · verify: `cargo test --test card capacity`
- AC-2 (REQ-4, REQ-5, REQ-6): a take refused by the capacity names the values, and a card already held stays held · verify: `cargo test --test card capacity`

## Scope

- write: `src/card/wip_limit.rs`, `src/heavy_slot.rs`, `tests/card/card_wip_limit.rs`, `tests/card/card_wip_limit/`, `tests/card/card_next_self_pull_cli.rs`

## Plan

1. Expose the machine's cores and load from `heavy_slot`.
2. Compute the capacity in `wip_limit::read` and cap the limit by it; show it in the refusal and the JSON reading.
3. Test with injected cores and load.

## Result

- REQ-1 to REQ-6 are met in `src/card/wip_limit.rs` (`capacity`, `Machine`, `read`, the refusal text) with the machine read through `heavy_slot::cores_and_load`.
- Tests: `cargo test --test card card_wip_limit` (80 passed, 5 of them new: free cores below the fixed limit, capacity never above the fixed limit, no load reading, a named limit, a load spike leaves open cards alone).
- The limit caps only new takes and adds; the count of open cards is not touched.
- A debug build run with `MOAI_TEST_WIP_CAPACITY=off` and no `MOAI_TEST_MACHINE` leaves the capacity out; `clean_env` of the test helpers sets it, so tests that take cards do not depend on the machine's load. A release build never reads it.
