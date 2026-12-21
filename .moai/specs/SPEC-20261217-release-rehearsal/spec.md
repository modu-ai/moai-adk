---
id: SPEC-20261217-release-rehearsal
title: "릴리스 리허설과 p0 빠른 경로: 게시 없이 candidate 브랜치에서 릴리스 체크·빌드를 돌리고, 릴리스 차단 수정은 그 한 번을 랜딩 게이트로 인정"
status: approved
revision: 2
created: 2026-12-17
branch: spec/release-rehearsal-20261217
approval: {by: user, at: 2026-12-18, basis: "사용자 선택(리더 결정 노트 15683, 2026-12-18 01:32 KST): 리허설·릴리스 Windows에 rest 추가 — 개정 2 승인 기록은 노트 15684(head 8dd3e0efeac4ed5ec4c26fb45178b98991af0c27)", digest: "sha256:7c30bdc7f3b54a6e2bc0a4079b7566491d46e903b90e40cc7b5156feca8665f2"}
---

# 릴리스 리허설과 p0 빠른 경로: 게시 없이 candidate 브랜치에서 릴리스 체크·빌드를 돌리고, 릴리스 차단 수정은 그 한 번을 랜딩 게이트로 인정

## Intent

사용자 지시(2026-12-17, "NeXT 워크플로우를 개선, 전체 로직을 분석해서 문제 해결"; 방향 승인 같은 날 20:5x KST)에 따라, 오늘 릴리스에서 드러난 흐름 결함 세 가지를 한 번에 풀어요. 실측 원자료는 `target/leader/ci-speed/`(jobs-50014984519.json, jobs-50033511508.json)이고 2026-12-17 20:5x KST에 읽었어요.

(a) 릴리스 빌드 단계와 macOS 테스트가 `release/**` 푸시에서 처음 실행돼요. run 50014984519는 Linux build 잡이 `cargo-zigbuild (pinned)` 단계에서 죽어 `Build`부터 `upload-artifact`까지 8단계가 건너뛰어졌고(C-1135), macOS check p2of3의 `Check set`과 `Tests ran`도 실패했어요. 수정 뒤 run 50033511508은 같은 Linux 잡이 `glibc version ceiling` 단계에서 죽어 뒤 6단계(`baseline container run`, 버전·태그 확인, 두 아카이브와 업로드)가 건너뛰어졌어요(C-1138). 이 두 단계는 앞 단계의 결과가 아니라 바이너리만 읽는데도 한 줄 `run:`의 순서 때문에 가려졌어요. macOS check는 이번에 p3of3에서 실패했어요(C-1137). 즉 결함이 run 하나에 하나씩 드러났고, 한 번 확인하는 데 릴리스 브랜치 푸시 한 번(체크 세 OS)이 들었어요.

(b) 랜딩 게이트(`land-gate.yml`)는 Linux에서 `moai check affected <tip>..<join>`만, Windows에서 저장소 체크 세트만 돌려서 릴리스 전체 세트(macOS 테스트, Linux 빌드의 glibc 확인과 컨테이너 실행)의 실패를 놓쳤어요(C-1136, C-1135·C-1138·C-1137이 랜딩을 통과한 이유).

(c) 수정 하나가 카드 체크(`candidate.yml`) → 랜딩 게이트(`land-gate.yml`) → 릴리스 CI(`release.yml`)를 따로 세 번 기다렸어요.

이 SPEC은 릴리스 세트를 게시 없이 candidate 브랜치에서 미리 돌리는 **리허설**과, 릴리스를 막는 p0 수정에 한해 그 한 번을 랜딩 게이트 답으로 인정하는 **빠른 경로**를 만들고, 릴리스 빌드를 독립 잡으로 나눠 한 run에 독립 결함이 같이 보이게 해요.

### 확인한 사실 (읽은 것과 읽지 않은 것)

- `release.yml`(799줄, 2026-12-17 20:5x KST 읽음)은 이미 아무것도 게시하지 않아요: 최상위와 모든 잡이 `permissions: contents: read`이고, 태그·릴리스·API 호출·비밀이 없고, 아카이브는 워크플로 아티팩트로만 남아요. 그래서 리허설의 "게시 차단"은 새 장치가 아니라 같은 제약을 새 파일에 그대로 지키는 일이에요. 번호 매기기는 plan 잡이 태그 목록을 읽어 계산할 뿐 태그를 만들지 않아요.
- `release.yml`의 plan 잡은 두 가지를 요구해요: 브랜치 이름이 `release/v{head}.{yearweek}.{n}`이고 그 이름이 계산된 버전과 같을 것, 푸시된 커밋이 원격 NeXT의 조상일 것. 랜딩 전 조인에는 둘 다 성립하지 않아요. 그래서 리허설을 같은 plan에 억지로 끼우지 않고 별도 workflow 파일로 둬요.
- 릴리스 `ci` 집계 잡은 `needs`에 plan·세 check·build·v3-checksums·docs-site를 두고 `!cancelled()`로 돌아요. 규칙 26791615의 필수 체크 `ci`는 PR head 커밋의 체크 런 이름으로 읽어요. 리허설에 `ci`라는 이름의 잡이 있거나 `if`로 건너뛴 `ci` 잡이 있으면 같은 커밋 SHA에 `ci` 체크 런이 생겨서, 그 커밋이 나중에 릴리스 PR의 head가 될 때 필수 체크가 어느 런을 읽는지 보장할 수 없어요. GitHub가 건너뛴 체크 런을 통과로 치는지와 같은 이름의 여러 런 중 어느 것을 읽는지는 읽지 못했어요(not_run). 그래서 설계로 피해요: 리허설의 어떤 잡도 `ci`라는 이름이 아니고, 집계 잡 이름은 `rehearsal`이에요.
- `candidate.yml`은 `candidate/**`에서 `!candidate/land-**`만 빼요. `candidate/release-dry-**`를 그대로 두면 카드 체크가 이름을 `<card>-<head12>-from-<base12>`로 읽으려다 실패하니 같은 방식의 제외 한 줄이 필요해요. `land-gate.yml`은 `candidate/land-**`만 받아서 겹치지 않아요.
- `candidate-target.yml`은 `workflow_call`로 이미 재사용돼요(release.yml의 세 check, land-gate.yml의 Windows). 반면 `release.yml`의 `build` 잡(약 330줄)과 land-gate.yml의 `linux` 잡은 인라인이에요.
- 랜딩 게이트와 릴리스 체크 세트의 차이(읽은 것): 랜딩 게이트 Linux는 `moai check affected <tip>..<join>`(diff_check, fmt, ledger, clippy, windows_clippy, test + `scans=listed:19`)이고, `candidate-target.yml`은 `tools/local_check.sh`의 nextest 전체(+doctest) / clippy / rustfmt / `git diff --check` / smoke예요. `check affected`의 `ledger` 단계는 장부에 적힌 테스트 이름을 실행하는 것이라(`src/check_fast.rs`) 전체 nextest가 덮어요. 덮지 못하는 것은 `windows_clippy`(C-1138 READY의 체크 결과도 `not_run`)와 `repo_scans.json`의 Python 줄이에요. 그러므로 "릴리스 세트는 랜딩 게이트의 상위 집합"은 지금 사실이 아니에요. 이 SPEC은 리허설에 랜딩 게이트 Linux 잡을 **그대로 포함**시켜(REQ-4) 상위 집합이 구성으로 성립하게 해요.
- 리허설이 Windows `rest` 레그를 가져야 하는 이유(리더 결정 노트 15683, 사용자 선택 2026-12-18): 랜딩 게이트의 Windows 잡은 `candidate-target.yml`을 legs `p1of2`·`p2of2`·`rest`로 호출하고(C-1139, NeXT `4d69cc9a04`), `rest`가 Windows 네이티브 clippy `-D warnings`·rustfmt·diff check를 돌려요. 리허설의 Windows는 `p1of2`·`p2of2`뿐이었으므로 p0 빠른 경로가 켜지면 그 세 가지 없이 랜딩돼요(게이트 약화). 그래서 리허설과 `release.yml`(REQ-3의 같은 세트)의 Windows legs를 `p1of2`·`p2of2`·`rest`로 해요(REQ-26). REQ-4의 "리허설은 랜딩 게이트의 모든 잡을 가진다"는 Linux 와이드 체크(`land-gate-linux.yml`)와 Windows 체크(같은 호출, 같은 legs)를 함께 덮어요.
- 읽지 못한 것: macOS 동시 실행 한도 5개와 7일 미사용 캐시 삭제는 C-1139 카드의 원문 설명으로만 알고, 공식 문서를 이 SPEC에서 읽지 않았어요(not_run). C-1139가 그 근거를 가져요.

