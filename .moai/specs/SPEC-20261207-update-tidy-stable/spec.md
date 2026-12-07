---
id: SPEC-20261207-update-tidy-stable
title: "moai update의 tidy 미리보기는 같은 HOME에서 같은 항목과 digest를 내고, 한도에 걸린 계획은 digest와 확인 명령을 내지 않아요"
status: approved
revision: 1
created: 2026-12-07
branch: spec/update-tidy-stable-20261207
approval: {by: user, at: 2026-12-07, basis: "카드 노트 13433(리더 대화의 선택 질문, 2026-12-07 16:41 KST)과 결정 기록 ㊴의 같은 시각 줄: 사용자가 승인을 골랐어요. 승인 대상 digest는 리더가 head 656530a655의 spec.md로 `moai spec show`를 돌려 읽은 값이고 작성 레인이 같은 값을 다시 읽어 확인하고 옮겨 적었어요. 부가 질문은 worktrees·build 한도를 지금처럼 최상위만 훑게 두고 SPEC에 적는 쪽을 골랐어요.", digest: "sha256:8807f860377611db09f9439fdee723fe062069e288b9e91e5f755e1cf9a15786"}
---

# moai update의 tidy 미리보기는 같은 HOME에서 같은 항목과 digest를 내고, 한도에 걸린 계획은 digest와 확인 명령을 내지 않아요

## Intent

`moai update --json`의 tidy 미리보기가 실행마다 달랐어요(빌드 4.2649.81-dev, 리더가 2026-12-04에 본 값). 첫 미리보기는 `partial=false`, 항목 89개(보관 83), digest `sha256:144de0ab…`였고, 이어진 두 번은 `partial=true`, 항목 4개(보관 0), digest `sha256:e3b0c442…`(빈 입력의 sha256)였어요. 사용자가 승인한 83개 보관은 `--confirm-tidy`가 "digest of the tidy plan now"와 달라서 거절됐고 아무것도 옮겨지지 않았어요.

코드를 읽어 둘을 찾았어요(`not_run`: 사용자 HOME으로 재현하지 않았어요, 아래 가설은 읽기로만 세웠어요).

- 시간 마감은 모든 최상위 항목이 하나를 같이 써요(`src/tidy/inventory.rs:205`의 `deadline`, `Ctx::spend` 138-145). 후보 종류(`evidence`, `logs`, `receipts`, `reports`)를 알파벳 순서로 먼저 훑기 때문에 `evidence`나 `logs`의 큰 폴더가 30초를 쓰면 `reports`는 첫 자식에서 마감에 걸려 항목 0개로 계획에 들어가요. 그러면 보관 항목이 없는 계획의 digest는 빈 입력의 해시예요(`src/tidy/plan.rs:85-92`). 어떤 폴더가 마감을 쓰는지는 기계의 부하에 달려서 실행마다 후보 목록이 바뀔 수 있어요.
- 한도에 걸린 계획도 digest를 내고, 미리보기는 그 digest로 확인 명령을 그대로 보여 줘요(`src/update_tidy.rs:116-122`). 그래서 불완전한 목록의 digest가 "승인용"으로 나가요.

이 SPEC은 (1) 후보 종류의 항목 목록이 시계에 달리지 않게 하고, (2) 한도에 걸린 계획은 digest도 확인 명령도 내지 않고 이유를 말하게 해요. 삭제·보관 규칙, 후보 판정, 한도 값(200,000개, 30초)은 바꾸지 않아요.

## Docs

- `moai update`의 tidy 미리보기: 시간 마감은 후보 종류 폴더(`reports`, `logs`, `evidence`, `receipts`)의 훑기를 멈추지 않고 개수 한도만 멈춰요. 나머지 최상위 항목은 지금처럼 마감과 개수 한도가 둘 다 멈춰요.
- 한도에 걸린 계획(`partial: true`)은 `digest`가 `null`이고 `confirm_with`가 없어요. 화면의 tidy 줄은 "일부만 훑었어요"를 말하고, 확인 명령 대신 이유 한 줄을 보여 줘요.
- `--confirm-tidy`와 `tidy-apply --confirm`은 한도에 걸린 계획 앞에서 아무것도 옮기지 않고 거절해요.
- 읽은 자료: `src/tidy/inventory.rs`, `src/tidy/plan.rs`, `src/tidy/mod.rs`, `src/tidy/apply.rs`, `src/update_tidy.rs`, `src/update_tux/tidy.rs`, `SPEC-20261204-update-progress-tidy`, SPEC-20261204-update-progress-tidy의 감사 노트 12668(2026-12-07 읽음).

