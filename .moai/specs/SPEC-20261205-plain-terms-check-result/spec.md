---
id: SPEC-20261205-plain-terms-check-result
title: "체크 결과 용어를 영어 원문에서 check result로: READY 게이트·도움말·스캔 거절·스킬 안내"
status: approved
revision: 2
created: 2026-12-05
branch: spec/plain-terms-check-result-20261205
approval: {by: user, at: 2026-12-05, basis: "리더 ANSWER(2026-12-05, 노트 12918·정정 12919): 사용자가 개정 2를 승인했어요. 65행의 바꿀 문구는 사용자가 One card at a time and one check run at a time 으로 골랐고, 그 문장은 SPEC 본문에 그대로 적혀 있지 않아 개정 2 다이제스트를 그대로 승인 값으로 기록해요. 실제 반영은 사용자가 레인 창에 입력한 문장 그대로예요. 승인 질문이 보여 준 표시값은 개정 2 파일의 sha256 sha256:35d20a92cba33b215a602e6387e9d9671522aee6fd489216c0d0056972afb1e0 이에요.", digest: "sha256:8d030e45e696548ccae78046fdeeaebd1604e925663ea333c04714fc9a507a77"}
---

# 체크 결과 용어를 영어 원문에서 check result로: READY 게이트·도움말·스캔 거절·스킬 안내

## Intent

C-742(승인 SPEC-20261204-plain-terms-source)의 REQ-4·AC-3을 실제 대상에서 수행해요. 사용자 결정(노트 12727): 영어 원문의 receipt를 평이한 check result로 바꿔요. C-742의 AC-3은 승인 scope(src/update 계열)에 체크 결과 receipt의 영어 원문이 없어 not met으로 기록됐고, 사용자가 실제 대상을 scope로 하는 후속 카드 분리를 골랐어요(노트 12821, USER-DECISION). 이 SPEC의 대상은 그 원문이 실제로 있는 곳이에요: READY 노트 게이트와 card submit·check affected·flow-measure의 도움말 문장, 랜딩 스캔 거절 문장, CLAUDE.md의 Verify 절, 스킬 안내(flows·audit·workflows/audit·internal). 리뷰 정정(노트 12856)에 따라 승인 SPEC의 AC verify가 없는 대상 이름을 쓴 문제는 이 SPEC이 실제 테스트 이름을 verify에 적는 방식으로 피해요. 읽는 사람은 카드 명령과 check affected를 쓰는 레인·리더와 스킬 안내를 읽는 세션이에요.

## Docs

승인 SPEC-20261204-plain-terms-source의 REQ-4·AC-3·D-2(c742 워크트리의 승인 본문, 2026-12-05 읽음). 노트 12727(용어 결정)·12817(승인)·12821(슬라이스 3 분리 USER-DECISION)·12854·12856(리뷰 정정). 스캔 상한과 핀 지도는 메모리 규칙(next-flow 8,180바이트 핀, next-flow를 걸러 읽는 테스트 64개)과 오늘의 git grep 계수예요.

## Non-goals

- 코드 식별자는 바꾸지 않아요: ready_receipt 모듈·run_receipt·receipts_dir, `--receipt-head`/`--receipt-step`/`--receipt <id>` 플래그, hook-receipt 명령, flow-measure의 JSON 키 `receipts`, summary 경로(`target/check-affected-*/summary.txt`).
- apply·revert의 영수증(적용 기록) 개념은 바꾸지 않아요: go-residue-revert 등의 `--receipt`, "{rel} is no receipt of this step"은 체크 결과와 다른 개념이에요(D-1).
- audit→review 영어 이름 바꾸기는 없어요(C-593의 몫).
- 이미 올라간 노트와 카드 본문은 고치지 않아요(append-only).
- 한국어 번역체 거절(C-742로 착지)의 목록·동작은 그대로예요.

## Requirements

- REQ-1: The product's help text about the check result — the READY-note gate help, the card submit help, the `check affected` help and the flow-measure help — shall say check result instead of receipt in its prose; identifiers and flag names stay unchanged. · failure: none — a help line that keeps an identifier in backticks still carries the check-result wording in prose
- REQ-2: The landing scan refusal shall say `no PASS check result of this head covers them` instead of naming a receipt. · failure: none — the refusal names what is missing, so a lane can act on it
- REQ-3: The skill guidance shall say check result instead of receipt — flows (next-flow, landing-release, team-messages), references/audit.md, workflows/audit.md and the internal references; next-flow.md stays within its byte cap. · failure: none — the byte cap is pinned by a scan test, which fails loudly when the text no longer fits
- REQ-4: Every pin of the changed sentences shall be updated in the same change — tests, the help goldens and the source manifest digests — so no pin names a sentence that no longer exists. · failure: none — a stale pin turns its test red and stops the landing
- REQ-5: CLAUDE.md shall say check result instead of receipt in its prose — the Verify section's READY sentence, the Submit section's check-result line, the review section's two mentions, the light-audit line and the lane-rule line — applied from the lines the user types in the lane window, with the file's own quoting kept. · failure: none — the user's typed lines are the authority for these team-rules sentences; the card records them

