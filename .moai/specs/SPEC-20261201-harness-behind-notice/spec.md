---
id: SPEC-20261201-harness-behind-notice
title: "프로젝트 적용 기록이 설치된 moai 보다 오래되면 세션 시작에 /moai update 를 알려요"
status: approved
revision: 1
created: 2026-12-01
approval:
  by: user
  at: 2026-12-01
  basis: "원장 노트 11830(리더 기록, 2026-12-01 01:27:42 UTC): 사용자가 리더 세션의 질문 도구에서 개정 1(head 5b8f541a38, digest sha256:9449acea…8c3e)을 두 질문의 추천안 글 그대로 승인할지 묻는 질문에 '이 digest로 승인 (추천)'을 골랐어요. 같은 노트의 Q1 답은 '빌드 버전을 적기 (추천)', Q2 답은 '알리기 (추천)'이에요. 질문은 뒤처진 프로젝트에서 나오는 한 줄, 판단 시간의 중앙값 5ms 이하, 더 새 빌드의 기록을 되돌리지 않는 것을 함께 말했어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:9449acea0210897f2076fba180263f1b77e2f6fcef77e1f29c56677f060e8c3e"
---

# 프로젝트 적용 기록이 설치된 moai 보다 오래되면 세션 시작에 /moai update 를 알려요

## Intent

moai 를 새 빌드로 바꿔도 프로젝트에 적용된 파일은 `/moai update` 를 해야 바뀌어요. 지금 세션 시작 훅(`src/hook_engine.rs` 의 `session_check`)은 상태 폴더, 브랜치, claim 기록, 작업 흐름, 대화 언어만 말하고 이 차이는 말하지 않아요. 사용자 아이디어(2026-12-01, 카드 본문)는 업데이트가 필요하면 세션이 시작될 때 알려 주는 것이에요.

지금 기록으로는 판단할 수 없어요. 생성 manifest(`<state>/manifests/generation.json`)의 `generator_version` 은 패키지 버전(`env!("CARGO_PKG_VERSION")`, `src/agents.rs:1900`)이라 빌드가 바뀌어도 `2026.11.0-rc.1` 그대로예요. 설치·업데이트가 비교하는 값은 빌드 버전(`BUILD_VERSION`, 예: `4.2648.20`)이에요. 그래서 적용할 때 빌드 버전을 기록하고, 훅은 그 기록과 자기 빌드를 비교해요.

## Docs

세션이 시작될 때 프로젝트의 적용 기록이 지금 설치된 moai 보다 오래된 빌드이면 session-check 글에 다음 한 문장이 붙어요: ``This project's MoAI files were applied by an older moai than the one installed now; tell the user to run `/moai update`.`` `/moai update` 로 생성 단계를 적용하면 기록이 지금 빌드로 바뀌고 문장은 사라져요. 하네스를 적용한 적이 없는 프로젝트에는 아무것도 붙지 않아요.

## Non-goals

- 훅이 `project-update-plan` 을 계산하거나 파일 내용을 비교하지 않아요.
- 훅은 아무것도 적용하지 않고 `/moai update` 를 대신 실행하지 않아요.
- HOME 의 사용자 계층(`moai update`)이 뒤처졌는지는 보지 않아요.
- session-check 의 기존 문장(패키지 버전 표시 포함)과 git 프로세스 호출 시간(별도 작업의 몫)은 바꾸지 않아요.
- manifest 의 모양(필드 이름과 `schema_version`)은 바꾸지 않아요.

## Requirements

- REQ-1: When the session check runs in a project whose generation manifest records a build older than the running build, the session check text shall carry one sentence that tells the session to ask the user to run `/moai update`.
- REQ-2: The apply that writes the generation manifest shall record the running build version in `generator_version`.
- REQ-3: If the recorded version is newer than the running build, then the apply shall keep the recorded version.
- REQ-4 (REQ-1): If the project has no generation manifest, or the recorded value is not a version the build can order, or it is not older than the running build, then the session check text shall carry no such sentence.
- REQ-5: The session check shall decide that sentence by reading at most that one manifest file, starting no process, using no network and writing nothing.
- REQ-6: The work of that decision shall take a median of at most 5 milliseconds over 101 calls on a temporary project, measured once before the ready note.

## Acceptance

