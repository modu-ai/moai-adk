---
id: SPEC-20261226-glm-key-random-share
title: "GLM 이름 키를 켜진 세션 수로 세어 무작위로 나눠 쓰고 429를 완화해요"
status: approved
revision: 3
created: 2026-12-26
branch: spec/glm-key-random-share-r3-20261226
approval: {by: user, at: 2027-01-02, basis: "2027-01-02 사용자 승인, 리더 채팅", digest: "sha256:be9d686b9c0fe3ebaa5f28d6b9f3516fe49075bbbb2203080bb4212828da6b2b"}
---

# GLM 이름 키를 켜진 세션 수로 세어 무작위로 나눠 쓰고 429를 완화해요

## Intent

사용자 지시(2026-12-21 18:39 KST): glm-1~4를 무작위로 나눠 쓰되, 켜진 세션이 가장 적게 쓰는 키들 가운데 무작위로 하나를 골라요. 보강(2026-12-26): "429가 안 나도록 해야 한다". 사용자 결정(2026-12-26, 리더 채팅): glm-1~4는 모두 다른 계정이고, 세션당 동시 서브에이전트 상한은 4개예요. z.ai의 동시 연결 한도는 계정별인데 숫자는 공개되지 않았어요(공식 문서에서 확인 못 함). 한 세션이 서브에이전트를 여러 개 띄우면 같은 키(같은 계정)에 요청이 몰리므로 시작 때의 나눔만으로는 부족해요. 그래서 세 겹으로 완화해요: (1) 시작 때 이 컴퓨터의 켜진 GLM 세션을 키별로 세어 가장 한가한 키들 가운데 무작위로 하나를 고르고, (2) GLM 세션의 동시 서브에이전트 수와 워크플로 에이전트 수를 4로 제한하고, (3) 그래도 429가 오면 세션이 멈추지 않게 재시도 감시를 켜되 기다림에 상한을 둬요. 지금의 순서 회전(SPEC-20261209-glm-key-rotation REQ-4)은 이 나눔으로 바뀌고 순서 기록은 은퇴해요. `--key` 고정·세션이 키를 끝까지 유지·값이 어디에도 나오지 않음은 그대로예요. 읽는 사람은 GLM 키 여러 개를 등록해 쓰는 사람이에요.

## Docs

`moai key-use glm a,b,c,d`로 묶으면 새 glm 실행이 켜진 세션이 가장 적은 키들 가운데 무작위로 하나를 골라요. `moai glm --key <name>`은 이번 실행만 그 키를 써요. `moai glm`으로 켜는 모든 GLM 세션(레인 포함)은 런처가 넣은 `CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS=4`, `CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS=4`, `CLAUDE_CODE_RETRY_WATCHDOG=1`, `CLAUDE_CODE_RETRY_WATCHDOG_MAX_WAIT_MS=1800000`으로 돌고, 사용자가 셸이나 설정 파일에 정한 값은 그대로 남아요(고정값은 설정 파일의 env에). GLM이 429로 답하면 두 종류를 나눠 봐요. `[1302]`는 잠깐 몰린 것("Rate limit reached for requests")이라 감시가 재시도해요. `[1308]`·`[1310]`은 5시간·주간/월간 사용량을 다 쓴 것("Usage limit reached …", "Weekly/Monthly Limit Exhausted")이라 다시 시도해도 풀리지 않고, 30분의 기다림이 끝나면 요청이 끝나 세션이 안내를 보여 줘요. 이 문장이 참조 문서의 키 절과 README(4개 언어), docs-site 키 페이지(4개 언어)에 들어가요(SYNC).

## Non-goals

