---
id: SPEC-20261129-windows-type-check
title: "The crate type-checks and passes clippy for the Windows target without changing Unix behaviour"
status: approved
revision: 1
created: 2026-11-29
approval:
  by: user
  at: 2026-11-29
  basis: "사용자가 리더 대화의 질문에서 고른 답(리더의 카드 노트 11280): \"승인 (추천)\", 대상 SPEC-20261129-windows-type-check head 9877238e84(파일 sha256 de3357937856), 기본값 셋과 세 조각 순서 포함. smoke 기준은 \"not_run으로 두고 열어 두기 (추천)\". 레인 moai-adk-agent-kenan 이 리더 요청으로 그 노트를 옮겨 적었어요"
  digest: "sha256:7b4385979b2b4601c53492729475ca86d851291ba5f638b6bcc1f54ca4fbfbac"
---

# The crate type-checks and passes clippy for the Windows target without changing Unix behaviour

## Intent

base `1b0bdffc92` 에서 Windows 타입 체크가 실패해요(`cargo check --tests --target x86_64-pc-windows-msvc`, exit 101, lib 오류 29건). `cfg(unix)` 없이 컴파일되는 unix 전용 코드 때문이에요. 릴리스 PR 의 Windows 잡은 이 상태에서 통과할 수 없어요. 이 SPEC 은 Windows 타깃이 컴파일되고 clippy `-D warnings` 를 통과하게 해요. unix 의 동작은 바꾸지 않고, unix 에만 있는 안전장치가 필요한 쓰기·삭제는 다른 타깃에서 거절해요.

## Interview

- Q1: HOLD 는요? → A: 사용자가 풀었어요(카드 노트 11256, 2026-11-29, "HOLD 풀고 고치기").
- Q2: tier 는요? → A: 2 예요. 바뀌는 경로가 tier 2 floor(`src/update`, `src/home`, `src/hook`, `src/key_vault`, `src/go_state`, `src/go_settings`, 체크 도구)이고 HOME 을 지우는 `tidy` 를 건드려요(리더 확인 2026-11-29).
- Q3: Windows 에서 `tidy` 는요? → A: 지원하지 않음으로 거절해요(fail closed). 리더가 기본안에 동의했고, 사용자는 이 SPEC 승인으로 정해요.
- Q4: `src/update_tidy.rs` 는요? → A: `SPEC-20261128-home-tidy-update-step` 의 작업이 지금 쓰고 있어서, 그 작업이 랜딩한 뒤의 조각으로 해요(리더 결정 2026-11-29).
- Q5: 카드 제목의 smoke harness imports 는요? → A: `tools/smoke/smoke.py` 는 Python 이라 고치지 않아요(사용자 명령 2026-11-25). 그 부분은 `unknown` 으로 남겨요.

## Non-goals

- Windows 에서 `tidy` 의 적용·복원이나 hook 영수증 로그를 새로 구현하는 일.
- 링크·실행 확인. 이 SPEC 의 Windows 결과는 타입 체크와 clippy 뿐이에요. 실제 Windows 실행은 원격 CI(push 필요)가 확인해요.
- `tools/smoke/**` 와 Python.
- `allow()` 로 경고를 덮는 일. `cfg` 로 필요한 타깃에만 컴파일해요.

## Requirements

- REQ-1: When the crate is checked for `x86_64-pc-windows-msvc` with every target, the compile shall exit 0. · failure: none — the compile result itself is the report
- REQ-2: When clippy runs for `x86_64-pc-windows-msvc` over every target with `-D warnings`, it shall exit 0, with no new `allow` attribute. · failure: none — the clippy result itself is the report
- REQ-3: While the target is Unix, the tidy operations, the user-level lock, the hook receipt log and the session start lines shall behave as at the base. · failure: none — no Unix code path is rewritten except the lock call, which stays the same `flock`
- REQ-4: IF the target is not Unix, THEN `tidy-apply`, `tidy-restore` and the update's tidy apply shall answer that tidy writes are not supported, reading and writing nothing for it.
- REQ-5 (REQ-4): IF the target is not Unix, THEN the update's tidy step shall refuse at its check before any write, with no `tidy` key in the preview. This is the slice after the open work on `src/update_tidy.rs` has landed. · failure: the update stops before writing
- REQ-6: IF the target is not Unix, THEN the hook entry shall write no receipt log, naming that in its error line.
- REQ-7: IF the target is not Unix, THEN session start shall not report the `reference-transaction` hook as not executable. · failure: none — the line is only left out

