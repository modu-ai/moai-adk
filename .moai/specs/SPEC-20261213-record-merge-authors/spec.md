---
id: SPEC-20261213-record-merge-authors
title: "a record-only merge of main into the integration branch reads its own session as its author, so card land accepts it"
status: approved
revision: 1
created: 2026-12-13
approval: {by: user, at: 2026-12-13, basis: "사용자 결정(이 SPEC의 승인, 2026-12-13 12:24 KST; 리더 USER-DECISION 노트 14907, 결정 로그 290행)", digest: "sha256:d1cda05c14c38062cab6f4f1735c876255c2d35585198e439abbc3ea16f24a14"}
---

# a record-only merge of main into the integration branch reads its own session as its author, so card land accepts it

## Intent

릴리스 PR이 main에 머지된 뒤, 랜딩 절차(`skills/moai/references/flows/landing-release.md`의 "Record main in the integration branch after the release")는 `git merge --no-ff --no-commit origin/main`으로 main을 통합 브랜치에 기록만 합쳐요. 트리는 통합 팁과 같고 `git diff HEAD --stat`은 아무것도 출력하지 않아요. 이 head를 `card land`로 올리면 `authors_unknown`으로 거절돼요(2026-12-13, v4.2650.1 릴리스 뒤). 팁부터 head까지 범위에 병합 커밋 둘(레인의 기록 병합과 GitHub의 PR 머지)뿐이고, 병합 커밋은 깨끗한 조인이면 작성 커밋으로 세지 않아서 `Moai-Session` 트레일러를 가진 작성 커밋이 하나도 없다고 읽어요(`src/card/land/check.rs`의 `authors_of`). 그래서 문서화된 기록 병합 절차를 지금 도구로는 랜딩할 수 없어요.

기록 병합은 레인이 직접 커밋한 병합 커밋이고 그 커밋 메시지에 자기 `Moai-Session`이 있어요. 이 SPEC은 트리가 팁과 같고 범위가 병합 커밋뿐인 그 경우에만 head 자신의 `Moai-Session`을 작성자로 읽게 해요. 독립 리뷰 PASS 요구는 그대로예요.

## Docs

사용자(리더)에게 보이는 변화: 릴리스 뒤 기록 병합 head가 `authors_unknown` 없이 랜딩 검사를 지나가요. `landing-release.md`의 절차 문장은 이미 이 길을 설명하므로 바꾸지 않아요. 작성자가 다른 세션인 PASS를 요구하는 규칙, 작성 커밋이 섞인 범위의 규칙은 지금과 같아요.

## Non-goals

- 병합 커밋을 작성 커밋으로 일반화해 세지 않아요. 깨끗한 조인(리더나 레인이 팁을 합친 병합)은 지금처럼 작성이 아니에요.
- 독립 리뷰 PASS, `self_verdict`, `lander_review`, 영수증 규칙은 바꾸지 않아요.
- 트리가 팁과 다른 병합, 작성 커밋이 섞인 범위는 바꾸지 않아요.
- `moai`에 기록 병합을 만드는 명령은 이 SPEC에 넣지 않아요(릴리스 main 동기화 SPEC의 열린 질문이에요).
- 어떤 테스트도 빼거나 느슨하게 하지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the head is a merge commit whose tree equals the tree of the range base and every commit of the range is a merge commit, the authors check shall read the `Moai-Session` trailer of the head commit as the author of the head · failure: none — a head with no trailer is REQ-2
- REQ-2: IF the head of REQ-1 carries no `Moai-Session` trailer (When REQ-1), THEN the authors check shall refuse as `authors_unknown`.
- REQ-3: While the range holds a commit that is not a merge commit, or the tree of the head differs from the tree of the range base, the authors check shall read the range exactly as it does without this change.
- REQ-4: The independent PASS of a head read under REQ-1 shall come from a session that is neither the session of the head nor a holder of the card.
- REQ-5: The authors of the release audit summary shall name the session of REQ-1 for such a head.

## Acceptance

- AC-1 (REQ-1): a head that is a record-only merge of a second parent, with its own `Moai-Session`, whose tree equals the tip tree and whose range holds only that merge commit and the second parent's merge commits, lands with an independent PASS · verify: `cargo test --locked --offline --test card card_land_record_merge_cli::`
- AC-2 (REQ-2): the same head with no `Moai-Session` trailer is refused as `authors_unknown` and the branch stays on the tip · verify: `cargo test --locked --offline --test card card_land_record_merge_cli::`
- AC-3 (REQ-3): a merge head whose tree differs from the tip tree, and a head whose range holds an ordinary commit without a trailer, are refused as `authors_unknown` as before · verify: `cargo test --locked --offline --test card card_land_record_merge_cli::`
- AC-4 (REQ-4): the PASS of the session that wrote the record merge is refused as `self_verdict` · verify: `cargo test --locked --offline --test card card_land_record_merge_cli::`
- AC-5 (REQ-5): the authors that the release audit summary excludes include the session of the record merge · verify: `cargo test --locked --offline --test card the_session_of_a_record_merge_is_excluded_from_its_pass_line`
- AC-6 (REQ-3): every earlier landing test keeps its assertions · verify: `cargo test --locked --offline --test card card_land_`

