---
id: SPEC-20261210-land-join-shared-lander
title: "충돌 있는 머지도 규칙 안에서 랜딩하게요: card land --resolve-tree 결합 조인"
status: approved
revision: 1
created: 2026-12-10
branch: spec/land-join-shared-lander-20261210
parent: SPEC-20261209-land-join-shared-files
approval:
  by: leader
  at: 2026-12-10
  basis: "USER-DECISION 노트 14231 + 결정 로그 190행: 사용자 위임 결정 131과 사용자 결정 189('C-951 v4에 넣고 예외 유지')로 리더가 rev 1을 승인했어요. 리더가 head e65366e85b2b23f290547acb4b3e89ee483f6667의 작업트리에서 moai spec show로 digest를 직접 읽었고 레인 agent-peter가 같은 값을 다시 읽어 옮겨 적었어요. 결정 185·189 예외는 이 SPEC이 랜딩하는 시점에 끝나요(결정 190)."
  digest: "sha256:a2c570bf2f136302ac51e24d313b68ef84dadfcd90030ffca5c8053033705d3a"
---

# 충돌 있는 머지도 규칙 안에서 랜딩하게요: card land --resolve-tree 결합 조인

## Intent

제출된 head의 통합 팁 뒤 머지가 충돌하면 오늘의 길은 두 갈래인데 둘 다 막혀 있어요. 내부 조인은 충돌을 거절하고(SPEC-20261209 REQ-3, `join: conflict in <paths>`), 손 머지 길(SPEC-20261209 REQ-9)은 랜더가 직접 못 써요: 랜더에게는 카드 예약이 없어 `card line-lease`를 못 받고(`src/ledger/scope_return.rs`의 `lease_take`은 `reservation::fenced`로 holder 세션과 generation을 요구해요), 충돌 해결 쓰기는 공유 파일 가드에 거절돼요(`src/hook_guards.rs` A8 — merge-commit·merge-tree 허용 조롱 둘 다 해결 내용 때문에 못 타요). 2026-12-10 하루에 이 빈틈이 두 번 사용자 예외로 열렸어요: C-843(결정 185), C-925(결정 189). 결정 189은 예외를 "C-951이 랜딩할 때까지"로 묶고 원인 자리의 수정을 이 카드에 맡겼어요.

이 SPEC은 `card land`에 `--resolve-tree <tree-ish>`를 더해요: 충돌 판정 자리에서 명령이 사람이 해결한 트리로 조인 커밋을 plumbing으로 만들고(commit-tree, 프리플라이트 미통과 — 내부 조인과 같은 원리), 조인 위의 와이드 체크를 통과시킨 뒤, 조인이 authored 내용이므로 **조인 자신의 기록된 PASS 판정을 요구하는 거절**로 다음 두 호출을 이름 대요. 판정이 기록되면 `card land --head <join>`이 오늘의 OnTip 경로 그대로 착지해요. 해결 내용의 증명은 임대가 아니라(20261209 D-1: 임대는 권한만 증명) 와이드 체크와 독립 세션의 조인 판정이고, 이는 결정 185·189가 받아낸 "가벼운 재리뷰(다른 세션) 뒤 랜딩"과 같은 바닥이에요. 보유자 레인이 팁을 머지하는 길을 정규화하지 않아요 — 그것은 2026-12-03 상시 명령("a lane never merges a moved tip")의 예외였고 이 카드가 그 명령을 지울 수 없어요. 착지 경로를 바꾸는 변경이라 tier 2이고, 이 SPEC의 승인이 구현의 선행 조건이에요.

## Docs

