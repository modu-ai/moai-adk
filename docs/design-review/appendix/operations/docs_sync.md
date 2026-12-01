# `docs-sync`

operation `docs.sync` · 코드 `src/ops/docs_sync.rs`, `src/docs_sync.rs` · SPEC-20261201-docs-harness-v4

`docs-sync [--project DIR]` 는 문서 사이트의 번역이 빠졌거나 낡았는지, README 네 개의 틀과 언어 링크가 맞는지 알려 주는 읽기 전용 명령이다.

## 쪽

내용 폴더는 `<프로젝트>/docs-site/src/content/docs` 이다. 최상위 폴더 `ko`·`ja`·`zh` 밖의 `.md`·`.mdx` 가 영어 원문이고, 번역은 그 세 폴더 아래의 같은 상대 경로다. 번역은 머리말(`---`)의 `source_blob` 에 원문의 git blob ID(16진수 40자 또는 64자, 따옴표는 있어도 없어도 됨)를 적는다. 지금 값은 원문의 CRLF 를 LF 로 바꾼 바이트를 `git hash-object --stdin` 에 넣어 구한다. git 히스토리와 네트워크는 쓰지 않고, 객체 형식은 프로젝트의 저장소를 따른다(저장소 밖이면 SHA-1).

| 상태 | 뜻 | 함께 적는 값 |
| --- | --- | --- |
| fresh | `source_blob` 이 지금 값과 같다 | (목록에 없음) |
| `stale` | 값이 다르다 | `source`, `recorded`, `current` |
| `missing` | 원문은 있는데 번역이 없다 | `source` |
| `unstamped` | 머리말이나 `source_blob` 이 없거나 모양이 틀리다 | `source`, `current`, `reason` |
| `orphaned` | 번역은 있는데 영어 원문이 없다 | |
| `skipped` | 읽지 않았다 | `reason`, 해당하면 `source` |

`skipped` 는 링크, 파일도 폴더도 아닌 항목, 상한을 넘는 파일, 깊이 상한을 넘는 폴더, 읽을 수 없는 파일이나 폴더, UTF-8 이 아닌 번역이나 이름이다. 원문을 읽지 못했으면 있는 번역도 `skipped` 다. 읽지 않은 폴더 아래의 번역은 `missing` 으로 세지 않고 그 폴더 한 항목으로만 남는다.

## README

프로젝트 루트의 `README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md` 를 본다.

- `missing`: 파일이 없거나 읽지 않았다(링크, 상한 초과, UTF-8 아님). 이유는 `detail`.
- `frame`: 코드 블록 밖 `#` 제목의 단계 순서가 `README.md` 와 다르다. 밑줄(`===`, `---`) 제목과 HTML 제목은 보지 않는다. `README.md` 를 읽지 못하면 비교하지 않는다.
- `link`: 나머지 세 README 로 가는 링크가 없다. `](파일)` 과 HTML `href="파일"` 을 인정한다(`./`, `#조각`, 제목 붙은 모양 포함). 코드 블록, 한 줄 안의 인라인 코드, HTML 주석 안의 것은 세지 않는다. 참조형 링크(`[이름]: 파일`)는 인정하지 않는다.

## 답

`result`(`PASS`·`FAIL`), `pages`(`sources`: 영어 원문 수, `translations`: 있어야 하는 번역 가운데 파일이 있는 수), `counts`, `problems`(경로 순, 최대 200개), `omitted`(목록에서 뺀 수), `readmes`(`files`: 읽은 수, `problems`), `writes:false`. `counts` 는 목록에서 뺀 것까지 센다. 경로는 프로젝트 기준 상대 경로다.

fresh 가 아닌 쪽, 읽지 않은 항목, README 문제가 하나라도 있으면 `FAIL` 이고 답을 찍은 뒤 종료 코드 1 이다. 원문이 하나도 없고 README 가 맞으면 `PASS` 다.

## 거절과 한계

내용 폴더가 없거나, 그 폴더나 위 폴더(`docs-site`, `src`, `content`)가 링크이거나 폴더가 아니거나, 아래 항목이 5,000 개를 넘으면 거절한다(종료 1). 파일 하나는 SPEC 상한(256 KiB)까지 읽고, 폴더 깊이는 8 까지다(언어 폴더는 그 안에서 다시 센다). 링크는 따라가지 않는다. 아무것도 쓰지 않는다.
