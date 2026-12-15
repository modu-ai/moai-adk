---
id: SPEC-20261215-core-rules-karpathy-gaps
title: "핵심 규칙 보강: 한 번 쓰는 추상화 금지, 내가 만든 고아만 정리, 버그는 재현 테스트부터"
status: draft
revision: 1
created: 2026-12-15
---

# 핵심 규칙 보강: 한 번 쓰는 추상화 금지, 내가 만든 고아만 정리, 버그는 재현 테스트부터

## Intent

사용자 선택(2026-12-15, 결정 로그 360)으로 Karpathy식 CLAUDE.md와 moai의 핵심 규칙(`skills/moai/references/internal/core-rules.md`)을 견주어 빠진 3가지를 더해요 (C-1110). 원본의 문장은 옮기지 않고 moai의 말로 새로 써요.

## Docs

`core-rules.md`의 Working 절 규칙 3·4·5에 문장을 하나씩 보태요. 규칙 번호와 기존 문장은 그대로예요.

## Non-goals

- "불확실하면 묻기", "확인될 때까지 반복", "일어날 수 없는 경우의 오류 처리 금지"는 moai의 규칙과 어긋나서 넣지 않아요.
- 홈 파일(`skills/moai/references/home/*.md`)은 모든 세션이 읽으니 건드리지 않아요.
- 규칙을 새로 추가하거나 번호를 옮기지 않아요.

## Requirements

- REQ-1: The core-rules file shall 규칙 3에, 한 번만 쓰는 추상화나 요청받지 않은 설정·옵션을 만들지 않는다는 문장을 더한다.
- REQ-2: The core-rules file shall 규칙 4에, 내 변경 때문에 안 쓰이게 된 import·변수·함수는 내가 지우고 전부터 있던 죽은 코드는 지우지 않고 알린다는 문장을 더한다.
- REQ-3: The core-rules file shall 규칙 5에, 버그 수정은 그 버그를 재현하는 실패 테스트부터 쓴다는 문장을 더한다.
- REQ-4 (REQ-1, REQ-2, REQ-3): The core-rules file shall 규칙 번호와 기존 문장을 그대로 두고 크기 상한 안에 머문다.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): 규칙 3·4·5가 각각 새 문장을 담아요 · verify: `git diff 6f2e465418 -- skills/moai/references/internal/core-rules.md`
- AC-2 (REQ-4): 번호 1~26과 기존 문장이 그대로이고 소스 매니페스트와 스킬 텍스트 테스트가 카드 검사에서 통과해요 · verify: `moai check affected --card 6f2e465418..HEAD`

## Scope

- write: `skills/moai/references/internal/core-rules.md`
- write: `skills/moai/source-manifest.json`
- write: `.moai/specs/SPEC-20261215-core-rules-karpathy-gaps`

## Plan

세 규칙 끝에 한 문장씩 보태고 소스 매니페스트의 해시를 갱신한 뒤 카드 검사를 돌려요.

## Risks

`source-manifest.json`이 공유 파일이라 line-lease 없이 쓰면 다른 카드와 겹쳐요. 규칙 3의 새 문장이 "한 번만 쓰는 추상화 금지"라서 규칙 3의 신뢰 경계 예외 문장과 어긋나지 않게 그 문장 뒤에 둬요.

## Interview

없어요.

## Decisions

원본 문장은 옮기지 않고 moai의 말로 써요(카드 본문).

## Result

(구현 뒤에 채워요.)
