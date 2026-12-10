---
id: SPEC-20261210-windows-plain-root
title: "Windows apply flows keep a plain project root (os error 123)"
status: draft
revision: 1
created: 2026-12-10
branch: spec/windows-os-error-123-20261211
---

# Windows apply flows keep a plain project root (os error 123)

## Intent

On Windows `canonicalize` returns a verbatim path (`\\?\C:\…`), and the Windows metadata calls refuse a verbatim path that holds a forward slash (os error 123). `apply::root_of` already strips the prefix, but `profile.rs`, `generation.rs` and `identity.rs` canonicalize the same root on their own and join slash targets onto it, so about 96 apply tests failed in the release run 48619187701.

## Docs

none: a Windows-only failure of existing commands; no command, option or output changes for a reader.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When an apply or plan flow canonicalizes the project root, the flow shall use the plain form of the result, one shared helper, so a verbatim prefix never reaches a slash join.
- REQ-2 (REQ-1): IF the canonical path carries no verbatim prefix (macOS, Linux, a plain Windows path), THEN the helper shall return it unchanged.
- REQ-3: When a metadata call on a target fails, the refusal message shall name the target's path next to the system error. · failure: none — a message suffix; the refusal and its contract class `io` stay the same

## Acceptance

- AC-1 (REQ-1, REQ-2): the helper strips the device and UNC prefixes once, leaves every other text alone, and a real canonical temporary directory comes back as a path that takes a slash join · verify: `cargo test --locked --lib canonical_plain`
- AC-2 (REQ-1): the project and agents apply flows run end to end on a root given in canonical form · verify: `cargo test --locked --test project_verbatim_root_paths`
- AC-3 (REQ-3): the metadata refusal names the path and keeps the `target metadata unavailable` prefix · verify: `cargo test --locked --lib target_metadata_message`
- AC-4 (REQ-1): a Windows release check shows no `target metadata unavailable` failure · verify: `manual: the next release run's windows-x86_64 check log holds no "os error 123" line`

## Scope

- write: `src/apply.rs`
- write: `src/generation.rs`
- write: `src/profile.rs`
- write: `tests/project_verbatim_root_paths.rs`

## Plan

1. Add `apply::canonical_plain` beside `plain_root` and make `root_of` use it.
2. Replace the four canonicalize calls of `profile.rs` and the one of `generation.rs::plan_filtered` with it, and plain a verbatim root inside `apply::target`. `identity.rs::canonical` stays: it only reports git's own paths and joins no slash target onto them.
3. Name the path in the three metadata refusals.
4. Pin the helper and the end-to-end flows with tests that run on every OS.
