---
id: SPEC-20261202-plain-user-questions
title: "사용자에게 묻는 말은 쉬운 말로, 식별값은 기록에"
status: approved
revision: 1
created: 2026-12-02
approval:
  by: user
  at: 2026-12-02
  basis: "원장 노트 12082(리더 기록): 사용자가 리더 세션의 질문 도구에서 답했어요. '승인을 여쭐 때, 어느 글을 말하는지 알려 드리려고 커밋 번호(영문과 숫자 몇 자리)를 덧붙일까요?' 에 '붙이지 않기 (추천)', '질문에 알아보기 힘든 긴 식별값을 넣으라는 지침이 다시 생기는지 자동 검사를 넣어요. 처음부터 걸리면 실패하게 할까요?' 에 '처음부터 막기 (추천)', 이 설계 문서 첫 번째 개정의 승인 질문(노트 12080 문안)에 '승인 (추천)'. 노트의 묶는 값은 revision 1, head ccf1503b5614a235887380d6749d6c58cc3c425c, 아래 digest 예요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:3be884cfe9ab83a5b52056c268144034523a05bdbbcb9d737067d2d6f852c5f2"
---

# 사용자에게 묻는 말은 쉬운 말로, 식별값은 기록에

## Intent

승인 질문에 긴 digest 나 내부 번호가 섞이면 질문을 받는 사람이 무엇을 고르는지 알 수 없어요. 사용자는 "질문을 할 때 사용자가 쉽게 이해 할 수 있도록 명확하게 내용과 설명을 해라" 라고 지시하고, 승인 digest 를 질문에 적는 표현은 사람이 알 수 없다고 짚었어요. 질문은 쉬운 말로 하고, 식별값은 결정 기록에 남겨 승인의 묶음은 그대로 지켜요.

## Docs

MoAI 지침을 읽고 사용자에게 묻는 세션이 바뀌어요. 질문에는 무엇이 바뀌는지, 무엇을 고르는지, 각 선택이 어떻게 이어지는지를 쓰고, 승인하는 문서는 이름과 개정 번호와 올린 사람으로 가리켜요. 예: "jared 가 올린 개정 4 설계 문서를 승인할까요? 승인하면 구현을 시작하고, 승인하지 않으면 아무것도 바꾸지 않고 의견을 받아 고쳐요." digest 같은 식별값은 질문을 올릴 때의 결정 기록에 적고, 고른 뒤 문서가 그때와 같을 때만 승인을 기록해요.

## Non-goals

