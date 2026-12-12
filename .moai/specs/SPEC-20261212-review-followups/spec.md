---
id: SPEC-20261212-review-followups
title: "the non-blocking review findings of the release CI time and the development build version are settled, one item at a time"
status: approved
revision: 1
created: 2026-12-12
approval: {by: user, at: 2026-12-12, basis: "사용자가 리더 채팅의 승인 질문에서 '승인 (Recommended)'을 골랐어요(2026-12-12 21:11 KST; USER-DECISION 노트 14827, 결정 로그 279행)", digest: "sha256:e8a1675759e0d3be605bb368a36c33b7035256d926c965091d464a1fcf8e3461"}
---

# the non-blocking review findings of the release CI time and the development build version are settled, one item at a time

## Intent

두 리뷰가 PASS를 주면서 차단하지 않는 지적을 남겼어요: `SPEC-20261212-release-ci-time`(노트 14792의 N1~N8)과 `SPEC-20261212-dev-build-version`(노트 14818의 다섯 줄). 이 SPEC은 항목마다 고칠지 둘지를 근거와 함께 정하고, 고칠 것만 고쳐요. 게이트를 약하게 하는 변경은 없어요. 아래 "Decisions" 표가 항목별 결정이고, 요구사항은 코드·워크플로·문서를 실제로 바꾸는 항목만 담아요.

## Docs

- 릴리스 전체 세트를 말하는 글(`CLAUDE.md` Verify 줄, `.github/moai/README.md`의 `release.yml` 줄)이 문서 전용 모드를 같이 말해요: 이전 릴리스 태그부터 `docs-site/`·`docs/`·루트 `README*`만 바뀌면 Rust check를 건너뛰어요.
- 개발 빌드 모양을 말하는 글(README 네 언어, `start/install.md`와 `help/glossary.md` 네 언어)이 `{head}.{yearweek}.{serial}-dev+{build}`와 serial이 그 주의 다음 릴리스 번호라는 것을 말해요.
- `moai build-number next`의 `env`가 이제 세 변수예요: `MOAI_LOCAL_BUILD=<n> MOAI_DEV_SERIAL=<s> SOURCE_DATE_EPOCH=<초>`. 빌드가 `next`가 번호를 정한 시각의 주를 그대로 따르니, 주 경계를 사이에 두고 빌드해도 버전이 어긋나지 않아요.

## Non-goals

- N1(문서 전용 모드가 README·docs-site를 읽는 Rust 테스트도 건너뛰는 것)은 결정 263의 D가 정한 일이라 바꾸지 않아요. 사용자에게 알리기만 해요(Decisions).
- 릴리스 run 전체를 보는 AC-8(`SPEC-20261212-release-ci-time`)과 AC-7(`SPEC-20261212-dev-build-version`)은 랜딩 뒤 리더의 확인이라 그대로 `not_run`이에요.
- 사용자 프로젝트에 나가는 일반 HeadVer 설명(`src/versioning.rs`, `skills/moai/references/internal/versioning.md`)은 고치지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the plan's mode step asks git whether a release tag's commit is an ancestor of the pushed commit and git answers with an error (neither yes nor no), the step shall set the mode `full` and name the reason in its log. · failure: none — the answer is `full`
- REQ-2: When `moai build-number` reads the remote tags and the output of git is not valid UTF-8 text, it shall refuse with the reason and record nothing. · failure: none — the refusal is the failure
- REQ-3: When `moai build-number next` has recorded a number, its `env` text shall also hold `SOURCE_DATE_EPOCH=<seconds>`, the clock the version was read at, so a build that follows takes its yearweek from that clock. · failure: none — the text is built from the number just recorded
- REQ-4: While a test build carries any third number of its week (`MOAI_DEV_SERIAL` of 0 or more), the update tests shall hold. · failure: none — a test either holds or fails
- REQ-5: While a document states the development build version, it shall state `{head}.{yearweek}.{serial}-dev+{build}` with the serial as the next release number of the week.
- REQ-6: While a document speaks of the release CI's check set, it shall say that a release whose changes since the previous release tag are only under `docs-site/`, `docs/` or a root `README*` skips the Rust checks.
- REQ-7: The header comment of `release.yml` shall say that the builds start beside the checks and that only a run whose `ci` succeeded is a release.
- REQ-8: The pin tests of the check workflow shall hold its one record upload to the path `bucket-record/` with one day of retention and its one download to the path `records`.
- REQ-9: The tally tests shall fail a set of buckets that together ran more tests than the total they see.

## Acceptance

