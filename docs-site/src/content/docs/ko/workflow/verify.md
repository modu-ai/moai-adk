---
title: 검사
description: 변경이 깨뜨릴 수 있는 검사를 골라 실행하고, 무엇이 통과했는지 기록합니다.
sidebar:
  order: 5
source_blob: "1cc6dd22ecf4fc4d07cf729367449d2f9519b26b"
---

변경이 끝났을 때 질문은 “전체 스위트가 통과했는가”가 아니라 “이 범위가 무엇을 깨뜨릴 수 있는가”입니다. `moai check affected <base>..<head>`가 그것에 답합니다. 그 범위가 깨뜨릴 수 있는 테스트와 스캔, `cargo fmt`, `git diff --check`, `cargo clippy`를 골라 하나의 헤비 슬롯 아래에서 실행합니다. 결과는 리시트 — 명령어마다 종료 코드를 붙인 목록 — 이고 변경과 함께 갑니다.

## check affected

```mermaid
flowchart LR
    range["변경 범위<br/>base..head"] --> pick["check affected가 고름<br/>테스트, 스캔, fmt, diff check, clippy"]
    pick --> slot["머신 전체의<br/>하나의 슬롯 아래에서 실행"]
    slot --> receipt["리시트<br/>모든 명령어와 종료 코드"]
```

`moai check affected --list <range>`는 아무것도 실행하지 않고 선택만 보여 줍니다. `--card` 변형, `moai check affected --card <base>..<head>`, 가 제출이 실는 것입니다. 그 리시트가 카드의 READY note에 인용되는 체크 리시트이고, 명령어마다 종료 코드가 붙습니다. 테스트를 하나도 선택하지 않은 실행은 pass가 아니라 `not_run`입니다 — `0 passed`는 아무것도 실행되지 않았다는 증명일 뿐입니다.

## 헤비 슬롯

무거운 명령어는 **머신 전체 슬롯**(머신의 모든 세션을 통틀어 무거운 작업을 하나만 돌게 하는 락) 안에서 실행합니다. 그래서 병렬 세션들이 박스를 짓밟지 않습니다. `moai heavy-slot-acquire --name <lane> --max <n> -- <command>`가 슬롯을 잡고 그 안에서 명령어를 실행하고, `moai heavy-slot-status`가 지금 쥐고 있는 슬롯을 나열합니다.

## 프로젝트가 선언한 검사

`moai project-check`는 프로젝트가 선언한 명령어를 실행합니다. 프로젝트 자신의 프로파일이 가진 검사 목록이지, 프로젝트에 대한 추측이 아닙니다. 검사는 프로젝트 자신의 선언(CI 스텝, 매니페스트 스크립트, Makefile 타깃, `CLAUDE.md`)에서 먼저 오고, 머신에 설치되지 않은 설정된 도구는 조용히 건너뛰는 게 아니라 `blocked`로 보고됩니다.

## 실행 재검사와 저장소 전체 스캔

`moai run-verify`는 한 실행이 고정해 둔 검증을 다시 검사합니다. 그 실행이 기록한 정확한 검사를 다시 돌리는 것이지, 이전 기록을 믿는 것이 아닙니다. `moai repo-scans --refs <tip> HEAD`는 머지가 실행해야 하는 저장소 전체 스캔 테스트를 나열합니다 — 트리 전체를 읽는 스캔이라 카드 하나의 범위 선택이 잡아 주지 않으므로, 랜딩 쪽이 이름을 대서 요구합니다.

## 불안정한 테스트

`moai flake-classify`는 CI 로그 두 개 — 같은 헤드의 두 실행 — 에서 불안정한 테스트를 분류합니다. 다시 돌려서 통과된 것이 수정은 아닙니다. 분류의 증거일 뿐입니다. `moai flake-record`는 분류된 불안정 테스트를 그 이슈에 기록해 플레이키가 테스트가 사는 곳에서 추적되게 합니다.

## 템플릿과 비용

`moai parity-check`는 템플릿과 그 생성 파일을 비교합니다. 생성기의 출력이 템플릿에서 흘러나왔을 때 이것이 그 간격을 지목하지, 숨게 두지 않습니다. `moai cost-report`는 실행 리시트의 비용 항목을 더합니다. 배치의 검증 비용이 느낌이 아니라 리시트에서 읽은 숫자가 됩니다.

## 다음으로 볼 곳

이 페이지가 만드는 리시트가 제출이 실는 것입니다. [카드](/ko/workflow/cards/)가 어디에 인용되는지 보여 주고, [리뷰와 머지](/ko/workflow/review-and-merge/)가 그것을 읽는 감사입니다.
