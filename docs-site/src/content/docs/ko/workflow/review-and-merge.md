---
title: 리뷰와 머지
description: READY 노트 뒤에 일어나는 일 — 정확한 헤드의 독립 리뷰, 판정, 랜딩, 그리고 릴리스 pull request 하나.
sidebar:
  order: 6
source_blob: "e282b0b9d03501e99236d62fdc170b7dfc230dab"
---

아무것도 말 한마디로 랜딩되지 않습니다. 레인이 tier 2 변경을 제출하면 세 가지가 일어나고, 각각 직전과 다른 세션이 합니다(tier 0·1 변경은 바로 세 번째로 갈 수 있습니다. 아래 리뷰 tier 참고):

1. **정확한 헤드의 독립 리뷰** — 변경을 쓰지 않은 세션이 합니다; 작성자는 절대 리뷰하지 않으며, 리뷰하는 변경에서는 작성자, 리뷰어, 랜딩하는 세션이 서로 다른 세 세션입니다. 카드마다 pull request를 열지 않습니다: pull request는 릴리스의 것 하나뿐입니다(아래).
2. **판정** — 리뷰어가 `moai card verdict`로 직접 기록합니다.
3. **랜딩** — `moai card land <card> --head <40hex> --by leader`. 통합 브랜치를 한 번 움직이고 카드를 닫습니다.

## 리뷰 계약과 판정

리뷰어는 제출된 정확한 헤드를, 체크가 돌았던 base, 인수 기준, diff, 레인의 체크 결과와 견주어 읽습니다 — 읽기 전용입니다. `moai review-package`가 그 꾸러미를 만듭니다: diff, 바뀐 파일, 리뷰 지침(`REVIEW.md`과 include들)을 base에서만 읽어, 변경이 자기를 판정하는 규칙을 약화시킬 수 없게 합니다. `moai review-check`는 발견을 올리기 전에 검사합니다: 하나하나 심각도, 헤드 안의 `file:line`, 제목, 인용한 증거, 확인된 검증이 필요합니다.

판정은 리뷰어 자기 세션에서 기록됩니다: `moai card verdict <card> --head <40hex> --base <40hex> --verdict pass|fail --tier <0-2> --evidence "<한 줄>"`, tier 0 위의 pass에는 `--receipt-head`와 단계마다 하나의 `--receipt-step NAME=EXIT`를 함께 줍니다. 리뷰어 세션 id는 호스트가 정하고 어느 옵션도 다른 값을 못 적으며, 리더가 리뷰어를 대신해 판정을 기록하는 일도 없습니다. 리뷰어는 이어서 첫 줄이 `AUDIT <card> (<scope>) head <40hex> base <40hex> — verdict: PASS|FAIL`인 노트를 하나 남깁니다.

FAIL은 네 가지뿐입니다: 기준과 다르게 도는 동작, 데이터 손실, 보안 문제, 약해진 게이트. 그 밖의 발견(빠진 테스트 증거, SPEC이나 문서의 불일치, 문구, 주석, 언어)은 막지 않는 한 줄이고 판정은 PASS입니다. 한 카드의 두 번째 FAIL은 다른 리뷰가 아니라 리더에게 갑니다. PASS가 독립이려면 그 세션이 헤드의 커밋을 하나도 쓰지 않았고 카드의 예약을 쥔 적이 없어야 하고, tier 0 위에서는 랜딩하는 세션도 아닌 곳에서 나와 모든 단계가 0으로 끝난 그 헤드의 체크 결과를 인용해야 합니다. `moai card assign`으로 리더가 리뷰 중인 카드의 리뷰어를 이름 대 줄 수 있습니다.

## 리뷰 tier

랜딩에 리뷰가 꼭 필요한 것은 tier 2뿐입니다. tier 0·1 헤드는 카드 체크 통과와 테스트 약화 검사 통과로 랜딩합니다. 그런 헤드를 그래도 리뷰하거나 리뷰가 필요해져 넘어온 경우, 리뷰의 깊이는 이렇습니다.

