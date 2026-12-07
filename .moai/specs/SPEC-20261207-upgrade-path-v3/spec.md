---
id: SPEC-20261207-upgrade-path-v3
title: "A v3 moai update and the v4 auto-update leave a working v4 install: the binary carries its own skills and agents"
status: approved
revision: 1
created: 2026-12-07
branch: card/v3-upgrade-path-20261207
approval: {by: user, at: 2026-12-07, basis: "리더의 USER-DECISION 노트 13449와 결정 로그 ㊽: 사용자가 리더 채팅의 선택 질문에서 승인, D-3(파일만 자동, 게시와 latest는 사람이), D-4(설치 명령 안내)를 골랐어요. 승인 digest는 리더가 head a950b8b97d0b09dc6d5508be8aa15393ff63edc7의 spec.md로 `moai spec show`를 돌려 읽은 값이고 작성 레인이 같은 값을 다시 확인하고 옮겨 적었어요.", digest: "sha256:9e1a183bc7acf67b9d3124677242e4146b85ca40ef0bd2ec19e749e8f338f476"}
---

# A v3 moai update and the v4 auto-update leave a working v4 install: the binary carries its own skills and agents

## Intent

v3(Go) 사용자가 `moai update`로 v4에 오르는 길과 v4의 자동 업데이트(`src/auto_update.rs`)가 모두 바이너리 하나만 바꿔서, 바로 다음 `moai update`가 `no skill package installed with this binary`로 exit 1이 돼요(`src/update.rs`의 `installed_package_dir`가 바이너리 옆 `skills/moai`와 `agents`를 요구해요). v3 updater는 아카이브에서 `moai` 하나만 꺼내고(`internal/update/updater.go`), v4의 내장 클라이언트는 https를 말하지 못해서(SPEC-20261207-auto-update-version-guard) v4 바이너리가 스스로 패키지를 내려받을 수도 없어요.

가장 작은 길은 패키지를 바이너리 안에 넣는 거예요. `build.rs`가 이미 `templates/bundle-packs`를 표로 내장하는 방식(`bundle_pack_files`)을 `skills/`와 `agents/`에 되풀이해요(새 의존 없음, 패키지 원문 약 0.6MB로 바이너리의 약 2.5%). 바이너리 옆에 패키지가 없으면 `moai update`가 내장 패키지를 버전 폴더에 펼쳐요. 자동 업데이트는 새 바이너리를 자식으로 돌려 패키지를 갖춘 것이 확인된 뒤에만 링크를 바꿔요. 사용자는 2026-12-07에 "오늘 v3 자동 업그레이드까지"를 골랐어요(결정 로그 ㊻, ㊼).

## Docs

- v3에서 올라오는 사용자: v3 `moai update`로 v4가 설치되면 그 바이너리가 `~/.moai/versions/<버전>/` 안에 스스로 자리를 잡고 skills와 agents를 펼친 뒤 이어서 `moai update`를 마쳐요. v3가 새 바이너리를 다시 실행할 때 붙이는 `--moai-reexeced`를 v4가 받아 넘겨요.
- 바이너리가 버전 폴더 밖에 있는데 패키지가 없으면(예: v3가 자기 경로에 덮어쓴 경우) `moai update`가 멈추고 `curl -fsSL https://adk.mo.ai.kr/install.sh | sh`를 안내해요. 이 경우 스스로 자리를 잡는 일은 이번에 하지 않아요(D-4).
- v4 자동 업데이트: 새 버전은 바이너리와 skills·agents가 모두 갖춰진 것이 확인된 뒤에만 링크가 바뀌고, 확인이 실패하면 이전 버전 그대로예요.
- 릴리스: 릴리스 workflow가 v3용 아카이브 `moai-adk_<버전>_<os>_<arch>.tar.gz`(Windows는 `.zip`)와 `checksums.txt`를 함께 만들어 workflow 산출물로 남겨요. 게시와 latest 표시는 사람 몫이고 사용자 확인이 필요해요(D-3).

## Non-goals

