---
title: 워크트리
description: 워크트리를 만들고, 옮기고, 정리합니다. 변경마다 체크아웃 하나를 공유 기본 체크아웃 옆에 둡니다.
sidebar:
  order: 5
source_blob: "38f4ac61bf7d332f78fc7b0d7345de8e1d1328eb"
---

MoAI의 흐름은 변경마다 전용 **워크트리**(git이 메인 체크아웃 옆에 두는 별도의 체크아웃)를 줍니다. 레인은 자기 카드를 자기 워크트리에서 수행하고, **기본 체크아웃**(여러분이 클론한 폴더로 머신의 모든 세션이 공유합니다)은 작업 세션이 절대 쓰지 않습니다. 새 워크트리는 `<project>/.claude/worktrees/<name>`에 만들어지며 변경마다 폴더 하나입니다.

```mermaid
flowchart TD
    primary["기본 체크아웃<br/>공유됨. 어느 레인도 여기에 쓰지 않음"] --> integ["통합 브랜치<br/>compare-and-swap으로만 움직임"]
    primary --> wt["그 옆의 카드 워크트리<br/>.claude/worktrees/lane-a, lane-b"]
```

## 만들기

`moai worktree-new lane-a --branch spec/my-feature-20261201`은 기본 체크아웃 안에 새 브랜치를 쓰는 폴더를 만듭니다. 브랜치는 통합 브랜치(또는 `--base <commit>`)에서 따고, 만든 뒤 `git worktree list`를 다시 읽어 그 폴더가 그 브랜치의 그 베이스에 있을 때만 절대 경로를 출력합니다. 이름은 평범한 폴더 이름 하나입니다. 소문자, 숫자, `-`만 쓰고 64자 이하이며 경로는 안 됩니다. 이미 있는 폴더나 브랜치, 알 수 없는 베이스, 중간에 낀 링크는 거부되고 아무것도 만들지 않습니다. 이 명령어는 만들고 다시 읽어 확인만 하며, 워크트리를 강제로 만들거나 지우거나 정리(prune)하거나 옮기는 옵션은 없습니다. `--enforce-limits`는 연결된 워크트리 수나 여유 디스크 비율이 슬롯 상한을 넘으면 만들기를 거부하고(아래 고정 슬롯 참고), 이 옵션이 없으면 같은 위반은 경고만 합니다.

## 고정 슬롯

`moai worktree-slot`은 카드별 폴더 대신 고정 슬롯을 관리합니다. `worktree-new`의 카드별 폴더가 흐름이 평소에 쓰는 방법이고, 슬롯은 작업이 시작하기 전에 폴더가 존재하기를 원할 때 씁니다. `worktree-slot plan`은 슬롯(`lane-01`부터 `lane-10`, `audit-1`부터 `audit-3`, 그리고 `seed`)을 상태와 상한과 함께 나열합니다. `worktree-slot ensure`는 빠진 슬롯을 커밋에 detached로 추가하고, 슬롯에 `target/`이 없는데 seed에 있으면 seed의 빌드 출력을 복사합니다(macOS에서는 APFS 클론). 슬롯의 첫 빌드가 워밍업된 상태로 시작합니다. 워크트리 상한(`--max-worktrees`, 기본 25)을 넘거나 여유 디스크 하한(`--min-free-percent`, 기본 10) 아래이면 슬롯은 거부됩니다. 워크트리마다 빌드 폴더 하나(`<worktree>/target/`)이며, 워크트리 둘이 빌드 폴더 하나를 가리키게 하지 마세요.

## 옮기기

