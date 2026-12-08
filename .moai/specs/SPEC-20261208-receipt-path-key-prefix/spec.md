---
id: SPEC-20261208-receipt-path-key-prefix
title: "설치 기록의 실행 파일 경로에 disk-·task- 같은 말이 있어도 설치가 거절되지 않게 해요"
status: approved
revision: 1
created: 2026-12-08
approval: {by: user, at: 2026-12-08, basis: "리더의 USER-DECISION 노트 13619와 결정 로그 109(2026-12-08 14:2x KST): 사용자가 안 1을 승인했어요. 작성 레인이 head ed48eabad0에서 `moai spec show`가 같은 digest를 내는 것을 읽고 옮겨 적었어요.", digest: "sha256:238c5da144f51ff36ae85b37c5c2885026a832772783a937343cb29b56e10ba6"}
---

# 설치 기록의 실행 파일 경로에 disk-·task- 같은 말이 있어도 설치가 거절되지 않게 해요

## Intent

설치 기록 검사는 모든 필드에서 API 키 접두사(소문자 s, 소문자 k, 하이픈 세 글자. 아래에서 "키 접두사"라고 불러요)를 어디에 있든 키 모양으로 봐요. 그래서 실행 파일 경로에 `disk-`, `task-`, `desk-`, `risk-` 같은 말이 있으면 `invalid installation receipt`로 설치와 업데이트가 거절돼요(워크트리 이름 `c871-disk-floor`에서 테스트 33개가 이 이유로 실패했어요). 이 SPEC은 경로 필드에서만 이 거짓 거절을 없애요. 읽는 사람은 설치하는 사용자와 이 검사를 고치는 작업자예요.

## Docs

- 설치 경로의 폴더 이름에 `disk-`, `task-` 같은 말이 있어도 설치와 업데이트가 돼요.
- 경로 안의 단어가 키 접두사로 시작하면(폴더 이름의 처음, 또는 `-`, `_`, `.` 뒤) 계속 거절돼요.

## Non-goals

- 로그와 진단의 가림 규칙(`src/redact.rs`)은 바꾸지 않아요.
- 설치 기록의 `channel`, `version` 검사는 바꾸지 않아요.
- 키 접두사가 아닌 다른 키 모양의 검사는 바꾸지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The receipt screen shall accept a `binary_path` in which every key prefix directly follows an ASCII letter or digit that does not end a percent escape.
- REQ-2: The receipt screen shall refuse a `binary_path` in which a key prefix stands first or follows a character that is not an ASCII letter or digit.
- REQ-3: The receipt screen shall refuse a `binary_path` in which a key prefix directly follows a percent escape (a percent sign and two hexadecimal digits).
- REQ-4: The receipt screen shall keep refusing a key prefix anywhere in `channel` and in `version`.
- REQ-5: The receipt screen shall keep refusing every other credential shape anywhere in `binary_path`.

## Acceptance

- AC-1 (REQ-1): 경로에 `disk-`, `task-`, `desk-`, `risk-`가 든 설치 기록이 받아들여져요 · verify: `cargo test --locked --test install_cli install_receipt`
- AC-2 (REQ-2, REQ-5): 키 접두사가 폴더 이름의 처음이거나 `-`, `_`, `.` 뒤에 오는 경로와 다른 키 모양이 든 경로는 거절돼요. 경로의 비밀 검사를 지우는 뮤턴트에서 테스트가 실패해요 · verify: `cargo test --locked --test install_cli install_receipt`
- AC-3 (REQ-3, REQ-4): 기존의 거절 단언(퍼센트 인코딩 바로 뒤, 글자에 붙은 `channel`)이 바뀌지 않고 통과해요. 퍼센트 조건을 지우는 뮤턴트에서 테스트가 실패해요 · verify: `cargo test --locked --test install_cli install_receipt`

## Scope

- write: `src/install.rs`, `tests/install_cli.rs`
- write(주석만): `src/lib.rs`
- write: `.moai/specs/SPEC-20261208-receipt-path-key-prefix/spec.md`
- read-only: `src/redact.rs`
- forbidden: `.moai/project.yaml`, `CLAUDE.md`, `.github/`

## Plan

1. 승인되면 `src/install.rs`의 `valid_binary_path`만 경로용 판정을 쓰게 해요.
2. `tests/install_cli.rs`에 받아들이는 경우와 거절하는 경우를 더하고, 가드 뮤턴트를 돌려요.
3. `src/lib.rs`의 주석에서 설치 기록 설명을 사실에 맞게 고쳐요.
4. 카드 check 뒤 제출하고, 작성하지 않은 세션이 전체 리뷰를 해요.

## Risks

- 비밀 검사를 좁히는 변경이에요. 지금은 거절되지만 이 뒤에는 받아들여지는 것은, 키 접두사 바로 앞에 영문자나 숫자가 붙은 경로예요. 글자에 붙여 쓴 진짜 키가 설치 경로에 있으면 설치 기록에 그대로 적혀요.
- 단어가 키 접두사로 시작하는 정상 폴더 이름은 계속 거절돼요.

## Interview

- Q1: 설치 기록의 경로 필드에서만, 키 접두사를 단어의 처음이거나 퍼센트 인코딩 바로 뒤일 때만 키로 보는 이 변경을 승인하나요? → A: 안 1을 승인해요(리더 채팅의 사용자 선택, 결정 로그 109, USER-DECISION 노트 13619).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 새 규칙을 `binary_path`에만 적용해요. | 거짓 거절은 경로에서 생겨요. `channel`·`version`은 짧은 단어라 좁힐 이유가 없어요(작성 레인의 판단) | `valid_binary_path`가 다시 `secret_shaped`를 부르게 해요. |
| D-2 | 퍼센트 인코딩 바로 뒤의 키 접두사는 계속 거절해요. | 단어 경계만 보면 인코딩된 `=` 뒤의 키가 통과해요. 이전 감사가 막으라고 한 모양이고 기존 테스트가 고정해요(작성 레인의 판단) | 그 조건을 지워요. |