## Acceptance

- AC-1 (REQ-1): the Windows type check of every target exits 0, with stand-in `CC`/`AR` programs on this Mac · verify: `cargo check --locked --all-targets --target x86_64-pc-windows-msvc`
- AC-2 (REQ-2): Windows clippy over every target exits 0 and the diff adds no `allow` · verify: `cargo clippy --locked --all-targets --target x86_64-pc-windows-msvc -- -D warnings`
- AC-3 (REQ-3): the existing tidy tests pass on Unix · verify: `cargo test --locked --test home_tidy_cli`
- AC-4 (REQ-4, REQ-5, REQ-6, REQ-7): the non-Unix answers · verify: `unknown: no Windows run on this machine; the type check and a read of the non-Unix branches are the evidence until a Windows CI run`
- AC-5 (REQ-1): the smoke harness runs or skips with a reason on Windows · verify: `unknown: tools/smoke/smoke.py is Python and is not edited`

## Scope

조각 1(컴파일):
- write: `src/tidy/**`, `src/user_assets.rs`, `src/hook_entry.rs`, `src/hook_session_start.rs`, `src/key_vault.rs`, `src/card/dispatch.rs`, `src/go_residue_apply.rs`, `src/project_id.rs`, `tests/repo_scans_cli.rs`, `tests/card/goal_block_cli.rs`

조각 2(clippy `-D warnings`):
- write: `src/agents_local_merge.rs`, `src/audit_prep.rs`, `src/ops/improve_note.rs`, `src/card/export_dir.rs`, `src/check_affected.rs`, `src/check_affected/tmp.rs`, `src/check_fast.rs`, `src/edit_diagnostics.rs`, `src/git_hooks/mod.rs`, `src/go_settings_clean.rs`, `src/go_state.rs`, `src/headless_run.rs`, `src/home_install_apply.rs`, `src/home_retire.rs`, `src/home_state_retire.rs`, `src/hook_guards.rs`, `src/hooks.rs`, `src/host_wake.rs`, `src/index.rs`, `src/project_check.rs`, `src/project_update/claude_md.rs`, `src/settings_write.rs`, `src/star_ask.rs`, `src/statusline/orca.rs`, `src/statusline/state.rs`, `src/update_hooks.rs`, `src/update.rs`
- write: `tests/audit_gate_cli.rs`, `tests/audit_prep_cli.rs`, `tests/build_number_cli.rs`, `tests/card/claim_timeout_cli.rs`, `tests/card/claim_verify_cli.rs`, `tests/card/dispatch_cli.rs`, `tests/card/forge_cli.rs`, `tests/card/queue_query_cli.rs`, `tests/generation_native_role_link.rs`, `tests/git_env_scrub.rs`, `tests/home_style_cli.rs`, `tests/lane_safe_to_reset.rs`, `tests/launcher_retire_role_flags.rs`, `tests/project_lsp_plugins_cli.rs`, `tests/prop_scope_paths.rs`, `tests/reports_move_cli.rs`, `tests/session_registry_owner_id.rs`, `tests/skills_legacy_cli.rs`, `tests/star_ask_cli.rs`, `tests/statusline_counts_refresh.rs`, `tests/worktree_cleanup_triggers.rs`

조각 3(`SPEC-20261128-home-tidy-update-step` 의 남은 작업이 랜딩한 뒤):
- write: `src/update_tidy.rs`, `tests/home_tidy_cli.rs`

공통:
- write: `.moai/specs/SPEC-20261129-windows-type-check/**`
- forbidden: Python, `tools/smoke/**`, the real HOME, any push, tag or release

## Plan

1. 조각 1: unix 전용 코드를 `cfg(unix)` 로 두고, `tidy` 의 `apply`·`archive`·`restore` 는 unix 에서만 빌드하고 다른 타깃에는 같은 이름의 거절 모듈을 둬요. `inventory`·`plan`(읽기 전용)은 모든 타깃에서 빌드해요. 사용자 잠금은 `std::fs::File::try_lock` 으로 바꿔요(Linux·macOS 에서 같은 `flock(LOCK_EX|LOCK_NB)`, 1.94.1 std 소스에서 읽음).
2. 조각 2: unix 에서만 쓰는 항목을 `cfg(unix)` 로, Windows 에서만 안 쓰는 `mut`·import 는 해당 갈래로 옮겨요.
3. 조각 3: `src/update_tidy.rs` 의 check 거절과 preview 숨김.
4. 조각마다 Windows 타입 체크·clippy 와 unix 의 `moai check affected --card` 를 돌려요.