`moai worktree-move-plan`은 이 클론의 연결된 워크트리를 루트 폴더로 옮기는 것을 미리 봅니다. `--root`가 없으면 기본 체크아웃의 `.claude/worktrees`입니다. 미리보기는 모든 워크트리를 `move`, `keep`, `blocked` 중 하나로 이유와 함께 나열합니다. 잠김, 커밋하지 않았거나 추적하지 않는 파일, 푸시하지 않은 커밋, 그 브랜치의 stash, 안에서 도는 프로세스, 잡혀 있는 브랜치입니다. `moai worktree-move-apply`는 plan이 나열한 것만 옮깁니다. 프로세스와 열린 파일을 다시 확인하고, `git worktree move`를 실행하며(force는 쓰지 않습니다), 옮긴 워크트리를 다시 읽고, 각각을 되돌리는 명령어를 출력합니다.

## 정리하기

`moai worktree-remove-plan --integration-ref <ref>`는 `.claude/worktrees/` 바로 아래의 워크트리를 대상으로 하는 읽기 전용 제거 미리보기입니다. 통합 ref에 머지되었고 예약, 변경, 잠금, 프로세스, 열린 파일이 하나도 없는 워크트리를 나열합니다. 확인할 수 없는 사실이 하나라도 있으면 그 워크트리는 목록에서 빠집니다. 다시 만들 수 있는 폴더는 더 이상 워크트리를 목록에서 빼지 않습니다. 옆이나 위쪽 폴더에 추적 중이고 바뀌지 않은 lockfile이 있는 `node_modules`(최상단 또는 작업 공간 패키지 안), 그리고 옆에 추적 중인 `package.json`이 있는 `.next`, `.turbo`, `.astro` 폴더이며, 모두 git이 ignore하고 추적 파일이 없어야 합니다. 최상단 `node_modules`는 용량과 함께 `rebuildable_install`로, 나머지는 `workspace_installs`로 나열되고, apply는 `git worktree remove` 직전에 링크를 따라가지 않고 그 폴더들을 지웁니다. `.env`처럼 자격 증명 이름을 가진 ignore 파일은 기본 체크아웃의 같은 경로와 바이트까지 같지 않으면 워크트리를 남깁니다(`secret_name`). `moai worktree-remove-apply`는 목록의 워크트리를 `git worktree remove`로 제거합니다(force는 쓰지 않습니다). 제거 직전에 각 워크트리를 다시 확인한 뒤에 실행합니다. 이어서 제거한 워크트리의 브랜치가 머지되었고, 어디에도 체크아웃되지 않았고, 살아 있는 카드 예약이 이름 부르지 않고, 보존 이름이 아니면 `git branch -d`로 지웁니다. git이 이 삭제를 거절할 수도 있습니다(예: 브랜치가 upstream에, upstream이 없으면 체크아웃된 브랜치에 머지되지 않은 경우). 그러면 브랜치는 남고, 답의 `branch` 항목에 `kept`와 git의 메시지가 나옵니다. plan의 다이제스트와 permission reference가 필요하고, 리더는 사용자가 목록을 확인한 뒤에만 실행합니다. 레인은 워크트리를 직접 제거하지 않습니다. 제거는 이 쌍을 거치거나, 카드의 헤드가 랜딩될 때 이뤄집니다(아래 참고). 미리보기는 나열한 워크트리마다 `--line <path>:<code>`를 하나씩 출력하고, 적용은 정확히 그 줄만 처리합니다. 그 워크트리만 다시 계산하고 제거 직전에 각각 다시 확인하므로 저장소의 다른 곳이 바뀌어도 멈추지 않습니다. 미리보기 이후 바뀌었거나 사라진 줄은 이유와 함께 건너뛰고 나머지는 계속합니다. 줄이 plan의 다이제스트와 맞지 않으면 아무것도 쓰지 않고 거부하며, 줄이 가리키지 않은 워크트리는 절대 제거하지 않습니다.

