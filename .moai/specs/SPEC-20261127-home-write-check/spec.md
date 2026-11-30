---
id: SPEC-20261127-home-write-check
title: "HOME 상태에 쓰는 모든 명령이 공통 쓰기 검사 하나를 거쳐요"
status: approved
revision: 8
created: 2026-11-27
approval:
  by: user
  at: 2026-11-30
  basis: "개정 8: C-613 노트 11581(리더 기록: 사용자가 리더 세션의 AskUserQuestion 에서 'SPEC 개정 8, 예외로 적기 (추천)'을 골랐고 제품 코드는 바꾸지 않아요. 질문의 내용은 노트 11576)을 근거로 이 레인이 옮겨 적었어요. 이 레인은 그 선택을 직접 보지 않았고, 사용자는 개정 8 의 글이나 digest 를 직접 보지 않았어요. 선택의 글에 없고 이 레인이 정한 것은 AC-5 와 D-33 의 문장이에요. 개정 7 의 근거: C-613 노트 11525(사용자가 리더 세션의 질문 도구에서 직접 '추천대로 개정 7 승인 (추천)'을 골랐고 설명에 '글이 오면 리더가 이 선택과 맞는지 확인하고, 다시 여쭤보지 않아요. 이번에 고르시면 그 개정의 승인으로 기록해요'가 있어요), 노트 11526('따로 카드, 개정 7에는 예외로 (추천)', 그 선택이 11525 의 승인에 함께 들어가요), 노트 11530(LEADER-CHECK: 리더가 head aaa33f7f8f 의 초안이 선택과 맞는지 확인)을 근거로 이 레인이 옮겨 적었어요. 이 레인은 그 선택을 직접 보지 않았고, 사용자는 개정 7 의 글이나 digest 를 직접 보지 않았어요. 선택의 글에 없고 이 레인이 정한 것은 go·mixed 에서 tidy-apply 전체 거절, 영수증 검사에 필요한 파일 목록, ③을 옮겨 넣기·옮겨 내기·지우기로 읽기, 랜딩 정리가 error 로만 남기기이고, 리더가 노트 11530 에서 받아들였어요. D-28 과 D-32 의 '2026-11-30 UTC' 는 현지 날짜를 잘못 적은 것이고 UTC 로는 2026-11-29 예요(확인받은 글을 바꾸지 않으려고 남겼어요). 앞선 개정의 승인 근거는 개정 6 이 노트 11514·11517 의 2)·11519, 개정 5 가 노트 11410·11414, 개정 4 가 C-199 노트 11326 과 C-613 노트 11360, 개정 3 이 노트 11279 예요"
  digest: "sha256:faeaabc7758ddec9f6d74e978038c478cca66ecdf9338ab225ed71eb7b250813"
---

# HOME 상태에 쓰는 모든 명령이 공통 쓰기 검사 하나를 거쳐요

## Intent

카드 C-613 은 C-199(HOME 해석기를 `~/.moai` 하나로 고정) 앞에 놓인 순서 게이트예요. 사용자 결정(2026-11-27, C-199 노트 10937 답 1, "쓰기 검사를 먼저 넣음 (Recommended)")이 그 이유예요. 지금 해석기(`home_root::path`)는 Go 세대·mixed·interrupted·refuse 로 판정된 `~/.moai` 를 만나면 `~/.moai-cli` 로 돌려서, 그런 HOME 에 새 파일을 섞어 쓰지 않아요. 고정하고 나면 그 돌림이 없어져서, HOME 에 쓰는 곳들이 v3(Go) 사용자의 폴더에 곧바로 써요. 오늘 그 판정을 스스로 거절하는 쓰기는 둘뿐이에요: `home_root::backup_root`(`src/home_root.rs:59-69`)와 레저의 `check_home_ready`(`src/ledger/open.rs:239-256`). 나머지 쓰기 지점은 검사가 없어요(아래 Plan 의 표, 2026-11-27 `6bd9720827` 에서 읽음).

이 SPEC 은 그 쓰기 지점들이 부르는 검사 함수 하나(`home_write::check`)를 만들고, 명령을 쓰기 전에 멈춰 세운 뒤 `moai update` 의 정리 단계를 안내해요. 정리 명령 자체(`moai update --confirm-home` 등)와 미리보기·읽기 명령은 막지 않아요. 새 쓰기 지점이 검사를 빼먹으면 실패하는 소스 스캔을 함께 넣어요. 이 카드가 랜딩되기 전에는 C-199 의 해석기 고정(REQ-16)이 랜딩되지 않아요.

판정 기준은 `state_root::classify_home` 의 세대 이름이에요. 거절은 `go`, `mixed`, `interrupted`, `refuse` 넷이고 `none`, `empty`, `unknown`, `rust`, `rust-first` 는 통과해요. `unknown` 이 통과해야 하는 까닭은 Go 정리(retire) 직후의 `~/.moai` 가 `unknown` 또는 `empty` 라서, 정리를 마친 사용자가 다시 쓸 수 있어야 하기 때문이에요.

이 SPEC 은 tier 2(HOME, 게이트)이고 코드 전에 사용자의 승인이 필요해요. 이 초안은 코드를 바꾸지 않아요.

**개정 3 (2026-11-29, 사용자 승인: 노트 11279).** 개정 2 의 승인 뒤에 두 가지가 실행으로 드러났어요. 하나, D-4 대로 정리 명령에 검사만 걸면 Go 스킬·에이전트 정리가 어느 HOME 에서도 돌 수 없어요: 정리는 `~/.moai/user-assets.json` 으로만 증명하는데 그 파일이 있으면 HOME 이 거절되고, `--confirm-home` 은 그 파일을 은퇴시켜요. 둘, `state/active-sessions.json` 이 있는 `mixed` HOME 은 정리 단계가 공유 이름 `state/` 를 통째로 남겨서 정리 뒤에도 `mixed` 이고, 안내하는 정리 토큰은 더 나오지 않아요(막다른 길). 사용자가 2026-11-29 에 고른 답(C-613 노트 11273)은 (1) 검사를 걸고 정리가 은퇴 기록의 Go 목록도 읽기, (2) Go 세션이 살아 있지 않을 때 정리 단계가 그 레지스트리 파일도 은퇴시키기예요. 같은 날 고른 종료 코드(노트 11244)도 REQ 로 적어요. 개정 3 이 바꾸는 것은 REQ-13~REQ-26, AC-16~AC-24, D-18~D-25 와 그 설계 문단이에요.

**개정 4 (2026-11-29, 승인 근거: C-199 노트 11326, C-613 노트 11360).** C-199 가 해석기를 `~/.moai` 하나로 고정하고 보관 명령 밖에서 `~/.moai-cli` 를 열지 않기로 해서, 개정 3 의 "상태 폴더의 옛 보관도 `cleanup-revert` 가 되돌린다"와 부딪혀요. 사용자가 2026-11-29 에 "못 찾는 대로 두기"를 골랐어요(C-199 노트 11326 의 선택 1): `cleanup-revert` 는 `~/.moai-cli/cleanup` 의 앞선 보관을 거절하고 아무것도 옮기지 않으며, 파일은 남고 `manifest.tsv` 를 보고 손으로 옮겨요. 이 수정은 이 카드가 해요(C-613 노트 11357). 개정 4 가 바꾸는 것은 REQ-26, AC-24, D-25, 위험 칸의 한 줄이에요.

**개정 5 (2026-11-29, 승인 근거: C-613 노트 11410·11414).** AC-5 의 거절 HOME 가운데 `~/.moai` 가 파일인 HOME 에서 `ledger-status` 가 종료 1 이에요(남은 임시 파일 찾기가 "폴더가 아님" 오류를 그대로 올려요. 이 SPEC 의 변경 때문이 아니에요, C-613 노트 11407). 사용자가 2026-11-29 에 "한 줄 고치기, 범위 추가"를 골랐어요(C-613 노트 11410). 개정 5 가 바꾸는 것은 Scope 의 한 줄뿐이고 요구와 기준 글은 그대로예요.

**개정 6 (2026-11-29 UTC, 승인 근거: C-613 노트 11514·11517·11519).** 거절 HOME 에서 `moai card` 쓰기의 거절 글이 그 상태를 푸는 방법을 말하지 않아, 카드 기준 1("names the moai update step")과 부딪혀요(C-613 노트 11512·11518). D-16 과 REQ-10 이 그 글을 고정했어요. 사용자의 선택은 셋이에요. (1) "SPEC 개정 6, 한 줄 더하기": 거절 동작은 그대로 두고 앞서 정한 예외 둘(D-8, D-10)을 분명히 적어요(노트 11514). (2) `ledger-recover-plan` 을 AC-5 의 예외로 적어요(노트 11517 의 2). (3) "네 상태 모두 상태별 안내 한 줄": 레저의 기존 거절 문장은 그대로 두고, 네 상태 모두 그 뒤에 `home_write` 의 상태별 안내(AC-2 의 글)를 한 줄로 붙여요(노트 11519, 11517 의 1 을 대신함). 개정 6 이 바꾸는 것은 Non-goals 한 줄, REQ-4, REQ-10, REQ-27, REQ-28, REQ-29, AC-3, AC-5, AC-8, AC-25, D-26, D-27 과 그 설계 문단, Scope 한 줄이에요.

**개정 7 (2026-11-29 UTC, 승인 근거: C-613 노트 11525·11526·11530).** 조각 4 를 코드로 다시 읽어 검사가 빠지거나 글과 다른 곳을 찾았어요(C-613 노트 11523·11524). 사용자의 선택은 다섯이에요. (1) `tidy-apply`·`tidy-restore` 를 쓰기 범위에 넣고 검사를 걸어요(노트 11525 의 ①). (2) 저장소를 HOME 으로 전환한 프로젝트의 apply 영수증과 forge outbox 도 검사를 걸어요(②). (3) `worktree-gc-apply`·`worktree-move-apply` 는 HOME 아래를 바꾸게 될 때만 거절해요(③). (4) `card sweep --dry-run` 은 AC-5 의 예외예요(④). (5) `bundle add`·`bundle remove` 는 이름 붙인 예외이고 판정을 고치는 일은 카드 C-630 이 해요(노트 11526). 개정 7 이 바꾸는 것은 Non-goals 한 줄, REQ-3, REQ-4, REQ-30~REQ-38, AC-3, AC-5, AC-26~AC-30, D-28~D-32 와 그 설계 문단, Scope, Risks 예요.

**개정 8 (2026-11-30 UTC, 승인 근거: C-613 노트 11581).** AC-5 의 계획·미리보기 명령을 모두 테스트 행으로 채워 보니 다섯 행이 거절 HOME 에서 0 이 아닌 종료로 답해요(C-613 노트 11576). 이 SPEC 전부터의 답이고 HOME 은 그대로예요. 사용자의 선택은 "SPEC 개정 8, 예외로 적기"예요. 제품 코드는 바꾸지 않아요. 개정 8 이 바꾸는 것은 AC-5, D-33, Interview 한 줄이에요.

## Non-goals

- `bundle add`·`bundle remove` 에 검사를 거는 일과, 이 두 명령이 쓰는 `~/.moai/user-assets.json` 을 Go 표식으로 읽는 판정(`home_state`)을 고치는 일. 판정 수정은 카드 C-630 이 해요(개정 7, D-32).
- 해석기를 `~/.moai` 로 고정하는 일(C-199)과 이동기 `home-install-*` 삭제. 이 SPEC 은 그 카드가 쓸 검사만 먼저 놓아요.
- `moai update` 정리 단계(`--confirm-home`, `home-retire-*`)에 검사를 거는 일. 이 단계는 막지 않아요. 동작 변경은 개정 3 의 한 가지(세션 레지스트리 파일 하나를 함께 은퇴, REQ-18~REQ-21)뿐이고, 공유 이름 `state/` 의 다른 파일은 그대로 둬요.
- 은퇴한 Go 목록으로 정리의 대상 종류를 넓히는 일. 정리가 보는 자리와 판정(바이트가 목록과 같을 때만 보관)은 그대로예요.
- 이 변경 전에 Go HOME 에서 만든 정리 보관을 되돌리는 새 길. 위험 칸에 적어요.
- `backup_root` 와 `check_home_ready` 의 동작 변경, 그리고 두 거절의 기존 문장 변경. 글에서 바뀌는 것은 개정 6 의 안내 한 줄(REQ-27, REQ-29)뿐이에요.
- 새 명령, 새 도움말 항목, 설정 변경.
- 프로젝트 쪽 `<project>/.moai` 쓰기와 `~/.claude` 안의 쓰기 자체(`moai update` 가 한 번에 쓰는 묶음의 입구 검사는 REQ-5).
- 실제 `~/.moai`, `~/.moai-cli` 읽기. 모든 시험은 임시 HOME 이에요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
<!-- This check starts in observe: record the would-block count and the false positives in the Result, and leave the switch to enforce to a recorded decision. -->
- REQ-1: The `home_write::check` function shall classify the HOME it is given with `state_root::classify_home` and refuse the generations `go`, `mixed`, `interrupted` and `refuse` and no other.
- REQ-2: The refusal of `home_write::check` shall say that nothing was written, name the way out that clears the refused state for its generation and its reason, and use no internal term.
- REQ-3: When a command in the write-point table other than those REQ-38 names writes HOME state, the command shall call `home_write::check` before its first write.
- REQ-4 (REQ-3): IF `home_write::check` refuses, THEN the command shall stop with a non-zero exit before it writes anything under HOME, except for the writes REQ-28 and REQ-38 name.
- REQ-5: When `moai update` is applied, the update shall call `home_write::check` once before its first write of any kind.
- REQ-6 (REQ-5): IF `home_write::check` refuses, THEN the update shall stop as a whole with a non-zero exit before it writes under HOME or in the Claude settings folder.
- REQ-7: A plan command or a preview command or a read-only command shall not call `home_write::check`.
- REQ-8: A clean-up command in the exempt table shall not call `home_write::check`.
- REQ-9: A command in the write-point table shall write exactly what it wrote before this change on a HOME of generation `none`, `empty`, `unknown`, `rust` or `rust-first`.
- REQ-10: The refusals of `backup_root` and of `check_home_ready` shall keep their existing sentence and their behaviour.
- REQ-11: The `home_write_scan` test shall report one line for each production use of a HOME-root function that its table does not list, for each entry row whose function lacks the check, and for each table row that the source no longer has.
- REQ-12: The `home_write_scan` test shall fail on a reported line only in its enforce mode, which a recorded decision switches on.
- REQ-13: When `cleanup-apply` or `cleanup-revert` or `moai update --confirm-cleanup` runs, the command shall call `home_write::check` before its first write.
- REQ-14 (REQ-13): IF `home_write::check` refuses, THEN the clean-up command shall stop with a non-zero exit before it moves any file or writes any record.
- REQ-15: When the state folder holds no Go asset list and a retire record of this HOME shows that list as moved and not restored, the clean-up plan and apply shall prove Go items with the list of the newest such record.
- REQ-16 (REQ-15): IF no such record and list can be read as a plain file of this HOME under `.moai-go-retired` within the size bound without following a link, THEN the clean-up shall archive nothing on the strength of a retired list.
- REQ-17: The clean-up shall keep every skill folder and agent file that the running build installs, whichever list would prove it.
- REQ-18: When the home part keeps the `state` folder as a shared name and that folder holds the regular file `state/active-sessions.json`, the home part shall list and move that one file into the retire folder and leave every other entry of `state` where it is.
- REQ-19 (REQ-18): IF a Go session is live or cannot be judged, THEN the home part shall stop as a whole before any move.
- REQ-20: While another entry of the home part is skipped as in use, the home part shall keep the Go session registry with the other Go marker holders.
- REQ-21: When `home-retire-revert` runs for a retire that moved the Go session registry, the revert shall put that file back at `state/active-sessions.json`.
- REQ-22 (REQ-21): IF a file already stands there or `state` is a link or not a folder, THEN the revert shall overwrite nothing and report that item as not put back.
- REQ-23: When a `moai update` run without `--confirm` and without a tidy pick has applied one part and cannot do a later switch or git hooks part, the update shall print the answer with the results and undo commands of what ran and exit non-zero · failure: none — the printed answer is the report of the part that was not done.
- REQ-24: When the clean-up apply writes its archive, the apply shall place it under `<HOME>/.moai/cleanup` whatever folder the state resolver gives.
- REQ-25 (REQ-24): IF `<HOME>/.moai` or its `cleanup` entry is a link or not a folder, THEN the apply shall stop before any move.
- REQ-26: When `cleanup-revert` looks for an archive, the revert shall read only the `<HOME>/.moai/cleanup` folder · failure: none — a stamp not found there keeps the existing refusal, also where an earlier archive of that stamp stands in `<HOME>/.moai-cli/cleanup`.
- REQ-27: When `check_home_ready` refuses a HOME of generation `go`, `mixed`, `interrupted` or `refuse`, the refusal shall add one line after its existing sentence that holds the `home_write::check` text of that HOME · failure: none — the line is part of a refusal and changes neither what is refused nor what is written.
- REQ-28 (REQ-3): IF `home_write::check` refuses a hook receipt write, an edit diagnostics write or the `star-ask --dismiss` write, THEN that caller shall skip the HOME write and keep its exit code.
- REQ-29: When a ledger write is refused for a link on a HOME that `home_write::check` refuses, the refusal shall add the same line after its existing sentence · failure: none — the line changes neither what is refused nor what is written.
- REQ-30: When `tidy-apply` or `tidy-restore` runs, the command shall call `home_write::check` before its first write.
- REQ-31 (REQ-30): IF `home_write::check` refuses, THEN the tidy command shall stop with a non-zero exit before it moves, deletes or records anything.
- REQ-32: When a project command would write an apply receipt, a receipt backup or a forge outbox entry to a store switched into HOME, the command shall call `home_write::check` before its first change of any kind.
- REQ-33 (REQ-32): IF `home_write::check` refuses, THEN the command shall stop with a non-zero exit before it changes a project file, writes under HOME or sends a remote write.
- REQ-34: While a project keeps its receipt store and its outbox on the project side, these commands shall not call `home_write::check`.
- REQ-35: When `worktree-gc-apply` or `worktree-move-apply` would add, move or remove a path under a HOME state folder, the command shall call `home_write::check` before its first change.
- REQ-36 (REQ-35): IF `home_write::check` refuses, THEN the worktree command shall stop with a non-zero exit before it changes anything.
- REQ-37: When the landing cleanup meets the refusal of REQ-36, the cleanup shall report it in its own answer and leave the landing unaffected · failure: none — this line is itself the failure path of the cleanup.
- REQ-38: The commands `bundle add` and `bundle remove` shall write without calling `home_write::check`.

