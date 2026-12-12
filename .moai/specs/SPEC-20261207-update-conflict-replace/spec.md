---
id: SPEC-20261207-update-conflict-replace
title: "moai update 의 agents 층과 rules 층 conflict 도 백업 뒤 교체하는 확인 토큰을 내요"
status: approved
revision: 1
created: 2026-12-07
branch: card/update-conflict-replace-20261207
approval:
  by: user
  at: 2026-12-07
  basis: "사용자가 리더 세션의 질문 도구에서 직접 고른 답(카드 노트 13466, 결정 로그 58): '승인 (Recommended)', D-1~D-4 와 사용자가 고친 파일도 백업 뒤 교체된다는 주의를 함께 보고 골랐어요; 리더가 head ca2094af0d 에서 moai spec show 로 approval_digest 를 읽었고 저도 같은 값을 다시 읽었어요"
  digest: "sha256:0eed0e6c0d325a2c622cd85f630c9d490741525ebece09aab90d0645027b14a6"
---

# moai update 의 agents 층과 rules 층 conflict 도 백업 뒤 교체하는 확인 토큰을 내요

## Intent

`moai update` 미리보기는 스킬 파일의 conflict 에는 `plan.hosts[].conflict_replace.confirm_token` 을 내고, `--confirm --confirm-conflict-replace <토큰>` 이 그 파일을 백업한 뒤 패키지 바이트로 바꿔요(`SPEC-20261125-update-conflict-baseline` REQ-10~13). 그런데 같은 미리보기의 agents 층(`~/.claude/agents/moai/*.md`, `result.agents.hosts[].files[]`)과 rules 층(`~/.claude/rules/moai.md`, `rules/moai-flow.md`, `result.routing.hosts[].section`·`.flow`)은 conflict 라고 말만 하고 토큰이 없어요. 사용자는 2026-12-04 에 설치된 예전 `moai-impl.md` 를 "새 버전으로 교체" 하기로 골랐지만 정식 경로가 없어서 손으로 덮을 수밖에 없었어요.

조사로 읽은 사실(2026-12-07, 코드 읽기):

- 판정 `apply::decide(baseline, current, desired)`(`src/apply.rs:49-57`)는 `current == baseline` 일 때만 덮어써요. 예전 moai 가 쓴 사본은 영수증이 없어서 baseline 이 `None` 이고, 디스크 바이트가 렌더와 다르면 conflict 예요(`src/agent_install.rs:347-362`, `src/home_routing/rules.rs:213-220`).
- agents 의 적용(`apply_with_choices`, `src/agent_install.rs:571-707`)은 `create`/`update` 만 쓰고, 중첩 경로의 conflict 는 쓰지도 남기지도 않아요. 평평한 파일(`kept_edited`, `kept_foreign`)의 conflict 만 터미널 질문을 받아요(`src/agent_install.rs:150`, `src/update.rs:2915-2939`).
- rules 의 적용(`apply_folder`, `src/home_routing/rules.rs:860-895`)은 `create`/`merge` 만 쓰고 conflict 는 조용히 넘어가요(`tests/home_routing_cli.rs:140-142`).
- 화면 쪽은 이미 준비돼 있어요. `conflict_next_text`(`src/update_tux.rs:1086-1098`)는 호스트에 `conflict_replace.apply_flag` 가 있으면 그 명령을 보이고 없으면 `diff` 안내를 보여요. agents 줄(`:1191`)과 rules 줄(`:1320`)이 이미 그 함수를 불러요.
- 스킬 토큰의 검사(`src/update.rs:3486-3498`)는 스킬 계획의 토큰과만 문자열로 비교하고, 토큰 목록은 스킬 적용에만 가요(`src/update.rs:2883-2892`). 다른 층은 토큰을 받지 못해요.
- 백업 도우미 중 `home_root::backup_root`(`src/home_root.rs:40-52`)와 `create_backup_dir`, `refuse_backup_roots` 는 다른 층도 쓸 수 있고, rules 의 옛 flow 규칙 삭제가 이미 그걸 써요(`src/home_routing/rules.rs:409-455`).

## Docs

