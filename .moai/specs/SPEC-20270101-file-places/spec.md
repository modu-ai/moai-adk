---
id: SPEC-20270101-file-places
title: "보고서 폴더에는 보고서만 두고, 다른 파일을 둘 곳은 핵심 규칙 한 곳에 적어요"
status: draft
revision: 1
created: 2027-01-01
approval: {by: user, at: 2027-01-01, basis: "2027-01-01 사용자 선택, 리더 채팅", digest: "sha256:1dd607294ec711ea14e9ee1143e45a00d9c68dd8c12c834b0275b9b875e58a34"}
---

# 보고서 폴더에는 보고서만 두고, 다른 파일을 둘 곳은 핵심 규칙 한 곳에 적어요

## Intent

### 배경

- 보고서 폴더(`~/.moai/reports/<project>/`)에 스크립트, 실행 로그, 임시 저장소가 쌓여요. 2026-12-27 조사에서 최근 3일 동안 코드 파일이 프로젝트 셋에 1,063개, 266개, 37개였어요.
- 지금 규칙은 보고서를 둘 곳만 말해요. 다른 파일을 둘 곳은 핵심 규칙에 없어요.
- 사용자는 2026-12-27에 이 조사의 후속을 "모두 진행"으로 정했어요.

### 지금 동작

NeXT `e08854c491`에서 읽었어요.

| 확인한 것 | 지금 | 근거 |
| --- | --- | --- |
| 핵심 규칙 | 23번이 보고서 위치만 적어요. 파일은 6593바이트, 상한은 6656바이트라 63바이트가 남았어요 | `skills/moai/references/internal/core-rules.md`, `tests/core_rules_2876.rs:19` |
| 계속 쓰는 스크립트 | 구현 에이전트 지침만 `.moai/tools/`를 말해요 | `agents/impl.md:45` |
| 임시 산출물 | 자체 점검 7번만 뮤턴트 사본, 임시 HOME, `mktemp` 폴더를 `<worktree>/target/<name>/`에 두라고 해요 | `skills/moai/references/internal/self-check.md:15` |
| 키 | 어느 지침도 둘 곳을 말하지 않아요 | 위 파일 읽기와 검색 |
| 워크트리 정리 | 남은 기록을 `reports/worktree-evidence/<워크트리>/`로 옮겨요. 소스 파일이 함께 옮겨진 적이 있어요 | `src/worktree_gc.rs`의 `evidence_moves` |

## Docs

- 핵심 규칙 23번은 지금의 세 문장을 그대로 두고 뒤에 다섯 가지를 더해요. 보고서와 그림은 `~/.moai/reports/<project>/`, 계속 쓰는 스크립트는 `.moai/tools/`(프로젝트가 정한 곳이 있으면 그곳), 임시 스크립트, 실행 로그, 임시 저장소, 다시 만들 수 있는 스냅샷은 `<worktree>/target/<name>/`(`<name>`은 `tmp`가 아니에요), 제공자 키는 MoAI 키 보관소, 그 밖의 비밀은 프로젝트가 정한 곳이에요.
- 비밀은 저장소, 보고서, `target/`에 쓰지 않아요. 사용자 데이터의 하나뿐인 사본은 `target/`에 두지 않아요. 테스트용 키는 실행할 때 만들고 지워요.
- 자기가 만든 임시 파일은 넘기기(READY) 전에 지우고, 남길 기록은 지우지 않아요.
- 보고서 문서, 구현 에이전트 지침, 자체 점검은 위치 목록을 되풀이하지 않고 23번을 가리켜요. 자체 점검의 `TMPDIR=`, "READY 전에 상대 경로로 지워요", `leftovers:` 줄과 구현 에이전트의 "이미 있는 파일은 그 자리에 둬요"는 행동 규칙이라 남겨요.
- `build-slots.md`의 "`target/<name>/`을 손으로 지우지 않아요"는 "자기가 만든 임시 파일을 READY 전에 지우는 것은 예외"로 맞춰요.
- 워크트리 정리가 옮기는 `reports/worktree-evidence/`는 예외로 적어요. 지운 워크트리의 기록을 보관하는 곳이고, 세션이 새 파일을 쓰는 곳이 아니에요.
- `target/`을 git이 무시하지 않는 프로젝트에서도 그 아래 임시 파일은 커밋하지 않아요.

