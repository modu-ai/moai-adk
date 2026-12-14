---
id: SPEC-20261214-manifest-join-regen
title: "소스 매니페스트에서 sha256 값을 빼서 조인 충돌 없애기"
status: approved
revision: 1
created: 2026-12-14
approval: {by: user, at: 2026-12-14, basis: "승인 (권장)", digest: "sha256:fd5c167e063e228e1508cb7b76dd6d26b56e9ddb3192257bc5dc3690b214e0f2"}
---

# 소스 매니페스트에서 sha256 값을 빼서 조인 충돌 없애기

## Intent

`skills/moai/references/source-manifest.json`은 스킬 파일마다 `sha256`을 적어요. 그래서 스킬 파일을 고친 head는 매니페스트도 함께 커밋해야 하고, 두 head가 같은 줄을 바꾸면 랜딩 조인에서 충돌해요. 사용자 지시에 적힌 측정으로는 48시간 랜딩 69건 중 11건이 매니페스트를 바꿨어요. 2026-12-11 이후 매니페스트를 바꾼 비머지 커밋 24개 중 파일 목록이 바뀐 것은 1개였어요(`ad4088f731`). `src`와 `build.rs`에서 이 값을 실행 중에 읽는 코드는 찾지 못했고, 파일 내용은 git이 이미 구분해요. 그래서 `sha256` 값을 빼고 파일 목록과 `origin`만 남겨요.

파일 이름의 `join-regen`은 처음 설계(랜딩 조인에서 다시 만들기)에서 온 것이에요. 사용자가 2026-12-14 10:09 KST에 해시를 빼는 설계를 골라, 랜딩과 조인 코드는 바꾸지 않아요.

## Docs

레인이 이미 있는 스킬 파일을 고칠 때는 매니페스트를 건드리지 않아요. 파일을 더하거나 지우거나 이름을 바꿀 때만 항목을 고치고, `origin`은 손으로 써요. 예: `skills/moai/references/audit.md`의 문장만 바꾸면 커밋에는 그 파일만 들어가요.

## Non-goals

- 랜딩, 조인, 카드 체크 선택 코드(`src/card`, `src/landcore`)는 바꾸지 않아요.
- 머지 드라이버를 없애지 않아요. 항목을 더하거나 지우는 머지에는 계속 써요.
- `design_source.snapshot_sha256`, `inventory_sha256`, `asset_map.sha256`은 그대로 둬요. 저장소 밖 원본을 가리키는 값이에요.
- 지금 설치된 `moai`는 바꾸지 않아요. 새 동작은 다음 설치부터예요.
- 진행 중인 다른 브랜치의 매니페스트를 대신 고치지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The skill source manifest shall `files`의 각 항목에 손으로 쓴 `origin`만 담고 `sha256`은 담지 않는다.
- REQ-2: When 레인이 이미 있는 스킬 파일의 내용만 바꿔 커밋하면, the manifest checks shall 매니페스트를 바꾸지 않은 head를 통과시킨다.
- REQ-3 (REQ-2): IF 패키지 파일에 항목이 없거나 항목이 가리키는 파일이 없으면, THEN the manifest checks shall 그 경로를 이름으로 알리고 실패한다.
- REQ-4: When 두 브랜치가 같은 스킬 파일의 서로 다른 줄을 바꾸고 git이 머지하면, the merge shall 매니페스트 충돌 없이 끝난다. · failure: none — 스킬 파일 자체의 충돌은 git이 그대로 남겨요.
- REQ-5: When `moai skill-manifest write` 또는 `moai check fix`가 매니페스트를 쓰면, the command shall `sha256` 없이 `files`를 정렬한 텍스트를 쓴다.
- REQ-6 (REQ-5): IF 어떤 항목에 `sha256` 키가 값과 상관없이 남아 있으면, THEN `moai skill-manifest check` shall `FAIL`로 답한다.
- REQ-7: When `moai manifest-merge-driver`가 항목의 추가, 삭제, `origin` 변경을 머지하면, the driver shall `sha256`을 버리고 항목을 three-way로 골라 `%A`에 쓴다.
- REQ-8 (REQ-7): IF 결정할 수 없는 `origin`, 삭제, 폴더 이동이 있거나 어느 쪽 텍스트가 올바른 매니페스트가 아니면, THEN the driver shall git의 텍스트 머지를 `%A`에 남기고 1에서 127 사이의 종료 코드로 끝낸다.
- REQ-9: When gate G6이 PR과 팁이 함께 바꾼 매니페스트를 판정하면, the gate shall 머지 트리의 패키지 파일과 항목이 하나씩 짝이 맞고 `sha256`을 담은 항목이 없을 때만 겹침을 허용한다.
- REQ-10 (REQ-9): IF 머지 트리의 매니페스트가 그 조건을 어기면, THEN the gate shall `G6`에서 멈춘다.
- REQ-11: The skill instructions and the review checklist shall 해시 계산 없이 파일을 더하거나 지우거나 이름을 바꿀 때 항목을 고치라고 지시한다.
- REQ-12: The docs site shall 네 언어의 파일 안내에서 소스 매니페스트를 파일 목록과 `origin`의 표로 설명한다.

