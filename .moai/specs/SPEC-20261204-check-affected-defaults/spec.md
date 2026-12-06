---
id: SPEC-20261204-check-affected-defaults
title: "check affected: 기본은 변경 파일과 직접 테스트, 같은 입력 성공 체크 재사용, 사유 있을 때만 확장, 레인 전체 세트 금지"
status: approved
revision: 1
created: 2026-12-04
branch: spec/check-affected-defaults-20261204
approval: {by: user, at: 2026-12-04, basis: "리더 결정 노트(사용자 직접 승인): 사용자가 리더 창의 선택 질문에서 \"승인 (추천)\"을 골랐어요. 질문은 REQ 11개 항목(기본 선택 축소·확장 사유·같은 입력 재사용·동시 실행 방지·리더 외 전체 세트 거절·슬롯 강제·매트릭스 표기·14개 언어+Lua·실행기 미특정 fallback·배포 지침 Codex 제거·rules 일치)과 네 단계 슬라이스(S1→S4)를 담았어요. 승인 대상 digest는 작성자가 spec show로 다시 읽어 같은 값을 확인한 이 개정 1의 값이에요.", digest: "sha256:9c5d8b2d11f21ad56577106717f56951bf66f9397f466139ca55bd37e1cad6b6"}
---

# check affected: 기본은 변경 파일과 직접 테스트, 같은 입력 성공 체크 재사용, 사유 있을 때만 확장, 레인 전체 세트 금지

## Intent

사용자 직접 지시(2026-12-04, orca 메시지): `check affected`의 기본 범위를 줄이고 같은 입력의 성공 체크를 재사용하게 해요. 관찰: 작성 체크(--card)는 targets=90이었는데 같은 9개 변경의 조인에서 레인이 전체 세트(4,741 테스트·144 바이너리)를 돌렸고, 레인 변경은 이미 통과한 파일과 같았어요. 같은 입력의 성공 체크를 재사용하는 경로가 없었어요. 읽는 사람은 승인하는 사용자, 리뷰하는 세션, 구현하는 레인이에요.

## Docs

