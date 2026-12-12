---
id: SPEC-20261129-retire-moai-cli-name
title: "남은 moai-cli 이름 없애기: 안내 글, Cargo 패키지와 실행 파일, crate 경로를 moai 하나로"
status: approved
revision: 4
created: 2026-11-29
parent: SPEC-20261121-moai-name
approval:
  by: user
  at: 2026-11-30
  basis: "리더 노트 11491 과 11506. 사용자가 리더 세션의 질문 도구에서 \"조각 B에 넣기\"를 직접 골랐고, 그 선택지에는 \"글이 오면 리더가 이 선택과 맞는지 확인해요(다시 여쭤보지 않아요)\"가 들어 있어요. 리더가 초안 head e6f94ebf6e 를 읽고 맞다고 확인했어요(11506). 사용자가 개정 3 의 글을 직접 읽지는 않았어요. D-10 의 순서와 링크 조건, AC-3 정정, path_root_direct_sites 기대 변경은 레인이 정하고 리더가 받아들인 것이에요(11506). 카드 기준 4 를 macOS·Linux 로 읽는 것도 리더의 판단이고 Windows 런처 찾기는 리더가 따로 카드를 열었어요. 개정 1·2 의 내용은 노트 11443 과 11461·11468 의 승인이에요. 레인 hana 가 리더의 요청으로 옮겨 적었어요. 개정 4 는 리더 노트 11638 이에요: 사용자가 리더 세션의 질문 도구에서 \"SPEC-20261129-retire-moai-cli-name 개정 4를 어느 안으로 승인할까요?\"에 \"(a) 고칠 목록에 추가하고 승인 (추천)\"을 직접 골랐고, 선택지 (a) 설명은 이 digest 를 적어요(노트에는 \"개정 4를 digest sha256:3690d7591f5b923aaeaa2166d7cc8450adea7430201dd1407ed356164210caa0로 승인해요. …\"까지 인용돼 있어요). 개정 4 는 D-4 한 줄만 바꿔요. 이 블록은 레인 hana 가 리더의 요청으로 옮겨 적었고, 리더와 레인은 승인을 대신하지 않았어요."
  digest: "sha256:3690d7591f5b923aaeaa2166d7cc8450adea7430201dd1407ed356164210caa0"
---

# 남은 moai-cli 이름 없애기: 안내 글, Cargo 패키지와 실행 파일, crate 경로를 moai 하나로

## Intent

사용자 결정: "moai-cli는 더이상 사용하지 않는다"(원장 노트 10487), 그리고 "지금 시작, 패키지 이름까지"(노트 11428). 설치 모양은 자식 SPEC `SPEC-20261127-installed-binary-name-moai` 가 이미 바꿨어요. 이 SPEC 은 그 SPEC 이 Non-goals 로 남긴 것을 맡아요: 부모 `SPEC-20261121-moai-name` 의 조각 5(패키지·실행 파일), 조각 6 의 아카이브 이름, 조각 10(crate 경로), 그리고 개발 문서의 명령 이름이에요. 두 SPEC 은 고치지 않아요.

개정 2(2026-11-30 초안)는 요구 하나를 더해요: `moai` 로 실행할 때 같은 폴더의 `moai-cli` 경로 설치 기록도 읽어요(REQ-11, 조각 B). 조각 B 쓰기 목록도 넓혀요. 개정 1 은 사용자가 승인했고(노트 11443) 조각 A 는 그 승인으로 구현했어요.

개정 3(2026-11-30 초안)은 요구 하나를 더해요: Go 설정 정리가 상태줄을 바꿀 때 `path/moai` 런처도 인정해요(REQ-12, 조각 B, 카드 기준 4). 조각 A 감사가 찾았어요(원장 노트 11481). 조각 B 쓰기 목록에는 그 파일들과, 기준 2 를 닫기 전에 고칠 릴리스 노트 한 줄과 스캔 테스트를 더해요.

개정 4(2026-11-30)는 D-4 의 고칠 목록에 `docs/release-checklist.md` 를 더해요(카드 기준 2). 같은 조각에서, REQ-11 의 옛 이름 설치 기록 읽기가 `moai-html-report` 기록에는 걸리지 않던 것도 고쳐요(AC-13, 조각 B 리뷰가 찾았어요: 원장 노트 11623). 요구와 기준 글은 그대로예요.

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
| 설치 기록(host receipt) | 위치는 `installations/<install_id>` 이고 `install_id` 는 실행 파일 canonical 경로의 sha256 이에요. 버전 폴더 밖의 빌드(`target/debug`, `target/release`, `cargo install`)는 자기 경로의 기록만 읽어요(`src/update.rs` `resolve_host_receipt`). `moai` 와 `moai-cli` 의 바이트가 다르거나 `moai-cli` 가 없으면 `moai` 는 옛 기록을 찾지 못해요. 코드로 확인했고 재현은 하지 않았어요(원장 노트 11446, 11447) |
| Go 설정 정리의 상태줄 교체 | `path/moai-cli` 런처만 인정해요(`src/go_settings_clean.rs` `launcher_path`, `launcher_shown`). 새 설치는 `path/moai` 링크만 만들어서(`install/install.sh` `link_commands`) `held` 가 될 것으로 읽혀요. 2026-11-30 에 코드로 읽었고 재현은 하지 않았어요(원장 노트 11481) |

따라서 카드 기준 1 은 지금 동작이 이미 맞아 보이고(기존 테스트로 확인해요, AC-1·AC-2), 남은 일은 기준 2 의 `docs/` 와 기준 3 이에요.

### 조각

한 SPEC, 세 조각이고 이 순서로 구현해요. 착지는 리더가 정하고, 중간 조각의 착지는 `--keep-open` 이에요.

