---
id: SPEC-20270102-non-rust-fixture-flow
title: "Node, Python, Go 픽스처 프로젝트에서 카드 한 장의 흐름을 끝까지 돌리는 테스트"
status: draft
revision: 1
created: 2027-01-02
---

# Node, Python, Go 픽스처 프로젝트에서 카드 한 장의 흐름을 끝까지 돌리는 테스트

## Intent

워크트리 정리, 검사 선택, 랜딩 같은 보호 장치는 Rust가 아닌 프로젝트에서 끝까지 돌려 확인한 적이 없어요. 세 언어의 임시 프로젝트에서 실제 `moai`로 한 카드의 흐름을 돌리는 테스트를 둬요.

## Docs

none: 테스트만 더하고 사용자에게 보이는 동작은 바꾸지 않아요.

## Requirements

- REQ-1: When the flow test runs, the test shall create a worktree, run the declared checks, land the head and clean up the worktree with the built `moai` on a temporary Node project, a temporary Python project and a temporary Go project. · failure: none — a failed step fails the test and names the step and the language.
- REQ-2: The flow test shall name each step that does not work yet, with the number of the card that owns it.
- REQ-3: The flow test shall read and write only temporary projects and a temporary HOME. · failure: none — every child gets the temporary HOME.
- REQ-4: The flow test shall run no node, python or go program, install nothing and use no network. · failure: none — the declared check commands are `sh` and `git` only.

## Acceptance

- AC-1 (REQ-1): 세 언어 각각에서 워크트리 생성, 선언된 검사, 랜딩, 정리가 성공해요 · verify: `cargo nextest run --locked --offline --test e2e_non_rust_flow_cli`
- AC-2 (REQ-2): 지금 안 되는 단계는 그 단계 이름과 맡은 카드 번호를 적은 테스트가 보여 줘요. 안 되는 단계가 없으면 Result에 그렇게 적어요 · verify: `cargo nextest run --locked --offline --test e2e_non_rust_flow_cli`
- AC-3 (REQ-3, REQ-4): 테스트의 자식 프로세스는 임시 HOME과 임시 저장소만 받고, 언어 도구를 부르지 않아요 · verify: `cargo nextest run --locked --offline --test e2e_non_rust_flow_cli`

## Scope

- write: `tests/e2e_non_rust_flow_cli.rs`

## Plan

1. 워크트리 생성, 랜딩, 정리 단계를 세 언어에서 돌려요.
2. 선언된 검사는 `structure`를 적지 않은 프로필의 `checks`로 돌려요. `SPEC-20261231-project-check-contract`는 그런 프로필의 동작을 바꾸지 않고(REQ-16), `structure` 픽스처는 그 SPEC의 테스트가 맡아요.
3. 안 되는 단계가 있으면 이름과 카드 번호를 테스트에 적고, 맡은 카드가 없으면 리더에게 알려요.

## Result

지금의 `checks` 모양으로 돌린 결과예요. GitHub 카드 검사(actions-linux, run 53282454876, head `ae54e74ae4`)는 `result=PASS`이고 새 테스트 5개가 Linux에서도 통과했어요.

- AC-1: met — `a_node_card_goes_from_worktree_to_cleanup`, `a_python_card_goes_from_worktree_to_cleanup`, `a_go_card_goes_from_worktree_to_cleanup`, `a_head_that_fails_the_declared_check_does_not_land`.
- AC-2: met — `cleanup_today_keeps_the_worktree_of_a_project_that_does_not_ignore_target`가 `cleanup` 단계를 이름으로 보여 주고, 주석에 담당 C-759를 적었어요.
- AC-3: met — 자식 프로세스는 임시 HOME·git 설정·heavy slot 폴더만 받고, 언어 도구 대역(`node`, `npm`, `python`, `go` 등)의 호출 기록이 비어 있어요.
- `tests/e2e_non_rust_flow_cli.rs` 5개 테스트를 macOS에서 통과했어요. `moai heavy-slot-acquire -- cargo nextest run --locked --offline --test e2e_non_rust_flow_cli --test-threads=4`, 종료 코드 0, `5 tests run: 5 passed`. Linux와 Windows는 돌리지 않았고, 파일은 `#![cfg(unix)]`예요.
- Node·Python·Go 각각에서 `.gitignore`에 `target/`이 있으면 워크트리 생성, 선언된 검사, 랜딩, 정리가 끝까지 돼요. 선언된 검사가 실패하는 head는 랜딩되지 않아요.
- 안 되는 단계는 `cleanup` 하나예요(담당 C-759). `.gitignore`에 `target/`이 없으면 카드는 랜딩되지만 `moai`가 만든 `target/` 기록이 추적되지 않은 파일로 보여 워크트리와 브랜치가 남아요. 테스트는 지금 동작을 고정해요.
- Node 픽스처처럼 루트에 lock 파일이 있으면 랜딩이 의존성 설치를 실행해요. 테스트는 디버그 스위치의 대역 스크립트로 바꿔 아무것도 설치하지 않아요.
