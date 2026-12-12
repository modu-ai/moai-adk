#!/bin/bash
# RC1 benchmark harness (#2190, REQ-D4-01).
#
# Measures moai internal operations on a fixed fixture with fixed conditions:
#   - the binary from $CARGO_TARGET_DIR (built by the caller; debug/release is
#     recorded by the caller in the report)
#   - WARMUP discarded runs, then SAMPLES timed runs per operation
#   - per run: wall time via $EPOCHREALTIME around the child process; max RSS
#     via /usr/bin/time -l (macOS: bytes) in a separate sampling pass
#   - p50/p95 over the SAMPLES (nearest-rank on the sorted list), computed by jq
#
# Emits one markdown table row per operation on stdout. The caller records the
# environment, commands and iteration counts in the report (REQ-D4-01).
# Comparisons are allowed only against this baseline (no reduction-rate claims).
#
# Usage: benchmark.sh [SAMPLES] [WARMUP]   (defaults: 12 2)
# Requires: the binary built at ${CARGO_TARGET_DIR:-target}/debug/moai, jq, awk.

set -euo pipefail

SAMPLES="${1:-12}"
WARMUP="${2:-2}"
REPO="$(git rev-parse --show-toplevel)"
BIN="${CARGO_TARGET_DIR:-target}/debug/moai"
FIXTURE="$(mktemp -d /tmp/moai-bench-fixture.XXXXXX)"
export FIXTURE

mkdir -p "$FIXTURE/skills/moai/workflows" "$FIXTURE/.moai-cli"
printf '%s\n' '{"schema_version":2,"project_id":"bench","purpose":"Benchmark fixture","tools":["Rust"],"development_methods":["TDD"],"hosts":["claude","codex"],"interview_revision":"bench-1"}' \
    > "$FIXTURE/.moai-cli/project.yaml"
printf '%s\n' '{"protocol_version":1,"language":"en","workflow_reference":"skills/moai/workflows","local_file":"none","workflow_id":"bench-flow","native_roles":[],"skill_projections":[]}' \
    > "$FIXTURE/generation-request.json"
printf '%s\n' '{"schema_version":2,"project_id":"bench","purpose":"Benchmark fixture","tools":["Rust"],"development_methods":["TDD"],"hosts":["claude","codex"]}' \
    > "$FIXTURE/project-request.json"
trap 'rm -rf "$FIXTURE"' EXIT

# One timed run of the operation: wall time from bash's `time` keyword with
# TIMEFORMAT='%6R' (microsecond resolution — macOS bash has no EPOCHREALTIME),
# written to stdout in milliseconds.
run_timed() {
    local stdin_file="$1" workdir="$2"
    shift 2
    local TIMEFORMAT='%6R'
    local ms
    if [ "$stdin_file" = "-" ]; then
        ms="$({ time ( cd "$workdir" && "$BIN" "$@" < /dev/null > /dev/null 2> /dev/null ) ; } 2>&1)"
    else
        ms="$({ time ( cd "$workdir" && "$BIN" "$@" < "$stdin_file" > /dev/null 2> /dev/null ) ; } 2>&1)"
    fi
    awk -v s="$ms" 'BEGIN { printf "%.6f\n", s * 1000 }'
}

# Timing loop for one operation (wall time only): label via $BENCH_LABEL, the
# operation's argv after the binary as positional arguments.
bench_op_time() {
    local stdin_file="$1" workdir="$2"
    shift 2
    local -a times=()
    local i t0 t1 p50 p95 pmin pmax
    for ((i = 0; i < WARMUP; i++)); do
        run_timed "$stdin_file" "$workdir" "$@" > /dev/null
    done
    for ((i = 0; i < SAMPLES; i++)); do
        times+=("$(run_timed "$stdin_file" "$workdir" "$@")")
    done
    read -r p50 p95 pmin pmax < <(
        printf '%s\n' "${times[@]}" | jq -rs '
            [.[] | tonumber] | sort_by(.) as $r | ($r | length) as $n |
            [
                $r[([((0.5 * $n) | ceil) - 1, 0] | max)],
                $r[([((0.95 * $n) | ceil) - 1, 0] | max)],
                $r[0],
                $r[-1]
            ] | join(" ")'
    )
    printf '| %s | %.1f | %.1f | %.1f | %.1f |\n' "$label" "$p50" "$p95" "$pmin" "$pmax"
}

