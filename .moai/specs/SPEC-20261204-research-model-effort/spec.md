---
id: SPEC-20261204-research-model-effort
title: "moai-research runs on haiku with medium effort; other base agents inherit"
status: approved
revision: 2
created: 2026-12-04
approval: {by: user, at: 2026-12-04, basis: "승인 (추천)", digest: "sha256:5ef06b5d9ac47cce3fb1c94d5763cc69f77cd99631e24bfd1028fa8b4d308f59"}
---

# moai-research runs on haiku with medium effort; other base agents inherit

## Intent

기본 에이전트 moai-research가 정해진 모델과 effort로 돌게 한다: `model: haiku`, `effort: medium`. 나머지 네 기본 에이전트(plan, impl, audit, docs)는 지금처럼 부른 세션을 물려받는다. 이전 결정 #3096 S7("기본 에이전트는 모델과 effort를 적지 않는다")을 research 하나에 한해 바꾸는 것으로, 방향은 사용자가 2026-12-04 리더 창의 선택지에서 "haiku + medium (추천)"으로 골랐다. 공식 문서(code.claude.com/docs/en/sub-agents, model-config, 2026-12-04 읽음) 기준: 정의의 `effort`는 모델을 바꿨을 때 함께 적어야 적용되고, haiku 5.5는 low부터 max까지 받는다. GLM 실행에서는 `haiku`가 `glm-5.3-flash`로 바뀐다(src/session.rs:343, 기존 매핑).

## Docs

설치된 프로젝트에서 달라지는 것: moai-research 서브에이전트가 haiku에 medium effort로 돈다. 판단이 큰 조사(체인지로그 분류, 버그 후보 판단)는 그 모델로는 부족하므로, 그런 조사를 띄우는 부모 세션은 Agent 호출에 `model: "opus"`를 직접 넘겨 올린다. 나머지 기본 에이전트의 동작은 변하지 않는다. 개념 소속: 기본 에이전트 정의와 모델·effort 상속 규칙(`docs/agent-model-effort-inheritance.md`).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the installer renders the base agent definitions, the renderer shall write `model: haiku` and `effort: medium` frontmatter keys into the rendered moai-research definition only. · failure: none — the render is a pure string transform of tracked templates, so it cannot partially apply.
- REQ-2: While any other base agent definition renders, the renderer shall write neither a `model` key nor an `effort` key into it. · failure: none — the same pure render applies to every definition.
- REQ-3: When the skill's guidance describes launching `moai-research`, it shall name passing `model: "opus"` in the Agent call for research that decides something large (changelog triage, bug-candidate triage). · failure: none — guidance text is read, never executed.
- REQ-4: The inheritance document shall record that moai-research runs `model: haiku` with `effort: medium` while the other four base agents keep inheriting.
- REQ-5: The decisions log shall record the 2026-12-04 user selection that amends decision #3096 S7 for moai-research alone.

## Acceptance

- AC-1 (REQ-1, REQ-2): 렌더 정의 핀 테스트가 research 정의만 두 키를 갖고 나머지 네 정의는 둘 다 없음을 통과한다 · verify: `cargo test --offline --locked --test agent_defs_package`
- AC-2 (REQ-3): 스킬 안내문이 판단이 큰 조사의 `model: "opus"` 호출 인자를 적고 있다 · verify: `cargo test --offline --locked --test agent_delegation_text`
- AC-3 (REQ-4, REQ-5): 상속 문서와 결정 로그가 새 구성을 기록하고 있다 · manual: 레인이 편집 뒤 두 문서 사본을 읽어 새 구성 문장을 그대로 인용해 증거로 남기고, 랜딩 시 리더가 그 내용을 프라이머리 비공개 docs 세트로 옮긴 것을 diff로 확인한다(docs/는 이제 트리 밖 비공개라 cargo 테스트가 읽을 수 없음)

## Result

