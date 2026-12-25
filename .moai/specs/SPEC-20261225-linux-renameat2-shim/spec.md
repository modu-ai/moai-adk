---
id: SPEC-20261225-linux-renameat2-shim
title: "배포하는 Linux 바이너리의 renameat2 대체 함수를 고치고, 릴리스 빌드가 그 바이너리로 홈 옮기기를 실제로 확인해요"
status: approved
revision: 1
created: 2026-12-25
branch: spec/linux-renameat2-shim-20261225
approval: {by: user, at: 2026-12-25, basis: "사용자 승인 2026-12-25: SPEC-20261225-linux-renameat2-shim 개정 1 그대로, 리더 채팅 AskUserQuestion 승인 (Recommended), 4.2652.1 패치에 포함", digest: "sha256:59afc5a54ef8ebce64964c8e27a62d821388bd8fcac5ea34b0c5124ca2e0ef4c"}
---

# 배포된 Linux 바이너리가 `update --confirm-home`에서 죽지 않게 해요

## Intent

GitHub #3279의 문제예요. 공개된 Linux 바이너리(4.2651.1 ~ 4.2652.0, 제보 기준)에서 `moai update --confirm-home`이 SIGTRAP(종료 코드 133)으로 죽어요.

원인은 `.github/workflows/release-build.yml`의 `renameat2` 대체 함수예요. 어셈블리가 `mov $316, %rax`와 `syscall` 두 명령뿐이라 세 가지가 빠져 있어요.

- `ret`가 없어서 호출한 곳으로 돌아오지 못해요.
- 네 번째 인자를 `%rcx`에서 `%r10`으로 옮기지 않아요. `ret`만 더하면 새 경로가 잘못 전달돼요.
- 실패를 `-1`과 `errno`로 바꾸지 않아요. 호출하는 쪽은 `errno`로 "이미 있음"과 "지원 안 함"을 가려요.

대체 함수를 glibc의 `syscall()`을 부르는 C 함수로 바꾸고, 릴리스 빌드가 배포할 바이너리를 임시 HOME에서 실제로 돌려 확인하게 해요. 지금의 릴리스 확인은 `moai --version`만 실행해서 이 문제를 놓쳤어요.

`.github/`를 바꾸는 일이라 tier 2예요.

## Non-goals

- `src/**`의 옮기기·되돌리기 코드 변경. 이번에는 제품 코드를 바꾸지 않아요.
- macOS와 Windows 빌드 단계의 변경.
- zig, cargo-zigbuild 버전과 glibc 2.17 기준선의 변경.
- `heavy_slot`의 순서 올리기를 릴리스 빌드에서 따로 실행하는 일. 같은 대체 함수를 쓰고, REQ-3의 직접 호출로만 확인해요.
- GitHub 이슈의 댓글과 닫기.

## Docs

NeXT `57f70accf7`에서 읽고 이 Mac에서 실행한 것(2026-12-25)이에요.

- `release-build.yml`의 `cargo-zigbuild (pinned)` 단계가 대체 함수를 만들어 `RUSTFLAGS=-Clink-arg=<obj>`로 넣어요. `tests/card/release_glibc_baseline.rs`에 같은 어셈블리의 사본이 있고, 정적 테스트가 `mov $316, %rax` 글자를 고정해요.
- 로컬 zig 0.15.2로 `x86_64-linux-gnu.2.17`에 컴파일해 `objdump`로 읽었어요(CI는 zig 0.17.0). 지금 함수는 `movq`, `syscall`뿐이에요. 바꿀 함수는 인자를 옮긴 뒤 `syscall`로 넘어가고, 정의되지 않은 심볼은 `syscall` 하나라 자기 자신을 다시 부르지 않아요.
- 호출하는 곳은 `src/move_journal.rs`의 `rename_noreplace`와 `src/heavy_slot.rs`의 `rename_without_replacing` 두 곳이에요.
- `move_journal`은 옮기기 전에 대상 이름이 있는지 먼저 확인하고, 같은 이름의 기록 파일이 있으면 읽으려 해요. 그래서 배포 바이너리의 평소 흐름은 "대상이 이미 있음"으로 `renameat2`를 부르지 않아요. `errno` 변환은 함수를 직접 불러야 확인돼요.
- 사용 중 확인은 Linux에서 `/proc`를 읽어서 CentOS 7 컨테이너에 `lsof`가 없어도 돼요(코드 읽기, 실행은 안 함).
- 버전 폴더에 바이너리만 있으면 `self_package`가 묶음을 풀어요. 그래서 임시 HOME에는 바이너리 하나만 복사하면 돼요(코드 읽기).
- `release-build.yml`의 job 목록과 `build-set`의 `needs`는 `tests/card/`의 다른 테스트가 고정해요.
- 제보의 SIGTRAP 자체는 이 Mac에서 재현하지 않았어요(Linux 실행 not_run). Docker는 쓰지 않아요.

