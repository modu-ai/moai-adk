---
id: SPEC-20261222-worktree-remove-merged-records
title: "병합된 워크트리에 남은 기록을 옮긴 뒤 지울 수 있게 해요"
status: approved
revision: 1
created: 2026-12-22
parent: SPEC-20261222-worktree-remove-apply-recheck
approval: {by: user, at: 2026-12-24, basis: "사용자 승인 2026-12-22 23:21 KST: SPEC-20261222-worktree-remove-merged-records 기본값(D-1~D-5 모두 A), 리더 채팅 AskUserQuestion 기본값으로 승인 (Recommended). 시작 선택 2026-12-24 12:56 KST", digest: "sha256:d69b7749724959f7e04b4e6f5b9af47ce7d64b251cd415596fa757cd340a52ea"}
---

# 병합된 워크트리에 남은 기록을 옮긴 뒤 지울 수 있게 해요

## Intent

병합됐고 바뀐 것이 없는데 `ignored_files_outside_build_output` 하나로 남는 워크트리가 248개예요(2026-12-22 18:08 KST에 저장한 계획, tip `c786ac81b8`). 2026-12-22 23:00 KST 무렵 248개를 모두 읽기만 해서, 코드의 판정 순서를 따라 남게 만드는 것을 나눴어요. 셸 스크립트로 흉내 낸 분류라 명령의 답과 조금 다를 수 있어요. 한 워크트리에 종류가 여럿일 수 있어서 아래 개수의 합은 248보다 커요. 코드 줄 번호는 NeXT `c518df6d4f9d` 기준이에요.

| 남게 만드는 것 | 워크트리 | 확인한 내용 |
| --- | --- | --- |
| `target/` 바로 아래의 낱개 파일 | 87 | 일반 파일 758개, 약 7.9MB. `log` 357, `txt` 185, `md` 119, 나머지는 json·sh·out·rs 등. 링크는 없어요. `evidence_kind`(`src/worktree_gc.rs:1401`)는 폴더만 받아요 |
| `findings.json` 없는 `target/audit-<이름>/` | 65 | 뮤턴트·clippy·nextest 로그, 메모, 재현용 폴더. `audit-`로 시작하면 레인 메모로도 보지 않아요 |
| 체크 결과 폴더의 처음 보는 항목 | 53 | `actions-artifacts/`(99곳, 파일 988개), `os-artifacts/`(17곳), `merged-NN.log`(25), 이름에 `-`가 든 단계 로그, `target/` 하위 폴더(3). `check affected`와 `card ci-check`가 만드는 것이에요(`src/card/ci_check.rs:81`, `src/card/ci_check_os.rs:46`, `src/check_affected/merged.rs:326`) |
| `.git`이 든 `target/` 폴더 | 30 | 커밋이 있는 저장소가 섞여 있어요 |
| `docs-site/node_modules/` | 28 | 링크가 있는 설치 폴더. 추적되는 잠금 파일은 `docs-site/package-lock.json` |
| primary와 내용이 다른 `docs/*` 사본 | 13 | 모두 primary보다 오래됐고, 사본에만 있는 줄이 있는 것도 있어요(`docs/later.md` 66줄) |
| NeXT에 없는 head를 가리키는 `submit-`·`check-affected-` | 13 | 게이트 로그뿐이고 링크·하위 폴더는 없어요 |
| 링크가 든 메모·audit 폴더 | 11 | 워크트리 안팎을 가리키는 링크 |
| `result=` 뒤에 `reused_of=`가 있는 체크 결과 | 4 | 결과 재사용의 정상 형식이에요. 체크 결과 판정은 받지만(`src/card/ready_receipt.rs:136`) 정리의 판정은 `result=`가 마지막이어야 해요(`src/worktree_gc.rs:1311`) |
| `.playwright-mcp/`, `.moai-cli/manifests/`, `.moai/receipts/` 등 | 6 | 화면 확인 결과와 옛 기록 |
| 폴더 항목 2만 개 초과 | 1 | `c819-test-binary-merge`의 `target/c819`(21,178개). `IGNORED_FILE_LIMIT` |

리더가 "레인 메모만"이라고 본 33개는 29개가 `target/` 아래 낱개 파일, 8개가 `.git`이 든 폴더, 2개가 체크 결과의 새 항목, 1개가 병합 안 된 head의 submit 폴더, 1개가 링크예요(겹침 있음).

