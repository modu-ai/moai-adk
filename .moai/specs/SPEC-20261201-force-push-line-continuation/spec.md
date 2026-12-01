---
id: SPEC-20261201-force-push-line-continuation
title: "backslash-newline 으로 이은 줄을 shell 처럼 읽어서 훅이 이은 명령도 묻고 거절해요"
status: approved
revision: 5
created: 2026-12-01
approval: {by: leader, at: 2026-12-01, basis: "user pick relayed by the leader in card note 12091: 'approve' for revision 5, which replaces one example line of AC-9, as committed in 814593caff; the note binds that head and this digest; revision 4 was approved in note 12077 and recorded in 1095bafc89; quoted into this file by the lane that holds the card", digest: "sha256:58b97085f724475b86acbc078d64566f7bbb9ec57ca9e58c50db6487245c5481"}
---

# backslash-newline 으로 이은 줄을 shell 처럼 읽어서 훅이 이은 명령도 묻고 거절해요

## Intent

shell 은 작은따옴표 밖의 backslash-newline 을 지우고 두 줄을 이어서 읽어요. NeXT `6aef34d8a5` 의 명령 읽기(`src/claim_verify.rs` 의 `shell_segments`)는 backslash 만 지우고 개행을 단어에 남겨요. 그래서 이은 줄의 단어가 `--force`, `main`, `/` 로 읽히지 않고, `tool-preflight` 가 한 줄로 쓴 명령에는 하는 거절이나 질문을 빠뜨려요. force push 만이 아니라 보호 브랜치의 force push 거절과 `rm -rf /` 거절도 확인 모드에서 빠져요. 에이전트가 긴 명령을 여러 줄로 쓰는 것은 흔한 모양이에요. 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

개정 1~3 은 명령 읽기 하나가 shell 의 따옴표와 주석 상태를 따라가며 이을지 말지 정했어요. 그 상태가 shell 과 어긋나는 곳에서는, 바꾸기 전에는 남은 개행 덕에 거절하거나 묻던 줄이 통과해요. 개정 1 은 리뷰에서 FAIL 이었고(head `55e832f3ec`, 카드 노트 11966), 개정 3 도 FAIL 이었어요(head `37a96c1cd7`, 카드 노트 12038: `$'…\'…'`, 치환 안의 따옴표). 개정 4 는 읽기 하나를 더 정교하게 만들지 않고, 이은 읽기와 바꾸기 전 읽기를 모두 판정해 가장 강한 답을 써요(사용자 답, 카드 노트 12043).

실행해서 본 줄과 답은 `## Result` 에 있어요. 아래 `⏎` 는 backslash-newline 이에요.

## Docs

- backslash-newline 이 있는 명령을 훅은 세 가지로 읽어요: 바꾸기 전 읽기, 주석 자리는 잇지 않는 읽기, 작은따옴표 밖은 모두 잇는 읽기예요.
- 세 답 가운데 가장 강한 답(거절 > 질문 > 통과)을 써요. 바꾸기 전에 거절하거나 묻던 줄은 약해지지 않아요.
- 예: `git push --force \` 다음 줄 `origin main` 은 `git push --force origin main` 과 같은 거절을 받아요.
- 이은 줄이 한 줄 명령보다 강한 답을 받는 경우가 있어요. 바꾸기 전에 그렇게 답하던 줄이에요. 예: `git clean -fd \` 다음 줄 `-n` 은 한 줄이면 통과하지만 계속 질문돼요.
- 훅이 한 줄로 써도 못 읽는 모양(`then`·`do` 같은 shell 예약어 뒤의 명령, `$'…'` 안의 따옴표 등)은 새로 막지 않아요.
- 속하는 개념: tool-preflight 와 claim 확인 훅의 명령 읽기.

## Non-goals

- 명령 읽기의 다른 규칙(큰따옴표 안의 다른 backslash, here-document, `$'…'`, 확장)의 변경.
- 경계 판정 파서(`src/hook_bash_boundary.rs`)의 변경. 그 파서는 backslash-newline 을 이미 지워요(코드에서 읽음).
- CRLF 의 `\` 다음 CR: shell 에서도 줄이 이어지지 않아요.
- 거절·질문 문장의 변경.
- 주석이 끝나는 개행에서 명령을 나누기. 예: `true # note ⏎git push -f origin feature` 는 세 읽기 모두 통과해요(재어 봤어요).
- 백틱의 짝을 따라가서 닫는 백틱을 가리기.
- 명령 낱말 찾기(`command_index`)가 shell 예약어를 건너뛰게 하기(Q7).
- 한 줄로도 못 읽는 따옴표 모양. 예: `echo $'\'' '#'; git clean -fd` 는 한 줄로 써도 통과해요(재어 봤어요).
- claim 확인 훅이 `eval` 의 인자를 읽기. 예: `eval "$(echo "a" # ⏎git push -f origin feature)"` 는 바꾸기 전에도 지금도 claim 확인을 지나가요(재어 봤어요). `tool-preflight` 는 이 줄을 확인 모드에서 물어요(AC-6).

