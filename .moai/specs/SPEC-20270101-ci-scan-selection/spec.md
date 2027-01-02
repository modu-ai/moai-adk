---
id: SPEC-20270101-ci-scan-selection
title: "카드 검사는 바뀐 테스트 자신만 고르고, 놓친 고정 테스트는 더해요"
status: approved
revision: 1
created: 2027-01-01
branch: spec/ci-scan-selection-narrow-20270101
approval: {by: user, at: 2027-01-01, basis: "2027-01-01 사용자 선택, 리더 채팅", digest: "sha256:fff39a74e2b2ef38a953cb13b6ccc449edd48848cd04aa381f59db42481591eb"}
---

# 카드 검사는 바뀐 테스트 자신만 고르고, 놓친 고정 테스트는 더해요

## Intent

### 배경

- 카드 검사 대상이 중앙값 239개(남은 수신증 157건)예요. 원인의 하나가 `reads-*` 스캔이에요. 이 항목들의 `rules`는 구성 테스트 파일이라서, 테스트 하나를 고치면 같은 묶음의 테스트가 모두 붙어요.
- 반대로 덜 고르는 실패도 있어요(2026-12-28에 같은 부류로 랜딩이 두 번 막혔어요). 두 문제를 같은 표본으로 함께 고쳐요. 한쪽만 고치면 선택이 나빠졌는지 좋아졌는지 알 수 없어요.
- 검사 선택은 tier 2라서 **구현 전에 사용자 승인**이 필요해요.

### 지금 동작

NeXT `e08854c491`에서 읽었어요.

- 카드 모드의 스캔은 바뀐 경로가 `rules`에 있거나, 바뀐 `tests/` 파일이 `scope`에 들면 항목의 대상 전부를 붙여요(`src/check_affected.rs:1474-1481`). `src/` 변경은 `scope`로 붙지 않아요.
- 넓은 검사(랜딩, bare)는 `touched_by`와 `always` 표시로 고르는 다른 길이에요(`:837`). 이 SPEC은 그 길을 바꾸지 않아요.

### 전후 측정 (시뮬레이션)

방법: 버리는 로컬 클론(`target/leader/factory-20270101/replay-clone`)의 `tools/repo_scans.json`만 바꾸고, 설치된 moai 4.2652.2의 `check affected --card --list`를 전후에 실행했어요. `reads-*`의 `rules`에서 `tests/` 경로를 빼고, 아래 REQ-3의 읽는 테스트 5개를 `tests/` 범위의 새 항목으로 더했어요. 빌드와 테스트는 `not_run`이에요. 구현 코드가 아니라 표를 흉내 낸 것이라 결과가 구현과 다를 수 있어요.

표본 30개(과거 실패 24, 고정 표본 5, 실측 1):

| 값 | 전 | 후 |
| --- | --- | --- |
| 대상 수 합 | 9220 | 7457 (19% 감소) |
| 대상 수 중앙값 | 321 | 262 |
| 줄어든 범위 | | 16 / 30 |
| 빠진 대상 / 더해진 대상 (합) | | 1825 / 62 |

| 범위 | 전 | 후 | 빠짐 | 더함 | 넓은 검사 미룸 |
| --- | --- | --- | --- | --- | --- |
| `0babbe35666f..394603cf7395` | 413 | 416 | 0 | 3 | 예 |
| `0babbe35666f..72cc7996cf01` | 255 | 100 | 156 | 1 | 예 |
| `0babbe35666f..9e0208e15a73` | 270 | 274 | 0 | 4 | 예 |
| `12dab143c919..b51f013acdbf` | 276 | 191 | 88 | 3 | 예 |
| `24dceb4e2b04..cec7d816340b` | 216 | 135 | 85 | 4 | 아니요 |
| `30abb0f64bdc..8f7e8e277182` | 23 | 28 | 0 | 5 | 아니요 |
| `34d87870dca5..4c2f3520f0d5` | 438 | 316 | 124 | 2 | 예 |
| `3dfd96b7d8bf..68486410a434` | 387 | 286 | 104 | 3 | 예 |
| `4ddb7c9c3166..a7b697308543` | 313 | 189 | 124 | 0 | 예 |
| `4ddb7c9c3166..e4f6f41e72c0` | 364 | 251 | 113 | 0 | 예 |
| `59ac3344cdd2..29677437a8b4` | 364 | 251 | 113 | 0 | 예 |
| `61c0a54b80^..61c0a54b80` | 62 | 65 | 1 | 4 | 예 |
| `6559535dba4b..b00679fadd62` | 364 | 367 | 0 | 3 | 예 |
| `6cad7033d6bf..eb6dd4708bf7` | 343 | 348 | 0 | 5 | 예 |
| `91140308de05..58ddfeb91ef1` | 321 | 135 | 186 | 0 | 아니요 |
| `adb80e04228b..f08e012f12c9` | 462 | 466 | 0 | 4 | 아니요 |
| `b175f6968baa..ac9fa3d42a96` | 302 | 306 | 0 | 4 | 예 |
| `bb82db17497c..1235183b4887` | 301 | 163 | 141 | 3 | 아니요 |
| `c99df246a138..76e301d82626` | 321 | 325 | 0 | 4 | 예 |
| `dac6004d167e..fe8f2c0e6d78` | 409 | 283 | 126 | 0 | 아니요 |
| `dbc09e87a59f..42ed19eb3378` | 371 | 375 | 0 | 4 | 예 |
| `df2cffd593b4..17c6b6f00a04` | 227 | 230 | 0 | 3 | 아니요 |
| `e859eae70043..298cd260adb0` | 464 | 360 | 104 | 0 | 예 |
| `e859eae70043..694852536f41` | 464 | 359 | 105 | 0 | 예 |
| `e9c6b93400f6..a46a4e0e95b8` | 315 | 186 | 129 | 0 | 아니요 |
| `e9c6b93400f6..ff705ccfcd5c` | 337 | 211 | 126 | 0 | 아니요 |
| `f31168d005^..f31168d005` | 283 | 286 | 0 | 3 | 아니요 |

