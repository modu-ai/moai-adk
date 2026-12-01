---
id: SPEC-20261201-docs-harness-v4
title: "moai-adk v4 문서 하네스: 4개 언어 Starlight 사이트, README 4개, 번역 동기 검사"
status: approved
revision: 1
created: 2026-12-01
approval: {by: user, at: 2026-12-01, basis: "리더 세션의 질문 도구에서 사용자가 head a420edb98f 와 digest sha256:af24b693…c59 를 적은 승인 질문에 '이 digest로 승인 (추천)'을 골랐어요. 같은 자리에서 npm 설치는 '허용 (추천)', 나머지 선택은 '모두 기본값 (추천)' (레저 노트 11866)", digest: "sha256:af24b6932dde3b24b6b07a1ffd514efc680af3ecd380b160fa558cc0a1c14c59"}
---

# moai-adk v4 문서 하네스: 4개 언어 Starlight 사이트, README 4개, 번역 동기 검사

## Intent

moai-adk v4의 온라인 문서와 README를 처음부터 다시 설계해요. 영어를 원문으로 두고 한국어·일본어·중국어를 함께 제공해요. 이 SPEC은 뼈대(사이트, 정보 구조, README 틀)와 번역이 빠지거나 낡은 것을 잡는 검사까지예요. 본문은 릴리스 직전의 별도 작업이 실제 코드에 맞춰 채워요. 근거는 같은 폴더의 `research.md`, 쪽별 목적과 다루는 명령은 `ia.md`예요.

## Docs

문서 사이트는 `docs-site/`에 있고 영어(`/`), 한국어(`/ko/`), 일본어(`/ja/`), 중국어 간체(`/zh/`)를 제공해요. README는 `README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md` 네 개이고 서로 연결돼요.

번역이 빠졌거나 영어 원문이 바뀐 것은 `moai docs-sync`로 확인해요. 문제가 있으면 `FAIL`과 종료 코드 1이에요. 번역을 원문에 맞게 고친 뒤에는 `moai docs-stamp docs-site/src/content/docs/ko/start/install.md`처럼 그 쪽만 "확인함"으로 기록해요. 개념으로는 문서 작업 흐름에 속해요.

## Interview

- Q1: 지원 언어는요? → A: "en·ko·ja·zh (추천)" (사용자가 2026-12-01 리더의 질문 도구에서 고름, 카드 본문 기록)
- Q2: 사이트 도구는요? → A: "Starlight 그대로 (추천)"
- Q3: 번역은 어떻게 유지하나요? → A: "영어 원문 + 동기 검사 (추천)". 선택지 글: 영어가 원문이고 Rust 검사(moai 명령)가 빠진 쪽이나 영어 원문보다 오래된 번역을 잡아요.
- Q4: 순서는요? → A: "하네스와 구조는 지금, 내용 완성은 […] (추천)" (생략한 부분은 릴리스 직전 문서 작업의 번호예요). 배포는 사용자가 고를 때까지 하지 않아요.
- Q5: 문서 사이트를 빌드하려고 npm 패키지를 내려받아 설치해도 되나요(설치 스크립트 실행 포함, 워크트리 안, 캐시는 `target/` 아래, Node는 설치된 nvm v24를 그 셸에서만)? → A: "허용 (추천)"
- Q6: D-8(문서 상태 명령과 사이트 연결은 본문 작업 때), D-6(README는 틀과 링크만, ja·zh 추천 링크는 본문 단계), D-2(중국어 간체)를 기본값으로 둘까요? → A: "모두 기본값 (추천)"

## Non-goals

- 본문 완성(릴리스 직전 작업의 몫).
- 배포, 도메인, Vercel, 계정 설정 변경.
- CI 워크플로, 랜딩 게이트, `moai check affected` 연결.
- 이전 세대 문서 사이트와 README의 이식(참고만 해요).
- `docs/guide` 받은편지함을 사이트 쪽과 연결하기(D-8).
- README 번역의 최신성 판정(D-6).

## Requirements

