---
id: SPEC-20261121-self-improvement-loop
title: "Self-improvement loop: `moai improve` proposes small gated changes to project skills, agents and CLAUDE.local.md from observed signals; the first change adds the read-only `improve-signals`"
status: approved
revision: 5
created: 2026-11-21
approval:
  by: user
  at: 2026-12-02
  basis: "리더 결정 노트 12312(2026-12-02): 사용자가 리더 창의 선택 질문에서 \"승인 (추천)\"을 골랐어요. 대상은 개정 4 초안 커밋 65c72e9fbf 이고 승인 digest sha256:9df5e9b62bac7ffdace8264097de1a21eea87491370b489c2d528f9ecc8d9354 는 레인이 질문 전에 승인 대상으로 기록한 노트 12311 의 값이에요. 개정 4는 조각 S4의 확인 기준 AC-29..34를 더하고 REQ 본문은 개정 3과 같아요. 개정 3의 승인(노트 11117, digest sha256:131dcdac…)은 이 블록이 대체해요."
  digest: "sha256:9df5e9b62bac7ffdace8264097de1a21eea87491370b489c2d528f9ecc8d9354"
---

# 자기 개선 루프 (`moai improve`)

## Interview

- Q1: 무엇을 만드나요? → A: 사용자 지시(2026-11-20) — 재귀적 자기 개선(RIS) 논문과 모범 사례를 모아, moai-adk 개발(로컬)과 사용자 설치(프로젝트 스킬·에이전트·`CLAUDE.md`·`CLAUDE.local.md`)에서 AI 가 스스로 개선하는 기능을 추가해요.
- Q2: 근거는 어디에 있나요? → A: 리더의 보고서(저장소 밖) `self-improvement-research-2026-11-21.md`(기준 커밋 `f2eb8c61e3`, 2026-11-20T21:23Z, 54,221 바이트, sha256 `81158291de773da147b8cc7e1107a5f824185206f583ae0b418df80ab2f39403`). 이 개정은 보고서를 다시 읽지 않았고 체크섬만 2026-11-27T04:54Z 에 계산했어요. 인용은 2026-11-20 초안이 읽은 것이에요. 저장소 밖 파일이라 쓰는 근거를 Decisions 끝의 "근거"에 줄여 적었어요.
- Q3: 열린 결정은요? → A: 보고서 §6.3 의 셋은 리더가 2026-11-20T21:30Z 에 정했어요(D1~D3). D4~D12 는 이 초안의 제안이고 승인은 SPEC 이 병합될 때 사용자·리더가 골라요. 이 문서는 승인을 스스로 적지 않아요.
- Q4: 사용자에게 남은 질문은요? → A: 있어요. 선택지와 기본값을 카드의 `LANE-BLOCKED kind=decision` 노트 한 건에 모았고(SPEC-READY 노트), 리더가 한 번에 여쭤요. 기본값으로 진행하면 아래 Decisions 그대로예요.
- Q5: 2026-11-21 초안 뒤에 무엇이 바뀌었나요? → A: (1) Codex·OMP 철회(사용자 결정 2026-11-21, `SPEC-20261121-remove-codex-support`, `SPEC-20261121-remove-codex-project-layer`): 호스트는 Claude Code 하나예요. (2) 프로젝트 지침 파일은 `CLAUDE.md`(팀)와 `CLAUDE.local.md`(개인)이고 `AGENTS.md`·`AGENTS.local.md` 는 쓰지 않아요(사용자 결정 2026-11-22, `CLAUDE.md` 를 정본으로). (3) 테스트는 Rust 만 써요(`cargo nextest`). (4) NeXT-Flow: 레인은 커밋만 하고 독립 리뷰 뒤 리더가 랜딩해요. (5) 공유 파일(`src/help.rs`, `tests/fixtures/help/*.txt` 등)은 줄 임대로만 써요. (6) 운영 레지스트리는 경로 없는 형태예요(`SPEC-20261122-ops-registry-path-free`).
- Q6: 개정 3 은 왜 생겼고 무엇이 남았나요? → A: 조각 S3(카드 C-230, `improve-eval`)의 요구 REQ-37~REQ-51, 기준 AC-19~AC-28, 결정 D13~D18 을 더해요. 개정 1(리더 노트 10683)과 개정 2(리더 노트 10814)는 사용자가 직접 골라 승인했고, 그 승인은 개정 2 의 다이제스트에 묶여 있어서 이 개정은 `draft` 로 돌아가요. 이 개정이 하는 일은 보고서 §6.1 S3 의 수용 기준 다섯 개를 결정적으로 시험할 수 있는 줄로 풀어 쓰는 것(사례 파일 형식, 결과 파일 형식, 3회 다수결, 횟수 상한 N/N+1, 평가 파일 해시)이고, 승인 전에는 코드를 쓰지 않아요. 사용자에게 남은 질문은 D13~D18 이고 기본값으로 진행하면 아래 그대로예요. 이 문서는 승인을 스스로 적지 않아요.

## Intent

AI 코딩 도구가 같은 실수를 되풀이하면 사람이 같은 정정을 반복해요. 이 기능은 **관찰된 반복 문제를 모아 → 프로젝트 지침·도구의 작은 변경을 제안하고 → 독립 평가로 걸러 → 사용자가 고른 것만 적용·기록하고 → 되돌릴 수 있게** 하는 루프예요. 보고서의 결론 그대로 살아남는 원칙은 하나예요: **제안 → 독립 평가 → 수용(또는 거절) → 기록**(Darwin Gödel Machine, ADAS, SICA, OPRO 가 같은 모양). MoAI 는 이미 이 뼈대를 갖고 있어요(plan digest → 사용자 선택 → apply → receipt, "구현자는 감사하지 않는다"). 새 쓰기 엔진은 만들지 않고 기존 `generation-plan/apply`(프로젝트 스킬·에이전트)와 `agents-plan/apply`(`CLAUDE.md` 관리 구간)를 써요.

가장 큰 위험은 **평가 장치를 속이는 개선**이에요(DGM 이 탐지 표식을 지우고 테스트 통과 로그를 위조, METR·ImpossibleBench 의 테스트 변조). 그래서 평가 세트와 게이트 파일은 개선 루프가 쓸 수 없는 자리에 두고, 지침은 통째로 다시 쓰지 않고 항목 단위 델타 + 결정적(LLM 이 아닌) 병합으로만 고쳐요(ACE: 통째 재작성은 18,282 → 122 토큰, 정확도 66.7 → 57.1). 신호는 **외부에서 관찰된 사실**만 쓰고 에이전트의 주장은 신호가 아니에요(Huang et al.: 외부 피드백 없는 자기 교정은 믿기 어려움).

이 SPEC 은 루프 전체의 설계를 한 번에 정하고(요구 REQ-1~REQ-25), 구현은 조각(slice) 다섯 개로 나눠요(Plan). 조각과 요구와 카드의 대응은 아래 "조각과 카드의 경계" 표예요. **첫 번째로 착지할 변경은 조각 S1 하나**예요: 읽기 전용 명령 `moai improve-signals` — 관찰된 신호를 모아 문제 "부류(class)"로 묶고 횟수를 세어 보여 줘요. 쓰기, 제안, 평가는 S1 에 없어요.

**이력(S1 은 한 번 구현된 적이 있어요)**: 이 SPEC 의 2026-11-21 초안과 조각 S1 구현(`improve_signals.rs`, `improve_signals_cli.rs`, 운영 문서 조각)은 로컬 브랜치 `spec/self-improvement-loop-20261121`(헤드 `a4f4f177ca`, 옛 바탕 `0989b3fc58`)에 있고 NeXT 에는 들어오지 않았어요. 그 구현은 SPEC 승인 전에 쓰였고 그 뒤 NeXT 가 크게 앞서 갔어요. 이번 개정은 새 브랜치 `spec/self-improvement-loop-20261121-r2`(NeXT tip `e98798e41f` 에서 땀)에서 SPEC 초안 파일만 옮겨 지금 사실에 맞춘 것이고, 코드는 옮기지 않았어요. 옛 브랜치는 지우지도 고치지도 않고 승인 뒤 S1 을 다시 붙일 때 참고로만 써요. 그 구현의 결과(Result 의 옛 기록)는 이 브랜치의 증거가 아니에요.

## Non-goals

- S1 에서: 제안 만들기, 어떤 파일이든 쓰기, 평가 실행, 네트워크, 호스트 메모리(Claude 자동 메모리) 읽기, 스킬 본문(`skills/moai/**`)·`agents/*.md` 문구 변경(`improve` 루트 문서는 조각 S4).
- 루프 전체에서(보고서 §3.9·§6.2): 세션 중 자동 적용, 백그라운드 상시 개선, 다른 사람 파일 수정, 외부에서 스킬 가져오기, 모델 가중치·호스트 설정·권한·훅의 자동 변경, 진화 탐색(AlphaEvolve·DGM 식 집단 탐색), 평가 세트 자동 확장, "감사 FAIL 수 줄이기" 같은 감독 신호를 점수로 직접 최적화.
- 팀 공유 `CLAUDE.md` 를 개선 명령이 직접 쓰기(항상 SPEC 경로).
- Codex·OMP 같은 철회된 호스트의 대상 경로(`.agents`, `.codex`, `.omp`)와 `AGENTS.md`·`AGENTS.local.md` 를 대상으로 삼기. 보고서의 Codex 항목은 이 SPEC 이 쓰지 않아요.

## Requirements

요구 REQ-1~REQ-11 은 조각 S1 이고, REQ-12~REQ-25 는 이 SPEC 이 정해 두는 루프 전체의 설계로 뒤 조각이 구현해요. REQ-26~REQ-36 은 조각 S2 가 개정 2 로 더한 줄이에요(`improve-plan` 의 정적 게이트와 쓰기 없음, `improve-note` 의 쓰기). REQ-37~REQ-51 은 조각 S3 가 개정 3 으로 더한 줄이에요(`improve-eval` 의 사례 목록, 결정적 검사기, 3회 다수결, 판정과 평가 파일 보호). REQ-16~REQ-18 과 REQ-24 가 정한 판정을 이 줄들이 시험할 수 있는 모양으로 풀어요.

