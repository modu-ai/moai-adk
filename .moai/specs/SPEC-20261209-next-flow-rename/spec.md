---
id: SPEC-20261209-next-flow-rename
title: "옛 이름 m-flow/M-Flow를 모두 NeXT-Flow로: 프로필 값 이관, 보이는 문구, 브랜치 이름, 재발 스캔"
status: approved
revision: 3
created: 2026-12-09
branch: spec/next-flow-rename-20261209
approval: {by: user, at: 2026-12-09, basis: "리더의 USER-DECISION 노트 13864(결정 로그 148행): 위임 결정 131(2026-12-09)에 따라 리더가 리비전 3의 변경(Scope write에 tests/bundle_build_cli.rs 추가, 본체 불변)을 포함해 이 head의 SPEC을 승인했어요. 승인 digest는 리더가 head 70cb5c00f06cc955246f1f001b35d656b5b6769f의 spec.md로 `moai spec show`를 돌려 읽은 값이고, 작성 레인이 같은 head에서 같은 값을 다시 읽어 이 블록으로 옮겨 적었어요. 리비전 1·2는 노트 13839(결정 로그 143행)와 13841(결정 로그 144행)로 승인됐어요.", digest: "sha256:0cd24d3f587d0b07d88f0ea6ff0d153ce3c099098328a09a03f6b7af73dd4a0a"}
---

# 옛 이름 m-flow/M-Flow를 모두 NeXT-Flow로: 프로필 값 이관, 보이는 문구, 브랜치 이름, 재발 스캔

## Intent

이름 바꾸기 `SPEC-20261122-next-flow`는 표시 이름을 NeXT-Flow로 바꾸고 저장 값 `m-flow`는 "읽기만 하는 옛 값"으로 남겼어요. 그런데 (1) 이 저장소 자신의 `.moai/project.yaml`이 아직 `m-flow`를 저장하고 있어서 레인 시작 질문이 "흐름이 m-flow라 한 장씩"이라고 잘못 권했고(사용자 지적, 2026-12-09), (2) `bundle build`가 여전히 `m-flow/bundle-<date>-<n>` 브랜치를 만들고, (3) help와 모듈 주석 몇 곳이 옛 이름을 말하고, (4) 옛 값이 다시 문구로 심기는 것을 막는 스캔이 스킬의 표시 이름(`M-Flow`) 한 줄 규칙뿐이에요. 이 SPEC은 저장 값을 next-flow로 이관하는 단계를 더하고, 보이는 문구와 bundle 브랜치 이름을 NeXT-Flow로 통일하며, 옛 값의 재발을 저장소 스캔으로 막아요. 저장된 옛 값을 읽는 호환은 없어지지 않아요(아직 이관 전인 프로젝트가 같은 흐름으로 읽혀야 해요).

리비전 2의 바뀜 두 가지: REQ-6의 재발 스캔은 스킬 마크다운으로 좁혀요 — `src`의 문서 주석(`//!`, `///`)은 사용자가 읽는 문구가 아니고, 코드가 실제로 옛 값을 읽는 곳(`src/bundle/build.rs`의 `m_flow_refs`, ledger의 옛 M-Flow 이벤트 호환)의 설명 주석까지 스캔이 잡으면 옛 값 호환 코드의 정당한 기록을 지우게 돼요. 그리고 `tests/flow_rename_cli.rs`의 기존 AC-2가 "apply 뒤에도 저장 값이 옛 값으로 남는다"까지 고정해요 — REQ-1의 이관은 그 저장 자체를 바꾸므로, AC 문구가 그 테스트 줄을 REQ-1에 맞게 고친다고 정리해요("reader는 파일을 다시 쓰지 않는다"의 고정은 유지).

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
- REQ-4: IF the flow name appears in text a user reads (help text, skill texts, public documents), THEN the text shall say `NeXT-Flow` only and the old name appears only in the old-value sentence of the skill flow list.
- REQ-5: IF `bundle build` creates a new branch, THEN it shall name the branch `next-flow/bundle-<date>-<n>`, where `n` is the lowest unused number of that date that also counts the existing `m-flow/bundle-<date>-<n>` branches without renaming or deleting them.
- REQ-6: IF the skill markdown carries the old name (`m-flow` or `M-Flow`) in a line other than the old-value sentence of the flow list, THEN the repository scan shall fail the change.
- REQ-7: IF this repository's own profile is read after this change, THEN `.moai/project.yaml` shall store `"flow": "next-flow"`.

