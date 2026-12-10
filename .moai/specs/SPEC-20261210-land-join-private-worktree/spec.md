---
id: SPEC-20261210-land-join-private-worktree
title: "조인 검사의 private 작업장을 기본 체크아웃 밖으로 — 자기 의존성 설치와 실패 폴더 경로 안내"
status: approved
revision: 1
created: 2026-12-10
branch: spec/land-join-private-worktree-20261210
approval: {by: user, at: 2026-12-10, basis: "승인 대상은 조인 검사 작업장의 기본 체크아웃 밖 이전(시스템 temp 하위 실행별 폴더), 조인 트리 락파일별 자기 의존성 설치, check_failed 거절의 -failed 폴더 경로 이름 짓기, 바뀐 작업장 정리의 dangerous-path throwaway 실행 — 결정 D-1~D-4 전부 기본값이에요. 사용자 위임 결정 131 절차로 리더가 head f36a9a410f03e895ec3aa62e4782556424c95213의 approval_digest를 moai spec show로 직접 읽고 승인했어요(카드 노트 USER-DECISION 14144). digest는 이 head에서 moai spec show로 다시 읽은 approval_digest이며 리더가 읽은 값과 같아요.", digest: "sha256:2865939b7e1bbe5ecbb045d7a357303a076352e3a86ba68ac901a2f40c174cc0"}
---

# 조인 검사의 private 작업장을 기본 체크아웃 밖으로 — 자기 의존성 설치와 실패 폴더 경로 안내

## Intent

`moai card land`의 stale_base 조인과 `moai card land-batch`는 조인의 넓은 검사를 private 작업트리에서 돌리는데, 그 작업트리를 기본 체크아웃 안 `<project>/target/land-batch/<join12>-<n>`에 만들어요(src/card/land/batch.rs:809, place() :761-778). 검사는 `current_dir(&work)`나 `run_timed(&work, …)`로 도니(batch.rs:833, :851) node·bun 계열의 모듈 해석이 앱 폴더에서 위로 올라가 작업트리 루트를 지나 기본 체크아웃의 `node_modules`에 닿아요. 실측(mo.ai.kr, release run 48398445067의 `moai card land C-324 --head a5cfb99e…`가 check_failed로 거절): 스택이 `../../../../../node_modules/.bun/vite…`로 다섯 단계 위였고, 기본 체크아웃은 통합 가지보다 오래된 main이라 의존성이 옛 것 — vite가 워크스페이스 24개 패키지의 tsconfig.json을 못 읽는 TSCONFIG_ERROR로 실패했어요(로그 `target/land-batch/375de232726c-1-failed/03-check_test.log`). 같은 조인 트리를 `.claude/worktrees` 아래 워크트리에서 `bun install` 뒤 돌리면 PASS였어요. 그래서 작업장을 기본 체크아웃 밖으로 옮기고(D-1), 검사 전에 조인 트리 자기 의존성을 작업장 루트에 설치하며(D-2), 실패 거절이 `-failed` 상세 폴더 경로를 함께 이름 짓게 합니다(D-3).

## Docs

`card land`·`card land-batch`·(같은 작업장을 쓰는) `card land-sync`의 조인 검사를 만지는 사람이 읽는 변화예요.

- 조인 검사의 private 작업트리는 실행(배치 또는 조인 하나)마다 시스템 temp 하위의 폴더에 만들어져요. 기본 체크아웃 안 어디에도 검사 트리가 생기지 않아요. git worktree 등록(`landcore::worktree::add_detached`)과 이동(`move_detached`)·제거(`remove`·`prune`)는 오늘 코드 그대로예요.
- 조인 트리 루트에 JS 패키지 매니저 락파일이 있으면 검사 전에 그 매니저로 작업장 루트에 의존성을 설치해요. node·bun은 위로 올라가며 처음 만나는 `node_modules`에서 멈추므로 설치된 작업장 루트가 해석의 끝이 돼요. 락파일이 없는 트리(Rust만 있는 프로젝트)는 설치 단계가 없어요.
- 실행 로그(`<join12>-<n>.log`), 슬롯 로그(`<join12>-slot.log`), 실패 상세 폴더(`<join12>-<n>-failed`)는 오늘처럼 `<project>/target/land-batch/`에 있어요. 조작자가 실패를 보는 곳이 바뀌지 않아요. 밖 작업장에서 옮길 때 rename이 장치를 넘으면(리눅스 tmpfs의 EXDEV) 복사+삭제로 물려요(src/apply.rs:149의 `cross_device` 선례).
- 검사 실패 거절 문구가 로그 파일 줄에 더해 `-failed` 폴더 경로를 함께 이름 지어요. 오늘은 `<join12>-<n>.log` 한 줄만 가리켜 TSCONFIG_ERROR 같은 상세가 든 폴더를 조작자가 추측해야 했어요.

