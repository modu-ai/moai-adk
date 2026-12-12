---
id: SPEC-20261128-docs-capture
title: "Docs captured while developing: a user-facing Docs section in new SPECs, copied to docs/guide/_inbox, listed by docs-status and collected by docs-collect"
status: approved
revision: 1
created: 2026-11-28
approval:
  by: user
  at: 2026-11-28
  basis: "리더 결정 노트 11118: 사용자가 리더 창의 선택 질문에서 \"권장값 그대로 승인\"을 직접 골랐어요(2026-11-28, 갈림길 노트 11105 에 대한 답). D-1 (a), D-2 (a), D-3 (a), D-4 (a), D-5 (a), D-6, D-8, D-7 은 이 SPEC 에서 고르지 않음."
  digest: "sha256:929ec02b5e54c51081892a06913fe32688cbd09ac9e11af2d159297d31b864b9"
---

# Docs captured while developing: a user-facing Docs section in new SPECs, copied to docs/guide/_inbox, listed by docs-status and collected by docs-collect

## Intent

moai-adk가 만든 기능은 나중에 README 와 온라인 문서가 되어야 하는데, 리더 세션은 압축되면 기억을 잃어요(사용자 요청 2026-11-22, "시간이 지나면 기억을 너가 못할 거 같아서"). 그래서 **개발하면서 사용자용 글을 모아요**. 새 SPEC 은 에이전트용 본문 옆에 사용자가 읽는 `## Docs` 절(무엇이 바뀌었는지, 어떻게 쓰는지, 예 하나, 어느 개념에 속하는지)을 두고, 그 절은 랜딩 때 `docs/guide/_inbox/<SPEC id>.md` 로 모여요. `moai docs-status` 는 아직 안내서에 합치지 않은 항목을 보여 주고, `moai docs-collect` 는 SPEC 마다 사용자용 글 한 덩어리(출처 SPEC id 포함)를 한 번에 내놓아요. 이 출력은 마지막 카드(온라인 문서와 README)가 바로 쓰는 재료예요.

새 검사를 한꺼번에 켜면 기존 SPEC 566 개 가운데 `## Docs` 가 있는 1 개(`SPEC-20261122-nonstop-lane`)를 뺀 565 개가 한꺼번에 걸려요. 그래서 이 SPEC 은 (1) 날짜 기준(`created` 가 2026-11-29 이상인 SPEC 에만 적용), (2) `spec check` 에서는 경고만, (3) 랜딩 검사는 `observe` 로 시작하고 `enforce` 로 바꾸는 것은 기록된 결정으로 해요. 기존 SPEC 을 고쳐 쓰는 일은 하지 않아요.

## Docs

랜딩한 뒤 사용자가 읽는 내용이에요.

- 새 SPEC 에는 `## Docs` 절이 있어요. 사용자 눈으로 쓴 짧은 글이에요: 무엇이 바뀌었는지, 어떻게 쓰는지, 예 하나, 어느 개념에 속하는지. 사용자에게 보이는 변화가 없으면 한 줄 `none: <이유>` 로 적어요(이유는 20자 이상).
- `moai docs-inbox <SPEC id>` 는 그 절을 `docs/guide/_inbox/<SPEC id>.md` 에 써요. 랜딩 검사는 그 파일이 SPEC 의 절과 같은지 봐요.
- 랜딩 검사는 기본(`observe`, 키가 없을 때도)으로는 랜딩하고 답의 `docs_would_refuse` 로 알려 줘요. 프로젝트 프로필에서 `work_flow.docs_gate: enforce` 를 고르면 랜딩을 거절하고 돌릴 명령을 알려 줘요. 2026-11-29 전에 만든 SPEC 과 `.moai/specs/` 안만 바꾸는 랜딩은 검사하지 않아요.
- `moai docs-status` 는 안내서에 아직 합치지 않은 항목(받은편지함에 있는 것, 어디에도 없는 것)을 보여 줘요. 합친 항목은 안내서 쪽 문서의 `sources:` 머리말에 SPEC id 가 적혀 있어요.
- `moai docs-collect` 는 SPEC 마다 사용자용 글 한 덩어리와 출처 SPEC id 를 JSON 으로 내놓아요. 예: `moai docs-collect --spec SPEC-20261122-nonstop-lane`.

## Interview

