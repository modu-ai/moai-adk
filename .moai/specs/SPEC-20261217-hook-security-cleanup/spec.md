---
id: SPEC-20261217-hook-security-cleanup
title: "보안·훅 정리 묶음: 커밋 전 비밀 스캔 훅, 쓰기 경계 체크아웃 소유, 훅 실패 차단, 비밀 모양 이름 숨김(결정 298·301)"
status: draft
revision: 1
created: 2026-12-17
---

# 보안·훅 정리 묶음: 커밋 전 비밀 스캔 훅, 쓰기 경계 체크아웃 소유, 훅 실패 차단, 비밀 모양 이름 숨김(결정 298·301)

## Intent

later.md가 묶음으로 남겼던 보안·훅 정리 네 항목(카드 본문이 인용한 백업 줄 49·84·115·116, 결정 298·301)을 한 SPEC으로 정의해요. 지금 상태는: (1) 설치되는 pre-commit git 훅은 공백·충돌 표시만 보고 스테이징 바이트의 비밀은 안 봐요. (2) 쓰기 경계가 세션 체크아웃 소유를 cwd 따라가기로 정해서, 세션이 시작된 체크아웃이 아닌 곳으로 표류하면 표류한 곳의 소유를 얻어요. (3) 설치되는 훅은 `onFailure`를 쓰지 않아서 훅이 실패·패닉해도(호스트 규칙상 exit 101·1은 비차단) 호출이 그대로 진행돼요. (4) leftovers 계획의 폴더 fact가 비밀 모양 파일 이름을 그대로 보여줘요(apply 영수증은 이미 세고 안 여는 규칙인데 계획이 없어요). 훅·권한 코드라 티어 2라서 이 SPEC의 승인이 구현과 랜딩의 조건이고, 무엇을 약하게 하지 않는지는 Risks에 적어요.

## Docs

사용자 프로젝트에서 달라지는 것은 네 가지예요. 첫째, git 훅 기능이 설치하는 `pre-commit`이 기존 공백·충돌 표시 검사 뒤에 `moai pre-commit-scan`을 함께 돌려요. 이번 변경에서 비밀 검사는 observe(기록만)로 시작해 커밋을 막지 않고, 매치가 있으면 파일 이름과 개수만 적힌 경고 줄을 표준 오류에 남겨요. moai를 PATH에서 찾지 못하면 커밋을 거절하고, 한 커밋만 건너뛰는 방법(`git commit --no-verify`)을 같이 알려줘요. 둘째, 쓰기 경계가 세션의 소유 체크아웃을 `CLAUDE_PROJECT_DIR`(세션이 시작된 폴더, 공식 문서상 작업 폴더를 따라가지 않음)로 정해요. 시작 체크아웃 밖의 같은 저장소 다른 체크아웃 파일 쓰기는 `other-checkout` 거절로 바뀌고, 이유가 시작 체크아웃을 밝혀요. 셋째, 설치되는 훅 중 호출을 거절할 수 있는 판정 훅(claim guard, tool preflight, bash·write boundary)에 `onFailure: "block"`이 붙어요(Claude Code 2.1.295+): 훅이 실패하면 exit 2와 같이 막아요. 판정 훅이 패닉하면 진입부가 고정 거절(`hook-panic`)로 답해요. 넷째, leftovers 계획의 폴더 fact가 비밀 모양 이름(`.env`, `id_rsa`, `*.pem` 등)을 목록에 보여주지 않고 개수만 말해요.

## Non-goals

- 비밀 검사의 차단(enforce) 전환과 그 스위치는 이 SPEC 밖이에요. 막는 검사는 observe로 시작하고, 차단 전환은 별도의 기록된 결정으로 받아요.
- bash 경계(`src/hook_bash_boundary.rs`)의 체크아웃 정의는 그대로예요(세션 cd 가드가 셸 표류를 이미 막아요). 쓰기 경계와 이 정의는 이번 변경부터 일부러 어긋나고, 정렬이 필요해지면 따른 카드로 해요.
- 토큰 표를 넓히거나 줄이지 않아요. live write guard의 `TOKEN_SHAPES`와 개인키 블록 검사를 그대로 재사용해요(표 사본을 더 만들지 않아요).
- git 훅의 Go 세대 인식·재설치 절차와 관리 목록(`pre-commit`, `pre-push`, `reference-transaction`)은 바꾸지 않아요. pre-push·reference-transaction 텍스트는 0 변경이에요.
- leftovers의 apply·revert·영수증 규칙(이미 비밀 모양 이름을 세고 열지 않는)은 그대로예요. 이번에 고치는 것은 계획(미리보기)의 fact뿐이에요.

