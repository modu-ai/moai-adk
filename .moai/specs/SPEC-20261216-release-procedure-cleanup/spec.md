---
id: SPEC-20261216-release-procedure-cleanup
title: "릴리스 절차 정리: latest 편집·미리보기 확인 규칙, PR 본문 렌더러, tier 0·1 수신증 증거, leader.md 여유"
status: draft
revision: 1
created: 2026-12-16
approval: {by: user, at: 2026-12-16, basis: "모두 승인 — 리더 채팅에서 2026-12-17 00:03~00:05 KST 사이에 접수한 세 SPEC(C-1060·C-1083·C-1061) 묶음 답변. C-1060은 리더가 제시한 권장안(승인, D-1 A, D-2 A)으로 읽음", digest: "sha256:16f7159d2565b95bcf0cd58385adf127f73fa0e2006a1ec2dd8e15dffe693ba6"}
---

# 릴리스 절차 정리: latest 편집·미리보기 확인 규칙, PR 본문 렌더러, tier 0·1 수신증 증거, leader.md 여유

## Intent

later.md 정리(결정 298·301, 근거 target/leader/later-triage/part2.md·part3.md)의 다섯 항목을 하나의 SPEC으로 묶어요. (270) `gh release edit`은 --latest를 반드시 함께 주고 편집 뒤 /releases/latest를 다시 읽는 규칙, (271) 운영 사이트를 바꾸는 머지 전 Preview의 / 와 /install.sh를 실제로 읽는 규칙, (288) 릴리스 풀 리퀘스트 본문을 moai가 만들어 주는 것, (287) 릴리스 감사 게이트가 tier 0·1 랜딩의 체크 수신증을 판정 대신 받는 것, (157) leader.md의 여유 바이트. 절차 두 항목과 leader.md는 문서이고, 본문 렌더러와 감사 증거는 코드예요.

## Docs

- `skills/moai/references/flows/landing-release.md`의 릴리스 절차에 (270)과 (271)의 규칙이 각각 한 줄로 더해져요.
- `skills/moai/workflows/leader.md`의 `## Output`과 `## Completion Check`는 참조 파일로 옮겨지고, 자리에는 한 문장 포인터가 남아요.
- 비공개 문서 `docs/release-checklist.md`는 이 저장소가 추적하지 않아요(주 체크아웃의 작업 사본만 존재). 이 SPEC의 규칙은 추적되는 스킬 문서에 쓰고, 비공개 체크리스트의 같은 절차 줄은 카드 노트로 리더에게 인계해요.

## Non-goals

- `docs/release-checklist.md`의 내용을 고치는 것(추적되지 않는 비공개 파일).
- `landing-release.md`와 `leader.md`의 다른 절차 줄을 바꾸는 것.
- 감사 게이트의 tier 2 규칙(다른 세션 리뷰)을 바꾸는 것.
- `gh release edit`을 호출하는 moai 명령을 만드는 것(절차 규칙만 더해요).
- M-Flow bundle body와 claim 기반 `pr-body-render`의 기존 동작을 바꾸는 것.

## Requirements

- REQ-1: The release procedure of `landing-release.md` shall say that every `gh release edit` passes `--latest` explicitly and that the procedure reads `/releases/latest` back after the edit.
- REQ-2: The release procedure of `landing-release.md` shall say that a merge whose diff reaches the operations site is opened only after the Preview's `/` and `/install.sh` were actually read (a protected preview is read through a curl against the deployment), and that the merge waits when the preview cannot be read.
- REQ-3: When the two sections move out of `skills/moai/workflows/leader.md`, leader.md shall hold their content in a references file that starts with `When to read:`, leave one pointer sentence in each place, and stay within its 10880-byte cap.
- REQ-4: When a release pull request body is rendered, `moai` shall render it from the release facts alone (no claim record), carrying the exact base and candidate SHAs, the checks with exit codes, the independent review slot, the not_run list, the operation marker and the `audit-tier:` line among its first ten lines.
- REQ-5: When a tier 0·1 landing carries no verdict event, `release-audit-summary` shall treat its recorded receipt verdict (the `Relied` payload its landed row already carries) as that landing's evidence, so the build no longer requires a worktree at the landed head to hold the check receipt.
- REQ-6 (REQ-3): IF the pointer sentences and the moved reference file disagree about the moved sections, THEN the repository scan tests shall fail naming the disagreement.
- REQ-7 (REQ-4): IF the rendered release body lacks the `audit-tier:` line or names a SHA that is not the given candidate, THEN the render shall refuse.
- REQ-8 (REQ-5): IF a tier 0·1 landing carries no verdict event and its landed row records no receipt verdict, THEN `release-audit-summary` shall answer it exactly as it does today (a verdict line or `NONE`).
- REQ-9: `release-audit-summary` shall never treat a recorded receipt verdict as the evidence of a tier 2 landing.

## Acceptance

