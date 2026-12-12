---
id: SPEC-20261206-lane-build-dir
title: "새 카드의 워크트리가 빈 target/ 대신 복제한 빌드 폴더로 시작하고, sccache가 워크트리 경로를 넘어 적중해요"
status: approved
revision: 1
created: 2026-12-06
branch: spec/lane-build-dir-20261206
approval: {by: user, at: 2026-12-06, basis: "카드 노트 13168(리더 대화의 선택 질문, 2026-12-06 15:2x KST)과 결정 기록의 같은 시각 줄: 권장안 그대로 승인. D-1 (a) 복제 시작, D-2 sccache 업그레이드는 측정에서 적중률이 낮다고 확인된 뒤 사용자에게 따로 물음, D-3 첫 체크 중앙값 25% 이상 줄 때만 채택. 작성 레인이 digest를 지금 head에서 다시 확인하고 옮겨 적었어요.", digest: "sha256:f41d20ad3930487547c6119421fe7658b2e97e061445c6ffb390e15a580efec9"}
---

# 새 카드의 워크트리가 빈 target/ 대신 복제한 빌드 폴더로 시작하고, sccache가 워크트리 경로를 넘어 적중해요

## Intent

레인이 카드를 바꿀 때마다 새 워크트리를 만들고, 워크트리마다 `target/`이 따로라서 새 카드의 첫 체크는 처음부터 빌드해요. 같은 워크트리의 두 번째 체크는 거의 다시 컴파일하지 않아요(바뀐 것 없는 `cargo build`가 0.26초, 2026-12-06 측정). 이 SPEC은 그 차이를 줄이는 두 길을 비교하고, 문서로 확인된 것만 고르고, 고른 것은 측정 전후로 확인해요.

- 길 A: 새 워크트리를 만들 때 다른 워크트리의 Cargo 출력만 APFS 클론으로 복사해 시작해요(`worktree-new --seed-build-from`).
- 길 B: sccache가 워크트리 경로가 달라도 같은 컴파일을 적중하게 `SCCACHE_BASEDIRS`를 슬롯 자식에게 줘요. 설치된 sccache 0.19.0은 이 값이 Rust에 효과가 없어서 0.20.0 이상이 필요해요.

공식 문서로 확인한 사실(Research 절)이 이 선택을 좁혀요. (1) 새 워크트리는 소스 파일이 방금 만들어져서 복사한 빌드 폴더의 dep-info보다 항상 새로워요. Cargo는 우리 패키지(경로 crate)의 freshness를 수정 시각으로 정하므로 우리 패키지와 테스트 바이너리는 길 A로도 다시 컴파일될 가능성이 커요. 아낄 수 있는 것은 레지스트리 의존성의 컴파일이에요. (2) 내용 기반 freshness(`-Z checksum-freshness`)는 nightly 전용이고 설치된 cargo 1.94.1에는 없어요. (3) 폴더 하나를 여러 워크트리가 같이 쓰는 방식은 Cargo가 폴더를 잠가서 모든 레인이 한 줄로 서요. 그래서 이 SPEC은 구현 전에 측정 슬라이스(S0)를 두고, 측정이 나아지지 않으면 되돌려요.

## Docs

레인이 새 카드를 시작할 때 쓰는 명령이 하나 늘어요.

```
moai worktree-new lane-b --branch spec/<slug>-<yyyymmdd> --seed-build-from <지난 워크트리 폴더>
```

- 지난 워크트리의 `target/debug`, `target/release`, `.rustc_info.json`, `CACHEDIR.TAG`만 새 워크트리의 `target/`으로 복제돼요. 체크 로그와 노트(`check-affected-*`, `<이름>/`)는 복제되지 않아요.
- 복제는 같은 볼륨에서 데이터 블록을 공유하는 복사라서 디스크를 거의 더 쓰지 않아요. 지난 워크트리는 읽기만 하고 아무것도 바뀌지 않아요.
- 조건이 맞지 않으면(다른 볼륨, 지금 도는 cargo가 있음, 빌드 출력 없음) 워크트리는 그대로 만들어지고 복제만 건너뛰어요. 답에 이유가 한 줄 나와요.
- 새 워크트리의 첫 체크는 레지스트리 의존성을 다시 컴파일하지 않아요. 우리 패키지는 수정 시각 때문에 다시 컴파일될 수 있어요(측정으로 확인해요).
- sccache가 0.20.0 이상이면 슬롯 아래 cargo가 `SCCACHE_BASEDIRS`를 받아 워크트리끼리 컴파일 결과를 나눠요. 직접 정한 값이 있으면 그 값을 써요. sccache 설치와 업그레이드는 사용자의 몫이에요.

