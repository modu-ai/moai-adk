---
id: SPEC-20261202-update-install-inspect-output
title: "moai update와 install-inspect 출력의 여섯 가지 혼란 바로잡기"
status: approved
revision: 1
created: 2026-12-02
approval:
  by: user
  at: 2026-12-02
  basis: "리더 세션의 선택 질문(2026-12-02, 레인 노트 12184의 쉬운 말 문안: ① 링크 표시 ② 같은 파일 충돌 한 번 + 위치와 푸는 방법 ③ 경로 ~로 ④ 옛 이름 대신 실제 이유와 다음 단계 ⑤ 숫자 라벨 ⑥ 옛 상태 폴더 이름은 이미 고쳐져 회귀 테스트만; 화면 문구만, 확인 절차 그대로) \"이대로 진행할까요?\"에 사용자가 \"승인 (추천)\"으로 답했어요. 리더가 장부 결정 노트 12187 에 질문과 답을 그대로 적었고 ⑥이 \"고치기 전 실패\" 기준의 알려진 예외라는 점도 질문에 들어 있었어요. 레인은 그 노트를 옮겨 적어요."
  digest: "sha256:b48c35235b0757da2afdccd5d85c88890c7e34781d43aabd7de855c82dee4228"
---

# moai update와 install-inspect 출력의 여섯 가지 혼란 바로잡기

## Intent

사용자가 2026-12-02에 `moai update`(빌드 4.2649.69-dev)를 실제로 돌리고, 화면이 틀리거나 헷갈리는 여섯 가지를 지적했어요. 하나씩 고쳐요: 상태 폴더의 실행 링크가 가리키는 옛 버전을 "설치본"이라고 이름붙여 실행 중 빌드와 서로 어긋나게 보인 것, 같은 파일이 링크된 폴더를 통해 두 번 충돌로 나온 것, 머리글은 `~`로 줄인 경로를 보여 주는데 행은 전체 경로를 그대로 찍는 것, 은퇴한 실행기 이름을 출력하는 것, 각 숫자가 무엇인지 말하지 않는 세기 줄, 그리고 install-inspect 가 옛 상태 폴더 이름을 내보내는 것.

지금 동작은 두 번 잰 사실이에요. 사용자가 돌린 빌드의 화면은 카드에 그대로 기록되어 있어요. 코드는 통합 tip `bb320d4ed5be`에서 읽었고(2026-12-02): 헤더의 `installed` 값은 상태 폴더의 실행 링크가 가리키는 `versions/<v>/` 폴더 이름이고(`src/update.rs:2728-2732`), 충돌 행의 복제는 링크된 폴더 pick 이 dedup 에 걸리지 않고 기본 행의 파일 계획을 그대로 복제하기 때문이고(`src/home_routing.rs:358-365`, `src/home_routing/rules.rs:568-579`), 세기 줄은 라벨 없는 세 숫자이며(`src/update_tux.rs:2443-2472`), 스위치 대기 줄의 문구만 은퇴한 이름을 출력합니다(`src/update_tux.rs:792-794`). 여섯 번째는 사용자 빌드의 `install-inspect` 가 `home_state_root` 로 옛 폴더를 내보낸 실측(2026-12-02, 설치본 실행)이 있는데, tip 에서는 `src/install.rs:993` 이 이미 현재 상태 폴더 풀이 함수를 써요 — `ac72cf1296` 이 고쳤고 사용자 빌드는 그 이전 빌드예요. 그래서 여섯 번째는 코드 변경 없이 회귀 고정 테스트와 범위 안의 옛 주석 하나 수정으로 끝나요.

## Docs