- 키 값의 저장·전달 방식 변경: stdin/`--prompt` 전용과 암호화 형식은 그대로예요.
- 실행 중 세션의 키 교체: 불가능하며(SPEC-20261209와 같음) 다시 띄우는 길만 안내해요.
- 429의 자동 감지와 소진 키의 자동 제외: API 오류는 호스트 세션 안에서만 보여서 moai가 신호를 받지 못해요. 소진 키는 다시 묶기(`key-use`)로 목록에서 빼는 것으로 대응해요.
- z.ai 한도 숫자의 조회나 가정: 공식 문서에 동시 연결 한도의 숫자가 없어서(2026-12-26 읽음, 확인 못 함) 초안은 숫자를 쓰지 않아요.
- claude 레인에 네 환경 변수 넣기: 이용자 Claude 계정의 재시도 동작은 바꾸지 않아요.
- docs-site reference 페이지 정리: C-907이 보유해요.
- 켜진 GLM 세션 수에 따라 상한을 더 낮추는 적응형: live 기록이 있어 가능하지만 이 SPEC의 범위를 넘어요. 후속 카드 후보로 Interview Q3에 남겨요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: A real glm launch (`moai glm`, `-a`·`-l` included) whose project binding holds two or more names shall pick uniformly at random one of the names whose live count on this machine is the fewest, replacing the ordered pick of SPEC-20261209-glm-key-rotation REQ-4.
- REQ-2 (REQ-1): IF two or more names tie at the fewest count, THEN the pick shall give every tied name the same chance, drawn from a random source a test can seed.
- REQ-3: Every real glm launch that resolves a named vault key — a bundle pick or a `--key` override — shall create its own live record and hold its exclusive lock while its host runs: a regular private file `glm-key-live/<key name>/<per-session unique name>.live` under the shared HOME state folder, one file per session, its body holding the key name, project, process id and start time and never a value.
- REQ-4: A key's live count shall be the number of its live records whose exclusive lock a shared probe finds held, read from the shared HOME folder so every project on this machine counts together.
- REQ-5 (REQ-4): IF a launcher or its host ends however it ends, THEN the OS shall release the record's lock so the session stops counting · failure: none — a probe never counts a lock the OS has released, and a record left behind by an abnormal exit holds no lock.
- REQ-6 (REQ-1): IF a key has no live record, an unreadable one, or none from a session started before this change, THEN the pick shall read its count as zero and proceed · failure: none — only a pick that cannot proceed at all refuses, with the existing `key_turn_busy` shape.
- REQ-7: The launcher shall keep one machine-wide pick lock — with the turn lock's own rules (create-new private file, retry window, stale recovery) — over the whole critical section in which it sweeps the bundle's keys, reads the counts, picks, creates its own live record and takes the record's exclusive lock.
- REQ-8 (REQ-7): IF the launcher's own live record is locked, THEN the launcher shall release the pick lock and not before it, so concurrent launches never all record the same key and no launch reads counts through a gap.
- REQ-9 (REQ-7): IF the launcher can take a live record's exclusive lock itself, THEN the launcher shall remove that record inside the same critical section and not count it · failure: none — a record that is not a regular file is neither counted nor removed, and a record the launcher cannot lock is left untouched.
- REQ-10: The launcher shall neither read nor write the turn record and its lock again · failure: none — a single-name binding never kept a turn record, so single-name behavior is unchanged.
- REQ-11: `moai key-use glm --clear` shall still remove a leftover turn record and a stale turn lock.
- REQ-12: A glm host launch — `moai glm`, a lane (`-a`, `-l`) included — shall receive `CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS=4`, `CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS=4`, `CLAUDE_CODE_RETRY_WATCHDOG=1` and `CLAUDE_CODE_RETRY_WATCHDOG_MAX_WAIT_MS=1800000` from the launcher, listed by name in `env_keys`.
- REQ-13: A claude host launch shall receive none of the four variables.
- REQ-14 (REQ-12): IF the launching shell's environment already carries a non-empty value of any of the four variables, THEN the launcher shall keep that value and add one note that it did not override it.
- REQ-15: The shipped docs shall tell the reader that a value set in a settings file's `env` block wins over the launcher's injected values, because the host writes each `env` entry into the process environment replacing the value inherited from the shell.
- REQ-16: A dry run, the compose display, `key-which` and `key-status glm` shall show the candidates with their live counts and the picking scheme instead of one next name.
- REQ-17 (REQ-16): A dry run, the compose display, `key-which` and `key-status glm` shall create no live record, remove none and touch no turn state.
- REQ-18: A launch with `--key <name>` shall use exactly that named key and hold that name's live record like any other launch, unless a usable `ANTHROPIC_AUTH_TOKEN` is set in the environment: that value comes first, and `--key` does not replace it · failure: none — a launch whose key comes from the environment variable or an unnamed vault entry records no live record, because no name is known to it.
- REQ-19: No key value shall appear in any output, log, live-record body, vault answer or test assertion.
- REQ-20: A value shall reach the vault only through stdin or `--prompt`, as before.
- REQ-21: The pick distribution, the live records, the counting, the sweep, the pick lock, the `--key` override, the env injection and the value bans shall be pinned by Rust tests that run the built binary with a temporary HOME and an injected seed, and never the user's real vault.
- REQ-22: The README (en, ko, ja, zh), the docs-site keys page (4 locales) and the help text shall describe the random share, the live counting, the guidance to relaunch sessions that predate the change, the settings-file override, and the two 429 kinds — `[1302]` transient and `[1308]`·`[1310]` usage exhausted — written in SYNC.

## Acceptance

