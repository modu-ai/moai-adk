---
id: SPEC-20261215-card-size-cap
title: "카드 크기 상한 알림"
status: approved
revision: 1
created: 2026-12-15
approval: {by: user, at: 2026-12-15, basis: "승인 (권장), 리더 노트 15420, 결정 로그 362", digest: "sha256:298e3ef7d49d3e9d9fc102f563bdfb393192d3683484042e4c5fc17fad182dd9"}
---

# 카드 크기 상한 알림

## Intent

한 카드는 한 번의 랜딩이어야 해요. 2026-12-15 측정에서 랜딩 크기 중앙값이 353줄, p90이 1510줄이었어요. 제출 때 바뀐 줄 수를 재서 상한을 넘으면 알리고, 제출을 막는 관문은 새로 세우지 않아요.

## Docs

`moai card submit`의 READY 노트에 `size:` 줄이 생기고, 상한(기본 300줄)을 넘으면 `size-warning:` 줄과 명령 결과의 `warnings`에 이유와 나누는 방법이 실려요. 상한은 프로필의 `work_flow.card_size_cap`(1 이상의 정수)으로 바꿔요. 예: `card_size_cap: 500`. 경고는 제출을 막지 않아요.

## Requirements

- REQ-1: When a card is submitted, the submit command shall write the lines added plus deleted between the base and the head (`git diff --numstat`, a binary file counts 0) as a `size:` line of the READY note.
- REQ-2 (REQ-1): IF the git diff cannot be read, THEN the submit command shall write `size: not_run` with the reason and go on.
- REQ-3: When the counted lines are above the cap, the submit command shall write a `size-warning:` line naming the count, the cap and how to split the card to the READY note and to the `warnings` of its answer.
- REQ-4 (REQ-3): IF the count is above the cap, THEN the submit command shall still end the card in `review`.
- REQ-5: Where `work_flow.card_size_cap` is set in the project profile, the submit command shall use it as the cap, else 300.
- REQ-6 (REQ-5): IF `work_flow.card_size_cap` is 0, THEN the profile check shall refuse the profile with a message that names the key.

## Acceptance

- AC-1 (REQ-1, REQ-2): the READY note holds `size: <n> lines (cap <c>)` for a fixture head, and `size: not_run` when the diff cannot be read · verify: `cargo test --lib card::submit::tests::size_line`
- AC-2 (REQ-3, REQ-4): a head one line above the cap writes `size-warning:` and a `warnings` entry, and the submit still ends in `review`; a head exactly at the cap writes none · verify: `cargo test --lib card::submit::tests::size_warning_boundary`
- AC-3 (REQ-5, REQ-6): a profile with `card_size_cap: 5` moves the boundary to 5 lines; `0` is refused · verify: `cargo test --lib profile::tests::card_size_cap`

## Scope

- write: `src/card/submit.rs`
- write: `src/card/size_cap.rs`
- write: `src/card/mod.rs`
- write: `src/profile.rs`
- write: `src/gate.rs`

## Plan

1. `src/card/size_cap.rs`: `count_lines(dir, base, head)` and `warning_text(lines, cap)`.
2. `src/profile.rs`: the `card_size_cap` key and its check (shared file, through `card line-lease`).
3. `src/card/submit.rs`: read the cap, count, add the `size:` and `size-warning:` lines and the `warnings` entry.
4. Tests for the three acceptance lines.

## Interview

- Q1: 이 SPEC 1판을 승인할까요? → A: 승인(권장, 2026-12-15, 사용자. 리더 노트 15420, 결정 로그 362).

## Result

- 구현: `src/card/size_cap.rs`(줄 수 세기·경고 문구), `src/card/submit.rs`(READY 노트의 `size:`·`size-warning:` 줄과 결과의 `warnings`), `src/profile.rs`의 `work_flow.card_size_cap`(기본 300, 0은 거절), `src/gate.rs`의 OFF 목록 한 줄.
- 확인: `cargo test --lib -- card::submit::tests card::size_cap profile::tests::card_size_cap gate::tests` 64건 통과(`size_line`, `size_warning_boundary`, `card_size_cap` 포함). 실제 저장소 대상의 `card submit` 실행은 이 제출이 처음이에요.
- 남은 것: 없음. 상한은 알림만 하고 제출을 막지 않아요.
