---
id: SPEC-20261217-glm-alias-model
title: "moai glm 별칭 표: opus·fable → glm-5.4[1m], sonnet·haiku → glm-5.3-flash, 별칭까지 --model로 맞추는 옵션과 저장 (GitHub #3263)"
status: approved
revision: 1
created: 2026-12-17
branch: spec/glm-key-file-alias-table-20261217
approval: {by: user, at: 2026-12-17, basis: "승인 (Recommended) — 리더 채팅의 질문(2026-12-17, C-1126 SPEC 승인 질문)에서 사용자가 고른 답. 1판 그대로: 기본표 opus·fable → glm-5.4[1m], sonnet·haiku → glm-5.3-flash, 옵션 --alias-model(glm 전용), 저장 키 launcher.glm_alias_model, 실행 모델 순서 --model → 저장 모델 → 역할 기본.", digest: "sha256:31573be811573e5da83385f713702c99573941be04240109c82edd31725c898b"}
---

# moai glm 별칭 표: opus·fable → glm-5.4[1m], sonnet·haiku → glm-5.3-flash, 별칭까지 --model로 맞추는 옵션과 저장 (GitHub #3263)

## Intent

GitHub #3263(2026-12-17, zellycloud): `moai glm` 레인을 `--model glm-5.3-flash`로 띄워도 `model: opus`를 가진 하위 에이전트가 glm-5.4로 실행되고, 사용자가 막을 방법이 없어요. 원인은 `src/session.rs`의 `GLM_ENV`가 별칭 표를 상수로 고정한 것(opus·sonnet·fable → glm-5.4[1m], haiku → glm-5.3-flash, 사용자 결정 2026-11-23)이고, launcher가 같은 값을 프로세스 환경 변수와 `--settings` 인라인 객체에 함께 넘기기 때문에 `.claude/settings.local.json`의 env나 `CLAUDE_CODE_SUBAGENT_MODEL`로는 못 막아요. 이 SPEC은 사용자 결정(2026-12-17 09:10 KST, 리더 채팅) 세 가지를 정의해요: ① 별칭 기본표를 opus·fable → glm-5.4[1m], sonnet·haiku → glm-5.3-flash로(2026-11-23 결정의 sonnet 자리 변경), ② 별칭까지 실행 모델로 맞추는 `moai glm` 옵션과 `/moai update`의 저장, ③ 4.2651.1 릴리스 포함. 표의 원천을 한 곳에 두는 것이 구현의 뼈대예요.

## Docs

사용자에게 달라지는 것은 세 가지예요. 첫째, glm 레인의 기본 별칭 표가 바뀌어요: opus와 fable은 glm-5.4[1m], sonnet과 haiku는 glm-5.3-flash를 가리켜요(예전에는 sonnet도 glm-5.4[1m]). 둘째, `moai glm --alias-model`을 주면 네 별칭(opus, sonnet, haiku, fable)이 모두 이 실행의 모델을 가리켜서, `model: opus`를 선언한 하위 에이전트도 레인과 같은 모델로 실행돼요. 모델은 `--model` 값이고, 없으면 저장된 launcher 모델(`launcher.models.glm.*`), 그것도 없으면 역할 기본 모델이에요. 셋째, `moai update`가 glm을 고른 사람에게 "별칭이 실행 모델을 따르게 할까요?"를 물어 `launcher.glm_alias_model` 키로 저장해요 — 키가 true면 매 실행마다 옵션을 주는 것과 같고, 키가 없거나 false면 기본표가 그대로예요. `moai cc`는 아무것도 바뀌지 않아요.

## Non-goals

- `moai session`(구형 세션 런처)에는 옵션을 넣지 않아요. 이 SPEC의 옵션·키는 `moai cc|glm`의 glm 레인만이에요.
- `moai config models`의 출력에 별칭 키를 보여주는 확장은 밖이에요. 카드가 요구하지 않아요.
- glm 지원 모델 표(모델·effort 행)와 역할 기본 모델(leader `zai/glm-5.4[1m]`, agent `zai/glm-5.3-flash`)은 그대로예요. 바뀌는 것은 별칭 매핑뿐이에요.
- 1M 창 선언(`CLAUDE_CODE_AUTO_COMPACT_WINDOW`·`CLAUDE_CODE_MAX_CONTEXT_TOKENS`)과 `--autocompact` 처리, apiKeyHelper·키 볼트 경로는 그대로예요.
- Claude 호스트(`moai cc`)의 모델 설정과 argv·환경 구성은 한 줄도 안 바뀌어요(REQ-10이 지켜요).

