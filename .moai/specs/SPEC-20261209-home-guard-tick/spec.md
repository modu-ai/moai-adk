---
id: SPEC-20261209-home-guard-tick
title: "HOME 가드가 Linux에서 HOME 쓰기를 놓쳐요: find -newer가 같은 시계 틱에 쓴 파일을 못 봐요"
status: approved
approval: {by: user, at: 2026-12-09, basis: "USER-DECISION C-909 — 리더가 위임 결정 131(결정 로그 152행)으로 승인, moai spec show의 digest를 직접 읽어 확인", digest: "sha256:23ffd91436f3f73fc452b5b58892d2e4f1a6b551a01005b516f77544e7abf17b"}
revision: 1
created: 2026-12-09
parent: null
---

# HOME 가드가 Linux에서 HOME 쓰기를 놓쳐요: find -newer가 같은 시계 틱에 쓴 파일을 못 봐요

## Intent

`tools/test_home_guard.sh`(SPEC-20261123-test-home-isolation의 다음 테스트 래퍼)는 테스트가 임시 HOME을 읽거나 바꾸면 잡아내는 보안 게이트예요. release/v4.2650.0 실행 48272763164(head a6476a0b13)의 linux-x86_64 체크에서 `moai::test_home_guard enforce_fails_a_test_that_writes_into_its_home`이 실패했어요(기대 exit 1, 실제 0; tests/test_home_guard.rs:95). 원인(가설, 확인 필요): 144행의 `find "$d" -newer "$ref"`는 엄격히 더 새로운 것만 잡는데 Linux 커널은 파일 시각을 거친 시계 틱으로 찍어서 `ref` 만들기 직후 같은 틱에 쓴 파일은 mtime이 `ref`와 같아 놓쳐요. 가드가 실제로 약해진 상태라 고쳐요. macOS의 나노초 시각에서는 재현되지 않아요.

## Docs

none: 사용자 문서 변화는 없다. 래퍼의 계약(시작 줄 주석)과 코드 주석으로 기록한다.

## Non-goals

- 가드를 약하게 만드는 방식(허용 목록 추가, 검사 생략)은 하지 않는다(카드 금지, 리더 디스패치).
- 기준 파일보다 오래된 시각으로 일부러 쓰는 파일(backdated write)을 잡는 확장은 이 카드 밖이다(틱 대기로도 못 잡는 별개 구멍).
- macOS에서 Linux 결과를 주장하지 않는다: Linux 증거는 CI 로그 또는 Linux 실행 기록으로 낸다.

## Interview

- Q1: 이 변경을 승인할 것인가 — ref 생성 뒤 틱 대기, 상한 2초 소진 시 기존 비교(가드 약화 없음), tier 2? → A: 승인. 위임 결정 131로 리더가 기록했어요(USER-DECISION C-909 노트, 결정 로그 152행; digest sha256:23ffd91436f3f73fc452b5b58892d2e4f1a6b551a01005b516f77544e7abf17b를 리더가 `moai spec show`로 직접 읽어 확인).
- Q2: Linux 실측 증거는 어떻게 낼 것인가? → A: 컨테이너 실행 기록 또는 다음 release run의 linux 체크 로그. Mac에서 Linux 결과를 주장하지 않는다(리더 디스패치).

## Requirements

- REQ-1: When the wrapper has made the reference file, it shall not start the test until a freshly created probe file is strictly newer than the reference, so a write inside the test can no longer share the reference's coarse timestamp.
- REQ-2 (REQ-1): IF the clock does not advance past the reference within a bounded wait, THEN the wrapper shall report that on its log path and proceed with the existing comparison, so the guard is never weaker than it is today.
- REQ-3: When the wrapper runs with `MOAI_HOME_GUARD_LOG` set, it shall append a `kind=ref_tick` detail line that records how many wait rounds it took. · failure: none — a log line cannot fail.

## Acceptance

- AC-1 (REQ-1): 같은 틱 조건에서도 HOME 쓰기를 잡는 테스트가 Linux에서 통과한다 · verify: Linux 컨테이너 `cargo nextest run --locked --offline --test test_home_guard`(도커가 가능하면) 또는 다음 release run의 linux 체크 로그
- AC-2 (REQ-3): 가드 뮤턴트 — wait 블록을 되돌리면 ref_tick 줄을 요구하는 테스트가 실패한다 · verify: 뮤턴트 실행 기록(READY 노트의 `guard-mutant:` 줄)
- AC-3: macOS에서 기존 test_home_guard 테스트가 모두 통과한다 · verify: `cargo nextest run --locked --offline --test test_home_guard`
- Linux 실측(AC-1의 CI 쪽)은 이 Mac에서 주장하지 않는다: 컨테이너 실행 기록 또는 다음 release run 로그로 증명한다.

## Scope

- write: `tools/test_home_guard.sh`, `tests/test_home_guard.rs`, `.moai/specs/SPEC-20261209-home-guard-tick/`
- read-only: `tests/fixtures/test_home_guard/`(기준 파일), release run 48272763164 로그
- forbidden: 기준 파일(`tests/fixtures/test_home_guard/baseline.tsv`)과 래퍼의 비교 범위를 줄이는 모든 변경

