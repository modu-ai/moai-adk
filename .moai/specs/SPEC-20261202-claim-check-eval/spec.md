---
id: SPEC-20261202-claim-check-eval
title: "claim 확인이 셸 내장 명령의 인자에 든 커밋과 푸시도 찾아요"
status: approved
revision: 1
created: 2026-12-02
approval: {by: leader, at: 2026-12-02, basis: "user pick relayed by the leader in card note 12191: 'approve' (Q3) with Q1 'one level only' and Q2 'keep it and document the limit, follow-up card', the defaults of the question in card note 12170, for revision 1 as committed in 95fb1d8a8a; the note binds that head and this digest; quoted into this file by the lane that holds the card", digest: "sha256:2523dd316a257ef11bc0c17bffc272b7e3462dbd0c54e9cc6fdfc1a2356cd584"}
---

# claim 확인이 셸 내장 명령의 인자에 든 커밋과 푸시도 찾아요

## Intent

셸의 `eval` 은 인자를 이어 붙여 명령으로 실행해요. claim 확인의 읽기(`src/claim_verify.rs` 의 `runs_git_at`)는 셸의 `-c` 스크립트만 한 단계 열고 `eval` 의 인자는 열지 않아요. 그래서 레인 브랜치에서 `eval "git commit -m x"` 나 `eval "git push"` 를 실행하면 `claim-verify --hook` 과 `tool-preflight` 의 커밋 토큰 확인이 모두 지나가요. 다른 명령 가드가 쓰는 `script_run_by` 는 이미 `eval` 의 인자를 읽어요. 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

## Docs

- claim 확인 훅과 `tool-preflight` 의 커밋 토큰 확인은 `eval` 의 인자를 이어 붙인 글을 스크립트로 읽어요. 맨 앞의 `--` 나 `-` 하나는 옵션 끝 표시로 보고 빼요.
- 예: 레인 브랜치에서 `eval "git commit -m x"` 는 `git commit -m x` 처럼 거절돼요. 메시지에 `Moai-Claim: <번호>#<id>` 가 있으면 감싸지 않은 명령처럼 확인해요.
- `eval "$(ssh-agent -s)"` 같은 준비 명령은 전처럼 지나가요.
- 넓게 읽는 곳: `command eval`, `builtin eval`, `\eval` 처럼 감싼 `eval` 과 `exec eval`, `time eval`, `(eval "…")` 처럼 앞을 감싼 형태, 이름이 `/eval` 로 끝나는 명령도 같은 내장 명령으로 읽어요.
- 안 읽는 것: 두 단계 이상 겹친 스크립트(`sh -c` 안의 `eval`, `eval` 안의 `sh -c` 포함), 변수나 명령 치환의 결과, 스크립트 안의 `git -C` 폴더, `then`·`{`·`!`·`noglob` 뒤의 `eval`.
- 속하는 개념: claim 확인 훅과 `tool-preflight` 의 명령 읽기.

## Non-goals

- 다른 가드(위험 명령, 직접 머지)가 `eval -- <명령>` 을 못 읽는 것(코드에서 읽음, 실행 안 함). 후속 카드로 올려요.
- `script_run_by`, `shell_commands`, `executed_scripts`, `git_target_dir` 의 변경.
- 두 단계 이상 겹친 스크립트, 변수·치환 결과, 스크립트 파일 읽기.
- shell 예약어(`then`, `do`, `!`, `{`)나 zsh 의 `noglob`·`nocorrect`·`-` 뒤의 `eval` 읽기.
- 거절 문장의 변경.

## Requirements

