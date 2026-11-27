---
id: SPEC-20261123-home-state-retire
title: "The earlier HOME state folder <home>/.moai-cli is archived whole under <home>/.moai/archive by one confirmed step, and every command then resolves <home>/.moai and never reads the earlier folder"
status: approved
revision: 6
created: 2026-11-23
approval:
  by: user
  at: 2026-11-27
  basis: "리더 노트 10910(USER-APPROVAL, 2026-11-27, 리더 세션의 질문 도구): 사용자가 직접 골랐어요 — '승인, 릴리즈 전에 함 (Recommended)'(개정 6 승인, 요구 REQ-16..REQ-23 포함, 픽스처 이동은 다른 카드들이 그 파일을 놓은 뒤에, moai update 쪽은 기준 바이너리 이름 카드가 랜딩된 뒤에), D-7 (a), D-8 (a). D-9와 D-10은 그 질문의 둘째 항목으로 함께 승인됐어요. 선택은 리더가 옮긴 글이고 이 레인이 직접 보지는 않았어요. digest 는 SPEC-READY 노트 10896 의 커밋 c1a1b22ea6 에서 moai spec show 로 읽은 approval_digest 예요."
  digest: "sha256:2d1d6e556967846cbbdd7ca0bbec5af9fe707d9ec48383f231f01b739781c5b8"
---

# 옛 HOME 상태 폴더 `<home>/.moai-cli` 는 읽지 않고, 확인 한 번으로 `<home>/.moai/archive/` 아래에 통째로 치워요

## Intent

### 개정 6(조각 2) — 조각 1 이 이미 한 것과 이 개정이 더하는 것

판 번호: 머리말은 `revision: 4` 였고 Result 와 커밋 `1d540cc8a4` 는 "개정 5" 라고 적어서, 이 초안은 변경 이력의 마지막 번호 다음인 6 으로 매겨요.

- 조각 1(랜딩 완료, head `1d540cc8a4`, NeXT `1e8114aba0`, 2026-11-23): 독립 명령 `home-archive-plan`·`home-archive-apply`·`home-archive-revert`(`src/home_state_retire.rs`, `src/ops/home_archive_*.rs`). 미리보기·확인 토큰·저널·되돌리기·`PATH` 안내가 있고 AC-1..AC-11 이 met 예요. 리졸버, 읽기 지점 제거, `moai update` 연결, 픽스처 이동은 하지 않았어요(Result 의 "Not in this slice").
- 조각 2(이 개정): 위에서 하지 않은 넷을 한 가지에서 해요. (1) HOME 리졸버가 `<home>/.moai` 만 답해요(REQ-16, REQ-17). (2) 옛 폴더를 읽는 곳을 없애요(REQ-18). (3) `moai update` 가 보관 단계를 보이고 확인 뒤에만 적용해요(REQ-19, REQ-20, REQ-21, REQ-23). (4) 옛 폴더를 HOME 상태로 짓는 픽스처가 `<home>/.moai` 로 옮겨 가요(REQ-22). 사용자 선택 "이번 릴리즈 전에 함"(원장 노트 10871, 2026-11-27)이 이 조각을 이번 릴리스 안에 두는 근거이고, 승인이 아니라 진행 결정이에요. 승인은 이 초안이 SPEC-READY 로 올라간 뒤에 따로 받아요.

### 기존 결정(조각 1 때부터)

사용자 결정 6504(2026-11-22)와 리더 답(2026-11-23, 카드 C-199 노트)이에요.

- moai 는 `<home>/.moai-cli` 를 다시는 읽지 않아요. 대체 읽기도, 이동하려는 읽기도 없어요. 볼트는 다시 입력해요(`moai key-set glm --prompt`).
- 옛 폴더는 파일을 열지 않고 이름 바꾸기 한 번으로 `<home>/.moai/archive/moai-cli-<UTC>/` 아래로 옮겨요(같은 파일 시스템, 권한·바이트·볼트 0700/0600 그대로). 미리보기가 모든 항목과 막힘을 보이고, 확인 토큰 뒤에만 적용하고, 되돌리기는 이름을 되돌려요. 아무것도 지우지 않아요. 보관 폴더를 지우는 일은 사용자가 따로 골라요.
- HOME 리졸버는 `<home>/.moai` 만 답해요(`<home>/.moai-cli` 가 있든 없든). 이 변경은 옛 폴더를 HOME 상태로 짓는 픽스처 테스트와 함께 가야 해서(리더 결정 2026-11-23, 노트 7377) 조각 1 에서는 빠졌고 조각 2(개정 6)가 해요. 기존 카드 기준의 "옮긴 뒤 옛 경로도 읽음" 은 6504 에 따라 폐기해요. 카드 기준 문구는 아직 낡은 채라서 카드에서 고쳐 써야 해요(Decisions D-14).

왜 이동·병합이 아닌가: 옛 폴더에는 설치 id 가 바이너리 경로 해시라서 폴더가 옮겨지면 영수증이 낯선 것이 되고(`install.rs`, `update.rs` 의 별칭 읽기), 백업 영수증이 절대 경로를 품고, 이름이 겹치는 항목(`backups`, `bin`, `projects`, `state`)은 Go 세대와 한 폴더를 나눠 써요. 이 모든 읽기를 되살리는 이동은 6504 가 일부러 없앤 읽기를 되살려요. 보관 이동은 파일을 읽지 않아서 이 문제들이 생기지 않아요.

### 읽은 것(2026-11-23, NeXT 끝 `4266b0586c`, 읽기만)

