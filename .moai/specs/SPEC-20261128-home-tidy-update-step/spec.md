---
id: SPEC-20261128-home-tidy-update-step
title: "moai update 가 홈 moai 폴더 정리 계획을 미리 보여 주고, 사용자가 고른 항목만 적용해요"
status: approved
revision: 2
created: 2026-11-28
parent: SPEC-20261122-home-tidy
approval:
  by: user
  at: 2026-11-29
  basis: "사용자가 리더 대화의 질문 도구에서 직접 골랐어요(2026-11-29, 리더 세션 e0d3ddb1 의 노트 11249; 레인은 그 노트를 인용해 옮겨 적었어요). 개정 2 초안(head 3b4d7c113c92734be852cd9293e615c1a4e3cff4, approval_digest sha256:61bcb89215bda0242b489a8d374e30e8d1042375de3169db5004456a927c7caf)에 \"개정 2로 승인\"(요구 12개 초과 경고는 두고 한 SPEC), D-7 \"모두 한 줄씩\", D-8 \"실행 기록에 tidy 넣기\"(초안 기본값과 다름), D-9 \"알림으로\". 노트 11249 의 지시대로 D-8 을 그 선택으로 고친 뒤의 digest 를 아래에 적었고, 그 사이 요구와 기준의 글은 바꾸지 않았어요."
  digest: "sha256:645520eec3a44cf4310110a99350f5ac589f342f7fbc6f020ff6ba0ff220d724"
---

# moai update 가 홈 moai 폴더 정리 계획을 미리 보여 주고, 사용자가 고른 항목만 적용해요

개정 2 의 이유: 개정 1 은 터미널 화면(`src/update_tux.rs`)을 고치지 않기로 했어요(D-6). 그래서 화면이 켜진 터미널에서는 `tidy` 미리 보기도 실행 결과도 오류도 보이지 않아요. 리뷰어가 임시 HOME 에서 확인했듯이, `--confirm` 없이 실행하면 고른 항목을 보관한 뒤 지워도 화면에는 `tidy-restore` 명령이 나오지 않아요(카드 노트 11239 의 N1). 사용자가 2026-11-29 에 화면의 `tidy` 줄을 "SPEC 개정 2로 추가"로 골랐어요(노트 11242). 그 선택은 개정 2 글의 승인이 아니에요. 개정 2 는 REQ-12~REQ-18, AC-8~AC-11, D-6~D-9 와 Scope 의 화면 파일을 바꾸고, 개정 1 의 REQ-1~REQ-11 과 AC-1~AC-7 은 그대로예요. 개정 1 의 승인(2026-11-29, 리더 노트 11151, digest `sha256:97b7253614d1fcdba78f346f86d227b5992be27642abdba26161a9e6f05b9fde`)은 개정 1 의 글에만 해당해요. 개정 1 의 구현은 NeXT `9ad78de077` 에 랜딩했어요. 개정 2 는 사용자가 2026-11-29 에 승인했고(노트 11249), 그때 D-8 은 초안의 대안(실행 기록에 tidy 를 더함)을 골랐어요.

## Interview

- Q1: 사용자가 정한 것은요? -> A: 2026-11-22 카드 본문이에요. 정리 계획을 `moai update` 의 한 단계로 두되 먼저 미리 보기로 보여 주고 사용자가 고른 것만 적용해요. 홈 moai 폴더와 프로젝트 밖은 건드리지 않아요. 파괴적인 단계마다 사용자의 선택이 필요하고, 모든 실행은 사본에서 먼저 증명해요. 카드 기준 3: "moai update shows the optimisation as a preview and applies nothing without the pick, proven on a copy of a home folder".
- Q2: 어디까지 만들어졌나요? -> A: 읽기 전용 `tidy-inventory`·`tidy-plan`(SPEC-20261124-home-tidy-slice2)과 적용·복원 `tidy-apply`·`tidy-restore`(SPEC-20261126-home-tidy-apply)가 착지했어요. 카드 기준 1·2 는 met 이고, 열린 것은 기준 3 하나예요. `src/update.rs`·`src/update_cleanup.rs`·`src/profile.rs` 에 `tidy` 는 한 곳도 없고 `--confirm-tidy` 도 어디에도 없어요(이 브랜치 tip 91e33ab108 에서 읽음; 카드 노트 11000, 11081 과 같아요).
- Q3: 왜 새 SPEC 인가요? -> A: SPEC-20261126-home-tidy-apply 가 `moai update` 의 `tidy` 블록을 Non-goals 로 빼고 `src/update.rs`·`src/update_cleanup.rs`·`src/profile.rs` 를 forbidden 으로 두었어요(노트 10214, 10381 이 기준 3 을 이 SPEC 밖의 후속으로 보냈어요). 부모 SPEC-20261122-home-tidy 의 REQ-11·D-9·AC-6 이 이 일을 한 줄로 적었고, 이 SPEC 이 그것을 구체화해요.
- Q4: 이 SPEC 을 쓰면서 사용자에게 새로 물은 것은요? -> A: 없어요. Decisions 의 D-1~D-6 은 승인할 때 고르는 선택지이고 기본값은 권장안이에요. 작성자는 승인을 기록하지 않아요.
- Q5: 개정 2 에서 사용자가 정한 것은요? -> A: `moai update` 의 터미널 화면에 `tidy` 줄을 넣을지 묻는 선택에서 "SPEC 개정 2로 추가 (추천)"를 골랐어요(리더 대화, 2026-11-29, 노트 11242). 범위는 화면이 켜진 터미널의 미리 보기, 결과, 오류, 복원 명령(`tidy-restore`) 줄이에요. 화면에 무엇을 얼마나 보일지(D-7~D-9)는 초안을 쓸 때 묻지 않았어요.
- Q6: 개정 2 를 승인할 때 고른 것은요? -> A: "개정 2로 승인"(요구가 12개를 넘는 경고는 두고 한 SPEC), D-7 "모두 한 줄씩", D-8 "실행 기록에 tidy 넣기"(초안 기본값과 다름), D-9 "알림으로"예요(리더 대화의 질문 도구, 2026-11-29, 리더 노트 11249).

