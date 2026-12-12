---
id: SPEC-20261209-card-rescue-wip
title: "A lane that ends keeps its work: a WIP commit after every step, and card rescue for what a gone holder left uncommitted"
status: approved
revision: 3
created: 2026-12-09
approval:
  by: user
  at: 2026-12-09
  basis: "사용자 선택(리더 채팅), 결정 로그 129행, 카드 노트 13741: 기본값대로 승인(Q1~Q7), head f9fce1c181cc6912f3a73d9fa10c5f9b705e40b2"
  digest: "sha256:bd78a214fac7b7087183bbc9356359828a7993356454666a2d573c7fdd1eeed6"
---

# A lane that ends keeps its work: a WIP commit after every step, and card rescue for what a gone holder left uncommitted

## Intent

레인 세션이 끝나면 그 카드의 커밋 안 된 변경과 원격에 없는 커밋이 다음 보유자에게 넘어가지 않아서, 사람이 손으로 WIP 커밋을 하거나 임대가 끝나기를 기다려요. 오늘(2026-12-09) 두 번 그랬어요.

- 첫째 사례: 세션이 끝난 레인의 워크트리에 커밋 안 된 변경이 있어서 `card reclaim`이 `worktree dirty`로 거절했고, 사람이 직접 WIP 커밋(`9949b263b4`)을 한 뒤에야 이어받았어요. 임대는 이미 끝나 있었어요.
- 둘째 사례: 원격에 없는 커밋 때문에 임대가 끝날 때까지 이어받을 수 없었어요. 레인은 푸시하지 않으니 원격에 없는 커밋은 열린 카드의 평소 상태예요.

원인은 둘이에요. 하나는 레인이 일을 커밋으로 남기는 리듬이 없다는 거예요(스킬 글은 READY 전에만 "커밋하세요"라고 말해요). 다른 하나는 이어받는 길의 게이트가 커밋 안 된 변경을 어떤 증거가 있어도 거절하고, 임대가 살아 있을 때는 원격에 없는 커밋도 거절한다는 거예요(`SPEC-20261124-reclaim-keeps-worktree` REQ-5, REQ-6).

이 SPEC은 세 가지를 해요. (1) `/moai agent` 흐름이 단계마다 WIP 커밋을 남겨요. (2) 세션 종료 근거가 있을 때 리더가 `card rescue`로 커밋 안 된 변경을 카드 브랜치에 한 커밋으로 보존하고, 이어서 지금의 `reclaim`(임대 종료) 또는 `release --by leader`(근거가 있는 살아 있는 임대)로 넘겨요. (3) 종료 근거가 있으면 원격에 없는 커밋은 임대가 살아 있어도 `kept_commits`로 넘겨받아요. 지우거나 옮기거나 되돌리는 것은 없어요.

읽는 사람: 레인 세션, 리더, 이 변경의 리뷰어.

## Docs

레인 흐름과 리더 흐름의 글이 바뀌어요. 새 명령 하나가 생겨요.

- 레인: 일의 한 단계(테스트를 썼다, 한 조각이 통과했다, 문서 한 곳을 마쳤다)가 끝날 때마다, 그리고 검사를 돌리거나 기다리거나 막혔다고 쓰기 전에, 정확한 경로로 `wip(<SPEC id>): <단계>` 커밋을 남겨요. READY의 head는 그 커밋들을 담아요.
- 리더: 보유자가 끝났고 커밋 안 된 변경이 남았으면 `moai card rescue <카드> --generation 3 --by leader --reason "session ended, user told"` 한 번이면 그 변경이 카드 브랜치의 WIP 커밋 하나가 돼요. 그 뒤에 지금 쓰던 `card reclaim`이나 `card release --by leader`를 그대로 써요.
- 개념: 이어받기의 게이트는 "무엇을 잃을 수 있나"를 봐요. 커밋은 같은 워크트리와 브랜치에서 새 보유자에게 남고, 커밋 안 된 변경은 `card rescue`가 먼저 커밋으로 바꿔야 해요.

## Non-goals