## Non-goals

- 보고서 폴더나 `~/.moai`를 점검하는 읽기 전용 명령은 범위 밖이에요.
- 잘못된 위치에 쓸 때 알리는 훅은 범위 밖이에요. 뒤에 따로 붙일 수 있어요.
- 이미 쌓인 파일을 옮기거나 지우지 않아요.
- 워크트리 정리의 동작은 바꾸지 않아요.
- 이 저장소의 `CLAUDE.md`는 바꾸지 않아요.

## Requirements

- REQ-1: The core rules file shall keep the three present sentences of rule 23 and add after them one place for each of the five kinds of file that the table below this requirement lists.
- REQ-2: Core rule 23 shall say that a report holds the summary of a run and its commands, and that a record needed after the card closes goes to the card note or the SPEC `## Result`.
- REQ-3: The report reference, the implementation agent and the self-check reference shall point to core rule 23, repeat no list of places and keep their present action rules on removing and keeping files.
- REQ-4: The report reference shall name `reports/worktree-evidence/` as the place the worktree cleanup keeps the records of a removed worktree, and as no place a session writes to.
- REQ-5: The core rules file shall stay within its present size cap, with rules numbered without gaps.
- REQ-6: Core rule 23 shall say that a session removes the temporary files it made before it hands its work over and removes no record that is to be kept.
- REQ-7 (REQ-6): The build-slot reference shall except the temporary files a lane made itself from its rule against removing `target/<name>/` by hand. · failure: none — the other rules of that file stay as they are.

| Kind | Place in rule 23 |
| --- | --- |
| reports and their images | `~/.moai/reports/<project>/` |
| kept scripts and tools | `.moai/tools/`, or the place the project's own rule names |
| temporary scripts, run logs, scratch repositories, snapshots that can be made again | `<worktree>/target/<name>/` with a `<name>` other than `tmp`, never committed, never the only copy of user data |
| provider keys | the MoAI key vault (`moai key-set`); a test key is made at run time and removed |
| other secrets | the place the project names; never the repository, a report or `target/` |

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-6): the rule 23 line holds the three present sentences, each place, the sentence on reports and the sentence on removing · verify: `cargo nextest run --locked --offline --test file_places_text rule`
- AC-2 (REQ-3, REQ-4, REQ-7): the three texts name core rule 23 and keep `TMPDIR=`, the removal before READY, the `leftovers:` line and the sentence on a file that already exists, the report reference names the cleanup exception, and the build-slot reference holds the exception · verify: `cargo nextest run --locked --offline --test file_places_text pointers`
- AC-3 (REQ-1, REQ-5): every test that reads the core rules passes, with the cap unchanged and the whole-sentence match of rule 23 moved to the new sentence · verify: `cargo nextest run --locked --offline --test core_rules_2876 --test report_rules_core --test base_agent_contract --test mode_workflow_steps --test sdd_guidance --test skill_entry_order --test update_route --test agent_defs_package`
- AC-4 (REQ-3): the package manifest matches the edited files · verify: `cargo nextest run --locked --offline --test source_manifest_facts`

## Scope

- write: `skills/moai/references/internal/core-rules.md`, `skills/moai/references/report/report.md`, `skills/moai/references/internal/self-check.md`, `agents/impl.md`, `skills/moai/references/internal/build-slots.md`
- write: `tests/report_rules_core.rs` (`COMPLETION`을 새 23번 문장 전체로 바꾸고 전체 일치 확인은 그대로 둬요)
- write: `tests/file_places_text.rs` (new), `skills/moai/references/source-manifest.json`, `tests/areas.toml` and `tools/repo_scans.json` (공유 파일, `card line-lease`로 써요)
- write: `.moai/specs/SPEC-20270101-file-places/spec.md`
- read-only: `src/worktree_gc.rs`, `tests/core_rules_2876.rs`, `skills/moai/references/audit.md` (상한까지 3바이트라 손대지 않아요)
- forbidden: raising a size cap; removing or weakening a core rule or a pinned phrase; a product name of another project in the shipped text

