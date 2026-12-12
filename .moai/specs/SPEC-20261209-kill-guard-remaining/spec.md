---
id: SPEC-20261209-kill-guard-remaining
title: "The lane kill guard closes its remaining bypasses and over-refusals"
status: approved
revision: 1
created: 2026-12-09
branch: spec/kill-guard-remaining-20261209
approval: {by: user, at: 2026-12-09, basis: "리더의 USER-DECISION 노트 13707(결정 로그 123행): 사용자가 리더 채팅에서 기본값대로 승인했어요(Q1~Q7). 승인 digest는 리더가 head 2113fded5030a7da1b7b0b231fca09817f6790cc의 spec.md로 `moai spec show`를 돌려 읽고 노트와 결정 로그에 적은 값이고, 작성 레인이 같은 head에서 같은 값을 다시 읽어 옮겨 적었어요.", digest: "sha256:1a6efc4d21fe15a16e48c049af39485a0f261f05931821110b04cdbd784488fd"}
---

# The lane kill guard closes its remaining bypasses and over-refusals

## Intent

`SPEC-20261208-hook-kill-by-name`(리비전 3, 랜딩됨)은 레인 세션이 이름·패턴으로 프로세스를 끝내는 명령을 거절하게 했어요. 그 SPEC의 마지막 리뷰와 재리뷰, 그리고 중첩 워크트리 거절(`SPEC-20261205-hook-worktree-nesting`)의 리뷰가 남긴 틈이 여섯 가지 있어요. 넷은 레인이 거절을 피해 가는 길이고, 하나는 아무것도 죽이지 않는데 거절되는 과잉 거절이고, 둘은 같은 파일의 거절 문구와 삭제 판정 얘기예요. 이 SPEC은 모두 `src/hook_bash_boundary.rs` 한 파일 안에서 닫아요. 판정은 더 엄격해지는 방향으로만 바뀌고(과잉 거절 하나만 풀려요), 지금 통과하는 다른 명령은 그대로 통과해요.

| 명령 모양 (레인 세션) | 지금 → 이 SPEC |
| --- | --- |
| `find . -exec env kill {} +`, `find . -exec setsid kill {} +`, `find . -exec ionice -c3 kill {} +` | 통과 → 거절 |
| `xargs ionice -c3 kill`, `xargs --max-chars 100 env kill`, `parallel nice kill ::: 1` | 통과 → 거절 |
| `pgrep x \| sort \| while read p; do kill $p; done` | 통과 → 거절 |
| `kill $((0))`, `kill $((1-1))` | 통과 → 거절 |
| `env - pkill x`, `kill $(env - pgrep x)` | 통과 → 거절 |
| `parallel --pipe grep kill`, `parallel -m grep kill ::: a b`, `xargs -i grep kill {}` | 거절 → 통과 (아무것도 죽이지 않아요) |
| `kill $((pid))`, `kill $((p+1))`, `find . -exec echo kill {} \;`, `pgrep x \| wc -l` | 통과 → 통과 |

그리고 중첩 워크트리 거절 리뷰의 두 줄이에요: 거절 문구 `moai-boundary/worktree-nested:`의 `Place:` 문장이 경로를 비밀·제어 문자 걸러내기와 길이 제한 없이 찍는 것, 그리고 상대 경로로 기록된 워크트리의 `gitdir`이 `..`가 풀리지 않은 채 쌓여 삭제 판정이 그 워크트리를 지키지 못하는 것이에요.

### Sources

