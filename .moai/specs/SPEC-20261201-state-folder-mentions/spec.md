---
id: SPEC-20261201-state-folder-mentions
title: "옛 HOME 상태 폴더 표기를 지금 위치 ~/.moai 로 고치고 새 표기를 막는 스캔 더하기"
status: approved
revision: 1
created: 2026-12-01
approval:
  by: user
  at: 2026-12-01
  basis: "원장 노트 12027(리더 기록): 사용자가 리더 세션의 질문 도구에서 답했어요. 작업 번호만 빼고 적으면, '`~/.moai-cli`뿐 아니라 `$HOME/.moai-cli`, `<home>/.moai-cli`처럼 쓴 표기도 같은 기준으로 고칠까요?'에 '고치기 (추천)', '배포 전 릴리스 노트와, 지금 동작을 설명하는 문서 5개의 표기도 고칠까요?'에 '고치기 (추천)', 이어서 '위 Q1·Q2가 둘 다 고치기일 때 SPEC-20261201-state-folder-mentions 개정 1을 digest sha256:544a717c34b566a8dd16ec61679fb5284f92e6b955ec28dbae01daca0d9800e9 로 승인할까요?'에 '이 digest로 승인 (추천)'. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:544a717c34b566a8dd16ec61679fb5284f92e6b955ec28dbae01daca0d9800e9"
---

# 옛 HOME 상태 폴더 표기를 지금 위치 ~/.moai 로 고치고 새 표기를 막는 스캔 더하기

## Intent

HOME 의 상태 폴더는 `~/.moai` 하나예요(SPEC-20261123-home-state-retire). 그런데 도움말·README·문서·코드 주석과 메시지에는 은퇴한 `~/.moai-cli` 를 지금 쓰는 곳처럼 적은 줄이 남아 있어요(2026-12-01, NeXT `a0585c8144` 에서 `git grep` 으로 확인). 사용자 지시(2026-12-01)는 이 표기를 모두 찾아 고치라는 것이고, 리더 결정(원장 노트 11986)은 줄을 세 부류로 나눠 지금 위치를 말하는 줄만 고치라는 것이에요.

## Docs

- README 네 개와 사용 문서는 사용자 상태가 `~/.moai` 에 있다고 적어요. 옛 폴더로 돌아간다는 설명은 없어져요.
- 옛 폴더를 일부러 말하는 곳(은퇴 명령, 설치 경로의 옛 이름 허용, 상태줄 스크립트의 대체 순서, "건드리지 않는다"는 규칙)은 그대로예요.
- 새 파일이나 새 줄에 옛 표기를 더하면 저장소 테스트가 실패해요.

## Non-goals

