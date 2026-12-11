---
id: SPEC-20261211-single-session-review
title: "단일 세션 모드의 리뷰: moai가 별도 리뷰 세션을 띄우고 그 세션이 자기 id로 판정해요"
status: approved
revision: 1
created: 2026-12-11
branch: task/939-single-session-review-20261211
approval: {by: user, at: 2026-12-11, basis: "리더의 USER-DECISION 노트 14517과 결정 로그 219: 사용자가 리더 채팅에서 직접 승인했고 Q1~Q3는 추천안대로예요. 승인 digest는 리더가 노트에 적은 값이고 작성 레인이 같은 head 7fc4be7bf7에서 moai spec show로 같은 값을 읽어 확인하고 옮겨 적었어요.", digest: "sha256:4ffb075f4ce3a9603f747d7abacd853e8408adec1bb9c2b77d93c31629ab2442"}
---

# 단일 세션 모드의 리뷰: moai가 별도 리뷰 세션을 띄우고 그 세션이 자기 id로 판정해요

## Intent

리더도 레인도 없는 단일 세션에서는 제출(READY)에서 흐름이 끝나고 독립 리뷰가 비어 있어요(리뷰 방식 연구 C-933, 권고 R5). 사용자가 정했어요(결정 로그 173·174): 단일 세션 모드에도 "작성 세션과 다른 세션"의 리뷰를 넣되, 베타 모드 설정은 만들지 않아요. `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS=1`은 `moai cc|glm` 모든 모양이 똑같이 넘겨서(`session.rs` `HOST_ENV`, C-938) Claude Code의 실험 기능(에이전트 팀 포함)이 늘 꺼져 있어요. 그래서 작성 세션 안에서 팀원을 만드는 방식은 못 쓰고, 리뷰어는 moai가 직접 띄우는 별도 세션이에요.

리뷰어 지시문은 제품이 고정 양식으로 써요. 리뷰어가 저자의 주장(READY 노트의 원인 설명)을 먼저 읽으면 탐지율이 크게 떨어진다는 측정이 가장 강한 근거예요(arXiv:2603.18740 표 II, C-933 보고서 3절). 그래서 지시문에는 카드 기준·SPEC·head·base·diff 명령·검사 결과 경로만 들어가고, 저자의 서술과 대화 이력은 들어가지 않아요. 읽는 사람은 단일 세션을 쓰는 사용자예요.

## Docs

- `moai card review-session <card>`는 리더가 등록되지 않은 프로젝트에서, 리뷰 상태(`review`)인 카드의 현재 READY head 하나를 별도 리뷰 세션에게 맡겨요. 리뷰 세션은 moai가 띄우는 `claude -p` 실행이에요(`headless_run`의 한 함수를 거쳐요). 작성 세션은 기다리다가 결과 한 줄(`verdict: pass|fail` 또는 `no_verdict`)을 받아요.
- 리뷰어는 지시문에 적힌 순서대로 일해요: 카드 기준 → SPEC → diff → 검사 결과를 읽고 소견을 적은 뒤 `moai card verdict`로 자기 세션 id로 판정을 기록해요. moai는 판정을 대신 쓰지 않아요.
- tier 0·1만 이 길로 리뷰해요. tier 2나 위험 경로(`bundle check`의 floor 목록)는 거절하고 리더·에이전트 모드(`moai cc -l`, `moai cc -a`)를 안내해요. 리더가 등록돼 있으면 리더 배정이 우선이라 거절해요.
- 리뷰 세션은 작성 세션의 권한 모드를 물려받지 않아요. moai가 `dontAsk` 모드와 좁은 허용 규칙(읽기 전용 `git`, `moai card show`, `moai card verdict`)으로 띄워요. 도움말에 모드와 상한(턴·예산)을 적어요.
- 예: `moai card review-session <카드>` → `{"verdict":"pass","reviewer_session":"…","head":"…","run":"target/…"}`.
- 읽은 자료: `src/headless_run.rs`(`build`, `RunRole`), `src/card/verdict.rs`와 `src/ledger/workflow.rs`(`verdict_writer_block`: 예약을 가진 적 있는 세션은 판정 불가), `src/card/submit.rs`(`floor_tier`), `src/session.rs`(`HOST_ENV`), 리뷰 방식 연구 `~/.moai/reports/moai-adk/2026-12-10-review-method-research.md`, `.moai/specs/SPEC-20261122-headless-run-contract/spec.md`.

## Interview

- Q1: 요청자가 저자인 실행을 허용하는 새 `Review` 역할을 둘까요(`Audit`의 거절은 유지)? → A: 허용해요. 작성자는 리뷰 실행을 요청만 하고 판정은 띄운 세션이 쓰며, 작성자의 판정은 계속 거절돼요(결정 로그 219).
- Q2: 판정이 날 때까지 앞에서 기다릴까요? → A: 기다려요(상한 있음).
- Q3: 모델 기본값은요? → A: `opus`, `--model`로 바꿔요.

