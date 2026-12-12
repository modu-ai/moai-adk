---
id: SPEC-20261212-dev-build-version
title: "a development build carries the next release number and counts its build from 1 for each version"
status: approved
revision: 1
created: 2026-12-12
approval: {by: user, at: 2026-12-12, basis: "사용자가 리더 채팅의 승인 질문에서 '승인 (Recommended)'을 골랐어요(2026-12-12 19:12 KST; USER-DECISION 노트 14790, 결정 로그 271행)", digest: "sha256:628a3afc26ca3fae098d2ffabbcbaf27725fd4afb338e9c45b9177a3f84ff89a"}
---

# a development build carries the next release number and counts its build from 1 for each version

## Intent

사용자 결정 269(2026-12-12). 지금 규칙(`SPEC-20261208-headver-build-week`)의 개발 빌드는 `{head}.{yearweek}.0-dev+{build}`이고, 같은 세 숫자에서는 정식이 개발 빌드보다 위예요. 그래서 정식 `4.2650.0`을 낸 뒤에 이 맥에 설치하는 개발 빌드 `4.2650.0-dev+128`은 정식보다 낮게 읽히고, `moai update`가 "설치된 4.2650.0이 더 새롭다"며 막아요(리더 보고, 2026-12-12 실측). 개발 빌드는 그 주에 아직 나오지 않은 다음 릴리스 번호를 달아야 해요: 정식 `4.2650.0` 뒤의 개발 빌드는 `4.2650.1-dev+1`이에요. `{build}`는 한 버전 안에서만 올라가고 버전이 바뀌면 1부터 다시 세요. 주가 바뀌면 `{head}.{새 주}.0-dev+1`이에요.

원하는 순서 `4.2650.0 < 4.2650.1-dev+1 < 4.2650.1-dev+2 < 4.2650.1 < 4.2651.0-dev+1`은 `headver::compare`가 이미 지켜요(숫자가 먼저 정하고, 같은 세 숫자에서만 정식이 `-dev` 위, `-dev`끼리는 `+{build}`). 바뀌는 것은 세 가지예요: (1) 빌드 스크립트가 세 번째 숫자를 받는 길, (2) 설치 빌드 번호를 나눠 주는 `moai build-number`가 원격 `moai-adk-v{head}.{yearweek}.*` 태그로 그 숫자를 정하고 빌드 번호를 버전마다 세는 일, (3) CLAUDE.md의 HeadVer 절. 다음 번호를 원격 태그에서 못 읽으면 지금처럼 `.0`을 쓰지 않고 이유를 말하고 멈춰요.

## Docs

개발 빌드를 설치하는 사람(리더)은 `moai build-number next`를 한 번 부르고 그 답의 `env`를 빌드에 그대로 줘요. 답에 두 변수가 모두 들어 있어서 하나만 주는 실수가 없어요.

```
$ moai build-number next --project .
{"build": 1, "serial": 1, "version": "4.2650.1-dev+1", "env": "MOAI_LOCAL_BUILD=1 MOAI_DEV_SERIAL=1", "recorded": true, ...}
$ MOAI_LOCAL_BUILD=1 MOAI_DEV_SERIAL=1 cargo build --release
$ moai --version
moai 4.2650.1-dev+1 (rust)
```

`4.2650.0` 정식 뒤에는 `4.2650.1-dev+1`, `+2`가 이어지고, `4.2650.1`을 내면 다음 개발 빌드는 `4.2650.2-dev+1`이에요. 변수를 주지 않은 일반 빌드(`cargo build`, CI의 확인 빌드)는 지금처럼 `…​.0-dev+0`이에요. CLAUDE.md의 HeadVer 절이 같은 규칙을 말해요.

## Non-goals

