---
id: SPEC-20261208-heavy-slot-followup
title: "heavy slot 후속: 프로세스 트리 재사용, 대기 표시, 15분 짧은 실행 상한, nextest 기본 시간 제한"
status: approved
revision: 1
created: 2026-12-08
parent: SPEC-20261205-heavy-slot-guards
approval: {by: user, at: 2026-12-08, basis: "리더 결정 노트 13572(사용자 직접 승인, 결정 로그 88): 사용자가 리더 창의 선택 질문에서 승인을 골랐어요. stalled 판정은 쥔 시간 30분만 보고 표시만 하며, D-2 그대로예요. 노트가 이름 부른 digest는 이 개정 1의 moai spec show 실측값과 같아요.", digest: "sha256:2ce6a1481fa21b62a1e03b6f0789468d6c7ba8960e7c4ea920951b8c6be38803"}
---

# heavy slot 후속: 프로세스 트리 재사용, 대기 표시, 15분 짧은 실행 상한, nextest 기본 시간 제한

## Intent

`SPEC-20261205-heavy-slot-guards`(승인됨, rev 1)가 정한 슬롯 가드 중 한 번에 끝나지 않은 부분을 닫아요. 슬롯을 쥔 프로세스의 자식이 환경 변수를 잃으면(`env -i`, 비운 환경의 도구) 자기 조상이 쥔 슬롯 앞에서 줄을 서서 영원히 기다릴 수 있어요. 줄을 선 쪽은 누가 슬롯을 쥐고 있는지 모르고, `heavy-slot status`는 줄 선 호출자를 보여 주지 않아요. 짧은 실행 칸에는 시간 상한이 없고, `cargo nextest run`을 그냥 부르면 멈춘 테스트를 끊는 제한이 없어요. 이 SPEC은 이미 만들어 둔 변경을 요구사항과 기준으로 적어서, 프로세스와 슬롯 관문을 건드리는 티어 2 변경이 승인된 SPEC 위에서 착륙하게 해요.

조사로 읽은 사실(2026-12-08, 코드와 실행):

- 자식에게 슬롯을 물려주는 길은 `MOAI_HEAVY_SLOT_FD=<fd>:<경로>`뿐이었어요(`src/heavy_slot.rs`의 `inherited`). 환경이 비면 그 길이 끊겨요. 부모 SPEC REQ-2는 환경을 물려받은 자식까지만 말해요.
- 슬롯 기록(`slot-N`의 JSON)에는 쥔 쪽의 `pid`와 `started_unix`가 있어서, 호출자의 조상 중에 그 pid가 있는지 보면 환경 없이도 같은 트리인지 알 수 있어요.
- 슬롯 기록, summary의 `slot_wait=`, `flow-measure`의 대기 p50·p90은 이미 팁에 있어요(부모 SPEC REQ-1). 이 SPEC은 그걸 바꾸지 않아요.

## Docs

- 슬롯을 쥔 명령이 띄운 프로세스가 환경을 비운 채 같은 슬롯 폴더에 `heavy-slot-acquire`를 불러도 줄을 서지 않아요. 줄에는 `heavy-slot: <이름> reuses slot <n> it inherited`가 나와요. 예: `env -i moai heavy-slot-acquire --max 1 --name inner --dir <폴더> -- true`를 같은 폴더의 슬롯을 쥔 명령 안에서 부르면 바로 돌아요.
- 10분 넘게 줄을 선 호출자는 가장 오래 쥔 슬롯을 한 줄로 말해요: `heavy-slot: waited <초>s for a slot; the longest holder is <이름> in slot <n>, held <초>s (pid <pid>, <프로그램>)`. 프로그램 이름만 나오고 인자는 나오지 않아요. 같은 줄이 10분마다 다시 나와요. 쥔 시간이 30분 이상이면 줄 끝에 `; it may be stalled`가 붙어요.
- `moai heavy-slot-status`는 줄 선 호출자를 `waiting`(`pid`, `wait_secs`, `max`)으로, 30분 이상 쥔 슬롯의 `stalled`를 보여 줘요.
- `heavy-slot-acquire --short`로 쥔 슬롯의 실행은 `--time-limit 0`이나 더 긴 값을 줘도 15분에서 끝나요(종료 코드 124). 주 폴더의 실행은 그대로예요.
- `.config/nextest.toml`의 기본 프로필이 60초 간격으로 열 번(10분) 넘게 걸리는 테스트를 끊어요.

