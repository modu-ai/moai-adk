---
id: SPEC-20261214-leaderless-spec-approval
title: "리더 없는 프로젝트의 SPEC 승인 기록"
status: approved
revision: 1
created: 2026-12-14
approval: {by: user, at: 2026-12-14, basis: "사용자 선택 '그대로 승인 (권장)' (리더 USER-DECISION 노트 15178, 결정 로그 2026-12-14 10:42 KST 줄)", digest: "sha256:6f212b07f35a846132982b0aa45008ced3975e1a0c49cd1acea9c81eadecd7d4"}
---

# 리더 없는 프로젝트의 SPEC 승인 기록

## Intent

리더 없이 혼자 도는 세션은 사용자의 SPEC 승인을 기록할 수 없어요(GitHub #3251). 승인 명령은 등록된 리더 세션만 받고, 결정 로그가 없으면 거절하며, 로그를 커밋하면 `HEAD`가 움직여 `--head`가 거절돼요.

## Docs

리더가 한 번도 등록되지 않은 프로젝트에서는 카드를 잡고 있는 세션이 `moai spec approve`로 사용자 승인을 기록해요. 결정 로그가 없으면 첫 기록 때 표 머리와 함께 만들어요. 로그만 커밋한 뒤에도 같은 `--head`를 그대로 써요. 예: `moai card take <card> …` → `moai card spec <card> <SPEC-ID>` → `moai spec approve <SPEC-ID> --card <card> --head <head> --digest <digest> --decision "<사용자가 고른 말>"`.

## Non-goals

- 리더가 있는 프로젝트의 승인 권한 변경. 리더 항목이 하나라도 있으면 지금 게이트와 거절 문장이 그대로예요.
- `spec approve --apply`의 세션 검사 추가, 추적되지 않는 로그의 열 수 검사, 빈 로그 파일 처리, 리더 이름 조회 수정(별도 카드), 다른 클론에서 리더를 새로 등록하는 기존 경로. 모두 후속이에요.
- 이 게이트를 보안 경계로 만드는 일. 지금도 같은 컴퓨터의 프로세스는 세션 id, 레지스트리, 장부, frontmatter를 만들어 낼 수 있는 협력형 가드예요.

## Requirements

- REQ-1: When no leader is registered for the project and the calling session holds the live reservation of `--card` and that card is linked to the SPEC, `moai spec approve` shall record the approval with the same digest comparison and the same `--decision` requirement as on the leader path.
- REQ-2 (REQ-1): IF a leader entry exists whether live or ended, a leader lock is held, the session registry cannot be read, the calling session does not hold the card, the card is not linked to the SPEC, or `--project` is not the clone that holds the reservation's worktree, THEN the command shall refuse before recomputing the digest and write nothing.
- REQ-3: The note, the log row and the answer of an approval recorded by a card holder shall state that no leader was registered and that the card holder recorded it.
- REQ-4: When the decisions log is neither tracked at `HEAD` nor present in the working copy, `moai spec approve` shall create it with its table header, the separator line and the approval row.
- REQ-5 (REQ-4): IF the log path is not a plain relative path inside the repository, passes through a symlink, names a file that cannot be read, or is tracked at `HEAD` and missing from disk, THEN the command shall refuse and write nothing.
- REQ-6: `moai spec approve --help` shall state the log table header and when the file is created.
- REQ-7: When `HEAD` moved after `--head` only through commits that change the decisions log file and nothing else, `moai spec approve` shall accept `--head`.
- REQ-8 (REQ-7): IF `--head` is not an ancestor of `HEAD`, a commit in between is a merge or changes another path, or the log path lies in the project state folder, THEN the command shall refuse as it does today.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): 리더가 없는 일회용 프로젝트에서 카드를 잡은 세션이 승인을 기록하고 `--apply`까지 돼요. 카드를 잡지 않은 세션, SPEC이 연결되지 않은 카드, 리더 항목이 있거나(끝난 항목 포함) 리더 잠금이 잡혀 있는 프로젝트, 읽히지 않는 레지스트리, 다른 클론은 아무것도 쓰지 않고 거절돼요 · verify: `cargo nextest run --locked --offline --test spec_approve_cli`
- AC-2 (REQ-4, REQ-5, REQ-6): 로그가 없으면 표 머리와 함께 만들고 두 번째 승인이 같은 표에 덧붙어요. 추적되는데 디스크에서 지워진 로그는 거절되고, `--help`에 표 머리가 보여요 · verify: `cargo nextest run --locked --offline --test spec_approve_cli`
- AC-3 (REQ-7, REQ-8): 로그만 커밋한 뒤(새로 더한 커밋과 덧붙인 커밋 모두)에는 같은 `--head`가 받아들여져요. SPEC을 함께 바꾼 커밋, 바꿨다 되돌린 커밋, 다른 파일, 머지 커밋, 프로젝트 상태 폴더를 가리키는 `--log`는 지금처럼 거절돼요 · verify: `cargo nextest run --locked --offline --test spec_approve_cli`