## Acceptance

- AC-1 (REQ-1): 아홉 세대 각각의 임시 HOME 에서 `check` 가 거절 넷만 `Err` 로 답하고, `backup_root` 와 `check_home_ready` 가 같은 열 가지 HOME 에서 같은 거절 집합을 내요. · verify: `cargo nextest run --offline --locked --lib -E 'test(home_write)'`
- AC-2 (REQ-2): 거절 글이 "아무것도 쓰지 않았어요"로 시작하고, `go`·`mixed` 는 `moai update` 의 Go 정리 단계(`--confirm-home`)를, `interrupted` 는 옛 폴더를 손으로 되돌리는 길(HOME 단계에 풀어 주는 명령이 없어요, Plan 의 표)을, `refuse` 는 이유 다섯(링크, 폴더가 아닌 것, 더 새로운 표식, 읽을 수 없는 표식, 폴더 모양 오류)마다 그 이유가 고칠 것을 말하고, "verdict" 같은 내부 말이 없어요. · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(the_refusal_text_names_the_way_out_per_class)'`
- AC-3 (REQ-3, REQ-4, REQ-28): 표의 명령이 `go`, `mixed`, `interrupted`, `refuse` 임시 HOME 에서 모두 0 이 아닌 종료 코드로 멈추고, 실행 전후 `TempHome::snapshot` 이 같고(새 `.moai-cli` 폴더가 없어요), 거절 글이 AC-2 의 글이에요. 예외는 셋이고 셋 다 HOME 에 아무것도 쓰지 않아요: `moai card` 같은 레저 쓰기는 레저의 기존 거절 문장으로 답하고 그 뒤 줄에 AC-2 의 글(영어판)이 붙어요(D-16, D-26, REQ-27, REQ-29). `star-ask --dismiss` 는 종료 0 으로 `written: false` 와 거절 사유를 답해요(D-10). 훅 영수증과 편집 진단은 HOME 쓰기만 건너뛰고 그 명령의 종료 코드는 그대로예요(D-8). (개정 7) `bundle add`·`bundle remove` 는 이 기준의 명령에서 빠지는 이름 붙인 예외이고 거절 HOME 에서도 지금처럼 HOME 에 써요(REQ-38, D-32). 전환한 저장소에 쓰는 명령과 worktree 두 명령은 HOME 에 쓰게 되는 경우에만 거절하고 AC-27~AC-29 가 판정해요. · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(a_refused_home_stops_every_listed_write_command_before_its_first_write)'`
- AC-4 (REQ-5, REQ-6): 거절 HOME 에서 `moai update --confirm <digest>` 가 통째로 멈춰 HOME 과 Claude 설정 폴더(`.claude`)에 아무것도 쓰지 않고, 모델 단계(`update_models::stage_with`)도 같은 글로 멈춰요. · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(update_confirm_stops_as_a_whole_on_a_refused_home)'`
- AC-5 (REQ-7): 같은 임시 HOME 에서 계획·미리보기·읽기 명령(`moai update` 확인 없이, `*-plan`, `ledger-status`, `key-status`)이 종료 0 으로 답하고 snapshot 이 같아요. 예외는 둘이에요: `ledger-recover-plan`(D-27)과 `card sweep --dry-run`(개정 7, D-31)은 레저 자체 거절을 따라 거절 HOME 에서 멈춰요(둘 다 이 SPEC 전부터의 동작이고 바꾸지 않아요). 그때도 snapshot 은 같아요. (개정 8, D-33) 다음 다섯 행도 예외예요: `interrupted` HOME 과 `.moai` 가 파일인 `refuse` HOME 에서 `tidy-plan` 과 `tidy-inventory` 는 "no `.moai` folder under <home>" 로, 같은 `refuse` HOME 에서 `card orchestrate plan` 은 "ledger file write failed: Not a directory (os error 20)" 로 0 이 아닌 종료예요. 다섯 다 지금의 답을 바꾸지 않고, snapshot 은 같아요. · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(plan_and_preview_commands_still_answer_on_a_refused_home)'`
- AC-6 (REQ-8): Go HOME 에서 `home-retire-plan` 과 `home-retire-apply` 가 거절 없이 돌고, 그 뒤 같은 `key-set` 이 통과해요(정리 뒤 `unknown` 이나 `empty` 가 통과함을 같이 보여요). · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(a_go_home_can_use_the_clean_up_step_and_then_write)'`
- AC-7 (REQ-9): `none`, `empty`, `unknown`, `rust`, `rust-first` HOME 에서 표의 명령이 이 변경 전과 같은 종료 코드와 같은 파일을 만들어요. · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(a_ready_home_is_written_as_before_by_every_listed_command)'`
- AC-8 (REQ-10): `backup_root` 의 거절 글은 바이트 단위로 그대로예요. `check_home_ready` 의 기존 문장도 바이트 단위로 그대로이고, 거절 네 세대 모두 그 뒤에 REQ-27 의 한 줄이 붙어요. 기존 레저 테스트가 통과해요. · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(the_four_existing_refusals_keep_their_exact_text)'`
- AC-9 (REQ-11): 스캔이 표에 없는 사용, 검사를 부르지 않는 입구 행, 소스에 없는 표 행을 각각 한 줄로 알리고, 주석·문자열·`#[cfg(test)]` 안은 세지 않아요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(an_unlisted_root_use_is_reported_and_enforce_fails)'`
- AC-10 (REQ-11, REQ-12): 체크인된 소스가 표와 같고(관찰 모드는 보고하고 통과, enforce 는 다르면 실패), 스캔이 레지스트리에 올라 있어요. · verify: `cargo nextest run --offline --locked --test home_write_scan -E 'test(every_home_root_use_in_product_code_is_classified)'`
- AC-11 (REQ-4): 위험한 길 실행. 실제 바이너리를 임시 HOME 에서 돌려, 거절 넷, HOME 의 상태 폴더(`.moai`)가 HOME 안 폴더를 가리키는 링크, 링크 대상이 다른 임시 폴더인 경우, Go HOME 안에 열린 파일이 있는 경우에도 멈추고, 모든 snapshot 이 같고 링크 대상이 그대로예요. · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(the_dangerous_path_runs_stop_and_change_nothing)'`
- AC-12 (REQ-9): 이 카드의 범위로 `moai check affected` 를 맨몸으로 한 번 돌린 결과 요약이 `result=PASS` 이고, 거절 HOME 에서 쓰기 명령을 돌리던 기존 테스트는 통과하거나 의도해서 고쳐요(고친 것은 Result 에 적어요). · verify: `moai check affected <base>..<head>`
- AC-13 (REQ-2, REQ-8): 거절에서 풀림까지 한 줄로 이어지는지 `interrupted` 로 보여요. `.moai-backup` 만 있고 `.moai` 가 없는 HOME 에서 `key-set` 이 거절되고, 글이 말한 대로 시험이 `.moai-backup` 을 `.moai` 로 되돌린 뒤(사용자의 손 단계) `moai update` 미리보기가 정리 단계와 토큰을 보이고, `--confirm-home <토큰>` 만 적용하면 같은 `key-set` 이 통과해요. · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(an_interrupted_home_gets_out_by_the_stated_steps_and_then_writes)'`
- AC-14 (REQ-2): `refuse` 이유 다섯 각각의 HOME 에서 글이 그 이유가 고칠 것을 말하고, 시험이 그 한 가지를 고치면(링크를 지우고 폴더로 두기, 파일을 옆으로 옮기기, 읽을 수 없는 표식 파일을 옆으로 옮기기; 더 새로운 표식과 폴더 모양 오류는 글만 확인) 같은 명령의 거절이 풀려요. · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(each_refuse_reason_names_what_to_fix_and_the_fix_clears_it)'`
- AC-15 (REQ-5, REQ-6, REQ-8): `go`·`mixed` 임시 HOME 에서 `moai update`(확인 없이)의 미리보기가 정리 단계의 토큰과 칠 명령(`--confirm-home <토큰>`)을 보이고, `moai update --confirm <digest> --confirm-home <토큰>` 을 함께 주면 아무것도 쓰기 전에 멈추고 글이 "정리 단계만 먼저"라고 말하고, `--confirm-home <토큰>` 만 주면 적용되고, 그 뒤 새 미리보기의 `--confirm <digest>` 가 통과해요. · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(a_go_home_update_runs_the_clean_up_first_and_then_confirms)'`
- AC-16 (REQ-13, REQ-14): `go`, `mixed`, `interrupted`, `refuse` 임시 HOME 에서 `cleanup-apply`, `cleanup-revert`, `moai update --confirm-cleanup <토큰>` 이 0 이 아닌 종료 코드로 멈추고 HOME 전체의 snapshot 이 같고 거절 글이 AC-2 의 글이에요. · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(the_clean_up_commands_stop_on_a_refused_home)'`
- AC-17 (REQ-15): Go 목록이 증명하는 Go 스킬 폴더와 Go 에이전트가 있는 Go HOME 에서 `--confirm-home` → 새 미리보기의 `--confirm-cleanup` → `--confirm` 순서가 모두 통과하고, 두 항목이 보관되고, `cleanup-revert` 가 바이트 단위로 되돌려요. · verify: `cargo nextest run --offline --locked --test update_cleanup_cli -E 'test(after_the_home_part_the_clean_up_reads_the_retired_go_list)'`
- AC-18 (REQ-16): 되돌린 은퇴, 다른 HOME 의 기록, 기록 폴더나 목록이 링크인 경우, 크기를 넘는 목록, 읽을 수 없는 목록에서 정리 계획이 Go 목록 근거로 보관하는 항목이 없고 링크 대상이 그대로예요. · verify: `cargo nextest run --offline --locked --test update_cleanup_cli -E 'test(a_retired_list_that_cannot_be_trusted_proves_nothing)'`
- AC-19 (REQ-17): Go 목록이 이 빌드가 설치한 `moai-html-report` 스킬과 `moai-*` 에이전트 파일과 같은 바이트를 적어도 정리가 그것을 남겨요. · verify: `cargo nextest run --offline --locked --test update_cleanup_cli -E 'test(the_clean_up_keeps_what_this_build_installs)'`
- AC-20 (REQ-18): `state/active-sessions.json` 과 다른 `state/` 파일이 있는 `mixed` 임시 HOME 에서 `--confirm-home` 이 레지스트리 파일만 은퇴 폴더로 옮기고 다른 파일은 바이트가 같고, 새 미리보기의 `--confirm <digest>` 가 통과해요. · verify: `cargo nextest run --offline --locked --test home_retire_cli -E 'test(the_home_part_retires_the_go_session_registry_of_a_mixed_home)'`
- AC-21 (REQ-19, REQ-20): 살아 있는 pid, 잠긴 레지스트리, 읽을 수 없는 레지스트리에서는 아무것도 옮기지 않고, 다른 항목이 사용 중이면 레지스트리가 남아요. · verify: `cargo nextest run --offline --locked --test home_retire_cli -E 'test(a_live_or_unjudged_go_session_keeps_the_registry)'`
- AC-22 (REQ-21, REQ-22): `home-retire-revert` 가 레지스트리를 같은 바이트로 되돌리고, 그 자리에 새 파일이 있거나 `state` 가 링크면 아무것도 덮어쓰지 않고 되돌리지 못한 항목으로 알려요. 같은 테스트가 위험한 길을 실제 바이너리로 돌려요: `state` 가 HOME 밖 폴더를 가리키는 링크, 레지스트리가 밖의 파일을 가리키는 링크인 HOME 에서 링크 대상이 그대로예요. · verify: `cargo nextest run --offline --locked --test home_retire_cli -E 'test(the_retire_revert_puts_the_registry_back_and_follows_no_link)'`
- AC-23 (REQ-23): switch 가 검사에 거절되거나 switch·git hooks 가 실패한 부분 실행이 앞 결과와 되돌리기 명령을 출력하고 종료 1 이에요(JSON 과 화면). · verify: `cargo nextest run --offline --locked --test update_switch_cli -E 'test(/^a_switch_|^a_git_hooks_error_/)'`
- AC-24 (REQ-24, REQ-25, REQ-26): 사용자 항목이 남은 Go HOME 에서 `--confirm-home` → `--confirm-cleanup` 의 보관이 `<HOME>/.moai/cleanup` 에 놓이고 그 단계까지 `<HOME>/.moai-cli` 가 생기지 않고, `<HOME>/.moai-cli/cleanup` 에만 있는 앞선 보관은 `cleanup-revert` 가 거절하고 아무것도 옮기지 않고(보관 파일은 그대로 남아요), `<HOME>/.moai/cleanup` 이 링크면 아무것도 옮기지 않아요. · verify: `cargo nextest run --offline --locked --test update_cleanup_cli -E 'test(the_clean_up_archive_stays_under_the_moai_folder)'`
- AC-25 (REQ-27, REQ-29): `go`, `mixed`, `interrupted`, `refuse` 임시 HOME 과 `.moai` 가 링크인 HOME 에서 `moai card add` 의 거절이 기존 문장 다음 줄에 그 HOME 의 `home_write::check` 영어 글을 그대로 담고(`go`·`mixed` 는 그 줄이 `moai update` 와 `--confirm-home` 을 말해요), 종료 코드가 0 이 아니고, HOME 의 snapshot 이 같아요. · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(a_refused_card_write_names_the_step_for_its_state)'`
- AC-26 (REQ-30, REQ-31): `go`, `mixed`, `interrupted`, `refuse` 임시 HOME 에서 `tidy-apply` 와 `tidy-restore` 가 0 이 아닌 종료 코드로 멈추고, HOME 의 snapshot 이 같고, 거절 글이 AC-2 의 글이에요. 통과하는 HOME 에서는 기존 `home_tidy_cli` 테스트가 통과해요(거절 세대로 판정되던 픽스처는 의도해서 고치고 Result 에 적어요). · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(the_tidy_commands_stop_on_a_refused_home)'`
- AC-27 (REQ-32, REQ-33, REQ-34): 저장소를 HOME 으로 전환한 임시 프로젝트(`claim-release` 행과 같은 방식)와 거절 네 세대의 HOME 에서 `project-apply`, `agents-apply`, `generation-apply`, `github-apply`, `project-ci-apply` 가 0 이 아닌 종료 코드로 멈추고, 프로젝트 파일과 HOME 의 snapshot 이 같아요. 전환하지 않은 프로젝트에서는 같은 HOME 에서도 전처럼 돌아요. · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(a_switched_project_on_a_refused_home_changes_nothing)'`
- AC-28 (REQ-32, REQ-33): 같은 전환 프로젝트에서 `forge-report` 가 0 이 아닌 종료 코드로 멈추고, 원격에 쓰기 요청이 0건이고 HOME 의 snapshot 이 같아요. · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(a_switched_outbox_on_a_refused_home_sends_no_write)'`
- AC-29 (REQ-35, REQ-36, REQ-37): 거절 HOME 의 상태 폴더 아래 worktree 가 걸린 `worktree-gc-apply`(지우기)와 `worktree-move-apply`(옮겨 넣기, 옮겨 내기)가 아무것도 바꾸기 전에 0 이 아닌 종료 코드로 멈추고, HOME 아래를 바꾸지 않는 계획은 같은 HOME 에서 전처럼 돌고, 랜딩 정리는 그 거절을 답에 적고 랜딩 결과는 그대로예요. · verify: `cargo nextest run --offline --locked --test home_write_cli -E 'test(a_worktree_command_that_would_write_home_stops_on_a_refused_home)'`
- AC-30 (REQ-38): `bundle add`·`bundle remove` 는 검사를 부르지 않고 이 개정 전과 같이 돌아요. · verify: `cargo nextest run --offline --locked --test bundle_user_assets_cli`

