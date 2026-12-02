---
id: SPEC-20261203-build-commit-metadata
title: "빌드가 어떤 커밋에서 나왔는지 기록해요"
status: approved
revision: 1
created: 2026-12-03
approval:
  by: user
  at: 2026-12-03
  basis: "리더 세션의 선택 질문에서 사용자가 \"승인 (추천)\" 을 골랐어요. 리더가 장부 결정 노트 12467 에 질문과 답, 대상 digest 를 그대로 적었고 레인은 digest 를 다시 읽어 같은 값을 확인한 뒤 이 블록을 옮겨 적었어요."
  digest: "sha256:e04d44a40f2ea8e918ffc720145195aca0b0f5a3b7f6d2e8f4caa821172244b8"
---

# 빌드가 어떤 커밋에서 나왔는지 기록해요

## Intent

C-697 감사(에이런, 노트 12407)에서 나온 것: 지금 빌드는 자기가 어느 커밋에서 나왔는지 말할 수 없어요. `moai --version` 은 버전과 빌드 종류만 보여요(2026-12-03 실측: 첫 줄 `moai 4.2649.0-dev (rust)`, 둘째 줄 `unnumbered build (no MOAI_LOCAL_BUILD or MOAI_BUILD_NUMBER), built 2026-12-02 UTC (ISO week 2026-W49), package 2026.11.0-rc.1`), 설치 영수증에도 커밋 필드가 없어요(InstallReceipt 필드 목록, install.rs). 이 SPEC 은 빌드 스크립트가 HEAD 커밋을 읽어 바이너리에 새기고, `--version` 둘째 줄과 설치 영수증, install-inspect 답이 같은 값을 보여주게 해요. 빌드·설치 경로라 tier 2 이고 사용자 승인이 먼저예요.

## Docs

빌드는 자기 커밋을 알아요. git 이 있는 소스에서 빌드하면 빌드 스크립트가 HEAD 커밋을 읽어 바이너리에 새기고, `moai --version` 의 둘째 줄과 설치 영수증, install-inspect 의 답이 그 값을 보여줘요. 빌드하는 사람이 커밋을 직접 알려 주면(CI) 그 값을 그대로 쓰고, 커밋을 정할 수 없는 빌드(git 이 없는 소스 묶음)는 아무 값도 만들지 않아요. `--version` 의 첫 줄은 지금과 한 글자도 달라지지 않아요.

## Non-goals

- `--version` 의 첫 줄(`moai <version> (rust)`)은 한 글자도 안 바뀌어요(스킬이 검사하는 값이에요).
- HeadVer 버전 문자열과 `versions/<version>/` 폴더 이름은 그대로예요.
- 원격을 보거나 네트워크를 쓰지 않아요. 기록은 로컬 git 과 환경 변수뿐이에요.
- CI 워크플로를 실행하지 않아요. 이 SPEC 은 워크플로 파일의 편집만 해요.
- 영수증의 낯선 필드 거절 게이트는 약화되지 않아요(읽기는 옛 양과 새 양을 모두 받아요).

## Requirements

- REQ-1: When the build runs from sources inside a git work tree, the build script shall record the HEAD commit as MOAI_BUILD_COMMIT into the binary, the value being the full 40 lowercase hex of `git rev-parse HEAD`, plus `-dirty` for a work tree with uncommitted changes.
- REQ-2 (REQ-1): IF the caller sets the MOAI_BUILD_COMMIT environment variable to a non-empty value, THEN the build script shall record that value verbatim, without running git itself.
- REQ-3 (REQ-1): IF git is unavailable or the sources are not a git work tree and no MOAI_BUILD_COMMIT is set, THEN the build shall succeed with no recorded commit value, never a placeholder.
- REQ-4: While a commit is recorded in the binary, the `--version` long form shall show that value on its second line, with the first line kept exactly `<version> (rust)`.
- REQ-5: While a build records a commit, every install receipt writer shall carry that commit in a new `build_commit` field and write the receipt as schema version 2.
- REQ-6: While a receipt names schema version 1 or 2, the receipt reader shall accept it as this change reads its own receipts, still refusing every unknown field.
- REQ-7: When an installation's receipt carries a build commit, install-inspect shall show that value for the installation. · failure: none — REQ-3 keeps a build without a commit from recording one.

