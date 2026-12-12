---
id: SPEC-20261201-docs-harness-v4
title: "moai-adk v4 문서 하네스: 4개 언어 Starlight 사이트, README 4개, 번역 동기 검사"
status: approved
revision: 3
created: 2026-12-01
approval: {by: user, at: 2026-12-01, basis: "리더 세션의 질문 도구에서 사용자가 커밋 46ba67bfc9 와 digest sha256:0a00bb5e…529b 를 적은 개정 3 승인 질문에 '이 digest로 승인 (추천)'을 골랐어요(레저 노트 11925). 앞선 선택(D-10~D-19는 모두 ①, QA 대상은 로컬 빌드, 푸터 문구에 라이선스 표기)은 레저 노트 11923", digest: "sha256:0a00bb5e5dea1f37d6ec86c56f3098c812b5c1578e4b9167f22aac5ae165529b"}
---

# moai-adk v4 문서 하네스: 4개 언어 Starlight 사이트, README 4개, 번역 동기 검사

## Intent

moai-adk v4의 온라인 문서와 README를 처음부터 다시 설계해요. 영어를 원문으로 두고 한국어·일본어·중국어를 함께 제공해요. 이 SPEC은 뼈대(사이트, 정보 구조, README 틀)와 번역이 빠지거나 낡은 것을 잡는 검사까지예요. 본문은 릴리스 직전의 별도 작업이 실제 코드에 맞춰 채워요. 근거는 같은 폴더의 `research.md`, 쪽별 목적과 다루는 명령은 `ia.md`예요.

## Docs

문서 사이트는 `docs-site/`에 있고 영어(`/`), 한국어(`/ko/`), 일본어(`/ja/`), 중국어 간체(`/zh/`)를 제공해요. README는 `README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md` 네 개이고 서로 연결돼요.

번역이 빠졌거나 영어 원문이 바뀐 것은 `moai docs-sync`로 확인해요. 문제가 있으면 `FAIL`과 종료 코드 1이에요. 번역을 원문에 맞게 고친 뒤에는 `moai docs-stamp docs-site/src/content/docs/ko/start/install.md`처럼 그 쪽만 "확인함"으로 기록해요. 개념으로는 문서 작업 흐름에 속해요.

개정 2부터 사이트의 모든 쪽(404 포함) 아래에는 모두의AI 로고와 "Copyleft 모두의AI(MoAI) · Apache-2.0" 문구가 있어요. 푸터는 `docs-site/src/components/Footer.astro`, 로고 파일은 `docs-site/src/assets/`, 강조색·제목 크기·한국어 줄바꿈은 `docs-site/src/styles/moai.css`, 검색 창 문구는 `docs-site/src/content/i18n/`의 `ko.json`·`ja.json`·`zh-CN.json`(파일 이름은 언어 태그예요), 없는 주소 화면은 `docs-site/src/pages/404.astro`에서 고쳐요. 404 화면은 `src/content/docs/404.md`로 만들지 않아요. `moai docs-sync`가 그것을 번역이 필요한 쪽으로 세기 때문이에요. 첫 화면의 바로 가기 버튼은 언어마다 `index.md`에 그 언어의 경로로 적고, 영어 `index.md`를 고치면 번역 세 쪽을 맞춘 뒤 `moai docs-stamp`로 다시 기록해요.

## Interview