- 원격으로 푸시하는 일: 레인은 푸시하지 않고, WIP 커밋도 로컬에 남아요.
- 랜딩할 때 WIP 커밋을 하나로 합치는 일(squash): 랜딩 코드는 바뀌지 않아요(Q6).
- WIP 리듬을 훅으로 강제하는 일: 이 SPEC은 스킬 글만 바꿔요.
- 파일을 지우거나 옮기거나 `reset`, `stash`, `clean`, `checkout` 하는 일. 어디서도 없어요.
- 세 번의 reclaim 한도, 자기 reclaim의 갱신, generation 규칙, `card take`와 `card adopt`의 게이트.
- 보유자가 끝났다는 증거의 종류를 늘리는 일: 증거는 지금의 임대 종료, 런처 종료, 기록된 호스트 프로세스 종료 셋이에요("세션 목록에 없음"은 추측이라 증거가 아니에요).
- 훅 파일 `src/hook_bash_boundary.rs`: 이 SPEC은 바꾸지 않아요. 바꿔야 하는 일이 생기면 그 파일을 바꾸는 선행 훅 카드가 랜딩된 뒤의 순서로 따로 해요(리더 지시 2026-12-09).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the leader runs `card rescue <card> --generation <g> --by leader --reason <text>` for a `held` reservation of another session whose recorded worktree exists on the reserved branch and holds uncommitted changes, the command shall commit those changes to the reserved branch in that worktree as one commit.
- REQ-2 (REQ-1): IF the holder's session end is not shown, that is the lease has not ended and an early proof of `card release --by leader` other than a clean worktree is missing or unreadable, THEN the command shall refuse with `lease_live`, name the first missing proof and write nothing.
- REQ-3 (REQ-1): IF the worktree is not on the reserved branch, a merge, rebase, cherry-pick or revert is in progress, a path is unmerged, or a process has the worktree as its working folder, THEN the command shall refuse, name that cause, change no file and write nothing to the ledger.
- REQ-4 (REQ-1): IF the caller is not the confirmed leader session, THEN the command shall refuse with `not_leader` and write nothing.
- REQ-5: The commit shall hold every changed tracked file, a deleted one as deleted, and every untracked file that git does not ignore except the tool cache entries `card reclaim` already leaves out, and nothing else.
- REQ-6: The command shall remove no file from the disk.
- REQ-16: The command shall run no reset, stash, clean or checkout.
- REQ-7 (REQ-1): IF an added path has a secret-shaped name or an added line carries a secret-shaped value, THEN the command shall refuse before it commits, name the path and the kind, and leave the worktree and the ledger as they were.
- REQ-8: The commit subject shall name the SPEC the card links (else the SPEC the branch names) as `wip(<SPEC id>): rescued unfinished work of session <8 hex>`.
- REQ-17: The commit message shall end with the `Moai-Spec`, `Moai-Session` and `Moai-Verified: none` trailers, so that the commit trailer check passes without `--no-verify`.
- REQ-9: When the command commits, it shall write one `card.rescue` event that names the holder, the generation, the reason, the commit id and the counts of files and paths. · failure: none — the commit and the event are one ledger step; a refusal before it writes neither.
- REQ-18: When the command commits, it shall answer with the same commit id and counts and the one command that undoes the commit. · failure: none — the answer only reads what REQ-9 wrote.
- REQ-10: When the worktree holds no uncommitted change, the command shall answer `nothing_to_rescue`, exit 0 and write nothing. · failure: none — nothing is lost, and the next step is the reclaim the leader already knew.
- REQ-11: When `card reclaim` or `card release --by leader` meets a held reservation whose lease has not ended and whose holder's session end is proven by the launcher proof or by the recorded host process, the command shall keep the commits that are on no remote-tracking ref in the same worktree and name them as `kept_commits`, as it does after the lease ended.
- REQ-12 (REQ-11): IF the worktree holds an uncommitted change, THEN `card reclaim` shall refuse as it does today, with the same leading text, and name `card rescue` in the refusal.
- REQ-13 (REQ-11): IF a proof is missing, the lease is live and the end is not proven, THEN `card reclaim` shall refuse a worktree that holds unpushed commits with the refusal text it has today.
- REQ-14: The `agent` workflow shall tell a lane to commit what exists after every finished step and before it starts a check, waits or writes a `LANE-BLOCKED` note, by explicit pathspec, as `wip(<SPEC id>): <step>`.
- REQ-15: The `leader` workflow shall name `card rescue` for a holder that ended with uncommitted work, in the row for a card held by a session that is gone.

## Acceptance

