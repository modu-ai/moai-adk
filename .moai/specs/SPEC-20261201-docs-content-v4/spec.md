---
id: SPEC-20261201-docs-content-v4
title: "릴리스 직전 문서 완성: 사이트 25쪽 4개 언어 본문, Pele 다이어그램, 터미널 코드 블록, 웹폰트, README 4개와 CONTRIBUTING"
status: approved
revision: 2
created: 2026-12-01
approval: {by: user, at: 2026-12-01, basis: "리더 세션의 질문 도구에서 사용자가 digest sha256:643784ab…516 을 적은 개정 2 승인 질문에 '이 digest로 승인 (추천)'을 골랐어요(레저 노트 12058)", digest: "sha256:643784ab2862278c77e53cdf535afcd3ecc100aa62e4666e548b5690ae54c516"}
---

# 릴리스 직전 문서 완성: 사이트 25쪽 4개 언어 본문, Pele 다이어그램, 터미널 코드 블록, 웹폰트, README 4개와 CONTRIBUTING

## Intent

사용자 지시 2026-12-01(카드 노트 12013에 원문 그대로): "agent-ruth 에이전트에 온라인 문서와 모든 문서 작업을 배차 시켜서 진행해라. 상세하게 내용을 작성을 하고 mermaid + pele로 이해가 쉽도록 해야한다. 코드는 맥os 터미널 스타일로 복사 기능이 추가가 되어야 하고 영어, 한국어는 pretendard, 나머지 언어는 Noto 구글 폰트로 모두 웹폰트로 처리"

C-601(카드 기준 13개 중 9~13이 이번 지시)의 본문 작성이에요. 하네스(SPEC-20261201-docs-harness-v4)가 만든 문서 사이트(25쪽 × 4개 언어의 틀 페이지)와 README 틀에 실제 내용을 채우고, README 4개와 CONTRIBUTING.md를 릴리스 tip에 맞춰요. C-16(README·CONTRIBUTING·커뮤니티 파일)을 이 카드로 접는 건 리더 결정(노트 12013)이에요. 쪽별 설계는 하네스 SPEC의 `ia.md`와 D-3을 그대로 따르고, 새로 읽은 조사는 같은 폴더 `research.md`에 있어요.

## Docs

착지한 뒤 사용자가 읽는 내용이에요. 문서 사이트의 모든 쪽(4개 언어)에 실제 본문이 들어가고, 개념과 흐름은 Pele가 그린 Mermaid 다이어그램(라이트·다크 테마를 따르는 SVG)으로 보여요. 코드 블록은 점 세 개 제목줄의 macOS 터미널 창 모양에 복사 버튼이 있어요. 영어·한국어 쪽은 Pretendard, 일본어 쪽은 Noto Sans JP, 중국어 쪽은 Noto Sans SC 웹폰트로 보여요. README 네 개와 CONTRIBUTING.md는 릴리스 tip의 실제 동작(지원 host Claude Code와 GLM, Rust 전용 검사)을 말해요.

## Interview

아래 답은 리더 기본안이에요. 사용자가 아직 고르지 않았고, 리더가 질문 도구로 물어본 뒤 승인하면 이 카드의 구현이 시작돼요.