REQ-4가 이번 변경에서 고치는 곳: `src/ops/bundle.rs`의 help 문구 두 곳(16·137행 부근), `src/claude.rs`의 help 문서 주석 두 곳(537·939행), `skills/moai/references/internal/interview.md` 62행 문장(옛 값 언급을 64행 한 곳으로 모음). 코드가 무엇을 읽는지 설명하는 코드 주석(`src/bundle/build.rs`의 `m_flow_refs` 문서와 브랜치 접두어 문자열, ledger의 옛 M-Flow 이벤트 호환 설명, `src/profile.rs`의 옛 값 주석)은 사용자가 읽는 문구가 아니므로 이 카드가 고치지 않아요.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-7): the texts a user reads name the flow `NeXT-Flow` only, with the two old-name lines, a project update rewrites a stored `m-flow` value to `next-flow` and keeps the other `work_flow` keys, a read-only command never rewrites the stored value, and `work-flow-plan` judges the same flow and the same integration branch before and after the rewrite · verify: `cargo nextest run --locked --offline --no-fail-fast --test flow_rename_cli`
- AC-2 (REQ-5): `bundle build` names a new branch `next-flow/bundle-<date>-<n>` and still counts the existing `m-flow/bundle-*` branches of the same date in its search · verify: `cargo nextest run --locked --offline --no-fail-fast --test bundle_build_cli`
- AC-3 (REQ-6): the scan fails a planted old-name line in a skill markdown and passes the old-value sentence of the flow list · verify: `cargo nextest run --locked --offline --no-fail-fast --test flow_name_scan`
- AC-4 (REQ-7): this repository's profile stores `flow: next-flow` and `work-flow-plan` reads it · verify: `moai work-flow-plan --project .`
- AC-5 (REQ-1…REQ-7): the SPEC passes the spec check · verify: `moai spec check SPEC-20261209-next-flow-rename`

카드 C-899와의 대응: AC-1이 카드 기준 1(문구·스킬·문서 정리 + 저장 값 이관·판단 보존), AC-3이 카드 기준 2(재발 스캔)예요. `tests/flow_rename_cli.rs`의 기존 AC-2는 "reader는 재작성하지 않는다"를 apply 뒤 저장 값이 옛 값으로 남는 것과 함께 고정해요. REQ-1의 이관은 그 저장 자체를 바꾸므로 이 SPEC은 그 테스트 줄의 저장 값 단언을 next-flow 검사로 고치고, "reader는 파일을 다시 쓰지 않는다"의 고정은 유지해요.

## Scope

- write: `.moai/specs/SPEC-20261209-next-flow-rename/**`, `.moai/project.yaml`, `src/profile.rs` (a short edit through `card line-lease`, a shared file), `src/bundle.rs`, `src/bundle/build.rs`, `src/ops/bundle.rs`, `src/claude.rs`, `tests/flow_rename_cli.rs`, `tests/flow_name_scan.rs`, `tests/bundle_build_cli.rs`, `skills/moai/references/internal/interview.md`

리비전 3의 바뀜 하나: Scope의 write에 `tests/bundle_build_cli.rs`를 더했어요 — AC-2의 verify가 그 테스트 대상을 지목하는데 리비전 2의 Scope가 빠뜨렸고, REQ-5의 검증은 bundle build의 브랜치 이름을 그 테스트 파일이 이미 세는 형태에서 고정하는 게 맞아요. 내용 요구는 리비전 2와 같아요.
- read-only: `src/work_flow.rs`, `src/agents.rs`, `src/hook_engine.rs`, `src/card/**`, `src/ops/project_plan.rs`, `docs/decisions-2026-11-08.md`, `docs/surveys/`, `docs/design-review/`, the sibling repository `moai-adk-go/` (reference only)
- forbidden: the installed skill copy under the user's skill folder (the leader syncs it after the landing), every settings file, the real HOME state folders, and any change that renames or deletes an existing `m-flow/bundle-*` branch

