---
id: SPEC-20261215-config-models
title: "moai keeps a leader and an agent model per tool, and moai config models changes them"
status: approved
revision: 1
created: 2026-12-15
approval:
  by: user
  at: 2026-12-15
  basis: "원장 노트 15356(리더 기록, 결정 로그 354): 사용자가 리더 채팅에서 D-2 리더에만 쓰기(기본안 B), D-3·D-4·D-5 기본안 A를 골랐고 그 선택으로 이 SPEC을 승인했어요. 승인 대상 head 는 d93875df7a1f2c39081300ea24662feb7ab22e89 예요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었어요."
  digest: "sha256:5efb7fff1a679650a2f797e10603d3069d5096763b9953d83922031edfa12d5e"
---

# moai keeps a leader and an agent model per tool, and moai config models changes them

## Intent

사용자 지시예요(2026-12-15 11:35 KST, 리더 채팅, 결정 로그 350): "moai-adk 설치시 리더/에이전트 모델/effort 설정하도록 하고 moai update시 설정했던 내용 그대로 사용 혹은 재설정을 물어 보도록 해서 변경을 하도록 하자." 설치 뒤에 바꾸는 명령으로는 `moai config models` 추가를 골랐어요. `moai cc`·`moai glm` 으로 조정 창과 레인을 여는 사람이 대상이에요.

2026-12-15 에 NeXT `7c91c15ad0` 의 코드와 설치본 `4.2651.0`(커밋 `198345e789`)의 dry-run 으로 확인한 지금 동작이에요:

- `moai update` 는 도구마다 값 하나(`launcher.models.<tool>` = `{model, effort}`)만 저장해요. 저장할 때 `leader`·`agent` 항목은 지워요.
- `-l` 과 역할 없는 실행은 그 값을 읽고, 없으면 `opus`·`medium` 이에요.
- `-a` 는 `launcher.models.<tool>.agent` 를 읽고, 없으면 agent 기본 행(`claude-sonnet-5-5`·`high`, `zai/glm-5.3-flash`·`max`)이에요. 평평한 값은 읽지 않아요. 저장값이 `claude-opus-5-5`·`medium` 인 머신에서 `moai cc -a --dry-run` 은 `claude-sonnet-5-5`·`high` 를 넘겼어요.
- 그래서 지금은 화면에서 에이전트 값을 정할 방법이 없어요. 카드 본문의 "`-l` 과 `-a` 가 같은 값으로 떠요" 는 이 확인과 달라요.
- `moai update` 는 저장값을 기본값으로 보여 줄 뿐 "그대로 쓸지"를 먼저 묻지 않고, 바꾸는 전용 명령은 없어요.

## Docs

- 처음 설정할 때 `moai update` 가 도구마다 리더와 에이전트의 모델·effort 를 따로 물어요.
- 저장값이 있으면 다음 `moai update` 는 값을 보여 주고 "그대로 쓰기(기본) / 다시 정하기"를 물어요.
- `moai cc|glm -l` 과 역할 없는 실행은 리더 값을, `-a` 는 에이전트 값을 써요. `--model`·`--effort` 는 저장값보다 먼저예요.
- `moai config models` 는 지금 값을 보여 줘요. 바꿀 때 예: `moai config models --tool claude --agent claude-sonnet-5-5:high`. 되돌릴 때는 출력의 receipt 로 `moai models-revert` 를 써요.
- 속하는 개념: 론처 모델 설정.

## Non-goals

- 모델 표, 기본값, effort 목록, glm 별칭 환경 변수 변경.
- `launcher.role_access`, advisor, glm 키 질문의 동작 변경.
- 에이전트마다 다른 값(레인별 설정)과 프로젝트별 설정.
- 터미널이 없는 실행과 `--confirm` 실행에서 질문하기.

## Requirements