| 조각 | 내용 | 요구 | 충돌 |
| --- | --- | --- | --- |
| A | 안내 문서의 명령 이름과 스캔 범위, 기준 1 확인 | REQ-1, 2, 3 | 작아요 |
| B | Cargo 패키지·실행 파일 이름, 그 이름을 읽는 도구·CI·설치 스크립트, `bundle verify` 의 옵션, 옛 이름 설치 기록 읽기, Go 설정 정리의 `path/moai` 런처, 릴리스 노트에 남은 명령 꼴(AC-3) | REQ-2, 3, 4, 5, 6, 7, 10, 11, 12 | 중간 (도구와 CI) |
| C | crate 경로 `moai_cli` → `moai` | REQ-8, 9 | 커요: 열린 가지 대부분과 부딪쳐요. 리더가 레인을 멈춘 때에만 해요 |

## Interview

- Q1: 지금 시작하고 패키지 이름까지 바꿀까요? → A: 네 — "지금 시작, 패키지 이름까지" (노트 11428, 리더가 사용자 말을 옮김).
- Q2: 영수증의 `product: "moai-cli"` 값도 바꿀까요? → A: 아니요 — 기본값(D-1: 그대로)을 승인 (Q7, 노트 11443).
- Q3: crate 경로(조각 C)를 언제 할까요? → A: "마지막에, 레인을 멈춘 때" (D-2, 노트 11443).
- Q4: 릴리스 아카이브 이름도 `moai-<target>` 으로 바꿀까요? → A: 네 — 기본값(D-3)을 승인 (Q7, 노트 11443).
- Q5: 지난 기록 문서의 `moai-cli` 는 그대로 둘까요? → A: 네 — 기본값(D-4)을 승인 (Q7, 노트 11443).
- Q6: `moai card bundle verify` 의 `--moai-cli` 옵션 이름도 `--moai` 로 바꿀까요? → A: "--moai로 바꾸기" (D-7, 노트 11443).
- Q7: 이 SPEC 초안(head `c5661aa645`, 개정 1)을 승인할까요? → A: "승인, 기본값 그대로" (노트 11443, 리더가 사용자 말을 옮김).
- Q8: `moai-cli` 로 설치해 온 환경이 `moai` 로 바꾸면 설치 기록을 못 찾아 업데이트가 막혀요. 어떻게 할까요? → A: "옛 기록도 읽게 고치기 (추천)" — 조각 B 에 요구와 기준 하나를 더해요 (노트 11461, 리더가 사용자 말을 옮김).
- Q9: Go 설정 정리가 `path/moai-cli` 런처가 있어야만 상태줄을 바꿔서, 새 설치에서 Go 사용자의 교체가 보류될 것으로 보여요. 어떻게 할까요? → A: "조각 B에 넣기 (추천)" — 이 코드가 `path/moai` 도 런처로 인정하게 해요(실패하는 Rust 테스트부터). 카드 기준도 하나 더해요. 조각 A 는 그대로 랜딩해요 (노트 11491, 리더가 사용자 말을 옮김).
- Q10: `docs/release-checklist.md` 가 D-4 의 두 목록 어디에도 없어서 조각 B 뒤에도 "binary 두 개" 설명이 남아요. SPEC-20261129-retire-moai-cli-name 개정 4를 어느 안으로 승인할까요? → A: "(a) 고칠 목록에 추가하고 승인 (추천)" — D-4 의 고칠 목록에 `release-checklist` 를 더해요. 태그 이름 줄(16·17·131행)은 어느 안이든 부모 SPEC 의 조각 11 에서 다뤄요 (노트 11638, 리더가 사용자 말을 옮김).

## Non-goals

- 이미 사용자 기계에 있는 `bin/moai-cli`, `path/moai-cli` 링크: 지우거나 옮기거나 다시 만들지 않아요. 보고만 해요.
- 옛 설치를 알아보고 읽는 코드의 `moai-cli` 는 남겨요: `bin_names.rs` 의 남은 파일 목록, `update.rs` 의 옛 영수증 찾기, `install.rs` 의 세대 판별과 PATH 확인(결과의 `path_resolution.moai_cli` 키 포함), `switch.rs` 의 옛 대상, `go_settings_clean.rs` 의 둘째 런처 후보 `path/moai-cli`(REQ-12), `hooks.rs` `LEGACY_BINARY`, `status_line.rs` 의 옛 값, `tools/claude-statusline.sh` 의 옛 링크 읽기, 설치 스크립트가 아카이브 안의 `moai-cli` 를 받는 줄.
- 이미 써 둔 Rust 상태줄(`path/moai-cli` 를 부르는 명령)은 다시 쓰지 않아요. REQ-12 는 Go 가 만든 값을 바꿀 때만 걸려요.
- Windows 의 `path\moai.exe` 를 런처로 찾는 일. 지금 코드는 확장자를 붙이지 않아서 Windows 에서는 `path\moai-cli.exe` 도 찾지 못해요(코드로 읽었고 Windows 에서 실행하지 않았어요). REQ-12 는 이 동작을 바꾸지 않아요.
- 기록·식별 문자열: 영수증 `product` 값(D-1), `update.rs` 의 `PERMISSION`, 표식 `.moai/moai-cli.json`, 보관 폴더 `moai-cli-<UTC>`, 임시 폴더 접두사, 옛 heavy-slot 캐시 폴더 읽기 (부모 SPEC 의 D-8, D-10, D-17).
- 키 볼트 유도선: 바꾸지 않고 볼트 내용을 열지 않아요 (부모 D-4, guarded).
- 상태 폴더 `.moai-cli/` (부모 조각 7).
- 다른 폴더의 옛 설치 기록 읽기(예: `target/debug` 에서 `target/release` 로 옮긴 경우), 그리고 `recovery-plan`·되돌리기·known-good 보관본이 옛 이름 경로를 읽게 하는 일. REQ-11 은 업데이트의 baseline 기록만 다뤄요.
- Python 파일: 고치지도 실행하지도 않아요. `moai-cli` 실행 파일을 부르는 Python 파일 일곱 개는 조각 B 뒤 원격 CI 에서 실패할 수 있어요 (Risks).
- 실제 HOME 설치, 릴리스, 태그, 푸시, GitHub 규칙 변경.