## Scope

- write: `src/card/land/check.rs`, `tests/card/main.rs`, `tests/card/card_land_record_merge_cli.rs`, `tests/card/release_audit_summary_cli.rs` (one test), `.moai/specs/SPEC-20261213-record-merge-authors/`
- read-only: `src/landcore/mod.rs`, `src/release_audit_summary.rs`, `tests/card/card_land_join_cli.rs`, `skills/moai/references/flows/landing-release.md`
- forbidden: changing the `self_verdict`, `lander_review` or receipt rules, counting a clean join as an author, and removing or loosening any assertion

## Plan

1. Write `tests/card/card_land_record_merge_cli.rs` first and see it fail (RED): the record merge head with and without a trailer, the changed-tree merge, the range with an ordinary commit, the author's own PASS, and the release audit summary's excluded sessions.
2. `check.rs`: in `authors_of`, when the loop finds no author trailer, read whether the head is a merge commit with the tree of `base` and `git rev-list --no-merges base..head` is empty; if so, take the sessions of the head's own message. Nothing else in the file changes, so `judge_pass` (self-verdict, tier, receipt) and the release audit summary see the session through the existing `Authors` value.
3. Run the AC targets and every `card_land_*` test file, `cargo fmt --all`, then `check affected --card`.
4. Re-make the record merge of the release on the tip the fix landed on, as the last step, so the real head takes the new path.

## Risks

- A head that an author fakes into the record-merge shape can name any session it likes. The shape needs the tree of the tip and merge commits only, so it adds no content, and the independent PASS and the lander rules are unchanged; the session still cannot review its own head (REQ-4).
- The installed `moai` is compiled: a running leader keeps the old landing until the binary is rebuilt from a green tip, so the first record merge after this lands needs that rebuild.

## Interview

- Q1: 기록 병합을 작성 커밋으로 읽는 대신 `--resolve-tree` 조인으로 올리면 되나요? → A: 그 길은 리더가 조인을 만든 세션이라 독립 리뷰 규칙과 엮여서 절차 문서의 레인 흐름과 안 맞아요(2026-12-13 리더 노트 14905의 결정: 같은 카드에서 `authors_of`를 고쳐요, D-1).
- Q2: 병합 커밋이 섞인 모든 범위를 작성으로 세면요? → A: 아니요. 그러면 깨끗한 조인이 작성이 되어 리뷰어 제외 규칙이 달라져요(D-2).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The fix lives in `authors_of` and applies only to the record-merge shape | the refusal and the second user of `authors_of`, the release audit summary, both need the head's session | revert the commit; the shape check is one function |
| D-2 | A clean join stays no authorship | a join by the leader or a lane author must not exclude the independent reviewer differently than today | none needed |

## Result

- 고침: `src/card/land/check.rs`의 `authors_of`가 이미 읽는 `git log` 기록으로 범위 모양을 같이 읽어요(착륙 경계 스캔이 git을 `src/landcore` 밖에서 쓰지 못하게 해서 새 git 호출은 없어요). 범위에서 작성 트레일러를 하나도 못 찾았고, 범위의 모든 커밋이 병합 커밋(부모 2개 이상)이고, head가 부모 둘의 병합이고, head 트리가 범위 base 트리와 같으면 head 커밋 메시지의 `Moai-Session`을 작성자로 돌려줘요. 그 밖의 범위는 지금과 같아요. `judge_pass`(`self_verdict`, 티어, 영수증)와 릴리스 리뷰 요약은 기존 `Authors` 값으로 그 세션을 읽어서 따로 바꾼 곳이 없어요.
- 테스트(RED 확인 뒤 GREEN): `card_land_record_merge_cli` 4개. 기록 병합이 독립 PASS로 랜딩됨(AC-1), 트레일러가 없으면 `authors_unknown`(AC-2), 트레일러 없는 일반 커밋이 범위에 있으면, 그리고 병합 커밋뿐이지만 head 트리가 팁과 다르면 이전처럼 거절(AC-3), 작성 세션의 PASS는 `self_verdict`(AC-4). 릴리스 요약 쪽 테스트 1개는 `release_audit_summary_cli`에 있어요(AC-5): 기록 병합 줄의 제외 세션에 그 세션이 들어가고 리뷰어는 들어가지 않아요. 이 테스트들은 RED 단계에서 실제 거절 문구 `authors_unknown`을 그대로 재현했어요. 어떤 단언도 빼거나 느슨하게 하지 않았어요.
- 가드 뮤턴트(실행함, 모두 exit 101, 해당 테스트 실패): 작성자 대체 경로를 끔, 트리 비교를 끔, 범위의 모든 커밋이 병합 커밋이라는 검사를 끔(결과는 `only_merges 일반 커밋 검사를 끔.= true`).
- 확인 못 한 것: Windows와 Linux, 실제 릴리스 뒤 기록 병합의 랜딩(수정이 랜딩된 새 팁에서 새 카드로 다시 만들어요). 설치된 moai는 초록 팁에서 다시 빌드하기 전까지 옛 랜딩이에요.