- 코드가 해석하는 경로와 동작은 바꾸지 않아요. 글, 주석, 메시지와 그 문구를 기대하는 테스트만 바꿔요.
- 날짜가 박힌 기록은 고치지 않아요: `.moai/specs/`, 저장소에 남은 옛 `.moai-cli/` 폴더, `docs/decisions-*`, `docs/design-review/`, 그리고 아래 표의 (c) 문서.
- 파이썬 파일은 고치지 않아요.
- `CLAUDE.md` 는 고치지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: Every line that names the current place of the HOME state shall name the path under the `.moai` folder of HOME that the resolving code uses.
- REQ-2: Every line that names the earlier folder on purpose shall stay as it is (retire, migration, accepted old install path, fallback order, a rule that forbids touching it, and the tests of those).
- REQ-3: Every dated record shall stay as it is.
- REQ-4: The change shall leave every resolved path and every behaviour as it is.
- REQ-5: A repository scan shall fail with the file name and its count for a file that holds more mentions of the earlier folder than the kept list allows it.
- REQ-6: The scan shall count the three spellings of the earlier HOME folder that decision D-1 lists.
- REQ-7: The scan shall pass over the record folders (`.moai/specs`, `.moai-cli`, `docs/design-review` and the files `docs/decisions-*`) and the build and host folders (`target`, `.git`, `.claude`).

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-7): 저장소의 모든 표기가 남길 목록 안에 있어요. 바꾸기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test state_folder_mentions -E 'test(the_repository_names_the_earlier_home_folder_only_where_the_list_keeps_it)'`
- AC-2 (REQ-5, REQ-6): 목록에 없는 파일의 새 표기와 상한을 넘은 파일이 세 표기 모두에서 실패하고, 상한 이하는 통과해요. · verify: `cargo nextest run --offline --locked --test state_folder_mentions -E 'test(a_new_mention_outside_the_kept_list_fails)'`
- AC-3 (REQ-1, REQ-4): 바꾼 문구를 읽는 테스트와 상태 폴더 가드가 통과해요. · verify: `cargo nextest run --offline --locked --lib --bin moai --test output_names_moai --test help_layout --test path_root_direct_sites --test update_tux_golden --test install_cli --test exe_link_cli`
- AC-4 (REQ-1): 바꾼 경로마다 그 경로를 만드는 코드를 확인한 표가 있고, 도움말과 README 네 개가 HOME 의 `.moai` 폴더를 말해요. · manual: Result 절의 표에서 줄마다 해석 코드의 파일과 줄을 대조해요.

## Scope

- write: `README.md`
- write: `README.ko.md`
- write: `README.ja.md`
- write: `README.zh.md`
- write: `install/README.md`
- write: `docs/rust-product-path.md`
- write: `docs/host-support-matrix.md`
- write: `docs/user-entry-draft.md`
- write: `docs/hooks-generation.md`
- write: `docs/host-live-session-checklist.md`
- write: `docs/local-rc1-kit.md`
- write: `docs/release-notes/2026.11.0-rc.1.md`
- write: `src/audit_clone.rs`
- write: `src/bin_names.rs`
- write: `src/claim.rs`
- write: `src/forge/outbox.rs`
- write: `src/go_settings_clean.rs`
- write: `src/hook_config.rs`
- write: `src/hook_engine.rs`
- write: `src/identity.rs`
- write: `src/install.rs`
- write: `src/key_vault.rs`
- write: `src/layout.rs`
- write: `src/main.rs`
- write: `src/ops/install_inspect.rs`
- write: `src/ops/key_import_apply.rs`
- write: `src/ops/key_import_plan.rs`
- write: `src/ops/key_remove.rs`
- write: `src/ops/key_set.rs`
- write: `src/ops/key_status.rs`
- write: `src/recovery.rs`
- write: `src/session.rs`
- write: `src/update.rs`
- write: `tests/exe_link_cli.rs`
- write: `tests/install_cli.rs`
- write: `tests/layout_cli.rs`
- write: `tests/update_tux_golden.rs`
- write: `tests/state_folder_mentions.rs`
- write: `tests/areas.toml` (shared file, line lease)
- write: `tools/repo_scans.json` (shared file, line lease)
- write: `.moai/specs/SPEC-20261201-state-folder-mentions/spec.md`
- read-only: `src/home_root.rs`
- read-only: `src/lib.rs`
- read-only: `tools/claude-statusline.sh`
- forbidden: `CLAUDE.md`
- forbidden: `docs/design-review/`

## Plan

1. 스캔 테스트를 먼저 써서 지금 저장소에서 실패하는 것을 확인해요.
2. 줄마다 해석 코드를 확인하며 (a) 줄을 고쳐요. README 의 상태 폴더 문단은 문장을 다시 써요.
3. 이름 붙인 GLM 키 작업(SPEC-20261201-glm-key-modes)이 쓰는 파일(`docs/rust-product-path.md`, `src/key_vault.rs`, `src/session.rs`, `src/ops/key_remove.rs`, `src/ops/key_set.rs`, `src/ops/key_status.rs`)은 그 작업이 랜딩한 뒤 tip 을 한 번 머지하고 고쳐요.
4. 남길 목록을 확정하고 `## Result` 에 부류와 함께 적어요.