- 선행 SPEC `.moai/specs/SPEC-20261208-hook-kill-by-name/spec.md`의 Result 끝 "리비전 3이 닫지 않은 틈"(188~193행): `find . -exec env kill {} +`가 통과하고, 승인된 목록 밖의 감싸는 명령(`setsid`, `stdbuf`) 뒤의 찾기 명령, 두 단계 이상의 파이프(`pgrep x | sort | while read …`), 값이 0이나 음수인 산술 피연산자(`kill $((0))`)가 통과한다고 적혀 있어요(코드를 읽은 결과예요).
- `docs/later.md`의 2026-12-08 줄(프로세스 이름 종료 가드의 재리뷰): `env - pkill x`와 `kill $(env - pgrep x)`가 통과하고, `parallel --pipe grep kill`, `parallel -m grep kill ::: a b`, `xargs -i grep kill {}`가 거절돼요. 같은 파일의 2026-12-09 줄(중첩 워크트리 거절의 리뷰)이 `Place:`와 gitdir 두 줄이에요.
- 코드 기준 NeXT `e015b699f4`의 `src/hook_bash_boundary.rs`, 읽은 시각 2026-12-09 08:02~08:10 KST (조사는 읽기 전용 에이전트가 했고, 아래 다섯 곳은 제가 직접 다시 읽어 맞는 것을 확인했어요):
  - `find`의 `-exec`·`-execdir`·`-ok`·`-okdir` 갈래는 안쪽 명령의 첫 낱말이 문자 그대로 `kill`일 때만 거절해요(2971~2977행). 앞에 감싸는 명령이 있으면 안쪽 걷기가 `kill` 갈래에 닿는데 그 갈래는 찾기 결과와 그룹 피연산자만 거절해요(2997~3003행).
  - `prev_finder`는 모든 명령 뒤에 덮어써져서(2248행) 파이프 둘째 단계가 되면 사라져요. 읽는 곳은 `from_finder = cmd.piped_in && self.prev_finder` 하나예요(2288행).
  - `is_group_operand`의 동적 낱말 갈래는 `-`로 시작해 `$`나 백틱이 오는 것만 거절해요(2085~2090행). `$((0))`는 렉서가 동적 낱말로 두고 글자를 남기지 않아서 통과해요.
  - `env` 갈래(2548~2580행)는 `-`가 한 글자일 때 `t.len() > 1`이 거짓이라 `else { break; }`로 빠지고, 다음 걷기가 명령 낱말을 `-`로 읽어 아무 갈래에도 닿지 않아요. `words_run`이 쓰는 `env_spec`/`peel`과 `env_command`(가드가 아닌 `bare_heavy_run`이 쓰는 것)도 한 글자 `-`를 옵션으로 안 읽어요(조사 결과, 줄 번호는 `src/hook_bash_boundary.rs`의 NeXT 기준이고 구현 때 다시 읽어요).
  - `may_run_kill`(2180~2203행)은 `RUNNER_FLAGS`에 없는 옵션을 모두 "다음 낱말을 값으로 받을 수 있다"로 읽어서 `--pipe`, `-m`, `-i` 뒤의 `grep`을 값으로 건너뛰고 그다음 `kill`을 명령으로 읽어요. `xargs()`는 따로 값을 받는 옵션 표를 가져서 두 읽기가 어긋나요(`xargs --max-chars 100 env kill`은 `xargs()`가 `100`을 명령으로 읽어 통과해요).
- 외부 문서(조사 에이전트가 읽은 것이고 제가 다시 읽지 않았어요): 로컬 macOS `man env`가 "The env utility accepts the - option as a synonym for -i."라고 말하고(2026-12-09 08:04 KST), GNU xargs 옵션표는 `https://man7.org/linux/man-pages/man1/xargs.1.html`(08:05 KST)에서, GNU parallel 옵션표는 `https://manpages.debian.org/testing/parallel/parallel.1.en.html`(08:06 KST, 앞 100000자만 읽은 요약)에서 가져왔어요.
- **미확인**: GNU `env`가 한 글자 `-`를 `-i`와 같게 읽는지(macOS만 읽었어요), GNU parallel 옵션의 값 개수 중 `-i`·`-l`·`-e`·`-X`, `pgrep x | head -1 | read p; kill $p`가 실제 셸(bash는 파이프 끝 `read`를 하위 셸에서 돌려 변수가 사라지고 zsh는 남겨요)에서 위험한지, `kill $[0]`·`kill {0,1}`을 실제 셸이 어떻게 펼치는지. 앞의 둘은 REQ를 더 엄격한 쪽으로 정하는 근거이고 뒤의 둘은 Non-goals 경계예요.
- 코드를 읽은 결과인 통과·거절 판정은 모두 이 SPEC 구현의 첫 테스트(RED)가 실행으로 확인해요.

## Docs

- 훅 `moai hook bash-boundary`가 레인 세션의 `find -exec`·`xargs`·`parallel`이 감싸는 명령 뒤에서 실행하는 `kill`, 파이프로 이어진 찾기 명령의 결과를 담은 변수를 쓰는 `kill`, 상수 산술 피연산자(`kill $((0))`), `env -` 뒤의 `pkill`·`kill`을 `moai-boundary/process-kill:`로 거절하고, 아무것도 죽이지 않는 `parallel --pipe grep kill` 같은 명령은 통과시켜요. 거절 문구는 고정 영어 문장 그대로예요. `moai-boundary/worktree-nested:` 문구의 `Place:` 문장은 비밀·제어 문자가 있는 경로를 빼요. 사용자가 읽는 문서 중 거절 종류를 나열하는 곳은 없어서 문서 파일은 바꾸지 않아요.

## Non-goals

