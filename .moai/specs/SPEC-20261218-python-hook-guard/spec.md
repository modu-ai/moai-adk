---
id: SPEC-20261218-python-hook-guard
title: "Bash 훅이 Python 명령을 거절해요: 프로필에 선언한 프로젝트에서만, 세션·서브에이전트 어디서나"
status: approved
revision: 1
created: 2026-12-18
approval: {by: user, at: 2026-12-18, basis: "사용자 선택(리더 채팅 질문, 2026-12-18 11:37 KST): '승인 (Recommended)' — SPEC 1판 그대로(D-1 문자열 키, D-3 관측 단계 없음, D-4 프로필 선언은 설치 뒤 리더). USER-DECISION 노트 15708", digest: "sha256:f70f405e3e4370280c24629dcda035af4ea571fe86ac33d2b533985d5ad64f15"}
---

# Bash 훅이 Python 명령을 거절해요: 프로필에 선언한 프로젝트에서만, 세션·서브에이전트 어디서나

## Intent

이 저장소에는 "No Python" 사용자 지시가 있어요(2026-11-25, `CLAUDE.local.md`): 세션, 레인 배차, 서브에이전트 프롬프트 어디서도 Python을 쓰지 않아요. 지금은 지침 글만 막고 있어서 같은 위반이 되풀이돼요. 2026-12-10에 `moai-impl` 서브에이전트가 `python3 --version`과 `python3 -c ""`를 불렀고, 2026-12-17 03:02 KST에는 리더 세션이 시간을 재는 셸 줄에 `python3 -c 0`을 세 번 넣었어요. 훅은 거절하지 않았어요(`src/hook_bash_boundary.rs`와 같은 폴더의 훅 파일에 python을 거절하는 가드가 없어요, 2026-12-17 grep).

이 SPEC은 Bash 경계 훅에 거절 규칙 하나를 더해요. 프로젝트가 프로필(`.moai/project.yaml`)의 `work_flow.deny_python`에 이유 한 줄을 적어 둔 경우에만 켜지고, 켜지면 세션 역할(일반 세션, 레인, 서브에이전트)과 상관없이 `python`·`python3`·`python3.N`·`pip`·`pip3`·`py` 명령 호출을 거절해요. 거절 이유에는 프로필에 적은 그 한 줄이 그대로 보여요. 선언이 없는 프로젝트는 지금과 똑같이 동작해요.

한계 하나를 먼저 밝혀요: 훅은 Bash 도구로 들어오는 명령 글만 읽어요. `moai check affected`가 스스로 시작하는 Python 단계는 moai 프로세스 안에서 도는 거라 이 규칙의 대상이 아니에요(사용자 지시가 그것만 허용해요). `uv run python`처럼 다른 도구가 Python을 대신 부르는 경우와 `./x.py` 직접 실행은 이 SPEC 밖이에요.

## Docs

`work_flow.deny_python`이 새 프로필 키예요. 값은 한 줄(최대 200자)이고, 적으면 그 프로젝트의 Bash 호출에서 Python 명령이 거절돼요. 거절 이유에 이 한 줄이 보여서, 사용자 지침의 해당 줄을 그대로 적어 두면 돼요.

예: `"work_flow": { "deny_python": "No Python: 사용자 지시 2026-11-25, 도구와 테스트는 Rust와 셸만 써요" }` 을 프로필에 적고 나면 `python3 -c 0`은 `moai-boundary/no-python` 이유로 거절돼요. 키를 지우면 규칙이 꺼져요. 키 설명은 `src/profile.rs`의 필드 문서 주석에 적어요(다른 `work_flow` 키와 같은 자리예요). 이 키를 아는 moai가 먼저 설치돼 있어야 해요: 더 오래된 moai는 모르는 키가 있는 프로필을 거절해요(다른 `work_flow` 키와 같은 규칙이에요).

## Non-goals

