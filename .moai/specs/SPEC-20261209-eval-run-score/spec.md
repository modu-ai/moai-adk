---
id: SPEC-20261209-eval-run-score
title: "Evals를 다시 돌게: moai eval run/score와 지침 변경의 전후 점수"
status: approved
revision: 1
created: 2026-12-09
approval: {by: leader, at: 2026-12-09, basis: "USER-DECISION 노트 13824 + 결정 로그 139행: 사용자 위임 결정 131로 리더가 추천값(D-1~D-6)대로 승인, head 99c9fe7f0102dbf24188b5ad6990ef7299444b67", digest: "sha256:3bc20b24f27c17874ef6f9cce8b182d1fbad567066c98d5d3a9289aaaab7ba4e"}
---

# Evals를 다시 돌게: moai eval run/score와 지침 변경의 전후 점수

## Interview

- Q1: 무엇을 만드나요? → A: 2026-11-24의 Python 도구 제거로 손채점으로 돌아간 두 평가 세트(`.moai/evals/audit`, `.moai/evals/style`)를 Rust `moai eval run|score <set>`으로 다시 돌게 하고, 지침 변경 head의 READY 전후 점수 관찰 규칙(observe-first)을 README로 정해요.
- Q2: 근거는 어디에 있나요? → A: 이 워크트리에서 2026-12-09에 직접 읽은 것 — `.moai/evals/audit/README.md`, `.moai/evals/style/README.md`, 제거된 도구의 설계 `.moai/specs/SPEC-20261119-audit-eval/spec.md`, 이웃 판정기 `src/ops/improve_eval.rs`, 등록 규칙 `build.rs`·`src/ops/mod.rs`, 시험 관례 `tests/areas.toml`·`tests/home_style_ownership_cli.rs`·`tests/fixtures/help/`.
- Q3: 열린 결정은요? → A: 없어요. D-1~D-6은 moai-plan 제안 기본값이고, 사용자 위임 결정 131로 리더가 rev 1을 추천값대로 승인했어요(USER-DECISION 노트 13824, 결정 로그 139행, approval_digest `sha256:3bc20b24…b7ba4e`).
- Q4: 사용자에게 남은 질문은요? → A: 없어요. AC-11(첫 실제 모델 실행에서의 전후 점수 관찰)만 not_run으로 남아 첫 실행에서 채워요.
- Q5: 지침 파일은 왜 안 바꾸나요? → A: 관찰 규칙의 자리는 이 SPEC과 두 README로 충분하고(Non-goals), 지침 본문에 넣는 일은 별도 카드가 범위를 정해요. 거절 스위치(D-5)는 별도 기록 결정까지 꺼져 있어요.

## Intent

감사 에이전트와 출력 스타일 지침이 좋아졌는지 재는 도구가 2026-11-24의 Python 제거
(`tools/audit_eval.py`)로 사라져, 두 평가 세트는 손으로 채점되거나 아예 안 돌아가요
(audit README의 "score by hand", style README의 "No `moai` command … yet"). 이 SPEC은
제거된 도구의 규칙(`SPEC-20261119-audit-eval`)을 Rust `moai eval run|score <set>`으로
포트해 `audit`과 `style` 두 세트를 다시 돌게 하고, 스킬·에이전트 지침을 바꾸는 head가
전후 eval 점수를 READY 노트에 적는 관찰 규칙(observe-first)을 정해요. 도구는 답안 키를
출력에 쓰지 않아요.

## Docs

세트를 채점하는 사람: `moai eval run audit --out target/eval/audit`이 케이스·대조군마다
프롬프트 파일을 출력 폴더에 써요(모델 호출·네트워크 없음). 프롬프트를 에이전트에게 줘 돌린
뒤 `moai eval score audit --findings findings.json`이 held-out `recall_raw`·
`recall_verdict`, controls 과잉 지목률, 케이스별 서술 finding 수를 JSON으로 내요. 스타일
세트는 `moai eval run style` / `moai eval score style --findings …`으로 같아요. 지침을
바꾸는 head는 base와 head에서 같은 프롬프트를 돌려 두 findings 파일의 점수 두 줄을 READY에
적어요. 개념: 추적되는 평가 세트 `.moai/evals/`와 그 위의 dry-run 조립·오프라인 채점 명령
`moai eval`; `improve/evals` 상태 폴더의 기록 실행 판정기 `moai improve-eval`과는 다른
하위 시스템이에요(D-1).

