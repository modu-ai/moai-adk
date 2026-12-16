---
id: SPEC-20261216-leader-round-check-place
title: "리더 라운드가 검사 위치를 점검하게"
status: approved
revision: 1
created: 2026-12-16
approval:
  by: user
  at: 2026-12-16
  basis: "카드 결정 노트 15493(리더 USER-DECISION)과 결정 기록 374행(리더 기록): 사용자가 리더 채팅에서 '승인 진행해라'로 rev 1 승인을 지시했어요(리더 접수 2026-12-16 20:22 KST). 리더가 head 2fd9b510415c14ff1bcf166ad081c42a25d3db71에서 moai spec show로 직접 읽은 approval_digest가 이 값이고, 노트 15493·결정 기록 374행이 같은 값을 이름해요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:1dbbbac12237df226094c300e0f02702a6c40005574d3f867fa5994d582e0c58"
---

# 리더 라운드가 검사 위치를 점검하게

## Intent

리더 라운드가 장부와 노트만 읽고 검사가 어디서 도는지는 읽지 않아서, 2026-12-16 하루 동안 프로필의 `work_flow.land_gate: local` 줄(커밋 b5e92c601e가 tip에 되살림, 결정 370으로 제거), `card_check: actions`인데 Mac에서 돈 레인 카드 검사, 66분 stalled 슬롯을 리더가 못 봤고 랜딩 네 장이 각각 로컬 검사 대기를 포함해 60~90분 걸렸어요. 이 SPEC은 `moai card orchestrate plan`의 `attention`에 읽기 전용 신호 세 개를 더하고, 리더 라운드 토큰 규칙(`skills/moai/references/internal/loop.md`)에 그 항목을 읽는 문장을 넣어요. 사람이 짚기 전에 리더가 검사 위치의 되돌아간 설정과 멈춘 슬롯을 스스로 보게 하는 것이 목적이에요.

## Docs

- `moai card orchestrate plan`의 `attention`에 `land_gate_local`, `card_check_local`, `slot_stalled` 종류가 생겨요. 각 항목은 카드(명령이 이름하면), 근거, 리더가 할 일(`answered_at`)을 담아요.
- 리더 라운드 토큰 규칙(`internal/loop.md`)에 세 종류를 읽는 규칙이 들어가요. 리더 워크플로 파일(`leader.md`)은 한 바이트도 바뀌지 않아요.
- 속하는 개념: 리더 라운드, 카드 장부 읽기 전용 점검, 헤비 슬롯 상태.

## Non-goals

