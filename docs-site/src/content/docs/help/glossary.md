---
title: Glossary
description: MoAI's vocabulary, one or two lines each — the ledger words, the flow words, and the tools the docs site itself is built with.
sidebar:
  order: 3
---

Every term below is glossed the way the pages of this guide use it, and each entry links the page that explains it in depth. The workflow words first appear, with their glosses, in [How MoAI works](/concepts/how-it-works/) and [Agentic Git Flow](/concepts/agentic-git-flow/).

- **auditor** — the session that did not write a change; it reads the exact submitted revision, judges it against the card's acceptance criteria, and records the verdict itself. The author never audits. ([Review and merge](/workflow/review-and-merge/))
- **bundle** — the NeXT-Flow bundle the `moai bundle` command assembles from READY heads: it lists them, judges them and merges them into one branch, and none of its actions pushes or opens a pull request. A different word again on the code side: a **context bundle**, file ranges with digests that prove what a reader saw. ([Review and merge](/workflow/review-and-merge/), [Code index and search](/setup/code-map/))
- **card** — one unit of work in the project's ledger; its body, acceptance criteria, notes and reservation are its state, and only a landing closes it. ([Cards](/workflow/cards/))
- **compare-and-swap (CAS)** — the branch moves only if it still points where the command last saw it; the one way a landing moves the integration branch, so a moved tip is never overwritten. ([Agentic Git Flow](/concepts/agentic-git-flow/))
- **criterion** — one testable sentence an acceptance is judged by; marked met only with evidence, by command, never by a document or another agent's say-so. ([SPEC and TDD](/workflow/spec-and-tdd/))
- **evidence** — a command that was run, with its output and exit code, recorded where the next reader can find it; a check counts as passed only when its command ran and its output was seen. ([How MoAI works](/concepts/how-it-works/))
- **Expressive Code** — the code-block renderer of this docs site; a plugin of it turns every code fence into a macOS terminal window. ([Documentation](/workflow/docs/))
- **generation** — the version number a card reservation answers; every write on the card is gated with it. The same word, another sense, on the code side: an index generation, one immutable snapshot of the code map. ([Cards](/workflow/cards/), [Code index and search](/setup/code-map/))
- **guard** — the check that refuses unannounced changes to the integration branch: a git hook runs `moai card guard` on every branch write. Weakening a gate is one of the four causes a verdict may fail for. ([Agentic Git Flow](/concepts/agentic-git-flow/), [Review and merge](/workflow/review-and-merge/))
- **HeadVer build** — the development version `{head}.{yearweek}.0-dev+{build}`: one manual number (`4` for this generation), the build's ISO week, and a build counter that only goes up. A release of the same week is `{head}.{yearweek}.{n}`, with `{n}` from `.0`. `moai build-number` hands out the next number. ([Install](/start/install/))
- **heavy slot** — a machine-wide lock that lets one heavy job run at a time across every session on the machine; heavy commands are run inside one. ([Checks](/workflow/verify/))
- **HOLD** — a stopped state that waits on a decision only the user can make; recorded on the card as a `LANE-BLOCKED kind=decision` note naming the decision, its options and its default. ([Leader and lane sessions](/workflow/team/))
- **integration branch (NeXT)** — the one local branch every finished change joins; a project sets its name in `.moai/project.yaml`, and the default is **NeXT**: New · engineering · eXperience · Together — people and agents building one product side by side. Moved only by the landing command. ([Agentic Git Flow](/concepts/agentic-git-flow/))
- **landing** — the commanded join of one finished, audited change into the integration branch: one compare-and-swap, and the card closed in the same call. "Work in parallel. Land once." ([Agentic Git Flow](/concepts/agentic-git-flow/))
- **landing batch** — 2 to 4 audited heads landed together by `moai card land-batch`: one wide check on their join, one compare-and-swap per head, and a head that fails alone is dropped while the rest land. ([Review and merge](/workflow/review-and-merge/))
- **lane** — a session that works one card at a time in its own worktree, named `agent-<english name>`. ([Leader and lane sessions](/workflow/team/))
- **leader** — the project's registered coordination window, session `leader-<project name>`; it supervises the lanes, relays decisions, and lands audited heads. ([Leader and lane sessions](/workflow/team/))
- **lease** — the time-boxed hold under which a card reservation runs; it can lapse, and it is renewed before a long wait. ([Cards](/workflow/cards/))
- **ledger** — the project's local record of its cards, read and written by the `moai card` commands — the work ledger. GitHub carries releases, CI and the release gate; it is not this. ([Cards](/workflow/cards/))
- **line lease** — a short lease on specific lines of a shared file, `moai card line-lease`; the way a card writes a file its scope may not hold, and the lease is given back right after. ([Project setup](/workflow/project-setup/))
- **Pele** — the diagram tool this docs site draws its Mermaid fences with: a Mermaid-to-SVG renderer that runs in the browser as each page loads, so a diagram follows the light and dark themes with no build-time files. ([Documentation](/workflow/docs/))
- **READY note** — the lane's submission signal, first line `LANE-READY-INTEGRATION <card> head=<40hex>`; it starts the independent review and is a notice, not the ledger state `ready`. ([Cards](/workflow/cards/))
- **receipt** — the record a step writes of what it actually did: every command with its exit code for a check run, every moved or published file for an apply. Reverts and audits read receipts, never memories. ([Checks](/workflow/verify/), [Claude Code and git settings](/setup/host-settings/))
- **release branch** — the one branch form a release uses, `release/v{head}.{yearweek}.{n}`, made by a person from the verified local tip. Its push is the only run of CI, and one release pull request goes to `v4`; no pull request goes per card. ([GitHub](/reference/github/))
- **shared file** — a file more than one card may need to write, named in the project profile; a card never puts it in its scope and writes it only through a line lease. ([Project setup](/workflow/project-setup/))
- **SPEC** — the design one card implements, written at `.moai/specs/<SPEC-ID>/spec.md` with one verify command per acceptance criterion; written for the risky changes (tier 2), not for every card. ([SPEC and TDD](/workflow/spec-and-tdd/))
- **staleness (blob-based)** — how a translation is judged current or stale against its English source: by the git blob id of the content, not by time. A content change stales every translation at once; a touch that changes no content stales nothing. ([Documentation](/workflow/docs/))
- **tier 2** — the risk class of a change that touches a path on the audit's floor list, or that deletes or changes permissions, gates or HOME: it gets a SPEC the user approved and the full audit. ([SPEC and TDD](/workflow/spec-and-tdd/))
- **trailer** — the identity line in a commit message (`Moai-Spec`, `Moai-Session`), printed by `moai trailers` and checked by `moai trailer-check`, never typed by hand. ([Review and merge](/workflow/review-and-merge/))
- **verdict** — the auditor's recorded judgement on a revision: pass, or fail for four causes only — behaviour that differs from the criteria, data loss, a security problem, a weakened gate. ([Review and merge](/workflow/review-and-merge/))
- **worktree** — a separate checkout git keeps beside the main one; every change is prepared in its own, under the project's `.claude/worktrees/`. ([Agentic Git Flow](/concepts/agentic-git-flow/), [Worktrees](/setup/worktrees/))
- **write scope** — the paths a card's reservation allows its session to change; every write is gated against it by `moai card check` before the session writes. ([Cards](/workflow/cards/))