## Non-goals

- 한 `target/` 폴더를 여러 워크트리가 동시에 쓰게 하는 일(Cargo가 폴더를 잠가요). `CARGO_TARGET_DIR`은 계속 정하지 않아요.
- 빌드 폴더를 옮기거나(이동) 지난 워크트리의 `target/`을 지우는 일. 복제만 하고, 정리는 `worktree-gc-*` 몫이에요.
- 워크트리 삭제·정리 규칙 변경, 다른 프로젝트의 폴더, `CLAUDE.md`의 빌드 폴더 규칙(워크트리마다 자기 `target/` 하나) 변경.
- sccache를 설치하거나 업그레이드하는 일, `~/.cargo/config.toml` 쓰기, 전역 `RUSTC_WRAPPER`·`SCCACHE_*` 설정. 사용자 선택(guarded)이에요.
- 한 워크트리를 레인이 계속 쓰며 브랜치만 바꾸는 방식. 수정 시각 문제는 없지만 FAIL 뒤 수정이 지난 워크트리로 돌아와야 해서 별도 규칙 변경이 필요해요(D-1).
- Linux·Windows의 복제. 지원은 macOS이고 다른 OS는 복제를 건너뛰어요(Mac 픽스처로 다른 OS 결과를 주장하지 않아요).

## Requirements

<!-- Rule 1: exactly one `shall` per requirement line. Rule 2: every When requirement needs an IF/THEN requirement that names it, or ends with "· failure: none — reason". -->
- REQ-1: When `worktree-new` gets `--seed-build-from <worktree>` and the donor passes REQ-2, the command shall clone the donor's Cargo output into the new worktree's own `target/` with the platform's clone copy and answer the file count, the elapsed time and `cloned` as true or false.
- REQ-2 (REQ-1): IF the donor is not a linked worktree of this repository directly under `.claude/worktrees`, sits on another volume, holds no Cargo output, has a Cargo lock held by a running build, or the platform is not macOS, THEN the command shall still make the worktree and answer `seed` as skipped with that one reason and write nothing under the new `target/`.
- REQ-3: The seed shall copy only the Cargo output folders `debug` and `release`, the file `.rustc_info.json` and the file `CACHEDIR.TAG` of the donor `target/`, so no check log or note of a card is copied · failure: none — a name outside that list is never read.
- REQ-4: The seed shall keep the modification times of every copied file, folder and link, so the freshness decision of Cargo for unchanged inputs stays as the donor left it · failure: none — a copy that loses times is a failed AC-1.
- REQ-5: The seed shall write nothing in the donor · failure: none — the clone makes new files only.
- REQ-6: Where the `sccache` found on the path reports version 0.20.0 or later and the caller left `SCCACHE_BASEDIRS` empty, the slot tools shall give every command they start the primary checkout's `.claude/worktrees` folder as `SCCACHE_BASEDIRS` and say so on the slot line.
- REQ-7 (REQ-6): IF the caller already set `SCCACHE_BASEDIRS`, the `sccache` version is older than 0.20.0 or cannot be read, or the primary checkout cannot be found, THEN the slot tools shall leave the environment of the command exactly as it is.
- REQ-8: When the measurement slice runs, it shall record in the Result the first-check and second-check build times, the compile counts by class and the sccache hits and misses by class for every compared setup, each three times on the same machine · failure: none — a missing number is written as not_run, never as a pass.
- REQ-10: The new `target/` after a seed shall be a real folder inside the new worktree that holds no link to the donor, so two lanes never write one build folder · failure: none — the clone makes new files only.
- REQ-9: The change shall leave `CARGO_TARGET_DIR` unset, every worktree on its own `target/`, the worktree-slot caps, the free-disk floor and the existing answers of `worktree-new` as they are · failure: none — the existing tests check it.

