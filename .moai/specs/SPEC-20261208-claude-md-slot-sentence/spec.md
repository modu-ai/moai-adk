---
id: SPEC-20261208-claude-md-slot-sentence
title: "CLAUDE.md Lane rules가 자동 heavy 슬롯이 체크 수와 순서를 정하고 꼭대기 슬롯은 랜딩용이라고 말해요"
status: approved
revision: 1
created: 2026-12-08
branch: card/claude-md-slot-sentence-20261208
approval: {by: user, at: 2026-12-08, basis: "리더의 USER-DECISION 노트 note:853:13588과 결정 로그 94·99(2026-12-08 10:4x KST): 사용자가 '한 문장 SPEC 쓰고 리더가 digest 승인'을 골랐고, 리더가 head 54073bf513의 CLAUDE.md 한 줄이 결정 73과 같음을 확인했어요(Q1 기본값). 작성 레인이 같은 head에서 `moai spec show`로 같은 digest를 읽어 확인하고 옮겨 적었어요.", digest: "sha256:9d6f91c8710be35bf3fc510efba6c791eaac100c93c91aa7d69b779dea02de07"}
---

# CLAUDE.md Lane rules가 자동 heavy 슬롯이 체크 수와 순서를 정하고 꼭대기 슬롯은 랜딩용이라고 말해요

## Intent

CLAUDE.md의 Lane rules는 카드 체크를 "한 번에 하나가 기계 전체에서 돌고, 리더가 부르는 순서로 랜딩 체크가 하나 곁에 돈다"고 적었어요. 12-07의 결정(결정 로그 56)이 "동시 두 개 + 랜딩 체크 하나"로 바꿨고, 12-08 03:27의 결정 73이 다시 바꿨어요: 자동 heavy 슬롯이 몇 개를 어떤 순서로 돌릴지 정하고, 꼭대기 슬롯은 랜딩용으로 남기며, 부하가 150%를 넘으면 새 실행이 기다려요. 코드는 이미 그렇게 동작해서(`src/heavy_slot.rs` 모듈 문서) 문장만 낡았어요. 이 SPEC은 CLAUDE.md의 그 문장 하나를 결정 73에 맞추는 일만 해요. CLAUDE.md는 모든 코딩 에이전트가 읽는 규칙 파일이라 tier 2 바닥 경로예요. 읽는 사람은 이 저장소에서 일하는 모든 레인과 리더예요.

## Docs

- CLAUDE.md의 "Lane rules" 첫 항목 끝 문장이 이렇게 바뀌어요. 전: "The check run is the card check: one runs on the whole machine at a time and one landing check beside it, in the order the leader names." 후: "The check run is the card check: the auto heavy slots decide how many checks run on the machine and in what order, the top slot is kept for the landing check, and a new run waits while the load is above 150%."
- 레인이 알아야 할 것: 체크를 몇 개 동시에 돌릴지와 순서를 사람이나 리더가 정하지 않고 `moai heavy-slot-acquire`가 정해요. 슬롯이 없으면 기다리고, 꼭대기 슬롯은 랜딩 체크만 써요. 부하가 코어 수의 150%를 넘으면 새 실행은 슬롯이 비어 있어도 기다려요.
- 개인 파일 `CLAUDE.local.md`의 같은 문장은 이 SPEC 밖이고 리더가 고쳐요(추적되지 않는 파일이에요).
- 읽은 자료: `CLAUDE.md` Lane rules, `src/heavy_slot.rs` 모듈 문서(자동 슬롯 수, `max_load_pct` 기본 150, 꼭대기 슬롯), `docs/lane-rules.md`는 읽지 않았어요. 결정 로그는 비공개라 레인이 읽을 수 없어서, 결정 73의 내용은 리더의 전달(2026-12-08)을 근거로 썼어요.

## Non-goals

- CLAUDE.md의 다른 줄, 관리 구역(`moai:managed` 사이), 줄 수(124줄)는 바꾸지 않아요.
- `CLAUDE.local.md`와 `docs/lane-rules.md`는 이 SPEC 밖이에요.
- 슬롯 개수나 부하 임계값 자체를 바꾸지 않아요(코드와 `limits.json`의 일이에요).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The Lane rules item of `CLAUDE.md` shall say that the auto heavy slots decide how many checks run on the machine and in what order.
- REQ-2: The same sentence shall say that the top slot is kept for the landing check.
- REQ-3: The same sentence shall say that a new run waits while the load is above 150%.
- REQ-4: The change shall leave every other line of `CLAUDE.md`, the managed section included, as it is.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): the Lane rules item holds the new sentence and no longer holds the old wording · verify: `grep -c "the auto heavy slots decide how many checks run on the machine and in what order, the top slot is kept for the landing check, and a new run waits while the load is above 150%" CLAUDE.md`
- AC-2 (REQ-4): the diff of `CLAUDE.md` against the base is one inserted and one deleted line, and the managed section is byte-identical · verify: `git diff --numstat NeXT -- CLAUDE.md`
- AC-3 (REQ-4): the repository's CLAUDE.md test passes (length, managed markers, no secret) · verify: `cargo test --locked --test repo_claude_md`
- AC-4 (REQ-1): the plan of the managed section reads the same: its CLAUDE.md entry keeps its action and its `rendered_sha256` · verify: `moai agents-plan .` with the request `{"protocol_version":1,"language":"en","workflow_reference":"skills/moai/workflows","local_file":"ignored"}`; the entry was `conflict` with `rendered_sha256` sha256:05d927805a261e3470cbd2b5b5d64463c94067425a62ad4638642a7f5400e5e1 before the change

## Scope

- write: `.moai/specs/SPEC-20261208-claude-md-slot-sentence/spec.md`
- write: `CLAUDE.md`
- read-only: `src/heavy_slot.rs`
- forbidden: `CLAUDE.local.md`, the managed section of `CLAUDE.md`, `.moai/project.yaml`

## Plan

1. Replace the one sentence in `CLAUDE.md` (done in the card's branch, head e0c4b006e5 plus the 150% clause).
2. Run `repo_claude_md` and the card check; read `agents-plan` before and after (done for the first form; repeat for the final text).
3. Submit after the approval; a full audit follows because the file is on the tier 2 floor.

## Risks

- The 150% value is the default of `"max": "auto"`; a `limits.json` that names another `max_load_pct` makes the sentence say a number the machine does not use. The sentence then points at a default, and `moai heavy-slot-status` shows the live value.
- The `agents-plan` entry for `CLAUDE.md` was already `conflict` ("managed block edited after baseline") before this change; this SPEC does not fix it and does not make it worse.
- Decision 73's text is relayed by the leader; the lane could not read the private log (unverified against the log, verified against the code documentation).

## Interview

- Q1: Should the sentence name the 150% figure, or only say that new runs wait under load? → A: (open) default: name it, because the leader's summary of decision 73 gives it and the code default is 150.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | Change only this sentence, keep the rest of the item. | Smallest change that meets the criterion; the leader asked for a minimal sentence change. | Restore the old sentence from the base. |
| D-2 | Name the top slot and the 150% load in the sentence. | The leader's summary of decision 73 lists both; the code documents both. | Remove the clause. |
