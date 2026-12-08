---
id: SPEC-20261209-hook-assign-after-reserved-word
title: "훅이 예약어나 time 뒤의 변수 대입 때문에 가려진 명령을 판정해요"
status: approved
revision: 1
created: 2026-12-09
branch: card/hook-assign-after-reserved-20261209
approval: {by: user, at: 2026-12-09, basis: "리더의 USER-DECISION 노트와 결정 로그 122: 사용자가 기본값대로 승인했어요(Q1~Q4). 승인 digest는 리더가 노트에 적은 값이고 작성 레인이 같은 head 7ab59810ed에서 `moai spec show`로 같은 값을 읽어 확인하고 옮겨 적었어요.", digest: "sha256:0b994887c0dbecf282af8b1982d1d91177912b3dc4f3442f74e9aef73a8c8876"}
---

# 훅이 예약어나 time 뒤의 변수 대입 때문에 가려진 명령을 판정해요

## Intent

`if X=1 rm -rf ../primary; then :; fi`가 Bash 경계 훅을 통과해요. 같은 명령을 `rm -rf ../primary`나 `X=1 rm -rf ../primary`로 쓰면 `delete-outside`로 거절되는데, `if`·`while`·`until`·`then`·`do`·`{`·`!` 같은 예약어나 `time` 바로 뒤에 변수 대입이 오면 훅이 그 대입 낱말(`X=1`)을 명령 낱말로 읽고 뒤의 `rm`을 인자로 넘겨요. 설치된 `moai`(4.2650.0-dev+107)에 텍스트만 판정시켜 확인했어요(2026-12-09): `rm`뿐 아니라 `find … -delete`와 `git -C … reset --hard`도 같은 자리에서 통과하고, `if GIT_DIR=<기본 체크아웃>/.git; then git reset --hard; fi`는 `GIT_DIR`이 판정에 반영되지 않아 통과해요. 대입이 없는 줄(`GIT_DIR=…; git reset --hard`)은 거절돼요.

앞서 프로세스 종료 규칙은 이 틈을 `ends_processes_behind`라는 우회로 그 규칙에만 막았어요. 이 SPEC은 같은 틈을 명령 낱말을 찾는 한 곳에서 막아, 모든 경계 판정(삭제, git 상태, 보호된 ref, 훅 건너뛰기, 프로세스 종료, 읽을 수 없는 값)이 가려진 명령에도 똑같이 적용되게 해요. 판정은 더 엄격해지는 쪽으로만 바뀌어요: 대입이 없는 같은 명령이 지금 거절되면 대입이 붙어도 거절돼요. 읽는 사람은 훅을 고치는 레인과 리더예요.

## Docs

- 훅은 예약어(`if`, `then`, `else`, `elif`, `do`, `while`, `until`, `!`, `{`)나 `time` 뒤에 변수 대입이 붙은 명령도, 대입이 없는 같은 명령처럼 판정해요. 거절 문구와 종류는 그대로예요.
- 예: `if X=1 rm -rf ../primary; then :; fi`는 `moai-boundary/delete-outside`로 거절돼요. `if X=1 rm -rf build; then :; fi`(자기 워크트리 안)는 통과해요.
- 대입만 있는 조건(`if GIT_DIR=<경로>; then …`)의 git 변수는 뒤의 명령 판정에 반영돼요.
- 훅 변경은 설치된 `moai`를 새 팁으로 다시 빌드해야 적용돼요.
- 읽은 자료: `src/hook_bash_boundary.rs`의 `walk` 중 명령 낱말을 찾는 부분(예약어 건너뛰기), `simple`, `command_words`, `command_word_unreadable`, 프로세스 종료 규칙의 우회(`ends_processes_behind`); 텍스트 판정 실측 14건(2026-12-09).

## Non-goals

- 새 거절 종류나 새 규칙은 더하지 않아요. 이미 대입 없는 명령에 걸리는 규칙을 대입이 붙은 모양에도 적용해요.
- 셸 스크립트 파일 안의 명령은 판정하지 않아요(훅은 Bash 호출의 글만 읽어요).
- `case`, 함수 정의, `coproc`은 지금처럼 읽을 수 없는 값으로 거절해요.
- `ends_processes_behind`를 지우지 않아요(Q3).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a Bash call has assignment words after a reserved word or `time` and then a command, the hook shall judge that command as the command word. · failure: none — a command it cannot read still gets the `unreadable` class as before.
- REQ-2: The hook shall give that command the verdict it gives the same command written without the assignment words, in every boundary class.
- REQ-3: The hook shall carry the folder that a `cd` behind such assignment words changes to the commands after it.
- REQ-4: When the words after a reserved word are assignments only, the hook shall keep the git variables among them for the commands after it, as it does for a line of assignments. · failure: none — a variable whose value cannot be read is kept as unreadable, as it is for a line of assignments.
- REQ-5: The hook shall let pass a command that passes without the assignment words and a command that is assignments only with no git variable.

