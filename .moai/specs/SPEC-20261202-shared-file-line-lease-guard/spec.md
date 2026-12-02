---
id: SPEC-20261202-shared-file-line-lease-guard
title: "Refuse an edit or commit of a shared file without a held line lease"
status: approved
revision: 1
created: 2026-12-02
approval:
  by: user
  at: 2026-12-02
  basis: "AskUserQuestion 2026-12-02, answers '승인 (추천)' (design) and '안 만들기 (추천)' (no persistent lease), recorded by the leader session in ledger decision note 12294"
  digest: "sha256:7b51dda61e54539548087003990e9f5b65f03308b187a77a9b0d4f42321c6f43"
---

# Refuse an edit or commit of a shared file without a held line lease

## Intent

공유 파일(.moai/project.yaml의 shared_files)은 카드 스코프로 예약되지 않고 `moai card line-lease`로 한 줄씩만 고치는 규칙이 있다. 이 규칙은 지금 텍스트(CLAUDE.local.md 레인 규칙)로만 존재해서, 최근 카드에서 레인이 src/profile.rs를 리스 없이 Edit 도구로 두 번 고치는 일이 반복됐다(audit 노트 12271, 레인 노트 12268). 이 변경은 그 원인을 코드에 고정한다: 훅 쓰기 가드가 공유 파일에 대한 쓰기와 커밋을 리스 없이 막고, 거절 메시지가 리스 명령을 알려 준다. 함께 바로 앞 템플릿 정리 카드에서 배운 두 번째 교훈(노트 12275)을 넣는다: card/에서 spec/으로 브랜치 이름을 바꾸면 이름 변경 전 커밋들이 Moai-Spec 트레일러가 없어 검사에 걸리는데, missing_spec finding이 해결 명령을 알려 주게 한다.

## Docs

레인과 일반 사용자에게 보이는 변화: 공유 파일을 Write·Edit 도구로 고치면 훅이 거절하며 `card line-lease <card> --generation <g> --path <경로> -- <명령>` 형태를 알려 준다. 리스 안에서 실행한 명령과 리스가 살아있는 세션의 쓰기는 그대로 허용된다. `git add`·`git commit`이 공유 파일 변경을 가져가는 경우도 같은 규칙을 따른다. `moai trailer-check`와 `check affected`의 missing_spec finding은 브랜치 이름에서 SPEC id를 찾아 `moai trailers --spec <id>` 명령과 "이름 변경 전 커밋은 재작성(amend·rebase)으로 트레일러를 붙여야 한다"는 안내를 함께 출력한다. 일반 프로젝트 사용자에게는 동작 변화가 없다: shared_files 키가 없거나 장부를 읽을 수 없으면 가드는 아무것도 막지 않는다.

## Non-goals

- Write/Edit 도구가 쓸 수 있는 영구(상시) 리스 형태는 만들지 않는다(기본 선택: 파일 도구 쓰기는 항상 거절하고 안내가 리스 안의 bash 편집을 가리킨다; 제품 변경은 후속 카드).
- card submit의 outside-scope 줄은 보고 전용으로 남긴다(문서와 테스트가 고정한 정책이고, 리스를 쓴 정당한 편집도 제출 시점엔 스코프 밖이므로 거절로 바꾸면 정상 흐름을 막는다).
- 임의 셸 명령(sed -i, tee 등)의 공유 파일 쓰기 일반 검출은 하지 않는다 — 신뢰할 수 있는 입력(도구 대상 경로, git add/commit이 가져가는 경로, line-lease 래퍼 구문)만 판정한다.
- tests/areas.toml, src/lib.rs, src/help.rs 등 공유 파일 자체는 이 SPEC이 고치지 않는다(테스트 파일 이름을 hooks-*로 지어 areas.toml 편집을 피한다).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a Write, Edit, MultiEdit or NotebookEdit tool call targets a path that overlaps a shared_files entry of the project profile, the tool preflight guard shall refuse the write with a message naming the exact card line-lease command for that path. · failure: none — this requirement is itself the refusal path; there is no further failure branch.
- REQ-2: When the writer session's active reservation holds the shared path live (status held and its lease not ended), the tool preflight guard shall allow that write. · failure: none — the allow branch of REQ-1.
- REQ-3: When a Bash git add or git commit command would take a changed shared_files path, the tool preflight guard shall refuse it with the same card line-lease message unless the command text wraps a card line-lease invocation whose --path names that path. · failure: none — this requirement is itself the refusal path.
- REQ-4: When the judged path does not overlap any shared_files entry, the guard shall not read the ledger for that judgment. · failure: none — latency guard, no observable refusal either way.
- REQ-5: When the profile, the ledger or the project id cannot be read at judgment time, the guard shall allow the write without a refusal. · failure: none — a project that holds no leases must not block ordinary work; the degraded mode is the requirement.
- REQ-6: When a trailer check on a spec/ branch reports a missing_spec finding, it shall state the resolved SPEC id, the moai trailers --spec command, and that commits made before the branch rename need the trailer added by rewriting them. · failure: none — a text-only remedy on an existing finding; the finding's fail semantics do not change.

