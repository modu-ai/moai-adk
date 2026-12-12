---
id: SPEC-20261208-hook-kill-by-name
title: "The Bash boundary hook refuses ending processes by name or pattern in a lane session"
status: approved
revision: 3
created: 2026-12-08
branch: card/hook-kill-by-name-rev3-20261208
approval: {by: user, at: 2026-12-08, basis: "리더의 USER-DECISION 노트 13573(결정 로그 89)과 13581(결정 로그 95·96, 2026-12-08 10:0x KST): 사용자가 틈 넷과 감싼 찾기 명령(sudo·env·timeout)까지 넣고 승인하기로 골랐어요(리비전 3, 리비전 2의 digest를 대체해요). 승인 digest는 리더가 head 9ece5162bd1a086851d6e4c68c212794e73d6853의 spec.md로 `moai spec show`를 돌려 읽고 결정 로그 96과 노트에 적은 값이고 작성 레인이 같은 head에서 같은 값을 다시 읽어 옮겨 적었어요.", digest: "sha256:9f79ec706398d0fa96d6a6070eec53d2ae963f630e39aa4490bb82559f5c54f5"}
---

# The Bash boundary hook refuses ending processes by name or pattern in a lane session

## Intent

레인(자기 워크트리에서 일하는 세션)은 테스트가 띄운 자식 프로세스를 정리하다가 `pkill -TERM -f 'sleep 300'` 같은 명령을 쓴 적이 있어요(2026-12-08 새벽, 한 레인 세션). 이름이나 패턴으로 프로세스를 끝내는 명령은 같은 기계에서 도는 다른 세션과 테스트의 프로세스에도 닿을 수 있어요. 레인 규칙("강제 삭제나 프로세스 종료 없음")은 문서에만 있고, `moai hook bash-boundary`는 지금 이런 명령을 막지 않아요(`src/hook_bash_boundary.rs`에는 `pkill`·`killall`을 읽는 곳이 없어요).

이 SPEC은 Bash 경계 훅에 판정 한 가지를 더해요: 자기 워크트리에서 일하는 세션이 `pkill`, `killall`을 쓰거나, `kill`의 피연산자를 `pgrep` 같은 찾기 명령의 결과로 채우거나, `xargs kill`을 쓰면 호출을 거절하고, "이 세션의 명령이 직접 기록한 pid만 끝내라"고 알려 줘요. 판정은 더 엄격해지는 방향으로만 바뀌고, 지금 통과하는 다른 명령은 그대로 통과해요.

리비전 2(바뀐 이유): 리비전 1(승인 digest `sha256:15b5b4a215b0…`)의 REQ-5와 AC-5는 거절마다 훅이 기록 한 줄을 남긴다고 썼지만, 훅 진입점은 읽지 못한 입력만 기록해서(`src/hook_entry.rs`) 그런 기록이 없어요. 두 줄을 "거절이 아무것도 쓰지 않는다"로 바꿨고(D-6), 기능 범위는 그대로예요.

리비전 3(바뀐 이유): 리비전 2를 구현한 슬라이스의 리뷰와 푸시 뒤 자동 보안 리뷰가 승인된 범위 밖의 틈을 넷 짚었고, 사용자가 넷 모두 넣기로 했어요(2026-12-08 결정 로그 89). 리비전 2의 승인 digest는 `sha256:c1b1d3b398b4…`이고, 이 리비전은 사용자가 새 digest로 승인하기 전까지 승인되지 않았어요(Interview Q6). 넷은 이래요. 다섯째로, 찾기 명령을 `sudo`·`env`·`timeout` 같은 감싸는 명령으로 감싼 치환(`kill $(sudo pgrep x)`)도 사용자가 넣기로 해서(결정 로그 95) REQ-2에 한 줄을 더했어요(AC-16).

1. `xargs` 아래 `pkill`·`killall`: 리비전 2의 REQ-1은 `xargs`가 감싸는 `pkill`을 거절한다고 썼지만 코드는 `xargs kill`만 읽어요(`src/hook_bash_boundary.rs`의 `xargs`는 `kill` 말고는 통과시켜요). 이 줄은 코드를 SPEC에 맞추는 것이에요(REQ-1, D-7).
2. `parallel`·`find -exec`: `parallel`은 안쪽 명령을 읽지 않아서 `parallel pkill`과 `parallel kill`이 통과하고, `find -exec`는 `pkill`·`killall`은 이미 거절하지만 `kill`은 통과시켜요. 감싸는 명령 목록에 둘을 더하고, `kill`은 `xargs`처럼 먹이가 무엇이든 거절해요(REQ-1, REQ-3, D-7).
3. 찾기 명령의 결과를 담은 변수 pid(`p=$(pgrep x); kill $p`): 같은 명령 텍스트 안에서만 따라가요(REQ-9, D-8).
4. `kill 0`, `kill -1`, 음수 pid: 프로세스 그룹이나 모든 프로세스를 겨냥해서 이름으로 찾지 않아도 같은 기계의 다른 세션에 닿아요(REQ-10, D-9).

| 명령 모양 | 레인 세션에서 지금 → 이 SPEC |
| --- | --- |
| `pkill …`, `killall …` | 통과 → 거절 |
| `kill $(pgrep -f x)`, ``kill `pidof x` ``, `kill $(ps … \| awk …)` | 통과 → 거절 |
| `pgrep -f x \| xargs kill` | 통과 → 거절 |
| `pgrep x \| xargs pkill`, `parallel pkill ::: x`, `parallel kill ::: 1 2`, `find … -exec kill {} \;` | 통과 → 거절 (`find … -exec pkill`은 이미 거절) |
| `p=$(pgrep x); kill $p`, `for p in $(pgrep x); do kill "$p"; done` | 통과 → 거절 |
| `kill 0`, `kill -9 -1`, `kill -- -123`, `kill -- -$pgid` | 통과 → 거절 |
| `kill 12345`, `kill "$pid"`, `kill $(cat target/x/pid)` | 통과 → 통과 |
| 주 체크아웃의 세션, 일반 폴더, MoAI 프로젝트가 아닌 곳의 어떤 명령 | 통과 → 통과 |

