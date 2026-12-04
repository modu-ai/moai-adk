---
title: Cards
description: The local card ledger — one card, one session, from take to landing.
sidebar:
  order: 3
---

Work is tracked as **cards** in the project's **ledger** (the local record the `moai card` commands read and write). A card's body, acceptance criteria, notes and reservation are its state — that is the whole of what a card is. GitHub carries releases, CI and the release gate; it is not the ledger. And one card is worked by one session at a time: a follow-up slice does not start while another card of the same session is open.

## The lifecycle

```mermaid
flowchart TD
    draft["draft<br/>body written"] --> ready["ready<br/>criteria written"]
    ready --> active["active<br/>taken, reservation held"]
    active --> review["review<br/>submitted for audit"]
    review --> done["done<br/>landed and closed"]
```

Only a landing closes a card. A submission note or a session handing the card back ends that session's work on it, not the card.

## Taking a card and holding it

`moai card next` names a card whose body and criteria are written. `moai card take <card> --scope <p> --worktree <w> --branch <b>` reserves it: the **reservation** (the held claim on the card, kept in the ledger) answers a **generation** (the version number of that reservation), holds the card's **write scope** (the paths the session may change), and runs under a **lease** that can lapse. Ownership is the reservation — never a local file, a message or an idle window on a screen.

Every write is gated first: `moai card check <card> --generation <g> --path <p>` must allow the path before the session writes it. Before a long wait, the lease is renewed with `moai card renew <card> --generation <g> --lease-secs 86400`. Three commands adjust a live reservation: `moai card reopen <card> --generation <g>` reopens a card for a follow-up, `moai card give-back <card> --path <p>` hands paths of the scope back when the card no longer needs them, and a shared file — one that more than one card may want — is never put in a scope at all: `moai card line-lease` leases the specific lines of it for a short write, and the lease is given back right after.

## Notes, protocol lines and criteria

`moai card note` appends a note to a card; notes are where reports, decisions and refusals live. Three protocol lines have fixed shapes:

- `LANE-BLOCKED kind=decision` — a lane records the decision it needs, its options and its default, and waits; it never asks through a peer session.
- `LANE-READY-INTEGRATION <card> head=<40hex>` — the submission that starts the independent review. The note is a notice; the ledger decides.
- `LANE-DONE <card> <state> head=<10hex> (<name>)` — the lane's completion line, sent once after its note.

A criterion is marked met only with evidence, by command: `moai card criterion <card> <n> --generation <g> --met --evidence <ref>`. A document, a message or another agent's say-so marks nothing.

## Handing the card back

`moai card submit <card> --generation <g>` is the lane's hand-back. It checks the reserved worktree is clean, at its branch tip, with no criterion left open; runs the fast gates — whitespace, formatting, tables, trailers; runs `moai check affected --card` once and writes the READY note from its receipt, first line `LANE-READY-INTEGRATION <card> head=<40hex>`; then sends the card to review and gives its paths back. `moai card review <card> --generation <g>` sends a taken card to review without that machinery, keeping back any path named by `--keep`. A reservation whose holder is gone is the leader's to clear: `moai card release <card> --generation <g> --by leader --reason <what was found>` ends a lapsed reservation as `released` and returns the card to ready — a review card with a passing verdict refuses this, because it must be landed instead.

The auditor — a session that did not write the change — records its verdict itself with `moai card verdict <card> --head <40hex> --base <40hex> --verdict pass|fail --tier <0-2> --evidence "<one line>"` (the tier, 0 to 2, is the audit depth the changed paths demand). The leader lands an audited head with `moai card land <card> --head <40hex> --by leader`: one compare-and-swap (the branch moves only if it still points where the command last saw it) of the integration branch, the card closed in the same call. `moai card land-batch C-n=<head> … --by leader` lands two to four audited heads in one batch.

## Around the ledger

- `moai ledger-status` shows the project's ledger state.
- `moai ledger-register-plan` previews registering the project's ledger and `moai ledger-register-apply` creates the previewed one — the plan → apply shape again: the preview writes nothing, the apply writes only what was previewed.
- `moai card-import-plan` previews importing a host's open issues as cards; `moai card-import-apply` imports them, only the previewed set.
- `moai card-summary-plan` previews the summary a card would post to its issue; `moai card-summary-apply` posts it, once.
- `moai ledger-recover-plan` previews recovering a damaged project ledger; `moai ledger-recover-apply` recovers exactly the previewed repair.
- `moai scope-check` checks a write scope (`--task` records it).

## Where to go next

[Leader and lane sessions](/workflow/team/) is how sessions divide the cards between them; [Review and merge](/workflow/review-and-merge/) is the audit that follows a submission.
