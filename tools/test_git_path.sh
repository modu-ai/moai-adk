#!/bin/sh
# nextest setup script (facts from nexte.st/docs/configuration/setup-scripts, read
# 2026-12-05). nextest runs it once per test run, serially, before any test
# process starts. Nothing it prints reaches a test; an environment variable reaches the filter
# matching tests only through the file `$NEXTEST_ENV`, one `KEY=VALUE` line per variable (the
# official example appends `MY_ENV_VAR=Hello, world!`). This script appends the `PATH=...` line,
# a derivation of that documented pattern — nexte.st itself shows no PATH example. The feature
# is experimental like the wrapper scripts (`experimental = ["setup-scripts"]` in
# .config/nextest.toml), and nextest refuses a variable whose name starts with NEXTEST.
#
# What it does: when the first git on PATH is the xcrun shim /usr/bin/git, it resolves the real
# git with `xcrun -f git` (which honors DEVELOPER_DIR), links it into target/.nextest-git-bin as
# `git` and exports that folder first on PATH, so every git call of the run executes real git
# directly instead of the shim, which starts one extra exec per call. The folder sits under
# target/ (gitignored, removed with the cargo output) and the link is refreshed every run, so a
# changed DEVELOPER_DIR is picked up.
#
# Only the shim is replaced. A run whose first git is another one keeps it: the developer folder's
# git can be far older, and a release runner's tests ran on that old one (run 48007376563).
#
# Fallback: when the real git cannot be resolved — `xcrun -f git` fails, its answer is
# not an executable regular file, or it is the shim itself — the script exits 0 and exports
# nothing, so the run keeps today's PATH. A non-Darwin host and a host without NEXTEST_ENV leave
# the tests untouched too.
#
# Exit codes: 0 for every quiet no-op above; 1 without NEXTEST_ENV (the official pattern) and
# 1 when the folder or the link cannot be made (infrastructure, not a degrade).

[ -n "${NEXTEST_ENV:-}" ] || exit 1

[ "$(uname -s)" = Darwin ] || exit 0

[ "$(command -v git)" = /usr/bin/git ] || exit 0

git=$(xcrun -f git 2> /dev/null) || exit 0
[ -f "$git" ] || exit 0
[ -x "$git" ] || exit 0
[ "$git" = /usr/bin/git ] && exit 0

here=${0%/*}
[ "$here" = "$0" ] && here=.
dir=$(cd "$here/.." && pwd -P)/target/.nextest-git-bin
mkdir -p "$dir" || exit 1
ln -sf "$git" "$dir/git" || exit 1

printf 'PATH=%s:%s\n' "$dir" "$PATH" >> "$NEXTEST_ENV"
