---
id: SPEC-20261231-project-check-contract
title: "프로젝트가 자기 구조와 검사를 계약으로 정하고, 검사는 입력이 바뀐 것만 돌려요"
status: approved
revision: 2
created: 2026-12-31
approval: {by: user, at: 2027-01-02, basis: "2027-01-02 사용자 승인, 리더 채팅", digest: "sha256:bfed763411ece958d2370edcae21d510af7a1bd4bae21ac26a37d867483e858c"}
---

# 프로젝트가 자기 구조와 검사를 계약으로 정하고, 검사는 입력이 바뀐 것만 돌려요

## Intent

### 배경

- Rust가 아닌 프로젝트는 작은 변경에도 선언한 검사를 모두 통째로 돌려요. 같은 코드를 다시 검사할 때도 앞선 통과 결과를 쓰지 못해요.
- 여러 앱이 있는 저장소에서 배포 후보를 고칠 때마다 전체 검사를 처음부터 돌린 사례가 있어요. 기록된 전체 검사 13회에 모두 650분이 들었고, 그중 117분은 코드가 완전히 같은 트리를 다시 검사한 시간이었어요. 한 릴리스의 연속 후보 8개를 비교하면 바뀐 파일이 7, 0, 5, 7, 0, 5, 0개였어요.
- 프로젝트마다 언어, 패키지 관리자, 폴더 구조, 테스트와 빌드 방법이 달라요. 도구가 언어별 명령을 정해 두는 방식으로는 모든 프로젝트에 맞출 수 없어요.

### 목표

- 사용자는 2026-12-31에 "필요한 테스트가 아니라 매번 전체 빌드와 테스트"를 하는 문제를 ADK 자체에서 고치고, 모든 언어와 프로젝트에서 같은 문제가 없도록 재설계하라고 지시했어요.
- 초기 설정에서 프로젝트의 구조와 검사를 자동으로 찾아 보여 주고, 사용자가 확인하거나 고친 내용을 프로젝트의 계약으로 저장해요.
- 검사는 그 계약을 보고 골라요. 계약에 적지 않은 `../` 참조를 찾으면 넓혀요. 모르는 것이 있으면 넓게 돌려요. 필수 검사는 빠지지 않아요.
- 2027-01-02에 사용자는 통과 기록으로 좁히는 범위를 랜딩까지 넓히고 전체 회귀를 이번 판에 넣기로, 적지 않은 참조 찾기를 이 SPEC에 넣기로 골랐어요.

### 한 가지 규칙

> 검사는 자기 입력과 같은 입력으로 통과한 기록이 없을 때 돌아요.

입력 지문은 검사가 읽는 파일의 경로, 모드, git 객체와 검사 정의, 명령, 도구 버전, 운영체제, 아키텍처로 만들어요. 검사가 읽는 파일은 계약에 적은 입력, 루트 아래 어느 패키지 폴더에도 없는 파일, 루트에 선언한 패키지가 있으면 그 패키지가 의존하는 것, 그리고 입력 안에서 `../`로 가리켜 찾은 곳이에요. `inputs`도 `each`도 없는 검사는 저장소 전체를 읽는 것으로 봐요. 루트에 선언한 패키지의 폴더는 저장소 전체예요. `no_effect`는 루트 아래 패키지 폴더 안의 파일은 빼지 않아요. 이 규칙 하나로 네 경우가 모두 풀려요.

| 경우 | 결과 |
| --- | --- |
| 앱 하나만 바뀜 | 그 앱과 그 앱에 의존하는 패키지의 검사, 입력을 적지 않은 검사, 루트에 선언한 패키지의 검사는 지문이 달라져서 돌아요. 그 앱을 `../`로 읽는 검사도 돌고, 루트 패키지가 그 앱에 의존하면 모든 검사가 돌아요 |
| 배포 후보를 고쳐 다시 만듦 | 앞 후보와 달라진 검사만 돌아요 |
| 같은 코드를 다시 검사하거나 `no_effect`에 적은, 루트 아래 패키지 폴더 밖의 기록 문서만 커밋함 | 지문이 같아서 앞선 통과 기록을 인용해요 |
| 공통 패키지, lock 파일, 빌드 설정이 바뀜 | 의존하는 검사가 모두 돌아요 |

검사를 건너뛰는 것이 아니에요. 모든 검사는 지금 입력에 대한 통과 기록을 가져야 하고, 기록이 없으면 돌아요.

### 지금 동작

NeXT `e08854c491`에서 읽은 내용이에요. 마지막 두 줄은 `2cb571e7ee`에서 읽었어요.

| 확인한 것 | 지금 동작 | 근거 |
| --- | --- | --- |
| 선언한 검사의 모양 | `id`와 `command`뿐이라 어떤 파일에 관한 검사인지 적을 수 없어요 | `src/project_ci.rs`의 `CheckEntry` |
| 실행 | 선언한 검사를 하나도 빼지 않고 한 줄 명령으로 돌려요 | `src/check_affected.rs`의 `declared_steps`, `other_steps` |
| 재사용 | 순수 Rust 프로젝트만 돼요. 선언한 검사가 있으면 꺼요 | 같은 파일의 `reuse_off_reason`, `reuse_inputs` |
| 랜딩 | 후보의 기록이 모두 덮어도 선언한 검사가 있으면 다시 돌려요 | `src/card/land/batch.rs`의 `has_declared` |
| 구조 감지 | 패키지 폴더와 워크스페이스 표시는 찾지만 서로의 의존 관계는 읽지 않아요. 명령은 루트에서만 찾아요 | `src/project_scale_detect.rs`, `src/project_detect.rs`의 `commands_fact` |
| 초기 설정 | 검사 명령은 확인하지만 구조, 공통 파일, 검사 단계, 재사용 기준은 묻지 않아요 | `skills/moai/workflows/project.md`의 3단계와 CI 단계 |
| 릴리스 안내 | 전체 검사를 돌린다는 설명만 있고, 후보를 고친 뒤 무엇을 다시 돌릴지는 없어요 | `skills/moai/references/flows/landing-release.md` |
| GitHub 랜딩 관문 | `work_flow.land_gate`의 기본값은 GitHub예요. 조인 트리에 `land-gate.yml`이 있으면 GitHub에서 검사하는데, 이 컴퓨터의 통과 기록은 거기에 없어요. 생성 CI는 이 파일을 만들지 않고, 파일이 없으면 로컬 검사로 가요 | `src/card/land/ci_gate.rs`의 `enabled`, `drive` |
| 단일 랜딩, land-sync | 기록을 읽지 않는 전체 실행을 해요 | `src/card/land/batch.rs`의 `run_check`, `run_single_check` |

