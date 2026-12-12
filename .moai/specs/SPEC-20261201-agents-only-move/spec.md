---
id: SPEC-20261201-agents-only-move
title: "AGENTS 파일만 CLAUDE 파일로 옮기고 import 줄을 지우는 경로"
status: approved
revision: 2
created: 2026-12-01
approval:
  by: user
  at: 2026-12-01
  basis: "원장 노트 12040(리더 기록): 사용자가 리더 세션의 질문 도구에서 'SPEC 개정 2를 digest sha256:99c51697713d2816d3f3d958fdc661145f6208b83b623b8f7bd46e9f7d3e243f 로 승인할까요?'(update.md 는 사실만 적고 순서 안내는 --help 로 옮김, import 는 실제로 있는 원본의 것만 센다는 새 문장)에 '이 digest로 승인 (추천)'을 골랐어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:99c51697713d2816d3f3d958fdc661145f6208b83b623b8f7bd46e9f7d3e243f"
---

# AGENTS 파일만 CLAUDE 파일로 옮기고 import 줄을 지우는 경로

## Intent

`CLAUDE.md` 가 `@AGENTS.md`(와 `@AGENTS.local.md`)를 싣는 프로젝트는 AGENTS 파일만 옮겨 은퇴시키는 도구 경로가 없어요. 이 SPEC 은 AGENTS 글을 `CLAUDE.md`·`CLAUDE.local.md` 로 옮기고 import 줄을 지우며, `<상태 폴더>/docs/local-rules/` 는 건드리지 않는 경로를 만들어요. 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

용어:

- 원본: 프로젝트 루트의 `AGENTS.md` 와 `AGENTS.local.md`.
- CLAUDE 파일: `CLAUDE.md`, `.claude/CLAUDE.md`, `CLAUDE.local.md`.
- import: 코드 펜스와 코드 스팬 밖의 낱말 `@<경로>` 로, 그 파일이 있는 폴더 기준으로 원본을 가리키는 것.
- 지울 수 있는 import 줄: import 낱말만(목록 표시는 허용) 있는 줄.
- 있는 원본: 지금 루트에 있는 원본. 없는 원본을 가리키는 줄은 `move` 가 지우지 않고, `remove-originals` 는 그 줄도 import 로 보고 거절해요.
- Go 세대 `CLAUDE.md`: `SPEC-20261126-claude-md-fresh-merge` D-2 의 판정.

지금 동작(base `39beac6436`, 임시 HOME 픽스처 5개, `cargo test` 5 passed):

- 두 import 줄이 있는 Go 세대가 아닌 `CLAUDE.md`: pick 은 "CLAUDE.md already imports AGENTS.md" 로 끝난 것으로 읽혀요. `move` 는 아무것도 쓰지 않고 `remove-originals` 는 거절돼요. 개인 파일 복사만 돼서 import 줄과 원본 둘이 남아요.
- `@AGENTS.local.md` 만 있는 `CLAUDE.md`, `.claude/CLAUDE.md` 의 `@../AGENTS.md`: `move` 다음 `remove-originals` 가 적용되고, import 줄이 없어진 파일을 가리킨 채 남아요.
- 같은 프로젝트에서 import 두 줄을 손으로 지우면 `move` 와 `remove-originals` 가 끝까지 되고 local-rules 는 그대로예요.
- Go 세대 `CLAUDE.md`: pick 과 개인 복사가 모두 막히고 `claude-md` 의 `replace` 만 제안돼요. 그 대상에 local-rules 가 들어가요.

공식 문서 확인: https://code.claude.com/docs/en/memory.md (2026-12-01 06:59:34 UTC 읽음, sha256 `94d4ed02f1998e6e0b63e707e37b488cf58d93ac07eae448e1e5a0b6a638b4c4`). 상대 경로는 그 파일 기준으로 풀리고, 코드 스팬과 코드 블록은 import 로 읽지 않으며, 따옴표로 감싼 경로는 싣지 않고, 중첩은 네 단계까지예요. 없는 파일을 가리키는 import 의 동작은 문서에 없어요(unverified).

## Docs