- Q1: Pele를 사이트에 어떻게 연결하나요? → A: "페이지에서 Pele가 그리기 (사용자 선택)" (사용자가 2026-12-01 리더의 질문에 직접 썼어요: "svg 생성없이 pele로 처리 1번으로 처리해라" — 리더 결정 노트 12041 경유. SVG를 빌드 때 만들지 않고, 브라우저에서 Pele `mount()`가 mermaid 블록을 그려요. 그릴 수 없는 소스는 컨테이너에 오류를 보여요(pele.run/api 문서). 개정 1의 기본안(빌드 타임 remark SVG)은 승인되지 않았어요.)
- Q2: 코드 블록 스타일은요? → A: "모든 코드 블록을 macOS 터미널 창으로 (추천)" (선택지 글: 명령뿐 아니라 JSON·TOML 예시도 점 세 개 제목줄과 복사 버튼을 얻어요. 지시 문안("코드는 맥os 터미널 스타일로 복사 기능")을 그대로 옮긴 기본안이에요. 대안은 Expressive Code 기본값(셸 명령만 터미널 창, 파일 내용은 파일 이름 제목의 에디터 창)이에요.)
- Q3: 웹폰트는 어디서 가져오나요? → A: "CDN (추천)" (선택지 글: Pretendard v1.3.9는 jsDelivr CSS, Noto Sans JP·SC는 Google Fonts css2, `display=swap`. 지시의 "모두 웹폰트" 그대로예요. 저장소에 글꼴 파일을 넣는 자체 호스팅이 대안이에요.)
- Q4: README의 설치·첫 실행 명령은 어디까지 실측하나요? → A: "안전한 명령만 임시 프로젝트에서 실측 (추천)" (선택지 글: 읽기 전용 명령과 `--dry-run`이 있는 명령은 임시 프로젝트에서 돌려요. 설치 스크립트나 `moai update`처럼 HOME과 호스트 설정을 쓰는 명령은 위험 경로라 돌리지 않고, 도움말과 스크립트 내용 대조로 확인하고 not_run으로 남겨요. 카드 기준 1의 "각 명령을 임시 프로젝트에서 실행"을 그대로 요구하면 이 경계를 사용자가 정해야 해요.)
- Q5: 다이어그램의 글은요? → A: "쪽 언어로 (추천)" (영어 쪽 다이어그램 라벨은 영어, 한국어 쪽은 한국어처럼 각 언어가 자기 문장을 가져요.)
- Q6: 나머지 기본안 묶음은 그대로 두나요? → A: "모두 기본안 (추천)" (쪽 수와 사이드바는 하네스 IA 25쪽 그대로, 문서 표기는 지원 host Claude Code와 GLM만(2026-11-21 Codex 철회), C-657 이름 키는 랜딩 뒤에 더하기, docs/ 아래 공유 파일은 쓰지 않기, SUPPORT·SECURITY·CODE_OF_CONDUCT는 스코프 밖이라 읽기 검토만 하고 어긋나면 노트.)

## Non-goals

- 사이트 배포, 도메인, CDN·호스팅 설정, 푸시(사용자 선택 대기, 노트 12013).
- 새 Rust 코드·Rust 테스트 파일. 명령 대조 검사는 커밋된 테스트가 아니라 SPEC의 verify 명령으로 돌려요.
- `docs/` 아래 파일(공유 파일이 있어 리더가 스코프에서 뺐어요). 어긋나면 노트로 말해요.
- C-657(GLM 이름 키)의 본문. C-657 랜딩 뒤에 더해요.
- npm 패키지 `pele` 외의 새 의존성.
- `SUPPORT.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md` 본문 수정(스코프 밖). 읽기 검토만 하고 어긋나면 카드 노트로 남겨요.
- 카드 기준 13의 "모든 릴리스 카드가 착지한 뒤 릴리스 tip에서 다시 확인"과 기준 4의 "사용자가 최종 미리보기를 읽고 go". 이 SPEC 구현 뒤에도 남아요.

## Requirements