### 구현하며 바로잡은 분류

- `tests/binary_state_cli.rs`(1줄)와 `tests/no_moai_on_path.rs`(1줄)는 처음 표에서 빠졌어요. 둘 다 옛 설치 경로를 가리키는 shim·상태줄 명령의 테스트라 (b) 예요.
- `tests/smoke_harness_test.py` 는 파이썬이라 고치지 않아요. 파이썬 파일은 네 개예요.
- `tests/install_cli.rs` 는 예시 경로 세 줄만 (a) 로 고쳐요. 옛 폴더에 놓은 실행 파일의 영수증 경로를 확인하는 한 줄은 (b) 예요.
- `docs/host-live-session-checklist.md` 는 "읽지도 쓰지도 않는다" 규칙 줄이라 지금 폴더를 더하고 옛 이름도 남겨요 (b).
- `docs/user-entry-draft.md` 의 GLM 키 파일 줄은 키 이름 작업이 바꾸는 키 순서를 설명해서, 그 작업이 랜딩한 뒤 코드에 맞춰 고쳐요.
- README 네 개는 다른 작업(배포 게이트의 문서와 README)도 쓰고 있어요. 리더 결정(원장 노트 12058)대로 상태 폴더 표기 12줄만 여기서 먼저 고쳐 랜딩하고, 그 작업이 tip 을 머지해 받아요. 옛 폴더로 돌아간다는 설명은 해석 코드(`src/home_root.rs`, `src/home_write.rs`)에 맞춰 쓰기 거절 설명으로 바꿨어요.

### 처음 분류 (구현하며 줄마다 다시 확인해요)

| 부류 | 파일 (`~/.moai-cli` 줄 수) |
| --- | --- |
| (a) 지금 위치를 말해서 고침 | README 4개(각 3), `docs/rust-product-path.md`(24, 다른 표기 1), `docs/user-entry-draft.md`(3), `docs/hooks-generation.md`(2), `docs/host-support-matrix.md`(1), `docs/host-live-session-checklist.md`(1, 두 이름을 함께 적음), `docs/local-rc1-kit.md`(1), `docs/release-notes/2026.11.0-rc.1.md`(1), `install/README.md`(1) |
| (a) 코드 | `src/update.rs`(9줄 중 지금 위치인 줄, 다른 표기 1), `src/install.rs`(4, 다른 표기 2), `src/key_vault.rs`(4), `src/layout.rs`(4, 다른 표기 3), `src/hook_engine.rs`(4), `src/session.rs`(2), `src/main.rs`(2), `src/bin_names.rs`(첫 줄), `src/audit_clone.rs`, `src/claim.rs`, `src/forge/outbox.rs`, `src/hook_config.rs`, `src/identity.rs`, `src/recovery.rs`, `src/ops/install_inspect.rs`, `src/ops/key_*.rs`(5), `src/go_settings_clean.rs`(안내 경로 1, 다른 표기) |
| (a) 테스트 | `tests/exe_link_cli.rs`, `tests/install_cli.rs`(4), `tests/layout_cli.rs`, `tests/update_tux_golden.rs` |
| (b) 옛 폴더를 일부러 말해서 남김 | `CLAUDE.md`, `src/lib.rs`, `src/home_root.rs`(4), `src/help.rs`(은퇴 명령 도움말), `src/bin_names.rs`(둘째 줄: 허용하는 설치 경로), `src/update.rs` 의 옛 이름 허용·옮긴 폴더 줄, `tools/claude-statusline.sh`, `tests/help_layout.rs`, `tests/output_names_moai.rs`, `tests/repo_claude_md.rs`, `tests/home_install_go_retire.rs`, `tests/home_state_retire_cli.rs`, `tests/language_set_cli.rs`, `tests/launcher_glm_key_file.rs`, `tests/update_backup_replace.rs`, `tests/update_cli.rs`, `tests/update_keys_cli.rs`, `tests/update_moved_receipts.rs` |
| (c) 날짜 기록이라 남김 | `docs/2383-statusline-switch-design.md`, `docs/claude-md-rule-provenance.md`, `docs/github-plan-proposal.md`, `docs/home-layout-p09.md`, `docs/key-vault-design-2026-11-10.md`, `docs/lane-loop-contract.md`, `docs/later.md`, `docs/product-naming-inventory.md`, `docs/session-hub-research-2026-11-08.md`, `docs/worktree-strategy-2026-11-10.md`, `tests/fixtures/atlas/source_snapshot.json` |
| 파이썬이라 고치지 않음 | `tests/claude_statusline_wrapper_test.py`, `tests/install_script_test.py`, `tools/smoke/smoke.py` |

