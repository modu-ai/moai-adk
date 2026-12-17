---
id: SPEC-20261217-install-update-cleanup
title: "설치·업데이트 정리 묶음"
status: approved
revision: 1
created: 2026-12-17
approval: {by: user, at: 2026-12-17, basis: "승인 (Recommended) — 리더 채팅의 질문(2026-12-17, C-1064 SPEC 승인 질문)에서 사용자가 고른 답. 네 항목(REQ-1~10)과 D-1~D-4를 1판 그대로 구현해요.", digest: "sha256:1d66828a32f1b69c885ab25843ad9d4209671b09ff839dddf6f1906532cfff56"}
---

# 설치·업데이트 정리 묶음

## Intent

later.md 정리(결정 298·301)에서 온 네 항목 묶음이에요. ① 언어 규칙 설치 — `moai update`가 홈에 언어 규칙을 관리 설치하지 않아 이 저장소에서 영어 답 111/1695건이 실측됐어요(later 백업 줄 149, 2026-12-06). ② 설치 링크 — 정식 설치 스크립트가 `~/.moai/path/moai` 링크를 바꿔도 PATH가 다른 링크(`~/.local/bin/moai → ~/.moai/bin/moai`, 개발 빌드 설치가 쓰는 길)를 보면 설치 뒤에도 개발 빌드가 돌았어요(백업 줄 290, 2026-12-13 실사). ③ 기준 파일 없을 때 프로필 충돌 — 기준 파일(`manifests/profile-baseline.json`, git 무시)이 없는 새 워크트리에서 감지된 사실까지 conflict로 읽혀 `/moai update`의 프로필 갱신이 막혔어요(C-1050 실사, 백업 줄 293). ④ 옛 적용 기록 비교 — 정렬할 수 없는 `generator_version`은 "not older"로 읽혀 갱신 표시도 기록 갱신도 없어요(카드의 새 줄). 보고된 값(mo.ai.kr의 `2026.11.0-rc.1`)은 C-67 S1의 Earlier 비교가 들어온 뒤로 정렬되고 기존 테스트가 핀으로 지켜요(src/main.rs:4212, src/agents.rs `project_apply_is_older_reads_the_earlier_scheme_record_as_older` — 이 워크트리 팁에서 읽음); 남는 간극은 정렬 불가 값이에요. 네 변경 경로 모두 tier 2 층위(`install`, `src/update`, `src/home*`)라 이 SPEC의 승인이 구현 조건이에요.

## Docs

`moai update`를 새로 돌리는 사람이 알아둘 것은 세 가지예요. 첫째, 홈에 `~/.claude/rules/moai-language.md`가 라우팅·플로우 파일과 함께 관리돼요 — 프로젝트의 `.moai/project.yaml` `language` 블록을 읽어라는 규칙이고, 사용자가 그 파일을 고치면 다음 update-plan이 conflict로 보고하고 쓰지 않아요(예: `rules/moai.md`와 같은 소유 규칙). 둘째, 정식 설치가 끝난 뒤 PATH의 `moai`가 방금 링크한 바이너리로 이어지지 않으면 스크립트가 두 경로를 이름하며 알려줘요 — `moai --version`이 예상과 다르게 나올 때의 원인이 바로 보여요. 셋째, 레인 워크트리처럼 기준 파일이 없는 곳에서도 프로필 갱신이 `detected` 키 때문에 막히지 않아요. 개념 소속: 04-B 호스트 갱신의 홈 파일 층(`update.rs`·`home_routing.rs`), 설치 스크립트의 보고, 프로필의 삼방 테이블(`profile.rs` `decide`), 생성 뒤처짐 표시(SPEC-20261201-harness-behind-notice).

## Interview

- Q1: 이 SPEC 1판(REQ-1~10·D-1~D-4)을 승인할까요? → A: 승인 (Recommended) — 리더 채팅 질문 2026-12-17, USER-DECISION 노트 15589(approval_digest sha256:1d66828a32f1b69c885ab25843ad9d4209671b09ff839dddf6f1906532cfff56).

## Non-goals

- 홈 `~/.claude/CLAUDE.md`에 관리 구역을 여는 방법은 채택하지 않아요(D-1).
- 개발 빌드 설치(`~/.moai/bin`)와 정식 설치(`~/.moai/path`)의 링크를 하나로 통일하거나 개발 빌드 설치 명령을 만들지는 않아요(D-2).
- `moai update`의 셀프 업데이트 경로(스크립트가 아닌 제품 apply)에 같은 PATH 경고를 더하는 일은 범위 밖이에요.
- `execution_link_version`이 `versions/` 밖 링크에서 None을 답해 `card land`의 설치 지연 검사가 조용히 건너뛰는 일(src/card/land.rs:496, 이 워크트리 팁에서 읽음)은 이 묶음이 아니에요 — later.md 후보로 남겨요.
- `project_files_kept=true` 마커의 의미, 시간 상한·예산 사다리, `headver.rs`의 비교는 만지지 않아요.

