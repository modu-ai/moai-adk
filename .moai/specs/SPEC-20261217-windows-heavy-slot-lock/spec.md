---
id: SPEC-20261217-windows-heavy-slot-lock
title: "Windows heavy-slot 잠금: 한 번에 한 실행"
status: draft
revision: 1
created: 2026-12-17
---

# Windows heavy-slot 잠금: 한 번에 한 실행

## Intent

GitHub #3264(moai 4.2651.0): CI가 아닌 Windows PC에서 원격 없는 저장소의 `moai card submit`이 선언한 검사를 시작하지 않고(`not run: the heavy slot was not obtained (exit 2)`), 리뷰 PASS 뒤의 `moai card land`도 `check_not_started: no heavy slot (exit 2)`로 거절돼요. 원인은 `src/heavy_slot.rs`의 `#[cfg(not(unix))]` 구현이 `hold`·`acquire`·`status`를 항상 실패로 두고 `hold_ordered`는 `GITHUB_ACTIONS=true`인 CI 러너만 잠금 없이 통과시킨 것(C-1016의 임시 답)이에요. 이 SPEC은 Windows에서 슬롯 폴더의 한 슬롯 파일을 표준 `File::try_lock`(Windows의 `LockFileEx`)으로 잠가 한 번에 한 실행만 돌게 하고, 슬롯을 쥔 부모의 자식 검사는 물려받게 하며, CI 러너 경로와 유닉스 동작은 그대로 둬요. 4.2651.1에 포함돼요(카드 본문의 사용자 지시 2026-12-17 11:07 KST).

## Docs

- Windows PC에서 `moai check affected`·`moai card submit`·`moai card land`가 슬롯을 얻어 검사를 돌려요. 슬롯 폴더에는 `slot-1` 하나만 있고 한 번에 한 실행만 잠가요; 다른 호출은 기다렸다가 그다음에 실행돼요(대기열 기록이나 실행 순서는 없어요).
- 슬롯을 쥔 부모(`card land`·`card submit`)가 부르는 자식 검사는 부모가 환경 변수 `MOAI_HEAVY_SLOT_FD`에 넘긴 슬롯 파일 경로로 물려받아 바로 실행해요(자식은 잠금을 걸지 않아요).
- `moai heavy-slot-status`가 JSON으로 답해요; 쥔 프로세스를 읽을 수 없으면 held 항목의 `holders`가 null이고 `holders_source`가 `unavailable`이에요(빈 목록이 아니라 "모른다"예요).

## Non-goals

- `card land --preflight`가 슬롯 부재를 미리 알리는 일 — `src/card/land`라 tier 2라 이 카드에 넣지 않아요.
- 유닉스 경로와 CI 러너(`GITHUB_ACTIONS=true`) 경로의 동작 변경 — 그대로예요.
- Windows에서의 부하·메모리·CPU 읽기와 CPU 대기 규칙 — 읽을 수 없는 값은 답변에 null로 나와요.
- `source-manifest.json` 갱신 — 레인 head에서 건드리지 않고 리더가 랜딩 조인에서 다시 만들어요.
- Windows 시간 제한과 프로세스 그룹 종료 — 이 플랫폼의 acquire는 명령의 종료 코드를 그대로 돌려요.

## Requirements

