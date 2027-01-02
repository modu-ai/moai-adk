---
id: SPEC-20261222-selection-single-pass
title: "테스트 선택이 테스트 본문을 한 번씩만 검색해요"
status: approved
revision: 1
created: 2026-12-22
approval: {by: user, at: 2026-12-22, basis: "승인 (Recommended)", digest: "sha256:dcdf81f8c78f04568aeece721c97d661fb0f335fdef13897644a75df6a92ee7e"}
---

# 테스트 선택이 테스트 본문을 한 번씩만 검색해요

## Intent

`moai check affected`가 테스트를 고를 때 같은 테스트 본문을 검색어마다 다시 훑어요. 본문마다 한 번만 훑고, 고르는 결과는 바꾸지 않아요.

### 잰 값 (이 Mac, 2026-12-22, 부하 평균 47~77, dev 빌드)

SPEC-20261222-selection-replay-shards를 쓰며 잰 값이에요. 이 SPEC을 쓰면서 새로 재지는 않았어요.

- card 호출 하나의 `sample` 6553표본 중 `choose_with_registry`가 5378(82%)이고, 맨 위 프레임은 부분 문자열 검색(`TwoWaySearcher`)이에요
- 그 안에서 `binary_rules`가 1286이에요(`declares_path` 689, `marked_for_source` 439)
- closure가 3단으로 겹친 곳이 2153이에요. 코드 모양으로는 바뀐 문자열 리터럴을 테스트 본문에서 찾는 `pins` 규칙이에요. 줄 번호로 확인하지 못한 추정이에요
- `names_path`가 337이에요
- git 24번과 `cargo nextest --version` 1번은 호출당 1.8초 이하예요
- 과거 실패 24구간의 card 호출 합은 CPU 95.6초, 실시간 351.8초예요
- 테스트 본문은 838파일, 21.7MB예요(2026-12-22 `tests/`)
- 참고: 한 구간에서 설치본 release(`4.2652.0-dev+1`, 소스 버전이 달라요)는 CPU 2.7초, 트리의 dev 빌드는 6.4초예요

### 되풀이되는 곳

| 곳 | 검색 | 지금 횟수 |
| --- | --- | --- |
| `select_card_with_registry`의 pins | 바뀐 문자열 리터럴 | 바뀐 src 파일 × 테스트 × 리터럴 |
| `select_card_with_registry`, `select_pick_in`의 경로 이름 규칙 | 바뀐 경로, 패키지 안 경로 | 경로 × 테스트 |
| `names_path`, `source_readers` | 모듈 경로, 폴더 모듈 | 경로 × 테스트 |
| `marked_for_source` | 모든 소스 표식 | 바뀐 src 파일 × 테스트 |
| `declares_path` | when-changed 선언 | 경로 × 테스트 |
| 넓은 경로를 미룰 수 없을 때 | card 선택 뒤 전체 선택을 다시 | 위 전부를 한 번 더 |

## Docs

none: 고르는 결과와 명령 모양이 같아요. 사용자가 보는 차이는 시간뿐이에요.

## Non-goals

- 선택 규칙, 카드·넓은 검사의 범위, 답의 필드 바꾸기
- 제한 시간 바꾸기
- `Cargo.toml`·`Cargo.lock` 바꾸기(새 의존성과 최적화 설정 모두)
- `read_facts`의 명령 이름 검색(`note_commands`), `merged` 계획의 레지스트리 검색, git 호출 줄이기
- 테스트 쪽에서 `--list`를 덜 부르게 바꾸기

## Requirements

