---
id: SPEC-20261209-next-flow-rename
title: "옛 이름 m-flow/M-Flow를 모두 NeXT-Flow로: 프로필 값 이관, 보이는 문구, 브랜치 이름, 재발 스캔"
status: approved
revision: 1
created: 2026-12-09
branch: spec/next-flow-rename-20261209
approval: {by: user, at: 2026-12-09, basis: "리더의 USER-DECISION 노트 13839(결정 로그 143행): 사용자 위임 결정 131(2026-12-09)에 따라 리더가 이 head의 SPEC을 추천값대로 승인했어요. 승인 digest는 리더가 head 6619307a49af88ed6316bb5e72183963dfde334b의 spec.md로 `moai spec show`를 돌려 읽은 값이고, 작성 레인이 같은 head에서 같은 값을 다시 읽어 이 블록으로 옮겨 적었어요.", digest: "sha256:53956ed4fb26553cef1c13aae0b0d02e45af7d783e1e71d3146cdfd2a458c616"}
---

# 옛 이름 m-flow/M-Flow를 모두 NeXT-Flow로: 프로필 값 이관, 보이는 문구, 브랜치 이름, 재발 스캔

## Intent

이름 바꾸기 `SPEC-20261122-next-flow`는 표시 이름을 NeXT-Flow로 바꾸고 저장 값 `m-flow`는 "읽기만 하는 옛 값"으로 남겼어요. 그런데 (1) 이 저장소 자신의 `.moai/project.yaml`이 아직 `m-flow`를 저장하고 있어서 레인 시작 질문이 "흐름이 m-flow라 한 장씩"이라고 잘못 권했고(사용자 지적, 2026-12-09), (2) `bundle build`가 여전히 `m-flow/bundle-<date>-<n>` 브랜치를 만들고, (3) help와 모듈 주석 몇 곳이 옛 이름을 말하고, (4) 옛 값이 다시 문구로 심기는 것을 막는 스캔이 스킬의 표시 이름(`M-Flow`) 한 줄 규칙뿐이에요. 이 SPEC은 저장 값을 next-flow로 이관하는 단계를 더하고, 보이는 문구와 bundle 브랜치 이름을 NeXT-Flow로 통일하며, 옛 값의 재발을 저장소 스캔으로 막아요. 저장된 옛 값을 읽는 호환은 없어지지 않아요(아직 이관 전인 프로젝트가 같은 흐름으로 읽혀야 해요).

### Sources