표에 없는 4개 범위는 전후가 같아요.

**빠진 대상의 설명**: 빠진 이름은 모두 `reads-*`의 `test_targets`에 있는 테스트이거나, 그 항목의 `card` 대상 때문에 딸려 온 `tests/card/` 모듈(30개 이름)이에요. 그 밖의 이름은 없어요. 더해진 이름은 읽는 테스트 5개예요.

**과거 실패 59행**: 카드 목록만으로 보면 전과 후가 똑같이 2행(`lane_screen_cli`, 범위 `4ddb…e4f6`·`59ac…2967`)을 고르지 않아요. 두 범위는 넓은 검사를 미루는 범위이고 넓은 목록에는 들어 있어요(확인함). 읽는 테스트를 보강하지 **않으면** `e9c6b93400f6..a46a4e0e95b8`의 `test_home_guard`가 새로 빠져요. REQ-3이 필요한 이유예요.

시간 절감은 재지 않았어요.

### 덜 고르는 두 사례

범위 `a85654202718..{ea8225ea3cd6, 6a4b61481536}`, 지금 표와 새 표의 `--list`:

| 사례 | 기대 테스트 | 지금 | 새 규칙 | 판단 |
| --- | --- | --- | --- | --- |
| 1차 | `test_switch_release_scan` | 안 고름 | 안 고름 | 재현됨. REQ-4가 고쳐요 |
| 2차 | `launcher_glm_key_file` | 고름 | 고름 | 이 범위로는 재현 안 됨. 실패한 실행의 정확한 범위를 구현 때 다시 확인해요 |

## Docs

카드 검사에서 테스트 파일만 바뀌어 읽기 묶음에 닿으면 그 테스트만 실행해요. 조건을 하나라도 벗어나면 지금처럼 묶음 전체를 실행해요. 랜딩과 bare의 넓은 검사는 달라지지 않아요.

## Non-goals

- 랜딩 관문, bare, `--lane`의 선택은 바꾸지 않아요.
- `reads-*`가 아닌 스캔 항목의 규칙은 바꾸지 않아요.
- 테스트가 여는 파일을 실행 중에 추적하지 않아요.

## Requirements

- REQ-1: While the pick is the card set, WHEN every changed path that hits a `reads-` scan entry is a test target file of the tree (`tests/<name>.rs` or `tests/<area>/<name>.rs`) that exists at the head, the selection shall take the changed tests themselves and not the entry's other targets.
- REQ-2 (REQ-1): IF any hitting path is something else (a non-test rule file, a file under `tests/common/` or `tests/fixtures/`, a file that a test includes as a module, a deleted or renamed test, or a `scope` hit), THEN the entry shall add all of its targets as before.
- REQ-3: WHEN a `tests/**/*.rs` path changes, the card set shall hold every test that reads the repository's test sources; today these include `spawn_cap_test`, `style_banner_scan`, `test_home_guard`, `worktree_report` and `card/release_ci_v4`, which no `tests/` scope covers now.
- REQ-4: WHEN a changed `src/` file adds a line naming a `MOAI_TEST_` variable, the card set shall hold `test_switch_release_scan`. · failure: none — it only adds a target to the selection
- REQ-5: The selection table shall link each source file whose run result an integration test pins to that test, starting with the two cases above.
- REQ-6 (REQ-3): IF a test file reads the repository's test sources and no scan entry selects it on a `tests/` change, THEN `repo_scans_table` shall fail and name the file and the fix.
- REQ-7: The wide, lane and bare selections of the sample ranges shall be the same before and after.

## Acceptance