- 선행 SPEC의 Non-goals와 R-2가 남긴 것: `kill $(jobs -p)`, 파일에 썼다가 다시 읽는 변수, 서로 다른 Bash 호출에 걸친 변수, 셸 문자열 안에서 끝내는 형태(`find -exec sh -c 'kill …'`, `xargs sh -c 'kill …'`는 지금처럼 `unreadable`이거나 통과해요), 주 체크아웃의 세션, Bash 이외의 도구.
- `pgrep x | (read p; kill $p)`와 `pgrep x | sh -c 'read p; kill $p'`(파이프 끝이 괄호 묶음이나 셸 문자열): 조사에서 같은 부류로 보였지만 이 SPEC의 사용자 선택 밖이에요. 필요하면 다음 리비전이에요.
- 변수를 담은 산술(`kill $((pid))`, `kill $((p+1))`)과 `kill "$x"`, `kill ${x:-0}`, `kill $(echo 0)`, `kill $[0]`, `kill {0,1}`: 선행 SPEC의 D-4가 변수를 통과시키고, 이 SPEC은 상수 산술만 더해요.
- 한 글자 `-` 말고 `env`의 다른 옵션: `-S`와 모르는 옵션은 지금처럼 `unreadable`이에요.
- 훅 설치와 settings 항목, 다른 판정 종류의 문구와 판정(`worktree-nested`의 `Place:` 문장과 gitdir 읽기 말고), `src/hook_engine.rs`, `src/hook_entry.rs`.

## Requirements

<!-- This SPEC makes a check that blocks a tool call stricter: a violation is a deny, never an ask or an allow. The one rule it loosens is an over-refusal that ends no process (REQ-6). -->
- REQ-1: IF a Bash command of a lane session (a session whose checkout is a linked worktree of a MoAI project) runs `find` with `-exec`, `-execdir`, `-ok` or `-okdir` and the command it runs is `kill`, `pkill` or `killall` behind one or more wrapping commands (the list of REQ-2, with their options and assignments), THEN the hook `moai hook bash-boundary` shall deny the call with the class `process-kill`.
- REQ-2: IF a Bash command of a lane session runs `xargs` or `parallel` and the command it runs is `kill`, `pkill` or `killall` behind one or more of the wrapping commands `env`, `sudo`, `doas`, `nohup`, `nice`, `timeout`, `command`, `exec`, `time`, `setsid`, `stdbuf`, `ionice`, `caffeinate`, `arch`, `taskpolicy`, `xcrun`, `sandbox-exec`, `flock` and `script`, THEN the hook shall deny the call with the class `process-kill`.
- REQ-3: IF the text of a Bash command of a lane session makes a name hold what a pipeline gives, the first command of the pipeline is a finding command (`pgrep`, `pidof`, `ps`, `lsof` or `fuser`) and one or more other commands stand between it and the command that fills the name (`read`, `mapfile`, `readarray`, or a `for` or `while` loop reading it), and the text then runs `kill` with an operand that expands that name, THEN the hook shall deny the call with the class `process-kill`.
- REQ-4: IF a Bash command of a lane session runs `kill` with an operand that is an arithmetic expansion `$(( … ))` whose body holds no letter, no `_` and no `$` (a constant), also inside double quotes, THEN the hook shall deny the call with the class `process-kill`.
- REQ-5: The hook shall read a lone `-` after `env` as the option `-i` in each place that reads the options of `env`, so that every denial of the earlier SPEC and of REQ-1 and REQ-2 holds behind `env -` as it holds behind `env -i`.
- REQ-6: The hook shall find the command that `xargs` or `parallel` runs with one reader that the `xargs` rule, the `parallel` rule and the kill rule share, which skips the options on its table of options that take a value together with their value and the options on its table of options that take none, so that a `kill` that stands as an argument of another command (`grep kill`) is no command.
- REQ-7 (REQ-6): IF an option of `xargs` or `parallel` is on neither table, THEN the hook shall apply the rule it applies today (the option may have taken the next word, and the word after it may be the command), so that the denial of a following `kill` stays.
- REQ-8: When the hook denies a call with the class `worktree-nested`, the hook shall add the `Place:` sentence only for a resolved place that holds no control character and is not secret-shaped, cut to the fragment limit that the `unreadable` reason uses (80 characters) · failure: none — a place that fails the test leaves the sentence out and the fixed text of the reason stands, so no step can fail.
- REQ-9: When the hook reads the registered linked worktrees of a repository, the hook shall resolve the `gitdir` record of each worktree against the administrative folder that holds it and remove its `.` and `..` components, so that the root it keeps is the path that the deletion judgement and the nesting judgement compare.
- REQ-10 (REQ-9): IF the `gitdir` record of a worktree is empty or cannot be read, THEN the hook shall skip that worktree as it does today.
- REQ-11: The hook shall judge nothing it does not judge today for a command of a session in the primary checkout, in a folder without a MoAI project and for every lane command that has none of the forms of REQ-1 to REQ-5, among them `kill "$pid"`, `kill $((pid))`, `kill $((p+1))`, `find . -exec echo kill {} \;`, `pgrep x | wc -l` and `env A=1 cat target/x/pid`.
- REQ-12: IF the command text cannot be split into commands or a command word is decided by an expansion, THEN the hook shall apply the class `unreadable` as today.
- REQ-13: The denials of REQ-1 to REQ-5 shall add no command that the hook reads as `unreadable` and does not read as such today.
- REQ-14: When the hook denies under REQ-1 to REQ-5, the hook shall use the fixed `process-kill` reason of the earlier SPEC, which begins with `moai-boundary/process-kill:`, names the one allowed way, stays under 600 bytes and holds no byte of the command text · failure: none — the reason is fixed text per class, so no step can fail.
- REQ-15: The hook shall write no file when it denies under REQ-1 to REQ-5.