개념: 검사가 보는 트리는 조인 트리 하나여야 하고, 위로 올라가는 해석의 끝은 그 트리의 자기 의존성이어야 해요.

## Non-goals

- `card land-sync`의 거절 문구(src/card/land/sync.rs:484)는 오늘 모양 그대로예요. 카드 쓰기 범위 밖이라 이 SPEC이 만지지 않아요(같은 모양 줄을 원하면 별도 카드). 작업장 위치 혜택은 land-sync도 `run_check`로 함께 받아요(batch.rs:888-901).
- 실제 bun·npm 설치의 재현이나 mo.ai.kr 프로젝트의 의존성 수정은 이 SPEC 밖이에요. 픽스처는 해석 규칙(위로 올라가 처음 만나는 node_modules에서 멈춤)을 프루브로 못박아요.
- node·bun 해석 규칙 자체와 `NODE_PATH` 계열 환경 변경은 없어요(D-2c 기각).
- heavy slot 규칙(배치 앞자리, 배치당 하나, `SLOT_FD` 상속), 배치의 반쪽 나누기·suspect·`MAX_TIP_MOVES`·preflight는 그대로예요.
- `landcore::worktree`의 함수와 동작은 그대로예요(읽기 전용).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a `card land` stale-base join or a `card land-batch` run places the private worktree its wide check runs in, it shall create that worktree outside the primary checkout, in a per-run folder under the system temporary directory, so no path the check resolves through upward traversal sits inside the primary checkout.
- REQ-2 (REQ-1): IF the outside workshop folder cannot be created, THEN the run shall be refused as `check_not_started` with the reason, and nothing is landed and no head is marked checked.
- REQ-3: The run log file, the heavy-slot log and the kept failed-detail folder of a failed run shall stay under `<project>/target/land-batch/` with today's names (`<join12>-<n>.log`, `<join12>-slot.log`, `<join12>-<n>-failed`).
- REQ-4 (REQ-3): IF moving the failed-detail folder out of the outside workshop is refused as a cross-device rename (EXDEV), THEN it shall be copied into place and deleted from the workshop, and a failed copy or delete is reported in the answer's `logs_note` as today.
- REQ-5: When the join tree holds a package-manager lockfile at its root, the run shall install the join tree's dependencies at the workshop root before the check, with the tool the lockfile names (`bun.lock`/`bun.lockb` → `bun install --frozen-lockfile`, `package-lock.json` → `npm ci`, `pnpm-lock.yaml` → `pnpm install --frozen-lockfile`, `yarn.lock` → `yarn install --immutable`). · failure: none — a tree with no lockfile at its root (a Rust-only project) gets no install step, exactly as today.
- REQ-6 (REQ-5): IF the install tool is missing from PATH or the install exits non-zero, THEN the run shall be refused as `check_not_started` naming the tool and the error, with nothing landed.
- REQ-7 (REQ-5): The workshop's dependencies shall be installed once per placement — again only when the workshop is newly created or replaced — and a workshop that only moves to the next join reuses them.
- REQ-8: When a check fails and its log folder was kept, the refusal text and the answer's run record shall name the kept failed-detail folder path (`<join12>-<n>-failed`) in addition to the log file line. · failure: none — a run that left no log folder keeps today's log-only line, and the existing `logs_note` explains why.
- REQ-9: When a run ends, the cleanup shall delete only the workshop folder it created — its build outputs, plain folders and links included — and nothing outside it. · failure: none — the workshop is the run's own creation and its removal already runs on every exit path (finish and drop).
- REQ-10: The `card land` stale-base join flow (judge-before-check order, the join landing, the runs record) and the `card land-batch` loop (judge-before-check, half-cut, suspect drop, `MAX_TIP_MOVES`, the heavy slot's front place and `SLOT_FD` inheritance) shall keep their present behavior; this SPEC changes only the workshop location, the workshop's dependency install, and the text a failed check names. · failure: none — none of those paths is edited except the workshop base and the refusal strings.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4): 배치와 stale_base 조인의 private 작업트리가 시스템 temp 하위 실행 폴더에 만들어지고(`<project>/target/land-batch/` 아래 아님), 실행·슬롯 로그와 `-failed` 폴더는 `<project>/target/land-batch/`에 남으며, 다른 볼륨일 때 복사+삭제가 일어난다 · verify: `cargo nextest run --locked --offline --test card -E 'test(land_join_place_cli::workshop_)'`
- AC-2 (REQ-5, REQ-6, REQ-7): node 계열 픽스처(위로 올라가는 해석 프루브)에서 조인 검사가 작업장의 자기 의존성으로 통과하고 기본 체크아웃의 옛 의존성만 닿으면 실패하는 쌍이 고정된다. 락파일 없는 트리는 설치 없이 통과하고, 설치 도구가 없거나 실패하면 `check_not_started`로 거절된다. skip·게이트 완화 없음 · verify: `cargo nextest run --locked --offline --test card -E 'test(land_join_place_cli::resolution_) or test(land_join_place_cli::install_)'`
- AC-3 (REQ-8): 검사 실패 거절 문구와 실행 기록이 로그 파일 줄에 더해 `-failed` 폴더 경로를 이름 짓는다 · verify: `cargo nextest run --locked --offline --test card -E 'test(land_join_place_cli::refusal_)'`
- AC-4 (REQ-9): 정리 코드가 throwaway 작업장(일반 폴더, 링크, 빌드 결과물 포함)을 실제로 지우고 밖은 무변경이다(dangerous path — READY가 이 실행을 인용한다) · verify: `cargo nextest run --locked --offline --test card -E 'test(land_join_place_cli::cleanup_)'`
- AC-5 (REQ-10): 오늘의 land 검사들이 그대로 통과한다 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land)'`
- AC-6 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5, REQ-6, REQ-7, REQ-8, REQ-9, REQ-10): READY의 넓은 검사가 그린이다 · verify: `moai check affected --card <base>..<head>` (bare로 한 번)

