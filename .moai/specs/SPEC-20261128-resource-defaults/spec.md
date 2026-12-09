---
id: SPEC-20261128-resource-defaults
title: "/moai project 가 기계에서 읽은 값으로 자원 기본값을 제안하고 고른 값만 저장해요"
status: approved
revision: 1
created: 2026-12-08
branch: spec/resource-defaults-20261208
approval: {by: user, at: 2026-12-08, basis: "리더 결정 노트(사용자 직접 승인, 결정 로그 118): 사용자가 리더 창의 선택 질문에서 기본값대로 승인을 골랐어요(D-12의 새 측정 없는 추정 포함). 노트가 이름 부른 digest는 이 개정 1의 moai spec show 실측값과 같아요.", digest: "sha256:47209ecb8f85af1621de633133d4389f1a49771ff98bd491363b5a95b938f671"}
---

# /moai project 가 기계에서 읽은 값으로 자원 기본값을 제안하고 고른 값만 저장해요

## Intent

새 컴퓨터나 새 프로젝트에서 사용자는 무거운 실행을 몇 개 동시에 돌릴지, 테스트 스레드를 몇으로 둘지, 디스크 여유를 얼마나 남길지, 에이전트(레인)를 몇 개 띄울지 알 길이 없어요. 이 변경은 `/moai project`가 컴퓨터를 읽어 값을 근거와 함께 제안하고, 사용자가 고른 값만 기계 공용 설정에 저장하게 해요. 기계 공용 설정은 HOME 아래에 써서 티어 2예요.

조사로 읽은 사실(2026-12-08, 트리 `5cdcc2d9f4`, 코드와 결정 로그):

- 기계 공용 파일 `limits.json`은 이미 있고 `"max": "auto"`(코어÷4와 메모리GB÷8 중 작은 값, 1~8)를 읽어요. 이 파일에 쓰는 명령은 없어요.
- `limits.json`은 모르는 키가 있으면 모든 무거운 실행을 거절해요(종료 125). 새 키를 더하면 옛 빌드가 멈춰요.
- 테스트 스레드는 `check affected`에만 4로 고정돼 있고 저장할 곳이 없어요. 프로젝트가 더 좁게 정하는 설정도 없어요.
- 슬롯 실행은 어떤 설정을 어디서 읽었는지 남기지 않아요.
- 프로필(`project.yaml`)은 읽을 때 모르는 최상위 키를 버려서, 새 최상위 키는 옛 빌드를 멈추지 않아요(`src/profile.rs`의 `read_profile`).

측정한 값과 추정의 구분:

| 항목 | 근거 | 상태 |
| --- | --- | --- |
| 테스트 스레드 4 | 16코어·128GB Mac 한 대, 동시 2건에서 4와 16 비교: 벽시계 2740초 대 2692초, 최대 load 59.79 대 136.58, 최대 프로세스 62 대 72 | 그 한 대, 옛 코드 경로에서 측정 |
| 슬롯 `auto` 식 | 같은 Mac의 부하 관찰 | 다른 사양은 확인 안 됨 |
| 레인 수, 빌드 병렬 수, 디스크 하한 | 한 변수씩 비교한 측정 없음 | 추정 |
| 낮은 사양·높은 사양 | 실제 기계 측정 없음 | 추정(테스트는 주입한 값으로만) |

## Docs

- `moai resource-plan`은 읽기만 해요. 논리 CPU, 성능·효율 코어(macOS에서 읽히면), 메모리, 여유 디스크와 함께 슬롯 수, 테스트 스레드, 디스크 하한, 레인 수의 제안값, 근거, 표시(`measured` 또는 `unverified_estimate`)를 내요.
- `moai resource-apply`는 미리 보기의 digest와 permission reference가 있어야 써요. 파일에 이미 있는 값은 `--replace <key>` 없이는 바꾸지 않아요.
- `/moai project`는 "이 컴퓨터의 추천값 (Recommended)"과 "직접 정하기" 중에서 물어요. 답이 없거나 비대화형이면 아무것도 저장하지 않아요.
- 슬롯을 얻는 실행은 적용된 설정과 출처를 한 줄로 남겨요.

