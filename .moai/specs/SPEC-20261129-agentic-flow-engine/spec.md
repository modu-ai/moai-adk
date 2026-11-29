---
id: SPEC-20261129-agentic-flow-engine
title: "Agentic Git Flow 1단계: 범위 L, 배치 C′, 증거 방식과 마일스톤"
status: approved
revision: 1
created: 2026-11-29
approval:
  by: user
  at: 2026-11-29
  basis: "사용자가 리더 대화의 질문 도구에서 직접 고른 답(리더의 카드 노트 11398): \"승인 (추천)\" — \"이 digest의 글대로 방향을 확정해요. 코드는 없고, 2단계부터는 카드를 하나씩 열며 tier 2는 SPEC마다 따로 여쭤봐요.\", 대상 SPEC-20261129-agentic-flow-engine, head ea07010712 의 approval_digest. 레인 agent-enos 가 리더 요청으로 노트를 옮겨 적었고 사용자의 답을 직접 보지는 않았어요"
  digest: "sha256:ea766e94b9af3db96cf3284c60404af010c1f677deb979dba2d3ea56c35398e3"
---

# Agentic Git Flow 1단계: 범위 L, 배치 C′, 증거 방식과 마일스톤

## Intent

여러 에이전트가 한 저장소에 안전하게 랜딩하는 로컬 엔진(Agentic Git Flow)의 범위와 배치, 증거 방식, 마일스톤 순서를 코드를 쓰기 전에 정해요. 이 SPEC 은 문서만 바꾸고, 2단계 이후의 코드는 각 단계의 SPEC 이나 카드에서 다뤄요.

## Requirements

- REQ-1: The decisions log shall record both user picks of 2026-11-29 (the Agentic Git Flow direction and the documentation criteria) with time, scope, affected cards and the note that recorded each pick.
- REQ-2: This SPEC shall record scope L, placement C′ and a comparison of the landing-commit trailer with a ledger outbox against a proof ref, with one recommendation and what would change it.
- REQ-3: This SPEC shall list milestones 2 to 9 with a tier each, marking milestones 3, 4, 7 and the rename as tier 2 that need their own user-approved SPEC.
- REQ-4: This SPEC shall name the choices that are still not picked, each with a default and where it is decided.

## Acceptance

- AC-1 (REQ-1): the decisions log holds one row per pick, each naming its note · verify: `grep -c -E '노트 1138[58]' docs/decisions-2026-11-08.md`
- AC-2 (REQ-2): scope L, placement C′, the two evidence methods, the recommendation and what changes it are in Decisions · verify: `grep -n -E '^- D-[1-5]:' .moai/specs/SPEC-20261129-agentic-flow-engine/spec.md`
- AC-3 (REQ-3): milestones 2 to 9 and the rename appear with their tiers, 3, 4, 7 and the rename as tier 2 with their own approval · verify: `grep -n -E '^\| (2|3|4|5|6|7|8|9|이름 변경) \|' .moai/specs/SPEC-20261129-agentic-flow-engine/spec.md`
- AC-4 (REQ-4): the unpicked choices are listed with defaults · verify: `grep -n -E '^- D-8:' .moai/specs/SPEC-20261129-agentic-flow-engine/spec.md`

## Scope

- write: `docs/decisions-2026-11-08.md`, `.moai/specs/SPEC-20261129-agentic-flow-engine/spec.md`
- read-only: 코드와 테스트는 바꾸지 않아요.

## Plan

1. 결정 로그에 두 줄을 더해요.
2. 이 SPEC 을 승인 블록 없이 커밋해요.
3. 사용자 승인을 받아 승인 블록을 옮겨 적어요. 승인 전에는 2단계 이후의 코드를 열지 않아요.

## Interview

- Q1: git-ai 분석에서 나온 "에이전트용 git" 설계(범위, 배치, 흐름 이름, 마일스톤 순서)를 어떻게 진행하나요? → A: "진행, 0·1단계 카드부터 (추천)". 0단계(측정, 읽기 전용)와 1단계(결정과 SPEC)를 먼저 하고, 2단계 이후는 앞 단계 결과를 본 뒤 열어요. 2단계 이후의 tier 2 는 SPEC 마다 따로 승인을 받아요.
- Q2: README 와 온라인 문서의 Agentic Git Flow 안내는 어디에 담나요? → A: 문서 카드의 기준으로 더해요. 고른 답의 원문은 결정 로그에 있어요.