리더가 `card land <card> --head <head> --by leader`를 부르고 `join: conflict in <paths>`를 받으면, 같은 명령에 `--resolve-tree <tree-ish>`를 붙여 다시 불러요. 명령은 등록 리더 세션을 확인하고, 플래그의 값을 저장소의 트리 개체로 읽고, 조인 커밋(첫 부모 = 팁, 둘째 = head, 트리 = 준 값, 메시지는 배치 조인형에 해결 한 줄)을 commit-tree로 만들고, 사설 워크트리에서 조인 위의 와이드 체크를 돌려요. 체크가 통과하면 명령은 조인 커밋을 이름 대며 거절해요: authored 조인은 자신의 기록된 PASS로만 착지하므로, 해결을 만들지 않은 세션이 `moai card verdict <card> --head <join> --base <tip> pass --tier <t> --evidence <ref>`로 판정을 기록하고, 리더가 `moai card land <card> --head <join> --by leader`로 착지해요. 2단 호출은 오늘의 OnTip 착지 그대로예요(판정 검사가 조인의 판정을 읽고, 스캔과 docs 검사가 조인에서 돌아요).

해결 트리는 이렇게 만들어요(명령 밖의 plumbing, 예: 리더의 `target/leader/` 아래 임시 인덱스 — 지난 예외 사례가 해결 파일을 둔 자리와 같아요): `git merge-tree --write-tree <tip> <head>`가 충돌해도 트리를 내놓으니, `GIT_INDEX_FILE=<임시> git read-tree <그 트리>`로 읽고 충돌 경로만 `git hash-object -w <해결 파일>` + `git update-index --add --cacheinfo 100644,<blob>,<경로>`로 바꾸고 `git write-tree`로 트리를 얻어요. 이 과정은 워크트리의 공유 경로를 쓰지 않고(read-tree·update-index·write-tree·hash-object는 가드가 읽는 git add/commit이 아니에요), 해결 내용 파일은 추적 경로 밖에 있어요. 플래그 값이 merge-tree의 미해결 트리와 같으면(마커를 안 풀었다는 실수) 명령이 거절해요.

예: 두 레인이 `tools/repo_scans.json`을 각자 바꿔 제출했고 첫 head가 착지해 팁이 움직였어요. 두 번째 head의 내부 조인은 충돌로 거절돼요. 리더가 충돌 파일의 최종 내용을 정해 위의 plumbing으로 트리를 만들고 `card land --head <head> --resolve-tree <tree>`를 부르면, 명령이 조인을 만들고 와이드 체크를 통과시킨 뒤 판정 요구 거절을 내고, 감사자의 판정 한 줄 뒤 `card land --head <join>`으로 착지해요 — 사용자 예외도, 레인의 팁 머지도 없어요.

## Non-goals

- 공유 파일 쓰기 가드(`src/hook_guards.rs`)의 변경: 조인 커밋은 commit-tree plumbing으로 만들어져 tool-preflight를 통과하지 않아요(SPEC-20261209와 같은 원리). 가드 문장도, merge-commit·merge-tree 허용 조건도, 임대 규칙도 그대로예요.
- 판정 게이트의 약화: 해결 조인은 원래 head의 PASS로 덮지 않아요(내부 조인의 audited Override를 쓰지 않아요). authored 머지는 자신의 판정으로 착지하는 오늘의 정해진 규칙(`no_pass`)을 그대로 지켜요.
- 손 만든 머지 head 경로(`card land --head <merge>`)의 변경: 없어요(SPEC-20261209 REQ-9, D-7). 2단 호출이 바로 그 경로예요.
- 보유자 레인의 팁 머지를 정규 단계로 만드는 것: 결정 185·189의 예외 대신 제품 길을 만들어 예외가 닫히게 하는 게 이 카드의 목적이에요. 레인이 해결 트리를 만들어 주는 방식(자기 임대 안에서)은 막아두지 않지만 이 SPEC이 정의하는 길은 아니에요.
- `card land-batch`: 충돌 head는 오늘처럼 빠져요. 해결은 충돌마다 사람의 결정이 필요해서 묶음 호출의 소유자가 없어요.
- 깨끗한 내부 조인의 변경: 없어요. 깨끗한 조인에 `--resolve-tree`를 붙이면 거절해요.
- `skills/moai/references/flows/next-flow.md`의 손수술 문단과 다른 착지 흐름 산문: 이것이 착지한 뒤 별도 docs 카드로.