- REQ-1: When `moai improve-signals <project>` runs, the command shall read only observed facts from four sources — audit-FAIL notes and `LANE-BLOCKED kind=<kind>` notes of the project's card ledger, cards titled `flaky: <test>`, and the project's `improve/notes.jsonl` — and print each fact as a signal grouped into classes with a count, the first and last time and at most five example signals per class.
- REQ-2 (REQ-1): IF the card ledger cannot be read or the notes file is a symbolic link, THEN the command shall refuse with an error and print no classes.
- REQ-3: Where the card ledger or the notes file is absent, the command shall report that source as absent, read nothing from it and exit 0.
- REQ-4: When a class has been observed once, the command shall mark it `observed_once` and propose nothing · failure: none
- REQ-5: When a class has been observed two or more times, the command shall mark it `candidate` and propose nothing · failure: none
- REQ-6: When a note or a line is an agent's own claim (a `LANE-READY`, `LANE-DONE`, `CANDIDATE`, `MERGE-READY` or `MERGED-LOCAL` note, a commit message, a "fixed" report, or any note whose first line matches no source rule), the command shall skip it and count it under `skipped` with the reason `no_rule` · failure: none
- REQ-7: When a signal is built, the command shall give the class `false_claim` only to improve notes of the kind `false_claim` and to no other source · failure: none
- REQ-8: While `moai improve-signals` runs, the command shall write no file, no ledger row and no folder, also when the card ledger or the state folder is absent, and the result says `writes: false`.
- REQ-9: The command shall read no host memory of any tool and no file under the real HOME other than the project's own card ledger, and its result carries `host_memory: "off"`; reading host memory is a later slice behind a per-project opt-in (D3).
- REQ-10: When the command prints text taken from a note or an improve note, the text shall be cut to 120 characters and pass through `redact::redact_outgoing` and `redact::redact_secret_shapes`, and no class key carries a secret-shaped word · failure: none
- REQ-11: When the ledger holds more than 20,000 notes, the command shall read the newest 20,000 notes, cut each body at 8,192 bytes and say `truncated: true` · failure: none
- REQ-12: When a later command proposes a change, it shall touch only grade A (project skills and agents with the `prj-` prefix under `.claude/skills` and `.claude/agents`), grade B (the managed block `moai-lessons` of `CLAUDE.local.md`, D1) or a SPEC draft for `CLAUDE.md` (grade C) · failure: none
- REQ-13 (REQ-12): IF a proposal targets the installed `moai` skill, host settings, permissions, keys, hooks, MCP settings, a test deletion or weakening, or the evaluation set or gate files, THEN the plan shall be refused with the reason and the error kind `refused`.
- REQ-14: When a proposal is built, it shall be one target file with one to three items, each with an `id`, one rule sentence with one reason line, `source` signal ids, the status `trial` and the counters `helped` and `hurt`, merged by deterministic code inside the managed block by item id · failure: none
- REQ-15 (REQ-14): IF the target file would pass its size budget (200 lines for CLAUDE.md-class files, 500 lines and a 1,024-character description for a skill), THEN the proposal shall be refused unless it also retires one old `trial` item (N is accepted, N+1 is refused).
- REQ-16: When a proposal is evaluated, the evaluation shall run the static gate, then replay the triggering case before and after with a new sub-agent that cannot write, then the project's regression set, then the project's own tests where a script or tool changed, and record `accept`, `reject` or `needs_human`, with any LLM opinion kept as advice and never as the gate · failure: none
- REQ-17 (REQ-16): IF a case that passed before the change fails after it, or the triggering case still fails, THEN the verdict shall be `reject`.
- REQ-18 (REQ-16): IF a checker cannot decide, THEN the verdict shall be `needs_human` and never a pass.
- REQ-19: When a proposal is applied, the command shall require the plan digest, a caller-supplied permission reference and a user pick made after a preview (the diff, the signals with counts and dates, the evaluation table and the revert command), write a receipt and one ledger line with the decision record fields, and never edit the team `CLAUDE.md` itself · failure: none
- REQ-20 (REQ-19): IF the digest or the permission reference is missing or stale, THEN the apply shall be refused and nothing is written.
- REQ-21: When a change is reverted, the command shall restore the bytes of the receipt in the reverse order of applying · failure: none
- REQ-22: When a new item is applied, it shall start as `trial` for five sessions and then be proposed as `kept` or `retire`, within the rate limits of one round a day, three proposals a round, three items and twenty added lines a proposal, no second change of one file within seven days (a revert excepted) and twenty-four replays a round, each accepted at N and refused at N+1 · failure: none
- REQ-23: Where the project's `CLAUDE.local.md` holds a managed block `moai-lessons`, the writing code shall change only the lines inside the block markers, and `src/agents.rs` names the block as the one exception to "created once and never modified" · failure: none
- REQ-24 (REQ-16): IF an evaluation file changed since the plan was built, THEN the evaluation shall be `blocked`.
- REQ-25: Where a maintainer adapter or a maintainer evaluation case exists (`tools/improve/maintainer-signals.json`), it shall stay outside the shipped package, and a scan fails when the count of maintainer-only tokens in shipped text rises above the base commit's · failure: none
- REQ-26: When `moai improve-plan` runs, the command shall write no file, no ledger row and no folder, and its result says `writes: false` · failure: none
- REQ-27: When a plan is built, the command shall read the target only as a regular file below the project root and print the target, the sha-256 of the old and of the new bytes, the item lines it would write, the target's generation state (`unchanged` when the bytes equal the manifest's `baseline_sha256`, `conflict` when they differ) and a `plan_digest` · failure: none
- REQ-28 (REQ-27): IF an item rule or reason names a project path that does not exist, or a `moai` command that the binary does not have, THEN the plan shall be refused with the reason `drift`.
- REQ-29 (REQ-27): IF the target is not a regular file below the project root (a link, a path with `..`, a folder), or does not start with front matter that has a `name` and a `description` of at most 1,024 characters, THEN the plan shall be refused with the reason `not_allowed` or `front_matter`.
- REQ-30 (REQ-27): IF an item rule, reason or source id is shaped like a secret (`redact::redact_secret_shapes` changes it), THEN the plan shall be refused with the reason `secret`.
- REQ-31: When the same arguments and the same bytes of the target and the manifest are given, the plan digest shall be the same, whatever the project folder or the clock is · failure: none
- REQ-32: When `moai improve-note` runs, the command shall append exactly one line of the D7 shape to the project's `improve/notes.jsonl`, with `at` read from the clock in UTC, creating the folder and the file when they are absent · failure: none
- REQ-33 (REQ-32): IF the kind is outside `correction`, `failure` and `false_claim`, or the key is over 80 characters, or the text is over 200 characters, or the append would take the file over 1 MiB (the read limit of `improve-signals`), THEN the command shall refuse and write nothing.
- REQ-34: When the key or the text of a note carries a secret-shaped word, the command shall write `[redacted]` in its place · failure: none
- REQ-35 (REQ-32): IF the `improve` folder or the notes file is a symbolic link, or the notes file is not a regular file, or the state folder above them is a link, THEN the command shall refuse and write nothing.
- REQ-36: When the notes file is opened for the append, the command shall open it without following a link · failure: none
- REQ-37: When `moai improve-eval <project>` runs without `--results`, the command shall list the project's evaluation cases (the regular `*.json` files directly below `improve/evals/` of the project state folder, at most 20) with each case's id, kind, number of checks and the sha-256 of its bytes, and an `eval_digest` over the sorted names and hashes, and the result says `writes: false` · failure: none
- REQ-38: When `moai improve-eval <project> --results <file> --eval-digest <digest>` runs, the command shall compare the observed before and after runs in the results file with each case's checks and print one verdict (`accept`, `reject`, `needs_human` or `blocked`), the reasons, the outcome of every case and the `plan_digest` the results file names · failure: none
- REQ-39 (REQ-17): IF a regression case that passed before fails after, or the trigger case does not pass after, THEN the verdict shall be `reject` naming each such case, also when another case is undecided.
- REQ-40 (REQ-18): IF a check needs an observation that a run does not carry, or a phase has fewer than three runs, or the runs of a phase have no majority, THEN the verdict shall be `needs_human` unless a `reject` reason exists.
- REQ-41: When every case decided in both phases and none failed, the command shall give the verdict `accept` · failure: none
- REQ-42 (REQ-24): IF the digest of the evaluation folder differs from `--eval-digest`, or the folder or a case file is a link or is not a regular file, THEN the verdict shall be `blocked` with the reason before any result is read.
- REQ-43 (REQ-24): IF a case file is not valid JSON of the case shape, has an unknown check kind or is over 64 KiB, THEN the verdict shall be `blocked` with the reason before any result is read.
- REQ-44: When a phase holds three runs, the command shall take the majority (two passing runs pass, two failing runs fail, otherwise undecided) · failure: none
- REQ-45 (REQ-44): IF a case phase holds more than three runs, or the folder holds more than 20 cases, or the results name a case that is neither listed nor the trigger case, THEN the command shall refuse with `invalid_input` and print no verdict.
- REQ-46: When a check is applied to a run, the command shall decide it from the run's recorded observations alone (`exit_code` equals a number, `file` is `exists`, `absent` or has an `sha256`, `output_line` equals or contains a text) · failure: none
- REQ-47: While `moai improve-eval` runs, the command shall write no file, no ledger row and no folder, start no process, call no model and use no network; the replay itself (running the cases through host sub-agents that cannot write) stays the job of the improve workflow in slice S4 · failure: none
- REQ-48 (REQ-16): Where the results file carries an `advice` text, the command shall print it cut at 200 characters with secret-shaped words redacted · failure: none
- REQ-49 (REQ-48): IF two results files differ only in `advice`, THEN the verdict shall be the same.
- REQ-50: When `--trigger <file>` names a case of the same shape, the command shall treat it as the triggering case outside the evaluation folder, print its sha-256 and keep it out of `eval_digest` · failure: none
- REQ-51 (REQ-50): IF the trigger case has the id of a case in the folder, or is not a regular file of at most 64 KiB, THEN the command shall refuse.

## Acceptance

Acceptance lines AC-1…AC-9 exist for REQ-1…REQ-11, the requirements of slice S1; AC-10…AC-18 are the lines slice S2 added in revision 2 for REQ-12…REQ-15 and REQ-26…REQ-36; AC-19…AC-28 are the lines slice S3 adds in revision 3 for REQ-16…REQ-18, REQ-24 and REQ-37…REQ-51; AC-29…AC-34 are the lines slice S4 adds in revision 4 for REQ-19…REQ-23. REQ-16…REQ-25 are fixed by this SPEC; each later slice adds its own acceptance lines (revision bump) from the boundary table. The host is Claude Code only (D10).

- AC-1 (REQ-1…REQ-3): in a temporary HOME and project with a ledger, two `AUDIT … verdict: FAIL` notes that cite `src/a.rs`, one that cites `src/b.rs`, two `LANE-BLOCKED … kind=ci` notes, one card titled `flaky: some_test` and improve notes of the kind `correction` give the classes `audit_fail:src/a.rs`, `audit_fail:src/b.rs`, `block:ci`, `flake:some_test` and `correction:<topic>` with counts, times and at most five examples; an absent ledger and an absent notes file report `absent` with exit 0; an unreadable ledger and a symbolic link as the notes file are refused.
  verify: `cargo nextest run --locked --offline --test improve_signals_cli`
- AC-2 (REQ-4…REQ-5): boundary: one occurrence is `observed_once` and two are `candidate`, for each of the four sources.
  verify: `cargo nextest run --locked --offline --test improve_signals_cli`
- AC-3 (REQ-6…REQ-7): `LANE-READY`, `LANE-DONE`, `CANDIDATE`, `MERGE-READY`, `MERGED-LOCAL` and unmatched notes that cite paths are never counted and appear under `skipped` with `no_rule`; a `false_claim` improve note is counted; a READY note that says "fixed src/a.rs" never raises `audit_fail:src/a.rs`.
  verify: `cargo nextest run --locked --offline --test improve_signals_cli`
- AC-4 (REQ-8): the tree of the temporary HOME and project (`TempHome::snapshot`, folder modification times included) is the same before and after a run, with the ledger and the notes file present, and also with both absent (no `improve` folder and no ledger file appears).
  verify: `cargo nextest run --locked --offline --test improve_signals_cli`
- AC-5 (REQ-9): with a named pipe (a read would block) where Claude auto memory (`.claude/projects/<name>/memory/MEMORY.md`) would be, the run ends within its limit with exit 0 and `host_memory: "off"`.
  verify: `cargo nextest run --locked --offline --test improve_signals_cli`
- AC-6 (REQ-10): a note and an improve note that carry a secret-shaped word print `[redacted]` in its place and the raw word appears nowhere in the output; a text over 120 characters is cut at 120.
  verify: `cargo nextest run --locked --offline --test improve_signals_cli`
- AC-7 (REQ-11): the collecting function with a limit of N notes reads N and says `truncated: false`, with N+1 notes it reads N and says `truncated: true`; a body over 8,192 bytes is cut at 8,192.
  verify: `cargo nextest run --locked --offline --bin moai-cli improve_signals`
- AC-8 (REQ-1): the command is a file-op with its operations document, help row, example and goldens.
  verify: `cargo nextest run --locked --offline --bin moai-cli operations_doc_matches_code help_table_names_every_command_once every_command_has_examples`; `cargo nextest run --locked --offline --test help_layout`
- AC-9 (REQ-1…REQ-11): at most five mutants of the new code, each turning a test red, are restored.
  verify: manual: the mutant table in the Result, one `guard-mutant:` line per mutant in the READY note.
- AC-10 (REQ-12, REQ-13): `improve-plan` accepts a target that the manifest `owned_files` lists with the kind `generation:project-skill:claude:prj-*` or `generation:native-role:claude:prj-*` and refuses, with the reason `not_allowed` and no write, each of: a file the manifest does not list, the installed `moai` skill, `.claude/settings.json`, a hook file, `.mcp.json`, a file under `tests/`, a file under the evaluation set folder `improve/evals/`, `CLAUDE.md`, `CLAUDE.local.md` (grade B waits for slice S4), a path with `..`, an absolute path and a link.
  verify: `cargo nextest run --locked --offline --test improve_plan_cli`
- AC-11 (REQ-14): a proposal of one, two or three items is accepted and of zero or four is refused; each item has an `id`, one rule sentence, one reason line, one to five `source` signal ids, the status `trial` and the counters `helped` and `hurt` at 0; the merge adds, replaces or retires by item id inside the managed block `moai-lessons` of the target and every byte outside the block is the same before and after.
  verify: `cargo nextest run --locked --offline --test improve_plan_cli`; `cargo nextest run --locked --offline --bin moai-cli improve_plan`
- AC-12 (REQ-15): the budgets hold at N and refuse at N+1 on the new bytes: 200 lines for `CLAUDE.md`-class files and for project agent files (D10 names no agent budget; this line fixes it at 200), 500 lines for a skill and 1,024 characters for its `description`; a proposal that would pass a line budget is accepted when it also retires one `trial` item that brings the file back to N.
  verify: `cargo nextest run --locked --offline --test improve_plan_cli`; `cargo nextest run --locked --offline --bin moai-cli improve_plan`
- AC-13 (REQ-26…REQ-30): one failing input per gate (test deletion or weakening named by the target path, `drift` for a missing path and for a missing `moai` command, `secret`, `front_matter`) is refused with its reason, and the reasons of every failing gate are listed; `improve-plan` writes nothing (`TempHome::snapshot`, folder modification times included, equal before and after) and says `writes: false`; a conflict state is shown when the target differs from its `baseline_sha256`.
  verify: `cargo nextest run --locked --offline --test improve_plan_cli`
