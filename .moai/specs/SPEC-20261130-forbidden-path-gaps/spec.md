---
id: SPEC-20261130-forbidden-path-gaps
title: "금지 경로 훅을 enforce 로 바꾸기 전에 남은 틈 다섯 가지를 닫거나 적어요"
status: approved
revision: 1
created: 2026-11-30
approval:
  by: user
  at: 2026-11-30
  basis: "카드 결정 노트 11716(리더 기록, 2026-11-30T10:56:54Z): 사용자가 리더 세션의 질문 도구에서 Interview 의 세 질문과 승인 질문에 답했어요. 세 질문은 모두 추천안이었고, 승인 질문 'SPEC-20261130-forbidden-path-gaps 초안(digest sha256:e42f10c6…, head 4221ab7d51)을 이 digest 그대로 승인할까요?' 에 '이 digest로 승인 (추천)'. 선택지 설명: 'enos가 승인 블록을 옮겨 적고, 먼저 실패하는 테스트부터 구현해요'. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:e42f10c653e020739b474b7c39105f0787aa0cef0e754a1b9bf2d7e72e923768"
---

# 금지 경로 훅을 enforce 로 바꾸기 전에 남은 틈 다섯 가지를 닫거나 적어요

## Intent

SPEC-20261130-forbidden-path-hook 은 `observe` 가 기본인 채로 랜딩됐어요(`ad7f52632e`). 리뷰가 남긴 비차단 줄 다섯 가지(노트 11690, 11698, 리더 결정 11691)를 `enforce` 를 기본으로 검토하기 전에 정리해요. 틈마다 고치거나, 알려진 놓침으로 Risks 에 적어요. 이 SPEC 은 `enforce` 로 바꾸지 않아요.

## Docs

랜딩한 뒤 사용자가 읽는 내용이에요(Interview 의 추천안 기준).

- `cd sub && cat link` 처럼 글자로 쓴 `cd` 뒤에서 부른 심볼릭 링크도 대상 경로를 맞춰 봐요.
- `Glob`·`Grep` 에서 폴더와 파일 패턴을 나눠 적어도(`path: target`, `pattern: migration-reports/*`) `target/migration-reports` 패턴에 걸려요. 패턴의 `**` 구간은 폴더 0개로도 읽어요.
- `moai update` 요약의 "N moai-cli hook entries become moai" 와 미리보기의 `migration` 수는 `moai-cli` 를 부르는 항목만 세요. 앞선 MoAI 항목을 새로 쓰는 것은 다른 문장과 다른 필드로 알려요.
- `observe` 로 쌓인 `would_block` 줄을 셀 때는 두 곳을 읽어요: HOME 의 프로젝트 receipts 폴더, 그리고 HOME 쓰기 확인이 거절하는 머신이면 각 작업 폴더의 `<상태 폴더>/receipts/`.
- `mode` 의 기본값은 그대로 `observe` 예요.
- 속하는 개념: 호스트 훅.

## Non-goals

- `mode` 기본값 바꾸기, 이 저장소의 `.moai/project.yaml` 에 목록 넣기, other-project 에 훅 설치하기.
- SPEC-20261130-forbidden-path-hook 의 Non-goals 에 적은 형태(변수 값, 셸 확장, 인터프리터 코드, `grep -r x .`, MCP 등).
- `append_receipt_line_in` 의 기록 위치 규칙 바꾸기(Interview Q2 의 추천안).
- 새 패턴 문법(`**`, `!`, brace 를 목록에서 받는 것).

## Read forms

지금 동작이에요. 통합 tip `7d9bf60626` 의 코드를 읽었고 실행하지 않았어요. 훅 파일들은 `ad7f52632e` 와 같아요: `git diff --stat ad7f52632e 7d9bf60626` 은 파일 5개(랜딩 floor 의 SPEC, `src/card/land/check.rs`, `tests/card/card_land_batch_cli.rs`, `tests/fixtures/land_boundary/` 의 두 파일)만 보여요. 그래서 이 브랜치의 테스트만 담은 커밋에서 본 실패는 `ad7f52632e` 의 실패와 같은 코드를 본 것이에요. 틈 2~4 의 지금 동작은 승인 뒤 첫 단계의 실패하는 테스트가 확인해요.