## Requirements

- REQ-1: When `card land` judges a head whose first-parent line does not hold the integration tip, the merge of the tip and the head conflicts, and the call carries `--resolve-tree <tree-ish>`, the command shall build the resolution join — a two-parent merge commit whose first parent is the tip, whose second parent is the head and whose tree is the tree the flag names — with the same commit-tree plumbing the internal join builds its clean join with.
- REQ-2 (REQ-1): IF the resolution join is built, THEN the command shall run the wide check of it in a private worktree of its own, the way the internal join checks its clean join, before any ledger row or ref move.
- REQ-3 (REQ-2): IF the wide check of the resolution join exits non-zero, THEN the command shall refuse with the check result named (the exit and the log), before any ledger row or ref move.
- REQ-4 (REQ-2): IF the wide check of the resolution join passes, THEN the command shall refuse naming the join commit, the rule that an authored join lands only on a recorded PASS of its own (`card verdict --head <join>` by a session that did not author the resolution), and the landing call that follows (`card land --head <join>`) — with no ledger row, no ref move, and no write beside the join commit object.
- REQ-5: When a resolution join holds a recorded PASS verdict of the card, `card land --head <join>` shall land it the way every on-tip head lands today, reading the verdict of the join itself · failure: none — it is today's path (the verdict check reads the verdict events of the join; no new code).
- REQ-6: When the call carries `--resolve-tree`, the command shall first confirm that the caller is the session of the registered leader entry, the way the internal join confirms it.
- REQ-7 (REQ-6): IF that confirmation refuses, THEN the command shall refuse before the join is built and write nothing.
- REQ-8: When the call carries `--resolve-tree`, the command shall refuse with the reason named when the resolution path does not run or the tree does not qualify — the head the branch already holds or stands on, the join clean, the merge unjudgeable, the flag's value not a tree object of the repository, or the tree equal to the unmerged merge-tree result of the tip and the head · failure: none — the refusal comes before anything is built, and every condition is read before the join commit is made.
- REQ-9: When `card land --preflight` judges a stale conflicting head whose call carries `--resolve-tree`, the command shall answer the same refusal the landing gives — the join named, the own-verdict rule and the landing call — with no check run, no ref moved and no ledger row.
- REQ-10 (REQ-9): IF the flag is one REQ-8 refuses, THEN the preview shall answer the same refusal the landing gives and build nothing.
- REQ-11: When the head stands on the tip or inside it, or the merge conflicts and the call carries no `--resolve-tree`, the command shall keep today's behavior — the on-tip and inside landing, the clean internal join, and the `stale_base` refusal with its `join:` judgment · failure: none — only the conflicting arm of the stale branch gains the flag, and a hand-made merge head keeps the path of today (SPEC-20261209 REQ-9, D-7).
- REQ-12: When a resolution join is built, its message shall carry the batch join form naming the SPEC of the card, or the head alone when the card names none, plus one fixed body line that says the tree holds a conflict resolution of the two parents, and never a card number · failure: none — a fixed format string.

## Acceptance

모든 검사는 임시 저장소와 임시 HOME의 Rust 테스트예요; 이 기계의 실제 체크아웃·워크트리·장부·HOME을 만지지 않아요. 새 테스트는 이미 착지된 `tests/card/card_land_join_cli.rs` 모듈에 더해요(모듈 행 변경 없음). 충돌 픽스처는 World의 `lane` 헬퍼로 팁과 head가 같은 파일(`notes/shared.md`)을 다르게 고치게 만들어요.

