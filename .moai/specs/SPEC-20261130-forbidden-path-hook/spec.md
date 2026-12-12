---
id: SPEC-20261130-forbidden-path-hook
title: "금지 경로 패턴에 닿는 도구 호출을 PreToolUse 훅으로 거부해요"
status: approved
revision: 1
created: 2026-11-30
approval:
  by: user
  at: 2026-11-30
  basis: "리더 결정 노트 11620: 승인 질문 '… SPEC(SPEC-20261130-forbidden-path-hook, head d7d71dc9e6, digest sha256:ed015251e097…)을 승인할까요?' 에 사용자 답 '승인 (추천)'. 선택지 설명: '고르신 네 가지와 위 기본값(D-1~D-12)으로 이 SPEC을 승인하고 구현을 시작해요. SPEC은 하나로 두고 나누지 않아요'"
  digest: "sha256:ed015251e097fa4c442776a65632c71598270377d42d240636a8645f52c90539"
---

# 금지 경로 패턴에 닿는 도구 호출을 PreToolUse 훅으로 거부해요

## Intent

프로젝트가 `.moai/project.yaml` 에 금지 경로 패턴을 적으면, PreToolUse 훅이 그 경로를 글자로 부르는 Bash·Read·Grep·Glob 호출과 워크트리 밖을 훑는 `find`·`du`·`ls -R` 을 잡아요. 다른 프로젝트(other-project)에서 하위 에이전트의 읽기 명령 네 건(`ls`, `grep -v`, `du target/`, `find /`)이 금지 경로를 건드렸고 지금은 지시문으로만 막아요.

이 검사는 명령 글을 읽는 검사라서 모든 접근을 막지 못해요. 읽는 형태와 안 읽는 형태를 아래에 적고, 요구사항은 읽는 형태에만 걸려요.

## Docs

랜딩한 뒤 사용자가 읽는 내용이에요.

- 프로젝트 프로필(`.moai/project.yaml`)에 `forbidden_paths` 를 적으면 Claude Code 의 도구 실행 전 훅이 그 경로를 부르는 `Read`·`Grep`·`Glob`·`Bash` 호출을 잡아요. `find`·`du`·재귀 `ls` 가 세션 체크아웃과 임시 폴더 밖이나 금지 경로로 가는 길목에서 시작하거나, 시작 경로를 읽을 수 없을 때도 잡아요.
- `mode` 가 `observe`(적지 않으면 이 값)면 `would_block` 줄로 기록만 하고 통과시켜요. `enforce` 면 거절해요.
- 예: `"forbidden_paths": {"patterns": ["website-handoff*", "target/migration-reports"], "mode": "enforce"}`
- 명령 글만 읽어서 모든 접근을 막지는 못해요. 키가 없는 프로젝트의 답은 전과 같아요.
- 훅을 이미 설치한 프로젝트는 `moai update`(또는 `hooks-plan` 뒤 `hooks-apply`)로 설정을 다시 써야 `Read`·`Grep`·`Glob` 까지 잡아요. `moai update` 는 훅을 새로 설치하지 않아요.
- 속하는 개념: 호스트 훅.

## Non-goals

- 변수의 값과 치환의 출력. 값을 따라가지 않아요.
- 셸 확장: glob 이 펼쳐져 금지 이름이 되는 경우(`cat web*`)와 brace 확장.
- 낱말 안에 숨은 경로: 인터프리터 `-c` 코드, `git show rev:path`, 붙여 쓴 옵션 값(`-Cpath`).
- 명령 글에 없는 것: 스크립트 파일 내용, 하위 프로세스, here-document 본문, here-string, `xargs` 의 표준 입력.
- PreToolUse 를 거치지 않는 것: `@` 파일 언급, skill 의 `!` 삽입 명령(공식 문서). 사용자가 직접 친 `!` 명령은 문서에 없어 확인되지 않았어요.
- 다른 도구: MCP, PowerShell, LSP, Write·Edit·NotebookEdit.
- 이름 없이 읽기: `grep -r x .`, `rg x`, `path` 없는 Grep, `**/*` Glob, 부모 폴더의 비재귀 나열, 결과에서 금지 이름 걸러내기.
- 훅 설치, `/moai project` 질문, `schemas/protocol/v1/profile.schema.json` 갱신, 설정 파일 변조 방지, Windows 확인.
- 이 저장소의 `.moai/project.yaml` 에 목록을 적는 일.

## Read forms

지금 동작이에요(NeXT a41be39e4f 의 코드를 읽었고 실행하지 않았어요). 지금은 아래 어느 호출도 금지 경로 때문에 거절되지 않아요.

