---
id: SPEC-20261217-hook-security-cleanup
title: "보안·훅 정리 묶음: 커밋 전 비밀 스캔 훅, 쓰기 경계 체크아웃 소유, 훅 실패 차단, 비밀 모양 이름 숨김(결정 298·301)"
status: approved
revision: 2
created: 2026-12-17
approval: {by: user, at: 2026-12-18, basis: "사용자 승인 2026-12-18 16:30 KST: SPEC-20261217-hook-security-cleanup 2판 (워크트리 소유 = 시작 체크아웃 + 보유 예약 워크트리), 리더 채팅 AskUserQuestion '승인'", digest: "sha256:006a7222cc34e2994c6d17d9dd846cb57690ad3ea36e1d62c9c80552b9857914"}
---

# 보안·훅 정리 묶음: 커밋 전 비밀 스캔 훅, 쓰기 경계 체크아웃 소유, 훅 실패 차단, 비밀 모양 이름 숨김(결정 298·301)

## Intent

later.md가 묶음으로 남겼던 보안·훅 정리 네 항목(카드 본문이 인용한 백업 줄 49·84·115·116, 결정 298·301)을 한 SPEC으로 정의해요. 지금 상태는: (1) 설치되는 pre-commit git 훅은 공백·충돌 표시만 보고 스테이징 바이트의 비밀은 안 봐요. (2) 쓰기 경계가 세션 체크아웃 소유를 cwd 따라가기로 정해서, 세션이 일하던 체크아웃이 아닌 곳으로 cwd가 표류하면 표류한 곳의 소유를 얻어요. (3) 설치되는 훅은 `onFailure`를 쓰지 않아서 훅이 실패·패닉해도(호스트 규칙상 exit 101·1은 비차단) 호출이 그대로 진행돼요. (4) leftovers 계획의 폴더 fact가 비밀 모양 파일 이름을 그대로 보여줘요(apply 영수증은 이미 세고 안 여는 규칙인데 계획이 없어요). 훅·권한 코드라 티어 2라서 이 SPEC의 승인이 구현과 랜딩의 조건이고, 무엇을 약하게 하지 않는지는 Risks에 적어요.

2판(2026-12-18)은 1판 승인 질문에서 사용자가 고른 "수정 지시: 워크트리 소유"(리더 노트 15590)를 받아 (2)를 고쳐요. 1판은 소유를 시작 폴더(`CLAUDE_PROJECT_DIR`)로만 묶어서, 레인이 기본 체크아웃에서 시작해 `EnterWorktree`로 자기 카드 워크트리에 들어가 일하는 흐름의 쓰기를 모두 `other-checkout`으로 거절했어요. 2판은 소유를 시작 체크아웃과 이 세션이 보유한 카드의 워크트리로 정해요.

## Docs

사용자 프로젝트에서 달라지는 것은 네 가지예요. 첫째, git 훅 기능이 설치하는 `pre-commit`이 기존 공백·충돌 표시 검사 뒤에 `moai pre-commit-scan`을 함께 돌려요. 이번 변경에서 비밀 검사는 observe(기록만)로 시작해 커밋을 막지 않고, 매치가 있으면 파일 이름과 개수만 적힌 경고 줄을 표준 오류에 남겨요. moai를 PATH에서 찾지 못하면 커밋을 거절하고, 한 커밋만 건너뛰는 방법(`git commit --no-verify`)을 같이 알려줘요. 둘째, 카드 예약을 가진 세션의 쓰기 경계는 소유 체크아웃을 둘로 정해요: 세션이 시작된 체크아웃(`CLAUDE_PROJECT_DIR`)과 그 세션이 보유한 예약이 기록한 워크트리예요. 이 둘이 아닌 같은 저장소의 다른 체크아웃 파일 쓰기(cwd가 표류해서 들어간 곳 포함)는 `other-checkout` 거절이 되고, 이유가 소유 체크아웃을 밝혀요. 예약이 없는 세션과 장부를 읽을 수 없는 경우는 종전처럼 cwd가 든 체크아웃이 소유예요. 셋째, 설치되는 훅 중 호출을 거절할 수 있는 판정 훅(claim guard, tool preflight, bash·write boundary)에 `onFailure: "block"`이 붙어요(Claude Code 2.1.295+): 훅이 실패하면 exit 2와 같이 막아요. 판정 훅이 패닉하면 진입부가 고정 거절(`hook-panic`)로 답해요. 넷째, leftovers 계획의 폴더 fact가 비밀 모양 이름(`.env`, `id_rsa`, `*.pem` 등)을 목록에 보여주지 않고 개수만 말해요.