- 공식 v3 바이너리를 실행하는 실측. 이 프로젝트는 `moai-adk-go`의 바이너리를 실행하지 않아요. v3 쪽 동작은 그 소스를 읽은 것과 v4의 Rust 테스트로 증명하고, 공식 v3 실행은 `not_run`이에요.
- v3가 자기 경로에 놓은 바이너리가 스스로 버전 폴더로 옮겨 앉는 일(D-4).
- v4 내장 클라이언트에 TLS를 넣는 일과 다운로드 서명 검증(릴리스 뒤, C-811의 후속).
- GitHub 릴리스 게시, `v…` 태그 생성과 latest 지정. workflow는 파일만 만들어요.
- 같은 PATH에 v3 설치본과 v4 설치본이 함께 남는 문제.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The moai binary shall carry the files of `skills/` and `agents/` of its own build, byte for byte.
- REQ-2: When `moai update` runs from a binary in `versions/<version>/bin/` whose version folder holds no `skills/moai` or no `agents`, the update shall unpack the package the binary carries into that folder before it reads the package.
- REQ-3 (REQ-2): IF a path the unpack would write is a link or an entry that is not a regular file or folder, THEN the update shall write nothing and name that path.
- REQ-4 (REQ-2): IF the binary sits outside a `versions/<version>/bin/` folder and no package sits beside it, THEN the update shall exit non-zero and print the install command.
- REQ-5: When the first command-line argument is `--moai-reexeced`, the binary shall drop it and run the rest as given · failure: none — only the v3 updater passes the flag, and the rest is parsed as before.
- REQ-6: When the auto-update has written a new `bin/moai`, the auto-update shall run that binary's package check and switch the link only when the check exits 0.
- REQ-7 (REQ-6): IF the package check exits non-zero or runs over its time limit, THEN the auto-update shall leave the link as it was, remove only the folder that run created and write no pending marker.
- REQ-8 (REQ-6): IF the link read back after the switch is not the new version, THEN the auto-update shall put the previous target back and report that nothing was installed.
- REQ-9: When the release workflow builds a target, the workflow shall also write a v3 archive named `moai-adk_<version>_<os>_<arch>.tar.gz` (`.zip` on Windows) that holds `moai`, `skills/` and `agents/`, and add one `<sha256>  <file>` line per archive to one `checksums.txt` · failure: none — a failing step fails the build job like any other step.
- REQ-10: The release workflow shall create no release, upload no release asset and set no latest mark.

## Acceptance

- AC-1 (REQ-1): The embedded package digest equals the digest of the source tree · verify: `cargo nextest run --locked --offline --test self_package_cli embedded_package_digest_equals_source_tree`
- AC-2 (REQ-2): A version folder without a package gets `skills/moai` and `agents` on `moai update`, and the update goes on · verify: `cargo nextest run --locked --offline --test self_package_cli a_version_folder_without_package_unpacks_it_on_update`
- AC-3 (REQ-3): A linked target is refused, nothing is written, and the path is named · verify: `cargo nextest run --locked --offline --test self_package_cli a_linked_unpack_target_is_refused`
- AC-4 (REQ-4): A binary outside the layout without a package exits non-zero and prints the install command · verify: `cargo nextest run --locked --offline --test self_package_cli a_binary_outside_the_layout_prints_the_install_command`
- AC-5 (REQ-5): `moai --moai-reexeced update …` runs the update · verify: `cargo nextest run --locked --offline --test self_package_cli moai_reexeced_leading_flag_is_accepted`
- AC-6 (REQ-6): A newer release installs bin and package, the link switches, and the next `moai update` from the installed binary exits 0 · verify: `cargo nextest run --locked --offline --test auto_update_cli a_newer_release_installs_its_whole_version_before_the_link_switches`
- AC-7 (REQ-7): A binary whose package check exits 1 leaves the link and the pending marker as they were and removes only its own folder · verify: `cargo nextest run --locked --offline --test auto_update_cli a_failed_package_check_leaves_the_previous_link`
- AC-8 (REQ-8): A link read-back mismatch restores the previous target · verify: `cargo nextest run --locked --offline --bin moai auto_update::link_readback_mismatch_restores_the_previous_target`
- AC-9 (REQ-9): The workflow text names the v3 archive form and the `checksums.txt` line form, and a model of the v3 checker reads a `v4.…` tag with those assets as newer than 3.1.2 · verify: `cargo nextest run --locked --offline --test card release_suite::v4_tag_is_found_by_the_v3_model`
- AC-10 (REQ-10): The workflow has no `gh release` call, no release-asset upload and no latest flag · verify: `cargo nextest run --locked --offline --test card release_suite::the_release_workflow_publishes_nothing`

