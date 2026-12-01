---
id: SPEC-20261201-force-push-line-continuation
title: "backslash-newline 으로 이은 줄을 shell 처럼 읽어서 훅이 이은 명령도 묻고 거절해요"
status: approved
revision: 3
created: 2026-12-01
approval: {by: leader, at: 2026-12-01, basis: "user pick relayed by the leader in card note 12010: Q4 'record it as a limit' and 'approve at this digest' for revision 3 as committed in 22da837d10; revision 2 was approved in note 11992 and revision 1 in note 11889; quoted into this file by the lane that holds the card", digest: "sha256:a2932ad826f098c2a04f8ec822bab745d8c8ebb62f3b17bb1a5937e82a267ec1"}
---

# backslash-newline 으로 이은 줄을 shell 처럼 읽어서 훅이 이은 명령도 묻고 거절해요

## Intent

shell 은 작은따옴표 밖의 backslash-newline 을 지우고 두 줄을 이어서 읽어요. NeXT `6aef34d8a5` 의 명령 읽기(`src/claim_verify.rs` 의 `shell_segments`)는 backslash 만 지우고 개행을 단어에 남겨요. 그래서 이은 줄의 단어가 `--force`, `main`, `/` 로 읽히지 않고, `tool-preflight` 가 한 줄로 쓴 명령에는 하는 거절이나 질문을 빠뜨려요. force push 만이 아니라 보호 브랜치의 force push 거절과 `rm -rf /` 거절도 확인 모드에서 빠져요. 에이전트가 긴 명령을 여러 줄로 쓰는 것은 흔한 모양이에요. 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

shell 은 `#` 주석 안의 backslash 로는 줄을 잇지 않아요. 주석은 개행에서 끝나요. 개정 1 은 주석도 "작은따옴표 밖" 이라서 이어 읽게 했고, 그 head(`55e832f3ec`)에서는 바꾸기 전에 거절하거나 묻던 줄이 통과했어요(리뷰 FAIL, 카드 노트 11966). 개정 2 는 주석 안을 바꾸기 전처럼 읽어요.

실행해서 본 줄과 답은 `## Result` 에 있어요.

## Docs

- 훅은 backslash-newline 으로 이은 명령을 한 줄로 쓴 명령처럼 읽어요.
- 작은따옴표 안의 backslash-newline 과 `\\` 뒤의 개행은 shell 처럼 그대로 읽어요.
- `#` 주석 안의 backslash-newline 은 줄을 잇지 않아요. 훅은 그 자리를 바꾸기 전처럼 읽어요.
- 예: `git push --force \` 다음 줄 `origin main` 은 `git push --force origin main` 과 같은 거절을 받아요.
- 속하는 개념: tool-preflight 의 명령 읽기.

## Non-goals

- 명령 읽기의 다른 규칙(큰따옴표 안의 다른 backslash, here-document, `$'…'`, 확장)의 변경.
- 경계 판정 파서(`src/hook_bash_boundary.rs`)의 변경. 그 파서는 backslash-newline 을 이미 지워요(코드에서 읽음).
- CRLF 의 `\` 다음 CR: shell 에서도 줄이 이어지지 않아요.
- 거절·질문 문장의 변경.
- 주석이 끝나는 개행에서 명령을 나누기. 바꾸기 전부터 통과하는 줄(예: `echo x # \` 다음 줄 `rm -rf /`, 코드에서 읽었고 실행 안 함)은 이 SPEC 이 막지 않아요.
- 백틱의 짝을 따라가서 닫는 백틱을 가리기, 이은 읽기와 안 이은 읽기를 모두 판정하기.

## Requirements