### 다른 곳의 방법

2026-12-31에 읽었어요. 원문을 읽지 못한 것은 따로 적었어요.

| 출처 | 방법 | 이 설계에서 |
| --- | --- | --- |
| Stripe, https://stripe.dev/blog/selective-test-execution-at-stripe-fast-ci-for-a-50m-line-ruby-monorepo | 테스트가 연 파일을 기록해서 평균 약 5%만 돌려요. 루트 범위의 파일이 바뀌면 많은 테스트 또는 전체를 돌려요 | 모르는 것과 루트 파일은 넓게. 파일 추적은 운영체제에 묶여서 쓰지 않아요 |
| Google, https://huang.isis.vanderbilt.edu/cs8395-f23/paper/google-testing-icse-seip-17.pdf | 의존 관계로 영향받은 테스트를 고르고 여러 변경을 모아 한 번에 돌려요. 영향받은 550만 개 중 한 번이라도 실패한 것은 6만 3천 개예요 | 의존 관계로 고르고, 전체 회귀는 모아서 |
| Nx, https://nx.dev/ci/features/affected | 입력에 바뀐 파일이 있는 작업을 골라요. lock 파일이 바뀌면 기본으로 전체예요 | 입력 선언, lock 파일은 전체 |
| Turborepo, https://turborepo.dev/docs/crafting-your-repository/caching | 입력을 해시한 지문으로 재사용해요. 루트 설정과 lock 파일이 전체 해시에 들어가요 | 지문 방식. 특정 도구에 기대지 않고 git 객체로 만들어요 |
| Mill, https://mill-build.org/blog/3-selective-testing.html | 선택은 모듈의 크기만큼만 정밀해요. 나중에 더 넓은 검사를 따로 돌려요 | 전체 회귀를 별도 주기로 |
| Tuist, https://dev.to/tuist/picking-a-selective-testing-strategy-362k | 실행 중에 읽는 파일은 선언하지 않으면 보이지 않아요 | `also_reads`와 전체 회귀로 막아요 |
| Continuous Delivery, https://www.informit.com/articles/article.aspx?p=1621865&seqNum=3 | 빌드는 한 번만 하고 검사한 산출물을 내보내요 | 산출물 경로를 계약에 적어요 |
| Meta, https://arxiv.org/pdf/1810.05286.pdf (검색 요약만 읽음) | 예측 모델로 테스트를 더 줄여요 | 이력이 많이 필요해서 쓰지 않아요 |

### 계약의 모양

```yaml
structure:
  layout: monorepo            # single | monorepo
  packages:
    - id: web
      path: apps/web
      kind: app               # app | package
      languages: [typescript]
      manager: pnpm
      depends_on: [ui]
      also_reads: [contracts/api.json]
      artifacts: [apps/web/dist]
      deploy: web-prod
    - id: ui
      path: packages/ui
      kind: package
      languages: [typescript]
      manager: pnpm
      depends_on: []
  shared: [pnpm-lock.yaml, package.json, tsconfig.base.json]
  no_effect: ["docs/**", "*.md"]
  tools:
    - { id: node, version: "node --version" }
checks:
  - { id: unit, each: package, command: "pnpm test", stage: change, quick: "pnpm vitest run --changed" }
  - { id: e2e, inputs: [web], command: "pnpm e2e", stage: landing }
  - { id: audit, command: "pnpm audit", stage: release, evidence: never }
  - { id: load, command: "pnpm load", stage: full }
```

- `each: package`는 명령을 패키지 폴더마다 따로 돌려요. `inputs`가 있으면 거기 적은 패키지에, 없으면 모든 패키지에 펼치고, 펼칠 패키지가 없으면 계약을 거절해요. 패키지 하나가 바뀌면 그 패키지와 의존하는 패키지에서 돌아요. 루트에 선언한 패키지가 있으면 아래 줄을 따라요.
- 루트에 패키지를 선언하면 그 패키지의 검사는 저장소 전체를 읽고, 그 패키지의 `depends_on`과 `also_reads`는 모든 검사의 입력이에요.
- `inputs`는 패키지 id나 경로예요. `inputs`와 `each`를 모두 적지 않으면 저장소 전체가 입력이에요. `no_effect`에 적은 파일은 빠지지만, 루트 아래 패키지 폴더 안의 파일, `inputs`, `also_reads`, `shared`에 적은 경로, 참조로 찾은 파일은 빠지지 않아요.
- `stage`는 그 검사가 처음 필요한 단계예요. `change`(카드) → `landing`(통합) → `release`(배포 전) → `full`(전체 회귀) 순서이고, 뒤 단계는 앞 단계의 검사를 포함해요. 적지 않으면 `change`예요. 카드 검사는 `change`까지, 랜딩 경로는 `landing`까지, 주기 전체 실행은 모든 단계를 돌려요.
- 산출물을 만드는 검사와 그 산출물을 읽는 검사는 한 명령으로 적어요. 따로 적으면 앞 검사가 `reused`일 때 산출물이 없어요.
- `evidence: never`는 의존성 취약점 조회처럼 코드 밖의 상태를 보는 검사예요. 기록을 쓰지 않고 매번 돌아요.
- `quick`은 `check affected --card`와 `--lane`에서만 `command` 대신 쓰는 좁은 명령이에요. 나머지는 모두 `command`를 돌리고, `quick` 결과는 통과 기록이 되지 않아요.

## Docs