## Requirements

- REQ-1: When a GLM lane is composed with no `--alias-model` flag and no true `launcher.glm_alias_model` key, the launcher shall map the opus and fable aliases to `glm-5.4[1m]` and the sonnet and haiku aliases to `glm-5.3-flash` in the process-environment pairs and in the inline `--settings` object alike (user decision 2026-12-17 ①, D-1) · failure: none — those two carriers are the only paths an alias mapping travels, and both read the one source of REQ-4.
- REQ-2 (REQ-1): IF the alias pin is on — the `--alias-model` flag alone decides when it is given, without the flag the saved key decides — THEN the launcher shall map every alias to this run's model, taken as the `--model` value, else the saved launcher model of the launch's role, else the role default model, in the same two carriers (D-2, D-3, D-4).
- REQ-3 (REQ-2): IF the run model is an alias value (`opus` and friends), THEN the launcher shall resolve it through the default table before it writes the pin, so the pin never points an alias at itself (D-4).
- REQ-4 (REQ-2): IF the launch carries no `--model` and no saved launcher model applies, THEN the launcher shall take the role default model of the glm table for the role it holds (the leader row for a launch without a role) as the run model (D-4).
- REQ-5 (REQ-1): the alias mapping shall have one source — the alias function of `src/session.rs` — that the environment pairs, the `--settings` object, the run notes and the statusline alias slot resolution read, with no second copy of the mapping in any file (D-1).
- REQ-6 (REQ-1): the run notes shall state this run's alias mapping — which alias points at which model, or that every alias points at the run model when the pin is on — built from the same source (D-1).
- REQ-7: When the model stage of `moai update` asks for a tool pick that includes glm, the stage shall ask whether the glm aliases follow the launch model and save the answer as the `launcher.glm_alias_model` key of the user launcher settings through its receipt-guarded write (D-3) · failure: none — a pick without glm asks nothing and writes no key.
- REQ-8 (REQ-7): IF `launcher.glm_alias_model` holds a value that is neither true nor false, THEN the launcher shall refuse the glm launch with one message that names the key path, whatever the flag holds.
- REQ-9: `moai cc` shall refuse the `--alias-model` flag with a fixed message that names it a glm feature (D-2).
- REQ-10: A `moai cc` launch shall compose exactly today's argv and environment pairs, with no alias mapping of its own (D-2).
- REQ-11: When an alias mapping is in effect, the launcher shall pass the 1M window declaration unchanged — `CLAUDE_CODE_AUTO_COMPACT_WINDOW` and `CLAUDE_CODE_MAX_CONTEXT_TOKENS` at 1000000, the `--autocompact` window where one is given (D-1) · failure: none — the window pairs are part of the fixed table and no alias decision touches them.
- REQ-12: When the help text and the docs pages describe the glm launch (`moai glm -h` and the setup/sessions pages in the four languages), they shall describe the default table of REQ-1, the `--alias-model` option and the `launcher.glm_alias_model` save key · failure: none — the pages describe the feature set this change alters; no error path exists.

## Acceptance