- 이 저장소 `.moai/project.yaml` 41–42행: `"flow": "m-flow"`, `"integration_branch": "NeXT"` (2026-12-09 15:2x KST에 `grep -n "m-flow\|next-flow" .moai/project.yaml`로 직접 읽음).
- 코드 읽음(이 워크트리, NeXT `821d5987ac28292a11b0e510ad5665da2b8c3da9` 기준, 2026-12-09 15:2x–15:3x KST에 제가 직접 읽었어요):
  - `src/profile.rs` 303–335행: `WORK_FLOWS`에 `next-flow`와 옛 값 `m-flow`가 나란히 있고, `is_local_flow`가 두 값을 같은 흐름으로 판단하며, `old_flow_notice`가 옛 값 프로필에 한 줄 안내를 주고, `flow_display_name`이 표시를 "NeXT-Flow"로 정규화해요. 호출처는 `src/agents.rs:451`, `src/work_flow.rs:241`, `src/hook_engine.rs:458`, `src/card/landed.rs:128`, `src/card/work.rs:1016`, `src/card/dispatch.rs:1268`, `src/ops/bundle.rs:269`, `src/ops/project_plan.rs:33` — 전부 헬퍼를 경유하고 문자열을 직접 비교하는 곳은 없어요(`grep -rn "is_local_flow\|old_flow_notice\|flow_display_name" src/`).
  - `src/bundle/build.rs:185`: `let branch = format!("m-flow/bundle-{date}-{n}");` — bundle build가 만드는 새 브랜치 이름이에요. 같은 파일의 이전 번호 찾기가 옛 브랜치를 어떻게 세는지는 구현 PLAN에서 다시 읽어요(REQ-5의 "여전히 센다"의 근거예요).
  - `src/ops/bundle.rs` 16·137행: help 문구가 "Creates `m-flow/bundle-<date>-<n>`"이라고 말해요. `src/bundle.rs:3`: 모듈 주석이 "the M-Flow bundle pull request body"라고 말해요.
  - `src/claude.rs` 537·939행: 문서 주석이 `m-flow`를 말해요("picks m-flow in `/moai project`", "one key (m-flow's `worktree`)").
  - `tests/flow_name_scan.rs`: 스킬 텍스트의 `M-Flow` 표시 이름이 "옛 이름 줄 한 줄"만 있도록 검사해요(`flow_name_one_old_name_line_only`, REQ-3·REQ-4 구현). 소문자 저장 값 `m-flow`와 `src`의 문서 주석은 검사 밖이에요.
  - `tests/flow_rename_cli.rs`: `next-flow`와 `m-flow`가 같은 흐름을 고르는 것(AC-1)과 "읽는 쪽이 저장된 옛 값을 재작성하지 않는다"(AC-2)를 고정해요. 이 SPEC의 이관은 reader가 아니라 project update가 하는 명시적 단계라 AC-2와 충돌하지 않아요(AC-2 테스트는 그대로 통과해야 해요).
  - `skills/moai/references/internal/interview.md` 62행: "a stored `m-flow` reads as the same flow as next-flow" — 레인 안내 문구. 64행: "The old value `m-flow` selects the same flow: M-Flow is the old name of NeXT-Flow." — 옛 이름 설명 한 곳(`flow_name_scan.rs`가 허용하는 그 한 줄).
- **미확인**: project update가 `work_flow` 키를 다시 쓰는 정확한 단계와 이관을 넣을 자리(REQ-1)는 구현 PLAN에서 코드를 다시 읽어 정해요. `src/bundle/build.rs`의 이전 번호 찾기가 옛 브랜치를 세는 방식도 구현 때 다시 읽어요.
- 외부 문서: 없음(이 SPEC은 저장소 내부 명칭만 다뤄요).

## Docs

- 사용자가 읽는 문서: `moai bundle build --help`와 `moai bundle --help`가 `next-flow/bundle-<date>-<n>`을 말해요. 스킬은 흐름을 NeXT-Flow로만 설명하고 옛 이름은 흐름 목록의 옛 값 문장 한 곳에서만 말해요. 프로필이 아직 `m-flow`를 저장한 프로젝트의 사용자는 project update에서 값이 next-flow로 바뀌는 것을 볼 수 있어요. 이 저장소 README와 docs-site는 옛 이름을 말하지 않아 확인했어요(변화 없음).
- 옛 값을 아직 저장한 프로젝트는 이관 전에도 같은 흐름으로 읽혀요: `work-flow-plan`의 답과 레인 질문 문구가 같아요.

## Non-goals

- 옛 값 읽기 호환의 제거: `WORK_FLOWS`의 `m-flow`, `is_local_flow`의 두 값, `old_flow_notice`는 그대로예요(아직 이관 안 된 프로젝트를 위해).
- 이미 만들어진 `m-flow/bundle-*` 브랜치의 이름 바꾸기·삭제: 읽기만 해요(REQ-5).
- 사적 기록 문서: `docs/decisions-2026-11-08.md`, `docs/surveys/`, `docs/design-review/`의 옛 이름은 결정·조사 기록이라 그대로 두고, 스캔 대상에서도 빼요.
- 형제 저장소 `moai-adk-go`(읽기 전용 참조)의 README와 문서.
- 스킬 `flows/next-flow.md` 자체와 흐름 단계의 변화, 카드·랜딩·감사 동작의 변화: 이 SPEC은 이름과 값만 다뤄요.
- 옛 브랜치 형태 `spec/<yyyymmdd>-<slug>`와 그 밖의 옛 이름(interview.md 64행에 이미 기록된 것).