## Risks

- unix 동작이 바뀔 위험: unix 쪽은 `cfg` 표시와 함수로 옮기기만 해요. 잠금 호출만 std 로 바뀌고 시스템 호출은 같아요.
- Windows 갈래는 이 Mac 에서 실행해 볼 수 없어요. 거절 갈래는 읽기와 타입 체크가 근거예요.
- 조각 2 의 파일 여러 개를 다른 카드도 고칠 수 있어요. 머지 충돌은 랜딩 때 풀어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `tidy` 의 쓰기 모듈은 unix 에서만 빌드하고 다른 타깃은 거절 | 링크를 안 따라가는 열기·모드가 unix 기능이고, 지우는 도구는 fail closed 가 맞아요(`internal/destructive-ops`) | `cfg` 를 지우고 Windows 구현을 더해요 |
| D-2 | hook 영수증 로그는 unix 밖에서 안 써요 | `O_NOFOLLOW` 없이 쓰면 링크를 따라갈 수 있어요 | Windows 의 reparse point 처리를 더해요 |
| D-3 | smoke harness 는 이 SPEC 에서 안 해요 | Python 금지(사용자 명령 2026-11-25) | Python 이관 뒤에 해요 |

## Result

2026-11-29, macOS, 레인 `moai-adk-agent-kenan`, 브랜치 `spec/windows-type-check-20261129`. 조각 1(`54ec7eab61`), 조각 2(`641815ec0f`), 조각 3(`e1139a2a07`)을 한 번에 제출해요. 아래 결과는 tip `ea20f28f24` 를 머지한 `e019a1432b` 에서 확인했어요. 그 머지에서 `src/home_install_apply.rs` 는 tip 이 지운 대로 삭제했어요(조각 2 가 넣은 `cfg` 갈래도 함께 없어져요).

바뀐 것
- 조각 1: `tidy` 의 `apply`·`archive`·`restore` 는 unix 에서만 빌드하고 다른 타깃에는 "지원하지 않음" 으로 거절하는 `apply`·`restore` 를 뒀어요. hook 영수증 로그는 unix 밖에서 안 쓰고, session start 는 unix 밖에서 실행 비트를 보고하지 않아요. 사용자 잠금은 `std::fs::File::try_lock` 이에요. unix 전용 테스트에 `cfg(unix)` 를 붙였어요.
- 조각 2: unix 에서만 쓰는 항목·import·테스트 도우미에 `cfg(unix)` 를 붙이고, 한 타깃에서만 바꾸는 바인딩은 그 갈래에서만 `mut` 예요. `allow` 는 더하지 않았어요. `tidy::open_moai`(`src/tidy/**`)도 이때 붙였어요. `tests/audit_prep_cli.rs` 는 파일 전체가 unix 전용이 됐어요(그 파일의 테스트는 원래 모두 unix·macOS 전용이었어요). unix 빌드에서 빠진 테스트는 없어요.
- 조각 3: tidy 쓰기가 없는 타깃에서는 `update` 의 preview 에 `tidy` 단계가 없고, pick 은 check 에서 아무것도 읽거나 쓰기 전에 거절해요(`src/update_tidy.rs`).

Windows 결과는 이 Mac 에서 가짜 `CC`/`AR` 로 한 타입 체크와 clippy 뿐이에요. Windows 의 링크·실행은 not_run 이고 push 뒤 원격 CI 가 확인해요.

- AC-1: met — `cargo check --locked --all-targets --target x86_64-pc-windows-msvc` exit 0
- AC-2: met — `cargo clippy --locked --all-targets --target x86_64-pc-windows-msvc -- -D warnings` exit 0, diff 에 새 `allow` 없음
- AC-3: met — `cargo test --locked --test home_tidy_cli` exit 0, 84개 통과
- AC-4: met — 근거는 Windows 타입 체크와 비 unix 갈래 읽기, REQ-5 는 플래그를 끈 단위 테스트 `a_target_without_tidy_writes_shows_no_step_and_refuses_the_pick`(Mac 에서 통과). Windows 실행은 not_run
- AC-5: not_run — smoke harness 는 Python 이라 고치지 않아요(사용자 결정, 카드 노트 11280)

남은 일: 원격 Windows 실행, smoke harness 의 Rust 이관 뒤 AC-5.
