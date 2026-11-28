---
spec: SPEC-20261128-docs-capture
title: "Docs captured while developing: a user-facing Docs section in new SPECs, copied to docs/guide/_inbox, listed by docs-status and collected by docs-collect"
created: 2026-11-28
sha256: 466ef3f473a0261faaa8bd5a3d739acf6857f608637353410e08df5357ee3a42
---

랜딩한 뒤 사용자가 읽는 내용이에요.

- 새 SPEC 에는 `## Docs` 절이 있어요. 사용자 눈으로 쓴 짧은 글이에요: 무엇이 바뀌었는지, 어떻게 쓰는지, 예 하나, 어느 개념에 속하는지. 사용자에게 보이는 변화가 없으면 한 줄 `none: <이유>` 로 적어요(이유는 20자 이상).
- `moai docs-inbox <SPEC id>` 는 그 절을 `docs/guide/_inbox/<SPEC id>.md` 에 써요. 랜딩 검사는 그 파일이 SPEC 의 절과 같은지 봐요.
- 랜딩 검사는 기본(`observe`, 키가 없을 때도)으로는 랜딩하고 답의 `docs_would_refuse` 로 알려 줘요. 프로젝트 프로필에서 `work_flow.docs_gate: enforce` 를 고르면 랜딩을 거절하고 돌릴 명령을 알려 줘요. 2026-11-29 전에 만든 SPEC 과 `.moai/specs/` 안만 바꾸는 랜딩은 검사하지 않아요.
- `moai docs-status` 는 안내서에 아직 합치지 않은 항목(받은편지함에 있는 것, 어디에도 없는 것)을 보여 줘요. 합친 항목은 안내서 쪽 문서의 `sources:` 머리말에 SPEC id 가 적혀 있어요.
- `moai docs-collect` 는 SPEC 마다 사용자용 글 한 덩어리와 출처 SPEC id 를 JSON 으로 내놓아요. 예: `moai docs-collect --spec SPEC-20261122-nonstop-lane`.
