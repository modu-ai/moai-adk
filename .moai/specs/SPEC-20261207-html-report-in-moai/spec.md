---
id: SPEC-20261207-html-report-in-moai
title: "The html report rules and templates live in one reference of the moai skill, and the separate report skill, its bundle pack copy and the update layer that installs it are removed"
status: approved
revision: 1
created: 2026-12-07
branch: spec/html-report-in-moai-20261207
approval: {by: user, at: 2026-12-07, basis: "카드 노트 13327(리더 대화의 선택 질문, 2026-12-07 07:5x KST)과 결정 기록 ⑲의 같은 시각 줄: 사용자가 승인을 골랐어요(D-3 새 라우트 없이 진입점 문장으로, D-4 references/report/). 승인 대상 digest는 리더가 head f4ace34287의 spec.md로 `moai spec show`를 돌려 읽은 값이고 작성 레인이 같은 값을 다시 확인하고 옮겨 적었어요.", digest: "sha256:6b774e44b92a906da38ed3357813836afeeb9a1b91628c681889d7e96db307d5"}
---

# The html report rules and templates live in one reference of the moai skill, and the separate report skill, its bundle pack copy and the update layer that installs it are removed

## Intent

지금 html 보고서의 규칙과 템플릿이 세 곳에 따로 있어요(2026-12-07 07:5x KST, NeXT `6fc87c20a8`을 읽은 결과). 패키지의 따로 된 스킬 `skills/moai-html-report`(파일 11개, `SKILL.md`만 26,442바이트), 번들 팩의 `moai-domain-html-report`(같은 구조의 파일 11개이지만 내용은 서로 달라요: `design-tokens.md`와 템플릿 `pr`을 `cmp`로 비교하니 다르게 나왔어요), 그리고 따로 된 스킬 폴더를 HOME에 설치하는 update 층 `src/update/extra_skill.rs`(1,148줄)와 그 연결(`src/update.rs`, `src/update_tux.rs`, `src/update/run_receipt.rs`, `src/update_cleanup.rs`)이에요. moai 스킬은 보고서를 쓸 때 어느 파일도 읽으라고 말하지 않아서, 사용자가 아티팩트나 html 보고서를 달라고 해도 그 규칙이 쓰인다는 보장이 없어요.

사용자 지시와 선택(2026-12-07 07:4x KST, 결정 로그 ⑱, 카드 본문에 적혀 있어요): html 보고서의 규칙과 템플릿을 `skills/moai/references` 아래 한 곳에 두고, moai가 보고서를 쓸 때 그 참조를 읽어요. 따로 된 스킬, 번들 팩 복사본, 설치 층은 없애요. 옛 폴더를 옮기는 코드는 만들지 않아요("아직 배포 전이니 제거"가 사용자 선택). 아티팩트나 html 보고서를 달라고 하면 늘 이 참조를 쓰도록 지침에 적어요(카드 기준 5).

이 SPEC은 SPEC-20261122-html-report-install(따로 된 스킬을 설치하는 층)이 만든 층을 없애므로 그 SPEC의 내용을 대신해요. 이전 SPEC 문서는 이력이라 고치지 않아요. extra_skill 중복 접기 카드는 이 변경이 extra_skill을 없애면 할 일이 없어져요.

## Docs

