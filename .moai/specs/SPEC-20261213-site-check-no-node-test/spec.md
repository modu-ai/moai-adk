---
id: SPEC-20261213-site-check-no-node-test
title: "site 검사의 'Node 없음' 테스트가 머신의 node에 영향받지 않게 하기"
status: draft
revision: 1
created: 2026-12-13
parent: SPEC-20261212-site-build-in-card-check
---

# site 검사의 'Node 없음' 테스트가 머신의 node에 영향받지 않게 하기

## Intent

`tests/check_affected_site.rs`의 'Node 없음' 경우가 실행 머신의 진짜 `node`를 찾아 실패해요. 릴리스 측정 run 49013889170(macOS arm64)에서는 테스트가 PATH에 넣은 git 폴더 `/opt/homebrew/bin`에 Homebrew node v22.23.5가 함께 있었어요. 어느 머신에서도 같은 결과가 나오게 해요.

## Docs

none: 테스트만 바뀌고 `check affected`의 동작은 그대로예요.

## Requirements

- REQ-1: The `check_affected_site` runs shall find no `node` other than the case's own fake `node`, whatever folder of the host holds a real one. · failure: none — the case fails with the `site` log text that names the `node` it found.

## Acceptance

- AC-1 (REQ-1): with a real `node` next to the `git` the test resolves, `no_node_or_the_wrong_node_fails_with_its_reason` fails before the change and passes after it · verify: `cargo test --offline --locked --test check_affected_site`

## Scope

- write: `tests/check_affected_site.rs`

## Plan

1. git 폴더와 시스템 폴더 가운데 `node`가 있는 폴더는 `node`만 뺀 링크 폴더로 바꿔 PATH에 넣어요.
2. 그 도우미가 `node`를 가리고 `git`은 남기는지 확인하는 테스트를 하나 더해요.
3. 제품 코드 `src/check_affected/site.rs`는 PATH의 `node`를 보는 것이 맞아서 바꾸지 않아요.

## Result

코드 커밋 `eaf086723c84c7cec082bb2da86ab1d074103d29`에서 `tests/check_affected_site.rs`만 바꿨어요. 도우미 `without_node`와 테스트 `a_path_folder_with_a_node_keeps_git_and_loses_node`를 더했고, 제품 코드는 그대로예요.

- AC-1: met — 변경 전에는 git 폴더에 진짜 `node`를 함께 둔 상태에서 실패했어요(`Node v25.9.0 found`, 3개 통과 1개 실패, exit 101, 로그 `target/c1043/red.log`). 변경 후에는 재현 PATH와 평소 PATH 모두에서 테스트 5개가 통과했어요.

실행하지 않은 것: Linux, Windows(이 테스트 파일은 `cfg(unix)`), 카드 검사(submit 때 실행해요).