- `/moai project`가 찾은 구조와 검사를 표 하나로 보여 줘요. 맞으면 확인하고, 틀린 줄만 고쳐요. 나중에 다시 실행하면 저장한 계약과 지금 저장소의 차이만 보여 줘요.
- 찾지 못한 언어나 도구는 "모름"으로 나와요. 명령과 경로를 직접 적으면 같은 방식으로 돌아요. 비워 두면 그 부분이 바뀔 때마다 전체를 돌려요.
- `moai project-check <project> --stage release`는 배포 전 검사를 모두 확인해요. 앞에서 통과한 입력은 `reused`로, 새로 돈 것은 `ran`으로 나와요.
- 전체 회귀는 `--stage full`이에요. 기록을 읽지 않고 모두 돌려요. `--stage` 없는 `project-check`와 `check affected --full`도 선언한 검사를 모두 돌려요.
- `each: package` 검사가 있으면 CI 생성을 거절해요. 생성한 워크플로는 루트에서 한 번만 돌아 로컬보다 좁아지기 때문이에요. 루트에서 전체를 도는 명령으로 바꾸거나 워크플로를 직접 쓰라고 말해요.
- 랜딩 묶음도 기록을 읽어 바뀐 검사만 돌려요. 마지막 전체 통과가 검사한 head 뒤의 랜딩 수에 이번 묶음의 head 수를 더해 `full_set_every`(기본 5)에 닿을 때, 그리고 전체 검사가 실패한 뒤에는 통과할 때까지, 기록을 읽지 않고 모든 단계를 돌려요. 조인 범위가 `shared` 경로나 설치 단계가 아는 루트 lock 파일을 바꾸면, 그리고 관문이 red로 답한 뒤에는, 그 묶음도 기록을 읽지 않아요.
- 단일 `card land`, `card land-sync`, GitHub 랜딩 관문은 기록을 읽지 않고 랜딩 단계까지 모두 돌려요. 관문이 답하지 않아 로컬로 넘어가면 그 랜딩 경로의 규칙을 그대로 써요. 묶음의 좁힌 실행은 기록을 읽고, 나머지는 읽지 않아요.
- 계약에 없는 `../` 참조를 찾으면 `file:line`과 더한 대상을 보여 줘요. 실제 의존이면 `depends_on`이나 `also_reads`에 적어요.
- 계약이 없는 기존 프로젝트는 지금과 똑같이 동작해요. `/moai update`가 계약을 제안하고, 확인하기 전에는 아무것도 바꾸지 않아요.

## Non-goals

- 특정 언어나 도구를 위한 선택 규칙을 코드에 넣지 않아요. 자동 감지는 매니페스트를 읽어 제안만 해요.
- 테스트가 여는 파일을 추적하거나 실패를 예측하지 않아요.
- Rust 저장소의 지금 선택 규칙은 바꾸지 않아요.
- GitHub Actions 실행 사이에 통과 기록을 옮기는 일은 뒤에 따로 다뤄요. 생성하는 워크플로의 내용은 바꾸지 않고, `each: package` 계약의 생성만 거절해요.
- GitHub 랜딩 관문, 단일 `card land`, `card land-sync`는 통과 기록으로 좁히지 않아요.
- `check affected`가 고친 추적 파일을 거절하는 지금 동작은 바꾸지 않아요.
- 동시에 같은 검사를 요청한 실행을 하나로 합치지 않아요.
- `.NET` 감지 추가, `NOT_REQUIRED`와 `BLOCKED`의 구분, 실행 전 포함·제외 이유와 예상 비용 표시는 이번 범위 밖이에요.
- 패키지 안을 부분으로 나누는 `parts`, 검사를 빼는 `not_for`, 서비스별 배포 계획은 넣지 않아요.
- 다른 저장소의 릴리스 스크립트는 고치지 않아요. 그 프로젝트의 책임자가 계약을 적용해요.

## Requirements

