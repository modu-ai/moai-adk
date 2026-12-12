---
id: SPEC-20261206-operating-rules
title: "운영 규칙 정리: 부하 기준, 빌드 폴더 삭제 제거, 중복 검사와 모순 규칙 통일"
status: approved
revision: 1
created: 2026-12-06
branch: spec/operating-rules-20261206
approval: {by: user, at: 2026-12-06, basis: "사용자 결정 2026-12-06 19:58 KST: 리더 대화에서 선택 질문에 모두 추천안을 골랐어요(결정 노트 13225, 결정 기록 같은 시각 줄). 승인 대상은 개정 1 커밋 e721ff7da9예요. D-1 (a), D-2 (a), D-3 (a), D-4 (a), D-5 적음. 작성 레인이 digest를 노트 13225, 결정 기록 305행, 그 커밋에서 읽은 moai spec show의 approval_digest와 대조하고 옮겨 적었어요.", digest: "sha256:665d4835be51d7b81b0b54387a5695ff11c2b7e08896274ccbf46ef8f497c774"}
---

# 운영 규칙 정리: 부하 기준, 빌드 폴더 삭제 제거, 중복 검사와 모순 규칙 통일

## Intent

2026-12-06 규칙 전수 조사(보고서 `~/.moai/reports/moai-adk/rule-audit-2026-12-06.md`, 리더 작성)는 기계 부하를 키우거나 서로 부딪치는 규칙 문장을 찾아냈어요. 이 SPEC은 그중 추적되는 문서(스킬, 에이전트 정의, `CLAUDE.md`)에 있는 항목만 고쳐요. 코드는 한 줄도 바꾸지 않아요.

보고서를 그대로 옮기지 않고 인용된 줄을 현재 tip(`5c8b360d63`)의 원문에서 다시 읽었어요(2026-12-06 19:18 KST). 읽은 결과가 보고서와 다른 곳이 있어요.

- A5 빌드 폴더: 구현·리뷰 에이전트가 끝날 때 `target/debug`를 지우는 문장은 `agents/impl.md:46`, `agents/audit.md:39`, `skills/moai/workflows/run.md:54`에 맞게 있어요. 같은 문장이 `skills/moai/workflows/audit.md:60`에도 있고, 보고서에 없던 `skills/moai/references/internal/build-slots.md:35`는 레인이 "리뷰와 테스트가 끝나면" 지우라고 해요. 다음 체크가 처음부터 빌드하게 만드는 것은 이 삭제예요.
- A5 증분: `CARGO_INCREMENTAL=0`은 삭제와 다른 이야기예요. 증분 끄기는 `.cargo/config.toml`의 `incremental = false`(SPEC-20261122-check-light-stop REQ-7)와 `moai lane-env`가 이미 정하고, 이유는 디스크예요(증분 데이터가 워크트리 빌드 폴더 55개 중 52개에 각 약 6.5 GiB, 같은 파일의 주석). 에이전트 문장에서 이 말을 빼도 빌드 동작은 바뀌지 않고, 증분을 켜는 것은 이 SPEC이 하지 않아요(D-4).
- C6 `--name leader`: `internal/loop.md`에서 이 문자열은 7행이 아니라 8행에 있어요. 게다가 `moai session-register --name leader`의 이름은 복제본마다 따로 있는 레지스트리 항목 이름이라서 다른 저장소 세션과 겹치지 않아요(`session-register --help`: 항목 파일은 "clone common dir" 아래). 겹치는 것은 호스트 세션 목록의 행 이름 `leader`이고 그 줄은 이미 `--lane-check`와 `card note` 규칙이 막아요. 스킬과 테스트 8곳이 `--name leader`를 읽으므로 바꾸지 않아요(R-1).
- A8 우선순위: `moai card next`는 이미 "우선순위, 그다음 번호" 순서로 `ready` 카드를 줘요(`card next --help`). 우선순위가 없다는 지적은 맞지 않아요. 라운드 순서(dispatch→audit→land)만 실제 문제예요(R-2).
- C2 날짜: `date -u`는 `core-rules.md`의 7행이 아니라 47행(규칙 24)에 있어요. 같은 문자열이 `versioning.md`의 HeadVer yearweek에도 있지만 CLAUDE.md가 yearweek을 UTC 날짜로 정하므로 그대로 둬요.

## Docs