- REQ-1: When `check affected`가 테스트를 고르면, the 선택 shall 고치기 전과 같은 답을 낸다(bare, `--lane`, `--card` 모두).
- REQ-2 (REQ-1): IF 전후 비교에서 다른 답이 하나라도 나오면, THEN the 레인 shall 랜딩을 요청하지 않고 원인을 고친다.
- REQ-3: When 선택이 바뀐 경로, 패키지 안 경로, 모듈 경로, 바뀐 문자열 리터럴을 테스트 본문에서 찾으면, the 선택 shall 한 프로세스에서 본문마다 한 번의 훑기로 모두 찾는다.
- REQ-4 (REQ-3): IF 규칙이 훑기에 넣지 않은 검색어를 물으면, THEN the 선택 shall 그 검색어를 그 자리에서 직접 검색해 옳게 답하고 직접 검색 횟수를 센다.
- REQ-5: When 선택이 테스트의 모든 소스 표식과 when-changed 선언을 읽으면, the 선택 shall 테스트 파일마다 한 번만 해석한다. · failure: none — 한 번 해석한 값을 다시 쓸 뿐이고 답이 같다는 것은 REQ-1이 지켜요
- REQ-6: The 선택 shall 표준 라이브러리만 써서 만든다.
- REQ-7: When 구현을 마치면, the 레인 shall 같은 구간과 비슷한 부하에서 전후 CPU 시간과 실시간을 dev·release 빌드로 재어 노트에 적는다.
- REQ-8 (REQ-7): IF dev 빌드의 CPU 시간 합이 줄지 않거나 release 빌드의 CPU 시간 합이 늘면, THEN the 레인 shall 변경을 되돌린다.

## Acceptance

- AC-1 (REQ-3): 훑기의 답이 `str::contains`와 같아요. 겹치는 검색어, 서로의 앞부분인 검색어, 한글, 빈 검색어, 본문 처음과 끝, 본문보다 긴 검색어, 씨앗을 고정해 만든 입력 1만 건 · verify: `cargo test --locked --offline --lib needles_answer_the_same_as_str_contains`
- AC-2 (REQ-3, REQ-5): 합성 테스트 집합에서 card(넓은 경로 포함)를 고르면 본문 훑기 수 = 본문 수, 직접 검색 0, 표식 해석 수 = 파일 수예요 · verify: `cargo test --locked --offline --lib selection_scans_each_body_once`
- AC-3 (REQ-3): 선택 규칙 함수가 본문을 직접 검색하면 실패해요(`include_str!`로 `check_affected.rs`를 읽어 확인해요) · verify: `cargo test --locked --offline --lib selection_rules_search_bodies_only_through_the_needle_set`
- AC-4 (REQ-4): 목록에서 뺀 검색어도 옳게 답하고 직접 검색 수가 1 늘어요 · verify: `cargo test --locked --offline --lib a_needle_outside_the_set_is_answered_and_counted`
- AC-5 (REQ-1, REQ-2): 전후 `--list` 답이 모든 비교 구간에서 byte 단위로 같아요 · verify: `manual: Plan의 비교 절차. 구간 수, 답 수, 다른 답 0, 전후 답 묶음의 sha256을 노트에 적어요`
- AC-6 (REQ-1): 비교가 규칙을 모두 밟았어요. 답에 한 번도 안 나온 선택 사유는 합성 단위 테스트가 덮어요 · verify: `manual: 사유별 등장 수 표를 노트에 적어요`
- AC-7 (REQ-1): 기존 선택 테스트가 통과해요 · verify: `cargo test --locked --offline --lib check_affected`
- AC-8 (REQ-1): 과거 실패 재검사가 통과해요 · verify: `cargo test --locked --offline --test check_affected_selection_replay`
- AC-9 (REQ-7, REQ-8): 전후 시간 표(구간별, 합)와 부하 · verify: `manual: 노트의 표. dev CPU 합은 줄고 release CPU 합은 늘지 않아요`
- AC-10 (REQ-6): 의존성과 빌드 설정이 그대로예요 · verify: `manual: git diff <base> -- Cargo.toml Cargo.lock 이 비어 있어요`

## Scope

- write: `src/check_affected.rs`, `src/check_affected/needles.rs`
- read-only: `tests/check_affected_selection_replay.rs`, `tests/fixtures/selection-samples/samples.tsv`, `tests/fixtures/selection-samples/past-failures.tsv`
- forbidden: `Cargo.toml`, `Cargo.lock`, `.config/nextest.toml`, `tests/fixtures/`

## Plan

