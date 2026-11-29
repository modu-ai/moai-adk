---
id: SPEC-20261129-retire-moai-cli-name
title: "남은 moai-cli 이름 없애기: 안내 글, Cargo 패키지와 실행 파일, crate 경로를 moai 하나로"
status: draft
revision: 1
created: 2026-11-29
parent: SPEC-20261121-moai-name
---

# 남은 moai-cli 이름 없애기: 안내 글, Cargo 패키지와 실행 파일, crate 경로를 moai 하나로

## Intent

사용자 결정: "moai-cli는 더이상 사용하지 않는다"(원장 노트 10487), 그리고 "지금 시작, 패키지 이름까지"(노트 11428). 설치 모양은 자식 SPEC `SPEC-20261127-installed-binary-name-moai` 가 이미 바꿨어요. 이 SPEC 은 그 SPEC 이 Non-goals 로 남긴 것을 맡아요: 부모 `SPEC-20261121-moai-name` 의 조각 5(패키지·실행 파일), 조각 6 의 아카이브 이름, 조각 10(crate 경로), 그리고 개발 문서의 명령 이름이에요. 두 SPEC 은 고치지 않아요.

### 지금 상태 (base `ea20f28f24`, 2026-11-29 에 코드와 파일을 읽어서 확인; 테스트는 이 초안에서 실행하지 않았어요)

| 항목 | 상태 |
| --- | --- |
| 새 설치가 `bin/moai-cli` 를 만드는지 | 안 만들어요: `install/install.sh` `place()` 는 `bin/moai` 하나만 복사해요 |
| `moai update` 가 `bin/moai-cli` 를 만드는지 | 안 만들어요: `src/bin_names.rs` 는 `bin/moai` 만 있으면 `unchanged` 이고, 이미 있는 `moai-cli` 는 `left_in_place` 로 나열만 해요 |
| 스킬·템플릿·README·도움말 | `tests/shipped_text_never_runs_moai_cli.rs` 가 지켜요. `docs/` 는 읽지 않아요 |
| `docs/` 의 안내 문서 | `moai-cli <명령>` 이 남아 있어요 (`rust-product-path.md`, `local-rc1-kit.md`, `hooks-generation.md` 등) |
| `Cargo.toml` | 패키지 `moai-cli`, `[[bin]] moai-cli`(`src/main.rs`)와 `[[bin]] moai`(`src/bin/moai.rs`) 두 개 |
| crate 경로 `moai_cli` | `src/`·`tests/`·`Cargo.toml` 등에서 `moai_cli::` 2985 곳, 이 이름이 있는 `src/`·`tests/` 파일 635 개. `docs/rust-product-path.md` 에 `moai_cli::` 가 119 줄 있고 테스트가 그 문서를 읽어요 |
| 설치 스크립트의 내려받는 이름 | `moai-cli-<target>.tar.xz` / `.zip` |
| 원격 릴리스 | 2026-11-29T10:49:12Z 에 GET 으로 읽기: 태그 `moai-adk-v*` 0 개, `moai-cli-v*` 0 개. `release.yml` 은 아무것도 올리지 않아요 |

따라서 카드 기준 1 은 지금 동작이 이미 맞아 보이고(기존 테스트로 확인해요, AC-1·AC-2), 남은 일은 기준 2 의 `docs/` 와 기준 3 이에요.

### 조각

한 SPEC, 세 조각이고 이 순서로 구현해요. 착지는 리더가 정하고, 중간 조각의 착지는 `--keep-open` 이에요.

| 조각 | 내용 | 요구 | 충돌 |
| --- | --- | --- | --- |
| A | 안내 문서의 명령 이름과 스캔 범위, 기준 1 확인 | REQ-1, 2, 3 | 작아요 |
| B | Cargo 패키지·실행 파일 이름, 그 이름을 읽는 도구·CI·설치 스크립트 | REQ-4, 5, 6, 7 | 중간 (도구와 CI) |
| C | crate 경로 `moai_cli` → `moai` | REQ-8, 9 | 커요: 열린 가지 대부분과 부딪쳐요. 리더가 레인을 멈춘 때에만 해요 |

## Interview

- Q1: 지금 시작하고 패키지 이름까지 바꿀까요? → A: 네 — "지금 시작, 패키지 이름까지" (노트 11428, 리더가 사용자 말을 옮김).
- Q2: 영수증의 `product: "moai-cli"` 값도 바꿀까요? → A: 아직 안 물었어요. 기본값: 그대로 둬요 (D-1).
- Q3: crate 경로(조각 C)를 이 카드에서 함께 할까요? → A: 아직 안 물었어요. 기본값: 함께 하되 마지막에, 레인을 멈춘 때에 해요 (D-2).
- Q4: 릴리스 아카이브 이름도 `moai-<target>` 으로 바꿀까요? → A: 아직 안 물었어요. 기본값: 바꿔요 (D-3).
- Q5: 지난 기록 문서의 `moai-cli` 는 그대로 둘까요? → A: 아직 안 물었어요. 기본값: 그대로 둬요 (D-4).