## Scope

- write: `src/spec.rs`
- write: `src/ops/spec.rs`
- write: `tests/spec_approve_cli.rs`
- write: `src/lane_registry.rs`
- read-only: `src/decision_log.rs`
- forbidden: `.github/**`

## Plan

1. AC-3 테스트를 먼저 써서 레드를 본 뒤, 로그만 바꾼 커밋 범위일 때만 현재 `HEAD`를 base로 넘겨요.
2. AC-2 테스트를 먼저 쓰고, 파일이 없을 때(`NotFound`)만 표 머리와 함께 만들어요. `--help`를 고쳐요.
3. AC-1 테스트를 먼저 쓰고, 리더 게이트를 "리더 또는 카드 보유자" 게이트로 바꿔요. 리더 갈래와 거절 문장은 그대로 둬요.
4. 새 가드 테스트마다 뮤턴트를 한 번씩 돌리고, `check affected --card`로 마무리해요.

## Risks

- 승인 게이트를 여는 변경이에요. 새 거절 조건 하나하나를 뮤턴트로 확인해요.
- 리더가 정상 해제되면 항목이 남지 않아 "리더 없음"으로 판정돼요. 살아 있는 항목을 지우는 일은 지금도 가능해요.
- `docs/`를 git에서 빼는 저장소의 워크트리에서는 새 로그가 그 워크트리에만 생겨요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 리더가 없을 때 기록할 수 있는 세션은 `--card`를 지금 잡고 있고 그 카드에 SPEC이 연결된 세션뿐이에요(아무 세션 허용, 과거 작업자 허용, 새 경로 없음은 버림) | 무관한 세션 거절을 지켜요. 보유자 id와 연결은 여전히 위조할 수 있어요 | 보유자 갈래를 지우면 지금 게이트로 돌아가요 |
| D-2 | "리더 없음"은 살아 있든 끝났든 리더 항목이 하나도 없고 리더 잠금도 없으며 레지스트리가 읽히는 상태예요 | 리더를 한 번이라도 쓴 프로젝트는 지금과 똑같이 동작해요 | 판정 조건을 바꿔요 |
| D-3 | 레인(`agent` 모드) 세션도 D-1을 만족하면 기록할 수 있어요 | 혼자 도는 창이 레인 모드일 수 있어요. 리더가 한 번도 없던 프로젝트에서는 무인 레인이 근거 문장을 지어낼 위험이 있어요 | 모드 거절 조건 한 줄을 더해요 |
| D-4 | `--project`는 예약 워크트리와 같은 클론이어야 해요 | 새 클론의 빈 레지스트리로 살아 있는 리더를 놓치지 않아요 | 조건을 지워요 |
| D-5 | 따로 플래그 없이 자동으로 판정해요 | 보고된 명령이 그대로 동작해요. 플래그는 보호를 더하지 않아요 | 플래그를 더해요 |
| D-6 | 로그 자동 생성(REQ-4)과 로그 커밋 허용(REQ-7)은 리더가 있는 프로젝트에도 적용해요 | 기준 2와 3이 요구해요 | 두 갈래를 각각 지워요 |
| D-7 | 새 로그의 표 머리는 `Time (KST)`, `Subject`, `Decision`, `Card`, `Note` 다섯 칸이에요 | 영어 CLI와 맞춰요. 쓰는 행이 다섯 칸이에요 | 머리 문자열을 바꿔요 |

## Interview

- Q1: 리더 없는 프로젝트의 SPEC 승인 기록 초안(기본값 D-1~D-7)을 승인하나요? → A: 그대로 승인 (권장) — 리더 USER-DECISION 노트 15178, 결정 로그 2026-12-14 10:42 KST 줄.

## Result

