---
id: SPEC-20261129-landing-engine-boundary
title: "랜딩 경로의 git 호출을 엔진 경계 모듈 뒤로 옮겨요 (shadow, 동작 변화 없음)"
status: draft
revision: 1
created: 2026-11-29
parent: SPEC-20261129-agentic-flow-engine
---

# 랜딩 경로의 git 호출을 엔진 경계 모듈 뒤로 옮겨요 (shadow, 동작 변화 없음)

## Intent

`SPEC-20261129-agentic-flow-engine`(사용자 승인, `2e2632356e` 로 NeXT 에 들어왔어요) D-6 표의 2단계예요. 3·4단계가 랜딩 방식을 바꾸려면 `card land`·`card land-batch`·`card land-sync` 의 git 호출이 먼저 한 모듈 뒤에 있어야 해요. 이번에는 위치만 옮기고 동작은 바꾸지 않아요.

경계는 부모 SPEC 의 D-3(배치 C′)대로 `moai-cli` 안의 모듈 `src/landcore/` 예요.

## Requirements

- REQ-1: When a landing command runs git, the command shall run it through a named operation of the module `src/landcore`. · failure: none — 실패 처리는 REQ-2·REQ-3 이 옮기기 전과 같게 정해요.
- REQ-2: The module `src/landcore` shall give each git command the same program lookup, argument list, environment scrub, folder, standard input and run-failure text as before the move.
- REQ-3: The three landing commands shall keep every refusal kind, refusal message, answer key and ledger event unchanged.
- REQ-4: The module `src/landcore` shall import no card code and no ledger code.
- REQ-5: IF a landing file starts a process other than the batch check program, or hands git an argument list itself, THEN the boundary scan test shall fail and name the file and line.

## Acceptance

- AC-1 (REQ-3): 옮기기 전 코드 위에 먼저 커밋한 characterization 테스트가 그 커밋에서 통과하고, 옮긴 뒤에도 테스트 파일을 고치지 않고 통과해요. `stale_base`(land), `no_pass`(land), `no_spec`·`check_failed`(land-batch), `check_failed`(land-sync)의 거절 종류와 문구, 세 명령의 성공 JSON 키 전체를 고정해요. verify: `cargo test --locked --offline --test card card_land_boundary`
- AC-2 (REQ-2): 세 명령이 `MOAI_GIT_BIN` 으로 부르는 git 인자 목록의 순서가 옮기기 전에 기록한 골든 파일과 같아요. verify: `cargo test --locked --offline --test card card_land_boundary_git_calls`
- AC-3 (REQ-1, REQ-4, REQ-5): 랜딩 파일에 직접 git 호출이 없고 `src/landcore` 가 카드·레저 코드를 import 하지 않아요. 같은 테스트가 직접 호출이 든 예시 문자열을 걸러내는 것도 확인해요. verify: `cargo test --locked --offline --test landcore_boundary_scan`
- AC-4 (REQ-2, REQ-3): 기존 랜딩 테스트가 그대로 통과하고, 카드 체크가 `result=PASS` 이며, `moai bundle check` 의 `audit_floor` 가 1 이에요. verify: `cargo test --locked --offline --test card card_land`

## Scope

랜딩 파일(scan 대상): `src/card/land.rs`, `src/card/land/batch.rs`, `src/card/land/check.rs`, `src/card/land/scans.rs`, `src/card/land/sync.rs`, `src/card/landed.rs`, `src/card/follow.rs`, `src/card/spec_link.rs`. `src/card/land/` 에 새 파일이 생기면 scan 이 자동으로 포함해요.

- write: `src/landcore/**`
- write: `src/card/land.rs`
- write: `src/card/land/batch.rs`
- write: `src/card/land/check.rs`
- write: `src/card/land/sync.rs`
- write: `src/card/landed.rs`
- write: `src/card/follow.rs`
- write: `src/card/spec_link.rs`
- write: `tests/card/card_land_boundary_cli.rs`
- write: `tests/card/main.rs`
- write: `tests/fixtures/land_boundary/**`
- write: `tests/landcore_boundary_scan.rs`
- write: `.moai/specs/SPEC-20261129-landing-engine-boundary/spec.md`