- Q1: 무엇을 만드나요? → A: 카드 본문(사용자 요청 2026-11-22)의 설계를 SPEC 으로 옮겨요: SPEC 의 `## Docs` 절, 랜딩 때의 검사와 받은편지함, 개념별 안내서 `docs/guide/`, 합치지 않은 항목을 보는 명령. 문서 사이트 생성기는 사용자가 나중에 골라요(카드 노트 6306: 이 카드에서 조사해 추천하고 고르기 전에 사용자께 물어요).
- Q2: 이미 있는 것은요? → A: tip `0a24072b42` 에서 읽었어요. `## Docs` 를 읽는 코드와 `docs/guide`, `_inbox`, `docs status` 는 없어요(`git grep`, `git ls-tree`). `spec_doc.rs` 는 `## Docs` 를 모르는 절이라 `section_unknown` 경고를 내요. SPEC 566 개 가운데 `## Docs` 가 있는 것은 `SPEC-20261122-nonstop-lane` 하나뿐이에요. 랜딩은 `src/card/land.rs` 가 `spec_link::done_refusal_at_tip` 으로 SPEC 을 후보 헤드에서 읽고 오류가 있으면 거절해요. 새로 막는 검사는 `observe` 로 시작하는 선례가 있어요(`work_flow.land_verdict`, `src/profile.rs`).
- Q3: 카드와 다른 점은요? → A: 카드는 "랜딩이 Docs 절을 복사한다"고 했어요. 랜딩은 리뷰한 헤드를 한 번의 비교·교환으로 옮기는 일이라 랜딩이 새 커밋을 만들면 리뷰한 것과 랜딩한 것이 달라져요. 그래서 레인이 `docs-inbox` 로 파일을 자기 커밋에 넣고 랜딩은 그 파일이 맞는지만 봐요(D-1, 이 초안의 제안이고 사용자가 골라요).
- Q4: 사용자에게 남은 질문은요? → A: D-1~D-8 이에요. 기본값으로 진행하면 아래 Decisions 그대로예요. 이 문서는 승인을 스스로 적지 않아요.

## Non-goals

- 안내서 본문을 쓰기, 기존 SPEC 을 고쳐 쓰기, 개념 지도와 용어집의 내용(문서 씨앗 `~/.moai/reports/moai-adk/docs-seed-2026-11-22/` 을 안내서로 옮기는 일은 마지막 카드의 몫).
- 문서 사이트 생성기를 고르기나 사이트를 게시하기(조사와 추천은 별도 보고서이고 선택은 사용자 몫, 게시는 릴리스 단계).
- 카드 번호가 든 글을 안내서에 싣기(문서는 카드 번호를 쓰지 않아요).
- `enforce` 를 기본으로 켜기(기록된 결정 뒤에만).

## Requirements

REQ-1~REQ-4 는 조각 S1(SPEC 형식과 `spec check`), REQ-5~REQ-8 은 조각 S2(받은편지함과 두 명령), REQ-9~REQ-12 는 조각 S3(랜딩 검사)예요.

- REQ-1: When a SPEC holds a `## Docs` section, `moai spec check` shall read it as a known section and not report `section_unknown` for it · failure: none — a SPEC without the section reads as before.
- REQ-2: When a SPEC whose `created` date is on or after 2026-11-29 has no `## Docs` section, or one with only blank lines, `moai spec check` shall report the warning `docs_missing` and exit 0 · failure: none — a warning never changes the exit code.
- REQ-3: When the `## Docs` section names a card (`C-` followed by digits), `moai spec check` shall report the warning `docs_card_number` · failure: none — a warning never changes the exit code.
- REQ-4: When `moai spec new` writes a template, the template shall hold a `## Docs` section that tells the writer what to put in it · failure: none — the template is a fixed text.
- REQ-5: When `moai docs-inbox <SPEC id>` runs and the SPEC's `## Docs` section holds user text, the command shall write `docs/guide/_inbox/<SPEC id>.md` with a header (SPEC id, title, created, sha-256 of the section; no status, so a later status change never makes an honest file look stale) and the section text, and nothing else · failure: none — rerunning with the same SPEC writes the same bytes.
- REQ-6 (REQ-5): IF the SPEC does not exist, has no `## Docs` section or only `none: <reason>`, or `docs/guide`, `docs/guide/_inbox` or the target file is a link or not a regular file, THEN `moai docs-inbox` shall refuse and write nothing.
- REQ-7: When `moai docs-status` runs, the command shall list each `docs/guide/_inbox/*.md` item with its SPEC id and title as unfolded, and each SPEC with user text in `## Docs` that is neither in the inbox nor named in a `sources:` list of a page below `docs/guide/` as missing, writing nothing · failure: none — an absent `docs/guide` lists no items and exits 0.
- REQ-8: When `moai docs-collect` runs, the command shall print one block per SPEC with user text in `## Docs` (SPEC id, title, status, created, the text verbatim, where it stands: `inbox`, `folded` or `spec`), sorted by SPEC id, and the SPECs that say `none: <reason>` with their reasons, writing nothing · failure: none — `--spec <id>` prints only that SPEC.
- REQ-9: When `moai card land` or `moai card land-batch` lands a head whose card changes the repository outside the SPEC folder and whose SPEC was created on or after 2026-11-29, the command shall check the SPEC at the head for a `## Docs` section and for an inbox file equal to what `docs-inbox` would write · failure: none — the check reads objects at the head and writes nothing.
- REQ-10 (REQ-9): IF the SPEC has no `## Docs` section, or the inbox file is absent or differs, THEN the landing shall be refused with the reason and the command to run, when `work_flow.docs_gate` is `enforce`.
- REQ-11 (REQ-9): IF `work_flow.docs_gate` is `observe` or absent, THEN the landing shall go on, its answer carrying the refusal it would have had under `enforce`.
- REQ-12: When a landing changes only paths below `.moai/specs/`, or its SPEC says `none: <reason>` with a reason of at least 20 characters, or the SPEC was created before 2026-11-29, or the card names no SPEC, the command shall not apply the Docs check · failure: none — the exemptions are the rule's own edge.

