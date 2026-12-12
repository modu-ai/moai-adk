---
id: SPEC-20261209-card-review-spec-link
title: "tier 2 카드의 SPEC 연결 누락을 READY·리뷰 단계에서 막아요"
status: approved
revision: 1
created: 2026-12-09
approval: {by: user, at: 2026-12-09, basis: "사용자 위임(결정 131)에 따라 리더가 추천대로 승인: 결정 로그 132행, 카드 노트 13746 (D-1 card spec-gate, D-3 단일 card land 안 막음, D-4 거절 바로 켬, D-5 승인 안 된 SPEC도 거절)", digest: "sha256:1b283b923918058a40b48e5826ce164bc9be04433a8a7ec43f0b78ec2928a42c"}
---

# tier 2 카드의 SPEC 연결 누락을 READY·리뷰 단계에서 막아요

## Intent

tier 2 바닥 경로를 바꾸는 head의 카드에 승인된 SPEC 연결이 없으면, 지금은 `card land-batch`에서야 `no_spec`으로 빠져요. 2026-12-09에 SPEC 승인과 승인 줄까지 끝난 카드 하나가 카드 연결이 없어 묶음에서 빠졌고, 다른 카드도 같은 이유로 빠졌어요. `card submit`에는 같은 게이트가 이미 있지만 손으로 쓴 READY 노트 뒤의 `card review`에는 없어서 구멍이 남아 있어요. 이 SPEC은 구멍을 `card review`에서 막고, SPEC 트레일러와 카드 연결이 다르면 경고하고, 랜딩 전에 같은 검사를 읽기 명령으로 보여 줘요. 이 흐름의 사용자는 리더와 레인이에요.

## Interview

- Q1: tier 2 카드의 SPEC 연결 누락을 랜딩보다 앞에서 막을까요? → A: 네, READY·리뷰 단계에서 막아요 (사용자 지시, 결정 로그 125, 이 SPEC의 카드 본문과 리더 전달문)
- Q2: SPEC 트레일러와 카드 연결이 다르면 어떻게 할까요? → A: 경고만 해요 (같은 지시의 요구 2)
- Q3: 랜딩 전에 같은 검사를 보여 줄까요? → A: 네, 읽기 명령으로 보여 줘요 (같은 지시의 요구 3)
- Q4: 읽기 명령의 자리, 승인 안 된 SPEC의 거절, 단일 랜딩, 거절을 바로 켤지는요? → A: 아직 안 물었어요. 아래 Decisions D-1, D-3, D-4, D-5의 기본값으로 쓰고 사용자의 승인으로 정해요.

## Docs

none: 이 검사는 "tier 2 카드는 제출 전에 승인된 SPEC을 연결한다"는 기존 규칙을 `card review`에도 같게 적용할 뿐이에요. 새 읽기 명령의 사용법은 그 명령의 `--help`가 알려 줘요.

## Non-goals