- Q1: 지원 언어는요? → A: "en·ko·ja·zh (추천)" (사용자가 2026-12-01 리더의 질문 도구에서 고름, 카드 본문 기록)
- Q2: 사이트 도구는요? → A: "Starlight 그대로 (추천)"
- Q3: 번역은 어떻게 유지하나요? → A: "영어 원문 + 동기 검사 (추천)". 선택지 글: 영어가 원문이고 Rust 검사(moai 명령)가 빠진 쪽이나 영어 원문보다 오래된 번역을 잡아요.
- Q4: 순서는요? → A: "하네스와 구조는 지금, 내용 완성은 […] (추천)" (생략한 부분은 릴리스 직전 문서 작업의 번호예요). 배포는 사용자가 고를 때까지 하지 않아요.
- Q5: 문서 사이트를 빌드하려고 npm 패키지를 내려받아 설치해도 되나요(설치 스크립트 실행 포함, 워크트리 안, 캐시는 `target/` 아래, Node는 설치된 nvm v24를 그 셸에서만)? → A: "허용 (추천)"
- Q6: D-8(문서 상태 명령과 사이트 연결은 본문 작업 때), D-6(README는 틀과 링크만, ja·zh 추천 링크는 본문 단계), D-2(중국어 간체)를 기본값으로 둘까요? → A: "모두 기본값 (추천)"
- Q7: 구현 뒤에 새로 받은 지시는요(질문에 대한 답이 아니라 대화로 온 지시라서, 이 질문 글은 형식에 맞춘 표제예요)? → A: "온라인 문서 사이트 qa 진행해라. 디자인 스타일과 레이아웃 등 모두 처리해라, 푸터에 모두의AI 로고를 추가해라. Copyleft 모두의AI(MoAI) 로표기" (사용자가 2026-12-01 리더 세션 대화에서 지시, 레저 노트 11910)
- Q8: 문서 사이트 개정의 디자인 선택 10개를 기본안으로 갈까요(푸터는 가로형 모두의AI 로고, 다크는 색 반전, 링크 없음; favicon은 정사각 로고; 강조색은 이전 사이트의 녹색 `#3d7d5f` 계열; 첫 화면은 hero와 버튼 2개, 사이드바 유지; 저장소 링크 `github.com/modu-ai/moai-adk`; 404 쪽 따로; 검색 문구 번역; 시스템 글꼴; h2~h5 크기를 단계적으로 줄이기)? → A: "모두 기본안 (추천)" (레저 노트 11923)
- Q9: QA 대상은 어느 사이트인가요(이 저장소에서 로컬로 빌드한 v4 문서 사이트 / 이전 세대 운영 사이트 `adk.mo.ai.kr`)? → A: "로컬 빌드 v4 (추천)" (레저 노트 11923)
- Q10: 푸터 문구는 지시대로 "Copyleft 모두의AI(MoAI)"로 쓸까요? 이 저장소의 라이선스는 Apache-2.0이고 보통 카피레프트로 분류되지 않아요(법적 판단은 아니에요). → A: "Copyleft + 라이선스 표기" (선택지 설명: "'Copyleft 모두의AI(MoAI) · Apache-2.0'처럼 라이선스 이름을 덧붙여요.", 레저 노트 11923)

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
- REQ-11: The footer of every page of the documentation site shall show the MoAI logo with the alternative text `모두의AI` and the text `Copyleft 모두의AI(MoAI) · Apache-2.0` together with the default footer content.
- REQ-12: The footer logo files below `docs-site/` shall be unchanged copies of the source logo files of D-10.
- REQ-13: The footer logo shall be legible against the page background in the light theme and in the dark theme at mobile and desktop widths.
- REQ-14: The footer logo block shall stay out of the search index.
- REQ-15: The search dialog of each translated page shall show its messages and its clear button in the language of that page.
- REQ-16: The Korean pages shall break their lines between words without widening any page.
- REQ-17: The quotation marks on the Korean pages shall appear as matching opening and closing marks.
- REQ-18: Every page of the documentation site shall link a favicon that the build serves.
- REQ-19: The home page of each language shall offer a hero with action links to pages of the same language and keep the sidebar and the mobile menu.
- REQ-20: The documentation site shall use accent colours of the MoAI brand green in the light theme and in the dark theme with text contrast of at least 4.5:1 and at least 3:1 for large text.
- REQ-21: The headings of a content page shall shrink in size from h1 to h2 and from h2 to h3 at mobile and desktop widths.
- REQ-22: The header and the mobile menu of the documentation site shall link the repository of the project.
- REQ-23 (REQ-1): IF a requested address matches no page, THEN the documentation site shall answer with a page that holds a message and a home link in each of the four languages.
- REQ-24: The design change shall add no npm package and no Rust code and no page below the site content folder.
- REQ-25: When the design change is complete, a browser pass shall record navigation and search and language switching and broken links and text overflow and contrast for the four languages at desktop and mobile widths in both themes.
- REQ-26 (REQ-25): IF the browser pass finds a broken link or an asset error or horizontal overflow or contrast below the limit of REQ-20, THEN the change shall stay open until the finding is fixed and checked again.

## Acceptance

Node 명령(AC-3~AC-12)은 `node --version`이 v24인 셸에서 돌려요(AC-3만 예외). 새 Rust 테스트는 아직 없으므로, 필터에 걸린 테스트 수를 함께 적어요. 0개는 증거가 아니에요.