- AC-1 (REQ-1): 기본 compose(옵션도 저장 키도 없음)에서 환경 쌍과 `--settings` 객체의 네 별칭 값이 opus·fable → glm-5.4[1m], sonnet·haiku → glm-5.3-flash와 같아요 · verify: `cargo nextest run -E 'test(glm_alias)'`
- AC-2 (REQ-2, REQ-4): 핀 켬에서 네 별칭이 실행 모델을 가리켜요 — `--model`·저장 모델·역할 기본 각각의 순서와, `--model glm-5.3-flash` 레인에서 `model: opus` 하위 에이전트의 매핑까지 · verify: `cargo nextest run -E 'test(glm_alias)'`
- AC-3 (REQ-2): 실제 하위 에이전트 한 번의 기록에서 model 값이 레인 모델과 같아요 · manual: `moai glm --model glm-5.3-flash --alias-model` 레인을 띄우고 하위 에이전트를 한 번 실행해 그 실행 기록의 model 값을 읽어요; 이 창에서 기록을 읽을 방법이 없으면 READY 노트에 not_run과 이유를 적어요(추측으로 met으로 적지 않아요).
- AC-4 (REQ-7, REQ-8): `moai update`가 glm 픽에서 키를 물어 수신증 묶음으로 저장하고, 키 true는 옵션 없이도 핀을 적용하며, 불리언 아닌 값은 키 경로를 밝힌 거절이에요(키 없음·끔은 AC-1의 기본표) · verify: `cargo nextest run --test launcher_reads_models -E 'test(alias)'`
- AC-5 (REQ-9, REQ-10): `moai cc`가 `--alias-model`을 거절하고 argv와 환경 쌍이 오늘과 같아요 · verify: `cargo nextest run -E 'test(cc_alias)'`
- AC-6 (REQ-5, REQ-6): 상태 줄 별칭 슬롯과 실행 안내 문구가 같은 원천에서 읽혀요 — 사본 없음을 테스트가 원천 함수 출력으로 검사해요 · verify: `cargo nextest run -E 'test(alias_slot)'`
- AC-7 (REQ-11): 어떤 별칭 지정에서도 1M 창 변수가 그대로예요(주어진 `--autocompact` 창 포함) · verify: `cargo nextest run -E 'test(glm_alias)'`
- AC-8 (REQ-12): `moai glm -h`와 네 언어 setup/sessions 문서가 새 표·옵션·키와 같아요 · verify: `cargo nextest run --test glm_alias_model -E 'test(docs)'`
- AC-9: SPEC 검사가 통과해요 · verify: `moai spec check SPEC-20261217-glm-alias-model`

## Scope

