# v4 정보 구조: 쪽별 목적과 다루는 명령

SPEC D-3의 25쪽이에요. 명령마다 주 담당 쪽이 하나예요. 명령 대응은 `moai-plan`이 `tests/fixtures/help/all.txt`를 보고 손으로 맞춘 것이고, 기계 대조는 하지 않았어요. 본문을 채울 때 그 시점의 `moai help --all`과 다시 맞춰요. `{a,b}`는 접두어가 같은 명령 묶음이에요.

| 쪽 | 목적 | 다루는 명령 |
|---|---|---|
| `index` | MoAI가 무엇이고 어디로 가면 되는지 | 없음 |
| `start/install` | 설치와 설치 확인 | install-inspect, bin-names-{plan,apply}, build-number |
| `start/first-run` | 첫 세션 순서: `moai update`, `moai cc`, `/moai project` | 없음(링크) |
| `start/migrate-from-go` | Go 세대에서 옮기기 | go-state-{plan,apply,revert-plan,revert}, go-residue-{apply,revert}, go-hooks-{plan,apply,revert}, go-settings-{plan,apply,revert}, home-state-{plan,apply,revert}, home-retire-{plan,apply,revert}, home-archive-{plan,apply,revert}, layout-{plan,apply}, migrate-{plan,apply,recovery-plan,recover}, skills-legacy, agents-merge-{plan,apply,revert}, claude-md-{plan,apply,revert} |
| `concepts/how-it-works` | `/moai` 경로(READ, PLAN, RUN, AUDIT, SYNC, PROJECT, UPDATE, WORK, LEADER), 기본 에이전트 5개, 카드·SPEC·증거의 관계 | 없음 |
| `concepts/agentic-git-flow` | "Work in parallel. Land once.": 원칙, 역할, 브랜치, 카드 하나의 흐름, FAQ | 없음(명령은 작업 쪽에) |
| `workflow/project-setup` | 프로젝트 설정과 갱신 | project-{detect,plan,apply,update-plan,update-decline,update-leftovers-apply,update-leftovers-revert}, work-flow-plan, language-{setup,set}, agents-{plan,apply}, generation-{plan,apply} |
| `workflow/spec-and-tdd` | SPEC, 테스트 잠금, 보관 | spec, tdd, plan-admit, archive-{plan,apply,restore,search} |
| `workflow/cards` | 로컬 카드 레저 | card, ledger-status, ledger-register-{plan,apply}, card-import-{plan,apply}, card-summary-{plan,apply}, ledger-recover-{plan,apply}, scope-check |
| `workflow/team` | 리더와 레인 세션 | host-wake, flow-measure, flow-wip-check, leader, leader-{tick,pulse,run,round}, lane-{next,loop-line,stop-hook,resume-note,resume-check,duty-line,run,status,screen,send,limit-resume,handoff-check,safe-to-reset,env}, goal-{show,plan,apply,block}, decision-{due,file-check,append,record}, dispatch-{record,ack,start,check}, message-{record,ack,reconcile} |
| `workflow/verify` | 검사 고르기와 실행 | check, project-check, run-verify, heavy-slot-{acquire,status}, repo-scans, flake-{classify,record}, parity-check, cost-report |
| `workflow/review-and-merge` | 리뷰, 감사, 머지 게이트 | review-{package,check}, audit-{claim,verdict-line,gate,clone-plan,slot,prep,done,delta,reduce}, release-audit-summary, pr-self-audit-check, gate-{check,merge,loop,schedule-plan,schedule-apply,ci-superseded,candidate-summary}, trailers, trailer-check, bundle |
| `workflow/docs` | 문서 수집과 번역 동기 | docs-{inbox,status,collect}, 새 docs-sync·docs-stamp |
| `setup/sessions` | 세션 시작과 이름, 사용 한도 | cc, glm, session, session-{register,current}, usage-limit |
| `setup/keys-and-models` | 키와 모델 설정 | key-{set,status,remove,helper,import-plan,import-apply}, keys-revert, models-revert |
| `setup/host-settings` | MoAI가 Claude Code와 git에 쓰는 것 | claude-settings-{plan,apply}, secret-deny-{plan,apply}, hooks-{plan,apply,revert}, git-hooks-{plan,apply,revert}, agents-home-{plan,apply,revert}, home-routing-{plan,apply,revert}, home-style-{plan,apply,revert}, statusline, hook-receipt, hook-dispatch |
| `setup/update` | 업데이트와 복구 | update, update-{plan,apply}, recovery-{plan,apply}, apply-recover |
| `setup/worktrees` | 워크트리 만들기·옮기기·지우기 | worktree-{plan,apply,new,slot,install-plan,report,move-plan,move-apply,gc-plan,gc-apply}, branch-gc-{plan,apply} |
| `setup/code-map` | 코드 색인과 검색 | index-{build,query}, atlas-{map,graph,tag-scan}, search, context-{bundle,verify} |
| `help/diagnose` | 문제 찾기 | doctor, claude-doctor, check-tree, identity, baseline-inventory, snapshot-describe, improve-{signals,plan,note,eval} |
| `help/cleanup` | 공간 확보와 남은 파일 보관 | cleanup-{plan,apply,revert-plan,revert}, tidy-{inventory,plan,apply,restore}, reports-move-{plan,apply}, optimize-plan, hygiene-{plan,apply} |
| `help/glossary` | 용어 한 줄 풀이 | 없음 |
| `reference/github` | GitHub 템플릿, CI, 라벨, claim, PR | github-{plan,apply}, project-ci-{plan,apply}, labels-{plan,apply,check}, claim-{acquire,verify,timeout-check,expired,show,release,handoff,link}, audit-claim-stale, queue-{free,query}, close-check, card-times, wait, pr-{body-render,confirm}, effect-{intend,confirm}, effects-reconcile, forge-{read,links-probe,report,audit-status} |
| `reference/commands` | 도움말 그룹별 전체 명령 | star-ask와 그룹 색인 |
| `reference/files` | 상태 폴더, 생성 파일, 스킬 패키지 | package-{inspect,resolve}, project-skill-{plan,apply,revert}, skill-manifest, manifest-merge-driver |
