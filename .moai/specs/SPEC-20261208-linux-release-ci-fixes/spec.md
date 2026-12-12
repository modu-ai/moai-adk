---
id: SPEC-20261208-linux-release-ci-fixes
title: "릴리스 CI의 Linux 테스트 50개 실패를 게이트를 바꾸지 않고 고쳐요"
status: approved
revision: 1
created: 2026-12-08
approval: {by: user, at: 2026-12-08, basis: "리더의 USER-DECISION 노트 13598과 결정 로그 104(2026-12-08 12:4x KST): 사용자가 승인했어요. 작성 레인이 head 97dff6731d에서 `moai spec show`가 같은 digest를 내는 것을 읽고 옮겨 적었어요.", digest: "sha256:c791c85c0990aa4b98ad9632479e92ae1a4c3f8fe464d1f74293c1ca2e4c3cb1"}
---

# 릴리스 CI의 Linux 테스트 50개 실패를 게이트를 바꾸지 않고 고쳐요

## Intent

릴리스 CI의 Linux check에서 nextest 11817개 중 50개가 실패해서(run 47935124333, head b5722286d0) 릴리스가 막혔어요. 원인은 여섯 가지였고(러너의 읽을 수 없는 프로세스 38, git 작성자 정보 없음 7, 같은 초의 같은 커밋 1, 실행 중인 실행 파일 고치기 2, 모드 000 폴더 복사 1, shellcheck 1), 이 SPEC은 이미 구현한 수정을 그대로 적어요. 제품의 판정과 게이트는 바꾸지 않아요. 읽는 사람은 릴리스를 확인하는 사람과 다음에 이 테스트를 고치는 작업자예요.

## Docs

- `moai worktree-slot ensure`가 seed의 `target/`을 복사하다 실패하면, 남는 임시 폴더를 지우기 전에 그 안의 폴더에 소유자 권한을 줘요. Linux의 `cp -p`가 모드 000 폴더를 그대로 옮겨서 임시 폴더가 남던 일이 없어져요. 링크는 따라가지 않아요.
- 설치 스크립트(`install/install.sh`)의 동작은 같아요. shellcheck 지시문과 이유 주석만 늘어요.
- 조기 회수와 리더 해제의 판정은 같아요. 테스트 seam은 디버그 빌드에만 있어서 배포하는 바이너리는 그 환경변수를 읽지 않아요.

## Non-goals

- 프로세스 검사의 판정(같은 사용자의 프로세스를 읽을 수 없으면 증명 안 됨)을 바꾸지 않아요.
- 러너의 읽을 수 없는 프로세스가 무엇인지 알아내지 않아요.
- git 작성자 설정이 없는 사용자의 `moai ledger-export`가 실패하는 제품 동작은 바꾸지 않아요.
- Linux에서 실행 중인 실행 파일을 바꾸는 길을 새로 만들지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The Linux process check shall answer unproven when a process of the same user has a working folder it cannot read, unless a test seam of a debug build asks it to skip that process.
- REQ-2: The test seam (`MOAI_TEST_PROCESS_CHECK_SKIP_UNREADABLE=1` for a child process, `skip_unreadable_in_this_thread()` for a call inside the test process) shall react only in a build with debug assertions.
- REQ-3: A build without debug assertions shall not read the seam variable.
- REQ-4: The thread seam shall change no process-wide state.
- REQ-5: The fixtures that make a commit shall give git an author of their own.
- REQ-6: The ledger export tests shall give the export command its author through the environment.
- REQ-7: Two candidates that one run of the cleanup outbox tests makes shall be different commits.
- REQ-8: On Linux the tests `a_changed_binary_falls_back_to_the_full_hash_and_refuses_alike` (Linux refuses a write to a running executable) and `a_same_second_rewrite_still_refuses` (Linux names a renamed-over running executable "(deleted)") shall be reported as ignored with their reason on the attribute.
- REQ-9: On macOS both tests of REQ-8 shall still run.
- REQ-10: When a warm copy of a slot fails or a leftover temporary copy is removed, the slot command shall give the owner read, write and search rights on the copy's folders before it removes the copy. · failure: none — if a right cannot be set, the removal fails as it did before and the leftover stays visible.
- REQ-11: The walk that gives those rights shall not follow a symbolic link.
- REQ-12: The installer script shall carry a per-line shellcheck directive with its reason for each deliberate one-item loop and each `-ef` test.

## Acceptance