## Scope

- write: `src/card/land/batch.rs` (workshop base 분리, 설치 단계, keep_logs의 복사+삭제, batch 거절 문구와 실행 기록)
- write: `src/card/land.rs` (stale_base 조인 거절 문구와 실행 기록이 `-failed` 폴더를 이름 짓기, :776, :806-811)
- write: `tests/card/land_join_place_cli.rs` (새 파일, 이 SPEC의 모든 테스트; card 영역 크레이트의 모듈이라 `use crate::common;`로 공용 도우미를 재사용해요 — 처음엔 `tests/land_join_place_cli.rs`로 썼다가 카드 검사의 test_tables 단계가 card 영역 규칙으로 되돌려 옮겼어요)
- write: `tests/card/main.rs` (`mod land_join_place_cli;` 한 줄)
- write: `tests/card/card_land_batch_cli.rs`, `tests/card/card_land_sync_cli.rs`, `tests/card/card_land_boundary_cli.rs`, `tests/fixtures/land_boundary/land_git_calls.txt`, `tests/fixtures/land_boundary/land_batch_git_calls.txt`, `tests/fixtures/land_boundary/land_sync_git_calls.txt` (옛 작업장 경로를 못박던 핀·하니스·골든을 새 위치로 갱신 — 단언 의도는 그대로, AC-5)
- write: `.moai/specs/SPEC-20261210-land-join-private-worktree/**`
- read-only: `src/landcore/worktree.rs` (add_detached·move_detached·remove·prune 그대로), `src/card/land/sync.rs` (문구 오늘 모양), `src/check_affected.rs`, `src/apply.rs` (cross_device 선례), `tests/common/**`
- forbidden: `src/card/land/sync.rs` 수정(카드 쓰기 범위 밖), `src/landcore/**` 수정, 위에 적은 것 말고 `tests/card/**`의 다른 파일 수정(다른 레인이 쥔 파일), 원격 설정 그 무엇이든, Docker