## Scope

- write: `.moai/specs/SPEC-20261127-home-write-check/spec.md`
- write: `src/home_write.rs` (새 파일: `check`, 오류 타입, 거절 글)
- write: `tests/home_write_scan.rs`, `tests/home_write_cli.rs` (새 파일)
- write: `src/lib.rs`(`pub mod home_write;` 한 줄), `tools/repo_scans.json`(항목 하나): 공유 파일이라 `card line-lease` 로 짧게 쓰고 커밋 뒤 바로 돌려줘요.
- write (조각 2, 업데이트 묶음): `src/update.rs`(`apply_update_in` 의 `adopt_new` 앞, `switch::apply` 호출, `revert_switch` 호출), `src/update_models.rs`, `src/ops/bin_names_apply.rs`
- write (조각 3, 설정·영수증·레저·키 쓰기): `src/agent_install.rs`, `src/home_style.rs`, `src/home_routing.rs`, `src/home_routing/rules.rs`, `src/language.rs`, `src/star_ask.rs`, `src/gate_schedule.rs`, `src/claim.rs`, `src/ledger/open.rs`, `src/ops/key_set.rs`, `src/ops/key_remove.rs`, `src/ops/key_import_apply.rs`, `src/ops/keys_revert.rs`
- write (조각 4, 나머지. 개정 7 로 `src/user_assets.rs` 는 목록에서 빠져요, REQ-38): `src/hygiene.rs`, `src/session/machine_names.rs`, `src/build_number.rs`, `src/reports_move.rs`, `src/worktree_gc.rs`, `src/home_state_retire.rs`, `src/layout.rs`, `src/hooks.rs`, `src/edit_diagnostics.rs`, `src/recovery.rs`, `src/worktree_move.rs`. 파일마다 잡은 카드가 있어서, 조각이 시작할 때 `moai card check` 를 다시 하고 잡은 카드에 먼저 물어요(Plan 의 순서).
- write: 위 파일을 읽는 기존 테스트 중 거절 HOME 에서 쓰기 명령을 돌리던 것(`tests/update_conflict_baseline_cli.rs` 의 ac12 등)은 AC-12 의 `check affected` 가 고른 만큼만.
- write (개정 3, 승인 뒤): `src/update_cleanup.rs`(검사, 은퇴 기록의 목록 읽기, 이 빌드가 설치하는 것 남기기), `src/home_retire.rs`(레지스트리 파일 한 항목), `src/move_journal.rs`(한 단계 안쪽 파일을 옮기고 되돌리는 데 고칠 것이 있을 때만), `tests/update_cleanup_cli.rs`, `tests/home_retire_cli.rs`, `tests/update_user_layer_cli.rs`("the way out" 주석과 정리 테스트), `tests/update_switch_cli.rs`, `tests/home_write_cli.rs`(AC-15·AC-16, 그리고 레지스트리가 남는다고 적은 `mixed_with_a_go_asset_list` 주석), 연산 문서 `docs/design-review/appendix/operations/{cleanup_plan,cleanup_apply,cleanup_revert,home_retire_plan,home_retire_apply,home_retire_revert}.md`(있는 파일만, 바뀐 동작 한 문단)
- write (개정 3, 사용자 선택 노트 11244): `src/main.rs`(`moai update` 의 종료 코드 두 곳), `src/update.rs`. 어긋남을 적어 둬요: 승인된 개정 2 의 scope 는 `src/main.rs` 를 금지로 적었는데 head `2abc74a8fe` 가 바꿨어요. 노트 11244 는 종료 코드를 고른 것이고 scope 변경은 아니었어요. 사용자가 2026-11-29 에 "범위에 넣고 인정"을 골랐어요(노트 11279): `src/main.rs` 의 종료 코드 부분은 개정 3 의 쓰기 범위이고 `2abc74a8fe` 의 변경은 인정됐어요.
- write (개정 5, 사용자 선택 노트 11410): `src/ledger/recover.rs` — `stale_temp` 에서 "폴더가 아님"(`NotADirectory`) 오류를 빈 목록으로 보는 그 한 줄만이에요. 이 파일의 다른 줄은 바꾸지 않아요.
- write (개정 6, 사용자 선택 노트 11514·11519): `src/ledger/open.rs`(`check_home_ready` 와 `check_ready` 의 거절 글에 안내 한 줄), `src/ledger/mod.rs`(링크 거절 문장 뒤에 그 줄을 보이는 데 필요한 만큼). 거절 대상, 오류 코드, 종료 코드는 바꾸지 않아요. 테스트는 `tests/home_write_cli.rs`.
- write (개정 7, 사용자 선택 노트 11525): `src/tidy/apply.rs`, `src/tidy/restore.rs`(검사), `tests/home_tidy_cli.rs`(거절 세대로 판정되는 픽스처를 의도해서 고침), `src/apply.rs`, `src/agents.rs`, `src/profile.rs`, `src/generation.rs`, `src/github_templates.rs`, `src/project_ci_plan.rs`(전환 저장소에 쓰는 apply 의 첫 변경 앞 검사), `src/forge/outbox.rs`(쓰기 길의 검사). 사용자가 고른 것은 "영수증과 outbox 에 검사"이고 파일 목록은 이 레인이 코드를 읽어 정했어요.
- write (조각 4 와 개정 7 을 구현하며 더함): `src/forge/report.rs`(REQ-32·REQ-33: 첫 outbox 저장 전에 프로젝트 파일을 써요), `tests/worktree_gc_apply.rs`(REQ-35·REQ-36)는 카드 범위를 넓혔고 리더가 노트 11581 에서 확인했어요. 거절 HOME 이 되는 픽스처와 읽기 스캔 예외 행 때문에 `tests/home_state_retire_cli.rs`, `tests/process_scan_snapshot_cli.rs`, `tests/reports_move_cli.rs`, `tests/repo_scans_table.rs` 도 카드 범위에 더했어요.
- write (재리뷰 FAIL 수리, 리더 결정 노트 11649): `src/launcher_init.rs`(첫 실행 영수증 저장소를 첫 쓰기 앞에서 검사), `src/main.rs`(`launch` 의 role flag 이름 선점을 초기화 앞에서 검사). `tests/home_write_cli.rs` 는 위 줄에 있어요. D-9 와 REQ-32·REQ-33 을 지키려는 파일 추가이고 요구사항·AC·Decisions·forbidden 은 바꾸지 않았어요.
- read-only: `src/state_root.rs`, `src/home_root.rs`, `src/home_state.rs`, `tests/common/home.rs`, `tests/home_env_readers.rs`
- forbidden: `src/key_vault.rs`, `src/update_keys.rs`

## Plan

조사 기준: 2026-11-27 17:20Z 전후, NeXT tip `6bd972082704ad90376583852847f3b38cc682bd`, 읽기 전용 에이전트 여섯과 직접 grep. 제품 코드에서 루트 함수(`home_root::path|dir`, `home_workdir::root|projects_root|reports_*|worktrees_root|service_dir`, `home_layout::rust_path`, `layout::default_home_root|switched_dir`)를 쓰는 곳은 테스트 모듈을 빼고 89곳, 파일 42개예요(목록은 레인 scratch `target/jade/c613-sites.txt`, 승인 뒤 구현 조각 1 이 표로 옮겨요). 파일과 줄 번호는 이 tip 의 것이고 구현 전에 다시 세요.

**쓰기 지점 표 (함수 단위, 검사 자리)**

| 묶음 | 쓰기 지점(file:line) | 검사 자리 |
| --- | --- | --- |
| 업데이트 | `src/update.rs:3241`(`apply_update_in`, `adopt_new` 앞), 호스트 영수증 `:735`·`:785`·`:907`·`:812`, `run_receipt.rs:480`, `extra_skill.rs:551/736/789`, `switch.rs:108/449/544` | `apply_update_in` 입구 한 번(REQ-5). 안쪽 부분은 `Under(apply_update_in)` 로 분류, 따로 도는 부분은 조각 3 에서 제 검사 |
| 업데이트(예외) | `update.rs:2685`(`--confirm-switch` 단독), `:3006`(`--revert-switch`), `update_models.rs:33`·`:166`·`:221`(`stage`, 미리보기 뒤 터미널에서도 `update.rs:3043` 으로 열려요) | 호출 앞, 그리고 `stage_with` 첫 문장 |
| 설정·영수증 | `agent_install.rs:74/483/571/941`, `home_style.rs:440/554/1057/1230/1491`, `home_routing.rs:208/398/450/529`, `home_routing/rules.rs:96/120/803/841/891/969`, `language.rs:352`, `star_ask.rs:72/140`, `gate_schedule.rs:373/515`, `layout.rs:53/342/402` | 쓰기 입구 첫 문장 |
| 키 | `key_vault.rs:261/692/702/804/1051/1127` | 명령 쪽(`ops/key_*.rs`)에서 검사. `key_vault.rs` 는 C-199 가 쥐어서 건드리지 않아요 |
| 클레임 | `claim.rs:105`→`Journal::open`(`:826`), claim·worktree-apply·scope·pr-link·handoff 가 모두 거쳐요 | `Journal::open` 한 곳 |
| 레저 | `ledger/open.rs:146 open_write`(모든 `moai card` 쓰기, `card-import-apply`), `ledger/folders.rs:189`·`open.rs:266`·`recover.rs`(이미 `check_ready` 로 막힘) | `open_write` 에 더하고 글은 기존 `HomeNotReady` (개정 6: 그 뒤에 상태별 안내 한 줄) |
| 훅 | `hooks.rs:615`(`append_receipt_line_in`, 호출자 `hook_engine.rs`·`worktree_move.rs:652`·`worktree_slot.rs:486`·`audit_slot.rs:575`·`worktree.rs:671`), `edit_diagnostics.rs:152` | 최선 노력 쓰기: 거절이면 HOME 쓰기를 건너뛰고 종료 코드는 그대로(D-8) |
| 해석기 밖 | `user_assets.rs:287/412/681`, `hygiene.rs:340`, `session/machine_names.rs:30/76/127/229`, `build_number.rs:147/209/273`, `reports_move.rs:410/427/475`, `tidy/apply.rs:98`, `worktree_move.rs:170/304`, `worktree_gc.rs:862`, `session.rs`, `recovery.rs:113/454`, `home_state_retire.rs:375/552` | 조각 4: 줄을 읽은 뒤 검사 또는 `unknown` 행(D-15) |
| 이미 검사 있음 | `update.rs:3784/3926`(`backup_root`), `home_routing/rules.rs:423`(`backup_root`), `home_install_apply.rs:752`, `home_state.rs:762/906`, `ledger` 쓰기 | 그대로(REQ-10) |

**제외 표 (정리 묶음, 막지 않아요, REQ-8)**: `update --confirm-home`·`home-retire-apply/revert`(쓰기는 `~/.moai-go-retired/<UTC>/`; Go 항목을 `~/.moai` 에서 이름만 바꿔 내보내요, 스스로 `interrupted`·`refuse` 를 막아요, `src/home_retire.rs:254`), `home-state-apply/revert`(스스로 판정을 검사해요: apply 는 `go` 만, revert 는 `rust` 만), `home-install-apply/revert`(C-199 결정 B 로 지워질 때까지 제외, D-5), `go-state-*`(프로젝트 쪽). 행마다 `~/.moai` 안에 쓰는지 밖에 쓰는지 적고, 안이면 C-199 에 알려요. `cleanup-apply/revert`·`update --confirm-cleanup` 와 `home-archive-*` 는 제외 표에 두지 않고 검사를 걸어요(D-3, D-4).

**하나의 함수**: `src/home_write.rs` 의 `pub fn check(home: &Path) -> Result<(), HomeWriteRefused>`. 오류는 `HomeWriteRefused { generation, reason }` 이고 `Display`, `std::error::Error`, `From<HomeWriteRefused> for String` 을 가져요(`Result<T, String>` 함수가 많아서 `?` 로 이어져요). 판정은 `backup_root`·`check_home_ready` 와 같은 `classify_home(home).generation` 이에요. HOME 폴더가 없거나 폴더가 아니면 통과시켜서 각 쓰기가 제 오류를 그대로 내요(레저만 "the HOME folder does not exist" 를 그대로 가져요). 환경에서 HOME 을 읽지 않아요. 거절 글은 아래 "세대별로 푸는 길" 표의 마지막 칸을 그대로 쓰고(승인 뒤 글자를 다듬어요), 영어와 한국어 두 판으로 두며 `cli_text_citations` 가 막는 카드·결정 번호는 넣지 않아요. 모두 "아무것도 쓰지 않았어요"로 시작하고 다 읽고 나면 사용자가 칠 명령이나 손으로 할 일이 한 가지로 정해져요.

**세대별로 푸는 길** (코드를 읽어 확정했어요, 2026-11-28 `6bd9720827`). 거절 글이 가리키는 것은 여기서 실제로 그 상태를 푸는 것뿐이에요.