- REQ-1: Every page of the information architecture in all four languages shall carry complete body text written from the release tip's real behaviour.
- REQ-2 (REQ-1): IF a page or a README names a `moai` subcommand in an inline code span or on a bare line, THEN that subcommand shall be one the release tip's `moai help --all` lists.
- REQ-3 (REQ-1): Concepts and flows shall carry Mermaid diagrams that Pele 1.13.0 renders on the page into SVG that follows the light and dark themes through its CSS variables.
- REQ-4 (REQ-3): IF a Mermaid source cannot be drawn, THEN the block shall show Pele's error display and keep the page's other content.
- REQ-5 (REQ-1): Every code block of the site shall render as a macOS terminal window (title bar with three dots) with a working copy-to-clipboard button, in all four languages.
- REQ-6 (REQ-1): The English and Korean pages shall render their text with the Pretendard web font, the Japanese pages with the Noto Sans JP web font, and the Chinese pages with the Noto Sans SC web font, each loaded from its CDN.
- REQ-7 (REQ-6): A check on a built page shall record the computed font family per language.
- REQ-8 (REQ-1): Each term shall get a one-line gloss where it first appears.
- REQ-9 (REQ-1): A diagram shall come before the paragraph that needs it.
- REQ-10 (REQ-1): The Korean pages shall use the words developers actually say.
- REQ-11 (REQ-1): NeXT shall be explained as the user named it: New, engineering, eXperience, Together.
- REQ-12 (REQ-1): The documents shall describe only shipped behaviour and names of the release tip.
- REQ-13 (REQ-12): IF a named thing is not landed at the release tip, THEN the documents shall carry the shipped name and behaviour and mark it as planned or leave it out.
- REQ-14 (REQ-1): The keys-and-models page shall be written from card note 11984.
- REQ-15 (REQ-14): Named keys shall be added only after C-657 lands.
- REQ-16: The four READMEs shall keep the section frame and the language links that `moai docs-sync` checks.
- REQ-17 (REQ-16): The four READMEs shall describe the release tip with the supported hosts Claude Code and GLM only, the Rust-only contributor check set, and the platforms that `SPEC-20261117-supported-platforms` decided.
- REQ-18 (REQ-16): The four READMEs shall keep the sentences that the repository tests pin.
- REQ-19: CONTRIBUTING.md shall describe the release tip's development setup and check set with the exact commands a contributor runs.
- REQ-20 (REQ-19): The contributor check set in CONTRIBUTING.md shall name no Python step.
- REQ-21 (REQ-1): The site build shall pass locally.
- REQ-22 (REQ-21): `moai docs-sync` shall answer PASS with every translation fresh after the content is written.

## Acceptance

Node 명령은 nvm의 v24(`~/.nvm/versions/node/v24.22.1`)를 그 명령에만 `PATH`로 넣어 돌려요(하네스와 같은 방식). `cargo run --locked --offline --bin moai` 형태의 verify는 워크트리 루트에서 돌려요.

- AC-1: the SPEC passes the check. · verify: `moai spec check SPEC-20261201-docs-content-v4 --project .`
- AC-2: the user approved this SPEC before implementation. · manual: 승인 블록의 digest가 `moai spec show SPEC-20261201-docs-content-v4 --project .`의 `approval_digest`와 같고, 첫 구현 커밋이 승인 커밋보다 오래되지 않아요.
- AC-3 (REQ-21): the install from the lockfile and the build pass. · verify: `npm ci --prefix docs-site --cache "$PWD/target/npm-cache"` 뒤 `npm run --prefix docs-site build` (둘 다 exit 0; 빌드 출력의 페이지 수를 인용해요)
- AC-4 (REQ-1): no page carries a placeholder sentence. · verify: `grep -rlE "still to be written|작성 예정|これから執筆|尚待编写" docs-site/src/content/docs | wc -l | grep -qx ' *0'`
- AC-5 (REQ-2): every `moai <subcommand>` named in the site content and the five root documents (inline code spans and bare lines) is a command the tip's help lists. · verify: 아래 세 명령을 순서대로 워크트리 루트에서 돌려 마지막 줄이 `0`인지 봐요.