- REQ-1: While a saved entry `launcher.models.<tool>.<role>` exists, the launcher shall take model and effort from the `agent` entry for `-a` and from the `leader` entry for `-l` and a launch without a role flag, with a given `--model` or `--effort` taken first.
- REQ-2: While neither a role entry nor a flat entry applies to a role, the launcher shall pass the default of that role (`opus`·`medium` for the leader, the agent row for the agent).
- REQ-3: While `launcher.models.<tool>` holds a flat `model` and `effort`, the launcher shall use it for a role that has no role entry, as D-2 decides.
- REQ-4: When a saved entry of the launched tool is outside the support table, the launcher shall refuse the launch.
- REQ-5 (REQ-4): IF a launch is refused for a saved entry, THEN the launcher shall name only the key path and start nothing.
- REQ-6: When `moai update` asks on a terminal and no model is saved, the model step shall ask model and effort for the leader and for the agent of each picked tool and save both as role entries.
- REQ-7 (REQ-6, REQ-8, REQ-10): IF input ends, an answer stays invalid or the save is not confirmed, THEN the model step shall leave the settings file unchanged.
- REQ-8: When `moai update` asks on a terminal and a model is saved, the model step shall show each tool's leader and agent values and ask keep (default) or set again before any model question.
- REQ-9: While no flag and no `--ask` is given, `moai config models` shall print each tool's leader and agent model, effort and source without writing.
- REQ-10: When `moai config models` gets `--tool` with `--leader`, `--agent` or both as `<model>:<effort>`, or gets `--ask` on a terminal, it shall save role entries through the same receipt and digest apply as `moai update`, keeping the value of a role that was not named.
- REQ-11 (REQ-10): IF the tool, model, effort or format is not supported, or `--ask` has no terminal, THEN `moai config models` shall refuse without writing.
- REQ-12: While a save replaces a flat entry, the save shall write `leader` and `agent` entries in its place and print a receipt id that `moai models-revert` accepts.

## Acceptance

- AC-1 (REQ-1): 리더와 에이전트 저장값이 다를 때 `cc`·`glm` 의 `-l`·무역할 dry-run 은 리더 값을, `-a` 는 에이전트 값을 담고, 준 `--model`·`--effort` 가 먼저예요 · verify: `cargo nextest run --locked --offline --test role_models_config -E 'test(each_role_reads_its_own_saved_entry)'`
- AC-2 (REQ-2): 저장값이 없으면 리더는 `opus`·`medium`, 에이전트는 agent 행이에요 · verify: `cargo nextest run --locked --offline --test role_models_config -E 'test(a_role_without_a_saved_entry_takes_its_default)'`
- AC-3 (REQ-3): 평평한 옛 값만 있을 때 두 역할의 dry-run 이 D-2 대로이고, 파일은 바뀌지 않아요 · verify: `cargo nextest run --locked --offline --test role_models_config -E 'test(a_flat_entry_serves_the_roles_d2_names)'`
- AC-4 (REQ-4, REQ-5): 지원하지 않는 역할 항목이 있으면 `-l`·무역할·`-a` 모두 키 경로만 말하고 거절해요 · verify: `cargo nextest run --locked --offline --test role_models_config -E 'test(a_broken_role_entry_refuses_the_launch_by_key_path)'`
- AC-5 (REQ-6): 첫 설정 화면에서 도구마다 리더와 에이전트를 따로 묻고 두 역할 항목이 저장돼요 · verify: `cargo nextest run --locked --offline --test role_models_config -E 'test(first_setup_asks_and_saves_both_roles)'`
- AC-6 (REQ-7): 질문 중간의 입력 종료, 저장 거절에서 파일이 바이트 그대로예요 · verify: `cargo nextest run --locked --offline --test role_models_config -E 'test(a_cancelled_or_declined_step_writes_nothing)'`
- AC-7 (REQ-8): 저장값이 있으면 값을 보여 주고 Enter 만 치면 아무것도 쓰지 않고 끝나며, 다시 정하기는 저장값을 기본으로 역할별 질문을 해요 · verify: `cargo nextest run --locked --offline --test role_models_config -E 'test(a_saved_setup_is_kept_on_enter_or_asked_again)'`
- AC-8 (REQ-9): 인수 없는 `moai config models` 가 두 도구의 역할별 값과 출처를 내고 파일을 만들거나 바꾸지 않아요 · verify: `cargo nextest run --locked --offline --test role_models_config -E 'test(config_models_shows_values_and_writes_nothing)'`
- AC-9 (REQ-10): `--tool claude --agent …` 는 agent 만 바꾸고 leader 와 다른 키를 지켜요 · verify: `cargo nextest run --locked --offline --test role_models_config -E 'test(config_models_sets_one_role_and_keeps_the_other)'`
- AC-10 (REQ-11): 틀린 도구·모델·effort·형식, 터미널 없는 `--ask` 는 거절하고 파일이 그대로예요 · verify: `cargo nextest run --locked --offline --test role_models_config -E 'test(config_models_refuses_without_writing)'`
- AC-11 (REQ-12): 평평한 파일을 저장하면 역할 항목 두 개로 바뀌고, `models-revert` 가 저장 전 바이트를 되돌려요 · verify: `cargo nextest run --locked --offline --test role_models_config -E 'test(a_save_moves_a_flat_entry_and_reverts_byte_for_byte)'`

## Scope

