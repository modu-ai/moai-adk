---
id: SPEC-20261216-land-gate-github-bisect
title: "랜딩 게이트가 빨간 배치를 GitHub에서 반씩 나눠 이분 탐색해요"
status: approved
revision: 1
created: 2026-12-16
approval: {by: user, at: 2026-12-16, basis: "모두 승인 — 리더 채팅에서 2026-12-17 00:03~00:05 KST 사이에 접수한 세 SPEC(C-1060·C-1083·C-1061) 묶음 답변. C-1083은 초안의 D-1~D-8 그대로 승인으로 읽음", digest: "sha256:0c8b666adc34db937ca59d1e09e94088fe66734899320de7fb9cf2e974517fd4"}
---

# 랜딩 게이트가 빨간 배치를 GitHub에서 반씩 나눠 이분 탐색해요

## Intent

랜딩 게이트 실패가 최근 30회 중 13회(43%)이고 평균 32분이에요. 게이트가 빨갛게 끝나면 지금 `card land-batch`는 전부 로컬로 범인을 가려요 — 실패 로그의 테스트가 파일 하나로 매핑될 때 용의자 한 헤드를 빼고, 안 될 때 `triage`가 헤드 하나씩·둘씩 로컬 프로브를 돌려요. 로컬 검사가 막히면(오늘의 로컬 Node 22 문제) 큐가 한 시간 넘게 묶여요. 이 SPEC은 GitHub 게이트 답이 Red일 때 배치를 반씩 나눈 두 조인을 `candidate/land-**`로 동시에 올려 GitHub 실행만으로 이분 탐색하고, 범인 헤드만 빼고 나머지를 같은 배치 실행에서 랜딩해요. Trunk·Mergify가 빨간 머지를 가르는 방식이에요.

## Docs

- `card land-batch`가 GitHub 게이트 답(Red)을 받으면 배치 헤드를 반씩 나눈 두 조인을 동시에 올리고 두 실행을 함께 기다려요. 한쪽만 Red면 Red 쪽만 다시 나누고, 범인 하나가 남으면 그 헤드만 빼고 나머지는 같은 배치 실행에서 조인 검사 뒤 랜딩돼요.
- 게이트가 로컬(`work_flow.land_gate: local`)인 프로젝트에서는 아무것도 바뀌지 않아요. 이 저장소는 `SPEC-20261216-land-gate-default`가 랜딩되면 기본값(GitHub)을 따라요.
- 속하는 개념: 랜딩 게이트, 배치 이분 탐색.

## Non-goals

- 로컬 suspect·triage·반-나누기 기계의 제거가 아니에요 — 게이트 답이 안 오거나(Unanswered·Unusable) 양쪽이 다 Red일 때의 폴백으로 그대로 남아요.
- `land-gate.yml`과 게이트 워크플로의 변경이 아니에요(no concurrency는 테스트가 고정, 실패 아티팩트 형식 그대로).
- 단일 `card land`의 내부 조인 검사, `card land-sync`, 레인 카드 검사(`ci-check`) 경로의 변경이 아니에요.
- C-1077 개정 3의 남은 단계(Windows 게이트 fail-fast·stop-on-red 취소 잡) — 별도로 진행돼요.
- 게이트 세기의 완화가 아니에요 — Green 판정(linux·windows 둘 다 success)과 drop 기록(`card.gate_red`)은 그대로예요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a landing batch whose profile enables the GitHub gate receives a Red gate answer for a join of two or more heads, `card land-batch` shall bisect the set on GitHub: the set is split once into two halves in landing order, one join per half is built on the integration tip, and both halves' `candidate/land-<join12>-on-<tip12>` branches are pushed before either run is waited for. · failure: none — GitHub이 아닌 게이트나 한 헤드짜리 세트는 기존 경로 그대로예요.
- REQ-2: The batch shall judge a half only from its matched `land gate` run, the run matched by that half's join head sha, with only a Green or Red verdict counting as decided.
- REQ-3: When exactly one half is Red, the batch shall continue the bisect with that half as the set. · failure: none — Red가 없는 세트는 이 분기에서 사라져요.
- REQ-4 (REQ-3): IF the set is one head, THEN the batch shall drop that head through the existing `card.gate_red` record with a reason naming the bisect.
- REQ-5 (REQ-3): IF the remaining heads' join passes the gate, THEN the remaining heads shall land in the same batch run.
- REQ-6: When both halves are Red, the batch shall stop the set without dropping any head and hand it to the existing local path (the suspect, triage and half-split machinery). · failure: none — 로컬 기계가 판정을 이어가요.
- REQ-7: When a half's verdict is not decided (Unanswered or Unusable), the batch shall hand the whole set to the existing local path without landing anything the bisect judged. · failure: none — 기존 폴백이 그대로예요.
- REQ-8: The bisect shall run no local check for its verdicts, its only local work being the precompile check of a join before its push and the branch cleanup after each answer.
- REQ-9: The bisect shall hand the set to the existing local path after six rounds without a single-head culprit, the round cap being a code constant.
- REQ-10: The bisect shall delete every branch it pushed before the batch goes on, leaving no ledger events beyond the drop records and the checks the existing paths already write.
- REQ-11: The landing flow reference (`skills/moai/references/flows/landing-release.md`) shall name the GitHub bisect as the red-gate path of a batch, with the local suspect-and-triage path as its fallback.
- REQ-12: The bisect's decision — the set each round splits, the answers it waits for, the round it stops on — shall depend on nothing but the gate answers.

