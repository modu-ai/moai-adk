---
id: SPEC-20261217-linux-glibc-baseline
title: "Linux 릴리스 바이너리의 glibc 기준선을 2.17로 내리고 설치 오류 줄을 보여주기"
status: approved
revision: 1
created: 2026-12-17
branch: spec/linux-glibc-compare-20261217
approval: {by: user, at: 2026-12-16, basis: "승인 (Recommended) — 리더 채팅의 질문(2026-12-17, #3261 수정 C-1119 SPEC 승인 질문)에서 사용자가 고른 답. 방법 A: zig 0.17로 glibc 2.17 기준 빌드. 승인해야 이 수정이 4.2651.1에 들어가요.", digest: "sha256:ffe75c51d538f013d2a9d317ca47155149c4a34e547904bd174f45726ebddf16"}
---

# Linux 릴리스 바이너리의 glibc 기준선을 2.17로 내리고 설치 오류 줄을 보여주기

## Intent

GitHub 이슈 #3261(2026-12-15, wjcheon): v4.2651.0의 Linux 바이너리가 설치 스크립트의 검사에서 "The downloaded moai does not run on this machine"으로 죽어요. 원인은 확인됐어요. release.yml의 Linux build 잡이 `ubuntu-24.04`(glibc 2.39)에서 `cargo build --release --locked`로 링크하는데, 그 머신의 libc가 심볼 버전을 묶은 것이 바이너리에 남아요. 배포 아카이브의 `moai`를 직접 읽은 버전 요구 표(2026-12-17 02:07 KST, 리더와 이 세션이 각각 읽음): 2.17 초과가 40개 — `GLIBC_2.34` 20개(강한 참조), `GLIBC_2.39` 2개(`pidfd_getpid`·`pidfd_spawnp`, 약한 참조; 이 저장소 코드는 직접 쓰지 않고 Rust 표준 라이브러리의 프로세스 실행 경로예요) — 그리고 2.18~2.33 사이 나머지. glibc 2.34 미만 배포판(Ubuntu 20.04 2.31, Debian 11 2.31, RHEL 8 2.28, Amazon Linux 2 2.26, CentOS 7 2.17)에서는 강한 참조의 버전 검사가 `main`에 도달하기 전에 실행을 거절해요. `install/install.sh`의 `inspect()`(`install/install.sh:410`)은 실패 때 오류 출력을 버려서 로더의 실제 거절 줄이 화면에 안 보였어요(`install/install.ps1:731`도 같은 모양). 사용자 지시(2026-12-17 01:19 KST, 리더 채팅): 원인을 찾아 해결한 뒤 배포. 이 SPEC은 릴리스 빌드의 glibc 기준선을 2.17로 내리고, 릴리스 빌드가 스스로 기준선을 검사하게 하며, 설치 스크립트가 실제 오류 줄을 보여주게 해요.

기준선 2.17의 근거는 Rust 도구체인 자체예요: Rust 1.94.1의 공식 x86_64-linux 배포 빌드 Dockerfile(`src/ci/docker/host-x86_64/dist-x86_64-linux/Dockerfile`, 태그 `1.94.1`, 2026-12-17 02:3x KST 읽음)이 첫 줄에서 "We document platform support for minimum glibc 2.17 and kernel 3.2"라고 말하고 `FROM ghcr.io/rust-lang/centos:7`로 빌드해요. manylinux2014도 같은 2.17을 상한으로 정해요(PEP 599, 2026-12-17 02:2x KST 읽음).

## Docs

다음 패치(v4.2651.1)의 `moai-x86_64-unknown-linux-gnu.tar.xz`는 glibc 2.17 이상 배포판에서 돌아가요. 에셋 이름·체크섬 파일·설치 절차는 지금과 같아요. 설치가 이 파일에서 실패하면 "The downloaded moai does not run on this machine" 아래에 로더(또는 커널)의 실제 오류 줄이 같이 보여서 원인이 화면에서 끝나요. 릴리스 빌드는 Linux 다리에서 (a) 바이너리의 glibc 버전 요구 최댓값이 2.17 이하인지 읽고 (b) glibc 2.17 컨테이너에서 `moai --version`이 출력되는지 돌려, 하나라도 어긋나면 빌드가 실패해요 — 같은 문제가 조용히 다시 나가지 않아요.