- AC-1 (REQ-1, REQ-2): with a fixed seed the pick yields every name of the bundle, and over many seeded runs each name comes up within the distribution bounds the test states · verify: `cargo nextest run --locked --offline --test key_rotation_cli share_`
- AC-2 (REQ-3, REQ-4, REQ-5): two live launches of the same key read count two through their per-session records, a probe after one lock is dropped reads one less, and a launch of another project under the same temporary HOME counts into the same total · verify: `cargo nextest run --locked --offline --test key_rotation_cli live_`
- AC-3 (REQ-7, REQ-8, REQ-9): N launches started together under one pick lock never all record the same key, and a lock-less leftover record is removed by the next pick while a locked record survives · verify: `cargo nextest run --locked --offline --test key_rotation_cli share_ sweep_`
- AC-4 (REQ-12, REQ-13, REQ-14): a plain `moai glm` launch's `env_keys` and fake-host env carry the four variables with 4, 4, 1, 1800000, a preset shell value is kept and noted, and a claude launch carries none · verify: `cargo nextest run --locked --offline --test key_rotation_cli inject_` and `cargo nextest run --locked --offline --test launcher_key_vault`
- AC-5 (REQ-16, REQ-17): a dry run, `key-which`, the compose display and `key-status glm` show candidates with counts, create and remove nothing, and leave the turn state untouched · verify: `cargo nextest run --locked --offline --test key_rotation_cli peek_ status_`
- AC-6 (REQ-10, REQ-11, REQ-18): `moai glm --key b` picks b and holds b's live record, `--clear` removes the binding and any leftover turn record, and no launch reads or writes the turn record · verify: `cargo nextest run --locked --offline --test key_rotation_cli override_ bind_`
- AC-7 (REQ-19): no synthetic value appears in the temporary HOME tree, the fake host's env record or any launcher output · verify: the test sweep in `key_rotation_cli` plus `grep -r <synthetic value> <temp HOME>` quoted in the READY
- AC-8 (REQ-21): the earlier rotation tests pass with their expectations updated for the random pick, and the earlier vault and launcher tests pass unchanged · verify: `cargo nextest run --locked --offline --test key_rotation_cli --test key_vault_cli --test key_names_cli --test key_helper_cli --test launcher_key_vault --test glm_profile_cli --test update_keys_cli`
- AC-9 (REQ-12, REQ-21): the danger path — a real glm launch with a vault key in a temporary HOME — is reproduced at READY by the same harness · manual: the `moai check affected --card <base>..<head>` receipt quotes the `key_rotation_cli` and `launcher_key_vault` runs with their exit codes and log folder; `not_run` until READY
- AC-10 (REQ-15, REQ-22): the README (4 languages), the docs-site keys page (4 locales) and the help text carry the new sentences, same meaning in every language · verify: SYNC 단계에서 각 언어 문장을 나란히 인용해요; READY 시점 `not_run`

## Scope

- write: `src/key_vault.rs`
- write: `src/session.rs`
- write: `src/ops/key_status.rs`
- write: `src/ops/key_which.rs` (REQ-16의 후보 표시에 필요)
- write: `src/ops/key_use.rs` (모듈 문서와 `--clear` 잔여 정리만)
- write: `src/main.rs` (`--key` 도움말 문장과 그 확인 테스트만 — 개정 2, 새 명령·옵션·동작 변경 없음)
- write: `src/ops/key_set.rs` (문서 문장만 — 개정 2)
- write: `tests/key_rotation_cli.rs`
- write: `tests/launcher_glm_key_file.rs` (env_keys 정확 목록 기대 갱신 — REQ-12)
- write: `tests/launcher_roleless.rs` (env_keys 정확 목록 기대 갱신 — REQ-12가 glm 실행 env_keys에 네 변수 이름을 더함)
- write: `tests/product_cli.rs` (같은 기대 갱신 — REQ-12)
- write: `tests/home_write_scan.rs` (live 기록 함수를 나누면서 분류 표의 행만 옮김 — C-1211, REQ-3·REQ-7에 코드를 맞춤)
- write: `.moai/specs/SPEC-20261226-glm-key-random-share/**`
- write: `tests/fixtures/help/` (도움말 줄, `card line-lease`로 잠그고 커밋 뒤 반납)
- write: `README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md` (SYNC)
- write: `docs-site/` 키 페이지 4개 언어 (SYNC; 정확한 경로는 C-907 보유 디렉터리와 겹치지 않게 SYNC에서 확인)
- read-only: `src/glm_settings.rs`
- read-only: `src/help.rs`
- read-only: `tests/areas.toml`
- read-only: `tests/launcher_key_vault.rs`
- forbidden: `Cargo.toml` (무작위는 표준 라이브러리만 — D-3)
- forbidden: `src/lib.rs` (새 소스 파일을 만들지 않아요)

Notes on the scope, outside the path lines: live 기록과 픽 잠금은 이름·프로젝트·pid·시각만 담고 값은 없어요. 테스트와 위험 경로 실행은 임시 HOME만 쓰고, 실제 볼트(`~/.moai/vault`)의 어떤 파일도 열지 않아요. `key-use`·`key-status`·`key-which`의 turn·next 문장이 바뀌어 세 ops 파일이 범위에 있고, 개정 2로 `main.rs`의 `--key` 도움말 문장과 그 확인 테스트, `key_set.rs`의 문서 문장이 write예요(사용자 승인, 2026-12-26). README와 docs-site는 SYNC가 같은 브랜치에서 써요.

## Plan

