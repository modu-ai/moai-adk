---
id: SPEC-20261214-lane-tool-only-edits
title: "레인은 추적 파일을 파일 도구로만 고쳐요"
status: approved
revision: 1
created: 2026-12-14
approval:
  by: user
  at: 2026-12-14
  basis: "사용자 선택 '추천값대로 승인 (권장)'(D-1~D-4 추천값). 리더 USER-DECISION 노트 15185와 결정 로그 643행(11:03 KST). 레인은 옮기기 전에 head ca7280560b에서 moai spec show로 같은 approval_digest를 확인했고, 그 선택을 직접 보지는 않았어요."
  digest: "sha256:6374ced4597831299db9dd8689864cc507ac928e7d67b93ef11db9a1ea715d19"
---

# 레인은 추적 파일을 파일 도구로만 고쳐요

## Intent

bypass 모드에서 레인이 소스 파일을 `perl -pi`, `sed -i`, `python3`로 고친 일이 다른 프로젝트에서 관찰됐어요(카드 C-1092 본문). 호스트는 간단한 수정은 셸로 해도 된다고 안내하는데, moai 지시문에는 세션 자신이 지켜야 할 금지 줄이 없어요. 셸 치환은 일치하는 곳이 없으면 조용히 아무것도 바꾸지 않고, 여러 곳에 있으면 뜻하지 않은 줄까지 바꿔요. 이 변경은 그 규칙을 모든 세션과 base agent, 배차문에 적어요.

## Docs

읽는 사람은 레인과 base agent예요. 추적되는 파일은 호스트의 파일 도구(Write, Edit)로만 바꿔요. `target/`와 임시 파일(카드 노트 원문, 스크래치)은 예외예요. 예: `sed -i`로 함수 이름을 바꾸는 대신 Edit로 바꿔요. 이 규칙은 셸 수정을 허용하는 호스트 안내보다 우선해요.

## Non-goals

- PreToolUse 훅으로 Bash의 `sed -i`·리다이렉트를 막는 기계 가드(D-1). 이번에는 지시문만 바꿔요.
- 파일 읽기와 검색 방식. 셸 `grep` 검색과 읽기 명령은 지금 규칙 그대로예요(D-2).
- `next-flow.md` 본문(D-4).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The core rules shall state that a tracked file is changed only with the host's file tools (Write, Edit), never by a shell command such as `sed -i`, `perl -pi`, an awk rewrite, a `>` or `>>` redirect, a `python -c` write or a heredoc.
- REQ-2: The rule shall exempt `target/` and temporary files.
- REQ-3: The rule shall state that it overrides a host hint that allows shell file edits.
- REQ-4: The rule shall allow a project command that writes files as its job, among them `git` (a patch applied under a line lease included), a formatter such as `cargo fmt` and `moai`.
- REQ-5: When a session finds that it changed a tracked file by a shell command, the rule shall require it to read `git diff` for unintended lines and to note the edit on the card. · failure: none — 지시문 규칙이에요.
- REQ-6: The AGENT route, `moai-impl`, `moai-docs` and the dispatch template shall each carry the rule or name core rule 26.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5): `core-rules.md`의 규칙 26이 금지 명령, 예외, 우선순위, 허용 명령, 확인 절차를 담고 상한 6400바이트 안이에요 · verify: `cargo test --locked --offline --test core_rules_2876`
- AC-2 (REQ-6): AGENT 라우트, `agents/impl.md`, `agents/docs.md`, `team-messages.md`의 배차 줄에 규칙이 있다는 것을 테스트가 확인해요 · verify: `cargo test --locked --offline --test core_rules_2876`
- AC-3 (REQ-6): 스킬 본문 스캔과 크기 상한이 그대로 통과해요 · verify: `cargo test --locked --offline --test next_flow_skill_scan`
- AC-4 (REQ-1): 카드 체크가 `result=PASS`예요 · verify: `moai card ci-check <card> --generation <g>`

## Scope

- write: `.moai/specs/SPEC-20261214-lane-tool-only-edits/`, `skills/moai/references/internal/core-rules.md`, `skills/moai/workflows/agent.md`, `skills/moai/references/flows/team-messages.md`, `agents/impl.md`, `agents/docs.md`, `tests/core_rules_2876.rs`
- line-lease: `skills/moai/references/source-manifest.json`
- line-lease: `tools/repo_scans.json` (새 테스트가 `agents/`를 읽어서 스캔 표의 `reads-shipped-files`에 등록해요)
- read-only: `skills/moai/references/flows/next-flow.md`, `tests/next_flow_skill_scan.rs`
- forbidden: `src/`