- `CLAUDE.md` 가 AGENTS 파일을 import 하는 프로젝트에서 `move` 를 고르면, 대상 파일이 아직 통째로 담지 않은 원본 글만 `CLAUDE.md`·`CLAUDE.local.md` 로 복사되고 import 줄이 지워져요. 원본은 남아요.
- 없는 원본(예: `AGENTS.local.md` 가 없는 체크아웃)을 가리키는 줄은 남아요. 그 줄이 있으면 `remove-originals` 가 거절되니 직접 지워야 해요.
- 원본 삭제는 지금처럼 따로 `remove-originals` 를 승인해야 해요. 지운 바이트는 receipt 에 남고 되돌릴 수 있어요.
- import 가 다른 글과 한 줄에 있으면 `move` 가 그 파일과 줄을 알려 주고 아무것도 쓰지 않아요. 그 줄을 고친 뒤 다시 보면 돼요.
- 옛 Go 도구가 만든 `CLAUDE.md` 에서는 CLAUDE 파일이 원본을 import 하는 동안 직접 명령 `moai agents-merge-plan --pick move` 로 보고 `moai agents-merge-apply` 로 적용해요. 관리 블록은 쓰지 않고, `AGENTS.md` 에 MoAI 관리 구간이 있으면 막혀요. `claude-md` 의 `replace`·`leave` 선택은 그대로 남고 local-rules 는 옮겨지지 않아요. `update.md` 는 update 가 여기서 아무것도 적용하지 않는다는 것만 말하고, 쓰는 법은 두 명령의 `--help` 에 있어요.
- 예: `@AGENTS.md` 와 `@AGENTS.local.md` 두 줄이 있는 프로젝트에서 `move` 를 적용하면 두 줄이 없어지고, 이어서 `remove-originals` 를 승인하면 원본 둘이 지워져요.
- 속하는 개념: `moai update` 의 AGENTS 파일 선택.

## Non-goals

- `.claude/rules`, 하위 폴더, 사용자 홈의 파일이나 원본 속 중첩 import 를 따라가 찾는 일.
- 복사한 글을 import 가 있던 자리에 넣는 일. 지금처럼 끝에 붙어서 읽는 순서가 바뀔 수 있어요.
- `move` 안에서의 삭제, 새 pick id, `AGENTS.md`·`AGENTS.local.md`·local-rules 파일의 수정, `.claude/AGENTS.md` 이동.
- Go 세대 파일에서 update 미리보기에 선택을 보이는 일(Q3).
- `claude` doctor 의 import 읽기, `generation.json` 의 낡은 항목.

## Requirements

- REQ-1: When the user applies the pick `move` to a project whose CLAUDE files hold a removable import line of an original that exists, the updater shall copy into its CLAUDE file the text of each original that the file does not already hold whole and then remove those import lines, keeping every other byte of those files.
- REQ-2 (REQ-1): IF a write fails or a file changed after the preview, THEN the updater shall leave every file with the bytes it had before the pick.
- REQ-3 (REQ-1): IF an import of an original is not a removable import line, the text it loads would not be whole in a CLAUDE file after the move, or the root `CLAUDE.md` is a Go-generation file and `AGENTS.md` holds MoAI's managed section, THEN the updater shall block `move`, name the file and the reason and write nothing.
- REQ-4: The updater shall refuse `remove-originals` while a CLAUDE file imports either original. · failure: none — a refusal writes nothing
- REQ-5: The `move` receipt shall hold, before any import line is removed, an owner-only copy of each file whose lines are removed and the hashes of that file before and after.
- REQ-6: When the user reverts a `move` receipt, the updater shall restore the files in the reverse order of the writes and keep any file that changed since, naming it.
- REQ-7 (REQ-6): IF an original that a restored import line points at is missing, THEN the updater shall refuse the whole revert, write nothing and name the removal receipt to revert first.
- REQ-8: Where the root `CLAUDE.md` is no Go-generation file and a CLAUDE file imports an original that exists, the update preview shall offer the picks `move` and `leave` instead of reading the project as settled. · failure: none — a preview writes nothing
- REQ-9: Where the root `CLAUDE.md` is a Go-generation file, the direct merge commands shall offer `remove-originals` alone when its plan is ready, `move` alone when it is not ready and a CLAUDE file imports an original that exists, and otherwise the held `claude-md` answer of today. · failure: none — every other write stays held
- REQ-10: The updater shall write no managed block and run no generation writer for a `move` on a project whose root `CLAUDE.md` is a Go-generation file. · failure: none — nothing new is written
- REQ-11: The updater shall leave a Go-generation `CLAUDE.md` reading as Go-generation, with the `claude-md` step still offering `replace` and `leave`, after `move`, its revert and `remove-originals`. · failure: none — the proof does not depend on the removed lines
- REQ-12: The `claude-md` preview shall count no `moai:merged-` marker line as a project line and leave out of the new files every line that imports an original, also after that original is gone. · failure: none — the old bytes stay in the backup