`docs-site`, `skills`, `templates`, `agents` 에는 `~/.moai-cli` 줄이 없어요.

## Risks

- 은퇴하지 않은 동작(옛 이름 허용)을 지금 위치로 잘못 고치면 문서가 코드와 달라져요. 줄마다 해석 코드를 확인하고 AC-4 의 표로 남겨요.
- `src/go_settings_clean.rs` 의 안내 경로를 바꾸면 HOME 을 보지 못했을 때 출력하는 글이 달라져요.
- 이름 붙인 GLM 키 작업과 같은 파일을 고쳐요. 그 작업이 늦어지면 이 작업의 제출도 늦어져요.
- 스캔의 상한은 파일 단위라서, 남긴 줄을 지우고 같은 파일에 새 줄을 더하면 통과해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 세 표기 `~/.moai-cli`, `$HOME/.moai-cli`, `<home>/.moai-cli` 를 같은 규칙으로 고치고 스캔해요 (대안: `~/` 표기만) | 사용자 지시 "표기 되어 있는 거 모두"이고 같은 폴더예요. 사용자 확인이 필요해요 | 스캔과 수정 대상에서 두 표기를 뺌 |
| D-2 | 날짜가 박혔거나 폐기·측정 기록인 문서는 남겨요 (표의 (c)) | 리더 결정, 원장 노트 11986 | 문서를 고치고 목록에서 뺌 |
| D-3 | 배포 전 릴리스 노트와 지금 동작을 설명하는 문서 다섯 개는 고쳐요 (대안: 기록으로 보고 남김) | 읽는 사람이 지금 위치로 읽어요. 사용자 확인이 필요해요 | 목록으로 옮기고 원래 글로 되돌림 |
| D-4 | 파이썬 파일 세 개는 고치지 않고 목록에 남겨요 | 사용자 Python 금지 규칙, 노트 11986 | 해당 없음 |
| D-5 | 스캔은 파일별 상한이에요. 늘면 실패하고 줄면 통과해요 (대안: 정확히 일치) | `tests/path_root_direct_sites.rs` 와 같은 방식이에요 | 정확히 일치로 바꿈 |
| D-6 | 바뀌는 경로에 audit floor 2 경로(`src/home*`, `src/hook*`, `src/update`, `src/install`, `src/key_vault`)가 있어 승인한 SPEC 과 전체 리뷰로 다뤄요 | audit 계약의 floor 목록이에요 | 해당 없음 |

## Interview

- Q1: 이 작업을 왜 열었나요? → A: 사용자가 2026-12-01 에 `~/.moai-cli` 표기를 모두 찾아 고치라고 지시했고, 리더가 부류 규칙을 노트 11986 에 정했어요.
- Q2: D-1 과 D-3 은? → A: 원장 노트 12027(리더 기록)에 따르면 사용자가 둘 다 고치기를 골랐고 개정 1 을 승인했어요. 레인은 그 선택을 직접 보지 않았어요.
