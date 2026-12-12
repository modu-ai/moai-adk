---
id: SPEC-20261212-public-tree-tidy
title: "공개 트리 정리: 이전 상태 폴더·experiments 추적 해제, 개인 경로·다른 프로젝트 이름 교체"
status: approved
revision: 1
created: 2026-12-12
approval: {by: user, at: 2026-12-12, basis: "사용자 결정(C-1029 SPEC 승인, 2026-12-12 17:59 KST; 리더 USER-DECISION 노트 14774, 결정 로그 267행)", digest: "sha256:8ea61f48abce82ded4ccad1232786fec8a75fa9b4d27f991644660feaebd38c4"}
---

# 공개 트리 정리: 이전 상태 폴더·experiments 추적 해제, 개인 경로·다른 프로젝트 이름 교체

## Intent

공개 main 트리에는 이전 세대의 프로젝트 상태 폴더(`.moai-cli/`) 파일 5개와 스파이크 `experiments/` 9개 파일, 그리고 SPEC 세 곳의 개인 홈 경로와 다른 프로젝트 이름이 들어 있어요(사용자 결정 265, 2026-12-12). 이 폴더들은 제품 기능이 아니고, 이전 상태 폴더가 추적되면 `moai project-update-plan`이 남은 파일로 보고하면서 옮기지 못해요. 이 SPEC은 둘을 추적에서 빼고 `.gitignore`에 올리며, 그 파일을 실제로 읽는 테스트 두 곳을 `tests/fixtures/`로 옮기고, 개인 경로와 다른 프로젝트 이름을 일반 예시로 바꿔요.

## Docs

none: 사용자가 쓰는 명령, 도움말, 사이트 문서는 바뀌지 않아요. 바뀌는 것은 저장소의 추적 파일 목록과 테스트·SPEC 안의 예시 문구뿐이에요.

## Non-goals

- 로컬 작업 폴더 안의 파일은 지우지 않아요. 추적에서만 빼요. 기본 체크아웃의 `.moai-cli/`(install, state, nested worktrees)와 `experiments/` 정리는 하지 않아요.
- git 기록을 다시 쓰지 않아요. 이전 커밋에는 그 파일과 문구가 그대로 남아요. 이 SPEC은 팁 트리(다음 릴리스에 들어갈 트리)만 다뤄요.
- `CLAUDE.md`의 `experiments/` 문장, `src/`의 이전 상태 폴더 처리 코드(이전 프로젝트를 읽고 옮기는 코드), `.moai/project.yaml`은 바꾸지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The repository shall track no file under the earlier project state folder.
- REQ-2: The repository shall track no file under `experiments/`.
- REQ-3: The `.gitignore` shall list the earlier project state folder and `experiments/` as whole folders.
- REQ-4: When a file of either folder leaves the index, the file shall stay on disk in the working tree with the same bytes · failure: none — removing a path from the index only never rewrites the working tree.
- REQ-5: The test that builds this repository's profile sample shall read it from a file under `tests/fixtures/` with the bytes of the earlier profile file.
- REQ-6: The test that checks the legacy asset map shall read it from `tests/fixtures/legacy-asset-map.json`.
- REQ-7: The source manifest shall name that path with the sha256 it names today.
- REQ-8: No tracked text shall hold a personal home path or the name of another project.
- REQ-9: When a tracked file appears under either folder, or `.gitignore` loses one of the two lines, or a tracked text holds a personal home path or another project's name, a test shall fail naming the file · failure: none — the test only reads the index and the tracked files.

## Acceptance

- AC-1 (REQ-1, REQ-2): `git ls-files` lists nothing under the earlier state folder or `experiments/` · verify: `cargo test --locked --offline --test public_tree_rules the_two_folders_are_not_tracked`
- AC-2 (REQ-3): both folders are ignored whole · verify: `cargo test --locked --offline --test public_tree_rules the_two_folders_are_ignored_whole`
- AC-3 (REQ-4): the files of both folders are still on disk in the worktree after the change · verify: `ls .moai-cli/project.yaml .moai-cli/manifests/legacy-asset-map.json experiments/rc-cli/Cargo.toml`
- AC-4 (REQ-5): the profile test passes on the fixture copy and no test reads a file of the earlier state folder of this repository · verify: `cargo test --locked --offline --test green_test_lock this_repository_uses_only_its_own_languages`
- AC-5 (REQ-6, REQ-7): the legacy asset map check passes on the moved file with an unchanged sha256 · verify: `cargo test --locked --offline --test product_cli source_manifest_covers_every_package_file`
- AC-6 (REQ-8): `git grep` over the tracked tree finds no personal home path and no other project's name · verify: `cargo test --locked --offline --test public_tree_rules no_tracked_text_holds_a_personal_path_or_another_project_name`
- AC-7 (REQ-9): the test of AC-1, AC-2 and AC-6 fails on a tracked file under either folder, on a `.gitignore` without one of the lines and on a text with a personal path, and passes on the repository · verify: `cargo test --locked --offline --test public_tree_rules`