| 호출 | 지금 | 이 SPEC(기본안, `enforce`) |
| --- | --- | --- |
| `ls website-handoff-a` (`ls` 사고 유형) | 허용. boundary 는 `ls` 의 인자를 보지 않아요 | 거절(`forbidden-path`) |
| `ls`, `ls ..` | 허용 | 허용 |
| `git ls-files \| grep -v 'website-handoff-a'` (`grep -v` 사고 유형) | 허용. `grep` 의 인자를 보지 않아요 | 거절(`forbidden-path`): 제외하려는 낱말도 일치해요 |
| `grep -rv x .` | 허용 | 허용(이름을 부르지 않아요) |
| `du -sh .next target` (`du` 사고 유형, 패턴 `target/migration-reports`) | 허용. 사전 스캔에 `du` 가 없어요 | 거절(`ancestor-walk`): 질문 3 |
| `find / -name core-rules.md 2>/dev/null` (`find` 사고 유형) | 허용. 시작 경로는 `-delete` 나 지우는 `-exec` 가 있을 때만 봐요 | 거절(`outside-walk`) |
| `Read`·`Grep`·`Glob` 의 금지 경로 | 허용. preflight matcher 에 세 도구가 없어요(`src/hooks.rs:77`) | 거절(`forbidden-path`) |
| 읽기 deny 규칙 `Read(...)` 를 둔 경우의 `find`·`du`·`ls` | 문서가 말하는 Bash 범위는 `cat`·`head`·`tail`·`sed`·`tee` 같은 명령과 리다이렉션뿐이에요 | (질문 2) |

네 사고의 명령 모양은 other-project 리더의 답을 옮긴 리더 노트 11622(2026-11-30)에서 왔어요. 전체 문자열은 other-project 기록에도 없고, 실제 폴더 이름은 가려져 있어 `website-handoff-a` 로 대신해요. 사고 테스트는 이 모양을 그대로 넣어요.

읽는 형태: Read 의 `file_path`, Grep 의 `path`·`glob`, Glob 의 `path`·`pattern`, Bash 명령을 boundary 렉서가 나눈 모든 명령의 낱말과 리다이렉션 대상의 글자(낱말의 첫 `=` 뒤, 글자로 쓴 `sh -c`·`eval`·치환 안의 명령 포함), 걷는 명령 `find`·`du`·`ls -R`·`ls --recursive` 의 시작 경로. 안 읽는 형태는 Non-goals 에 있어요.

## Interview

- Q1: 패턴을 어떻게 쓰고 어느 키에 두나요? 지금: 그런 키가 없어요(`src/profile.rs` 의 키 표). 금지 경로를 부르는 호출은 preflight 가 출력 없이 통과시켜요. 선택지: (기본안) 최상위 `forbidden_paths: {patterns, mode}`, 경로 구간 glob(`/` 없는 이름은 모든 깊이, `/` 있는 패턴은 이어지는 구간, `*`·`?` 만; 옛 바이너리는 이 키를 읽을 때 무시해요) / 같은 키에 명령 글자의 부분 문자열 일치(`$X/이름` 도 잡지만 커밋 메시지 같은 오탐이 늘고 조상 판정을 정의하기 어려워요) / 같은 키에 deny 규칙과 같은 gitignore 문법(`**`, `!`, 루트 기준; 직접 구현할 범위가 커요) / `work_flow` 안에 두기(옛 바이너리가 프로필 전체를 거절해요). -> A: 기본안이에요. 사용자 선택 '경로 구간 glob (추천)'(리더 노트 11620, 2026-11-30).
- Q2: 훅과 권한 deny 규칙 중 무엇으로 막나요? 지금: deny 규칙 생성기는 키 파일용 `Read(...)` 만 만들고(`src/secret_deny.rs`), preflight matcher 에는 Read·Grep·Glob 이 없어요. 선택지: (기본안) 훅만(`permissions` 는 건드리지 않아요; `@` 언급은 닿지 않아요) / 훅과 같은 목록의 `Read(...)` deny 규칙(`@` 언급까지 닿지만 `permissions` 를 쓰는 별도 plan·apply 가 필요해 범위가 늘어요) / deny 규칙만(문서상 `find`·`du`·`ls` 가 범위에 없어 네 사고를 막는다고 말할 수 없고 카드 기준 1 을 못 채워요) / 훅과 `sandbox.filesystem.denyRead` 안내(OS 수준이지만 파일 도구는 밖이고 사용자가 직접 설정해요; 폴더 나열을 막는지는 문서에 없어요). -> A: 기본안이에요. 사용자 선택 '훅만 (추천)'(리더 노트 11620, 2026-11-30).
- Q3: `find`·`du`·`ls -R` 은 무엇을 거절하나요? 지금: `find /` 와 `du target/` 은 통과해요. boundary 의 삭제 판정 자체도 `bypassPermissions` 에서만 돌아요(`src/hook_engine.rs:570`). 선택지: (기본안) 워크트리 밖을 훑는 것과, 시작 경로가 `/` 있는 패턴의 앞부분을 이름으로 드러내는 조상(`du target/`, 패턴 `target/migration-reports`)을 거절해요. `find .` 는 통과하고, Rust 프로젝트의 `du -sh target` 이 걸리는 오탐이 있어요 / 워크트리 밖만(카드 글 그대로; `du target/` 은 통과해요) / 금지 경로를 품은 모든 조상(파일 시스템을 확인해야 하고 루트의 `find .` 도 거절돼요) / 기본안에 `tree`·`fd`·`rg`·`grep -r` 도 걷는 명령으로 더해요(`rg x` 를 루트에서 어떻게 볼지 규칙이 더 필요해요). 어느 선택이든 임시 폴더 아래는 "밖"으로 세지 않고(D-8), 상대 경로라도 워크트리 밖으로 풀리면 밖이에요. -> A: 기본안이에요. 사용자 선택 '밖 + 금지 경로 조상 (추천)'(리더 노트 11620, 2026-11-30).
- Q4: 누구를, 언제부터 거절하나요(리더 예외와 observe)? 지금: preflight 는 모든 세션을 같게 보고 `permission_mode` 로만 갈라요. 프로세스를 띄우지 않고 세션의 역할을 알 길이 없고(역할 조회가 git 을 띄워요, `src/identity.rs`), 역할은 세션이 스스로 등록해요. 이 저장소의 새 차단 검사 규칙은 observe(기록만)로 시작하는 것이고, 카드 기준 1 은 거절이에요. 선택지: (기본안) 모든 세션, 리더 예외 없음; 목록 옆 `mode` 가 없으면 observe 이고 프로젝트가 `enforce` 를 적으면 거절해요(other-project 는 처음부터 `enforce` 를 적을 수 있어요) / 모든 세션, 목록을 적으면 바로 거절(`mode` 없음; 위 규칙에서 벗어나요) / 하위 에이전트의 호출(`agent_id`)만 판정(리더와 레인의 메인 세션은 예외; 메인 세션의 접근은 못 막아요) / 등록된 리더 세션만 예외(호출마다 git 프로세스가 필요해 REQ-19·REQ-20 이 바뀌고, 등록 안 한 리더는 거절돼요). 리더에게 "이름·개수·크기만" 허용하는 형태는 명령 글로 가를 수 없어 제안하지 않아요. -> A: 기본안이에요. 사용자 선택 '모두, observe부터 (추천)'(리더 노트 11620, 2026-11-30).

