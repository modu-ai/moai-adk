---
title: 명령어
description: 도움말 목록에서 옮겨 적은, 도움말 그룹별 전체 moai 명령어와 어느 페이지가 무엇을 설명하는지의 색인.
sidebar:
  order: 2
source_blob: "214585b9c55d1106abe75a337cae46332af051fb"
---

이 페이지는 전체 명령어 목록입니다. `moai help --all`이 출력하는 것과 정확히 같은 그룹으로 묶여 있습니다. 도움말 출력은 테스트가 `tests/fixtures/help/all.txt`와 대조해 고정하고, 이 페이지는 그 목록을 옮겨 적은 것입니다. 명령어의 옵션과 예제는 `moai <command> --help`에서 볼 수 있습니다. `moai cc`와 `moai glm`은 세션을 시작합니다. 실행 옵션은 [세션](/ko/setup/sessions/)과 `moai --help`에 있습니다.

프로젝트, 레인과 리더, 내부 그룹의 일부 명령어는 GitHub를 읽거나 씁니다(`claim-*`, `queue-*`, `gate-*`, `pr-*`, `audit-gate`, `forge-*`, `labels-*`, `card-import-*`, `card-summary-*`). GitHub는 카드 장부가 아닙니다. 카드 장부는 로컬(`moai card`)에 있고, GitHub는 릴리스와 CI, 릴리스 게이트를 맡습니다. 이 명령어들이 다루는 풀 리퀘스트는 릴리스 풀 리퀘스트입니다. 자세한 내용은 [GitHub](/ko/reference/github/)을 참고하세요.

## 시작

| 명령어 | 한 줄 도움말 |
| --- | --- |
| `cc` | Claude Code 세션을 시작합니다 |
| `glm` | z.ai GLM 위에서 Claude Code 세션을 시작합니다 |

## 프로젝트