## Requirements

- REQ-1: When MoAI installs or updates, it shall create no file or link named `moai-cli`, with a launcher that works from `bin/moai` alone · failure: none — an existing `moai-cli` is reported and left byte for byte as it is.
- REQ-2: The living guides listed in D-4 shall name `moai` as the command to run and never `moai-cli` · failure: the repository scan names the file and line of a command form.
- REQ-3: Where a living guide records an earlier run with a `moai-cli` command form, the scan shall allow that phrase only with a stated reason · failure: a row that matches no line fails the scan.
- REQ-4: The Cargo manifest shall declare the package `moai` with exactly one binary target, `moai`, built from `src/main.rs` · failure: a second binary target or the earlier name fails the repository test; until slice C the library target keeps the name `moai_cli`.
- REQ-5: When a check tool needs the binary, package or library crate name of the checked tree, it shall read it from that tree's `Cargo.toml` · failure: none — a tree whose name cannot be read is reported with the reason and no check is skipped or narrowed silently; one installed build can then check a branch cut before the rename and one cut after it.
- REQ-6: When a tool reads nextest test ids, it shall accept the prefix of both names · failure: none — an id of either spelling is parsed the same way.
- REQ-7: When an install script builds the download address, it shall name the archive `moai-<target>.tar.xz` (`.zip` on Windows) · failure: none — a missing archive stops at the download before anything is written.
- REQ-8: The Rust code with its tests and living guides shall spell the library crate path only as `moai` · failure: the repository scan names the file and line of a `moai_cli` outside the reasoned allow list.
- REQ-9: When slice C replaces the crate path, it shall change only path forms of that identifier · failure: none — every other changed line is listed with its reason in the submission and judged by the audit.
- REQ-10: When `moai card bundle verify` takes the built binary, it shall take it by the option `--moai` with the default `<target>/debug/moai` · failure: none — the earlier option name is refused as an unknown argument.
- REQ-11: When MoAI picks the baseline host receipt as `moai`, it shall also read the receipt recorded under the `moai-cli` path of the same folder · failure: none — a sibling receipt that is unreadable or names another installation or host or is the newest pending one blocks that host with nothing adopted.
- REQ-12: When MoAI replaces a Go-made `statusLine`, it shall write the first launcher shown to be the Rust build, trying `path/moai` as a symbolic link into a version folder and then `path/moai-cli` under the HOME state folder · failure: none — a `path/moai` that is not such a link is never run, and when neither launcher is shown the plan is held with nothing written.

## Acceptance

