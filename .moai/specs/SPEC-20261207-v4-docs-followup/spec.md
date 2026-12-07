---
id: SPEC-20261207-v4-docs-followup
title: "The v4 README and docs-site follow-up: no earlier-release wording, no retired ledger word, a pinned referral sentence, and a Cargo description and install menu that match"
status: approved
revision: 1
created: 2026-12-07
branch: card/v4-readme-followup-20261207
approval: {by: leader, at: 2026-12-07, basis: "카드 노트 13405(USER-DECISION C-836, 리더)와 결정 로그 ㉜의 같은 digest: 사용자가 리더 채팅에서 위임한 goal '네가 자율적으로 판단해서 모든 의사결정을 해서' 아래의 리더 결정이에요. 사용자가 이 SPEC을 직접 고른 것은 아니에요. 리더가 head 69b2c4194b4e686a39ecfe3ea9a1f9b793729ab6에서 `moai spec show`로 직접 읽은 값이고 작성 레인이 같은 값을 다시 확인하고 옮겨 적었어요.", digest: "sha256:66045c6d78b27057ea5b1d7ea2fb92c274cd334b6314ca7567cc6085deb5849a"}
---

# The v4 README and docs-site follow-up: no earlier-release wording, no retired ledger word, a pinned referral sentence, and a Cargo description and install menu that match

## Intent

C-834가 README 4개 언어와 docs-site를 v4로 다시 썼고 NeXT `b16ee2e97c`에 랜딩됐어요. 랜딩 뒤 리뷰가 남긴 작은 어긋남 여섯 가지를 이 SPEC이 한 번에 정리해요(2026-12-07, 카드 C-836, 사용자 지시 "남은 정리를 모두 해결"을 리더가 전달).

읽은 결과(NeXT `b16ee2e97c`):
- `docs-site/src/content/docs/reference/files.md`와 ko·ja·zh 쌍이 "earlier RC"라고 적어요. v4에는 RC가 없어요.
- `README.ko.md`와 ko 문서 14쪽이 `레저`라고 적어요. 이 낱말은 "카드 장부"로 정해졌어요(결정 로그).
- `CONTRIBUTING.md`에 2026-11-14의 측정 시점을 적은 문장이 남아 있어요.
- `install/README.md`의 언어 메뉴 설명이 `install/install.sh`가 묻는 선택지와 달라요.
- 레퍼럴 링크와 "오픈소스 개발에 쓰인다"는 문장이 README 4개에 있지만 테스트가 4개 모두를 고정하지는 않았어요.
- `Cargo.toml`의 `description`이 README의 첫 문장과 달라요(`tests/cargo_metadata_test.py`가 같다고 고정하는데 그 테스트는 `moai check affected`의 선택 목록에 없어서 C-834 체크가 놓쳤어요).

## Docs

- 독자에게 바뀌는 점. 문서가 지난 릴리스 후보를 말하지 않고, 한국어 문서가 카드 장부를 한 낱말로 불러요. 설치 안내의 언어 메뉴 설명이 설치 스크립트가 실제로 묻는 것(1 English, 2 한국어, 3 日本語, 4 中文)과 같아요. 크레이트 설명 한 줄이 README 첫 문장과 같아요.
- 예: `moai --help`나 문서 사이트의 `reference/files`를 읽는 사람은 "earlier build"라는 말을 보고 어느 빌드인지 헷갈리지 않아요.
- 읽은 자료: 위 파일들(`git grep`으로 찾은 줄과 각 파일의 해당 문단), `install/install.sh`의 언어 선택 함수(150~190행), `tests/docs_scans.rs`의 레퍼럴 테스트.

## Non-goals