`moai update` 화면이 틀리지 않게 말해요. 실행 링크가 가리키는 버전이 실행 중 빌드와 다르면 그 값을 "설치본"이 아니라 "링크"라고 이름붙여요. 사용자가 고친 파일의 충돌은 같은 파일마다 한 번만 나오고, 파일의 `~` 경로와 어떻게 바꿀 수 있는지(`--confirm-conflict-replace`)를 함께 보여 줘요. 화면이 사유를 찍을 때 경로의 HOME 앞부분을 `~`로 줄여요. 실행기 링크를 못 만들 때는 실제 이유와 다음 단계를 말하고 은퇴한 이름은 부르지 않아요. 미리보기의 세기 줄은 각 숫자가 무엇인지(검사한 파일 수, 폴더 수) 덧붙여요. `moai install-inspect` 는 현재 상태 폴더를 보고해요. 확인 절차와 토큰, JSON 값은 오늘과 같아요.

## Non-goals

- JSON 봉투의 키와 값, 게이트와 확인 절차는 바꾸지 않아요. 문구·세기·화면에 찍는 값만 고쳐요.
- `src/update_tux/tidy.rs` 의 경로 표기는 이번에 안 고쳐요. 예약된 쓰기 경로가 리터럴 파일이라 뺐고, 사용자가 지적한 화면에 tidy 줄은 없었어요.
- `src/install.rs` 의 옛 주석들은 이 카드 밖이에요.
- install-inspect 봉투의 `moai_cli` 필드와 영수증의 `product` 문자열은 기록된 데이터라 그대로 두어요.
- AGENTS.md 나 Codex 경로에 새로운 보호를 더하지 않아요.
- 적용 화면의 세기 줄(변경된 파일만 세는 분기)은 오늘 그대로예요.
- 옛 이름을 문자열로 가진 Python 픽스처(smoke harness 등)는 손대지 않아요. Rust 증거가 아니고 손으로 돌리지도 않아요.

## Requirements

- REQ-1: When the state folder's execution link names a version different from the running build's version, the `moai update` preview header shall name the link's version with a link word, not the installed word. · failure: none — the equal and missing cases are REQ-2's ordinary wording
- REQ-2: When the execution-link version equals the running build's version or is missing, the `moai update` preview header shall print the installed and running versions as it does today. · failure: none — a side exists only when the link names a version folder
- REQ-3: The `moai update` routing row shall show one conflict part per real file, carrying the file's home-folded path and the way to resolve the conflict.
- REQ-4: The `moai update` screen shall fold the HOME prefix of the paths it prints in reasons and details to `~`.
- REQ-5: When the launcher link cannot be made, the `moai update` switch row shall state the real reason and the next step without naming the retired launcher name. · failure: none — the gate and its confirm token stay exactly as they are
- REQ-6: The `moai update` preview counts line shall label what each number counts.
- REQ-7: `moai install-inspect` shall report the current state folder as `home_state_root`.
- REQ-8: The JSON envelope keys and values of `moai update` and `moai install-inspect` shall stay as they are today.
- REQ-9: Every gate and confirm step of `moai update` shall stay as it is today.
- REQ-10: The `moai update` screen shall change the English and Korean variants of every changed line together.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-10): 실행 링크가 실행 중 빌드와 다른 버전을 가리키는 픽스처의 미리보기 화면(영어·한국어 둘 다)은 헤더가 그 쪽을 링크라고 이름붙이고 installed 라고 쓰지 않아요. 링크가 같거나 없으면 오늘과 같아요. JSON 의 `installed_version` 값은 그대로예요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_screen_words_cli -E 'test(a_stale_link_version_is_named_as_the_link_not_installed)'`
- AC-2 (REQ-3, REQ-10): 기본 폴더의 파일이 충돌이고 링크된 폴더 pick 이 그 계획을 복제하는 픽스처에서, 라우팅 행은 실제 파일마다 충돌 부분을 하나만 보여 주고 파일의 `~` 경로와 해결 방법을 함께 보여 줘요. 링크이면서 상태가 Ok 인 행의 오늘의 접기와 안내는 그대로예요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_screen_words_cli -E 'test(one_conflict_part_per_real_file_with_a_home_path_and_a_hint)'`
- AC-3 (REQ-4, REQ-10): 사유와 디테일에 HOME 전체 경로가 들어 있는 미리보기(차단·안내·건너뜀)에서, 화면은 그 경로를 `~`로 줄여 찍어요. JSON 값은 그대로예요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_screen_words_cli -E 'test(reason_and_detail_paths_are_folded_to_the_home)'`
- AC-4 (REQ-5, REQ-10): 스위치 행이 대기 상태인 픽스처에서, 그 행은 은퇴한 실행기 이름을 부르지 않고 실제 이유(실행 중 빌드가 상태 폴더의 `versions/<v>/bin/` 안에 없음)와 다음 단계를 말해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_screen_words_cli -E 'test(the_switch_held_line_names_the_real_reason)'`
- AC-5 (REQ-6, REQ-10): 미리보기 세기 줄의 세 숫자는 각각 무엇인지 라벨이 붙어요(검사한 파일 수, 폴더 수). 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_screen_words_cli -E 'test(the_counts_line_labels_what_each_number_is)'`
- AC-6 (REQ-7): 임시 HOME 에서 실제 바이너리의 `install-inspect` 는 `home_state_root` 로 그 HOME 의 현재 상태 폴더를 답해요. 이 테스트는 tip 에서 이미 통과하는 회귀 고정이에요(사용자 빌드는 수정 전 빌드라 옛 이름을 내보냈어요 — Intent 의 실측). 범위 안의 옛 주석 한 줄도 이 변경에서 고쳐요. · verify: `cargo nextest run --offline --locked --test install_inspect_terminal_cli -E 'test(install_inspect_reports_the_current_state_folder)'`
- AC-7 (REQ-8, REQ-9): 새 화면 테스트와 install-inspect 테스트 전체가 통과해요. JSON 봉투의 키와 값, 게이트와 확인 절차는 오늘과 같아요(각 테스트가 JSON 을 함께 단언해요). 회귀 고정이에요. · verify: `cargo nextest run --offline --locked --test update_screen_words_cli --test install_inspect_terminal_cli`
- AC-8 (REQ-1..REQ-10): 골든 화면을 새 문구로 다시 생성해 두고, 문구를 핀한 기존 테스트 두 곳과 update 관련 기존 테스트가 기대를 갱신한 뒤 통과해요. 골든 재생성 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_tux_golden --test update_installed_by_name --test update_conflict_baseline_cli --test update_command_cli --test update_switch_layer --test update_user_layer_cli`

