# SPEC-20261201-docs-content-v4 조사 기록

모두 2026-12-01 UTC에 읽었어요. 읽은 도구는 WebFetch(pele.run, GitHub README, expressive-code.com, developers.google.com)와 `npm view`(npm 레지스트리), 워크트리 안의 명령(`target/debug/moai`)이에요. 워크트리는 NeXT `a0585c81440b14d76eb134448a2259c03dc280b8`에서 잘랐어요.

## Pele (다이어그램 렌더러)

채택. 사용자 지시(카드 노트 12013 원문)가 "mermaid + pele"이에요. 확인한 사실:

- pele.run (2026-12-01 읽음): "a lightweight open source library that renders Mermaid diagrams to SVG, themed with CSS variables". Obsidian을 위해 만들었고(출처 github.com/obsidianmd/pele, "by kepano"), MIT 라이선스. "Zero dependencies, 6× smaller, and up to 500× faster than Mermaid.js" (230 kB vs 1.6 MB gzipped). "supports every diagram type built into Mermaid 12.1.0". 색은 CSS 변수로 바꾸고 "Color changes apply without re-rendering". 작은 화면에서는 확대 대신 "Adapts the layout". 홈페이지에 Astro·Starlight 연동 문서는 없어요.
- npm 레지스트리 (`npm view pele version dist-tags time --json`, 2026-12-01): 최신 `1.13.0`(2026-10-31 게시). 1.0.1(2026-10-06)부터 지금까지 꾸준한 배포. `npm view pele repository homepage`: `git+https://github.com/obsidianmd/pele.git`, `https://pele.run` — pele.run이 말하는 Pele와 같은 패키지예요.
- github.com/obsidianmd/pele README (2026-12-01 읽음):
  - `import { render } from 'pele'; const { svg } = render(\`flowchart LR …\`);` — 동기 함수, Mermaid 문법 문자열을 넣으면 `{ svg }`가 나와요.
  - `mount(element, text)`는 브라우저 전용("renders into an element, reads fonts from CSS, and adapts the layout to the container width").
  - `pele/core` 하위 경로로 `register`·`render`를 내보내고 도형 종류는 `pele/diagrams/flowchart` 같은 모듈이에요. `pele/lazy`의 `renderAsync(text)`는 비동기 버전이에요.
  - 테마 CSS 변수(`.pele` 클래스나 부모에 둠): `--pele-bg`, `--pele-fg`, `--pele-muted`, `--pele-line`, `--pele-surface`, `--pele-surface-alt`, `--pele-border`, `--pele-accent`, `--pele-font`, `--pele-radius`, 차트는 `--pele-series-1`~`--pele-series-8`. README 예: `.pele { --pele-bg: #fffcf0; --pele-fg: #100f0f; --pele-accent: #205ea6; --pele-font: sans-serif; --pele-radius: 4px; }`
  - 마크다운·HTML의 모든 mermaid 블록을 빌드 때 바꿔 주는 API는 문서에 없어요. 연동 방식은 이 SPEC에서 설계해요(D-1).
  - 미검증: `render()`가 Node(빌드 과정)에서 그대로 돌아가는지, SVG에 `class="pele"`가 붙는지는 구현 첫 빌드에서 확인해요.
- pele.run/api (2026-12-01 읽음, 개정 2의 페이지 렌더링 근거):
  - `mount(element: HTMLElement, text: string, options?: MountOptions): Mounted` — "Renders a diagram into an element and adapts the layout when the container is resized". "mount() reads fonts from CSS and uses the container width as maxWidth". "Use a container whose width does not depend on the diagram, such as a block element".
  - `update(text, options?)`가 소스를 바꾸고, `refresh()`는 "Re-renders if the container width or the fonts have changed since the last render", `destroy()`는 관찰을 멈춰요. 숨은 다이어그램은 "may wait until visible to redraw".
  - 오류: "mount() and update() don't throw when the text can't be drawn." 대신 "The container shows the error instead: over the bottom edge of the last diagram, which is dimmed, or in place of a diagram if none could be drawn yet." 색은 `--pele-error` 변수. 돌려받은 객체의 `error` 멤버와 `onError` 콜백으로 읽어요.
  - `sanitize` 옵션으로 SVG를 앱의 살균기를 통과시켜 넣을 수 있어요("Passes each SVG through your app's sanitizer before insertion").
  - `render()`는 잘못된 입력에 `PeleError`(extends `Error`)를 던져요. 코드: `unsupported-diagram`, `syntax`, `semantic`, `limit`. 위치는 `line`·`column`·`snippet`. "Error messages include diagram source. Display them with `textContent`."

