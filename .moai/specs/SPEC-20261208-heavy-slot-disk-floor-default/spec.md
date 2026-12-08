---
id: SPEC-20261208-heavy-slot-disk-floor-default
title: "무거운 단계의 디스크 여유 하한은 호출자가 이름 붙인 값만 플래그로 세고, 이름 붙이지 않으면 기계의 limits.json을 따라요"
status: approved
revision: 1
created: 2026-12-08
branch: card/heavy-slot-disk-floor-20261208
approval: {by: user, at: 2026-12-08, basis: "리더의 USER-DECISION 노트 note:871:13571과 결정 로그 86(2026-12-08 09:4x KST): 사용자가 추천안 그대로(Q1 Option·기본값 제거, Q2 파일도 플래그도 없으면 50, Q3 랜딩 체크도 파일을 따름)를 골랐어요. 승인 digest는 리더가 노트에 적은 값이고 작성 레인이 같은 head의 `moai spec show` approval_digest와 결정 로그 줄을 다시 읽어 세 곳이 같음을 확인하고 옮겨 적었어요.", digest: "sha256:c5f6396846c34c053b409fbaf1556871c9c10c5870477852473324cb41d57ded"}
---

# 무거운 단계의 디스크 여유 하한은 호출자가 이름 붙인 값만 플래그로 세고, 이름 붙이지 않으면 기계의 limits.json을 따라요

## Intent

릴리스 CI의 macOS 체크(release/v4.2651.0, 실행 47909905681)에서 테스트 36개가 `no heavy slot was obtained (exit 75)`로 실패했어요. 러너의 디스크 여유가 41~43 GB인데 `moai check affected`와 `moai audit prep`이 CLI 기본값 50을 "호출자 플래그"로 슬롯에 넘기고, 슬롯 규칙(`src/heavy_slot.rs`의 `resolve`)이 "호출자 플래그는 기계의 파일보다 엄할 때만 이긴다"여서, 테스트가 임시 슬롯 폴더에 쓴 `limits.json`의 `min_free_gb: 0`이 늘 50에 졌어요. 로컬 Mac은 여유가 50 GB를 넘어서 지나갔어요(릴리스 CI 실패 분석 보고, 카드 노트 13552).

규칙 자체는 맞아요. `skills/moai/references/internal/build-slots.md`는 "`limits.json`은 기계 주인이 고치는 곳이고(예: 디스크가 작은 CI 러너), 호출자의 플래그는 파일보다 엄할 때만 효력이 있어서 어떤 호출자도 한도를 끄지 못한다"고 이미 적고 있어요. 틀어진 곳은 호출자예요. 사용자가 이름 붙이지 않은 기본값 50이 "사용자가 요구한 50"처럼 취급돼서 파일의 설정이 소용없어요. 이 SPEC은 호출자가 이름 붙인 값만 플래그로 세게 하고, 이름 붙이지 않으면 `limits.json`을 따르게 해요. 읽는 사람은 이 하한을 승인하는 사용자, 구현하는 레인, 이 변경을 리뷰하는 세션이에요. 디스크 안전 게이트를 건드려서 승인은 사용자가 해요.

지금 동작과 바꿀 동작이에요(`resolve`는 4곳이 프로세스 안에서 부르고 모두 스왑과 메모리에는 이미 `None`을 넘겨 파일을 따라요).

| 호출 | 지금 | 바꾼 뒤 |
| --- | --- | --- |
| `check affected`, `check fast`, `audit prep` (`--min-free-gb` 없이) | CLI 기본값 50을 항상 플래그로 넘겨요(`src/ops/check.rs:122-123, 180-181`, `src/ops/audit_prep.rs:50-51, 71`). 하한은 `max(파일 또는 50, 50)`이라 파일이 50보다 낮아도 50이에요 | 플래그를 넘기지 않아요. 하한은 파일의 `min_free_gb`, 파일에 없으면 내장 기본값 50이에요 |
| 같은 명령에 `--min-free-gb N` | `max(파일 또는 50, N)`, N이 더 작으면 "looser" 안내 한 줄 | 같아요 |
| 랜딩의 넓은 체크(`card land-batch`, `src/card/land/batch.rs:512, 701-707`) | 옵션에 50을 고정해 넘겨요. CLI 플래그는 없어요 | 플래그를 넘기지 않아요. 하한은 파일, 없으면 50이에요 |
| `heavy-slot-acquire`, `bundle verify` | 플래그가 `Option`이라 주어졌을 때만 넘겨요 | 같아요 (이미 맞아요) |
| 스왑, 메모리, CPU, 부하 규칙 | 호출자가 `None`을 넘겨 파일을 따라요 | 같아요 |

`src/heavy_slot.rs`의 `resolve`(666-672행)와 설명서의 규칙은 바꾸지 않아요. 이미 `caller_free: Option<u64>`를 받아요.