- 기본값을 켜는 것: 키가 없으면 아무것도 바뀌지 않아요. Python을 쓰는 다른 사용자 프로젝트는 영향을 받지 않아요.
- `moai check affected`가 스스로 시작하는 Python 단계를 막는 것: 사용자 지시가 허용한 유일한 경우예요.
- `uv`·`uvx`·`pipx`·`poetry`·`conda`·`pytest`·`ruff`처럼 Python을 대신 부르는 도구, `./x.py`처럼 스크립트 파일을 직접 실행하는 것, `.py` 파일을 쓰는 Write·Edit 도구 호출을 거절하는 것. 이 목록을 넓히려면 같은 방식으로 단어를 더하는 별도 SPEC이 필요해요.
- 훅이 아닌 곳(SPEC 승인, 카드 노트, 프롬프트 글)에서 Python 언급을 검사하는 것.
- `.moai/project.yaml`에 이 저장소의 선언을 적는 것: 이 카드의 커밋은 프로필 파일을 쓰지 않아요(D-4). 설치본이 키를 알게 된 뒤 리더가 한 줄을 더해요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
This SPEC adds a check that blocks. It has no observe phase: the project turns it on by declaring the key, so the declaration is the recorded decision to enforce (D-3). The Result records the false positives seen once the key is on.

- REQ-1: The project profile shall accept an optional `work_flow.deny_python`, a one-line text of 1 to 200 characters.
- REQ-2 (REQ-1): IF `work_flow.deny_python` is empty, is longer than 200 characters or holds a control character, THEN the profile loader shall refuse the profile with a message that does not repeat the value.
- REQ-3: While the profile has no `work_flow.deny_python`, the Bash boundary hook shall judge every command exactly as it did before this SPEC.
- REQ-4: While the profile declares `work_flow.deny_python`, the Bash boundary hook shall deny a command whose command word has the basename `python`, `python2`, `python3`, `pythonw`, `py`, `pip` or `pip3`, or `python`, `pip` or `pip3` followed by a version suffix of digits and dots (`python3.12`, `pip3.11`), in a plain session, a lane session and a subagent session alike.
- REQ-5: While the profile declares `work_flow.deny_python`, the Bash boundary hook shall deny a command that runs such a command word through a wrapper: `env`, `command`, `exec`, `nohup`, `nice`, `time`, `sudo`, a `sh -c`, `bash -c` or `zsh -c` string, `eval`, a `$( … )` or backtick substitution, `xargs`, `parallel`, `find -exec`, or a compound line (`;`, `&&`, `||`, a pipe).
- REQ-6: While the profile declares `work_flow.deny_python`, the Bash boundary hook shall not deny a command that holds a Python word only as an argument, a quoted text that nothing runs, or a file name (`git log --grep python`, `echo python3`, `grep -r pip src/`, `cat python.md`).
- REQ-7: When the hook denies a Python command, the hook shall answer with the class `moai-boundary/no-python` and the declared text, cut to the fragment limit the other classes use. · failure: none — a declared text that fails the repeat rule of the other classes (a control character or a secret shape) leaves the fixed class sentence without it, and the denial stands.
- REQ-8: The Bash boundary hook shall read the profile declaration only for a command whose flattened text holds `python`, `pip` or the word `py`, a command without them costing no more reads than before.
- REQ-9: The guard tests of the Bash boundary hook shall fail when REQ-3, REQ-4, REQ-5 or REQ-6 is reverted.

## Acceptance

