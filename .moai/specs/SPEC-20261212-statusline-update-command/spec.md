---
id: SPEC-20261212-statusline-update-command
title: "상태 줄 업데이트 안내를 둘로 나눠요: 새 릴리스는 터미널 moai update, 옛 프로젝트 적용은 /moai update"
status: approved
revision: 2
created: 2026-12-12
approval: {by: user, at: 2026-12-12, basis: "사용자 결정(C-1036 SPEC revision 2 승인, 2026-12-12 20:50 KST; 리더 USER-DECISION 노트, 결정 로그 277행)", digest: "sha256:8da8807b2b314cf5b3f54ebb50bbbe79fd51d8c2a7722f0078aa3dfb9bfef76a"}
---

# 상태 줄 업데이트 안내를 둘로 나눠요: 새 릴리스는 터미널 moai update, 옛 프로젝트 적용은 /moai update

## Intent
상태 줄의 버전 항목은 `🗿 4.2650.0-dev+128 (🙏 /moai update)`처럼 두 경우 모두 `/moai update`를 안내해요(사용자 지적 2026-12-12). 하지만 두 경우의 처방이 달라요. (가) 프로젝트의 `generation.json`이 실행 중인 빌드보다 옛 빌드로 적용돼 있으면 세션 안의 `/moai update`가 프로젝트 파일을 새로 적용해요. (나) 백그라운드 확인이 새 릴리스를 설치해 두었으면(`installed.json`, 화살표와 함께) 그 릴리스의 바이너리와 스킬은 터미널의 `moai update`가 적용해요. (나)에 `/moai update`를 안내하는 건 틀려요. 이 SPEC은 표시를 둘로 나누고, `SPEC-20261204-auto-install-update`의 REQ-4 중 상태 줄에 해당하는 문구를 이 SPEC이 대신해요.

## Docs
- none: 상태 줄 코드(`src/statusline/render.rs:618`, `src/statusline/state.rs:855`)와 `SPEC-20261204-auto-install-update` REQ-4를 읽고 정했어요. 외부 문서에 기대지 않아요.

## Non-goals
- 백그라운드 확인이나 설치 동작은 바꾸지 않아요.
- 개발 빌드가 백그라운드 확인을 건너뛰는 동작은 바꾸지 않아요(열린 질문 Q1).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the background check has installed a release this build has not applied, the status line shall show the mark `(🙏 moai update)` after the version · failure: none — without the pending marker nothing is shown.
- REQ-2: When only the project's apply record names an older build than the running one, the status line shall show the mark `(🙏 /moai update)` after the version · failure: none — without an older record nothing is shown.
- REQ-3: When both the pending release and the older apply record hold, the status line shall show the mark of REQ-1 · failure: none — the line only shows text.
- REQ-4: The mark shall stay part of the version item, so the two show and drop together.
- REQ-5: The pages of the status line reference in all four languages shall name both marks and the case of each.
- REQ-6: The text of REQ-4 of `SPEC-20261204-auto-install-update` that names the status line and the next `moai` run shall read as REQ-1 to REQ-3 and REQ-7 of this SPEC.
- REQ-7: When the next `moai` run finds a release the background check installed, the one line it prints on stderr shall name the version together with the terminal command `moai update` · failure: none — the line only informs, the run goes on.

## Acceptance

- AC-1 (REQ-1, REQ-3): with a pending marker, with and without an older apply record, the line holds `(🙏 moai update)` and the arrow to the installed version · verify: `cargo test --locked --offline --test auto_update_cli`
- AC-2 (REQ-2): with an older apply record and no pending marker the line holds `(🙏 /moai update)` · verify: `cargo test --locked --offline --test statusline_flow an_older_apply_record_shows_the_update_mark`
- AC-3 (REQ-4): the narrow-width forms keep the mark with the version item · verify: `cargo test --locked --offline --test statusline_flow`
- AC-4 (REQ-1, REQ-2): the version collection tells the two cases apart · verify: `cargo test --locked --offline --lib statusline::state`
- AC-6 (REQ-7): the stderr line of a run with a pending marker holds the version and `moai update` and no slash command · verify: `cargo test --locked --offline --test auto_update_cli`
- AC-5 (REQ-5): the four reference pages name `moai update` and `/moai update` and when each shows · verify: `git grep -c "moai update" -- docs-site/src/content/docs/reference/statusline.md docs-site/src/content/docs/ko/reference/statusline.md docs-site/src/content/docs/ja/reference/statusline.md docs-site/src/content/docs/zh/reference/statusline.md`

## Scope

- write: `src/statusline/render.rs`, `src/statusline/state.rs`, `tests/auto_update_cli.rs`, `tests/project_update_generation_cli.rs`, `tests/statusline_flow.rs`, the four `reference/statusline.md` pages, `src/update.rs` (the text of `installed_notice_line` only), `.moai/specs/SPEC-20261212-statusline-update-command/spec.md`
- read-only: `src/main.rs`, `src/auto_update.rs`
- forbidden: the install and check behaviour, the HOME, a change to the mark's icon

## Plan

1. Replace the `behind` flag of the version by a value that names the command (none, the project's apply record, a new release) and set it in `collect_version`.
2. Render the command of that value; the narrow-width rule keeps treating the mark as part of the version item.
3. Change the text of `installed_notice_line` to name `moai update`.
4. Update the tests that name the mark or the line and the four pages.

## Risks

- A test or page that still says `/moai update` for the pending release; the grep in the READY lists every place that names the mark.
- The one-character shorter text moves a width boundary of a narrow form; the width tests of `statusline_flow` show it.

## Interview

- Q1: 개발 빌드(`-dev` 버전)는 `src/auto_update.rs:759`에서 백그라운드 확인을 건너뛰는데, 이 동작을 그대로 둘까요? → A: 열린 질문이에요. 기본은 그대로 두어요(개발 빌드가 새 릴리스를 대신 설치하면 만드는 중인 빌드가 바뀌어요). 바꾸려면 사용자가 정해요.
- Q2: 다음 `moai` 실행이 stderr에 찍는 한 줄(`moai: update <version> installed · apply it with /moai update`, `src/update.rs:4840`)도 같은 이유로 `moai update`여야 하지 않을까요? → A: 네, 같은 카드에서 함께 고쳐요(사용자 결정 2026-12-12, 결정 로그 276행). revision 2에서 REQ-7로 들어왔어요.

## Decisions

- D-1: 두 경우가 함께면 새 릴리스(REQ-1)를 먼저 보여요(리더 지시, 카드 본문 "둘 다면 (나)를 먼저"). 터미널의 `moai update`는 프로젝트 파일을 계획하지 않으므로(`src/update_tux.rs:43`), (나)를 적용한 뒤에도 (가)가 남을 수 있어요. 그때는 (나)가 사라지고 (가)의 `/moai update`가 보여요.
- D-2: 값은 불리언 둘이 아니라 하나의 열거형으로 둬요(없음·프로젝트 적용·새 릴리스): 서로 겹칠 때의 우선순위가 한 곳에서만 정해져요.

- D-3: stderr 한 줄은 새 릴리스를 `moai update`로만 안내해요. 그 줄은 터미널에서 `moai`를 돌린 사람에게 나가고(`src/main.rs:3678`), 프로젝트 적용 기록 때문에 옛 빌드인 경우는 그 줄의 대상이 아니에요(설치 표시 파일이 있을 때만 찍혀요).

## Result

(not yet)
