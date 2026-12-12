---
id: SPEC-20261212-release-main-sync
title: "릴리스 뒤 동기화: origin/main을 NeXT에 기록만 합치고 절차에 넣기"
status: approved
revision: 1
created: 2026-12-12
approval: {by: user, at: 2026-12-12, basis: "사용자 결정(C-1034 SPEC 승인, 2026-12-12 20:00 KST; 리더 USER-DECISION 노트, 결정 로그 272행)", digest: "sha256:4416874e152fd80415d0ca207ea616adc7ffae55a15adfa2adbfe94f3c7a4b23"}
---

# 릴리스 뒤 동기화: origin/main을 NeXT에 기록만 합치고 절차에 넣기

## Intent
릴리스 PR(#3243)이 main에 머지되면서 원격 main 팁 `0096c948be`가 생겼는데, NeXT는 이 머지 커밋을 몰라요(NeXT와 main의 공통 조상은 `9e3910287b`이고, main의 트리는 그 조상의 트리와 같아요). 그래서 다음 릴리스 PR이 main의 머지 커밋을 모르는 채로 가요(사용자 지시 2026-12-12). 이 SPEC은 (1) 이번 한 번 `origin/main`을 NeXT에 파일 변경 없이 기록만 합치고, (2) 같은 일을 릴리스 절차(`skills/moai/references/flows/landing-release.md`)의 한 단계로 적어 다음 릴리스부터 빠뜨리지 않게 해요.

## Docs
- none: 저장소 안의 릴리스 절차와 git 머지 한 번이라 외부 문서에 기대지 않아요. 머지가 트리를 바꾸지 않는다는 점은 이 저장소에서 `git merge --no-ff --no-commit origin/main`을 실제로 돌려 `git diff HEAD --stat`가 0줄인 것으로 확인했어요(2026-12-12).

## Non-goals
- 로컬 `main` 브랜치를 만들거나 옮기지 않아요(보호 훅이 막아요).
- 원격 `main`에 아무것도 푸시하지 않아요.
- 이 동기화를 `moai` 명령으로 자동화하지 않아요(열린 질문 Q1).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The integration branch shall descend from the `origin/main` tip left by the release pull request after this change lands.
- REQ-2: The join commit shall leave the integration tree unchanged.
- REQ-3: The release flow document shall carry a step that records `origin/main` in the integration branch after a release pull request merges.
- REQ-4: The step shall name only the remote-tracking `origin/main`, never a local `main` branch.
- REQ-5: IF `git diff HEAD --stat` prints anything after the merge, THEN the step shall tell the lander to stop and report instead of committing.
- REQ-6: The skill source manifest shall carry the sha256 of the changed document.

## Acceptance

- AC-1 (REQ-1): the integration branch contains the `origin/main` tip · verify: `git merge-base --is-ancestor origin/main HEAD`
- AC-2 (REQ-2): the join commit and its first parent have the same tree · verify: `git diff HEAD^1 HEAD --stat`
- AC-3 (REQ-3, REQ-4, REQ-5): the document names the step, `origin/main` and the empty-diff rule · verify: `git grep -n -e "Record main in the integration branch" -e "git diff HEAD --stat" -- skills/moai/references/flows/landing-release.md`
- AC-4 (REQ-6): the manifest hash matches the document · verify: `cargo test --locked --offline --test product_cli source_manifest_covers_every_package_file`

## Scope

- write: `skills/moai/references/flows/landing-release.md`, `.moai/specs/SPEC-20261212-release-main-sync/spec.md`; shared through a line lease: `skills/moai/references/source-manifest.json`
- read-only: `origin/main`, the integration branch
- forbidden: a local `main` branch, a push to `main`, deleting or rewriting history

## Plan

1. Write the step into the document and update the manifest hash under a line lease.
2. Commit the SPEC and the document; after the SPEC is approved, fill the Result and commit it.
3. In the same worktree run `git merge --no-ff --no-commit origin/main`, check that `git diff HEAD --stat` prints nothing and commit the merge.
4. Take the card check once for READY; a session that did not make the change reviews it.

## Risks

- `origin/main` can move again before the join lands (a hotfix to main); the lander then fetches again and the check in REQ-5 decides.
- The join is a merge commit, so the lander must not squash or rebase it away when it lands.
- The integration tip moves while this card is in review; the lander joins the new tip once, as for any head.

## Interview

- Q1: 릴리스 뒤 합침을 `moai` 명령(`moai release-sync` 같은 것)으로 돌리고 빈 diff 확인까지 보고하게 할까요, 아니면 문서 단계로 둘까요? → A: 열린 질문이에요. 기본은 문서 단계로 두고, 첫 릴리스 몇 번에서 명령이 무엇을 확인해야 하는지 본 뒤 사용자가 자동화 여부를 정해요.

## Decisions

- D-1: A plain `git merge --no-ff --no-commit` with an empty-diff check, not `git merge -s ours`: `-s ours` would drop main's content without a trace if main ever carried a change the integration branch lacks, while the check stops and reports it.
- D-2: One join per release, made by the lander in a worktree of its own, not a standing job: a release is rare and the join is one command.
- D-3: This card makes the join for the 4.2650.0 release itself, as the last commit of its branch, so the document step is exercised once before it is written down for the next release.

## Result

- 절차: `skills/moai/references/flows/landing-release.md`에 "Record main in the integration branch after the release" 절을 더했어요. `origin/main`을 가져와 릴리스 PR의 머지 커밋을 읽어 확인하고, 통합 팁에서 딴 worktree에서 `git merge --no-ff --no-commit origin/main`을 하고, `git diff HEAD --stat`가 비어야 커밋하며(출력이 있으면 멈추고 보고), 작성자가 아닌 세션이 리뷰한 뒤 배치로 랜딩해요. 로컬 `main`은 쓰지 않고 `origin/main`만 써요. 소스 매니페스트의 문서 sha256을 `11f4178b…`로 바꿨고 `source_manifest_covers_every_package_file`가 통과해요.
- 이번 릴리스의 합침: 이 브랜치의 마지막 커밋이 `origin/main`(`0096c948be`)을 합치는 머지 커밋이고, 첫 부모와 트리가 같아요(`git diff HEAD^1 HEAD --stat` 0줄).
- 열린 질문 Q1(`moai` 명령으로 자동화)은 기본값(문서 단계)으로 남아요.
- 한계: GitHub 쪽 PR #3243의 상태는 읽지 않았고 `origin/main` 팁만 `git fetch`로 읽었어요.