## Acceptance

- AC-1 (REQ-1): 도움말 문장(노트 게이트·submit·check affected·flow-measure)이 check result를 말하고 help 골든 4개(all.txt·all-60·all-80·all-dumb)가 그 문장과 일치해요 · verify: `cargo nextest run --offline --locked --test help_layout`
- AC-2 (REQ-2): 랜딩 스캔 거절이 no PASS check result를 말하고 그 핀이 녹색이에요 · verify: `cargo nextest run --offline --locked --test card_land_scans_cli`
- AC-3 (REQ-3): 스킬 안내 9개 파일이 check result를 말하고, next-flow.md가 바이트 상한 안에 있고 source-manifest 다이제스트가 갱신돼 있으며 흐름 핀 테스트가 녹색이에요 · verify: `cargo nextest run --offline --locked --test next_flow_skill_scan --test run_sync_text --test project_interview_minimal`
- AC-4 (REQ-4, REQ-5): CLAUDE.md의 receipt 문장 다섯(Verify READY 문장, Submit 절, 리뷰 절 두 곳, 감사 문단, 레인 규칙)이 사용자가 입력한 표현(아래 Interview Q1)으로 바뀌고 bundle 핀 테스트 5개가 녹색이에요 · verify: `cargo nextest run --offline --locked --test bundle_body_cli --test bundle_build_cli --test bundle_check_cli --test bundle_ready_cli --test bundle_verify_cli` — 다음에 `git grep -c receipt -- CLAUDE.md`가 0을 확인해요

## Scope

- `.moai/specs/SPEC-20261205-plain-terms-check-result/**`
- `CLAUDE.md`, `src/ops/check.rs`, `src/ops/flow_measure.rs`, `src/card/land/scans.rs`, `src/card/land/batch.rs`
- `skills/moai/references/audit.md`, `skills/moai/references/flows/next-flow.md`, `skills/moai/references/flows/landing-release.md`, `skills/moai/references/flows/team-messages.md`, `skills/moai/workflows/audit.md`
- `skills/moai/references/internal/change-claims.md`, `skills/moai/references/internal/check-rules.md`, `skills/moai/references/internal/destructive-ops.md`, `skills/moai/references/internal/self-check.md`
- `tests/card/card_ready_receipt_cli.rs`, `tests/card/card_verdict_cli.rs`, `tests/card/card_land_scans_cli.rs`, `tests/next_flow_skill_scan.rs`, `tests/project_interview_minimal.rs`, `tests/run_sync_text.rs`, `tests/bundle_body_cli.rs`, `tests/bundle_build_cli.rs`, `tests/bundle_check_cli.rs`, `tests/bundle_ready_cli.rs`, `tests/bundle_verify_cli.rs`
- 카드 스코프에 없는 공유 파일은 `card line-lease`로 짧게 써요: `src/ops/card.rs`, `tests/fixtures/help/*.txt`(재생성), `skills/moai/references/source-manifest.json`(다이제스트).

## Plan