### 알려진 한계 (이 SPEC이 못 하는 것)

잡을 나눠도 바이너리 앞단의 결함은 바이너리를 읽는 잡을 가려요. C-1135(zig·cargo-zigbuild 설치)는 컴파일 앞이라, 그 결함이 있는 커밋에서는 glibc 확인·컨테이너 실행·아카이브가 같은 run에서도 건너뛰어져요. 독립해서 같이 보이게 되는 것은 (i) macOS·Windows·Linux 체크의 테스트 실패, (ii) 바이너리를 읽는 glibc 확인·컨테이너 실행·버전 확인·두 아카이브예요. 리허설이 바꾸는 것은 "한 run에 다 보임"만이 아니라 "릴리스 푸시 전에, 누구든, 게시 부담 없이 돌릴 수 있음"이에요. 카드 기준 3("세 결함이 한 run에서 모두 실패로 보임")은 이 한계 때문에 C-1135 단독으로는 성립하지 않아요: AC-9가 이를 그대로 적어요.

## Docs

릴리스를 자르기 전과 릴리스 흐름·설치 스크립트를 바꾸는 카드에서, 푸시 한 번으로 릴리스의 체크·빌드 전체를 미리 돌려볼 수 있어요. 게시·태그·번호 소비는 없어요.

```
moai card ci-check <card> --generation <g> --rehearsal
# candidate/release-dry-<head12> 푸시 → release-rehearsal.yml 실행 → 요약을 target/rehearsal-<head12>/summary.txt 로 받음 → 브랜치 삭제
```

- 이름 형식: `candidate/release-dry-<join12>` (릴리스 세트만), `candidate/release-dry-<join12>-on-<tip12>` (릴리스 세트 + 랜딩 게이트 Linux 잡).
- 누가 통과해야 하나: 아래 `Requirements`의 목록 경로를 바꾸는 카드(READY 노트의 `rehearsal:` 줄), 그리고 릴리스 브랜치를 푸시하기 직전의 NeXT 팁. 팁의 리허설이 초록이어도 릴리스 푸시의 run은 줄지 않고 그대로 전체로 돌아요.
- p0 빠른 경로: `work_flow.p0_fast_path: rehearsal`(기본 `off`)일 때 리더가 p0 카드의 헤드를 `--p0-rehearsal`로 랜딩하면, 조인에 대한 초록 리허설이 랜딩 게이트 답이 돼요(조건은 REQ-16~21). 리뷰 규칙은 그대로예요.

### 바뀌는 흐름 문서 (승인 뒤 구현 범위에 더해요)

CLAUDE.md는 현재 125줄이고 새 문구를 더해도 200줄 아래예요. 본문(영어)은 아래 초안이고, 구현은 이 초안을 다듬어 반영해요.

| 파일 | 바뀌는 문단 | 바뀌는 점 |
| --- | --- | --- |
| `CLAUDE.md` | Flow 5 (Submit) | READY 노트에 `rehearsal:` 줄 (REQ-15) |
| `CLAUDE.md` | Flow 7 (Landing) | p0 빠른 경로 한 문장 (REQ-16~22) |
| `CLAUDE.md` | Flow 8 (Release) | 리허설 푸시가 `release/**`와 `candidate/land-**` 사이에 있는 세 번째 Actions 실행이라는 문장, 릴리스 직전 팁의 리허설 (REQ-14·REQ-23) |
| `CLAUDE.md` | Verify (첫 항목) | `check affected --card` 옆에 `ci-check --rehearsal`을 한 줄로 |
| `skills/moai/references/flows/next-flow.md` | Landing | OS check 항목 옆에 리허설 항목, p0 빠른 경로 항목 |
| `skills/moai/references/flows/landing-release.md` | `## Landing`, `## CI evidence of the release pull request` | 랜딩 게이트 답의 두 원천(land-gate, p0 리허설), 리허설 런은 릴리스 PR의 CI 증거가 아님 |

새 문구 초안 (영어, 지시 파일 규칙):