- 정식 릴리스의 번호, 브랜치, 태그, `plan` 잡의 번호 매기기는 바뀌지 않아요. 이 SPEC은 원격에 아무것도 쓰지 않아요(태그를 읽기만 해요).
- `headver::compare`의 순서는 바뀌지 않아요(위의 순서를 테스트로 고정할 뿐이에요).
- CI 빌드의 번호(`MOAI_BUILD_NUMBER`)와 `MOAI_RELEASE_VERSION` 빌드는 바뀌지 않아요. 릴리스 빌드에 `MOAI_DEV_SERIAL`이 함께 오면 멈춰요.
- 사용자 프로젝트에 나가는 HeadVer 설명(`src/versioning.rs`, `skills/moai/references/internal/versioning.md`)은 이 저장소의 개발 빌드 규칙이 아니라 일반 설명이라 고치지 않아요.
- 컴파일 시간에 네트워크를 쓰는 일: 빌드 스크립트는 태그를 읽지 않고, 번호는 `moai build-number`가 정해서 환경 변수로 넘겨요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: While a build is not a release build, the build script shall report the version `{head}.{yearweek}.{serial}-dev+{build}` with `{serial}` taken from `MOAI_DEV_SERIAL`, or 0 when it is unset or empty, and `{build}` and `{yearweek}` as before.
- REQ-2 (REQ-1): IF `MOAI_DEV_SERIAL` is not a whole number from 0 in decimal digits without a sign or leading zero that fits `u32`, or it is set together with `MOAI_RELEASE_VERSION`, THEN the build script shall stop the build and name the variable.
- REQ-3: When `moai build-number next` runs, it shall read the tags `moai-adk-v{head}.{yearweek}.{serial}` of the project's remote `origin` and take as `{serial}` one above the highest serial the tags of that head and week use, or 0 when none uses one.
- REQ-4 (REQ-3): IF the remote tags cannot be read (no `origin`, an unreachable remote, a read that runs past 30 seconds) or a tag of that head and week has another shape than `{head}.{yearweek}.{serial}`, THEN `moai build-number next` shall refuse with the reason, record no number and take no serial of 0.
- REQ-5: When `moai build-number next` hands out a number, it shall give one above the highest number recorded for the same version `{head}.{yearweek}.{serial}` and above the highest build of an installed `versions/` folder of the same version, starting at 1 for a version that has neither. · failure: none — an unreadable record or folder list is REQ-9
- REQ-6: When `moai build-number next` has recorded a number, its answer shall carry the build, the serial, the version `{head}.{yearweek}.{serial}-dev+{build}` and an `env` text holding both `MOAI_LOCAL_BUILD` and `MOAI_DEV_SERIAL`. · failure: none — a refusal prints no answer (REQ-4)
- REQ-7: When `moai build-number next` writes a record line, the line shall name the version after its three fields. · failure: none — a line that cannot be written gives no number (as today)
- REQ-8: An earlier record line of three fields shall stay readable and count for no version.
- REQ-9 (REQ-7): IF the numbers recorded for one version are not strictly increasing, or a line is not whole, THEN `moai build-number` shall refuse the record and leave it as it is.
- REQ-10: When `moai build-number show` runs, it shall read the remote tags like REQ-3 and answer the version, the serial and the number the next run would give, and write nothing. · failure: none — the reasons of REQ-4 refuse it the same way
- REQ-11: When two versions are compared, the order shall be `4.2650.0 < 4.2650.1-dev+1 < 4.2650.1-dev+2 < 4.2650.1 < 4.2651.0-dev+1`. · failure: none — a comparison has no failing step
- REQ-12: While the running or installed build is a development build with any third number, the update gate and the version guard shall read it as a development build and keep the rules they have today for the dev form. · failure: none — a refused version installs nothing, as today
- REQ-13: While `CLAUDE.md` describes the development build version, it shall state the form `{head}.{yearweek}.{serial}-dev+{build}`, the serial as the next release number, the build counted from 1 for each version, and `MOAI_DEV_SERIAL` beside `MOAI_LOCAL_BUILD`.

## Acceptance