## Acceptance

- AC-1 (REQ-1): in a temporary MoAI project with a linked worktree as the session folder, each of `find . -exec env kill {} +`, `find . -execdir setsid kill {} \;`, `find . -ok nice -n 5 kill {} \;`, `find /proc -maxdepth 1 -exec sudo kill -9 {} +`, `find . -exec timeout 5 killall x \;`, `find . -exec stdbuf -oL kill {} +` and `find . -exec ionice -c3 kill {} +` is denied with the class `process-kill` · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^rest_ac1_/)'`
- AC-2 (REQ-2): in the same setting each of `xargs env kill`, `xargs ionice -c3 kill`, `parallel nice kill ::: 1 2`, `xargs --max-chars 100 env kill` and `xargs -0P 4 env kill` is denied with the class `process-kill`, and `xargs -0P 4 sh -c 'pkill x'` is denied as `xargs sh -c 'pkill x'` is today · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^rest_ac2_/)'`
- AC-3 (REQ-3): in the same setting each of `pgrep x | sort | while read p; do kill $p; done`, `ps aux | grep x | awk '{print $2}' | while read -r p; do kill "$p"; done`, `pgrep x | head -1 | read p; kill $p` and `pgrep x | sort | mapfile -t a; kill "${a[@]}"` is denied with the class `process-kill`, and `pgrep x | wc -l`, `pgrep x | while read p; do echo $p; done`, `pgrep x | wc -l | while read n; do echo $n; done` and `cat pids | sort | while read p; do kill "$p"; done` get no denial from the entry · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^rest_ac3_/)'`
- AC-4 (REQ-4): in the same setting each of `kill $((0))`, `kill $((1-1))`, `kill "$((0))"`, `kill -9 $((0))` and `kill $((12345))` is denied with the class `process-kill`, and `kill $((pid))`, `kill $((p+1))`, `kill -9 $((base + n))` and `kill -$((sig)) 12345` get no denial from the entry · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^rest_ac4_/)'`
- AC-5 (REQ-5): in the same setting each of `env - pkill x`, `env - kill 0`, `kill $(env - pgrep x)` and `find . -exec env - kill {} +` is denied with the class `process-kill`, `env - cargo test` gets the answer that `env -i cargo test` gets, and `env - echo hi` gets no denial · verify: `cargo nextest run --test hook_kill_by_name_cli --test hook_heavy_run_cli -E 'test(/^rest_ac5_/)'`
- AC-6 (REQ-6, REQ-7): in the same setting `parallel --pipe grep kill`, `parallel -m grep kill ::: a b`, `xargs -i grep kill {}`, `xargs -I {} grep kill {}`, `xargs -n 1 grep kill`, `xargs -J % echo %` and `find . -name '*.rs' | xargs grep foo` get no denial from the entry, and each of `parallel kill ::: 1`, `parallel 'kill {}' ::: 1`, `xargs -n 1 kill`, `xargs -0P 4 kill`, `xargs --max-chars 100 kill`, `parallel --jobs 2 kill ::: 1` and `parallel --zz-unknown kill ::: 1` is denied with the class `process-kill` · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^rest_ac6_/)'`
- AC-7 (REQ-8): in a temporary MoAI project with a linked worktree as the session folder, a `git worktree add` whose target holds a control character (a quoted newline and a quoted ESC), a secret-shaped word or more than 80 characters gets a reason that begins `moai-boundary/worktree-nested:`, names `moai worktree-new` and holds no control character, no secret-shaped word and no place longer than 80 characters, and a plain place under a build folder is still named after `Place:` · verify: `cargo nextest run --test hook_bash_boundary_cli -E 'test(/^rest_ac7_/)'`
- AC-8 (REQ-9, REQ-10): in a temporary repository with a linked worktree whose `gitdir` record is written relative to its administrative folder, `rm -rf` of that worktree from the session of another worktree is denied with the class `delete-outside` as it is for an absolute record, a record that is empty gets no worktree entry and no denial, and no deletion that an earlier test of the module allows is denied · verify: `cargo nextest run --test hook_bash_boundary_cli -E 'test(/^rest_ac8_/)'`
- AC-9 (REQ-11, REQ-12, REQ-13, REQ-14, REQ-15): a denial under each of REQ-1 to REQ-5 leaves every file of the temporary HOME, the project and its worktrees as it was with stderr empty, the reason is under 600 bytes and holds no byte of the command, `$cmd x` and `"$(echo pkill)" x` are still judged `unreadable`, and no form of AC-1 to AC-6 is judged `unreadable` · verify: `cargo nextest run --test hook_kill_by_name_cli -E 'test(/^rest_ac9_/)'`
- AC-10 (REQ-11): the earlier targets of the Bash boundary pass unchanged · verify: `cargo nextest run --test hook_kill_by_name_cli --test hook_bash_boundary_cli --test hook_heavy_run_cli --test hook_conformance_cli --test hook_latency_cli`
- AC-11 (REQ-1…REQ-15): the SPEC itself passes the spec check · verify: `moai spec check SPEC-20261209-kill-guard-remaining`