| 틈 | 지금 | 어디 | 이 SPEC(추천안) |
| --- | --- | --- | --- |
| 1. 사고 테스트 네 개의 RED 기록 | 테스트가 구현과 같은 커밋(`075f0df8c0`, `90def42225`)에 들어와 실패를 먼저 본 기록이 없어요 | `tests/hook_path_boundary_cli.rs` 의 `fp_incident_*` | 알려진 놓침(Risks)으로 두고, 네 가드 뮤턴트를 다시 돌려 기록해요 |
| 2. `moai update` 요약 문구 | matcher 만 바뀐 설치본도 "moai-cli hook entries become moai" 로 세요 | `rewrite_count` 가 `entries` 와 `replaced` 를 더해요(`src/hook_legacy.rs:174`), 문장은 `src/update_hooks.rs:105` | 고쳐요 |
| 3. `cd` 뒤의 링크 | `cd sub && cat link` 에서 `sub/link` 가 금지 경로를 가리켜도 finding 이 없어요 | 낱말의 링크를 호출의 `cwd` 로만 풀어요(`src/hook_path_boundary.rs:553`) | 고쳐요 |
| 4. 나눠 적은 glob | `Glob` 의 `path: target`, `pattern: migration-reports/*` 가 `target/migration-reports` 에 안 걸려요. `Grep` 의 `path`+`glob` 도 같아요 | 두 필드를 따로 맞춰요(`src/hook_path_boundary.rs:328`) | 고쳐요 |
| 5. observe 기록의 위치 | HOME 쓰기 확인이 거절하면 `would_block` 줄이 프로젝트 쪽에 남아요. 앞 SPEC 의 Risks 에는 이 경우가 없어요 | `src/hooks.rs:684`(`crate::home_write::check`) | 알려진 놓침(Risks)과 Docs 에 적어요 |

틈 4 를 읽다가 같은 모양을 하나 더 봤어요: 패턴의 `**` 구간 때문에 `target/**/migration-reports` 처럼 쓴 `Glob` 도 안 걸려요(구간이 이어지지 않아요). REQ-4 가 함께 다뤄요.

## Interview

- Q1: 사고 테스트 네 개의 RED 기록(틈 1)은 어떻게 할까요? 지금: 구현이 이미 `ad7f52632e` 에 있어서 카드 기준 1 의 "`ad7f52632e` 에서 먼저 실패"는 이 테스트들에 만들 수 없어요. 앞 작업의 READY 노트 11682 에는 사고 테스트마다 가드 뮤턴트 `exit 101` 줄이 있지만, 최종 head 에서 돌렸다고 적은 줄은 하나뿐이고 사고 테스트의 줄은 아니에요. 선택지: (추천) Risks 에 알려진 놓침으로 적고, 구현 때 최종 head 에서 네 판정을 하나씩 지워 네 테스트가 실패하는 것을 다시 기록해요 / 구현 전 커밋(`a41be39e4f`)에 네 테스트와 그 도우미만 얹어 실패를 한 번 기록해요(던져 버리는 워크트리와 빌드 하나가 더 들어요) / Risks 에 적기만 해요. -> A: 추천안이에요. 사용자 선택 '마지막 커밋에서 다시 기록 (추천)'(리더 노트 11716, 2026-11-30).
- Q2: HOME 쓰기 확인에 걸린 머신에서 observe 기록이 프로젝트 쪽에 남는 것(틈 5)은 어떻게 할까요? 지금: 이 규칙은 모든 훅 로그가 함께 쓰고, stop gate 가 이 기록에 기대요(`src/hooks.rs:669-672` 의 주석). 선택지: (추천) 알려진 놓침으로 Risks 와 Docs 에 적어요 / 지금 동작을 고정하는 테스트를 하나 더하고 Risks 에도 적어요 / 기록 위치 규칙을 바꿔요(다른 훅에도 영향이 있어 별도 SPEC 을 권해요). -> A: 추천안이에요. 사용자 선택 '알려진 빈틈으로 적기 (추천)'(리더 노트 11716, 2026-11-30).
- Q3: 틈 2·3·4 는 모두 고칠까요? 지금: 셋 다 코드 읽기로 확인한 상태예요. 3·4 를 고치면 걸리는 호출이 늘어요(`observe` 에서는 기록이, `enforce` 에서는 거절이 늘어요). 선택지: (추천) 셋 다 고쳐요 / 막는 힘과 관계있는 3·4 만 고치고 2 는 Risks 에 적어요 / 셋 다 Risks 에 적고 기록을 더 쌓은 뒤 정해요. -> A: 추천안이에요. 사용자 선택 '셋 다 고치기 (추천)'(리더 노트 11716, 2026-11-30).