## Plan

1. `tools/test_home_guard.sh`: `ref` 생성 뒤 틱 대기 블록 — 새 probe(mktemp, `$t` 아래, 고유 이름)를 만들어 `find <probe> -newer "$ref"`가 비지 않을 때까지 짧은 sleep으로 반복(상한 2초), probe는 즉시 지움; 소진 시 로그 줄 하나 남기고 진행(REQ-2).
2. 같은 블록이 `MOAI_HOME_GUARD_LOG`에 `HOME-GUARD-DETAIL: kind=ref_tick waited=<n>` 줄을 남김(REQ-3).
3. `tests/test_home_guard.rs`: (a) log를 켜고 stray 쓰기 테스트를 돌려 `kind=ref_tick` 줄을 요구하는 새 테스트(뮤턴트의 판정 대상), (b) 기존 테스트 전부 유지.
4. 검증: macOS `cargo nextest run --locked --offline --test test_home_guard` 전부 통과, 가드 뮤턴트 실행(롤백 사본에서 새 테스트 실패, exit 기록), Linux 증거는 컨테이너 또는 다음 release run.

## Risks

- 틱 대기는 테스트 바이너리 하나당 최대 한 틱(수 ms)을 더한다: 200여 바이너리라도 수 초 이내예요. probe는 `$d` 밖 고유 이름이라 병렬 nextest와 부딪히지 않아요.
- 시계가 얼어 붙은 병적 환경에서는 상한 소진 후 오늘과 같은 비교로 진행해요(가드가 오늘보다 약해지지 않고, 모든 테스트를 죽이지 않아요).
- macOS에서는 같은 틱 조건이 재현되지 않아요(나노초 시각): 뮤턴트는 ref_tick 줄 존재 검사로 전 호스트에서 판정하고, Linux 실제 동작은 AC-1의 기록으로 증명해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 틱 대기 방식을 선택한다(목록 비교 같은 더 큰 재설계 대신 최소 변경; 가드를 약하게 하지 않는다) | 카드 할 일 절, 리더 디스패치(2026-12-09) | wait 블록을 되돌리면 원래 비교로 돌아감 |
| D-2 | tier 2 — 저장소 자체 검사 도구 경로라 감사 기준의 floor가 걸린다; 위임 결정 131로 리더가 승인 기록 | 리더 디스패치(오케스트레이션 msg, 2026-12-09), `references/audit.md` floor의 "the repository's own check tools" | 승인 줄을 지우면 draft로 돌아감 |

## Result

이어받은 레인(elijah, 2026-12-09)이 구현을 마쳤어요. 커밋 네 개: e072c0055d(SPEC 초안), 7454386e6b(승인 전사 — USER-DECISION 노트, 위임 결정 131, 결정 로그 152행), 327d50db7d(틱 대기 수정 + 가드 테스트), 18ae8afef3(needless borrow 하나). 이 Result는 그다음 커밋에 실려요. head와 받은 체크는 READY 노트에 있어요.

- AC-1 not_run(이 호스트) — Linux 실측은 이 Mac에서 주장하지 않아요. Docker(rust:latest, linux)로 세 번 시도했어요: ① rustc가 SIGKILL(OOM — Docker VM이 8GB) ② 컨테이너 EOF ③ 도커 데몬 다운. 데스크톱 앱을 레인에서 띄우지 않고 남겨 두었고, Linux 증거는 다음 release run의 linux 체크 로그로 채워요(카드 기준 1 대기 — 리더의 C-896과 같은 패턴).
- AC-2 met — 가드 뮤턴트: 스크립트를 수정 전으로 되돌리고 `the_ref_tick_wait_is_recorded_and_a_stray_write_is_caught`를 실행 → FAILED(heavy-slot exit 101, 0 passed/1 failed) → 복원(`git status --short` 청결). READY 노트의 `guard-mutant:` 줄이 같은 기록이에요.
- AC-3 met — macOS `cargo test --locked --offline --test test_home_guard` 57 passed/0 failed(heavy-slot exit 0), `cargo clippy --offline --locked --all-targets -- -D warnings` exit 0.
- 구현 세부: ref 생성 뒤 새 probe(mktemp, `$t` 아래 고유 이름, `$d` 밖)가 ref보다 엄격히 새로워질 때까지 최대 50×10ms 대기(분수 sleep 불가 시 1초 1회 후 진행), 소진 시 기존 비교로 진행해 가드가 오늘보다 약해지지 않아요. `kind=ref_tick waited=<n>` 줄은 detail_body(터치·비용인 실행만)에서 출력해 "청결·용인 실행은 detail 줄 없음" 계약을 지켜요 — 처음엔 대기 블록에서 무조건 출력해 tolerated·quiet 계약 테스트 2개가 빨간이 됐던 것을 고쳤어요.
- tier: `moai bundle check C-909=18ae8afef3`가 audit_floor 1로 판정했어요 — SPEC은 tier 2 가정으로 승인됐지만 도구 판정을 따르고, 승인된 SPEC은 그대로 유지해요.
- not_run: ai-slop-reviewer 스킬(이 세션의 스킬 목록에 없음), Windows·Linux 실측(위에 적음).
