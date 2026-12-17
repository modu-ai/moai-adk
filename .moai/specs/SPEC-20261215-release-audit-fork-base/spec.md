---
id: SPEC-20261215-release-audit-fork-base
title: "main 이 두 번째 부모로 합쳐진 뒤에도 릴리스 감사 요약이 만들어지고 게이트가 받게"
status: approved
revision: 1
created: 2026-12-15
approval:
  by: leader
  at: 2026-12-15
  basis: "사용자가 리더 채팅에서 \"승인 (권장)\"을 골랐어요(2026-12-15 11:35 KST, 결정 로그 348, USER-DECISION 노트 15346)"
  digest: "sha256:63b9ab383879464efc388e442105bef886c65c4888af7afef162ec1df6cccd0f"
---

# main 이 두 번째 부모로 합쳐진 뒤에도 릴리스 감사 요약이 만들어지고 게이트가 받게

## Intent

릴리스 요약의 base 는 PR 의 merge base 인데, main 을 두 번째 부모로 합친 뒤에는 그 커밋이 head 의 first-parent 줄에 없어요. `release-audit-summary` 는 "first-parent line of --head does not pass through --base" 로 거절해요. v4.2650.1 PR #3246 에서 요약을 철회했어요. 실측(2026-12-15): `0096c948be..ed157135dd` 의 first-parent 커밋은 23개라, base 를 합친 커밋(`ed157135dd`)으로 옮기면 그 앞 22건의 랜딩이 요약에서 빠져요.

## Interview

- none: 카드 본문과 리더 지시로 정해져 사용자에게 따로 물은 선택이 없어요.

## Docs

none: 명령의 인자와 사용법은 그대로이고, 요약 첫 줄에 필요할 때만 `fork=<40hex>` 가 더 붙어요.

## Requirements

- REQ-1: When `--base` 가 `--head` 의 first-parent 줄에 없고 `base..head` 의 가장 오래된 first-parent 커밋의 첫 부모가 `base` 의 조상이면, the command shall 그 첫 부모에서 시작하는 사슬로 `base..head` 의 모든 first-parent 커밋을 한 줄씩 담아요. · failure: none — 사슬이 만들어지지 않으면 REQ-2.
- REQ-2: IF 그 첫 부모가 `base` 의 조상이 아니거나 사슬이 끊기면, THEN the command shall 아무것도 만들지 않고 거절해요.
- REQ-3: While 사슬의 시작점(fork)이 `base` 와 다르면, the command shall 첫 줄에 `base=` 다음으로 `fork=<40hex>` 를 적어요; 같으면 지금과 바이트까지 같은 출력을 내요.
- REQ-4: When 게이트가 `fork=` 가 있는 요약을 읽으면, the audit gate shall `fork` 가 PR merge base 의 조상이라고 GitHub compare 가 답할 때만(`behind` 또는 `identical`) 그 요약을 받아요.
- REQ-5 (REQ-4): IF compare 를 읽지 못하거나 다른 답이면, THEN the audit gate shall `missing` 으로 판정하고 그 이유를 말해요.
- REQ-6: While `fork` 가 있으면, the audit gate shall 첫 줄의 첫 부모(part 1 의 `from=`)가 `base` 가 아니라 `fork` 인지 확인하고, part 들의 `fork` 가 서로 다르면 거절해요.
- REQ-7: The audit gate shall `base == merge base` 검사와 `fork` 없는 요약의 판정을 지금 그대로 유지해요.

## Acceptance

- AC-1 (REQ-1, REQ-3): 픽스처 저장소에서 main 을 NeXT 에 두 번째 부모로 합친 뒤 요약이 만들어지고, 합치기 전 랜딩까지 빠짐없이 한 줄씩 있고 첫 줄에 `fork=` 가 있어요 · verify: `cargo test --locked --offline --test card release_audit_summary_cli::a_main_merged_back_as_second_parent_keeps_every_landing`
- AC-2 (REQ-2): 첫 부모가 base 의 조상이 아닌 입력은 거절해요 · verify: `cargo test --locked --offline --lib release_audit_summary::tests::a_chain_that_does_not_meet_the_base_is_refused`
- AC-3 (REQ-4, REQ-5, REQ-6, REQ-7): 게이트는 조상인 `fork` 요약을 받고, 조상이 아니거나 읽지 못하면 `missing`, `fork` 없는 옛 요약은 판정이 같아요 · verify: `cargo test --locked --offline --test audit_gate_cli fork`

## Scope

- write: `src/release_audit_summary.rs`
- write: `src/audit_gate.rs`
- write: `tests/card/release_audit_summary_cli.rs`
- write: `tests/audit_gate_cli.rs`
- write: `tests/gate_registry_tier.rs`

`.github/workflows/audit-gate.yml` 은 고치지 않아요: 판정은 `moai audit-gate` 바이너리 안에 있어요.

## Plan

1. 문법: `fork=` 를 `render`/`parse`/`check_chain` 에 더하고, 옛 출력이 바이트까지 같은지 테스트해요.
2. 생성: `read_entries` 가 첫 부모를 fork 로 받고 `git merge-base --is-ancestor` 로 확인해요; `start_of` 의 base 비교도 fork 로 바꿔요.
3. 게이트: 수집 단계가 요약의 서로 다른 `fork` 마다 compare 를 한 번 읽어 입력에 담고, 판정이 그것을 봐요.

## Notes

- 게이트는 PR base 커밋(main)으로 빌드돼요. 이 변경이 main 에 들어가기 전의 릴리스 PR 은 옛 게이트가 `fork=` 를 읽지 못해요. 지금 `origin/main`(198345e789 의 병합)의 merge base 는 NeXT first-parent 줄 위에 있어 v4.2651.1 은 영향이 없어요(2026-12-15 확인). main 을 다시 NeXT 에 합치기 전에 이 변경이 main 에 들어가야 해요.
- 게이트 완전성: `fork` 가 merge base 의 조상이면 fork 아래의 first-parent 커밋은 이미 main 에 있어요. 조상 검사가 느슨해지면 랜딩이 빠지므로 AC-3 이 조상이 아닌 `fork` 를 반드시 거절해요.

## Result

- 변경: `src/release_audit_summary.rs`(헤더 `fork=`, 파서·체인 검사, `chain_start` 가 첫 부모를 fork 로 받아 `base` 의 조상인지와 `base` 가 head 의 조상인지 확인, part 1 의 `from` 이 fork), `src/audit_gate.rs`(`Input::release_forks`, 요약의 fork 마다 compare `{merge_base}...{fork}` 를 한 번 읽어 `behind`/`identical` 만 받음, 아니면 `summary-fork` 로 `missing`, 세트의 모든 파트가 같은 fork 를 가져야 함), 네 테스트 파일.
- `fork` 가 `base` 와 같으면 헤더에 쓰지 않아서 옛 요약의 출력과 판정은 바이트까지 그대로예요(REQ-7).
- guard 뮤턴트 다섯 개를 하나씩 넣어 모두 해당 테스트가 깨지는 것을 확인했고 원복했어요(로그 `target/c1058/m1.log`, `m2b.log`, `m3.log`, `m4.log`, `m5.log`).
- 남은 일: 이 변경이 main 에 들어가야 main 을 NeXT 에 다시 합친 뒤의 릴리스 PR 을 게이트가 읽어요(Notes).