- 이미 있는 짝: `src/home_retire.rs`(Go 상태를 `<home>/.moai-go-retired/<UTC>/` 로 치움)와 `src/move_journal.rs`(이름 바꾸기 한 번씩, 쓰기 전 저널, 재개, 같은 항목만 되돌림, 같은 장치만, 링크는 따라가지 않음). 새 단계는 이 둘의 뼈대를 그대로 써요.
- 이동기 `home-install-plan/apply/revert`(`src/home_install*.rs`)는 옛 폴더를 일부러 읽어요(`home_install.rs:40-41, 712-713, 792`). 이 읽기를 지우는 일은 `update.rs`·`tests/update_moved_receipts.rs`(다른 카드가 쥠)와 얽혀서 이번 조각 밖이에요(Non-goals).
- HOME 리졸버(`src/home_root.rs`)는 조각 1 에서 "옛 폴더가 있고 표식이 없으면 옛 폴더" 규칙 그대로 두었어요(2026-11-23 읽음).

### 읽은 것(2026-11-27, NeXT 끝 `d80ed2e7b6`, 읽기만, 이 기계의 실제 HOME 은 읽지 않았어요)

카드 기준 2("After the move every command resolves ~/.moai; old paths are still read; PATH guidance printed, shell files untouched")를 세 절로 나누어 tip 에서 읽었어요.

| 기준 2 의 절 | 지금 tip | 근거 |
| --- | --- | --- |
| 옮긴 뒤 모든 명령이 `~/.moai` 로 풀려요 | 충족 안 됨 | `src/home_root.rs:21-50` 의 `dir`·`path` 는 옛 폴더가 있고 표식이 없으면 옛 폴더를, 표식 없는 Go 세대 HOME 과 mixed·interrupted·refuse 판정 HOME 도 옛 폴더 이름을 답해요(`src/state_root.rs:734-749` 의 `resolves_to_moai` 가 그 밖의 판정에 `false`). 이 규칙을 고정한 `tests/path_root_default.rs` 의 `home_with_only_its_earlier_folder_stays_on_it`, `home_with_both_folders_and_no_marker_stays_on_the_earlier_one`, `home_with_a_go_state_folder_and_no_earlier_folder_stays_on_the_earlier_name`, `home_link_as_the_earlier_folder_counts_as_present` 는 REQ-16 이 뒤집어야 해요. 옛 폴더가 없는 빈 HOME 과 표식 있는 HOME 은 이미 `.moai` 를 답해요(`home_empty_resolves_to_moai`, `home_with_a_marker_resolves_to_moai`). |
| 옛 경로도 읽어요 | 사용자 결정 6504 와 충돌해요: 카드 문구가 낡았고 이 절은 충족으로도 폐기로도 적지 않아요 | 6504 는 읽지 않는다고 해요. tip 에서 옛 폴더를 읽는 곳(`.moai-cli` 글자로 찾음): `src/home_install.rs` 의 `old_root`(줄 41, 713, 792; 이동기가 일부러 읽어요), `src/update_keys.rs:180`(두 폴더를 다 읽어요), `src/shim_check.rs:149`(스크립트의 기본 경로 `$HOME/.moai-cli/path/moai-cli`), `src/worktree_move.rs:207-210`(옛 `worktrees` 루트를 알아보고 그대로 둬요, 옮기지 않아요). 노트 6507 의 `key_vault.rs:817`(옛 `.env.glm`)은 tip 에서 그 폴더 이름의 글자를 더는 찾지 못했어요(읽은 것, RED 단계가 다시 세요). `src/hooks.rs:268` 은 거절 목록이라 남겨요(6507). |
| `PATH` 안내를 보이고 셸 파일은 건드리지 않아요 | `home-archive-plan` 에서만 충족 | `tests/home_state_retire_cli.rs` 의 `path_guidance_lists_the_entries_that_name_the_earlier_folder_and_touches_no_shell_file`(AC-3). `moai update` 길에는 아직 증거가 없어요(그 길이 아직 이 단계를 부르지 않아요: `src/update.rs` 에 `home_state_retire`·`home-archive` 가 없어요). |

그 밖에 읽은 것: `moai update` 는 보관 단계를 부르지 않고(위), 조각 1 의 걸림돌이던 C-381 은 done 이에요. 옛 폴더 글자를 쓰는 시험은 `tests/fixtures/state_folder_literals/allow.tsv` 에 185개 파일, 1,658번이에요(프로젝트 쪽 `.moai-cli` 와 일부러 옛 배치로 짓는 픽스처가 섞인 수라서 HOME 상태 픽스처만의 수는 아니에요; 가르는 일은 RED 단계가 해요). 노트 7377 은 리졸버만 바꿨을 때 `check affected` 에서 28개, 전체에서 약 200개가 빨개졌다고 적고, 노트 6507 은 HOME 픽스처 파일을 78개로 적어요(둘 다 11-22/23 의 값이고 다시 재지 않았어요).

## Interview

