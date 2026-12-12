---
id: SPEC-20261210-land-delta
title: "랜딩 묶음 검사의 델타: 수신증이 덮은 대상은 다시 돌리지 않고 주기마다 전체 세트"
status: approved
approval: {by: user, at: 2026-12-10, basis: "USER-DECISION C-956 — 리더가 위임 결정 131(결정 로그 198)과 사용자 결정 197로 승인, moai spec show의 digest를 직접 읽어 확인", digest: "sha256:a2f39851e1dd6f464dd2de8e61bd87b2942daac76905fe95fca6318572580cdd"}
revision: 1
created: 2026-12-10
parent: null
---

# 랜딩 묶음 검사의 델타: 수신증이 덮은 대상은 다시 돌리지 않고 주기마다 전체 세트

## Intent

사용자 결정 197(2026-12-10 16:51 KST, "차이만 + 주기적 전체")의 구현: `moai card land-batch`의 넓은 검사가 오늘은 매번 조인 범위의 전체 세트(`wide_options()` = `Pick::Full` + `full: true`)를 돌려요(리더 측정: 오늘 9번 실행, 한 번에 약 997초·5,163 테스트). 묶음의 각 head가 가진 자격 있는 카드 세트 PASS 수신증(`check affected --card`, 그 head에서, 장부 `check.run` 행이 확인)이 덮은 대상은 다시 돌리지 않고, 조인 선택에서 그 커버리지 바깥의 대상과 두 개 이상의 head가 함께 바꾼 파일이 고르는 대상만 돌려요. 전체 세트는 마지막 전체 세트 PASS 이후 N번째 랜딩(기본 5, `.moai/project.yaml`의 `work_flow.full_set_every`)과 릴리스 전에 돌아가고, 그 주기는 장부가 세요. 증거 없는 PASS는 없어요 — 수신증이 없거나 자격이 없는 head는 그 대상이 다시 돌아요. 이 규칙은 제품 기본값으로 사용자 프로젝트에도 적용돼요(Rust가 아닌 스택의 선언 검사 포함).

## Docs

랜더: 묶음 검사가 델타만 돌 때 랜딩 답변이 어떤 대상을 재사용했고 어떤 대상을 새로 돌렸는지, 다음 전체 세트까지 남은 랜딩 수를 알려줘요. 프로젝트 관리자: 주기 N은 `.moai/project.yaml`의 `work_flow.full_set_every`로 바꿔요(기본 5; `deny_unknown_fields`라 설치본이 이 키를 아는 바이너로 갱신된 뒤 값을 넣어요). 릴리스: 릴리스 CI는 오늘처럼 플랫폼마다 전체 검사 세트를 돌려요 — 델타는 랜딩 묶음에만 적용돼요.

## Non-goals

- 수신증 줄의 형태 변경은 하지 않는다 — 요약 줄은 개수만 담고, 커버리지는 배치가 각 head의 카드 범위 선택을 그때그때 다시 계산해 얻는다(줄에 대상 이름을 넣지 않는다).
- `card land`(단일)과 `card land-sync`의 검사 형태 변경은 하지 않는다(같은 `run_check` 경로를 공유하지만 이 SPEC이 묶음의 규칙만 바꾼다).
- 릴리스 CI의 전체 세트를 델타로 바꾸지 않는다(금지: 릴리스 전 전체 세트 생략).
- 수신증의 신뢰 조건(장부 확인·base 조상·rerun 없음)을 완화하지 않는다.
- 스캔 커버리지 규칙(REQ-20: 이 프로그램의 전체 실행만 스캔을 덮는다)을 바꾸지 않는다 — 델타 실행은 스캔 커버리지를 주장하지 않는다.

## Requirements