시작 조건: SPEC-20261222-selection-replay-shards와 같은 묶음의 랜딩이 끝난 뒤의 NeXT tip에서 시작해요. `src/check_affected.rs`가 그 묶음에서 바뀌어요.

### 바꾸는 방법

1. `needles.rs`에 여러 검색어를 한 번에 찾는 훑기(Aho–Corasick)를 std로 만들어요
2. 고르기 전에 이번 호출이 물을 검색어를 모으고, 본문마다 한 번 훑어 "어느 검색어가 있는지"를 적어 둬요
3. 선택 규칙에서는 `t.text.contains(x)` **하나만** 그 기록 조회로 바꿔요. 줄 단위 조건, `names_path`의 경계 검사, `names_member`, 우선순위와 상한은 지금 코드를 그대로 둬요. 기록이 "있음"일 때만 지금의 줄·경계 검사가 돌아요
4. 표식과 선언은 파일마다 한 번 해석해요. `declares_path`는 "표식 뒤 문자열 집합에 경로가 있나", `marked_for_source`는 "표식과 같은 줄이 있나"예요
5. card 선택과 전체 선택이 한 호출에서 둘 다 돌 때 같은 기록을 써요. 공개 함수의 모양은 그대로 둬요

### 결과가 같다는 증명

바뀌는 것은 "본문에 이 검색어가 있나"의 답을 얻는 방법뿐이에요. 그래서 세 가지를 각각 보여요.

**(1) 훑기의 답 = `str::contains`**

- AC-1의 차분 테스트를 저장소에 남겨요. 경계 사례를 손으로 고르고, 작은 글자 집합에서 고정 씨앗으로 만든 본문·검색어 1만 건을 `str::contains`와 대조해요
- AC-4의 직접 검색 되돌림이 있어서, 검색어 목록에 빠진 것이 있어도 답은 틀리지 않고 느려질 뿐이에요. 빠진 것은 AC-2의 "직접 검색 0"이 잡아요

**(2) 한 번 해석한 표식 = 지금의 줄 조건**

- `lines().any(|l| l.strip_prefix(WHEN_CHANGED) == Some(path))`가 참이면 `contains(path)`도 참이라, 지금의 앞선 `contains` 검사는 걸러 내는 용도일 뿐이에요. 집합 조회는 같은 줄 조건을 미리 계산한 것이에요. `marked_for_source`도 같아요
- 선언이 여러 줄인 본문, 표식이 주석·문자열 안에 있는 본문, 줄 끝이 CRLF인 본문을 단위 테스트로 지금 함수와 대조해요

**(3) 저장소 전체에서 전후 답 비교(한 번)**

- 이전 바이너리는 시작 tip에서, 이후 바이너리는 변경 head에서 release로 빌드해 `target/<레인>/`에 둬요
- **둘 다 같은 워크트리, 같은 checkout에서 돌려요.** 목록은 작업 트리의 테스트를 읽으니 트리가 같아야 답을 비교할 수 있어요
- 구간: `past-failures.tsv`의 24구간, `samples.tsv`의 5구간, NeXT first-parent 최근 merge 100개(`M^1..M`)
- 구간마다 bare, `--lane`, `--card` 세 가지를 물어요(최대 387답 × 2)
- `jq -S .result`를 byte로 비교해요. 먼저 이전 바이너리를 두 번 돌려 같은지 봐요. 같은 바이너리끼리도 다른 필드가 있으면 이름과 이유를 적고 그 필드만 빼요. 그 밖의 필드는 하나도 빼지 않아요
- 비교 동안 NeXT와 워크트리를 움직이지 않아요. 움직였으면 처음부터 다시 해요
- **비교가 잡아낼 수 있는지 확인:** 훑기에서 검색어 하나를 일부러 버린 바이너리를 만들어 같은 비교를 돌리면 다른 답이 나와야 해요. 안 나오면 비교 구간을 늘려요
- **밟은 규칙 확인:** 답의 `card_picks[].by` 앞말(`units`, `module`, `area`, `pins`), `card_wide.reason`, `selection` 값별 등장 수를 표로 적어요. 0인 것은 합성 단위 테스트로 덮어요