## Acceptance

- AC-1 (REQ-1, REQ-4): 이 저장소에서 만든 바이너리의 `--version` 은 첫 줄이 `<version> (rust)` 그대로이고 둘째 줄이 시험이 직접 잰 `git rev-parse HEAD` 값(40 소문자 16진수)을 보여요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test build_commit_cli -E 'test(the_version_names_the_build_commit_and_keeps_the_first_line)'`
- AC-2 (REQ-5): 임시 HOME 의 update 실행이 쓴 영수증은 `build_commit` 에 바이너리의 값과 같은 문자열을 갖고 schema_version 2 로 쓰여요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test build_commit_cli -E 'test(the_install_receipt_records_the_build_commit)'`
- AC-3 (REQ-7): install-inspect 의 답이 그 설치의 `build_commit` 을 보여요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test build_commit_cli -E 'test(install_inspect_names_the_build_commit)'`
- AC-4 (REQ-2, REQ-3): 결정 함수는 호출자 값이 있으면 git 을 돌리지 않고 그 값을 쓰고, git 이 없는 임시 폴더에서는 값 없음으로 끝나요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --lib -E 'test(the_commit_resolution_prefers_the_caller_value_without_running_git) or test(a_source_tree_without_git_records_no_commit)'`
- AC-5 (REQ-6): schema version 1 양(필드 없음)은 그대로 읽히고 schema version 2 양(필드 있음)도 읽히며, 낯선 필드는 여전히 거절돼요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --lib -E 'test(a_version_2_receipt_with_the_commit_field_reads_and_a_version_1_receipt_still_reads)'`
- AC-6 (REQ-1): ci.yml 과 release.yml 이 MOAI_BUILD_COMMIT 을 내보내요(github.sha). 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test build_commit_cli -E 'test(the_ci_workflows_export_the_build_commit)'`

## Scope

- write: `build.rs`
- write: `src/build_commit.rs`
- write: `src/lib.rs`
- write: `src/install.rs`
- write: `src/update.rs`
- write: `tests/build_commit_cli.rs`
- write: `.moai/specs/SPEC-20261203-build-commit-metadata/**`
- write: `.github/workflows/ci.yml`
- write: `.github/workflows/release.yml`
- line-lease: `tests/fixtures/state_folder_literals/allow.tsv`
- forbidden: `CLAUDE.md`
- forbidden: `.moai/project.yaml`
- forbidden: `skills/moai/**`

## Plan

1. RED: `tests/build_commit_cli.rs` 의 다섯 시험과 lib 단위 시험 셋을 먼저 써서 베이스 바이너리에서 실패를 기록하고 커밋해요. 첫 줄 보존 단언은 AC-1 의 시험 안에 함께 있어요.
2. GREEN: `src/build_commit.rs`(결정 함수 + `BUILD_COMMIT` 상수), `build.rs`(git 읽기·호출자 값 우선·note 끝에 커밋 세그먼트·rustc-env), `src/install.rs` 와 `src/update.rs`(영수증 필드·schema 2·v1/v2 읽기), 워크플로 두 개(env 내보내기).
3. 위험 경로: 임시 HOME 에서 실제 바이너리로 update 를 실행해 영수증과 install-inspect 를 확인해요.
4. READY: `cargo fmt --all`, `cargo clippy`, `moai check affected --card`, 새 가드 시험의 뮤턴트, v1/v2 영수증 읽기 확인.

## Risks