- AC-1 (REQ-1, REQ-2): fixture entries show one member selected alone, and each excluded case selects the whole entry · verify: `cargo nextest run --locked --offline --test check_affected_card_select`
- AC-2 (REQ-1, REQ-5): the replay of the recorded past failures omits no test · verify: `cargo nextest run --locked --offline --test check_affected_selection_replay`
- AC-3 (REQ-3, REQ-6): the five readers are selected on a change of one test file, and a planted reader without an entry fails the table test · verify: `cargo nextest run --locked --offline --test repo_scans_table`
- AC-4 (REQ-4): a fixture diff that adds a `MOAI_TEST_` name selects the scan, and one without it does not change the selection · verify: `cargo nextest run --locked --offline --test check_affected_card_select`
- AC-5 (REQ-7): for the 30 ranges the non-card `--list` answers hold the same `rust_targets` before and after · verify: both lists and their diff quoted in the READY note
- AC-6 (REQ-1): the before and after counts of the 30 ranges, each removed name's reason, and the test time of one real card check on the same head are in Result · verify: the Result table

## Scope

- write: `src/check_affected.rs`, `tools/repo_scans.json`, `tests/check_affected_card_select.rs`, `tests/repo_scans_table.rs`, `tests/fixtures/selection-samples/*`, `src/card/land/batch.rs`, `tests/card/card_land_batch_cli.rs`, `src/ops/check.rs`
- read-only: `src/card/land/*`, `.github/workflows/*`
- forbidden: changing what the landing or bare check selects; removing an assertion of a selection test

## Plan

1. 덜 고르는 쪽을 먼저 고쳐요(AC-2, 4). 선택이 늘기만 해요.
2. 읽는 테스트 보강과 표 검사(AC-3). 이것도 늘기만 해요.
3. 바뀐 테스트만 고르는 규칙(AC-1, 5, 6). 줄이는 변경은 1·2가 랜딩된 뒤에 해요.

## Risks

- 읽는 테스트는 글자 검색(`join("tests")`, `ls-files` 등)으로 구성 테스트에서 찾았어요. `tests/common/` 도우미나 계산한 경로로 읽는 것은 놓칠 수 있어요. REQ-6의 표 검사도 글자 검색이에요.
- 놓친 실패는 랜딩의 넓은 검사가 잡아요. 그러면 랜딩이 한 번 막혀요. 좁은 통과 뒤의 전체 실패를 기록하는 작업이 있으면 셀 수 있지만, 그 작업은 이번 판에 없어요.
- `tools/repo_scans.json`을 늘기만 하지 않게 고치면 그 범위의 카드 검사는 전체를 돌려요.
- `--list`는 head 트리가 아니라 지금 checkout의 테스트 파일을 읽어요. 과거 범위의 수는 "지금 도구가 그 범위를 고르는 수"예요.

## Interview

- Q1: D-1~D-3의 기본값으로 진행할지 → A: 아직 답을 받지 않았어요.

## Decisions

| Id | Decision | Options and default | Basis |
| --- | --- | --- | --- |
| D-1 | 맡을 카드 | **A 덜 고르는 문제를 맡은 기존 카드의 범위를 넓혀 둘 다 맡겨요(기본값)** / B 줄이는 쪽은 보류 | 같은 선택 코드와 같은 표본이에요. 새 카드는 만들지 않아요 |
| D-2 | 규칙을 거는 대상 | **A 이름이 `reads-`인 항목(기본값)** / B 항목에 선언 필드를 더해요 | A는 표 형식을 바꾸지 않아요 |
| D-3 | 순서 | **A 늘리는 변경을 먼저 랜딩하고 줄이는 변경을 다음에(기본값)** / B 한 head로 | A는 실패 원인을 가를 수 있어요 |

`SPEC-20261231-project-check-contract`의 Non-goals는 "Rust 저장소의 지금 선택 규칙은 바꾸지 않아요"예요. 이 원고는 그 승인 범위 밖이에요.

## Result

### 첫 head: 늘리기 (REQ-3~6)

- `tools/repo_scans.json`에 최상위 키 `card_links`를 더했어요. 카드 선택만 읽어요. 랜딩·레인·전체 선택은 `scans`만 읽어서 REQ-7과 Scope의 forbidden을 지켜요. REQ-6의 "scan entry"는 이 행까지 포함해 읽었어요(리더 결정, 노트 16357).
  - `test-source-readers`: `tests/**/*.rs`가 바뀌면 `check_affected_test_phases`, `manifest_merge_driver_cli`, `release_ci_v4`, `spawn_cap_test`, `style_banner_scan`, `test_home_guard`, `worktree_report`를 골라요. `manifest_merge_driver_cli`는 추적 파일 전체를 읽어서 원고의 다섯 개와 `check_affected_test_phases` 밖에 더 찾은 일곱 번째예요.
  - `glm-session-variables`: `src/session.rs`가 바뀌면 `launcher_glm_key_file`을 골라요.