- AC-1 (REQ-1): 기록이 이전 방식 값(`2026.11.0-rc.1`)이거나 더 오래된 빌드 값이면 session-check 글에 문장이 정확히 한 번 있어요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test session_check_behind_cli -E 'test(an_older_apply_record_adds_one_update_line)'`
- AC-2 (REQ-4): manifest 가 없는 프로젝트, 지금 빌드와 같은 기록, 더 새 기록, 버전이 아닌 값, JSON 이 아닌 파일, 링크로 된 manifest 에서는 문장이 없어요. · verify: `cargo nextest run --offline --locked --test session_check_behind_cli -E 'test(a_current_missing_or_unreadable_record_adds_no_line)'`
- AC-3 (REQ-2, REQ-3): 임시 프로젝트에서 적용하면 `generator_version` 이 빌드 버전이고, 이전 값이던 기록은 계획에서 manifest 줄이 바뀔 것으로 나오며 적용 뒤 문장이 사라져요. 더 새 값은 적용 뒤에도 남아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test session_check_behind_cli -E 'test(an_apply_records_the_running_build_and_never_goes_back)'`
- AC-4 (REQ-5): session-check 를 돌려도 임시 프로젝트와 임시 HOME 의 파일 목록과 내용이 그대로예요. 네트워크와 프로세스는 코드가 파일 하나를 읽는 것뿐이라는 리뷰로 확인해요. · verify: `cargo nextest run --offline --locked --test session_check_behind_cli -E 'test(the_session_check_writes_nothing)'`
- AC-5 (REQ-6): 추가한 판단 함수를 101번 불러 잰 중앙값이 5 ms 이하이고, 그 값을 ready 노트에 적어요. 같은 빌드의 session-check 전체 시간(고치기 전후 31회 중앙값)도 참고로 적어요. · verify: `cargo nextest run --offline --locked --lib --run-ignored only -E 'test(the_behind_line_cost_is_measured)' --success-output immediate`

## Scope

- write: `src/hook_engine.rs`
- write: `src/agents.rs`
- write: `tests/session_check_behind_cli.rs`
- write: `docs/rust-product-path.md`
- write: `tests/product_cli.rs`
- write: `tests/fixtures/protocol/v1/current/17-agents-apply-ok.json`
- write: `.moai/specs/SPEC-20261201-harness-behind-notice/spec.md`

## Plan

1. AC-1 ~ AC-4 테스트를 더해 실패를 확인하고 커밋해요.
2. `compose_manifest` 가 빌드 버전을 기록하고 더 새 기록은 남기게 해요.
3. `session_check` 에 문장을 더해요. manifest 는 보통 파일만, 1 MiB 까지만 읽어요.
4. 시간 측정 테스트(`#[ignore]`)를 더해 값을 적고, 문서에 `generator_version` 의 뜻 한 문장을 더해요.

## Risks

- 빌드가 바뀔 때마다 알려요. 템플릿이 바뀌지 않은 빌드여도 `/moai update` 에 manifest 기록 한 줄을 쓰는 단계가 생겨요.
- manifest 를 git 이 추적하는 프로젝트에서는 업데이트마다 그 한 줄이 바뀌어요.
- 번호 없이 같은 주에 만든 개발 빌드끼리는 버전이 같아서 알리지 않아요.
- `agents-apply` 만 실행해도 기록이 바뀌어 문장이 사라져요. 생성 단계나 훅 단계에 남은 것이 있어도 그래요.
- 오래된 빌드가 파일을 써도 더 새 기록은 남아서, 그 뒤에는 알리지 않아요.
- manifest 를 추적하지 않는 프로젝트의 git 워크트리에는 manifest 가 없어서 알리지 않아요.
- 훅이 프로젝트 루트가 아닌 폴더에서 돌면 manifest 를 찾지 못해 알리지 않아요(다른 문장과 같아요).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | "마지막 적용 기록"은 생성 manifest 의 `generator_version` 이고 적용할 때 빌드 버전을 적어요 (대안: 템플릿 내용 digest 를 새로 기록해 템플릿이 바뀐 때만 알리기, 훅에서 업데이트 계획을 계산하기) | 지금 값은 빌드가 바뀌어도 같아요. manifest 에 새 필드를 넣으면 `deny_unknown_fields` 때문에 이전 빌드가 manifest 를 거절하게 돼요. 계획 계산 시간은 재지 않았어요 | 기록 값을 패키지 버전으로 되돌리고 문장을 뺌 |
| D-2 | 이전에 적용한 프로젝트(기록이 `2026.11.0-rc.1`)에는 알려요 (대안: 새 방식 기록이 있는 프로젝트에만 알리기) | `headver::is_newer` 는 HeadVer 빌드를 이전 방식 값보다 새 것으로 봐요 | HeadVer 모양의 기록만 비교하게 바꿈 |
| D-3 | 문장은 경로와 내부 이름 없이 영어 한 문장이에요 (Docs 절의 글) | 카드: 어느 프로젝트에서나 통하는 문구. session-check 글은 모델이 읽는 영어예요 | 문장을 바꿈 |
| D-4 | 시간 상한은 추가한 판단의 중앙값 5 ms(101회)이고 CI 에서 단언하지 않아요 (대안: 훅 전체 시간 증가 상한) | 훅 전체는 git 프로세스 때문에 약 200 ms 이고 흔들려서(이전 측정 2026-11-21, 설치 빌드 4.2647.10 의 31회 중앙값 188~206 ms) 작은 증가를 가를 수 없어요 | 상한을 바꿈 |
| D-5 | 더 새 빌드의 기록은 되돌리지 않아요 (대안: 늘 지금 빌드로 덮어쓰기) | 서로 다른 빌드를 쓰는 사람끼리 manifest 가 번갈아 바뀌지 않아요 | 늘 덮어쓰게 바꿈 |