- 워크트리에서 새 커밋을 만든 뒤 증분 재빌드하면 build.rs 가 다시 돌지 않아 커밋 값이 오래될 수 있어요: rerun-if-changed 로 .git/HEAD 를 봐도 링크드 워크트리의 HEAD 파일은 다른 곳에 있어요. CI·릴리스는 깨끗한 체크아웃에서 빌드하고, 정확성이 필요한 로컬 빌드는 MOAI_BUILD_COMMIT 을 직접 주거나 build.rs 를 다시 만져요. 이 한계를 제품 문서로 남겨요.
- 영수증의 deny_unknown_fields 는 게이트예요: 스키마 버전을 2 로 올려도 낯선 필드 거절은 그대로 두고, 읽기만 1 과 2 를 모두 받게 해요.
- git status --porcelain 을 빌드마다 돌리는 비용은 수십 밀리초 수준이고 네트워크를 쓰지 않아요.
- Windows 빌드도 같은 경로예요(git 이 있으면 기록, 없으면 생략). 이 세션에서 Windows 실행은 not_run 이에요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 값의 모양은 `<40 lowercase hex>` 또는 그에 붙은 `-dirty` 문자열 하나고, 정할 수 없으면 기록하지 않아요. 모든 곳(--version 둘째 줄, 영수증, install-inspect)에 같은 문자열이 찍혀요. | 카드 기준(바이너리와 설치 영수증에 기록)과 값 하나의 문자열로 일관성을 지키기 위함. | 개정 |
| D-2 | 출처 우선순위: 호출자가 준 MOAI_BUILD_COMMIT(CI) > build.rs 의 git 읽기 > 기록 없음. | 공식 문서가 rustc-env 의 용도로 "the hash of git HEAD"를 예로 듦(D-7). CI 재현 가능성. | 개정 |
| D-3 | git 읽기는 build.rs 가 CARGO_MANIFEST_DIR 에서 돌려요(rev-parse HEAD, status --porcelain). 링크드 워크트리도 자기 git dir 의 HEAD 를 정확히 읽어요(2026-12-03 이 워크트리 실측: HEAD e0aa6b7f9876e06549def0e9bc36b5aa5848e75f, status 비어 있음). | 워크트리 개발이 기본인 이 저장소의 실측. | 개정 |
| D-4 | 영수증 schema_version 은 2 로 올리고 읽기는 1 과 2 를 모두 받아요. 쓰는 곳은 넷(install.rs plan_receipt, update.rs 세 곳)이고 읽기 게이트는 install.rs 171행이에요(2026-12-03 코드 읽음). | deny_unknown_fields 게이트를 약화하지 않고 필드를 더하는 유일한 길. | 개정 |
| D-5 | --version 의 커밋 세그먼트는 build.rs 가 BUILD_NOTE 끝에 덧붙여요(headver API 무변경). BUILD_NOTE 를 통째로 출력하는 곳은 --version long 이 유일하고 install-inspect 와 statusline 은 첫 줄만 읽으며, 스킬도 첫 줄만 검사해요(2026-12-03 grep 실측). | 첫 줄 불변 요건과 소비자 확인. | 개정 |
| D-6 | 워크플로는 ci.yml 의 두 env 블록(148·498행)과 release.yml 에 `MOAI_BUILD_COMMIT: ${{ github.sha }}` 를 놓아요(MOAI_BUILD_NUMBER 자리 곁). | 기존 MOAI_BUILD_NUMBER 배치(2026-12-03 grep 실측). | 개정 |
| D-7 | 연구 출처: Cargo 공식 문서 Build Scripts(https://doc.rust-lang.org/stable/cargo/reference/build-scripts.html), 읽은 시각 2026-12-03. 확인 내용: cargo:rustc-env=VAR=VALUE 는 패키지 컴파일 때 환경 변수를 정해 env! 로 읽고("such as the hash of git HEAD" 예시 포함), rerun-if-env-changed 는 cargo 호출이 받은 환경 변수만 추적하며, rerun-if 가 하나도 없으면 패키지 파일 변화마다 스크립트를 다시 돌려요. | Research first 원칙(출처·읽은 시각 기록). | 개정 |

## Interview

- Q1: 빌드 커밋 기록을 어떻게 다룰까요? → A: 빌드·설치 경로라 tier 2, SPEC 초안부터. 2026-12-03 리더 배차(C-699).
- Q2: 설계 방향은? → A: build.rs 가 git 읽고 호출자 값 우선, --version 둘째 줄과 영수증 필드(schema 2)에 같은 값, 첫 줄 불변. 2026-12-03 리더 배차 지시(공식 문서 확인, HeadVer 모양 일치, git 없음·dirty·CI 정하기, 첫 줄 보존)에 따른 초안이에요.
