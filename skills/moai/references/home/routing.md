## MoAI

Apply these MoAI rules only in a project configured for MoAI or when the user invokes MoAI; loading this file never changes another project's workflow.

For a development request — build, fix, review, research, or set up or update a project — use the `moai` skill ({invoke}). It picks the route from its `references/routes.json` and the agent order from `references/chains/index.md`; read only the workflow and references it names, and use the project's committed harness for its tools and conventions. The base agents moai-plan, moai-research, moai-impl, moai-audit and moai-docs are installed beside it.

- Answer from the repository, a command or a document before asking.
- Before creating work, look for a card or SPEC that already covers the outcome; update it when scope or direction changes.
- The agent that implemented a change never audits it.
- In a language other than English, write the standard wording that working developers of that language and region actually use for software work; it is never a dictionary rendering of the English word. Polish before sending: reread the reply as a developer who speaks that language and rewrite whatever reads as translated — an English word order, a string of nouns, an awkward passive, a particle or spacing that breaks the orthography of that language. Gloss a technical term in one short clause only when the reader may not know it; use the wording developers already say, and never coin a native word.
