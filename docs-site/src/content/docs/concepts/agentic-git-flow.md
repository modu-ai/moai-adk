---
title: Agentic Git Flow
description: Work in parallel. Land once. Principles, roles, branches, the flow of one card and how a release leaves the machine.
sidebar:
  order: 2
---

MoAI's development flow is **Agentic Git Flow**, called *NeXT-Flow* in the product's own files (`skills/moai/references/flows/next-flow.md`). **NeXT** (New · engineering · eXperience · Together — people and agents build one product side by side, each in a place of their own) is also the default name of the **integration branch** (the one local branch every finished change joins; a project sets its name in `.moai/project.yaml`). The whole idea is four words: **Work in parallel. Land once.** Several changes are prepared at the same time, each in its own place, and the integration branch receives them one **landing** (the commanded join of one finished, audited head) at a time.

## Principles

**Work in parallel.** Every change is one **card** (one unit of work in the project's local ledger) worked by one agent session — a **lane** — in its own **worktree** (a separate checkout git keeps beside the main one) under the project's `.claude/worktrees/`, on its own branch cut from the integration tip. Nothing is ever implemented in the primary checkout.

**Land once.** The integration branch moves only through the landing command's compare-and-swap — **CAS** (compare-and-swap: the branch moves only if it still points where the command last saw it) — and a rerun finds the head already inside the tip and never moves it twice. One landing closes its card in the same call.

**No tip chase.** The **tip** (the commit a branch currently points at) moves as other cards land. A lane does not follow it: no merging the new tip, no rebase, no re-running of checks. A lane works from the base it started on, and the lander deals with a moved tip exactly once, at landing.

**Evidence before landing.** A revision lands only with its check results — the commands run on that exact revision, with their exit codes — and a passing **verdict** (the auditor's recorded judgement) from a session that did not write the change. The landing command itself refuses a head whose SPEC check or card criteria do not pass at that head.

**Protected tip.** A git `reference-transaction` hook runs `moai card guard` and refuses every other change of the integration branch — a create, move or delete, a rename or copy onto its name included. The branch is moved by the landing command or not at all; there is no way around the hook to look for.

**GitHub is not the ledger.** Cards, their notes and their reservations live in the project's local ledger. GitHub carries releases, CI and the release gate, and nothing else of this flow.

## Roles

Four roles divide one landing.

The **leader** (the project's registered coordination window) supervises the lanes, relays decisions, and lands audited heads. Its session is the one the landing command accepts (`--by leader`).

The **agent**, also called a lane, works one card at a time in its own worktree and is the author of its change. A lane commits and submits; it never pushes, never opens a pull request, and never merges a moved integration tip.

The **auditor** is a session that did not write the change. It reads the exact submitted revision, read-only, judges it against the card's criteria, and records the verdict itself. The author never audits their own change.

The **landing engine** is the `moai card land` command itself: one compare-and-swap of the integration branch, the card closed in the same call. Author, auditor and lander are three different sessions.

Sessions are started with `moai cc` or `moai glm`. `-l` starts the leader window, named `leader-<project name>`, and `-a` starts a lane, named `agent-<english name>`. A plain session enters a role by typing `/moai leader` or `/moai agent`; these set a mode and take no instruction text, because instructions arrive as a message from another session.

## Branches and refs

| Ref or folder | Role | Who moves it |
| --- | --- | --- |
| `NeXT` (local, the default name) | The integration branch | Only `moai card land` — guarded |
| `spec/<slug>-<yyyymmdd>` | A work branch cut from the integration tip, for a card whose change has a SPEC (a card without one uses a branch with another name) | The lane holding the card's reservation |
| `.claude/worktrees/<name>` | The lane's worktree for that card | Created for the reservation, never deleted by hand |
| `release/v{head}.{yearweek}.{n}` | The one release branch form, pushed from a verified local tip | A person, for a real release |
| `v4` (remote) | The base of the release pull request | The integration owner, by merging that pull request |

The integration branch's remote copy is off by default. When a project turns it on, the landing command pushes the integration branch after each landing, fast-forward only; a diverged remote is held as it is, and remote checks never block a landing. Releases go out the other door, described in [Releasing](#releasing).

## The guarded tip

```mermaid
flowchart TB
    change["A git change to the NeXT branch<br/>create, move, delete, rename or copy"] --> hook["Git reference-transaction hook<br/>runs moai card guard"]
    hook --> q{"Announced by moai card land?"}
    q -->|"yes"| move["NeXT moves once<br/>one compare-and-swap, the card closes"]
    q -->|"no"| refuse["Refused<br/>nothing changes"]
```

Every write of the branch passes through the hook, so the first-parent line of `NeXT` reads as the landing log. When the tip has moved off a submitted head's first-parent line, the landing command refuses with `stale_base` and changes nothing; the lander then merges the head onto the tip in a worktree of its own — tip as the first parent — and lands that merge. The merge is the only join a moved tip ever needs.

## One card's path

```mermaid
flowchart TD
    ready["Card ready<br/>criteria written in the ledger"] --> take["Take<br/>reservation, generation, lease"]
    take --> tree["Worktree<br/>own branch, own checkout"]
    tree --> impl["Implement<br/>smallest change inside the write scope"]
    impl --> verify["Verify<br/>the checks the change can break"]
    verify --> submit["Submit<br/>head and base, READY note"]
    submit --> audit["Independent audit<br/>verdict PASS or FAIL"]
    audit --> land["Land<br/>NeXT moves once, card closes"]
    land --> next["Next card"]
```

1. **Card ready.** `moai card next` names a card whose body and criteria are written.
2. **Take.** `moai card take` reserves the card — the **reservation** (the lane's held claim on the card, kept in the ledger) — and answers a **generation** (the version number of that reservation). Ownership is the reservation, held under a lease that can lapse, and never a local file or a message. Every write is gated first: `moai card check <card> --generation <g> --path <path>` must allow the path.
3. **Worktree.** The lane works in `.claude/worktrees/<name>`, on its own branch cut from the integration tip.
4. **Implement.** The smallest change that does the task, inside the card's write scope (the paths the reservation allows the lane to change). A bug fix starts with a test that fails for the reported reason.
5. **Verify.** `moai check affected` picks and runs the checks the change can break; the submission carries the summary of `moai check affected --card`, each step with its exit code.
6. **Submit.** `moai card submit` hands in two things, the head commit and the base its checks ran on; the lane's note starts `LANE-READY-INTEGRATION`. A **READY note** (the submission that starts the independent review) is not the ledger state `ready` — the note is a notice, and the ledger decides.
7. **Audit.** A session that did not write the change reads that exact head and records its verdict itself with `moai card verdict` — PASS, or FAIL for behaviour that differs from the criteria, data loss, a security problem, or a weakened gate.
8. **Land.** The leader runs `moai card land <card> --head <40hex> --by leader`; for two to four audited heads, `moai card land-batch` runs the wide check once on their join and lands each head by its own compare-and-swap. One compare-and-swap moves `NeXT` and closes the card; a moved tip becomes one merge, as above.
9. **Next card.** The lane hands back and takes the next card; a finished card is never reused.

No pull request is opened in this path, per card or per lane.

## Releasing

Only a real release reaches GitHub. A person pushes one branch, `release/v{head}.{yearweek}.{n}`, made from the verified local tip. This is the only release branch form. `{head}` is the generation number `4`, `{yearweek}` is the ISO week-year and week as four digits, and `n` counts the releases of that week from 0.

That one push is the only CI run: the plan, the check set on Linux, macOS and Windows, the release build on the same three, and one aggregate check named `ci`. The release workflow publishes nothing and uploads no release asset; it only keeps the v3-format archives and their `checksums.txt` as workflow artifacts. Pushing the tag `moai-adk-v{head}.{yearweek}.{n}` and publishing the release are a person's steps.

One release pull request goes to `v4`. It starts only two checks, `audit-gate` and `check-guard`, with no test run, and an independent review by a session that wrote none of its commits. A push to the integration branch, an ordinary pull request and a push to a `candidate/**` branch run nothing on GitHub.

The first v4 release has not been published yet.

## Frequently asked questions

**The tip moved while I was working. Now what?**
Nothing, while you work. Keep going from your base; do not merge or rebase. At landing, the lander joins your head onto the tip once, with the tip as the first parent, and lands that merge.

**Who may move the integration branch?**
Nobody by hand. Only `moai card land` (or `moai card land-batch`), called by the leader session, moves `NeXT`; the guard hook refuses every other change, including a push or a reset aimed at it.

**Can the author audit the change?**
No. Author, auditor and lander are three different sessions, and the author never records a verdict on their own work.

**What is a READY note, versus the state `ready`?**
The READY note (`LANE-READY-INTEGRATION <card> head=<40hex>`) is the lane's submission signal that starts the independent review. The ledger state `ready` is the card state that means the card can be taken. A note is a notice; the ledger is the truth.

**Does every card get a pull request?**
No. A card ends with its landing on the local integration branch. The only pull request is the release pull request to `v4`.

**Where are results recorded?**
In the ledger — the project's local card state that the `moai card` commands read and write. GitHub carries releases, CI and the release gate; it is not the work ledger.