## Scope

- write: `src/update_tux.rs`
- write: `src/ops/install_inspect.rs`
- write: `tests/update_screen_words_cli.rs`
- write: `tests/update_installed_by_name.rs`
- write: `tests/update_tux_golden.rs`
- write: `tests/install_inspect_terminal_cli.rs`
- write: `tests/fixtures/ui/en/update-*.golden`
- write: `tests/fixtures/ui/ko/update-*.golden`
- write: `.moai/specs/SPEC-20261202-update-install-inspect-output/spec.md`
- read-only: `src/update.rs`
- read-only: `src/update/switch.rs`
- read-only: `src/home_routing.rs`
- read-only: `src/home_routing/rules.rs`
- read-only: `src/install.rs`
- read-only: `src/ui_text.rs`
- read-only: `src/shim_check.rs`
- read-only: `tests/fixtures/update_tux`
- forbidden: `src/update_tux/tidy.rs`
- forbidden: `CLAUDE.md`
- forbidden: `.moai/project.yaml`

## Plan

1. 예약 scope 에 골든 경로를 더해요(`tests/fixtures/ui/en/update-*.golden`, `tests/fixtures/ui/ko/update-*.golden`) — 지금 예약의 `tests/update_*` 는 fixtures 아래를 덮지 않아요.
2. RED: 새 `tests/update_screen_words_cli.rs` 에 AC-1..AC-5 의 테스트 다섯 개를 먼저 쓰고, 지금 바이너리에서 실패하는 것을 기록해요. 픽스처는 저장된 미리보기 JSON 을 고쳐 쓰는 방식(예: `tests/update_installed_by_name.rs` 의 헤더 헬퍼, `tests/update_tux_golden.rs` 의 routing_preview)으로, 저장 파일 자체는 안 바꿔요.
3. GREEN: `src/update_tux.rs` 화면 층만 고쳐요.
   - 헤더(`:1683-1706`): 링크 버전이 실행 중 빌드와 다르면 다른 쪽을 새 단어쌍 Link("link"/"링크")로 이름붙여요. 같으면 오늘과 같아요. `W::Installed` 는 git-hooks 표시(`:1446`)에도 쓰여서 그대로 두어요.
   - 라우팅 행(`:1258-1309`): 링크된 pick 이 기본 행의 파일 계획을 복제해 충돌(Warn)일 때, 실제 파일 하나의 부분만 — `~` 경로와 해결 안내와 함께 — 내보내요. Ok 인 링크 행의 오늘의 접기와 안내(`:1275-1281`, `:1296-1297`)는 그대로예요.
   - 경로 접기: `Out::home` 과 같은 로직의 자유 함수 `fold_home` 을 더하고, 사유·디테일을 그대로 찍는 자리에 통과시켜요(`:1262-1266`, `:1293`, `:1048-1055`, `:927`, `:954`, `:1786-1793`, `:2062-2069`, `:2097-2104`, `:2134-2141`, `:1958-1982`). JSON 은 그대로예요.
   - 스위치 대기 문구(`:790-796`): 은퇴한 이름을 빼고 실제 이유와 다음 단계로 바꿔요. 행 표시 로직(`:1425-1434`)과 토큰은 그대로예요.
   - 세기 줄(`:2443-2472`): 새 단어쌍 Checked("checked"/"검사"), Folders("folders"/"폴더")로 각 숫자에 라벨을 붙여요. 토큰 순서는 오늘과 같아요.
   - `src/ops/install_inspect.rs:8-9` 의 옛 주석을 현재 상태 폴더 경로로 고쳐요.
   - 바꾸는 줄의 문구(두 언어, 승인 시 함께 봐요):
     1. 헤더(다를 때): `link {from} → package {to}` / `링크 {from} → 패키지 {to}`; 같을 때 오늘과 같음.
     2. 충돌 부분(실제 파일 하나당): `moai.md conflict (<파일의 ~ 경로>) — review it; moai replaces it only with --confirm-conflict-replace` / `moai.md 충돌 (<파일의 ~ 경로>) — 파일을 확인하세요. 바꾸려면 --confirm-conflict-replace 와 함께 다시 실행해요`.
     3. 경로 접기: 새 단어 없음(표시할 때만 접음).
     4. 스위치 대기: `waits — this build is not inside the state folder's versions/<v>/bin/, so no launcher link can be made; install it there, then preview again` / `기다려요 — 이 빌드가 상태 폴더의 versions/<v>/bin/ 안에 없어요. 그쪽에 설치하고 미리보기를 다시 하세요`.
     5. 세기 줄: `skills claude 31 checked · agents 5 checked · routing 1 folders` / `스킬 claude 31 검사 · 에이전트 5 검사 · 라우팅 폴더 1` (숫자는 예시).