- REQ-1: The documentation site under `docs-site/` shall serve English at the root and Korean, Japanese and Simplified Chinese under `/ko/`, `/ja/` and `/zh/`, with sidebar group labels in each language.
- REQ-2: The documentation site shall hold every page of the information architecture of D-3 as a frame page in all four languages, with each translation recording the blob ID of its English source.
- REQ-3: When the site build runs, the build shall produce the four language routes and one search index per language with Pagefind 1.6.0 or later and Astro telemetry disabled.
- REQ-4 (REQ-3): IF the Node major version is not 24 or the lockfile does not match `package.json`, THEN `npm ci` shall stop with a non-zero exit before any build.
- REQ-5: When `moai docs-sync` runs, the command shall report every page as fresh, stale, missing, unstamped or orphaned against its English source and report the section frame and language links of the four READMEs, writing nothing.
- REQ-6 (REQ-5): IF any page is not fresh, any entry is skipped or any README check fails, THEN `moai docs-sync` shall answer `FAIL` with exit code 1.
- REQ-7 (REQ-5): IF the site content folder is absent, reached through a link or over the entry limit, THEN `moai docs-sync` shall refuse with exit code 1.
- REQ-8: When `moai docs-stamp` is given a translated page, the command shall record the current blob ID of the LF-normalized English source in the front matter of that page only.
- REQ-9 (REQ-8): IF the path is not a translated page, is a link, has no front matter or has no English source, THEN `moai docs-stamp` shall refuse with exit code 1 without writing.
- REQ-10: The four READMEs shall carry the same section frame and a language line that links to the other three.

## Acceptance

Node 명령(AC-3~AC-12)은 `node --version`이 v24인 셸에서 돌려요(AC-3만 예외). 새 Rust 테스트는 아직 없으므로, 필터에 걸린 테스트 수를 함께 적어요. 0개는 증거가 아니에요.