## Interview

- Q1: 새 프로젝트에서 동시에 돌리는 에이전트(레인) 수의 기본 제안은? → A: (사용자 선택, 2026-12-05) 고정 숫자 없이 코어, 메모리, 디스크를 재서 제안.
- Q2: 이 SPEC의 승인과 `## Decisions`의 기본값은? → A: (사용자 선택, 2026-12-08, 결정 로그 118) 기본값대로 승인.

## Non-goals

- 레인 수를 저장하거나 강제하는 일: 제안만 보여 줘요.
- 새 부하 측정 실행, 지금 쓰고 있는 컴퓨터의 운영 값 변경.
- `~/.claude` 설정 수정: 환경 변수가 값을 덮으면 알려 주기만 해요.
- cgroup 읽기, Windows의 자원 감지(슬롯 명령이 Windows에서 아직 거절해요).
- 프로젝트별 테스트 스레드 상한, 프로젝트의 필수 체크 범위(지금의 체크 선택이 맡아요).
- 슬롯 대기 순서, load 관문, 랜딩 자리, 프로젝트 몫의 변경.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The resource preview shall read the logical CPUs, the performance and efficiency core counts (macOS, when readable), the total memory and the free disk of the project folder's file system without creating or changing any file or folder.
- REQ-2: The resource preview shall give for the slot count, the test threads (nextest parallelism included), the disk floor and the lane count a value, its basis, one of the labels `measured` or `unverified_estimate`, and the name of any environment variable that currently overrides it.
- REQ-3: The resource preview shall recommend `auto` for the slot count, the smaller of 4 and the logical CPUs for the test threads, and the disk floor now in force (the file's value, else 50 GB).
- REQ-4: The resource preview shall propose as many lanes as `auto` gives slots, at most 2 when the free disk is under 100 GB, and 1 when the free disk is under the floor or unreadable.
- REQ-5: When the CPU count or the memory cannot be read, the resource preview shall propose 1 slot and 1 lane in place of `auto`, with the reason. · failure: none — the unreadable value is the failure this line handles.
- REQ-6: When the preview runs on a system without heavy slots, the resource preview shall explain why and offer no apply step. · failure: none — nothing is written by a preview.
- REQ-7: When apply is called with the same choice flags as a preview, that preview's plan digest and a permission reference, the resource apply shall write only the chosen keys that differ from the values in force, replacing a key already in the file only when that key is named by `--replace`.
- REQ-8 (REQ-7): IF the digest differs, the permission reference is missing, a target is a symlink, not a plain file or unreadable, the request lowers the disk floor in force, the system has no heavy slots, or the variable `CI` is not empty, THEN the resource apply shall write nothing and say why.
- REQ-9: When the default slot folder has no `limits.json` and the earlier folder has one, the resource apply shall carry every key of the earlier file into the new file before it applies the choice.
- REQ-10 (REQ-9): IF the earlier file cannot be read, THEN the resource apply shall create no new file.
- REQ-11: The resource apply shall back up a file it changes, put the new bytes in place by renaming a checked temporary file, keep `limits.json` to the keys older builds already read, and save the test threads only in `resources.json` beside it.
- REQ-12: When `resources.json` holds `test_threads` and the caller set no test thread variable, the heavy run tools shall use that value for the test step of `check affected` and for commands run under a slot, ignoring keys of that file they do not know.
- REQ-13 (REQ-12): IF `resources.json` cannot be read, THEN the heavy run tools shall run as they do today and say that the file was not used.
- REQ-14: When the project profile sets `resources.max_slots`, the slot hold shall narrow the slot range of a run that is neither a landing nor a short run to the smaller of its own range and that value, without raising the build job cap.
- REQ-15 (REQ-14): IF the value is 0 or the profile cannot be read, THEN the slot hold shall leave the range as it is and say why.
- REQ-16: When a run takes or inherits a slot, the heavy run tools shall record on stderr or in the slot log one line with the slot count, the project cap, the disk floor, the test threads, the build jobs and the source of each. · failure: none — a source that cannot be told is written as `unknown` and the run goes on.
- REQ-17: When `/moai project` reaches the resource step in an interactive session, the project route shall show each value with its basis and label, ask between the recommended values (first) and the user's own numbers, ask once for each differing value already in the file, and apply only what the user picked.
- REQ-18 (REQ-17): IF the question is declined or unanswered, or the session is not interactive, THEN the project route shall call no apply command.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4): 낮은 사양(2코어·8GB 주입)에서 슬롯 `auto`=1, 스레드 2, 레인 1이 근거와 표시를 달고 나오고, 파일 트리는 바뀌지 않아요 · verify: `cargo nextest run --locked --offline --no-tests=fail --test heavy_resources_cli -E 'test(/res_ac1_/)'`
- AC-2 (REQ-2, REQ-3, REQ-4): 높은 사양(64코어·512GB)에서 슬롯 8, 스레드 4, 레인 8이고, 16코어·128GB에서 4, 4, 4예요. 여유 디스크 구간(100GB 이상, 미만, 하한 미만, 모름)마다 레인 수가 REQ-4대로예요 · verify: `cargo nextest run --locked --offline --no-tests=fail --test heavy_resources_cli -E 'test(/res_ac2_/)'`
- AC-3 (REQ-5, REQ-6): CPU나 메모리를 못 읽으면 보수값과 이유가 나오고, 슬롯이 없는 시스템에서는 설명만 나와요 · verify: `cargo nextest run --locked --offline --no-tests=fail --lib -E 'test(/res_ac3_/)'`
- AC-4 (REQ-7, REQ-8): digest 불일치, permission reference 없음, `CI` 설정에서 아무것도 쓰지 않아요 · verify: `cargo nextest run --locked --offline --no-tests=fail --test heavy_resources_cli -E 'test(/res_ac4_/)'`
- AC-5 (REQ-7, REQ-8): 손으로 적은 값은 남고, `--replace`는 이름 붙인 키 하나만 바꾸고, 디스크 하한을 낮추는 요청은 거절해요 · verify: `cargo nextest run --locked --offline --no-tests=fail --test heavy_resources_cli -E 'test(/res_ac5_/)'`
- AC-6 (REQ-9, REQ-10): 이전 폴더의 모든 키가 새 파일에 남고, 이전 파일이 깨져 있으면 새 파일이 생기지 않아요 · verify: `cargo nextest run --locked --offline --no-tests=fail --test heavy_resources_cli -E 'test(/res_ac6_/)'`
- AC-7 (REQ-8, REQ-11): symlink와 깨진 파일은 원본을 둔 채 거절하고, 바꾼 파일은 백업이 남고, `limits.json`에는 기존 키만 있어요 · verify: `cargo nextest run --locked --offline --no-tests=fail --test heavy_resources_cli -E 'test(/res_ac7_/)'`
- AC-8 (REQ-11, REQ-12, REQ-13): 저장한 스레드가 `check affected` test 단계와 슬롯 아래 명령에 닿고, 호출자의 환경 변수가 이기고, 모르는 키는 무시하고, 깨진 파일이면 지금처럼 돌며 알려요 · verify: `cargo nextest run --locked --offline --no-tests=fail --test heavy_resources_cli -E 'test(/res_ac8_/)'`
- AC-9 (REQ-14, REQ-15): 좁힌 프로젝트는 기다리고, 더 넓은 값은 아무것도 바꾸지 않고, 랜딩은 영향이 없고, 빌드 병렬 수는 늘지 않아요 · verify: `cargo nextest run --locked --offline --no-tests=fail --test heavy_resources_cli -E 'test(/res_ac9_/)'`
- AC-10 (REQ-16): `heavy-slot-acquire`, `check affected`, `check fast`, `audit-prep`, 물려받은 슬롯에서 설정과 출처 줄이 남아요 · verify: `cargo nextest run --locked --offline --no-tests=fail --test heavy_resources_cli -E 'test(/res_ac10_/)'`
- AC-11 (REQ-17, REQ-18): 라우트 글에 두 선택, 키마다 따로 묻기, 저장하지 않는 경우가 있고, 기존 글 스캔이 통과해요 · verify: `cargo nextest run --locked --offline --no-tests=fail --test heavy_resources_cli --test plain_question_scan --test secret_deny_cli --test product_cli -E 'test(/res_ac11_/) | binary(plain_question_scan) | binary(secret_deny_cli) | binary(product_cli)'`
- AC-12 (REQ-1, REQ-7): 새 두 명령이 도움말 골든에 있어요 · verify: `cargo nextest run --locked --offline --test help_layout`
- AC-13 (REQ-8, REQ-9, REQ-11): 위험 경로(HOME 아래 쓰기)를 throwaway `XDG_CACHE_HOME`에서 직접 돌려요: symlink 대상 거절, 이전 폴더 이어받기, 백업 · verify: READY에 명령·관찰·종료 코드를 적어요
- AC-14: 카드 체크가 통과해요 · verify: `moai check affected --card <base>..<head>`