## Requirements

- REQ-1: The Linux release build shall define `renameat2` as a C function that returns `syscall(316, olddirfd, oldpath, newdirfd, newpath, flags)`, compiled for `x86_64-linux-gnu.2.17` with optimization and without sanitizer instrumentation.
- REQ-2: IF the compiled object has an undefined symbol other than `syscall`, THEN the build shall fail.
- REQ-3: The release build shall call the same object directly from a small program and require 0 for a free destination, -1 with `EEXIST` for an existing destination with both files unchanged, and -1 with `ENOENT` for a missing source.
- REQ-4: The release build shall run the built binary in a throwaway HOME through `update`, `update --confirm-home` and `home-retire-revert`, and require exit 0, `home_result.state: applied`, and a file list and content checksums after the revert equal to those of the start, leaving out `.moai-go-retired` and `.moai/versions`.
- REQ-5: IF a retired entry's old place is occupied before the revert, THEN the release build shall require the occupying file unchanged and that item reported as a conflict with `destination_exists`.
- REQ-6: The release build shall run `update --confirm-home` on a HOME that already holds the leftovers of an interrupted run (an empty stamp folder, its manifest, its `.json.tmp`) and require it to end as REQ-4 does.
- REQ-7: The release build shall run the checks of REQ-3 to REQ-6 both on ubuntu-24.04 and in the digest-pinned CentOS 7 container, and fail on a failure of any of them.
- REQ-8: The glibc ceiling step and the macOS and Windows build steps shall stay as they are. · failure: none — the ceiling step and the job rule tests fail otherwise.

## Acceptance

- AC-1 (REQ-1, REQ-4): 수정한 head의 rehearsal에서 배포 바이너리가 `update --confirm-home`을 종료 코드 0, `applied`로 끝내요. 수정 전 함수로 빌드한 커밋의 rehearsal은 같은 단계에서 실패해요 · verify: `moai card ci-check <card> --generation <g> --rehearsal` 두 번, 각 run의 로그
- AC-2 (REQ-4): 되돌린 뒤 파일 목록과 체크섬이 처음과 같아요 · verify: 같은 단계의 로그
- AC-3 (REQ-3, REQ-5): 같은 이름이 있으면 덮어쓰지 않아요. 바이너리 수준에서는 되돌리기가 `destination_exists`로 멈추고, 함수 수준에서는 `EEXIST`를 돌려줘요 · verify: 같은 단계의 로그
- AC-4 (REQ-6): 중단이 남긴 HOME에서 다시 실행해 끝까지 옮겨요 · verify: 같은 단계의 로그
- AC-5 (REQ-7): AC-1 ~ AC-4의 확인이 ubuntu-24.04와 CentOS 7 컨테이너 두 곳에서 돌고, 하나라도 실패하면 빌드가 실패해요 · verify: 두 rehearsal의 job 결과
- AC-6 (REQ-2, REQ-8): glibc 요구 최댓값이 2.17 이하이고, macOS와 Windows 빌드 단계의 diff가 없어요 · verify: `glibc ceiling` job과 `git diff`
- 테스트: `tests/card/release_glibc_baseline.rs`의 정적 테스트가 새 함수와 새 단계를 고정해요 · verify: `moai card ci-check <card> --generation <g>`

## Scope

- write: `.github/workflows/release-build.yml`, `tests/card/release_glibc_baseline.rs`, 이 SPEC의 Result
- read-only: `src/**`, `tests/card/release_branch_version.rs`, `tests/card/release_ci_v4.rs`, `tests/card/release_rehearsal_workflow.rs`, `.github/workflows/release.yml`, `.github/workflows/release-rehearsal.yml`
- forbidden: `src/**`의 변경, `CLAUDE.md`, `.moai/project.yaml`

## Plan

1. 커밋 A(함수는 그대로): `baseline-container` job에 REQ-3 ~ REQ-6의 확인을 두 환경으로 더해요. 새 job은 만들지 않아요. 이 커밋에만 임시 단계를 하나 둬요. 공개된 4.2652.0 Linux 바이너리를 러너에서 받아 체크섬을 확인하고, 임시 HOME에서 `update --confirm-home`의 종료 코드와 남은 파일을 로그에 남겨요. rehearsal은 실패해야 해요.
2. 커밋 B: 함수를 바꾸고 임시 단계를 지우고 테스트의 사본과 고정 글자를 고쳐요. rehearsal은 통과해야 해요. READY의 `rehearsal:` 줄은 이 실행이에요.

## Risks

- **CI의 zig 0.17.0은 로컬에서 본 0.15.2와 달라요.** REQ-2가 CI에서 객체를 다시 검사해요.
- **rehearsal을 두 번 돌려요.** 세 OS의 전체 확인이 두 번이라 러너 시간이 들어요.
- **CentOS 7에는 도구가 적어요.** 확인 단계는 bash, coreutils, grep, sed, find만 써요.
- **공개 바이너리를 받지 못하면** 4.2652.0의 관찰은 not_run으로 적어요. 수정 전 커밋의 실패는 그대로 근거예요.