- REQ-4: 표의 `test-switches` 행이 `added: ["MOAI_TEST_"]`를 적고, 바뀐 `src/` 파일의 더해진 줄에 그 글자가 있으면 `test_switch_release_scan`을 골라요. 따옴표 안 문자열의 길이(12자)와 상관없이 줄 전체를 봐요. 표식을 `src` 상수로 두면 릴리스 코드의 테스트 스위치 표기가 돼서 같은 스캔에 걸려요(첫 GitHub 실행이 잡았어요). 그래서 표의 데이터로 뒀어요.
- REQ-6: `repo_scans_table`이 `CARGO_MANIFEST_DIR`와 함께 `join("tests")`, `"src", "tests"`, `["ls-files"` 같은 글자를 쓰는 테스트를 찾아요. 임시 프로젝트나 다른 폴더만 읽는 8개는 파일마다 이유를 `TEST_SOURCE_EXEMPT`에 적었어요. 저장소 루트를 도우미나 작업 폴더로 얻는 읽기는 찾지 못해요.

### 2차 사례에서 이 SPEC이 고치지 않는 것

`src/session.rs` → `launcher_glm_key_file` 연결은 카드 선택에만 있어요. 전체(bare)·랜딩 선택은 지금도 이 테스트를 고르지 않아요. AC-2의 재생은 카드 선택이 못 좁힌 범위를 전체 목록으로 확인해서, 이 사례를 `past-failures.tsv`에 넣으면 실패해요. 그래서 넣지 않았고, 이 사례는 `check_affected_card_select`의 픽스처로만 확인해요. AC-2가 이 구멍까지 확인한 것은 아니에요.

1차 사례 행(`a85654202718..ea8225ea3cd6`)도 AC-2에서는 전체 목록으로 확인돼요(`src/key_vault.rs`가 audit floor). 카드 선택 쪽 동작은 AC-4의 픽스처가 확인해요.

### 카드 선택 규칙 버전

- `card_rule=2`를 `card_rule=3`으로 올렸어요(리더 결정, 노트 16374의 답). 카드 선택이 넓어졌는데 번호가 같으면, 랜딩이 예전 바이너리의 체크 결과를 돌지 않은 테스트까지 덮은 것으로 세요. SPEC-20261213-common-word-cap REQ-9의 `card_rule=2`는 이 head부터 `card_rule=3`이에요. 랜딩이 고르는 규칙은 바꾸지 않았어요.
- Scope에 `src/card/land/batch.rs`, `tests/card/card_land_batch_cli.rs`, `src/ops/check.rs`를 더했어요(리더 승인). 바꾼 것은 버전 글자, 도움말 한 단어, 주석 두 곳이고 단언은 그대로예요. 새 테스트 `a_card_receipt_of_the_earlier_rule_is_not_counted`를 따로 더했어요.
- 비용: 새 바이너리를 설치한 뒤에는 `card_rule=2` 체크 결과(설치 전에 제출하고 아직 랜딩되지 않은 head)를 랜딩이 한 번 더 돌릴 수 있어요.
- 둘째 head(좁히기)에서 선택이 또 바뀌면 번호를 다시 올려요.
- `card_rule=2`가 남은 곳: 새 테스트의 의도한 값, 버전 단어를 읽지 않는 예시 줄(`src/card/ready_receipt.rs`, `src/card/ready_receipt_docs.rs`, `tests/card/card_docs_receipt_cli.rs`), 앞선 SPEC 문서 세 개예요.

### 인수 기준

아래 `met`은 적힌 verify 명령을 이 Mac에서 그대로 돌린 것이 아니라, 같은 테스트를 GitHub의 nextest로 돌린 결과예요(2027-01-02, 카드 검사 실행 53248194990, Linux, head `c1099f2261c3`, `result=PASS`).

- AC-1: not_run — 좁히기(둘째 head)의 기준이에요. 이 head에는 그 변경이 없어요.
- AC-2: met — 실행 53248194990의 nextest에서 `check_affected_selection_replay` 16/16 통과. 적힌 명령을 그대로 돌린 것이 아니라 같은 테스트를 GitHub의 nextest로 돌린 결과예요. 위 "2차 사례" 구멍은 이 재생이 확인하지 않아요.
- AC-3: met — 실행 53248194990의 nextest에서 `repo_scans_table` 39/39 통과. 적힌 명령을 그대로 돌린 것이 아니라 같은 테스트를 GitHub의 nextest로 돌린 결과예요.
- AC-4: met — 실행 53248194990의 nextest에서 `check_affected_card_select` 12/12 통과. 적힌 명령을 그대로 돌린 것이 아니라 같은 테스트를 GitHub의 nextest로 돌린 결과예요.
- AC-5: 이 head 시점에는 not_run이었어요. 아래 "첫 head의 AC-5"에서 쟀어요.
- AC-6: not_run — 좁히기 뒤의 기준이에요. 30개 범위의 전후 수치가 없어요.

