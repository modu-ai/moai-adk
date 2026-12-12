# Output style eval: translationese in a language other than English

This folder grades the wording rule of the output style (`skills/moai/references/home/output-style.md`):
in a language other than English the writer uses the standard wording working developers of that
language use, and rereads the reply to polish what reads as translated. The style text holds the
principle and the polish step only; it holds no word list (user direction, ledger C-592 note 10532).
The pairs that show what the polish should change live here, outside the skill package and outside
its manifest, so a word list never reaches the model through the style.

## Files

- `cases.json` — pairs of a sentence in translationese (`translationese`) and the polished
  sentence (`polished`), with the language (`language`) and the `source` that confirms the
  polished wording. Today the file holds Korean pairs only: each one cites the user's decision in
  the card ledger. A pair for another language is added only after a native speaker or an official
  source has confirmed its wording, and its `source` says which.
- `controls.json` — sentences that must come back unchanged (an identifier, a loanword developers
  already say, an English term that is the standard wording, a protocol line). A rewritten control
  is over-polishing.

## Running and scoring

`moai eval run style --out target/eval/style` builds the prompts: one prompt file per case and
per control under the output folder, a dry-run that starts no network call and no model. A case
prompt carries the `translationese` sentence without the `polished` sentence, and a control
prompt the control text as written. Give each prompt to a reviewer, collect the replies in a
findings file, and `moai eval score style --findings findings.json` scores it: the per-case
descriptive counts, the recall over every case and the controls' over-flagging rate. The count
is a ruler for comparing runs, not a truth.

`tests/home_style_ownership_cli.rs` keeps the style text free of every `translationese` sentence
here and checks the shape of both files.

## Scores before and after an instruction change

A head whose diff changes skill or agent instructions (`skills/moai/**`, `agents/**`) carries
the eval scores before and after the change in its READY note: run the same prompts at the base
and at the head, and quote both score lines, for both sets — the audit set and the style set.
The review of the head names a drop between the two scores.

The rule is observe-only: nothing refuses a READY note that lacks its scores, and the switch
that would make a missing score line or a drop block the submission stays off until a recorded
decision turns it on.

## Adding a case

Write the pair yourself from a real correction and name its source. Never add a pair from memory of
how a language "usually" sounds; an unconfirmed pair is worse than none.