| 세대 | 그 판정을 만드는 표식 | 푸는 길(읽은 곳) | 거절 글이 말할 것 |
| --- | --- | --- | --- |
| `go`, `mixed` | Go 표식 파일(`user-assets.json`, `state/active-sessions.json`, `credentials.yaml`)이 있고 이 세대 표식이 없거나(`go`, `state_root.rs:640`) 둘 다 있어요(`mixed`, `:633`) | `moai update` 가 미리보기에 정리 단계와 토큰을 보여 줘요(`update.rs:2596`, `update_home::plan`) → `moai update --confirm-home <토큰>` 만 적용해요(`update.rs:2678-2684`, `home_retire.rs:208`이 `go`·`mixed`·`rust-first` 에서 움직여요). 끝나고 나면 HOME 이 어느 세대가 되는지는 읽은 것만 말해요: 남는 것은 `keep` 항목(사용자 데이터와 이 세대 항목)뿐이라 거절 네 세대는 아니에요(AC-15 가 실제로 돌려 확인해요). Go 세션이 살아 있거나 잠금·목록을 읽을 수 없으면 정리가 막혀요(`home_retire.rs:235-247`: `go_session_live`, `session_lock_unknown` 등) | "Go 세대 파일이 남아 있어요(<표시>). `moai update` 를 실행해 보이는 정리 단계의 명령 `moai update --confirm-home <토큰>` 만 먼저 실행하고, 끝나면 `moai update` 를 다시 실행해 주세요. 미리보기가 Go 세션이 돌고 있다고 하면 그 세션을 닫고 다시 해 주세요" |
| `interrupted` | `.moai-backup`(또는 `.moai-backup-<UTC>`)이 있는데 `.moai` 가 없는 HOME(`state_root.rs:354-365`, `:582-584`), 또는 `.moai` 가 끝나지 않은 `go-state` 영수증을 품은 HOME(`:369-373`) | HOME 단계에 이 상태를 푸는 명령이 코드에 없어요. `home-state-revert` 는 `rust` 만 받고(`home_state.rs:915-921`), `--confirm-home` 은 `interrupted`·`refuse` 에서 스스로 막혀요(`home_retire.rs:254`), `go-state-revert` 는 `go-state-receipt.json` 이 있어야 읽어요(`go_state.rs:5492`)인데 HOME 쪽 `home-state-apply` 는 다른 영수증 `home-state-receipt.json` 을 써요(`home_state.rs:700`). 그래서 첫째 모양(`.moai-backup` 만 있음)은 사용자가 `.moai-backup` 이름을 `.moai` 로 손으로 되돌리면 HOME 이 `go` 로 읽히고 위 정리 길로 이어져요. 둘째 모양(`go-state` 영수증)은 `moai go-state-revert-plan --backup <UTC> <폴더>` 가 푸는 길이에요 | 첫째 모양: "~/.moai 를 옮기다 멈춘 HOME 이에요. Go 폴더가 `~/.moai-backup`(또는 `~/.moai-backup-<UTC>`)에 그대로 있어요. 그 폴더 이름을 `~/.moai` 로 되돌린 뒤 `moai update` 를 실행해 주세요." 둘째 모양: "끝나지 않은 옮기기 기록이 `~/.moai` 에 있어요. `moai go-state-revert-plan --backup <UTC> <폴더>` 로 되돌릴 것을 먼저 확인해 주세요" |
| `refuse` | (1) `.moai` 가 링크(`state_root.rs:607`) (2) 폴더도 링크도 아님(`:608`) (3) 더 새로운 표식(`:610-617`) (4) 읽을 수 없는 표식(`:618-621`) (5) schema-2 표식인데 폴더 모양이 틀림(`:622-631`, 이유는 `home_layout::check_root_in` 이 줘요) | 손으로 고치는 길뿐이에요. `moai update` 의 정리 단계는 막혀요(`home_retire.rs:254`) | 이유마다: (1) "`~/.moai` 가 링크예요. 링크는 따라가지 않아요. 링크를 지우거나 진짜 폴더로 바꿔 주세요" (2) "`~/.moai` 가 파일이에요. 그 파일을 옆으로 옮겨 주세요" (3) "`~/.moai` 를 더 새로운 moai 가 썼어요. 그 moai 를 쓰거나 폴더를 옆으로 옮겨 주세요" (4) "`~/.moai` 안의 표식 파일을 읽을 수 없어요. 그 파일을 고치거나 옆으로 옮겨 주세요" (5) 폴더 모양 오류의 이유를 그대로 보여 주고 "그 항목을 고치거나 옮겨 주세요" |

위 표에서 `interrupted` 만 사용자가 낼 수 있는 HOME 단계의 명령이 없어요. 새 되돌리기 명령을 만드는 것은 이 카드의 범위가 아니에요(D-7). 정리가 `moai update` 흐름 안에서 막다른 길이 되지 않게 하는 순서는 이래요: 거절 글은 항상 정리 단계만 먼저라고 말하고, `--confirm` 과 `--confirm-home` 을 함께 준 호출은 입구 검사가 아무것도 쓰기 전에 멈추며(D-17, AC-15), 정리가 끝난 HOME 은 통과하는 세대라 `--confirm` 이 그다음에 돌아요. `home-archive-*` 는 정리 길과 독립이에요: 정리(`--confirm-home`)는 `~/.moai-cli` 를 보관하지 않아도 돌고(`home_retire.rs` 에서 `.moai-cli` 폴더를 읽는 곳을 못 찾았어요: grep 에 걸리는 것은 `:738` 의 파일 이름 `moai-cli.json` 하나뿐이에요), 거절 HOME 에서 보관을 하려는 사용자는 같은 거절 글로 정리 먼저를 안내받아요. C-199 가 보관 단계를 `moai update` 흐름에 거는 한 줄(`src/update.rs`)은 그 카드의 자리예요. 걸 때는 정리 뒤에 보관이 오게 해야 막다른 길이 되지 않아요(이 SPEC 의 요구가 아니라 C-199 에 알리는 줄이에요).

**소스 스캔 `tests/home_write_scan.rs`**: 선례 `tests/home_env_readers.rs`(토큰 걷기로 둘러싼 함수를 잡고, 상수 표와 정확한 개수로 비교, 관찰 기본). 행은 `(파일, 함수, 개수, 종류)` 이고 종류는 `Entry`(함수 몸에 `home_write::check(` 나 이름 붙은 제 관문 `check_ready`·`check_home_ready`·`backup_root` 가 있어야 하고 `cli:` 이름이 `tests/home_write_cli.rs` 에 있거나 `no_runtime: <이유>`), `Under`(`Entry` 행을 가리켜요), `Read`, `WayOut`(안/밖 기록), `Resolver`, `BestEffort`(검사 필요)예요. 토큰은 모듈 이름이 붙은 호출만 세요(맨 이름 `use` 는 따로 보고해요). `MOAI_DIR`·`HOME_STATE_DIR` 직접 이음은 같은 문장에 `home` 이 든 이름이 있을 때만 세는 어림이라 관찰 모드에서 오탐을 기록해요(이 상수는 프로젝트 쪽에서 60개 파일가량이 써요). 주석, 문자열, `#[cfg(test)]` 는 건너뛰어요. 최소 개수 아래면 실패해요. 모드는 `MOAI_HOME_WRITE_CHECK=enforce` 가 켤 때만 실패하고, 기본 관찰은 한 줄씩 stderr 에 `home-write-check observe: ...` 로 써요. 등록은 `tools/repo_scans.json` 에 `home-env-readers`(`:3128`) 항목을 본뜬 하나이고 시험은 `home_write_scan` 이에요. 새 테스트 파일 이름의 첫 낱말 `home` 은 `tests/areas.toml` 에 이미 있어요.

**임시 HOME 시험 `tests/home_write_cli.rs`**: 실제 바이너리와 `TempHome::command`(깨끗한 환경, HOME 이 임시 폴더)와 `TempHome::snapshot`(정렬된 항목, 바이트, 시각)을 써요. 거절 HOME 은 기존 도우미 `make_go_generation`·`make_mixed_generation`·`make_interrupted_generation`·`make_refused_generation` 이고 `tests/common/home.rs` 는 건드리지 않아요. 통과 HOME(`none`, `empty`, `unknown`, `rust`, `rust-first`)은 `moai_cli::home_root::MOAI_DIR` 와 `state_root::RUST_MARKER` 로 시험 안에서 만들어요(`.moai` 글자를 쓰지 않아요: `state_folder_literal_scan`). 각 행은 종료 코드, 글, 전후 snapshot 같음, 같은 명령이 `rust` HOME 에서는 전과 같이 도는지를 봐요. 표는 약 40 명령(조각 4 에서 `moai --help` 로 확정), 첫 최소 표는 여덟 행: `update --confirm <digest>`, `update-apply`(자리 인자, 검사가 먼저), `key-set glm`(값은 stdin), `key-remove glm --yes`, `language-set --home en`, `star-ask --dismiss`(종료 0 과 `written: false` 와 사유), 이미 레저가 있는 HOME 이 나중에 mixed 가 된 뒤의 `card add`, `update_models::stage_with`(프로세스 안). 업데이트 행은 패키지 폴더를 HOME 밖(`<tmp>/versions/v1/bin/moai`)에 복사해 두고, 미리보기(Go HOME 에는 아무것도 안 써요)에서 digest 를 받아 `--confirm` 을 돌려요.

**위험한 길 실행**: 선례는 `SPEC-20261123-home-state-retire` AC-9 와 `SPEC-20261124-native-role-link-refusal` 이에요. 실제 바이너리를 임시 HOME 에서 돌려 AC-11 의 다섯 경우를 확인하고, 결과를 Result 에 한 문단으로 적어요. 스크립트나 Python 은 쓰지 않아요(Rust 시험만).

**개정 3 의 설계** (2026-11-29, head `2abc74a8fe` 의 코드를 읽고 임시 HOME 으로 재현했어요. 재현 테스트는 커밋하지 않았어요).

- 정리의 검사 자리는 `update_cleanup::apply` 와 `update_cleanup::revert` 의 첫 쓰기 앞이에요. 명령 `cleanup-apply`·`cleanup-revert`·`moai update --confirm-cleanup` 이 모두 이 두 함수를 거쳐요. 계획(`cleanup-plan`, 미리보기)은 막지 않아요(REQ-7). `update.rs` 의 "정리 토큰과 switch 토큰" 앞 검사는 이 검사에 포함돼서 지워요.
- 거절 HOME 의 순서는 `moai update --confirm-home <토큰>` → 새 미리보기의 `--confirm-cleanup <토큰>` → `--confirm <digest>` 예요. `--confirm-cleanup` 을 거절 HOME 에서 먼저 주면 거절 글이 정리 단계를 먼저 하라고 말해요.
- 은퇴 목록의 위치: 은퇴는 항목을 이름 그대로 `~/.moai-go-retired/<stamp>/<이름>` 에 옮기고 `retire-manifest-<stamp>.json` 과 이동 기록을 남겨요(`home_retire.rs` 의 `destination = folder.join(n)`). 읽는 파일은 `~/.moai-go-retired/<stamp>/user-assets.json` 이에요. `finished_retire` 는 "가장 새 완료 은퇴"만 돌려주고 모든 항목이 옮겨졌어야 해서 그대로 못 써요. 고르는 기준은 "이 HOME 의 은퇴 기록 가운데 그 목록 항목이 옮겨졌고 되돌려지지 않은 가장 새 것"이에요. `~/.moai/user-assets.json` 이 있으면 지금처럼 그것을 읽어요.
- 과거 목록의 위험: 목록은 Go 설치 당시의 기록이라, 이 세대가 같은 이름과 같은 바이트로 설치한 것(`~/.claude/skills/moai-html-report`, `~/.claude/agents` 의 `moai-*`)이 보관 대상이 될 수 있어요. REQ-17 이 이 빌드가 설치하는 이름을 남겨요. 에이전트 이름을 얻는 데 패키지의 에이전트 폴더를 정리에 넘기는 작은 변경이 필요할 수 있어요.
- 세션 레지스트리: `mixed`·`rust-first` HOME 에서는 `state` 가 `shared_name` 으로 남아요(`home_retire.rs` 의 `decide`). 그 안의 `active-sessions.json` 하나만 은퇴 항목으로 더해 `~/.moai-go-retired/<stamp>/state/active-sessions.json` 으로 옮겨요. `.lock` 파일은 표식이 아니라 두어요(D-23). 이 세대 코드에는 그 파일을 쓰는 곳이 없어요(`src` 검색: 테스트 픽스처, 상수, 판정 읽기만).
- 정리 보관의 위치: 임시 HOME 에서 실행해 봤어요(`2abc74a8fe`, 커밋하지 않은 Rust 테스트). `.moai-cli` 가 없는 Go HOME 에서 `--confirm-home` 종료 0 뒤, Go 항목만 있던 HOME 은 `~/.moai` 가 비고 상태 폴더가 `.moai` 예요. `claude-profiles` 와 사용자 파일이 남은 HOME 은 `unknown` 이 돼서 상태 폴더가 `.moai-cli`(아직 없음)예요. 지금 코드대로면 그 HOME 의 정리가 `~/.moai-cli/cleanup` 을 새로 만들어요. 백업은 이미 항상 `<HOME>/.moai` 아래예요(`home_root::backup_root`). `cleanup` 은 판정표에서 이 세대가 쓰는 이름이라 `~/.moai` 에 두어도 판정이 어긋나지 않아요(D-25).
- 다른 Go 표식: `user-assets*.json` 과 `credentials*` 는 은퇴 판정표에서 `mixed` 에서도 `go_item` 이에요(코드 읽기). 그래서 `mixed` 의 막다른 길은 레지스트리 하나예요. 위 "세대별로 푸는 길" 표의 `go`·`mixed` 칸("남는 것은 … 거절 네 세대는 아니에요")은 개정 2 에서는 레지스트리가 있는 `mixed` 에 대해 틀렸고, REQ-18 로 맞게 돼요.
- 재현 기록: `.moai/` 에 이 세대 표식, `user-assets.json`, `state/active-sessions.json`("[]"), `cache/` → `--confirm-home` 종료 0 → 남은 것 표식과 `state/active-sessions.json` → 새 미리보기에 정리 단계 없음 → `--confirm` 이 "정리 단계를 실행하라"며 종료 1.

**개정 6 의 설계** (2026-11-30, head `08544cacd2` 의 코드를 읽었어요. 실행하지는 않았어요).

- 거절 HOME 의 레저 글은 `src/ledger/open.rs` 의 `check_home_ready` 가 만들어요. 네 거절 세대에서 기존 문장 뒤에 줄바꿈과 `home_write::check(home)` 의 영어 글(`Nothing was written. …`)을 그대로 붙여요. 새 안내 글은 만들지 않아요. 레저 글은 영어 한 판이라 영어예요. `register`, `open_write`, 레저 복구가 같은 함수를 거쳐서 같은 글이 돼요.
- `.moai` 가 링크인 HOME 은 `check_ready` 의 링크 검사가 먼저 `path_link` 로 답해요. 그 문장 뒤에도 `home_write::check` 가 거절하는 HOME 이면 같은 줄을 붙여요. `projects` 나 `<id>` 만 링크인 HOME 은 세대가 거절이 아니라 줄이 붙지 않아요.
- 판정(어느 HOME 을 거절하는지), 오류 코드(`home_not_ready`, `path_link`), 종료 코드는 바꾸지 않아요. HOME 폴더가 없을 때의 글도 그대로예요.
- 기존 글을 그대로 비교하던 `tests/home_write_cli.rs` 의 두 곳은 기대값에 그 줄을 더해 의도해서 고쳐요.

**개정 7 의 설계** (2026-11-30, head `8ffc883999` 의 코드를 읽었어요. 실행하지는 않았어요).

- `tidy`: `tidy::apply` 와 `tidy::restore` 의 첫 쓰기 앞에 `home_write::check(home)` 를 둬요. `moai update` 로 도는 길은 이미 업데이트 입구가 검사해요. 계획(`tidy-inventory`, `tidy-plan`)은 막지 않아요. `~/.moai/archive` 는 `--confirm-home` 이 옮기지 않아서(판정표에 없는 이름은 남겨요, `home_retire.rs` 의 `decide`) 정리 단계 뒤에 `tidy-restore` 를 할 수 있어요.
- 지금과 달라지는 경우(tidy): Rust 표식 없이 `.moai/credentials.yaml` 이나 `state/active-sessions.json` 이 있는 HOME 은 `go`, 표식과 함께면 `mixed` 예요. 지금은 `tidy-apply` 가 그 HOME 에서 돌며 비밀 파일을 보호하고 살아 있는 Go 세션의 항목만 건너뛰어요. 개정 7 뒤에는 `--confirm-home` 을 마치기 전까지 명령 전체가 거절돼요. `tests/home_tidy_cli.rs` 의 공통 픽스처가 이 모양이라 의도해서 고쳐요.
- 전환 저장소: HOME 으로 전환되는 저장소는 `receipts`, `outbox`, `claims` 셋이에요(`layout.rs` 의 `KINDS`). `claims` 는 `Journal::open` 이 이미 검사해요. 실행 기준선(`run.rs`)은 클론 폴더에 있어 HOME 에 쓰지 않아요.
- 검사 자리(영수증): `agents_apply` 는 새 파일을 먼저 내고 영수증을 뒤에 저장해요. 영수증 폴더 해석에만 검사를 두면 프로젝트 파일을 바꾼 뒤에 멈춰 되돌릴 기록이 남지 않아요. 그래서 `project-apply`·`agents-apply`·`generation-apply`·`github-apply`·`project-ci-apply` 의 첫 변경 앞에서 확인해요(순서를 직접 읽은 것은 `agents_apply` 이고 나머지는 구현 때 읽어요). `apply-recover` 는 HOME 에서 영수증을 읽기만 해서 막지 않아요.
- 검사 자리(outbox): `outbox_dir` 의 만들기 길(`create`)에 둬요. `report.rs` 의 원격 쓰기 앞에 `outbox::save` 가 있어요.
- HOME 을 얻는 법: 환경 읽기를 새로 더하지 않고 전환 경로나 `layout.rs` 의 기존 읽기에서 얻어요(`tests/home_env_readers.rs` 가 읽는 자리를 세요).
- worktree: 이번에 바꾸는 항목 가운데 원래 자리나 새 자리가 HOME 의 상태 폴더 아래인 것이 하나라도 있으면 첫 변경 전에 확인해요. 옮겨 넣기, 옮겨 내기, 지우기가 모두 해당해요. 그런 항목이 없으면 확인하지 않아요. 랜딩 정리(`worktree_cleanup.rs`)는 문제를 자기 답의 `error` 에 적고 부른 명령을 실패시키지 않아요(그 파일의 설명, 바꾸지 않아요).
- worktree 의 "상태 폴더"는 `home_root::is_state_dir_name` 이 상태 폴더로 보는 이름이에요(`claims` 검사와 같아요). NeXT `9bc068d065` 에서 두 명령이 아는 HOME worktree 폴더는 `<HOME>/.moai/worktrees`(그 안의 Go 폴더 포함)뿐이고, 위 전환·tidy·`archive` 의 근거는 그 tip 에서도 같아요(코드 읽기, 승인 블록을 옮길 때 확인).