- CLAUDE.md Flow 5 (end of the sentence on the READY note): "A card whose head changes a release-set path (`.github/workflows/release*.yml`, `candidate-target.yml`, `land-gate*.yml`, `install/**`, `rust-toolchain.toml`, `HEADVER`) adds one `rehearsal: <run id> head=<40hex> <result>` line from `moai card ci-check <card> --generation <g> --rehearsal`; a missing line is a gap line (observe first, `enforce` by a recorded decision)."
- CLAUDE.md Flow 7 (after the land-gate sentence): "With `work_flow.p0_fast_path: rehearsal` the leader may land one p0 head with `--p0-rehearsal`: a green rehearsal run of exactly that join, named `candidate/release-dry-<join12>-on-<tip12>` with the current tip, takes the place of the land-gate run; any other case, and every review rule, stays as above."
- CLAUDE.md Flow 8 (replace "GitHub Actions runs only for a release"): "GitHub Actions runs for a release, a rehearsal (`candidate/release-dry-**`, `release-rehearsal.yml`, the same check and build jobs without numbering or a gate named `ci`, `SPEC-20261217-release-rehearsal`), a card check and a land gate; before pushing `release/…` the leader reads a green rehearsal of the NeXT tip and confirms no run of `release.yml` or `release-rehearsal.yml` is queued or running (macOS allows five concurrent jobs), and the release run still runs in full."
- CLAUDE.md Verify (first bullet): "`check affected --card` stays the READY check; for a release-set path add `moai card ci-check <card> --generation <g> --rehearsal`."
- next-flow.md Landing (new bullet after "OS check"): "Rehearsal: for a card that changes a release-set path, `moai card ci-check <card> --generation <g> --rehearsal` runs the three-OS check and the release build jobs without publishing; its run id and per-job result go in the READY note. `UNKNOWN` is no pass."
- next-flow.md Landing (new bullet): "P0 fast path (`work_flow.p0_fast_path: rehearsal`, default `off`): one p0 head only, the rehearsal on the join itself with the current tip, every job `success`, mode `full`; review, verdict, weakened-test scan, SPEC and criteria checks and the compare-and-swap are unchanged."
- landing-release.md `## Landing`: "The gate answer of a join comes from `land-gate.yml` or, for one p0 head under `work_flow.p0_fast_path: rehearsal`, from a rehearsal run of that join; both fall back to the local wide check when GitHub gives no answer."
- landing-release.md `## CI evidence of the release pull request`: "A rehearsal run is evidence of its own commit only: it posts no `ci` check, so the release pull request still needs the `ci` of its `release/…` push."

## Non-goals

