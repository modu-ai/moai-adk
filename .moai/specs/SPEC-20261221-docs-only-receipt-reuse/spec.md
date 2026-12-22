---
id: SPEC-20261221-docs-only-receipt-reuse
title: "문서만 바뀐 head는 앞 head의 카드 체크 receipt를 그대로 써요"
status: approved
revision: 2
created: 2026-12-21
branch: spec/docs-receipt-runner-row-20261222
approval: {by: user, at: 2026-12-21, basis: "사용자 선택 2026-12-21 리더 채팅 AskUserQuestion: docs-only-receipt-reuse rev 2 '승인 (Recommended)' — REQ-15·AC-9·D-7 묶음 크기를 코드대로 2~8로 정정, lean-checks 본문 2~4장도 2~8", digest: "sha256:e56d9f60b3e21d7f3e9e558019b94ffdfdcc0a8350aea8cc4e9c5a9c1dd2c98e"}
---

# 문서만 바뀐 head는 앞 head의 카드 체크 receipt를 그대로 써요

## Intent

C-862 기준 4의 남은 몫이에요(사용자 결정, 2026-12-21 13:26 KST, 결정 로그: "문서 전용 커밋의 receipt 재사용을 구현하기"). 지금은 레인이 READY 뒤에 문서 한 줄을 고쳐도 새 head마다 카드 체크를 다시 돌려요. 조인 head의 재사용(`src/card/land/rejoin.rs`)과 레인의 카드 세트 receipt를 배치가 받는 길(`src/card/land/batch.rs`의 `receipt_of`)은 있지만, 문서만 바뀐 head가 앞 head의 receipt를 쓰는 길은 없어요. 지금 코드는 `reused_of=`나 `rerun_of=`가 든 줄을 receipt로 받지 않아요(`src/card/ready_receipt.rs`의 `passed_run_base`).

이 SPEC은 세 가지를 한 장에 담아요.

1. 바뀐 경로가 모두 문서 쪽이고 그 범위가 고를 테스트가 하나도 없는 head는, 이미 통과한 앞 head의 카드 세트 receipt를 쓰는 길을 열어요. 쓴 사실은 receipt 줄에 단어 하나로 남아요.
2. 재사용이 틀릴 수 있는 경우(tier 2 바닥 경로, `skills/**`, 렌더되는 문서, 테스트가 읽는 문서)는 코드가 막아요.
3. C-862가 남긴 두 가지, 곧 AC-2의 이름 붙은 테스트와 SPEC-20261207-lean-checks-auto-landing Result의 AC-2~10 채우기(묶음 크기 5장 정정 포함)를 같은 카드에서 끝내요.

## Docs

- 문서 전용 head: 바뀐 경로(이름 바꾸기·삭제는 앞 경로와 뒤 경로 모두)가 아래 목록 안이고, 모드가 일반 파일이며, 그 범위의 `check affected --card` 선택에 Rust 테스트 대상이 없는 head예요.
  - 목록: 루트 파일 `README*`과 `docs/**`. 릴리스의 docs-only 건너뛰기(SPEC-20261212-release-ci-time REQ-16)는 `docs-site/`, `docs/`, 루트 `README*`이고, 이 목록은 거기서 `docs-site/`만 뺀 부분집합이에요. `docs-site/`는 호스트가 빌드해서 쓰는 렌더되는 문서라 카드 체크가 아무것도 보증하지 않아요(D-1).
  - 목록에 있어도 쓰지 못하는 경우: tier 2 바닥 경로(`gate::on_floor`), `skills/**`, `.claude/`, `CLAUDE.md`, `AGENTS.md`, `REVIEW.md`, 그리고 어떤 테스트가 읽는 파일(선택에 테스트가 들어와요, D-2).