## Scope

- write: `.moai/specs/SPEC-20261207-upgrade-path-v3/spec.md`
- write: `build.rs`, `src/package_embed.rs`, `src/self_package.rs`, `src/update.rs`, `src/auto_update.rs`, `src/main.rs`
- write (shared file, line-lease): `src/lib.rs`
- write: `.github/workflows/release.yml`
- write: `tests/self_package_cli.rs`, `tests/auto_update_cli.rs`, and the tests that read the changed workflow, auto-update or update text (`tests/card/release_suite.rs`, `tests/card/release_branch_version.rs`, `tests/card/release_ci_v4.rs`, `tests/update_command_cli.rs`, `tests/update_user_layer_cli.rs`)
- read-only: `src/bin_names.rs`, `src/install.rs`, `install/install.sh`, `dist-workspace.toml`, the `moai-adk-go` sources `internal/update/` and `internal/cli/update.go`
- forbidden: `.moai/project.yaml`, `CLAUDE.md`; tests use a temporary HOME only and never the installed user state, and no official v3 binary runs

## Plan

1. SPEC를 먼저 커밋하고 `moai spec show`의 `approval_digest`를 리더에게 알려요. 승인은 리더가 사용자에게 받고 USER-DECISION 노트로 남기면 이 레인이 승인 줄을 옮겨 적어요. 그다음 `card spec`으로 카드에 연결하고 `card scope`로 쓰기 범위를 넓혀요.
2. 테스트를 먼저 써요(RED): 위 AC의 테스트가 지금 코드에서 실패하는 것을 확인해요.
3. `--moai-reexeced`(REQ-5, `src/main.rs`)부터, 그다음 내장(REQ-1, `build.rs`, `src/package_embed.rs`), 펼치기(REQ-2~4, `src/self_package.rs`, `src/update.rs`), 자식 확인과 되돌리기(REQ-6~8, `src/auto_update.rs`, `src/ops/package_ensure.rs`), 마지막으로 workflow(REQ-9, REQ-10)를 해요.
4. `src/auto_update.rs`는 SPEC-20261207-auto-update-version-guard의 작업이 같은 파일을 바꾸고 있으므로 그 작업이 랜딩된 뒤에 그 위에서 이어 가요. 이 레인은 움직인 tip을 합치지 않고, 합치기는 랜딩하는 쪽이 한 번 해요.
5. 이름 있는 테스트만 heavy 슬롯에서 돌려요. 카드 체크는 리더가 알려 주는 차례에 한 번만 돌려요. 가드 테스트마다 `guard-mutant:` 줄을 READY에 실어요(tier 2: HOME 쓰기, 내려받은 바이트 실행, `.github`).

## Risks