목록에 오른 워크트리에는 빌드 산출물 말고도 ignore된 파일이 남아 있을 수 있습니다. 미리보기는 워크트리마다 그 파일이 어떻게 되는지 알려 줍니다. `evidence_moves`는 제거 전에 `~/.moai/reports/<project>/worktree-evidence/<워크트리>/`로 옮기는 기록(체크 결과와 그 앞 실행의 복사본, 감사 발견, 레인 노트, `docs/` 아래의 ignore 파일)이고, `disposable_rules`는 워크트리와 함께 지워지는 버려도 되는 파일의 종류입니다. head 이름이 붙은 체크 결과 폴더(`check-affected-<head12>`와 그 앞 실행의 복사본)는 지우지 않습니다. 옮기거나, 옮길 수 없으면 워크트리를 남깁니다. `evidence_reports` 필드는 그 보고서 폴더를 알려 주거나 없는 이유를 말하고, 기록을 옮길 수 없는 워크트리는 남습니다. 적용은 파일을 다시 읽고, 기록이 목록과 다른 워크트리는 거부합니다.

랜딩도 지웁니다. 카드가 닫히면(`moai card land`, `land-batch`, `land-queue`, `card finish`, `card done`) 그 카드의 예약이 이름 부른 워크트리 — `.claude/worktrees/` 바로 아래에 있고, 예약된 브랜치 위에 있으며, 통합 브랜치에 머지된 것 — 를 같은 규칙으로 판단해 확인 절차 없이 같은 명령 안에서 제거합니다. 기록은 같은 보고서 폴더로 옮기고, 머지된 브랜치는 `git branch -d`로 지웁니다. git이 거절하면 브랜치는 남습니다. 하나라도 의심스러우면 워크트리와 브랜치를 남기고, 그 이유가 기록에 남습니다.

`moai worktree-gc-plan --integration-ref <ref>`는 클론 전체를 대상으로 하는 읽기 전용 plan입니다. 연결된 워크트리마다 `remove`, `trim`(cargo 빌드 폴더) 또는 `skip`으로 답합니다. 헤드가 통합 ref에 포함된 워크트리는 머지된 것으로 보고, `.claude/worktrees/` 바로 아래의 워크트리는 trim이나 skip만 하고 제거하지 않습니다. trim은 추적되는 lockfile로 다시 설치할 수 있는 최상단 `node_modules`도 포함하며, 그 옆에 다른 것이 남아 있지 않을 때만 해당합니다. plan이 볼 수 없는 두 가지를 확인하세요. 열린 카드 예약이 그 워크트리를 지목하지 않는지, 그리고 그 안의 어떤 파일도 다른 세션이 열어 두지 않았는지입니다. `moai worktree-gc-apply`가 미리 본 집합을 제거하거나 trim합니다.

`moai branch-gc-plan --integration-ref <ref>`는 머지되었고 쓰이지 않는 로컬 브랜치의 삭제를 미리 봅니다. 통합 ref에 머지되었고, 어느 워크트리도 쓰지 않고, 활성 카드 예약이 지목하지 않고, 보존 ref가 아닌 브랜치입니다. `moai branch-gc-apply`는 미리 본 집합에 `git branch -d`를 실행하고(강제 형태는 쓰지 않습니다) 리모트 브랜치는 건드리지 않습니다. 브랜치 삭제는 사용자의 선택입니다. 확인한 뒤에만 apply를 실행하세요.

공간 사용량은 `moai worktree-report <project>`가 사실만 보고합니다. 빌드 폴더와 임시 `moai-*` 폴더가 대상이고 제거 후보는 내놓지 않습니다([명령어](/ko/reference/commands/) 참고). `moai worktree-install-plan --scope <scope>`는 프로젝트 프로파일의 한 스코프에 대한 설치 명령어를 미리 보여 주며, 명령어는 보여 주기만 하고 실행하지 않습니다.

## 다음으로 갈 곳

[카드](/ko/workflow/cards/)는 예약이 이 워크트리들을 지목하는 장부이고, [리더와 레인 세션](/ko/workflow/team/)은 카드를 이 워크트리들로 옮기는 라운드입니다.