레인과 리더가 읽는 규칙이 이렇게 바뀌어요. 문서 독자가 쓰는 명령은 새로 생기지 않아요.

- 새 카드를 줄지 정하는 신호가 "레인이 비었다"에서 "병목 카드가 열려 있지 않고 `moai heavy-slot-status`가 `busy`가 아니다"로 바뀌어요. 예: 레인 둘이 쉬는 동안 tip 병목 카드가 열려 있으면 리더는 둘에게 새 카드를 주지 않고, 병목 카드가 랜딩된 라운드에 준다.
- 리더의 한 라운드는 land → audit → dispatch 순서로 돌아요. 먼저 랜딩해야 새 일이 옛 tip 위에서 시작하지 않아요.
- 작업 한도는 카드 수가 아니라 돌고 있는 카드 체크 수와 부하 상태로 정해요. 기계 전체에서 카드 체크는 한 번에 하나, 랜딩 체크는 따로 하나예요.
- 구현·리뷰 에이전트는 끝날 때 빌드 폴더를 지우지 않아요. 지우는 일은 카드가 랜딩되거나 반납된 뒤 `worktree-gc`가 해요. 체크는 같은 워크트리의 빌드 폴더를 계속 써요.
- 무거운 실행은 카드당 `check affected --card` 하나예요. 앞 단계는 과제나 기준이 이름 붙인 테스트와 lint 한 번만 돌려요.
- 구현 에이전트의 cargo 명령은 `moai heavy-slot-acquire --name <lane> --max <n> -- <command>` 안에서 돌아요.
- 묶음에서 머지가 충돌해 빠진 head(`join_failed`)는 FAIL이 아니에요. 랜딩하는 쪽이 자기 워크트리에서 다시 합치고, 바뀐 줄만 가볍게 리뷰해요. 체크가 실패한 head(`check_failed`)만 작성자에게 돌아가요.
- 레인은 리더의 USER-DECISION 노트가 digest를 대고, 결정 기록과 `moai spec show`가 같은 digest를 말할 때만 SPEC 승인 줄을 옮겨 적어요.
- 보고서 시각은 `date +'%Y-%m-%d %H:%M %Z'`(지역 시간과 시간대)로 읽어요. 뮤턴트를 돌리는 절차는 한 곳(`internal/test-design`)에 있어요. SPEC은 tier 2 변경에만 있어요.

## Non-goals

- 코드, 테스트 하네스, 템플릿 변경. 문장에 묶인 기존 테스트는 새 문장을 따라가도록만 고치고 단언을 약하게 하지 않아요.
- 증분 컴파일을 켜는 일, `.cargo/config.toml`, `moai lane-env` 변경(D-4).
- 추적되지 않는 파일: `docs/lane-rules.md`, `docs/leader-rules.md`, `CLAUDE.local.md`, 메모리. 보고서의 A1·A3·A4·A9와 B4가 가리키는 그 파일의 줄은 이 카드의 쓰기 범위 밖이라 리더가 직접 고쳐요(R-3).
- `moai card next`의 정렬, `land-batch` 사전 검사, `card submit --keep-open`, `moai spec approve --from-note` 같은 코드 변경(보고서 E 항목)과 다른 카드가 맡은 항목(B1, B2, B5, B7, C14).
- 메모리 정리(A2, C4, C5, C11, C12, D)와 릴리스 이름(C3, 사용자 확인 필요).
- `moai card spec`, 승인된 다른 SPEC 파일 변경.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The leader workflow and the team-messages table shall tell the leader to dispatch a new card only while no bottleneck card is open and `moai heavy-slot-status` does not answer `busy`, and to let a lane without a new card rest.
- REQ-2: The leader workflow shall order each round as land, then audit, then dispatch.
- REQ-3: The work cap in `flows/next-flow.md` and in `CLAUDE.md` shall count the card checks running and the load state of `moai heavy-slot-status` instead of the number of cards.
- REQ-4: The lane rules shall allow one card check at a time on the whole machine and one landing check beside it.
- REQ-5: The agent definitions and the RUN, AUDIT and build-slot texts shall not tell an agent to delete build output when it returns.
- REQ-6: The build-slot cleanup rule shall delete a lane's build output only after its card has landed or has been given back.
- REQ-7: The RUN route, the implementation agent and the self-check list shall name the card check at READY as the one heavy run of a card.
- REQ-8: The implementation agent shall run every cargo command inside `moai heavy-slot-acquire --name <lane> --max <n> -- <command>`.
- REQ-9: The leader workflow shall treat a `join_failed` drop of `moai card land-batch` as a join to redo by the lander and a `check_failed` drop as a repair for the author.
- REQ-10: The rule texts shall tell a lane never to merge a moved integration tip.
- REQ-11: `CLAUDE.md` and the PLAN route shall let a lane write a SPEC approval line only from a USER-DECISION note whose digest equals the decisions log line and the digest `moai spec show` prints.
- REQ-12: Core rule 24 shall name a clock read in local time with the zone, `date +'%Y-%m-%d %H:%M %Z'`.
- REQ-13: The git-safety table shall not recommend `isolation: worktree` for subagents.
- REQ-14: `internal/self-check`, `agents/impl.md` and `internal/shell-guards` shall point to `internal/test-design` item 4 for the mutation procedure instead of describing it.
- REQ-15: The chain rules shall say that only a tier 2 change needs a SPEC.
- REQ-16: The change shall keep `skills/moai/references/flows/next-flow.md` at or under 8180 bytes.
- REQ-17: A test that pins a changed sentence shall change only to follow the new sentence, with no assertion weakened.
- REQ-18: The change shall leave every file under `src/`, `tools/`, `.cargo/`, the templates and the HeadVer `date -u` lines of `internal/versioning` as they are.

