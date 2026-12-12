---
id: SPEC-20261209-release-install-archives
title: "릴리스 워크플로가 설치 스크립트용 아카이브를 만들어요"
status: approved
revision: 2
created: 2026-12-09
branch: spec/release-install-archives-20261209
approval: {by: user, at: 2026-12-09, basis: "개정 2의 승인 대상은 사용자 결정 124(개정 1을 기본값으로 승인), 125(릴리스 CI에서 한 OS의 check가 실패해도 나머지가 끝까지 돌게 하고 집계 ci는 하나라도 실패면 failure), 126(Windows check 시간 제한 60분에서 90분)이에요. 개정 1과 다른 점은 Windows check timeout 90, 세 check 독립과 집계 ci 실패 규칙을 고정하는 테스트, Q6 build 정책 기본값(세 check가 모두 통과해야 build, 지금 동작 그대로)이에요. Q6은 사용자가 고른 것이 아니라 동작을 바꾸지 않는 보수적 기본값이라 리더가 받아들였어요(결정 로그 127행, 카드 노트 note:885:USER-DECISION 13734). 대상은 draft 커밋 8248eb97d8449292778e49b070ceb30b23c75acf이고, digest는 이 head에서 moai spec show로 다시 읽은 approval_digest이며 리더가 읽은 값과 같아요.", digest: "sha256:4c6fd3bb9d280863b319ecc0943520f977d5b7ce131a3ff5e6607cb739c0c3e5"}
---

# 릴리스 워크플로가 설치 스크립트용 아카이브를 만들어요

## Intent

설치 스크립트(`install/install.sh`, `install/install.ps1`)는 릴리스 `moai-adk-v<version>`에서 `moai-<triple>.tar.xz`(Windows는 `moai-<triple>.zip`)와 `<파일>.sha256`을 내려받아요. 그런데 릴리스 워크플로(`.github/workflows/release.yml`)는 v3 형식 아카이브(`moai-adk_<version>_<os>_<arch>`)와 `checksums.txt`만 만들어서, 첫 v4 릴리스를 게시해도 사이트의 `install.sh`가 내려받기에서 멈춰요. 이 SPEC은 build 잡이 타깃마다 설치 스크립트가 읽는 형식의 아카이브와 체크섬 파일을 함께 만들어 workflow artifact로 올리게 해요. 읽는 사람은 첫 릴리스를 게시하는 사람이고, 그 사람이 artifact를 릴리스에 올리면 설치 스크립트가 그대로 동작해요.

개정 2(사용자 지시, 결정 로그 125행): 한 릴리스 실행에서 세 OS의 check 결과를 모두 볼 수 있어야 해요. 지금까지 Windows check가 한 번도 끝까지 돈 적이 없어요. 지시는 "fail-fast를 끈다"였지만, 최근 두 실행(48179938169, 48024324415)의 기록을 읽어 보면 Windows check는 다른 OS의 실패로 취소된 것이 아니라 job 시간 제한(60분)에 걸려 취소돼요(job 주석: "The job has exceeded the maximum execution time of 1h0m0s"). 구조는 이미 독립이에요: check 세 job은 서로 `needs`가 없고 build 매트릭스는 `fail-fast: false`예요. 그래서 개정 2는 이미 있는 구조를 테스트로 고정하고, 집계 `ci`가 하나라도 실패하면 실패한다는 것을 다시 못 박고, Windows 시간 제한을 사용자가 고르게 해요(Q5). check가 실패한 뒤에 build를 돌릴지는 Q6이에요.

## Docs

릴리스 실행의 artifact는 두 종류가 돼요. 하나는 v3 갱신기가 읽는 `v3-<target>`과 합쳐진 `moai-adk-v3-<version>`이고, 다른 하나는 설치 스크립트가 읽는 `install-<target>`이에요. `install-<target>` 안에는 `moai-<triple>.tar.xz`(Windows는 `.zip`)와 `<파일>.sha256`이 있고, 게시하는 사람이 이 파일을 릴리스 `moai-adk-v<version>`에 그대로 올려요. 워크플로는 여전히 아무것도 게시하지 않고 태그도 만들지 않아요. 예: 리눅스 실행의 artifact `install-linux-x86_64`는 `moai-x86_64-unknown-linux-gnu.tar.xz`와 `moai-x86_64-unknown-linux-gnu.tar.xz.sha256`을 담아요. 이 말은 릴리스 페이지의 설명(`review-and-merge`의 릴리스 풀 리퀘스트 절, `agentic-git-flow`의 릴리스 절, `install/README.md`)과 네 언어 사본에 들어가요.

