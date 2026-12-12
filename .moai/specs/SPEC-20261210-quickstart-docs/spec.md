---
id: SPEC-20261210-quickstart-docs
title: "Quickstart page and README sections: launcher options, one card lap, and the update-versus-project distinction"
status: draft
revision: 1
created: 2026-12-10
branch: spec/quickstart-docs-20261210
---

# Quickstart page and README sections: launcher options, one card lap, and the update-versus-project distinction

## Intent

v4 배포를 앞둔 문서의 빠른 시작 길이 없다: 새 사용자가 `moai update` 후 무엇을 쳐야 하는지, 런처 옵션(-l, -a, --name/-n, -r, -c, --model, --effort, --key, --advisor, --permissions, --dry-run)이 무엇을 하는지, 카드 한 바퀴가 어떻게 도는지 한 장에서 따라 할 수 없다. 사용자는 또 프로젝트 시작 시 `/moai project`와 `/moai update`의 개념과 차이를 쉽게 이해할 수 있어야 한다고 직접 요청했다(사용자 결정 188 — v4 차단 카드). 이 SPEC은 문서 사이트의 빠른 시작 페이지(네 언어)와 README 네 개의 빠른 시작 절을 정의한다.

## Docs

새 사용자가 문서 사이트의 빠른 시작 페이지와 README의 빠른 시작 절에서: 설치 뒤 첫 명령, 런처 옵션 표, 카드 한 바퀴 예시, `moai update`(터미널)·`/moai project`(세션)·`/moai update`(세션)의 차이와 언제 무엇을 치는지를 한 표로 본다. 개념 소속: 시작 문서(start 섹션).

## Non-goals

- 런처 옵션의 동작 변경(문서만 바꾼다 — 옵션 사실은 설치된 빌드의 --help·--dry-run 출력에서만 옮긴다).
- 기존 start/install·first-run 페이지의 재작성(이 카드 범위 밖).
- Windows·Linux 실측(문서 페이지의 명령 예시는 macOS에서 실행해 기록한다).

## Requirements

- REQ-1: 문서 사이트에 `start/quickstart.md` 빠른 시작 페이지 shall 네 언어(영어·한국어·일본어·중국어)로 존재하고 사이드바 첫 자리에 놓인다.
- REQ-2 (REQ-1): IF 페이지가 사이드바에 오르면, THEN docs-site 빌드 shall 통과한다(`npm run build`).
- REQ-3: 페이지의 모든 명령과 옵션 shall 설치된 빌드의 `--help`·`--dry-run` 출력과 일치한다(없는 옵션을 지어내지 않는다; 옵션 사실은 C-925 랜딩 뒤 리더가 올린 설치본에서 옮긴다).
- REQ-4: 페이지의 카드 한 바퀴 예시의 명령 shall 임시 프로젝트에서 실제로 실행되고 그 결과가 이 SPEC의 Result와 카드 노트에 기록된다.
- REQ-5: 페이지와 README 절 shall `moai update`(터미널)·세션 안의 `/moai project`·세션 안의 `/moai update`의 차이를 한 표와 짧은 글로 설명하고, 그 내용이 `skills/moai/workflows/project.md`·`skills/moai/workflows/update.md`와 `moai update --help` 출력과 일치한다.
- REQ-6: README 네 개 shall 빠른 시작 절을 갖추고 문서 사이트의 빠른 시작 페이지로 연결한다(C-947 랜딩 뒤 마지막에 작성한다).
- REQ-7: 모든 문서 shall 번역 규칙을 따른다(영어 원문이 기준, ko·ja·zh는 직역 없이 각 언어 개발자의 어휘, docs-sync fresh).

## Acceptance