## Acceptance

- AC-1 (REQ-1, REQ-3, REQ-4): in a temporary repository with a donor worktree that holds `target/debug` files with old modification times, `check-affected-*` logs and a `<name>/` notes folder, the new worktree holds the same `debug` file list with the same modification times for files, folders and links, holds none of the logs or notes, and the answer shows `cloned` and the file count · verify: `cargo nextest run --locked --offline --test worktree_new_seed_cli seed_clones_only_cargo_output_and_keeps_times`
- AC-2 (REQ-2): a donor outside `.claude/worktrees`, a donor on another device (a test seam names the device), a donor without output, a donor whose `target/debug/.cargo-lock` is held by a running process and a non-macOS platform (a test seam) each make the worktree and answer `skipped` with the reason, and the new `target/` stays empty · verify: `cargo nextest run --locked --offline --test worktree_new_seed_cli seed_is_skipped_with_one_reason_and_the_worktree_is_made`
- AC-3 (REQ-5, REQ-10): after a seed, every file and modification time of the donor is the same as before, the new `target/` is a directory and no link, and no file in it shares an identity with a donor file that a write could reach · verify: `cargo nextest run --locked --offline --test worktree_new_seed_cli seed_leaves_the_donor_untouched_and_the_new_target_its_own`
- AC-4 (REQ-6, REQ-7): with a stand-in `sccache` that prints 0.20.0, a slot child sees `SCCACHE_BASEDIRS` as the worktrees folder and the slot line says so; with 0.19.0, an unreadable version, a caller value or no primary checkout the child's environment is unchanged · verify: `cargo nextest run --locked --offline --test heavy_slot_cli slot_gives_sccache_basedirs_only_for_a_new_enough_sccache`
- AC-5 (REQ-8): the Result of this SPEC lists, for a fresh worktree and for a seeded one on the same tip, the first and second check build times (three runs each, median), the count of Fresh and compiled units by class (registry dependency, workspace package, test binary) and the sccache hits and misses by class with sccache 0.19.0 and with 0.20.0 or later, and states which setup was kept or reverted · manual: read the Result table and its log paths
- AC-6 (REQ-9): the existing worktree, slot and help tests pass without a weakened assertion, and the help goldens show the new option · verify: `cargo nextest run --locked --offline --test worktree_cli --test worktree_build_root --test heavy_slot_cli --test help_layout`

## Scope

- write: `.moai/specs/SPEC-20261206-lane-build-dir/spec.md`
- write: `src/worktree_new.rs`, `src/ops/worktree_new.rs`
- write (slice S2 only): `src/heavy_slot.rs` (the card that owns the load gate also edits this file; take it after that card lands or merge its tip first)
- write: `tests/worktree_new_seed_cli.rs`, `tests/heavy_slot_cli.rs`, `tests/fixtures/help/*.txt`
- write: `skills/moai/references/internal/build-slots.md`
- write (shared files, by `moai card line-lease` only): `tests/areas.toml`, `skills/moai/references/source-manifest.json`, `tools/repo_scans.json`
- read-only: `src/worktree.rs` (`cargo_build_folder`), `src/worktree_slot.rs`, `src/worktree_gc.rs`, `src/lane_env.rs`
- forbidden: `CLAUDE.md`, `.moai/project.yaml`, the real HOME, any change to `worktree-gc-*` rules, any deletion

## Plan

S0 (measurement, no product change; it needs the worktree rebuild fix landed and a build of that tip installed): in throwaway worktrees of one tip, one at a time under one heavy slot, measure (1) a fresh worktree's first check build, (2) the second check in the same worktree, (3) a worktree seeded by `cp -c -pR` from a finished worktree (`cargo build -v`, count Fresh and compiled units by class, then the check build), (4) sccache 0.19.0 hits and misses by class from `SCCACHE_LOG=debug` crate lines with the stats zeroed first, and (5) the same with a sccache 0.20.0 or later in a throwaway `SCCACHE_DIR` that the user installed or approved. Write the numbers into the Result. Stop here when the numbers do not improve: record the reason and revert the SPEC to a rejected record.
S1 (only when S0 (3) shows fewer compiled units and a shorter first check): RED tests AC-1..AC-3, then `--seed-build-from` in `worktree-new`, the help text and its goldens, one paragraph in the build-slots reference. The READY carries the first-check time before and after on the same tip.
S2 (only when S0 (5) shows more hits and the user has installed the new sccache): RED test AC-4, then `SCCACHE_BASEDIRS` in the slot tools' child environment. The READY carries the sccache hit rate before and after.
Every cargo run goes through `moai heavy-slot-acquire --name <lane> --max 2`, one at a time. The check receipt is `check affected --card`, unwrapped.