## Requirements

- REQ-1: When the managed `pre-commit` hook runs in a repository where the git-hook feature installed it, the hook shall run the staged-additions secret scan (`moai pre-commit-scan`) after the existing `git diff --cached --check` · failure: none — a commit with nothing staged runs the scan over an empty diff and prints nothing.
- REQ-2 (REQ-1): IF the hook cannot start `moai pre-commit-scan` (the program is not found), THEN the hook shall refuse the commit with one fixed stderr line that names `git commit --no-verify` as the way to skip this one commit, and write nothing (D-1).
- REQ-3 (REQ-1): the scanner shall judge the lines the staged diff adds (the `+` lines of `git diff --cached` without the `+++` header, read as UTF-8 lossy) against the access-token shapes and the private-key block header of the live write guard's table (`src/hook_guards.rs` `TOKEN_SHAPES`) and against no other rule.
- REQ-4 (REQ-3): IF at least one added line of a staged file matches, THEN the scanner shall print one stderr line for that file that names the file and the match count, carry no byte of the matched content, and exit 0 with nothing on stdout (observe mode, D-2).
- REQ-5: When `CLAUDE_PROJECT_DIR` names a checkout of the same repository as the target path, the write boundary shall take that checkout as the session's own checkout (D-3) · failure: none — the variable unset, a folder outside every checkout, or a folder of another repository keeps the session-checkout rule of SPEC-20261126-hook-write-boundary REQ-3.
- REQ-6 (REQ-5): IF `CLAUDE_PROJECT_DIR` is unset or names a folder that is no checkout of the target path's repository, THEN the write boundary shall keep the checkout that holds the hook input `cwd` as the session's own, with the different-repository override of today preserved (REQ-5).
- REQ-7 (REQ-5): IF the target path lies in a checkout of the session's repository other than the session's own checkout, THEN the handler shall deny the call with the class `other-checkout` and a reason that names the session's start checkout (REQ-5).
- REQ-8: The hook set generator (`src/hooks.rs`) shall write `onFailure: "block"` on exactly the generated handlers whose judgment refuses a call (the PreToolUse judges: claim guard, tool preflight, bash boundary, write boundary) and on no observe-only handler (receipt, session check, edit diagnostics) (D-4).
- REQ-9: When the entry's dispatch of a judge handler panics, the entry shall print the fixed deny object of class `hook-panic` for a PreToolUse judge, or one fixed stderr line and exit 2 for the others, and carry no byte of the input · failure: none — a failure without a panic is the host's `onFailure: "block"` path of REQ-8, and a receipt that cannot be written is the existing one stderr line.
- REQ-10: When the leftovers plan builds a folder's fact (`held_phrase` of `src/project_update/leftovers.rs`), the plan shall hide every entry name that the name-only secret test (`has_secret_component`) marks and count those names in the fact line instead, and open no file (D-6) · failure: none — a folder with no secret-shaped entry name shows its entries as before.

## Acceptance