- 재사용하는 길: 레인이 문서만 바뀐 범위에서 `moai check affected --card <앞 head>..<head>`를 돌리면 명령이 앞 head의 카드 세트 receipt를 찾아서 검증하고, 새 head의 `summary.txt`에 `docs_receipt_of=<앞 head 12자리>` 한 단어를 덧붙인 PASS 줄을 써요. 테스트와 clippy는 돌리지 않아요(앞 head가 이미 돌렸고 이 범위는 Rust 입력을 바꾸지 않아요).
- 읽는 쪽: READY 노트 게이트, `card land`의 receipt 길(`src/card/land/receipt.rs`), 배치의 `receipt_of`가 `docs_receipt_of=`가 든 줄을 받아요. 읽는 쪽은 줄을 믿지 않고 같은 규칙을 다시 계산해요: 앞 head가 조상이고, 그 앞 head에 진짜 카드 세트 PASS receipt가 있고(또는 같은 규칙의 앞 줄을 따라가 닿고), 그 사이의 변경이 문서 전용이에요. 하나라도 틀리면 지금처럼 `receipt_missing`이에요.
- 표시: 줄의 `reused_of=`·`rerun_of=`와 다른 단어예요. 앞의 둘은 지금처럼 receipt가 아니고, `docs_receipt_of=`만 새로 받아요. `selection=card`는 그대로 줄에 있어요.
- 읽은 자료(2026-12-21): `src/card/land/receipt.rs`(`route`, `card_set_receipt`), `src/card/ready_receipt.rs`(`passed_run_base`, `full_pass_receipt`), `src/check_affected.rs`(5255~5315행의 reuse 답과 `reused_of=`), `src/card/land/batch.rs`(`receipt_of` 2685행), `src/gate.rs`(`on_floor`, `tier0_safe`, `FLOOR_OUTSIDE`), `.github/workflows/release.yml` 190~255행의 docs-only 판정, `SPEC-20261212-release-ci-time`, `SPEC-20261207-lean-checks-auto-landing`.

## Non-goals