### Sources

- `docs/later.md`의 2026-12-08 03:05 KST 줄: 레인이 `pkill -TERM -f 'sleep 300'`으로 테스트 자식을 정리했고, 원인은 레인 세션에서 `pkill`·`killall`·`kill $(pgrep …)`을 거절하는 가드가 없는 것이에요.
- 코드, 기준 NeXT `a179a70d21`의 `src/hook_bash_boundary.rs`: 판정 종류 `Class`(46행, `delete-outside`, `git-state`, `protected-ref`, `hook-skip`, `unreadable`)와 거절 문구 `Class::reason`, 명령을 단어로 나누고 감싸는 명령(`env`, `sudo`, `nohup`, `timeout`, `xargs`, 셸 문자열, `eval`, `moai … --`)을 풀어 읽는 걷기 `Walker::simple`, 걷기를 시작할지 정하는 `needs_walk`와 낱말 표 `TRIGGERS`(316~368행), 세션의 체크아웃을 찾는 `World::own`과 `Checkout::primary`(372~449행), 이름이 같은 감싸는 명령을 읽는 `xargs`(3644행). `src/hook_engine.rs`는 `git-state`와 `protected-ref` 거절만 좁은 조건에서 풀어 주므로(730행 부근) 새 종류는 풀리지 않아요.
- 리비전 3, 코드 기준 NeXT `598a3f72d5`의 같은 파일(읽은 날 2026-12-08): `xargs`(3703행)는 `kill`만 거절하고 그 밖의 명령 낱말은 통과시켜요. `Walker::simple`의 `"parallel"` 갈래(2178행)는 `RUNNERS`나 확장 낱말만 읽을 수 없음으로 처리하고 안쪽 명령 낱말은 보지 않아요. `find`(2532행)의 `-exec`·`-execdir`·`-ok`·`-okdir` 갈래(2594행)는 안쪽 명령을 `simple`로 다시 걸어서 `pkill`·`killall`은 이미 거절되고 `kill`은 `kill` 갈래(2167행)가 치환만 보고 통과시켜요. `kill` 갈래는 피연산자의 낱말 모양을 보지 않아서 `0`, `-1`, `-123`과 `-$pgid`를 통과시켜요. `State`(1496행)에는 변수의 내용을 담은 칸이 git 환경 변수용 하나뿐이라(`git_env`) 찾기 명령의 결과를 담은 변수는 어디에도 남지 않아요. `command_words`(644행)는 `sudo`, `env`, `timeout`을 벗기지 않아서 코드를 읽으면 `kill $(sudo pgrep x)`도 통과해요(실행으로 확인하지 않았어요. 사용자가 이 틈도 넣기로 해서 REQ-2에 한 줄을 더했어요, 결정 로그 95). 위 줄 번호와 동작은 코드를 읽은 결과이고, 리비전 3 구현의 첫 테스트(RED)가 실행으로 확인해요.
- 공식 hooks 문서는 이 슬라이스에서 다시 읽지 않았어요. 거절 객체의 모양은 이 모듈이 지금 내는 `PreToolUse` deny 객체와 같다는 것만 써요(읽은 시각과 해시는 승인 전에 기록해야 하는 **미확인** 항목이에요).
- **미확인**: 실제 레인 세션이 이 명령들을 어떤 모양(`kill -9 -- -$pgid`, `kill $(jobs -p)` 등)으로 더 쓰는지는 모아 보지 않았어요. 아래 Non-goals가 그 경계예요.

## Non-goals

- 숫자 pid 하나를 직접 쓰는 `kill 12345`, 변수(`kill "$pid"`)나 파일 내용(`kill "$(cat <pidfile>)"`)을 피연산자로 쓰는 `kill`. 기록한 pid를 끝내는 허용된 길이라서 판정하지 않아요. 단 변수가 찾기 명령의 결과를 담고 있으면(REQ-9) 판정해요.
- `kill $(jobs -p)`. 이름으로 찾지 않는 형태이고 필요하면 따로 다뤄요. (`kill 0`, `kill -1`, 음수 pid는 리비전 3에서 REQ-10으로 들어왔어요.)
- 찾기 명령을 셸 문자열로 감싼 치환(`kill $(sh -c 'pgrep x')`), `find -exec sh -c 'kill …'`이나 `xargs sh -c 'kill …'`처럼 셸 문자열 안에서 끝내는 형태, 변수를 파일에 썼다가 다시 읽는 흐름, 서로 다른 Bash 호출에 걸친 변수. 이번 리비전에서도 사용자가 고른 넷 밖이라 새로 판정하지 않고(지금의 판정은 그대로예요), 위험 R-2에 남겨요.
- 주 체크아웃에서 도는 세션(리더), MoAI 프로젝트가 아닌 폴더, Bash 이외의 도구, Windows의 `taskkill`.
- 프로세스를 찾기만 하는 명령(`pgrep`, `pidof`, `ps`, `lsof`, `fuser`)과 `wait`, `kill -l`.
- 훅 설치와 settings 항목, 다른 판정 종류의 문구와 판정, `src/hook_engine.rs`.

## Requirements

