---
id: SPEC-20261218-project-team-mode
title: "/moai project에 혼자/팀 질문과 카드 체크 Actions 질문"
status: draft
revision: 1
created: 2026-12-18
approval: {by: user, at: 2026-12-18, basis: "사용자 승인 2026-12-19 08:17 KST: SPEC-20261218-project-team-mode 1판(D-3 Actions 문항 포함), 리더 채팅 AskUserQuestion '승인'", digest: "sha256:963b7f9cb0edb9a4d5ccabf90321acf1bece4e691031ae99b3e50a8278479d36"}
---

# /moai project에 혼자/팀 질문과 카드 체크 Actions 질문

## Intent

사용자 결정 333(2026-12-14)의 제품 쪽이에요. NeXT-Flow를 고른 프로젝트가 혼자 쓰는지 팀으로 쓰는지에 따라 통합 브랜치의 자리가 달라요. 혼자면 지금처럼 `NeXT` 같은 통합 브랜치가 쌓이고 `main`으로는 릴리스 PR만 가요. 팀이면 개발자마다 자기 통합 브랜치 `next/<이름>`에 랜딩하고, 쌓인 결과는 GitHub Flow대로 사람 리뷰와 CODEOWNERS를 거치는 PR로 `main`에 가요. `/moai project`가 이 한 가지를 묻고, 팀이면 프로필에 적고, 랜딩한 뒤 `main` PR 단계를 안내해요. 같은 질문 흐름에 "카드 체크를 Actions로 할지" 문항(카드 체크 Actions 설정의 남은 기준)도 함께 넣어요.

## Docs

`/moai project`에서 NeXT-Flow를 고르면 "혼자 쓰나요, 팀으로 쓰나요?"를 한 번 물어요. 혼자(추천)면 지금과 같아요. 팀이면 통합 브랜치가 `next/<이름>`(이름은 `git config user.name`을 영문 소문자와 하이픈으로 바꾼 값, 쓸 수 없으면 사용자가 입력)이 되고, 프로필에 `work_flow.team_mode: true`가 적혀요. 팀 모드에서 리더가 랜딩을 마치면 `gh pr create --base main --head next/<이름>`을 안내해요(사람 리뷰와 CODEOWNERS는 그 PR에서). GitHub 원격과 `gh` 로그인이 있는 프로젝트에는 "카드 체크를 GitHub Actions로 돌릴까요?"도 한 번 물어요. 공개 저장소는 무료이고 비공개는 Actions 사용 시간이 든다고 안내해요. 장부는 개인 로컬 그대로예요.

## Non-goals

- 문서(docs-site) 쪽 설명은 별도 문서 카드가 맡아요.
- 팀 사이에 카드 장부를 공유하는 일. 장부는 개인 로컬이에요.
- `main`으로 가는 PR을 `moai` 명령이 대신 열거나 머지하는 일. 안내만 하고 PR은 사람이 열어요.
- 팀 모드에서 CODEOWNERS나 브랜치 보호 규칙을 써 넣는 일.

## Requirements

- REQ-1: When the user picks the local flow in `/moai project`, the interview shall ask one solo-or-team selection with solo recommended. · failure: none — a cancelled or unanswered selection records nothing and the project stays solo.
- REQ-2: When the user picks team, the plan shall record `work_flow.team_mode: true` and `work_flow.integration_branch: next/<name>` in the profile.
- REQ-3 (REQ-2): IF no usable `<name>` can be derived from `git config user.name` and the user gives none, THEN the plan shall leave the integration branch and `team_mode` as the profile holds them. · failure: none — nothing is written.
- REQ-4: When the user picks solo, the plan shall leave the profile's `integration_branch` and `team_mode` unchanged. · failure: none — solo writes no new key.
- REQ-5: When `work_flow.team_mode` is true, the profile reader shall accept the key as a boolean and refuse any other value.
- REQ-6 (REQ-5): IF the profile holds a non-boolean `work_flow.team_mode`, THEN the profile reader shall refuse the profile with an `invalid work_flow setting` message that logs no value.
- REQ-7: When `work_flow.team_mode` is true and a landing batch has landed, the leader route text shall tell the leader to name the `gh pr create --base main --head <integration branch>` step to the user. · failure: none — it is guidance text and no command opens the PR.
- REQ-8: When detection finds a GitHub remote and a `gh` login, the interview shall ask one question whether the card check runs on GitHub Actions, with a plain-words note that public repositories run free and private ones use Actions minutes. · failure: none — a missing remote or login asks nothing, so the default `local` stands.
- REQ-9 (REQ-8): IF the user answers the Actions question, THEN the plan shall record `work_flow.card_check` as `actions` or `local`.

## Acceptance

- AC-1 (REQ-1, REQ-4): `internal/interview.md` lists the solo-or-team row under `NeXT-Flow follow-ups` with solo as the recommended option, and `workflows/project.md` names it in the first follow-up call · verify: `cargo test --test project_team_mode interview_lists_team_row`
- AC-2 (REQ-2, REQ-3): a team pick plans `integration_branch` `next/<name>` and `team_mode` true, and a name that cannot be derived plans nothing · verify: `cargo test --test project_team_mode team_pick_records_branch_and_flag`
- AC-3 (REQ-4): a solo pick plans the same profile as before · verify: `cargo test --test project_team_mode solo_pick_changes_nothing`
- AC-4 (REQ-5, REQ-6): the profile reader accepts `team_mode: true` and refuses `"yes"` · verify: `cargo test --lib profile::tests::team_mode_key`
- AC-5 (REQ-7): `workflows/leader.md` names the `gh pr create --base main` step for a team profile · verify: `cargo test --test project_team_mode leader_text_names_main_pr`
- AC-6 (REQ-8): the interview text carries the Actions row with the free/paid note and the remote-and-login condition · verify: `cargo test --test project_team_mode interview_lists_actions_row`