## Requirements

- REQ-1: When `moai update` plans the user-level files of a host in `home_routing::HOSTS`, the plan shall include a managed language rule file `rules/moai-language.md` rendered from the package's `language.md` source beside the routing and flow files.
- REQ-2 (REQ-1): IF the `rules/moai-language.md` on disk holds bytes no routing receipt recorded, THEN the plan shall read it as conflict and keep the bytes on disk untouched.
- REQ-3 (REQ-1): IF the staged package carries no `language.md` source beside its routing and flow sources, THEN the plan shall skip the language file with a reason in the preview.
- REQ-4: When a release install script (`install/install.sh`, `install/install.ps1`) finishes its links, it shall resolve the `moai` command first on PATH to its final target.
- REQ-5 (REQ-4): IF that final target is not the binary this install linked, THEN the script shall print a warning naming the binary PATH runs and the link this install made.
- REQ-6 (REQ-4): IF PATH names no `moai` or the resolution fails, THEN the script shall print the link it made and the way to put it first on PATH without failing the install.
- REQ-7: When the profile baseline file is absent, the profile plan shall treat a difference between current and desired in the machine-recorded `detected` key as apply, not conflict.
- REQ-8 (REQ-7): IF the baseline is absent and a managed key other than `detected` and `schema_version` differs from desired, THEN the plan shall keep the conservative no-baseline conflict for that key.
- REQ-9: When a generation manifest records a `generator_version` that `headver::compare` cannot order, `project_apply_is_older` shall answer true so the project reads as behind and the update mark shows.
- REQ-10 (REQ-9): IF the apply runs against such a record, THEN the apply shall record the running build in `generator_version`, which makes the record orderable and clears the mark.

## Acceptance

- AC-1 (REQ-1): update-plan의 claude 행이 언어 파일 계획을 담는다(패키지에 language.md가 있을 때) · verify: `cargo test --locked --offline --test home_routing_rules`
- AC-2 (REQ-2): moai가 마지막으로 쓴 바이트가 아닌 언어 파일은 conflict로 남고 쓰지 않아요 · verify: `cargo test --locked --offline --test home_routing_rules`
- AC-3 (REQ-3): 패키지에 language.md가 없으면 미리보기가 이유를 이름하고 건너뛰어요 · verify: `cargo test --locked --offline --lib a_package_without_the_language_source`
- AC-4 (REQ-5): PATH의 moai가 설치가 링크한 바이너리로 이어지지 않으면 스크립트가 두 경로를 이름하며 경고해요 · verify: `cargo test --locked --offline --test home_fresh_install_cli` (install.sh 다리; install.ps1 다리는 Windows 게이트 로그에서 리더 확인 — 이 Mac에서 not_run)
- AC-5 (REQ-6): PATH에 moai가 없거나 해석이 실패해도 설치는 성공하고 링크 안내를 인쇄해요 · verify: `cargo test --locked --offline --test home_fresh_install_cli`
- AC-6 (REQ-7): 기준 파일이 없는 상태에서 detected 차이는 conflict가 아니라 delta에 들어가요 · verify: `cargo test --locked --offline --lib profile`
- AC-7 (REQ-8): 같은 상태에서 다른 관리 키의 차이는 여전히 conflict예요 · verify: `cargo test --locked --offline --lib profile`
- AC-8 (REQ-9): 정렬할 수 없는 generator_version(예: `beta`)은 뒤처짐으로 읽혀요 · verify: `cargo test --locked --offline --lib project_apply_is_older`
- AC-9 (REQ-10): 그 기록 위의 apply는 실행 중 빌드를 generator_version에 기록해요 · verify: `cargo test --locked --offline --lib recorded_build`

## Scope

- write: `skills/moai/references/home` (its language.md), `src/home_routing.rs`, `src/update.rs`, `src/profile.rs`, `src/agents.rs`, `install/install.sh`, `install/install.ps1`, `tests/home_routing_rules.rs`, `tests/home_fresh_install_cli.rs` (역할은 Plan의 2·4·5·6단계와 같아요)
- read-only: `src/headver.rs` (비교는 그대로), `src/project_detect.rs` (detected의 원천)
- forbidden: 사용자 홈의 CLAUDE.md 파일 (이 항목으로 제품이 만지지 않아요 — 규칙은 별도 파일이에요), `tests/common/prop.rs`의 상수, `.github/`, 시간 상한·예산 사다리, `src/card/land.rs`의 지연 검사