- Q1: 무엇이 필요한가요? → A: 카드의 둘째 조각(리더 지시, 2026-11-27): HOME 리졸버가 `~/.moai` 만 답하고, 옛 폴더를 읽는 곳을 없애고, `moai update` 가 옛 폴더 보관 단계를 미리보기와 확인으로 보이고, 옛 폴더를 HOME 상태로 짓는 픽스처가 `~/.moai` 로 옮겨 가요. 사용자는 이 조각을 이번 릴리즈 전에 하기로 골랐어요(원장 노트 10871).
- Q2: 개정 6 을 승인할까요? → A: 사용자가 직접 골랐어요(2026-11-27, 리더 세션의 질문 도구, 원장 노트 10910): "승인, 릴리즈 전에 함 (Recommended)". 질문에 적은 것은 ① 어떤 HOME 에서도 `~/.moai` 만 쓰고 `~/.moai-cli` 는 읽지도 만들지도 않음(결정 6504 그대로), ② `moai update` 가 옛 폴더가 있으면 보관 미리보기를 보이고 확인 뒤에만 옮김(지우지 않음, 새 빌드 설치 뒤에만), ③ 옛 볼트의 키는 옮기지 않고 `moai key-set glm --prompt` 안내, ④ 테스트 픽스처 파일 약 185개 이동이에요. 다른 선택지는 ①③만 이번에 하는 것, 전부 릴리즈 뒤로 미루는 것이었어요.
- Q3: D-7 과 D-8 을 어떻게 고를까요? → A: 사용자가 직접 골랐어요(같은 노트 10910): 둘 다 초안의 기본값 (a). D-7 은 `~/.moai` 를 쓰되 Go 세대·mixed·interrupted·refuse 판정 HOME 에 쓰는 것을 막는 기존 거절은 그대로 두고, D-8 은 보관하지 않은 옛 폴더를 알아보지도 않아요. 사용자는 문서와 릴리즈 노트로 보관 명령을 알게 돼요.
- Q4: D-9 와 D-10(`moai update` 에 보관 층을 이 조각에 넣고 새 빌드 설치 뒤에만 보관)은요? → A: Q2 의 ② 로 함께 승인됐어요(노트 10910). `src/update.rs`·`src/bin_names.rs`·`src/install.rs` 를 쥔 카드가 랜딩된 뒤에 그 층을 만들어요.
- Q5: 카드 기준 2 의 "old paths are still read" 절은 어떻게 읽나요? → A: 결정 6504 와 이 승인에 따라 "옛 폴더는 읽지 않는다(REQ-18)"로 읽어요(노트 10910, D-14 의 요청에 대한 리더의 답). 기준 2 는 "모든 명령이 `~/.moai` 로 풀리고, `~/.moai-cli` 는 읽지도 만들지도 않으며, `PATH` 안내를 보이고 셸 파일은 건드리지 않는다"예요.

## Non-goals

- `src/update.rs` 의 별칭 읽기 호출(`earlier_ids_of`, `committed_aliases`)과 영수증 이름 짓기: `src/update.rs`·`src/bin_names.rs`·`src/install.rs` 는 C-604 가 쥐고 있어서 REQ-18 의 목록에 넣지 않고, 그 카드가 착지한 뒤의 일로 D-10 에 적어요.
- 보관 폴더를 지우는 일, 셸 파일(`.zshrc` 등) 수정, 설치 스크립트 수정, 볼트 내용 읽기·복사.
- 프로젝트 쪽 `.moai-cli`(리졸버 `state_root`, `clone_root`)는 그대로예요.
- 실제 HOME: 모든 테스트와 위험 경로 실행은 임시 HOME 이에요.

## Requirements

- REQ-1: The preview shall list each top-level entry of `<home>/.moai-cli` with its kind and mode read by `lstat` alone, opening no file and following no link · failure: none — a read changes nothing
- REQ-2: When `<home>/.moai-cli` is a real folder and nothing blocks, the preview shall plan one move of the whole folder to `<home>/.moai/archive/moai-cli-<stamp>/` and give a `plan_digest` and a `content_digest` · failure: none — a preview writes nothing
- REQ-3: IF `<home>/.moai-cli` is absent, THEN the preview shall report the action `none`
- REQ-4: IF `<home>/.moai-cli` is a link or not a folder, or `<home>/.moai` or `<home>/.moai/archive` exists and is not a folder, or the archive name is taken, or the two paths are on different file systems, THEN the preview shall report the action `blocked` with one named reason each · failure: refused — the apply writes nothing
- REQ-5: IF a process uses a path under `<home>/.moai-cli`, or the running binary lies inside it, or the process table cannot be read, THEN the preview shall report the action `blocked` · failure: refused — the apply writes nothing
- REQ-6: The preview shall list the `PATH` entries of the calling process that name `<home>/.moai-cli` and print the guidance to run `moai update` and use the folder it names, without reading or writing any shell file · failure: none — guidance text only
- REQ-7: When the apply is given a permission reference and the `content_digest` or `plan_digest` of a preview recomputed at that moment, it shall write the manifest whole under a temporary name (removing what stands there without following a link) and put it at the manifest name by one step, write the move journal, then rename `<home>/.moai-cli` to the archive name once, so no file outside `<home>/.moai/archive` is written and a crash leaves no empty manifest
- REQ-8: The apply shall leave no `<home>/.moai-cli`, an archive folder that holds the same entries with the same modes and bytes as before (the vault folder at 0700 and its files at 0600 included) and every Go-owned name of `<home>/.moai` as it was · failure: partial — the journal lets the revert or a rerun finish
- REQ-10: When the revert is given a permission reference, it shall rename the archive folder back only when it is still the recorded entry and `<home>/.moai-cli` is free, and delete nothing
- REQ-14 (REQ-7): IF the digest differs, the reference is missing, empty or a placeholder, or the action is not `retire`, THEN the apply shall write nothing
- REQ-15 (REQ-10): IF the reference is empty or a placeholder, the archive entry was replaced or `<home>/.moai-cli` exists again, THEN the revert shall leave the archive entry where it is
- REQ-11: The apply and the revert shall be safe to run again after a crash at any step, the one between the manifest and the journal included: a rerun with the same clock finishes the move, and a finished journal is left unchanged · failure: `needs_review` — a rename whose result cannot be proven is not repeated

조각 2 의 요구예요(개정 6, 초안). 번호 12 와 13 은 쓰지 않았어요(옛 개정에서 비었어요).

