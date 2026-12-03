---
id: SPEC-20261203-shared-file-three-way-join
title: "공유 파일의 3-way 자동 머지 결과를 실어 온 조인 커밋을 가드가 허용해요"
status: approved
revision: 1
created: 2026-12-03
branch: spec/shared-file-three-way-join-20261203
approval: {by: user, at: 2026-12-03, basis: "리더 결정 노트 12482: 사용자가 리더 창의 선택 질문에서 \"승인 (추천)\"을 골랐어요. 질문은 가드가 git의 자동 머지 결과를 재계산해 staged 바이트가 같을 때만 조인을 통과시키고 손 편집 줄·충돌 머지는 거절한다는 내용과 임시 저장소 세 경우 실측 설명을 담았어요. 승인 대상 digest는 노트 12473이 질문 전에 기록한 값이에요.", digest: "sha256:03da85493228776fda7c877615f277a6d9309ba36b2b07a253313b92acc33d27"}
---

# 공유 파일의 3-way 자동 머지 결과를 실어 온 조인 커밋을 가드가 허용해요

## Intent

공유 파일을 고친 head의 랜딩마다 조인 커밋이 가드에 거절되는 일이 두 번 반복됐어요(C-496 조인의 src/help.rs, C-231·C-676 조인의 tools/repo_scans.json·source-manifest.json). SPEC-20261202-shared-file-guard-merge-commit(착지됨)이 만든 허용은 "staged 내용이 모든 소스 head와 같을 때"만 열려서, 양쪽이 각자 고친 공유 파일을 git이 스스로 3-way로 합친 결과는 두 head 어느 쪽과도 같지 않아 매번 거절돼요. 이 SPEC은 허용을 한 단계 넓혀, staged 내용이 git의 자동 3-way 머지 결과(`git merge-tree --write-tree` 재계산)와 바이트 단위로 같을 때도 열어요. 손으로 고친 줄은 재계산 결과와 달라 거절은 그대로고, 랜딩 게이트는 약해지지 않아요. 방향 선택: (a) 랜딩 리더의 line-lease 방식은 매 랜딩마다 공유 파일을 사람이 나열하고 리스가 내용을 증명하지 않는(권한만 증명) 반면, (b) merge-tree 방식은 git 자신의 결정적 결과를 바이트로 증명해 자동이고 fail-closed예요. (b)를 골랐어요(결정 기록 D-1). 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

## Docs

- 두 브랜치가 같은 공유 파일의 다른 부분을 고쳐 git의 자동 3-way 머지가 성공하면, 그 머지 결과를 실어 온 조인 커밋이 리스 없이 통과해요.
- 예: base에서 `line1..line5`인 공유 파일을 한쪽에서 `line2-SIDE`로, 다른 쪽에서 `line4-MAIN`으로 고친 뒤 합치면, staged가 `line2-SIDE`+`line4-MAIN`인 조인 커밋이 통과해요(2026-12-03 throwaway 실측: `git merge-tree --write-tree HEAD MERGE_HEAD`의 결과 blob과 staged가 바이트 일치).
- 손으로 고친 줄이 staged에 섞이면 merge-tree 결과와 달라 거절은 그대로예요(같은 실측: `line4-MAIN-HAND`는 결과와 달라요).
- 머지가 충돌이면 merge-tree가 0이 아닌 종료로 충돌 파일을 알려 주고, 가드는 그 경우 허용하지 않아요(같은 실측: exit 1).
- 속하는 개념: 공유 파일 가드(SPEC-20261202-shared-file-guard-merge-commit이 만든 머지 허용의 확장).

## Non-goals

- lane 쪽 거절의 변경 — 라이브 리스 없는 공유 파일 쓰기·add·commit 거절은 지금과 같아요.
- `-a`·`-i`·경로 단어가 섞인 커밋의 허용 — work-tree 내용을 읽는 widen 형태는 앞 SPEC과 같이 계속 거절해요.
- 충돌 해결을 돕거나 conflict marker가 섞인 staged 내용을 판정하는 일 — 충돌 merge-tree는 0이 아닌 종료로 실패-닫힘 거절해요.
- octopus 머지(머지 head 둘 이상)의 자동 판정 — 이 SPEC은 head 하나인 머지만 다뤄요(head가 둘 이상이면 거절은 유지).
- `card line-lease` 사용법의 변경.