- AC-1: met — `rendered_agent_files_name_model_and_effort_on_research_only` 통과: research-claude 정의만 `name, description, model, effort, disallowedTools` 키 세트와 `model: haiku`·`effort: medium` 값을 갖고 나머지 네 정의는 두 키가 없음. `cargo test --offline --locked --test agent_defs_package` exit 0, 22 passed(커밋 f1e7e67414 트리).
- AC-2: met — `chains_name_the_large_research_model_raise` 통과: chains 안내문이 `model: "opus"` Agent 호출 인자와 두 트리아지 예를 적고 있음. `cargo test --offline --locked --test agent_delegation_text` exit 0, 9 passed(커밋 4e14d12dcc 트리).
- AC-3: met — 읽어 내기 증거: docs/agent-model-effort-inheritance.md 44행 "`moai-research` renders with `model: haiku` and `effort: medium`; the other four base agents"와 49행 GLM 매핑, docs/decisions-2026-11-08.md 260행 `11:19:42Z(12-04)` 행(모두 2026-12-04 읽음). 랜딩 시 리더가 이 내용을 프라이머리 비공개 docs 세트로 옮기는 것이 확인의 나머지 절반이다(리더 창에 안내됨).

## Scope

- write: `agents/research.md`
- write: `src/agent_defs.rs`
- write: `tests/agent_defs_package.rs`
- write: `tests/agent_delegation_text.rs`
- write: `skills/moai/references/chains/index.md`
- write: `docs/agent-model-effort-inheritance.md`
- write: `docs/decisions-2026-11-08.md`
- write: `.moai/specs/SPEC-20261204-research-model-effort/spec.md`
- line-lease: `skills/moai/references/source-manifest.json` (스킬 텍스트 변경이 소스 매니페스트 갱신을 요구하면 이 공유 파일을 `card line-lease`로 짧게 쓴다)
- forbidden: 나머지 네 기본 에이전트 정의 파일(`agents/plan.md`, `agents/impl.md`, `agents/audit.md`, `agents/docs.md`)과 렌더러의 다른 동작; 설치된 사용자 설정은 이 변경이 만지지 않는다(설치본 갱신은 랜딩 뒤 제품 설치 경로가 담당).

## Interview

- none: 방향(모델·effort 조합)은 이미 2026-12-04 사용자가 리더 창의 선택지에서 정했다; 이 SPEC 문서 자체의 승인 질문은 카드 경유로 사용자에게 전달된다.

## Plan

1. RED 먼저: `tests/agent_defs_package.rs`의 `rendered_agent_files_name_no_model_and_no_effort`(278행 부근)를 "research 정의만 두 키"를 단정하는 테스트로 고치고 실패를 관찰한다.
2. `agents/research.md` frontmatter에 `model: haiku`와 `effort: medium`을 넣는다.
3. `src/agent_defs.rs`(299-311 부근 렌더)가 research 정의에만 두 키를 쓰게 반영한다.
4. `skills/moai/references/chains/index.md`의 moai-research 기동 안내(32행 부근)에 판단이 큰 조사의 `model: "opus"` 호출 한 줄을 더한다. 이 파일은 10개 테스트가 읽으므로 관련 핀 테스트(`agent_delegation_text`, `base_agent_contract`, `skill_entry_order`, `sdd_guidance`, `next_flow_skill_scan`)을 함께 돌린다.
5. `docs/agent-model-effort-inheritance.md`에 새 구성을 기록하고, `docs/decisions-2026-11-08.md`에 2026-12-04 사용자 선택(#3096 S7을 research만 수정)을 한 줄 추가한다.
6. AC-2·AC-3의 문장 핀을 `tests/agent_delegation_text.rs`에 보강한다(verify 명령은 승인 후에도 sdd 규칙상 대상 유지 범위에서 조정 가능).
7. 스킬 텍스트 변경으로 소스 매니페스트 갱신이 요구되면 `card line-lease`로 `skills/moai/references/source-manifest.json`을 재생성한다.
8. 검증: AC의 verify 명령 두 대상, `cargo fmt --all`, clippy, `moai spec check SPEC-20261204-research-model-effort`, `moai trailer-check <base>..HEAD`.
9. 설치본 동기화(사용자 설정 폴더의 에이전트 사본)는 이 변경 범위가 아니며, 랜딩 뒤 리더의 스킬·에이전트 사본 갱신 절차가 같은 방식으로 담당한다.
