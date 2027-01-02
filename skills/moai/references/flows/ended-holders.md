# Ended holders

When to read: in a `/moai leader` round (`workflows/leader.md`, step 2), for the cards that a session which has ended still holds.

## Once per round

Run `moai card stats --ended-holders` once per round and handle each card of its list by its kind. The command releases, takes over, lands and finishes nothing: each card carries its kind, the proof that the holder ended, its reservation, its head, the evidence of the kind and the next step in words. The lease of an ended holder may still run, so `card stats` without the flag still proposes `release` for it; the answer with the flag takes precedence over that proposal. `ended_holders: null` names the part that could not be read: act on no card and report that part. A card under `unjudged` is not proven ended: leave it.

| Kind | What it means | What to do |
| --- | --- | --- |
| `needs_decision` | a decision request waits, or a HOLD is in force | Answer it with a note on the card, or ask the user, as `internal/decide` says; a HOLD is lifted only on the user's word. |
| `fail` | a reviewer's newest verdict on the head is a FAIL | A lane reclaims the card, reopens it and repairs. A second FAIL goes to the leader, who decides as the failure table of `workflows/leader.md` says. A failed head that is already in the integration tip needs a repair of its own. |
| `landed_open` | the head is landed and a criterion is still open | Finish it with evidence (below). |
| `needs_rejoin` | the passed head conflicts with the tip | Join it on the tip as "Landing" of `flows/next-flow` says. The answer names the command that lands the join, and the join needs a `PASS` of its own first. |
| `pass_unlanded` | the head passed and is not landed | Run `moai card land-queue --by leader`. |
| `awaiting_audit` | the head was handed in and has no verdict | Assign an auditor that wrote none of the change with `moai card assign <card> --auditor <session id> --by leader`; when the answer already names one, wait for its verdict. `land-queue` judges a head of tier 0 or 1 on its check result. |
| `active_abandoned` | the work is unfinished | A lane continues it, as its takeover state says (below). |

## Asking the user

Ask the user only before a card is discarded (`moai card withdraw`) or released (`moai card release`), the releases of the failure table of `workflows/leader.md` included: a selection with the recommended option first, then wait for the pick. Everything else here needs no question, apart from what a `needs_decision` card asks.

## Finishing a `landed_open` card

The answer lists each open criterion with its number, text, verify line and what it waits for: `verdict_hold(<reviewer>)` a verdict holds it open, `audit_note(<ref>)` a note may already show it, `verify_command` its command has to run, `unstated` nothing is recorded. Get the evidence of each one that is not held; a criterion without evidence stays open, and so does the card.

A `verdict_hold(<reviewer>)` criterion is never put in `--met`, whatever evidence there is: only that reviewer's newer PASS of the head which omits it frees it. While one is held, the card waits for that reviewer. A `card finish` that names only the other criteria records the landing, closes nothing and marks none of them met; when every open criterion is held, run no `card finish`. A held criterion already marked met means no `card finish` until that reviewer's newer PASS: it no longer counts as open, but its hold still refuses the close. The answer's next step names it.

When every open criterion has evidence and none is held, run `moai card finish <card> --head <landed head> --met <N>=<evidence> --by leader` with the landed head and one `--met` per open criterion. `card finish` with `--met` also runs the landing's verdict check, so the card stays open when that check refuses its head. `card finish` refuses to close a card while a verdict holds a criterion (`finish_held`): given every open number, held ones included, it writes nothing.

A hold also ends when the user decides to drop the criterion: the leader writes a `USER-DECISION` note with a line `withdraw-criteria: <N>[, <N>]` and closes the card with `--withdraw <N>=<reason naming that note>`. A note without that line releases no hold, and neither does one the ledger holds no leader check for (written before that record existed, or imported): write a new one.

A `review` card whose reservation is `released` and whose head landed, with criteria still open, is split with `moai card split <card> --head <landed head> --by leader`: the open criteria move to a new card, and holds on them do not follow.

While the holder's lease runs, the leader's `card finish` of a `review` card whose `--head` git shows inside the integration branch still passes, and another session is refused. While it runs, `card reclaim` works only when the holder is proven gone, and withdrawing a criterion needs a reservation of your own.

A criterion that waits for a release is closed only with the id of a green release run whose head contains the card's landed head (`git merge-base --is-ancestor <landed head> <run head>` exits 0). Until such a run exists, leave it open.

## Takeover of an `active_abandoned` card

A lane continues the work, never the leader. The answer names one state:

| State | What it means | What to do |
| --- | --- | --- |
| `reclaimable` | the takeover checks pass now | Dispatch the card to a lane, which runs `moai card reclaim <card> --generation <g> --by <lane> --reason <what was found>`; the reclaim checks again. |
| `rescue_first` | the worktree holds uncommitted work | Run `moai card rescue <card> --generation <g> --by leader --reason <why>`, which commits that work, then dispatch as above. |
| `worktree_gone` | the recorded worktree folder is gone | Dispatch it; the lane reclaims it and makes a new worktree of the branch. |
| `blocked` | a check stops a takeover | Clear the cause the answer names, then read the state again in the next round. Clearing it never means deleting drafts or stashes or killing a process. |