- AC-1 (REQ-1, REQ-2, REQ-4, REQ-12): 충돌하는 stale head에 플래그를 실으면 명령이 조인을 만들어요(첫 부모 = 팁, 둘째 = head, 트리 = 준 값 단언), 시임 와이드 체크가 한 번 돌고, 거절이 조인 커밋과 `card verdict --head`와 착지 호출을 이름 대며, 메시지가 SPEC 이름과 해결 한 줄을 담고, 브랜치와 장부는 그대로예요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_join_cli::a_resolution_join_is_built_checked_and_refused_until_its_own_verdict)'`
- AC-2 (REQ-3): 시임 체크가 3으로 끝나면 `check_failed`와 종료 코드를 이름 대고 거절하고 브랜치와 장부는 그대로예요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_join_cli::a_failed_wide_check_refuses_the_resolution_join_before_any_write)'`
- AC-3 (REQ-5): 다른 세션이 조인에 PASS를 기록하면 `card land --head <join>`이 착지해요: 브랜치가 조인으로 움직이고 카드가 조인 head에서 닫히며 읽은 판정은 조인 자신의 것이어요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_join_cli::a_resolution_join_lands_on_its_own_verdict)'`
- AC-4 (REQ-6, REQ-7): 등록 리더가 아닌 세션의 호출은 조인이 만들어지기 전에 리더 거절로 끝나요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_join_cli::a_resolution_join_needs_the_registered_leader_session)'`
- AC-5 (REQ-8): 깨끗한 조인에 플래그를 실면, 트리가 아니면, 미해결 merge-tree 결과와 같으면 각각 거절하고 아무것도 만들지 않아요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_join_cli::a_disqualified_resolution_refuses_before_anything_is_built)'`
- AC-6 (REQ-9, REQ-10): 미리보기는 착지가 내는 같은 거절에 조인을 이름 대고, 세는 시임 체크는 run을 하나도 기록하지 않고, 아무것도 쓰지 않아요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_join_cli::the_preview_names_the_resolution_join_and_runs_no_check)'`
- AC-7 (REQ-11): 오늘의 행동은 그대로예요 — 플래그 없는 충돌 거절(`card_overlap_cli::stale_base_names_the_join_before_a_worktree_exists`, 변경 없음)과 내부 조인의 joined-once 핀(`card_land_join_cli::a_tip_move_during_the_wide_check_refuses_without_a_second_join`, 변경 없음)이 그대로 통과해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_overlap_cli::stale_base_names_the_join_before_a_worktree_exists) or test(card_land_join_cli::a_tip_move_during_the_wide_check_refuses_without_a_second_join)'`
- AC-8 (REQ-11): `src/hook_guards.rs`의 범위 diff가 0줄이고 공유 파일 가드 테스트가 변경 없이 통과해요(카드 기준 2와 같은 바닥) · verify: READY 때 `git diff <base>..<head> -- src/hook_guards.rs`가 빈 출력 + `cargo nextest run --locked --offline --test hooks_shared_file_line_lease_cli`
- AC-9 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5, REQ-6, REQ-7, REQ-8): 위험 경로를 실제 바이너리로 임시 저장소와 HOME에서 돌려요: `tools/repo_scans.json`(프로필의 공유 파일)을 바꾼 제출 head 둘, 첫 head 착지로 팁 이동, 둘째 head는 충돌 거절, 리더의 plumbing 해결 트리, 1단 호출(조인 빌드 + 실제 와이드 체크 통과 + 판정 요구 거절), 셋째 세션의 `card verdict`, 2단 호출 착지. 결과 세 개를 SPEC Result에 기록해요 · verify: none — the danger-path run is recorded in the Result
- AC-10: 카드 영수증 · verify: `moai check affected --card <base>..<head>` once at READY, `result=PASS` quoted in the READY note

## Scope