- 독자에게 바뀌는 점. moai 스킬이 보고서를 쓸 때 읽는 참조가 `skills/moai/references/report/` 한 곳이에요. 사용자가 "아티팩트"나 "html 보고서"("HTML report")를 달라고 하면 moai는 먼저 그 참조를 읽어요. 참조는 여섯 가지 모드(status, incident, plan, explainer, financial, pr)와 세 독자 단계(expert, basic, learn), 아티팩트 계약, 디자인 토큰, 글꼴, 템플릿 여섯 개를 담아요. 규칙 내용은 옮기기만 하고 바꾸지 않아요.
- 설치. `moai update`는 스킬 폴더 `moai` 하나만 설치해요. 따로 된 `moai-html-report` 폴더는 더 이상 설치하지 않고, 미리보기에 그 줄이 없어요. 이전 릴리스가 `~/.claude/skills/moai-html-report`(또는 `CLAUDE_CONFIG_DIR` 아래)에 깐 폴더가 있으면 업데이트는 그것을 지우거나 옮기거나 막는 이유로 읽지 않아요. 남은 폴더는 사용자가 직접 지워요.
- 번들 팩. 번들 팩 `creative`에서 `moai-domain-html-report` 항목이 없어지고, 같은 팩의 다른 스킬 글이 그 이름 대신 moai 스킬의 보고서 참조를 가리켜요.
- 예: "이 결과를 html 보고서로 줘"라고 하면 moai는 `skills/moai/references/report/report.md`를 읽고 md 기록 옆에 html 파일을 만든 뒤, 세션이 게시할 수 있으면 비공개 아티팩트 하나를 올려요.
- 읽은 자료: 이 저장소의 `skills/moai-html-report/SKILL.md`와 `references/*`(옮길 원본), `src/update/extra_skill.rs`(머리 60줄과 `SKILLS` 상수), `src/update.rs`·`src/update_tux.rs`·`src/update/run_receipt.rs`·`src/update_cleanup.rs`의 연결 줄(`git grep`으로 찾은 줄만 읽었고 각 연결 함수의 본문은 구현 때 읽어요), `tests/html_report_skill.rs`의 테스트 이름, SPEC-20261122-html-report-install의 머리말과 요구. 외부 문서는 읽지 않았어요.

## Non-goals

- 보고서 규칙, 모드, 단계, 템플릿 내용을 고치는 일. 옮기기만 해요. 글꼴과 mermaid 줄처럼 CDN을 가리키는 줄도 그대로 둬요.
- 옛 `moai-html-report` 폴더를 HOME에서 옮기거나 지우는 코드(사용자 선택). 업데이트가 그 폴더를 읽는 새 분기도 만들지 않아요.
- 번들 팩의 다른 스킬(`moai-domain-design-dna`, `moai-domain-svg-infographic`)의 내용 변경. 이름이 `moai-domain-html-report`인 줄만 바꿔요.
- 새 라우트. `references/routes.json`은 건드리지 않아요(Decisions D-3).
- 다른 하위 폴더나 다른 스킬을 `skills/moai/references`로 접는 일.
- Windows·Linux에서의 확인(`not_verified`).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The moai skill shall carry the html report rules, the artifact contract, the design tokens, the fonts and the six report templates under `skills/moai/references/report/` as the one place for them, each file at or under 65,536 bytes.
- REQ-2: When a request asks for an artifact or an html report, the entry point `skills/moai/SKILL.md` shall tell the session to read the report reference first · failure: none — the entry text only names the file to read.
- REQ-3: The `description` of `skills/moai/SKILL.md` shall name an artifact and an html report among the requests the moai skill takes.
- REQ-4: The moved text shall keep every rule, mode, tier and template placeholder of `skills/moai-html-report`, changing only its front matter and its sentences about being a separate skill.
- REQ-5: The repository shall hold no `skills/moai-html-report` folder, no bundle pack skill `moai-domain-html-report`, and no `packs.json` entry or base name for either.
- REQ-6: The text of the other bundle pack skills that names `moai-domain-html-report` shall name the report reference of the moai skill instead.
- REQ-7: The update shall plan, preview, apply and record a receipt for the moai skill folder only, with no layer for skill folders beside it.
- REQ-8: When an earlier release left a `moai-html-report` folder in the Claude config folder, the update shall neither block on it, nor change it, nor name it in the preview · failure: none — the folder is left as the user's own.
- REQ-9: The cleanup of `moai-` folders in the Claude config folder shall judge an old `moai-html-report` folder by the rules it applies to any other sibling folder, with no special case for it.
- REQ-10: The path lists of `tools/repo_scans.json` and of `src/check_affected.rs` shall carry no path of the removed skill, the removed layer or the removed tests.
- REQ-11: The package checks shall pass with the moved files, each moved file having its own hand-written entry in the skill manifest.
- REQ-12: The change shall remove only the tests whose subject is the removed layer or the removed skill folders, keeping every assertion of the report text tests on the moved files.

## Acceptance