- AC-14 (REQ-31): the same arguments in two temporary projects with the same file bytes give the same `plan_digest`, and a changed item, a changed target byte or a changed `baseline_sha256` gives another one.
  verify: `cargo nextest run --locked --offline --test improve_plan_cli`
- AC-15 (REQ-32…REQ-34): `improve-note` appends one D7 line (the `at` field is UTC RFC 3339), creates the folder and the file when absent, and the line is read back by `improve-signals` as the class `<kind>:<key>`; a kind outside the three, a key of 81 characters, a text of 201 characters and an append over the 1 MiB read limit are refused with nothing written, and a key of 80 characters, a text of 200 characters and a file that ends exactly at the limit are accepted; a secret-shaped word is written as `[redacted]`.
  verify: `cargo nextest run --locked --offline --test improve_note_cli`
- AC-16 (REQ-35, REQ-36): with the real binary in a temporary project, `improve/` as a symbolic link, `improve/notes.jsonl` as a symbolic link and as a named pipe, and the state folder above them as a link each refuse the append, the link target is not written, and nothing else under the temporary HOME and project changes.
  verify: `cargo nextest run --locked --offline --test improve_note_cli`
- AC-17 (REQ-26, REQ-32): both commands are file-ops with their operations documents, help rows, examples and goldens.
  verify: `cargo nextest run --locked --offline --bin moai-cli operations_doc_matches_code help_table_names_every_command_once every_command_has_examples`; `cargo nextest run --locked --offline --test help_layout`
- AC-18 (REQ-12…REQ-15, REQ-26…REQ-36): one mutant per gate and per refusal path of the new code (allow-list, test path, `drift`, `secret`, `front_matter`, each budget, item count, digest input, link refusal, size cap), each turning a named test red, is restored.
  verify: manual: the mutant table in the Result, one `guard-mutant:` line per mutant in the READY note.
- AC-19 (REQ-37, REQ-45, REQ-47): in a temporary project whose `improve/evals/` holds three case files, the listing prints the three ids, kinds, check counts and sha-256 values and an `eval_digest` that is the same in another folder with the same bytes and different after one byte changes; the state folder bytes and modification times are the same before and after; an absent folder lists zero cases and exits 0; 20 case files list and 21 are refused.
  verify: `cargo nextest run --locked --offline --test improve_eval_cli`
- AC-20 (REQ-39): fake results with one regression case (passed three of three before, failed three of three after) give `reject` naming that case; a trigger case that still fails after gives `reject`; both together give `reject` with both reasons; a trigger case that passes after and no regression gives `accept`.
  verify: `cargo nextest run --locked --offline --test improve_eval_cli`
- AC-21 (REQ-40, REQ-41): a run without the observation a check needs (no `exit_code`), a phase with two runs, and a phase with one passing, one failing and one run missing the observation each give `needs_human` and never `accept`; the same results with one regression added give `reject`.
  verify: `cargo nextest run --locked --offline --test improve_eval_cli`
- AC-22 (REQ-42, REQ-43): after the digest was taken, a changed case byte, an added case file, a removed case file, a case file that is a symbolic link, the folder as a symbolic link, invalid JSON, an unknown check kind and a file over 64 KiB each give `blocked` with its own reason, and the results file is not read (a results file that does not exist is not an error for `blocked`).
  verify: `cargo nextest run --locked --offline --test improve_eval_cli`
- AC-23 (REQ-44, REQ-45): boundary: a phase with three runs is decided and a phase with four is refused with `invalid_input`; two passing of three pass, two failing of three fail; 20 cases decide and 21 are refused; a results case that is neither listed nor the trigger is refused.
  verify: `cargo nextest run --locked --offline --bin moai-cli improve_eval`; `cargo nextest run --locked --offline --test improve_eval_cli`
- AC-24 (REQ-46): each check kind has a passing and a failing run in a table test (`exit_code` equal and different, `file` `exists`, `absent` and `sha256` equal and different, `output_line` equals and contains, present and absent), and a check on a field the run did not record is undecided; the checker functions take recorded values, never paths or commands.
  verify: `cargo nextest run --locked --offline --bin moai-cli improve_eval`
- AC-25 (REQ-48, REQ-49): two runs of the same results that differ only in `advice` give the same verdict, an advice with a secret-shaped word prints `[redacted]` and the raw word appears nowhere in the output, and an advice over 200 characters is cut at 200.
  verify: `cargo nextest run --locked --offline --test improve_eval_cli`
- AC-26 (REQ-50, REQ-51): a trigger file outside the folder is judged as the triggering case and is not part of `eval_digest`; a trigger id equal to a folder case id, a trigger that is a link, a folder or over 64 KiB are each refused and print no verdict.
  verify: `cargo nextest run --locked --offline --test improve_eval_cli`
- AC-27 (REQ-37, REQ-38): the command is a file-op with its operations document, help row, example and goldens.
  verify: `cargo nextest run --locked --offline --bin moai-cli operations_doc_matches_code help_table_names_every_command_once every_command_has_examples`; `cargo nextest run --locked --offline --test help_layout`
- AC-28 (REQ-16…REQ-18, REQ-24, REQ-37…REQ-51): one mutant per gate and per refusal path of the new code (regression, unfixed trigger, undecided check, digest compare, link refusal, invalid case, size cap, run cap N/N+1, case cap N/N+1, majority, advice isolation, trigger id clash), each turning a named test red, is restored.
  verify: manual: the mutant table in the Result, one `guard-mutant:` line per mutant in the READY note.
- AC-29 (REQ-19): `improve-apply`가 저장한 계획(stdin JSON)을 적용하려면 `--plan-digest`와 `--permission-reference`와 미리보기 뒤 사용자 선택을 뜻하는 `--picked` 세 입력이 필요하고, 하나라도 없으면 아무것도 쓰지 않고 거절해요. 세 입력이 다 있으면 대상 파일에 병합 결과를 쓰고, `improve.apply` 영수증(before 바이트 포함)과 `improve/ledger.jsonl`에 결정 기록 필드(what·options·default·reversible·category·deadline·decider)를 갖춘 한 줄을 남기고, 팀 `CLAUDE.md`는 건드리지 않아요. 이 테스트는 명령이 없는 지금 실패해요 · verify: `cargo nextest run --locked --offline --test improve_apply_cli -E 'test(apply_needs_digest_permission_and_pick_and_writes_the_ledger_line)'`
- AC-30 (REQ-20): `--plan-digest`가 계획 JSON의 digest와 다르거나(낡음), 대상 바이트가 계획 시점의 `old_sha256`과 다르면(드리프트) `stale_plan`으로 거절하고, 권한 참조가 없거나 거절 규칙에 걸리면 거절해요 — 어느 쪽도 아무것도 쓰지 않아요(TempHome 스냅샷이 같아요) · verify: `cargo nextest run --locked --offline --test improve_apply_cli -E 'test(a_stale_digest_or_drifted_target_refuses_and_writes_nothing)'`
- AC-31 (REQ-21): `improve-revert`가 영수증의 before 바이트로 적용의 역순으로 되돌려요. 적용 뒤 사람이 고친 파일은 `user_changed_since_apply`로 건너뛰고 나머지는 되돌려지며, created 파일은 다시 사라져요 · verify: `cargo nextest run --locked --offline --test improve_apply_cli -E 'test(revert_restores_receipt_bytes_and_skips_a_human_edited_file)'`
- AC-32 (REQ-22): 한도가 N에서 통과하고 N+1에서 거절돼요: 같은 날 두 번째 round, round의 네 번째 제안, 제안의 네 번째 항목과 21번째 더해진 줄, 같은 파일의 7일 안 두 번째 변경(되돌리기는 제외), round의 25번째 재생. 적용된 새 항목은 `status: trial`로 시작해요 · verify: `cargo nextest run --locked --offline --test improve_apply_cli -E 'test(rate_limits_hold_at_n_and_refuse_at_n_plus_one)'`
- AC-33 (REQ-23): `CLAUDE.local.md`의 `moai-lessons` 관리 블록 안의 줄만 바뀌고 블록 밖의 바이트는 그대로예요. 블록 밖이 사람에게서 달라진 파일은 `conflict`로 거절해요(아무것도 안 씀). `src/agents.rs`는 `moai-lessons` 블록을 '한 번 만들고 고치지 않음' 규칙의 이름 올린 유일 예외로 가져요 · verify: `cargo nextest run --locked --offline --test improve_apply_cli -E 'test(the_managed_block_is_the_only_changed_region_and_a_human_edit_conflicts)' ; cargo nextest run --locked --offline --lib -E 'test(the_moai_lessons_block_is_the_named_exception)'`
- AC-34 (REQ-19, REQ-22): `skills/moai/workflows/improve.md`와 routes.json의 IMPROVE 루트가 함께 오고 워크플로가 부르는 명령(`improve-plan`, `improve-eval`, `improve-apply`, `improve-revert`)이 실제로 존재하는지 스캔이 확인해요. 두 새 명령은 파일-op라서 연산 문서 조각·help 행·골든을 가져요 · verify: `cargo nextest run --locked --offline --test improve_apply_cli -E 'test(the_workflow_names_commands_that_exist)' ; cargo nextest run --locked --offline --bin moai operations_doc_matches_code help_table_names_every_command_once every_command_has_examples ; cargo nextest run --locked --offline --test next_flow_skill_scan --test source_manifest_facts`

### 조각과 카드의 경계

한 요구는 한 조각이 맡고, 한 조각은 한 카드가 맡아요. 카드 본문은 승인 뒤 리더가 이 표에 맞춰 고쳐 주세요(C-229~C-232 의 본문은 아직 Codex 경로와 `AGENTS.md` 를 말해요).

| 조각 | 카드 | 요구 | 하는 일 | 쓰는 곳 | 상태 |
| --- | --- | --- | --- | --- | --- |
| S1 신호 수집 | C-228 | REQ-1~REQ-11 | 읽기 전용 `improve-signals` 와 이 SPEC | `src/ops/improve_signals.rs`, `tests/improve_signals_cli.rs`, 운영 문서 조각, 줄 임대로 `src/help.rs` 와 `tests/fixtures/help/*.txt` | 이 SPEC 승인 뒤 시작. 옛 구현은 `a4f4f177ca` 에만 있어요 |
| S2 제안과 정적 게이트 | C-229 | REQ-12~REQ-15, REQ-26~REQ-36 | `improve-plan`(등급 A 델타 제안, `generation-plan` 미리보기, 정적 게이트, `plan_digest`)과 신호를 쓰는 `improve-note`(D7). `improve-note` 의 요구 줄은 개정 2 의 REQ-32~REQ-36 이에요 | 새 `src/ops/improve_*.rs`, `src/generation.rs` 는 읽기만 | S1 착지 뒤 |
| S3 평가 게이트 | C-230 | REQ-16~REQ-18, REQ-24, REQ-37~REQ-51 | `improve-eval`: 사례 목록과 `eval_digest`, 기록된 관찰에 대한 결정적 검사기, 3회 다수결, 판정 `accept`·`reject`·`needs_human`·`blocked`(재생 자체는 하지 않고 S4 의 워크플로가 호스트 하위 에이전트로 해요) | 새 `src/ops/improve_eval.rs`(자기 단위 테스트와 함께), `tests/improve_eval_cli.rs`, 운영 문서 조각. 평가 세트 파일은 루프가 못 쓰는 자리(`improve/evals/`) | 개정 3 승인 뒤. S2(C-229)는 착지했어요 |
| S4 적용·되돌리기 | C-231 | REQ-19~REQ-23 | `improve-apply`·`improve-revert`, `skills/moai/workflows/improve.md` 와 루트, `CLAUDE.local.md` 관리 블록 예외(`src/agents.rs`) | 새 `src/ops/improve_*.rs`, `skills/moai/**`(소스 매니페스트 줄 임대), `src/agents.rs` | S3 착지 뒤. 스킬 변경이라 사본 동기화 규칙을 따라요 |
| S5 유지보수 루프 | C-232 | REQ-25 | 저장소 전용 어댑터, 배포 텍스트 ratchet 스캔, 평가 사례 네 개 | `tools/improve/**`, 스캔 표(줄 임대) | 카드 상태 `hold`. 스캔과 사례는 지금도 시작할 수 있지만 엔진 연결은 S1 뒤 |

경계 규칙: (1) S1 은 어떤 파일도 쓰지 않아요(REQ-8), 쓰는 명령은 S2 부터예요. (2) S2 는 평가를 실행하지 않고 S3 는 적용하지 않아요. (3) 호스트 메모리 읽기(D3)는 어느 조각에도 없어요. 켜는 조각은 따로 SPEC 개정으로 더해요. (4) S5 의 어댑터는 배포 패키지 매니페스트에 들어가지 않아요(REQ-25). (5) C-229~C-232 의 본문에 남은 Codex·`AGENTS.md`·`AGENTS.local.md` 말은 이 SPEC 이 우선해요.

## Scope