## Scope

- write: `.moai/specs/SPEC-20261128-resource-defaults/spec.md`
- write: `src/resource_defaults.rs`, `src/ops/resource_plan.rs`, `src/ops/resource_apply.rs`, `tests/heavy_resources_cli.rs`
- write: `src/heavy_slot.rs`, `src/check_affected.rs`, `src/check_fast.rs`, `src/audit_prep.rs`, `src/ops/check.rs`
- write: `skills/moai/workflows/project.md`, `skills/moai/references/internal/build-slots.md`
- write: `docs-site/src/content/docs/reference/commands.md`, `docs-site/src/content/docs/ko/reference/commands.md`, `docs-site/src/content/docs/ja/reference/commands.md`, `docs-site/src/content/docs/zh/reference/commands.md`
- write: `src/lib.rs`, `src/help.rs`, `src/profile.rs`, `tools/repo_scans.json`, `skills/moai/references/source-manifest.json`, `tests/fixtures/help/*.txt` (공유 파일이라 card line-lease로 한 줄씩 쓰고 바로 돌려줘요)
- read-only: `src/progress.rs`, `tests/heavy_slot_cli.rs`, `tests/plain_question_scan.rs`, `tests/secret_deny_cli.rs`
- forbidden: `src/hook`, `CLAUDE.md`, `.moai/project.yaml`