## Acceptance

- AC-1 (REQ-1): a SPEC with `## Docs` gives no `section_unknown` for it and a SPEC with another unknown `##` heading still does. · verify: `cargo nextest run --locked --offline --test spec_docs_cli`
- AC-2 (REQ-2, REQ-3): a SPEC created on 2026-11-29 without the section or with a blank one warns `docs_missing`, one created on 2026-11-28 does not, one with `none: <reason>` does not, a section that names a card (the letter C, a dash and digits) warns `docs_card_number`, and every exit code is 0. · verify: `cargo nextest run --locked --offline --test spec_docs_cli`
- AC-3 (REQ-4): both templates written by `moai spec new` hold the `## Docs` section and the new SPEC passes `spec check` with no `docs_missing`. · verify: `cargo nextest run --locked --offline --test spec_docs_cli`
- AC-4 (REQ-5, REQ-6): `docs-inbox` on a temporary project writes the file with the header and the section verbatim, twice gives the same bytes, and refuses a missing SPEC, a missing or `none:` section and each of the three link cases (folder, `_inbox`, target) without writing. · verify: `cargo nextest run --locked --offline --test docs_inbox_cli`
- AC-5 (REQ-7): `docs-status` lists an inbox item as unfolded, a SPEC with text in `## Docs` that is in no inbox and no `sources:` as missing, and a page whose `sources:` names the SPEC takes it out of both lists. · verify: `cargo nextest run --locked --offline --test docs_status_cli`
- AC-6 (REQ-8): `docs-collect` prints the blocks sorted with the text byte for byte, the `none:` SPECs with their reasons, and `--spec` filters to one. · verify: `cargo nextest run --locked --offline --test docs_collect_cli`
- AC-7 (REQ-9, REQ-10, REQ-12): in a temporary ledger and repository, under `enforce` a code landing of a SPEC created on 2026-11-29 without `## Docs` is refused naming the SPEC, one with the section but a missing or stale inbox file is refused, one with both lands, and a SPEC-only slice, a `none:` SPEC, a SPEC created on 2026-11-28 and a card without a SPEC land. · verify: `cargo nextest run --locked --offline --test card card_land_docs_cli`
- AC-8 (REQ-11): the same refusal cases under `observe` and with no `docs_gate` land and the answer carries the would-be refusal. · verify: `cargo nextest run --locked --offline --test card card_land_docs_cli`
- AC-9 (REQ-5, REQ-7, REQ-8): each new command is a file-op with its operations document, help row, example and goldens. · verify: `cargo nextest run --locked --offline --bin moai-cli operations_doc_matches_code help_table_names_every_command_once every_command_has_examples`; `cargo nextest run --locked --offline --test help_layout`
- AC-10 (REQ-1…REQ-12): one mutant per gate and per refusal path (docs_missing date edge, card number, exempt `none:`, link refusal, stale compare, SPEC-only exemption, observe versus enforce), each turning a named test red, is restored. · verify: manual: the mutant table in the Result, one `guard-mutant:` line per mutant in the READY note.

## Scope

- write (slice S1): `.moai/specs/SPEC-20261128-docs-capture/**`, `src/spec_doc.rs`, the `spec new` template (`src/spec.rs` or where the template text lives), `tests/spec_docs_cli.rs`.
- write (slice S2): new `src/ops/docs_inbox.rs`, `src/ops/docs_status.rs`, `src/ops/docs_collect.rs` (each with its own unit tests), new `src/docs_capture.rs` (the rules the three commands share), `src/spec_doc.rs`, `src/lib.rs` by line lease, `docs/design-review/appendix/operations/docs_inbox.md`, `docs_status.md`, `docs_collect.md`, `spec.md`, `docs/guide/README.md`, `tests/docs_inbox_cli.rs`, `tests/docs_status_cli.rs`, `tests/docs_collect_cli.rs`.
- write (slice S3, tier 2): `src/card/spec_link.rs`, `src/card/land.rs`, `src/card/land/batch.rs`, `src/docs_capture.rs`, `src/spec_doc.rs`, `tests/card/card_land_docs_cli.rs`, `tests/card/main.rs`, `tests/docs_inbox_cli.rs`, `docs/design-review/appendix/operations/docs_inbox.md`, `docs/guide/README.md`, `docs/guide/_inbox/`; the profile key `work_flow.docs_gate` in `src/profile.rs` and `docs/design-review/appendix/operations/card.md` by line lease.
- line lease only (shared files): `src/help.rs`, `tests/fixtures/help/*.txt`, `src/profile.rs`, `tests/areas.toml`, `tools/repo_scans.json`, `skills/moai/references/source-manifest.json` when a skill text changes.
- read-only: `src/card/landed.rs` (`show_at`), `src/ops/spec.rs`, `docs/guide/` of the tip.
- forbidden: existing SPEC files (no mass edit), `skills/moai/**` and `CLAUDE.md` text (a skill line about Docs waits for the SPEC approval of a later slice), the real HOME and the real ledger.