- AC-1 (REQ-1, REQ-2): the SPEC records the research with sources and read times, the information architecture and the site layout, and passes the check. · verify: `moai spec check SPEC-20261201-docs-harness-v4`
- AC-2 (REQ-1): the user approved the SPEC before implementation. · manual: the approval block digest equals the `approval_digest` of `moai spec show SPEC-20261201-docs-harness-v4`, and no implementation commit of revision 1 is older than the revision 1 approval commit `583130dcce`.
- AC-3 (REQ-4): a Node whose major is not 24 and a lockfile that disagrees with `package.json` are refused. · manual: with Node 22, `npm ci --prefix docs-site --cache "$PWD/target/npm-cache"` exits non-zero; with Node 24, the same command on a copy of `docs-site/` under `target/` whose `package.json` names another version exits non-zero; both outputs are quoted.
- AC-4 (REQ-3): the install succeeds from the lockfile. · verify: `npm ci --prefix docs-site --cache "$PWD/target/npm-cache"`
- AC-5 (REQ-3): the build succeeds. · verify: `npm run --prefix docs-site build`
- AC-6 (REQ-1, REQ-3): the four language routes exist. · verify: `test -f docs-site/dist/index.html && test -f docs-site/dist/ko/index.html && test -f docs-site/dist/ja/index.html && test -f docs-site/dist/zh/index.html`
- AC-7 (REQ-3): there is one search index per language. · verify: `jq -e '(.languages|keys|map(ascii_downcase)|sort)==["en","ja","ko","zh-cn"]' docs-site/dist/pagefind/pagefind-entry.json`
- AC-8 (REQ-3): every index holds pages. · verify: `jq -e '[.languages[].page_count]|all(.>0)' docs-site/dist/pagefind/pagefind-entry.json`
- AC-9 (REQ-3): the locked Pagefind is 1.6.0 or later. · verify: `jq -e '[.packages|to_entries[]|select(.key|endswith("node_modules/pagefind"))|.value.version|split(".")|map(tonumber)]|length>0 and all(. >= [1,6,0])' docs-site/package-lock.json`
- AC-10 (REQ-3): the build script turns telemetry off. · verify: `jq -e '.scripts.build|contains("ASTRO_TELEMETRY_DISABLED=1")' docs-site/package.json`
- AC-11 (REQ-1, REQ-3): the language switcher and search work in each of the four languages. · manual: `npm run --prefix docs-site preview`, then in a browser one language switch and one query per language; URL, query and result count are recorded.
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
- AC-22 (REQ-5): the new tests failed before the change. · manual: the RED run output is recorded and quoted in the READY note.
- AC-23 (REQ-5, REQ-6, REQ-10): a different section frame and a missing language link are caught. · verify: `cargo nextest run --locked --offline --test docs_sync_cli -E 'test(readme_frame_and_links_are_checked)'`
- AC-24 (REQ-10): the four real READMEs pass. · verify: `cargo run --locked --offline --bin moai -- docs-sync --project . | jq -e '.result.readmes.files==4 and (.result.readmes.problems|length)==0'`
- AC-25 (REQ-10): the README sentences that existing tests fix still hold. · verify: `cargo nextest run --locked --offline --test docs_installer_paths --test host_small_fixes_cli`
- AC-26 (REQ-10): the README ledger wording still holds. · verify: `cargo nextest run --locked --offline --test product_cli -E 'test(card_ledger_wording_readme_says_cards_and_keeps_the_gate)'`

AC-27~AC-44는 개정 2에서 더했고, 푸터 문구는 개정 3에서 바꿨어요. `verify:` 명령은 `npm run --prefix docs-site build` 뒤에 워크트리 루트에서 돌려요.