- AC-1 (REQ-1, REQ-2): the SPEC records the research with sources and read times, the information architecture and the site layout, and passes the check. · verify: `moai spec check SPEC-20261201-docs-harness-v4`
- AC-2 (REQ-1): the user approved the SPEC before implementation. · verify: manual: the approval block digest equals the `approval_digest` of `moai spec show SPEC-20261201-docs-harness-v4`, and no implementation commit is older than the approval commit.
- AC-3 (REQ-4): a Node whose major is not 24 and a lockfile that disagrees with `package.json` are refused. · verify: manual: with Node 22, `npm ci --prefix docs-site --cache "$PWD/target/npm-cache"` exits non-zero; with Node 24, the same command on a copy of `docs-site/` under `target/` whose `package.json` names another version exits non-zero; both outputs are quoted.
- AC-4 (REQ-3): the install succeeds from the lockfile. · verify: `npm ci --prefix docs-site --cache "$PWD/target/npm-cache"`
- AC-5 (REQ-3): the build succeeds. · verify: `npm run --prefix docs-site build`
- AC-6 (REQ-1, REQ-3): the four language routes exist. · verify: `test -f docs-site/dist/index.html && test -f docs-site/dist/ko/index.html && test -f docs-site/dist/ja/index.html && test -f docs-site/dist/zh/index.html`
- AC-7 (REQ-3): there is one search index per language. · verify: `jq -e '(.languages|keys|map(ascii_downcase)|sort)==["en","ja","ko","zh-cn"]' docs-site/dist/pagefind/pagefind-entry.json`
- AC-8 (REQ-3): every index holds pages. · verify: `jq -e '[.languages[].page_count]|all(.>0)' docs-site/dist/pagefind/pagefind-entry.json`
- AC-9 (REQ-3): the locked Pagefind is 1.6.0 or later. · verify: `jq -e '[.packages|to_entries[]|select(.key|endswith("node_modules/pagefind"))|.value.version|split(".")|map(tonumber)]|length>0 and all(. >= [1,6,0])' docs-site/package-lock.json`
- AC-10 (REQ-3): the build script turns telemetry off. · verify: `jq -e '.scripts.build|contains("ASTRO_TELEMETRY_DISABLED=1")' docs-site/package.json`
- AC-11 (REQ-1, REQ-3): the language switcher and search work in each of the four languages. · verify: manual: `npm run --prefix docs-site preview`, then in a browser one language switch and one query per language; URL, query and result count are recorded.
- AC-12 (REQ-2): all frame pages are present and fresh. · verify: `cargo run --locked --offline --bin moai -- docs-sync --project . | jq -e '.result.result=="PASS" and .result.pages.sources==25 and .result.pages.translations==75'`
- AC-13 (REQ-5, REQ-6): a page missing in a language fails the check. · verify: `cargo nextest run --locked --offline --test docs_sync_cli -E 'test(missing_page_in_a_language_fails)'`
- AC-14 (REQ-5, REQ-6): a translation made from an older English source is stale. · verify: `cargo nextest run --locked --offline --test docs_sync_cli -E 'test(older_translation_is_stale)'`
- AC-15 (REQ-5): a fresh tree passes, a CRLF source hashes like its LF form, and nothing is written. · verify: `cargo nextest run --locked --offline --test docs_sync_cli -E 'test(fresh_tree_passes_and_writes_nothing) + test(crlf_source_hashes_like_lf)'`
- AC-16 (REQ-6): unstamped, orphaned, linked and oversized entries are not passed. · verify: `cargo nextest run --locked --offline --test docs_sync_cli -E 'test(unstamped_and_orphaned_pages_fail) + test(linked_or_oversized_entry_is_not_passed)'`
- AC-17 (REQ-7): an absent or linked content folder and a folder over the entry limit are refused. · verify: `cargo nextest run --locked --offline --test docs_sync_cli -E 'test(absent_or_linked_site_root_is_refused) + test(too_many_entries_are_refused)'`
- AC-18 (REQ-8): the stamp changes only the named page and a stamped page reads fresh. · verify: `cargo nextest run --locked --offline --test docs_sync_cli -E 'test(stamp_writes_only_that_page)'`
- AC-19 (REQ-9): bad stamp targets are refused and nothing is written. · verify: `cargo nextest run --locked --offline --test docs_sync_cli -E 'test(stamp_refuses_bad_targets)'`
- AC-20 (REQ-5, REQ-8): the command help rules hold for the two new commands. · verify: `cargo nextest run --locked --offline --bin moai -E 'test(operations_doc_matches_code) + test(help_table_names_every_command_once) + test(every_command_has_examples) + test(every_one_line_about_follows_the_rule) + test(every_argument_is_described)'`
- AC-21 (REQ-5, REQ-8): the help layout matches the golden files. · verify: `cargo nextest run --locked --offline --test help_layout`
- AC-22 (REQ-5): the new tests failed before the change. · verify: manual: the RED run output is recorded and quoted in the READY note.
- AC-23 (REQ-5, REQ-6, REQ-10): a different section frame and a missing language link are caught. · verify: `cargo nextest run --locked --offline --test docs_sync_cli -E 'test(readme_frame_and_links_are_checked)'`
- AC-24 (REQ-10): the four real READMEs pass. · verify: `cargo run --locked --offline --bin moai -- docs-sync --project . | jq -e '.result.readmes.files==4 and (.result.readmes.problems|length)==0'`
- AC-25 (REQ-10): the README sentences that existing tests fix still hold. · verify: `cargo nextest run --locked --offline --test docs_installer_paths --test host_small_fixes_cli`
- AC-26 (REQ-10): the README ledger wording still holds. · verify: `cargo nextest run --locked --offline --test product_cli -E 'test(card_ledger_wording_readme_says_cards_and_keeps_the_gate)'`

## Scope

- write: `.moai/specs/SPEC-20261201-docs-harness-v4/**`, `docs/guide/_inbox/SPEC-20261201-docs-harness-v4.md`
- write: `docs-site/**`
- write: `README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md`
- write: `src/docs_sync.rs`, `src/ops/docs_sync.rs`, `src/ops/docs_stamp.rs`, `src/main.rs`, `tests/docs_sync_cli.rs`
- write: `docs/design-review/appendix/operations/docs_sync.md`, `docs/design-review/appendix/operations/docs_stamp.md`
- line lease only (shared files): `src/lib.rs`, `src/help.rs`, `tests/fixtures/help/all.txt`, `tests/fixtures/help/all-60.txt`, `tests/fixtures/help/all-80.txt`, `tests/fixtures/help/all-dumb.txt`, and `tools/repo_scans.json` only when a new test file must be registered (no scope change of an existing scan)
- read-only: `src/docs_capture.rs`, `src/ops/check_tree.rs`, `src/identity.rs`, `docs/guide/`
- forbidden: `.github/**`, `CLAUDE.md`, `skills/**`, `Cargo.toml`, `Cargo.lock`, the real HOME and real settings, any deployment or account change

## Plan

사이트 배치(요약, 쪽 목록은 D-3과 `ia.md`):