1. 이 SPEC을 승인 절차로 넘겨요: 승인되면 전문을 SPEC 폴더로 옮겨 쓰고 커밋, `moai spec show`의 approval_digest를 읽어 리더에게 보고, 리더가 사용자 승인을 기록해요. 승인 전에는 구현 파일을 쓰지 않아요(tier 2).
2. 실패하는 테스트 먼저(AC-1, AC-2, AC-3): share_/live_/sweep_ 프리픽스.
3. `src/key_vault.rs`: 세션별 live 기록 만들기·독점 잠금·공유 probe, 개수 세기, 잔여물 치움(잠금을 얻은 파일만), 기계 공용 픽 잠금과 무작위 픽(시드 주입), turn 읽기·쓰기 제거(REQ-10·REQ-11), `unbind`의 잔여 turn 정리 유지.
4. `src/session.rs`: `launch()`가 픽과 함께 live 잠금 파일을 받아 `.status()`가 끝날 때까지 쥐는 구조(자식 대기 경로라 런처가 살아 있는 동안 flock이 유지돼요 — session.rs:1694, 1714-1716; 이 런처에 exec 경로는 없어요), glm 호스트 실행 전부에 네 환경 변수 주입(1697-1710의 glm 분기, 역할 무관), 셸에 이미 있는 값 유지와 노트(1711-1713의 `lane_env` 선례와 같은 규칙), compose·key-which 후보 표시.
5. `src/ops/key_status.rs`(next 대신 후보·개수·방식), `src/ops/key_use.rs`(모듈 문서, `--clear` 잔여 turn 정리 유지).
6. `tests/key_rotation_cli.rs`: share_/live_/sweep_/inject_/peek_/status_/override_/bind_ 확장. `#![cfg(unix)]`, 합성 키만, 임시 HOME만.
7. 도움말 줄(`tests/fixtures/help/*`, `card line-lease`), `cargo fmt --all` → clippy → AC의 nextest 명령 → READY 시점 `moai check affected --card <base>..<head>` bare.
8. READY 노트와 LANE-DONE, 랜딩은 리더. README와 docs-site는 SYNC가 랜딩 전 같은 브랜치에서 써요.

## Risks

- 한 계정의 키를 여러 개 등록하면 나눔 효과가 없어요: 같은 계정의 키는 계정 한도를 함께 쓰므로 키를 바꿔도 계정 사용량은 그대로예요(사용자 결정 2026-12-26으로 glm-1~4는 서로 다른 계정이라 지금 구성에서는 해당 없어요).
- 변경 전에 켜진 세션은 live 기록이 없어 0으로 세어져요: 새 버전 설치 직후에는 켜져 있던 세션이 개수에 안 들어가 고르게 나뉘지 않아요. 기존 세션을 다시 켜면 풀려요 — 문서와 릴리스 안내에 한 줄로 적어요(REQ-22).
- `[1308]`·`[1310]`에서 감시의 동작은 Claude Code의 일반 429 처리로 봐요: 재시도가 이어지지만 reset이 시간 단위라 `MAX_WAIT_MS` 상한이 요청을 끝내요. "Spend limits and exhausted usage credits can end the retries"는 Anthropic 계정 문장이라 GLM 게이트웨이에서의 동작은 미검증이고, 상한이 있으므로 끝없는 기다림은 없어요.
- live 세기는 같은 기계의 flock에서만 유효해요: 원격 기기의 세션은 안 세어요(이 컴퓨터 전체가 범위라는 사용자 지시와 같아요).
- Windows는 이 SPEC의 테스트가 확인하지 않아요(`#![cfg(unix)]`): 세션별 파일의 독점 잠금 probe와 치움, 잠금이 host 끝까지 유지되는 것, cmd 래퍼를 거치는 시작 경로는 Windows에서 검증되지 않았어요. 기존 턴 잠금의 Windows 전용 제거 재시도(key_vault.rs:1742-1760)가 파일 잠금의 OS 차이를 다루는 선례라, 같은 주의를 live 기록에도 적용해요. 유닉스 테스트만으로 무엇이 확인 안 되는지는 이 줄이 답이에요.
- 무작위는 "연달아 같은 이름 금지"를 보장하지 않아요: 대신 픽 잠금 한 구간(REQ-7)이 동시 실행의 몰림을 막고, 기존 `bundle_` 테스트의 순서 기대는 이 변경의 증거로 고쳐요(AC-8).
- `RandomState` 시드는 보안용이 아니라 균등 분배용이에요(D-3).
- 환경 변수 하한: 네 변수의 요구 버전(v2.1.186/217/269/295 이상)은 설치된 2.1.358보다 낮아요. 그보다 오래된 Claude Code에서는 모르는 변수가 무시되므로 동작이 없어질 뿐 망가지지 않아요.
- `key-status`의 `next` 필드가 `candidates`로 바뀌는 응답 모양 변경이에요: 이 필드를 프로그램으로 읽는 곳은 저장소에 없고(`git grep`으로 확인), 기존 테스트 기대를 AC-8에서 갱신해요.
- 상한 4는 무거운 슬라이스를 느리게 해요: 한 레인이 한 번에 띄우는 서브에이전트가 4로 줄어 병렬 확인이 순차에 가까워질 수 있어요. 사용자 결정값이라 그대로 두고, 효과 관찰은 릴리스 뒤 측정 카드에서 해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | live 기록은 세션마다 파일 하나, `<HOME>/.moai/glm-key-live/<키 이름>/<세션별 고유 이름>.live`의 독점 flock이에요 | 키당 파일 하나는 두 번째 세션이 잠글 수 없어 개수가 1을 못 넘어요(1판 REQ-3의 오류). `session-names`의 방식이 비정상 종료를 이미 증명했어요; 몸체에는 이름·프로젝트·pid·시각만 들어가요 | 볼트 안에 두는 개정(볼트의 private-file 규칙과 열린 파일 거절과 부딪혀요) |
| D-2 | 잔여물 치움은 픽 잠금 안에서, 독점 잠금을 얻은 파일만 지워요 | 잠금을 얻었다는 것은 홀더가 없다는 뜻이라 안전해요; 잠긴 파일은 세기만 하고 손대지 않아요 | 치움을 별도 명령으로 빼는 개정 |
| D-3 | 무작위 원천은 표준 라이브러리만(`RandomState` 기반 시드 + 테스트용 u64 시드 주입)이에요 | `Cargo.toml`과 잠금 파일을 안 바꾸고, 균등 분배에는 충분해요 | `rand` 계열 의존성을 더하는 개정 |
| D-4 | 세기·고르기·기록은 기계 공용 픽 잠금 한 구간이에요 | 동시 띄우기가 모두 같은 개수를 보고 같은 키로 몰리는 길을 막고, 세기와 내 기록 사이의 틈을 없애요 | 잠금 없이 개수만 보는 개정(REQ-7이 깨져요) |
| D-5 | 순서 기록(turn record)은 읽지도 쓰지도 않게 은퇴시켜요 | 순서 회전이 없어졌으니 남길 이유가 없어요; 이미 남은 파일은 그대로 두고 `--clear`의 잔여 정리는 유지해요 | turn 기록을 다른 용도로 되살리는 개정 |
| D-6 | `CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS=4`, `CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS=4`를 `moai glm`의 모든 세션에 넣어요 | 사용자 결정 2026-12-26, 리더 채팅. 워크플로 경로는 서브에이전트 상한을 읽지 않으므로 따로 필요하고, glm 호스트 실행은 전부 `launch()`의 glm 분기를 타니 역할 무관 한곳이면 충분해요 | 값이나 적용 범위를 바꾸는 개정(적응형은 후속 카드) |
| D-7 | `CLAUDE_CODE_RETRY_WATCHDOG=1`과 `MAX_WAIT_MS=1800000`(30분)을 glm 세션에 넣어요 | 감시가 429·529를 MAX_RETRIES(기본 10) 넘어 재시도하게 해요; 30분은 문서의 예시값으로 `[1302]` 몰림은 기다려 풀고 `[1308]`·`[1310]`의 시간 단위 reset은 기다리지 않고 끝내 세션이 안내를 보여 줘요 | 3600000(1시간)이나 적응형 값으로의 개정 |
| D-8 | 소진 키의 제외는 자동으로 하지 않고 다시 묶기(`key-use`)로 빼요 | API 오류 신호가 moai에 없어요; `--avoid <name>` 플래그는 선택 사항으로 후보에만 올려요 | `--avoid` 플래그를 더하는 개정 |