- 릴리스 run을 리허설 초록이 있을 때 건너뛰거나 줄이는 일: 이 SPEC은 릴리스 `ci`의 의미를 바꾸지 않아요. 같은 커밋에서 같은 체크를 두 번 돌리지 않는 최적화는 근거가 쌓인 뒤 따로 해요.
- 리허설이 게시·태그·릴리스·번호 소비·`ci` 체크를 만드는 일.
- 카드 체크(`candidate.yml`)·릴리스 `plan`·`docs` 모드 판정·HeadVer 번호 규칙·릴리스 브랜치 이름 규칙의 변경.
- 캐시, macOS 분할 수, 랜딩 게이트의 Windows 분할, Docker 테스트 분리: C-1139 소유예요(릴리스·리허설 Windows의 `rest` 레그는 이 SPEC의 REQ-26)(아래 "C-1139와의 경계").
- 리뷰·verdict·분류(triage) 규칙, 규칙 26791615(브랜치 보호)의 변경.
- 모든 카드에 리허설을 요구하는 일: 릴리스 세트 경로를 바꾸는 카드와 릴리스 직전 팁만이에요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a branch named `candidate/release-dry-<join12>` or `candidate/release-dry-<join12>-on-<tip12>` is pushed, the workflow `release-rehearsal.yml` shall run the plan, the three-OS check, the release build and the build verification jobs on the pushed commit. · failure: none — a wrong name is REQ-2 and a red job is REQ-9
- REQ-2 (REQ-1): IF the branch name carries no 12 lowercase hex characters equal to the first 12 of the pushed commit, or its `-on-` part names no ancestor of that commit, THEN the plan job shall fail before any check or build job starts.
- REQ-3: The rehearsal shall run the same three-OS check calls (`candidate-target.yml` with the legs `release.yml` passes) and the same release build (`release-build.yml`) that `release.yml` runs, so the two workflows cannot differ in a step or an input.
- REQ-4: When the branch name carries `-on-<tip12>`, the rehearsal shall also run the Linux wide check `moai check affected <tip>..<join>` through the reusable `land-gate-linux.yml` that `land-gate.yml` calls for its Linux job, so the rehearsal holds every job of a land-gate run. · failure: none — a red job is REQ-9
- REQ-5: The rehearsal shall compute the version the commit would carry as a release (HEADVER, one clock reading, the next free serial) without creating a tag, pass it to the build as `MOAI_RELEASE_VERSION` and prefix every artifact name with `rehearsal-`.
- REQ-6: The workflow `release-rehearsal.yml` shall run on `push` to `candidate/release-dry-**` only, keep `permissions: contents: read` at the top and on every job, read no secret, call no write API, create no tag, release or branch, set no `concurrency`, pin every `uses` to a full commit SHA and put no `${{ }}` inside a `run:` script.
- REQ-7: The workflow `release-rehearsal.yml` shall name no job `ci`; its one aggregate job is named `rehearsal`.
- REQ-8: The workflow `candidate.yml` shall not start for a branch under `candidate/release-dry-`, while `land-gate.yml` keeps its one trigger `candidate/land-**`.
- REQ-9: When the jobs of a rehearsal have ended, the aggregate job `rehearsal` shall succeed only when every job ended as the plan's mode expects and fail otherwise, with the rule of the `ci` aggregate of `release.yml`. · failure: none — failing is its behavior
- REQ-10: The release build of each target shall be split into `build` (compile and upload the binary), and the jobs `glibc-ceiling` and `baseline-container` (Linux), `binary-version`, `v3-archive` and `installer-archive` (every target), each of which reads the uploaded binary and lists only `plan` and `build` in `needs`.
- REQ-11: When `build` of a target succeeded, the jobs of REQ-10 for that target shall start whatever the other verification jobs ended with. · failure: none — a failed `build` skips them, which is their one real dependency
- REQ-12: The `ci` aggregate of `release.yml` shall list every job of REQ-10 in its `needs` and expect `success` from each in mode `full`, with its verdict otherwise unchanged.
- REQ-13: When `moai card ci-check <card> --generation <g> --rehearsal` runs, the command shall push HEAD to `candidate/release-dry-<head12>`, wait for the run of that head, download its summary to `target/rehearsal-<head12>/summary.txt` with the result of every job, and delete the pushed branch when the run ends.
- REQ-14 (REQ-13): IF the push is refused, origin is no github.com remote, the join tree has no `release-rehearsal.yml`, no run appears within 90 seconds, the run source cannot be reached or the wait passes its timeout, THEN the command shall print `rehearsal: UNKNOWN <reason>`, exit non-zero and run no local substitute.
- REQ-15: When a card's head changes a path of the release set (`.github/workflows/release*.yml`, `candidate-target.yml`, `land-gate*.yml`, `install/**`, `rust-toolchain.toml`, `HEADVER`), `moai card submit` shall name a missing `rehearsal: <run id> head=<40hex> <result>` line as a gap line of the READY note, in `observe` mode (recorded, not refused) until a recorded decision switches it to `enforce`. · failure: none — observe mode refuses nothing
- REQ-16: When the leader lands one p0 head with `moai card land <card> --head <40hex> --by leader --p0-rehearsal` and `work_flow.p0_fast_path` is `rehearsal`, the landing shall take a green rehearsal run of the join as the gate answer in place of pushing `candidate/land-<join12>-on-<tip12>`.
- REQ-17 (REQ-16): IF the run is not on the join commit itself (full 40-hex), or its branch name has no `-on-<tip12>` equal to the current tip of the integration branch, or the current tip has moved since the join was made, THEN the landing shall run the ordinary land gate instead of using the run.
- REQ-18 (REQ-16): IF any job of the run (plan, any leg of the three checks, the Linux wide check, any job of REQ-10, the aggregate `rehearsal`) is not `success`, is missing, was skipped, cancelled or timed out, or the plan's mode was `docs`, THEN the landing shall run the ordinary land gate instead of using the run.
- REQ-19 (REQ-16): IF the join holds more than one head, or the head's card is not p0, or `work_flow.p0_fast_path` is `off`, THEN the landing shall run the ordinary land gate.
- REQ-20 (REQ-16): IF the run source gives no answer, THEN the landing shall follow the fallback of the land gate (the local wide check) and never treat the missing answer as green.
- REQ-21: The fast path shall change only the source of the gate answer, while the independent verdict of tier 2, the weakened-test scan, the SPEC check, the criteria check, `stale_base` and the compare-and-swap run as without it.
- REQ-22: The profile key `work_flow.p0_fast_path` shall default to `off`, so the fast path does not run until the leader sets it to `rehearsal`.
- REQ-23: The text of the flow documents named in the Docs table shall carry the changed paragraphs, while no other flow text contradicts them and `CLAUDE.md` stays under 200 lines.
- REQ-24: When `moai card ci-check <card> --generation <g> --rehearsal` is about to push, the command shall read the queued and in-progress runs of `release.yml` and `release-rehearsal.yml` and refuse to push while any exists, naming the run. · failure: none — a refusal pushes nothing and the failed read is REQ-25
- REQ-25 (REQ-24): IF the list of runs cannot be read, THEN the command shall print `rehearsal: UNKNOWN <reason>` and push nothing.
- REQ-26: The check call for Windows in `release.yml` and in `release-rehearsal.yml` shall pass the legs `["p1of2","p2of2","rest"]`, so the `rest` leg runs the Windows native clippy with `-D warnings`, rustfmt and the diff check on every release and rehearsal run, as the Windows job of the land gate does. · failure: none — a red leg is REQ-9

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-5, REQ-6, REQ-7, REQ-8): the workflow files keep the trigger, the permissions, the pins and the names above, and `candidate.yml` excludes the rehearsal prefix · verify: `cargo test --locked --offline --test card github_workflow_rules`
- AC-2 (REQ-3, REQ-4, REQ-10, REQ-11, REQ-12): `release.yml` and `release-rehearsal.yml` call the same reusable files with the same inputs, the rehearsal holds every job a land-gate run holds, and the `needs` of the jobs of REQ-10 are exactly `plan` and `build` · verify: `cargo test --locked --offline --test card release_rehearsal_workflow`
- AC-3 (REQ-9, REQ-12): the aggregate rule of `rehearsal` and `ci` is the same script over the same job list, and a mutant that drops one job from `needs` fails the test · verify: `cargo test --locked --offline --test card release_rehearsal_aggregate`
- AC-4 (REQ-13, REQ-14): with a stand-in run source the command pushes, reads, downloads and deletes the branch on green, red and abandoned runs, and prints `UNKNOWN` without a substitute in each unanswered case · verify: `cargo test --locked --offline --test card card_rehearsal_cli`
- AC-5 (REQ-15): a head that changes a release-set path without the `rehearsal:` line gets the gap line in `observe` mode and is not refused · verify: `cargo test --locked --offline --lib card_rehearsal_ready_gap`
- AC-6 (REQ-16, REQ-17, REQ-18, REQ-19, REQ-20): with a stand-in run source, a green run on the join lands one p0 head through the fast path, and each refusal case (wrong commit, moved tip, a job not `success`, mode `docs`, two heads, not p0, switch `off`, no answer) runs the ordinary land gate · verify: `cargo test --locked --offline --test card card_land_p0_fast_path`
- AC-7 (REQ-21, REQ-22): with the fast path on, a tier 2 head without an independent PASS and a head with a weakened test are still refused, and a fresh profile holds `p0_fast_path: off` · verify: `cargo test --locked --offline --test card card_land_p0_fast_path_rules`
- AC-8 (REQ-23): the changed paragraphs are in the six places, `CLAUDE.md` is under 200 lines and the other flow texts name no second path to the land gate · verify: `cargo test --locked --offline --test card release_rehearsal_docs`
- AC-11 (REQ-24, REQ-25): with a stand-in run source that lists one in-progress run of `release.yml`, one queued run of `release-rehearsal.yml`, none, and an unreadable list, the command pushes only in the "none" case and names the run in the refusals · verify: `cargo test --locked --offline --test card card_rehearsal_busy`
- AC-9 (REQ-1, REQ-3, REQ-9, REQ-10, REQ-11): one real rehearsal on GitHub of a throwaway commit that reintroduces the glibc compare defect (C-1138 before its fix), the baseline-container defect and a failing macOS test shows all three as failing jobs in the same run, `rehearsal` ends `failure`, and the tag and release lists are identical before and after · verify: manual: the leader pushes the branch after the implementation lands, reads `gh run view` and `git ls-remote --tags` and `gh release list` before and after, and writes the run id in the Result. Limit: a defect upstream of the binary (the zig setup of C-1135) still hides the jobs that read the binary; the Result says so.
- AC-10 (REQ-4, REQ-16): one real rehearsal of a join with `-on-<tip12>` runs the Linux wide check job of a land-gate run and its summary has the same step labels as a land-gate summary · verify: manual: the leader compares `summary.txt` of both runs and writes the result in the Result
- AC-12 (REQ-26): the Windows check call of `release.yml` and of `release-rehearsal.yml` passes exactly `["p1of2","p2of2","rest"]`, and a mutant that drops `rest` from the rehearsal fails the test · verify: `cargo test --locked --offline --test card release_rehearsal_workflow`