## Docs

`moai worktree-remove-plan`이 병합된 워크트리에서 `target/` 아래 낱개 파일, `findings.json` 없는 `audit-` 폴더, 체크 결과의 새 모양을 옮길 기록(`evidence_moves`)으로 보여 줘요. `moai worktree-remove-apply`는 그것들을 `~/.moai/reports/<project>/worktree-evidence/<워크트리 이름>/`으로 옮긴 뒤 워크트리를 지워요. 아래 D-1~D-3의 선택에 따라 범위가 달라져요.

## Non-goals

- 커밋 안 한 변경, 추적 안 된 파일, 합쳐지지 않은 것, 예약, 잠금, 열린 파일, 프로세스, 최근 변경, 현재 디렉터리를 보는 규칙은 바꾸지 않아요.
- 기록은 지우지 않아요. `--force`와 `git branch -D`는 쓰지 않아요.
- `.git`이 든 폴더, 링크가 든 폴더, 특수 파일, 항목 2만 개를 넘는 폴더는 계속 남겨요. 그 저장소의 커밋이 다른 곳에 있는지, 링크가 무엇을 위한 것인지 이 명령은 알 수 없어요.
- `docs-site/node_modules/`(D-4)와 `target/` 밖의 다른 파일(D-5)은 이 SPEC에서 다루지 않아요.
- `worktree-gc-plan`의 trim 전용 설계, `.claude/worktrees/` 밖의 워크트리, 병합을 조상 관계로만 보는 것은 그대로예요.
- 실제 삭제는 이 SPEC이 하지 않아요. 랜딩 뒤 리더가 목록을 보여 주고 따로 확인받아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line.
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason".
-->
Every requirement is for the removal preview of an ancestor-merged worktree and its apply only.

- REQ-1: When a `check-affected-<12hex>` folder holds `actions-artifacts/` or `os-artifacts/` folders of plain files and folders, `merged-NN.log` files or step logs whose label holds `-`, the plan shall recognize the folder as `check_affected` evidence to be moved.
- REQ-2: When a receipt summary carries exactly one `result=` word with `reused_of=` or `reuse_wait=` words after it, the plan shall read it as the summary of the head it names.
- REQ-3 (REQ-1, REQ-2): IF such a folder holds a link, a special file, a `.git` entry or an entry that no form names, THEN the plan shall keep the worktree out of `remove`.
- REQ-4: The plan shall never count a receipt folder as disposable when it is recognized only through a form of REQ-1 or REQ-2.
- REQ-5: Where D-1 is answered A, when `target/` holds a regular file directly in it that is not a cargo file, the plan shall list it as a `lane_notes` evidence move.
- REQ-6: Where D-1 is answered A, when an evidence entry is a single file, the apply shall move it with the rules of a folder entry (private destination folders, no replaced name, the source removed only after the destination holds its bytes). · failure: none — a refusal of the move keeps the worktree, as for a folder entry
- REQ-7 (REQ-5): IF an entry directly in `target/` is a link or a special file, or `target` itself is not a real folder, THEN the plan shall keep the worktree out of `remove`.
- REQ-8: Where D-2 is answered A, when an `audit-<name>` folder has no `findings.json` and holds only plain files and folders, the plan shall list it as a `lane_notes` evidence move.
- REQ-9 (REQ-8): IF the folder has a `findings.json` that does not read as the review schema, or holds a link, a special file or a `.git` entry, THEN the plan shall keep the worktree out of `remove`.
- REQ-10: Where D-3 is answered B, when a `submit-<12hex>` folder or a summary-less `check-affected-<12hex>` folder names a head that is not on the integration line and holds only the files of a receipt form, the plan shall list it as a `lane_notes` evidence move.
- REQ-11 (REQ-10): IF that folder holds any other entry, THEN the plan shall keep the worktree out of `remove`.
- REQ-12: While a worktree has a live reservation, a lock, a process or a held-open file in it, is the current directory, has a tracked change or an untracked file, or is not an ancestor of the integration tip, the removal preview and its apply shall keep it whatever its records are.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4): a receipt folder of each new form is moved (not deleted) and its worktree removed, and one link, `.git` entry or unnamed file in it keeps the worktree · verify: `cargo nextest run --locked --offline --test worktree_gc_moai_evidence receipt_forms`
- AC-2 (REQ-5, REQ-6, REQ-7): loose files in `target/` are moved and the worktree removed, a taken destination name refuses the entry, and a link or a linked `target` keeps the worktree · verify: `cargo nextest run --locked --offline --test worktree_gc_moai_evidence loose_files`
- AC-3 (REQ-8, REQ-9): an `audit-` folder without `findings.json` is moved, and one with another schema, a link or a `.git` entry keeps the worktree · verify: `cargo nextest run --locked --offline --test worktree_gc_moai_evidence audit_notes`
- AC-4 (REQ-10, REQ-11): with D-3 = B a gate-log folder of a head off the integration line is moved and one with an extra file keeps the worktree; with D-3 = A both stay `skip` · verify: `cargo nextest run --locked --offline --test worktree_gc_moai_evidence unmerged_records`
- AC-5 (REQ-12): the existing worktree modules pass, and every existing keep case stays `skip` · verify: `cargo nextest run --locked --offline --test worktree_gc --test worktree_gc_apply --test worktree_remove_confirm --test worktree_gc_moai_evidence --test worktree_gc_hygiene --test worktree_gc_slots --test worktree_gc_claude_place --test worktree_gc_install_dir`
- AC-6 (REQ-6, REQ-7, REQ-12): the dangerous path runs for real in a temporary repository and HOME with the machine's process table: a loose-file worktree is removed with its records at the destination, and worktrees with a held-open file, a reservation, the current directory and a link are kept; the READY note names the run and its log folder · manual: the auditor reads the READY note and the log folder.
- AC-7 (REQ-1, REQ-2, REQ-5, REQ-8): after the landing the leader reads `worktree-remove-plan` over this repository on the installed build and records the `remove` count before and after, with the tip · manual: the leader reads the two plan answers.

