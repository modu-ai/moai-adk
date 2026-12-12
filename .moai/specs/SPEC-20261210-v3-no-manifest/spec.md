---
id: SPEC-20261210-v3-no-manifest
title: "manifest 없는 v3 프로젝트의 회복 경로: 통째 백업 후 새 .moai/"
status: approved
approval: {by: user, at: 2026-12-10, basis: "USER-DECISION C-950 — 리더가 위임 결정 131(결정 로그 186)과 사용자 결정 184로 승인, moai spec show의 digest를 직접 읽어 확인", digest: "sha256:a7dedf29570dae2be10649a01879b76ac02efc029a3ca7f4439d29fb607c93e5"}
revision: 1
created: 2026-12-10
parent: null
---

# manifest 없는 v3 프로젝트의 회복 경로: 통째 백업 후 새 .moai/

## Intent

v3 표식(`.moai/config/config.yaml` 또는 `moai:` version 블록이 있는 `.moai/config/sections/system.yaml`, `src/state_root.rs`의 `go_markers`)은 있지만 `.moai/manifest.json`이 없거나 읽히지 않는 v3 프로젝트가 오늘 막다른 길에 있어요: go-state 계획은 "no usable Go manifest … so nothing moves"로 아무것도 옮기지 않고(`src/go_state.rs`), 갱신 계획은 blocked를 내며(`src/project_update.rs`), `project-apply`와 런처는 거절만 해요(`src/ops/project_apply.rs`, `src/launcher_init.rs`의 `state_write_stop`). 이 SPEC은 그 프로젝트에 끝까지 가는 길 하나를 둬요 — manifest로 파일 하나하나를 증명할 수 없으니 per-file 이동 대신 리더 기본값(결정 로그 184, 카드 C-950 본문)을 따라요: `.moai/` 전체를 `.moai-backup`으로 통째 보존하고 새 `.moai/`를 만들어 사용자 데이터 폴더(`USER_DATA_FROM` — specs·memory 등)를 지금과 같은 규칙으로 복사하고, `.claude/` 아래 v3 파일은 증명이 없으니 그대로 두고 목록만 보여줘요. 미리보기가 먼저고 되돌리기가 원래 `.moai/`를 바이트 단위로 돌려놔요. 게이트 완화는 없어요 — 설정이 `.moai/`를 참조하거나 그 아래에 워크트리·중첩 체크아웃이 있으면 이 경로도 거절해요.

## Docs

go-state 사용자: `moai go-state-plan` 미리보기가 오늘의 막다른 글 대신 이 회복 경로를 보여줘요. 갱신 사용자: `/moai update`의 blocked 단계가 같은 길을 안내해요. 런처·project-apply 사용자: `state_write_stop`의 다음 단계 안내가 같은 길을 이름대요. 적용 뒤 `/moai update`는 all_unchanged까지 갑니다(카드 기준 2).

## Non-goals

- 표식 없는 `.moai/`(generation unknown·mixed·refuse)의 회복은 하지 않는다 — 오늘의 "the user decides outside this route"가 그대로다(카드 본문은 이를 유사 사례로만 언급).
- `.claude/` 아래 v3 파일의 이동·수정은 하지 않는다 — 증명이 없어 목록만 보여준다.
- manifest가 읽히는 프로젝트의 기존 경로(증명된 per-file 이동)는 한 줄도 바꾸지 않는다.
- per-file 증명 복원(파일 하나하나를 옮기는 규칙 재설계)은 하지 않는다.

## Requirements

- REQ-1: When a project's `.moai/` carries Go markers by `go_markers` but no usable `manifest.json`, the `moai go-state-plan` preview shall offer the recovery route instead of the nothing-is-proven dead end: preserve the whole `.moai/` under the Go backup name (`.moai-backup`, or `.moai-backup-<UTC>` when that name is taken), plan a fresh `.moai/`, and plan copying the user-data folders (`USER_DATA_FROM`) from the backup into it. · failure: none — the preview cannot itself fail.
- REQ-2: When the recovery route is offered or applied, the same fail-closed guards as the proven route shall hold: a settings file that names `.moai/` keeps the folder refused, a git worktree registered under `.moai/` or a nested checkout under it refuses the route, and an unreadable walk verdict refuses it. · failure: none — a refusal is the outcome.
- REQ-3: When the recovery plan is applied, the apply shall leave the project with its original `.moai/` preserved whole in the backup area, a fresh `.moai/` holding the user-data folders copied from that backup by the same rules the proven apply uses, and the `.claude/` v3 files listed untouched. · failure: none — the apply is the outcome.
- REQ-4: When the recovery apply has run, the next `/moai update` on the project shall reach `all_unchanged`. · failure: none — the update is measured by its own run.
- REQ-5: When the recovery apply has run, the revert (`go-state-revert-plan` and its apply) shall restore the original `.moai/` byte for byte from the backup. · failure: none — the revert is the outcome.
- REQ-6: When the update plan or `state_write_stop` would today answer blocked or a bare refusal for this state, they shall name the recovery route as the next step instead. · failure: none — the guidance cannot itself fail.