- 카드 체크가 아닌 것의 재사용: 릴리스 CI, 랜딩 게이트(`land-gate.yml`), 배치의 넓은 체크는 바뀌지 않아요. 이 SPEC은 카드 세트 receipt만 건드려요.
- `docs-site/**` 변경의 체크 생략(D-1). 그 빌드는 릴리스의 `docs-site` 잡이 맡아요.
- 문서가 아닌 파일의 재사용(설정, 워크플로, 템플릿). 문서 전용은 목록이 정하고 코드가 계산해요.
- tier를 낮추는 일. tier는 지금처럼 말한 tier와 경로 바닥 중 높은 쪽이고, 이 SPEC은 그 계산을 바꾸지 않아요.
- 리뷰를 빼는 일. tier 2는 그대로 독립 PASS가 있어야 해요. 이 SPEC은 tier 0·1 head의 receipt 길과 READY 게이트에만 닿아요.
- 사용자 HOME과 실제 NeXT에 대한 실행. 테스트는 임시 저장소에서만 돌려요.
- Windows·Linux에서의 확인(`not_verified`).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: A head shall count as docs-only only when every path its range changes (a rename or a delete counts both its old and its new path) is a root file whose name begins with `README` or is under `docs/`, is a regular file in both revisions (never a link), and is not on the tier 2 floor.
- REQ-2: When a range is docs-only by REQ-1 and the `check affected --card` selection of that range holds no Rust test target, `moai check affected --card <earlier>..<head>` shall write a PASS summary line for the head that carries the word `docs_receipt_of=<12 hex of the earlier head>` and the words of the earlier receipt. · failure: none — a range that is not docs-only runs the card check as before.
- REQ-3 (REQ-2): IF the earlier head has no passing card-set receipt that the reader accepts, or the earlier head is not an ancestor of the head, or the range is not docs-only, or the selection holds a test target, THEN the command shall run the card check as it does today and write no `docs_receipt_of=` word.
- REQ-4: The card-set receipt readers of the READY gate, of `moai card land` and of the batch shall accept a summary line that carries `docs_receipt_of=` only when each of them recomputes, from the repository and not from the line, that the named head is an ancestor, that its own receipt is a card-set PASS (a line with `docs_receipt_of=` may stand in for it, to a depth of at most 8 hops, each hop docs-only) and that the changes of every hop are docs-only by REQ-1. · failure: none — a reader that cannot recompute refuses the line as it refuses a missing receipt.
- REQ-5 (REQ-4): IF the recomputation of any reader fails, cannot be read or exceeds the depth, THEN the reader shall treat the head as having no receipt.
- REQ-6: A summary line with `reused_of=` or `rerun_of=` shall stay no receipt, whether or not it also carries `docs_receipt_of=`.
- REQ-7: A summary line that carries `docs_receipt_of=` shall also carry `selection=card` and the base of the earlier receipt's run, and no other word of a part run.
- REQ-8: The weakened-test scan of the landing route shall still run on the head's own diff, with no change of its result for a docs-only head.
- REQ-9: The tier of a docs-only head shall stay the higher of its stated tier and the floor of its paths, as `gate::tier_of_changes` computes it today.
- REQ-10: The test `the_wide_check_runs_once_on_the_last_join_for_a_wide_head` in `tests/card/card_land_batch_cli.rs` shall pin that a batch with a head that has a wide path runs the wide check exactly once, on the last join, before any head lands (SPEC-20261207-lean-checks-auto-landing AC-2). · failure: none — it is a pin of today's behaviour.
- REQ-11: The Result section of SPEC-20261207-lean-checks-auto-landing shall give AC-2 to AC-10 the state that the NeXT tip and the named tests show, with the command run and its result, or `not_run` with the reason. · failure: none — a document edit that a test (`next_flow_skill_scan` and the spec check) reads.
- REQ-12 (REQ-2): IF the range is docs-only and the selection holds no Rust test target, THEN the command shall run no test, clippy or format step.
- REQ-13 (REQ-5): IF a reader finds no receipt for a head that is on the route, THEN `moai card land` shall refuse the head with `receipt_missing`.
- REQ-14: A tier 2 head shall need an independent PASS of that exact head to land, whatever its paths.
- REQ-15: The Docs and Requirements text of SPEC-20261207-lean-checks-auto-landing shall give the size of a landing group as 2 to 8 heads, as the code does. · failure: none — a document edit that a test reads.

## Acceptance

