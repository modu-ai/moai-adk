# NeXT-Flow

When to read: before you take, run, audit or land a card (lane: `workflows/agent.md`).

## The name

NeXT means New · engineering · eXperience · Together: people and agents build one product side by side, each in a place of their own. Its one line is "Work in parallel. Land once."

## How the flow works

- **No tip chase.** A lane works from the base it started on. When the integration tip moves, the lane does not merge it, rebase or start its checks again. The lander deals with a moved tip once, at landing.
- **Evidence before landing.** A head lands only with its evidence: the checks the lane ran on that head, with exit codes, and a passing verdict from a session that did not write the change (`references/audit.md`). The landing command refuses a head whose SPEC check or card criteria do not pass at that head.
- **Exactly-once landing.** The landing command moves the integration branch by one compare-and-swap and closes the card in the same call; a rerun finds the head inside the tip and never moves it twice. Its worktree follows; only an overlapping tracked change refuses.
- **A guarded tip.** The integration branch moves only through the landing command. A protection hook refuses every other change of it.

## A lane

- Work in a worktree under the project's `.claude/worktrees`, on its own branch; never in the primary checkout.
- A lane only commits: no push, no pull request and no merge of a moved integration tip.
- A lane submits two things and nothing else: its head commit and the base its checks ran on, by `moai card submit <card> --generation <g>`. Its note starts `LANE-READY-INTEGRATION <card> head=<40 hex>` and names the base below it. Before checks, run the `format_command` of `moai check affected --list <range>`.
- At tier 2 the READY note carries one line per new guard test: `guard-mutant: <test> | <code removed or flipped> | exit <n>`, where `<n>` is the non-zero exit code the test gave on a copy without the guarded code, or `guard-mutant: none | <reason>` when the change adds no guard test; the lane runs each mutant once before READY. Below tier 2 none is asked for. `moai bundle check` lists a missing, unreadable or `exit 0` line as a warning.
- Work cap: one card check at a time machine-wide, one landing check beside it; at `busy` or with a bottleneck card open, take no new card and help check and land.
- A decision the lane cannot make goes on the card as a blocked note (`workflows/agent.md`); with no registered leader the lane takes the next card, and with a registered leader it waits for that leader's dispatch.
- A `LANE-READY-INTEGRATION`, READY, REPAIRED or MERGE-READY note and a `LANE-DONE` line on the screen hand a card back; none of them is done in the ledger, and the READY note is the submission signal, not the ledger state `ready`.

### Completion message (a lane to the leader)

- A lane writes its READY or REPAIRED note and gives the card back before it sends any message.
- When a registered leader holds a live lease, the lane then sends that leader one cross-session message that names the card and the head.
- The lane reads the leader's session id with `moai session-register --show --name leader` and addresses exactly that session; it never sends to a row picked by the name `leader`, because another project's session can carry that name. The lane matches that id to a row of the host's session list; with no matching row it sends nothing.
- Without a registered leader, a live lease or a cross-session channel, or when the send is refused or held, the lane writes the ledger note only; the leader's ledger watch picks the note up. One message per finished card, no retry loop. `LANE-DONE` is the lane's last line, after the message when one is sent.
- The message is a notice, not proof: the ledger decides.
- A lane never sends `/clear` to itself, and never takes its next card on its own while a leader is registered.
- No `moai` command sends this message yet: `moai host-wake` addresses a session by name, which the address rule forbids, so a lane uses the host's own message tool (SPEC-20261122-session-messages).
- Every other message of the flow and the channel order: `flows/team-messages`.

### Transition (the leader and a lane-terminal manager today)

- When the leader gets the message, it reads the ledger first, and sends `/clear` and then the next card's dispatch only when the ledger shows the card done or released and nothing is open.
- A message the ledger does not back starts nothing: the leader sends no `/clear` and no dispatch, and waits for the ledger.
- The lane's message and the leader's dispatch, answer and line after `/clear` are written in the user's conversation language; only a prompt to a subagent is English, and commands, paths, card ids and protocol lines stay verbatim.
- The leader sends `/clear` to the exact existing window only after the ledger shows the lane's card done or released, and only when nothing is open: no card in review, no live reservation, no run of its own, no unsaved change, no on-screen prompt, nothing unknown.
- A fixed delay after `/clear` proves nothing; the leader confirms the new session is ready, sends the next line once, and confirms the new card's reservation (the ACK); without it, it inspects the window and sends nothing more.

### Final flow

- `/clear` and a lane-terminal manager are not conditions of dispatch. The start signal is the card verified and landed on the local integration branch, then done with its reservation released in the ledger.
- With no registered leader the agent reserves the next eligible card once, and a restart passes the HOLD, ownership, priority and safety checks.
- No leader: flow ends at submission. Waiting for an audit and a hand-back are separate from done and start nothing.

## Opening a card

- Look before you add: a card or SPEC that already covers the outcome is updated (`moai card note`, `moai card criterion-add`, `moai card scope`), never repeated. `moai card add` looks too: it compares the new card with every open card (not `done`, withdrawn or folded) by the words of the title and body, a shared `--scope` path and the card numbers the text names.
- When an open card looks like the new one, `card add` writes nothing and refuses with the candidates (name, state, title, why). Read each candidate and update the card that fits; that is the first choice.
- Only when the new card is a different one, add it again with `--differs-from <card>` for every candidate listed and `--differs-because "<why it is different>"`. The reason stays on the `card.add` event; a candidate left out refuses again.
- The screen is a text match, a hypothesis: it names cards to read, it does not decide that two cards are the same. `card split` and the cards other commands make do not go through it.

## Landing

- A card lands exactly once, by the lander: the leader session, the command's only caller. The command is `moai card land <card> --head <40 hex> --by leader` (`flows/landing-release`).
- READY check result: `check affected --card`. The wide set runs once per batch in `card land-batch`; the full run comes every five landings.
- When the tip is not on the first-parent line of the head the command refuses with `stale_base` and changes nothing. The lander then merges the lane's head onto the tip in its own worktree, with the tip as the first parent, and lands that merge. It is there only to commit the merge and start its check, leaves by `ExitWorktree(keep)` and runs `card land`, notes, messages and the rest from the primary checkout.
- Audit brief: name the scan tests `moai repo-scans --refs <tip> <head>` picks; run only their `cargo` checks on the merge tree, leaving out a Python line, and record each as a check-result step `scan:<id>` of the PASS for `moai card land`.
- The protection hook is git's `reference-transaction` hook, which runs `moai card guard`. It refuses every create, move and delete of the integration branch that the landing command did not announce, renames and copies onto its name included. Land with `moai card land`; never look for a way around the hook.
- `guard_record_stale` in a landing answer, or a `moai update` notice, says the guard record names another branch than the profile; RC1 only reports it. Preview with `moai card guard-repoint`; only the leader runs `--apply --plan-digest <digest> --permission-reference <ref>`, after the user's yes; `--revert <stamp>` undoes it. The old branch is unguarded afterwards.
- After a landing the command pushes the integration branch to the remote, fast-forward only, and only when the user has turned the remote copy on: the `remote_copy` setting, off by default, and the remote is not read. An unfinished copy waits for the next landing; a diverged remote is held as it is.
- Remote checks never block a landing; a failed remote run becomes one line of `docs/later.md`.
- The leader removes landed worktrees in `.claude/worktrees/`: `moai worktree-remove-plan` previews read-only, the user confirms, `moai worktree-remove-apply` removes.
- Nobody moves the integration branch by hand, by a reset or by a push to it, and a landing never names a head nobody audited.
