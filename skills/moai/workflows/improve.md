# IMPROVE

## Input

A request to run the project's self-improvement loop: read the recorded signals, turn the strongest of them into item proposals, judge the proposals against the project's evaluation cases, and apply what passed — only after the preview and the person's pick.

## Output

Learned items inside the managed blocks of the files the loop owns, a receipt and one decision-record line per apply, or a refusal that writes nothing.

## Procedure

The loop is one round: signals, plan, eval, preview, pick, apply — and a revert when the applied result turns out wrong.

1. **Signals.** Start from what was recorded: the correction notes of past rounds with their counts and dates. Observed facts are signals; an agent's own claim is not a signal, and the same kind of signal seen a second time is a candidate.
2. **Plan.** Run `moai improve-plan` for one file the loop owns. It proposes one to three items, writes nothing, and prints the plan with its digest. Keep the printed plan: it is the saved plan the apply step reads on stdin.
3. **Eval.** Record the before and after runs of each evaluation case — the replays run as host sub-agents that never write the evaluation set — and let `moai improve-eval` judge them. The judge is deterministic: it reads only the recorded values and answers accept, reject, needs_human or blocked. A proposal that does not read accept is dropped or revised; it is never applied.
4. **Preview.** Show the person the whole round before any write: the diff the plan carries, the signals with counts and dates, the evaluation table, and the revert command with the receipt the apply will return.
5. **Pick and apply.** After the person picks apply, run `moai improve-apply` with its three inputs together — `--plan-digest` (the first plan's digest), `--permission-reference` (what permits this write) and `--picked apply`. A missing or stale digest, a target that drifted from the bytes the plan read, or a rate limit at its edge refuses and writes nothing. The limits of one round: one round a UTC day, three proposals a round, three items and twenty added lines a proposal, no second change of one file within seven days (a revert excepted) and twenty-four replays a day — each passes at N and refuses at N+1. A successful apply writes the merged files, keeps the receipt with the before bytes, appends one decision-record line and, per proposal, one apply-log line, and prints the receipt id.
6. **Revert on need.** When the applied result is wrong, run `moai improve-revert --receipt <id> --permission-reference <ref>`: every target goes back to its before bytes in reverse order, a file a person changed since the apply is skipped, and a file the apply created is removed.

## The managed blocks

The loop writes learned items only inside a `moai-lessons` managed block of the target file, and `CLAUDE.local.md` is no exception to that rule — it is the rule's grade B case: only the lines inside its block markers change and every byte outside them stays as the person left it. A human edit outside the block conflicts and refuses; the team `CLAUDE.md` is never a target of this loop.

## Exceptions and Permissions

The evaluation set, the gate files and the team `CLAUDE.md` are not writable by this loop. The apply needs the person's pick made after a preview; a saved plan from an earlier round, or of a target that has since drifted, is refused and nothing is written. Whatever the loop writes is reversible through its receipt: keep the receipt id until the round is confirmed.

## Completion Check

Report the applied targets and the receipt id from the answer the command printed, never from memory. A refusal is reported as a refusal with its reasons; it is never reported as an apply.
