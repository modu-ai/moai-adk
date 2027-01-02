---
title: Agentic Git Flow
description: Work in parallel. Land once. Principles, roles, branches, the flow of one card and how a release leaves the machine.
sidebar:
  order: 2
---

Work in parallel. Land once. MoAI's flow is **Agentic Git Flow**, called *NeXT-Flow* in the product's own files (`skills/moai/references/flows/next-flow.md`); **NeXT** (New · engineering · eXperience · Together) is also the default name of the **integration branch** — the one local branch every finished change joins, which a project sets in `.moai/project.yaml`.

## Alone or in a team

NeXT-Flow is one developer's flow: parallel agent sessions, each isolated. A team works on top of it.

| Layer | Work | Shared |
| --- | --- | --- |
| Personal: NeXT-Flow | cards, worktrees, landing on the local integration branch | nothing of the card ledger |
| Team: GitHub Flow or git-flow | a pull request from that branch to `main`, human review, merge | SPECs, code, pull request reviews |

### Alone

Everything on this page is what you do alone: cards, worktrees and landings on your local integration branch. GitHub comes in for a release, for the landing check when its workflow is there, and for the card check when you have turned it on.

### In a team

Open a pull request from your integration branch to `main` (a team that uses git-flow opens it to its own integration branch), have people review it, and merge it. The branch has to be on the remote first, so turn on the `remote_copy` setting, which is off by default. The team shares SPECs (`.moai/specs`), code and pull request reviews; the card ledger is a local, personal tool and is not shared.

## Principles