### 검증

- 구현 전: `check_affected_card_select`와 `repo_scans_table` 50개 중 새 테스트 5개 실패, 45개 통과.
- 첫 GitHub 카드 검사(head `1b517e2f25b1`, 실행 53180172696): 실패. 8370개 중 8369개 통과, `test_switch_release_scan` 1개 실패(위 REQ-4의 원인).
- 수정한 head `e243adcf4e`의 GitHub 카드 검사(실행 53183235020): result=PASS, windows_clippy=not_run.
- 뮤턴트 9개: 실행 53226956233, 53227607401, 53229262002에서 각각 의도한 테스트가 실패(노트 16431).
- `not_run`: 적힌 verify 명령의 로컬 실행, 30개 범위 비교, 이 head의 `test_switch_release_scan`.

### 둘째 head: 좁히기 (REQ-1, 2)

- `src/check_affected.rs`: 카드 선택에서 `reads-` 항목에 걸린 경로가 모두 "혼자 서는" 테스트 파일이면 그 항목의 대상을 더하지 않아요. 바뀐 테스트 자신은 원래 규칙이 이미 골라요. 랜딩·레인·전체 선택은 바꾸지 않았어요.
- 혼자 서는 파일: head에 있는 `tests/<name>.rs` 또는 `tests/<area>/<name>.rs`이고, 다른 테스트가 `mod` 줄로 선언하거나, `"<name>.rs"` 글자나 자기 폴더 기준 상대 경로(`include_str!`, `#[path]`)로 읽거나, 같은 area의 모듈이 `crate::`·`super::`·`<name>::`로 쓰지 않는 파일이에요. 하나라도 걸리면 지금처럼 항목 전체를 붙여요.
- REQ-2의 "걸림"은 카드 선택의 지금 판정 그대로예요: `rules` 일치, 또는 `tests/` 안의 `scope`. `src/` 같은 `tests/` 밖의 scope 경로는 원래 걸림이 아니에요. 그래서 읽는 테스트와 `src/`를 함께 바꾸면, 앞에서는 항목 전체가 붙었지만 이제 바뀐 테스트만 붙어요. 승인 때의 모의 실행과 같은 읽기예요.
- 글자 검색의 한계: 이름을 계산해서 여는 읽기는 찾지 못해요. 그때는 랜딩의 넓은 검사가 잡아요.
- `card_rule=3`을 `card_rule=4`로 올렸어요. 바꾼 것은 버전 글자와 주석이고 단언은 그대로예요.
- `moai check affected --help`: `--card`가 전체 세트로 돌아가는 조건(area 표가 없거나 scan 표를 못 읽음)을 덧붙였어요(리더 요청).
- 새 브랜치 이름이 SPEC id와 달라 frontmatter에 `branch:` 줄을 더했어요. `approval_digest`는 그대로예요.

#### 첫 head에서 놓친 읽는 테스트 (REQ-3, 6)

- `check_affected_selection`과 `check_affected_selection_replay`는 `read_facts(...)`로 저장소의 실제 테스트 소스를 읽는데 `test-source-readers` 행에 없었어요. `repo_scans_table`이 `read_facts(` 표식을 몰랐기 때문이에요. 표식을 더해 두 이름이 나오는 실패를 확인한 뒤, 행에 두 이름을 더했어요.
- 효과: 테스트가 바뀐 30개 범위 중 28개에서 `check_affected_selection`이 8번, `check_affected_selection_replay`가 16번 더 붙어요(아래 표의 "더함" 24개).
- 좁히기로 빠지는 이름을 따로 재확인했어요. 저장소의 실제 `tests/`를 읽는 것은 `check_affected_selection` 1개였고, 위 행에 들어가서 빠지지 않아요.

#### 30개 범위 전후 (before `fa786eee77`, after `c2ecc9139f`)

방법: before는 `fa786eee77` 체크아웃과 그 바이너리, after는 `c2ecc9139f` 체크아웃과 그 바이너리로 `check affected --list`를 돌렸어요. 범위의 수는 "지금 도구가 그 범위를 고르는 수"예요. 이름은 `rust_targets`와 test 단계의 `--test` 대상을 합친 것이에요.

| 선택 | before | after | 다른 범위 |
| --- | --- | --- | --- |
| card | 9353 | 7549 | 16개가 줄고, 빠짐 1828(이름 213개), 더함 24(이름 2개) |
| bare | 10037 | 10037 | 0 / 30 |
| lane | 8368 | 8368 | 0 / 30 |

같은 head 체크아웃에 두 바이너리를 돌려 코드 효과만 봐도 card는 빠짐 1828, 더함 0이고 bare·lane은 30/30 같아요. 테스트 표를 바꾼 효과(+24)는 체크아웃 쪽에서 와요.