- AC-1 (REQ-1, REQ-2): 설치 텍스트가 기존 검사와 스캔을 함께 돌리고, moai 미발견 시 고정 거절 줄(우회 안내 포함)이 나오고 아무것도 쓰지 않아요 · verify: `cargo nextest run -E 'test(pre_commit_scan)'`
- AC-2 (REQ-3): 스캐너가 추가 줄의 토큰 모양·개인키 블록을 표와 같게 판정해요(각 모양의 최소 길이 경계, 단어 시작 규칙, 문장 속 접두사 허용 포함) · verify: `cargo nextest run -E 'test(pre_commit_scan)'`
- AC-3 (REQ-4): 매치가 있으면 파일 이름·개수만 적힌 stderr 줄이 나오고 stdout은 비고 exit 0이며, 매치 내용 바이트는 어디에도 안 나와요 · verify: `cargo nextest run -E 'test(pre_commit_scan)'`
- AC-4 (REQ-5, REQ-6, REQ-7): `CLAUDE_PROJECT_DIR`가 같은 저장소의 체크아웃이면 소유가 그 체크아웃으로 묶여요 — 시작 체크아웃 밖의 워크트리 쓰기는 other-checkout 거절(이유가 시작 체크아웃을 밝힘), 변수 미설정·저장소 밖이면 종전 cwd 규칙과 다른 저장소 우선이 그대로예요 · verify: `cargo nextest run --test hook_write_boundary_cli -E 'test(binding)'`
- AC-5 (REQ-8): 생성 훅 객체에서 판정 훅에만 `onFailure: "block"`이 있고 관찰 전용 훅에는 없어요 · verify: `cargo nextest run --test hooks_cli -E 'test(on_failure)'`
- AC-6 (REQ-9): 판정 훅의 패닉이 고정 거절(`hook-panic`)로 답하고 입력 바이트를 담지 않아요 · verify: `cargo nextest run --test hook_entry_cli -E 'test(panic)'`
- AC-7 (REQ-10): 비밀 모양 이름(`.env`, `id_rsa`)을 포함한 leftovers 폴더의 계획 fact가 그 이름들을 보여주지 않고 개수를 말하고, 그런 이름이 없는 폴더는 종전과 같아요 · verify: `cargo nextest run --test project_update_leftovers_cli -E 'test(secret_shaped)'`
- AC-8: SPEC 검사가 통과해요 · verify: `moai spec check SPEC-20261217-hook-security-cleanup`

## Scope

