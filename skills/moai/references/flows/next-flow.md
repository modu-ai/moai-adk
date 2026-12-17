# NeXT-Flow

When to read: before you take, run, audit or land a card (lane: `workflows/agent.md`).

NeXT-Flow is one developer's flow for parallel agent sessions, each isolated; a team works on top of it.

| Layer | Work | Shared |
|---|---|---|
| Personal: NeXT-Flow | cards, worktrees, landing on the local integration branch | the card ledger is not |
| Team: GitHub Flow or git-flow | pull request from that branch to `main`, human review, merge | SPECs, code, reviews |

## The name

NeXT means New · engineering · eXperience · Together. Its one line is "Work in parallel. Land once."

## How the flow works

- **Exactly-once landing.** The landing command does one compare-and-swap of the integration branch and closes the card; a rerun finds the head in the tip and moves nothing.
- **No tip chase.** A lane works from its starting base: on a moved tip it never merges, rebases or restarts checks; the lander handles it once, at landing.
- **Evidence before landing.** A head lands only with evidence: the lane's checks on that head, with exit codes, and a passing verdict from a session that did not write it (`references/audit.md`); the landing command refuses a head whose SPEC check or card criteria fail.
- **A guarded tip.** Only the landing command moves the integration branch; a protection hook refuses every other change.

## A lane

- Work in a worktree under the project's `.claude/worktrees`, on its own branch; never in the primary checkout.
- A lane only commits: no push but `candidate/**`, no pull request, no moved-tip merge.
- A lane submits two things and nothing else: its head commit and the base its checks ran on, by `moai card submit <card> --generation <g>`. Its note starts `LANE-READY-INTEGRATION <card> head=<40 hex>` and names the base below it. Before checks, run the `format_command` of `moai check affected --list <range>`.
- At tier 2 the READY note carries one line per new guard test: `guard-mutant: <test> | <code removed or flipped> | exit <n>`, where `<n>` is the test's non-zero exit on a copy without the guarded code, or `guard-mutant: none | <reason>` with no new guard test; the lane runs each mutant once before READY. Below tier 2 none is asked for. `moai bundle check` warns on a missing, unreadable or `exit 0` line.
- Work cap: one card check at a time machine-wide, one landing check beside it; at `busy` or with a bottleneck card open, take no new card.
- A decision the lane cannot make goes on the card as a blocked note (`workflows/agent.md`); with no registered leader the lane takes the next card, and with a registered leader it waits for that leader's dispatch.
- A READY, REPAIRED or MERGE-READY note and a `LANE-DONE` line hand a card back; none of them is done in the ledger, and the READY note is the submission signal, not the state `ready`.

### Completion message (a lane to the leader)

- A lane writes its READY or REPAIRED note and gives the card back before it sends any message.
- When a registered leader holds a live lease, the lane then sends that leader one cross-session message that names the card and the head.
- The lane reads the leader's session id with `moai session-register --show --name leader` and addresses exactly that session; it never sends to a row picked by the name `leader`, because another project's session can carry that name. The lane matches that id to a row of the host's session list; with no matching row it sends nothing.
- Without a registered leader, a live lease or a cross-session channel, or when the send is refused or held, the lane writes the ledger note only; the leader's ledger watch picks the note up. One message per finished card, no retry loop. `LANE-DONE` is the lane's last line, after the message when one is sent.
- The message is a notice, not proof: the ledger decides.
- A lane never sends `/clear` to itself; after a hand-back it takes its next card on its own, inside the work cap.
- No `moai` command sends this message yet: `moai host-wake` addresses a session by name, which the address rule forbids, so a lane uses the host's own message tool (SPEC-20261122-session-messages).
- Every other message and the channel order: `flows/team-messages`; round pace and clearing a lane: `internal/loop`.

### Transition (the leader and a lane-terminal manager today)

- When the leader gets the message, it reads the ledger first, and sends `/clear` and then the next card's dispatch only when the ledger shows the card done or released and nothing is open.
- A message the ledger does not back starts nothing: the leader sends no `/clear` and no dispatch, and waits for the ledger.
- The lane's message and the leader's dispatch, answer and line after `/clear` are written in the user's conversation language; only a prompt to a subagent is English, and commands, paths, card ids and protocol lines stay verbatim.
- The leader sends `/clear` to the exact existing window only after the ledger shows the lane's card done or released, and only when nothing is open: no review, reservation, own run, unsaved change or prompt.
- After `/clear` the leader confirms the session is ready, sends the next line once and confirms the new reservation (the ACK), else sends nothing more.

### Review dispatch

It lists the head, base, submission note, receipt folder and test cap only — no cause or expected result — and goes to a session that wrote none of the head and never held the card (`references/audit.md`).

### Final flow

- The start signal is the card landed on the local integration branch, then done with its reservation released, not a `/clear` or terminal manager.
- With no registered leader the agent reserves the next eligible card once, and a restart passes the HOLD, ownership, priority and safety checks; the flow ends at submission and waiting starts nothing.

## Landing

- The lander, the leader session and the command's only caller, lands a card exactly once: `moai card land <card> --head <40 hex> --by leader` (`flows/landing-release`).
- READY check: `check affected --card`; `card land-batch` has GitHub check the join, else the local delta; the full set per N landings (`work_flow.full_set_every`).
- OS check: for a diff on paths, files, processes, shells, install code or CRLF, `moai card ci-check <card> --generation <g> --os win|mac|all` (needs `card_check: actions`) writes `os-<windows|macos>.txt`; listed ids fail at the head only. Evidence, never the gate receipt; `UNKNOWN` is no pass.
- Rehearsal: for a card that changes a release-set path, `moai card ci-check <card> --generation <g> --rehearsal` runs the three-OS check and the release build jobs without publishing; its run id and per-job result go in the READY note. `UNKNOWN` is no pass.
- P0 fast path (`work_flow.p0_fast_path: rehearsal`, default `off`): one p0 head only, the rehearsal on the join itself with the current tip, every job `success`, mode `full`; review, verdict, weakened-test scan, SPEC and criteria checks and the compare-and-swap are unchanged.
- If the tip is off the head's first-parent line, the command refuses with `stale_base`. The lander runs `git worktree add --detach .claude/worktrees/land-<name> <tip>` in the primary checkout, merges the lane's head there, tip as first parent, lands that merge and leaves by `ExitWorktree(keep)`.
- Audit brief: name the scan tests `moai repo-scans --refs <tip> <head>` picks; run only their `cargo` checks on the merge tree, leaving out a Python line, and record each as a check-result step `scan:<id>` of the PASS for `moai card land`.
- The protection hook is git's `reference-transaction` hook (`moai card guard`). In `enforce` it refuses every create, move, delete or rename onto the integration branch no landing command announced; `warn`/`allow` (`moai card guard-mode`) relax it. Never route around it.
- `guard_record_stale` in a landing answer or a `moai update` notice: the guard record names another branch than the profile. Preview: `moai card guard-repoint`; only the leader runs `--apply --plan-digest <digest> --permission-reference <ref>`, after the user's yes; `--revert <stamp>` undoes it. The old branch is then unguarded.
- After a landing the command pushes the integration branch to the remote, fast-forward only, and only when the user has turned the remote copy on: the `remote_copy` setting, off by default. An unfinished copy waits for the next landing.
- Remote checks never block a landing; a failed remote run becomes one line of `docs/later.md`.
- The leader removes landed worktrees: `moai worktree-remove-plan` previews, the user confirms, then `moai worktree-remove-apply`.
- Nobody moves the integration branch by hand, reset or push, and only an audited head lands (below tier 2: one on its receipt).