## Acceptance

- AC-1 (REQ-1, REQ-3): manifest 없는 v3 프로젝트의 미리보기가 회복 경로를 내고, 적용이 `.moai-backup` 보존·새 `.moai/`·사용자 데이터 복사를 실제로 해요 · verify: `cargo test --locked --offline --test go_state_no_manifest_cli`
- AC-2 (REQ-4): 적용 뒤 `/moai update`가 all_unchanged까지 가요 · verify: `cargo test --locked --offline --test go_state_no_manifest_cli`
- AC-3 (REQ-5): 되돌리기가 원래 `.moai/`를 바이트 단위로 돌려놔요 · verify: `cargo test --locked --offline --test go_state_no_manifest_cli`
- AC-4 (REQ-6): blocked 대신 이 길을 안내하는 문장이 미리보기와 갱신·런처 안내에 나와요 · verify: `cargo test --locked --offline --test go_state_no_manifest_cli`
- AC-5 (REQ-2): 설정 참조·워크트리·중첩 체크아웃이 있으면 회복 경로도 같은 이유로 거절돼요 · verify: `cargo test --locked --offline --test go_state_no_manifest_cli`

## Scope

- write: `src/go_state.rs`(no-manifest 경로), `src/project_update.rs`(안내), `src/ops/project_apply.rs`(안내), `src/launcher_init.rs`(`state_write_stop` 안내), `tests/go_state_no_manifest_cli.rs`(신설), `.moai/specs/SPEC-20261210-v3-no-manifest/`
- read-only: `src/state_root.rs`(go_markers), `src/migrate.rs`(선례), `src/go_settings_clean.rs`(참조 판정)
- forbidden: 게이트 완화(fail-closed 보호 약화), manifest가 읽히는 경로의 동작 변경, `.claude/` v3 파일 이동·수정, Python 실행

## Plan

1. SPEC 커밋(이 파일) → 승인 요청(digest) → 승인 대기. 승인 전 구현 커밋 없음.
2. `src/go_state.rs`: manifest가 없을 때 `go_markers`가 표식을 찾으면 checked를 표식으로 열고, per-file 항목 대신 통째 백업·새 `.moai/`·사용자 데이터 복사 항목을 내는 no-manifest 경로를 계획에 더한다. fail-closed 보호(설정 참조·워크트리·중첩 체크아웃)는 그 경로에서도 검사한다.
3. `src/project_update.rs`의 go 브랜치 blocked 문장과 `src/launcher_init.rs` `state_write_stop`, `src/ops/project_apply.rs`의 안내를 회복 경로로 바꾼다.
4. `tests/go_state_no_manifest_cli.rs`: 카드 기준 1~4와 REQ-2의 거절을 픽스처 v3 프로젝트로 박는다.
5. `cargo fmt --all` → `moai check affected` 맨 채로 → SPEC Result → `card submit`.

## Risks

- 표식만으로 "v3라고" 판단하는 것은 manifest 증명보다 약하다: 통째 백업이 원본을 전부 보존하고 되돌리기가 바이트 단위로 돌려놓는 것이 답보다, fail-closed 보호가 그대로라 손실 경로가 없다.
- 사용자 데이터 복사 규칙을 proven 경로와 공유하므로 그 규칙의 변경이 없어야 한다: 테스트가 같은 규칙인 것을 못박는다.
- 새 `.moai/`가 비어 보일 수 있다(사용자 데이터 폴더만): 이후 `/moai update`가 v4 구조를 채운다(기준 2가 잠근다).

## Interview

- Q1: 리더 기본값(통째 백업 → 새 `.moai/` → 사용자 데이터 복사, `.claude/`는 목록만, 미리보기 먼저·되돌리기 가능)을 그대로 승인할 것인가? → A: 승인. 위임 결정 131과 사용자 결정 184("v3 이전 🔴 다섯 개를 v4 배포를 막는 일로 넣어라")으로 리더가 기록했어요(USER-DECISION C-950 노트 14198, 결정 로그 186; digest sha256:a7dedf29…를 리더가 직접 읽어 확인). REQ-2의 fail-closed 보호 유지와 Non-goals의 unknown 제외도 승인 판단에 들었어요.
- Q2: 이 경로가 게이트를 완화하지 않는 근거는? → A: proven 경로의 fail-closed 보호(설정 참조·워크트리·중첩 체크아웃)를 no-manifest 경로가 그대로 검사하고(REQ-2), 표식 유무와 무관하게 원본은 통째 보존되며 되돌리기가 바이트 단위로 돌려놓는다(REQ-5).

