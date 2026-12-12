---
id: SPEC-20261204-browser-support
title: "브라우저 지원을 Chrome DevTools MCP와 Claude in Chrome으로 좁히고, 웹 프로젝트에서만 DevTools MCP를 묻어요"
status: approved
revision: 2
created: 2026-12-04
branch: spec/browser-support-20261204
approval: {by: user, at: 2026-12-04, basis: "리더 ANSWER(2026-12-04): 사용자가 리더 창의 AskUserQuestion에서 \"승인 (추천)\"을 골랐어요. 개정 1 승인(digest sha256:5921d34f2b74b093a316e8e6ac6586e90f4ea78cc1e91e15afad7b77af97d514, 레인이 spec show로 재판독해 같았어요). 개정 2는 AC-4의 verify 명령 두 번째 대상을 project_update_plan_cli에서 skill_text_fixtures로 바꾼 verify-only 교정이에요 — project_update_plan_cli는 /moai update 라우트의 시험이라 REQ-5·6의 문안 핀을 돌리지 않아 발견했어요. 개정 2의 사용자 승인: 사용자가 같은 선택 질문에서 \"승인 (추천)\"을 골랐어요(2026-12-04), 레인이 spec show로 같은 digest를 재판독했어요.", digest: "sha256:56b9d7c403c76d764f8b5c6a2c6e62fa562a786babfd0a98527490832773fca6"}
---

# 브라우저 지원을 Chrome DevTools MCP와 Claude in Chrome으로 좁히고, 웹 프로젝트에서만 DevTools MCP를 묻어요

## Intent

MoAI가 공식으로 지원하는 브라우저 도구는 Chrome DevTools MCP(감사의 기본 도구)와 Claude in Chrome(로그인된 페이지) 두 가지예요. aside와 Ego Lite는 지원을 철회하고 MoAI 저장소의 관련 글과 번들 레퍼런스를 지워요(카드 C-722 본문, 결정 노트 12588 — 방향, 2026-12-04). 함께 `/moai project`는 웹 프런트엔드 프로젝트에서만 Chrome DevTools MCP 사용 여부를 한 번 묻고, 예라고 하면 버전이 고정되고 개인정보 플래그가 붙은 항목을 프로젝트 .mcp.json에 써요(결정 노트 12590 — 범위, 2026-12-04). 이 SPEC은 스킬 문안·번들 레퍼런스·인터뷰 단계가 본체예요. 읽는 사람은 승인하는 사용자, 라우트를 돌리는 세션, 구현하는 레인이에요.

## Docs

- Chrome DevTools MCP: github.com/ChromeDevTools/chrome-devtools-mcp(Apache-2.0), v1.15.0(2026-12-02; 조사 2026-12-03 23:19Z, 공식 저장소와 docs/client-configurations.md:74). 설치는 `claude mcp add chrome-devtools --scope user npx chrome-devtools-mcp@latest`, Node LTS 필요. --no-usage-statistics(사용 통계는 기본 켬), --no-performance-crux(트레이스 URL이 CrUX로 갈 수 있음)를 프로젝트 항목에 붙여요.
- Claude in Chrome: code.claude.com/docs/en/chrome — 로그인 상태를 공유하고 창이 눈에 보여요. API 키 로그인과 WSL 제약은 공식 문서가 기록해요.
- 결정 노트 12588(방향: DevTools MCP + Chrome, aside·Ego Lite 철회), 12590(범위: 웹 프로젝트에서 물어보고, 예 시 버전 고정 + 두 플래그, 승인 기록, 사용자 범위 명령은 표시만, 비웹 무변경).
- 철회 대상: SPEC-20261125-optional-browser-refs(draft — status를 withdrawn으로 기록).
- 손대지 않는 곳: src/project_update/leftovers.rs의 "aside"는 영어 단어(set aside)라 브라우저와 무관해요.

## Non-goals