# One RSS run of the operation: max resident set size (bytes) from
# /usr/bin/time -l on macOS, read back from its stderr.
run_rss_once() {
    local stdin_file="$1" workdir="$2"
    shift 2
    local out rss
    if [ "$stdin_file" = "-" ]; then
        out="$( ( cd "$workdir" && /usr/bin/time -l "$BIN" "$@" < /dev/null > /dev/null ) 2>&1 )"
    else
        out="$( ( cd "$workdir" && /usr/bin/time -l "$BIN" "$@" < "$stdin_file" > /dev/null ) 2>&1 )"
    fi
    rss="$(printf '%s\n' "$out" | grep 'maximum resident set size' | awk '{print $1}')"
    [ -n "$rss" ] || rss=0
    printf '%s\n' "$rss"
}

# RSS sampling loop for one operation: max RSS per run via /usr/bin/time -l.
bench_op_rss() {
    local stdin_file="$1" workdir="$2"
    shift 2
    local -a rss=()
    local i p50 p95
    for ((i = 0; i < WARMUP; i++)); do
        run_rss_once "$stdin_file" "$workdir" "$@" > /dev/null
    done
    for ((i = 0; i < SAMPLES; i++)); do
        rss+=("$(run_rss_once "$stdin_file" "$workdir" "$@")")
    done
    read -r p50 p95 < <(
        printf '%s\n' "${rss[@]}" | jq -rs '
            [.[] | tonumber] | sort_by(.) as $r | ($r | length) as $n |
            [
                ($r[([((0.5 * $n) | ceil) - 1, 0] | max)] / 1048576),
                ($r[([((0.95 * $n) | ceil) - 1, 0] | max)] / 1048576)
            ] | join(" ")'
    )
    printf '| %s | %.1f | %.1f |\n' "$label" "$p50" "$p95"
}

run_time_ops() {
    label="project-plan (fixture)"
    echo "$(bench_op_time "$FIXTURE/project-request.json" "$FIXTURE" project-plan "$FIXTURE")"
    label="generation-plan (fixture)"
    echo "$(bench_op_time "$FIXTURE/generation-request.json" "$FIXTURE" generation-plan "$FIXTURE")"
    label="package-inspect (skills/moai)"
    echo "$(bench_op_time "-" "$REPO" package-inspect "$REPO/skills/moai")"
}

run_rss_ops() {
    label="project-plan (fixture)"
    echo "$(bench_op_rss "$FIXTURE/project-request.json" "$FIXTURE" project-plan "$FIXTURE")"
    label="generation-plan (fixture)"
    echo "$(bench_op_rss "$FIXTURE/generation-request.json" "$FIXTURE" generation-plan "$FIXTURE")"
    label="package-inspect (skills/moai)"
    echo "$(bench_op_rss "-" "$REPO" package-inspect "$REPO/skills/moai")"
}

# Index bytes/LOC over tracked files (git ls-files): the whole repository and
# the skills/moai package. Deterministic at a fixed commit — no timing involved.
run_loc_ops() {
    label="저장소 전체 (tracked files)"
    row="$(bench_loc "")"
    echo "$row"
    label="skills/moai 패키지"
    row="$(bench_loc "skills/moai")"
    echo "$row"
}

# One bytes/LOC row: sums the byte size and newline count of every tracked file
# matching the pathspec, from the repository top level. An empty pathspec means
# every tracked file. The counts come from `cat | wc` over the same file list,
# and the thousands separators are re-inserted to keep the table's format.
bench_loc() {
    local pathspec="$1"
    local -a cmd=(ls-files -z)
    local bytes lines bytes_c lines_c
    if [ -n "$pathspec" ]; then
        cmd+=(-- "$pathspec")
    fi
    bytes="$(git -C "$REPO" "${cmd[@]}" | xargs -0 cat | wc -c | tr -d ' ')"
    lines="$(git -C "$REPO" "${cmd[@]}" | xargs -0 cat | wc -l | tr -d ' ')"
    bytes_c="$(printf '%s' "$bytes" | awk '{ n = $1; s = ""; while (length(n) > 3) { s = "," substr(n, length(n) - 2) s; n = substr(n, 1, length(n) - 3) } print n s }')"
    lines_c="$(printf '%s' "$lines" | awk '{ n = $1; s = ""; while (length(n) > 3) { s = "," substr(n, length(n) - 2) s; n = substr(n, 1, length(n) - 3) } print n s }')"
    printf '| %s | %s | %s |\n' "$label" "$bytes_c" "$lines_c"
}

echo "| 연산 | p50 (ms) | p95 (ms) | 최소 (ms) | 최대 (ms) |"
echo "| --- | --- | --- | --- | --- |"
run_time_ops
echo
echo "| 연산 | RSS p50 (MiB) | RSS p95 (MiB) |"
echo "| --- | --- | --- |"
run_rss_ops
echo
echo "| 대상 | bytes | LOC |"
echo "| --- | --- | --- |"
run_loc_ops
