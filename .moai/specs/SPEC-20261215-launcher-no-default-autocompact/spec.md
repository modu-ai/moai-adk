---
id: SPEC-20261215-launcher-no-default-autocompact
title: "역할 실행이 자동 압축 창을 기본으로 넘기지 않아요: 사용자가 --autocompact를 줄 때만"
status: approved
revision: 1
created: 2026-12-15
approval:
  by: user
  at: 2026-12-15
  basis: "리더 USER-DECISION 노트 15414와 결정 로그 359행: 사용자가 리더 채팅에서 승인(권장)을 골랐어요. 승인 대상 digest는 리더가 c1109-no-default-autocompact 워크트리에서 moai spec show로 직접 읽은 approval_digest예요. D-1~D-4 그대로, GLM 공통 상수는 남겨요."
  digest: "sha256:7e80f1157563d6e0793cf753354b6b8227c821eb4182eadd9f7d378ebc274ca8"
---

# 역할 실행이 자동 압축 창을 기본으로 넘기지 않아요: 사용자가 --autocompact를 줄 때만

## Interview

- Q1: 무엇을 바꿔요? → A: 사용자 지시(2026-12-15 14:58 KST, 결정 로그 같은 시각 행)는 "autocompact 400k 옵션을 리더와 에이전트에게 기본으로 사용하던 론처를 모두 제거하자. 이건 고정이 아닌 사용자 선택으로 가는게 맞다. /moai project에서도 되어 있나? 관련 내용을 찾아서 제거"예요. `SPEC-20261213-token-saving-rules`가 들인 기본 창(리더: 옵션, 프로필, 1M 순서, 레인: 1M)과 프로필 키, `/moai project` 질문을 되돌려요.
- Q2: `/moai project`에도 있어요? → A: 있어요. `skills/moai/workflows/project.md`의 NeXT-Flow 후속 질문 두 번째 호출에 "Leader window" 질문이 있고, `skills/moai/references/internal/interview.md`의 질문 은행이 그 행(400k 추천)을 갖고 있어요. 답은 `work_flow.leader_autocompact`로 기록돼요.
- Q3: 옵션 자체는요? → A: 남겨요. 사용자가 `--autocompact <크기>`를 줄 때만 그 값을 호스트에 넘기는 것이 "사용자 선택"이에요. 값 검사(100000~1000000, `400k`·`1M` 꼴), GLM 환경 변수 쓰기, 이미 내보낸 변수 안내 한 줄은 그대로예요.
- Q4: 이미 키를 가진 프로필은요? → A: 이 SPEC이 정해요(D-1). `WorkFlowSettings`가 알 수 없는 필드를 거절하므로(`deny_unknown_fields`), 필드를 지우면 키가 남은 프로필을 읽는 모든 `moai` 명령이 멈춰요. 그래서 필드는 받아 두고 쓰지 않아요.

## Intent

`moai cc|glm`의 `-l`·`-a` 실행이 자동 압축 창을 기본으로 정해 호스트에 넘기던 동작을 없애고, 창은 사용자가 `--autocompact`로 고를 때만 정해지게 하세요. 값을 주지 않으면 호스트가 정하는 창을 써요. 프로필 키 `work_flow.leader_autocompact`와 `/moai project`의 "Leader window" 질문도 없애요. 사용자가 창을 한 번 정해 두는 일은 사용자의 선택이지 제품의 고정값이 아니에요.

## Docs

- `moai cc|glm`의 `--autocompact <크기>` 도움말을 "주면 `-l`·`-a` 실행의 창이에요. 안 주면 호스트가 정해요. 역할 없는 실행은 무시해요"로 바꿔요.
- `/moai project`는 더는 리더 창을 묻지 않고, 프로필에 새 키를 쓰지 않아요.
- 이미 `work_flow.leader_autocompact`가 있는 프로필은 그대로 읽혀요. moai는 그 키를 쓰지 않으니 사용자가 지워도 돼요.
- 스킬의 `internal/loop.md` 창 규칙과 `CLAUDE.md`의 리더 문맥 한 줄은 "사용자가 `--autocompact`로 고를 때만"으로 고쳐요.

## Non-goals