## Plan

1. (읽었어요, 2026-12-10, head 341e4a3e1f) 오늘 모양: `Checker::run`이 `base = project/target/land-batch`를 만들고(batch.rs:809-811), `place`가 `base/<join12>-<n>`에 detached 워크트리를 만들고 다음 조인에서 `move_detached`로 옮기며(batch.rs:761-778), 검사가 그 안에서 돌아요(:833, :851). `keep_logs`가 실패 뒤 `work/target/check-affected-<join12>`를 `base/<join12>-<n>-failed`로 rename하고(914-938), `release`가 워크트리를 remove+prune해요(785-796). `card land`의 stale_base 조인은 `batch::run_check`로 같은 길을 쓰고(src/card/land.rs:772-773) 거절이 로그 줄만 이름 짓는(:776) 반면 `Run`은 이미 `logs` 폴더를 들고 있어요(batch.rs:874-884). 감사 복제는 이미 밖 두는 선례예요(src/audit_delta.rs:574의 `tempdir_in`, src/audit.rs:608). `tempfile`은 의존성에 있어요(Cargo.toml:49).
2. 첫 슬라이스(테스트 먼저): `tests/land_join_place_cli.rs`에 AC-1·AC-2의 테스트를 빨갛게 세워요. 픽스처는 throwaway 저장소(기본 체크아웃 역) 루트에 옛 `node_modules/옛-표식`을 두고, 조인 커밋에 앱 폴더와 락파일을 넣고, 검사 프로그램(batch의 `check_cmd` 환경 경로)으로 위로 올라가 처음 만나는 `node_modules`의 표식을 읽는 셸 프루브를 써요 — 옛 표식이면 exit 3, 새 표식이면 exit 0. 실제 bun·네트워크 설치는 부르지 않아요(설치 단계는 프루브가 `node_modules/새-표식`을 만드는 스텁으로 대체하고, 설치 명령은 `check_cmd`와 같은 규칙으로 테스트가 환경으로 바꿀 수 있게 해요 — 명령 줄 깃발 없음). skip과 `#[ignore]`는 없어요.
3. 작업장 분리(D-1a): batch.rs에서 워크트리 부모와 로그 폴더를 나눠요 — 워크트리는 시스템 temp 하위의 실행별 폴더(`tempfile`로 만들고 release에서 지움), 로그·슬롯·`-failed`는 `<project>/target/land-batch/` 그대로. `keep_logs`의 rename이 `cross_device`(apply.rs:149와 같은 errno 18/Windows 17 검사)로 물리면 복사+삭제 폴백을 넣어요.
4. 설치 단계(D-2a): place가 새로 만들거나 교체한 뒤, 조인 트리 루트의 락파일을 읽어 REQ-5 표의 명령을 작업장 루트에서 실행해요(heavy slot을 쥔 안에서, 검사 앞). 도구 부재·실패는 `check_not_started` 거절. 이동만 한 작업장은 재설치를 건너뛰어요(REQ-7).
5. 거절 문구(D-3): `card land`의 stale_base 조인 거절(land.rs:776)과 실행 기록(:806-811), batch의 `check_failed` 항목과 실행 기록(batch.rs:1143-1152, :1124-1131)이 `run.logs` 폴더 경로를 더해요.
6. 정리 테스트(D-4): AC-4의 테스트가 throwaway 작업장에 일반 폴더·링크·빌드 결과물을 만들고 실제 정리 코드를 돌려 폴더만 사라지는지 확인해요(밖 무변경). READY가 이 실행 결과를 인용해요.
7. `cargo fmt --all` 뒤 AC-1~5의 verify를 적힌 그대로 돌리고, READY에서 `moai check affected --card <base>..<head>`를 감싸지 않고 한 번 돌려요.
8. 승인 전 구현 커밋 금지(카드 기준 1, tier 2): 승인은 리더 USER-DECISION(다이제스트 일치)으로 기록되고, 수정 커밋은 그 뒤에 와요. Result는 SYNC에서 채워요.

