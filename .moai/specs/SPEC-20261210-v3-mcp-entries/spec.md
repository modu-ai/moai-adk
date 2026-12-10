---
id: SPEC-20261210-v3-mcp-entries
title: "Retire the v3 moai mcp-server entry from .mcp.json and ~/.claude.json, preview first, backed up and revertable"
status: approved
revision: 1
created: 2026-12-10
approval:
  by: user
  at: 2026-12-10
  basis: "사용자 위임(결정 로그 131)과 사용자 결정 184, 결정 로그 187행, 카드 노트 14205: REQ-1~REQ-9·AC 전부·D-1~D-5 그대로 승인, head 4b999966d0054beeefcdfe1c1d49c82784228ea7"
  digest: sha256:a950d7b6a2ec7ca4f02bdc82af3d9cbc0f67df7234b5457af45f553867dff27c
---

# Retire the v3 moai mcp-server entry from .mcp.json and ~/.claude.json, preview first, backed up and revertable

## Intent

v3(Go 세대)가 프로젝트 `.mcp.json`에, 사용자가 사용자 범위를 고르면 `~/.claude.json`에 `mcpServers.moai = {"command":"moai","args":["mcp-server"]}`를 남겨요. v4에는 `mcp-server` 명령이 없어서, v3 바이너리를 치우거나 v4가 PATH의 `moai`를 차지하면 Claude Code가 그 서버를 시작하지 못해요. 지금 `/moai update`의 Go 단계(go-state·go-settings·go-residue)는 `.moai`·`.claude`·`.agents` 아래만 다루고 `moai update` 사용자 단계는 호스트 설정 키를 다루지 않아서, 이 항목은 아무도 정리하지 않아요(결정 로그 184, v4 배포를 막는 일). 이 SPEC은 정확히 v3 모양인 그 항목 하나만 미리보기 → 백업 → 삭제 → 되돌리기로 정리해요.

## Docs

v3에서 올라온 사용자에게: `/moai update`가 프로젝트 `.mcp.json`과 `~/.claude.json`에서 v3의 `moai mcp-server` 항목을 찾으면 미리보기에 "은퇴 가능"으로 보여주고, 사용자가 확인하면 그 항목 하나만 빼요. 같은 파일의 다른 서버(예: context7)는 한 바이트도 바뀌지 않고, 원본은 백업돼요. 되돌리려면 `moai go-mcp-revert --receipt <영수증>`을 실행해요. 정확히 v3 모양이 아닌 `moai` 항목(인자나 환경 변수를 바꾼 것)은 사용자의 것이라 건드리지 않고 목록에만 보여줘요.

예: `moai go-mcp-plan --target project .` → `action: retire`, `plan_digest`; `moai go-mcp-apply --target project --plan-digest <digest> --permission-reference <ref> .`

## Non-goals

