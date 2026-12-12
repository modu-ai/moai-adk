---
id: SPEC-20261208-headver-build-week
title: "HeadVer: yearweek는 빌드한 주, 개발 빌드는 .0-dev+build, 릴리스는 .0부터"
status: approved
revision: 1
created: 2026-12-08
approval:
  by: user
  at: 2026-12-08
  basis: "사용자가 리더 대화의 선택지(AskUserQuestion)에서 직접 고른 승인(결정 로그 101, 카드 노트 13594); D-3·D-4 그대로, SPEC은 쪼개지 않아요; 리더가 기록 직전에 moai spec show 로 digest 를 읽었고 작성 레인도 head b04da7c29294808068a3e4491b0f8de89cb35025 에서 다시 읽어 같음을 확인했어요"
  digest: "sha256:a1e5796587e2b342268ec8842f503181e11987fb2a9486e28e19ba50341d1859"
---

# HeadVer: yearweek는 빌드한 주, 개발 빌드는 .0-dev+build, 릴리스는 .0부터

## Intent

사용자가 2026-12-08 에 HeadVer 정책을 다시 정했어요(결정 98, `docs/decisions-2026-11-08.md`). 공식 README 와 작성자 글, 공식 bash 예제를 읽은 결과 `{yearweek}` 는 빌드할 때의 ISO-8601 주예요. 그래서 2026-11-25 의 SPEC(`SPEC-20261125-headver-weekly-release`)이 정한 "배포하는 월요일의 주(다음 월요일)" 는 버리고, 개발 빌드는 `{head}.{yearweek}.0-dev+{build}` 로, 릴리스는 같은 head·주에서 `.0` 부터 올라가요. 사용자 말: "0-dev+(빌드 번호)가 개발이고 릴리즈 .0으로 시작하도록 하자. 버저닝 기본 정책이 0으로 먼저 시작하는게 맞다."

이 SPEC 은 `SPEC-20261125-headver-weekly-release` 의 REQ-1(개발 빌드 모양), REQ-4(비교), REQ-5(릴리스 주), REQ-11·REQ-12(문서와 CLAUDE.md)를 대체해요. 나머지(릴리스 브랜치 모양 `release/v{head}.{yearweek}.{n}`, 브랜치 이름 검사, NeXT 위 검사, 읽기 전용 토큰 등)는 그대로예요. 코드를 바꾸기 전에 사용자가 이 SPEC 의 digest 를 승인해야 해요(tier 2: `.github`, `CLAUDE.md`).

## Docs

- 개발 빌드의 `moai --version` 첫 줄이 `moai 4.2650.0-dev+123 (rust)` 처럼 바뀌어요. 한 번의 `+` 뒤 숫자가 계속 올라가는 빌드 번호이고 세 번째 숫자는 개발 빌드에서 늘 0이에요.
- 릴리스는 `4.2650.0`, 같은 주에 한 번 더 내면 `4.2650.1` 이고 브랜치 `release/v4.2650.0`, 태그 `moai-adk-v4.2650.0` 이에요. 주는 푸시한 UTC 날짜가 속한 ISO 주예요(월요일에 푸시해도 그 주).
- 하이브리드 설치(`~/.moai/versions/<version>/`)의 폴더 이름이 새 모양을 따라요. 이전 모양(`4.2649.78-dev`)의 폴더도 계속 읽혀요.
- CLAUDE.md 의 "Development build versions (HeadVer)" 절과 Flow 8 이 같은 규칙을 말해요. 제품이 출하하는 versioning 글과 `Versioning:` 줄도 같아요(슬라이스 3).

## Non-goals

- 실제 `release/**` 푸시, 태그, 릴리스 게시. 이 SPEC 은 원격에 아무것도 쓰지 않아요.
- `HEADVER`(head 번호)를 올리는 일과 `Cargo.toml` 의 `version`. 첫 릴리스가 `.0` 으로 시작하는 것은 이 SPEC 의 규칙이고 head 는 그대로 4예요.
- 개발 빌드에 `-dev` 외의 접미사를 허용하는 일. README 의 FAQ 가 `-` 접미사를 권하지 않는다고 하지만(아래 Sources), 개발과 릴리스를 이름으로 가르는 `-dev` 는 사용자가 정한 규칙이라 유지해요.
- `docs/release-attestation.md` 의 고침을 이 SPEC 의 커밋에 넣는 일: `/docs/` 는 `.gitignore` 에 있어 어떤 카드의 커밋도 그 파일을 담을 수 없어요. 리더가 랜딩 뒤 작업 사본의 7절을 고쳐요(Plan 4단계).

## Requirements