## Intent

`moai update` 는 지금 HOME 의 Go 잔여물을 `cleanup` 블록(자기 토큰 `--confirm-cleanup`)과 `home` 블록(`--confirm-home`)으로만 정리해요. 새로 만든 `tidy-plan` 은 `~/.moai` 전체를 훑어 무엇을 보관하거나 지울 수 있는지 알려 주지만, 사용자가 `moai update` 를 돌릴 때는 보이지 않아요. 이 SPEC 은 부모 SPEC-20261122-home-tidy 의 조각 4 중 카드 기준 3 만 해요: 같은 계획을 `moai update` 미리 보기의 `tidy` 블록으로 보여 주고, 사용자가 그 블록에서 항목을 골라 자기 토큰으로 적용하면 이미 착지한 `tidy-apply` 가 그 항목만 실행해요. 적용 쪽의 안전 울타리(보관본을 다시 읽어 맞은 뒤에만 지움, 비밀 이름·링크·특수 파일은 건너뜀, Go 세션이 살아 있으면 건너뜀)는 `tidy-apply` 의 것을 그대로 쓰고 이 SPEC 이 더하지도 줄이지도 않아요. 이 SPEC 이 더하는 것은 미리 보기에 항목을 보이는 일, 사용자의 고름과 토큰을 요구하는 일, 최근에 손이 닿은 항목을 막는 일, 되돌리는 길을 답에 적는 일이에요. 읽는 사람: 사용자(승인), 레인, 리뷰어, 착지 담당.

## Non-goals

- `tidy-plan`·`tidy-apply`·`tidy-restore` 의 동작 변경. 이 SPEC 은 `src/tidy/` 를 고치지 않고 불러 써요.
- 세션 시작 알림과 요약 파일(부모 REQ-12, AC-7), 워크트리·빌드 폴더 규칙과 `claude rm`(부모 REQ-9, REQ-10, AC-5). 지금도 짓지 않았고 각자 후속 카드예요.
- 임계값을 프로필 키로 바꾸는 일(부모 D-5). `src/profile.rs` 에 tidy 키가 없고 그 파일은 이 SPEC 의 범위 밖이에요(D-3).
- `cleanup`·`home`·`switch`·`git_hooks` 블록의 변경. 이 SPEC 은 그것들과 나란히 한 블록을 더해요.
- 보관본의 자동 삭제나 보관 기간 정책. 보관본은 `tidy-apply` 가 만든 그대로 남아요.
- 실제 HOME 에 대한 실행. 모든 테스트는 임시 HOME 에서 실제 바이너리로 해요. 실제 HOME 에서의 실행은 사용자가 자기 선택으로 해요.
- Windows·Linux 에서의 동작 확인(not_run).
- 화면에서 항목을 골라 바로 실행하는 대화형 선택. 개정 2 의 화면은 보여 주기만 하고, 고름은 지금처럼 `--confirm-tidy` 와 `--tidy-pick` 으로 해요.
- `--confirm` 없는 실행에서 `tidy::apply` 자체가 거절한 오류의 화면. 그때는 명령 전체가 오류로 끝나고 오류 문장이 지금처럼 나와요.

## Requirements

<!-- This SPEC adds one more destructive path behind an existing guarded operation, not a check that blocks a user's work; the refusals below are the safety fences of that path. -->
- REQ-1: When `moai update` previews and the tidy plan of `<home>/.moai`, computed with the default thresholds, holds at least one item whose action is `archive` or `delete`, the update command shall add a `tidy` key to the preview that lists the plan's items with path, action, rule, reason, bytes and newest change, the plan `digest` and the command form that applies a pick · failure: none — a plan that cannot be computed adds no key and the rest of the preview is as it was.
- REQ-2: When the tidy plan has no `archive` or `delete` item or `home_write::check` refuses the HOME, the update command shall show the preview without a `tidy` key · failure: none — every other preview key and its value are unchanged.
- REQ-3: When `moai update` runs with `--confirm-tidy <digest>` and one or more `--tidy-pick <path>`, the update command shall recompute the plan and call the tidy apply operation for the picked items only, with the permission reference of the update · failure: none — an item that is not picked is never touched.
- REQ-4 (REQ-3): IF no pick is given, a pick names no plan item or an item whose action is `keep`, the digest differs from the recomputed plan, or `--confirm-tidy` is given with `--confirm-cleanup` or `--confirm-home`, THEN the update command shall refuse before any write and name the cause · failure: none — nothing in HOME changed and no other part of the update ran.
- REQ-5: When the newest change of a plan item is less than 24 hours before the plan time, the update command shall mark the item `held` with the reason `recent_change` in the `tidy` key · failure: none — the item stays listed with its action.
- REQ-6 (REQ-5): IF a pick names a held item, THEN the update command shall refuse before any write and name the item and `recent_change` · failure: none — nothing in HOME changed and no other part of the update ran.
- REQ-7: When `moai update` runs without `--confirm-tidy`, the update command shall start no tidy apply, also when `--confirm` or the terminal yes applies the rest of the update · failure: none — the `tidy` key stays a preview.
- REQ-8: When `moai update` runs with `--confirm-tidy` and `--confirm`, the update command shall apply the layer parts first and the picked tidy items after them · failure: none — an error of the tidy step is reported beside the applied layer, as the cleanup step does.
- REQ-9: When the picked items have run, the update command shall answer the tidy apply's answer as `tidy_result` and the command that restores its archive as `revert.tidy` · failure: none — a run that wrote no archive names no restore command.
- REQ-10: When the update applies picked items, the update command shall start no command and change nothing outside `<home>/.moai` except what the confirmed layer parts of the same run write · failure: none — a stand-in `git` and `claude` on the path records no call from the tidy step.
- REQ-11: The update command shall name `--confirm-tidy`, `--tidy-pick`, the held rule and `tidy-restore` as the way back in its help text, its operation document and the update workflow of the skill · failure: none — a missing mention fails the help and document tests.
- REQ-12: When the check rows of a `moai update` screen are drawn from a result that carries `tidy` and no `tidy_result`, the update screen shall show one `tidy` row with the numbers of items it can pick to archive, items it can pick to delete, held items and kept items, as information that does not count as an open row. · failure: none — a result without `tidy` has no such row.
- REQ-13: When a run that applied no tidy item ends on a screen with `tidy` in its result, also after a declined question, the update screen shall list each `archive` or `delete` item with its whole path, action and size, mark each held item with the 24-hour reason, and show the command `moai update --confirm-tidy <digest> --tidy-pick <path>` whole. · failure: none — when every such item is held, the list stands and no command is shown.
- REQ-14: When a result carries `tidy_result`, the update screen shall show whether the tidy step ended committed, partial or in error, each picked item with its path and state, the reason of each item that was skipped or left partly in place, the message of a failed step and that a receipt was not written, in place of the pick command of that run. · failure: none — a result without `tidy_result` shows none of these.
- REQ-15: When a result carries `revert.tidy`, the update screen shall show that command whole and exactly once, with `<HOME>` replaced by the real home folder. · failure: none — a run that archived nothing shows no restore command.
- REQ-16 (REQ-14): IF the `tidy_result` of a run that applied the layer is not `committed`, THEN the update screen shall end with the partly applied headline. · failure: none — the applied rows of the layer are shown as they were.
- REQ-17: The update screen shall print every path, reason and message taken from the tidy plan or the tidy result as visible text, so that a control character in a file name is shown and never sent to the terminal. · failure: none — the other screen lines are unchanged.
- REQ-18: While a result has neither `tidy` nor `tidy_result`, the update screen shall be the same text as before this revision, in Korean and in English. · failure: none — the screen golden tests stay as they are.