## Risks

- The new worktree's checked-out sources are newer than the copied dep-info, so the workspace package and every test binary rebuild; only registry dependencies are saved. If the dependencies are a small share of a first check, S1 is not worth its code (S0 decides).
- The documents say Cargo "strives" to keep a renamed project folder's cache valid and call it best effort; copying a target folder to another path is not documented. dep-info files hold absolute paths of the donor; if that makes dependency units dirty the seed saves nothing (S0 (3) shows it).
- A clone of a folder that a build is writing mixes old and new files (the manual calls the result undefined). REQ-2 refuses a donor with a held lock; a build that starts between the check and the copy is not caught.
- Cloned blocks diverge as the new worktree builds; the worst case is a full copy of the donor's size in free disk. The free-disk floor of `worktree-new` still applies. A write onto a shared block can return `ENOSPC` on a full volume.
- sccache 0.19.0 includes the working directory and `CARGO_MANIFEST_DIR` in the key, so `SCCACHE_BASEDIRS` has no effect on Rust until 0.20.0; with it, a hit can carry another worktree's path in debug info and in values read with `env!`.
- Crates that link (build scripts, binaries, proc macros and likely test binaries) are never cached by sccache; incremental crates (the debug profile's workspace members) are not cached unless `SCCACHE_ALLOW_INCREMENTAL=cache` is set (0.20.0 or later), which is outside this SPEC.
- The build script's per-commit `rustc-env` value (the commit id) is hashed into the key of the crate that reads it, so a new commit misses that crate under any cache; separating the commit id from the library is a separate change.
- `cp -c` is flagged non-standard by its manual and silently copies bytes when the volume cannot clone; REQ-2 compares devices first, and AC-1 reports `cloned`.
- A lane that names the wrong donor (a worktree at a much older tip) gets stale units that Cargo rebuilds; the donor is the caller's choice (D-5).

## Research (read 2026-12-06 KST; every Cargo page by WebFetch summary, so quotes are the fetch tool's text; checksum not_run unless named)

| Question | Source and read time | Quote | Verdict |
| --- | --- | --- | --- |
| Is the target folder per workspace root, and can it be moved with the project? | doc.rust-lang.org/cargo/reference/build-cache.html (15:17 KST), nightly-rustc fingerprint module docs (15:17 KST) | "By default, both directories point to a directory named `target` in the root of your _workspace_." and "We strive to maintain a property where if you rename a project directory Cargo will continue to preserve all build artifacts and reuse the cache." (best effort) | A: measure |
| How does Cargo decide a path crate is fresh? | nightly-rustc fingerprint (15:17 KST) | "If any input files are missing, or are newer than the dep-info, then the unit is dirty." and "For path packages, it is a string of the mtime of the newest file in the package." Registry and git units: "no mtime checking is done" | explains the Risk; unverified on the installed 1.94.1 |
| Can two worktrees share one target dir? | flock.rs source comment (15:17 KST); the Cargo Book is silent | "A "filesystem" is intended to be a globally shared, hence locked, resource in Cargo." | reject; mixed source roots unverified |
| Is there a stable content-based freshness? | doc.rust-lang.org/nightly/cargo/reference/unstable.html, GitHub issue 14136, stable config page (15:20 KST); `cargo --version` 1.94.1 | "The `-Z checksum-freshness` flag will replace the use of file mtimes in cargo's fingerprints with a file checksum value." Tracking issue open, no milestone; stable `[build]` has no `fingerprint` key | reject for now; a maintainer comment (2026-09-03) says "We are preparing to stabilize a new `build.fingerprint` config field", no stabilization PR or version found; the changelog was read only in part |
| Does sccache share Rust compiles across directories? | github.com/mozilla/sccache README, docs/Rust.md, docs/Configuration.md, docs/Local.md at main (15:16 KST), sha256 `2bcebb4e49340bc99748d5296ac0a8b03af35aecc0f3f8430d8b059cb800de0f` (README), `db71a5b49e77f4c2ca21082d45a87d73495c46d42b022a6895bead9544f72009` (Rust.md), `3476930e87dd4234b0a25414b4b761af4c76eb8c34a69098e161a0329433d5d7` (Configuration.md), `aa091502ac39410bbb104cd090448ecb9bda8a2fb19a9643f863bc9363b44749` (Local.md); `src/compiler/rust.rs` at tag v0.19.0 | "By default, sccache requires absolute paths to match for cache hits." and the v0.19.0 key hashes "The cwd of the compile." | 0.19.0: reject for sharing |
| Since when does `SCCACHE_BASEDIRS` apply to Rust? | release notes v0.14.0 (C/C++ only, 2026-02-09), v0.20.0 (2026-11-23), v0.21.0 (2026-12-04) | "**Rust**: `SCCACHE_BASEDIRS` now applies to Rust compiles (#2918, #3022)" (v0.20.0); the README says it is meant for "Git worktrees" | B: measure with 0.20.0 or later; installed is 0.19.0 (`sccache --version`) |
| Which compiles can sccache cache? | docs/Rust.md at main (15:16 KST) | "Crates that invoke the system linker cannot be cached. Examples are `bin`, `dylib`, `cdylib`, and `proc-macro` crates." and incremental crates "are not cached by default" | limits the gain of B |
| How are hits read per crate? | `sccache --help` (installed 0.19.0), `src/server.rs` v0.19.0 | `--show-stats`, `--stats-format json`, `--zero-stats`; counters are per language, not per crate; `SCCACHE_LOG=debug` prints `[<crate>]: compile result: cache hit` or `cache miss` | S0 (4): count those lines by crate class; verified in source, not run |
| Does `cp -c` clone and keep times? | `man cp`, `man 2 clonefile`, `man 3 copyfile` on macOS 27.2.1 (man cp dated 2025-09-02); a scratch-folder test | "copy files using clonefile(2). Note that if the source and target are on different filesystems, or the target filesystem does not support cloning, cp will fallback to using copyfile(2)"; test: `cp -c -R` keeps file times but not folder or link times, `cp -c -pR` keeps all | adopt `cp -c -pR` after S0 (3) |
| Is a recursive clone atomic and safe while the source changes? | `man 3 copyfile` | "copyfile() does not clone directories atomically. If the source hierarchy changes during the traversal, the results are undefined." | the donor must be idle (REQ-2); a direct `clonefile` call on a folder is "strongly discouraged": reject |
| Apple's own text on clones | Apple File System Guide "Features" (archive page, via the fetch summary; PDF reference sha256 `74c3db584971aea2b11549ca25799ead824e1bd8994e94cd3f8665ce5aea79cc`) | "cloning for files and directories, snapshots, space sharing" | no figure on space use; `du`/`df` accounting of clones: unverified |

## Interview

- none: the scope is the leader's card (user instruction of 2026-12-06 15:14 KST); the open choices are in Decisions.

## Decisions

- D-1 첫 구현. 선택: (a) 새 워크트리에 지난 워크트리의 빌드 출력을 복제(`worktree-new --seed-build-from`) (b) 레인이 워크트리 하나를 계속 쓰며 카드마다 브랜치만 바꿈 (c) 둘 다. 권장 (a): 지금 규칙(카드마다 새 워크트리, 지난 카드는 FAIL 수정을 위해 그대로 둠)을 바꾸지 않아요. 단 우리 패키지는 수정 시각 때문에 다시 컴파일될 수 있어서 S0 측정이 먼저예요. (b)는 안 바뀐 파일의 수정 시각이 그대로라 Cargo의 freshness에 가장 잘 맞지만, 지난 카드가 리뷰·수정을 기다리는 동안 그 워크트리를 쓸 수 없어서 `CLAUDE.md`와 흐름 규칙을 바꾸는 별도 SPEC이 필요해요.
- D-2 sccache. 선택: (a) 0.20.0 이상으로 올리고(사용자가 설치) 슬롯 자식에게 `SCCACHE_BASEDIRS`를 줌 (b) 0.19.0 그대로 둠. 권장 (a), 단 S0 (4)에서 0.19.0의 우리 패키지·의존성 적중률이 낮다는 것을 먼저 확인한 뒤 사용자에게 설치를 부탁해요. 설치는 사용자의 선택(guarded)이고 이 SPEC은 설치하지 않아요.
- D-3 채택 기준(제안값, 측정값이 아니에요). 선택: (a) 복제로 첫 체크 빌드 시간 중앙값이 새 워크트리보다 25% 이상 줄 때만 채택 (b) 줄기만 하면 채택 (c) 다른 숫자. 권장 (a): 나아지지 않으면 되돌려요(리더 지시).
- D-4 빌드 폴더 공유. 선택: 거절 확정. 이유: Cargo가 폴더를 잠가요(소스 주석), 다른 소스 루트가 한 폴더에 섞여도 안전한지는 문서에 없어요.
- D-5 복제 원본(donor). 선택: (a) 레인이 명령줄로 고름 (b) 도구가 가장 최근 빌드 폴더를 자동으로 고름. 권장 (a): 원장이 레인의 지난 워크트리를 알려 주지 못하고, 자동 선택은 낡은 폴더를 고를 수 있어요. 레인 시작 안내에 한 줄 더하는 것은 나중에 별도로 해요.
- D-6 이동 대신 복제. 선택: 복제 확정. 이유: 이동하면 지난 카드의 READY의 체크 결과가 가리키는 로그가 사라져요.
- D-7 내용 기반 freshness(`build.fingerprint = "content"`). 선택: 지금은 쓰지 않음. 이유: 설치된 cargo 1.94.1에 없고 nightly 전용이에요. 안정화되고 설치 도구가 올라가면 이 SPEC을 다시 열어요(안정화 시점은 확인하지 못했어요).

## Result

S0 측정 (2026-12-06 16:15~17:22 KST, 기준 NeXT `53ac3baff2e4ac384ee7b4e752a3756895d0cc0b`, 설치된 moai 4.2649.86-dev, cargo 1.94.1, sccache 0.19.0). 빌드는 테스트 대상 5개(`build_commit_cli`, `repo_scans_table`, `heavy_slot_cli`, `worktree_cli`, `spec_cli`)를 `cargo test --locked --offline --no-run -v`로 한 번에 빌드한 것이고, 모두 heavy slot 안에서 한 번에 하나씩 돌렸어요. 로그는 이 워크트리의 `target/c816/logs/`, 스크립트는 `target/c816/m-build.sh`예요. 머신에 다른 레인의 부하가 같이 있어서(load 25~145) 절대값이 아니에요.

| 설정 | 1회 real / user (load) | 2회 | 3회 | real 중앙값 | user 중앙값 |
|---|---|---|---|---|---|
| 새 워크트리 첫 빌드 | 96.65 / 120.36 (125~145) | 85.59 / 145.96 (31) | 129.84 / 158.14 (50) | 96.65 | 145.96 |
| 복제로 시작한 첫 빌드 | 88.34 / 119.62 (34~37) | 72.77 / 104.19 (25~28) | 99.94 / 118.63 (56) | 88.34 | 118.63 |
| 같은 워크트리 두 번째 빌드 | 0.42 / 0.11 (1회만) | | | 0.42 | 0.11 |

- 복제 비용: `cp -c -pR`로 `target/debug`(745 MB, 파일 1004개)를 0.35~0.51초에 복제했고 디스크 여유는 거의 안 변했어요(세 번).
- 컴파일 단위(`-v` 로그): 새 워크트리 첫 빌드는 `rustc` 118번(레지스트리 110, 빌드 스크립트 19, 테스트 5). 복제로 시작한 빌드는 레지스트리 92개가 모두 `Fresh`이고 `rustc` 8번(우리 패키지와 그 빌드 스크립트, 테스트 5)이에요. 우리 패키지는 세 번 모두 `Dirty`: "`src/build_commit.rs` has changed"(1회), "`build.rs` has changed"(2회)처럼 새 워크트리 소스가 복사된 dep-info보다 새로워서예요(문서의 mtime 규칙과 같아요).
- sccache 0.19.0 (격리 서버, 전용 포트와 캐시 폴더, 로그 `s1-sccache-cold-*`, `s2-sccache-warm-*`): 빈 캐시 첫 빌드는 Rust 93건 미스, 캐시되지 않은 컴파일은 "crate-type (bin)" 20건, "crate-type" 5건, "crate-type (proc-macro)" 2건 등이에요(sccache 통계의 이유 이름 그대로이고, 어느 것이 빌드 스크립트나 테스트인지는 이름으로만 추정했어요). 다른 경로의 두 번째 워크트리는 Rust 93건 중 86건 적중(레지스트리 의존성 92개 중 86개 = 93.5%), 미스 7건은 `libsqlite3_sys`, `serde_core`, `clap`, `serde_json`, `rusqlite`, `serde`와 우리 패키지 `moai_cli`(0/1). 미스 이유(빌드 스크립트의 `OUT_DIR` 경로가 키에 들어가는 것)는 문서에서 읽은 설명과 맞지만 이 실행에서 확인하지는 않았어요. 두 빌드의 real은 90.37초와 90.51초로 같았어요. `/usr/bin/time`의 user는 sccache 서버가 돌린 컴파일을 세지 않아서(32.51, 30.89) 이 두 실행은 real로만 비교해요.
- 해석: 조사에서 "0.19.0은 워크트리가 다르면 적중하지 못한다"고 읽었는데 실측은 레지스트리 의존성의 93.5%가 적중해서 달랐어요. 문서에서 읽은 사실과 실측이 어긋났으므로 이 SPEC의 Research 표의 해당 행("0.19.0: reject for sharing")은 이 측정으로 대체돼요. sccache 0.20.0 이상은 설치되어 있지 않아서 `not_run`이에요(D-2에 따라 사용자 설치 뒤).
- D-3 판정: 복제로 시작한 첫 빌드 real 중앙값이 96.65초에서 88.34초로 8.6% 줄었어요(user 중앙값은 18.7%). 승인된 채택 기준 25%에 못 미쳐서 S1은 채택하지 않아요(되돌릴 코드가 없어요). 이유: 레지스트리 의존성은 복제 없이도 이미 sccache가 거의 다 적중하고(`heavy-slot-acquire` 아래 cargo가 자동으로 sccache를 쓴다는 것은 코드의 `sccache_on_path`와 그 테스트에서 읽은 것이고, 이 측정의 새 워크트리 빌드들은 스크립트로 돌려서 sccache 없이 쟀어요), 시간의 대부분은 우리 패키지 컴파일과 테스트 바이너리 링크이며 새 워크트리에서는 수정 시각 때문에 항상 다시 컴파일돼요. 실제 체크는 테스트 대상이 5개가 아니라 수십~수백 개라서 우리 패키지 쪽 비율은 더 커요.
- S2 (`SCCACHE_BASEDIRS`)는 시작하지 않았어요. 0.19.0도 의존성은 이미 93.5% 적중해서 0.20.0 이상이 줄일 수 있는 것은 미스 6개(빌드 스크립트 crate)뿐이고, 우리 패키지는 커밋 값(`MOAI_BUILD_COMMIT`)이 키에 들어가서 어느 버전이든 미스예요(문서 기준 추론이고 측정하지 않았어요). 사용자에게 업그레이드를 부탁할 근거가 이 측정에는 없어요.
- 남은 병목 후보(측정하지 않은 가설): 우리 패키지(`moai_cli`) 컴파일 시간, 빌드 정보 값을 라이브러리가 읽는 것(`build.rs`와 `src/build_commit.rs`가 dep-info보다 새로워지는 것), 테스트 바이너리 링크 시간. 이것들은 이 SPEC의 범위 밖이라 별도 카드 후보로 리더에게 알려요.
- 격리 sccache 서버(포트 4998)는 측정 뒤 `sccache --stop-server`로 멈췄어요. 측정용 워크트리 9개(`c816-m1`~`m8`, `c810-audit-sarah`)와 `target/c816/sccache-cache`는 남겨 뒀고 정리는 `worktree-gc-*` 또는 리더 몫이에요.
