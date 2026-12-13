---
id: SPEC-20261213-go-hook-v3-formats
title: "v3 릴리스가 깐 pre-commit 훅을 v4가 알아보고 바꿔요"
status: approved
revision: 1
created: 2026-12-13
approval:
  by: user
  at: 2026-12-13
  basis: "카드 결정 노트 15082와 결정 기록 324행(리더 기록): 사용자가 리더 채팅에서 '추천안대로 승인'을 골랐어요. 레인은 옮기기 전에 head ff6e132f1a에서 moai spec show 로 같은 approval_digest 를 확인했어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:9d4a03d90521a1baef49764d97396a3895fbb0b062b986bc3c4b2c000240e57b"
---

# v3 릴리스가 깐 pre-commit 훅을 v4가 알아보고 바꿔요

## Intent

v3.1.2 템플릿이 설치한 pre-commit 훅은 머리줄이 `# MoAI-ADK pre-commit hook — fast subset (gofmt + go vet) + heavy gate (moai gate)`이고 본문이 `if ! moai gate; then`이에요. v4의 `moai git-hooks-plan`은 v3.2.0 형식(머리줄 `… + opt-in heavy gate (moai gate)`, 본문 `MOAI_PRECOMMIT=1 moai gate`)만 v3 훅으로 알아봐서, v3.1.x 훅을 사용자 훅으로 남겨(kept) 둬요. 그 훅은 v4에 없는 `moai gate`(종료 코드 2)를 매 커밋마다 불러서 커밋이 막혀요(GitHub #3249). 이 SPEC은 v3 릴리스 태그가 실제로 배포한 훅 형식을 모두 모아 어느 것이 양성 증명이 되는지 못 박고, v3.1.x 형식을 v3 훅으로 알아보게 하며, 알아보지 못한 훅이 `moai gate`를 부르면 그 사실을 계획에 적어요. 머리줄과 명령 줄을 함께 요구하는 원칙은 그대로예요.

## Docs

- 사용자 문서는 바뀌지 않아요. `moai git-hooks-plan`이 알아보는 v3 pre-commit 훅이 늘고, 못 알아본 훅이 `moai gate`를 부르면 kept 이유에 그 사실이 들어가요.
- 아래 표는 v3 저장소(읽기 전용 참조)의 태그별 템플릿 `internal/template/templates/.git_hooks/<훅>` 내용을 sha256 앞 12자리로 요약한 거예요.

| 훅 | 태그 | sha256(앞 12) | 머리줄 | 명령 줄 | 인식 |
| --- | --- | --- | --- | --- | --- |
| pre-commit | v3.0.0-rc7 | e9a4e899204c | `… fast subset (gofmt -l + go vet on staged Go files)` | 없음 | 사용자 훅으로 둬요(`moai` 명령을 부르지 않아 커밋을 막지 않아요) |
| pre-commit | v3.0.0-rc8 | 1743f6a59603 | 위와 같음 | 없음 | 사용자 훅으로 둬요(같은 이유) |
| pre-commit | v3.0.0-rc10 ~ v3.0.1 | (템플릿 없음) | - | - | 배포한 파일이 없어요 |
| pre-commit | v3.1.0-rc.0 ~ v3.1.2 | 10060b4dab65 | `… fast subset (gofmt + go vet) + heavy gate (moai gate)` | `if ! moai gate; then` | 이번에 알아봐요 |
| pre-commit | v3.2.0 | b3e0c82ce73d | `… + opt-in heavy gate (moai gate)` | `MOAI_PRECOMMIT=1 moai gate` | 이미 알아봐요 |
| pre-push | v3.0.0-rc1, rc2 | 97699f8d42c9 | `… runs make ci-local; logs invocation outcome` | 없음 | 사용자 훅으로 둬요 |
| pre-push | v3.0.0-rc4 ~ rc7 | 7fa11013afed | 위와 같음 | `moai hook pre-push` | 이미 알아봐요 |
| pre-push | v3.0.0-rc8 ~ v3.1.2 | 594eacfed979 | 위와 같음 | `moai hook pre-push` | 이미 알아봐요 |
| pre-push | v3.2.0 | cb30c601eebd | 위와 같음 | `moai hook pre-push` | 이미 알아봐요 |

## Non-goals

- 사용자가 고친 훅이나 머리줄만 같은 훅을 v3 훅으로 보는 것. 증명은 머리줄과 명령 줄을 함께 요구해요.
- 사용자 훅을 지우거나 덮어쓰는 새 경로. 교체는 이미 있는 `git-hooks-apply` 경로(옛 훅을 되돌릴 폴더에 옮기고 v4 훅을 설치)를 그대로 써요.
- v3 저장소에 쓰는 것. 그 저장소는 읽기만 해요.
- v4에 `moai gate`를 다시 만드는 것.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a pre-commit hook carries, inside its first 10 lines, the header line `# MoAI-ADK pre-commit hook — fast subset (gofmt + go vet) + heavy gate (moai gate)` and carries the line `if ! moai gate; then` in its body, `moai git-hooks-plan` shall list it among `go_hooks`. · failure: none — 알아보지 못하면 지금처럼 kept로 남고 아무것도 지우지 않아요.
- REQ-2: When a pre-commit hook carries only that header line or only that command line, `moai git-hooks-plan` shall keep it as a user hook. · failure: none — kept는 훅을 그대로 둬요.
- REQ-3: When a hook is kept for lack of proof and a line of its text calls `moai gate`, `moai git-hooks-plan` shall state in the kept reason that this version has no `moai gate` command and that commits fail until the hook is replaced by hand. · failure: none — 이유 글만 더해져요.
- REQ-4: The recognition shall keep treating the v3.2.0 pre-commit text and every pre-push text that carries `moai hook pre-push` as v3 hooks.
- REQ-5: The recognition shall keep the pre-commit texts of v3.0.0-rc7 and v3.0.0-rc8 and the pre-push text of v3.0.0-rc1 as user hooks, because none carries a command line.
- REQ-6: When `moai git-hooks-apply` replaces a v3.1.2 pre-commit hook in a temporary repository, a following commit shall pass. · failure: none — 교체가 없으면 계획만 남고 훅은 그대로예요.

## Acceptance

- AC-1 (REQ-1): 실제 v3.1.2 pre-commit 전문을 픽스처로 두고, 계획이 그것을 `go_hooks`에 올려요 · verify: `cargo test --locked --offline --test git_hooks_cli recognition_the_v3_1_2_pre_commit`
- AC-2 (REQ-2): 머리줄만 있는 훅과 명령 줄만 있는 훅은 kept예요 · verify: `cargo test --locked --offline --test git_hooks_cli recognition_a_v3_1_header_or_command_alone`
- AC-3 (REQ-3): 못 알아본 훅에 `moai gate` 호출 줄이 있으면 kept 이유가 그 사실을 말하고, 없으면 지금 이유 그대로예요 · verify: `cargo test --locked --offline --test git_hooks_cli recognition_a_kept_hook_that_calls_moai_gate`
- AC-4 (REQ-4, REQ-5): v3.2.0 pre-commit과 pre-push 세 형식은 알아보고, rc7·rc8 pre-commit과 rc1 pre-push는 kept예요(각 픽스처의 sha256 앞 12자리가 위 표와 같아요) · verify: `cargo test --locked --offline --test git_hooks_cli recognition_every_v3_release_format`
- AC-5 (REQ-6): 임시 저장소에서 v3.1.2 훅을 `git-hooks-apply`로 바꾼 뒤 커밋이 통과해요 · verify: `cargo test --locked --offline --test git_hooks_cli lifecycle_a_v3_1_2_hook_is_replaced_and_the_commit_passes`

## Scope

- write: `src/git_hooks/mod.rs`
- write: `tests/git_hooks_cli.rs`
- write: `tests/fixtures/go_hooks/v3.1.2-pre-commit.sh`, `tests/fixtures/go_hooks/v3.1.2-pre-push.sh`, `tests/fixtures/go_hooks/v3.2.0-pre-commit.sh`, `tests/fixtures/go_hooks/v3.0.0-rc7-pre-commit.sh`, `tests/fixtures/go_hooks/v3.0.0-rc8-pre-commit.sh`, `tests/fixtures/go_hooks/v3.0.0-rc1-pre-push.sh`, `tests/fixtures/go_hooks/v3.0.0-rc5-pre-push.sh`, `tests/fixtures/go_hooks/v3.2.0-pre-push.sh`
- write: `.moai/specs/SPEC-20261213-go-hook-v3-formats/spec.md`
- read-only: v3 저장소(작업 폴더 밖의 형제 저장소, `git show <태그>:<경로>`로만 읽어요)
- forbidden: `src/hooks.rs`, `src/ledger/**`, `tests/areas.toml`

실제 사용자 장부와 HOME과 `.git/hooks`는 쓰지 않아요. 테스트와 위험 경로 실행은 임시 저장소와 임시 HOME만 써요.

## Plan

1. v3 저장소의 태그마다 훅을 `git show`로 읽어 위 표를 채워요(읽기 전용, 이미 했어요). 픽스처는 그 바이트 그대로 두고, 테스트가 sha256 앞 12자리를 표와 맞춰 봐요.
2. `tests/git_hooks_cli.rs`에 실패하는 테스트를 먼저 써요(AC-1~AC-5).
3. `src/git_hooks/mod.rs`의 `go_proof`가 pre-commit에 대해 (머리줄, 명령 줄) 쌍 두 개를 받게 해요. 쌍마다 머리줄이 앞 10줄 안에 있고 명령 줄이 본문에 있어야 하는 원칙은 같아요.
4. `recognize`의 마지막 가지가 본문에 `moai gate`를 부르는 줄이 있으면 이유를 REQ-3 글로 바꿔요.
5. 임시 저장소에서 v3.1.2 훅으로 바꾸고 커밋이 통과하는지 직접 돌려요(AC-5와 같은 경로).

## Risks

- 명령 줄을 `if ! moai gate; then` 한 줄로 못 박아서, 사용자가 같은 줄과 머리줄을 둘 다 복사해 넣으면 v3 훅으로 보여요. 이미 v3.2.0 형식에도 같은 한계가 있고, 교체는 옛 훅을 되돌릴 폴더에 보관해요.
- `moai gate` 호출 줄을 찾는 규칙이 너무 넓으면 이유 글이 엉뚱한 훅에 붙어요. 주석 줄(`#`로 시작)은 세지 않아요.
- v3 저장소에 없는 개발 빌드의 훅은 알아보지 못해요. 그런 훅은 kept로 남고 REQ-3 글이 원인을 알려 줘요.

## Decisions

승인 대상에 아래 추천안이 들어 있어요. 다른 선택이면 승인 전에 고쳐요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | rc7·rc8 pre-commit과 rc1·rc2 pre-push(명령 줄이 없는 형식)는 알아보지 않고 kept로 둬요 | 레인 추천. 명령 줄이 없으면 머리줄 하나뿐이라 사용자 훅과 구별하지 못하고, 그 훅들은 `moai` 명령을 부르지 않아 커밋을 막지도 않아요 | 쌍 목록에 형식 하나를 더해요 |
| D-2 | v3.1.x 증명 명령 줄은 `if ! moai gate; then` 한 줄이고, 못 알아본 훅의 `moai gate` 호출 줄은 안내 글에만 써요(지우는 근거로 쓰지 않아요) | 레인 추천. 지우는 경로는 증명 규칙 하나로 두고, 안내 글은 읽기 전용이에요 | 안내 글 가지만 지워요 |

## Interview

- Q1: `SPEC-20261213-go-hook-v3-formats` revision 1을 승인할까요(D-1 명령 줄 없는 rc 훅은 kept, D-2 v3.1.x 증명 명령 줄과 안내 글 범위)? 리더 채팅의 질문이에요. Decisions 표의 두 항목은 승인 대상에 든 추천안 그대로예요. -> A: '추천안대로 승인' (결정 기록 324행)

## Result

2026-12-13 23:2x KST, 구현 head 946ac1fe9d 기준이에요.

- 바뀐 것: `src/git_hooks/mod.rs`의 pre-commit 증명이 (머리줄, 명령 줄) 쌍 둘이에요. v3.1.0-rc.0~v3.1.2 형식(`… + heavy gate (moai gate)` + `if ! moai gate; then`)이 새로 들어갔고, v3.2.0 형식은 그대로예요. 쌍마다 머리줄은 앞 10줄 안, 명령 줄은 본문에 있어야 해요. 못 알아본 훅에 `#`로 시작하지 않는 `moai gate` 호출 줄이 있으면 kept 이유가 "이 버전엔 없는 명령이라 손으로 바꿀 때까지 커밋이 실패해요"를 말해요.
- 표(Docs)는 v3 저장소 읽기 전용 `git show <태그>:internal/template/templates/.git_hooks/<훅>`으로 만들었고, 여섯 형식을 `tests/fixtures/go_hooks/`에 바이트 그대로 두었어요. 테스트가 sha256 앞 12자리를 표와 맞춰 봐요.
- AC-1~AC-5 모두 `cargo test --locked --offline --test git_hooks_cli`로 통과했어요(42건, 새 테스트 6건). 이웃 테스트(`update_git_hooks_cli`, `go_hooks_migrate`, `go_hooks_preview`, `update_tux_git_hooks`, `home_tidy_cli`, `integration_guard_install`)도 통과했어요.
- 위험 경로 실행: 레인 워크트리 아래 임시 저장소에 실제 v3.1.2 훅을 넣고 `moai git-hooks-plan`이 `go_hooks: pre-commit`, `kept: []`를 냈어요. 교체 전 커밋은 `unrecognized subcommand 'gate'`로 막혔고(종료 1), `moai git-hooks-apply --confirm-git-hooks <토큰>`으로 교체한 뒤 같은 커밋이 통과했어요. 옛 훅은 `moai-retired-<스탬프>/`에 남았어요.
- 가드 뮤턴트: 새 쌍의 명령 줄 변경, 쌍의 `&&`를 `||`로, `moai gate` 안내 가지 끄기 — 세 가지 모두 해당 테스트가 종료 101로 빨개졌어요.
- 리뷰 보완: pre-push rc4~rc7 형식(`7fa11013afed`)과 v3.2.0 형식(`cb30c601eebd`)의 실제 텍스트를 `tests/fixtures/go_hooks/`에 더하고 테스트 둘로 못 박았어요(`git_hooks_cli` 44건 통과).
- not_run: Windows·Linux(이 테스트는 `cfg(unix)`예요).