## Acceptance

- AC-1 (REQ-1): 공유 파일 대상 파일 도구 쓰기가 리스 명령을 이름 대며 거절된다 · verify: `cargo test --locked --offline --test hooks_shared_file_line_lease_cli`
- AC-2 (REQ-2, REQ-3): 리스가 살아있거나 래퍼로 실행된 쓰기·커밋은 허용되고, 리스 없는 커밋은 같은 안내로 거절된다 · verify: `cargo test --locked --offline --test hooks_shared_file_line_lease_cli`
- AC-3 (REQ-6): spec/ 브랜치의 missing_spec finding이 SPEC id와 해결 명령을 이름 대며, fails 의미는 그대로다 · verify: `cargo test --locked --offline --lib trailers`
- AC-4 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5, REQ-6): 카드 기준의 전체 게이트가 통과한다 · verify: `moai check affected --card 3eea44ed51c4fe226e193c45b047c79e0f76d3a6..HEAD`

## Scope

- write: `src/hook_engine.rs`
- write: `src/hook_guards.rs`
- write: `src/hooks.rs`
- write: `src/trailers.rs`
- write: `tests/hooks_shared_file_line_lease_cli.rs`
- write: `.moai/specs/SPEC-20261202-shared-file-line-lease-guard/`
- read-only: `.moai/project.yaml`
- read-only: `tests/areas.toml`
- read-only: `tools/repo_scans.json`
- forbidden: `tests/fixtures/help/*.txt` (도움말 골든 파일은 이 SPEC이 바꾸지 않는다)
- forbidden: `docs/` (문서 불일치 없음이 확인된 뒤 편집 금지)

## Plan

1. RED — tests/hooks_shared_file_line_lease_cli.rs: hook-dispatch tool-preflight를 실제 바이너리로 돌리는 엔드투엔드 시험(패턴 tests/spec_branch_name_first.rs, TempHome+ledger::register 월드, tests/card/card_line_lease_cli.rs의 리스 헬퍼 복사 — 별도 크레이트). 케이스: 공유 경로 Write 거절(메시지에 card line-lease), 배경 리스(held) 하의 같은 쓰기 허용, git add/commit 거절, `moai card line-lease … -- git commit` 래퍼 허용, 비공유 경로 허용, 세션 예약이 경로를 덮는 픽스처 허용.
2. 파일 도구 규칙 GREEN — src/hook_guards.rs에 shared_file_guard 파일 도구 분기(대상 경로 → work_tree_top으로 저장소 상대화 → take_scope::shared_overlap → 겹침 때만 장부 읽기: ledger::open_read_only + reservation::current_all + holder 일치(stdin session_id와 env CLAUDE_CODE_SESSION_ID 양쪽) + status held && !lease_ended + workflow::covering_pattern), src/hook_engine.rs 슬롯(tool_preflight_deny의 reports_commit_guard 블록 뒤, Verdict::Deny 동적 메시지, fixed_reason 미설정), capabilities 문장 갱신.
3. Bash 규칙 GREEN — src/hook_guards.rs에 협소 래퍼 감지기(moai + card + line-lease를 첫 리터럴 -- 앞에서 찾고 --path 값을 꺼냄; 읽을 수 없는 형태는 not_guarded 문장으로 문서화) + git add/commit 대상 경로 판정(reports_commit_guard의 읽기 전용 git 질의 선례), 같은 슬롯에서 분기.
4. 이름 변경 교훈 — src/trailers.rs: check_rules에서 specs_dir을 judge_covered→findings로 전달, missing_spec detail이 spec_branch::resolve(branch, Some(dir.join(".moai/specs")))로 SPEC id를 찾아 remedy 문장(id, moai trailers --spec <id>, 이름 변경 전 커밋은 amend·rebase로 재작성)을 붙임; fails 의미 불변. 단위 테스트를 src/trailers.rs #[cfg(test)]에 추가.
5. 변이·포맷·영수증 — cargo fmt --all; 가드 시험마다 뮤턴트 한 번 심고 복원(커밋 뒤에 심음), guard-mutant 줄 작성; git diff --cached --check; moai check affected --card bare(세션 id unset) → READY.