- `docs-site/{package.json, package-lock.json, .nvmrc, .npmrc, .gitignore, astro.config.mjs, tsconfig.json}` (`.nvmrc`는 `24`, `package.json`의 `engines`는 `^24`, `.npmrc`는 `engine-strict=true`만, `pagefind`는 `overrides`로 고정)
- `docs-site/src/content.config.ts` (번역 frontmatter 필드 `source_blob` 추가)
- `docs-site/src/content/docs/<쪽>.md` (영어), `docs-site/src/content/docs/{ko,ja,zh}/<쪽>.md`
- 사이드바 그룹: Start, Concepts, Workflow, Setup, Help, Reference (그룹마다 autogenerate, 라벨 4개 언어)
- 틀 페이지: `title`·`description`·`sidebar.order` frontmatter, 목적 한 문장, "이 쪽에서 다루는 것" 목록, 해당하면 명령 이름 목록, "작성 예정" 상태 절. 카드 번호, 철회한 host 이름, 없는 파일 링크는 쓰지 않아요.

순서:

1. 승인 뒤 카드의 write scope를 넓히고, 라인 리스 파일은 쓸 때만 받아요.
2. `docs-sync` RED 테스트 → 구현(`tests/docs_sync_cli.rs`, `src/docs_sync.rs`, `src/ops/docs_sync.rs`, `src/main.rs` 종료 코드 분기, help, 골든, 설명 조각). blob ID는 `git hash-object --stdin`에 LF로 바꾼 바이트를 넣어 계산해요. 새 crate는 없어요.
3. `docs-stamp` RED 테스트 → 구현.
4. README 4개를 한 커밋으로(새 링크가 깨지지 않게). `README.md`의 언어 줄은 `**`로 시작해야 해요(CI 전용 테스트가 설명 문장을 그렇게 찾아요).
5. 사이트 뼈대와 색인 쪽 → lockfile 생성(`npm install --prefix docs-site --cache "$PWD/target/npm-cache"`) → 25쪽 × 4개 언어 → `docs-stamp`로 번역 75쪽 기록.
6. Node 빌드, 실제 트리 `docs-sync`, 브라우저 확인.
7. `moai docs-inbox`, `## Result`, `cargo fmt --all`, 커밋(`moai trailers`), `moai check affected --card`, READY.

## Risks