## Requirements

추천안 기준이에요. 선택이 달라지면 승인 전에 고쳐요.

- REQ-1: The `moai update` hook summary shall count in its "moai-cli hook entries become moai" sentence only the rewritten hook groups whose command runs `moai-cli`. · failure: none — with none of them the sentence is left out.
- REQ-2 (REQ-1): When a plan replaces an earlier MoAI hook group whose command does not run `moai-cli`, the summary shall name its number in a separate sentence that does not hold `moai-cli`. · failure: none — a summary is text; it changes no plan and no write.
- REQ-3: When a Bash word names an existing path below the folder a literal `cd` earlier in the command led to, the path judgment shall also match the path its symbolic links resolve to from that folder. · failure: none — the word is still matched as written and as resolved from the call's `cwd`, as before.
- REQ-4: When a `Glob` call holds a `pattern`, or a `Grep` call a `glob` that does not start with `!`, the path judgment shall also match it with each `**` segment read as no folder, both alone and, when the call holds a `path`, joined below that `path`. · failure: none — each field is still matched alone, as before.
- REQ-5 (REQ-3, REQ-4): The path judgment shall report every finding it reported before this change.
- REQ-6: The `engine_capabilities` answer shall name the two forms of REQ-3 and REQ-4 among what the path judgment reads.
- REQ-7: The `forbidden_paths` list with no `mode` shall stay in observe.
- REQ-8 (REQ-1): The `moai update` hook preview shall give the number of the `moai-cli` groups as `migration` and the number of the other replaced MoAI groups in a field of its own.

## Acceptance

새 테스트는 승인 뒤 제품 코드보다 먼저 커밋하고, 그 커밋에서 실패하는 것을 기록해요.

