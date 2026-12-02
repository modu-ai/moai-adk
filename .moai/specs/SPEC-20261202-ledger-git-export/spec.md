---
id: SPEC-20261202-ledger-git-export
title: "원장 사건을 사건당 파일 하나로 git 전용 줄기에 내보내요"
status: approved
revision: 1
created: 2026-12-02
approval:
  by: user
  at: 2026-12-02
  basis: "리더 세션의 선택 질문(2026-12-02)에서 사용자가 \"승인 (추천)\" 을 골랐어요. 리더가 장부 결정 노트 12320 에 질문과 답, 대상 digest 를 그대로 적었고 레인은 digest 를 다시 읽어 같은 값을 확인한 뒤 이 블록을 옮겨 적었어요."
  digest: "sha256:11a756ce6173826a845665af9b3be8ff89e586b0cb93ecb791d43c99ee3dc7e0"
---

# 원장 사건을 사건당 파일 하나로 git 전용 줄기에 내보내요

## Intent

원장(카드 장부)은 지금 한 Mac 의 SQLite 한 파일이에요. 백업도 공유도 없어서 "착지했는데 원장은 모른다"가 생기고, 다른 컴퓨터의 세션은 원장을 못 읽어요. 사용자가 2026-11-24 에 "git 이 진실, SQLite 는 사본" 방향(보고서 2026-11-24-next-flow-github-redesign 5.6 절 안 B)을 골랐고, 2026-11-29 에는 "에이전트용 git 설계" 3차 개정(묶음 카드의 마지막 결정 노트 11385)으로 엔진은 git 바이너리, 조율은 Rust, 새 git 라이브러리 0개, 시작은 moai-cli 안의 모듈이라는 방향을 정했어요. 이 SPEC 은 그 첫 단계예요: 원장 사건 하나를 파일 하나로, 저장소의 전용 줄기(git ref)에 덧붙이는 커밋으로 내보내요. 가져오기와 예약 참조는 다음 단계고, 이 SPEC 은 원격 푸시를 하지 않아요.

조사 기록(카드 기준 1): git 쪽은 임시 bare 저장소 실험으로 확인했어요(git 2.54.0, 2026-12-02). `git push <repo> 'refs/heads/main:refs/moai/ledger'` 가 사용자 정의 참조를 만들고(`* [new reference]`), 두 번째 push 가 앞으로만 갱신해요(`1403867..a9825f2`); 강제 없이는 뒤로 못 가요. GitHub 쪽은 공식 문서(docs.github.com REST "Git refs", 2026-12-02 읽음)가 임의 네임스페이스의 ref 존재와 생성("If it doesn't start with 'refs' and have at least two slashes, it will be rejected", "Anything in the namespace is returned, not just heads and tags")을 말하지만, push 의 수용은 문서에 없어요(11-24 보고서의 미확인 항목과 같아요). 그래서 이 단계는 로컬 전용 줄기만 쓰고, GitHub push 실험은 remote_copy 규칙이 원격 복사를 켜는 다음 단계에서 기록된 결정으로 하며, 거절하면 보통 브랜치 `moai/ledger`(refs/heads)로 갈아타는 길을 Risks 에 남겨요. 전용 줄기 모양은 설계 보고서 12.4 원칙 4(엔진 상태는 `refs/heads/` 밖 한 네임스페이스)를 따라 숨은 참조로 정했어요.

## Docs

`moai ledger-export` 을 저장소 안에서 돌리면, 원장의 사건 하나가 파일 하나로 `refs/moai/ledger` 줄기에 커밋돼요. 파일 이름은 `<event_id>-<사건 키>-<payload 해시 앞 12자>.json` 이고, 안에 사건 기록 전부(사건 키, 때, 행위자, 카드, 종류, payload)가 JSON 으로 들어가요. 이미 내보낸 사건은 두 번 쓰지 않아요. 줄기는 앞으로만 움직이고, 비밀 모양의 단어나 이 컴퓨터의 집 경로·세션 id 가 들어간 사건을 만나면 아무것도 쓰지 않고 그 사건 키들을 이름으로 알려요. 어느 출력에도 키 값은 없어요.

## Non-goals

- 원격 푸시를 하지 않아요. 원격 복사는 `remote_copy` 의 기존 규칙(앞으로만, 강제 없음, 기본 꺼짐)을 따르는 다음 단계예요.
- 가져오기(다른 컴퓨터에서 재생)와 예약 참조는 이 SPEC 에 없어요.
- SQLite 를 바꾸지 않아요. 원장은 계속 SQLite 가 쓰고, 내보내기는 읽기만 해요.
- 줄기를 워크트리로 체크아웃 하거나 사람이 볼 화면을 만들지 않아요.
- 사건의 뜻을 해석하거나 골라내지 않아요(모든 사건을 그대로, 순서대로).
- 옛 사건의 재작성이나 원장 마이그레이션은 하지 않아요.

## Requirements

