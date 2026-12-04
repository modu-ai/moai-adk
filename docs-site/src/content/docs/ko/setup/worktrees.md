---
title: 워크트리
description: 워크트리를 만들고 옮기고 치웁니다. 변경마다 체크아웃 하나, 공유 기본 체크아웃 옆에.
sidebar:
  order: 5
source_blob: "8c1fc8f5c7fb53ff6440ee6a012d2d7314705961"
---

MoAI의 흐름은 변경마다 자기 **워크트리**(git이 메인 체크아웃 옆에 함께 두는 별도 체크아웃)를 줍니다. 레인은 자기 카드를 자기 워크트리에서 수행하고, **기본 체크아웃**(여러분이 클론한 폴더로, 머신의 모든 세션이 공유합니다)은 일하는 세션이 절대 쓰지 않습니다. 새 워크트리는 `<project>/.claude/worktrees/<name>`으로 가고, 변경마다 폴더 하나입니다.

```mermaid
flowchart TD
    primary["기본 체크아웃<br/>공유됨. 어느 레인도 여기에 쓰지 않음"] --> integ["통합 브랜치<br/>compare-and-swap으로만 움직임"]
    primary --> wt["옆의 카드 워크트리들<br/>.claude/worktrees/lane-a, lane-b"]
```

## 하나 만들기

```sh
moai worktree-new lane-a --branch spec/my-feature-20261201
```

`moai worktree-new <name> --branch <branch>`는 기본 체크아웃 안에서 새 브랜치 위의 폴더를 만듭니다. 통합 브랜치에서(또는 `--base <commit>`에서) 자르고, `git worktree list`를 다시 읽어, 그 폴더가 그 브랜치 위 그 베이스에 존재할 때만 절대 경로를 출력합니다. 이름은 평범한 폴더 이름 하나입니다. 소문자와 숫자, `-`, 최대 64자, 경로는 안 됩니다. 이미 있는 폴더나 브랜치, 모르는 베이스, 길을 막는 링크는 모두 거부되고 아무것도 만들지 않습니다. 이 명령어는 만들고 되읽기만 합니다. 워크트리를 강제하거나 지우거나 가지치기하거나 옮기는 옵션은 없습니다.

## 클레임 워크트리

`moai worktree-plan`은 **클레임**(세션이 예약한 작업)의 브랜치와 워크트리를 미리 보고, `moai worktree-apply`는 락 걸린 `git worktree add`로 계획된 워크트리를 만듭니다. 브랜치나 경로나 작업이 이미 워크트리를 가지면 `conflict`로 답하고 아무것도 만들지 않습니다. 강제하지 않습니다. 이미 존재하는 워크트리를 받아들이려면 `moai claim-link`가 클레임을 그것에 연결합니다.

## 고정 슬롯

`moai worktree-slot`은 카드별 폴더 대신 고정 슬롯을 관리합니다. `worktree-slot plan`은 슬롯(`lane-01`부터 `lane-10`, `audit-1`부터 `audit-3`, 그리고 `seed`)을 상태와 캡과 함께 나열합니다. `worktree-slot ensure`는 빠진 슬롯을 커밋에서 detached로 더하고, 슬롯에 `target/`이 없는데 seed에 있으면 seed의 빌드 출력을 복사합니다(macOS에서는 APFS 클론). 그래서 슬롯의 첫 빌드가 따뜻하게 시작합니다. 워크트리 캡(`--max-worktrees`, 기본 25)을 넘거나 여유 디스크 바닥(`--min-free-percent`, 기본 15) 아래면 슬롯은 거부됩니다.

## 옮기기

`moai worktree-move-plan`은 이 클론의 링크된 워크트리들을 루트 폴더로 옮기는 것을 미리 봅니다. `--root`가 없으면 기본 체크아웃의 `.claude/worktrees`입니다. 미리보기는 모든 워크트리를 `move`, `keep`, `blocked`로 이유와 함께 나열합니다. 락 걸림, 커밋되지 않았거나 추적되지 않는 파일, 푸시되지 않은 커밋, 자기 브랜치의 스태시, 그 안의 프로세스, 쥐고 있는 브랜치. `moai worktree-move-apply`는 plan이 나열한 것만 옮깁니다. 프로세스와 열린 파일을 다시 검사하고, `git worktree move`를 실행하며(force와 함께는 절대 아닙니다), 옮겨진 워크트리를 다시 읽고, 각각을 되돌리는 명령어를 출력합니다.

## 치우기

`moai worktree-gc-plan --integration-ref <ref>`는 읽기 전용 제거 plan입니다. 링크된 워크트리마다 `remove`, `trim`(cargo 빌드 폴더만) 또는 `skip`으로 이유와 함께 답합니다. 헤드가 통합 레퍼에 담겨 있는 워크트리는 머지된 것으로 칩니다. `.claude/worktrees/` 바로 아래의 워크트리는 trim이나 skip만 되고 절대 remove되지 않습니다. 행동 전에 plan을 읽고, plan이 볼 수 없는 두 가지를 확인하세요. 열린 카드 리스가 그 워크트리를 이름 대지 않는 것, 그리고 그 안의 어떤 파일도 다른 세션이 열어 두지 않은 것. `moai worktree-gc-apply`가 그다음 미리 본 집합을 지우거나 다듬습니다.

`moai worktree-remove-plan`은 지울 수 있는 워크트리를 미리 보고, `moai worktree-remove-apply`는 확인한 뒤에 지웁니다.

`moai branch-gc-plan --integration-ref <ref>`는 머지되고 쓰이지 않는 로컬 브랜치의 삭제를 미리 봅니다. 통합 레퍼로 머지되고, 워크트리가 하나도 그것을 가지지 않고, 활성 카드 예약이 하나도 이름 대지 않고, 보존 레퍼가 아닙니다. `moai branch-gc-apply`는 미리 본 집합에 `git branch -d`를 실행하고(강제 형태는 절대 아닙니다) 리모트 브랜치는 하나도 만지지 않습니다. 브랜치 삭제는 사용자의 선택입니다. 확인을 받은 뒤에만 apply를 돌리세요.

## 공간 보기

`moai worktree-report <project>`는 워크트리들이 쓰는 공간을 보고합니다: 그들의 빌드 폴더와 임시 `moai-*` 폴더. 사실만 있고 제거 후보는 없습니다(명령어 목록의 Diagnose 그룹에 있습니다. [명령어](/ko/reference/commands/) 참고). `moai worktree-install-plan --scope <scope>`는 프로젝트 프로파일의 한 스코프에 대한 설치 명령어를 미리 봅니다. 명령어는 보여질 뿐 실행되지 않습니다.

## 워크트리를 쓸 때 지킬 원칙

- 워크트리마다 빌드 폴더 하나. `<worktree>/target/`. 두 워크트리가 하나의 빌드 폴더를 가리키게 하지 마세요.
- 자기가 만들지 않은 워크트리는 절대 지우지 말고, 손으로 치우지도 마세요. 제거는 plan/apply 쌍을 통해 갑니다. 그 쌍이 한 일을 다시 읽어 봅니다.

## 다음으로 볼 곳

[카드](/ko/workflow/cards/)는 이 워크트리들을 예약이 이름 대는 레저이고, [리더와 레인 세션](/ko/workflow/team/)은 카드를 그 안으로 움직이는 라운드입니다.