- REQ-1: While a build is not a release build, the build script shall report the version `{head}.{yearweek}.0-dev+{build}`, with `{yearweek}` the ISO week-year and week of the UTC date of the build and `{build}` taken from `MOAI_LOCAL_BUILD`, from `MOAI_BUILD_NUMBER`, or 0 when neither is set.
- REQ-2 (REQ-1): IF `MOAI_LOCAL_BUILD` and `MOAI_BUILD_NUMBER` are both set, THEN the build script shall stop the build and name both variables.
- REQ-3: When `MOAI_RELEASE_VERSION` is set, the build script shall report that version as given, with no `-dev` and no `+` part. · failure: none — the shapes the build script refuses are REQ-4
- REQ-4 (REQ-3): IF the release version's head differs from the `HEADVER` head, its yearweek is not four digits with an ISO week from 01 to 53, its serial is not a decimal number from 0 without a leading zero, or `MOAI_LOCAL_BUILD` or `MOAI_BUILD_NUMBER` is also set, THEN the build script shall stop the build.
- REQ-5: When the release workflow's plan job reads its one UTC clock, it shall take `{yearweek}` from the ISO week-year and week of that clock's own date, so that Tuesday 2026-12-08 gives 2650, Monday 2026-12-28 and Sunday 2027-01-03 give 2653 and Monday 2027-01-04 gives 2701. · failure: none — a clock the script cannot read stops the plan job already (REQ-6 of SPEC-20261125-headver-weekly-release)
- REQ-6: When a branch named `release/v{head}.{yearweek}.{n}` is pushed, the plan job shall take the lowest serial from 0 that no tag `moai-adk-v{head}.{yearweek}.*` of that head and week uses, so the first release of a head and week is `.0` and the next is `.1`.
- REQ-7 (REQ-5, REQ-6): IF the branch name does not spell the version of REQ-5 and REQ-6, THEN the plan job shall stop before any build.
- REQ-8: When two versions are compared, the comparison shall order by head, then yearweek, then third number, then rank a `-dev` version below a release of the same three numbers, and order `-dev` versions of the same three numbers by their `+{build}` number. · failure: none — a comparison of two read versions has no failing step (a shape it does not read is never called newer or older, as today)
- REQ-9: When a `-dev` version has no `+` part (the form `{head}.{yearweek}.{build}-dev` of builds made before this SPEC), the comparison shall read its third number as its build number and its third number as 0. · failure: none — a comparison has no failing step
- REQ-10: When the installed `versions/` folders are read to continue the build counter, the counter shall start above the largest build number of either dev form of this head, so the number never goes down across the change of form. · failure: none — a folder name this reader does not know is ignored, as today
- REQ-11: While the running or installed build is a development build, the update gate shall skip it as it does today, recognising the dev form of this SPEC and the earlier one.
- REQ-12: When a release tag's version names an install folder or a link target, the version guard shall accept `{head}.{yearweek}.{serial}` and the dev form of this SPEC with its `+{build}`, and nothing else it refuses today. · failure: none — a refused version installs nothing, as today
- REQ-13: While a project's profile names HeadVer, the shipped versioning and interview texts and the generated `Versioning:` line shall state the development form `{head}.{yearweek}.0-dev+{build}`, the release form from `.0` and the branch name of this SPEC, and carry no moai-adk internal.
- REQ-14: While `CLAUDE.md` describes Flow 8 and the HeadVer rule, it shall state the same development form, release week and branch name as this SPEC and no "next Monday".

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4): the build version and the `--version` second line follow REQ-1 to REQ-4 on fixtures, each refusal is named, and a build at the week boundary reads the week of its own UTC date · verify: `cargo test --locked --offline --lib headver::`
- AC-2 (REQ-5, REQ-6, REQ-7): the plan script, run on temporary git repositories with a fixed clock, gives `release/v4.2650.0` for 2026-12-08, `.1` after a `.0` tag of the same week, 2653 and 2701 at the year boundary, refuses a wrong head, week or serial, and agrees with `headver::yearweek` over the table of days · verify: `cargo test --locked --offline --test card release_branch_version::`
- AC-3 (REQ-8, REQ-9, REQ-10, REQ-11, REQ-12): the comparison, the build counter, the update gate and the version guard read both dev forms, a release ranks above its `-dev`, and the counter never goes down · verify: `cargo test --locked --offline --test update_headver --test build_number_cli --test auto_update_cli`
- AC-4 (REQ-13): the shipped texts and the generated line show the new rule and no moai-adk internal · verify: `cargo test --locked --offline --test versioning_cli`
- AC-5 (REQ-14): `CLAUDE.md` Flow 8 and its HeadVer section state the rule of this SPEC · verify: `cargo test --locked --offline --test card release_branch_version::claude_md`

## Scope