## Non-goals

- musl(`x86_64-unknown-linux-musl`) 정적 빌드: 에셋 이름과 설치 스크립트의 플랫폼 판별이 바뀌어 기준 5를 어겨요.
- macOS·Windows 빌드 단계의 그 어떤 변경도 없어요.
- install.sh의 다른 오류 흐름 개편: `inspect()` 실패 표시만 고쳐요.
- 다른 워크플로(candidate·land-gate·check-guard) 변경: 없어요.
- `src/`·`Cargo.toml` 변경: 없어요. zig·cargo-zigbuild는 워크스페이스 의존성이 아니라 러너에서 깔는 도구예요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The release workflow's Linux build leg shall link `moai` for `x86_64-unknown-linux-gnu.2.17` (cargo-zigbuild) so the built binary carries no glibc symbol-version requirement above 2.17.
- REQ-2 (REQ-1): IF the built Linux `moai` carries a glibc version requirement above 2.17, THEN the Linux build job shall fail through a version-ceiling step that reads the binary's version requirements (a readelf-based check that names the version and the symbol).
- REQ-3: The Linux build job shall run the built `moai --version` inside a glibc-2.17 container (CentOS 7, pinned by manifest digest).
- REQ-4 (REQ-3): IF the binary does not run or print a version line in that container, THEN the Linux build job shall fail.
- REQ-5: When the downloaded binary's `install-inspect` invocation fails, `install/install.sh` shall print that invocation's captured stderr lines (the loader's or kernel's own message) beside its own message.
- REQ-6 (REQ-5): IF `install/install.sh` reports the inspect failure, THEN the inspect invocation it reports shall have run with standard input from `/dev/null` (SPEC-20261118-installer-stdin-null kept).
- REQ-7: IF `install/install.ps1`'s inspect invocation fails, THEN `install/install.ps1` shall print the captured stderr of that invocation beside its own message.
- REQ-8: The macOS and Windows build steps, their binary paths (`target/release/`), and every release asset name shall stay byte-identical to today's.
- REQ-9: A guard test shall fail when the 2.17 build command, the version-ceiling step, or the container-run step leaves `release.yml`, and when the stderr capture or the `</dev/null` stdin of `install.sh`'s inspect disappears.

## Acceptance

- AC-1 (REQ-9): the moai built the current way (linked on the ubuntu-24.04 runner) refuses to run inside the baseline container, and the GitHub run log records the loader's refusal line verbatim — the RED path of the guard (카드 기준 1) · verify: `cargo nextest run --locked --offline --test card release_glibc_baseline` in the card check — the receipt of `moai card ci-check C-1119 --generation <g>` is the evidence and the card note quotes the refusal line
- AC-2 (REQ-1, REQ-3, REQ-4): the zigbuild-built `moai`'s maximum glibc version requirement reads 2.17 or below and `moai --version` prints inside the baseline container, on GitHub (카드 기준 2) · verify: `cargo nextest run --locked --offline --test card release_glibc_baseline` in the card check
- AC-3 (REQ-2, REQ-4, REQ-9): `release.yml`'s Linux build job runs the ceiling check and the container run as failure conditions, and the guard test fails when either step or the 2.17 build command is removed (카드 기준 3) · verify: `cargo nextest run --locked --offline --test card release_glibc_baseline`
- AC-4 (REQ-5, REQ-6, REQ-7): `install.sh` prints the loader's own lines beside its message with stdin held at `/dev/null`, and `install.ps1` does the same (카드 기준 4) · verify: `cargo nextest run --locked --offline --test install_script_cli`
- AC-5 (REQ-8): the macOS and Windows legs, their binary paths and the asset names are byte-identical (카드 기준 5) · verify: `cargo nextest run --locked --offline --test card release_glibc_baseline` and the changed hunks quoted in the Result
- AC-6: the SPEC carries the user's approval and lands after an independent PASS (카드 기준 6) · verify: none — the USER-DECISION note, the `moai spec approve` record and the audit verdict name it in the ledger

