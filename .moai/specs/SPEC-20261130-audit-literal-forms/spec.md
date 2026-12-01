---
id: SPEC-20261130-audit-literal-forms
title: "감사 절차에 작성자 읽기 명령과 감사 워크트리 위치를 적어요"
status: approved
revision: 1
created: 2026-11-30
approval:
  by: user
  at: 2026-12-01
  basis: "원장 노트 11810(리더 기록, 2026-12-01 00:02:12 UTC): 사용자가 리더 세션의 질문 도구에서 '…(리뷰 절차 글 고치기)의 SPEC-20261130-audit-literal-forms 개정 1을 head bcadab38f3, digest sha256:da2954e9…29cc로 승인할까요?' 질문에 '승인 (추천)'을 골랐어요. 질문은 작성자 확인 명령을 `git log --format=%H%n%B <base>..<head>`로 SHA 전부 글자 그대로 적는 것, 리뷰용 워크트리를 상대 경로로 만들어 카드 워크트리 안에 두고 공유 checkout 경로는 주지 않는 것, 두 문장이 빠지면 실패하는 테스트, tier 2를 함께 말했어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:da2954e96d483bc6b2fd31431027111ed8facc6eaa21270504a48ac6844029cc"
---

# 감사 절차에 작성자 읽기 명령과 감사 워크트리 위치를 적어요

## Intent

감사 절차가 작성자 확인 명령을 적지 않아서, 한 감사에서 `%(trailers…)` 형식의 `git log` 를 만들었다가 경계 훅에 거절됐어요(레저 노트 11783; 같은 훅의 다른 거절은 노트 11470 의 셸 반복문이에요). 감사 워크트리 위치도 분명하지 않아서, 카드 워크트리 안의 세션이 공유 checkout 경로로 `git worktree add` 를 해서 거절된 일이 있어요(노트 11504, 11796). 절차 글(`skills/moai/workflows/audit.md`)에 두 가지를 글자 그대로 적어요.

## Docs

감사하는 세션은 절차의 예약 단계에서 작성자를 `git log --format=%H%n%B <base>..<head>` 로 읽어요. 두 SHA 는 전부 적고 명령은 한 줄에 그것만 둬요. 감사 워크트리 단계의 `git worktree add --detach .claude/worktrees/audit-<name> <head>` 는 상대 경로 그대로, 세션이 일하는 폴더에서 실행해요. 예: 카드 워크트리 안에서 실행하면 감사 워크트리가 그 카드 워크트리 안에 생겨요.

## Non-goals

- 경계 훅과 워크트리 가드의 판정은 바꾸지 않아요.
- 감사 계약(`skills/moai/references/audit.md`)은 명령을 적지 않아서 바꾸지 않아요.
- 카드 워크트리를 만드는 규칙(`workflows/work.md`)은 바꾸지 않아요.
- `moai audit-clone` 의 안내 문구, 가드 표(`references/internal/shell-guards.md`), `agents/audit.md` 는 바꾸지 않아요.

## Requirements

- REQ-1: The reservation step of the AUDIT workflow shall name `git log --format=%H%n%B <base>..<head>` as the command that reads the authors of the commits between base and head.
- REQ-2: The reservation step of the AUDIT workflow shall say that both commit ids of that command are written in full as literal text.
- REQ-3: The audit worktree step of the AUDIT workflow shall say that the `git worktree add` command keeps its relative path and runs from the session's own folder, so that a session inside its card worktree makes the audit worktree inside that worktree.
- REQ-4: The audit worktree step of the AUDIT workflow shall say that a session inside a worktree gives `git worktree add` no path of the shared checkout.

## Acceptance