- 신호가 카드를 쓰거나 메시지를 보내거나 랜딩하는 것. 계획은 계속 읽기 전용이고 호스트 프로그램을 시작하지 않아요(lsof, 프로세스 점검 없음).
- 프로필 파서(`src/profile.rs`)와 슬롯 상태 형식(`src/heavy_slot.rs`)을 바꾸는 것 — 읽기만 해요.
- GitHub 실행 기록(게이트·candidate run)을 읽는 것 — 이 SPEC의 신호는 로컬에서 읽을 수 있는 상태만 봐요.
- `.moai/project.yaml`의 `land_gate` 줄 제거(결정 370) — 사용자가 작업 사본에서 이미 지웠고 커밋은 다음 설정 카드가 해요.
- HOLD·게이트·사용자 규칙의 완화 — 신호는 보고만 해요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the project profile holds a `work_flow.land_gate` entry whose value is `local`, `card orchestrate plan` shall list one `land_gate_local` attention item whose `evidence` carries the profile file, the 1-based line number of that entry and the value, and whose `answered_at` names the project's decisions log as the place that holds the gate decision. · failure: none — 읽기 전용 항목이라 프로필을 읽지 못하거나 줄이 없으면 항목이 없어요.
- REQ-2: When the profile's `work_flow.card_check` entry is `actions` and a slot record of this project (the record's `project` key equals this project's slot key) carries a command that runs the card check locally (a `check affected` command with `--card`), `card orchestrate plan` shall list one `card_check_local` attention item per such slot whose `evidence` carries the slot name, the card the command names and the held seconds. · failure: none — 프로필이 없거나 `card_check`가 `actions`가 아니면 항목이 없어요.
- REQ-3: When a slot record of this project has held its slot for 1800 seconds or more (`heavy_slot::STALLED_AFTER_SECS`), `card orchestrate plan` shall list one `slot_stalled` attention item per such slot whose `evidence` carries the card when the command names one, the holding lane (the record's `name`) and the held seconds. · failure: none — 슬롯 상태 폴더를 읽지 못하거나 1800초 미만이면 항목이 없어요.
- REQ-4: The plan shall carry for every new attention item a `kind`, a `card` (or none), an `evidence` object, `answer: null`, an `answered_at` line that names what the leader does and a stable `key`.
- REQ-5: The plan shall give two runs on an unchanged ledger, profile and slot state the same new attention items in the same order, held seconds aside.
- REQ-6: The plan shall write no ledger row, no ref, no index and no file for the new items.
- REQ-7: The plan shall start no host program for the new items.
- REQ-8: When a slot record of the state folder does not parse, the plan shall skip that record without failing. · failure: none — 건너뛴 레코드의 신호만 그 라운드에 빠져요.
- REQ-9: The leader round's token rules (`skills/moai/references/internal/loop.md`) shall gain one numbered rule that names the three kinds (`land_gate_local`, `card_check_local`, `slot_stalled`) among the attention items the round reads.
- REQ-10: `skills/moai/workflows/leader.md` shall not exceed 10873 bytes, its measured size at tip 7b54617af1ad, so this SPEC edits no byte of it.

## Acceptance

- AC-1 (REQ-1): 프로필에 `land_gate: "local"`이 줄 N에 있으면 항목 하나가 줄 번호 N과 결정 로그 자리를 담아 나오고, 값이 `"actions"`이거나 줄이 없으면 안 나와요 · verify: `cargo test --locked --offline --test card orchestrate_health::land_gate_local`
- AC-2 (REQ-2): `card_check`가 `actions`이고 이 프로젝트 슬롯이 `check affected --card` 명령을 들고 있으면 슬롯마다 항목이 나오고, `card_check`가 없거나 `local`이면, 또는 명령이 `--card`를 빼면 안 나와요 · verify: `cargo test --locked --offline --test card orchestrate_health::card_check_local`
- AC-3 (REQ-3, REQ-8): 이 프로젝트 슬롯이 1800초 이상 잡고 있으면 카드·레인·경과 초수가 든 항목이 나오고, 1799초 이하면, 다른 프로젝트 슬롯이면, 파싱에 실패한 레코드가 옆에 있어도 나와요 · verify: `cargo test --locked --offline --test card orchestrate_health::slot_stalled`
- AC-4 (REQ-4, REQ-5, REQ-6, REQ-7): 새 항목의 필드가 다 있고, 같은 상태로 두 번 부른 출력이 같고, 홈 스냅숏이 그대로예요 · verify: `cargo test --locked --offline --test card orchestrate_health::items_are_complete_stable_and_read_only`
- AC-5 (REQ-9): `internal/loop.md`의 리더 라운드 토큰 규칙이 세 종류와 읽기 문장을 담아요 · verify: `cargo test --locked --offline --test card leader_round_reads_checks`
- AC-6 (REQ-10): `leader.md`가 10873바이트 이하예요 · verify: `cargo test --locked --offline --test card leader_round_reads_checks`

## Scope

- write: `src/card/health.rs` (신호 세 개, `KINDS` 확장, 슬롯 레코드·프로필 텍스트 읽기)
- write: `src/card/orchestrate.rs` (`health::Input`에 홈 전달, 파일 머리 설명 문장)
- write: `tests/card/orchestrate_health.rs` (신호 테스트, 슬롯·프로필 픽스처)
- write: `tests/card/card_leader_round_reads_checks.rs` (새 파일: `loop.md` 문장과 `leader.md` 바이트 단정)
- write: `tests/card/main.rs` (새 모듈 선언)
- write: `skills/moai/references/internal/loop.md` (읽기 규칙 한 개)
- write: `.moai/specs/SPEC-20261216-leader-round-check-place/spec.md`
- shared (line lease): `skills/moai/references/source-manifest.json` (`loop.md` 해시 갱신)
- read-only: `src/heavy_slot.rs` (`STALLED_AFTER_SECS`, `project_key`, 상태 폴더 모양), `src/profile.rs`, `src/state_root.rs` (프로필 경로)
- forbidden: `skills/moai/workflows/leader.md` (이 SPEC은 한 바이트도 쓰지 않아요), `src/heavy_slot.rs` (고치지 않아요), `.moai/project.yaml`, `src/ops/card.rs`, `src/ledger/**`, `src/card/land/**`

실제 사용자 장부와 HOME은 쓰지 않아요. 테스트는 임시 HOME과 임시 git 프로젝트만 쓰고, 슬롯 상태는 임시 HOME의 `${XDG_CACHE_HOME:-$HOME/.cache}/moai/heavy-slots` 폴더에 `slot-N` 파일 픽스처로 넣어요. 체크는 Mac에서 돌지 않아요 — 체크 결과는 `moai card ci-check`(GitHub Linux)로 만들어요.

## Plan

1. `tests/card/orchestrate_health.rs`에 신호마다 실패하는 픽스처 테스트를 먼저 써요(경계 두 쪽: 1800초 넘음/직전, `actions`/`local`/없음, `land_gate` 줄 있음/없음·값, 프로젝트 키 일치/불일치).
2. `src/card/health.rs`에 슬롯 레코드 읽기(파일 목록 → JSON, `project` 키 일치, held = 장부 시계 − `started_unix`, 파싱 실패 건너뜀)와 프로필 텍스트 스캔(`land_gate` 줄 번호·`card_check` 값)을 더하고 신호 세 개를 `KINDS` 뒤에 붙여요. `orchestrate.rs`는 `health::Input`에 `home`을 하나 더 넘기고 머리 설명을 고쳐요.
3. `skills/moai/references/internal/loop.md` 토큰 규칙에 규칙 하나를 더하고, `tests/card/leader_round_reads_checks.rs`가 그 문장과 `leader.md` 바이트(10873 이하)를 단정해요.
4. `skills/moai/references/source-manifest.json`을 줄 임대(`moai card line-lease`)로 갱신해요.
5. READY는 `moai card ci-check`(GitHub Linux)로 만들고, tier 2라 guard-mutant 줄과 함께 올려요.

## Risks

- 슬롯 레코드는 홀더가 쓰는 중에 읽힐 수 있어요. 파싱에 실패한 파일은 건너뛰고 계획은 실패하지 않아요. 그 파일의 신호만 그 라운드에 빠져요.
- held 계산은 계획의 장부 시계 기준이라 `heavy-slot status`의 벽시계와 몇 초 어긋날 수 있어요. 1800초 경계 테스트가 기준을 고정해요.
- 프로필 스캔은 줄 단위 텍스트라 YAML 별칭·앵커·여러 문서는 못 읽어요. 이 저장소의 프로필은 평이한 줄 나열이라 해당 없고, 값을 못 찾으면 항목이 없을 뿐 거짓 보고는 없어요.
- `KINDS`가 늘어도 기존 `orchestrate_cli.rs`·`orchestrate_health.rs` 픽스처는 슬롯 상태 폴더가 없고 `land_gate` 줄이 없어서 새 신호가 울리지 않아요(기존 테스트 전체로 확인해요).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 신호 계산은 `src/card/health.rs`에 두고 `orchestrate.rs`는 `health::Input`에 `home` 필드 하나만 더해요 | SPEC-20261213 D-1과 같은 이유: `orchestrate.rs`가 이미 800줄이고 건드리는 줄을 최소로 해요 | 필드와 신호 함수를 지워요 |
| D-2 | stalled 기준은 새 상수 없이 `heavy_slot::STALLED_AFTER_SECS`(1800초)를 재사용해요 | 카드 기준의 "stalled이거나 1800초"는 슬롯 제품에서 같은 조건이고, 기준이 한 곳에 있어요 | 기준을 `health.rs` 상수로 옮기는 건 한 줄이에요 |
| D-3 | 슬롯 레코드는 `heavy_slot::status()`를 부르지 않고 상태 폴더의 `slot-N` 파일을 직접 읽어요 | `status`는 벽시계와 죽은 pid 조사(lsof)를 돌려 계획의 "호스트 프로그램 시작 없음"을 깨요; 신호에 필요한 건 `name`·`command`·`started_unix`·`project`뿐이에요 | `status` 기반으로 바꾸려면 읽기 함수만 바꿔요 |
| D-4 | 리더 라운드 문장은 `leader.md`가 아니라 `internal/loop.md` 토큰 규칙으로 가요 | `leader.md` 실측 10873바이트, 한도 10880, 여유 7바이트(`wc -c`, tip 7b54617af1ad, 2026-12-16) | `loop.md` 규칙을 지워요 |
| D-5 | 슬롯 기록의 카드 이름은 `C-<번호>` 모양의 첫 인수로 골라요 | `card land`·`check affected --card` 모두 카드를 인수로 넘겨요 | 근거에서 카드 필드를 빼요 |
| D-6 | 프로젝트 일치는 슬롯 레코드의 `project` 키와 `heavy_slot::project_key` 비교예요 | 슬롯 기록이 만든 키와 같은 함수라 거짓 일치가 없어요 | 비교를 빼면 다른 프로젝트 슬롯까지 항목이 돼요(거절) |

## Interview

- Q1: `SPEC-20261216-leader-round-check-place` revision 1을 승인할까요(D-1 신호는 `health.rs`, D-2 기준 1800초 재사용, D-3 슬롯 파일 직접 읽기, D-4 문장은 `internal/loop.md`, D-5 카드 이름은 첫 `C-` 인수, D-6 `project` 키 비교)? → A: '승인 진행해라' 승인(결정 기록 374행, USER-DECISION 노트 15493)

## Result

- 구현: `src/card/health.rs`에 attention 신호 세 개(`land_gate_local`, `card_check_local`, `slot_stalled`)를 두었어요. 슬롯 레코드는 상태 폴더를 직접 읽어요(D-3) — `heavy_slot::status`는 부르지 않고 lsof·프로세스 점검도 없으며, 파싱에 실패한 레코드는 건너뛰어요(REQ-8). 프로필은 텍스트 스캔으로 `land_gate` 줄 번호와 `card_check` 값을 읽어요. `KINDS`는 7개에서 10개로 늘었고 유닛 테스트 2개가 있어요.
- `src/card/orchestrate.rs`는 `health::Input`에 `home`을 하나 더 넘기고(D-1) 파일 머리 설명 문장 한 개를 고쳤어요.
- `tests/card/orchestrate_health.rs`는 KINDS 10 단정, `profile_text`·`slot_record` 픽스처 헬퍼, AC가 지정한 이름의 신호 테스트 6개와 `items_are_complete_stable_and_read_only` 확장(AC-4)을 담고, `// check-affected: when-changed src/card/health.rs` 지시문을 가요.
- 리더 라운드 문장: `skills/moai/references/internal/loop.md` 토큰 규칙에 규칙 5 "Where checks run."을 넣었어요 — 세 종류를 이름해요(REQ-9, AC-5). `tests/card/card_leader_round_reads_checks.rs`(신규)는 규칙 5 단정 테스트와 `leader.md` 10873바이트 상한 테스트(REQ-10, AC-6)와 when-changed 지시문 2개를 담고, `tests/card/main.rs`는 모듈 선언 한 줄만 더했어요. `leader.md`는 한 바이트도 바뀌지 않았어요(REQ-10).
- 파일명: 첫 파일명 `tests/card/leader_round_reads_checks.rs`는 영역 단어 규칙(tests/areas.toml — 첫 단어가 영역을 정하고 `leader`는 lane 영역)에 걸려 `card_leader_round_reads_checks.rs`로 바꿨어요. 모듈이 card 크레이트 안에 있으려면 첫 단어가 card 영역이어야 해요. AC verify의 `--test card leader_round_reads_checks` 필터는 모듈 경로의 부분 일치라 그대로 유효해요. 체크 결과를 위한 스캔 레지스트리(tools/repo_scans.json, 공유 파일)의 `reads-skills` 항목은 rules에 이 테스트 파일을, test_targets에는 독립 대상이 아니라서 이름을 올리지 않아요(줄 임대로 편집).
- 검증(이 레인이 heavy slot 안 전경으로 직접 실행, 모두 통과): TDD 순서 — 신호 테스트 6종은 구현 전 red(exit 101, 의도한 red만 실패)를 확인한 뒤 구현으로 green이 되었어요. 최종 `cargo test --locked --offline --test card orchestrate_` exit 0, 65 passed. `cargo test --locked --offline --test card leader_round_reads_checks`는 규칙 추가 전 red(exit 101) → 추가 뒤 exit 0, 2 passed. loop.md를 읽는 기존 4 대상(lane_team_names 18, skill_generalization_scan 11, skill_structure 8, token_rules_text 5) exit 0. 영향 추가 확인 `--test card inbox`(8 passed), `--lib card::health`(4 passed), `--test leader_brief_cli`(9 passed), `--test home_write_cli plan_and_preview`(2 passed) 모두 exit 0. `cargo fmt --all`, `git diff --check`, rustfmt --check, `moai package-inspect skills/moai` 모두 exit 0.
- Plan 대비: 4단계(source-manifest 줄 임대 갱신)는 불필요해서 하지 않았어요 — 매니페스트의 `references/internal/loop.md` 항목(source-manifest.json 261행)은 provenance(kind·template_id·adoption·reason)만 담고 해시·크기가 없어 바꿔 넣을 해시가 없고, `tests/source_manifest_facts.rs`가 항목이 sha256을 안 담는다고 고정해요. 나머지 단계는 그대로예요.
- 구현 편차(계약 유지): 값 파싱은 쉼표 제거를 따옴표 제거 앞으로 해요 — 계약 문구 순서대로면 계약 예시 `"actions",`가 발화하지 못하고, 유닛 테스트가 JSON·bare·쉼표·부분단어 경계를 고정해요. 프로필이 아예 없는 프로젝트는 plan이 실행을 거절해 자식 테스트로 도달 불가라 파일-없음 경로는 health.rs 유닛 테스트 `a_missing_profile_or_slot_folder_gives_no_item`이 증명해요. 픽스처 프로젝트 경로는 canonicalize해요(macOS /var와 /private/var). `slot_stalled`의 reason은 이동하는 초수 대신 임계값을 이름해요(REQ-5 두 계획 동일, 초수는 evidence.held_secs에만).
- not_run: `moai check affected --card` 로컬 실행(카드 규칙상 Mac에서 금지 — 체크 결과는 `moai card ci-check`가 GitHub Linux에서 만들어요), cargo clippy(실행 중이며 결과는 READY 단계에서 확인), 크기 테스트의 +1바이트 뮤턴트(leader.md가 카드 예약 범위 밖이라 뮤턴트를 범위 안에서 만들 수 없어요 — READY guard-mutant 줄에 사유로 남겨요; 규칙 테스트의 red 방향은 구현 전 red run exit 101로 입증됐어요).
- 커밋: 2fd9b51041(SPEC draft) → 8559cf4a29(사용자 승인 전사) → 0cb217ab17(신호+픽스처) → fd6b4cfea4(loop.md 규칙+문서 테스트), 브랜치 `SPEC-20261216-leader-round-check-place`.
