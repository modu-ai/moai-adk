---
id: SPEC-20261202-shared-shell-words
title: "hook_guards와 command_index가 같은 셸 예약어 목록을 한 곳에서 읽고, main.rs의 낡은 probe 주석을 지금 코드에 맞춰요"
status: approved
revision: 1
created: 2026-12-02
branch: spec/shared-shell-words-20261202
approval: {by: leader, at: 2026-12-02, basis: "revision 1: user pick relayed by the leader in card note 12300 — '하나로 합치기 (추천)' (question 1 option 가, question 2 approve); the approval target digest was recorded in card note 12299 from the revision-1 text commit 09b09ba985; quoted into this file by the lane that holds the card", digest: "sha256:e5d026161eac4b5ec7e58f13c87af7002fa3a50274a26c49aae260c89d828e1d"}
---

# hook_guards와 command_index가 같은 셸 예약어 목록을 한 곳에서 읽고, main.rs의 낡은 probe 주석을 지금 코드에 맞춰요

## Intent

감사에서 나온 비차단 후속 두 가지예요(감사 노트 12245 — force-push shell keyword 카드, 감사 노트 12233 — install probe home 카드). 첫째, 명령 낱말 찾기(`src/claim_verify.rs`의 `command_index`)가 건너뛰는 `RESERVED_WORDS`는 `src/hook_guards.rs`의 `STRUCTURE_WORDS`(Bash 잠금의 닫힌 규칙이 읽는 목록)를 손으로 복사한 똑같은 두 번째 목록이에요. 오늘은 12개가 낱말·순서까지 같지만(base `74f7e48a8d`에서 직접 읽음), 두 목록을 묶는 상수나 테스트가 없어 한쪽만 고치면 조용히 어긋나요. 둘째, `src/main.rs`의 `merge_binary_state` 문서 주석이 "probed with `home` as its only variable"로 probe를 옛날 방식으로 설명해요. SPEC-20261201-install-probe-home 뒤로 probe는 지워진 환경과 자기만의 빈 임시 HOME(끝나면 지움)과 고정 PATH를 주고, `moai_on_path_state`는 `home` 인자를 `_home`으로 받아 쓰지 않아요(`src/install.rs:543`, `:864`에서 직접 읽음). 동작은 하나도 바뀌지 않아요. 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요. 이 변경은 `src/hook_guards.rs`를 고치므로 audit 층 목록(`src/gate.rs:254`의 `"src/hook"` 접두어)에 걸려 tier 2예요.

## Docs

- 두 파일의 셸 예약어 목록이 한 상수에서 오면, 한쪽만 고쳐 목록이 어긋나는 일이 구조적으로 사라져요.
- 예: `command_index`의 예약어 건너뛰기와 `open_shell_structure`의 낱말 치환이 항상 같은 12개를 봐요.
- `merge_binary_state` 주석을 읽는 사람은 probe가 호출자의 `home`을 받지 않고 임시 HOME을 준다는 것을 알아요.
- 속하는 개념: 훅 가드의 shell 구조 낱말 읽기와 명령 낱말 찾기의 공유 상수.

## Non-goals

- 목록 내용·순서·일치 방식의 변경 — 12개를 그대로 두고 읽는 방법도 그대로예요.
- `src/hooks.rs:164-165`의 같은 이유로 낡은 문서("`home` is the one variable the probed `moai` is given") — 카드 쓰기 범위 밖이라 보고만 해요.
- `home` 인자 전달 사슬(main.rs → `hooks::binary_state` → `moai_state` → `moai_on_path_state`)의 제거 — 공개 시그니처를 건드려요.
- 승인된 SPEC-20261202-force-push-shell-keyword의 Result에 남은 옛 `RESERVED_WORDS` 기록 수정 — 공유 승인 SPEC의 역사 기록이에요.
- 새로운 가드, 거절·질문 문장, 명령 판정의 변경.

## Requirements

- REQ-1: The shell reserved-word list read by `command_index` (`src/claim_verify.rs`) and by `open_shell_structure` (`src/hook_guards.rs`) shall come from the one shared constant `pub(crate) const STRUCTURE_WORDS` in `src/hook_guards.rs`, with no second copy of the list anywhere in `src/claim_verify.rs` · failure: a second list reappears or the two reads can drift.
- REQ-2: A guard test in `src/hook_guards.rs` shall fail when the shared list is not exactly the closed twelve in order `!`, `{`, `}`, `if`, `then`, `elif`, `else`, `fi`, `while`, `until`, `do`, `done` · failure: removing one word from the list lets the test pass.
- REQ-3: The `merge_binary_state` doc comment in `src/main.rs` shall describe the probe as it runs today — a cleared environment, an empty temporary HOME of the probe's own that is removed afterwards, a fixed PATH, the temporary folder as working folder, and a `home` argument that travels with the call while the probe ignores it — instead of saying the probed binary is given `home` as its only variable · failure: none — the comment matches `probe_args_env` (`src/install.rs`) as read on 2026-12-02.
- REQ-4: The change shall not alter any command answer, decision, sentence or exit code: list content, order and match semantics stay identical · failure: any existing test changes its answer.