## Requirements

- REQ-1: The command reader shall read a command that holds a backslash-newline in three ways: the earlier way, which keeps the newline in the word as before this SPEC; the comment-keeping way, which drops each pair outside single quotes except in a comment or where it cannot tell; and the joining way, which drops each pair outside single quotes · failure: none — a quote left open still runs to the end of the line.
- REQ-2 (REQ-1): When a Bash command holds a backslash-newline, the tool-preflight hook shall judge it under each of the three readings and give the strongest answer, a deny over an ask over a pass, and among equal answers the one of the comment-keeping reading before the joining one and the earlier one · failure: none — the answer before this SPEC is always one of the three.
- REQ-3 (REQ-2): When one of the three readings reads a split command as the same command on one line, the tool-preflight hook shall answer the split command at least as strongly as the one-line command · failure: none — the answer is one the hook already gives.
- REQ-4 (REQ-1): When a command holds a backslash-newline, the claim-verify hook shall check it under every one of the three readings that finds a git commit or push in it and refuse it when any of those checks refuses · failure: a check that cannot be made is refused, as before.
- REQ-5 (REQ-2, REQ-4): The tool-preflight hook and the claim-verify hook shall not answer any command more weakly than before this SPEC · failure: none — the earlier reading is judged as before.
- REQ-6 (REQ-2, REQ-4): IF a command holds no backslash-newline, THEN each of the two hooks shall judge it once and answer as before this SPEC · failure: none — nothing new is judged.
- REQ-7 (REQ-2): While it judges one call under more than one reading, the tool-preflight hook shall append no more than one engine log line per rule for that call · failure: a line that cannot be appended is dropped, as before.

## Acceptance

- AC-1 (REQ-2, REQ-3): `--force` 바로 뒤, `:ref`·`+ref` 앞, `push` 앞, 옵션 중간, 큰따옴표 안에서 이은 force push 줄이 확인 모드와 권한 우회에서 한 줄 명령과 같은 답(결정과 문장)이에요. 바꾸기 전 읽기에서는 실패해요 · verify: `cargo nextest run --locked --offline --test hook_line_continuation_cli -E 'test(a_force_push_split_by_a_line_continuation_is_answered_like_one_line)'`
- AC-2 (REQ-2, REQ-3): 같은 방식으로 이은, 한 줄이면 거절되는 줄(보호 브랜치 force push, `rm -rf /`)과 질문되는 줄(`reset --hard`, 강제 `clean`)이 같은 답이에요. 이음 앞뒤에 공백이 있는 줄, `#` 이 따옴표나 단어 안에 있는 줄, 주석 다음 줄에서 이은 줄도 같아요 · verify: `cargo nextest run --locked --offline --test hook_line_continuation_cli -E 'test(a_refused_or_asked_command_split_by_a_line_continuation_keeps_its_answer)'`
- AC-3 (REQ-5, REQ-6): 작은따옴표 안의 backslash-newline, escape 된 backslash 뒤의 개행, backslash 없는 개행, 이어진 무해한 명령 4줄의 결정이 모드마다 바꾸기 전과 같아요(통과/통과, 질문/거절, 질문/거절, 통과/통과). 고치기 전에도 통과해요 · verify: `cargo nextest run --locked --offline --test hook_line_continuation_cli -E 'test(a_newline_the_shell_keeps_is_read_as_before)'`
- AC-4 (REQ-5, REQ-6): 훅 가드의 단위 테스트와 명령 읽기를 쓰는 claim 확인의 기존 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --lib --test card -E 'test(hook_guards::) | test(claim_verify_cli::) | test(claim_verify_flags_2838::) | test(claim_link_cli::)'`
- AC-5 (REQ-5, REQ-6): 훅 CLI 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --test hooks_cli --test hook_preflight_bypass_cli --test hook_dispatch_cli`
- AC-6 (REQ-5): 주석 안에 backslash-newline 이 있는 19줄(`eval`, inline alias, `clean -n`·`--dry-run`, 이어지는 두 주석, 치환 안의 주석, 주석 안의 따옴표, 따옴표 상태가 어긋나는 4줄, 치환 안의 큰따옴표 2줄)이 확인 모드와 권한 우회에서 바꾸기 전 base 와 같은 결정이에요. 뒤의 6줄은 개정 3 의 코드에서 실패해요 · verify: `cargo nextest run --locked --offline --test hook_line_continuation_cli -E 'test(a_backslash_newline_in_a_comment_keeps_the_earlier_answer)'`
- AC-7 (REQ-2, REQ-3): 닫는 백틱 뒤의 `#` 2줄과, 큰따옴표 안에 치환과 `#` 이 있는 2줄(개정 3 의 한계)이 한 줄 명령과 같은 결정(질문/질문, 질문/거절, 질문/거절, 질문/거절)이에요. 개정 3 의 코드에서는 실패해요 · verify: `cargo nextest run --locked --offline --test hook_line_continuation_cli -E 'test(a_line_the_comment_keeping_reading_leaves_unjoined_is_answered_like_one_line)'`
- AC-8 (REQ-2, REQ-5): 한 읽기만 잡는 줄이 가장 강한 답이에요. `eval`·`bash -c` 의 `if true; then ⏎…` 3줄은 바꾸기 전 답(거절/거절, 거절/거절, 질문/거절), `git clean -fd ⏎-n` 과 `⏎--dry-run` 은 질문/질문, 주석에서 따옴표가 열리는 3줄은 질문/거절, `eval true # ⏎git push ⏎-f origin feature` 는 질문/거절, `bash -c 'git push ⏎-f origin main'` 은 거절/거절이에요 · verify: `cargo nextest run --locked --offline --test hook_line_continuation_cli -E 'test(a_line_only_one_reading_judges_gets_the_strongest_answer)'`
- AC-9 (REQ-4, REQ-5): claim 확인 훅이, 바꾸기 전 읽기만 push 를 찾는 줄(`bash -c "true # c ⏎git push -f origin feature"`)과 이은 읽기만 찾는 줄(`git ⏎push origin feature`)을 둘 다 `not a git commit or push` 라는 이유로 넘기지 않아요 · verify: `cargo nextest run --locked --offline --test hook_line_continuation_cli -E 'test(a_continuation_line_reaches_the_claim_check_under_every_reading)'`
- AC-10 (REQ-7): 관찰 모드의 직접 머지 확인에 걸리는 이은 줄 한 번에 엔진 로그의 `would_block` 줄이 하나예요 · verify: `cargo nextest run --locked --offline --test hook_line_continuation_cli -E 'test(a_continued_merge_line_writes_one_log_line)'`