- REQ-1: When `moai ledger-export` runs inside a git work tree, the command shall commit to the dedicated ref `refs/moai/ledger` of the repository of the current directory one JSON file per ledger event not yet exported, named `<event_id>-<sanitized event key>-<first 12 hex of the payload sha256>.json` and holding the event's full record (`event_id`, `event_key`, `at`, `actor`, `card_id`, `kind`, `payload`).
- REQ-2 (REQ-1): IF a file of that name already exists on `refs/moai/ledger`, THEN the command shall write nothing for that event and report it as already exported.
- REQ-3 (REQ-1): IF the ref moved after the command read it, THEN the command shall reread it, recompute the not-yet-exported set and retry.
- REQ-4 (REQ-1): IF an event record holds a word with the shape of a secret, or this machine's HOME path, or a session id of this machine, THEN the command shall refuse the whole export, name those event keys, and write no file.
- REQ-5 (REQ-1): IF the current directory is not inside a git work tree, THEN the command shall refuse and write nothing.
- REQ-6: While the export runs, the command shall read the ledger events read-only and write nothing to the HOME state. · failure: none — the ledger is the truth this change backs up.
- REQ-7: The command shall leave every ref, file and command output other than `refs/moai/ledger` and its own answer untouched. · failure: none — the ref and its files are the only writes.
- REQ-8 (REQ-3): IF the ref moves on three consecutive attempts, THEN the command shall refuse without moving the ref backwards or rewriting an exported file.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-7): 임시 저장소와 임시 원장(사건 3개)에서 첫 실행이 `refs/moai/ledger` 를 만들고 사건 파일 3개를 커밋해요. 다시 실행하면 아무것도 새로 쓰지 않고 3건을 이미 내보냄으로 알려요. 사건을 하나 더하면 다음 실행이 그 파일 하나만 더해요. 같은 사건을 두 번 쓰지 않아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test card -E 'test(ledger_export_cli::export_appends_one_file_per_event_and_never_twice)'`
- AC-2 (REQ-3, REQ-8): 줄기가 실행 도중에 움직이면 명령이 다시 읽고 계산해요(경합을 만들어 두 번째 시도가 이기는 임시 원격으로), 세 번 넘게 어긋나면 줄기를 뒤로 옮기지 않고 거절해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test card -E 'test(ledger_export_cli::a_moved_ref_is_reread_and_never_moved_backwards)'`
- AC-3 (REQ-4): 비밀 모양 단어, 집 경로, 세션 id 를 넣은 사건이 있으면 명령이 그 사건 키들을 이름으로 거절하고 파일을 하나도 쓰지 않아요. 건강한 사건의 파일 어디에도 비밀 모양·집 경로·세션 id 가 없어요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test card -E 'test(ledger_export_cli::an_event_with_a_secret_or_home_path_refuses_the_export)'`
- AC-4 (REQ-5, REQ-6, REQ-7, REQ-8): git 밖에서는 거절해요. 원장 SQLite 파일의 바이트는 실행 전과 같고(읽기만), 다른 ref 와 명령 출력은 그대로예요. · verify: `cargo nextest run --offline --locked --test card -E 'test(ledger_export_cli::the_export_refuses_outside_a_work_tree_and_reads_the_ledger_read_only)'`
- AC-5 (REQ-1, REQ-2, REQ-3, REQ-4): 기존 동작이 보존돼요. `card export`, 원장 명령들의 기존 테스트와 도움말 골든이 기대값 변경 없이 통과해요. · verify: `cargo nextest run --offline --locked --test card --test card_export_cli --test help_layout -E 'test(ledger_workflow::) | binary(=card_export_cli) | binary(=help_layout)'`

## Scope

- write: `src/ops/ledger_export.rs`
- write: `src/main.rs`
- write: `src/ledger/**`
- write: `tests/ledger_export_cli.rs`
- write: `docs/design-review/appendix/operations/ledger_export.md`
- write: `.moai/specs/SPEC-20261202-ledger-git-export/spec.md`
- line-lease: `src/help.rs`
- line-lease: `tests/fixtures/help/*.txt`
- line-lease: `tests/areas.toml`
- line-lease: `tests/fixtures/state_folder_literals/allow.tsv`
- line-lease: `tools/repo_scans.json`
- read-only: `src/card/export_dir.rs`
- read-only: `src/card/note.rs`
- read-only: `src/identity.rs`
- forbidden: `CLAUDE.md`
- forbidden: `.moai/project.yaml`

## Plan

1. 조사 기록을 카드 노트와 이 SPEC 의 Intent 로 남겨요(위 조사 기록).
2. RED: `tests/ledger_export_cli.rs` 에 임시 저장소·임시 원장 픽스처로 AC-1..AC-4 의 시험을 먼저 써서 지금 바이너리에서 실패하는 것을 기록해요. 어떤 소스 변경보다 RED 커밋을 먼저 해요.
3. GREEN: 사건 읽기(`src/ledger` 의 읽기 API), 사건 기록을 JSON 파일로 만드는 조각(이름 규칙·비밀 화면), git 쪽은 바이너리(`update-ref --stdin` 의 old 값 비교 한 줄, `hash-object`·`mktree`·`commit-tree` 또는 임시 색인 없는 커밋 만들기)로, 명령 파일 `src/ops/ledger_export.rs` 와 `main.rs` 등록으로 이어요. 도움말 세 줄과 골든 8개, 명령 조각 문서는 줄 리스로 써요.
4. 위험 경로: 임시 HOME 의 임시 원장과 임시 저장소에서 실제 바이너리로 경합(줄기를 옮겨 두고 실행)과 비밀 거절을 실행해요. 실제 HOME 과 실제 원장은 열지 않아요.
5. READY: `cargo fmt --all`, `cargo clippy`, `moai check affected --card`, 새 가드 시험의 뮤턴트.

## Risks

- github.com 의 push 가 사용자 정의 참조를 받는지는 문서에 없어요. 이 SPEC 은 로컬만 써서 노출이 없고, 다음 단계의 원격 복사가 거절하면 기록된 결정으로 보통 브랜치 `moai/ledger`(refs/heads)로 갈아타요. 갈아타는 비용은 ref 이름 하나예요.
- 사건 기록에는 노트 본문이 payload 로 들어가요. 비밀 화면을 통과한 노트도 집 경로·세션 id 가 섞였을 수 있어서, 내보내기 화면이 그 둘을 한 번 더 거르고, 그래도 새는 것은 AC-3 의 시험이 잡아요.
- `refs/moai/ledger` 는 숨은 참조라 `git branch` 에 안 보여요. 보는 명령(`git for-each-ref refs/moai`)을 문서와 도움말에 이름으로 남겨요.
- payload 가 커질수록 파일이 커져요(노트 1 MiB 한도). 사건당 파일이라 커밋이 커지지는 않아요.
- `src/main.rs` 는 여러 카드가 예약 중이에요(원장 기록의 겹침 답). 나중에 랜딩하는 쪽이 머지해요.
- Windows 의 경로 문자(사건 키의 `:`)는 파일 이름에서 `-` 로 바꿔 저장해요(파일 이름 규칙이 정리해요).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 전용 줄기는 숨은 참조 `refs/moai/ledger` 예요(refs/heads 밖). | 설계 보고서 12.4 원칙 4(엔진 상태는 refs/heads 밖 한 네임스페이스)와 이 카드의 로컬 전용 범위. GitHub push 수용은 다음 단계의 기록된 실험 몫. | 보통 브랜치 `moai/ledger` 로 갈아타는 개정 |
| D-2 | 파일 이름은 `<event_id>-<sanitized event key>-<payload 해시 앞 12자>.json` 이고 사건 키는 파일 안에 그대로 남아요. | event_id 가 유일해서 이름이 절대 겹치지 않고(11-24 보고서 5.6 실험과 같은 결론), 같은 payload 면 같은 이름이라 REQ-2 의 중복 판정이 값 하나예요. | 개정 |
| D-3 | 줄기 이동은 `git update-ref` 의 old 값 비교 한 번이고, 경합은 다시 읽고 세 번까지예요. | 설계 보고서 4.1 원칙 3(CAS 한 번)과 4.6 ExactlyOnce. | 개정 |
| D-4 | 비밀·집 경로·세션 id 화면은 조용히 지우지 않고 전체 거절로 알려요. | 원장이 진실이면 사본도 진실이어야 해요. 조용한 지우기는 기록을 바꿔요. | 지우기로 바꾸는 개정 |
| D-5 | 이 SPEC 은 로컬 내보내기만 해요. 원격 복사는 remote_copy 규칙의 다음 단계예요. | 카드 본문의 순서(내보내기 → 가져오기 → 예약 참조)와 remote_copy 기본 꺼짐. | 원격 복사를 더하는 개정 |
| D-6 | 명령 이름은 `moai ledger-export`, 조율은 Rust, git 은 바이너리 호출, 새 git 라이브러리 0개예요. | 사용자 결정 노트 11385(2026-11-29, C′: moai-cli 안의 모듈로 시작). | 개정 |

## Interview

- Q1: 원장을 어디에 둘까요? → A: "git 이 진실, SQLite 는 사본"(안 B). 순서는 내보내기 → 가져오기 → 예약 참조. 2026-11-24 리더 대화의 선택 질문.
- Q2: 에이전트용 git 설계를 어떻게 진행할까요? → A: "진행, 0·1단계 카드부터". 엔진은 git 바이너리, 조율은 Rust, 새 git 라이브러리 0개, moai-cli 안의 모듈로 시작, 통합 브랜치 NeXT 그대로. tier 2 단계는 SPEC마다 따로 승인. 2026-11-29 묶음 카드의 마지막 결정 노트 11385, 질문 도구로 사용자가 직접 고름.
- Q3: 이 설계서(개정 1)를 승인할까요? → A: 승인(추천안). 2026-12-02 리더 세션의 선택 질문. 같은 답에서 리더가 참고 사항을 기록했어요: 참조를 만들고 옮기는 일은 위험 경로라서, READY 에 임시 저장소에서 실제로 돌린 기록(CAS 경합 재시도, 비밀이 섞인 사건은 아무것도 쓰지 않는 경우)을 Rust 테스트로 넣고 새 가드 테스트마다 guard-mutant 줄을 붙여요.