- REQ-16: The HOME resolvers `home_root::dir` and `home_root::path` shall answer `<home>/.moai` for every HOME — an empty one, one with only `<home>/.moai-cli`, one with both folders, one whose earlier folder is a link, one with a Go-generation `<home>/.moai`, one with a schema-1 and one with a schema-2 marker — making no file-system call on `<home>/.moai-cli`; what a writer does under a Go, mixed, interrupted or refused `<home>/.moai` is D-7 · failure: none — a resolver writes nothing
- REQ-17: IF `<home>/.moai-cli` is absent or archived, THEN a command that writes HOME state shall create no `<home>/.moai-cli` and no folder of that name · failure: none — a command that cannot write under `<home>/.moai` stops with its own refusal, never falling back to the earlier name
- REQ-18: Every command shall open, list or follow no path under `<home>/.moai-cli`, the key import of `src/update_keys.rs`, the mover of `src/home_install.rs`, the script of `src/shim_check.rs` and the worktree plan of `src/worktree_move.rs` included; the refusal list of `src/hooks.rs` keeps the folder name · failure: none — a removed read changes only what is no longer carried over (the vault is re-entered, REQ-21)
- REQ-19: WHEN `moai update` runs on a HOME whose `<home>/.moai-cli` is a real folder, it shall show the archive preview of REQ-2 with the `PATH` guidance of REQ-6 and the notice of REQ-21 · failure: none — a preview writes nothing
- REQ-20 (REQ-23): IF the archive preview is blocked, the token differs, the permission reference is missing, empty or a placeholder, or the install of the new build did not succeed, THEN `moai update` shall archive nothing and name the reason, leaving the update's own result as it would be without this step
- REQ-21: The preview of `moai update` and of `home-archive-plan` shall say that the keys held in the earlier vault are not carried over and name `moai key-set glm --prompt`, without opening the vault or any file of the earlier folder · failure: none — text only
- REQ-22: A test fixture that builds `<home>/.moai-cli` as the HOME's state shall build `<home>/.moai` through the resolver instead, in the same branch as REQ-16; a fixture that exists to prove the archive, a blocked case or the earlier layout stays, and its count in `tests/fixtures/state_folder_literals/allow.tsv` is not raised · failure: none — the scan table test and the whole Rust suite catch a missed fixture
- REQ-23: WHEN `moai update` is given the confirm token of its archive layer (a layer beside `--confirm-home`, `--confirm-cleanup` and `--confirm-switch`) and a permission reference, it shall archive the folder as REQ-7 says, after the new build is installed under `<home>/.moai/versions` · failure: REQ-20 — the refusals of REQ-14 and REQ-20 keep every file where it is

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): in a temporary HOME with `<home>/.moai-cli` (vault, versions, path, receipts, a file and a link inside) and a Go `<home>/.moai`, the preview lists every top-level entry with kind and mode, plans one move, names the archive folder and writes nothing (a before and after snapshot of the HOME is equal); a HOME without the folder reports `none` · verify: `cargo nextest run --test home_state_retire_cli -E 'test(the_preview_)'`
- AC-2 (REQ-4, REQ-5): each blocked case — a link, a plain file, a link as `<home>/.moai`, a file as `archive`, a taken name, a held-open file (a child holding a file under the folder), a running binary inside the folder, an unreadable process table — reports `blocked` with its reason and the apply refuses with the HOME unchanged · verify: `cargo nextest run --test home_state_retire_cli -E 'test(blocked_)'`
- AC-3 (REQ-6): a `PATH` that names `<home>/.moai-cli/path` is listed in the preview with the guidance text, and a `.zshrc` in the temporary HOME is byte-identical afterward · verify: `cargo nextest run --test home_state_retire_cli -E 'test(path_guidance_)'`
- AC-4 (REQ-7, REQ-8, REQ-14): with a valid reference and token the apply leaves no `<home>/.moai-cli`; the archive folder holds a byte-identical tree with identical modes (vault 0700, its files 0600), a file under the Go `<home>/.moai` names is byte-identical, a stale or altered token and a missing reference write nothing · verify: `cargo nextest run --test home_state_retire_cli -E 'test(the_apply_)'`
- AC-5 (REQ-10, REQ-15): the revert restores the folder with the same tree hash and modes; it refuses (and `revert_partial`) when `<home>/.moai-cli` was recreated or the archive entry was replaced; a second revert changes nothing · verify: `cargo nextest run --test home_state_retire_cli -E 'test(the_revert_)'`
- AC-6 (REQ-11): a crash injected after the journal, after marking the move, after the rename and before the commit leaves a journal that a rerun finishes and that the revert undoes · verify: `cargo nextest run --test home_state_retire_cli -E 'test(a_crash_)'`
- AC-8 (REQ-1, REQ-2, REQ-7, REQ-10): the new files pass the repository scans and the help text of the three commands exists in both languages · verify: `cargo nextest run --test help_layout --test state_folder_literal_scan`
- AC-9 (REQ-7, REQ-8): the dangerous path runs once with a binary built from the head in a throwaway HOME (preview, apply, a held-open child, revert), table in the READY note · verify: `moai home-archive-plan --home <temp>` with the built binary
- AC-10 (REQ-1, REQ-2, REQ-4, REQ-5, REQ-11, REQ-15): a folder of 500 entries is planned and moved, a folder of 501 is `blocked` with `not_fully_listed` and the first 500 listed; a program that holds a file under the folder open (its working folder elsewhere) blocks with `in_use:file_open`; the revert with an empty or placeholder reference moves nothing; a crash between the manifest and the journal is finished by a rerun of the same clock, and a manifest that is not this step's keeps the clock `stamp_taken` · verify: `cargo nextest run --test home_state_retire_cli -E 'test(blocked_at_501) | test(blocked_while_a_program_holds) | test(blocked_when_a_manifest) | test(the_revert_refuses_an_empty) | test(a_crash_between)'`
- AC-11 (REQ-7, REQ-11): a link planted at the temporary manifest name after a crash is removed and never followed (the file it points at, outside HOME, keeps its bytes and mode); a crash after the temporary file is whole leaves no file at the manifest name, a leftover temporary name does not block the clock, and the rerun finishes with a manifest that parses · verify: `cargo nextest run --test home_state_retire_cli -E 'test(a_link_planted_at_the_temporary_manifest_name) | test(the_first_manifest_is_written_whole)'`

### 조각 2 의 기준(개정 6, 초안)