## Acceptance

- AC-1 (REQ-1, REQ-2): the leader workflow and the team-messages row carry the `heavy-slot-status` and bottleneck rule and the round order land, audit, dispatch · manual: read `skills/moai/workflows/leader.md` step 2 and 3 and the `Next card` row of `flows/team-messages.md`
- AC-2 (REQ-3, REQ-4): `CLAUDE.md` lane rules and the next-flow work cap speak of card checks and load state, and no line of either still bounds work by a multiple of the lanes · verify: `test "$(grep -rn -E 'twice the lanes|at most twice' CLAUDE.md skills/moai/references/flows/next-flow.md | wc -l)" -eq 0`
- AC-3 (REQ-5): no agent or workflow text tells an agent to delete `target/debug` · verify: `test "$(grep -rn -F 'rm -rf target/debug' agents skills/moai/workflows skills/moai/references/internal/build-slots.md | wc -l)" -eq 0`
- AC-4 (REQ-6): the build-slot cleanup names the landed or given-back card as the moment to remove build output · manual: read `skills/moai/references/internal/build-slots.md` "Cleanup" item 1
- AC-5 (REQ-7): the RUN workflow, `agents/impl.md` and `internal/self-check` each say the card check at READY is the one heavy run and an earlier step cites its result instead of running the same command again · manual: read `workflows/run.md` steps 5 to 7, `agents/impl.md` step 4 and `internal/self-check` items 3 and 4
- AC-6 (REQ-8): the implementation agent step 4 names the slot command · verify: `grep -c -F 'moai heavy-slot-acquire' agents/impl.md`
- AC-7 (REQ-9): the `dropped` row of the leader workflow separates `join_failed` from `check_failed` · verify: `grep -c -F 'join_failed' skills/moai/workflows/leader.md`
- AC-8 (REQ-10): no tracked rule text asks a lane to merge the new tip · verify: `test "$(grep -rn -i -E 'lane.*(merge|merges) the (new|moved) (integration )?tip' CLAUDE.md skills agents | grep -v -i -E 'never|no merge|does not|not ' | wc -l)" -eq 0`
- AC-9 (REQ-11): `CLAUDE.md` Flow 3 and `workflows/plan.md` step 3 carry the three-way digest condition · manual: read both lines and compare with the decisions log line and `moai spec show` of this SPEC after approval
- AC-10 (REQ-12): rule 24 names the local clock and the HeadVer lines still say `date -u` · verify: `test "$(grep -c -F 'date -u' skills/moai/references/internal/core-rules.md)" -eq 0 && grep -c -F 'date -u' skills/moai/references/internal/versioning.md`
- AC-11 (REQ-13): the git-safety table has no `isolation: worktree` · verify: `test "$(grep -c -F 'isolation: worktree' skills/moai/references/internal/git-safety.md)" -eq 0`
- AC-12 (REQ-14): only `internal/test-design` item 4 describes how to restore the bytes after a mutant · manual: read `internal/test-design` item 4, `internal/self-check` item 2, `agents/impl.md` boundaries and `internal/shell-guards` shell rules
- AC-13 (REQ-15): the chain rule line names tier 2 · verify: `test "$(grep -c -F 'Every change that modifies the repository has a SPEC' skills/moai/references/chains/index.md)" -eq 0`
- AC-14 (REQ-16): next-flow stays within its byte cap · verify: `test "$(wc -c < skills/moai/references/flows/next-flow.md | tr -d ' ')" -le 8180`
- AC-15 (REQ-17): every test target that names a changed file passes with its assertions as they were, after the listed targets are read for pinned sentences (Plan S3) · verify: `cargo nextest run --locked --offline --test agent_defs_package --test next_flow_skill_scan --test skill_structure --test sdd_guidance --test agent_delegation_text --test report_rules_core --test versioning_release_texts --test plain_question_scan`
- AC-16 (REQ-18): the change set holds no path under `src/`, `tools/`, `.cargo/` or the templates · verify: `test "$(git diff --name-only NeXT...HEAD | grep -E '^(src|tools|\.cargo)/' | wc -l)" -eq 0`

