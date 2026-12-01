---
id: SPEC-20261201-force-push-line-continuation
title: "backslash-newline 으로 이은 줄을 shell 처럼 읽어서 훅이 이은 명령도 묻고 거절해요"
status: approved
revision: 1
created: 2026-12-01
approval: {by: leader, at: 2026-12-01, basis: "user pick relayed by the leader in card note 11889 (2026-12-01T05:08:09Z): Q1 (a) fix the one command reader, Q2 (a) the same answer as on one line, and 'approve at this digest' for revision 1 as committed in 182fd4c02b; quoted into this file by the lane that holds the card", digest: "sha256:2e7be0302cabbc5a0f7aeb3cc5cd39dc924d12b194ba396a4e3633187fd1e7b9"}
---

# backslash-newline 으로 이은 줄을 shell 처럼 읽어서 훅이 이은 명령도 묻고 거절해요

## Intent

shell 은 작은따옴표 밖의 backslash-newline 을 지우고 두 줄을 이어서 읽어요. NeXT `6aef34d8a5` 의 명령 읽기(`src/claim_verify.rs` 의 `shell_segments`)는 backslash 만 지우고 개행을 단어에 남겨요. 그래서 이은 줄의 단어가 `--force`, `main`, `/` 로 읽히지 않고, `tool-preflight` 가 한 줄로 쓴 명령에는 하는 거절이나 질문을 빠뜨려요. force push 만이 아니라 보호 브랜치의 force push 거절과 `rm -rf /` 거절도 확인 모드에서 빠져요. 에이전트가 긴 명령을 여러 줄로 쓰는 것은 흔한 모양이에요. 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

실행해서 본 줄과 답은 `## Result` 에 있어요.

## Docs