## Scope

- write: `.github/workflows/release.yml`
- write: `install/install.sh`
- write: `install/install.ps1`
- write: `tests/card/release_glibc_baseline.rs` (신설 — 이동된 card 영역의 모듈로, test_area_layout의 영역 배치 규칙)
- write: `tests/card/main.rs` (mod 선언 한 줄)
- write: `tests/install_script_cli.rs`
- write: `tests/card/release_branch_version.rs` (release.yml의 verify·아카이브 단계가 `BIN_DIR`를 읽게 되면 그 추출 고정이 함께 움직여요)
- write: `.moai/specs/SPEC-20261217-linux-glibc-baseline/**`
- read-only: `tests/card/github_workflow_rules.rs`, `tests/card/release_suite.rs` (`uses` 고정과 "publishes nothing" 단정은 이 변경으로 움직이지 않아요)
- read-only: `src/`, `Cargo.toml` (제품 코드·의존성 변경 없음)
- forbidden: `.github/workflows/`의 다른 파일, `skills/`, `docs-site/`

## Plan

1. (완료) 조사와 채택·기각 — Decisions 표와 위 근거: cargo-zigbuild README(raw.githubusercontent.com/rust-cross/cargo-zigbuild/main, 2026-12-17 02:2x KST), rust 1.94.1 dist Dockerfile(태그 `1.94.1`), PEP 599, ziglang.org download index(0.17.0 x86_64-linux sha256 `1cbe9df9f27e6b78d14ccbca43b6703a404ef79ef1c463de901d7f088d4e2026`), crates.io cargo-zigbuild 0.25.0(MSRV 1.88; CI 매트릭스가 zig 0.11.0·0.17.0·master를 테스트), launchpad의 noble glibc 2.39-0ubuntu8, Docker Hub API의 `centos7.9.2009` 매니페스트 다이제스트 `sha256:be65f488b7764ad3638f236b7b515b3678369a5124c47b8d32916d6487418ea4`.
2. 이 SPEC을 커밋하고 `moai bundle check`로 등급을 읽어요. 2로 읽히면 구현 없이 `LANE-BLOCKED kind=decision` 노트(approval_digest 포함)로 멈춰요.
3. release.yml: Linux build 잡에 (a) "Zig and cargo-zigbuild (pinned)" 단계(zig 0.17.0 tarball을 sha256 검증 후 풀고 PATH에 더하고 `cargo install --locked --version 0.25.0 cargo-zigbuild`; 버전·경로는 전부 `env:`로), (b) Build 단계의 Linux 다리를 `cargo zigbuild --release --locked --target x86_64-unknown-linux-gnu.2.17`으로(mac·windows는 기존 명령 유지), (c) "glibc version ceiling" 단계(`readelf -W --version-info --dyn-syms`로 버전 요구를 읽어 최댓값이 2.17을 넘으면 실패; readelf가 없으면 도구 이름과 함께 실패), (d) "baseline container run" 단계(다이제스트 고정 CentOS 7 컨테이너에서 `moai --version`; 실패 조건), (e) verify·v3·installer 단계의 바이너리 경로를 `target/${BIN_DIR}/${EXE}`로(matrix에 `BIN_DIR`: linux는 `x86_64-unknown-linux-gnu/release`, 나머지는 `release` — mac·windows의 실제 경로는 지금과 같아요).
4. install/install.sh: `inspect()`가 stderr를 임시 파일에 담고, 실패의 die 메시지에 그 줄(처음 몇 줄)을 붙여요. `</dev/null`은 그대로예요. install/install.ps1도 같은 모양으로 $stderr를 잡아 Fail 메시지에 붙여요.
5. tests/release_glibc_baseline.rs(신설): 정적 가드(release.yml의 2.17 명령·ceiling·container 단계와 install.sh의 stderr 캡처·`</dev/null`이 사라지면 실패; mac·windows 다리와 에셋 이름이 그대로인 단정 포함) + 동적 검사(GitHub 러너에서만: `CI` 환경변수와 docker가 있을 때) — RED: 카드 체크가 이미 빌드한 디버그 `moai`(`CARGO_BIN_EXE_moai`)를 기준선 컨테이너에서 돌려 거절을 확인하고 로더의 거절 줄을 그대로 출력해요. GREEN: pinned 도구로 `cargo zigbuild --target x86_64-unknown-linux-gnu.2.17` 빌드(기본 프로필), ceiling이 2.17 이하를 읽고 컨테이너에서 `--version`이 출력돼요.
6. tests/install_script_cli.rs: inspect 실패 메시지에 stderr 줄이 붙는 핀과 `</dev/null` 유지 핀. tests/card/release_branch_version.rs: 추출 단계가 `BIN_DIR`를 받게 고정이 움직이면 그만큼만.
7. `cargo fmt --all` → clippy → 로컬에서 돌릴 수 있는 검사 → `moai card ci-check C-1119 --generation <g>`(GitHub 실행: RED 거절 줄과 GREEN ceiling·컨테이너 출력이 run 로그에 기록돼요) → READY 노트가 그 줄을 인용 → 같은 라운드 LANE-DONE.

