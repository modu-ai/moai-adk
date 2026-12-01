# 조사 기록: v4 문서 하네스

읽은 날은 2026-12-01(UTC)이에요. 시각은 UTC예요. 웹 문서는 `moai-research` 에이전트가 읽었고(도구가 요약해 전달한 인용이라 원문 바이트와 대조하지 않았어요), "재확인" 표시는 이 레인이 03:1xZ에 다시 읽은 값이에요. 설치와 빌드는 하지 않았어요.

## 1. Starlight 다국어 (공식 문서와 소스)

| 사실 | 출처 | 시각 |
|---|---|---|
| `locales`의 키는 언어 폴더 이름이고, 파일 이름이 같으면 같은 페이지의 번역이에요 | https://starlight.astro.build/guides/i18n/ | 03:10:16 |
| root locale을 쓰면 그 언어는 접두어 없는 URL이고 파일은 `src/content/docs/`에 바로 둬요. root가 기본이면 `defaultLocale: 'root'` | 위와 같음 | 03:12:01 |
| `lang`은 BCP-47 태그예요(`ko`, `ja`, `zh-CN`). 폴더 이름과 달라도 돼요 | https://starlight.astro.build/reference/configuration/ | 03:10:43 |
| 번역이 없으면 기본 언어 본문을 "아직 번역되지 않았다"는 안내와 함께 보여줘요. 빌드를 실패시키는 설정은 찾지 못했어요(부재 증명은 아니에요) | https://starlight.astro.build/guides/i18n/ , https://raw.githubusercontent.com/withastro/starlight/@astrojs/starlight@0.43.2/packages/starlight/src/utils/routing/index.ts | 03:10:43, 03:12:37 |
| 언어 전환기와 ko·ja·zh-CN UI 번역이 내장이에요 | https://raw.githubusercontent.com/withastro/starlight/main/packages/starlight/src/components/LanguageSelect.astro , https://github.com/withastro/starlight/tree/main/packages/starlight/src/translations | 03:10:55, 03:11:44 |
| 사이드바 그룹 라벨은 `translations`(언어 태그 키), 페이지 링크는 번역된 `title`, `autogenerate.directory`는 접두어 없이 써요 | https://starlight.astro.build/guides/sidebar/ | 03:10:16 |
| `docsSchema({ extend })`로 frontmatter 필드를 더할 수 있어요 | https://starlight.astro.build/reference/frontmatter/ | 03:10:29 |
| `site`를 정해야 canonical, hreflang, sitemap이 나와요 | https://docs.astro.build/en/reference/configuration-reference/ , https://raw.githubusercontent.com/withastro/starlight/@astrojs/starlight@0.43.2/packages/starlight/src/utils/head.ts | 03:11:33, 03:12:19 |
| 빌드 결과는 `dist/`. 텔레메트리는 환경 변수 `ASTRO_TELEMETRY_DISABLED=1`로 꺼요 | https://docs.astro.build/en/reference/cli-reference/ , https://astro.build/telemetry/ | 03:11:24, 03:12:37 |

## 2. 버전과 Node

| 항목 | 값 | 출처 | 확인 |
|---|---|---|---|
| `astro` | 7.4.13, `node >=22.23.4` | https://registry.npmjs.org/astro/latest | 재확인 |
| `@astrojs/starlight` | 0.43.2, peer `astro ^7.2.10`·`@astrojs/markdown-remark ^7.3.0`, `pagefind ^1.5.2` | https://registry.npmjs.org/@astrojs/starlight/latest | 재확인 |
| Node 24 최신 | v24.23.0 (2026-11-30, LTS Krypton) | https://nodejs.org/dist/index.json | 재확인 |
| Node 유지 상태 | v22·v24는 Maintenance, v26은 Active(일정 파일의 날짜로 계산). v22 종료 2027-04-30, v24 종료 2028-04-30 | https://raw.githubusercontent.com/nodejs/Release/main/schedule.json | 03:11:13 |
| 이 머신 | 기본 `node` v22.14.0(요구 미달). nvm에 v24.20.0, v24.22.1이 설치돼 있어요 | `node --version`, nvm 버전 폴더 목록 | 레인이 확인 |