## Non-goals

- 비밀 검사의 차단(enforce) 전환과 그 스위치는 이 SPEC 밖이에요. 막는 검사는 observe로 시작하고, 차단 전환은 별도의 기록된 결정으로 받아요.
- bash 경계(`src/hook_bash_boundary.rs`)의 체크아웃 정의는 그대로예요(세션 cd 가드가 셸 표류를 이미 막아요). 쓰기 경계와 이 정의는 이번 변경부터 일부러 어긋나고, 정렬이 필요해지면 따른 카드로 해요.
- 토큰 표를 넓히거나 줄이지 않아요. live write guard의 `TOKEN_SHAPES`와 개인키 블록 검사를 그대로 재사용해요(표 사본을 더 만들지 않아요).
- git 훅의 Go 세대 인식·재설치 절차와 관리 목록(`pre-commit`, `pre-push`, `reference-transaction`)은 바꾸지 않아요. pre-push·reference-transaction 텍스트는 0 변경이에요.
- leftovers의 apply·revert·영수증 규칙(이미 비밀 모양 이름을 세고 열지 않는)은 그대로예요. 이번에 고치는 것은 계획(미리보기)의 fact뿐이에요.
- 장부에 쓰지 않아요. 쓰기 경계는 예약을 읽기만 하고, 예약의 생성·갱신·해제 규칙은 그대로예요.

## Requirements

- REQ-1: When the managed `pre-commit` hook runs in a repository where the git-hook feature installed it, the hook shall run the staged-additions secret scan (`moai pre-commit-scan`) after the existing `git diff --cached --check` · failure: none — a commit with nothing staged runs the scan over an empty diff and prints nothing.
- REQ-2 (REQ-1): IF the hook cannot start `moai pre-commit-scan` (the program is not found), THEN the hook shall refuse the commit with one fixed stderr line that names `git commit --no-verify` as the way to skip this one commit, and write nothing (D-1).
- REQ-3 (REQ-1): the scanner shall judge the lines the staged diff adds (the `+` lines of `git diff --cached` without the `+++` header, read as UTF-8 lossy) against the access-token shapes and the private-key block header of the live write guard's table (`src/hook_guards.rs` `TOKEN_SHAPES`) and against no other rule.
- REQ-4 (REQ-3): IF at least one added line of a staged file matches, THEN the scanner shall print one stderr line for that file that names the file and the match count, carry no byte of the matched content, and exit 0 with nothing on stdout (observe mode, D-2).
- REQ-5: When the session holds at least one live held card reservation whose worktree is a checkout of the target path's repository, the write boundary shall take as the session's own checkouts the start checkout (the checkout of the same repository that `CLAUDE_PROJECT_DIR` names, when it names one) and the worktree of each such reservation (D-3, D-7) · failure: none — REQ-6 names the cases where this binding does not apply.
- REQ-6 (REQ-5): IF the session holds no live held reservation of this repository, or the card ledger cannot be read, THEN the write boundary shall keep the checkout that holds the hook input `cwd` as the session's own, with the different-repository override of today preserved (SPEC-20261126-hook-write-boundary REQ-3).
- REQ-7 (REQ-5): IF the binding applies and the target path lies in a checkout of the session's repository that is not one of the session's own checkouts (the checkout of a drifted `cwd` included), THEN the handler shall deny the call with the class `other-checkout` and a reason that names the session's own checkouts (REQ-5).
- REQ-8: The hook set generator (`src/hooks.rs`) shall write `onFailure: "block"` on exactly the generated handlers whose judgment refuses a call (the PreToolUse judges: claim guard, tool preflight, bash boundary, write boundary) and on no observe-only handler (receipt, session check, edit diagnostics) (D-4).
- REQ-9: When the entry's dispatch of a judge handler panics, the entry shall print the fixed deny object of class `hook-panic` for a PreToolUse judge, or one fixed stderr line and exit 2 for the others, and carry no byte of the input · failure: none — a failure without a panic is the host's `onFailure: "block"` path of REQ-8, and a receipt that cannot be written is the existing one stderr line.
- REQ-10: When the leftovers plan builds a folder's fact (`held_phrase` of `src/project_update/leftovers.rs`), the plan shall hide every entry name that the name-only secret test (`has_secret_component`) marks and count those names in the fact line instead, and open no file (D-6) · failure: none — a folder with no secret-shaped entry name shows its entries as before.
- REQ-11 (REQ-5): When the write boundary reads the reservations, it shall open the card ledger read-only, write no file and no ledger row, and judge a reservation live only by the ledger's own clock and the session ids of the hook input, the rule `src/hook_guards.rs` uses for the shared-file lease (D-7) · failure: none — a ledger that does not open or read is REQ-6, never a denial of its own.