## Plan

조각 순서: S1 → S2 → S3. 각 조각은 RED 부터이고 임시 프로젝트와 임시 레저만 써요.

1. **이 개정(조각 S0)**: SPEC 초안을 쓰고 `moai spec check` 를 돌려 SPEC-READY 에서 멈춰요. 이 변경은 랜딩 게이트를 건드려서 tier 2 이므로 사용자 승인이 필요해요. 승인은 레인이 적지 않아요.
2. **S1**: `spec_doc.rs` 에 `Docs` 를 알려 진 절로 더하고(순서와 중복 검사는 다른 절과 같게), `created` 가 2026-11-29 이상인 SPEC 에 `docs_missing`, `docs_card_number` 경고를 더해요. 템플릿 둘에 `## Docs` 를 더해요. 기존 SPEC 566 개에 새 오류가 없음을 `moai spec check` 전체 실행으로 확인해 숫자를 Result 에 적어요(전후 비교, 오류 수 같음).
3. **S2**: `docs-inbox`(레인 쪽 쓰기, 임시 파일 + 이름 바꾸기, 링크 거절), `docs-status`, `docs-collect`(읽기 전용, 상한과 링크 거절), 안내서 시작 문서 `docs/guide/README.md`(받은편지함과 합치기 규칙: 합친 쪽 문서가 머리말 `sources:` 에 SPEC id 를 적고 받은편지함 파일을 지워요).
4. **S3**: `spec_link` 에 랜딩 때 Docs 검사를 더하고 `land`, `land-batch` 가 같이 써요. 범위 비교는 랜딩이 이미 쓰는 base 와 head 를 그대로 써요. `work_flow.docs_gate` 는 `observe`(기본)와 `enforce` 이고 검증은 `land_verdict` 와 같은 형식이에요. `observe` 동안 기록한 "거절했을 숫자"를 Result 에 적어 `enforce` 결정의 근거로 삼아요.
5. **조사(별도)**: 문서 사이트 생성기 조사와 추천은 저장소를 바꾸지 않는 보고서예요(카드 노트 6306). 이 SPEC 의 조각이 아니고 `~/.moai/reports/moai-adk/` 에 두며 선택은 사용자 몫이에요.
6. 검증은 AC 의 verify 명령을 적힌 그대로 슬롯에서 돌리고, 가드 뮤턴트는 새 가드마다 하나씩 `guard-mutant:` 줄로 적어요. 마지막에 `moai check affected --card` 한 번이에요.

## Risks