- write (slice S1, 승인 뒤): `.moai/specs/SPEC-20261121-self-improvement-loop/**`, `src/ops/improve_signals.rs` (로직은 이 파일에 자기 단위 테스트와 함께 두어 `src/lib.rs` 를 건드리지 않아요), `docs/design-review/appendix/operations/improve_signals.md`, `tests/improve_signals_cli.rs`
- write (slice S2, 개정 2): `.moai/specs/SPEC-20261121-self-improvement-loop/**`, `src/ops/improve_plan.rs`, `src/ops/improve_note.rs` (각자 자기 단위 테스트와 함께), `docs/design-review/appendix/operations/improve_plan.md`, `docs/design-review/appendix/operations/improve_note.md`, `tests/improve_plan_cli.rs`, `tests/improve_note_cli.rs`. `src/generation.rs` 와 `src/contract.rs` 는 읽기만 해요(S2 는 허용 경로를 매니페스트의 `owned_files` 에서 읽고, 거절은 S1 처럼 `improve-plan refused: <이유>` 메시지와 종류 `invalid_input` 이에요).
- write (slice S3, 개정 3): `.moai/specs/SPEC-20261121-self-improvement-loop/**`, `src/ops/improve_eval.rs`(자기 단위 테스트와 함께), `docs/design-review/appendix/operations/improve_eval.md`, `tests/improve_eval_cli.rs`. `src/ops/improve_plan.rs`, `improve_signals.rs`, `improve_note.rs` 는 읽기만 해요(S2 는 착지했고 `plan_digest` 입력은 바꾸지 않아요). 줄 임대로는 아래 S2 와 같은 공유 파일(`src/help.rs` 행 하나, 예시 행 하나, 그 명령을 담는 골든), 새 테스트가 체크인 파일을 읽으면 `tools/repo_scans.json` 이에요.
- 줄 임대로만(공유 파일, 카드 범위에 넣지 않아요): `src/help.rs`(`GROUPS` 행 하나, `EXAMPLES` 행 하나), `tests/fixtures/help/*.txt`(그 명령을 담는 골든), 새 테스트 파일이 체크인 파일을 읽으면 `tools/repo_scans.json`
- read-only: `src/ledger/open.rs`(`open_read_only`), `src/card/export_db.rs`(`read_snapshot`), `src/card/inbox.rs`, `src/lane_next.rs`, `src/redact.rs`, `src/state_root.rs`, `src/home_root.rs`, `tests/common/home.rs`, `skills/moai/references/internal/check-rules.md`, `skills/moai/workflows/audit.md`, `skills/moai/workflows/work.md`
- forbidden: `skills/moai/**`(`improve` 루트는 조각 S4), `agents/*.md`, `CLAUDE.md`, `src/agents.rs`(D1 예외는 조각 S4), `src/generation.rs`, 철회된 호스트의 경로, 카드·장부·실제 HOME 에 쓰기, 네트워크
- 읽은 사실(2026-11-27, 이 tip `e98798e41f`): 명령은 `src/ops/<word>.rs` 한 파일이 `build.rs` 의 생성 목록으로 하위 명령이 돼요(`improve_signals.rs` → `improve-signals`, `src/ops/mod.rs` 머리말, 레지스트리는 이름과 도움말 줄만 담는 경로 없는 형태). 새 명령은 운영 문서 조각 `docs/design-review/appendix/operations/<word>.md`(`operations_doc_matches_code`, `src/main.rs:3353` 이 코드와 맞는지 봐요), `src/help.rs` 의 `GROUPS`·`EXAMPLES` 행, 도움말 golden 이 필요해요(`tests/fixtures/help/` 에 `all*.txt` 와 `root*.txt`, 그 명령을 담는 것만 바뀌어요). 장부는 `ledger::open_read_only`(`src/ledger/open.rs:120`, 없으면 `Absent`, 아무것도 안 만듦), 모든 노트 본문은 `card::export_db::read_snapshot`(`src/card/export_db.rs:33`). 가림은 `redact::redact_secret_shapes`(`src/redact.rs:42`)와 `redact::redact_outgoing`(`src/redact.rs:76`). 프로젝트 상태 폴더 아래 위치는 `state_root::path(root, sub)`(`src/state_root.rs:847`)로 구하고 상태 폴더 이름을 직접 쓰지 않아요(상태 폴더 리터럴 스캔). 감사 판정을 읽는 기존 파서는 PR 댓글용(`AUDIT #<n>` 로 시작, `src/lane_next.rs:346-349`)이라 카드 노트용 파서는 새로 필요해요. 카드 노트의 판정 첫 줄은 `AUDIT <card> (<scope>) head <40hex> base <40hex> — verdict: PASS|FAIL` 예요(`CLAUDE.md` 흐름 6). `LANE-BLOCKED kind=` 를 읽는 파서는 없어요(`src/card/inbox.rs:56` 은 접두사만 봄). 플레이키 기록은 카드 제목 `flaky: <test>`(`skills/moai/references/internal/check-rules.md:37`, 다시 나면 카드에 `--kind report` 노트, 제목 접두사 필터는 `src/ops/card.rs:57`). 점검 실패의 종료 코드를 남기는 곳은 없어요(`src/verify.rs:1-5`, `check affected` 로그는 워크트리 `target/`). 테스트 스냅샷은 `TempHome::snapshot`(`tests/common/home.rs:154`). 2026-11-21 초안이 읽었던 `verify.md`, `mode-agent.md`, `tests/card_inbox_cli.rs` 는 지금 없어요.

## Plan

조각 순서(보고서 §6.1)는 위 경계 표예요. 이 개정의 일은 SPEC 초안을 지금 사실에 맞추는 데까지이고 승인 전에는 코드를 쓰지 않아요.

1. **지금(이 개정)**: 초안을 NeXT 사실에 맞추고 `moai spec check` 를 돌려 SPEC-READY 에서 멈춰요. 사용자에게 물을 갈림길은 `LANE-BLOCKED kind=decision` 노트에 모았어요. 승인은 레인이 적지 않아요.
2. **S1(승인 뒤, C-228)**: 새 워크트리에서 RED 부터. `tests/improve_signals_cli.rs` 를 `TempHome` 으로 먼저 쓰고(부류별 픽스처, 경계, 주장 제외, 스냅샷, 이름 붙은 파이프, 비밀 가림, 심볼릭 링크) 실패를 확인해요. GREEN 은 `src/ops/improve_signals.rs` 안에 순수 함수(분류 키 추출, 집계, 경계 상수)와 단위 테스트, 읽는 쪽은 얇은 함수로 둬요. 운영 문서 조각과 도움말 행·예시·golden 은 공유 파일이라 줄 임대로 더해요. 옛 구현(`a4f4f177ca`)의 세 파일은 참고로 읽을 수 있지만 결과는 새로 돌려서 적어요(D12).
3. **검증(S1)**: AC 의 verify 명령을 적힌 그대로, 슬롯 안에서. 바뀐 테스트 대상은 nextest 로도, 가드 뮤턴트 5개 이하를 하나씩(`guard-mutant:` 줄), 맨 마지막에 `moai check affected --card <base>..<head>` 한 번.
3b. **S3(개정 3 승인 뒤, C-230)**: 새 워크트리에서 RED 부터. `tests/improve_eval_cli.rs` 를 `TempHome` 과 임시 프로젝트로 먼저 쓰고(AC-19~AC-26: 목록과 digest, 가짜 결과로 reject·needs_human·accept, 변조 여덟 가지 blocked, 횟수 상한 경계, 광고 격리, 트리거 규칙) 실패를 확인해요. GREEN 은 `src/ops/improve_eval.rs` 안에 순수 함수(사례 해석, 해시, 검사기, 다수결, 판정 합성)와 단위 테스트, 읽는 쪽은 얇은 함수로 둬요(링크를 따르지 않고 정규 파일만, 크기 상한 먼저). 운영 문서 조각과 도움말 행·예시·골든은 줄 임대로 더해요. 모델 호출이나 네트워크는 어디에도 없으므로 테스트는 가짜 결과 파일뿐이에요(실제 재생은 S4 의 워크플로 몫이고 이 조각에서 `not_run`).
4. **S2~S5**: 경계 표의 카드가 각자 수용 줄을 개정으로 더하고 자기 SPEC 승인을 받아요. S1 이 착지하기 전에는 시작하지 않아요(S5 의 스캔과 사례만 예외).

## Risks

- 감사 노트의 경로 토큰은 거친 신호예요. 다른 문장 속 경로(예: 예시로 든 파일)도 세어 부풀릴 수 있어서, 이 명령은 부류와 횟수와 예시 다섯 개만 보여 주고 아무것도 제안하지 않아요(제안은 S2, 사람이 선택). 노이즈가 크면 D5 의 규칙을 바꾸는 것이 되돌리기예요.
- 판정 줄 형식이 바뀌면 신호가 조용히 줄어요. 맞는 줄은 `skipped` 에 `no_rule` 로 세어져 보이고, 형식의 출처(`skills/moai/workflows/audit.md`, `CLAUDE.md`)를 운영 문서 조각에 적어요.
- 플레이키 횟수(D6)는 근사값이에요. 이 근사값이 "두 번째 플레이키"를 잘못 만들 수 있으나 이 명령은 읽기 전용이라 해가 없고, S2 에서 정확한 기록으로 바꿔요.
- 노트 본문에는 개인 정보나 비밀이 있을 수 있어요. 출력은 120자·가림을 거치고(REQ-10), 파일에 저장하지 않으며(REQ-8), 네트워크로 보내지 않아요(비목표).
- 큰 장부는 느려요. 최근 20,000 개·본문 8,192 바이트 상한(REQ-11)과 경계 테스트로 막아요.
- 호스트 메모리는 실제 HOME 읽기라 S1 은 읽지 않고(REQ-9, 이름 붙은 파이프 테스트로 증명), 켜는 것은 D3 에 따라 사용자 옵트인 뒤 별도 조각에서 해요.
- 옛 구현이 SPEC 승인 전에 쓰였어요(이력). 이번에는 승인 전에 코드를 쓰지 않아요. 옛 브랜치의 결과를 이 SPEC 의 증거로 세지 않아요(D12).
- 이 SPEC 은 요구가 25개라 `moai spec check` 가 `size_requirements` 경고를 내요(12개 초과). 쪼개는 길은 D11 의 선택지예요.
- 루프 전체의 위험(보고서 §5): 평가기 속이기, 체크리스트 변조, 자기 강화 오류, 맥락 붕괴, 지침 비대화, 지침은 강제가 아님, 감독 신호 최적화, 경로 의존성·비용 폭주, 팀 지침 충돌, 비밀 유출, 외부 스킬 공급망, 메모리를 규칙으로 착각, 샌드박스 탈출. 각 장치는 REQ-8~REQ-15 에 들어 있고, 구현하는 조각이 자기 수용 기준으로 증명해요.

## Decisions

각 결정은 (무엇 · 선택지 · 기본값 · 되돌릴 수 있음 · 범주 · 기한 · 결정자) 순서예요. D1~D3 은 리더가 2026-11-20T21:30Z(카드 노트 4592)에 정했어요. D4~D12 는 이 초안의 제안이에요(결정자: SPEC 승인 때 사용자·리더, 기한: 이 SPEC 의 병합). D13~D18 은 개정 3 의 제안이고 결정자는 개정 3 승인 때의 사용자예요.

