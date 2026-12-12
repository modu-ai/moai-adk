---
title: Documentation
description: Start user docs in the SPEC's Docs section, fold them into the guide, and keep translations honest against their English source.
sidebar:
  order: 7
---

Docs debt starts when the text about a change lives nowhere but its commit message. MoAI starts user docs in the SPEC itself and moves them, step by step, to the reader. This page walks that loop once.

## Docs start at the SPEC

A SPEC can carry a user-facing `## Docs` section: the text, written for the project's reader, that says what the change means for them. In the sync step of the workflow, one `moai-docs` agent writes the document fixes and the SPEC's `## Result` — the user text and the honest result travel on the same branch.

## From SPEC to guide

- `moai docs-inbox <SPEC id>` writes a SPEC's Docs section to `docs/guide/_inbox/<SPEC id>.md`: a header (SPEC id, title, created date, a digest of the text) and the text without template guidance. It is the holding place for user text no guide page has folded in yet; commit the file with the change it describes. It refuses — and writes nothing — for a SPEC without that text, and writes the same bytes when run again.
- `moai docs-status` lists inbox items whose SPEC no guide page names (`unfolded`) and SPECs with user text that are neither in the inbox nor named by a page (`missing`). It writes nothing.
- `moai docs-collect` prints each SPEC's user docs for the guide writer: every block with its SPEC id, title, status (`folded`, `inbox`, or still `spec` only), created date and where it stands; `--spec <id>` narrows to one. A merged page names the SPEC ids it folded in a `sources:` list in its front matter, so "merged" is a fact the page states, not a memory.

## Keeping translations in sync

`moai docs-sync` reads only. It reports each page as fresh, stale, missing, unstamped or orphaned against its English source, or skipped with the reason, and checks that the four READMEs (`README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md`) share `README.md`'s heading levels and link to each other. Any problem fails the report with exit 1.

The freshness rule is content-based, not time-based: a translation counts as current when it was made from the English page's current git blob id (compared after reading line endings as LF), so a touch that changes no content stales nothing, and a content change stales every translation at once. `moai docs-stamp <page>` records that id — it writes `source_blob` into the translation's front matter and changes no other byte, one page per call, and is the one command of the pair that writes: `docs-sync` reports, `docs-stamp` fixes the record. Run it after the translation matches the source.

## The site

The docs site lives in `docs-site/`, a Starlight site (a documentation-site framework) with English pages at the root and `ko`, `ja` and `zh` under their language paths. The page you are reading is one of its English source pages; its translations are kept in sync by the loop above.

## Where to go next

[Spec and TDD](/workflow/spec-and-tdd/) is how a SPEC is written, and [Project setup](/workflow/project-setup/) records the language the cards and notes around this work are written in.