## Plan

1. 자원 읽기와 추천 함수(`src/resource_defaults.rs`)를 테스트부터 써요. "모름"을 값과 구분하고, 디버그 빌드에서 CPU·메모리·디스크·시스템 지원 여부를 주입해요.
2. `moai resource-plan [project] [--recommended | --slots <auto|n> --min-free-gb <n> --test-threads <n>] [--replace <key>]`를 더해요. digest는 지금 파일 바이트, 읽은 파일의 위치, 쓸 바이트를 담고, 바뀌는 실측값(여유 디스크 등)은 담지 않아요.
3. `moai resource-apply`를 더해요. 이전 폴더 이어받기, 기존 키 보존, 하한 가드, 백업, 임시 파일 rename. `"auto"`가 사라지지 않게 원본 JSON을 고쳐요.
4. 저장한 테스트 스레드를 읽는 길을 `src/heavy_slot.rs`와 `check affected`에 이어요.
5. 슬롯 실행의 설정·출처 줄을 더해요. 기존에 문서로 정한 줄의 끝은 바꾸지 않고 별도 줄로 내요.
6. 프로젝트 상한 `resources.max_slots`를 읽어요. 좁히기는 슬롯을 잡는 곳 안에서만 해서 빌드 병렬 수가 늘지 않게 해요.
7. `/moai project`의 6b와 7 사이에 자원 단계와 최종 보고 줄을 더하고, `build-slots.md`와 매니페스트를 맞춰요.
8. 문서 사이트의 명령 표를 맞춰요.
9. READY: throwaway 위험 경로 실행, 새 가드 테스트마다 `guard-mutant:` 줄, 카드 체크 한 번.

