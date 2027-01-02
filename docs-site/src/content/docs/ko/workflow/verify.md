---
title: 검증
description: 전체 스위트가 아니라, 이 변경이 깰 수 있는 검사만 돌리고 체크 결과를 쥡니다.
sidebar:
  order: 5
source_blob: "03a1819d8f539374d9ba312fd90ed83096188204"
---

변경 뒤에 서서 전체 스위트를 도는 것은 느리고, "전부 통과"는 엉뚱한 질문에 답합니다. 질문은 **이 범위가 무엇을 깰 수 있는가**입니다. 한 명령이 딱 그것만 골라 돌립니다:

```sh
moai check affected <base>..<head>
```

## 체크 결과

`moai check affected <base>..<head>`가 그 범위가 깰 수 있는 것(Rust 저장소라면 테스트, 스캔, `cargo fmt`, `git diff --check`, `cargo clippy`)을 고르고 프로젝트가 선언한 검사를 더해, 하나의 heavy slot 안에서 돌립니다. 답은 체크 결과입니다: 모든 단계의 종료 코드를 실은 요약 한 줄, `result=PASS` 또는 `result=FAIL`로 끝나며, 변경과 함께 다닙니다. `--list`는 아무것도 돌리지 않고 선택만 보여 줍니다. 체크아웃은 헤드에 있어야 하고 수정된 트래킹 파일이 없어야 하며, 한 단계가 실패하면 `--keep-going`을 주지 않은 한 뒤 단계는 시작하지 않습니다.

### 어떤 검사가 도는가

저장소 최상위 폴더의 두 가지가 결정합니다. `Cargo.toml`, 그리고 `.moai/project.yaml`의 검사 명령 목록인 `checks`입니다. 프로파일이 없거나 읽을 수 없거나 목록이 비어 있으면 `checks`가 없는 것으로 칩니다.

| 최상위 폴더 | `check affected`가 돌리는 것 |
| --- | --- |
| `Cargo.toml`과 `checks` | cargo 단계를 돌린 뒤 선언한 검사 |
| `Cargo.toml`은 있고 `checks`는 없음 | cargo 단계 |
| `checks`는 있고 `Cargo.toml`은 없음 | 선언한 검사만 돌리고 cargo 단계는 없음(`.rs` 파일이 추적돼 있어도 같음) |
| 둘 다 없고 추적되는 `.rs` 파일이 있음 | cargo 단계 |
| 그 밖 | 코드 검사 없음: `result=not_run`이고 절대 `PASS`가 아니며 종료 코드 1 |

선언한 검사는 하나마다 `check:<id>` 단계가 되어 선언 순서대로 돌고, 범위가 무엇을 바꿨든 항상 돕니다. `git diff --check`와 바뀐 스크립트의 `bash -n`은 어느 경우에나 돕니다. 최상위 `Cargo.toml`을 지우는 범위에서도 cargo 단계는 그대로 돕니다. Rust 코드(`.rs` 파일이나 하위 폴더의 `Cargo.toml`)가 있는데 cargo 없이 선언한 검사만 돌면 요약 줄에 `rust=not_run`이 붙고, 최상위 `Cargo.toml`은 있는데 프로파일을 읽을 수 없으면 `declared=unreadable`이 붙습니다.

## --card 변형

`moai check affected --card <base>..<head>`는 그 범위가 바꾸거나 이름 대는 대상과, 저장소의 스캔 목록이 이 변경에 이어 둔 테스트 — 바뀐 파일이나 추가된 줄에 든 단어에 이어 둔 것(`tools/repo_scans.json`의 `card_links`, 있는 저장소만) — 로 좁힙니다. 요약 줄이 `selection=card`라고 말하고, 제출이 이 실행의 체크 결과를 실어 갑니다. 선언한 검사는 좁히지 않고 모두 돕니다. 맨 명령은 전체 세트를 돌리고, 카드마다가 아니라 랜딩 배치당 한 번입니다. `--lane` 실행은 더 좁은 부분집합이고 READY 노트의 체크 결과가 아닙니다. 요약은 빌드 폴더의 `check-affected-<head12>` 아래 `summary.txt`로 쓰입니다.