## Scope

- write (after approval; this draft writes only `.moai/specs`): `.github/workflows/release-rehearsal.yml` (new), `.github/workflows/release-build.yml` (new, the split build), `.github/workflows/land-gate-linux.yml` (new, the Linux job extracted), `.github/workflows/release.yml` (build jobs call `release-build.yml`; `needs` of `ci`), `.github/workflows/land-gate.yml` (its Linux job calls `land-gate-linux.yml`), `.github/workflows/candidate.yml` (one exclusion line), `src/card/ci_check.rs`, `src/card/land.rs`, `src/card/land/ci_gate.rs`, `src/card/submit.rs`, `src/profile.rs` (shared, through `card line-lease`), `tests/card/github_workflow_rules.rs`, `tests/card/release_rehearsal_workflow.rs` (new), `tests/card/release_rehearsal_aggregate.rs` (new), `tests/card/card_rehearsal_cli.rs` (new), `tests/card/card_rehearsal_busy.rs` (new), `tests/card/card_land_p0_fast_path.rs` (new), `tests/card/release_rehearsal_docs.rs` (new), `tests/release_branch_version.rs`, `tests/release_ci_v4.rs`, `tests/card/release_glibc_baseline.rs` (the pins follow the moved steps), `CLAUDE.md`, `skills/moai/references/flows/next-flow.md`, `skills/moai/references/flows/landing-release.md`
- read-only: `.github/workflows/candidate-target.yml`, `.github/workflows/cache-warm.yml`, `tools/local_check.sh`, `docs/decisions-2026-11-08.md`
- forbidden: branch protection and rulesets (26791615), the trigger, `plan` and the numbering of `release.yml`, any job named `ci` outside `release.yml`, any step that publishes, tags or pushes, `.moai/project.yaml` beyond the one profile key, the cache steps and leg counts C-1139 owns

### C-1139와의 경계

C-1139(CI 속도 1차)와 이 SPEC은 `release.yml`과 `land-gate.yml`을 같이 만져요. 경계는 이래요.

| 파일 | C-1139 소유 | C-1140(이 SPEC) 소유 |
| --- | --- | --- |
| `release.yml` | `Dependency cache` 복원 단계, check `legs:` 값(macOS 3→4), Docker 테스트 분리 | `build` 잡을 `release-build.yml` 호출로 바꾸기, `ci` `needs`, Windows check `legs:`에 `rest`(REQ-26) |
| `land-gate.yml` | Windows legs 1→2, `Dependency cache` 복원 | `linux` 잡을 `land-gate-linux.yml` 호출로 바꾸기 |
| `cache-warm.yml` | 전부 | 읽기 전용 |
| `candidate-target.yml` | 캐시·분할 | 읽기 전용(호출만) |

순서: C-1139의 헤드가 먼저 랜딩해요(변경이 작고 한 곳에 몰려요). 이 SPEC의 구현은 그 팁 위에서 시작하고, `build` 잡을 새 파일로 옮길 때 C-1139가 더한 캐시 복원 단계를 글자 그대로 가져가요. 두 카드가 같은 팁 위에서 동시에 열려 있으면 먼저 랜딩한 쪽에 두 번째가 한 번 조인해요(CLAUDE.md Flow 7). 리허설 런도 캐시를 복원하되 저장하지 않아요(`save-if: false`, C-1139와 같은 방식).

## Plan

1. (승인 뒤) 팁에서 `release-build.yml`로 `build` 잡을 옮기며 단계를 REQ-10의 잡으로 나눠요. 단계 본문은 한 글자도 바꾸지 않고 `needs`와 아티팩트 주고받기만 더해요. `release.yml`은 호출만 하고 `ci`의 `needs`를 늘려요. 이 단계만으로 한 run에 독립 결함이 같이 보여요(리허설 없이도 가치가 있어요).
2. `land-gate-linux.yml`을 `land-gate.yml`의 `linux` 잡에서 뽑아내요.
3. `release-rehearsal.yml`(plan, 세 check, 분할 build, 선택적 Linux wide check, 집계 `rehearsal`)과 `candidate.yml` 제외 한 줄을 더해요.
4. `moai card ci-check --rehearsal`, `moai card submit`의 `rehearsal:` 줄(observe), 프로필 키를 더해요.
5. `moai card land --p0-rehearsal`을 더하되 기본 `off`로 둬요.
6. 문서 여섯 곳을 고쳐요. 이 단계가 CLAUDE.md 줄 수를 다시 재요.
7. 실제 리허설 run 두 번(AC-9, AC-10)을 리더가 돌려 Result에 적어요.

## Risks