## Interview

- Q1: 세션별 파일 이름은 무엇으로 하나요? → A: 프로세스 id, 시작 시각과 무작위 접미를 이은 고유 이름이에요(D-1). 테스트가 같은 프로세스 안에서 둘을 만들 때 접미가 겹치지 않는 것을 확인해요.
- Q2: 잔여물은 언제 누가 치워요? → A: 매 픽의 잠금 구간 안에서, 묶음의 키들에 대해서만, 독점 잠금을 얻은 파일만 지워요(D-2). 치움이 망가진 홀더의 기록을 지우는 길이 없어요(REQ-9).
- Q3: 켜진 GLM 세션 수에 따라 상한을 더 낮추는 적응형은? → A: 이번 SPEC에서 뺴요(Non-goals). live 기록이 있어 나중에 가능하고, 기본값 4 고정으로 효과를 먼저 봐요. 후속 카드로 `max(2, 16÷켜진 GLM 세션 수)` 같은 식을 검토해요.
- Q4: 감시 기다림의 상한은? → A: 1800000(30분, 문서 예시값, D-7). 대안: 3600000(1시간 — `[1302]` 몰림에는 넉넉하나 소진 reset에는 여전히 못 미달), 없음(끝없는 기다림 — 사용자 지시와 반대).
- Q5: 사용자 고정값은 어디에 두나요? → A: 셸 환경이면 런처가 그 값을 유지하고(REQ-11), 설정 파일 env이면 호스트가 그 값을 나중에 덮어 써서(공식 문서 env-vars 111행: "Claude Code writes each `env` entry into the process environment, replacing the value inherited from the shell") 사용자 값이 이겨요(REQ-12). 런처가 설정 파일을 읽지 않는 이유는 관리·프로젝트·로컬·사용자 파일의 병합 규칙을 런처가 따로 재현하면 어긋날 수 있기 때문이에요.
- Q6: 사용량이 끝난 키를 다음 시작 때 빼나요? → A: 자동으로 못 해요(신호가 moai에 없음). 다시 묶기로 빼는 절차를 문서로 안내하고(D-8), `--avoid <name>`은 후보로만.
- Q7: `--key` 실행도 세나요? → A: 세어요(REQ-14). 세지 않으면 개수가 실제보다 적게 나와 나눔이 틀려져요.
- Q8: 락의 수명 근거는? → A: 런처는 호스트를 자식으로 띄우고 `.status()`로 끝까지 기다려요(src/session.rs:1694, 1714-1716). 이 런처의 실행 경로는 `launch()` 하나이고 exec으로 바꾸는 곳은 없어서, 런처 프로세스가 살아 있는 동안 flock이 유지돼요. plain `moai glm`과 레인(`-a`·`-l`)이 같은 `launch()`를 타니 두 경로 모두 동일해요. 잠금 구간의 틈도 REQ-7이 막아요.