## Plan

1. 이관의 자리는 확정했어요: `src/profile.rs`의 `plan_in`이 미리 보기 프로필에서 `work_flow.flow`를 정규화하고 `project-apply`가 그 plan을 그대로 적용해요(apply는 plan digest로 묶여 있어 따로 값을 바꿀 수 없어요). `src/bundle/build.rs`의 `m_flow_refs`가 `refs/heads/m-flow/`와 `refs/remotes/origin/m-flow/`를 읽고 `number()`가 그 목록으로 미사용 `n`을 골라요 — REQ-5는 이 목록이 두 접두어를 모두 읽게 하고 브랜치 포맷만 바꿔요.
2. 이관·문구·스캔의 RED 테스트를 먼저 두고(`flow_rename_cli.rs`, `flow_name_scan.rs`), 각 REQ를 구현해요.
3. 이 저장소 `.moai/project.yaml`을 next-flow로 바꿔 REQ-7을 적용해요.
4. `moai spec check`, `moai docs-sync`, `check affected --card`를 돌려 READY를 냅니다.

## Risks

- 이관이 `plan_in` 한 곳에 들어가므로 `project-plan`·`project-apply`·project update의 세 경로가 같은 정규화를 써요. `project_update.rs`의 desired 프로필 흐름(`profile::plan` 호출)도 같은 함수를 지나므로 별도 이관 코드가 없어요.
- 재발 스캔이 스킬 마크다운으로 좁혔으므로 `src`의 코드 주석은 스캔이 지키지 않아요 — 새 사용자 문구의 재발만 막아요(리비전 2의 선택).
- bundle의 옛 브랜치 세기가 날짜별이라 새 이름으로 바뀌어도 옛 브랜치와 같은 날짜가 겹치면 `n`이 밀려요 — REQ-5가 두 접두어를 모두 세게 해서 겹침이 생기지 않아요.

## Interview

- Q1: 리비전 2가 필요한 이유는 무엇인가요? → A: (레인 발견, 2026-12-09) 승인된 리비전 1의 AC 문구가 기존 테스트의 "apply 뒤 저장 값 유지" 단언과 REQ-1의 이관 요구와 함께 모순을 만들고, REQ-6의 `src` 문서 주석 스캔이 코드가 실제로 옛 값을 읽는 곳의 정당한 설명 주석까지 잡아요. 리비전 2는 스캔을 스킬 마크다운으로 좁히고 AC 문구를 REQ-1에 맞게 정리해요.
- Q2: 사용자에게 묻는 개별 질문이 필요할까요? → A: (위임 승인, 2026-12-09, 결정 로그 144행) 필요 없어요. 리비전 1은 위임 결정 131에 따라 리더가 추천값대로 승인했어요(USER-DECISION 노트 13839, 결정 로그 143행). 리비전 2도 같은 위임으로 리더가 새 digest를 직접 읽어 승인했어요(USER-DECISION 노트 13841, digest sha256:0cd24d3f587d0b07d88f0ea6ff0d153ce3c099098328a09a03f6b7af73dd4a0a). 승인에 비차단 요청이 하나 붙었어요: `moai --help`와 하위 명령 help 출력에 옛 이름이 없다는 단언을 테스트에 더해 보이는 문구의 재발을 막아요. 리비전 3도 같은 위임으로 승인됐어요(노트 13864, 결정 로그 148행).

## Decisions