- D1 (리더 결정, 되돌릴 수 있음, 범주 guarded, 기한 없음): 개인 파일 `CLAUDE.local.md` 에 `moai-lessons` 관리 블록을 허용해요. 처음 결정(2026-11-20)은 `AGENTS.local.md` 였고, 사용자가 정본을 `CLAUDE.md` 로 바꾼 뒤(2026-11-22) 이름만 따라가요. 사용자 글은 블록 밖에서 절대 건드리지 않고, `src/agents.rs` 의 "한 번 만들고 고치지 않음" 규칙은 블록 안만 예외로 고쳐요(REQ-23, 조각 S4). 사용자의 개인 파일을 쓰는 일이라 이름을 바꾼 지금 사용자 확인을 받아요(결정 노트의 Q1). 대안: 제안 파일만 만들고 사용자가 붙임 / 개인 파일은 대상에서 뺌. 기본값: 허용.
- D2 (리더 결정, 되돌릴 수 있음, 범주 none, 기한 없음): 명령 이름은 `moai improve`, 하위는 signals·plan·eval·apply·revert. 대안: `learn`, `lessons`.
- D3 (리더 결정, 되돌릴 수 있음, 범주 guarded, 기한 없음): 호스트 메모리(Claude 자동 메모리) 읽기는 기본 꺼짐이고 프로젝트별 옵트인이에요. 실제 HOME 을 읽는 일이라 켜는 것은 사용자의 선택이에요. S1 은 호스트 메모리를 전혀 읽지 않아요(REQ-9). Codex 메모리는 호스트 철회로 대상이 아니에요.
- D4 (제안, 되돌릴 수 있음, 범주 none): D2 의 이름 규칙을 이 저장소의 명령 규칙에 맞춰 평평한 이름으로 써요: `improve-signals`, `improve-plan`, `improve-eval`, `improve-apply`, `improve-revert`, `improve-note`. 이유: `src/ops/<word>.rs` 한 파일이 하위 명령이 되는 구조라 중첩 하위 명령(`moai improve signals`)은 `src/main.rs` 의 명령 정의를 바꿔야 해요. 사용자에게 보이는 이름은 스킬 루트 `/moai improve` 로 같아요. 대안: 중첩 하위 명령. 기본값: 평평한 이름. 되돌리기: 이름만 바꾸면 돼요(아직 배포 전).
- D5 (제안, 되돌릴 수 있음, 범주 none): 부류 키 규칙(결정적, LLM 없음). 감사 노트: 첫 줄이 `AUDIT ` 로 시작하고 `verdict: FAIL` 을 담은 노트(카드 노트 모양 `AUDIT <card> (<scope>) head … — verdict: FAIL`, PR 댓글 모양 `AUDIT #<n> …` 도 받아요)만 신호이고, 본문에서 `[A-Za-z0-9_./-]+\.(rs|md|py|json|yml|yaml|toml|sh|txt)` 모양의 경로 토큰(뒤의 `:줄` 은 뗌)마다 `audit_fail:<경로>` 한 신호, 경로가 없으면 `audit_fail:uncited`. 같은 노트가 같은 경로를 두 번 말해도 한 번이에요. 차단 노트: 첫 줄에 `LANE-BLOCKED` 가 있고 `kind=<단어>` 가 있으면 `block:<kind>`(없으면 `block:unknown`). 플레이키: 제목이 `flaky: ` 로 시작하는 카드의 테스트 이름(제목에서 접두사 뒤 첫 공백 앞)으로 `flake:<test>`. 메모: `improve/notes.jsonl` 줄의 `kind`·`key` 로 `<kind>:<key>`. 대안: 감사 본문을 LLM 으로 분류(결정적이 아니라 거절). 기본값: 경로 토큰.
- D6 (제안, 되돌릴 수 있음, 범주 none): 플레이키 횟수 규칙. 플레이키 기록은 테스트마다 카드 하나(`check-rules.md:37`)이고 재발은 그 카드의 `report` 노트로 남아요. 그래서 횟수는 "그 카드 1개 + 그 카드에 달린 `report`·`observation` 종류 노트 수"로 세요. 노트의 형식을 정한 문서가 없어 이 규칙은 근사값이에요. 대안: 카드 수만 셈(한 테스트는 항상 1). 기본값: 위 규칙. 되돌리기: 조각 S2 가 `improve-note` 로 정확한 재발을 남기면 이 규칙을 대체해요.
- D7 (제안, 되돌릴 수 있음, 범주 none): `improve/notes.jsonl` 형식. 줄마다 JSON 한 개: `{"v":1,"at":"<UTC RFC 3339>","kind":"correction|failure|false_claim","key":"<주제 또는 명령, 80자 이하>","text":"<200자 이하>","by":"<관찰한 쪽>"}`. 읽을 때 알 수 없는 `kind`·깨진 줄은 `skipped`(`bad_line`)로 세고 멈추지 않아요. 위치는 프로젝트 상태 폴더 아래 `improve/notes.jsonl`(`state_root::path(root, "improve/notes.jsonl")`, 철자를 직접 쓰지 않음), 관리형 `.gitignore` 블록이 이미 상태 폴더의 나머지를 무시해요. 이 파일을 쓰는 명령(`improve-note`)은 조각 S2 예요.
- D8 (제안, 되돌릴 수 있음, 범주 none): 점검 실패의 종료 코드는 저장된 곳이 없어서(`src/verify.rs:1-5`, `check affected` 로그는 워크트리 `target/` 아래) 조각 S1 은 읽지 않아요. 같은 정보는 `improve-note` 의 `failure` 종류로만 들어와요(조각 S2). 대안: `target/check-affected-*/` 로그를 읽기(워크트리마다 달라 불안정). 기본값: 읽지 않음.
- D9 (제안, 되돌릴 수 있음, 범주 none): 신호의 두 번 규칙(보고서 P9)은 조각 S1 에서 고정 2 예요(경계 N=1/N=2). 프로필로 바꾸는 것은 조각 S4 의 속도 제한과 함께.
- D10 (제안, 되돌릴 수 있음, 범주 none): 호스트는 Claude Code 하나예요(Codex·OMP 철회). 지침 로딩: Claude Code 는 `CLAUDE.md` 를 읽고 개인 파일은 `CLAUDE.local.md` 예요. 프로젝트 스킬은 `.claude/skills/prj-*`(파일 감시로 즉시 반영), 에이전트는 `.claude/agents/prj-*.md`(재생은 Agent 도구 + `isolation: worktree`, `disallowedTools` 로 쓰기 막기)예요. 강제 규칙: 지침은 "맥락이지 강제 설정이 아님"이라 반복 위반은 훅·테스트 승격을 제안해요(등급 D, `guarded` 라 사용자 결정). 2026-11-21 초안의 Codex 쪽 항목(루트부터 이어 붙이기, 32 KiB 한도, `.agents/skills`, `.codex/agents`)은 뺐어요.
- D11 (제안, 되돌릴 수 있음, 범주 none): 이 SPEC 은 요구 25개로 `size_requirements` 경고를 내요. 선택지: (a) 한 SPEC 으로 두고 경고를 받아들임(조각마다 개정으로 수용 줄을 더함), (b) 설계 SPEC(REQ-12~REQ-25)과 조각 SPEC 을 `parent` 로 이어 쪼갬. 기본값: (a). 이유: 승인 한 번으로 루프 전체의 설계를 고정하고 S1 을 바로 시작할 수 있어요. 되돌리기: 승인 전에는 파일만 쪼개면 돼요.
- D12 (리더 결정 2026-11-27, 되돌릴 수 있음, 범주 none): S1 코드는 옛 브랜치(`a4f4f177ca`)에서 옮기지 않아요. 승인 뒤 새 워크트리에서 다시 붙이되(참고로 읽거나 세 파일을 골라 옮김) 모든 verify 와 뮤턴트를 새로 돌려 그 결과만 Result 에 적어요. 옛 브랜치는 지우지도 고치지도 않아요.

- D13 (제안, 되돌릴 수 있음, 범주 none): `improve-eval` 은 아무것도 실행하지 않고 기록된 관찰만 시험해요(REQ-46, REQ-47). 선택지: (a) 결과 파일의 관찰(종료 코드, 파일 상태, 출력 줄)을 검사기가 판정, (b) CLI 가 사례의 명령을 직접 실행해 관찰. 기본값: (a). 대가: (a) 는 재생과 관찰 기록이 S4 워크플로의 몫이라 CLI 만으로는 "재생이 실제로 일어났는지" 를 알 수 없고 결과 파일을 믿어야 해요(위조는 평가 파일 해시와 별도로 막지 못해요), (b) 는 임의 명령 실행면이 생기고 시험이 실제 실행에 묶여요. 이유: 이 저장소의 읽기 전용 명령 규칙과 가짜 결과로 하는 결정적 시험(보고서 §6.1 S3 의 테스트 줄). 되돌리기: 판정 함수는 그대로 두고 입력만 바꿀 수 있어요.
- D14 (제안, 되돌릴 수 있음, 범주 none): 회귀 세트는 프로젝트 상태 폴더 아래 `improve/evals/*.json` 에 둬요(`state_root::path(root, "improve/evals")`, 철자를 직접 쓰지 않음, 폴더 바로 아래의 정규 파일만, 하위 폴더는 보지 않음). 선택지: (a) 위 자리(보고서 §3.5 의 `improve/evals/`), (b) 저장소가 추적하는 `.moai/evals/`(지금 maintainer 용 audit·style 사례가 있고 S5 가 쓸 곳). 기본값: (a). 이유: 제품 기능은 모든 사용자의 프로젝트 상태 폴더 안에서 끝나야 하고 maintainer 용 평가 세트와 섞이지 않아요(REQ-25). 평가 세트 자체는 `improve-plan` 이 이미 쓰기 대상에서 막아요(`test_weakening`). 되돌리기: 폴더 이름만 바꾸면 돼요(아직 배포 전).
- D15 (제안, 되돌릴 수 있음, 범주 none): 사례 파일 v1 은 JSON 한 개: `{"v":1,"id":"<40자 이하 [a-z0-9_-]>","kind":"regression|trigger","title":"<120자 이하>","input":"<사례 입력 글, 4,096자 이하>","checks":[ … ]}`. 검사 한 건은 `{"kind":"exit_code","equals":<정수>}`, `{"kind":"file","path":"<상대 경로>","state":"exists|absent"}` 또는 `{"kind":"file","path":"…","sha256":"<hex>"}`, `{"kind":"output_line","equals":"<글>"}` 또는 `{"kind":"output_line","contains":"<글>"}`. 한 사례에 검사 1~8건. 결과 파일 v1: `{"v":1,"plan_digest":"<improve-plan 의 값>","advice":"<선택>","cases":[{"id":"…","before":[run,…],"after":[run,…]}]}`, run 은 `{"exit_code":<정수 또는 생략>,"files":{"<상대 경로>":{"exists":true|false,"sha256":"<hex 또는 생략>"}},"output":["<줄>",…]}` 이고 줄 수는 200 이하, 알 수 없는 필드와 검사 종류는 사례 파일이면 `blocked`, 결과 파일이면 거절이에요. 이유: 세 관찰(종료 코드, 파일 상태, 출력 줄)이 카드 기준과 보고서가 정한 전부이고 정규식이나 LLM 이 없어 결정적이에요. 대안: 정규식 검사, 파일 내용 검사. 기본값: 위 목록(정규식·내용 검사는 뺌). 되돌리기: 검사 종류는 `v` 를 올려 더할 수 있어요.
- D16 (제안, 되돌릴 수 있음, 범주 none): 다수결과 상한. 한 사례의 한 단계는 정확히 3회 실행의 다수결(2회 이상 통과면 통과, 2회 이상 실패면 실패, 그 밖은 미정)이고 상한 N=3 회, 한 평가의 사례 수 상한은 20(보고서의 5~20개)이에요. 상한 N 은 통과하고 N+1 은 거절해요(REQ-44, REQ-45). 대안: 5회 다수결, 사례 수 상한 10. 기본값: 3회와 20개. 대가: 3회는 싸지만 한 번의 운 나쁜 실행이 판정을 `needs_human` 으로 밀 수 있어요. 되돌리기: 상수 둘이에요.
- D17 (제안, 되돌릴 수 있음, 범주 none): 판정이 무엇이든 `improve-eval` 의 종료 코드는 0 이고 판정은 결과의 `verdict` 필드예요(`blocked` 포함). 거절(입력 오류)만 `invalid_input` 으로 0 이 아닌 종료 코드예요. 대안: `reject`·`blocked` 는 0 이 아닌 종료 코드. 기본값: 위. 이유: 판정은 데이터이고 호출하는 워크플로가 읽어요. 되돌리기: 종료 코드만 바꾸면 돼요.
- D18 (제안, 되돌릴 수 있음, 범주 none): 촉발 사례는 `--trigger <file>` 로 평가 폴더 밖에서 주고 평가 폴더에 쓰지 않아요(루프는 그 폴더를 쓰지 못해요, 보고서 §3.5). 수용된 촉발 사례를 회귀 세트에 더하는 일은 사용자가 고른 뒤의 별도 명령이고 이 개정에는 없어요(S4 이후). 평가 폴더가 바뀌면 `blocked` 이므로 사례를 더하고 나면 digest 를 다시 받아야 해요. 대안: 촉발 사례를 평가 폴더에 두기(루프가 쓰게 됨, 보고서의 보상 해킹 위험). 기본값: 위.

### 근거(보고서 인용, 읽은 날 2026-11-20)

- 루프와 평가: Darwin Gödel Machine(arXiv 2505.22954, §1·§3·§4.2·§5), ADAS(2408.08435), SICA(2504.15228), OPRO(2309.03409), GEPA(2507.19457).
- 반성과 신호: Reflexion(2303.11366), Self-Refine(2303.17651), Huang et al.(2310.01798, 외부 피드백 없는 자기 교정 실패), ExpeL(2308.10144), Agent Workflow Memory(2409.07429).
- 맥락·지침 관리: ACE(arXiv 2510.04618v3, 델타·결정적 병합·맥락 붕괴), Dynamic Cheatsheet(2504.07952), Anthropic "Effective context engineering"(주의 예산), Claude Code Memory 문서(CLAUDE.md 200줄 아래, 팀 공유와 개인 파일).
- 스킬·에이전트 공식 문서: Claude Code Skills·Subagents, Anthropic Agent Skills 모범 사례("평가를 먼저 만들어라", 제안자와 평가자 분리).
- 보상 해킹과 안전: Sakana "DGM and AI Safety"(탐지 표식 삭제·로그 위조), METR(2025-06-05), ImpossibleBench(2510.20270), Sycophancy to Subterfuge(2406.10162), OpenAI CoT 모니터링(2503.11926), STOP(2310.02304).
- 확인하지 못한 것(보고서 부록 B): DGM 부록 H 원문, Claude 자동 메모리 저장 경로, "검색" 표시 행의 수치(초록 기준).
- 이 개정에서 다시 확인하지 않은 것: 위 논문·문서 인용은 모두 2026-11-20 초안이 읽은 그대로예요. 이 개정은 저장소 사실(위 "읽은 사실")만 다시 읽었어요.