## Result

2026-12-28 SYNC, 구현 head는 `f3c0760878253a621246a3f59caaaa9527847051`이에요. 이 head에서 모든 테스트 실행은 heavy slot에서 `--offline --locked --test-threads=4`로 돌렸어요.

이번 변경이 바꾼 것:

- 묶음 픽이 순서 회전에서 무작위 나눔으로 바뀌었어요: 새 실행마다 이 머신에서 켜진 세션이 가장 적은 이름들 가운데 무작위로 하나를 골라요. 세션마다 live 기록 하나(`<HOME>/.moai/glm-key-live/<키 이름>/<세션별 고유 이름>.live`의 독점 flock)로 세고, 세기는 머신 전체라 mo.ai.kr과 moai-adk의 세션이 함께 세어져요(SPEC-20261209-glm-key-rotation REQ-4의 순서 픽은 여기서 은퇴했어요).
- 순서 기록(turn record)은 시작이 읽지도 쓰지도 않아요. `key-use glm --clear`는 남은 순서 기록과 오래된 순서 잠금을 여전히 지워요(REQ-10·REQ-11).
- `moai glm --key <name>`은 동작이 그대로예요(이번 실행만 정확히 그 키) 이번에도 live 기록을 남겨 세기에 들어가요(REQ-18).
- `moai glm`으로 켜는 모든 GLM 세션(레인 포함)에 런처가 네 환경 변수를 넣어요: `CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS=4`, `CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS=4`, `CLAUDE_CODE_RETRY_WATCHDOG=1`, `CLAUDE_CODE_RETRY_WATCHDOG_MAX_WAIT_MS=1800000`. 셸에 이미 비어 있지 않은 값이 있으면 그대로 두고 노트를 남기고, 빈 값은 없는 것과 같고, 설정 파일 `env` 블록이 주입값을 이겨요(REQ-12~REQ-15).
- `key-status glm`과 `key-which`는 묶음에서 `next` 대신 후보와 켜진 수, 고르는 방식을 보여 줘요(REQ-16).
- 도움말 문장을 나눔과 재시도 감시 기준으로 다시 썼고 골든(`tests/fixtures/help/*`)을 재생성했어요.

확인:

- AC-1: met — `cargo nextest run --locked --offline --test key_rotation_cli share_`: share_ 4/4. (AC-1~AC-6의 개수는 2027-01-02 C-1214, head `5bad263185` 기준이에요.)
- AC-2: met — live_ 7/7.
- AC-3: met — share_ sweep_ 7/7.
- AC-4: met — inject_ 4/4(head `5bad263185`)와 `launcher_key_vault` 9/9(구조 정리 커밋 `727fddf3dd` 전의 같은 코드).
- AC-5: met — peek_ status_ 9/9. 묶음의 dry run, `key-which`, `key-status glm`은 이름 하나를 내지 않고 후보만 보여 줘요.
- AC-6: met — override_ bind_ 10/10.
- AC-7: met — 합성 값 `moai-test-ac7-value-alpha`는 host가 받는 env 한곳(`target/leader/ac7/out/host.log`)에만 나오고, 임시 HOME 트리(`target/leader/ac7/home/`)의 grep 일치는 0이에요(2026-12-28 이 세션에서 재확인).
- AC-8: met — 전체 세트 101 run: 101 passed, 3 skipped. C-1214 뒤에는 `key_rotation_cli` 40건(head `5bad263185`), `key_names_cli` 16건, `launcher_key_vault` 9건을 다시 돌려 통과했고, 나머지 대상은 C-1214의 카드 검사 결과를 따라요.
- AC-9: not_run (C-1214의 카드 검사 전) — 판정은 C-1214의 READY 노트에 있는 카드 검사 결과로 해요. 위험 경로 하네스는 `target/leader/ac7/`에서 돌았고(가짜 host `bin/claude`, 임시 HOME, `out/host.log`), C-1214의 삭제 경로(링크한 기록 폴더, 오래된 선택 잠금 정리, 쓰기에 실패한 기록)는 임시 HOME 테스트와 guard-mutant로 돌렸어요.
- AC-10: met (2027-01-02 다시 판정) — 2026-12-28의 met은 틀렸어요: 설정 파일 우선 문장이 README와 키 페이지에 없었고, 도움말에는 REQ-22의 안내 세 가지가 없었어요. 지금은 채우고 항목별로 읽어 확인했어요. 설정 파일 우선 문장은 en "A value set in a settings file's `env` block wins over the values the launcher injects." (`README.md:49`, `setup/keys-and-models.md:35`) / ko "설정 파일의 `env` 블록에 적은 값은 런처가 넣는 값보다 우선합니다." (`README.ko.md:47`, `ko/setup/keys-and-models.md:36`) / ja "設定ファイルの `env` ブロックに書いた値は、ランチャーが設定する値より優先されます。" (`README.ja.md:47`, `ja/setup/keys-and-models.md:36`) / zh "设置文件 `env` 块里写的值优先于启动器注入的值。" (`README.zh.md:47`, `zh/setup/keys-and-models.md:36`)예요. 업데이트 전 세션을 다시 띄우라는 안내, 429 두 종류, 나눔과 켜진 수는 여덟 문서에 있고, `--key` 도움말(`src/main.rs:159`, `tests/fixtures/help/all.txt:325`)은 설정 파일 우선·업데이트 전 세션·429 두 종류·나눔을 말해요. 나눔 문장은 언어별로: en "every new launch picks uniformly at random among the names whose live count on this machine is the fewest" / ko "새 실행마다 이 머신에서 켜진 세션이 가장 적은 이름들 가운데 무작위로 하나를 고릅니다" / ja "新しい起動のたびに、このマシンで起動中のセッション数が最も少ない名前の中から無作為に 1 つを選びます" / zh "每次新启动都会在本机运行中的会话数最少的那些名称里随机挑选一个".

