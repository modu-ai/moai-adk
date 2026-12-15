---
id: SPEC-20261215-check-affected-site-node24
title: "site 단계가 설치된 Node를 찾아 써요"
status: approved
revision: 1
created: 2026-12-15
parent: SPEC-20261212-site-build-in-card-check
approval:
  by: user
  at: 2026-12-15
  basis: "리더의 USER-DECISION 노트 15345(결정 로그 347행): 사용자가 리더 채팅에서 '승인 (권장)'을 골랐어요(2026-12-15 11:35 KST). 승인 digest는 리더가 직접 읽은 값이고 결정 로그의 값과 같아요"
  digest: "sha256:558f958e81fa420053e3ac6c66a9cf791423ce67490967526d36f0065d266ee0"
---

# site 단계가 설치된 Node를 찾아 써요

## Intent

`check affected`의 `site` 단계는 `PATH` 맨 앞의 `node`만 봐요. Node 24를 nvm으로 설치해 둔 머신이라도 이미 떠 있는 세션의 `PATH` 앞에 Node 22가 남아 있으면 검사가 FAIL로 끝나서, 레인과 리더가 `PATH`를 손으로 고쳐 다시 돌려요(2026-12-13에 두 번, 12-15에도 반복). 이 SPEC은 `PATH`의 `node`가 필요한 주 버전이 아니면 nvm에 설치된 같은 주 버전을 찾아 그 단계에서만 쓰게 해요. 찾지 못하면 지금처럼 이유를 남기고 실패해요.

## Docs

`check affected`가 `docs-site/`를 빌드할 때, `PATH`의 `node`가 다른 주 버전이면 `$NVM_DIR`(없으면 `~/.nvm`)에 설치된 필요한 주 버전 가운데 가장 높은 것을 찾아 써요. 어느 것을 썼는지는 `site` 단계 로그에 한 줄로 남아요. 예: `site: Node v24.22.1 (nvm: /Users/me/.nvm/versions/node/v24.22.1/bin), npm ci, npm run build in docs-site/`.

## Non-goals

- fnm, volta, Homebrew 등 nvm이 아닌 설치 위치는 찾지 않아요.
- Node를 설치하거나 내려받지 않고, 셸 설정과 `nvm` 기본값을 바꾸지 않아요.
- GitHub 워크플로는 바꾸지 않아요. 이미 `actions/setup-node`가 Node 24를 `PATH` 앞에 둬요.
- 검사를 건너뛰거나 `not_run`으로 바꾸는 선택은 하지 않아요.

## Requirements

- REQ-1: When the `node` on `PATH` is not of the required major, the `site` step shall run `npm ci` and `npm run build` with the `bin` folder of the highest installed nvm version of that major first on `PATH`. · failure: none — REQ-3 names the case with no such version.
- REQ-2: The `site` step shall keep using the `node` on `PATH` when it is of the required major.
- REQ-3: If neither `PATH` nor nvm gives a `node` of the required major, then the `site` step shall exit non-zero with the required major and the `node` it found on `PATH` in its log.
- REQ-4: The `site` step shall name in its log the Node version it builds with and, for an nvm version, its folder.

## Acceptance

- AC-1 (REQ-1, REQ-4): with a `PATH` `node` of major 22, or none, and a temporary nvm folder that holds two versions of major 24 (`v24.2.0`, `v24.10.1`), the step exits 0, runs the `npm` of `v24.10.1` and logs that folder · verify: `cargo nextest run --locked --no-fail-fast -E 'test(check_affected::site)'`
- AC-2 (REQ-2): with a `PATH` `node` of major 24 and an nvm version of major 24, the step uses the `PATH` tools · verify: `cargo nextest run --locked --no-fail-fast -E 'test(check_affected::site)'`
- AC-3 (REQ-3): with a `PATH` `node` of major 22 or none, and an nvm folder that is missing, holds only other majors, or holds a `v24.*` folder with no executable `node` and `npm`, the step exits non-zero, says why and starts no `npm` · verify: `cargo nextest run --locked --no-fail-fast -E 'test(check_affected::site)'`
- AC-4 (REQ-1, REQ-3): through `moai check affected` with a temporary HOME, a range that changes `docs-site/` passes with an nvm Node 24 behind a `PATH` Node 22 (`site=0`) and fails without one · verify: `cargo nextest run --locked --no-fail-fast --test check_affected_site`