- **Tier 0**: 문서만 — 테스트만 바꾼 변경도 tier 0입니다 — 둘 다 아무것도 빌드하지 않고, 리뷰어는 체크 결과 없이 PASS를 기록합니다.
- **Tier 1, 코드**: 아무것도 쓰지 않은 세션이 가벼운 리뷰를 하고, 헤드를 다시 돌리는 대신 레인의 체크 결과를 인용합니다.
- **Tier 2, 고위험**: 하한 목록에 드는 경로 — 게이트, 훅, install·update 코드, HOME과 상태 다루기, 시크릿과 키, `.github/`, `.claude/`, `REVIEW.md`, `CLAUDE.md` — 을 만진 변경은 전체 리뷰를 받고, 이름 댄 테스트 모듈 최대 두 개를 돌립니다.

READY 노트가 밝히는 tier는 그 변경 경로의 하한보다 내려가지 않습니다. `moai bundle check`가 랜딩 전에 READY 헤드들을 판정하고, 정확히 그 헤드를 이름 대는 PASS 판정이 없는 헤드를 보고합니다(`audit_missing`). `moai audit-prep`이 헤드의 카드를 위한 리뷰 워크트리를 잡고 한 번 빌드하고, `moai audit-done`이 깨끗한 슬롯을 돌려줍니다.

리더를 등록하지 않고 세션 하나만 일할 때는, 그 세션이 tier 0·1 카드의 리뷰를 에이전트 팀 멤버에게 맡길 수 있습니다. `moai card review-brief <card>`가 멤버에게 줄 지시와 띄울 때 쓸 값을 출력하고, 멤버는 자기 세션 이름으로 판정을 기록합니다. Claude Code의 에이전트 팀을 켜 두어야 합니다(`CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1`, `moai`가 대신 설정해 주지는 않습니다). tier 2 카드는 거부하므로, 리더와 리뷰 레인을 띄워서 리뷰합니다.

## 랜딩

`moai card land <card> --head <40hex> --by leader`가 프로젝트의 로컬 통합 브랜치(`.moai/project.yaml`에 정하는, 기본값 `NeXT`)를 compare-and-swap 한 번으로 움직입니다 — 브랜치는 명령이 마지막으로 읽은 곳을 아직 가리킬 때만 움직입니다 — 그리고 같은 호출에서 카드를 닫습니다. tier 2 헤드는 정확히 그 헤드의 독립 PASS가 있어야 하고, 판정이 아직 없는 tier 0·1 헤드는 자기 카드 체크 통과와 테스트 약화 검사 통과로 랜딩합니다. 그 밖에는 거부합니다(`no_pass`, `receipt_missing`, `weakened_test`). `--preflight`는 첫 쓰기까지 모든 거부를 돌려 보고 아무것도 움직이지 않습니다.