card 범위별:

| 범위 | before | after | 빠짐 | 더함 |
| --- | --- | --- | --- | --- |
| `009ccb6557^..009ccb6557` | 28 | 28 | 0 | 0 |
| `0babbe35666f..394603cf7395` | 418 | 418 | 0 | 0 |
| `0babbe35666f..72cc7996cf01` | 258 | 103 | 157 | 2 |
| `0babbe35666f..9e0208e15a73` | 275 | 277 | 0 | 2 |
| `12dab143c919..b51f013acdbf` | 282 | 195 | 89 | 2 |
| `24dceb4e2b04..cec7d816340b` | 223 | 138 | 87 | 2 |
| `25496553010b..3e56962a1b00` | 501 | 501 | 0 | 0 |
| `30abb0f64bdc..8f7e8e277182` | 29 | 31 | 0 | 2 |
| `34d87870dca5..4c2f3520f0d5` | 443 | 318 | 125 | 0 |
| `3dfd96b7d8bf..68486410a434` | 397 | 295 | 104 | 2 |
| `4ddb7c9c3166..a7b697308543` | 315 | 192 | 123 | 0 |
| `4ddb7c9c3166..e4f6f41e72c0` | 366 | 254 | 112 | 0 |
| `59ac3344cdd2..29677437a8b4` | 366 | 254 | 112 | 0 |
| `5ada30cc6f^..5ada30cc6f` | 28 | 28 | 0 | 0 |
| `61c0a54b80^..61c0a54b80` | 68 | 69 | 1 | 2 |
| `6559535dba4b..b00679fadd62` | 369 | 369 | 0 | 0 |
| `6cad7033d6bf..eb6dd4708bf7` | 352 | 353 | 0 | 1 |
| `91140308de05..58ddfeb91ef1` | 323 | 139 | 185 | 1 |
| `adb80e04228b..f08e012f12c9` | 468 | 470 | 0 | 2 |
| `b175f6968baa..ac9fa3d42a96` | 308 | 308 | 0 | 0 |
| `bb82db17497c..1235183b4887` | 309 | 167 | 143 | 1 |
| `c99df246a138..76e301d82626` | 326 | 326 | 0 | 0 |
| `dac6004d167e..fe8f2c0e6d78` | 411 | 286 | 126 | 1 |
| `dbc09e87a59f..42ed19eb3378` | 377 | 377 | 0 | 0 |
| `df2cffd593b4..17c6b6f00a04` | 231 | 231 | 0 | 0 |
| `e859eae70043..298cd260adb0` | 469 | 366 | 104 | 1 |
| `e859eae70043..694852536f41` | 469 | 365 | 105 | 1 |
| `e9c6b93400f6..a46a4e0e95b8` | 317 | 189 | 129 | 1 |
| `e9c6b93400f6..ff705ccfcd5c` | 339 | 214 | 126 | 1 |
| `f31168d005^..f31168d005` | 288 | 288 | 0 | 0 |

#### 빠진 이름의 이유

빠진 213개는 모두, 바뀐 테스트만 걸린 `reads-` 항목의 `test_targets`에 적힌 테스트이거나, `reads-release-glibc-baseline`·`reads-release-rehearsal`의 `card` 대상 때문에 딸려 온 `tests/card/` 모듈이에요. 그 범위에서 그 테스트 자신은 바뀌지 않았어요. 아래 표의 첫 칸은 그 이름을 적은 항목(`reads-`를 뺀 이름)이에요. 승인 때 모의 실행의 214개에서 `check_affected_selection` 1개를 뺀 집합과 같아요.

