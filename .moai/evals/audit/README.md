# Audit-agent eval: incidents that mattered

This folder grades the audit agent (`moai-audit`) on bugs that actually blocked pull requests of
this repository, not on invented ones. Every case replays a real audit FAIL: the repository as
it was at review time (the `head` and `base` the audit verdict named) and a one-sentence answer
key that states the bug the audit's blocking item found. Clean merged pull requests whose audits
passed are the controls: a finding on a control is over-flagging.

## Files

- `cases-tuning.json` — six incidents used while tuning the audit prompt or the agent.
- `cases-heldout.json` — six incidents never looked at while tuning; they measure the result.
- `controls.json` — merged PASS-audit pull requests, one per size bucket of the incidents
  (bucket = total changed lines within ±50%, else the nearest merged control, named in
  `matched_case` and `size_bucket` on each row).

The two case files never share an id: a case scored twice measures nothing, and the tool refuses
it (`run` and `score`).

## Adding a case

Read a FAIL audit comment, pick the blocking item that mattered, and write the case yourself —
the tool never writes answer keys. A case names its pull request (`pr`), the audit comment
(`audit_comment`), the review-time `head` and `base` (from the verdict line), and one sentence
(`answer_key`) that states the bug so a reader who never saw the audit could recognize a finding
that describes it. Verify both refs exist locally (`git cat-file -e <sha>^{commit}`); a case
whose ref the repository does not hold is reported `missing_ref` and skipped, never silently.
Put the case in the held-out file only when you are not tuning against it; otherwise it belongs
in the tuning file. Keep the files balanced (the split today is 6 and 6).

## Running and scoring

`moai eval run audit --out target/eval/audit` builds the prompts: one prompt file per case and
per control under the output folder, a dry-run that starts no network call and no model. Give
each prompt to an auditor without the answer key, collect the replies in a findings file, and
`moai eval score audit --findings findings.json` scores it: the held-out `recall_raw` and
`recall_verdict`, the controls' over-flagging rate and the per-case descriptive counts.

A findings list is `{ "case_id", "findings": ["…"], "verdict": "PASS"|"FAIL" }` rows, one per
case (controls included as case ids `ctl-…`). A finding counts as describing the bug when it
names what the answer key names; the count is a ruler for comparing runs, not a truth.

## Scores before and after an instruction change

A head whose diff changes skill or agent instructions (`skills/moai/**`, `agents/**`) carries
the eval scores before and after the change in its READY note: run the same prompts at the base
and at the head, and quote both score lines, for both sets — the audit set and the style set.
The review of the head names a drop between the two scores.

The rule is observe-only: nothing refuses a READY note that lacks its scores, and the switch
that would make a missing score line or a drop block the submission stays off until a recorded
decision turns it on.

## When to stop tuning

Stop at the change whose tuning score rises while the held-out score does not: that next gain is
overfitting, and the held-out file is the only score that counts. After such a stop, move the
cases you tuned on back to the tuning file, add fresh incidents to the held-out file (from new
FAIL audits), and re-measure. Never edit an answer key to make a score move; edit it only when
the sentence is wrong about the bug, and say so in the commit.