- 한국어 검색: Pagefind에 한국어 어간 추출과 단어 분리가 없어요. 검색 품질은 확인되지 않았고 AC-11의 질의 기록으로만 보여요.
- `@astrojs/markdown-remark` peer를 따로 고정해야 할 수 있고, `docsLoader` 설정과 `engine-strict`의 거절 동작은 설치 전이라 확인하지 않았어요.
- npm 공급망이 저장소에 새로 들어와요. lockfile을 커밋하고 버전을 고정해요. 설치 스크립트가 실행돼요(D-7).
- CI에 Node 단계가 없고 `check affected`는 사이트를 빌드하지 않아, 랜딩 뒤 사이트가 깨져도 자동으로 알 수 없어요.
- 읽지 않고 `docs-stamp`만 해도 `fresh`가 돼요. 영어 원문의 오타 수정도 번역을 `stale`로 만들어요.
- 빌드 스크립트의 환경 변수 접두 형식은 POSIX 셸 전용이에요. Windows 빌드는 주장하지 않아요.
- `docs-sync`는 제품 명령이지만 이 폴더 구조와 네 언어를 전제해요. 다른 프로젝트에서는 거절해요.
- tier는 floor 목록으로는 1이에요(`.github/`, 삭제, 게이트, HOME 변경 없음). 새 도구와 새 최상위 폴더 때문에 승인 SPEC을 둬요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 사이트는 새 최상위 폴더 `docs-site/`에 둬요. `docs/` 아래는 쓰지 않아요 | `docs/**`를 훑는 테스트가 `node_modules`까지 읽게 돼요(추론). 2026-11-09 결정의 폴더 이름과 같아요 | 폴더 이동 커밋 |
| D-2 | 영어는 root(`/`), 번역은 `/ko/`·`/ja/`·`/zh/`, `zh`는 중국어 간체(`zh-CN`). `site` 값은 도메인을 고를 때까지 비워서 canonical·hreflang·sitemap이 없어요 | Starlight root locale, README 파일 이름 `README.zh.md`와 URL을 맞춤 | `astro.config.mjs`와 폴더 이름 변경 |
| D-3 | 정보 구조는 25쪽: `index`; `start/install`, `start/first-run`, `start/migrate-from-go`; `concepts/how-it-works`, `concepts/agentic-git-flow`; `workflow/project-setup`, `workflow/spec-and-tdd`, `workflow/cards`, `workflow/team`, `workflow/verify`, `workflow/review-and-merge`, `workflow/docs`; `setup/sessions`, `setup/keys-and-models`, `setup/host-settings`, `setup/update`, `setup/worktrees`, `setup/code-map`; `help/diagnose`, `help/cleanup`, `help/glossary`; `reference/github`, `reference/commands`, `reference/files` | 사용자가 하는 일의 순서(시작 → 개념 → 작업 → 설정 → 문제 해결 → 참조)로 새로 설계. Agentic Git Flow 개념 쪽과 용어 풀이는 릴리스 문서 기준이 요구해요 | 쪽 추가·삭제와 SPEC 개정 |
| D-4 | 낡음은 시각이 아니라 내용으로 판정해요: 번역에 영어 원문(LF 정규화)의 git blob ID를 적고 지금 값과 다르면 `stale` | 커밋 시각 비교는 전체 히스토리가 필요하고 squash·rebase에서 답이 달라져요(`research.md` 4절) | 판정 방식을 바꾸는 새 SPEC |
| D-5 | 명령은 읽기 전용 `moai docs-sync`(문제가 있으면 종료 코드 1)와 한 쪽만 쓰는 `moai docs-stamp`예요. CI와 랜딩에는 연결하지 않아요 | 새 막는 검사는 관찰부터 | 명령 제거 커밋 |
| D-6 | README는 지금의 절 구조와 테스트가 고정한 문장을 유지하고 언어 줄을 더해요. ja·zh는 같은 틀에 짧은 번역문이에요. README는 틀과 링크만 검사하고 최신성은 판정하지 않아요. z.ai 추천 링크는 ja·zh에 지금 넣지 않아요 | 카드 기준 4는 틀과 링크예요. 지금 영어와 한국어 본문이 서로 달라 "최신"이라고 기록할 수 없어요. 추천 링크의 언어 확대는 내용 단계의 결정 | README 커밋 되돌리기 |
| D-7 | Node 24(이미 설치된 nvm 버전을 그 셸에서만 사용, 전역 설정 변경 없음), `astro` 7.4.13·`@astrojs/starlight` 0.43.2·`pagefind` 1.6.0 고정과 lockfile 커밋, 텔레메트리 끔, npm 캐시는 `target/npm-cache`. 승인은 npm 레지스트리에서 패키지를 내려받고 설치 스크립트를 실행하는 것을 포함해요 | `astro` 7.4.13은 Node 22.23.4 이상. v24는 LTS(2028-04-30까지) | `docs-site/` 삭제 커밋 |
| D-8 | `docs-status`·`docs-collect`가 사이트 쪽의 `sources:`를 읽는 연결은 이 SPEC에 넣지 않아요 | 카드 기준에 없고 기존 기능의 동작을 바꿔요. 본문을 채우는 작업이 필요할 때 정해요 | 후속 SPEC |
| D-9 | 배포, 도메인, Vercel, CI 워크플로는 하지 않아요 | 2026-12-01 사용자 선택, 2026-11-10 게시 보류 | 사용자의 별도 선택 |

## Result

아래 명령은 커밋 `e48a60931f`의 워크트리에서 돌렸어요(2026-12-01, macOS arm64). Node 명령은 nvm의 v24.22.1을 그 명령에만 `PATH`로 넣었고, npm 사용자·전역 설정은 워크트리 안의 빈 파일로 돌렸어요.

