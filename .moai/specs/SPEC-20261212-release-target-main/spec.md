---
id: SPEC-20261212-release-target-main
title: "릴리스 PR의 대상을 v4에서 main으로: 두 심사 워크플로의 트리거와 릴리스 문서의 대상 문구"
status: approved
revision: 1
created: 2026-12-12
approval:
  by: user
  at: 2026-12-12
  basis: "리더의 USER-DECISION 노트 14755(결정 로그 260행): 사용자가 리더 채팅에서 직접 '승인'을 골랐어요(2026-12-12 15:51 KST). 승인 digest는 리더가 head 70a0233792에서 `moai spec show`로 직접 읽은 값이에요"
  digest: "sha256:575e9f5e62ca2fef11ee2d6e8ab0e236507783c8a39b19ee4da2fab679c18d94"
---

# 릴리스 PR의 대상을 v4에서 main으로: 두 심사 워크플로의 트리거와 릴리스 문서의 대상 문구

## Intent

사용자 결정 257·258(2026-12-12)으로 `main`이 기본 브랜치가 되었고 `v4`는 임시 이름이었어요. v4.2650.0은 `main`에 머지됐고(PR #3243) 릴리스 `moai-adk-v4.2650.0`이 게시됐어요(관측: `gh release view moai-adk-v4.2650.0`, 설치 스크립트 `https://adk.mo.ai.kr/install.sh`는 이제 Rust판이에요). 다음 릴리스 PR은 `main`으로 가야 하는데, 심사 워크플로 둘(`audit-gate.yml`, `check-guard.yml`)이 `branches: [v4]`라서 `main` 대상 PR에서는 돌지 않고, 릴리스 문서가 아직 "v4로 가는 PR"과 "`main` = Go 3.x"를 말해요. 이 SPEC은 트리거와 문구만 `v4`=`main` 기준으로 바꾸고, 게이트 조건(필수 검사 `moai/audit`·`ci`·`check-guard`, 읽기 전용 권한, 로직)은 그대로 둬요.

## Docs

- 릴리스를 하는 사람이 읽는 글: `skills/moai/references/flows/landing-release.md`와 `CLAUDE.md` 흐름 8·보존 경계는 릴리스 PR의 대상을 `main`이라고 말해요. README 네 개(`README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md`)는 "이 저장소의 기본 브랜치 `main`이 Rust 세대(v4)이고, Go 3.x는 `v3.*` 릴리스 태그(최신 `v3.2.0`)로 안내"한다고 말하고, 첫 v4 릴리스가 아직 없다는 문장은 지워요.
- 예: `gh pr create --base main --body-file <file>`이 릴리스 PR의 올바른 형태예요.

## Non-goals

- GitHub ruleset 26791615(필수 검사 `moai/audit`·`ci`·`check-guard`)를 `v4`에서 `main`으로 옮기는 일은 리더가 사용자 확인 뒤에 해요. 이 SPEC은 ruleset과 필수 검사 이름을 바꾸지 않아요.
- 게이트 조건 약화는 없어요: 두 워크플로의 권한, 읽는 곳(base 체크아웃), SHA 고정, 심사 로직은 그대로예요.
- `release.yml`, `.github/pull_request_template.md`, `.github/moai/README.md`, `moai-label-sync.yml` 주석의 "v4" 문구는 이 SPEC이 아니라 후속이에요(트리거나 게이트가 아니라 설명 문구예요).
- 보존 refs(`archive/v2026.11.0`, `archive/main-based-2026.11.0-rc.1`)의 설명은 그대로예요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
<!-- This SPEC adds no blocking check: it moves two existing triggers, so the observe-first rule has nothing to switch. -->
- REQ-1: IF a pull request to `main` is opened, edited, synchronized or reopened, THEN `audit-gate` shall run on it.
- REQ-2: IF a pull request to `main` is opened, edited, synchronized or reopened, THEN `check-guard` shall run on it.
- REQ-3: IF the two workflow files are edited, THEN the tests shall pin `on.pull_request.branches` of both as exactly `main` and keep every other pinned rule unchanged.
- REQ-4: IF the release flow text says where a release pull request goes, THEN it shall name `main` and never `v4`.
- REQ-5: IF a README names the generation that `main` holds, THEN it shall say that `main` holds v4.
- REQ-6: IF a README names where Go 3.x lives, THEN it shall point to the `v3.*` release tags.
- REQ-7: IF a README says the first v4 release is not published, THEN the sentence shall be removed, because `moai-adk-v4.2650.0` exists.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): both triggers read `main` and the mutants of the rules tests (`branches: [main]` back to `[v4]`) fail them · verify: `cargo nextest run --locked --no-fail-fast --test card -E 'test(audit_gate_reads_verdicts) | test(check_guard_workflow_judges) | test(triggers_a_pull_request_to_main)'`
- AC-2 (REQ-4): `landing-release.md` and `CLAUDE.md` name `main` as the release pull request base and no longer name `v4` as that base · verify: `cargo nextest run --locked --no-fail-fast --test repo_claude_md`
- AC-3 (REQ-5, REQ-6, REQ-7): the four READMEs say `main` holds v4, point Go 3.x to the release tags and carry no "not yet published" sentence · verify: `! git grep -n -P "not yet published|아직 게시 전|まだ公開されて|尚未发布|仍在准备|\x60v4\x60|(Go|3\.x)[^\n]{0,24}\x60main\x60 ?(branch|브랜치|ブランチ|分支)" -- README.md README.ko.md README.ja.md README.zh.md`
- AC-4 (REQ-1, REQ-2): the gate conditions are unchanged: the diff of both workflows has only the `branches:` line and comment words · verify: `git diff f1cca9b147a4266e0b28bc937eec93e6cad39e97..HEAD --stat -- .github/workflows/audit-gate.yml .github/workflows/check-guard.yml`