## 3. 검색 (Pagefind)

| 사실 | 출처 | 시각 |
|---|---|---|
| `<html lang>`으로 언어별 인덱스를 나누고, 방문 페이지 언어의 인덱스에서 찾아요(정확한 인덱스가 없으면 다른 인덱스로 넘어가요) | https://pagefind.app/docs/multilingual/ , v1.6.0 `coupled_search.ts` | 03:10:16, 03:12:24 |
| 어간 추출: en만 돼요. ko는 없고, ja·zh는 단어 분리만 돼요. ko는 단어 분리 대상(zh·ja·th)에도 없어요(코드 읽기) | https://raw.githubusercontent.com/Pagefind/pagefind/main/docs/content/docs/multilingual.md , v1.6.0 `fossick/mod.rs` | 03:10:16, 03:13:19 |
| CJK 개선이 1.6.0에 들어갔어요. Starlight의 범위는 `^1.5.2`라 lockfile이 1.6.0 이상이어야 해요. npm 최신은 1.6.0 | https://github.com/Pagefind/pagefind/releases/tag/v1.6.0 , https://registry.npmjs.org/pagefind/latest | 03:10:50, 03:10:06 |
| Starlight는 별도 설정 없이 빌드 뒤 인덱스를 만들고, 검색은 프로덕션 빌드에서만 돼요 | https://raw.githubusercontent.com/withastro/starlight/main/packages/starlight/src/integrations/pagefind.ts , `Search.astro` | 03:10:50, 03:12:38 |
| 4개 인덱스는 로그로는 확인되지 않고 `dist/pagefind/pagefind-entry.json`의 `languages` 키와 `page_count`로 확인해요 | v1.6.0 `output/mod.rs`, `options.rs` | 03:11:42, 03:13:50 |
| 미확인: 한국어에서 조사 붙은 말의 검색 품질, 4개 언어의 검색 품질 수치 | — | — |

## 4. 번역 동기 방식

| 방식 | 낡음 판정 | 약점 | 출처(시각) |
|---|---|---|---|
| 커밋 시각 비교(Lunaria, Astro docs) | 원문 커밋이 번역 커밋보다 새로우면 | 전체 히스토리가 필요(shallow clone에서 실패), 번역을 아무렇게나 고쳐도 풀림 | https://lunaria.dev/guides/tracking/ (03:13:05) |
| 번역의 마지막 커밋 이후 원문 diff(Kubernetes `lsync.sh`) | diff가 있으면 | 히스토리 필요, squash에서 놓침 | https://raw.githubusercontent.com/kubernetes/website/main/scripts/lsync.sh (03:11:49) |
| 원문 커밋 해시를 번역에 기록(MDN, OpenTelemetry) | 고정한 커밋 이후 원문이 바뀌면 | 해시가 main에 남아야 하고 히스토리가 필요(squash·shallow) | https://github.com/mdn/translated-content (03:10:42), https://opentelemetry.io/docs/contributing/localization/ (03:11:30) |
| 원문 내용 해시를 번역에 기록(co-op-translator) | 해시가 다르면 | 오타 수정도 낡음, 읽지 않고 해시만 갱신할 위험 | https://github.com/Azure/co-op-translator (03:14:23) |
| 문장 단위 PO(mdbook-i18n-helpers) | 바뀐 문장만 fuzzy | 카탈로그 절차가 늘고 README 산문에 안 맞음 | https://raw.githubusercontent.com/google/mdbook-i18n-helpers/main/i18n-helpers/USAGE.md (03:11:30) |

