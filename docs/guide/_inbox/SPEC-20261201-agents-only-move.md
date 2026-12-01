---
spec: SPEC-20261201-agents-only-move
title: "AGENTS 파일만 CLAUDE 파일로 옮기고 import 줄을 지우는 경로"
created: 2026-12-01
sha256: 074dda215aad83369a7f8a7df507c07f22ae433b9e098639783e830b5405bd28
---

- `CLAUDE.md` 가 AGENTS 파일을 import 하는 프로젝트에서 `move` 를 고르면, 원본 글이 `CLAUDE.md`·`CLAUDE.local.md` 로 복사되고 import 줄이 지워져요. 원본은 남아요.
- 원본 삭제는 지금처럼 따로 `remove-originals` 를 승인해야 해요. 지운 바이트는 receipt 에 남고 되돌릴 수 있어요.
- import 가 다른 글과 한 줄에 있으면 `move` 가 그 파일과 줄을 알려 주고 아무것도 쓰지 않아요. 그 줄을 고친 뒤 다시 보면 돼요.
- 옛 Go 도구가 만든 `CLAUDE.md` 에서는 직접 명령 `moai agents-merge-plan --pick move` 로 같은 일을 해요. `claude-md` 의 `replace`·`leave` 선택은 그대로 남고 local-rules 는 옮겨지지 않아요.
- 예: `@AGENTS.md` 와 `@AGENTS.local.md` 두 줄이 있는 프로젝트에서 `move` 를 적용하면 두 줄이 없어지고, 이어서 `remove-originals` 를 승인하면 원본 둘이 지워져요.
- 속하는 개념: `moai update` 의 AGENTS 파일 선택.