기준의 이름과 검증 명령은 RED 단계가 테스트를 쓰면서 확정해요. 아래 필터는 그 테스트가 달고 나올 이름이고, 이 초안 시점에는 아직 없는 테스트도 있어요(`not_run`).

- AC-12 (REQ-16, REQ-17): 임시 HOME 에서 `home_root::dir`·`path` 가 빈 HOME, 옛 폴더만 있는 HOME, 둘 다 있는 HOME, 옛 폴더가 링크인 HOME, Go 세대 `<home>/.moai` HOME, schema-1·schema-2 표식 HOME, 읽을 수 없는 옛 폴더 HOME 모두에서 `.moai` 를 답해요. Intent 표의 네 테스트가 `.moai` 를 단언하도록 뒤집혀요. 빈 임시 HOME 에서 `install-inspect` 와 `key-set` 은 `<home>/.moai-cli` 를 만들지 않아요 · verify: `cargo nextest run --locked --offline --test path_root_default -E 'test(home_)'`
- AC-13 (REQ-18): 옛 폴더에 볼트 항목·키 파일·`worktrees`·`path` 를 지어 둔 임시 HOME 에서 `update_keys` 의 계획, 이동기 명령, `shim_check` 가 만든 스크립트, `worktree_move` 의 계획이 그 폴더의 어떤 항목도 읽지 않고 행에 올리지 않아요. 소스의 옛 폴더 글자 수가 표(`allow.tsv` 와 스캔)에서 줄어요 · verify: `cargo nextest run --locked --offline --test state_folder_literal_scan` 와 새 테스트 `test(never_reads_the_earlier_folder_)`
- AC-14 (REQ-19, REQ-20, REQ-21, REQ-23): 임시 HOME 에 옛 폴더가 있을 때 `moai update` 가 보관 미리보기·`PATH` 안내·볼트 안내를 보이고, 확인 토큰과 참조가 맞을 때만 적용해요. 새 빌드 설치가 먼저 끝난 뒤에만 적용하고, 막힘·낡은 토큰·참조 없음·설치 실패에서는 아무것도 보관하지 않고 업데이트 결과가 그대로예요. 볼트 안내는 `moai key-set glm --prompt` 를 이름으로 대요 · verify: `cargo nextest run --locked --offline --test update_home_archive_cli`(새 테스트 파일)
- AC-15 (REQ-22): HOME 상태를 옛 폴더로 짓던 픽스처가 `<home>/.moai` 를 짓고, 옛 배치를 일부러 짓는 픽스처의 수는 `allow.tsv` 에서 늘지 않아요. 전체 Rust 테스트가 초록일 때만 READY 예요(리더 결정 노트 7377) · verify: `moai check affected <base>..<head>` 와 리더의 전체 `cargo nextest run --locked --offline`
- AC-16 (REQ-16..REQ-21): 위험한 길 — 머리에서 빌드한 바이너리로 던져 버릴 HOME 에서 `moai update`(미리보기, 파일을 연 자식 프로세스가 막는 경우, 적용, `home-archive-revert`, 두 번째 되돌리기), 표는 READY 노트에 · verify: 빌드한 바이너리를 `HOME=<temp>` 로 돌려 `moai update` 와 `moai home-archive-revert --home <temp>`(`moai update` 는 `--home` 옵션이 없고 HOME 을 환경에서 읽어요)
- AC-17 (REQ-16..REQ-22): 이웃 — 바뀐 파일이 저장소 스캔·도움말·소스 목록 시험을 통과해요 · verify: `cargo nextest run --locked --offline --test help_layout --test state_folder_literal_scan --test source_manifest_facts --test next_flow_skill_scan` 와 `moai spec check SPEC-20261123-home-state-retire`

## Scope

- write: `.moai/specs/SPEC-20261123-home-state-retire/spec.md`
- write: `src/home_state_retire.rs`, `src/ops/home_archive_plan.rs`, `src/ops/home_archive_apply.rs`, `src/ops/home_archive_revert.rs`, `src/help.rs`, `src/lib.rs`
- write: `src/home_root.rs`, `src/state_root.rs`, `src/home_install.rs`, `src/update_keys.rs`, `src/shim_check.rs`, `src/worktree_move.rs`
- write: `src/update.rs`
- write: `tests/home_state_retire_cli.rs`, `tests/path_root_default.rs`, `tests/update_home_archive_cli.rs`, `tests/state_folder_literal_scan.rs`
- write: `docs/design-review/appendix/operations/home_archive_plan.md`, `docs/design-review/appendix/operations/home_archive_apply.md`, `docs/design-review/appendix/operations/home_archive_revert.md`, `tests/fixtures/help/all.txt`, `tests/fixtures/state_folder_literals/allow.tsv`
- read-only: `src/bin_names.rs`, `src/install.rs`, `src/hooks.rs`, `src/recovery.rs`, `src/host_home.rs`, `src/home_retire.rs`, `src/move_journal.rs`, `src/home_state.rs`, `src/home_layout.rs`
- forbidden: the real HOME and anything under `<home>/.moai-cli`, shell profile files, the Go repository, a card number in a file name, SPEC id, branch or commit

쓰기 목록의 설명(목록 안에 두면 `card take` 가 항목을 경로로 읽지 못해 거절해요; 2026-11-27 의 거절 글):