- 랜딩이 막히는 마찰: 그래서 `observe` 로 시작하고, 내부 변경은 `none: <이유>` 로 비켜 가요. `none:` 이 남용되면 `docs-collect` 가 이유와 함께 모두 보여 줘서 눈에 띄어요.
- 받은편지함 파일이 SPEC 과 어긋남: 랜딩이 같은 바이트인지 비교해 거절하고(또는 `observe` 가 알려 줘요), `docs-inbox` 를 다시 돌리면 고쳐져요. 두 레인이 서로 다른 SPEC 의 파일을 쓰므로 병합 충돌은 없어요.
- 날짜 기준이 어색함: 2026-11-29 는 이 SPEC 이 만들어진 다음 날이에요. 상수 하나이고 D-3 에서 바꿀 수 있어요.
- `## Docs` 가 사용자용 글이 아니라 에이전트 말투가 됨: 형식은 검사하지 않아요(한 줄이라도 있으면 통과). 글의 질은 리뷰와 마지막 카드의 몫이에요.
- `created` 는 쓰는 사람이 고칠 수 있고 `spec new --date` 도 있어서 SPEC 을 과거 날짜로 만들어 2026-11-29 기준을 피할 수 있어요. 리뷰어가 `created` 가 만든 커밋 날짜와 맞는지 봐요. 조각 S1 을 구현할 때 기준 날짜를 S1 의 랜딩 날짜로 옮길지 승인할 때 정해요(D-3).
- 이 작업 카드의 기준 1("Docs 없는 랜딩은 거절")과 기준 2("랜딩이 절을 복사")는 D-1, D-4 의 선택과 다르게 읽혀요. 승인 뒤에 선택한 문장으로 카드 기준을 고쳐 써요(`criterion-add`)
- 기존 SPEC 566 개: 이 SPEC 은 건드리지 않아요. `docs-status` 가 `## Docs` 가 있는데 안내서에 없는 것만 "missing" 으로 보여 줘서 지금은 `SPEC-20261122-nonstop-lane` 하나예요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 레인이 `docs-inbox` 로 받은편지함 파일을 자기 커밋에 넣고, 랜딩은 그 파일이 SPEC 의 절과 같은지만 봐요(기본값). 선택지: (a) 랜딩이 복사해 새 커밋을 만듦(카드 본문의 문장) / (b) 레인이 복사하고 랜딩이 검사. 대가: (a) 는 리뷰한 헤드와 랜딩한 헤드가 달라져요, (b) 는 레인이 명령 한 줄을 더 돌려요 | 랜딩은 리뷰한 헤드를 한 번의 비교·교환으로 옮겨요(`CLAUDE.md` 흐름 7) | 조각 S2, S3 만 되돌려요 |
| D-2 | 사용자에게 보이는 변화가 없으면 `## Docs` 에 한 줄 `none: <이유>`(이유 20자 이상)로 비켜 가요(기본값). 선택지: (a) 비켜 가기 허용 / (b) 모든 SPEC 에 글을 요구. 대가: (a) 는 남용 위험(`docs-collect` 가 이유를 모두 보여 줘요), (b) 는 테스트·내부 정리 SPEC 에도 억지 글이 생겨요 | SPEC 566 개 가운데 많은 수가 내부 변경이에요 | 규칙 한 줄 |
| D-3 | 적용 날짜는 SPEC 의 `created` 가 2026-11-29 이상이에요(기본값). 선택지: (a) 날짜 기준 / (b) 새 SPEC 에만이 아니라 모든 SPEC 에 경고 / (c) 오류로 시작. 대가: (b) 는 경고 565 개, (c) 는 한꺼번에 오류예요 | 리더 지시: 오류가 아니라 경고로 시작하거나 새 SPEC 에만 적용, 기존 SPEC 을 한꺼번에 고치지 않아요 | 상수 하나 |
| D-4 | 랜딩 검사는 `work_flow.docs_gate: observe`(기본값)로 시작하고 `enforce` 로 바꾸는 것은 기록된 결정이에요. 선택지: (a) observe 로 시작 / (b) 바로 enforce(카드 기준 1 의 문장). 대가: (a) 는 한동안 거절이 아니라 알림이에요 | SPEC 템플릿 규칙("새로 막는 검사는 observe 로 시작")과 `land_verdict` 선례 | 키 값 하나 |
| D-5 | 합쳤는지는 안내서 쪽 문서의 머리말 `sources: [SPEC id, …]` 로 알아요(기본값). 합친 쪽이 받은편지함 파일을 지워요. 선택지: (a) `sources:` / (b) 받은편지함 파일을 `_folded/` 로 옮김 / (c) 레저에 기록. 대가: (a) 는 안내서 문서가 머리말 규칙을 지켜야 해요, (b) 는 같은 정보가 파일 위치에 있어요, (c) 는 레저에 쓰는 새 일이에요 | 마지막 카드가 안내서만 읽으면 출처를 알 수 있어요 | `docs-status` 한 함수 |
| D-6 | 명령 이름은 평평한 `docs-inbox`, `docs-status`, `docs-collect` 예요(기본값). 카드 본문의 `moai docs status` 는 같은 명령의 사용자 말이에요 | 이 저장소의 명령 규칙(`src/ops/<word>.rs` 한 파일이 명령 하나, 자기 개선 SPEC 의 D4 와 같음) | 이름만 |
| D-8 | `## Docs` 는 대화 언어(여기서는 한국어)로 쓰고, 프로젝트가 싣는 다른 언어(README.ko.md 와 README.md 처럼 영어)는 마지막 카드가 `docs-collect` 출력으로 옮겨 써요(기본값). `docs-collect` 는 글을 그대로 내놓고 번역하지 않아요. 선택지: (a) 한국어만 쓰고 번역은 마지막 카드 / (b) 모든 SPEC 이 두 언어로 씀. 대가: (b) 는 SPEC 마다 글이 두 배예요 | 마지막 카드 기준 2("프로젝트가 싣는 언어로")가 번역을 그 카드 몫으로 둬요 | 규칙 한 줄 |
| D-7 | 문서 사이트 생성기는 이 SPEC 에서 고르지 않아요(기본값). 조사와 추천은 별도 보고서이고 사용자가 고르기 전에는 어떤 것도 저장소에 들이지 않아요 | 카드 노트 6306(사용자 결정 2026-11-22) | 해당 없음 |