## Acceptance

- AC-1 (REQ-1, REQ-2): 임시 HOME 사본에 보관 후보 하나와 `keep` 항목이 있으면 미리 보기의 `tidy` 에 후보와 `digest` 와 적용 명령 형태가 있고 HOME 의 목록·바이트·시각이 그대로예요. 후보가 없는 HOME 의 미리 보기는 `tidy` 키가 없고 키 목록이 기존 테스트가 고정한 `PREVIEW_KEYS` 와 같아요. Go 세대 HOME 의 미리 보기도 `tidy` 키가 없어요 · verify: `cargo test --locked --offline --test home_tidy_cli update_preview_` 와 `cargo test --locked --offline --test update_user_layer_cli`
- AC-2 (REQ-3, REQ-4, REQ-6, REQ-7): 고름 없음, 모르는 고름, `keep` 항목 고름, 계획 뒤에 바뀐 폴더의 옛 `digest`, 최근 변경으로 `held` 인 항목 고름, `--confirm-cleanup` 이나 `--confirm-home` 과 함께 쓰기는 0 이 아닌 종료 코드이고 홈 전체의 목록·바이트·시각이 그대로예요. `--confirm` 만이나 터미널 yes 만으로는 보관이 일어나지 않아요 · verify: `cargo test --locked --offline --test home_tidy_cli update_refuse_`
- AC-3 (REQ-3, REQ-8, REQ-9): 후보가 둘일 때 하나만 고르면 그 항목만 보관되고 `tidy_result` 와 `revert.tidy` 가 답에 있어요. `revert.tidy` 의 명령대로 `tidy-restore` 를 돌리면 바이트·mode·시각이 같게 돌아와요. `--confirm` 없이 `--confirm-tidy` 만 주면 층의 나머지는 미리 보기로 남고, 둘을 함께 주면 층이 먼저 적용돼요 · verify: `cargo test --locked --offline --test home_tidy_cli update_apply_`
- AC-4 (REQ-5, REQ-6): 24시간 안에 바뀐 항목은 `held`/`recent_change` 로 보이고 고르면 거절돼요. 같은 항목의 시각을 오래전으로 돌리면 고를 수 있어요 · verify: `cargo test --locked --offline --test home_tidy_cli update_held_`
- AC-5 (REQ-3): 고른 항목 안에 mode 000 인 비밀 이름 파일, 홈 밖을 가리키는 링크, 이름 있는 파이프가 있으면 `update` 경로로도 그 항목을 이유와 함께 건너뛰고 그 항목과 홈 밖 폴더가 그대로예요. 등록된 Go 세션 pid 가 살아 있으면 은퇴 도구 항목이 `in_use` 로 남아요 · verify: `cargo test --locked --offline --test home_tidy_cli update_protected_`
- AC-6 (REQ-10): `git`·`claude` 대역에는 호출이 없고, 임시 홈에서 `.moai` 밖의 목록·바이트·시각이 확인한 층 부분이 쓴 것 말고는 그대로예요 · verify: `cargo test --locked --offline --test home_tidy_cli update_outside_`
- AC-7 (REQ-11): `moai update` 도움말 표에 두 플래그의 설명과 예시가 한 번씩 있고, 연산 문서와 스킬의 update 워크플로가 코드와 맞고, SPEC 검사를 통과해요 · verify: `cargo test --locked --offline --test home_tidy_cli update_help_`, `cargo test --locked --offline --bin moai-cli help_rules`, `cargo test --locked --offline --bin moai-cli operations_doc`, `cargo test --locked --offline --test source_manifest_facts`, `moai spec check SPEC-20261128-home-tidy-update-step --project .`
- AC-8 (REQ-12, REQ-13): 임시 HOME 사본에서 만든 미리 보기 결과를 한국어와 영어 화면으로 그리면, 질문 화면에는 `tidy` 행이 개수와 함께 있고, 쓰지 않고 끝난 화면과 질문을 거절한 화면에는 후보마다 경로·동작·크기 줄과 `--confirm-tidy` 명령 전체가 있어요. 보류 항목에는 24시간 이유가 붙고, 모두 보류면 명령이 없어요. `tidy` 행이 있어도 다른 열린 줄이 없으면 "모두 최신" 문구가 그대로예요. 폭 40 에서도 경로와 명령은 잘리지 않아요 · verify: `cargo test --locked --offline --test update_tux_tidy screen_preview_`
- AC-9 (REQ-14, REQ-15, REQ-16): 임시 HOME 에서 `--confirm` 없이 고른 항목을 실행한 결과와 `--confirm` 과 함께 실행한 결과를 화면으로 그리면, 끝 상태와 항목별 상태가 있고 `tidy-restore` 명령이 실제 홈 경로로 한 번만 있으며 옛 고름 명령이 없어요. 건너뛴 항목이 있는 결과, `state: error` 결과, receipt 파일을 쓰지 못한 결과는 이유나 메시지를 보여 주고, `--confirm` 실행의 머리말은 부분 적용이에요. 보관이 없는 실행에는 복원 명령이 없어요 · verify: `cargo test --locked --offline --test update_tux_tidy screen_result_`
- AC-10 (REQ-17): 이름이나 이유에 ESC 와 줄바꿈이 든 항목의 결과를 화면으로 그리면 출력에 그 바이트가 없고 보이는 표기가 있어요 · verify: `cargo test --locked --offline --test update_tux_tidy screen_text_`
- AC-11 (REQ-18): `tidy` 와 `tidy_result` 가 없는 결과의 화면은 개정 전과 같고 이웃 화면 테스트가 고치지 않은 채 통과해요 · verify: `cargo test --locked --offline --test update_tux_golden`, `cargo test --locked --offline --test update_tux_git_hooks`, `cargo test --locked --offline --test update_tux_tidy screen_unchanged_`