## Expressive Code (코드 블록 프레임)

채택. Starlight가 기본으로 싣는 코드 블록 도구예요(`@expressive-code/plugin-frames` "No installation required"). expressive-code.com/key-features/frames/ (2026-12-01 읽음):

- 터미널 프레임은 제목줄에 "three dots resembling macOS traffic lights"가 있어요(기본 `terminalIcon`). 관련 덮어쓰기: `terminalTitlebarBackground`, `terminalTitlebarForeground`, `terminalTitlebarDotsForeground`, `terminalTitlebarDotsOpacity`(기본 `'0.15'`), `terminalTitlebarBorderBottomColor`, `terminalBackground`.
- 프레임 고르기: 셸 계열 언어(`ansi, bash, bat, batch, cmd, console, powershell, ps, ps1, psd1, psm1, sh, shell, shellscript, shellsession, zsh`)는 자동으로 터미널 프레임. 펜스 meta의 `frame="code|terminal|none|auto"`(기본 `auto`)로 각 블록을 강제할 수 있어요. EC 옵션에는 "모든 블록을 터미널로" 한 스위치가 없어서, 전부 터미널로 하려면 remark 단계나 펜스 meta로 넣어요(D-2).
- 복사 버튼: `showCopyToClipboardButton`(기본 `true`). `removeCommentsWhenCopyingTerminalFrames`(기본 `true`)는 터미널 블록 복사 때 `#` 주석 줄을 빼요.
- 제목: 펜스 meta `title="…"`나 코드 안 파일 이름 주석(처음 4줄).
- Starlight에서는 `starlight()` 통합 안의 `expressiveCode: { frames: { … }, styleOverrides: { frames: { … } } }`로 넣어요(문서 원문 예시와 같은 형태).

## 웹폰트

채택. 사용자 지시(노트 12013): "영어, 한국어는 pretendard, 나머지 언어는 Noto 구글 폰트로 모두 웹폰트로 처리".

- Pretendard — github.com/orioncactus/pretendard README (2026-12-01 읽음): 최신 태그 `v1.3.9`. jsDelivr CSS: `https://cdn.jsdelivr.net/gh/orioncactus/pretendard@v1.3.9/dist/web/static/pretendard.min.css` (static, 글꼴 이름 `Pretendard`)와 `…static/pretendard-dynamic-subset.min.css`(화면에 있는 글자만 내려받는 동적 서브셋). 가변 버전은 글꼴 이름이 `Pretendard Variable`. Pretendard는 Inter(라틴)+Source Han Sans(한글)에 M PLUS 1p(가나)를 더한 글꼴이라 한국어+라틴을 한 번에 덮어요. HTML에서는 `<link rel="stylesheet" as="style" crossorigin href="…">` 형태를 권해요.
- Google Fonts — developers.google.com/fonts/docs/css2 (2026-12-01 읽음): 기본 주소 `https://fonts.googleapis.com/css2`, `<link rel="stylesheet" href="…&display=swap">` 형태. `family=`는 여러 개 가능, 축은 알파벳 순, 튜플은 숫자 순. 예: `https://fonts.googleapis.com/css2?family=Crimson+Pro:wght@400;700`. Noto Sans JP·Noto Sans SC URL은 문서의 형식을 그대로 쓴 것(`family=Noto+Sans+JP:wght@400;500;700&display=swap`). 서체 파일은 브라우저에 맞는 가장 작은 묶음으로 준다는 것만 문서에 있어요(UA별 woff2 협상은 technical_considerations 페이지).
- 일본어 쪽은 `Noto Sans JP`(가나·한자), 중국어 간체 쪽은 `Noto Sans SC`예요. 사이트의 중국어 로캘 태그는 `zh-CN`이고(하네스 SPEC D-2) Starlight가 `<html lang>`을 로캘별로 넣으므로 `html[lang="ja"]`·`html[lang="zh-CN"]` 선택자로 스택을 나눠요.