<!-- This SPEC makes a check that blocks a tool call stricter: a violation is a deny, never an ask or an allow. -->
- REQ-1: IF a Bash command of a session whose checkout is a linked worktree of a MoAI project runs `pkill` or `killall`, whether bare or behind a program that runs another command (`env`, `sudo`, `doas`, `nohup`, `nice`, `timeout`, `command`, `exec`, a shell string, `eval`, `xargs`, `parallel`, the command of `find` after `-exec`, `-execdir`, `-ok` or `-okdir`, `moai … --`), THEN the hook `moai hook bash-boundary` shall deny the call with the class `process-kill`.
- REQ-2: IF a Bash command of such a session runs `kill` and one of its operands is a command substitution, a backtick substitution or a process substitution that runs `pgrep`, `pidof`, `ps`, `lsof` or `fuser` as the command word of any of its commands, also when the finding command stands behind `sudo`, `doas`, `env`, `nohup`, `nice`, `timeout`, `command`, `exec` or `time` (with their options and assignments), THEN the hook shall deny the call with the class `process-kill`.
- REQ-3: IF a Bash command of such a session runs `xargs`, `parallel` or `find` with `-exec`, `-execdir`, `-ok` or `-okdir`, with `kill` as the command it runs, THEN the hook shall deny the call with the class `process-kill`.
- REQ-4: When the hook denies under REQ-1, REQ-2, REQ-3, REQ-9 or REQ-10, the hook shall begin the reason with `moai-boundary/process-kill:`, name the cause, name the one allowed way (end only a pid that a command of this session recorded, for example `kill "$(cat <pidfile>)"`) and keep it under 600 bytes, with no byte of the command text in it · failure: none — the reason is fixed text per class.
- REQ-5: When the hook denies under REQ-1, REQ-2, REQ-3, REQ-9 or REQ-10, the hook shall write no file under HOME or in the project, as the denials of its other classes write none · failure: none — the hook writes nothing, so no write can fail.
- REQ-6: The hook shall judge nothing it does not judge today for a command of a session in the primary checkout, in a folder without a MoAI project and for every command in a linked-worktree session that has none of the forms of REQ-1, REQ-2, REQ-3, REQ-9 and REQ-10, among them `kill` with a literal pid, with a variable that holds no finder's result or with `$(cat <file>)`.
- REQ-7: IF the command text cannot be split into commands or a command word is decided by an expansion, THEN the hook shall apply the class `unreadable` as today.
- REQ-8: The class `process-kill` shall add no command that the hook reads as `unreadable` and does not read as such today.
- REQ-9: IF the text of a Bash command of such a session first makes a name hold the result of a finding command and then runs `kill` with an operand that expands that name (`$name`, `${name}`, `${name[@]}` or any other `${name…}` form, quoted or not), THEN the hook shall deny the call with the class `process-kill`. A name holds a finder's result when it is assigned (also `export`, `declare`, `typeset`, `local`, `readonly`, an array assignment and `+=`), or listed by `for` or `select`, or filled by `read`, `mapfile` or `readarray`, from a source that runs `pgrep`, `pidof`, `ps`, `lsof` or `fuser` as the command word of any of its commands in the sense of REQ-2 (a substitution, a backtick substitution, a process substitution, a here-string, or the pipe from the command just before it), or from a word that expands a name that already holds such a result. A name that holds a result keeps it to the end of the same command text, also inside the shell strings and substitutions that follow; the hook never lets a later assignment release it, and it never carries a name from one Bash call to the next.
- REQ-10: IF a Bash command of such a session runs `kill` with an operand that is `0`, or `-` followed by digits only, or `-` followed by an expansion, THEN the hook shall deny the call with the class `process-kill`. The operands are the words after `kill` without its signal: the first word is the signal when another word follows it, `-s`, `-n` and `--signal` take the next word as the signal, every word after `--` is an operand, and `kill -l` and `kill -L` have no operand to judge.

## Acceptance