## Scope

- write: `.moai/specs/SPEC-20261209-kill-guard-remaining/**`, `src/hook_bash_boundary.rs` (the `find`, `xargs`, `parallel` and `env` arms, `prev_finder`, `is_group_operand`, the one wrapper list, `Walker::judge` and `decide` for the `Place:` sentence, `linked_roots`), `tests/hook_kill_by_name_cli.rs`, `tests/hook_bash_boundary_cli.rs`, `tests/hook_heavy_run_cli.rs` (only the `env -` case of AC-5).
- read-only: `src/hook_entry.rs`, `src/hook_engine.rs`, `src/hook_guards.rs`, `tests/hook_conformance_cli.rs`, `tests/hook_latency_cli.rs`, `.moai/specs/SPEC-20261208-hook-kill-by-name/spec.md`, `.moai/specs/SPEC-20261205-hook-worktree-nesting/spec.md`, the official hooks documentation.
- forbidden: any settings file (`.claude/**` of the home and of the project), installed hooks, the real HOME and its `.moai` folders. Tests use temporary HOMEs, folders and worktrees and start no process they do not end themselves.

## Plan

1. (this slice) SPEC, status draft; the approval is not written by a lane. Until it is approved nothing below starts. The code of REQ-8 to REQ-10 (`Place:` sentence, `linked_roots`) is the code of `SPEC-20261205-hook-worktree-nesting`, so the implementation starts from an integration tip that holds that landing.
2. Tests first (RED): `rest_ac1_` to `rest_ac9_` in the three test files, in the temporary lane world the earlier tests use.
3. `src/hook_bash_boundary.rs`: one wrapper list derived from the peeling table and used by the finder wrappers, the runner list and the `find` rule (REQ-1, REQ-2); `prev_finder` carried across the stages of a pipe chain (REQ-3); constant arithmetic in `is_group_operand` (REQ-4); a lone `-` as `-i` in the three `env` readers (REQ-5); one command-word reader with the two option tables for `xargs` and `parallel` (REQ-6, REQ-7); the `Place:` filter and cut (REQ-8); `linked_roots` resolved and normalized (REQ-9, REQ-10).
4. Guard mutants for each new guard test (`guard-mutant:` lines in READY).
5. Dangerous-path run: the built binary against a throwaway project with a linked worktree, one call per denied and per passed form of AC-1 to AC-6, and the same forms in the primary checkout of that project.
6. `cargo fmt --all`, targeted nextest runs of the five hook test targets, one bare `check affected --card` at READY; the installed `moai` is rebuilt by the leader after the landing, because a hook change takes effect only then.

## Risks