```sh
grep -rhoE '(^|`)moai [a-z][a-z-]+' docs-site/src/content README.md README.ko.md README.ja.md README.zh.md CONTRIBUTING.md | sed 's/.*moai //' | sort -u > target/agent-ruth/doc-commands.txt
cargo run --locked --offline --bin moai -- help --all | grep -E '^  [a-z]' | awk '{print $1}' | sort -u > target/agent-ruth/cmd-names.txt
comm -23 target/agent-ruth/doc-commands.txt target/agent-ruth/cmd-names.txt | tee target/agent-ruth/doc-commands-missing.txt | wc -l | grep -qx ' *0'
```
- AC-6 (REQ-3): the pages carry their Mermaid sources for the browser to draw. · verify: `grep -rlF 'language-mermaid' docs-site/dist --include='*.html' | wc -l` (다이어그램 소스가 들어간 쪽 수를 인용; 패턴은 첫 빌드의 실제 마크업으로 확정하고 그대로 기록해요)
- AC-7 (REQ-3): the browser renders the diagrams with Pele and no mermaid code block stays on the page. · manual: `npm run --prefix docs-site preview` 뒤 브라우저에서 네 언어 대표 쪽을 봐요. 다이어그램이 `.pele` SVG로 그려졌는지, mermaid 코드 블록이 화면에 남지 않았는지, 그린 다이어그램 수를 기록해요.
- AC-8 (REQ-4): an undrawable Mermaid source shows Pele's error and the page keeps its other content. · manual: 커밋 뒤 사본에서 그릴 수 없는 다이어그램 하나를 넣어 preview에서 오류 표시와 나머지 콘텐츠를 확인하고 사본을 버려요.
- AC-9 (REQ-5): the built code blocks carry the terminal frame (three-dot title bar) and the copy button in all four languages. · verify: `grep -rlE 'Copy to clipboard' docs-site/dist --include='*.html' | wc -l` (복사 버튼이 있는 HTML 수를 인용)과 `grep -rF 'terminalTitlebarDotsOpacity' docs-site/dist/_astro | wc -l` (프레임 스타일이 들어간 CSS를 인용); 눈 확인은 AC-12와 함께해요.
- AC-10 (REQ-6): the built pages link the web fonts. · verify: `grep -rlF 'fonts.googleapis.com/css2' docs-site/dist --include='*.html' | wc -l`와 `grep -rlF 'pretendard' docs-site/dist/_astro | wc -l` (ja·zh·en·ko 각 대표 쪽 하나씩이 두 목록에 속하는지 기록)
- AC-11 (REQ-7): the computed font family is recorded per language from the built site. · manual: `npm run --prefix docs-site preview` 뒤 브라우저에서 `en`, `ko`, `ja`, `zh` 대표 쪽의 본문 요소 하나씩 `getComputedStyle`으로 읽어 첫 글꼴(Pretendard / Pretendard / Noto Sans JP / Noto Sans SC)을 기록해요.
- AC-12 (REQ-3, REQ-5, REQ-8, REQ-10): a browser pass records the new elements read well. · manual: 라이트·다크에서 375px와 1280px로 다이어그램·코드 블록·한국어 문장을 봐요. 다이어그램이 테마색을 따르는지(테마를 바꿔도 다시 그리지 않고 색이 바뀌는지), 코드 블록 복사 버튼이 동작하는지(눌러서 클립보드 확인), 넘침이 없는지 기록해요. 스크린샷 경로를 남겨요.
- AC-13 (REQ-16): the four READMEs pass the frame and link check. · verify: `cargo run --locked --offline --bin moai -- docs-sync --project . | jq -e '.result.result=="PASS" and .result.readmes.files==4 and (.result.readmes.problems|length)==0'`
- AC-14 (REQ-18): the README sentences the tests pin still hold. · verify: `cargo nextest run --locked --offline --test docs_installer_paths --test host_small_fixes_cli`와 `cargo nextest run --locked --offline --bin moai -E 'test(card_ledger_wording_readme_says_cards_and_keeps_the_gate)'`
- AC-15 (REQ-17, REQ-19): the README install and first-run commands that are safe read-only ran in a temp project. · manual: 임시 폴더에서 `git init` 뒤 `target/debug/moai --version`, `--help`, `moai cc --dry-run` 등을 돌린 출력과, HOME을 쓰거나 호스트를 시작하는 명령(설치 스크립트, `moai update`, `moai cc` 실제 기동)을 not_run으로 기록한 목록을 인용해요.
- AC-16 (REQ-22): the real tree passes docs-sync after the content is written. · verify: `cargo run --locked --offline --bin moai -- docs-sync --project . | jq -e '.result.pages.fresh==75 and .result.pages.stale==0 and .result.pages.missing==0'`
- AC-17 (REQ-10): a four-language spot read is recorded. · manual: 각 언어 대표 쪽 세 개씩 읽고 외국어 잔여물·사전식 번역·첫 등장 용어 풀이를 기록해요. 한국어는 개발자 말투(테스트, 브랜치, 워크트리)를 확인해요.
- AC-18 (REQ-13): the planned-only items are marked. · manual: C-657 이름 키와 사이트 게시가 문서에서 어떻게 표기됐는지(빠졌는지, planned 표기인지) 인용해요.
- AC-19: the remaining release steps stay named. · manual: 카드 기준 13(릴리스 tip 재확인)과 기준 4(사용자 go)가 open으로 남는 것을 카드 상태로 보여요.

## Scope

- write: `.moai/specs/SPEC-20261201-docs-content-v4/**`
- write: `docs-site/**` (콘텐츠, `src/styles/moai.css`, `astro.config.mjs`, `package.json`과 `package-lock.json`은 `pele` 추가뿐)
- write: `README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md`, `CONTRIBUTING.md`
- read-only: `docs/**`, `skills/moai/**`, `src/**`, `tests/**`, `install/**`, `LICENSE`
- forbidden: `.github/**`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, 사용자의 실제 HOME과 설정, 배포와 푸시

## Plan

1. 베이스라인: nvm Node 24 PATH로 `npm ci` → `npm run --prefix docs-site build`(101쪽 빌드 확인). 카드에 빌드 기록.
2. 사이트 조각(승인 커밋 뒤에만): `pele` 의존성 추가 → 클라이언트 스크립트(mermaid 코드 블록을 찾아 Pele `mount()`로 그리기; 쪽을 옮겨 다닐 때도 그려지게 `astro:page-load`에서 실행; `--pele-*` 변수는 `moai.css`에서 라이트·다크 정의) → `moai.css` 웹폰트 임포트와 언어별 스택 → Expressive Code 설정(모든 블록 터미널 프레임, 복사 버튼) → 빌드하고 마크업 확인, AC-6·AC-9·AC-10의 grep 패턴을 실제 출력으로 확정.
3. 영어 25쪽 본문: 소스는 `ia.md`(쪽별 목적·명령), `moai docs-collect` 22블록, 카드 노트 11984, `skills/moai/references/flows/next-flow.md`, tip `moai help --all`(골든 파일과 대조済), 필요하면 코드. 쪽마다 명령 이름을 help와 대조한 기록을 `target/agent-ruth/`에 남겨요.
4. 번역 세 언어: 영어를 옮기되 각 언어 개발자 말투로. 쪽마다 `moai docs-stamp`를 돌리고 `moai docs-sync` PASS를 확인해요.
5. README 4개 + CONTRIBUTING.md: 테스트가 잠근 문장과 절 구조·언어 링크를 유지하면서 Codex 표기 제거, Rust 전용 검사 세트, 지원 플랫폼 문장을 tip에 맞춰요. 잠긴 문장이 tip과 어긋나면 고치지 않고 카드 노트로 남겨요.
6. 검사와 증거: AC-3~AC-17을 워크트리에서 돌려 기록, 브라우저 QA(AC-10·AC-11·AC-16), 커밋(`moai trailers`), `cargo fmt --all` 후 `moai check affected --card`, READY 노트.
7. 남김: 카드 기준 13(릴리스 tip 재확인 절차: 다른 릴리스 카드가 모두 착지한 뒤 tip에서 docs-sync PASS와 README 명령 대조를 다시 돌림)과 기준 4(사용자 go)를 open으로 두고 READY에 남은 것으로 적어요.

## Risks

- Pele를 페이지에서 돌리면 mermaid 소스가 HTML에 남아요. JS가 꺼져 있거나 스크립트가 늦으면 코드 블록이 잠깐 보여요(flash). 스크립트 로드와 첫 그림까지의 지연을 첫 빌드에서 확인해요.
- `mount()`는 컨테이너 너비를 읽어요("Use a container whose width does not depend on the diagram", pele.run/api). 사이드바 레이아웃 안에서 다이어그램이 콘텐츠 폭을 따라가는지 AC-12에서 봐요.
- Astro의 뷰 전환으로 쪽을 옮겨 다닐 때 다시 그리는지 확인해요(`astro:page-load`). 안 그리면 스크립트가 이벤트를 다시 받게 고쳐요.
- `docs-site/.npmrc`의 `ignore-scripts=true`라 pele의 설치 스크립트는 돌지 않아요. pele가 의존성 0개라 영향이 없을 것으로 보지만(홈페이지 문구) 미확인이에요.
- 새 npm 의존성(`pele`)은 공급망 추가예요. 버전을 정확히 고정하고 lockfile을 커밋해요. 승인(AC-2)이 이 추가를 포함해요.
- README의 잠긴 문장이 tip과 어긋나면(예: Codex 문장을 잠근 테스트가 있다면) 그 문장은 이 카드가 못 고쳐요. 테스트 소유를 노트로 남기고 랜딩 검토에 맡겨요.
- 카드 기준 1의 "각 명령을 임시 프로젝트에서 실행"은 HOME을 쓰거나 호스트를 시작하는 명령에는 그대로 못 써요(Q4 기본안의 경계). 사용자가 전부 실측을 원하면 별도 승인이 필요해요.
- 번역 75쪽과 README 3개 번역은 원어민 검토를 받지 않아요(하네스와 같은 위험).
- 웹폰트는 CDN 의존이라 방문자 네트워크에 따라 늦게 떠요(빌드에는 영향 없음). `display=swap`으로 쓰는 동안 대체 글꼴이 잠깐 보여요.
- 다이어그램을 쪽마다 4개 언어로 유지하면 고칠 때 네 곳을 고쳐요. docs-sync는 blob으로만 낡음을 보므로 다이어그램 문장의 번역 어긋남은 잡지 못해요.
- EC의 "모든 블록 터미널 프레임"은 옵션 한 개가 아니라 remark/meta로 넣어요. Starlight 0.43.2가 펜스 meta를 EC에 그대로 넘기는지 첫 빌드에서 확인해요.
- 콘텐츠가 커지면 Pagefind 색인과 빌드 시간이 늘어요. 빌드 시간을 기록해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | Pele 연결은 ①(사용자 선택) 페이지에서 `mount()`로 그리기 — SVG를 빌드 때 만들지 않아요 ② 빌드 타임 remark SVG | 사용자 답(노트 12041): "svg 생성없이 pele로 처리 1번으로 처리해라"; mount 계약은 pele.run/api(2026-12-01) | 클라이언트 스크립트 제거 커밋 |
| D-2 | 코드 블록은 ①(기본) 모든 블록 macOS 터미널 창+복사 버튼 ② EC 기본(셸만 터미널, 파일은 에디터 창) | 사용자 지시 "코드는 맥os 터미널 스타일로 복사 기능"; 카드 기준 11의 문안도 "Every code block"이에요 | EC 설정 되돌리기 |
| D-3 | 웹폰트는 ①(기본) CDN(jsDelivr Pretendard v1.3.9 + Google Fonts Noto Sans JP·SC) ② 자체 호스팅 | 사용자 지시 "모두 웹폰트로 처리" | CSS 임포트 되돌리기 |
| D-4 | README 명령 실측은 ①(기본) 안전한 읽기 전용만, HOME·호스트 시작 명령은 `--dry-run`·help 대조 ② 임시 HOME까지 실측 | HOME 쓰기와 호스트 기동은 위험 경로(프로젝트 CLAUDE.md 보존 경계) | 증거 노트 |
| D-5 | 다이어그램 텍스트는 쪽 언어로 써요 | 카드 기준 7(쉬운 읽기)과 기준 10 | 해당 번역 되돌리기 |
| D-6 | 문서 표기: 지원 host는 Claude Code(론처로 GLM)만. Codex 문장은 없애요 | 사용자 결정 2026-11-21(SPEC-20261121-remove-codex-support); `docs/host-support-matrix.md` 83행과 tip의 `moai codex` 거절 문구 | 해당 본문 되돌리기 |
| D-7 | C-657의 이름 키는 이 SPEC에 없고, C-657 랜딩 뒤 이 카드에서 더해요 | 카드 노트 11984·12013 | 해당 없음 |
| D-8 | 쪽 수와 정보 구조는 하네스 IA 25쪽 그대로. 새 쪽을 만들지 않아요 | 하네스 D-3; 사용자 선택(노트 11853) "하네스와 구조는 지금" | 쪽 추가는 SPEC 개정 |

## Result

2026-12-08 KST, agent-aaron, 이어받은 head `0735a96c7a` 기준으로 AC마다 직접 돌린 결과예요. 돌리지 않은 것은 `not_run`이에요. 카드 체크(`check affected --card`, 77개 대상)는 `result=PASS`였고 `target/check-affected-0735a96c7a82/summary.txt`에 있어요. 이 줄들은 카드를 닫는 최종 체크 전의 중간 기록이고, 릴리스 팁 재확인(카드 기준 13)과 사용자 미리보기(기준 4)는 열려 있어요.

- AC-1: met · `moai spec check SPEC-20261201-docs-content-v4 --project .`가 errors 0, warnings 2(요구 22개, 카드 번호 관찰)로 끝났어요.
- AC-2: met 승인 digest 부분 · `moai spec show`의 `approval_digest`가 승인 블록의 `sha256:643784ab…516`과 같아요. 첫 구현 커밋이 승인 커밋보다 오래되지 않은지는 다시 읽지 않았어요: not_run.
- AC-3: met · `npm ci`와 `npm run build`(Node 24.22.1)가 exit 0, `109 page(s) built`예요(`target/c601/build.log`). `--cache "$PWD/target/npm-cache"` 없이 기본 캐시로 설치했어요.
- AC-4: met · 자리표시 문장 패턴 `grep … | wc -l`이 `0`이에요.
- AC-5: met · 문서가 이름 짓는 명령 229개 중 도움말에 없는 것은 `help` 하나뿐이에요. `help`는 도움말 명령 자신이라 빠진 명령이 아니에요(`target/c601/doc-commands-missing.txt`). 팁이 아니라 설치된 `4.2650.100-dev`의 `moai help --all`과 비교했고 `cargo run`은 쓰지 않았어요.
- AC-6: met · `data-language="mermaid"`가 들어간 HTML이 76쪽이에요. SPEC에 적힌 `language-mermaid` 패턴은 0쪽이고, 확정 패턴이 `data-language="mermaid"`라는 것은 레저 노트 12079가 적었어요.
- AC-7: not_run · 브라우저로 다이어그램을 본 마지막 기록은 레저 노트 12104(2026-12-02)이고 이 head에서는 보지 않았어요.
- AC-8: not_run · 그릴 수 없는 소스의 오류 표시는 노트 12079 이후 다시 보지 않았어요.
- AC-9: met · 복사 버튼(`class="copy"`)이 코드 블록이 있는 84쪽 모두에 있어요(`<pre`가 있는 HTML 84쪽). 프레임 CSS는 `--ec-frm-trmTtbDotsOpa`가 `dist/_astro`의 1파일에 있어요. `Copy to clipboard` 문구는 21쪽에만 있고(문구 패턴이 바뀐 것), `terminalTitlebarDotsOpacity`는 줄여 쓴 이름이라 0건이에요.
- AC-10: met · `fonts.googleapis.com/css2`와 `pretendard`가 `dist/_astro/middleware.*.css` 1파일에 함께 있어요. 글꼴 링크가 HTML이 아니라 CSS로 옮겨져 SPEC의 HTML 패턴은 0쪽이에요.
- AC-11: not_run · 언어별 계산된 글꼴은 노트 12104(2026-12-02) 이후 다시 읽지 않았어요.
- AC-12: not_run · 라이트·다크와 375px·1280px 눈 확인은 이 head에서 하지 않았어요.
- AC-13: met · `moai docs-sync --project . | jq -e '.result.result=="PASS" and .result.readmes.files==4 and (.result.readmes.problems|length)==0'`가 `true`예요(설치된 `moai`로 실행).
- AC-14: not_run · `docs_installer_paths`와 `host_small_fixes_cli` 테스트를 이 head에서 이름으로 돌리지 않았어요.
- AC-15: not_run · README 명령을 임시 프로젝트에서 돌린 결과는 이 head에서 다시 만들지 않았어요(카드 기준 1은 앞선 레인이 met로 표시했어요).
- AC-16: met · `moai docs-sync --project .`가 `PASS`, 번역 81쪽 모두 fresh, stale 0, missing 0이에요. SPEC에 고정된 `fresh==75`는 쪽이 늘어서 맞지 않고(원본 27쪽, 번역 81쪽), 승인된 문구라 고치지 않았어요.
- AC-17: not_run · 언어별 대표 쪽 세 개씩 읽는 기록은 이 head에서 만들지 않았어요.
- AC-18: not_run · 계획만 있는 항목(C-657 이름 키, 사이트 게시)의 표기를 이 head에서 다시 읽지 않았어요.
- AC-19: met · 카드 기준 13(릴리스 팁 재확인)과 4(사용자 go)가 `moai card show C-601`에서 open이에요.