- write: `.moai/specs/SPEC-20261208-headver-build-week/spec.md`
- write: `.github/workflows/release.yml`
- write: `tests/card/release_branch_version.rs`
- write: `CLAUDE.md`
- write: `src/headver.rs`
- write: `src/auto_update.rs`
- write: `src/build_number.rs`
- write: `src/local_build.rs`
- write: `src/main.rs`
- write: `tests/update_headver.rs`
- write: `tests/auto_update_cli.rs`
- write: `tests/build_number_cli.rs`
- write: `tests/docs_scans.rs`
- write: `src/versioning.rs`
- write: `skills/moai/references/internal/versioning.md`
- write: `skills/moai/references/internal/interview.md`
- write: `tests/versioning_cli.rs`
- read-only: `build.rs`
- read-only: `HEADVER`
- forbidden: `Cargo.toml`
- forbidden: `.github/workflows/ci.yml`

## Plan

1. 슬라이스 1(릴리스 주): `release.yml` 의 plan 단계에서 "다음 월요일" 계산(`monday=$(( days + 8 - weekday ))`)을 버리고 시계 날짜 자신의 목요일(`days + 4 - weekday`)로 ISO 주를 정해요. 정수 계산은 그대로 둬요(Linux 와 macOS 의 `date` 가 달라서예요). `tests/card/release_branch_version.rs` 의 표와 이름(`a_push_names_the_next_mondays_week_with_serial_zero` 등)을 새 규칙에 맞추고 2026-12-08 → `release/v4.2650.0` 테스트를 넣어요. CLAUDE.md 의 HeadVer 절과 Flow 8 도 이 슬라이스에서 고쳐요. 시작은 `release.yml` 의 macOS 한도를 고치는 카드가 랜딩된 팁에서 해요.
2. 슬라이스 2(개발 빌드 모양): `src/headver.rs` 의 `build_numbered`·`dev_version`·`shape`·`compare` 를 REQ-1·REQ-8·REQ-9 대로 바꾸고, `src/build_number.rs`(REQ-10), `src/auto_update.rs`(REQ-11, REQ-12), `src/main.rs` 의 `--version` 자체 검사와 `src/local_build.rs` 를 따라 고쳐요. 설치 폴더 이름과 상태줄은 `BUILD_VERSION` 하나를 읽으니 따로 고칠 곳이 없는지 테스트로 확인해요.
3. 슬라이스 3(출하 글): `src/versioning.rs` 의 `HEADVER_RULE`·`Versioning:` 줄, `skills/moai/references/internal/versioning.md`, `interview.md` 의 `versioning_head` 행을 새 규칙으로 고쳐요. `skills/moai/**` 가 바뀌므로 랜딩 뒤 리더가 사용자 사본을 `moai update` 로 맞춰요. 리더가 말한 S1·S2 밖에서 내가 더한 슬라이스예요: 출하 글이 옛 개발 모양을 계속 말하면 REQ-13 이 깨져서요(옛 SPEC 의 REQ-11 과 같은 이유). 동의하지 않으면 이 슬라이스를 빼요.
4. `docs/release-attestation.md` 7절과 결정 기록은 `.gitignore` 의 `/docs/` 안이라 커밋 대상이 아니에요. 랜딩 뒤 리더가 작업 사본에서 고쳐요(옛 "배포 월요일" 문장 `release-attestation.md:186`, 순서 설명 `:201`).

## Risks

- 주 경계: 계획 단계가 일요일 23:59 UTC 에, 빌드 단계가 월요일 00:01 UTC 에 돌면 릴리스 번호의 주와 빌드 날짜의 주가 달라요. 번호는 계획 단계가 한 번 정하고 빌드는 그대로 쓰는 것이 맞아서 `release_build` 는 주를 다시 검사하지 않아요(REQ-4 에 주 일치 검사가 없는 이유). `--version` 둘째 줄이 둘 다 보여 줘요(`built … (ISO week …)`).
- 순서가 뒤집히는 경우: 옛 모양 개발 빌드(`4.2649.78-dev`)가 같은 주 릴리스(`4.2649.0`)보다 새 빌드로 읽혔는데(`release-attestation.md:201`), REQ-9 때문에 이제 릴리스가 위예요. 개발 빌드는 갱신 대상이 아니라서(REQ-11) 설치된 호스트의 동작은 같지만 `--allow-older` 안내가 달라질 수 있어요. `tests/update_headver.rs` 가 이 경우를 잡아요.
- 경로 안전: `+` 가 설치 폴더 이름에 들어가요(개발 빌드만; 릴리스 태그에는 없어요). 버전 가드(REQ-12)가 `+` 와 숫자 외의 문자를 계속 거절하는지 테스트해요.
- 빌드 번호가 줄어드는 경우: 새 모양의 `+N` 만 읽으면 옛 모양 폴더의 번호(`…-dev` 앞의 숫자)보다 낮게 시작할 수 있어요. REQ-10 이 둘 다 읽어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `{yearweek}` 는 빌드한 UTC 날짜의 ISO 주이고 릴리스도 푸시한 날의 주예요(다음 월요일 계산을 버려요) | 사용자 지시와 선택, 결정 98 (2026-12-08) | 결정 98 을 되돌리는 새 결정 |
| D-2 | 개발 빌드는 `{head}.{yearweek}.0-dev+{build}`, 릴리스는 `.0` 부터 | 사용자 말(Intent 에 인용), 결정 98 | 같음 |
| D-3 | 같은 세 숫자에서 `-dev` 는 릴리스보다 아래, `-dev` 끼리는 `+{build}` 로 순서를 가려요. 옛 모양 `…-dev` 는 세 번째 숫자를 build 로 읽어요 | 리더 해석 — 사용자 확인 전. SemVer 는 `+` 메타를 순서에서 빼지만 이 저장소는 계속 올라가는 빌드 번호로 순서를 가려야 해서 예외로 둬요 | REQ-8·REQ-9 를 고치고 테스트를 되돌려요 |
| D-4 | 슬라이스 3(출하 글)을 SPEC 에 포함해요 | 에이전트 제안(REQ-13 일관성) — 사용자 확인 전 | 슬라이스 3 과 REQ-13, AC-4 를 빼요 |

