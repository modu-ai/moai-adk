# User guide

This folder holds the guide for the people who use the product. Pages explain what they can do,
how, with an example, and which concept it belongs to.

## Inbox

A change that matters to a user brings its text with it:

1. The SPEC of the change carries a `## Docs` section.
2. `moai docs-inbox <SPEC id>` writes that text to `_inbox/<SPEC id>.md`. The file is committed
   with the change. It is generated: do not edit it by hand.

A change that nothing in the product shows a user says `none:` and the reason in `## Docs` and has
no inbox file. The reason is a sentence of at least 20 characters.

When the change lands, the SPEC's section and the inbox file are compared. `work_flow.docs_gate` in
the project profile decides what a missing or different file does: `observe` (the default) lands
and reports it as `docs_would_refuse`, `enforce` refuses the landing and names the command to run.
A change inside `.moai/specs/` only, and a SPEC created before 2026-11-29, are not asked.

## Folding

An inbox item waits until a guide page takes it in:

1. Write or update the page that covers the concept.
2. List the SPEC id in the page's front matter under `sources:`.
3. Delete the inbox file in the same commit.

```markdown
---
title: Signing in
sources: [SPEC-20261129-login-fix]
---
```

`moai docs-status` lists the items not folded yet and the SPECs whose text is nowhere.
`moai docs-collect` prints every SPEC's text for whoever writes the pages.