## Acceptance

- AC-1 (REQ-1): Go 세대가 아닌 픽스처(두 import 줄과 local-rules; `@AGENTS.local.md` 만; `.claude/CLAUDE.md` 의 `@../AGENTS.md`; 개인 글이 이미 복사된 상태)에서 `move` 하나 뒤에 원본 글이 CLAUDE 파일에 통째로 한 번 있고 import 줄이 없으며, 다른 줄·원본·local-rules 는 바이트 그대로예요. 고치기 전에 실패해요 · verify: `cargo test --locked --offline --test agents_only_move_cli path_`
- AC-2 (REQ-2, REQ-3): 문장 중간 import, 절대 경로 import, 원본 안의 원본 import, 낡거나 손댄 병합 블록, 미리보기 뒤 바뀐 파일은 아무것도 쓰지 않고 파일과 이유를 말해요. 코드 스팬·펜스 안의 글자는 import 로 세지 않아요 · verify: `cargo test --locked --offline --test agents_only_move_cli refuse_`
- AC-3 (REQ-4): import 가 남아 있으면 `remove-originals` 가 거절돼요. `move` 는 아무것도 지우지 않고, 삭제는 미리보기의 digest 와 permission reference 가 있어야 하며, receipt 의 사본이 원본과 바이트까지 같고 되돌리면 복원돼요 · verify: `cargo test --locked --offline --test agents_only_move_cli originals_`
- AC-4 (REQ-5, REQ-6, REQ-7): `move` 를 되돌리면 파일이 처음 바이트가 되고, 바뀐 파일은 남기며 이름을 말해요. import 가 가리킬 원본이 없으면 되돌리기 전체를 거절하고 먼저 되돌릴 receipt 를 말해요 · verify: `cargo test --locked --offline --test agents_only_move_cli revert_`
- AC-5 (REQ-8): update 미리보기가 import 프로젝트에 `move`·`leave` 를 내고 `move` 가 지울 파일과 줄을 보여 줘요 · verify: `cargo test --locked --offline --test agents_only_move_cli preview_`
- AC-6 (REQ-9, REQ-10): Go 세대 픽스처(마커 증명, manifest 증명만)에서 직접 `move` 뒤에 import 줄이 없고 관리 블록이 없으며 생성 파일·local-rules·다른 파일이 그대로예요. 다른 pick 과 단일 병합은 계속 `claude-md` 단계를 이름 불러요 · verify: `cargo test --locked --offline --test agents_only_move_cli go_move_`
- AC-7 (REQ-11): 그 `move`, 되돌리기, `remove-originals` 뒤에도 `claude-md` 단계가 `replace`·`leave` 를 내요 · verify: `cargo test --locked --offline --test agents_only_move_cli go_step_`
- AC-8 (REQ-4, REQ-9): Go 세대에서 `remove-originals` 는 import 가 없고 글이 통째일 때만 나오고, 미리보기 digest 로만 지우며 receipt 로 복원돼요 · verify: `cargo test --locked --offline --test agents_only_move_cli go_originals_`
- AC-9 (REQ-12): `move` 뒤의 `claude-md` 미리보기에서 병합 마커 줄은 프로젝트 줄이 아니고, 원본이 지워진 뒤에도 원본 import 줄이 새 파일에서 빠져요 · verify: `cargo test --locked --offline --test agents_only_move_cli go_hunk_`
- AC-10 (REQ-1, REQ-3): import 읽기와 줄 제거의 단위 테스트가 통과해요 · verify: `cargo test --locked --offline --lib agents_local_merge`
- AC-11 (REQ-4, REQ-8, REQ-12): 이웃 테스트가 통과해요. 바뀌는 옛 동작(import 줄이면 pick 없음, Go 파일이면 pick 없음)을 고정한 테스트만 새 요구에 맞춰 고쳐요 · verify: `cargo test --locked --offline --test claude_md_picks_cli --test project_update_claude_md_cli --test update_closing_commit --test claude_md_layout_scan --test next_flow_skill_scan --test source_manifest_facts --test agents_migrate_cli`

