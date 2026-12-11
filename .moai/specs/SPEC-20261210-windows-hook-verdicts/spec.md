---
id: SPEC-20261210-windows-hook-verdicts
title: "The hook path judgments read Windows paths: verbatim and drive-absolute forms are normalized before a verdict"
status: approved
approval: {by: user, at: 2026-12-11, basis: "USER-DECISION C-978 note 14430 — 사용자가 리더 채팅에서 승인(결정 로그 211행), moai spec show의 digest를 직접 읽어 확인", digest: "sha256:672366d5b5744c1e9d300c3249ad7c622d23b96660450f9b0a60576ed9483c82"}
revision: 1
created: 2026-12-11
---

# The hook path judgments read Windows paths: verbatim and drive-absolute forms are normalized before a verdict

## Intent

Windows 릴리스 체크 run 48619187701(NeXT e66480fc41)에서 hooks_cli 10개가 실패했어요(로그 사본: 메인 체크아웃 target/leader/run-48619187701-failed.log). 두 갈래예요. ① force-push 계열 5개: `git push -f loc work`(loc은 로컬 bare 저장소를 가리키는 remote 이름)이 빈 판정 대신 `ask` — hook_guards.rs의 `is_local_url`이 Unix 절대 경로(`/…`)만 로컬로 인식해 Windows의 드라이브 절대(`C:/…`)·verbatim(`\\?\C:\…`) push URL을 네트워크 URL로 봐요. ② green-lock 계열 5개: `rm -rf \\?\C:\…\tests` 같은 verbatim 경로가 잠긴 폴더 판정에서 매칭되지 않아 **판정 없음** — 보호 장치가 경로를 놓치는 보안 쪽 결함이에요(테스트를 고치기 전에 제품 판단이 맞는지 먼저 봄). 정규화 공유 헬퍼는 이미 있어요: `crate::install::plain_windows_path`(C-893이 audit_delta에 넣은 `plain`과 같은 것).

## Docs

Windows에서 훅 판정을 받는 사람에게: 강제 푸시 질문은 정말 네트워크 원격에만 물어요 — 로컬 경로 원격은 드라이브·verbatim 형태여도 조용히 통과돼요. 잠긴 폴더를 지우는 명령은 verbatim 경로로 써도 같은 판정을 받아요.

## Non-goals

- 판정의 강도(ask/deny의 어휘)와 잠금 규칙 자체는 바뀌지 않아요 — 경로 형태 정규화만 더해요.
- POSIX 판정은 바뀌지 않아요.
- 다른 훅(web·capabilities 응답 등)은 그대로예요.

## Requirements

- REQ-1: The force-push remote judgment shall read a Windows push URL as a local path — drive-absolute, UNC and verbatim forms are normalized with the shared helper before the local-path test, so `git push -f loc work` over a local-path remote keeps the empty verdict
- REQ-2: The GREEN lock path matching shall normalize a command path with the same helper before matching a locked folder, so a verbatim path carries the same verdict as the plain form — the locked-folder denial is never lost to the path form

## Acceptance

- AC-1 (REQ-1): hooks_cli의 force-push 테스트 5개(force_push_decisions_are_unchanged·safe_force_push_* 4개)가 Windows CI에서 통과 — 로컬 remote는 빈 판정 · verify: `cargo nextest run --locked --offline --test hooks_cli force_push` (로컬은 POSIX 재현 불가 — Windows 증거는 CI run id)
- AC-2 (REQ-2): hooks_cli의 green_lock 테스트 5개(green_lock_bash_* )가 Windows CI에서 통과 — verbatim 경로도 같은 판정 · verify: `cargo nextest run --locked --offline --test hooks_cli green_lock` (Windows 증거는 CI run id)
- AC-3 (REQ-2): 정규화 순수 함수의 단위 테스트가 모든 OS에서 돌아요 — verbatim·drive-absolute·UNC·POSIX 입력에 대해 · verify: `cargo nextest run --locked --offline --test hooks_cli normalization`

## Scope

- write: `.moai/specs/SPEC-20261210-windows-hook-verdicts/spec.md`, `src/hook_guards.rs`, `tests/hooks_cli.rs`
- read_only: `src/install.rs`(plain_windows_path), `src/audit_delta.rs`(plain의 예)
- forbidden: `src/hook*` 이외의 훅 파일은 이 카드가 건드리지 않음 — `src/card/**`, `src/ledger/**`, `src/program.rs`

## Plan

1. `is_local_url`에 정규화(plain_windows_path + 드라이브 절대·UNC 판정)를 더하고, GREEN lock 매칭 진입에 같은 정규화를 더해요.
2. 정규화 순수 함수의 단위 테스트(모든 OS)를 더하고, hooks_cli의 기존 테스트는 그대로 두어요(Windows CI가 증거).
3. Windows 릴리스 체크 run으로 증거를 확인해요(카드 기준 1).

## Risks