## Non-goals

- 모델 호출·네트워크 없음: `run`은 프롬프트를 만들어 저장하는 dry-run이고, 실제 모델
  실행은 사람이 프롬프트를 에이전트에게 주는 오프라인 단계예요.
- `moai improve-eval`(`src/ops/improve_eval.rs`)의 변경·재사용 없음(읽기만); 세트 데이터
  (`.moai/evals/**`의 JSON)의 변경 없음 — README 문서만.
- 스킬·에이전트 지침 파일(`skills/moai/**`, `agents/**`)의 변경 없음: 기준 2의 관찰 규칙은
  이 SPEC과 두 README가 실어요. 지침 본문에 넣는 일은 별도 카드가 범위를 정해요.
- 새 사고·새 언어 쌍의 수집 자동화 없음: 정답 키는 사람이 쓰고, 세트 README의 추가 규칙은
  그대로예요.
- 거절 스위치(게이트) 구현 없음: READY에 전후 점수가 없거나 점수가 내려가는 것을 막는
  일은 D-5처럼 별도 기록 결정까지 꺼져 있어요.

## Requirements

- REQ-1: When `moai eval run <set>` runs with set `audit` or set `style`, the command shall write one prompt per case and per control of that set under the output folder — an audit prompt names the case id, the pull request, the exact `head` and `base` refs and the repository, a style prompt carries the `translationese` sentence or the control text — and start no network call and no model.
- REQ-2 (REQ-1): IF the output folder cannot be written, THEN the command shall refuse, naming the folder, before writing any prompt.
- REQ-3: `run` shall keep every answer key out of the prompts it writes: an audit case's `answer_key` sentence and a style case's `polished` sentence never appear in them.
- REQ-4: A record of a set shall carry the fields its kind needs — an audit case `id`, `pr`, `audit_comment`, `head`, `base`, `answer_key`; an audit control `id`, `pr`, `audit_comment`, `head`, `base`; a style case `id`, `language`, `translationese`, `polished`, `source`; a style control `id`, `language`, `text`, `why`.
- REQ-5 (REQ-4): IF a record misses a field its kind needs, THEN `run` and `score` shall refuse, naming the file and the record.
- REQ-6: The case ids of a set shall be unique across its files and free of `/`, `\`, `:` and a lone `.` or `..`, because an id names a prompt file and joins the `id:which` missing-ref entries.
- REQ-7 (REQ-6): IF two records of a set share an id — the audit tuning and held-out files sharing one included — THEN `run` and `score` shall refuse, naming the files and the shared id, before writing a prompt or a score.
- REQ-8: IF a case or control names a `head` or `base` ref the repository does not hold, THEN `run` and `score` shall name that record and which ref (`<id>:head` or `<id>:base`), skip it, and count it in the report as `missing_ref`, never silently.
- REQ-9: When `moai eval score <set> --findings <file>` runs, the command shall score the findings rows — a finding counts for its case when at least half of that case's answer-key distinctive tokens appear in it (the audit `answer_key`; the style `polished`; a token is an ASCII word of four or more characters minus the stopword list, or, in a Korean answer key, a run of two or more Hangul syllables matched as a substring) — and report the raw-finding recall and the final-verdict recall of the held-out cases (audit: `cases-heldout.json`; style: every case), the over-flagging rate on the controls (a control is over-flagged when its findings row is not empty), and the per-case descriptive-finding counts, where a case enters the verdict recall only when a describing finding and a `FAIL` verdict stand together and a describing finding under `PASS` enters the raw recall only.
- REQ-10 (REQ-9): IF the findings file is not a JSON list of `{case_id, findings, verdict}` rows with verdict `PASS` or `FAIL`, or names a case id the set does not hold, THEN the command shall refuse, naming the file and the id, having scored nothing.
- REQ-11: The README of each set shall name `moai eval run` and `moai eval score` as the way to build the prompts and to score a findings file, in place of the score-by-hand paragraph.
- REQ-12: The README lines shall carry the process rule: a head whose diff changes skill or agent instructions carries the before and after eval scores of both sets in its READY note, and the review names a drop between the two scores.
- REQ-13: The process rule shall stay observe-only: nothing refuses a READY note that lacks its scores, and the switch that would make a missing score line or a drop block the submission stays off until a recorded decision turns it on.

## Acceptance

- AC-1 (REQ-1): `run audit`와 `run style`이 케이스·대조군마다 프롬프트 파일(`<id>.md`)을 출력 폴더에 쓰고, 결과에 쓴 수가 나와요 · verify: `cargo test --test eval_cli`
- AC-2 (REQ-2): 출력 폴더를 못 쓰면 프롬프트를 하나도 쓰기 전에 폴더 이름을 대고 거부해요 · verify: `cargo test --test eval_cli`
- AC-3 (REQ-3): 어느 프롬프트에도 `answer_key`·`polished` 문장이 들어가지 않아요 · verify: `cargo test --test eval_cli`
- AC-4 (REQ-4, REQ-5): 필드가 모자란 기록은 파일과 기록을 이름 대고 거부돼요 · verify: `cargo test --test eval_cli`
- AC-5 (REQ-6, REQ-7): 같은 id가 두 케이스 파일에(또는 한 파일 안에) 있으면 `run`과 `score`가 파일과 id를 대고 거부해요 · verify: `cargo test --test eval_cli`
- AC-6 (REQ-8): 저장소가 안 가진 ref는 `<id>:head`·`<id>:base`로 이름 나오고, 그 케이스는 프롬프트와 점수 양쪽에서 건너뛰어 `missing_ref`로 세어요 · verify: `cargo test --test eval_cli`
- AC-7 (REQ-9, REQ-10): `score audit`이 held-out `recall_raw`·`recall_verdict`, controls 과잉 지목률, 케이스별 서술 finding 수를 내고, JSON 목록이 아닌 findings 파일이나 모르는 case_id는 점수 없이 거부해요 · verify: `cargo test --test eval_cli`
- AC-8 (REQ-9): 서술 finding과 `FAIL`이 함께 있을 때만 verdict recall에 들어가고(속 빈 FAIL은 어느 쪽에도 없음), 서술 finding 아래 `PASS`면 raw recall에만 들어가요 · verify: `cargo test --bin moai ops::eval::tests`
- AC-9 (REQ-9): `score style`이 한국어 `polished` 문장의 구별 토큰으로 케이스별 서술 수와 controls 과잉 지목률을 내요 · verify: `cargo test --test eval_cli`
- AC-10 (REQ-11, REQ-12, REQ-13): 두 README가 `moai eval run`·`moai eval score` 방법과 READY 전후 점수 관찰 규칙(관찰만, 거절 스위치는 별도 결정)을 말해요 · verify: `cargo test --test eval_cli`
- AC-11 (REQ-12): 실제 지침 변경 head의 READY 노트가 전후 점수 줄 두 개를 갖고 리뷰가 내려간 점수를 짚어요 — 첫 실제 모델 실행까지 not_run · verify: `moai eval score audit --findings <before.json>` 다음 `moai eval score audit --findings <after.json>`, 두 점수 줄이 READY 노트에 인용되는지 읽음

## Scope

- write: `src/ops/eval.rs`(새 명령 모듈), `src/help.rs`(GROUPS 한 줄·EXAMPLES 한 행 — 공유 파일, line-lease), `tests/fixtures/help/all.txt`·`all-dumb.txt`·`all-60.txt`·`all-80.txt`(help --all 골든), `tests/eval_cli.rs`(새), `tests/areas.toml`(repo 영역에 `eval` 한 단어 — 공유 파일, line-lease), `.moai/evals/audit/README.md`, `.moai/evals/style/README.md`, `.moai/specs/SPEC-20261209-eval-run-score/**`
- read-only: `.moai/evals/audit/*.json`·`.moai/evals/style/*.json`(세트 데이터), `src/ops/mod.rs`·`build.rs`(등록 규칙), `src/ops/improve_eval.rs`(이웃 판정기), `src/state_root.rs`, `src/contract.rs`, `tests/common/**`, `tests/improve_eval_cli.rs`, `tests/home_style_ownership_cli.rs`, `skills/moai/references/audit.md`, `skills/moai/workflows/agent.md`(기준 2가 이름 대는 READY·리뷰 단계)
- forbidden: `.moai/evals/**`의 케이스·정답 키·컨트롤 JSON(데이터는 안 바꿈), 네트워크·모델 호출을 만드는 코드, `src/ops/improve_eval.rs`(읽기만), Python 도구·스크립트(`tools/audit_eval.py` 부활 금지), 실제 HOME·원장 쓰기, `skills/moai/**`·`agents/**`(지침 파일)

## Plan

1. SPEC 초안(이 문서)을 쓰고 `moai spec check SPEC-20261209-eval-run-score` 오류 0을 읽고 커밋해 승인 digest를 리더에게 보고해요(코드는 승인 뒤에).
2. 예약 범위를 넓혀요: 일반 경로는 `moai card scope <card> --generation <g> --by <name> --reason <why> --scope <path>`(`src/ops/eval.rs`, `tests/eval_cli.rs`, `tests/fixtures/help/`, 두 README), 공유 파일은 `moai card line-lease`(`src/help.rs`, `tests/areas.toml`) — 커밋 뒤 바로 돌려요.
3. 시험 먼저: `tests/eval_cli.rs`를 만들어 등록 껍질 시험(서브커맨드 `run|score`, set `audit|style`, 거부 꼬락서늘 `eval refused:` + envelope `invalid_input`)을 RED로 읽고, `tests/areas.toml` repo 영역에 `eval` 단어를 같은 변경에서 더해요; `src/ops/eval.rs` 껍질(`Args` = 서브커맨드·`--project`·`--out`·`--findings`, `OPERATION: "eval"`, 스텁 거부)으로 GREEN — build.rs가 `src/ops/<word>.rs`를 자동 등록해요.
4. 세트 읽기·검사 시험(REQ-4~7) RED → `state_root::path(root, "evals/<set>")`로 감사(`cases-tuning.json`·`cases-heldout.json`·`controls.json`)·스타일(`cases.json`·`controls.json`) 리더와 필드·id 규칙 GREEN.
5. `run` 프롬프트 시험(REQ-1, REQ-3) RED → 프롬프트 조립·기록(`<id>.md`, 생성 순서는 파일 순서) GREEN.
6. `run` 출력 폴더 거부 시험(REQ-2) RED → 폴더 생성·쓰기 가능 확인을 첫 프롬프트 기록 전에 GREEN.
7. missing_ref 시험(REQ-8) RED — `common::git` 픽스처 저장소(실제 커밋 sha 하나, 없는 sha 하나) → `git cat-file -e <sha>^{commit}`(`GIT_NO_LAZY_FETCH=1`)으로 `<id>:which`를 이름 대고 건너뛰는 GREEN.
8. `score` 거부 시험(REQ-10) RED → findings 읽기 GREEN.
9. 토큰 규칙·재구성 단위 시험(REQ-9, AC-8) RED — `src/ops/eval.rs`의 `mod tests`(ASCII 토큰·stopwords, 한국어 토큰, 0.5 임계값, 속 빈 FAIL·서술 PASS) → GREEN.
10. `score style` 보고서 시험(REQ-9, AC-9) RED → 보고서 조립(케이스별 수·recall·과잉 지목·missing_ref) GREEN.
11. 등록 마무리: `src/help.rs` GROUPS `Checks`(검사) 그룹에 `("eval", false)` 한 줄 + EXAMPLES 한 행; `MOAI_HELP_GOLDEN_WRITE=1 cargo test --test help_layout`으로 골든 4개를 재작성하고 diff를 줄마다 읽어요; `help_table_names_every_command_once`·`every_example_parses` GREEN.
12. README 두 개(REQ-11~13): score-by-hand 단락을 명령 방법으로 바꾸고 READY 전후 점수 관찰 규칙(관찰만) 한 단락을 더해요(style README는 `cases.json`·`controls.json` 이름을 유지 — `tests/home_style_ownership_cli.rs`가 읽어요); eval_cli의 README 시험 GREEN.
13. `cargo fmt --all` → `cargo clippy --offline --locked --all-targets -- -D warnings` → `moai check affected --card <base>..<head>`(bare, READY 영수증).

## Risks

- 한국어 토큰 규칙(D-3)이 임의일 수 있어요: 2음절·substring 규칙은 조사를 못 떼니 서술 수가 보수적으로 낮게 나와요 — 점수는 비교용이지 진실이 아니고, README에 한계를 적어요.
- help 골든 재작성이 `eval` 외의 줄도 바꿨을 수 있어요: diff를 줄마다 읽어 `eval` 행만 있는지 확인해요.
- `src/help.rs`·`tests/areas.toml`은 공유 파일이에요: line-lease로 한 줄씩 짧게 쓰고 커밋 뒤 바로 돌려요; 겹치는 열린 카드가 있으면 리더의 shared-file 규칙을 따라요.
- missing_ref 판정이 픽스처 저장소에만 검증될 수 있어요: 제품 저장소의 실제 케이스 ref 유무는 첫 실제 `run`에서 관찰돼요(AC-11과 함께 not_run).
- style README를 고치면 `tests/home_style_ownership_cli.rs`(AC-11)가 읽어요: `cases.json`·`controls.json` 이름과 파일 목록 단락을 유지해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 새 동사 `eval`(모듈 `src/ops/eval.rs`, envelope operation `eval`); `improve-eval`과 코드 재사용 없음 — 공유는 `state_root::rel`·serde_json뿐 | 리더 지시(다른 하위 시스템: `improve/evals` 상태 폴더의 기록 실행 판정기 vs 추적되는 `.moai/evals/` 채점기); build.rs 자동 등록 규칙 | 동사·모듈 이름 바꾸기는 새 ops 파일과 help 행 편집으로 |
| D-2 | help 그룹 `Checks`(검사)에 `("eval", false)`(root help 미표시) | 채점 도구는 검사 그룹의 측정 명령들과 같은 자리; 이웃 `improve-eval`은 진단 그룹에 남음 | `src/help.rs` 한 줄 이동 + 골든 재작성 |
| D-3 | 구별 토큰: ASCII `[a-z0-9_]{4,}` − stopwords(`SPEC-20261119` D-2 포트) + 한국어 정답 키의 2음절 이상 Hangul 연속(substring 일치); 임계값 0.5 유지 | ASCII 규칙만으로는 한국어 `polished` 키의 토큰이 0개라 style 채점이 안 나와요; moai-plan 제안 — SPEC 승인으로 확정 | 토큰 함수 교체 커밋 |
| D-4 | `run --out <dir>` 필수 인자(제거된 Python 도구와 같은 인터페이스); 기본 폴더 없음 | 호출자가 쓰는 폴더를 이름 대게(보통 `<worktree>/target/eval/<set>`); `target/`은 이미 무시됨 | `--out`에 기본값을 주는 커밋 |
| D-5 | 관찰 먼저(observe-first): READY 전후 점수 규칙은 아무것도 거절하지 않아요; 거절 스위치는 별도 기록 결정까지 꺼져 있고, 그때까지의 would-block 수와 오탐을 Result에 적어요 | 카드 기준 2("SPEC이 정한 관찰 또는 거절")의 리더 기본 제안; 게이트가 생기면 `card submit`의 빠른 관문으로 | 기록 결정 하나로 스위치 켜기 |
| D-6 | `score`에 `--part` 플래그 없음: 집계 recall은 held-out(style은 전체 케이스), 튜닝 케이스는 케이스별 수로만 나와요 | 리더 요구가 held-out recall·케이스별 수만 이름 대고, README의 과적합 중단 규칙은 케이스별 수로도 읽혀요 | 플래그 추가 커밋 |

## Result

- AC-1: met — `run audit`·`run style`이 케이스·대조군마다 프롬프트 파일(`<id>.md`)을 출력 폴더에 쓰고, 결과 envelope `{written, files, missing_ref, writes:true}`가 쓴 수를 냈어요 — `tests/eval_cli.rs`의 `run_writes_a_prompt_file_per_case_and_control`.
- AC-2: met — 쓸 수 없는 출력 폴더는 프롬프트를 하나도 쓰기 전에 폴더 이름을 대고 거부해요(`prepare_out` 탐사가 첫 기록보다 앞) — `an_unwritable_output_folder_refuses_naming_it_before_any_prompt`.
- AC-3: met — 어떤 프롬프트 파일에도 `answer_key`·`polished` 문장이 들어가지 않아요(프롬프트 빌더가 그 필드를 아예 안 읽음) — `no_answer_key_or_polished_sentence_reaches_a_prompt_file`.
- AC-4: met — kind가 필요로 하는 필드가 모자란 기록은 파일·기록·필드를 이름 대고 거부해요. `run`·`score` 양 동사, audit·style 양 kind 다.
- AC-5: met — 세트 파일 사이(또는 한 파일 안)의 같은 id는 파일과 id를 대고 거부하고, id는 `/`·`\`·`:`와 홀로 선 `.`·`..`이 없어요.
- AC-6: met — 저장소가 안 가진 head/base는 `<id>:which`로 이름 나오고 run·score 양쪽에서 그 케이스를 건너뛰어 `missing_ref`로 세어요 — `git cat-file -e <ref>^{commit}`(`GIT_NO_LAZY_FETCH=1`).
- AC-7: met — `score`가 held-out `recall_raw`·`recall_verdict`, controls 과잉 지목률, 케이스별 서술 finding 수를 내고, 형태가 틀린 findings 파일이나 모르는 case_id는 점수 없이 파일과 id를 대고 거부해요.
- AC-8: met — `src/ops/eval.rs` `mod tests` 단위 시험 4개: 속 빈 FAIL은 어느 recall에도 들어가지 않고, 서술 finding 아래 PASS는 raw recall에만; 토큰 규칙은 ASCII `[a-z0-9_]{4,}` − stopwords(제거된 `tools/audit_eval.py`(git 6a1934954f)의 26단어 목록 포트)와 한국어 정답 키의 2음절 이상 Hangul 연속 substring, 임계값 상수 0.5.
- AC-9: met — style 세트가 한국어 토큰 규칙으로 채점돼요 — `tests/eval_cli.rs`의 style score 시험.
- AC-10: met — 두 README가 `moai eval run`·`moai eval score` 방법과 READY 전후 점수 관찰 규칙(양 세트, 관찰만)을 말해요 — README 시험 3개가 고정하고, `tests/home_style_ownership_cli.rs`(13 passed)가 style README의 기존 제약을 유지해요.
- AC-11: not_run — 첫 실제 모델 실행이 아직 없어요(D-5 observe-first: 관찰 규칙은 심어졌고, would-block 수·오탐은 첫 실행부터 셈). 첫 실제 지침 변경 head가 점수 줄 두 개를 READY에 실고 리뷰가 내려간 점수를 짚는 일이 남아요.
- 슬라이스: A 껍질·등록 40273f92644c013d1177e7de047416bb4661cae2 → B 세트 읽기·검사 039045c9f507072c715988c4b33c4cb4f010a2d1 → C run 프롬프트·missing_ref 19a1ce2564e3c8730ce0d0534db7a74900faae04 → D 채점기 5d663a76d581dab4b19ec592c9a569fb28e5dee1 → E README 3040c2b7b24332f8fca81cbf986ab222dc6b762a. 조각마다 RED 먼저: 새 시험이 구현 전 그 조각의 자기 base에서 단언으로 실패했어요.
- 검증(이 워크트리 최종 상태에서 실행): `cargo test --locked --offline --test eval_cli` 25 passed · `cargo test --locked --offline --bin moai ops::eval::tests` 4 passed · `cargo test --locked --offline --test home_style_ownership_cli` 13 passed · `cargo test --locked --offline --bin moai -- every_argument_is_described every_one_line_about_follows_the_rule help_table_names_every_command_once every_example_parses` 4 passed · `cargo fmt --all --check` clean.
- 승인 시점 `moai spec check`: 오류 0, 경고 1(size_requirements — REQ 13개를 일부러 안 나눴어요).
- 무거운 모델 호출은 기본 카드 검사에 없어요(리더 요구): run·score는 프롬프트 조립과 오프라인 채점까지고, 첫 실제 실행의 전후 점수 관찰은 앞으로의 지침 변경 head에 남아요(AC-11).