- AC-1: met — 커밋 `afcab905e5`, 그 트리에서 `cargo nextest run --locked --offline --test spec_approve_cli` 35/35 exit 0, 게이트 가드 뮤턴트 12개 레드. 설계에 없던 거절 하나 추가: 예약 워크트리가 상대 경로면 거절해요.
- AC-2: met — 커밋 `98391bd46d`, 같은 테스트 실행 35/35 exit 0, 로그 규칙 가드 뮤턴트 10개(AC-3 포함) 레드.
- AC-3: met — 커밋 `98391bd46d`, 같은 테스트 실행 35/35 exit 0. `cargo clippy --offline --locked --all-targets -- -D warnings`와 `cargo fmt --check`도 exit 0.
- AC-3 수정: 폴더 스캔 테스트 두 건이 실패해, 로그를 거절하는 상태 폴더를 프로젝트별 `state_root::dir`로 바꿨어요(`.moai-cli`를 쓰는 프로젝트도 거절). 그 뒤 `spec_approve_cli` 36/36과 두 스캔 통과, 가드 뮤턴트 2개 레드.
- AC-1 감사 수정: 독립 리뷰가 두 구멍을 FAIL로 짚었어요(리더가 있는 프로젝트의 클론에서 기록됨, 리더가 정상 해제되면 "리더 없음"이 됨). 사용자 결정 "리더가 없던 프로젝트에서만"에 맞춰 보유자 경로를 "리더를 한 번도 쓰지 않은 프로젝트"로 좁혔어요. 아래 중 하나라도 있으면 쓰기 전에 거절해요: 레지스트리의 리더 항목(끝난 것 포함), 리더 이름 `.live` 잠금 파일(잡혔든 아니든), 리더 등록이 HOME의 장부 폴더에 남기는 `leader-registered` 표식(같은 프로필의 모든 클론이 공유하고 해제해도 남아요), 장부에서 리더 이름으로 서명된 이벤트·노트. 읽을 수 없는 기록은 "리더 없음"이 아니라 거절이에요. 이 규칙은 D-2보다 엄격해요(거절만 더해요). `src/lane_registry.rs`는 표식을 남기는 함수 하나와 호출 한 줄을 위해 쓰기 범위에 더했어요. 표식을 못 써도 등록은 멈추지 않고 경고를 돌려줘요.
- AC-2 수정: 로그를 `.git` 또는 `.claude` 아래에 새로 만들거나 추적 없이 쓰려 하면(글자 대소문자 무관) 거절해요.
- 감사 수정 검증: 커밋 `347e43856c`, `spec_approve_cli` 47/47, `session_registry_cli`·`leader_registration_cli`·`path_root_direct_sites`·`git_env_scrub`·`state_folder_literal_scan` 통과, `home_write_scan` 37/37(새 HOME 사용 두 곳 분류), clippy와 `cargo fmt --check` exit 0. 새 가드 뮤턴트 14개와 예전 게이트 뮤턴트 12개를 새 head에서 다시 돌려 모두 레드예요. 예전 테스트 하나(`an_ended_leader_entry_refuses_the_holder`)는 표식에 가려져 뮤턴트가 통과해(exit 0) 표식을 지우도록 고쳤어요.
- Risks의 "리더가 정상 해제되면 항목이 남지 않아 '리더 없음'으로 판정돼요" 줄은 이 수정으로 더는 맞지 않아요(위 표식이 남아요).
- 미실행: Linux·Windows 검증(테스트 파일은 unix 전용).
- 후속: 표식이 생기기 전에 리더를 썼고 장부에 리더 서명 기록이 없는 프로젝트의 새 클론은 보유자 경로가 열려요.
- 후속: 리더 모드 없이 리더 이름만 쓴 등록, `renew_leader_lease`, 이름 바꾸기는 표식을 남기지 않아요. `leader_round::registration::renew`는 표식 경고를 버려요.
- 후속: 승인 블록(SPEC 파일)에는 보유자 표시가 없어요. `skills/moai/workflows/plan.md`에는 리더 없는 경로가 없어요. 대소문자만 다른 `--log` 경로가 대소문자 무시 파일시스템에서 지워진 추적 로그를 다시 만들 수 있어요.
- 후속: `--apply`는 표시가 있는 결정 노트를 세션 검사 없이 받고, 리더가 손으로 쓴 노트는 받지 않아요.
- 후속: 추적되지 않는 로그의 열 수는 검사하지 않아요.
