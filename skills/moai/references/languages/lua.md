# Language: Lua

When to read: `internal/quality` sent you here because the project's detected languages include `lua`. The project's own declarations (CI steps, `Makefile` targets, `CLAUDE.md`) win over every default below.

## Evidence and defaults

`lua -v` or `luajit -v` names the interpreter and its version; Lua 5.x and LuaJIT are different runtimes, and a script written for one can fail on the other, so the interpreter the project declares wins.

| Kind | Default command | Use it only when |
| --- | --- | --- |
| format | `stylua --check .` | `.stylua.toml` exists (a check only; a run without `--check` rewrites files) |
| lint | `luacheck .` | `.luacheckrc` exists |
| test | `busted` | `.busted` exists or a `spec/` directory holds the tests |
| build | `luarocks make` | a `*.rockspec` exists and `luarocks` is on the path |
| type check | no default | Lua has no separate type-check step; a project that adds one declares its command in `CLAUDE.md` |

A kind with no true row and no declared command is `not_run`, never guessed: a `VERIFY` result says so for that kind.

## Dependency existence

- `luarocks search <name>` answers locally from the manifest cache; `luarocks show <name>` proves the installed one.
- Add with `luarocks install <name>` and record it in the project's `*.rockspec` dependencies.

## Traps

- Lua 5.x and LuaJIT disagree on bits, libraries and some syntax; the interpreter that runs the tests must be the one the manifest declares, and a different one is `blocked`, not a pass.
- `stylua` and `busted` without their config files read no project rules; a check without `.stylua.toml` states nothing about the project's style.
- Lua ships no standard test runner: `busted`, `lunatest` and a hand-rolled `spec/` layout are three worlds; the project's own layout wins.