## Requirements

- REQ-1: The project profile shall accept an optional top-level key `forbidden_paths` that holds a list `patterns` and an optional `mode` of `observe` or `enforce`.
- REQ-2: IF `forbidden_paths` holds another field or mode word, an empty list or more than 64 patterns, or a pattern that is empty, longer than 512 characters, starts with `/`, `~` or `!`, or holds `**`, a `..` segment or a control character, THEN the profile validator shall refuse the profile with the key named and no value shown.
- REQ-3: When the path judgment runs, it shall read the list from `.moai/project.yaml` of the folder `CLAUDE_PROJECT_DIR` names, or else of the hook's working folder.
- REQ-4 (REQ-3): IF the file cannot be read or its `forbidden_paths` is not a valid list, THEN the path judgment shall report no finding.
- REQ-5: IF a present `forbidden_paths` is not a valid list, THEN the tool-preflight hook shall append one `config_error` line with a fixed reason to its observe log.
- REQ-6: The path judgment shall match a pattern against the `/`-separated segments of a path without regard to ASCII letter case, a pattern without `/` matching any one segment and a pattern with `/` matching the same number of consecutive segments, with `*` and `?` staying inside one segment.
- REQ-7: The path judgment shall match an absolute path inside the session checkout (the nearest ancestor of the hook input `cwd` with a `.git` entry, or else the project folder) by its segments below that checkout, and any other path by all its segments.
- REQ-8: When a judged path names an existing file or folder, the path judgment shall also match the path its symbolic links resolve to. · failure: none — a path that cannot be resolved is matched as written.
- REQ-9: When tool-preflight gets a `Read`, `Grep` or `Glob` call in a project with a valid list, the path judgment shall match `tool_input.file_path` of Read, `path` and `glob` of Grep (a `glob` that starts with `!` excepted) and `pattern` and `path` of Glob. · failure: none — a missing or non-string field is not matched.
- REQ-10: When tool-preflight gets a `Bash` call in a project with a valid list, the path judgment shall match the literal text of every word and redirection target of every command the boundary lexer splits from `tool_input.command`, including the part after the first `=` of a word and the commands of a literal `sh -c` string, `eval` argument or substitution, to a depth of 8.
- REQ-11 (REQ-10): IF the command text is over 256 KiB, nests deeper than 8 or cannot be split, THEN the path judgment shall report no finding for the part it could not read.
- REQ-12 (REQ-10): IF a judged word holds an expansion or a substitution, THEN the path judgment shall match only its literal text, reporting an `unread-walk` finding when the word is a start path of a walking command.
- REQ-13: When a Bash command runs `find`, `du`, or `ls` with `-R` or `--recursive`, directly or behind a wrapper of the boundary table, and a start path resolves outside the session checkout and the temporary roots, the path judgment shall report an `outside-walk` finding. · failure: none — an unread start path is covered by REQ-12.
- REQ-14: The path judgment shall resolve a start path against the hook input `cwd`, a literal `cd` earlier in the command and `HOME` for `~`, taking a path with a glob by the folders before its first glob segment and a command with no start path as `.`.
- REQ-15: When a start path of such a walking command ends with a leading run, but not all, of the segments of a pattern that holds `/`, the path judgment shall report an `ancestor-walk` finding. · failure: none — a start path that holds the whole pattern is a `forbidden-path` finding.
- REQ-16: When a call has a finding and `mode` is `enforce`, the tool-preflight hook shall answer a PreToolUse deny whose fixed reason names the finding class and one allowed way and carries no byte of the command, a path or a pattern. · failure: none — a call the earlier command and write guards deny keeps their sentence.
- REQ-17: When a call has a finding and `mode` is `observe` or absent, the tool-preflight hook shall let the finding through after appending one `would_block` line with the rule, finding class, tool name, session key and time. · failure: none — a line that cannot be appended is dropped and nothing is refused.
- REQ-18: The tool-preflight hook shall answer a call with no finding, and every call of a project without `forbidden_paths`, as it did before this change.
- REQ-19: The path judgment shall give the same finding in every `permission_mode`, in a main session and in a subagent.
- REQ-20: The path judgment shall start no process and make no network call.
- REQ-21: The hook generator shall render the preflight group of the binary `moai` with the matcher `Bash|Write|Edit|MultiEdit|NotebookEdit|Read|Grep|Glob`.
- REQ-22: The hook generator shall render the legacy `moai-cli` set with the matcher it had before this change.
- REQ-23: When `moai update` or `hooks-plan` reads a MoAI-owned `hooks` key with the earlier matcher, the planner shall plan an `update`.
- REQ-24 (REQ-23): IF the user changed the `hooks` key, THEN the planner shall report a conflict with no write planned.
- REQ-25: The `engine_capabilities` answer shall name the forms this judgment reads and the forms it does not.