## Interview

- Q1: #3279를 4.2652.1 패치에 넣을까요? → A: 넣어요(사용자, 2026-12-25 14:20 KST 리더 채팅, 리더 전달).
- Q2: 이 SPEC의 개정 1을 승인할까요? → A: (대기)

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 어셈블리를 고치지 않고 glibc `syscall()`을 부르는 C 함수로 바꿔요. 열려 있음: `ret`, `%r10`, `errno`를 어셈블리에 더하기. | 호출 규약과 `errno`를 컴파일러와 glibc가 맞춰요. | REQ-1을 바꿔요. |
| D-2 | 확인은 기존 `baseline-container` job의 단계로 넣어요. 열려 있음: 새 job. | 새 job은 job 목록을 고정한 테스트 셋을 함께 고쳐야 해요. | Plan을 바꾸고 범위를 넓혀요. |
| D-3 | 확인 스크립트와 C 코드는 워크플로 안에 둬요. 열려 있음: `.github/scripts/`의 새 파일. | 카드의 범위 두 파일 안에서 끝나요. | 범위에 파일을 더해요. |
| D-4 | 수정 전 실패는 커밋 A의 rehearsal로 남기고, 공개 바이너리를 받는 단계는 영구로 두지 않아요. 열려 있음: 릴리스마다 4.2652.0 받기. | 릴리스가 옛 자산에 묶이지 않아요. | 임시 단계를 남겨요. |
| D-5 | AC-4의 "중단이 남긴 HOME"은 같은 모양을 손으로 만들어요. 모양은 커밋 A의 4.2652.0 로그로 확인해요. 열려 있음: 릴리스마다 4.2652.0으로 직접 만들기. | 수정 뒤 rehearsal에는 4.2652.0이 만든 HOME이 그대로 들어가지 않아요. 옮기는 도중의 멈춤이 아니라 첫 기록 파일에서의 멈춤이라 남는 것이 세 가지예요. | 임시 단계를 남겨요. |

## Result

- AC-1: met — 수정한 head `4ef491986a00`의 rehearsal run 51740299213에서 `update --confirm-home`이 exit 0, `applied`예요(러너와 CentOS 7 컨테이너). 함수를 바꾸기 전 커밋 `e8a5cf666a04`의 run 51735007737은 같은 명령에서 exit 133(Trace/breakpoint trap)이에요.
- AC-2: met — 같은 run의 `REQ-4 ok` 줄. 되돌린 뒤 파일 목록과 sha256이 처음과 같아요(두 환경).
- AC-3: met — 같은 run의 `REQ-5 ok`(점유 파일 그대로, `destination_exists` 충돌)와 `REQ-3 ok`(직접 호출이 `0`, `EEXIST`, `ENOENT`).
- AC-4: met — 같은 run의 `REQ-6 ok`. 커밋 A의 중단에서 남은 것은 빈 시각 폴더, `retire-manifest-*.json`, `move-journal-*.json.tmp`로 GitHub #3279의 제보와 같아요.
- AC-5: met — 두 환경에서 REQ-3 ~ REQ-6이 돌았어요. 커밋 A는 두 곳 모두 실패해 job이 실패했어요(`runner 1, container 1`). 한 곳만 실패하는 경우는 실행해 보지 않았고, 단계의 판정식과 정적 테스트가 고정해요.
- AC-6: met — `glibc ceiling` job의 최댓값은 `GLIBC_2.17`이에요. `Build` 단계의 diff는 없어요.

구현에서 Plan·Docs와 달라진 것이에요. Requirements와 Acceptance는 그대로예요.

- **4.2652.0을 받는 임시 단계는 두지 않았어요.** 빌드 set의 스크립트는 `curl`을 쓸 수 없어요(`tests/card/release_branch_version.rs`, 읽기 전용 범위). 4.2652.0의 관찰은 not_run이에요. 그 릴리스(`fe422aa9e0`)와 기준 `57f70accf7`은 `release-build.yml`, `src/move_journal.rs`, `src/heavy_slot.rs`가 같아서 커밋 A의 빌드를 수정 전 근거로 써요.
- **빈 HOME의 첫 `update`로 묶음을 풀어요.** 바이너리만 복사한 HOME에 Go 항목이 먼저 있으면 `update`가 묶음을 풀지 못하고 거절해요(이 Mac에서 확인). Docs의 "바이너리 하나만 복사하면 된다"는 Go 항목을 만들기 전에 한 번 실행할 때만 맞아요.
- **확인 프로그램은 바이너리 artifact에 함께 담아요.** Linux 빌드가 같은 객체로 링크한 `renameat2-check`를 올려요. macOS와 Windows의 artifact에는 그 파일이 없고, 어느 배포 묶음에도 들어가지 않아요.