## Scope

- write: `.moai/specs/SPEC-20261201-force-push-line-continuation/`
- write: `src/claim_verify.rs`
- write: `src/hook_engine.rs`
- write: `tests/hook_line_continuation_cli.rs`
- forbidden: `src/hook_bash_boundary.rs`, 어떤 settings 파일, 실제 원격으로의 push

## Plan

1. 승인 전: 지적 1·2 의 실패하는 6줄을 넣고 개정 3 의 코드에서 실패를 기록해요(`b8c34c0548`, 했어요). 세 읽기의 답을 임시 테스트로 재요(했어요, 커밋하지 않았어요).
2. 승인 뒤, 통합 tip 을 이 브랜치에 머지해요.
3. AC-3, AC-6~AC-10 의 테스트를 먼저 넣고 실패(AC-3, AC-10 은 통과)를 기록해요.
4. `shell_segments` 가 세 읽기 가운데 지금 고른 읽기를 따라요. `tool-preflight` 와 claim 확인 훅은 명령에 backslash-newline 이 있을 때만 읽기를 바꿔 가며 판정해 가장 강한 답을 써요. 코드 주석을 이 동작에 맞춰 고쳐요.
5. 가드 뮤턴트를 확인하고 `moai check affected --card` 를 돌려요.

## Risks

- 이은 줄은 판정이 세 번이 돼요. 가드의 git 호출과 claim 확인의 GitHub 읽기도 그만큼 늘 수 있어요. 훅 시간은 재지 않았어요. backslash-newline 이 없는 명령은 한 번이에요.
- 바꾸기 전에 통과하던 줄이 새로 질문·거절될 수 있어요. 지금까지 통과하던 이은 명령이 이 SPEC 의 목적대로 걸리는 것과, 모두 잇는 읽기가 shell 이 주석이나 따옴표로 보는 글까지 이어 읽는 것 두 가지예요. 재어 본 줄에서 뒤의 것은 주석에서 따옴표가 열리는 3줄(확인 모드 통과 → 질문)이에요. 그 3줄은 shell 에서 따옴표가 닫히지 않는 모양이에요(코드로 읽었고 shell 에서 실행 안 함).
- 바꾸기 전에 잘못 읽어 질문·거절되던 줄은 계속 그렇게 답해요(노트 11889 의 Q2 답과 달라요, 아래 `## Interview` 뒤의 표).
- 파서가 원래 읽지 못하는 형태(스크립트 파일, 계산된 명령 낱말, Non-goals 의 모양)는 이 SPEC 이 다루지 않아요.
- 실제 `claude` 세션에서는 확인하지 않아요. 판단 대상 명령은 실행하지 않아요.