## Acceptance

- AC-1 (REQ-1): `src/claim_verify.rs`에서 `grep -n "RESERVED_WORDS" src/claim_verify.rs`가 아무것도 찾지 못하고, `use crate::hook_guards::STRUCTURE_WORDS;` 가져오기가 있으며, `command_index`의 예약어 건너뛰기가 공유 상수를 읽어요 · verify: `cargo nextest run --locked --offline --lib -E 'test(structure_word_list_is_the_closed_twelve)'` exit 0과 `grep -n "RESERVED_WORDS" src/claim_verify.rs` 빈 결과
- AC-2 (REQ-2): 새 가드 테스트 `structure_word_list_is_the_closed_twelve`가 공유 목록을 닫힌 12개와 순서까지 같다고 단언해요. 목록에서 `"until",` 하나를 지운 뮤턴트에서 이 테스트는 0이 아닌 값으로 실패해요(한 번 심어 측정하고 되돌려요; Result에 기록). 고친 head에서는 통과해요 · verify: `cargo nextest run --locked --offline --lib -E 'test(structure_word_list_is_the_closed_twelve)'` exit 0 (건강한 head; 뮤턴트 실패 값은 Result와 READY의 guard-mutant 줄이 증명해요)
- AC-3 (REQ-3): `src/main.rs`에서 `grep -n "as its only variable" src/main.rs`가 아무것도 찾지 못하고, `merge_binary_state`의 문서를 `probe_args_env`(`src/install.rs:543-552`)와 `moai_on_path_state`의 `_home`(`src/install.rs:864`)에 대조해 읽으면 지금 probe와 같아요 · verify: `grep -n "as its only variable" src/main.rs` 빈 결과와 문단 대조(manual, Result에 기록)
- AC-4 (REQ-4): 서식·검사·영향 범위가 깨끗해요 · verify: `cargo fmt --all` exit 0, `moai heavy-slot-acquire --name c682 --max 2 -- cargo clippy --offline --locked --all-targets -- -D warnings` exit 0, bare `moai check affected --card <base>..<head>` result=PASS selection=card

## Scope

- write: `.moai/specs/SPEC-20261202-shared-shell-words/`
- write: `src/hook_guards.rs`
- write: `src/claim_verify.rs`
- write: `src/main.rs`
- read-only: `src/install.rs`, `src/hooks.rs`, `src/gate.rs`
- forbidden: 어떤 settings 파일, 실제 원격으로의 push, `src/hook_bash_boundary.rs`, 명령 답·거절·질문 문장의 변경

## Plan

1. (했어요) 승인 전 측정: 두 목록의 낱말·순서 동일을 base `74f7e48a8d`의 코드 직접 읽기로 확인했어요. 낡은 주석은 지금 `src/main.rs:2675-2676`에 있어요. probe의 지금 동작은 `src/install.rs:543-552`와 `:864`를 직접 읽었어요.
2. 승인 뒤: `src/hook_guards.rs`의 `STRUCTURE_WORDS`를 `pub(crate)`로 바꾸고 문장을 한 줄 덧붙여요(두 번째 읽는 사람 `command_index`). 같은 파일 tests 모듈에 가드 테스트 `structure_word_list_is_the_closed_twelve`를 넣어요. 이 테스트는 오늘 목록이 이미 같아서 넣는 즉시 통과해요 — RED 단계가 없어요. 실패 증거는 뮤턴트 실행이 대신해요.
3. `src/claim_verify.rs`: `RESERVED_WORDS`와 그 문서(:480-488)를 지우고, `use crate::hook_guards::STRUCTURE_WORDS;`를 더하고, 사용처(:752)를 공유 상수로 바꾸고, :480-485의 문서를 "같은 목록을 읽는다"는 서술에서 "공유 상수를 사용한다"는 서술로 고쳐요.
4. `src/main.rs`: `merge_binary_state` 문서(:2675-2676)를 REQ-3의 오늘 동작으로 바꿔요. 몸과 호출점은 그대로예요.
5. `cargo fmt --all`, clippy(슬롯 max 2), 지정 테스트를 돌리고 커밋해요.
6. 뮤턴트 한 번: `STRUCTURE_WORDS` 리터럴에서 `"until", `을 지우고 가드 테스트가 0이 아닌 값으로 끝나는지 측정하고, `git checkout -- src/hook_guards.rs`로 되돌려요(커밋 뒤라 복구가 안전해요). 사이와 뒤에 `git status --short`이 비어 있는지 읽어요.
7. bare `moai check affected --card <base>..<head>`를 head에서 돌리고, SPEC Result와 카드 기준 증거, READY 노트(guard-mutant 줄 포함)를 적어요.

## Risks