| 명령어 | 한 줄 도움말 |
| --- | --- |
| `project-detect` | 프로젝트의 사실을 감지합니다 |
| `project-plan` | 프로젝트 프로파일을 미리 봅니다 |
| `project-apply` | 미리 본 프로젝트 프로파일을 씁니다 |
| `project-update-plan` | 프로젝트 갱신 전체를 하나의 보기로 미리 봅니다 |
| `project-update-decline` | 갱신의 선택 단계를 거절하거나 다시 묻습니다 |
| `project-update-keep` | 보류된 단계의 프로젝트 파일을 그대로 두고 표시를 지웁니다 |
| `project-update-leftovers-apply` | 이전 세대의 잔여물을 백업으로 보관합니다 |
| `project-update-leftovers-revert` | 보관한 잔여물을 원래대로 돌려 놓습니다 |
| `work-flow-plan` | 읽기 전용입니다. 통합 브랜치 질문의 증거를 출력합니다 |
| `language-setup` | 쓰는 언어를 항목별로 고릅니다 |
| `language-set` | 대화 언어를 HOME에 기록합니다 |
| `index-build` | 코드 맵 인덱스를 만듭니다 |
| `check-tree` | 추적되는 MoAI 폴더에 든 것을 경고합니다 |
| `check` | 변경이 깰 수 있는 검사를 골라 돌립니다 |
| `ledger-status` | 프로젝트 카드 장부의 상태를 보여 줍니다 |
| `card` | 프로젝트의 로컬 카드를 다룹니다 |
| `spec` | 프로젝트 SPEC을 쓰고, 검사하고, 나열하고, 보여 주고, 가져가고, 닫습니다 |
| `docs-inbox` | SPEC의 Docs 절을 가이드 수신함에 씁니다 |
| `docs-status` | 가이드에 아직 없는 수신함 항목과 SPEC 문서를 나열합니다 |
| `docs-collect` | 가이드 작성자를 위해 각 SPEC의 사용자 문서를 출력합니다 |
| `docs-sync` | 빠졌거나 낡은 번역을 보고합니다 |
| `docs-stamp` | 번역이 만들어진 영어 원본을 기록합니다 |
| `tdd` | GREEN 동안 RED 검사를 잠그는 TDD 사이클을 기록합니다 |
| `ledger-export` | 카드 장부 이벤트를 저장소의 카드 장부 ref로 커밋합니다 |
| `ledger-register-plan` | 프로젝트 카드 장부의 등록을 미리 봅니다 |
| `ledger-register-apply` | 미리 본 프로젝트 카드 장부를 만듭니다 |
| `card-import-plan` | 호스트의 열린 이슈를 카드로 임포트하는 것을 미리 봅니다 |
| `card-import-apply` | 호스트의 열린 이슈를 카드로 임포트합니다. 미리 본 집합만 |
| `card-summary-plan` | 카드가 자기 이슈에 올릴 요약을 미리 봅니다 |
| `card-summary-apply` | 카드의 요약을 자기 이슈에 한 번 올립니다 |
| `ledger-recover-plan` | 손상된 프로젝트 카드 장부의 복구를 미리 봅니다 |
| `ledger-recover-apply` | 미리 본 프로젝트 카드 장부를 복구합니다 |
| `agents-plan` | CLAUDE.md 관리 절을 미리 봅니다 |
| `agents-apply` | 미리 본 CLAUDE.md 관리 절을 씁니다 |
| `generation-plan` | 프로젝트의 생성 에이전트와 스킬 파일을 미리 봅니다 |
| `generation-apply` | 미리 본 생성 에이전트와 스킬 파일을 씁니다 |
| `github-plan` | 프로젝트의 GitHub 템플릿을 미리 봅니다 |
| `github-apply` | 미리 본 GitHub 템플릿을 씁니다 |
| `project-ci-plan` | 프로젝트의 CI 워크플로 파일을 미리 봅니다 |
| `project-ci-apply` | 미리 본 CI 워크플로 파일을 씁니다 |
| `project-check` | 프로젝트가 선언한 명령어를 돌립니다 |
| `labels-plan` | 프로젝트의 GitHub 라벨 동기화를 미리 봅니다 |
| `labels-apply` | 미리 본 GitHub 라벨 동기화를 적용합니다 |
| `claude-settings-plan` | 관리되는 Claude Code 설정 키를 미리 봅니다 |
| `claude-settings-apply` | 미리 본 Claude Code 설정 키를 씁니다 |
| `secret-deny-plan` | 프로젝트 키 파일의 Read deny 규칙을 미리 봅니다 |
| `secret-deny-apply` | 고른 Read deny 규칙을 프로젝트 설정에 더합니다 |
| `hooks-plan` | 한 호스트의 MoAI 훅 집합을 미리 봅니다 |
| `hooks-apply` | 미리 본 훅 집합을 씁니다 |
| `hooks-revert` | 갱신이 적용한 훅 집합을 되돌립니다 |
| `git-hooks-plan` | git 훅 은퇴와 설치를 미리 봅니다 |
| `git-hooks-apply` | 미리 본 git 훅 변경을 적용합니다 |
| `git-hooks-revert` | git 훅 apply 하나를 되돌립니다 |
| `go-hooks-plan` | Go 세대 프로젝트 훅의 교체를 미리 봅니다 |
| `go-hooks-apply` | Go 세대 프로젝트 훅을 교체합니다 |
| `go-hooks-revert` | Go 세대 훅 교체를 되돌립니다 |
| `go-settings-plan` | Go 세대 설정 키 정리를 미리 봅니다 |
| `go-settings-apply` | Go 세대 설정 키를 정리합니다 |
| `go-settings-revert` | Go 세대 설정 정리를 되돌립니다 |
| `go-mcp-plan` | v3의 moai mcp-server 항목 정리를 미리 봅니다 |
| `go-mcp-apply` | v3의 moai mcp-server 항목을 정리합니다 |
| `go-mcp-revert` | v3 MCP 항목 정리를 되돌립니다 |
| `agents-merge-plan` | AGENTS.local.md를 CLAUDE.local.md로 합치는 것을 미리 봅니다 |
| `agents-merge-apply` | AGENTS.local.md를 CLAUDE.local.md로 합칩니다 |
| `agents-merge-revert` | AGENTS.local.md 합치기를 되돌립니다 |
| `claude-md-plan` | 옛 지침 파일들과 그 안의 프로젝트 줄들을 미리 봅니다 |
| `claude-md-apply` | 옛 지침 파일들을 새 파일로 바꿉니다 |
| `claude-md-revert` | 지침 파일 교체를 되돌립니다 |

