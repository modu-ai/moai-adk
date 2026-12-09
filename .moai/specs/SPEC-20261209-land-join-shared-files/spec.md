---
id: SPEC-20261209-land-join-shared-files
title: "리더의 랜딩 join이 공유 파일 때문에 막히지 않게요: card land 내부 join과 리더용 line-lease"
status: draft
revision: 1
created: 2026-12-09
---

# 리더의 랜딩 join이 공유 파일 때문에 막히지 않게요: card land 내부 join과 리더용 line-lease

## Intent

Why this change is needed and who it serves, in a few sentences.

## Docs

For the reader who uses the result: what changes, how to use it, one example and the concept it belongs to. When nothing changes for that reader, write one line instead: `none:` and the reason. No card numbers.

## Non-goals

- What this SPEC leaves out on purpose.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
<!-- If this SPEC adds a check that blocks, it starts in observe: record the would-block count and the false positives in the Result, and leave the switch to enforce to a recorded decision. -->
- REQ-1: When <trigger>, the <subject> shall <behavior>.
- REQ-2 (REQ-1): IF <the step REQ-1 needs fails>, THEN the <subject> shall <safe behavior>.

## Acceptance

- AC-1 (REQ-1): <observable result that shows REQ-1 holds> · verify: `<command that checks it>`
- AC-2 (REQ-2): <observable result that shows REQ-2 holds> · verify: `<command that checks it>`

## Scope

- write: `<path the change writes>`
- read-only: `<path the change reads>`
- forbidden: `<path the change must not touch>`

## Plan

1. <first step>

## Risks

- <what could go wrong and how it would be noticed>

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | <what was decided> | <who chose it and why> | <how to reverse it> |