## Scope

- write: `.moai/specs/SPEC-20261201-agents-only-move/`
- write: `tests/agents_only_move_cli.rs`
- write: `src/agents_local_merge/imports.rs`
- write: `src/agents_local_merge.rs`
- write: `src/agents_local_merge/picks.rs`
- write: `src/agents_local_merge/originals.rs`
- write: `src/project_update/claude_md.rs`
- write: `src/project_update.rs`
- write: `src/ops/agents_merge_apply.rs`
- write: `src/ops/agents_merge_revert.rs`
- write: `skills/moai/workflows/update.md`
- write: `docs/design-review/appendix/operations/agents_merge_plan.md`
- write: `docs/design-review/appendix/operations/agents_merge_apply.md`
- write: `docs/design-review/appendix/operations/project_update_plan.md`
- write: `docs/design-review/appendix/operations/claude_md_plan.md`
- write: `tests/claude_md_picks_cli.rs`
- write: `tests/project_update_claude_md_cli.rs`
- write: `tests/claude_md_layout_scan.rs`
- write: `tests/home_env_readers.rs`
- write: `docs/guide/_inbox/SPEC-20261201-agents-only-move.md`
- write: `skills/moai/references/source-manifest.json` — 공유 파일이라 card line-lease 로 해시 줄만 써요.
- read-only: `src/agents.rs`
- read-only: `src/claude.rs`
- read-only: `src/apply.rs`
- forbidden: 설치된 HOME 과 실제 사용자 설정, 실제 프로젝트 쓰기, `moai-adk-go` 쓰기, `<상태 폴더>/docs/local-rules/` 를 옮기거나 지우는 쓰기, 승인한 `remove-originals` 없는 원본 삭제

## Plan

1. 실패하는 테스트를 `tests/agents_only_move_cli.rs` 에 먼저 넣고 커밋해요(승인 뒤). 상태 폴더 이름은 `state_root` 로 물어요.
2. import 읽기(`imports.rs`): 찾기, 지울 수 있는 줄과 막는 줄의 구분, 줄 제거.
3. `originals.rs`: 세 CLAUDE 파일의 import 가 있으면 삭제 거절.
4. `agents_local_merge.rs`: pick 에서만 import 를 지나 복사하는 길. 단순 plan·apply 의 답은 지금 그대로예요.
5. `picks.rs`: 미리보기·digest·적용 순서·receipt 의 import 줄 부분·되돌리기, Go 세대의 제안 규칙.
6. `claude_md.rs`: 병합 마커 줄과 원본 import 줄.
7. 옛 동작을 고정한 테스트와 `update.md`, 명령·단계 설명, 부록 문서.
8. manifest(line-lease), docs inbox, Result, `cargo fmt`, clippy, 뮤턴트(커밋 뒤), `moai check affected --card`.

## Risks