## Acceptance

- AC-1 (REQ-1, REQ-2): in a temporary repository, `rm -rf <the other checkout>` behind `X=1` after each of `if`, `while`, `until`, `then`, `else`, `elif`, `do`, `!`, `{` and `time`, behind two assignments, and behind `command`, is refused as `delete-outside`; `find <the other checkout> -delete` is refused too; `git reset --hard` in another checkout is refused as `git-state`, a force push to `main` as `protected-ref`, `git commit --no-verify` as `hook-skip`, `pkill -f x` in a lane session as `process-kill`, and a command word made of an expansion (`if X=1 $CMD; then :; fi`) as `unreadable` · verify: `cargo test --offline --locked --test hook_bash_boundary_cli`
- AC-2 (REQ-3): `if X=1 cd <outside the session's checkout>; then rm -rf x; fi` is refused as `delete-outside` · verify: `cargo test --offline --locked --test hook_bash_boundary_cli`
- AC-3 (REQ-4): `if GIT_DIR=<the primary's .git>; then git reset --hard; fi` is refused as `git-state`, as `GIT_DIR=<the primary's .git>; git reset --hard` is · verify: `cargo test --offline --locked --test hook_bash_boundary_cli`
- AC-4 (REQ-5): `if X=1 rm -rf build; then :; fi` and `if X=1 ls; then :; fi` in the session's own worktree, `if X=1; then :; fi` and `time X=1 true` pass · verify: `cargo test --offline --locked --test hook_bash_boundary_cli`

## Scope

- write: `.moai/specs/SPEC-20261209-hook-assign-after-reserved-word/spec.md`
- write: `src/hook_bash_boundary.rs`, `tests/hook_bash_boundary_cli.rs`
- read-only: `src/hook_guards.rs`, `src/hook_path_boundary.rs` (they read the same words through `command_words`)
- forbidden: the real repositories of this machine in a test or a measured run

## Plan

1. 승인 뒤 RED: AC-1~AC-4를 `tests/hook_bash_boundary_cli.rs`에 둬요(통과 사례와 거절 사례를 같은 표에 둬요).
2. `src/hook_bash_boundary.rs`의 `simple`이 명령 낱말 자리의 대입 낱말을 앞에서부터 prefix로 떼어 내고 남은 낱말을 판정하게 고쳐요. 남은 낱말이 없으면 git 변수를 상태에 기록해요(REQ-4).
3. 버려도 되는 저장소에서 거절과 통과를 실제로 돌려요(`git init`하고 `.git`이 있는지 먼저 확인하고 `GIT_DIR`·`GIT_WORK_TREE`를 비워요).
4. `moai check affected --card`, guard-mutant 줄(tier 2), READY.

## Risks

- 같은 파일을 isaiah의 kill 가드 카드도 고쳐요. 구현 단계에서 먼저 랜딩한 쪽 위로 리더가 합쳐요.
- 지나친 거절이 레인의 일을 막을 수 있어요. 통과 사례(AC-4)를 거절 사례와 같은 파일에 고정해요.
- 가드는 설치된 `moai`가 새로 빌드되기 전까지 예전 동작이에요.

## Interview

- Q1: 고치는 자리는 어디로 할까요? 대안은 `if`·`while`·`until` 뒤와 삭제 규칙에만 막는 거예요. 실측에서 `{`, `do`, `then`, `time` 뒤도 같은 틈이었고 `find -delete`·`git reset`도 통과해서, 모든 규칙에 한 번에 막는 쪽이 낫다고 봐요. → A: 사용자 승인(2026-12-09, 기본값): 명령 낱말을 찾는 한 곳에서 모든 경계 판정에 적용해요(REQ-1, REQ-2).
- Q2: 대입만 있는 조건(`if GIT_DIR=<경로>; then git reset --hard; fi`)의 git 변수도 뒤의 명령 판정에 반영할까요? 지금은 이 변수가 사라져 통과해요. 대안은 이 SPEC에서 빼는 거예요. → A: 사용자 승인(2026-12-09, 기본값): 반영해요(REQ-4). 같은 줄을 대입 없이 쓰면 이미 거절돼요.
- Q3: 프로세스 종료 규칙의 옛 우회(`ends_processes_behind`)는 어떻게 할까요? 일반 수정이 들어가면 쓸모가 없어져요. 대안은 이 SPEC에서 지우는 거예요. → A: 사용자 승인(2026-12-09, 기본값): 지우지 않아요. 같은 코드 근처를 그 카드가 고치고 있어서, 둘이 랜딩된 뒤 정리 카드로 지워요.
- Q4: 이 가드를 observe(막지 않고 세기만 하는 단계)로 먼저 낼까요? → A: 사용자 승인(2026-12-09, 기본값): 아니요. 대입이 없는 같은 명령이 이미 거절되고 있어서 새 규칙이 아니고, 이 판정은 그 거절을 대입이 붙은 모양에도 넓힐 뿐이에요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 명령 낱말 자리의 대입 낱말은 `simple`이 prefix로 떼어 내고 남은 명령을 모든 규칙으로 판정해요. | 리더가 연 틈의 실측(2026-12-09)과 Q1의 기본값. | `simple`의 대입 떼기 분기를 지워요. |
| D-2 | 새 거절 종류와 observe 단계는 두지 않아요. | 이미 거절되는 명령의 다른 모양일 뿐이에요(Q4의 기본값). | 해당 없음. |