## Scope

- write: `.moai/specs/SPEC-20261128-home-tidy-update-step/**`
- write (승인 뒤): 새 파일 `src/update_tidy.rs`(미리 보기 값, 토큰 확인, 고름 확인, 적용 호출, 요약 줄; `update_cleanup.rs` 를 본뜸), `tests/home_tidy_cli.rs`(`update_` 테스트), `docs/design-review/appendix/operations/tidy_apply.md`(update 단계 한 문단), `skills/moai/workflows/update.md` 와 그 sha 를 적는 `skills/moai/source-manifest.json`(스킬 복사본 세 곳이 같아야 해서 착지 담당이 `moai update` 로 맞춰요)
- write (승인 뒤, 얇은 줄만): `src/update.rs`(미리 보기에 `tidy` 키, `update_command_core` 의 인자와 토큰 확인, 적용 순서, 터미널 요약 줄 한 개), `src/main.rs`(플래그 둘의 정의)
- shared (line lease): `src/lib.rs`(`pub mod update_tidy;` 한 줄), `src/help.rs`(`update` 행의 플래그 설명과 예시), `tests/fixtures/help/*.txt`(골든이 바뀔 때)
- read-only: `src/tidy/`(`run_plan`, `apply::apply`, `Options`), `src/home_write.rs`(`check`), `src/update_cleanup.rs`, `src/contract.rs`(`permission_reference_ok`), `tests/update_user_layer_cli.rs`(`PREVIEW_KEYS`), 부모와 앞의 두 SPEC
- write (개정 2, 승인 뒤): `src/update_tux.rs`(행, 후보 목록, 결과, 머리말 판정의 줄), 필요하면 새 파일 `src/update_tux/tidy.rs`, `src/update/run_receipt.rs`(D-8: `tidy` 부분과 그 단위 테스트), `src/update_tidy.rs`, 새 테스트 `tests/update_tux_tidy.rs`, `docs/design-review/appendix/operations/tidy_apply.md` 와 `skills/moai/workflows/update.md`(화면 한 문장), 그 sha 를 적는 `skills/moai/references/source-manifest.json`(line lease)
- read-only (개정 2): `src/update.rs`(결과의 모양), `src/tidy/apply.rs`(결과의 모양)
- forbidden: `src/tidy/` 의 변경, `src/update_cleanup.rs`, `src/profile.rs`, `src/hook_session_start.rs`, 실제 HOME, 이 목록 밖의 파일

## Plan