**조각과 순서**
0-b. 개정 3 승인(사용자) 뒤에 개정 3 의 구현을 한 조각으로 해요: RED(AC-16~AC-22) → 정리 검사와 은퇴 목록 → 레지스트리 은퇴. AC-23 의 코드는 이미 커밋돼 리뷰 중이에요. 이 조각은 조각 3 앞이에요. 구현 전에 `moai card check` 로 `src/update_cleanup.rs`, `src/home_retire.rs`, `src/move_journal.rs` 를 잡은 카드가 없는지 봐요.
1. 조각 0: 이 SPEC 승인(사용자).
2. 조각 1(기준선): `src/home_write.rs`, `src/lib.rs` 한 줄, `tests/home_write_scan.rs`(관찰 모드), 레지스트리 항목, 함수 단위 시험(AC-1). 잡힌 파일이 없고 어떤 게이트도 더하지 않아서 먼저 커밋해 would-block 개수를 기준선으로 남겨요.
3. 조각 2(업데이트 묶음): 먼저 `tests/home_write_cli.rs` 의 `update` 행을 RED 로 두고, `apply_update_in`, `switch`, `update_models` 를 거쳐요. C-604 가 `src/update.rs` 를 쥐고 있어서 그 카드의 질문이 먼저예요.
4. 조각 3(설정·영수증·레저·키): 쓰기 입구 첫 문장에 검사. 이미 레저가 있는 거절 HOME 행이 여기 있어요.
5. 조각 4(나머지와 질문의 기본값): 파일을 잡은 카드(C-199, C-557, C-575, C-410, C-584, C-300 등)에 먼저 물어요.
6. 조각 5(enforce): 관찰 모드가 통합 tip 에서 두 번 연속 0 줄이고, 모든 `Entry` 행에 실행 행이 있거나 `no_runtime` 이유가 있고, 리더가 결정을 기록하면 켜요. 켤 때 환경 변수 분기를 없애고 Result 에 would-block 개수와 오탐을 적어요.

랜딩 순서: 조각 1 → 2 → 3 → 4 → 5 가 모두 C-199 의 해석기 고정(REQ-16)보다 먼저예요. 조각 1 은 잡힌 파일이 없어서 바로 랜딩할 수 있어요.

**겹침**(2026-11-27 원장의 예약): C-199(`key_vault.rs`, `home_root.rs`, `state_root.rs`, `update_keys.rs`, `session.rs`, `worktree_move.rs`, `tests/common/home.rs`, `tests/path_root_direct_sites.rs`), C-557(`hooks.rs`, `hook_engine.rs`), C-604(브랜치가 `update.rs`, `install.rs`, `bin_names.rs` 를 바꿔요), C-575(`recovery.rs`), C-579(`bin_names.rs`, `update/switch.rs`), C-410(`layout.rs`), C-409(`identity.rs`, `home_state.rs`), C-322(`tidy/`), C-584(`session.rs`), C-300(`main.rs`), C-298(`state_root.rs`). 이 SPEC 의 새 파일(`home_write.rs` 와 두 테스트)과 조각 1 은 겹치지 않아요. 구현 시작 전에 `moai card check` 를 다시 해요.

## Risks

- `moai update --confirm` 이 거절 HOME 에서 통째로 멈추면(D-1) 지금 `ac12` 가 지키는 동작(스킬은 깔고 백업 단계만 거절)이 바뀌어요. 그 테스트와 비슷한 테스트를 의도해서 고치고, v3 사용자는 `--confirm-home` 을 먼저 마치고 `--confirm` 을 다시 해야 해요.
- 이미 레저가 있는데 `~/.moai` 가 거절 세대로 판정되면 모든 `moai card` 쓰기가 정리가 끝날 때까지 멈춰요. 이 저장소의 레저 쪽 HOME 이 그렇게 판정되면 리더가 잠길 수 있어요. 레저 행(`card add`)이 정확히 그 경우를 시험해요.
- Go 세대 `~/.moai` 의 사용자는 정리 전까지 `key-set`, `language-set`, 업데이트 설치를 못 써요. 정리가 끝난 HOME 은 거절 네 세대가 아니라서 통과하고(AC-15 가 실행으로 확인해요), 레저 등록만 `registration_blocked` 가 `unknown` 에서 계속 막아요(D-11).
- 정리가 막히는 경우(Go 세션이 살아 있거나 잠금·목록을 읽을 수 없음, `home_retire.rs:235-247`)에는 그 HOME 의 쓰기가 막힌 채 사용자가 그 세션을 닫을 때까지 기다려야 해요. 거절 글이 그 말을 하고, 미리보기가 막힌 이유를 보여 줘요.
- `interrupted`(`.moai-backup` 만 있는 HOME)는 HOME 단계에 푸는 명령이 없어서 손으로 이름을 되돌려야 해요(D-7). 이 SPEC 이 새 명령을 넣지 않는 대신 AC-13 이 그 손 단계가 정리 길로 이어지는지 실제로 확인해요.
- 훅 영수증, 편집 진단, 런처 이름 선점은 호스트의 도구 호출이나 시작을 실패시키면 안 돼요(D-8, D-9).
- 스캔은 낱말 단위라서 `home` 이 아닌 이름의 변수에 든 HOME 과 맨 이름 이음을 놓칠 수 있어요. `Under` 행은 사람의 주장이고 실행 표가 확인해요. 관찰 모드가 오탐을 기록하고 enforce 전에 표를 다듬어요.
- 읽지 못한 쓰기(`worktree_move`, `worktree_gc` 안쪽, `layout::switched_dir_checked` 호출자, `tidy`)는 `unknown` 행으로 두어 놓치지 않게 하되, 안 읽은 것을 안전하다고 적지 않아요(D-15).
- 계획 에이전트가 새로 찾은 사실: `home_state_retire`(`home-archive-*`)는 `classify_home` 을 아예 부르지 않고 `~/.moai/archive` 에 써요(D-3). 모델 단계는 미리보기 뒤에도 터미널에서 열려 키 금고와 `launcher.yaml` 에 써요(`update.rs:3043`).
- (개정 4) 이 변경 전에 Go HOME 에서 만든 정리 보관은 `~/.moai-cli/cleanup` 에 있을 수 있어요. `cleanup-revert` 는 `~/.moai/cleanup` 만 보고(REQ-26) 그 보관은 거절해요. 파일은 지워지지 않고 남아요. 되돌리려면 보관 폴더의 `manifest.tsv`(원래 경로와 보관 경로)를 보고 손으로 옮겨야 해요(사용자 선택, C-199 노트 11326).
- (개정 3, 후속) 사용자 항목이 남은 Go HOME 은 정리 단계 뒤 상태 폴더가 `.moai-cli` 라서 `moai update --confirm` 의 영수증 같은 상태 쓰기가 `~/.moai-cli` 를 새로 만들어요(코드 읽기, 안 돌림). `~/.moai-cli` 를 새로 만들지 않는다는 사용자 원칙과 어긋나요. 이 카드에서는 고치지 않고 후속으로 둬요: 상태 폴더를 정하는 것은 해석기이고, 해석기를 `~/.moai` 로 고정하는 C-199 가 이 결과를 이미 목표로 해요. 이 카드에서 영수증 위치를 바꾸려면 새 요구사항과 승인이 필요해요. 정리 보관만은 이 카드가 `<HOME>/.moai/cleanup` 으로 고정해요(D-25).
- (개정 3) 거절 HOME 의 미리보기는 지금처럼 정리 목록과 토큰을 보여요(D-22). 그 토큰을 바로 치면 거절돼요.
- (개정 3) 정리 단계 뒤에 Go 도구를 다시 실행하면 레지스트리가 새로 생겨 HOME 이 다시 `mixed` 가 되고, 그 세션을 닫은 뒤 정리 단계를 한 번 더 해야 해요.
- (개정 3) 은퇴 폴더를 사용자가 지우면 은퇴 목록이 없어져 Go 스킬·에이전트는 `unrecorded` 로 남아요(지우지 않아요).

- (개정 7) `bundle add` 를 한 번 하면 그 명령이 쓰는 `~/.moai/user-assets.json` 때문에 HOME 이 `mixed`·`go` 로 판정돼 검사를 거는 명령이 모두 거절될 수 있어요(코드 읽기, 안 돌림, C-613 노트 11523). 이 SPEC 은 판정을 고치지 않아요. 카드 C-630 이 고치기 전까지 설치 전 점검에 남겨요.
- (개정 7) `credentials.yaml` 이나 Go 세션 레지스트리가 남은 HOME 의 사용자는 정리 단계(`--confirm-home`) 전까지 `tidy-apply`·`tidy-restore` 를 못 써요.
- (개정 7) 거절 HOME 에서는 랜딩 정리가 HOME 아래 옛 worktree 를 지우지 못하고 남겨요. 랜딩 자체는 그대로예요.

## Decisions