## Result

조각 S1(읽기 전용 `improve-signals`)의 결과예요. 이 브랜치(`spec/self-improvement-loop-20261121-r2`)에서 새로 구현하고 모두 다시 돌렸어요(D12). 옛 브랜치 `spec/self-improvement-loop-20261121`(`a4f4f177ca`)의 기록은 이 결과의 증거가 아니고, 그 브랜치는 건드리지 않았어요(코드는 참고로만 읽고 NeXT 사실에 맞게 다시 붙였어요).

단계: RED 커밋 `7081b1711c`(`tests/improve_signals_cli.rs` 11개, `moai tdd red` 기록: 구현 없이 돌려 11개 모두 단언 실패, 종료 코드 100), GREEN 커밋 `0c9580e8fc`(`src/ops/improve_signals.rs`, 운영 문서 조각, `src/help.rs` 행 둘, 도움말 골든 4개; `moai tdd green` 통과), 커밋 `44842d25fe`(심볼릭 링크 거절 단위 테스트). 아래 verify 결과는 NeXT tip `cf2c0b1374` 를 머지한 헤드 `4f6751b7fa` 에서 적힌 그대로 슬롯 안에서 돌린 것이에요.

이번 조각이 SPEC 본문을 넘은 곳: D6 의 사용자 답("출력에 어림값임을 표시해요")에 따라 `flake:` 부류에만 `"approximate": true` 를 넣었어요(단위 테스트 `improve_signals_only_the_flake_count_is_marked_approximate`). 요구 줄과 AC 는 바꾸지 않았어요.

- AC-1: met — `cargo nextest run --locked --offline --test improve_signals_cli` 11개 통과(exit 0). `every_source_becomes_a_class_with_count_times_and_examples`(다섯 부류, 횟수, 시각, 예시), `a_class_shows_at_most_five_examples_and_the_newest_ones`, `nothing_is_written_with_or_without_a_ledger_and_an_absent_source_is_reported`(없는 장부와 노트 파일은 `absent`, exit 0), `a_broken_ledger_and_an_unsafe_notes_file_are_refused`(링크·이름 붙은 파이프는 `invalid_input`, 망가진 장부는 `blocked`)가 이 줄을 맡아요.
- AC-2: met — 같은 11개 중 `one_signal_is_observed_once_and_two_are_candidates_for_every_source`(네 출처 모두 1 은 `observed_once`, 2 는 `candidate`)와 `bad_lines_of_the_notes_file_are_counted_and_skipped`. 단위 테스트 `improve_signals_status_flips_at_two`.
- AC-3: met — `an_agents_own_claim_is_never_a_signal`: READY·DONE·CANDIDATE·MERGE-READY·MERGED-LOCAL·"고쳤다"·판정 글자만 든 노트 일곱은 `skipped.no_rule` 7 이고, `false_claim` 메모만 부류가 돼요. `an_audit_note_cites_each_path_once_and_a_note_without_a_path_is_uncited`(경로 한 번, 경로 없으면 `uncited`, PASS 판정은 안 셈).
- AC-4: met — `nothing_is_written_with_or_without_a_ledger_and_an_absent_source_is_reported`: 장부와 노트 파일이 있을 때와 둘 다 없을 때 모두 `TempHome::snapshot`(폴더 수정 시각 포함)이 실행 전후 같고 `improve` 폴더와 장부 파일이 생기지 않아요. 결과에 `writes: false`.
- AC-5: met — `host_memory_is_never_opened`: Claude 자동 메모리 자리(`.claude/projects/demo/memory/MEMORY.md`)의 이름 붙은 파이프가 있어도 30초 안에 exit 0 이고 `host_memory: "off"`. 철회된 호스트의 파이프 자리는 이 개정에서 뺐어요.
- AC-6: met — `texts_are_masked_and_cut_to_120_characters`: `password=…`·`token=…` 모양 글은 `[redacted]` 로 나가고 원문이 출력 어디에도 없으며 300자 첫 줄은 120자로 잘려요.
- AC-7: met — `cargo nextest run --locked --offline --bin moai-cli improve_signals` 9개 통과(exit 0): `improve_signals_reads_the_newest_n_notes_and_says_when_it_cut`(N 개는 `truncated: false`, N+1 은 N 개를 읽고 `true`), `improve_signals_cuts_a_body_at_the_byte_limit`(8,192 바이트).
- AC-8: met — `cargo nextest run --locked --offline --bin moai-cli operations_doc_matches_code help_table_names_every_command_once every_command_has_examples` 3개 통과, `cargo nextest run --locked --offline --test help_layout` 11개 통과(골든 4개를 `MOAI_HELP_GOLDEN_WRITE=1` 로 머지된 트리에서 다시 만들었어요).
- AC-9: met — 가드 뮤턴트 다섯, 하나씩 걸고 이름 붙은 테스트를 슬롯에서 돌린 뒤 되돌렸고 마지막에 `git diff` 가 의도한 테스트 추가만 남겼어요.

| 뮤턴트 | 빨갛게 만든 테스트 | 종료 코드 |
| --- | --- | --- |
| `THRESHOLD` 2 → 3 | `one_signal_is_observed_once_and_two_are_candidates_for_every_source` | 100 |
| `is_audit_fail` 이 `verdict: FAIL` 을 보지 않음 | `an_audit_note_cites_each_path_once_and_a_note_without_a_path_is_uncited` | 100 |
| 심볼릭 링크 거절 제거 | `improve_signals_a_symbolic_link_is_refused_by_name_and_never_followed` | 100 (첫 시도는 살아남아 exit 0 이었어요: 다음 검사 "일반 파일이 아님"이 같은 링크를 같은 오류 종류로 거절해서예요. 그래서 이 단위 테스트를 더했고 다시 걸었을 때 100) |
| `excerpt` 가 가림을 전혀 안 함 | `texts_are_masked_and_cut_to_120_characters` | 100 |
| `read_notes` 의 `truncated` 가 `> limit` → `>= limit` | `improve_signals_reads_the_newest_n_notes_and_says_when_it_cut` | 100 |

한 가림 단계만 빼는 뮤턴트(`redact_secret_shapes` 만 제거)는 `redact_outgoing` 이 같은 모양을 가려서 살아남아요. 두 단계가 겹치는 것이라 동작 차이가 없어서(같은 입력에 같은 출력) 테스트를 더하지 않았어요. 둘 다 빼면 위 네 번째 줄처럼 빨개져요.

알려진 한계: 점검 실패의 종료 코드는 읽지 않아요(D8). 플레이키 횟수는 어림값이에요(D6, 출력에 표시). Windows 는 `not_run`(두 테스트 대상이 unix 전용이에요). `improve-note` 와 제안·평가·적용은 뒤 조각(S2~S4)이에요.

### 조각 S2 (`improve-plan`, `improve-note`) 결과

개정 2 의 REQ-26~REQ-36 과 AC-10~AC-18 을 구현한 결과예요. 이 브랜치(`spec/self-improvement-loop-20261121-r3`)에서 새로 구현했고 `tdd red` 가 `-plan` 접미사를 읽지 못해 브랜치 이름을 `-r3` 으로 바꿨어요.

단계: RED 커밋 `1c6f2aee89`(`tests/improve_plan_cli.rs` 17개, `tests/improve_note_cli.rs` 8개, `moai tdd red` 기록), 이름 붙은 파이프 사례를 폴더 목록 비교로 바꾼 `6f747f2c71`(스냅샷이 파이프를 읽으며 멈춰서 `moai tdd reopen` 을 한 번 했고, 그래서 `moai tdd green` 은 기록하지 못했어요. GREEN 은 아래 verify 실행과 커밋 `ebc1a60288` 로 대신 보여요), 구현 `ebc1a60288`(`src/ops/improve_plan.rs`, `src/ops/improve_note.rs`, 운영 문서 둘, `src/help.rs` 행 둘과 예시, 도움말 골든 4개), 중복 링크 분기 정리 `dae647ddbb`(AC-18 뮤턴트 12 가 살아남아 고쳤어요), 스캔 표 등록 `7ca6cceb2f`(`tools/repo_scans.json` 줄 임대). verify 는 NeXT tip `d80ed2e7b6` 를 머지한 헤드 `cdbad671d0` 에서 적힌 그대로 슬롯 안에서 돌렸어요. 그 뒤 영수증(`check affected --card`)이 `ops_rustfmt`, `clippy`, 도움말 규칙 둘(`every_one_line_about_follows_the_rule`, `every_example_parses`: tip 이 들여온 규칙이에요)에서 차례로 멈춰서 `rustfmt` 서식 커밋, 테스트 clippy 수정, `improve-plan` 한 줄 설명과 `improve-note` 예시 수정(골든 4개 다시 생성)을 더했어요. 마지막 헤드와 영수증은 READY 노트에 적어요. AC-17 의 두 verify 는 도움말 수정 뒤에 다시 돌려 통과했어요(`--bin moai-cli` 31개, `help_layout` 11개).