- **Work in parallel.** Every change is one **card** (one unit of work in the project's local ledger) worked by one agent session — a **lane** — in its own **worktree** (a separate checkout git keeps beside the main one) under the project's `.claude/worktrees/`, on its own branch cut from the integration tip. Nothing is implemented in the primary checkout.
- **Land once.** MoAI moves the integration branch only through the landing command's compare-and-swap — **CAS**: the branch moves only if it still points where the command last saw it — and a rerun finds the head already inside the tip and never moves it twice. One landing closes its card in the same call.
- **No tip chase.** The **tip** (the commit a branch currently points at) moves as other cards land. A lane does not follow it: no merging the new tip, no rebase, no re-running of checks. The lander deals with a moved tip exactly once, at landing.
- **Evidence before landing.** A revision lands only with its check results — the commands run on that exact revision, with their exit codes. A tier 2 change (deletion, permissions, gates, HOME) also needs a passing **verdict** (the auditor's recorded judgement) from a session that did not write it; a tier 0 or 1 change lands on its passing card check and a clean weakened-test scan, and is held for a review when it has no such check or weakens a test. The landing command itself refuses a head whose SPEC check or card criteria do not pass at that head.
- **Protected tip.** A git `reference-transaction` hook runs `moai card guard` and, in `enforce`, the default, refuses every other change of the integration branch — a create, move, delete or rename onto its name included (`git branch -C` runs no hook; the next landing reports it as drift). The branch is then moved by the landing command or not at all. A project where other tools or people commit on the branch too can switch on `warn` or `allow` with `moai card guard-mode` ([Guard modes](/setup/host-settings/)).
- **GitHub is not the ledger.** Cards, their notes and their reservations live in the project's local ledger. GitHub carries releases, CI and the release gate, and nothing else of NeXT-Flow itself; a team's pull requests are the layer above it.

## Roles

Four roles divide one landing. The **leader** — the project's registered coordination window — supervises the lanes, relays decisions and lands the submitted heads that qualify; its session is the one the landing command accepts (`--by leader`). The **agent**, also called a lane, works one card at a time in its own worktree and is the author of its change: it commits and submits, and never pushes, never opens a pull request, never merges a moved tip. The **auditor** is a session that did not write the change; it reads the exact submitted revision, read-only, judges it against the card's criteria, and records the verdict itself. The **landing engine** is the `moai card land` command: one compare-and-swap of the integration branch, the card closed in the same call. Where a change is audited, its author, auditor and lander are three different sessions.

Sessions are started with `moai cc` or `moai glm`. `-l` starts the leader window, named `leader-<project name>`; `-a` starts a lane, named `agent-<english name>`. A plain session enters a role by typing `/moai leader` or `/moai agent`; these set a mode and take no instruction text — instructions arrive as a message from another session.

## Branches and refs

| Ref or folder | Role | Who moves it |
| --- | --- | --- |
| `NeXT` (local, the default name) | The integration branch | `moai card land`, `land-batch` or `land-queue` — guarded in `enforce` |
| `spec/<slug>-<yyyymmdd>` | A work branch cut from the integration tip, for a card whose change has a SPEC (a card without one uses a branch the lane names) | The lane holding the card's reservation |
| `.claude/worktrees/<name>` | The lane's worktree for that card | Created for the reservation, never deleted by hand |
| `release/v{head}.{yearweek}.{n}` | The one release branch form, pushed from a verified local tip | A person, for a real release |
| `main` (remote) | The base of the release pull request | The integration owner, by merging that pull request |

The integration branch's remote copy is off by default. When a project turns it on, the landing command pushes the integration branch after each landing, fast-forward only; a diverged remote is held as it is, without blocking the landing. The one remote check that can stop a landing is the land gate, which runs before the branch moves ([Review and merge](/workflow/review-and-merge/)).

## One card's path

```mermaid
flowchart TD
    ready["Card ready<br/>criteria written in the ledger"] --> take["Take<br/>reservation, generation, lease"]
    take --> tree["Worktree<br/>own branch, own checkout"]
    tree --> impl["Implement<br/>smallest change inside the write scope"]
    impl --> verify["Verify<br/>the checks the change can break"]
    verify --> submit["Submit<br/>head and base, READY note"]
    submit -->|tier 2| audit["Independent audit<br/>verdict PASS or FAIL"]
    submit -->|tier 0 or 1| land
    audit --> land["Land<br/>NeXT moves once, card closes"]
    land --> next["Next card"]
```

1. **Card ready.** `moai card next` names a card whose body and criteria are written.
2. **Take.** `moai card take` reserves the card — the **reservation** (the lane's held claim on the card, kept in the ledger) — and answers a **generation** (the version number of that reservation). Ownership is the reservation, held under a lease, never a local file or a message. Every write is gated first: `moai card check <card> --generation <g> --path <path>` must allow the path.
3. **Worktree.** The lane works in `.claude/worktrees/<name>`, on its own branch cut from the integration tip.
4. **Implement.** The smallest change that does the task, inside the card's write scope (the paths the reservation allows the lane to change). A bug fix starts with a test that fails for the reported reason.
5. **Verify.** `moai check affected` picks and runs the checks the change can break; the submission carries the summary of `moai check affected --card`, each step with its exit code.
6. **Submit.** `moai card submit` hands in two things, the head commit and the base its checks ran on; the lane's note starts `LANE-READY-INTEGRATION`. A **READY note** is the lane's submission, and where a review is needed it starts it — not the ledger state `ready`; the note is a notice, and the ledger decides.
7. **Audit.** For a tier 2 change, and for a head that weakens a test or has no passing card check, a session that did not write the change reads that exact head and records its verdict itself with `moai card verdict` — PASS, or FAIL for behaviour that differs from the criteria, data loss, a security problem, or a weakened gate.
8. **Land.** The leader runs `moai card land <card> --head <40hex> --by leader`; for 2 to 8 qualifying heads, `moai card land-batch` checks their join once and lands each head by its own compare-and-swap, and `moai card land-queue --by leader` picks the qualifying cards in review and lands them in such batches. A tip that moved in between becomes one merge, at landing (see the FAQ).
9. **Next card.** The lane hands back and takes the next card; a finished card is never reused.

No pull request is opened in this path, per card or per lane.

## Releasing

In NeXT-Flow itself, work stays on your machine until a release; the `candidate/**` branches of the land gate and the card check are pushed only to be checked and are deleted when the run ends. For a release, a person pushes one branch, `release/v{head}.{yearweek}.{n}`, made from the verified local tip — the only release branch form. `{head}` is the generation number `4` (the tracked `HEADVER` file), `{yearweek}` is the ISO week of the push's UTC date as four digits, and `n` counts the releases of that week from 0.

That one push runs the release checks: the plan, the check set on Linux, macOS and Windows, the release build on the same three, and one aggregate check named `ci`. The release workflow publishes nothing and uploads no release asset; it keeps the v3-format archives and their `checksums.txt` as workflow artifacts. Pushing the tag `moai-adk-v{head}.{yearweek}.{n}` and publishing the release are a person's steps.

One release pull request goes to `main`. It runs only two checks, `audit-gate` and `check-guard`, plus an independent review by a session that wrote none of its commits; any pull request to `main` starts the same two checks, and a push to the integration branch runs nothing on GitHub. Besides the release, GitHub Actions in this repository runs for a release rehearsal (`candidate/release-dry-**`), the land gate (`candidate/land-**`) and, with `work_flow.card_check: actions`, a lane's card check (`candidate/**`, with `candidate/os-**` for its extra Windows and macOS run); it also keeps a build cache warm on `main` and has a few workflows that are started by hand. The first v4 release, v4.2650.0, is published.

## Frequently asked questions

**The tip moved while I was working. Now what?**
Nothing, while you work. Keep going from your base; do not merge or rebase. At landing, the landing command refuses with `stale_base` and changes nothing; `moai card land-queue` then joins your head onto the tip — tip as the first parent — and lands that merge. If the join conflicts, the integration lane resolves it in a worktree of its own and the leader lands the result after it is reviewed. The merge is the only join a moved tip ever needs.

**Who may move the integration branch?**
Nobody by hand. Only the landing commands — `moai card land`, `land-batch` and `land-queue` — called by the leader session, move `NeXT`; in `enforce`, the default, the guard hook refuses every other change, including a push or a reset aimed at it.

**Can the author audit the change?**
No. The author never records a verdict on their own work, and where a change is audited, its author, auditor and lander are three different sessions.

**What is a READY note, versus the state `ready`?**
The READY note (`LANE-READY-INTEGRATION <card> head=<40hex>`) is the lane's submission signal; where a review is needed, it starts it. The ledger state `ready` is the card state that means the card can be taken. A note is a notice; the ledger is the truth.

**Next:** set up one leader and two lanes (`moai cc -l`, `moai cc -a` twice) and watch one card land.