### 되풀이가 돌아오면 실패하는 테스트

- AC-2: 훑기·직접 검색·표식 해석 횟수를 세어 정확한 수를 단언해요. 시간은 재지 않아요(부하에 흔들려요)
- AC-3: 누가 훑기를 거치지 않고 `text.contains`를 새로 쓰면 횟수에 안 잡혀요. 그래서 선택 규칙 함수의 소스에 그 호출이 없는지 따로 확인해요. 선택과 상관없는 검사 코드의 `contains`는 함수 이름으로 허용 목록에 적어요
- 뮤턴트: 훑기 대신 직접 검색하게 바꾸면 AC-2가, 규칙에 `text.contains`를 넣으면 AC-3이, 직접 검색 되돌림을 지우면 AC-4가 실패해야 해요

### 시간 측정 (구현 때)

- 24구간의 card 호출을 구간마다 이전·이후를 번갈아 돌려 부하 차이를 줄여요. `/usr/bin/time -p`로 CPU(user+sys)와 실시간, 부하 평균을 적어요
- dev(테스트가 쓰는 것)와 release(사용자가 쓰는 것) 둘 다 재요
- dev 빌드에서는 훑기 코드도 최적화되지 않아요. 21.7MB를 한 번 훑는 비용이 지금보다 작은지 먼저 3구간으로 확인하고, 아니면 알고리즘을 바꾸거나 그만둬요

## Risks

- dev 빌드에서 바이트마다 도는 훑기가 기대만큼 빠르지 않을 수 있어요. 효과는 아직 재지 않았어요. REQ-8대로 줄지 않으면 되돌려요
- 가장 큰 몫이 pins라는 것은 추정이에요. 구현 첫 단계에서 줄 번호가 나오는 프로파일로 확인해요
- 새 파일이 저장소 검사 목록(`test_tables` 단계)에 등록을 요구할 수 있어요. 요구하면 공유 파일 임대로 처리하고 알려요
- 전후 비교는 한 번 하는 증거예요. 그 뒤의 변경은 AC-1~AC-4와 기존 선택 테스트가 지켜요

## Interview

- none: 리더의 카드 지시가 범위를 정했어요. 승인은 리더가 사용자에게 여쭤요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 규칙은 그대로 두고 "본문에 있나"의 답만 바꿔요 | 증명할 범위가 가장 작아요 | 조회를 `contains`로 되돌려요 |
| D-2 | 표준 라이브러리로 만들어요 | 새 의존성은 `Cargo.toml` 변경이라 카드 범위 밖이에요 | 모듈을 지워요 |
| D-3 | 저장소 전체 비교는 한 번의 증거로 하고, 남는 테스트는 합성 입력만 써요 | 저장소를 훑는 테스트는 느리고 검사 목록 등록이 필요해요 | 테스트를 더해요 |
| D-4 | 성공 기준은 dev CPU 합 감소와 release CPU 합 비증가예요 | 테스트는 dev, 사용자는 release를 써요 | 리더나 사용자가 기준을 바꿔요 |

## Result

2027-01-02, 브랜치 `spec/selection-single-pass-20261222`, 시작점 `e243adcf4e`. 코드: `src/check_affected/needles.rs`(Aho–Corasick, std만), `src/check_affected.rs`의 선택 규칙 연결.

### 수용 기준

