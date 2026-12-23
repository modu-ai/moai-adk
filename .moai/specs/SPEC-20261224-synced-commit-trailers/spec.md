---
id: SPEC-20261224-synced-commit-trailers
title: "다른 브랜치를 합칠 때, 그 브랜치에 이미 있던 커밋의 트레일러는 알리기만 하고 실패로 세지 않아요"
status: approved
revision: 1
created: 2026-12-24
branch: spec/synced-commit-trailers-20261224
approval: {by: user, at: 2026-12-23, basis: "사용자 승인 2026-12-24 00:37 KST: SPEC-20261224-synced-commit-trailers 개정 1 그대로, 리더 채팅 AskUserQuestion 승인 (Recommended), 4.2652.1 패치에 포함", digest: "sha256:5e1792d323d36a32266cdbc7d7cfd5160225ac4321fc06bebf128d90a65d70d3"}
---

# 합쳐서 들어온 예전 커밋 때문에 검사가 실패하지 않게 해요

## Intent

GitHub #3277의 문제예요. `work_flow.sync_sources`에 적은 브랜치(예: `develop`)를 통합 브랜치에 합치면, 그 브랜치에 이미 있던 커밋까지 새 커밋처럼 검사해요. 그중 `Moai-Verified` 줄이 없는 커밋이 하나라도 있으면 `check affected`가 `trailers=1`, `result=FAIL`이 되고, `card verdict`는 tier 2 PASS를 거절해요. 이미 머지된 커밋은 고칠 수 없어서 제보한 프로젝트는 통합 브랜치 랜딩을 모두 멈췄어요.

2026-12-23에 임시 저장소에서 재현했어요. 합친 범위 `HEAD^1..HEAD`는 종료 코드 1, `failing: 1`(`missing_verified`)이고, 같은 커밋 하나만 검사하면 종료 코드 0이에요.

| 커밋 | 지금 | 이 SPEC 뒤 |
| --- | --- | --- |
| `sync_sources`의 브랜치에 이미 있는 커밋 | 트레일러가 없으면 실패 | 결과에는 남기고 실패로 세지 않아요. 어느 브랜치에서 왔는지 적어요 |
| 이번에 새로 만든 커밋 | 트레일러가 없으면 실패 | 그대로 실패 |
| 목록에 없는 브랜치에서 합쳐진 커밋 | 트레일러가 없으면 실패 | 그대로 실패 |

통과 조건을 바꾸는 일이라 tier 2예요. 어떤 커밋을 봐주는지가 넓어지지 않도록, 목록은 **합치기 전 커밋에 들어 있는 프로필**에서만 읽어요. 같은 변경에서 목록에 브랜치를 더해 자기 커밋을 봐주게 할 수는 없어요.

## Non-goals

- 사람이 예외를 직접 적어 통과시키는 명령. 대신 봐준 커밋의 수와 브랜치가 검사 결과 줄에 남아요(REQ-7).
- 커밋 메시지의 카드 번호 규칙(`card_number`)과 읽을 수 없는 커밋 기록(`malformed_trailers`)의 완화. 둘은 지금처럼 실패해요.
- 규칙의 시작 커밋을 고르는 방법과 병합 커밋을 건너뛰는 방식의 변경.
- `Moai-Session` 줄로 작성자를 가리는 리뷰 규칙(`audit_gate`)의 변경.
- `card land-sync`의 순서나 승인 조건의 변경.

## Docs

NeXT `b6838d102d`에서 읽은 것(2026-12-24)이에요.

- `src/trailers.rs`의 `check_rules`가 범위의 커밋을 읽어 판정해요. `trailer-check`, `check affected`의 `trailers` 단계(`src/check_affected.rs`의 `trailers_step`), `card submit`, 번들 검사가 모두 이 함수를 써요. 그래서 여기 한 곳을 고치면 네 곳이 같이 바뀌어요.
- `verified_cover`는 그 줄을 가진 커밋의 자손에 줄을 요구해요. #3277의 `fix: b`는 같은 브랜치의 `feat: a` 뒤에 있어서 걸려요.
- `sync_sources`는 이미 있는 키예요. 지금은 `card land-sync`만 읽고, 최대 8개의 브랜치 이름이에요(`src/profile.rs`).
- `card land-sync`는 넓은 검사를 스스로 돌려서 같은 단계에 걸려요. 코드로만 확인했고 실행은 안 했어요(AC-6에서 실행해요).
- 검사 결과 줄을 읽는 쪽(`src/card/ready_receipt.rs`)은 값이 숫자뿐인 단어만 종료 코드로 읽어요. 그래서 `from_sync=develop:3` 같은 단어는 예전 버전이 읽어도 실패로 보지 않아요.