- 읽은 자료: `src/update.rs`(미리보기와 적용), `src/agent_install.rs`, `src/home_routing.rs`, `src/home_routing/rules.rs`, `src/update_tux.rs`, `src/home_root.rs`, `tests/update_conflict_baseline_cli.rs`, `tests/update_screen_words_cli.rs`, `tests/agents_flat_ownership.rs`, `tests/home_routing_cli.rs`, `.moai/specs/SPEC-20261125-update-conflict-baseline/spec.md`. 읽은 시각은 2026-12-07 저녁, 트리는 통합 브랜치 끝 `dc57273ebc` 예요.
- 미리보기 JSON 의 새 필드 이름은 스킬과 같은 `conflict_replace`(`files`, `backup_root`, `backup_layout`, `confirm_token`, `apply_flag`)예요. 필드는 conflict 가 없으면 직렬화에서 빠져서 다른 계획의 바이트와 `plan_digest` 가 그대로예요.
- 토큰 꼴은 `conflict-replace:<층>:<호스트>:<16자리 16진수>` 예요(`<층>` 은 `agents` 또는 `routing`). 16자리는 `<층>\n<호스트>\n` 다음에 파일마다 `<경로>\t<현재 sha256>\t<새 sha256>\n` 을 이어 붙인 것의 sha256 앞부분이에요. 스킬 토큰(`conflict-replace:<호스트>:…`)은 바뀌지 않아요.

## Interview

- Q1: 예전 moai 가 쓴 agents 사본을 어떻게 풀지 → A: (사용자 선택, 2026-12-04, 카드 본문에 기록) "새 버전으로 교체". 사본이 예전 moai 것임을 증명할 길이 없으므로(영수증이 없어요) 입양(adopt)이 아니라 백업 뒤 교체예요.
- Q2: 이 SPEC 의 승인은? → A: (대기) 리더가 digest 를 읽어 사용자에게 받아요. 승인 줄은 그 뒤에만 들어가요.

## Non-goals

- 평평한 agents 파일(`kept_edited`, `kept_foreign`)의 conflict: 터미널 질문 그대로예요.
- hooks 층의 conflict(`result.hooks.hosts[].conflicts`).
- `agents-apply` 와 `agents-local-merge picks` 가 다루는 프로젝트 파일(`AGENTS.md`, `CLAUDE.md`의 관리 구역).
- 교체한 파일을 되돌리는 통합: 스킬과 같이 백업 사본을 되돌려 놓는 것이 길이고, 화면이 그 폴더를 말해요.
- 링크이거나 층 폴더 밖으로 풀리는 파일을 교체하는 일.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When an update plans files of the agents layer that are in conflict and sit under the package's own agent folder, the agents host plan shall carry a conflict replacement offer that names each of those files, the backup folder and the flag that confirms it. · failure: none — without such a file there is no offer and the plan bytes are unchanged.
- REQ-2: When an update plans the rules layer file `rules/moai.md` or `rules/moai-flow.md` of a routing host in conflict, the routing host plan shall carry a conflict replacement offer that names that file, the backup folder and the flag that confirms it. · failure: none — without such a file there is no offer and the plan bytes are unchanged.
- REQ-3: When an update is confirmed with the token of an agents-layer or rules-layer offer, the update shall copy each conflicting file of that host into the backup folder and then write the package or rendered bytes over it. · failure: none — a copy that fails or a file that changed after the plan is REQ-4.
- REQ-4 (REQ-3): IF a copy fails, a file differs from the plan, or the backup folder cannot be made, THEN the update shall write none of that host's conflicting files and name the step and the reason.
- REQ-5: When an update is confirmed without the token of an offer, the update shall leave every file of that offer as it is. · failure: none — today's behavior stays.
- REQ-6: When a confirmed update is given a conflict replacement token that matches no offer of the fresh plan in any layer, the update shall refuse before it writes anything. · failure: none — nothing is written and the refusal names the token.
- REQ-7: When the human preview shows a conflict of the agents or rules layer that has an offer, the preview shall show the command that replaces it after a backup. · failure: none — without an offer the screen keeps its `diff` guidance.
- REQ-8: When the HOME's `.moai` folder cannot take a backup (a link, or a verdict of go, mixed, interrupted or refuse), the plan shall carry no offer for these layers and name the undone step in `backup_blocked`. · failure: none — no file is written without a backup.
- REQ-9: The conflict replacement offer shall leave out a file that is a link or whose real path is outside the layer's own folder. · failure: none — such a file stays as it is and the preview names it as before.
- REQ-10: The token of an agents-layer or rules-layer offer shall bind the layer, the host and, for each file, its path and its current and new sha256.
- REQ-11: The skill conflict tokens and the plan of an update with no agents-layer or rules-layer conflict shall stay byte for byte as they are.
- REQ-12: The plan digest of the whole update shall cover the new offers, so a changed offer needs a new confirmation. · failure: none — a stale digest is refused as today.

