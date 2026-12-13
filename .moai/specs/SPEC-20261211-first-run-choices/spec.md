---
id: SPEC-20261211-first-run-choices
title: "Ask the permission mode once, when the model step opens, and keep glm in the bypass"
status: approved
revision: 2
created: 2026-12-11
approval:
  by: user
  at: 2026-12-11
  basis: "사용자 선택 '승인 (Recommended)'(2026-12-11 15:00 KST, 리더 채팅), 결정 로그 230행(rev 1 승인 227행을 대신해요), 리더의 USER-DECISION 노트"
  digest: "sha256:49a23f750d0c02571ea4f1c57dc8aaca6689d3d9d833618a78cdbcb22622562d"
---

# Ask the permission mode once, when the model step opens, and keep glm in the bypass

## Intent

지금은 설치도 인터뷰도 권한 모드를 묻지 않고, 사용자가 `launcher.role_access`를 직접 써야 바꿀 수 있어요. 모델 단계(`moai update`가 사람 터미널에서 여는 질문)에 권한 모드 질문을 하나 더하고, 고른 값을 사용자 설정에 저장해요. 사용자 결정 175에 따라 glm은 모든 실행 형태에서 권한 우회를 쓰고 auto 모드를 쓰지 않아요. 기본값(평범한 `moai cc`는 auto 모드, `moai glm`은 권한 우회)과 `--permissions` 우선은 그대로여서 묻지 않고 지나가는 사람의 동작은 바뀌지 않아요. 역할 실행 `-l`·`-a`는 지금처럼 항상 권한 우회로 시작하고(사용자 결정 2026-11-25, 결정 로그 229행으로 다시 확인) `launcher.role_access`는 평범한 `moai cc`에만 적용해요. revision 2는 revision 1의 REQ-10이 역할 실행도 `role_access`를 따르게 쓴 것을 이 결정에 맞게 고친 것이에요. 이 SPEC 밖: cc 레인이 auto 모드에서 분류 모델에 막히는 작업이 있는지의 실측(측정하지 않았고 이 SPEC의 동작은 그 결과에 기대지 않아요), glm에서 auto 모드가 동작하는지(결정 175가 glm의 auto 사용을 없애요), 세 번째 선택 `prompt`의 질문(파일에 직접 쓰거나 `--permissions`로만 써요).

## Docs

`moai update`의 터미널 질문에 권한 모드 질문이 하나 늘어요. 보기는 둘이에요: auto 모드(기본, 추천)와 권한 우회. 고른 값은 사용자 설정 `launcher.role_access`(`auto` 또는 `full`)로 저장되고, 이미 값이 있으면 다시 묻지 않아요. `moai glm`은 이 값과 상관없이 권한 우회로 시작해요. 도움말과 온라인 문서 `start/first-run`·`setup/sessions`의 네 언어 쪽이 이 내용으로 바뀌어요.

## Requirements

- REQ-1: The permission question shall offer auto mode as the default and the permission bypass as the other choice.
- REQ-2: Each choice of the permission question shall carry one line that says what it lets pass without asking.
- REQ-3: The permission bypass choice shall quote the official warning that the bypass is for isolated containers and VMs only.
- REQ-4: The host note after the permission question shall say which account or key `moai cc` and `moai glm` use and that `moai glm` always starts in the permission bypass.
- REQ-5: The model step shall ask the permission question only when the Claude Code host is installed and a person's terminal runs it.
- REQ-6: When a person confirms the save, the model step shall write the answer as `launcher.role_access` (`auto` or `full`) through the digest-bound apply with a receipt that the revert command can undo.
- REQ-7 (REQ-6): IF the save is declined or the launcher settings file cannot be used, THEN the model step shall leave `launcher.role_access` as it was.
- REQ-8: While `launcher.role_access` is absent, the model step shall open on a person's terminal even when the model settings are saved.
- REQ-9: The launcher shall start `moai glm` in the permission bypass when `launcher.role_access` is `auto` or `full`, and keep the permission prompts when it is `prompt`.
- REQ-10: The launcher shall start a plain `moai cc` in the mode `launcher.role_access` names, and in auto mode when the key is absent.
- REQ-11: The launcher shall let `--permissions` win over `launcher.role_access` on every host, as it does today.
- REQ-12: The launcher shall keep starting the role runs `-l` and `-a` in the permission bypass whatever `launcher.role_access` holds.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4): 질문 단위 테스트가 두 보기·기본값(빈 답이 auto)·각 보기의 한 줄·공식 경고 인용·호스트 안내를 보여요 · verify: `cargo nextest run --locked --offline --lib model_effort_questions::tests::the_permission_question`
- AC-2 (REQ-5, REQ-6, REQ-7, REQ-8): 모델 단계 통합 테스트(임시 HOME, 가짜 터미널 입력)가 yes에서 `launcher.role_access`가 저장되고 영수증으로 되돌려지는 것, no와 사용할 수 없는 설정 파일에서 그대로인 것, 값이 없을 때만 모델 설정이 저장돼 있어도 단계가 열리는 것을 보여요 · verify: `cargo nextest run --locked --offline --test update_first_run_access_cli`
- AC-3 (REQ-9, REQ-10, REQ-11): 세션 테스트가 glm의 `auto`·`full`이 권한 우회, `prompt`가 프롬프트 유지, 평범한 cc의 값 없음이 auto, `--permissions`가 모든 호스트에서 우선인 것을 보여요 · verify: `cargo nextest run --locked --offline --lib session::tests::glm_never_uses_auto_mode`
- AC-3b (REQ-10, REQ-11, REQ-12): macOS·Linux에서 기존 실행 테스트가 통과해 묻지 않고 지나가는 사람의 동작이 같고 역할 실행 `-l`·`-a`가 계속 권한 우회로 시작함을 보여요(바뀌는 단언은 glm에 저장된 `auto`가 권한 우회로 읽히는 한 곳뿐이에요) · verify: `cargo nextest run --locked --offline --test launcher_permissions_setting --test launcher_role_flags --test launcher_roleless --test launcher_retire_role_flags --test launcher_resume_cli`
- AC-4 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-8, REQ-9): 도움말과 온라인 문서 `start/first-run`·`setup/sessions`의 네 언어가 질문과 보기, 한 번만 묻는 규칙, glm 규칙을 말해요 · verify: `cargo nextest run --locked --offline --test help_layout --test windows_unix_gate_scan` 와 문서 쪽 파일의 `grep -l role_access` 여덟 개