- write: `.moai/specs/SPEC-20261210-land-join-shared-lander/spec.md`
- write: `src/card/land.rs` (the `resolve_tree` field of `LandRequest`, the conflicting arm of the stale branch, the preview arm, the module comment)
- write: `tests/card/card_land_join_cli.rs` (the new tests in the landed module)
- write, shared file through `card line-lease` — never in the card's scope: `src/ops/card.rs` (the `--resolve-tree` argument of `Action::Land`, the field pass-through, one help sentence)
- write, shared files through the same line lease: `tests/fixtures/help/all.txt`, `all-60.txt`, `all-80.txt`, `all-dumb.txt` (regenerated for the help sentence; the diff is read back)
- read-only: `src/card/land/batch.rs` (`run_check`, `join_message`, `leader_reason` reused as they are), `src/card/overlap.rs`, `src/landcore/mod.rs`, `src/card/landed.rs`, `src/card/submit.rs`, `src/ledger/scope_return.rs`, `src/card/follow.rs`, `tests/help_layout.rs`, `tests/help_text_names_moai.rs`, `tests/fixtures/land_boundary/*` (no scenario's git calls change, no regeneration), `docs/decisions-2026-11-08.md` rows 185 and 189 (the evidence this SPEC retires)
- forbidden: `src/hook_guards.rs`, any widening of the branch compare-and-swap rules or of the landing verdict gates, any weakening of a gate or of the tier-2 floor, card numbers in commit messages, `skills/moai/**`, the real repositories, worktrees, ledger and HOME of this machine (every test and the dangerous-path run use temporary ones)

## Plan

1. SPEC 승인이 먼저예요; 승인 전에 코드 없어요. `src/card/land.rs`는 C-931(d989bfc7)이 보유하니 리더가 순서를 정하고, 구현 시작 때 base를 다시 읽어요.
2. 새 base에서 지도를 다시 읽어요(`land.rs`의 stale 분기와 판정 순서, `batch.rs`의 `run_check`·`join_message`·`leader_reason`, `ops/card.rs`의 `Action::Land`와 seam, `card_land_join_cli.rs`의 World) and pin the refusal order in a comment.
3. RED: `tests/card/card_land_join_cli.rs`에 AC-1부터 AC-6의 테스트를 더해요(World에 충돌 픽스처 — 같은 파일을 고치는 팁과 head — 와 조인에 대한 PASS 기록 헬퍼가 필요해요); red 표를 카드 노트로 남겨요.
4. `src/card/land.rs`: `LandRequest`에 `resolve_tree: Option<&'a str>`; stale 분기의 충돌 자리에서 — 플래그가 있으면 `batch::leader_reason(project, req.session, now, "land")` 통과 뒤 트리를 `^{tree}`로 검증하고(REQ-8: 트리가 아니거나 미해결 merge-tree 결과와 같으면 거절), `batch::join_message` + 고정 해결 한 줄로 `landcore::commit_tree`를 부르고(REQ-1, REQ-12), 미리보기면 체크 없이 같은 거절을 답하고(REQ-9), 아니면 `batch::run_check(project, req.check_cmd, &tip, &join, 1)`를 돌린 뒤(REQ-2) 실패는 REQ-3의 거절, 통과는 REQ-4의 거절을 내요. 깨끗한 조인 + 플래그와 기타 자리의 플래그도 REQ-8의 거절이에요. 모듈 주석에 해결 조인 문단을 더해요. 거절 문장이 `crate::contract::classify`의 어떤 종류로 읽히는지 그 자리에서 확인하고 기존 종류를 써요.
5. `src/ops/card.rs`(line-lease로 짧게): `Action::Land`에 `--resolve-tree` 인수와 `LandRequest` 전달, 도움말 한 문장; 커밋 직후 임대를 돌려줘요.
6. `tests/fixtures/help/all*.txt`를 같은 임대로 재생성하고 diff를 읽어요: land 섹션만 변해요.
7. Green, 뮤턴트, 형태: AC 테스트 전부 통과, 새 거절 분기마다 `guard-mutant:` 한 줄(리더 게이트, 자격 없는 트리, 미해결 트리 동일, 깨끗한 조인 + 플래그, 체크 실패, 판정 없음 — tier 2), `cargo fmt --all`과 clippy.
8. AC-9의 위험 경로를 실제 바이너리·임시 저장소·임시 HOME으로 한 번 돌리고 결과를 SPEC Result에 기록해요(SYNC 단계 — submit 전에 Result를 채워요).
9. READY: 이 워크트리의 head에서 `moai check affected --card <base>..<head>` 한 번, `result=PASS`를 READY 노트에 인용하고, `git diff <base>..<head> -- src/hook_guards.rs` 빈 출력을 같이 기록해요.

## Interview

- none: 형태의 선택은 카드 본문이 이 SPEC에 위임했고(`후보는 구현 카드가 SPEC에서 고르고 기록해요`) Decisions 표에 기록했어요. 승인 자체가 사용자의 tier 2 결정이에요 — 결정 노트 14227과 결정 로그 189행이 이 카드를 v4 막는 일에 넣었고, 결정 185의 예외가 이 SPEC이 착지할 때까지 이어져요.

## Risks

- 해결 트리는 authored 내용이에요: 와이드 체크와 조인 자신의 판정이 내용의 증명이에요. 트리가 팁의 트리와 같아 head의 변경을 통째로 버리는 해결은 코드가 거절하지 않아요 — 1단의 와이드 체크 범위가 비어 보이고 감사자의 판정 읽기(`tip..join`의 diff)에서 잡혀요.
- 두 단 비용: 1단의 와이드 체크(분 단위)와 2단의 착지 재판정. 단 사이에 팁이 움직이면 2단이 오늘의 stale 분기로 들어가요 — 다시 clean이면 내부 조인이, 다시 충돌이면 새 트리로 1단을 반복해요.
- 참조 없는 개체: 거절되거나 미리보기된 조인도 커밋·트리 개체를 남겨요(SPEC-20261209가 같은 비용을 승인했어요); `git gc`가 모아요.
- 미리보기 약속: 플래시 미리보기는 `would_land` 대신 착지의 거절을 답해요 — "지금 착지가 내는 같은 거절"(SPEC-20261206) 약속은 그대로 지켜져요(판정이 없는 한 착지는 실제로 거절해요).
- 보유자 겹침(순서): `src/card/land.rs`는 C-931이 보유해요. 구현은 그 착지를 기다리거나 리더가 순서를 정하고 base를 다시 읽어요; 이 SPEC의 행 번호는 ee7b432aae 기준이에요.
- `git merge-tree --write-tree`는 git 2.38.0 이상(SPEC-20261209가 같은 의존을 승인; 이 기계는 2.54.0). 트리 조리법이 쓰는 `read-tree`·`update-index`·`write-tree`는 오래된 plumbing이에요. 판정 불가 상태는 오늘처럼 `join: unjudged`로 실패닫혀요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 정식 길은 랜더의 해결 조인(`card land --resolve-tree`)이고, 보유자 레인의 팁 머지를 정규 단계로 만들지 않아요 | 카드 본문이 두 후보를 이 SPEC에 위임했어요. 사용자의 2026-12-03 상시 명령이 조인 일을 랜더에게 두고("the lander joins the second head onto the new tip once") 결정 185·189은 그 명령의 건별 예외였어요 — (c)를 정규화하면 예외가 영구화돼요. SPEC-20261209 D-1이 리더 line-lease를 기각한 이유(임대는 권한 증명, 내용 무증명)에 대한 답: 플래그는 내용을 넘기고 그 내용은 조인 위의 와이드 체크와 조인 자신의 기록된 판정으로 증명돼요 | 기록된 결정이 해결을 레인 자리로 옮기는 개정 |
| D-2 | 해결 조인은 자신의 기록된 PASS로만 착지하고 원래 head의 PASS로 덮지 않아요 | authored 머지는 부모의 깨끗한 머지가 아니고 그래서 부모 판정으로 못 덮는다는 정해진 규칙(`no_pass`, `src/card/land.rs`의 `not_clean_reason`; SPEC-20261209 AC-9 3번)을 지켜요. 결정 185·189가 받아낸 바("가벼운 재리뷰(다른 세션) 뒤 랜딩")와 같은 바닥이에요 | Override를 더는 개정은 게이트 약화라 요청되지 않는 한 없어요 |
| D-3 | 플래그는 단일 `card land`만이고 묶음은 충돌 head를 오늘처럼 빠뜨려요 | 해결은 충돌마다 사람의 결정이라 묶음 호출의 소유자가 없어요 | 이후 개정이 묶음을 가르쳐요 |
| D-4 | 조인 메시지는 배치 조인형에 고정 해결 한 줄을 더한 형태예요 | 역사 읽는 사람이 어느 머지가 사람 내용을 담는지 구별할 수 있어야 해요(깨끗한 조인 형태로 위장하지 않아요); 카드 번호 금지는 그대로예요 | 개정이 문구를 바꿔요 |
| D-5 | 등록 리더 게이트(`batch::leader_reason(…, "land")`)가 해결 경로를 덮아요 | 조인 빌드 + 와이드 체크는 내부 조인이 이미 등록 리더에 묶은 같은 착지 권한이에요 | 개정이 게이트를 넓히거나 덜어요 |
| D-6 | 트리 조리법은 Docs와 거절 문장에 있고 헬퍼 명령은 만들지 않아요 | plumbing은 git 자신의 것이고 명령은 순둥이로 남는 게 드문 경로에 맞는 최소 변경이에요(core rule 3, 20) | 조리법이 두 번째로 사람을 넘어뜨리면 그 라운드에 헬퍼 카드(RSI 규칙) |

## Result

브랜치 `spec/land-join-shared-lander-20261210`에서 구현됐어요(SPEC 리비전 1 기준, base `ee7b432aaef42f333cb75a8bc98bcbcf2725e00a`). RED 커밋 `a344f592f8f8da1dc1de4655823f896fbadad78f`(새 핀 6개 전부 의도한 단언에서 실패 — 세션 관찰), GREEN 커밋 `9c1d65ae0396ea3c541f13870f0aa3007e2021d4`(구현), `22040015866971958ea5922089b1d6d74198fd39`(cargo fmt 재감싸기), `6ff961bdcc80a1204d6b55992ee97d2727220b6e`(plain rustfmt 정합 — ops_rustfmt 검사가 지시한 fix 그대로, line-lease 안에서 커밋하고 임대 즉시 반납).

- 요구 단계: REQ-1·12 — 플래그가 있으면 충돌 판정 자리에서 호출자의 트리로 `landcore::commit_tree` 조인을 만들어요(첫 부모 팁, `batch::join_message` + 고정 해결 한 줄 "Its tree holds a conflict resolution …"). REQ-2·3 — 조인 위에서 `batch::run_check`가 사설 워크트리로 돌고 0이 아닌 종료는 `check_failed: … its log is <path>` 거절이에요. REQ-4·5 — 체크 통과도 "the resolution join … lands only on a recorded PASS verdict of its own" 거절이고, `card verdict --head <join>` 뒤 2단 `card land --head <join>`(오늘의 on-tip 경로)으로 착지해요. REQ-6·7 — 등록 리더 게이트(`batch::leader_reason(…, "land")`)가 장부를 열기 전에 플래그 호출을 막아요(거절 시 아무것도 안 써요). REQ-8 — `^{tree}` 검증, 미해결 merge-tree 결과와 같으면 "still holds the conflict markers" 거절, clean·unjudged 조인은 플래그 없이 착지하라는 거절이에요. REQ-9·10 — `--preflight`는 체크 없이 같은 거절을 답해요. REQ-11 — 플래그가 없으면 오늘의 경로 그대로예요(diff는 dispatch 분기와 도움말 한 문장뿐).
- 검증: `moai check affected --card ee7b432aae..6ff961bdcc` → `result=PASS`(targets=225, selection=card, card_by=area:card,module:card,module:card_land,units:card::land; diff_check=0 fmt=0 ops_rustfmt=0 ledger=0 clippy=0 windows_clippy=0 test=0; 로그 07-test.log에서 card 테스트 전체와 새 핀 6개 — a_disqualified_resolution_refuses_before_anything_is_built, a_failed_wide_check_refuses_the_resolution_join_before_any_write, a_resolution_join_is_built_checked_and_refused_until_its_own_verdict, a_resolution_join_lands_on_its_own_verdict, a_resolution_join_needs_the_registered_leader_session, the_preview_names_the_resolution_join_and_runs_no_check — PASS 관측). AC-8: `git diff ee7b432aae..6ff961bdcc -- src/hook_guards.rs` 빈 출력(0바이트), hooks_shared_file_line_lease_cli는 같은 체크의 test 단계에서 변경 없이 통과.
- guard-mutant: 6건 모두 관측(각 1회, heavy slot, 단일 테스트 nextest, exit 100 — 변이마다 `git checkout -- src/card/land.rs`로 복구하고 diff 0줄 확인) —
  `guard-mutant: a_resolution_join_needs_the_registered_leader_session | 해결 경로의 등록 리더 게이트(batch::leader_reason, REQ-6) 제거 | exit 100` ·
  `guard-mutant: a_disqualified_resolution_refuses_before_anything_is_built | 깨끗한 조인+플래그 거절(REQ-8 Clean arm) 제거 | exit 100` ·
  `guard-mutant: a_disqualified_resolution_refuses_before_anything_is_built | resolve_tree_object의 not-a-tree 거절(REQ-8) 제거 | exit 100` ·
  `guard-mutant: a_disqualified_resolution_refuses_before_anything_is_built | 미해결 merge-tree 결과 동일 거절(REQ-8) 제거 | exit 100` ·
  `guard-mutant: a_failed_wide_check_refuses_the_resolution_join_before_any_write | 와이드 체크 실패 거절(run.exit != 0 분기, REQ-3) 제거 | exit 100` ·
  `guard-mutant: a_resolution_join_is_built_checked_and_refused_until_its_own_verdict | 조인 자신의 판정 요구 거절(REQ-4) 제거 | exit 100`
- 위험 경로 실측(AC-9): 실제 바이너리(이 워크트리 빌드)·임시 저장소·임시 HOME에서 한 번 실행 — ① 같은 공유 파일(shared/fixture.md)을 바꾼 제출 head 둘, 첫 head 판정·착지로 팁 이동, 둘째 head `card land`는 `stale_base` + `join: conflict in shared/fixture.md` 거절(변경 없음). ② plumbing 해결 트리(merge-tree → read-tree → hash-object → update-index → write-tree)로 1단 `card land --head <head> --resolve-tree <tree>`: 조인 `de2c55007cbd2b1ca4aba6810c339e82306ac7d5`를 만들고(메시지에 고정 해결 줄 관측) 와이드 체크를 실제로 돌려 PASS(`target/land-batch/de2c55007cbd-1.log`: check-affected base=2229defec384 head=de2c55007cbd … result=PASS)한 뒤 "lands only on a recorded PASS verdict of its own" 거절 — 아직 ref 이동 없음. ③ 제3세션이 `card verdict --head <join>` PASS 기록, 2단 `card land --head <join>` 착지 — 팁이 조인으로 이동, `shared/fixture.md`는 해결 내용, 카드 done. 스크립트 전체가 `AC9_FLOW_DONE`까지 통과.
- not_run: 전체 `cargo test`(tier 2 캡 — 카드 셋만), Windows·Linux 실측, 묶음(`land-batch`)에 플래그를 싣는 경로(D-3으로 없음).
- 편차: plan 대비 (1) 도움말 골든(all*.txt)은 land의 about 문장이 불변이라 재생성이 필요 없었어요(Scope 78행의 재생성 조건 미발동, 14/14 기존 통과) (2) ops_rustfmt 검사가 cargo fmt 감싸기와 plain rustfmt가 어긋나 추가 정합 커밋 하나가 생겼어요(6ff961bdcc, 검사의 fix 지시 그대로).