## Risks

- RED는 "디버그 빌드도 강한 2.17 초과 참조를 가진다"를 가정해요(릴리스 바이너리와 같은 std·같은 링크 메커니즘이라 근거는 있어요): 동적 검사가 그 거절을 확인하고, 어긋나면 테스트가 실패해 관측이 가설보다 앞서요.
- zig tarball·crates.io 네트워크: 버전·sha256 고정과 재시도로, 실패하면 release 빌드가 크게 실패해 원인이 로그에 남아요.
- sqlite(유일한 C 의존성, bundled amalgamation)를 zig cc가 컴파일해요: 시스템 헤더가 필요 없어 `-nostdinc`의 영향이 없어요. 어긋나면 README가 문서화한 `CFLAGS='-isystem /usr/include'`가 보완이에요(cargo-zigbuild README, 2026-12-17 02:2x KST 읽음).
- 동적 검사가 카드 체크에 몇 분(zig 다운로드·cargo install·zigbuild 빌드)을 더해요: Result에 실측을 남기고, 과하면 다음 카드가 상시 대상에서 빼는 방식을 따져요.
- zig 스텁이 어떤 심볼의 버전을 2.17 아래로 못 내리면 ceiling 단계가 release 빌드를 실패시켜요: 조용한 회귀 대신 눈에 보이는 실패가 이 설계의 목적이에요.
- centos:7 이미지는 EOL(2024-06-30)이지만 검사는 패키지 설치 없이 실행만 해요(Rust의 dist 빌드도 같은 이미지를 써요). 이미지를 못 내려오면 release 빌드가 실패해 보여요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 방법 A(cargo-zigbuild, `x86_64-unknown-linux-gnu.2.17`) 채택. B(구식 glibc 컨테이너 안 빌드)·C(musl 정적) 기각 | Rust 공식 배포 빌드가 같은 원리(기준선 libc에 맞춰 링크)를 쓰고(rust 1.94.1 dist Dockerfile, 2026-12-17 읽음), B는 EOL 저장소·도구체인 설치를 컨테이너 안에 매 릴리스 반복해야 하고, C는 에셋 이름·설치 판별이 바뀌어 기준 5를 어겨요(cargo-zigbuild README의 static 미지원도 참고) | 후속 카드에서 B·C로 개정(기준 5를 여는 사용자 결정 필요) |
| D-2 | 기준선 컨테이너는 `docker.io/library/centos:centos7.9.2009@sha256:be65f488b7764ad3638f236b7b515b3678369a5124c47b8d32916d6487418ea4` | CentOS 7 = glibc 2.17(PEP 599 "CentOS 7 uses glibc 2.17"), 공식 라이브러리 이미지, 매니페스트 다이제스트 고정(2026-12-17 02:2x KST Docker Hub API에서 읽음) | 같은 2.17의 다른 다이제스트 고정 이미지로 교체 |
| D-3 | zig 0.17.0(tarball+sha256 고정) + cargo-zigbuild 0.25.0(`cargo install --locked --version`) | cargo-zigbuild CI가 0.17.0을 테스트하고(CI.yml, 2026-12-17 읽음), 0.25.0의 MSRV 1.88은 우리 도구체인 1.94.1 아래예요. PyPI(`pip install cargo-zigbuild`·`ziglang`)는 사용자 금지 규칙이라 쓰지 않아요 | 버전을 올릴 때 sha256·MSRV·CI 매트릭스를 다시 읽고 커밋에 함께 고정 |
| D-4 | 가드·동적 검사를 별도 최상위 대상 `tests/release_glibc_baseline.rs`로 | SPEC verify의 `--test`가 이 대상 하나만 미래 카드 체크에 더해요. card 영역 크레이트의 모듈로 넣으면 `--test card`가 영역 전체를 당겨요. 첫 단어 `release`는 areas.toml card 목록에 이미 있어요 | card 영역 모듈로 흡수(main.rs에 mod 추가) |
| D-5 | 테스트의 GREEN 빌드는 기본 프로필(`--release` 아님) | 링크 경로(zig cc + 2.17 스텁)는 프로필과 무관하고 카드 체크를 가볍게 유지해요. release.yml의 실제 빌드는 `--release`를 유지해요 | `--release`로 맞춰 실측 일치 |
| D-6 | RED 재현은 카드 체크가 이미 빌드한 디버그 바이너리(`CARGO_BIN_EXE_moai`)로 | 현재 방식(ubuntu-24.04 링크)을 그대로 재현하고 추가 빌드가 없어요 | 별도 `cargo build`로 재현 |
| D-7 | 승인 전 RED의 GitHub 실행은 하지 않고, 첫 카드 체크에서 기록해요 | `card ci-check`은 세대(예약)를 요구하고 예약은 승인 SPEC을 요구해요(`card take`가 2026-12-17 02:1x KST 두 번 거절). 승인 전 대체 근거는 아티팩트 버전 표와 공식 문서예요 | 리더가 승인 전 실행 차량을 따로 열어주면 그 차량으로 앞당김 |

