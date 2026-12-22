---
id: SPEC-20261222-selection-replay-shards
title: "과거 실패 재검사를 묶음 테스트로 나눠요"
status: approved
revision: 1
created: 2026-12-22
approval: {by: user, at: 2026-12-22, basis: "승인 (Recommended)", digest: "sha256:77b8612ec76eb65b0e2150144a01879bb0f0eb2990212374f4d6817372f6e1e4"}
---

# 과거 실패 재검사를 묶음 테스트로 나눠요

## Intent

`tests/check_affected_selection_replay.rs`의 `past_failures_every_replayable_range_selects_the_failing_test`는 구간 24개를 테스트 하나에서 다시 검사해요. slow 그룹 제한 180초를 넘겨 land gate를 막고 있어요.

Linux land gate에서 읽은 값(카드 본문과 리더가 읽은 값이에요. 이 SPEC을 쓰면서 CI 로그를 다시 읽지는 않았어요):

| run | 결과 |
| --- | --- |
| 50495256511 | 첫 시도 180초 초과, 재시도 142.8초 통과 |
| 50498190947 | 140.3초 통과 |
| 50503299956 | 151.0초 통과 |
| 50937344928 | 첫 시도 180초 초과, 재시도 145.1초 통과 |
| 50939716482 | 세 번 모두 180초 초과, gate 실패(바로 위 실행과 트리가 a1ad68be5313으로 같아요) |
| 50945787643 | 9b4ace2e8158(랜딩 head 둘을 합친 것): 세 번 모두 시간 초과, 나머지 24건 통과 |
| 50946208278 | dd7dcc30ba55(그중 아닌 head 하나만): PASS지만 이 테스트가 선택되지 않았어요. 그 head가 원인이 아니라는 근거일 뿐, 빨라졌다는 근거가 아니에요 |

9b4ace2e8158에 든 변경 가운데 `check affected` 쪽의 새 코드는 `run_measured` 안에 있고 이 테스트가 부르는 `--list` 경로(`pub fn list`)에는 없어요(코드를 읽고 판단했고 시간으로 확인하지는 않았어요).

### 병목 (이 Mac, 2026-12-22, 부하 평균 47~77)

- 나누기 전 테스트: 81.1초(nextest 기본 프로필, 24구간 재검사, unreplayed 0)
- 구간 하나씩 순서대로 card 호출: 합 351.8초(CPU 95.6초), 가장 짧은 것 3.6초, 가장 긴 것 44.1초. 측정하는 동안 부하 평균은 60~77
- 호출 수: card 24번 + `card_wide`인 구간의 wide 17번. 한 번에 12개씩 동시에 돌아 CPU를 나눠 써요
- 자식 프로세스는 작아요: card 호출 하나의 git 24번·`cargo nextest --version` 1번을 합쳐 1.8초 이하
- 대부분이 `moai` 자신의 CPU예요. card 호출 하나를 `sample`로 보면 `choose_with_registry`가 약 82%이고, 맨 위 프레임은 부분 문자열 검색(`TwoWaySearcher`)이에요
- 되풀이: `marked_for_source`는 같은 표식 검색을 (바뀐 `src` 파일 × 테스트 파일 840개)만큼 다시 해요. 같은 "이 테스트 본문에 이 경로가 있나"를 `select_card_with_registry`와 `binary_rules`의 여러 곳에서 다시 물어요. 프로세스마다 테스트 파일 전부를 다시 읽고, `card_wide` 구간은 그 일을 wide 호출에서 한 번 더 해요
- 테스트가 부르는 빌드는 최적화하지 않은 dev 빌드예요. 참고치: 같은 구간에서 설치본 release(`4.2652.0-dev+1`, 소스 버전이 달라요)는 CPU 2.7초·실시간 10.7~11.2초, 트리의 dev 빌드는 6.4초·22.7~25.7초
- 늘어난 입력: 구간 수는 12-14부터 24로 같아요. 테스트 파일은 791개에서 840개, `src/check_affected.rs`는 7617줄에서 7969줄이 됐어요. 140초대에서 180초 이상으로 는 원인을 이것만으로 확정하지 못해요(같은 트리가 통과도 실패도 해요)

## Docs

none: 테스트 배치와 nextest 설정만 바뀌어요. 제품을 쓰는 사람이 보는 차이는 없어요.

## Non-goals