- AC-1 (REQ-1): landing-release.md의 릴리스 절차가 --latest 규칙을 말해요 · verify: `cargo test --locked --offline --test next_flow_skill_scan`
- AC-2 (REQ-2): landing-release.md의 릴리스 절차가 미리보기 확인 규칙을 말해요 · verify: `cargo test --locked --offline --test next_flow_skill_scan`
- AC-3 (REQ-3, REQ-6): leader.md가 상한 안이고 두 절의 내용이 참조 파일과 일치해요 · verify: `cargo test --locked --offline --test leader_route`, `cargo test --locked --offline --test token_rules_text`
- AC-4 (REQ-4, REQ-7): 렌더러가 릴리스 사실만으로 본문을 만들고 audit-tier 줄을 실어요 · verify: `cargo test --locked --offline --test release_pr_body_cli`
- AC-5 (REQ-5, REQ-8, REQ-9): 요약이 기록된 수신증 판정을 증거로 받고 tier 2를 대신하지 않아요 · verify: `cargo test --locked --offline --test card -- release_audit_summary_cli::`
- AC-6 (REQ-1, REQ-2): 바뀐 문서의 sync 표지 검사가 통과해요 · verify: `cargo test --locked --offline --test run_sync_text`

## Scope

- write: `.moai/specs/SPEC-20261216-release-procedure-cleanup/spec.md`, `skills/moai/references/flows/landing-release.md`, `skills/moai/workflows/leader.md`, `skills/moai/references/internal/leader-io.md`, `src/pr_link.rs`, `src/main.rs`, `src/release_audit_summary.rs`, `tests/card/release_pr_body_cli.rs`, `tests/card/release_audit_summary_cli.rs`, `tests/card/main.rs`
- shared through a line lease: `skills/moai/references/source-manifest.json`, `src/audit_gate.rs`(REQ-5가 gate 파일을 만질 때만)
- read-only: `src/card/land/receipt.rs`, `src/card/land/check.rs`, `src/gate.rs`, `src/review_names.rs`, `tests/fixtures/help/*.txt`
- forbidden: 감사 게이트의 tier 2 리뷰 규칙 변경, `docs/`(비공개), `.github/`

## Plan

1. landing-release.md 릴리스 절차에 (270)·(271) 규칙 한 줄씩(고정 문장 테스트를 next_flow_skill_scan에 더해요).
2. leader.md의 두 절을 `skills/moai/references/internal/leader-io.md`로 옮기고 포인터 문장을 남기고, source-manifest에 새 파일 항목을 더해요(line-lease). leader.md가 10880바이트 안임을 세 캡 테스트가 확인해요.
3. 릴리스 PR 본문 렌더러(REQ-4) — 사용자 선택 D-1에 따라 `pr-body-render`의 릴리스 모드 또는 새 명령.
4. release-audit-summary의 tier 0·1 증거(REQ-5) — 사용자 선택 D-2에 따라 랜딩 행의 Relied payload을 읽어요.
5. 문서·코드의 카드 검사(체크는 GitHub ci-check).

## Risks

- landing-release.md의 릴리스 절차 줄은 next_flow_skill_scan과 run_sync_text의 고정 문장 검사에 걸려요 — 줄을 더하면 검사도 같은 커밋에서 갱신해요.
- leader.md의 두 절 이동은 `leader_route`·`token_rules_text`·`lane_limit_resume_cli`의 핀과 포인터 문장의 바이트를 같이 맞춰야 해요.
- REQ-5가 summary의 증거 규칙을 바꾸는 만큼, 기록된 판정이 없는 옛 랜딩(NONE)은 지금처럼 거절돼요 — 게이트가 약해지지 않아요.
- 비공개 체크리스트의 동기화는 이 SPEC 밖(카드 노트 인계)이라 두 문서가 잠깐 어긋날 수 있어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | **제안, 기본안 A.** A: `pr-body-render`에 `--release --base <sha> --candidate <sha>` 인수를 더해 claim 없는 릴리스 본문을 렌더해요(새 명령 없음). B: 문서만 — landing-release.md에 본문 절차 한 줄(감사 게이트가 이미 audit-tier를 파싱한다고 알려 주기) | later.txt 288: "moai가 본문 틀을 만들어 주거나 landing-release.md 절차에 한 줄". 조사: `pr-body-render`는 ClaimRecord를 요구해 릴리스 PR을 렌더하지 못해요 | A를 빼고 B로 |
| D-2 | **제안, 기본안 A.** A: release-audit-summary가 랜딩 행의 기록된 Relied 판정(check-receipt)을 tier 0·1의 증거로 읽어요(워크트리 불필요). B: 지금처럼 워크트리 수신증만 읽고, 요약 전에 워크트리를 남겨 두는 절차 줄만 더해요 | later.txt 287: 결정 244와 맞추기, 사용자 판단 필요. 조사: 수신증→판정 다리가 오직 살아 있는 워크트리에 의존해요 | B로 바꿔요 |
| D-3 | 리더의 10880바이트 캡은 그대로예요(상한을 올리지 않아요) | later.txt 157: "상한을 올리지 말고" | — |

## Interview

- none: 선택은 Decisions의 기본값이고 승인에서 바꿀 수 있어요(D-1·D-2가 사용자 판정이에요).

## Result

구현 뒤에 채워요.