- AC-1 (REQ-1, REQ-5, REQ-6, REQ-8, REQ-9, REQ-16, REQ-17, REQ-18): in a temporary ledger whose card is held by a holder whose lease has ended and whose worktree has a changed tracked file, a deleted tracked file, an untracked file, an ignored file and a tool cache file, `card rescue` makes one commit on the reserved branch that holds the first three and not the last two, removes no file from the disk, leaves `git stash list` empty, carries the three trailers, passes the commit trailer check, and writes one `card.rescue` event with the commit id · verify: `cargo test --locked --offline --test card card_rescue_cli::`
- AC-2 (REQ-1, REQ-2): with a live lease, a holder whose launcher exited and no process in the worktree is rescued, and a holder whose launcher is alive, one whose worktree is gone from the reservation, and one whose registry or ledger cannot be read are each refused with `lease_live` naming the first missing proof, with the worktree and the ledger as they were · verify: `cargo test --locked --offline --test card card_rescue_cli::`
- AC-3 (REQ-3, REQ-4): a worktree on another branch, one with a merge in progress, one with an unmerged path, one with a process working in it, and a call by a session that is not the leader are each refused with the cause named, a worktree and a ledger as they were · verify: `cargo test --locked --offline --test card card_rescue_cli::`
- AC-4 (REQ-7): an untracked file named like a key file and an added line shaped like a secret value are each refused before the commit, the path and the kind are named, and `git status` is as it was · verify: `cargo test --locked --offline --test card card_rescue_cli::`
- AC-5 (REQ-10): a worktree with no uncommitted change answers `nothing_to_rescue` with exit 0 and no event · verify: `cargo test --locked --offline --test card card_rescue_cli::`
- AC-6 (REQ-11): a held reservation with a live lease, a proof of a gone holder (launcher exited, and separately a recorded host process exited) and a worktree that holds two unpushed commits and no uncommitted change is taken over by `card reclaim` and released by `card release --by leader`, the worktree and the branch are the same, and `kept_commits` counts two with the ids newest first · verify: `cargo test --locked --offline --test card card_reclaim_early_cli:: -- card_leader_release_cli::`
- AC-7 (REQ-12, REQ-13): the same worktree with one uncommitted change is refused by `card reclaim` with the old leading text and a refusal that names `card rescue`, and with the proof missing the one unpushed commit is refused with the old text; after `card rescue` the same reclaim succeeds and keeps the rescue commit among the `kept_commits` · verify: `cargo test --locked --offline --test card card_reclaim_early_cli:: -- card_reclaim_cli:: card_rescue_cli::`
- AC-8 (REQ-14, REQ-15): the `agent` workflow carries the WIP commit rule with its needles (after every finished step, before a check, a wait or a `LANE-BLOCKED` note, explicit pathspec, the `wip(` form) and the `leader` workflow names `card rescue` in the gone-holder row, and neither text carries a card number · verify: `cargo test --locked --offline --test card card_rescue_skill_text::`
- AC-9 (REQ-1): the help of `card rescue` starts with `Writes the ledger.`, says what the commit holds and what it never does, and ends with one example that runs in a temporary project · verify: `cargo test --locked --offline --bin moai every_command_has_examples`

## Scope

- write: `src/card/rescue.rs` (new)
- write: `src/card/dispatch.rs`
- write: `src/card/early_reclaim.rs`
- write: `src/card/mod.rs`
- write: `src/ledger/reservation.rs`
- write: `src/ops/card.rs`
- write: `src/help.rs`
- write: `skills/moai/workflows/agent.md`
- write: `skills/moai/workflows/leader.md`
- write: `tests/card/card_rescue_cli.rs` (new)
- write: `tests/card/card_reclaim_early_cli.rs`
- write: `tests/card/card_leader_release_cli.rs`
- write: `tests/card/card_reclaim_cli.rs`
- write: `tests/card/main.rs`
- write: `tests/card/card_rescue_skill_text.rs` (new)
- write by line lease: `skills/moai/references/source-manifest.json`, `tools/repo_scans.json`
- read-only: `src/ledger/` (the rest), `src/lane_registry.rs`, `src/trailers.rs`, `src/agents_local_merge.rs` (the secret screens)
- forbidden: `src/hook_bash_boundary.rs` and every other `src/hook*` file (a change there waits for the landing of the hook cards), `.claude/`

## Plan