## Acceptance

- AC-1 (REQ-1): 8헤드 세트의 게이트가 Red면 대기 시작 전에 두 반쪽 조인의 브랜치가 둘 다 푸시돼요(이름·순서 단정, 게이트 답은 시임 주입) · verify: `cargo test --locked --offline --test card land_gate_bisect::pushes_both_half_joins_before_waiting`
- AC-2 (REQ-2, REQ-3, REQ-4, REQ-5): 한쪽 Red·한쪽 Green이면 Red 쪽만 다음 라운드로 좁히고, 한 헤드가 남으면 `card.gate_red`로 드롭한 뒤 나머지 재조인이 같은 배치에서 랜딩돼요 · verify: `cargo test --locked --offline --test card land_gate_bisect::continues_with_the_red_half_and_drops_the_last_culprit`
- AC-3 (REQ-6): 양쪽이 다 Red면 아무 헤드도 드롭하지 않고 세트를 로컬 경로로 넘겨요 · verify: `cargo test --locked --offline --test card land_gate_bisect::both_halves_red_hands_the_set_to_the_local_path`
- AC-4 (REQ-7): 한쪽 답이 안 오면(Unanswered·Unusable) 세트 전체를 로컬 경로로 넘겨요 · verify: `cargo test --locked --offline --test card land_gate_bisect::an_undecided_half_hands_the_set_to_the_local_path`
- AC-5 (REQ-8): 이분 탐색 라운드에서 로컬 체크가 한 번도 돌지 않아요(프리컴파일과 브랜치 정리만) · verify: `cargo test --locked --offline --test card land_gate_bisect::the_bisect_runs_no_local_check`
- AC-6 (REQ-9): 6라운드를 넘기면 세트를 로컬 경로로 넘겨요 · verify: `cargo test --locked --offline --test card land_gate_bisect::the_bisect_gives_up_after_its_round_cap`
- AC-7 (REQ-10): 푸시한 브랜치가 배치가 다음 일을 하기 전에 모두 삭제돼요 · verify: `cargo test --locked --offline --test card land_gate_bisect::deletes_every_pushed_branch_before_going_on`
- AC-8 (REQ-11): `landing-release.md`가 GitHub 이분 탐색을 red-gate 경로로, 로컬 경로를 폴백으로 이름해요 · verify: `cargo test --locked --offline --test card land_gate_bisect_doc::the_flow_reference_names_the_github_bisect`
- AC-9 (REQ-12): 같은 답 순서에 같은 라운드가 나와요(결정 함수 단정) · verify: `cargo test --locked --offline --test card land_gate_bisect::the_decision_depends_only_on_the_answers`

## Scope

