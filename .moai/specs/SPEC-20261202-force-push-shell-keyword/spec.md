---
id: SPEC-20261202-force-push-shell-keyword
title: "shell 예약어 뒤의 명령을 읽어서 훅이 몸통의 강제 푸시와 파괴 명령도 묻고 거절해요"
status: approved
revision: 2
created: 2026-12-02
parent: SPEC-20261201-force-push-line-continuation
branch: spec/force-push-shell-keyword-20261202
approval: {by: leader, at: 2026-12-02, basis: "revision 2 (AC-1/AC-2 parenthetical answer descriptions only; requirements, tests and verify commands unchanged): user pick relayed by the leader in card note 12217 — '문서를 실측에 맞추고 재승인 (추천)', option 가 of card note 12215 — after the RED run measured the real dispatch answers; the approval target digest is recorded in card note 12219 and read from the revision-2 text commit 80d04b7b1b; revision 1 was approved in card note 12194 (the 12-word reserved-word set and the approval of revision 1, commit 578280fc28) and recorded in 5aaafa0ebe; quoted into this file by the lane that holds the card", digest: "sha256:077c205b26cab1c8d55e750ac8e5ffac2d69e5f3ce0da9b2c9f000e739a73e03"}
---

# shell 예약어 뒤의 명령을 읽어서 훅이 몸통의 강제 푸시와 파괴 명령도 묻고 거절해요

## Intent

shell은 `if true; then git push -f origin main; fi`에서 `then` 뒤의 명령을 그대로 실행해요. 명령 낱말 찾기(`src/claim_verify.rs`의 `command_index`)는 `NAME=value` 할당과 wrapper만 건너뛰고 shell 예약어는 건너뛰지 않아서, `;` 뒤에 `then`·`do`·`else`로 시작하는 세그먼트의 명령을 가드가 못 봐요. 확인 모드에서는 강제 푸시와 파괴 명령의 질문이 빠지고 권한 우회에서는 거절이 빠져요. 한 줄로 써도, `bash -c` 안이든 평문이든 같은 빈틈이에요. 앞 SPEC 개정 4의 Q7에서 사용자가 이 고침을 따로 카드로 올리기로 정했어요. 재 본 표(카드 노트 12185, 2026-12-02): 예약어를 건너뛰게 하면 몸통·조건·`!` 부정의 가드 명령이 베어 명령과 같은 답을 받고, 가드 명령이 없는 평범한 줄의 답은 하나도 안 바뀌어요. 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

## Docs

- 명령 읽기가 세그먼트 첫머리의 shell 예약어를 건너뛰면, 그 뒤의 진짜 명령이 명령으로 읽혀요.
- 예: `bash -c "if true; then git push -f origin main; fi"`는 `git push -f origin main`을 한 줄로 쓴 것과 같은 답(권한 우회 거절, 확인 모드 질문)을 받아요.
- 가드 명령이 없는 한 줄 명령의 답은 바뀌지 않아요(재 본 4줄과 `echo hello`는 바뀌기 전후 모두 통과).
- 속하는 개념: tool-preflight 훅과 claim 확인 훅의 명령 읽기(명령 낱말 찾기).

## Non-goals

- `for`·`case` 헤더 세그먼트의 낱말을 명령으로 읽기 — 반복 목록의 낱말(`f`, `in`, `a`)은 명령이 아니에요(Q1 (다)를 고르면 요구가 늘어요).
- 토큰화와 backslash-newline, 따옴표 상태 읽기의 변경 — 앞 SPEC이 고친 곳이에요.
- 새로운 가드나 새 거절·질문 문장의 추가.
- 스크립트 파일, 변수에 담긴 명령(`$CMD`), `eval` 인자의 읽기.
- 거절·질문 문장의 변경.

## Requirements

- REQ-1: The command word finder (`command_index` in `src/claim_verify.rs`) shall find, behind `NAME=value` assignments and wrapper words as before, the first segment word that is not one of the shell reserved words `!`, `{`, `}`, `if`, `then`, `elif`, `else`, `fi`, `while`, `until`, `do`, `done`, and use it as the command the segment runs.
- REQ-2 (REQ-1): When a command line runs a guarded command behind one of those reserved words, the tool-preflight hook shall answer the line with the same answer it gives the same guarded command written bare on one line · failure: none — the answer is one the hook already gives the bare command.
- REQ-3 (REQ-1): The tool-preflight hook and the claim-verify hook shall not answer any command more weakly than before this SPEC · failure: none — a segment that does not lead with one of the reserved words is read word for word as before.