공유 파일(`src/lib.rs` 의 모듈 한 줄, 스캔 등록)은 라인 리스로 써요.

이번 단계에서 옮기지 않는 git 호출과 이유:

- `src/card/guard.rs`·`src/card/guard/repoint.rs`: 보호 훅의 실행기예요. 훅 안에서는 환경을 정리하지 않고 도는 게이트라, 옮기면 게이트를 건드려요.
- `src/card/remote_copy.rs`, `src/card/cleanup.rs` 와 `worktree_*`·`branch_gc`: 랜딩 뒤의 곁가지 단계이고 각자 푸시·삭제 게이트가 있어요.
- `src/check_affected.rs`, `src/trailers.rs`, `src/repo_scans.rs`, `src/audit_delta.rs`, `src/identity.rs`: 랜딩 말고도 여러 명령이 함께 쓰는 엔진이에요.

랜딩이 아닌 호출자(`submit`, `verdict`, `ready_receipt`, `drift` 등)는 기존 이름을 재수출로 그대로 써요.

## Plan

1. 옮기기 전 코드 위에 characterization 테스트와 골든 파일을 커밋하고, 통과를 카드 노트에 적어요.
2. `src/landcore/` 를 만들고 `batch.rs` 를 뺀 랜딩 파일의 git 호출을 옮겨요.
3. `batch.rs` 를 고친 다른 작업이 NeXT 에 랜딩된 뒤 tip 을 한 번 머지하고 `batch.rs` 를 옮겨요.
4. 경계 scan 테스트를 더하고, 가드 하나를 뺀 뮤턴트로 실패하는지 확인해요.
5. 카드 체크를 돌리고 READY 를 내요.

## Docs

none: 동작·명령·출력이 바뀌지 않는 내부 모듈 이동이라 사용자 문서가 달라지지 않아요.

## Result

2026-11-29(UTC), 코드 head `e3b5295439`(기준 NeXT `e07a7d2592`). AC 의 verify 명령은 임시 HOME 과 heavy-slot 안에서 적힌 그대로 돌렸고 모두 exit 0 이에요.

- AC-1: met — `card_land_boundary` 14 passed. 옮기기 전 커밋 `d1b9fbe358` 에서 먼저 통과했고, 그 뒤 `tests/card/card_land_boundary_cli.rs` 와 골든 파일은 고치지 않았어요.
- AC-2: met — `card_land_boundary_git_calls` 4 passed. 골든은 land, land_batch, land_sync, shared 네 개예요.
- AC-3: met — `landcore_boundary_scan` 4 passed. `git(` 호출 규칙을 지운 뮤턴트는 exit 101 이었어요.
- AC-4: met — `card_land` 225 passed. `moai check affected --card e07a7d2592..e3b5295439` 는 result=PASS(4818 passed, 1 skipped), `moai bundle check` 의 audit_floor 는 1 이에요.

테스트가 보지 못하는 것:

- 골든: `MOAI_GIT_BIN` 이 없을 때의 프로그램 선택, `GIT_CONFIG_KEY_0`·`LC_ALL` 말고의 환경 변수, `cat-file --batch-check` 말고의 표준 입력. 이 부분은 실행기 코드를 글자 그대로 옮긴 diff 로만 확인했어요.
- scan: 재수출로 보이는 이름을 값으로 넘기는 코드(`let run = git;`)는 잡지 못해요. `//` 가 아닌 블록 주석은 건너뛰지 않아요.
- 경계 밖에 남긴 모양: `rev_list_not` 은 리비전 목록을 받고, `regular_file_text` 의 인자 목록은 `src/gate.rs` 가 만들어요.
- Linux·Windows 에서는 돌리지 않았어요.