선언한 검사가 없는 Rust 저장소에서는 문서만 더 고쳤다면 다시 돌리지 않아도 됩니다. 카드 체크를 이미 통과한 헤드 뒤의 변경이 모두 루트 `README*`이거나 `docs/` 아래 파일이고 그 파일을 읽는 테스트나 스캔이 없으면, `moai check affected --card <통과한 head>..<head>`는 아무 단계도 돌리지 않고 `docs_receipt_of=<통과한 head>`가 붙은 `PASS` 줄을 씁니다. 링크와 보호 경로는 해당하지 않으며, 그 밖에는 평소처럼 검사를 돌립니다.

## heavy slot

무거운 실행은 기계 전체의 슬롯 몇 개 중 하나를 잡아, 병렬 세션이 이 박스를 짓밟지 않게 합니다. 한계는 슬롯 폴더의 `limits.json`에서 옵니다: 기본 슬롯 3개, 최소 여유 디스크 50GB, 시간 제한 3600초 — 시간을 넘긴 실행은 프로세스 그룹째 종료되고 wrapper는 124로 끝납니다. 그 파일에 `"max": "auto"`를 적으면 슬롯 수가 컴퓨터를 따라갑니다(논리 CPU 4개당 하나와 메모리 8 GB당 하나 가운데 작은 값, 1~8). `"max": "auto"`일 때 파일이 `max_load_pct`를 정하지 않았으면 1분 부하가 CPU 수의 150%를 넘는 동안 새 실행을 붙잡아 둡니다. Windows는 슬롯이 하나이고 부하 규칙이 없습니다. 플래그는 한계를 낮출 수만 있고 올릴 수는 없습니다. `moai heavy-slot-acquire --name <lane> -- <명령>`이 슬롯을 기다렸다가 그 안에서 명령을 돌리고, `moai heavy-slot-status`가 지금 잡힌 슬롯과 부하·여유 디스크를 나열합니다. macOS에서는 여유 공간을 두 값으로 보여 줍니다. 당장 빈 곳과, macOS가 비울 수 있는 곳까지 더한 값입니다. 한계 판단에는 앞의 값만 씁니다.

## 프로젝트 선언 검사

`moai project-check`가 프로젝트 프로파일에 저장된 검사 명령을 선언된 순서로 돌립니다. 앞 단계가 실패해도 모든 단계가 돌고, 답은 요약 한 줄, `result=PASS` 또는 `result=FAIL`로 끝납니다. 선언된 검사가 없는 프로젝트는 설명과 함께 거부됩니다. `moai check affected`도 같은 목록을 자기 단계로 돌립니다(위의 "어떤 검사가 도는가" 참고).

## 재검증, 저장소 스캔, flaky

`moai run-verify`는 실행의 고정된 검증 명령을 다시 돌리고 체크 결과를 돌려주며, 이전 기록을 믿지 않습니다. `moai repo-scans --refs <tip> <head>`는 머지가 먼저 돌려야 할 저장소 전체 스캔 테스트를 나열합니다 — 카드 하나의 범위 선택은 절대 잡지 않는, 트리 전체를 읽는 스캔들입니다. `moai flake-classify`가 두 개의 CI 로그에서 flaky 테스트를 분류합니다: 먼저 실패하고 나중에 통과하면 flaky, 둘 다 실패면 여전히 실패, 나중 로그에 없으면 그것도 나열합니다. 초록으로 돌아온 재실행은 수정이 아닙니다. `moai flake-record`가 각 flaky 테스트를 추적하는 이슈에 코멘트하거나 열린 이슈가 없으면 `[flake] <테스트>`를 만들고, 이 쓰기에는 운영자의 permission reference를 받습니다.

## 템플릿과 비용

`moai parity-check`는 템플릿과 생성 파일 사이의 어긋남을 이름으로 밝힙니다. `moai cost-report`는 실행 체크 결과의 비용 항목을 합산합니다.

## 다음은

[Cards](/ko/workflow/cards/)는 체크 결과가 인용되는 곳이고, [Review and merge](/ko/workflow/review-and-merge/)는 그것을 읽는 리뷰입니다.