- AC-1: met — `needles_answer_the_same_as_str_contains` PASS (GitHub 카드 검사, head `95b9181c89`, Linux).
- AC-2: met — `selection_scans_each_body_once` PASS (같은 실행). 본문 훑기 8 = 본문 8, 직접 검색 0, 표식 해석 8, 본문 넘김 11(손으로 센 값과 같아요).
- AC-3: met — `selection_rules_search_bodies_only_through_the_needle_set` PASS (같은 실행).
- AC-4: met — `a_needle_outside_the_set_is_answered_and_counted` PASS (같은 실행).
- AC-5: met — 130구간 × bare·lane·card = 390답, 다른 답 0. 옛 바이너리를 두 번 돌려도 0. 답 묶음(파일별 sha256 목록)의 sha256은 전후 모두 `342ac5ad364b6ee2e70656d4a44888aab56ff543067a12d81648c8b91a5b12ac`. 구간: `past-failures.tsv` 25, `samples.tsv` 5, NeXT `5b80eed001`의 first-parent merge 100. 비교가 차이를 잡는지: 훑기 안에서 `src/` 검색어를 버린 바이너리는 앞 40구간 120답 중 78답이 달랐어요.
- AC-6: met — 아래 사유별 등장 수.
- AC-7: met — `check_affected::` 라이브러리 테스트 128개 PASS (GitHub 카드 검사, head `95b9181c89`). 로컬 `--lib check_affected`는 heavy slot 대기 중 취소해 not_run.
- AC-8: met — `check_affected_selection_replay` 16개 PASS (샤드 8개 포함, 같은 실행).
- AC-9: met — 아래 시간 표.
- AC-10: met — `git diff e243adcf4e HEAD -- Cargo.toml Cargo.lock .config/nextest.toml tests/fixtures` 출력 0줄.

### 사유별 등장 수 (AC-6, 새 바이너리의 card 답 130개)

| 값 | 수 |
| --- | --- |
| `card_picks[].by` 앞말: `units` / `module` / `pins` / `area` | 300 / 350 / 199 / 170 |
| `card_wide.reason`: `audit floor` / 없음 / `common settings` / `build settings` / `ledger storage` / `permission` | 70 / 55 / 2 / 1 / 1 / 1 |
| `selection`: bare `full`, lane `lane`, card `card` | 130, 130, 130 |

비교에 안 나온 `dependencies`, `area table`, `scan table`은 `tests/check_affected_*.rs`가 덮고, 같은 카드 검사에서 통과했어요.

### 시간 (AC-9, REQ-7·REQ-8, D-4)

`check affected --list --card`, `past-failures.tsv` 25구간, 구간마다 전후를 번갈아 3회, 중앙값의 합. 이 Mac, 1분 부하 28~151.

| 빌드 | CPU 전 → 후 (초) | 실시간 전 → 후 (초) |
| --- | --- | --- |
| dev | 62.02 → 25.60 | 71.64 → 30.31 |
| release | 30.75 → 13.84 | 46.28 → 21.75 |

- 25구간 중 24구간은 CPU가 줄었어요. `30abb0f64bdc..8f7e8e277182` 한 구간은 dev 0.82→0.91, release 0.45→0.46으로 조금 늘었어요. D-4는 합으로 판정해서 통과예요.
- 옛 바이너리: `e243adcf4e`에서 빌드(dev `382ad6a7…`, release `917669a4…`). 새 바이너리: `7e26f86497`의 선택 코드(dev `21743b3a…`, release `b56eb5e6…`). 그 뒤의 변경은 `mod tests` 안뿐이에요.

### 뮤턴트

| 뮤턴트 | 실패한 테스트 |
| --- | --- |
| 검색어를 훑기에 넣지 않아 직접 검색 | `selection_scans_each_body_once` |
| card 선택이 본문을 한 번 더 훑음 | `selection_scans_each_body_once` |
| 규칙에 `text.contains` 추가 | `selection_rules_search_bodies_only_through_the_needle_set` |
| 직접 검색 되돌림 삭제 | `a_needle_outside_the_set_is_answered_and_counted` |
| 표식의 줄 조건 삭제 | `marks_read_once_answer_as_the_line_rules` |
| 접미사 연결 삭제 | `needles_answer_the_same_as_str_contains` |

### 구현하며 정한 것

- REQ-3의 "한 프로세스에서 본문마다 한 번"은 선택 호출 한 번 단위로 읽었어요(리더 결정). 배치가 head마다 부르는 선택은 호출마다 다시 훑어요.
- 증명 (2)의 경계 사례(여러 선언, 주석·문자열 안의 표식, CRLF)는 `marks_read_once_answer_as_the_line_rules`가 옛 줄 조건과 대조해요.
- not_run: Windows·macOS의 테스트 실행, `windows_clippy`.