구현은 `src/heavy_slot.rs`와 `src/check_affected.rs`를 쥐고 있는 리뷰 중인 변경들이 닫힌 팁에서 시작해요.

## Risks

- 이전 폴더에만 파일이 있는 컴퓨터에서 새 파일을 만들면 이전 파일 전체가 가려져요. 키를 다 옮기지 않으면 더 엄격한 디스크 하한이 50GB로 내려가요(REQ-9, AC-6).
- `"auto"`를 모르는 옛 빌드는 그 파일이 있으면 무거운 실행을 거절해요. 옛 빌드가 섞인 컴퓨터는 `auto`를 고르지 않아야 해요.
- 컨테이너 안에서는 메모리와 CPU를 크게 읽어 슬롯을 많이 제안할 수 있어요(cgroup을 읽지 않아요).
- 낮은·높은 사양은 주입한 값으로만 테스트해요. 실제 Linux·Windows 기계와 `/moai project`의 실제 대화는 `not_run`이에요(글 테스트만).
- 요구사항이 18개라 `moai spec check`가 나누라고 경고해요. 카드의 두 기준이 한 흐름이라 하나로 뒀어요(D-12).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 추천 슬롯 값은 `"auto"`예요. 다른 안: 지금 계산한 숫자를 고정 | 이미 있는 식이고 부하 대기(150%)가 함께 켜져요. `auto`를 모르는 옛 빌드는 거절해요 | `limits.json`의 `max`를 숫자로 바꿔요 |
| D-2 | 테스트 스레드와 nextest 병렬 수는 min(4, 논리 CPU)예요. 다른 안: 코어 비례 | 4와 16의 비교가 16코어 한 대에만 있어요. 4가 같은 시간에 부하가 낮았어요 | 추천 함수의 상수를 바꿔요 |
| D-3 | 디스크 하한은 지금 적용 중인 값을 추천하고, 도구는 낮추는 요청을 거절해요. 다른 안: 따로 확인받고 낮추기 | 디스크 안전 게이트예요. 디스크가 작은 컴퓨터는 파일을 손으로 고쳐야 해요 | 거절 조건을 지우는 새 SPEC |
| D-4 | 레인 제안은 `auto` 슬롯 수만큼(16코어·128GB에서 4)이고 여유 디스크로 줄여요. 다른 안: min(프로젝트 몫, 슬롯-1)(같은 기계에서 2), 슬롯의 두 배(8) | 레인 하나는 체크를 한 번에 하나만 돌려요. 측정 없는 추정이에요 | REQ-4의 식을 바꿔요 |
| D-5 | 테스트 스레드는 새 파일 `resources.json`에 저장해요. 다른 안: `limits.json`의 새 키, 저장하지 않기 | 새 키는 옛 빌드의 모든 무거운 실행을 멈춰요. 새 파일은 옛 빌드가 열지 않아요(옛 빌드는 계속 4) | 파일을 지우면 지금 동작이에요 |
| D-6 | 프로젝트 상한은 프로필의 최상위 키 `resources.max_slots`예요. 다른 안: `work_flow` 아래 키, 키 없이 `--max`만 | 최상위의 모르는 키는 옛 빌드가 버려요. 중첩 키는 거절돼요. 프로필 키 이름을 정하는 작업과 같은 이름을 써요 | 키를 지워요 |
| D-7 | 저장한 스레드는 `check affected`와 슬롯 아래 명령에 모두 써요. 다른 안: `check affected`만 | 손으로 슬롯에서 돌리는 `cargo test`도 같은 값을 따라요 | 슬롯 명령의 환경 설정을 지워요 |
| D-8 | 읽기 전용 `resource-plan`과, digest·permission reference가 필요한 `resource-apply`로 나눠요 | 저장소의 plan/apply 관례예요 | 두 명령을 지워요 |
| D-9 | `CI`가 비어 있지 않으면 적용을 거절해요. 다른 안: 허용 | CI와 비대화형 실행은 저장하지 않아요. 셸이 `CI`를 내보내는 개발자는 저장할 수 없어요 | 거절 조건을 지워요 |
| D-10 | macOS의 코어 종류는 보여 주기만 하고, cgroup은 읽지 않아요. 다른 안: cgroup 읽기 추가 | 식을 바꿀 측정이 없어요 | 후속 SPEC |
| D-11 | 컴퓨터에서 읽은 값만 `measured`, 모든 추천은 `unverified_estimate`로 표시해요. 다른 안: 스레드 4를 `measured`로 | 측정이 기계 한 대뿐이에요 | 표시를 바꿔요 |
| D-12 | 하나의 SPEC으로 가고, 새 부하 측정은 돌리지 않으며 지금 컴퓨터의 운영 값은 바꾸지 않아요 | 기존 측정을 다시 써요. 공유 컴퓨터에 부하를 더하지 않아요 | 측정이나 분할은 새 SPEC |

