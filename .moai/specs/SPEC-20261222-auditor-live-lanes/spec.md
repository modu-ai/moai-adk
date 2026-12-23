---
id: SPEC-20261222-auditor-live-lanes
title: "끝난 세션을 산 레인으로 보지 않기: 감사 자동 배정과 orchestrate plan의 clear"
status: approved
revision: 2
created: 2026-12-22
approval: {by: user, at: 2026-12-23, basis: "사용자 승인 2026-12-23 16:52 KST: SPEC-20261222-auditor-live-lanes rev 2, D-7 포함 그대로, 리더 채팅 AskUserQuestion 승인하고 바로 시작", digest: "sha256:96a43361d0a0485df0918a43ff2d5dbf9a13ca71ba56d8e84ce783e7f456dc7d"}
---

# 끝난 세션을 산 레인으로 보지 않기: 감사 자동 배정과 orchestrate plan의 clear

## Interview

- Q1: 이 SPEC은 후보 규칙·레인 상태(`gone`)·배정된 감사자 알림에 더해 `agent.md` 문구(카드 없는 레인의 `--continue`, 리뷰어 대기 재무장)까지 한 SPEC으로 다룰까요? → A: 합침. 후보 규칙만 고치면 옛 세션만 빠지고 새 세션은 후보에 없어서 세 레인이 모두 `/clear`했다면 `no_candidate`로 리뷰가 그대로 멈추기 때문이에요(리더 결정 2026-12-22). `audit_unanswered` 알림만 뒤 SPEC이에요.
- Q2: 호스트 상태가 `unknown`인 레인을 후보로 둘까요, 뺄까요? → A: 후보로 두되 `listed`인 후보보다 뒤에 둠(`absent`만 죽음의 증거라서). 개정 1 승인에 포함(2026-12-22 리더 채팅, 카드 노트 15932).
- Q3: 개정 1을 승인할까요? → A: 승인(2026-12-22 리더 채팅, 카드 노트 15932, approval_digest `sha256:f1c23bc656c518109698fc9b9675429d8130f3cb7e7937287bcaf933d7f6f426`).
- Q4: #3275와 #3272의 추가 글을 이 SPEC에 더할까요? → A: 더함. 사용자 지시(2026-12-23, 리더 채팅) "열린 이슈를 모두 고치고 패치를 배포"(카드 노트 16077).
- Q5: 개정 2를 승인할까요(tier 2)? → A: 사용자 승인 대기. 승인 digest는 리더가 `moai spec show`로 읽어요.

## Intent

GitHub #3272(4.2651.2, Linux)와 #3268의 2번이 보고한 문제예요. 레인이 `/clear` 뒤 `/moai agent`로 새 세션 B가 되어도 레지스트리 항목은 옛 세션 A를 계속 이름 짓고(A의 임대가 살아 있어서 새 세션이 이름을 못 가져가요), 카드 `submit`의 자동 배정은 이 항목만 봐요. 그래서 증상은 둘이고, 원인은 아래 1~4예요.

1. **끝난 세션에 배정**: 후보 규칙(`evaluate_with`, `src/card/auditor_candidates.rs:289`)은 임대·세션 id 유무·작성자·커밋 작성자·범위·바쁨만 보고 호스트에 그 세션의 프로세스가 있는지는 안 봐요. A는 이미 없어서 아무도 깨우지 않고, 카드는 20–40분 동안 `review_wait`에 머물러요.
2. **작성자 본인에게 배정**: 카드의 홀더는 새 세션 B인데 항목은 A라서 작성자 검사(`is_holder`, `:337`)가 A를 작성자로 못 알아봐요. #3272는 카드를 직접 쓴 agent-lyra가 자기 옛 id로 독립 감사자가 된 사례를 보고했어요. 이 환경에서도 2026-12-22에 같은 일이 있었어요: `/clear` 뒤 세션 id가 바뀌어 옛 id로 한 배정이 `card verdict`에서 거절됐어요.

3. **등록이 새 세션으로 옮겨지지 않음(원인)**: `skills/moai/workflows/agent.md:9`의 등록 단계는 "an entry that is already `held` is left alone"로 끝나서, `/clear`한 카드 없는 레인은 이름의 항목을 새 세션으로 옮기지 않아요. 카드를 쥔 레인만 `--continue`를 써요. 그래서 후보 규칙만 고치면 옛 세션은 빠지지만 새 세션은 후보에 없고, 세 레인이 모두 `/clear`했다면 `no_candidate`가 되어 리뷰가 지금처럼 멈춰요. 코드는 이미 준비돼 있어요: `continue_proof`(`src/lane_registry.rs:1752`)는 호스트가 `absent`를 답한 `agent` 항목을 어느 워크트리에서든 이어받게 해요(SPEC-20261218-continue-keeps-mode REQ-4). 스킬 문구가 그 길을 안내하지 않을 뿐이에요.
4. **리뷰어 대기가 다시 켜지지 않음**: 레인의 `moai card wait --as reviewer --timeout 25m`은 25분 뒤 끝나는데, 문구에는 끝난 대기를 다시 켜라는 말이 없고 `single` 모드의 레인은 "한 카드씩이니 다시 켜지 않는다"로 읽어요(이슈의 인용). `agent.md:15`의 "`single` starts nothing"은 `/loop`에 대한 문장이지만 대기 8단계(`:36`)가 재무장을 말하지 않아 같은 오해가 생겨요. 새 카드를 잡지 않는 것과 리뷰 요청을 듣는 것은 다른 일이에요.

같은 빈틈이 `orchestrate`에도 있어요. 레인이 사라져도 임대와 예약만 세므로(`src/card/orchestrate.rs:521`, `:561`) 죽은 레인이 `free`로 보여요.

### 개정 2에서 더하는 것

GitHub #3275(4.2652.0, Linux)와 #3272의 추가 글(2026-12-22)이에요. 아래는 NeXT `6e9e9ddc4b`의 코드를 읽어 확인한 것이고, 재현 순서는 실행하지 않았어요(`not_run`). 개정 1이 이름 붙인 파일은 그 커밋까지 바뀌지 않았어요.