## Non-goals

- 서버 범위(S: 여러 머신의 에이전트가 API 로 랜딩)와 플릿 범위(F: DB, 오브젝트 스토리지, 다중 노드, sparse 워크스페이스).
- 새 git 라이브러리 의존성(`gix`, `git2`, `jj-lib`).
- 2단계 이후의 코드, 이름 변경, 브랜치 정리의 실행.
- 자동 revert, 리뷰 승인의 이월.

## Risks

- 트랜잭션의 크래시 원자성(commit 단계 도중의 크래시, 전원 손실), reftable 백엔드, Windows 와 Linux 동작은 확인하지 않았어요. 보고서의 스파이크는 git 2.54.0 의 prepare 단계 동작만 확인했어요.
- 자동 조인은 아무도 테스트하지 않은 병합 트리를 만들어요. 체크는 조인 뒤에 다시 돌려요(D-5).
- PASS 에서 랜딩까지의 중앙값은 다른 구간보다 짧아서(보고서 §11.3, 12시간 창, 표본이 작아요) 이 엔진의 가치는 속도보다 안전과 꼬리 지연 쪽이에요. 같은 검증 정책의 전후 비교에서 나아지지 않으면 기존 흐름을 유지해요.
- 커밋 메시지 트레일러는 랜딩 커밋을 만들지 않는 랜딩에는 붙일 수 없어요(D-4).
- "Agentic Git Flow" 라는 이름을 쓰는 다른 글이 이미 있어요(보고서 §12.1). 고유한 이름이 아니고, 상표 조사는 하지 않았어요.

## Decisions

- D-1: 범위는 L(로컬 코어)이에요. 한 머신의 여러 에이전트와 워크트리가 쓰는 랜딩 엔진, 변경 로그, 정책, 충돌 해결 게이트, 검증까지이고, 저장소는 평범한 git 저장소 그대로예요. S 와 F 는 각각 별도 결정이 필요해요.
- D-2: 엔진은 git 바이너리, 조율은 Rust 예요. 새 git 라이브러리 의존성은 0개로 시작해요. 브랜치 이동은 old 값을 비교하는 CAS 이고, 실패는 타입으로 돌려줘요. 같은 OS 사용자는 `.git` 을 직접 고칠 수 있어서 이 엔진은 보안 경계가 아니라 실수를 막는 장치예요.
- D-3: 배치는 C′ 예요. 먼저 `moai-cli` 안의 모듈(가칭 `src/landcore/`)로 두고, 그 모듈이 카드·레저 쪽 코드를 import 하지 못하게 금지 import 스캔 테스트로 막아요(`tests/git_env_scrub.rs` 와 같은 방식). 그다음 독립 크레이트로 올리고, 두 번째 소비자가 같은 계약을 쓸 때 별도 오픈소스로 분리해요. 분리 조건은 모두 충족해야 해요: 부모 코드를 import 하지 않음, 자체 랜딩이 이 엔진을 거침, CLI·JSON 계약이 연속된 랜딩 동안 그대로, stock git 과 결과 트리가 같은 conformance 테스트가 macOS·Linux·Windows 에서 통과, 이름 충돌과 라이선스 고지 확인, 두 번째 소비자. 분리는 사용자가 골라요. git-ai(MIT) 코드를 옮기면 MIT 고지를 남겨요.
- D-4: 증거 방식 비교. 두 방식 모두 배치 식별자와 증거 digest 를 저장소에 남겨요.