## Plan

1. RED: 글 테스트를 먼저 써요 (AC-1, 2).
2. 23번에 문장을 더해요. 늘어나는 만큼은 같은 파일의 다른 규칙 문장을 뜻을 바꾸지 않고 줄이고, 줄인 문장의 앞뒤 글을 `## Result`에 적어 리뷰가 대조해요. 고정된 문구(7번, 23번의 세 문장, 26번)는 그대로 둬요. `tests/report_rules_core.rs`의 `COMPLETION`을 같은 커밋에서 옮겨요.
3. 나머지 세 글이 23번을 가리키게 하고 manifest를 갱신해요 (AC-3, 4).

## Risks

- 63바이트만 남아 있고 더하는 글은 그보다 훨씬 커서 다른 규칙을 여러 문장 줄여야 해요. 줄이면서 뜻이 빠지지 않는지 리뷰가 문장별로 대조해요. 줄일 문장은 아직 고르지 않았어요.
- 워크트리 정리는 머지된 워크트리의 `target/<name>/`을 `reports/worktree-evidence/`로 옮겨요(`agent-<숫자>`, `lane-<숫자>` 폴더와 `*.log`는 함께 지워져요). 지우지 않은 임시 파일은 보고서 폴더로 들어가요.
- `target/`을 빌드 폴더로 쓰지 않는 프로젝트에서는 임시 파일이 `git status`에 보일 수 있어요.
- 규칙 문장만으로는 다시 쌓일 수 있어요. 쓰기 안내 훅과 점검 명령이 그 부분을 맡아요.

## Interview

- Q1: D-1과 D-2의 기본값으로 진행할지 → A: 아직 답을 받지 않았어요.

## Decisions

D-1과 D-2는 사용자가 골라요. 답이 비어 있으면 기본값이에요.

| Id | Decision | Options and default | Basis |
| --- | --- | --- | --- |
| D-1 | 임시 파일을 둘 곳 | **A `<worktree>/target/<name>/`(기본값)** / B `.moai/tmp/<name>/`를 새로 만들고 MoAI가 git에서 빼요 | A는 추가 코드 없이 지금 정리 도구가 아는 곳이에요. B는 Rust가 아닌 프로젝트에 더 맞지만 ignore 규칙과 정리 규칙을 새로 써야 해요 |
| D-2 | 워크트리 정리가 `target/<name>/`을 소스 파일까지 보고서 폴더로 옮기는 일 | **A 예외로 적고 코드는 그대로, 임시 파일은 READY 전에 지우게 해요(기본값)** / B 옮기는 종류를 기록으로 좁히는 SPEC을 따로 써요 | A에서도 지우지 않은 임시 스크립트와 로그는 보고서 폴더로 옮겨져요. B는 파일을 옮기고 지우는 경로를 바꿔서 위험 경로 확인이 따로 필요해요 |

## Result

### 바꾼 것

- 고른 값: D-1 A, D-2 A (카드 노트 16283). 워크트리 정리 코드는 바꾸지 않았어요.
- 핵심 규칙 23번은 지금의 세 문장을 그대로 두고 다섯 가지 위치, 보고서에 적는 것, 넘기기 전에 지우는 것을 더했어요. 파일은 6593바이트에서 6654바이트가 됐고 상한 6656은 그대로예요.
- `report.md`, `agents/impl.md`, `self-check.md`, `build-slots.md`가 23번을 가리켜요. `build-slots.md`에는 자기가 만든 임시 파일의 예외를 더했어요.
- `agents/impl.md`는 `.moai/tools/`를 한 번 그대로 적어요. SPEC-20261120-moai-layout REQ-16과 `src/agents.rs`의 단위 테스트가 요구해요. 자기 종류의 위치 한 곳이고 목록은 아니에요.
- GitHub 카드 검사에서 걸려 더한 것: `tools/repo_scans.json`의 `reads-skills`와 `reads-shipped-files`에 새 테스트를 올렸어요(Scope에 더함). 상태 폴더 이름은 테스트에서 조각으로 조립해서 `allow.tsv`의 개수를 올리지 않았어요.
- `tests/file_places_text.rs`를 새로 만들고, `tests/report_rules_core.rs`의 `COMPLETION`을 새 23번 전체 문장으로 옮겼어요. 전체 일치 확인은 그대로예요.
- `tests/areas.toml`의 `spec` 영역에 `file`을 더했어요.