- AC-1 (REQ-1, REQ-4): in a temporary MoAI project with a linked worktree as the session folder, each of `pkill -f x`, `killall node`, `sudo pkill x`, `env A=1 pkill x`, `timeout 5 killall x`, `sh -c 'pkill x'`, `nohup pkill x &` and `moai heavy-slot-acquire --name a -- pkill x` prints one deny object whose reason starts with `moai-boundary/process-kill:`, is under 600 bytes, names `kill "$(cat <pidfile>)"` and holds no byte of the command · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^kill_ac1_/)'`
- AC-2 (REQ-2): in the same setting, each of `kill $(pgrep -f x)`, ``kill `pidof x` ``, `kill -9 $(ps aux | awk '{print $2}')`, `kill $(lsof -t -i :80)`, `kill $(fuser x 2>/dev/null)` and `kill -TERM "$(pgrep x)"` is denied with the class `process-kill` · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^kill_ac2_/)'`
- AC-3 (REQ-3): `pgrep -f x | xargs kill` and `xargs -n1 kill -9 < pids` are denied with the class `process-kill` · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^kill_ac3_/)'`
- AC-4 (REQ-6): in the same setting `kill 12345`, `kill -TERM 12345`, `kill "$pid"`, `kill $(cat target/x/pid)`, `kill %1`, `pgrep -f x`, `ps aux`, `wait`, `kill -l` and `echo pkill` get no denial from the entry, and neither do `pkill x` and `kill $(pgrep x)` in a session whose folder is the primary checkout or a plain folder, and in a project without `.moai/project.yaml` · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^kill_ac4_/)'`
- AC-5 (REQ-5): a denial under each of REQ-1, REQ-2 and REQ-3 leaves every file of the temporary HOME, the project and its worktrees as it was (the same paths and sizes before and after), with stderr empty · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^kill_ac5_/)'`
- AC-6 (REQ-7): `pkill` spelled by an expansion (`$cmd x`, `"$(echo pkill)" x`) is judged as `unreadable` as before, and no command that was readable before becomes `unreadable` · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^kill_ac6_/)'`
- AC-7 (REQ-1, REQ-6): the earlier targets of the Bash boundary pass unchanged · verify: `cargo nextest run --test hook_bash_boundary_cli --test hook_conformance_cli --test hook_latency_cli`
- AC-8 (REQ-1…REQ-10): the SPEC itself passes the spec check · verify: `moai spec check SPEC-20261208-hook-kill-by-name`
- AC-9 (REQ-1, REQ-4): in the same setting as AC-1, each of `pgrep -f x | xargs pkill`, `xargs -n1 killall < names`, `parallel pkill ::: x y`, `parallel -j2 killall ::: a b`, `find . -name x -exec pkill y \;` and `find /tmp -execdir killall y {} +` prints one deny object of the class `process-kill` whose reason has the shape AC-1 names · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^kill_ac9_/)'`
- AC-10 (REQ-3, REQ-4): in the same setting each of `parallel kill ::: 1 2`, `parallel -j1 kill -9 {} ::: 1 2`, `find /proc -maxdepth 1 -exec kill {} \;`, `find . -name x -execdir kill {} +` and `find . -ok kill {} \;` is denied with the class `process-kill`, whatever feeds it · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^kill_ac10_/)'`
- AC-11 (REQ-9): in the same setting each of `p=$(pgrep -f x); kill $p`, `pids=($(pgrep x)); kill "${pids[@]}"`, `for p in $(pgrep x); do kill "$p"; done`, `pgrep x | while read p; do kill $p; done`, `read p < <(pgrep x); kill $p`, `export P=$(pidof x) && kill -9 "$P"`, `a=$(pgrep x); b=$a; kill $b`, `p=$(pgrep x); p=1; kill $p` and `sh -c 'p=$(pgrep x); kill $p'` is denied with the class `process-kill` · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^kill_ac11_/)'`
- AC-12 (REQ-6, REQ-9): in the same setting `p=$(cat target/x/pid); kill $p`, `p=$!; kill "$p"`, `p=$(pgrep x); echo $p`, `p=$(pgrep x); q=1; kill $q`, `p=$(pgrep x); kill 12345`, `kill $p` with no assignment in the text and `pgrep x | while read p; do echo $p; done` get no denial from the entry · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^kill_ac12_/)'`
- AC-13 (REQ-10, REQ-4): in the same setting each of `kill 0`, `kill -9 0`, `kill -1`, `kill -9 -1`, `kill -TERM -1`, `kill -s KILL -1`, `kill -n 9 0`, `kill -- -123`, `kill -9 -- -123`, `kill -- -$pgid` and `kill -9 -"$pgid"` is denied with the class `process-kill` · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^kill_ac13_/)'`
- AC-14 (REQ-6, REQ-10): in the same setting `kill -9 12345`, `kill -0 12345`, `kill -s TERM 12345`, `kill -n 9 12345`, `kill -$sig 12345`, `kill -l`, `kill -L`, `kill -l 9`, `kill "$pid"`, `kill -9 "$pid"`, `kill %1` and `kill -9 %1` get no denial from the entry, and neither do `kill 0` and `kill -9 -1` in a session whose folder is the primary checkout or a plain folder, and in a project without `.moai/project.yaml` · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^kill_ac14_/)'`
- AC-15 (REQ-5, REQ-7, REQ-8): a denial under each of REQ-9 and REQ-10 and under the new forms of REQ-1 and REQ-3 leaves every file of the temporary HOME, the project and its worktrees as it was with stderr empty, and `$cmd x` and `"$(echo pkill)" x` are still judged `unreadable` while no form of AC-9 to AC-14 is judged `unreadable` · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^kill_ac15_/)'`
- AC-16 (REQ-2, REQ-6): in the same setting each of `kill $(sudo pgrep x)`, `kill $(env A=1 pidof x)`, `kill $(timeout 5 pgrep x)`, ``kill `nice ps aux` ``, `kill $(nohup lsof -t -i :80)`, `kill -9 "$(doas fuser x)"` and `p=$(sudo pgrep x); kill $p` is denied with the class `process-kill`, and `kill $(sudo cat target/x/pid)`, `kill $(env A=1 cat target/x/pid)` and `kill $(timeout 5 cat target/x/pid)` get no denial from the entry · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^kill_ac16_/)'`

## Docs

- 훅 `moai hook bash-boundary`가 자기 워크트리에서 일하는 세션의 `pkill`, `killall`, `kill $(pgrep …)`, `xargs kill`(리비전 3부터 `parallel`과 `find -exec`가 실행하는 `kill`, 찾기 명령의 결과를 담은 변수를 쓰는 `kill`, `kill 0`·`kill -1`·음수 pid 포함) 호출을 `moai-boundary/process-kill:`로 시작하는 문구로 거절해요. 문구는 고정 영어 문장이고 명령 내용이 들어가지 않아요. 사용자가 읽는 문서 중 거절 종류를 나열하는 곳은 없어서 문서 파일은 바꾸지 않아요.

## Scope

- write: `.moai/specs/SPEC-20261208-hook-kill-by-name/**`, `src/hook_bash_boundary.rs` (one class, one arm of the command dispatch, the trigger words `kill`, `pkill` and `killall`, the reason text), `tests/hook_kill_by_name_cli.rs` (new). A new test file is listed in the shared files `tools/repo_scans.json` and `tests/areas.toml` only through `moai card line-lease`.
- read-only: `src/hook_entry.rs`, `src/hook_engine.rs`, `src/hook_guards.rs`, `tests/hook_bash_boundary_cli.rs`, `tests/hook_conformance_cli.rs`, `tests/hook_latency_cli.rs`, the official hooks documentation.
- forbidden: any settings file (`.claude/**` of the home and of the project), installed hooks, the real HOME and its `.moai` folders. Tests use temporary HOMEs, folders and worktrees and start no process they do not end themselves.

