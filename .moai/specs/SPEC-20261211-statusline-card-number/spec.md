---
id: SPEC-20261211-statusline-card-number
title: "Statusline: drop the card in the hand item, show the session's own card after the MoAI version"
status: draft
revision: 1
created: 2026-12-11
branch: spec/statusline-card-number-20261211
---

# Statusline: drop the card in the hand item, show the session's own card after the MoAI version

## Intent

The card in parentheses after `✋` names the first card of the whole project, so every session's status line shows the same number, which has nothing to do with its own work. The user asked (2026-12-10) to remove it and to show the card this session is working on instead.

## Docs

The second line of the status line changes. `✋ <n>` keeps the count and loses the parenthesis. A session that works on a card shows `🗂️ C-<number>` right after `🗿 <MoAI version>` (`🗂️ C-<number> +<others>` when it holds more than one card); a session that holds no card shows no such item. Example: `🤖 2.1.341 | 🗿 4.2650.0-dev+114 | 🗂️ C-<number> | 📋 15 → 🚀 10 → 👀 1 → ⏳ 3 → ✅ 8 | ☑️ 28(44) ⛔ 1 ✋ 35`. The `cards` option hides the new item with the flow.

## Requirements

- REQ-1: When the second line draws the hand count, the status line shall write `✋ <n>` with no card in parentheses. · failure: none — the count is read the same way as before and only the text beside it is removed
- REQ-2: When the folder the session works in is the reserved worktree of a held card in the state `active` or `review`, the status line shall write `🗂️ C-<card>` right after the MoAI version, the lowest number when several cards name the folder.
- REQ-3: When no card names the folder and the session id holds live reservations of cards in the state `active` or `review`, the status line shall write `🗂️ C-<lowest number>` and, for more than one card, ` +<number of the others>` after it.
- REQ-4 (REQ-2, REQ-3): IF the session holds no such card, no session id is given or the ledger cannot be read in the render budget, THEN the status line shall write no card item and no separator for it.
- REQ-5: When the width budget is smaller than the line, the status line shall drop the card item after the MoAI version and before the left item of the flow. · failure: none — the width ladder only picks which form fits, it reads nothing that can fail
- REQ-6: Where the `cards` option is off, the status line shall write no card item. · failure: none — the option decides before the ledger is read

## Acceptance

- AC-1 (REQ-1): a ledger with cards that need a hand draws `✋ <n>` with no `C-` after it · verify: `cargo test --locked --test statusline_card_flow_icons`
- AC-2 (REQ-2, REQ-3, REQ-4): a session in a reserved worktree, a session that holds cards by its id, and a session that holds none draw the item, the item with `+<others>`, and no item · verify: `cargo test --locked --test statusline_own_card`
- AC-3 (REQ-5, REQ-6): the item drops after the MoAI version at a narrow width, stays beside the flow, and hides with the `cards` option · verify: `cargo test --locked --lib statusline::render`

## Scope

- write: `src/statusline`
- write: `tests/statusline_own_card.rs`
- write: `tests/statusline_card_flow_icons.rs`
- write: `tests/statusline_flow.rs`
- write: `tests/fixtures/statusline`
- write: `docs-site/src/content/docs`

## Plan

1. Read the session's cards from the ledger statement of the reservations and draw the item in the second line.
2. Remove the parenthesis from the hand item and update the width ladder, the icon width table and the goldens.
3. Update the status line reference pages and pin the cases with tests.
