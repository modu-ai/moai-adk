---
id: SPEC-20261203-project-hooks-default
title: "MoAI hooks와 statusLine을 프로젝트 .claude/settings.json에 기본으로 설치해요 (첫 실행과 /moai project)"
status: approved
revision: 1
created: 2026-12-03
branch: spec/project-hooks-default-20261203
approval: {by: user, at: 2026-12-03, basis: "리더 결정 노트 12539: 사용자가 리더 창의 선택 질문에서 \"승인 (추천)\"을 골랐어요. 질문은 ① 네 실행 방식의 첫 실행이 hooks 4개와 statusLine을 묻지 않고 쓰고 한 줄로 알림 ② 이미 있는 설정은 덮어쓰지 않음 ③ 실행 전 확인은 호스트의 workspace trust ④ /moai project의 hooks 단계 ready+apply ⑤ next-flow-hooks REQ-14와 hooks-followups D-2 대체를 담았어요. 함께 받은 두 번째 결정: 이 저장소의 .gitignore도 .claude/settings.json을 \"커밋 대상으로 (추천)\" 바꾸고, 커밋 전에 개인 값이 들어 있는지 확인해 settings.local.json으로 옮겨요. 승인 대상 digest는 작성자가 spec show로 확인한 이 개정 1의 값이에요.", digest: "sha256:9f5fc9d91e5b9b3834ce2a0950609d4ed2ede5109bbd7c94e9d7238cb9cfe628"}
---

# MoAI hooks와 statusLine을 프로젝트 .claude/settings.json에 기본으로 설치해요 (첫 실행과 /moai project)

## Intent

새 프로젝트는 MoAI hooks가 없어 가드가 꺼져 있고 상태줄도 안 나와요 — `moai cc -l`로 시작한 프로젝트가 대표 사례예요(노트 12531). 사용자가 "프로젝트에 기본 설치"로 정했고(노트 12531의 사용자 결정), 더 새 사용자 결정(노트 12526)은 네 실행 방식(`moai cc`, `-l`, `-a`, glm)의 첫 실행이 똑같이 `.moai`와 `.claude/settings.json`(MoAI hooks와 statusLine)을 만들되 지금 `git init`·`.moai` 생성처럼 묻지 않고 만들고 한 줄로 알리는 것을 기본으로 골랐어요. 노트 12531의 "계획을 보여 주고 확인받은 뒤 쓰기"는 그 보다 나중 결정이 이기고, 묻는 방식은 이 SPEC이 채택하지 않은 선택지로 기록해요(D-3). 이 변경은 SPEC-20261122-next-flow-hooks REQ-14(사용자가 고른 설정 폴더에만 설치, 프로젝트 기본 설치 금지 — 미구현 계획)를 대체하고, SPEC-20261119-hooks-followups D-2의 `unchanged` 갈래를 그 자신의 Undo 칸이 예고한 대로 `ready`로 바꿔요. 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

## Docs