- REQ-1: When a Bash command runs `eval`, the claim reading shall judge its arguments, joined with spaces after one leading `--` or `-`, as one script and find a `git commit` or `git push` in it under every line reading · failure: none — a script it cannot read keeps the answer before this SPEC.
- REQ-2 (REQ-1): When that script holds a commit or push, the claim-verify hook shall check it as it checks the same command outside `eval` · failure: none — a check that cannot be made is refused, as before.
- REQ-3 (REQ-1): When a Bash command commits through `eval` on an `issue/<n>` branch of a lane clone with no claim token and no claim record, the tool-preflight hook shall deny the call · failure: none — with the branch's token the call goes on.
- REQ-4 (REQ-1): IF the joined script runs no `git commit` or `git push`, THEN the claim-verify hook and the tool-preflight hook shall answer as before this SPEC · failure: none — nothing new is judged.
- REQ-5 (REQ-2): When reading the `eval` script changes which of commit and push a command is found to run, the claim-verify hook shall also run the check it ran before this SPEC and refuse the call when either check refuses · failure: none — the earlier check is the one the hook already makes.
- REQ-6: While a script stands a second level deep or comes from a variable or a command substitution, the claim reading shall not read it · failure: none — this is the named limit.
- REQ-7: While `git -C` stands only inside a script, the two commit checks shall judge the session folder, as they do for a shell's `-c` script · failure: none — this is the named limit.
- REQ-8: The hooks document and the module comment shall name what the claim reading sees and what it does not see · failure: none — text only.

## Acceptance

아래 `⏎` 는 backslash-newline 이에요. 줄마다의 바꾸기 전과 후의 답은 `## Result` 에 있어요.

