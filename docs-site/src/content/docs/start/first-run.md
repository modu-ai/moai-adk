---
title: First run
description: The order of your first session — install the skill and agents, start a session, set the project up, make the first request.
sidebar:
  order: 2
---

Once the binary is on your machine ([Install](/start/install/)), the first session runs in the order `moai --help` prints: update → start a session → set the project up → first request.

## 1. `moai update`

`moai update` installs the `moai` skill and the base agents into the Claude Code it finds. It shows what it is about to write, then asks; only a yes writes. What you wrote yourself and the project's own data stay as they are, and the recovery commands are on [Update](/setup/update/). When you built from source, run it yourself — the installer scripts offer this step.

## 2. `moai cc` in a project folder

Make or enter a project folder and run:

```sh
moai cc
```

That starts one Claude Code session with no role. `moai glm` starts the same session on z.ai GLM, and the launch options are listed on [Sessions](/setup/sessions/).

## 3. `/moai project`

Type `/moai project` as the first message. MoAI detects the project's facts, interviews you item by item, records the tools and methods you confirm, and offers the code map. The answers become the project profile at `.moai/project.yaml`; the commands behind the interview are on [Project setup](/workflow/project-setup/).

## 4. The first request

Type `/moai <request>`, the request in your own words — for example `/moai read this project and summarize how the retry logic works`. MoAI picks the route that matches and runs it; you get the evidence back: the commands that ran and their results.

[How MoAI works](/concepts/how-it-works/) explains the vocabulary the rest of the docs use.