## Docs

- 읽은 자료: 이 SPEC을 맡긴 카드, 릴리스 CI 실패 분석 보고(카드 노트 13552, 원인 A의 증거와 고칠 곳), `src/heavy_slot.rs`(상수 `DEFAULT_LIMITS.min_free_gb = 50`, 221-222행, `resolve` 621-700행, 머리말 98-112행의 규칙 설명), 호출자 `src/ops/check.rs`, `src/ops/audit_prep.rs`, `src/check_affected.rs:3803-3809`, `src/check_fast.rs:756-762`, `src/audit_prep.rs:186-192`, `src/card/land/batch.rs:512, 701-707`, 테스트 `tests/heavy_slot_cli.rs:1216-1275`(`a_machine_over_the_limits_starts_nothing`, 디스크 여유를 `MOAI_TEST_MACHINE=free_gb=…`로 주입하는 시임), `tests/check_affected_cli.rs:131`과 `tests/check_affected_tmpdir.rs:101`(`min_free_gb: 0`을 쓰는 픽스처), `skills/moai/references/internal/build-slots.md:21-23`. 코드 위치는 NeXT d9b5c8156f 기준이에요.
- 이 Mac의 `~/.cache/moai/heavy-slots/limits.json`은 `{"max":"auto"}`뿐이라 `min_free_gb`가 없고, 하한은 내장 기본값 50이에요(읽기만 했어요).
- 설명서 `build-slots.md`의 21행과 23행은 바뀐 뒤에도 그대로 맞아요. 바꾸지 않아요.

## Non-goals

- 내장 기본값 50 GB, 슬롯 개수, 스왑·메모리·CPU·부하 규칙은 건드리지 않아요.
- `resolve`의 "명시한 플래그는 파일보다 엄할 때만 이긴다" 규칙은 그대로예요. 이름 붙인 `--min-free-gb 0`은 지금처럼 하한을 끄지 못해요.
- 릴리스 CI의 워크플로우(`.github/workflows/**`)가 러너의 슬롯 폴더에 `limits.json`을 쓰게 하는 일, CI의 시간 한도, 원인 B~E(git 버전, 시간 제한, 낡은 기대값)는 같은 실패 분석에서 갈라진 다른 카드가 맡아요.
- `audit_prep_cli`와 `repo_small_mismatches`가 픽스처에 `limits.json`을 쓰게 하는 일은 구현 카드의 테스트 범위이고 이 SPEC의 요구는 아니에요(아래 Plan).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `moai check affected`, `moai check fast` or `moai audit prep` starts a heavy step with no `--min-free-gb` given, the command shall take its disk floor from the `min_free_gb` of `limits.json` in the slot folder, and from the built-in 50 GB only when that file names none.
- REQ-2 (REQ-1): IF the measured free disk is below the floor of REQ-1, THEN the command shall refuse the heavy step with exit 75 and the measured values, without running any cargo command.
- REQ-3: When the wide check of `moai card land-batch` starts its heavy step, the landing shall take its disk floor the same way as REQ-1. · failure: none — a start refused for low disk is the refusal REQ-2 keeps.
- REQ-4: When a caller gives `--min-free-gb`, the slot shall use the larger of that value and the floor of REQ-1. · failure: none — this is today's behavior.
- REQ-5: When a caller gives a `--min-free-gb` that is smaller than the floor of REQ-1, the slot shall print one note line that names the flag, the given value and the floor it used. · failure: none — the note keeps today's text.
- REQ-6: The help of `--min-free-gb` of `check affected`, `check fast` and `audit prep` shall say that the floor comes from `limits.json` unless the flag is given and that the flag can only raise it.

## Acceptance

- AC-1 (REQ-1, REQ-2): 디스크 여유 41 GB로 주입한 기계에서 `limits.json`의 `min_free_gb`가 0이면 `check affected`와 `audit prep`이 플래그 없이 무거운 단계를 시작하고, 파일이 45이면 "below 45 GB"로 exit 75, 파일이 없으면 "below 50 GB"로 exit 75예요 · verify: `cargo nextest run --locked --offline --test heavy_slot_floor_default_cli`
- AC-2 (REQ-3): 랜딩의 넓은 체크가 같은 세 경우(파일 0, 파일 45, 파일 없음)에서 같은 하한을 써요 · verify: `cargo nextest run --locked --offline --test card card_land_batch_cli::the_wide_check_floor_follows_limits_json`
- AC-3 (REQ-4, REQ-5): `--min-free-gb 61`은 여유 60 GB에서 "below 61 GB"로 거절되고, 파일이 80일 때의 `--min-free-gb 0`은 하한 80을 쓰며 안내 한 줄이 나와요. 기존 슬롯 테스트는 그대로 통과해요 · verify: `cargo nextest run --locked --offline --test heavy_slot_floor_default_cli --test heavy_slot_cli a_machine_over_the_limits_starts_nothing`
- AC-4 (REQ-6): 세 명령의 `--help`가 하한의 출처와 "플래그는 올리기만 한다"를 말해요 · verify: `cargo nextest run --locked --offline --test heavy_slot_floor_default_cli the_help_of_the_floor_flag_says_where_it_comes_from`
- AC-5 (REQ-1): 여유 41 GB로 주입한 환경에서 릴리스 CI 실패 분석의 원인 A(36개) 테스트 바이너리가 모두 통과해요 · verify: `MOAI_TEST_MACHINE=free_gb=41,swap_pct=0 cargo nextest run --locked --offline --test audit_prep_cli --test repo_small_mismatches --test check_affected_cli --test check_affected_tmpdir --test check_affected_non_rust --test check_affected_scans_cli --test check_affected_tables_cli --test check_affected_registry_add --test check_affected_modes_cli --test check_affected_card_select --test check_affected_card_areas`

