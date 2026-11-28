# `docs-collect`

operation `docs.collect` · 코드 `src/ops/docs_collect.rs` · SPEC-20261128-docs-capture (조각 2)

`docs-collect [--spec <SPEC id>] [--project DIR]` 는 안내서를 쓰는 쪽에 넘길 글을 모아 보여 주는 읽기 전용 명령이다.

- `blocks`: 사용자 글이 있는 SPEC 마다 하나, SPEC id 순서. `spec`, `title`, `status`, `created`, `where`, `text`. `text` 는 `## Docs` 의 글 그대로이고 템플릿 안내 문장 줄과 앞뒤 빈 줄만 빠진다.
- `where`: `folded`(안내 페이지의 `sources:` 에 있음), `inbox`(수신함 파일이 있음), `spec`(SPEC 에만 있음). 둘 이상이면 앞의 것을 적는다.
- `none`: `## Docs` 가 `none:` 한 줄인 SPEC 과 그 이유.
- `skipped`: 읽지 않은 것과 이유.

`--spec` 은 그 SPEC 하나만 보여 준다. SPEC id 모양이 아니거나 없는 SPEC 이면 거절한다(종료 1). 읽는 한계와 링크 처리는 `docs-status` 와 같다. 아무것도 쓰지 않는다(`writes:false`).