## Interview

- Q1: 모델 단계에 권한 모드 질문을 더하고 glm은 항상 권한 우회로 두는 이 SPEC을 승인할까요? → A: "승인 (Recommended)"(사용자 선택 2026-12-11 14:29 KST, 결정 로그 227행; 승인 digest는 리더가 head 90af749699080caf4efb136ac2a2b94acee3e420에서 `moai spec show`로 읽은 `sha256:8286c2a0c035d2353234042802a3bc2abaa243f9abc7534766e49ea7aea287bb`).

- Q2: 역할 실행 `-l`·`-a`가 `launcher.role_access`를 따를까요, 계속 권한 우회일까요? → A: "역할 실행은 계속 우회"(사용자 선택 2026-12-11 14:55 KST, 결정 로그 229행). 고친 SPEC은 "승인"(2026-12-11 15:00 KST, 결정 로그 230행; 승인 digest는 리더가 head 4161f5d449f568b923f5da35ac3009e85dd87a7f에서 `moai spec show`로 읽은 `sha256:49a23f750d0c02571ea4f1c57dc8aaca6689d3d9d833618a78cdbcb22622562d`).

## Scope

- write: `src/model_effort_questions.rs`, `src/update_models.rs`, `src/update.rs`, `src/session.rs`, `src/help.rs`, `src/main.rs`(`--permissions` 도움말 주석 한 문장만)와 `tests/fixtures/help/*.txt`, `skills/moai/references/internal/interview.md`(질문은 인터뷰가 아니라 모델 단계에서 물어 이번에는 고치지 않아요), `tests/update_first_run_access_cli.rs`, `tests/update_model_pick.rs`, `tests/update_model_step_reachable_tty.rs`, `tests/launcher_retire_role_flags.rs`·`tests/launcher_permissions_setting.rs`·`tests/launcher_settings_receipt.rs`·`tests/models_revert_cli.rs`·`tests/update_command_cli.rs`·`tests/participation_cli.rs`(질문 하나가 더 붙은 모델 단계의 답과 glm의 `auto` 단언만 고쳐요), `docs-site/src/content/docs/start/first-run.md`, `docs-site/src/content/docs/setup/sessions.md`, 그리고 `ko`·`ja`·`zh` 아래 같은 두 쪽

## Plan

1. `session.rs`: glm이 `launcher.role_access`의 `auto`를 권한 우회로 읽게 하고 단위 테스트로 굳힌다.
2. `model_effort_questions.rs`: 권한 질문과 호스트 안내, `launcher.role_access`의 계획·적용(기존 digest 묶음과 영수증 경로)을 더한다.
3. `update_models.rs`·`update.rs`: 질문을 모델 단계의 끝에 이어 붙이고, 값이 없으면 단계를 여는 조건을 넓힌다.
4. 도움말·온라인 문서·인터뷰 참조를 고친다(`help.rs`는 공용 파일이라 `card line-lease`로 짧게 쓴다).
5. `cargo fmt --all` 뒤 `check affected --card`를 돌리고 SPEC Result를 채운다. Windows는 not_run으로 적는다.

## Result

- 구현: glm이 저장된 `auto`를 권한 우회로 읽어요(`session.rs`). `moai update`의 모델 단계가 `launcher.role_access`가 비어 있고 Claude Code가 설치된 동안 권한 질문(auto 기본 / 우회, 공식 경고 문구 포함)을 한 번 물어요. 답은 기존 digest 묶음 적용과 되돌릴 수 있는 영수증으로 저장돼요. 역할 실행(`-l`, `-a`)은 `role_access`와 상관없이 우회로 시작해요(`main.rs`는 바꾸지 않았어요).
- 문서: `--permissions` 도움말 문장, 도움말 골든 4개, 온라인 문서 `start/first-run`·`setup/sessions`의 en·ko·ja·zh 8쪽을 고쳤어요. 인터뷰 참조는 질문이 모델 단계에 있어 고치지 않았어요.
- 테스트: `session::tests` 3개, `model_effort_questions::tests` 3개, `tests/update_first_run_access_cli.rs`(yes 저장·영수증 되돌리기·no와 깨진 파일·저장된 값 재질문 없음·Claude 없음·단계 열림 조건). 기존 `update_model_pick`, `update_model_step_reachable_tty`, `launcher_retire_role_flags`, `launcher_permissions_setting`은 질문 하나가 더 붙은 흐름과 glm의 `auto` 단언만 고쳤어요.
- not_run: Windows, 실제 cc의 auto 모드 차단 측정(비목표).