- AC-1 (REQ-1): `eval "git commit -m x"`, `eval 'git push origin HEAD'`, `eval git push`, `eval "git" "commit" -m x`, `eval "cd x && git commit -m x"`, `cargo test && eval "git push"`, `eval "$(true); git push"`, `eval -- git push`, `eval -- "git commit -m x"`, `eval - git push`, `command eval git push`, `builtin eval "git push"`, `A=1 eval git commit`, `\eval git push`, `eval "git -c alias.ci=commit ci -m x"`, `eval 'git ⏎push origin feature'`, `eval true # ⏎git push origin feature` 를 커밋·푸시로 찾고, 커밋 줄은 커밋으로도 찾아요. 바꾸기 전에는 실패해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(claim_verify_cli::commit_or_push_is_read_in_joined_builtin_arguments)'`
- AC-2 (REQ-4): `eval "$(ssh-agent -s)"`, `eval $(ssh-agent -s)`, `eval "$(direnv export zsh)"`, `eval "$(/opt/homebrew/bin/brew shellenv)"`, `eval "export HEAD_SHA=$(git rev-parse HEAD)"`, `eval "$(git config --get alias.ci)"`, `eval 'git status'`, `eval "git log --grep push"`, `eval echo git push`, `eval 'echo "git commit"'`, `eval 'msg="git push"'`, `echo eval git push`, `grep -n 'eval git push' notes.md`, `./run.sh --eval 'git push'`, `eval`, `eval --` 는 커밋·푸시가 아니에요. 바꾸기 전과 후 모두 통과해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(claim_verify_cli::ordinary_lines_with_joined_arguments_stay_quiet)'`
- AC-3 (REQ-6): `sh -c 'eval "git push"'`, `eval "sh -c 'git push'"`, `eval 'eval "git push"'`, `eval "$PUSH_CMD"`, `eval -- -- git push` 는 커밋·푸시로 찾지 않아요. 바꾸기 전과 후 모두 통과해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(claim_verify_cli::joined_arguments_are_read_one_script_deep)'`
- AC-4 (REQ-2): 임시 HOME 의 레인 브랜치 저장소에서 `claim-verify --hook` 이 `eval "git commit -m work"` 와 `eval -- git push` 를 exit 2(claim 확인의 uncertain 문구, GitHub 읽기 없음)로 거절하고 `eval "$(ssh-agent -s)"` 는 exit 0 이에요. 바꾸기 전에는 실패해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(claim_verify_cli::hook_binary_refuses_a_tokenless_commit_or_push_in_joined_arguments)'`
- AC-5 (REQ-5): 커밋에 토큰이 없는 브랜치에서 `git push && eval "git commit -m 'x Moai-Claim: 7#100'"` 는 바꾸기 전처럼 exit 2 이고 GitHub 를 읽지 않아요. 바꾸기 전 검사를 함께 하지 않는 코드에서는 실패해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(claim_verify_cli::hook_keeps_the_earlier_refusal_when_a_script_adds_a_commit)'`
- AC-6 (REQ-3): `issue/77-k` 브랜치에서 `tool-preflight` 가 `eval "git commit -m x"` 를 `Moai-Claim: 77#` 을 담아 거절하고, 토큰이 있는 `eval` 커밋, `eval "git push"`, `eval "$(ssh-agent -s)"` 는 통과시켜요. 바꾸기 전에는 실패해요 · verify: `cargo nextest run --locked --offline --test hook_dispatch_cli -E 'test(a_tokenless_commit_in_joined_arguments_is_denied_on_a_lane_branch)'`
- AC-7 (REQ-7): `main` 인 기본 폴더에서 `eval "git -C wt77 commit -m x"` 는 통과하고, 레인 워크트리 `wt77` 에서 `eval "git -C .. commit -m x"` 는 거절돼요(`sh -c` 와 같은 답) · verify: `cargo nextest run --locked --offline --test hook_dispatch_cli -E 'test(the_commit_check_of_a_script_reads_the_session_folder)'`
- AC-8 (REQ-4): 훅 가드의 단위 테스트와 claim 확인의 기존 테스트가 그대로 통과해요 · verify: `cargo nextest run --locked --offline --lib --test card -E 'test(hook_guards::) | test(claim_verify_cli::) | test(claim_verify_flags_2838::) | test(claim_link_cli::) | test(commit_guard_users::)'`
- AC-9 (REQ-4): 훅 CLI 테스트가 그대로 통과해요 · verify: `cargo nextest run --locked --offline --test hooks_cli --test hook_dispatch_cli --test hook_line_continuation_cli --test hook_mode_cli --test hook_preflight_bypass_cli`
- AC-10 (REQ-8): `docs/hooks-generation.md` 와 모듈 주석이 `eval` 을 읽는 것으로, 남은 한계를 위 Docs 대로 적고, 문서 글을 읽는 스캔 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --test shipped_text_never_runs_moai_cli --test cli_text_citations`

## Scope

- write: `.moai/specs/SPEC-20261202-claim-check-eval/`
- write: `src/claim_verify.rs`
- write: `tests/card/claim_verify_cli.rs`
- write: `tests/hook_dispatch_cli.rs`
- write: `docs/hooks-generation.md`
- forbidden: `src/hook_bash_boundary.rs`, 어떤 settings 파일, 실제 원격으로의 push

## Plan

1. 승인 전: 예시 줄의 바꾸기 전·후 답을 버리는 복사본에서 재요(`## Result`).
2. 승인 뒤, SPEC-20261201-force-push-line-continuation 이 랜딩된 통합 tip 을 이 브랜치에 머지해요. `docs/hooks-generation.md` 를 같이 고치는 열린 카드와의 순서는 리더에게 물어요.
3. 새 테스트를 먼저 넣고 실패를 `moai tdd red` 에 기록해요.
4. `runs_git_at` 이 `script_run_by` 로 스크립트를 열게 하고(맨 앞 `--`·`-` 하나 빼기), claim 확인 훅이 찾는 커밋·푸시가 달라지는 줄은 바꾸기 전 검사도 함께 하게 해요. 코드 주석과 문서를 맞춰요.
5. 가드 뮤턴트를 확인하고 `moai check affected --card` 를 돌려요.

## Risks