| 기준 | A: 랜딩 커밋 트레일러 + 레저 outbox | B: proof ref(`refs/<엔진>/proof/<batch>` 또는 로그 ref)를 브랜치와 한 트랜잭션 |
| --- | --- | --- |
| 원자성 | ref 하나의 CAS 로 증거가 커밋과 함께 들어가요. 레저 반영은 뒤에 배치 식별자로 멱등하게 하고, 중단 뒤에는 git 증거와 대조해요 | `update-ref --stdin` 의 `start`·`prepare`·`commit` 으로 두 ref 를 함께 옮겨요. 한쪽 old 값이 틀리면 prepare 에서 둘 다 그대로인 것은 확인됐고, commit 단계 크래시는 미확인이에요 |
| 저장소와 함께 이동 | 통합 브랜치를 옮기면 따라가요. 트레일러에는 식별자와 digest 만 담고 본문은 HOME 의 레저에 남아요 | 본문을 객체로 담을 수 있어요. 그 ref namespace 의 push·fetch 설정이 따로 필요해요(지금 원격 사본은 통합 브랜치만 보내요) |
| 지금 코드에서 바뀌는 것 | 배치 랜딩은 이미 트레일러가 있는 머지 커밋을 만들어요(`src/card/land/batch.rs:321-345`). 단일 `card land` 는 tip 위의 head 를 머지 커밋 없이 head 로 옮겨요(`src/card/land.rs:724`). 그래서 단일 랜딩에도 랜딩 커밋(tip 이 첫 부모, 감사한 head 가 두 번째 부모, 트리는 head 와 같음)을 만들어야 해요 | 새 ref namespace, `move_branch`(`src/card/landed.rs:455`)를 트랜잭션으로 바꾸기, `reference-transaction` 가드가 그 ref 를 허용하기, 보존 정책 |
| 감사 verdict 와의 관계 | 감사한 head SHA 는 두 번째 부모로 남아요 | head 를 지금처럼 옮길 수 있어요 |
| 사람이 읽기 | 첫 부모 히스토리가 곧 랜딩 로그예요 | 별도 명령이 필요해요 |

권고(기본안): A. 이유는 브랜치 ref 하나의 CAS 만 쓰고, 아직 확인하지 않은 여러 ref 의 크래시 동작에 기대지 않으며, 배치 경로가 이미 같은 모양이기 때문이에요. 값은 단일 랜딩의 동작 변화(랜딩 뒤 tip 이 감사한 head 가 아니라 랜딩 커밋)예요.

바뀌는 조건: 단일 랜딩을 지금처럼 head 로 옮겨야 하거나, 증거 본문이 저장소와 함께 이동해야 하면 B 를 골라요. B 를 고르려면 files 와 reftable 백엔드의 commit 단계 크래시 스파이크가 먼저예요. 두 방식 모두 3단계에서 shadow 로 먼저 써 보고, 3단계 SPEC 에서 사용자가 승인해요.

- D-5: 랜딩 순서와 게이트. 배치는 검사한 마지막 조인으로 CAS 한 번에 게시해요. 지금은 검사를 마지막 조인에 하고 카드마다 랜딩 함수를 불러(`src/card/land/batch.rs:580`) 멤버 수만큼 CAS 가 일어나서, 중간에 멈추면 브랜치가 직접 검사받지 않은 중간 조인에 설 수 있어요(보고서 §11.1 의 읽기, 실행으로 확인하지 않음). 자동 조인 뒤에는 체크를 다시 돌리고, 검증은 정확한 후보 커밋에 묶어요. 충돌 해결의 기본은 작성자나 독립 에이전트의 후속 커밋이고, 리졸버는 opt-in 이며 모델 답은 검증 전까지 제안이에요. diff, 시크릿, 원본 로그를 원격 모델에 자동으로 보내지 않아요.
- D-6: 마일스톤. 0단계는 `flow-measure` 에 PASS→랜딩 구간을 나누는 측정이고 따로 진행 중이에요. 1단계는 이 SPEC 이에요. 2단계부터는 앞 단계 결과를 본 뒤 하나씩 열어요. tier 는 `skills/moai/references/audit.md` 의 경로 바닥 목록과 "삭제, 권한, 게이트, HOME" 기준으로 적었고, 카드를 열 때 다시 재요.

| 단계 | 내용 | tier | 비고 |
| --- | --- | --- | --- |
| 2 | 엔진 경계(shadow): 랜딩 경로의 git 호출을 모듈 뒤로, 동작 변화 없음 | 1 | characterization 테스트. 게이트 판정을 바꾸면 2 |
| 3 | 배치 한 번 게시와 중단 복구, 증거 방식(D-4) | 2 | 자기 SPEC 과 사용자 승인 |
| 4 | 단일 head 자동 조인(`stale_base` 이고 충돌이 없을 때), 조인 뒤 체크 | 2 | 자기 SPEC 과 사용자 승인 |
| 5 | 랜딩 식별자와 구조화된 오류(`STALE_TIP`, `LEASE_LOST`, `CONFLICT`, `CHECK_FAILED`, `COMMIT_UNKNOWN`, `LAND_APPLIED`, `ALREADY_APPLIED`, `REMOTE_PENDING`) | 1 | 거절이나 게이트의 의미를 바꾸면 2 |
| 6 | 충돌 패키지와 규칙 리졸버(union, command), opt-in | 1 | 외부 프로그램 실행이나 감사 전 내용의 랜딩이 들어가면 2. hot file 충돌이 대상 |
| 7 | 정책 파일과 guard 통합 | 2 | 자기 SPEC 과 사용자 승인 |
| 8 | 독립 크레이트, 3개 OS conformance, 두 번째 소비자, 분리 공개 판단 | 1 | `.github/` 나 저장소 검사 도구를 바꾸면 바닥 목록으로 2. 공개는 사용자 선택 |
| 9 | (선택) 여러 호스트: 랜딩 권한은 중앙 하나, 실행기는 여럿, 실행기에 쓰기 자격과 시크릿 없음 | 2 | 권한 변경. 필요와 병목이 확인될 때만 |
| 이름 변경 | 흐름 이름 `NeXT-Flow` → Agentic Git Flow(프로필 값, 표시 이름, 스킬 파일, 새 커밋 접두어) | 2 | 자기 SPEC 과 사용자 승인. `CLAUDE.md` 문구는 그 파일을 범위에 둔 별도 카드 |