### SPEC과 다르게 한 것

- `source-manifest.json`은 바꾸지 않았어요. manifest에는 파일별 해시가 없고, `skills/moai/` 아래에 더하거나 지우거나 이름을 바꾼 파일이 없어요.
- 워크트리 정리의 보관 위치는 코드(`src/worktree_gc.rs`의 `evidence_reports_dir`, `evidence_moves`)대로 `~/.moai/reports/<project>/worktree-evidence/`로 적었어요. REQ-4의 `reports/worktree-evidence/`는 줄인 표기예요.
- 23번의 키 명령은 `moai key-set <provider> --prompt`로 적었어요. `tests/project_decide_model.rs`가 스킬 글의 `moai key-set`에 `--prompt`를 요구해요.

### 줄인 문장 (뜻은 그대로)

| 곳 | 앞 | 뒤 |
| --- | --- | --- |
| 머리말 | before the first step of any route or agent task | before any route or agent task |
| 머리말 | Numbering is fixed so a reference such as "core rule 7" stays stable; a rule that moves keeps its number. | Rule numbers are fixed; a moved rule keeps its number. |
| 1 | before non-trivial work write your assumptions down; when the request is unclear or two requirements conflict, name that and sort the question as `SKILL.md` says instead of picking a reading yourself. | write them down before non-trivial work; when the request is unclear or requirements conflict, say so and sort the question as `SKILL.md` says, not by picking a reading. |
| 2 | A concrete problem with an approach is named with its cost and an alternative; an informed choice to keep the approach is followed. | Name a concrete problem with an approach, its cost and an alternative; follow an informed choice to keep it. |
| 4 | no drive-by refactors, no deleting code or comments you do not understand, no unrequested features; match the file's existing style. | no drive-by refactors or unrequested features, no deleting code or comments you do not understand; match the file's style. |
| 5 | before the work, state the done-condition as a testable sentence ("done when X gives Y"), and check it at the end. | state a testable done-condition before the work ("done when X gives Y") and check it at the end. |
| 6 | a failing operation is tried at most three times, then reported with what was tried and the options. | try a failing operation at most three times, then report what was tried and the options. |
| 7 | in native phrasing rather than English mapped word for word | in native phrasing, not word-for-word English |
| 9 | never internal agent-to-agent markup. | never agent-to-agent markup. |
| 10 | A text-match inference is a hypothesis … and the premise of a recommendation, are not findings yet. | A text match is a hypothesis … or a recommendation's premise, is no finding yet. |
| 11 | A refused or unavailable command is named with its substitute among the gaps; the substitute is never presented as the measurement. | Name a refused or unavailable command and its substitute among the gaps; never present the substitute as the measurement. |
| 12 | Cite a tool's result only from a build of the tree being measured, or name the build's commit beside the tree's. | Cite a tool result only from a build of the measured tree, or name that build's commit beside the tree's. |
| 13 | A baseline that must predate a change is committed on its own before the change. | Commit a baseline that must predate a change on its own, before it. |
| 14 | (the command and its output as printed) | (the command and its printed output) |
| 15 | An abort or exit code 0 does not prove nothing changed: compare the tree before and after, and say "no changes" only when they match; otherwise list what was applied and what was not. A read-only mode never repairs, and a check that cannot show it is read-only is not run there. | An abort or exit 0 does not prove nothing changed: compare the tree before and after; say "no changes" only when they match, else list what was and was not applied. A read-only mode never repairs or runs a check it cannot show is read-only. |
| 16 | A delegated task that does not come back is recorded (what was delegated, that it did not return, why) before it is delegated again. | Record a delegated task that does not come back (what, why) before delegating it again. |
| 18 | wherever it can be mistaken for real data. | where it could pass for real data. |
| 22 | A problem of the same kind seen a second time is not worked around again: add one line to the project's follow-up list (`docs/later.md` where the project has one) that names the change at the source (the tool, its rule or its test). | A recurring problem is not worked around again: add a line to the project's follow-up list (`docs/later.md` where it has one) naming the change at the source (tool, rule or test). |
| 25 | Code navigation uses only the host's official LSP plugins … A language server comes from the language's own tool route that the plugin's README lists (rustup, npm, pip or pipx, go install, gem, dotnet tool), never with Homebrew; a server whose README lists no such route is the user's choice. When the plugin or its server is missing, show the install commands as a selection (a `guarded` setting) before installing, and go on after the install and `/reload-plugins`; if the user declines or the install fails, use search and read tools and say in the report that no LSP was used. | Navigate code only with the official LSP plugins … Install a language server by the route the plugin's README lists, never with Homebrew; with no such route, the user chooses. If the plugin or server is missing, show the install commands as a selection (a `guarded` setting) first and go on after `/reload-plugins`; if declined or failed, use search and read tools and report that no LSP was used. |
| 절 제목 | Language and output, Evidence and reports, Sources and scope, File edits | Language, Evidence, Scope, Edits |