git blob ID는 내용만으로 정해져요(https://git-scm.com/book/en/v2/Git-Internals-Git-Objects , 03:13:34). Windows에서는 작업 트리가 CRLF일 수 있어 LF로 바꾼 뒤 계산해야 해요(https://git-scm.com/docs/gitattributes , 03:13:05). 제안한 설계는 실행해 보지 않았어요.

## 5. 저장소 현황 (base `e6a9d388e3`)

- 추적 문서: `README.md`, `README.ko.md`, `CONTRIBUTING.md` 등. `README.ja.md`, `README.zh.md`, 사이트 폴더는 없어요.
- `docs/guide/`에는 안내 파일과 `_inbox/` 3건이 있어요. `moai docs-inbox`가 쓰고, `docs-status`·`docs-collect`는 읽기만 해요. `src/docs_capture.rs`는 `docs/guide` 아래의 `.md`에서 `sources:`를 읽고 항목이 5,000개를 넘으면 거절해요.
- README를 고정해서 읽는 테스트: `tests/docs_installer_paths.rs`(README·README.ko·install README의 명령·링크·절 제목), `tests/host_small_fixes_cli.rs`(Anthropic 관계 절), `tests/product_cli.rs`(고정 문장), `tests/claude_md_layout_scan.rs`, `tests/shipped_text_never_runs_moai_cli.rs`(`README*.md` 전부라 ja·zh도 자동 대상). CI 전용 Python 테스트 `oss_docs_test.py`, `cargo_metadata_test.py`도 README 문장을 고정해요.
- `docs/**/*.md`는 `tests/ac_command_lint.rs`가 훑어요. 사이트를 `docs/` 아래에 두면 `node_modules`까지 대상이 될 수 있어요(추론).
- `.gitignore`는 `node_modules/`, `dist/`, `build/`, `bin/`을 무시하고, `*-key.*`, `*-secret.*`, `secret-*.*` 모양의 파일 이름도 무시해요(문서 파일 이름에 주의).
- 새 명령: `src/ops/<이름>.rs`, 설명 조각 `docs/design-review/appendix/operations/<word>.md`, `src/help.rs`의 그룹·예시, help 골든 파일, `tests/areas.toml`. `src/help.rs`, `tests/areas.toml`, `tools/repo_scans.json`, help 골든은 라인 리스 파일이에요. 실패를 exit 1로 하려면 `Err`를 돌려주거나 `src/main.rs`의 종료 코드 분기에 넣어야 해요.
- `moai check affected`는 Node 빌드를 모르고, 사이트만 바꾸면 Rust 테스트 대상이 선택되지 않아요(코드 읽기).
- tier 2 floor 경로는 이 설계에서 건드리지 않아요(`.github/`, `install*`, `src/card/land*`, `CLAUDE.md` 제외). `tools/repo_scans.json`은 항목을 늘리는 변경만 예외예요.
- 워크플로 중 경로 필터로 새 폴더를 고르거나 빼는 것은 없고, Node 설정 단계도 없어요.

## 6. 참고만 한 자료

- 로컬 브랜치 `issue/2298-starlight-docs`(`bff6a94fb6`): `docs-site/` 22파일, ko 기본, ko·en 6쪽, `astro` 7.4.7, Node 24. `moai-cli`와 Codex를 다뤄 지금 제품과 달라요. 옮기지 않아요.
- Go 세대 `moai-adk-go`(읽기 전용): `docs-site/content/{en,ko,ja,zh}` 각 152개 `.md`, README 4개(각 840줄 안팎, 같은 12개 절). 옮기지 않아요.

## 7. 과거 결정

- `docs/decisions-2026-11-08.md`: 2026-11-09 "Starlight + Markdown/MDX + 한국어/영어, `docs-site/**`", 2026-11-10 게시 철회(로컬 전용·게시 보류), 2026-11-29 릴리스 문서 기준에 Agentic Git Flow 설명 추가.
- 2026-12-01 사용자 결정(카드 본문과 레저 노트에 기록): Starlight, en·ko·ja·zh, 영어 원문 + 동기 검사, 구조는 지금·내용 완성은 릴리스 직전 작업, 배포는 사용자가 고를 때까지 하지 않음.
- 2026-12-01 사용자 지시(레저 노트 11910): 사이트 QA를 진행하고 디자인·레이아웃을 처리하고, 푸터에 모두의AI 로고와 "Copyleft 모두의AI(MoAI)"를 넣어요.

## 8. 디자인과 푸터 (개정 2의 조사)

웹 문서는 `web-fetch` 에이전트가 읽어 요약해 전달했어요(원문 바이트와 대조하지 않았고, 문서는 설치 버전에 고정되지 않은 현재 판이에요). 에이전트가 읽은 시각은 도구가 알려 주지 않았고, 보고를 받은 시각은 2026-12-01T06:09Z예요. "설치본" 표시는 이 레인이 `docs-site/node_modules`의 0.43.2 파일을 읽은 것이에요.

| 사실 | 출처 |
|---|---|
| `logo`는 `src/assets/`의 파일을 받고, `light`·`dark`로 두 장을 지정해요. `alt`, `replacesTitle`이 있어요 | https://starlight.astro.build/guides/customization/ , https://starlight.astro.build/reference/configuration/ |
| 기본 `Footer`는 수정 링크, 마지막 수정일, 이전·다음 쪽을 보여 줘요. 덮어쓸 때 기본 컴포넌트를 불러와 함께 그려요. 등록은 `components` 옵션이에요 | https://starlight.astro.build/reference/overrides/ , https://starlight.astro.build/guides/overriding-components/ , 설치본 `dist/components/Footer.astro` |
| UI 문자열은 `i18n` 컬렉션(`i18nLoader`, `i18nSchema`)의 `src/content/i18n/<언어>.json`으로 바꿔요. Pagefind 문구는 같은 파일의 `pagefind.*` 키예요 | https://starlight.astro.build/guides/i18n/ , 설치본 `dist/schemas/i18n.js` |
| `customCss`로 CSS를 더하고, 레이어 없는 CSS가 기본 스타일보다 앞서요. 강조색 변수 이름은 문서에 없었고 설치본의 `props.css`를 읽어야 해요 | https://starlight.astro.build/guides/css-and-tailwind/ |
| `favicon`은 `public/`의 파일 경로(`.ico`, `.gif`, `.jpg`, `.png`, `.svg`)이고, `social`은 `{ icon, label, href }` 배열이에요 | https://starlight.astro.build/reference/configuration/ |
| `template: splash`와 `hero`는 `.md`에서 쓸 수 있어요. 언어별 동작 링크를 만드는 방법은 문서에 없었어요 | https://starlight.astro.build/reference/frontmatter/ , https://starlight.astro.build/guides/customization/ |
| 404는 `src/content/docs/404.md`로 바꿀 수 있어요. 언어별 404를 지원한다는 설명은 찾지 못했어요 | https://starlight.astro.build/guides/customization/ |
| 검색 UI의 Svelte 소스는 `<html lang>`으로 문구를 고르지만, 배포 묶음 `npm_dist/mjs/ui-core.mjs`는 `onMount2`가 빈 함수라 그 코드가 실행되지 않아 늘 영어가 나와요. 넘겨받은 번역은 먼저 쓰여요 | 설치본 `@pagefind/default-ui` 1.6.0 `ui-core.mjs` 843~844·5993행, `svelte/ui.svelte`, 화면 관측(`qa.md` Q-2) |

로고 원본(읽기 전용, `moai-adk-go/docs-site/public/`)은 이래요. 셋 다 RGBA PNG예요.

| 파일 | 크기 | 본 것 |
|---|---|---|
| `logos/moai-logo-4-WH.png` | 1385×322 | 가로형, 짙은 청록색 마크. 흰 바탕용 |
| `moai-logo-wh.png` | 300×300 | 흰 마크, 어두운 바탕용 후보(리더가 열어 본 결과) |
| `logos/moai-logo-4.png` | 300×300 | 정사각형, 마크와 태그라인, 녹색 |

배경이 투명한지는 확인하지 못했어요. 픽셀 값을 세려던 명령이 훅에 거절돼 다시 돌리지 않았어요(레저 노트 11914). 화면에 넣은 뒤 눈으로 확인해요.