| 항목 | 수 | 이름 |
| --- | --- | --- |
| skills | 74 | `agents_flat_ownership`, `agents_home_cli`, `audit_scratch_rule`, `audit_text_facts`, `base_agents_discovery_record`, `base_agents_nested`, `build_number_texts`, `claude_code_cli`, `code_atlas_reference`, `desktop_folder_rules_cli`, `destructive_ops_guidance`, `e2e_host_fixture`, `exe_link_cli`, `flow_name_scan`, `generation_request_record`, `go_local_reference_cli`, `go_mcp_cli`, `home_retire_cli`, `home_routing_cli`, `home_routing_rules`, `home_style_cli`, `home_write_cli`, `host_home_cli`, `interview_nextflow_checks`, `lane_evict_docs`, `lane_limit_resume_cli`, `lane_rules_2401`, `lane_rules_2836`, `lane_rules_2879`, `lane_team_names`, `leader_contract_text`, `leader_route`, `mode_cards_53`, `mode_workflow_steps`, `models_revert_cli`, `orca_alignment`, `orca_claude_config_dir`, `participation_cli`, `plan_output_sections`, `project_ci_interview_skill`, `project_decide_model`, `project_harness_step`, `project_interview_minimal`, `project_team_mode`, `question_bank_hosts`, `question_route_window`, `revert_twice_cli`, `review_check_cli`, `run_sync_text`, `self_audit_cli`, `session_live_lanes_cli`, `skill_generalization_scan`, `skill_structure`, `ui_korean_terminal_cli`, `ui_summary_terminal_cli`, `update_adopt_cli`, `update_always_asks`, `update_cleanup_cli`, `update_closing_commit`, `update_conflict_baseline_cli`, `update_conflict_replace_cli`, `update_flat_agents_tty`, `update_git_hooks_cli`, `update_headver`, `update_home_layer_cli`, `update_keys_cli`, `update_route`, `update_run_receipt_cli`, `update_screen_words_cli`, `update_user_layer_cli`, `versioning_release_texts`, `workflow_size_budget`, `worktree_include_guard`, `worktree_new_cli` |
| release-glibc-baseline release-rehearsal (card 모듈) | 30 | `board_bundle_link_cli`, `card_criterion_add_cli`, `card_finish_cli`, `card_generated_scope`, `card_guard_cli`, `card_hold_gate_cli`, `card_leader_release_cli`, `card_line_lease_cli`, `card_ready_leftovers_cli`, `card_rescue_skill_text`, `card_scope_widen_cli`, `card_timeline_cli`, `claim_verify_flags_2838`, `decision_append_cli`, `followup_per_spec_rules`, `github_cli`, `github_product_templates`, `github_repo_settings`, `github_workflow_rules`, `github_yaml_read`, `labels_check`, `labels_sync`, `ledger_recover`, `recurring_problems_rule`, `release_branch_version`, `release_pr_three_os`, `release_suite`, `trailer_check_cli`, `trailer_paragraph_guard_cli`, `verified_trailer_in_use_cli` |
| shipped-files skills | 8 | `agent_delegation_text`, `base_agent_contract`, `bin_names_signature_cli`, `core_rules_2876`, `file_places_text`, `html_report_skill`, `self_install_cli`, `self_package_cli` |
| skills src | 7 | `agent_defs_package`, `codex_home_update_removed`, `generic_flow_questions`, `project_harness_label`, `project_next_flow_setup`, `project_preview_order`, `project_worktree_move_choice` |
| root-files | 7 | `bin_test_once`, `boundary_repro`, `host_small_fixes_cli`, `profile_debug_info`, `review_md_repo`, `run_verify`, `worktree_include_copy` |
| shipped-files | 6 | `bundle_user_assets_cli`, `install_ps1_text_cli`, `install_ps1_windows_cli`, `launcher_reads_models`, `omp_launcher_removed`, `optional_browser_refs_cli` |
| root-files skills | 6 | `claude_md_home_cli`, `lane_completion_handshake`, `project_lsp_plugins_cli`, `spec_branch_name_first`, `token_rules_text`, `update_hooks_cli` |
| moai-state skills | 5 | `codex_question_tool`, `project_harness_namespace`, `skill_entry_order`, `spec_cli`, `update_switch_cli` |
| docs | 5 | `glm_alias_model`, `improve_note_cli`, `integration_guard_repoint`, `launcher_role_flags`, `launcher_settings_receipt` |
| docs root-files skills | 5 | `bundle_body_cli`, `bundle_build_cli`, `bundle_verify_cli`, `lane_next_rules`, `repo_small_mismatches` |
| docs skills | 4 | `lane_run_cli`, `report_rules_core`, `skill_text_fixtures`, `spec_approval_digest` |
| tools | 3 | `atlas_three_arm`, `search_atlas`, `skill_text_citations` |
| src | 3 | `help_text_names_moai`, `hook_bash_boundary_cli`, `hook_write_boundary_cli` |
| moai-state | 3 | `launcher_autocompact`, `switch_script_v2`, `update_switch_layer` |
| skills src tools | 2 | `gate_collect`, `test_weakening` |
| moai-state root-files src | 2 | `profile_apply_engine`, `worktree_cli` |
| moai-state root-files skills | 2 | `home_style_ownership_cli`, `project_flow_closing` |
| docs src tools | 2 | `check_affected_modes_cli`, `cli_text_citations` |
| docs root-files | 2 | `improve_plan_cli`, `key_names_cli` |
| workflow-ci-steps build-script-watch | 1 | `build_commit_cli` |
| src tools | 1 | `review_names_floor` |
| skills docs-site-links | 1 | `integration_guard_modes` |
| shipped-files workflow-ci-steps | 1 | `install_archive_cli` |
| shipped-files tools | 1 | `audit_gate_cli` |
| shipped-files skills src | 1 | `orca_optional_3005` |
| root-files tools | 1 | `heavy_slot_cli` |
| root-files src | 1 | `atlas_query_cli` |
| root-files skills tools | 1 | `review_checklist_cli` |
| root-files skills src | 1 | `e2e_temp_home_cli` |
| root-files skills improve-workflow | 1 | `source_manifest_facts` |
| root-files shipped-files | 1 | `agents_choices_step_cli` |
| root-files shipped-files skills tools | 1 | `protected_paths_one_list` |
| root-files build-script-watch | 1 | `windows_build_config` |
| moai-state skills src | 1 | `retired_hosts_layer` |
| moai-state shipped-files src | 1 | `git_hooks_cli` |
| moai-state root-files | 1 | `eval_cli` |
| install-script | 1 | `home_fresh_install_cli` |
| install-script root-files shipped-files | 1 | `docs_installer_paths` |
| improve-workflow | 1 | `improve_apply_cli` |
| gitignore-docs-anchor | 1 | `gitignore_docs_anchor` |
| gitignore-block-cli | 1 | `gitignore_block_cli` |
| docs-site-repo-info | 1 | `docs_site_repo_info` |
| docs-site-links | 1 | `docs_site_rules` |
| docs src | 1 | `hot_file_ops_merge` |
| docs skills src | 1 | `worktree_place_cli` |
| docs skills src tools | 1 | `repo_scans_cli` |
| docs shipped-files | 1 | `integration_guard_install` |
| docs shipped-files src | 1 | `retired_host_words` |
| docs shipped-files skills improve-workflow src | 1 | `next_flow_skill_scan` |
| docs shipped-files skills docs-site-links | 1 | `sdd_guidance` |
| docs root-files tools | 1 | `check_pipeline_config` |
| docs root-files shipped-files | 1 | `launcher_retire_role_flags` |
| docs moai-state | 1 | `ops_table_gen_cli` |
| docs moai-state src | 1 | `project_layer_follow_ups` |
| docs moai-state root-files shipped-files skills | 1 | `repo_claude_md` |
| docs moai-state root-files shipped-files skills src | 1 | `product_cli` |