## Scope

- write: `.gitignore`, `.moai-cli` (index only), `experiments` (index only), `.moai/specs/SPEC-20261212-public-tree-tidy/spec.md`, `.moai/specs/SPEC-20261201-worktree-remove-confirm/spec.md`, `.moai/specs/SPEC-20261209-lane-name-resume/spec.md`, `.moai/specs/SPEC-20261125-session-names-project-prefix/spec.md`, `.moai/specs/SPEC-20261130-forbidden-path-gaps/spec.md`, `.moai/specs/SPEC-20261130-forbidden-path-hook/spec.md`, `.moai/specs/SPEC-20261203-preflight-project-setup/spec.md`, `.moai/specs/SPEC-20261210-launcher-name-ownership/spec.md`, `.moai/specs/SPEC-20261212-lane-resume-new-name/spec.md` (the name in capitals and the repository name of that project, found after the leader's answer 1), `tests/spec_cli.rs` (one comment line), `tests/green_test_lock.rs`, `tests/product_cli.rs` (no change needed: it reads the path from the source manifest), `tests/profile_apply_engine.rs`, `tests/gitignore_block_cli.rs` and `tests/skill_references_scan.rs` (found by the clean-checkout receipt: each assumed the earlier state folder was tracked), `tests/repo_scans_table.rs` (canary and exemption lists that named the untracked files), `tests/public_tree_rules.rs`, `tests/fixtures/this-repository-profile.json`, `tests/fixtures/legacy-asset-map.json`, `skills/moai/references/source-manifest.json`
- write (shared files, each only through a line lease): `tools/repo_scans.json`, `tests/areas.toml` (only if the area table needs the new test file)
- read-only: `src/state_root.rs`, `src/check_affected.rs`, `tools/local_check.sh`, `CLAUDE.md`, `.moai/project.yaml`
- forbidden: deleting or overwriting any local file of the two folders; weakening any gate or check (the legacy asset map check keeps its sha256 and row-count assertions); rewriting git history

## Plan

1. Write `tests/public_tree_rules.rs` first with the three tests of AC-1, AC-2 and AC-6 and see them fail on the current tree (RED).
2. Copy the profile file and the legacy asset map to `tests/fixtures/`, point `tests/green_test_lock.rs`, `tests/product_cli.rs` and `skills/moai/references/source-manifest.json` at the copies, and run those tests green before anything leaves the index.
3. Replace the personal home paths and the other project's name in the three SPEC texts with general examples, and compare the approval digest of each before and after.
4. `git rm -r --cached` the two folders, replace the earlier per-file ignore lines of the state folder with one whole-folder line, add the `experiments/` line.
5. Update the scan entries that name the earlier paths (through a line lease), register the new test, run `cargo fmt --all`.
6. Take the READY check result in a fresh detached worktree, where neither folder exists on disk.

## Risks

- A checkout that holds these files tracked removes them from its working tree when it moves to the commit that drops them from the index. The primary checkout holds `NeXT` and keeps the user's local copies of the two folders, so before the leader moves it onto the landed tip it copies the 14 tracked files aside (the untracked rest of the state folder is not touched by git). Without that, the local `rc-cli` spike and the earlier profile vanish from the primary checkout.
- A clean clone has neither folder, so a test that still reads one fails only there. The READY check result is taken in a fresh detached worktree for that reason.
- The three SPEC texts are approved; their text changes only in examples. If their approval digest changes, the SPEC check reports it and the Result names it.

## Interview

- none: 사용자 결정 265(2026-12-12)의 세 항목(이전 상태 폴더 추적 해제와 `.gitignore`, `experiments/` 빼기, SPEC 속 개인 경로와 다른 프로젝트 이름 교체)과 "코드가 이 저장소의 이전 상태 폴더에 기대는지 확인하고 로컬 파일은 지우지 않는다"를 그대로 따라요. 읽는 곳을 옮길 자리(D-1, D-2)만 이 SPEC이 정했어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The legacy asset map moves to `tests/fixtures/legacy-asset-map.json`, not to `.moai/` | the card text says to move a reader to `.moai/`, but `.gitignore` ignores `.moai/` except `specs/`, `project.yaml` and `evals/`, so a file there would not be tracked and the `product_cli` check would fail on a clean clone; `tests/fixtures/` is tracked and is where this repository keeps data its tests read | move the file back and restore the path in the source manifest |
| D-2 | The profile sample of `tests/green_test_lock.rs` is a frozen copy under `tests/fixtures/`, not `.moai/project.yaml` | the test asserts the languages python and rust; the current `.moai/project.yaml` detects javascript, typescript and sqlite too, so reading it would change what the test asserts | point the `include_str!` back |
| D-3 | `generation.json`, `github-forms.sha256` and `profile-baseline.json` of the earlier state folder leave the index with no copy | nothing in `src/`, `tests/`, `tools/`, `.github/` or `skills/` reads them from this repository; every other mention is a temporary fixture project the tests build | `git add -f` the file again |
| D-4 | `CLAUDE.md` line about `experiments/`, the `:!experiments/*` format filters and the manifest entry of `.moai/project.yaml` stay as they are | they describe the local folder and a profile detection of an earlier run; none reads the tracked files, and `CLAUDE.md` changes only through a card whose scope names it | none needed |
| D-5 | The three approved SPECs change in example text only | the user ordered the replacement (decision 265); the commands and results those lines quote keep their meaning | restore the lines |

## Result

- 구현: `.moai-cli/`(5개)와 `experiments/`(9개)를 `git rm -r --cached`로 인덱스에서 뺐고 로컬 파일은 그대로 남아 있어요(`ls`로 확인). `.gitignore`는 파일별 줄을 `/.moai-cli/` 한 줄로 바꾸고 `/experiments/`를 더했어요.
- 읽는 곳: 프로필 샘플(`tests/green_test_lock.rs`)은 `tests/fixtures/this-repository-profile.json`을, 레거시 자산 맵은 `tests/fixtures/legacy-asset-map.json`(sha256 `93dcdca13b5d…`, 원본과 `cmp` 일치)을 읽어요. `skills/moai/references/source-manifest.json`의 `asset_map.path`를 새 경로로 바꿨고 `tests/product_cli.rs`는 그 경로를 매니페스트에서 읽으니 고칠 곳이 없었어요. 나머지 세 매니페스트를 읽는 코드는 없어서 복사 없이 인덱스에서만 빠졌어요(D-3).
- 교체: SPEC 세 곳의 개인 홈 경로와 다른 프로젝트 이름을 일반 예시로 바꿨어요. 승인 digest 비교: worktree-remove-confirm과 lane-name-resume은 그대로, session-names-project-prefix는 `c9a1bdc1…`에서 `0a86f316…`로 바뀌었어요(예시 문장만 바뀌었고, 그 SPEC의 승인 줄 digest `b757e1e5…`는 이 변경 전에도 이미 계산값과 달랐어요).
- 범위 확장(리더 답 1, 재승인 없음): REQ-8은 대소문자·개수를 가리지 않아서, 처음의 소문자 검색이 놓친 대문자 이름 13곳과 그 프로젝트의 저장소 이름 6곳(SPEC 6개와 `tests/spec_cli.rs` 주석 한 줄)도 일반 예시(`other-project`, `other-repo`)로 바꿨어요. 규칙 테스트도 대소문자를 가리지 않고 두 이름을 모두 찾아요. 바뀐 SPEC은 예시 문장만 달라졌고 승인 digest는 새로 계산돼요.
- 테스트: `tests/public_tree_rules.rs` 6개(규칙 3 + 나쁜 입력 3). 구현 전 3개 규칙이 실패했고(RED) 구현 뒤 모두 통과해요. `tools/repo_scans.json`에 `public-tree-rules` 항목을 더하고 `tests/repo_scans_table.rs`의 카나리와 면제 목록을 맞췄어요.
- 깨끗한 체크아웃 수신증이 잡은 것: 첫 카드 체크(새 detached 워크트리, 두 폴더가 디스크에 없음)에서 세 테스트(`profile_apply_engine`, `gitignore_block_cli`, `skill_references_scan`)가 이전 상태 폴더가 추적된다는 가정으로 실패했어요. 폴더 전체 무시와 옮긴 자산 맵 픽스처에 맞게 고쳤어요(범위에 더함). 이 가정을 가진 테스트가 더 있는지는 느린 묶음까지 도는 두 번째 체크가 보여 줘요.
- 남은 일: 새 detached 워크트리에서 카드 체크(READY 수신증)를 받아요. Windows·Linux 결과는 이 맥 fixtures로 주장하지 않아요.