- AC-1 (REQ-1): 목록 안의 경로만 바뀐 범위가 문서 전용으로 판정되고, `skills/**`, `docs-site/**`, tier 2 바닥 경로, 링크로 된 `docs/x.md`, 문서 이름을 코드 경로로 바꾸는 이름 바꾸기, 바닥 경로 삭제가 든 범위는 판정되지 않아요 · verify: `cargo nextest run --locked --offline --lib gate::tests::docs_only_is_the_list_and_nothing_else`
- AC-2 (REQ-2, REQ-7): 앞 head에 통과한 카드 세트 receipt가 있는 임시 저장소에서 README만 바꾼 head의 `check affected --card`가 테스트 없이 `docs_receipt_of=`가 든 PASS 줄을 쓰고, 줄에 `selection=card`와 앞 receipt의 base가 있어요 · verify: `cargo nextest run --locked --offline --test card card_docs_receipt_cli::a_docs_only_head_writes_a_receipt_that_names_the_earlier_one`
- AC-3 (REQ-3): 앞 receipt가 없거나 실패이거나, 앞 head가 조상이 아니거나, 선택에 테스트가 든 문서(테스트가 읽는 README)를 바꾼 head는 지금처럼 카드 체크를 돌리고 `docs_receipt_of=`를 쓰지 않아요 · verify: `cargo nextest run --locked --offline --test card card_docs_receipt_cli::a_head_that_is_not_safe_runs_the_card_check`
- AC-4 (REQ-4, REQ-5): `card land`와 배치와 READY 게이트가 줄이 아니라 저장소에서 다시 계산해요. 줄을 손으로 써서 조상이 아닌 head, 문서가 아닌 변경이 낀 hop, 여덟 번을 넘는 사슬, 앞 receipt가 없는 줄을 받지 않고 `receipt_missing`으로 거절해요 · verify: `cargo nextest run --locked --offline --test card card_docs_receipt_cli::the_readers_recompute_and_refuse_a_forged_line`
- AC-5 (REQ-6): `reused_of=`나 `rerun_of=`가 든 줄은 `docs_receipt_of=`가 함께 있어도 receipt가 아니에요 · verify: `cargo nextest run --locked --offline --lib card::ready_receipt::tests::a_reused_line_stays_no_receipt_beside_the_docs_word`
- AC-6 (REQ-8, REQ-9, REQ-14): 문서 전용 head에서도 테스트 약화 스캔이 돌고, tier 2로 말한 head와 바닥 경로가 든 head는 PASS 없이는 `no_pass`로 거절돼요 · verify: `cargo nextest run --locked --offline --test card card_land_cli::a_tier_below_two_lands_on_its_receipt_and_tier_two_needs_a_pass` 그리고 `cargo nextest run --locked --offline --test card card_docs_receipt_cli::a_docs_head_is_still_scanned_and_tier_two_still_needs_a_pass`
- AC-7 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5): 임시 저장소 하나에서 실제 명령을 돌려요: (a) README만 바뀐 head는 재사용, (b) 같은 head에 `skills/` 파일 하나를 더하면 재사용 없음, (c) 링크로 바꾼 `docs/` 파일은 재사용 없음, (d) `docs/` 파일이 테스트가 읽는 파일이면 재사용 없음, (e) 앞 receipt 파일을 지우거나 base를 바꾸면 거절, (f) 손으로 쓴 줄은 거절 · verify: `cargo nextest run --locked --offline --test card card_docs_receipt_cli::the_dangerous_paths_each_refuse_in_a_throwaway_repo`
- AC-8 (REQ-10): 이름 붙은 테스트가 있고 통과해요 · verify: `cargo nextest run --locked --offline --test card card_land_batch_cli::the_wide_check_runs_once_on_the_last_join_for_a_wide_head`
- AC-9 (REQ-11, REQ-15): SPEC-20261207-lean-checks-auto-landing의 Result가 AC-2~10을 채우고 묶음 크기 글이 코드와 같은 2~8장이에요 · verify: `cargo nextest run --locked --offline --test next_flow_skill_scan` 그리고 `moai spec check .moai/specs/SPEC-20261207-lean-checks-auto-landing/spec.md`
- AC-10 (REQ-2, REQ-4): 적용 뒤 72시간에 문서만 바뀐 카드의 두 번째 이후 head가 새 체크를 돌리지 않았는지 읽어요 · manual: `moai flow-measure --hours 72`의 `receipts`와 `docs_receipt_of=`가 든 summary.txt의 수를 SPEC Result에 적어요(없으면 `not_run`과 이유)

## Scope

- write: `.moai/specs/SPEC-20261221-docs-only-receipt-reuse/spec.md`, `.moai/specs/SPEC-20261207-lean-checks-auto-landing/spec.md`(Result와 묶음 크기 글만)
- write: `src/gate.rs`(문서 전용 판정), `src/check_affected.rs`(`docs_receipt_of=` 줄), `src/card/ready_receipt.rs`, `src/card/land/receipt.rs`, `src/card/land/batch.rs`(`receipt_of`), `src/card/land/check.rs`가 필요하면
- write: `tests/card/card_docs_receipt_cli.rs`(새 파일), `tests/card/main.rs`(모듈 한 줄), `tests/card/card_land_batch_cli.rs`(AC-2의 이름 붙은 테스트)
- write: `skills/moai/references/audit.md`, `skills/moai/references/flows/next-flow.md`(이 SPEC의 동작을 말하는 문장만)
- shared: `src/main.rs`, `src/lib.rs`, `tools/repo_scans.json`은 `card line-lease`로 짧게만 써요
- read-only: `.github/workflows/**`, `src/card/land/rejoin.rs`, `tools/protected_checks.json`
- forbidden: `CLAUDE.md`, `.moai/project.yaml`, 보호 목록 항목의 tier를 낮추는 변경, NeXT에 들어가기 전의 넓은 체크를 줄이는 변경, 릴리스의 docs-only 판정 변경

