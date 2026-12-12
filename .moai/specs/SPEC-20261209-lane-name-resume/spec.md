---
id: SPEC-20261209-lane-name-resume
title: "Restarting a lane resumes the name and session of a finished lane that still holds a card"
status: approved
revision: 1
created: 2026-12-09
approval:
  by: user
  at: 2026-12-09
  basis: "사용자 선택(리더 채팅, 위임 결정 131), 결정 로그 147행, 카드 노트 13850: 기본값대로 승인(Q1~Q4), head 2ddfe406e0b38b21f59fea5327a0caa9db43dbc0"
  digest: sha256:44cd2c5f5d987b0ad8b66748a99951c0efb52f1c8a6f4a6a46b10737354177af
---

# Restarting a lane resumes the name and session of a finished lane that still holds a card

## Intent

레인을 다시 띄우면 `moai cc -a`가 카드를 든 끝난 레인의 이름을 피하고 새 이름(priscilla→noah 같은 갈림)을 붙여요. 이름은 리더의 메시지·노트·화면이 그 레인을 찾는 열쇠라서, 갈릴 때마다 리더와 사용자가 레인을 다시 찾아야 해요. 이 SPEC은 런처가 카드를 든 끝난 레인의 이름과 세션을 그대로 이어받게 하고, 끝난 카드의 워크트리에서 새 레인이 시작되지 않게 하며, 리더와 레인의 설정 폴더(`CLAUDE_CONFIG_DIR`)가 달라 메시지가 닿지 않는 상황을 시작 때 보여 주게 해요(docs/later.md 마지막 줄).

## Docs

레인을 다시 띄우는 사람에게: `moai cc -a`를 카드가 기다리는 프로젝트에서 돌리면, 예약자 세션이 런처 종료로 끝났고 이름이 유효한 카드가 하나뿐이면 그 대화를 그 이름·그 세션 id로 이어받아요(`-r <session id> --name <이름>`과 같은 결과). 화면에는 무엇을 이어받았는지 한 줄이 나와요. 자격 카드가 둘 이상이면 명령까지 목록으로 보여 주고 아무것도 시작하지 않아요. 또한 역할 플래그(`-l`, `-a`) 시작 때 설정 폴더가 한 줄 표시되고, `session-register --lane-check`는 리더와 레인의 설정 폴더가 다르면 "메시지가 닿지 않아요"라고 알려요. 개념: 세션 이름은 기계 전체 잠금(SPEC-20261127-launcher-session-names)과 등록부로 지켜져요.

예:

```
$ moai cc -a
config folder: /path/to/home/.claude
resuming agent-priscilla (session 0f1e…, card C-<번호> review) from its ended session
```

## Non-goals

- `-l`(리더)의 이름 계획은 바뀌지 않아요. done 워크트리 시작 거절도 `-a`에만 적용해요(D-3).
- 등록 임대·sweep·`card reclaim`·`card rescue`의 근거 판정은 그대로예요. 이 SPEC은 그 판정의 핵심 조회를 재사용할 뿐이에요(REQ-6).
- 설정 폴더가 다른 세션 간 메시지 전달 자체를 고치지 않아요. 보여 주고 알릴 뿐이에요.
- `--name`을 곁들인 `-a`, `-r <agent-이름>` 약식, `-r <id>`/`-r`/`-c`에 대한 기존 안내(C-745 문구)는 그대로예요.
- 세션 관리자 창(런처 없이 session-register만 한 세션)의 이어받기는 다루지 않아요. 런처 잠금 파일이 없으면 자격이 없어요.

## Requirements