- 정규화를 너무 넓게 하면 네트워크 URL을 로컬로 오인해 강제 푸시 질문을 건너뛸 수 있어요 — 드라이브 문자 판정은 정확히 한 글자 + `:`로 제한하고 UNC·verbatim은 `\\` 시작으로만 인식해요.
- GREEN lock 매칭의 정규화가 잠긴 폴더 기록 쪽에도 적용되는지 확인이 필요해요 — 명령 쪽만 정규화하면 기록 쪽의 형태 차이가 남아요.

## Interview

- none: 모든 기본값은 리더 디스패치(C-978, 2026-12-11)가 정했어요 — 테스트 고치기 전에 제품 경로 판단부터, C-893의 공유 정규화 헬퍼 재사용.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | force-push의 로컬 URL 판정에 Windows 형태(드라이브 절대·UNC·verbatim)를 더해요 — 정규화는 공유 헬퍼(plain_windows_path)로 | 리더 디스패치(C-978) + C-893의 헬퍼; Windows push URL이 네트워크로 오인돼요 | Unix-only 판정으로 되돌려요 |
| D-2 | GREEN lock 매칭 진입에 같은 정규화를 더해 verbatim 경로도 같은 판정을 받게 해요 | 리더 디스패치(카드 본문: 보안 쪽 결함 가능); 판정 없음은 보호 장치 누락이에요 | 정규화 없이 되돌려요 |

## Result

2026-12-11, 이 워크트리(`.claude/worktrees/c978-windows-hooks`, 브랜치 `card/windows-hook-verdicts-20261210`)에서 구현했어요. 구현 커밋은 `72b12b10e6`예요. Windows 실패 10개의 원인은 초안의 한 가지 진단보다 넓어서, Windows CI 로그(run 48619187701)를 읽고 네 갈래로 나눠 고쳤어요.

1. 제품 결함 1 — `src/hook_guards.rs`의 `is_local_url`이 Windows 형태를 몰라서 `\\?\C:\…` URL의 `loc` 원격이 ask를 받았어요. `is_local_url_on(url, windows)`가 드라이브 절대 경로(평문·verbatim)를 로컬로 읽어요. 정규화는 공유 헬퍼 `plain_windows_path`(`plain_path_word`)를 써요. POSIX 판정은 그대로예요(그곳에서 `C:/x`는 scp 형식 원격이라 질문이 남아요).
2. 제품 결함 2 — `locked_matching`이 경로를 와일드카드 앞뒤로 가를 때 `\\?\C:` 접두사의 `?`를 패턴으로 읽었어요. `split_glob_path`가 이름 구성요소(`Component::Normal`)만 패턴으로 봐요. 따옴표로 감싼 verbatim 명령 단어는 `bash_lock_guard`의 `collect`가 평문 경로로 읽어요.
3. 테스트 철자 — 따옴표 없는 백슬래시 경로는 명령 판독기가 POSIX 방식으로 지워서 가드가 볼 수 없어요(실제 셸도 같아요, 잠금 우회가 아니에요). 테스트는 `shell_path`(Windows에서 평문 슬래시 철자)와 `file_url`(`file:///C:/…`)로 쓰고, 원격 `loc`에는 파일 시스템 철자(verbatim)를 그대로 넣어 제품 정규화를 거치게 했어요. `hook_guards`의 단위 테스트 픽스처(`push_confirm_repo`)도 같은 방식이에요.
4. OS 차이 — `rm ~/../tests/locked_test.rs`는 POSIX에서 허용이 맞고 Windows는 `~/..`를 먼저 접어 잠긴 파일로 읽어 거절해요(더 엄격한 쪽). 그 줄은 `#[cfg(unix)]`로 옮겼어요.

편차: REQ-1 문구는 UNC도 로컬로 읽는다고 했지만, 네트워크 공유(`\\srv\share`, `\\?\UNC\…`)를 로컬로 읽으면 강제 푸시 질문을 건너뛰게 돼서 비로컬로 뒀어요(Risks의 "네트워크 URL을 로컬로 오인" 쪽을 따랐어요). 되돌릴 근거가 있으면 `is_local_url_on` 한 곳이에요.

테스트: `tests/hooks_cli.rs`에 모든 OS에서 도는 `local_url_normalization_…`, `path_word_normalization_…`, `glob_normalization_…`(AC-3)를 더했고, Windows 전용 verbatim·평문 따옴표 변형(잠긴 파일·폴더·글롭·mv)을 더했어요.

측정한 검증(Mac, 이 head):

1. `cargo nextest run --locked --offline --test hooks_cli` → `75 tests run: 75 passed, 0 skipped`, exit 0 (heavy slot)
2. `cargo nextest run --locked --offline --lib hook_guards::tests` → `36 tests run: 36 passed`, exit 0 (heavy slot)
3. `cargo clippy --offline --locked --all-targets -- -D warnings` → exit 0 (heavy slot)
4. `cargo fmt --all` → 멱등

not_run: Windows 실행은 이 Mac에서 재현할 수 없어요. 카드 기준 1(Windows 릴리스 체크에서 `hooks_cli` 실패 0)과 AC-1·AC-2의 Windows 증거는 이 head가 들어간 뒤의 Windows CI run id가 필요해요.
