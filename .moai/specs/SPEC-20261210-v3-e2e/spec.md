---
id: SPEC-20261210-v3-e2e
title: "v3 사용자의 v4 새 설치와 프로젝트 이전을 임시 HOME에서 실제 빌드로 처음부터 끝까지 검증해요"
status: draft
revision: 1
created: 2026-12-10
---

# v3 사용자의 v4 새 설치와 프로젝트 이전을 임시 HOME에서 실제 빌드로 처음부터 끝까지 검증해요

## Intent

v3 → v4 이전에는 단위·CLI 테스트가 많지만, v3 사용자가 실제로 겪는 순서 전체(v3 모양 → 설치 스크립트 → 사용자 단계 `moai update` → 프로젝트 `/moai update` 경로 → 끝 상태)를 한 번에 돌려 본 증거가 없어요. 임시 HOME과 임시 프로젝트에서 실제 v4 빌드로 그 순서를 끝까지 돌리고, 끝 상태와 되돌리기를 단정하는 테스트를 만들어요. 사용자 실제 HOME과 `~/.claude`는 건드리지 않아요.

## Docs

none: 테스트와 검증 증거만 추가하고 사용자가 읽는 동작과 문서는 바뀌지 않아요.

## Requirements

- REQ-1: When the end-to-end test runs, the test shall build a v3-shaped temporary HOME and project (a fake v3 `moai` first on PATH, v3 skill and `user-assets.json`, a `moai mcp-server` entry, a v3 project with manifest, hooks, status line, `.mcp.json`, `AGENTS.md` and a git pre-push hook) and run the v4 installer script, the user-step `moai update` and the project update to `all_unchanged` with the real v4 binary. · failure: none — a failed step fails the test with the step's command, exit code and output
- REQ-2: When the whole sequence has finished, the test shall assert that no hook, status line or MCP entry calls the v3 binary, that the v4 `moai` is first on PATH and that the user's data still exists. · failure: none — an assertion that does not hold fails the test
- REQ-3: When the revert step runs once, the test shall assert that the original v3 project shape is back. · failure: none — an assertion that does not hold fails the test

## Acceptance

- AC-1 (REQ-1, REQ-2): the end-to-end test passes against the tip build and asserts the final state · verify: `cargo test --locked --test e2e_v3_to_v4_cli`
- AC-2 (REQ-3): one revert returns the v3 project shape · verify: `cargo test --locked --test e2e_v3_to_v4_cli revert`

## Scope

- write: `tests/e2e_v3_to_v4_cli.rs`
- write: `tests/common/v3_world.rs`

## Plan

1. Build the v3-shaped world from the Go edition's templates (read-only reference) in a temporary HOME and project.
2. Run the sequence once on the current tip with a shell script under `target/`, and record where it stops.
3. Turn the sequence into the Rust test after the cards that fix each stop have landed, then run it again from the start.