`card` 아래의 `moai card pr`는 Azure DevOps를 비롯해 어느 호스트든 머지된 pull request를 기록하고(`--merged-url`과 `--merge-commit`, 호스트 호출 없음), 이어서 `moai card done`이 카드를 닫습니다([카드](/ko/workflow/cards/)).

## 업데이트와 이동

| 명령어 | 한 줄 도움말 |
| --- | --- |
| `update` | MoAI 스킬과 에이전트를 설치하거나 업데이트합니다 |
| `config` | 런처 설정을 보거나 바꿉니다 |
| `go-state-plan` | Go 세대 .moai 폴더의 이동을 미리 봅니다 |
| `go-state-apply` | 미리 본 Go 세대 .moai 폴더를 옮깁니다 |
| `go-state-revert-plan` | Go 세대 폴더 이동의 되돌리기를 미리 봅니다 |
| `go-state-revert` | Go 세대 폴더 이동을 되돌립니다 |
| `go-residue-apply` | 고른 Go 세대 잔여물을 백업으로 옮깁니다 |
| `go-residue-revert` | go-residue 이동을 되돌려 놓습니다 |
| `home-state-plan` | Go 세대 ~/.moai 폴더의 이동을 미리 봅니다 |
| `home-state-apply` | 미리 본 Go 세대 ~/.moai 폴더를 옮깁니다 |
| `home-state-revert` | ~/.moai 폴더 이동을 되돌립니다 |
| `home-retire-plan` | ~/.moai의 Go 항목 은퇴를 미리 봅니다 |
| `home-retire-apply` | ~/.moai의 Go 항목을 은퇴시킵니다 |
| `home-retire-revert` | Go 항목 은퇴 하나를 되돌립니다 |
| `home-archive-plan` | 이전 HOME 상태 폴더의 보관을 미리 봅니다 |
| `home-archive-apply` | 이전 HOME 상태 폴더를 ~/.moai/archive 아래로 보관합니다 |
| `home-archive-revert` | 이전 HOME 상태 폴더의 보관을 되돌립니다 |
| `host-wake` | 호스트 어댑터로 웨이크를 한 번 수행합니다 |
| `star-ask` | GitHub 스타를 정중히 요청합니다 |
| `participation` | 개선 참여 답변을 보거나 바꿉니다 |
| `worktree-move-plan` | 이 클론의 워크트리 이동을 미리 봅니다 |
| `worktree-move-apply` | 미리 본 워크트리들을 옮깁니다 |
| `update-plan` | 갱신이 호스트 사본에 쓰는 것을 미리 봅니다 |
| `update-apply` | 미리 본 갱신을 호스트마다 적용합니다 |
| `reports-move-plan` | 이전 보고서를 저장소 밖으로 옮기는 것을 미리 봅니다 |
| `reports-move-apply` | 이전 보고서를 저장소 밖으로 옮깁니다 |
| `cleanup-plan` | HOME에 남은 MoAI 파일의 보관을 미리 봅니다 |
| `cleanup-apply` | 미리 본 남은 MoAI 파일을 보관합니다 |
| `cleanup-revert-plan` | HOME 정리 하나의 되돌리기를 미리 봅니다 |
| `cleanup-revert` | HOME 정리 하나를 되돌립니다 |
| `tidy-inventory` | home moai 폴더의 모든 항목을 분류와 함께 나열합니다 |
| `tidy-plan` | home moai 폴더의 정리를 미리 봅니다 |
| `tidy-apply` | 정리 계획에서 고른 항목을 보관하거나 지웁니다 |
| `tidy-restore` | 정리 보관 파일들을 원래대로 돌려 놓습니다 |
| `recovery-plan` | 갱신이 미완으로 남긴 호스트의 복구를 미리 봅니다 |
| `recovery-apply` | 미완 호스트에서 한 갱신의 변경을 되돌립니다 |
| `apply-recover` | 한 apply가 쓴 파일을 되돌립니다 |
| `layout-plan` | MoAI 상태를 home 레이아웃으로 옮기는 것을 미리 봅니다 |
| `layout-apply` | MoAI 상태를 미리 본 home 레이아웃으로 복사합니다 |
| `migrate-plan` | 검사용 HOME에서 Go MoAI 데이터 이전을 미리 봅니다 |
| `migrate-apply` | 미리 본 Go MoAI 이전을 적용합니다 |
| `migrate-recovery-plan` | 이전 apply 하나의 되돌리기를 미리 봅니다 |
| `migrate-recover` | 한 이전 apply가 만든 임포트를 지웁니다 |
| `skills-legacy` | 레거시 moai-* 스킬 폴더를 나열합니다 |
| `bin-names-plan` | 이 빌드의 버전 폴더에 둘 moai 파일을 미리 봅니다 |
| `bin-names-apply` | 미리 본 moai 링크를 만듭니다 |
| `agents-home-plan` | 기본 에이전트를 HOME에 설치하는 것을 미리 봅니다 |
| `agents-home-apply` | 미리 본 기본 에이전트를 HOME에 설치합니다 |
| `agents-home-revert` | 기본 에이전트 설치 하나를 되돌립니다 |
| `home-routing-plan` | HOME 지침의 라우팅 절을 미리 봅니다 |
| `home-routing-apply` | 미리 본 라우팅 절을 HOME에 씁니다 |
| `home-routing-revert` | 라우팅 절 apply 하나를 되돌립니다 |
| `home-style-plan` | HOME의 MoAI-Style 출력 스타일을 미리 봅니다 |
| `home-style-apply` | 미리 본 출력 스타일을 HOME에 씁니다 |
| `home-style-revert` | 출력 스타일 apply 하나를 되돌립니다 |