## Interview

- Q1: 짧은 실행 칸의 시간 상한은? → A: (사용자 선택, 2026-12-05, 이 변경의 카드 기준에 기록) 15분.
- Q2: 이 SPEC의 승인은? → A: (대기) 리더가 digest를 읽어 사용자에게 받아요. 승인 줄은 그 뒤에만 들어가요.

## Non-goals

- 슬롯 밖의 `cargo test`, `cargo nextest`, `cargo clippy`, `cargo build`를 감싸거나 거절하는 일: `SPEC-20261206-load-control` rev 1이 기록만 허용하고 감싸기·거절은 SPEC 승인 먼저라고 했어요(카드의 그 기준은 철회했어요).
- 1분 load 관문과 슬롯 수 자동 조정: 이미 착륙했어요.
- 자식이 부모를 잃고 다른 프로세스에 입양되는 경우(이중 fork)를 트리 규칙으로 잡는 일: 그런 호출자는 예전처럼 줄을 서요.
- 부모 SPEC D-3의 "CPU 0%와 살아 있는 자식 없음" 판정: 이 SPEC의 `stalled`는 쥔 시간만 봐요(D-2).
- 슬롯 파일 형식, 쥔 시간 상한(`--time-limit`), 죽은 pid 정리의 변경.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a process asks for a slot of a folder whose held slot names a live pid that is an ancestor of the asking process (at most 64 parent steps up), the heavy slot shall hand the asking process that held slot at once as an inherited slot, even when the asking process has lost `MOAI_HEAVY_SLOT_FD`.
- REQ-2 (REQ-1): IF the held slot's pid is not an ancestor of the asking process, is not alive, or the climb meets an unreadable parent, a loop or pid 1, THEN the heavy slot shall queue the asking process as it does today.
- REQ-3: When a caller has waited 10 minutes in the queue, the heavy slot shall print, at that time and after each further 10 minutes, one line that names the slot held the longest with its holder's name, slot, held seconds, pid and program name. · failure: none — a held slot without a readable record gives no line and the wait goes on.
- REQ-4: The slot line shall leave out the arguments of the holder's command. · failure: none — only the program's own name is read from the record.
- REQ-5: The status of the heavy slot shall list each caller in the queue with its pid, the seconds it has waited and the end of its slot range under `waiting`.
- REQ-6: The status of the heavy slot shall mark a held slot as stalled once it has been held 30 minutes. · failure: none — a hold time that cannot be read is not marked.
- REQ-7: When a run starts from the short-run folder, the heavy slot shall end it at 15 minutes at the latest, also when it asked for no limit or a longer one. · failure: none — a shorter limit stays as asked and a run from the main folder keeps its own limit.
- REQ-8: The default nextest profile shall end a test that runs past ten periods of sixty seconds.
- REQ-9: The slot file protocol, the wait and hold seconds of a slot record, the `slot_wait=` word of the check summary, the load rule and the hold-time limit shall stay as they are. · failure: none — a change to any of them belongs to its own SPEC.

## Acceptance