- 단일 `card land`가 SPEC 연결 없는 tier 2 head를 거절하게 하지 않아요(기본값; D-3). 필요하면 다른 SPEC으로 해요.
- `src/card/land/**`와 `src/card/land.rs`는 건드리지 않아요. 랜딩 묶음의 `no_spec` 판정은 그대로예요.
- 문서 사이트와 스킬 본문은 바꾸지 않아요.
- 손으로 쓴 READY 노트(`card note`)에 새 거절을 넣지 않아요(D-6).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a card holder runs `card review` and the head of the reserved branch changes a tier 2 floor path while the card names no approved SPEC, the `card review` command shall refuse before it writes anything.
- REQ-2 (REQ-1): IF `card review` refuses for a missing or unapproved SPEC, THEN the answer shall name the floor paths, the problem and the fix `moai card spec <card> <SPEC-ID>`.
- REQ-3 (REQ-1): IF `card review` refuses for a missing or unapproved SPEC, THEN the ledger shall stay as it was, with the card still `active`.
- REQ-4 (REQ-1): IF the reserved worktree, its branch, its head, the integration branch or the profile cannot be read, THEN `card review` shall go on as before and answer `spec_gate.checked: false` with the reason, without a refusal and without a `warnings` entry.
- REQ-5: The `card submit` refusal and the `card review` refusal shall use one shared gate function and one refusal text.
- REQ-6: When `moai card spec-gate <card> [--head <40hex>]` runs, the command shall read the ledger and git objects only and answer the verdict, the floor paths and the problem text that `card review` gives for the same head, with `writes: false`.
- REQ-7 (REQ-6): IF the head or the profile cannot be read, THEN `card spec-gate` shall answer the verdict `not_checked` with the reason and exit 0.
- REQ-8: When the `Moai-Spec` trailers of the commits from the merge base to the head name a SPEC other than the card's linked SPEC, or name one while the card has none, `card review` and `card spec-gate` shall answer a warning that names both ids · failure: none — a warning is not a refusal and an unreadable range is REQ-4's `checked: false`.
- REQ-9: The trailer mismatch warning shall never make `card review` refuse.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): a head that changes a tier 2 floor path on a card with no SPEC link is refused by `card review`; the answer names the floor path and `moai card spec`; the card stays `active` and no `card.review` event exists · verify: `cargo test --locked --test card card_review_spec_link_cli::review_refuses`
- AC-2 (REQ-1): a floor head with an approved linked SPEC passes and answers `spec_gate.tier` 2; a non-floor head with no link passes; a floor head with a linked but unapproved SPEC is refused · verify: `cargo test --locked --test card card_review_spec_link_cli::review_accepts`
- AC-3 (REQ-4): a card taken with no worktree or branch, or with a worktree path that does not exist, reviews as before with `spec_gate.checked: false` and `warnings` empty; the existing review tests stay green · verify: `cargo test --locked --test card -- card_review_spec_link_cli::review_without_worktree card_work_cli:: card_review_lease_hold_cli:: card_land_batch_cli:: card_land_boundary_cli::`
- AC-4 (REQ-5): `card submit` still refuses with its earlier wording and now uses the shared gate · verify: `cargo test --locked --test card card_submit_cli::`
- AC-5 (REQ-6, REQ-7): `card spec-gate` answers the same verdict, floor paths and problem text as the refused review, writes no event, and answers `not_checked` with exit 0 for an unreadable head; its help starts with `Reads the ledger only.` · verify: `cargo test --locked --test card -- card_review_spec_link_cli::spec_gate_command card_cli::`
- AC-6 (REQ-8, REQ-9): a head whose commit trailer names another SPEC than the card's link gives a warning with both ids in `card review` and in `card spec-gate`, and the review still succeeds · verify: `cargo test --locked --test card card_review_spec_link_cli::review_warns`
- AC-7 (REQ-5): the new code starts no process of its own and names no raw git runner · verify: `cargo test --locked --test landcore_boundary_scan --test home_write_scan --test test_area_layout`

## Scope

- write: `.moai/specs/SPEC-20261209-card-review-spec-link/spec.md`
- write: `src/card/spec_link.rs`
- write: `src/card/work.rs`
- write: `src/card/submit.rs`
- write: `src/landcore/mod.rs`
- write: `tests/card/card_review_spec_link_cli.rs`
- line-lease: `src/ops/card.rs`
- line-lease: `tests/card/main.rs`
- read-only: `src/gate.rs`
- forbidden: `src/card/land/batch.rs`
- forbidden: `src/card/land/check.rs`
- forbidden: `src/card/land.rs`

## Plan

1. SPEC와 승인. 승인 전에는 코드를 쓰지 않아요.
2. `src/card/spec_link.rs`: `status_at`(head의 SPEC을 읽는 판정)과 `spec_gate`(기준 팁, 바닥 경로, 연결 판정, 트레일러 비교)와 공통 거절 문구. 이 파일은 랜딩 경계 스캔 대상이라 프로세스를 직접 시작하지 않고 `landcore`와 `landed`의 이름 있는 함수만 불러요.
3. `src/landcore/mod.rs`: `git log --no-merges`의 trailers 서식으로 범위의 `Moai-Spec` 값을 읽는 함수.
4. `src/card/work.rs`: `review_keeping_with_hold`가 트랜잭션 앞에서 게이트를 불러요. 읽을 수 없으면 `checked: false`만 남겨요.
5. `src/card/submit.rs`: 안에 있던 같은 검사를 공통 함수 호출로 바꿔요(이 파일을 쥔 카드가 있으면 그 뒤에 해요).
6. 읽기 명령 `card spec-gate`: 동작은 `spec_link.rs`, 연결 한 줄은 `src/ops/card.rs`를 `card line-lease`로 써요.
7. 테스트: 새 파일 `tests/card/card_review_spec_link_cli.rs`와 `tests/card/main.rs`의 `mod` 한 줄(`card line-lease`).
8. READY: `cargo fmt --all`, `moai check affected --card`, tier 2의 guard-mutant 줄.