## Non-goals

- 이미 사용자 기계에 있는 `bin/moai-cli`, `path/moai-cli` 링크: 지우거나 옮기거나 다시 만들지 않아요. 보고만 해요.
- 옛 설치를 알아보고 읽는 코드의 `moai-cli` 는 남겨요: `bin_names.rs` 의 남은 파일 목록, `update.rs` 의 옛 영수증 찾기, `install.rs` 의 세대 판별과 PATH 확인, `switch.rs` 의 옛 대상, `go_settings_clean.rs`, `hooks.rs` `LEGACY_BINARY`, `status_line.rs` 의 옛 값, `tools/claude-statusline.sh` 의 옛 링크 읽기, 설치 스크립트가 아카이브 안의 `moai-cli` 를 받는 줄.
- 기록·식별 문자열: 영수증 `product` 값(D-1), `update.rs` 의 `PERMISSION`, 표식 `.moai/moai-cli.json`, 보관 폴더 `moai-cli-<UTC>`, 임시 폴더 접두사, 옛 heavy-slot 캐시 폴더 읽기 (부모 SPEC 의 D-8, D-10, D-17).
- 키 볼트 유도선: 바꾸지 않고 볼트 내용을 열지 않아요 (부모 D-4, guarded).
- 상태 폴더 `.moai-cli/` (부모 조각 7).
- Python 파일: 고치지도 실행하지도 않아요. `moai-cli` 실행 파일을 부르는 Python 파일 일곱 개는 조각 B 뒤 원격 CI 에서 실패할 수 있어요 (Risks).
- 실제 HOME 설치, 릴리스, 태그, 푸시, GitHub 규칙 변경.

## Requirements

- REQ-1: When MoAI installs or updates, it shall create no file or link named `moai-cli`, with a launcher that works from `bin/moai` alone · failure: none — an existing `moai-cli` is reported and left byte for byte as it is.
- REQ-2: The living guides under `docs/` shall name `moai` as the command to run and never `moai-cli` · failure: the repository scan names the file and line.
- REQ-3: Where a living guide spells `moai-cli` as history or as a path to report, the scan shall allow that phrase only with a stated reason · failure: a row that matches no line fails the scan.
- REQ-4: The Cargo manifest shall declare the package `moai` with exactly one binary target, `moai`, built from `src/main.rs` · failure: a second binary target or the earlier name fails the repository test; until slice C the library target keeps the name `moai_cli`.
- REQ-5: When a check tool needs the binary or package name of the checked tree, it shall read it from that tree's `Cargo.toml` · failure: none — a tree whose name cannot be read is reported with the reason and no check is skipped silently; one installed build can then check a branch cut before the rename and one cut after it.
- REQ-6: When a tool reads nextest test ids, it shall accept the prefix of both names · failure: none — an id of either spelling is parsed the same way.
- REQ-7: When an install script builds the download address, it shall name the archive `moai-<target>.tar.xz` (`.zip` on Windows) · failure: none — a missing archive stops at the download before anything is written.
- REQ-8: The Rust code with its tests and living guides shall spell the library crate only as `moai`, with no `moai_cli` path left · failure: the repository scan names the file and line.
- REQ-9: When slice C replaces the crate path, it shall change only that identifier · failure: none — any other changed byte in that commit is a finding of the audit.

## Acceptance