- write: `src/card/land/batch/bisect.rs` (새 파일 — 결정 함수와 라운드 기계)
- write: `src/card/land/batch.rs` (Red 갈래가 GitHub 게이트일 때 이분 탐색을 부르는 진입)
- write: `src/card/land/ci_gate.rs` (두 조인의 푸시·대기 도우미 — 기존 attempt 기계 재사용)
- write: `tests/card/land_gate_bisect.rs` (새 파일 — 시임 주입 결정 테스트)
- write: `tests/card/card_land_gate_cli.rs` (REQ-1이 바꾼 푸시 수열을 고정한 기존 테스트의 갱신 — 승인된 동작 변경의 직접 귀결이고 시나리오 단정은 유지)
- write: `tests/card/land_gate_bisect_doc.rs` (새 파일 — 흐름 참조 문장 단정)
- write: `tests/card/main.rs` (모듈 선언 두 줄)
- write: `skills/moai/references/flows/landing-release.md` (red-gate 경로 문장)
- write: `.moai/specs/SPEC-20261216-land-gate-github-bisect/spec.md`
- shared (line lease): `tools/repo_scans.json` (`reads-skills` 규칙 파일에 `land_gate_bisect_doc.rs` 추가 — 문서 텍스트 테스트가 검사 시점에 저장소 파일을 읽기 때문)
- read-only: `src/card/ci_check.rs` (푸시·대기·기록 도우미), `src/card/land/batch/gate_red.rs` (드롭 기록), `src/card/run_record.rs`, `.github/workflows/land-gate.yml` (변경 없음)
- forbidden: `.github/workflows/**` (이 SPEC은 워크플로를 고치지 않아요), `src/card/land/queue.rs`, `tests/areas.toml` (새 모듈 첫 단어 `land`는 card 영역이라 목록 변경이 없어요), `src/ops/card.rs`, `src/ledger/**`

실제 사용자 장부와 HOME은 쓰지 않아요. 테스트는 임시 HOME·임시 git 프로젝트와 게이트 답 시임만 써요. GitHub 실행은 시임이 대신하고, 체크는 Mac에서 돌지 않아요 — 체크 결과는 `moai card ci-check`(GitHub Linux)로 만들어요.

## Plan

1. `tests/card/land_gate_bisect.rs`에 결정 함수의 실패 테스트를 먼저 써요(답 시임 주입: AC-1~7, AC-9).
2. `src/card/land/batch/bisect.rs`에 결정 함수와 라운드 기계를 두고, `ci_gate.rs`에 두 조인의 푸시·대기 도우미를 더해요. `batch.rs`의 Red 갈래(게이트 GitHub·헤드 2 이상)가 결정 함수를 불러요.
3. `landing-release.md`에 red-gate 경로 문장을 넣고, `land_gate_bisect_doc.rs`와 `reads-skills` 등록(줄 임대)으로 고정해요.
4. READY는 `moai card ci-check`(GitHub Linux)로 만들고, tier 2라 guard-mutant 줄과 함께 올려요.

## Risks