- Chrome DevTools MCP의 설치 실행 — 설치는 사용자 설정을 바꿔요. MoAI 글은 공식 안내를 가리키고, 사용자 범위 설정의 명령은 보여 주기만 해요.
- 플래그 목록을 MoAI 글에 베끼는 일 — 프로젝트 .mcp.json에 쓰는 항목과 공식 문서 링크만 남겨요.
- 감사 브라우저 단계의 not_run 규칙 변경 — 선택한 도구가 없으면 지금처럼 not_run이에요.
- 사용자가 이미 설치한 Ego Lite 스킬 파일의 삭제 — 사용자 범위예요. MoAI 저장소의 레퍼런스·문안만 지워요.

## Requirements

- REQ-1: The two browser guidance passages (skills/moai/references/internal/web-pages.md:5,7 and the `## Web pages` section of skills/moai/workflows/audit.md) shall name only Chrome DevTools MCP as the default browser of an audit and Claude in Chrome for signed-in pages, drop aside and Ego Lite, and keep the not_run rule for a missing tool · failure: none — the public-page connection check stays
- REQ-2 (REQ-1): The removal of the aside adapter file (skills/moai/references/adapters/aside.md) shall carry the adapter list of tests/product_cli.rs and the source manifest entry with it · failure: none
- REQ-3 (REQ-1): The removal of the bundle references moai-ref-aside-browser and moai-ref-ego-browser from templates/bundle-packs shall carry tests/optional_browser_refs_cli.rs, the repo-scan row and the agents/moai/e2e-tester.md line with it · failure: none
- REQ-4: The draft SPEC-20261125-optional-browser-refs shall be recorded as withdrawn · failure: none
- REQ-5: /moai project shall ask about Chrome DevTools MCP once, only for a web frontend project (a package.json manifest whose dependencies include React, Next, Vite or similar) and write on yes a pinned, privacy-flagged entry of the project .mcp.json carrying the two privacy flags and the approval record · failure: none — a no answer and a non-web project change no MCP configuration, and the user-scope command is only shown, never run
- REQ-6 (REQ-5): The project workflow completion condition ("no MCP configuration was created or changed", skills/moai/workflows/project.md:95) shall gain the exception for the yes answer · failure: none
- REQ-7: Everything this SPEC does not touch shall stay exactly as before · failure: none — the adapter list shape, the bundle pack format, the interview order and the not_run rule keep their rules

## Acceptance

- AC-1 (REQ-1): 스킬 문안 핀이 두 문단에서 두 도구만 이름하는 것과 not_run 문장을 고정해요 · verify: `cargo nextest run --locked --offline --test skill_text_fixtures`
- AC-2 (REQ-2, REQ-3): 어댑터 삭제와 번들 레퍼런스 두 개의 삭제가 테스트로 고정돼요 · verify: `cargo nextest run --locked --offline --test product_cli --test optional_browser_refs_cli`
- AC-3 (REQ-4): 철회 기록이 SPEC 상태에서 읽혀요 · verify: `manual: moai spec show SPEC-20261125-optional-browser-refs` — status가 withdrawn이에요
- AC-4 (REQ-5, REQ-6): 웹 프런트엔드 판별, 한 번의 질문, .mcp.json 항목(버전 고정 + 두 플래그), 아니오·비웹 무변경, 완료 조건 예외가 테스트로 고정돼요 · verify: `cargo nextest run --locked --offline --test project_detect_cli --test skill_text_fixtures`
- AC-5 (REQ-1..REQ-7): 카드 영수증이 최종 head에서 통과해요 · verify: `moai check affected --card <base>..HEAD`

## Scope

