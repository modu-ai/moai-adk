---
id: SPEC-20261208-package-version-v4
title: "패키지 버전 이름표를 v4로: Cargo.toml은 head만 담은 4.0.0, 지금 제품을 가리키는 2026.11.0-rc.1 문장만 바꿔요"
status: approved
revision: 2
created: 2026-12-08
branch: card/package-version-v4-20261208
approval: {by: user, at: 2026-12-08, basis: "리더의 USER-DECISION 노트 note:875:13617과 결정 로그 107·108(2026-12-08 14:0x·14:1x KST): 사용자가 승인하면서 Q1(CalVer 예시 2026.12.0-rc.1)과 Q2(session-check가 빌드 버전)를 골랐어요. 승인 digest는 리더가 head 5669160603의 spec.md에서 읽은 값이고, 작성 레인이 같은 head의 `moai spec show` approval_digest와 결정 로그 줄을 다시 읽어 세 곳이 같음을 확인하고 옮겨 적었어요.", digest: "sha256:0ee748a94cf3e256d6be21912ab866384551ceb70ef66d20888937e5f37ac045"}
---

# 패키지 버전 이름표를 v4로: Cargo.toml은 head만 담은 4.0.0, 지금 제품을 가리키는 2026.11.0-rc.1 문장만 바꿔요

## Intent

지금 제품은 4세대인데 `Cargo.toml`과 몇몇 문장은 아직 `2026.11.0-rc.1`이라고 말해요. 사용자 지시(결정 로그 102, 2026-12-08)는 지금 제품의 이름표만 v4로 바꾸고, 옛 설치를 읽는 코드와 승인된 기록은 그대로 두라는 것이에요. 실제 빌드 버전은 지금처럼 빌드 스크립트가 HeadVer로 찍으므로 `Cargo.toml`에는 head만 담은 고정값 `4.0.0`을 적어요.

팁 `209c112285`에서 `git grep -E "2026\.11[^ ]*-rc"`에 걸리는 253줄(이 SPEC 폴더 제외)을 나눴어요. 리더의 249줄 목록보다 4줄이 많은데, `Cargo.lock` 1줄, `src/headver.rs` 1줄, sqlite 픽스처 2개예요.

| 묶음 | 뜻 | 줄 수 | 어디 | 처리 |
| --- | --- | --- | --- | --- |
| A | 지금 제품의 이름표 | 16 | `Cargo.toml` 1, `Cargo.lock` 1, `.moai/project.yaml` 1, `CLAUDE.md` 2, `templates/github/manifest.json` 10, `.github/moai/README.md` 1 | 바꿔요 |
| B | 옛 설치를 읽는 코드·테스트·골든 파일·픽스처 | 206 | `src/**`, `tests/**`, `install/install.sh`, `install/install.ps1`, 추적 중인 `.moai-cli/**` | 그대로 |
| C | 승인된 기록과 보존 ref 이름 | 30 | `.moai/specs/**` 27, `CLAUDE.md` 보존 경계 줄 1, `src/branch_gc.rs` 1, `source-manifest.json`의 이력 문장 1 | 그대로 |
| 예시 | CalVer 형식 예시 | 1 | `skills/moai/references/internal/versioning.md` | `2026.12.0-rc.1`로 바꿔요(Interview Q1) |

버전 글자와 별개로 session-check 줄이 패키지 버전 대신 빌드 버전을 보여 주게 훅 코드 한 곳을 바꿔요(Interview Q2).

## Docs

바뀐 뒤에 달라지는 것은 이래요.