5. **리뷰만 하는 레인은 clear 목록에 안 나옴(#3275)**: `orchestrate plan`의 clear는 레인의 예약에서만 만들어요(`src/card/orchestrate.rs:550-574`). 리뷰만 하는 레인은 예약이 없어서 판정을 몇 번 남겨도 안 나와요.
6. **지난 세션이 끝낸 일로 clear가 되풀이됨(#3272 추가 글)**: 예약을 모으는 세션 목록에 `previous_sessions`가 들어가요(`:522-523`, `:550-553`). 개정 1의 REQ-11로 항목이 새 세션 C로 옮겨져도, 옛 세션 A가 끝낸 X가 C에게 `clear:<레인>:X`를 매 라운드 다시 만들어요. 개정 1만으로는 다 풀리지 않아요. 신고의 "일하는 중인데 `free`"는 항목이 옮겨지면(REQ-11) 풀려요. 옮겨지기 전에는 REQ-8로 `gone`이 돼요.
7. **clear가 열린 감사를 안 봄**: 지금의 clear 조건에는 배정된 감사가 없어요. 자기 카드가 끝난 레인이 남의 카드를 감사하는 중에도 clear가 나와요.
8. **호스트 상태를 모를 때도 clear가 나옴**: 개정 1은 `absent`만 막아요. `unknown`이면 옛 항목을 보고 일하는 레인을 지우라고 할 수 있어요. 리더 조건(2026-12-23)은 "모를 때는 지우라고 안내하지 않는다"예요. unix가 아닌 곳(Windows)은 프로세스를 확인할 수단이 없어서(`src/host_wake.rs:515-518`) 살아 있는 세션이 항상 `unknown`이에요.
9. **release가 옛 세션 목록을 지움**: `session-register --release`는 항목을 지워서(`src/lane_registry.rs:1183`) `lane_sessions`가 사라져요. release → `/clear` → 다시 등록한 레인은 자기 카드의 리뷰어로 뽑힐 수 있어요(리더 결정, 카드 노트 15986).

### 개정 1의 근거

계획(`plan-3268-3272.md` Card B)의 근거를 코드에서 다시 확인했어요.

| 계획의 말 | 코드 확인 |
|---|---|
| 자동 배정이 호스트 생존을 안 봐요 | 맞아요. `auto_assign`(`src/card/auditor_candidates.rs:462`)은 `evaluate`만 부르고(`src/card/work.rs:1042`가 호출) `evaluate_with`에 호스트 검사가 없어요. |
| 옛 세션 id 목록은 작성자 제외에 쓰이지만 신규 등록이면 사라져요 | 맞아요. `previous_sessions`는 계속 등록·갱신 때만 이어지고 "any other registration starts a new one"(`src/lane_registry.rs:2043`), 8개로 잘려요(`MAX_PREVIOUS_SESSIONS`, `:206`). |
| `orchestrate`가 죽은 레인을 `free`로 봐요 | 맞아요. `src/card/orchestrate.rs:521-561`은 `lease_until > now`와 예약만 봐요. |
| 항목에 `config_dir`을 더해야 해요 | **다른 점**: 항목 파일은 이미 `config_dir`을 쓰고(`recorded_config_dir`, `src/lane_registry.rs:1086`) `--lane-check`가 읽지만 `SessionEntry` 구조체가 그 값을 안 읽어요(`:210-223`). 새로 쓰는 것이 아니라 읽어 올리는 거예요. |
| `host_state_of`를 열어 쓰면 돼요 | **다른 점**: `host_state_of`(`:1106`)는 항목에 `config_dir`이 없으면 **호출자의 폴더**로 물러서요. 배정은 리더나 다른 프로필의 세션이 실행할 수 있어서, 다른 폴더의 `sessions/`에 그 세션이 없다고 `absent`가 되면 산 레인이 빠져요. 그래서 이 SPEC은 항목에 기록된 폴더만 써요(REQ-3). |

## Docs

`none:` 새 명령이나 옵션은 없어요. `moai card auditor-candidates`의 `excluded` 이유에 `host_absent`가 늘고, `moai card orchestrate plan`이 사라진 레인을 `gone`으로, 끝난 세션에 배정된 감사를 `auditor_gone`으로 알려요. 스킬 `/moai agent`는 `/clear`한 카드 없는 레인이 호스트에 없는 옛 세션의 항목을 `--continue`로 이어받고, 쉬는 동안 리뷰어 대기를 다시 켜라고 안내해요(`single` 모드 포함). 개정 2에서는 `card orchestrate plan`의 각 레인에 `last_audit`와 `clear_withheld`가, clear 동작에 리뷰용 `key`(`clear:<레인>:<카드>.v<판정 이벤트 id>`)가, `excluded` 이유에 `history_unread`가 늘어요. 레지스트리 폴더에는 release와 다음 등록 사이에만 `<이름>.sessions` 기록이 생겨요.

## Non-goals

- `health`의 `audit_unanswered` 알림(리뷰 요청이 오래 답이 없을 때 알림)은 뒤 SPEC으로 해요. 이 SPEC의 카드 인수 기준 5 가운데 "응답 없는 리뷰는 리더에게 보여요"는 이 SPEC이 채우지 않아요.
- Windows의 프로세스 확인 수단(`listed`를 답하게 하는 것)은 만들지 않아요. 별도 일이에요.
- `dispatch`를 내는 조건은 바꾸지 않아요(`gone` 제외만 개정 1에 있어요).
- 다른 이름으로 다시 등록해 항목이 지워질 때 옛 이름의 세션 목록은 남기지 않아요. 같은 세션의 다른 항목을 지우는 동작은 #3268 4번 작업이 기대는 것이라 그대로 둬요.
- `card adopt`와 `--continue`의 증거 판정은 바꾸지 않아요. `adopt`는 `previous_sessions`를 증거로 읽으므로 새 목록(`lane_sessions`)을 읽지 않아요(REQ-6).
- 배정된 감사자가 끝난 세션이면 새 세션이 그 감사를 이어받게 하는 것(계획의 결정 3(b))은 하지 않아요. 게이트를 느슨하게 하기 때문이에요. 알림만 해요.
- 호스트 생존 판정 자체(`src/host_wake.rs`의 `procStart` 읽기)는 SPEC-20261221-host-procstart-forms의 일이에요.

## Requirements

- REQ-1: The auditor candidate rule shall exclude a registered agent lane whose recorded session the host reports as `absent`, with the reason `host_absent`.
- REQ-2: IF the host state of a lane is `unknown`, THEN the auditor candidate rule shall keep the lane as a candidate and rank it after every candidate whose state is `listed`.
- REQ-3: IF a lane entry records no `config_dir`, THEN the auditor candidate rule shall read the host state of that lane as `unknown`, with no fallback to the folder of the calling session.
- REQ-4: The registry entry reader shall read the `config_dir` that the entry file records into `SessionEntry`.
- REQ-5: The registry entry of a lane shall carry a `lane_sessions` list of the host session ids that the lane name has had, newest first, at most 32, kept when the same lane name is registered again.
- REQ-6: The `card adopt` and `session-register --continue` proofs shall read `previous_sessions` only, never `lane_sessions`.
- REQ-7: The author check of the auditor candidate rule shall count the sessions of `lane_sessions` beside `session` and `previous_sessions`, so a lane whose earlier session held or wrote the card is excluded as `author` or `commit_author`.
- REQ-8: The orchestrate plan shall report a registered agent lane whose host state is `absent` as `gone`, with no `clear` and no `dispatch` action for it.
- REQ-9: IF the assigned auditor of a card in `review` is a past session of a lane, or the current session of a lane whose host state is `absent`, THEN the orchestrate plan shall raise the attention item `auditor_gone` with the `card assign` command that names a live lane.
- REQ-10: IF the entry file cannot be read, or its host folder cannot be listed, THEN the auditor candidate rule shall treat the lane as `unknown`, never as `absent`.
- REQ-11: The registration step of `skills/moai/workflows/agent.md` shall tell a lane that holds no card to run `moai session-register . --name <name> --mode agent --continue` when `--show` answers `held` by another session and `--lane-check` answers `host_session: absent`.
- REQ-12: IF `--lane-check` answers `listed` or `unknown` for the session of a `held` entry, THEN the registration step of `skills/moai/workflows/agent.md` shall tell the lane to leave the entry as it is and to say so in one line.
- REQ-13: The `session-register --continue` command shall refuse to take over an agent entry from another worktree while the host lists its session as running, leaving the entry unchanged.
- REQ-14: The wait step of `skills/moai/workflows/agent.md` shall tell a resting lane to start the reviewer wait again when it ends by its timeout, in every lane-run mode including `single`.
- REQ-15: The orchestrate plan shall derive the `clear` action of a lane only from the newest work of the lane's current session, where work is a reservation that session holds or held, or a verdict that session recorded, so a lane has at most one `clear` action.
- REQ-16: When that newest work is a verdict, the orchestrate plan shall raise the `clear` action only if the card of the verdict is `done` and no session of the lane holds a card, with the key `clear:<lane>:<card>.v<verdict event id>`.
- REQ-17 (REQ-16): IF a card that is neither done nor on hold has a newest audit assignment that names a session of the lane, with no `PASS` verdict of that session recorded after it, THEN the orchestrate plan shall raise no `clear` action for the lane, from a reservation or from a verdict.
- REQ-18: IF the host state of the current session of a lane, read from the `config_dir` that its entry records, is not `listed`, THEN the orchestrate plan shall raise no `clear` action for that lane.
- REQ-19: IF a `clear` action is withheld from a lane only because its host state is `unknown`, THEN the orchestrate plan shall set `clear_withheld` on that lane to `host_unknown`.
- REQ-20: The orchestrate plan shall report on each lane `last_audit`, the card of the newest verdict that any session of the lane recorded, or `null`.
- REQ-21: When `session-register --release` removes an entry of mode `agent`, the registry shall write the `lane_sessions` of that lane name, the released session included, to a record beside the entries.
- REQ-22 (REQ-21): IF that record cannot be written, THEN the release shall fail and leave the entry as it was.
- REQ-23: When a registration of a lane name finds the record of that name, the registry shall move its ids into the `lane_sessions` of the new entry and remove the record.
- REQ-24 (REQ-23): IF the record cannot be read or parsed, THEN the registration or release shall succeed and leave the bytes of the record unchanged.
- REQ-25: IF the record of a lane name exists and cannot be read or parsed, THEN the auditor candidate rule shall exclude that lane with the reason `history_unread`.

## Acceptance

테스트 이름은 구현 때 쓰는 제안이에요(바꾸면 Result에 적어요). "최소 N건"은 nextest `Summary`의 실행 건수예요(0건 선택은 증거가 아니에요). 새 테스트는 `tests/session_live_lanes_cli.rs`(새 파일)에 두어요. `tests/card/`는 SPEC-20261221-docs-only-receipt-reuse의 카드가 쥐고 있고(2026-12-23 상태 `review`), 개정 1의 이름 `auditor_live_lanes_cli`는 첫 단어가 `tests/areas.toml`에 없어서 배치 검사에 걸려요. `session`은 아직 폴더로 옮기지 않은 `lane` 영역의 단어예요. `listed`가 나와야 하는 테스트는 `cfg(unix)`예요. 호스트 기록은 `tests/session_lane_check_cli.rs`의 `host_session_*` 테스트와 같은 방식으로 임시 `CLAUDE_CONFIG_DIR/sessions/*.json`과 자식 프로세스로 만들어요.

- AC-1 (REQ-1): 끝난 세션의 레인은 후보가 아니고, 같은 이름으로 새로 등록한 살아 있는 세션의 레인은 후보예요 · `absent_lane_is_excluded_as_host_absent`, `a_lane_registered_again_with_a_live_session_is_assigned` · 최소 2건 · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(~host_absent) | test(~registered_again)'`
- AC-2 (REQ-1, REQ-7): `/clear` 사례의 쌍이에요. 홀더 B, 항목 A(호스트 `absent`)면 레인이 제외되고 후보가 없어 `no_candidate`로 답해요. 다른 살아 있는 레인이 있으면 그 레인이 배정돼요 · `author_lane_with_a_stale_entry_is_never_assigned`, `another_live_lane_is_assigned_instead` · 최소 2건 · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(~stale_entry) | test(~assigned_instead)'`
- AC-3 (REQ-5, REQ-7): 옛 세션이 카드를 썼다면 같은 이름의 레인은 새로 등록하고 `previous_sessions`가 8개를 넘어 밀려도 작성자로 제외돼요. 쓰지 않았다면 후보예요 · `past_session_beyond_eight_still_excludes_the_lane`, `a_lane_whose_past_sessions_never_wrote_the_card_is_a_candidate` · 최소 2건(앞의 것은 단언 2개: 신규 등록 뒤, 9번째 이전 뒤) · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(~past_session) | test(~never_wrote_the_card)'`
- AC-4 (REQ-2, REQ-3, REQ-10): `unknown`은 후보로 남고 `listed`보다 뒤예요. 항목에 `config_dir`이 없으면 호출자 폴더가 달라도 `absent`가 되지 않아요 · `unknown_host_state_ranks_after_a_listed_lane`, `no_recorded_config_dir_is_unknown_never_absent`, `unreadable_host_folder_is_unknown` · 최소 3건 · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(~unknown) | test(~never_absent)'`
- AC-5 (REQ-6): `card adopt`와 `--continue`는 `lane_sessions`를 증거로 읽지 않아요 · `adopt_ignores_the_lane_sessions_list` · 최소 1건 · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(=adopt_ignores_the_lane_sessions_list)'`
- AC-6 (REQ-8): 사라진 레인은 `gone`이고 `clear`·`dispatch` 동작이 없어요. 살아 있는 한가한 레인은 `free` 그대로예요 · `absent_lane_is_gone_not_free`, `listed_idle_lane_stays_free` · 최소 2건 · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(~gone_not_free) | test(~stays_free)'`
- AC-7 (REQ-9): 끝난 세션이나 과거 세션에 배정된 감사는 `auditor_gone`을 알리고(명령 포함), 살아 있는 레인에 배정된 감사는 아무것도 알리지 않아요 · `assigned_auditor_of_a_replaced_session_raises_auditor_gone`, `assigned_auditor_of_a_live_lane_raises_nothing` · 최소 2건 · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(~auditor_gone) | test(~raises_nothing)'`
- AC-8 (REQ-2, REQ-10, REQ-13): 기존 `card_auditor_candidates_cli`, `card_assign_auditor_resolution_cli`, `orchestrate_cli`, `orchestrate_health`, `session_registry_cli`, `session_lane_check_cli`와 `agent.md`를 읽는 문구 테스트(`lane_team_names`, `lane_next_rules`, `lane_completion_handshake`, `mode_workflow_steps`, `agent_delegation_text`, `token_rules_text`, `next_flow_skill_scan`, `skill_structure`, `agent_defs_package`)가 기대 단언 수정 없이 통과해요. 바뀌는 것은 clear를 단언하는 두 테스트의 픽스처(호스트 기록 추가)와 Unix 전용 표시뿐이에요(아래 "기존 테스트 기대값"). 앞의 네 개는 `card` 바이너리의 모듈이에요 · verify: `cargo nextest run --locked --offline --test card --test session_registry_cli --test session_registry_owner_id --test session_id_source --test session_adopt_windows_cli --test session_lane_check_cli --test lane_team_names --test lane_next_rules --test lane_completion_handshake --test mode_workflow_steps --test agent_delegation_text --test token_rules_text --test next_flow_skill_scan --test skill_structure --test agent_defs_package -E 'not binary(card) or test(/^(card_auditor_candidates_cli|card_assign_auditor_resolution_cli|orchestrate_cli|orchestrate_health)::/)'`
- AC-9 (REQ-1): **실제 `/clear`에서 같은 프로세스의 세션 파일이 새 id로 바뀌는지**는 살아 있는 창에서만 알 수 있어요. 계획이 "미확인"으로 둔 지점이에요. 리더가 2026-12-22 eve의 창에서 `/clear`한 뒤 옛 세션 항목이 이 Mac에서 `host_session: absent`로 나오는 것을 봤어요(출력 로그는 남기지 않았어요). 이는 근거로만 적고, 구현 때 다시 재서 로그를 남겨요 · `not_run` · verify: 레인 창에서 `/clear` 뒤 `moai session-register --lane-check <이름>`이 `host_session: absent`를 답하는지 보고 그 출력을 노트에 남겨요.
- AC-10 (REQ-11, REQ-13): 카드 없는 레인이 `absent` 항목을 `--continue`로 이어받은 뒤 **실제로 리뷰 후보가 되고**, 살아 있는 세션의 항목은 거절돼요. 문구 검사가 아니라 CLI를 이어서 돌려요: `session-register --continue` → `session-register --show` → `card auditor-candidates` · `a_cardless_lane_continues_an_absent_entry_and_becomes_a_candidate`(이어받은 뒤 `--show`의 세션이 새 id이고 `auditor-candidates`가 그 레인을 새 id의 후보로 올려요), `a_listed_entry_is_not_taken_by_continue`(다른 워크트리에서 거절되고 항목 파일이 그대로예요) · 최소 2건 · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(~cardless_lane_continues) | test(~listed_entry_is_not_taken)'`
- AC-11 (REQ-11, REQ-12, REQ-14): `agent.md` 문구가 세 가지를 말해요: `absent`면 `--continue`, `listed`·`unknown`이면 그대로 두고 한 줄로 알림, 대기가 시간 초과로 끝나면 `single`에서도 다시 켬. 수정 전에는 이 문장이 없어서 실패해요 · `agent_md_tells_a_cardless_lane_to_continue_only_an_absent_entry`, `agent_md_rearms_the_reviewer_wait_in_every_lane_run_mode` · 최소 2건 · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(~agent_md_)'`
- AC-12 (REQ-16, REQ-20): 예약 없이 리뷰만 한 `listed` 레인은 판정한 카드가 `done`이면 clear 하나(`.v<이벤트 id>`)와 `last_audit`가 나와요. 두 번 돌린 plan이 같아요. 판정한 카드가 아직 안 끝났으면 clear가 없어요 · `audit_only_lane_gets_one_clear_for_its_done_card`, `a_verdict_on_an_open_card_raises_no_clear` · 최소 2건 · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(~audit_only_lane) | test(~verdict_on_an_open_card)'`
- AC-13 (REQ-17): 배정된 감사에 답이 없거나 그 레인의 마지막 판정이 `FAIL`이면, 리뷰 clear도 작업 레인의 clear도 안 나와요. `PASS`가 남고 카드가 끝나면 다시 나와요 · `an_open_assignment_blocks_every_clear`, `a_failed_review_still_counts_as_open` · 최소 2건 · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(~open_assignment) | test(~failed_review)'`
- AC-14 (REQ-15): 레인이 `/clear` 뒤 새 세션으로 다시 등록하면, 옛 세션의 판정과 예약으로는 clear가 나오지 않고 `last_card`와 `last_audit`는 남아요 · `a_cleared_lane_is_not_listed_again_for_old_work` · 최소 1건 · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(~not_listed_again)'`
- AC-15 (REQ-8, REQ-11, REQ-15): #3272 추가 글의 순서 그대로예요. 세션 A로 등록해 X를 끝내고, `/clear`(A의 호스트 기록이 사라지고 B가 생김) 뒤 plan은 그 레인을 `gone`으로 내고 `clear:<레인>:X`를 내지 않아요. `session-register --show` → `--lane-check`(`absent`) → `--continue` 뒤에는 `free`이고 X의 clear가 없어요. 두 번째 `/clear`로 C가 되어 다시 이어받고 Y를 잡으면 `busy`, `cards`는 Y이고 clear가 없으며, `card auditor-candidates Y`는 그 레인을 `author`로 빼요. CLI를 이어서 돌려요 · `the_reported_clear_sequence_never_clears_a_working_lane` · 최소 1건 · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(~reported_clear_sequence)'`
- AC-16 (REQ-18, REQ-19): 호스트 상태가 `unknown`이면(세션 폴더 없음, 그리고 기록의 `procStart`가 비교할 수 없는 형식) clear가 없고 `clear_withheld`가 `host_unknown`이에요. `listed`면 `clear_withheld`가 없어요 · `an_unknown_host_state_withholds_the_clear`, `a_listed_lane_carries_no_withheld_mark` · 최소 2건 · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(~withholds_the_clear) | test(~no_withheld_mark)'`
- AC-17 (REQ-21, REQ-23): release → `/clear` → 새 세션 등록 뒤에도 그 레인은 자기 카드의 후보에서 `author`로 빠지고 기록 파일은 없어져요. release의 답, `--show`·`--list`·`--lane-check`의 답은 전과 같고 새 `previous_sessions`에 release한 id가 들어가지 않아요 · `a_released_lane_is_still_excluded_from_its_own_card`, `the_release_answer_and_readers_are_unchanged` · 최소 2건 · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(~released_lane) | test(~readers_are_unchanged)'`
- AC-18 (REQ-22): 기록을 쓸 수 없으면(기록 경로가 폴더) release가 실패하고 항목 파일이 바이트까지 그대로예요 · `release_keeps_the_entry_when_the_record_cannot_be_written` · 최소 1건 · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(~record_cannot_be_written)'`
- AC-19 (REQ-24, REQ-25): 깨진 기록이 있으면 등록과 release는 성공하고 기록 바이트는 그대로이며, 그 레인은 `history_unread`로 후보에서 빠져요 · `a_broken_record_excludes_the_lane_and_is_left_as_it_is` · 최소 1건 · verify: `cargo nextest run --locked --offline --test session_live_lanes_cli -E 'test(~broken_record)'`

### 수정 전에 단언이 실패하는 것을 남기는 방법

1. 첫 커밋에 새 테스트와 이음새를 넣어요. `evaluate_with`에 호스트 상태를 읽는 함수를 인자로 받게 하되 첫 커밋의 그 함수는 항상 `unknown`을 답해서 옛 동작과 같아요. 그러면 AC-1~AC-4, AC-6, AC-7은 컴파일 오류가 아니라 **단언 실패**로 빨개져요. 그 실행의 로그를 `target/<name>/before-fix-*.log`에 두고 `Summary` 줄(실패 N건)을 Result에 인용해요.
2. 둘째 커밋에서 이음새를 실제 판정으로 바꿔요. 같은 테스트가 통과한 로그를 `after-fix-*.log`로 남겨요.
3. 컴파일 오류, 시간 초과, 0건 선택은 실패 증거가 아니에요.
4. AC-12~AC-19는 CLI를 돌리는 테스트라 이음새 없이 수정 전 트리에서 돌려요. 수정 전에도 통과하는 테스트(`a_verdict_on_an_open_card_raises_no_clear`, `a_listed_lane_carries_no_withheld_mark`)는 "통과(고정용)"로 적어요.

### 기존 테스트 기대값

`tests/card/orchestrate_cli.rs`의 두 테스트(`clear_a_lane_whose_card_closed_gets_a_clear_with_no_channel`, `clear_names_only_the_card_of_the_lanes_newest_reservation`)는 픽스처에 호스트 기록이 없어 `unknown`이라, REQ-18 뒤에는 clear가 안 나와 실패해요. 두 테스트에 `listed`가 되는 호스트 기록(항목의 `config_dir`과 `sessions/*.json`)을 더하고 `cfg(unix)`로 표시해요. 단언하는 값은 바꾸지 않아요. 개정 1의 "바꿀 기존 기대값은 없어요"와 `tests/card/**` 금지는 이 두 테스트에서 달라져요. 다른 기존 테스트가 바뀌면 이유와 함께 이 목록에 더해요. `evaluate`·`evaluate_with`의 시그니처가 바뀌어 호출하는 `assign_for_join`과 `orchestrate`(`src/card/orchestrate.rs:670`)도 함께 고쳐요.

## Scope

- write: `src/card/auditor_candidates.rs`, `src/card/orchestrate.rs`(모듈 설명 주석 포함. 호스트 판정은 `ps`를 부를 수 있어요), `src/lane_registry.rs`(`SessionEntry`와 항목 읽기·쓰기, 새 목록, release와 등록의 `.sessions` 기록), `skills/moai/workflows/agent.md`(등록 단계와 대기 단계 문구만), `tests/session_live_lanes_cli.rs`(새 파일), `tests/card/orchestrate_cli.rs`(위 두 테스트의 픽스처만). `skills/moai/references/source-manifest.json`은 `workflows/agent.md` 항목의 `origin` 설명이 바뀌는 문구를 가리킬 때만 고쳐요(그 항목에는 체크섬 키가 없고 `origin`만 있어요. 구현 때 `moai bundle check`와 `agent_defs_package`로 확인해요).
- write(공유 파일, line lease로 두 줄만): `tools/repo_scans.json`의 `reads-skills`에 새 테스트 파일을 올려요(그 테스트가 `agent.md`를 실행 중에 읽어서, `check affected`의 `test_tables`가 등록을 요구해요).
- read-only: `src/host_wake.rs`(`host_session_state`만 불러요), `src/card/work.rs`(`auto_assign` 호출), `src/card/health.rs`, `src/ledger/workflow.rs`(`VerdictEvent`를 읽기만 해요. 판정 시각은 `event.at`에서 읽어요)
- forbidden: `tests/card/**`의 다른 파일, `tests/common/**`, `skills/**`의 다른 파일, `CLAUDE.md`, `.github/**`, `src/host_wake.rs`의 수정
- 선행 조건: `tests/card/orchestrate_cli.rs`는 SPEC-20261221-docs-only-receipt-reuse의 카드가 `tests/card`로 쥐고 있어요(2026-12-23 상태 `review`). 그 예약이 끝난 뒤에 고쳐요.

### 같은 파일을 만지는 다른 일

- SPEC-20261221-host-procstart-forms(`host_session_state`의 `procStart` 읽기)는 4.2652.0에 들어 있어요. 이 SPEC은 그 판정을 읽기만 해요.
- #3268의 4번(이름 바꾸기 전에 등록) 작업은 이 SPEC이 랜딩한 뒤에 이어져요. 그 작업은 `agent.md:9`의 rename 문장만 고치고 `src/lane_registry.rs`는 고치지 않아요(담당 레인의 답, 2026-12-23). 이 SPEC은 같은 줄의 끝 문장("an entry that is already `held` is left alone")을 고쳐요. 그 작업은 `register_with`의 "한 세션 한 항목" 정리(같은 세션의 다른 이름 항목을 지움)에 기대므로 이 SPEC은 그 동작을 바꾸지 않아요.

## Plan

1. 수정 전 트리에서 테스트와 이음새를 넣어 AC-1~AC-4, AC-6, AC-7, AC-11~AC-19의 단언 실패 로그를 남겨요(위 순서 1). AC-10(`--continue`에서 `auditor-candidates`까지)은 `continue_proof`가 이미 `absent` 항목을 어느 워크트리에서든 이어받게 하므로 수정 전에도 통과해요. 그래서 이는 빨강이 아니라 **이어지는 길을 고정하는 테스트**이고, 수정 전 로그에는 "통과(고정용)"로 적어요.
2. `src/lane_registry.rs`: `SessionEntry`에 `config_dir`을 읽어 올리고, `lane_sessions`를 등록·갱신·인수 때 이어쓰기(32개, 크기 초과면 오래된 것부터 버려요). `adopt`·`--continue`는 이 목록을 읽지 않는 것을 테스트로 고정해요.
3. `src/card/auditor_candidates.rs`: 이음새를 실제 호스트 판정(항목에 기록된 폴더만, 없거나 못 읽으면 `unknown`)으로 바꾸고, `host_absent` 제외와 `listed` 우선 순위, `lane_sessions`를 작성자 검사에 더해요.
4. `src/card/orchestrate.rs`: `absent` 레인을 `gone`으로 표시해 `clear`·`dispatch`를 만들지 않고, 배정된 감사자가 과거 세션이거나 `absent` 레인의 세션이면 `auditor_gone`을 올려요.
5. `skills/moai/workflows/agent.md`: 등록 단계의 "an entry that is already `held` is left alone"를 `absent`일 때 `--continue`, `listed`·`unknown`일 때 그대로 두고 한 줄로 알림으로 바꾸고, 8단계 대기에 시간 초과로 끝난 리뷰어 대기를 `single`을 포함한 모든 모드에서 다시 켜라는 문장을 더해요. 영어로 써요(스킬은 영어예요).
6. `src/lane_registry.rs`: release가 `agent` 항목을 지우기 전에, 잠금 안에서 기존 기록과 항목의 `session`·`previous_sessions`·`lane_sessions`를 합쳐(새것 먼저, 32개) `<이름>.sessions`에 임시 파일과 rename으로 써요. 등록은 기록을 새 항목에 합치고 지워요. `session_entries`·`adopt`·`--continue`는 이 파일을 읽지 않아요(지금도 `.json`·`.live`만 읽어요).
7. `src/card/auditor_candidates.rs`: 레인마다 기록을 읽어요. 없으면 빈 목록, 링크·한도 초과·형식 오류면 `history_unread`로 제외해요.
8. `src/card/orchestrate.rs`: clear를 REQ-15~REQ-19로 바꿔요. 판정 시각은 `event.at`, 예약 시각은 `reservation.acquired_at`으로 비교해요. 배정은 카드의 최신 `card.audit_assigned`와 그 뒤의 `PASS` 판정으로 봐요(`open_assignments`는 `FAIL` 뒤 재감사를 빠뜨려서 쓰지 않아요). `last_audit`와 `clear_withheld`를 레인에 더해요.
9. 통과 로그(`after-fix-*.log`)를 남기고 `cargo fmt --all`, `check affected --card`를 돌려요. tier 2라 독립 리뷰(작성자 아닌 세션)가 필요해요. `guard-mutant:` 줄은 새 가드 테스트마다 남겨요. 호스트 판정을 항상 `unknown`으로 되돌린 변이, `lane_sessions` 읽기를 뺀 변이, clear의 `listed` 조건을 뺀 변이, 현재 세션 필터를 뺀 변이, 열린 배정 조건을 뺀 변이, `.sessions` 읽기를 뺀 변이가 각각 종료 코드 0이 아닌 값을 내는지 봐요.
10. 이 Mac과 Linux: `procStart`는 이 Mac이 날짜 형식이고 Linux는 숫자 형식이에요. Linux는 카드 체크(Linux Actions)와 랜딩의 land gate에서 같은 테스트가 통과하는지로 확인해요. AC-9는 살아 있는 창이 필요해서 `not_run`이에요. Windows에서 `listed`가 필요한 테스트는 돌지 않아요(`cfg(unix)`).

## Risks

- 이 수정은 후보를 줄이므로 호스트 판정이 거짓 `absent`를 내면 산 레인이 모두 빠져 배정할 후보가 없어져요. 알려진 원인(Linux의 숫자 `procStart`)은 4.2652.0에서 고쳤어요. 후보가 하나도 없으면 지금처럼 `no_candidate`와 제외 이유를 답해 리더가 `card assign`으로 정해요.
- **Windows는 clear 안내가 없어져요.** 프로세스를 확인할 수단이 없어 살아 있는 세션이 `unknown`이라(코드 읽기, Windows에서 실행하지 않음) REQ-18이 모든 clear를 막아요. 지금 나오는 작업 레인의 clear도 사라지고, #3275도 Windows에서는 풀리지 않아요. 레인에 `clear_withheld: host_unknown`이 남아 리더가 장부를 보고 직접 판단해요.
- `/clear`한 레인은 `/moai agent`를 다시 치기 전까지 `gone`이에요. 그동안 dispatch가 없고, 리더의 `--lane-check`도 `absent`라 지금처럼 아무것도 보내지 않아요.
- `listed`는 레인이 쉰다는 증거가 아니에요. 옛 창이 살아 있는 채 다른 창이 같은 레인으로 일하고 있는데 다시 등록하지 않았으면 옛 일의 clear가 나올 수 있어요. 실제 `/clear`가 옛 세션을 `absent`로 만드는지(AC-9)는 아직 재지 않았어요.
- 보류(`hold`)로 바뀐 카드는 `done`이 되지 않아서, 그 카드를 마지막으로 판정한 레인은 clear 목록에 안 나와요.
- release하고 다시 등록하지 않은 레인은 항목이 없어서, 그 레인에 남은 배정은 `auditor_gone`을 올리지 않아요.
- 같은 세션이 다른 이름으로 새로 등록해 옛 이름의 항목이 지워지면 그 이름의 세션 목록은 남지 않아요.
- 깨진 `.sessions` 기록은 아무도 덮어쓰지 않아서, 사람이 지우기 전까지 그 레인은 감사 후보에서 빠져요. 그동안 release한 세션은 기록에 안 남아서, 지운 뒤에는 그 세션을 작성자로 못 알아봐요.
- 항목에 기록된 `config_dir`이 옛 값이면(프로필을 옮김) 그 폴더에는 세션 기록이 없어 `unknown`이 돼요. 안전한 쪽이지만 그때는 끝난 세션도 후보로 남아요. 계획의 결정 2(a)가 이를 받아들여요.
- 새 세션 B가 한 번도 등록하지 않았고 항목 A의 호스트 상태가 `unknown`이면 작성자 본인의 레인이 여전히 후보예요(B와 A를 이을 증거가 없어요). `absent`일 때만 막혀요. 이 틈을 코드로 더 메우려면 예약의 `worktree`와 항목의 `worktree`를 맞추는 길이 있지만, 레인이 어느 폴더에서 등록하는지 확인되지 않아 이 SPEC은 쓰지 않아요.
- `agent.md`의 새 문구는 레인이 읽는 사용자 복사본(`~/.claude/skills/moai/`)에 설치되어야 효과가 나요. 설치는 세 OS 릴리스 측정이 초록인 팁에서만 하므로(안정 채널, 결정 245) 랜딩과 효과 사이에 시간이 있어요. 그동안은 코드만 고쳐진 상태라 `absent`인 옛 항목은 후보에서 빠지고 새 세션은 후보에 없어 `no_candidate`가 더 자주 나올 수 있어요. 리더는 `card assign`으로 정해요.
- `lane_sessions`는 항목 크기 한도(`MAX_ENTRY_BYTES`, 4096바이트) 안에서 32개로 잘려서, 그 너머의 아주 옛 세션은 작성자로 못 알아봐요(계획도 같은 한계를 적었어요).
- 항목 파일에 새 키가 늘어요. 옛 빌드는 모르는 키를 무시하므로(`SessionEntry` 읽기) 읽기는 안전하지만, 옛 빌드가 항목을 다시 쓰면 `lane_sessions`가 사라져요. 그때 작성자 제외는 `previous_sessions` 한도로 돌아가요.

## Decisions

| Id | 결정 | 근거 | 되돌리기 |
| --- | --- | --- | --- |
| D-1 | 이 SPEC은 후보 규칙·`gone`·`auditor_gone`에 더해 `agent.md`의 등록 단계(카드 없는 레인의 `--continue`)와 대기 단계(리뷰어 대기 재무장) 문구까지 해요. `audit_unanswered`만 뒤 SPEC이에요. | 후보 규칙만 고치면 새 세션이 후보에 없어서 세 레인이 모두 `/clear`했을 때 `no_candidate`로 리뷰가 멈춰요(리더 결정 2026-12-22). | 문구를 뒤 SPEC으로 나눠요. |
| D-2 | 호스트 상태 `unknown`은 후보로 두고 `listed` 뒤에 둬요. | `absent`만 죽음의 증거예요(`host_wake`의 `Unknown`은 `Absent`로 읽지 않는다고 못박혀 있어요). 모든 후보가 `unknown`이면 지금처럼 배정돼요. 개정 1 승인에 포함. | `unknown`을 제외하면 후보가 없어 리더 수동 배정이 늘어요. |
| D-3 | 호스트 폴더는 항목에 기록된 `config_dir`만 써요. | `host_state_of`의 호출자 폴더 대체는 다른 프로필에서 거짓 `absent`를 내요. | 대체를 허용하면 위 위험이 생겨요. |
| D-4 | 작성자 제외용 옛 세션 목록(`lane_sessions`)은 `previous_sessions`와 따로 둬요. | `adopt`가 `previous_sessions`를 증거로 읽어요(계획 Card B 1단계). | 합치면 `adopt`의 증거가 넓어져요. |
| D-5 | 이름이 같은 레인이라도 그 레인의 옛 세션이 카드를 썼으면 작성자로 봐요. | 이슈 #3272의 사례(agent-lyra가 자기 카드를 감사). 개정 1 승인에 포함. | 같은 이름을 작성자로 안 보면 독립 감사가 깨져요. |
| D-6 | 카드 없는 레인은 `--lane-check`가 `absent`일 때만 `--continue`로 항목을 이어받고, `listed`·`unknown`이면 그대로 두고 한 줄로 알려요. 같은 워크트리에서 옛 세션이 `listed`인 `--continue`는 코드가 지금 허용하는 대로 두고 스킬 문구로만 막아요. | 살아 있는 다른 창의 이름을 빼앗으면 안 돼요. 계획의 결정 4(a)와 리더 지시(2026-12-22). | 코드로 거절하면 승인된 SPEC-20261218-continue-keeps-mode의 REQ를 고치는 새 SPEC이 필요해요. |
| D-7 | `clear`는 호스트가 현재 세션을 `listed`로 답할 때만 내요. `unknown`이면 내지 않고 `clear_withheld`를 남겨요. | "판단할 수 없을 때는 일하는 레인을 지우라고 안내하지 않는다"(리더 조건, 2026-12-23). `/clear`는 대화 맥락을 잃어요. | 호스트 기록이 현재 세션을 이름 지으면 `unknown`에도 내게 하면 Windows의 안내가 돌아오고, 죽은 창의 기록이 남은 경우에는 틀릴 수 있어요. |
| D-8 | `clear`의 근거는 현재 세션의 일만이에요. `busy` 판정과 작성자 제외는 지난 세션까지 봐요. | 지난 세션이 끝낸 일은 그 세션이 지워지면서 이미 정리됐어요(#3272 추가 글). | 지난 세션을 다시 넣으면 같은 clear가 되풀이돼요. |
| D-9 | 판정한 카드는 `done`일 때만 끝난 것으로 봐요. 예약과 판정의 시각이 같으면 예약이 이겨요. `lanes`에는 `last_card`를 그대로 두고 `last_audit`를 더해요. | 리더 지시의 "마지막으로 판정한 카드가 끝났고". #3275가 `last_audit`를 제안했어요. | 보류 카드도 끝난 것으로 세면 그 레인도 목록에 나와요. |
| D-10 | release 뒤의 세션 목록은 `<이름>.sessions` 기록에 두고 다음 등록이 항목으로 옮기면서 지워요. | 카드의 착수 전 결정(2026-12-22). 항목 파일을 남기면 release가 이름을 비우지 못해요. | 기록을 남겨 두면 깨진 기록이 잊히지 않는 대신 파일이 이름마다 하나씩 남아요. |
| D-11 | 그 기록을 쓸 수 없으면 release가 실패해요. | 지우고 나면 목록을 되살릴 수 없어요. | release를 성공시키면 작성자 제외가 조용히 약해져요. |
| D-12 | "응답 없는 리뷰를 리더에게 알림"은 이 SPEC에 넣지 않고 뒤 SPEC으로 해요. 카드의 인수 기준 5는 그 절반을 뒤 카드로 옮겨야 닫혀요. | 개정 1의 결정(2026-12-22)이고, 새 알림은 `health`에 조건과 시간 기준을 새로 정하는 일이에요. | 이 SPEC에 더하면 요구와 인수 기준이 늘고 다시 승인해요. |

## Result

base `6e9e9ddc4b8c40348e7f45a8577c1271086d376d`, 코드 head `5f496459cb8b3c06b874a8b4f21f4b7de96675dd` 기준이에요.

### 커밋과 변경

| 커밋 | 내용 |
|---|---|
| `caa6ebaae7` | 실패하는 테스트와 호스트 상태 이음새 |
| `1c4e399278` | 레지스트리의 세션 이력과 후보 규칙 |
| `5f496459cb` | `orchestrate plan`(`gone`, clear 규칙, `auditor_gone`, `clear_withheld`), `agent.md` 문구, release 이력 수정 |

바꾼 파일은 이 SPEC 말고 `skills/moai/workflows/agent.md`, `src/card/auditor_candidates.rs`, `src/card/orchestrate.rs`, `src/lane_registry.rs`, `tests/card/orchestrate_cli.rs`, `tests/session_live_lanes_cli.rs`(새 파일)예요. 공유 파일 `tools/repo_scans.json`은 line lease로 두 줄을 넣었어요(`c006986296`, `reads-skills`에 새 테스트를 올려 스킬 파일이 바뀌면 다시 돌게 해요). `source-manifest.json`은 바꿀 필요가 없었어요.

### 인수 기준

코드 head에서 SPEC의 verify 명령을 적힌 그대로, heavy slot 하나 안에서 돌렸어요. 모두 exit 0이고 최소 건수 이상이에요. 명령 앞에는 `env PATH="/opt/homebrew/bin:$PATH"`를 붙였어요. 2026-12-23 16:49에 이 Mac의 `~/.local/bin`에 git 링크가 생겨서, 그 폴더에서 실제 `moai`를 고르는 테스트가 실패했기 때문이에요. 링크와 그 테스트는 건드리지 않았어요.

- AC-1: met — 2건 통과
- AC-2: met — 2건 통과
- AC-3: met — 5건 통과
- AC-4: met — 5건 통과
- AC-5: met — 1건 통과
- AC-6: met — 2건 통과
- AC-7: met — 2건 통과
- AC-8: met — 367건 통과, 2490건 skipped
- AC-9: not_run — 이를 돌릴 verify 명령이 없고 레인은 자기 자신에게 `/clear`를 보낼 수 없어요. 살아 있는 창에서 재서 출력을 남기는 일이 남았어요.
- AC-10: met — 2건 통과
- AC-11: met — 2건 통과
- AC-12: met — 2건 통과
- AC-13: met — 2건 통과
- AC-14: met — 1건 통과
- AC-15: met — 1건 통과
- AC-16: met — 2건 통과
- AC-17: met — 2건 통과
- AC-18: met — 1건 통과
- AC-19: met — 1건 통과

### 수정 전 실패와 그 밖의 확인

- 수정 전(`caa6ebaae7` 단계, 로그 `before-fix-tests.log`): `Summary [  10.105s] 30 tests run: 10 passed, 20 failed, 0 skipped`.
- 그때 통과한 10건은 "통과(고정용)"예요: `a_cardless_lane_continues_an_absent_entry_and_becomes_a_candidate`, `a_listed_entry_is_not_taken_by_continue`, `a_lane_registered_again_with_a_live_session_is_assigned`, `a_lane_whose_past_sessions_never_wrote_the_card_is_a_candidate`, `adopt_ignores_the_lane_sessions_list`, `listed_idle_lane_stays_free`, `assigned_auditor_of_a_live_lane_raises_nothing`, `a_verdict_on_an_open_card_raises_no_clear`, `a_listed_lane_carries_no_withheld_mark`, `the_release_answer_and_readers_are_unchanged`.
- 새 테스트 파일 전체 42/42 통과, `cargo test --lib lane_registry` 23건 통과(lib 필터 `auditor_candidates`는 0건을 골라서 증거가 아니에요).
- `cargo clippy` 경고 없음, `cargo fmt --check` 통과.
- `moai check affected --card`: 첫 실행은 `test_tables`(새 테스트가 스캔 표에 없음)와 `trailers`(문서 커밋에 `Moai-Verified` 없음)에서 FAIL이었고 둘 다 고쳤어요. 통과한 receipt는 READY 노트에 적어요.
- Linux와 Windows: `not_run`.

### 위험 경로

최종 바이너리로 임시 프로젝트에서 다시 돌렸어요.

| 경우 | 결과 |
|---|---|
| 기록 경로가 바깥 파일을 가리키는 링크일 때 release | exit 0, 항목 삭제, 바깥 파일 내용 그대로 |
| 기록 경로가 폴더일 때 release | exit 1, 항목 바이트까지 그대로, 폴더 안에 생긴 파일 없음 |
| 깨진 기록이 있을 때 등록 | 등록됨, 기록 바이트 그대로, `lane_sessions`는 null |
| 기록 경로가 끊어진 링크일 때 release | exit 0, 링크 대상이 생기지 않음 |

### 뮤턴트

가드 뮤턴트 27개 모두 해당 테스트를 실패시켰어요(0이 아닌 종료 코드). 2단계의 9개는 코드를 빼고 다시 빌드했어요. 3단계의 18개는 머신 부하가 150~300이라 빌드 한 번에서 런타임 스위치로 돌렸고, 소스는 바이트까지 되돌려 스위치가 남지 않았어요. 줄별 `guard-mutant:`는 READY 노트에 적어요.

### 테스트

인수 기준이 제안한 이름은 그대로 썼어요. 같은 새 파일에 크기·개수 한도, 링크인 기록, 상대 경로 `config_dir`, 임대가 끝난 `listed` 항목, release 때의 이력, 과거 세션의 카드·리뷰와 clear를 보는 테스트를 더 넣었어요. `src/lane_registry.rs`에는 크기 한도에 걸린 항목의 rename이 가장 오래된 세션을 버리는 단위 테스트를 더했어요. 기존 테스트는 위 "기존 테스트 기대값"의 두 건만 픽스처와 `cfg(unix)`를 바꿨어요.

### 승인된 범위 안에서 정한 것

1. 레인 자신이 예약한 카드 워크트리에서 돌린 `--continue`는 지금도 `listed` 항목을 이어받아요. SPEC-20261206-lane-restart-takeover REQ-3이 그 워크트리를 레인 자신의 것으로 보므로 REQ-13의 "다른 워크트리"가 아니에요(D-6).
2. 임대가 끝났지만 호스트 세션이 `listed`인 `agent` 항목은 이제 다른 워크트리에서 거절돼요. REQ-13 문장 그대로이고, `listed`인 경우에 한해 SPEC-20261217-session-registry-cleanup REQ-9를 좁혀요.
3. REQ-21은 더 넓게 구현했어요. release는 `leader`를 뺀 모든 모드의 `<이름>.sessions` 기록을 남겨요. `--mode` 없이 `--instance`로 갱신한 항목은 모드가 저장되지 않아 이력이 사라졌기 때문이에요(자동 보안 리뷰에서 찾아 실패 테스트를 먼저 쓰고 고쳤어요). 그래서 REQ-22의 "기록을 쓸 수 없으면 release 실패"는 모드 없는 항목에도 적용돼요.

### 남은 것과 한계

아래는 어느 것도 이 변경을 막지 않아요.

- 다른 이름으로 다시 등록하면 옛 항목과 그 이력이 지워져요(Non-goals).
- `lane_sessions`는 최신 32개와 항목 크기 한도까지만 남고, 더 오래된 세션은 알림 없이 버려져요(REQ-5, Risks).
- 감사자가 이미 `PASS`를 남긴 `review` 카드도, 랜딩 전에 그 레인이 `/clear`하면 `auditor_gone`이 올라와요(REQ-9 문장 그대로, 후속 후보).
- `clear_a_lane_that_holds_a_card_gets_none_even_with_a_done_note`와 `clear_a_reclaimed_card_that_is_still_open_gets_none`은 픽스처에 호스트 기록이 없어서 이제 원래 가드를 거치지 않고 통과해요. 고치는 것은 Scope 밖이었고, 그 가드는 새 테스트와 뮤턴트가 확인해요.
- `busy`는 지금도 현재 세션과 `previous_sessions`만 읽어요. release 뒤 다시 등록한 레인은 더 옛 세션이 카드를 쥐고 있어도 `free`로 보일 수 있어요(이 변경 전과 같아요).
- `src/leader_brief.rs`는 `auditor_gone`을 보여 주지 않아요. 그 파일의 "starts no host program" 주석은 plan이 `ps`를 돌릴 수 있어서 이제 느슨해요.
- 호스트 상태를 읽는 함수가 `orchestrate.rs`와 `auditor_candidates.rs`에 각각 있어요.
- `card assign`은 받은 세션만 확인하고 그 레인의 이력은 보지 않아요.
- 등록 뒤에 합친 기록을 지우지 못하면, 새 항목은 써졌는데 명령은 에러로 끝나요.
- `agent.md` 문구는 초록 팁에서 스킬을 설치한 뒤에야 효과가 나요.
- 카드 인수 기준 5의 뒤 절반("응답 없는 리뷰는 리더에게 보여요")은 이 SPEC이 채우지 않아요(D-12). 뒤 카드가 필요해요.