- 지금까지 지나가던 `eval` 의 커밋·푸시가 새로 확인돼요. 확인에 필요한 `gh` 설정이 잘못돼 있으면 그 줄이 거절돼요(감싸지 않은 명령과 같아요).
- 더 넓게 읽는 곳: `eval "true # ; git push"` 는 감싸지 않은 형태처럼 푸시로 읽을 수 있어요. 이름이 `/eval` 로 끝나는 프로그램은 `eval` 로 읽어요.
- bash 3.2 매뉴얼은 `eval` 의 `--` 처리를 직접 적지 않아요(미확인). `--` 를 빼는 것은 찾는 범위를 넓히기만 해요.
- 다른 가드의 `eval -- <명령>` 빈틈은 이 SPEC 뒤에도 남아요.
- 실제 `claude` 세션, Linux, Windows 에서는 확인하지 않아요. 판단 대상 명령은 실행하지 않아요.

## Interview

- Q1: `sh -c` 와 `eval` 을 겹쳐 쓴 명령(`sh -c 'eval "git push"'`, `eval "sh -c 'git push'"`)도 확인할까요? 선택지: (기본안 가) 한 겹만 읽어요 — 다른 가드와 지금 문서의 한계와 같고, 겹친 형태는 계속 지나가요 / (나) 두 겹까지 읽어요 — 겹친 형태도 막지만 코드와 테스트가 늘고 다른 가드와 읽는 깊이가 달라져요. → A: (가) 한 겹만 읽어요(사용자 답, 카드 노트 12191).
- Q2: `eval` 이나 `sh -c` 안에서 `git -C <다른 폴더>` 로 커밋하면, 확인은 그 폴더가 아니라 세션이 있는 폴더를 봐요. 선택지: (기본안 가) 이번에는 그대로 두고 문서에 한계로 적어 후속 카드로 올려요 — 다른 폴더를 겨냥한 감싼 커밋은 지나갈 수 있어요 / (나) 이번에 스크립트 안의 폴더도 읽게 해요 — `sh -c` 의 답도 함께 바뀌고 요구·테스트가 늘어요. → A: (가) 이번에는 그대로 두고 한계로 적고 후속 카드로 올려요(사용자 답, 카드 노트 12191).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `eval` 읽기는 claim 읽기(`runs_git_at`)에만 넣어요 | 카드의 범위가 claim 확인이에요. `script_run_by` 를 바꾸면 위험 명령·머지 가드의 답도 바뀌어요 | `--` 빼기를 `script_run_by` 로 옮겨요 |
| D-2 | 찾는 커밋·푸시가 달라지는 줄은 바꾸기 전 검사도 함께 해요 | 게이트는 약하게 만들지 않아요. 새 읽기만 쓰면 push 앞의 브랜치 기록 확인이 명령 속 토큰 확인으로 바뀌는 줄이 있어요 | REQ-5 와 AC-5 를 빼면 감싸지 않은 명령과 같은 답이에요 |
| D-3 | `/eval` 로 끝나는 이름도 `eval` 로 읽어요 | 다른 가드와 같은 이름 읽기예요 | 맨 낱말만 읽게 해요 |

## Result

### 승인 전 실측, 2026-12-02(UTC), NeXT `8e76d66db5` 머지(레인 head `920467e07a`), macOS, 버리는 복사본(target/samuel/probe)

AC 예시 줄마다의 바꾸기 전·후 답이에요. 전은 머지된 tip 의 코드(그대로), 후는 이 SPEC 의 설계(D-1·D-2·D-3)를 복사본에만 덧댄 코드예요. 재는 `tests/zz_probe.rs` 로 ROW 줄은 `is_commit_or_push`·`is_commit`, HOOK 줄은 `claim-verify --hook`, PRE 줄은 `hook-dispatch` 의 tool-preflight, DIR 줄은 두 입구에서 봤어요. gh 는 호출을 기록하는 대역이고 저장소는 임시 HOME 의 `issue/` 브랜치 클론이에요. 로그: target/samuel/probe-old2.log(전), probe-full.log(후), probe-full-tests.log(후의 기존 테스트).

