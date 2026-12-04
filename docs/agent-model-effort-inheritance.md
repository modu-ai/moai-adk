# Agent model and effort: what a child starts on

Issue #3096 S7 (user instruction, #1975 6904941797 §B). The base agents (`agents/*.md`,
rendered by `src/agent_defs.rs`) named no model and no effort when the runs below were made.
In the runs, a child of such a file showed its parent's model and effort; that is all that
was measured. This page records those runs and where the products' documentation says
inheritance can break; the section at the end records the 2026-12-04 change. It changes no
user setting.

## Measured 2026-11-16 (same machine, one run each, role `moai-research` only)

| Product | Parent | Child (`moai-research`, no model/effort key) | Read from |
| --- | --- | --- | --- |
| Claude Code 2.1.325 | `claude-sonnet-5-5`, effort `high` | same, two children | `model` and `effort` of the assistant records in the session transcript |

Limits of these runs:
- One role, one model, one run; Claude Code only at effort `high`.
- Not measured: a child started on a model other than the parent's.
- The Claude transcript fields are not in the product's official documentation; they are what
  the files held on the day.

## Where it can break (from the products' documentation, read 2026-11-16)

Claude Code (code.claude.com/docs/en/sub-agents, model-config, env-vars):
- The model order is: the `model` parameter of the Agent call, the `model` field of the
  definition (including `inherit`), `CLAUDE_CODE_SUBAGENT_MODEL`, then the parent's model.
  `CLAUDE_CODE_SUBAGENT_MODEL_FORCE=1` makes the variable win over the first two.
- A definition without `effort` follows the session effort only on the parent's model; on
  another model the documentation gives no fallback. `CLAUDE_CODE_EFFORT_LEVEL` outranks both
  the call and the definition.

## What the repository does

- A rendered agent file holds `name`, `description` and the host's own fields (`tools`,
  `disallowedTools`, `isolation`, `developer_instructions`) — and, for `moai-research` only,
  `model` and `effort`. The test
  `rendered_agent_files_name_model_and_effort_on_research_only` (`tests/agent_defs_package.rs`)
  pins that set, so a model or effort key on any other base agent cannot be added unseen.
- The launcher passes `--model` and `--effort` to a Claude parent.
- Installing agent files into a real home and any user setting stay outside this page.

## Since 2026-12-04 (SPEC-20261204-research-model-effort)

- `moai-research` renders with `model: haiku` and `effort: medium`; the other four base agents
  keep neither key and inherit the calling session's model and effort.
- Research that decides something large (a changelog triage, a bug-candidate triage) is raised
  by the parent's `model: "opus"` Agent-call argument
  (`skills/moai/references/chains/index.md`).
- Under the GLM launcher the `haiku` alias maps to `glm-5.3-flash` (`src/session.rs:343`).