## Acceptance

- AC-1 (REQ-1, REQ-9, REQ-11): 임시 HOME 에 영수증 없이 설치된 예전 `<HOME>/.claude/agents/moai/moai-impl.md`(렌더와 다른 바이트)가 있으면 `moai update --json` 미리보기의 `agents.hosts[]` 가 그 파일을 이름 부른 `conflict_replace` 와 토큰·플래그를 내고, 링크인 파일과 평평한 파일은 이름에 없고, conflict 가 없는 HOME 의 계획은 바이트까지 같아요 · verify: `cargo nextest run --locked --offline --test update_conflict_replace_cli ac1_`
- AC-2 (REQ-2): 임시 HOME 의 `<HOME>/.claude/rules/moai.md` 가 렌더와 다르고 영수증이 그 바이트를 모르면 `routing.hosts[]` 가 그 파일을 이름 부른 `conflict_replace` 를 내요 · verify: `cargo nextest run --locked --offline --test update_conflict_replace_cli ac2_`
- AC-3 (REQ-3, REQ-5, REQ-10): 확정에 토큰을 주면 백업 폴더에 원래 바이트가 복사되고 두 층의 파일이 패키지·렌더 바이트가 돼요. 토큰 없이 확정하면 두 층의 파일이 바이트까지 그대로예요. 토큰은 층과 호스트와 파일의 sha256 에 묶여서, 파일이 계획 뒤 바뀌면 다른 토큰이 돼요 · verify: `cargo nextest run --locked --offline --test update_conflict_replace_cli ac3_`
- AC-4 (REQ-4, REQ-6, REQ-8): 어느 계획에도 없는 토큰은 아무것도 쓰기 전에 거절하고, 백업을 만들 수 없는 HOME(링크인 `.moai`)에서는 제안이 없고 `backup_blocked` 에 단계가 있으며, 계획 뒤 바뀐 파일은 쓰지 않고 단계와 이유를 말해요 · verify: `cargo nextest run --locked --offline --test update_conflict_replace_cli ac4_`
- AC-5 (REQ-7): 제안이 있는 conflict 줄은 화면에 교체 명령(`--confirm-conflict-replace <토큰>`)을 보이고, 제안이 없는 줄은 `diff` 안내를 그대로 보여요 · verify: `cargo nextest run --locked --offline --test update_screen_words_cli`
- AC-6 (REQ-11, REQ-12): 기존 스킬 conflict 와 호스트 계획의 테스트가 그대로 통과하고, 층의 제안이 바뀌면 전체 `plan_digest` 가 바뀌어 옛 확정이 거절돼요 · verify: `cargo nextest run --locked --offline --test update_conflict_baseline_cli`

## Scope

- write: `.moai/specs/SPEC-20261207-update-conflict-replace/spec.md`
- write: `src/update.rs`, `src/update_tux.rs`, `src/agent_install.rs`, `src/home_routing.rs`, `src/home_routing/rules.rs`
- write: `tests/update_conflict_replace_cli.rs`, `tests/update_screen_words_cli.rs`
- read-only: `src/apply.rs`, `src/home_root.rs`, `src/main.rs`, `src/help.rs`, `tests/update_conflict_baseline_cli.rs`, `tests/agents_flat_ownership.rs`, `tests/home_routing_cli.rs`
- forbidden: `src/hook`, `CLAUDE.md`, `.moai/project.yaml`

## Plan