- `src/lib.rs` 는 `pub mod` 한 줄이에요. `src/help.rs` 는 세 명령의 도움말(조각 1)과 `moai update` 의 새 층 한 줄이에요. `src/home_root.rs` 는 리졸버(REQ-16, REQ-17)와 표의 보관 모듈 행이에요. `src/state_root.rs` 는 `Unknown::OnlyRustNames` 도우미 삭제와 리졸버가 더는 부르지 않는 `resolves_to_moai` 의 HOME 쪽 호출 정리예요.
- `src/update.rs` 는 `moai update` 에 보관 층을 거는 곳이고 C-604 가 쥐고 있어요. 그 카드가 착지하기 전에는 쓰지 않아요(공유 파일이면 `card line-lease`, 아니면 C-604 착지 뒤에 이 카드의 범위로).
- HOME 상태를 옛 폴더로 짓는 픽스처 파일(REQ-22)은 위 목록에 없어요. 그 목록은 RED 단계가 `tests/fixtures/state_folder_literals/allow.tsv` 에서 HOME 쪽을 가려서 만들고, 쓰기 전에 `card scope` 로 더해요. 다른 카드가 쥔 파일은 그 카드가 놓은 창에서만 건드려요(Risks).
- `tests/update_home_archive_cli.rs` 는 새 파일이에요. `tests/fixtures/help/all.txt` 는 `all-60.txt`·`all-80.txt`·`all-dumb.txt` 와 함께 도움말 골든이에요(공유 파일이면 `card line-lease`).

## Plan

1. RED: `tests/home_state_retire_cli.rs`, run on the tip so it fails for the missing command; the repair round adds the cases of AC-10 first (the crash window fails before the fix).
2. GREEN part 1: `src/home_state_retire.rs` (plan, apply, revert on `move_journal` with kind `state-retire`, token, in-use and running-binary checks) and the three op files. `<home>/.moai/archive` gets a row in the HOME name table if the table test asks for it.
3. (조각 1 은 여기까지 랜딩 완료.) 조각 2 의 순서(개정 6, 초안; 승인을 받은 뒤에만 시작해요):
   1. 이 개정을 커밋하고 카드에 SPEC-READY 로 알려요. 승인 기록은 사용자 선택을 인용한 리더 노트로만 와요.
   2. RED: `tests/path_root_default.rs` 의 네 테스트를 `.moai` 단언으로 뒤집고, `never_reads_the_earlier_folder_*` 와 `tests/update_home_archive_cli.rs` 를 쓰고, `allow.tsv` 에서 HOME 상태 픽스처와 옛 배치 픽스처를 가려 픽스처 목록을 만들어요. 팁에서 실패하는 것을 봐요(`moai tdd red`).
   3. GREEN a: 리졸버(REQ-16, REQ-17), 읽기 지점 제거(REQ-18), 픽스처 이동(REQ-22)을 한 가지에서 해요. 전체 Rust 테스트가 초록일 때만 다음으로 가요(노트 7377).
   4. GREEN b: `moai update` 의 보관 층(REQ-19..REQ-21). `src/update.rs` 를 쥔 C-604 가 착지한 뒤에 해요.
   5. 위험한 길(AC-16)과 가드 뮤턴트(새 가드 테스트마다 하나), 같은 head 의 `check affected` 영수증, READY.
4. Dangerous path: build the binary in the worktree and run preview, apply with a held-open child, revert in a throwaway HOME.

## Risks

- A HOME whose running `moai` lives under `<home>/.moai-cli/versions` loses its launcher when archived. The preview blocks while the running binary is inside the folder and warns when `<home>/.moai` holds no version folder.
- The first head of this branch changed the resolver and turned about 200 fixture tests red (28 in `check affected`); the leader split the work (note 7377), so this slice leaves the resolver alone and the resolver change waits for the fixture move.
- A held-open file under the folder is judged by the process table once at the preview and again at the apply; a program that opens a file between the check and the rename is a race the rename itself does not see. The journal's own in-use check narrows it; the apply is a user-confirmed step.
- `<home>/.moai/archive` is new to a Go `<home>/.moai`; the name is not a Go name in the HOME table, and the apply writes nothing else there.

조각 2 의 위험(개정 6, 읽어서 안 것과 아직 안 잰 것을 가려요):