- 러너 분: 리허설 한 번은 릴리스 run 하나만큼 들어요(체크 세 OS + 빌드 세 개). 요구가 릴리스 세트 경로와 릴리스 직전 팁으로 한정돼요. 모든 카드로 번지는지는 READY 노트의 `rehearsal:` 줄 수로 알아요.
- macOS 동시 실행 한도: GitHub의 한도는 "Maximum concurrent macOS jobs: 5"(Free·Pro·Team, Enterprise는 50)이고 C-1139 SPEC이 2026-12-17 20:49 KST에 읽었어요(이 SPEC은 직접 읽지 않았어요). C-1139의 macOS 4레그와 `build` 잡이 릴리스 run 하나의 macOS 슬롯 다섯 개를 다 써요. 리허설도 같은 macOS 레그를 돌리므로 리허설과 릴리스(또는 리허설 둘)가 동시에 돌면 열 슬롯이 필요하고, 뒤 run의 macOS 잡이 줄을 서요(이전 run 49792384306에서 44분 대기가 있었다고 리더가 전했어요). 실패가 아니라 대기라서 결과는 맞지만 리허설의 목적(빠른 확인)이 사라져요. 규칙: 리허설과 릴리스, 리허설과 리허설을 동시에 돌리지 않아요(REQ-24, REQ-25). `concurrency` 그룹은 쓰지 않아요: `release.yml`의 규칙 "concurrency 없음: 새 run이 옛 run을 취소하지 않는다"를 테스트가 핀으로 지키고, 그룹 안에서 줄 선 run을 GitHub가 어떻게 다루는지(대기 중 run을 교체·취소하는지)는 읽지 못했어요(not_run). 카드 체크의 macOS(`candidate-os.yml`)와 `warm` macOS 잡이 같은 시간에 겹치는 것은 C-1139의 완화(조용한 시간대 예약)가 맡아요. 알아채는 법: `gh run view`에서 macOS 잡이 10분 넘게 `queued`예요. 되돌리기: REQ-24 검사만 끄면(`work_flow.rehearsal_busy_check`는 만들지 않고 코드 한 줄이에요) 대기를 받아들이는 상태가 돼요.
- 상위 집합이 허상일 위험: 랜딩 게이트 잡을 리허설이 그대로 호출(REQ-4)하는 구성으로 막고, AC-2와 AC-10이 단계 이름까지 비교해요. 단 `-on-<tip12>`가 없는 리허설은 랜딩 게이트를 포함하지 않으므로 빠른 경로에서 받지 않아요(REQ-17).
- 리허설 자가 통과 위험: 헤드가 `release*.yml`·`land-gate*.yml`을 바꾸면 그 헤드의 워크플로가 자기 자신을 검사해요. 랜딩 게이트에도 같은 성질이 이미 있고, 지킴은 (i) 같은 run이 돌리는 저장소 테스트가 집계 규칙과 `needs`를 핀으로 고정하고(AC-1~3), (ii) 변경이 tier 2 바닥 경로라 독립 PASS가 그 diff를 읽으며, (iii) 빠른 경로가 리뷰·weakened-test scan을 건드리지 않는 것(REQ-21)이에요. 핀을 같이 지우는 변경은 weakened-test scan과 리뷰가 잡는 대상이에요.
- `ci` 이름 충돌: 설계로 피했어요(REQ-7). 건너뛴 체크 런을 GitHub가 어떻게 읽는지는 읽지 못했으니(not_run) 이름을 겹치지 않는 것이 유일한 안전책이에요.
- 잡 분할이 `ci` 판정을 약하게 만드는 위험: 판정은 여전히 모든 잡 `success`이고 `needs`가 늘 뿐이에요(REQ-12, AC-3). 건너뛴 잡은 mode가 기대하는 때만 통과예요.
- 리허설 브랜치 정리: 실패한 정리는 `left`에 이름을 남겨요(land gate와 같음). 잔여 브랜치는 `candidate/**` 카드 체크를 다시 일으키지 않아요(제외 규칙).
- 한계(위 "알려진 한계"): 바이너리 앞단 결함은 뒤 잡을 가려요.
- C-1139와의 충돌: 위 경계표와 순서(C-1139 먼저)로 다뤄요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 리허설은 별도 파일 `release-rehearsal.yml`이고, 빌드는 재사용 파일 `release-build.yml`로 옮겨 release.yml과 같이 호출해요 (추천). 같은 파일에 `kind` 스위치를 두는 안은 건너뛴 `ci` 체크 런이 같은 SHA에 생기는 위험(읽지 못함) 때문에 받지 않았어요. | 이 SPEC의 "확인한 사실"; 사용자 방향 승인 2026-12-17 | `release-rehearsal.yml`·`candidate.yml` 한 줄 삭제, `release.yml`이 `release-build.yml`을 인라인으로 되돌리는 커밋 한 개 |
| D-2 | 이름 형식은 `candidate/release-dry-<join12>[-on-<tip12>]`. `-on-`이 있어야 랜딩 게이트 잡이 들어가고 빠른 경로 후보가 돼요. | 리더 배차 예시, `land-gate.yml` 이름 규칙 | 이름 규칙을 쓰는 한 곳(`ci_check.rs`, 워크플로 plan)만 바꿔요 |
| D-3 | 빠른 경로는 p0 한 헤드, 스위치 `off` 기본, 리뷰 규칙은 그대로. 상위 집합은 랜딩 게이트 Linux 잡을 리허설에 그대로 포함시켜 구성으로 보장해요. | 이 SPEC의 "확인한 사실" 마지막 둘째 항목 | `work_flow.p0_fast_path: off` 한 줄 |
| D-4 | READY의 `rehearsal:` 줄은 `observe`로 시작하고 `enforce`는 별도 기록된 결정으로 해요. | 템플릿의 observe-first 규칙 | 코드에 observe 상수 하나 |
| D-5 | 릴리스 run은 리허설 초록이 있어도 줄이지 않아요. | CLAUDE.md Verify: 릴리스 전 전체 세트 유지 | 해당 없음(바뀌지 않음) |
| D-6 | macOS 슬롯 규칙은 명령의 사전 검사로 해요: 리허설 푸시 전에 `release.yml`·`release-rehearsal.yml`의 대기·진행 run을 읽어 있으면 밀어 넣지 않고, 릴리스 브랜치를 푸시하는 사람도 같은 목록을 먼저 읽어요(문서). `concurrency` 그룹은 받지 않아요. | C-1139 SPEC D-6(head 90c5b1ab00, 읽음), 리더 안내, `release.yml`의 no-concurrency 규칙 | REQ-24 검사 코드 한 곳 삭제 |

승인에 올릴 선택지(리더가 사용자에게 물을 형태):
1. **권장**: D-1~D-5 그대로 승인. 구현은 C-1139 랜딩 뒤.
2. 리허설 없이 잡 분할(Plan 1)만 먼저: 가장 작지만 릴리스 푸시 전에 돌릴 수 없어요.
3. D-1의 같은 파일 안(`kind` 스위치): 파일은 줄지만 `ci` 이름 충돌 위험을 먼저 측정해야 해요.

## Interview

- Q1: NeXT 워크플로를 어떤 방향으로 고칠까요? → A: 사용자 지시(2026-12-17, 리더 채팅): 전체 로직을 분석해서 문제를 풀고, 릴리스 결함이 릴리스 푸시에서 하나씩 드러나는 흐름을 고쳐요. 같은 날 20:5x KST에 사용자가 방향을 승인했어요(결정 로그). 이 SPEC의 승인은 별도로 리더가 digest로 받아요.

## Result

구현 슬라이스 5개를 브랜치 `spec/release-rehearsal-20261217`에 커밋했어요(워크플로 분리·리허설, `ci-check --rehearsal`, READY `rehearsal:` 줄, p0 빠른 경로, 흐름 문서·고정 테스트).

