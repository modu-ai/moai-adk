---
title: Documentation
description: Collect each SPEC's user docs, merge them into the guide, and keep translations in sync.
sidebar:
  order: 7
---

Every new SPEC carries a user-facing `## Docs` section — the text, written for the project's reader, that says what the change means for them. The docs commands move that text from the SPEC into the guide and keep the translations honest against their English source.

## From SPEC to guide

```mermaid
flowchart TD
    spec["Every SPEC carries<br/>a user Docs section"] --> inbox["docs-inbox writes it<br/>to docs/guide/_inbox"]
    inbox --> status["docs-status lists inbox items<br/>and SPEC docs not yet merged"]
    status --> guide["Guide pages carry sources<br/>naming the SPEC ids they folded"]
    collect["docs-collect prints<br/>each SPEC's user docs"] --> guide
```

- `moai docs-inbox` writes a SPEC's Docs section to `docs/guide/_inbox/<SPEC id>.md` — the holding place for user text that no guide page has folded in yet.
- `moai docs-status` lists the inbox items and the SPEC docs not yet in the guide. A merged page carries the SPEC ids it folded in `sources:` — a list in its frontmatter (the metadata block at the top of the file) — so "merged" is a fact the page itself states, not a memory.
- `moai docs-collect` prints each SPEC's user docs for whoever writes the guide: every block with its SPEC id, title, status, and where it stands — `folded` (a page names it in `sources:`), `inbox`, or still `spec` only. `moai docs-collect --spec <id>` narrows the output to one SPEC. It reads only and writes nothing.

## Keeping translations in sync

`moai docs-sync` reads only, and reports problems in four kinds — **missing**, **stale**, **unstamped** and **orphaned** translations — against their English source. It also checks the four project READMEs (`README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md`) keep the same section frame. Any problem fails the report with exit 1.

The freshness rule is content-based, not time-based: a translation counts as current when it was made from the English page's current git blob id — the content's id, compared after normalizing line endings to LF — so a touch that changes no content does not stale anything, and a content change stales every translation at once.

`moai docs-stamp` records that id: it writes `source_blob`, the git blob id of the English page a translation was made from, into the translation's frontmatter. It stamps one page per call, and it is the one command of the pair that writes anything — `docs-sync` reports, `docs-stamp` fixes the record.

## The site

The docs site lives in `docs-site/` — a Starlight site (a documentation-site framework) with English pages at the root and `ko`, `ja` and `zh` under their language paths. The page you are reading is one of its English source pages; its translations are kept in sync by the loop above.

## Where to go next

[Spec and TDD](/workflow/spec-and-tdd/) shows where the `## Docs` section sits in a SPEC, and [Project setup](/workflow/project-setup/) records the language the cards and notes around this work are written in.