- AC-1 (REQ-1, REQ-2): 환경을 비운 안쪽 호출이 슬롯을 쥔 명령의 자식이면 줄을 서지 않고 슬롯을 다시 쓰며, 같은 폴더의 슬롯을 쥔 명령과 아무 관계 없는 호출은 환경이 없을 때 줄을 서요. 조상 탐색은 상한과 루프와 pid 1에서 끝나요 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli --lib -E 'test(/a_nested_caller_that_lost/) | test(/a_caller_outside_the_holders_tree/) | test(/reentry_tests/)'`
- AC-2 (REQ-3, REQ-4): 줄을 오래 선 호출자가 가장 오래 쥔 슬롯의 이름·슬롯·쥔 초·pid·프로그램 이름 한 줄을 말하고 쥔 명령의 인자는 하나도 말하지 않아요 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli --lib -E 'test(/a_long_queue_names/) | test(/the_long_wait_line_names/)'`
- AC-3 (REQ-5, REQ-6): status가 줄 선 호출자의 pid·대기 초·범위 끝을 `waiting`에 담고, 쥔 시간이 30분 미만이면 `stalled`가 거짓이고 이상이면 참이에요 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli --lib -E 'test(/status_lists_the_queued_callers/) | test(/a_slot_held_long_is_marked_stalled/) | test(/a_waiting_files_wait_comes_from/)'`
- AC-4 (REQ-7): `--short` 실행이 `--time-limit 0`을 줘도 상한에서 124로 끝나고 주 폴더의 같은 실행은 끊기지 않아요 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli --lib -E 'test(/a_short_run_ends_at_the_short_cap/) | test(/a_short_run_never_runs_past/)'`
- AC-5 (REQ-8): `.config/nextest.toml`의 `[profile.default]`가 `slow-timeout = { period = "60s", terminate-after = 10 }`이고 `fast`·`slow` 프로필의 더 짧은 제한은 그대로예요 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli the_default_nextest_profile_ends_a_hung_test`
- AC-6 (REQ-9): 기존 슬롯 테스트 묶음이 그대로 통과해요 · verify: `moai check affected --card <base>..<head>`
- AC-7 (REQ-1, REQ-7): 위험 경로(프로세스를 띄우고 끊는 길)는 throwaway 폴더에서 직접 돌려요: 환경을 비운 안쪽 호출의 재사용(종료 0)과 `--short --time-limit 0`으로 돌린 매달린 자식의 상한 종료(124, 남은 프로세스 없음) · verify: READY에 명령·관찰·종료 코드를 적어요
- AC-8: 줄 선 대기 p90이 기준 521초보다 줄었는지 마지막 READY에 `moai flow-measure --hours 24`의 `slot_wait` 값으로 적어요 · verify: `moai flow-measure --hours 24`

## Scope

- write: `.moai/specs/SPEC-20261208-heavy-slot-followup/spec.md`
- write: `src/heavy_slot.rs`, `tests/heavy_slot_cli.rs`, `.config/nextest.toml`
- write (`card line-lease`로 한 줄씩, 바로 돌려줘요): `tools/repo_scans.json`
- read-only: `src/main.rs`, `tests/common/mod.rs`, `tests/repo_scans_table.rs`, `tests/cargo_env_developer_dir.rs`
- forbidden: `src/hook`, `CLAUDE.md`, `.moai/project.yaml`

## Plan

1. 슬롯을 쥔 프로세스의 자식이 환경을 잃은 재현 테스트를 먼저 써서 구현 전에 실패하는 것을 봤어요(RED): 막힌 안쪽 호출이 종료 7로 끊겼어요.
2. `src/heavy_slot.rs`에 조상 탐색(`ppid_of`, `is_ancestor`, `ancestor_held`)을 더하고, `hold_ordered`가 환경으로 물려받은 슬롯이 없을 때만 그걸 불러요. 물려줄 파일 기술자가 없으면 자식에게 환경 변수를 내보내지 않아요.
3. 줄 선 호출자의 긴 대기 줄(`long_wait_line`), status의 `waiting`과 `stalled`, `--short` 슬롯의 15분 상한(`run_limit`)을 더하고 디버그 빌드의 `MOAI_TEST_MACHINE`에 `long_wait_secs`와 `short_limit_secs`를 더해 테스트가 10분·15분을 기다리지 않게 해요.
4. `.config/nextest.toml`의 기본 프로필에 `slow-timeout`을 더하고 값을 테스트로 고정해요. 그 테스트가 파일을 읽으므로 `tools/repo_scans.json`의 `reads-root-files` 스캔에 이름을 올려요.
5. 이름 붙인 테스트만 heavy 슬롯에서 돌리고, 카드 체크는 한 번(`--card`, 감싸지 않고)만 돌려요. 티어 2라서 READY에 `guard-mutant:` 줄(트리 연결 제거, 조상 확인 우회, 상한 무력화)과 throwaway 실행을 실어요.
6. 이 SPEC은 코드와 테스트를 먼저 커밋한 뒤 착륙 사전 점검이 SPEC 없음으로 멈춰서 같은 변경을 그대로 적어 넣었어요. 코드는 더 바꾸지 않아요.

## Risks

- 프로세스 트리 규칙은 pid로 조상을 판정해요. 쥔 슬롯의 pid가 호출자의 조상이면 그 슬롯을 쓰므로, 트리 안의 호출 하나가 슬롯을 하나 더 쓰는 것처럼 보이지 않고 같은 슬롯을 나눠 써요. 트리 밖 호출은 가로채지 못해요(AC-1의 반대편 테스트와 `is_ancestor` 우회 뮤턴트가 그걸 지켜요).
- 부모를 잃은 자식(이중 fork)은 규칙 밖이라 예전처럼 줄을 서요. 교착이 남을 수 있고, `waiting`과 긴 대기 줄이 그걸 눈에 보이게 해요.
- 부모 pid를 읽는 길은 macOS(`proc_pidinfo`)와 Linux(`/proc`)가 달라요. 이 변경은 Mac에서만 실행했고 Linux와 Windows는 컴파일 검사(clippy)까지만 봤어요.
- `stalled`는 쥔 시간만 봐서, 일을 하는 긴 실행도 30분이 지나면 표시돼요. 부모 SPEC D-3의 CPU·자식 판정이 없어서 오탐이 있을 수 있고, 표시만 하고 아무것도 끊지 않아요.
- 15분 상한은 짧은 칸의 실행을 실제로 끊어요(종료 124). 짧은 칸에 긴 실행을 넣는 호출은 끊겨요. 주입 없는 실제 15분은 기다려 보지 않았어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 트리 규칙은 쥔 슬롯 기록의 pid가 호출자의 조상일 때만 슬롯을 물려줘요(최대 64단계, 파일 기술자는 넘기지 않아요) | 구현 레인의 판단, 승인으로 확인. 환경이 없는 호출도 같은 트리임을 증명할 길이 pid뿐이에요 | `hold_ordered`에서 `ancestor_held` 호출을 지워요 |
| D-2 | 대기 줄은 10분, `stalled` 표시는 쥔 시간 30분이고 CPU와 자식은 보지 않아요 | 구현 레인의 판단, 승인으로 확인. 부모 SPEC D-3의 30분은 따르고 CPU·자식 판정은 이 SPEC 밖이에요(Non-goals) | 상수 `LONG_WAIT_SECS`, `STALLED_AFTER_SECS`를 바꾸거나 표시를 지워요 |
| D-3 | 짧은 실행 칸의 상한은 15분이고 요청된 값이 더 길거나 0이어도 15분이에요 | 사용자 선택(2026-12-05, 이 변경의 카드 기준에 기록) | `SHORT_TIME_LIMIT`을 키우거나 `run_limit`의 덮어쓰기를 지워요 |
| D-4 | nextest 기본 프로필은 60초 간격 10번이에요(`fast` 60초 5번, `slow` 60초 3번 프로필은 그대로) | 구현 레인의 판단, 승인으로 확인. 기본 프로필만 비어 있었어요 | `[profile.default]`의 `slow-timeout`을 지워요 |