## Non-goals

- 릴리스·태그·`latest` 표시·업로드·attestation 같은 게시 단계: 사람의 몫이고 이 SPEC은 건드리지 않아요.
- 설치 스크립트 자체의 변경: 스크립트가 읽는 형식에 워크플로를 맞춰요.
- v3 형식 산출(`moai-adk_*` 아카이브, `checksums.txt`, artifact `v3-<target>`·`moai-adk-v3-<version>`)의 변경.
- 새 잡의 추가, `ci` 집계의 변경, `permissions` 변경.
- `dist-workspace.toml`과 cargo-dist 도입: 워크플로는 `dist`를 부르지 않아요.
- 자동 갱신기가 읽는 세 번째 이름 `moai-<os>-<arch>`(단일 바이너리)의 산출: 따로 정해요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the build job of a release run has built a target, the build job shall pack that target's installer archive named `moai-<triple>.tar.xz` (`moai-<triple>.zip` on Windows), with `<triple>` one of `x86_64-unknown-linux-gnu`, `aarch64-apple-darwin` and `x86_64-pc-windows-msvc` for the targets `linux-x86_64`, `macos-arm64` and `windows-x86_64`.
- REQ-2 (REQ-1): IF `tar` cannot write the xz archive or cannot list the packed binary entry back, or the Windows zip is empty, THEN the build job shall fail with a message that names the tool and its version, so no job reports success without the archive.
- REQ-3: The installer archive shall hold one top folder `moai-<triple>/` that contains the built `moai` (`moai.exe` on Windows) and the `skills/` and `agents/` folders beside it.
- REQ-4: When the installer archive is packed, the build job shall write `<archive>.sha256` with one line: the archive's SHA-256 in lowercase hexadecimal, two spaces and the archive's file name.
- REQ-5 (REQ-4): IF neither `sha256sum` nor `shasum` exists or the digest is not 64 hexadecimal digits, THEN the build job shall fail.
- REQ-6: The build job shall upload the installer archive and its `.sha256` as the artifact `install-<target>` with `if-no-files-found: error` and `retention-days: 7`.
- REQ-7: The build job shall leave the v3 archive step, the artifact `v3-<target>`, the job `v3-checksums` and the job `ci` exactly as they are.
- REQ-8: The release workflow shall add no job, no permission, no action beyond the pinned checkout, upload-artifact and download-artifact, and no step that tags, releases, uploads to a release or reads a secret.
- REQ-9: The installer archive layout shall be fixed by a Rust test that runs the packing step's script from `release.yml` on a fake binary and then runs `install/install.sh` on its output through `MOAI_RELEASE_BASE=file://…` in a temporary HOME.
- REQ-10: The release workflow shall keep its three target check jobs independent of each other, with no check job listing another in `needs`, and keep `fail-fast: false` on the build matrix, with no `fail-fast: true` anywhere, so that no job is cancelled because another target's job failed.
- REQ-11: The aggregate job `ci` shall report failure when any job it needs did not succeed.
- REQ-14: The aggregate job `ci` shall run whenever the run is not cancelled, so a failed or skipped job never leaves the run without the check named `ci`.
- REQ-12: The `check-windows-x86_64` job shall carry the job time limit of 90 minutes (the user's pick, Q5), so that a Windows check slower than the earlier 60 minutes still ends by its own result and a run shows all three targets.
- REQ-13: The build job shall start only when the plan and all three target checks succeeded (the default of Q6, the behaviour the workflow has).

## Acceptance

- AC-1 (REQ-1, REQ-3, REQ-4): on this host the packing step's script makes `moai-<triple>.tar.xz` and its `.sha256` with the layout of REQ-3, the first field of the `.sha256` equals the archive's SHA-256, no staging folder is left, and the Windows branch makes a zip with `moai-x86_64-pc-windows-msvc/moai.exe`, `skills/` and `agents/` where `pwsh` exists · verify: `cargo nextest run --locked --offline --test install_archive_cli pack_`
- AC-2 (REQ-2, REQ-5): with a `tar` that always fails first on PATH, the step exits non-zero, prints the xz message and leaves no archive; a digest that is not 64 hex digits fails the step · verify: `cargo nextest run --locked --offline --test install_archive_cli guard_`
- AC-3 (REQ-6): the new upload step names the artifact `install-${{ matrix.target }}`, path `dist-install/`, `if-no-files-found: error` and `retention-days: 7`, and the upload and retention counts of the workflow tests are the new numbers · verify: `cargo nextest run --locked --offline --test install_archive_cli pins_`
- AC-4 (REQ-7): the v3 step, its upload, `v3-checksums` and `ci` have the same text as at the base, and the v3 folder holds the same two files before and after the installer step; the reviewer also reads the diff of `release.yml` against the base and finds no removed line inside those parts · verify: `cargo nextest run --locked --offline --test install_archive_cli v3_`
- AC-5 (REQ-8): the workflow publishes nothing, its pins, permissions and job set hold, the v3 model test still finds the tag, and the changed counts of `the_jobs_keep_their_settings` pass · verify: `cargo nextest run --locked --offline --test card --test workflow_ci_steps -E 'test(release_suite) | test(release_branch_version) | test(release_ci_v4) | test(github_workflow_rules) | binary(workflow_ci_steps)'`
- AC-6 (REQ-9): `install/install.sh` installs the packed archive: exit 0, "Checksum verified", the binary under `versions/<version>/bin/moai`, `skills/` and `agents/` in the version folder · verify: `cargo nextest run --locked --offline --test install_archive_cli install_`
- AC-9 (REQ-10): a test reads `release.yml` and asserts that no check job names another check job in `needs`, that the build matrix has `fail-fast: false` and that the text holds no `fail-fast: true` · verify: `cargo nextest run --locked --offline --test card parallel_checks_`
- AC-10 (REQ-11, REQ-14): the aggregate keeps `if: ${{ !cancelled() }}` and fails and names each needed job that did not succeed · verify: `cargo nextest run --locked --offline --test card aggregate_ release_run_aggregate_is_named_ci`
- AC-11 (REQ-12): the Windows check passes `timeout: 90` and the Linux and macOS checks and the build keep their limits (30, 90, 45) · verify: `cargo nextest run --locked --offline --test card --test workflow_ci_steps -E 'test(release_run_checks_call_the_target_workflow) | test(release_gives_)'`
- AC-12 (REQ-13): the build matrix still needs the plan and the three checks · verify: `cargo nextest run --locked --offline --test card release_run_build_is_one_matrix`
- AC-13 (REQ-10, REQ-12): in the next release run each of the three check jobs ends by its own result and none ends `cancelled` by its time limit · manual: after the person pushes a release branch, `gh run view <run-id> --json jobs` (read only) lists each check job's conclusion and times; `not_run` until that push, and if the Windows check still hits its limit the run shows it
- AC-7 (REQ-1, REQ-6): the artifact list of the next release run shows `install-<target>` for all three targets next to the v3 ones · manual: after the person pushes a release branch, `gh run view` and `gh api repos/<owner>/<repo>/actions/runs/<run-id>/artifacts` (read only) list them; `not_run` until that push, and the Windows leg and the xz behaviour on the real runners are first seen there
- AC-8 (REQ-3, REQ-4): an archive downloaded from that run installs: `gh run download` into an empty folder, the files under `<tmp>/download/moai-adk-v<version>/`, then `HOME=<tmp>/home MOAI_RELEASE_BASE=file://<tmp>/download sh install/install.sh --version <version>` exits 0 and the installed `bin/moai --version` prints the release version · manual: record the exit code and that line in the card; `not_run` until the release run exists

## Scope

- write: `.github/workflows/release.yml`
- write: `tests/install_archive_cli.rs`
- write: `tests/card/release_branch_version.rs`
- write: `tests/card/release_ci_v4.rs`
- write: `tests/workflow_ci_steps.rs`
- write: `.moai/specs/SPEC-20261209-release-install-archives/**`
- write: `install/README.md`
- write: `docs-site/src/content/docs/workflow/review-and-merge.md`
- write: `docs-site/src/content/docs/concepts/agentic-git-flow.md`
- write: `docs-site/src/content/docs/ko/workflow/review-and-merge.md`
- write: `docs-site/src/content/docs/ko/concepts/agentic-git-flow.md`
- write: `docs-site/src/content/docs/ja/workflow/review-and-merge.md`
- write: `docs-site/src/content/docs/ja/concepts/agentic-git-flow.md`
- write: `docs-site/src/content/docs/zh/workflow/review-and-merge.md`
- write: `docs-site/src/content/docs/zh/concepts/agentic-git-flow.md`
- read-only: `install/install.sh`
- read-only: `install/install.ps1`
- read-only: `tests/install_script_cli.rs`
- read-only: `dist-workspace.toml`
- read-only: `tests/card/release_suite.rs`
- read-only: `tests/card/github_workflow_rules.rs`
- read-only: `tests/card/release_pr_three_os.rs`
- read-only: `.github/workflows/candidate-target.yml`
- read-only: `tests/bin_names_signature_cli.rs`
- read-only: `tests/shipped_text_never_runs_moai_cli.rs`
- read-only: `tests/build_commit_cli.rs`
- forbidden: `install/install.sh`
- forbidden: `install/install.ps1`
- forbidden: `dist-workspace.toml`
- forbidden: `Cargo.toml`
- forbidden: `.github/workflows/audit-gate.yml`
- forbidden: `.github/workflows/candidate-target.yml`
- forbidden: `.github/workflows/check-guard.yml`
- forbidden: `.github/workflows/moai-label-sync.yml`

Notes on the scope, outside the path lines: in `release.yml` the `build` job gains one step and one upload after the v3 upload, the `check-windows-x86_64` job's `timeout` changes (Q5), and the header comment changes; the v3 step text stays untouched. In `release_branch_version.rs` the upload, `uses` and `retention-days` counts change and the `parallel_checks_` tests are added. In `release_ci_v4.rs` only the Windows timeout in the target table changes, and in `workflow_ci_steps.rs` only the Windows timeout in `release_gives_only_the_macos_check_ninety_minutes` changes, which is renamed to `release_gives_the_macos_and_windows_checks_ninety_minutes` because its old name would be false (a renamed test needs the join tree's own build in the check, so the receipt says so). The document lines and `install/README.md` are written in SYNC, after the audit. Remote settings of any kind (tag, release, ruleset, push) are forbidden, and the two install scripts are held by another open change.

