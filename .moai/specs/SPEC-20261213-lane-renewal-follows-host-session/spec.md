---
id: SPEC-20261213-lane-renewal-follows-host-session
title: "같은 instance 갱신이 레인의 현재 호스트 세션 id를 따라가요"
status: approved
revision: 1
created: 2026-12-13
approval:
  by: user
  at: 2026-12-13
  basis: "리더 결정 노트 15034와 결정 로그 312(2026-12-13 21:05 KST): 사용자가 리더 창의 선택 질문에서 \"증명 있을 때만 바꿈 (Recommended)\"을 골랐어요. D-1은 추천안이고 D-2~D-4는 기본값이에요. 승인 대상 digest는 리더가 head d89ebb5c94abab88ee72cae43d0d08386b0c9874에서 moai spec show로 직접 읽은 approval_digest예요."
  digest: "sha256:3e28844306d7c1b0fd637fb4a1a7b90a4279615d8732c6e61cb3d0de480ec692"
---

# 같은 instance 갱신이 레인의 현재 호스트 세션 id를 따라가요

## Interview

- Q1: 무엇이 어긋나요? → A: 레지스트리 항목 agent-peter의 `session`은 e149d9d5-…(처음 등록한 id)인데 `moai session-current`와 `card take`는 64390af8-…을 써요. 카드의 보유자는 64390af8인데 레지스트리는 그 id를 가진 항목이 없다고 봐요.
- Q2: 값을 고르는 출처가 세 군데로 갈라져 있어요? → A: 아니에요. 등록(`own_session_id`), `session-current`, `card take`(`session_holder`)는 모두 `session_current::resolve`로 환경 변수 `CLAUDE_CODE_SESSION_ID`를 읽어요. 첫 등록에서는 세 값이 같아요.
- Q3: 어디서 어긋나요? → A: `--instance`로 하는 같은 instance 갱신이 항목의 `session`을 처음 등록한 id로 고정해요(`(Some(cur), true) => cur.session.clone()`). 재시작·재개 뒤 환경 변수가 바뀌어도 레지스트리는 따라가지 않아요. 어느 사건에서 id가 바뀌는지는 공식 문서(sessions 페이지)에 적혀 있지 않아서, 이 SPEC은 사건이 아니라 "값이 달라졌을 때"를 다뤄요.
- Q4: 왜 갱신이 무조건 바꾸면 안 돼요? → A: 기존 테스트가 "다른 id로 갱신해도 항목의 session은 그대로"를 고정하고 있어요. instance를 아는 아무 세션이 항목을 가로챌 수 있게 되기 때문이에요. 이미 있는 `--continue`는 같은 worktree 안에 있다는 증명이 있을 때만 이어받게 해요.
- Q5: 읽는 쪽은 괜찮아요? → A: `name_of_session`, `card adopt`, `reserved_by_the_lane`, 보유자 판정 일부는 `previous_sessions`도 읽어요. `liveness_of_session`은 `session` 필드만 보는데, 새 id가 `session`에 들어가면 현재 보유자는 정상으로 판정돼요. 옛 id로 묻는 경우는 `unknown`으로 남겨요.

## Intent

세션 id가 바뀐 뒤에도 레인의 레지스트리 항목이 그 레인이 카드에 쓰는 id와 같게 하세요. 같은 worktree에서 재시작한 레인이 `--instance`로 갱신하면 항목의 `session`이 현재 호스트 id로 바뀌고 옛 id는 `previous_sessions` 맨 앞에 남아요. 증명이 없는 다른 세션의 갱신은 지금처럼 항목을 건드리지 않아요.

## Docs

`moai session-register --instance`로 같은 instance를 갱신할 때, 호출한 세션의 호스트 id가 항목의 `session`과 다르고 `--continue`가 받는 증명(같은 worktree 또는 그 레인이 보유한 카드의 worktree, 리더가 아닌 항목)이 있으면 항목의 `session`을 현재 id로 바꿔 적고 옛 id를 `previous_sessions` 맨 앞에 남겨요. 그 밖의 갱신은 지금과 같아요. `session-register`의 도움말은 바꾸지 않아요(동작이 안전한 쪽으로 넓어질 뿐 명령 모양은 같아요).

## Non-goals