각 결정은 이 레인이 정한 기본값이에요. 사용자가 이미 정한 것은 D-0 하나뿐이에요. 나머지는 승인 때 한 번에 보시고 바꾸실 수 있어요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-0 | 쓰기 검사를 먼저 넣고, 해석기 고정은 이 검사가 랜딩된 뒤에만 해요 | 사용자 결정(C-199 노트 10937 답 1, 2026-11-27) | 사용자만 바꿔요 |
| D-1 | `moai update --confirm` 은 거절 HOME 에서 통째로 멈춰요 (대안: HOME 쪽 쓰기만 멈추고 `~/.claude` 스킬은 깔아요) | 결정의 글("쓰기 전에 멈추고 정리 단계를 안내")을 가장 단순하게 지켜요. 부분 적용은 영수증이 반쯤 남는 상태를 만들어요. `ac12` 와 부딪히는 점은 위험으로 적었어요 | 입구 검사를 HOME 쓰기 앞으로 옮기는 한 조각 |
| D-2 | `moai update` 미리보기 JSON 키는 늘리지 않아요(알림 줄 없음). 순서는 거절 글이 알려 줘요 | 미리보기 출력을 읽는 곳이 많아서 키 추가는 별도 일이에요 | 알림 줄 하나 추가 |
| D-3 | `home-archive-apply/revert` 에 검사를 걸어요 | 판정 검사 없이 `~/.moai/archive` 에 쓰고 `~/.moai-cli` 를 옮겨요. 정리 길이 아니에요(이 SPEC 이 새로 찾았어요). 리더 결정(2026-11-28, 승인 전 초안): 기본값대로. 보관은 정리와 독립이라 정리 먼저가 막다른 길이 되지 않아요(Plan 의 표 아래 문단) | 제외 표로 옮김 |
| D-4 | `cleanup-apply/revert` 와 `update --confirm-cleanup` 에 검사를 걸어요 | 정리 길은 `--confirm-home` 이고, 이 쪽은 `<state>/cleanup` 에 써요(해석기 고정 뒤 `~/.moai` 안). 리더 결정(2026-11-28, 승인 전 초안): 기본값대로. 사용자 확정(2026-11-29, 노트 11257): "승인 SPEC대로 검사 걸기" | 제외 표로 옮김 |
| D-5 | `home-install-*` 는 C-199 결정 B 로 지워질 때까지 제외해요 | 지워질 명령이에요. 그 카드가 지울 때 표 행도 같은 변경에서 지워요. 리더 결정(2026-11-28): 그대로 | 검사 걸기 |
| D-6 | `recovery-apply` 에 검사를 걸어요 | 리더 결정(2026-11-28): 기본값대로. 거절 HOME 에서는 업데이트가 통째로 멈춰(D-1) 복구할 것이 생기지 않아요 | 제외 표로 옮김 |
| D-7 | `interrupted` 는 HOME 단계의 되돌리기 명령 없이, 글이 손으로 되돌리는 길(첫째 모양)과 `go-state-revert-plan`(둘째 모양, 영수증이 있을 때)을 말해요. 새 되돌리기 명령은 이 카드에 넣지 않아요 (대안: `home-state-revert` 가 `interrupted` 도 받게 하는 별도 조각) | 코드를 읽어 확정했어요(Plan 의 "세대별로 푸는 길"): HOME 단계의 푸는 명령이 없어요. 새 명령은 이름 바꾸기를 하는 tier 2 코드라서 이 쓰기 검사와 한 카드에 섞지 않아요. 사용자 확인 필요 | 별도 카드로 되돌리기 명령을 만들면 글과 AC-13 의 사용자 손 단계가 그 명령으로 바뀜 |
| D-8 | 훅 영수증과 편집 진단은 거절이면 HOME 쓰기만 건너뛰고 종료 코드는 그대로예요 | 이 쓰기가 호스트의 도구 호출을 실패시키면 안 돼요. 리더 결정(2026-11-28): 그대로. `hooks.rs` 는 C-557 이 쥐고 있어요 | 거절 오류로 바꿈 |
| D-9 | 런처 이름 선점(`machine_names.rs`)은 거절 HOME 에서 평이한 글과 함께 시작을 거절해요. 이름 선점은 `-l`·`-a` 로 시작할 때만 일어나요(`src/main.rs:1167`, `:1247`: `machine_wide` 는 첫 입력이 있을 때만) | 검사 없는 이름 잠금이 중복 이름을 막는 유일한 장치예요. 사용자에게 보이는 영향이 커서 승인 때 따로 확인해 주세요. 사용자 쪽 모습: (a) 기본: 거절 HOME 에서 `moai cc -l` 과 `moai cc -a` 가 "아무것도 쓰지 않았어요 … `moai update` 를 실행해 정리 단계를 마친 뒤 다시 `moai cc -l` 을 실행해 주세요"를 내고 시작하지 않아요. 이름 없는 `moai cc` 는 영향이 없어요. (b) 대안: 이름 선점 없이 시작하고 "이름이 겹치는지 확인하지 못했어요"라는 경고 한 줄만 내요 | (b) 로 바꿈 |
| D-10 | `star-ask --dismiss` 는 종료 0 을 지키고 사유를 `written: false` 로 답해요 | 이 명령의 약속이 "실패해도 0"이에요 | 종료 코드 바꿈 |
| D-11 | `unknown` 은 통과해요. `ledger-register` 는 `registration_blocked` 가 `unknown` 도 막는 지금 모습 그대로예요 | 정리 직후 사용자가 다시 써야 해요. 등록은 별도 문제예요 | `unknown` 거절 추가 |
| D-12 | 검사는 새 파일 `src/home_write.rs` 에 둬요. `home_root.rs`·`state_root.rs` 는 건드리지 않아요 | C-199 가 두 파일을 쥐고 있어요 | 함수를 `home_root.rs` 로 옮김 |
| D-13 | 스캔은 관찰로 시작하고, 통합 tip 에서 두 번 연속 0 줄이고 모든 입구 행에 실행 행이 있고 리더가 결정을 기록하면 enforce 로 바꿔요 | SPEC 틀의 규칙(막는 검사는 관찰에서 시작) | 관찰로 되돌림 |
| D-14 | 모든 조각이 C-199 의 해석기 고정보다 먼저 랜딩해요. 조각 1 이 가장 먼저예요 | D-0 의 순서 게이트 | 순서를 사용자만 바꿔요 |
| D-15 | 읽지 못한 쓰기는 `unknown` 행으로 표에 남겨요(`worktree_move`·`worktree_gc` 안쪽, `layout::switched_dir_checked` 호출자, `tidy`) | 읽지 않은 곳을 안전하다고 적지 않아요 | 읽은 뒤 행을 분류로 바꿈 |
| D-16 | 레저는 `open_write` 에 검사를 더하고 거절 글은 기존 `HomeNotReady` 를 그대로 써요 | REQ-10(기존 거절 글 유지) | 별도 글로 바꿈 |
| D-17 | `moai update --confirm <digest>` 와 `--confirm-home <토큰>` 을 함께 준 호출은 거절 HOME 에서 입구 검사가 아무것도 쓰기 전에 통째로 멈춰요. 정리는 `--confirm-home <토큰>` 만 따로 주고, 그다음에 `--confirm` 을 줘요 (대안: 함께 준 호출에서는 정리 부분을 먼저 적용하고 나머지를 이어서) | 지금 코드는 층을 먼저 쓰고 정리 부분을 그다음에 적용해요(`update.rs` 의 `apply_update_in` 뒤 `home_part`). 입구 검사를 두면 함께 준 호출에서 정리 전에 멈추므로, 글이 "정리 단계만 먼저"라고 말하는 것이 막다른 길을 막는 가장 작은 변경이에요. 순서를 바꾸는 대안은 적용 순서를 건드려 영수증과 되돌리기 순서(`revert_order`)가 바뀌어서 크기가 커요 | 입구 검사 앞에 정리 부분을 먼저 돌리는 한 조각 |
| D-18 | 부분 실행(확인 없이, tidy 고름 없이)에서 뒤의 switch·git hooks 를 못 하면 답과 되돌리기 명령을 출력하고 0 이 아닌 종료예요. tidy 를 고른 실행은 SPEC-20261128-home-tidy-update-step 대로 종료 0 을 지켜요 | 사용자 선택(2026-11-29, 노트 11244): "0이 아닌 종료". 질문은 switch 가 검사에 거절된 경우였고, 다른 오류 경우는 원래 종료 1 이라 그대로예요. tidy 차이는 이 레인이 남긴 것이고 승인 때 확인해 주세요 | `part_left_undone` 의 조건을 바꿈 |
| D-19 | 정리는 검사를 걸고, `--confirm-home` 이 남긴 은퇴 기록의 Go 목록도 읽어요 | 사용자 선택(2026-11-29, 노트 11273): "검사 + 은퇴 기록 목록 읽기". 검사만 걸면 Go 스킬·에이전트 정리가 영영 돌지 않아요 | 은퇴 목록 읽기를 빼거나 D-4 를 제외 표로 |
| D-20 | `mixed` 의 막다른 길은 정리 단계가, Go 세션이 살아 있지 않을 때, `state/active-sessions.json` 도 은퇴시켜 풀어요. 기존 되돌리기로 되돌려요 | 사용자 선택(2026-11-29, 노트 11273): "정리 단계가 그 파일도 은퇴" | 항목을 빼면 막다른 길이 돌아옴 |
| D-21 | 정리는 이 빌드가 설치하는 스킬 폴더와 에이전트 파일을 어느 목록이 증명해도 남겨요 (대안: 지금 판정 그대로) | 과거 목록은 이 세대 설치 전의 기록이에요. 은퇴 목록뿐 아니라 지금 `~/.moai/user-assets.json` 으로 증명하는 길의 판정도 함께 바뀌어요(사용자가 고른 범위보다 넓어요). 이 레인의 기본값, 승인 때 확인 | REQ-17 을 뺌 |
| D-22 | 거절 HOME 의 미리보기는 정리 목록과 토큰을 지금처럼 보여요 (대안: 거절 HOME 에서는 토큰을 숨겨요) | D-2(미리보기 키를 바꾸지 않음)와 같아요. 거절 글이 순서를 알려 줘요. 이 레인의 기본값, 승인 때 확인 | 미리보기에서 토큰을 뺌 |
| D-23 | 레지스트리 파일 하나만 옮기고 `active-sessions.json.lock` 은 두어요 (대안: 잠금 파일도 옮김) | 잠금 파일은 판정 표식이 아니에요. 이 레인의 앞선 제안(노트 11267)은 `.lock` 도 적었지만 옮기는 것을 줄였어요. 승인 때 확인 | 항목 하나 더함 |
| D-24 | 은퇴 목록은 "그 목록 항목이 옮겨졌고 되돌려지지 않은 가장 새 은퇴"에서 읽어요 (대안: `finished_retire` 의 가장 새 완료 은퇴) | Go 세션이 있던 은퇴는 표식 항목을 남기고 다음 은퇴에 옮겨서, 가장 새 은퇴에 목록이 없을 수 있어요 | 고르는 기준을 바꿈 |
| D-25 | 정리 보관은 백업처럼 항상 `<HOME>/.moai/cleanup` 에 두고 되돌리기도 거기만 읽어요. 앞선 빌드가 `~/.moai-cli/cleanup` 에 만든 보관은 못 찾는 대로 두고 `manifest.tsv` 를 보고 손으로 옮겨요 (대안: `cleanup-revert` 가 옛 폴더도 열기. 개정 3 의 값이고 사용자가 고르지 않았어요) | 위치는 임시 HOME 실행에서 드러났어요(`.moai-cli` 에는 새 것을 쓰지 않는 백업의 규칙, SPEC-20261125-update-conflict-baseline REQ-17). 옛 보관은 사용자 선택이에요(2026-11-29, C-199 노트 11326 의 선택 1, 개정 4). 영수증 같은 다른 상태 쓰기는 바꾸지 않아서 `--confirm` 은 그런 HOME 에서 여전히 `.moai-cli` 에 써요(코드 읽기, 해석기 고정은 C-199) | `load_receipt` 에 상태 폴더 후보를 다시 넣으면 옛 보관도 읽어요 |
| D-26 | D-16 의 레저 거절 문장은 그대로 두고, 거절 네 세대 모두 그 뒤에 `home_write::check` 의 상태별 안내(AC-2 의 영어 글)를 한 줄로 붙여요. 링크인 `~/.moai` 의 `path_link` 문장 뒤에도 같아요. 거절하는 대상, 오류 코드, 종료 코드, 아무것도 쓰지 않는 동작은 그대로예요 (대안: `go`·`mixed` 만 붙임, 또는 레저 글을 안내 글로 바꿈) | 사용자 선택(2026-11-29, 노트 11514·11519): "SPEC 개정 6, 한 줄 더하기"와 "네 상태 모두 상태별 안내 한 줄" | 더한 줄을 지움 |
| D-27 | `ledger-recover-plan` 은 AC-5 의 예외예요. 레저 자체 거절을 따르고 동작은 바꾸지 않아요 (대안: 거절 HOME 에서도 계획이 답하게 고치기) | 사용자 선택(2026-11-29, 노트 11517): "예외로 적기, 개정 6에 포함". 레저 복구의 계획은 전부터 `check_ready` 를 거쳐요(코드 읽기) | 복구 계획이 거절 HOME 에서 답하게 고치고 예외를 지움 |
| D-28 | `tidy-apply`·`tidy-restore` 에 검사를 걸어요. 비밀 파일 보호와 Go 세션 건너뛰기는 통과하는 HOME 에서 그대로예요 (대안: 예외로 적기) | 사용자 선택(2026-11-30 UTC, 노트 11525 의 ①): "①② 범위에 넣고 검사 걸기". 거절 HOME 에서 명령 전체가 멈추는 결과는 이 레인이 코드를 읽어 적었어요 | 두 검사를 지움 |
| D-29 | 저장소를 HOME 으로 전환한 프로젝트에서만, apply 명령과 `forge-report` 가 첫 변경 전에 검사해요 (대안: 영수증을 프로젝트 쪽에 대신 쓰기) | 사용자 선택(노트 11525 의 ②). 전환한 경우에만과 파일 목록은 이 레인이 읽은 것이에요 | 검사를 지움 |
| D-30 | worktree 두 명령은 HOME 의 상태 폴더 아래를 바꾸게 될 때만 거절해요. 옮겨 내기와 지우기도 HOME 을 바꾸는 것으로 읽어요 (대안: 옮겨 넣기만) | 사용자 선택(노트 11525 의 ③): "HOME 아래로 옮길 때만 거절". 옮겨 내기와 지우기를 넣은 것은 이 레인의 읽는 법이고 확인이 필요해요 | 조건을 옮겨 넣기만으로 좁힘 |
| D-31 | `card sweep --dry-run` 은 AC-5 의 예외예요. 동작은 바꾸지 않아요 | 사용자 선택(노트 11525 의 ④) | 미리보기가 답하게 `src/card/command.rs` 를 고침 |
| D-32 | `bundle add`·`bundle remove` 는 검사를 걸지 않는 이름 붙인 예외예요. 판정 수정은 카드 C-630 이 해요 (대안: C-630 랜딩까지 이 카드의 완료를 미루기) | 사용자 선택(2026-11-30 UTC, 노트 11526): "따로 카드, 개정 7에는 예외로" | C-630 뒤에 두 명령에 검사를 걸고 예외를 지움 |
| D-33 | AC-5 에 미리보기 다섯 행(`tidy-plan`·`tidy-inventory` 의 두 HOME, `card orchestrate plan` 의 한 HOME)을 예외로 적고 제품 코드는 바꾸지 않아요 (대안: 다섯 행이 종료 0 으로 답하게 고치기) | 사용자 선택(2026-11-30 UTC, 노트 11581): "SPEC 개정 8, 예외로 적기". 현재 답은 테스트 실행으로 확인했고, 이 SPEC 전부터의 답이라는 것은 코드 읽기예요 | 예외를 지우고 tidy 미리보기와 orchestrate plan 의 읽기를 고침 |

## Interview

- Q1: 쓰기 검사를 해석기 고정 전에 넣나요, 그대로 두나요? → A: 먼저 넣어요. 사용자가 "쓰기 검사를 먼저 넣음 (Recommended)"을 골랐어요(C-199 노트 10937 답 1). 이 SPEC 은 그 별도 SPEC 이고 따로 승인을 받아요.
- Q2: 거절은 어느 세대인가요? → A: `go`, `mixed`, `interrupted`, `refuse`(`backup_root` 와 `check_home_ready` 가 지금 거절하는 넷과 같아요). 이 레인이 정했고 REQ-1·AC-1 이 두 기존 관문과 같은 결과임을 시험해요.
- Q3: `unknown` 은요? → A: 통과(D-11). 정리 직후 HOME 이라서요. 이 레인이 정했어요.
- Q4: 정리 명령은 막나요? → A: 아니요(REQ-8). 제외 표에 이유를 적어요. `home-archive-*`, `cleanup-*` 는 정리 길이 아니라고 읽어 검사를 걸었어요(D-3, D-4). 리더가 기본값대로로 정했어요(2026-11-28, 승인 전 초안).
- Q5: 업데이트는 통째로 멈추나요? → A: 그래요(D-1). 사용자 결정의 글을 가장 단순하게 지키는 쪽이고 `ac12` 가 바뀌어요. 승인 때 확인이 필요한 항목이에요.
- Q6: 새 스캔이 다른 카드의 착지를 막나요? → A: 처음에는 막지 않아요. 관찰로 시작해요(D-13, `home-env-readers` D-13 과 같은 방식).
- Q7: 나머지 결정은 누가 정했나요? → A: D-2~D-17 의 기본값은 이 레인이 정했고(D-3, D-4, D-5, D-6, D-8 은 리더가 2026-11-28 에 승인 전 초안의 기본값대로 확인했어요) 승인 때 한 번에 확인해요. 사용자가 직접 정한 것은 Q1 하나예요.
- Q8: `interrupted` 와 `refuse` 의 HOME 은 쓰기가 멈춘 채 나갈 길이 있나요? → A: `refuse` 는 이유별로 손으로 고치는 길이 있고 글이 고칠 것을 말해요. `interrupted` 는 HOME 단계의 푸는 명령이 코드에 없어서(Plan 의 "세대별로 푸는 길") 손으로 되돌리는 길을 말해요. 그 길은 `moai update` 로 이어지고(AC-13), 새 되돌리기 명령을 만들지는 사용자가 골라요(D-7).
- Q9: 정리와 업데이트를 한 번에 줄 수 있나요? → A: 함께 준 호출은 정리 전에 멈추고 글이 정리만 먼저라고 말해요(D-17, AC-15). 사용자가 다음에 칠 명령은 미리보기 화면의 `--confirm-home <토큰>` 이에요.
- Q10: 정리에 검사를 걸면 Go 스킬·에이전트 정리가 돌 수 없는데 어떻게 하나요? → A: 검사를 걸고 은퇴 기록의 Go 목록도 읽어요. 사용자가 골랐어요(2026-11-29, 노트 11273). 순서는 `--confirm-home` → `--confirm-cleanup` → `--confirm`.
- Q11: `mixed` 의 막다른 길은 어떻게 푸나요? → A: Go 세션이 살아 있지 않을 때 정리 단계가 `state/active-sessions.json` 도 은퇴 폴더로 옮기고 기존 되돌리기로 되돌려요. 사용자가 골랐어요(2026-11-29, 노트 11273).
- Q12: 부분 거절의 종료 코드는요? → A: 0 이 아닌 종료예요. 사용자가 골랐어요(2026-11-29, 노트 11244).
- Q13: D-21~D-25 는 누가 정했나요? → A: 이 레인이 기본값으로 적었고, 사용자가 2026-11-29 에 개정 3 승인과 함께 확인했어요(노트 11279). D-25 는 "항상 `~/.moai/cleanup`", D-21~D-24 와 D-18 의 남은 차이(tidy 를 고른 실행의 종료 0)는 "모두 그대로"예요. 그래서 위 결정 표의 "승인 때 확인"은 끝났어요(표의 줄은 승인 digest 에 들어 있어 고치지 않았어요).
- Q16: `~/.moai` 가 파일인 HOME 에서 `ledger-status` 가 종료 1 인 것은요? → A: 남은 임시 파일 찾기의 한 줄을 고치고 그 파일을 범위에 더해요. 사용자가 골랐어요(2026-11-29, 노트 11410). AC-5 글은 그대로예요.
- Q17: 거절 HOME 의 `moai card` 거절 글이 그 상태를 푸는 방법을 말하지 않는 것은요? → A: 개정 6 으로 네 상태 모두 안내 한 줄을 더해요. 사용자가 "SPEC 개정 6, 한 줄 더하기"(노트 11514)와 "네 상태 모두 상태별 안내 한 줄"(노트 11519)을 골랐어요. 앞선 예외 D-8·D-10 도 AC-3 에 적어요. enforce 순서는 D-13 그대로예요(노트 11514 의 리더 결정).
- Q18: `ledger-recover-plan` 이 거절 HOME 에서 멈추는 것은 AC-5 에 어긋나나요? → A: 예외로 적어요. 사용자가 골랐어요(2026-11-29, 노트 11517). 나머지 계획·읽기 명령으로 AC-5 를 확인해요.
- Q19: 검사가 빠진 네 곳(tidy, 전환한 프로젝트의 영수증과 outbox, worktree 두 명령, `card sweep --dry-run`)은 어떻게 하나요? → A: 사용자가 "추천대로 개정 7 승인"을 골랐어요(2026-11-29 UTC, 노트 11525): ①② 범위에 넣고 검사, ③ HOME 아래로 옮길 때만 거절하고 읽는 법을 기준에 적기, ④ 예외.
- Q20: `bundle add`·`bundle remove` 는요? → A: 따로 카드를 열고 개정 7 에는 예외로 적어요. 사용자가 골랐어요(2026-11-29 UTC, 노트 11526). 새 카드는 C-630 이에요.
- Q21: 거절 HOME 에서 답하지 않는 미리보기 다섯 행은요? → A: 개정 8 로 AC-5 의 예외에 적고 제품 코드는 바꾸지 않아요. 사용자가 골랐어요(2026-11-30 UTC, 노트 11581, 질문 내용은 노트 11576).
- Q15: 앞선 빌드가 `~/.moai-cli/cleanup` 에 만든 보관은 어떻게 하나요? → A: 못 찾는 대로 둬요. 사용자가 골랐어요(2026-11-29, C-199 노트 11326 의 선택 1). 코드와 단언 수정은 이 카드가 해요(C-613 노트 11357).
- Q14: `--confirm` 영수증이 `.moai-cli` 로 가는 문제는 어디서 고치나요? → A: 이 카드가 아니라 후속이에요(위험 칸). 사용자가 승인 질문에서 "따로 고쳐야 한다"는 설명을 봤고(노트 11279), 맡을 곳으로 C-199 를 적은 것은 이 레인의 판단이에요.