- 각 라운드가 두 실행을 쓰고 실행 하나가 길어요(관측 평균 32분, 상한 60분). 8헤드 배치의 최악은 3라운드라 GitHub 시간으로 1~2시간이 될 수 있어요 — 오늘의 로컬 정체(1시간+)와 맞바꾸는 절충이고, AC-8의 전후 측정이 근거가 돼요. 라운드 상한(REQ-7)이 무한 대기를 막아요.
- Windows 게이트의 fail-fast(C-1077 개정 3)가 아직 없어 Green 판정에 두 잡이 다 끝나야 해요. 이분 탐색은 판정만 쓰므로 그 개정과 독립이에요.
- 같은 조인·팁의 재시도는 원격 브랜치를 재사용해 같은 실행을 기다려요(기존 계약) — 이분 탐색의 반쪽 조인이 이전 라운드의 조인과 우연히 같아도 안전해요.
- 이 저장소에서는 C-1114가 랜딩되기 전까지 게이트가 local이라 이 기능이 돌지 않아요(의존성). 제품으로는 GitHub 게이트 프로젝트에 바로 효과가 있어요.
- 흐름 참조 문장의 텍스트 테스트는 검사 시점에 저장소 파일을 읽어 스캔 레지스트리 등록이 필요해요(C-1111의 수업) — 줄 임대로 등록을 Scope에 넣었어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 결정 함수(라운드·분할·정지)는 새 `batch/bisect.rs`의 순수 함수로 두고 `batch.rs`는 Red 갈래 진입만 더해요 | 답만으로 결정이 정해져 REQ-10의 테스트가 쉬워지고, `batch.rs`(2200줄) 손대는 줄이 최소예요 | 결정 함수를 batch.rs에 인라인해요 |
| D-2 | 두 반쪽 조인을 대기 시작 전에 둘 다 푸시해요(대기는 배치 프로세스 안에서 순서대로, GitHub 실행은 동시에) | 실행 매칭이 join head sha 기반이라 두 실행이 섞이지 않고, land-gate.yml은 no-concurrency가 계약(더 새로운 푸시가 오래된 실행을 취소하지 않음)이에요 | 한쪽씩 순서대로 올려요(시간 2배) |
| D-3 | 양쪽이 다 Red면 드롭 없이 로컬 경로로 넘겨요 | 서로 다른 반쪽이 같이 빨간 건 원인이 헤드가 아니라는 신호고, triage의 Everywhere 처리가 이미 이 판정을 갖고 있어요 | Red 한쪽을 임의로 골라 계속해요(거절 — 오진 위험) |
| D-4 | 답이 안 오는 반쪽이 있으면 세트 전체를 로컬 경로로 넘겨요 | 결정된 정보만으로는 범인이 반대쪽에 있다고 못 박을 수 없어요 | 결정된 Red 반쪽만 계속해요(거절 — 미결 반쪽에 범인이 남아요) |
| D-5 | 라운드 상한은 코드 상수 6이에요 | 배치 상한 8헤드의 log2는 3이고, 이상 상태(답 뒤집힘)에도 정지를 보장해요 | 상수를 올리거나 내려요 |
| D-6 | 프리컴파일 검사는 남겨요(REQ-6의 유일한 로컬 작업으로 이름) | 컴파일 안 되는 조인을 GitHub 예산에 올리지 않는 게 기존 계약(SPEC-20261214-land-gate-precompile)이에요 | 빼면 빨간 조인 푸시로 실행 낭비가 생겨요 |
| D-7 | 흐름 참조 문장의 테스트는 `reads-skills` 규칙 파일에 줄 임대로 등록해요 | 문서 텍스트 테스트가 검사 시점에 저장소 파일을 읽으면 스캔 표가 요구해요(C-1111 체크 1차의 수업) | 등록을 빼면 카드 체크가 다시 빨개져요 |
| D-8 | 이분 탐색의 반쪽 조인도 기존 `ci_gate` attempt 기계(브랜치 이름·재사용·반환 전 삭제)를 재사용해요 | 푸시·매칭·정리의 계약이 한 곳에 있어요 | 반쪽 전용 푸시 경로를 만들어요(거절 — 계약이 둘로 나눠져요) |

## Interview

- Q1: `SPEC-20261216-land-gate-github-bisect` revision 1을 승인할까요(D-1 결정 함수 분리, D-2 두 반쪽 동시 푸시, D-3 양쪽 Red는 로컬 경로, D-4 미결은 로컬 경로, D-5 라운드 상한 6, D-6 프리컴파일 유지, D-7 문서 테스트 레지스트리 등록, D-8 attempt 기계 재사용)? → A: 모두 승인(USER-DECISION 노트 15538, 결정 기록 156행 — C-1060·C-1083·C-1061 묶음 답변)

## Result