- AC-1 (REQ-1): 새 설치는 `bin/moai` 만 두고 `bin/moai-cli` 를 만들지 않아요 · verify: `cargo test --locked --test install_cli ac1_ -- --nocapture`
- AC-2 (REQ-1): `moai update` 의 이름 단계는 어느 상태에서도 `bin/moai-cli` 를 만들지 않고, 이미 있는 것은 나열만 하고 그대로 둬요 (임시 HOME) · verify: `cargo test --locked --test bin_names_cli -- --nocapture`
- AC-3 (REQ-2, REQ-3): 저장소 스캔이 D-4 의 안내 문서도 읽고, 허용 목록 밖의 `moai-cli` 명령 꼴(D-8)이 없어요 · verify: `cargo test --locked --test shipped_text_never_runs_moai_cli -- --nocapture`
- AC-4 (REQ-4): `Cargo.toml` 의 패키지 이름이 `moai` 이고 실행 파일이 `moai` 하나이며 `src/bin/moai.rs` 가 없어요 (`tests/shipped_text_never_runs_moai_cli.rs` 에 더하는 테스트) · verify: `cargo test --locked --test shipped_text_never_runs_moai_cli cargo_names_are_moai -- --nocapture`
- AC-5 (REQ-5): 이름이 옛것인 픽스처 트리와 새것인 픽스처 트리에서 `check affected --list` 가 각 트리의 이름으로 `--bin` 을 만들고 라이브러리 경로로 테스트를 골라요. 이름을 읽지 못하는 트리는 그 이유를 말해요 · verify: `cargo test --locked --lib binary_name_follows_the_checked_tree -- --nocapture`
- AC-6 (REQ-6): 두 접두사의 nextest 줄에서 같은 실패·플레이키 목록을 읽어요 · verify: `cargo test --locked --lib nextest_ids_of_both_names -- --nocapture`
- AC-7 (REQ-7): 임시 HOME 에서 `file://` 가짜 릴리스의 `moai-<target>` 아카이브를 `install.sh` 가 설치해요 · verify: `cargo test --locked --test install_cli archive_is_named_moai -- --nocapture`
- AC-8 (REQ-4, REQ-5, REQ-6, REQ-7): `release.yml`, `ci.yml`, `tools/self_check.sh`, `tools/smoke/run.sh`, `scripts/benchmark.sh`, `tools/local-rc1-isolation.sh`, `tools/repo_scans.json` 이 옛 실행 파일 이름으로 빌드하거나 실행하지 않아요 · verify: `cargo test --locked --test shipped_text_never_runs_moai_cli build_tools_name_moai -- --nocapture`
- AC-9 (REQ-8): 추적하는 `src/`, `tests/`(Python 제외), `Cargo.toml`, `build.rs`, 안내 문서에 허용 목록 밖의 `moai_cli` 가 없어요. 허용 줄은 이유를 달아요(옛 이름 트리를 흉내 내는 픽스처, `path_resolution.moai_cli` 키처럼 옛 파일을 보고하는 이름) · verify: `cargo test --locked --test shipped_text_never_runs_moai_cli crate_path_is_moai -- --nocapture`
- AC-10 (REQ-9): 조각 C 의 diff 는 경로 꼴(`moai_cli::`, `use moai_cli`, `extern crate moai_cli`)의 치환과 `Cargo.toml` 의 `[lib]` 고정 삭제뿐이고, 그 밖에 바뀐 줄은 제출 노트에 이유와 함께 적혀 있어요 · manual: 감사자가 base 에 같은 치환만 한 결과와 head 를 비교해요.
- AC-11 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5, REQ-6, REQ-7, REQ-8, REQ-9, REQ-10, REQ-11, REQ-12): SPEC 검사를 통과해요 · verify: `moai spec check SPEC-20261129-retire-moai-cli-name`
- AC-12 (REQ-10): `--moai` 로 준 바이너리를 쓰고 `--moai-cli` 는 거절해요 · verify: `cargo test --locked --test bundle_verify_cli -- --nocapture`
- AC-13 (REQ-11): 임시 HOME 에서 버전 폴더 밖의 한 폴더에 `moai-cli` 로 설치한 뒤 그 파일을 지우고 같은 빌드를 `moai` 로 복사하면, plan 이 막지 않고 옛 기록을 baseline 으로 써요. apply 는 새 기록을 `moai` 의 id 에 쓰고 옛 기록 파일은 바이트 그대로예요. 두 기록이 다 있으면 늦게 끝난 것을 써요. 옛 기록이 읽을 수 없거나, 다른 설치를 가리키거나, 가장 새 pending 이면 그 host 는 blocked 이고 아무것도 넘겨받지 않아요. 첫 경우의 테스트는 고치기 전에 실패해야 해요 · verify: `cargo test --locked --test update_version_folders sibling_name_ -- --nocapture`
- AC-14 (REQ-12): 임시 HOME 의 Go 세대 프로젝트에서 (a) Rust 런처가 `path/moai` 링크(버전 폴더의 `bin/moai` 를 가리킴; 설치가 만드는 절대 경로 링크와 전환 단계가 만드는 `../versions/<v>/bin/moai` 상대 링크 둘 다)에만 있으면 plan 이 `replace` 이고, `launcher.path` 와 apply 가 쓴 상태줄 명령이 `path/moai` 를 불러요. (b) 둘 다 Rust 면 `path/moai` 를 써요. (c) `path/moai` 링크가 Rust 가 아니고 `path/moai-cli` 가 Rust 면 `path/moai-cli` 를 써요. (d) `path/moai` 가 일반 파일이거나 버전 폴더 밖을 가리키는 링크면 실행하지 않아요(실행되면 남는 표식 파일이 없어요). (e) Rust 로 보인 것이 없으면 `held` 이고 아무것도 쓰지 않으며 안내가 두 경로를 말해요. (a) 의 테스트는 고치기 전에 실패해야 해요. `path/moai-cli` 만 있는 설치는 이 파일의 기존 테스트가 지켜요 · verify: `cargo test --locked --test go_settings_cli launcher_named_moai_ -- --nocapture`

## Scope