1. 이 SPEC 초안을 커밋하고 사용자의 승인을 기다려요. 승인은 사용자만 기록해요. 승인 전에는 SPEC 폴더 밖에 쓰지 않아요.
2. 순서: `src/update.rs` 를 쥔 작업이 둘 있어요. SPEC-20261127-home-write-check 의 조각 2(`apply_update_in` 입구의 `home_write::check`)가 먼저 착지해야 하고, SPEC-20261128-update-engine-fold 의 조각 B(승인 대기)는 같은 파일의 요약 함수와 스킬 엔진을 접어요. 이 SPEC 의 코드는 앞의 조각 2 랜딩 뒤에 시작하고, 조각 B 와는 나중에 랜딩하는 쪽이 머지해요. 그때까지 RED 테스트(`tests/home_tidy_cli.rs` 는 `src/update.rs` 를 건드리지 않아요)와 새 파일 `src/update_tidy.rs` 의 단위만 먼저 쓸 수 있어요.
3. RED: `tests/home_tidy_cli.rs` 에 `update_preview_`, `update_refuse_`, `update_apply_`, `update_held_`, `update_protected_`, `update_outside_`, `update_help_` 를 임시 HOME 사본과 실제 바이너리로 써요. 위험 경로는 이 테스트들이 곧 그 실행이에요(리더 결정 10013).
4. GREEN: `src/update_tidy.rs` → `src/update.rs` 와 `src/main.rs` 의 얇은 줄 → 도움말·문서·스킬 문구. 상태 폴더 이름은 글자로 쓰지 않고 `home_root` 상수를 써요.
5. 새 가드 테스트마다 가드 뮤턴트 한 줄, `cargo fmt --all`, READY 에서 `moai check affected --card` 한 번. tier 2 라서 이 변경을 쓰지 않은 세션의 전체 리뷰를 받고, 스킬이 바뀌면 착지 담당이 사용자 사본(`~/.claude/skills/moai`)을 `moai update` 로 맞추고 `diff -rq` 로 읽어 확인해요.
6. 개정 2: 사용자의 승인 뒤에만 시작해요. RED `tests/update_tux_tidy.rs`(`screen_preview_`, `screen_result_`, `screen_text_`, `screen_unchanged_`; 결과는 임시 HOME 에서 실제 `update` 함수로 만들고 화면 함수로 그려요. D-8 의 `run.status`·`remaining` 은 `screen_result_` 테스트가 같이 확인해요) → GREEN `src/update_tux.rs` 와 `src/update/run_receipt.rs` → 문서 문장 → 새 가드 테스트마다 가드 뮤턴트 한 줄, `cargo fmt --all`, 새 테스트 파일이 있으니 저장소 스캔 확인, READY 에서 `moai check affected --card` 한 번, 전체 리뷰.

## Risks

- 지우는 길이에 닿아요. 완화: 이 SPEC 은 새 삭제 코드를 더하지 않고 `tidy-apply` 를 불러요. 그 안에서 목록에 있는 파일만 하나씩, 보관본을 다시 읽어 맞은 뒤에만 지우고 폴더는 비었을 때만 지워요. 이 SPEC 의 위험은 호출 쪽(어떤 항목이, 누구의 고름으로, 어떤 HOME 에서)이에요.
- 미리 보기와 적용 사이에 폴더가 바뀔 수 있어요. 완화: 적용이 계획을 다시 계산해 `digest` 가 다르면 거절하고(`tidy-apply` 의 REQ-2), 지우기 직전에 파일마다 해시를 다시 봐요. 틈이 0 은 아니에요(부모 SPEC Risks 와 같아요).
- 24시간 보류(D-2)는 사람이 손댄 항목을 막는 근사일 뿐 증명이 아니에요. 오래전에 손댄 파일이 든 폴더는 후보가 될 수 있어요. 그래서 파일 단위가 아니라 항목을 보관본으로 먼저 옮기고(지우지 않음) `tidy-restore` 로 되돌릴 수 있게 한 것이 본 방어선이에요.
- 새 `tidy` 블록과 `cleanup`·`home` 블록은 모두 `~/.moai` 안에 써요. 한 번에 하나만 확인하게 하는 규칙(D-4)은 두 미리 보기가 서로를 낡게 만드는 일을 막지만, 두 블록 항목이 겹치는지는 증명하지 않았어요(tidy 블록은 현재 세대 HOME 에서만 보이고 `cleanup` 의 `~/.moai` 잔여물은 Go 세대에서만 나오니 겹치지 않는다고 읽었지만, 테스트로 지키지 않았어요).
- `src/update.rs` 는 Plan 2 의 두 조각이 같이 쓰는 파일이에요. 이 SPEC 은 새 파일에 논리를 두고 `update.rs` 에는 얇은 줄만 두지만 줄 충돌은 있을 수 있어요. 순서는 Plan 2 예요.
- 새 파일 `src/update_tidy.rs` 는 `src/update` 접두사 아래라 tier 2 바닥(`src/gate.rs` 의 `TIER2_PREFIXES`)에 들어가 전체 리뷰를 받아요. 또 SPEC-20261127-home-write-check 의 `tests/home_write_scan.rs` 가 HOME 루트 함수의 새 사용마다 표 행을 요구해요. 이 모듈이 파일 쓰기를 `tidy::apply` 에만 맡기면 새 행이 필요 없다고 읽었어요(미확인: 구현 때 스캔을 돌려 확인해요).
- 터미널 화면(`src/update_tux.rs`)이 `tidy` 블록을 보이는지는 읽지 않았어요(미확인). D-6 의 기본값은 그 파일을 건드리지 않는 것이에요.
- 이 SPEC 은 라인 번호를 적지 않았어요: `src/update.rs` 는 세 카드가 같은 때에 고쳐서 라인이 움직여요. 구현 때 이름(`UserLayerPlan`, `update_command_core`, `cleanup_token`, `layer_asks`)으로 찾아요.
- 개정 2(D-8): 실행 기록은 바깥 부분의 `receipt` 값을 `not_compared` 에 옮겨 적는데, `tidy_result.receipt` 는 쓰지 못했을 때의 `not_written` 이에요. 그 값을 receipt 로 적지 않아야 해요. `src/update.rs` 근처는 종료 코드를 다루는 다른 작업과 겹칠 수 있고, 겹치면 나중에 랜딩하는 쪽을 리더가 머지해요.
- 개정 2: `--confirm` 실행의 끝 화면은 `revert_order` 를 도는 줄에서 `revert.tidy` 를 이미 출력해요(`tidy` 가 맨 앞). 복원 명령이 없는 것은 `--confirm` 없는 실행(`mode: preview`)의 화면이에요. 구현은 같은 명령을 두 번 출력하지 않아야 해요(REQ-15, AC-9 의 "한 번만").
- 개정 2: 화면은 홈 상태 폴더의 파일 이름을 터미널에 써요. 완화: 이미 있는 보이는 표기 함수를 거쳐요(REQ-17).
- 개정 2: 후보가 많으면 화면이 길어져요(D-7). 계획의 항목 수는 실제 HOME 에서 재지 않았어요.
- 개정 2: 화면에 나온 `digest` 는 그 뒤 폴더가 바뀌면 낡아요. 그때 명령은 어떤 쓰기보다 먼저 거절해요(REQ-4).
- 개정 2: 테스트 대부분은 실제 `update` 함수의 결과를 화면 함수로 그려요. 두 테스트(`screen_result_on_a_terminal_…`)만 임시 HOME 과 비운 환경에서 실제 바이너리를 가상 터미널(pty)로 돌려요. 사람이 쓰는 터미널의 폭과 색 지원은 확인하지 않아요.