## Scope

- write: `.moai/specs/SPEC-20261208-heavy-slot-disk-floor-default/spec.md`
- write (구현 카드): `src/ops/check.rs`, `src/ops/audit_prep.rs`, `src/check_affected.rs`, `src/check_fast.rs`, `src/audit_prep.rs`, `src/card/land/batch.rs`
- write (구현 카드, 테스트): `tests/heavy_slot_floor_default_cli.rs`(새 파일), `tests/audit_prep_cli.rs`, `tests/repo_small_mismatches.rs`, `tests/card/card_land_batch_cli.rs`, 필요하면 `src/heavy_slot.rs`의 단위 테스트
- read-only: `src/heavy_slot.rs`의 `resolve` 규칙, `skills/moai/references/internal/build-slots.md`
- forbidden: `.github/workflows/**`, `.moai/project.yaml`, `CLAUDE.md`, 내장 기본값 상수, 슬롯 파일 형식

## Plan

1. 이 SPEC의 승인 뒤에 구현 카드를 열어요(이 SPEC을 맡긴 카드의 기준 2). 같은 파일을 건드리는 heavy slot 후속 카드가 먼저 랜딩된 뒤에 시작해요.
2. 테스트 먼저(기준 시점에서 실패): `tests/heavy_slot_floor_default_cli.rs`에 AC-1, AC-3, AC-4, `card_land_batch_cli`에 AC-2.
3. `--min-free-gb`를 `check affected`, `check fast`, `audit prep`에서 `Option<u32>`로 바꾸고(기본값 50 제거), 옵션 구조체와 `resolve` 호출을 `Option`으로 맞춰요. 랜딩의 넓은 체크의 옵션은 하한을 `None`으로 둬요. `resolve` 규칙은 그대로예요.
4. `audit_prep_cli`와 `repo_small_mismatches`의 픽스처에 `limits.json`을 쓰는 도우미를 더해요(다른 `check_affected_*` 테스트가 쓰는 방식과 같게). 파일이 없으면 하한은 여전히 50이라 이 테스트들은 파일이 필요해요.
5. 체크: `check affected --card`, AC-5의 환경 변수 실행은 구현 카드의 READY에 넣어요.

## Risks

바뀐 뒤 디스크 안전 검사가 약해지는 경우가 있는지예요.

| 기계 | 하한(지금) | 하한(바뀐 뒤) | 약해지나요 |
| --- | --- | --- | --- |
| `limits.json` 없음, 플래그 없음 | 50 | 50 | 아니요 |
| 파일의 `min_free_gb`가 50 이상 | 파일 값 | 파일 값 | 아니요 |
| 파일의 `min_free_gb`가 50보다 낮음 (예: 0, 또는 기계 주인이 작은 디스크용으로 낮춘 값) | 50(파일이 져요) | 파일 값 | 예, 파일이 정한 만큼만. 이 파일은 기계 주인만 고치는 곳이고 `heavy-slot-acquire`와 `bundle verify`는 이미 이렇게 동작해요 |
| `--min-free-gb N`이 파일보다 큼 | N | N | 아니요 |
| `--min-free-gb N`이 파일보다 작음 | 파일 값(안내 한 줄) | 파일 값(안내 한 줄) | 아니요 |