## Plan

1. 테스트 먼저(빨강): AC-1~AC-8의 테스트를 써서 빨강을 봐요.
2. `src/gate.rs`: 문서 전용 목록과 판정 함수(REQ-1). 이 판정 하나를 쓰기 쪽과 읽는 쪽이 같이 불러요.
3. `src/check_affected.rs`: 문서 전용 범위와 앞 receipt를 찾아 `docs_receipt_of=` 줄을 써요(REQ-2, REQ-3, REQ-7).
4. 읽는 쪽 셋(`ready_receipt.rs`, `land/receipt.rs`, `land/batch.rs`)이 한 함수로 다시 계산해요(REQ-4~REQ-6). 읽는 코드를 세 곳에 복사하지 않아요.
5. AC-2의 이름 붙은 테스트(REQ-10)와 lean-checks SPEC Result 채우기(REQ-11). Result는 팁에서 이름 붙은 테스트를 하나씩 돌려 얻은 값으로 써요.
6. 문서: 리뷰 참조와 흐름 참조가 새 동작과 같게 해요(`next_flow_skill_scan`이 고정).
7. 체크: `check affected --card`. tier 2(바닥 경로인 `src/gate.rs`, `src/card/land/**`)라 전체 리뷰를 받아요. READY에 새 거절 테스트마다 `guard-mutant:` 줄을 적어요. 위험 경로 테스트는 AC-7이에요.

## Risks

- 문서처럼 보이는 파일을 테스트가 읽어요(`tests/docs_site_repo_info.rs`, `tests/claude_md_layout_scan.rs`, README를 읽는 테스트들). 경로 목록만 믿으면 이런 head가 새어요. 그래서 판정은 경로 목록과 "선택에 테스트가 없음"을 둘 다 요구해요(D-2).
- 줄을 손으로 쓸 수 있어요(receipt 파일은 보안 경계가 아니에요, `src/card/land/receipt.rs` 머리 글). 읽는 쪽이 줄을 믿지 않고 저장소에서 다시 계산하는 이유예요(REQ-4).
- 사슬이 길어지면 한 receipt가 여러 문서 변경을 덮어요. 깊이를 8로 제한하고 hop마다 문서 전용을 다시 확인해요(D-3).
- 읽는 곳이 셋이라 규칙이 갈라질 수 있어요. 한 함수와 AC-4의 세 갈래 테스트로 막아요.
- 이 SPEC은 판정과 랜딩 코드를 바꾸는 tier 2예요. 사용자 승인이 먼저이고, 승인 전에는 카드도 코드도 없어요.
- 앞 receipt가 같은 head의 것인지 읽는 일은 worktree가 남아 있을 때만 돼요(`worktrees_at`). worktree가 지워졌으면 `receipt_missing`이에요(안전한 쪽).

## Interview