- AC-27 (REQ-11, REQ-12): 푸터 로고 파일은 원본과 바이트가 같아요. · verify: `shasum -a 256 docs-site/src/assets/moai-logo-4-WH.png | grep -q '^1ec354e35e4fe30724a08fcc5db2c11f9ef29a4f52a2e079d263665ad9093a64'`
- AC-28 (REQ-11): 빌드한 HTML 101개 모두에 푸터 문구가 있어요. · verify: `grep -rlF 'Copyleft 모두의AI(MoAI) · Apache-2.0' docs-site/dist --include='*.html' | wc -l | grep -qx ' *101'`
- AC-29 (REQ-11): 빌드한 HTML 101개 모두에 대체 텍스트가 있는 로고가 있어요. · verify: `grep -rlF 'alt="모두의AI"' docs-site/dist --include='*.html' | wc -l | grep -qx ' *101'`
- AC-30 (REQ-11, REQ-14): 이전·다음 쪽 링크는 남고 로고 블록은 검색 색인에서 빠져요. · verify: `grep -qF 'rel="next"' docs-site/dist/ko/start/install/index.html && grep -qE 'class="moai-footer[^"]*"[^>]*data-pagefind-ignore' docs-site/dist/ko/start/install/index.html`
- AC-31 (REQ-13): 푸터 로고가 두 테마에서 읽혀요. · manual: preview에서 375px와 1280px, 라이트와 다크의 푸터를 눈으로 봐요. 로고 모양, 바탕이 투명하게 보이는지, 흰 사각형이 생기는지, D-10의 어느 선택지를 썼는지와 스크린샷 경로를 기록해요.
- AC-32 (REQ-15): 번역 세 언어의 검색 문구 파일에 화면이 쓰는 문구 8개가 모두 있어요. · verify: `jq -e -s 'length==3 and all(.[]; ([.["pagefind.search_label","pagefind.clear_search","pagefind.searching","pagefind.zero_results","pagefind.one_result","pagefind.many_results","pagefind.load_more","pagefind.filters_label"]|strings|select(length>0)]|length)==8)' docs-site/src/content/i18n/ko.json docs-site/src/content/i18n/ja.json docs-site/src/content/i18n/zh-CN.json`
- AC-33 (REQ-15): 빌드한 번역 쪽이 그 문구를 검색 창에 넘겨요. · verify: `grep -qF 'zero_results' docs-site/dist/ko/index.html && grep -qF 'clear_search' docs-site/dist/ko/index.html && grep -qF 'zero_results' docs-site/dist/ja/index.html && grep -qF 'clear_search' docs-site/dist/ja/index.html && grep -qF 'zero_results' docs-site/dist/zh/index.html && grep -qF 'clear_search' docs-site/dist/zh/index.html`
- AC-34 (REQ-16): 빌드한 CSS에 한국어 줄바꿈 규칙이 있어요. · verify: `grep -rqE 'lang\(ko\)[^}]*word-break:keep-all' docs-site/dist/_astro`
- AC-35 (REQ-17): 한국어 Agentic Git Flow 쪽의 닫는 따옴표가 닫는 모양이에요. · verify: `grep -qF 'Land once.”로' docs-site/dist/ko/concepts/agentic-git-flow/index.html`
- AC-36 (REQ-18): favicon은 D-11의 원본 사본이고 쪽이 링크하며 빌드에 들어 있어요. · verify: `shasum -a 256 docs-site/public/favicon.png | grep -q '^c6438622460e49a479fe12542b2a553d2a980564463611a7d337e62cb67971ea' && grep -qF 'rel="shortcut icon" href="/favicon.png"' docs-site/dist/ko/index.html && test -s docs-site/dist/favicon.png`
- AC-37 (REQ-19): 네 첫 화면의 설치 버튼은 같은 언어로 가고 사이드바가 남아요. · verify: `grep -qE 'class="sl-link-button[^"]*"[^>]*href="/start/install/"' docs-site/dist/index.html && grep -qE 'class="sl-link-button[^"]*"[^>]*href="/ko/start/install/"' docs-site/dist/ko/index.html && grep -qE 'class="sl-link-button[^"]*"[^>]*href="/ja/start/install/"' docs-site/dist/ja/index.html && grep -qE 'class="sl-link-button[^"]*"[^>]*href="/zh/start/install/"' docs-site/dist/zh/index.html && grep -qF 'data-has-sidebar' docs-site/dist/ko/index.html`
- AC-38 (REQ-20): 빌드한 CSS의 강조색은 D-12의 녹색이에요. · verify: `grep -rqiF -e '--sl-color-accent:#3d7d5f' docs-site/dist/_astro`
- AC-39 (REQ-21): 빌드한 CSS에 줄인 h2 크기가 있어요. · verify: `grep -rqF -e '--sl-text-h2:var(--sl-text-2xl)' docs-site/dist/_astro`
- AC-40 (REQ-22): 영어와 한국어 첫 화면에 저장소 링크가 있어요. · verify: `grep -qF 'href="https://github.com/modu-ai/moai-adk"' docs-site/dist/index.html && grep -qF 'href="https://github.com/modu-ai/moai-adk"' docs-site/dist/ko/index.html`
- AC-41 (REQ-23): 404 화면에 네 언어의 안내와 첫 화면 링크가 있어요. · verify: `grep -qF 'href="/ko/"' docs-site/dist/404.html && grep -qF 'href="/ja/"' docs-site/dist/404.html && grep -qF 'href="/zh/"' docs-site/dist/404.html && grep -qF 'lang="ko"' docs-site/dist/404.html && grep -qF 'lang="ja"' docs-site/dist/404.html && grep -qF 'lang="zh-CN"' docs-site/dist/404.html`
- AC-42 (REQ-24): 개정 2·3의 구현 커밋은 의존성, Rust 코드, 쪽 수를 바꾸지 않아요. · manual: 그 구현 커밋들의 `git show --stat`을 기록해요. `docs-site/package.json`, `docs-site/package-lock.json`, `docs-site/.npmrc`(`ignore-scripts=true` 유지), `src/`, `tests/`, `Cargo.toml`, `Cargo.lock`이 없고 AC-12가 다시 통과해야 해요.
- AC-43 (REQ-25, REQ-26): 브라우저 QA를 다시 돌려 남은 결함이 없어요. · manual: 네 언어 전체 쪽과 404를 라이트·다크로 봐요. 넘침은 320·375·768·1024·1280·1920px, 대비는 375·1280px이에요. 내부 링크와 앵커, 자산 404, 콘솔 오류, 언어마다 검색(결과 있음과 없음의 문구)과 언어 전환, 모바일 메뉴, 계산된 h1·h2·h3 크기를 기록해요. 대비와 넘침 검사는 일부러 넣은 실패 요소를 잡는 대조군을 함께 돌려요. 표와 코드 블록이 0개면 "대상 없음"으로, 돌리지 않은 브라우저·키보드·화면 낭독기는 not_run으로 적고, 결과는 `qa.md`와 READY 노트에 넣어요.
- AC-44 (REQ-24): 개정 2·3의 확장은 승인 뒤에 구현해요. · manual: 승인 블록의 digest가 `moai spec show`의 `approval_digest`와 같고, 확장의 구현 커밋이 개정 3의 승인 커밋보다 오래되지 않아요.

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

