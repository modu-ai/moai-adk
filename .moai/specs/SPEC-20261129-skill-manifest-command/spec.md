---
id: SPEC-20261129-skill-manifest-command
title: "The skill source manifest is checked and rewritten by a moai command"
status: draft
revision: 1
created: 2026-11-29
---

# The skill source manifest is checked and rewritten by a moai command

## Intent

`skills/moai/references/source-manifest.json` 을 확인하고 다시 쓰는 일은 지금 `tools/source_manifest.py` 만 해요. 그 도구가 지키던 것(충돌 난 매니페스트의 three-way 합치기, 사람이 골라야 하는 경우의 거절, 링크·FIFO 거절, 정렬 순서)은 Python 테스트에만 있어요. 같은 일을 `moai skill-manifest check|write` 로 옮기고, 보호를 Rust 테스트로 옮겨요. 도구와 Python 테스트를 지우고 호출처를 바꾸는 일은 다음 조각이에요(tier 2).

같은 조각에서 웹 페이지 규칙의 조건절을 고정하는 assert 한 줄을 더해요. 지금은 `audit.md` 에서 그 절이 빠져도 `the_two_web_pages_copies_say_the_same` 이 통과할 수 있어요.

## Non-goals

- `tools/source_manifest.py`, 그 Python 테스트, `tools/self_check.sh`, `tools/repo_scans.json`, `tools/review_checklist.json`, `.github/**` 를 바꾸지 않아요.
- `tools/build_folder.py` 는 다루지 않아요. 리더 결정(2026-11-29): 옮기지 않고 다음 조각에서 지워요. `env` 의 일은 `moai lane-env` 가 하고, `clean`·`seed`·`remove` 는 더 쓰지 않는 `~/.moai/build/` 용이에요.
- 머지 드라이버(`moai manifest-merge-driver`)의 동작과 `moai check fix` 의 동작을 바꾸지 않아요.
- 새 manifest 항목의 `origin` 을 만들어 주지 않아요.

## Requirements

- REQ-1: The `skill-manifest check` command shall answer `PASS` only when the manifest is the text `skill-manifest write` would produce, and otherwise answer `FAIL` with the changed and dropped entries and exit 1, writing nothing.
- REQ-2: The `skill-manifest write` command shall recompute every sha256 from the file on disk, keep `files` in sorted key order and every other key in place, drop the entry of a file that is gone, replace the manifest in one rename that keeps its mode, and write only when the text changes.
- REQ-3: The `skill-manifest` commands shall render the same bytes for the same entries whatever their order, also when the input is their own output.
- REQ-4: While the manifest is unmerged in the git index or holds conflict markers, the `skill-manifest` commands shall join the two sides three-way against the common version when it is known, keeping the entries either side has.
- REQ-5: If a person has to choose (an `origin` or top-level value that differs between the sides, a skill file with conflict markers, a file with no entry, a key written twice, an unclosed conflict block), then the `skill-manifest` commands shall write nothing and answer an error that names the case.
- REQ-6: If a folder from the repository root to the manifest or anything in the package is a link, or a package file is not a regular file, then the `skill-manifest` commands shall write nothing, read nothing through it and answer an error that names it.
- REQ-7: The Rust test of the web pages rules shall fail when the web pages section of the audit workflow does not begin with its condition clause.

## Acceptance

- AC-1 (REQ-1): 맞는 매니페스트는 `PASS`·종료 0, 낡은 sha256·사라진 파일·정렬이 틀린 매니페스트는 `FAIL`·종료 1 이고 바이트가 그대로예요.
  verify: `cargo nextest run --locked --offline --test skill_manifest_cli -E 'test(/^check_/)'`
- AC-2 (REQ-2): `write` 가 sha256·정렬·삭제된 항목을 고치고, 파일 모드를 지키며, 두 번째 실행은 쓰지 않아요.
  verify: `cargo nextest run --locked --offline --test skill_manifest_cli -E 'test(/^write_/)'`
- AC-3 (REQ-3): 순서를 섞은 1000개 입력이 같은 바이트를 내고 다시 렌더링해도 같아요.
  verify: `cargo nextest run --locked --offline --lib -E 'test(/^manifest_merge::tests::render_/)'`