- Q1: C-862 기준 4(문서 전용 커밋의 receipt 재사용)를 구현할까요? → A: (사용자 결정, 2026-12-21 13:26 KST, 결정 로그) "구현하기"를 골랐어요. 게이트를 바꾸는 tier 2라서 SPEC과 사용자 승인이 먼저예요.
- Q2: 문서 전용 목록, 사슬 깊이, 표시 단어는? → A: 아직 안 정했어요. 아래 D-1~D-5를 사용자가 정해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 목록은 `docs/**`와 루트 `README*`. `docs-site/**`는 뺀다. 릴리스 목록(`docs-site/`, `docs/`, `README*`)의 부분집합. 열려 있음: `docs-site/`까지 넣으면 릴리스와 같은 목록이 되고 레인이 더 자주 재사용하지만, 카드 체크는 `docs-site`의 `npm run build`를 돌리지 않아서 깨진 문서가 랜딩에 들어갈 수 있어요. | 리더 지시(렌더되는 문서는 막기). 릴리스는 `docs-site` 잡이 따로 빌드해서 같은 목록이어도 안전하지만 카드 체크에는 그 잡이 없어요. | 목록에 `docs-site/`를 더하고 AC-1을 고쳐요. |
| D-2 | 경로 목록과 "그 범위의 카드 선택에 Rust 테스트가 없음"을 둘 다 요구한다. 열려 있음: 경로 목록만 쓰면 단순하지만 테스트가 읽는 README가 샌다. | `tests/docs_site_repo_info.rs`, `tests/claude_md_layout_scan.rs` 같은 문서를 읽는 테스트가 있어요(2026-12-21 grep). | 선택 조건을 빼고 경로 목록만 써요. |
| D-3 | 사슬은 최대 8 hop, 각 hop 문서 전용. 열려 있음: 사슬 없이 1 hop(앞 head가 진짜 실행)만 받으면 더 단순하고 더 안전하지만, 레인이 문서를 두 번 고치면 두 번째에서 체크를 다시 돌려요. | 레인은 READY 뒤 리뷰 지적으로 문서를 여러 번 고쳐요. | 깊이를 1로 줄여요. |
| D-4 | 표시는 `docs_receipt_of=<12자리>`. `reused_of=`와 다른 단어로 둬서 지금의 거절 규칙을 건드리지 않아요. 열려 있음: 이름. | `passed_run_base`가 `reused_of=`를 receipt로 안 받는 규칙을 그대로 지키려고요. | 단어를 바꿔요(읽는 곳 한 군데). |
| D-5 | 쓰는 명령은 `check affected --card <앞 head>..<head>`이고 새 명령은 만들지 않는다. | 레인이 이미 READY에서 이 명령을 써요(CLAUDE.md Verify). | 새 하위 명령으로 옮겨요. |
| D-6 | 이 SPEC은 C-862의 남은 두 가지(이름 붙은 테스트와 Result 채우기)를 같은 카드에 넣는다. 열려 있음: 둘은 코드와 무관해서 별도 카드로 나누면 tier 2 리뷰 범위가 줄어요. | 리더 지시(2026-12-21): C-862 남은 일을 이 SPEC 범위에 넣어요. | AC-8, AC-9와 REQ-10, REQ-11을 떼어 작은 카드로 보내요. |
| D-7 | lean-checks SPEC은 `approved`라서 Result만 고치는 편집은 승인 뒤 허용된 범위(verify·Scope·Result)인데, 묶음 크기 글(Docs·Requirements)은 본문이에요. 열려 있음: 묶음 크기 정정을 승인된 SPEC에 넣어도 되는지는 사용자가 정해요. 기본은 Result에 "코드는 최대 8장" 한 줄만 적고 본문은 건드리지 않는 쪽이에요. | `skills`의 SPEC 규칙: 승인 뒤 본문 변경은 개정과 재승인이에요. | REQ-11에서 본문 정정을 빼고 Result 한 줄로 줄여요. |

## Result

구현은 카드 C-1160의 브랜치 `spec/docs-only-receipt-reuse-20261221`에서 했고, 독립 리뷰는 agent-daniel이 head b44aeb89ad75에서 PASS로 판정했어요(노트 15910). 카드 세트 체크는 b44aeb89ad75에서 `result=PASS`예요(`targets=370 selection=card`, 앞선 두 실행은 FAIL이었고 원인을 고쳤어요: 바닥 목록 걷기 테스트와 `audit.md` 바닥 목록 테스트).

