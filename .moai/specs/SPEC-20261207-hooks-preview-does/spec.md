---
id: SPEC-20261207-hooks-preview-does
title: "The hooks preview says in one line what each hook command it installs does"
status: approved
revision: 1
created: 2026-12-07
branch: card/hooks-help-preview-20261207
approval: {by: user, at: 2026-12-07, basis: "리더의 USER-DECISION 노트 note:730:13460과 결정 로그 51(2026-12-07 19:44 KST): 사용자가 D-1(루트 도움말 숨김 유지, 미리 보기가 설명)과 함께 승인을 골랐어요. 승인 digest는 리더가 head 6ac1422d9b의 spec.md로 `moai spec show`를 돌려 읽은 값이고 작성 레인이 같은 값을 다시 확인하고 옮겨 적었어요.", digest: "sha256:c68c097de39274e3f9183c9c4f070feccbfad20278f7f78732e3e7d1d820a213"}
---

# The hooks preview says in one line what each hook command it installs does

## Intent

`hooks-apply --host claude`가 설치하는 훅 명령 `hook-dispatch`, `claim-verify --hook`, `hook-receipt`는 `moai --help`에 나오지 않아요. 한 프로젝트의 감사자(moai 4.2649.80-dev)가 설치된 훅 명령이 각각 무엇을 하는지 CLI에서 알 수 없다고 적었어요. 설명은 저장소 안 문서에만 있고 사용자 프로젝트에는 그 문서가 없어요.

루트 도움말(`moai --help`)은 사람이 치는 명령만 보이고, 세 훅 명령은 호스트(Claude Code)가 실행해요. 목록에 넣는 길과 숨김을 유지하는 길 중에서, 숨김을 유지하고 미리 보기가 명령마다 하는 일을 말하게 해요(D-1). 훅 명령은 이미 `moai help --all`에 있고, 루트 도움말의 "More" 줄이 그곳을 가리켜요.

## Docs

- `hooks-plan`이 미리 보여 주는 `hooks` 목록과 `hooks-apply`가 알려 주는 `hooks_generated` 목록의 각 항목은 `event`, `matcher`, `command`, `timeout`에 더해 한 줄짜리 `does`를 가져요. 그 줄은 훅 처리기(Handler)마다 정해진 고정 영어 문장이에요(비밀이나 입력이 들어가지 않아요).
- `does`는 미리 보기와 결과 안내용이에요. 호스트 설정 파일(`.claude/settings.json`)에도, 그 파일을 묶는 `plan_digest`에도 들어가지 않아요.
- `moai --help`는 `hook-dispatch`, `claim-verify`, `hook-receipt`를 계속 보이지 않아요. `moai help --all`은 세 이름을 모두 보여요.

## Non-goals

- 루트 도움말에 훅 전용 명령 줄을 더하는 일(D-1에서 하지 않기로 했어요).
- `src/help.rs`와 도움말 골든 파일을 바꾸는 일.
- `/moai update`의 Go 시대 훅 교체 미리 보기(`go-hooks-plan`) 쪽 변경.
- 설명 문장의 한국어 번역(미리 보기 JSON은 고정 영어 문자열이에요).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When hooks-plan previews a hook set, hooks-plan shall give each entry of its hook list a one-line field `does` that says what the installed command does · failure: none — the line is fixed text of the handler and no input changes it.
- REQ-2: When hooks-apply reports the hooks it generated, hooks-apply shall give each entry the same one-line field `does` · failure: none — the line is fixed text of the handler and no input changes it.
- REQ-3: The `does` lines of the entries of one hook set shall differ from one another.
- REQ-4: The settings file that hooks-apply writes shall not carry the field `does`.
- REQ-5: The plan digest of hooks-plan shall not change with the field `does`.
- REQ-6: The root `moai --help` shall not list `hook-dispatch`, `claim-verify` or `hook-receipt`.
- REQ-7: The command `moai help --all` shall list `hook-dispatch`, `claim-verify` and `hook-receipt`.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): The plan and the apply result give every hook entry one short line and no two entries share a line · verify: `cargo nextest run --locked --offline --test hooks_cli the_hooks_preview_says_what_each_command_does_and_the_root_help_keeps_them_out`
- AC-2 (REQ-4): The written settings hold no `does` · verify: `cargo nextest run --locked --offline --test hooks_cli the_hooks_preview_says_what_each_command_does_and_the_root_help_keeps_them_out`
- AC-3 (REQ-5): Applying with the digest of a plan that carries `does` still succeeds and a re-plan is a no-op · verify: `cargo nextest run --locked --offline --test hooks_cli claude_plan_apply_replan_is_noop`
- AC-4 (REQ-6, REQ-7): The three commands are out of the root list and in `help --all` · verify: `cargo nextest run --locked --offline --test hooks_cli the_hooks_preview_says_what_each_command_does_and_the_root_help_keeps_them_out`

