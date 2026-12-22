<p align="center"><img src="assets/images/moai-adk-og.jpg" alt="MoAI-ADK(Agentic Development Kit): 해 질 녘 해안에 선 모아이 석상을 그린 픽셀 아트" width="720" /></p>

# MoAI ADK

<div align="center">

[![GitHub stars](https://img.shields.io/github/stars/modu-ai/moai-adk?style=flat&label=%E2%98%85&color=08C)](https://github.com/modu-ai/moai-adk) [![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-08C?style=flat)](LICENSE) [![Rust](https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white)](Cargo.toml) [![Host: Claude Code](https://img.shields.io/badge/Claude%20Code-D97757?style=flat)](https://claude.com/claude-code) [![Platforms: macOS arm64, Linux x86_64, Windows x86_64](https://img.shields.io/badge/macOS%20arm64%20%7C%20Linux%20x86__64%20%7C%20Windows%20x86__64-4493F8?style=flat)](#상태와-호환) [![Documentation](https://img.shields.io/badge/docs-adk.mo.ai.kr-08C?style=flat)](https://adk.mo.ai.kr)

[English](README.md) · **한국어** · [日本語](README.ja.md) · [中文](README.zh.md)

[설치](#설치) · [첫 실행](#첫-실행) · [문서](https://adk.mo.ai.kr) · [릴리스](https://github.com/modu-ai/moai-adk/releases)

</div>

> **상태:** 이 저장소는 Rust 세대(v4, 명령 `moai`)를 담고 있습니다. 기본 브랜치 [`main`](https://github.com/modu-ai/moai-adk/tree/main)이 v4를 담고 있고, 첫 v4 릴리스는 `4.2650.0`이고 현재 릴리스는 [`4.2652.0`](https://github.com/modu-ai/moai-adk/releases/tag/moai-adk-v4.2652.0)입니다. Go 세대(3.x)는 [`v3.*` 릴리스 태그](https://github.com/modu-ai/moai-adk/tags)로 계속 받을 수 있습니다(최신 릴리스 `v3.1.2`). v4의 버전 형식은 `4.<yearweek>.<n>`(HeadVer)입니다.

> **v3에서 오시나요?** v3의 `moai update`로는 v4가 오지 않습니다. [설치](#설치) 아래의 한 줄 명령(`curl -fsSL https://adk.mo.ai.kr/install.sh | sh`, Windows는 `irm https://adk.mo.ai.kr/install.ps1 | iex`)으로 v4를 새로 설치해 옮겨 갑니다. PATH의 첫 `moai`가 v3이면 설치기가 그 파일을 보여 주고, 실행 중인 v3를 SIGTERM으로 멈춘 뒤 `moai.v3-backup-<UTC>`로 이름을 바꿔도 되는지 먼저 묻습니다. Go 세대 `~/.moai`를 백업으로 옮기기 전에도 한 번 더 묻습니다. 아무것도 지우지 않고 각 단계를 되돌리는 명령을 보여 줍니다. 물어볼 터미널이 없고 `--yes`도 없으면 아무것도 옮기지 않습니다. 그다음 `moai update`가 MoAI 스킬과 에이전트를 설치하며, 설치기가 대신 실행할지 물어봅니다. 자세한 내용: [v3.x에서 v4.x로 옮기기](https://adk.mo.ai.kr/ko/start/migrate-from-go/).

## 이게 해 주는 일

MoAI는 Claude Code 안에서 계획 → 구현 → 실제 검증 → 위험한 변경에 대한 다른 세션의 독립 리뷰 → 랜딩을 하나의 흐름으로 이어 주고, 병렬로 돌리는 여러 세션의 작업을 안전하게 한 번만 머지합니다. NeXT-Flow: 병렬로 작업하고, 한 번에 랜딩합니다. 문제는 낯설지 않습니다. 확인할 수 없는 검증, 자기가 쓴 변경을 자기가 리뷰하는 일, 병렬로 도는 세션끼리의 충돌이 그것입니다.

변경 하나의 여정은 이렇습니다. 세션이 카드를 가져가 쓰기 전마다 확인되는 쓰기 범위 안에서 자기 워크트리에 구현하고, `moai check affected` — 그 변경이 깨뜨릴 수 있는 체크 — 를 실행합니다. 삭제·권한·게이트·HOME을 건드리는 위험한 변경은 그 변경을 쓰지 않은 세션이 정확한 head에 PASS를 기록해야 랜딩되고, 위험이 낮은 변경은 카드 체크를 통과하면 통합 브랜치에 한 번 랜딩됩니다([리뷰 방식](https://adk.mo.ai.kr/ko/workflow/review-and-merge/)).

## 설치

### 릴리스로 설치

설치 스크립트는 `install/install.sh`(macOS와 Linux)와 `install/install.ps1`(Windows)이며, 다음 주소에서 내려받습니다.

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

설치 스크립트는 가장 새 릴리스(`--version`으로 특정 릴리스를 지정할 수도 있습니다)를 골라 플랫폼용 아카이브(`moai-<target>.tar.xz`, Windows는 `.zip`)와 그 `.sha256`을 내려받고, 체크섬이 없거나 다르면 아무것도 쓰기 전에 멈춥니다. PATH나 셸 프로필은 절대 고치지 않고, 추가할 줄만 출력합니다. 스크립트가 하는 일과 받는 옵션은 [install/README.md](install/README.md)에 있습니다.

사이트는 Rust 세대의 설치기를 내려 주므로 이 한 줄 명령은 v4를 설치합니다. 바이너리를 소스에서 직접 빌드하려면 [CONTRIBUTING](CONTRIBUTING.md#build-and-install-the-binary-from-source)을 보세요.

### 이 머신에 이미 v3가 있을 때

PATH의 첫 `moai`가 v3이면 설치 스크립트는 질문을 두 번 하고, 각 질문에는 예를 고르면 하는 일을 함께 보여 줍니다. 하나는 돌고 있는 v3 프로세스를 SIGTERM으로만 멈추고(SIGKILL은 쓰지 않습니다) v3 파일을 `moai.v3-backup-<UTC>`로 이름을 바꾸는 일이고, 다른 하나는 Go 세대의 `~/.moai`를 백업으로 옮기는 일입니다. 아무것도 지우지 않고 각 단계를 되돌리는 명령을 출력합니다. 자세한 내용과, v3의 `moai update`는 v4를 가져오지 않고 v4는 새 설치로만 받는다는 설명은 [v3.x에서 v4.x로 마이그레이션](docs-site/src/content/docs/ko/start/migrate-from-go.md)에 있습니다.

### z.ai GLM으로 비용 줄이기

> 💡 **z.ai GLM 추천**: [이 레퍼럴 링크](https://z.ai/subscribe?ic=1NDV03BGWU)로 z.ai에 가입하면 보너스 토큰을 받습니다. 이 레퍼럴 링크와 그로 얻는 레퍼럴 크레딧은 moai-adk 오픈소스 개발에 쓰입니다. 무료 모델(GLM-4.7-Flash, GLM-4.5-Flash)도 있으니 [z.ai 요금제](https://docs.z.ai/guides/overview/pricing)를 참고하세요.

MoAI ADK는 사용자가 직접 설치한 Claude Code를 실행하며, Claude Code는 사용자의 Claude 계정이나 GLM 같은 다른 공급자에 연결해 씁니다. 로그인은 Claude Code가 맡습니다. GLM 키처럼 사용자가 고른 공급자 키는 moai의 자체 키 보관소에 둡니다(`moai key-set glm`). `key-use`는 프로젝트를 키 하나 또는 회전 목록에 묶습니다(`moai key-use glm a,b` — 새 실행마다 목록에서 다음 이름을 고릅니다), `moai glm --key <name>`은 단 한 번의 실행을 정확히 그 키로 돌리고, `key-which`는 실행이 어느 키를 가져가는지 보여 주며, `key-list`는 저장된 키와 묶인 프로젝트를 보여 줍니다. GLM이 429로 답하면 안쪽 코드가 처방을 고릅니다. `[1302]`는 동시 접속 한도이므로 잠시 뒤 다시 띄우고, 평행하게 도는 세션을 키 여러 개에 나눠 담습니다. `[1308]`은 그 키의 5시간 사용량 한도이므로 세션을 다른 키로 다시 띄우거나 초기화를 기다립니다(z.ai의 피크 시간대는 UTC+8 기준입니다. [문서](https://adk.mo.ai.kr/ko/setup/keys-and-models/)를 참고하세요).

## 빠른 시작

바이너리를 설치했다면 첫 변경이 랜딩되기까지 세 단계입니다.

1. 프로젝트 폴더에서 세션을 시작합니다: `moai cc`(z.ai GLM 세션이면 `moai glm`).
2. 세션 안에서 프로젝트를 설정합니다: `/moai project`.
3. 변경 하나를 카드로 한 바퀴 돌립니다: `moai card add --title "Add a greeting module"`, `moai card ready C-1`, `moai card take C-1 --worktree .claude/worktrees/first-change --branch card/first-change`.

이 단계는 카드 흐름 NeXT-Flow입니다. `moai card submit`은 프로필의 `work_flow`가 다른 흐름을 가리키면 카드를 넘기기를 거절하므로, `/moai project`가 git 워크 플로를 물으면 NeXT-Flow를 고릅니다(이미 설정한 프로필은 `.moai/project.yaml`의 `work_flow.flow`를 `next-flow`로 바꿉니다).

런처 옵션, 카드 한 바퀴 전체, 어떤 업데이트 명령이 무엇을 건드리는지는 문서 사이트의 [빠른 시작](https://adk.mo.ai.kr/start/quickstart/) 페이지에 있습니다.

## 첫 실행

설치 스크립트는 마지막에 다음 단계를 이 순서로 출력합니다.

1. `moai update`는 MoAI 스킬과 에이전트를 설치합니다(무엇을 쓰는지 보여 준 뒤에 묻습니다).
2. 프로젝트 폴더에서 `moai cc`(또는 `moai glm`)로 세션을 시작합니다.
3. 세션 안에서 `/moai project`로 프로젝트를 설정합니다.

그다음에는 프로젝트 루트에서 연 Claude Code 세션에서 첫 요청을 자연어로 하면 됩니다. 예를 들어 `/moai 이 프로젝트를 읽고 설정해 줘`입니다.

Claude Opus 5.6과 Sonnet 5.6도 모델로 고를 수 있습니다(Claude Code 2.1.354 이상). 기본 모델은 바뀌지 않았습니다.

`moai --help`는 직접 쓰는 명령을 보여 줍니다. 스킬이 부르는 부품 명령까지 모두 보려면 `help` 명령에 `--all` 옵션을 줍니다.

설치 스크립트는 임시 홈 폴더와 로컬 테스트 릴리스를 대상으로 테스트합니다(`tests/install_script_cli.rs`, `tests/install_archive_cli.rs`). 호스트가 스킬을 읽는 종단 간 실행은 아직 기록된 적이 없습니다(`not_run`), 그러니 써 보고 발견한 것을 알려 주세요.

## 동작 방식

- **카드 하나에 세션 하나.** SPEC이 설계이고, 카드와 그 노트가 상태입니다.
- **관측하지 않은 주장은 없습니다.** 명령을 실제로 실행하고 출력을 읽은 체크만 통과로 셉니다.
- **독립 리뷰.** 위험한 변경은 작성자가 아닌 세션이 정확한 head 커밋에 PASS를 내야 랜딩되고, 위험이 낮은 변경은 카드 체크를 통과하면 랜딩됩니다([자세히](https://adk.mo.ai.kr/ko/workflow/review-and-merge/)).
- **NeXT-Flow 자체에서 GitHub는 검사와 릴리스에 씁니다.** 풀 리퀘스트는 릴리스 때만 엽니다. 릴리스 브랜치 `release/v{head}.{yearweek}.{n}` 하나, Linux·macOS·Windows에서 테스트하고 빌드하는 릴리스 실행, `main`으로 가는 릴리스 풀 리퀘스트 하나입니다. 이 밖에 프로젝트에 랜딩 게이트 워크플로가 있으면 랜딩 검사를 GitHub에서 돌릴 수 있고, 켜 두면 카드 체크도 거기서 돌 수 있습니다.

호스트가 읽는 작업 흐름 원문은 [skills/moai/](skills/moai/SKILL.md)에 있습니다.

## 혼자일 때와 팀일 때

NeXT-Flow는 개발자 한 사람의 흐름입니다. 에이전트 세션이 각각 격리된 채 병렬로 일하고, 로컬 통합 브랜치에 랜딩합니다. 팀은 그 위에 GitHub Flow나 팀이 쓰는 git-flow를 씁니다.

| 층 | 하는 일 | 공유하는 것 |
| --- | --- | --- |
| 개인: NeXT-Flow | 카드, 워크트리, 로컬 통합 브랜치 랜딩 | 카드 장부는 공유하지 않음 |
| 팀: GitHub Flow 또는 git-flow | 그 브랜치에서 `main`으로 풀 리퀘스트, 사람의 리뷰, 머지 | SPEC, 코드, 풀 리퀘스트 리뷰 |

카드 장부는 개인 로컬 도구라 공유하지 않습니다. 팀이 공유하는 것은 SPEC(`.moai/specs`), 코드, 풀 리퀘스트 리뷰입니다. git-flow를 쓰는 팀은 `main` 대신 팀의 통합 브랜치로 풀 리퀘스트를 엽니다. 풀 리퀘스트를 열려면 브랜치가 원격에 있어야 하므로, 기본으로 꺼져 있는 `remote_copy` 설정을 켜야 합니다.

## 왜 MoAI ADK인가

아래 항목은 `moai` 명령이나 스킬이 지금 실제로 하는 일이며, `moai --help`가 목록을 보여 줍니다.

- **스킬 하나, 작업 흐름 하나.** `moai` 스킬 하나가 Claude Code 안에서 읽기, 계획, 실행, 검증, 리뷰, 동기화를 맡습니다. 호스트는 요청에 필요한 부분만 읽고, `moai index-build`는 스킬이 코드를 찾을 때 쓰는 코드 지도 색인을 만듭니다.
- **확인할 수 있는 검증.** `moai check affected`는 변경이 깨뜨릴 수 있는 테스트, 스캔, 포맷, 린트를 골라 하나의 자원 제한 안에서 실행합니다. 카드에는 각 명령과 종료 코드가 기록되고, 실행하지 않은 체크는 통과가 아니라 `not_run`으로 보고합니다.
- **다른 사람이 하는 리뷰.** 변경을 쓴 세션은 그 변경을 리뷰하지 않습니다. 위험한 변경은 다른 세션이 정확한 head에 PASS를 내야 랜딩되고, 위험이 낮은 변경은 카드 체크를 통과하면 로컬 통합 브랜치에 한 번 랜딩됩니다.
- **로컬 우선.** 카드, 노트, 판정은 로컬 장부(`moai card`)에 있으므로 일이 서버를 기다리지 않습니다. GitHub에서 답이 오지 않으면 검사는 내 컴퓨터에서 돌립니다. `moai card-import-plan`은 저장소의 열린 이슈를 카드로 가져오는 결과를 미리 보여 줍니다.
- **미리 보고, 적용하고, 되돌릴 길이 있습니다.** 파일을 쓰는 명령은 짝으로 옵니다. `-plan` 명령은 아무것도 쓰지 않고 다이제스트를 출력하고, `-apply` 명령은 그 다이제스트가 없으면 실행을 거부합니다. 훅 묶음, 상태 폴더 이동, 지침 파일 교체, 업데이트에는 각각 `-revert` 명령이나 복구 명령이 있습니다.
- **충돌 없는 병렬 작업.** 카드 하나는 한 세션이 자기 워크트리에서 잡고, 쓰기 범위는 쓰기 전마다 확인됩니다.
- **내 언어로.** 대화 언어는 English, 한국어, 日本語, 中文 가운데 설치할 때(메뉴 또는 `--language`) 고르고, 프로젝트 프로필을 설정할 때 다시 묻습니다. 명령이 출력하는 글은 영어로 남습니다.

## 상태와 호환

| 항목 | v4 (Rust, `main` 브랜치) | Go 3.x (`v3.*` 릴리스 태그) |
| --- | --- | --- |
| 언어 | Rust | Go |
| 명령 | `moai` | `moai` |
| 버전 | `4.<yearweek>.<n>` | 최신 릴리스 `v3.1.2` |
| 상태 폴더 | `.moai/`(새 프로젝트. 이전 빌드로 시작한 프로젝트는 `.moai-cli/`를 그대로 씀), `~/.moai/`(사용자. Go 세대 파일이 들어 있거나 이동이 중간에 멈췄거나 쓸 수 없는 상태면 쓰기를 거절함) | `.moai/`, `~/.moai/` |
| 호스트 진입 | Claude Code의 `/moai <요청>`. `moai glm`은 같은 세션을 z.ai GLM에서 시작 | Claude Code의 `/moai` 명령 |

두 세대는 서로를 업데이트하지 않습니다. 둘 다 `.moai`라는 이름의 폴더를 쓸 수 있으므로, v4는 그 안의 무엇을 바꾸기 전에 마커 파일을 읽어 누구의 폴더인지 가립니다. 두 명령 모두 이름이 `moai`이므로 `moai --version`으로 구별합니다. v4의 첫 줄은 `(rust)`로 끝나고 HeadVer 빌드를 함께 보여 주는데, 개발 빌드는 예를 들어 `moai 4.2650.0-dev+110 (rust)`입니다.

버전은 [HeadVer](https://github.com/line/headver)를 따릅니다. `4`는 세대이고 `<yearweek>`는 빌드한 날의 ISO 주차입니다(`2650`은 2026년 50주차). 개발 빌드는 `4.<yearweek>.<serial>-dev+<빌드 번호>`이고 `<serial>`은 그 주의 다음 릴리스 번호(아직 없으면 0)이며, 한 주의 릴리스는 `.0`부터 번호를 붙이며 각각 `release/v4.<yearweek>.<n>` 브랜치에서 만듭니다. Cargo 패키지 버전은 `4.0.0`이고 `moai --version`의 둘째 줄에 나옵니다.

**지원 플랫폼:** Apple silicon의 macOS(`aarch64-apple-darwin`), Linux x86_64(`x86_64-unknown-linux-gnu`), Windows x86_64(`x86_64-pc-windows-msvc`). Intel macOS와 Linux arm64는 지원하지 않으며, 설치 스크립트는 "Unsupported platform" 메시지를 내고 멈춥니다. Linux 바이너리는 glibc 2.17 이상에서 돌고, Windows 설치에는 Windows PowerShell 5.1 이상이 필요합니다. 릴리스는 세 플랫폼 모두에서 테스트하고 빌드합니다. 대상 호스트는 Claude Code이며, 이는 목표이지 지원 보증이 아닙니다.

이 프로젝트의 문서는 사이트 https://adk.mo.ai.kr 와 그 원본인 이 저장소 `docs-site/`의 Astro 사이트입니다. `npm --prefix docs-site run build`로 빌드합니다.

## 사실 정리

- 이름: MoAI ADK (Agentic Development Kit)
- 저장소: https://github.com/modu-ai/moai-adk
- 라이선스: Apache-2.0 ([LICENSE](LICENSE))
- 구현 언어: Rust, 실행 파일 이름 `moai`
- 버전 형식: `4.<yearweek>.<n>` (HeadVer), 한 주의 릴리스는 `.0`부터 번호를 붙입니다
- 호스트: Claude Code, 같은 런처로 쓰는 z.ai GLM
- 플랫폼: macOS arm64, Linux x86_64, Windows x86_64
- 카드 장부: 로컬 카드(`moai card`)
- 릴리스: 브랜치 `release/v{head}.{yearweek}.{n}` 하나와 `main`으로 가는 풀 리퀘스트 하나, 머지 게이트는 `moai/audit` 커밋 상태
- 이전 세대: Go `moai` 3.x, `v3.*` 릴리스 태그로 제공
- 웹사이트: https://adk.mo.ai.kr

## 자주 묻는 질문

**지금 바로 쓸 수 있나요?**
네. **설치**의 한 줄 명령으로 v4를 설치하거나 소스에서 직접 빌드하면 됩니다. Go 3.x는 `v3.*` 릴리스 태그로 계속 받을 수 있습니다(위의 **상태** 인용문). 거친 부분이 있을 수 있으니 발견하면 알려 주세요.

**어떤 호스트가 필요한가요?**
직접 설치하는 Claude Code입니다. z.ai GLM은 같은 런처에서 `moai glm`으로 씁니다(설치 참고).

**내 홈 폴더의 파일을 바꾸나요?**
v4는 사용자 상태를 `~/.moai/`에 둡니다. 어느 때 그 폴더에 쓰기가 거절되는지는 상태와 호환의 상태 폴더 행에 나옵니다. 관리 파일은 명시적인 plan → apply 단계로만 써집니다(왜 MoAI ADK인가 참고).

## 기여, 지원, 보안

- 기여하기: [CONTRIBUTING.md](CONTRIBUTING.md)
- 질문과 도움: [SUPPORT.md](SUPPORT.md)
- 취약점 비공개 신고: [SECURITY.md](SECURITY.md)
- 행동 강령: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) ([한국어 번역](https://www.contributor-covenant.org/ko/version/3/0/code_of_conduct/))

---

## 스타 히스토리

<a href="https://www.star-history.com/?type=date&repos=modu-ai%2Fmoai-adk">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&theme=dark&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=modu-ai/moai-adk&type=date&legend=top-left&sealed_token=9wFuBO5GMKxHZsaknxlIW3oypXLJlyW1qqq8T--aTRyfp6j9EK9KTR2vJvyAG8AKSs3Lindw7LUt-m-I6ysz9BoV6kdtrKlJYTViQAYR56A_3ie4ZVOqIw" />
 </picture>
</a>