- 새 receipt 를 이전 빌드가 되돌리면 import 줄 부분을 복원하지 않고 되돌린 것으로 표시할 수 있어요(코드 읽기, 실행 안 함).
- Go 세대 파일에 AGENTS 글이 덧붙으면 나중 `replace` 에서 비교가 좁아지지 않아 덧붙은 줄이 모두 프로젝트 줄로 나오고, 기록한 `leave` 는 낡아 다시 물어요.
- 실제 프로젝트는 문장 중간 import, 원본 속 import, 자격 증명처럼 보이는 줄 때문에 `move` 가 막힐 수 있어요. 실제 템플릿 모양은 재지 않았어요(unverified).
- 복사할 원본은 128 KiB, 합친 대상은 256 KiB 를 넘으면 막혀요.
- `SPEC-20261126-claude-md-fresh-merge` Intent 에 적힌 실제 프로젝트(2026-11-26 읽기)는 `AGENTS.local.md` 와 `CLAUDE.local.md` 의 다른 줄이 2개뿐이에요. `move` 는 대상이 원본 글을 통째로 담지 않으면 덧붙이므로, 그런 프로젝트에서는 `CLAUDE.local.md` 에 거의 같은 글이 두 번 남고 줄이려면 사용자가 직접 정리해야 해요. 그 프로젝트의 지금 파일에 MoAI 관리 구간이나 표지가 있는지(있으면 `move` 가 막혀요), import 가 줄에 홀로 있는지는 확인하지 않았어요(unverified).
- 없는 원본의 import 줄이 남는 체크아웃에서는 사용자가 그 줄을 직접 지우기 전까지 `remove-originals` 를 쓸 수 없어요. 지운 줄은 되돌리기가 원본 없이 되살릴 수 없어서 `move` 가 남겨요.
- `.claude/CLAUDE.md` 의 `@AGENTS.md` 처럼 루트 원본을 가리키지 않는 낱말은 `move` 가 지우지 않지만, 남겨 둔 낱말 검사(D-4) 때문에 `remove-originals` 는 거절돼요.
- `remove-originals` 는 CLAUDE 파일 경로가 링크·폴더이거나 읽기 한도를 넘어도 거절해요.
- 없는 파일을 가리키는 import 의 호스트 동작, 실제 `claude` 세션, Linux, Windows 는 확인하지 않아요.

## Interview

- Q1: moai 가 어떤 import 줄을 지워도 되나요? (가, 추천) import 만 있는 줄만 지우고, 다른 글과 섞인 줄·절대 경로는 `move` 를 막고 파일과 줄을 알려요. 그 줄은 사용자가 한 번 고쳐요. (나) 문장 안의 import 낱말만 잘라 내요. 사용자의 문장을 고쳐 써서 어색한 글이 남을 수 있어요. (다) import 가 든 줄 전체를 지워요. 그 줄의 다른 글은 receipt 로만 되찾아요. → A: "(가) import만 있는 줄만 (추천)"
- Q2: import 줄 제거를 어느 선택에 넣을까요? (가, 추천) 지금의 `move` 에 넣고 삭제는 지금처럼 `remove-originals` 로 따로 승인해요. import 프로젝트는 답하기 전까지 최신이 아닌 것으로 보여요. (나) 새 선택 이름을 만들어요. 기존 승인 요구와 선택 스키마가 더 많이 바뀌어요. (다) 복사·import 제거·삭제를 한 번에 해요. 복사본을 보기 전에 파일이 지워지고 "삭제는 move 에 넣지 않음" 결정이 뒤집혀요. → A: "(가) move에 넣기 (추천)"
- Q3: `SPEC-20261126-claude-md-fresh-merge` D-7(Go 세대 `CLAUDE.md` 에는 `move`·`remove-originals` 를 내지 않고 `claude-md` 의 새 설정 흐름만 씀)을 두 선택에 한해 뒤집을까요? D-7 의 근거는 "새로 설정 후 병합"이라는 사용자 방향이에요(그 파일은 `status: draft` 이고, Result 에는 리더가 사용자 선택에 따라 개정 2를 승인했다고 적혀 있어요). (가, 추천) 직접 명령에서만 열고 `update.md` 에 적어요. 이 요청을 낸 상황(Go 세대, local-rules 유지)이 풀려요. 옛 `CLAUDE.md` 에 AGENTS 글이 덧붙어요. (나) (가)에 더해 update 미리보기에도 보여요. 찾기 쉽지만 `replace` 와 겨루는 질문이 둘 생겨요. (다) 뒤집지 않고 후속 작업으로 미뤄요. REQ-9~REQ-12 와 AC-6~AC-9 가 빠지고, 이 요청을 낸 상황은 그대로 남아요. → A: "(가) 직접 명령에서만 (추천)"
- Q4: 승인한 Q3 (가)는 `update.md` 에 직접 명령 `moai agents-merge-plan --pick move` 를 적는 것이었는데, 기존 테스트(`tests/secret_deny_cli.rs`)가 `update.md` 전체에서 `--pick` 을 금지해요(update 가 비밀 차단 적용 단계를 두지 않게 하려는 단언). 어떻게 할까요? → A: "사실만 적기 (추천)" (원장 노트 12028. `update.md` 에는 update 가 여기서 아무것도 적용하지 않고 직접 명령과 `--help` 가 설명한다고만 적고 테스트는 그대로 둬요)