가드 뮤턴트: 새 가드 테스트의 guard-mutant 13줄이 전부 exit 100으로 뮤턴트를 잡고, 대조 실행은 모두 초록이에요. 예: `the_pick_lock_refuses_a_fresh_holder_and_recovers_a_stale_one`.

AC-8에서 고친 기존 기대(SPEC-20261209-glm-key-rotation의 기대) 10개:

| 이전 기대 | 새 기대 | REQ 근거 |
| --- | --- | --- |
| `bundle_three_sequential_launches_pick_a_then_b_then_a`: a→b→a 순서 | `bundle_three_sequential_seeded_launches_repeat_their_seed`: 같은 시드는 같은 이름 | REQ-1·REQ-2 |
| `bundle_two_concurrent_launches_take_different_names_and_end_on_b`: 끝은 b | `..._and_touch_no_turn`: 다른 이름, 순서 상태 안 만짐 | REQ-10 |
| `lock_a_stale_lock_is_removed_once_and_the_launch_proceeds`: 시작이 오래된 잠금을 지움 | `lock_a_stale_turn_lock_is_left_by_launches_and_cleared`: 실행은 두고 `--clear`가 지움 | REQ-10·REQ-11 |
| `lock_a_live_lock_stops_the_launch..._with_key_turn_busy`: 살아 있는 잠금이 거절 | `lock_a_live_turn_lock_is_ignored_by_launches_and_left_by_clear`: 실행이 무시 | REQ-10·REQ-11 |
| `--key b`가 순번 기록을 그대로 둠 | `override_key_b_holds_b_s_live_record_like_any_launch`: b의 live 기록을 잡음 | REQ-18·REQ-10 |
| host 환경이 다음 이름을 갖음 | 고정 시드가 고른 이름이 환경에 들어감 | REQ-18·REQ-10 |
| `--dry-run`·`key-which`가 다음 이름을 보고 | 후보·켜진 수·방식을 보여 줌 | REQ-16·REQ-17 |
| `--clear`가 연결과 순번 기록을 지움 | `bind_no_launch_reads_or_writes_the_turn_record`: 실행은 순서 상태 안 만짐, 잔여 정리 유지 | REQ-10·REQ-11 |
| `status_a_bundle_shows_names_and_next_without_advancing`: 이름과 다음 차례 | `status_a_bundle_names_the_list_without_recording`: 목록만, 기록 없이 | REQ-16 |
| 값 탐색(sweep)이 순서 상태만 봄 | live 기록까지 포함, 값은 설계가 둔 곳에만 | REQ-19·REQ-3 |

구현에서 Plan과 달라진 것:

- `remove_turn_lock_with`는 남겼어요: 픽의 종료 경로가 픽 잠금 파일을 지울 때 그대로 써요(src/key_vault.rs:1981). 이 도우미의 단위 테스트 3개는 픽 잠금 규칙(`pick_lock_removal_waits_out_a_denied_remove_on_windows`, `pick_lock_removal_denied_to_the_window_end_keeps_the_lock`, `pick_lock_removal_tries_once_off_windows_and_on_other_errors`)으로 자리를 옮겼어요.
- `repeated_contention_never_refuses_a_launch`(라이브러리 테스트)는 순번 장치와 함께 지웠어요. 몰려도 거절하지 않는다는 이제 CLI 테스트 `share_concurrent_launches_never_all_record_one_key`와 `bundle_two_concurrent_launches_take_different_names_and_touch_no_turn`이 실어요.

문서 경로 하나: docs-site 키 페이지는 예약이 가정한 `docs-site/content/`가 아니라 `docs-site/src/content/docs/<로케일>/setup/keys-and-models.md`에 있어서, card scope로 네 파일 경로를 더했어요(사유는 ledger event에 있어요).

남은 것:

- 감사와 랜딩은 리더 몫이에요. AC-9의 카드 셋 영수증도 그 단계에서 나와요.
- `--avoid` 플래그와 켜진 세션 수에 따른 적응형 상한은 후속 카드 후보예요(Non-goals).

