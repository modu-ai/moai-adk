---
spec: SPEC-20261130-forbidden-path-gaps
title: "금지 경로 훅을 enforce 로 바꾸기 전에 남은 틈 다섯 가지를 닫거나 적어요"
created: 2026-11-30
sha256: cb48fdf448aa27b49d8676ba46630392b6828d5469fff88066e0f8c0f1216e0f
---

랜딩한 뒤 사용자가 읽는 내용이에요(Interview 의 추천안 기준).

- `cd sub && cat link` 처럼 글자로 쓴 `cd` 뒤에서 부른 심볼릭 링크도 대상 경로를 맞춰 봐요.
- `Glob`·`Grep` 에서 폴더와 파일 패턴을 나눠 적어도(`path: target`, `pattern: migration-reports/*`) `target/migration-reports` 패턴에 걸려요. 패턴의 `**` 구간은 폴더 0개로도 읽어요.
- `moai update` 요약의 "N moai-cli hook entries become moai" 와 미리보기의 `migration` 수는 `moai-cli` 를 부르는 항목만 세요. 앞선 MoAI 항목을 새로 쓰는 것은 다른 문장과 다른 필드로 알려요.
- `observe` 로 쌓인 `would_block` 줄을 셀 때는 두 곳을 읽어요: HOME 의 프로젝트 receipts 폴더, 그리고 HOME 쓰기 확인이 거절하는 머신이면 각 작업 폴더의 `<상태 폴더>/receipts/`.
- `mode` 의 기본값은 그대로 `observe` 예요.
- 속하는 개념: 호스트 훅.