## Requirements

- REQ-1: When a staged-only `git commit` in a checkout mid-merge holds a shared-file hit whose staged bytes equal the bytes `git merge-tree --write-tree HEAD MERGE_HEAD` produces for that path, the shared-file guard shall allow the commit without a lease, provided every shared hit of the line meets the same proof · failure: none — a path whose merge-tree result cannot be produced is a refusal, not a failure.
- REQ-2 (REQ-1): IF `git merge-tree --write-tree HEAD MERGE_HEAD` exits non-zero, names a conflicted path among the shared hits, or its result bytes differ from the staged bytes of any shared hit, THEN the guard shall refuse the commit with the standing lease refusal unchanged · failure: none — the fail-closed direction keeps today's wording.
- REQ-3: Every refusal the shared-file guard made before this SPEC shall keep its decision and its wording unchanged after this SPEC · failure: none — the new allowance adds one branch after the existing checks.
- REQ-4: When the merge involves more than one source head, or a `MERGE_HEAD` line is not a 40-hex-digit head, the guard shall refuse as today without attempting the merge-tree comparison · failure: none — octopus merges keep the standing refusal.

## Acceptance

- AC-1 (REQ-1): throwaway 저장소에서 base의 공유 파일을 두 브랜치가 다른 줄에서 각자 고치고 `git merge --no-commit`으로 합친 뒤, staged 바이트가 `git merge-tree --write-tree HEAD MERGE_HEAD` 결과와 같을 때 실제 바이너리의 tool-preflight가 이 조인 커밋을 통과시켜요. 이 테스트는 바꾸기 전에는 실패해요 · verify: `cargo nextest run --locked --offline --test hooks_shared_file_line_lease_cli -E 'test(a_three_way_merged_shared_file_join_is_allowed_without_a_lease)'`
- AC-2 (REQ-2): 같은 상황에서 staged에 손으로 고친 줄을 하나 섞으면(staged ≠ merge-tree 결과) 거절 문장이 그대로 나오고 아무것도 쓰지 않아요 · verify: `cargo nextest run --locked --offline --test hooks_shared_file_line_lease_cli -E 'test(a_hand_edited_line_in_the_join_still_refuses)'`
- AC-3 (REQ-2, REQ-4): 머지가 충돌이거나(merge-tree 0 아닌 종료) 소스 head가 둘 이상이면 거절이 유지돼요 · verify: `cargo nextest run --locked --offline --test hooks_shared_file_line_lease_cli -E 'test(a_conflicting_or_octopus_join_still_refuses)'`
- AC-4 (REQ-3): 이 SPEC 전의 거절들이 그대로인 세 확인 — 리스 없는 write·add 거절, line-lease로 감싼 커밋 통과, 라이브 리스 아래 write 통과 — 가 같은 결과를 내요 · verify: `cargo nextest run --locked --offline --test hooks_shared_file_line_lease_cli`
- AC-5 (REQ-1..REQ-4): 카드 영수증이 최종 head에서 통과해요 · verify: `moai check affected --card <base>..HEAD`

## Scope

- write: `src/hook_guards.rs`
- write: `tests/hooks_shared_file_line_lease_cli.rs`
- write: `.moai/specs/SPEC-20261203-shared-file-three-way-join/`
- read-only: `src/apply.rs`, `src/contract.rs`
- forbidden: `card line-lease` 사용법 변경, `src/apply.rs`의 리스 판정 변경, settings 파일

## Plan