- REQ-1: The command reader shall drop, before it splits words, every backslash-newline pair that stands outside single quotes and outside a comment · failure: none — a quote left open still runs to the end of the line.
- REQ-2 (REQ-1): When a command is split by a line continuation, the tool-preflight hook shall answer it as it answers the same command on one line · failure: none — the answer is the one the unsplit line already gets.
- REQ-3 (REQ-1): IF a backslash-newline stands inside single quotes or inside a comment, or its backslash is itself escaped, THEN the command reader shall read it as before this SPEC · failure: none — nothing new is judged.
- REQ-4 (REQ-3): IF the command reader cannot tell whether a backslash-newline stands in a comment (double-quoted text that holds a substitution and a `#` at the start of a word, any pair on the line after a `#` that directly follows a backtick outside quotes, escaped or not, which may open or close a substitution, or any pair after a quote that opened in a comment and ran past its end), THEN it shall read the pair as before this SPEC · failure: none — the answer is the earlier one.

## Acceptance

- AC-1 (REQ-1, REQ-2): `--force` 바로 뒤, `:ref`·`+ref` 앞, `push` 앞, 옵션 중간, 큰따옴표 안에서 이은 force push 줄이 확인 모드와 권한 우회에서 한 줄 명령과 같은 답이에요. 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test hook_line_continuation_cli -E 'test(a_force_push_split_by_a_line_continuation_is_answered_like_one_line)'`
- AC-2 (REQ-1, REQ-2): 같은 방식으로 이은, 한 줄이면 거절되는 줄(보호 브랜치 force push, `rm -rf /`)과 질문되는 줄(`reset --hard`, 강제 `clean`)이 같은 답이에요. 이음 앞뒤에 공백이 있는 줄, `#` 이 따옴표나 단어 안에 있는 줄, 주석 다음 줄에서 이은 줄도 같아요. 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test hook_line_continuation_cli -E 'test(a_refused_or_asked_command_split_by_a_line_continuation_keeps_its_answer)'`
- AC-3 (REQ-3): 작은따옴표 안의 backslash-newline, escape 된 backslash 뒤의 개행, backslash 없는 개행의 답이 그대로예요(고치기 전에도 통과) · verify: `cargo nextest run --locked --offline --test hook_line_continuation_cli -E 'test(a_newline_the_shell_keeps_is_read_as_before)'`
- AC-4 (REQ-3): 훅 가드의 단위 테스트와 명령 읽기를 쓰는 claim 확인의 기존 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --lib --test card -E 'test(hook_guards::) | test(claim_verify_cli::) | test(claim_verify_flags_2838::) | test(claim_link_cli::)'`
- AC-5 (REQ-2, REQ-3): 훅 CLI 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --test hooks_cli --test hook_preflight_bypass_cli --test hook_dispatch_cli`
- AC-6 (REQ-3, REQ-4): 주석 안에 backslash-newline 이 있는 10줄(`eval`, inline alias, `clean -n`·`--dry-run`, 이어지는 두 주석, 치환 안의 주석, 주석 안의 따옴표)이 확인 모드와 권한 우회에서 바꾸기 전 base 와 같은 결정이에요. 개정 1 의 head 에서 실패해요 · verify: `cargo nextest run --locked --offline --test hook_line_continuation_cli -E 'test(a_backslash_newline_in_a_comment_keeps_the_earlier_answer)'`

## Scope

- write: `.moai/specs/SPEC-20261201-force-push-line-continuation/`
- write: `src/claim_verify.rs`
- write: `tests/hook_line_continuation_cli.rs`
- forbidden: `src/hook_bash_boundary.rs`, 어떤 settings 파일, 실제 원격으로의 push

## Plan

1. 재현 테스트를 먼저 넣고 AC-1, AC-2 의 실패와 AC-3 의 통과를 기록해요(승인 전에 하는 것은 여기까지예요).
2. 승인 뒤, 같은 훅 파일을 고치는 앞선 작업이 랜딩된 tip 을 이 브랜치에 머지해요.
3. `shell_segments` 가 작은따옴표 밖의 backslash-newline 을 단어를 만들지 않고 건너뛰어요(큰따옴표 안 포함).
4. 가드 뮤턴트를 확인하고 `moai check affected --card` 를 돌려요.
5. (개정 2) `shell_segments` 가 단어 첫 자리의 `#` 부터 개행까지를 주석으로 기억하고, 주석 안이거나 주석인지 알 수 없는 자리의 backslash-newline 은 바꾸기 전처럼 읽어요.