- 공식 v3 바이너리는 실행하지 않아서 "v3가 v4를 찾아 설치한다"는 끝에서 끝까지의 실측이 없어요(`not_run`). AC-9는 v3 소스를 읽어 만든 모델(`release_suite`)로 확인하고, 읽은 소스가 v3.1.2 릴리스 바이너리와 같은지는 확인하지 못했어요.
- v3 stable 클라이언트는 저장소의 latest 릴리스 하나만 읽고(`/releases/latest`) 태그의 숫자 비교로 새 버전인지 판단해요. `moai-adk-v4.2650.N`은 `[0,2650,N]`로 읽혀 3.1.2보다 낮아서 v3가 찾지 못해요. v3가 찾으려면 태그가 `v4.2650.N`이어야 하고 그 릴리스가 latest여야 해요. 이 SPEC은 파일만 만들어요. 그 릴리스를 게시하면 현재의 `--latest=false` 격리 정책이 뒤집히고 모든 v3 stable 사용자에게 v4가 보여요. 이 선택은 게시할 때마다 사용자의 확인이 필요하고 이 SPEC이 대신하지 않아요(D-3).
- 옛 바이너리는 새 버전의 내장 패키지를 풀 수 없어서 자동 업데이트는 새 바이너리를 자식으로 실행해 확인해요(REQ-6). 자식 실행은 시간 한도를 두고 `MOAI_AUTO_UPDATE=0`, stdio는 null로 돌려서 재귀하지 않아요.
- 새 `package-ensure` 명령은 `auto-update-check`처럼 숨은 명령이에요(`src/main.rs`). 도움말 테스트(`help_layout`)와 `home_write_scan`은 구현 뒤에도 그대로 통과했어요.
- 릴리스 workflow가 올리는 것은 릴리스 자산이 아니라 워크플로 산출물이에요(`actions/upload-artifact` v7.0.2, `actions/download-artifact` v8.0.2, 보관 7일). 두 SHA는 `gh api`로 2026-12-07에 읽은 태그의 커밋이고, 게이트 테스트(`release_branch_version`)의 고정 표가 이 둘만 `candidate-target.yml` 밖에서 허용해요. Windows `.zip` 단계(`pwsh`의 `Compress-Archive`)는 실제 러너에서 돌려 보지 못했어요(`not_verified`).
- v3가 새 바이너리를 `syscall.Exec`로 다시 실행하면서 붙이는 `--moai-reexeced`는 v3 소스를 읽은 값이에요(`internal/cli/update.go`). v4가 이 플래그를 모르면 usage 오류로 끝나요(REQ-5).
- `src/auto_update.rs`, `.github/workflows/release.yml`, `src/main.rs`는 쓰는 중인 다른 작업이 있어요. 랜딩 순서는 리더가 장부를 보고 정해요.

## Interview

- Q1: 이번 배포에서 v3 사용자가 v4로 올라오는 길을 어디까지 넣나요? → A: (사용자 선택, 2026-12-07, 결정 로그 ㊻) 오늘 v3 자동 업그레이드까지 넣어요.
- Q2: 릴리스 게시와 latest 지정은 어떻게 하나요(D-3)? → A: (사용자 선택, 2026-12-07, 결정 로그 ㊽) 파일만 자동으로 만들고, 게시와 latest는 사람이 해요.
- Q3: 버전 폴더 밖에 있는 바이너리는 어떻게 하나요(D-4)? → A: (사용자 선택, 2026-12-07, 결정 로그 ㊽) 설치 명령을 안내해요.
- Q4: 이 SPEC의 승인은? → A: (사용자 선택, 2026-12-07, 결정 로그 ㊽, 리더 노트 13449) 승인.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | skills와 agents는 `build.rs`가 바이너리에 내장하고, 패키지가 없을 때 `moai update`가 버전 폴더에 펼친다. | 리더의 제안(2026-12-07)과 코드 읽기: 같은 내장 방식이 이미 있어 새 의존이 없고, v3 updater는 `moai` 하나만 꺼내서 아카이브 동봉만으로는 모자라요. 사용자가 방식을 따로 고른 것은 아니에요. | 내장을 빼고 install.sh 레이아웃만 쓰는 옛 방식으로 돌아가요. |
| D-2 | 자동 업데이트는 새 바이너리를 자식으로 돌려 패키지 확인이 통과한 뒤에만 링크를 바꾸고, 실패하면 이전 링크를 지킨다. | 카드 기준 1의 문구. 구현 레인의 제안이고 승인 대상이에요. | 링크를 먼저 바꾸던 옛 순서로 돌아가요. |
| D-3 | 릴리스 workflow는 v3용 아카이브와 `checksums.txt`를 파일로만 만들고, `v…` 태그 릴리스의 게시와 latest 지정은 사람이 사용자 확인을 받아 한다. | 카드 기준 3("만들거나, 만들지 않는 이유를 SPEC이 적어요")과 현재 격리 정책. 게시를 사용자가 고른 것은 아니에요. | workflow에서 그 단계를 지워요. |
| D-4 | 바이너리가 버전 폴더 밖에 있고 패키지가 없으면 스스로 자리를 잡지 않고 설치 명령을 안내한다. | 카드 기준 2가 "안내"를 허용해요. 스스로 복사하고 다시 실행하는 길(3b)은 더 커서 사용자가 원할 때 따로 해요. | 별도 카드로 자기 복사 후 exec를 더해요. |

## Result