- R-1: The wrapper list is long (D-4), so a lane that wraps a legitimate command in `flock` or `script` still passes everything but `kill`; the cost is only that a `kill` behind these wrappers is denied, which is the point.
- R-2: Carrying the finder flag across a whole pipe chain (D-2) denies `pgrep x | grep y | while read p; do kill "$p"; done` although the pids might come from a filter that drops all of them; the rule reads text, not values, and the allowed form is `kill "$(cat <pidfile>)"`.
- R-3: Constant arithmetic is denied whatever it evaluates to (D-1), so `kill $((12345))` is denied although it names one pid; `kill 12345` is the allowed form.
- R-4: A lone `-` after `env` is read as `-i` by the macOS manual only; the GNU manual was not read (unverified). A shell where `env -` means something else would be judged stricter than needed, never looser.
- R-5: The two option tables for `parallel` come from a partly read manual (unverified); an option that is on neither table keeps today's denial (REQ-7, D-5), so a wrong table cannot make the guard looser than the unknown-option rule.
- R-6: Leaving the `Place:` sentence out (D-6) hides the place from a lane whose path holds a control character or a secret-shaped word; the fixed text still names `moai worktree-new`, so the lane learns the way and only loses the echo.
- R-7: Normalizing the `gitdir` records (REQ-9) can add a refusal to a deletion that the older reading let through (a worktree recorded relatively is now protected); it never removes one.
- R-8: The hook change takes effect only after the installed `moai` is rebuilt, so a session started before that still runs the old guard.

## Interview

- Q1: 상수 산술(`kill $((0))`, `kill $((12345))`)만 거절하고 변수가 든 산술(`kill $((pid))`)은 통과시킬까요(D-1)? → A: (사용자 선택, 2026-12-09, 결정 로그 123행) 기본값 '상수만 거절 (Recommended)'이에요. 변수 산술까지 모두 거절하면 `kill $((pid))`가 막혀요.
- Q2: 찾기 명령의 결과가 둘째 단계 이후로 이어져도 따라갈까요, 파이프 끝에서 `read` 같은 명령까지 모든 단계를 지나서요(D-2)? → A: (사용자 선택, 2026-12-09, 결정 로그 123행) 기본값 '모든 단계를 따라가요 (Recommended)'예요. 걸러 주는 명령 목록만 따라가면 목록 밖 명령이 틈이 돼요.
- Q3: `env -`를 `env -i`와 같게 읽을까요, 아니면 `unreadable`로 거절할까요(D-3)? → A: (사용자 선택, 2026-12-09, 결정 로그 123행) 기본값 '`-i`와 같게 읽어요 (Recommended)'예요. 거절로 바꾸면 `env - echo hi`도 막혀요.
- Q4: 감싸는 명령 목록을 하나로 합칠까요, 아니면 `setsid`·`stdbuf`만 더할까요(D-4)? → A: (사용자 선택, 2026-12-09, 결정 로그 123행) 기본값 '하나로 합쳐요 (Recommended)'예요. 지금 코드가 이미 아는 `ionice`, `caffeinate`, `arch`, `taskpolicy`, `xcrun`, `sandbox-exec`, `flock`, `script`까지 한 번에 닫혀요.
- Q5: `xargs`·`parallel`의 옵션표에 없는 옵션은 지금처럼 값을 받을 수 있다고 읽어 `kill`을 거절할까요, 아니면 값 없는 옵션으로 읽어 통과시킬까요(D-5)? → A: (사용자 선택, 2026-12-09, 결정 로그 123행) 기본값 '지금처럼 거절 (Recommended)'이에요. 표가 틀려도 가드가 지금보다 느슨해지지 않아요.
- Q6: 경로가 제어 문자나 비밀 모양이면 `Place:` 문장을 빼고, 그 밖은 80자로 잘라 보일까요(D-6)? → A: (사용자 선택, 2026-12-09, 결정 로그 123행) 기본값 '빼고 나머지는 80자로 잘라요 (Recommended)'예요. 다른 선택은 '경로 대신 고정 문구 `(place withheld)`를 넣기'예요.
- Q7: 중첩 워크트리 거절 리뷰의 두 줄(`Place:`, gitdir `..` 정규화)을 이 SPEC에 함께 넣을까요(D-7)? → A: (사용자 선택, 2026-12-09, 결정 로그 123행) 기본값 '함께 넣어요 (Recommended)'예요(리더 요청, 같은 파일). 따로 하면 같은 파일에 카드가 둘 겹쳐요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | A `kill` operand that is an arithmetic expansion with a constant body is denied; a body that names a variable passes. | `$((0))` is a group operand spelled by arithmetic and the lexer keeps no text for it; denying every arithmetic operand would also deny `kill $((pid))`, which D-4 of the earlier SPEC passes. Proposal of the implementing lane, subject to approval. | Deny every arithmetic operand, or pass all. |
| D-2 | The flag that the previous command was a finding command is carried across every stage of a pipe chain. | A filter list (`sort`, `head`, `grep`, `awk`) needs a name for each filter and any command left off the list is a gap; carrying the flag needs no list and fails closed (R-2). | Carry it only across a list of filters. |
| D-3 | A lone `-` after `env` is read as `-i`. | The local macOS manual says so (read by the research agent, unverified for GNU); the code treats it as no option today, so the wrapped command is never read. | Judge `env -` as `unreadable`. |
| D-4 | One wrapper list, the names that the peeling table of the module knows plus `env`, serves the finder wrappers, the runner list and the `find` rule. | Three lists differ today (`FINDER_WRAPPERS`, `RUNNERS_MORE`, the peeling table), which is why `setsid` and `stdbuf` escape the finder rule and `ionice` escapes the `kill` rule. | Keep three lists and add the missing names to each. |
| D-5 | Where an option of `xargs` or `parallel` is on neither option table, the hook keeps today's two readings. | A wrong table must not make the guard looser; the over-refusal shrinks to the spellings no table lists. | Treat an unlisted option as taking no value. |
| D-6 | The `Place:` sentence is added only for a place that is repeatable by the rule of the `unreadable` reason (no control character, not secret-shaped), cut to 80 characters; otherwise it is left out. | The module states the rule for what a reason may repeat (the shared filter and the fragment limit); `Place:` repeats a path that comes from the command text and skipped it. | Print the place whole, or print a fixed `(place withheld)`. |
| D-7 | The two lines of the review of the nesting guard (`Place:` and the `gitdir` normalization) are part of this SPEC. | Same file and the same test targets; the leader asked for it. | Make a card of their own on the same file. |
| D-8 | The SPEC keeps 15 requirements in one document although the spec check warns above 12. | Every requirement edits one guard in one source file and shares one temporary lane world for its tests; REQ-12 to REQ-15 restate the invariants of the earlier SPEC so a reviewer reads them next to the new forms, and a split would put two SPECs on the same file at once. | Split it into a bypass SPEC (REQ-1 to REQ-5, REQ-12 to REQ-15) and a text-and-record SPEC (REQ-6 to REQ-10) linked by `parent`. |
| D-9 | The `env -` reader of `bare_heavy_run` (the heavy-run guard) is changed with the other two `env` readers. | One reading of `env` options in three places is the fix; leaving one would keep `env - cargo test` outside the heavy-run check. | Change only the kill guard's two readers. |