## Interview

- Q1: "마지막 적용 기록"을 무엇으로 볼까요? 선택지: manifest 의 `generator_version` 에 빌드 버전 적기(추천, D-1) / 템플릿 digest 새로 적기 / 훅에서 업데이트 계획 계산하기. → A: 사용자 선택 '빌드 버전을 적기 (추천)'(원장 노트 11830, 2026-12-01).
- Q2: 예전에 적용해 기록이 이전 방식인 프로젝트에도 알릴까요? 선택지: 알리기(추천, D-2) / 새 방식 기록이 생긴 뒤부터만. → A: 사용자 선택 '알리기 (추천)'(원장 노트 11830).
- Q3: D-1 ~ D-5 의 기본값으로 이 SPEC 개정 1을 승인할까요? 선택지: 승인(추천) / 고친 뒤 다시 / 하지 않기. → A: 사용자 선택 '이 digest로 승인 (추천)'(원장 노트 11830).

## Result

코드 head `acd640664f`(NeXT `6aef34d8a5` 머지 뒤)에서 각 verify 명령을 적힌 그대로 heavy slot 안에서 돌렸어요. 바꾸기 전 실패는 커밋 `5a7ca45089`에서 테스트 4개 중 2개였어요. 그 뒤 `acd640664f`에서 테스트의 상태 폴더 표기만 resolver 로 바꿨고 단정은 그대로예요. 전체 테스트에서 프로토콜 골든 파일 하나(`17-agents-apply-ok.json`)가 manifest digest 때문에 달라졌어요. 기록이 빌드 버전이라 빌드마다 digest 가 바뀌므로 골든 값은 `<masked>`로 두고, `tests/product_cli.rs`가 그 digest 가 쓴 파일의 것인지와 `generator_version`이 지금 빌드인지를 확인해요. Scope 에 두 파일을 더했어요.

- AC-1: met — 1 passed. 바꾸기 전에는 실패했어요.
- AC-2: met — 1 passed. 바꾸기 전에도 통과한 테스트예요(문장이 없어야 하는 경우).
- AC-3: met — 1 passed. 바꾸기 전에는 기록이 `2026.11.0-rc.1`이라 실패했어요.
- AC-4: met — 1 passed. 코드 읽기로 확인한 것: `project_apply_is_older`는 `symlink_metadata` 세 번과 manifest 파일 읽기 한 번만 하고, 프로세스·네트워크·쓰기가 없어요.
- AC-5: met — `behind-line cost: median 83.916µs, max 1.597541ms, 101 calls, 1460 bytes`(상한 5 ms). 참고로 `d962ad4578`의 코드로 만든 release 빌드 두 개(호출을 뺀 것, 넣은 것)를 임시 프로젝트와 임시 HOME 에서 번갈아 31회씩 돌린 session-check 전체 중앙값은 31.70 ms → 32.29 ms 예요(최소 29.42 → 27.59 ms, 최대 35.73 → 73.59 ms). 측정 테스트는 커밋하지 않았어요.
