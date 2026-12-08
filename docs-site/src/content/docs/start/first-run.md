---
title: First run
description: The order of your first session — install the skill and agents, start a session, set the project up, make the first request.
sidebar:
  order: 2
---

Once the binary is on your machine ([Install](/start/install/)), the first session follows one order: update the host copies, start a session in a project folder, set the project up, then make your first request.

```mermaid
flowchart TB
    install["Get the moai binary<br/>build from source today"] --> update["moai update<br/>installs the skill and agents"]
    update --> cc["moai cc in a project folder<br/>starts a Claude Code session"]
    cc --> project["/moai project<br/>detect, interview, write the profile"]
    project --> request["First request<br/>/moai <request> in the Claude Code chat"]
```

## 1. `moai update`

`moai update` installs the `moai` skill (the instruction package Claude Code loads so it can run the workflow) and the base agents (the helper sessions the workflow hands its steps to) into the Claude Code it finds. The files MoAI manages (the skill, the base agents and MoAI's managed sections in the host settings) are replaced with the new versions; what you wrote yourself and the project's own data stay as they are. It shows what it writes, then asks; only a yes writes, and what the update wrote can be reverted afterwards with the recovery commands on [Update](/setup/update/). The steps that tidy up what the Go edition left behind show their list in the preview and, only when you confirm them separately, move the files to a holding folder without deleting. The installer scripts offer this step themselves; when you built from source, or declined it there, run `moai update` yourself. Once the skill is installed, every session you start has the same workflow text behind it. At a terminal the command also asks once whether you take part in improving MoAI (see [Update](/setup/update/#when-an-install-or-update-finishes)).

## 2. `moai cc` in a project folder

Make or enter a project folder and start a session there:

```sh
moai cc
```

This starts a **session** (one Claude Code conversation working in your project folder) with the launcher's defaults. `moai glm` starts the same session on z.ai GLM. Launch options (`--model`, `--effort`, `--name`, `--permissions`, `--dry-run`) are listed on [Sessions](/setup/sessions/). A session starts with no role; setting a project up does not need one.

## 3. `/moai project` in the session

Type `/moai project` as the first message. MoAI detects the project's facts (its language, manifests and existing MoAI folders), interviews you item by item, records the tools and methods you confirm, and offers the code map (the built index of the project's files and symbols). The answers become the project **profile** (the recorded facts about the project: its language, tools, methods, hosts and workflow settings), written to `.moai/project.yaml` in the project. The commands behind the interview, and how an update or a re-run of it works, are on [Project setup](/workflow/project-setup/).

## The first request

After setup, make your first request: in the Claude Code chat, type `/moai <request>`, the request in your own words, for example `/moai read this project and summarize how the retry logic works`. MoAI picks the **route** (the named pattern MoAI follows for one kind of request) that matches the request and runs it; you never type a route word yourself. The route's helper agents do the work one stage at a time, and the session reports back with the evidence: the commands that ran and their results.

## What to read next

[How MoAI works](/concepts/how-it-works/) explains the routes, the base agents and how cards, SPECs and evidence relate, the vocabulary the rest of the workflow pages uses.