- AC-1: met · `gate::tests::docs_only_is_the_list_and_nothing_else` 통과(루트 `README*`와 `docs/**`만, `docs-site/**`·`skills/**`·`CLAUDE.md`·바닥 경로·`sub/README.md`·소문자 `readme.md`는 목록 밖)
- AC-2: met · `card_docs_receipt_cli::a_docs_only_head_writes_a_receipt_that_names_the_earlier_one` 통과(단계 없이 `docs_receipt_of=<앞 head 12자리>`, `selection=card`, 앞 receipt의 base)
- AC-3: met · `card_docs_receipt_cli::a_head_that_is_not_safe_runs_the_card_check`(범위 판정)와 실제 명령 테스트 `the_real_command_opens_the_reuse_for_a_readme_only_head_and_for_nothing_else`의 (b)(c)(d)(e)가 통과해요. 테스트가 읽는 문서를 바꾼 head는 선택에 테스트 대상이 들어와(`targets=1 … test=0`) 카드 체크가 돌고 `docs_receipt_of=`가 없어요
- AC-4: met · `card_docs_receipt_cli::the_readers_recompute_and_refuse_a_forged_line` 통과(조상이 아닌 head, 코드가 낀 hop, 앞 receipt 삭제, 여덟 번을 넘는 사슬). 세 읽는 쪽(READY 게이트, `card land`, 배치의 `receipt_of`)은 모두 `ready_receipt_docs::verify_line`을 불러요
- AC-5: met · `card::ready_receipt::tests::a_reused_line_stays_no_receipt_beside_the_docs_word` 통과
- AC-6: met · `card_land_cli::a_tier_below_two_lands_on_its_receipt_and_tier_two_needs_a_pass`와 `card_docs_receipt_cli::a_docs_head_is_still_scanned_and_tier_two_still_needs_a_pass` 통과. 바닥 경로는 목록 밖이라 재사용되지 않고, 약화 스캔은 receipt 길에서 그대로 돌아요
- AC-7: met · `card_docs_receipt_cli::the_dangerous_paths_each_refuse_in_a_throwaway_repo`와, 실제 명령을 임시 저장소에서 돌리는 `the_real_command_opens_the_reuse_for_a_readme_only_head_and_for_nothing_else`가 통과해요. (a) README만 바뀐 head와 그 위의 두 번째 hop은 `docs_receipt_of=`가 든 PASS 줄을 쓰고, (b) `skills/` 파일이 낀 head, (c) 링크로 바꾼 `docs/` 파일, (d) 테스트가 읽는 문서, (e) 지운 receipt와 다른 head의 receipt는 줄을 쓰지 않고, (f) 손으로 쓴 줄은 읽는 쪽이 거절해요
- AC-8: met · `card_land_batch_cli::the_wide_check_runs_once_on_the_last_join_for_a_wide_head` 통과
- AC-9: not_run · lean-checks SPEC의 Result AC-2~10을 채웠고 Docs·Requirements의 묶음 크기 글을 rev 2에 따라 2~8장으로 고쳤어요. `audit.md`(8189/8192바이트)와 `next-flow.md`(8185/8191바이트)는 상한에 3~6바이트만 남아 이 동작을 말하는 문장을 넣지 못했어요. 두 글의 문장은 상한을 정하는 카드가 있을 때 넣어요(`docs/later.md`에 한 줄)
- AC-10: not_run · 72시간 측정은 이 변경이 랜딩된 뒤에 `moai flow-measure --hours 72`로 해요. 이 저장소에서는 0이 나올 것으로 예상해요(측정 전): 추적되는 `docs/` 파일이 0개라 목록에 드는 추적 파일은 루트 `README*` 4개뿐이고, README만 바꾼 커밋 1건(`3c4da6e70f`)의 카드 선택이 Rust 테스트 대상 85개라 REQ-3에 걸려요(`check affected --card <범위> --list`로 읽었어요). `docs-site/**`는 목록 밖이에요(REQ-1)