- REQ-1: The profile shall accept an additive `structure` key (layout, packages with path, kind, languages, manager, `depends_on`, `also_reads`, artifacts and deploy target, shared paths, `no_effect` paths and tool version commands) and the additive check fields `each`, `inputs`, `stage`, `evidence` and `quick`, each bounded and refused by name when malformed, an `each` that spreads to no package among them.
- REQ-2: When `project-detect` reads a project, the detection shall answer a proposed contract in which every value names the file it came from, start no program and write nothing, proposing a build and the checks that read its artifacts as one check and a command that reads git history only as `quick`.
- REQ-3 (REQ-2): IF a manifest cannot be read, a dependency between packages cannot be resolved or a code folder belongs to no recognised ecosystem, THEN the detection shall list it under `unknown` with its path and propose no value for it.
- REQ-4: When `/moai project` runs for the first time or again, the route shall show the proposed or changed contract as one table for the user to confirm or correct, and record only what the user confirmed. · failure: none — an unanswered table records nothing.
- REQ-5: The check engine shall fingerprint each check, and each instance of an `each: package` check, which spreads over the packages its `inputs` names or else over every package, from the check id, the package id and folder, the effective contract entry, the command, the declared tool versions, the operating system, the architecture and the path, mode and object id of every input, where the inputs are the package of the instance or else the packages `inputs` names (a package at the repository root holding every tracked path), the paths `inputs` names, everything those packages depend on directly or indirectly, their `also_reads`, the shared paths, every tracked path that lies in no package folder below the repository root, where a package is declared at the repository root everything that package depends on directly or indirectly with its `also_reads` and theirs, and the paths REQ-19 adds, or every tracked path for a check with neither `inputs` nor `each`, less the `no_effect` paths that lie in no package folder below the repository root and that neither `inputs`, an `also_reads`, the shared paths nor REQ-19 names.
- REQ-6: When REQ-25 lets a run read records and a pass of the same fingerprint is recorded for a check without `evidence: never`, at the request or after the run has waited for a work slot with REQ-7 and REQ-10 applied again, the check engine shall answer `reused` with the head, time and log of that pass and start no process for the check.
- REQ-7 (REQ-6): IF no pass record of the same fingerprint can be found, read and verified, a tool version cannot be read or the inputs hold uncommitted changes, a file under them that git neither tracks nor ignores included, THEN the check engine shall run the check and name the reason.
- REQ-8: The check engine shall run a check with `evidence: never` at every request of its stage or a later one.
- REQ-9: The check engine shall report PASS for a stage only when every check of that stage and of the earlier stages ended with exit 0 in this run or was `reused`, and list `ran`, `reused`, `failed` and `not_run` separately.
- REQ-10: The check engine shall write no pass record for a check that failed, timed out, was stopped, ran its `quick` command or ran while its inputs held uncommitted changes as REQ-7 counts them or changed under it, and cite no earlier pass of a fingerprint whose newest run failed or timed out.
- REQ-13: When the stage is `full`, the check engine shall read no record, run every declared check, record the outcome with its head and count as a full pass only a run it recorded as having run every declared check of every stage with exit 0, once that head is on the integration branch, counting the landings since that pass as those the integration branch made after that head.
- REQ-14 (REQ-13): IF the newest full run failed, or none lies within the last `work_flow.full_set_every` landings, THEN the check engine shall answer `not_run` for the release stage with the reason and the command to run.
- REQ-15: IF a contract that reads at the base does not read at the head, or a contract change removes `structure`, a check or a package, changes the `command` of a check, adds or changes a `quick`, changes the `path` of a package or a `tools` entry, narrows the inputs of a check, by a dropped `each: package`, `depends_on` entry, `also_reads` entry or shared path among others, moves a check to a later stage, drops `evidence: never` or adds a `no_effect` path, THEN the landing shall name the change as `weakened` and hold that head, whatever its tier, for an independent review.
- REQ-16: When a profile holds no `structure` key, `check affected`, `project-check` and the landing shall behave as they did before this SPEC, with `/moai update` offering the contract without writing it. · failure: none — nothing changes until the user confirms.
- REQ-17: The landing and release texts shall say to run the stage once per candidate, to run again only what the engine asks for after a fix, and to keep the full regression on its own schedule.
- REQ-18: The check engine shall report per stage the minutes that ran, the minutes that records saved and how often a full run failed on a check that a narrower stage had passed.
- REQ-19: When the check engine fingerprints a check of a contract, the engine shall search the tracked files of that check's inputs in the candidate commit, symbolic link targets included, for a relative `../` reference that names, from the folder of the file or of its package, a tracked path outside the inputs, a folder standing for every tracked file under it, add to the inputs the package that owns that path with everything it depends on, or the path itself when no package owns it, a package at the repository root counting as the owner of no path here, a `no_effect` path included, repeat this on what was added until nothing new appears and name each such reference as `file:line`.
- REQ-20 (REQ-19): IF the search cannot read a file or a symbolic link of the inputs, THEN the check engine shall run the check, write no pass record and name the reason.
- REQ-21: When `card land-batch` checks a join, the check engine shall run its checks in a private worktree made and installed for that join and, in the narrowed run, cite only a pass record that a ledger row confirms.
- REQ-22 (REQ-21): IF the selection of the join cannot be read, THEN the batch shall land nothing.
- REQ-23 (REQ-21): IF the batch runs its full set, because the landings since the last full pass with the heads of this batch reach `full_set_every`, no full pass is recorded or the newest full run failed, THEN the check engine shall run every declared check of every stage on this machine, also where the land gate answered for the join, with no record read, and record each such run.
- REQ-24: The check engine shall run the checks of the change stage in `check affected --card` and `--lane`, the checks up to the landing stage in a bare `check affected`, the single `card land`, `card land-sync`, the land gate run and the narrowed run of a batch, and the checks of every stage in the full set of a batch, in `check affected --full` and in `project-check` without `--stage`, with `quick` in place of `command` only in `check affected --card` and `--lane`.
- REQ-25: The check engine shall read a pass record only in `check affected --card`, in `project-check` below the full stage and in the narrowed run of `card land-batch`, and in a batch neither for a check that has failed in it, nor in a run that looks for the failing head, nor after a red land gate answer, nor for a join whose range changes a shared path or adds, changes or removes a lockfile that the install step of the batch reads.
- REQ-26: IF a declared check carries `each: package`, THEN CI generation shall plan no workflow and answer the check ids, that a generated workflow would run the command once at the root, and that the user gives the check one root command without `each` or writes the workflow by hand.

## Acceptance