## Requirements

- REQ-1: IF project update applies to a project profile whose `work_flow.flow` is `"m-flow"`, THEN update shall rewrite the stored value to `"next-flow"` and keep `integration_branch` and every other `work_flow` key unchanged.
- REQ-2: IF a command that only reads the profile (`work-flow-plan`, `card`, `bundle`, `hook`) reads it, THEN the command shall not rewrite the stored `work_flow.flow` value.
- REQ-3: IF code judges or displays the stored flow value, THEN the judgement shall go through the `src/profile.rs` helpers (`is_local_flow`, `flow_display_name`, `old_flow_notice`) and no other place compares the literal `"m-flow"`.
- REQ-4: IF the flow name appears in text a user reads (help text, skill texts, public documents), THEN the text shall say `NeXT-Flow` only and the old name appears only in the old-value sentence of the skill flow list and in the `old_flow_notice` doc comment of `src/profile.rs`.
- REQ-5: IF `bundle build` creates a new branch, THEN it shall name the branch `next-flow/bundle-<date>-<n>`, where `n` is the lowest unused number of that date that also counts the existing `m-flow/bundle-<date>-<n>` branches without renaming or deleting them.
- REQ-6: IF the skill markdown or a `///` doc comment in `src` carries the old name (`m-flow` or `M-Flow`), THEN the repository scan shall fail the change except in the two old-name lines this SPEC names.
- REQ-7: IF this repository's own profile is read after this change, THEN `.moai/project.yaml` shall store `"flow": "next-flow"`.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-7): the texts a user reads name the flow `NeXT-Flow` only, with the two old-name lines, a project update rewrites a stored `m-flow` value to `next-flow` and keeps the other `work_flow` keys, a read-only command never rewrites the stored value, and `work-flow-plan` judges the same flow and the same integration branch before and after the rewrite · verify: `cargo nextest run --locked --offline --no-fail-fast --test flow_rename_cli`
- AC-2 (REQ-5): `bundle build` names a new branch `next-flow/bundle-<date>-<n>` and still counts the existing `m-flow/bundle-*` branches of the same date in its search · verify: `cargo nextest run --locked --offline --no-fail-fast --test bundle_build_cli`
- AC-3 (REQ-6): the scan fails a planted old-name line in a skill markdown and in a `///` doc comment of `src`, and passes the two old-name lines REQ-4 names · verify: `cargo nextest run --locked --offline --no-fail-fast --test flow_name_scan`
- AC-4 (REQ-7): this repository's profile stores `flow: next-flow` and `work-flow-plan` reads it · verify: `moai work-flow-plan --project .`
- AC-5 (REQ-1…REQ-7): the SPEC passes the spec check · verify: `moai spec check SPEC-20261209-next-flow-rename`

카드 C-899와의 대응: AC-1이 카드 기준 1(문구·스킬·문서 정리 + 저장 값 이관·판단 보존), AC-3이 카드 기준 2(재발 스캔)예요. `tests/flow_rename_cli.rs`의 기존 AC-2("reader는 재작성하지 않는다") 테스트는 이 SPEC의 이관 뒤에도 그대로 통과해야 해요.

## Scope

