---
id: SPEC-20261201-launcher-role-defaults
title: "moai cc|glm 의 기본 effort 를 leader medium 으로 바꿔요"
status: approved
revision: 1
created: 2026-12-01
approval:
  by: user
  at: 2026-12-01
  basis: "원장 노트 11807(리더 기록): 사용자가 리더 세션의 질문 도구에서 답했어요. Q1 에 해당하는 질문에 '(가) 지시대로 medium (추천)', 이어서 '… SPEC-20261201-launcher-role-defaults 개정 1(digest sha256:afeb2645…6c9379)을 위 질문의 추천안 (가)의 글 그대로 승인할까요?' 질문에 '이 digest로 승인 (추천)'. 승인 질문은 GLM leader 기본 effort 를 medium 으로 바꾸는 것, leader 두 행을 medium 으로 바꾸는 것, 안내 문구·문서·결정 로그·CLAUDE.md 31번째 줄을 맞추는 것을 말했어요. 승인 대상 head 는 85b0bbf5bcf4a0cbac2587023fc21de73b362798 이에요. D-2·D-3 은 질문에 따로 적히지 않았고 승인 digest 가 담아요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:afeb2645cb09268cafc083c7d386c9c8b2a091b13df6ecec4c55ef70fd6c9379"
---

# moai cc|glm 의 기본 effort 를 leader medium 으로 바꿔요

## Intent

사용자 지시예요(2026-11-30T21:47Z, 리더 세션, 원문): "leader: opus 5.5 medium, glm-5.4 medium, agent: sonnet 5.5 high, glm-5.3-flash max 로 기본 moai cc/glm 모델/effort 값으로 변경해라." `moai cc` 와 `moai glm` 으로 조정 창과 레인을 여는 사람이 읽어요.

2026-11-30 에 읽은 코드(NeXT `6ccda9eef1`):

- 저장된 선택과 `--model`·`--effort` 가 없는 실행(역할 없음과 `-l`)은 `src/model_effort_settings.rs` 의 `launcher_default` 를 써요: 모델 `opus`, effort 는 `claude` 가 `medium`, `glm` 이 `high` 예요.
- `-a` 와 옛 `session --role` 은 `default_choice` 의 역할 행을 써요. leader 행은 `claude-opus-5-5`·`high`, `zai/glm-5.4[1m]`·`high` 이고, agent 행은 `claude-sonnet-5-5`·`high`, `zai/glm-5.3-flash`·`max` 예요. agent 행은 이미 지시한 값이에요.
- glm 지원 표의 모든 행은 effort 가 `low`·`high`·`max` 셋이에요.

`glm-5.4` 의 `medium` 에 대해 읽은 공식 문서:

- z.ai "How to Switch Models" (https://docs.z.ai/devpack/latest-model.md, 2026-11-30T22:21Z~22:23Z 읽음, 저장본 sha256 `4c59b04487d29a944ba05a7d4ea851a273d95424d05cf3b5981cd78ed03f4286`): 표의 행 `reasoning_effort` is `medium`, `high` → Actual level `high`, "Auto-converted". 같은 글: "The default level is `max`.", "Claude Code uses `thinking.type` and `output_config.effort`".
- 곧 `glm-5.4` 는 `medium` 을 받지만 z.ai 에서 `high` 로 처리해요. 이 카드 뒤에도 z.ai 쪽의 실제 effort 는 지금과 같아요.

## Docs

- `moai cc` 와 `moai glm` 은 따로 고르지 않으면(역할 없음과 `-l`) 모델 `opus`, effort `medium` 으로 시작해요. `glm` 에서 별칭 `opus` 는 `glm-5.4[1m]` 이에요.
- z.ai 는 `medium` 을 `high` 로 바꿔 처리해요(2026-11-30 에 읽은 z.ai 문서). 더 가볍게 돌리려면 `--effort low` 를 줘요.
- `-a` 레인은 그대로 `claude-sonnet-5-5`·`high`(`cc`), `glm-5.3-flash`·`max`(`glm`)예요.
- `--model`·`--effort` 와 `moai update` 로 저장한 선택은 기본값보다 먼저예요.
- 예: `moai glm -l` 은 `--model opus --effort medium` 을 넘겨요.
- 속하는 개념: 론처 기본값.

## Non-goals

- `-a` 의 agent 행 값 변경.
- 모델 id 와 별칭 환경 변수(`ANTHROPIC_DEFAULT_*_MODEL`) 변경.
- `glm-5.3`, `glm-5.3-flash` 행의 effort 목록 변경.
- glm 환경에 `_SUPPORTED_CAPABILITIES` 나 `CLAUDE_CODE_EFFORT_LEVEL` 을 더하는 것.
- 사용자가 저장한 `launcher.models` 값과 `~/.moai`·`~/.claude` 파일을 고치는 것.

## Requirements

- REQ-1: While no choice is saved and neither `--model` nor `--effort` is given, a plain launch and an `-l` launch of `cc` and of `glm` shall pass the model `opus` with the effort `medium`.
- REQ-2: While no agent choice is saved and no flag is given, an `-a` launch shall pass `claude-sonnet-5-5` with `high` on `cc` and `glm-5.3-flash` with `max` on `glm`.
- REQ-3: The leader rows of the default table shall name the effort `medium` on both hosts.
- REQ-4: The support table shall offer `low`, `medium`, `high` and `max` for `zai/glm-5.4[1m]` and keep `low`, `high` and `max` for the other glm models.
- REQ-5: While nothing is saved, the question screen of `moai update` shall mark `medium` as the default effort of the default model on both tools.
- REQ-6: When a choice is saved or a flag is given, the launcher shall take it before the default · failure: none — a saved value outside the support table refuses the launch as today.
- REQ-7: The repository shall name `medium` as the default effort of both hosts in the launch notes, the `--effort` help line, `CLAUDE.md`, the three launcher documents and the decisions log.

## Acceptance

- AC-1 (REQ-1): 저장된 선택이 없을 때 `cc`, `glm`, `cc -l`, `glm -l` 의 dry-run 이 `--model opus --effort medium` 을 담고, glm 의 노트가 effort medium 을 말해요. 코드를 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test launcher_retire_role_flags -E 'test(each_host_starts_with_its_own_permission_and_effort_default)'`
- AC-2 (REQ-2): `cc -a` 는 `claude-sonnet-5-5`·`high`, `glm -a` 는 `glm-5.3-flash`·`max` 를 넘겨요. agent 행은 지금도 이 값이라 이 부분은 고치기 전에도 통과해요 · verify: `cargo nextest run --locked --offline --test launcher_role_flags -E 'test(ac5_agent_model_and_effort_come_from_the_agent_row)'`
- AC-3 (REQ-3): 저장된 값이 없을 때 leader 행은 두 도구 모두 `medium`, agent 행은 `high` 와 `max` 예요. 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test model_effort_settings -E 'test(no_saved_value_answers_the_default_for_every_tool_and_role)'`
- AC-4 (REQ-4): glm 표의 5.4 행은 `low`·`medium`·`high`·`max`, 5.3 두 행은 `low`·`high`·`max` 예요. 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test model_effort_settings -E 'test(the_glm_table_lists_54_and_keeps_the_53_rows)'`
- AC-5 (REQ-5): 질문 화면의 기본 모델의 기본 effort 가 두 도구 모두 `medium` 이고, Enter 만 치면 그 짝이 골라져요. 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test model_effort_questions -E 'test(the_screen_default_is_what_a_plain_launch_runs_with)'`
- AC-6 (REQ-6): 저장한 `launcher.models.<host>` 값과 준 `--effort` 가 기본값보다 먼저예요(지금 동작을 지키는 테스트) · verify: `cargo nextest run --locked --offline --test launcher_retire_role_flags -E 'test(the_flat_saved_entry_fills_model_and_effort)'`
- AC-7 (REQ-7): 세 론처 문서에 두 호스트의 effort 기본값이 `medium` 이라는 줄이 있고 glm 기본이 `high` 라는 글이 남지 않아요. 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test launcher_retire_role_flags -E 'test(the_docs_name_the_effort_default_of_each_host)'`
- AC-8 (REQ-7): `CLAUDE.md` 의 시작 줄이 effort `medium` 을 두 호스트의 기본으로 말해요. 고치기 전에 실패해요 · verify: `cargo nextest run --locked --offline --test repo_claude_md -E 'test(launcher_role_flags_are_back)'`

## Scope

- write: `.moai/specs/SPEC-20261201-launcher-role-defaults/`, `src/model_effort_settings.rs`, `src/session.rs`, `src/main.rs`, `CLAUDE.md`, `docs/rust-product-path.md`, `docs/user-entry-draft.md`, `docs/host-support-matrix.md`, `docs/decisions-2026-11-08.md`, `tests/model_effort_settings.rs`, `tests/model_effort_questions.rs`, `tests/model_defaults_one_table.rs`, `tests/launcher_retire_role_flags.rs`, `tests/launcher_role_flags.rs`, `tests/launcher_roleless.rs`, `tests/launcher_reads_models.rs`, `tests/launcher_permissions_setting.rs`, `tests/launcher_advisor_setting.rs`, `tests/product_cli.rs`, `tests/update_model_pick.rs`, `tests/retired_hosts_layer.rs`, `tests/repo_claude_md.rs`

## Plan

1. AC-1~AC-5, AC-7, AC-8 의 테스트를 먼저 새 값으로 바꾸고 실패를 기록해요.
2. `launcher_default` 의 effort 를 두 호스트 `medium` 으로, `default_choice` 의 leader 두 행을 `medium` 으로, glm 표의 5.4 행에 `medium` 을 더해요(출처와 읽은 시각을 주석에).
3. 론처 노트, `--effort` 도움말, 문서 셋, 결정 로그를 고쳐요. 도움말 골든 파일(`tests/fixtures/help/`)은 공유 파일이라 `card line-lease` 로 써요.
4. `CLAUDE.md` 시작 줄의 effort 구절만 고쳐요. 사용자가 이 레인 창에 직접 지시를 입력한 뒤에 해요.
5. 옛 기본값을 고정한 나머지 테스트를 고쳐요.

## Risks

- z.ai 는 `medium` 을 `high` 로 바꿔 처리해요. 지시한 값은 넘기지만 z.ai 쪽 effort 는 지금과 같아요. z.ai 가 바꾸면 이 문서의 읽은 시각이 낡아요.
- Claude Code 가 별칭으로 고정한 glm id 에 effort 를 실제로 보내는지는 재지 않았어요. Claude Code "model-config" 문서(https://code.claude.com/docs/en/model-config.md, 2026-11-30T22:21Z 읽음, sha256 `19f13163bbc00a329259e0638858009991a27fdc1c2c5e2284a6d40211cf3289`)는 기능을 모델 id 패턴으로 알아본다고 적었고, 론처는 `_SUPPORTED_CAPABILITIES` 를 넣지 않아요. 보내지 않는다면 z.ai 기본은 `max` 예요. 확인하지 않은 상태로 남겨요.
- 새 버전의 질문 화면에서 `glm-5.4` 에 `medium` 을 저장하면, 옛 `moai` 는 그 저장값을 지원하지 않는 effort 로 보고 실행을 거절해요.
- 옛 `session --role leader` 의 effort 도 `medium` 으로 바뀌어요.
- `src/main.rs` 는 작업 중인 다른 예약과 겹쳐요. 도움말 한 줄만 고쳐요.

## Interview

- Q1: z.ai 는 `glm-5.4` 의 `medium` 을 `high` 로 바꿔 처리해요. `moai glm` 의 leader 기본값을 어떻게 할까요? 선택지: (기본안 가) 지시대로 `medium` 으로 바꿔요(z.ai 쪽 동작은 지금과 같고, 화면과 문서에 그 사실을 적어요) / (나) glm 은 `high` 로 두고 claude 만 `medium` 으로 바꿔요(표시와 실제가 같아져요) / (다) glm 기본을 `low` 로 해요(실제로 가벼워지지만 지시한 값과 달라요). -> A: (가) 지시대로 `medium` (원장 노트 11807, 리더 세션의 질문 도구에서 사용자가 답함).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 두 호스트의 `launcher_default` effort 와 leader 두 행을 `medium` 으로 해요 | 사용자 지시 원문(Intent) | 값을 되돌려요 |
| D-2 | `medium` 은 `zai/glm-5.4[1m]` 행에만 더해요 | 기본값에 필요한 행이 이것뿐이에요 | 다른 glm 행에도 더해요 |
| D-3 | agent 행은 고치지 않고 테스트로만 지켜요 | 이미 지시한 값이에요 | 행을 바꿔요 |

## Result

2026-12-01 에 코드·문서 커밋 `9bc2b6d1b5` 에서 각 AC 의 verify 명령을 적힌 대로(슬롯 `--name kenan --max 2` 로 감싸) 돌렸어요. 로그는 카드 워크트리의 `target/c641/ac<n>.log` 예요.

- AC-1: met — 1 passed. 고치기 전에는 실패(`target/c641/tdd-red2.json`, exit 100).
- AC-2: met — 1 passed. 고치기 전에도 통과하는 AC 예요.
- AC-3: met — 1 passed. 고치기 전 실패 기록 있음.
- AC-4: met — 1 passed. 고치기 전 실패 기록 있음.
- AC-5: met — 1 passed. 고치기 전 실패 기록 있음.
- AC-6: met — 1 passed.
- AC-7: met — 1 passed. 한국어 문서에는 한국어 구절을 요구하도록 테스트를 고친 뒤 실패를 다시 기록했어요(`target/c641/tdd-red3.json`).
- AC-8: not_run — `CLAUDE.md` 는 사용자가 이 레인 창에 직접 지시를 입력해야 고칠 수 있는데 아직 입력이 없어요. `CLAUDE.md` 31번째 줄과 `tests/repo_claude_md.rs` 의 고정 문장은 옛 값 그대로예요.

REQ-7 은 `CLAUDE.md` 부분만 남았어요. Claude Code 가 고정한 glm id 에 effort 를 보내는지는 재지 않았어요.