- `--autocompact` 옵션과 그 값 검사, GLM 환경 변수에 창을 쓰는 일, 이미 내보낸 변수 안내는 그대로 둬요.
- 역할 없는 실행이 `--autocompact`를 무시하고 한 줄 알리는 동작은 바꾸지 않아요.
- GLM 실행이 모든 실행에 공통으로 깔던 기본 환경(`GLM_ENV`의 `CLAUDE_CODE_AUTO_COMPACT_WINDOW=1000000`과 `CLAUDE_CODE_MAX_CONTEXT_TOKENS=1000000`)은 건드리지 않아요(D-2).
- 카드가 끝난 레인에 `/clear`를 보내는 규칙, 리더 라운드 20분, 리뷰마다 새 문맥 규칙은 그대로예요.
- Claude Code 호스트의 `auto` 압축 계산은 바꾸지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `moai cc` or `moai glm` starts a session with `-l` or `-a` and the launch has no `--autocompact`, the launcher shall pass the host no `--autocompact`. · failure: none — it is the behavior of a launch with no role today.
- REQ-2: When a launch with `-l` or `-a` has `--autocompact <size>`, the launcher shall pass the host `--autocompact <n>` where `<n>` is the plain token count of the size. · failure: none — it is the behavior of a launch that names a window today.
- REQ-3 (REQ-2): IF the `--autocompact` value is outside the accepted forms or range (a plain count, `<n>k` or `<n>M`, from 100000 to 1000000), THEN the launcher shall refuse with a message that names the option and not the value.
- REQ-4: When a GLM launch with `-l` or `-a` has `--autocompact <size>`, the launcher shall write the token count as `CLAUDE_CODE_AUTO_COMPACT_WINDOW` in the process environment and in the inline settings object. · failure: none — it is the behavior of a launch that names a window today.
- REQ-5: When a GLM launch has no `--autocompact`, the launcher shall leave `GLM_ENV` as every GLM launch has it. · failure: none — the constant is the same for a launch with no role.
- REQ-6: When the launcher composes a role launch, the launcher shall not read `work_flow.leader_autocompact` of the project profile. · failure: none — the launch no longer reads the profile for a window.
- REQ-7: When a profile holds `work_flow.leader_autocompact` of any value (text, number, boolean or list), the profile reader shall read the profile without failure and ignore the key. · failure: none — the key is accepted and never used.
- REQ-8: The profile writers (`project-plan`, `project-apply`) shall not write `work_flow.leader_autocompact`. · failure: none — a key already in the file is left as the user has it.
- REQ-9: When `/moai project` runs the NeXT-Flow follow-up questions, the interview shall not ask a leader window question. · failure: none — the question bank row and the workflow's mention are removed.
- REQ-10: While `/moai project` asks the NeXT-Flow follow-up questions, each call shall hold three questions or fewer. · failure: none — the second call keeps the Minimal checks and Landing check questions.
- REQ-11: This repository's `.moai/project.yaml` shall not hold `leader_autocompact`. · failure: none — the key is one line removed.
- REQ-12: The skill's loop reference, `CLAUDE.md`, the help text and the `--autocompact` doc comment of `src/main.rs` shall state that a role launch passes a window only when the user gives `--autocompact` and name no 400k or 1M default for a role launch. · failure: none — a test reads the text.

## Acceptance