## Result

개정 1 은 사용자가 승인했고(앞머리 `approval`), 조각 S1, S2, S3 가 구현됐어요.

조각 S1(RED `01b155084e`, 구현 `44ab11611d`, 2026-11-29):

- 한 일: `## Docs` 를 아는 절로 더했고, `created` 2026-11-29 이상에 글이 없으면 `docs_missing`, 절 안의 카드 번호는 `docs_card_number` 경고를 내요(둘 다 경고). `spec new` 템플릿 둘에 `## Docs` 를 더했고 operations 문서를 맞췄어요. `tests/spec_doc.rs` 는 날짜 뒤의 인터뷰 픽스처에 `## Docs` 를 더했고 단언은 그대로예요.
- 전후 비교(`moai spec check --all`, 수정 전 바이너리와 후 바이너리): SPEC 565개 → 565개, 오류 0 → 0, 경고 104 → 102(`section_unknown` 19 → 17, `## Docs` 를 가진 SPEC 둘), `docs_*` 경고 0건. 이 SPEC 과 `SPEC-20261122-nonstop-lane` 의 `approval_digest` 는 전후가 같아요. Plan 의 "566개"는 초안 때 센 수이고 이번 실행은 565개예요(차이는 확인하지 않았어요).
- 레인 결정(템플릿 말투): `## Docs` 의 안내는 `<…>` 자리 표시가 아니라 평문 한 문장이에요. 자리 표시는 승인된 SPEC 에서 `placeholder` 오류가 돼서 "경고만" 과 어긋나고, `<…>` 문자열은 모든 SPEC 본문에서 찾아지기 때문이에요. 그 대가로 안내 문장을 그대로 둔 SPEC 은 글이 있는 것으로 봐요. S2 의 명령은 아래 레인 결정대로 안내 문장을 글에서 빼요(`spec check` 의 경고 동작은 그대로예요).
- 가드 뮤턴트 5개(새 테스트마다 하나, `--test spec_docs_cli`, 모두 실패 확인 뒤 `git restore`): `SECTIONS` 의 `Docs` 이름 바꿈, 날짜 경계 `>=` → `>`, 카드 번호 검사 무력화, 최소 템플릿의 `## Docs` 이름 바꿈, `docs_missing` 을 오류로 바꿈.
- 남은 조건: `none:` 면제와 이유 길이는 조각 S3 의 랜딩 검사 몫이라 S1 에는 해당 코드가 없어요.
- 수리: 첫 영수증(head `45bf76b95d`)이 `test_tables` 단계에서 멈췄어요(exit 1): 새 테스트 파일이 상태 폴더 이름을 글자로 3번 써서 `state_folder_literals` 목록에 걸렸어요. 목록 행을 더하지 않고 `state_root::MOAI_DIR` 와 `spec_doc::SPECS_DIR` 상수로 바꿨어요(단언은 그대로).

조각 S2(RED `db0cd28171`, 구현 `9ef97d4e89`, 테스트 보강 `2fe057beea`, 2026-11-29):