- write: `.moai/specs/SPEC-20261215-config-models/`, `src/model_effort_settings.rs`, `src/model_effort_questions.rs`, `src/update_models.rs`, `src/update.rs`, `src/session.rs`, `src/help.rs`, `src/ops/config.rs`, `tests/role_models_config.rs`, `tests/model_effort_settings.rs`, `tests/model_effort_questions.rs`, `tests/model_defaults_one_table.rs`, `tests/update_model_pick.rs`, `tests/update_model_step_reachable.rs`, `tests/update_model_step_reachable_tty.rs`, `tests/launcher_reads_models.rs`, `tests/launcher_retire_role_flags.rs`, `tests/launcher_role_flags.rs`, `tests/omp_launcher_removed.rs`, `tests/launcher_settings_receipt.rs`, `tests/update_command_cli.rs`, `tests/update_first_run_access_cli.rs`, `tests/models_revert_cli.rs`, `tests/participation_cli.rs`, `tests/home_write_cli.rs`
- 공유 파일(도움말 골든 파일 `tests/fixtures/help/` 등)은 `card line-lease` 로만 써요.
- read-only: `src/home_write.rs`, `src/key_vault.rs`, `src/ops/models_revert.rs`
- forbidden: `docs-site/`

## Plan

1. AC-1~AC-11 의 테스트를 먼저 쓰고 실패를 기록해요.
2. 설정 모듈에 역할별 읽기·쓰기를 두고 론처의 `-l`·무역할·`-a` 를 한 경로로 모아요.
3. 질문 화면에 역할별 질문과 keep/set again 질문을 더해요.
4. `src/ops/config.rs` 에 `config models` 를 더해요(`build.rs` 가 자동 등록).
5. 노트, 도움말, 문서 글을 고치고 옛 "평평한 값 하나" 테스트를 새 동작으로 바꿔요.

## Risks

- 테스트는 임시 HOME 에서만 돌고 실제 홈의 설정은 건드리지 않아요.
- 저장값이 있는 머신에서 D-2 A 를 고르면 `-a` 레인의 모델이 바뀌어 비용이 달라져요. 실행 노트가 읽은 키 경로를 말해 알아챌 수 있어요.
- `SPEC-20261124-launcher-retire-role-flags` 이전에 저장해 남아 있는 `leader`·`agent` 항목이 다시 읽혀요.
- 새 버전이 저장한 역할 항목만 있는 파일을 옛 `moai` 로 띄우면 리더·무역할 실행은 기본값이에요(거절하지 않아요). 코드로 읽었고 실행해 보지 않았어요.
- 도구 둘을 모두 고르면 질문이 늘어요(도구당 네 개).
- `src/help.rs`, `src/update.rs` 는 다른 작업과 겹칠 수 있어요.

## Interview

- Q1: 설치 뒤에 값을 바꾸는 설정 명령을 둘까요? → A: `moai config models` 추가(권장안). 결정 로그 350.
- Q2: 평평한 옛 값을 누가 쓰나요, D-3~D-5는 어떻게 할까요? -> A: D-2는 B(리더에만), D-3·D-4·D-5는 기본안 A (원장 노트 15356, 결정 로그 354).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 역할별 항목 `launcher.models.<tool>.leader`·`.agent` 를 다시 읽고 써요. `SPEC-20261124-launcher-retire-role-flags` 의 D-2(도구당 항목 하나, 역할 항목은 읽지 않음)를 대신해요 | 사용자 지시(결정 로그 350). 그때의 이유(론처가 역할을 모름)는 `-l`·`-a` 가 돌아와 없어졌어요 | 평평한 항목으로 되돌려요 |
| D-2 | **제안, 기본안 B.** B: 평평한 옛 값은 리더(무역할 포함)만 쓰고, 에이전트는 지금처럼 agent 항목이나 기본 행을 써요. 저장할 때 `leader` = 옛 값, `agent` = 지금 쓰이는 에이전트 값이에요. A(카드 4번): 평평한 값을 두 역할에 써요 | 평평한 값은 지금 `-a` 에 가지 않아요. A 는 사용자가 정하지 않은 채 레인 모델을 바꿔요(예: `sonnet`·`high` → `opus`·`medium`). B 를 고르면 카드 criterion 4 의 글을 고쳐야 해요 | 다른 안으로 바꿔요 |
| D-3 | **제안, 기본안 A.** A: 남아 있는 옛 역할 항목도 저장값으로 읽고, 평평한 값보다 먼저예요. B: 새로 저장하기 전까지 무시해요 | 지원 표 안의 값은 사용자가 고른 값이고 `-a` 는 지금도 `agent` 항목을 읽어요 | B 로 바꿔요 |
| D-4 | **제안, 기본안 A.** A: 터미널의 `moai update` 마다 keep/set again 을 물어요. B: 지금처럼 파일이 바뀐 update 에서만 모델 단계를 열어요 | 사용자 지시 "moai update시 … 물어 보도록". Enter 한 번이면 끝나요 | 여는 조건을 되돌려요 |
| D-5 | **제안, 기본안 A.** A: `moai config models` 에 값을 인수로 주면 바로 저장하고 전후 값과 receipt 를 출력해요. B: 미리보기만 내고 `--confirm <digest>` 를 다시 받아요 | 사용자가 값을 직접 적었고 `models-revert` 로 되돌려요. 카드 본문의 "바로 바꿔요" | 확인 단계를 더해요 |