1. 읽기: `worktree_proofs`(early_reclaim.rs), `takeover_gates`와 `read_worktree`(dispatch.rs), `reclaim_recording`(ledger/reservation.rs), 리더 확인(`not_leader`의 출처), 비밀 값 검사의 두 함수(이름과 줄), `trailers` 만들기, `card.reclaim`을 읽는 곳(timeline, export)이 새 이벤트 종류 `card.rescue`를 모르는 이벤트로 거절하지 않는지.
2. 테스트 먼저: `card_rescue_cli`(AC-1~AC-5), `card_reclaim_early_cli`와 `card_leader_release_cli`의 새 판(AC-6, AC-7), `card_rescue_skill_text`(AC-8). 소스를 바꾸기 전에 돌려서 실패하는 것을 확인해요. 옛 거절을 못박은 테스트(`card_reclaim_early_cli.rs`의 `refused_without_the_worktree_proof`와 그 근처의 "N unpushed" 단언들)는 결정 D-5대로 "근거 없음 → 거절, 근거 있음 → kept"로 쪼개요. 약화가 아니라 결정의 반영이고, 근거가 없을 때의 거절은 그대로 남아요.
3. `card rescue`: `src/card/rescue.rs`. 근거는 `assess_with`를 재사용하되 "깨끗한 워크트리" 조건만 뺀 판을 써요. 한 번의 `git add` 경로 목록(추적된 변경 + 무시되지 않는 새 파일 − 도구 캐시)과 `git commit -F`를 그 워크트리에서 실행해요. 커밋 훅은 건너뛰지 않아요.
4. 이어받기 게이트: 임대가 살아 있고 근거가 증명되면 `takeover_gates`와 `worktree_proofs`가 `takeover_worktree_gate`(커밋 안 된 변경은 거절, 원격에 없는 커밋은 kept)를 써요. 기록된 호스트 프로세스 종료 근거의 제자리 인계(커밋 안 된 변경까지)는 지금처럼 `release --by leader`에 남아요.
5. 글: `agent.md`의 리듬 문단, `leader.md`의 "세션이 끝난 보유자" 행. `help.rs`의 도움말과 예시.
6. 위험 경로 실측(throwaway): 추적 변경, 삭제된 추적 파일, 새 파일, 무시된 파일, 비밀 이름 파일, 심볼릭 링크, 병합 중인 워크트리, 프로세스가 있는 워크트리, 한 줄에 여러 명령을 쓴 호출을 그 순서로 돌리고 `rm`·`reset`이 없었음을 확인해요.
7. 가드 뮤턴트(tier 2): 새 가드 테스트마다 한 줄씩(근거 확인, 브랜치 확인, 진행 중인 병합 확인, 프로세스 확인, 비밀 검사, 무시 파일 제외, 임대 살아 있을 때의 kept 경로 켜기·끄기).
8. 공유 파일은 `card line-lease`로, 카드 체크는 `check affected --card`로, 스킬 사본은 리더가 맞춰요.

## Risks

- 레인의 워크트리에 다른 사람의 커밋을 만드는 일이라 잘못되면 되돌릴 수 없어요. 그래서 근거(끝났다는 증거와 프로세스 없음), 브랜치 일치, 진행 중인 병합 거절, 비밀 검사를 모두 통과해야만 커밋하고, 커밋은 하나라서 `git reset`이 아니라 사람이 되돌릴 수 있어요(되돌리는 한 줄을 답에 적어요).
- 임대가 살아 있을 때 원격에 없는 커밋을 넘기는 것은 `SPEC-20261124-reclaim-keeps-worktree`의 REQ-5, REQ-6을 근거가 있을 때에 한해 바꾸는 일이에요. 근거가 틀리면(살아 있는 세션을 끝났다고 읽으면) 두 보유자가 같은 브랜치에 쓸 수 있어요. 완화: 근거 셋(런처 종료, 호스트 프로세스 종료, 프로세스 없음)은 그대로 모두 필요하고, generation 펜스가 이전 보유자의 쓰기를 거절해요.
- 비밀 검사가 거짓 양성을 내면 구조가 거절돼요. 거절이 안전한 쪽이고, 리더는 그 파일을 사람이 처리한 뒤 다시 돌려요.
- WIP 커밋이 늘어 히스토리가 길어져요(Q6). 레인이 커밋마다 훅(트레일러 검사)을 거치므로 단계마다 몇 초가 들어요.
- 이 SPEC은 `src/ledger/reservation.rs`를 건드려요. 같은 파일을 쓰는 다른 카드가 있으면 먼저 랜딩한 쪽 위로 한 번 합쳐요.

## Interview

각 항목은 기본값을 붙여서 사용자에게 물어요. 기본값으로 승인하면 아래 D-표의 결정이 돼요.