## Interview

- Q1: 이 SPEC 1판을 승인할까요? → A: 승인(Recommended — 방법 A: zig 0.17로 glibc 2.17 기준 빌드). 2026-12-17 리더 채팅의 승인 질문에 대한 사용자 픽이고, 리더가 `moai spec approve`로 기록했어요(카드 노트 15577).

## Result

완료(2026-12-17, 구현 head 7f96098de771e6aa77a89be452ebe29c92cddcfc + SPEC Result 커밋). 카드 C-1119로 수행했어요.

바뀐 경로: .github/workflows/release.yml(Linux build 잡: pinned zig 액션·cargo-zigbuild·2.17 zigbuild 명령·glibc version ceiling 단계·baseline container run 단계·matrix BIN_DIR과 verify·v3·installer의 경로 치환, 헤더 문장), install/install.sh(inspect()의 stderr 캡처와 die 메시지 첨부, cleanup에 INSPECT_ERR), install/install.ps1(2>$inspectErr 캡처와 Fail 메시지 첨부), tests/release_glibc_baseline.rs(신설: 정적 가드 4개 + GitHub 러너 전용 동적 검사 1개 — 관측 줄을 수신증 폴더에 기록), tests/install_script_cli.rs(fake의 FAKE_INSPECT_FAIL 갈래 + inspect 실패 표시·stdin 0 핀), tests/card/release_branch_version.rs(verify 픽스처에 다리별 BIN_DIR).