- AC-1 (REQ-1, REQ-4): the eleven moved files exist under `skills/moai/references/report/` (`report.md`, four reference files, six templates), each at or under 65,536 bytes, and the moved report tests (front matter checks aside) read them and pass with the same assertions: fonts, mustache braces, artifact text, delivery order · verify: `cargo nextest run --locked --offline --test html_report_skill`
- AC-2 (REQ-2, REQ-3): `skills/moai/SKILL.md` has "artifact" and "html report" in its description and a start-order sentence that names `references/report/report.md` for a request of an artifact or an html report; a test pins both and the wording of the three request words (`아티팩트`, `html 보고서`, `HTML report`) · verify: `cargo nextest run --locked --offline --test html_report_skill report_entry_`
- AC-3 (REQ-5): no file exists under `skills/moai-html-report` or `templates/bundle-packs/.claude/skills/moai-domain-html-report`, and `packs.json` names neither · verify: `cargo nextest run --locked --offline --test html_report_skill report_removed_ --test product_cli skill_package::`
- AC-4 (REQ-6): no file of the bundle packs names `moai-domain-html-report`, and the two sibling pack skills name the moai report reference · verify: `cargo nextest run --locked --offline --test html_report_skill report_pack_text_`
- AC-5 (REQ-7, REQ-8): an update preview from a package with only `skills/moai` has no `extra_skills` key and no second skills row, a confirm installs the moai folder, and an old `moai-html-report` folder in the Claude config folder is not named, blocked or changed · verify: `cargo nextest run --locked --offline --test update_user_layer_cli --test host_home_cli --test update_run_receipt_cli --test update_tux_tidy`
- AC-6 (REQ-9): the cleanup preview lists an old `moai-html-report` folder with the reason it gives any other unproven sibling folder · verify: `cargo nextest run --locked --offline --test update_cleanup_cli`
- AC-7 (REQ-10): `tools/repo_scans.json` and `NARROWED_FLOOR` in `src/check_affected.rs` have none of the removed paths and the scan and area tests pass · verify: `cargo nextest run --locked --offline --test check_affected_card_areas --test home_write_scan --test style_banner_scan`
- AC-8 (REQ-11): `moai skill-manifest check` answers PASS and every file under `skills/moai/references/report/` has an `origin` in the manifest · verify: `moai skill-manifest check`
- AC-9 (REQ-12): the diff of the tests removes only tests whose subject is the removed layer or the removed folders; the reviewer reads `git diff <base>..<head> -- tests` and counts the assertions of the report text tests before and after · manual: the reviewer reads the test diff

## Scope

- write: `.moai/specs/SPEC-20261207-html-report-in-moai/spec.md`
- write: `skills/moai/SKILL.md`, `skills/moai/references/chains/index.md`, `skills/moai/references/report/**` (new), `skills/moai/references/source-manifest.json` (a shared file: through `card line-lease`)
- remove: `skills/moai-html-report/**`, `templates/bundle-packs/.claude/skills/moai-domain-html-report/**`, `src/update/extra_skill.rs`
- write: `templates/bundle-packs/packs.json`, `templates/bundle-packs/.claude/skills/moai-domain-design-dna/SKILL.md`, `templates/bundle-packs/.claude/skills/moai-domain-svg-infographic/SKILL.md`, `templates/bundle-packs/.claude/skills/moai-domain-svg-infographic/references/authoring.md`
- write: `src/update.rs`, `src/update/run_receipt.rs`, `src/update_tux.rs`, `src/update_cleanup.rs`, `src/check_affected.rs`, `src/home_install.rs` (a comment line)
- write: `tools/repo_scans.json` (a shared file: through `card line-lease`)
- write: `tests/html_report_skill.rs`, `tests/update_user_layer_cli.rs`, `tests/update_version_folders.rs`, `tests/host_home_cli.rs`, `tests/product_cli.rs`, `tests/style_banner_scan.rs`, `tests/home_write_scan.rs`, `tests/update_cleanup_cli.rs`, `tests/update_run_receipt_cli.rs`, `tests/update_tux_tidy.rs`, `tests/update_conflict_baseline_cli.rs`, `tests/check_affected_card_areas.rs`
- read-only: `.moai-cli/manifests/legacy-asset-map.json` (names the old pack skill as history), `.moai/specs/SPEC-20261122-html-report-skill/spec.md`, `.moai/specs/SPEC-20261122-html-report-install/spec.md`
- forbidden: `.moai/project.yaml`, `CLAUDE.md`

## Plan

