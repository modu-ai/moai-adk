---
id: SPEC-20261212-lane-resume-new-name
title: "A resumed lane whose old name another project owns resumes under a new name"
status: approved
revision: 1
created: 2026-12-12
approval: {by: user, at: 2026-12-12, basis: "사용자가 리더 채팅의 승인 질문에서 '승인 (Recommended)'을 골랐어요(USER-DECISION 노트 14745, 결정 로그 253행), D-1~D-3 기본값", digest: "sha256:aecee2a591a57067e94115c93604f48b0404ee81c936356b2e691da607794499"}
---

# A resumed lane whose old name another project owns resumes under a new name

## Intent

다른 프로젝트(FINPC의 fortune-factory)에서 끝난 레인 `agent-joseph`를 `moai cc -a`로 이어받으려 하면 "agent-joseph is already held by a session of project fortune-factory"로 멈춰요. 레인 이름은 이 컴퓨터에서 하나이고 처음 쓴 프로젝트가 영구 소유하는데(SPEC-20261127-launcher-session-names, SPEC-20261210-launcher-name-ownership), 이어받기가 장부나 등록부에 남은 옛 이름을 그대로 쓰기 때문이에요. 이름은 라벨이고 카드 예약이 소유라서(SPEC-20261210-launcher-name-ownership D-5), 같은 세션 id와 같은 예약으로 새 이름을 골라 이어받으면 사람이 이름을 직접 지을 필요가 없어요.

## Docs

`moai cc -a`나 `moai cc -a -r <세션 id>`로 끝난 레인을 이어받을 때, 옛 이름을 다른 프로젝트가 소유했거나 다른 런처가 지금 쥐고 있으면 런처가 거절하지 않고 새 레인 이름을 골라 같은 대화를 이어받아요. 화면에는 한 줄이 나와요. 카드 예약은 그대로이고 등록부의 이름만 바뀌어요. `--name`을 직접 준 경우와 리더(`-l`)는 이전처럼 거절돼요. 개념: 세션 이름은 기계 전체 잠금과 소유 기록으로 지켜지고, 레인의 주인은 카드 예약이에요.

예:

```
$ moai cc -a
moai: resuming agent-joseph (session 23639551…, card review) from its ended session
moai: agent-joseph is held by project fortune-factory; resuming as agent-priscilla (the card reservation stays)
```

## Non-goals

- 사용자가 `--name`(또는 `-n`)을 직접 준 경우와 리더(`-l`)의 거절 문구·동작은 바뀌지 않아요(SPEC-20261210-launcher-name-ownership REQ-8, REQ-11).
- 소유 기록의 해제·이전은 하지 않아요. 이 SPEC은 소유 기록과 잠금 파일을 새로 만들거나 지우는 일 말고는 바꾸지 않아요.
- `-r <레인 이름>` 약식은 세션 id를 모르는 이어받기라 바뀌지 않아요. 고른 방법(`-r`, `-c`)이 대화를 가리키지 못하는 경우도 그대로예요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a `-a` launch resumes a conversation by its session id and takes the old name from the card ledger or the session registry, and that name is owned by another project or held by another launcher, the launcher shall start the host with the same resume id under a new name that the lane planner picks.
- REQ-2 (REQ-1): IF the planner finds no free name, THEN the launcher shall refuse with its used-up message and start nothing.
- REQ-3: The launcher shall change only the registry name of the resumed conversation in that case and leave the card reservation and its holder session as they are.
- REQ-4: When the launcher resumes under a new name, it shall print one stderr line that names the old name, the project or session that holds it, the new name and that the card reservation stays · failure: none — the line is information only and the launch goes on without it.
- REQ-5: A name the caller gave with `--name` or `-n`, the leader name of `-l`, and a resume by a lane name instead of a session id shall keep their present refusal text and behavior.
- REQ-6: When the launch is a dry run, the launcher shall print the same plan and line while renaming no registry entry and making no lock or file · failure: none — a dry run only reads.

## Acceptance