- AC-1 (REQ-1): a profile with every field round-trips, each malformed field is refused by its name, and a path that leaves the project, a cycle in `depends_on`, a duplicate id, an unknown package id and an `each` that spreads to no package are refused · verify: `cargo nextest run --locked --offline --test check_contract_profile`
- AC-2 (REQ-2, REQ-3): on fixtures of a Node workspace, a Go and TypeScript and Python repository, a single application and a repository in a language the catalog does not know, the proposal lists the packages, their dependencies, manager, commands, shared files and sources; the unknown one is under `unknown`; a build and the checks that read its artifacts come as one check and a history-reading command only as `quick`; no program starts and no file changes · verify: `cargo nextest run --locked --offline --test check_contract_detect`
- AC-3 (REQ-5, REQ-6): in the Node workspace fixture, which declares no package at the repository root, with no record every instance of the stage runs; with records, a change in one application runs the package checks of that application only and the whole-tree checks, a change in a shared package runs its own and every dependent's, a change under `no_effect` in no package folder below the repository root runs none, not even an `each: package` check without `inputs` or a whole-tree check, and one inside a package folder below the root runs that package's checks; in a single application at the root a `no_effect` change runs none; each result names its reason · verify: `cargo nextest run --locked --offline --test check_contract_cli affected`
- AC-4 (REQ-5): the same three changes give the same answers in the multi-language fixture and in the fixture whose packages were written by hand for the unknown language · verify: `cargo nextest run --locked --offline --test check_contract_cli languages`
- AC-5 (REQ-7): an undeclared path, a changed lock file, a changed contract, an unreadable tool version, a damaged record, an uncommitted change, a changed file mode and a renamed file with the same bytes each run the check and name that reason, two packages with identical content keep separate records, and a check whose `inputs` names a `no_effect` folder, and one that names a path in a package it does not depend on, each run when that path changes, and with a root package declared beside others and a recorded pass for every check and instance, a change of a root file that lies in no package folder below the repository root and is under no `no_effect` path runs every package's checks, and so does a change in a package that only the root package depends on, and a change in a package the root package does not depend on runs the root package's checks · verify: `cargo nextest run --locked --offline --test check_contract_cli widen`
- AC-6 (REQ-6, REQ-9): eight successive candidates that change 7, 0, 5, 7, 0, 5 and 0 files run only the checks whose inputs changed, the three unchanged ones start no process except `evidence: never` checks, every `reused` names the head, the time and a log that still exists, and the last one still shows a pass for every check of the release stage · verify: `cargo nextest run --locked --offline --test check_contract_cli candidates`
- AC-7 (REQ-8, REQ-10): an `evidence: never` check runs on every request; a failed, a timed-out, a stopped and a `quick` run, an uncommitted input, an untracked file that git does not ignore and an input changed during the run leave no pass record, a failure after a pass of the same fingerprint ends the reuse of that pass, and the next request runs the check · verify: `cargo nextest run --locked --offline --test check_contract_cli records`
- AC-8 (REQ-9): one missing, one failed and one unstarted check each keep the stage from PASS and are listed under their own word · verify: `cargo nextest run --locked --offline --test check_contract_cli verdict`
- AC-9 (REQ-6): with one work slot, a second run of the same fingerprint that waited answers `reused`, and the call log shows one run of the command · verify: `cargo nextest run --locked --offline --test check_contract_cli slot_wait`
- AC-10 (REQ-13, REQ-14): a full run ignores existing records and runs the checks of every stage; a failed one and a missing one each hold the release stage at `not_run` with the command, a full pass on a head that is not on the integration branch does not release it, one on the integration branch does, after a failed full run the same fingerprint is not `reused`, a full pass taken now on an integration commit `full_set_every` landings behind, and one that as many landings have followed, do not release it, and the call log of a full run, of `project-check` without `--stage` and of `check affected --full` holds the `command` of every check, stage and package · verify: `cargo nextest run --locked --offline --test check_contract_cli full`
- AC-11 (REQ-15): a profile that reads at the base and not at the head (broken JSON or a refused field), removing `structure`, a check, a package, an `inputs` entry, a `depends_on` entry, an `also_reads` entry or a shared path, dropping `each: package`, adding or changing `quick`, changing a `command`, a package `path` or a `tools` entry, moving a check later, dropping `evidence: never` and adding a `no_effect` path are each named `weakened` and hold a tier 0 and a tier 1 head, with a receipt too, in a batch and in a single landing, for a review; adding a check does not · verify: `cargo nextest run --locked --offline --test check_contract_cli weakened`
- AC-12 (REQ-16): the existing tests of declared checks, project check and landing pass unchanged on a profile without `structure` · verify: `cargo nextest run --locked --offline --test check_affected_non_rust --test project_check_cli --test project_check_lib`
- AC-13 (REQ-4, REQ-16, REQ-17): the setup route, the update route, the question bank, the check rules and the release text name the contract table, the confirmation, the stages and the rerun rule, and name no language as the default · verify: `cargo nextest run --locked --offline --test check_contract_text`
- AC-14 (REQ-18): the report shows minutes run, minutes saved and the count of full failures of the same check on comparable inputs behind a narrower pass, and says unknown where no record exists · verify: `cargo nextest run --locked --offline --test check_contract_cli report`
- AC-15 (REQ-2, REQ-4, REQ-9): on the installed build one real monorepo, one real multi-language repository and one real single application get a proposed contract, and the note records what was detected, what a person corrected, and the minutes of a small change before and after · manual: the leader reads the notes after the install; each project's own lead runs it.
- AC-16 (REQ-19, REQ-20): an unreadable input file runs the check, leaves no record and is named; an undeclared `../` reference into another package, to a folder, to a `no_effect` file, one that resolves only from the package folder, through a symbolic link and through a second reference each make a change of the target run the check and print `file:line`; the same file bytes at two places add each place's own target; a reference to no tracked path adds nothing; a reference added after the first run is found on the next; with a package declared at the repository root, a `../` reference from another package to a `no_effect` root file adds that file only, so that a change in a third package that neither the check's package nor the root package depends on still answers `reused` · verify: `cargo nextest run --locked --offline --test check_contract_cli references`
- AC-17 (REQ-21, REQ-22, REQ-23, REQ-24, REQ-25): judged by the call log of the fake commands: a card run and a `--lane` run start the change-stage commands only, with `quick` where declared, and no other run starts a `quick`; a landing-stage check with no record starts in the narrowed batch, a record with no ledger row is run, and where card receipts cover every head each declared check still runs or is `reused`; the single landing, land-sync and a bare run start the change and landing ones, even where a record exists, and no release one; the narrowed batch reuses a check whose inputs nothing changed and starts one that only the tip changed, one whose dependency the other head changed and one that failed earlier in the batch, also in the rerun without the suspect and in a half join; the probes read no record; the full set starts every stage on this machine, also after a green gate answer; a batch whose heads reach `full_set_every` runs the full set; a green gate answer and an earlier `pick: full` row are no full pass; after a failed full run the next batch starts every command; each join runs in a newly installed worktree; a join whose range changes a shared path or a root lockfile, and a batch after a red gate answer, read no record and start every command up to the landing stage; a join with an unreadable selection lands nothing · verify: `cargo nextest run --locked --offline --test check_contract_land`
- AC-18 (REQ-5), checked at the heads of slices 1 and 2, AC-17 taking its place at slice 3: the batch, the single landing, land-sync and a bare run start every declared check of every stage with its `command`, each `each: package` check once per package, even where a record exists · verify: `cargo nextest run --locked --offline --test check_contract_land slice_guard`
- AC-19 (REQ-26): a profile with an `each: package` check gets no planned workflow and an answer that names the check and what to do, and a profile without one plans the same files as before · verify: `cargo nextest run --locked --offline --test check_contract_cli ci_plan`

## Scope