- AC-1 (REQ-1, REQ-2): a profile with a one-line `deny_python` loads; an empty text, a 201-character text and a text with a control character are each refused with a message that does not hold the value · verify: `cargo nextest run --locked --offline --lib profile`
- AC-2 (REQ-3, REQ-6): with no declaration every Python command line of the AC-3 list is answered with no decision, and with a declaration the argument-only lines (`git log --grep python`, `echo python3`, `grep -r pip src/`, `cat python.md`) are answered with no decision too · verify: `cargo nextest run --locked --offline --test hook_no_python_cli`
- AC-3 (REQ-4, REQ-5): with a declaration, `python`, `python3 -c 0`, `/usr/bin/python3`, `python3.12 x`, `pip3 install x`, `py -3`, `env FOO=1 python3`, `sudo python3`, `nohup python3 x &`, `sh -c 'python3 -c 0'`, `bash -c "echo; python3 -c 0"`, `eval "python3 -c 0"`, `echo $(python3 -c 0)`, `ls && python3 x`, `ls | python3`, `xargs python3`, `find . -exec python3 {} \;` and `parallel python3 ::: a` are each denied as `no-python`, in a plain session, a lane session and a hook input that carries an `agent_id` · verify: `cargo nextest run --locked --offline --test hook_no_python_cli`
- AC-4 (REQ-7): the denial text names `moai-boundary/no-python` and holds the declared text; a declared text with a secret shape gives the fixed sentence alone · verify: `cargo nextest run --locked --offline --test hook_no_python_cli`
- AC-5 (REQ-8): a command with no Python word does not read the profile file for this rule, and the existing latency test still passes · verify: `cargo nextest run --locked --offline --test hook_latency_cli --test hook_no_python_cli`
- AC-6 (REQ-9): each guard named in the Result fails when its line is reverted (guard mutants with exit codes in the READY note) · verify: the mutant list of the READY note
- AC-7 (REQ-4, REQ-5): in a throwaway project whose profile declares the key, the hook binary run on the JSON of a Bash call `python3 -c 0` prints the deny object, and the same input in a project without the key prints nothing · verify: the READY note quotes both outputs of `moai hook` run in a folder under `target/`

## Scope

Draft stage (this card, now): only the SPEC folder.

- write: `.moai/specs/SPEC-20261218-python-hook-guard/**`