## Scope

- write: `skills/moai/workflows/project.md`, `skills/moai/references/internal/leader-io.md`, `skills/moai/references/internal/interview.md`, `tests/project_team_mode.rs`, `.moai/specs/SPEC-20261218-project-team-mode/`
- shared (line-lease): `src/profile.rs` (the `team_mode` field and its check), `tools/repo_scans.json` (the reader entry of the new test); the source manifest holds no per-file hash, so it needed no write
- read-only: `src/profile.rs` readers, `internal/questions.md`
- forbidden: `.github/`, `CLAUDE.md`, `.moai/project.yaml`, the landing code under `src/card/land*`

## Plan

1. Write the failing tests (`tests/project_team_mode.rs`, a `profile.rs` unit test for `team_mode`).
2. Add the `team_mode` field and its check to `WorkFlowSettings` through a line lease on `src/profile.rs`.
3. Add the solo-or-team row and the Actions row to `internal/interview.md`, and the call layout to step 3 of `workflows/project.md`.
4. Add the "after a landing, open the PR to main" step to `workflows/leader.md`.
5. Refresh the source manifest digests through a line lease, then run the card check.

## Risks

- The profile's `deny_unknown_fields` means an installed `moai` older than this field refuses a profile that holds `team_mode`; the Decisions table sets the order (install first).
- `leader.md` is also changed by two other open cards; the lander joins the second head once. This SPEC edits one added paragraph only.
- The second follow-up call grows to three rows (Minimal checks, Landing check, Actions); the three-question limit of the call still holds.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | Solo is the recommended and default option; team writes `team_mode` and `next/<name>` | The card body, user decision 333 | Remove the row and the key |
| D-2 | `<name>` comes from `git config user.name` as lowercase ASCII with hyphens; otherwise the user types it | Smallest source that needs no new question | Ask the name always |
| D-3 | The Actions question (the open criterion of the card-check-on-Actions card) is covered here as a third row of the second follow-up call, shown only with a GitHub remote and a `gh` login | One question flow, three-row limit kept | Move it to its own card |
| D-4 | The main PR step is leader guidance text; no command opens the PR | Core rule 3, smallest change; the PR needs a person's review | Add a command through a later card |

## Result

구현 에이전트가 2026-12-19에 채웠어요. 기준 `dfb301b993`(로컬 NeXT 끝). 빌드 폴더는 이 worktree의 `target/`, macOS arm64, cargo는 `moai heavy-slot-acquire` 슬롯 안에서 한 번에 하나.

- AC-1…AC-3, AC-5, AC-6: 구현 전 `cargo test --test project_team_mode`는 exit 101에 4개 FAILED(통과 1개는 솔로 기준선). 구현 뒤 같은 명령은 exit 0, 5 passed.
- AC-4: `cargo test --lib profile::tests::team_mode_key`는 exit 0, 1 passed. 불리언 외 값(`"yes"`, `"true"`, `1`, 배열)은 `invalid work_flow setting: team_mode must be true or false`로 거부하고 값은 출력하지 않아요. `null`은 키가 없는 것과 같아요.
- 계획과 다르게 한 곳(바이트 상한 때문에): `workflows/leader.md`는 상한(10873바이트)에 닿아 있어 건드리지 않았어요. 팀 모드 랜딩 뒤 PR 단계(REQ-7)는 리더 경로가 읽는 `internal/leader-io.md`의 새 절 `Team mode after a landing`에 적었어요. 같은 이유로 SPEC Scope의 쓰기 파일을 `leader-io.md`로 바꿨어요.
- 계획과 다르게 한 곳(다른 SPEC의 표를 고정한 테스트 때문에): 두 질문 행은 `NeXT-Flow follow-ups` 표가 아니라 같은 파일의 새 절 `Team and Actions follow-ups`에 두었어요. 호출당 질문은 세 개 이하를 지켜요. 기존 표의 행 이름과 문장을 고정한 `project_next_flow_setup`, `token_rules_text` 테스트는 바꾸지 않았어요.
- 소스 매니페스트는 파일별 해시가 없어 쓰지 않았어요. 새 테스트의 스킬 문서 읽기는 `tools/repo_scans.json`의 `reads-skills`에 등록했어요(공유 파일, 줄 임대).
- 한 번 본 실패: `heavy_resources_cli`의 `res_ac10…`는 디스크 여유 9%로 거부돼서 났어요(이 변경과 무관한 환경 문제). 이 변경이 닿지 않은 테스트예요.
- 이전 설치 순서: `team_mode` 키가 든 프로필은 이 변경이 들어가기 전의 `moai`가 거부해요(`deny_unknown_fields`). 설치 먼저, 프로필 기록은 그다음이에요.