- REQ-1: When `moai cc` or `moai glm` starts with `-a` without `--name` and without a resume option, and exactly one card of the project holds a reservation in `held` whose holder session is proven gone by launcher exit and whose holder name is a valid session name, the launcher shall resume that holder's conversation: it starts the host with the holder's registry name, the holder session id as the resume id and the `-a` role shape kept, and prints one line on stderr that names the card, its card state and the holder name.
- REQ-2 (REQ-1): IF the card ledger or the session registry cannot be read, THEN the launcher shall skip the resume pick, print one line on stderr naming what could not be read, and plan the name the way REQ-4 plans it.
- REQ-3 (REQ-1): IF more than one card qualifies, THEN the launcher shall refuse the launch with one line per qualifying card that names the card, its card state, the holder name, the holder session id and the exact `moai cc -a -r <holder session id> --name <holder name>` command.
- REQ-4: When no card qualifies, the launcher shall plan the name as it does today: the seeded candidate list without the names of lanes that hold a card, then the first name whose machine-wide lock is free · failure: none — the planner's own refusal when every candidate name is taken is today's behavior and is kept unchanged.
- REQ-5: IF a launch with `-a` starts in a folder whose git working tree top is the worktree that a card in state `done`, `withdrawn` or `folded` recorded as its reservation worktree, THEN the launcher shall refuse the launch with that card and its state named, and start nothing.
- REQ-6: When the launcher judges a holder session gone for the resume pick, it shall answer gone exactly when the early reclaim's launcher proof (`holder_launcher_proof`) answers gone for the same holder session and the same moment · failure: none — an unreadable liveness or launcher trace leaves the card unqualified, which REQ-2's skip path already covers.
- REQ-7: `session-register` shall record the caller's resolved configuration folder (`CLAUDE_CONFIG_DIR`, absolute) in every entry it writes.
- REQ-8: IF `session-register --lane-check` reads a lane whose recorded configuration folder differs from the caller's resolved folder, THEN the command shall name the mismatch in its answer and print one line that says messages cannot reach that lane.
- REQ-9: When a role launch (`-l` or `-a`) starts a host, the launcher shall have printed, before the host starts, one line that names the resolved configuration folder of the launch.
- REQ-10 (REQ-9): IF the configuration folder cannot be resolved, THEN the launcher shall print the reason in that line's place and go on with the launch.
- REQ-11: IF the launch is a dry run, THEN the launcher shall print the same plan including the resume pick and the configuration-folder line while making no folder, no file, no lock, and starting no host.

## Acceptance

- AC-1 (REQ-1): 정확히 하나의 자격 카드(예약 `held`, 보유자 런처 종료·이름 유효)가 있을 때 `-a`가 그 이름·세션 id·역할 형태로 이어받고, stderr에 카드·상태·이름 한 줄이 나와요 · verify: `cargo test --locked --offline --test launcher_resume_cli resume_pick::`
- AC-2 (REQ-2): 장부나 등록부를 못 읽으면 한 줄 안내 뒤 오늘의 후보 경로로 시작돼요 · verify: `cargo test --locked --offline --test launcher_resume_cli resume_pick::`
- AC-3 (REQ-3): 자격 카드가 둘이면 카드마다 한 줄(카드·상태·이름·id·정확한 명령)로 거절하고 아무것도 시작하지 않아요 · verify: `cargo test --locked --offline --test launcher_resume_cli resume_pick::`
- AC-4 (REQ-4): 자격 카드가 없으면 오늘 경로 그대로예요. 보유자가 살아 있는 카드는 제안되지 않아요 · verify: `cargo test --locked --offline --test launcher_resume_cli resume_pick::`
- AC-5 (REQ-5): done·withdrawn·folded 카드가 예약 기록한 워크트리에서 `-a`를 시작하면 카드·상태를 이름 대고 거절돼요. 다른 폴더는 그대로예요 · verify: `cargo test --locked --offline --test launcher_resume_cli resume_pick::`
- AC-6 (REQ-6): 같은 픽스처에서 런처의 gone 판정이 `holder_launcher_proof`의 답과 카드마다 같아요(임대가 남아 있어도 gone, 런처가 살아 있으면 not gone) · verify: `cargo test --locked --offline --test card card_resume_pick::`
- AC-7 (REQ-7): 새로 쓰인 등록 항목이 호출자의 설정 폴더(절대 경로)를 기록해요 · verify: `cargo test --locked --offline --test session_lane_check_cli config_dir::`
- AC-8 (REQ-8): 기록된 설정 폴더가 호출자와 다른 레인의 `--lane-check` 답에 불일치가 이름 대지고 "메시지가 닿지 않아요" 줄이 나와요. 같은 폴더·기록 없는 항목은 경고가 없어요 · verify: `cargo test --locked --offline --test session_lane_check_cli config_dir::`
- AC-9 (REQ-9, REQ-10, REQ-11): 역할 시작이 호스트 전에 설정 폴더 한 줄을 찍고, 못 풀면 이유를 그 자리에 찍고, dry-run은 이어받기 포함 계획을 찍으면서 아무것도 만들지 않아요 · verify: `cargo test --locked --offline --test launcher_role_flags config_folder::`