- 훅은 backslash-newline 으로 이은 명령을 한 줄로 쓴 명령처럼 읽어요.
- 작은따옴표 안의 backslash-newline 과 `\\` 뒤의 개행은 shell 처럼 그대로 읽어요.
- 예: `git push --force \` 다음 줄 `origin main` 은 `git push --force origin main` 과 같은 거절을 받아요.
- 속하는 개념: tool-preflight 의 명령 읽기.

## Non-goals

- 명령 읽기의 다른 규칙(큰따옴표 안의 다른 backslash, here-document, `$'…'`, 확장)의 변경.
- 경계 판정 파서(`src/hook_bash_boundary.rs`)의 변경. 그 파서는 backslash-newline 을 이미 지워요(코드에서 읽음).
- CRLF 의 `\` 다음 CR: shell 에서도 줄이 이어지지 않아요.
- 거절·질문 문장의 변경.

## Requirements

- REQ-1: The command reader shall drop every backslash-newline pair outside single quotes before it splits words · failure: none — a quote left open still runs to the end of the line.
- REQ-2 (REQ-1): When a command is split by a line continuation, the tool-preflight hook shall answer it as it answers the same command on one line · failure: none — the answer is the one the unsplit line already gets.
- REQ-3 (REQ-1): IF a backslash-newline stands inside single quotes or its backslash is itself escaped, THEN the command reader shall read it as before this SPEC · failure: none — nothing new is judged.

## Acceptance

- AC-1 (REQ-1, REQ-2): `--force` 바로 뒤, `:ref`·`+ref` 앞, `push` 앞, 옵션 중간, 큰따옴표 안에서 이은 force push 줄이 확인 모드와 권한 우회에서 한 줄 명령과 같은 답이에요. 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test hook_line_continuation_cli -E 'test(a_force_push_split_by_a_line_continuation_is_answered_like_one_line)'`
- AC-2 (REQ-1, REQ-2): 같은 방식으로 이은, 한 줄이면 거절되는 줄(보호 브랜치 force push, `rm -rf /`)과 질문되는 줄(`reset --hard`, 강제 `clean`)이 같은 답이에요. 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test hook_line_continuation_cli -E 'test(a_refused_or_asked_command_split_by_a_line_continuation_keeps_its_answer)'`
- AC-3 (REQ-3): 작은따옴표 안의 backslash-newline, escape 된 backslash 뒤의 개행, backslash 없는 개행의 답이 그대로예요(고치기 전에도 통과) · verify: `cargo nextest run --locked --offline --test hook_line_continuation_cli -E 'test(a_newline_the_shell_keeps_is_read_as_before)'`
- AC-4 (REQ-3): 훅 가드의 단위 테스트와 명령 읽기를 쓰는 claim 확인의 기존 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --lib --test card -E 'test(hook_guards::) | test(claim_verify_cli::) | test(claim_verify_flags_2838::) | test(claim_link_cli::)'`
- AC-5 (REQ-2, REQ-3): 훅 CLI 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --test hooks_cli --test hook_preflight_bypass_cli --test hook_dispatch_cli`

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

## Risks

- 명령 읽기는 deny 가드, 확인, PR 머지 확인, 커밋 계열 가드, claim 확인이 함께 써요. 모두 이은 줄을 한 줄로 읽게 돼요. 지금 통과하던 이은 명령이 거절이나 질문이 될 수 있어요.
- 지금은 잘못 읽어서 질문되는 줄 가운데, 한 줄로 쓰면 통과하는 명령은 통과하게 돼요(Q2). 예: 로컬 폴더 원격 force push 를 경로 앞에서 이은 줄(코드에서 읽은 것이고 실행하지 않았어요).
- 파서가 원래 읽지 못하는 형태(스크립트 파일, 계산된 명령 낱말 등)는 이 SPEC 이 다루지 않아요.
- 실제 `claude` 세션에서는 확인하지 않아요. 판단 대상 명령은 실행하지 않아요.

## Interview

- Q1: 어디를 고칠까요? 선택지: (기본안 가) 명령 읽기 한 곳(`shell_segments`)을 고쳐서 이 읽기를 쓰는 모든 가드가 shell 처럼 읽어요 / (나) force push 확인과 거절만 고치고 `rm`, `reset --hard` 같은 다른 가드의 빈틈은 남겨요. -> A: (가) 명령 읽기 한 곳을 고쳐요(사용자 답, 카드 노트 11889).
- Q2: 지금 잘못 읽은 덕에 질문되는 줄(한 줄로 쓰면 통과하는 명령)은 어떻게 할까요? 선택지: (기본안 가) 한 줄 명령과 같은 답(통과) — REQ-2 그대로예요 / (나) 지금처럼 질문을 남겨요 — 두 가지 읽기를 모두 판정하는 코드가 필요해서 요구와 설계가 바뀌어요. -> A: (가) 한 줄 명령과 같은 답이에요(사용자 답, 카드 노트 11889).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 고칠 곳은 명령 읽기 한 곳이에요 | 원인이 한 곳이고 shell 의 규칙은 모든 가드에 같아요 | Q1 (나)를 고르면 가드별 처리로 바꿔요 |
| D-2 | 기준은 "한 줄로 쓴 명령과 같은 답" 이에요 | shell 이 실행하는 것이 그 한 줄이에요 | Q2 (나)를 고르면 요구를 바꿔요 |

## Result

구현했어요. `src/claim_verify.rs` 의 `shell_segments` 가 작은따옴표 밖의 backslash-newline 두 글자를 버려요(큰따옴표 안 포함). 단어와 명령이 나뉘는 자리는 그대로이고, 달라지는 것은 단어에 남던 개행과 개행만 있던 단어가 없어지는 것이에요.

### 2026-12-01(UTC), head `b0db187e54`, NeXT `3cfda4f05a` 머지, macOS

- AC-1: met — verify 명령 exit 0, 1 passed
- AC-2: met — verify 명령 exit 0, 1 passed
- AC-3: met — verify 명령 exit 0, 1 passed
- AC-4: met — verify 명령 exit 0, 104 passed
- AC-5: met — verify 명령 exit 0, 134 passed(고치기 전 123, 늘어난 테스트는 머지한 tip 에서 왔어요)
- 고치기 전 실패: 첫 머지(`028de94206`) 뒤 소스를 고치기 전에도 3개 중 2 실패, 1 통과이고 아래 표의 25건 그대로였어요. `moai tdd green` 은 `0277376a04` 에서 기록한 체크를 통과로 적었어요.
- 상태 폴더 가드(`state_dir_tests`, `path_root_direct_sites`): `0277376a04` 에서 9 passed. clippy `--all-targets -D warnings` 는 같은 코드에서 exit 0.
- 가드 뮤턴트(`b0db187e54` 에서 한 곳씩 바꾸고 되돌림):
  - 따옴표 밖의 줄 이음을 버리는 갈래 삭제 → AC-2 테스트 exit 100(AC-1 테스트도 실패)
  - 큰따옴표 안의 개행 거르기 삭제 → AC-1 테스트 exit 100
  - 작은따옴표 안에서도 backslash 와 개행을 버리게 바꿈 → AC-3 테스트 exit 100
- 남긴 것(코드에서 읽음, 실행하지 않음): 명령 읽기는 `#` 주석을 알지 못해서, 주석 줄이 backslash 로 끝나면 다음 줄을 같은 명령의 단어로 읽어요. 바꾸기 전에도 그 개행에서 나누지 않았어요.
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