- `--continue`의 증명 규칙, 리더 항목의 갱신 규칙(`check_leader_rules`), 파일 이름 규칙, 임대 시간, 이름 충돌 규칙은 바꾸지 않아요.
- `liveness_of_session`은 바꾸지 않아요. 옛 id의 보유자를 새 id의 생존으로 읽으면 안 죽은 보유자의 카드를 되찾지 못하게 돼요. 카드 이어받기는 `card adopt`가 `previous_sessions`로 해요.
- 다른 세션이 증명 없이 instance만으로 항목의 id를 바꾸는 길은 열지 않아요.
- 환경 변수가 바뀌는 사건 자체(재시작, `/resume`, `/clear`)는 이 SPEC이 정하지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a registration with no `--instance` and no `--continue` writes an entry, the entry's `session` shall be the id that `session-current` prints for the same environment. · failure: none — the entry is written from the same resolver call.
- REQ-2: When a non-leader entry is renewed with its `--instance` by a session whose host id differs from the entry's `session`, and the call has the proof that `--continue` accepts, the command shall write the caller's id as the entry's `session`.
- REQ-3: When the command replaces the entry's `session` in a renewal, it shall put the replaced id first in `previous_sessions`, with the list capped and de-duplicated as for a continuation. · failure: none — the list build cannot fail.
- REQ-4 (REQ-2): IF the caller's host id differs from the entry's `session` and the proof is missing (another worktree, no git worktree, no host id), THEN the command shall renew the lease and leave `session` and `previous_sessions` as they were.
- REQ-5: When the caller's host id equals the entry's `session`, the renewal shall leave `session` and `previous_sessions` as they were. · failure: none — it is the behavior that exists today.
- REQ-6: A renewal of a leader entry shall keep its `session` as the leader rules leave it today. · failure: none — the leader path is not changed.
- REQ-7: When a lane holds a card under id A and its entry was replaced by a renewal from id B, `card adopt` shall accept the entry as the proof that B continues A. · failure: none — the existing adopt rule already reads `previous_sessions`.
- REQ-8: When the replacement would remove an id whose held card cannot be adopted, the command shall refuse as `keep_card_evidence` does today. · failure: none — the replaced id stays in `previous_sessions`, so the rule keeps allowing it.

## Acceptance

- AC-1 (REQ-1): in a temporary repository, `session-register` with `CLAUDE_CODE_SESSION_ID=A` writes `session: A`, `session-current` prints A, and the holder of a card taken in that environment is A. · verify: `cargo nextest run --locked --offline --test session_id_source same_id_everywhere`
- AC-2 (REQ-2, REQ-3): the entry is registered under A in a git worktree; a renewal with `--instance` under B in the same worktree rewrites `session` to B and lists A first in `previous_sessions`, the file stays where it was and the instance is unchanged. · verify: `cargo nextest run --locked --offline --test session_id_source renewal_follows`
- AC-3 (REQ-4, REQ-5): a renewal under B from another worktree or from a folder outside git, and one under A, leave the entry's `session` and `previous_sessions` as they were. · verify: `cargo nextest run --locked --offline --test session_id_source renewal_keeps`
- AC-4 (REQ-6): a leader entry renewed by another host id still follows the leader rules and keeps its `session`. · verify: `cargo nextest run --locked --offline --test session_id_source leader_renewal`
- AC-5 (REQ-7, REQ-8): after the renewal of AC-2, a card held under A is adoptable by B through `card adopt`, and the registry write is not refused for the removed id. · verify: `cargo nextest run --locked --offline --test session_id_source adopt_after_renewal`
- AC-6 (REQ-2, REQ-4): the dangerous path runs in a throwaway: a temporary repository and HOME, one lane worktree and one other worktree, with the real `session-register` renewing while the ledger holds a card under the old id; only the proven renewal changes the entry. · verify: `cargo nextest run --locked --offline --test session_id_source throwaway`
- AC-7: the existing registry pins stay as they are. · verify: `cargo nextest run --locked --offline --test session_registry_cli --test session_registry_owner_id --test launcher_liveness_cli --test leader_registration_cli --test session_lane_check_cli`

## Scope

- write: `src/lane_registry.rs`
- write: `tests/session_id_source.rs`
- write: `tests/launcher_liveness_cli.rs`, `tests/session_registry_owner_id.rs` (the no-proof renewal of each pin runs from a folder outside git)
- write: `.moai/specs/SPEC-20261213-lane-renewal-follows-host-session/spec.md`
- read-only: `src/session_current.rs`, `src/card/dispatch.rs`, `src/card/adopt.rs`, `tests/session_registry_cli.rs`, `tests/session_registry_owner_id.rs`, `tests/launcher_liveness_cli.rs`
- forbidden: `CLAUDE.md`, `skills/**` (tests use temporary projects and a temporary HOME only)

## Plan

1. RED: the tests of AC-1 to AC-5 in `tests/session_id_source.rs` (temporary git repository with two worktrees, temporary HOME, the real binary).
2. In `register_with`, compute the session of a non-leader renewal: when the caller's id differs from the entry's, run `continue_proof` with the same inputs `--continue` uses; if it passes, take the caller's id; otherwise keep the entry's.
3. Put the replaced id first in `previous_sessions` through the existing list build (cap and de-duplication), and let the existing `keep_card_evidence` run on the result.
4. GREEN, then the existing registry pins of AC-7, then `check affected --card`, then the throwaway of AC-6.

