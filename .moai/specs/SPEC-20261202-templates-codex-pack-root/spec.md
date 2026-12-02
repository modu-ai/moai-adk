---
id: SPEC-20261202-templates-codex-pack-root
title: "templates: remove the Codex pack root and stale copies"
status: approved
revision: 1
created: 2026-12-02
approval:
  by: user
  at: 2026-12-02
  basis: "AskUserQuestion 2026-12-02, answer '설계 문서 승인 (추천)', recorded by the leader session in ledger decision note 12263"
  digest: "sha256:1d2377a47ea8e0b5be7863988916923919bcc8c6043bbb44e6ea6e8444f60ef6"
---

# templates: remove the Codex pack root and stale copies

## Intent

Codex 지원 철수(SPEC-20261121-remove-codex-support)와 Go 세대 종료 뒤로 템플릿과 번들 팩에 잔재가 남았다. 사용자가 2026-12-02 templates/ 정리를 요청했고, 리더가 카드 본문에 조사 근거와 함께 설계를 적어 배차했다. 이 변경은 번들 팩 카탈로그와 자산에서 Codex 설치 루트와 Go 시절 이름을 걷어내고, 저장소 .gitignore의 죽은 블록을 정리해 `moai bundle` 사용자와 저장소 관리자가 보는 팩이 현재 세대(v4)만을 반영하게 한다.

## Docs

`moai bundle list`의 팩 목록에서 commands가 사라진다(그 14개 엔트리가 유일한 내용이었음). `moai bundle add devops`·`creative`·`ops-tools` 등 나머지 팩은 종전과 같다. base_names 축소는 공유 엔트리 보호에 쓰이는 여섯 이름만 남기므로 `moai bundle remove devops`의 동작도 유지된다. 번들 자산에는 Codex 시절 명령 스킬(.agents 루트)과 아무도 참조하지 않는 문서 사본이 더 실리지 않는다.

## Non-goals

- 사용자 머신에 이미 설치된 .agents·.codex 사본의 청소는 하지 않는다(사용자 결정 2026-11-22: 업데이트 청소는 모르는 루트 폴더를 건드리지 않는다).
- moai-domain-html-report 번들 사본은 지우지 않는다(creative 팩 살아있는 엔트리; 제거는 SPEC-20261122-html-report-skill 노트 N7이 기록한 후속).
- moai-domain-svg-infographic의 스크립트와 픽스처는 유지한다(SKILL.md가 워크플로 단계로 호출).
- docs/와 tests/는 편집하지 않는다(참조 확인 결과 불일치 없음).
- src/project_skills.rs 등 다른 파일의 .agents 문자열(사용자 배포 동작)은 이 SPEC 밖이다.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the bundle pack catalog is built, packs.json shall list as base names only names that exist in the v4 generation: moai, moai-html-report, moai-plan, moai-ref-cross-model-audit, moai-ref-owasp-checklist, moai-ref-secops. · failure: none — static catalog content with no runtime path.
- REQ-2: When the package is built, templates/bundle-packs shall carry no .agents pack root and no pack entry installed through a retired root. · failure: none — static asset content.
- REQ-3 (REQ-2): IF a pack entry names an install root the loader does not map, THEN the pack loader shall refuse that entry through the existing unknown-root catch-all arms.
- REQ-4: When an opted-in pack is installed, the installer shall write no file into a retired install root of the user HOME. · failure: none — the catalog no longer names a retired root (REQ-2), so the write path is unreachable; REQ-3 covers the residual case.
- REQ-5: When the moai-foundation-cc reference set is shipped, it shall contain only files the skill's SKILL.md or a kept sibling document names. · failure: none — static content.
- REQ-6: When the repository .gitignore is read, it shall contain no Go build-artifact block. · failure: none — static file content.
- REQ-7: When the repository .gitignore is read, it shall contain no Python cache, virtualenv, coverage, MINK or skill-mirror block. · failure: none — static file content.
- REQ-8: While the docs-site build runs, the repository .gitignore shall keep ignoring node_modules and dist output. · failure: none — preserved existing rule.
- REQ-9: When the update cleanup runs on a machine whose Go-era manifest names an install root that no longer exists, it shall keep skipping that root's entries without touching its folder. · failure: none — preserved behavior, unchanged by this SPEC (comment-only edit).

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-4): 카탈로그가 은퇴한 루트와 Go 전용 base name을 전부 이름에서 치웠다 · verify: `jq -e '(.base_names | sort) == (["moai","moai-html-report","moai-plan","moai-ref-cross-model-audit","moai-ref-owasp-checklist","moai-ref-secops"] | sort) and ([.packs[].entries[].root] | all(. != "agents-skills" and . != "codex-agents"))' templates/bundle-packs/packs.json`
- AC-2 (REQ-2): templates 아래 트래킹된 .agents 파일이 없다 · verify: `git ls-files templates/bundle-packs/.agents`
- AC-3 (REQ-3, REQ-9): 적재기와 청소의 기존 동작이 유지된다 · verify: `cargo test --locked --offline --test update_cleanup_cli --test project_layer_follow_ups`
- AC-4 (REQ-5): reference 집합은 참조된 16개 파일만 남는다 · verify: `git ls-files templates/bundle-packs/.claude/skills/moai-foundation-cc/reference`
- AC-5 (REQ-6, REQ-7): .gitignore에 죽은 블록이 없다 · verify: `grep -cE "Go Build|__pycache__|Virtual Environments|Test Coverage|\.mink|Skill Mirror" .gitignore` (0 출력, 종료 코드 1)
- AC-6 (REQ-8): docs-site 빌드 산출물 규칙이 유지된다 · verify: `git check-ignore docs-site/node_modules/x docs-site/dist/x`
- AC-7 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5, REQ-6, REQ-7, REQ-8, REQ-9): 카드 기준의 전체 게이트가 통과한다 · verify: `moai check affected --card b94a15c6a034380628cf5dacdbcc0aece3192c3b..HEAD`