## Decisions

승인 전 제안이에요. 사용자나 위임받은 리더가 고르면 revision 을 올려 `approval` 을 기록해요(레인은 승인을 기록하지 않아요). 기본값은 권장안이에요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 고름과 토큰(기본): 미리 보기의 `tidy.digest` 를 `--confirm-tidy <digest>` 로 주고, 고를 항목마다 `--tidy-pick <path>` 를 반복해요(고름이 없으면 거절). 다이제스트는 `tidy-plan` 의 `digest` 와 같은 값이라 `tidy-apply` 도 같은 값을 받아요. `--confirm` 과 터미널 yes 는 `tidy` 를 적용하지 않아요. 대안 A: `cleanup` 처럼 토큰 하나가 보이는 항목 전부를 적용해요(카드의 "고른 것만 실행"을 바꾸므로 사용자만 고를 수 있어요). 대안 B: 항목마다 토큰을 따로 줘요(미리 보기가 커져요) | 카드 본문이 "only picked items run" 이고 `tidy-apply` 가 이미 `--pick` 과 `--confirm <digest>` 를 받아요. `cleanup` 의 `--confirm-cleanup` 이 "자기 토큰, `--confirm` 과 따로" 의 선례예요 | 플래그 둘과 `update_tidy.rs` 를 지워요. `tidy-apply` 는 그대로 있어요 |
| D-2 | 보류(기본): 계획 시각보다 24시간 안에 바뀐 항목은 `held`/`recent_change` 로 보이고 고를 수 없어요. 상수이고 프로필 키가 아니에요. 대안 A: 보류 없음(`tidy-apply` 의 "목록 뒤에 바뀌면 건너뜀"만 믿어요). 대안 B: 프로필 키(`src/profile.rs` 를 건드려요) | 카드가 "사용자 손이 닿은 파일은 건드리지 않는다"를 정하라고 했어요. 계획 규칙은 reports 외에는 최근 변경을 보지 않고, 부모 D-3 도 24시간 안의 git 활동을 `keep-recheck` 로 둬요. 이 SPEC 에서는 `tidy-plan` 을 고치지 않으려고 `update` 쪽에서 막아요 | 상수와 그 테스트를 지워요 |
| D-3 | 임계값(기본): 기본값만 써요. `tidy-plan` 의 `--threshold` 같은 옵션은 `update` 에 없어요. 대안: 프로필 키를 읽어요(부모 D-5, `src/profile.rs` 와 별도 SPEC 이 필요해요) | `src/profile.rs` 에 tidy 키가 없고 그 파일은 이 SPEC 의 범위 밖이에요 | 키를 읽는 줄을 더해요 |
| D-4 | 함께 쓰기(기본): `--confirm-tidy` 는 `--confirm-cleanup`·`--confirm-home` 과 함께 거절해요. `--confirm-switch`·`--confirm-git-hooks` 와는 함께 쓸 수 있어요. 대안: 셋 다 허용(항목이 겹치지 않는다는 테스트를 먼저 더해요) | `home` 과 `cleanup` 이 같은 이유("둘 다 `~/.moai` 항목을 옮겨 서로의 미리 보기를 낡게 해요")로 이미 함께 못 쓰게 되어 있어요. 이름 전환 스크립트와 git 훅은 `~/.moai` 항목이 아니에요 | 거절 줄을 지워요 |
| D-5 | 되돌리는 길(기본): 옮기는 것이 아니라 보관해요. `tidy-apply` 가 압축 보관본과 `list.json` 을 `<HOME>/.moai/archive/<UTC>/` 에 쓰고, 다시 읽어 맞은 뒤에만 원본을 지워요. `delete` 는 비어 있는 폴더뿐이에요. 답의 `revert.tidy` 는 `moai tidy-restore <HOME> --archive <UTC> --permission-reference <참조>` 형태의 명령이에요. 보관본은 지우지 않아요 | `tidy-apply` 와 `tidy-restore` 가 이미 착지했어요(SPEC-20261126-home-tidy-apply). 이 SPEC 은 그 답의 `archive` 이름을 그대로 써요 | 답의 `revert` 키를 지워요 |
| D-6 | 터미널 화면(개정 2): 화면이 켜진 터미널에도 `tidy` 행, 후보 목록과 고름 명령, 실행 결과와 오류, 복원 명령을 보여요. 화면을 끈 터미널의 요약 줄은 개정 1 그대로예요. 대안: 개정 1 처럼 화면을 두고 후속 카드로 해요 | 사용자가 "SPEC 개정 2로 추가 (추천)"를 골랐어요(노트 11242). 화면이 없으면 지운 뒤 되돌리는 명령이 안 보여요(노트 11239) | `src/update_tux.rs` 의 더한 줄과 `tests/update_tux_tidy.rs` 를 지워요 |
| D-7 | 목록 길이(기본): `archive`·`delete` 후보를 모두 한 줄씩 보여요. `keep` 은 개수만 보여요. 대안: 앞의 20개만 보이고 나머지는 개수와 `--json` 안내로 줄여요 | 고름에는 정확한 경로가 필요해서, 자르면 화면만 보고는 고를 수 없는 항목이 생겨요 | 줄 수 상한 한 줄을 더해요 |
| D-8 | 실행 기록(개정 2 승인 때 고름): `--confirm` 실행의 `run` 기록(`src/update/run_receipt.rs`)에 `tidy` 부분을 더해요. `tidy_result` 의 상태가 `committed` 면 끝난 부분이고, 아니면 남은 부분이라 `run.status` 가 `partial` 이고 `run.remaining` 에 `tidy` 가 있어요. tidy 를 고르지 않은 실행의 기록은 그대로예요. 대안: 기록에 더하지 않고 화면만 `tidy_result` 로 판정해요 | 사용자가 "실행 기록에 tidy 넣기"를 골랐어요(리더 노트 11249). tidy 만 실패한 실행이 JSON 답에서 `complete` 로 보이지 않아요 | 기록의 `tidy` 부분 줄과 그 테스트를 지워요 |
| D-9 | `tidy` 행의 표시(기본): 알림으로 보이고 열린 줄로 세지 않아요. 대안: `cleanup` 행처럼 경고로 보이고 "남은 것"에 세요 | 정리는 선택 사항이에요. 열린 줄로 세면 후보가 있는 HOME 은 매번 "남은 것"이 있다고 나와요 | 행의 표시 한 곳을 바꿔요 |

