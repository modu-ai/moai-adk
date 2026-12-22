---
id: SPEC-20261221-adopt-windows-path
title: "Windows에서 card adopt가 같은 워크트리를 다른 워크트리로 거절하지 않아요"
status: approved
revision: 1
created: 2026-12-21
approval: {by: user, at: 2026-12-21, basis: "사용자 선택 2026-12-21 리더 채팅 AskUserQuestion: adopt-windows-path rev 1 승인 (Recommended) — 살아 있는 리더 항목은 계속 거절(D-2); USER-DECISION 노트 15930", digest: "sha256:5bed13ac91ee6a2f86164e4b50165601eced63e46e8652980e1e9a7136f642ad"}
---

# Windows에서 card adopt가 같은 워크트리를 다른 워크트리로 거절하지 않아요

## Intent

Windows에서는 카드를 쥔 세션이 자기 카드 워크트리에서 `card adopt` 를 해도 늘 `other_worktree` 로 거절돼요(GitHub #3267). 예약에 적힌 워크트리는 `std::fs::canonicalize` 로 풀어서 `\\?\D:\…` 로 남고, 지금 폴더는 git 이 준 경로를 접두사 없이 푼 `D:\…` 라서, 같은 폴더인데 문자열이 달라요. 같은 비교가 `session-register --continue` 의 "카드를 쥔 세션은 카드 워크트리에서 이어받는다" 예외(`reserved_by_the_lane`)에도 있어서 그 예외가 Windows에서는 한 번도 맞지 않아요. 경로를 비교하는 곳을 한 함수로 모아 같은 폴더는 표기가 달라도 같다고 보고, 다른 폴더와 없는 폴더, 살아 있는 리더 항목은 지금처럼 거절해요.

## Docs

Windows에서 카드를 잡은 레인이 자기 카드 워크트리에서 `moai card adopt` 와 `moai session-register --continue` 를 하면 이제 통과해요. 다른 워크트리에서 하면 지금처럼 `other_worktree` 로 거절돼요. 예시: `D:\work\card-1` 에서 잡은 카드를 `D:\work\card-1` 에서 adopt 하면 통과하고, `D:\work\card-2` 에서 하면 거절돼요. Unix 에서는 동작이 바뀌지 않아요. 개념은 "카드를 이어받는 일은 그 카드의 워크트리 안에서만 한다"예요.

리더를 다시 띄웠다면 순서는 이래요. 먼저 리더 임대가 끝나기를 기다리고, 기본 체크아웃에서 `moai session-register --continue` 를 해요. 그다음 카드 워크트리로 가서 `moai card adopt` 를 해요. 임대가 살아 있는 리더 항목은 이어받지 않고 거절해요.

## Interview

- none: 레인은 사용자에게 직접 묻지 않아요. 열린 선택은 `## Decisions` 에 있어요.

## Non-goals

- 살아 있는 리더 항목이 있을 때 카드 워크트리에서 adopt 를 허용하는 것(`SPEC-20261218-continue-keeps-mode` REQ-1 을 뒤집어요). 지금 길은 임대가 끝난 뒤 기본 체크아웃에서 `--continue`, 그다음 카드 워크트리에서 `adopt` 예요.
- 설치 스크립트와 `install-inspect` 의 경로 문제(#3269, 다른 카드)
- 심볼릭 링크 처리의 변경. 링크는 지금처럼 `canonicalize` 가 풀어요.
- `repair.rs`, `dispatch.rs`, `guard.rs`, `finish.rs`, `export_dir.rs`, `cleanup.rs` 는 이미 양쪽을 풀어서 비교해서 건드리지 않아요.

## Risks

- Windows 동작은 코드를 읽어서 얻은 결론이에요(계획 `plan-3267-3269.md`, `a843861f03`). 실제 Windows 실행으로 확인한 것은 이 SPEC 의 결과에 `met` 으로 적기 전까지 `not_run` 이에요. `canonicalize` 가 드라이브 문자를 어떤 대소문자로 돌려주는지도 Windows 에서만 증명돼요.
- 비교를 느슨하게 하면 다른 폴더를 같은 폴더로 읽을 수 있어요. 그래서 접기(대소문자·구분자)는 양쪽이 Windows 뿌리 경로일 때만 하고, 그 밖의 경로는 바이트 그대로 비교해요(REQ-2).
- 예전에 접두사가 붙은 채 저장된 등록 항목은 새 비교에서는 같은 폴더로 읽혀요. 의도한 변화이고, 거절을 푸는 방향이 아니라 오거절을 푸는 방향이에요.
- `src/card` 를 쓰는 다른 열린 카드와 파일이 겹칠 수 있어요. 겹치면 먼저 랜딩된 쪽에 맞춰 순서를 정해요.

## Requirements

- REQ-1: When two paths name one folder and differ only by the Windows verbatim prefix, the drive-letter case or the kind of separator, the path comparison shall treat them as the same folder.
- REQ-2 (REQ-1): IF the two paths differ in any other component, or they are not both Windows-rooted and differ in case or separator, THEN the path comparison shall treat them as different folders.
- REQ-3: When `card adopt` compares the worktree its reservation records with the running worktree, the `card adopt` command shall resolve the recorded path and compare it with the running worktree through the path comparison of REQ-1.
- REQ-4 (REQ-3): IF the recorded worktree cannot be resolved, or it is another folder than the running one, THEN the `card adopt` command shall refuse with `other_worktree` and write nothing.
- REQ-5: When `session-register` decides whether the running worktree is a worktree that a held reservation of the entry's session records, or the entry's own stored worktree, the `session-register` command shall use the path comparison of REQ-1.
- REQ-6 (REQ-5): IF the recorded worktree cannot be resolved, THEN the `session-register` command shall not accept it as the lane's own, as it does today.
- REQ-7: IF the registry entry is a `leader` entry whose lease has not ended, THEN the `card adopt` and `session-register --continue` commands shall refuse it as they do today.

## Acceptance

- AC-1 (REQ-1, REQ-2): 단위 테스트 `same_real_path_` 접두사(`\\?\`, `\\?\UNC\`)·드라이브 대소문자·구분자만 다른 쌍은 같고, 다른 폴더·Unix 의 대소문자·Unix 의 역슬래시는 달라요. 모든 OS 에서 돌고 최소 6개예요 · verify: `cargo nextest run --locked --offline --lib same_real_path_`
- AC-2 (REQ-3, REQ-4): 회귀 보호예요. 같은 카드 워크트리를 다른 표기(끝에 `.` 구간을 붙인 경로)로 부르면 `card adopt` 가 통과하고, 정말 다른 워크트리와 없는 워크트리는 `other_worktree` 로 거절돼요. Unix 에서는 `canonicalize` 가 표기를 풀어 주므로 고치기 전에도 통과해요(이 이슈의 실패를 보여 주는 것은 AC-1 이에요). 모든 OS 에서 최소 3개이고, 기존 `ac6_a_worktree_that_is_not_the_running_one_is_refused` 가 계속 통과해요 · verify: `cargo nextest run --locked --offline --test session_adopt_windows_cli adopt_pair_`
- AC-3 (REQ-5, REQ-6): `resolves_to` 단위 테스트. 임시 저장소의 진짜 워크트리는 자기 자신과 같고, 없는 경로는 오류를 돌려줘요. 모든 OS 에서 최소 3개예요 · verify: `cargo nextest run --locked --offline --lib resolves_to_`
- AC-4 (REQ-7): 임대가 안 끝난 `leader` 항목은 `--continue` 와 `adopt` 가 지금처럼 거절돼요. 기존 `continue_refuses_a_live_leader_entry` 가 통과해요(1개 이상) · verify: `cargo nextest run --locked --offline --test session_registry_cli continue_refuses_a_live_leader_entry`
- AC-5 (REQ-3, REQ-5): Windows 의 카드 워크트리에서 `card adopt` 와 끝난 항목의 `--continue` 가 통과해요. 이 테스트는 `cfg(windows)` 라 Windows 실행에서만 증명되고, 그 전에는 `not_run` 이에요. 최소 2개예요 · verify: `cargo nextest run --locked --offline --test session_adopt_windows_cli windows_`

- AC-6 (REQ-3, REQ-5, REQ-7): 제보자의 길을 끝까지 확인해요. 임대가 끝난 `leader` 항목이 기본 체크아웃을 기록하고 카드가 카드 워크트리에 있을 때, 새 세션이 기본 체크아웃에서 `--continue` 를 하면 항목은 `leader` 모드를 지키고 옛 세션이 `previous_sessions` 에 남아요. 그다음 카드 워크트리에서 `card adopt` 가 통과하고 예약의 보유자가 새 세션이 돼요. 임대가 살아 있는 `leader` 항목은 `--continue` 에서 거절돼요. 모든 OS 에서 최소 2개예요. 이어받기 절반(`--continue`)은 `tests/session_registry_cli.rs:1919` `continue_keeps_the_mode_of_the_entry` 와 `:1895` `continue_refuses_a_live_leader_entry` 가 이미 증명하지만, 그다음 `card adopt` 까지 한 시나리오로 도는 테스트는 없어서 새로 써요. `src/card/adopt.rs` 에는 리더 전용 거절이 없어서(읽어서 확인) 막히는 곳은 보이지 않지만, 실행으로는 RUN 에서 이 테스트가 처음 증명해요. 거기서 막히면 구현하지 않고 막힌 곳을 보고해요 · verify: `cargo nextest run --locked --offline --test session_adopt_windows_cli adopt_pair_restarted_leader`

## Scope

- write: `.moai/specs/SPEC-20261221-adopt-windows-path/`
- write: `src/identity.rs`
- write: `src/lane_registry.rs`
- write: `src/card/adopt.rs`
- write: `tests/session_adopt_windows_cli.rs`
- read-only: `src/install.rs`
- read-only: `tests/card/card_adopt_cli.rs`
- read-only: `tests/session_registry_cli.rs`
- forbidden: `src/ledger/schema.rs`
- forbidden: `tests/card/`

## Plan

1. `src/identity.rs`: 순수 함수 `same_real_path(a, b)` 를 더해요. 접두사를 벗기고(`install::plain_windows_path` 를 다시 쓰고), 양쪽이 Windows 뿌리 경로일 때만 구분자와 드라이브 문자 대소문자를 접어요. 그 밖의 경로는 바이트 그대로 비교해요.
2. `src/lane_registry.rs`: `resolves_to(recorded, running)` 을 더해요. `install::canonical_plain` 으로 푼 뒤 1번을 불러요. `reserved_by_the_lane` 에서 쓰고, 저장된 문자열을 비교하는 두 곳(`continue_proof` 앞뒤의 `worktree` 비교)은 `same_real_path` 로 바꿔요.
3. `src/card/adopt.rs` 의 `Proofs::read`: `std::fs::canonicalize` 와 `to_str` 비교를 `resolves_to` 로 바꾸고 두 거절 메시지는 그대로 둬요.
4. 새 `tests/session_adopt_windows_cli.rs`: 모든 OS 의 한 쌍(`adopt_pair_`)과 `cfg(windows)` 의 `windows_` 테스트.
5. 고치기 전 실패 증거를 커밋 순서로 남겨요. 첫 커밋: 두 비교 함수를 옛 동작(문자열 그대로 비교)으로 넣고 AC-1 의 테스트를 같이 넣어요. 그 커밋에서 `cargo nextest run --locked --offline --lib same_real_path_` 를 돌려 `\\?\D:\…` 와 `D:\…` 쌍이 단언 실패하는 로그(실패한 테스트 이름과 단언 메시지)를 남겨요. 컴파일 오류, 시간 초과, 0건은 증거가 아니에요. 둘째 커밋: 구현을 넣고 같은 입력이 통과하는 같은 명령의 로그를 남겨요. 두 로그를 READY 에 실어요. 위험 경로(접두사가 붙은 예약 경로, 다른 워크트리, 없는 워크트리)는 임시 프로젝트에서 고치기 전과 후에 실행해 READY 에 같이 실어요. 새 가드 테스트마다 `guard-mutant:` 한 줄을 달아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 경로 비교는 `same_real_path`(문자열)와 `resolves_to`(풀고 비교) 두 함수로 모으고 adopt 와 `--continue` 가 같은 것을 써요. 다른 선택: `adopt.rs` 한 줄에서만 `canonical_plain` 으로 바꾸기(접두사 하나만 고치고 `--continue` 와 저장된 문자열 비교는 남아요). | 계획 `plan-3267-3269.md` 의 Card A. 코드 재확인: `adopt.rs` 의 `reserved` 는 `std::fs::canonicalize`(접두사 유지)이고 `running` 은 `identity` 의 `canonical_plain`(접두사 제거)이에요. 계획의 "git 이 `D:/…` 를 준다"는 부분은 틀렸고, 실제 차이는 접두사 하나뿐이에요. 그래도 같은 비교가 `lane_registry.rs` 에 둘 더 있어서 한 함수로 모아요. | 두 함수를 지우고 세 곳을 이전 비교로 되돌려요. |
| D-2 | 살아 있는 `leader` 항목은 카드 워크트리에서도 계속 거절해요. 다른 선택: 허용(`SPEC-20261218-continue-keeps-mode` REQ-1 을 뒤집음). | 계획의 사용자 결정 4 기본값. 이 SPEC 은 기본값대로 쓰고, 다르게 고르면 개정으로 바꿔요. | 개정으로 REQ-7 을 바꿔요. |
| D-3 | 접기(대소문자·구분자)는 양쪽이 Windows 뿌리 경로일 때만 해요. 다른 선택: 모든 경로에서 접기(Unix 의 서로 다른 폴더를 같게 읽을 위험). | 위험 2 와 REQ-2. | `same_real_path` 의 조건을 고쳐요. |
| D-4 | 새 Windows 테스트는 `tests/card/` 밖의 새 파일에 둬요. | `tests/card` 는 다른 열린 카드가 쥐고 있어요(계획 2절). | 파일을 옮겨요. |

## Result

구현 head 는 `d61687320bb70d078d932f1352926c1efa781235`, base 는 `a843861f0383622be03c4755baec2c51ba824689` 예요. 새 테스트 파일은 `card_` 로 시작하는 이름이 `test_area_layout` 에 막혀서 `tests/session_adopt_windows_cli.rs` 로 정했어요(리더가 카드 범위에 더했고, 이 SPEC 에서는 Scope·verify·Plan 4 의 파일 이름만 바꿨어요).

- AC-1 met: `same_real_path_` 단위 테스트 11개. 고치기 전(옛 비교, 첫 커밋 `2e82fb4b0d`)에는 접두사·UNC 접두사·드라이브 대소문자·구분자·넷을 합친 쌍의 5개가 단언 실패했고(`before-fix-2.log`: `\\?\D:\work\card-1 and D:\work\card-1 are one folder` 등) 나머지 6개는 통과했어요. 고친 뒤(`a881aa82db`)에는 11개 모두 통과해요(`after-fix-1.log`).
- AC-2 met (macOS): `adopt_pair_` 6개 통과(다른 표기 `.` 구간, 다른 워크트리 거절, 없는 워크트리 거절, 재시작한 리더 2개, session-register 의 풀 수 없는 경로). 기존 `ac6_a_worktree_that_is_not_the_running_one_is_refused` 도 통과해요. Windows 실행은 not_run 이에요.
- AC-3 met: `resolves_to_` 단위 테스트 4개 통과(실제 워크트리는 자기 자신, `.` 표기, 다른 폴더는 아님, 없는 경로는 오류).
- AC-4 met: `continue_refuses_a_live_leader_entry` 통과.
- AC-5 not_run: `windows_adopt_a_reservation_recording_the_verbatim_prefix_is_adopted` 와 `windows_adopt_a_forward_slash_and_lower_case_drive_spelling_is_adopted`(바이너리 `session_adopt_windows_cli`)는 `cfg(windows)` 라 Windows 실행에서만 증명돼요. 고치기 전에는 `other_worktree`("the reservation records another worktree than the running one")로 거절돼요. 이 Mac 에서는 `check affected` 의 `windows_clippy` 로 컴파일만 봐요.
- AC-6 met (macOS): `adopt_pair_restarted_leader_adopts_the_card_of_the_old_session` 와 `adopt_pair_restarted_leader_live_entry_is_refused_at_continue` 통과. 끝난 `leader` 항목은 `leader` 모드를 지키고 옛 세션이 `previous_sessions` 에 남으며, 카드 워크트리의 `card adopt` 가 통과해 보유자가 새 세션이 돼요. 임대가 살아 있으면 `--continue` 에서 거절돼요. `adopt.rs` 에서 막히는 곳은 없었어요. Windows 실행은 not_run 이에요.
- 가드 뮤턴트 6개: 짝 비교를 항상 참으로, 드라이브 문자 대문자 접기 삭제, Windows 가 아닌 쌍의 비교를 항상 참으로, 풀 수 없는 경로를 같은 폴더로 읽기, `other_worktree` 거절 삭제, session-register 쪽 풀 수 없는 경로를 같은 폴더로 읽기가 모두 테스트에 잡혔어요(exit 100). 마지막 것은 처음에 살아남아서 `adopt_pair_session_register_does_not_accept_an_unresolvable_card_worktree` 를 더한 뒤 잡혔어요.
- 거절 순서: `Proofs::read` 에서 실행 폴더 확인과 항목의 워크트리 확인이 풀기 앞으로 옮겨졌어요. 여러 이유가 겹친 경우에만 보이는 메시지가 달라지고, 거절 코드(`other_worktree`)와 각 메시지 문장은 그대로예요.