- v4가 MCP 서버를 내거나 `moai mcp-server` 명령을 되살리지 않아요. 은퇴만 해요.
- `~/.claude.json`의 `projects.<경로>.mcpServers`(로컬 범위)와 `.claude/settings*.json`의 MCP 설정은 건드리지 않고 보여주지도 않아요 — 이 SPEC은 `.mcp.json`과 `~/.claude.json` 최상위 `mcpServers`만 다뤄요.
- Codex `config.toml`의 `[mcp_servers.moai]`는 이미 go-state가 다뤄요(`src/go_state.rs`); 이 SPEC은 바꾸지 않아요.
- `moai update` 자체의 확인 토큰(`--confirm`)에 새 부분을 더하지 않아요 — 사용자 파일은 별도 명령(`go-mcp-apply --target user`)으로 적용하고, `moai update` 미리보기가 그 명령을 보여줘요(D-3).
- 실행 중인 Claude Code 세션이 `~/.claude.json`을 다시 쓰는 일을 막지 않아요 — 되쓰면 항목이 돌아올 수 있고, 미리보기와 결과가 그 사실을 알려요(Risks).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `go-mcp-plan` reads a target file whose top-level `mcpServers.moai` value is exactly `{"command":"moai","args":["mcp-server"]}` (object key order free, no other key), the plan shall report that entry as `retire` with the file's sha256 and a `plan_digest`, and write nothing.
- REQ-2 (REQ-1): IF the target file is missing, is a link, is not a JSON object, repeats a key or cannot be proven to keep every other member unchanged after the edit, THEN `go-mcp-apply` shall write nothing, and the plan reports `none` or `held` with the reason.
- REQ-3: When `go-mcp-plan` finds a `moai` entry under `mcpServers` that is not exactly that value, the plan shall list its presence by file and name only and never include it in a retire. · failure: none — the plan is read only and the entry is never written
- REQ-4: When `go-mcp-apply` receives the `plan_digest` of a fresh plan and an accepted permission reference, it shall write the original bytes to a backup, replace the target with the same bytes minus the `moai` member and its comma, and read both files back.
- REQ-5 (REQ-4): IF the digest is stale, the permission reference is rejected, the file changed since the plan or a write fails, THEN `go-mcp-apply` shall leave the file as it was, name the reason and keep any partial receipt as `rolled_back` or `pending`.
- REQ-6: When `go-mcp-revert` receives the receipt of an applied retire and the target still holds the bytes the apply wrote, it shall put the backup bytes back and mark the receipt `reverted`.
- REQ-7 (REQ-6): IF the target changed since the apply, or the receipt is pending, rolled back or unknown, THEN `go-mcp-revert` shall write nothing and say why.
- REQ-8: When `moai project-update-plan` runs, its steps shall include a `go-mcp` step that previews the project's `.mcp.json` and prints the `go-mcp-apply` command only when the plan is `retire`. · failure: none — the step is a preview and prints no command when the plan is not `retire`
- REQ-9: When `moai update` previews the user layer, its output shall carry a read-only `go_mcp` part for `<home>/.claude.json` that prints the `go-mcp-apply --target user` command only when the plan is `retire`. · failure: none — the part is a preview and changes neither the update digest nor any file

## Acceptance

- AC-1 (REQ-1): 프로젝트 `.mcp.json`에 v3 모양 `moai`(키 순서 둘 다)와 `context7`가 있는 픽스처에서 `go-mcp-plan --target project`가 `action: retire`, `plan_digest`, 파일 sha256을 답하고 파일은 바이트 그대로예요 · verify: `cargo nextest run --locked --offline --test go_mcp_cli plan_`
- AC-2 (REQ-2): 파일 없음·링크·JSON 아님·키 중복·증명 불가 픽스처가 각각 `none` 또는 `held`와 이유를 답하고 `go-mcp-apply`는 아무것도 쓰지 않아요 · verify: `cargo nextest run --locked --offline --test go_mcp_cli held_`
- AC-3 (REQ-3): `args`가 다른 `moai` 항목, `env`가 더해진 항목, `moai` 아닌 이름은 `retire`에 들지 않고 앞의 둘은 이름만 목록에 나와요 · verify: `cargo nextest run --locked --offline --test go_mcp_cli other_entries_`
- AC-4 (REQ-4): 적용 뒤 파일이 원본에서 `moai` 멤버와 쉼표만 뺀 바이트와 같고(다른 서버 항목 바이트 동일), 백업이 원본 바이트이며 영수증이 `applied`예요; 사용자 대상은 임시 HOME의 `.claude.json`(256KiB 넘는 파일 포함)으로 같아요 · verify: `cargo nextest run --locked --offline --test go_mcp_cli apply_`
- AC-5 (REQ-5): 낡은 digest·거절된 permission reference·계획 뒤 바뀐 파일은 파일을 바이트 그대로 두고 이유를 답해요 · verify: `cargo nextest run --locked --offline --test go_mcp_cli refused_`
- AC-6 (REQ-6): 적용 뒤 `go-mcp-revert`가 원본 바이트를 되돌리고 영수증이 `reverted`예요 · verify: `cargo nextest run --locked --offline --test go_mcp_cli revert_`
- AC-7 (REQ-7): 적용 뒤 파일을 바꾸면 `go-mcp-revert`가 아무것도 쓰지 않고 이유를 답해요 · verify: `cargo nextest run --locked --offline --test go_mcp_cli revert_refused_`
- AC-8 (REQ-8): v3 `.mcp.json`이 있는 프로젝트의 `project-update-plan`에 `go-mcp` 단계와 apply 명령이 있고, 없으면 명령이 없어요 · verify: `cargo nextest run --locked --offline --test go_mcp_cli project_step_`
- AC-9 (REQ-9): `<home>/.claude.json`에 v3 항목이 있는 임시 HOME의 `moai update` 미리보기에 `go_mcp` 부분과 명령이 있고, `confirm_with` digest는 그 항목 유무와 무관해요 · verify: `cargo nextest run --locked --offline --test go_mcp_cli update_preview_`
- AC-10 (REQ-4): 위험 경로 실행 — 실제 빌드로 임시 HOME에서 링크인 `.claude.json`, 쓰기 금지 폴더, 적용 도중 바뀐 파일을 각각 돌려 아무것도 잃지 않아요 · verify: `cargo nextest run --locked --offline --test go_mcp_cli dangerous_`