## Acceptance

- AC-1 (REQ-1, REQ-2): 설치 텍스트가 기존 검사와 스캔을 함께 돌리고, moai 미발견 시 고정 거절 줄(우회 안내 포함)이 나오고 아무것도 쓰지 않아요 · verify: `cargo nextest run -E 'test(pre_commit_scan)'`
- AC-2 (REQ-3): 스캐너가 추가 줄의 토큰 모양·개인키 블록을 표와 같게 판정해요(각 모양의 최소 길이 경계, 단어 시작 규칙, 문장 속 접두사 허용 포함) · verify: `cargo nextest run -E 'test(pre_commit_scan)'`
- AC-3 (REQ-4): 매치가 있으면 파일 이름·개수만 적힌 stderr 줄이 나오고 stdout은 비고 exit 0이며, 매치 내용 바이트는 어디에도 안 나와요 · verify: `cargo nextest run -E 'test(pre_commit_scan)'`
- AC-4 (REQ-5, REQ-7, REQ-11): 시작 폴더가 기본 체크아웃이고 카드 워크트리가 예약에 기록된 세션은 그 카드 워크트리 파일을 쓸 수 있고(시작 폴더 ≠ 일하는 체크아웃), 보유하지 않은 같은 저장소의 다른 워크트리와 표류한 cwd의 체크아웃 쓰기는 `other-checkout` 거절이며 이유가 소유 체크아웃을 밝혀요. 예약이 끝났거나 임대가 끝난 워크트리와 다른 세션의 예약은 소유가 아니에요 · verify: `cargo nextest run --test hook_write_boundary_cli -E 'test(binding)'`
- AC-5 (REQ-6): 예약이 없는 세션, 다른 저장소의 예약만 가진 세션, 장부가 없거나 읽을 수 없는 경우는 종전 cwd 규칙과 다른 저장소 우선이 그대로예요 · verify: `cargo nextest run --test hook_write_boundary_cli -E 'test(binding_fallback)'`
- AC-6 (REQ-8): 생성 훅 객체에서 판정 훅에만 `onFailure: "block"`이 있고 관찰 전용 훅에는 없어요 · verify: `cargo nextest run --test hooks_cli -E 'test(on_failure)'`
- AC-7 (REQ-9): 판정 훅의 패닉이 고정 거절(`hook-panic`)로 답하고 입력 바이트를 담지 않아요 · verify: `cargo nextest run --test hook_entry_cli -E 'test(panic)'`
- AC-8 (REQ-10): 비밀 모양 이름(`.env`, `id_rsa`)을 포함한 leftovers 폴더의 계획 fact가 그 이름들을 보여주지 않고 개수를 말하고, 그런 이름이 없는 폴더는 종전과 같아요 · verify: `cargo nextest run --test project_update_leftovers_cli -E 'test(secret_shaped)'`
- AC-9: SPEC 검사가 통과해요 · verify: `moai spec check SPEC-20261217-hook-security-cleanup`

## Scope

