---
title: Documentation
description: Collect each SPEC's user docs, merge them into the guide, and keep translations in sync.
sidebar:
  order: 7
---

A SPEC can carry a user-facing `## Docs` section: the text, written for the project's reader, that says what the change means for them. The docs commands move that text from the SPEC into the guide and keep the translations honest against their English source. In the sync step of the workflow, one `moai-docs` agent writes the document fixes and the SPEC's `## Result`.

## From SPEC to guide

```mermaid
flowchart TD
    spec["A SPEC carries<br/>a user Docs section"] --> inbox["docs-inbox writes it<br/>to docs/guide/_inbox"]
    inbox --> status["docs-status lists inbox items<br/>and SPEC docs not yet merged"]
    status --> guide["Guide pages carry sources<br/>naming the SPEC ids they folded"]
    collect["docs-collect prints<br/>each SPEC's user docs"] --> guide
```

- `moai docs-inbox <SPEC id>` writes a SPEC's Docs section to `docs/guide/_inbox/<SPEC id>.md`: a header (SPEC id, title, created date, a digest of the text) and the text without the template guidance. It is the holding place for user text that no guide page has folded in yet. Commit the file with the change it describes. Running it again writes the same bytes. It refuses, and writes nothing, for a SPEC without that text.
- `moai docs-status` lists the inbox items whose SPEC no guide page names (`unfolded`) and the SPECs with user text that are neither in the inbox nor named by a page (`missing`). A merged page carries the SPEC ids it folded in `sources:`, a list in its front matter (the metadata block at the top of the file), so "merged" is a fact the page itself states, not a memory. It writes nothing.
- `moai docs-collect` prints each SPEC's user docs for whoever writes the guide: every block with its SPEC id, title, status, created date and where it stands, `folded` (a page names it in `sources:`), `inbox`, or still `spec` only. `moai docs-collect --spec <id>` narrows the output to one SPEC. It reads only and writes nothing.

## Keeping translations in sync

`moai docs-sync` reads only. It reports each page as fresh, stale, missing, unstamped or orphaned against its English source, or skipped with the reason. It also checks that the four project READMEs (`README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md`) have the heading levels of `README.md` and link to each other. Any problem fails the report with exit 1.

The freshness rule is content-based, not time-based: a translation counts as current when it was made from the English page's current git blob id (the content's id, compared after reading line endings as LF), so a touch that changes no content does not stale anything, and a content change stales every translation at once.

`moai docs-stamp <page>` records that id: it writes `source_blob`, the git blob id of the English page a translation was made from, into the translation's front matter and changes no other byte. It stamps one page per call, and it is the one command of the pair that writes anything: `docs-sync` reports, `docs-stamp` fixes the record. Run it after the translation matches the source.

## The site

The docs site lives in `docs-site/`, a Starlight site (a documentation-site framework) with English pages at the root and `ko`, `ja` and `zh` under their language paths. The page you are reading is one of its English source pages; its translations are kept in sync by the loop above.

## Where to go next

[Spec and TDD](/workflow/spec-and-tdd/) is how a SPEC is written, and [Project setup](/workflow/project-setup/) records the language the cards and notes around this work are written in.