- AC-1 (REQ-1): the plan's mode step, run in a throwaway repository with a `git` that answers `merge-base --is-ancestor` with exit 128 for the newest tag, answers `full` and names the git error instead of reading an older tag · verify: `cargo test --locked --offline --test card release_ci_time_plan_mode`
- AC-2 (REQ-2): a tag name that is not UTF-8 on the remote makes `build-number next` and `show` refuse and record nothing · verify: `cargo test --locked --offline --test build_number_cli non_utf8`
- AC-3 (REQ-3): the answer's `env` holds the three variables, and a build made with them reports the yearweek of that clock, also when the build starts in the week after it · verify: `cargo test --locked --offline --test build_number_cli epoch`
- AC-4 (REQ-4): `tests/update_headver.rs` passes when the test binary is built with `MOAI_DEV_SERIAL=0` and with `MOAI_DEV_SERIAL=3` · verify: `cargo test --locked --offline --test update_headver` and the same with the variable set
- AC-5 (REQ-5, REQ-6): the four READMEs, the install and glossary pages of the four languages, `.github/moai/README.md` and `CLAUDE.md` state what REQ-5 and REQ-6 say and the old form `{head}.{yearweek}.0-dev+{build}` appears in none of them · verify: `cargo test --locked --offline --test card release_branch_version::claude_md` and `cargo test --locked --offline --test docs_scans`
- AC-6 (REQ-7, REQ-8, REQ-9): the header comment says so, a changed record upload path, retention or count fails the rule, and a tally with more run than total fails with the bucket named · verify: `cargo test --locked --offline --test card github_workflow_rules` and `cargo test --locked --offline --test card release_ci_time_tally`

## Scope

- write: `.moai/specs/SPEC-20261212-review-followups/`, `.moai/specs/SPEC-20261212-release-ci-time/spec.md` (Result and Scope text only), `.github/workflows/release.yml` (the plan's ancestor check and the header comment), `.github/moai/README.md`, `CLAUDE.md`, `src/build_number.rs`, `tests/build_number_cli.rs`, `tests/update_headver.rs`, `tests/card/github_workflow_rules.rs`, `tests/card/release_ci_v4.rs`, `README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md`, `docs-site/src/content/docs/start/install.md`, `docs-site/src/content/docs/help/glossary.md`, `docs-site/src/content/docs/ko/start/install.md`, `docs-site/src/content/docs/ko/help/glossary.md`, `docs-site/src/content/docs/ja/start/install.md`, `docs-site/src/content/docs/ja/help/glossary.md`, `docs-site/src/content/docs/zh/start/install.md` and `docs-site/src/content/docs/zh/help/glossary.md`
- read-only: `.github/workflows/candidate-target.yml`, `tools/local_check.sh`
- forbidden: any change that weakens a check, a pin or a gate; the release plan's numbering; `Cargo.toml`

## Plan

1. The items that wait for the landing of the development build version card are done after its head is on `NeXT`: REQ-2, REQ-3, REQ-4 and the dev-form wording of REQ-5.
2. Write the tests first (RED): the plan test with a `git` shim that fails the ancestor check, the non-UTF-8 tag, the `SOURCE_DATE_EPOCH` text and a build across a week boundary, the update tests under a nonzero serial, the artifact pin and the tally fixture.
3. Make them pass, then fix the texts (REQ-5 to REQ-7) and the two SPEC corrections.
4. Run `check affected --card`, and the update tests once more with a nonzero `MOAI_DEV_SERIAL`.

## Risks

- A `git` shim in a test is a script on `PATH`: it must pass every other call to the real git unchanged, or the test would test the shim.
- `SOURCE_DATE_EPOCH` in the build's environment also changes the date in the build's second line to the date `next` ran; the two are minutes apart.
- Twelve documents change in three languages: a translation slip would not fail a test, so the wording stays close to the existing sentence of each file.

## Interview

- Q1: 비차단 지적을 어떻게 다룰까요? → A: 리더 지시: 항목마다 고칠지·둘지와 근거를 정하고 고칠 것은 고쳐요. 게이트를 약하게 하는 변경은 하지 않아요.

## Decisions

| Id | Item | Decision | Basis |
| --- | --- | --- | --- |
| D-1 | N1: docs-only mode also skips Rust tests that read README or docs-site files | leave, tell the user | decision 263 D chose the mode; the landing's own check already ran those tests on each change |
| D-2 | N2: the Result of the release CI time SPEC says the default call is one job | fix the text: the default call runs the `check` job and then `tally`, with the same outputs | the review read `candidate-target.yml` lines 409-411 |
| D-3 | N3: a git error in the ancestor check reads an older tag | fix (REQ-1) | a doubt is `full`, like every other doubt of the mode step |
| D-4 | N4: the artifact rule allows upload and download without path and count | fix (REQ-8) | the rule should pin what the workflow does |
| D-5 | N5: no fixture for a tally whose buckets ran more than the total | fix (REQ-9) | the line exists and has no test |
| D-6 | N6: the comment says a build never starts on an unchecked commit | fix (REQ-7) | no longer true, the aggregate `ci` is the guard |
| D-7 | N7: the SPEC Scope list lacks two test files | fix the Scope text | the card changed them for a stated reason |
| D-8 | N8: AC-8 and the card criterion that wait for a real release run | leave `not_run` | needs the first release run after the landing |
| D-9 | N8: docs say "the release's full set" | fix (REQ-6) | docs mode skips the Rust checks |
| D-10 | C1: update tests assume a third number of 0 | fix (REQ-4) | a build with `MOAI_DEV_SERIAL` of 1 or more would fail them |
| D-11 | C2: a tag output read error reads as no tags | fix (REQ-2) | an unreadable answer must refuse, like every unreadable answer |
| D-12 | C3: the serial belongs to the week `next` ran in and the yearweek to the build's clock | fix (REQ-3) | `SOURCE_DATE_EPOCH` is the clock `build.rs` already reads; no new variable |
| D-13 | C4: README and docs say the old form | fix (REQ-5) | the form changed with the development build version SPEC |