## Scope

- write: `src/worktree_gc.rs`
- write: `tests/worktree_remove_confirm.rs`, `tests/worktree_gc_moai_evidence.rs`
- write: `.moai/specs/SPEC-20261222-worktree-remove-merged-records/spec.md`
- read-only: `src/card/ready_receipt.rs`, `src/ops/worktree_remove_apply.rs`
- forbidden: `CLAUDE.md`, `skills/**`, the guard reasons of `decide`, the removal command (`git worktree remove` without `--force`)

## Plan

1. Start after SPEC-20261222-worktree-remove-apply-recheck has landed: both change the same functions.
2. Write the failing tests of AC-1 to AC-4.
3. Widen the recognition in `evidence_kind`, add the move of a single file, and keep the branch that drops receipts beside disposable files on today's forms only.
4. Run the AC, the dangerous path, the card check and `moai spec check`.

## Risks

- Loose files and notes may hold tokens or personal paths. They move to the user's own reports folder with group and other bits removed; they are not copied anywhere else.
- The reports folder grows. The entries of the three record kinds in the 248 worktrees take about 130 MB (an upper figure that counts whole folders).
- The counts are a script's estimate of what the rules would free; AC-7 gives the real number.

## Interview

- Q1: 기록을 옮기는 범위는 어디까지인가 → A: 기본값이에요(D-1과 D-2는 옮긴 뒤 제거, D-3부터 D-5는 남김). 사용자 승인 2026-12-22 23:21 KST.
- Q2: 언제 시작하는가 → A: 지금 바로 시작해요. 사용자 선택 2026-12-24, 결정 기록 12:56(12-24) 행.

## Decisions

D-1 to D-5 are the user's picks. A blank answer takes the default.