## 키

| 명령어 | 한 줄 도움말 |
| --- | --- |
| `key-set` | 프로바이더 키를 저장합니다 |
| `key-status` | 키를 보여 주지 않고 확인합니다 |
| `key-remove` | 저장한 키를 지웁니다 |
| `key-use` | 이 프로젝트의 GLM 키, 또는 함께 나눠 쓸 이름 묶음을 연결합니다 |
| `key-which` | 실행이 어느 키를 가져가는지와 연결한 묶음이 무엇을 나누는지 알려 줍니다 |
| `key-list` | 저장된 이름 붙은 glm 키와 그에 연결된 프로젝트를 나열합니다 |
| `key-helper` | Claude Code에 저장된 프로바이더 키를 출력합니다 |
| `key-import-plan` | 옛 키 파일의 임포트를 미리 봅니다 |
| `key-import-apply` | 미리 본 옛 키 파일을 임포트합니다 |
| `keys-revert` | 한 갱신이 임포트한 키들을 되돌립니다 |
| `models-revert` | 한 갱신이 저장한 모델 설정을 되돌립니다 |

묶음이 연결된 프로젝트에서는 새 `moai glm` 실행마다 이 머신에서 켜진 세션이 가장 적은 키 가운데 무작위로 하나를 고릅니다.

## 진단

| 명령어 | 한 줄 도움말 |
| --- | --- |
| `claude-doctor` | Claude Code가 여러분의 AGENTS.md를 읽는지 검사합니다 |
| `doctor` | Claude Code 설정 중 MoAI 부분을 점검합니다 |
| `install-inspect` | 설치된 MoAI를 보여 줍니다 |
| `identity` | 경로가 자기 클론 안에서 어디에 속하는지 보여 줍니다 |
| `worktree-report` | 워크트리가 쓰는 공간을 보고합니다 |
| `optimize-plan` | 비울 수 있는 공간을 미리 봅니다 |
| `baseline-inventory` | 체크아웃의 베이스라인 사실을 나열합니다 |
| `improve-signals` | 프로젝트의 관찰된 문제를 개수를 센 클래스로 읽습니다 |
| `improve-plan` | 프로젝트 스킬이나 에이전트 파일의 교훈을 계획합니다 |
| `improve-note` | 관찰된 문제 하나를 프로젝트 노트 파일에 덧붙입니다 |
| `improve-eval` | 기록된 실행을 평가 케이스와 비교해 판정합니다 |
| `improve-apply` | 저장해 둔 교훈 계획을 대상 파일에 적용합니다 |
| `improve-revert` | 적용된 교훈 라운드 하나를 그 `receipt`로 되돌립니다 |