- AC-1 (REQ-1, REQ-3): 옛 이름을 다른 프로젝트가 소유한 끝난 레인을 이어받으면 같은 세션 id가 새 이름으로 이어받아지고 등록부 이름만 바뀌며 카드 예약 보유자는 그대로이고, `card check`가 새 이름에서도 통과해요(던져 버릴 HOME의 CLI 테스트) · verify: `cargo test --locked --offline --test launcher_resume_cli new_name_resume::`
- AC-2 (REQ-1): 옛 이름을 다른 런처가 지금 쥐고 있을 때도 같은 방식으로 새 이름으로 이어받아요 · verify: `cargo test --locked --offline --test launcher_resume_cli new_name_resume::`
- AC-3 (REQ-5): `--name`을 준 경우, 레인 이름으로 이어받기, 리더의 거절 문구·동작은 기존 테스트 그대로 통과해요 · verify: `cargo test --locked --offline --test launcher_resume_cli`
- AC-4 (REQ-4): stderr 한 줄이 옛 이름, 쥔 프로젝트, 새 이름, 예약 유지를 말해요 · verify: `cargo test --locked --offline --test launcher_resume_cli new_name_resume::`
- AC-5 (REQ-2, REQ-6): 쓸 수 있는 새 이름이 없으면 사용 소진 문구로 거절되고, dry-run은 같은 계획과 줄을 찍으면서 등록부를 바꾸지 않아요 · verify: `cargo test --locked --offline --test launcher_resume_cli new_name_resume::`
- AC-6 (REQ-1): 새 이름을 고르는 규칙의 단위 경로가 소유·잠금으로 거절된 이름만 새 이름으로 바꿔요 · verify: `cargo test --locked --offline --test launcher_machine_names_cli plan_resumed`

## Scope

- write: `.moai/specs/SPEC-20261212-lane-resume-new-name/spec.md`, `src/main.rs`, `src/session/machine_names.rs`, `src/card/resume_pick.rs`, `tests/launcher_resume_cli.rs`, `tests/launcher_machine_names_cli.rs`, `tests/card/card_resume_pick.rs`
- read_only: `src/session.rs`, `src/lane_registry.rs`, `src/home_workdir.rs`, `src/home_write.rs`
- forbidden: `.github/workflows/`, `src/hook*`, 사용자의 홈 상태·호스트 설정 폴더(테스트는 임시 HOME만), 테스트 skip과 게이트 완화

## Plan

1. 테스트 먼저: `tests/launcher_resume_cli.rs`에 `new_name_resume` 모듈(AC-1~AC-5), 단위 테스트(AC-6)를 더하고 소스를 바꾸기 전에 실패하는 것을 확인해요.
2. `src/session/machine_names.rs`: 이어받기 이름 계획 함수. 옛 이름이 소유·잠금으로 거절되면 `plan_lane`으로 새 이름을 고르고 옛 이름과 쥔 쪽을 함께 돌려줘요.
3. `src/main.rs`: 이어받기로 유도된 이름(자동 고르기, `-r <id>`)만 이 함수로 계획하고, 바뀌면 등록부 이름을 바꿔(`--dry-run`은 바꾸지 않아요) stderr 한 줄을 찍어요. `--name`·`-l`·레인 이름 이어받기 경로는 건드리지 않아요.
4. `cargo fmt --all` 뒤 `moai check affected --card` 체크 결과, 가드 뮤턴트, READY.

## Risks

- 등록부 이름을 바꾼 뒤 이름 선점 경쟁으로 대안 이름을 쓰게 되면 등록부와 실행 이름이 어긋날 수 있어요(기존 REQ-10 경로와 같은 한계). 레인의 다음 `session-register`가 자기 이름으로 맞춰요.
- 이름이 바뀌어 이전 대화를 이름으로 찾던 사람이 헷갈릴 수 있어요. 그래서 한 줄을 반드시 찍어요(REQ-4).

## Interview