## Scope

- write: `templates/`
- write: `src/user_assets.rs`
- write: `src/update_cleanup.rs`
- write: `.gitignore`
- write: `.moai/specs/SPEC-20261202-templates-codex-pack-root/`
- read-only: `docs/`
- read-only: `tests/`
- forbidden: `docs/` 편집(불일치 없음이 확인된 뒤 편집 금지), `tests/` 편집(이 SPEC은 테스트 파일을 고치지 않는다)

## Plan

1. packs.json — base_names 26 → 6, commands 팩(14 엔트리, 매달린 depends_skills 포함) 삭제 (커밋 43bbfbc6ef).
2. templates 삭제 24개: .agents 14 SKILL.md, moai-foundation-cc/reference 미참조 9개(sub-agents/ 포함), moai-meta-harness/seeds/.gitkeep (커밋 43bbfbc6ef).
3. src/user_assets.rs — deploy_root·embedded_file_by_key의 agents-skills, codex-agents 두 match arm 제거 (커밋 d5be5cce5c). 두 루트는 각각 사용자 HOME의 .agents 폴더와 .codex 폴더를 설치 대상으로 삼았다.
4. src/update_cleanup.rs — GO_ROOTS 위 doc comment가 은퇴한 슬러그를 이름 대지 않게 문구만 교정 (커밋 041811bdb9).
5. .gitignore — Go/Python(캐시·venv·커버리지)/MINK/.agents 미러 블록과 Version 헤더 제거, Node 절은 node_modules 유지 + docs-site 재표기 (커밋 e8fda13c25).
6. cargo fmt --all → cargo clippy(슬롯) → moai check affected --card(베어, 세션 id unset) → READY. check 재실행은 디스크 여유가 16% 위로 회복된 뒤에 한다(2026-12-02 기준 14%로 플로어 15% 미달, worktree_slot_cli만 그 영향으로 실패).

## Risks

- __pycache__/ 백스톱 규칙이 사라진다: CI와 문서화된 로컬 관례는 PYTHONDONTWRITEBYTECODE=1을 쓰므로 평소에는 차이가 없고, 문서화되지 않은 베어 python3 실행이 트리에 캐시를 남길 수 있다(무해하며 커밋 금지 규칙이 있다).
- base_names 축소는 bundle remove의 공유 엔트리 보호에 영향을 줄 수 있다: devops 3개 참조 이름과 moai, moai-html-report(테스트 고정), moai-plan을 유지해 방지한다.
- 디스크 여유가 15% 아래면 슬롯 테스트가 거절된다: check affected 결과가 이 환경 원인으로만 FAIL이면 변경과 무관하다(2026-12-02 확인).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | commands 팩 객체를 엔트리와 함께 통째로 삭제한다(빈 팩 객체를 남기지 않는다) | 리더 디스패치 + agent-deborah 판단 2026-12-02: 14개 엔트리가 팩의 전부였고 .agents 폴더도 함께 사라지므로 빈 카탈로그 항목은 오해를 산다; deployment·testing의 엔트리 0개 팩은 별도 관찰 대상으로 남긴다 | git revert 후 팩 객체 복원 |
| D-2 | moai-foundation-cc 공식 문서 사본 15개와 advanced-agent-patterns.md를 유지한다 | SKILL.md 문서 색인(41-60, 147)이 13개를 직접 이름 대고, 나머지 2개는 형제 문서 claude-code-plugins-official.md:662-663이 참조 — 참조된 콘텐츠는 이 카드의 "죽은 사본"이 아니다; 외부 문서 스냅샷의 신선도는 별도 후속 주제 | 후속 카드에서 사본 세트를 재판정 |
| D-3 | moai-domain-html-report 번들 사본을 유지한다 | creative 팩의 살아있는 엔트리이고 그 핀(tests/style_banner_scan.rs:269,356)은 이 카드 스코프 밖; 제거는 SPEC-20261122-html-report-skill 노트 N7이 기록한 후속 결정 | N7 후속 카드 |
| D-4 | base_names에 moai-plan을 유지한다 | 카드 규칙 "v4에 존재하는 이름만 유지" — v4 베이스 에이전트(agents/plan.md → moai-plan)로 존재; 오늘 팩 엔트리 보호에는 안 쓰이지만 규칙상 유지 | base_names 목록에서 제거 |
| D-5 | src/update_cleanup.rs는 주석만 고치고 동작은 보존한다 | 사용자 머신의 Go 잔재 청소 동작은 사용자 결정 2026-11-22가 지키는 영역; 테스트(update_cleanup_cli 20건, project_layer_follow_ups 5건)가 step B 시점 통과 | git revert 041811bdb9 |

## Interview

- Q1: AGENTS.md·Codex 관련 잔재는 어떻게 처리하나요? → A: 가드를 더하거나 묻지 않고 그냥 지운다(사용자, 2026-12-02; 카드 본문이 인용).
- Q2: 업데이트 청소가 모르는 설치 루트의 폴더를 건드리나요? → A: 건드리지 않는다(사용자, 2026-11-22; REQ-9의 근거).
- Q3: 이 문서의 승인은 어디까지인가요? → A: 아직 없음(draft) — 승인은 사용자의 선택이며 그때 frontmatter에 approval(by, at, basis, digest)을 적는다.