## Plan

1. `tests/core_rules_2876.rs`에 상한 6400과 다섯 곳의 규칙 존재 확인을 먼저 쓰고 실패를 확인해요.
2. `core-rules.md`에 규칙 26(영어)을 넣고, 나머지 네 곳에 규칙이나 “core rule 26” 참조를 넣어요.
3. `source-manifest.json`의 sha256을 line lease로 갱신해요.
4. 카드 체크 뒤 제출해요. 설치본 갱신과 mo.ai.kr 리더 알림은 리더가 해요.

## Risks

- 지시문만으로는 막지 못해요. 같은 일이 다시 관찰되면 D-1의 가드를 만드는 카드를 열어요.
- `core-rules.md`는 지금 상한 6016바이트를 다 써서 상한을 올려야 해요(D-3). 약화 테스트 검사가 이 head를 보류할 수 있어요.

## Interview

- Q1: 이 문제로 카드를 열고 어디까지 금지할까요? → A: “카드 열기, 추적 파일만 (권장)” (mo.ai.kr 리더가 전한 moai-adk 사용자 선택, 카드 C-1092 본문, 2026-12-14)
- Q2: SPEC의 D-1부터 D-4까지 추천값으로 승인할까요? → A: “추천값대로 승인 (권장)” (리더 USER-DECISION 노트 15185, 2026-12-14 11:03 KST)

## Result

- AC-1: met — `core_rules_2876` 7/7. 규칙 26은 `## File edits` 아래에 있고 `core-rules.md`는 6398/6400바이트예요.
- 리뷰 뒤 수정(리더 결정): 규칙 26의 허용 명령이 `git`·`cargo fmt`·`moai` 셋으로만 읽혀서, REQ-4대로 프로젝트의 자체 명령(빌드·테스트·포맷·코드 생성·`git`·`moai`)으로 넓혔어요.
- AC-2: met — 같은 7/7의 `tracked_files_are_changed_with_the_file_tools_only`
- AC-3: met — 다섯 파일을 읽는 테스트 타깃 19개 226/226(`next_flow_skill_scan` 포함)
- AC-4: not_run — 카드 체크는 제출할 때 돌려요.
- 가드 뮤턴트 5개: 다섯 파일에서 규칙을 하나씩 빼면 새 테스트가 exit 101로 실패해요.
- 규칙 26을 `## Working`의 6번 뒤에 두면 번호 순서 테스트가 실패해서, 새 제목 `## File edits` 아래 25번 뒤에 뒀어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | PreToolUse 가드는 이번에 넣지 않고 다음으로 미뤄요 | 레인 추천. 임의의 셸에서 쓰기 대상이 추적 파일인지 판정해야 해서 오탐이 레인을 멈출 수 있고, 훅은 green tip에서 설치해야 효과가 나요. 오늘 배포 범위를 작게 잡는다는 리더 배차와도 맞아요 | 가드 카드를 열어 `src/hook_guards`에 넣어요 |
| D-2 | 금지는 파일을 바꾸는 일에만 적용해요. 읽기와 검색은 그대로예요 | 레인 추천. 카드 제목과 사용자 선택(“추적 파일만”)은 수정 문제를 가리키고, AGENT 라우트는 검색에 셸 `grep`을 쓰라고 해요 | 규칙 26에 읽기 금지를 더해요 |
| D-3 | `core-rules.md` 상한을 6016에서 6400바이트로 올려요 | 레인 추천. 기존 규칙을 줄이면 규칙 뜻이 바뀔 수 있고, 이 상한은 SPEC으로 올려 온 전례가 있어요 | 상한을 되돌리고 다른 규칙을 줄여요 |
| D-4 | 배차 문구는 `team-messages.md`의 Dispatch 줄에 넣고 `next-flow.md`는 고치지 않아요 | `next-flow.md`는 상한까지 11바이트만 남았고, 배차 형식은 `team-messages.md`에 있어요 | `next-flow.md`를 줄여 한 줄을 넣어요 |