- REQ-1: When every file a join target's selection names was changed by at most one moving head that holds a qualified card-set receipt (a `check affected --card` PASS summary naming that exact head, whose base is an ancestor of the head and whose line a ledger `check.run` row confirms), the batch's check shall run only the join selection's targets outside the union of those receipts' card-set selections, computed by re-deriving each receipt's selection from its own summary range at batch time. · failure: none — the run selection is the outcome.
- REQ-2: When a join target's selection names a file that more than one moving head changed, or no qualified receipt covers the target, the batch's check shall run that target. · failure: none — the run selection is the outcome.
- REQ-3: When a moving head holds no qualified card-set receipt, the batch shall give it no evidence it did not run: the head's own selection targets run, and the batch's PASS rests only on what it ran. · failure: none — the guard is the outcome.
- REQ-4: When the landings recorded since the ledger's last full-set PASS record reach the configured period N (default 5) or no such record exists, the batch shall run the full join set and record its PASS in the ledger as the next full-set record. · failure: none — the run and the record are the outcome.
- REQ-5: The landing answer shall name how many targets the batch reused from receipts, how many it ran, and how many landings remain until the next full set. · failure: none — the answer is the outcome.
- REQ-6: The full-set period N shall be read from `.moai/project.yaml`'s `work_flow.full_set_every` with default 5. · failure: none — the setting is the outcome.
- REQ-7: A project without a Rust stack (declared checks included) shall follow the same delta rule through the same selection machinery. · failure: none — the selection is the outcome.
- REQ-8: The release path shall keep its full check set: no delta replaces the release run's per-platform check set. · failure: none — the release set is the outcome.
- REQ-9: A delta run shall claim no scan coverage: `scans_covered` stays a property of a full join run only, and tier 2 scan steps keep coming from verdict receipts. · failure: none — the refusal of scan coverage is the outcome.

## Acceptance

- AC-1 (REQ-1, REQ-3): 자격 있는 카드 수신증을 가진 head들만의 묶음에서 수신증이 덮은 대상은 다시 돌지 않고, 델타와 재사용 대상이 답변에 적혀요 · verify: `cargo test --locked --offline --test card_land_batch_cli` (임시 프로젝트, 돌린 대상 목록으로 확인)
- AC-2 (REQ-2): 두 head가 같은 파일을 바꾸면 그 파일이 고르는 대상은 다시 돌아요 · verify: `cargo test --locked --offline --test card_land_batch_cli`
- AC-3 (REQ-4): 마지막 전체 세트 PASS 뒤 N번째 랜딩(기본 5)에서는 전체 세트를 돌고 장부에 전체 세트 PASS 기록을 남겨요 · verify: `cargo test --locked --offline --test card_land_batch_cli`
- AC-4 (REQ-3): 수신증이 없는 head의 대상은 돌고 증거 없는 PASS는 없어요 · verify: `cargo test --locked --offline --test card_land_batch_cli`
- AC-5 (REQ-5, REQ-8): 랜딩 답변의 재사용·새 실행·남은 랜딩 수와 릴리스 전체 세트 유지가 문서와 코드에서 같아요 · verify: `manual: CLAUDE.md와 next-flow.md의 diff가 결정 197의 규칙을 보이고 릴리스 CI 절은 전체 세트를 유지한다`
- AC-6 (REQ-6, REQ-7): 비 Rust 임시 프로젝트에서 같은 규칙이 돌고 `work_flow.full_set_every`로 주기가 바뀌어요 · verify: `cargo test --locked --offline --test card_land_batch_cli`
- AC-7 (REQ-9): 델타 실행이 스캔 커버리지를 주장하지 않아요 · verify: `cargo test --locked --offline --test card_land_batch_cli`

## Scope

- write: `src/card/land`(batch.rs의 자격·커버리지·델타·주기·기록), `src/card/land.rs`, `src/check_affected.rs`(선택 재계산과 좁힌 실행), `src/profile.rs`(`work_flow.full_set_every` — 공유 파일이라 `card line-lease`로 씀), `tests/card`(card_land_batch_cli.rs와 신설 테스트), `CLAUDE.md`(Verify 58-59행), `skills/moai/references/flows/next-flow.md`(54행), `.moai/specs/SPEC-20261210-land-delta/`
- read-only: `src/card/ready_receipt.rs`(판정기), `src/card/land/runner_row.rs`(check.run 행), `src/ledger/workflow.rs`(land 이벤트), `.github/workflows/release.yml`(전체 세트 유지 확인)
- forbidden: 테스트 삭제·skip, 수신증 없는 PASS, 릴리스 전 전체 세트 생략, 스캔 커버리지 규칙 완화, 요약 줄에 대상 이름 추가

## Plan

1. SPEC 커밋(이 파일) → 승인 요청(digest) → 승인 대기. 승인 전 구현 커밋 없음.
2. `src/check_affected.rs`: 범위만으로 선택을 계산하는 읽기 경로와, 배치가 좁힌 Selection을 넘겨 실행하는 경로를 둔다(`--full`의 의미는 오늘 그대로).
3. `src/card/land/batch.rs`: 카드 수신증 자격(part_ok + 장부 확인), head별 선택 재계산과 커버리지 합, 델타 실행, 주기 카운터(장부의 `check.run` pick=full 행과 `card.landed` 수), 전체 세트 PASS 기록, 답변의 재사용·새 실행·남은 랜딩 수 필드.
4. `src/profile.rs`: `WorkFlowSettings.full_set_every`(기본 5).
5. `CLAUDE.md` Verify와 `next-flow.md`를 결정 197 문구로; 컴파일 인 문서 핀 테스트(batch.rs 1433-1455) 갱신.
6. `tests/card`: 델타 스킵·같은 파일·주기 전체·수신증 없는 head·비 Rust 프로젝트·스캔 비주장 테스트와 증거 가드의 guard-mutant.
7. `cargo fmt --all` → `moai check affected` 맨 채로 → SPEC Result → `card submit`.