구현에서의 한 변경(결정의 의도는 같아요): Plan 3(a)의 "zig tarball을 sha256 검증 후 풀기"는 release.yml의 스크립트 안 curl 금지 규칙(a script holds "curl" — the_workflow_publishes_nothing 가드)에 걸려, pinned action `mlugg/setup-zig@d1434d08867e3ee9daa34448df10607b98908d29`(v2.2.1, 2026-12-17 읽음)로 바꿨어요. 이 액션은 Zig 공식 미러에서 내려받아 공식 minisign 서명을 검증해요(README 인용: "The tarball's minisign signature is also downloaded and verified"). D-3의 의도(버전 고정·무결성 검증·비-PyPI)는 그대로고 zig 0.17.0·cargo-zigbuild 0.25.0(`cargo install --locked --version`) 고정도 같아요. 동적 검사(테스트 코드라 규칙 밖)는 여전히 tarball+sha256 방식으로 zig을 받아 같은 무결성을 이중으로 확인해요.

또 하나의 조정: D-4의 "별도 최상위 대상"은 test_area_layout의 영역 배치 규칙(이동된 card 영역의 단어는 tests/card/의 모듈이어야 해요)에 걸려 `tests/card/release_glibc_baseline.rs` 모듈 + main.rs의 mod 선언 한 줄로 갔어요. SPEC verify 줄이 `--test card release_glibc_baseline`(모듈 필터)로 바뀌었고, 범위가 바뀐 경로와 함께 이 Result에 기록돼요. 카드 체크의 단위 좁힘(units:card::release_glibc_baseline)이 모듈만 선택하니 미래 검사 비용은 영역 전체가 아니라 이 모듈 단위예요.

검증(전부 이 세션이 실행):
- `cargo clippy --locked --offline --all-targets -- -D warnings` → 오류 0(2026-12-17 09:0x KST, cargo fmt --all 뒤).
- `cargo nextest run --locked --offline --test card release_glibc_baseline` → 5 passed(2026-12-17, 정적 가드 4 + 동적 1은 로컬 스킵 — 로컬 Docker 금지).
- `cargo nextest run --locked --offline --test card -E 'test(release_branch_version) | test(github_workflow)'` → 71 passed. `--test install_script_cli` → 88 passed(inspect 실패 표시 핀 포함).
- 가드 뮤턴트 3회 실측: Linux zigbuild 명령 제거·ceiling 단계 제거(이름 변경)·install.sh stderr 캡처 제거 — 각각 대응 가드가 FAIL, nextest exit 100, 변형 뒤 원본 복원(파일 비교) 확인.
- 카드 체크는 GitHub에서: `moai card ci-check C-1119 --generation 1`의 영수증(이 수신증의 요약 줄을 READY가 인용)이고, 동적 검사가 우분투 러너에서 RED(현재 방식 바이너리의 로더 거절 줄)·GREEN(ceiling·컨테이너 통과)을 수신증 폴더의 glibc-baseline-observation.txt에 기록해요 — 그 줄들이 기준 1·2의 GitHub 증거예요.

기준 대응: 기준 1·2는 위 GitHub 실행의 관측 줄(READY 노트가 인용), 기준 3은 release.yml의 두 검사 단계와 정적 가드(뮤턴트 실측), 기준 4는 install.sh·ps1의 stderr 표시와 install_script_cli 핀, 기준 5는 mac·windows 다리·경로·에셋 이름의 불변 가드와 github_workflow_rules·release_branch_version 통과, 기준 6은 이 SPEC의 승인 블록(노트 15577)·독립 전체 리뷰 PASS·랜딩으로 채워져요.