- write: `.moai/specs/SPEC-20261217-hook-security-cleanup/**`, `install/git-hooks/pre-commit`(바닥 경로 `install` — 카드가 티어 2인 이유), `src/hooks.rs`·`src/hook_write_boundary.rs`·`src/hook_entry.rs`(바닥 경로 `src/hook`), `src/pre_commit_scan.rs`(신규), `src/git_hooks/**`, `src/project_update/leftovers.rs`, `src/lib.rs`(모듈 한 줄 — 공유 파일, line lease), `src/main.rs`(숨은 동사 등록), `tests/git_hooks_cli.rs`, `tests/hook_write_boundary_cli.rs`, `tests/hooks_cli.rs`, `tests/hook_entry_cli.rs`, `tests/project_update_leftovers_cli.rs`
- read-only: `src/hook_guards.rs`(`TOKEN_SHAPES`·개인키 검사 재사용, `session_ids`와 예약 읽기 규칙 대조), `src/ledger/reservation.rs`(`current_all`·`lease_ended`), `src/go_state.rs`(`has_secret_component`), `src/hook_bash_boundary.rs`(정의 대조), `skills/moai/references/audit.md`(바닥 목록), Claude Code 훅 문서(https://code.claude.com/docs/en/hooks, 2026-12-17 읽음)
- forbidden: `src/hook_bash_boundary.rs`의 체크아웃 정의 변경, `TOKEN_SHAPES` 표의 모양 변경, `install/git-hooks/pre-push`·`reference-transaction` 텍스트, 장부 쓰기, `.claude/**`와 사용자 설정 파일, `docs/later.md`(해당 줄은 이미 카드로 옮겨졌어요)

## Plan

1. pre-commit 스캔: 스캐너 모듈과 숨은 동사를 만들고, `install/git-hooks/pre-commit` 텍스트에 스캔 호출과 moai 미발견 거절을 넣어요. 텍스트가 바뀌므로 이미 설치된 구 텍스트를 기능이 어떤 세대로 알아보는지 `git_hooks_cli` 테스트로 확인하고, 사용자 훅 취급으로 막히는 간극이 있으면 이 카드 안에서 메워요.
2. 쓰기 경계 묶기: 진입부가 HOME을 `Env`에 담아 넘기고, `session_checkout`이 세션의 라이브 보유 예약(읽기 전용 장부)과 `CLAUDE_PROJECT_DIR`로 소유 체크아웃 집합을 만들어요. 예약이 없거나 장부를 못 읽으면 종전 cwd 규칙이에요. 모듈 문서의 "장부를 읽지 않는다"는 문장을 이 읽기 한 곳으로 고쳐 쓰고, 거절 이유가 소유 체크아웃을 밝히게 해요. 표 케이스와 `binding`·`binding_fallback` 테스트를 더하고, 훅 지연이 늘지 않는지 `hook_latency` 측정으로 Result에 적어요.
3. onFailure·패닉: `hooks_object_with_home`의 판정 훅 필드와 진입부의 패닉 가드를 넣고 테스트해요.
4. leftovers fact: `held_phrase`의 비밀 모양 이름 숨김·개수를 넣고 테스트해요.
5. 각 AC의 verify 명령을 실행하고 `moai check affected --card` 카드 검사 수신증으로 마쳐요.
6. 승인 뒤에만 구현해요. 승인 digest를 이 SPEC에 기록하고 `moai card spec <card> <SPEC-ID>`로 연결해요.

## Risks

- 무엇을 약하게 하지 않는지: 네 항목 모두 기존 거절을 넓히거나 새 검사를 더하는 방향이고, 어떤 기존 거절·가드도 빠지지 않아요. REQ-8의 `onFailure: "block"`은 판정 훅에만 붙여서 기록 전용 훅(receipt·session check·edit diagnostics)의 실패가 작업을 막게 하지 않아요. REQ-1의 비밀 검사는 observe로 시작해 커밋을 막지 않아요(D-2, 차단 전환은 별도 결정). REQ-5는 카드 예약을 가진 세션에 한해 소유 판정을 바꾸고, REQ-6이 그 밖의 세션의 cwd 규칙과 다른 저장소 우선을 그대로 보존해요.
- REQ-5의 흐름 영향(1판에서 고친 점): 소유에 보유 예약의 워크트리가 들어가므로, 기본 체크아웃에서 시작해 `EnterWorktree`로 자기 카드 워크트리에 들어가 일하는 레인은 그대로 쓸 수 있어요. 같은 창에서 카드를 바꾸면 새 카드의 예약이 만들어진 뒤 새 워크트리가 소유가 되고, 예약 전의 새 워크트리 쓰기는 거절돼요(`card take` 뒤에 쓴다는 흐름의 규칙과 같아요).
- 예약 없이 워크트리에서 일하는 세션(예: 리더가 랜딩 워크트리를 직접 편집)은 REQ-6으로 종전 cwd 규칙을 받아 달라지지 않아요. 표류 방지는 예약을 가진 세션에만 적용돼요. 예약 없는 세션의 표류는 이 SPEC이 닫지 않는 간극이에요(별도 카드 후보).
- 장부 읽기 비용과 실패: 쓰기 호출마다 장부를 읽기 전용으로 열어요. 장부가 없거나 열리지 않거나 읽히지 않으면 REQ-6의 종전 규칙으로 돌아가요(거절을 늘리지도 줄이지도 않아요). 읽기 지연은 Plan 2에서 측정해 Result에 기록하고, 훅 예산을 넘으면 읽기를 다른 저장소·보호 경로 판정 뒤로 미뤄요.
- pre-commit 텍스트 변경으로 이미 설치된 구 텍스트가 byte-equal 현재 판정에서 벗어나요. 기능의 세대 인식을 Plan 1에서 확인하고 못 알아보는 구 텍스트가 설치를 막는 간극이 보이면 같은 카드에서 메워요(테스트로 고정).
- moai를 PATH에서 못 찾는 환경(GUI 커밋 등)은 REQ-2의 fail-closed로 커밋이 거절돼요. 거절 줄이 `--no-verify`를 밝혀 한 커밋씩 건너뛸 수 있어요. 이 절충(D-1) 대신 warn 폴백을 원하면 승인 때 지시하면 돼요.
- 스캔 오탐: 문장 속 접두사와 테스트 픽스처의 짧은 표본은 표의 최소 길이·단어 시작 규칙이 걸러요(REQ-3이 같은 규칙을 재사용). observe 모드라 걸려도 커밋은 진행되고, Result에 관찰 수를 적어요.

## Interview

- Q1: 이 SPEC 1판을 승인할까요? → A: 수정 지시 "워크트리 소유"(2026-12-17 09:44 KST, 리더 노트 15590). 소유를 시작 폴더만이 아니라 보유 예약의 워크트리까지로 넓혀 2판을 써요.
- Q2: 이 SPEC 2판을 승인할까요? → A: 승인(2026-12-18 16:30 KST, 리더 노트 15733).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | moai 미발견 시 fail-closed(커밋 거절 + `--no-verify` 안내) | 읽을 수 없는 입력을 거절하는 쓰기 경계 원칙(SPEC-20261126-hook-unreadable-input)과 같은 fail-closed; 훅 설치는 moai가 있는 기기에서 일어남 | warn 폴백(스캔 건너뛰고 한 줄 남김)으로 되돌려요 |
| D-2 | 비밀 검사는 observe로 시작, 차단 전환은 별도 결정 | SPEC 템플릿 규칙: 막는 검사는 observe로 시작해 Result에 관찰 수·오탐을 기록 | 기록된 결정으로 차단으로 바꿔요 |
| D-3 | 쓰기 경계의 소유를 시작 체크아웃(`CLAUDE_PROJECT_DIR`)과 세션이 보유한 예약의 워크트리로 정함(1판의 "시작 체크아웃만"을 사용자 지시 "워크트리 소유"로 대체) | later.md 84(카드 본문) + 공식 문서(2026-12-17 읽음): project_dir은 시작 폴더 고정, hook 입력 cwd는 작업 폴더를 따라움 — 표류한 cwd가 소유를 옮기는 간극을 닫되, 레인이 시작 폴더 밖의 자기 카드 워크트리에 쓰는 흐름은 지켜요 | cwd 규칙으로 되돌려요 |
| D-4 | `onFailure: "block"`은 호출을 거절할 수 있는 판정 훅에만 | 공식 문서(2026-12-17 읽음): onFailure는 훅 실패를 exit 2처럼 막음(2.1.295+); 관찰 전용 훅 실패의 차단은 부작용 | 해당 훅에서 필드를 빼요 |
| D-5 | 훅 패닉은 거절로: 진입부 catch 후 고정 거절 | later.md 116; exit 101은 호스트 규칙상 비차단이라 가드 없이는 우회돼요 | 가드를 빼면 onFailure 경로만 남아요 |
| D-6 | leftovers 계획 fact는 비밀 모양 이름을 숨기고 개수만 | later.md 115 + apply 영수증의 기존 규칙("세고 열지 않음", leftovers_archive 모듈 문서)과 정합 | 표시 복구는 이름 한도 안에서 |
| D-7 | 보유 워크트리를 장부 읽기 전용으로 알아내요(A). 비교한 안: (A) 장부 reservation의 worktree 읽기, (B) `.claude/worktrees/` 아래 경로 규칙, (C) 세션이 워크트리에 들어갈 때 남는 기록 파일 | (A) tool preflight 훅이 이미 같은 읽기(`open_read_only`, `current_all`, 라이브 임대 판정, 읽을 수 없으면 허용)를 하고 보유 사실이 장부에 이미 있어요. (B)는 다른 레인의 워크트리도 같은 폴더 아래라 `other-checkout`이 막으려는 쓰기를 구분하지 못해요. (C)는 입장 시점에 훅이 없어 핸들러가 파일을 써야 하고, 쓰기 없는 판정이라는 훅 계약을 깨요 | 장부 읽기를 빼면 REQ-6의 종전 cwd 규칙이 남아요 |

## Result

구현 커밋은 `7e0468ae36..HEAD`의 네 개예요(leftovers, onFailure·패닉, pre-commit 스캔, 쓰기 경계 묶기). 아래 명령은 세션 id를 비운 채 실행했고 모두 exit 0이에요. 레인 세션 id가 살아 있으면 `hooks_cli`의 `mixed_line_*` 세 테스트가 세션이 레인이라는 이유로 실패해요(이번 변경과 무관).

### 바뀐 곳

| REQ | 경로 | 내용 |
| --- | --- | --- |
| REQ-1, REQ-2 | `install/git-hooks/pre-commit`, `src/git_hooks/mod.rs`, `src/git_hooks/update.rs` | 기존 `git diff --cached --check` 뒤에 `moai pre-commit-scan`을 돌려요. moai를 못 찾으면 `--no-verify` 안내가 든 고정 한 줄로 거절해요. 이전 여섯 줄 텍스트는 이전 세대(`Kind::Older`, 계획 키 `older_hooks`)로 알아봐서 저장본을 남기고 교체하며 되돌릴 수 있어요. 사용자가 고친 이전 텍스트는 사용자 훅으로 남겨요 |
| REQ-3, REQ-4 | `src/pre_commit_scan.rs`(신규), `src/lib.rs`, `src/main.rs` | 추가 줄을 `TOKEN_SHAPES`와 개인키 헤더로만 판정하고, 파일 이름과 개수만 stderr에 적고 stdout은 비운 채 exit 0이에요(observe) |
| REQ-5, REQ-6, REQ-7, REQ-11 | `src/hook_write_boundary.rs`, `src/hook_entry.rs` | 라이브 보유 예약이 있는 세션은 시작 체크아웃과 예약 워크트리만 소유로 보고, 그 밖의 같은 저장소 체크아웃은 `other-checkout`으로 거절하며 이유가 소유 체크아웃을 밝혀요. 장부는 읽기 전용으로 열고, 예약이 없거나 장부를 못 읽으면 종전 cwd 규칙이에요. 세션 id는 훅 입력에서만 읽어서, 입력에 올바른 id가 없는 세션은 cwd 규칙으로 돌아가요 |
| REQ-8 | `src/hooks.rs` | 생성 훅 중 판정 훅에 `onFailure: "block"`을 써요 |
| REQ-9 | `src/hook_entry.rs` | 판정 훅 디스패치의 패닉을 잡아 PreToolUse 판정은 고정 거절(`hook-panic`), 나머지는 stderr 한 줄과 exit 2로 답해요. 테스트용 입력 필드 `moai_test_panic`은 디버그 빌드에만 있고 릴리스 빌드에는 스위치가 없어요 |
| REQ-10 | `src/project_update/leftovers.rs` | `held_phrase`가 비밀 모양 이름을 숨기고 개수로 말해요. 파일은 열지 않아요 |

REQ-8의 간극: `src/hooks.rs`가 만드는 훅은 claim guard, tool preflight, receipt, session check, edit diagnostics뿐이고, bash 경계와 쓰기 경계 훅은 이 저장소 어디서도 생성·연결되지 않아요. 그래서 `onFailure: "block"`은 생성되는 판정 훅 둘(claim guard, tool preflight)에만 붙어요. 종전 `moai-cli` 훅 세트는 일부러 바꾸지 않았어요.

### 추가한 테스트

- `tests/pre_commit_scan_cli.rs`(신규): `pre_commit_scan_counts_a_staged_token_by_file_name_and_never_echoes_it`, `pre_commit_scan_prints_nothing_for_a_clean_or_empty_staged_diff`, `pre_commit_scan_reads_only_added_lines_not_removed_or_context_lines`, `pre_commit_scan_lists_each_file_with_its_own_count_in_path_order`, `pre_commit_scan_judges_the_token_table_at_its_edges`, `pre_commit_scan_counts_a_private_key_header_and_a_plus_plus_line`, `pre_commit_scan_outside_a_repository_says_so_once_and_exits_zero`, `pre_commit_scan_hook_keeps_the_whitespace_check_and_adds_the_scan`, `pre_commit_scan_hook_without_moai_refuses_with_one_fixed_line_and_writes_nothing`, `pre_commit_scan_hook_refuses_a_real_commit_without_moai_and_no_verify_skips_it`
- `tests/git_hooks_cli.rs`: `recognition_the_older_pre_commit_text_is_pinned_and_differs_from_the_shipped_one`, `recognition_the_older_pre_commit_text_is_an_older_generation_not_a_user_hook`, `recognition_an_edited_older_pre_commit_text_stays_the_users`, `lifecycle_the_older_pre_commit_text_is_replaced_saved_and_reverted`
- `tests/hook_write_boundary_cli.rs`: `binding_owned_worktree_allowed_unowned_worktree_denied`, `binding_reason_names_the_owned_checkouts`, `binding_ended_lease_and_other_session_do_not_own`, `binding_reads_the_ledger_without_writing`, `binding_fallback_no_ledger_unreadable_ledger_and_no_reservation`, `binding_fallback_ended_lease_other_session_and_other_repository`, `binding_latency_is_measured_and_reported`
- `tests/hooks_cli.rs`: `on_failure_block_is_on_the_pre_tool_use_judges_only`, `on_failure_is_not_written_on_the_edit_diagnostics_hook`, `on_failure_is_not_written_in_the_legacy_hook_set`, `on_failure_block_reaches_the_written_settings`
- `tests/hook_entry_cli.rs`: `panic_in_a_pre_tool_use_judge_prints_the_fixed_hook_panic_deny`, `panic_in_the_session_context_handler_prints_one_stderr_line_and_exits_2`, `panic_guard_leaves_a_handler_that_did_not_panic_alone`, `panic_seam_outside_a_moai_project_changes_nothing`
- `tests/project_update_leftovers_cli.rs`: `leftover_plan_fact_hides_secret_shaped_names_and_counts_them`

### 인수 기준 결과

- AC-1: met — `cargo nextest run -E 'test(pre_commit_scan)'` 14 passed, exit 0
- AC-2: met — 같은 명령(최소 길이 경계, 단어 시작 규칙, 문장 속 접두사 포함)
- AC-3: met — 같은 명령(파일 이름·개수만 stderr, stdout 비움, exit 0)
- AC-4: met — `cargo nextest run --test hook_write_boundary_cli -E 'test(binding)'` 7 passed, exit 0
- AC-5: met — `cargo nextest run --test hook_write_boundary_cli -E 'test(binding_fallback)'` 2 passed, exit 0
- AC-6: met — `cargo nextest run --test hooks_cli -E 'test(on_failure)'` 4 passed, exit 0
- AC-7: met — `cargo nextest run --test hook_entry_cli -E 'test(panic)'` 4 passed, exit 0
- AC-8: met — `cargo nextest run --test project_update_leftovers_cli -E 'test(secret_shaped)'` 2 passed, exit 0
- AC-9: met — `moai spec check SPEC-20261217-hook-security-cleanup` errors 0, warnings 0, exit 0

### 측정과 관찰

- 훅 지연(디버그 빌드, 부하 약 11, 호출 40회씩 세 번 반복): 장부를 읽지 않을 때 중앙값 3.7 ms, 예약 없이 장부를 읽을 때 4.5-4.7 ms, 라이브 예약이 있을 때 4.7-4.9 ms예요. 최악값은 5.7-6.6 ms이고, 쓰기 호출당 약 1 ms가 늘어요. 처음 한 번 덮어쓰지 않은 실행에서 막 빌드한 바이너리의 최악값이 약 1초로 나왔는데, 장부 읽기가 아니라 콜드 스타트 때문이에요.
- REQ-1 observe 모드의 실제 관찰 수(매치 건수, 오탐)는 아직 없어요. Risks의 스캔 오탐 항목에 그대로 남겨 두고, 관찰 창이 지난 뒤 기록해요. 차단 전환은 별도 결정이에요.