- write: `src/check_contract.rs` (new: the contract types, the closure of dependencies, the reference search, the fingerprint, the pass records, the stage plan)
- write: `src/project_ci.rs` (`CheckEntry` and `validate_checks`), `src/profile.rs` (the `structure` key)
- write: `src/check_affected.rs` (`declared_steps`, the declared part of the reuse and the run option that lets a batch's narrowed run read declared records), `src/project_check.rs`, `src/ops/project_check.rs` (`--stage`)
- write: `src/project_detect.rs`, `src/project_scale_detect.rs` (the proposal beside `detected`)
- write: `src/card/land/batch.rs` (a new installed worktree per join; the declared checks of the narrowed run read the records; the full set runs every stage here), `src/card/land/runner_row.rs` (the rows of pass records and of full runs), `src/card/land/check.rs` (`weakened` holds a tier 0 head)
- write: `src/project_ci_workflows.rs` (refuse a contract with `each: package`)
- write: `src/project_update.rs` (the offer)
- write: `skills/moai/workflows/project.md`, `skills/moai/workflows/update.md`, `skills/moai/references/internal/interview.md`, `skills/moai/references/internal/check-rules.md`, `skills/moai/references/flows/landing-release.md`
- write: `docs-site/src/content/docs/` setup and workflow pages in the four languages
- write: `tests/check_contract_profile.rs`, `tests/check_contract_detect.rs`, `tests/check_contract_cli.rs`, `tests/check_contract_land.rs`, `tests/check_contract_text.rs`, `tests/fixtures/check_contract/`
- write: `.moai/specs/SPEC-20261231-project-check-contract/spec.md`
- read-only: `src/heavy_slot.rs`
- forbidden: a language-specific test selection in code; a package download or a real language toolchain in a test; a change to the Rust selection; any other repository

## Plan

네 슬라이스로 나누고 순서대로 랜딩해요. 앞 슬라이스만으로도 동작하고, 계약을 쓰지 않는 프로젝트는 마지막까지 그대로예요.

1. **엔진** (REQ-1, 5~10, 16, 19, 20, 26): 계약 형식, 의존 관계 계산, 참조 찾기, 지문, 통과 기록, 선언한 검사의 선택, `each: package` 계약의 CI 생성 거절. 좁혀지는 것은 카드 검사(`change` 단계)뿐이에요. 슬라이스 1과 2 동안 묶음, 단일 랜딩, land-sync, bare 실행은 기록이 있어도 모든 단계의 선언 검사를 `command`로 돌리고, `each: package` 검사는 패키지마다 한 번 돌려요. 참조 찾기 없이 기록 재사용만 랜딩하지 않아요. AC-1, 3~9, 12, 16, 18, 19.
2. **초기 설정** (REQ-2~4, 15, 16): 감지 제안, 확인 표, 다시 설정할 때의 차이, 약해진 계약 표시, 업데이트의 제안. AC-2, 11, 13의 설정 부분.
3. **랜딩과 릴리스** (REQ-13, 14, 17, 18, 21~25): 랜딩 경로별 단계, 전체 회귀, 랜딩 묶음의 기록 읽기, 안내 글, 시간과 놓친 실패의 기록. AC-10, 13의 나머지, 14, 17. 슬라이스 2가 NeXT에 있은 뒤에 랜딩하고, 전체 회귀와 랜딩의 기록 읽기는 같은 head에 담아요.
4. **실제 적용** (AC-15): 설치 뒤 프로젝트별로 계약을 제안하고 책임자가 확인해요. 문서 네 언어를 함께 고쳐요.

구현 메모

- 지문은 `git ls-tree`의 경로, 모드, 객체 id로 만들어요. 참조 찾기만 파일 내용을 읽어요. `git grep`으로 후보 커밋에서 `../`가 든 줄을 뽑아 파일 위치마다 풀고, 저장해 두는 캐시는 만들지 않아요. 심볼릭 링크는 트리의 mode 120000에서 따로 읽어요.
- 통과 기록에는 입력 목록(경로, 모드, 객체 id)도 적어서, 다시 돌 때 무엇이 달라졌는지 이름을 댈 수 있게 해요. 로그는 랜딩의 임시 워크트리가 아니라 HOME 저장소에 남겨요.
- 전체 실행 행은 실행마다 따로 남기고(지금 키는 `head:digest`라서 같은 요약은 한 번만 남아요), 모든 단계를 돌린 통과는 `pick: "full"`과 다른 표시를 써요. 계약이 있는 프로젝트는 그 표시만 전체 통과로 세요. 관문의 green은 세지 않아요.
- 기록을 읽을지는 실행 옵션으로 분명히 넘겨요. `delta`가 있는지로 추측하지 않아요. 의심 head를 찾는 실행도 `delta`를 써요.
- 랜딩의 비공개 워크트리에서도 레인과 같은 HOME 저장소의 기록을 찾는지 테스트해요.
- 통과 기록은 프로젝트의 HOME 저장소에 둬요. 워크트리를 옮기거나 지워도 남아요. 기록에는 검사 id, 패키지, 지문, head, 종료 코드, 걸린 시간, 로그 위치를 적어요.
- 테스트의 명령은 저장소 밖 로그에 한 줄을 쓰는 가짜 명령이에요. 실제로 몇 번 돌았는지를 그 줄 수로 확인해요.
- 단계마다 RED부터 써요. 가드 뮤턴트는 REQ-7, 10, 13, 14, 15, 23, 25, 26의 조건마다 하나씩이에요.

## Risks

- 선언하지 않은 파일을 읽는 테스트는 그 파일이 바뀌어도 돌지 않을 수 있어요. 어느 패키지 폴더에도 없는 파일은 모든 검사의 입력이고, 빠진 의존은 `also_reads`로 적게 하고, 전체 회귀가 잡으며, REQ-18의 숫자로 얼마나 자주 놓치는지 봐요.
- 루트 매니페스트나 lock 파일이 바뀌는 릴리스는 여전히 넓게 돌아요. 앞 후보와 같은 부분은 다시 돌지 않아요.
- 처음 한 번은 기록이 없어서 전체가 돌아요.
- 한 명령이 저장소 전체 테스트를 돌리는 프로젝트는 `each: package`나 `inputs`로 나누기 전에는 빨라지지 않아요. 초기 설정이 그 명령을 알려 줘요.
- 데이터베이스나 외부 서비스에 기대는 검사는 코드가 같아도 결과가 달라질 수 있어요. 제안은 그런 검사를 `evidence: never`로 두고, 사용자가 바꿔요.
- 예전 `moai`는 `structure`를 무시하고, `checks`에 새 칸이 있으면 프로필을 읽지 못해 선언한 검사를 돌리지 못해요. 계약은 설치한 버전이 새 키를 읽을 때만 제안해요.
- 참조 찾기가 찾지 못하는 것은 계산하거나 조각을 이어 붙인 경로(`join("..")`), 빌드 설정의 별칭, 선언 없이 패키지 이름으로 읽는 것, 저장소 루트 기준 경로, 환경 변수로 받는 경로, 실행 중에 여는 파일, 바이너리 파일 안의 글자예요. 놓친 실패는 다음 전체 실행까지 통합 브랜치에 남을 수 있어요. 그 사이 좁힌 랜딩의 head 수는 `full_set_every`보다 적어요.
- 환경 변수, `PATH`가 고르는 실행 파일, 무시된 설정 파일, 서브모듈의 실제 체크아웃, LFS 실파일은 지문에 없어요. 같은 지문이라도 결과가 다를 수 있어요.
- 카드 검사는 레인 워크트리의 설치 상태에 기대요. 조인 범위가 `shared` 경로나 루트 lock 파일(`bun.lock`, `bun.lockb`, `package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`)을 바꾸면 랜딩은 기록을 읽지 않아요. 그 밖의 방식으로 설치가 바뀌거나(`shared`에 없는 패키지 관리자 설정, 하위 폴더의 lock 파일, 다른 언어의 설치) 레인 설치가 자기 트리보다 낡으면, 낡은 설치의 통과를 랜딩이 쓸 수 있고 주기 전체 검사에서 잡혀요.
- 사용자가 직접 쓴 `land-gate.yml`의 green은 계약의 단계를 돌렸다는 증거가 아니에요. 옛 `moai`나 다른 명령을 돌렸을 수 있어요.
- `each: package` 계약은 CI를 생성하지 못해요. 이미 생성한 워크플로는 그대로 남아 루트에서 한 번 돌아요.
- 만드는 검사와 읽는 검사를 따로 적으면, 앞 검사가 `reused`일 때 산출물이 없어 뒤 검사가 실패하거나 남아 있는 예전 산출물로 통과해요.
- `nx affected`나 `--changed`처럼 git 이력을 읽는 `command`는 기준이 지문에 없어 헛통과할 수 있어요. `quick`에만 둬요.
- 작업 자리가 둘 이상이거나 자리를 쓰지 않는 실행은 같은 검사를 두 번 돌릴 수 있어요. 시간만 더 들어요.
- 주기 전체 실행은 랜딩 중에 `release`, `full` 단계 검사도 돌려요. 그 검사가 자격 증명이나 외부 서비스를 요구하면 랜딩이 막힐 수 있어요.
- GitHub 랜딩 관문이 있는 프로젝트의 전체 실행은 관문과 이 컴퓨터에서 두 번 돌아요.
- `../..`처럼 루트나 여러 패키지를 품은 폴더를 가리키는 참조가 하나만 있어도 그 검사는 전부를 입력으로 가져요. 출력의 `file:line`을 보고 고쳐요.
- 루트에 선언한 패키지가 여러 패키지에 의존하면, 그 패키지들이 바뀔 때마다 모든 검사가 돌아요. 초기 설정의 표에서 그 의존을 확인해요.
- 컴퓨터 문제로 전체 실행이 실패해도, 다음 전체 통과까지 묶음은 좁혀지지 않아요.
- GitHub 랜딩 관문이 답한 랜딩은 좁혀지지 않아요. `work_flow.land_gate: local`이거나, `land-gate.yml`이 없거나, 관문이 답하지 않으면 묶음의 좁힌 실행이 좁혀져요.

## Interview

- Q1: 매번 전체를 돌리는 문제를 어디서 고칠지 → A: ADK 소스에서, 프로젝트 초기 설정이 언어와 구조와 검사를 정하게 하고, 모든 언어와 프로젝트에서 되도록 다시 설계해요. 사용자 지시 2026-12-31.
- Q2: D-1부터 D-4까지의 기본값으로 진행할지 → A: 1판을 기본값 그대로 승인했어요("설계 승인", 2026-12-31 20:02).
- Q3: 검사 범위를 어디까지 좁힐지 → A: 랜딩까지, 이번 판. 전체 회귀를 함께 넣어요. 사용자 선택, 2027-01-02 03:11 기록.
- Q4: 적지 않은 의존을 어떻게 할지 → A: 개정판에 넣어요. 사용자 선택, 2027-01-02 03:11 기록.
- Q5: 2판 원고(D-13의 비용 포함)를 승인할까요? → A: 승인. 2027-01-02 사용자 승인, 리더 채팅.

## Decisions

D-1부터 D-4는 2026-12-31에 기본값으로 승인됐어요.

| Id | Decision | Options and default | Basis |
| --- | --- | --- | --- |
| D-1 | 배포 전에 무엇을 요구할지 | **A 모든 필수 검사가 지금 입력에 대한 통과 기록을 갖고, 최근 전체 회귀가 실패 상태가 아닐 것(기본값)** / B 배포마다 전체를 새로 실행 | B가 지금 배포가 밀리는 이유예요. A도 빠지는 검사는 없어요 |
| D-2 | 전체 회귀의 주기 | **A 랜딩 N번마다 한 번, 기존 `full_set_every` 값(기본값)** / B 하루 한 번 / C 직접 실행할 때만 | 이미 있는 설정이라 새 스케줄러가 필요 없어요 |
| D-3 | lock 파일이나 루트 설정이 바뀔 때 | **A 의존하는 검사를 모두 실행(기본값)** / B 바뀐 의존성을 쓰는 패키지만 | Nx의 기본도 A예요. B는 언어마다 lock 파일 해석이 필요해요 |
| D-4 | 기존 프로젝트 | **A 사용자가 계약을 확인할 때까지 지금 동작 유지(기본값)** / B 업데이트하면 바로 적용 | B는 잘못 감지한 구조로 검사가 줄 수 있어요 |
| D-5 | 언어별 선택 규칙 대신 입력 지문을 써요 | 설계 결정 | git 객체와 선언만 쓰므로 언어를 가리지 않아요 |
| D-6 | 새 명령 없이 `project-check`에 `--stage`를 더해요 | 설계 결정 | 로컬 검사와 카드 검사가 같은 목록을 써요 |
| D-7 | 적지 않은 참조를 찾으면 그 대상을 가진 패키지와 그 의존까지 입력에 더해요. 루트에 선언한 패키지는 주인으로 세지 않고 가리킨 경로만 더해요 | 설계 결정 | 파일 하나만 더하면 그 파일이 읽는 옆 파일을 놓쳐요. 루트 패키지를 더하면 저장소 전체가 들어와 좁히기가 없어져요 |
| D-8 | 랜딩에서 통과 기록으로 좁히는 것은 묶음의 좁힌 실행뿐이에요. 단일 랜딩, land-sync, 관문은 `landing` 단계까지 기록 없이 돌려요 | 설계 결정 | 평소 랜딩 경로이고, 나머지를 그대로 두면 바뀌는 곳이 작아요 |
| D-9 | 주기 전체 실행은 랜딩 묶음이 모든 단계의 검사를 이 컴퓨터에서 직접 돌려요. 관문이 있어도 돌려요 | 설계 결정 | 관문은 `landing` 단계까지만 돌려요. `each: package` 검사는 패키지 수만큼 돌아 지금의 루트 한 번과 비용이 다를 수 있어요 |
| D-10 | 묶음은 조인마다 새 워크트리에 설치해서 검사해요 | 설계 결정 | 옮긴 워크트리에는 앞 조인의 설치와 산출물이 남아요. 설치 시간이 더 들 수 있어요 |
| D-11 | 같은 검사의 동시 실행은 합치지 않고, 작업 자리를 기다린 뒤 기록을 다시 읽어요. 1판의 REQ-11, REQ-12를 빼요 | 설계 결정 | 결과를 나눠 쓰는 길이 하나 줄고, 남는 중복은 시간만 더 들어요 |
| D-12 | `each: package` 계약은 CI 생성을 거절해요 | 설계 결정 | 루트에서 한 번 도는 워크플로는 아무 말 없이 좁아져요 |
| D-13 | 루트에 선언한 패키지의 `depends_on`과 `also_reads`는 모든 검사의 입력이에요 | 설계 결정 | 루트 파일은 이미 모든 검사의 입력이라 그 파일이 기대는 것도 있어야 해요. `../` 없이 도구가 올려 찾는 루트 설정도 덮어요. 대신 그 의존이 많으면 좁혀지는 폭이 줄어요 |

## Result

### 슬라이스 1 (C-762)

확인한 head `698c0e2a13cb1a822a9d92af88ae009c6444089b`(macOS, 로컬, heavy slot 안). 아래 AC의 verify 명령을 적힌 그대로 돌려 모두 exit 0이었어요. 제출하는 head의 GitHub 카드 검사 결과는 카드 노트와 READY 노트에 적어요.

| AC | 결과 | 돌린 테스트 | 범위와 주석 |
| --- | --- | --- | --- |
| AC-1 | met | 5 passed | 계약 형식과 거절 |
| AC-3 | met | 3 passed | `affected_*` |
| AC-4 | met | 1 passed | "직접 적은 패키지"는 `languages`를 적지 않은 패키지로 봤어요 |
| AC-5 | met | 5 passed | `widen_*` |
| AC-6 | 일부 met | 1 passed | 바뀐 것만 도는 것은 확인했어요. 픽스처의 검사는 모두 `change` 단계예요. release 단계 검사까지의 확인은 `project-check --stage`가 생기는 슬라이스 3에서 해야 해요(`not_run`) |
| AC-7 | met | 7 passed | `records_*`. 중단은 실행 중인 `moai`를 끊어서 확인했어요. 선언한 검사에는 시간 제한이 없어서, 시간 초과는 명령이 스스로 실패로 끝나는 경로와 같아요(따로 테스트하지 않았어요) |
| AC-8 | met | 1 passed | "missing"은 명령이 없는 검사(종료 127)로 읽고 `not_run`으로 적어요. REQ-9의 단어가 넷뿐이라 "unstarted"도 `not_run`이에요 |
| AC-9 | met | 1 passed | `slot_wait_*` |
| AC-12 | met | 35 passed | `check_affected_non_rust`, `project_check_cli`, `project_check_lib`는 고치지 않았어요 |
| AC-16 | met | 10 passed | `references_*` |
| AC-18 | met | 2 passed | bare 실행과 `--full`은 실제로 돌렸어요. 단일 랜딩, land-sync, 묶음은 실제 랜딩을 돌리지 않았어요(`not_run`). 이 경로들이 `Pick::Full`로 부르고(`src/card/land/batch.rs`), 그 선택과 좁힌(delta) 선택이 모두 "전부 실행"이 되는 것을 `contract_run` 테스트로 확인했어요 |
| AC-19 | met | 2 passed | `ci_plan_*` |

가드 뮤턴트 20개는 baseline이 통과한 뒤에 하나씩 돌렸고, 모두 테스트가 실패했어요(exit 100).

#### 설계 문장보다 더한 것 (모두 더 넓게 돌리는 쪽)

- 커밋 밖을 가리키는 심볼릭 링크, 심볼릭 링크 뒤의 `..`, 서브모듈이 입력에 있으면 검사를 돌리고 통과 기록을 남기지 않아요(REQ-20을 넓게 읽었어요).
- 확장자를 뺐거나 빌드 결과의 확장자로 적은 참조는 같은 이름의 추적 파일을 더해요. 같은 이름의 파일이 없으면 아무것도 더하지 않아요(AC-16).
- `git grep`은 `-a`로 돌려요. `.gitattributes`가 파일을 검색에서 빼지 못해요. "바이너리 파일 안의 글자"라는 한계는 이만큼 줄어요.
- 검사의 `command`와 `quick` 안의 `../`도 명령이 도는 폴더 기준으로 풀어 입력에 더해요.
- 검사를 시작하기 전에 같은 입력의 저장된 기록을 지워요. 커밋하지 않은 입력에서 실패해도 이전 PASS가 남지 않아요(REQ-10).

#### 구현 결정과 설계 밖 변경

- 계약의 검사 필드는 새 타입 `DeclaredCheck`에 두고 `CheckEntry`는 그대로 뒀어요(AC-12의 기존 테스트를 고치지 않기 위해서예요).
- `no_effect` 등의 glob은 루트 기준 `worktree_include::glob_match`를 따라요.
- 통과 기록은 HOME에 등록된 프로젝트 폴더가 있을 때만 남아요.
- `tests/home_write_scan.rs`에 한 줄을 더했어요. SPEC의 쓰기 목록에 없는 파일이에요.

#### 확인하지 않은 것

- Windows: 계약 테스트는 `cfg(unix)`라 `not_run`이에요.
- 실제 랜딩 경로의 종단 실행(위 AC-18).
- 계산하거나 이어 붙인 경로, 빌드 별칭, 패키지 이름으로 읽는 것은 설계의 한계 그대로예요.