움직인 팁은 랜딩에서 한 번 답합니다: 명령은 `stale_base`로 답하고 아무것도 바꾸지 않습니다. 팁 위에 충돌 없이 머지되는 헤드는 `moai card land-queue`가 직접 합칩니다(tip이 첫 부모). 충돌하면(`needs_resolution`) 리더는 어느 워크트리에도 들어가지 않습니다. 리더가 지정한 통합 담당 레인이 자기 워크트리에서 풀어 tree id를 답하고, 리더가 `moai card rejoin <card> --head <40hex> --by leader --resolve-tree <tree>`를 실행하며, 그 결과 머지는 리뷰어의 판정을 받은 뒤 랜딩합니다. `moai card land-batch C-n=<head> … --by leader`는 조건을 갖춘 헤드 2~8개를 합친 결과에 검사 한 번으로 랜딩하고, 합치지 못하거나 혼자 실패한 헤드는 빼고 나머지를 랜딩합니다. `moai card land-queue --by leader`는 고르는 일까지 해 줍니다. 리뷰 중인 카드에서 조건을 갖춘 헤드를 골라 2~8개씩 묶어 위의 배치로 랜딩합니다. 조건을 갖춘 헤드가 하나뿐이면 짝을 기다립니다. `--preflight`는 판정만 하고 아무것도 지우지 않습니다. `--preflight` 없이 돌려 아무것도 랜딩하지 않은 실행은 미뤄진 워크트리 정리를 다시 시도하며, 모든 답의 `cleanup` 블록에 정리 뒤에도 남은 워크트리와 이유가 나옵니다. 보호 훅 — git의 `reference-transaction` 훅, `moai card guard`로 돕니다 — 가 기본 모드인 `enforce`에서는 통합 브랜치의 그 밖의 모든 변경을 거부하므로, 손으로도 리셋으로도 푸시로도 움직이는 사람은 없습니다. 다른 도구와 브랜치를 함께 쓰는 프로젝트는 `moai card guard-mode`로 `warn`이나 `allow`를 켤 수 있습니다([가드 모드](/ko/setup/host-settings/)).

브랜치를 옮기기 전에 랜딩은 새로 들어갈 내용을 검사합니다. 배치는 각 헤드의 카드 체크가 이미 덮지 않은 부분만 돌리며, 돌릴 것이 없을 때도 있습니다. 다만 [프로젝트가 선언한 검사](/ko/workflow/verify/)는 다릅니다. 카드 체크가 무엇을 덮었든, 배치는 어느 헤드든 랜딩하기 전에 합친 커밋에서 이 검사를 돌립니다. 프로젝트의 `origin`이 github.com이고 `.github/workflows/land-gate.yml`이 있으면 이 검사는 GitHub에서 돕니다. `moai`가 랜딩할 커밋을 `candidate/land-<join12>-on-<tip12>`로 푸시하면 워크플로가 Linux와 Windows에서 검사하고, 실행이 끝나면 브랜치를 지웁니다. 빨간색이면 랜딩을 막습니다(배치는 실패한 헤드를 빼고 나머지를 랜딩합니다). 이 워크플로 파일은 `moai`가 만들어 주지 않습니다. 파일이 없거나 github.com `origin`이 없거나 GitHub에서 답이 오지 않으면 검사는 내 컴퓨터에서 돌립니다. `work_flow.land_gate: local`로 두면 항상 로컬에서 돌립니다.

## identity 트레일러

모든 커밋은 identity 트레일러를 답니다: SPEC이 있으면 `Moai-Spec: <SPEC-ID>`, 그리고 `Moai-Session: <세션>:<워크트리 키>`. 손으로 치지 않습니다: `moai trailers`가 출력해 주고(SPEC 없는 카드는 `--no-spec`이 `Moai-Session` 줄만 출력), `moai trailer-check <base>..HEAD`가 리뷰를 청하기 전에 빠지거나 형태가 틀린 트레일러의 커밋을 보고합니다.

다른 브랜치를 동기화하면 고쳐 쓸 수 없는 커밋이 함께 들어옵니다. 그 브랜치를 `.moai/project.yaml`의 `work_flow.sync_sources`에 적어 두면, 그 브랜치의 팁에서 도달할 수 있는 커밋은 보고만 하고 검사를 실패시키지 않습니다. 대상은 `Moai-Spec`, `Moai-Session`, `Moai-Verified` 트레일러가 없거나 형태가 틀린 경우와 읽히지 않는 트레일러 줄뿐입니다. 깨진 트레일러 문단과 커밋 메시지의 카드 번호는 전과 똑같이 판정합니다. 보고에는 이런 발견이 그대로 남고 `synced_from`에 브랜치 이름이 표시되며, `check affected`가 실패에서 뺀 것이 있으면 요약 줄에 그 커밋 수를 `from_sync=<branch>:<n>`으로 적습니다. 목록은 `<base>..<head>` 범위의 왼쪽 커밋에 담긴 프로젝트 프로필에서 읽으므로, 범위 안이나 작업 폴더에서 프로필을 고쳐도 아무것도 달라지지 않습니다. 목록의 브랜치는 로컬 브랜치보다 `origin`의 사본이 우선합니다. 그래서 `origin`에 그 브랜치가 있으면 아직 거기에 푸시하지 않은 커밋은 평소대로 판정하므로, 이런 발견이 있으면 그대로 실패합니다. CI 러너에는 푸시한 브랜치만 있으므로 원본 브랜치는 `origin`에 푸시해야 합니다.