개정 2·3의 순서(승인 뒤에만 해요). 로고와 favicon 원본은 형제 저장소 `moai-adk-go`의 `docs-site/public/`에 있고 읽기만 해요.

1. 승인 뒤 `moai card check`로 경로를 확인해요. 푸터: `src/assets/moai-logo-4-WH.png`(원본 그대로 복사), `src/components/Footer.astro`(기본 Footer를 그린 뒤 `class="moai-footer"`를 첫 속성으로 둔 `data-pagefind-ignore` 블록, `astro:assets`의 `Image` 대신 `<img>`), `astro.config.mjs`의 `components`.
2. 스타일: `src/styles/moai.css`(푸터 배치, 다크 필터, 강조색, h2~h5 크기, `:lang(ko)`의 `word-break: keep-all`과 `overflow-wrap: anywhere`), `astro.config.mjs`의 `customCss`. 빌드해 라이트·다크 푸터를 보고 D-10의 갈림을 정해요.
3. `public/favicon.png`와 `astro.config.mjs`의 `favicon`·`social`.
4. 검색 문구: `src/content.config.ts`에 `i18n` 컬렉션(`i18nLoader`, `i18nSchema`), `src/content/i18n/{ko,ja,zh-CN}.json`.
5. `src/content/docs/ko/concepts/agentic-git-flow.md` 본문의 따옴표를 `“ ”`로 바꿔요.
6. 첫 화면: `src/content/docs/{index.md,ko/index.md,ja/index.md,zh/index.md}`에 `hero`(`template`은 바꾸지 않음), 언어별 문구와 경로. 번역을 맞춘 뒤 워크트리에서 빌드한 `moai docs-stamp`를 번역 세 쪽에 한 번씩 돌리고 `docs-sync`가 PASS인지 봐요.
7. 404: `src/pages/404.astro`(`StarlightPage`, `template: splash`, `pagefind: false`, 언어별 `lang` 속성)와 `astro.config.mjs`의 `disable404Route: true`.
8. Node 24(그 명령에만 `PATH`, 새 npm 설치 없음, `ignore-scripts=true` 유지)로 빌드하고 AC-27~AC-41, 그리고 AC-5~AC-10·AC-12·AC-24를 다시 돌려요.
9. preview에서 AC-11·AC-31·AC-43의 브라우저 확인. 결함은 고치고 다시 빌드해 확인하며, 같은 결함이 세 번 실패하면 보고해요. `qa.md`를 갱신해요.
10. `moai docs-inbox`, `## Result`(개정 1의 기록은 남김), 커밋, `moai check affected --card`, QA 결과를 담은 READY.