## Plan

1. (this slice) SPEC, status draft; the approval is not written by a lane. Until it is approved nothing below starts.
2. Tests first (RED): the `kill_ac*` tests in the new file, started in a temporary MoAI project with a linked worktree.
3. `src/hook_bash_boundary.rs`: the class and its reason, the arm for `pkill`/`killall`/`kill`/`xargs kill`, the trigger words.
4. Guard mutants for each new guard test (`guard-mutant:` lines in READY).
5. Dangerous-path run: the built binary against a throwaway project with a linked worktree, one call per form of AC-1 to AC-3, and the same forms in the primary checkout of that project.
6. `cargo fmt --all`, targeted nextest runs, one bare `check affected --card` at READY; the installed `moai` is rebuilt by the leader after the landing, because a hook change takes effect only then.
7. (revision 3; starts only after the user approves revision 3 by its digest) Tests first (RED): `kill_ac9_` to `kill_ac15_` in `tests/hook_kill_by_name_cli.rs`, with the AC-11 and AC-12 forms in the same temporary lane world as the earlier tests.
8. (revision 3) `src/hook_bash_boundary.rs`: the `xargs` and `parallel` arms and the `-exec` arm of `find` read the command they run (a lane denies `kill`, `pkill` and `killall` there); `State` gets one set of names that hold a finder's result, filled by assignments, `for`/`select` lists and `read`-family commands and read by the `kill` arm; the `kill` arm reads its operands by the signal rule of REQ-10; the reason text names the new causes inside the 600 bytes.
9. (revision 3) Guard mutants for each new guard test, the dangerous-path run again with one call per form of AC-9 to AC-14 in the lane and in the primary checkout of a throwaway project, `cargo fmt --all`, targeted nextest runs of the four hook test targets, and one bare `check affected --card` at READY.

## Risks

- R-1: A lane that needs to end a process it did not record (a test that leaked a child) is stopped by the denial and must record the pid at the start or report it. The reason names the allowed way; this is the price of the rule.
- R-2: A name-based search spelled in a way the closed list does not read (`kill $(jobs -p)`, `kill $(< file)` of a file another command filled, `python -c 'os.kill'`, `osascript`, a finding command inside a shell string of a substitution, a variable carried through a file or across Bash calls) still passes. The rule closes the observed forms, not every way to end a process; Non-goals names the gaps.
- R-3: `xargs kill` is denied whatever feeds it, so `cat pidfile | xargs kill` is denied too; `kill "$(cat pidfile)"` is the allowed form (D-2).
- R-4: The hook change takes effect only after the installed `moai` is rebuilt, so a session started before that still runs the old guard.
- R-5: A name that held a finder's result keeps it to the end of the command text (D-8), so `p=$(pgrep x); p=1; kill $p` is denied although `$p` is `1` at the `kill`. The false denial is rare in honest code and the fix is to spell the pid or take it from the pidfile.
- R-6: `parallel` and `find -exec` deny `kill` whatever feeds it (D-7), so `parallel kill ::: 12345` is denied although the pid is literal; `kill 12345` is the allowed form.
- R-7: A lane that needs to stop a process group of its own (`setsid` child, `kill -- -$pgid`) is stopped by REQ-10 (D-9) and must end the pid it recorded or report it.

## Interview