## Non-goals

- `worktrees`의 `max_count`·`max_gib`, `build`의 `max_gib`가 훑기에서 발화하지 못하는 것(노트 12668의 비차단 지적). 승인된 SPEC-20261204-update-progress-tidy REQ-3이 두 종류를 최상위만 훑게 정했고, 바이트는 깊은 훑기 없이는 잴 수 없어요. 둘의 항목은 모두 `keep`이라 digest와 보관·삭제에 들어가지 않아요. 바꾸려면 그 SPEC의 결정이 먼저예요(카드 노트로 사용자 결정을 물어요).
- 삭제·보관 규칙, 후보 판정, 한도 값, 진행 줄, 화면 항목 상한.
- 사용자 HOME에 대한 실행. 테스트는 임시 HOME에서만 돌려요.
- Windows·Linux에서의 확인(`not_verified`).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the tidy walk reaches a candidate kind folder (`reports`, `logs`, `evidence`, `receipts`), the walk shall stop there only at the entry limit and never at the time limit · failure: none — the entry cut follows the sorted order of the folder, so it does not change between runs.
- REQ-2: When a tidy plan is computed twice on one HOME whose files did not change, the plan shall list the same items and give the same digest both times · failure: none — a read of the same state.
- REQ-3: When a limit stopped the walk (the plan is `partial`), the plan shall carry `digest: null` instead of a digest of the items reached · failure: none — a partial plan is never confirmed.
- REQ-4 (REQ-3): IF the plan is partial, THEN the update preview shall carry no `confirm_with`.
- REQ-5 (REQ-3): IF the plan is partial, THEN the update screen shall say in one line that a partial walk cannot be confirmed.
- REQ-6 (REQ-3): IF `--confirm-tidy` or `tidy-apply --confirm` meets a partial plan, THEN the command shall refuse with a message that names the partial walk, before anything is moved.
- REQ-7: When `--confirm-tidy` gets the digest of a complete preview and picks an item of that preview, the update shall accept the pick and archive that item · failure: none — the existing confirm path, kept as it is.

## Acceptance

- AC-1 (REQ-2, REQ-7): 오래된 보고서 2100개가 있는 임시 HOME에서 미리보기를 연달아 두 번 하면 항목과 digest가 같고, digest는 빈 입력의 해시가 아니며, 그 digest와 고른 경로 하나로 `--confirm-tidy`가 적용돼요 · verify: `cargo nextest run --locked --offline --lib update_tidy::tests::two_previews_of_one_home_give_the_same_digest_and_the_digest_confirms`
- AC-2 (REQ-1): 같은 HOME을 시간 한도 0초로 훑어도 보고서 항목과 digest가 기본 한도의 결과와 같아요 · verify: `cargo nextest run --locked --offline --lib update_tidy::tests::a_time_limit_does_not_cut_a_candidate_kind`
- AC-3 (REQ-3, REQ-4): 개수 한도에 걸린 계획은 `digest: null`이고 미리보기에 `confirm_with`가 없어요 · verify: `cargo nextest run --locked --offline --lib update_tidy::tests::a_partial_plan_has_no_digest_and_no_confirm_command`
- AC-4 (REQ-6): 한도에 걸린 계획에 대한 `--confirm-tidy`는 거절되고 아무것도 옮기지 않아요(update 확인과 `tidy-apply` 둘 다) · verify: `cargo nextest run --locked --offline --lib update_tidy::tests::a_pick_against_a_partial_plan_is_refused` 그리고 `cargo nextest run --locked --offline --test update_tux_tidy a_plan_whose_scan_hits_its_limit_is_marked_partial`
- AC-5 (REQ-5): 화면의 tidy 줄이 일부만 훑었다고 말하고 이유 한 줄을 보이며 확인 명령은 찍지 않아요 · verify: `cargo nextest run --locked --offline --test update_tux_tidy screen_preview_a_partial_plan_is_named_on_the_tidy_row`