## Non-goals

- 베타 모드 설정(실험 기능 켜고 끄기)은 만들지 않아요. 변수는 모든 실행에서 `1`이에요(결정 로그 173·174).
- 작성 세션 안에서 에이전트 팀 팀원이나 서브에이전트로 리뷰하지 않아요(독립성은 세션 단위예요).
- 리더·에이전트 모드의 레인 리뷰, `card assign`, 자동 배정, `card verdict`의 규칙은 바꾸지 않아요.
- 리뷰 결과로 랜딩하지 않아요. 랜딩은 리더(또는 사용자)의 몫이고, 단일 세션의 랜딩은 이 SPEC 밖이에요.
- tier 2 리뷰어 둘(R6), 리뷰 효과 측정(R4), CI 선행 실행(R3)은 하지 않아요.
- 실제 `claude`로 한 번 돌려 보는 일은 비용이 있어서 이 SPEC의 AC가 아니에요. AC는 대역 `claude`로 확인하고, 실제 실행은 랜딩 뒤 사용자 지시로 측정해요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card review-session <card>` is called in a project with no registered leader for a card in `review` whose READY range has tier 0 or 1, the command shall start one separate headless Claude session through `headless_run::build` and `run` as the card's reviewer.
- REQ-2 (REQ-1): IF a leader is registered, the card is not in `review`, the card has no READY range, or the range's tier is 2 or touches a floor path, THEN the command shall refuse with the reason and the leader or agent mode guidance and start no process.
- REQ-3: The command shall compute the tier from the range's changed paths itself and never read it from a note.
- REQ-4: The reviewer instruction shall come from one fixed template in `src/card/review_session.rs` that holds only the card's criteria, the linked SPEC path, the head, the base, the diff command, the check receipt folder and the verdict command form. · failure: none — a template with a missing field is a build error caught by the unit test.
- REQ-5: The reviewer instruction shall hold no text of any READY note, any note written by a session that holds or held the card, or any conversation text.
- REQ-6: The run shall pin permission mode `dontAsk` with narrow allowed rules and never read the requesting session's permission mode.
- REQ-7: The child environment shall carry `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS=1` and none of the requesting session's identity variables.
- REQ-8: The reviewer shall record its verdict with `moai card verdict` under its own session id; the command writes no verdict for it.
- REQ-9 (REQ-8): IF the reviewer's session is one that holds or held the card, THEN `card verdict` shall refuse as it does today and the command reports `no_verdict`.
- REQ-10: When the run ends, the command shall read the ledger and print the verdict written for that head by a session that never held the card, or `no_verdict` with the run folder when none was written. · failure: none — a run that ends with no verdict leaves the card unchanged and the output names the run folder.
- REQ-11: The builder shall accept a `Review` role whose requesting session may be the change's author, when the instruction is the template of REQ-4; the `Audit` role refuses an author requester as before.
- REQ-12: The help of `card review-session` shall name the pinned mode, the turn and budget caps, the tier 0 and 1 limit and the leader and agent mode guidance.

## Acceptance

- AC-1 (REQ-1, REQ-6, REQ-7): with a stand-in `claude` first on PATH, a tier 1 card in a fixture project builds exactly one run whose argv has `--permission-mode dontAsk`, and whose environment has `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS=1` and no requester session id · verify: `cargo test --offline --locked --test review_session_cli standin_run_pins_mode_and_env`
- AC-2 (REQ-2, REQ-3): a registered leader, a card not in `review`, a card with no READY range and a tier 2 range each refuse with their own reason and the stand-in records no start; the tier follows the changed paths even when the READY note claims tier 0 · verify: `cargo test --offline --locked --test review_session_cli refuses_without_starting`
- AC-3 (REQ-4, REQ-5): a READY note that carries a sentinel sentence and a holder's note with another sentinel put neither into the instruction the stand-in receives, while the criteria, head, base and diff command appear · verify: `cargo test --offline --locked --test review_session_cli instruction_holds_no_author_text`
- AC-4 (REQ-8, REQ-10): the stand-in writes a verdict with `moai card verdict` under its own session id, and the command prints that verdict and the reviewer session; a stand-in that writes none gives `no_verdict` and the run folder · verify: `cargo test --offline --locked --test review_session_cli verdict_comes_from_the_reviewer`
- AC-5 (REQ-9): a stand-in whose session id is the card's holder gets the existing refusal from `card verdict` and the command answers `no_verdict` · verify: `cargo test --offline --locked --test review_session_cli holder_session_cannot_verdict`
- AC-6 (REQ-11): the builder builds a `Review` run for an author requester and still refuses an `Audit` run for one · verify: `cargo test --offline --locked --test headless_run_cli review_role_allows_author_requester`
- AC-7 (REQ-12): the help names the mode, the caps and the guidance, and the help fixture matches · verify: `cargo test --offline --locked --test help_golden`

## Scope

- write: `.moai/specs/SPEC-20261211-single-session-review/spec.md`
- write: `src/card/review_session.rs`, `src/card/mod.rs`, `src/card/command.rs`, `src/card/input.rs`, `src/main.rs`, `src/headless_run.rs`
- write: `src/ops/card.rs`, `src/help.rs`, `tests/fixtures/help/*.txt`, `docs/design-review/appendix/operations/card.md` (shared files, through `card line-lease`)
- write: `tests/review_session_cli.rs`, `tests/headless_run_cli.rs`, `skills/moai/workflows/work.md`
- read-only: `src/card/verdict.rs`, `src/ledger/workflow.rs`, `src/card/submit.rs`, `src/session.rs`
- forbidden: `src/hook*`, `src/hook_guards*`, user settings under the home folder and any HOME state

## Plan

1. 승인 뒤 RED: AC-1~AC-6을 `tests/review_session_cli.rs`에 둬요. 대역 `claude`는 `headless_run_cli`가 쓰는 방식 그대로 PATH 맨 앞에 두고, 임시 HOME과 `git init`한 임시 저장소를 써요.
2. `src/headless_run.rs`: `Review` 역할을 더해요. 요청자가 저자여도 만들 수 있고, 그 밖의 고정(모드·모델·스키마·상한·환경)은 `Audit`과 같아요.
3. `src/card/review_session.rs`: 거절 규칙(REQ-2·3), 고정 지시문 양식(REQ-4·5), 실행과 장부 읽기(REQ-8~10)를 한 모듈에 둬요. 지시문에 넣는 값은 카드 기준 원문·SPEC 경로·head·base·수신증 폴더뿐이에요.
4. 명령을 배선하고(`command.rs`, `input.rs`, `main.rs`), 공유 파일(`ops/card.rs`, `help.rs`, 도움말 픽스처, 문서)은 `card line-lease`로 짧게 써요.
5. `skills/moai/workflows/work.md`에 단일 세션의 리뷰 길을 한 줄로 적어요(소스 manifest sha256 갱신 포함).
6. `moai check affected --card`, guard-mutant 줄(tier 2), READY.

## Risks

- 자식 `claude -p` 실행의 Bash 도구가 자기 세션 id를 환경에서 읽는지는 대역으로만 확인돼요. 실제 실행에서 id가 비면 `card verdict`가 거절하고 명령은 `no_verdict`를 답해요(안전한 쪽). 랜딩 뒤 실제 실행 한 번으로 확인해요(Non-goals).
- 작성 세션이 자기 지시로 이 명령을 부르므로 리뷰어가 "기다리는 사용자"를 모르는 채 `no_verdict`로 끝날 수 있어요. 명령은 판정을 대신 쓰지 않고 실행 폴더를 알려 주어서 사용자가 읽어요.
- `dontAsk` 모드에서 허용 규칙이 너무 좁으면 리뷰어가 diff를 못 읽어요. 규칙은 `git diff`·`git show`·`git log`·`moai card show`·`moai card verdict`와 읽기 도구로 시작하고, 부족하면 AC-1의 argv 확인과 실제 실행 측정에서 드러나요.
- 요청자가 저자인 실행을 허용하는 새 역할은 "저자는 리뷰하지 않는다"는 규칙을 건드리는 것처럼 보여요. 저자는 요청만 하고, 지시문은 제품이 쓰며, 판정은 다른 세션 id로만 기록돼요(D-1).
- 예산·턴 상한이 작으면 큰 diff의 리뷰가 중간에 끊겨요. 끊기면 `no_verdict`이고 카드는 그대로예요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 요청자가 저자인 실행은 새 `Review` 역할로만 허용하고 `Audit` 역할의 거절은 그대로 둬요 | 단일 세션에는 저자 말고 요청자가 없어요. 독립성은 판정을 쓰는 세션이 저자와 다르다는 데 있고 `card verdict`가 이를 계속 강제해요 | 새 역할과 명령을 되돌려요 |
| D-2 | 모드는 `dontAsk`, 허용 규칙은 읽기 전용 git과 moai 두 명령으로 고정해요 | headless-run 계약의 감사 실행과 같은 모드예요. 작성 세션의 모드는 읽지 않아요(카드 기준 5) | `Review` 역할의 규칙 목록만 고쳐요 |
| D-3 | 명령은 판정이 날 때까지 앞에서 기다려요(상한 있음) | 단일 세션 사용자는 어차피 결과를 기다려요. 뒤에서 도는 방식은 감시 장치가 더 필요해요 | 비동기 옵션을 나중에 더해요 |
| D-4 | 모델 기본값은 `opus`로 두고 `--model`로 바꿔요 | 레인 세션의 기본 모델과 같아요 | 기본값만 바꿔요 |