## Result

개정 3 은 사용자가 2026-11-29 에 승인했어요(노트 11279, digest `sha256:c950c254482c7f58c4e52ced42fa65e5c722d6f1ab5b0f9aba80350aa6d838dd`). 개정 4(REQ-26·AC-24·D-25)의 승인 블록은 노트 11326·11360 을 근거로 이 레인이 옮겨 적었어요(head `354cfbd2fa` 의 digest `sha256:3a29c838398d4c918573903e070d250b99dbc03dea63080928b2881c53b2c50c`). 개정 5(Scope 한 줄)의 승인 블록은 노트 11410·11414 를 근거로 이 레인이 옮겨 적었어요. 개정 4 의 코드와 단언은 `30f8c6941f` 에 있고, 개정 5 의 `src/ledger/recover.rs` 수정(`NotADirectory` 를 빈 목록으로 보기)은 `7344db12c5` 에 있어요. 개정 6(REQ-27~29·AC-25·D-26·D-27)의 승인 블록은 노트 11514·11517·11519 를 근거로 이 레인이 옮겨 적었어요. 개정 7(REQ-30~38·AC-26~30·D-28~32)의 승인 블록은 노트 11525·11526·11530 을 근거로 이 레인이 옮겨 적었어요. 개정 8(AC-5·D-33)의 승인 블록은 노트 11581 을 근거로 이 레인이 옮겨 적었어요. 개정 6·7 의 코드와 테스트는 아래 "조각 4와 개정 6·7 구현" 절에 있고, 기준별 지금 상태도 그 절이에요.

개정 2 의 구현 상태(2026-11-29): 조각 1 과 조각 2 와 조각 2 의 수리가 랜딩됐어요(조각 2 머지 `6fba4af9fc`, 수리 head `30c6a57f62`). 종료 코드 head `2abc74a8fe`(AC-23)는 리뷰 PASS(노트 11283)이고 랜딩 순서는 리더가 정했어요(노트 11284). 조각 3 은 구현했고(`7344db12c5`, 리뷰와 랜딩 전), 조각 4~5 는 구현 전이에요.

확인해 둔 빈틈(2026-11-29, `7344db12c5`, `grep` 으로 verify 의 테스트 함수 이름을 찾음): verify 가 부르는 테스트 함수가 없는 것은 AC-11(`the_dangerous_path_runs_stop_and_change_nothing`) 하나예요. AC-1 의 `home_write` 는 이름 필터이고, AC-12 의 verify 는 테스트가 아니라 `moai check affected` 예요.

### 개정 3 구현 (2026-11-29)

커밋: RED `bb6daac6ad` → 구현 `f3b222dd81` → 옛 테스트 이전 `38df95e738` → operation 문서 `ba72939f79` → 토큰 둘의 거절 글 `5b5349b927` → 설치 게이트 RED `26b9eb8eab` → 수정 `41c3e66544`. AC-15~AC-24 의 verify 명령을 `41c3e66544` 에서 적힌 그대로 heavy slot 안에서 돌렸고 모두 종료 0 이에요(AC-23 은 6개, 나머지는 각 1개 테스트).

이 조각이 판정한 것은 AC-15~AC-24 예요. AC-1~AC-14 는 이 조각에서 판정하지 않았어요. 기준별 지금 상태는 아래 "조각 3 구현" 절에 있어요.

구현하며 드러난 것:

- 정리의 `~/.moai` 잔여 항목(`moai_leftover`)은 판정이 `go` 일 때만 나오는데, `go` HOME 은 이제 정리 적용이 거절돼요. 그래서 이 항목(`cache`·`scratch`·`tmp-*` 와 빈 폴더)은 `cleanup-apply` 로는 옮겨지지 않아요(미리보기에는 보여요). `cache`·`scratch`·`tmp-*` 는 홈 이름 표에서 Go 은퇴 대상이라(`src/home_layout.rs` `GoRetires`) 홈 단계가 맡는 이름이에요(이 경로를 따로 실행해 확인하지는 않았어요, not_run). 지워지는 것은 없어요.
- Rust 표식이 있는 `mixed` HOME 에서 홈 단계를 끝내면 판정이 `rust` 쪽이 되어 상태 폴더가 `<HOME>/.moai-cli` 에서 `<HOME>/.moai` 로 바뀌어요. 임시 HOME 으로 재 보니, 그 뒤의 미리보기에는 `switch` 부분이 없고 `.moai-cli/path/moai` 의 옛 스크립트는 그대로 남았어요. 레지스트리가 없는 `mixed` HOME 도 같게 나와서 상태 폴더 판정의 기존 동작이고, REQ-18 때문에 레지스트리가 있던 HOME 에도 적용돼요. 이 SPEC 의 AC 에는 없는 경우라 여기서 고치지 않았어요.
- `tests/update_switch_cli.rs` 의 "홈 단계 뒤 switch 거절" 두 테스트(`a_switch_refused_after_the_home_part_*`)는 레지스트리가 남는다는 전제가 REQ-18 로 사라져, Go 항목 하나를 쓰는 프로그램을 띄워 HOME 이 거절로 남게 픽스처를 바꿨어요(단언은 그대로예요).
- `moai update --confirm-cleanup` 은 토큰 비교 전에 검사를 해요(AC-16). 그래서 앞선 "정리 + switch 일 때만 먼저 검사" 줄은 없앴어요. `--confirm-home` 과 함께 주면 검사를 건너뛰어요: 그 실행은 아무것도 쓰기 전에 "한 번에 하나씩" 거절로 끝나고, 그 글을 그대로 보여요.
- **사용자 선택(2026-11-29, 노트 11307): 설치 동작은 그대로 둬요.** REQ-18 로 retire 미리보기에 레지스트리 항목이 생겨, 세대 표식과 레지스트리만 있는 `mixed` HOME 의 `home-install-plan` 이 `go_items_not_retired:1` 로 막혔어요(기존 테스트 `the_install_move_recheck_runs_its_own_scan` 실패). 사용자가 "설치를 막는 계산에서 Go 세션 파일 항목만 빼기"를 골랐고 `src/home_install.rs` 를 개정 3 쓰기 범위에 더했어요(위 승인 블록과 scope 글은 고치지 않았어요). 프로그램이 레지스트리를 쥐어 다른 표지 항목이 `marker_waits_for_in_use` 로 기다리면 그 항목은 여전히 설치를 막아요(`the_install_waits_for_go_items_but_not_for_the_session_registry`).

### 조각 3 구현 (2026-11-29)

커밋: RED `bc6d17f4d9` → 개정 5 초안 `155f62f738` → 개정 5 승인 기록 `357bb36c41` → 구현 `7344db12c5` → 기록 `24afb2f628` → 키 픽스처 수정 `83ff9d79b1`. 각 AC 의 verify 명령을 `83ff9d79b1` 에서 적힌 그대로 heavy slot 안에서 돌렸어요: AC-1 은 9개, AC-2~AC-10, AC-13~AC-22, AC-24 는 각 1개, AC-23 은 6개 테스트가 통과했어요. AC-11 은 그 이름의 테스트가 없어 0개를 돌렸어요(종료 4). `moai check affected` 결과는 카드의 READY 노트에 적어요.

`83ff9d79b1` 때의 상태(그때의 기록이고 지금 판정은 아래 절이에요): 3번·5번·7번·10번 기준은 not_met, 11번·12번·25~30번 기준은 not_run, 나머지는 met 이었어요. 5번의 이유는 `ledger-recover-plan` 이 거절 HOME 에서 기존 레저 거절로 멈추는 것(그 뒤 개정 6 의 예외, 노트 11454), 8번은 기존 `ledger_open` 테스트 26개가 통과(`6f99068490` 의 `check affected` 로그, `tests/card/ledger_open.rs` 의 단언 한 곳은 의도해서 바꿈), 24번은 개정 4(`30f8c6941f`)였어요.

의도해서 고친 기존 테스트(AC-12):

- `tests/card/ledger_open.rs`: 레저가 없는 거절 HOME 에서 쓰기용 열기가 `absent`·`io` 대신 `home_not_ready` 로 답해요. 읽기 전용 열기와 "아무것도 만들지 않아요" 단언은 그대로예요. 근거는 D-16 과 Scope 의 기존 테스트 줄이에요.
- `tests/language_set_cli.rs`: Go `~/.moai` 경우가 이제 쓰기 검사의 거절 글과 0 이 아닌 종료를 기대해요.
- `tests/key_vault_cli.rs`: 상태 폴더가 링크인 경우에 Go 표식을 쓰지 않아요. 그래서 거절하는 것은 링크예요. 이 테스트는 해석기가 `<HOME>/.moai-cli` 를 상태 폴더로 답한다는 것에 기대요. C-199 가 해석기를 고정하면 함께 고쳐야 해요.

통합 tip 과 맞춘 것: 조각 3 의 기준 `f95d60fcd1` 뒤에 tip 이 앞선 HOME 폴더를 읽지 않는 변경(C-199)을 받았어요. 그 tip 에서는 `.moai-cli/.env.glm` 을 키로 읽지 않아서, `tests/home_write_cli.rs` 의 통과 HOME 행은 키 픽스처를 `<HOME>/.moai/.env.glm` 에 두게 고쳤어요(거절 HOME 행은 그대로예요). 머지한 트리에서 돌려 보지는 않았어요(not_run).

조각 3 에서 드러난 것과 빈틈:

- 소스 스캔의 관찰 줄(`6f99068490`): 36개예요. 검사를 부르지 않는 입구 행 4개(enforce 였다면 막았을 수: `edit_diagnostics.rs lock_dir`, `home_state_retire.rs apply`·`revert`, `hooks.rs home_area_dir`), 아직 읽지 않은 행 30개, 표에 없는 사용 1개(`hook_config.rs load_in`)와 소스에 없는 표 행 1개(`hook_config.rs load`)예요. 뒤의 둘은 표의 함수 이름이 틀린 것으로 보여요. 나머지의 오탐 분류는 하지 않았어요. 조각 4~5 가 맡아요.
- 레저가 없는 거절 HOME 이나 HOME 폴더가 없을 때, card 쓰기가 이제 등록 안내 대신 `home_not_ready` 로 답해요. 어느 쪽이든 아무것도 쓰지 않아요. `.moai` 가 링크면 전처럼 링크 거절이 먼저예요.
- `moai card sweep --dry-run` 은 레저를 쓰기용으로 열어서 거절 HOME 에서는 이제 거절돼요(D-16). 따로 테스트로 돌리지는 않았어요.
- claim 저널은 HOME 으로 옮겨진 것만 검사해요. 클론 쪽 저널은 검사하지 않아요.
- `--yes` 없는 `key-remove` 는 검사 없는 미리보기로 남고, 검사는 yes 뒤에 돌아요. `key-set` 은 이제 터미널 검사와 `--prompt` 검사보다 먼저 거절 HOME 을 거절해요.
- 거절 HOME 에서 `ReportConsent::store`, `key-remove` 의 대화형 yes, `key-set --prompt` 를 돌리는 테스트는 없어요.
- 설치 스크립트: Go HOME 같은 거절 HOME 에서 `install/install.sh`(약 204~206줄)와 `install/install.ps1`(약 578~583줄)은 이 moai 에 `language-set` 이 없거나 코드를 받지 않는다고 경고해서 원인을 잘못 말해요. 설치 스크립트를 맡는 쪽의 후속이에요.
- `docs/design-review/appendix/operations/language_set.md` 와 `install/README.md` 는 거절 HOME 을 말하지 않아요. 이 SPEC 의 문서 목록 밖이에요.
- `docs/design-review/appendix/operations/cleanup_revert_plan.md:5` 는 아직 영수증을 `<상태 폴더>/cleanup` 아래에서 읽는다고 적어요(개정 4 부터 맞지 않아요). 문서 목록 밖이에요(C-613 노트 11414).
- Windows 와 Linux 는 안 돌렸어요(not_run).
- 설치 주의: 이 변경을 설치하면 `go` 나 `mixed` 로 판정되는 실제 HOME 은 정리 단계를 돌릴 때까지 모든 card 쓰기를 거절해요. 리더는 설치하기 전에 HOME 판정을 읽어요.
- 위험한 길: AC-3, AC-13, AC-14 테스트가 실제 바이너리를 임시 HOME 에서 거절 상태 넷과 링크인 상태 폴더(HOME 안 폴더를 가리킴)에 돌렸어요. AC-11 자체의 다섯 경우는 안 돌렸어요(not_run).

### 조각 4와 개정 6·7 구현 (2026-11-30 UTC)

기준은 NeXT `32dc8718d2` 를 머지한 `f13c1aebdc` 예요. 코드 head 는 `a890978c51` 이고, 이 Result 커밋은 문서만 바꿔요. 구현 에이전트 넷이 나눠 했고(A: 레저 안내 줄과 조각 4, B: 개정 7, C: 소스 스캔과 미리보기 행, D: 전환 저장소는 쓸 때만 거절), 리뷰는 아직이에요. 위 "조각 3" 절의 빈틈 가운데 관찰 줄 36개와 AC-11 not_run 은 이 조각에서 풀렸어요.

- 검증: `a890978c51` 에서 `moai check affected --card 32dc8718d2..a890978c51` 가 `result=PASS`(selection=full, 테스트 6755개 모두 통과)예요. 그 로그에서 verify 가 가리키는 테스트가 모두 PASS 인 것을 이름으로 확인했어요(이름 붙은 테스트 26개 각 1개, AC-1 필터 9개, AC-23 6개, AC-30 6개).
- 소스 스캔(AC-10, D-13): 표를 모두 읽어 분류했고 관찰 줄 0개예요. `MOAI_HOME_WRITE_CHECK=enforce` 실행도 `60d0a26af6` 에서 종료 0 이에요. 기본값은 observe 그대로예요. enforce 전환은 D-13 대로 이 head 가 랜딩된 뒤 통합 tip 에서 0줄을 두 번 확인하고 리더 결정을 기록한 다음의 다른 head 예요. 카드 기준 3 은 그 head 가 랜딩돼야 충족이에요.
- 위험한 길: AC-11, AC-26, AC-29 테스트가 실제 바이너리를 임시 HOME 에서 돌려요(거절 네 세대, 링크인 `.moai` 두 가지, 열린 파일이 있는 Go HOME, worktree 지우기와 옮기기).
- 뮤턴트는 각 테스트를 들여온 커밋에서 돌렸고 마지막 head 에서 다시 돌리지 않았어요.

D 부분(`02d9b5cde5`, `60d0a26af6`): 구현 뒤에 다시 읽어 보니 `github-apply`·`project-ci-apply` 의 게시 없는 재실행과, outbox 에 쓰지 않고 끝나는 `forge-report` 도 거절하고 있었어요. AC-3 의 "HOME 에 쓰게 되는 경우에만 거절"대로 고쳤어요. AC-27·AC-28 의 "0 이 아닌 종료"는 그 기준의 픽스처처럼 쓰게 되는 실행의 말이에요.

동작이 달라진 것(알려 둘 것):

- `.moai` 가 링크인 HOME 에서 `worktree-gc-apply` 는 HOME 아래 worktree 가 계획에 있으면 전체를 거절해요(REQ-35, REQ-36). 앞서는 지웠어요.
- 거절 HOME 이고 전환한 저장소 길에 링크가 있으면, `apply recover` 도 링크 글 대신 검사 글로 답해요(전에도 실패였어요).
- 거절 HOME 의 전환 outbox 에서 `forge-report` 는 답하기 전에 원격 읽기와 outbox 이력 읽기를 해요. artifact 검증 오류가 검사 거절보다 먼저 나와요. outbox 에 쓰게 되는 실행은 프로젝트 파일과 원격을 바꾸기 전에 거절해요.
- 쓸 것이 없는 `github-apply`·`project-ci-apply` 는 전환한 receipts 저장소가 링크여도 검사를 부르지 않아요.
- 훅 영수증은 거절 HOME 에서 프로젝트 쪽에만 쓰고, 읽을 때 두 쪽을 시간순으로 합쳐요(`src/hooks.rs`).
- `.moai` 가 파일인 HOME 에서 `cc -l --dry-run` 류의 이름 조회는 통과하고, 실제 실행은 검사 글로 거절해요.