- 워크플로: `release-build.yml`(재사용 빌드), `land-gate-linux.yml`(재사용 Linux 와이드 체크), `release-rehearsal.yml`(집계 잡 `rehearsal`). 릴리스 빌드의 검증 잡은 `build`만 `needs`로 가져요. 리허설의 잡별 결과는 아티팩트가 아니라 jobs API로 읽어요(`rehearsal::run_jobs`).
- 범위 확장: p0 경로가 `src/card/land/batch.rs`, `src/card/land/p0_fast_path.rs`, `tests/card/card_land_join_cli.rs`를 건드려서 카드 쓰기 범위에 더했어요. p0 빠른 경로는 `candidate/release-dry-<join12>-on-<tip12>`를 직접 푸시하고, 랜딩 게이트 Linux 잡의 요약을 아티팩트 `rehearsal-land-gate-linux`로 받아 체크 결과로 써요.
- AC-5의 검증은 라이브러리 단위 테스트(`submit.rs`의 `card_rehearsal_ready_gap_*`)라서 verify 줄을 `--lib`로 바로잡았어요.
- 확인한 것(스탠드인 실행 소스, 로컬): AC-1 `github_workflow_rules`, AC-2 `release_rehearsal_workflow`, AC-3 `release_rehearsal_aggregate`(`needs`에서 잡 하나를 뺀 뮤턴트는 exit 101), AC-4 `card_rehearsal_cli`, AC-5 `card_rehearsal_ready_gap`, AC-6 `card_land_p0_fast_path`, AC-7 `card_land_p0_fast_path_rules`, AC-8 `release_rehearsal_docs`, AC-11 `card_rehearsal_busy`.
- 따로 테스트하지 않은 것: AC-6의 "옮겨진 팁"(기존 `stale_base` 경로가 같은 CAS 앞에서 막아요)과 "헤드 둘"(`--p0-rehearsal`은 `card land` 한 헤드에만 있어요), AC-7의 "약화된 테스트" 거절(가벼운 픽스처가 없어서 `not_run`; 리뷰·스캔 코드는 이 슬라이스가 건드리지 않아요).
- 아직 안 한 것: AC-9, AC-10은 승인 뒤 리더가 GitHub에서 직접 돌리는 수동 검증이라 `not_run`이고, 실제 run id는 그때 채워요. 랜딩과 릴리스는 4.2651.1 배포 뒤, C-1139 뒤예요.

### 개정 2 (2026-12-18, 리더 결정 노트 15683, 사용자 선택 "리허설·릴리스 Windows에 rest 추가")

개정 1의 승인(digest `sha256:a7ae659d1c5e96d50059cb27b1079241a996b407c308085f91a168bdec0c5297`, 노트 15668)은 이 개정에 적용되지 않아요. 새 approval_digest는 리더가 승인 때 읽어요. 리뷰어의 PASS(노트 15682, head `3f540d61d50298536afb92ebe3637bbc49271a56`)는 개정 1 head의 판정이에요.

- Windows `rest`(REQ-26, AC-12): `release.yml`과 `release-rehearsal.yml`의 `check-windows-x86_64`가 legs `["p1of2","p2of2","rest"]`를 넘겨요. `tests/card/release_rehearsal_workflow.rs`가 두 파일을 고정하고, 리허설에서 `rest`를 뺀 뮤턴트는 그 테스트를 실패시켜요. 기존 `release_ci_v4::release_ci_time_legs`의 Windows 항목도 `rest`로 바꿨어요(가드를 약하게 한 것이 아니라 기대값을 REQ-26에 맞춘 거예요).
- 리허설 macOS legs: C-1139(NeXT `4d69cc9a04`)에 맞춰 `p1of4`..`p4of4`로 했어요. `release.yml`의 macOS legs는 이 브랜치에서 3분할 그대로 두었고(리더 지시: 랜딩 때 리더가 해소 트리로 합쳐요), 그래서 `the_rehearsal_calls_the_release_check_legs_with_the_same_inputs`는 macOS `legs`에 한해 "릴리스 3분할 + 리허설 4분할" 한 쌍만 한시적으로 허용해요. C-1139가 NeXT에 있는 상태에서 `release.yml`이 따라오면 그 예외를 지워요(테스트 안 상수에 적었어요).
- 약화 되돌림: `install_archive_cli`의 `v3_the_rest_of_the_workflow_is_the_base_text_with_one_block_inserted`(잡 위치만 보던 대체 테스트)를 지우고 `v3_each_base_step_survives_with_its_base_text`로 바꿨어요. 기준 커밋 `7d5c012a55`의 빌드 잡 여섯 스텝이 `release-build.yml`에 기준 본문 그대로 남아 있는지 스텝마다 비교해요(입력 이름, 아티팩트 접두사, `BIN_DIR`·`chmod` 줄은 되돌려 읽고, glibc 기준선 SPEC이 바꾼 다섯 스텝은 이전처럼 제외하며, 검증 스텝은 기준 줄이 순서대로 남아 있으면 통과). v3 스텝 줄을 바꾼 뮤턴트는 exit 101로 실패했어요. 같은 파일에 `v3_and_installer_steps_sit_in_their_own_jobs_once`가 두 스텝의 잡 위치를 따로 고정해요.
- next-flow.md 상한: `next-flow.md`는 8192바이트 상한(기준 8189바이트)이라 리허설과 p0 문장을 넣을 수 없어요. 두 문장은 `landing-release.md`의 Landing 절에 있고, `tests/card/release_rehearsal_docs.rs`가 거기를 읽어요. Docs 표의 `next-flow.md` 항목은 `landing-release.md`로 읽어요.
- 건드리지 않은 것: `land-gate.yml`(C-1139 소유, 이 브랜치 기준에는 Windows `rest`가 아직 없어서 고정 테스트도 릴리스·리허설 두 파일만 봐요).
- 랜딩 조인에서 지울 것(리더 안내, 2026-12-18): C-1139가 NeXT에서 `release.yml`의 macOS legs를 이미 4분할로 바꿨어요. 조인 트리에서 `release.yml`이 4분할이 되면 `tests/card/release_rehearsal_workflow.rs`의 상수 `MACOS_LEGS_BEFORE_CI_SPEED`와 `the_rehearsal_calls_the_release_check_legs_with_the_same_inputs`의 `transition` 예외 줄을 같이 지우고, 그 테스트는 두 워크플로의 `legs`가 같다는 단정만 남겨요. 4.2651.2 릴리스 브랜치는 이 카드의 랜딩보다 먼저 잘리므로 이 카드는 그 릴리스에 들어가지 않아요.
- 승인 줄: 개정 2의 승인은 리더의 `USER-DECISION` 노트 15684(head `8dd3e0efeac4ed5ec4c26fb45178b98991af0c27`, digest `sha256:7c30bdc7f3b54a6e2bc0a4079b7566491d46e903b90e40cc7b5156feca8665f2`)가 근거예요. `spec approve --apply`가 첫 승인 노트(개정 1)를 읽고 거절해서 승인 줄을 손으로 옮겼고, 옮긴 뒤 `spec show`의 `approval_digest`는 같은 값이에요.