- 약해지는 경우는 한 가지예요. 같은 사용자가 쓰는 슬롯 폴더의 `limits.json`을 직접 낮춘 기계에서만 낮은 하한이 쓰여요. 이 변경은 그 파일을 쓰는 새 경로를 만들지 않고, 파일을 쓸 수 있는 세션은 이미 `heavy-slot-acquire`로 같은 값을 쓸 수 있어요. 파일이 없는 기계(대부분의 사용자, 이 Mac)는 지금과 똑같이 50이에요.
- 릴리스 CI의 실제 러너는 슬롯 폴더에 `limits.json`이 없어서 이 변경만으로는 러너에서 `moai check affected`를 직접 돌리면 여전히 41 GB에서 거절돼요. 이 SPEC이 고치는 것은 임시 슬롯 폴더와 `limits.json`을 쓰는 테스트 36개예요(AC-5). 러너에 `limits.json`을 쓰는 일은 워크플로우를 건드리는 별도 결정이고 이 SPEC 밖이에요.
- 호출자가 `u32` 필드를 `Option<u32>`로 바꾸는 변경이라 필드를 직접 만드는 코드와 테스트(`check_fast.rs:613`의 기본 구조체, 다른 테스트의 옵션 리터럴)를 함께 고쳐야 해요. 컴파일러가 모두 잡아 줘요.
- heavy slot 후속 카드가 같은 파일을 바꾸고 있어서 그 랜딩 뒤에 구현해야 충돌이 없어요.

## Interview

사용자에게 묻는 선택이에요. 추천을 맨 앞에 적었고 답은 승인 때 받아요.

- Q1: 호출자가 이름 붙이지 않은 하한을 어떻게 구분할까요? → A: 열림. (가) 추천: 세 명령의 `--min-free-gb`를 `Option`으로 바꾸고 기본값 50을 지워요. 이름 붙이지 않으면 `resolve`에 `None`이 가요. (나) CLI는 그대로 두고 값이 50이면 `None`으로 보게 해요. 이름 붙인 `--min-free-gb 50`과 구분이 안 돼서, 파일이 0인 기계에서 사용자가 일부러 50을 요구해도 무시돼요. (다) `resolve`가 호출자 값이 내장 기본값과 같으면 없는 것으로 봐요. (나)와 같은 이유에 모든 호출자의 동작을 바꿔요.
- Q2: 파일도 플래그도 없을 때 하한은 얼마로 할까요? → A: 열림. (가) 추천: 지금처럼 50이에요. 파일이 없는 기계(대부분의 사용자)는 바뀌지 않아요. (나) 내장 기본값을 40이나 30으로 낮춰요. 파일 없이도 CI 러너가 지나가지만 모든 사용자의 안전 여유가 줄어요. (다) 파일이 없으면 하한을 꺼요. 안전 검사를 기본으로 없애는 일이라 권하지 않아요.
- Q3: 랜딩의 넓은 체크(`card land-batch`)도 같이 `limits.json`을 따르게 할까요? → A: 열림. (가) 추천: 따라요. 같은 기계의 같은 파일로 다른 명령과 같은 하한을 써요. (나) 50으로 고정해 둬요. 리더의 랜딩만 작은 디스크 기계에서 따로 거절돼서 명령마다 하한이 달라요. `src/card/land/batch.rs`는 tier 2 경로예요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | (추천, 사용자 승인 대기) 세 명령의 `--min-free-gb`를 `Option<u32>`로 바꾸고 기본값 50을 지워요. | 이름 붙인 값과 기본값을 구분하는 유일한 충실한 방법이에요(Q1). | 필드를 `u32`와 기본값 50으로 되돌려요. |
| D-2 | (추천, 사용자 승인 대기) 파일도 플래그도 없으면 내장 기본값 50을 그대로 써요. | 파일이 없는 기계의 동작이 바뀌지 않아요(Q2). | 없음, 값을 바꾸는 결정이 아니에요. |
| D-3 | (추천, 사용자 승인 대기) 랜딩의 넓은 체크도 파일을 따라요. | 명령마다 하한이 달라지지 않게 해요(Q3). | `wide_options()`의 하한을 50으로 되돌려요. |

## Result

구현 head `c9d62435b6`(기준 `598a3f72d5`)에서 verify 명령을 적힌 그대로 돌렸어요.

- AC-1: met · `heavy_slot_floor_default_cli` 4개 통과(`check affected`, `check fast`, `audit-prep`의 파일 0·45·없음 경우).
- AC-2: met · `card_land_batch_cli::the_wide_check_floor_follows_limits_json` 통과.
- AC-3: met · 적힌 명령은 이름 필터가 두 바이너리에 함께 걸려 `a_machine_over_the_limits_starts_nothing` 1개만 돌고 통과해요. 플래그 61과 0 경우는 AC-1 명령의 같은 4개가 확인해요.
- AC-4: met · `the_help_of_the_floor_flag_says_where_it_comes_from` 통과.
- AC-5: met · 여유 41 GB를 주입한 11개 바이너리 111개 통과.

SPEC에 없던 일이에요. `limits.json`의 하한이 0인데 거절을 기대하던 테스트 2개(`check_affected_one_slot`, `heavy_slot_front_cli`)는 옛 기본값 50 플래그에 기대고 있었어요. 두 테스트가 `--min-free-gb 50`을 직접 넘기게 했고 기대값은 그대로예요.