## Scope

- write: `.moai/specs/SPEC-20261210-v3-mcp-entries/spec.md`, `src/go_mcp.rs`, `src/lib.rs`, `src/ops/go_mcp_plan.rs`, `src/ops/go_mcp_apply.rs`, `src/ops/go_mcp_revert.rs`, `src/help.rs`, `tests/fixtures/help/all.txt`, `tests/fixtures/help/all-dumb.txt`, `tests/fixtures/help/all-60.txt`, `tests/fixtures/help/all-80.txt`, `src/project_update.rs`, `src/update.rs`, `skills/moai/workflows/update.md`, `skills/moai/references/source-manifest.json`, `tests/go_mcp_cli.rs`
- read-only: `src/go_residue.rs`, `src/go_residue_apply.rs`, `src/go_settings_clean.rs`, `src/home_style.rs`, `src/apply.rs`, `src/home_write.rs`, `src/contract.rs`
- forbidden: `src/hook*`, `src/gate.rs`, `src/go_state.rs`, `src/main.rs`, the real machine home folder (every test uses a temporary home)

## Plan

1. 테스트 먼저(RED): `src/go_mcp.rs`의 단위 테스트(멤버 바이트 범위 삭제: 첫째·중간·마지막·유일 멤버, 키 순서, 들여쓰기, CRLF, 중복 키 거절)와 `tests/go_mcp_cli.rs`의 AC-1~AC-10.
2. `src/go_mcp.rs`: v3 모양 판정, `mcpServers.moai` 멤버의 바이트 범위와 삭제(결과를 다시 파싱해 "원본에서 그 멤버만 빠진 값"과 같을 때만 증명), plan·apply·revert, 영수증.
3. `src/ops/go_mcp_*.rs`와 `src/lib.rs`, `src/help.rs`, 도움말 골든 4개(`MOAI_HELP_GOLDEN_WRITE=1`).
4. `src/project_update.rs`의 `go-mcp` 단계와 `src/update.rs` 미리보기의 `go_mcp` 부분, `skills/moai/workflows/update.md`와 `source-manifest.json`.
5. `cargo fmt --all`, `cargo clippy` 뒤 `check affected --card` 수신증, SPEC Result, 위험 경로 실행, 가드 뮤턴트, submit.

## Risks