4. 핀 갱신: `tests/update_installed_by_name.rs:331-358`(헤더 문구 핀)과 `tests/update_tux_golden.rs:884-916` 의 충돌 분기(`moai.md` 두 번 핀 → 한 번 + 안내). Ok 분기(`:894-904`)는 그대로예요.
5. AC-6 의 회귀 테스트를 `tests/install_inspect_terminal_cli.rs` 에 더해요(파일의 기존 헬퍼 사용).
6. 골든 재생성: `MOAI_UPDATE_GOLDEN_WRITE=1 cargo test --test update_tux_golden` — 뒤에 diff 를 눈으로 읽고, `cargo fmt --all`, `cargo clippy`.
7. READY: `moai check affected --card`, 새 가드 테스트 없음(`guard-mutant: none`), `moai card submit`.

## Risks

- 골든 재생성이 문구 버그를 감춰요. write 플래그만 믿지 않고 재생성 뒤 diff 를 전부 읽어요.
- 착지된 SPEC 두 개의 핀을 갱신해요(SPEC-20261125 의 헤더 문구, SPEC-20261127 의 충돌 행 세기). 이 카드가 문구 변경의 소유자이고 JSON 불변은 AC-7 이 증명해요. 감사가 이 소유 관계를 봐요.
- 골든 scope 확장이 거절되면 AC-8 은 막혀요 — 1번 단계가 먼저예요.
- tier 2 변경이라 전체 감사예요. 승인 전에는 구현이 없어요.
- 새 문구에 style_banner_scan 이 금지하는 단어("MoAI ★", 별표 하나)를 넣지 않아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 헤더에서 실행 링크의 다른 버전을 "링크"로 이름붙여요. | 초안 기본안(사용자 승인 대기). 그 값은 "설치본"이 아니라 링크가 가리키는 폴더의 사실이고, 사용자가 본 어긋남의 원인이에요. | 개정 |
| D-2 | 충돌 중복 제거는 화면 렌더링 층에서 해요. | 초안 기본안. 계획 층(`src/home_routing`)은 이 카드 밖이고, 기준은 화면의 "실제 파일 하나당 한 부분"이므로 화면에서 고치는 게 가장 작은 변경이에요. | 개정 |
| D-3 | 경로 접기는 표시할 때만 해요. | JSON 은 그대로 둬야 한다는 카드 범위(REQ-8)와 화면만 고친다는 원칙 때문이에요. | 개정 |
| D-4 | 세기 줄은 오늘의 토큰 순서를 유지하고 라벨을 덧붙여요. | 순서를 핀한 기존 테스트(`tests/update_conflict_baseline_cli.rs:852`)를 깨지 않게. | 개정 |
| D-5 | 여섯 번째는 코드 변경 없이 회귀 고정 테스트와 범위 안의 주석 수정으로 끝내요. | tip 은 이미 고쳐져 있어요(`ac72cf1296`, `src/install.rs:993` 은 현재 풀이 함수를 씀). 사용자 빌드는 수정 전 빌드라 옛 이름을 내보냈어요(2026-12-02 실측). 카드 기준의 "고치기 전 실패"의 알려진 예외로 AC-6 에 기록했어요. | 개정 |
| D-6 | 착지된 SPEC 두 개의 핀 테스트를 이 카드가 갱신해요. | 화면 문구 변경의 소유자는 이 카드예요. JSON 이 그대로임은 AC-7 이 증명해요. | 개정 |

