# Internal: leader-io

When to read: a `/moai leader` round that needs what the window records per round, or the rule for calling a head landed (`workflows/leader.md`, the `## Output` and `## Completion Check` pointers).

## Output

Per round: the entry this window holds, the notes answered, the heads sent to audit and the heads landed, each recorded as a note on the card (`moai card note --kind decision|report|observation|comment`).

## Team mode after a landing

When the profile sets `work_flow.team_mode` to true and a landing batch has landed, say in the round's report that the integration branch now holds work for the default branch, and name the step `gh pr create --base main --head <integration branch>` for the user to run after the landing; the pull request takes a person's review, and no moai command opens it.

## Completion Check

A head is called landed only when `moai card land` or `moai card land-batch` answered so; a lane's message is never a ledger state.