- AC-1 (REQ-1): 새 설치는 `bin/moai` 만 두고 `bin/moai-cli` 를 만들지 않아요 · verify: `cargo test --locked --test install_cli ac1_ -- --nocapture`
- AC-2 (REQ-1): `moai update` 의 이름 단계는 어느 상태에서도 `bin/moai-cli` 를 만들지 않고, 이미 있는 것은 나열만 하고 그대로 둬요 (임시 HOME) · verify: `cargo test --locked --test bin_names_cli -- --nocapture`
- AC-3 (REQ-2, REQ-3): 저장소 스캔이 아래 D-4 의 안내 문서도 읽고, 허용 목록 밖의 `moai-cli` 가 없어요 · verify: `cargo test --locked --test shipped_text_never_runs_moai_cli -- --nocapture`
- AC-4 (REQ-4): `Cargo.toml` 의 패키지 이름이 `moai` 이고 실행 파일이 `moai` 하나이며 `src/bin/moai.rs` 가 없어요 (`tests/shipped_text_never_runs_moai_cli.rs` 에 더하는 테스트) · verify: `cargo test --locked --test shipped_text_never_runs_moai_cli cargo_names_are_moai -- --nocapture`
- AC-5 (REQ-5): 이름이 옛것인 픽스처 트리와 새것인 픽스처 트리에서 `check affected --list` 가 각 트리의 이름으로 `--bin` 을 만들고, 이름을 읽지 못하는 트리는 그 이유를 말해요 · verify: `cargo test --locked --lib binary_name_follows_the_checked_tree -- --nocapture`
- AC-6 (REQ-6): 두 접두사의 nextest 줄에서 같은 실패·플레이키 목록을 읽어요 · verify: `cargo test --locked --lib nextest_ids_of_both_names -- --nocapture`
- AC-7 (REQ-7): 임시 HOME 에서 `file://` 가짜 릴리스의 `moai-<target>` 아카이브를 `install.sh` 가 설치하고, 릴리스 워크플로우의 검사 단계가 `moai` 만 읽어요 · verify: `cargo test --locked --test install_cli archive_is_named_moai -- --nocapture`
- AC-8 (REQ-4, REQ-5, REQ-6, REQ-7): `release.yml`, `ci.yml`, `tools/self_check.sh`, `tools/smoke/run.sh`, `scripts/benchmark.sh`, `tools/local-rc1-isolation.sh`, `tools/repo_scans.json` 이 옛 실행 파일 이름으로 빌드하거나 실행하지 않아요 · verify: `cargo test --locked --test shipped_text_never_runs_moai_cli build_tools_name_moai -- --nocapture`
- AC-9 (REQ-8): 추적하는 `src/`, `tests/`(Python 제외), `Cargo.toml`, `build.rs`, 안내 문서에 `moai_cli` 가 없어요 · verify: `cargo test --locked --test shipped_text_never_runs_moai_cli crate_path_is_moai -- --nocapture`
- AC-10 (REQ-9): 조각 C 의 diff 에서 `moai_cli` 를 `moai` 로 되돌려 읽으면 바뀐 줄이 base 와 같아요(예외는 `Cargo.toml` 의 `[lib]` 고정 삭제) · manual: 감사자가 diff 를 이 규칙으로 비교해요.
- AC-11 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5, REQ-6, REQ-7, REQ-8, REQ-9): SPEC 검사를 통과해요 · verify: `moai spec check SPEC-20261129-retire-moai-cli-name`

## Scope