1. (했어요 — 조사) 사용자에게 보이는 receipt 문장을 git grep으로 세었어요: ops/card.rs(노트 게이트 문서 2문장·submit 도움말 4문장), ops/check.rs(5문장), ops/flow_measure.rs(2문장), card/land/scans.rs(거절 1문장), CLAUDE.md Verify 1문장, 스킬 안내 14줄(next-flow 2·references/audit 6·landing-release 3·team-messages 1·workflows/audit 3·internal 5 — 구현 때 각 줄을 다시 grep으로 확정해요). submit.rs의 "is no receipt" 두 곳은 테스트 단정 메시지이고 테스트 주석 5곳도 주석이라 범위 밖임을 확인했어요.
2. 치환: 각 문장의 receipt를 check result로 바꿔요(식별자·플래그·JSON 키·경로는 그대로). 바뀐 문장마다 `git grep -l <문장 일부> -- tests`로 핀을 찾아 같은 커밋에서 고쳐요.
3. CLAUDE.md의 receipt 문장 다섯은 사용자가 레인 창에 직접 입력해 주신 문장으로 반영해요(D-2, Interview Q1) — bundle 핀 5개를 같은 커밋에서 함께 갱신해요.
4. 공유 파일은 card line-lease로: src/ops/card.rs, tests/fixtures/help/*.txt(`moai help --all` 출력으로 재생성), skills/moai/references/source-manifest.json(다이제스트 갱신).
5. `cargo fmt --all` 뒤 AC-1..4의 verify를 순서대로 돌리고 각 결과를 기록해요.
6. READY에서 `moai check affected --card <base>..<head>`를 감싸지 않고 한 번 돌려요.

## Risks

- next-flow.md는 8,169바이트이고 상한은 8,180이에요. 두 치환의 순 증가 +11바이트로 8,180이 되어 상한과 같아요(스캔은 초과만 거절). 문맥에 따라 한 바이트라도 더 늘면 상한을 넘으니, 넘는다면 같은 파일의 핀 없는 축어 한 곳을 줄여 맞춰요(D-4).
- CLAUDE.md 편집에는 bundle_* 테스트 5개가 Verify 절 문장을 함께 핀다 — 같은 커밋에서 함께 고쳐요.
- help 골든은 손편집 대신 `moai help --all` 출력으로 재생성하고 help_layout으로 검증해요.

## Decisions

| 결정 | 내용 | 근거 | 되돌리기 |
| --- | --- | --- | --- |
| D-1 | 이 카드의 receipt는 체크 결과 receipt만: apply·revert 영수증 개념(`--receipt` 플래그, hook-receipt, "{rel} is no receipt of this step")과 flow-measure JSON 키 `receipts`는 개념이 다른 식별자로 남는다 | 노트 12727의 대체어는 체크 결과를 말함 · 승인 SPEC D-2 | 개념별 용어 확대(별도 카드) |
| D-2 | CLAUDE.md의 receipt 문장 다섯은 사용자가 승인한 표현을 레인 창에 직접 입력하는 방식으로 반영하고, bundle 핀 5개를 같은 커밋에서 갱신한다 | 리더 안내(2026-12-05): CLAUDE.md 문장은 사용자가 레인 창에 직접 입력해야 반영돼요 · 사용자 결정(노트 12912 답): 네 곳을 이번에 같이 바꿈 | 후속 카드로 미룸 |
| D-3 | audit→review와 코드 식별자(ready_receipt 모듈·run_receipt·receipts_dir·--receipt-head/--receipt-step)는 범위 밖 | C-593 · 승인 SPEC REQ-4 | 별도 결정 |
| D-4 | next-flow.md가 상한을 넘으면 같은 파일의 핀 없는 축어 한 곳을 줄여 맞춘다 | 스캔 상한 8,180바이트 | 치환 문구를 다듬음 |

## Interview

- Q1: CLAUDE.md의 receipt 문장 다섯을 이 카드에서 같이 바꾸나요 — Verify 절의 READY 문장(개정 1에서 승인·반영됨), Submit 절의 "with the check receipt", 리뷰 절의 "the lane's receipt" 두 곳, 감사 문단의 "reads the lane's receipt", 레인 규칙의 "one receipt check at a time"을 check-result 표현으로(사용자가 레인 창에 직접 입력)? → A: 기본 답은 바꾸는 것이에요 — 같은 용어의 원천이고 bundle 테스트 5개가 이 절을 함께 검사해요. 승인 SPEC의 "CLAUDE.md 안 바꿈"은 단어 목록을 넣지 않기로 한 결정(노트 12727)이라 이 용어와는 다른 문제예요.
- Q2: revert·apply 쪽의 `--receipt` 플래그와 적용 영수증 문장은 그대로 두나요? → A: 기본 답은 그대로 두는 것이에요 — 체크 결과와 다른 개념이고 플래그 이름은 식별자예요(D-1).

## Result

- AC-1: met — 도움말 문장(ops/card.rs의 노트 게이트·submit, ops/check.rs, ops/flow_measure.rs)이 check result를 말해요. verify(help_layout) 11/11 통과; help 골든 4개는 긴 도움말을 담지 않는 구조라 MOAI_HELP_GOLDEN_WRITE 재생성에서 차이 없음을 확인했어요.
- AC-2: met — 랜딩 스캔 거절이 "no PASS check result of this head covers them"을 말해요. verify(card 바이너리의 스캔·게이트 28건) 통과; RED 핀은 target/red/run2.log(exit 100, 3건)에 있어요.
- AC-3: met — 스킬 안내 9개 파일이 check result를 말해요(남는 receipt는 식별자뿐: --receipt 플래그·receipt_missing 코드·receipts 폴더·apply receipts). verify(next_flow 140·run_sync 129·project_interview 통과); next-flow.md 8,179바이트·audit.md 8,183바이트로 각 상한 8,192 이내(audit.md는 핀 없는 어미 14바이트를 정리), source-manifest 다이제스트는 card line-lease로 갱신.
- AC-4: met — CLAUDE.md의 receipt 문장 다섯이 사용자가 레인 창에 입력한 문장 그대로 바뀌었어요(커밋 eb1a92627d·a68b22417a; 65행은 사용자가 고른 "one check run at a time"). verify(bundle 5바이너리 88건, 두 차례) 통과; `git grep -c receipt -- CLAUDE.md` = 0.

기록: src/ops/card.rs와 source-manifest.json은 card line-lease로 썼어요(lease 이벤트 기록). 넓은 세트(audit floor, selection=full)의 추가 핀 12건과 agents/audit.md 티어 표 세 문구(contract 문구를 그대로 나르는 핀 구조)는 커밋 be480d5b56에서 함께 갱신됐고, SPEC-20261123 rule-table의 R-70 앵커도 사용자 문장으로 바꿨어요.
