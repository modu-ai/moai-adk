# Internal: leader-io

When to read: a `/moai leader` round that needs what the window records per round, or the rule for calling a head landed (`workflows/leader.md`, the `## Output` and `## Completion Check` pointers).

## Output

Per round: the entry this window holds, the notes answered, the heads sent to audit and the heads landed, each recorded as a note on the card (`moai card note --kind decision|report|observation|comment`).

## Team mode after a landing

When the profile sets `work_flow.team_mode` to true and a landing batch has landed, say in the round's report that the integration branch now holds work for the default branch, and name the step `gh pr create --base main --head <integration branch>` for the user to run after the landing; the pull request takes a person's review, and no moai command opens it.

## Completion Check

A head is called landed only when `moai card land` or `moai card land-batch` answered so; a lane's message is never a ledger state.

## Refused registration or renewal

Every refusal of the registration or of a renewal stops the route before any leader work, whatever it names (another holder, a conflict, a linked worktree, another branch, a held card, something that could not be read): no round plan, no dispatch, no landing. Report the refusal as it was given.

## Recovery of a leader in the wrong place

A leader stands in the primary checkout, on the profile's integration branch, and holds no card. One that stands elsewhere keeps all work, changes and input, ends that session and its registration and starts the same role anew. No hook is turned off, nothing is moved by force and nothing is deleted.

1. Read where you stand: `git rev-parse --git-dir --git-common-dir`, `git branch --show-current`, `moai card next`.
2. Commit uncommitted changes in that worktree by explicit path. A hook refusal stops here. No `stash`, no `reset`.
3. Write the card's state with `moai card note`.
4. A held card goes to a receiving lane with `moai card handoff`; with no lane to receive it, return it with `moai card release`.
5. Read the instance with `moai session-register --show --name leader`, then free the entry with `moai session-register . --name leader --release --instance <instance>`.
6. `/exit`; when asked whether to remove the worktree, keep it.
7. Check the branch of the primary checkout and start `moai cc -l` there, without `-r` or `-c`. When it is on another branch, the user checks its changes first and then switches it.
8. A reservation that a dead session left is cleared by the new leader with `moai card release --by leader` (with uncommitted changes `moai card rescue` first). Nothing is deleted or moved.

## Conflict of a moved tip

For `needs_resolution` the leader enters no worktree. It sends the head and the tip to the integration lane, the lane it names for this; that lane resolves the conflict in a worktree of its own and answers the tree id. The leader runs `moai card rejoin <C-n> --head <40hex> --by leader --resolve-tree <tree>` and lands the join after the reviewer's `moai card verdict --head <join>`. The review and the gates stay as they are.

## Re-evaluation

Re-evaluate all active work at the profile's `leader.round_interval_secs`, every 10 minutes when none is set and no other interval is stated; before the first dispatch; and at once on an operating failure, a near deadline, a new verdict or a finished card. One timer repeats it (`internal/loop`), and the same work is never dispatched twice. A moai released before this key cannot read a profile that names it.

## Priority list

Keep one list, in the untracked file `.moai/state/leader-priority.md`, under four groups: urgent, now, next, hold. Each item names its holder, its block, its evidence, the next decision and, when its place changed, the reason. The order is: an operating outage, data at risk or blocked real use; small fixes of what is shipped; work with a deadline; finished changes that can ship on their own; new features and structural work.