## Result

2026-12-09, macOS, 기준은 NeXT `db5aae1e64`(중첩 워크트리 거절이 랜딩된 팁)예요. cargo 명령은 모두 `moai heavy-slot-acquire --name agent-isaiah --`로 감쌌어요. 테스트를 먼저 더한 실행(RED)은 REQ-1~7에서 9개 중 8개, REQ-8~10에서 3개 중 2개가 실패했고, AC-8은 처음 쓴 대상(`rm -rf {OTH}/src`)이 다른 규칙에 막혀 구현 없이도 통과해서(구분력 없음) 기본 체크아웃 안의 워크트리(`{INNER}`)로 바꿔 실패하는 것을 확인했어요.

- AC-1: met · `hook_kill_by_name_cli rest_ac1_a_kill_behind_a_wrapper_inside_find_exec_is_denied` 통과(거절 9개, 통과 5개). 뮤턴트 `find-literal`(첫 낱말 `kill`만 읽기)과 `wrapper-old`(옛 아홉 이름) exit 100.
- AC-2: met · `rest_ac2_a_kill_behind_a_wrapper_run_by_xargs_or_parallel_is_denied` 통과(거절 6개, `xargs -0P 4 sh -c 'pkill zzmark'`는 `xargs sh -c …`와 같은 종류). 뮤턴트 `xargs-order`, `wrapper-old`, `words-run-off`, `bundle-valued`, `arity-unknown` exit 100.
- AC-3: met · `rest_ac3_a_finders_result_crosses_every_stage_of_a_pipeline` 통과(거절 4개, 통과 4개). 뮤턴트 `pipe-carry` exit 100.
- AC-4: met · `rest_ac4_a_constant_arithmetic_operand_is_denied_and_a_variable_one_passes` 통과(거절 8개: 상수 5개와 밑이 있는 숫자 3개, 통과 6개). 뮤턴트 `arith-off`, `arith-vars`, `arith-literal` exit 100. 승인된 글자와 다른 점: REQ-4는 "글자가 없는 본문"이라고 썼지만 구현 직후 자동 보안 리뷰가 `kill $((0x0))`·`kill $((16#0))`(0과 같은 상수)이 글자 때문에 통과한다고 짚어서, 숫자로 시작하는 토큰은 한 숫자 리터럴로, 글자나 `_`로 시작하는 토큰은 변수로 읽게 했어요. 거절하는 쪽으로만 더 엄격해요.
- AC-5: met · `hook_kill_by_name_cli rest_ac5_a_lone_dash_after_env_is_read_as_dash_i`와 `hook_heavy_run_cli rest_ac5_a_lone_dash_after_env_does_not_hide_cargo` 통과. 뮤턴트 `env-arm-dash`, `env-rest-off`, `env-command-dash` exit 100.
- AC-6: met · `rest_ac6_xargs_and_parallel_read_their_command_by_their_option_tables` 통과(통과 7개, 거절 8개). 뮤턴트 `arity-unknown`, `bundle-valued`, `unknown-maybe` exit 100.
- AC-7: met · `hook_bash_boundary_cli rest_ac7_the_place_of_a_nested_refusal_is_repeated_only_when_it_is_safe` 통과(제어 문자 둘, 비밀 모양 둘, 100자 경로, 평범한 두 곳). 기존 테스트 `ac1_the_nested_refusal_names_the_command_to_use_instead`는 승인된 REQ-8에 따라 전체 경로 대신 80자로 자른 경로를 기대하게 바꿨어요(약화가 아니라 동작 변경). 뮤턴트 `place-filter-off`, `place-cut-off` exit 100.
- AC-8: met · `rest_ac8_a_relative_gitdir_record_is_resolved_for_the_deletion_judgement` 통과(상대 기록 셋과 절대 기록이 같은 `delete-outside`, 빈 기록은 건너뛰고 거절 없음). 빈 기록 부분은 이미 통과하던 동작을 고정하는 것이라 뮤턴트가 없어요. 뮤턴트 `gitdir-resolve-off` exit 100.
- AC-9: met · `rest_ac9_the_new_denials_write_no_file_and_add_no_unreadable_command`와 `rest_ac9_every_other_session_judges_none_of_the_new_forms` 통과(거절 형태 33개 이상, 파일 변화 없음, stderr 비어 있음, `$cmd zzmark`와 `"$(echo pkill)" zzmark`는 계속 `unreadable`).
- AC-10: met · `cargo nextest run --test hook_kill_by_name_cli --test hook_bash_boundary_cli --test hook_heavy_run_cli --test hook_conformance_cli --test hook_latency_cli` exit 0, 116개 통과.
- AC-11: met · `moai spec check SPEC-20261209-kill-guard-remaining` 오류 0, 경고 1(요구사항 15개, D-8에 이유).

