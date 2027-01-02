---
title: Cards
description: One card, one session — take it from the local ledger, write inside its scope, and hand it back for review.
sidebar:
  order: 3
---

Work is tracked as **cards** in the project's **ledger** — the local record the `moai card` commands read and write. A card's body, acceptance criteria, notes and reservation are its state; the SPEC the card names is the design. GitHub carries releases, CI and the release gate; it is not the ledger. One card is worked by one session at a time.

## The journey of one card

`moai card next` names the card to work on now: the one this session already holds, else the first ready card in the ledger. `moai card take <card> --scope <p> --worktree <w> --branch <b>` reserves it, and you work in that worktree. When the work is done, `moai card submit <card> --generation <g>` puts the card in review, where it waits to land. A landing closes it — `moai card land <card> --head <40hex> --by leader`, or the batch forms `moai card land-batch` and `moai card land-queue` — and so does `moai card finish` on a proven landing. `moai card done` closes a card in review with no criterion left open: in NeXT-Flow once the integration branch contains its landed head, and in other flows once a merged pull request is linked. A submission hands the card back; it does not close it.

## Reservation and write rights

The **reservation** (the held claim on the card, kept in the ledger) is the ownership: it answers a **generation** (the version number of that reservation), holds the **write scope** (the paths the holder may change) and runs under a **lease** that can end. Every write is gated first: `moai card check <card> --generation <g> --path <p>` must answer `allowed: true` before you write that path. Before a long wait, renew the lease: `moai card renew <card> --generation <g> --lease-secs <secs>` (60 to 86400). `moai card reopen` takes a card in review back to active; `moai card give-back <card> --generation <g> --path <p>` hands paths of the scope back; a shared file (one more than one card may want) is never reserved whole — `moai card line-lease <card> --generation <g> --path <p> -- <command>` leases it for one command, given back right after.

## Notes, protocol lines and criteria

`moai card note <card> --kind <kind>` appends a note, the text on standard input; the kind is `decision`, `report`, `observation` or `comment`. Notes are only added, never changed or removed. Any session may add one, except two kinds that only the registered leader session writes: a note that starts with `REJOIN `, and a note with a `withdraw-criteria:` line. A decision is answered by a session that does not hold the card. `moai card inbox` lists the lane notes that still wait for the leader. Three protocol lines have fixed shapes:

- `LANE-BLOCKED kind=decision` — the lane records the decision it needs, its options and its default, and waits.
- `LANE-READY-INTEGRATION <card> head=<40hex>` — the submission; where a review is needed it starts it. The note is a notice, the ledger decides.
- `LANE-DONE <card> <state> head=<10hex> (<name>)` — the lane's completion line, sent once after its note.

A note whose first line hands a head back (`LANE-READY-INTEGRATION <card> head=<40hex>`, `REPAIRED`, or `READY `) is kept only when the worktree at that head holds the check receipt — `target/check-affected-<head12>/summary.txt` ending in `result=PASS` — and the body carries one `leftovers:` line naming what the lane could not remove (`leftovers: none` when nothing). The head lengths differ on purpose: a note carries the full 40-character head, the `LANE-DONE` line its 10-character short form. A criterion is marked met only by command with evidence: `moai card criterion <card> <n> --generation <g> --met --evidence <ref>`, or withdrawn instead with `--withdraw --reason <text>`; a document or another session's say-so marks nothing.

## Handing the card back

`moai card submit <card> --generation <g>` is the hand-back. It checks the reserved worktree is clean, at its branch tip, with no criterion left open, runs the fast gates (`diff_check`, `fmt`, `ops_rustfmt`, `tables`, `trailers`), then quotes a passing check summary of the same head and base, or runs `moai check affected --card` once. It writes the READY note, sends the card to review and gives its paths back; a failing step leaves the ledger as it was. `moai card review <card> --generation <g>` sends a taken card to review without that machinery, keeping back any path named by `--keep`. A lapsed reservation is the leader's to clear — `moai card release <card> --generation <g> --by leader --reason <r>` — but a review card with a passing verdict refuses it, because it must be landed instead. The verdict itself is recorded by a session that did not write the change, with `moai card verdict`; [Review and merge](/workflow/review-and-merge/) has both.

