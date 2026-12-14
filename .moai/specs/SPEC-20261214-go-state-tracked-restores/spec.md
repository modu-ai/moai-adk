---
id: SPEC-20261214-go-state-tracked-restores
title: "go-state 적용이 git이 추적하는 .moai 파일을 작업 트리에서 지우지 않아요"
status: approved
revision: 1
created: 2026-12-14
approval: {by: user, at: 2026-12-14, basis: "사용자 선택(리더 채팅, \"권장값대로 승인 (권장)\", 2026-12-14 12:02 KST; 리더 USER-DECISION 노트 15196, 결정 로그 645행)", digest: "sha256:dd1ac5c7b24f72ca501283e1190f4ec19a09b0ffc06e2f43ec8a661ece4555cd"}
---

# go-state 적용이 git이 추적하는 .moai 파일을 작업 트리에서 지우지 않아요

## Intent

`moai go-state-apply`는 Go 세대 `.moai/`를 백업으로 옮기고 일부 파일만 되돌려 복사해요. 그래서 git이 추적하던 파일이 작업 트리에서 지워져요(GitHub #3254: 추적 파일 399개 중 330개). 원인은 셋이에요: SPEC 문서의 `token`·`key` 같은 단어를 자격 증명으로 판정하고, `=`나 `\`가 든 SPEC 문서를 "JSON/TOML 분류 불가"로 빼고, Go 매니페스트가 기록한 파일은 되돌리지 않아요. 적용이 추적 파일을 지우지 않게 하고, 그럴 수 없으면 `.moai/`를 옮기지 않아요.

이 SPEC은 `SPEC-20261126-go-state-restore-rule`의 REQ-2·D-2(기록된 파일은 백업에 둠), REQ-4·REQ-5(내용 판정)를 **git이 추적하는 파일과 SPEC 문서에 한해** 바꿔요. 그 밖의 규칙(표식은 되돌리지 않음, 충돌이면 아무것도 쓰지 않음, revert는 바이트 그대로)은 그대로예요.

## Docs

Go 3.x 프로젝트를 v4로 옮기는 사람을 위한 것이에요. git에 커밋한 `.moai/` 파일은 옮긴 뒤에도 제자리에 남아요. 옮길 수 없는 추적 파일이 있으면 미리보기가 `.moai/`를 그대로 두고 어느 파일 때문인지 알려 줘요. Go 도구의 표식 파일 세 개와 업데이트 락은 백업으로만 가고, 미리보기 경고에 이름이 나와요. 복사하지 않는 파일 수는 분류별로 경고에 나와요.

## Interview

- none: 초안을 쓸 때까지 사용자에게 물은 것은 없어요. 선택지는 Decisions에 있고 승인 때 함께 물어요.

## Non-goals

- `.claude/`나 프로젝트 루트에서 적용이 옮기는 추적 파일.
- restores에 conflict가 있을 때 적용 명령을 내는 문제(GitHub #3252, 다음 작업).
- `go-residue` 단계의 후보 규칙, 영수증 형식과 크기 한도.
- git 저장소가 아닌 프로젝트의 동작 변경.

## Requirements

- REQ-1: When `go-state-plan` plans the move of a Go `.moai/` folder, it shall give every tracked regular file under `.moai/` a restore row that copies it, whatever the Go manifest records or the file's content says, save the files of REQ-2 and REQ-6.
- REQ-2 (REQ-1): IF a tracked file cannot be given such a row (a secret name, a link or special file, over the file limit, unreadable, or under `backups/`), THEN `go-state-plan` shall keep the `.moai` item as `leave` with a reason that gives the number of such files, at most 20 of their paths and the cause of each.
- REQ-3: IF the project or a folder above it holds a `.git` entry and the tracked list cannot be read, THEN `go-state-plan` shall keep the `.moai` item as `leave` with that reason.
- REQ-4: The restore judgement of an untracked `.md` file under `specs/` shall refuse it for a credential word or a sensitive decoded JSON or TOML value only, never for its shape.
- REQ-5: The `go-state-plan` warnings shall give the number of restore rows that are not copied, for each action.
- REQ-6: The `go-state-plan` warnings shall name each tracked Go marker file or update lock that the apply leaves only in the backup (`manifest.json`, `config/config.yaml`, `config/sections/system.yaml`, `.update.lock`).

## Acceptance

- AC-1 (REQ-1, REQ-6): in a throwaway git repository with committed SPEC documents that hold `token`, `=` and `\|`, committed manifest-recorded files (`README.md`, `decisions/`, `evolution/`) and committed Go markers, after the apply every committed file but the named markers has the same bytes at the same path, `git status --porcelain -- .moai` shows a deletion only for the named markers, and the preview warnings name them · verify: `cargo nextest run --offline --locked --test go_state_cli -E 'test(tracked_restore_)'`
- AC-2 (REQ-2): a tracked secret-named file, a tracked link, a tracked file over the limit and a tracked file under `backups/` each leave the `.moai` item as `leave` with the path in its reason, and an apply changes nothing under `.moai/` · verify: `cargo nextest run --offline --locked --test go_state_cli -E 'test(tracked_restore_)'`
- AC-3 (REQ-3): with an unreadable git index the `.moai` item is `leave` with that reason · verify: `cargo nextest run --offline --locked --test go_state_cli -E 'test(tracked_restore_)'`
- AC-4 (REQ-4): an untracked SPEC `.md` with frontmatter, `=` and `\|` is `copy`, and one that holds `api_key` stays `excluded_secret` · verify: `cargo nextest run --offline --locked --test go_state_cli -E 'test(tracked_restore_)'`
- AC-5 (REQ-5): the plan warnings and the go-state step's preview warnings give the number not copied for each action · verify: `cargo nextest run --offline --locked --test go_state_cli --test update_end_to_end_cli -E 'test(tracked_restore_)'`
- AC-6 (REQ-1): the existing go-state, update and migration tests pass · verify: `cargo nextest run --offline --locked --test go_state_cli --test go_state_classes_cli --test go_state_digest_cli --test go_state_preview_cli --test go_state_blocked_folders_cli --test go_state_no_manifest_cli --test update_end_to_end_cli --test migration_fixture --test project_update_plan_cli`

## Scope

- write: `.moai/specs/SPEC-20261214-go-state-tracked-restores/spec.md`
- write: `src/go_state.rs`
- write: `src/migrate.rs`
- write: `tests/go_state_cli.rs`
- write: `tests/update_end_to_end_cli.rs`
- write: `tests/fixtures/home_isolation/binary_without_home.txt`
- read-only: `src/state_root.rs`, `src/home_state.rs`, `src/worktree_include.rs`, `src/project_update.rs`, `tests/go_state_classes_cli.rs`, `tests/go_state_digest_cli.rs`
- forbidden: 설정 파일(`.md`가 아닌 것)의 자격 증명 검사 약화, 비밀 이름 파일 열기, 파일 삭제, 영수증 형식 변경, `src/go_residue*.rs`, 사용자 실제 HOME과 실제 프로젝트(테스트는 일회용 저장소), `CLAUDE.md`

## Plan

1. RED: `tracked_restore_` 테스트(AC-1~AC-5)를 일회용 저장소로 쓰고 실패를 기록해요.
2. `src/migrate.rs`에 SPEC 문서용 판정(단어 필터와 JSON·TOML 해석만)을 더해요. 기존 `sensitive_content`는 그대로 둬요.
3. `src/go_state.rs`: 적용 전에 `git ls-files -z -- .moai`로 추적 목록을 읽고(실패하면 REQ-3), 복원 계획이 추적 파일을 `copy`로 두게 해요. 추적 목록에서 복사·이동되지 않는 파일을 계산해 폴더 유지 사유와 경고를 만들어요.
4. 이 변경으로 달라지는 기존 픽스처만 고치고, 관련 테스트와 카드 체크, guard mutant, 일회용 저장소에서 실제 적용을 돌려요.

## Risks

- 추적 파일이 지워지는 것을 막는 쪽으로 틀리게 해요: 판정이 애매하면 `.moai/`를 옮기지 않아요.
- macOS에서 git이 돌려주는 파일 이름과 디스크의 유니코드 정규화가 다르면 폴더를 옮기지 않는 쪽으로 걸릴 수 있어요.
- 되돌아온 Go 템플릿 파일이 나중에 선택 단계인 `go-residue`의 보관 후보로 보일 수 있어요(D-5).
- 다음 작업(#3252)이 같은 판정 자리를 고쳐요. 이 변경을 먼저 랜딩해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 추적 중인 Go 표식 3개와 업데이트 락은 백업에만 두고 미리보기 경고에 이름을 보여요. 적용 뒤 git에는 이 파일들의 삭제가 보여요. 카드 기준 1의 "하나도"에 이 예외를 둬요. | 되돌리면 새 `.moai/`가 Go 세대로 다시 읽혀요. Go 템플릿은 이 파일들을 git에서 빼지 않아서, 막으면 `.moai/`를 커밋한 프로젝트 대부분이 옮길 수 없어요. 사용자 문서가 아니라 Go 도구의 파일이에요. | 대안: 추적을 해제(`git rm --cached`)할 때까지 `.moai/`를 옮기지 않아요 |
| D-2 | 추적 중이어도 비밀 이름 파일(`.env*`, `credentials*`, `*.key`, `*.pem` 등)은 열지 않고, 그런 파일이 있으면 `.moai/`를 옮기지 않아요. | "비밀 이름은 열지 않는다"는 기존 규칙을 지켜요. 지워지는 파일도 없어요. | 대안: 이미 저장소에 있으니 복사해요 |
| D-3 | 추적하지 않는 SPEC `.md`는 `=`·`\` 모양 때문에 빼지 않고, 자격 증명 단어와 JSON·TOML 해석 검사는 남겨요. | 문서는 설정 파일이 아니에요. 복사해도 같은 프로젝트의 같은 경로예요. 단어 목록이 놓치는 `AWS_KEY=…` 같은 줄은 함께 복사돼요. | 대안: frontmatter로 시작하는 파일만 |
| D-4 | 막을 때는 `.moai` 항목만 `leave`로 둬요. 증명된 `.claude/` 항목은 이어서 옮길 수 있어요. | 작업 트리·중첩 저장소 때와 같은 방식이라 변경이 가장 작아요. | 대안: go-state 단계 전체의 명령을 보류해요 |
| D-5 | 되돌아온 Go 템플릿을 `go-residue` 후보에서 빼는 일은 이번 범위에 넣지 않아요. | 선택 단계이고 추적 경고를 함께 보여요. 오늘 배포 범위를 작게 유지해요. | 후속 작업 |

## Result

구현 커밋 `f5a359bfdb` (macOS에서 확인, Linux·Windows는 확인하지 않음).

바뀐 것

- `src/go_state.rs`: `git ls-files -z -- .moai`로 추적 목록을 읽어요. 추적 파일은 Go 매니페스트 기록과 내용에 상관없이 `copy` 행을 받아요. 옮기면 지워질 추적 파일이 남거나 목록을 못 읽으면 `.moai`를 `leave`로 두고 사유와 경고를 내요. 복사하지 않는 행 수를 분류별로 경고에 넣어요.
- `src/migrate.rs`: SPEC 문서용 `sensitive_document`를 더했어요. `sensitive_content`는 그대로예요.
- `tests/go_state_cli.rs`: `tracked_restore_` 테스트를 더했어요.
- `tests/update_end_to_end_cli.rs`: `tracked_restore_` 테스트 하나를 더하고, `shape_e` 픽스처는 `.moai/status_line.sh`를 커밋에서 뺐어요. 기존 단언은 바꾸지 않았어요.
- `tests/fixtures/home_isolation/binary_without_home.txt`: 새 테스트가 임시 `HOME`을 지정해서 `tests/go_state_cli.rs` 줄을 지웠어요(`home_isolation_scan` 요구, 목록은 줄기만 해요). 그 파일의 기존 테스트는 전처럼 환경을 비운 채 실행돼요.

확인

| 실행 | exit | 결과 |
| --- | --- | --- |
| RED (`tracked_restore_`, 소스 변경 전) | 100 | 8 실패, 1 통과 |
| AC-1~AC-4 verify | 0 | 8/8 |
| AC-5 verify | 0 | 9/9 |
| AC-6 verify | 0 | 373/373 |
| 관련 테스트 타깃 37개 | 0 | 680 통과, 1 skip |
| `--lib` (`go_state::`, `migrate::`) | 0 | 30/30 |
| clippy `-D warnings` (lib, 바꾼 테스트 타깃 2개), `cargo fmt --all --check` | 0 | 경고 없음 |
| guard mutant 12개 | 100 | 모두 테스트가 잡음 |
| 일회용 저장소에 빌드한 바이너리로 실제 적용 | 0 | 아래 |

실제 적용: `token`과 `a=b`가 든 SPEC, 기록된 README, 표식을 커밋한 저장소는 적용 뒤 `git status`에 표식 2개의 삭제만 보였고 미리보기가 그 이름을 말했어요. 추적 링크를 커밋한 저장소는 `.moai`가 `leave`였고 적용 전후 `.moai`의 해시가 같았어요.

남은 것

- `status_line.sh` 같은 Go 템플릿을 커밋한 프로젝트는 `go-state` 적용 뒤 파일이 남아요. 하지만 선택 단계 `go-residue`의 `--bundle proven` 명령까지 실행하면 그 추적 파일이 `.moai/backups/`로 옮겨져 git에 삭제로 보여요. 적용 전 미리보기에는 항목의 `tracked: true`만 있고, 경고 문장은 적용 결과에 나와요(D-5, 후속 작업).
- 대소문자가 다른 인덱스 경로(`.MoAI/`)는 확인하지 않았어요.