## Scope

- write: `.moai/specs/SPEC-20261209-lane-name-resume/spec.md`, `src/main.rs`, `src/session/machine_names.rs`, `src/card/resume_pick.rs`, `src/card/mod.rs`, `src/card/early_reclaim.rs`, `src/lane_registry.rs`, `src/ops/session_register.rs`, `tests/launcher_resume_cli.rs`, `tests/launcher_role_flags.rs`, `tests/session_lane_check_cli.rs`, `tests/session_registry_cli.rs`, `tests/card/card_resume_pick.rs`, `tests/card/main.rs`, `target/c901/`
- read_only: `src/session.rs`, `src/ledger/reservation.rs`, `src/home_workdir.rs`, `src/trailers.rs`
- forbidden: `src/hook_bash_boundary.rs`, `src/hook*`, `.claude/`, `src/help.rs`, `tools/repo_scans.json`, `skills/moai/references/source-manifest.json`

## Plan

1. 테스트 먼저: `tests/launcher_resume_cli.rs`의 `resume_pick` 모듈(AC-1~AC-5), `tests/card/card_resume_pick.rs`(AC-6), `tests/session_lane_check_cli.rs`의 `config_dir` 모듈(AC-7·AC-8), `tests/launcher_role_flags.rs`의 `config_folder` 모듈(AC-9). 소스를 바꾸기 전에 실패하는 것을 확인해요.
2. 근거 한 곳: `src/card/early_reclaim.rs`의 `holder_launcher_proof`에서 등록 임대 검사를 분리해 런처-종료 근거(생존 + 잠금 파일 존재)를 공용 함수로 두고, 기존 함수는 그 위에 임대 검사를 얹은 형태로 만들어요(REQ-6).
3. 자격 훑기: `src/card/resume_pick.rs`가 `held` 예약의 카드(active·review)를 훑어 보유자 근거·유효한 보유자 이름으로 자격을 판정하고, 없음·하나·둘 이상 세 갈래로 답해요.
4. 런처 조립: `src/session/machine_names.rs`와 `src/main.rs`에 done-워크트리 거절 → 자격 훑기(하나면 이어받기, 둘 이상이면 거절) → 오늘의 후보 경로 순으로 넣고, 역할 시작의 설정 폴더 한 줄과 dry-run 계획을 더해요.
5. 설정 폴더 기록·경고: `src/ops/session_register.rs`가 항목에 호출자의 `CLAUDE_CONFIG_DIR`(절대)을 적고, `src/lane_registry.rs`의 `lane_check`가 호출자 폴더와 비교해 답과 한 줄 경고를 내요.
6. `cargo fmt --all` 뒤 `moai check affected --card` 영수증, 가드 뮤턴트(러너 이름·자격 근거), READY.
7. 위험 경로 실측(리더 요청, READY 전): 임시 HOME과 임시 저장소에서 실제 `moai` 바이너리로 세 가지를 돌려요 — 끝난 레인 하나(자동 이어받기 한 줄), 끝난 레인 둘(목록 거절), done 카드 워크트리에서의 시작(거절). 결과는 SPEC Result에 적어요.

## Risks