- 런처 네 형태는 한 길을 타요: `moai cc`, `cc -l`, `cc -a`, glm 호스트 모두 같은 실행 명령이 `-l`/`-a`를 옵션으로 받고, 폴더가 아직 프로젝트가 아니면 `launcher_init::prepare`가 `git init`·project.yaml·CLAUDE.md를 만들어요(src/main.rs의 #2481 초기화 블록, src/launcher_init.rs `prepare`/`settings`). 이 SPEC의 설치는 그 `settings` 단계에 붙어요.
- 쓰이는 묶음은 지금 `moai hooks-apply`가 렌더하는 것과 같아요: `hooks.SessionStart`(matcher 없음, `moai hook-dispatch --host claude --event session-check`), `hooks.PreToolUse` matcher `Bash`(`moai claim-verify . --hook`), `hooks.PreToolUse` matcher `Bash|Write|Edit|MultiEdit|NotebookEdit|Read|Grep|Glob`(`moai hook-dispatch --host claude --event tool-preflight`), `hooks.PostToolUse` matcher `Bash`(`moai hook-receipt --host claude`); 모든 handler는 `{"type":"command","command":…,"timeout":10}`이고 명령은 bare 이름이에요. HOME의 `hook-config.toml`이 켠 경우의 edit-diagnostics 다섯째 항은 지금 규칙 그대로 따라가요(src/hooks.rs HOOK_SET과 hook_set, docs/hooks-generation.md §3).
- statusLine 항목은 `{"type":"command","command":"moai statusline"}`이에요(src/status_line.rs).
- 공식 문서(2026-12-03에 읽음): `.claude/settings.json`은 "commit it so teammates get it"이고 `.claude/settings.local.json`은 커밋 밖이에요(https://code.claude.com/docs/en/settings). hooks는 이벤트 → matcher 그룹 → handler 3층이고 여러 설정 범위에서 합쳐져요(https://code.claude.com/docs/en/hooks). statusLine은 사용자·프로젝트 어디든 둘 수 있어요(https://code.claude.com/docs/en/statusline).
- 확인은 호스트가 들고 있어요: 대화형 세션은 작업 공간 신뢰를 수락하기 전까지 settings 파일의 hooks를 보류하고, 신뢰 전까지 statusLine은 빈칸이에요. `-p`/SDK 세션은 다이얼로그 없이 커밋된 프로젝트 hooks를 실행해요. `/hooks` 메뉴로 읽기 전용 리뷰가 가능해요. 그래서 이 SPEC의 "확인"은 쓰기 전 묻기가 아니라, 쓴 뒤 호스트의 신뢰 다이얼로그와 `/hooks` 리뷰가 확인점이에요.
- 워크트리 세션 커버: 트래킹된 `.claude/settings.json`은 git이 모든 워크트리에 가져다 주고, 상위 폴더의 신뢰가 워크트리까지 확장돼요 — REQ-16이 사용자 범위 hooks를 근거로 들던 "워크트리 커버"를 같은 결과로 내요.
- 속하는 개념: 프로젝트 설정의 소유권 있는 쓰기(claude.rs settings_apply)와 MoAI hook 묶음(hooks.rs).

## Non-goals

- next-flow-hooks의 나머지 결정: fail-open/차단 이분법, 프로젝트 밖 exit 0 규칙, exec 형태, deny 규칙, 세션 체크 의무 — 그대로예요.
- go-generation 훅 스크립트 교체 흐름(go-hooks-apply)과 `moai update`의 재동기화 층(update_hooks는 설치하지 않는 오늘 규칙 유지).
- HOME(`~/.claude`) 설정과 키 — 사용자 결정 분리(P04 HOLD).
- `hooks` 키의 병합 설치 — 사용자 hooks는 conflict고 병합이 아니에요(지금 claude.rs 규칙 유지).
- 묻는 방식(ask-first)의 구현 — 채택하지 않은 선택지로 기록만 해요(D-3).

## Requirements

- REQ-1: When a launch in any of the four forms (`moai cc`, `cc -l`, `cc -a`, the glm host) initializes a project that holds no MoAI hook set, the first-launch initialization shall write the MoAI hook set and the statusLine entry into the project's `.claude/settings.json` without asking · failure: none — a project whose settings already hold the hook set and a status line gets no rewrite.
- REQ-2 (REQ-1): The initialization shall print one line naming the file and the keys it wrote · failure: none — the line names the keys that stayed unchanged when nothing was rewritten.
- REQ-3: The install shall leave a `hooks` key or a `statusLine` entry that the user already set exactly as it is · failure: none — the ownership writer plans a conflict instead of a merge, and the notice names the untouched key.
- REQ-4 (REQ-3): IF the hooks install is refused because the user's `hooks` key owns the file, THEN the launch shall go on without writing the hooks key · failure: none — the refusal names the conflict and the untouched file.
- REQ-5 (REQ-3): IF the user's `hooks` key owns the file, THEN the install shall still write the statusLine entry when no status line exists · failure: none — the two keys install independently and the notice names each one's outcome.
- REQ-6: When `moai project update` plans the hooks step of a project with neither a settings move nor an ownership record, the step shall read `ready` · failure: none — the branch this change replaces kept the step at `unchanged` with a manual-command reason.
- REQ-7 (REQ-6): IF that step's apply runs, THEN the apply shall install the MoAI hook set and the statusLine into the project settings · failure: none — `preview.configured` keeps mirroring `hooks-status`, and the step keeps naming what the settings hold.
- REQ-8: The `.gitignore` that a project initialization writes shall keep `.claude/settings.json` tracked · failure: none — the file lands in the commit teammates clone.
- REQ-9 (REQ-8): The same `.gitignore` shall keep `.claude/settings.local.json` ignored · failure: none — every other path under `.claude/` stays ignored too.
- REQ-10: This repository's own `.gitignore` shall keep `.claude/settings.json` tracked the same way as the generated one · failure: none — the rest of `.claude/` keeps its standing ignore.
- REQ-11: This repository's main checkout `.claude/settings.json` shall name the current hook set after this change · failure: none — the product's own apply path writes it, and its backup keeps the replaced bytes.
- REQ-12: The behavior of everything this SPEC does not touch shall stay exactly as before · failure: none — the change adds install entry points and swaps one update-step branch.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5): 임시 프로젝트에서 첫 `moai cc` 실행(그리고 glm 호스트와 `-l`/`-a`)이 `.claude/settings.json`에 네 훅 그룹과 statusLine을 쓰고 한 줄을 알리는 것, 이미 statusLine이나 사용자 hooks가 있는 프로젝트에서 그 키가 그대로이고 안내가 각 키의 결과를 이름하는 것을 Rust 테스트가 보여 줘요. 훅 설치 테스트는 바꾸기 전에는 실패해요 · verify: `cargo nextest run --locked --offline --test launcher_auto_init`
- AC-2 (REQ-6, REQ-7): 설정 이동도 기록도 없는 프로젝트의 update hooks 단계가 `ready`가 되고 apply가 묶음을 설치하는 것, `preview.configured`가 `hooks-status`를 거울처럼 보여 주는 것을 Rust 테스트가 보여 줘요. 이 테스트들은 지금 `unchanged`를 고정해요 · verify: `cargo nextest run --locked --offline --test project_update_hooks_cli`
- AC-3 (REQ-8, REQ-9, REQ-10): `git check-ignore`로 생성된 `.gitignore`가 `.claude/settings.local.json`은 무시하고 `.claude/settings.json`은 무시하지 않는 것, 이 저장소의 `.gitignore`가 같은 규칙인 것을 Rust 테스트가 보여 줘요 · verify: `cargo nextest run --locked --offline --test launcher_auto_init -E 'test(the_generated_gitignore_tracks_settings_and_ignores_local)'`
- AC-4 (REQ-11): 이 저장소 메인 체크아웃(Plan 6의 폴더)의 `.claude/settings.json`이 현재 hook set을 갖는 것을 읽기 명령으로 보여 줘요 · verify: `moai hooks-plan . --host claude`
- AC-5 (REQ-1..REQ-12): 카드 영수증이 최종 head에서 통과해요 · verify: `moai check affected --card <base>..HEAD`

## Scope

- write: `src/launcher_init.rs`
- write: `src/project_update.rs`
- write: `tests/launcher_auto_init.rs`
- write: `tests/project_update_hooks_cli.rs`
- write: `.gitignore` via `card line-lease` (shared file)
- write: `tools/repo_scans.json` via `card line-lease` (shared file, floor path: the always scan that names the new test as a .gitignore reader, like `include-str-gitignore-block-cli`)
- write: `.moai/specs/SPEC-20261203-project-hooks-default/`
- read-only: `src/hooks.rs`(HOOK_SET·plan/apply 재사용), `src/status_line.rs`(command_of 재사용), `src/claude.rs`(settings_apply·소유권 영수증), `src/main.rs`(런처 한 길 근거)
- forbidden: HOME 수준 설정 파일, 사용자 hooks 키의 병합, go-hooks 교체 흐름 변경

## Plan

1. (했어요) 조사: 런처 한 길(main.rs #2481 블록), 기존 자산(hooks.rs HOOK_SET·plan/apply, status_line.rs, claude.rs settings_apply와 소유권 영수증), REQ-14·D-2 현재 문언과 고정 시험, 공식 문서(settings·hooks·statusline, 2026-12-03 읽음).
2. 승인 뒤: launcher_auto_init과 project_update_hooks_cli에 RED 시험(첫 실행 설치, D-2 갈래 ready, gitignore 규칙)을 넣고 실패를 기록해요.
3. `launcher_init::settings`가 설치를 붙이게 해요 — hooks는 `hooks::plan`/`apply` 경로, statusLine은 `status_line` 경로, 둘은 키별로 독립이고 안내는 한 줄이에요.
4. `project_update.rs`의 D-2 갈래(1477-1489)를 `ready`+apply로 바꾸고 고정 시험 세 개를 새 규칙으로 갱신해요.
5. 생성 `.gitignore`와 이 저장소 `.gitignore`(라인 리스)에 같은 규칙을 반영해요.
6. 메인 체크아웃에 제품 apply 경로로 현재 묶음을 설치하고 AC-4로 확인해요.
7. `moai check affected --card`, SPEC Result.

## Risks

- 신뢰 게이트: 대화형 세션은 신뢰 수락 전까지 훅이 실제로 돌지 않아요 — 안내 줄이 이 점을 이름해요(공식 문서 근거는 Docs).
- 사용자 hooks가 있는 프로젝트는 훅 설치가 conflict로 넘어가요 — statusLine은 독립 설치되고 안내가 각각을 이름해요(REQ-2·REQ-3).
- REQ-6으로 이 저장소의 `.claude/settings.json`이 커밋 대상이 돼요 — 사용자가 승인에서 "커밋 대상으로"로 정했어요(노트 12539). 커밋 전에 지금 파일의 개인 값(절대 경로, 토큰, 개인 권한)을 확인하고 있으면 `settings.local.json`으로 옮기고, 그 확인 결과를 READY에 적어요.
- C-709가 같은 `src/launcher_init.rs`를 고쳐요 — C-709가 먼저 랜딩하고, 이 카드는 감사 전에 그 tip을 머지해요(공유 파일 규칙 ①).
- 실측은 임시 프로젝트에서만 해요. 사용자의 `~/.claude`는 건드리지 않아요.

## Interview

- none: 방향과 기본안은 사용자 결정(노트 12531·12526)과 리더 dispatch가 정했고, 런처 한 길·REQ-14·D-2·공식 문서는 이 세션의 조사로 확인했어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 기본 설치 장소는 프로젝트 `.claude/settings.json`이고 next-flow-hooks REQ-14(사용자가 고른 설정 폴더에만 설치, 프로젝트 기본 금지)를 대체해요 | 사용자 결정 "프로젝트에 기본 설치"(노트 12531); REQ-14는 미구현 계획(draft, Result "Not started.", 시험 없음); 워크트리 커버는 트래킹된 settings + 상위 신뢰 확장으로 같은 결과 | 이 SPEC의 설치를 철회하고 REQ-14 문언으로 되돌리는 개정 |
| D-2 | hooks-followups D-2의 `unchanged` 갈래를 `ready`로 바꿔요 — 그 Undo 칸이 예고한 대체예요 | 그 Undo 칸("다음 SPEC이 AC 13을 바꾸면 이 갈래의 unchanged를 ready로"), 옵션 A 채택(노트 2281이 당시 거절); `preview.configured`와 내용 안내는 살려요 | 갈래를 `unchanged`로 되돌리는 개정 |
| D-3 | 첫 실행은 묻지 않고 쓰고 한 줄로 알려요; 확인받고 쓰는 방식은 채택하지 않은 선택지예요 | 노트 12526(더 새 사용자 결정)이 노트 12531의 "확인받은 뒤 쓰기"에 우선해요; 실제 실행 전 확인점은 호스트의 workspace trust와 `/hooks` 리뷰 | 기본을 ask-first로 바꾸는 개정 |
| D-4 | 이 저장소의 `.gitignore`와 메인 체크아웃 settings도 같은 규칙으로 맞춰요 | 노트 12531 할 일 2·4; settings 교체는 제품 apply 경로로 하고 구 바이트는 backup이 남겨요 | 메인 체크아웃을 이 변경 밖에 두는 개정 |

## Result

- AC-1: met — `launcher_auto_init`의 세 시험이 RED(커밋 8500049522, tdd red 기록, 두 체크 모두 test-failure exit 100)였고 GREEN(커밋 85d4179946)에서 통과해요. 네 실행 형태(`cc`, `cc -l`, `cc -a`, `glm`) 각각의 첫 실행이 `.claude/settings.json`에 훅 4항목(SessionStart 세션검사, PreToolUse Bash claim-verify, PreToolUse 광역 tool-preflight, PostToolUse receipt, timeout 10)과 statusLine(`moai statusline`)을 묻지 않고 쓰고, 안내 줄이 파일을 이름하며, 두 번째 실행은 아무것도 다시 쓰지 않아요. 사용자 hooks·statusLine은 그대로고 안내가 이름해요(훅이 conflict여도 statusLine은 독립 설치).
- AC-2: met — `project_update_hooks_cli`의 두 시험을 `unchanged` 고정에서 `ready`+apply(argv `hooks-apply`, digest 동봉)로 전환해 RED 확인 뒤 통과시켰어요. `preview.configured`는 여전히 `hooks-status`를 거울처럼 보여요.
- AC-3: met — 생성된 `.gitignore`가 `.claude/settings.local.json`은 무시하고 `.claude/settings.json`은 무시하지 않는 것(`git check-ignore` 판정), 이 저장소 `.gitignore`의 같은 규칙(디렉터리 규칙 `/.claude/` 두 곳을 `/.claude/*` + 재포함으로 교체 — `.moai` 블록 선례, 라인 리스로 씀)을 시험이 보여요.
- AC-4: met — 메인 체크아웃에 제품 경로로 적용했어요: `hooks-plan` = unchanged(훅은 이미 현재 묶음); statusLine은 사용자 편집값(영수증 owned ≠ 파일)이라 `claude-settings-plan`이 conflict + confirm_token을 주었고 `claude-settings-apply --confirm-replace`로 교체(state=replaced, 구 바이트는 `.moai/settings-backups/20261203T074956Z-project`에 보존, 적용 뒤 파일의 statusLine은 `moai statusline` 재판독). 개인 값 점검(승인 조건): settings.json에 토큰·개인 permissions는 없었고 경로형 값은 statusLine 하나 — 그 개인 값(`$HOME` 형 명령 + refreshInterval 60)은 `.claude/settings.local.json`에 이미 있어 이동 없이 확인만 했어요.
- AC-5: met — 카드 영수증이 최종 head에서 통과해요(요약 줄은 카드 READY에 인용). clean-checkout 규칙(C-676)과 리더 지시에 따라 영수증은 `git worktree add --detach` 새 워크트리에서 `cargo build --bin moai`로 만든 브랜치 자체 바이너리로 실행했어요.

구현 순서 기록: 첫 실행 설치는 statusLine을 먼저, hooks를 나중에 써요. 소유권 plan은 baseline(영수증이 소유)에 있는데 desired 맵에 없는 키를 제거로 계획하기 때문에, hooks를 먼저 써 두면 그다음 statusLine plan이 방금 쓴 hooks를 제거 대상으로 만들어요. statusLine을 먼저 쓰면 그다음 hooks apply는 자기 키 하나만 이름해 방금 쓴 statusLine을 그대로 둬요. 이 순서는 launcher_auto_init의 사용자 키 보존 시험이 고정해요.

한계: 신뢰 게이트로 대화형 세션은 사용자가 작업 공간을 신뢰하기 전까지 훅이 실제로 돌지 않아요(호스트의 확인점). 비-claude 프로필과 사용자 hooks conflict 갈래는 이 변경 전 규칙을 유지해요(시험 23개 중 해당 갈래들 통과).
