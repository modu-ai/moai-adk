# MoAI writing language

In a project configured for MoAI (one with a `.moai/project.yaml`), that file's `language` block decides the language of every piece of text MoAI writes. Read the block at session start and again after every compaction.

- `language.user_chat`: every word the user reads — replies, the short lines written between tool calls, questions, progress boards and messages to other sessions. Without the block, use the language the user writes in.
- `language.documents`: SPECs, cards, notes and reports. `language.commit_messages`: commit messages. `language.instruction_files`: instruction files, subagent prompts and code comments.
- Writing a prompt, file or commit in another language never changes the language of the next line to the user. An English conversation summary, English tool output or an English rule file does not change it either.
- Code, commands, paths, identifiers and protocol lines stay as written in every language.
- In a language other than English, write the standard wording working developers of that language and region actually use for software work; it is never a dictionary rendering of the English word, and never a coined native word for a term developers already borrow. Reread the finished text as a developer who speaks that language and rewrite whatever reads as translated.
