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
- write: `tests/file_places_text.rs` (new), `skills/moai/references/source-manifest.json` and `tests/areas.toml` (공유 파일, `card line-lease`로 써요)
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