- Q1: 누가 `card rescue`를 부르나? -> A: 기본값 = 확인된 리더 세션만(`release --by leader`와 같음). 대안: 자기 카드를 이어받는 레인도.
- Q2: 임대가 살아 있을 때의 근거는? -> A: 기본값 = `release --by leader`의 이른 증거들(런처 종료 또는 기록된 호스트 프로세스 종료, 프로세스 없음, 예약된 브랜치)에서 "깨끗한 워크트리"만 뺀 것. 대안: 임대 종료 뒤에만.
- Q3: 커밋에 무엇을 담나? -> A: 기본값 = 추적된 변경(삭제 포함)과 git이 무시하지 않는 새 파일, 도구 캐시 제외. 대안: 추적된 변경만(새 파일은 남겨 둠, 그러면 reclaim은 계속 거절돼요).
- Q4: 비밀 같은 이름이나 값이 있으면? -> A: 기본값 = 구조 전체를 거절하고 이름과 종류를 알려 줘요. 대안: 그 파일만 빼고 알림.
- Q5: 임대가 살아 있고 런처 종료 근거만 있을 때도 원격에 없는 커밋을 kept로 넘기나? -> A: 기본값 = 넘겨요(`reclaim`과 `release` 모두). 대안: 기록된 호스트 프로세스 종료 근거일 때만(지금 `release`가 하는 것).
- Q6: 랜딩 때 WIP 커밋을 하나로 합치나? -> A: 기본값 = 합치지 않아요(랜딩 코드는 그대로). 대안: 랜딩이 squash.
- Q7: rescue와 reclaim을 한 명령으로 묶나? -> A: 기본값 = 두 명령(리더가 중간 상태를 읽을 수 있어요). 대안: `card reclaim --rescue`.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `card rescue`는 새 명령이고 이어받는 명령(`reclaim`, `release`, `take`, `adopt`)의 게이트를 풀지 않고 커밋 안 된 변경을 먼저 커밋으로 바꿔요 | 리더의 요구 2, 지우는 것 없음 | 명령을 쓰지 않으면 지금 그대로 |
| D-2 | rescue 커밋은 한 개이고 카드 브랜치에 남아요. 푸시하지 않아요 | 레인은 푸시하지 않아요 | `git revert` 한 줄(답에 적어요) |
| D-3 | 종료 근거는 지금의 셋만 써요(임대 종료, 런처 종료, 기록된 호스트 프로세스 종료) | `SPEC-20261206-lane-restart-takeover` D-4: 추측은 증거가 아니에요 | 없음 |
| D-4 | WIP 리듬은 스킬 글로만 정해요 | 훅 강제는 이번 목표 밖(Non-goals) | 글 한 문단을 지워요 |
| D-5 | 근거가 있을 때 임대가 살아 있어도 원격에 없는 커밋은 kept로 넘겨요. 근거가 없으면 거절은 그대로예요 | 리더의 요구 3, 사용자 지시의 근본 대책 | `takeover_gates`의 한 분기를 되돌려요 |

## Result

구현 에이전트가 2026-12-09에 채웠어요. 감사가 다시 확인해요. 상태는 `approved` 그대로예요. 개정은 둘이었고 둘 다
승인 digest(`sha256:bd78a214fa…`)가 그대로예요: rev 2는 AC-8의 verify 경로(카드 영역의 새 테스트는 `tests/card/`
모듈이에요), rev 3은 AC-6·AC-7 verify의 필터 형태(`cargo test`는 `--` 앞에 필터 하나만 받아요)를 고쳤어요.

기준 `db5aae1e64` 위 구현 커밋들, 마지막 검증 대상 head는 `93afec3ac6`예요. `check affected --card`는
`result=PASS`(diff_check, fmt, ledger, clippy, windows_clippy, test 모두 exit 0, `selection=card`,
`rerun_of` 앞 실행의 재사용 포함)이고 영수증은 `target/check-affected-93afec3ac61f/summary.txt`예요. 앞선 다섯 번의
카드 체크는 새 파일이 저장소 규칙에 걸려 FAIL이었고(상태 폴더 글자, git 가드 없는 spawn, 허용되지 않은 테스트 이메일,
`leader.md` 바이트 한도, 카드 동작 목록의 `rescue`) 하나씩 고쳤어요.