- `moai --version` 둘째 줄이 `package 4.0.0`이라고 말해요. 첫 줄의 빌드 버전은 그대로예요.
- session-check 줄은 `moai --version` 첫 줄과 같은 빌드 버전을 보여 줘요. 예: `MoAI session-check (moai 4.2650.0-dev+105): …`(전에는 패키지 버전 `moai 2026.11.0-rc.1`). 줄의 나머지는 그대로예요. 훅 코드라서 설치된 `moai`를 다시 빌드해 설치한 뒤부터 보여요.
- `skills/moai/references/internal/versioning.md`의 CalVer pre-release 예시는 `2026.12.0-rc.1`이 되고, `source-manifest.json`의 그 파일 sha256 한 줄이 따라 바뀌어요.
- 새 설치 기록(receipt)은 `version`이 `4.0.0`, `channel`이 `stable`이에요(전에는 `rc`). `channel`은 같은 설치인지 비교할 때만 읽어요. 같은 경로의 다시 빌드는 지금도 바이너리 해시가 달라 같은 거절을 받으므로 새로 막히는 경우는 없어요. 이미 있는 기록은 계속 읽어요.
- `4.0.0`은 HeadVer 모양도 옛 `YYYY.M.P` 모양도 아니라서 버전 비교가 "알 수 없음"을 돌려줘요. update와 install은 빌드 버전을 비교해서 영향이 없고, 패키지 버전을 비교하던 곳은 `src/main.rs`의 테스트 하나뿐이에요. 그 테스트는 `2026.11.0-rc.1` 글자와 비교하게 바꿔 "옛 빌드는 더 오래됐다"는 뜻을 그대로 지켜요.
- GitHub 템플릿의 `template_version`은 값을 비교하는 코드가 없어요. 테스트는 항목이 있는지만 봐요.
- 관리 구역의 Purpose 줄은 `.moai/project.yaml`의 `purpose`와 함께 손으로 고치고 `repo_claude_md` 테스트가 둘이 같은지 확인해요(`moai agents-apply`는 손댄 블록을 `conflict`로 거절해요).

읽은 자료: 카드 본문, 결정 로그 102, 249줄 목록, `build.rs`, `src/headver.rs`, `src/install.rs`, `src/hook_engine.rs`, `src/main.rs`, `src/update.rs`, `tests/repo_claude_md.rs`, `tests/docs_scans.rs`, `tests/card/github_product_templates.rs`, `docs/agents-md-maintenance.md`.

## Non-goals

- B와 C의 줄은 한 글자도 바꾸지 않아요. 추적 중인 `.moai-cli/**`도 그대로예요.
- 태그, 릴리스, 배포를 만들지 않아요. HeadVer 규칙은 `SPEC-20261208-headver-build-week`의 일이에요.
- `CLAUDE.md`의 "This rule moves no tag and no package version in `Cargo.toml`" 문장은 그대로예요. 테스트와 승인된 규칙 표가 그 문장을 고정하고 있고, 이 변경은 그 규칙이 아니라 사용자 결정으로 패키지 버전을 한 번 바꿔요.
- 버전 글자 없이 `RC1`만 쓴 곳(PR 템플릿, 라벨 동기화 주석, README의 이력 제목, 실제 ruleset 이름)은 건드리지 않아요.
- `tools/local_check.sh`의 옛 기본 브랜치 `v2026.11.0`은 이름표가 아니라서 이 일 밖이에요.
- session-check 줄은 버전 글자의 출처만 바꿔요. 다른 문장, 훅의 판정, 다른 훅은 건드리지 않아요.
- `versioning.md`의 다른 예시와 설명은 바꾸지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The package version in `Cargo.toml` and its `Cargo.lock` entry shall be `{head}.0.0`, where `{head}` is the number in the `HEADVER` file.
- REQ-2: The second line of `moai --version` shall name that package version.
- REQ-3: The project purpose in `.moai/project.yaml` and the Purpose line of the managed section of `CLAUDE.md` shall name the product as `MoAI ADK v4` in the same words.
- REQ-4: The scope rule of `CLAUDE.md` shall name the first v4 release and keep its sentence that defers the communication hub.
- REQ-5: Every `template_version` in `templates/github/manifest.json` shall equal the package version.
- REQ-6: The title and the first paragraph of `.github/moai/README.md` shall name the v4 GitHub assets and say that the work ledger is the local cards, not GitHub Issues.
- REQ-7: The change shall leave every line that reads an earlier install, names a preserved ref or records an approved SPEC byte for byte as it is.
- REQ-8: A build of this change shall still read as newer than a `2026.11.0-rc.1` build.
- REQ-9: The session-check line shall name the same build version as the first line of `moai --version`.
- REQ-10: The CalVer pre-release example in `skills/moai/references/internal/versioning.md` shall read `2026.12.0-rc.1`.

## Acceptance

