# Chains

When to read: after `routes.json` picked a route, before the parent session starts any agent.

A chain is the order in which the parent session uses agents for one kind of request. The parent session starts each agent in turn and hands the next one the previous result — the plan table, the test list, the verdict — as its input. An agent never starts another agent. Each agent reads the internal references its installed agent file names first (the `reads:` list of its source, which ships outside this skill); the last column names only what the parent session reads first.

| Request | Route | Agents in order | Parent reads first |
| --- | --- | --- | --- |
| Build something new | PLAN, RUN, SYNC, AUDIT | moai-plan, moai-impl, moai-docs, moai-audit | internal/decide, internal/sdd |
| Fix a bug | PLAN, RUN, SYNC, AUDIT | moai-research, moai-plan, moai-impl, moai-docs, moai-audit | internal/decide, internal/sdd |
| Review a pull request | AUDIT | moai-audit | audit |
| Research or compare | READ | moai-research | none |
| Check a page or do a web task | RUN | none | none |
| Set up a project | PROJECT | none | internal/interview, internal/questions |
| Update documents and the work card after a merge | SYNC | moai-docs | internal/decide |
| Work through the cards | AGENT | moai-plan, moai-impl, moai-docs | internal/git-safety, flows/next-flow |
| Coordinate the lanes | LEADER | none | flows/next-flow, internal/leader-io |
| A test fails once and passes on a rerun of the same head (flaky) | RUN | none | internal/check-rules |
| Repair after a FAIL verdict | RUN, SYNC, AUDIT | moai-impl, moai-docs, moai-audit | audit |

Rules for every chain:

- Only a tier 2 change (deleting, permissions, gates, HOME, or a path of the audit floor list) needs a SPEC; a tier 0 or 1 card's body and criteria are its design (`workflows/plan.md`, "Card branches"). The order of the stages is the one `internal/sdd` gives: SYNC writes the SPEC Result, documents and `@cc:` comments (agents and tools add and link them automatically) on the same branch, and AUDIT only checks them.
- The agent that implemented a change never audits it. `moai-audit` runs in a separate context on the exact head, and the agent never writes the verdict; who records it is the audit contract's rule (`references/audit.md`, "Who records the verdict").
- A bug fix starts with a test that fails for the reported reason (`moai-impl` reads `internal/test-design`).
- A flaky test is classified from evidence only (the same head, the same job, the failing and the passing run) and recorded once per test until a change repairs it; a rerun that turns green is not a fix (`internal/check-rules`).
- The re-audit after a FAIL goes to the first auditor, who judges the repair again and every changed criterion.
- Whoever wrote a change runs `internal/self-check` before asking for an audit or opening a pull request. RUN reads `internal/build-slots` for builds, slots and cleanup, `internal/shell-guards` when a shell guard or a hook refuses a command, and `internal/web-pages` before it reads a web page.
- Every commit for a SPEC carries the identity trailers of `internal/commit-trailers`, and every audit verdict names its auditor's session the same way.
- In a user project, RUN takes the check commands, the AC-to-test tracing and the dependency existence check from `internal/quality`.
- A change that removes, moves or overwrites files, folders, worktrees, branches or records the user owns is written by `moai-impl` and checked by `moai-audit` against `internal/destructive-ops`; a change that compares counts across two sources, sets a size or count limit or uses a new option of an external tool is checked against items 8 and 9 of `internal/boundary-checks`.
- `moai-research` fans out: the parent may start several at once, each on one question, and merges their answers with the sources and read times they report.
- For research that decides something large (a changelog triage, a bug-candidate triage), the parent passes `model: "opus"` in the Agent call to raise it above the research agent's own default.
- A choice the request did not make is sorted with `internal/decide` before anyone is asked.
- A question about how a stateful part behaves, why a pipeline is slow, what of an old part to keep or what a refactor could break is looked at with `internal/lenses`, which reports and changes no code.
- The `versioning` rows of the PROJECT interview are asked with `internal/versioning`, read only when those rows are asked or a release version is computed.
- Any route that prepares, tags or publishes a release or release candidate runs `internal/versioning` `## At every release` first.
- AGENT takes one card at a time, hands its plan, implementation and documents to `moai-plan`, `moai-impl` and `moai-docs` in turn, and hands the card back for audit; its own steps are in `workflows/agent.md`. It audits and lands nothing.
- A timer that repeats the leader round (`/loop`, a cron task or a wakeup) is armed only as `internal/loop` says.
- When the host cannot start agents, the parent session follows the same order itself and keeps the implementing and auditing contexts apart.
- A request for an artifact or an html report (아티팩트, html 보고서, HTML report), and every report a route writes, reads `report/report.md` before the md record, the html and the artifact are made; the report is no route and no agent of its own.