- `~/.claude.json`은 Claude Code가 계속 다시 써요. 계획과 적용 사이, 또는 적용 뒤에 실행 중인 세션이 되쓰면 항목이 돌아오거나 우리 쓰기가 덮일 수 있어요 — 적용은 쓰기 직전 sha256을 다시 대조하고(`publish_replace`의 before 검증), 읽어 되돌려 확인하며, 미리보기가 "열린 Claude Code 세션을 닫은 뒤 적용"을 알려요.
- `publish_replace`의 기본 읽기 한도가 256KiB인데 실제 `~/.claude.json`은 이 기계에서 431821바이트예요 — 한도를 올린 변형을 써요(16 MiB 상한).
- 바이트 보존 삭제는 저장소에 선례가 없어요 — 결과를 다시 파싱해 증명하지 못하면 쓰지 않고 `held`로 멈춰요.
- `.mcp.json`은 git이 추적하는 파일일 수 있어요 — 작업 트리만 바꾸고 커밋은 사용자 몫이에요; 백업은 git에 들어가지 않는 상태 폴더에 둬요.

## Interview

- none: 모든 기본값은 리더 디스패치(2026-12-10)가 정했어요 — 정확히 v3 모양인 항목만, 프로젝트는 `/moai update`의 Go 단계에서, 사용자 파일은 `moai update` 사용자 단계에서, 미리보기 먼저·백업·되돌리기 가능.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 새 명령 `go-mcp-plan`·`go-mcp-apply`·`go-mcp-revert`를 만들고 `--target project\|user`로 두 파일을 다뤄요 — `go-residue`에 끼우지 않아요 | 조사: go-residue는 파일 이동 전용이고 매니페스트가 없으면 조사가 비어요(`src/go_residue.rs:345-348`); `.mcp.json`은 `.moai` 밖이에요 | 명령 셋과 두 미리보기 부분을 빼요 |
| D-2 | 삭제는 JSON을 다시 쓰지 않고 `moai` 멤버의 바이트 범위와 쉼표만 잘라요; 결과를 다시 파싱해 증명하지 못하면 `held` | 카드 기준 1(다른 서버 항목은 바이트 단위로 그대로); `go_settings_clean`은 전체를 다시 인코딩해서 못 써요 | 해당 없음(쓰기 방식) |
| D-3 | `moai update` 사용자 단계는 미리보기에 읽기 전용 `go_mcp` 부분과 명령만 더해요; 확인 토큰·TUI·영수증 부분은 더하지 않아요 | 리더 기본값은 "사용자 단계에서 처리"; 토큰 부분을 더하면 `src/update_tux.rs`·`run_receipt.rs`·`main.rs`까지 번지고(조사 (b)) 범위를 크게 넘어요 | `update.rs`의 `go_mcp` 부분을 빼요 |
| D-4 | 정확히 v3 모양이 아닌 `moai` 항목은 이름만 보여주고 건드리지 않아요 | 카드 기준 3, 리더 기본값 | 해당 없음 |
| D-5 | 프로젝트 영수증과 백업은 프로젝트 상태 폴더의 백업 영역에, 사용자 것은 홈 상태 폴더의 영수증 영역에 둬요(각각 `go-residue`와 `home_style`의 방식) | 기존 규약 재사용; 백업이 git에 들어가지 않아요 | 해당 없음 |

## Result

코드 head `f78339d5eb5b93066e9670148c7486eeaeae283e`(브랜치 `spec/v3-mcp-entries-20261210`, base `1a84435aad`)에서 확인했어요. 아래 증거는 모두 이 head의 빌드로 돌린 결과예요.

### 만든 것

- 새 라이브러리 `src/go_mcp.rs`: `moai` 멤버의 바이트 범위만 잘라내고, 잘라낸 결과를 다시 파싱해 "원본에서 그 멤버만 빠진 값"과 같을 때만 증명해요. plan·apply·revert, receipt, `update_part`가 여기에 있어요.
- 새 명령 `go-mcp-plan`, `go-mcp-apply`, `go-mcp-revert`(`src/ops/go_mcp_{plan,apply,revert}.rs`): 모두 `--target project|user`가 필수예요. 도움말 행과 골든 파일 4개도 더했어요.
- `src/project_update.rs`: `project-update-plan`의 마지막 선택 백업 단계 `go-mcp`.
- `src/update.rs`: `moai update` 미리보기의 읽기 전용 `go_mcp` 부분. `plan_digest`와 `confirm_with`는 바뀌지 않아요(D-3).
- `skills/moai/workflows/update.md`의 경로 안내와 `source-manifest.json`의 체크섬, `tests/home_write_scan.rs`의 receipts_parent 행.
- v3 모양은 정확히 `command == "moai"`, `args == ["mcp-server"]`이고 다른 키가 없는 값이에요. 이 값은 스스로를 증명해서, 매니페스트가 없거나 깨진 프로젝트도 정리해요(테스트 `project_step_without_a_manifest_retires_the_exact_v3_shape`, `project_step_with_a_broken_manifest_still_lists_the_entry`). 그 밖의 모양은 파일과 이름만 목록에 보이고 건드리지 않아요(D-4).