- AC-1 (REQ-1, REQ-2, REQ-8): matcher 만 앞선 설치본의 요약에는 `moai-cli` 문장이 없고 다른 문장이 하나 있어요. 그 host 의 `migration` 은 0 이고 새 필드가 1 이에요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_update_summary_counts_cli_entries_only`
- AC-2 (REQ-3): `cd sub && cat link`, 리다이렉션, `sh -c` 안의 같은 모양이 `forbidden-path` 예요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_link_after_cd`
- AC-3 (REQ-4): `Glob` 의 `path`+`pattern`, `Grep` 의 `path`+`glob`, `**` 를 낀 패턴이 `forbidden-path` 이고, 이름이 다른 조합은 아니에요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_split_glob`
- AC-4 (REQ-5): 기존 경로 판정 테스트가 고친 줄 없이 통과해요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli`
- AC-5 (REQ-1, REQ-8): `moai-cli` 세트 설치본의 요약 문장과 `migration` 수를 보는 기존 훅 이전 테스트가 고친 줄 없이 통과해요 · verify: `cargo test --locked --offline --test hook_legacy_cli`
- AC-6 (REQ-6): capabilities 의 읽는 형태 문장이 두 형태를 말해요. 앞 SPEC 의 capabilities 테스트는 고치지 않고 통과해요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_capabilities_name_the_split_forms`
- AC-7 (REQ-7): `mode` 없는 목록은 통과시키고 기록만 해요 · verify: `cargo test --locked --offline --test hook_path_boundary_cli fp_observe_logs_and_allows`

카드 기준 1 은 틈 2~4 의 AC-1~AC-3(먼저 실패)과 틈 1·5 의 Risks 줄(사용자 승인)로 채워요. 카드 기준 2 는 AC-4·AC-5·AC-7 이에요.

## Scope

- write: `.moai/specs/SPEC-20261130-forbidden-path-gaps/`, `src/hook_path_boundary.rs`, `src/hook_legacy.rs`, `src/update_hooks.rs`, `src/hooks.rs`, `tests/hook_path_boundary_cli.rs`, `docs/hooks-generation.md`, `docs/guide/_inbox/SPEC-20261130-forbidden-path-gaps.md`
- read-only: `src/hook_engine.rs`, `src/hook_bash_boundary.rs`, `src/home_write.rs`, `tests/hook_legacy_cli.rs`, `tests/fixtures/`
- forbidden: 기존 forbidden-path·home-write 테스트의 기대를 약하게 하는 것, 지금 걸리는 호출이 안 걸리게 되는 변경, observe 기본값 변경, 실제 HOME 쓰기, `.claude/` 설정 쓰기, 네트워크, Python, push·태그·릴리스

## Plan

1. 이 초안을 커밋하고 Interview 의 세 질문을 사용자에게 여쭤요. 승인 전에는 코드와 테스트를 쓰지 않아요.
2. RED: AC-1~AC-3 의 테스트만 커밋하고 실패를 기록해요.
3. 틈 3·4: `src/hook_path_boundary.rs`. 낱말의 링크를 `cwd` 와 `cd` 뒤 폴더 둘 다에서 풀고, glob 필드를 `path` 아래에 이어 한 번 더 맞춰요.
4. 틈 2: `src/hook_legacy.rs` 에서 `moai-cli` 항목과 앞선 MoAI 항목을 따로 세고, `src/update_hooks.rs` 가 두 문장을 써요.
5. capabilities 글(`src/hooks.rs` 의 `PATH_GUARD` 문장 안에 더해요. 문장 수는 늘리지 않고 지금 있는 구절은 남겨요)과 `docs/hooks-generation.md`, docs inbox. 문서에 새로 쓰는 문장에는 `moai-cli` 를 쓰지 않아요(`tests/fixtures/shipped_text_moai_cli/allow.tsv` 는 읽기만 해요).
6. 새 테스트마다 가드 뮤턴트, Q1 의 답에 따른 사고 테스트 뮤턴트, 임시 프로젝트에서 실제 바이너리로 위험한 길(링크, 평범한 폴더, 복합 명령).
7. `moai check affected --card`, READY.

## Risks

- 틈 1(알려진 놓침, Q1 추천안): 앞 SPEC 의 사고 테스트 네 개는 실패를 먼저 본 기록이 없어요. 판정을 지우면 실패한다는 뮤턴트가 대신 근거예요.
- 틈 5(알려진 놓침, Q2 추천안): HOME 이 `go`·`mixed`·`interrupted`·`refuse` 로 분류되면 `would_block` 줄은 HOME 이 아니라 작업 폴더의 상태 폴더에 남아요. 워크트리마다 흩어지므로 `enforce` 를 검토하며 셀 때 빠뜨릴 수 있어요.
- `cd` 로 나눠 적은 경로는 파일이 있을 때만 걸려요. 없는 경로(`cd target && ls migration-reports` 에서 그 폴더가 아직 없음)는 이어 붙여 맞추지 않아요.
- `~/` 로 시작하는 낱말의 링크는 풀지 않아요(코드 읽기: `cwd` 아래의 `~` 폴더로 찾아요). 글자 맞춤은 그대로예요.
- glob 의 brace(`{a,b}`)와, 이름 대신 쓴 와일드카드 구간(`migration-*`)은 펼치지 않아요.
- `path` 아래에 이은 glob 은 글자로만 맞춰요. `path` 가 금지 경로(`target`)를 가리키는 링크이고 glob 에 와일드카드가 있으면(`path: link`, `pattern: migration-reports/*`) 걸리지 않아요(지금도 그래요).
- 틈 3 의 수정은 `cwd` 에서 풀던 것을 남겨서, `cd other && cat link` 에서 `cwd` 의 동명 링크가 금지 경로를 가리키면 실제로는 안 읽어도 걸려요(지금도 그래요).
- `append_receipt_line_in` 의 다른 로그에도 틈 5 와 같은 위치 규칙이 있어요. 이 SPEC 은 바꾸지 않아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 링크는 `cwd` 와 `cd` 뒤 폴더 두 곳에서 풀어요. 하나로 바꾸지 않아요 | 지금 걸리는 호출이 빠지지 않아야 해요(카드 기준 2) | `cd` 뒤 폴더만 쓰기 |
| D-2 | `**` 구간은 폴더 0개로만 읽어요 | 공식 문서의 `src/**/*.ts` 는 `src/` 바로 아래도 포함해요. 사이에 폴더가 있으면 `target/migration-reports` 가 아니에요 | 읽지 않기 |
| D-3 | `moai update` 의 `migration` 숫자는 `moai-cli` 를 부르는 항목만 세고, 앞선 MoAI 항목 수는 새 필드로 더해요 | `HostPlan::migration` 의 주석이 말하는 뜻이 `moai-cli` 항목 수예요 | 합계로 되돌리고 문장만 바꾸기 |
| D-4 | 새 테스트는 `tests/hook_path_boundary_cli.rs` 에 두고 기존 테스트는 고치지 않아요 | 그 파일에 앞선 matcher 설치본 픽스처(`earlier_install`)가 있어요 | 파일 옮기기 |

## Research

공식 문서를 `https://code.claude.com/docs/en/<이름>.md` 에서 2026-11-30T10:51Z 에 읽었어요. 실제 호스트에서 훅을 실행하지 않았어요.

