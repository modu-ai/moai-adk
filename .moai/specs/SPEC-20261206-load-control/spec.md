---
id: SPEC-20261206-load-control
title: "무거운 실행의 부하 자동 조절: CPU·load 관문, 슬롯 수와 병렬도 조정, 슬롯 밖 cargo 훅"
status: approved
revision: 1
created: 2026-12-06
branch: spec/load-control-20261206
approval: {by: user, at: 2026-12-06, basis: "카드 노트 13127(리더 대화의 선택 질문, 2026-12-06 11:31 KST)과 결정 기록의 같은 시각 줄: 권장안 그대로 승인. D-1 남은 CPU와 1분 load 둘 다일 때만, D-2 슬롯 밖 cargo는 기록만, D-4 개인 설정 우선, D-3·D-5·D-6 기본값 승인. 작성 레인이 digest를 다시 확인하고 옮겨 적었어요.", digest: "sha256:a0123498f63f73d2af43a70d89ed0cc8265b94fbf2bd48e1e7b48cb93b3c6d9e"}
---

# 무거운 실행의 부하 자동 조절

## Intent

개발을 시스템 과부하 없이 진행하게 해요. 오늘 코드는 CPU free가 낮을 때만 기다리게 할 수 있고 기본은 꺼져 있어요(`min_cpu_free_pct` 0). load average는 출력만 해요. 슬롯 밖에서 직접 친 cargo는 어떤 훅도 알아보지 못해요. 2026-12-06 10:19 KST의 `moai heavy-slot-status`는 16코어, 1분 load 27.06(5분 44.46), CPU free 33%, `min_cpu_free_pct` 0이었어요.

이 SPEC은 네 가지를 해요. (a) CPU·load 관문을 기본으로 켜요. (b) 부하에 따라 열린 실행 수, `CARGO_BUILD_JOBS`, 테스트 스레드를 줄이거나 늘려요. (c) 슬롯 밖 `cargo test`·`nextest`·`clippy`·`build`를 훅이 알아보고 모드에 따라 기록하거나 거절해요. (d) 바꾸기 전후를 재고 나아지지 않으면 되돌려요. 슬롯 폴더는 지금처럼 머신 전체 공유이고, 슬롯 명령은 어떤 언어의 명령이든 감쌀 수 있는 일반 명령으로 남아요.

## Docs

- `src/heavy_slot.rs`: 한도 파일(`deny_unknown_fields`), CPU 대기(상한 300초), `getloadavg`는 출력만, 상태 JSON에는 대기 이유와 살아 있는 대기자가 없어요.
- `src/check_affected.rs`: `CARGO_BUILD_JOBS` = max(코어/슬롯, 2), 테스트 스레드 4 고정, 호출자 환경 값이 우선이에요.
- `src/hook_engine.rs`, `src/hook_bash_boundary.rs`: 맨 cargo 줄은 지금 걷지 않아요. `apply_rule_mode`의 enforce는 거절이 아니라 확인 질문이에요.
- XNU `osfmk/kern/sched_average.c` — https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/osfmk/kern/sched_average.c (2026-12-06 10:06 KST 읽음, sha256 75aaa5253ea0ce10f4a98e43c8977b213690cbe2c3b054aa59e9a92e3e7d90d5): load는 실행 중인 스레드를 표본으로 해요. 1분 값은 느려서 계단 변화의 약 63%가 60초 뒤에 반영돼요(추론). 채택: load 단독 판정은 쓰지 않아요.
- GNU make 설명서 "Parallel" `-l` — https://www.gnu.org/software/make/manual/html_node/Parallel.html (2026-12-06 10:00 KST, sha256 b43405acb887bcea5baef5e5d2385d78f3026cedfaed34e76b523ed9b45edbf1, 상태 줄을 붙인 본문의 값)와 Ninja — https://raw.githubusercontent.com/ninja-build/ninja/master/src/real_command_runner.cc (10:04 KST, sha256 a39f3b29210f6445e2803264ad491e158241f7f2a8a999fc1621156ed7e6e600, 같은 방식): 부하가 높아도 일 하나는 돌려요. 채택(D-5).
- Cargo 설정 `build.jobs` — https://doc.rust-lang.org/cargo/reference/config.html (10:00 KST, sha256 9f97fb6ee7ca9d709bc3e92388b7a1e19f8aab57dc618ee37f978c36cc210c29), nextest test-threads — https://raw.githubusercontent.com/nextest-rs/nextest/main/site/src/docs/running.md (10:00 KST, sha256 7da80404db125de022aa46a6205284ce9dee3cb59f0e465767b53bfc985cacaa): 병렬도는 환경 변수로 정할 수 있어요. 채택.
- Claude Code 훅과 권한 — https://code.claude.com/docs/en/hooks.md (09:59 KST, sha256 d06f1bbe0e142dd42488018f77fbcc423bce5643b81a454191edf095839b46f5), https://code.claude.com/docs/en/permissions.md (09:59 KST, sha256 c5933b08e39b9ddec53cbab0b24434e60c0c1d1918759c84893479e4509ff092): `updatedInput`이 있지만 권한 규칙은 고쳐 쓴 입력으로 평가되고 정해진 래퍼 목록만 벗겨요. 슬롯 명령으로 고쳐 쓰면 deny·ask 규칙이 안 맞을 수 있어서(추론, 실측 안 함) 기각해요. 실패하거나 시간이 넘은 훅은 호출을 통과시켜요.