## 레인과 리더

| 명령어 | 한 줄 도움말 |
| --- | --- |
| `claim-acquire` | 이슈 코멘트 하나로 작업을 클레임합니다 |
| `claim-verify` | 커밋이나 푸시 전에 클레임 소유를 검사합니다 |
| `claim-timeout-check` | 클레임의 세 가지 타임아웃 인수 조건을 검사합니다 |
| `claim-expired` | 리스가 끝난 열린 클레임을 나열합니다 |
| `audit-claim-stale` | 닫힌 풀 리퀘스트에 남은 리뷰 예약을 나열합니다 |
| `claim-show` | 작업의 현재 클레임 기록을 보여 줍니다 |
| `claim-release` | 활성 클레임을 취소로 닫습니다 |
| `claim-handoff` | 클레임을 다른 세션에 넘깁니다 |
| `claim-link` | 클레임을 작업 중인 워크트리에 연결합니다 |
| `queue-free` | 레인이 가져갈 수 있는 열린 카드를 나열합니다 |
| `queue-query` | 머지 트레인을 리더가 고정한 코멘트에서 읽습니다 |
| `flow-measure` | 카드 흐름의 단계들이 얼마나 걸렸는지 보고합니다 |
| `leader` | 조율 창이 읽는 것을 보여 줍니다 |
| `leader-tick` | 감독 틱 하나를 돌립니다 |
| `leader-pulse` | 주기 라운드 지시와 그 orca 명령어를 출력합니다 |
| `leader-run` | 프로젝트의 감독 리스를 잡거나 끝내거나 읽습니다 |
| `leader-round` | 리더의 레인별 행동 목록을 만듭니다 |
| `lane-next` | 레인의 다음 작업을 찾습니다 |
| `lane-loop-line` | 레인의 웨이크 줄을 호스트에 맞춰 출력합니다 |
| `lane-stop-hook` | 제거된 레인 Stop 훅에 답합니다 |
| `lane-resume-note` | 카드의 재개 노트를 씁니다 |
| `lane-resume-check` | 카드의 재개 노트를 코멘트에서 읽습니다 |
| `lane-duty-line` | 리더가 레인에 입력할 줄을 출력합니다 |
| `lane-run` | 레인을 무중단으로 또는 카드 한 장씩 실행합니다 |
| `lane-status` | 이름 붙은 레인들의 상태 표를 보여 줍니다 |
| `lane-screen` | 레인의 화면을 읽어 상태로 남깁니다 |
| `lane-send` | 레인 화면이 허락하면 레인 터미널에 텍스트를 보냅니다 |
| `lane-limit-resume` | GLM 사용량 한도가 멈춘 레인들을 보고합니다 |
| `lane-handoff-check` | 워크트리를 안전하게 떠날 수 있는지 검사합니다 |
| `lane-safe-to-reset` | 레인 세션을 안전하게 지울 수 있는지 검사합니다 |
| `close-check` | 이슈가 닫혀도 되는지 검사합니다 |
| `card-times` | 카드와 그 풀 리퀘스트의 서버 시각을 읽습니다 |
| `lane-env` | 레인의 cargo 폴더를 출력합니다 |
| `session-register` | 이 세션의 레인 이름을 등록합니다 |
| `session-current` | 이 세션 자신의 id를 출력합니다 |
| `usage-limit` | 사용량 한도가 얼마나 다가왔는지 보고합니다 |
| `heavy-slot-acquire` | 무거운 명령어를 머신 전체 슬롯에서 돌립니다 |
| `heavy-slot-status` | 지금 잡혀 있는 무거운 실행 슬롯을 나열합니다 |
| `resource-plan` | 이 머신의 자원 기본값을 미리 봅니다 |
| `resource-apply` | 고른 자원 기본값을 저장합니다 |
| `smoke` | 임시 환경에서 스모크 하네스를 돌립니다 |
| `goal-show` | 이 클론의 상시 목표를 보여 줍니다 |
| `goal-plan` | 상시 목표의 변경을 미리 봅니다 |
| `goal-apply` | 미리 본 상시 목표 변경을 씁니다 |
| `goal-block` | 상태에서 목표 붙여넣기 블록을 만듭니다 |
| `gate-check` | 리더 머지 게이트의 모든 규칙을 검사합니다 |
| `gate-merge` | 게이트가 통과하면 풀 리퀘스트 하나를 머지합니다 |
| `gate-loop` | 리더 머지 루프의 한 바퀴를 돌립니다 |
| `gate-schedule-plan` | gate-loop의 스케줄러 항목을 미리 봅니다 |
| `gate-schedule-apply` | 미리 본 gate-loop 스케줄러 항목을 씁니다 |
| `gate-ci-superseded` | 취소된 ci 푸시 실행이 대체됐는지 말해 줍니다 |
| `gate-candidate-summary` | needs 기록에서 후보 실행을 판정합니다 |
| `wait` | GitHub에서 조건이 충족될 때까지 기다립니다 |
| `scope-check` | 쓰기 범위를 검사합니다(--task가 기록합니다) |
| `worktree-plan` | 클레임의 브랜치와 워크트리를 미리 봅니다 |
| `worktree-apply` | 미리 본 클레임 워크트리를 만듭니다 |
| `pr-body-render` | 클레임의 풀 리퀘스트 본문을 렌더링합니다 |
| `pr-confirm` | 풀 리퀘스트의 확인을 기록합니다 |
| `audit-claim` | 하나의 풀 리퀘스트 헤드의 리뷰를 예약합니다 |
| `audit-verdict-line` | 리뷰한 헤드의 판정 첫 줄을 출력합니다 |
| `audit-gate` | PR 헤드가 자기 티어에 필요한 리뷰를 갖췄는지 판정합니다 |
| `check-guard` | 보호된 검사 목록으로 풀 리퀘스트를 판정합니다 |
| `release-audit-summary` | 릴리스 범위의 판정을 하나의 PR 코멘트로 모읍니다 |
| `trailers` | 커밋의 아이덴티티 트레일러를 출력합니다 |
| `trailer-check` | 트레일러가 빠졌거나 형식이 틀린 커밋을 보고합니다 |
| `bundle` | READY 헤드들로 NeXT-Flow 번들을 조립합니다 |
| `build-number` | 다음 설치 빌드 번호를 내어 줍니다 |
| `audit-clone-plan` | 독립 리뷰 클론을 미리 봅니다 |
| `audit-slot` | 레인의 빌드를 물려받는 리뷰 슬롯을 다룹니다 |
| `audit-prep` | 카드의 리뷰 슬롯을 헤드 하나에서 준비하고 한 번 빌드합니다 |
| `audit-done` | 카드의 리뷰 슬롯을 끝내고 내어 줍니다 |
| `labels-check` | 규칙을 깨는 이슈 라벨을 보고합니다 |
| `decision-due` | 번들의 답 없는 결정을 분류합니다 |
| `decision-file-check` | 결정 번들 파일 하나를 검사합니다 |
| `decision-append` | 사용자 결정 로그에 줄을 더합니다 |
| `flow-wip-check` | 열린 풀 리퀘스트를 WIP 캡과 비교해 검사합니다 |
| `dispatch-record` | 디스패치 리비전을 기록합니다 |
| `dispatch-ack` | 받는 쪽의 확인과 결정을 기록합니다 |
| `dispatch-start` | 받아들여진 디스패치가 시작됐음을 기록합니다 |
| `dispatch-check` | 디스패치 리비전과 늦게 도착한 확인을 검사합니다 |
| `message-record` | 영속 메시지를 하나 발행합니다 |
| `message-ack` | 받는 쪽의 확인을 발행합니다 |
| `message-reconcile` | 로컬 메시지를 리모트와 대조합니다 |
| `effect-intend` | 외부 쓰기를 보내기 전에 기록합니다 |
| `effect-confirm` | 예정한 쓰기를 확정하거나 불확실로 표시합니다 |
| `effects-reconcile` | 불확실한 쓰기를 리모트와 대조합니다 |