## Risks

- 안 읽히는 워크트리·브랜치를 거절로 다루면 기존 리뷰 테스트 여러 개가 깨져요. 그래서 안 읽힘은 `checked: false`로만 두고 AC-3이 같이 돌려 알아봐요.
- 공통 함수가 submit의 바닥 경로 목록 기준(`TIER2_PREFIXES`)과 달라 목록이 조금 달라질 수 있어요(`gate::on_floor` 기준으로 맞춰요). AC-4가 submit의 거절 문구가 그대로인지 확인해요.
- 거절이 바로 켜지면(D-4) 연결 없이 잘못 제출하던 레인이 한 번 멈춰요. 기존 `card submit`과 같은 규칙이라 오탐은 드물 거라고 보지만 `## Result`에 실제 막힌 횟수를 적어요.
- `tests/card/` 접두를 다른 카드가 잡고 있어 새 파일이 겹쳐 보여요. 겹침은 거절 사유가 아니고 파일은 새 파일 하나예요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 랜딩 전 읽기 명령은 새 읽기 전용 동작 `card spec-gate <card> [--head <40hex>]`로 둔다. 선택지: (b) `card show --head`, (c) head 하나짜리 `land-batch --preflight`, (d) `card review --preflight`. | 기본값. `card show`는 "레저만 읽는다"는 계약이 깨지고, `land-batch --preflight`는 리더 세션과 head 2개 이상이 필요하며 바닥 파일을 건드리고, `card review`는 홀더·세대로 막혀 리더가 못 불러요. | 동작 하나와 그 `mod`·연결 한 줄을 지워요 |
| D-2 | SPEC 트레일러와 카드 연결이 다르면 경고만 한다(거절 아님). | 리더 지시(요구 2). 후속 카드는 커밋과 연결이 정당하게 다를 수 있어요. | 경고 한 곳을 지워요 |
| D-3 | 단일 `card land`는 이번에 연결 없는 tier 2 head를 거절하지 않는다. 선택지: 거절하게 하되 `src/card/land.rs`(바닥 경로)를 넓히는 별도 SPEC. | 기본값. 단일 랜딩은 합침 커밋이 없어 카드 연결을 트레일러로 쓰지 않고, tier 2 판정은 독립 PASS를 이미 요구해요. | 해당 없음(바꾸지 않아요) |
| D-4 | 거절을 바로 켠다(관찰 단계 없음). 선택지: 프로필 키로 관찰 먼저 하고 켜기는 별도 결정. | 기본값. 카드 기준 1이 "거절돼요"이고 `card submit`과 랜딩이 같은 규칙을 이미 켜 두었어요. 관찰은 공유 파일 `src/profile.rs`를 건드려요. 막힌 횟수는 `## Result`에 적어요. | 게이트 호출 한 줄을 지워요 |
| D-5 | 연결은 있는데 승인 안 된 SPEC도 `card review`에서 거절한다. 선택지: 연결 없음만 거절. | 기본값. `card submit`과 같은 규칙이라 손으로 쓴 READY 길이 더 약하지 않게 돼요. | 판정을 `연결 없음`으로 좁혀요 |
| D-6 | 손으로 쓴 READY 노트(`card note`)에는 새 거절이나 경고를 넣지 않는다. 선택지: 노트의 `head=`로 경고만. | 기본값. 노트 뒤에 곧 `card review`가 따라서 거기서 막혀요. | 해당 없음 |
| D-7 | 읽기 명령은 거절 판정도 종료 코드 0으로 답하고 `verdict: refuse\|ok\|not_checked`를 담는다. 선택지: `card land --preflight`처럼 거절이면 0이 아닌 종료 코드. | 기본값. 리더가 여러 카드를 훑을 수 있어요. | 종료 코드 규칙 한 곳을 바꿔요 |
| D-8 | 워크트리나 브랜치가 없는 예약은 거절하지 않고 `checked: false`로만 알린다. 선택지: 읽을 수 없음을 거절로. | 기본값. 거절로 하면 기존 리뷰 테스트가 깨져요. | 해당 없음 |
| D-9 | 등급은 tier 2로 둔다(게이트 의미가 바뀌어요). 이 변경 자체는 `src/card/land/**`를 쓰지 않아 바닥 경로에 걸리지 않을 수 있어요. | 리더 지시(결정 125). 사용자가 tier 2로 정했어요. | 해당 없음 |

## Result

