---
spec: SPEC-20261130-bundle-home-check
title: "bundle 두 명령에 HOME 쓰기 확인을 걸고, 그 기록이 Go 표식이 되지 않게 해요"
created: 2026-11-30
sha256: 231f4a92b912304dee4128268a5b71fe413826f0132de50d3d89f2478b907dd4
---

랜딩한 뒤 사용자가 읽는 내용이에요(Interview 의 추천안 기준).

- `moai bundle add`·`moai bundle remove` 는 `go`, `mixed`, `interrupted`, `refuse` 인 HOME 에서 아무것도 쓰지 않고, 거절 이유와 다음 순서를 알려요.
- `~/.moai` 가 없는 HOME 에서 처음 실행하면 이 세대의 표식 `~/.moai/moai.json` 을 먼저 만들어요.
- 선택 기록은 `~/.moai/bundle-assets.json` 이에요. 저널과 잠금도 `bundle-assets` 로 시작해요. Go 도구와 기록·잠금을 함께 쓰지 않아요.
- 앞선 빌드의 `bundle add` 가 만든 `~/.moai/user-assets.json` 은 자동으로 옮기지 않아요. 그 파일 때문에 HOME 이 `mixed`·`go` 로 읽히고, `files` 에 항목이 하나 이상 있고 모든 항목의 `moai_version` 이 이 세대의 버전이며, `bundle-assets.json` 이 아직 없으면 이름을 `bundle-assets.json` 으로 바꿔요. 항목이 없는 기록은 Go 도구의 것인지 구별할 수 없으니 그대로 두고 거절 글이 알려 주는 정리 단계를 따르세요. 그 밖에 확실하지 않을 때도 그대로 두세요.
- 속하는 개념: bundle, HOME 쓰기 확인.