## Risks

- 커버리지를 재계산하는 것은 수신증 줄에 대상을 넣는 것보다 배치 때 비용이 든다: 선택 계산은 테스트 실행보다 훨씬 싸고(읽기만 함), head의 트리는 고정이라 결정론적이에요.
- 두 head가 같은 파일을 바꾼 뒤 각자의 수신증이 그 대상을 덮어도 조인 트리에서는 행동이 달라질 수 있어요: 같은 파일 규칙(REQ-2)이 그 대상을 강제로 다시 돌려요.
- `deny_unknown_fields`라 낡은 설치본이 `full_set_every` 키를 모르면 프로필을 거절해요: 리더가 설치본 갱신을 먼저 하고(랜딩 뒤 절차) 값을 넣도록 Docs에 적었어요.
- 델타 실행이 스캔을 덜 커버하면 tier 2 랜딩의 스캔 단계가 수신증에서 못 나올 수 있어요: REQ-8이 오늘의 판정기(판결 수신증의 scan:<id> 단계)를 그대로 쓰게 해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 커버리지는 배치가 head별 선택을 재계산해 얻는다 — 수신증 줄은 개수만 담는다 | 요약 줄 형태(`summary_line_full`)를 건드리지 않기 위해; 선택은 범위의 결정 함수 | 줄에 대상 목록을 넣는 형태로 바꾸면 요약 줄 소비자 전부를 다시 검토 |
| D-2 | 주기 카운터는 장부에 산다 — 배치의 전체 세트 PASS가 `check.run`(pick=full) 행을 남기고 주기는 마지막 그 행 뒤 `card.landed` 수 | 장부가 유일한 공유 상태이고 check.run 행 판독기(runner_row)가 이미 있음 | 상태 파일로 옮기면 두 세션이 같은 주기를 못 읽음 |
| D-3 | 델타는 랜딩 묶음에만 적용하고 릴리스 CI는 전체 세트 유지 | 결정 197의 "차이만 + 주기적 전체"와 금지 목록 | 릴리스까지 델타를 쓰면 배포 전 증거가 좁아짐 |
| D-4 | 델타 실행은 스캔 커버리지를 주장하지 않는다 — 스캔 단계는 판결 수신증의 `scan:<id>`에서만 | REQ-20(이 프로그램의 전체 실행만 스캔을 덮는다)과 감사 증거의 정직 | 델타가 스캔을 덮는다고 주장하면 감사 증거가 거짓이 된다 |

## Interview

- Q1: 이 설계(커버리지 재계산, 장부 주기 카운터, 릴리스 전체 유지, 주기 키)를 승인할 것인가? → A: 승인. 위임 결정 131과 사용자 결정 197("차이만 + 주기적 전체")으로 리더가 기록했어요(USER-DECISION C-956 노트 14258, 결정 로그 198; digest sha256:a2f39851…를 리더가 직접 읽어 확인). REQ-3의 증거 가드·REQ-4의 주기·REQ-8의 릴리스 전체 유지가 결정 197과 같은지 리더가 확인했어요.
- Q2: 왜 수신증 줄에 덮은 대상을 적지 않는가? → A: 요약 줄은 오늘 개수만 담고 그 형태를 읽는 소비자가 많아요; 선택 재계산은 읽기만 하는 싸고 결정론적 경로라 D-1로 정했어요.

## Result

