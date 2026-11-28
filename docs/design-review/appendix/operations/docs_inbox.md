# `docs-inbox`

operation `docs.inbox` · 코드 `src/ops/docs_inbox.rs` · SPEC-20261128-docs-capture (조각 2)

`docs-inbox <SPEC id> [--project DIR]` 는 SPEC 의 `## Docs` 글을 안내서 수신함 파일 `docs/guide/_inbox/<SPEC id>.md` 로 쓴다. 파일은 설명하는 변경과 함께 커밋한다.

**파일 모양.** 머리말은 `spec`, `title`, `created`, `sha256`(아래 글의 SHA-256) 넷이고 `status` 는 없다(나중에 상태가 바뀌어도 파일이 낡아 보이지 않게). 머리말 뒤 빈 줄 하나, 이어서 절의 글이 그대로 오고 줄바꿈 하나로 끝난다. 다른 것은 넣지 않는다. 같은 SPEC 으로 다시 돌리면 같은 바이트이고 `changed:false` 이다.

**글이 되는 것.** `## Docs` 절에서 `spec new` 템플릿의 안내 문장과 똑같은 줄(양끝 공백 제외)을 빼고, 앞뒤 빈 줄을 뗀 나머지다. 남는 것이 없으면 글이 없는 것이고, `none:` 한 줄뿐이면 사용자에게 바뀌는 것이 없는 것이다.

**거절(종료 1, 아무것도 쓰지 않음).** SPEC id 모양이 아니거나 SPEC 이 없을 때, `## Docs` 가 없거나 글이 없거나 `none:` 일 때, `created` 날짜가 없을 때, `docs`·`docs/guide`·`docs/guide/_inbox`·대상 파일이 심볼릭 링크이거나 기대한 종류가 아닐 때. 오류 글은 `docs-inbox refused:`, `docs refused:`(읽을 수 없는 SPEC) 또는 `spec not found:` 로 시작한다.

**쓰는 방식.** 없는 폴더는 만든다. 같은 폴더에 새 임시 파일을 만들어 쓰고 이름을 바꾼다. 실패하면 이 실행이 만든 임시 파일만 지운다. 폴더를 확인한 뒤에 다른 프로세스가 링크로 바꾸는 경쟁까지는 막지 않는다(자기 작업 트리에서 쓰는 명령이다).

**결과.** `spec`, `path`, `file_sha256`(쓴 파일 전체의 SHA-256), `changed`, `writes`.
