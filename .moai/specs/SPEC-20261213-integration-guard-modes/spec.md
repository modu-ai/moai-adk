---
id: SPEC-20261213-integration-guard-modes
title: "통합 브랜치 보호 훅에 enforce·warn·allow 모드 더하기"
status: approved
revision: 1
created: 2026-12-13
approval: {by: user, at: 2026-12-13, basis: "사용자 선택(리더 채팅 질문, 추천값으로 승인, 2026-12-13 19:58 KST; 리더 USER-DECISION 노트 15019, 결정 로그 311행)", digest: "sha256:1f12834581d48e1e5615cebcc0ba0bd5b9454ed6879d27e03073aa73bb5f68d6"}
---

# 통합 브랜치 보호 훅에 enforce·warn·allow 모드 더하기

## Intent

통합 브랜치 보호 훅(`reference-transaction`)은 `moai card land`가 적은 intent 기록과 맞는 이동만 통과시켜요. Codex, Gemini, 사람이 같은 브랜치에 커밋하는 저장소에서는 훅을 끄는 것 말고 길이 없어요(GitHub #3248, 통합 브랜치에 모드를 더하겠다고 그 댓글에 안내했어요). 기본(enforce)은 지금과 똑같이 두고, 사용자가 허락한 저장소에서만 warn 또는 allow를 켜요.

훅만 바꾸면 부족해요. `card land`와 `card land-sync`는 팁이 장부의 마지막 랜딩이 아니면 거절해요(`src/card/drift.rs`). 밖에서 들어온 커밋 하나 뒤에는 다음 랜딩이 막히고, 안내되는 `card drift --restore`는 그 커밋을 버려요. 그래서 랜딩의 drift 판정도 모드를 따라요.

## Docs

통합 브랜치를 MoAI 말고 다른 도구나 사람도 쓰는 저장소를 위한 선택지예요. 프로필 `work_flow.guard`에 `mode: warn` 또는 `mode: allow`와 `committers` 목록을 적고, `moai card guard-mode`로 미리보기를 본 뒤 `--apply`로 켜요. 프로필은 선언만 하고 이 명령이 켜요. 프로필만 고치면 아무것도 바뀌지 않아요. enforce가 기본이고 지금과 같아요. warn은 거절했을 이유를 stderr에 적고 통과시켜요. allow는 목록에 든 커밋터의 fast-forward만 통과시켜요. 커밋터 이메일은 누구나 바꿀 수 있는 표시이고 인증이 아니에요. 사이트(네 언어)와 스킬 글이 세 모드를 설명해요.

## Non-goals

- 훅 스크립트(`install/git-hooks/reference-transaction`)는 바꾸지 않아요. 설치된 훅은 바이트가 같아야 MoAI 것으로 보여요.
- allow 목록에 소스 브랜치 이름을 넣지 않아요. 훅은 어느 브랜치에서 왔는지 받지 못해요.
- `git branch -C`·`-c`가 훅을 부르지 않는 기존 빈틈은 이 SPEC에서 고치지 않아요.
- Claude Code 도구 훅의 통합 브랜치 커밋 거절(`src/hook_bash_boundary.rs`)은 모드와 관계없이 그대로예요.
- 고의로 우회하려는 사람을 막는 장치가 아니에요. `.git`을 직접 고칠 수 있는 사람은 훅을 지울 수 있어요.
- 이 저장소의 `.moai/project.yaml`에는 새 키를 넣지 않아요(옛 moai는 모르는 키가 있는 프로필을 거절해요).

## Requirements

- REQ-1: While no active mode record exists, the reference guard shall decide and word every refusal as the base revision does.
- REQ-2: IF the mode record is not a readable regular file of bounded size with known fields, a known mode and the protected ref, THEN the reference guard shall apply enforce and name the record problem in a refusal.
- REQ-3: The reference guard shall take the active mode only from the mode record in the common git folder.
- REQ-4: When the mode is warn and enforce would refuse a create, move or delete of the integration branch, the reference guard shall let it pass and print the enforce reason on stderr · failure: none — a record that cannot be read is REQ-2
- REQ-5: When the mode is allow and an outside fast-forward meets the committer and environment conditions, the reference guard shall let it pass.
- REQ-6 (REQ-5): IF any of those conditions fails or cannot be read, THEN the reference guard shall refuse the move and name the condition.
- REQ-7: When the intent record names the transaction's ref and new value in allow mode, the reference guard shall judge it by the intent alone · failure: none — a failed intent check is refused as today
- REQ-8: IF a transaction touches a case variant or symbolic alias of the integration branch, THEN the reference guard shall refuse it in every mode.
- REQ-9: When the mode is warn or allow and the tip meets that mode's drift rule, the landing commands shall proceed.
- REQ-10 (REQ-9): IF the tip does not contain the last landed commit or fails the mode's drift rule, THEN the landing commands shall refuse it as drift.
- REQ-11: When `card guard-mode` runs without `--apply`, the command shall write nothing · failure: none — read only
- REQ-12: When `--apply` receives the matching plan digest and a permission reference in the primary worktree, the command shall write the record from the profile declaration.
- REQ-13 (REQ-12): IF the digest differs, the reference is missing or malformed, the worktree is linked or an intent exists, THEN the command shall refuse and write nothing.
- REQ-14: When an applied change to enforce leaves outside commits on the tip, the command shall list them in the preview and record that tip as `accepted_tip` · failure: none — refusals are REQ-13
- REQ-15: IF `work_flow.guard` has an unknown field or mode, or allow with no valid committer, THEN the profile reader shall refuse it without logging values.
- REQ-16: The commands other than `card guard-mode` shall leave the mode record as it is.
- REQ-17: When the declared mode differs from the active one, the `moai update` preview shall show a notice naming `moai card guard-mode` · failure: none — a notice only
- REQ-18: The hook installer shall ship a hook text byte-identical to the base revision.
- REQ-19: The site in four languages and the skill text shall describe the three modes and the command.

## Acceptance

- AC-1 (REQ-1): 모드 기록이 없으면 거절 글이 지금과 바이트까지 같고 기존 guard 테스트가 그대로 통과해요 · verify: `cargo nextest run --offline --locked --test integration_guard_modes -E 'test(ac1_)'` 그리고 `cargo nextest run --offline --locked --test card -E 'test(card_guard_cli)'`
- AC-2 (REQ-2, REQ-3): 프로필만 warn이면 여전히 거절하고, 깨진 JSON·모르는 모드나 필드·큰 파일·폴더·링크·다른 ref의 기록은 enforce예요 · verify: `cargo nextest run --offline --locked --test integration_guard_modes -E 'test(ac2_)'`
- AC-3 (REQ-4): warn에서 commit, reset, delete, update-ref가 통과하고 stderr에 enforce 이유가 나와요 · verify: `cargo nextest run --offline --locked --test integration_guard_modes -E 'test(ac3_)'`
- AC-4 (REQ-5, REQ-6): 목록 커밋터의 fast-forward는 통과하고, 목록 밖·섞인 범위·replace ref·`CLAUDECODE`·reset·delete는 조건을 적고 거절해요 · verify: `cargo nextest run --offline --locked --test integration_guard_modes -E 'test(ac4_)'`
- AC-5 (REQ-7): 틀린 intent는 목록 커밋터여도 거절하고, 맞는 intent는 통과하고 소비돼요 · verify: `cargo nextest run --offline --locked --test integration_guard_modes -E 'test(ac5_)'`
- AC-6 (REQ-8): warn과 allow에서도 대소문자 변형과 symbolic alias는 거절해요 · verify: `cargo nextest run --offline --locked --test integration_guard_modes -E 'test(ac6_)'`
- AC-7 (REQ-9, REQ-10): 밖 커밋 뒤의 실제 랜딩과 land-sync가 warn·allow에서 되고, enforce와 되감기는 여전히 거절해요 · verify: `cargo nextest run --offline --locked --test card -E 'test(guard_mode_)'`
- AC-8 (REQ-11, REQ-12, REQ-13, REQ-14): 미리보기는 아무것도 쓰지 않고, 거절 조건마다 거절하며, 적용과 enforce로 되돌린 뒤의 랜딩이 돼요 · verify: `cargo nextest run --offline --locked --test integration_guard_modes -E 'test(ac8_)'`
- AC-9 (REQ-15): 프로필 키 검증이 모르는 필드·모드와 빈 allow 목록을 거절하고 값을 적지 않아요 · verify: `cargo nextest run --offline --locked --lib guard_key_is_validated`
- AC-10 (REQ-16, REQ-17): install, update, land는 기록을 바꾸지 않고, 선언과 활성이 다르면 update 미리보기가 알려요 · verify: `cargo nextest run --offline --locked --test integration_guard_modes -E 'test(ac10_)'`
- AC-11 (REQ-18): 배포 훅 글의 sha256이 `b45b7a938b0f9790c6f8558da16a513a2b3f485f9bbf07965bd189a1b97feac7` 그대로예요 · verify: `cargo nextest run --offline --locked --test integration_guard_modes -E 'test(ac11_)'`
- AC-12 (REQ-19): 사이트 네 언어와 스킬 두 파일이 세 모드와 명령을 설명해요 · verify: `cargo nextest run --offline --locked --test integration_guard_modes -E 'test(ac12_)'`
- AC-13 (REQ-1): 카드 체크가 `result=PASS`예요 · verify: `moai card ci-check <card> --generation <g>`

## Scope

- write: `.moai/specs/SPEC-20261213-integration-guard-modes/`, `src/card/guard.rs`, `src/card/guard/mode.rs`, `src/card/drift.rs`, `src/card/land.rs`, `src/card/land/sync.rs`, `src/profile.rs`, `src/ops/card.rs`, `src/update.rs`, `tests/integration_guard_modes.rs`, `tests/card/card_land_cli.rs`, `tests/card/card_land_sync_cli.rs`, `tests/cli_success_terminal.rs`, `tools/repo_scans.json`, `skills/moai/workflows/project.md`, `skills/moai/references/flows/next-flow.md`, `skills/moai/references/source-manifest.json`, `docs-site/src/content/docs`
- read-only: `install/git-hooks/reference-transaction`, `src/git_hooks/mod.rs`, `src/git_hooks/update.rs`, `src/card/guard/repoint.rs`, `src/card/landed.rs`, `src/card/land/batch.rs`, `src/hook_bash_boundary.rs`, `src/hook_guards.rs`, `tests/card/card_guard_cli.rs`, `tests/integration_guard_install.rs`, `tests/integration_guard_repoint.rs`, `.moai/project.yaml`
- forbidden: 훅 스크립트 바꾸기, 기본(enforce) 약화, 기존 guard 단언 삭제나 완화, 이 저장소의 프로필에 새 키 넣기

`src/profile.rs`, `src/ops/card.rs`, `tools/repo_scans.json`, `source-manifest.json`은 공유 파일이라 line lease로만 써요.

## Plan

1. 바탕 핀을 먼저 커밋해요: `tests/integration_guard_modes.rs`에 enforce 거절 글(`ac1_`), 훅 sha256(`ac11_`), install·update 뒤 모드 기록이 없음. 바탕에서 초록이어야 해요.
2. `src/profile.rs`의 `guard` 키와 검증, 단위 테스트.
3. `src/card/guard/mode.rs`: 기록 읽기와 enforce로 떨어지는 규칙(`ac2_` 빨강 먼저).
4. `src/card/guard.rs`: 바뀌지 않는 `judge` 바깥에서 warn과 allow를 잇기(`ac3_`~`ac6_`).
5. `src/card/drift.rs`와 `land.rs`·`land/sync.rs`의 두 호출, `card drift` 보기도 같은 판정(랜딩 테스트 `guard_mode_`).
6. `card guard-mode` 미리보기와 적용, `src/ops/card.rs`, `card guard` 도움말, `cli_success_terminal` 한 줄(`ac8_`).
7. `src/update.rs`의 알림(`ac10_`).
8. 문서: `setup/host-settings.md`의 "Guard modes" 절(네 언어)과 `concepts/agentic-git-flow`, `workflow/review-and-merge`, `help/glossary`의 한 곳씩, `project.md`, manifest, 스캔 규칙(`ac12_`). `next-flow.md`는 지금 다른 카드가 쥐고 있어서 풀린 뒤에 57행을 고쳐 써요(8191바이트 상한).
9. `cargo fmt --all`, AC 대상, guard mutant, 일회용 저장소에서 위험 경로 실행(enforce, warn, allow, 밖 커밋 뒤 랜딩), 카드 체크, `## Result`.

## Risks

- 아무 세션이나 만든 permission reference로 `--apply`를 부를 수 있어요(`guard-repoint`와 같아요). 문서에 적어요.
- allow는 신원이 아니에요. 커밋터 이메일은 누구나 바꿀 수 있고, 같은 이메일을 쓰는 도구는 모두 통과해요.
- warn·allow에서는 drift 판정이 느슨해져요. enforce의 drift가 그대로임을 테스트가 보여야 해요.
- 기록을 읽다가 나는 모든 오류는 enforce로 가야 해요. 분기마다 뮤턴트를 만들어요.
- 밖 커밋은 리뷰를 거치지 않아요. 목록 사람이 리뷰 안 한 레인 브랜치를 손으로 머지할 수 있고, 빨간 밖 커밋이 랜딩을 막을 수 있어요. 랜딩의 로컬 검사가 그 커밋까지 보는지는 확인하지 못했어요.
- 섞인 저장소에서 통합 브랜치를 체크아웃해 둔 워크트리를 랜딩이 어떻게 갱신하는지는 확인하지 못했어요.

## Interview

- none: 승인 전이에요. 승인할 때 D-1~D-8(추천값)을 함께 물어요. 사용자가 다르게 고르면 SPEC을 고치고 digest를 다시 보내요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 모드는 프로필이 선언하고, 사용자가 허락한 로컬 명령 `card guard-mode --apply`가 켜요. 기록은 공용 git 폴더의 `moai/guard-mode`예요 | 프로필 편집만으로 약해지지 않고, `HOME=…`으로 고를 수 없고, 옛 moai는 enforce예요(리더가 설계로 받음). 댓글이 "프로필의 모드"라고 안내해서 문서는 "프로필이 선언하고 명령이 켠다"고 적어요 | 프로필만 읽기 |
| D-2 | warn·allow에서는 밖 커밋 뒤의 랜딩을 받아요(마지막 랜딩을 담은 팁) | 막으면 두 모드를 MoAI 랜딩과 함께 쓸 수 없어요 | 랜딩은 그대로 엄격하게 |
| D-3 | allow 항목은 커밋터 이메일만이에요 | 훅은 소스 브랜치를 받지 못해서 "브랜치 이름" 항목은 믿게 확인할 수 없어요 | 환경 표시 더하기 |
| D-4 | allow 모드에서도 `CLAUDECODE`가 켜진 세션은 목록으로 통과하지 않아요 | 에이전트 커밋은 `card land`로 들어와야 해요 | 다른 사람과 같게 |
| D-5 | warn에서도 대소문자 변형과 symbolic alias는 거절해요 | 이 모양은 브랜치 보호를 깨뜨려요 | warn에서 통과 |
| D-6 | 목록 커밋터의 delete와 history 되감기는 allow에서 거절해요 | 지우기와 되감기는 남의 커밋을 잃게 해요 | 허용 |
| D-7 | 에이전트 세션에서 약하게 하는 것은 `guard-repoint`처럼 plan digest와 permission reference로 해요 | 터미널 요구가 더 세지만 사용자가 직접 입력해야 해요 | 실제 터미널 요구 |
| D-8 | v4.2650.2를 2026-12-14 09:00 KST(ISO 주 변경) 전에 못 올리면 4.2651.0으로 내요 | HeadVer 규칙이에요. 릴리스를 맞추려고 검사를 줄이지 않아요 | 이 릴리스에서 빼기 |
| D-9 | 요구사항이 12개를 넘지만 SPEC 하나로 둬요 | 훅 판정, 랜딩의 drift, 명령이 같은 모드 정의를 써서 나누면 정의가 두 곳에 생겨요 | 훅과 랜딩·명령으로 나눠 `parent`로 잇기 |

## Result

- 바탕 핀(`281350e6d8`): 바꾸기 전 소스에서 거절 글, 훅 sha256, install·update 뒤 모드 기록 없음을 12개 테스트로 고정했고 통과했어요.
- 구현(`4388619f73`): 프로필 `work_flow.guard`, `src/card/guard/mode.rs`의 기록 읽기와 `card guard-mode`, 훅의 warn·allow, 랜딩의 drift 판정, `moai update` 알림을 넣었어요. 바탕 핀은 지우거나 약하게 하지 않았고, 공통 도우미로 옮겼어요. 훅 스크립트는 그대로예요.
- 문서(`0d99e9947c`): 사이트 네 언어의 "Guard modes" 절과 다른 세 문서, `project.md`, manifest, 스캔 표를 맞췄어요. `skills/moai/references/flows/next-flow.md`의 보호 훅 줄도 모드를 적게 고쳤어요.
- SPEC에 없던 선택: `--apply`는 선언 모드가 이미 활성이거나 guard 기록이 없거나 프로필을 못 읽으면 거절해요. `accepted_tip`은 쓸 수 있는 warn·allow 기록에서 enforce로 좁힐 때만 적고, 마지막 랜딩을 담은 동안만 써요. update 알림은 primary 워크트리에서만 나와요.
- 남은 빈틈: git grafts나 `GIT_SHALLOW_FILE`을 쓰면 allow가 보는 커밋 범위를 줄일 수 있어요(고의 우회는 Non-goals). `O_NOFOLLOW|O_NONBLOCK`은 바꿔치기 경합용이라 뮤턴트가 없어요.
- AC-1: met — `integration_guard_modes`의 `ac1_` 전부와 `card_guard_cli` 통과.
- AC-2: met — `ac2_` 통과, 가드 뮤턴트 11개 exit 100.
- AC-3: met — `ac3_` 통과.
- AC-4: met — `ac4_` 통과.
- AC-5: met — `ac5_` 통과.
- AC-6: met — `ac6_` 통과.
- AC-7: met — `--test card`의 `guard_mode_` 랜딩·land-sync 테스트 통과(`card_guard_cli`·`card_land`와 함께 374/374).
- AC-8: met — `ac8_` 통과.
- AC-9: met — `--lib guard` 48/48(`guard_key_is_validated` 포함).
- AC-10: met — `ac10_` 통과.
- AC-11: met — `ac11_` 통과, sha256 그대로.
- AC-12: met — 사이트 네 언어, `project.md`, `next-flow.md`의 `ac12_` 4개 통과. `next-flow.md`는 리더 결정(노트 15063)대로 57행만 고쳤고, 파일은 8172바이트(상한 8191)예요.
- AC-13: 카드 체크 결과는 READY note에 적어요.