의도해서 고친 기존 테스트(AC-12): `tests/home_state_retire_cli.rs`, `tests/process_scan_snapshot_cli.rs`, `tests/home_tidy_cli.rs`(픽스처 HOME 에 이 세대 표식, 단언 그대로), `tests/reports_move_cli.rs`(`state` 가 링크인 경우의 apply 글), `tests/worktree_gc_apply.rs`(링크 `.moai` 적용은 거절, 지우는 증명은 통과 HOME 으로), `tests/home_write_cli.rs`(레저 문장 고정값), `tests/repo_scans_table.rs`(임시 프로젝트 이름 예외 행).

기준별 상태(코드 head `a890978c51`):

- AC-1: met
- AC-2: met
- AC-3: met
- AC-4: met
- AC-5: met — 예외 일곱 행(D-27, D-31, D-33)
- AC-6: met
- AC-7: met
- AC-8: met
- AC-9: met
- AC-10: met
- AC-11: met
- AC-12: met
- AC-13: met
- AC-14: met
- AC-15: met
- AC-16: met
- AC-17: met
- AC-18: met
- AC-19: met
- AC-20: met
- AC-21: met
- AC-22: met
- AC-23: met
- AC-24: met
- AC-25: met
- AC-26: met
- AC-27: met
- AC-28: met
- AC-29: met
- AC-30: met

이 조각의 빈틈:

- `update --confirm-tidy` 거절 행은 `src/update_tidy.rs` 의 검사를 지우는 뮤턴트를 안 돌렸어요(그 파일이 예약 밖, not_run).
- `migrate-apply`·`migrate-recover` 는 표식 파일이 있는 임시 HOME 만 받아 쓰기 지점 표에 없어요(코드 읽기).
- 빌드한 바이너리의 `moai --help` 확인은 not_run 이에요(워크트리 가드 거절, 노트 11577). 명령 목록은 `tests/fixtures/help/all.txt` 에서 읽었어요.
- 링크인 `.moai-cli` 너머의 worktree 는 이름으로만 판정하고 따라가지 않아요.
- `project-ci-apply` 의 `remove` 항만 따로 보는 테스트는 없어요(삭제는 manifest 도 바꿔요).
- 커밋 `d8796e942f` 는 그 tree 그대로 빌드·테스트하지 않았어요.
- `card_cleanup_outbox_cli` 의 `ac3_a_preserved_branch_and_a_branch_checked_out_elsewhere_stay` 는 같은 코드에서 통과와 실패가 갈려요(이 변경 밖).
- `tests/home_write_cli.rs`·`tests/home_write_scan.rs`·`tests/repo_scans_table.rs` 는 C-589 범위와 겹쳐요(리더: 나중에 랜딩하는 쪽이 맞춰요).
- Windows 와 Linux 는 안 돌렸어요(not_run).

### 리뷰 FAIL 수리 (2026-11-30 UTC, 리뷰 노트 11607)

head `33add55259` 의 리뷰가 막은 것은 하나예요. 전환 저장소 프로젝트의 `agents-merge-apply --pick move` 가 거절 HOME 에서 pick 영수증(`<프로젝트>/.moai-cli/receipts/agents-pick-*`)을 먼저 쓰고 거절했어요(REQ-32, REQ-33). 같은 계열을 찾다가 `project-apply` 의 두 경우도 고쳤어요. 첫 profile 을 만들거나(`create`) project id 가 바뀌는 갱신(`update`)에서, 검사는 디스크의 profile 로 저장소를 찾는데 영수증은 새 profile 의 id 가 가리키는 저장소로 가요. HOME 에 그 id 의 pointer 가 남아 있으면 거절 HOME 에 영수증을 쓰고 종료 0 이었어요(테스트로 재현).

- pick: block 부분이 실제로 쓰게 될 때만, pick 영수증을 만들기 전에 검사해요(`6b7ecd8a42` RED, `d6080d0b70`). `leave` 와 `remove-originals`, 쓸 것이 없는 `move` 는 그대로예요.
- `project-apply`: `create`·`update` 에서 새 profile 의 id 로 pointer 를 찾아 검사해요(`558bbcb0b6`·`10e68ec223`, `389fd4920f`·`b880609724`).
- 새 행은 AC-27 의 테스트 `a_switched_project_on_a_refused_home_changes_nothing` 에 있어요. AC 와 요구사항 글은 그대로예요. 실행: `home_write_cli`, `project_update_claude_md_cli`, `project_update_plan_cli` 197개 통과(`b880609724`). 전체 체크 결과는 READY 노트에 있어요.

동작이 달라진 것:

- 검사는 통과하지만 전환한 receipts 저장소가 링크인 HOME 에서 `--pick move` 는 `failed at block: …` 와 `failed` 영수증 대신, 영수증 없이 같은 링크 오류로 멈춰요(다른 apply 와 같아요).
- 위 "동작이 달라진 것"에 없던 것: 통과 HOME 이라도 전환 outbox 가 링크면 `forge-report` 는 로컬 복사와 원격 읽기 전에 실패해요(`src/forge/report.rs`, 리뷰 비차단 지적).

### 재리뷰 FAIL 수리 (2026-11-30 UTC, 리뷰 노트 11647, 리더 결정 노트 11649)

head `c2d51db171` 의 재리뷰가 막은 것은 첫 실행 두 경우예요. 둘 다 거절하기는 했지만 폴더를 초기화한 뒤였어요(REQ-32, REQ-33, D-9 (a)).

- 새 profile 의 id 에 pointer 가 있는 첫 `moai cc`: `git init` 과 `.init-lock`·`.init-pending` 이 남았어요. 이제 `git_init` 과 `settings()` 앞에서 그 id 의 영수증 저장소를 검사해요(`src/launcher_init.rs` 의 `check_first_receipts`, git 저장소가 아닌 폴더와 저장소인 폴더 두 곳).
- 초기화 안 된 폴더의 `moai cc -l`·`-a`: `project.yaml`, `CLAUDE.md`, 영수증까지 쓴 뒤 이름 선점에서 거절했어요. 이제 이름을 정한 직후, 초기화 전에 같은 문장으로 거절해요(`src/main.rs`). `--dry-run` 과 레지스트리 규칙에 안 맞아 잠그지 않는 이름은 전과 같아요.
- 테스트: `a_first_launch_on_a_refused_home_writes_nothing`(`tests/home_write_cli.rs`). 거절 네 세대 × 빈 폴더·git 저장소에서 HOME snapshot, 프로젝트 트리, host 실행 여부를 봐요. 대조 행(pointer 없는 `cc`, 준비된 HOME 의 `cc -l`·`-a`)은 전처럼 초기화하고 시작해요. `.init-pending` 이 남은 첫 실행을 이어 가는 경우는 수리 전에도 아무것도 안 쓰고 거절했고, 행만 더했어요.
- RED: 수리 전 `745a47bf05` 에서 48건 실패. 수리 뒤 통과. 검사 하나씩 지운 뮤턴트 3개는 모두 exit 100.
- 동작이 달라진 것: 거절 HOME 에서 `-l`·`-a` 거절이 빨라져요. 문장은 같고, 사용자 설정 `launcher.yaml` 이 잘못된 경우에도 HOME 거절 문장이 먼저 나와요.
- 빈틈: `moai glm` 행은 없어요(같은 `launch` 경로, 코드 읽기). Windows 와 Linux 는 안 돌렸어요(not_run).

### 세 번째 FAIL 수리 (2026-11-30 UTC, 리뷰 노트 11669·11671, 리더 결정 노트 11670)

head `ae30a9fb26` 의 리뷰가 막은 것은 하나예요. 위 수리가 너무 많이 막았어요. `.git` 은 없고 `project.yaml` 은 있는 폴더에 같은 이름의 pointer 가 있으면, 거절 HOME 의 `moai cc` 가 HOME 에 쓰는 것이 없는데도 거절됐어요(AC-3 "HOME 에 쓰게 되는 경우에만 거절"). 새 profile 을 만들지 않으니 영수증이 없어요.

- 수리: git 저장소가 아닌 갈래는 `project.yaml` 이 없을 때만 `check_first_receipts` 를 불러요(`src/launcher_init.rs`). `.git` 이 없으면 `.init-pending` 표시도 없어요.
- 같은 계열("쓰지 않는 실행을 거절")을 막는 표 테스트 `a_first_launch_is_refused_only_where_it_would_write_under_home`: 폴더 모양 다섯(빈 폴더, 저장소, `.git` 없이 설정만, 저장소와 설정, 중단된 첫 실행) × pointer 유무 × 거절 네 세대와 준비된 HOME. 행마다 거절하는지, 시작하면서 HOME 에 쓰는지를 단정해요. 쓰는 행은 pointer 가 있고 첫 profile 이나 중단된 실행의 CLAUDE.md 를 쓸 것이 남은 경우뿐이에요.
- RED: 수리 전 코드에서 `.git` 없이 설정만 있고 pointer 가 있는 거절 네 세대 행만 실패했어요(4건). 가드 뮤턴트(`git_init` 앞 검사를 끔): 8건 실패, exit 100.
- 남은 빈틈: 표는 이름 없는 `moai cc` 만 돌아요. `moai glm` 과, 레지스트리 규칙에 안 맞는 이름의 role flag 행은 없어요.

남은 빈틈(고치지 않음):

- project id 가 바뀌는 갱신은 `project.yaml` 백업은 이전 id 의 저장소에, baseline 백업과 영수증은 새 id 의 저장소에 남겨요. 이 변경 전부터의 동작이고, `apply recover` 가 그 상태를 다루는지는 안 봤어요.
- 통과할 때 HOME 에 적은 pointer 는 그 HOME 이 거절 상태가 되면 더는 찾지 못해, 그 프로젝트는 전환하지 않은 것으로 읽혀요(코드 읽기와 테스트 픽스처).

### 조각 5: 소스 스캔 enforce 전환 (2026-11-30 UTC, 리더 결정 노트 11714)

D-13 의 조건이 채워져 `home_write_scan` 을 enforce 로 바꿨어요(커밋 `b3322c1297`). `MOAI_HOME_WRITE_CHECK` 분기와 관찰 출력은 없어졌고, 체크인된 소스와 표가 한 줄이라도 다르면 실패해요. 위 절들의 "기본값은 observe" 는 그때의 상태예요. 되돌릴 때는 D-13 대로 관찰로 되돌려요.

would-block 개수(enforce 였다면 실패했을 관찰 줄):

| head | 줄 | 내용 |
|---|---|---|
| `e081a1ecca` (조각 1) | 54 | 검사를 안 부르는 입구 행 10, 안 읽은 행 44 |
| `6f99068490` (조각 3) | 36 | 검사를 안 부르는 입구 행 4, 안 읽은 행 30, 표에 없는 사용 1, 소스에 없는 표 행 1 |
| `60d0a26af6` (조각 4) | 0 | |
| `ad7f52632e` (통합 tip, 노트 11707) | 0 | |
| `7d9bf60626` (통합 tip, 노트 11713) | 0 | |

오탐:

- 개수: 확인된 탐지기 오탐 0건, 표 오류 2줄, 분류를 바꾼 함수 1개예요. 조각 1 의 검사 없는 입구 행 10개와 안 읽은 행(조각 1 에서 44개, 조각 3 에서 30개)은 참·거짓으로 나눠 세지 않았어요.
- 36줄 가운데 `hook_config.rs` 의 두 줄은 표의 함수 이름이 틀린 것이었어요(`load` 라고 적었고 실제는 `load_in`). 스캔은 맞게 알렸어요.
- 36줄 가운데 입구 행 4줄 중 셋(`edit_diagnostics.rs lock_dir`, `home_state_retire.rs apply`·`revert`)은 검사를 더해 풀었어요. 하나(`hooks.rs home_area_dir`)는 폴더 이름만 답하고 아무것도 만들지 않는 함수였어요. 그때는 쓰는 쪽에도 검사가 없어서 검사를 `append_receipt_line_in` 에 넣고, 이 함수의 행은 `Read` 로 바꿨어요.
- 안 읽은 행 30개는 조각 4 에서 읽어 분류했어요. 그 가운데 HOME 상태가 아닌 것을 센 경우가 있었는지는 따로 적어 두지 않았어요.
- 통합 tip 의 두 번은 0줄이라 오탐도 0개예요.

그 밖에 바뀐 것:

- 설명 글만 있던 `Entry` 8행의 note 를 `cli: <명령>` 으로 맞췄어요. 설명은 행 위 주석으로 남겼어요. note 형식을 검사하는 코드는 더하지 않았어요.
- 관찰 동작을 보던 테스트 `observe_mode_reports_and_passes` 는 그 동작이 없어져 지웠어요. AC-10 글의 "관찰 모드는 보고하고 통과" 는 이 전환 뒤에는 해당이 없어요.
- `tools/repo_scans.json` 의 `home-write-check` 설명에서 enforce 환경 변수 글을 뺐어요.
- 확인: 전환 전에는 표에서 한 행을 빼도 기본 실행이 관찰 줄 하나를 남기고 통과했고, 전환 뒤에는 `MOAI_HOME_WRITE_CHECK=observe` 를 줘도 그 줄로 실패해요. `judge` 가 늘 통과하게 한 뮤턴트는 `enforce_mode_fails_on_a_difference` 가 잡아요.
- 카드 기준 3 은 이 조각에서 met 로 적지 않았어요. 상태 폴더 이름을 문자열로 join 하는 새 쓰기를 스캔이 통과시켜서, 리더 결정(노트 11726)에 따라 아래 후속이 랜딩되면 met 예요. AC-10 은 verify 명령과 "enforce 는 다르면 실패"·레지스트리 등록으로 met 이고, 관찰 통과 문구는 리더 결정(노트 11714, 환경 변수 분기 제거)으로 대상이 없어졌어요.
- 랜딩 뒤로 `src/` 에 HOME 상태 폴더를 푸는 호출을 더하는 변경은 표에 행이 없으면 체크에서 실패해요.

### 조각 5 후속: 문자열 join 탐지 (2026-11-30 UTC, 리더 결정 노트 11726)

스캔이 상수뿐 아니라 상태 폴더 이름을 적은 문자열(`.moai`, `.moai/...`)을 `home` 이 든 이름의 값에 join 한 곳도 HOME 해석으로 세요(커밋 `d387204bcc`). `-backup` 처럼 이름이 앞만 같은 폴더와 `home` 이 안 든 값은 세지 않아요. 위 설계 문단의 "`MOAI_DIR`·`HOME_STATE_DIR` 직접 이음" 에 문자열이 더해진 것이라 그 문단의 "문자열은 건너뛰어요" 는 이런 join 의 인자에는 해당하지 않아요. 요구사항과 수용 기준은 안 바뀌었어요.

- 순서: 바꾸지 않은 탐지기에서 새 테스트 `a_state_folder_literal_joined_onto_a_home_is_a_root_use` 가 실패하고(RED), 탐지기를 바꾸자 실제 소스에서 8줄이 새로 잡혔어요(would-block 8, 오탐 0).
- 새 행: `user_assets.rs` 의 `manifest_path`·`lock_path`·`guard_path`·`journal_path`(Resolver, `bundle add`·`remove` 가 검사 없이 여기에 써요. D-32 예외이고 C-630 이 없애요), `hygiene.rs holding_root`(Resolver, 쓰는 `apply` 행에 검사가 있어요), `lane_env.rs build_folder`(Resolver, 부르는 곳이 없어요), `optimize.rs agent_build_rows`(Read). `install.rs inspect` 행은 사용 수가 1에서 2가 됐어요.
- bundle 예외 행은 쓰는 함수(`add`·`remove`)가 아니라 경로 함수 네 행이에요. 스캔이 잡는 곳이 거기라서 그 note 에 D-32 와 C-630 을 적었어요.
- 확인: 문자열 비교를 뺀 뮤턴트를 새 테스트가 잡고, 앞의 두 뮤턴트도 이 코드에서 다시 잡혀요.
- 남는 한계: `home` 이 안 든 이름의 값에 든 HOME 과 맨 이름 이음(Risks 에 적힌 낱말 단위 스캔의 한계), 정의 모듈 안의 맨 이름 호출, `ROOT_CALLS` 에 없는 Resolver 행 함수를 부르는 새 쓰기, Read 행 함수에 해석 호출을 늘리지 않고 더한 쓰기. 뒤의 둘은 Risks 글에는 없어요. 스캔이 HOME 루트 해석 함수의 사용을 세는 정의(REQ-11, AC-9)에서 나오는 한계예요.