## 릴리스 tip의 실측 (이 워크트리, 2026-12-01)

- `cargo build --bin moai`: exit 0. `target/debug/moai --version`: `moai 4.2649.0-dev (rust)` / "unnumbered build … built 2026-12-01 UTC".
- `target/debug/moai help --all`과 커밋된 골든 파일 `tests/fixtures/help/all.txt`의 `diff`: 첫 줄(버전 자리표시자 `<version>`)만 달라요. 즉 골든 파일의 명령 목록이 tip의 실제 출력이에요. 명령 그룹: Start, Project, Update and move, Keys, Diagnose, Lane and leader, Checks, Internal.
- `target/debug/moai docs-sync --project .`: `PASS`, sources 25 · translations 75, fresh 75 · stale 0 · missing 0 · unstamped 0 · orphaned 0, readmes 4 · problems 0. 이 카드가 끝나도 같은 판정이어야 해요.
- `target/debug/moai docs-status --project .`: 받은편지함(unfolded) 5개 SPEC, 안내서에 아직 없는(missing) 18개 SPEC. `moai docs-collect`의 22개 블록을 `target/agent-ruth/docs-collect.md`에 저장했어요 — 본문의 실제 소스예요.
- `target/debug/moai spec --help`: `new`가 SPEC 폴더와 spec.md를 하나 만들어요.

## 콘텐츠 소스

- 쪽별 목적과 명령 대응: 하네스 SPEC의 `ia.md`(25쪽 표). "본문을 채울 때 그 시점의 `moai help --all`과 다시 맞춰요"가 적혀 있어요.
- SPEC `## Docs` 절 모음: `moai docs-collect` 출력 22블록(위 실측). 키 설정 본문 자료는 카드 노트 11984(리더 확인, 2026-12-01): GLM 키 넣기(`moai key-set glm --prompt`, 파일·파이프 입력, `--shared` 공용 키), 확인(`moai key-status glm [--shared]`), 키 고르기 순서(ANTHROPIC_AUTH_TOKEN → 프로젝트 키 → 공용 키), 보관함 위치 `~/.moai/vault`, `moai cc`는 보관함을 쓰지 않음.
- Agentic Git Flow 개념: `skills/moai/references/flows/next-flow.md`(2026-12-01 읽음)와 카드 노트 11388(사용자 선택 기록). NeXT 이름 풀이 "New · engineering · eXperience · Together"는 next-flow.md "The name" 절이에요.
- README 현황: `README.md`는 이미 실제 본문(설치·첫 실행·FAQ·호스트 표)이 있어요. 다만 Codex를 지원 host로 적은 문장은 tip과 달라요.
- Codex 철회: `docs/host-support-matrix.md` 83행 "철회됨(사용자 결정 2026-11-21): Codex 지원은 철회되어 MoAI가 지원하는 host가 아닙니다… `moai codex was removed: MoAI supports Claude Code and GLM only (moai cc | moai glm)`". README 표기를 Claude Code(+GLM 론처)로 바꾸는 근거예요.
- CONTRIBUTING.md는 Python 3과 Python 테스트(`python3 -m unittest discover`)를 요구하는데, tip은 Rust 전용 테스트이고 CI도 자체 Python 단계를 없앴어요(SPEC-20261130-ci-python-removal). 사용자 명령(2026-11-25, 이 프로젝트의 CLAUDE.local.md)도 Python 금지예요.
- README가 링크하는 커뮤니티 파일 존재(2026-12-01 `ls`): `SUPPORT.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md` 있음. `GOVERNANCE.md`, `CODEOWNERS`는 없음.
- README 문장을 잠근 테스트: 하네스 SPEC AC-25(`cargo nextest run --locked --offline --test docs_installer_paths --test host_small_fixes_cli`, 25 passed)와 AC-26(`product_cli`의 `card_ledger_wording_readme_says_cards_and_keeps_the_gate`). README를 고칠 때 이 문장들은 유지해요.
- C-657(GLM 이름 키)은 다른 세션이 작업 중(2026-12-01 `moai card show C-657`: state active, 워크트리 glm-key-modes). 이 SPEC은 노트 11984 내용까지만 쓰고, 이름 키는 C-657 랜딩 뒤에 더해요(노트 12013).