- `pub(crate)`는 가시 범위를 크레이트 안으로 넓혀요. 바깥 API는 그대로예요.
- `tests/path_root_direct_sites.rs`가 파일별 `.moai-cli`/`PROJECT_STATE_DIR` 낱말 수를 기준값과 비교해요. 이 변경은 그 낱말을 더하거나 지우지 않아요(moai-plan이 읽어 확인; 구현 영수증이 다시 확인해요).
- `open_shell_structure`의 문서에 있는 `` [`STRUCTURE_WORDS`] `` 문서 링크는 이름이 그대로라 유효해요.
- 다른 카드가 이 SPEC의 write 파일과 겹치는 예약을 하고 있으면(예약 겹침은 take 답변이 이름 돌려요) 수정을 REQ가 이름 돌린 줄에만 묶어, 랜딩 때 리더 join이 간단하게 머지되게 해요.
- 이 컴퓨터(macOS)에서만 확인해요. Linux·Windows는 돌리지 않아요(not_run). 동작 변경이 없어 플랫폼 분기가 없어요.

## Interview

- Q1: 두 목록을 어떻게 묶을까요? (가, 기본안) `hook_guards.rs`의 목록 하나를 두 파일이 함께 쓰게 하고, 그 목록이 닫힌 12개인지 확인하는 테스트를 하나 붙여요 / (나) 두 목록은 지금 자리에 두고, 둘이 다르면 실패하는 동등 테스트만 붙여요 — 이 방법도 `hook_guards.rs` 편집이 필요해요(비공개 상수를 내놓아야 해요). -> A: (가) 공유 상수예요(사용자 답 "하나로 합치기 (추천)", 리더 결정 노트 12300, 2026-12-02). REQ-1이 이미 (가)라 개정을 올리지 않아요.
- Q2: 이 설계 문서(첫 개정)를 승인할까요? -> A: 승인이에요(사용자 답, 리더 결정 노트 12300, 2026-12-02; 승인 digest는 frontmatter `approval`에 있어요).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 묶는 방법은 (가) 공유 상수예요. `STRUCTURE_WORDS`가 원본이고 `claim_verify.rs`가 가져다 써요 | 카드 본문이 두 방법을 모두 허용하고, (가)가 diff가 가장 작고 한 소스라 어긋남이 구조적으로 불가능해요. (나)도 같은 파일 편집이 필요한데 보장은 더 약해요 | `claim_verify.rs`에 자기 목록을 돌려주고 핀 테스트를 지워요 |

## Result

### 결과, 2026-12-02(UTC), 코드 head `abeb118176`(구현 커밋), NeXT `74f7e48a8d` 위, macOS

- AC-1: met — `grep -n "RESERVED_WORDS" src/claim_verify.rs` 빈 결과(exit 1), `use crate::hook_guards::STRUCTURE_WORDS;` 가져오기(src/claim_verify.rs:480-484), `command_index`의 예약어 건너뛰기가 공유 상수를 읽음(src/claim_verify.rs:749). pin 테스트가 들어간 필터 `cargo nextest run --locked --offline --lib -E 'test(structure_word_list_is_the_closed_twelve) | test(hook_guards::) | test(claim_verify::)'` exit 0(`Summary [   5.335s] 36 tests run: 36 passed, 2227 skipped`; `test(claim_verify::)` 다리는 src/claim_verify.rs에 테스트 모듈이 없어 0개를 고르고, 통과 수는 hook_guards:: 다리가 내요).
- AC-2: met — 뮤턴트(`STRUCTURE_WORDS` 리터럴의 `"until"`을 `"til"`로 뒤집음)에서 `structure_word_list_is_the_closed_twelve` 실패: exit 100(`Summary [   0.081s] 1 test run: 0 passed, 1 failed, 2262 skipped`). `git checkout -- src/hook_guards.rs`로 복구(뮤턴트 사이와 뒤 `git status --short` 비어 있음)한 뒤 양성 재실행 exit 0(`Summary [   0.103s] 1 test run: 1 passed, 2262 skipped`). 계획 2단계의 대로 RED 단계는 없고 이 뮤턴트 쌍이 실패 증거예요.
- AC-3: met — `grep -n "as its only variable" src/main.rs` 빈 결과(exit 1). `merge_binary_state` 문서(src/main.rs:2676-2679)를 `probe_args_env`(src/install.rs:543-552: env_clear, 임시 HOME+작업 폴더, 고정 PROBE_PATH)와 `moai_on_path_state`의 `_home`(src/install.rs:864) 대조 읽기로 확인(2026-12-02, 이 카드를 잡은 세션이 직접 읽음).
- AC-4: met — `cargo fmt --all` exit 0(이후 `git status --short`에 새 변화 없음), heavy slot max 2에서 `cargo clippy --offline --locked --all-targets -- -D warnings` exit 0(2m 21s, Compiling 줄이 이 워크트리를 가리킴). `moai check affected --card` 결과는 READY 노트가 영수증으로 인용해요(이 Result 커밋까지 포함한 최종 head에서 실행).
- 범위 밖 보고: src/hooks.rs:164-165의 같은 이유로 낡은 문서("`home` is the one variable the probed `moai` is given")는 이 카드 범위 밖이라 고치지 않았어요(문서를 소유한 카드/후속 카드 몫).
- 확인하지 않은 것: Linux·Windows 실행(동작 변경이 없어 플랫폼 분기가 없어요), 실제 claude 세션, 영수증이 고른 스캔 외의 개별 스캔 해석.