## Decisions

Q1~Q4 의 답을 반영한 개정 2예요. 개정 1과 달라진 곳은 `update.md` 에 적는 내용(D-10, Q4)과, import 판정이 있는 원본만 본다는 것(REQ-1·REQ-8·REQ-9, D-12)이에요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 지금의 `move` 에 import 제거를 넣고 삭제는 `remove-originals` 로만 해요 | 삭제는 move 에 넣지 않는다는 승인된 결정(picks D-8, layout D-3)을 지켜요 | 새 pick id |
| D-2 | import 만 있는 줄만 지우고 나머지는 `move` 를 막아요 | 사용자의 문장을 고쳐 쓰지 않아요 | 낱말 단위 제거 |
| D-3 | 적용 순서는 관리 블록, AGENTS 글, 개인 글, 마지막에 import 줄이에요 | 중간에 끊기면 글이 두 번 실릴 뿐 빠지지 않아요 | 순서 바꾸기 |
| D-4 | 삭제 거절은 세 CLAUDE 파일의 import 를 봐요. 지금의 낱말 검사도 남겨요 | 측정한 끊긴 import 를 닫아요. 규칙 폴더와 중첩 import 는 Non-goals | 검사 범위를 넓혀요 |
| D-5 | receipt 하나에 import 줄 부분을 더하고, 필요한 원본이 없으면 되돌리기 전체를 거절해요 | 되돌리기가 마지막 사본을 지우거나 끊긴 import 를 되살리지 않아요 | 거절을 빼요 |
| D-6 | 이미 복사된 개인 글은 그대로 두고 import 만 지워요. 원본이 바뀌었거나 블록을 손댔으면 `move` 를 막아요 | 중복 없이 두 번 실리는 상태가 끝나요 | 두 번째 블록을 붙여요 |
| D-7 | Go 세대 파일에서는 직접 명령에만 `move`·`remove-originals` 를 열고 나머지 쓰기는 보류해요. fresh-merge D-7 을 이 두 선택에 한해 대신해요 | Q3 추천안. 사용자 승인이 있어야 해요 | fresh-merge D-7 로 돌아가요 |
| D-8 | Go 세대에서 `AGENTS.md` 에 MoAI 관리 구간이 있으면 `move` 를 막아요 | 블록을 쓰지 않으므로 그 글이 어디에도 실리지 않게 돼요 | 경고만 해요 |
| D-9 | `claude-md` 미리보기가 병합 마커 줄과 원본 import 줄을 빼요 | 옮긴 뒤의 `replace` 가 짝 없는 마커나 끊긴 import 를 새 파일에 넣지 않아요 | 경고만 해요 |
| D-10 | Go 세대에서 `move` 와 백업 단계의 순서는 `moai agents-merge-apply --help` 에 적고 코드로 막지 않아요. `update.md` 에는 update 가 여기서 아무것도 적용하지 않고 직접 명령과 `--help` 가 설명한다고만 적어요 | Q4 답. `update.md` 에 적용 절차를 두지 않는 기존 단언을 지켜요 | `update.md` 에 명령을 적고 그 단언을 좁혀요 |
| D-11 | 새 SPEC 이 대신하는 문장: `SPEC-20261122-claude-md-project-picks` REQ-3(Go 파일은 블록 없음)·REQ-6(지우는 import 줄은 예외)·REQ-10(import 부분), `SPEC-20261124-claude-md-product-next` REQ-2·REQ-3·REQ-7·D-9, `SPEC-20261126-claude-md-fresh-merge` REQ-2·AC-1(두 선택)·REQ-4(병합 마커 줄)·REQ-6(지워진 원본의 import 줄)·D-7. 옛 SPEC 파일은 고치지 않아요 | 옛 SPEC 의 승인 범위를 흔들지 않아요 | 옛 SPEC 을 고쳐 다시 승인받아요 |
| D-12 | 없는 원본을 가리키는 import 줄은 `move` 가 남기고, 미리보기와 `move` 제안은 있는 원본의 import 만 세요 | 원본이 없으면 글이 통째인지 확인할 수 없고 지운 줄을 되돌릴 수 없어요. 개인 파일이 없는 체크아웃에서 공유 `CLAUDE.md` 의 줄을 지우지 않아요 | 없는 원본의 줄도 지우고 되돌리기 규칙을 바꿔요 |