2026-12-10, 이 워크트리(`.claude/worktrees/c956-land-delta`, 브랜치 `task/land-delta-20261210`, head 60ff5f22792cfc7b16754ea455f8f3f96a51e281)에서 측정했어요. `src/card/land/batch.rs`가 이동 head별로 수신증 자격을 따져요(bare 전체 실행 + parent 체인 + 장부 확인, 또는 selection=card 수신증 + base 조상 + 장부 확인) — 커버리지는 각 수신증의 자기 범위 선택을 조인 트리에서 재계산해 합쳐요(실행이 쓰는 같은 선택 파이프라인), 두 개 이상 head가 함께 바꾼 파일이 고르는 조인 대상은 강제로 다시 돌아요. 실행은 델타만 돌아요(`run_timed_delta` — RunOptions 확장 대신 전용 진입점을 택한 설계 편차: 다른 RunOptions 리터럴이 있는 `src/ops/check.rs`가 카드 범위 밖이라서요). 주기 카운터는 장부의 `check.run` pick=full 행 이후 `card.landed` 수를 세요(`work_flow.full_set_every` 기본 5, 기록 부재 시 전체), 배치의 전체 PASS가 pick=full 행을 남겨요(`src/card/land/runner_row.rs`의 `record_full`), 답변에는 재사용·실행·landings_until_full이 있고 델타 실행은 scans_covered를 주장하지 않아요. `src/check_affected.rs`는 선택 재계산 읽기 경로(choose_facts/choice_for/targets_of)와 좁힌 실행을 얻고, 요약 줄에 delta=<n> 단어가 붙어요(델타 경로만). `src/card/land/receipt.rs`의 card_set_receipt는 pub(super)가 됐어요. CLAUDE.md Verify 58-59행과 skills/moai/references/flows/next-flow.md 54행을 결정 197 문구로 다시 썼어요(붙어 있던 다음 불릿도 분리). tests/fixtures/land_boundary/land_batch_git_calls.txt 골든을 재생성했어요 — 추가된 git 호출은 전부 읽기 전용(rev-parse·merge-base --is-ancestor·diff --name-only)과 재배치된 private-worktree 호출이에요.

테스트: `tests/card/card_land_batch_cli.rs`에 ac1~ac7(기준·REQ 이름) 6개 신설 + World 변형(with_package·with_profile·with_declared_checks)·full_set_record 헬퍼, `tests/card/card_land_boundary_cli.rs`의 BATCH_KEYS에 답변 필드를 더했어요. 기존 수신증 자격 테스트들은 수정 없이 통과해요.

측정한 검증(명령과 결과 그대로):

1. `cargo nextest run --locked --offline --test card -E 'test(card_land_batch_cli)'` → `Summary [ 153.681s] 69 tests run: 69 passed, 1980 skipped`, exit 0 (heavy slot)
2. `cargo nextest run --locked --offline --no-fail-fast --test card -E 'test(card_land_join_cli) or test(card_land_sync_cli) or test(card_land_boundary_cli) or test(card_ready_receipt_cli)'` → `Summary [  36.744s] 69 tests run: 69 passed, 1980 skipped`, exit 0 (heavy slot)
3. `cargo nextest run --locked --offline --test card -E 'test(check_affected_cli) or (defaults_cli) or (exit_code) or (selection) or (rerun) or (non_rust) or (touch)'` → 93 passed, exit 0 (run_measured 리팩터링의 동작 동일 증명)
4. `cargo clippy --offline --locked --all-targets -- -D warnings` → exit 0 (초기화 수정 뒤 최종 트리, heavy slot)
5. `cargo fmt --all` → 멱등 확인

- AC-1: met — 수신증 커버 대상 미재실행 + 답변 카운트
- AC-2: met — 같은 파일 강제 재실행 — ac2
- AC-3: met — 주기: 전체→델타→전체, 기록 행 수 증가 — ac3
- AC-4: met — 수신증 없는 head 자기 대상 실행 — ac4
- AC-5: met — 문서 재작성 + 릴리스 CI 절 불변
- AC-6: met — 비 Rust 프로젝트 동일 규칙 + full_set_every 주기 — ac6
- AC-7: met — 델타가 스캔 커버리지 주장 안 함 — ac7

not_run: 리터럴 형태의 카드별 타깃 명령은 이 트리에 없어요(card 영역 크레이트 → `--test card -E` 형태로 동일 테스트 실행). lib 단위 테스트와 문서 핀 테스트는 초기화 오류 수정 전에는 컴파일이 막혔고, 수정 뒤 READY check에서 실측돼요.

범위 확장·리스: SPEC 경로(rev 10), tests/fixtures/land_boundary/land_batch_git_calls.txt(골든 재생성), 공유 파일 line-lease — src/profile.rs 두 번(52d55cd9d7의 키, 1fa8466dca의 초기화 수정)과 skills/moai/references/source-manifest.json(6d23b33e86).

승인 경위: 승인 digest는 리더가 직접 읽었어요(USER-DECISION 노트 14258, 결정 로그 198, sha256:a2f39851…) — 승인 전 구현 커밋은 없어요(SPEC 커밋 뒤 첫 구현 커밋).