구현은 이 SPEC의 승인 뒤에 시작해요. 같은 `skills/moai/SKILL.md`, `references/chains/index.md`, `source-manifest.json`을 바꾸는 이름 바꿈 카드(WORK 라우트를 AGENT로 바꾸는 카드)가 랜딩된 통합 브랜치 끝에서 시작하고, 시작 전에 새 끝을 이 브랜치에 한 번 병합해요(병합이나 커밋은 이 워크트리의 `check affected`가 도는 동안 하지 않아요). 새 파일의 `origin`은 손으로 쓰고 매니페스트는 `moai skill-manifest write`로 다시 써요(공유 파일이라 line lease 안에서).

슬라이스(각각 RED 테스트 먼저, 파일이 지워지는 슬라이스는 지우기 전에 옮기기부터):

- S1 옮기기. `skills/moai-html-report`의 11개 파일을 `git mv`로 `skills/moai/references/report/`로(`SKILL.md`는 `report.md`로, 머리말 제거), 규칙 내용은 그대로. 새 파일 11개의 매니페스트 항목. `tests/html_report_skill.rs`를 새 경로로 옮기고 같은 단언을 지켜요.
- S2 진입점. `SKILL.md`의 `description`과 시작 순서 문장, `chains/index.md`의 한 줄. `references/routes.json`은 안 건드려요. 새 테스트 `report_entry_`.
- S3 번들 팩. `packs.json`과 `creative` 항목, 복사본 폴더, 두 형제 스킬의 문장. 테스트 `report_pack_text_`와 `product_cli`의 기존 스킬 폴더 테스트.
- S4 설치 층 삭제. `src/update/extra_skill.rs`와 `src/update.rs`·`src/update_tux.rs`·`src/update/run_receipt.rs`·`src/update_cleanup.rs`의 연결, 층의 테스트(`tests/update_user_layer_cli.rs`의 118곳, `update_version_folders.rs` 외). `tools/repo_scans.json`과 `NARROWED_FLOOR`의 경로.
- S5 확인과 READY. `cargo fmt --all`, `moai check affected --card`. READY에는 임시 HOME에서 옛 `moai-html-report` 폴더가 있는 설치에 `moai update` 미리보기와 확정을 실제로 돌린 결과, `skill-manifest check` 결과를 실어요. 티어 2라서 `guard-mutant` 줄을 새 거절·가드 테스트마다 적어요(없으면 `none | <이유>`).

## Risks