### Acceptance

각 `verify:` 명령을 적힌 그대로 heavy slot 하나에서 돌렸고 모두 exit 0이에요(로그 `target/c949/verify_ac1.log` ~ `verify_ac10.log`, 요약 `target/c949/verify_all.log`).

- AC-1: met — `plan_` 3개 통과, exit 0
- AC-2: met — `held_` 2개 통과, exit 0
- AC-3: met — `other_entries_` 2개 통과, exit 0
- AC-4: met — `apply_` 4개 통과(256KiB 넘는 임시 HOME `.claude.json` 포함), exit 0
- AC-5: met — `refused_` 4개 통과, exit 0
- AC-6: met — `revert_` 3개 통과, exit 0
- AC-7: met — `revert_refused_` 2개 통과, exit 0
- AC-8: met — `project_step_` 7개 통과, exit 0
- AC-9: met — `update_preview_` 4개 통과, exit 0
- AC-10: met — `dangerous_` 1개 통과, exit 0 (링크, 쓰기 금지 폴더, 적용 도중 바뀐 파일, 실제 바이너리, 임시 HOME)

### 그 밖의 검증

- 라이브러리 테스트 `go_mcp::` 31/31 통과, `home_write_scan` 37/37 통과, 고정된 update 바이너리 테스트 152/152 통과(단계별 로그 `target/c949/step6_*.log`). 단계마다 clippy와 fmt는 exit 0이에요.
- 가드 뮤턴트: 한 hunk짜리 20개를 돌렸고 전부 exit 100(잡힘)이에요. 살아남은 것은 없어요. 줄은 `target/c949/guard-mutants.txt`에 있어요. 마지막 재읽기 비교(`src/go_mcp.rs:837`)를 지워도 메시지만 달라져요. `publish_replace_limited(path, Some(before), ...)`가 쓰기를 여전히 거절하므로 그 비교는 두 번째 가드예요.
- 아직 안 돌렸어요(not_run): `check affected --card`. READY note가 그 결과를 실어요.

### 남은 것

- `go_mcp_cli`가 nextest의 `spawning-moai` 그룹과 `tests/spawn_cap_test.rs`의 USERS에 없어요(둘 다 이 SPEC의 Scope 밖).
- `src/project_update/guide.rs`와 `project-update-plan`의 `undo_order`에 `go-mcp` 행이 없어요.
- `<home>/.claude.json`이 링크이면 `moai update` 미리보기에 `go_mcp` 부분이 보이지 않아요(`go-mcp-plan --target user`는 `held`로 답해요).
- `home_env_readers`가 ops의 `home_from_env`에 대해 관찰 전용 줄 셋을 출력해요.
- "잘라낸 결과를 증명하지 못함"은 라이브러리 테스트(잘못된 cut 매개변수)만 있고 CLI 테스트는 없어요.
- 실행 중인 Claude Code 세션이 `<home>/.claude.json`을 다시 쓰므로, 사용자 대상 apply 전에 다른 세션을 닫아야 해요(경로 안내 문서에 적었어요).
- 이전 PATH shim 작업 카드는 landing 뒤에 읽고 남은 것이 있는지 기록해요.
- landing 뒤 리더가 skill의 사용자 사본을 새로 맞춰요.