## Acceptance

테스트 파일 `tests/hook_path_boundary_cli.rs` 는 새 파일이에요(`#![cfg(unix)]`, HOME 은 자식 프로세스에만 지정). 픽스처 패턴은 `website-handoff*` 와 `target/migration-reports` 예요.

- AC-1 (REQ-1): 키가 있는 프로필이 받아들여지고 키 없는 프로필은 그대로예요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_profile_accepts_the_key`
- AC-2 (REQ-2): 잘못된 목록은 거절되고 값은 출력에 없어요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_profile_refuses_a_bad_list`
- AC-3 (REQ-3): 목록을 읽는 폴더가 맞아요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_list_comes_from_the_project_folder`
- AC-4 (REQ-4): 못 읽는 목록이면 finding 이 없어요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_unreadable_list_finds_nothing`
- AC-5 (REQ-5): 잘못된 목록은 `config_error` 한 줄을 남겨요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_bad_list_logs_config_error`
- AC-6 (REQ-6): 구간 맞춤, 대소문자, `*`·`?` 가 정의대로예요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_pattern_segments`
- AC-7 (REQ-7): 체크아웃 안은 아래 구간만, 밖은 전체 구간으로 맞춰요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_checkout_relative_match`
- AC-8 (REQ-8): 심볼릭 링크의 대상도 맞춰요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_symlink_target_is_matched`
- AC-9 (REQ-9): Read·Grep·Glob 의 필드를 맞추고 Grep 의 `pattern` 과 `!` 로 시작하는 `glob` 은 맞추지 않아요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_file_tool_fields`
- AC-10 (REQ-10): 낱말, 리다이렉션, `=`, `sh -c`, 치환을 읽어요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_bash_words`
- AC-11 (REQ-11): 한도를 넘거나 나눌 수 없는 글은 finding 이 없어요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_unsplittable_finds_nothing`
- AC-12 (REQ-12): `$X/<이름>` 은 글자만 맞추고 `find "$D"` 는 `unread-walk` 예요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_unread_word`
- AC-13 (REQ-13): 밖 걷기는 finding, 안과 임시 폴더는 아니고, wrapper 뒤도 읽어요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_outside_walk`
- AC-14 (REQ-14): `cd`, `~`, glob, 시작 경로 없음이 정의대로 풀려요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_start_path_resolution`
- AC-15 (REQ-15): 조상 걷기는 finding, `find .` 는 아니에요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_ancestor_walk`
- AC-16 (REQ-16): `enforce` 는 고정 글의 deny 객체이고 명령·경로·패턴의 글자가 없어요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_enforce_denies_with_fixed_reason`
- AC-17 (REQ-17): observe 는 통과시키고 한 줄을 남겨요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_observe_logs_and_allows`
- AC-18 (REQ-18): 키 없는 프로젝트의 출력이 그대로예요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_no_key_changes_nothing`
- AC-19 (REQ-19): 모든 mode 와 `agent_id` 가 있는 입력에서 같은 판정이에요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_every_mode_and_subagent`
- AC-20 (REQ-20): 빈 PATH 에서도 같은 판정이에요(네트워크 없음은 실행으로 증명하지 못해 리뷰가 봐요) · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_decides_with_an_empty_path`
- AC-21 (REQ-21): 새 matcher 가 고정 테스트에 반영돼요 · verify: `cargo test --locked --offline --test hooks_cli claude_runs_the_preflight_guard`
- AC-22 (REQ-22): 옛 세트는 바이트가 같아요 · verify: `cargo test --locked --offline --test hooks_pre_p4_fixtures claude_project_settings_and_receipt_match_the_legacy_generator`
- AC-23 (REQ-23): 옛 matcher 의 설치본이 `update` 로 계획돼요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_update_plans_the_new_matcher`
- AC-24 (REQ-24): 사용자가 고친 `hooks` 는 conflict 예요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_edited_hooks_stay_a_conflict`
- AC-25 (REQ-25): capabilities 글이 읽는 형태와 안 읽는 형태를 말해요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_capabilities_name_what_is_read`
- AC-26 (REQ-18, REQ-21): `moai` 가 PATH 에 없어도 새 matcher 가 해 없는 호출을 막지 않아요 · verify: `cargo test --locked --offline --test no_moai_on_path generated_hooks_run_and_never_block_a_harmless_call_without_moai_on_path`
- AC-27 (REQ-25): reports guard 의 capabilities 문장이 여전히 하나예요 · verify: `cargo test --locked --offline --test hooks_reports_guard_cli capabilities_name_the_reports_guard`
- AC-28 (REQ-10): `ls` 사고 유형: `ls website-handoff-a` 는 거절, `ls` 와 `ls ..` 는 아니에요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_incident_ls_by_name`
- AC-29 (REQ-10): `grep -v` 사고 유형: `ls | grep -v website-handoff` 는 거절, `grep -rv x .` 는 아니에요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_incident_grep_v`
- AC-30 (REQ-15): `du` 사고 유형: `du target/` 은 거절, 패턴이 `/` 없는 이름뿐이면 아니에요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_incident_du_target`
- AC-31 (REQ-13): `find` 사고 유형: `find /` 는 거절이에요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_incident_find_root`

카드 기준 1 은 AC-1~AC-31 이고 기본안에서는 `mode: enforce` 일 때 채워져요. 카드 기준 2 는 이 SPEC 의 Research 와 Interview 답, 그리고 승인이에요.

## Scope

- write: `.moai/specs/SPEC-20261130-forbidden-path-hook/`, `src/hook_path_boundary.rs`(새 파일), `src/hook_bash_boundary.rs`(가시성만: 렉서, wrapper 표, 임시 루트와 경로 도우미), `src/hook_engine.rs`, `src/hooks.rs`, `tests/hook_path_boundary_cli.rs`(새 파일), `tests/hooks_cli.rs`(matcher 기대값), `src/profile.rs`, `src/lib.rs`(둘은 shared 파일이라 라인 리스로 짧게), `docs/rust-product-path.md`, `docs/hooks-generation.md`, `docs/guide/_inbox/SPEC-20261130-forbidden-path-hook.md`(docs-inbox 명령이 만든 파일)
- read-only: `src/hook_guards.rs`, `src/claim_verify.rs`, `src/hook_config.rs`, `src/hook_entry.rs`, `src/hook_legacy.rs`, `src/update_hooks.rs`, `src/claude.rs`, `src/secret_deny.rs`, `src/ops/project_plan.rs`, `tests/fixtures/`
- forbidden: `.claude/` 의 설정 파일과 설치된 훅을 쓰는 것, 실제 HOME 쓰기, 이 저장소의 `.moai/project.yaml` 에 목록 넣기, 기존 guard 의 거절을 약하게 하는 것, `tests/no_moai_on_path.rs` 와 `tests/repo_scans_table.rs` 수정, 네트워크, Python, push·태그·릴리스

## Plan

1. 이 초안을 커밋하고 Interview 의 네 질문을 사용자에게 여쭤요. 승인 전에는 코드를 쓰지 않아요. 승인 뒤 카드의 쓰기 범위를 넓혀요.
2. RED: `tests/hook_path_boundary_cli.rs` 와 `tests/hooks_cli.rs` 의 matcher 기대값.
3. 프로필 키(`src/profile.rs`: 키 표, 필드, 검증).
4. 렉서와 wrapper 표의 가시성을 열고, 판정 모듈 `src/hook_path_boundary.rs` 를 만들어요.
5. `src/hook_engine.rs` 에서 기존 글자 guard 뒤, `Bash` 아닌 호출이 돌아가기 전에 불러요.
6. `src/hooks.rs` 의 matcher 를 `moai` 세트에만 넓혀요.
7. 가드 뮤턴트, 던져 버리는 프로젝트에서 실제 바이너리로 위험한 길(링크, 평범한 폴더, 복합 명령) 실행, Read 호출의 지연 p50·p90 측정.
8. `moai check affected --card`, READY.

## Risks

- 워크트리에서 훅이 실리지 않을 수 있어요. 문서는 프로젝트 설정을 현재 작업 폴더의 `.claude/` 에서 읽고 부모로 올라가지 않는다고 해요. 추적하지 않는 설정이면 레인 워크트리의 하위 에이전트가 빠질 수 있어요. 실제 호스트에서 확인하지 않았어요.
- fail-open: 훅 충돌, 타임아웃, 옛 바이너리에서는 조용히 통과해요. 관리 설정이 없는 환경에서는 mod 가 훅의 거절을 뒤집을 수 있다고 문서가 말해요.
- 훅 세트가 설치되지 않은 프로젝트에는 아무 효과가 없어요. `hooks-apply` 만 설치하고 `update` 는 설치하지 않으며, 사용자가 고친 `hooks` 는 conflict 예요. other-project 에는 지금 MoAI 훅이 없고 other-project 사용자는 설정을 바꾸지 않기로 했어요(리더 노트 11622). 훅을 설치하기 전까지 other-project 에는 효과가 없어요.
- other-project 의 재귀 `grep -r` 사고 유형(금지 이름 없이 상위 폴더를 훑음)은 막지 못해요. Q3 기본안의 걷는 명령은 `find`·`du`·`ls -R` 뿐이에요.
- other-project 가 후보로 낸 `website-handoff*/**` 같은 `/**` 꼬리는 REQ-2 가 거절해요. `website-handoff*`, `target/migration-reports` 로 적어야 해요.
- 새 바이너리와 옛 설정이면 Bash 판정만 바로 적용되고 Read·Grep·Glob 은 설정을 다시 써야 해요. 옛 바이너리는 새 matcher 의 Read·Grep·Glob 호출을 막지 않고 통과시켜요(`src/hook_guards.rs:971`).
- macOS·Linux 에서는 Grep·Glob 이 기본 도구가 아니어서 검색이 Bash 의 `grep`·`find` 로 온다고 문서가 말해요.
- 오탐: `grep -v <이름>`, `--exclude=<이름>`, `find -path <이름> -prune` 처럼 피하려는 명령도 걸리고, `du target/` 과 `find "$dir"` 도 걸려요. observe 기록으로 세요.
- observe 기록은 프로젝트에 고정 id 가 있고 HOME 상태 루트가 실제 폴더면 HOME 의 프로젝트 receipts 폴더에 남아 모든 워크트리가 한 로그를 써요. 그 밖에는 `<cwd>/<상태 폴더>/receipts/` 에 남아요. 어느 쪽이든 작업 폴더에 상태 폴더가 있어야 하고, 없으면 그 줄은 버려요.
- 목록은 `CLAUDE_PROJECT_DIR` 의 프로필에서 읽어 레인 브랜치의 프로필과 다를 수 있어요.
- 목록이 없는 프로젝트에서도 Read·Grep·Glob 마다 `moai` 프로세스가 하나 떠요(D-12).
- 만들면서 확인한 한계: 글에서 읽지 못한 `cd`(`cd "$D"`, `cd -`, glob, `pushd`·`popd`)는 따라가지 않아요. 그 뒤의 상대 시작 경로는 글자만으로 판정하고 "밖"으로는 보지 않아요.
- `xargs` 가 돌리는 걷기와 `env -C`·`sudo -D` 로 바꾼 폴더는 읽지 않아요.
- boundary 렉서가 나누지 못하는 명령 글은 읽을 수 있는 부분까지 finding 이 하나도 없어요.
- 4096바이트를 넘는 시작 경로는 판정하지 않아요.
- wrapper 의 옵션을 읽지 못하면 뒤의 낱말 중 처음 나오는 셸·`eval`·`find`·`du`·`ls` 를 실행되는 명령으로 보고, 그게 `find`·`du`·`ls` 면 걷기로 판정해요(`command` 뒤에서는 걷기를 찾지 않아요).
- 오탐: `ls -I<R 이 든 패턴>` 은 재귀로 세요.
- capabilities 의 두 문장은 `hooks-plan` 이 자기 답에 더해요. `hook_engine::capabilities` 만으로는 담기지 않아요(`@cc:later`).
- 옛 matcher 설치본에서 `moai update` 요약 줄이 이 변경을 `moai-cli` 이전 항목으로 잘못 셀 가능성이 커요. `src/update_hooks.rs:103-107` 과 `src/hook_legacy.rs:173-183` 을 읽은 것이고 실행해 확인하지 않았어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 새 모듈 `src/hook_path_boundary.rs` 를 tool-preflight 에서 `permission_mode` 와 상관없이 불러요 | bypass 밖과 Read 계열까지 덮는 자리이고 boundary 의 판정 흐름을 섞지 않아요 | 호출 한 곳 제거 |
| D-2 | boundary 의 렉서와 wrapper 표를 재사용해요(가시성만, 네 분류 판정은 부르지 않아요) | `dynamic` 표시와 here-document 분리가 있어요. SPEC-20261123-hook-bash-boundary 의 REQ-11·AC-10(프로세스·네트워크·쓰기 없음, 소스를 읽는 테스트)은 그 모듈에 계속 걸려요 | 자체 분리기로 교체 |
| D-3 | 기존 preflight 그룹의 matcher 를 넓히고 옛 세트는 고정, 새 event 없음 | 훅 그룹 수가 그대로이고, 모르는 event 는 engine error 예요 | 상수 되돌림 |
| D-4 | `onFailure` 를 넣지 않아요 | 바이너리가 없거나 깨지면 모든 호출이 막혀요 | 별도 SPEC 으로 추가 |
| D-5 | 패턴은 프로그램을 가리지 않고 모든 낱말에 맞추고, 걷기만 이름 목록이에요 | 카드 기준 1 의 "command text" 이고 프로그램별 옵션 표가 필요 없어요 | 읽는 프로그램 목록으로 좁힘 |
| D-6 | 거절 글은 고정 문장이고 패턴·경로를 담지 않아요(접두어 `moai-paths/<분류>:`) | preflight 의 관례(`src/hook_guards.rs` 머리 주석) | 패턴 이름을 덧붙임 |
| D-7 | ASCII 대소문자를 무시하고, 있는 경로는 심볼릭 링크를 풀어 함께 맞춰요 | macOS 파일 시스템; deny 규칙도 링크와 대상을 함께 봐요(permissions 문서) | 정확 비교로 |
| D-8 | "밖"에서 빼는 임시 루트는 SPEC-20261123-hook-bash-boundary D-3 과 같아요(`scratchpad_dir` 포함) | 저장소 선례. 카드의 "워크트리 밖"보다 좁아요 | 상수 수정 |
| D-9 | 풀 수 없는 낱말은 글자만 맞추고, 걷기의 시작 경로면 finding 이에요 | boundary 의 "판정 자리의 못 읽는 값은 거절"과 같은 방향 | 걷기도 통과로 |
| D-10 | 깨진 목록이면 거절하지 않고 `config_error` 를 남겨요 | 깨진 설정이 모든 호출을 막지 않게 | 거절로 |
| D-11 | 목록은 `CLAUDE_PROJECT_DIR` 의 프로필에서 읽어요 | 지금 bypass 판정과 같아요(`src/hook_engine.rs`) | `cwd` 의 체크아웃으로 |
| D-12 | 목록 없는 프로젝트에도 matcher 는 같고, 늘어난 지연은 Result 에 측정해요 | 생성기를 프로젝트 내용에 의존시키지 않는 가장 작은 변경 | 목록이 있을 때만 생성 |

## Research

공식 문서는 `https://code.claude.com/docs/en/<이름>` 에서 2026-11-30 에 읽었어요(UTC, sha256). 로컬 `claude --version` 은 2.1.332 예요. 문서를 읽은 것이고 실제 호스트에서 훅 동작을 실행하지 않았어요.

| 문서 | 읽은 시각 | sha256 |
| --- | --- | --- |
| hooks.md | 05:08:42Z, 다시 05:28:58Z(같음) | 2d47606a51923554f32df7e157d62e56af10d0172ef71a722debbbf017ec3111 |
| permissions.md | 05:08:42Z, 다시 05:28:58Z(같음) | 78c17f32b6e4726317da0280a2add7af98669091bdf7856adfe4fdc6fc90ff6f |
| sandboxing.md | 05:09:09Z | df134ef182b9dcd35f5f0bbaeed71fa119667a83fa732ec0ce3ee06887861b3e |
| tools-reference.md | 05:20:46Z | b6f1ad3fb0032cba46406875b9c055d156d601f71c1bd98c89b39af1daf807c8 |
| hooks-guide.md | 05:20:46Z | 603ffb7d10e9009bda884cf1db11d9b587ea583c03ceccc85525411e408b8bc5 |
| settings-reference.md | 05:20:46Z | ef5992b8d7599048b8a46737180a3095a21dcf5da87ec208ece72b536fc596ca |
| permission-modes.md | 05:20:46Z | a0a9337806f1cc91a103bf6c7e39b0c9dccf1b01ac5a6f3c1d6ca3aa28fb5dc7 |
| sub-agents.md | 05:20:46Z | ea4073e89b1cc4dca489ef6dec2d24b9e4c88a7c63e8978a62cd5080abc68621 |

설계에 쓴 사실:

- PreToolUse 입력에 `cwd`, `permission_mode`, 하위 에이전트면 `agent_id` 가 있고, 설정의 훅은 하위 에이전트에서도 불려요(hooks).
- `permissionDecision: "deny"` 는 `bypassPermissions` 에서도 막아요(hooks-guide).
- Read 의 `file_path` 는 절대 경로로 와요. Grep·Glob 의 `path` 를 절대 경로로 바꾸는지는 문서에 없어요(hooks).
- 훅은 실패하면 기본으로 통과이고 `onFailure: "block"`(2.1.295 이상)이 이를 바꿔요(hooks).
- `Bash` matcher 는 Monitor 의 셸 명령도 받아요(2.1.314 이상; 목록형 matcher 에서는 확인하지 않았어요)(hooks).
- `@` 참조는 PreToolUse 를 거치지 않고 `Read` deny 규칙이 막아요(hooks). `Read` deny 규칙의 Grep·Glob 적용은 "best-effort" 이고, 이름 없이 읽는 명령과 하위 프로세스는 막지 못해요(permissions).
- `Grep(...)`·`Glob(...)` 경로 규칙은 맞춰지지 않아요(permissions).
- sandbox 의 `denyRead` 는 셸 명령과 그 자식에만 걸리고 기본은 꺼져 있어요(sandboxing).

## Result

2026-11-30, 레인 `agent-enos`, 브랜치 `spec/forbidden-path-hook-20261130`. AC-1~AC-31 의 `verify:` 명령 31개를 head `a5e9b2da13` 에서 적힌 그대로 돌렸고, 각각 exit 0, 1개 통과예요.

바뀐 것
- `9436607c86`: 프로필 키 `forbidden_paths`
- `075f0df8c0`: 경로 판정
- `90def42225`: 걷는 명령(`find`·`du`·재귀 `ls`)의 시작 경로 판정
- `87ba2c2b1d`: tip `c2b2d8ad49` 머지. 설치된 check 가 `--bin moai` 를 빌드해서 필요했고 다른 이유는 없어요.
- `a5e9b2da13`: preflight matcher 와 capabilities

지연(D-12): 이 Mac 의 release 빌드, load average 약 75, Read preflight 를 각각 200회 돌렸어요. 목록 없음은 p50 8.0 ms, p90 9.5 ms, max 28.0 ms 이고 목록 있음은 p50 9.0 ms, p90 11.4 ms, max 23.1 ms 예요. 이 변경 전에는 Read 가 `moai` 프로세스를 띄우지 않았으므로 이 시간 전체가 새로 더해져요.

위험한 길(심볼릭 링크, 평범한 폴더, 복합 명령)은 테스트가 임시 프로젝트에서 실제 바이너리로 돌려요(`fp_symlink_target_is_matched`, `fp_file_tool_fields`, `fp_bash_words`).

not_run: 새 matcher 를 쓰는 실제 Claude Code 호스트 세션, Windows, Linux, 전체 `cargo test`.

- AC-1: met · `hook_path_boundary_cli fp_profile_accepts_the_key` exit 0, 1개 통과
- AC-2: met · `hook_path_boundary_cli fp_profile_refuses_a_bad_list` exit 0, 1개 통과
- AC-3: met · `hook_path_boundary_cli fp_list_comes_from_the_project_folder` exit 0, 1개 통과
- AC-4: met · `hook_path_boundary_cli fp_unreadable_list_finds_nothing` exit 0, 1개 통과
- AC-5: met · `hook_path_boundary_cli fp_bad_list_logs_config_error` exit 0, 1개 통과
- AC-6: met · `hook_path_boundary_cli fp_pattern_segments` exit 0, 1개 통과
- AC-7: met · `hook_path_boundary_cli fp_checkout_relative_match` exit 0, 1개 통과
- AC-8: met · `hook_path_boundary_cli fp_symlink_target_is_matched` exit 0, 1개 통과
- AC-9: met · `hook_path_boundary_cli fp_file_tool_fields` exit 0, 1개 통과
- AC-10: met · `hook_path_boundary_cli fp_bash_words` exit 0, 1개 통과
- AC-11: met · `hook_path_boundary_cli fp_unsplittable_finds_nothing` exit 0, 1개 통과
- AC-12: met · `hook_path_boundary_cli fp_unread_word` exit 0, 1개 통과
- AC-13: met · `hook_path_boundary_cli fp_outside_walk` exit 0, 1개 통과
- AC-14: met · `hook_path_boundary_cli fp_start_path_resolution` exit 0, 1개 통과
- AC-15: met · `hook_path_boundary_cli fp_ancestor_walk` exit 0, 1개 통과
- AC-16: met · `hook_path_boundary_cli fp_enforce_denies_with_fixed_reason` exit 0, 1개 통과
- AC-17: met · `hook_path_boundary_cli fp_observe_logs_and_allows` exit 0, 1개 통과
- AC-18: met · `hook_path_boundary_cli fp_no_key_changes_nothing` exit 0, 1개 통과
- AC-19: met · `hook_path_boundary_cli fp_every_mode_and_subagent` exit 0, 1개 통과
- AC-20: met · `hook_path_boundary_cli fp_decides_with_an_empty_path` exit 0, 1개 통과
- AC-21: met · `hooks_cli claude_runs_the_preflight_guard` exit 0, 1개 통과
- AC-22: met · `hooks_pre_p4_fixtures claude_project_settings_and_receipt_match_the_legacy_generator` exit 0, 1개 통과
- AC-23: met · `hook_path_boundary_cli fp_update_plans_the_new_matcher` exit 0, 1개 통과
- AC-24: met · `hook_path_boundary_cli fp_edited_hooks_stay_a_conflict` exit 0, 1개 통과
- AC-25: met · `hook_path_boundary_cli fp_capabilities_name_what_is_read` exit 0, 1개 통과
- AC-26: met · `no_moai_on_path generated_hooks_run_and_never_block_a_harmless_call_without_moai_on_path` exit 0, 1개 통과
- AC-27: met · `hooks_reports_guard_cli capabilities_name_the_reports_guard` exit 0, 1개 통과
- AC-28: met · `hook_path_boundary_cli fp_incident_ls_by_name` exit 0, 1개 통과
- AC-29: met · `hook_path_boundary_cli fp_incident_grep_v` exit 0, 1개 통과
- AC-30: met · `hook_path_boundary_cli fp_incident_du_target` exit 0, 1개 통과
- AC-31: met · `hook_path_boundary_cli fp_incident_find_root` exit 0, 1개 통과