이어받은 세션의 추가 변경(2026-12-17, 카드 체크 run 49970341632·49976379852가 드러낸 것): 동적 검사의 `zig cc` 폴리필 컴파일이 HOME 아래 zig 캐시를 써서 HOME 가드에 걸려, 그 자식에게도 스크래치 `XDG_CACHE_HOME`을 줬어요. 빠른 묶음이 처음 돌면서 `release.yml`의 `BIN_DIR` 경로와 부딪힌 테스트와 스캔 규칙도 맞췄어요: `tests/install_archive_cli.rs`(단계 실행에 `BIN_DIR=release`, v3 단계 고정 텍스트의 `BIN_DIR`, 기본 텍스트 비교에서 이 SPEC이 바꾼 다섯 단계 제외와 `BIN_DIR`를 release 다리로 읽기), `tests/bin_names_signature_cli.rs`(verify 단계에 `BIN_DIR=release`), `tests/card/release_glibc_baseline.rs`(pid 이름 대신 TempDir, 공용 cargo 헬퍼). 앞의 두 파일은 카드의 쓰기 범위 밖이라 `card scope`로 넓혔어요(공유 파일도, tier 2 바닥 경로도, 다른 카드의 범위도 아니에요). 기본 텍스트 비교는 다섯 단계 밖의 줄을 그대로 고정해요. 마지막 카드 체크는 GitHub 실행 49982398565, head a5d32f8365, result=PASS예요(수신증 폴더의 glibc-baseline-observation.txt에 RED·GREEN 관측 3줄).

후속 수정(2026-12-17, 카드 C-1135, 릴리스 CI run 50014984519가 드러낸 것): Linux 빌드 잡의 두 줄이 실제 도구와 맞지 않았어요. (1) `cargo zigbuild --version`은 cargo-zigbuild 0.25.0에서 `unexpected argument '--version'`(exit 2)로 거절돼요. 임시 CARGO_HOME에 0.25.0을 설치해 읽었더니 `cargo-zigbuild --version` 단독 호출이 `cargo-zigbuild 0.25.0`을 출력하고 하위 명령 형태는 거절돼서 그 형태로 바꿨어요. (2) mlugg/setup-zig v2.2.1(고정 SHA의 action.yml을 읽음)의 입력 이름은 `version`이라 `zig-version`은 경고만 남기고 무시돼 zig 고정이 적용되지 않았어요. `version: "0.17.0"`으로 바꿨어요. `tests/card/release_glibc_baseline.rs`의 핀이 잘못된 `zig-version` 형태를 고정하고 있어서 올바른 형태로 바꾸고 잘못된 두 형태가 다시 들어오면 실패하는 부정 핀을 더했어요. 이 브랜치의 `branch:` 줄은 이 후속 카드의 브랜치 이름으로 옮겼어요(승인 digest는 그대로예요). 릴리스 CI의 두 단계 결과는 고친 head로 다시 푸시할 때 리더가 읽어요.

두 번째 후속 수정(2026-12-17, 카드 C-1138, 릴리스 CI run 50033511508): glibc 상한 단계가 `GLIBC_2.17`(접두어 포함)과 기준선 `2.17`을 `sort -V`로 비교해 같은 값도 초과로 판정했어요(접두어가 붙은 쪽이 정렬에서 뒤라서 `lowest`가 기준선이 돼요). 바이너리는 정상(2.17)이었어요. 이제 `GLIBC_`를 뗀 숫자끼리 비교해요. 단계의 비교 줄 그대로를 셸에서 돌려 같음(`GLIBC_2.17`)·낮음(`GLIBC_2.12`, `GLIBC_2.2.5`)은 통과, 높음(`GLIBC_2.29`)은 실패했고, 옛 형태는 같음에서 CI와 같은 문구로 실패해요. 같은 단계의 컨테이너 실행 줄을 읽었더니 `docker run` 안의 자동 pull이 진행 줄을 stderr로 내고 `2>&1`이 그것을 버전 출력의 첫 줄로 읽을 수 있어서, `docker pull --quiet`를 실행 앞에 두었어요. 이 브랜치의 `branch:` 줄은 이 카드의 브랜치로 옮겼어요(승인 digest는 그대로예요).

남은 것: 없음 — 기준 6의 랜딩과(리뷰 뒤) 첫 실제 릴리스 실행에서 두 검사 단계의 잡별 시간은 observe로 남겨요(지금 단계에서는 잴 수 없어요, 카드 기준 3의 실패 조건 자체가 증거예요).