## Scope

- write: `.moai/specs/SPEC-20261207-hooks-preview-does/spec.md`
- write: `src/hooks.rs`, `tests/hooks_cli.rs`
- read-only: `src/help.rs`, `src/hook_engine.rs`
- forbidden: `.moai/project.yaml`, `CLAUDE.md`

## Plan

1. 이 SPEC를 커밋하고 `moai spec show`의 `approval_digest`를 리더에게 알려요. 승인은 리더가 사용자에게 받고 USER-DECISION 노트로 남기면, 이 레인이 승인 줄을 옮겨 적어요(스스로 승인하지 않아요). 그다음 `card spec`으로 카드에 연결해요.
2. 코드와 테스트는 SPEC보다 먼저 만들어져 있어요(커밋 b01642e14a): 테스트를 먼저 써서 구현 전 RED(`no does in …`, exit 101)를 보았고, `Handler::purpose()`와 두 목록의 `does` 필드로 `hooks_cli` 72개가 통과했어요. 순서가 어긋난 것은 SPEC가 tier 2 바닥 경로 때문에 뒤늦게 필요해졌기 때문이에요.
3. 이름 있는 테스트만 heavy 슬롯에서 돌려요. 카드 체크는 리더가 알려 주는 차례에 한 번만 돌려요. 가드 테스트마다 `guard-mutant:` 줄을 READY에 실어요(tier 2).

## Risks

- `src/hooks.rs`는 `src/hook` 접두사로 tier 2 바닥이에요. 이 변경은 출력 필드만 늘리고 삭제, 권한, 게이트, HOME을 건드리지 않아요. 그래도 감사는 전체 감사예요.
- `does` 문장은 사람이 읽는 설명이라, 처리기의 실제 동작이 바뀌면 문장도 같이 고쳐야 해요. 이 SPEC은 문장이 동작과 같다는 자동 검사를 두지 않아요(문장은 한 줄 설명일 뿐 계약이 아니에요).
- 이 SPEC은 `moai --help`를 바꾸지 않아서, 도움말만 읽는 사람은 여전히 훅 명령 이름을 거기서 보지 못해요. 미리 보기와 `help --all`이 그 길이에요.
- 가드 테스트마다 변경을 되돌린 뮤턴트가 실패해야 해요(tier 2, READY의 `guard-mutant:` 줄). 도움말 쪽 두 단언(REQ-6, REQ-7)의 뮤턴트는 `src/help.rs`가 공유 파일이고 이 카드의 범위 밖이라 돌리지 못해요.

## Interview

- Q1: 훅 전용 명령을 루트 도움말에 보일까, 숨김을 유지할까? → A: (구현 레인의 판단, 사용자가 고른 것은 아니에요) 숨김을 유지하고 미리 보기가 설명해요. 승인 때 사용자가 함께 정해요.
- Q2: 이 SPEC의 승인은? → A: (대기) 리더가 digest를 읽어 사용자에게 받아요. 승인 줄은 그 뒤에만 들어가요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 루트 도움말은 훅 전용 명령을 계속 숨기고, 미리 보기가 명령마다 하는 일을 한 줄로 말한다. | 카드의 두 길 중 숨김 유지. 루트 도움말은 사람이 치는 명령만 보이고 세 명령은 호스트가 실행해서요. 구현 레인의 판단이고 승인 대상이에요. | 루트 도움말 표(`src/help.rs`)에서 세 명령을 보이게 바꾸면 돼요. |
| D-2 | 설명은 처리기마다 고정 영어 한 줄(`does`)이고 설정 파일과 plan digest에는 넣지 않는다. | 설정 파일은 호스트가 읽는 계약이고 digest는 파일 내용을 묶어요. 설명 줄이 거기 들어가면 문장 수정이 설정 변경으로 보여요. | `does` 필드와 `Handler::purpose()`를 지워요. |