### 2027-01-02 릴리스 검토 수정 (C-1211)

- live 기록은 `.pending` 이름으로 만들어 잠근 뒤에 `.live`로 이름을 바꿔요(REQ-3·REQ-7·REQ-8). 전에는 만들고 잠그기 전 사이에 다른 실행의 정리가 기록을 지우거나, 개수 조회의 공유 잠금 때문에 실행이 `key_live_unwritable`로 거절될 수 있었어요.
- 먼저 실패 확인: 테스트 커밋 `f9deb78205a1`의 GitHub 카드 검사(run 53222305823)에서 `a_sweep_during_a_record_s_creation_leaves_the_record_counted`와 `a_probe_during_a_record_s_creation_does_not_refuse_the_launch`가 실패하고 `a_published_record_counts_while_its_claim_is_held`는 통과했어요(612개 중 2개 실패). 수정 뒤의 검사 결과는 C-1211의 READY 노트에 있어요.
- 남는 것: 기록을 만들고 이름을 바꾸기 전에 프로세스가 죽으면 `.pending` 파일이 남아요. 세지도 치우지도 않는 작은 파일이에요.
- 문서: README 네 언어에 `ANTHROPIC_AUTH_TOKEN`이 묶음 선택과 `--key`보다 먼저라는 문장, worktrees 네 언어에 머지된 브랜치 삭제, verify ko·ja에 `"max": "auto"` 조건을 더했어요.

### 2027-01-02 키 기록·선택 잠금·표시 수정 (C-1214)

바꾼 것:

- 기록 루트나 키 폴더가 진짜 폴더가 아니면 그 안을 세지도 지우지도 않고, 링크한 루트에는 기록하지 않아요(REQ-9).
- 오래된 선택 잠금(순서 잠금 규칙을 같이 쓰는 잠금 포함)은 `<잠금>.recover` 보호 파일을 잡은 실행만, 잡은 뒤 다시 오래됐다고 확인하고 지워요. 그래서 다른 실행이 방금 만든 잠금은 남아요(REQ-7). 보호 파일도 같은 규칙으로 오래되면 치워서 복구가 계속 막히지 않아요. 남는 좁은 틈: 두 번 연속 비정상 종료한 뒤 두 실행이 동시에 복구하면 겹칠 수 있어요.
- live 기록 내용을 쓰지 못하면 `.pending` 파일을 지우고 `key_live_unwritable`로 멈춰요(REQ-3).
- 묶음의 dry run, 터미널 미리보기, `key-which`, `key-status glm`은 이름 하나(`key_source`·`source`·`name`)를 내지 않고 후보와 켜진 수만 보여 줘요. 첫 키를 읽지 못해도 조회는 성공해요(REQ-16). `--key`와 단일 이름 연결은 이전 그대로예요.
- 도움말, README 네 언어, 세션·키 문서 네 언어: 재시도 감시·30분 상한·동시 실행 4는 기본값이고 셸이나 설정 파일 값이 먼저예요, 환경 토큰이 `--key`보다 먼저예요, `glm`은 실행할 때마다 auto-compact 창을 1000000으로 둬요. 문장은 en "a non-empty value already in the shell is kept, and a value in a settings file's `env` block wins over both" (`tests/fixtures/help/all.txt:335`), README en "(bounded at 30 minutes by default; a value already set in your shell or a settings file is used instead)" / ko "(기다림의 기본 상한은 30분이고, 셸이나 설정 파일에 정한 값이 있으면 그 값을 씁니다)" / ja "（待ち時間の上限は既定で 30 分で、シェルや設定ファイルに指定した値があればそれを使います）" / zh "（等待上限默认 30 分钟；shell 或设置文件里已设的值优先沿用）"예요.

확인(모두 `--offline --locked --test-threads=4`, heavy slot):

- 먼저 실패 확인: 테스트 커밋 `9e097da9fe`의 새 테스트 5개가 모두 실패했고, 표시 테스트 커밋 `1c036a069c`의 새 단언 8개가 실패했어요(69개 중 61개 통과).
- head `5bad263185`: `key_vault`·`launcher_terminal` 라이브러리 테스트, `key_rotation_cli`, `help_layout`, `home_write_scan`을 합쳐 154/154 통과.
- guard-mutant 5건이 모두 exit 100: 실제 폴더 확인 제거(`a_linked_record_folder_is_neither_swept_nor_counted`, `sweep_leaves_what_a_linked_record_folder_points_to`), 루트 확인 제거(`a_linked_live_root_is_refused_and_left_alone`), 쓰기 실패 때 지우기 제거(`a_record_whose_body_cannot_be_written_refuses_and_leaves_no_file`), 잠금 다시 확인 제거(`a_stale_pick_lock_another_launch_replaced_is_not_removed`).
- `not_run`: Windows 실행, docs-site 빌드와 링크 검사.
- NeXT `5b80eed001`과의 `git merge-tree`는 `docs-site/src/content/docs/{,ko/,ja/,zh/}setup/sessions.md` 4개만 충돌해요(NeXT가 옆 줄을 바꿨어요).