정한 것: D-1~D-5 는 개정 1 에서 승인한 그대로예요. 개정 2 승인에서 D-7 은 모두 한 줄씩, D-8 은 초안의 대안(실행 기록에 tidy 를 더함), D-9 는 알림을 골랐어요(노트 11249). 열린 질문은 없어요.

## Result

2026-11-29, macOS, 레인 `moai-adk-agent-jared`. 아래 커밋과 그 앞에서 본 것이에요. 실제 HOME 에는 실행하지 않았어요.

- 커밋: `cfdd6177d3`(RED), `8d3d0fa4c5`(구현), `aeb1df407a`(manifest 해시), `269dac5dea`(테스트 2개 추가), `46f3c13428`(`keep` 고름 테스트 수리). base 는 NeXT `6fba4af9fc` 를 가져온 머지 `f1c69c6994` 예요. 커밋 메시지의 트레일러를 고치려고 같은 트리를 다시 커밋했어요. 원래 커밋은 `bbbdb9029a`, `61aa5bf3f2`, `de484e9358`, `78da698859`, `c609dfe863` 이고 위의 실행과 `tdd` 기록은 그 커밋에서 했어요.
- 바뀐 곳: 새 모듈 `src/update_tidy.rs`, `src/update.rs`·`src/main.rs` 의 연결 줄, 라인 리스로 쓴 공유 파일 `src/lib.rs`·`src/help.rs`·`skills/moai/references/source-manifest.json`, 연산 문서 `docs/design-review/appendix/operations/tidy_apply.md`, 스킬 `skills/moai/workflows/update.md`, 테스트 `tests/home_tidy_cli.rs`. Scope 는 manifest 를 `skills/moai/source-manifest.json` 으로 적었지만 실제 경로에는 `references/` 가 있어요. `src/tidy/`, `src/update_cleanup.rs`, `src/profile.rs`, `src/update_tux.rs` 는 바뀌지 않았어요.
- TDD: RED 는 `bbbdb9029a` 에서 기록했어요(테스트 27개가 단언에서 실패). GREEN 은 `de484e9358` 뒤에 기록했어요. 뒤에 더한 테스트 2개는 이미 동작하던 것을 적은 것이라 처음부터 통과했고, 그 뒤 테스트 잠금을 다시 열었어요.

확인 명령은 적힌 그대로 실행했고 모두 exit 0 이에요.

- AC-1: met — `home_tidy_cli update_preview_` 4개, `update_user_layer_cli` 29개 통과
- AC-2: met — `home_tidy_cli update_refuse_` 10개 통과. 리뷰 참고: update 쪽의 `keep`·모르는 고름·digest 거절을 빼도 `--confirm` 없는 실행에서는 `tidy::apply` 가 쓰기 전에 거절해요.
- AC-3: met — `home_tidy_cli update_apply_` 7개 통과
- AC-4: met — `home_tidy_cli update_held_` 2개 통과
- AC-5: met — `home_tidy_cli update_protected_` 2개 통과
- AC-6: met — `home_tidy_cli update_outside_` 3개 통과
- AC-7: met — `home_tidy_cli update_help_` 1개, `--bin moai-cli help_rules` 16개, `--bin moai-cli operations_doc` 6개, `source_manifest_facts` 8개 통과, `moai spec check` 오류 0·경고 0. 연산 문서와 스킬 워크플로의 새 언급(`--confirm-tidy`, `--tidy-pick`, 보류 `recent_change`, `tidy-restore`)은 단위 테스트 `--lib the_operation_document_and_the_skill_name_the_tidy_flags` 1개가 읽고 통과했어요. 두 문서에서 그 문단을 지우면 각각 exit 101 로 실패해요.

- 가드 뮤턴트 16개(뮤턴트마다 소스 수정 하나와 이름을 지정한 테스트 하나): 첫 실행에서 15개가 죽었고, `keep` 갈래 뮤턴트 1개는 살아남았어요. 테스트를 고친 뒤(`c609dfe863`)에는 그 뮤턴트에서 테스트가 exit 100 으로 실패해 뮤턴트가 죽었어요. 문서 테스트의 뮤턴트 2개(문서마다 문단 삭제)도 죽었어요.
- 위험 경로 실행: 보관, 빈 폴더 삭제, 복원은 임시 HOME 에서 실제 바이너리를 돌리는 테스트로 실행했어요(리더 결정 10013).

