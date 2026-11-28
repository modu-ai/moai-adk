# `docs-status`

operation `docs.status` · 코드 `src/ops/docs_status.rs` · SPEC-20261128-docs-capture (조각 2)

`docs-status [--project DIR]` 는 안내서에 아직 접히지 않은 것을 알려 주는 읽기 전용 명령이다.

- `unfolded`: `docs/guide/_inbox/*.md` 항목 가운데 어느 안내 페이지의 머리말 `sources:` 에도 그 SPEC 이 없는 것(`spec`, `title`, `path`).
- `missing`: `## Docs` 에 사용자 글이 있는데 수신함에도 없고 어느 페이지의 `sources:` 에도 없는 SPEC(`spec`, `title`). 안내 문장뿐이거나 `none:` 인 SPEC 은 세지 않는다.
- `skipped`: 읽지 않은 것과 이유(링크, 너무 큰 파일, 읽을 수 없는 SPEC 등).

**`sources:`.** `docs/guide` 아래(`_inbox` 제외) `.md` 페이지의 `---` 머리말에서만 읽는다. `[a, b]` 한 줄 모양과 `- a` 여러 줄 모양을 받는다.

**읽는 한계.** 링크는 따라가지 않는다. 파일 하나는 SPEC 상한(256 KiB)까지, `docs/guide` 아래 항목은 5,000 개까지(넘으면 거절), 폴더 깊이는 8 까지다. `docs` 나 `docs/guide`, `_inbox` 자체가 링크이면 거절한다.

아무것도 쓰거나 만들지 않는다(`writes:false`). `docs/guide` 가 없으면 `unfolded` 는 비고 종료 코드 0 이다.