- 한 일: `docs-inbox`, `docs-status`, `docs-collect` 를 더했고(공통 규칙은 `src/docs_capture.rs`), operations 문서 셋과 help 표·예시·골든, `docs/guide/README.md`(수신함과 합치기 규칙)를 맞췄어요. 공유 파일(`src/lib.rs`, `src/help.rs`, help 골든 넷)은 `card line-lease` 로 쓰고 돌려줬어요.
- 레인 결정(안내 문장): `## Docs` 에서 `spec new` 템플릿의 안내 문장과 똑같은 줄(양끝 공백 제외)은 사용자 글에서 빼고, 그 줄뿐이면 글이 없는 것으로 봐요. 테스트 `the_template_guidance_is_not_user_text`, `prints_every_block_and_the_none_reasons`(안내 문장뿐인 SPEC), `the_section_is_text_none_or_missing` 이 묶어요. 리뷰의 남은 일(노트 11163)을 이 조각에서 처리했어요.
- 수신함 파일의 `sha256` 은 파일에 실리는 글(안내 문장과 앞뒤 빈 줄을 뺀 것)의 값이에요.
- 이 저장소에서 읽기 전용 실행: `docs-status` 는 `missing` 2개(`SPEC-20261122-nonstop-lane`, 이 SPEC), 건너뜀 0, `docs-collect` 는 블록 2개. 이 SPEC 의 수신함 파일은 만들지 않았어요(`docs/guide/_inbox/` 가 이번 범위 밖이에요).
- 가드 뮤턴트 8개(모두 단언 실패 종료 100, 뒤에 `git restore`): 안내 문장 필터 삭제, `none:` 을 글로 취급, 수신함 폴더 검사가 링크를 따라감, 대상 종류 거절 삭제, 안내서 순회가 링크를 따라감, `docs/guide` 폴더 검사가 링크를 따라감, 실패 뒤 임시 파일 삭제 제거, `create_new` 를 덮어쓰기로 바꿈.
- 지우는 경로: `docs-inbox` 가 지우는 것은 자기가 만든 임시 파일뿐이에요. 임시 폴더에서 이름 바꾸기를 실패시키는 테스트(`a_failed_rename_removes_only_the_temporary_file_it_made`)와, 임시 이름에 남의 파일이 있으면 그대로 두는 테스트(`an_entry_already_at_the_temporary_name_is_left_alone`)가 그 경로를 돌려요.
- 테스트하지 않은 것: 폴더 확인 뒤 다른 프로세스가 링크로 바꾸는 경쟁(막지 않아요), Windows·Linux. 안내 문장을 여러 줄로 나눠 적거나 템플릿 문장이 나중에 바뀌면 옛 문장은 사용자 글로 봐요.
- 수리: 첫 영수증(head `74f72c895f`)이 `ops_rustfmt` 단계에서 멈췄어요(exit 1). `cargo fmt --all` 은 `src/ops` 파일을 보지 않는데 `rustfmt` 를 따로 돌리지 않았어요. 세 파일을 `rustfmt` 로 맞췄고 동작은 바뀌지 않았어요.
- 수리: 두 번째 영수증(head `e430291cb8`)이 `test` 단계에서 실패했어요(3742개 중 1개, `help_rules::every_one_line_about_follows_the_rule`). `docs-inbox` 의 한 줄 설명에 백틱과 `#` 이 있었어요. AC-9 가 이름 지정한 테스트만 돌리고 `help_rules` 전체를 돌리지 않아 놓쳤어요. 설명을 `Write a SPEC's Docs section to the guide inbox` 로 바꾸고 help 골든 넷을 리스로 다시 만들었어요(`--bin moai-cli` 55 passed).

- AC-1: met — `cargo nextest run --locked --offline --test spec_docs_cli` 5 passed(`docs_is_a_known_section`).
- AC-2: met — 같은 실행(`a_new_spec_without_docs_text_is_warned_from_the_date`, `a_card_number_in_the_docs_section_is_warned`, `spec_check_exits_zero_with_the_docs_warnings`).
- AC-3: met — 같은 실행(`the_templates_carry_the_docs_section`; `spec new` 가 쓰는 `spec_doc::render` 로 두 템플릿을 만들어 확인했어요).
- AC-4: met — `cargo nextest run --locked --offline --test docs_inbox_cli` 4 passed.
- AC-5: met — `cargo nextest run --locked --offline --test docs_status_cli` 4 passed.
- AC-6: met — `cargo nextest run --locked --offline --test docs_collect_cli` 2 passed.
- AC-7: met — `cargo nextest run --locked --offline --test card card_land_docs_cli` 14 passed.
- AC-8: met — 같은 실행(`observe_and_no_key_land_with_the_would_be_refusal`, `land_batch_in_observe_marks_the_entry_it_would_refuse`).
- AC-9: met — `cargo nextest run --locked --offline --bin moai-cli operations_doc_matches_code help_table_names_every_command_once every_command_has_examples` 3 passed, `cargo nextest run --locked --offline --test help_layout` 11 passed.
- AC-10: met — manual: S1 뮤턴트 5개, S2 뮤턴트 8개, S3 뮤턴트 20개(아래 표). AC 가 든 경로 가운데 docs_missing 날짜 경계와 카드 번호는 S1, 링크 거절은 S2 와 S3, `none:` 면제·stale compare·SPEC-only 면제·observe 와 enforce 는 S3 에서 지정 테스트를 실패시켰고 모두 `git restore` 했어요.

조각 S3(RED `827418a2a5`, `639d40f896`, `791c5d145c`, 구현 `13a3725939`, 테스트 보강 `f155123561`, `f1e292bb96`, 2026-11-29, 기준 `140201a152`):