- write: skills/moai/references/internal/web-pages.md
- write: skills/moai/workflows/audit.md
- write: skills/moai/workflows/project.md
- write: skills/moai/references/adapters/aside.md (삭제)
- write: templates/bundle-packs/ (packs.json, moai-ref-aside-browser·moai-ref-ego-browser 폴더 삭제)
- write: src/project_detect.rs (웹 프런트엔드 판별)
- write: src/project_update.rs와 src/project_update/ (MCP 질문·.mcp.json 항목의 plan·apply — 새 단계 모듈 하나를 포함)
- write: tests/skill_text_fixtures.rs, tests/product_cli.rs, tests/optional_browser_refs_cli.rs, tests/project_detect_cli.rs, tests/project_update_plan_cli.rs
- write: agents/moai/e2e-tester.md (한 줄 정리)
- write: tools/repo_scans.json via `card line-lease` (공유 파일 — 스캔 행 정리)
- write: skills/moai/references/source-manifest.json via `card line-lease` (공유 파일 — 어댑터 항목 정리)
- write: .moai/specs/SPEC-20261204-browser-support/, .moai/specs/SPEC-20261125-optional-browser-refs/ (철회)
- read-only: src/project_update/leftovers.rs(무관 확인), code.claude.com/docs/en/chrome, github.com/ChromeDevTools/chrome-devtools-mcp, 공식 mcp 문서(.mcp.json의 프로젝트 서버 첫 사용 승인 확인)
- forbidden: 사용자 범위 설정의 실행·수정, 플래그 목록의 MoAI 글 복제, not_run 규칙 약화, 감사 기본 도구를 Chrome DevTools MCP 외로 바꾸는 문안

## Plan

1. 승인 뒤: RED(스킬 문안 핀 갱신, AC-4 단계 테스트) → 문안 교체·aside 어댑터·번들 레퍼런스 두 개 삭제 → project_detect의 웹 프런트엔드 판별과 MCP 질문·.mcp.json plan·apply 단계 → GREEN.
2. .mcp.json 항목의 정확 형태(버전 고정 방식, 플래그 argv)는 공식 문서를 다시 읽어 구현 전 확정하고 출처·시각을 노트에 적어요.
3. 프로젝트 서버가 Claude Code에서 첫 사용 승인을 받는지 공식 mcp 문서로 확인하고 결과를 노트에 적어요(결정 노트 12590의 확인 사항).
4. `cargo fmt --all` 후 `moai check affected --card`, SPEC Result.

## Risks

- skills/** 문안 변경은 골든·핀 시험에 파급돼요 — 변경 전 grep으로 핀을 모두 확인해요(next-flow.md 8180 바이트 상한 같은 텍스트 상한 테스트 포함).
- .mcp.json은 프로젝트 신뢰 설정과 연결돼요 — 항목은 버전 고정 + 개인정보 플래그의 최소 상태로 쓰고, 첫 사용 승인은 호스트가 받는지 공식 문서로 확인해요.
- 번들 레퍼런스 삭제는 저장소 템플릿만 지워요 — 사용자가 설치한 번들과 무관해요.

## Interview

- none: 방향과 범위는 결정 노트 12588·12590(AskUserQuestion, 2026-12-04)이 정했어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 감사 기본 브라우저는 Chrome DevTools MCP, 로그인 페이지는 Claude in Chrome — aside·Ego Lite 철회 | 결정 노트 12588(사용자, 2026-12-04), 사용자가 전한 팀 경험 | 지원을 다시 넓히는 개정 |
| D-2 | DevTools MCP 질문은 웹 프런트엔드에서만, 한 번, 예 시에만 .mcp.json 기록 | 결정 노트 12590(사용자, 2026-12-04) | 웹 외에도 묻는 개정 |
| D-3 | .mcp.json 항목은 버전 고정 + --no-usage-statistics·--no-performance-crux | 결정 노트 12590(플래그 채택); 개인정보 최소화 | 플래그를 끄는 개정 |
| D-4 | 사용자 범위 설정의 설치 명령은 표시만 하고 도구가 실행하지 않음 | 결정 노트 12590; 설치는 사용자 설정 변경 | 설치 실행을 포함하는 개정 |
| D-5 | 신설 테스트 파일 없이 기존 대상에 단계 테스트를 추가 | 최소 변경; areas.toml 등록 불요 | 별도 파일로 분리하는 개정 |