- Q1: SPEC-20261212-lane-resume-new-name rev 1을 승인하나요? → A: 승인(사용자가 리더 채팅에서 '승인 (Recommended)'을 골랐고, 리더 USER-DECISION 노트 14745가 digest를 직접 읽어 확인했으며, 레인이 이 블록을 옮겨 적음).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 새 SPEC으로 쓰고 세 SPEC은 고치지 않아요 | 세 SPEC은 승인된 상태이고 REQ 본문은 승인 후 불변이에요. 이 동작은 둘 모두를 더하는 새 요구예요 | 세 SPEC에 개정 REQ를 더해요 |
| D-2 | `-r <레인 이름>` 약식은 바꾸지 않아요 | 그 입력은 호스트가 이름으로 이어받는 길이라 새 이름으로는 같은 대화를 못 찾아요 | 세션 id를 등록부에서 찾아 같은 처리를 해요 |
| D-3 | 새 이름은 `plan_lane`의 시드 후보에서 골라요 | 사용자 결정 252(방법 A)가 plan_lane을 말해요 | 사용자가 이름을 직접 주도록 거절을 유지해요 |

## Result

구현 레인(agent-solomon)이 2026-12-12에 채웠어요. 승인 digest는 승인 블록이 들어올 때 그대로 두어요.

기준 `77c2efc5dbd3`(통합 브랜치 NeXT 팁) 위 커밋 하나예요. 테스트를 먼저 썼고 소스를 바꾸기 전에 다섯 개가 실패하는 것을 봤어요(기존 동작을 지키는 한 개는 통과).

- AC-1: met — `resume_pick::new_name_resume::a_name_owned_by_another_project_is_resumed_under_a_new_name`와 `a_resume_by_id_moves_to_a_new_name_too` OK(같은 세션 id가 새 이름으로 `--resume`되고, 등록부 이름만 바뀌고, 카드 예약 보유자는 그대로이고, `card check`가 새 이름에서도 통과)
- AC-2: met — `a_name_held_by_another_launcher_is_resumed_under_a_new_name` OK(다른 런처가 쥔 이름도 같은 방식)
- AC-3: met — `an_explicit_name_keeps_todays_refusal`와 `launcher_resume_cli`·`launcher_machine_names_cli`의 기존 테스트 전부 OK(`--name`의 거절 문구·동작, `-l`, 레인 이름 이어받기는 그대로)
- AC-4: met — 위 두 테스트가 한 줄에 옛 이름, 쥔 프로젝트, 새 이름, "reservation"이 모두 들어 있음을 확인
- AC-5: met — `no_free_name_refuses_and_starts_nothing`(사용 소진 문구, 아무것도 시작 안 함, 등록부 그대로)와 `a_dry_run_plans_the_new_name_and_changes_nothing`(같은 계획과 줄, 등록부·잠금 폴더 그대로)
- AC-6: met — `launcher_machine_names_cli::plan_resumed_moves_only_a_refused_name`(자유 이름은 그대로, 소유된 이름만 첫 후보로, 소유된 후보는 건너뛰기, 후보가 없으면 거절)

가드 뮤턴트(코드 하나를 빼고 해당 테스트를 돌렸고 모두 잡혔어요): 이어받기 이름 계획 갈래를 끄면 AC-1 테스트가 exit 101, 등록부 이름 바꾸기를 이름이 옮겨졌을 때 빼면 AC-1 테스트가 exit 101, 등록부 이름 바꾸기의 dry-run 가드를 빼면 dry-run 테스트가 exit 101, 호출자가 준 이름도 같은 계획으로 보내면 거절 유지 테스트가 exit 101이에요. 스크립트와 로그는 `target/c1019_mut.sh`, `target/c1019_m*.log`예요.

남은 것·한계: Windows·Linux 실행은 없어요. 이름 선점 경쟁으로 대안 이름을 쓰게 되면 등록부와 실행 이름이 어긋날 수 있어요(Risks에 적음). 소유 기록·잠금 파일은 새 이름의 claim이 지금 규칙대로 만들 뿐 다른 것은 만들거나 지우지 않아요.