구현 head `7f6540020460b66ebb63aa60b420e8f1c21a18d2`(이 Result 커밋은 그 위에 문서만 더해요). 카드 체크 `check-affected base=19bfeb92d235 head=7f6540020460 targets=300 … diff_check=0 fmt=0 test_tables=0 ledger=0 clippy=0 windows_clippy=0 test=0 … result=PASS`(selection=full)가 아래 테스트 전부를 포함해요. 이 PASS 앞에 내 결함으로 멈춘 실행이 둘 있었어요(`test_tables`, `windows_clippy`). 둘 다 고친 뒤의 PASS만 증거예요.

| AC | 결과 | 증거 |
| --- | --- | --- |
| AC-1 | met | `self_package_cli embedded_package_digest_equals_source_tree` 통과. 뮤턴트(`build.rs`에서 `agents` 내장 제외)가 이 테스트를 실패시켰어요(exit 100). |
| AC-2 | met | `a_version_folder_without_package_unpacks_it_on_update` 통과. 뮤턴트(펼치기 호출 제거) exit 100. |
| AC-3 | met | `a_linked_unpack_target_is_refused` 통과. 뮤턴트(링크 허용) exit 100. |
| AC-4 | met | `a_binary_outside_the_layout_prints_the_install_command` 통과. 뮤턴트(설치 명령 문구 제거) exit 100. |
| AC-5 | met | `moai_reexeced_leading_flag_is_accepted` 통과. 뮤턴트(선행 플래그를 남김) exit 100. |
| AC-6 | met | `auto_update_cli a_newer_release_installs_its_whole_version_before_the_link_switches` 통과: 임시 서버가 실제 `moai`(디버그 빌드 88 MB)를 내려주고, 링크가 바뀐 뒤 설치된 `moai update`가 exit 0으로 끝나요. |
| AC-7 | met | `a_failed_package_check_leaves_the_previous_link` 통과. 뮤턴트(패키지 확인 분기 제거) exit 100. |
| AC-8 | met | `--bin moai auto_update::tests::link_readback_mismatch_restores_the_previous_target` 통과(유닉스 전용). 뮤턴트(복원 제거) exit 100. |
| AC-9 | met | `--test card release_suite::v4_tag_is_found_by_the_v3_model` 통과: workflow 텍스트의 아카이브 이름과 `checksums.txt` 줄 형식을 고정하고, 읽은 v3 소스를 따라 만든 모델이 `v4.…` 태그를 3.1.2보다 새것으로 읽으며 이름 붙은 태그는 못 읽는 것을 확인해요. |
| AC-10 | met | `release_suite::the_release_workflow_publishes_nothing`과 `release_branch_version::the_workflow_publishes_nothing` 통과. artifact 보관 7일은 `the_jobs_keep_their_settings`가 고정하고 뮤턴트(90일)가 그 테스트를 실패시켰어요(exit 100). |

### not_run (실행하지 않았어요)

- 공식 v3 바이너리로 임시 HOME에서 `moai update`를 돌려 v4를 찾아 설치하는 끝에서 끝까지의 실측(저장소 규칙상 레인이 실행할 수 없어요; 카드 기준 2는 리더 결정으로 철회). v3 쪽은 읽은 소스를 따라 만든 모델로만 확인했고, 그 소스가 배포된 v3.1.2와 같은지는 미확인이에요. 실제 v3 업그레이드는 릴리스 뒤 사람이 확인해요.
- 실제 GitHub 러너에서 release workflow 실행. 특히 Windows `.zip` 단계(`pwsh`의 `Compress-Archive`, `moai.exe` 이름을 v3 갱신기가 받는지)는 한 번도 돌려 보지 못했어요.
- Windows와 Linux에서 `update`와 자동 갱신 실행. 이 Mac(Darwin, APFS)에서만 돌렸고 링크 관련 테스트는 유닉스 전용이에요. Windows 컴파일은 `windows_clippy` 단계(exit 0)가 확인했을 뿐 실행은 아니에요.
- RED를 단독 실행으로 보지 못했어요: 테스트와 코드를 같은 묶음에서 썼고, 위 뮤턴트가 각 가드의 테스트를 실패시키는 것으로 대신 확인했어요(뮤턴트는 head `aa7a9619ae` 시점, 그 뒤 커밋은 스캔 표와 import 한 줄뿐).