## Risks

- A renewal by a session that is not the lane (a subagent in the same worktree) would take the id. `--continue` has the same exposure, and the previous id stays in `previous_sessions`, so a held card remains adoptable.
- A worktree that is gone or renamed leaves a lane without the proof: it keeps the old id as today and needs `--continue`. The command does not guess.
- A shared worktree between two lanes cannot be told apart. The registry's name rules (one live entry per name) still apply.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | A renewal takes the caller's id only with the proof `--continue` accepts (same worktree or a worktree of the lane's held card, caller id differs, non-leader). | It closes the stale-id gap without letting any session that knows the instance take the entry; the existing pins keep their meaning for callers without the proof. | Always replace (rejected: any instance holder takes the entry), or an opt-in flag (rejected: the loop's renewal command would have to change). |
| D-2 | The replaced id goes first in `previous_sessions`. | `card adopt`, `name_of_session` and the held-card checks already read the list. | Drop the id (rejected: held cards of the old id could not be adopted). |
| D-3 | `liveness_of_session` keeps reading `session` only. | An old id read as alive would stop the early reclaim of a card whose holder is gone. | Read `previous_sessions` too, after a card shows the need. |
| D-4 | Leader entries are not changed by this path. | Their renewal has its own rules and a live leader entry is renewed from its own session. | Extend it with its own decision. |

## Result

원인과 수정 결과예요.

- 원인: 등록, `session-current`, `card take`는 모두 환경 변수 `CLAUDE_CODE_SESSION_ID`를 같은 함수로 읽어서 첫 등록에서는 id가 서로 같아요. 어긋남은 `register_with`의 같은 instance 갱신에서 생겼어요. 갱신이 항목의 `session`을 처음 등록한 id로 그대로 두어서, 호스트가 세션 id를 바꾼 레인(재시작이나 resume)의 항목에는 옛 id가 남았어요. 호스트의 어떤 이벤트가 id를 바꾸는지는 공식 문서에 없어서, 이 SPEC은 "값이 다르다"만 다뤄요.
- 수정(`src/lane_registry.rs`): 같은 instance 갱신에서 호출자가 id를 가졌고, 그 id가 항목의 id와 다르며, 항목의 워크트리나 레인이 잡은 카드의 워크트리에서 돌고 있을 때(`--continue`의 증명, `continue_proof`)만 항목이 호출자의 id로 바뀌어요. 바뀐 id는 `previous_sessions` 맨 앞에 남고(상한과 중복 제거는 이어받기와 같아요), 항목은 새 id 이름의 파일로 옮겨 가요. 증명이 없는 갱신(다른 워크트리, git 밖 폴더, 호스트 id 없음)과 같은 세션의 갱신은 `session`과 `previous_sessions`를 그대로 두고 lease만 늘려요.
- 증거: `tests/session_id_source.rs` 8개(같은 id, 따라가는 갱신, 증명 없는 갱신, 리더 갱신 두 경우, 어댑트, 위험 경로 throwaway, 호스트 id 없음)와 기존 레지스트리 테스트 5묶음이 함께 통과했어요(101개). 카드 체크는 `result=PASS`(36개 타깃)예요. 가드 뮤턴트 5개(증명 조건을 항상 참으로, 따라가기를 항상 거짓으로, 옛 id 보관 삭제, 파일 이동 삭제, 호스트 id 없는 호출에 id 부여)가 모두 실패로 죽었어요.

SPEC과 달라진 곳이에요.

- AC-2: 항목이 "파일 그대로"가 아니라 새 id 이름의 파일로 옮겨 가요. 옛 id 이름의 파일에 두면 `liveness_of_session`이 새 id를 `unknown`으로 읽어서, 이어받기와 같은 방식으로 옮겼어요. `liveness_of_session` 자체는 바꾸지 않았어요.
- AC-7: 기존 고정 테스트 두 곳(`tests/launcher_liveness_cli.rs`, `tests/session_registry_owner_id.rs`)은 "다른 세션" 갱신을 같은 저장소 폴더에서 돌려서 새 규칙의 증명이 성립해 깨졌어요. 단언은 그대로 두고 그 호출만 git 밖 폴더에서 돌려서 증명 없는 경우를 계속 고정해요. Scope에 두 파일을 더했어요.
- REQ-6: 리더 항목을 따로 걸러 내는 조건을 두지 않아요. 세션이 적힌 리더 항목은 `check_leader_rules`가 다른 세션의 갱신을 먼저 거절하고 같은 세션은 `continue_proof`가 거절하며, 세션이 비어 있는 옛 리더 항목도 `continue_proof`가 거절해서 그 조건은 어떤 입력으로도 닿지 않았어요(뮤턴트가 어떤 테스트로도 죽지 않는 동등 코드). 두 끝을 테스트 두 개가 실제 바이너리로 고정해요.