## Non-goals

- 이미 도는 실행을 멈추거나 우선순위를 바꾸는 일.
- 훅이 명령을 고쳐 쓰는 일(`updatedInput`), 스크립트·Makefile 안의 cargo를 따라 읽는 일.
- cargo가 아닌 무거운 명령 목록, `.moai/project.yaml`의 새 키, 코어 예산 환경 변수.
- 대기열 순서, 슬롯 파일 형식, 슬롯을 기다리는 시간의 상한을 새로 두는 일.
- 메모리·디스크 거절 규칙 변경, 여유 메모리로 슬롯 수를 정하는 일.
- `limits.json`, `hook-config.toml`, 사용자의 Claude 설정 파일을 도구가 쓰는 일.
- 기계를 재서 기본값을 제안하는 `/moai project` 단계(별도 작업).
- Linux·Windows에서의 확인(`not_verified`).

## Requirements

- REQ-1: The slot tools shall 1분 load, 코어 수, CPU free와 `limits.json`의 `min_cpu_free_pct`(없으면 20)·`max_load_per_core`(없으면 2)로 D-1과 D-3의 식에 따라 기계 상태를 `busy`, `idle`, `normal` 중 하나로 판정한다.
- REQ-2: When `--short`가 아닌 호출자가 슬롯을 잡을 수 있는 차례에 상태가 `busy`이고 그 슬롯 폴더에서 이미 실행이 하나 이상 돌고 있으면, the slot hold shall 대기 순서를 지킨 채 슬롯을 잡지 않고 기다린다.
- REQ-3 (REQ-2): IF 이 대기의 누적이 300초에 닿으면, THEN the slot hold shall 상태가 그대로여도 슬롯을 잡고 상한으로 대기가 끝났다고 슬롯 줄에 적는다.
- REQ-4 (REQ-2): IF 1분 load나 CPU free를 읽지 못하면, THEN the slot tools shall 상태를 `normal`로 본다.
- REQ-5: The `heavy-slot-status` command shall 상태, 이유, 읽은 값, 기준값, 열 수 있는 실행 수, 살아 있는 대기자를 아무것도 쓰지 않고 보고한다.
- REQ-6: While 상태가 `idle`이면, the slot hold shall `--short`가 아닌 호출자에게 기계 한도 `max`보다 2 많은 실행까지 열되 호출자의 `--max`는 넘기지 않는다.
- REQ-7: When `heavy-slot-acquire`나 `check affected`가 슬롯 아래에서 명령을 시작하면, the slot tools shall 호출자가 비워 둔 `CARGO_BUILD_JOBS`, `NEXTEST_TEST_THREADS`, `RUST_TEST_THREADS`를 D-3의 상태별 값으로 정한다 · failure: none — 상태를 알 수 없으면 `normal` 값이에요.
- REQ-8 (REQ-7): IF 호출자나 바깥 슬롯이 그 변수를 이미 빈 값이 아닌 값으로 정했으면, THEN the slot tools shall 그 값을 그대로 두고 호출자 값을 썼다고 슬롯 줄에 적는다.
- REQ-9: When MoAI 프로젝트의 Bash 줄이 `heavy-slot-acquire`를 거치지 않고 `cargo`의 `test`·`nextest`·`clippy`·`build`를 시작하면, the `tool-preflight` hook shall `[hooks.modes]`의 `bare_heavy_run` 모드대로 답한다(`off`는 아무것도 하지 않음, 기본 `observe`는 통과시키고 `would_block` 한 줄 기록, `enforce`는 슬롯 명령을 보여 주는 고정 문장으로 거절).
- REQ-10 (REQ-9): IF 그 줄을 확실하게 읽지 못하면, THEN the `tool-preflight` hook shall 이 규칙으로는 거절도 기록도 하지 않는다.
- REQ-11 (REQ-1): IF `limits.json`의 `min_cpu_free_pct`가 0~100 밖이거나 `max_load_per_core`가 0~64의 정수가 아니면, THEN the limits reader shall 종료 125로 거절하고 아무 명령도 돌리지 않는다.
- REQ-12: The change shall 메모리·디스크 거절(종료 75), 대기열 순서, 슬롯 파일 형식, 물려받은 슬롯 재사용, `min_cpu_free_pct` 0일 때의 오늘 동작(관문·늘리기·스레드 조정 없음)을 그대로 둔다 · failure: none — 바꾸지 않는 동작이에요.