- AC-1 (REQ-1, REQ-2): 네 언어 페이지가 존재하고 사이드바 첫 자리이며 `npm run build`가 exit 0 · verify: `npm --prefix docs-site run build`
- AC-2 (REQ-3): 페이지의 명령·옵션이 설치본 --help·--dry-run 출력과 일치한다 · verify: 페이지의 각 옵션을 `moai cc --help`·`moai cc --dry-run` 출력과 대조한 기록
- AC-3 (REQ-4): 카드 한 바퀴 명령이 임시 프로젝트에서 실행돼 결과가 노트에 있다 · verify: 카드 노트의 실행 기록
- AC-4 (REQ-5): 차이 표와 짧은 글이 세 워크플로 문서·`moai update --help`와 일치한다 · verify: 표의 각 행을 세 출처와 대조한 기록
- AC-5 (REQ-6): README 네 개에 빠른 시작 절과 사이트 링크가 있다 · verify: `grep -n quickstart README.md README.ko.md README.ja.md README.zh.md`
- AC-6 (REQ-7): `moai docs-sync`가 PASS · verify: `moai docs-sync`

## Scope

- write: `docs-site/src/content/docs/start/quickstart.md`, `docs-site/src/content/docs/ko/start/quickstart.md`, `docs-site/src/content/docs/ja/start/quickstart.md`, `docs-site/src/content/docs/zh/start/quickstart.md`, `docs-site/astro.config.mjs`(사이드바 첫 자리가 필요하면), `README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md`(C-947 랜딩 뒤 마지막)
- read-only: `skills/moai/workflows/project.md`, `skills/moai/workflows/update.md`, `src/main.rs`(런처 옵션), `skills/moai/references/flows/next-flow.md`(카드 한 바퀴)
- forbidden: 테스트 skip과 게이트 완화, 없는 옵션의 문서화

## Plan

1. 사실 수집: 임시 프로젝트에서 카드 한 바퀴(card add → ready → take → check → submit 흐름의 명령)를 실행해 결과를 노트에 기록하고, `skills/moai/workflows/project.md`·`update.md`와 `moai update --help`를 읽어 기준 4의 표를 만든다.
2. 리더가 C-925 랜딩 뒤 올린 설치본의 `--help`·`--dry-run`에서 런처 옵션 사실을 옮긴다(이 전까지 페이지를 쓰지 않는다).
3. 영어 quickstart.md를 쓰고 네 언어로 옮긴다(docs-sync fresh). astro.config.mjs의 사이드바 첫 자리를 확인한다.
4. C-947 랜딩 뒤 README 네 개의 빠른 시작 절을 마지막에 쓴다(겹침은 리더가 랜딩 때 조인).
5. `npm --prefix docs-site run build`와 `moai docs-sync`를 통과시키고, READY 때 `moai check affected --card`를 한 번 돌린다.

## Risks

- 옵션을 설치본 없이 쓰면 없는 옵션을 문서화하는 사고 — plan 2의 시작 조건으로 막는다.
- C-947의 README 재작성과 같은 줄을 고치면 충돌 — README 절을 마지막에 쓰고 랜딩 겹침은 리더가 조인한다.
- docs-sync의 스탬프 결합: 영어를 고치면 세 번역이 stale이 된다 — 번역은 영어 확정 뒤 한 번에 스탬프한다.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 옵션 사실은 C-925 랜딩 뒤 리더가 올린 설치본의 --help·--dry-run에서만 옮긴다 | 기준 3(없는 옵션 금지)과 노트 14209(-n은 C-925 랜딩 뒤 그 빌드의 --help에서) | 현재 설치본 기준으로 쓰되 -n을 빼고 C-867류 후속으로 갱신 |
| D-2 | 사이트 페이지를 README 절보다 먼저 쓴다 | 리더 지시(README는 C-947이 바꾸는 중 — 마지막에 써야 충돌이 적음) | 순서를 바꾸면 충돌 감수 |
| D-3 | 번역은 docs-sync의 source_blob 스탬프 규칙을 따른다 | 기존 번역 결합 규칙(moai docs-stamp/docs-sync) | 수동 스탬프 유지로 되돌림 |