- AC-1 (REQ-1, REQ-2): the build version follows REQ-1 on fixtures (`4.2650.1-dev+1` with serial 1, `4.2650.0-dev+7` without), and each refusal of REQ-2 is named · verify: `cargo test --locked --offline --lib headver::`
- AC-2 (REQ-3, REQ-4): over a throwaway bare `origin` with tags, the serial is 0 with no tag, 1 after `.0`, 3 after `.0` and `.2`, only the tags of the same head and week count, and no `origin`, a tag of another shape and a read past the limit each refuse with their reason and record nothing · verify: `cargo test --locked --offline --test build_number_cli serial`
- AC-3 (REQ-5, REQ-6, REQ-7, REQ-8, REQ-9): the number counts 1, 2, 3 in one version, restarts at 1 when a new tag changes the serial and when the week changes, ignores installed folders of other versions, reads an earlier three-field record, refuses a broken one and answers the fields of REQ-6 · verify: `cargo test --locked --offline --test build_number_cli`
- AC-4 (REQ-10): `show` answers the version, serial and next number, and writes nothing · verify: `cargo test --locked --offline --test build_number_cli show`
- AC-5 (REQ-11, REQ-12): the ordering of REQ-11 holds through `headver::compare` and `is_newer`, and the update gate and the version guard treat `4.2650.1-dev+3` as a development build · verify: `cargo test --locked --offline --lib headver::` and `cargo test --locked --offline --test update_headver --test auto_update_cli`
- AC-6 (REQ-13): `CLAUDE.md` states the rule of REQ-13 · verify: `cargo test --locked --offline --test card release_branch_version::claude_md`
- AC-7 (REQ-1, REQ-6): after the landing, the leader's installed build reports a version of the form `{head}.{yearweek}.{next serial}-dev+{n}` above the released one and `moai update` no longer stops on it · verify: manual: the leader runs `moai build-number next`, builds and installs with its `env`, reads `moai --version` and `moai update --check` and records the lines in the Result

## Scope

- write: `.moai/specs/SPEC-20261212-dev-build-version/`, `CLAUDE.md`, `build.rs`, `src/headver.rs`, `src/local_build.rs`, `src/build_number.rs`, `src/ops/build_number.rs`, `src/main.rs`, `src/auto_update.rs`, `tests/build_number_cli.rs`, `tests/update_headver.rs`, `tests/auto_update_cli.rs`, `tests/card/release_branch_version.rs`, `tests/home_write_cli.rs`
- read-only: `src/versioning.rs`, `skills/moai/references/internal/versioning.md`, `.github/workflows/release.yml`
- forbidden: the release plan and the tags, the release workflow, `Cargo.toml` version, `HEADVER`, any step that pushes or tags

## Plan

1. Write the tests of AC-1 to AC-6 first and see them fail (RED): the headver fixtures, the counter and tag tests over a throwaway bare `origin`, the ordering table and the `CLAUDE.md` pin.
2. `src/local_build.rs` and `src/headver.rs`: the `MOAI_DEV_SERIAL` variable, its parse, and a dev version that takes the serial; `build.rs` passes it.
3. `src/build_number.rs`: read the remote tags with one bounded `git ls-remote --tags origin`, the serial, the per-version counter and floor, the four-field line, `show`; `src/ops/build_number.rs` prints the new answer.
4. Fix the places that assert `…​.0-dev+…` for any dev build (`src/main.rs` version test, `src/auto_update.rs` comments).
5. `CLAUDE.md`: the HeadVer section (REQ-13) and the leader's note on `env`.
6. Run `check affected --card`.

## Risks