## Result

작업은 브랜치 `spec/resource-defaults-20261208`에서 끝났어요. head는 `922eb7037423e07e784134b498e5856aa3456f78`이고, Plan의 구현 단계(1~8과 정리)가 모두 커밋됐어요. cargo 명령은 모두 heavy slot 안에서 돌았어요.

커밋(Plan 단계 순서): `4172720482`(1 읽기·추천 함수), `b76b36fcab`(2 resource-plan, 도움말 골든 4개), `42eafea4e0`(3 resource-apply), `d530045359`(4 저장한 테스트 스레드 읽기), `fb827b88d8`(6a 프로필 키 `resources.max_slots`), `15aed1f5de`(6b 슬롯 범위 좁히기), `2013a27c02`(6b의 랜딩 제외를 실제 배선으로 고정), `6d6d6ee7a5`(5 설정·출처 줄), `606012dc61`(7 /moai project 자원 단계), `51e93c80ad`(8 `src/ops/check.rs` 문구), `f1d05ce46f`(9 문서 사이트 네 곳), `922eb70374`(10 호스트 읽기 공유와 plan 배선).

바뀐 경로는 이 SPEC 파일과 Scope의 write 경로예요: `src/resource_defaults.rs`, `src/ops/resource_plan.rs`, `src/ops/resource_apply.rs`, `tests/heavy_resources_cli.rs`, `src/heavy_slot.rs`, `src/check_affected.rs`, `src/check_fast.rs`, `src/audit_prep.rs`, `src/ops/check.rs`, `skills/moai/workflows/project.md`, `skills/moai/references/internal/build-slots.md`, `skills/moai/references/source-manifest.json`, docs-site 명령 표 4곳(reference, ko, ja, zh), 공유 파일 `src/lib.rs`, `src/help.rs`, `src/profile.rs`. 공유 파일 다섯(`src/lib.rs`, `src/help.rs`, `src/profile.rs`, `skills/moai/references/source-manifest.json`, `tests/fixtures/help/*.txt`)은 card line-lease로 썼어요. 가운데 특별한 둘: `tools/repo_scans.json`은 항목을 더할 필요가 없었어요 — res_ac11 라우트 테스트가 `include_str!` 없이 실행 때 글을 읽어요. `tests/fixtures/help/*.txt`은 두 명령을 등록하는 커밋(`b76b36fcab`, `42eafea4e0`)에서 골든 4개에 두 명령 줄을 더했고, 그 뒤로는 골든이 이미 맞아서 레인이 고칠 편집이 필요 없었어요.

확인 실행(요약 줄은 카드 노트와 각 커밋 메시지에서 그대로 옮겼어요):