- D-7: 이름과 브랜치 전략(보고서 §12). 흐름 이름은 Agentic Git Flow, 통합 브랜치는 `NeXT` 그대로예요. 문장에는 "Agentic Git Flow" 를 쓰고 "AGit" 으로 줄이지 않아요(Alibaba 의 AGit-Flow 와 겹쳐요). 오래 사는 브랜치는 `NeXT` 하나, 카드 하나에 브랜치 하나·워크트리 하나, `NeXT` 는 랜딩 엔진만 CAS 로 옮기고, 제출한 브랜치는 리베이스하거나 강제로 옮기지 않으며, 모든 브랜치에는 끝이 있어요. 대소문자만 다른 브랜치는 만들지 않아요. 릴리스 라인은 지금 결정 그대로예요.
- D-8: 아직 고르지 않은 것(이 SPEC 의 승인은 아래를 정하지 않아요).
  - 식별자 표기: 기본안 `agentic-git-flow`. 이름 변경 SPEC 에서 정해요.
  - 옛 값 `m-flow` 정리 시점: 기본안은 지금처럼 읽기만 하기(이 저장소의 `.moai/project.yaml` 도 아직 `m-flow` 예요). 이름 변경 SPEC 에서 정해요.
  - 브랜치 정리: 기본안은 읽기 전용 계획(은퇴 대상 목록)을 먼저 보이고 삭제는 사용자가 고르기.
  - `CLAUDE.md` 문구: 기본안은 그 파일을 범위에 둔 카드와 사용자가 레인 창에서 직접 입력하는 승인.

## Result

`92f9a18efc` 에서 AC 의 verify 명령을 적힌 그대로 실행했어요. 문서만 바꿨고 코드와 테스트는 바꾸지 않았어요. 승인 블록은 그 뒤에 리더의 카드 노트를 옮겨 적었고, 승인 대상 digest 는 그대로예요.

- AC-1: met — `grep -c` 가 2(두 선택의 줄 하나씩)를 답했어요.
- AC-2: met — D-1~D-5 다섯 줄이 나왔어요. D-4 에 두 증거 방식의 비교, 권고, 바뀌는 조건이 있어요.
- AC-3: met — 2~9단계와 이름 변경 9줄이 나왔고 3·4·7단계와 이름 변경은 tier 2 예요.
- AC-4: met — D-8 줄이 나왔고 고르지 않은 것 네 가지와 기본안이 있어요.

## Sources

- 보고서 `~/.moai/reports/moai-adk/2026-11-29-git-ai-rust-agent-git-design.md` §1, §6, §11, §12 (2026-11-29T09:16:27Z 에 읽음, sha256 `6e9e2401aa0ea209ad13f62492bd9add9d7a803107dd3a0e63e21430f13d4306`). 보고서의 코드 인용 기준은 `188f00dea5` 예요.
- 이 SPEC 에 줄 번호를 적은 코드는 `66b25c761f` 에서 다시 읽었어요: `src/card/land.rs:724`, `src/card/landed.rs:455`, `src/card/land/batch.rs:321-345`, `:580`. 같은 커밋에서 `NeXT` 의 첫 부모 커밋 최근 200개 중 머지는 172개, 머지가 아닌 것은 28개였어요.
- 외부 자료(git-ai 클론, git·Rust 라이브러리 문서, 공개 글)는 보고서 작성 때 읽은 것이고 이 SPEC 에서 다시 읽지 않았어요.
