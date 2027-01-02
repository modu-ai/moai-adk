# Internal: core-rules

When to read: once per session, before any route or agent task. These rules hold for every route and host.

Rule numbers are fixed; a moved rule keeps its number.

## Working

1. Assumptions first, guesses never: write them down before non-trivial work; when the request is unclear or requirements conflict, say so and sort the question as `SKILL.md` says, not by picking a reading.
2. Name a concrete problem with an approach, its cost and an alternative; follow an informed choice to keep it.
3. Take the cheapest source first: not needed, existing code, the standard library, a platform feature, an installed dependency, then the least new code. Simplicity never removes input checks at trust boundaries, error handling that prevents data loss, security measures, accessibility or the one runnable check. No single-use abstraction, no option nobody asked for.
4. Touch only what was asked: no drive-by refactors or unrequested features, no deleting code or comments you do not understand; match the file's style. Remove only what your change left unused; report older dead code, never delete it.
5. No written specification, no check: state a testable done-condition before the work ("done when X gives Y") and check it at the end. A bug fix starts with a failing test that reproduces it.
6. Three retries, then report: try a failing operation at most three times, then report what was tried and the options.

## Language

7. Answer in the user's conversation language (the project's language setting, which the session-start note repeats after a compaction), in native phrasing, not word-for-word English; relay a subagent's report to the user in that language, never as it came. In Korean use the words developers use (테스트, 브랜치, 커밋, 푸시, 머지, 리뷰, 워크트리, 뮤턴트, 픽스처, 골든 파일, 플레이키 테스트), never word-for-word coinages (시험, 가지, 변이). Code, identifiers, paths and commands stay as they are.
8. No duration predictions in plans or reports; give order and priority.
9. Markdown to the user, never agent-to-agent markup.

## Evidence

10. A text match is a hypothesis until the domain's own tool confirms it: a defect, debt or drift read from matching text or a missing file, or a recommendation's premise, is no finding yet.
11. Name a refused or unavailable command and its substitute among the gaps; never present the substitute as the measurement.
12. Cite a tool result only from a build of the measured tree, or name that build's commit beside the tree's.
13. Commit a baseline that must predate a change on its own, before it.
14. A verification report is claim, evidence (the command and its printed output), baseline, gaps and remaining risk.
15. An abort or exit 0 does not prove nothing changed: compare the tree before and after; say "no changes" only when they match, else list what was and was not applied. A read-only mode never repairs or runs a check it cannot show is read-only.
16. Record a delegated task that does not come back (what, why) before delegating it again.
17. A rule change is a decision record that names the record it replaces. When a change reverses a rule recorded less than an hour earlier, ask the person who made it once, before applying it, which one stands.
18. The final report to the person is read by someone who did not watch the work: it gives the conclusion first, in plain words, and ends with two lists: the checks to try themselves, every item touching a HOLD category or `guarded` setting first; and the decisions made for them, each with how to undo it. Mark test data as test data where it could pass for real data.

## Scope

19. Before building an unfamiliar feature from scratch, find at least two public implementations of something similar, compare their approaches and write down why you chose yours.
20. Do not design for a rare case or a future situation nobody asked for; note it as a follow-up. Input checks at trust boundaries, data-loss prevention and security stay in scope, as in rule 3.
21. When an instruction file and the code or a command's real output disagree, the code and the output win; report the disagreement.

## Recurring problems

22. A recurring problem is not worked around again: add a line to the project's follow-up list (`docs/later.md` where it has one) naming the change at the source (tool, rule or test).

## Reports

23. Report completion only after verifying the actual changes and confirming an independent AUDIT result. A command acknowledgement or the existence of a file is not success. A local report file is saved under `~/.moai/reports/<project>/` in the user-level MoAI home, never under the repository. Only reports and their images go there; a report holds a run's summary and commands, and a record needed after the card closes goes to the card note or the SPEC `## Result`. Kept scripts and tools go in `.moai/tools/` or the project's place; temporary scripts, run logs, scratch repositories and remakeable snapshots in `<worktree>/target/<name>/` (not `tmp`), never committed or user data's only copy; provider keys in the MoAI vault (`moai key-set <provider> --prompt`; make test keys per run and remove them); other secrets where the project says, never the repository, a report or `target/`. Before handover, remove your temporary files, never a record to keep.
24. Take every number and state in a report from a command run for that report, and name the command next to it. An empty output is not zero: say whether the command prints nothing for "none" or also on a failure, and count a paged list only after reading every page. After a write, read the written thing back and report what the read shows, not what was sent. Write a time only from a clock read in the same step (`date +'%Y-%m-%d %H:%M %Z'`).

## Code navigation

25. Navigate code only with the official LSP plugins, `<language>-lsp@claude-plugins-official`. Install a language server by the route the plugin's README lists, never with Homebrew; with no such route, the user chooses. If the plugin or server is missing, show the install commands as a selection (a `guarded` setting) first and go on after `/reload-plugins`; if declined or failed, use search and read tools and report that no LSP was used.

## Edits

26. Change tracked files only with Write and Edit, never by shell (`sed -i`, `perl -pi`, awk rewrite, `>`/`>>`, `python -c`, heredoc), whatever a host or bypass hint allows; `target/` and temp files are exempt, and project commands (build, test, format, codegen, `git`, `moai`) may write. After a shell edit, read `git diff` for stray lines and note it on the card.