- AC-4 (REQ-4): 해시 줄만 충돌한 머지, index stage 만 남은 unmerged 상태, git 없는 diff3 마커, 양쪽이 더한 항목을 `write` 가 합쳐요.
  verify: `cargo nextest run --locked --offline --test skill_manifest_cli -E 'test(/^joined_/)'`
- AC-5 (REQ-5): 사람이 골라야 하는 경우마다 오류가 대상을 이름으로 말하고 아무것도 바뀌지 않아요.
  verify: `cargo nextest run --locked --offline --test skill_manifest_cli -E 'test(/^person_/)'`
- AC-6 (REQ-6): 패키지 안 링크, FIFO, 링크로 바꾼 상위 경로 네 곳을 거절하고 저장소 밖의 바이트가 그대로예요.
  verify: `cargo nextest run --locked --offline --test skill_manifest_cli -E 'test(/^guard_/)'`
- AC-7 (REQ-7): `audit.md` 웹 페이지 절의 첫 문장이 조건절로 시작해야 테스트가 통과해요.
  verify: `cargo nextest run --locked --offline --test skill_text_fixtures -E 'test(=the_two_web_pages_copies_say_the_same)'`

## Scope

- write: `.moai/specs/SPEC-20261129-skill-manifest-command/`, `src/skill_manifest.rs`, `src/ops/skill_manifest.rs`, `src/main.rs`, `src/manifest_merge.rs`, `src/check_fix.rs`, `tests/skill_manifest_cli.rs`, `tests/source_manifest_facts.rs`, `tests/skill_text_fixtures.rs`, `docs/design-review/appendix/operations/skill_manifest.md`
- write (줄 리스): `src/lib.rs`, `src/help.rs`, `tests/fixtures/help/*.txt`
- read-only: `tools/source_manifest.py`, `tests/source_manifest_test.py`, `tests/prop_manifest_test.py`
- forbidden: `tools/**`, `.github/**`

## Plan

1. SPEC 커밋.
2. RED: AC-1 ~ AC-7 의 테스트를 임시 저장소와 임시 HOME 으로 써요.
3. GREEN: 렌더링·파싱·three-way 선택은 `src/manifest_merge.rs` 의 함수를 같이 쓰고, 쓰기는 `src/check_fix.rs` 의 링크 거절 쓰기를 같이 써요. 새 모듈은 작업 트리 읽기, index stage, 충돌 마커, 거절 조건만 가져요.
4. 도움말과 작업 문서를 써요.
5. 확인: `moai check affected --card`.

## Risks

- `src/manifest_merge.rs` 의 함수를 공개 범위만 넓혀 같이 써요. 드라이버 테스트(`manifest_merge_driver_cli`)가 그대로 지켜야 해요.
- unmerged 상태에서는 작업 트리 글이 아니라 index stage 를 읽어요(Python 도구와 같아요). 손으로 고친 뒤 `git add` 를 하지 않으면 손으로 고친 내용이 쓰이지 않아요. 도움말이 이 순서를 말해요.
- 종료 코드가 달라져요: Python 은 사람이 골라야 하면 2, 낡았으면 1 이었어요. `moai` 는 둘 다 1 이고 답의 모양(오류 / `FAIL`)으로 갈라요. 지금 종료 2 를 읽는 호출처는 없어요(`self_check.sh` 는 0 인지만 봐요).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 명령은 `moai skill-manifest check|write`, 저장소는 `--dir`(기본 현재 폴더) | 조사 목록의 예시 이름, `check fix` 와 같은 옵션 이름 | 이름 한 곳 |
| D-2 | 도구 삭제와 호출처 전환은 이 조각에 넣지 않아요 | `tools/self_check.sh`·`tools/repo_scans.json` 은 tier 2 경로라 사용자 승인 SPEC 이 필요해요 | 다음 조각 |
| D-3 | 합칠 때 한쪽에만 있는 항목은 남기고 파일이 있는지로 정해요(머지 드라이버의 "삭제 대 변경" 거절을 따르지 않아요) | `write` 는 작업 트리가 있어서 파일이 답이에요. Python 도구의 동작 | 거절을 더해요 |
| D-4 | `sync_drift`·`skill_text` 쪽은 assert 한 줄만 더해요 | 앞 감사가 지적한 빈틈 | 줄 삭제 |

## Result

초안이에요. 구현 뒤 이 자리에 AC 별 결과, Python 테스트 사례와 Rust 테스트의 대응표, 남은 불일치를 적어요.