- AC-1: met — `ac1_the_leader_commits_the_uncommitted_work_as_one_commit` OK(한 커밋, 디스크의 모든 파일 유지, stash 비어 있음)
- AC-2: met — `ac2_a_live_lease_needs_the_proof_that_the_holder_is_gone` OK(라이브 임대는 증거가 있어야 해요)
- AC-3: met — `ac3_a_worktree_in_an_unsafe_state_or_a_caller_that_is_no_leader_is_refused` OK(안전하지 않은 상태와 리더 아님 거절)
- AC-4: met — `ac4_a_secret_shaped_name_or_value_is_refused_before_the_commit`와 크기 한도·바이너리·`++` 줄 테스트 OK(비밀 이름·값 거절)
- AC-5: met — `ac5_a_clean_worktree_has_nothing_to_rescue` OK(깨끗하면 할 일 없음)
- AC-6: met — `card_reclaim_early_cli`, `card_leader_release_cli`의 새 판 OK(런처 증거에 커밋 안 된 변경은 거절하고 `card rescue`를 이름으로 부르고, 커밋은 `kept_commits`로 제자리에 넘어가요)
- AC-7: met — `ac7_rescue_then_reclaim_hands_the_work_over`와 증거 없는 거절 유지 테스트
- AC-8: met — `card_rescue_skill_text` 3개 OK
- AC-9: met — `every_command_has_examples` 1개 OK

가드 뮤턴트(코드 하나를 빼고 `card_rescue_cli`를 돌려요, 모두 테스트가 잡았어요):

- guard-mutant: ac3_a_worktree_in_an_unsafe_state_or_a_caller_that_is_no_leader_is_refused | `confirm_leader` 거절을 삼킴 | exit 101
- guard-mutant: ac2_a_live_lease_needs_the_proof_that_the_holder_is_gone | 라이브 임대의 증거 요구를 `if true`로 | exit 101
- guard-mutant: ac3_a_worktree_in_an_unsafe_state_or_a_caller_that_is_no_leader_is_refused | `on_reserved_branch` 검사 | exit 101
- guard-mutant: ac3_a_worktree_in_an_unsafe_state_or_a_caller_that_is_no_leader_is_refused | `in_progress_state` 검사 | exit 101
- guard-mutant: ac3_a_worktree_in_an_unsafe_state_or_a_caller_that_is_no_leader_is_refused | `processes_in` 검사 | exit 101
- guard-mutant: ac4_a_secret_shaped_name_or_value_is_refused_before_the_commit, a_credential_past_the_cap_or_in_a_binary_file_is_refused | `screen` 호출 | exit 101
- guard-mutant: a_credential_on_an_added_line_that_starts_with_plus_signs_is_refused | `added_text`를 옛 필터(`+++` 줄을 모두 건너뜀)로 되돌림 | exit 101

위험 경로: 임시 HOME·임시 저장소·bare origin에서 실제 `moai` 바이너리로 돌려요. 변경·삭제·새 파일은 한 커밋으로
남고 디스크의 파일은 하나도 사라지지 않으며(stash도 비어 있어요), 무시된 파일과 도구 캐시는 커밋에 들지 않아요.
링크는 링크로만 커밋되고 가리키는 파일은 읽지도 바꾸지도 않아요. 비밀 값은 이름만 말하고 값은 말하지 않아요.
`rm`, `reset`, `stash`를 쓰는 곳은 없어요.

보안 리뷰 지적 하나를 고쳤어요: 비밀 검사가 큰 파일을 앞부분만 읽던 것을 크기 한도를 넘는 파일은 거절하도록, 추적
파일은 `git diff --text`로 바이너리 변경까지 읽도록 바꿨어요. 리뷰 지적을 하나 더 고쳤어요: 비밀 검사가 `+++`으로
시작하는 추가 줄을 파일 헤더로 오인해 건너뛰던 틈을, 첫 `@@` 앞의 헤더만 건너뛰고 그 뒤 모든 `+` 줄을 읽도록
막았어요. 단위 테스트와 통합 테스트를 더했고(`card_rescue_cli`는 이제 11개), 되돌린 옛 필터는 뮤턴트가 exit 101로
잡아요.

남은 것·한계: 압축되거나 암호화된 바이너리 안의 값은 원리상 찾지 못해요. 훅 파일(`src/hook*`)은 SPEC의 금지
목록이라 건드리지 않았고 필요하지도 않았어요. 전체 `cargo test`와 Windows·Linux 실행은 하지 않았어요(clippy의
Windows 대상만 통과). `leader.md`의 gone-holder 행은 바이트 한도(10880) 안에 들게 줄여서 거절 사유 전체는
`moai card rescue --help`에 있어요. 사용자 사본(`~/.claude/skills/moai/`) 동기화는 랜딩 때 리더 몫이에요.