- 따로 된 스킬의 머리말 `allowed-tools: Read Write Edit Bash(mkdir -p *)`가 moai 스킬 머리말에 없어서, 이 사전 허용이 사라져요. 보고서를 쓸 때 Write와 `mkdir -p`가 호스트의 기본 권한으로 돌아가요(사용자 설정에 따라 물어볼 수 있어요). 따로 된 스킬은 `user-invocable: false`로 `/` 메뉴에 없었어요.
- 옮기는 원본은 `skills/moai-html-report`뿐이고 번들 팩의 `moai-domain-html-report`는 내용이 달라서(두 파일을 `cmp`로 비교한 것까지만 확인했어요) 지우면 그 쪽에만 있던 규칙이 사라질 수 있어요. 어느 쪽이 더 최신인지, 팩 쪽에만 있는 규칙이 있는지는 비교하지 않았어요. 구현 첫 슬라이스(S1) 앞에서 두 SKILL.md의 차이를 읽고, 팩 쪽에만 있는 규칙이 있으면 승인한 사용자에게 알려요.
- 이미 옛 릴리스가 HOME에 깐 `moai-html-report` 폴더는 그대로 남고 더는 갱신되지 않아요(사용자 선택: 옮기는 코드 없음). `src/update_cleanup.rs`가 지금은 그 이름을 설치된 것으로 보고 건너뛰는데, 이 변경 뒤에는 다른 sibling 폴더처럼 판단돼요. 그 판단이 Go 매니페스트로 증명되지 않은 파일에는 "보존"인 것을 `sibling_item`의 코드(그 함수의 앞 40줄)에서 읽었고, 이 변경 뒤의 실제 결과는 AC-6의 테스트이 확인해야 해요.
- `tests/update_user_layer_cli.rs`에 층 이름이 118곳 있어요. 그 파일의 테스트 중 층 말고 다른 것(moai 스킬 설치)을 같이 검증하는 것이 있으면 단언을 약하게 하지 않고 층 부분만 지워야 해요. AC-9의 수동 확인이 이 위험을 가리켜요.
- 패키지 파일 하나 65,536바이트 상한은 카드 본문이 정한 값이에요. 이 저장소에서 그 값을 강제하는 코드는 찾지 못했어요(`src/update.rs:53`의 `FILE_LIMIT`은 262,144예요). 옮길 파일의 가장 큰 것은 `skills/moai-html-report/SKILL.md` 26,442바이트와 템플릿 `pr` 20,775바이트라서 지금은 걸리지 않아요. REQ-1이 상한을 테스트으로 고정해요.
- `templates/bundle-packs/packs.json`의 항목 `sha256`(예: `moai-domain-html-report` 3ab57e1c…)과 팩 전체 요약이 어떻게 계산되는지 읽지 않았어요. 항목을 지운 뒤 다른 항목의 값이 달라지는지는 구현 때 확인해요.
- `tests/dist_include_test.py`(Python)가 `skills/` 폴더 목록이 `["moai", "moai-html-report"]`라고 단언해요(46~47번째 줄). 이 변경 뒤에는 실패해요. 이 프로젝트는 Python을 쓰거나 만들지 않는다는 사용자 지시(2026-11-25)가 있어서, 이 SPEC의 Scope에 넣지 않았어요. 두 문자열을 고치는 일을 이 카드가 해도 되는지 리더가 정해야 해요(U-1).
- 같은 `skills/moai/SKILL.md`와 매니페스트를 바꾸는 카드가 둘 이상일 때의 순서는 Plan 첫 문단이 정해요. 그 이름 바꿈 카드보다 먼저 랜딩하면 이름 바꿈과 겹쳐요.
- 옛 보고서 SPEC 두 개(SPEC-20261122-html-report-skill, SPEC-20261122-html-report-install)의 `Result`와 본문은 그대로 이력으로 남아요. 그 SPEC들의 상태를 닫을지는 이 SPEC의 범위가 아니에요.

## Interview

- Q1: 이 작업의 범위와 방향은? → A: (사용자 지시와 선택, 2026-12-07 07:4x KST, 결정 로그 ⑱, 리더 전달) html 보고서의 규칙과 템플릿을 `skills/moai/references` 아래 한 곳에 두고, 따로 된 스킬 `skills/moai-html-report`, 번들 팩 `moai-domain-html-report`와 `packs.json` 항목, 설치 층 `src/update/extra_skill.rs`와 그 테스트을 없애요.
- Q2: 이미 깐 옛 폴더는 어떻게 하나? → A: (사용자 선택, 같은 시각) 옮기는 코드를 만들지 않아요. "아직 배포 전이니 제거".
- Q3: 아티팩트나 html 보고서를 달라고 하면? → A: (사용자 지시, 같은 시각, 카드 기준 5) 늘 이 보고서 참조를 쓰도록 moai 스킬의 description과 진입점에 적어요.
- Q4: 남은 선택은 무엇인가? → A: 아래 Decisions D-3(라우트를 새로 만들지 않고 진입점 문장으로 보내기)와 D-4(참조 폴더 이름), Risks의 U-1(Python 테스트 한 줄). 권장안은 코드를 읽은 결과에 근거한 제안이고, 사용자가 이 SPEC을 승인하면 그 값이 정해져요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 규칙과 템플릿을 moai 스킬의 참조 `skills/moai/references/report/` 한 곳에 두고, 따로 된 스킬과 번들 팩 복사본과 설치 층을 없앤다. | 사용자 지시와 선택(2026-12-07 07:4x KST, 결정 로그 ⑱). 설치할 스킬이 하나라서 update 층이 필요 없어요. | 옮긴 파일과 층을 이전 커밋에서 되살려요. |
| D-2 | 옛 `moai-html-report` 폴더를 HOME에서 옮기거나 지우는 코드는 만들지 않는다. | 사용자 선택(같은 시각): 배포 전이라 옮길 사용자가 없어요. | 정리 코드를 더하려면 새 SPEC이 필요해요. |
| D-3 | 새 라우트를 만들지 않고 `SKILL.md`의 시작 순서 문장과 `description`, `chains/index.md`의 한 줄로 보고서 요청을 참조로 보낸다. | 작성 레인의 제안: 보고서는 다른 라우트가 쓰는 마무리 단계라서 라우트 하나로 가르면 `routes.json`(이름 바꿈 카드가 키 이름을 바꾸고 있어요)과 라우트 단어 규칙을 건드려요. 카드 기준 5가 "라우트(또는 진입점)"로 열어 뒀어요. 사용자 승인 때 정해져요. | 라우트 `REPORT`를 더해요(`routes.json`, `workflows/report.md`). |
| D-4 | 참조 폴더 이름은 `skills/moai/references/report/`이고 진입 파일은 `report.md`다. | 작성 레인의 제안: 따로 된 스킬의 `SKILL.md` 본문을 그대로 `report.md`로 옮기고 `references/` 하위 구조를 한 단계 줄여요(`report/artifact-contract.md`, `report/templates/*.mustache`). | 폴더 이름을 바꾸는 한 커밋. |