1. SPEC 를 먼저 커밋하고 카드에 연결해요(`card spec`). `moai spec show` 의 `approval_digest` 를 리더에게 알리면 리더가 사용자에게 승인을 받고, 이 레인이 승인 줄을 옮겨 적어요(스스로 승인하지 않아요).
2. 테스트를 먼저 써요(RED): 임시 HOME 픽스처(영수증 없는 중첩 `agents/moai/moai-impl.md` 와 렌더와 다른 `rules/moai.md`)로 `tests/update_conflict_replace_cli.rs` 에 AC-1~AC-4 를 쓰고 지금 코드에서 실패하는 것을 봐요.
3. `agent_install::HostPlan` 과 `home_routing` 의 호스트 계획에 선택 필드 `conflict_replace` 를 더하고(없으면 직렬화에서 빠져요) 토큰을 `update.rs` 의 스킬 토큰 함수 옆에서 만들어요.
4. `update.rs` 의 확정 길에서 모든 층의 토큰을 쓰기 전에 한 번에 검사하고(REQ-6), 층마다 `rules.rs` 의 옛 flow 규칙 삭제가 쓰는 백업 도우미로 백업한 뒤 쓰는 단계를 더해요.
5. 화면 쪽은 `conflict_next_text` 가 이미 읽으므로 테스트(`update_screen_words_cli`)의 "플래그 없음" 기대를 제안이 있는 줄과 없는 줄로 나눠 고쳐요.
6. 이름 붙인 모듈만 heavy 슬롯에서 돌리고, 카드 체크는 리더가 알려 주는 차례에 한 번만 돌려요. tier 2 라서 READY 에 `guard-mutant:` 줄을 실어요: 링크 제외, 토큰 검사, 백업 실패 중단.

## Risks

- HOME 의 파일을 덮어써요(tier 2). 토큰 없이는 쓰지 않고, 백업이 있어야만 쓰고, 계획 뒤 바뀐 파일은 쓰지 않고, 링크와 층 밖으로 풀리는 파일은 제안에서 빠져요.
- agents 의 중첩 conflict 는 "예전 moai 사본" 인지 "사용자가 고친 파일" 인지 영수증 없이는 가려낼 수 없어요. 그래서 이 SPEC 은 사용자 확인(토큰)과 백업만 더하고 입양하지 않아요. 사용자가 고친 파일도 토큰을 주면 백업된 뒤 교체돼요.
- rules 의 링크된 프로필 호스트는 기본 호스트 줄에 합쳐져서 보여요(`src/update_tux.rs:1287`). 링크는 REQ-9 로 제안에서 빠지므로 그 줄은 지금처럼 `diff` 안내를 보여요.
- 확정 길이 층마다 따로 돌아서(스킬, agents, rules, hooks 순) 한 층의 쓰기가 실패해도 앞 층은 이미 써졌어요. 토큰 검사는 쓰기 전에 모두 하지만 쓰기 자체는 지금 구조 그대로예요.
- 되돌리기는 이 SPEC 에서 만들지 않아요(Non-goals). 백업 폴더가 길이에요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 예전 moai 사본을 입양하지 않고 사용자 확인 토큰과 백업 뒤 교체로 풀어요 | 사용자 선택(2026-12-04): "새 버전으로 교체". 영수증이 없어서 입양할 근거가 없어요 | 제안 필드를 지워요 |
| D-2 | 토큰은 `conflict-replace:<층>:<호스트>:<해시>` 이고 스킬 토큰은 그대로예요 | 기존 스킬 토큰과 `plan_digest` 의 바이트를 지키기 위해서(구현 레인의 판단, 승인으로 확인) | 필드와 토큰 함수를 지워요 |
| D-3 | 평평한 agents 파일과 hooks 의 conflict 는 이 SPEC 밖이에요 | 평평한 파일은 이미 터미널 질문이 있고 hooks 는 파일 판정이 아니에요(구현 레인의 판단, 승인으로 확인) | 해당 없음 |
| D-4 | 링크이거나 층 밖으로 풀리는 파일은 제안에서 빼요 | 덮어쓰기가 링크를 따라가 다른 파일을 바꾸지 않게 하는 안전 규칙(구현 레인의 판단, 승인으로 확인) | 해당 없음 |