The leader can land the waiting cards in one go: `moai card land-queue --by leader` reads the cards in review, takes the heads that qualify, groups them 2 to 8 at a time and lands each group; a head that does not qualify is listed with its reason and left in review.

A landed card that still has open criteria is divided with `moai card split <card> --head <40hex> --by leader`: the open criteria move to a new draft card and the old card closes on the landing. A card with no met criterion is withdrawn instead, never while its lease runs. A card in review whose reservation is already `released` can be split too; only the leader does that, and reviewer holds on the moved criteria do not follow to the new card. To drop a held criterion instead of moving it, the leader runs `moai card finish <card> --head <40hex> --by leader --withdraw <N>=<reason>`: the reason names a `USER-DECISION` note of the card by number, and the hold is released only when that note has the line `withdraw-criteria: <N>`. That call closes the card, so every other open criterion takes `--met <N>=<ref>` in the same call, and any other standing hold still refuses it. A note brought in by `card import` releases no hold.

`card split` moves nothing and adds no card when the card is not in `active` or `review`, has no open criterion, has a `met` criterion a verdict holds, has a `released` reservation while `--by` is not `leader`, or has no `met` criterion while its lease runs. It does the same when the close it would make is refused (git does not show the head inside the integration branch, the card is on HOLD, or the verdict check of the landing refuses the head), and when a card split from it earlier does not carry every criterion still open. After a run that stopped half way, the next run moves what is left to the card that run added, not to a second one. `card finish --withdraw` writes nothing when `--by` is not `leader`, it comes with `--release-hold` or an evidence option, the card does not change the repository, git does not prove the landing (a merged pull request link alone is not enough), a reason names no `USER-DECISION` note of the card, the card is on HOLD or the verdict check refuses the head, or a reviewer holds the criterion and no named note has a `withdraw-criteria: <N>` line that passed the leader check of `card note`. A note written before that check was recorded, or imported, releases nothing: write a new one.

A team that merges through pull requests records the merge on the card: `moai card pr` links the pull request and `moai card done` closes the card. A merged pull request of any code host, Azure DevOps included, is recorded with `moai card pr <card> --generation <g> --merged-url <url> --merge-commit <sha>`, which calls no host: the merge commit must be a commit of this repository that the integration branch contains.

## Lane status

`moai card status` prints one line for every registered lane and every card in `active` or `review`, for example `agent-saul C-1103 running · 12m · last activity 1m ago · next: submit`; a remote run adds its link. The stages are `done`, `blocked`, `ci`, `local_test`, `merge_wait`, `review_wait`, `running`, `ended`, `not_started`, `idle` and `unknown`. `unknown` means the evidence could not be read or is missing, not that work stopped; the line names the unreadable source. A leader's `DISPATCH <card>` note that no reservation answered is marked on the line. It only reads. `--watch` polls (`--every <seconds>`) and prints a line only when the stage, the wait reason or the card of a lane changes.

## Around the ledger

- `moai ledger-status` — the ledger's state, read only. The ledger itself is held in your home MoAI state (`~/.moai`), not in the repository — one reason GitHub is not the ledger.
- `moai ledger-register-plan` / `moai ledger-register-apply` — preview creating the ledger, then create exactly the previewed one.
- `moai ledger-recover-plan` / `moai ledger-recover-apply` — preview the repair of a damaged ledger, then apply exactly that repair.
- `moai card-import-plan` / `moai card-import-apply` — preview importing a host's open issues as cards, then import only the previewed set.
- `moai card-summary-plan` / `moai card-summary-apply` — preview the summary a card posts to its issue, then post it once.

## Where to go next

[Leader and lane sessions](/workflow/team/) divides the cards between sessions; [Review and merge](/workflow/review-and-merge/) is the review that judges a submission.
