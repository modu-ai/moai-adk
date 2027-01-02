---
id: SPEC-20261212-dev-build-version
title: "a development build carries the next release number and counts its build from 1 for each version"
status: approved
revision: 2
created: 2026-12-12
approval: {by: user, at: 2027-01-02, basis: "2027-01-02 사용자 승인, 리더 채팅", digest: "sha256:8ad381e918a5cbfe833638932a09a48ef2e0d484c343509b3f48943da7ffe151"}
---

# a development build carries the next release number and counts its build from 1 for each version

## Intent

사용자 결정 269(2026-12-12)로 개발 빌드는 그 주에 아직 나오지 않은 다음 릴리스 번호를 달고, 빌드 번호를 버전마다 1부터 세요(개정 1, 구현됨). 2027-01-02 12:39 사용자 정정(결정 로그 968행)으로 표기를 `-dev+{build}`에서 `-dev.{build}`로 바꿔요. 번호를 정하는 규칙은 그대로예요. 2027-01-04 00:00 UTC 전의 빌드는 `4.2653.0-dev.{build}`, 그 뒤는 `4.2701.0-dev.{build}`예요.

원하는 순서는 `4.2652.2 < 4.2653.0-dev.1 < 4.2653.0-dev.2 < 4.2653.0 < 4.2701.0-dev.1 < 4.2701.0`이에요. 예전에 만든 두 표기(`-dev+{build}`, `{head}.{yearweek}.{build}-dev`)도 계속 읽고 순서가 맞아야 해요.

## Docs

개발 빌드를 설치하는 사람은 `moai build-number next`를 한 번 부르고 그 답의 `env`를 빌드에 그대로 줘요.

```
$ moai build-number next --project .
{"build": 2, "serial": 0, "version": "4.2653.0-dev.2", "env": "MOAI_LOCAL_BUILD=2 MOAI_DEV_SERIAL=0", "recorded": true, ...}
$ MOAI_LOCAL_BUILD=2 MOAI_DEV_SERIAL=0 cargo build --release
$ moai --version
moai 4.2653.0-dev.2 (rust)
```

변수를 주지 않은 일반 빌드는 `….0-dev.0`이에요.

## Non-goals

- 정식 릴리스의 번호, 브랜치, 태그, `plan` 잡의 번호 매기기는 바뀌지 않아요.
- `{serial}`과 `{build}`를 정하는 규칙(원격 태그 읽기, 버전마다 1부터, 기록 줄)은 바뀌지 않아요.
- `Cargo.toml`의 패키지 버전과 `HEADVER`는 바뀌지 않아요.
- 사용자 프로젝트에 나가는 일반 HeadVer 설명(`src/versioning.rs`, `skills/moai/references/internal/versioning.md`, `{head}.{yearweek}.{build}-dev`)은 이 저장소의 개발 빌드 표기가 아니라서 고치지 않아요.
- 이미 배포한 옛 바이너리가 새 표기를 읽는 방식은 바꿀 수 없어요(Risks).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: While a build is not a release build, the build script shall report the version `{head}.{yearweek}.{serial}-dev.{build}` with `{serial}` taken from `MOAI_DEV_SERIAL`, or 0 when it is unset or empty, and `{build}` and `{yearweek}` as before.
- REQ-2 (REQ-1): IF `MOAI_DEV_SERIAL` is not a whole number from 0 in decimal digits without a sign or leading zero that fits `u32`, or it is set together with `MOAI_RELEASE_VERSION`, THEN the build script shall stop the build and name the variable.
- REQ-3: When `moai build-number next` runs, it shall read the tags `moai-adk-v{head}.{yearweek}.{serial}` of the project's remote `origin` and take as `{serial}` one above the highest serial the tags of that head and week use, or 0 when none uses one.
- REQ-4 (REQ-3): IF the remote tags cannot be read (no `origin`, an unreachable remote, a read that runs past 30 seconds) or a tag of that head and week has another shape than `{head}.{yearweek}.{serial}`, THEN `moai build-number next` shall refuse with the reason, record no number and take no serial of 0.
- REQ-5: When `moai build-number next` hands out a number, it shall give one above the highest number recorded for the same version `{head}.{yearweek}.{serial}` and above the highest build of an installed `versions/` folder of the same version in any of the three development forms, starting at 1 for a version that has neither. · failure: none — an unreadable record or folder list is REQ-9
- REQ-6: When `moai build-number next` has recorded a number, its answer shall carry the build, the serial, the version `{head}.{yearweek}.{serial}-dev.{build}` and an `env` text holding both `MOAI_LOCAL_BUILD` and `MOAI_DEV_SERIAL`. · failure: none — a refusal prints no answer (REQ-4)
- REQ-7: When `moai build-number next` writes a record line, the line shall name the version after its three fields. · failure: none — a line that cannot be written gives no number (as today)
- REQ-8: An earlier record line of three fields shall stay readable and count for no version.
- REQ-9 (REQ-7): IF the numbers recorded for one version are not strictly increasing, or a line is not whole, THEN `moai build-number` shall refuse the record and leave it as it is.
- REQ-10: When `moai build-number show` runs, it shall read the remote tags like REQ-3 and answer the version, the serial and the number the next run would give, and write nothing. · failure: none — the reasons of REQ-4 refuse it the same way
- REQ-11: When two versions are compared, the order shall be `4.2652.2 < 4.2653.0-dev.1 < 4.2653.0-dev.2 < 4.2653.0 < 4.2701.0-dev.1 < 4.2701.0`. · failure: none — a comparison has no failing step
- REQ-12: While the running or installed build is a development build in any of the three forms, the update gate, the channel choice and the version guard shall read it as a development build and keep the rules they have today for the dev form. · failure: none — a refused version installs nothing, as today
- REQ-13: While `CLAUDE.md` describes the development build version, it shall state the form `{head}.{yearweek}.{serial}-dev.{build}`, the serial as the next release number, the build counted from 1 for each version, and `MOAI_DEV_SERIAL` beside `MOAI_LOCAL_BUILD`.
- REQ-14: The version reader shall read `{head}.{yearweek}.{serial}-dev+{build}` as the same version as `{head}.{yearweek}.{serial}-dev.{build}`.
- REQ-15: The version reader shall read the earliest form `{head}.{yearweek}.{build}-dev` with its third number as the build number and a serial of 0, as today.
- REQ-16 (REQ-12): IF the text after `-dev.` in a release tag or folder name is not 1 to 9 decimal digits without a leading zero, THEN the version guard shall refuse the name.