- write: `.moai/specs/SPEC-20261209-next-flow-rename/**`, `.moai/project.yaml`, `src/profile.rs` (a short edit through `card line-lease`, a shared file), `src/bundle.rs`, `src/bundle/build.rs`, `src/ops/bundle.rs`, `src/claude.rs`, `tests/flow_rename_cli.rs`, `tests/flow_name_scan.rs`, `skills/moai/references/internal/interview.md`
- read-only: `src/work_flow.rs`, `src/agents.rs`, `src/hook_engine.rs`, `src/card/**`, `src/ops/project_plan.rs`, `docs/decisions-2026-11-08.md`, `docs/surveys/`, `docs/design-review/`, the sibling repository `moai-adk-go/` (reference only)
- forbidden: the installed skill copy under the user's skill folder (the leader syncs it after the landing), every settings file, the real HOME state folders, and any change that renames or deletes an existing `m-flow/bundle-*` branch

카드 C-899와의 대응: AC-1이 카드 기준 1(문구·스킬·문서 정리 + 저장 값 이관·판단 보존), AC-3이 카드 기준 2(재발 스캔)예요. `tests/flow_rename_cli.rs`의 기존 AC-2("reader는 재작성하지 않는다") 테스트는 이 SPEC의 이관 뒤에도 그대로 통과해야 해요.

## Plan

1. PLAN에서 project update의 `work_flow` 재작성 단계와 `src/bundle/build.rs`의 이전 번호 찾기를 다시 읽고 REQ-1·REQ-5의 자리를 확정해요.
2. 이관·문구·스캔의 RED 테스트를 먼저 두고(`flow_rename_cli.rs`, `flow_name_scan.rs`), 각 REQ를 구현해요.
3. 이 저장소 `.moai/project.yaml`을 next-flow로 바꿔 REQ-7을 적용해요.
4. `moai spec check`, `moai docs-sync`, `check affected --card`를 돌려 READY를 냅니다.

## Risks

- project update의 관리 키 흐름에 이관을 넣는 일이 예상보다 넓으면(키마다 이관 규칙이 있으면) 이 리비전에서는 REQ-1을 project update의 work_flow 단계 하나로 좁혀요.
- `///` 주석 스캔이 옛 값의 정당한 코드 주석(예: profile.rs의 값 설명)을 걸면 예외 줄을 SPEC 리비전 2로 더해요. 스캔 실패는 문구 재발을 막는 목적이라 거절이 맞아요.
- bundle의 옛 브랜치 세기가 날짜별이라 새 이름으로 바뀌어도 옛 브랜치와 같은 날짜가 겹치면 `n`이 밀려요 — REQ-5가 두 접두어를 모두 세게 해서 겹침이 생기지 않아요.

## Interview

- Q1: 이 카드에서 사용자에게 묻는 개별 질문이 필요할까요? → A: (위임 승인, 2026-12-09, 결정 로그 143행) 필요 없어요 — 승인은 위임 결정 131에 따라 리더가 이 SPEC을 추천값대로 승인했어요(USER-DECISION 노트 13839, digest sha256:53956ed4fb26553cef1c13aae0b0d02e45af7d783e1e71d3146cdfd2a458c616). 리더가 승인한 추천값은 Decisions의 D-1~D-4예요.

## Decisions

- D-1: 이관의 장소는 project update다(사용자가 실행하는 명시적 단계). 읽는 명령이 프로필을 재작성하는 길은 `tests/flow_rename_cli.rs` AC-2가 막고 있고, 그 고정은 유지해요.
- D-2: 옛 이름이 문구로 남을 수 있는 예외는 두 곳으로 정해요 — 스킬의 흐름 목록 옛 값 문장(interview.md 64행)과 `src/profile.rs`의 `old_flow_notice` 문서 주석. 이 밖의 출현은 스캔이 실패로 만들어요.
- D-3: 새 bundle 브랜치 이름은 `next-flow/bundle-<date>-<n>`이고 옛 브랜치는 세기만 해요. 이미 통합된 옛 브랜치를 고치는 일은 하지 않아요.
- D-4: 스캔의 대상은 스킬 마크다운과 `src`의 `///` 문서 주석이에요. `src`의 값 문자열(로직)과 사적 기록 문서, 형제 저장소는 대상 밖이에요.

## Result

(구현 뒤에 채워요.)