- 한 일: `card land` 와 `land-batch` 가 첫 쓰기 직전의 마지막 검사로, 통합 브랜치를 옮기는 랜딩만 Docs 검사를 해요(`src/card/spec_link.rs` 의 `docs_check`). 앞선 거절과 순서, `--keep-open`, `land-batch` 의 drop 은 그대로이고 기존 card 테스트의 단언은 바꾸지 않았어요. 새 거절 코드는 `docs_missing`, `docs_reason_short`, `docs_inbox_absent`, `docs_inbox_differs`, `docs_unreadable` 이에요. `work_flow.docs_gate` 는 `observe`(키가 없을 때도)와 `enforce` 만 받아요.
- verify 대상 변경: AC-7·AC-8 은 verify 명령의 대상만 바꿨고 AC 문장은 그대로예요(`--test card_land_docs_cli` → `--test card card_land_docs_cli`; 테스트 영역 규칙에 따라 `tests/card/` 모듈이에요, 리더 결정 노트 11186). `approval_digest` 는 전후가 같아요.
- write 목록 정정: S2 목록에서 빠졌던 `src/docs_capture.rs`, `src/spec_doc.rs`, `src/lib.rs`, `operations/spec.md` 를 더했고, S3 목록은 실제 경로로 맞췄어요.
- S2 리뷰의 비차단 둘(리더 결정): `MAX_ENTRIES`·`MAX_DEPTH`·파일 크기 상한의 양쪽 경계 테스트 셋, 수신함 머리말의 title 이스케이프와 그 테스트.
- observe 의 "거절했을 숫자": not_run — 이 검사는 아직 랜딩·설치되지 않아 실제 랜딩에서 센 값이 없어요. 이 워크트리의 SPEC `created` 는 가장 늦은 것이 2026-11-28 이라(`grep -h '^created:' .moai/specs/*/spec.md`) 지금 검사 대상인 SPEC 은 0개예요. `enforce` 결정 전에 랜딩 답의 `docs_would_refuse` 로 세요.
- 이 저장소의 `.moai/project.yaml` 에는 키를 넣지 않았어요(키를 모르는 이전 바이너리는 프로필을 거절해요).
- 수신함: 이 워크트리에서 빌드한 바이너리로 `docs/guide/_inbox/SPEC-20261128-docs-capture.md` 를 만들었어요. `docs-status` 는 `unfolded` 1개(이 SPEC), `missing` 1개(`SPEC-20261122-nonstop-lane`), 건너뜀 0 이에요.
- 알려 둘 결과(REQ-9): `enforce` 에서는 수신함 파일을 안내서에 합쳐 지운 SPEC 의 뒤 조각 랜딩이 `docs_inbox_absent` 로 거절돼요.
- 테스트하지 않은 것: `docs_unreadable` 경로, 하위 폴더 프로젝트(`--show-prefix`), `card finish`(검사하지 않아요), Windows·Linux, 경쟁 상황. `skills/moai` 의 프로필 안내와 `card land` help 글은 범위 밖이라 바꾸지 않았어요.
- 전체 확인: `--bin moai-cli` 57 passed, 표 테스트 87 passed, `cargo clippy --all-targets -- -D warnings` 통과, `cargo fmt --check` 와 `src/ops` `rustfmt --check` 통과.

S3 가드 뮤턴트(모두 종료 100, 뒤에 `git restore`):

| 지운 것 | 실패한 테스트 |
| --- | --- |
| `## Docs` 없음 거절 | `enforce_refuses_code_without_a_docs_section_naming_the_spec_and_the_command` |
| 파일 바이트 비교(stale compare) | `enforce_refuses_an_absent_a_stale_and_a_linked_inbox_file` |
| 파일 모드(링크) 검사 | 같은 테스트 |
| SPEC-only 면제 | `a_spec_only_slice_is_not_judged_and_code_beside_it_is` |
| `--no-renames` | `code_moved_into_the_spec_folder_is_judged` |
| 이유 길이를 글자 수 대신 바이트 수로 | `a_none_reason_is_exempt_from_twenty_characters_on` |
| 날짜 경계 `>=` → `>` | `a_spec_created_before_the_date_is_not_judged_and_one_on_it_is` |
| SPEC 없는 카드 통과 | `a_card_without_a_spec_is_not_judged` |
| observe 에서도 거절 | `observe_and_no_key_land_with_the_would_be_refusal` |
| 브랜치를 옮기는 랜딩만 검사 | `only_a_landing_that_moves_the_branch_is_judged` |
| 검사를 앞선 거절보다 앞에 둠 | `an_earlier_refusal_keeps_its_place_before_the_docs_check` |
| batch preflight 에서 검사 | `land_batch_drops_only_the_head_the_docs_gate_refuses` |
| batch 의 비교 기준(앞 head) | `land_batch_judges_each_head_over_its_own_changes` |
| batch 항목의 `docs_would_refuse` | `land_batch_in_observe_marks_the_entry_it_would_refuse` |
| 프로필 값 검증 | `an_unknown_docs_gate_word_refuses_the_landing`, `docs_gate_key_is_validated` |
| title 쓰기 이스케이프 | `a_title_with_quotes_is_escaped_in_the_header_and_read_back` |
| title 읽기 이스케이프 해제 | 같은 테스트 |
| 항목 수 상한 `>` → `>=` | `the_walk_takes_the_most_entries_and_refuses_one_more` |
| 깊이 상한 `<` → `<=` | `the_walk_enters_the_deepest_folder_and_not_the_one_below` |
| 크기 상한 `>` → `>=` | `a_file_of_the_largest_size_is_read_and_one_byte_more_is_not` |