- AC-1 (REQ-1, REQ-5): the composed host command of `-l` and of `-a`, on `cc` and on `glm`, with no `--autocompact` carries no `--autocompact` flag, with and without a profile that holds a window; a GLM launch carries the same `GLM_ENV` pairs as a launch with no role. · verify: `cargo nextest run --locked --offline --test launcher_autocompact no_default_window`
- AC-2 (REQ-2, REQ-4): `-l --autocompact 400k` and `-a --autocompact 400k` carry `--autocompact 400000` on `cc`; on `glm` the same count is the value of `CLAUDE_CODE_AUTO_COMPACT_WINDOW` in the process environment and in the inline settings object. · verify: `cargo nextest run --locked --offline --test launcher_autocompact option_is_passed`
- AC-3 (REQ-2): a resumed launch with a role and `--autocompact` carries the same window as a new launch; a resumed launch with no `--autocompact` carries none. · verify: `cargo nextest run --locked --offline --test launcher_autocompact resume`
- AC-4 (REQ-3): `100k`, `400k`, `1M`, `1000000` are accepted; `99k`, `1100k`, `abc`, an empty value and `1.5M` are refused with a message that names the option and not the value. · verify: `cargo nextest run --locked --offline --test launcher_autocompact value_forms`
- AC-5 (REQ-6, REQ-7): a profile that holds `work_flow.leader_autocompact` as `400k`, `400000`, `true`, a list or an invalid word is read by `moai profile` and by a launch without failure, and the launch carries no window. · verify: `cargo nextest run --locked --offline --test launcher_autocompact profile_key_ignored`
- AC-6 (REQ-8): `project-plan` of a profile without the key does not add it, and of a profile with the key leaves it unchanged. · verify: `cargo nextest run --locked --offline --test launcher_autocompact profile_key_not_written`
- AC-7 (REQ-9, REQ-10): the question bank has no Leader window row, `workflows/project.md` names no leader window question and holds three questions or fewer in each follow-up call, and the rows the second call names exist in the bank. · verify: `cargo nextest run --locked --offline --test token_rules_text interview_row_removed`; `cargo nextest run --locked --offline --test project_next_flow_setup`
- AC-8 (REQ-11, REQ-12): this repository's profile holds no `leader_autocompact`; the loop reference, `CLAUDE.md`, the help text and the `src/main.rs` doc comment hold no `work_flow.leader_autocompact` and name no default window for a role launch; the loop reference still states the round pace, the clearing of a finished lane and the review context. · verify: `cargo nextest run --locked --offline --test token_rules_text`; `moai project-plan` of this repository answers an unchanged plan.
- AC-9 (REQ-1, REQ-2, REQ-5): the dangerous path runs in a throwaway: a temporary project and HOME, the real `moai` composing a GLM and a Claude `-l` launch in the listing mode with a profile that still holds the key, with and without `--autocompact`, and the result is read back. · verify: `cargo nextest run --locked --offline --test launcher_autocompact throwaway`
- AC-10: the existing launcher pins stay as they are, changed only where they pinned the removed default. · verify: `cargo nextest run --locked --offline --test launcher_role_flags --test launcher_roleless --test launcher_glm_key_file --test product_cli`

## Scope