## Result

구현은 커밋 `053c88f2e4`와 그 보정 `21c7f8b47d`예요(베이스 `e015b699f4`). `cargo nextest run --test hook_bash_boundary_cli --test hook_kill_by_name_cli`는 68개가 모두 통과해요. 고치기 전에 새 테스트 7개 가운데 6개가 실패했고(거절돼야 할 명령이 `None`), 통과 고정 테스트(AC-4)는 그때도 통과했어요. `cdpath` 테스트는 그 뒤에 더했고 뮤턴트로 확인했어요.

보정은 자동 보안 검사가 찾은 퇴행이에요: 대입을 명령 낱말로 읽던 때는 `if P=$(pgrep x); then kill $P; fi`가 `unreadable`로 우연히 거절됐는데, 대입을 prefix로 떼어 내자 찾기 명령 결과를 담은 이름의 기록이 빠져 레인의 `kill $P` 규칙을 통과했어요(새 빌드로 실측해 확인). 대입만 있는 줄이 하던 것처럼 그 이름을 기록해 `process-kill`로 거절되고, 이 모양의 테스트를 더했어요(REQ-4의 "대입만 있는 줄과 같게"에 들어가요). 같은 줄 때문에 `hook_kill_by_name_cli`의 통과 목록에 있던 `if X=1 $zzcmd; then :; fi`는 목록에서 뺐어요: 명령 낱말이 펼침이라 대입이 없을 때처럼 `unreadable`이고(REQ-2), 그 판정은 `ac1_an_expansion_behind_an_assignment_is_unreadable`이 고정해요. 인수 기준별 결과예요.

- AC-1: met · `ac1_*` 테스트가 대입 낱말을 앞에 둔 18가지 모양(`if`·`!`·`while`·`until`·`then`·`else`·`elif`·`do`·`{`·`time`·`command`·`sudo`·`env`)마다 대입이 없는 같은 모양과 같은 판정인지 확인해요. 삭제(`rm`, `find -delete`)는 `delete-outside`, `git -C <다른 체크아웃> reset --hard`는 `git-state`, `git push origin HEAD:NeXT`는 `protected-ref`, `--no-verify`는 `hook-skip`, 레인의 `pkill`은 `process-kill`, 펼침으로 된 명령 낱말은 `unreadable`이에요. `CDPATH`와 `cdpath`도 같은 줄처럼 폴더를 읽을 수 없게 해요.
- AC-2: met · `if X=1 cd <밖>; then rm -rf x; fi`, `{ X=1 cd <밖>; … }`, `time X=1 cd <밖>; …`가 `delete-outside`예요.
- AC-3: met · `if GIT_DIR=<기본 체크아웃>/.git; then git reset --hard; fi`, `while …`, `{ GIT_WORK_TREE=…; … }`가 `git-state`예요. 찾기 명령 결과를 담은 이름(`if P=$(pgrep x); then kill $P; fi`)은 레인에서 `process-kill`이에요.
- AC-4: met · 자기 워크트리 안의 `if X=1 rm -rf build`, `if X=1 ls`, `if X=1; then :; fi`, `time X=1 true` 등이 통과해요.

버려도 되는 저장소의 실측(저장소를 `git init`하고 `.git`을 확인했어요)에서, 새로 빌드한 훅은 거절돼야 할 12건을 모두 거절했고(삭제 6건·`git reset` 2건·`process-kill` 4건) 거절된 명령은 실행하지 않았어요. 통과해야 할 3건은 실제로 실행해 exit 0이었어요. 같은 입력 15건 가운데 삭제와 `git reset` 8건을 설치된 `moai`(4.2650.0-dev+107)는 통과시켰고, `pgrep` 결과 3건은 `unreadable`로, `pkill` 1건은 `process-kill`로 거절했어요. 뮤턴트 6개(대입 떼기, prefix 기록, git 변수 기록, `cdpath` 거절, 찾기 결과 이름 기록 둘)는 모두 테스트에 잡혔어요.

옛 우회 `ends_processes_behind`는 지우지 않았어요(Q3). 같은 파일을 고치는 kill 가드 카드가 랜딩된 뒤 정리 카드로 지워요.