## Acceptance

- AC-1 (REQ-1): 저장소 매니페스트에 `sha256` 항목이 없고 도구가 쓰는 텍스트와 같아요 · verify: `cargo nextest run --locked --offline --test source_manifest_facts`
- AC-2 (REQ-2): 스킬 파일만 바꾼 패키지가 check를 통과해요 · verify: `cargo nextest run --locked --offline --test skill_manifest_cli -E 'test(=check_passes_after_a_skill_edit_without_a_manifest_edit)'`
- AC-3 (REQ-2): 저장소 테스트가 해시를 요구하지 않아요 · verify: `cargo nextest run --locked --offline --test product_cli --test run_sync_text -E 'test(=skill_package::source_manifest_covers_every_package_file) or test(=ac9_no_shipped_pointer_dangles)'`
- AC-4 (REQ-2): 이 head의 카드 체크가 `result=PASS`예요 · verify: `moai check affected --card ad4088f7315561daf0feb248cf7edb787dda6508..HEAD`
- AC-5 (REQ-3): 빠진 항목과 남는 항목은 여전히 실패해요 · verify: `cargo nextest run --locked --offline --test skill_manifest_cli -E 'test(=person_a_file_without_an_entry_is_named) or test(=check_names_a_stale_entry_and_a_gone_file_and_writes_nothing)'`
- AC-6 (REQ-4): 두 브랜치가 같은 스킬 파일을 바꿔 머지해도 매니페스트 충돌이 0이에요(드라이버 없는 git) · verify: `cargo nextest run --locked --offline --test skill_manifest_cli -E 'test(=joined_two_branches_editing_one_skill_file_merge_without_a_manifest_conflict)'`
- AC-7 (REQ-5): 쓰는 두 명령이 `sha256` 없이 써요 · verify: `cargo nextest run --locked --offline --test skill_manifest_cli --test check_fix_cli -E 'test(/^write_/) or test(=check_fix_writes_what_is_mechanical_and_prints_the_rest)'`
- AC-8 (REQ-6): 다시 들어온 `sha256`은 값이 `null`이어도 `FAIL`이에요 · verify: `cargo nextest run --locked --offline --test skill_manifest_cli -E 'test(=check_refuses_a_sha256_left_in_an_entry)'`
- AC-9 (REQ-7): 드라이버가 항목 변경을 머지해요 · verify: `cargo nextest run --locked --offline --test manifest_merge_driver_cli -E 'test(/^merged_/) or test(/^order_/)'`
- AC-10 (REQ-8): 결정할 수 없으면 충돌로 남겨요 · verify: `cargo nextest run --locked --offline --test manifest_merge_driver_cli -E 'test(/^refused_/)'`
- AC-11 (REQ-9, REQ-10): G6이 짝이 맞는 매니페스트만 허용해요 · verify: `cargo nextest run --locked --offline --test gate_collect --test gate_check_cli -E 'test(=the_manifest_check_needs_every_file_and_refuses_a_hash) or test(=an_entry_without_a_file_and_a_body_without_the_section_fail) or test(=g6_overlap_is_allowed_only_for_kept_docs_and_a_matching_manifest)'`
- AC-12 (REQ-11): 해시를 계산하라는 지시가 남지 않아요(출력 없음, exit 1) · verify: `git grep -n -E 'shasum -a 256|side.s sha256|matching .sha256|sha256 entry' -- skills/moai tools/review_checklist.json ':(exclude)skills/moai/references/source-manifest.json'`
- AC-13 (REQ-11): 지침과 체크리스트를 읽는 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --test agent_defs_package --test review_checklist_cli`
- AC-14 (REQ-12): 파일 안내 네 언어에 `sha256`이 없어요(출력 없음, exit 1) · verify: `git grep -n sha256 -- docs-site/src/content/docs/reference/files.md docs-site/src/content/docs/ko/reference/files.md docs-site/src/content/docs/ja/reference/files.md docs-site/src/content/docs/zh/reference/files.md`

## Scope

- write: `src/manifest_merge.rs`
- write: `src/skill_manifest.rs`
- write: `src/ops/skill_manifest.rs`
- write: `src/ops/manifest_merge_driver.rs`
- write: `src/check_fix.rs`
- write: `src/ops/check.rs`
- write: `src/gate_collect.rs`
- write: `src/gate.rs`
- write: `.gitattributes`
- write: `skills/moai/references/internal/self-check.md`
- write: `skills/moai/references/internal/check-rules.md`
- write: `skills/moai/references/internal/shell-guards.md`
- write: `tools/review_checklist.json`
- write: `docs-site/src/content/docs/reference/files.md`
- write: `docs-site/src/content/docs/ko/reference/files.md`
- write: `docs-site/src/content/docs/ja/reference/files.md`
- write: `docs-site/src/content/docs/zh/reference/files.md`
- write: `tests/skill_manifest_cli.rs`
- write: `tests/manifest_merge_driver_cli.rs`
- write: `tests/check_fix_cli.rs`
- write: `tests/gate_collect.rs`
- write: `tests/source_manifest_facts.rs`
- write: `tests/product_cli.rs`
- write: `tests/run_sync_text.rs`
- write: `tests/agent_defs_package.rs`
- write: `tests/review_checklist_cli.rs`
- write: `tests/lane_team_names.rs`
- write: `.moai/specs/SPEC-20261214-manifest-join-regen`
- read-only: `tests/gate_check_cli.rs`
- forbidden: `src/card`
- forbidden: `src/landcore`
- forbidden: `src/scope.rs`

`skills/moai/references/source-manifest.json`과 `tools/repo_scans.json`(설명 문구 한 줄)은 공유 파일이라 `moai card line-lease`로만 써요.

## Plan

1. `src/manifest_merge.rs`: `parse`가 모든 `files` 항목에서 `sha256`을 버려요. 해시를 고르는 코드와 blob을 찾는 코드를 지우고, 항목의 추가, 삭제, `origin` 머지만 남겨요.
2. `src/skill_manifest.rs`: 해시 계산과 `changed` 목록을 없애요. `sha256`이 남은 매니페스트는 쓰려는 텍스트와 달라 `FAIL`이에요.
3. `src/check_fix.rs`: 매니페스트 렌더링을 `manifest_merge`의 `parse`와 `render`로 바꿔요.
4. `src/gate_collect.rs`: G6의 입력을 해시 비교에서 파일과 항목의 짝 맞춤으로 바꾸고, `sha256`이 있으면 거절해요. `src/gate.rs`는 주석만 고쳐요.
5. 새 코드로 만든 바이너리(`cargo run --offline --locked --bin moai -- skill-manifest write --dir .`)로 매니페스트를 다시 써요. 설치된 `moai`는 쓰지 않아요.
6. 테스트를 고치고 새 테스트 3개(스킬 파일만 바꾼 check, 두 브랜치 머지, 남은 `sha256` 거절)를 더해요.
7. 스킬 지침, 리뷰 체크리스트, 문서 사이트 네 언어, `.gitattributes` 주석에서 해시 지시를 지워요.
8. 측정: 랜딩 전 값(매니페스트를 바꾼 커밋 수와 매니페스트 조인 충돌 수)과, 랜딩 뒤 같은 방법의 값을 Result에 적어요.

## Risks

- 설치된 옛 `moai`의 `check fix`와 `skill-manifest write`는 모든 항목에 `sha256`을 다시 넣어요. 다음 설치까지 레인은 저장소 바이너리를 써야 하고, 다시 들어온 값은 새 테스트가 카드 체크에서 잡아요.
- 옛 `moai`의 `skill-manifest check`는 새 매니페스트를 `FAIL`로, 옛 머지 드라이버는 `"sha256": null`을 써요. 옛 G6은 매니페스트가 겹치면 멈춰요(닫힌 쪽으로 실패).
- 이 SPEC을 쓰는 시점에 해시 줄을 바꾼 브랜치가 6개 있어요. 이 변경 뒤에 랜딩하면 한 번씩 충돌할 수 있어요(재현하지 않은 추정). 랜딩 순서는 리더가 정해요.
- 테스트를 지우거나 이름을 바꿔서 약화 테스트 스캔이 head를 붙잡을 수 있어요. tier 2 리뷰에서 확인해요.
- 설치된 `check affected`는 테스트 목록이 컴파일돼 있어, 이름을 바꾼 테스트에서 실패하면 저장소 바이너리로 돌리고 receipt에 적어요.

## Interview

- Q1: 매니페스트 조인 충돌을 랜딩에서 다시 만들기로 없앨까, `sha256` 값을 빼서 없앨까? → A: 해시 빼기(2026-12-14 10:09 KST, 사용자).
- Q2: 이 SPEC 1판을 승인할까? → A: 승인 (권장)(2026-12-14 10:19 KST, 사용자).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 매니페스트의 `sha256` 값을 빼고 파일 목록과 `origin`만 남겨요. 랜딩이 조인에서 다시 만드는 설계는 쓰지 않아요. | 사용자 선택 2026-12-14 10:09 KST(해시 빼기). 앞선 지시의 "랜딩이 다시 만든다" 문구를 대체해요. | 커밋을 되돌리면 해시와 검사가 함께 돌아와요. |
| D-2 | 머지 드라이버는 없애지 않고 해시 부분만 지워요. | 작성 레인 제안. 없애면 공유 파일과 공개 명령 목록까지 바뀌어요. | 후속 SPEC으로 없앨 수 있어요. |
| D-3 | gate G6은 해시 대신 파일과 항목의 짝을 확인하고 남은 `sha256`을 거절해요. | 저장된 해시가 없으면 낡을 값도 없어요. 내용 머지는 git이 해요. | 커밋을 되돌려요. |
| D-4 | 리뷰 체크리스트 항목 `skills-manifest-sha256`은 지우지 않고 문구를 바꿔요. | 막는 리뷰 항목을 지우면 게이트가 약해져요. | 커밋을 되돌려요. |
| D-5 | 이 SPEC은 `SPEC-20261126-manifest-merge-driver-rust`와 `SPEC-20261129-skill-manifest-command`의 해시 계산 부분을 대체해요. | 두 SPEC의 다른 동작은 그대로예요. | D-1을 되돌리면 두 SPEC이 다시 유효해요. |

## Result

base는 `ad4088f7315561daf0feb248cf7edb787dda6508`이에요. 아래 AC 결과는 구현 에이전트가 돌린 대상 테스트와 명령의 결과예요.

- AC-1: met — 8/8 통과
- AC-2: met — 1/1 통과
- AC-3: met — 2/2 통과
- AC-4: 작성 시점에는 not_run — 결과는 카드의 READY 노트에 있어요.
- AC-5: met — 2/2 통과
- AC-6: met — 1/1 통과
- AC-7: met — 5/5 통과
- AC-8: met — 1/1 통과
- AC-9: met — 16/16 통과
- AC-10: met — 13/13 통과
- AC-11: met — 3/3 통과
- AC-12: met — 출력 없음, exit 1
- AC-13: met — 33/33 통과
- AC-14: met — 출력 없음, exit 1

### 추가 확인

- 바뀐 테스트 바이너리와 지침을 읽는 테스트 바이너리 26개를 돌렸을 때 559/560이었어요. 실패 1건은 `lane_team_names`가 아직 `sha256`을 검사한 것이고, 그 뒤에 고쳤어요.
- 그 수정 뒤 `lane_team_names`, `skill_manifest_cli`, `check_fix_cli`, `source_manifest_facts`는 54/54 통과했어요.
- 매니페스트 모듈의 lib 테스트는 11/11 통과했어요.
- `cargo clippy --all-targets -- -D warnings`는 exit 0이었어요. 다만 help 문구 2줄과 테스트 1줄을 고치기 전에 돌린 결과예요.
- `cargo fmt --check`와 `git diff --check`는 exit 0이었어요.

### 새 가드 테스트

세 테스트 모두 가드를 지우면 실패(exit 100)하는 것을 확인했어요.

- `check_refuses_a_sha256_left_in_an_entry`
- `merged_a_sha256_an_older_build_wrote_is_dropped`
- `the_manifest_check_needs_every_file_and_refuses_a_hash`

### 지운 테스트

머지 드라이버 테스트 9개를 지웠어요. 이 테스트들이 다루던 동작(해시 선택과 해시 계산에만 필요했던 거절: histogram, git 머지 설정, `diff.algorithm`, renormalize, 파일별 `merge` attribute, 히스토리에 없는 버전)이 이제 없어요. 2개는 다른 테스트로 바꿨어요. 하나는 손으로 적은 해시 사례이고, 하나는 스킬 파일 충돌 사례예요. 뒤의 사례는 이제 스킬 파일은 충돌하고 매니페스트는 머지돼요.

### SPEC과 다른 점

- `src/gate.rs`는 다른 카드가 잡고 있어 고치지 않았어요. 그래서 78행 근처의 문서 주석에는 아직 `sha256`이 적혀 있어요.
- `check fix`는 이제 "an entry is not an object"를 알리지 않아요. `skill-manifest write`와 `check`는 계속 알려요.
- 처음 write 목록에 없던 `tests/lane_team_names.rs`와 `tools/repo_scans.json`을 한 줄씩 고쳤어요.

### 측정

랜딩 전 값은 `git log --merges --remerge-diff --since='2026-12-07 00:00' ad4088f731`로 봤어요.

- 머지 277건 중 6건이 `skills/moai/references/source-manifest.json`에서 충돌했어요: `ad4088f731`, `ed157135dd`, `5aa3fd078b`, `028ba98a4e`, `612491b330`, `a2447a0a0a`.
- 같은 기간에 매니페스트를 바꾼 비머지 커밋은 54개였어요.
- 6건 중 몇 건이 `sha256` 없이도 충돌했을지는 다시 재현해 보지 않았어요.
- 랜딩 뒤 값은 랜딩 이후에 만들어진 머지를 같은 명령으로 재요.

### 하지 않은 확인

- Windows와 Linux 확인: not_run
- 랜딩 뒤 측정: not_run
