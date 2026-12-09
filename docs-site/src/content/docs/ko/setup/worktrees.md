---
title: 워크트리
description: 워크트리를 만들고, 옮기고, 정리합니다. 변경마다 체크아웃 하나를 공유 기본 체크아웃 옆에 둡니다.
sidebar:
  order: 5
source_blob: "41f54985f1588032489a3e97f8b0bae06b972b6a"
---

MoAI의 흐름에서는 변경마다 전용 **워크트리**(git이 메인 체크아웃 옆에 두는 별도의 체크아웃)가 하나씩 생깁니다. 레인은 자기 카드를 자기 워크트리에서 작업하고, **기본 체크아웃**(여러분이 클론한 폴더로, 머신의 모든 세션이 공유합니다)에는 작업 중인 세션이 파일을 쓰지 않습니다. 새 워크트리는 `<project>/.claude/worktrees/<name>`에 만들어지며, 변경마다 폴더 하나입니다.

```mermaid
flowchart TD
    primary["기본 체크아웃<br/>공유됨. 어느 레인도 여기에 쓰지 않음"] --> integ["통합 브랜치<br/>compare-and-swap으로만 움직임"]
    primary --> wt["그 옆의 카드 워크트리<br/>.claude/worktrees/lane-a, lane-b"]
```

## 하나 만들기

```sh
moai worktree-new lane-a --branch spec/my-feature-20261201
```

`moai worktree-new <name> --branch <branch>`는 새 브랜치를 쓰는 폴더를 기본 체크아웃 안에 만듭니다. 브랜치는 통합 브랜치(또는 `--base <commit>`)에서 따고, 만든 뒤 `git worktree list`를 다시 읽어서 그 폴더가 그 브랜치의 그 베이스에 있을 때만 절대 경로를 출력합니다. 이름은 평범한 폴더 이름 하나입니다. 소문자, 숫자, `-`만 쓰고 64자 이하이며 경로는 안 됩니다. 이미 있는 폴더나 브랜치, 알 수 없는 베이스, 중간에 낀 링크는 모두 거부되고 아무것도 만들지 않습니다. 이 명령어는 만들고 다시 읽어 확인만 합니다. 워크트리를 강제로 만들거나 지우거나 정리하거나 옮기는 옵션은 없습니다.

## 고정 슬롯

`moai worktree-slot`은 카드별 폴더 대신 고정 슬롯을 관리합니다. `worktree-slot plan`은 슬롯(`lane-01`부터 `lane-10`, `audit-1`부터 `audit-3`, 그리고 `seed`)을 상태와 상한과 함께 나열합니다. `worktree-slot ensure`는 빠진 슬롯을 커밋에 detached로 추가하고, 슬롯에 `target/`이 없는데 seed에 있으면 seed의 빌드 출력을 복사해(macOS에서는 APFS 클론) 슬롯의 첫 빌드를 워밍업된 상태로 시작하게 합니다. 워크트리 상한(`--max-worktrees`, 기본 25)을 넘거나 여유 디스크 하한(`--min-free-percent`, 기본 10) 아래이면 슬롯은 거부됩니다.

## 옮기기

`moai worktree-move-plan`은 이 클론의 연결된 워크트리를 루트 폴더로 옮기는 것을 미리 봅니다. `--root`가 없으면 기본 체크아웃의 `.claude/worktrees`입니다. 미리보기는 모든 워크트리를 `move`, `keep`, `blocked` 중 하나로 이유와 함께 나열합니다. 이유로는 잠김, 커밋하지 않았거나 추적하지 않는 파일, 푸시하지 않은 커밋, 그 브랜치의 stash, 안에서 도는 프로세스, 잡혀 있는 브랜치가 있습니다. `moai worktree-move-apply`는 plan이 나열한 것만 옮깁니다. 프로세스와 열린 파일을 다시 확인하고, `git worktree move`를 실행하며(force는 쓰지 않습니다), 옮긴 워크트리를 다시 읽고, 각각을 되돌리는 명령어를 출력합니다.

## 정리하기

`moai worktree-remove-plan --integration-ref <ref>`는 `.claude/worktrees/` 바로 아래에 있는 워크트리를 대상으로 하는 읽기 전용 제거 미리보기입니다. 통합 ref에 머지되었고 예약, 변경, 잠금, 프로세스, 열린 파일이 하나도 없는 워크트리를 이유와 함께 나열합니다. 확인할 수 없는 사실이 있으면 그 워크트리는 목록에서 빠집니다. `moai worktree-remove-apply`는 목록의 워크트리를 `git worktree remove`로 제거합니다(force는 쓰지 않으며 브랜치는 남습니다). 제거 직전에 각 워크트리를 다시 확인합니다. plan의 다이제스트와 permission reference가 필요하고, 리더는 사용자가 목록을 확인한 뒤에만 이 명령어를 실행합니다.

`moai worktree-gc-plan --integration-ref <ref>`는 클론 전체를 대상으로 하는 읽기 전용 plan입니다. 연결된 워크트리마다 `remove`, `trim`(cargo 빌드 폴더만) 또는 `skip`으로 이유와 함께 답하며, 헤드가 통합 ref에 포함된 워크트리는 머지된 것으로 봅니다. `.claude/worktrees/` 바로 아래의 워크트리는 trim이나 skip만 하고 remove하지 않습니다. plan이 볼 수 없는 두 가지를 확인하세요. 열린 카드 예약이 그 워크트리를 지목하지 않는지, 그리고 그 안의 어떤 파일도 다른 세션이 열어 두지 않았는지입니다. 그다음 `moai worktree-gc-apply`가 미리 본 집합을 제거하거나 trim합니다.

`moai branch-gc-plan --integration-ref <ref>`는 머지되었고 쓰이지 않는 로컬 브랜치의 삭제를 미리 봅니다. 통합 ref에 머지되었고, 어느 워크트리도 그 브랜치를 쓰지 않고, 활성 카드 예약이 그 이름을 지목하지 않고, 보존 ref가 아니어야 합니다. `moai branch-gc-apply`는 미리 본 집합에 `git branch -d`를 실행하고(강제 형태는 쓰지 않습니다) 리모트 브랜치는 건드리지 않습니다. 브랜치 삭제는 사용자가 고르는 일입니다. 사용자가 확인한 뒤에만 apply를 실행하세요.

## 공간 보기

`moai worktree-report <project>`는 워크트리가 쓰는 공간을 보고합니다. 빌드 폴더와 임시 `moai-*` 폴더가 대상이며, 사실만 보여 주고 제거 후보는 내놓지 않습니다(명령어 목록의 Diagnose 아래에 있습니다. [명령어](/ko/reference/commands/) 참고). `moai worktree-install-plan --scope <scope>`는 프로젝트 프로파일의 한 스코프에 대한 설치 명령어를 미리 보여 줍니다. 명령어는 보여 주기만 하고 실행하지 않습니다.

## 지킬 원칙

- 워크트리마다 빌드 폴더 하나: `<worktree>/target/`. 워크트리 둘이 빌드 폴더 하나를 가리키게 하지 마세요.
- 레인은 워크트리를 어떤 방법으로도 직접 제거하지 않습니다. 제거는 plan과 apply 쌍을 거치고, 이 쌍은 plan을 다시 계산해서 다이제스트가 미리보기와 다르면 실행을 거부합니다.

## 다음으로 볼 곳

[카드](/ko/workflow/cards/)는 예약이 이 워크트리를 지목하는 장부를, [리더와 레인 세션](/ko/workflow/team/)은 카드를 이 워크트리들로 옮기는 라운드를 설명합니다.