## Acceptance

- AC-1 (REQ-1, REQ-4): 판정 경계(load가 코어의 2배와 그보다 큰 값, free 19와 20, free 49와 50, 읽지 못한 값, 두 키의 0)가 순수 함수 테스트로 고정돼요 · verify: `cargo nextest run --locked --offline --lib heavy_slot::load_tests`
- AC-2 (REQ-2, REQ-3, REQ-4): 임시 슬롯 폴더와 주입한 `busy`에서 실행 하나가 잡힌 뒤의 두 번째 호출은 기다리고 값이 풀리면 시작해요. 잡힌 실행이 없거나 `--short`이거나 값을 못 읽으면 바로 시작해요. 300초 상한은 순수 함수로 확인해요 · verify: `cargo nextest run --locked --offline --test heavy_slot_load_cli load_ac2_`
- AC-3 (REQ-5): 상태 JSON에 상태·이유·load·free·기준·열 수 있는 수·대기자가 있고 폴더 내용은 바뀌지 않아요 · verify: `cargo nextest run --locked --offline --test heavy_slot_load_cli load_ac3_`
- AC-4 (REQ-6): `idle`에서 `max` 1인 폴더는 실행 3개까지 열고 `--max 1` 호출자는 1개를 넘지 않아요. `normal`로 돌아오면 새 실행은 열린 수를 보고 기다려요 · verify: `cargo nextest run --locked --offline --test heavy_slot_load_cli load_ac4_`
- AC-5 (REQ-7, REQ-8): `heavy-slot-acquire`와 `check affected` 자식이 상태별 값을 받고, 호출자가 정한 값은 그대로이며 슬롯 줄에 보여요 · verify: `cargo nextest run --locked --offline --test heavy_slot_load_cli --test check_affected_one_slot load_ac5_`
- AC-6 (REQ-9, REQ-10): 임시 프로젝트와 임시 HOME에서 세 모드가 갈리고, 복합 명령·환경 변수 접두·`sh -c`·`card line-lease --` 뒤의 cargo는 잡히며, `heavy-slot-acquire --` 뒤와 `cargo --version`과 읽지 못하는 줄은 지나가요. 거절 문장에는 입력이 되풀이되지 않아요 · verify: `cargo nextest run --locked --offline --test hook_heavy_run_cli`
- AC-7 (REQ-1, REQ-11): 키가 없으면 20과 2, 파일 값이 있으면 그 값, 범위 밖은 종료 125이고 명령이 돌지 않아요 · verify: `cargo nextest run --locked --offline --test heavy_slot_load_cli load_ac7_`
- AC-8 (REQ-12): 기존 슬롯·체크·훅 테스트가 단언을 약하게 하지 않고 통과해요 · verify: `cargo nextest run --locked --offline --test heavy_slot_cli --test heavy_slot_fifo_cli --test heavy_slot_front_cli --test heavy_slot_jobs_cleanup_cli --test check_affected_one_slot --test hook_bash_boundary_cli --test hook_dispatch_cli`
- AC-9 (REQ-1, REQ-9): 모듈 문서와 `build-slots.md`가 판정 식, 두 키, 상한, 상태별 값, 훅 모드를 같은 말로 적어요 · verify: `cargo nextest run --locked --offline --test heavy_slot_load_cli load_ac9_`
- AC-10 (REQ-2, REQ-7): 바꾸기 전후에 같은 범위의 `check affected`를 같은 레인 구성에서 각각 3번 재서, 대기를 포함한 전체 시간과 `heavy-slot-status`의 load를 Result에 적어요. 전체 시간의 중앙값이 줄지 않으면 되돌려요 · verify: `moai flow-measure --hours 24`