1. (했어요) 방향 실측: throwaway 저장소에서 ① 진짜 3-way 내용 머지의 staged가 merge-tree 결과 blob과 바이트 일치(통과 대상) ② 손 편집 한 줄은 결과와 다름(거절 유지) ③ 충돌 머지는 merge-tree exit 1(실패-닫힘) — 2026-12-03, `git merge-tree --write-tree HEAD MERGE_HEAD` 사용.
2. 승인 뒤: AC-1..AC-4의 Rust 시험을 `tests/hooks_shared_file_line_lease_cli.rs`에 넣고 바꾸기 전 실패(AC-2·AC-3·AC-4는 통과)를 기록해요.
3. `shared_file_guard`의 머지 허용 분기 뒤에 REQ-1의 merge-tree 비교 분기를 더하고, REQ-4의 head 수·모양 검사를 유지해요.
4. `moai tdd` 사이클 기록, 가드 뮤턴트(REQ-1..4마다 한 줄), `moai check affected --card`, SPEC Result.

## Risks

- merge-tree는 git 자체 계산이라 같은 입력에 결정적이에요. 다만 git 버전이 바뀌면 merge 전략 결과가 달라질 수 있어요 — 가드는 프로세스 출력을 그때그때 재계산해 비교하므로 버전 차이는 거절·허용의 경계만 움직이고 fail-closed 방향은 유지돼요.
- symlink·서브모듈 경로의 blob 비교는 --literal-pathspecs와 name-only 조회로 path만 다루므로 내용 유형을 따지지 않아요. 경로가 같고 staged blob이 merge-tree blob과 같으면 허용해요.
- 실제 claude 세션에서의 랜딩은 확인하지 않아요. 시험은 throwaway 저장소의 실제 git과 실제 바이너리로 돼요.

## Interview

- Q1: 방향은 (a) 랜딩 리더의 line-lease로 할까요, (b) merge-tree 재계산 바이트 일치로 할까요? → A: (b) — 리스는 권한만 증명하고 내용을 증명하지 않아요(레인 판단, dispatch 지시대로 이유 기록, D-1). 사용자 승인 질문(개정 1)은 Q2가 담아요.
- Q2: 이 초안(개정 1)으로 승인할까요? → A: "승인 (추천)"(사용자 답, 리더 결정 노트 12482, 2026-12-03). 손 편집 줄·충돌 머지 거절과 임시 저장소 세 경우 실측 설명이 질문에 담겼어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 방향 (b) — merge-tree 재계산과의 바이트 일치로 조인을 증명해요. (a) line-lease는 내용을 증명하지 않는 권한 증명이고 매 랜딩의 사람 나열이 필요해요 | throwaway 실측 3건(2026-12-03, Plan 1): 진짜 내용 머지 결과는 merge-tree blob과 바이트 일치, 손 편집은 다름, 충돌은 0 아닌 종료 | (a)로 바꾸면 이 SPEC의 분기를 빼고 리더 절차를 더해요 |
| D-2 | C-698의 "staged가 모든 head와 같음" 허용은 그대로 두고, merge-tree 일치를 그 뒤에 더하는 추가 분기예요 | 동작 중인 가드를 지우지 않기; 두 조건은 겹치는 하위 집합이지만 같지 않아요 | merge-tree 분기 제거 |
| D-3 | octopus와 형태가 틀린 MERGE_HEAD 줄은 이 SPEC의 범위 밖(기존 거절 유지) | merge-tree --write-tree는 head 둘짜리 비교가 표준 사용이에요 | octopus 지원 요구가 오면 REQ-4를 개정해요 |

## Result

SYNC가 채웠어요(2026-12-03T01:57Z). 모든 수치는 이 워크트리의 디버그 빌드에서 나온 명령 출력이고, 테스트는 임시 저장소의 실제 git과 실제 바이너리로 돌았어요.

### 2026-12-03(UTC) 구현 뒤, head `f836487e68`, NeXT `e0aa6b7f98` 위, macOS