## Acceptance

- AC-1 (REQ-1, REQ-2): the build version follows REQ-1 on fixtures (`4.2653.0-dev.1`, `4.2650.1-dev.7`), and each refusal of REQ-2 is named · verify: `cargo test --locked --offline --lib headver::`
- AC-2 (REQ-3, REQ-4): the serial tests over a throwaway bare `origin` pass unchanged except for the printed form · verify: `cargo test --locked --offline --test build_number_cli serial`
- AC-3 (REQ-5, REQ-6, REQ-7, REQ-8, REQ-9): the counter counts 1, 2, 3 in one version, takes the floor from installed folders of all three forms, and answers the new form · verify: `cargo test --locked --offline --test build_number_cli`
- AC-4 (REQ-10): `show` answers the version in the new form and writes nothing · verify: `cargo test --locked --offline --test build_number_cli show`
- AC-5 (REQ-11, REQ-14, REQ-15): the ordering of REQ-11 holds through `headver::compare` and `is_newer`, `-dev+3` equals `-dev.3`, `-dev+3 < -dev.4`, `-dev.3 < -dev+4`, and the earliest form keeps its order · verify: `cargo test --locked --offline --lib headver::`
- AC-6 (REQ-12, REQ-16): the channel of a `-dev.N` version is not rc, the version guard accepts `4.2653.0-dev.1` and refuses `-dev.`, `-dev.01`, `-dev.x`, `-dev.1.2`, and no check runs for an installed `-dev.N` build · verify: `cargo test --locked --offline --lib auto_update::` and `cargo test --locked --offline --test auto_update_cli --test update_headver`
- AC-7 (REQ-13): `CLAUDE.md` states the rule of REQ-13 · verify: `cargo test --locked --offline --test card release_branch_version::claude_md`
- AC-8 (REQ-1): the version examples of the four READMEs and of `docs-site` use `-dev.` and the site check passes · verify: `cargo test --locked --offline --test docs_scans`
- AC-9 (REQ-1, REQ-6): the installed review build reports `{head}.{yearweek}.{serial}-dev.{n}` · verify: manual: run `moai build-number next`, build with its `env`, read `moai --version`

## Scope

- write: `.moai/specs/SPEC-20261212-dev-build-version/`, `CLAUDE.md`, `build.rs`, `src/headver.rs`, `src/local_build.rs`, `src/build_number.rs`, `src/ops/build_number.rs`, `src/main.rs`, `src/auto_update.rs`, `tests/build_number_cli.rs`, `tests/update_headver.rs`, `tests/auto_update_cli.rs`, `tests/docs_scans.rs`, `tests/card/release_branch_version.rs`, `README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md`, `docs-site/src/content/docs/`
- read-only: `src/versioning.rs`, `skills/moai/references/internal/versioning.md`, `install/install.sh`, `install/install.ps1`, `.github/workflows/release.yml`
- forbidden: the release plan and the tags, the release workflow, `Cargo.toml` version, `HEADVER`, any step that pushes or tags

## Plan

1. Write the tests of AC-1 to AC-7 first and see them fail (RED): the headver order table with the three forms, the version guard table, the channel case, the counter floor with `.N` folders.
2. `src/headver.rs`: `dev_version_at` writes `-dev.{build}`; `shape` reads `dev.{build}`, `dev+{build}` and the earliest form.
3. `src/auto_update.rs`: `channel_of` and `version_allowed`.
4. `src/build_number.rs`: `installed_floor` reads the three folder forms.
5. The test in `src/main.rs`, `tests/docs_scans.rs`, `CLAUDE.md`, the READMEs and `docs-site` in en, ko, ja and zh, then the translation stamps.
6. Run `check affected --card`.