## Scope

- write: `.moai/specs/SPEC-20261206-load-control/spec.md`
- write: `src/heavy_slot.rs`, `src/check_affected.rs`, `src/ops/check.rs`, `src/main.rs`
- write: `src/hook_engine.rs`, `src/hook_bash_boundary.rs`
- write: `skills/moai/references/internal/build-slots.md`
- write: `tests/heavy_slot_load_cli.rs`, `tests/hook_heavy_run_cli.rs`
- write: `tests/heavy_slot_cli.rs`, `tests/heavy_slot_front_cli.rs`, `tests/check_affected_one_slot.rs`
- write: `skills/moai/references/source-manifest.json`, `tools/repo_scans.json`
  (두 파일은 shared_files라서 `moai card line-lease`로만 써요)
- read-only: `src/hook_config.rs`, `src/profile.rs`, `tests/heavy_slot_fifo_cli.rs`, `tests/heavy_slot_jobs_cleanup_cli.rs`, `tests/hook_bash_boundary_cli.rs`, `tests/hook_dispatch_cli.rs`
- forbidden: `.moai/project.yaml`, `CLAUDE.md`

## Plan

P0 (승인과 상관없이 먼저, 리더 지시 2026-12-06): `tests/heavy_slot_cli.rs`의 슬롯 호출 헬퍼가 바깥 `RUSTC_WRAPPER`·`CARGO_BUILD_RUSTC_WRAPPER`를 지우게 해요. 테스트 기대값과 제품 코드는 바꾸지 않아요. 이 조각만 따로 랜딩해요.

구현 선행 순서(리더 결정):

1. 슬롯이 실행을 프로세스 그룹으로 소유하고 시간 상한(`--time-limit` 3600초, 종료 124)을 두는 변경을 먼저 랜딩해요.
2. 그다음 `check affected`의 다음 슬라이스(같은 입력 재사용, 좁은 기본 선택, `tests/**` 변경 시 저장소 스캔 포함)를 랜딩해요.
3. 그 뒤의 통합 브랜치 끝에서 아래 슬라이스를 시작해요.

슬라이스(각각 RED 테스트 먼저):