- AC-1 (REQ-1, REQ-2): 절차의 예약 단계에 명령이 글자 그대로 있고 두 SHA 를 전부 적는다는 문장이 있어요. 고치기 전 글에서는 이 테스트가 실패해요. · verify: `cargo nextest run --offline --locked --test audit_text_facts -E 'test(the_reservation_step_names_the_literal_author_read)'`
- AC-2 (REQ-3, REQ-4): 감사 워크트리 단계에 상대 경로 명령, 카드 워크트리 안에 생긴다는 문장, 공유 checkout 경로를 주지 않는다는 문장이 있어요. 고치기 전 글에서는 이 테스트가 실패해요. · verify: `cargo nextest run --offline --locked --test audit_text_facts -E 'test(the_worktree_step_says_where_the_audit_worktree_is_made)'`

## Scope

- write: `skills/moai/workflows/audit.md`
- write: `tests/audit_text_facts.rs`
- write: `.moai/specs/SPEC-20261130-audit-literal-forms/spec.md`
- write: `skills/moai/references/source-manifest.json` 의 해시 한 줄(공유 파일이라 `card line-lease` 로 써요)
- forbidden: `src/`

## Plan

1. `tests/audit_text_facts.rs` 에 AC-1, AC-2 테스트를 더해 실패를 확인하고 커밋해요.
2. 절차 글의 두 단계에 문장을 더하고 manifest 해시를 갱신해요.
3. 랜딩 뒤 `moai update` 로 설치본을 맞추고 `diff -rq` 로 확인해요(리더).

## Risks

- 중첩된 감사 워크트리가 남아 있는 동안 정리 계획은 그 카드 워크트리를 `nested_worktree` 로 남겨요. 감사 워크트리를 먼저 지워야 해요.
- `.claude/worktrees/` 를 ignore 하지 않는 프로젝트에서는 카드 워크트리의 `git status` 에 감사 워크트리가 보일 수 있어요(확인하지 않았어요). 이 저장소는 ignore 해요.
- 절차는 글이라서 세션이 따르는지는 테스트가 못 봐요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 작성자 읽기는 `git log --format=%H%n%B <base>..<head>` 하나예요 (대안: 새 `moai` 명령을 만들기) | 노트 11786 에서 이 형식이 exit 0, 카드 본문 | 글에서 문장을 뺌 |
| D-2 | 감사 워크트리는 상대 경로 그대로 만들어 카드 워크트리 안에 두어요 (대안: 카드 워크트리를 나온 뒤 프로젝트의 `.claude/worktrees` 에 만들기, 워크트리 없이 객체 id 로만 읽기) | 카드 본문, 노트 11802 에서 중첩 경로가 한 번에 받아들여짐 | 문장을 바꿈 |

## Interview

- Q1: 무엇을 고치나요? → A: 카드 본문의 요청이에요: 감사 절차가 글자 그대로의 작성자 읽기 형식과 감사 워크트리 위치를 적고, 그 글이 빠지면 Rust 테스트가 실패해야 해요.
- Q2: D-1, D-2 의 기본값으로 이 SPEC 을 승인하나요? 선택지: 승인(추천) / 감사 워크트리를 프로젝트의 `.claude/worktrees` 에 두기 / 하지 않기. → A: 사용자 선택 '승인 (추천)'(원장 노트 11810, 2026-12-01).

## Result

2026-12-01(UTC), 코드 head `9f35b36270`(기준 NeXT `6ccda9eef1`), macOS. AC 의 verify 명령 2개는 heavy-slot 안에서 적힌 그대로 돌렸고 각각 1 passed, exit 0 이에요. 고치기 전의 실패는 테스트 커밋 `43c2a678b3` 의 내용으로 돌려 2 failed 였고 이유는 두 단계에 문장이 없다는 것이었어요. 이 브랜치는 `fix/…` 라서 `moai tdd red` 는 기록을 거절했고 RED 기록은 남지 않았어요. mutant 1, 2 는 `9f35b36270` 에서 돌렸고 모두 exit 100 이었으며 돌린 뒤 파일을 되돌렸어요.

- AC-1: met — `the_reservation_step_names_the_literal_author_read` 1 passed. SHA 를 전부 적는 문장을 빼면 실패해요.
- AC-2: met — `the_worktree_step_says_where_the_audit_worktree_is_made` 1 passed. 공유 checkout 경로 문장을 빼면 실패해요.