## Acceptance

- AC-1 (REQ-1, REQ-2): 확인 모드와 권한 우회에서, `bash -c "if true; then git push -f origin main; fi"`, `sh -c 'for f in a b; do git push -f origin main; done'`, `bash -c "while true; do git reset --hard HEAD~1; done"`, `for i in 1 2; do git clean -fd; done`, 평문 `if true; then git push -f origin main; fi`, else 몸통 `bash -c "if true; then echo a; else git push -f origin main; fi"`와 `if true; then :; else git push -f origin main; fi`, 조건 `bash -c "if git push -f origin main; then echo hi; fi"`, `! git push -f origin main`이 각각의 베어 명령(`git push -f origin main`, `git reset --hard HEAD~1`, `git clean -fd`)과 같은 답(결정과 문장)을 받아요: 강제 푸시는 두 모드 모두 거절(거절 가드의 문장 그대로), `reset --hard`와 강제 `clean`은 두 모드 모두 질문이에요. 이 테스트는 바꾸기 전에는 실패해요 — 권한 우회의 예약어 뒤 줄은 이미 경계 판정이 관통하지만 문장이 달라요 · verify: `cargo nextest run --locked --offline --test hook_shell_keyword_cli -E 'test(a_command_behind_a_shell_reserved_word_is_answered_like_one_line)'`
- AC-2 (REQ-1, REQ-2): create-only lease push `bash -c "if true; then git push --force-with-lease=main: origin main; fi"`가 베어 `git push --force-with-lease=main: origin main`과 같은 답(두 모드 모두 거절 — 거절 가드가 create-only lease를 포함한 강제 표지를 세는 것은 지금과 같아요)을 받아요. 바꾸기 전에는 확인 모드에서는 통과, 권한 우회에서는 문장만 다른 거절(경계 판정 문장)이었어요 · verify: `cargo nextest run --locked --offline --test hook_shell_keyword_cli -E 'test(a_create_only_lease_push_behind_a_shell_reserved_word_is_answered_like_one_line)'`
- AC-3 (REQ-3): 가드 명령이 없는 줄 `bash -c "if [ -f README.md ]; then echo hi; fi"`, `for f in *.rs; do cargo fmt --check; done`, `while read line; do echo $line; done < notes.txt`, `bash -c "if true; then moai card next; fi"`, `echo hello`의 결정이 확인 모드와 권한 우회에서 바뀌기 전과 같아요(모두 통과). 고치기 전에도 통과해요 · verify: `cargo nextest run --locked --offline --test hook_shell_keyword_cli -E 'test(a_construct_line_without_a_guarded_command_keeps_its_answer)'`
- AC-4 (REQ-3): 명령 읽기를 쓰는 기존 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --lib --test card -E 'test(hook_guards::) | test(claim_verify_cli::) | test(claim_verify_flags_2838::) | test(claim_link_cli::)'`
- AC-5 (REQ-3): 훅 CLI 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --test hooks_cli --test hook_preflight_bypass_cli --test hook_dispatch_cli --test statusline_guard_false_positive`

## Scope

- write: `.moai/specs/SPEC-20261202-force-push-shell-keyword/`
- write: `src/claim_verify.rs`
- write: `tests/hook_shell_keyword_cli.rs`
- read-only: `src/hook_guards.rs`, `src/hook_engine.rs`
- forbidden: 어떤 settings 파일, 실제 원격으로의 push, `src/hook_bash_boundary.rs`

## Plan