## Requirements

- REQ-1: The trailer rules of a range shall treat a commit of that range as synced when it is reachable from the tip of a branch listed in `work_flow.sync_sources`.
- REQ-2: When a synced commit has a `missing_spec`, `malformed_spec`, `malformed_session`, `missing_verified`, `malformed_verified` or `unread_trailer_line` finding, the answer shall keep that finding with `fails: false` and name the branch in `synced_from`. · failure: none — REQ-3 and REQ-5 keep every other commit failing.
- REQ-3: The trailer rules shall judge every commit that is not synced, and every `malformed_trailers` and `card_number` finding, as before.
- REQ-4: The list shall be read from the project profile as the left commit of the range holds it, never from the working tree or from a later commit.
- REQ-5: IF that commit holds no readable profile, or the range is not written `<base>..<head>`, or a listed branch does not exist, THEN no commit shall count as synced through it.
- REQ-6: The tip of a listed branch shall be `refs/remotes/origin/<name>` when that reference exists, and `refs/heads/<name>` otherwise.
- REQ-7: When `check affected` leaves such a finding out of its failures, its summary line shall carry one `from_sync=<branch>:<commits>` word. · failure: none — REQ-8 covers a run that leaves none out.
- REQ-8: IF no finding was left out, THEN the summary line shall stay exactly as before.
- REQ-9: The trailer guidance and the review page of the user docs shall say which commits are reported without failing and where the list is read.

## Acceptance

- AC-1 (REQ-1, REQ-2): #3277의 재현 순서에 `sync_sources: ["develop"]`를 먼저 커밋해 두면 `trailer-check HEAD^1..HEAD`가 종료 코드 0, `failing: 0`이고, `fix: b`의 `missing_verified`는 `fails: false`, `synced_from: develop`으로 남아요. `spec/` 브랜치에서 `Moai-Spec`이 없는 합쳐진 커밋도 같아요 · `synced_commits_are_reported_and_do_not_fail` · verify: `cargo nextest run --locked --offline --test card -E 'test(trailer_verified_cli::synced)'`
- AC-2 (REQ-3): 합친 뒤 새로 만든 커밋에 줄이 없으면 실패하고, 목록에 없는 브랜치에서 온 커밋도 실패하고, `develop`에 있던 `malformed_trailers`와 `card_number`도 그대로 실패해요 · `synced_rule_leaves_every_other_commit_failing` · verify: 위 명령
- AC-3 (REQ-4, REQ-5): 목록을 같은 범위 안에서 더한 경우, 커밋하지 않고 작업 폴더에서만 더한 경우, 왼쪽 커밋에 프로필이 없거나 읽을 수 없는 경우에 모두 그대로 실패해요 · `synced_list_is_read_from_the_left_commit_only` · verify: 위 명령
- AC-4 (REQ-5, REQ-6): `origin/develop`이 있고 그 커밋이 로컬 `develop`에만 있으면 실패하고, `origin/develop`에 있으면 봐줘요. `origin`이 없으면 로컬 `develop`을 쓰고, 둘 다 없으면 실패해요 · `synced_tip_prefers_the_origin_copy` · verify: 위 명령
- AC-5 (REQ-7, REQ-8): 합친 범위의 `check affected`가 `result=PASS`이고 결과 줄에 `from_sync=develop:1`이 있고 `trailers=1`이 없어요. 봐준 커밋이 없는 범위의 결과 줄은 지금과 같아요. `card verdict`의 tier 2 PASS와 랜딩의 결과 확인이 이 줄을 받아들여요 · verify: `cargo nextest run --locked --offline --test check_affected_trailers`, `cargo nextest run --locked --offline --test card -E 'test(card_verdict_cli::synced)'`
- AC-6 (REQ-1): 임시 저장소와 임시 HOME에서 이 변경의 빌드로 `card land-sync`를 실제로 돌려, 줄이 없는 커밋이 든 `develop`이 합쳐지고, 목록에 없는 브랜치는 거절되는 출력을 READY에 적어요 · verify: READY 노트의 명령과 출력
- AC-7 (REQ-9): `commit-trailers.md`, `trailer-check --help`, 문서 `workflow/review-and-merge.md` 4개 언어에 같은 내용이 있어요 · verify: `cargo nextest run --locked --offline --test sdd_guidance`
- AC-8 (REQ-3, REQ-8): 기존 트레일러 테스트가 기대값 수정 없이 통과해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(trailer_)'`