- AC-1 (REQ-1): 읽기가 거절되면 seam 없이는 증명 안 됨, seam이 있으면 건너뜀, 사라진 프로세스는 어느 쪽이든 없음이에요 · verify: `cargo test --locked --lib card::early_reclaim`
- AC-2 (REQ-2, REQ-3): 릴리스 빌드의 바이너리에 seam 환경변수 이름이 없어요 · verify: `cargo build --release --locked --bin moai && ! grep -a -q MOAI_TEST_PROCESS_CHECK_SKIP_UNREADABLE target/release/moai`
- AC-3 (REQ-4): `tests/card`에 `set_var`가 없다는 레이아웃 검사가 통과하고 조기 회수 테스트가 통과해요 · verify: `cargo test --locked --test test_area_layout solo_files_stay_top_level_targets` 그리고 `cargo test --locked --test card card_reclaim_early_cli`
- AC-4 (REQ-5): 작성자 설정이 없는 환경을 가정한 픽스처 세 곳이 자기 작성자를 줘요 · verify: `cargo test --locked --test git_hooks_cli lifecycle_a_linked_worktree` 그리고 `cargo test --locked --test leader_lease_renew_cli` 그리고 `cargo test --locked --lib statusline::state::tests::applied_state_of_a_worktree`
- AC-5 (REQ-6): 장부 내보내기 테스트가 통과해요 · verify: `cargo test --locked --test card ledger_export_cli`
- AC-6 (REQ-7): 같은 실행에서 두 번 랜딩하는 outbox 테스트가 통과해요 · verify: `cargo test --locked --test card_cleanup_outbox_cli ac6_a_claimed_worktree`
- AC-7 (REQ-8, REQ-9): macOS에서 두 테스트가 실행되어 통과해요. Linux에서 ignore로 보고되는지는 다음 릴리스 run으로 확인해요(unverified) · verify: `cargo test --locked --test update_identity_cache`
- AC-8 (REQ-10, REQ-11): 복사 실패 뒤 임시 폴더가 남지 않아요. 링크가 가리키는 밖의 폴더는 모드와 내용이 그대로예요(throwaway 실행으로 확인, READY 노트) · verify: `cargo test --locked --test worktree_slot_cli a_failed_warm_fails`
- AC-9 (REQ-12): 설치 스크립트가 문법 검사를 통과하고, Linux 러너의 shellcheck가 통과해요. shellcheck 결과는 다음 릴리스 run으로 확인해요(unverified) · verify: `cargo test --locked --test install_script_cli the_script_parses_as_posix_sh`

## Scope

- write: `src/card/early_reclaim.rs`, `src/statusline/state.rs`, `src/worktree_slot.rs`, `install/install.sh`
- write(테스트): `tests/card/card_leader_release_cli.rs`, `tests/card/card_reclaim_early_cli.rs`, `tests/card/ledger_export_cli.rs`, `tests/card_cleanup_outbox_cli.rs`, `tests/git_hooks_cli.rs`, `tests/leader_lease_renew_cli.rs`, `tests/update_identity_cache.rs`
- write: `.moai/specs/SPEC-20261208-linux-release-ci-fixes/spec.md`
- read-only: `src/ops/ledger_export.rs`, `src/install.rs`, `tools/local_check.sh`, `.github/workflows/candidate-target.yml`
- forbidden: `.moai/project.yaml`, `CLAUDE.md`, `.github/`

## Plan

1. 이 SPEC은 이미 구현한 수정을 적는 문서예요. 승인 digest를 리더가 읽어 사용자에게 물어요.
2. 승인되면 작성 레인이 승인 줄을 옮겨 적고, 독립 리뷰가 SPEC 커밋을 포함한 head를 봐요.
3. 랜딩 뒤 다음 릴리스 run에서 Linux check의 nextest와 shellcheck 결과를 확인해요.

## Risks

- Linux 동작은 이 Mac에서 확인하지 못했어요(unverified). 묶음 C, D, E의 원인은 코드와 로그의 패닉 메시지에서 읽은 추정이에요. 틀리면 다음 릴리스 run에서 같은 테스트가 다시 실패해요.
- seam이 있는 디버그 빌드를 설치해 쓰는 사람이 환경변수를 켜면 프로세스 검사가 읽을 수 없는 프로세스를 건너뛰어요. 배포 빌드는 해당하지 않아요.
- 러너가 아닌 Linux 기계에도 읽을 수 없는 같은 사용자 프로세스가 있으면 제품은 계속 거절해요. 그 일이 실제 사용에서 문제인지는 알지 못해요(unverified).
- REQ-8로 Linux에서 두 가지 검증이 줄어요. 같은 코드 길은 macOS에서만 돌아요.

## Interview

- Q1: 판정은 그대로 두고, 테스트 seam은 디버그 빌드에서만 반응하며, Linux에서 update identity 테스트 두 개를 ignore하는 이 내용을 승인하나요? → A: 승인해요(리더 채팅의 사용자 선택, 결정 로그 104, USER-DECISION 노트 13598).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 프로세스 검사의 판정을 바꾸지 않고 디버그 빌드 전용 테스트 seam으로 풀어요. | 리더의 메시지(게이트를 안 바꾸는 길 먼저)와 작성 레인의 판단 | seam 두 곳과 테스트의 호출을 지워요. |
| D-2 | Linux에서 실행 중인 실행 파일을 고치는 테스트 두 개는 ignore로 표시해요. | 커널이 거절하거나 이름이 바뀌는 길이라 같은 방식으로는 돌 수 없어요(작성 레인의 판단) | 속성을 지워요. |
| D-3 | 모드 000 복사 문제는 테스트가 아니라 제품의 정리 코드를 고쳐요. | 남는 임시 폴더는 사용자에게도 생길 수 있어요(작성 레인의 판단) | `unlock_tree` 호출을 지워요. |
| D-4 | shellcheck 경고는 줄별 지시문으로 풀고 스크립트 동작은 바꾸지 않아요. | 공개 설치 스크립트의 동작 변경을 피해요(작성 레인의 판단) | 지시문을 지우고 구문을 바꿔요. |