- 문서의 새 내용을 쓰는 일. 낱말과 문장 한 줄의 정정만 해요.
- 영어 페이지를 다시 쓰는 일. `files.md`의 한 낱말만 바꾸고 ko·ja·zh 쌍은 `moai docs-stamp`로 다시 확인 도장을 찍어요.
- `tests/cargo_metadata_test.py`를 `moai check affected`의 선택 목록에 넣는 일(체크 도구의 몫이고 이 카드 밖이에요).
- Windows·Linux에서의 확인(`not_verified`).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The English page `docs-site/src/content/docs/reference/files.md` and its `ko/`, `ja/` and `zh/` pages shall say "earlier build" where they said "earlier RC".
- REQ-2: The file `README.ko.md` and the `ko/` pages of the docs site shall use the term "카드 장부" for the card ledger, with no `레저` left.
- REQ-3: The file `CONTRIBUTING.md` shall carry no sentence that dates a measurement.
- REQ-4: The language menu description in `install/README.md` shall list the choices that `install/install.sh` asks for and how a wrong answer and any other language are handled.
- REQ-5: The test `readmes_link_each_other_and_keep_referral_link` shall check, in each of the four README files, the referral link and the open-source development sentence of that file's language.
- REQ-6: The `description` of `Cargo.toml` shall equal the opening sentence of `README.md` without its backticks.
- REQ-7: The `ja/` and `zh/` pages of `reference/commands.md` shall carry the translated `claude-doctor` row.
- REQ-8: The scan registry shall name `README.ja.md` and `README.zh.md` as files that tests of this repository open at run time.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): `git grep` finds neither `earlier RC` nor `레저` in the four README files, `docs-site` and `CONTRIBUTING.md`, and no dated measurement sentence is left in `CONTRIBUTING.md` · verify: `test -z "$(git grep -n -E 'earlier RC|레저' -- README.md README.ko.md README.ja.md README.zh.md docs-site CONTRIBUTING.md)"`
- AC-2 (REQ-5): the referral test fails when the open-source development sentence is taken out of one README and passes on the committed files · verify: `cargo test --locked --offline --test docs_scans readmes_link_each_other_and_keep_referral_link`
- AC-3 (REQ-4): the language menu description names choices 1 to 4 in the order of `install/install.sh` · verify: `grep -c '1 English, 2 한국어, 3 日本語, 4 中文' install/README.md`
- AC-4 (REQ-6): the Cargo description equals the opening sentence of `README.md` without backticks · verify: `test "$(sed -n 's/^description = "\(.*\)"$/\1/p' Cargo.toml)" = "$(sed -n 5p README.md | tr -d '`')"`
- AC-5 (REQ-1, REQ-7): every translated docs page is fresh against its English source and no page is orphaned · verify: `moai docs-sync --project .`
- AC-6 (REQ-8): the test that every file a test opens has an always scan or an exemption passes · verify: `cargo test --locked --offline --test repo_scans_table every_file_reader_has_an_always_scan_or_an_exemption`

## Scope

- write: `.moai/specs/SPEC-20261207-v4-docs-followup/spec.md`
- write: `README.ko.md`, `CONTRIBUTING.md`, `Cargo.toml`, `install/README.md`, `docs-site/src/content/docs/**`
- write: `tests/docs_scans.rs`, `tests/repo_scans_table.rs`, `tools/repo_scans.json` (a shared file: through `card line-lease`)
- forbidden: `.moai/project.yaml`, `CLAUDE.md`

## Plan

한 슬라이스예요(문서 낱말 정정과 테스트 한 개 확장이라 나눌 이유가 없어요).

1. 낱말 정정(REQ-1~3, REQ-7): `git grep`으로 찾은 줄만 고쳐요. `files.md`는 영어를 먼저 고치고 ko·ja·zh를 다시 도장 찍어요.
2. 설치 안내와 크레이트 설명(REQ-4, REQ-6).
3. 테스트(REQ-5, REQ-8): 레퍼럴 테스트를 4개 README로 넓히고, 새로 여는 두 파일을 읽기 스캔과 면제 목록에 올려요.
4. `cargo fmt --all`, `moai check affected --card`, 새 가드 테스트의 뮤턴트 한 개(README.ja.md의 문장을 지우면 테스트가 실패하는지).

## Risks

- `tools/repo_scans.json`과 `install/README.md`가 tier 2 바닥 목록에 걸려요. 그래서 이 카드는 `guard-mutant` 줄과 이 SPEC 승인이 필요해요.
- `Cargo.toml`을 바꾸면 체크의 선택이 full이 돼요(넓은 cargo 세트).
- `tests/cargo_metadata_test.py`는 이 체크로 돌지 않아요. 같음은 AC-4의 셸 명령으로 확인해요.
- `src/card/note_terms.rs`는 아직 '원장'을 '레저'로 바꾸라고 해요(C-800이 고칠 몫). 이 SPEC은 '카드 장부'를 써요.

