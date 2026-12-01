---
spec: SPEC-20261201-docs-harness-v4
title: "moai-adk v4 문서 하네스: 4개 언어 Starlight 사이트, README 4개, 번역 동기 검사"
created: 2026-12-01
sha256: 6390e4f8c788a86e789296be6aa3ab9cb1d71dca2dc39118e2ef84cf47167e5e
---

문서 사이트는 `docs-site/`에 있고 영어(`/`), 한국어(`/ko/`), 일본어(`/ja/`), 중국어 간체(`/zh/`)를 제공해요. README는 `README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md` 네 개이고 서로 연결돼요.

번역이 빠졌거나 영어 원문이 바뀐 것은 `moai docs-sync`로 확인해요. 문제가 있으면 `FAIL`과 종료 코드 1이에요. 번역을 원문에 맞게 고친 뒤에는 `moai docs-stamp docs-site/src/content/docs/ko/start/install.md`처럼 그 쪽만 "확인함"으로 기록해요. 개념으로는 문서 작업 흐름에 속해요.