가드 뮤턴트 17개는 모두 테스트를 exit 100으로 실패시켰고 컴파일 오류는 없었어요(REQ-1~7 14개, REQ-8~10 3개; 스크립트는 소스를 `trap`으로 복구하고 `cmp`로 확인했어요).

위험 경로 실측: 빌드한 바이너리를 던져버릴 프로젝트(기본 체크아웃, 연결 워크트리 둘, 임시 HOME)에서 레인 세션과 기본 체크아웃 세션으로 27개 형태를 판정했어요. 모두 기대와 같았고(불일치 0), 파일은 48개에서 48개, HOME 파일은 0이에요. 같은 스크립트를 설치된 옛 `moai`로 돌리면 18개가 어긋나요(우회 12건 통과, `parallel --pipe grep kill` 같은 3건 거절, 중첩 워크트리 2건 통과, 상대 `gitdir` 기록의 `rm -rf` 통과). `Place:` 문장은 제어 문자와 `ghp_` 경로에서 빠지고 100자 경로는 80자로 잘려요.

### 승인된 글자와 다른 점, 하지 않은 것
- D-4는 "러너 목록도 하나로"라고 썼지만 `RUNNERS`(`unreadable`을 정하는 목록)는 늘리지 않았어요. 늘리면 `xargs ionice echo hi`가 새로 `unreadable`이 되어 REQ-13이 깨져요. 하나로 합친 목록(`is_wrapper`)은 찾기 명령과 `kill` 판정에만 써요.
- 자동 보안 리뷰가 `$[ … ]`(옛 산술 확장)도 덮으라고 했지만 Non-goals가 `kill $[0]`을 명시해서 이 SPEC에서는 다루지 않았어요(렉서가 이 철자를 동적 낱말로 안 봐요). 후속 카드 후보예요.
- 읽은 것만 있고 실행하지 않은 것: Windows와 Linux(테스트 파일이 unix 전용), 전체 `cargo test`, 설치된 `moai`의 재빌드와 실제 레인 세션에서의 거절 확인(훅 변경은 재빌드 뒤에 적용돼요, 리더 몫), GNU `env`의 `-`와 GNU `parallel` 일부 옵션(미확인으로 Sources에 적었어요).