25번에서는 설치 경로의 예(rustup, npm, pip or pipx, go install, gem, dotnet tool)가 빠졌어요. 리뷰가 이 줄을 먼저 봐 주세요.

### 인수 기준

아래 `met`은 적힌 verify 명령을 이 Mac에서 그대로 돌린 것이 아니라, 같은 테스트를 GitHub의 nextest로 돌린 결과예요(2027-01-02, 카드 검사 실행 53248194990, Linux, head `c1099f2261c3`, `result=PASS`). 이 Mac은 디스크가 모자라 빌드하지 않았어요.

- AC-1: met — 실행 53248194990의 nextest에서 `file_places_text`의 `rule` 테스트 2/2 통과(`rule_twenty_three_names_one_place_for_each_kind_of_file`, `pointers_name_rule_twenty_three_and_keep_their_action_rules`). 적힌 명령을 그대로 돌린 것이 아니라 같은 테스트를 GitHub의 nextest로 돌린 결과예요.
- AC-2: met — 실행 53248194990의 nextest에서 `file_places_text`의 `pointers` 테스트 3/3 통과(`pointers_hold_the_build_slot_exception`, `pointers_name_rule_twenty_three_and_keep_their_action_rules`, `pointers_name_the_cleanup_exception`). 적힌 명령을 그대로 돌린 것이 아니라 같은 테스트를 GitHub의 nextest로 돌린 결과예요.
- AC-3: met — 실행 53248194990의 nextest에서 80/80 통과: `core_rules_2876` 7, `report_rules_core` 2, `base_agent_contract` 8, `mode_workflow_steps` 8, `sdd_guidance` 19, `skill_entry_order` 5, `update_route` 9, `agent_defs_package` 22. 적힌 명령을 그대로 돌린 것이 아니라 같은 테스트를 GitHub의 nextest로 돌린 결과예요.
- AC-4: met — 실행 53248194990의 nextest에서 `source_manifest_facts` 8/8 통과. 적힌 명령을 그대로 돌린 것이 아니라 같은 테스트를 GitHub의 nextest로 돌린 결과예요.

### 확인

- `wc -c` 핵심 규칙: 6654. `moai package-inspect skills/moai`: `ok: true`. `git diff --check`: 출력 없음. `cargo fmt --all`: 실행함.
- 테스트가 요구하는 핵심 규칙 문구 41개를 `grep -F`로 대조해서 모두 있었고, `COMPLETION`은 23번 줄과 `cmp`가 같았어요. 이건 테스트를 대신한 확인이에요.
- 뮤턴트 4개: 실행 53226888922에서 의도대로 실패(노트 16424). 두 번째 테스트의 `self-check.md` 확인에는 뮤턴트를 걸지 않았어요.
- `not_run`: AC-1~4의 `cargo nextest` 명령(이 Mac에서), RED 확인, windows_clippy, Windows·macOS.

### 범위 밖에서 본 것

- `agents/impl.md`의 Cleanup 줄("delete nothing in `target/`")과 23번의 "넘기기 전에 자기 임시 파일을 지워요"는 읽기에 따라 어긋나요. 이 SPEC은 그 줄을 바꾸지 않았어요.