## Risks

- 한국어 검색: Pagefind에 한국어 어간 추출과 단어 분리가 없어요. 검색 품질은 확인되지 않았고 AC-11의 질의 기록으로만 보여요.
- `@astrojs/markdown-remark` peer를 따로 고정해야 할 수 있고, `docsLoader` 설정과 `engine-strict`의 거절 동작은 설치 전이라 확인하지 않았어요.
- npm 공급망이 저장소에 새로 들어와요. lockfile을 커밋하고 버전을 고정해요. 설치 스크립트가 실행돼요(D-7).
- CI에 Node 단계가 없고 `check affected`는 사이트를 빌드하지 않아, 랜딩 뒤 사이트가 깨져도 자동으로 알 수 없어요.
- 읽지 않고 `docs-stamp`만 해도 `fresh`가 돼요. 영어 원문의 오타 수정도 번역을 `stale`로 만들어요.
- 빌드 스크립트의 환경 변수 접두 형식은 POSIX 셸 전용이에요. Windows 빌드는 주장하지 않아요.
- `docs-sync`는 제품 명령이지만 이 폴더 구조와 네 언어를 전제해요. 다른 프로젝트에서는 거절해요.
- tier는 floor 목록으로는 1이에요(`.github/`, 삭제, 게이트, HOME 변경 없음). 새 도구와 새 최상위 폴더 때문에 승인 SPEC을 둬요.
- (개정 2) 로고 바탕의 투명 여부는 확인하지 않았어요. 불투명하면 다크 필터가 흰 사각형을 만들어요. 짙은 청록에 `invert(1)`만 쓰면 보색이 되어 흰색이 아니므로 기본값은 `brightness(0) invert(1)`이에요. 로고 안의 흰 세부 모양은 화면에서 확인해요.
- (개정 3) 푸터 문구에는 "Copyleft"와 "Apache-2.0"이 함께 있어요. 저장소의 `LICENSE`·`Cargo.toml`·README는 Apache-2.0이고 보통 카피레프트로 분류되지 않아요. 사용자가 라이선스 이름을 덧붙이는 안을 골랐고(Q10), 법적 의미는 판단하지 않았어요.
- (개정 2) 검색 문구 문제는 `@pagefind/default-ui` 1.6.0 배포 묶음에서 언어 감지가 실행되지 않는 결함이라 우회로 문구 파일을 둬요. 검색 도구를 올리면 필요한 문구와 동작이 달라질 수 있어요.
- (개정 2) 404 화면의 언어 선택기는 없는 주소(`/ko/404/` 등)를 가리켜 다시 404 화면이 나와요. 본문의 언어별 링크로 이동할 수 있어 그대로 둬요.
- (개정 2) 강조색 대비는 손으로 계산한 값이에요. 라이트 머리글의 강조색 글자는 약 4.55:1로 여유가 작아 브라우저에서 재야 해요.
- (개정 2) `grep` AC는 빌드의 축약 출력, Starlight 0.43.2의 마크업, 쪽 수 101에 묶여요. 버전을 올리거나 쪽을 더하면 고쳐야 해요.
- (개정 2) 영어 `index.md`를 고치면 번역 세 쪽이 `stale`이 돼요. 새 hero 문구는 원어민 검토를 받지 않아요.
- (개정 2) 저장소 링크의 기본 브랜치는 README에 따르면 지금은 이전 세대(3.x)를 보여 줘요.
- (개정 2) 브라우저 확인은 Chromium뿐이고 CI는 사이트를 빌드하지 않아요. Starlight의 문서 로더는 `.markdown` 같은 확장자도 읽지만 `docs-sync`는 `.md`·`.mdx`만 세요. 그런 파일은 만들지 않아요.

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
| D-10 | 푸터 로고와 다크 테마. ① (기본) `logos/moai-logo-4-WH.png` 하나, 라이트는 그대로, 다크는 CSS `brightness(0) invert(1)`. 화면에서 바탕이 투명하지 않으면 ②를 써요. ② 다크만 `moai-logo-wh.png`(sha256 `59904f51a8db38b2af67109d97ab2b565411ab13a893412f31a1b3db0353f3ae`) ③ 다크만 `logos/moai-logo-1-WH.png` ④ 두 테마 모두 흰 바탕 칸 위의 원본 | 리더 기본안(2026-12-01). 원본은 1385×322 가로형이에요. ②·③은 300×300이라 테마마다 모양이 달라져요. ③은 이전 사이트 푸터가 쓴 파일이에요 | 푸터 커밋 되돌리기 |
| D-11 | favicon. ① (기본) `logos/moai-logo-1.png`를 `public/favicon.png`로 복사 ② 흰 변형 `logos/moai-logo-1-WH.png` ③ 이전 `favicon.svg`(짙은 육각형) ④ 마스코트 `favicon.png` ⑤ 사용자가 새 아이콘 제공 | ①은 MoAI 로고지만 작은 크기에서 태그라인이 읽히지 않고 어두운 탭에서 잘 안 보일 수 있어요(미확인). ③·④는 MoAI 로고가 아니에요 | 파일과 설정 한 줄 되돌리기 |
| D-12 | 강조색. ① (기본) `#3d7d5f` 계열. 라이트 low `#dcefe5`, 기본 `#3d7d5f`, high `#1f4a37`, 다크 low `#16352a`, 기본 `#3d7d5f`, high `#b5dcc8`. 회색 계열은 그대로 ② 로고의 짙은 청록(사용자가 값 제공) ③ Starlight 기본 파랑 | `#3d7d5f`는 이전 사이트 `moai-brand.css`의 "시그니처 녹색"이에요. 로고 파일의 색 값은 재지 않았어요 | CSS 되돌리기 |
| D-13 | 첫 화면. ① (기본) `hero`와 바로 가기 두 개(설치, 동작 방식), 사이드바 유지 ② `splash` + `hero`(모바일의 메뉴·언어·테마 선택을 살리려면 Header 덮어쓰기가 더 필요) ③ 바꾸지 않음 | Starlight 0.43.2는 사이드바가 없으면 모바일 메뉴를 그리지 않고, 머리글의 선택기는 모바일에서 숨겨요 | `index.md` 4개를 되돌리고 다시 stamp |
| D-14 | 머리글 저장소 링크. ① (기본) `https://github.com/modu-ai/moai-adk` ② 이 세대의 브랜치 주소 ③ 넣지 않음 | `Cargo.toml`의 `repository`와 같은 주소예요 | 설정 한 줄 되돌리기 |
| D-15 | 404. ① (기본) `src/pages/404.astro` + `disable404Route` ② Hero 덮어쓰기 ③ `404.md`(번역 쪽이 필요해지고 AC-12가 깨져 권하지 않음) ④ 영어 기본 화면 유지 | 정적 `404.html`은 한 장이고 `docs-sync`는 콘텐츠 폴더의 모든 `.md`를 세요 | 파일과 설정 되돌리기 |
| D-16 | 검색 문구. ① (기본) `i18n` JSON에 8개 문구(입력칸 문구는 이미 전달됨) ② 검색 도구 버전 변경(lockfile이 바뀌고 해결 여부 미확인) | 설치한 묶음의 언어 감지가 실행되지 않아요 | JSON과 컬렉션 되돌리기 |
| D-17 | 글꼴과 배치. ① (기본) 시스템 글꼴 유지, 사이드바·본문 폭·표·코드 블록·모바일 메뉴는 QA에서 결함이 나온 때만 변경 ② 웹 글꼴 추가(자산이나 의존성이 늘어남) | QA에 해당 결함이 없고 표와 코드 블록은 0개였어요 | 해당 없음 |
| D-18 | 제목 크기(모바일/데스크톱). ① (기본) h2 24/29px, h3 20/24px, h4 18/20px, h5 16/18px, h1은 그대로 ② h2만 줄임(h3와 같아짐) ③ 그대로 | 지금 h2는 29/35px, h1은 35/42px이에요 | CSS 되돌리기 |
| D-19 | 푸터 세부. ① (기본) 로고에 링크 없음, 문구는 네 언어에서 같음, 머리글 로고는 넣지 않음 ② `https://mo.ai.kr` 링크 ③ 머리글에도 로고 | 지시는 푸터 로고와 문구예요. ②의 주소는 이전 사이트 푸터에 있어요 | 푸터 되돌리기 |
| D-20 | 푸터 문구는 네 언어에서 `Copyleft 모두의AI(MoAI) · Apache-2.0`이에요. 다른 안은 지시 그대로의 `Copyleft 모두의AI(MoAI)`였어요 | 사용자의 선택(Q10) | 푸터 문구 한 줄 되돌리기 |