## Scope

- write: `.moai/specs/SPEC-20261212-release-target-main/**`, `.github/workflows/audit-gate.yml`, `.github/workflows/check-guard.yml`, `tests/card/github_workflow_rules.rs`, `tests/workflow_ci_steps.rs`, `tests/card/release_ci_v4.rs`, `tests/repo_claude_md.rs`, `skills/moai/references/flows/landing-release.md`, `CLAUDE.md`, `README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md`
- also in `CLAUDE.md`: the one Verify sentence about the batch check ("runs the delta on their join") is aligned with the land gate path (a review note found it out of date); no other Verify rule changes
- also: `skills/moai/references/source-manifest.json` (a shared file, written only inside `card line-lease` by `moai skill-manifest write`: it records the sha256 of the changed `landing-release.md`)
- read-only: `.github/workflows/release.yml`, `.github/pull_request_template.md`, `.github/moai/README.md`, `tests/docs_scans.rs`
- forbidden: ruleset 26791615 and every GitHub setting, required check names, `src/**`, gate or permission weakening

## Plan

1. SPEC 승인 digest를 리더에게 보내요(승인 전에도 준비는 해요).
2. 두 워크플로의 `branches:`와 주석(기본 브랜치 설명)을 `main`으로 바꾸고, `github_workflow_rules.rs`에 audit-gate의 `on.pull_request.branches == [main]` 고정과 그 뮤턴트를 더하고, check-guard의 기존 고정과 뮤턴트, `release_ci_v4.rs`의 트리거 테스트와 `repo_claude_md.rs`의 `branches: [v4]` 확인을 `main`으로 바꿔요.
3. `landing-release.md`, `CLAUDE.md`(흐름 8, 보존 경계의 `v4`·`main` 문구), README 네 개를 고쳐요.
4. `cargo fmt --all` 뒤 `moai check affected --card`와 AC의 테스트를 돌려 READY를 내요.

## Risks

- 두 워크플로와 `CLAUDE.md`는 tier 2 바닥 경로예요: 이 SPEC의 승인과 독립 리뷰가 필요해요.
- 기본 브랜치가 `main`이 되면 `issue_comment` 워크플로가 기본 브랜치에서 돈다는 audit-gate의 주석 문장이 바뀌어요(대상과 기본이 같아져요). 동작은 같고 설명만 바뀌어요.
- 릴리스 PR 본문 규칙의 "비기본 base에서는 Closes가 무시돼요"는 `main`에서는 사실이 아니에요. `Refs`만 쓰는 규칙은 유지하되 이유 문장을 "이 저장소의 원장은 카드이고 Issue를 닫는 일은 통합 보고의 몫"으로 바꿔요.
- 실제 ruleset 이동 전에 이 변경이 랜딩되면 두 심사 워크플로는 `main` PR에서 돌지만 ruleset은 아직 `v4`를 가리켜요: 이동 시점은 리더가 정해요(이 SPEC 밖).

## Interview

- Q1: 릴리스 PR의 대상을 `v4`에서 `main`으로 옮기고, 두 심사 워크플로의 트리거와 릴리스 문서·README·CLAUDE.md의 대상 문구를 맞추는 설계를 승인하나요? → A: 승인(사용자가 리더 채팅에서 직접 골랐어요, 2026-12-12 15:51 KST, 결정 로그 260행).
- Q2: GitHub ruleset 이동과 필수 검사 이름은 이 SPEC 밖에 두나요? → A: 그대로 둬요. 리더가 사용자 확인 뒤에 해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 릴리스 PR의 대상은 `main`이에요 | 사용자 결정 257·258(2026-12-12)과 리더의 배정 메시지 | 두 `branches:` 줄과 문구를 되돌려요 |
| D-2 | Go 3.x는 `main` 브랜치가 아니라 `v3.*` 릴리스 태그로 안내해요 | 리더의 카드 지시, 태그 `v3.1.0`~`v3.2.0` 존재(`git tag -l 'v3*'`) | README 문구를 되돌려요 |
| D-3 | 워크플로 트리거와 본문 문구만 바꾸고 게이트 조건은 그대로 둬요 | 카드 기준 3 | 해당 없음 |

## Result

- 두 워크플로(`audit-gate.yml`, `check-guard.yml`)의 `on.pull_request.branches`가 `[main]`이에요. 게이트 조건, 권한, 심사 로직은 그대로예요(워크플로 diff는 `branches:` 줄과 주석 한 문장뿐).
- 규칙 테스트(`github_workflow_rules.rs`)와 `release_ci_v4.rs`, `repo_claude_md.rs`가 `main`을 고정하고, 트리거를 `v4`로 되돌리면 실패해요(exit 100).
- `landing-release.md`(대상과 `gh pr create --base main`), `CLAUDE.md`(흐름 8, 보존 경계, Verify 한 줄), README 4개(상태, 설치, 비교표, 흐름 요약, FAQ)가 `main`을 릴리스 대상으로 말하고 Go 3.x는 `v3.*` 릴리스 태그로 안내해요.
- 첫 리뷰가 README 아래쪽 4곳과 `--base <integration>`을 짚어서 고쳤고, AC-3의 verify는 그 문구를 잡도록 넓혔어요.
- 이 카드 밖: ruleset 26791615를 `main`으로 옮기는 일(리더, 사용자 확인 뒤)과 `CONTRIBUTING.md`·`SECURITY.md`·`SUPPORT.md`·docs-site의 "v4" 대상 문구, `release.yml` 주석은 후속 카드 후보예요.