## 검사

| 명령어 | 한 줄 도움말 |
| --- | --- |
| `review-package` | 리뷰 패키지를 만듭니다 |
| `review-check` | 리뷰 발견을 올리기 전에 검사합니다 |
| `repo-scans` | 머지가 돌려야 하는 저장소 전체 스캔 검사를 나열합니다 |
| `pr-self-audit-check` | 풀 리퀘스트 본문의 Self-Audit 절을 검사합니다 |
| `flake-classify` | CI 로그 두 개에서 flaky 검사를 분류합니다 |
| `flake-record` | 분류된 flaky 검사를 그 이슈에 기록합니다 |
| `audit-delta` | 부모가 둘인 머지와 그 재생을 비교합니다 |
| `audit-reduce` | 후보 하나의 독립 리뷰를 돌립니다 |
| `parity-check` | 템플릿과 그 생성 파일을 비교합니다 |
| `plan-admit` | 계획을 실행에 받아들입니다 |
| `run-verify` | 실행이 고정해 둔 검증을 다시 검사합니다 |
| `eval` | 추적되는 평가 세트를 돌리거나 결과를 채점합니다 |

## 내부

| 명령어 | 한 줄 도움말 |
| --- | --- |
| `statusline` | Claude Code 상태 줄을 렌더링합니다 |
| `hook-receipt` | 훅 `receipt` 줄 하나를 기록합니다 |
| `hook-dispatch` | 한 호스트의 MoAI 훅 의무 하나를 돌립니다 |
| `manifest-merge-driver` | 스킬 소스 매니페스트의 git 머지 드라이버입니다 |
| `skill-manifest` | 스킬 패키지의 소스 매니페스트를 검사하거나 다시 씁니다 |
| `forge-read` | GitHub 이슈와 코멘트를 작업으로 읽습니다 |
| `forge-links-probe` | GitHub 서브이슈와 의존성 API를 살펴봅니다 |
| `forge-report` | 실행의 보고 코멘트를 만들거나 갱신합니다 |
| `forge-audit-status` | 리뷰 커밋 상태를 SHA에 올립니다 |
| `index-query` | 코드 맵 인덱스를 질의합니다 |
| `atlas-map` | 코드 맵을 보여 줍니다 |
| `atlas-graph` | 심볼 하나에서 코드 그래프를 따라 탐색합니다 |
| `atlas-tag-scan` | MOAI와 MX 태그 마커를 스캔합니다 |
| `search` | 경로와 심볼, 텍스트를 검색합니다 |
| `context-bundle` | 파일 범위를 다이제스트와 함께 묶습니다 |
| `context-verify` | 묶음의 범위를 파일과 다시 비교합니다 |
| `decision-record` | 실행에 결정 기록 하나를 덧붙입니다 |
| `cost-report` | 실행 `receipt`의 비용 항목을 합산합니다 |
| `snapshot-describe` | 프로젝트의 HEAD와 추적 변경을 기술합니다 |
| `package-inspect` | 스킬 패키지의 다이제스트를 보여 줍니다 |
| `package-resolve` | 프로젝트가 어느 스킬 패키지를 쓰는지 찾습니다 |
| `project-skill-plan` | moai 스킬의 프로젝트 사본을 미리 봅니다 |
| `project-skill-apply` | moai 스킬을 프로젝트로 복사합니다 |
| `project-skill-revert` | 프로젝트 스킬 사본 하나를 되돌립니다 |
| `archive-plan` | 보관할 수 있는 SPEC을 미리 봅니다 |
| `archive-apply` | 미리 본 SPEC을 보관합니다 |
| `archive-restore` | 보관된 SPEC 하나를 되살립니다 |
| `archive-search` | 보관된 SPEC을 검색합니다 |
| `worktree-gc-plan` | 머지된 워크트리의 제거와 축소를 미리 봅니다 |
| `worktree-gc-apply` | 미리 본 워크트리를 제거하거나 축소합니다 |
| `worktree-remove-plan` | 지울 수 있는 워크트리를 미리 봅니다 |
| `worktree-remove-apply` | 확인한 워크트리를 지웁니다 |
| `branch-gc-plan` | 머지되어 더 쓰지 않는 로컬 브랜치의 삭제를 미리 봅니다 |
| `branch-gc-apply` | 미리 본 로컬 브랜치를 지웁니다 |
| `worktree-slot` | seed의 빌드 출력으로 워밍업된 상태에서 시작하는 고정 워크트리 슬롯입니다 |
| `worktree-new` | 기본 체크아웃에 레인 워크트리를 만들고 검증합니다 |
| `throwaway-repo` | 버려도 되는 연습용 저장소를 만듭니다 |
| `worktree-install-plan` | 범위를 정해 둔 패키지 설치를 미리 봅니다 |
| `hygiene-plan` | 보관 폴더로 옮길 수 있는 것을 미리 봅니다 |
| `hygiene-apply` | 미리 본 잔여물을 보관 폴더로 옮깁니다 |
| `session` | Claude Code 세션을 시작합니다(레거시 형태) |