- AC-1(17 줄): 전 전부 아니오 → 후 전부 예. 커밋 줄 여섯은 커밋으로도 찾아요. 줄 잇기 두 행(`eval 'git ⏎push origin feature'`, `eval true # ⏎git push origin feature`)은 줄 잇기 수리 뒤의 읽기에서도 후에 예요.
- AC-2(15 줄): 전·후 모두 아니오.
- AC-3(5 줄): 전·후 모두 아니오(한 겹 한계 유지).
- 측정 AC-4: `claim-verify --hook` 이 `eval "git commit -m work"`, `eval -- git push`, `eval "git push"` 를 전에는 exit 0(gh 호출 없음)으로 지나가고, 후에는 exit 2(gh 호출 없음)로 거절해요. `eval "$(ssh-agent -s)"` 은 전·후 exit 0 이에요.
- 측정 AC-5: `git push && eval "git commit -m 'x Moai-Claim: 7#100'"` 을 전은 exit 2(gh 호출 없음), 후도 exit 2(gh 호출 없음)로 거절해요. D-2 를 넣지 않은 코드(노트 12168 이 남긴 probe-simple.log)는 exit 0 + gh 호출이라, 이 줄이 D-2 의 근거예요.
- 측정 AC-6: tool-preflight 가 `issue/77-k` 에서 `eval "git commit -m x"` 를 전에는 조용히 통과, 후에는 `Moai-Claim: 77#` 을 담아 거절해요. 토큰이 있는 감싼 커밋, `eval "git push"`, `eval "$(ssh-agent -s)"` 는 후에도 통과해요.
- 측정 AC-7: 기본 폴더(`main`)에서 `eval "git -C wt77 commit -m x"` 는 전·후 모두 통과, 레인 워크트리 `wt77` 에서 `eval "git -C .. commit -m x"` 는 전에는 통과, 후에는 거절이고 `sh -c 'git -C .. commit -m x'` 와 같은 답이에요.
- 토큰 여섯 줄(AC 줄에는 없어요, 노트 12168 의 남은 측정): 감싼 토큰 커밋 `eval "git commit -m 'work Moai-Claim: 7#100'"` 은 전에 exit 0 + gh 호출 없음(무검증 통과), 후에 exit 0 + gh 호출 한 번(검증 통과). 감싸지 않은 토큰 커밋을 곁들인 두 줄(`git push && git commit …`, `eval "git push" && git commit …`)은 전·후 모두 exit 0 + gh 호출. 푸시가 앞선 두 줄(`git push && eval …`, `eval … && git push`)은 전·후 모두 exit 2(푸시의 예전 거절이 유지돼요).
- 넓게 읽는 곳(EXTRA): `exec eval`, `time eval`, `(eval "…")`, `/usr/local/bin/eval`, `eval "true # ; git push"`, 치환 안의 주석 줄은 후에 예요(전에는 아니오). `noglob`·`nocorrect`·`-`·`if…then`·`{ }`·`!`·`eval -x/-p` 는 전·후 모두 아니오.
- 후의 기존 테스트: hooks_cli 71, hook_dispatch_cli 53, hook_line_continuation_cli 9, hook_mode_cli 5, hook_preflight_bypass_cli 10 passed, exit 0. 기존 테스트 중 새 읽기와 어긋나는 것은 없었어요.
- 아직: 실제 구현과 새 테스트(AC-1..AC-10 의 verify 명령), guard-mutant, `moai check affected --card`. 승인 뒤 구현 단계에서 진행해요.

### AC-10 처리(리더 결정, 카드 노트 13055), 2026-12-06 KST

- AC-10: met, 문서 글을 읽는 스캔 테스트 두 대상(shipped_text_never_runs_moai_cli, cli_text_citations) exit 0 — 공개 트리 문서 대신 모듈 주석 + 스캔 테스트(1cfa947c5b 이후 docs/ 비추적): hooks 문서가 공개 트리에 들어갈 자리가 없어져, 같은 내용(claim 읽기가 보는 것과 안 보는 것)을 `runs_git`·`hook_cli` 모듈 주석에 적었고 스캔 테스트가 통과해요(리더 결정 13055).