- Q1: 이 규칙을 어느 세션에 적용할까요(D-1)? → A: (사용자 선택, 2026-12-08 03:55 KST, 결정 로그 74) '레인만 (Recommended)'. 자기 워크트리에서 일하는 세션만이고 주 체크아웃의 리더는 제외예요.
- Q2: `xargs kill`을 무엇이 먹이든 거절할까요(D-2)? → A: (사용자 선택, 2026-12-08 03:55 KST, 결정 로그 74) '모두 거절 (Recommended)'. 입력과 상관없이 거절하고 `kill "$(cat <pidfile>)"`를 안내해요.
- Q3: 리비전 2(REQ-5와 AC-5를 기록 한 줄에서 아무것도 쓰지 않는다로 바꾼 것)를 승인하나요? → A: (사용자 선택, 2026-12-08 04:00 KST, 결정 로그 75) 승인('승인 (Recommended)'). 리비전 1의 승인을 대체해요.
- Q4: 리비전 2 구현의 리뷰와 자동 보안 리뷰가 짚은 틈 넷(`xargs` 아래 `pkill`·`killall`, `parallel`·`find -exec`, 찾기 결과를 담은 변수 pid, `kill 0`·`-1`·음수 pid)을 넣을까요? → A: (사용자 선택, 2026-12-08 09:4x KST, 결정 로그 89, 리더의 USER-DECISION 노트 13573) 넷 모두 넣어요. 이 SPEC 리비전 3이 그 범위예요.
- Q5: 찾기 명령을 `sudo`, `env`, `timeout` 같은 감싸는 명령으로 감싼 치환(`kill $(sudo pgrep x)`)도 넣을까요? → A: (사용자 선택, 결정 로그 95) 넣어요. REQ-2의 한 줄과 AC-16이 그 범위예요.
- Q6: 리비전 3을 승인하나요? → A: (사용자 선택, 2026-12-08 10:0x KST, 결정 로그 95·96) 승인('sudo·env·timeout도 넣고 승인'). 리비전 2의 승인을 대체해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The rule applies to a session whose checkout is a linked worktree of a MoAI project (a lane), as the folder rule of the same module does, and not to the primary checkout. | The lane rule forbids a process kill; the leader's session in the primary checkout may need `pkill` for the user's own stuck processes. Proposal of the implementing lane, subject to approval. | Judge every session of a MoAI project. |
| D-2 | `xargs kill` is denied whatever feeds it. | The module sees only that the command is piped, not which command feeds it; a closed form (`kill "$(cat <pidfile>)"`) exists for the legitimate case. | Deny only a pipeline whose first command is a finding command. |
| D-3 | A new class word `process-kill`, not an existing one. | The reason must tell the lane what to do instead and name the class; the delete and git classes name other causes. | Reuse `unreadable` with a new reason. |
| D-4 | `kill` with a literal pid, a variable or `$(cat <file>)` passes, unless D-8 (the variable holds a finder's result) or D-9 (a group or negative pid) applies. | They are how a command ends a pid it recorded; the module cannot tell a recorded pid from another one, so it judges only the by-name forms. | Deny every `kill` whose operand is not a literal pid. |
| D-5 | The finding commands that make a `kill` operand a by-name form are the closed list `pgrep`, `pidof`, `ps`, `lsof`, `fuser`. | The forms the lane and the later line named, plus the two that give the same list. | Extend the list by a SPEC revision. |
| D-6 | A denial of the new class writes nothing (REQ-5), like the denials of the other classes. | `src/hook_entry.rs` records only an input it cannot read (module text, lines 10 to 16); the entry's `decide` returns a handler's denial without a receipt, so revision 1 assumed a record that does not exist. | Add a receipt line for every class by its own SPEC. |
| D-7 | `parallel` and the command of `find -exec`, `-execdir`, `-ok` and `-okdir` are wrappers of REQ-1, and `kill` behind `xargs`, `parallel` or `find -exec` is denied whatever feeds it. | The module reads the command word that these programs run but not what feeds it (as D-2 says for `xargs`); `pkill` and `killall` are denied anywhere in a lane already. User pick, decision log 89. | Deny only a `kill` fed by a finding command. |
| D-8 | A name that holds a finder's result is followed inside one command text and never released there. | The module judges one command text at a time and keeps no state between texts (unverified: whether the host's shell keeps a variable from one Bash call to the next; if it does, R-2 names the gap); inside a text a later assignment may sit in a branch the module does not take, so releasing would let a branch hide the result (fail closed, R-5). User pick, decision log 89. | Release a name on a plain later assignment. |
| D-9 | `kill` with an operand `0`, `-<digits>` or `-<expansion>` is denied. | They end a process group or every process of the user, which reaches other sessions without a name; the signal word is told from an operand by position (REQ-10), a rule of the module and not a measured behavior of every shell: a word `-1` that stands alone is denied as an operand. User pick, decision log 89. | Deny only `0` and `-1`. |

## Result

AC-1부터 AC-8은 리비전 2의 결과이고, AC-7과 AC-9부터 AC-16은 리비전 3의 결과예요(2026-12-08, macOS, cargo 명령은 모두 `moai heavy-slot-acquire --name samuel --`로 감쌌어요).

리비전 3 구현: 테스트 먼저 `a5aaa1423a`(구현 전 16개 중 6개 실패: AC-9, 10, 11, 13, 15, 16), 구현 `a086e94735`, 자동 보안 리뷰가 짚은 pid 철자 보강 `153f19a5c9`(`kill " 0"`, `kill +0`도 그룹 피연산자로 읽음). 카드 체크 요약 줄은 카드의 READY 노트에 있어요.

구현 커밋은 `a163e8b31e77a906a9c2b3690ccb35b14f203431`이고 테스트를 먼저 쓴 커밋은 `4f61e50c5a`예요(구현 전 실행은 7개 중 4개 실패, 거절돼야 하는 명령이 거절되지 않아서였어요). 그 뒤 `103c1bc05a`가 테스트의 월드를 임시 폴더로 옮겼고 코드는 바꾸지 않았어요. 확인은 2026-12-08 macOS에서 했고 cargo 명령은 모두 `moai heavy-slot-acquire --name agent-lazarus --`로 감쌌어요. 카드 체크는 `check-affected base=a179a70d217a head=103c1bc05a4c targets=27 … test_tables=0 ledger=0 clippy=0 windows_clippy=0 test=0 … result=PASS`(selection=card, `card_deferred=permission`)예요. 이 커밋 뒤의 커밋은 이 SPEC 파일만 바꿔요. 승인은 리비전 1과 리비전 2 모두 결정 로그(74, 75)와 승인 줄에 있어요.