- S0 기준 측정: 코드를 바꾸기 전에 고정한 범위를 `/usr/bin/time -p moai check affected <base>..<head>`로 3번 재요. 회차 사이에 자기 워크트리의 `target/check-affected-reuse`를 상대 경로로 지워 재사용을 막아요. 시작과 끝의 `moai heavy-slot-status`를 적고 이 기록만 따로 커밋해요.
- S1 판정과 표시: REQ-1, REQ-4, REQ-5, REQ-11. 테스트 주입은 `MOAI_TEST_MACHINE`의 `load1=` 키를 더해요.
- S2 관문과 늘리기: REQ-2, REQ-3, REQ-6. 기존 CPU 테스트에는 `load1` 값과 먼저 잡은 실행을 더하고 단언은 그대로 둬요.
- S3 병렬도: REQ-7, REQ-8.
- S4 훅: REQ-9, REQ-10. `lex`와 래퍼 벗기기를 쓰는 별도 진입점을 만들고, 경계 검사의 `TRIGGERS`에는 `cargo`를 넣지 않아요. 슬롯 안이라는 표시는 `heavy-slot-acquire`에서만 와요. 기존 거절 뒤에 두고, enforce는 확인 질문이 아니라 거절이에요.
- S5 문서와 측정: 새 빌드를 설치한 뒤 S0와 같은 방법으로 재고 판단해요.

S1~S5는 커밋으로 나누고 한 번에 랜딩해요. READY에는 임시 프로젝트에서 복합 명령으로 훅을 실제로 돌린 결과와 새 가드 테스트마다의 `guard-mutant` 줄을 실어요.

훅 관찰 창: 랜딩과 설치 뒤 `observe`로 두고, HOME 상태 폴더의 `projects/<project_id>/receipts/hook-engine.jsonl`에서 `bare_heavy_run`의 `would_block` 수를 `jq`로 세고 거짓 양성을 적어요. `enforce` 전환은 그 숫자를 본 뒤의 별도 결정 기록이에요.

## Risks

- 1분 load는 느려요. free와 함께 봐서 실행이 끝난 뒤 관문이 늦게 열리는 일을 줄여요. CPU free는 짧은 표본이라 흔들릴 수 있고, `idle`은 load도 낮아야 해요.
- 기다리는 상한이 지나면 모두 시작하므로 계속 바쁜 날에는 `max`까지 차요. 관문은 과부하를 늦출 뿐 보장하지 않아요.
- 슬롯 밖 작업과 데스크톱 앱의 부하도 load와 free에 들어가요.
- `--max`를 주는 호출자(`check affected`의 기본 4 포함)는 그 값 위로 늘지 않아서 `idle` 효과가 작을 수 있어요.
- 사용자 설정이나 세션 환경이 병렬도 변수를 이미 정했으면 자동 값은 적용되지 않아요(D-4). 2026-12-06의 개발 기계가 그런 상태예요.
- 이전 빌드는 새 키 `max_load_per_core`가 있는 `limits.json`을 거절해요. 모든 빌드를 바꾼 뒤에만 쓰고, 되돌리기 전에 지워요. 새 폴더에 파일을 만들면 이전 폴더의 파일은 더 읽지 않아요.
- 게이트와 훅은 새 빌드를 설치한 뒤에야 동작해요.
- 실제 기계 값을 읽는 테스트가 한 폴더에서 둘 이상을 동시에 돌리면 부하에 따라 기다릴 수 있어요. 그런 테스트는 값을 주입해요.
- 바깥 `heavy-slot-acquire`가 정한 스레드 값은 안쪽 `check affected`에 호출자 값으로 보여요.
- 훅은 스크립트 안의 cargo를 못 보고, 훅이 실패하면 호출은 지나가요.
- 모든 Bash 호출에 판정이 하나 늘어요. 지연은 `hook_latency_cli`로 확인해요.
- 측정은 "같은 부하"를 강제할 수 없어요. 합성 부하는 만들지 않고 같은 레인 구성의 실제 작업 중에 재요.

## Interview

- none: 범위는 2026-12-06 리더 결정(사용자 지시 전달)이 정했고, 남은 선택은 Decisions에 있어요.

## Decisions