## Scope

- write: `src/check_affected/site.rs`, `tests/check_affected_site.rs`, `.moai/specs/SPEC-20261215-check-affected-site-node24/`
- read-only: `docs-site/package.json`
- forbidden: `.github/workflows/`, 사용자의 nvm 폴더와 셸 설정

## Plan

1. `site.rs`의 단계 셸 스크립트에, `PATH`의 `node`가 맞지 않을 때 `${NVM_DIR:-$HOME/.nvm}/versions/node/v<major>.*/bin`을 버전 순서로 비교해 `node`와 `npm`이 둘 다 실행 가능한 가장 높은 폴더를 `PATH` 앞에 더하는 부분을 넣어요. 고른 `node --version`의 주 버전을 다시 확인해요.
2. `site.rs` 단위 테스트는 `HOME`과 `NVM_DIR`를 임시 폴더로 지정해 AC-1에서 AC-3을 고정해요. 머신의 진짜 nvm을 읽지 않게 해요.
3. `tests/check_affected_site.rs`에 AC-4 경우를 더하고, `NVM_DIR`를 자식 환경에서 지워요.
4. `cargo fmt --all` 뒤 `moai check affected --card`를 한 번 돌리고, 새 가드 테스트마다 뮤턴트(주 버전 확인 제거, 가장 높은 버전 선택 뒤집기)를 돌려 READY를 내요.

## Risks

- tier 2예요. 검사 경로를 바꾸고, `HOME` 아래에서 찾은 프로그램을 실행해요. 찾는 위치는 nvm의 버전 폴더 하나뿐이고, 레인이 같은 폴더의 `node`를 `PATH`에 손으로 붙여 돌리는 것과 같은 프로그램이에요.
- `NVM_DIR`가 가리키는 폴더를 믿어요. 이 환경 변수를 바꿀 수 있는 사람은 `PATH`도 바꿀 수 있어요.
- 공백이 든 `HOME` 경로에서도 동작해야 해요. 테스트의 임시 nvm 폴더 이름에 공백을 넣어 확인해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 바로 실패하는 대신 nvm에 설치된 필요한 주 버전을 찾아 써요 | 카드 기준 1과 리더 노트 15109. 이유를 남기는 실패는 지금도 해요 | 탐색 부분을 지워요 |
| D-2 | nvm만 찾아요 | 이 머신에서 배치를 확인한 것은 nvm뿐이에요 | 다른 위치는 새 SPEC으로 더해요 |
| D-3 | `PATH`의 `node`가 맞으면 그대로 써요 | GitHub와 사용자가 고른 버전을 바꾸지 않아요 | 해당 없음 |

## Interview

- Q1: SPEC-20261215-check-affected-site-node24를 승인하나요? → A: 승인 (권장) (2026-12-15 11:35 KST, 리더 채팅, 결정 로그 347행)

## Result

- 코드 커밋: `42f0d73ef9891f9221983b60b3099df2420e6b5d`. `src/check_affected/site.rs`의 단계 스크립트가 `PATH`의 `node`가 다른 주 버전이면 nvm의 같은 주 버전 가운데 `node`와 `npm`이 실행 가능한 가장 높은 폴더를 `PATH` 앞에 더해요. 셸 내장 기능만 써요.
- 수정 전 실패 확인: 새 테스트 2개가 실패했어요(9 통과, 2 실패, `cargo test --lib check_affected::site`).
- verify(AC-1~AC-3): `cargo nextest run --locked --no-fail-fast -E 'test(check_affected::site)'` → exit 0, 12개 통과.
- verify(AC-4): `cargo nextest run --locked --no-fail-fast --test check_affected_site` → exit 0, 6개 통과.
- 뮤턴트 6개(실행 가능 확인 제거, 주 버전 재확인 제거, `PATH` 유지 제거, 가장 높은 버전 선택 제거, nvm 탐색 제거 2회: 단위와 통합) 모두 테스트가 실패했어요(각 exit 101).
- 확인하지 않은 것: Linux와 Windows 실행. 새 실행 테스트는 unix 전용이에요. 이 머신의 진짜 nvm 폴더로 `check affected`를 돌린 것은 아니에요.