| 문서 | sha256 |
| --- | --- |
| tools-reference.md | b6f1ad3fb0032cba46406875b9c055d156d601f71c1bd98c89b39af1daf807c8 |
| hooks.md | 2d47606a51923554f32df7e157d62e56af10d0172ef71a722debbbf017ec3111 |

- `Glob` 의 입력은 `pattern` 과 선택 필드 `path`(검색할 폴더, 기본은 현재 작업 폴더)이고, `Grep` 은 `path`(파일 또는 폴더)와 `glob`(파일을 거르는 패턴)이에요(hooks).
- `**` 는 폴더를 재귀로 맞춰요. `src/**/*.ts` 는 `src/` 아래의 모든 `.ts` 파일이에요(tools-reference).
- macOS·Linux·WSL 에서는 `Glob`·`Grep` 이 기본 도구 목록에 없고, 특정 설정에서만 돌아와요(tools-reference). 틈 4 가 닿는 것은 그 경우와 Windows 예요.

## Result

틈 2·3·4 는 고쳤고, 틈 1·5 는 승인한 Risks 줄 그대로 알려진 놓침이에요. 새 테스트 네 개는 `54849bcd1e`(테스트만 더한 커밋)에서 실패했고 `b8f2b0805d` 에서 고쳤어요. 아래 verify 명령은 `ad169cddab` 에서 적힌 그대로 돌려 모두 exit 0 이에요. 가드 뮤턴트 줄과 `moai check affected` 결과는 카드의 READY 노트에 있어요.

- AC-1: met — `fp_update_summary_counts_cli_entries_only` 1 passed
- AC-2: met — `fp_link_after_cd` 1 passed
- AC-3: met — `fp_split_glob` 1 passed
- AC-4: met — `hook_path_boundary_cli` 31 passed, 이 파일의 기존 줄은 고치지 않았어요
- AC-5: met — `hook_legacy_cli` 11 passed, 파일은 고치지 않았어요
- AC-6: met — `fp_capabilities_name_the_split_forms` 1 passed
- AC-7: met — `fp_observe_logs_and_allows` 1 passed

승인 뒤에 레인이 Risks 에 한 줄을 더했어요: `path` 아래에 이은 glob 은 글자로만 맞춘다는 알려진 놓침이에요. 다섯 가지 틈에는 들지 않아요.