- D-1 관문 신호. 선택: (a) CPU free가 낮고 load도 높을 때만 `busy` (b) CPU free만 (c) 둘 중 하나. 권장 (a): load 단독으로는 기다리지 않으면서 1분 load도 함께 봐요. `max_load_per_core` 0은 load 조건을 빼고, `min_cpu_free_pct` 0은 자동 조절 전체를 꺼요.
- D-2 훅의 시작 모드. 선택: (a) `observe`로 시작하고 기록을 본 뒤 결정으로 `enforce` (b) 처음부터 `enforce` (c) `observe`에 안내 문맥을 더함(지원 여부 미확인). 권장 (a): 새 차단 검사는 관찰부터 해요. 전환 전에는 슬롯 밖 cargo가 거절되지 않고 안내도 없어요.
- D-3 기본값. 선택: (a) 아래 비율을 코드 기본값으로 켜고 파일에는 아무것도 쓰지 않음 (b) 사용자가 값을 쓰기 전에는 끔 (c) 다른 숫자. 권장 (a). 숫자는 측정값이 아니라 제안값이에요. `busy`: free < 20% 그리고 1분 load > 코어×2. `idle`: free ≥ 50% 그리고 1분 load ≤ 코어. `idle`의 추가 실행 2, 대기 상한 300초. N = max(코어/슬롯, 2)일 때 jobs는 `normal` N, `busy` max(N/2, 2), `idle` min(2N, 코어). 테스트 스레드는 `check affected`가 `normal` 4, `busy` 2, `idle` min(8, 코어)이고, `heavy-slot-acquire`는 `busy`에서만 2를 주고 그 밖에는 주지 않아요. 기계를 재서 제안하는 기본값 작업이 생기면 사용자가 고른 값이 파일에 쓰이고 그 값이 우선해요.
- D-4 이미 정해진 병렬도 변수. 선택: (a) 호출자 값 우선, 슬롯 줄에 알림 (b) 도구가 덮어씀. 권장 (a): 기존 동작이에요. 자동 값을 원하면 사용자가 자기 설정에서 변수를 직접 빼요. (a)를 고르면 이 개발 기계에서는 빼기 전까지 jobs·스레드 자동 조정이 효과가 없어요.
- D-5 첫 실행. 선택: (a) 그 폴더에 도는 실행이 없으면 `busy`여도 바로 시작 (b) 첫 실행도 최대 300초 대기. 권장 (a): 일 하나는 항상 돌아요. 사용자가 직접 쓴 CPU 기준의 동작도 이렇게 바뀌어요.
- D-6 대신하는 요구. SPEC-20261205-heavy-slot-guards의 REQ-6, AC-6, D-5, Plan S4와 SPEC-20261204-check-affected-defaults의 REQ-6(AC 없음, Plan S3의 자원 슬롯 부분 포함)은 이 SPEC이 대신해요. SPEC-20261126-heavy-slot-cpu-free의 D-7과 REQ-5의 기본값 0은 20으로 바뀌고, REQ-2의 CPU 단독 조건에는 load와 첫 실행 조건이 더해져요. SPEC-20261122-check-affected-one-slot REQ-6의 jobs 식은 `normal`에서만 그대로예요. 승인된 SPEC 파일은 고치지 않아요.

## Relation to earlier SPECs

- SPEC-20261205-heavy-slot-guards: 사용자가 고른 "놀면 +2, 새 긴 실행 최대 5분 대기"를 이어받아요. 짧은 실행 칸(REQ-5)은 관문과 늘리기에서 빠져요.
- SPEC-20261126-heavy-slot-cpu-free: 측정 방식(D-2)과 "거절이 아니라 대기, 상한 300초"(D-3)는 유지해요. load average가 잘못된 신호라는 전제는 "load 단독은 쓰지 않는다"로 좁혀 유지해요.
- SPEC-20261119-heavy-slot-pressure: 메모리 압력 판정은 바꾸지 않아요.
- SPEC-20261120-test-parallelism-cap REQ-1: 스레드 4 고정은 `normal`의 값이 돼요. 호출자 우선은 그대로예요.

## Result

- P0: 랜딩했어요(커밋 ac88e7176e, 2026-12-06). 바깥 `RUSTC_WRAPPER`를 켠 `heavy_slot_cli` 61개 통과, card 체크 `result=PASS`(2879 통과), 작성자가 아닌 레인의 light 리뷰 PASS.
- S0~S5: 아직 시작하지 않았어요.