- AC-1 (REQ-1, REQ-5): `Cargo.toml`의 버전이 `HEADVER`의 head에 `.0.0`을 붙인 값이고 GitHub 템플릿의 모든 `template_version`이 같은 값이에요. 어느 하나라도 어긋나면 테스트가 실패해요 · verify: `cargo nextest run --locked --offline --test docs_scans package_version_is_the_head_alone`
- AC-2 (REQ-2, REQ-8): `--version` 둘째 줄에 `package 4.0.0`이 있고, 이 빌드의 버전은 `2026.11.0-rc.1`보다 새 것으로 읽혀요 · verify: `cargo nextest run --locked --offline --bin moai version_flag_reports_the_headver_build`
- AC-3 (REQ-3): 관리 구역의 Purpose 줄과 `.moai/project.yaml`의 `purpose`가 같은 글이에요 · verify: `cargo nextest run --locked --offline --test repo_claude_md`
- AC-4 (REQ-3, REQ-4, REQ-6): `purpose`, `CLAUDE.md`의 범위 문장과 관리 구역, `.github/moai/README.md`의 제목과 첫 문단에 `2026.11.0-rc`와 `RC1`이 없어요 · verify: `cargo nextest run --locked --offline --test docs_scans current_product_text_carries_no_rc_label`
- AC-5 (REQ-7): 옛 설치를 읽는 동작과 보존 ref 테스트가 그대로 통과해요. 그리고 `git diff <기준>..<head>`에서 `2026.11`이 든 삭제 줄은 A의 16줄과 CalVer 예시 1줄뿐이에요(손으로 대조해 Result에 적어요) · verify: `cargo nextest run --locked --offline --test branch_gc_cli --test update_headver --test project_update_keep_cli --test session_check_behind_cli --test install_cli`
- AC-6 (REQ-9): session-check 줄이 `moai <빌드 버전>`을 담고 패키지 버전 글자를 담지 않아요 · verify: `cargo nextest run --locked --offline --test session_check_behind_cli the_session_check_line_names_the_build_version`
- AC-7 (REQ-10): `versioning.md`의 예시가 `2026.12.0-rc.1`이고 스킬 파일의 sha256 목록이 파일과 맞아요 · verify: `cargo nextest run --locked --offline --test docs_scans --test source_manifest_facts`

## Scope

- write: `.moai/specs/SPEC-20261208-package-version-v4/spec.md`
- write: `Cargo.toml`, `Cargo.lock`, `.moai/project.yaml`, `CLAUDE.md`, `templates/github/manifest.json`, `.github/moai/README.md`
- write: `src/main.rs`(`--version` 테스트 블록만), `tests/docs_scans.rs`
- write: `src/hook_engine.rs`(session-check 줄의 버전 글자만), `tests/session_check_behind_cli.rs`
- write: `tests/install_cli.rs`(지금 빌드의 설치 기록 `channel`을 단언하는 한 줄만; 구현 중에 더했어요)
- write: `skills/moai/references/internal/versioning.md`(CalVer 예시 한 줄)
- write(공유 파일, `card line-lease`로): `skills/moai/references/source-manifest.json`, `tools/repo_scans.json`(`docs_scans`가 새로 읽는 다섯 경로의 `always` 스캔 항목 하나; 구현 중에 더했어요)
- read-only: `build.rs`, `src/headver.rs`, `src/install.rs`, `tests/repo_claude_md.rs`, `tests/source_manifest_facts.rs`
- forbidden: `.github/workflows/**`, `.moai-cli/**`, `src/branch_gc.rs`, `src/hook_guards*`, `tests/fixtures/**`

## Plan

1. HeadVer 개발 빌드 형식(`SPEC-20261208-headver-build-week`의 둘째 슬라이스)이 랜딩한 팁에서 구현 브랜치를 따요. 그 변경과 이 일이 `src/main.rs`의 같은 테스트 블록을 만져요.
2. 테스트를 먼저 써서 지금 값에서 실패하는 것을 확인해요.
3. 파일을 고치고 `Cargo.lock`은 오프라인 빌드가 갱신한 한 줄만 담아요.
4. 카드 체크와 새 테스트의 뮤턴트(버전 한 곳을 되돌리거나 session-check가 다시 패키지 버전을 쓰면 실패)를 돌리고 리뷰를 받아요.
5. 랜딩한 라운드에서 리더가 새 팁의 `moai`를 설치하고 사용자 스킬 사본을 맞춰요.

## Risks