- write: `src/session.rs` (the profile read, the default window), `src/main.rs` (the window choice and the `--autocompact` doc comment)
- write: `src/profile.rs` (the key kept as an unused field; its check and the writer's mention removed; through a line lease, a shared file)
- write: `src/help.rs` and `tests/fixtures/help/*.txt` (the option's help text; shared files, through a line lease)
- write: `tests/launcher_autocompact.rs`, `tests/token_rules_text.rs`, `tests/project_next_flow_setup.rs`, `tests/launcher_role_flags.rs`, `tests/launcher_roleless.rs`, `tests/launcher_glm_key_file.rs`, `tests/product_cli.rs` (only where a line pinned the removed default)
- write: `skills/moai/references/internal/loop.md`, `skills/moai/references/internal/interview.md`, `skills/moai/workflows/project.md`, `skills/moai/references/source-manifest.json` (the hashes; a shared file, through a line lease)
- write: `CLAUDE.md`, `.moai/project.yaml`, `.moai/specs/SPEC-20261215-launcher-no-default-autocompact/spec.md`
- read-only: `src/statusline/segments.rs`, `src/statusline/state.rs` (they name the host's own setting, not the launcher's), `src/launcher_init.rs`, `src/glm_settings.rs`
- forbidden: a raised size cap, a weakened test, `Cargo.toml`, the `GLM_ENV` constant

## Plan

1. RED: in `tests/launcher_autocompact.rs`, replace the tests that pinned the default (`argv_per_role_follows_the_profile_then_one_million`, `option_wins_over_the_profile_and_changes_a_lane`, `glm_env_carries_the_window_in_settings_and_flag`, `profile_key_round_trip_through_the_reader`, `throwaway_leader_launches_agree_on_one_window`) with tests of AC-1 to AC-6 and AC-9 that run the real binary in a temporary project and HOME; in `tests/token_rules_text.rs`, the `interview_row_removed` test and the text checks of AC-8.
2. `src/main.rs`: the window is `named_window` for a role launch and none otherwise; the `--autocompact` doc comment says so. `src/session.rs`: remove `profile_leader_window` and `WINDOW_DEFAULT`.
3. `src/profile.rs`: keep `leader_autocompact` as an optional field of type `serde_json::Value` that nothing reads, remove its value check in `validate` and its non-text check in the profile reader, and keep the unit test as a read-without-failure test.
4. `src/help.rs` and the help fixtures: the `--autocompact` row.
5. Skill text: remove the Leader window row (`interview.md`) and its mention in `workflows/project.md`, say the window rule in `loop.md`; `CLAUDE.md` one line; the manifest hashes.
6. `.moai/project.yaml`: remove the line.
7. GREEN, then the pins of AC-10, then the throwaway of AC-9, then `check affected --card`.

## Risks

- A profile that still holds the key must not make any `moai` command fail. The field stays, so the read keeps working; AC-5 pins the case with a value of every JSON type.
- An installed moai older than this change reads a profile that holds the key without trouble (the key is known to it), and one that does not hold it is read by both. Removing the line from this repository's profile is therefore safe in either order.
- A leader started without `--autocompact` now gets the window the host picks. That is the user's decision; the user who wants the earlier window gives `--autocompact 1M` or sets it in the environment.
- Text that names the removed default can survive in a place this SPEC did not list. AC-8 reads the files it names; the audit greps `leader_autocompact` and `WINDOW_DEFAULT` over the tree.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | A profile that still holds `work_flow.leader_autocompact` is read without failure and the key is ignored, with no message. The field stays in `WorkFlowSettings` as an unused optional value of any JSON type. | The card leaves the choice between ignoring and a one-line notice to this SPEC. A notice would make the launcher read the profile again, which REQ-6 removes, and `deny_unknown_fields` makes the field itself necessary for reading. Silence keeps the launcher free of profile reads and the key is harmless. | Add a one-line note in the launcher, or remove the field after every profile has dropped the key. |
| D-2 | The GLM base environment (`CLAUDE_CODE_AUTO_COMPACT_WINDOW=1000000`, `CLAUDE_CODE_MAX_CONTEXT_TOKENS=1000000` in `GLM_ENV`) stays for every GLM launch. | It predates the default window (commit `c66564ee31`, "glm sets the same connection environment as the Go tool") and declares the 1M context of the glm models for every launch, with and without a role. The user's order names the launcher's default window, not this constant. Card criterion 1's "no window variable" is read as: the role launch adds no variable of its own. | A separate decision removes the constant and re-pins the GLM tests. |
| D-3 | `--autocompact` without a role is still ignored with the existing one-line note. | The order is about the role defaults; a plain session is the user's own. | Pass the value to a launch with no role. |
| D-4 | The `--autocompact` option, its value check and the ambient variable note stay. | The order says the window becomes the user's choice, so the choice must exist. | Remove the option too. |

## Result

승인 뒤 정해진 점은 없어요. 구현 결과예요.

- 코드: `src/main.rs`는 역할 실행의 창을 `first_input.and(named_window)`로 정해요(옵션을 줄 때만). `src/session.rs`에서 `profile_leader_window`와 `WINDOW_DEFAULT`를 지웠고, 값 검사(`parse_window`)와 GLM 환경 변수 쓰기, 이미 내보낸 변수 안내는 그대로예요. `src/profile.rs`의 `leader_autocompact`는 어떤 JSON 값이든 받는 안 쓰는 필드로 남기고(D-1) 값 검사 두 곳을 지웠어요.
- 문서: `internal/loop.md`의 창 규칙, `CLAUDE.md`의 리더 문맥 한 줄, `src/help.rs`와 도움말 픽스처 4개, `--autocompact` 주석을 "사용자가 줄 때만"으로 고쳤어요. `internal/interview.md`의 Leader window 행과 `workflows/project.md`의 언급을 지웠고 둘째 후속 호출은 질문 둘이에요. 이 프로젝트 `.moai/project.yaml`에서 `leader_autocompact` 줄을 뺐어요.
- 테스트: `tests/launcher_autocompact.rs`를 새 동작(기본 창 없음, 옵션 전달, resume, 값 형식, 남은 키 무시, 키를 쓰지 않음, 임시 환경 실행)으로 다시 썼고, `tests/token_rules_text.rs`·`project_next_flow_setup.rs`·`launcher_role_flags.rs`는 지워진 기본값을 고정하던 줄만 바꿨어요. 프로필 단위 테스트는 "읽고 무시한다"로 바꿨어요.
- 확인하지 못한 것: 실제 호스트가 창 없이 시작하는 모습은 드라이런으로만 봤고, Windows와 Linux는 돌리지 않았어요.