## Scope

- write: `skills/moai/workflows/leader.md`, `skills/moai/workflows/work.md`, `skills/moai/workflows/run.md`, `skills/moai/workflows/plan.md`, `skills/moai/workflows/audit.md`, `skills/moai/references/flows/team-messages.md`, `skills/moai/references/flows/next-flow.md`, `skills/moai/references/internal/core-rules.md`, `skills/moai/references/internal/git-safety.md`, `skills/moai/references/internal/self-check.md`, `skills/moai/references/internal/shell-guards.md`, `skills/moai/references/internal/test-design.md`, `skills/moai/references/internal/build-slots.md`, `skills/moai/references/chains/index.md`, `agents/impl.md`, `agents/audit.md`, `CLAUDE.md`
- write (line lease only): `skills/moai/references/source-manifest.json`, the sha256 line of each changed skill file
- write (only to follow a changed sentence): the test files that Plan S3 lists
- read-only: `.moai/project.yaml`, `.cargo/config.toml`, `src/lane_env.rs`, `src/card/land/batch.rs`, `src/ops/card.rs`
- forbidden: everything under `src/`, `tools/`, `.cargo/`, `docs/` (private), `CLAUDE.local.md`

## Plan

1. S0 (done, read only): reread each cited line at tip `5c8b360d63`; record the line numbers that differ from the report (Intent).
2. S1: PLAN lists, for each file in Scope, the tests that read it (`grep -rn '<path>' tests/`, `moai repo-scans --refs <tip> HEAD`) and the exact sentences they pin; record the list in the Result. `next-flow.md` has 11 bytes of room under the cap of 8180 (8169 now), so every sentence it gains is paid for by one it loses.
3. S2: edit in this order, one file at a time with `card check` before each write: A5 and REQ-6 (`agents/impl.md`, `agents/audit.md`, `run.md`, `audit.md`, `build-slots.md`), REQ-8 and REQ-7, REQ-14, REQ-1 to REQ-4, REQ-9 to REQ-11, REQ-12, REQ-13, REQ-15. The lane writes the manifest hash of each changed skill file under `card line-lease`, recomputed from the file.
4. S3: update the pinned sentences in the tests S1 listed; run only those targets (AC-15), `cargo fmt --all`, then `moai check affected --card` once.
5. S4: SYNC writes the Result and the audit is a full tier 2 audit (`CLAUDE.md` is on the floor list). No hook or guard code changes, so no build of the tip needs installing.

## Risks

- Pinned sentences. 97 test files name `CLAUDE.md`, 8 name each of `agents/impl.md`, `agents/audit.md` and `workflows/work.md`, and `next-flow.md` sits 11 bytes under its cap. A reworded sentence fails a test that has nothing to do with the intent; Plan S1 lists them before the first edit and AC-15 runs them.
- A rule that stops giving work can idle a lane that could have worked. The `busy` state needs low free CPU and a high load together (SPEC-20261206-load-control D-1), so a quiet machine keeps dispatching; the bottleneck rule is the part that waits.
- Deleting the end-of-agent cleanup leaves build output on disk until the card ends. `worktree-gc` already trims a landed worktree's cargo output (`build-slots.md` Cleanup 3), and the disk floors of the slot tools (50 GB free) still refuse a run, so the cost is time on disk, not a lost build.
- The USER-DECISION rule for approvals moves a step from the user to a lane. It only applies after the user chose in the leader's conversation, and the lane's check is three-way (note, decisions log, `moai spec show`).