- res_ac 필터 세트(`tests/heavy_resources_cli.rs`; AC-3만 lib 테스트라 빠져요): 6b 트리(`15aed1f5de`)에서 res_ac 필터 전체 exit 0, `76 tests run: 76 passed`; `2013a27c02` 트리에서 AC-9 필터(`test(/res_ac9_/)`) `10 tests run: 10 passed`와 새 테스트 단독 `1 test run: 1 passed`; `6d6d6ee7a5` 트리에서 빨간 5/6(예상) 뒤 res_ac10 `6/6`, AC-8+9+10 `31/31`; `606012dc61` 트리에서 AC-11 검증 명령 `cargo nextest run --locked --offline --no-tests=fail --test heavy_resources_cli --test plain_question_scan --test secret_deny_cli --test product_cli -E 'test(/res_ac11_/) | binary(plain_question_scan) | binary(secret_deny_cli) | binary(product_cli)'`가 `100/100`(매니페스트 갱신 뒤), AC-8+9+10 `31/31`; 마지막 트리(`922eb70374`)에서 res_ac/res_rd 필터 `88/88`(패리티 테스트 포함)이에요. AC-1~AC-11의 CLI 필터가 고르는 테스트는 이 세트 실행에 다 담겨요.
- lib 필터(AC-3의 res_ac3_ 테스트 6개는 `src/resource_defaults.rs`에 있어요): `--lib -E 'test(/heavy_slot::/) | test(/resource_defaults::tests::/)'`로 exit 0, `159 tests run: 159 passed, 2384 skipped`; 마지막 트리에서 lib 필터 `159/159`예요.
- 이웃 세트(`--test heavy_slot_cli --test heavy_slot_share_cli --test heavy_slot_fifo_cli --test heavy_slot_front_cli --test check_affected_one_slot --test cli_text_citations`): exit 0, `143 tests run: 143 passed, 0 skipped`; `6d6d6ee7a5` 트리에서도 `143/143`이에요.
- 문서 동기화 테스트(`docs_sync_cli`): `f1d05ce46f` 트리에서 `11/11` 통과, 그 뒤 사이트 전체 문서 동기화가 81 fresh, 0 stale을 읽었어요.
- clippy(`cargo clippy --offline --locked --all-targets -- -D warnings`): 기록된 모든 트리에서 종료 0이어요.
- 초기 1~3단계(노트 기록): 단계마다 해당 테스트와 clippy가 통과했고, help·스캔·자원 테스트 묶음 158개도 통과했어요.

not_run: AC-13 위험 경로 실측(임시 `XDG_CACHE_HOME`에서 symlink 대상 거절, 이전 폴더 이어받기, 백업)과 AC-14 카드 체크(`moai check affected --card <base>..<head>`), 가드 뮤턴트 줄은 READY에서 레인이 다음에 돌려요. AC-12는 READY 직전에 명령을 다시 돌렸어요: `cargo nextest run --locked --offline --test help_layout` — `Summary [   8.254s] 14 tests run: 14 passed, 0 skipped`, heavy slot 안에서 종료 0(골든이 두 명령을 담는 것도 파일을 직접 읽어 확인했어요).

빗나감 넷: D-12를 그대로 지켰어요 — 새 부하 측정을 돌리지 않았으므로 컴퓨터에서 읽은 값만 `measured`이고 모든 추천은 `unverified_estimate`예요. macOS 코어 종류 읽기는 `heavy_slot`에 그 읽기가 없어서 `src/resource_defaults.rs`에 남아요. 여유 디스크 곱셈이 더 이상 포화하지 않아요 — 16 EiB를 넘는 여유 공간에서만 결과가 달라요. 프로필 상한이 0일 때(키가 없거나 못 읽거나 저장소 밖일 때도) 설정 줄은 `cap=none (unknown)`으로 써요 — 범위를 좁히지 않고 출처를 못 밝혀요.

이 변경이 더한 `@cc:` 주석은 둘이에요: `heavy_slot::settings_line`의 `@cc:proves SPEC-20261128-resource-defaults AC-10`(res_ac10_ 테스트가 네 출력 지점에서 줄을 바이트 단위로 고정해요)과 `src/resource_defaults.rs` sys 모듈의 `@cc:later`(코어 종류 읽기를 옮길 자리 표시)이에요.