가드 뮤턴트(`src/card/ready_receipt_docs.rs`의 한 줄을 지우고 `cargo nextest run --test card -E 'test(card_docs_receipt_cli)'`를 돌렸어요, 지운 뒤 `git checkout`으로 되돌렸어요): 읽는 쪽이 `docs_range` 결과를 무시하면 `the_readers_recompute_and_refuse_a_forged_line`이, 사슬 상한(`MAX_HOPS`)을 지우면 같은 테스트가, 조상 검사를 지우면 같은 테스트(문서만 다른 형제 head 사례를 더한 뒤)가, 일반 파일 검사를 지우면 `the_dangerous_paths_each_refuse_in_a_throwaway_repo`와 `the_real_command_opens_the_reuse_for_a_readme_only_head_and_for_nothing_else`가 실패해요(모두 exit 100). 조상 검사 뮤턴트는 처음에 exit 0이었고 형제 사례를 더해 잡았어요.

수정한 것: 앞 줄이 이미 docs hop이면 새 줄은 자기 hop의 단어 하나만 가져요(실제 명령 테스트가 두 번째 hop에서 찾았어요).

### 랜딩 뒤 수정 (2026-12-22)

랜딩한 코드에서 요구와 다른 곳 세 가지를 찾아 고쳤어요. 요구와 인수 기준 문장은 그대로이고 frontmatter의 `branch:` 줄만 새 브랜치로 바꿨어요.

1. 손으로 쓴 앞 줄을 이어 썼어요(REQ-3, REQ-4). 앞 줄마다(여러 hop 모두) `selection=card`와 레저의 runner row를 요구해요. 쓰는 쪽도 같은 검증을 거쳐, 거절될 줄은 쓰지 않고 카드 체크를 돌려요.
2. `selection=`이 없는 `docs_receipt_of=` 줄을 배치가 전체 실행 결과로 받았어요(REQ-4). 전체 실행 판정이 그 단어를 거절해요.
3. 스캔 표가 있는 프로젝트는 고른 것이 없어도 `scans=listed:0`이라 재사용이 한 번도 열리지 않고 `diff_check`와 `fmt`가 돌았어요(REQ-2, REQ-12). `listed:0`도 받아요.

확인: 테스트만 담은 커밋 3개(`c8f27fe065`, `9102deef5e`, `faadede13d`)에서 새 테스트 5건이 모두 단언에서 실패했어요. head `8dd1f99aa4`에서 `cargo nextest run --locked --offline --lib --test card -E 'test(/^card::ready_receipt/) | test(/^card_docs_receipt_cli::/) | test(/^card_land_batch_cli::receipt_/)'`는 41건 모두 통과했어요.

가드 뮤턴트(검사 하나를 지우고 해당 테스트를 돌린 뒤 `git checkout`으로 되돌렸어요):

- guard-mutant: `the_real_command_reuses_only_a_card_set_receipt_a_run_wrote`, `receipt_a_docs_head_over_a_hand_made_line_runs_the_check` | `runner_row::confirms` 호출 | exit 100
- guard-mutant: `the_real_command_reuses_only_a_card_set_receipt_a_run_wrote` | `selection=card` 확인 | exit 100
- guard-mutant: `a_docs_reuse_line_is_no_full_run`, `receipt_a_docs_head_without_a_selection_word_runs_the_check` | 전체 실행 판정의 `docs_receipt_of=` 거절 | exit 100

남은 한계:

- READY 노트 접수와 `card land`는 head 자기 줄의 runner row를 묻지 않아요. 모든 체크 결과 줄에 해당하고 이 SPEC의 요구 밖이라 고치지 않았어요.
- 읽는 쪽은 `$HOME`의 레저를 읽어요. 거기에 row가 없으면 재사용하지 않아요.