- write (조각 A): 이 SPEC 폴더, `docs/rust-product-path.md`, `docs/local-rc1-kit.md`, `docs/hooks-generation.md`, `docs/claude-owned-update.md`, `docs/support-matrix.md`, `docs/e2e-matrix.md`, `docs/ci-rc-ci-spec.md`, `docs/release-attestation.md`, `docs/release-notes/2026.11.0-rc.1.md`, `docs/user-entry-draft.md`, `SECURITY.md`, `tests/shipped_text_never_runs_moai_cli.rs`, `tests/fixtures/shipped_text_moai_cli/allow.tsv`
- write (조각 A, 고친 문서를 읽는 테스트의 기대가 어긋날 때만): `tests/profile_apply_engine.rs`, `tests/archive_privacy_suite.rs`, `tests/go_state_classes_cli.rs`, `tests/worktree_place_cli.rs`, `tests/ops_table_gen_cli.rs`, `tests/statusline_numbers_only.rs`, `tests/launcher_retire_role_flags.rs`, `tests/launcher_role_flags.rs`, `tests/retired_host_words.rs`, `tests/e2e_host_fixture.rs`, `tests/card/release_suite.rs`, `tests/fixtures/atlas/source_snapshot.json`
- write (조각 B): `Cargo.toml`, `Cargo.lock`, `src/ops/bundle.rs`, `tests/bundle_verify_cli.rs`, `src/bin/moai.rs`(삭제), `src/check_affected.rs`, `src/check_flaky.rs`, `src/bundle/verify.rs`, `tests/common/mod.rs`, `MOAI_CLI_BIN` 을 쓰는 `tests/**`, `tests/install_cli.rs`, `install/install.sh`, `install/install.ps1`, `install/README.md`, `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `tools/self_check.sh`, `tools/smoke/run.sh`, `scripts/benchmark.sh`, `tools/local-rc1-isolation.sh`, `.config/nextest.toml`, `.cargo/config.toml`(주석), `src/update.rs`, `tests/update_version_folders.rs`, `docs/ci-rc-ci-spec.md`, `tests/fixtures/shipped_text_moai_cli/allow.tsv`, `src/go_settings_clean.rs`, `tests/go_settings_cli.rs`, `tests/path_root_direct_sites.rs`, `tests/home_write_scan.rs`, `docs/rust-product-path.md`, `docs/release-notes/2026.11.0-rc.1.md`, `tests/shipped_text_never_runs_moai_cli.rs`
- write (개정 4, 조각 B 랜딩 뒤): `src/update/extra_skill.rs`, `tests/update_version_folders.rs`, `docs/release-checklist.md`, `tests/shipped_text_never_runs_moai_cli.rs`, `tests/fixtures/shipped_text_moai_cli/allow.tsv`
- write (조각 C): `src/**`, `tests/**`(Python 제외), `Cargo.toml`, `docs/rust-product-path.md`
- forbidden: `.py` 파일, 승인된 두 SPEC, `.moai-cli/`, `.moai/specs/` 의 다른 SPEC, `docs/design-review/`, 지난 기록 문서(D-4), 키 볼트 코드, 실제 HOME
- 공유 파일(`tools/repo_scans.json`, `src/lib.rs`, `src/help.rs`, `tests/areas.toml`, `tests/fixtures/help/*.txt`, source manifest 등)은 카드 범위에 넣지 않고 `card line-lease` 로 써요.

## Plan

1. 조각 A: 스캔이 읽는 파일에 안내 문서를 더해 먼저 실패를 보고(RED), 문서를 고치고 허용 줄에 이유를 달아요. AC-1·AC-2 는 기존 테스트를 실행해서 기록해요.
2. 조각 B: 먼저 REQ-11 의 실패하는 테스트를 보고(RED) `resolve_host_receipt` 를 고쳐요. 버전 폴더 안팎 모두에 걸리도록 `layout_folder` 이른 반환보다 앞에서 같은 폴더의 `moai-cli` 경로 id 를 읽어요(그 파일은 없을 수 있어서 canonicalize 하지 않아요). 실행 파일이 하나가 되는 커밋보다 늦지 않게 해요. 이어서 REQ-12 의 실패하는 테스트를 보고(RED) Go 설정 정리의 런처 후보를 고치고, 그 동작을 적은 `docs/rust-product-path.md` 를 함께 고쳐요. 릴리스 노트 9 줄의 `moai-cli <subcommand>` 를 고치기 전에 스캔의 명령 꼴(D-8)이 `<…>` 자리의 하위 명령도 잡게 해서 실패를 먼저 봐요. 버전 서명 줄(`moai-cli <버전> (rust)`)은 명령이 아니라서 이유를 단 허용 줄로 남겨요. 이 일이 끝나기 전에는 카드 기준 2 를 met 로 적지 않아요. 그다음 `[lib] name = "moai_cli"` 를 고정한 채 패키지와 실행 파일 이름을 바꿔요. 이름을 읽는 도구(REQ-5, REQ-6)를 먼저 고치고, 그다음 `Cargo.toml`·`Cargo.lock` 과 CI·설치 스크립트를 한 커밋에 담아요. 설치 스크립트의 아카이브 이름은 패키지 이름과 같은 커밋이에요.
3. 조각 B 의 체크 결과는 그 트리에서 빌드한 `target/debug/moai` 로 받아요(설치된 빌드는 옛 이름을 불러요).
4. 조각 C: 리더가 레인을 멈춘 때에, 그때의 tip 에서 새 워크트리를 만들어요. 먼저 경로 꼴이 아닌 `moai_cli` 를 모두 뽑아 하나씩 정해요. 테스트 HOME 가드의 바이너리 이름처럼 라이브러리 이름인 것은 바꾸고, 옛 파일을 보고하는 이름과 옛 트리 픽스처는 남겨요. 그다음 셸 `sed` 로 경로 꼴만 바꾸고 `[lib]` 고정을 지운 뒤 전체 체크를 한 번 돌려요. Python 은 쓰지 않아요.
5. 착지 뒤 리더가 설치된 빌드를 새 tip 으로 올려요.

## Docs

- 사용자에게 바뀌는 것: 실행 파일·패키지·릴리스 아카이브 이름이 `moai` 하나예요. 셸 환경 변수는 `MOAI_BIN`, `bundle verify` 옵션은 `--moai` 예요. 같은 폴더의 `moai-cli` 설치 기록은 `moai` 가 이어받고, Go 설정 정리는 `path/moai` 런처도 써요.
- 고치는 문서: D-4 의 안내 문서(개정 4 에서 `docs/release-checklist.md` 포함)와 `install/README.md`.

## Risks

- 설치된 옛 빌드의 `moai check affected` 는 `--bin moai-cli` 를 불러서, 조각 B 가 착지한 트리에서 실패해요. 착지 직후 설치 빌드를 올려야 하고, 그 전에는 트리에서 빌드한 바이너리로 확인해요.
- `moai-cli` 실행 파일 경로를 쓰는 Python 파일 다섯 개(`tests/check_pr_zero_selected_test.py`, `ci_smoke_step_test.py`, `github_assets_test.py`, `self_audit_run.py`, `smoke_harness_test.py`)는 고칠 수 없어서 원격 CI 에서 실패할 수 있어요. 원격 체크는 착지를 막지 않지만, 조각 B 착지 때 `docs/later.md` 에 한 줄을 남겨요. 승인 때 일곱 개였고, `build_folder_test.py` 와 `self_check_test.py` 는 그 뒤 tip 에서 없어졌어요. `tools/smoke/smoke.py` 의 기본 실행 파일도 `moai-cli` 라서 `tools/smoke/run.sh` 가 `MOAI_SMOKE_BIN` 의 기본값으로 `moai` 를 넘겨요. `smoke.py` 를 직접 부르면서 `--bin` 을 안 주면 못 찾아요.
- 조각 B 의 쓰기 목록에 없는 테스트 8개(`tests/check_affected_one_slot.rs`, `check_affected_scans_cli.rs`, `check_affected_tables_cli.rs`, `check_affected_exit_code.rs`, `check_affected_card_areas.rs`, `check_affected_binary_tests.rs`, `check_affected_tmpdir.rs`, `tests/heavy_slot_front_cli.rs`)의 픽스처에 `Cargo.toml` 을 더했어요. REQ-5 의 이름 읽기가 이름 없는 트리를 전체 실행으로 돌려서 실패하던 것이고, 단언은 그대로예요. 사용자가 카드 범위만 넓히기를 골랐고 SPEC 쓰기 목록은 그대로예요.
- 이름 변경 때문에만 깨진 `tests/bin_test_once.rs`(SPEC-20261122-bin-test-false)는 같은 뜻으로 고쳐 썼어요. 실행 파일 두 개를 전제로 하던 단언이 "`[[bin]]` 은 `moai`(`src/main.rs`) 하나이고 테스트 대상"이 됐고, `main.rs` 의 테스트를 한 번만 돌린다는 점은 같아요. SPEC 쓰기 목록 밖이고, 사용자가 범위를 넓혀 같은 뜻으로 고치기를 골랐어요.
- 같은 이유로 `tests/repo_scans_table.rs` 도 두 곳만 고쳤어요. `--bin moai-cli` 를 읽던 줄이 `--bin moai` 를 읽고, `bin_test_once.rs` 의 `src/main.rs` 는 열지 않고 비교만 하는 경로 글이라 파일 읽기 예외에 한 줄을 더했어요. 단언은 그대로예요. SPEC 쓰기 목록 밖이고, 같은 사용자 선택에 따라 리더가 카드 범위만 넓혔어요.
- D-9 는 사용자에게 보이는 답 하나를 바꿔요. 같은 폴더에서 `moai-cli` 가 설치한 것과 같은 패키지를 `moai` 로 apply 하면, 전에는 `applied` 였고 지금은 파일을 쓰지 않는 `unchanged` 예요. 승인된 동작이라 그대로 둬요. 앞의 답을 가정하던 `tests/update_installed_by_name.rs`(SPEC-20261124-installed-version-by-name AC-3)의 준비 단계에는 두 번째 설치 앞에 stage 파일을 바꾸는 한 줄만 더했고 마지막 단언은 그대로예요. 이름 변경만 때문이 아니라서 리더에게 물어 카드 범위를 넓혔고, SPEC 쓰기 목록 밖이에요.
- 라이브러리와 실행 파일의 이름이 둘 다 `moai` 일 때 `cargo doc` 이 출력 파일 충돌 경고를 낼 수 있어요(미확인). 조각 C 에서 실행해 보고, 문제면 라이브러리 이름을 정하는 일을 다시 물어요.
- 조각 C 는 열린 가지마다 같은 치환을 다시 해야 해요. 그래서 마지막이고 레인이 멈춘 때예요.
- 중간 조각만 착지할 때 SPEC 닫힘 검사(`--closure`)가 안 한 AC 때문에 거절하면, 리더가 조각을 자식 SPEC 으로 나눠요.
- 옛 이름의 기록이 pending 이면 REQ-11 은 막기만 해요. `recovery-plan` 은 자기 경로의 기록만 읽어서(`src/recovery.rs` `recovery_plan`) `moai` 로는 복구하지 못하고, 안내는 "그 버전의 실행 파일로 복구"예요. 조각 B 뒤에는 `moai-cli` 를 더 빌드하지 않으므로 빌드 폴더에 남은 옛 파일이 없으면 길이 막혀요. 코드로 읽었고 재현은 하지 않았어요. 복구를 넓히는 일은 이 개정에 넣지 않았어요.
- 다른 폴더로 옮긴 경우(`target/debug` → `target/release`)는 개정 2 뒤에도 옛 기록을 읽지 않아요.
- 승인된 `SPEC-20261121-path-root-moai-default` 의 AC-6 은 상태줄이 `path/moai-cli` 를 부른다고 적어요. 그 SPEC 은 고치지 않아요. `path/moai-cli` 만 있는 HOME 에서는 계속 맞지만, 런처가 하나도 없을 때 보여 주는 이름은 `path/moai` 로 바뀌어서 그 AC 의 테스트(`tests/path_root_direct_sites.rs`) 기대를 고쳐요.
- `docs/design-review/appendix/operations/go_settings_plan.md` 는 상태줄이 `path/moai-cli` 를 부른다고 적어요. D-4 가 `docs/design-review/` 를 그대로 두기로 해서 고치지 않고, 조각 B 뒤에는 그 글이 코드와 어긋나요.
- `docs/design-review/appendix/operations/bundle.md` 는 `bundle verify` 의 옵션을 `--moai-cli` 로, 빌드 명령을 `--bin moai-cli` 로 적어요. D-4 와 forbidden 대로 고치지 않고(`tests/bundle_verify_cli.rs` 의 문서 테스트도 그 글을 읽어요), 조각 B 뒤에는 그 글이 코드와 어긋나요.
- `docs/release-checklist.md` 는 개정 4 에서 D-4 의 고칠 목록에 들어갔어요. SBOM 파일 이름 `moai-cli.cdx.xml` 이 남은 줄(69·70·100·101·109·131행 부근)은 명령 꼴(D-8)이 아니라 고치지 않았어요. 패키지 이름을 바꾼 뒤의 산출 파일 이름은 확인하지 않았고(`cargo cyclonedx` 미설치), 맞다면 재현 블록의 `mv moai-cli.cdx.xml …` 단계가 실패해요. 2026-11-09 의 실행 기록은 `moai-cli.cdx.xml` 이고 cargo-cyclonedx 0.5.10 README 는 기본 산출이 `bom.xml` 이라고 적어서 두 출처가 서로 달라요. 태그 이름 줄은 부모 SPEC 의 조각 11 에 남아요.
- 개정 4 조각에서 `tests/fixtures/home_isolation/binary_without_home.txt` 의 `tests/update_version_folders.rs` 한 줄을 지웠어요. AC-13 의 새 도우미가 임시 HOME 을 설정해 스캔이 줄을 지우라고 했고, 목록은 줄기만 해요. 파일 단위 판정이라 줄만 지우면 기존 `run()` 의 HOME 없는 실행이 빠져서 `run()` 에도 같은 임시 HOME 을 줬어요. SPEC 쓰기 목록 밖이라 리더가 카드 범위를 넓혔어요(노트 11654).
- `INSTALL_DIR` 로 링크를 다른 폴더에 둔 설치는 상태 폴더의 `path/` 에 런처가 없어서 지금처럼 `held` 예요.
- 조각 B 뒤에 착지한 `SPEC-20261130-windows-target-check` 의 tip 을 머지할 때 두 가지를 고쳤어요. `tests/check_affected_windows.rs` 의 픽스처는 `Cargo.toml` 이 없어서 요약에 `names=unreadable` 이 붙었고, `Fixture::new` 가 없을 때 `[package]` 만 있는 파일을 넣게 했어요(단언은 그대로, 리더가 카드 범위를 넓힘). 조각 B 의 테스트 픽스처 `name_fixture`(`src/check_affected.rs`)는 unix 전용 도우미를 불러 Windows 대상 lint 가 컴파일에서 실패했고, 자기 `git` 도우미로 저장소를 만들게 했어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 영수증의 `product` 값과 `install::PRODUCT` 는 그대로 둬요 (선택지: (a) 그대로 / (b) `moai` 로 쓰고 두 값을 받기). 기본값: (a) | 사람이 실행하는 이름이 아니라 영수증의 식별 값이에요. (b) 로 새 값을 쓰면 되돌린(known-good) 옛 빌드가 새 영수증을 `invalid` 로 거절해요. 이 상수는 옛 설치의 형제 파일 이름(`identity_exe`, 남은 파일 목록)도 가리켜서 Cargo 패키지 이름을 따라 바꾸면 안 돼요 | 값을 바꾸고 두 값을 받는 코드를 더하기 |
| D-2 | crate 경로는 이 SPEC 의 마지막 조각이에요 (선택지: 지금 함께 / 마지막에 조용한 창 / 하지 않기). 기본값: 마지막 | 카드 기준 3 이 `moai_cli::` 가 남지 않기를 요구해요. `moai_cli::` 가 2985 곳이라 열린 가지와 부딪쳐요. 부모 SPEC 도 조각 10 을 레인이 멈춘 뒤로 정했어요 | 조각 C 만 빼고 카드 기준 3 을 고치기 |
| D-3 | 아카이브 이름은 `moai-<target>` 이에요 (선택지: 바꾸기 / `moai-cli-<target>` 유지). 기본값: 바꾸기 | 아카이브 이름은 패키지 이름을 따라요(부모 D-23). 공개된 릴리스와 태그가 없어서 옛 이름을 읽는 설치본이 없어요 | 설치 스크립트의 이름 두 줄 되돌리기 |
| D-4 | 고치는 안내 문서는 `docs/` 의 `rust-product-path`, `local-rc1-kit`, `hooks-generation`, `claude-owned-update`, `support-matrix`, `e2e-matrix`, `ci-rc-ci-spec`, `release-attestation`, `release-notes/2026.11.0-rc.1`, `user-entry-draft`, `release-checklist` 와 `SECURITY.md` 예요. 그대로 두는 것은 `decisions-2026-11-08`, `later`, `rule-history`, `release-rehearsal-2026-11-12`, `product-naming-inventory`, `p02-decision`, `key-vault-design-2026-11-10`, `2383-statusline-switch-design`, `worktree-strategy-2026-11-10`, `zcode-support`, `rc-isolation-decision`, `github-inventory-rc1`, `docs/design-review/` 예요 | 앞의 것은 지금 읽고 따라 하는 안내이고, 뒤의 것은 그때의 이름이 사실인 기록과 설계예요. `support-matrix` 와 `release-attestation` 의 `tag-namespace` 표기는 부모 D-25 대로 조각 11 에 남겨요 | 목록에 문서를 더하거나 빼기 |
| D-5 | 새 테스트 파일은 만들지 않고 `shipped_text_never_runs_moai_cli.rs` 에 더해요 | 테스트 영역 표와 스캔 표를 덜 건드려요 | 파일을 나누기 |
| D-6 | 테스트 상수 `MOAI_CLI_BIN` 과 `CARGO_BIN_EXE_moai-cli` 는 `MOAI_BIN` / `CARGO_BIN_EXE_moai` 로 바꿔요. 셸 스크립트의 환경 변수도 `MOAI_BIN` 이에요 | 부모 D-21 이 조각 5 에서 옮기기로 했어요 | 이름 되돌리기 |
| D-7 | `moai card bundle verify` 의 `--moai-cli` 옵션은 `--moai` 로 바꾸고 별칭을 두지 않아요 (선택지: (a) 바꾸기 / (b) 옛 이름도 받기 / (c) 그대로). 기본값: (a) | 저장소에서 이 옵션을 쓰는 곳은 `tests/bundle_verify_cli.rs` 한 곳이에요 | 옛 이름을 별칭으로 더하기 |
| D-8 | 안내 문서의 스캔은 명령 꼴만 봐요: `moai-cli` 뒤에 하위 명령이나 `--` 옵션이 오는 것, `--bin moai-cli`, 빌드 폴더의 `debug/moai-cli` 와 `release/moai-cli`. 스킬·README·도움말의 지금 스캔은 그대로 모든 표기를 봐요 | 안내 문서에는 상태 폴더를 뺀 뒤에도 이름이 90 줄 넘게 남아 있고 대부분 경로와 기록이에요. 카드 기준 2 는 실행할 명령으로 적지 않는 것이에요 | 안내 문서도 모든 표기를 보게 하기 |
| D-9 | `moai` 는 같은 폴더의 `moai-cli` 경로 설치 기록도 baseline 후보로 읽어요 (선택지: (a) 읽기 / (b) 코드 그대로 두고 위험으로만 적기). 사용자 선택: (a). 규칙은 이전 버전 폴더 기록과 같아요: 늦게 끝난 것을 쓰고, 같은 초면 자기 기록을 쓰고, 옛 기록은 읽기만 해요 | 사용자가 "옛 기록도 읽게 고치기"를 골랐어요(노트 11461). 버전 폴더 밖 설치가 다른 설치의 기록을 읽지 않는 규칙(#2521)에는 같은 폴더의 옛 이름 하나만 예외예요 | REQ-11 과 그 코드를 빼기 |
| D-10 | Go 설정 정리는 `path/moai` 를 먼저, `path/moai-cli` 를 다음에 보고 처음 Rust 로 보인 것을 써요. `path/moai` 는 버전 폴더의 파일을 가리키는 심볼릭 링크일 때만 실행해요 (선택지: (a) 그런 링크만 / (b) 어떤 파일이든 `statusline --help` 로 확인). 기본값: (a). 보인 것이 없으면 `launcher.path` 와 `state` 는 파일이 있는 첫 후보를, 둘 다 없으면 `path/moai` 를 말해요 | 사용자가 `path/moai` 도 런처로 인정하기를 골랐어요(노트 11491). 순서와 링크 조건은 `moai update` 가 실행 링크를 읽는 규칙(`src/update.rs` `execution_link_version`)과 같아요. 설치는 `path/moai` 링크만 갱신해서 남은 `moai-cli` 링크는 옛 버전을 가리킬 수 있어요. Go 세대 기계의 `path/moai` 는 `statusline` 을 Go 빌드로 보내는 일반 파일 스크립트일 수 있어서 실행하지 않아요(`src/shim_check.rs` 에 있는 스크립트 글을 읽었어요) | 순서를 바꾸거나 조건을 풀기 |

## Result

조각 A(base `ea20f28f24`)와 조각 B(base `a41be39e4f`)를 구현했어요. 조각 C 의 AC 는 아직 하지 않았어요. 아래는 head `20e73fda98` 에서 각 AC 의 verify 명령을 적힌 그대로 macOS 에서 실행한 결과예요. Windows 와 Linux 에서는 실행하지 않았어요.

- AC-1: met — `cargo test --locked --test install_cli ac1_ -- --nocapture` 1 passed
- AC-2: met — `cargo test --locked --test bin_names_cli -- --nocapture` 14 passed
- AC-3: met — `cargo test --locked --test shipped_text_never_runs_moai_cli -- --nocapture` 3 passed. 조각 A 에서 놓친 `<…>` 자리의 하위 명령(감사 노트 11481)은 실패하는 테스트를 먼저 보고(RED 커밋 `9121bb7c4c`) 릴리스 노트와 함께 고쳤어요. 개정 4 에서 `docs/release-checklist.md` 를 스캔에 더했고(RED 커밋 `74ab9e3152`, 네 줄 실패), head `0e077d4c24` 에서 다시 3 passed
- AC-4: met — `cargo test --locked --test shipped_text_never_runs_moai_cli cargo_names_are_moai -- --nocapture` 1 passed
- AC-5: met — `cargo test --locked --lib binary_name_follows_the_checked_tree -- --nocapture` 1 passed
- AC-6: met — `cargo test --locked --lib nextest_ids_of_both_names -- --nocapture` 1 passed
- AC-7: met — `cargo test --locked --test install_cli archive_is_named_moai -- --nocapture` 1 passed
- AC-8: met — `cargo test --locked --test shipped_text_never_runs_moai_cli build_tools_name_moai -- --nocapture` 1 passed
- AC-9: not_run — 조각 C
- AC-10: not_run — 조각 C
- AC-11: met — `moai spec check SPEC-20261129-retire-moai-cli-name` 오류 0, 경고 0
- AC-12: met — `cargo test --locked --test bundle_verify_cli -- --nocapture` 19 passed
- AC-13: met — `cargo test --locked --test update_version_folders sibling_name_ -- --nocapture` 6 passed (head `e7a448a23e`). 조각 B 에서는 본 스킬 기록만 읽었고 `moai-html-report` 기록은 빠져 있었어요(원장 노트 11623·11631). 실패하는 테스트를 먼저 보고 고쳤어요(`81a5961bc9`)
- AC-14: met — `cargo test --locked --test go_settings_cli launcher_named_moai_ -- --nocapture` 5 passed

카드 기준 1 의 "런처가 `bin/moai` 만으로 돌아요" 는 `cargo test --locked --test update_switch_cli ac9_` 1 passed 로도 확인했어요.