## Interview

읽은 근거(읽은 날 2026-12-08)예요.

- Q1: HeadVer 의 형식, 주 번호, build 와 접미사 규칙은 무엇인가? -> A: LINE HeadVer README, https://github.com/line/headver (2026-12-08 읽음): "`{head}.{yearweek}.{build}` system"; "A week number follows **ISO-8601** week date system"; `{build}` 은 "an automatically incremental number, and generally a build server stamps it"; FAQ: "Can we use `+meta` for a version? Yes, it is perfectly fine." 와 "Can we use `-prerelease` for a version? Yes. But practically, we recommend not to use `-` suffix. It is better to update `{head}` instead."
- Q2: 주는 어느 날짜로 정하는가? -> A: 공식 bash 예제, https://github.com/line/headver/blob/main/examples/bash.md (2026-12-08 읽음): `weeknumber=\`date +%V\` # ISO Standard week number`, 기본값은 실행한 시각의 날짜; `build` 는 입력이고 없으면 0, 새 주에 다시 시작하는 규칙은 없어요.
- Q3: 작성자 글은 무엇을 말하는가? -> A: LY Corp 기술 블로그, https://techblog.lycorp.co.jp/ko/headver-new-versioning-system-for-product-teams (2026-12-08 읽음): 형식 "{Head}.{YearWeek}.{Build}", "HeadVer 또한 ISO8601 표준을 따르기로 했습니다". 빌드한 날과 릴리스한 날 중 어느 날의 주인지는 글이 정하지 않았고, 결정 98 은 예제 스크립트의 동작(실행 시각의 주)에 따라요.
- Q4: 이 SPEC 은 무엇을 대체하는가? -> A: 이 저장소의 앞선 HeadVer SPEC: `SPEC-20261117-headver-version`, `SPEC-20261117-headver-ci-number`, `SPEC-20261119-headver-release-workflow`, `SPEC-20261125-headver-weekly-release`(위 Intent 의 대체 범위).

## Result

- AC-1 met: `cargo test --locked --offline --lib headver::` 18개 통과(슬라이스 2).
- AC-2 met: `cargo test --locked --offline --test card release_branch_version::` 18개 통과(슬라이스 1). 고치기 전 워크플로와 `CLAUDE.md` 로는 12개가 실패했어요(exit 101). 실제 시계(2026-12-08 05:09 UTC)로 임시 저장소에서 plan 스크립트를 돌리니 `release/v4.2650.0` 은 받고 `release/v4.2651.0` 은 거절했고, `.0` 태그 뒤에는 `.1` 을 줬어요.
- AC-3 met: `cargo test --locked --offline --test update_headver --test build_number_cli --test auto_update_cli` 가 6개, 10개, 17개 통과(슬라이스 2). 버전 가드의 단위 테스트 4개(`--bin moai auto_update::guard_tests::`)도 통과했어요.
- AC-4 not_run: 슬라이스 3(출하 글)은 아직 안 했어요.
- AC-5 met: `cargo test --locked --offline --test card release_branch_version::claude_md` 1개 통과(슬라이스 1). 원격의 GitHub Actions 실행은 하지 않았어요(실제 `release/**` 푸시는 Non-goals).
- 알려진 한계: Windows 에서는 테스트를 돌리지 않았어요. 이 변경 전에 설치된 `moai` 는 `+` 뒤를 버리고 읽어 새 모양을 같은 주의 옛 모양보다 오래된 빌드로 읽어요. `README.md` 와 `README.ko.md` 는 옛 모양 `moai 4.2649.97-dev (rust)` 를 인용해요.