## Interview

- Q1: 이 작업의 범위는? → A: (리더 전달, 2026-12-07, 카드 C-836) C-834 랜딩 뒤 리뷰가 남긴 정정 여섯 가지와 Cargo 설명 한 줄. 새 문서를 쓰지 않아요.
- Q2: 승인은 어떻게? → A: land-batch가 tier 2 판정이 있는 카드에 승인된 SPEC을 요구해서(`no_spec`) 이 SPEC을 늦게 더해요. 승인은 사용자 선택을 리더가 결정 노트로 적은 뒤에 옮겨 적어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 카드 장부는 한국어 문서에서 "카드 장부"로 쓰고 `레저`는 쓰지 않는다. | 결정 로그(2026-12-07)와 카드 C-800. | 낱말을 되돌리는 한 커밋. |
| D-2 | `Cargo.toml`의 `description`은 README 첫 문장(백틱 없이)으로 맞춘다. | `tests/cargo_metadata_test.py`가 같음을 고정해요. | Cargo.toml 한 줄을 되돌려요. |

## Result

작업: C-834 랜딩 뒤 남은 정정 여섯 가지와 Cargo 설명 한 줄. 근거: 카드 C-836과 이 SPEC.

체크한 개정: 체크는 `a3f909f654c01d1670ef0f62a8ef708737d8f930`에서 했어요. 기준(base)은 통합 브랜치 끝 `b16ee2e97c9115361a68c5d8405be9191d811a6a`이고 이 Result를 적은 커밋은 그 위에서 이 파일만 바꿔요.

바뀐 것: `Cargo.toml` 한 줄, `README.ko.md`와 ko 문서 14쪽(`레저`→`카드 장부`), `reference/files.md` 4개 언어, ja·zh `reference/commands.md`의 `claude-doctor` 행, `CONTRIBUTING.md` 한 문장 삭제, `install/README.md` 언어 메뉴, `tests/docs_scans.rs`의 레퍼럴 테스트 확장, `tests/repo_scans_table.rs`와 `tools/repo_scans.json`의 등록 두 줄.

검증(돌린 명령과 결과):
- `env -u CLAUDE_CODE_SESSION_ID moai check affected --card b16ee2e97c..a3f909f654`: `result=PASS`, diff_check 0, fmt 0, ledger 0, clippy 0, windows_clippy 0, test 0(targets=278, selection full, 로그 `target/check-affected-a3f909f654c0`). 앞선 세 실행은 test_tables에서 멈췄고(테스트가 읽는 README.ja.md와 README.zh.md가 등록돼 있지 않았어요) 증거로 쓰지 않아요.
- 뮤턴트: `readmes_link_each_other_and_keep_referral_link`에서 README.ja.md의 오픈소스 개발 문장을 지우면 테스트가 exit 101로 실패했고 파일을 되돌렸어요(`target/c836/mutant.log`).
- `moai docs-sync --project .`: PASS(fresh 81, orphan 0). `git diff --check`: 0. AC-1의 `git grep`: 출력 없음. AC-4의 셸 비교: 같음.

Acceptance:
- AC-1 met: 위 `git grep` 출력 없음.
- AC-2 met: 카드 체크의 `test=0`과 뮤턴트 exit 101.
- AC-3 met: 설치 스크립트의 선택지 1~4와 같은 문장으로 고쳤어요.
- AC-4 met: 셸 비교 `EQUAL`.
- AC-5 met: `moai docs-sync` PASS.
- AC-6 not_run(단독): 이 테스트 하나만 따로 돌리지 않았어요. 등록 두 줄을 더한 head에서 체크가 더는 `test_tables`에서 멈추지 않았고 `test` 단계가 통과했어요(`test=0`). 단독 실행은 리뷰어 몫이에요.

돌리지 못한 것: `tests/cargo_metadata_test.py`는 체크 선택 목록에 없어서 `not_run`이에요(AC-4의 셸 명령으로 같음만 확인했어요). Windows·Linux 결과는 없어요.