## Risks

- 시스템 temp가 실행 도중 OS 청소로 사라지면 검사가 이상한 오류로 실패해요. 드물고, 배치 재실행이 답이에요. 로그·`-failed`는 `<project>/target/land-batch/`에 남아 원인을 읽을 수 있어요.
- 설치 단계는 큰 JS 워크스페이스에서 느려요. 실행당(교체 시에만) 한 번이고 heavy slot 앞자리는 그대로라 다른 검사와 겹치지 않아요. 시간 기록(times)이 같은 슬롯 측정에 들어가요.
- 픽스처의 프루브는 해석 규칙만 못박아 실제 vite·bun 실패를 재현하지 않아요. 실측(mo.ai.kr의 TSCONFIG_ERROR)의 재발 여부는 다음 실제 node 프로젝트 랜딩이 증거예요(그때까지 not_run).
- Windows에서 TEMP 경로·긴 경로·실시간 검사기 잠금은 실측이 없어요(not_run). 복사+삭제 폴백은 Windows os error 17도 보고(apply.rs:149 선례), 잠금이 보이면 그때 `retrying_transient`를 넓혀요.
- 복사+삭제는 실패 폴더가 순간 두 곳에 존재하게 해요. 삭제가 실패하면 `logs_note`가 이름 지어주고(REQ-4), 프로젝트 쪽이 진짜예요.
- 작업장이 밖의 절대 경로로 등록돼요. git은 임의 경로의 워크트리를 지원하고 remove·prune은 그대로 동작하지만, 첫 실제 배치에서 등록·제거를 한 번 읽어요.
- `card land-sync`의 거절 문구는 오늘 모양이라 조인 검사 실패 시 폴더 경로는 실행 기록에만 있어요(범위 밖, 별도 카드 몫).

## Interview

- none: 리더가 네 결정(D-1~D-4)을 정해 보냈고, 각각의 옵션·기본값·근거·되돌리기는 Decisions 표에 있어요. 열린 질문은 없었고, 사용자 승인이 표의 기본값을 고르거나 바꿔요. 승인 전에는 구현 커밋이 없어요(카드 기준 1).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 작업장을 기본 체크아웃 밖(시스템 temp 하위의 실행별 폴더)으로 옮긴다(기본값) | 실측 스택(`../../../../../node_modules/.bun/vite…`)이 위로 올라간 해석이 기본 체크아웃에 닿는다고 보여주고, 안(b)은 작업트리 루트에 의존성이 없으면 여전히 기본 체크아웃에 닿아요(D-2). 감사 복제가 이미 밖 두는 선례예요(audit_delta.rs:574, audit.rs:608). 로그·`-failed`는 `<project>/target/land-batch/`에 두고(REQ-3), 장치를 넘는 rename은 복사+삭제로 물려요(REQ-4, apply.rs:149의 cross_device 선례) | workshop base를 되돌리는 개정(git revert; 로그 폴더는 어느 쪽이든 동작) |
| D-2 | 조인 트리 루트의 의존성을 작업장 루트에 설치한 뒤 검사한다(기본값) | 실측 PASS가 정확히 이 조합이었어요(같은 조인 트리 + `bun install` + 밖 워크트리). node·bun은 위로 올라가며 처음 만나는 `node_modules`에서 멈춰요. (b) 위치 변경만으로는 vite 자체가 안 찾아지고, (c) 해석 상한 표준 환경 변수는 없어서 기각 | 설치 단계를 빼는 개정(D-1의 위치 방어는 남아요) |
| D-3 | 검사 실패 거절이 `-failed` 폴더 경로를 로그 줄과 함께 이름 짓는다(기본값) | 오늘 거절은 `<join12>-<n>.log` 한 줄만 가리켜 TSCONFIG_ERROR 상세가 든 폴더를 조작자가 추측했어요(카드 본문 실측). `Run`이 이미 `logs`를 들고 있어 문구와 실행 기록만 바뀌어요 | 문구 되돌리기(텍스트만) |
| D-4 | 바뀐 작업장의 정리(삭제)는 READY가 throwaway 실제 실행 증거를 가져야 한다 | 저장소 dangerous-path 규칙: 삭제·프로세스를 만지는 변경은 그 경로 자체의 throwaway 실행(링크, 일반 폴더, 멈춘 자식 프로세스)을 증거로 요구해요. AC-4가 테스트로 못박고 READY가 결과를 인용해요 | 해당 없음(절차 요구); 정리 코드 자체는 git revert |