## Risks

- 훅 지연: 장부 읽기와 git 질의는 겹침 판정 뒤에만 일어나고(REQ-4), moai hook-latency로 전후를 잰다. 여러 판독 루프에서 겹침 허용 경로가 장부를 두 번 이상 읽을 수 있다.
- 세션 id 이름공간: 장부 holder는 CLAUDE_CODE_SESSION_ID에서 오고, 훅은 stdin session_id와 env 양쪽을 맞춰 본다. 어느 쪽도 없으면 REQ-5의 반대인 "거절+안내"로 간다(결정 D-5).
- 래퍼 감지 한계: 따옴표·확장 형태 중 읽을 수 없는 것은 not_guarded로 문서화하고, 래퍼 허용은 --path가 이름 대는 경로로 한정된다(다른 공유 경로를 만지는 내부 명령은 여전히 거절).
- 오탐: 내용이 공유 파일 이름을 말하기만 하면 읽지 않는다; src/profile.rs.bak는 src/profile.rs와 겹치지 않는다(세그먼트 규칙).
- tier 2: src/hook* floor로 전체 감사 + guard-mutant 줄이 REQUIRED다.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 훅 지점은 호스트 PreToolUse tool-preflight(tool_preflight_deny)로 골랐다 | 리더 지시 "기존 가드를 읽고 골라라" + 조사: commit-msg 트레일러 검사는 메시지 파일만 보고(trailers.rs:839-864), submit outside-scope은 보고 전용이며 리스를 쓴 편집도 제출 때는 스코프 밖(submit.rs:16-17, 177-181) — 둘 다 기각 사유 | 후속 카드가 다른 지점을 더할 수 있다 |
| D-2 | 파일 도구의 공유 파일 쓰기는 리스가 살아있을 때만 허용하고, 영구 리스 형태는 만들지 않는다 | line-lease는 호출 안에서만 살아 있어 도구 호출 시점엔 리스가 원래 없다(card/work.rs:792-832); 열린 질문 1의 기본 선택 (a) — 제품 변경(b)은 후속 | 후속 카드가 hold/persistent 리스를 더한다 |
| D-3 | live-lease 판정은 status held && !lease_ended로 한다 | blocks_new_claims는 held_for_review·expired_candidate도 포함해 죽은 레인의 잔여물이 쓰기를 열어 준다 | 판정 함수 교체 |
| D-4 | 새 테스트 파일 이름은 tests/hooks_shared_file_line_lease_cli.rs로 짓고 areas.toml 편집을 피한다 | test_area_layout이 첫 단어를 areas.toml에서 요구하는데 shared는 없고 hooks는 있다; areas.toml은 공유 파일이라 리스가 필요해 이 카드의 취지와 어긋난다 | 이름을 바꾸려면 areas.toml을 line-lease로 편집 |
| D-5 | 세션 id를 확인할 수 없으면(디스펜서의 stdin에도 env에도 없으면) 거절+안내로 간다 | 리스를 확인 못 하면 허용은 근거 없는 허용; 안내 메시지로 즉시 복구 가능 | REQ-5의 degraded 모드는 읽기 실패에만 적용 |
| D-6 | src/ops/trailer_check.rs는 변경 없음 — 스코프에는 원래 예약분이 남지만 쓰지 않는다 | clap 얇은 포장(clap wrapper)이라 detail이 JSON으로 그대로 흐른다(ops/trailer_check.rs:47-68) | 필요해지면 그때 쓴다 |

## Interview

- Q1: 이 카드는 어떻게 나왔나요? → A: 같은 실수가 두 번 반복돼서(2026-12-02의 공유 파일 무리수정) 원인을 막는 카드로 리더가 배차했어요(사용자 반복 문제 규칙).
- Q2: 어디서 막기로 했나요? → A: 훅 쓰기 가드(쓰기·커밋 때) — 커밋-msg 검사와 submit 보고는 이유를 들어 기각했어요(Decisions D-1).
- Q3: 영구 리스(파일 도구가 쓸 수 있게)도 만들까요? → A: 기본은 안 만들어요(D-2 (a)) — 만들면 제품 변경이라 후속 카드가 필요해요. 승인 때 바꾸실 수 있어요.
- Q4: 이 문서의 승인은 어디까지인가요? → A: 아직 없음(draft) — 승인은 사용자의 선택이며 그때 frontmatter에 approval(by, at, basis, digest)을 적어요.
