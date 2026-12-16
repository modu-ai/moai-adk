---
id: SPEC-20261216-card-status-liveness-holder
title: "card status liveness 테스트의 홀더 조건 명시와 실패 진단"
status: draft
revision: 1
created: 2026-12-16
branch: spec/card-status-liveness-holder-20261216
---

# card status liveness 테스트의 홀더 조건 명시와 실패 진단

## Intent

`card status`의 liveness 테스트는 heavy-slot 홀더를 띄워 60초 안에 stage가 `local_test`가 되기를 기다리는데, macOS 릴리스 CI에서 그 60초가 지나도 `running`에 머문 적이 있어요. 테스트가 홀더의 stdout·stderr를 버려서 홀더가 규칙 때문에 기다렸는지 거절로 끝났는지 로그에 남지 않았고, 원인은 아직 미확정이에요(가설은 카드 노트의 holder-hypothesis). 읽는 사람은 이 테스트가 다시 빨개질 때 로그만으로 원인을 읽어야 하는 검증자예요.

## Docs

`none:` — 제품 동작 변화는 없어요. 이 SPEC은 테스트만 고쳐요: 홀더를 띄우기 전 임시 HOME의 슬롯 폴더에 기계 규칙을 끄는 limits 파일을 쓰고, 홀더의 stderr를 남기며, 시간이 지나면 실패 메시지가 홀더의 종료 유무·종료 코드·stderr 마지막 줄·슬롯 폴더 기록을 말해요.

## Non-goals