- write: `.moai/specs/SPEC-20261217-glm-alias-model/**`, `src/session.rs`(별칭 원천 함수·compose·키 읽기), `src/main.rs`(`--alias-model` 정의·cc 거절), `src/update_models.rs`(질문·저장 — 바닥 경로 `src/update`, 카드가 티어 2인 이유), `src/model_effort_questions.rs`(별칭 답을 digest 묶음 계획·적용에 넣음 — 노트 15587 scope 후보), `src/statusline/state.rs`(별칭 슬롯 테스트가 원천을 읽게), `src/launcher_terminal.rs`(요약 노트 테스트), `src/model_effort_settings.rs`(문서 주석만), `tests/glm_alias_model.rs`(신규), `tests/glm_profile_cli.rs`, `tests/launcher_autocompact.rs`, `tests/launcher_reads_models.rs`, `tests/launcher_terminal_output.rs`, `tests/update_model_pick.rs`(glm 픽 스크립트에 별칭 답 한 줄), `tests/areas.toml`(새 테스트 파일 등록 한 줄 — 공유 파일, line lease), `docs-site/src/content/docs/setup/sessions.md`, `docs-site/src/content/docs/ko/setup/sessions.md`, `docs-site/src/content/docs/ja/setup/sessions.md`, `docs-site/src/content/docs/zh/setup/sessions.md`, `tests/launcher_retire_role_flags.rs`(notes 기대값에 별칭 안내 줄 추가), `tests/role_models_config.rs`·`tests/update_model_step_reachable_tty.rs`(glm 픽 입력 스크립트에 별칭 답 한 줄) — 기존 단언은 약화하지 않아요(리더 결정 노트 15609), `src/help.rs`(공유 파일, line lease — `--alias-model`의 한국어 도움말 한 행만, 리더 결정 노트 15618), `tests/fixtures/help/all.txt`·`all-dumb.txt`·`all-60.txt`·`all-80.txt`(공유 파일, line lease — `--alias-model` 행과 설명 줄만 다시 씀, 리더 결정 노트 15622)
- read-only: `src/glm_settings.rs`(`--settings` 객체는 pair 목록을 그대로 받아요), `src/statusline/segments.rs`, `src/model_effort_settings.rs`(지원 표·역할 기본 행을 읽어요), `skills/moai/references/audit.md`(바닥 목록), Claude Code 모델 구성 문서(https://code.claude.com/docs/en/model-config, 2026-12-17 읽음)
- forbidden: `src/glm_settings.rs`의 pair 처리 변경, `src/update_models.rs` 밖의 `src/update*` 파일, `moai cc`의 argv·환경 구성, `src/model_effort_settings.rs`의 지원 표·역할 기본 행 값, 1M 창 변수 값, 키·볼트와 `src/key_vault*`·`src/hook*`·`src/home*`, `.claude/**`와 사용자 설정 파일, `skills/**`

## Plan

1. 원천 함수: `src/session.rs`의 `GLM_ENV`에서 네 별칭 행을 빼고 `glm_alias_pairs`(핀 인자) 하나를 원천으로 두고, `glm_env`·안내 문구 작성기·상태 줄이 같은 원천을 읽게 해요. 표의 사본을 더 만들지 않아요.
2. 옵션: `src/main.rs`의 `LaunchOpts`에 `--alias-model`(불리언)을 더하고, cc에서는 고정 메시지로 거절해요.
3. 저장 키 읽기: `launcher.glm_alias_model`을 `launcher.role_access` 자리와 같이 읽고, 불리언이 아니면 키 경로를 밝힌 거절로 해요.
4. 질문·저장: `src/update_models.rs` 모형 단계가 glm 픽에서 키를 묻고 같은 수신증 묶음으로 써서 revert가 키를 함께 되돌리게 해요.
5. 테스트: `tests/glm_alias_model.rs`(신규)와 `glm_profile_cli`·`launcher_autocompact`·`launcher_reads_models`·`launcher_terminal_output`를 갱신하고, 상태 줄 단위 테스트가 원천 함수 출력으로 문맥을 만들게 해요. 기준 2의 실제 하위 에이전트 관찰은 이 창에서 기록을 읽을 방법이 있는지 먼저 확인해요.
6. 도움말·문서: `moai glm -h`, 실행 목록 안내 문구, 네 언어 setup/sessions를 새 표·옵션·키에 맞춰요.
7. 각 AC의 verify 명령을 실행하고 `moai check affected --card <base>..<head>` 한 번(runner=actions-linux 수신증)으로 마쳐요.
8. 승인 뒤에만 구현해요: 승인 digest를 이 SPEC에 기록하고 `moai card spec <card> SPEC-20261217-glm-alias-model`로 연결한 뒤 take해요.

## Risks

- 표 변경의 사용자 영향: sonnet 슬롯이 glm-5.4[1m]에서 glm-5.3-flash로 바뀌어, 별칭 sonnet을 쓰던 실행의 모델이 달라져요. 기본값만 바뀌고, 핀(옵션·키)으로 실행 모델 통일을 되돌릴 수 있어요. 도움말·문서·안내 문구가 새 표를 밝혀요.
- 핀 켬의 품질·비용: 네 별칭이 한 모델로 몰려 haiku급 빠른 슬롯도 큰 모델을 쓰게 될 수 있어요. 사용자가 고른 옵션이고 기본은 끔이에요(REQ-7).
- 별칭 순환: 핀 모델이 별칭 값(`opus`)이면 `ANTHROPIC_DEFAULT_OPUS_MODEL=opus`가 되어 맞짱을 가리켜요. REQ-2가 별칭 값을 기본표로 먼저 바꾸게 해서 피해요.
- 원천 사본: 상태 줄·문서·안내에 옛 표가 남으면 어긋나요. REQ-4가 한 원천을 강제하고 AC-6이 테스트로 지켜요.
- `moai cc` 회귀: 옵션이 cc의 argv·환경에 새는 것을 REQ-10·AC-5가 막아요.
- 업데이트 질문 추가가 기존 수신증·revert 흐름을 까는 것: 같은 수신증 묶음으로 써서 revert가 키를 함께 되돌리게 하고(Plan 4), revert 테스트로 확인해요.

## Interview

- Q1: 이 SPEC 1판을 승인할까요? → A: 승인 (Recommended) (2026-12-17, 사용자. 리더 노트 15591, `moai spec approve` 결정 로그 행).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 별칭 표의 한 원천을 `src/session.rs`의 별칭 함수(핀 인자)로 두고 환경·`--settings`·안내·상태 줄이 같은 원천을 읽게 함 | 카드 본문(사본을 더 만들지 않음); 상태 줄 테스트가 이미 `GLM_ENV`를 읽는 구조를 확장 | 함수를 상수 표(① 이전 값)로 되돌려요 |
| D-2 | 옵션 이름은 `--alias-model`(불리언), glm 전용이라 `moai cc`는 거절 | 카드 ②; glm 전용 플래그의 `--key` 선례("cc refuses this flag") | 이름을 바꾸면 도움말·문서·테스트가 함께 바뀌어요 |
| D-3 | 저장 키는 `launcher.glm_alias_model`(불리언, 없음=끔), `moai update` 모형 단계가 질문·저장 | 카드 ②; `launcher.role_access`와 같은 사용자 launcher.yaml 키 선례 | 키를 지우면 기본값(끔)으로 돌아가요 |
| D-4 | 실행 모델 순서는 `--model` → 저장된 launcher 모델 → 역할 기본 모델; 별칭 값은 기본표로 먼저 바꿔 핀에 씀 | 카드 ②; 역할 기본 행은 `default_choice`(glm leader `zai/glm-5.4[1m]`, agent `zai/glm-5.3-flash`)이고 별칭 순환을 피함 | 순서 변경은 REQ-2·AC-2의 테스트가 지켜봐요 |

## Result

2026-12-17 구현·측정 (lane agent-ezekiel, 워크트리 c1126-glm-alias-model).

- 승인: 1판 그대로 승인(사용자, 2026-12-17 리더 채팅; 리더 노트 15591), digest sha256:31573be811573e5da83385f713702c99573941be04240109c82edd31725c898b, `moai spec approve --apply --card`로 앞면머리에 기록(09:57 KST).
- 구현: 별칭 표의 한 원천 `glm_alias_pairs`·`glm_env(window, pinned)`·`glm_alias_note`·`glm_alias_resolved`(`src/session.rs`) — 환경 쌍·`--settings` 객체·실행 안내 문구·상태 줄 슬롯이 같은 원천을 읽어요. `--alias-model`(`src/main.rs`, cc 거절), `launcher.glm_alias_model` 읽기와 불리언 검사(아니면 키 경로를 밝힌 거절), `moai update`의 glm 픽 질문과 저장(`src/update_models.rs`; 계획·적용은 `src/model_effort_questions.rs` — 별칭 답이 digest에 함께 묶여 preview와 apply가 다르면 거절), 도움말과 네 언어 setup/sessions 문서.
- 측정(모두 2026-12-17 10:30~11:00 KST 통과): 신규 `tests/glm_alias_model.rs` 11, `update_model_pick` 20, `launcher_reads_models`·`glm_profile_cli`·`launcher_autocompact`·`launcher_terminal_output` 합계 51, 라이브러리 단위 275.
- AC-3 실관찰 1회: `moai glm --model glm-5.3-flash --alias-model` 조인의 argv와 환경으로 임시 프로젝트에서 claude를 한 번 실행해 Task 하위 에이전트(model: opus)를 띄우니 하위 에이전트 기록 `agent-a15a67b45626bd31c.jsonl`의 model 값이 glm-5.3-flash였어요(본 기록도 같은 값; key-helper로 토큰을 환경변수로만 전달, 기록·설정은 target/ac3.* 임시 폴더에만).
- 범위 메모: 승인 뒤 범위 추가 2회(`src/model_effort_questions.rs` — digest 묶음을 위해, `tests/update_model_pick.rs` — glm 픽 스크립트에 별칭 답 한 줄)와 공유 파일 line-lease 1회(`tools/repo_scans.json` — reads-docs에 런타임 읽기 등록, 커밋 35c46f1ee7).
- READY 카드 검사는 READY 노트가 `target/check-affected-<head12>/summary.txt`의 요약 줄과 단계별 exit code를 인용해요.