| Id | Decision | Options and default | Basis |
| --- | --- | --- | --- |
| D-1 | `target/` 바로 아래의 낱개 파일(87개 워크트리) | **A 보고 폴더로 옮긴 뒤 제거(기본값)** / B 남김 | 모두 일반 파일이고 지우지 않아요. 2026-12-21에 승인한 "레인 메모 폴더는 옮긴 뒤 제거"와 같은 성격이에요 |
| D-2 | `findings.json` 없는 `audit-<이름>` 폴더(65개) | **A 옮긴 뒤 제거(기본값)** / B 남김 | 내용은 검토 때의 로그와 재현 폴더예요. `findings.json`이 있고 모양이 다른 것은 어느 쪽이든 남겨요 |
| D-3 | NeXT에 없는 head를 가리키는 `submit-`·`check-affected-` 폴더(13개) | **A 남김(기본값)** / B 옮긴 뒤 제거 | 왜 그 head가 랜딩되지 않았는지는 확인하지 않았어요. 지금 규칙은 남기는 쪽이고 테스트가 있어요 |
| D-4 | `docs-site/node_modules/`(28개) | **A 남김(기본값)** / B 설치 증명 뒤 삭제를 별도 SPEC으로 | 지금 설치 증명은 맨 위 `node_modules`만 봐요(SPEC-20261214). 하위 폴더로 넓히는 것은 삭제 범위 확대예요 |
| D-5 | `target/` 밖의 다른 파일: `docs/*` 사본 13, `.playwright-mcp` 3, 그 밖 3 | **A 남김(기본값)** / B 옮기는 규칙을 별도 SPEC으로 | 사본에만 있는 줄이 왜 있는지 확인하지 않았어요 |
| D-6 | 새로 인정하는 체크 결과 모양은 옮기기만 해요 (설계 결정) | 버려도 되는 파일만 함께 있을 때 지금 체크 결과를 지우는 규칙(SPEC-20261211 D-2)은 오늘의 모양에만 그대로 둬요 | 기록은 지우지 않고 옮긴다는 조건이에요 |

기본값이면 248개 가운데 약 156개가 풀리는 것으로 추정해요. D-3까지 B면 약 165개, D-3·D-4·D-5를 모두 B로 하면 약 205개예요. 나머지 약 43개는 `.git`, 링크, 항목 수 초과, `target/` 하위 폴더 때문에 계속 남아요.

## Result

검증한 커밋은 `54bd94ab105d661cdf73ad305fe3b30e993bb46e`(base NeXT `57f70accf729edebd7bee9c744c2b3afdf2d23ad`), 2026-12-25 KST, macOS 로컬이에요. 이 Result를 넣는 커밋은 이 문서만 바꿔요. 로그는 워크트리의 `target/c1189/`에 있어요.

SPEC보다 더한 동작(둘 다 워크트리를 남기는 쪽이에요):

- git이 추적하는 `target/` 파일은 옮기지 않아요. 옮기면 워크트리가 변경 상태가 돼요.
- `target/` 바로 아래의 이름이 `.git`인 파일·폴더는 기록으로 보지 않아요.

- AC-1: met. verify exit 0, 3/3 통과(`final/ac1.log`).
- AC-2: met. verify exit 0, 5/5 통과(`final/ac2.log`).
- AC-3: met. verify exit 0, 2/2 통과(`final/ac3.log`).
- AC-4: met. verify exit 0, 1/1 통과(`final/ac4.log`). D-3 = A라 새 코드는 없어요.
- AC-5: met. verify exit 0, 142/142 통과(`final/ac5.log`).
- AC-6: met. `the_dangerous_path_of_loose_records_runs_for_real` exit 0, 1/1 통과(임시 저장소와 임시 HOME, 기기의 프로세스 표). 낱개 파일이 있는 워크트리는 기록을 목적지에 옮긴 뒤 지워지고, 열린 파일·예약·현재 폴더·링크가 있는 워크트리는 남아요. 로그는 `final/ac6.log`예요.
- AC-7: not_run. 랜딩 뒤에 리더가 설치본으로 재요. 참고치(판정 아님): 이 커밋에서 다시 빌드한 바이너리의 읽기 전용 `worktree-remove-plan`(`--budget-ms 1200000`, 2026-12-25 14:46~15:09 KST, tip `57f70accf729`, 시작 때 `git worktree list` 882곳)은 후보 745곳 중 `remove` 122, `skip` 623이에요. 745곳 중 중첩 워크트리 140곳은 plan이 검사하지 않아요. 삭제 명령은 실행하지 않았고, 재는 동안 리더가 워크트리를 정리하고 있었어요.
- lib 단위 테스트(`--lib worktree_gc`): exit 0, 38/38 통과(`final/lib.log`).
- 뮤턴트: 스위치 없는 대조 실행 11/11 통과, 스위치 11번 모두 exit 100(대상 테스트의 단언 실패). 로그는 `mutants/`에 있어요.
- `check affected --card`: 이 Result를 커밋한 head에서 `moai card ci-check`로 돌리고 결과는 READY에 적어요.