## Scope

- write: `src/trailers.rs`, `src/check_affected.rs`(`trailers_step`과 결과 줄의 단어 하나), `src/ops/trailer_check.rs`(도움말), `tests/card/trailer_verified_cli.rs`, `tests/card/card_verdict_cli.rs`, `tests/check_affected_trailers.rs`, `tests/sdd_guidance.rs`, `skills/moai/references/internal/commit-trailers.md`, `skills/moai/references/source-manifest.json`(글이 바뀌어 필요할 때만), `docs-site/src/content/docs/workflow/review-and-merge.md`와 `ko/`·`ja/`·`zh/`의 같은 파일, `tools/repo_scans.json`(shared file, `card line-lease`; `reads-docs-site-links`에 `sdd_guidance` 등록만), 이 SPEC의 Result
- read-only: `src/profile.rs`, `src/landcore/**`, `src/card/**`
- forbidden: `.github/**`, `CLAUDE.md`, `.moai/project.yaml`

## Plan

1. AC-1의 테스트를 먼저 만들어 지금 코드에서 실패하는 로그를 남겨요.
2. `trailers.rs`: 범위의 왼쪽 커밋에서 프로필을 읽어 목록을 얻고, 목록의 브랜치마다 git 한 번으로 "이미 들어 있는 커밋"을 구해요. 판정이 끝난 뒤 REQ-2의 여섯 가지만 `fails: false`로 바꾸고 `synced_from`을 적어요. 시작 커밋을 고르는 코드는 건드리지 않아요.
3. `check_affected.rs`: 봐준 커밋의 수를 브랜치별로 세어 결과 줄에 단어 하나로 적어요.
4. 안내 글과 문서 4개 언어를 고쳐요.
5. 임시 저장소에서 `card land-sync`를 실제로 돌려요(AC-6).

## Risks

- **로컬 브랜치는 옮기기 쉬워요.** 원격이 없는 저장소에서는 로컬 `develop`에 커밋을 넣고 합치면 트레일러 검사를 피할 수 있어요. 원격이 있으면 `origin/develop`에 이미 올라간 커밋만 봐줘서 막혀요(REQ-6). 이 검사는 실수를 잡는 용도이고, 독립 리뷰는 그대로 남아요.
- **오래된 `origin/develop`:** 로컬에서 fetch를 안 했으면 이미 머지된 커밋도 실패로 보일 수 있어요. `git fetch` 뒤 다시 돌리면 돼요. 안내 글에 적어요.
- **프로필을 커밋하지 않은 프로젝트**는 지금과 같이 실패해요. 제보에 답할 때 알려요.

## Interview

- Q1: 이번 패치에 #3277을 넣을까요? → A: 넣어서 배포까지 진행해요(사용자, 2026-12-24 리더 채팅).
- Q2: 이 SPEC의 개정 1을 승인할까요? → A: (대기)

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 이미 `sync_sources` 브랜치에 있는 커밋만 봐줘요. 열려 있음: 병합의 첫 부모 쪽 커밋만 검사하기(제보의 두 번째 제안). | 두 번째 안은 목록에 없는 브랜치를 합쳐도 검사를 피하게 돼요. 레인 커밋도 랜딩 때는 두 번째 부모로 들어와요. | REQ-1의 조건을 바꿔요. |
| D-2 | 목록은 합치기 전 커밋의 프로필에서 읽어요. 열려 있음: 작업 폴더의 프로필 읽기. | 작업 폴더의 파일은 검사받는 쪽이 바로 고칠 수 있어요. | REQ-4를 바꿔요. |
| D-3 | 원격 사본이 있으면 그것만 봐요. 열려 있음: 로컬과 원격을 모두 보기. | 아직 올리지 않은 커밋은 고칠 수 있으니 실패가 맞아요. | REQ-6을 바꿔요. |
| D-4 | 예외를 손으로 적는 명령은 만들지 않아요. 열려 있음: 이유를 적는 waiver. | 결과 줄에 브랜치와 수가 남아 근거가 되고, 손으로 적는 예외는 다른 실패까지 덮을 수 있어요. | 별도 SPEC으로 해요. |

