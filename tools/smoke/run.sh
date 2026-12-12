#!/usr/bin/env bash
# The smoke harness the lanes and the auditors share (SPEC-20261119-smoke-harness).
#
#   tools/smoke/run.sh <area> [--bin PATH] [--repo ROOT] [--keep]
#   area: install | update | project | launcher | all
#
# Boots the built binary (default: $CARGO_TARGET_DIR/debug/moai, else target/debug/moai)
# in an empty temporary HOME and a temporary git project, prints one trace line per step and
# ends with `smoke: <area> pass|fail steps=<n> ...` (exit 0 / 1; 2 = usage). It never reads or
# writes the real HOME. Details: the `moai smoke` harness (src/smoke.rs).
set -u
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# The harness's own default still names the earlier binary, so the default is given here; --bin wins.
export MOAI_SMOKE_BIN="${MOAI_SMOKE_BIN:-${CARGO_TARGET_DIR:-$here/../../target}/debug/moai}"
# The harness names no extension here; on Windows it adds `.exe` itself (src/smoke.rs).
# A Windows runner's default temp folder lies inside the profile, which the harness refuses as a
# base (it must lie outside the real home); the job's own temp folder (RUNNER_TEMP) does not, so
# on that runner it is the base, whatever TMPDIR the shell exported.
if [ "${RUNNER_OS:-}" = "Windows" ] && [ -n "${RUNNER_TEMP:-}" ]; then
  export TMPDIR="$RUNNER_TEMP"
fi
exec "$MOAI_SMOKE_BIN" smoke "$@"