After approval (the card's scope grows by these lines, recorded on the card):

- write: `src/hook_bash_boundary.rs` (the class, the prefilter, the world field, the command-word arm, the runner arms)
- write: `src/profile.rs` (the field, its validation, its one test literal; a shared file, written through `card line-lease` and given back after the commit)
- write: `tests/hook_no_python_cli.rs` (new)
- write: `tests/areas.toml` only when the area table needs the new test file (found at implementation start; a shared file, same lease rule)
- read-only: `src/hook_engine.rs`, `src/hook_entry.rs`, `tests/hook_bash_boundary_cli.rs`, `tests/hook_kill_by_name_cli.rs`, `tests/hook_latency_cli.rs`
- forbidden: `.moai/project.yaml` (D-4), `Cargo.toml`, `Cargo.lock`, `.github/`, `skills/`, `docs-site/`

## Plan

1. SPEC draft and the user's approval (the digest goes to the user through the leader).
2. After approval, tests first: `tests/hook_no_python_cli.rs` with the REQ-3 to REQ-8 cases, run to show them failing.
3. `src/profile.rs`: the field and its validation (REQ-1, REQ-2).
4. `src/hook_bash_boundary.rs`: the class `NoPython`, the prefilter in `judge` (REQ-8), the world field read from the profile, the command-word arm in `simple` and the runner arms for `xargs`, `parallel` and `find -exec` modeled on `may_run_kill` (REQ-4, REQ-5, REQ-6, REQ-7).
5. `cargo fmt`, the named tests, the guard mutants, the dangerous-path run of AC-7 in a throwaway, and the card check through `moai card ci-check` (tier 2: `src/hook*` is on the floor list, so an independent review).
6. After the user's green-tip install, the leader adds the declaration to `.moai/project.yaml` and reads one denied call back (D-4).

## Risks

- A profile that holds the key is refused by an installed moai that does not know it (`deny_unknown_fields`), which would stop every `moai` command and every lane in this repository. So the declaration is not part of this change (D-4): the leader adds it only after the installed moai is rebuilt from a green tip, and reads one `moai card next` after the edit.
- False positives: a command that merely mentions a Python word could be refused and stop a lane. REQ-6 and AC-2 pin the argument-only lines; the observe rule of the template is replaced by the opt-in declaration (D-3), and the Result records the false positives seen while the key is on.
- A command word hidden from the walk: `$PY x`, an alias or a computed word is already answered as `unreadable` by the walker, which is the same refusal the other classes give. That keeps such a line denied, not allowed, but with the `unreadable` reason.
- Reach into subagents rests on the host running project hooks for a subagent's Bash calls. The rule itself ignores the role, and AC-3 covers an input that carries an `agent_id`. Whether the host passes a subagent's call to the hook is host behavior: the Result records the documentation read (source, time) and a real subagent run, or states `not_run`.
- The installed hook lags the tip: a change under `src/hook*` takes effect only after the installed moai is rebuilt from a green tip (user order, stable channel). Until then the old hook stays.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The declaration is one string key, `work_flow.deny_python`, whose text is also the reason shown. | The task asks the denial to show the line of the user's instruction as its reason, and a string key carries both the on switch and that line, with no second key to forget. `work_flow` already holds the other project-wide settings and `src/profile.rs` validates them. | Make it a boolean with a fixed reason. |
| D-2 | The rule is independent of the session role. | The violations came from a subagent and from the leader, and the user's order has no role exception. The kill rule is lane-only because its target is other sessions; this one has no such reason. | Add a role condition to the arm. |
| D-3 | There is no observe phase: with the key present the rule enforces. | The opt-in key replaces it: a project turns the rule on knowingly, the user's order already says "never", and an observe mode would need a second key and a reader for its log. The template note is answered here as a recorded decision. | Add a `mode` value later; the key stays a string. |
| D-4 | This card does not write `.moai/project.yaml`; the leader adds the declaration after the install. | An installed moai older than the field refuses a profile that holds it (same rule as `sync_sources`, `docs_gate` and the keys after them), which would stop every lane at once. | n/a |
| D-5 | The denied words are `python`, `python2`, `python3`, `pythonw`, `py`, `pip`, `pip3` and their version-suffixed forms, matched on the command word's basename. | They are the words the task lists plus the two spellings every Python install ships. Other launchers (`uv`, `pipx`, `poetry`) are a different decision with their own false-positive cost (Non-goals). | Edit the word list. |
| D-6 | The prefilter reads the profile only for a command whose flattened text holds `python`, `pip` or the word `py`. | The hook runs on every Bash call and today reads the profile only after the walk trigger; a flat text test keeps plain commands at their present cost. A false prefilter hit costs one walk and one read. | Read the profile on every call. |

## Interview

- Q1: 이 SPEC 1판을 승인할까요? → A: 대기(리더가 사용자에게 물어요).
- Q2: 키 이름과 모양(`work_flow.deny_python` 문자열, D-1)과 "관측 단계 없이 바로 거절"(D-3)을 이대로 둘까요? → A: 대기(위 Q1과 함께 물어요).

## Result

구현을 마쳤어요(2026-12-18). 커밋은 `34b173c339`(구현)와 `c8b38db9c9`(이웃 도구 케이스 보강)예요.

**변경.** `src/profile.rs`에 `work_flow.deny_python`(한 줄 문자열, 1~200자, 제어 문자 없음)과 검증, `src/hook_bash_boundary.rs`에 `moai-boundary/no-python` 클래스(명령어 단어 판정, 프리필터, `xargs`·`parallel`·`find -exec` 러너 규칙), 새 `tests/hook_no_python_cli.rs`(6개)를 넣었어요. `.moai/project.yaml`은 쓰지 않았어요(D-4). 선언은 리더가 그린 팁 설치 뒤에 더해요.

**테스트(실행해서 본 것).**
- 새 통합 테스트 6개 통과(`--test hook_no_python_cli`), 프로필 단위 테스트 `deny_python_key_is_validated` 통과.
- 회귀: `hook_bash_boundary_cli`, `hook_kill_by_name_cli`, `hook_latency_cli`, `hook_line_continuation_cli`, `hook_path_boundary_cli`와 새 테스트까지 146개 통과(AC-5 지연 테스트 포함).
- 구현 전 빨간 실행: 거절 테스트 3개 실패, 무결정 테스트 2개 통과.

**가드 뮤턴트(AC-6).** 모두 `git checkout --`로 복원했고 작업 트리가 깨끗한 것을 읽어 확인했어요.

| 뮤턴트 | 뺀 코드 | 종료 코드 | 잡은 테스트 |
| --- | --- | --- | --- |
| A | 선언 조건(`deny_python.is_some()`) | 100 | `no_python_ac2_without_the_declaration_nothing_is_denied` |
| B | xargs·parallel·find 러너 검사 | 100 | `no_python_ac3_a_wrapped_command_word_is_denied_too` |
| C | 정확한 단어 목록(접두사 일치로 바꿈) | 100 | `no_python_ac2_a_word_that_nothing_runs_passes_with_the_declaration_on` |
| D | 선언문의 `repeatable` 규칙 | 100 | `no_python_ac4_a_long_or_secret_shaped_text_is_cut_or_left_out` |
| E | 프로필 값 검증 | 100 | `profile::tests::deny_python_key_is_validated` |
| F | 명령어 단어 판정 줄 | 100 | `ac3_the_command_word_is_denied_in_every_kind_of_session`, `ac3_a_wrapped…`, `ac4_the_denial_shows_the_declared_text`, `ac4_a_long_or_secret…` |

뮤턴트 C는 처음 테스트에 이웃 도구(`pytest`, `pipx`, `pyenv`, `python-config`, `pipenv`)가 없어 살아남을 수 있었어요. 그 케이스를 `NOT_RUN`에 더한 뒤 잡혔어요.

**위험 경로(AC-7).** `target/c1122/` 아래 던져 둔 git 프로젝트 둘에서 방금 빌드한 `moai hook bash-boundary`에 Bash 호출 `python3 -c 0`의 JSON을 넣었어요. 선언이 있는 프로젝트는 종료 코드 0과 `permissionDecision: deny`, 이유 `moai-boundary/no-python: … Use moai commands, sqlite3, jq, shell or a Rust test instead. Declared: No Python in this project: use moai, sqlite3, jq or shell.`를 냈고, 선언이 없는 프로젝트는 종료 코드 0에 출력 0바이트였어요.

**거짓 양성.** 인자에만 있는 낱말 10개와 이웃 도구 5개는 선언이 있어도 통과해요(`NOT_RUN`). 선언이 있는 동안의 실제 거짓 양성은 아직 관측하지 못했어요(`not_run`, 선언은 설치 뒤에 켜져요).

**서브에이전트 도달.** 호스트가 서브에이전트의 Bash 호출을 프로젝트 훅에 넘기는지 문서를 읽거나 실제 서브에이전트로 돌려 보지 않았어요(`not_run`). 규칙 자체는 역할을 보지 않고, 테스트는 `agent_id`가 든 입력을 덮어요.

**남은 일.** 설치된 훅은 팁보다 늦어요. 그린 팁 설치 뒤 리더가 `.moai/project.yaml`에 선언을 더하고 거절 한 번을 읽어 확인해요(D-4).

- AC-1: met — `profile::tests::deny_python_key_is_validated` 통과 (빈 값·201자·제어 문자 거절, 값을 메시지에 싣지 않음).
- AC-2: met — `--test hook_no_python_cli`의 선언 없음 테스트와 인자에만 있는 낱말·이웃 도구 케이스(`NOT_RUN`)가 통과해요.
- AC-3: met — `--test hook_no_python_cli`의 `ac3_*` 테스트가 일반·레인·`agent_id` 입력에서 거절을 보여요.
- AC-4: met — `ac4_*` 테스트가 `moai-boundary/no-python`과 선언문 노출, 긴 값·비밀 모양 값 처리를 덮어요.
- AC-5: met — `hook_latency_cli`를 포함한 회귀 146개 통과.
- AC-6: met — 뮤턴트 A~F 모두 종료 코드 100으로 잡혔어요 (위 표).
- AC-7: met — `target/c1122/` 던져 둔 프로젝트 둘에서 `moai hook bash-boundary`가 선언이 있으면 deny, 없으면 출력 0바이트를 냈어요. 선언이 켜진 실제 세션의 거절은 not_run이에요 (랜딩 뒤 리더가 재요).
