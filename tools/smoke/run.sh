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
exec "$MOAI_SMOKE_BIN" smoke "$@"
