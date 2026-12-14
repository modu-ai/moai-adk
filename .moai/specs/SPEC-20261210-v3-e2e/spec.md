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
- write: `tests/fixtures/state_folder_literals/allow.tsv` (the two new test files hold state-folder literals on purpose)
- write: `.moai/specs/SPEC-20261210-v3-e2e/spec.md`

## Plan

1. Build the v3-shaped world from the Go edition's templates (read-only reference) in a temporary HOME and project.
2. Run the sequence once on the current tip with a shell script under `target/`, and record where it stops.
3. Turn the sequence into the Rust test after the cards that fix each stop have landed, then run it again from the start.

## Result

2026-12-14 00:1x KST, 이 브랜치의 head 55490fefdd 기준이에요(팁은 머지하지 않았어요).

- 만든 것: `tests/e2e_v3_to_v4_cli.rs`(테스트 4건: manifest 있음·없음·깨짐 세 모양의 이전과 되돌리기)와 `tests/common/v3_world.rs`(임시 HOME에 가짜 v3 `moai`, v3 스킬과 `user-assets.json`, `moai mcp-server` 항목, 프로젝트 manifest·훅·상태줄·`.mcp.json`·`AGENTS.md`·git pre-push 훅을 만드는 도구). 실제 설치 스크립트와 이 워크트리에서 만든 v4 바이너리로 임시 HOME에서만 돌려요. 사용자 HOME·`~/.claude`·네트워크는 건드리지 않아요. 두 새 테스트 파일은 상태 폴더 글자를 일부러 담아서 `allow.tsv`에 올렸어요.
- 이전 단계를 따라가다 걷기 쪽 빈틈 하나를 고쳤어요: `moai update` 미리보기가 알려 주는 `go-mcp-apply --target user …` 명령을 걷기가 따르지 않았는데 이제 따라요(C-949 단언 초록).
- 실행 결과(2026-12-14, `cargo test --locked --offline --test e2e_v3_to_v4_cli`, 로그 `target/c952/run1.log`): 4건 중 2건 통과(manifest 없음·깨짐 두 모양: `all_unchanged`와 사용자 데이터 보존, C-950 확인). 2건 실패(유효 manifest 모양과 되돌리기)이고 실패 사유는 둘 다 단언 하나뿐이에요: `[C-948] the installer says the skill is already installed and up to date while ~/.claude/skills/moai/SKILL.md is still the v3 file`. 그 단언은 이미 랜딩된 설치 막힘 수정이 고치는 거라 이 브랜치(수정 이전 팁)에서는 빨개요.
- 조인 위에서 다시 확인 필요: 수정이 랜딩된 팁과 조인한 뒤 e2e 4건이 모두 통과하는지(기준 4)는 랜딩 때 다시 돌려 확인해요. 실제 호스트 세션 단계는 `not_run`(이 테스트는 호스트 세션을 띄우지 않아요).
- not_run: Windows·Linux(테스트는 `cfg(unix)`).

2026-12-14 04:30 KST 추가, 테스트 커밋 `a6cd2e9e8e` 기준이에요.

- 되돌리기 단계 보강: 걷기가 사용자 단계의 확인 답이 알려 준 `git-hooks-revert` 명령을 모아 두고, 프로젝트 되돌리기 뒤에 실행해요. 그 뒤 v3 `pre-push` 훅과 `.moai-pre-push.sha256`이 v3가 쓴 바이트 그대로인지 단정해요(REQ-3).
- 이 브랜치에서 돌린 결과: 4건 중 2건 통과, 2건 실패예요. 실패한 단언은 위의 `[C-948]` 하나뿐이고 훅 단언은 통과해요(로그 `target/c952/run2.log`).
- 뮤턴트: 되돌리기 실행을 빼면 훅 단언 `[C-1079]`가 실패해요(exit 101).
- 조인 확인: 일회용 워크트리에서 팁 `bdfe0b040c`에 이 head를 커밋 없이 머지해 돌렸더니 4건 모두 통과했어요(로그는 그 워크트리의 `target/join/run.log`). 이 브랜치에는 팁을 머지하지 않았어요.
