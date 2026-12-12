---
title: 문서
description: 사용자 문서를 SPEC의 Docs 섹션에서 시작해 가이드로 접고, 번역이 영어 원문과 다르지 않게 지킵니다.
sidebar:
  order: 7
source_blob: "c4933c4c92d69b4331d0c4df87d7cf0c2b9ac937"
---

문서 부채는 변경에 대한 문장이 커밋 메시지 밖에 살 곳이 없을 때 시작됩니다. MoAI는 사용자 문서를 SPEC 안에서 시작해 한 걸음씩 독자에게 옮겨 갑니다. 이 페이지는 그 루프를 한 바퀴 돕니다.

## 문서는 SPEC에서 시작

SPEC은 사용자를 향한 `## Docs` 섹션을 실을 수 있습니다: 프로젝트 독자를 위해 쓴, 이 변경이 독자에게 무엇을 바꾸는지 말하는 문장입니다. 워크플로우의 sync 단계에서 하나의 `moai-docs` 에이전트가 문서 수정과 SPEC의 `## Result`를 씁니다 — 사용자 문장과 정직한 결과가 같은 브랜치로 다닙니다.

## SPEC에서 가이드로

- `moai docs-inbox <SPEC id>`는 SPEC의 Docs 섹션을 `docs/guide/_inbox/<SPEC id>.md`로 씁니다: 헤더(SPEC id, 제목, 만든 날, 문장의 digest)와 템플릿 안내를 덜어낸 본문. 아직 어느 가이드 페이지도 접어 넣지 않은 사용자 문장의 임시 보관소입니다. 파일은 그 문장이 묘사하는 변경과 함께 커밋합니다. 그 문장이 없는 SPEC은 거부하고 아무것도 쓰지 않으며, 다시 돌리면 같은 바이트를 씁니다.
- `moai docs-status`는 어느 가이드 페이지도 이름 대지 않는 인박스 항목(`unfolded`)과, 인박스에도 없고 페이지도 이름 대지 않는 사용자 문장을 가진 SPEC(`missing`)을 나열합니다. 아무것도 쓰지 않습니다.
- `moai docs-collect`는 가이드를 쓰는 사람을 위해 각 SPEC의 사용자 문서를 출력합니다: SPEC id, 제목, 상태(`folded`, `inbox`, 아직 `spec`만), 만든 날, 어디에 섰는지가 블록마다 붙고, `--spec <id>`가 하나로 좁힙니다. 머지된 페이지는 접어 넣은 SPEC id를 프론트 matter의 `sources:` 목록에 이름 대므로, "머지됐다"는 기억이 아니라 페이지가 진술하는 사실입니다.

## 번역 동기화

`moai docs-sync`는 읽기 전용입니다. 각 페이지를 영어 원문과 견주어 fresh, stale, missing, unstamped, orphaned로 보고하거나 이유와 함께 skipped로 넘기고, README 넷(`README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md`)이 `README.md`의 헤딩 단계를 공유하고 서로를 링크하는지도 검사합니다. 문제 하나가 보고를 exit 1로 끝냅니다.

신선도 규칙은 시간이 아니라 내용 기반입니다: 번역은 영어 페이지의 현재 git blob id(개행을 LF로 읽은 뒤 비교)에서 만들어졌을 때 현재로 셉니다. 내용이 안 바뀐 touch는 아무것도 오래 시키지 않고, 내용이 바뀌면 모든 번역이 한꺼번에 오래됩니다. `moai docs-stamp <page>`가 그 id를 기록합니다 — 번역의 프론트 matter에 `source_blob`을 쓰고 다른 바이트는 하나도 바꾸지 않으며, 한 호출에 한 페이지, 쌍에서 유일하게 쓰는 명령입니다: `docs-sync`가 보고하고, `docs-stamp`가 기록을 고칩니다. 번역이 원문과 맞은 뒤에 돌립니다.

## 사이트

문서 사이트는 `docs-site/`에 살고, Starlight 사이트(문서 사이트 프레임워크)입니다: 영어 페이지가 루트에, `ko`·`ja`·`zh`는 각 언어 경로 아래에 있습니다. 지금 읽는 이 페이지가 그 영어 원문 페이지 중 하나이고, 번역은 위의 루프로 동기화됩니다.

## 다음은

[Spec and TDD](/ko/workflow/spec-and-tdd/)는 SPEC을 쓰는 방법이고, [Project setup](/ko/workflow/project-setup/)은 이 작업 주위의 카드와 노트가 쓰는 언어를 기록합니다.