## Plan

1. `skills/moai/references/home/language.md` 템플릿을 쓴다 — 프로젝트의 `.moai/project.yaml` `language` 블록(user_chat·documents·commit_messages·instruction_files)을 매 세션 시작에 읽으라는 일반형 규칙(영어, 기존 홈 규칙의 의미를 따라요).
2. `home_routing.rs`에 언어 파일의 계획·소유(수신증)·복원을 더하고, `update.rs`의 미리보기·건너뛰기에 언어 행을 더한다.
3. REQ-2·REQ-3의 경계 테스트를 `tests/home_routing_rules.rs`에 더한다.
4. 두 설치 스크립트의 링크 마침 뒤에 PATH 해석 경고를 더하고, REQ-5·REQ-6의 경계(다른 대상·없음·실패)를 `tests/home_fresh_install_cli.rs`에 더한다.
5. `profile.rs`의 no-baseline `detected` 분기와 REQ-8의 보수 유지 테스트를 더한다.
6. `agents.rs`의 `project_apply_is_older` 기본값을 뒤집고 정렬 불가 케이스와 `recorded_build` 재기록 테스트를 더한다(기존 rc.1 핀은 그대로 유지돼요).
7. `moai spec check` 오류 0을 확인하고 커밋한다(영어 메시지, `moai trailers`).
8. 승인 요청 노트(head 40hex·`approval_digest`·선택지)를 남기고 대기한다.

## Risks

- REQ-9의 기본값 뒤집기로 손상된 기록이 갱신 표시를 내보내요 — 영향은 표시 하나이고 apply가 `recorded_build`으로 기록을 다시 써 자기 치유돼요. 유지 케이스(실행 빌드·더 새 기록·kept 마커·빠진 파일)는 기존 테스트가 지켜요.
- `rules/moai-language.md`가 사용자의 손으로 쓴 `~/.claude/CLAUDE.md ## Language` 절과 내용이 겹쳐요 — 제품은 CLAUDE.md를 만지지 않아요(forbidden), 규칙 파일은 같은 방향이라 동작 충돌이 없어요; 중복이 싫으면 사용자가 자기 절을 지우면 돼요.
- 설치 경고가 자동 설치에서 소음이 될 수 있어요 — `print_warning` 한 번이고 설치를 막지 않아요(REQ-6).
- `detected` carve-out이 편집 탐지를 약하게 할 위험 — `detected`는 기계가 기록하는 키(project_detect)라 사용자 내용이 아니고, 다른 키는 보수적 conflict를 유지해요(REQ-8).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 언어 규칙은 `rules/moai-language.md` 패키지 파일로 — 홈 CLAUDE.md 관리 구역이 아님 | 결정 6845654776의 라우팅 층 선례(SPEC-20261122-claude-md-home-routing, src/home_routing.rs 모듈 문서): 사용자 CLAUDE.md에 구역을 여는 설계는 그때 기각됐고 whole-file 소유가 수신증·복원을 그대로 재사용해요 | HostPlan에서 language 행을 빼고 패키지 파일을 지워요 |
| D-2 | 설치 스크립트는 PATH 해석 경고 — 링크 통일 아님 | later 290의 두 선택지 중 제품 범위 쪽: 개발 빌드 설치는 연산자의 로컬 절차라 제품이 통일할 링크가 아니에요; install.sh의 bin 링크 경고(SPEC-20261214-install-old-bin-link, link_earlier_bin — 이 워크트리 팁에서 읽음) 위에 PATH 전체 해석을 더해요 | 경고 블록과 테스트를 빼요 |
| D-3 | no-baseline carve-out은 `detected` 키만 | `detected`는 project_detect가 기록하는 기계 사실 — `schema_version`·퇴역 호스트·work_flow 이동의 기존 소유 부류(src/profile.rs:1331의 주석, 이 워크트리 팁에서 읽음)와 같아요; 기준 파일 추적 대안 기각: 상태 폴더는 일부러 git 무시 대상이에요 | decide의 분기를 원래 갈림길로 되돌려요 |
| D-4 | 정렬 불가 기록은 뒤처짐("not older" → older 뒤집기) | 카드 항목의 첫 선택지; 갱신 표시가 유일한 프롬프트이고 apply가 기록을 자기 치유해요(`recorded_build`, src/agents.rs:1908 — 이 워크트리 팁에서 읽음). 대안(update가 먼저 기록을 갱신) 기각: 표시 없이 상태를 고치는 건 사용자가 보지 못한 쓰기예요 | src/agents.rs의 분기와 문서(1920행 근처)를 원래대로 되돌려요 |

## Result

구현 전이에요 — 승인 대기(draft). 승인 뒤 구현·측정 결과를 여기에 적어요.