레인이 범위 안에서 정한 것(노트 11230):

- 미리 보기는 `keep` 을 포함한 계획 항목 전부를 보여요. 항목에는 `path`·`action`·`rule`·`reason`·`bytes`·`newest` 가 있고 보류 항목에는 `held: "recent_change"` 가 더해져요. `kind` 는 싣지 않아요.
- 미리 보기는 `home_write::check` 를 부르지 않고(SPEC-20261127-home-write-check REQ-7) 분류한 세대를 `home_write::REFUSED` 와 비교해요. 적용 쪽은 그 검사를 불러요.
- `--confirm-tidy` 없는 `--tidy-pick` 은 거절해요.
- `revert.tidy` 는 보관한 것이 있을 때만 있고, `revert_order` 에서 `tidy` 가 맨 앞이에요.
- `--confirm` 없는 실행에서 tidy 를 돌린 뒤에 switch·git hooks 단계가 실패하면 답의 그 항목에 `state: error` 로 적어요.

남은 것:

- 개정 1 은 NeXT `9ad78de077` 에 랜딩했고 카드 기준 3 은 열려 있어요. 개정 1 에서 화면과 실행 기록이 tidy 를 담지 않던 것은 아래 개정 2 가 바꿨어요(사용자 선택 노트 11242).
- 계획을 계산할 수 없을 때 키를 더하지 않는 동작(REQ-1 의 failure 절)은 테스트가 없어요.

### 개정 2 (화면과 실행 기록)

2026-11-29, macOS, 레인 `moai-adk-agent-jared`. 위 개정 1 의 "`src/update_tux.rs` 는 바뀌지 않았어요" 줄은 개정 1 구간만 말해요. 실제 HOME 에는 실행하지 않았어요.

- 커밋: `f719ca3c1c`(RED), `93e4a3fa00`(구현), `a7090494d3`(manifest 해시).
- 바뀐 곳: 새 파일 `src/update_tux/tidy.rs`, `src/update_tux.rs` 의 호출 줄, `src/update/run_receipt.rs`(`tidy` 부분, 이유, `not_written` 제외, 단위 테스트 1개), 새 테스트 `tests/update_tux_tidy.rs`(21개), `tidy_apply.md` 와 `skills/moai/workflows/update.md` 의 한 문장, 라인 리스로 쓴 `skills/moai/references/source-manifest.json`. `src/update_tidy.rs`, `src/update.rs`, `src/tidy/` 는 바뀌지 않았어요.
- TDD: RED 는 `f719ca3c1c` 에서 기록했어요(21개 중 19개가 단언에서 실패, 바뀌지 않음을 지키는 2개는 통과). GREEN 은 `93e4a3fa00` 에서 기록했어요.

- AC-8: met — `cargo test --locked --offline --test update_tux_tidy screen_preview_` 통과(`tdd green`, 5개 테스트)
- AC-9: met — `cargo test --locked --offline --test update_tux_tidy screen_result_` 통과(`tdd green`, 12개 테스트. 두 개는 가상 터미널)
- AC-10: met — `cargo test --locked --offline --test update_tux_tidy screen_text_` 통과(`tdd green`, 2개 테스트)
- AC-11: met — `--test update_tux_golden` 21개, `--test update_tux_git_hooks` 6개, `--test update_tux_tidy screen_unchanged_` 2개 통과(`a7090494d3`)

- 가드 뮤턴트 7개(뮤턴트마다 소스 수정 하나, 테스트 target 전체 실행): 새 테스트 22개가 하나 이상의 뮤턴트에서 실패했어요. 뮤턴트는 `tidy` 행 없음, 후보 목록 없음, 모두 보류인 목록의 명령 숨김 없음, 결과 없음 검사 없음, 결과 블록 없음, 실행 기록의 `tidy` 부분 없음, 보이는 표기 없음이에요.

개정 2 에서 남은 것(테스트로 고정하지 않았거나 코드 읽기만 한 것):

- 터미널에서 질문에 yes 한 뒤의 결과에는 `tidy` 키가 없어서 그 화면에는 후보 목록이 없어요(`src/update.rs` 는 읽기 전용).
- (코드 읽기) `--confirm` 없는 실행에서 tidy 가 일부만 되거나 실패해도, 다른 열린 줄이 없으면 머리말은 "모두 최신" 그대로이고 결과 줄이 그 아래에 나와요.
- (코드 읽기) 복원 명령의 `<HOME>` 은 따옴표 없이 실제 경로로 바꿔요. 이미 있는 되돌리기 줄과 같은 방식이라, 경로에 공백이 있으면 복사해 실행할 때 따옴표가 필요해요.
- (코드 읽기) `--confirm` 실행의 "부분 적용" 머리말은 화면 판정(`tidy::ok`)과 실행 기록 두 곳이 함께 만들어요. 하나만 빼면 테스트가 잡지 못해요.
- 보류 표시가 있는 `keep` 항목을 "유지"로 세는 순서와, `--confirm` 없는 실행의 복원 줄 아래 `<reference>` 설명 줄은 테스트가 고정하지 않아요.
- Windows 와 Linux 실행, 사람이 쓰는 실제 터미널의 폭과 색은 확인하지 않았어요.
- `--confirm-switch` 와 함께 쓰는 조합은 테스트가 없어요(not_run).
- `--confirm` 없는 `moai update` 는 쓰기를 거절하는 HOME 이 아니면 미리 보기를 만들 때 상태 폴더를 걸어요(상한 항목 200,000개, 30초). 큰 실제 HOME 에서의 비용은 재지 않았어요.
- Windows·Linux 는 not_run 이에요.
- 랜딩 뒤에 랜딩 담당이 `~/.claude/skills/moai` 의 스킬 복사본을 `moai update` 로 맞추고 `diff -rq` 로 확인해야 해요.