## Interview

- Q1: 새 카드를 줄 기준은 무엇인가요? → A: 병목 카드가 열려 있지 않고 `heavy-slot-status`가 `busy`가 아닐 때만(추천, 2026-12-06 19:58 KST).
- Q2: 기계 전체에서 동시에 도는 카드 체크는 몇 개인가요? → A: 하나이고 랜딩 체크는 따로 하나(추천).
- Q3: 에이전트가 끝날 때 빌드 폴더를 지우지 않으면 누가 치우나요? 증분 컴파일은요? → A: 카드가 랜딩되거나 반납된 뒤 `worktree-gc`가 치우고 증분은 지금처럼 꺼 둬요(추천).
- Q4: 이 SPEC을 승인하고, 레인이 SPEC 승인 줄을 옮겨 적는 규칙을 `CLAUDE.md`에 적을까요? → A: 승인(추천). 옮겨 적기는 리더의 USER-DECISION 노트, 결정 기록, `moai spec show`의 approval_digest 세 곳이 같을 때만이에요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 새 일을 줄지 정하는 부하 신호. 선택: (a) `heavy-slot-status`가 `busy`가 아니고 병목 카드가 없을 때 (이미 승인된 load-control 기준: 남은 CPU 20% 미만이고 1분 load가 코어의 2배 초과일 때만 `busy`) (b) 1분 load가 코어 수 이하일 때만 (지금 16코어에 load 17이라 거의 늘 멈춰요) (c) 카드 체크가 도는 동안은 늘 멈춤. 권장 (a): 숫자가 이미 하나 있고 사용자가 고른 값이에요. 오늘의 부하 77~93은 (a)에서도 `busy`라 멈췄을 거예요. | 사용자 선택 대기 | 문장 하나만 바꾸면 돼요 |
| D-2 | 기계 전체에서 동시에 도는 카드 체크 수. 선택: (a) 하나(랜딩 체크는 따로 하나) (b) 둘. 권장 (a): 오늘 사용자 지시("한 번에 한 카드만 테스트")와 같아요. | 사용자 선택 대기 | 숫자 하나 |
| D-3 | 끝난 에이전트가 빌드 폴더를 지우지 않으면 디스크가 쌓이는 것을 누가 막나. 선택: (a) 카드가 랜딩·반납된 뒤 `worktree-gc`가(오늘의 build-slots Cleanup 3) (b) 라운드마다 리더가 직접. 권장 (a): 이미 있는 명령이에요. | 이 레인의 제안 | 문장 되돌림 |
| D-4 | 증분 컴파일. 선택: (a) 꺼 둔 채 에이전트 문장에서 `CARGO_INCREMENTAL=0` 안내만 뺌 (b) 레인 빌드는 켬. 권장 (a): 켜면 워크트리 52개에 각 약 6.5 GiB가 다시 쌓여요(`.cargo/config.toml` 주석의 측정). 켜기는 코드와 설정 변경이라 이 SPEC 밖이에요. | `.cargo/config.toml`, `src/lane_env.rs`를 읽은 결과 | 해당 없음 |
| D-5 | 승인 옮겨 적기(REQ-11)를 `CLAUDE.md`에 규칙으로 적을지, 코드(`moai spec approve --from-note`)가 생길 때까지 두고 승인 옮겨 적기를 레인에게 계속 금지할지. 권장: 적는다(오늘 이미 그렇게 해서 일하고 있어요). | 사용자 선택 대기 | 문장 되돌림 |

### 이 SPEC이 하지 않는 항목

- R-1 (C6): `session-register --name leader`는 바꾸지 않아요. 근거는 Intent의 C6 줄이에요.
- R-2 (A8 우선순위): `moai card next`가 이미 우선순위로 정렬해요. 라운드 순서만 REQ-2로 고쳐요.
- R-3 (추적되지 않는 줄): A1·A3·A4·A9와 B4가 가리키는 `docs/lane-rules.md`, `docs/leader-rules.md`, `CLAUDE.local.md`의 줄은 이 카드가 못 써요. 같은 뜻으로 바꾸는 일은 리더가 해요. B4는 추적되는 문장에 겹치는 줄이 없어서 REQ-10과 AC-8이 확인만 해요.

## Result

- 초안(2026-12-06): 아직 승인과 구현 전이에요.
