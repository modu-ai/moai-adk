---
title: 리뷰와 머지
description: 독립 감사, 판정, 그리고 헤드가 랜딩 전에 통과하는 게이트.
sidebar:
  order: 6
source_blob: "71f9b1b72848ef52d3a18d95991f4be7a27960bb"
---

말만으로는 아무것도 머지되지 않습니다. 변경은 독립 감사 뒤에야 랜딩되고, 작성자는 절대 감사하지 않습니다. 감사자는 변경을 쓰지 않은 세션입니다. 하나의 변경에서 작성자와 감사자, 랜더는 서로 다른 세션 셋입니다.

## 감사 계약

감사자는 제출된 정확한 헤드를 카드의 수용 기준과 디프, 그리고 레인의 체크 리시트에 비추어 읽습니다. **판정**(감사자가 리비전에 대해 기록한 판단)은 감사자 자신이, 자기 세션에서 기록합니다. `moai card verdict <card> --head <40hex> --base <40hex> --verdict pass|fail --tier <0-2> --evidence "<one line>"`. FAIL은 네 가지뿐입니다. 기준과 다른 동작, 데이터 손실, 보안 문제, 약해진 게이트. 그 밖의 발견 — 낡은 문서, 빠진 용어 풀이, 스타일 흘림 — 은 블로킹 아닌 줄이고 판정은 PASS입니다. `moai audit-verdict-line`은 감사된 헤드의 판정 첫 줄을 출력해 카드의 노트가 어디서나 같은 방식으로 시작하게 합니다.

## 리뷰를 만들고 예약하기

`moai review-package`는 감사의 리뷰 패키지 — 감사자가 읽을 꾸러미 — 를 만들고, `moai review-check`는 리뷰 발견을 올리기 전에 검사합니다. 풀 리퀘스트 쪽에서는 `moai audit-claim`이 하나의 PR 헤드 감사를 예약하고, `moai audit-clone-plan`이 독립 감사 클론을 미리 봅니다(plan → apply 형태: 미리보기가 먼저고, 적용되기 전까지는 아무것도 쓰지 않습니다). `moai audit-slot`, `moai audit-prep`, `moai audit-done`은 카드의 감사 슬롯을 헤드 하나에서 돌립니다 — 준비하고, 한 번 빌드하고, 끝나면 내어 줍니다.

## 감사 게이트

`moai audit-gate`는 PR 헤드가 자기 **tier**(바뀐 경로가 요구하는 감사 깊이 — 작은 변경은 가볍게, 권한이나 HOME 파일 같은 경로는 전체로)가 필요로 하는 감사를 가졌는지 결정합니다. `moai/audit` 커밋 상태는 그 같은 헤드에서 `audit-gate` CI 실행이 성공했고 판정이 풀 리퀘스트 커밋을 하나도 쓰지 않은 레인을 가리킬 때만 헤드에 올라옵니다. 다시 실행하는 대신 비교하는 명령어가 둘 있습니다. `moai audit-delta`는 두 부모 머지와 리플레이를 비교하고, `moai audit-reduce`는 후보의 독립 감사를 실행합니다.

## 릴리스 요약과 셀프 감사

`moai release-audit-summary`는 릴리스 범위의 판정들을 하나의 풀 리퀘스트 코멘트로 모읍니다. 릴리스 PR의 본문은 `## Self-Audit` 절을 실습니다 — 모든 명령어에 종료 코드, 실행하지 않은 항목에는 이유 — 그리고 `moai pr-self-audit-check --file BODY.md`가 PR이 나가기 전에 그 절을 검사합니다.

## 신원 트레일러

모든 커밋은 신원 트레일러를 실습니다. `Moai-Spec: <SPEC-ID>`와 `Moai-Session: <session>:<worktree key>`. 손으로 입력하지 않습니다. `moai trailers --spec <SPEC-ID>`가 쓰려는 커밋의 트레일러를 출력하고, `moai trailer-check <base>..HEAD`가 감사를 청하기 전에 트레일러가 빠졌거나 형태가 틀린 커밋을 보고합니다.

## 번들과 리더 머지 게이트

`moai bundle`은 READY 헤드들(카드의 READY note가 제출한 헤드들)에서 NeXT-Flow 번들을 조립합니다. 리더 머지 게이트는 한 가족입니다. `moai gate-check`는 게이트의 모든 규칙을 검사하고, `moai gate-merge`는 게이트가 통과했을 때 하나의 풀 리퀘스트를 머지하고, `moai gate-loop`는 리더 머지 루프의 한 패스를 돌리고, `moai gate-schedule-plan`은 gate-loop의 스케줄러 항목을 미리 보고 `moai gate-schedule-apply`가 미리 본 항목을 쓰며, `moai gate-ci-superseded`는 취소된 CI 푸시 실행이 뒤의 실행으로 대체됐는지 말해 주고, `moai gate-candidate-summary`는 needs 기록에서 후보 실행을 판단합니다.

## READY → 판정 → 랜딩

```mermaid
flowchart LR
    ready["READY note<br/>헤드와 베이스가 제출됨"] --> audit["독립 감사<br/>쓰지 않은 세션이 수행"]
    audit --> verdict["판정이 기록됨<br/>pass, 또는 네 가지 원인만 fail"]
    verdict --> land["랜딩<br/>compare-and-swap 한 번"]
    land --> tip["통합 브랜치 NeXT<br/>한 번 움직이고 카드를 닫음"]
```

랜딩 자체는 [카드](/ko/workflow/cards/) 페이지의 마지막 단계입니다. `moai card land <card> --head <40hex> --by leader`가 compare-and-swap 한 번(명령어가 마지막에 본 자리를 브랜치가 아직 가리킬 때만 움직입니다)으로 통합 브랜치를 움직이고 같은 호출에서 카드를 닫습니다. 움직인 팁은 한 번 답합니다 — 랜딩 때입니다. 랜더가 자기 워크트리에서 헤드를 팁 위로 머지하고 그 머지를 랜딩합니다.