- `src/check_affected.rs`: 선택기와 게이트가 있는 곳. submit 안의 `rerun_of`만 같은 입력 재사용의 씨앗이에요.
- 어댑터 상태(사용자 결정 12735): Rust, JS/TS, Go, Python과 사용자 선언 명령(`.moai/project.yaml`의 checks)을 구분하고, glob·스크립트·런타임·OS·프로필마다 같은 명령을 가정하지 않아요.
- 언어 매핑(사용자 결정 12737): 출하 카탈로그의 14개 언어(Rust, Python, JS, TS, Go, Java, Kotlin, Ruby, PHP, C, C++, C#, Swift, Lua)를 빠짐없이, Lua 전용 지침을 더해요. Kotlin을 빼지 않아요.
- Codex(사용자 결정 12738·12739): 제외를 유지하고, 배포 지침 전체(기본 규칙·14개 언어 규칙·예외·에이전트·워크플로 지시·템플릿·배포 사본)에서 Codex 이름·명령·경로·예시·참조를 빼고 호스트 중립으로 남겨요. README 두 개의 8줄씩도 S4에서 고쳐요. 실행 코드·지원 기능·사용자 설정·Git 이력은 그대로예요.

## Non-goals

- 새 전체 테스트를 겹쳐 띄우는 일 — 전체 세트는 리더의 배치 체크 한 번이에요.
- 공개 릴리스, 운영 배포, 전역 사용자 설정 변경.
- 랜딩 뒤 리더의 로컬 빌드(빌드 번호·소스 SHA·스모크·설치 여부를 따로 보고) — 이 SPEC 뒤의 별도 흐름이에요.

## Requirements

- REQ-1: `moai check affected` shall select, by default for an author, a reviewer and a lander, the changed and added files with their direct tests - and only the related static checks for a docs-only range · failure: none — the same inputs select the same set.
- REQ-2 (REQ-1): The selection shall widen past that default only when the change touches a shared contract, a build setting, a dependency file, a required CI or security check, or the impact is unknown · failure: none — the widening names its reason in the summary line and the widened set runs once, serially.
- REQ-3: `moai check affected` shall reuse a passed check of the same base, head tree, selection and toolchain environment without rerunning it · failure: none — a failed, cancelled or different-input check is never reused and never cached.
- REQ-4 (REQ-3): When two sessions hold the same inputs, exactly one check shall run while the other waits and reuses its result · failure: none — the waiting session reuses the first check result instead of running its own.
- REQ-5: When a session that is not the registered leader runs the wide set, the command shall refuse it or redirect it to the card selection · failure: none — the wide set stays the leader's one batch check.
- REQ-6: The heavy steps shall run inside the host's CPU and memory slot limits, waiting when the resources are busy · failure: none — the C-738 slot rule is enforced by the tool, not only by guidance.
- REQ-7: A verification result shall carry verified or not_verified for every operating system and CI kind (local, CI, self-hosted) it was not run live on · failure: none — an environment not verified is never reported as verified.
- REQ-8 (REQ-1): The verification mapping shall cover every shipped-catalog language — Rust, Python, JS, TS, Go, Java, Kotlin, Ruby, PHP, C, C++, C#, Swift, Lua — with Lua's own guidance written and the languages whose runners differ written separately in their group · failure: none — the one canonical rules file stays the single home of the common rules.
- REQ-9 (REQ-8): When a verification runner cannot be determined, the user's declared check command and the safe fallback shall be used · failure: none — a check that did not run is recorded not_run.
- REQ-10: The deployed guidance (the canonical rules, the language rules and their exceptions, the agent and workflow directions, the templates and their installed copies) shall carry no Codex name, command, path, example or reference, , staying host-neutral · failure: none — running code, supported features, user settings and git history are untouched, and README keeps no such line either.
- REQ-11: The shipped canonical rules and guidance shall state the same default selection, reuse and wide-set behavior the command enforces · failure: none — fixing the documents alone never counts as this change.
- REQ-12: Everything this SPEC does not touch shall stay exactly as before · failure: none.

## Acceptance

- AC-1 (REQ-1, REQ-11): 문서만 범위는 정적 검사만 고르고 작은 코드 범위는 변경 파일의 직접 테스트를 고른다는 것을 임시 저장소 Rust 테스트의 --list 전후 비교로 보여 줘요 · verify: `cargo nextest run --locked --offline --test check_affected_defaults_cli`
- AC-2 (REQ-3, REQ-4): 같은 base·head 트리·선택·툴체인의 성공 체크가 재실행 없이 재사용되고 실패했거나 입력이 다른 체크는 재사용되지 않는다는 것을 같은 입력 두 레인 테스트로 보여 줘요 · verify: `cargo nextest run --locked --offline --test check_affected_defaults_cli`
- AC-3 (REQ-2): 공유 변경(src/main.rs, Cargo.toml)이 summary에 사유 단어를 남기며 한 번만 실행되는 것을 --list 비교로 보여 줘요 · verify: `cargo nextest run --locked --offline --test check_affected_defaults_cli`
- AC-4 (REQ-5, REQ-8, REQ-9, REQ-10): 리더가 아닌 세션의 전체 세트 실행이 거절되거나 --card로 안내되고, next-flow와 설치 rules가 같은 말을 하며, README에 Codex 줄이 남지 않는 것을 테스트와 grep으로 보여 줘요 · verify: `cargo nextest run --locked --offline --test check_affected_defaults_cli`

## Scope

- write: `src/check_affected.rs`
- write: `skills/moai/references/flows/next-flow.md`
- write: `README.md`, `README.ko.md`
- write: `.moai/specs/SPEC-20261204-check-affected-defaults/`
- write: 슬라이스 S2~S4에서 확정되는 언어 지침 파일과 테스트 모듈(각 조각 시작 시 `card scope`로 추가)
- read-only: `src/check_fast.rs`, `.github/workflows/release.yml`
- forbidden: 전체 세트를 레인에게 허용, 실패·취소 체크의 캐시, 공개 릴리스·운영 배포·전역 사용자 설정 변경, 실행 코드와 Git 이력의 Codex 흔적 삭제

## Plan

1. (했어요) 조사: 카드 본문과 사용자 결정 노트 12735·12737·12738·12739, `src/check_affected.rs`의 선택기와 submit의 `rerun_of`.
2. 승인 뒤 슬라이스 순서: S1 공통 계획+재사용+동시 실행 방지(Rust 어댑터) → S2 다른 어댑터와 사용자 선언 명령·14개 언어+Lua → S3 자원 슬롯(같은 입력 슬롯 흡수) → S4 rules·next-flow 지침·매트릭스·Codex 제거.
3. 각 조각: RED 시험(대표 언어 픽스처, 같은 입력 두 레인) → 구현 → `moai check affected --card`와 SPEC Result 갱신.

## Risks

- 선택 기본값이 좁아지며 놓치던 결함이 생길 수 있어요 — 확장 사유를 summary에 남기고 공용 계약·락파일·매핑 불명은 최소 안전 범위로 넓혀요.
- 재사용 판정이 환경 차이(툴체인·설정)를 놓치면 거짓 PASS가 돼요 — 트리·선택·툴체인이 같을 때만 재사용해요.
- 14개 언어의 실제 구동 검증은 확인한 환경만 적고 나머지는 not_verified로 적어요(사용자 결정).

## Interview

- none: 범위와 순서는 사용자 직접 지시와 결정 노트(12735·12737·12738·12739)가 정했어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 기본 선택은 변경·추가 파일과 직접 테스트, 문서만이면 정적 검사만 | 사용자 직접 지시(목표 1) | 옛 넓은 기본으로 되돌리는 개정 |
| D-2 | 확장은 공용 계약·빌드 설정·의존성·필수 CI·보안·영향 불명에만, 사유를 summary에 남기고 직렬 1회 | 사용자 직접 지시(목표 2) | 무사유 확장을 허용하는 개정 |
| D-3 | 재사용은 같은 base·head 트리·선택·툴체인의 성공만; 실패·취소는 캐시하지 않음 | 사용자 결정(12735 요구 3) | 실패도 캐시하는 개정 |
| D-4 | 레인의 전체 세트는 거절·--card 안내하고 전체 세트는 리더 배치 1회 | 사용자 직접 지시(목표 4) | 레인 전체 세트를 허용하는 개정 |
| D-5 | 14개 언어 전부+Lua 지침을 이 카드 빌드에 넣고, Codex는 제외·호스트 중립 | 사용자 결정(12737·12738·12739) | 언어·Codex 범위를 줄이는 개정 |
| D-6 | 검증 결과는 OS·CI 매트릭스별 verified/not_verified를 적고, 라이브 검증 없는 환경을 완료라 하지 않음 | 사용자 결정(12735 요구 7) | 매트릭스 표기를 빼는 개정 |