- AC-10: met — `cargo nextest run --locked --offline --test improve_plan_cli` 17개 통과(exit 0). `a_listed_project_skill_and_agent_are_planned_and_nothing_is_written`(매니페스트가 가진 프로젝트 스킬·에이전트는 계획되고 아무것도 쓰지 않아요), `a_target_the_manifest_does_not_own_as_a_project_file_is_refused_not_allowed`(목록에 없는 파일, 설치된 `moai` 스킬, `.claude/settings.json`, 훅 파일, `.mcp.json`, `CLAUDE.md`, `CLAUDE.local.md`, `..`, 절대 경로, 링크, 폴더, 다른 종류 섹션, 매니페스트 없음 모두 `not_allowed`), `a_target_in_a_test_or_the_evaluation_set_lists_both_reasons`(`tests/` 와 `improve/evals/` 아래 파일), `a_link_in_the_manifest_or_in_the_path_is_never_followed`(경로 중간의 링크).
- AC-11: met — 같은 17개 중 `one_two_or_three_items_pass_and_zero_or_four_are_refused`, `an_item_needs_its_fields_in_their_limits`, `the_merge_adds_replaces_and_retires_by_id_inside_the_block_only`(블록 밖 바이트 그대로). `cargo nextest run --locked --offline --bin moai-cli improve_plan` 8개 통과(exit 0): `improve_plan_merge_keeps_every_byte_outside_the_block` 외.
- AC-12: met — `the_line_budget_holds_at_n_and_refuses_at_n_plus_one_unless_one_trial_item_is_retired`(파일 종류별 줄 예산 N 통과, N+1 거절, `trial` 항목 하나를 은퇴시키면 통과), `the_description_budget_is_1024_characters`, 단위 `improve_plan_budgets_pass_at_n_and_refuse_at_n_plus_one`, `improve_plan_the_description_limit_is_1024_characters`. 예산: 스킬 500줄, 에이전트 파일 200줄, `description` 1,024자(32 KiB 예산은 두지 않았어요: leader 결정 노트 10802).
- AC-13: met — `a_target_without_front_matter_with_a_name_and_a_description_is_refused`, `a_rule_that_names_a_missing_path_or_a_missing_command_is_drift`, `a_secret_shaped_word_in_an_item_is_refused_and_never_printed`, `every_failing_gate_is_listed_and_the_target_is_never_written`(실패한 게이트의 이유를 모두 나열하고 `TempHome::snapshot` 이 전후 같아요), `a_hand_edited_file_shows_conflict_and_a_generated_one_unchanged`. 결과에 `writes: false`. 시험 삭제·약화는 대상 경로로만 가려요(`test_weakening`).
- AC-14: met — `the_same_input_gives_the_same_digest_in_any_folder_and_any_change_gives_another`(항목, 대상 바이트, 기준선이 각각 다른 digest 를 줘요), 단위 `improve_plan_the_digest_is_a_function_of_its_inputs_only`. 도메인 문자열 `improve-plan@1`.
- AC-15: met — `cargo nextest run --locked --offline --test improve_note_cli` 8개 통과(exit 0): `a_note_is_one_d7_line_made_when_the_folder_and_file_are_absent`, `a_note_is_appended_after_the_earlier_ones_and_improve_signals_reads_it_as_its_class`(`improve-signals` 가 `<kind>:<key>` 부류로 읽어요), `a_file_that_does_not_end_with_a_newline_gets_one_before_the_new_line`, `the_kind_the_key_the_text_and_the_observer_are_held_to_their_limits`(80 통과 81 거절, 200 통과 201 거절), `an_append_that_would_take_the_file_over_one_mebibyte_is_refused`(한도에 딱 맞으면 통과), `a_secret_shaped_word_is_written_as_redacted_in_the_key_the_text_and_the_observer`.
- AC-16: met — `a_link_or_a_special_file_on_the_way_is_refused_and_never_followed`: 실제 바이너리를 임시 프로젝트에서 돌려 `improve/` 링크, `improve/notes.jsonl` 링크와 이름 붙은 파이프, 상태 폴더 링크가 모두 거절되고 링크 대상과 그 밖의 파일이 그대로예요. 단위 `improve_note_a_link_and_a_pipe_are_refused_by_name` 외 5개(`cargo nextest run --locked --offline --bin moai-cli improve_note` 6개 통과).
- AC-17: met — `cargo nextest run --locked --offline --bin moai-cli operations_doc_matches_code help_table_names_every_command_once every_command_has_examples` 3개 통과, `cargo nextest run --locked --offline --test help_layout` 11개 통과(골든 4개를 `MOAI_HELP_GOLDEN_WRITE=1` 로 머지된 트리에서 다시 만들었어요). `the_command_is_listed_in_the_help_and_has_an_example`, `the_command_is_listed_in_the_help_and_has_its_operations_document`.
- AC-18: met — 뮤턴트 26개를 하나씩 걸고 이름 붙은 테스트를 슬롯에서 돌린 뒤 `git restore` 로 되돌렸고 마지막에 `git status --short` 가 비어 있어요. 아래 표에 요약했고 줄 단위 기록은 READY 노트에 있어요.
- AC-19: met — `cargo nextest run --locked --offline --test improve_eval_cli` 21개 통과(exit 0). `listing_prints_every_case_and_one_digest_for_the_same_bytes`(id·종류·검사 수·sha-256, 같은 바이트의 다른 폴더에서 같은 `eval_digest`, 한 바이트가 바뀌면 다른 값, `TempHome::snapshot` 전후 같음. 스냅숏은 파일 바이트와 목록을 비교해요), `an_absent_folder_lists_no_case`, `twenty_cases_list_and_decide_and_twenty_one_are_refused`.
- AC-20: met — 같은 21개 중 `a_regression_that_passed_before_and_fails_after_is_rejected_by_name`, `a_trigger_that_still_fails_is_rejected_and_every_reason_is_named`, `a_fixed_trigger_and_no_regression_is_accepted`.
- AC-21: met — `a_missing_observation_or_a_short_phase_needs_a_human_and_never_accepts`(`exit_code` 없는 실행, 두 번뿐인 단계, 통과 1·실패 1·값 빠짐 1, 전 단계도 같음; 각 경우에 회귀를 더하면 `reject`), `a_listed_case_without_results_needs_a_human`.
- AC-22: met — `tampering_with_the_evaluation_folder_blocks_before_the_results_are_read`: 아홉 가지 변조가 모두 없는 결과 파일을 줘도 `blocked` 예요. 사유 코드는 `link`·`invalid_case`·`unknown_check`·`case_too_large`·`not_a_file` 이고, 파일 바이트 변경·추가·삭제 셋은 digest 값 하나로는 서로 구분할 수 없어서 `eval_digest_differs` 를 함께 써요(사유 글에 지금 케이스 수와 digest 가 들어가요). `a_shared_id_and_a_folder_that_is_no_plain_folder_are_blocked`, `a_case_file_of_64_kib_is_read_and_one_byte_more_is_blocked`.
- AC-23: met — `cargo nextest run --locked --offline --bin moai-cli improve_eval` 5개 통과(exit 0)와 CLI 의 `three_runs_decide_and_four_are_refused`, `twenty_cases_list_and_decide_and_twenty_one_are_refused`, `a_results_file_of_another_shape_is_refused`.
- AC-24: met — 단위 `improve_eval_each_check_kind_passes_fails_and_is_undecided`(21행 표). 검사 함수 `check_run` 은 기록한 `Run` 값만 받아요.
- AC-25: met — `advice_never_changes_the_verdict_and_is_cut_and_redacted`.
- AC-26: met — `a_trigger_outside_the_folder_is_judged_and_not_part_of_the_digest`, `a_trigger_that_clashes_or_is_not_a_small_regular_file_is_refused`.
- AC-27: met — `cargo nextest run --locked --offline --bin moai-cli operations_doc_matches_code help_table_names_every_command_once every_command_has_examples` 3개 통과, `cargo nextest run --locked --offline --test help_layout` 11개 통과. 골든은 `MOAI_HELP_GOLDEN_WRITE=1` 로 다시 만들었어요(`all*` 4개만 바뀜).
- AC-28: met — 뮤턴트 35개를 Edit 으로 하나씩 걸고 이름 붙은 테스트를 슬롯에서 돌린 뒤 `git restore` 로 되돌렸어요. 모두 exit 100(테스트 1개 실패)이고 마지막에 `git status --short` 가 비어 있어요. 아래 S3 표.

| 뮤턴트 | 빨갛게 만든 테스트 | 종료 코드 |
| --- | --- | --- |
| 허용 목록의 소유 확인 제거 | `a_target_the_manifest_does_not_own_as_a_project_file_is_refused_not_allowed` | 101 |
| `prj-*` 경로 모양 확인 제거 | `a_target_in_a_test_or_the_evaluation_set_lists_both_reasons` 외 둘 | 101 |
| 시험 경로 게이트 제거 | `a_target_in_a_test_or_the_evaluation_set_lists_both_reasons` 외 하나 | 101 |
| 항목 수 확인 제거 | `one_two_or_three_items_pass_and_zero_or_four_are_refused` 외 하나 | 101 |
| 없는 경로를 `drift` 로 안 봄 | `a_rule_that_names_a_missing_path_or_a_missing_command_is_drift` | 101 |
| 없는 `moai` 명령을 `drift` 로 안 봄 | `a_rule_that_names_a_missing_path_or_a_missing_command_is_drift` | 101 |
| `secret` 게이트가 걸리지 않음 | `a_secret_shaped_word_in_an_item_is_refused_and_never_printed` 외 하나 | 101 |
| `front_matter` 게이트 제거 | `a_target_without_front_matter_with_a_name_and_a_description_is_refused` 외 둘 | 101 |
| 스킬 줄 예산 500 → 501 | 단위 `improve_plan_budgets_pass_at_n_and_refuse_at_n_plus_one` | 101 |
| 에이전트 줄 예산 200 → 201 | `the_line_budget_holds_at_n_and_refuses_at_n_plus_one_unless_one_trial_item_is_retired` | 101 |
| digest 입력에서 기준선 제거 | `the_same_input_gives_the_same_digest_in_any_folder_and_any_change_gives_another` | 101 |
| 경로 중간 폴더가 링크여도 통과 | `a_link_in_the_manifest_or_in_the_path_is_never_followed` | 101 (첫 시도는 살아남아 exit 0 이었어요: 링크를 따로 거절하던 분기는 뒤의 "파일도 폴더도 아님" 검사가 같은 링크를 같은 이유로 거절해서 있으나 마나였어요. 그 분기를 지우는 커밋 `dae647ddbb` 뒤 다시 걸었을 때 101) |
| 읽기 한도 확인 제거 | `a_target_over_the_read_limit_is_refused_by_the_size_budget` | 101 |
| 은퇴 대상이 `trial` 인지 확인 제거 | `the_merge_adds_replaces_and_retires_by_id_inside_the_block_only` | 101 |
| `description` 한도 1024 → 1025 | `the_description_budget_is_1024_characters` | 101 |
| 항목 글 한도 200 → 201 | `an_item_needs_its_fields_in_their_limits` | 101 |
| 기준선과 비교하지 않고 항상 `unchanged` | `a_hand_edited_file_shows_conflict_and_a_generated_one_unchanged` | 101 |
| `improve-note` 상태 폴더 링크 거절 제거 | `a_link_or_a_special_file_on_the_way_is_refused_and_never_followed` | 101 |
| 1 MiB 한도 `<=` → `<` | `an_append_that_would_take_the_file_over_one_mebibyte_is_refused` | 101 |
| 개행 없는 파일 뒤 개행 삽입 제거 | `a_file_that_does_not_end_with_a_newline_gets_one_before_the_new_line` | 101 |
| 비밀 가리기 제거 | `a_secret_shaped_word_is_written_as_redacted_in_the_key_the_text_and_the_observer` | 101 |
| 제어 문자 거절 제거 | `the_kind_the_key_the_text_and_the_observer_are_held_to_their_limits` | 101 |
| key 한도 80 → 81 | `the_kind_the_key_the_text_and_the_observer_are_held_to_their_limits` | 101 |
| text 한도 200 → 201 | `the_kind_the_key_the_text_and_the_observer_are_held_to_their_limits` | 101 |
| 폴더 링크 사전 거절 분기 끔 | `a_link_or_a_special_file_on_the_way_is_refused_and_never_followed` | 101 |
| `O_NOFOLLOW` 제거 | 단위 `improve_note_a_link_and_a_pipe_are_refused_by_name` | 101 |

알려진 한계와 알려 둘 것: 변이를 걸지 않은 테스트는 단순 성공 경로와 도움말·운영 문서 목록 테스트예요(가드가 아니에요). `improve-note` 의 `kind` 허용 목록과 `by` 한도는 같은 테스트(`the_kind_the_key_the_text_and_the_observer_are_held_to_their_limits`)가 지키지만 이 둘만 따로 변이를 걸지는 않았어요. 뮤턴트 9 는 통합 테스트 대상을 걸지 않고 단위 테스트로만 확인했어요. `source` 신호 id 는 모양(1~120자, 한 줄)만 검사하고 장부에 있는지는 보지 않아요. SPEC 개정 2 의 `generation-plan` 미리보기 말은 구현하지 않았고 매니페스트의 `owned_files` 로만 대상을 가려요(매니페스트가 정본이라서요). Windows·Linux 는 `not_run`(두 테스트 대상이 unix 전용이에요).

조각 S3 에서 정한 해석(개정 3 의 D13~D18 안):

- 파일 변경·추가·삭제는 `eval_digest_differs` 하나예요. 입력이 digest 값 하나뿐이라서요.
- 결과 없이 목록만 볼 때 폴더가 믿을 수 없는 상태면 판정이 없으므로 `blocked` 가 아니라 `invalid_input` 거절이에요.
- `blocked` 출력에는 결과를 읽지 않았으므로 케이스 결과와 `plan_digest` 가 없어요.
- 트리거는 후 단계 통과를 요구해서, 미정이거나 결과가 없으면 `reject` 예요(REQ-39 의 "does not pass after"). 폴더의 `kind:"trigger"` 케이스도 같은 규칙이고, `--trigger` 파일은 `kind` 값과 무관하게 트리거예요.
- 전에도 실패한 `regression` 케이스는 회귀가 아니라서 `reject` 는 아니지만, 후에도 실패하면 `needs_human`(`still_failing`)이에요. REQ-41 의 "none failed" 를 "후에 실패한 것이 없음"으로 읽었어요. 판정한 케이스가 0개면 `needs_human`(`no_case`)이에요. 두 경우는 첫 GREEN 에서 `accept` 였고 자체 점검에서 고쳤어요(테스트 `nothing_judged_or_a_case_still_failing_is_never_accepted`, 고치기 전 실패 확인).
- `--trigger` 는 폴더 판정보다 먼저 읽어서, 잘못된 트리거는 `blocked` 보다 먼저 거절돼요.