- 런처가 장부·등록부를 더 읽어 시작이 느려져요. `held_lane_names`가 이미 같은 읽기를 하므로 규모는 비슷해요; 못 읽으면 오늘 경로로 돌아가요(REQ-2).
- 등록 임대가 남아 있어도 이어받기 때문에, `session-register --continue`가 살아 있는 임대 항목을 이어받아요(기존 동작, 내 세션 확인 절차 유지).
- done 워크트리 판정은 예약 기록에만 의존해요. 기록 없이 만들어진 워크트리는 거절하지 못해요(관찰로 남겨요).
- 설정 폴더를 기록하기 전의 옛 항목은 비교할 값이 없어 경고가 안 나와요(점진적으로 채워져요).

## Interview

- Q1: 예약자 세션을 "끝났다"고 보는 근거는 무엇인가요? → A: 런처 종료(잠금 파일이 있고 잠금이 풀림)면 충분하고 등록 임대는 보지 않는다 [기본값].
- Q2: 자격 카드가 둘 이상일 때 어떻게 하나요? → A: 목록과 정확한 명령을 보여 주고 거절한다 [기본값].
- Q3: done 워크트리 시작 거절을 어디에 적용하나요? → A: `-a`에만 적용한다 [기본값].
- Q4: 설정 폴더 표시·경고를 이 SPEC에 포함하나요? → A: 포함한다 [기본값].

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 자격 근거는 런처 종료(잠금 파일이 존재하고 잠금이 풀림)이고 등록 임대는 보지 않아요 | 사용자 선택(기본값), Q1. 재시작은 임대 4시간 안에 일어나므로 엄격 근거로는 오늘의 갈림을 막지 못해요. C-805 교훈(잠금 파일 이름이 아니라 세션 id로 판단)은 그대로 유지해요 | 공용 함수에 임대 검사를 다시 얹으면 엄격해져요 |
| D-2 | 하나면 자동 이어받기, 둘 이상이면 목록 거절이에요 | 사용자 선택(기본값), Q2. 한 레인 한 카드라 하나일 때가 흔한 재시작이에요 | 목록 거절을 항상 하게 바꿔요 |
| D-3 | done 워크트리 거절은 `-a`에만 적용해요 | 사용자 선택(기본값), Q3. 카드 기준 1이 `-a`를 말해요 | `-l`까지 넓혀요 |
| D-4 | 설정 폴더 표시·경고를 이 SPEC에 포함해요 | 사용자 선택(기본값), Q4. 리더 제안(docs/later.md 마지막 줄) | 별도 카드로 갈라요 |
| D-5 | 설정 폴더 한 줄은 `-l`과 `-a` 둘 다 찍어요 | 리더 제안 범위; 대칭이고 비용은 한 줄이에요 | `-a`만으로 좁혀요 |
| D-6 | 자동 이어받기 때 stderr에 카드·상태·이름 한 줄을 찍어요 | 조용한 동작 변화는 보여 주는 편이 안전해요 | 줄을 빼요 |

## Result

구현 레인(agent-rebekah)이 2026-12-09에 채웠어요. 감사가 다시 확인해요. 승인 digest(`sha256:44cd2c5f…`)는 그대로예요.

기준 `821d5987ac28`(통합 브랜치 NeXT 팁) 위 구현 커밋들, 마지막 검증 대상 head는 `3117d2852426`예요. `check affected --card`는
`result=PASS`(diff_check, fmt, ledger, clippy, windows_clippy, test 모두 exit 0, `selection=card`, 앞 실행(check-affected-37717526d013)의
재사용과 안 돌린 slow 그룹 재실행 포함)이고 영수증은 `target/check-affected-3117d2852426/summary.txt`예요.