## Plan

1. Write the new test file `tests/install_archive_cli.rs` first (red): it reads `release.yml` at run time, finds the step by its `- name:` line, runs its script with `bash -eo pipefail` on a fake `moai` that answers `install-inspect`, and covers the packing (`pack_`), the guard (`guard_`), the text pins (`pins_`), the v3 folder (`v3_`) and the install (`install_`).
2. Add to the `build` job of `release.yml`, after the v3 upload, the step `Installer archive and its checksum` (`id: installer`): the target-to-triple `case`, a staging folder `dist-install/stage/moai-<triple>/` with the built binary and `skills` and `agents`, `tar -cJf` (Windows: `Compress-Archive`), a listing check, the hash and the `.sha256` line, `rm -rf dist-install/stage`, then the upload `install-${{ matrix.target }}`. The script takes its values through `env:` and uses no `${{` and no word the publish-nothing tests ban.
3. Raise the upload, `uses` and `retention-days` counts in `release_branch_version.rs` from 2 to 3 and fix their comments; run the other tests that read `release.yml` unchanged.
4. Submit the card check (`moai check affected --card <base>..<head>`, bare, once) and the READY note with one `guard-mutant:` line per new guard test.
5. After the audit, SYNC writes the document lines of Scope in four languages.
6. After the person pushes a release branch, record AC-7, AC-8 and AC-13 from the real run.
7. Revision 2: add the `parallel_checks_` tests to `release_branch_version.rs` (red is not expected, the structure already holds; the mutants show the test bites), change `check-windows-x86_64` `timeout` to the value of Q5 and the two pins that name it (`release_ci_v4.rs` target table, `workflow_ci_steps.rs` test, renamed), and run AC-9 to AC-12. In SYNC, search the documents for the old Windows limit and the check times and correct them.