- AC-1: met, 1 (RED 기록: 바꾸기 전엔 이 테스트가 실패했어요 — RED 커밋 `f8cc7daa`의 전체 모듈 `moai tdd red --check` 실행이 테스트 실패 exit 100)
- AC-2: met, 1
- AC-3: met, 1
- AC-4: met, 15
- AC 영수증(head `f836487e68`, 이 워크트리): AC-1..AC-3은 각자의 `-E 'test(...)'` 필터로 1 passed(2.192s·2.351s·3.413s), AC-4는 전체 모듈 `cargo nextest run --locked --offline --test hooks_shared_file_line_lease_cli`로 15 tests run: 15 passed, 0 skipped. AC-3은 뮤턴트 복원 뒤 1 passed로 한 번 더 확인했어요. 테스트 본체는 `tests/hooks_shared_file_line_lease_cli.rs:534`, `:577`, `:604`.
- RED→GREEN: RED 커밋 `f8cc7daa`(머지 중 임시 저장소 셋을 실제 바이너리로 보는 테스트 세 개), GREEN 커밋 `f836487e68`(`shared_file_guard`의 merge-tree 허용 갈래, +83/−1)에서 `moai tdd green` 전체 모듈 통과(15 tests). 브랜치가 SPEC 작업 브랜치로 읽혀 tdd 사이클 기록이 남았어요(슬라이스 접미 브랜치에서는 기록이 거절된 적이 있어요).
- 가드 뮤턴트 4개(head `f836487e68`, 하나씩 심고 해당 테스트만 돌리고 한 번의 `git checkout -- src/hook_guards.rs`로 복원, 심는 사이와 모두 끝난 뒤 깨끗한 트리 확인):
  - `merge_tree_matches_the_staged_content` 앞에 `return false;`(merge-tree 허용 끄기) → exit 100, AC-1 테스트 실패
  - 경로별 blob 비교를 `paths.iter().all(|_path| true)`로(손 편집 증명 빼기) → exit 100, AC-2 테스트 실패(첫 시도 `true && {comparison}`은 아무 것도 바꾸지 않는 뮤턴트라 통과 — 진짜 생략으로 고쳐 심었어요)
  - merge-tree 0이 아닌 종료를 성공으로(`if out.status.success() { return true; }`를 기존 검사 앞에) → exit 0 생존. 충돌 머지의 인덱스엔 그 경로의 stage-0 항목이 없어 staged blob 읽기가 실패하고 내용 불일치 거절이 그대로 나와요 — 종료 검사는 해당 테스트가 따로 잡지 못하는 겹치는 층이에요(구조적 생존으로 기록)
  - head 하나 슬라이스 패턴 `let [merge_head] = …`을 `[merge_head, ..]`로(octopus 거절 빼기) → exit 100, AC-3 테스트 실패(첫 시도는 컴파일이 안 되는 바인딩이라 compile_error로 기록하고 이 형태로 다시 심었어요)
- `cargo fmt --all` exit 0, `cargo clippy --all-targets --offline --locked -- -D warnings` exit 0(클로저 수명 클리피 지적 한 건을 그 라운드에서 고쳤어요).
- 실측(Plan 1, 2026-12-03 throwaway): 진짜 양쪽 머지의 staged 바이트는 merge-tree blob과 같고, 손 편집 줄은 다르고, 충돌 머지는 0이 아닌 종료 — 위 테스트 결과와 같은 방향이에요.
- 코드 위치: `src/hook_guards.rs:1179-1184`(merge-tree 허용 갈래, 비교 호출은 1181), `:1456`(`merge_tree_matches_the_staged_content`), `:1462`(head 하나 슬라이스), `:1514`(`merge_head_names`); 기존 허용 갈래(staged가 모든 소스 head와 같음, `:1165-1170`)는 그대로예요.
- 카드 기준 1의 증거는 위 AC-1..AC-4 영수증이에요.
- AC-5의 `<base>`는 `e0aa6b7f9876`(카드를 잡을 때의 NeXT 팁)이에요. `moai check affected --card e0aa6b7f9876..HEAD` 영수증은 READY 단계의 것이고 이 Result를 쓰는 시점엔 아직 안 돌았어요.
- 확인하지 않은 것: 실제 claude 세션의 랜딩, Windows·Linux(unix 쪽 git 상태 테스트), octopus 자동 판정(head 둘 이상은 요구대로 거절 유지).
