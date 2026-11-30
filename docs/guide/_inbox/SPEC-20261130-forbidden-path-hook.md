---
spec: SPEC-20261130-forbidden-path-hook
title: "금지 경로 패턴에 닿는 도구 호출을 PreToolUse 훅으로 거부해요"
created: 2026-11-30
sha256: 3cfcf94af5c7df7c95aa3c9b4927e2961d8b605488aafefcb9fedc2b3fb4c5d6
---

랜딩한 뒤 사용자가 읽는 내용이에요.

- 프로젝트 프로필(`.moai/project.yaml`)에 `forbidden_paths` 를 적으면 Claude Code 의 도구 실행 전 훅이 그 경로를 부르는 `Read`·`Grep`·`Glob`·`Bash` 호출을 잡아요. `find`·`du`·재귀 `ls` 가 세션 체크아웃과 임시 폴더 밖이나 금지 경로로 가는 길목에서 시작하거나, 시작 경로를 읽을 수 없을 때도 잡아요.
- `mode` 가 `observe`(적지 않으면 이 값)면 `would_block` 줄로 기록만 하고 통과시켜요. `enforce` 면 거절해요.
- 예: `"forbidden_paths": {"patterns": ["website-handoff*", "target/migration-reports"], "mode": "enforce"}`
- 명령 글만 읽어서 모든 접근을 막지는 못해요. 키가 없는 프로젝트의 답은 전과 같아요.
- 훅을 이미 설치한 프로젝트는 `moai update`(또는 `hooks-plan` 뒤 `hooks-apply`)로 설정을 다시 써야 `Read`·`Grep`·`Glob` 까지 잡아요. `moai update` 는 훅을 새로 설치하지 않아요.
- 속하는 개념: 호스트 훅.
