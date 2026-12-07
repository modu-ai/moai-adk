---
title: Cards
description: The local card ledger — one card, one session, from take to landing.
sidebar:
  order: 3
---

Work is tracked as **cards** in the project's **ledger** (the local record the `moai card` commands read and write). A card's body, acceptance criteria, notes and reservation are its state. The SPEC a card names is the design. GitHub carries releases, CI and the release gate; it is not the ledger. And one card is worked by one session at a time: a follow-up slice does not start while another card of the same session is open.

## The lifecycle

```mermaid
flowchart TD
    draft["draft<br/>card added"] --> ready["ready<br/>can be taken"]
    ready --> active["active<br/>taken, reservation held"]
    active --> review["review<br/>submitted, waiting for the independent review"]
    review --> done["done<br/>landed and closed"]
    review -->|"card reopen"| active
    active -->|"card release"| ready
```

Only a landing closes a card. A submission note or a session handing the card back ends that session's work on it, not the card.

## Taking a card and holding it

`moai card next` names the card to work on now: one this session already holds, else the first ready one. `moai card take <card> --scope <p> --worktree <w> --branch <b>` reserves it. The **reservation** (the held claim on the card, kept in the ledger) answers a **generation** (the version number of that reservation), holds the card's **write scope** (the paths the session may change), and runs under a **lease** that can end. Ownership is the reservation, never a local file, a message or an idle window on a screen.

Every write is gated first: `moai card check <card> --generation <g> --path <p>` must allow the path before the session writes it. Before a long wait, the lease is renewed with `moai card renew <card> --generation <g> --lease-secs 86400` (60 to 86400 seconds). Three more commands adjust a live reservation. `moai card reopen <card> --generation <g>` takes a card in review back to active, `moai card give-back <card> --generation <g> --path <p>` hands paths of the scope back when the card no longer needs them, and a shared file (one that more than one card may want, listed in the project profile) is never reserved whole: `moai card line-lease` leases it for one command, and the lease is given back right after.

## Notes, protocol lines and criteria

`moai card note <card> --kind <kind>` appends a note, with the text on standard input. The kind is `decision`, `report`, `observation` or `comment`. Notes are only added, never changed or removed, and anyone may add one, so a decision is answered by a session that does not hold the card. `moai card inbox` lists the lane notes that still wait for the leader. Three protocol lines have fixed shapes:

- `LANE-BLOCKED kind=decision` — a lane records the decision it needs, its options and its default, and waits; it never asks through a peer session.
- `LANE-READY-INTEGRATION <card> head=<40hex>` — the submission that starts the independent review. The note is a notice; the ledger decides.
- `LANE-DONE <card> <state> head=<10hex> (<name>)` — the lane's completion line, sent once after its note.

A note that hands a head back (`LANE-READY-INTEGRATION`, `REPAIRED` or `READY `) is kept only when a worktree at that head holds the check receipt, `target/check-affected-<head12>/summary.txt` with `result=PASS`, and the body has one `leftovers:` line. Otherwise `moai card note` refuses it and writes nothing.

A criterion is marked met only with evidence, by command: `moai card criterion <card> <n> --generation <g> --met --evidence <ref>`; `--withdraw --reason <text>` withdraws it instead. A document, a message or another agent's say-so marks nothing.

## Handing the card back

`moai card submit <card> --generation <g>` is the lane's hand-back. It checks that the reserved worktree is clean, at its branch tip, with no criterion left open. It runs the fast gates (`diff_check`, `fmt`, `ops_rustfmt`, `tables` and `trailers`), and then quotes a passing check summary of the same head and base, or runs `moai check affected --card` once. It writes the READY note from that receipt, first line `LANE-READY-INTEGRATION <card> head=<40hex>`, sends the card to review and gives its paths back. A failing step leaves the ledger as it was. `moai card review <card> --generation <g>` sends a taken card to review without that machinery, keeping back any path named by `--keep`.

A reservation whose holder is gone is the leader's to clear: `moai card release <card> --generation <g> --by leader --reason <what was found>` ends a lapsed reservation as `released` and returns the card to ready. A review card with a passing verdict refuses this, because it must be landed instead.

The reviewer is a session that did not write the change. It records its verdict itself with `moai card verdict`, and the leader lands an audited head with `moai card land <card> --head <40hex> --by leader`. [Review and merge](/workflow/review-and-merge/) has both.

## Around the ledger

- `moai ledger-status` shows whether the project's ledger exists, its schema version and how many cards it holds in each state. It reads only.
- `moai ledger-register-plan` previews creating the project's ledger and `moai ledger-register-apply` creates the previewed one. The preview writes nothing; the apply writes only what was previewed.
- `moai ledger-recover-plan` previews building a new ledger from the best readable copy of a damaged one; `moai ledger-recover-apply` does exactly the previewed repair and keeps the damaged file under a new name.
- For a project whose open work was kept as GitHub issues, `moai card-import-plan` previews turning them into draft cards and `moai card-import-apply` imports only the previewed set. After the import the local ledger is the ledger; no issue is closed or changed. `moai card-summary-plan` previews the summary a card would post to the issue it came from, and `moai card-summary-apply` posts it once.

## Where to go next

[Leader and lane sessions](/workflow/team/) is how sessions divide the cards between them; [Review and merge](/workflow/review-and-merge/) is the independent review that follows a submission.