- AC-1: met · `hook_kill_by_name_cli kill_ac1_pkill_and_killall_are_denied_in_a_lane_session_however_they_are_wrapped` 통과: 14개 형태(감싸는 명령, 셸 문자열, `nohup … &`, `moai … --`, 따옴표로 쪼갠 낱말)가 레인에서 `moai-boundary/process-kill:`로 거절되고 문구는 600바이트 미만이며 `kill "$(cat <pidfile>)"`를 알려 주고 명령의 낱말을 담지 않아요. 뮤턴트(레인 판정 뒤집기, 허용된 길 문구 빼기, 트리거 낱말 `kill` 빼기)가 이 테스트를 exit 100으로 실패시켰어요.
- AC-2: met · `kill_ac2_a_kill_filled_by_a_finding_command_is_denied_in_a_lane_session` 통과: `pgrep`, `pidof`(백틱 포함), `ps`, `lsof`, `fuser`, 따옴표 안의 치환, `sudo kill`, 치환 안의 치환(`kill $(echo $(pgrep zzmark))`)이 거절돼요. 뮤턴트(`kill` 갈래가 거절하지 않기, 목록에서 `fuser` 빼기, 안쪽 치환 재귀 빼기)가 exit 100으로 실패시켰어요.
- AC-3: met · `kill_ac3_xargs_kill_is_denied_in_a_lane_session_whatever_feeds_it` 통과: 파이프, 입력 리다이렉트, `cat … | xargs kill`, `xargs -r kill -TERM`이 거절돼요. 뮤턴트(`xargs kill` 거절 빼기) exit 100.
- AC-4: met · `kill_ac4_a_lane_keeps_the_commands_that_end_no_process_by_name`(15개 형태: 리터럴 pid, `"$pid"`, `$(cat <파일>)`, `%1`, `pgrep`, `ps`, `wait`, `kill -l`, `echo pkill` 등)과 `kill_ac4_the_primary_checkout_a_plain_folder_and_a_folder_without_a_project_judge_nothing`(주 체크아웃, 일반 폴더, 프로젝트 파일이 없는 저장소의 연결된 워크트리) 통과. 뮤턴트(`pkill`을 모든 세션에서 거절, `kill`의 동적 피연산자를 읽을 수 없음으로 처리)가 exit 100으로 실패시켰어요.
- AC-5: met · `kill_ac5_a_denial_writes_no_file_anywhere` 통과: 거절 형태 27개를 넣은 뒤 임시 HOME, 프로젝트, 워크트리의 파일 경로와 크기가 그대로이고 stderr가 비어 있어요. 이 테스트는 쓰기가 없다는 것을 고정하는 것이라 뮤턴트가 없어요(쓰기 경로를 새로 더하는 변경이 뮤턴트인데 코드에 그런 경로가 없어요).
- AC-6: met · `kill_ac6_an_expanded_command_word_stays_unreadable_and_nothing_else_becomes_so` 통과: `$cmd zzmark`와 `"$(echo pkill)" zzmark`는 `unreadable`이고 다른 어떤 형태도 `unreadable`이 되지 않아요. 이 테스트로 돌린 뮤턴트는 없어요(`$cmd`의 `unreadable`은 기존 동작을 고정하는 것이고, 새로 읽을 수 없게 되는 경우는 AC-4의 뮤턴트가 잡았어요).
- AC-7: met · `cargo nextest run --test hook_kill_by_name_cli --test hook_bash_boundary_cli --test hook_conformance_cli --test hook_latency_cli` exit 0, 68개 통과(철자 보강 코드, `153f19a5c9`의 내용. 리비전 2 때는 `a163e8b31e`에서 58개).
- AC-8: met · `moai spec check SPEC-20261208-hook-kill-by-name` 오류 0, 경고 0.
- AC-9: met · `kill_ac9_pkill_and_killall_are_denied_behind_xargs_parallel_and_find_exec` 통과. 뮤턴트(`xargs`가 `kill`만 거절하게 되돌리기, `parallel`의 명령 낱말 읽기 빼기) exit 100.
- AC-10: met · `kill_ac10_kill_run_by_parallel_or_find_exec_is_denied_whatever_feeds_it` 통과. 뮤턴트(`find -exec kill` 거절 빼기, `parallel`의 명령 낱말 읽기 빼기) exit 100.
- AC-11: met (단 배열 대입 한 형태는 승인된 글자와 달라요) · `kill_ac11_a_name_that_holds_a_finders_result_is_denied_when_kill_uses_it`의 8개 형태가 `process-kill`로 거절돼요. `pids=($(pgrep x)); kill "${pids[@]}"`는 렉서가 쪼갤 수 없는 문법이라 REQ-7에 따라 모든 세션에서 지금처럼 `unreadable`로 거절되고(`kill_ac11_an_array_assignment_stays_unreadable_as_today`), REQ-9의 "an array assignment"와 AC-11의 그 형태는 `process-kill`이 아니에요(리더 결정 97, 카드 노트 13585). 글자 정정은 문서만 고치는 다음 리비전에서 해요. 뮤턴트(대입만 있는 명령의 이름 기록, `for` 목록의 이름 기록, 파이프로 먹는 `read`, 앞 명령이 찾기 명령인지 기억하기, 이름의 연쇄) exit 100.
- AC-12: met · `kill_ac12_a_name_without_a_finders_result_or_never_used_by_kill_passes` 통과(7개 형태). 통과 형태를 고정하는 테스트라 뮤턴트는 없어요.
- AC-13: met · `kill_ac13_a_process_group_or_every_process_is_denied` 통과(13개 형태). 뮤턴트(그룹 판정 빼기, `0` 판정 빼기, 공백·`+` 철자 읽기 빼기) exit 100.
- AC-14: met · `kill_ac14_a_lane_keeps_the_signal_forms_and_a_pid_it_names`(13개 형태, `kill -l 0` 포함)와 `kill_ac14_every_other_session_judges_none_of_the_new_forms` 통과. 뮤턴트(신호 낱말 건너뛰기 빼기, 목록 형태 `-l`·`-L` 판정 빼기, 레인 판정 뒤집기) exit 100.
- AC-15: met · `kill_ac15_the_new_denials_write_no_file_and_add_no_unreadable_command` 통과. 거절 형태를 넣은 뒤 임시 HOME, 프로젝트, 워크트리의 파일이 그대로이고 stderr가 비어 있어요. 이 테스트만의 뮤턴트는 없어요.
- AC-16: met · `kill_ac16_a_finding_command_behind_a_wrapper_is_denied_and_a_plain_cat_is_not` 통과(거절 7개, 통과 3개). 뮤턴트(`sudo`·`doas` 항목, `nohup` 항목, `timeout`의 시간 낱말 건너뛰기 빼기) exit 100.

위험 경로 실행: 새로 빌드한 바이너리를 throwaway 프로젝트(주 체크아웃, 연결된 워크트리, 일반 폴더)에 대고 명령 13개의 판정을 읽었어요. 레인은 `pkill`, `killall`, `kill $(pgrep …)`, `pgrep … | xargs kill`, `sudo pkill`이 거절되고 `kill 12345`, `kill "$pid"`, `kill $(cat …)`, `pgrep`, `ps`는 통과했어요. 주 체크아웃과 일반 폴더는 거절 대상 세 개가 모두 통과했고 HOME 아래에 쓴 파일은 0개예요.