- 제품 코드(src/**)의 어떤 변경도 없어요 — heavy-slot의 규칙·기본값·거절 코드는 그대로예요.
- 다른 파일의 홀더 기반 테스트(tests/heavy_slot_fifo_cli.rs 등): 각자 `--dir` 폴더를 쓰고 이 빨간 김과 무관해요.
- 테스트 단언의 완화: `local_test`여야 한다는 것과 상태를 쓰지 않는다는 것은 그대로예요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: Before it spawns the holder, the liveness test of `card status` shall write `limits.json` into the temporary HOME's slot folder naming `max` 1 and turning the machine rules off (`min_free_gb` 0, `max_swap_pct` 100, `min_mem_free_pct` 0, `min_cpu_free_pct` 0, `max_load_pct` 0), so the holder takes a slot whatever the machine is doing.
- REQ-2: The liveness test shall keep the holder's stderr in a pipe instead of discarding it.
- REQ-3 (REQ-2): IF the wait runs out before the stage is `local_test`, THEN the failing message shall name the holder's running-or-ended state and exit code, the last lines of its stderr, and the records of the slot folder, so the cause is readable from that message alone.
- REQ-4: The file's holder spawning shall live in one helper that writes the limits file and keeps the stderr, so another holder-based test states the same conditions through it.
- REQ-5: A test shall show the failing message's diagnostics for a holder that can never reach `local_test`, asserting the message carries the exit code and the slot folder's records.
- REQ-6: The test's assertions shall stay as they are: the stage reaches `local_test` within the wait, and a status read changes no ledger state byte.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-6): the liveness test passes on this Mac with the limits file in place and keeps both assertions · verify: `moai heavy-slot-acquire --name agent-isaac -- cargo test --locked --offline --test card card_status_cli::` (exit 0, command and code quoted in the READY)
- AC-2 (REQ-3, REQ-5): the diagnostics test fails nothing and its message names an exit code and the slot folder · verify: the same `cargo test` run, the test `liveness_diagnostics_name_the_holder_when_it_cannot_reach_local_test`
- AC-3 (REQ-4): the helper is the one spawning site of holders in this file · verify: the same `cargo test` run plus the file read in the Result
- AC-4: the GitHub card check passes on the head the READY names · verify: `moai card ci-check C-1116 --generation <g>` with `result=PASS`

## Scope

- write: `tests/card/card_status_cli.rs`
- write: `.moai/specs/SPEC-20261216-card-status-liveness-holder/**`
- read-only: `src/heavy_slot.rs` — the limits keys and the slot folder path the test names
- read-only: `src/card/status.rs` — the liveness facts the test reads
- forbidden: `src/**` (product code — the card forbids it), `Cargo.toml`, `tests/fixtures/help/`

## Plan

1. 가설 노트(완료, note 15509 holder-hypothesis): 기계 규칙이 러너에서 홀더를 막았을 가능성과 규칙별 근거.
2. 이 SPEC을 쓰고 커밋한 뒤 `moai bundle check C-1116`으로 등급을 읽어요(2면 LANE-BLOCKED).
3. 테스트 수정: 슬롯 폴더 경로·limits 작성·홀더 띄우기(kept stderr)를 한 헬퍼로, 실패 메시지 빌더(종료 유무·코드·stderr 꼬리·슬롯 폴더 기록), 거절 limits로 즉시 죽는 홀더의 진단 테스트, 기존 liveness 테스트는 헬퍼를 쓰고 단언은 그대로.
4. `cargo fmt --all` → 로컬 Mac heavy slot에서 그 모듈 한 번 → clippy → 커밋 → `moai card ci-check C-1116 --generation <g>` → READY(로컬 명령·종료 코드 포함) → 같은 라운드 LANE-DONE.

## Risks

- limits 파일의 키는 `deny_unknown_fields`라 철자가 다르면 홀더가 아예 실행을 거절해요 — 진단 테스트가 그 모양도 같이 잡아요(거절이면 실패 메시지에 종료 코드와 사유가 나와요).
- macOS의 메모리 압박 4단계 거절은 limits로 못 끄는 상수예요 — 러너가 그 단계면 여전히 막히고, 그때는 실패 메시지의 거절 사유로 원인이 남아요.
- 진단 테스트가 75 코드와 슬롯 폴더 문구를 단언해요: heavy-slot의 거절 문구가 바뀌면 이 테스트가 먼저 알려줘요 — 의도된 고정이에요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 규칙 해제는 limits.json(임시 HOME의 슬롯 폴더)으로 해요 | heavy-slot의 규칙은 그 파일만 풀 수 있고(#2930 R-2), 제품 코드·환경 변수 우회는 없어요 | 기본 규칙으로 되돌림(테스트가 다시 러너 상태를 탐) |
| D-2 | 진단 검증은 거절 limits로 죽는 실제 홀더를 띄우는 새 테스트로 해요 | 실패 메시지의 내용을 실제 홀더의 stderr·기록으로 증명하고, 60초 기다림 없이 빨리 끝나요 | 리포트 빌더만의 단위 테스트로 약화 |
| D-3 | stderr는 끝까지 읽어 마지막 줄만 메시지에 넣어요 | 원인은 보통 마지막 거절·대기 줄에 있어요 | 전문을 넣는 개정 |

## Result

완료(2026-12-16, head 76ecc55643f0930aa1d8dc1612d7b8ee6a403a90 + SPEC Result 커밋). macOS 릴리스 CI에서 liveness 테스트가 60초 안에 local_test가 되지 않던 일(C-1116)의 테스트 쪽 보강이에요. 원인 가설과 근거는 카드 노트 15509(holder-hypothesis)에, 제품 코드는 한 줄도 안 바꿨어요.

바뀐 경로: tests/card/card_status_cli.rs(슬롯 폴더 헬퍼 slot_dir, limits 작성 write_limits, 홀더 띄우기 spawn_holder — stdout·stderr 파이프 유지, 실패 리포트 holder_report·pipe_tail·slot_report·read_pipe_tail, 기존 liveness 테스트의 헬퍼 전환과 진단 panic, 새 테스트 liveness_diagnostics_name_the_holder_when_it_cannot_reach_local_test)과 이 SPEC.

검증(전부 이 세션이 heavy-slot에서 실행, Mac):
- `moai heavy-slot-acquire --name agent-isaac --max 3 -- cargo test --locked --offline --test card card_status_cli::` → **12 passed, 0 failed, exit 0**(2026-12-16 21:41 KST). 그 순간 기계는 cpu free 2%(rule off)였고 홀더는 즉시 슬롯을 잡았어요 — 기계 여유가 홀더를 막던 조건이 limits 파일로 사라진 실증이에요.
- `cargo clippy --offline --locked --all-targets -- -D warnings` → exit 0(2026-12-16 21:45 KST). `cargo fmt --all` 적용 후.
- GitHub 카드 체크는 `moai card ci-check C-1116 --generation 1`의 체크 결과(result=PASS, runner=actions-linux)가 READY의 증거예요.

기준 대응: AC-1·AC-3은 위 로컬 실행과 헬퍼 구조, AC-2는 진단 테스트(리포트에 exited 75, "heavy-slot: … not started", limits.json 기록), AC-4는 ci-check 결과예요.

남은 것: 없음. 원인 확정은 다시 빨개지면 실패 메시지의 홀더 상태·stderr·슬롯 폴더 기록으로부터예요(이 카드의 목적).