- AC-1: met — `moai spec check SPEC-20261201-docs-harness-v4`: errors 0, warnings 0. 조사는 `research.md`, 정보 구조는 `ia.md`, 사이트 배치는 Plan에 있어요.
- AC-2: met — `moai spec show`의 `approval_digest`가 승인 블록의 `sha256:af24b693…c59`와 같아요. 구현 커밋은 모두 승인 커밋 `583130dcce` 뒤예요(첫 구현 커밋 `b8ccca26de`).
- AC-3: met — Node v22.14.0의 `npm ci`는 exit 1 `EBADENGINE` `Required: {"node":"^24"}`. `target/` 아래 복사본의 `astro`를 7.4.12로 바꾼 `npm ci`(Node 24)는 exit 1 `Invalid: lock file's astro@7.4.13 does not satisfy astro@7.4.12`.
- AC-4: met — `npm ci --prefix docs-site --cache "$PWD/target/npm-cache"`: exit 0, `added 270 packages`.
- AC-5: met — `npm run --prefix docs-site build`: exit 0, `101 page(s) built`, `Found 101 HTML files`.
- AC-6: met — 네 `index.html`의 `test -f`: exit 0.
- AC-7: met — `jq -e` 언어 키 비교: `true`(en, ja, ko, zh-cn).
- AC-8: met — `jq -e` page_count: `true`(언어마다 25).
- AC-9: met — lockfile의 pagefind 1.6.0, `jq -e`: `true`.
- AC-10: met — build 스크립트의 `ASTRO_TELEMETRY_DISABLED=1`, `jq -e`: `true`.
- AC-11: met — `npm run --prefix docs-site preview`(`http://localhost:4321`) 뒤 브라우저(Playwright)에서 언어 선택기로 바꿔 가며 질의했어요: `/` `worktree` → 1건(`/setup/worktrees/`), `/ko/` `워크트리` → 1건(`/ko/setup/worktrees/`), `/ja/` `ワークツリー` → 1건(`/ja/setup/worktrees/`), `/zh/` `工作树` → 1건(`/zh/concepts/how-it-works/`; 중국어 쪽은 worktree를 영어로 써서 이 질의는 worktrees 쪽을 찾지 않았어요), 마지막에 English로 돌아와 `/`.
- AC-12: met — `cargo run … docs-sync --project . | jq -e`: `true`(sources 25, translations 75, fresh 75).
- AC-13: met — `missing_page_in_a_language_fails` 1 passed.
- AC-14: met — `older_translation_is_stale` 1 passed.
- AC-15: met — `fresh_tree_passes_and_writes_nothing`, `crlf_source_hashes_like_lf` 2 passed.
- AC-16: met — `unstamped_and_orphaned_pages_fail`, `linked_or_oversized_entry_is_not_passed` 2 passed.
- AC-17: met — `absent_or_linked_site_root_is_refused`, `too_many_entries_are_refused` 2 passed.
- AC-18: met — `stamp_writes_only_that_page` 1 passed.
- AC-19: met — `stamp_refuses_bad_targets` 1 passed.
- AC-20: met — `--bin moai`의 help 규칙 테스트 5 passed.
- AC-21: met — `help_layout` 11 passed.
- AC-22: met — 구현 전 RED: `docs-sync` `9 tests run: 0 passed, 9 failed`(`error: unrecognized subcommand 'docs-sync'`), `docs-stamp` `11 tests run: 9 passed, 2 failed`(`unrecognized subcommand 'docs-stamp'`).
- AC-23: met — `readme_frame_and_links_are_checked` 1 passed.
- AC-24: met — `cargo run … docs-sync --project . | jq -e`: `true`(readmes 4, 문제 0).
- AC-25: met — `docs_installer_paths`, `host_small_fixes_cli` 25 passed.
- AC-26: met — `card_ledger_wording_readme_says_cards_and_keeps_the_gate` 1 passed.

Plan과 다른 점:

- `docs-site/.npmrc`에 `engine-strict=true`와 함께 `ignore-scripts=true`를 더했어요(리더 결정, 레저 노트 11906). 첫 `npm install`에서 선택 의존성 `fsevents`의 레지스트리 설치 스크립트(`node-gyp rebuild`)가 실행됐다가 실패했고, 같은 구간에 워크트리 밖 `~/Library/Caches/node-gyp/24.22.1`이 써졌어요(레저 노트 11905). `node-gyp`이 Python을 실행했을 가능성은 추정이고 관측하지 못했어요. 이 설정으로 `npm ci`와 빌드가 통과했고 그 폴더의 시각은 바뀌지 않았어요. 처음 의존성을 해석하는 `npm install` 경로에서 막는지는 다시 돌려 확인하지 않았어요.

남은 것:

- 본문은 쓰지 않았어요(틀 페이지). 번역과 ja·zh README는 원어민 검토를 받지 않았어요.
- `favicon.svg`가 없어 브라우저가 404를 한 번 기록해요.
- 한국어 검색은 한 단어 질의만 확인했어요.
- Linux와 Windows에서는 돌리지 않았어요.