### 개정 2 실측 (후속 카드 C-1153, 2026-12-20 KST)

- 흐름 문서: 위 `next-flow.md` 상한 항목은 이 후속에서 해소했어요. 리허설과 p0 빠른 경로 두 항목을 `next-flow.md`의 Landing 절에 넣고 다른 줄의 군더더기를 줄여서 8185바이트(상한 8192)예요. `token_rules_text`와 `next_flow_skill_scan` 등 관련 테스트가 통과해요(커밋 `e5567fd104`).
- AC-9의 전제(게시 없음): NeXT 팁 `ca9ef7b79eb048c1f0e407cd0982a8465b520f82`를 `moai card ci-check C-1153 --generation 1 --rehearsal`로 돌렸어요(run 50506496057, 브랜치 `candidate/release-dry-ca9ef7b79eb0`). 푸시 전에 `release.yml`·`release-rehearsal.yml`의 queued·in_progress run은 0개였어요. run `conclusion=success`이고 집계 잡 `rehearsal`을 포함한 모든 잡이 success이며 skipped는 `docs-site`와 `land gate`뿐이에요. 실행 전후의 `git ls-remote --tags origin`(532개)과 `gh release list --limit 1000`(115개)은 `diff`가 같아요. run 뒤 `git ls-remote --heads origin 'candidate/release-dry-*'`는 비어 있어요. 아티팩트는 모두 `rehearsal-` 또는 `check-record-` 접두사이고 릴리스에 붙은 자산은 없어요.
- 발견한 결함(별도 카드 C-1154): 명령의 `judge`(`src/card/ci_check/rehearsal.rs`)가 `-on-<tip12>` 없는 평이름 브랜치에서 건너뛴 `rehearsal / land gate` 잡을 문제로 세서 `summary.txt`가 `result=FAIL problems=rehearsal / land gate: skipped`가 되고 명령은 exit 1이에요. run 자체는 초록이에요. 그래서 READY의 `rehearsal:` 줄은 이 수정 전까지 PASS가 못 돼요.
- 결함 판정 수정: C-1154가 NeXT `ebba46d707` 전에 랜딩돼서 평이름 브랜치의 건너뛴 `land gate`는 이제 문제로 세지 않아요. 아래 두 run은 이 수정 전의 `moai`(NeXT `ca9ef7b79e` 빌드)로 돌려서 `problems`에 `land gate: skipped`가 남아 있지만, 판단은 run의 `conclusion`과 실패 잡·테스트 이름으로 했어요.
- AC-9 결함 재현: 릴리스 4.2651.3 run이 끝난 뒤(리더 재개 알림) NeXT `ebba46d707` 위의 일회용 커밋 두 개로 돌렸어요. 두 커밋은 로컬에만 있고 어떤 브랜치에도 올리지 않았어요. 두 run 모두 푸시 전 `release.yml`·`release-rehearsal.yml`의 대기·실행 run은 0건이었고, 전후 태그(533개)·릴리스(116개) 목록은 같고 `candidate/release-dry-*` 브랜치는 삭제됐어요.
  - run A(결함 4개: C-1135의 zig 입력 이름·`cargo zigbuild --version`, C-1138의 glibc 비교·`docker pull` 삭제, C-1137의 `key_vault` 타이밍) `50596927746`, head `b01881e03f`: `failure`. `build / build / linux-x86_64`가 `cargo-zigbuild (pinned)` 단계에서 실패하고 뒤의 glibc·컨테이너·아카이브 잡은 건너뛰었어요(C-1135 재현). 3개 OS의 check 잡에서 `key_vault::tests::turn_lock_wait_*` 2건과 `release_glibc_baseline::*` 고정 테스트 2건이 실패했어요(C-1137·C-1138의 워크플로 고정 테스트 재현).
  - run B(C-1137·C-1138만, zig 수정 유지) `50599206538`, head `146bf1a46d`: `failure`. `build / glibc ceiling / linux-x86_64`(`glibc version ceiling` 단계)와 `build / baseline container / linux-x86_64`(`baseline container run` 단계)가 실패해서, A에서 zig 결함이 가렸던 이진 읽기 잡의 결함 두 개(C-1138)가 드러났어요. check 잡에서는 `key_vault` 타이밍 테스트 2건과 `release_glibc_baseline::the_ceiling_and_container_checks_are_failure_conditions`가 실패했어요(C-1137).
  - 결론: 4.2651.1에서 릴리스 때 처음 드러났던 세 결함이 모두 릴리스 없이 리허설에서 빨갛게 드러났어요(AC-9 reproduced). 실제 커밋·태그·릴리스는 만들지 않았어요.

AC별 결과 (개정 2, 후속 카드 C-1153까지):

- AC-1: met — `github_workflow_rules`, 위 "확인한 것"과 NeXT `ca9ef7b79e` 랜딩의 카드 검사
- AC-2: met — `release_rehearsal_workflow`, 같은 근거
- AC-3: met — `release_rehearsal_aggregate`, `needs`에서 잡 하나를 뺀 뮤턴트는 exit 101
- AC-4: met — `card_rehearsal_cli`, 스탠드인 실행 소스
- AC-5: met — `card_rehearsal_ready_gap`
- AC-6: met — `card_land_p0_fast_path`; "옮겨진 팁"과 "헤드 둘"은 위에 적은 대로 따로 테스트하지 않았어요
- AC-7: met — `card_land_p0_fast_path_rules`; 약화된 테스트 거절은 `not_run`(가벼운 픽스처 없음)
- AC-8: met — `release_rehearsal_docs`, 그리고 `next-flow.md` 8185바이트(상한 8192, 커밋 `e5567fd104`)
- AC-9: met — run 50596927746(결함 4개)과 run 50599206538(C-1137·C-1138만), 위 "AC-9 결함 재현"
- AC-10: not_run — `-on-<tip12>` 조인의 리허설과 land-gate `summary.txt` 단계 이름 비교는 이 후속에서 돌리지 않았어요(팁 리허설은 평이름 브랜치)
- AC-11: met — `card_rehearsal_busy`, 그리고 이 후속의 두 run 모두 푸시 전에 대기·실행 run 0건을 읽었어요
- AC-12: met — `release_rehearsal_workflow`(Windows `rest`), 팁 리허설 run 50506496057에서 Windows p1of2·p2of2·rest 잡이 모두 success