## 어느 페이지가 무엇을 설명하나

| 그룹 | 설명하는 페이지 |
| --- | --- |
| 시작 | [세션](/ko/setup/sessions/) — 실행 옵션, 역할, 세션 이름 |
| 프로젝트 | [프로젝트 설정](/ko/workflow/project-setup/) (project, agents, generation, language), [SPEC과 TDD](/ko/workflow/spec-and-tdd/) (spec, tdd), [카드](/ko/workflow/cards/) (card, ledger, card-import, card-summary), [문서](/ko/workflow/docs/) (docs), [Claude Code와 git 설정](/ko/setup/host-settings/) (claude-settings, secret-deny, hooks, git-hooks, go-hooks, go-settings, agents-merge), [Go 세대에서 옮기기](/ko/start/migrate-from-go/) (claude-md), [GitHub](/ko/reference/github/) (github, project-ci, labels), [검사](/ko/workflow/verify/) (check, project-check), [코드 인덱스와 검색](/ko/setup/code-map/) (index-build), [문제 진단](/ko/help/diagnose/) (check-tree) |
| 업데이트와 이동 | [업데이트와 복구](/ko/setup/update/) (update, update-plan, update-apply, recovery, apply-recover), [Go 세대에서 옮기기](/ko/start/migrate-from-go/) (go-state, go-residue, home-state, home-retire, home-archive, layout, migrate, skills-legacy), [정리](/ko/help/cleanup/) (cleanup, tidy, reports-move), [워크트리](/ko/setup/worktrees/) (worktree-move) |
| 키 | [키와 모델](/ko/setup/keys-and-models/) |
| 진단 | [문제 진단](/ko/help/diagnose/) (doctor, claude-doctor, identity, baseline-inventory, improve), [정리](/ko/help/cleanup/) (optimize-plan), [워크트리](/ko/setup/worktrees/) (worktree-report), [설치](/ko/start/install/) (install-inspect) |
| 레인과 리더 | [리더와 레인 세션](/ko/workflow/team/) (leader, lane, goal, session, flow), [세션](/ko/setup/sessions/) (usage-limit), [리뷰와 머지](/ko/workflow/review-and-merge/) (audit-claim, audit-gate, release-audit-summary, trailers, bundle, gate), [GitHub](/ko/reference/github/) (claim, queue, close-check, card-times, wait, pr, effect, labels-check), [검사](/ko/workflow/verify/) (heavy-slot), [설치](/ko/start/install/) (build-number) |
| 검사 | [검사](/ko/workflow/verify/) (repo-scans, flake, parity-check, run-verify), [SPEC과 TDD](/ko/workflow/spec-and-tdd/) (plan-admit), [리뷰와 머지](/ko/workflow/review-and-merge/) (review-package, review-check) |
| 내부 | [코드 인덱스와 검색](/ko/setup/code-map/) (index-query, atlas, search, context), [파일과 폴더](/ko/reference/files/) (package, project-skill, skill-manifest, manifest-merge-driver), [워크트리](/ko/setup/worktrees/) (worktree-gc, branch-gc, worktree-slot, worktree-new, worktree-install-plan), [정리](/ko/help/cleanup/) (hygiene), [Claude Code와 git 설정](/ko/setup/host-settings/) (statusline, hook-receipt, hook-dispatch), [문제 진단](/ko/help/diagnose/) (snapshot-describe), [검사](/ko/workflow/verify/) (cost-report) |