- 리졸버를 뒤집은 HOME 에 보관하지 않은 옛 폴더가 남아 있으면 그 폴더의 버전·런처·볼트·영수증이 모든 명령에게 보이지 않아요(REQ-16). 그때 명령이 무엇을 하는지는 D-8 이에요. 이 위험은 `moai update` 가 보관을 하기 전에 새 빌드를 받은 사용자에게 생겨요(읽은 것, 재현하지 못했어요).
- 보관 단계는 새 빌드가 `<home>/.moai/versions` 아래 먼저 깔린 뒤에만 돌아야 해요. 안 그러면 실행 중인 런처가 보관 폴더 안으로 사라져요(D-4 가 막지만 순서는 설치 경로가 정해요: `src/install.rs`, `src/bin_names.rs`, `src/update.rs`). 이 파일들을 C-604(설치의 기준 바이너리 이름 `moai`, active)가 쥐고 있어요.
- 볼트의 키는 보관된 폴더에 남아서 어떤 명령도 못 읽어요. 사용자는 `moai key-set glm --prompt` 로 다시 넣어야 해요(6504 의 선택). 이 사실을 미리보기가 말하지 않으면 키가 사라진 것으로 보여요(REQ-21).
- Go 세대 `<home>/.moai`(표식 없음) HOME 과 판정이 mixed·interrupted·refuse 인 HOME 에서 리졸버가 `.moai` 를 답하면 Rust 가 Go 폴더 쪽을 쓰게 돼요. 기존 테스트가 "Go's ~/.moai is never written" 를 고정하고 `backup_root` 가 그 판정들을 거절해요. 두 가지가 함께 성립하지 않아서 D-7 에서 골라요. 읽어서 안 것이고 실행으로 재현하지 않았어요.
- 픽스처 이동은 파일 185개 · 글자 1,658번에 닿아요(`allow.tsv` 읽음). 이 가운데 다른 카드가 쥔 파일이 있어요: C-299(`src/main.rs`, `tests/update_end_to_end_cli.rs`, `tests/project_update_*`), C-330(`tests/project_ci_*`), C-409(`src/home_state.rs`, `src/apply.rs`, `src/identity.rs`, `tests/home_env_readers.rs`), C-557(`src/hooks.rs`), C-575(`src/recovery.rs`, `tests/recovery_cli.rs`, `tests/update_backup_replace.rs`), C-604(`src/update.rs`, `src/bin_names.rs`, `src/install.rs`, `tests/install_cli.rs`). 지금 예약 범위를 읽은 값이고 시간이 지나면 달라져요. 6507 이 말한 "다른 레인이 그 파일을 쥐지 않는 창"이 필요해요. 창 없이 시작하면 한 파일을 두 카드가 써요.
- 전체 Rust 테스트가 초록이어야 착지할 수 있다는 규칙 때문에(노트 7377), 픽스처 이동이 하나라도 빠지면 이 조각은 READY 가 안 돼요. 첫 시도가 `check affected` 에서 28개, 전체에서 약 200개를 빨갛게 했어요.
- 이 기계의 실제 `~/.moai-cli` 와 `~/.moai` 는 읽지도 옮기지도 않아요(리더 노트 10871). 그래서 실제 HOME 에서의 동작은 모두 `not_run` 이고 임시 HOME 의 Rust 테스트와 위험한 길 실행만 증거예요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | Archive by one rename of the whole folder, not move-and-merge | User decision 6504 (never read `<home>/.moai-cli`) and leader answer 2026-11-23 | Replace the step with the mover by a new decision |
| D-2 | The step is its own command pair, not a `moai update` layer yet (superseded by D-9 in revision 6) | `src/update.rs` is held by another card; the hook-up is one line after it lands | Add the layer later |
| D-3 | The old criterion "old paths are still read" is dropped | User decision 6504 | none |
| D-4 | The move stops while a process uses the folder or the running binary is inside it | A launcher inside the archived folder would break the session that runs the step | none |
| D-5 | The manifest stays written before the journal; a manifest of this step, HOME and stamp with no journal is taken as the rerun's own and replaced by one rename | `move_journal::apply` publishes the journal and moves in one call, so the manifest cannot be written between the two; the audit found a rerun of the same clock refused after a stop in that window (repair of the audit of slice 1) | Make the window impossible by writing the manifest after the journal once `move_journal` offers a hook |
| D-6 | Every manifest, the first and the replacement, goes through one helper: remove what stands at `<manifest>.json.tmp` (`remove_file` takes a link away, never its target), write the whole file there with `create_new`, then publish by `hard_link` (first manifest, the name must be free) or `rename` (this step's own earlier manifest) | The delta audit found the replacement opening the temporary name with create and truncate, which follows a planted link (NB1), and the first manifest written in place, so a kill left an empty file in 3 of 10 runs (R-N1) | Write in place again (not advised: both findings return) |
| D-7 | 승인 때 골라요 — Go 세대·mixed·interrupted·refuse 판정의 `<home>/.moai` 를 가진 HOME: (a) 리졸버는 `.moai` 를 답하고 쓰는 쪽의 기존 거절(`backup_root` 가 그 판정을 거절)은 그대로 둬요 — 기본. (b) 그런 HOME 에서는 리졸버가 `.moai` 를 답하되 첫 쓰기 전에 `moai update` 의 기존 `--confirm-home` 층(Go 항목을 `~/.moai-go-retired/` 로 치움)을 먼저 하라고 거절해요. (c) 그런 HOME 은 옛 이름을 계속 답해요(6504 와 어긋나서 권하지 않아요) | 6504 는 리졸버가 `~/.moai` 만 답한다고 해요. 기존 테스트 `home_with_a_go_state_folder_and_no_earlier_folder_stays_on_the_earlier_name` 은 그 반대를 고정해서 어느 쪽이든 그 테스트는 바뀌어요. (a)는 Go 폴더에 쓰지 않는 안전 규칙을 쓰는 쪽에서 지키고, 읽기 쉬운 거절 글이 필요해요 | (a)→(b) 는 거절 글 한 곳, (c)로 되돌리면 6504 를 어겨요 |
| D-8 | 승인 때 골라요 — 보관하지 않은 옛 폴더가 남은 HOME 에서 다른 명령이 하는 일: (a) 옛 폴더를 건드리지도 알아보지도 않고 `.moai` 만 써요 — 기본(6504 그대로). (b) `moai update` 의 미리보기에서만 `lstat` 한 번으로 존재를 알아보고 보관 층을 안내해요(파일을 열거나 나열하지 않아요) | 6504 는 읽기를 막고, 존재 확인은 읽기가 아니에요. 이미 `home-archive-plan` 이 같은 `lstat` 을 해요 | (b)→(a) 안내 한 곳을 지워요 |
| D-9 | `moai update` 에 보관 층을 거는 것을 이 조각에 넣어요(`--confirm-<층>` 토큰은 기존 층들과 같은 꼴). 넣지 않는 대안은 독립 명령 둘만 두는 것 | 사용자 선택 노트 10871 의 설명이 "옛 폴더를 가진 기존 사용자가 첫 릴리즈에서 한 폴더로 정리돼요" 라서 업데이트 길이 없으면 그 사용자는 명령을 따로 알아야 해요. 조각 1 의 걸림돌이던 `src/update.rs` 의 C-381 은 done 이에요 | D-2 로 돌아가 층을 빼요 |
| D-10 | 보관 층은 새 빌드의 설치(`<home>/.moai/versions`)가 끝난 뒤에만 돌아요. 이동기 `home-install-*` 의 옛 폴더 읽기는 6507 대로 없애고, 별칭 읽기(`earlier_ids_of`, `committed_aliases`)와 `src/update.rs` 의 호출은 C-604 가 착지한 뒤에 정리해요 | 설치 전에 보관하면 실행 중인 런처가 사라져요(D-4). `src/update.rs`·`src/bin_names.rs`·`src/install.rs` 는 C-604 가 쥐고 있어요 | 별칭 읽기를 이 조각에서 지우려면 C-604 착지를 기다려요 |
| D-11 | 볼트는 옮기지 않아요. 키는 `moai key-set glm --prompt` 로 다시 넣고 미리보기가 그렇게 말해요(REQ-21). 보관은 아무것도 지우지 않으니 보관 폴더가 곧 백업이고, 그것을 지우는 일은 사용자가 따로 골라요 | 사용자 결정 6504 (3) | 없음(6504) |
| D-12 | 픽스처 이동은 리졸버 변경과 같은 가지에서 하고 전체 Rust 테스트가 초록일 때만 READY 예요. 옛 배치를 일부러 짓는 픽스처(보관 시험, 막힘 시험, 옛 배치 시험)는 남기고 그 글자 수는 `allow.tsv` 에서 늘리지 않아요 | 노트 7377 (리졸버만 바꾼 첫 head 는 착지하지 못했어요) | 없음(규칙) |
| D-13 | 뒤집을 기존 시험 넷은 `tests/path_root_default.rs` 의 `home_with_only_its_earlier_folder_stays_on_it`, `home_with_both_folders_and_no_marker_stays_on_the_earlier_one`, `home_with_a_go_state_folder_and_no_earlier_folder_stays_on_the_earlier_name`, `home_link_as_the_earlier_folder_counts_as_present` 예요(이름은 RED 단계가 다시 센다) | Intent 의 표 | 없음 |
| D-14 | 카드 C-199 의 기준 2 문구("old paths are still read")는 사용자 결정 6504 와 어긋나서, 레인이 좁히거나 충족으로 적지 않고 리더가 카드에서 고쳐 써 주기를 요청해요. 고쳐 쓴 문구가 오기 전에는 이 SPEC 의 Result 가 기준 2 를 절별로 적어요 | 지난 규칙: 예외 줄이 기준을 좁히지 않아요(C-565 FAIL) | 없음 |

## Result

Revision 3 cut the resolver change back out of this slice; revision 4 repairs the audit of that head (AC-10, decision D-5); revision 5 repairs the delta audit of revision 4 (AC-11, REQ-7, decision D-6). Checked on the head that carries this text, in this worktree, `cargo nextest` with `-j 4` in a heavy slot; the full unfiltered suite is the pull request's CI run.

- AC-1: met — `home_state_retire_cli` `the_preview_*` pass (listing by lstat, one move, `none`, writes nothing).
- AC-2: met — `blocked_*` pass (link, plain file, link as `.moai`, file as `archive`, taken name, held-open child, running binary inside, unreadable process table).
- AC-3: met — `path_guidance_*` pass; `.zshrc` stays byte-identical.
- AC-4: met — `the_apply_*` pass (no earlier folder left, same tree and modes, Go names untouched, stale token and missing reference write nothing).
- AC-5: met — `the_revert_*` pass (same tree and modes, `revert_partial` on a replaced entry or a recreated folder, second revert changes nothing).
- AC-6: met — `a_crash_*` pass (the four injected fault points of the journal and the one between the manifest and the journal).
- AC-8: met — `help_layout` goldens and `state_folder_literal_scan` pass; the help text exists for the three commands.
- AC-9: met — one run of the binary built from the head in a throwaway HOME (preview, a held-open child that blocks, refusals, apply, revert, second revert, link and absent cases); the table is in the READY note. The repair round ran it again for the stop between the manifest and the journal (preview of the same clock stays `retire` with the same digest, the rerun finishes, the tree equals the first, revert with a placeholder or empty reference moves nothing, revert restores vault 0700 and key 0600).
- AC-10: met — `blocked_at_501`, `blocked_while_a_program_holds`, `blocked_when_a_manifest`, `the_revert_refuses_an_empty` and `a_crash_between` pass; seven guard mutants (revert reference check removed, limit `>=`, one more listed entry, file-open ignored, every manifest taken as ours, own manifest still taken, orphan manifest not replaced) each fail their test.

- AC-11: met — `a_link_planted_at_the_temporary_manifest_name_is_replaced_and_never_followed` and `the_first_manifest_is_written_whole_under_a_temporary_name_and_published_by_one_step` pass; both failed before the fix (the planted link's target outside HOME was overwritten; the new fault point did not exist); two guard mutants (the removal of the temporary name dropped, the manifest written in place) each fail their tests. In a throwaway HOME with the built binary, the auditor's two probes ran again: a link at the temporary name leaves the outside file unchanged and the apply finishes, and ten `kill -9` runs left a manifest of 1058 bytes every time (zero bytes in 3 of 10 before) with the same-clock rerun `applied` each time.

Not in this slice: the HOME resolver change, the `state_root` helper removal, the mover's read points, `committed_aliases`/`earlier_ids_of`, the fixture move and the `moai update` hook-up.

### 개정 6(조각 2) — 초안, 2026-11-27

이 개정은 초안이고 코드는 한 줄도 쓰지 않았어요. REQ-16..REQ-22 와 AC-12..AC-17 은 새 요구이고 아직 만족되지 않았어요(`not_run`). 읽은 것은 Intent 의 "읽은 것(2026-11-27…)" 에 있고, 그 표가 카드 기준 2 의 세 절을 따로 적어요: 첫 절 충족 안 됨, 둘째 절은 6504 와 충돌해서 카드 문구를 고쳐 써야 하고(D-14), 셋째 절은 `home-archive-plan` 에서만 충족. 아래는 읽기만 했고 돌려 보지 않은 것이에요: `moai update` 의 보관 층, 리졸버 변경 뒤의 전체 Rust 테스트, 픽스처 가름(HOME 상태와 옛 배치), 이 기계의 실제 HOME. 승인은 받지 않았고(사용자 선택 노트 10871 은 진행 결정이에요), D-7, D-8 의 기본값은 승인 때 사용자가 골라요.