## Risks

- 명령 읽기는 deny 가드, 확인, PR 머지 확인, 커밋 계열 가드, claim 확인이 함께 써요. 모두 이은 줄을 한 줄로 읽게 돼요. 지금 통과하던 이은 명령이 거절이나 질문이 될 수 있어요.
- 지금은 잘못 읽어서 질문되는 줄 가운데, 한 줄로 쓰면 통과하는 명령은 통과하게 돼요(Q2). 예: 로컬 폴더 원격 force push 를 경로 앞에서 이은 줄(코드에서 읽은 것이고 실행하지 않았어요).
- 파서가 원래 읽지 못하는 형태(스크립트 파일, 계산된 명령 낱말 등)는 이 SPEC 이 다루지 않아요.
- (개정 2) 주석인지 알 수 없어서 바꾸기 전처럼 읽는 자리에서는, 이은 줄이 한 줄 명령과 다른 답일 수 있어요(바꾸기 전과 같은 답이에요).
- 실제 `claude` 세션에서는 확인하지 않아요. 판단 대상 명령은 실행하지 않아요.

## Interview

- Q1: 어디를 고칠까요? 선택지: (기본안 가) 명령 읽기 한 곳(`shell_segments`)을 고쳐서 이 읽기를 쓰는 모든 가드가 shell 처럼 읽어요 / (나) force push 확인과 거절만 고치고 `rm`, `reset --hard` 같은 다른 가드의 빈틈은 남겨요. -> A: (가) 명령 읽기 한 곳을 고쳐요(사용자 답, 카드 노트 11889).
- Q2: 지금 잘못 읽은 덕에 질문되는 줄(한 줄로 쓰면 통과하는 명령)은 어떻게 할까요? 선택지: (기본안 가) 한 줄 명령과 같은 답(통과) — REQ-2 그대로예요 / (나) 지금처럼 질문을 남겨요 — 두 가지 읽기를 모두 판정하는 코드가 필요해서 요구와 설계가 바뀌어요. -> A: (가) 한 줄 명령과 같은 답이에요(사용자 답, 카드 노트 11889).
- Q3: (개정 2) 주석 안의 backslash-newline 은 어떻게 읽을까요? 선택지: (기본안 가) 바꾸기 전처럼 읽어요 — 전에 거절·질문하던 줄은 그대로이고, 전에 통과하던 줄은 그대로 통과해요 / (나) shell 처럼 주석이 끝나는 개행에서 명령을 나눠요 — 지금 통과하는 줄도 거절·질문이 되고, 바꾸기 전에 거절하던 모양 일부가 통과할 수 있어 요구와 설계가 바뀌어요. -> A: (가) 바꾸기 전처럼 읽어요(사용자 답, 카드 노트 11992).
- Q4: (개정 3) 따옴표 밖의 백틱 바로 뒤 `#` 은 어떻게 읽을까요? 닫는 백틱 뒤(`` echo `x`#; git push ⏎-f origin feature ``)라면 shell 에서는 주석이 아니에요. 선택지: (기본안 가) 주석인지 알 수 없는 자리로 보고 바꾸기 전처럼 읽어요 — 그 모양의 이은 줄은 바꾸기 전 답(통과) 그대로예요 / (나) 백틱 짝을 따라가는 코드를 더해요 — 짝을 잘못 세면 주석 안을 이어 읽어서 바꾸기 전에 거절하던 줄이 통과할 수 있어요 / (다) 이은 읽기와 안 이은 읽기를 모두 판정해 더 강한 답을 써요 — 두 한계가 함께 막히지만 요구와 설계가 커져요. -> A: (가) 한계로 적어요(사용자 답, 카드 노트 12010). (다)는 후속 후보예요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 고칠 곳은 명령 읽기 한 곳이에요 | 원인이 한 곳이고 shell 의 규칙은 모든 가드에 같아요 | Q1 (나)를 고르면 가드별 처리로 바꿔요 |
| D-2 | 기준은 "한 줄로 쓴 명령과 같은 답" 이에요 | shell 이 실행하는 것이 그 한 줄이에요 | Q2 (나)를 고르면 요구를 바꿔요 |
| D-3 | 주석 안과, 주석인지 알 수 없는 자리는 바꾸기 전처럼 읽어요 | 바꾸기 전에 거절·질문하던 줄이 약해지지 않는 가장 좁은 방법이에요 | Q3 (나)를 고르면 요구를 바꿔요 |
| D-4 | 백틱 바로 뒤의 `#` 은 주석인지 알 수 없는 자리로 읽어요 | 짝을 세다가 틀리면 바꾸기 전에 거절하던 줄이 통과할 수 있어요 | Q4 (나) 또는 (다)를 고르면 요구와 코드를 바꿔요 |

## Result

### 개정 3, 2026-12-01(UTC), head `fdc92d3898`, NeXT `a0585c8144` 머지, macOS

- AC-1: met — verify exit 0, 1 passed. 고치기 전 실패는 `e483fa1d6c` 의 기록이에요.
- AC-2: met — verify exit 0, 1 passed. 따옴표나 escape 뒤 `#` 의 5줄은 `2b137dca92` 에서 그때의 코드에 실패하는 것을 기록했어요.
- AC-3: met — verify exit 0, 1 passed(고치기 전에도 통과).
- AC-4: met — verify exit 0, 104 passed.
- AC-5: met — verify exit 0, 134 passed.
- AC-6: met — verify exit 0, 1 passed. 테스트는 지금 16줄이고 base `3cfda4f05a` 의 명령 읽기에서도 16줄 결정이 같아요. 개정 1 의 코드에서는 당시의 10줄이 모두 실패했어요.
- 승인(노트 11992) 뒤 `90fc314166` 에서 주석 안과 알 수 없는 자리를 바꾸기 전처럼 읽게 고쳤어요. 자동 보안 리뷰가 따옴표나 escape 뒤의 `#` 도 주석으로 읽는 것을 짚어서 `68225229ae` 에서 고쳤어요.
- 상태 폴더 가드(`state_dir_tests`, `path_root_direct_sites`): 9 passed.
- 가드 뮤턴트(`2042ecd21c` 에서 한 곳씩 바꾸고 되돌림, 모두 exit 100. 그 뒤 소스 `src/claim_verify.rs` 는 NeXT 머지에서도 바뀌지 않았어요):
  - 따옴표 밖의 줄 이음을 버리는 갈래 삭제 → AC-1, AC-2 의 테스트 실패
  - 주석이면 안 잇는 조건 삭제 → AC-2, AC-6 의 테스트 실패
  - 주석에서 열린 따옴표 조건 삭제 → AC-6 의 테스트 실패
  - 큰따옴표 안의 치환과 `#` 경우 삭제 → AC-6 의 테스트 실패
  - escape 한 백틱 뒤의 `#` 을 주석으로 보는 것 삭제 → AC-6 의 테스트 실패
  - 단어 첫 자리 조건 삭제(모든 `#` 을 주석으로) → AC-2 의 테스트 실패
  - 작은따옴표 안에서도 버리게 바꿈 → AC-3 의 테스트 실패
- 자동 보안 리뷰의 나머지 지적: 큰따옴표 안의 치환과 `#` 은 REQ-4 대로예요. 늘 잇게 하면 `$(… # …)` 안의 주석을 이어 읽어서 바꾸기 전에 거절하던 줄이 통과해요(AC-6 의 행).
- 남는 한계(Q4 의 답, 노트 12010)를 `68225229ae` 에서 임시 테스트로 쟀어요(재고 되돌림). 답은 8건 모두 base 와 같아요. 두 읽기를 모두 판정하는 방법은 후속 후보예요. 아래 `⏎` 는 backslash-newline 이에요.

| 이은 줄 | 확인 모드: 한 줄 → 이은 줄 | 권한 우회: 한 줄 → 이은 줄 | 자리 |
| --- | --- | --- | --- |
| `` echo `x`#; git clean ⏎-fd `` | 질문 → 통과 | 질문 → 통과 | 닫는 백틱 뒤(Q4) |
| `` echo `x`#; git push ⏎-f origin feature `` | 질문 → 통과 | 거절 → 통과 | 닫는 백틱 뒤(Q4) |
| `eval "echo ' #' $(true); git clean ⏎-fd"` | 질문 → 통과 | 거절 → 거절 | 큰따옴표 안의 치환과 `#`(REQ-4) |
| `` eval "echo ' #' `true`; git push ⏎-f origin feature" `` | 질문 → 통과 | 거절 → 거절 | 큰따옴표 안의 치환과 `#`(REQ-4) |

- 확인하지 않은 것: 실제 `claude` 세션, Linux, Windows 실행. 가이드 수신함 파일(`docs/guide/_inbox/`)은 승인된 Scope 에 없어서 만들지 않았어요.

개정 1 은 리뷰에서 FAIL 이에요(head `55e832f3ec`, 카드 노트 11966): 주석 안의 backslash-newline 도 버렸어요. 아래는 개정 1 의 기록이고, 그 안의 AC 번호와 결과는 개정 1 의 것이에요.

### 개정 1, 2026-12-01(UTC), head `b0db187e54`, NeXT `3cfda4f05a` 머지, macOS

- verify 명령 5개(개정 1 의 AC-1~AC-5): 모두 exit 0(1, 1, 1, 104, 134 passed)
- 고치기 전 실패: 첫 머지(`028de94206`) 뒤 소스를 고치기 전에도 3개 중 2 실패, 1 통과이고 아래 표의 25건 그대로였어요. `moai tdd green` 은 `0277376a04` 에서 기록한 체크를 통과로 적었어요.
- 상태 폴더 가드(`state_dir_tests`, `path_root_direct_sites`): `0277376a04` 에서 9 passed. clippy `--all-targets -D warnings` 는 같은 코드에서 exit 0.
- 가드 뮤턴트(`b0db187e54` 에서 한 곳씩 바꾸고 되돌림):
  - 따옴표 밖의 줄 이음을 버리는 갈래 삭제 → AC-2 테스트 exit 100(AC-1 테스트도 실패)
  - 큰따옴표 안의 개행 거르기 삭제 → AC-1 테스트 exit 100
  - 작은따옴표 안에서도 backslash 와 개행을 버리게 바꿈 → AC-3 테스트 exit 100
- 개정 1 때 "주석 줄이 backslash 로 끝나는 경우는 바꾸기 전에도 같다" 고 적었는데 틀렸어요. `eval` 의 두 번째 읽기와 옵션 판정에서는 바꾸기 전에 거절·질문하던 줄이었어요(노트 11966).
- 가이드 수신함 파일(`docs/guide/_inbox/`)은 승인된 Scope 에 없어서 만들지 않았어요.
- 확인하지 않은 것: 실제 `claude` 세션, Linux, Windows 실행.

### 승인 전의 재현

2026-12-01(UTC), base `6aef34d8a5`(소스는 바꾸지 않음), macOS. `cargo nextest run --locked --offline --no-fail-fast --test hook_line_continuation_cli`(heavy-slot 안): exit 100, 3 tests run: 1 passed, 2 failed. 실패한 둘은 AC-1, AC-2 의 테스트이고, AC-3 의 테스트는 통과했어요. 테스트는 임시 월드(임시 HOME, `target/` 아래 임시 저장소)에서 실제 바이너리의 `hook-dispatch` 를 불러요. 판단 대상 명령은 실행하지 않았어요.

아래 `⏎` 는 backslash-newline 이에요. 한 줄 명령과 답이 다른 25건이에요.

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