- write: `.moai/specs/SPEC-20261217-hook-security-cleanup/**`, `install/git-hooks/pre-commit`(바닥 경로 `install` — 카드가 티어 2인 이유), `src/hooks.rs`·`src/hook_write_boundary.rs`·`src/hook_entry.rs`(바닥 경로 `src/hook`), `src/pre_commit_scan.rs`(신규), `src/git_hooks/**`, `src/project_update/leftovers.rs`, `src/lib.rs`(모듈 한 줄 — 공유 파일, line lease), `src/main.rs`(숨은 동사 등록), `tests/git_hooks_cli.rs`, `tests/hook_write_boundary_cli.rs`, `tests/hooks_cli.rs`, `tests/hook_entry_cli.rs`, `tests/project_update_leftovers_cli.rs`
- read-only: `src/hook_guards.rs`(`TOKEN_SHAPES`·개인키 검사 재사용), `src/go_state.rs`(`has_secret_component`), `src/hook_bash_boundary.rs`(정의 대조), `skills/moai/references/audit.md`(바닥 목록), Claude Code 훅 문서(https://code.claude.com/docs/en/hooks, 2026-12-17 읽음)
- forbidden: `src/hook_bash_boundary.rs`의 체크아웃 정의 변경, `TOKEN_SHAPES` 표의 모양 변경, `install/git-hooks/pre-push`·`reference-transaction` 텍스트, `.claude/**`와 사용자 설정 파일, `docs/later.md`(해당 줄은 이미 카드로 옮겨졌어요)

## Plan

1. pre-commit 스캔: 스캐너 모듈과 숨은 동사를 만들고, `install/git-hooks/pre-commit` 텍스트에 스캔 호출과 moai 미발견 거절을 넣어요. 텍스트가 바뀌므로 이미 설치된 구 텍스트를 기능이 어떤 세대로 알아보는지 `git_hooks_cli` 테스트로 확인하고, 사용자 훅 취급으로 막히는 간극이 있으면 이 카드 안에서 메워요.
2. 쓰기 경계 묶기: `session_checkout`의 같은 저장소 프로젝트 우선 규칙과 시작 체크아웃을 밝히는 거절 이유를 넣고, 표 케이스를 더해요.
3. onFailure·패닉: `hooks_object_with_home`의 판정 훅 필드와 진입부의 패닉 가드를 넣고 테스트해요.
4. leftovers fact: `held_phrase`의 비밀 모양 이름 숨김·개수를 넣고 테스트해요.
5. 각 AC의 verify 명령을 실행하고 `moai check affected --card` 카드 검사(runner=actions-linux 수신증)로 마쳐요.
6. 승인 뒤에만 구현해요. 승인 digest를 이 SPEC에 기록하고 `moai card spec <card> <SPEC-ID>`로 연결해요.

## Risks

- 무엇을 약하게 하지 않는지: 네 항목 모두 기존 거절을 넓히거나 새 검사를 더하는 방향이고, 어떤 기존 거절·가드도 빠지지 않아요. REQ-8의 `onFailure: "block"`은 판정 훅에만 붙여서 기록 전용 훅(receipt·session check·edit diagnostics)의 실패가 작업을 막게 하지 않아요. REQ-1의 비밀 검사는 observe로 시작해 커밋을 막지 않아요(D-2, 차단 전환은 별도 결정). REQ-5는 소유 판정을 바꾸지만 REQ-6이 cwd 규칙과 다른 저장소 우선을 그대로 보존해요.
- REQ-5의 흐름 영향: 소유가 시작 체크아웃에 묶이므로, 같은 호스트 프로세스에서 다른 체크아웃으로 옮겨 일하는 세션(같은 창 카드 교대, 재시작 뒤 워크트리 재입장)은 시작 폴더가 그 체크아웃이 아니면 그 체크아웃 파일 쓰기가 거절돼요. 세션은 일하는 체크아웃에서 시작해야 해요. 이 저장소 자체는 moai 훅을 설치하지 않아(프로젝트 `.claude/settings.json` 없음, 2026-12-17 확인) 지금 레인 작업에는 영향이 없어요.
- pre-commit 텍스트 변경으로 이미 설치된 구 텍스트가 byte-equal 현재 판정에서 벗어나요. 기능의 세대 인식을 Plan 1에서 확인하고 못 알아보는 구 텍스트가 설치를 막는 간극이 보이면 같은 카드에서 메워요(테스트로 고정).
- moai를 PATH에서 못 찾는 환경(GUI 커밋 등)은 REQ-2의 fail-closed로 커밋이 거절돼요. 거절 줄이 `--no-verify`를 밝혀 한 커밋씩 건너뛸 수 있어요. 이 절충(D-1) 대신 warn 폴백을 원하면 승인 때 지시하면 돼요.
- 스캔 오탐: 문장 속 접두사와 테스트 픽스처의 짧은 표본은 표의 최소 길이·단어 시작 규칙이 걸러요(REQ-3이 같은 규칙을 재사용). observe 모드라 걸려도 커밋은 진행되고, Result에 관찰 수를 적어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | moai 미발견 시 fail-closed(커밋 거절 + `--no-verify` 안내) | 읽을 수 없는 입력을 거절하는 쓰기 경계 원칙(SPEC-20261126-hook-unreadable-input)과 같은 fail-closed; 훅 설치는 moai가 있는 기기에서 일어남 | warn 폴백(스캔 건너뛰고 한 줄 남김)으로 되돌려요 |
| D-2 | 비밀 검사는 observe로 시작, 차단 전환은 별도 결정 | SPEC 템플릿 규칙: 막는 검사는 observe로 시작해 Result에 관찰 수·오탐을 기록 | 기록된 결정으로 차단으로 바꿔요 |
| D-3 | 쓰기 경계의 소유를 `CLAUDE_PROJECT_DIR`(세션 시작 체크아웃)에 묶음 | later.md 84(카드 본문) + 공식 문서(2026-12-17 읽음): project_dir은 시작 폴더 고정, hook 입력 cwd는 작업 폴더를 따라움 — 표류한 cwd가 소유를 옮기는 간극을 닫음 | cwd 규칙으로 되돌려요 |
| D-4 | `onFailure: "block"`은 호출을 거절할 수 있는 판정 훅에만 | 공식 문서(2026-12-17 읽음): onFailure는 훅 실패를 exit 2처럼 막음(2.1.295+); 관찰 전용 훅 실패의 차단은 부작용 | 해당 훅에서 필드를 빼요 |
| D-5 | 훅 패닉은 거절로: 진입부 catch 후 고정 거절 | later.md 116; exit 101은 호스트 규칙상 비차단이라 가드 없이는 우회돼요 | 가드를 빼면 onFailure 경로만 남아요 |
| D-6 | leftovers 계획 fact는 비밀 모양 이름을 숨기고 개수만 | later.md 115 + apply 영수증의 기존 규칙("세고 열지 않음", leftovers_archive 모듈 문서)과 정합 | 표시 복구는 이름 한도 안에서 |

## Result

(구현 전) 2026-12-17 1판 초안. 승인 digest와 구현·측정 결과는 승인 뒤에 기록해요.