- 승인 digest 의 계산, `approval` 기록 형식, `moai spec check` 의 거절을 바꾸지 않아요.
- 명령이 만드는 미리보기 출력(예: 업데이트 미리보기의 표)에 보이는 값은 바꾸지 않아요.
- 에이전트 사이의 메시지, 감사 요청, 커밋, 카드 노트의 식별값 규칙은 바꾸지 않아요.
- 질문 문장이 실제로 쉬운지를 기계로 판정하지 않아요. 리뷰가 읽어요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The decide reference shall state that a question to the user is in plain language and says what the change does, what is being chosen and what each choice leads to.
- REQ-2: The decide reference shall state that a question to the user names the document it asks about by name, revision and submitter and carries no digest, other hash, commit id, note id, requirement number or criterion number.
- REQ-3: The decide reference shall state that those identifiers go into the record of the decision.
- REQ-4: When a session asks the user to approve a SPEC, the approval item of the SDD reference shall tell it to write the `approval_digest` that `moai spec show` prints into the record of that asking before it asks.
- REQ-5 (REQ-4): IF `moai spec show` prints another `approval_digest` after the pick, THEN the approval item of the SDD reference shall tell the session to record no approval and to ask again about the document as it now is.
- REQ-6: The plan route and the leader route and the questions reference shall name the decide reference for the wording of a question.
- REQ-7: The approval record and the refusal of `moai spec check` for a digest that matches none of the accepted values shall stay as they are.
- REQ-8: When a shipped skill or agent text holds a sentence that names the approval digest, or names a digest or hash together with an approval or a SPEC, and the scan test does not hold that sentence for that file, the scan test shall fail and name the file and the sentence.
- REQ-9 (REQ-8): IF the scan test reads no shipped skill text or no shipped agent text, THEN the scan test shall fail.
- REQ-10: The scan test shall fail when the question rule, the approval binding or a pointer to the rule is missing, changed or written twice.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-10): 질문 규칙 문장이 decide 문서에 한 번만 있고, 지우거나 바꾸거나 두 번 쓴 심은 사례를 테스트가 알려요. 바꾸기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test plain_question_scan -E 'test(the_canonical_question_rule_stands_once_in_the_decide_reference)'`
- AC-2 (REQ-4, REQ-5, REQ-10): 승인 항목 줄에 묻기 전 기록과 다시 확인하는 문장이 있고, 빠진 심은 사례를 테스트가 알려요. 바꾸기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test plain_question_scan -E 'test(the_approval_item_binds_the_digest_in_the_record_of_the_asking)'`
- AC-3 (REQ-6, REQ-10): 계획 경로, 리더 경로, 질문 문서가 각각 정해진 줄에서 decide 문서를 가리켜요. 바꾸기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test plain_question_scan -E 'test(the_asking_places_point_to_the_question_rule)'`
- AC-4 (REQ-7): 승인 digest 의 기존 테스트가 그대로 통과해요. 그 테스트 파일과 digest 를 계산하는 코드는 바꾸지 않아요. · verify: `cargo test --offline --locked --test spec_approval_digest`
- AC-5 (REQ-8): digest 를 질문이나 선택 항목에 넣으라는 심은 문장 다섯 가지는 파일과 문장을 알리며 실패하고, 기록·확인 문장과 명령의 미리보기 digest 문장은 조용해요. · verify: `cargo nextest run --offline --locked --test plain_question_scan -E 'test(a_new_digest_sentence_in_a_shipped_instruction_is_reported)'`
- AC-6 (REQ-9): 읽은 스킬 글이나 에이전트 글이 하나도 없으면 실패해요. · verify: `cargo nextest run --offline --locked --test plain_question_scan -E 'test(a_scan_that_reads_no_instruction_file_fails)'`
- AC-7 (REQ-8, REQ-10): 저장소의 배포 글 전체에서 스캔이 통과해요. · verify: `cargo nextest run --offline --locked --test plain_question_scan -E 'test(the_shipped_instructions_hold_only_the_pinned_digest_sentences)'`

## Scope

- write: `skills/moai/references/internal/decide.md`
- write: `skills/moai/references/internal/sdd.md`
- write: `skills/moai/references/internal/questions.md`
- write: `skills/moai/workflows/plan.md`
- write: `skills/moai/workflows/leader.md`
- write: `tests/plain_question_scan.rs`
- write: `.moai/specs/SPEC-20261202-plain-user-questions/spec.md`
- line-lease: `skills/moai/references/source-manifest.json`, `tests/areas.toml`, `tools/repo_scans.json`
- forbidden: `src/spec_doc.rs`
- forbidden: `tests/spec_approval_digest.rs`

## Plan

1. `tests/plain_question_scan.rs` 를 먼저 쓰고 지침을 바꾸기 전에 실패를 기록해요. `tests/areas.toml` 에 첫 낱말 `plain` 을 더하고 `tools/repo_scans.json` 에 이 스캔을 등록해요(둘 다 라인 리스).
2. `references/internal/decide.md` 의 "Rules for every case" 마지막 항목으로 규칙을 더해요: "A question to the user is in plain language: it says what the change does, what is being chosen and what each choice leads to. It names the document it asks about by its name, revision and submitter and carries no identifier: no digest or other hash, no commit id, no note id, no requirement or criterion number. Those go into the record of the decision."
3. `references/internal/sdd.md` 의 승인 항목 줄에 묶음을 더해요: "The question follows `internal/decide`. Before asking, write the `approval_digest` that `moai spec show` prints into the record of the asking; after the pick run it again and record the approval only while it still prints that value, else record nothing and ask again about the document as it now is."
4. `workflows/plan.md` 의 절차 5와 tier 2 줄, `workflows/leader.md` 의 결정 줄, `references/internal/questions.md` 에 decide 문서를 가리키는 짧은 문장을 더해요. 리더 경로 파일은 10240 바이트 한도 안에 둬요(지금 10210).
5. `references/source-manifest.json` 의 해시를 같은 커밋에서 새로 써요(라인 리스).
6. 새 테스트와 바뀐 파일을 읽는 테스트를 돌리고, 가드마다 뮤턴트를 확인해요.
7. 랜딩 뒤 리더가 새 tip 빌드의 `moai update` 로 사용자 스킬 복사본을 맞추고 `diff -rq` 결과를 남겨요(카드 기준의 "세 복사본이 같음" 부분). 레인은 사용자 폴더를 쓰지 않아요.

## Risks

- 글자 스캔은 뜻을 증명하지 못해요. digest, hash, 승인, SPEC 같은 낱말 없이 식별값을 질문에 넣으라고 쓰면 통과해요. 리뷰가 지침 글을 읽어야 해요.
- digest 나 hash 를 승인·SPEC 과 함께 말하는 문장을 새로 쓰거나 고치면 목록에 올릴 때까지 테스트가 실패해요.
- "묻기 전에 기록하고 고른 뒤 다시 확인"은 지침이에요. 명령은 사용자에게 물을 때의 digest 를 알 수 없어요.
- 질문에 커밋 해시가 없으면, 같은 개정 번호의 다른 글을 사람이 구별할 수 없어요. 묶음은 결정 기록의 digest 가 맡아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 사용자 질문에는 식별값을 넣지 않아요. 문서는 이름, 개정 번호, 올린 사람으로 가리켜요 (대안: 짧은 커밋 해시 하나는 허용) | 카드 기준은 질문의 hash 를 빼라고 하고 카드 본문은 짧은 커밋을 허용해요. 사용자 확인이 필요해요 | 규칙 문장과 REQ-2 를 바꿈 |
| D-2 | 새 스캔 테스트는 처음부터 실패시켜요 (대안: 알림만 하다가 나중에 막기) | 카드 기준이 "실패하는 테스트"이고, 지금 배포 글에서 질문에 digest 를 넣으라는 지침은 읽어서 0건이에요. SDD 항목 11의 예외라 사용자 확인이 필요해요 | 실패를 알림으로 바꾸고 전환값을 둠 |
| D-3 | 질문 규칙은 사용자에게 가는 모든 질문에 적용하고, 스캔은 digest·hash 문장만 봐요 (대안: 승인 질문에만 적용) | 사용자 지시는 질문 일반을 말해요 | 규칙 문장에 범위를 더함 |
| D-4 | 묻기 전에 digest 를 기록하고, 고른 뒤 같은 값일 때만 승인을 기록해요. 기록 자리는 카드 노트이고, 카드 원장이 없으면 SPEC 의 Interview 예요 | 질문에서 digest 를 빼도 사용자가 본 글과 승인이 이어져야 해요 | 묶음 문장을 되돌림 |
| D-5 | 스캔은 낱말 금지 목록이 아니라 고정 문장 목록이에요: digest·hash 를 승인이나 SPEC 과 함께 말하는 문장은 목록에 있어야 해요 (대안: "질문에 digest" 꼴의 금지 낱말) | 금지 낱말은 말을 바꾸면 지나가요 | 금지 낱말 방식으로 바꿈 |

## Interview

- Q1: 왜 이 작업을 여나요? → A: 카드 본문에 따르면 사용자가 2026-12-02 에 리더 대화에서, 질문은 쉽게 이해할 수 있게 내용과 설명을 분명히 하고 지침에 반영하라고 지시했어요. 레인은 그 대화를 직접 보지 않았어요.
- Q2: D-1, D-2 와 개정 1 승인은? → A: 원장 노트 12082(리더 기록)에 따르면 사용자가 질문에 번호를 붙이지 않기, 처음부터 막기를 고르고 개정 1 을 승인했어요. 레인은 그 선택을 직접 보지 않았어요.
- Q3: 질문 문서 파일은 바꾸는 범위에 드나요? → A: 원장 노트 12081(리더 결정)에 따라 `references/internal/questions.md` 를 범위에 더했고 공유 파일 3개는 라인 리스로 써요.

## Result

확인한 커밋은 `6a289006ba5ae64e278e1a0cae2edfc2d426a315`(base `729693d93da9725b6818340ecc45e51f7b2f8bee`)예요. 명령은 빌드 슬롯 안에서 적힌 그대로 돌렸어요.

- AC-1: met — 적힌 명령 exit 0(1 passed). 바꾸기 전 `a941c334b1` 에서는 `cargo test --offline --locked --test plain_question_scan` 이 exit 101(2 passed, 4 failed)이고 이 테스트가 실패 목록에 있었어요.
- AC-2: met — 적힌 명령 exit 0(1 passed). 같은 RED 실행에서 실패했고, 기록 자리 문장을 테스트에 먼저 더한 실행은 exit 100(6개 중 이 테스트 1개 실패)이었어요.
- AC-3: met — 적힌 명령 exit 0(1 passed). RED 실행에서 실패했어요.
- AC-4: met — `cargo test --offline --locked --test spec_approval_digest` exit 0(18 passed). `src/spec_doc.rs` 와 `tests/spec_approval_digest.rs` 는 base 와 차이가 없어요(`git diff --stat` 출력 없음).
- AC-5: met — 적힌 명령 exit 0(1 passed). 심은 문장 다섯 개를 세 파일 자리에서 알리고, 기록 문장과 미리보기 digest 문장은 조용해요.
- AC-6: met — 적힌 명령 exit 0(1 passed).
- AC-7: met — 적힌 명령 exit 0(1 passed). 목록은 18문장(기존 17, 새 묶음 문장 1)이에요.

관측: 목록이 비어 있던 첫 실행은 기존 배포 글의 문장 17개를 알렸어요. 모두 읽어 보니 기록, 확인, 명령 인자, 에이전트에게 주는 입력이었고 digest 를 사용자 질문에 넣으라는 문장은 0건이었어요. D-2 에 따라 처음부터 실패시켜요.

계획과 다른 점: 승인 항목의 묶음에 세 번째 문장 "That record is a note on the card, or the `## Interview` of the SPEC when there is no card ledger." 를 더하고 테스트에 고정했어요. D-4 가 정한 기록 자리가 지침에 없었어요.

뮤턴트: 새 테스트 6개마다 하나씩 보호 코드를 지우면 모두 exit 100 이었고, 되돌린 뒤 작업 트리는 깨끗했어요.

그 밖의 확인: 바뀐 글을 읽는 테스트 13개 타깃 282개와 `--test card` 의 두 모듈 14개가 통과했어요. 33개 타깃 491개는 `9aebddde04` 의 커밋 직전 작업 트리에서 통과했어요(그 뒤 바뀐 파일은 `sdd.md`, 해시 목록, 새 테스트). `cargo fmt --all --check` 와 새 타깃의 `cargo clippy -D warnings` 는 exit 0, `moai skill-manifest check` 는 PASS, `workflows/leader.md` 는 10238바이트(한도 10240)예요.

남은 것: 세 스킬 복사본 동기화(카드 기준 1의 일부)는 랜딩 뒤 리더가 해요. 글자 스캔의 한계는 Risks 에 적은 그대로예요.