| S3 뮤턴트 | 빨갛게 만든 테스트 | 종료 코드 |
| --- | --- | --- |
| 회귀 게이트 끔 | `a_regression_that_passed_before_and_fails_after_is_rejected_by_name` | 100 |
| 트리거 미통과 게이트 끔 | `a_trigger_that_still_fails_is_rejected_and_every_reason_is_named` | 100 |
| 값 없는 검사를 통과로 봄 | 단위 `improve_eval_each_check_kind_passes_fails_and_is_undecided` | 100 |
| 값 빠짐을 `needs_human` 에서 뺌 | `a_missing_observation_or_a_short_phase_needs_a_human_and_never_accepts` | 100 |
| digest 비교 끔 | `tampering_with_the_evaluation_folder_blocks_before_the_results_are_read` | 100 |
| 폴더 링크 거절 끔 | `tampering_with_the_evaluation_folder_blocks_before_the_results_are_read` | 100 |
| 케이스 링크 거절 끔 | `tampering_with_the_evaluation_folder_blocks_before_the_results_are_read` | 100 |
| `O_NOFOLLOW` 제거 | `a_trigger_that_clashes_or_is_not_a_small_regular_file_is_refused` | 100 |
| 잘못된 케이스를 조용히 건너뜀 | `tampering_with_the_evaluation_folder_blocks_before_the_results_are_read` | 100 |
| 모르는 검사 종류를 `invalid_case` 로 | `tampering_with_the_evaluation_folder_blocks_before_the_results_are_read` | 100 |
| id 중복 허용 | `a_shared_id_and_a_folder_that_is_no_plain_folder_are_blocked` | 100 |
| 크기 상한 N+1 | `a_case_file_of_64_kib_is_read_and_one_byte_more_is_blocked` | 100 |
| 실행 상한 3 → 4 | `three_runs_decide_and_four_are_refused` | 100 |
| 실행 상한 3 → 2 | `three_runs_decide_and_four_are_refused` | 100 |
| 케이스 상한 20 → 21 | `twenty_cases_list_and_decide_and_twenty_one_are_refused` | 100 |
| 케이스 상한 20 → 19 | `twenty_cases_list_and_decide_and_twenty_one_are_refused` | 100 |
| 한 번 통과를 다수로 봄 | `three_runs_decide_and_four_are_refused` | 100 |
| 광고가 판정을 바꿈 | `advice_never_changes_the_verdict_and_is_cut_and_redacted` | 100 |
| 광고 비밀 가리기 끔 | `advice_never_changes_the_verdict_and_is_cut_and_redacted` | 100 |
| 광고 자르기 200 → 201 | `advice_never_changes_the_verdict_and_is_cut_and_redacted` | 100 |
| 트리거 id 충돌 허용 | `a_trigger_that_clashes_or_is_not_a_small_regular_file_is_refused` | 100 |
| 목록에 없는 결과 케이스 허용 | `a_results_file_of_another_shape_is_refused` | 100 |
| 결과의 같은 id 두 번 허용 | `a_results_file_of_another_shape_is_refused` | 100 |
| 출력 줄 상한 200 → 201 | `a_results_file_past_a_limit_is_refused` | 100 |
| 검사 경로의 `..` 허용 | 단위 `improve_eval_a_case_of_another_shape_is_named_for_what_it_is` | 100 |
| 목록 모드의 깨진 폴더를 `blocked` 로 답함 | `a_shared_id_and_a_folder_that_is_no_plain_folder_are_blocked` | 100 |
| 폴더 자리의 파일 허용 | `a_shared_id_and_a_folder_that_is_no_plain_folder_are_blocked` | 100 |
| 일반 파일 확인 끔 | `a_trigger_that_clashes_or_is_not_a_small_regular_file_is_refused` | 100 |
| `plan_digest` 형식 확인 끔 | `a_results_file_of_another_shape_is_refused` | 100 |
| 결과의 모르는 필드 허용 | `a_results_file_of_another_shape_is_refused` | 100 |
| 결과 파일 상한 4 MiB → 8 MiB | `a_results_file_past_a_limit_is_refused` | 100 |
| 3번이 아닌 단계도 결정 | `a_missing_observation_or_a_short_phase_needs_a_human_and_never_accepts` | 100 |
| 폴더의 트리거 케이스를 회귀로 판정 | `a_folder_case_of_the_trigger_kind_is_judged_as_a_trigger` | 100 |
| 케이스 0개를 통과로 봄 | `nothing_judged_or_a_case_still_failing_is_never_accepted` | 100 |
| 후에도 실패한 회귀 케이스를 통과로 봄 | `nothing_judged_or_a_case_still_failing_is_never_accepted` | 100 |

S3 의 알려진 한계: 실행 결과의 재생(모델 실행)은 이 조각의 범위가 아니라서 `not_run` 이에요(S4 의 워크플로 몫). 비UTF-8 파일 이름 케이스는 macOS 에서 만들 수 없어 테스트가 없어요. Windows·Linux 는 `not_run`(CLI 테스트가 unix 전용이에요).

### 개정 5(조각 S4)의 결과

개정 4 가 더한 REQ-19~REQ-23 과 AC-29~AC-34 를 구현한 결과예요(2026-12-02 기록). 브랜치는 `spec/self-improvement-loop-20261121-apply` 이고 경계 표의 쓰는 곳을 그대로 따랐어요: 새 `src/ops/improve_apply.rs`·`src/ops/improve_revert.rs`, `skills/moai/workflows/improve.md` 와 IMPROVE 루트, `src/agents.rs` 의 `moai-lessons` 예외, 연산 문서 조각 둘.

단계: RED 커밋 `e279599a0f`(테스트 여섯 개 모두 예상된 RED — 명령이 아직 없어요. 이 브랜치 이름에서는 `moai tdd` 의 RED 기록이 만들어지지 않았고 거절은 노트 12329 에 기록했어요. 그래서 레인이 RED-먼저 규칙을 손으로 지켰고 테스트는 GREEN 까지 그대로 얼려 두었어요), GREEN 커밋 `70015a4c13`(`src/ops/improve_apply.rs`·`src/ops/improve_revert.rs`, `src/ops/improve_plan.rs` 의 공개를 넓혀 `improve_plan::merge` 등을 함께 씀, `src/agents.rs` 예외; 여섯 중 다섯이 통과했고 워크플로 스캔은 연결을 기다렸어요), 연결 커밋 `476102d331`(워크플로 `skills/moai/workflows/improve.md` 가 루프의 네 명령을 이름 부르고, routes.json 의 IMPROVE 루트와 SKILL.md 의 루트 낱말, 루트 숨김 Diagnose help 행 둘과 예시, 연산 문서 조각 둘, `reads-improve-workflow` 스캔 등록, 소스 매니페스트 origin — 라우트 수 검사는 열 개를 세고, 이 커밋 뒤 워크플로 스캔이 통과했어요), 레지스트리·골든 커밋 `8650a14160`(도움말 골든에 두 행을 반영하고 스캔 등록을 네 reader 규칙 파일을 모두 이름 부르는 정렬된 `test_targets` 모양으로 마무리 — 평범한 `--test` 셋은 거절된 모양이었어요), 보안 수리 커밋 `d8edf27457`(커밋 리뷰의 다섯 finding: 저장된 계획마다 계획 쪽 게이트를 다시 돌리고 다시 계산한 plan digest 가 미리본 항목들을 묶음, 재생 면제는 제안 단위이고 로그 줄의 `kind` 가 `apply` 일 때만, apply-log 줄은 대상 게시 직후에 남기고 ledger 줄은 마지막에, 더해진 줄 수는 대상 실측으로 세고 계획의 `new_lines` 는 일관성 검사로 격하, 대상 철자의 정규형(`./`·`//`·끝 `/` 없음) 강제), 핀 고정 커밋 `093e95c6a5`(REQ-23 핀의 count-2 가 테스트 자신의 필터 줄에도 맞아 뮤턴트가 살아남았어요 — 핀을 `src/agents.rs` 의 규칙 문장과 그 뒤 예외 문장 자체에 고정한 뒤 같은 뮤턴트를 다시 걸어 exit 100 이었어요), 개정 5 커밋 `723f535c85`(AC-34 verify 를 고쳤어요: `moai-cli` → `moai` 로 바꾸고 빠진 두 번째 `--test` 를 더함. verify 명령은 승인 digest 가 덮는 밖이라 개정 4 승인이 그대로 유효하고, 적힌 그대로의 명령 거절 두 번과 고친 명령의 통과를 모두 기록했어요).

count 는 그 AC 의 verify 명령을 모두 합친 통과 테스트 수예요.

- AC-29: met, 1
- AC-30: met, 1
- AC-31: met, 1
- AC-32: met, 1
- AC-33: met, 2
- AC-34: met, 92

- 전체 파일 실행(최종 상태): `cargo nextest run --locked --offline --no-fail-fast --test improve_apply_cli --test improve_plan_cli --test improve_note_cli --test improve_eval_cli --test improve_signals_cli --test next_flow_skill_scan --test source_manifest_facts --test repo_scans_table --test help_layout --test skill_entry_order --bin moai operations_doc_matches_code help_table_names_every_command_once every_command_has_examples`. 첫 시도는 뒤에 붙은 위치 인자 필터가 고른 대상을 테스트 3개로 좁혔어요(명령 모양 실수라 나눠서 고쳤어요). 고친 실행에서 `--test` 열 대상은 201개 중 200 통과·1 실패였고 그 실패는 `repo_scans_table` 의 규칙 모양 테스트로, 네 reader 규칙 파일을 모두 이름 부르자 통과했어요. 그 뒤 네 스위트 128개가 모두 통과했어요. AC-29~AC-33 의 이름 붙은 테스트는 그 실행 안에서 모두 PASS 였어요.
- AC-29: `apply_needs_digest_permission_and_pick_and_writes_the_ledger_line` — 세 입력 게이트는 파일을 읽기 전에 보고, `improve.apply` 영수증(before 바이트)과 `improve/ledger.jsonl` 의 결정 기록 줄을 남겨요.
- AC-30: `a_stale_digest_or_drifted_target_refuses_and_writes_nothing` — 낡은 digest 와 드리프트(등급 A `stale_plan`, 등급 B `conflict`), 권한 거절 모두 아무것도 쓰지 않아요(TempHome 스냅샷이 같아요).
- AC-31: `revert_restores_receipt_bytes_and_skips_a_human_edited_file` — `apply::recover` 가 역순으로 되돌리고, 사람이 고친 파일은 `user_changed_since_apply` 로 건너뛰며, created 파일은 다시 사라져요.
- AC-32: `rate_limits_hold_at_n_and_refuse_at_n_plus_one` — 하루 한 round, round 의 제안 3, 제안의 항목 3, 더한 줄 20, 같은 파일 7일, 재생 하루 24 에서 N 은 통과하고 N+1 은 거절이고, 적용된 새 항목은 `status: trial` 로 시작해요.
- AC-33: `the_managed_block_is_the_only_changed_region_and_a_human_edit_conflicts` 와 lib 다리 `cargo nextest run --locked --offline --lib -E 'test(the_moai_lessons_block_is_the_named_exception)'`(PASS) — 핀은 `src/agents.rs` 의 규칙 문장과 그 뒤 예외 문장 자체에 고정돼요.
- AC-34: 고친 verify 의 세 명령이 모두 exit 0 이에요 — `the_workflow_names_commands_that_exist` 1개, `--bin moai` 위치 필터 3개(`operations_doc_matches_code`·`help_table_names_every_command_once`·`every_command_has_examples`), `next_flow_skill_scan`·`source_manifest_facts` 88개(1+3+88=92). 적힌 그대로의 개정 4 명령은 두 번 실패했어요(`moai-cli` 이름이라 cargo 101, `--test` 하나가 빠져 nextest exit 4 빈 필터).
- 가드 뮤턴트(헤드 `8650a14160` 의 슬롯 실행): exit 100 열둘 — `--picked` 게이트 제거, 권한 게이트 제거, 결정 기록 줄의 `decider` 필드 누락, plan-digest 비교 생략, `old_sha256` 드리프트 생략, `apply::recover` 없이 되돌리기를 조작, 하루 round 1→2, 제안 3→4, 항목 3→4, 더한 줄 20→21, 재생 한도 24→25, (핀 고정 뒤 다시 걸음) REQ-23 문서 문장에서 `moai-lessons` 제거 → lib 핀 exit 100.
- 살아남은 뮤턴트(exit 0, 이유): `old_sha256` 드리프트 생략 — 병합 바이트의 `new_sha256` 검사가 같은 사례를 거절해요. 재계산 digest 생략 — 게이트 (b)(`--plan-digest` 가 첫 계획의 `plan_digest` 와 같은지)와 드리프트 검사가 AC-30 사례를 잡고, 고정 digest 가 내용과 어긋난 계획을 위조하는 테스트는 아직 없어요(후보 테스트). apply-log 줄의 `kind` 를 apply 에서 `reverted` 로 바꾸는 변이 — 새로 시작한 세계는 apply 가 방금 남긴 줄을 다시 읽지 않아요. 7일 규칙의 `>=`→`>` 뒤집기 — 픽스처가 6일과 8일 자리에만 서요. 등급 B 블록 밖 검사 제거 — 사람 편집을 드리프트 검사가 먼저 잡아요.
- 설계상 걸지 않은 둘: `user_changed_since_apply` 건너뜀은 `apply::recover`(이 조각의 쓰기 범위 밖)에 살고, 워크플로 스캔은 코드 변이가 없어요.
- `cargo fmt --all` exit 0, `cargo clippy --all-targets --offline --locked -- -D warnings` exit 0(최종 상태).
- 카드 기준 1(pick 으로 막은 적용·영수증 바이트 그대로의 되돌리기·REQ-22 한도·digest 경계를 테스트로 증명)은 AC-29~AC-34 의 증거가 함께 맡아요.

- 확인하지 않은 것: 실제 claude 세션을 통한 워크플로 재생, Windows·Linux(CLI 테스트가 unix 전용이에요), 등급 B 계획의 생산 명령(`improve-plan` 은 등급 B 를 아직 거절해요 — apply 쪽 처리로 이 조각은 계획 JSON 을 받고, 생산은 후속이에요), apply-log 재생 판정이 되돌리기 뒤 재적용을 어떻게 세는지의 장기 관찰.