아래 명령은 모두 head `20a9e2924820653b5183ff16a58c02b28c2b5781`에서 돌렸고 종료 코드는 모두 0이에요. 이 head는 코드 head `c56300dc71f5bfb2561096df06becb3774863b8b`와 SPEC 텍스트만 달라요.

- AC-1: met — `cargo test --locked --test card card_review_spec_link_cli::review_refuses`가 2개 통과, 0개 실패예요(`review_refuses_floor_head_without_spec_link`, `review_refuses_floor_head_with_unapproved_spec`).
- AC-2: met — `cargo test --locked --test card card_review_spec_link_cli::review_accepts`가 3개 통과예요(`review_accepts_floor_head_with_approved_spec`, `review_accepts_non_floor_head_without_link`, `review_accepts_floor_head_of_a_card_that_changes_nothing`). 승인 안 된 SPEC을 거절하는 부분은 AC-1의 두 번째 테스트(`review_refuses_floor_head_with_unapproved_spec`)가 덮어요.
- AC-3: met — `cargo test --locked --test card -- card_review_spec_link_cli::review_without_worktree card_work_cli:: card_review_lease_hold_cli:: card_land_batch_cli:: card_land_boundary_cli::`가 116개 통과, 0개 실패예요.
- AC-4: met — `cargo test --locked --test card card_submit_cli::`가 26개 통과예요.
- AC-5: met — `cargo test --locked --test card -- card_review_spec_link_cli::spec_gate_command card_cli::`가 28개 통과예요(`spec_gate_command` 테스트 5개와 `card_cli` 테스트 23개).
- AC-6: met — `cargo test --locked --test card card_review_spec_link_cli::review_warns`가 2개 통과예요.
- AC-7: met — `cargo test --locked --test landcore_boundary_scan --test home_write_scan --test test_area_layout`가 4개, 37개, 16개 통과예요.

구현 쪽 측정값은 구현 에이전트가 보고한 값이에요. `cargo clippy --offline --locked --all-targets -- -D warnings`와 `cargo fmt --all --check`는 구현 트리에서 종료 코드 0이었고(로그는 `target/agent-thomas/clippy.log`), `card_work_cli::`는 27개, `card_cli::`는 23개, `help_layout`은 14개 통과였어요.

### Guard mutants

아래 네 줄은 각각 보호하는 코드를 지웠을 때 해당 테스트가 종료 코드 101로 실패했고, 코드를 되돌린 뒤 `git status --short`가 비어 있는 것까지 확인했어요.

- guard-mutant: `review_refuses_floor_head_without_spec_link` | `review_keeping_with_hold`에서 SPEC 게이트의 거절 return을 지움 | exit 101
- guard-mutant: `spec_gate_command_matches_review_and_writes_nothing` | `spec_gate_answer`에서 refuse 판정을 지움 | exit 101
- guard-mutant: `review_warns_when_head_trailer_names_another_spec` | `review_keeping_with_hold`에서 트레일러 불일치 경고를 지움 | exit 101
- guard-mutant: `review_without_worktree_is_not_checked` | `review_spec_gate`에서 폴더가 아닌 경우의 분기를 지움 | exit 101

### Gaps and deviations

- `card submit`은 이제 게이트를 돌릴 수 없는 tier 2 범위도 이유를 밝히고 거절해요. 이전 코드에는 이 경우가 없었고 이 분기를 덮는 테스트도 없어요(`not_run`).
- `card spec-gate`는 `--head` 없이 부르면 예약된 워크트리 폴더가 있는지 확인하지 않아요(git 객체만 읽어요). `card review`는 폴더가 없으면 `checked: false`로 답해요. 의도한 차이예요.
- AC-3과 AC-5의 `verify:` 줄 두 개는 cargo가 `--` 앞에 필터 하나만 받아서 필터를 `--` 뒤로 옮겨 다시 썼어요. `verify:` 줄은 승인 digest 밖이라 승인은 그대로예요.
- D-4대로 거절을 바로 켰어요. 관찰 단계가 없었고 실제 카드에서 이 게이트가 몇 번 거절했을지는 재지 않았어요(`not_run`).
- `moai check affected --card`와 독립 감사는 아직 돌지 않았어요. 레인의 READY와 감사자의 단계에서 해요.

### Observation

관찰 단계 없이 켰기 때문에 거절 횟수의 사전 측정값은 없어요. 지금부터 `card review`와 `card submit`의 거절 횟수는 레저 이벤트로만 세요. 오탐이 있었는지는 실제 카드로 재지 않았어요(`not_run`).