## Risks

- Whether `tar -J` and `xz` work on `ubuntu-24.04`, `macos-15` and `windows-2025` is not stated anywhere in the repository. The step fails loudly (REQ-2) and prints `tar --version` and `command -v xz` so the first release run is the evidence; there is no fallback and no install of a tool on the runner.
- The Windows leg of the release run has never run on a real runner, and the zip is built with `Compress-Archive` through `pwsh` as the v3 step does. A wrong Windows archive is first seen in the first release run; the local tests prove the shape with `pwsh` on a Mac, not Windows itself.
- The count pins in `release_branch_version.rs` change, and another open change holds `tests/card/`. The edit is small and the order of landings decides which one joins.
- A third asset name (`moai-<os>-<arch>`, a single binary) is read by the in-product updater and is made by nothing. This SPEC leaves it, and the Docs line names the three names so a reader does not mix them.
- The cause of the Windows cancellation is read from two runs and one job annotation, not from a repeat: a longer limit may still not be enough (the macOS check took about 65 minutes against its limit of 90, and no Windows check has ever ended). If the next run shows Windows over 90 minutes, the run is the evidence for a further revision, and the check set's own cost is the next question.
- A longer Windows limit raises the cost of a failing release run (the runner is billed until the limit), and the person who pushes the release branch pays it.
- Q6 option b (build only the targets whose check passed) cannot be written as a job-level condition, because the `matrix` context is not available in a job's `if` (read from memory of the GitHub Actions documentation, unverified here: the implementation reads it first). It would put an `if:` on the steps of the `build` job and leave `v3-checksums`, which downloads all three `v3-<target>` artifacts, with a set of fewer than three, which touches REQ-7.
- The archives only reach users when the person uploads them to the release `moai-adk-v<version>`; a release published without them still stops the installer at the download.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The installer archives are a separate artifact `install-<target>`, not extra paths of `v3-<target>` (default, Q1 답 대기) | `v3-checksums` downloads `v3-*` with merge into one folder, so extra files would flow into `moai-adk-v3-<version>` and break REQ-7. The cost is that three count pins go from 2 to 3 | A revision that moves the files into the v3 artifact and edits the join |
| D-2 | The archive has one top folder `moai-<triple>/` (default, Q2 답 대기) | It is the cargo-dist shape that `dist-workspace.toml` and `install/README.md` describe, both installers find the binary one folder deep, and it never unpacks into the current folder. A flat archive also works | A revision to a flat archive; the installers need no change |
| D-3 | xz is not installed or preflighted: the step runs `tar -cJf`, lists the result back, and fails with the tool version (default, Q3 답 대기) | A runner install changes the network and permission surface, and bsdtar on macOS has xz built in, so checking for an `xz` binary would be wrong there | A revision that adds an install step or another compressor after the first run shows what is missing |
| D-4 | The triple comes from a `case` on the target inside the step, not from a new matrix key | The tests read the matrix keys `target`, `runner`, `exe` and the step can then be run from `TARGET` and `EXE` alone | A revision that adds a `triple:` key and edits the matrix pins |
| D-5 | The `.sha256` line is `<hex>␣␣<file name>` like the v3 line, hashed with `sha256sum`, else `shasum -a 256` | The installers read only the first field (64 hex), and the same line also passes `sha256sum -c` | A revision of the line format; the installers accept a bare digest too |
| D-6 | The new step and upload come after the v3 upload and before `v3-checksums` (the end of the `build` job) | The v3 step text is pinned by tests and stays unchanged, and no job or `needs` list changes | A revision that moves them; only the test counts stay the same |
| D-7 | The new test lives in a new top-level file `tests/install_archive_cli.rs` with a small copy of the fake binary | `tests/install_script_cli.rs` is held by another open change and a top-level file needs no module line and no `tests/areas.toml` edit. Q4 was approved with its default in revision 1 (decisions log 124) | A revision that moves the cases into `install_script_cli.rs` after its holder lands |
| D-8 | Revision 1 (D-1 to D-7, Q1 to Q4) was approved by the user with every default on 2026-12-09 (decisions log 124, approval digest `sha256:62abd3289a60bdea45fe60b4c50e1dcd68121bfd72eeb1a19f704ea51c751735`); revision 2 adds D-9 to D-11 and needs its own approval | The digest covers the text of revision 1, and revision 2 changes the text | none; history |
| D-9 | The three-OS-in-one-run order (user instruction, decisions log 125) is carried by pinning the independent structure with tests, not by a new `fail-fast` line: the structure already holds, because the check jobs have no `needs` among them and the build matrix has `fail-fast: false` | The job records of runs 48179938169 and 48024324415 show the macOS check running to its end after the Linux check failed, and the Windows check cancelled at 60 minutes 13 to 14 seconds with the annotation about the maximum execution time | A revision that drops the `parallel_checks_` tests |
| D-10 | The Windows check job time limit goes from 60 to 90 minutes (the user's pick, decisions log 126) | The same two runs: the Windows check never ended inside 60 minutes, the macOS check took about 65 minutes against its 90. 90 is the macOS value, so the one table of limits stays easy to read. The real Windows duration is unknown, so this is a first step the next run measures | A revision that sets another value; two test pins name it |
| D-11 | The build keeps starting only when the plan and all three checks succeeded (default, Q6 답 대기) | The `v3-checksums` job joins the three `v3-<target>` artifacts and REQ-7 keeps the v3 output unchanged, so a build of fewer than three targets would hand it an incomplete set. A check that failed already shows its result and the aggregate `ci` already fails on it | A revision that gates the build steps per target |

## Interview

- Q1: 설치용 아카이브를 별도 artifact `install-<target>`로 올리나요, v3 artifact에 경로를 더하나요? → A: (사용자 선택 대기) 기본값은 별도 artifact예요(D-1). 합치면 v3 형식이 바뀌어서 "v3 산출은 그대로"가 깨져요.
- Q2: 아카이브 안에 최상위 폴더를 두나요, 평평하게 두나요? → A: (사용자 선택 대기) 기본값은 `moai-<triple>/` 폴더 하나예요(D-2). 설치 스크립트는 둘 다 읽고, cargo-dist 모양과 같아요.
- Q3: 러너에 xz가 없으면 빌드가 도구를 설치하나요, 실패하나요? → A: (사용자 선택 대기) 기본값은 실패하고 메시지를 남기는 거예요(D-3). 첫 릴리스 실행이 증거가 되고, 설치는 네트워크와 권한을 바꿔요.
- Q4: 새 테스트를 새 파일에 두나요, 설치 스크립트 테스트에 더하나요? → A: (사용자 선택 대기) 기본값은 새 파일이에요(D-7). 그 파일은 다른 열린 변경이 쥐고 있어요.
- Q5: Windows check의 job 시간 제한을 60분에서 얼마로 늘리나요? → A: 사용자가 90분을 골랐어요(D-10, 결정 로그 126행, macOS와 같게). 최근 두 릴리스 실행에서 Windows check는 60분 13초에 시간 초과로 취소됐고, macOS check는 약 65분에 끝났어요(제한 90). 늘리면 실패하는 실행의 러너 비용도 같이 늘어요.
- Q6: check가 하나 실패한 뒤에 build를 어떻게 하나요? → A: (사용자 선택 대기) 기본값은 세 check가 모두 통과해야 build예요(D-11, 지금 동작). 다른 선택은 통과한 OS만 build예요. 이건 build 매트릭스의 단계마다 조건을 달아야 하고, 세 `v3-<target>` artifact를 모두 받는 `v3-checksums`가 세 개보다 적은 묶음을 받게 되어 "v3 산출은 그대로"와 부딪혀요. check 실패의 결과는 어느 쪽이든 `ci`가 이미 실패로 보여 줘요.
- Q7: 리더가 준 요구(build 잡이 타깃마다 tar.xz·zip과 `.sha256`을 artifact로, 구성 테스트, v3 그대로, 다음 릴리스 실행의 목록과 `MOAI_RELEASE_BASE` 설치 실측) → A: 요구사항과 수락 기준 1~8에 담았어요. 사용자의 선택이 아니라 리더의 범위 지시예요.

## Result

구현 중이에요(완료 결과는 SYNC에서 채워요).

### 관찰과 승인된 범위 밖 쓰기

- 새 테스트 파일 `tests/install_archive_cli.rs`는 카드 체크의 `test_tables` 단계가 저장소 표에 등록하라고 요구했어요. 형제 테스트와 같은 방식으로 `tools/repo_scans.json`(공유 파일, `card line-lease`로 한 번 쓰고 돌려줬어요: `reads-shipped-files`와 `reads-workflow-ci-steps`의 `test_targets`와 `rules`에 이 테스트를 더한 5줄, 지운 것은 쉼표를 붙이려고 다시 쓴 마지막 항목 1줄뿐이에요)와 `tests/repo_scans_table.rs`(`EXEMPT`·`FILE_READ_EXEMPT` 행 하나씩, 임시 프로젝트 경로에만 걸어요)를 썼어요. 이 두 경로는 승인된 Scope에 없어서 리더에게 물었고, 리더가 기본값(SPEC을 개정하지 않고 Result에 적기)으로 답했어요(사용자 위임 결정 131, 카드 노트 13754).