- 구현: `src/card/land/batch/bisect.rs`(신규)의 결정 함수 `decide`가 `GateAnswers` provider의 답만으로 라운드를 정해요(REQ-12) — 반씩 분할하고 두 반쪽 조인을 대기 시작 전에 모두 푸시하고(D-2), 한쪽만 Red면 Red 쪽만 다음 라운드로 좁혀요(REQ-3). 한 헤드가 남으면 범인을 드롭하고 나머지를 반환해요(REQ-4·5), 양쪽 Red·미결·여섯 라운드 초과(`ROUND_CAP` 상수)는 로컬 경로로 넘겨요(REQ-6·7·9), 모든 반쪽 푸시 전에 프리컴파일 검사를 돌리고(REQ-8·D-6) 라운드마다 cleanup해요(REQ-10). `src/card/land/batch.rs`(+155)는 Red 갈래 최상단에 진입을 뒀어요(GitHub 게이트·헤드 2 이상·시임 없음 조건) — `BisectGate` provider가 조인 생성·프리컴파일·푸시·대기·cleanup을 맡고 답을 `record["bisect"]`에 기록하고, 범인 드롭은 기존 `red_heads.record`(`card.gate_red`)를 재사용해요. `src/card/land/ci_gate.rs`(+133)에는 `push_bisect_join`(기존 file_in_tree·remote_branch 재사용·push_rev 기계), `wait_bisect_join`·`HalfAnswer`, `delete_bisect_branches`를 더했어요. `tests/card/land_gate_bisect.rs`(신규 8개 — 시임 provider로 AC-1~7·AC-9 전부)·`tests/card/land_gate_bisect_doc.rs`(신규, AC-8)·`tests/card/main.rs`(선언 2줄)이고, `skills/moai/references/flows/landing-release.md`의 red-gate 문단에 GitHub 이분 탐색 문장을 하나 넣었어요(REQ-11).
- 기존 고정 테스트 갱신: `tests/card/card_land_gate_cli.rs`의 `land_gate_red_the_failing_test_names_one_head_and_the_rest_lands` — pushed 기대를 2→14로 올렸어요(Red 조인 + 6라운드×반쪽 2 + 축소 조인), 라운드별 서로 다른 두 반쪽 조인 단정과 `bisect` 기록 단정(outcome local·rounds 6)을 더했고, 시나리오·나머지 단정은 전부 유지했어요(약화 없음, +19/−4). SPEC Scope에 이 파일을 승인 후 추가했어요(REQ-1 동작 변경의 직접 귀결).
- 검증(이 레인이 heavy slot 안 전경으로 직접 실행): TDD로 신규 8테스트가 구현 전 red(3차 시행, 전부 의도한 red)인 걸 확인한 뒤 green으로 만들었어요. 최종 `cargo test --locked --offline --test card land_gate_bisect` exit 0, 8 passed(문서 테스트 포함 총 9 passed); `land_gate_bisect_doc`은 문장 추가 전 red(exit 101) → 추가 뒤 exit 0; 갱신 테스트를 포함한 `--test card land_gate` 25 passed; wider guard `--test card land_` 405 passed / 0 failed(갱신 전 404 + 갱신 1); `cargo test --locked --offline --test card land_gate_bisect`(최종 트리, 문서 포함) 9 passed; 레지스트리 `cargo nextest run --test repo_scans_table -E 'test(=every_file_reader…) | test(=each_scanning…) | test(=every_named_file_exists)'` 3 passed; `cargo clippy --offline --locked --all-targets -- -D warnings` exit 0; `cargo fmt --all`·`git diff --check`·rustfmt --check exit 0; landing-release.md를 읽는 기존 최상위 테스트 4개(sync_marker_form 81·next_flow_skill_scan 6·plain_question_scan 10·run_sync_text 2) exit 0.
- 등록: `tools/repo_scans.json`(공유 파일, 줄 임대로 편집)의 reads-skills 규칙에 `land_gate_bisect_doc.rs`를 추가했어요 — 문서 텍스트 테스트가 검사 시점에 저장소 파일을 읽기 때문이에요(C-1111의 수업 재적용).
- Plan 대비: Plan 1~4는 그대로 갔어요. 추가로 생긴 것은 위의 `card_land_gate_cli.rs` 갱신과 레지스트리 등록이고 둘 다 Scope에 있어요.
- 구현 참고(계약 유지): 양쪽 Green이 Red 부모와 모순되면 같은 세트를 다시 물어 라운드를 하나 더해요(답 순서만으로 도달 가능한 유일한 이상 경로 — bisect.rs 문서 기록). 프리컴파일이 실패한 반쪽은 판정으로 쓰지 않고 미결로 로컬 폴백해요(REQ-8 글자 그대로). 조인 커밋이 매 라운드 새로 만들어져 sha가 달라지므로 테스트는 이름 반복 단정 대신 라운드 구조를 단정해요.
- 전후 측정(카드 기준 3): before는 장부 실측이에요 — 오늘 C-1112·C-1114 배치의 GitHub 게이트 Red(cli_help_completeness) 뒤 손 triage로 범인(C-1112)을 가리고 C-1114만 먼저 랜딩하는 데 배치 재검사가 들었어요. 이번 릴리스 범위의 관측치는 게이트 실패 43%(30회 중 13회), 평균 32분, 로컬 정체 시 60~90분이에요. after는 구조 비용으로만 확정돼요(라운드당 병렬 실행 2건, 상한 6라운드) — 실제 after 수치는 이 기능이 랜딩된 뒤 첫 실제 GitHub Red 배치에서 나오므로, 카드 기준 3은 그 측정을 후속으로 남기고 사유와 함께 withdraw할 예정이에요.
- not_run: `moai check affected`·`card ci-check`의 로컬 실행(Mac 금지 — READY는 GitHub ci-check로 만들어요), Windows·macOS 실행, 실제 GitHub Red 배치에서의 after 측정(첫 실사례 대기).