## Result

2026-12-10, 이 워크트리(`.claude/worktrees/c950-v3-no-manifest`, 브랜치 `spec/v3-no-manifest-20261210`, head 1c5d7b09a450c374aa874395f8cb179b545b7e34)에서 측정했어요. `src/go_state.rs`의 계획이 Go 표식(`go_markers`)만으로 no-manifest 경로를 열어요 — manifest가 없거나 읽히지 않아도 `.moai/` 폴더 항목이 생기고(사유: 파일 단위 증명 없음, 폴더 통째 백업 + 새 `.moai/` + 사용자 데이터 사본), fail-closed 보호(설정 참조·워크트리·중첩 체크아웃·state_block)는 proven 경로와 같은 검사를 그대로 돌리고, 증명 없는 루트 명령 파일은 stay로 게이트됐어요(`plan_root_files`의 `unproven_moves` — 텍스트 표식을 가진 파일은 기존 규칙대로 이동). `src/project_update.rs`의 tied 폴백과 `src/launcher_init.rs`의 `state_write_stop` "go" 줄이 blocked·막다른 글 대신 회복 경로를 이름대요; `src/ops/project_apply.rs`는 거절이 그 문장 전체를 싣는 것으로 확인돼 손대지 않았어요. `.claude/` v3 파일은 목록만 있고 이동 없음(no-manifest에서 proven 항목 0).

테스트: `tests/go_state_no_manifest_cli.rs`(신설, 6개 — ac1_route_preview_and_apply, ac2_update_reaches_all_unchanged, ac3_revert_restores_byte_for_byte, ac4_the_guidance_sentence_names_the_route, req2_a_settings_reference_keeps_the_folder, req2_a_worktree_under_moai_keeps_the_folder)와 핀 갱신 둘 — `tests/go_state_cli.rs`(옛 핀 분리: without_a_manifest_or_markers_nothing_moves는 옛 죽음 고정 유지, an_unusable_manifest_offers_the_whole_folder_route는 REQ-1 상태 두 몸통을 라우트로), `tests/project_update_plan_cli.rs`(go_state_tied_blocked는 중첩 체크아웃 홀드로 재고정, the_held_by_note_is_only_for_the_settings_reference_block는 워크트리 홀드 픽스처로 원뜻 보존, 신설 a_go_state_without_a_usable_manifest_gets_the_route_step는 REQ-6).

측정한 검증(명령과 결과 그대로):

1. `cargo nextest run --locked --offline --test go_state_no_manifest_cli` → `Summary [   2.6s] 6 tests run: 6 passed, 0 skipped`, exit 0 (heavy slot)
2. `cargo nextest run --locked --offline --no-fail-fast --test go_state_cli --test project_update_plan_cli` → `Summary [  60.814s] 160 tests run: 160 passed, 0 skipped`, exit 0 (heavy slot)
3. `cargo clippy --offline --locked --all-targets -- -D warnings` → exit 0 (heavy slot, 최종 트리)
4. `cargo fmt --all` → 변경 없음

- AC-1: met — 위 1번 — 미리보기 라우트 + 적용 후 `.moai-backup` 통째 보존·새 `.moai/`·specs·memory 사본, 폴더 digest 대조
- AC-2: met — 적용 뒤 `/moai update`가 all_unchanged(ac2_update_reaches_all_unchanged)
- AC-3: met — 되돌리기가 원래 `.moai/`를 바이트 단위 복원(ac3_revert_restores_byte_for_byte, 폴더 digest 대조)
- AC-4: met — 미리보기·갱신·런처 안내에 라우트 문장(ac4_the_guidance_sentence_names_the_route)
- AC-5: met — 설정 참조·워크트리 홀드가 라우트에서도 거절(req2 두 테스트)

not_run: `moai check affected --card` 전체 실행은 위 측정 목록에 없어요 — 이 Result 커밋 뒤 READY 흐름에서 돌려요.

범위 확장: SPEC 파일(카드 스코프 rev 8)과 핀 갱신 파일 둘(rev 10 — 옛 막다른 글 핀이 이 SPEC으로 무효가 된 자리)이 스코프 확장으로 들어왔어요.

승인 경위: 승인 digest는 리더가 직접 읽었어요(USER-DECISION 노트 14198, 결정 로그 186, 2026-12-10 14:05 KST, sha256:a7dedf29…) — 승인 전 구현 커밋은 없어요(SPEC 커밋 뒤 첫 구현 커밋).