## Risks

- A `moai` built before this change reads `-dev.N` as the release `{head}.{yearweek}.{serial}` (its reader knows only the suffix `dev` alone) and puts it on the rc channel. Observed in code at `b2f4936329` (`src/headver.rs` `shape`, `src/auto_update.rs` `channel_of`), not run. An old process that still runs after the installed link moved to a `-dev.N` build could install a later release over it; `MOAI_AUTO_UPDATE=off` prevents that.
- A `-dev.N` build ranks above an equal `-dev+N` only by number, so two builds with the same number in the two forms compare equal. The counter never reuses a number within a version, so this needs a hand-set number.
- Every test and document that spells the old form must change in one commit, or `docs_scans` and the `CLAUDE.md` pin fail.

## Interview

- Q1: 개발 빌드의 번호 규칙을 어떻게 바꿀까요? → A: 사용자 결정 269(2026-12-12, 리더 채팅): 다음 릴리스 번호, 버전마다 build 1부터, 태그를 못 읽으면 실패.
- Q2: 표기를 어떻게 할까요? → A: 사용자 정정(2027-01-02 12:39): `-dev.N`. 번호는 공식 규칙대로.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | A new variable `MOAI_DEV_SERIAL` carries the third number of a development build; unset is 0 | the build script stays offline | stop reading it in `build.rs` |
| D-2 | `moai build-number next` and `show` read the tags with one bounded `git ls-remote --tags origin` | the release plan reads the same tag family | give the serial by hand |
| D-3 | The serial is one above the highest tag serial of the head and week | one rule for the plan and the development builds | none |
| D-4 | The record line gains a fourth field, the version | the counter restarts for each version | read the old record only |
| D-5 | The `env` text of the answer holds both variables | one variable alone builds a version that compares below the release | print two fields |
| D-7 | The suffix is `-dev.{build}`, a SemVer pre-release identifier | user correction of 2027-01-02 12:39 | write `-dev+{build}` again; the reader keeps both |
| D-8 | `-dev+N` and `-dev.N` share one number space and order by the number | the same counter hands out both | rank one form above the other |
| D-9 | The general HeadVer description for user projects keeps `{head}.{yearweek}.{build}-dev` | it is another rule for other projects (Non-goals of revision 1) | a separate SPEC |

## Result

개정 1은 구현됐어요(커밋 `ed38d3f91f`와 이어진 수정, AC-1~AC-6 met, AC-7 not_run).

개정 2는 커밋 `1c95db739f`에 구현했어요(C-1213). 카드 검사 결과와 AC별 판정은 C-1213의 READY 노트에 적어요.

- 고치기 전 실패(로컬): `src/headver.rs` 단위 테스트 6개, `installed_floor` 테스트 1개, `auto_update` guard 테스트 2개가 실패했어요. 고친 뒤 `headver.rs` 단위 테스트 23개가 통과했어요. 나머지 테스트의 고친 뒤 결과는 카드 검사에 있어요.
- glossary, install, statusline의 ko·ja·zh 9개 페이지는 이 변경 전부터 `source_blob`이 뒤처져 있었어요. 옛 원문 이후의 영어 변경이 번역에 모두 있는 것을 확인한 뒤 스탬프를 찍었어요.
- quickstart 4개 페이지의 `4.2650.0-dev+116`은 그때 설치된 빌드 이름을 적은 HTML 주석이라 그대로 뒀어요.
- 설치된 moai(4.2652.2)의 `build-number next`는 새로 설치하기 전까지 version 글자를 예전 형식으로 보여 줘요. 빌드가 읽는 env 값은 같아요.

개정 2의 AC별 판정이에요. 카드 검사는 GitHub Actions에서 head `1b0c87b317`(코드가 같은 head)로 `result=PASS`였어요.

- AC-1: met — `headver::` 단위 테스트(카드 검사에 포함). 고치기 전에는 6개가 실패했어요.
- AC-2: met — `build_number_cli` 23개.
- AC-3: met — `build_number_cli` 23개.
- AC-4: met — `build_number_cli` 23개.
- AC-5: met — `headver::` 순서 테스트(`the_plus_and_dot_forms_read_as_one_number_space` 포함).
- AC-6: met — `auto_update::` guard 테스트, `auto_update_cli` 17개, `update_headver` 6개.
- AC-7: met — `release_branch_version::claude_md_states_the_build_week_rule_in_flow_8_and_the_headver_section`.
- AC-8: met — `docs_scans` 20개(로컬 `1b0c87b317`에서도 통과).
- AC-9: met — `1b0c87b317`을 `MOAI_LOCAL_BUILD=2 MOAI_DEV_SERIAL=0`으로 빌드해 `moai --version`을 읽었어요: `moai 4.2653.0-dev.2 (rust)`.