## Result

작업: 따로 된 html 보고서 스킬의 규칙과 템플릿을 `skills/moai/references/report/`로 옮기고, 따로 된 스킬·번들 팩 복사본·설치 층을 없앴어요. 근거: 이 SPEC의 승인(결정 로그 ⑲)과 사용자 선택 U-1.

체크한 개정: 체크는 `a2d8e13ef89f2e5264a04bad0d5a4510757d7af9`에서 했어요. 이 Result를 적은 커밋은 그 위에서 이 파일만 바꿔요. 기준(base)은 통합 브랜치 끝 `828d92c59e3cca8ffe596957bb4e53bc759dddf2`이고, 변경은 51개 파일(+527 −7399)이에요.

바뀐 것:
- S1 옮기기: 11개 파일을 `git mv`로 `skills/moai/references/report/`에 옮겼고(`SKILL.md`는 `report.md`로, 머리말과 "별도 스킬" 문단 제거), 규칙 내용은 그대로예요. 새 파일 11개의 `origin`을 손으로 쓰고 `moai skill-manifest write`로 매니페스트를 다시 썼어요(line lease 안에서).
- S2 진입점: `skills/moai/SKILL.md`의 `description`과 시작 순서 문장에 요청 단어 셋을 적었고(참조는 `report/report.md`와 "references folder"로 적어요: 본문의 `references/` 경로가 네 개로 고정이라서), `chains/index.md`에는 표 행 대신 규칙 목록에 한 줄을 더했어요. `routes.json`은 건드리지 않았어요(D-3).
- S3 번들 팩: 복사본 폴더와 `packs.json`의 `base_names`·`creative` 항목을 없애고, 형제 스킬 둘과 `authoring.md`의 문장을 새 참조로 바꿨어요. 항목 `sha256`은 바꾸지 않았어요(Go 자산 지도의 값이고 편집 때 갱신된 선례가 없어요).
- S4 설치 층 삭제: `src/update/extra_skill.rs`와 `update.rs`, `update_tux.rs`, `run_receipt.rs`, `update_cleanup.rs`의 연결을 없앴어요. `NARROWED_FLOOR`(8→7개)와 `tools/repo_scans.json`의 경로 둘도 고쳤고(line lease 안에서), 새 테스트 파일을 읽기 스캔 `reads-shipped-files`에 등록했어요.
- U-1: `tests/dist_include_test.py`에서 skills 폴더 목록 테스트 하나만 지웠고(Python은 쓰거나 돌리지 않았어요) 같은 확인을 `tests/html_report_skill.rs`의 Rust 테스트로 옮겼어요.