## Interview

- Q1: 이 초안을 그대로 승인할까요? (여섯 가지 문구·세기 변경과 골든 재생성, JSON·게이트 불변 포함; ⑥이 "고치기 전 실패" 기준의 알려진 예외라는 점 포함) → A: 승인 (추천). 2026-12-02 리더 세션의 선택 질문, 장부 결정 노트 12187. D-1..D-6 의 "사용자 승인 대기"는 이 답으로 끝났어요.

## Result

### 정지된 레인의 재개와 캐치업 머지, AC 확인, 2026-12-04(UTC), head `ebb0e58dea`, NeXT `1552d49995` 캐치업 머지, macOS

이 카드는 두 번에 걸쳐 진행됐어요. 레인(agent-timothy)은 2026-12-02에 RED `6e9fe3f8a1` → GREEN `bb6cb0aa58`의 TDD 사이클과 핀 갱신 `f840049189`, SPEC 커밋 `8ba3a47b38`까지 마친 뒤 멈춰 있었어요. 2026-12-04에 에이전트-gideon이 리더 지시(카드 노트 12772, 12777)로 이어받았어요. 멈춘 사이 NeXT tip `1552d49995`에 SPEC-20261203-update-screen-cleanup(연결 행을 하나의 충돌 행으로 접는 D-2, held 표시 D-3, 닫는 문구 D-4, 충돌 다음 행동 D-5)과 update 진행 줄·tidy 정리가 먼저 착지했어요. 캐치업 머지 `6627727f0`은 tip의 착지된 결정을 유지하면서 이 SPEC의 승인 항목을 tip에 없던 곳에 다시 얹었어요: REQ-1·REQ-2 헤더의 링크 단어(`W::Link`), REQ-3·REQ-4의 홈 접힌 경로(사유·디테일 출력 자리마다 `fold_home`, 충돌 행에도), REQ-5 스위치 대기의 실제 이유(은퇴한 실행기 이름 없음), REQ-6 라벨 붙은 세기(`checked`/`folders`). REQ-7은 tip에서 이미 참이었어요(`ac72cf1296`) — 이번에 더한 회귀 고정 테스트가 핀해요. 승인 문구와 착지 사실 사이의 어긋남 두 곳은 아래 노트에 적었어요.