- D-1: 이관의 장소는 `src/profile.rs`의 `plan_in`이에요 — 미리 보기 프로필에서 flow를 정규화하고, `project-apply`가 그 plan을 그대로 적용해 파일이 next-flow로 쓰여요. 읽는 명령(`work-flow-plan`, `card`, `bundle`, `hook`)은 파일을 재작성하지 않는다가 기존 AC-2의 고정이고 유지돼요.
- D-2: 옛 이름이 사용자 문구로 남을 수 있는 예외는 스킬의 흐름 목록 옛 값 문장(interview.md 64행) 한 곳이에요. 이 밖의 스킬 마크다운 출현은 스캔이 실패로 만들어요.
- D-3: 새 bundle 브랜치 이름은 `next-flow/bundle-<date>-<n>`이고 옛 브랜치는 세기만 해요. 이미 통합된 옛 브랜치를 고치는 일은 하지 않아요.
- D-4: 재발 스캔의 대상은 스킬 마크다운이에요(리비전 2에서 좁혔어요 — `src`의 코드 주석은 사용자가 읽는 문구가 아니에요). `src`의 값 문자열과 코드 주석, 사적 기록 문서, 형제 저장소는 대상 밖이에요.

## Result

브랜치 `spec/next-flow-rename-20261209`에서 구현됐어요(SPEC 리비전 3 기준; 마지막 구현 커밋은 `9e80a8c24eb6775392369bb6b759b19678fac27a`이고 이 Result 문서 커밋이 그 뒤를 따라요).

- REQ-1·REQ-2·REQ-3: `src/profile.rs`의 `plan_in`이 미리 보기 프로필에서 `work_flow.flow`를 `migrate_flow`로 정규화하고, `compute_delta`가 저장 값 `m-flow`와 계획 값 `next-flow`의 조합을 `flow_migration` 헬퍼로 MoAI 소유 이관으로 분류해 사용자 편집과 다르게 `Apply`로 처리해요(사용자 편집 키의 판단은 기존 `decide` 경로 유지). 읽는 명령은 프로필을 재작성하지 않아요(기존 AC-2 고정 유지).
- REQ-4: `src/ops/bundle.rs`의 help 두 곳, `src/claude.rs`의 문서 주석 두 곳, `skills/moai/references/internal/interview.md` 62행이 옛 이름 없이 NeXT-Flow로 쓰였어요. 예외는 흐름 목록의 옛 값 문장(64행) 한 곳이에요.
- REQ-5: `src/bundle/build.rs`의 `bundle_refs`가 `next-flow/`·`m-flow/` 두 접두어를 읽고 `number()`가 `next-flow/bundle-<date>-<n>`을 만들어요. 옛 브랜치가 같은 날짜의 번호를 점유하고 존재하는 브랜치는 이름 바꾸기·삭제 없이 그대로예요. 테스트 두 개가 고정해요.
- REQ-6: `tests/flow_name_scan.rs`가 스킬 마크다운의 옛 이름 두 표기(`M-Flow`·`m-flow`)를 흐름 목록 옛 값 문장 한 줄 외 금지로 확장하고 심은 사례 두 개를 검사해요.
- REQ-7: 이 저장소 `.moai/project.yaml`이 `"flow": "next-flow"`를 저장해요.

검증: RED→GREEN을 관측했어요 — RED 커밋 `e12cd05cfa81fae9f6b757f6a2c539702639f99c`에서 nextest 4 run 3 failed(`Moai-Phase: red`), 이관 커밋 `26938a8d777145c5ed028dab8c68fc4531a9d540` 적용 뒤 4 run 4 passed. 결함 수정 뒤 named runs 30/30(card_done_mflow 25개·lane_run pick round-trip 1개·flow_rename 4개). READY 수신증은 `moai check affected --card` PASS(base `821d5987ac28292a11b0e510ad5665da2b8c3da9`, head `9e80a8c24eb6775392369bb6b759b19678fac27a`, 여섯 단계 exit 0 — 카드 노트 13923).

고친 결함: 이관이 처음엔 baseline 없는(사용자 편집) 프로필의 apply를 "user-edited keys (work_flow)" conflict로 막았어요. `flow_migration` 분기가 이관을 사용자 편집이 아니라 `Apply`로 분류하게 고쳐졌어요 — 감사(카드 노트 13925)가 사용자 값 덮어쓰기가 없음과 멱등(한 번만)을 확인했어요.

not_run: 실제 Windows·Linux 실행과 실제 `bundle build`의 원격 전송 흐름(테스트는 임시 폴더 위의 CLI 실행만).