검증(돌린 명령과 결과):
- `cargo fmt --all` 뒤 `env -u CLAUDE_CODE_SESSION_ID moai check affected --card 828d92c59e..a2d8e13ef8`: `result=PASS`, diff_check 0, fmt 0, ledger 0, clippy 0, windows_clippy 0, test 0이고 테스트는 fast 5238개와 slow 32개가 통과했어요(`flaky=[]`, 로그 `target/check-affected-a2d8e13ef89f`). summary에 `selection=full`이 찍혀요. `card_wide` 사유가 audit floor이기 때문이고, 경로는 `src/home_install.rs`, `src/update/run_receipt.rs`, `src/update_cleanup.rs`, `tools/repo_scans.json`이에요. 그 실행은 앞 실행(`target/check-affected-73ba928dd382`)의 `rerun_of`이고, 이 체크 로그에서 AC 대상 바이너리(`html_report_skill`, `update_user_layer_cli`, `host_home_cli`, `update_run_receipt_cli`, `update_tux_tidy`, `update_cleanup_cli`, `check_affected_card_areas`, `home_write_scan`, `style_banner_scan`, `product_cli`, `next_flow_skill_scan`)의 통과 줄을 확인했어요.
- 체크가 막힌 앞 네 번: test_tables(새 테스트를 읽기 스캔에 등록 안 함), 컴파일(`style_banner_scan` 배열 길이 29→28), clippy(한 요소 `for` 반복문 3곳), 테스트 2개(`SKILL.md` 본문의 경로 수, 백틱 `mode`). 모두 이 변경이 원인이라 고쳤어요.
- `moai skill-manifest check --dir .`: `PASS`(`changed`와 `dropped`가 비어 있어요).
- 새 가드 테스트의 뮤턴트(`target/c828/mutants.sh`, 한 번에 하나씩 heavy 슬롯 `--max 2`에서 이름 있는 테스트만): 기준 실행 M0은 exit 0이었고, 뮤턴트 11개는 모두 의도한 테스트가 단언으로 잡았어요(exit 101, 컴파일 오류 없음, 살아남은 것 없음). 옛 스킬 폴더 복귀, 엉뚱한 `skills/` 폴더, 번들 팩 복사본 복귀, `packs.json`과 팩 파일의 옛 이름, 형제 스킬의 참조 삭제, 진입 문장 삭제, 템플릿 삭제, 65,536바이트 초과, `update_cleanup`의 옛 폴더 건너뛰기, `run_receipt` 문구 변경이에요.

Acceptance:
- AC-1 met: `html_report_skill` 8개 테스트 통과, 크기 상한은 뮤턴트 M9가 잡았어요.
- AC-2 met: `report_entry_` 통과, 뮤턴트 M7이 잡았어요.
- AC-3 met: `report_removed_`와 `product_cli skill_package::` 통과, 뮤턴트 M1~M4가 잡았어요.
- AC-4 met: `report_pack_text_` 통과, 뮤턴트 M5와 M6이 잡았어요.
- AC-5 met: `update_user_layer_cli`, `host_home_cli`, `update_run_receipt_cli`, `update_tux_tidy` 통과, 뮤턴트 M11이 잡았어요.
- AC-6 met: `update_cleanup_cli` 통과, 뮤턴트 M10이 잡았어요.
- AC-7 met: `check_affected_card_areas`, `home_write_scan`, `style_banner_scan` 통과.
- AC-8 met: `moai skill-manifest check --dir .` PASS.
- AC-9 not_run(리뷰어 몫): 테스트 변경은 13개 파일 +228 −1007이에요. 보고서 테스트 `tests/html_report_skill.rs`의 `assert` 줄은 34개에서 45개로, 테스트 함수는 4개에서 8개로 늘었어요(기존 단언은 약하게 하지 않았어요).
- 위 명령은 AC의 verify 줄 그대로 하나씩 돌린 것이 아니라, 같은 바이너리를 카드 체크가 돌린 결과예요.

돌리지 못한 것과 남은 틈:
- 위험 경로의 셸 실행(임시 HOME에서 옛 `moai-html-report` 폴더가 있는 설치에 `moai update`를 미리보기와 확정까지)은 `not_run`이에요. 명령에 `HOME=`을 붙이자 worktree 가드가 거절했고, 다른 방법으로 우회하지 않았어요. 대신 같은 경로를 임시 HOME에서 실제 CLI로 도는 `the_clean_up_treats_an_old_report_skill_folder_like_any_other_sibling`이 체크에서 통과했고, M10이 그 테스트의 단언이 실제로 걸리는 것을 보였어요.
- 번들 팩의 옛 `moai-domain-html-report`와 패키지 `SKILL.md`는 앞 60줄만 비교했어요. 팩 쪽에만 있는 규칙이 있는지는 끝까지 보지 않았어요.
- 한글 요청 단어(아티팩트, html 보고서)가 영어 전용 지침 파일 세 곳에 들어 있어요. 사용자가 치는 단어 그대로 필요해서 넣었어요.
- 옛 보고서 SPEC 두 개의 본문은 건드리지 않았어요.