1. (했어요) 승인 전 측정: 19줄 × 5가드를 바꾸기 전과 후보 패치 상태에서 재 요(카드 노트 12185와 이 SPEC의 AC 예시). 심은 패치와 프로브는 되돌렸어요.
2. 승인 뒤: 통합 브랜치 tip을 이 브랜치에 다시 읽어 머지해요(앞 SPEC의 tip은 이미 머지됐어요).
3. AC-1~AC-3의 테스트를 `tests/hook_shell_keyword_cli.rs`에 넣고 바꾸기 전 실패(AC-3은 통과)를 `moai tdd red`로 기록해요.
4. `command_index`가 REQ-1의 예약어를 건너뛰게 하고, 코드 주석을 이 동작에 맞춰요.
5. `moai tdd green`, 새 가드 테스트마다 뮤턴트 한 줄, `cargo fmt --all`, `moai check affected --card`, SPEC Result를 기록해요.

## Risks

- 재 본 19줄 외의 모양에서 팬텀 명령 이름이 바뀌는 곳이 있어요(`if [ …`의 `[`, 리다이렉트의 `<`). 가드가 그 이름으로 답하지 않아 답은 그대로예요(코드로 읽었어요).
- 이어진 형태 안의 서로 다른 두 폴더 commit/push(`if git -C a commit -m x; then git -C b push; fi`)는 이제 평문 두 명령과 같은 오류 답을 받아요(`git_target_dir`, exit 2). 프로브에서 재지 않았어요(not_run); 구현 테스트에서 한 줄로 확인해요.
- wrapper가 섞인 모양(`if true; then sudo git push -f origin main; fi`)은 건너뛰기가 할당·예약어·wrapper를 반복 순회해 읽어요. 프로브에서 재지 않았어요(not_run); 구현 테스트에서 한 줄로 확인해요.
- 예약어 건너뛰기는 상수 시간 스캔이라 훅 시간에 유의미한 변화가 없을 것으로 읽혀요(코드로 읽었어요, 재지 않았어요).
- 실제 claude 세션에서는 확인하지 않아요. 판단 대상 명령은 실행하지 않아요.

## Interview

- Q1: 명령 낱말 찾기가 어디까지 shell 예약어로 볼까요? (가) 이 카드가 가리킨 `then`·`do`·`else`만 — 조건(`if git push …`)과 `!` 부정은 계속 못 읽어요 / (나, 기본안) 앞 SPEC의 `open_shell_structure`가 이미 쓰는 12개 목록(`!`, `{`, `}`, `if`, `then`, `elif`, `else`, `fi`, `while`, `until`, `do`, `done`) — 조건·부정·그룹의 명령도 같은 방법으로 읽혀요. 재 본 표에서 평범한 줄의 답 변화는 없었어요 / (다) `for`·`case` 헤더까지 — 반복 목록의 낱말(`f`, `in`, `a`)이 명령으로 읽혀요. -> A: (나) 12개 목록이에요(사용자 답 "if·while 묶음 12개 (추천)", 리더 결정 노트 12194, 2026-12-02). REQ-1이 이미 이 목록이라 개정을 올리지 않아요.
- Q2: 이 SPEC(개정 1)을 승인할까요? 기본안은 Q1 (나)예요. -> A: 승인이에요(사용자 답 "승인 (추천)", 리더 결정 노트 12194, 2026-12-02; 승인 digest는 frontmatter `approval`에 있어요).
- Q3: (개정 2) RED 실행(dispatch 실측)이 개정 1의 AC 서술과 어긋났어요: 강제 푸시의 베어 답은 두 모드 모두 거절(거절 가드가 모든 모드에서 먼저 답해요), `reset --hard`·강제 `clean`은 두 모드 모두 질문, lease push도 두 모드 모두 거절이에요. 어떻게 할까요? (가) AC-1·AC-2의 괄호 서술만 실측으로 바꿔요 — 요구·테스트·verify 명령은 그대로 / (나) 글은 그대로 두고 Result에만 실측을 적어요 — 승인된 글과 결과가 어긋나요. -> A: (가) 서술을 실측에 맞춰요(사용자 답 "문서를 실측에 맞추고 재승인 (추천)", 리더 결정 노트 12217, 2026-12-02). 요구·테스트·verify 명령은 바뀌지 않았어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 고치는 곳은 명령 낱말 찾기(`command_index`) 한 곳이에요. 가드와 훅 엔진은 바꾸지 않아요 | 다섯 가드의 바꾸기 전/뒤 판정이 판독기 하나만으로 바뀌었어요(카드 노트 12185, 2026-12-02) | 가드가 예약어를 스스로 열게 하려면 이 변경을 되돌려요 |