- REQ-1: When a caller on Windows that is not a CI runner asks for a slot, `moai heavy-slot` shall run it under the folder's one slot file `slot-1`, locked with the standard `File::try_lock`, waiting and retrying until the current holder ends when the file is already held.
- REQ-2 (REQ-1): IF opening the slot file fails for a reason other than another holder, THEN `moai heavy-slot` shall refuse with the reason named.
- REQ-3: When a caller's environment names a slot file of the same folder under `MOAI_HEAVY_SLOT_FD`, `moai heavy-slot` shall run it at once as an inherited slot, taking no second lock.
- REQ-4 (REQ-3): IF the named file is not this folder's `slot-1` or nobody holds it now, THEN `moai heavy-slot` shall run the caller as without the variable, under REQ-1.
- REQ-5: When the environment names a CI runner (`GITHUB_ACTIONS=true`), `hold_ordered` shall keep the card C-1016 seat — the caller runs with no slot and locks nothing · failure: none — a CI runner is a machine one job owns, so there is nothing to queue behind (card C-1016's premise).
- REQ-6: `heavy-slot-status` on Windows shall answer JSON in the Unix envelope, with a held slot's entry carrying `holders` null and `holders_source` `unavailable`, never an empty list.
- REQ-7: `heavy-slot-acquire` on Windows shall run COMMAND and return its exit code, or 127 when the command cannot start.
- REQ-8: The build-slots document shall describe this platform's slot as one run at a time, with no queue records and no run order, and the `flock is unavailable` wording gone from `src/heavy_slot.rs`.

## Acceptance

- AC-1 (REQ-1, REQ-2): 첫 실행이 슬롯을 쥔 동안 둘째 호출은 기다렸다 그 뒤 실행돼요 · verify: `cargo test --locked --offline --lib -- heavy_slot::windows_tests::` (Windows에서 실행; 유닉스 카드 체크에서는 이 필터가 고르는 테스트가 없어요)
- AC-2 (REQ-3, REQ-4): 슬롯을 쥔 부모의 자식은 물려받아 바로 실행돼요 · verify: `cargo test --locked --offline --lib -- heavy_slot::windows_tests::`
- AC-3 (REQ-6): status가 JSON으로 답하고 holders는 null·unavailable이에요 · verify: `cargo test --locked --offline --lib -- heavy_slot::windows_tests::`
- AC-4 (REQ-5): CI 러너 자리와 유닉스 경로는 그대로예요 · verify: `moai check affected --card <base>..<head>` (유닉스 다리; in-file 유닉스 테스트 포함)
- AC-5 (REQ-7): acquire가 명령의 종료 코드를 그대로 돌려요 · verify: `cargo test --locked --offline --lib -- heavy_slot::windows_tests::`
- AC-6 (REQ-1, REQ-3): Windows PC의 `card submit`과 `card land`가 슬롯 부재로 거절하지 않아요 · verify: `cargo check --locked --offline --target x86_64-pc-windows-msvc --lib` (컴파일 확인; 처음 실행은 GitHub 랜딩 게이트 Windows 다리 — READY에 not_run으로 남겨요)
- AC-7 (REQ-8): 문서 문장이 Windows 동작대로 바뀌고 잠금 불가 문구는 없어져요 · verify: `grep -q 'one run at a time' skills/moai/references/internal/build-slots.md && ! grep -q 'flock is unavailable' src/heavy_slot.rs`

## Scope

- write: `.moai/specs/SPEC-20261217-windows-heavy-slot-lock/spec.md`, `src/heavy_slot.rs`(`#[cfg(not(unix))]` 영역과 `#[cfg(windows)]` 테스트), `skills/moai/references/internal/build-slots.md`
- read-only: `src/check_fast.rs`, `src/check_affected.rs`, `src/card/land/batch.rs`, `src/main.rs`, `src/card/ci_check.rs`
- forbidden: `src/card/land*` 변경(preflight 제외 — non-goals), `tools/repo_scans.json`에 나열된 `source-manifest.json`, `.github/`, 유닉스 경로의 동작 변경

## Plan

1. `src/heavy_slot.rs`의 `#[cfg(not(unix))]` 영역 교체: `slot-1` 하나를 `File::try_lock`으로 잠그고, 환경으로 물려받기(잠금 없이), 잠긴 동안 재시도 대기, `status` JSON, `acquire` 실행 — CI 러너 자리와 `ci_runner_in`은 그대로.
2. 같은 파일에 `#[cfg(windows)]` 테스트 세 개(기다렸다 실행·물려받기·status JSON) — 이 Mac에서는 돌지 않고 GitHub 랜딩 게이트 Windows 다리가 처음 돌려요.
3. `skills/moai/references/internal/build-slots.md`의 Unix only 문장을 Windows 동작(한 번에 한 실행, 대기열 기록·실행 순서 없음)으로 바꿔요.
4. `cargo check --locked --offline --target x86_64-pc-windows-msvc`(되면)와 유닉스 카드 검사로 READY.

## Risks

- Windows 잠금의 실제 동작은 이 Mac에서 돌지 않아요 — 첫 실행 검증은 GitHub 랜딩 게이트 Windows 다리예요. 표준 `File::try_lock`이 도구 모음 1.94.1의 Windows에서 `LockFileEx`로 작동한다는 것은 유닉스 쪽이 이미 같은 표준 API를 쓰는 선례가 근거예요.
- 자식이 슬롯을 다시 잠그면 교착이에요 — 상속 경로는 잠금 없이 "누군가 쥐고 있는지"만 답하고, REQ-4의 아니면 큐 대신 REQ-1의 대기로 흘러가요.
- 대기는 무한 재시도예요 — 보유자가 끝나면(프로세스가 끝나면 Windows는 핸들을 정리해 잠금이 풀려요) 다음 try-lock이 성공해요.
- 유닉스 테스트의 회귀 — not(unix) 영역만 만지고 유닉스 cfg는 그대로 두므로 카드 검사(유닉스 다리)가 즉시 보여요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | **기록.** Windows는 슬롯 하나(한 번에 한 실행), 환경 상속(잠금 없음), CI 자리 유지, status의 holders는 null·unavailable | 카드 본문의 설계와 사용자 지시 2026-12-17 11:07 KST(4.2651.1 포함) | 설계를 되돌리는 건 새 카드로 |
| D-2 | **제안, 기본안 A.** A: Windows acquire는 시간 제한 없이 명령 종료 코드를 돌려요(`--short` 상한은 이 플랫폼에서 미적용). B: 자식 폴링으로 시간 제한을 흉내 — 이 카드 범위 밖 | 카드 본문 "가장 작은 변경" | B로 확장하는 카드 |

## Interview

- none: D-1은 카드 본문의 사용자 지시 그대로이고 D-2의 기본안은 가장 작은 변경이에요.

## Result

구현은 `src/heavy_slot.rs`의 `#[cfg(not(unix))]` 영역과 `#[cfg(all(windows, test))] mod windows_tests`, 그리고 `skills/moai/references/internal/build-slots.md`의 한 문장이에요.

- REQ-1, REQ-2: `try_take`가 슬롯 폴더의 `slot-1`을 만들거나 열어(자르지 않아요) 표준 `File::try_lock`으로 잠가요. 다른 보유자가 있으면 `hold_ordered`가 200 ms마다 다시 시도하고, 처음 한 번 "waits for the only slot" 줄을 남겨요. 파일을 열 수 없으면 이유를 적고 `REFUSED`로 거절해요.
- REQ-3, REQ-4: `inherited`가 환경 `MOAI_HEAVY_SLOT_FD`의 경로가 이 폴더의 `slot-1`이고 지금 누가 쥐고 있을 때만 잠금 없이 물려받아요. 아니면 REQ-1의 대기로 흘러가요.
- REQ-5: CI 러너(`GITHUB_ACTIONS=true`) 자리는 C-1016 그대로예요. 유닉스 코드는 건드리지 않았어요.
- REQ-6: `status`가 유닉스와 같은 JSON 봉투로 답하고, 쥔 슬롯 항목은 `holders` null과 `holders_source` `unavailable`이에요.
- REQ-7: `acquire`가 명령의 종료 코드를 돌려주고, 시작하지 못하면 127이에요. 시간 제한은 이 플랫폼에서 적용하지 않아요(D-2 기본안 A).
- REQ-8: build-slots 문서에 "one run at a time" 문장이 들어갔고 소스에 "flock is unavailable" 문구는 없어요.

검증 상태(이 Mac에서 관찰한 것만):

- Windows 타깃 컴파일: `cargo check --locked --offline --target x86_64-pc-windows-msvc --lib --tests`(표준 대체 `CC`/`AR` 스크립트)가 오류·경고 없이 `Finished`예요.
- Windows 테스트(`windows_tests` 넷)는 이 Mac에서 돌지 않았어요. 첫 실행은 GitHub 랜딩 게이트의 Windows 다리이고, 그 전까지 AC-1·AC-2·AC-3·AC-5의 실행 결과와 AC-6의 실제 `card submit`·`card land` 동작은 `not_run`이에요.
- 유닉스 쪽 회귀는 READY의 카드 검사 수신증이 보여요.