## Result

커밋 다섯 개(`e2153b0298`, `1079ff76f3`, `6d04d34bd6`, `9f58215bb6`, `f210313dbd`)가 담아요. 아래 증거는 `tests/role_models_config.rs` 의 테스트 이름과 `target/c1105-*.log` 를 읽어 확인했어요. 로그 중 Orca 재시작(15:17)에 끊긴 것은 쓰지 않았어요.

- AC-1 met — `each_role_reads_its_own_saved_entry`: `target/c1105-run.log` 의 64/64 실행에서 PASS (`e2153b0298` 이 론처 읽기를 역할별로 바꿔요)
- AC-2 met — `a_role_without_a_saved_entry_takes_its_default`: 같은 실행에서 PASS
- AC-3 met — `a_flat_entry_serves_the_roles_d2_names`: 같은 실행에서 PASS
- AC-4 met — `a_broken_role_entry_refuses_the_launch_by_key_path`: 같은 실행에서 PASS. 다른 도구의 깨진 항목은 에이전트 실행만 막는 `another_tools_broken_entry_refuses_only_an_agent_launch` 도 PASS
- AC-5 met — `first_setup_asks_and_saves_both_roles`: 같은 실행에서 PASS (`1079ff76f3`)
- AC-6 met — `a_cancelled_or_declined_step_writes_nothing`: 같은 실행에서 PASS
- AC-7 met — `a_saved_setup_is_kept_on_enter_or_asked_again`: 같은 실행에서 PASS
- AC-8 met — `config_models_shows_values_and_writes_nothing`: 같은 실행에서 PASS (`9f58215bb6`)
- AC-9 met — `config_models_sets_one_role_and_keeps_the_other`: 같은 실행에서 PASS
- AC-10 met — `config_models_refuses_without_writing`: 같은 실행에서 PASS. 단 `--ask` 는 터미널 없는 거절 경로만 테스트했고, 터미널에서 실제로 묻는 `--ask` 경로는 테스트하지 않았어요
- AC-11 met — `a_save_moves_a_flat_entry_and_reverts_byte_for_byte`: 같은 실행에서 PASS

바뀐 경로
- 코드: `src/model_effort_questions.rs`, `src/model_effort_settings.rs`, `src/session.rs`, `src/update.rs`, `src/update_models.rs`, `src/ops/config.rs`
- 테스트: `tests/role_models_config.rs`(새 파일), `tests/launcher_reads_models.rs`, `tests/launcher_retire_role_flags.rs`, `tests/launcher_role_flags.rs`, `tests/model_defaults_one_table.rs`, `tests/model_effort_questions.rs`, `tests/update_model_pick.rs`, `tests/update_model_step_reachable_tty.rs`, `tests/home_write_cli.rs`, `tests/launcher_settings_receipt.rs`, `tests/models_revert_cli.rs`, `tests/participation_cli.rs`, `tests/update_command_cli.rs`, `tests/update_first_run_access_cli.rs`, `tests/home_write_scan.rs`
- 문서: 이 SPEC

실행한 검사
- `target/c1105-run.log` (15:17 재시작 뒤, 16:05): role_models_config, models_revert_cli, update_model_pick, update_command_cli — 64 tests run: 64 passed, 0 skipped, 종료 0. role_models_config 12개 전부 PASS
- `target/c1105-run3.log`: 옛 CLI 테스트 여섯 target — 116 tests run: 116 passed, 종료 0
- `target/c1105-clippy.log`: clippy 종료 0 (구현자 보고: lib, bins, role_models_config)
- 구현자 보고(로그 없이 확인 못 함): 1단계 6개 target 80/80, `home_write_scan` 37/37

실행하지 않은 검사
- `moai check affected --card` 영수증: not_run — 부모가 READY 때 한 번 실행해요
- 터미널에서 `moai config models --ask` 가 실제로 묻는 경로: not_run — 터미널 없는 거절만 테스트했어요
- Windows·Linux 결과: not_run — Mac 에서만 실행했어요

알려진 틈
- 이 Result 는 테스트 이름과 로그를 읽어 쓴 것이고, 구현 코드를 줄 단위로 다시 읽지는 않았어요. 독립 감사가 그 몫이에요.