- AC-1: met, 1 passed
- AC-2: met, 1 passed
- AC-3: met, 1 passed
- AC-4: met, 1 passed
- AC-5: met, 1 passed
- AC-6: met, 1 passed
- AC-7: met, 9 passed
- AC-8: met, 129 passed

- AC-1..AC-5 명령: `cargo nextest run --offline --locked --test update_screen_words_cli` exit 0, `Summary: 5 tests run: 5 passed, 0 skipped` — 각 AC의 verify 명령은 같은 타깃의 `-E` 필터라 다섯 AC의 이름 테스트이기도 해요.
- AC-6 명령: `cargo nextest run --offline --locked --test install_inspect_terminal_cli -E 'test(install_inspect_reports_the_current_state_folder)'` exit 0, 1 passed.
- AC-7 명령: `cargo nextest run --offline --locked --test update_screen_words_cli --test install_inspect_terminal_cli` exit 0, `Summary: 9 tests run: 9 passed, 0 skipped`.
- AC-8 명령: `cargo nextest run --offline --locked --test update_tux_golden --test update_installed_by_name --test update_conflict_baseline_cli --test update_command_cli --test update_switch_layer --test update_user_layer_cli` exit 0, `Summary: 129 tests run: 129 passed, 0 skipped`.
- fmt·clippy: `cargo fmt --all` 클린(커밋 `1bb0ff0823`), `cargo clippy --offline --locked --all-targets -- -D warnings` exit 0(head `ebb0e58dea`; 충돌 경로 접기의 불필요한 borrow 하나를 `ebb0e58dea`에서 수리했어요). 모든 증거 실행은 2026-12-04, 이 워크트리, cargo는 헤비 슬롯(max 2) 안이에요.
- 어긋남(문구 1): 충돌 부분의 실제 문자열은 Plan 3번의 `(<~ 경로>) — --confirm-conflict-replace 안내` 형태가 아니라 tip의 D-5 다음 행동 형태(경로 먼저, `: ` 구분, 라우팅·에이전트 호스트는 "to resolve, compare yours with the new file and keep one" / "해결하려면 내 파일과 새 파일을 비교해 하나를 고르세요")를 따라요 — 오늘 라우팅·에이전트 호스트에는 conflict-replace 플래그가 없다는 착지된 사실 때문이에요. REQ-3의 내용(실제 파일 하나당 한 부분, 홈 접힌 경로, 해결 방법)은 그대로예요.
- 어긋남(문구 2): 닫는 문구는 tip의 D-4("Nothing was applied in this run. N rows need you:" / "이번 실행에서 적용할 것은 없어요. N개는 직접 처리해야 해요:")를 따라요 — 더 새로 착지된 결정이고 이 SPEC에는 닫는 문구 기준이 없어요.
- TDD 사이클: 정지된 레인의 RED `6e9fe3f8a1` → GREEN `bb6cb0aa58`은 2026-12-04에 AC-2 핀 갱신 `27b5195534` 전에 `moai tdd done`으로 닫았어요 — 그 갱신은 AC-8이 이미 계획한 핀 업데이트라 새 RED 사이클을 열지 않았어요.
- 범위 밖: 화면 문구 세 가지(대기 파일 이름, layer_summary의 호스트별 중복, 충돌 안내의 새 파일 경로·diff 명령)는 이 SPEC의 승인 범위 밖이라 카드 결정 노트 12787(`LANE-BLOCKED kind=decision`)으로 올렸어요.