- session-check 줄 변경은 훅 코드라서 랜딩해도 설치된 `moai`를 바꾸기 전에는 옛 글자가 보여요.
- `versioning.md`는 HeadVer 셋째 슬라이스도 고쳐요. 같은 줄이 겹치면 랜딩이 `stale_base`로 멈추고, 스킬 sha256 목록은 합친 뒤 다시 맞춰야 해요.
- `Cargo.toml` 버전이 바뀌면 랜딩 뒤 모든 워크트리의 첫 빌드가 이 패키지를 처음부터 다시 만들어요.
- `.github/` 아래를 바꾸지만 README 한 파일이고 워크플로와 설정은 그대로예요.
- `CLAUDE.md`는 HeadVer 첫째 슬라이스도 고쳐요. 줄이 달라서 랜딩 때 합치면 되지만 같은 줄이 겹치면 랜딩이 `stale_base`로 멈춰요.
- 테스트와 체크는 Mac에서만 돌려요. Linux와 Windows 결과는 릴리스 CI가 확인해요.

## Interview

- Q1: `skills/moai/references/internal/versioning.md`의 CalVer 절에 있는 예시 `2026.11.0-rc.1`도 바꾸나요? → A: 바꿔요. `2026.12.0-rc.1`로 적어 CalVer 모양은 지키고 이 제품의 옛 이름표는 없애요(사용자, 결정 로그 107).
- Q2: session-check 줄이 패키지 버전 대신 빌드 버전(`{head}.{yearweek}.0-dev+N`)을 보여 주게 바꾸나요? → A: 이번에 함께 바꿔요(사용자, 결정 로그 107).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 패키지 버전은 head만 담은 `4.0.0`으로 고정해요. | 사용자 결정 102. 실제 버전은 `build.rs`가 찍어요. | `Cargo.toml`을 되돌려요. |
| D-2 | 관리 구역은 `moai agents-apply`가 아니라 `.moai/project.yaml`과 함께 손으로 고쳐요. | 결정 로그 2026-11-20과 `docs/agents-md-maintenance.md`. 카드 본문의 재생성 표현은 낡았어요. | 두 줄을 되돌려요. |
| D-3 | `.github/moai/README.md` 첫 문단은 버전 글자만 갈지 않고 문장을 고쳐요. | 글자만 갈면 "GitHub Issues가 v4의 작업 레저"라는 틀린 문장이 돼요. | README를 되돌려요. |
| D-4 | 새 테스트는 `tests/docs_scans.rs`와 `tests/session_check_behind_cli.rs`에 넣어요. | 두 파일이 이미 필요한 값을 읽고, 새 테스트 파일은 공유 목록까지 고쳐야 해요. | 별도 파일로 옮겨요. |
| D-5 | CalVer 예시는 `2026.12.0-rc.1`로 바꿔요. | 사용자 결정 107. | 한 줄과 sha256을 되돌려요. |
| D-6 | session-check 줄은 `BUILD_VERSION`을 써요. | 사용자 결정 107. 설치 기록의 `version`은 패키지 버전 그대로예요. | 훅 코드 한 줄을 되돌려요. |

## Result

팁 `fdff5f2237`에서 구현했고 verify 명령을 적힌 그대로 돌렸어요. AC-1·4·7은 코드 head `cdad3a3e3c`, AC-5는 `4fbe4949f5`, AC-2·3·6은 `06b93ba26d`에서 돌렸어요. 그 뒤 변경은 `tests/install_cli.rs` 한 줄, 스캔 이름, `tests/docs_scans.rs`가 상태 폴더 이름을 제품 상수로 읽게 한 것, 이 SPEC의 글이에요.

- AC-1: met · `package_version_is_the_head_alone` 통과.
- AC-2: met · `version_flag_reports_the_headver_build` 통과.
- AC-3: met · `repo_claude_md` 24개 통과.
- AC-4: met · `current_product_text_carries_no_rc_label` 통과.
- AC-5: met · 5개 바이너리 48개 통과. `06b93ba26d`에서는 설치 기록 `channel`을 `rc`로 단언한 한 줄이 실패해 `stable`로 고쳤어요. 삭제된 `2026.11` 줄은 17줄(A 16줄과 CalVer 예시 1줄)뿐이에요.
- AC-6: met · `the_session_check_line_names_the_build_version` 통과.
- AC-7: met · `docs_scans`와 `source_manifest_facts` 28개 통과.

SPEC에 없던 변경은 둘이에요. `tools/repo_scans.json`에 전용 스캔 `product-version-labels`를 더했고(`docs_scans`가 새로 읽는 다섯 경로), `tests/install_cli.rs`의 한 줄을 고쳤어요. D-4의 근거 "새 테스트 파일은 공유 목록까지 고쳐야 해요"와 달리 기존 파일에 넣어도 공유 목록 한 곳을 고쳐야 했어요.