## Result

### 개정 2 승인 뒤의 결과, 2026-12-02(UTC), head `f82fb5046b`, NeXT `8e76d66db5` 머지, macOS

검사의 밑은 구현 전에 fast-forward 로 이 브랜치에 머지한 NeXT tip `8e76d66db5039030687c6bccf168c2879dabdb93` 이고, 아래 확인은 그 위에 놓인 head `f82fb5046b23d767afbfeac1825f1a007d9b04b3` 의 트리에서 macOS 로 돌렸어요.

- AC-1: met, 1 passed
- AC-2: met, 1 passed
- AC-3: met, 1 passed
- AC-4: met, 104 passed
- AC-5: met, 137 passed

- 고치기 전 실패: 테스트를 넣은 `49a05911a5` 에서 `moai tdd red` 로 기록했어요(슬롯 최대 2): AC-1 필터 exit 100(test-failure), AC-2 필터 exit 100(test-failure), AC-3 필터는 통과(exit 0). 고친 head 에서 `moai tdd green` 은 세 필터 모두 exit 0 이에요.
- 답 쌍 실측: 고치기 전에는 예약어 뒤 줄이 확인 모드에서 `(allow, )` 로, 권한 우회에서는 경계 판정 문장 `moai-boundary/protected-ref…` 로 답했어요. 고친 뒤에는(AC-1·AC-2 필터를 고친 head 에서 `cargo nextest run … --nocapture` 로 다시 돌려 읽었어요, exit 0) 예약어 줄 11개와 lease 줄이 두 모드 모두 베어 명령과 똑같은 결정과 가드 문장으로 답해요: 강제 푸시는 거절(`MoAI tool-preflight: a force push to main or master is refused.`), `reset --hard` 와 강제 `clean` 은 질문(각자의 확인 문장), create-only lease push 도 같은 거절 문장이에요. 바꾸기 전 관측은 개정 2 가 바로잡은 AC-1·AC-2 서술과 맞아요.
- 가드 뮤턴트(각각 한 번 심고 `git checkout -- src/claim_verify.rs` 로 되돌렸고, 사이와 뒤에 트리가 깨끗한지 읽었어요): (1) `command_index` 의 예약어 건너뛰기 while 블록을 지우면 AC-1 테스트가 exit 100(`Summary … 1 test run: 0 passed, 1 failed`)이에요. (2) `RESERVED_WORDS` 에서 `"then"` 을 지우면 AC-2 테스트가 exit 100(`Summary … 0 passed, 1 failed`)이에요. AC-3 의 테스트는 가드 명령이 없는 줄의 답을 고정하므로 뮤턴트를 받지 않아요.
- verify 명령의 결과: AC-4 는 exit 0(`Summary [6.962s] 104 tests run: 104 passed, 3942 skipped`), AC-5 는 exit 0(`Summary [16.076s] 137 tests run: 137 passed, 0 skipped`)이에요(앞 SPEC SPEC-20261201-force-push-line-continuation 의 AC-5 134 passed 에 statusline_guard_false_positive 의 테스트 3개를 더한 수예요).
- fmt/clippy: `cargo fmt --all` exit 0, `cargo clippy --all-targets -- -D warnings` exit 0(1m35s. `-D warnings` 를 `--` 앞에 두었던 첫 실행은 cargo 자신의 인자 오류로 실패했고 lint 지적이 아니에요).
- SPEC 이력: 개정 1 은 카드 노트 12194 의 사용자 답으로, 개정 2 는 카드 노트 12215 의 (가)(리더가 노트 12217 로 전해 준 답)로 승인됐어요. RED 실측이 개정 1 의 AC 괄호 서술과 어긋난 뒤 서술을 실측에 맞췄어요: 거절 가드가 모든 모드에서 확인쪽보다 먼저 답해요. 답은 Interview Q1–Q3 에 있어요.
- 확인하지 않은 것: 실제 claude 세션(테스트는 임시 세계에서 실제 바이너리의 `hook-dispatch` 를 부를 뿐이에요), Linux 와 Windows 실행, 훅 시간(예약어 건너뛰기는 상수 시간 스캔이므로 유의미한 변화가 없을 것으로 코드에서 읽었고, 시간은 재지 않았어요).
