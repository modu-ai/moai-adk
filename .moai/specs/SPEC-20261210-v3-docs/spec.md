---
id: SPEC-20261210-v3-docs
title: "v3 사용자 안내를 새 설치 → v3 파일 치우기 질문 → moai update 순서로 바로잡아요"
status: draft
revision: 1
created: 2026-12-10
---

# v3 사용자 안내를 새 설치 → v3 파일 치우기 질문 → moai update 순서로 바로잡아요

## Intent

문서가 "v3 안에서 `moai update`를 하면 v4를 가져온다"고 안내하는데 사실이 아니에요. v4 정식 릴리스는 `--latest=false`로 나가서 Go 에디션의 업데이터가 자기 latest를 지켜요. v3 사용자에게 v4 업데이트는 없고 새 설치만 있어요. 문서 사이트와 README의 v3 안내를 그 사실에 맞춰요.

## Docs

v3 사용자가 읽는 안내가 바뀌어요. v3의 `moai update`는 v4를 가져오지 않고, v4는 설치 스크립트로 새로 설치해요. 스크립트가 PATH의 v3 파일을 치울지 물으면 답하고, 그 뒤 프로젝트마다 `moai update`(호스트 세션에서는 `/moai update`)를 실행해요. 예: 설치 스크립트 실행 → v3 파일을 `moai.v3-backup-<UTC>`로 바꿀지 묻는 질문에 yes → 프로젝트 폴더에서 `moai update`. 문서 사이트의 모든 언어판(en·ko·ja·zh)과 README 네 개가 같은 순서를 말해요.

## Requirements

- REQ-1: When a v3 user reads the migration page or a README, the docs shall state that the v3 `moai update` does not fetch v4 and that v4 comes only from a new install. · failure: none — a documentation text has no runtime step that can fail
- REQ-2: When a v3 user follows the docs to move to v4, the docs shall give the order new install, then the installer's question about the v3 file, then `moai update`. · failure: none — a documentation text has no runtime step that can fail

## Acceptance

- AC-1 (REQ-1): no sentence in the docs site (every language) or in the four READMEs says that updating from inside v3 fetches v4 · verify: `rg -n -i "inside v3|fetches v4" docs-site/src/content/docs README.md README.ko.md README.ja.md README.zh.md install/README.md`
- AC-2 (REQ-2): the migration page of each language and each README name the order install, v3-file question, `moai update` · verify: `rg -n "moai.v3-backup" docs-site/src/content/docs README.md README.ko.md README.ja.md README.zh.md`

## Scope

- write: `docs-site/src/content/docs`
- write: `README.md`
- write: `README.ko.md`
- write: `README.ja.md`
- write: `README.zh.md`
- write: `install/README.md`

## Plan

1. In the four `migrate-from-go.md` pages replace the paragraph about updating from inside v3 and its four bullets with the new-install order.
2. In the four READMEs replace the sentence about the other way in through a v3 `moai update`.
3. Read `install/README.md` and change a sentence only if it says a v3 update reaches v4.