## Scope

- write: `.moai/specs/SPEC-20261207-update-tidy-stable/spec.md`
- write: `src/tidy/inventory.rs`, `src/tidy/mod.rs`, `src/tidy/apply.rs`, `src/update_tidy.rs`, `src/update_tux/tidy.rs`
- write: `tests/update_tux_tidy.rs`, `tests/home_tidy_cli.rs`
- read-only: `src/tidy/plan.rs`, `src/tidy/rules.rs`, `src/update.rs`, `.moai/specs/SPEC-20261204-update-progress-tidy/spec.md`
- forbidden: `.moai/project.yaml`, `CLAUDE.md`, `src/tidy/archive.rs` (the apply-side move and its limits), the deletion and move rules, the candidate rules, the limit values

## Plan

1. Tests first (red on the base): the four unit tests of AC-1 to AC-4 in `src/update_tidy.rs`, and the changed asserts of the two existing partial tests.
2. `src/tidy/inventory.rs`: a candidate kind's walk ignores the deadline (REQ-1).
3. `src/tidy/mod.rs`: `run_plan` gives `digest: null` when `scan.partial` (REQ-3). `src/tidy/apply.rs`: refuse a partial scan before the digest compare (REQ-6).
4. `src/update_tidy.rs`: `preview_on` keeps the key for a partial plan with `digest: null`, no `confirm_with`, and a reason; `check_on` refuses a partial plan (REQ-4, REQ-6). `src/update_tux/tidy.rs`: the reason line when `confirm_with` is missing for a partial plan.
5. Check: `check affected --card`; the READY carries a `guard-mutant:` line for each new refusal test.

## Risks

- A candidate kind with up to 200,000 entries is now walked to its entry limit even when the clock is spent, so one preview can run longer than 30 seconds on a very slow disk. The entry limit stays the bound; the 30-second value is unchanged.
- A non-candidate top-level folder that still meets the time limit makes the plan partial, so under heavy load the confirm command can still be withheld. That is the honest answer (the plan is not whole), and a preview on an idle machine confirms.
- The cause in the Intent is read from code, not reproduced on the user's HOME (`not_run`). The leader previews again after the fixed build is installed.
- `worktrees` and `build` limits stay silent (Non-goals); the audit note 12668 of SPEC-20261204-update-progress-tidy keeps that open.

## Interview

- Q1: 이 작업의 범위와 방향은? → A: (사용자 결정, 2026-12-07 16:41 KST, 카드 노트 13433) 미리보기가 같은 HOME에서 같은 항목과 digest를 내게 하고, 한도에 걸린 계획은 digest와 확인 명령을 내지 않게 하는 SPEC 초안을 그대로 승인했어요.
- Q2: `worktrees`의 `max_count`·`max_gib`와 `build`의 `max_gib`가 훑기에서 발화하지 않는 것은? → A: (사용자 결정, 2026-12-07 16:41 KST, 카드 노트 13433) 지금처럼 최상위만 훑게 두고 SPEC에 적어요(D-3).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The time limit does not stop a candidate kind's walk; the entry limit does. | A candidate list that depends on the clock cannot be confirmed (the 2026-12-04 preview). The values stay. | One condition in `Ctx::spend` or its caller. |
| D-2 | A partial plan has `digest: null` and no confirm command, and a pick against it is refused. | The digest of a prefix, or of nothing (`e3b0c442…`), would be offered as the user's approval. | Give the digest back; the refusal stays a decision for the user. |
| D-3 | `worktrees` and `build` limits are not changed here. | SPEC-20261204 REQ-3 truncates both on purpose; the sizes need a deep walk. Open for a user decision. | A later SPEC. |