## Interview

- Q1: 어디를 고칠까요? 선택지: (기본안 가) 명령 읽기 한 곳(`shell_segments`)을 고쳐서 이 읽기를 쓰는 모든 가드가 shell 처럼 읽어요 / (나) force push 확인과 거절만 고치고 `rm`, `reset --hard` 같은 다른 가드의 빈틈은 남겨요. -> A: (가) 명령 읽기 한 곳을 고쳐요(사용자 답, 카드 노트 11889).
- Q2: 지금 잘못 읽은 덕에 질문되는 줄(한 줄로 쓰면 통과하는 명령)은 어떻게 할까요? 선택지: (기본안 가) 한 줄 명령과 같은 답(통과) — REQ-2 그대로예요 / (나) 지금처럼 질문을 남겨요 — 두 가지 읽기를 모두 판정하는 코드가 필요해서 요구와 설계가 바뀌어요. -> A: (가) 한 줄 명령과 같은 답이에요(사용자 답, 카드 노트 11889). 개정 4 는 Q5 의 답에 따라 이 답과 다르게 가요(아래 표).
- Q3: (개정 2) 주석 안의 backslash-newline 은 어떻게 읽을까요? 선택지: (기본안 가) 바꾸기 전처럼 읽어요 — 전에 거절·질문하던 줄은 그대로이고, 전에 통과하던 줄은 그대로 통과해요 / (나) shell 처럼 주석이 끝나는 개행에서 명령을 나눠요 — 지금 통과하는 줄도 거절·질문이 되고, 바꾸기 전에 거절하던 모양 일부가 통과할 수 있어 요구와 설계가 바뀌어요. -> A: (가) 바꾸기 전처럼 읽어요(사용자 답, 카드 노트 11992). 개정 4 에서도 바꾸기 전 읽기의 답은 늘 남아요.
- Q4: (개정 3) 따옴표 밖의 백틱 바로 뒤 `#` 은 어떻게 읽을까요? 닫는 백틱 뒤(`` echo `x`#; git push ⏎-f origin feature ``)라면 shell 에서는 주석이 아니에요. 선택지: (기본안 가) 주석인지 알 수 없는 자리로 보고 바꾸기 전처럼 읽어요 — 그 모양의 이은 줄은 바꾸기 전 답(통과) 그대로예요 / (나) 백틱 짝을 따라가는 코드를 더해요 — 짝을 잘못 세면 주석 안을 이어 읽어서 바꾸기 전에 거절하던 줄이 통과할 수 있어요 / (다) 이은 읽기와 안 이은 읽기를 모두 판정해 더 강한 답을 써요 — 두 한계가 함께 막히지만 요구와 설계가 커져요. -> A: (가) 한계로 적어요(사용자 답, 카드 노트 12010). 개정 4 는 Q5 의 답으로 (다) 쪽이에요.
- Q5: (개정 4) "…(force-push 줄 이음) 두 번째 리뷰 FAIL: 일부러 만든 따옴표·주석 모양(예: `$'\''`나 `$(… # ⏎ rm -rf /)`)에서, 바꾸기 전에는 거절하던 줄이 새 코드에서 통과해요. 어떻게 고칠까요?" -> A: "두 읽기 모두 판정 (추천)"(사용자 답, 카드 노트 12043).
- Q6: (개정 4) 어느 읽기를 함께 판정할까요? 재어 보니 읽기 두 개로는 어느 묶음이든 한 줄보다 약한 줄이 남아요(`## Result` 의 표). 선택지: (기본안 가) 셋 — 바꾸기 전, 주석 자리는 안 잇기, 모두 잇기. 재어 본 줄에서 남는 약한 줄이 없고, 판정이 세 번이에요 / (나) 둘 — 바꾸기 전 + 주석 자리는 안 잇기(개정 3). 백틱·치환의 4줄이 계속 통과해요. AC-7 이 빠져요 / (다) 둘 — 바꾸기 전 + 모두 잇기. 개정 3 의 주석 추적 코드를 지울 수 있지만, 주석 다음 줄에서 다시 이은 2줄이 통과해요(바꾸기 전과 같은 답). AC-2 와 AC-8 에서 그 줄이 빠져요. -> A: (가) 셋이에요(사용자 답, 카드 노트 12077).
- Q7: (개정 4) `bash -c "if true; then ⏎git push -f origin main; fi"` 처럼 shell 예약어 뒤의 명령은, 한 줄로 쓰면 바꾸기 전에도 확인 모드에서 통과해요(`command_index` 가 `then`·`do` 를 건너뛰지 않아요). 개정 4 에서 이은 형태는 바꾸기 전 답(거절·질문) 그대로예요. 한 줄 형태는 어떻게 할까요? 선택지: (기본안 가) 이 SPEC 은 고치지 않고 후속 카드로 올려요 — 한 줄 형태는 계속 통과해요 / (나) 이 SPEC 에서 예약어를 건너뛰게 해요 — 요구·테스트가 늘고, 지금 통과하는 한 줄 명령이 모든 가드에서 거절·질문이 될 수 있어요. -> A: (가) 따로 카드로 올려요(사용자 답, 카드 노트 12077).
- Q8: (개정 5) 개정 4 의 AC-9 가 든 예시 `eval "$(echo "a" # ⏎git push -f origin feature)"` 는 바꾸기 전 읽기도 claim 확인에서 push 를 못 찾아요. 그래서 그 AC 는 적힌 대로 통과할 수 없어요(`## Result` 의 표). 어떻게 할까요? 선택지: (기본안 가) 예시를 바꾸기 전 읽기만 push 를 찾는 줄 `bash -c "true # c ⏎git push -f origin feature"` 로 바꿔요 — 훅의 동작은 개정 4 와 같아요 / (나) claim 확인 훅이 `eval` 의 인자를 읽게 해요 — 요구와 코드가 늘고, 지금 claim 확인을 지나가는 `eval` 의 commit·push 가 새로 검사돼요. -> A: (가) 예시를 바꿔요(사용자 답, 카드 노트 12091).

노트 11889 의 답과 부딪히는 곳(개정 3 의 문장 → 개정 4):

| 개정 3 의 자리 | 그때의 문장 | 개정 4 |
| --- | --- | --- |
| Q2 의 답 | "(가) 한 줄과 같은 답" | 바꾸기 전에 질문·거절하던 줄은 계속 그래요. 재어 본 예: `git clean -fd ⏎-n`, `⏎--dry-run` 은 한 줄이면 통과, 이은 줄은 질문/질문 |
| REQ-2 | "shall answer it as it answers the same command on one line" | 한 줄보다 약하지 않게(REQ-3), 바꾸기 전보다 약하지 않게(REQ-5) |
| Docs | "한 줄로 쓴 명령처럼 읽어요" | 세 가지로 읽고 강한 답을 써요 |
| D-2 | "기준은 한 줄로 쓴 명령과 같은 답" | 새 D-2 |
| Risks | "한 줄로 쓰면 통과하는 명령은 통과하게 돼요(Q2). 예: 로컬 폴더 원격 force push 를 경로 앞에서 이은 줄" | 통과로 바뀌지 않아요. 그 예는 틀렸어요: `git push -f ../primary feature` 와 `./mirror.git` 은 한 줄도 질문/거절이에요(재어 봤어요) |
| Non-goals | "이은 읽기와 안 이은 읽기를 모두 판정하기" | 지웠어요 |
| Q1 의 답, D-1 | "고칠 곳은 명령 읽기 한 곳" | 읽기는 그 한 곳이고, 답을 합치는 곳으로 판정의 두 입구(`src/hook_engine.rs`, claim 확인 훅)가 늘어요 |

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 읽는 법은 명령 읽기 한 곳이 갖고, 답은 판정의 두 입구에서 합쳐요 | 읽기 결과를 한 목록으로 합치면 순서대로 읽는 가드(작업 폴더 따라가기, 한 폴더 확인)의 답이 어느 쪽으로든 바뀔 수 있어요(코드에서 읽음) | 개정 4 를 되돌리면 개정 3 의 한 읽기예요 |
| D-2 | 기준은 "바꾸기 전보다 약하지 않고, 읽을 수 있는 모양은 한 줄 명령보다도 약하지 않게" 예요 | 읽기가 shell 과 어긋나도 바꾸기 전 답이 구조로 남아요 | Q5 를 다시 정해야 해요 |
| D-3 | 읽기는 셋이에요 | 두 개로는 4줄 또는 2줄이 한 줄보다 약해요(`## Result`) | Q6 (나)·(다)를 고르면 요구와 AC 를 바꿔요 |
| D-4 | shell 예약어 뒤의 한 줄 명령은 이 SPEC 밖이에요 | 바꾸기 전부터의 빈틈이고 backslash-newline 과 따로예요 | Q7 (나)를 고르면 요구를 더해요 |

## Result

### 3차 리뷰 FAIL 의 수리(카드 노트 12138, 리더 결정 12139), 2026-12-02(UTC), head `f132d4ea31`, NeXT `238773f954` 머지, macOS

요구와 확인 조건의 문장은 바꾸지 않았어요. 리뷰가 찾은 것은 코드의 비용이에요: 주석 유지 읽기가 큰따옴표 안의 줄 이음마다 그때까지의 글 전체를 다시 훑어서, 48KB 명령에서 훅이 제한 시간 10초를 넘겼어요. 코드는 글자를 넣을 때 "치환을 봤다", "낱말 첫머리의 `#` 을 봤다" 두 표시를 갱신해 그 판단을 상수 시간에 답해요. 판단의 정의는 그대로예요(`$(` 이나 백틱이 있고 공백이나 `;&|()<>` 백틱 뒤에 `#` 이 있을 때).

아래 확인 명령은 적힌 그대로 heavy-slot 안에서 돌렸고 모두 exit 0 이에요(이 head 에서 처음부터 다시 돌렸어요).

- AC-1: met, 1 passed
- AC-2: met, 1 passed
- AC-3: met, 1 passed
- AC-4: met, 104 passed
- AC-5: met, 134 passed
- AC-6: met, 1 passed
- AC-7: met, 1 passed
- AC-8: met, 1 passed
- AC-9: met, 1 passed
- AC-10: met, 1 passed

- 새 테스트 `a_long_continued_command_is_answered_inside_the_hook_timeout`(요구·기준 문장에는 더하지 않았어요): 48KB, 줄 이음 12,000개인 줄을 `tool-preflight` 두 모드와 `claim-verify --hook` 이 훅 제한 시간 10초 안에 답해요. 답은 `ask`, `deny`, exit 2(`more than one folder`)예요.
- 고치기 전 실패: 테스트를 넣은 `2d642486d1` 에서 `moai tdd red` 로 기록했어요(exit 100, test-failure). 같은 테스트를 한 번 더 돌려 실패 이유를 읽었어요: 디버그 빌드에서 확인 모드 173초, 권한 우회 111초, claim 확인 66초라 시간 제한 단언에서 실패했고 결정 단언은 통과했어요. 수리 `66982a6c6f` 뒤 `moai tdd green` 이 통과였고, 같은 테스트는 0.58초예요.
- 가드 뮤턴트(`66982a6c6f` 뒤 소스에서 한 곳을 바꾸고 `git checkout -- src/claim_verify.rs` 로 되돌림): 표시 대신 글 전체를 다시 훑는 옛 판단으로 바꾸면 위 테스트가 exit 100 이에요(187초, 174초, 78초).
- clippy `--all-targets -D warnings`: 첫 실행이 `for` 루프 하나를 지적해서(`f132d4ea31` 에서 `if let` 로 고침) 최종 head 에서 exit 0 이에요.
- 확인하지 않은 것: 실제 `claude` 세션과 release 빌드의 시간(리뷰는 release 빌드로 쟀고 이 테스트는 디버그 빌드예요), Linux, Windows 실행.

### 개정 5 의 결과, 2026-12-01(UTC), head `4d676d2f44`, NeXT `238773f954` 머지, macOS

아래 확인 명령은 적힌 그대로 heavy-slot 안에서 돌렸고 모두 exit 0 이에요.

- AC-1: met, 1 passed
- AC-2: met, 1 passed
- AC-3: met, 1 passed
- AC-4: met, 104 passed
- AC-5: met, 134 passed
- AC-6: met, 1 passed
- AC-7: met, 1 passed
- AC-8: met, 1 passed
- AC-9: met, 1 passed
- AC-10: met, 1 passed

- 고치기 전 실패: 새 테스트를 넣은 `608f0ad553` 에서 8개 중 4 실패, 4 통과였고 `moai tdd red` 에 기록했어요(exit 100). AC-9 의 예시 행(`93ea36aaab`)과 관문 단언(`aa79ebd236`)을 바꾼 뒤에는 `src` 두 파일만 `608f0ad553` 상태로 잠깐 되돌려 다시 기록했고(exit 100), 되돌린 뒤 `moai tdd green` 이 통과였어요.
- 가드 뮤턴트(`4d676d2f44` 에서 한 곳씩 바꾸고 되돌림): 7개 모두 exit 100. 이은 명령을 바꾸기 전 읽기로만, 바꾸기 전 읽기 빼기, 질문의 강도를 통과와 같게, `tool-preflight` 가 첫 읽기만, claim 확인이 첫 읽기만, 관문이 읽기 하나만, 규칙마다 한 줄 조건 빼기예요.
- clippy `--all-targets -D warnings`: 첫 실행은 `apply_rule_mode` 의 인자 수로 실패했고, 로그 줄이 함께 쓰는 값을 한 구조체로 묶은 `4fb6b4ba7d` 에서 exit 0 이에요. 머지 뒤의 clippy 는 카드 체크가 돌려요.
- 구현에서 정한 것: backslash-newline 이 없는 명령은 바꾸기 전 읽기로 한 번 판정해요. 가드가 글을 준비하면서 그 짝을 만들어도 전처럼 읽어요(REQ-6).
- 확인하지 않은 것: 실제 `claude` 세션, Linux, Windows 실행, 이은 줄의 훅 시간과 GitHub 읽기 횟수. 코드로 읽으면 통과하는 이은 commit·push 줄은 찾는 읽기마다 확인해서 최대 세 번 읽어요.

### 개정 4 의 구현과 AC-9 예시 측정, 2026-12-01(UTC), macOS

- 실패하는 테스트는 `608f0ad553` 에 있고 `moai tdd red` 에 기록했어요(exit 100, test-failure). 구현은 `3a3e0a51ff` 예요.
- 새 테스트 파일 8개: 7 passed, 1 failed. 실패는 AC-9 의 테스트이고 개정 4 의 예시 줄에서 멈춰요(`not a git commit or push`). 그 테스트의 뒤 단언은 그 실행에서 닿지 않았어요.
- 커밋하지 않은 임시 단위 테스트로 claim 확인의 읽기를 읽기별로 쟀어요(같은 head, 되돌렸어요). 바꾸기 전 읽기 열은 개정 4 의 "바꾸기 전 읽기" 예요.

| 줄 | 주석 자리는 안 잇기 | 모두 잇기 | 바꾸기 전 |
| --- | --- | --- | --- |
| `eval "$(echo "a" # ⏎git push -f origin feature)"` | 못 찾음 | 못 찾음 | 못 찾음 |
| `bash -c "true # c ⏎git push -f origin feature"` | 못 찾음 | 못 찾음 | 찾음 |
| `git ⏎push origin feature` | 찾음 | 찾음 | 못 찾음 |

- 같은 임시 테스트에서, AC-9 테스트의 뒤 단언이 쓰는 두 폴더 commit 줄은 모두 잇는 읽기에서만 "more than one folder" 였어요.
- `bash -c "true # c ⏎…"` 줄은 shell 이 이어서 `true` 뒤를 주석으로 보므로 push 를 실행하지 않아요(shell 규칙으로 읽었고 실행 안 함). 바꾸기 전에 확인하던 줄이라 계속 확인해요(REQ-5).

### 개정 4 승인 전의 측정, 2026-12-01(UTC), macOS

- 실패하는 6줄(AC-6 의 뒤 6줄)은 커밋 `b8c34c0548` 에 있고 `moai tdd red` 에 기록했어요(exit 100, test-failure). 그 소스는 개정 3 의 head `37a96c1cd7` 과 같아요.
- 커밋하지 않은 임시 테스트로 112줄을 확인 모드와 권한 우회에서 쟀어요. 같은 줄을 `src/claim_verify.rs` 만 바꿔 세 번 돌렸어요: base `a0585c8144`(바꾸기 전 읽기), `37a96c1cd7` 과 같은 소스(주석 자리는 안 잇기), `55e832f3ec`(개정 1, 모두 잇기). 세 번 모두 테스트는 통과했고 두 파일은 되돌렸어요. 임시 월드(임시 HOME, `target/` 아래 임시 저장소)에서 명령 글만 넣었고 판단 대상 명령은 실행하지 않았어요.
- 아래 표의 "합친 답" 은 잰 답 가운데 강한 것을 고른 계산이에요. 합쳐 판정하는 코드는 아직 없어서 실행하지 않았어요(`not_run`). claim 확인 훅(AC-9)과 로그 줄(AC-10)은 재지 않았어요.

| 읽기 묶음 | 바꾸기 전보다 약한 줄 | 한 줄보다 약하게 남는 이은 줄 |
| --- | --- | --- |
| 셋(기본안) | 0 | 0 |
| 바꾸기 전 + 주석 자리는 안 잇기 | 0 | 4: `` echo `x`#; git clean ⏎-fd ``, `` echo `x`#; git push ⏎-f origin feature ``, `eval "echo ' #' $(true); git clean ⏎-fd"`, `` eval "echo ' #' `true`; git push ⏎-f origin feature" `` |
| 바꾸기 전 + 모두 잇기 | 0 | 2: `eval true # ⏎git clean ⏎-fd`, `eval true # ⏎git push ⏎-f origin feature` |

두 열 모두 한 줄로도 못 읽는 모양(Non-goals)은 빼고 셌어요. 마지막 줄의 두 건은 `-fd`, `-f` 앞을 잇지 않은 줄과 비교했어요. 셋째 줄의 `eval "echo ' #' …"` 2건의 한 줄 답은 이번에 다시 재지 않았고 개정 3 때(`68225229ae`) 잰 값이에요.

### 개정 3(리뷰 FAIL, 카드 노트 12038), 2026-12-01(UTC), head `fdc92d3898`, NeXT `a0585c8144` 머지, macOS

아래의 번호는 개정 3 의 AC 이고 개정 4 의 결과가 아니에요.

- 개정 3 의 verify 명령 6개: 모두 exit 0(차례로 1, 1, 1, 104, 134, 1 passed). 고치기 전 실패는 `e483fa1d6c` 와 `2b137dca92` 의 기록이에요. 주석 테스트는 그때 16줄이었고 base `3cfda4f05a` 의 명령 읽기에서도 결정이 같았어요.
- 상태 폴더 가드(`state_dir_tests`, `path_root_direct_sites`): 9 passed.
- 가드 뮤턴트(`2042ecd21c` 에서 한 곳씩 바꾸고 되돌림): 7개 모두 exit 100(따옴표 밖 갈래, 주석 조건, 주석에서 열린 따옴표, 큰따옴표 안 치환, escape 한 백틱, 단어 첫 자리 조건, 작은따옴표).
- 리뷰가 위 head 계열(`37a96c1cd7`)에서 찾은 것: 따옴표·주석 상태가 shell 과 어긋나는 6줄에서 바꾸기 전보다 약한 답(노트 12038). 개정 3 의 "주석 자리는 바꾸기 전처럼" 은 그 줄들에서 사실이 아니었어요.
- 확인하지 않은 것: 실제 `claude` 세션, Linux, Windows 실행.

### 개정 1(리뷰 FAIL, 카드 노트 11966), 2026-12-01(UTC), head `b0db187e54`, NeXT `3cfda4f05a` 머지, macOS

개정 1 은 주석 안의 backslash-newline 도 버렸어요(head `55e832f3ec`). 아래의 번호는 개정 1 의 AC 예요.

- 개정 1 의 verify 명령 5개: 모두 exit 0(1, 1, 1, 104, 134 passed).
- 고치기 전 실패: 첫 머지(`028de94206`) 뒤 소스를 고치기 전에도 3개 중 2 실패, 1 통과였어요. `moai tdd green` 은 `0277376a04` 에서 기록한 체크를 통과로 적었어요.
- 상태 폴더 가드: `0277376a04` 에서 9 passed. clippy `--all-targets -D warnings` 는 같은 코드에서 exit 0.
- 가드 뮤턴트(`b0db187e54`): 3개 모두 exit 100.
- 개정 1 때 "주석 줄이 backslash 로 끝나는 경우는 바꾸기 전에도 같다" 고 적었는데 틀렸어요(노트 11966).

### 승인 전의 재현

2026-12-01(UTC), base `6aef34d8a5`(소스는 바꾸지 않음), macOS. `cargo nextest run --locked --offline --no-fail-fast --test hook_line_continuation_cli`(heavy-slot 안): exit 100, 3 tests run: 1 passed, 2 failed. 실패한 둘은 AC-1, AC-2 의 테스트이고, AC-3 의 테스트는 통과했어요. 테스트는 임시 월드에서 실제 바이너리의 `hook-dispatch` 를 불러요. 판단 대상 명령은 실행하지 않았어요.

한 줄 명령과 답이 다른 25건이에요.

| 이은 줄 | 확인 모드(`default`) | 권한 우회 | 한 줄 명령의 답 |
| --- | --- | --- | --- |
| `git push --force⏎ origin feature` | 통과 | 통과 | 질문 / 거절 |
| `git push origin ⏎+feature` | 통과 | 통과 | 질문 / 거절 |
| `git push ⏎-f origin feature` | 통과 | 통과 | 질문 / 거절 |
| `git ⏎push -f origin feature` | 통과 | 통과 | 질문 / 거절 |
| `git push --for⏎ce origin feature`(따옴표 있고 없고) | 통과 | 통과 | 질문 / 거절 |
| `git push -f origin ⏎:old` | 삭제가 아닌 문장 | 삭제가 아닌 문장 | 삭제 문장 |
| `git push --force⏎ origin main` | **통과** | 거절(경계 판정) | **거절** |
| `git push --force origin ⏎main` | 질문 | 거절(경계 판정) | **거절** |
| `git push --force⏎ origin NeXT` | 통과 | 한 줄과 같은 거절 | 질문 / 거절 |
| `rm -rf ⏎/` | **통과** | 거절(경계 판정) | **거절** |
| `git reset ⏎--hard` | 통과 | 통과 | 질문 |
| `git clean ⏎-fd` | 통과 | 통과 | 질문 |

권한 우회의 보호 브랜치와 `rm` 은 backslash-newline 을 지우는 경계 판정 파서가 따로 잡아요. 확인 모드에는 그 판정이 없어요.

고치기 전 기준선(같은 base 의 소스, heavy-slot 안): AC-4 의 명령은 104 passed(hook_guards 35, claim_verify_cli 37, claim_verify_flags_2838 4, claim_link_cli 28), AC-5 의 명령은 123 passed. 새 테스트 파일이 걸릴 수 있는 저장소 스캔(`--test` 12개)은 모두 통과했어요. 실패하는 재현 테스트는 커밋 `e483fa1d6c` 에 있고 `moai tdd red` 에 기록했어요(exit 100, test-failure).