- AC-1: met — `resume_pick::one_qualifying_card_is_resumed_with_its_name_and_session`와 `resume_pick::a_real_launch_resumes_the_qualifying_card` OK(이름·세션 id·역할 형태 유지, stderr 한 줄, 실제 실행의 대행 호스트가 `--resume <id>`를 받아요)
- AC-2: met — `resume_pick::an_unreadable_ledger_skips_the_pick_and_names_it`와 `resume_pick::an_unreadable_registry_skips_the_pick_and_names_it` OK
- AC-3: met — `resume_pick::two_qualifying_cards_are_listed_and_nothing_starts` OK(카드마다 한 줄, 정확한 명령, 아무것도 시작 안 함)
- AC-4: met — `resume_pick::an_alive_holder_is_never_offered_and_todays_path_runs`와 `resume_pick::a_session_registered_without_a_launcher_is_never_offered` OK
- AC-5: met — `resume_pick::a_start_in_a_done_cards_worktree_is_refused_and_another_folder_starts`와 withdrawn·folded 변형 둘 OK
- AC-6: met — `card_resume_pick::the_pick_answers_one_where_the_launcher_exit_proof_answers_gone` 등 4개 OK(공용 근거 `holder_launcher_exit_proof` 한 곳 — REQ-6)
- AC-7: met — `config_dir::ac7_a_new_entry_records_the_callers_config_folder` OK
- AC-8: met — `config_dir::ac8_a_lane_check_names_a_config_folder_mismatch` OK("메시지가 닿지 않아요" 줄 포함)
- AC-9: met — `config_folder::` 4개 OK(호스트 전 설정 폴더 한 줄, 이유 표시, dry-run 무생성)

가드 뮤턴트(코드 하나를 빼고 해당 대상을 돌려요, 모두 테스트가 잡았어요):

- guard-mutant: a_start_in_a_done_cards_worktree_is_refused_and_another_folder_starts, a_start_in_a_withdrawn_cards_worktree_is_refused, a_start_in_a_folded_cards_worktree_is_refused | `finished_worktree_conflict`이 none만 답함 | exit 101
- guard-mutant: two_qualifying_cards_are_listed_and_nothing_starts | `scan`의 Many 갈래가 None을 답함 | exit 101
- guard-mutant: a_session_register_only_session_never_qualifies | `holder_launcher_exit_proof`의 live-file 관문 제거 | exit 101
- guard-mutant: ac8_a_lane_check_names_a_config_folder_mismatch | `lane_check`가 불일치를 붙이지 않음 | exit 101
- guard-mutant: a_role_launch_prints_the_resolved_config_folder, a_dry_run_prints_the_plan_and_makes_nothing | 설정 폴더 줄을 찍지 않음 | exit 101
- guard-mutant: ac7_a_new_entry_records_the_callers_config_folder, ac8_a_lane_check_names_a_config_folder_mismatch | `register_with`가 config_dir을 기록하지 않음 | exit 101

스크립트·로그는 `target/c901/mut1..6.{sh,diff,log,out}`이에요. mut5의 첫 시도는 sed가 적용되지 않아 exit 0이었고 패턴을 고쳐 재실행했어요.

위험 경로: 런처의 위험 동작(호스트 프로세스 시작)은 임시 HOME·임시 저장소에서 실제 `moai` 바이너리로 돈 세 테스트가 그대로 실측해요 —
끝난 레인 하나(`a_real_launch_resumes_the_qualifying_card`: 대행 claude가 실제로 시작돼 argv를 기록), 끝난 레인 둘(`two_qualifying_cards_are_listed_and_nothing_starts`:
거절, args_log 없음), done 워크트리(`a_start_in_a_done_cards_worktree_is_refused_and_another_folder_starts`: 거절, args_log 없음).

검사가 잡아 고친 것 세 가지: clippy 한 건(`let…else`→`?`, 커밋 1e4d73ca09), REQ-10 문구 편집의 원복(승인 digest 검사 — REQ 본문은 승인 후
불변, 커밋 37717526d0), REQ-7의 상시 `config_dir` 키가 깬 등록 핀 한 건(tests/session_registry_cli.rs, Scope·예약 확장, 커밋 3117d28524).

남은 것·한계: `src/ops/session_register.rs`·`src/session.rs`·`src/session/machine_names.rs`는 최종 구현에서 손대지 않았어요(REQ-7·8은
lane_registry의 register_with·lane_check에서 해결). 전체 cargo test는 카드 체크의 card 세트만 돌았고 Windows·Linux 실행은 없어요
(windows_clippy만 통과). 설정 폴더 기록 전의 옛 항목은 경고가 없어요. 런처가 장부·등록부를 읽는 시간은 시작에 더해져요(못 읽으면 오늘
경로 — REQ-2).
