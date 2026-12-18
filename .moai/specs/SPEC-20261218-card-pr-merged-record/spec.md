---
id: SPEC-20261218-card-pr-merged-record
title: "card pr: 호스트 호출 없이 머지된 PR을 URL과 머지 커밋으로 기록하기"
status: approved
revision: 1
created: 2026-12-18
approval: {by: user, at: 2026-12-18, basis: "사용자 선택(리더 채팅 질문, 2026-12-18 09:44 KST): '승인 (Recommended)' — SPEC 1판 그대로 승인(호스트 중립 머지 기록, card_link만 재구성, D-4 로컬 통합 브랜치 유지)", digest: "sha256:7e368cb6f2a7d6c8df1a13be7354e83e4c2484f0a5cc951f4dc387190f64fca8"}
---

# card pr: 호스트 호출 없이 머지된 PR을 URL과 머지 커밋으로 기록하기

## Intent

`github-flow`에서 `card done`은 머지된 PR 링크를 요구하는데, `card pr`은 GitHub 커넥터로만 PR 상태를 읽어요. Azure DevOps 같은 다른 호스트의 프로젝트는 링크를 기록할 길이 없어서 카드가 `review`에 남아요(GitHub 이슈 #3265). `card pr`에 호스트를 부르지 않고 "머지된 PR의 URL + 머지 커밋"을 기록하는 길을 더해요. 호스트 대신 로컬 git이 머지 커밋이 통합 브랜치 tip에 포함됐는지 확인하므로, 호스트와 무관하고 squash 머지도 닫혀요.

## Docs

```
moai card pr <card> --generation 1 \
  --merged-url https://dev.azure.com/org/proj/_git/repo/pullrequest/42 \
  --merge-commit 3f2a9c1
```

- `--merged-url`과 `--merge-commit`은 항상 함께 와요. 번호 인자(`card pr <card> 42`)와는 같이 쓰지 못해요(번호 경로는 호스트를 읽는 지금 그대로예요).
- 머지 커밋이 로컬 저장소의 커밋이고, 프로필 `work_flow.integration_branch`의 tip에 포함될 때만 기록해요. 아니면 아무것도 쓰지 않고 거절해요(원격에서 머지됐다면 먼저 `git fetch`와 통합 브랜치 갱신이 필요해요).
- 기록된 링크는 `merged` 링크라서 `card done`이 그대로 통과시켜요. 카드 head가 통합 브랜치의 조상일 필요가 없으므로 squash 머지도 닫혀요.
- URL의 호스트가 `github.com`이면 `github`, `gitlab.com`이면 `gitlab`, 그 밖은 `other`로 기록해요. 프로젝트 이름은 `other`에서 `<호스트>/<경로>` 소문자예요(예: `dev.azure.com/org/proj/_git/repo`).

## Non-goals

- 호스트 API 호출을 더하지 않아요(커넥터 추가는 별개예요). 사용자가 준 URL의 존재나 머지 여부는 호스트에 확인하지 않아요; 증거는 로컬 git의 머지 커밋 포함뿐이에요.
- `card finish --head`와 `card landed`의 조상 검사는 바꾸지 않아요(`card done`만 squash 머지로 닫혀요).
- `card.source_host`(카드가 어느 호스트의 이슈에서 왔는지)의 CHECK는 바꾸지 않아요. 새 호스트 값이 필요한 곳은 링크의 `target_host`뿐이에요.
- 번호 경로의 커넥터 동작과 GitHub 외 호스트 거절(`require_implemented`)은 그대로예요.

## Requirements

- REQ-1: When `card pr` is given `--merged-url` and `--merge-commit` together, the command shall record a `merged` pull request link for the card without calling any host connector.
- REQ-2 (REQ-1): IF the merge commit does not name a commit of the local repository, or that commit is not contained in the tip of the profile's `work_flow.integration_branch` (or the profile names none), THEN the command shall refuse and write nothing.
- REQ-3 (REQ-1): The command shall resolve the merge commit to its full 40-hex id and store that id as the link's `merge_ref`.
- REQ-4 (REQ-3): The recorded link shall satisfy `card done` as a merged pull request, also when the card's own head is not an ancestor of the integration branch.
- REQ-5 (REQ-1): The command shall read the link's host, project and number from the URL: `github.com` becomes `github` and `gitlab.com` becomes `gitlab` with their owner/repo project, and any other host becomes `other` with the project `<host>/<path before the number>` in lower case.
- REQ-6 (REQ-5): IF the URL is not `https`, has no final number of 1 or more, or has a space or control character, THEN the command shall refuse before any write.
- REQ-7 (REQ-5): IF the card came from a host project (`card.source_host` and `card.source_project`) and the URL names another host or project, THEN the command shall refuse and write nothing (the existing `pr_project` rule).
- REQ-8: The command shall accept `--merged-url` only together with `--merge-commit`, and neither together with a pull request number.
- REQ-9 (REQ-1): The command shall check the holder and the generation as the number path does, before any write.
- REQ-10: When a writable open finds a ledger whose `card_link.target_host` check accepts only `github` and `gitlab`, the open shall rebuild `card_link` with a check that also accepts `other`, in one transaction after a backup copy, keeping every row, its link id, its indexes and its triggers.
- REQ-11 (REQ-10): IF the ledger already accepts `other`, THEN the open shall not touch it.
- REQ-12: `card pr --help` and the flow reference of the skill shall describe the merged-record path.

## Acceptance

- AC-1 (REQ-2, REQ-7, REQ-8, REQ-9): 로컬 커밋이 아니거나 통합 tip에 없는 머지 커밋, 한쪽만 준 옵션, 번호와 함께 준 호출, 다른 호스트 프로젝트에서 온 카드는 거절되고 장부가 그대로예요 · verify: `cargo test --test card card_pr_merged_record_cli::refusals_write_nothing`
- AC-2 (REQ-1, REQ-3, REQ-4, REQ-5): github-flow 픽스처에서 squash 머지 커밋과 Azure DevOps URL로 기록한 링크(`other`, 전체 SHA)로 `card done`이 카드를 닫아요 · verify: `cargo test --test card card_pr_merged_record_cli::squash_merge_closes_card`
- AC-3 (REQ-5, REQ-6): URL 해석이 github·gitlab·other와 잘못된 URL을 규칙대로 가려요 · verify: `cargo test --test card card_pr_merged_record_cli::merged_url_is_read_by_host`
- AC-4 (REQ-10, REQ-11): 이전 스키마(`target_host`가 github·gitlab만 받음) 레저가 열릴 때 카드·링크·이벤트·트리거가 그대로 남고 `other`를 받아요; 이미 새 스키마면 건드리지 않아요 · verify: `cargo test --test card card_pr_merged_record_cli::old_ledger_keeps_rows_after_upgrade`
- AC-5 (REQ-7): 기존 GitHub `card pr` 경로와 호스트 프로젝트 출처 거절이 그대로예요 · verify: `cargo test --test card card_work_cli`
- AC-6 (REQ-12): 도움말이 새 옵션을 설명해요 · verify: `cargo test --test card card_pr_merged_record_cli::help_describes_merged_record`
- AC-7: card 체크가 result=PASS예요 · verify: `moai check affected --card <base>..<head>`

## Scope

- write: `src/card/work.rs`
- write: `src/ledger/workflow.rs`
- write: `src/ledger/schema.rs`
- write: `src/ledger/migrate.rs`
- write: `src/ledger/open.rs`
- write: `src/ops/card.rs`
- write: `tests/card/card_pr_merged_record_cli.rs`
- write: `tests/card/main.rs`
- write: `skills/moai/references/internal/sdd.md`
- write: `.moai/specs/SPEC-20261218-card-pr-merged-record/`

`src/ops/card.rs`(옵션 배선)와 도움말 픽스처는 shared file이라 `card line-lease`로 써요. 카드의 처음 다섯 경로에 `src/ledger/migrate.rs`, `src/ledger/open.rs`, `tests/card/main.rs`와 흐름 문서를 `card scope`로 더하고 노트에 이유를 남겨요.

## Plan

1. 이 SPEC을 초안하고 `approval_digest`를 카드 노트로 보고해 승인을 기다려요. 승인 전에는 구현 커밋을 하지 않아요.
2. 승인 뒤 카드에 SPEC을 연결하고 `card scope`로 범위를 넓혀요.
3. 실패하는 테스트를 먼저 써요(`tests/card/card_pr_merged_record_cli.rs`, 한 줄을 `tests/card/main.rs`에): 거절 묶음, squash 닫기, URL 해석, 이전 스키마 업그레이드, 도움말.
4. `schema.rs`의 `card_link` DDL에 `other`를 넣고, `migrate.rs`에 이전 레저용 `card_link` 재구성(백업 뒤 한 트랜잭션, `legacy_alter_table`로 트리거 참조 보존)을, `open.rs`의 writable open에 호출을 더해요.
5. `workflow.rs`의 `link_pr` 호스트 검사에 `other`를 더하고, `work.rs`에 URL 해석·로컬 git 확인·기록 경로를, `ops/card.rs`에 옵션을 더해요.
6. 흐름 문서와 도움말을 고치고, `cargo fmt --all`과 lint 뒤 카드 체크 result=PASS로 READY해요(`--mutants` 포함).

## Risks

- `card_link` 재구성은 `card_done_guard` 트리거가 이 테이블 이름을 읽으므로, 이름 바꾸기 때 트리거 참조 오류가 날 수 있어요. 완화: `PRAGMA legacy_alter_table`을 쓰고, 테스트가 트리거 존재와 닫기 동작까지 확인해요. 실패하면 트랜잭션이 롤백되고 백업이 남아요.
- 사용자가 준 URL은 호스트로 검증되지 않아요. 완화: 증거는 통합 브랜치 포함 커밋이고, URL은 링크의 표시용 신원이에요. 같은 카드에 같은 URL을 다시 쓰면 기존 링크를 갱신해요.
- 로컬 통합 브랜치가 원격보다 낡으면 정당한 머지 커밋도 거절돼요. 완화: 거절 문구가 `git fetch`와 브랜치 갱신을 알려요.
- 오래된 build가 `other` 링크 행을 만나면 `HostKind` 읽기에서 실패할 수 있어요. 완화: 링크 읽기는 문자열로만 다루고, 테스트로 `card show`·`card list`가 `other`를 표시하는지 확인해요.

## Interview

- Q1: 이 SPEC 1판을 승인할까요? → A: (대기)

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 옵션 이름은 `--merged-url`과 `--merge-commit`이에요. | 카드 본문의 예시 이름 | 이름 바꾸기 |
| D-2 | 새 호스트 값은 `other` 하나예요(URL 호스트는 프로젝트 이름에 담아요). | 카드 본문 "URL에서 읽은 호스트 또는 other" 중 CHECK를 열거형으로 유지하는 쪽 | 호스트별 값 추가 |
| D-3 | 재구성은 `card_link`만 해요. `card.source_host`는 이슈 출처 호스트라 이 일과 무관해요. | 카드 본문은 두 CHECK를 적었으나 링크 기록에 필요한 것은 `target_host`뿐 | `card`도 재구성 |
| D-4 | 통합 브랜치는 프로필 `work_flow.integration_branch`의 로컬 브랜치예요(flow 종류와 무관). | 카드 본문 "프로필의 브랜치" | 원격 추적 브랜치도 허용 |
| D-5 | `user_version`은 1로 두어요(기존 done guard 업그레이드와 같은 방식). | `migrate.rs` 헤더의 SPEC 결정 D-1 | 버전 올리기 |

## Result

구현: `card pr --merged-url <url> --merge-commit <sha>`를 더했어요(src/card/work.rs의 `pr_merged`, `parse_merged_url`, `proven_merge_commit`). 호스트를 부르지 않고 로컬 git으로 머지 커밋이 프로필 `work_flow.integration_branch` tip에 포함됐는지 확인해요(flow 종류와 무관). `card_link.target_host` CHECK는 `other`를 받도록 바꿨고(src/ledger/schema.rs), 이전 레저는 writable open에서 백업 뒤 한 트랜잭션으로 재구성돼요(src/ledger/migrate.rs `upgrade_card_link_hosts`, src/ledger/open.rs). `src/ops/card.rs` 배선은 line-lease로 했어요. 흐름 문서는 바이트 한도 때문에 `skills/moai/references/internal/sdd.md`(규칙 7)에 썼어요.

- AC-1: `refusals_write_nothing`, `a_profile_without_an_integration_branch_refuses`, `a_card_from_a_host_project_takes_only_that_project`가 통과해요(거절 뒤 이벤트·링크 수 그대로).
- AC-2: `squash_merge_closes_card`가 통과해요(카드 head가 아닌 squash 커밋과 Azure DevOps URL로 기록한 `other` 링크로 `card done`이 닫아요).
- AC-3: `merged_url_is_read_by_host`가 통과해요.
- AC-4: `old_ledger_keeps_rows_after_upgrade`가 통과해요(이전 CHECK 레저의 카드·링크·이벤트·인덱스·트리거 보존, 백업 하나, 두 번째 open은 건드리지 않음).
- AC-5: `card_work_cli`와 `ledger_workflow`가 그대로 통과해요(63개 통과).
- AC-6: `help_describes_merged_record`가 통과해요.
- AC-7: 카드 체크는 READY 노트의 요약 줄이 증거예요.

Docs 예시와 다른 점: URL이 `other`일 때 프로젝트 이름은 REQ-5 그대로 번호 앞의 경로 전체예요. Azure DevOps는 `dev.azure.com/org/proj/_git/repo/pullrequest`이고, Docs의 예시 `…/_git/repo`는 `pullrequest`를 뺀 표기 실수예요(승인된 본문은 건드리지 않았어요).