D-10~D-19는 사용자가 모두 ①(기본)을 골랐어요(Q8).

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

위의 AC-1~AC-26 기록은 개정 1의 것이에요.

개정 2·3의 기록(2026-12-01, macOS arm64). 아래 `verify:` 명령은 커밋 `18e348600b`에서 다시 빌드한 뒤 워크트리 루트에서 돌렸고, 같은 빌드에서 AC-5(`101 page(s) built`, `Found 101 HTML files`)와 AC-6~AC-10, AC-12, AC-24도 다시 통과했어요.

- AC-27: met — `shasum -a 256 … | grep -q` 통과(`1ec354e3…4a64`).
- AC-28: met — 푸터 문구가 있는 HTML 101개.
- AC-29: met — `alt="모두의AI"`가 있는 HTML 101개.
- AC-30: met — `rel="next"`가 남고 `moai-footer` 블록에 `data-pagefind-ignore`가 있어요.
- AC-31: met — 375px와 1280px, 라이트와 다크의 푸터를 봤어요. 로고가 읽히고 흰 사각형이 없어요. D-10의 ②(`moai-logo-wh.png`)를 썼어요. 화면: `target/c649/qa/final-ko-home-{light,dark}-1280.png`, `final-ko-flow-{light,dark}-mobile.png`.
- AC-32: met — 번역 세 언어의 문구 8개, `jq -e`: `true`.
- AC-33: met — 빌드한 ko·ja·zh 첫 화면에 `zero_results`, `clear_search`.
- AC-34: met — 빌드 CSS의 `lang(ko)` `word-break:keep-all`.
- AC-35: met — `Land once.”로`.
- AC-36: met — favicon sha256 `c6438622…71ea`, 링크와 빌드 파일.
- AC-37: met — 네 언어의 설치 버튼 경로와 `data-has-sidebar`.
- AC-38: met — `--sl-color-accent:#3d7d5f`.
- AC-39: met — `--sl-text-h2:var(--sl-text-2xl)`.
- AC-40: met — 영어와 한국어 첫 화면의 저장소 링크.
- AC-41: met — `404.html`의 네 언어 안내와 링크.
- AC-42: met — 구현 커밋 `a48c0ac2f7`, `6f78a52dd1`, `b9fb41f439`, `ea704e05e0`, `18e348600b`의 `git show --stat`은 `docs-site/astro.config.mjs`, `docs-site/public/favicon.png`, `docs-site/src/{assets,components,content,content.config.ts,pages,styles}`만 바꿨어요. `docs-site/package.json`, `package-lock.json`, `.npmrc`, 루트의 `src/`, `tests/`, `Cargo.toml`, `Cargo.lock`은 없고, 쪽 파일을 더하지 않았고, AC-12가 다시 통과했어요.
- AC-43: met — 브라우저(Chromium) 점검 결과는 `qa.md`의 "구현 뒤 재확인"에 있어요. 101개에서 넘침, 대비 미달, 깨진 링크와 앵커가 0건이고 대조군이 잡혔어요. 표, 코드 블록, `h3`는 대상 없음, Safari·Firefox·키보드·화면 낭독기는 not_run이에요.
- AC-44: met — `moai spec show`의 `approval_digest`가 승인 블록의 `sha256:0a00bb5e…529b`와 같고, 위 구현 커밋 다섯 개는 개정 3의 승인 커밋 `45bd1fe135` 뒤예요.

개정 2·3에서 Plan과 다른 점:

- 로고 바탕이 불투명해 Plan 2의 "다크 필터" 대신 D-10의 ②를 썼어요. 다크 로고는 높이만 CSS로 정하고 너비는 원본 비율이에요(리더 결정). 파일의 빈 자리는 음수 바깥 여백으로 겹쳐요.
- 2차 점검에서 찾은 ko 테마 선택기 잘림과 첫 화면의 큰 여백을 `moai.css`에서 고쳤어요(D-17의 "QA에서 결함이 나온 때만 변경").

남은 것:

- 본문은 쓰지 않았어요(틀 페이지). 번역, ja·zh README, 새 `hero`·404 문구는 원어민 검토를 받지 않았어요.
- 한국어 검색은 한 단어 질의만 확인했어요.
- Linux와 Windows에서는 돌리지 않았어요.