## Result

작성 레인이 head `a7aeb9fb4a`(base `028de94206`)에서 직접 실행한 결과예요. 위험한 경로(링크, 실패하는 쓰기, 미리보기 뒤 바뀐 파일, 삭제와 되돌리기)는 임시 HOME 과 임시 프로젝트의 Rust 테스트로만 돌렸고, 실제 프로젝트와 설치된 HOME 에는 쓰지 않았어요. 새 CLI 테스트 16개는 고치기 전(`ad1d529bbd`)에 0 passed, 16 failed 였어요(`moai tdd red` 기록, exit 101). 표의 `A` 는 `cargo test --locked --offline --test agents_only_move_cli` 이고 모든 cargo 명령은 heavy slot 안에서 돌렸어요.

- AC-1: met — `A path_` 2 passed
- AC-2: met — `A refuse_` 4 passed
- AC-3: met — `A originals_` 2 passed(`originals_are_deleted_only_while_no_claude_file_imports_them` 와 이름에 같은 글자가 든 `go_originals_removal_is_offered_only_without_imports_and_with_whole_text`)
- AC-4: met — `A revert_` 2 passed
- AC-5: met — `A preview_` 1 passed
- AC-6: met — `A go_move_` 2 passed
- AC-7: met — `A go_step_` 1 passed
- AC-8: met — `A go_originals_` 1 passed
- AC-9: met — `A go_hunk_` 2 passed
- AC-10: met — `cargo test --locked --offline --lib agents_local_merge` 43 passed
- AC-11: met — AC-11 verify 명령 그대로: `claude_md_picks_cli` 29, `project_update_claude_md_cli` 93, `update_closing_commit` 7, `claude_md_layout_scan` 7, `next_flow_skill_scan` 80, `source_manifest_facts` 8, `agents_migrate_cli` 13 passed
- 카드 체크: `moai check affected --card 028de94206..HEAD` result=PASS(targets 157, 2757 passed, diff_check·fmt·clippy·windows_clippy exit 0)
- 가드 뮤턴트: 새 테스트마다 보호하는 코드를 하나 빼면 실패해요(24줄, 모두 exit 101). `remove-originals` 의 import 거절은 CLI 테스트만으로는 빼도 통과해서 단위 테스트 `the_plan_is_refused_for_an_import_the_word_check_does_not_catch` 를 더했어요(`85dd7ea1e8`).
- `update.md`: Q4 답대로 update 경로가 여기서 아무것도 적용하지 않는다는 것과 두 직접 명령의 `--help` 만 가리켜요. `tests/secret_deny_cli.rs` 는 바꾸지 않았고 15 passed 예요.

확인하지 않았거나 남는 것:

- Go 세대의 `move` 는 관리 블록 부분이 없어서 receipt 저장 위치 전환 검사를 지나지 않아요. 이 경우를 겨냥한 테스트는 없어요(코드 읽기).
- `go_step_` 테스트의 `claude-md` 단계 단언만 겨냥한 뮤턴트는 만들지 못했어요. 그 테스트의 뮤턴트는 `remove-originals` 제안에서 실패해요.
- `home_env_readers` 의 새 행과 `claude_md_layout_scan` 의 새 행에는 가드 뮤턴트를 돌리지 않았어요.
- 실제 `claude` 세션, 실제 프로젝트의 파일 모양, Linux, Windows 실행(Windows 는 clippy 만), 이전 빌드의 되돌리기는 확인하지 않았어요.
- base 뒤에 NeXT 에 랜딩한 HOME 스캔 규칙은 이 브랜치에 돌리지 않았어요. 랜딩의 join 체크가 확인해요.
