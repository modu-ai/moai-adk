---
id: SPEC-20261209-windows-product-bugs
title: "Windows 2: 제품 버그 셋(package_digest, message, ledger migrate 백업)"
status: draft
revision: 1
created: 2026-12-09
---

# Windows 2: 제품 버그 셋(package_digest, message, ledger migrate 백업)

## Intent

Windows 릴리스 run 48221380114의 제품(테스트 픽스처가 아닌) 버그 세 묶음을 고친다: 스킬 패키지 설치·업데이트를 막는 `package_digest`(G5, 89개), 메시지 경로 검사와 디렉터리 sync(G6, 52개), 레저 업그레이드 백업을 막는 `make_backup`의 읽기 핸들 sync(G7a, 9개). 근거는 C-893 분석 노트 13802(agent-isaiah, CONFIRMED)이고, 이 세션에서 코드 세 곳을 다시 읽어 확인했다. Windows에서 지원하지 않는 유닉스 전용 부분은 결정 137 B에 따라 cfg(unix)와 문서로 남긴다.

## Docs

none: 사용자 문서 변화는 없다. 문서화는 코드의 rustdoc 주석(cfg(unix) 사유와 Windows 동작)으로 끝낸다.

## Non-goals

- 테스트 픽스처 묶음(G3·G4·G7b·G8·G9·G10), 스택 오버플로(G1), CRLF 체크아웃(G2), 로그 진단(G11)은 이 SPEC 밖이다(각자 별도 카드).
- Windows에서 유닉스 전용 기능(flock 슬롯, 유닉스 소켓, 상태줄 비공개 폴더)의 지원 여부 결정은 별도 카드다.
- 실제 Windows 테스트 실행(C-898 수동 워크플로 또는 다음 릴리스 run)은 이 카드에서 증거를 내지 않고 후속 run에서 잰다.

## Requirements

- REQ-1: When a skill package is digested on any platform, the `package_digest` shall build each digest name from the relative path's components joined with `/`.
- REQ-2 (REQ-1): IF a single path component itself contains `\` (a Unix file name), THEN the `package_digest` shall still refuse it as a nonportable package path.
- REQ-3: When a message path is checked, the `check_path` shall skip filesystem lookups for prefix and root components. · failure: none — a skipped component cannot yield a lookup error.
- REQ-4: When a component lookup of a message path fails with an error other than NotFound, the `check_path` shall report that lookup error instead of swallowing it. · failure: none — reporting the error cannot itself fail.
- REQ-5: When a message directory is synced for durability, the `sync_directory` shall run the directory sync on Unix only. · failure: none — other platforms take the documented no-op, which cannot fail.
- REQ-6: When a ledger backup is finalized, the `make_backup` shall flush it through a write-mode file handle. · failure: none — a failed flush keeps the existing remove-and-report error path.

## Acceptance

- AC-1 (REQ-1): 구성요소 기준 `/` 연결 이름으로 다이제스트가 만들어진다 · verify: `cargo test --locked --offline --lib package_digest`
- AC-2 (REQ-2): 구성요소 안 `\`는 여전히 "nonportable package path"로 거절된다 · verify: `cargo test --locked --offline --lib package_digest`
- AC-3 (REQ-3): prefix/root 구성요소는 stat 되지 않는다 · verify: `cargo test --locked --offline --lib message`
- AC-4 (REQ-4): 비-NotFound 조회 오류가 삼켜지지 않고 보고된다 · verify: `cargo test --locked --offline --lib message`
- AC-5 (REQ-5): 디렉터리 sync는 Unix에서만 돈다 · verify: `cargo test --locked --offline --lib message`
- AC-6 (REQ-6): 백업 flush가 write 모드 핸들로 열린다 · verify: `cargo test --locked --offline --lib ledger::migrate`
- Windows 실측(카드 기준 1)은 이 호스트에서 not_run: C-898 워크플로 또는 다음 릴리스 run에서 잰다.

## Scope

- write: `src/message.rs`, `src/ledger/migrate.rs`, `src/lib.rs`(공유 파일 — `card line-lease`로만), `.moai/specs/SPEC-20261209-windows-product-bugs/`
- read-only: `src/update.rs`(대조용), C-893 분석 노트 13802
- forbidden: `.github/`, 릴리스 워크플로, `src/main.rs`, 테스트 픽스처 파일들

## Plan

1. `src/lib.rs` `package_digest`: 구성요소 기준 이름 생성(`Component::Normal`만, `/` 연결), 구성요소 안 `\`는 계속 거절.
2. `src/message.rs` `check_path`: `Prefix`·`RootDir`는 push만 하고 stat 하지 않음, 삼킨 OS 오류를 오류에 남김.
3. `src/message.rs` `sync_directory`: unix에서만 sync, 그 외 플랫폼은 no-op(rustdoc으로 사유 기록).
4. `src/ledger/migrate.rs` `make_backup`: `File::open` → `OpenOptions::new().write(true)`로 flush.
5. 검증: `cargo fmt --all`, `cargo clippy --target x86_64-pc-windows-msvc --all-targets -- -D warnings`, 유닉스 단위 테스트(ledger::migrate, message 관련), `moai check affected --card`.

## Risks

- Windows 동작은 이 Mac에서 실행할 수 없다: clippy 크로스 컴파일과 코드 검토만 가능하고, 실측은 후속 run(READY에 not_run으로 적는다).
- `package_digest` 다이제스트 바이트가 플랫폼마다 달라지면 기존 manifest와 어긋난다: 구성요소 연결은 항상 `/`이므로 유닉스 결과는 바뀌지 않는다(기존 단위 테스트가 지켜본다).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | Windows가 지원하지 않는 유닉스 전용 부분은 cfg(unix)와 문서로 남기고, 나머지는 Windows에서 맞게 고친다 | 결정 137 B(리더 디스패치, 2026-12-09) | 각 cfg 지점을 되돌려 원래 동작으로 |
| D-2 | `src/lib.rs`는 공유 파일이라 예약 범위에 넣지 않고 `card line-lease`로 짧게 쓴다 | 프로필 shared_files, CLAUDE.local.md 규칙 | 라인 리스 없이 쓰려면 카드 예약 범위에 넣는다(거절됨) |