리비전 3의 위험 경로 실행: 복원한 소스에서 다시 빌드한 바이너리를 throwaway 프로젝트(주 체크아웃, 연결된 워크트리, 빈 HOME)에 대고 명령 16개의 판정을 읽었어요. 레인은 새 형태 10개가 `process-kill`, 기록한 pid를 쓰는 4개가 통과, 남은 틈 2개(`pgrep x | sort | while read p; do kill $p; done`, `kill $(setsid pgrep x)`)가 통과였어요. 주 체크아웃은 16개 모두 통과했고 파일 수는 38에서 38, HOME 아래 파일은 0개예요.

### 리비전 3 리뷰 FAIL 뒤의 보수 (agent-aaron, 2026-12-08, macOS)

head `5cd19f8e6d`의 독립 리뷰에서 승인된 글자가 거절하라는 형태가 통과해 FAIL이 났어요(카드 노트 13654, 정정 13655). 커밋 `9e9ccd43bf`, `b14ff768fd`가 막았어요. 요구와 인수 기준의 글자는 바꾸지 않았어요. 위 AC 줄의 형태 개수와 `parallel`·감싸는 명령의 뮤턴트는 `5cd19f8e6d`의 것이고, 아래가 지금 코드의 값이에요.

- REQ-10: 낱말 전체를 따옴표로 감싼 `"-$pgid"` 형태. 신호 자리의 `"-$sig"`는 계속 통과해요.
- REQ-9: `while IFS= read …`처럼 예약어 뒤에 대입이 있는 `read`, 반복문의 입력이 `done` 뒤에 있는 `done <<< "$(pgrep x)"`.
- REQ-2: 감싸는 명령의 긴 옵션, 묶은 짧은 옵션, 값을 받는 옵션(`sudo --user root`, `sudo -Eu root`, `timeout --signal KILL 5`, `nice --adjustment 5`, `exec -a`, `time -o`, `env -u`). 표에 없는 옵션이 있으면 뒤의 낱말에 찾기 명령이 있는지 봐요.
- REQ-1, REQ-3: 값을 받는 옵션 뒤의 `parallel`·`xargs` 명령, 따옴표 한 낱말로 준 명령, 명령 없이 `:::` 뒤를 실행하는 `parallel`, 묶은 옵션의 감싸는 명령 뒤(`sudo -Eu root pkill x`), 예약어 뒤 대입(`if X=1 pkill x`).

AC-9부터 AC-16: met. 목록의 형태 수는 AC-9 14개, AC-10 9개, AC-11 12개, AC-12 통과 16개, AC-13 16개, AC-14 통과 14개, AC-16 거절 14개와 통과 6개예요. `hook_kill_by_name_cli`, `hook_bash_boundary_cli`, `hook_conformance_cli`, `hook_latency_cli`는 68개 통과(exit 0). 테스트를 먼저 더한 실행은 17개 중 6개 실패(AC-9, 10, 11, 13, 15, 16)였어요. 가드 뮤턴트 32개는 모두 테스트를 exit 100으로 실패시켰고 컴파일 오류는 없었어요.

위험 경로 실행: `b14ff768fd`로 빌드한 바이너리를 throwaway 프로젝트(주 체크아웃, 연결된 워크트리, 빈 HOME)에 대고 명령 17개의 판정을 읽었어요. 레인은 보수한 형태 12개가 `process-kill`, 대조 5개가 통과였고, 주 체크아웃은 17개 모두 통과, 파일 수는 38에서 38, HOME 아래 파일은 0개예요.

### 리비전 3이 닫지 않은 틈 (승인된 글자 밖, 자동 보안 리뷰와 위험 경로 실행에서 확인)

- `find . -exec env kill {} +`는 통과해요.
- `while read -r p; do kill "$p"; done < <(pgrep x)`는 렉서가 쪼갤 수 없어 `process-kill`이 아니라 지금처럼 `unreadable`로 거절돼요(REQ-7).
- 이 카드 범위 밖: 삭제 규칙은 예약어 뒤 대입을 지금도 놓쳐요. 설치된 `moai`와 `b14ff768fd` 빌드 모두 `if X=1 rm -rf ../primary; then :; fi`를 통과시켜요(`rm -rf ../primary`는 `delete-outside`). 판정만 읽었고 명령은 실행하지 않았어요.
- 승인된 목록 밖의 감싸는 명령(`setsid`, `stdbuf` 등) 뒤의 찾기 명령. 실행으로 확인한 것은 `setsid`예요.
- 두 단계 이상의 파이프(`pgrep x | sort | while read …`). REQ-9는 바로 앞 명령의 파이프만 말해요.
- `${!ref}` 간접 확장, nameref(`declare -n`), 값이 0이나 음수인 변수·산술 피연산자(`kill "$x"`, `kill $((0))`). D-4가 변수를 통과시켜요. 코드를 읽은 결과이고 실행하지 않았어요.
- 필요하면 SPEC 리비전으로 넣어요.

### not_run (실행하지 않았어요)

- 설치된 `moai`의 재빌드와 실제 레인 세션에서의 거절 확인. 훅 변경은 설치된 moai를 다시 빌드한 뒤에야 적용돼요.
- Windows와 Linux. 이 Mac에서만 돌렸어요.
- 리비전 2 때 남긴 틈(감싼 찾기 명령, `parallel`·`find -exec`, 변수에 담은 pid, `kill 0`·`-1`·음수 pid)은 리비전 3이 닫았어요. 남은 것은 위의 "닫지 않은 틈"이에요.