- write (조각 A): 이 SPEC 폴더, `docs/rust-product-path.md`, `docs/local-rc1-kit.md`, `docs/hooks-generation.md`, `docs/claude-owned-update.md`, `docs/support-matrix.md`, `docs/e2e-matrix.md`, `docs/ci-rc-ci-spec.md`, `docs/release-attestation.md`, `docs/release-notes/2026.11.0-rc.1.md`, `tests/shipped_text_never_runs_moai_cli.rs`, `tests/fixtures/shipped_text_moai_cli/allow.tsv`, `tools/repo_scans.json`
- write (조각 B): `Cargo.toml`, `Cargo.lock`, `src/bin/moai.rs`(삭제), `src/check_affected.rs`, `src/check_flaky.rs`, `src/bundle/verify.rs`, `tests/common/mod.rs`, `MOAI_CLI_BIN` 을 쓰는 `tests/**`, `tests/install_cli.rs`, `install/install.sh`, `install/install.ps1`, `install/README.md`, `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `tools/self_check.sh`, `tools/smoke/run.sh`, `scripts/benchmark.sh`, `tools/local-rc1-isolation.sh`, `.config/nextest.toml`, `.cargo/config.toml`(주석)
- write (조각 C): `src/**`, `tests/**`(Python 제외), `Cargo.toml`, `docs/rust-product-path.md`
- forbidden: `.py` 파일, 승인된 두 SPEC, `.moai-cli/`, `.moai/specs/` 의 다른 SPEC, `docs/design-review/`, 지난 기록 문서(D-4), 키 볼트 코드, 실제 HOME

## Plan

1. 조각 A: 스캔이 읽는 파일에 안내 문서를 더해 먼저 실패를 보고(RED), 문서를 고치고 허용 줄에 이유를 달아요. AC-1·AC-2 는 기존 테스트를 실행해서 기록해요.
2. 조각 B: `[lib] name = "moai_cli"` 를 고정한 채 패키지와 실행 파일 이름을 바꿔요. 이름을 읽는 도구(REQ-5, REQ-6)를 먼저 고치고, 그다음 `Cargo.toml`·`Cargo.lock` 과 CI·설치 스크립트를 한 커밋에 담아요. 설치 스크립트의 아카이브 이름은 패키지 이름과 같은 커밋이에요.
3. 조각 B 의 체크 결과는 그 트리에서 빌드한 `target/debug/moai` 로 받아요(설치된 빌드는 옛 이름을 불러요).
4. 조각 C: 리더가 레인을 멈춘 때에, 그때의 tip 에서 새 워크트리를 만들어 셸 `sed` 로 `moai_cli` → `moai` 만 바꾸고 `[lib]` 고정을 지운 뒤 전체 체크를 한 번 돌려요. Python 은 쓰지 않아요.
5. 착지 뒤 리더가 설치된 빌드를 새 tip 으로 올려요.

## Risks

- 설치된 옛 빌드의 `moai check affected` 는 `--bin moai-cli` 를 불러서, 조각 B 가 착지한 트리에서 실패해요. 착지 직후 설치 빌드를 올려야 하고, 그 전에는 트리에서 빌드한 바이너리로 확인해요.
- `moai-cli` 실행 파일 경로를 쓰는 Python 파일 일곱 개(`tests/build_folder_test.py`, `check_pr_zero_selected_test.py`, `ci_smoke_step_test.py`, `self_check_test.py`, `github_assets_test.py`, `self_audit_run.py`, `smoke_harness_test.py`)는 고칠 수 없어서 원격 CI 에서 실패할 수 있어요. 원격 체크는 착지를 막지 않지만, 조각 B 착지 때 `docs/later.md` 에 한 줄을 남겨요.
- 라이브러리와 실행 파일의 이름이 둘 다 `moai` 일 때 `cargo doc` 이 출력 파일 충돌 경고를 낼 수 있어요(미확인). 조각 C 에서 실행해 보고, 문제면 라이브러리 이름을 정하는 일을 다시 물어요.
- 조각 C 는 열린 가지마다 같은 치환을 다시 해야 해요. 그래서 마지막이고 레인이 멈춘 때예요.
- 중간 조각만 착지할 때 SPEC 닫힘 검사(`--closure`)가 안 한 AC 때문에 거절하면, 리더가 조각을 자식 SPEC 으로 나눠요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 영수증의 `product` 값과 `install::PRODUCT` 는 그대로 둬요 (선택지: (a) 그대로 / (b) `moai` 로 쓰고 두 값을 받기). 기본값: (a) | 사람이 실행하는 이름이 아니라 영수증의 식별 값이에요. (b) 로 새 값을 쓰면 되돌린(known-good) 옛 빌드가 새 영수증을 `invalid` 로 거절해요. `PRODUCT` 는 Cargo 패키지 이름과 별개의 상수예요 | 값을 바꾸고 두 값을 받는 코드를 더하기 |
| D-2 | crate 경로는 이 SPEC 의 마지막 조각이에요 (선택지: 지금 함께 / 마지막에 조용한 창 / 하지 않기). 기본값: 마지막 | 카드 기준 3 이 `moai_cli::` 가 남지 않기를 요구해요. `moai_cli::` 가 2985 곳이라 열린 가지와 부딪쳐요. 부모 SPEC 도 조각 10 을 레인이 멈춘 뒤로 정했어요 | 조각 C 만 빼고 카드 기준 3 을 고치기 |
| D-3 | 아카이브 이름은 `moai-<target>` 이에요 (선택지: 바꾸기 / `moai-cli-<target>` 유지). 기본값: 바꾸기 | 아카이브 이름은 패키지 이름을 따라요(부모 D-23). 공개된 릴리스와 태그가 없어서 옛 이름을 읽는 설치본이 없어요 | 설치 스크립트의 이름 두 줄 되돌리기 |
| D-4 | 고치는 안내 문서는 Scope 조각 A 의 아홉 개예요. 결정 로그(`decisions-2026-11-08.md`), `later.md`, `rule-history.md`, 지난 설계·리허설·목록 문서, `docs/design-review/` 는 그대로 둬요 | 기록은 그때의 이름이 사실이에요 | 목록에 문서를 더하기 |
| D-5 | 새 테스트 파일은 만들지 않고 `shipped_text_never_runs_moai_cli.rs` 에 더해요 | 테스트 영역 표와 스캔 표를 덜 건드려요 | 파일을 나누기 |
| D-6 | 테스트 상수 `MOAI_CLI_BIN` 과 `CARGO_BIN_EXE_moai-cli` 는 `MOAI_BIN` / `CARGO_BIN_EXE_moai` 로 바꿔요. 셸 스크립트의 환경 변수도 `MOAI_BIN` 이에요 | 부모 D-21 이 조각 5 에서 옮기기로 했어요 | 이름 되돌리기 |