## Result

구현 커밋은 `ea5368a7353ecb6223c817ae2b51ef9379b28272`예요.

- 바꾸기 전(소스는 그대로, 새 테스트만 추가): 11개 실행, 7개 실패, 4개 통과, 종료 코드 100(`target/c1188/red.log`).
- 바꾼 뒤(커밋 전 작업 트리): `--test card`, `check_affected_trailers`, `sdd_guidance`를 묶은 한 번의 `cargo nextest run`에서 67개 실행, 67개 통과, 종료 코드 0(`target/c1188/green.log`). AC의 `verify:` 명령을 적힌 그대로 하나씩 돌린 것은 아니에요.

- AC-1: met — `trailer_verified_cli::synced_commits_are_reported_and_do_not_fail` 통과(`green.log`).
- AC-2: met — `trailer_verified_cli::synced_rule_leaves_every_other_commit_failing` 통과(`green.log`).
- AC-3: met — `trailer_verified_cli::synced_list_is_read_from_the_left_commit_only` 통과(`green.log`).
- AC-4: met — `trailer_verified_cli::synced_tip_prefers_the_origin_copy` 통과(`green.log`).
- AC-5: met — `check_affected_trailers::a_merged_synced_branch_passes_and_the_line_names_it`, `check_affected_trailers::a_range_with_no_synced_finding_keeps_the_same_line`, `card_verdict_cli::synced_summary_line_of_a_merge_is_a_passing_receipt_for_tier_two` 통과(`green.log`).
- AC-6: met — 임시 저장소와 임시 HOME에서 `ea5368a735` 빌드로 실행했어요. 명령과 출력은 카드 노트 16093(ref `ac6-run`)과 READY 노트에 있어요. `card land-sync develop`은 `moved: true`였고 검사 줄은 `... check=0 from_sync=develop:1 result=PASS`예요(`target/c1188-ac6/proj/target/land-batch/bbeb90e82bdc-1.log`). `trailer-check <이전 팁>..integ`는 `missing_verified` 하나를 `fails: false`, `synced_from: develop`으로 보였어요. 목록에 없는 `card land-sync other`는 거절됐고 `integ`는 움직이지 않았어요(스크립트 `target/c1188-ac6/run.sh`, 출력 `target/c1188-ac6/output.log`).
- AC-7: met — `sdd_guidance::the_trailer_guidance_names_the_synced_commit_rule` 통과(`green.log`). `docs-site` `npm run build` 종료 코드 0, 내부 링크 135개 가운데 깨진 링크 0개예요(앵커는 확인하지 않았어요).
- AC-8: met — `green.log`의 `moai::card trailer_*` 테스트 32개(새 `synced_` 테스트 4개 포함)가 통과했어요. 테스트 diff는 줄 추가만 있고, 기존 기대값·허용 목록·타임아웃은 바꾸지 않았어요.

그 밖의 확인이에요.

- 가드 뮤턴트: 코드를 뺀 두 번의 실행에서 각각 4개 실행, 4개 실패, 종료 코드 100이었고 모두 되돌렸어요(`target/c1188/mutant-a.log`, `mutant-b.log`).
- `cargo clippy --all-targets -- -D warnings` 종료 코드 0(`target/c1188/clippy.log`), `cargo fmt` 검사 종료 코드 0.
- GitHub Actions 카드 검사(`moai card ci-check`): 이 커밋을 확정한 뒤에 돌려요. 결과는 READY 노트에 적어요.

남은 빈틈이에요.

1. 무거운 단계가 없는 실행이 기록해 둔 영수증을 일찍 재사용하면, 트레일러 판정을 결과에 다시 반영하지 않고 그 영수증을 돌려줘요. 기존 동작이고 바꾸지 않았어요.
2. 문서만 바뀐 범위의 영수증은 base 줄의 `from_sync` 단어를 그대로 옮겨 적어요.
3. 프로필은 저장소 최상위 폴더에서 읽어요. 하위 폴더에 있는 프로젝트는 목록을 얻지 못해 전처럼 실패해요.
4. 왼쪽 커밋의 프로필에 `work_flow.sync_sources`가 없는 저장소는 전처럼 실패해요. 사용자가 브랜치를 목록에 더해야 해요.