## Result

구현과 검증이 끝났어요(rev 1, 승인 digest는 그대로예요).

**구현**
- `src/card/land/batch.rs`: 배치·stale_base 조인의 private 작업트리를 시스템 temp 하위 실행 폴더 `moai-land-workshop-<무작위>/<join12>-<n>`에 만들어요(REQ-1). 실행·슬롯 로그와 실패 상세 폴더(`<join12>-<n>-failed`)는 계속 `<project>/target/land-batch/`에 남고(REQ-2, REQ-3), 다른 볼륨이라 rename이 막히면 복사 후 작업장 쪽을 지워요(REQ-4).
- 락파일 표(`bun.lock`·`bun.lockb`→`bun install --frozen-lockfile`, `package-lock.json`→`npm ci`, `pnpm-lock.yaml`→`pnpm install --frozen-lockfile`, `yarn.lock`→`yarn install --immutable`)로 작업장 루트에서 의존성을 설치해요. 새로 만들거나 교체한 작업장마다 한 번, heavy slot을 쥔 채 검사 앞에서 돌려요(REQ-5, REQ-7). 락파일이 없으면 설치 단계가 없고, 도구가 없거나 실패하면 `check_not_started`로 거절하며 아무것도 랜딩하지 않아요(REQ-6). 테스트 전용 대체 경로 `MOAI_TEST_LAND_INSTALL`은 debug 빌드에서만 읽어요.
- 검사 프로그램과 설치 단계는 `run_logged` 한 곳으로 프로세스를 시작해요(landing 경계 스캔이 파일당 프로세스 시작 하나만 허용해요).
- `src/card/land.rs`와 배치의 검사 실패 거절 문구·실행 기록이 실패 폴더 경로를 함께 이름 짓고(REQ-8), 작업장 폴더는 실행이 끝날 때 자기 폴더만 지워요(REQ-9). 오늘의 land 검사들은 그대로 통과해요(REQ-10).
- 테스트: `tests/card/land_join_place_cli.rs` 11개(workshop 2·resolution 2·install 4·refusal 2·cleanup 1), 모듈 선언은 `tests/card/main.rs`. 기존 핀·하네스·골든 6개는 새 작업장 경로 `<workshop>/<idN:12>-<n>`로 갱신했어요(의도 변경 없음).

**검증(head `41b3609e5c`, base `341e4a3e1f`)**
- `moai check affected --card`: `selection=card`, targets=152, diff_check·fmt·ledger·clippy·windows_clippy 모두 0, 테스트 2370/2370 통과, `result=PASS`.
- AC-1~4: 위 `land_join_place_cli::workshop_`·`resolution_`·`install_`·`refusal_`·`cleanup_` 11개가 통과해요. AC-5: `card_land` 필터가 통과해요.

**not_run**
- 실제 다른 볼륨(EXDEV) 복사+삭제, Windows temp 경로, 실제 bun·npm·pnpm·yarn 설치, 첫 실제 node 프로젝트 랜딩에서 TSCONFIG_ERROR 재발 여부(리더가 첫 랜딩에서 확인해요).

**남은 일(별도 카드 후보)**
- `Checker::release`가 `git worktree remove --force` 실패를 무시해, 실패하면 temp에 작업장 폴더가 남아요.
- `card land-sync` 거절 문구는 범위 밖이에요.