- `moai build-number next` now needs the network: a leader without a route to `origin` cannot hand out a number and gets a reason instead of a wrong one. The fix is a route, not a fallback (the user's rule: no tag read means no `.0`).
- The record gains a field: an older `moai` reading a new record refuses the line. Both run on the leader's machine at the same installed version, and the refusal leaves the record as it is.
- A release published while a development build of the previous serial is installed makes that build older than the release (`4.2650.1-dev+3` < `4.2650.1`), which is the intended order and lets `moai update` move to the release.
- A tag pushed by someone else between `next` and the build changes the next serial: the installed version then names a serial that is already released; the next `next` gives the right one.
- `git ls-remote` can hang: the read is bounded and the child is stopped at the limit.

## Interview

- Q1: 개발 빌드의 번호 규칙을 어떻게 바꿀까요? → A: 사용자 결정 269(2026-12-12, 리더 채팅): 개발 빌드는 그 주에 아직 나오지 않은 다음 릴리스 번호를 달아요(4.2650.0 뒤 4.2650.1-dev+1). build는 같은 버전 안에서만 올라가고 버전이 바뀌면 1부터예요. 주가 바뀌면 `{head}.{새 주}.0-dev+1`이에요. 다음 번호는 원격 태그로 정하고, 태그를 못 읽으면 `.0`을 쓰지 않고 이유를 말하며 실패해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | A new variable `MOAI_DEV_SERIAL` carries the third number of a development build; unset is 0 | the build script stays offline and a plain `cargo build` keeps today's `.0-dev+0` | stop reading it in `build.rs` |
| D-2 | `moai build-number next` and `show` read the tags with one bounded `git ls-remote --tags origin` in the project folder | the release plan reads the same tag family; no new network client | give the serial by hand through the variable |
| D-3 | The serial is one above the highest tag serial of the head and week, as the release plan counts it | one rule for the plan and the development builds | none |
| D-4 | The record line gains a fourth field, the version; older three-field lines count for no version | the counter must restart for each version and the older record must stay readable | read the old record only |
| D-5 | The `env` text of the answer holds both variables | giving only one of them would build a version that compares below the release again | print two fields |
| D-6 | `headver::compare` stays as it is; the order is pinned by a test | it already ranks `-dev` below the release of the same three numbers and above the earlier release | none |

## Result

구현 완료(커밋 `ed38d3f91f`와 이어진 수정 커밋들). 개발 빌드가 그 주의 다음 릴리스 번호를 달고, 빌드 번호는 버전마다 1부터 세요.

- REQ-1, REQ-2: `MOAI_DEV_SERIAL`(0부터의 십진수, 앞자리 0·부호 없음, `u32` 안)이 개발 빌드의 세 번째 숫자예요(`src/local_build.rs`의 `serial`, `src/headver.rs`의 `dev_version_at`·`build_numbered`, `build.rs`가 넘겨요). 없으면 0이고 일반 `cargo build`는 `….0-dev+0` 그대로예요. 모양이 틀린 값과 정식 빌드(`MOAI_RELEASE_VERSION`)와 함께 준 값은 빌드가 변수 이름을 말하고 멈춰요.
- REQ-3, REQ-4: `moai build-number next`·`show`가 프로젝트의 `origin`에서 `git ls-remote --tags origin`을 한 번 돌려(기본 30초, `MOAI_BUILD_NUMBER_REMOTE_SECS`로 1~120초) 태그 `moai-adk-v{head}.{yearweek}.*`를 읽고 serial = 가장 높은 serial+1(없으면 0)로 정해요. `origin` 없음, 닿지 않는 remote, 시간 초과, 같은 head·주의 모양이 다른 태그는 이유를 말하고 멈추며 아무것도 기록하지 않아요(`.0`으로 대신하지 않아요). 시간 초과는 자식 프로세스를 멈추고 바로 돌아와요.
- REQ-5~REQ-9: 기록 줄은 `<번호>\t<UTC>\t<세션>\t<버전>`이에요. 번호는 같은 버전 안에서만 올라가고 새 serial이나 새 주면 1부터예요. 설치된 `versions/` 폴더는 같은 버전의 것만 바닥값을 올려요(새 모양과 옛 모양 `…<build>-dev`, 옛 모양은 serial 0). 세 칸 줄(옛 기록)은 계속 읽히고 어느 버전에도 안 세요. 번호가 버전 안에서 올라가지 않는 기록은 거절하고 그대로 둬요. 답에는 `build`, `serial`, `version`, 그리고 두 변수가 모두 든 `env`(`MOAI_LOCAL_BUILD=<n> MOAI_DEV_SERIAL=<s>`)가 있어요.
- REQ-10: `show`가 같은 태그 읽기로 버전·serial·다음 번호를 말하고 아무것도 쓰지 않아요.
- REQ-11, REQ-12: `headver::compare`는 고치지 않았고 순서를 테스트로 고정했어요(`4.2650.0 < 4.2650.1-dev+1 < 4.2650.1-dev+2 < 4.2650.1 < 4.2651.0-dev+1`, 이전 `4.2650.0-dev+128`은 정식 4.2650.0 아래). 업데이트 게이트는 `4.2650.1-dev+3`을 개발 빌드로 읽는다는 테스트를 더했어요. 버전 가드(`auto_update::version_allowed`)는 고쳤어요: 개발 형태의 `+<build>`를 세 번째 숫자가 0일 때만 받던 것을, 0이거나 앞자리 0이 없는 숫자(`4.2650.1-dev+1`, `4.2650.5-dev+3`)에서 받도록 했고 앞자리 0(`4.2650.00-dev+1`)·다른 접미사·경로 문자는 계속 거절해요. 이 가드는 카드 체크의 바이너리 테스트에서 걸려서 알게 됐어요.
- 이 카드가 더 고친 곳: 저장소의 git 하위 프로세스 규칙에 따라 원격 태그 읽기가 `program::resolve("git")`와 `scrub_git_env`를 거치고(`GIT_TERMINAL_PROMPT=0`은 스크럽 뒤에 줘요), `tests/home_write_cli.rs`의 `build-number next` 픽스처 프로젝트가 `origin`이 있는 저장소가 됐어요(그 명령이 이제 태그를 읽어야 해서요).
- REQ-13: `CLAUDE.md` HeadVer 절이 새 모양, 다음 릴리스 번호인 serial, 버전마다 1부터, 두 변수와 `moai build-number next`를 말해요.

AC-1~AC-6은 met이에요.
- AC-1: `headver::`·`local_build::` 단위 테스트(serial이 든 버전, 정식 빌드의 거절, 변수 값 검사).
- AC-2: `build_number_cli`의 serial 테스트(임시 bare origin: 태그 없음 0, `.0` 뒤 1, `.0`·`.2` 뒤 3, 다른 head·주·계열 태그는 안 셈, `origin` 없음, 닿지 않는 remote, 모양이 다른 태그 셋, 1초 제한에서 멈추는 걸림, 잘못된 제한 값).
- AC-3: 같은 파일의 카운터 테스트(1·2·3, 새 태그에서 1부터, 새 주에서 1부터, 다른 버전의 설치 폴더 무시, 세 칸 옛 기록, 깨진 기록 거절, 동시 8개 실행, 파일 권한)와 `build_number::` 단위 테스트.
- AC-4: `show`가 버전·serial·다음 번호를 말하고 HOME을 바꾸지 않는 테스트.
- AC-5: `headver::` 순서 테스트와 `auto_update` 테스트(`4.2650.1-dev+1` 허용, 설치된 `4.2650.1-dev+3`은 갱신 대상이 아님).
- AC-6: `release_branch_version::claude_md…`가 새 문구를 고정해요.
- 실제 빌드: `MOAI_LOCAL_BUILD=3 MOAI_DEV_SERIAL=2 cargo build --bin moai` 뒤 `moai --version`이 `moai 4.2650.2-dev+3 (rust)`를 찍었고, `MOAI_RELEASE_VERSION=4.2650.1 MOAI_DEV_SERIAL=2`는 "a release build has no other number source; unset MOAI_DEV_SERIAL"로 멈췄어요.

AC-7은 not_run이에요: 랜딩 뒤 리더가 `moai build-number next`로 빌드·설치하고 `moai --version`과 `moai update --check`를 읽어 확인해요.

바꾸지 않은 것: `tests/update_headver.rs`(범위에 적었지만 고칠 곳이 없었어요), `src/versioning.rs`와 `skills/moai/references/internal/versioning.md`(사용자 프로젝트용 일반 설명이에요).

남은 위험: `build-number next`가 이제 네트워크가 필요해요(이유와 함께 멈춰요). 옛 `moai`가 새 기록 줄(네 칸)을 읽으면 그 줄을 거절해요(기록은 그대로예요). 릴리스가 먼저 나가면 같은 serial의 개발 빌드는 정식보다 아래가 되는데 의도한 순서예요.