- 제한 시간·재시도 횟수 늘리기, 테스트 건너뛰기, 실패 무시
- 구간·케이스·단언 줄이기, `past-failures.tsv` 바꾸기
- `src/`·`Cargo.toml` 고치기. 아래 두 선택지는 판정을 바꾸지 않고 시간을 줄일 수 있지만 범위 밖이라 따로 승인이 필요해요. 효과는 재지 않았어요
  - 선택지 O-1(`src/check_affected.rs`): 표식 검색은 테스트 파일마다 한 번만, 바뀐 경로 검색은 테스트 본문마다 한 번에 모아서 해요. 위 되풀이를 없애고 카드 체크를 쓰는 모든 레인도 빨라져요
  - 선택지 O-2(`Cargo.toml`): dev·test 빌드에서 `moai` 패키지만 최적화해요. 위 참고치로는 두 배쯤 빨라 보이지만 모든 빌드의 컴파일 시간이 늘어요

## Requirements

- REQ-1: When 과거 실패 재검사를 돌리면, the 테스트 파일 shall 정렬한 구간 i를 묶음 i % 8에 넣은 테스트 8개로 나눠 돌린다. · failure: none — 나누는 방식만 정해요. 빠지거나 겹치는 구간은 AC-1이 잡아요
- REQ-2: When 묶음 테스트가 돌면, the 묶음 shall 자기 구간을 하나씩 순서대로 재검사하고 지금과 같은 판정(card 답에 `card_wide`가 있으면 wide로 다시, 실패했던 대상이 선택에 없으면 실패)을 적용한다.
- REQ-3 (REQ-2): IF 묶음이 자기 구간을 하나도 재검사하지 못하면, THEN the 묶음 shall 실패하고 unreplayed 수를 말한다.
- REQ-4: When 구간 하나의 재검사가 끝나면, the 묶음 shall 구간·걸린 시간·card와 wide 호출 여부·결과(통과, 빠진 대상, unreplayed)를 바로 표준 오류에 남긴다. · failure: none — 기록만 해요
- REQ-5: The nextest 설정 shall 묶음 8개를 slow 그룹(period 60초, terminate-after 3)에 두고, 통과한 실행에도 구간 기록이 남게 한다.

## Acceptance

- AC-1 (REQ-1): 8개 묶음을 합치면 `past-failures.tsv`의 24구간·59케이스가 정확히 한 번씩 들어가요 · verify: `cargo test --locked --offline --test check_affected_selection_replay past_failure_shards_hold_every_range_once`
- AC-2 (REQ-2, REQ-3): 구간을 하나도 재검사하지 못한 묶음은 실패해요 · verify: `cargo test --locked --offline --test check_affected_selection_replay samples_a_shard_that_replays_nothing_fails`
- AC-3 (REQ-2, REQ-4): 8개 묶음이 모두 통과하고 출력에 구간 24줄(시간 포함)이 있어요 · verify: `cargo nextest run --locked --offline --profile slow --test check_affected_selection_replay`
- AC-4 (REQ-5): 필터 세 곳과 `slow-tests.txt`가 새 이름 8개와 맞아요 · verify: `cargo test --locked --offline --test check_affected_test_phases`
- AC-5 (REQ-5): 제한 시간·재시도·구간 파일·제품 코드가 그대로예요 · verify: `manual: git diff a843861f03 -- .config/nextest.toml은 이름과 success-output 줄만 바꾸고, past-failures.tsv·src/·Cargo.toml은 diff가 없어요`
- AC-6 (REQ-1): 가장 느린 묶음 시간을 나누기 전(81.1초)과 같은 조건에서 재어 부하와 함께 적어요 · verify: `manual: READY 노트에 두 시간과 부하`
- AC-7 (REQ-5): 수정 후 Linux land gate에서 8개 묶음이 모두 180초 안에 통과해요 · verify: `manual: 리더가 랜딩 때 land gate 로그에서 묶음별 시간을 읽어요`

## Scope

- write: `tests/check_affected_selection_replay.rs`, `.config/nextest.toml`, `tests/fixtures/selection-samples/slow-tests.txt`
- read-only: `tests/fixtures/selection-samples/past-failures.tsv`, `src/check_affected.rs`
- forbidden: `src/`, `Cargo.toml`, `.github/`

## Plan

1. 대응 테스트(AC-1)와 0건 보호 테스트(AC-2)를 먼저 써요
2. 구간 정렬·묶음 배정·묶음 판정을 함수로 빼고 묶음 테스트 8개를 만들어요
3. nextest 필터 세 곳의 옛 이름을 새 이름 8개로 바꾸고 slow 프로필에 `success-output` 줄을 더해요. `slow-tests.txt`도 같이 바꿔요(55줄 → 62줄)
4. 뮤턴트: 묶음 배정에서 구간 하나를 빼면 AC-1이, 0건 보호를 지우면 AC-2가 실패하는지 봐요
5. 시간 측정, `check affected --card`, READY

묶음 대응(구간 번호는 `(base, head)` 정렬 순서, 괄호는 케이스 수):