#### 랜딩 쪽 검사

빠진 1828개는 모두 같은 범위의 bare 선택에 들어 있어요. 카드 결과가 덮지 않는 만큼 랜딩(배치의 join 검사)이 그 대상을 돌려요. 랜딩 쪽 시간은 재지 않았어요.

#### 테스트 시간

- 카드 검사(GitHub 실행 53287138194, Linux, head `d4add000ba`, 대상 156개): test 단계 415초(scan 9, first_fast 124, first_slow 3, fast 218, slow 61초, 3084개 모두 통과), 실행 전체 887초.
- `check_affected_selection_replay` 16개(이 Mac, heavy slot): 부하 29~42에서 16.8초, 부하 53~69에서 40.6초.

#### 첫 head의 AC-5 (늘리기, base `2cb571e7ee`, head `e243adcf4e`)

- 같은 head 체크아웃에 두 바이너리: bare와 lane 30/30 같아요.
- 문구대로(체크아웃과 바이너리를 함께 전후): 29/30 같아요. 다른 1개는 `3dfd96b7d8bf..68486410a434`에 `check_affected_card_select`가 더해진 것이에요(bare 393→394, lane 378→379). 첫 head가 그 테스트에 `src/session.rs`를 적었고 그 범위가 `src/session.rs`를 바꿔, 이름 규칙이 골랐어요. 통과 판단은 리뷰에 맡겨요.

#### 인수 기준 (둘째 head)

- AC-1: met — `cargo nextest run --locked --offline --test check_affected_card_select` 14/14 통과(이 Mac, head `c2ecc9139f`).
- AC-2: met — `... --test check_affected_selection_replay` 16/16 통과.
- AC-3: met — `... --test repo_scans_table` 39/39 통과.
- AC-4: met — AC-1과 같은 실행.
- AC-5: met — 위 표: bare와 lane이 30/30 범위에서 전후 같아요.
- AC-6: met — 위의 범위별 전후 수, 이름별 이유, 카드 검사 시간이에요.

#### 검증 (둘째 head)

- 구현 전: 새 좁히기 테스트와 검출기 테스트가 실패, 나머지 51개 통과(53개 중 2개 실패).
- 구현 뒤: `check_affected` 단위 테스트, 랜딩 배치 테스트, 선택 테스트 4개 묶음 380/380 통과.
- 뮤턴트 12개(좁히기 조건 11개, `read_facts(` 표식 1개): 모두 의도한 테스트가 실패(이 Mac, heavy slot).
- GitHub 카드 검사: 실행 53284692190(head `c2ecc9139f`)은 새 테스트의 clippy `type_complexity` 1건으로 실패했어요. `d4add000ba`에서 고쳤고, 실행 53287138194(head `d4add000ba`)가 `result=PASS`, `card_deferred=audit-floor`, `windows_clippy=not_run`이에요.
- 처음 실행(53284560512)은 `--project`로 루트 체크아웃을 가리켜 NeXT tip을 올렸어요. 취소했고 근거로 쓰지 않아요.
