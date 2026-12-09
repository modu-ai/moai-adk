---
id: SPEC-20261209-windows-stack-crlf
title: "Windows 자식 moai 스택 오버플로와 CRLF 체크아웃 고침"
status: approved
revision: 1
created: 2026-12-09
approval: {by: user, at: 2026-12-09, basis: "사용자 위임 결정 131로 추천값 승인(리더 USER-DECISION, 결정 로그 138행)", digest: "sha256:4b7d72045b2a33218daed92d2de7d010e8ecc8f3e56cdeac6fa641a330eb99e4"}
---

# Windows 자식 moai 스택 오버플로와 CRLF 체크아웃 고침

## Intent

Windows check에서 실패 2,521개 중 1,584개(62.8%)는 테스트가 띄운 자식 `moai`의 스택 오버플로이고, 약 106개는 CRLF 체크아웃이 바이트 비교를 깨뜨린 탓이다(원인 분석: C-893 note 13802, CONFIRMED). `fn main`이 주 스레드에서 `Cli::command()`를 부르는데 디버그 빌드는 약 2000 KiB를 쓰고 Windows 주 스레드는 1 MiB라 막힌다. `.cargo/config.toml`의 `RUST_MIN_STACK`은 `std`가 만드는 스레드에만 적용되어 주 스레드에는 닿지 않는다(직접 확인: `.cargo/config.toml:1-5`, `src/main.rs:3159-3200`). 빌드 링크 설정과 체크아웃 규칙 두 곳으로 이 두 묶음을 고쳐 Windows에서 자식 `moai`가 돌게 한다.

## Docs

Windows 사용자: 출하되는 `moai.exe`의 주 스레드가 8 MiB를 예약해 어떤 하위 명령도 스택 오버플로로 죽지 않는다. 저장소를 Windows에서 클론하면 텍스트 파일이 LF로 체크아웃되어(규칙 반영 이후의 체크아웃부터) 바이트 예산·해시·골든 검사가 저장소에 저장된 바이트와 일치한다. 개념: 빌드 스크립트 링크 인자(`cargo:rustc-link-arg-bins`)와 git 속성(`.gitattributes`).

## Requirements

- REQ-1: The build script shall emit `cargo:rustc-link-arg-bins=/STACK:8388608` for the `msvc` target environment only, so every `moai` bin target (debug, release, `cargo install`) reserves an 8 MiB main-thread stack on Windows.
- REQ-2: The checkout rules shall give text files LF line endings on checkout by adding `* text=auto eol=lf`, and keep `templates/bundle-packs/**` byte-exact with an explicit `-text` entry placed after it, so the Go-snapshot sha256 entries keep matching.

## Acceptance

- AC-1 (REQ-1): `x86_64-pc-windows-msvc` 대상 검사가 경고 없이 끝난다 · verify: `cargo clippy --target x86_64-pc-windows-msvc --offline --locked --all-targets -- -D warnings`
- AC-2 (REQ-2): git 속성이 두 경로에 걸린다(일반 텍스트는 text=auto·eol=lf, 번들 스냅샷은 -text) · verify: `git check-attr text eol -- skills/moai/references/flows/next-flow.md templates/bundle-packs/packs.json`
- AC-3 (REQ-1, REQ-2): Windows 수동 워크플로 또는 릴리스 run에서 자식 `moai`의 스택 오버플로 실패가 사라지고 CRLF로 깨지던 바이트 비교 테스트가 통과한다 · verify: `moai card note`(Windows 수동 워크플로 또는 다음 release run의 windows-x86_64 check 결과와 run id를 노트로 인용)

## Scope

- write: `build.rs`
- write: `.gitattributes`

## Plan

1. `build.rs`의 `main()`에서 `CARGO_CFG_TARGET_ENV`가 `msvc`일 때 `cargo:rustc-link-arg-bins=/STACK:8388608`를 내보내는 함수를 추가한다(빌드 스크립트는 이미 `cargo:` 지시문을 내고 있다).
2. `.gitattributes` 끝에 `* text=auto eol=lf`와 그 뒤에 `templates/bundle-packs/** -text`를 주석과 함께 추가한다(뒤의 항목이 앞의 `*`를 이긴다).
3. `cargo clippy --target x86_64-pc-windows-msvc --offline --locked --all-targets -- -D warnings`로 크로스 타깃 검사를 돌린다(대상 std가 없으면 `rustup target add x86_64-pc-windows-msvc` 먼저).
4. `moai check affected --card`와 Windows 수동 워크플로(또는 다음 release run)로 기준을 잰다.
5. 이 SPEC 밖: gnu Windows의 링크 인자 형태, 출하 릴리스 바이너리 스택의 실측, CRLF에 가려져 있던 나머지 묶음(테스트 픽스처·제품 버그 셋)은 카드에 leftovers로 남는다.

## Interview

- none: 배차가 두 고침과 값을 모두 정해 주었고(build.rs msvc 한정 /STACK:8388608, .gitattributes LF 규칙), 리더가 위임 결정 131로 추천값을 승인해 열린 질문이 없었다.

## Result

- AC-1: met — `check affected --card`(base 3e5c70683de9, head 3d60c1bf0d6c)의 receipt `target/check-affected-3d60c1bf0d6c/summary.txt`가 `result=PASS`이고, 그 windows_clippy 단계가 `x86_64-pc-windows-msvc` 대상 clippy를 `-- -D warnings`로 exit 0으로 마쳤다(06-windows_clippy.log, libsqlite3-sys가 타깃용으로 컴파일). 같은 명령의 단독 실행 한 번은 exit 101로 막혔는데, macOS에 MSVC C 툴체인이 없어 libsqlite3-sys의 cc-rs 빌드가 호스트 clang으로 시도된 환경 원인이다(카드 노트 13853 기록); 이 기준의 실측은 검사의 단계다.
- AC-2: met — `git check-attr text eol -- skills/moai/references/flows/next-flow.md templates/bundle-packs/packs.json`: next-flow.md `text: auto, eol: lf`, packs.json `text: unset, eol: lf`(카드 노트 13840). 가드 테스트 `gitattributes_lf_default_before_bundle_pack_bytes`가 같은 규칙을 고정한다.
- AC-3: not_run — Windows 수동 워크플로(또는 다음 release run)의 실측이 남는다. 카드 기준 1은 넘김 시점에 열린 채 유지된다.

leftovers: gnu Windows의 링크 인자 형태, 출하 릴리스 바이너리 스택의 실측, CRLF에 가려져 있던 나머지 묶음(테스트 픽스처·제품 버그 G3~G12)은 이 SPEC 밖으로 미룬다.