## 릴리스 pull request

릴리스 전까지 작업은 내 컴퓨터에 머뭅니다. 예외는 랜딩 게이트와 카드 체크의 `candidate/**` 브랜치인데, 검사용으로만 푸시하고 실행이 끝나면 지웁니다. 릴리스 때는 사람이 브랜치 하나, 검증된 로컬 팁에서 만든 `release/v{head}.{yearweek}.{n}`을 푸시합니다 — 이것이 릴리스 브랜치의 유일한 형태이고, 태그는 `moai-adk-v{head}.{yearweek}.{n}`입니다. `{head}`는 손으로 올리는 세대 번호(지금 `4`)이고 `{yearweek}`는 빌드 날짜의 두 자리 연도와 ISO 주이므로, 예는 태그 `moai-adk-v4.2650.0`과 함께 `release/v4.2650.0`입니다. 그 한 번의 푸시가 릴리스 검사를 돌립니다: Linux·macOS·Windows에서의 plan, 검사 세트, 릴리스 빌드, 그리고 하나의 aggregate 검사 `ci`. 아무것도 게시하지 않고 릴리스 자산을 올리지도 않습니다; 아카이브와 checksums는 workflow artifact로 머뭅니다.

릴리스 pull request 하나가 `main`으로 열리고, 두 검사만 돕니다:

- `audit-gate`가 pull request의 판정 코멘트를 읽고 `moai audit-gate`를 돌립니다: tier 1과 2는 정확히 그 헤드의 PASS, 그리고 그 PASS가 헤드 커밋들의 `Moai-Session:` 작성자가 아닌 리뷰어에서 나와야 함을 요구합니다. `moai/audit` 커밋 상태는 `audit-gate`가 같은 헤드에서 성공했고 판정이 pull request의 커밋을 하나도 쓰지 않은 세션을 가리킬 때만 게시됩니다; 실행이 시작된 뒤에 게시한 판정은 잡을 다시 돌려야 합니다.
- `check-guard`는 pull request가 자기를 판정하는 검사를 약화시키지 않게 지킵니다: 보호된 검사 경로의 변경은 본문이 정확히 `audit-tier: 2`라고 선언할 때만 통과합니다.

pull request 헤드에 `ci` 검사가 없으면 CI는 `not_run`이지 통과가 아닙니다. 릴리스 pull request의 독립 리뷰도 커밋을 하나도 쓰지 않은 세션이 하고 — `moai audit-claim`, `moai audit-verdict-line`, `moai release-audit-summary --post`가 이를 돕습니다. 통합 소유자가 머지하되, 현재 헤드에 성공한 `ci`와 그 실행을 인용하는 비작성자 PASS가 있고 충돌이 없을 때만입니다; 더 새로운 푸시는 제 CI와 델타 리뷰가 필요합니다. 릴리스 게시는 사용자의 선택이 필요합니다.

## 다음은

[Cards](/ko/workflow/cards/)가 제출과 랜딩의 장부 쪽을 쥐고, [Checks](/ko/workflow/verify/)는 리뷰어가 읽는 체크 결과이며, GitHub 명령은 [GitHub](/ko/reference/github/)에 나열되어 있습니다.