| 묶음 | 구간 번호 | 케이스 합 |
| --- | --- | --- |
| 0 | 0(4), 8(3), 16(3) | 10 |
| 1 | 1(4), 9(3), 17(1) | 8 |
| 2 | 2(1), 10(1), 18(2) | 4 |
| 3 | 3(3), 11(1), 19(4) | 8 |
| 4 | 4(6), 12(1), 20(2) | 9 |
| 5 | 5(1), 13(1), 21(1) | 3 |
| 6 | 6(1), 14(3), 22(6) | 10 |
| 7 | 7(4), 15(2), 23(1) | 7 |

전: 테스트 1개, 24구간, 59케이스. 후: 테스트 8개, 24구간, 59케이스.

## Risks

- 묶음이 nextest에서 동시에 돌면 전체 CPU 일은 그대로예요. 줄어드는 것은 테스트 하나의 시간이고, 180초 여유는 Linux 결과(AC-7)로만 확인돼요
- 구간 13(`eb6dd4708bf7`)과 17(`fe8f2c0e6d78`)의 head는 원격 브랜치나 태그에 없어서 GitHub 러너에서는 unreplayed일 거예요(로컬 참조로 확인했고 CI 로그로는 확인하지 않았어요). 두 구간은 묶음 5와 1에 따로 있어 그 묶음은 다른 2구간으로 통과해요
- 0건 보호가 묶음마다라 지금보다 엄해요. 한 묶음의 3구간이 모두 없는 clone은 실패해요

## Interview

- none: 리더의 카드 지시가 범위를 정해 따로 물은 것이 없었어요. 사용자의 선택은 리더 창에서 받은 rev 1 승인이에요(노트 15973).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 묶음을 slow 그룹에 남겨 제한 180초를 유지해요. 선례 99812e0f5a처럼 fast로 옮기면 제한이 300초로 느슨해져서 고르지 않았어요 | 리더 요청(제한을 늘리지 않음) | 필터에서 이름을 빼요 |
| D-2 | 묶음 8개, 묶음 안은 순서대로 한 호출씩 | 묶음 하나가 nextest 자리 하나만큼만 CPU를 써서 시간이 예측돼요. 구간 3개씩이면 unreplayed 2개가 한 묶음을 비우지 못해요 | 상수 하나와 이름 목록을 바꿔요 |
| D-3 | 0건 보호를 묶음마다 둬요 | 테스트 프로세스끼리 상태를 나누지 않고 "모두 unreplayed"를 잡아요 | 보호 호출을 지워요 |

## Result

코드 head `ad91c0aeb5`(base `a843861f03`)에서 이 Mac으로 확인한 결과예요(2026-12-22, 로그 `target/daniel/verify.log`, `green.log`, `mutants.log`). Linux에서는 실행하지 않았어요.

- AC-1 met: `past_failure_shards_hold_every_range_once` 1건 통과. 묶음 배정에서 구간 하나를 빼면 exit 101로 실패해요.
- AC-2 met: `samples_a_shard_that_replays_nothing_fails` 1건 통과. 0건 보호를 지우면 exit 101로 실패해요.
- AC-3 met: slow 프로필에서 8건 통과, 구간 기록 24줄, 묶음 8개 모두 `replayed=3 unreplayed=0`, 케이스 합 59.
- AC-4 met: `check_affected_test_phases` 13건 통과.
- AC-5 met: `.config/nextest.toml`은 테스트 이름 세 줄과 `success-output` 블록의 filter·주석만 바뀌었어요. `past-failures.tsv`, `src/`, `Cargo.toml`, `.github/`는 diff가 없어요.
- AC-6 met: 나누기 전 테스트 1개 81.1초(부하 평균 38~60). 나눈 뒤 가장 느린 묶음 34.7초(slow 프로필, 부하 평균 32→62, 전체 46.2초). 다른 테스트 파일 둘과 함께 돌린 기본 프로필에서는 41.7초(부하 평균 36→69). 부하가 같지 않으니 배율은 어림이에요.
- AC-7 not_run: Linux land gate에서 묶음별 시간은 랜딩 때 리더가 읽어요.
- 추가: `samples_a_shard_that_misses_a_failing_test_fails_and_names_it`는 빠진 실패 테스트를 이름으로 잡아요. 그 검사를 지우면 exit 101로 실패해요.
- 알려진 한계: 전체 CPU 일은 줄지 않았고 테스트 하나의 시간만 짧아졌어요. 구간 13·17의 head는 원격에 없어서 러너에서는 unreplayed일 것으로 봐요(CI 로그로 확인하지 않았어요). Windows에서는 실행하지 않았어요.
