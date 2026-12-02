#!/bin/bash
# The zootr tests with the game dump, on the self-hosted runner the "Dump
# tests" job asks for. The runner mounts the dump at /dump, a cache at
# /cache and a log folder at /logs. The public log shows only the result
# lines and failing test names: the full output quotes game text, so it
# stays in /logs on the runner's host.
set -uo pipefail

# A build folder of its own and the fixed copy of the checkout to build
# from (dump-slot.sh): `slot` and CARGO_TARGET_DIR set, in the copy.
. "$(dirname "$0")/dump-slot.sh"

log=/logs/$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT.log
# The nightly run adds the checks too slow for every PR.
[ "${GITHUB_EVENT_NAME:-}" = schedule ] && export ZOOTR_NIGHTLY=1
# Every run but a PR's (main, the nightly, the release PR's dispatch) adds
# the checks that only need to catch up after a merge: the committed
# derives against fresh ones, about 470 s.
[ "${GITHUB_EVENT_NAME:-}" != pull_request ] && export ZOOTR_AFTER_MERGE=1
export CARGO_TERM_COLOR=never
# Two jobs share a box, so each runs its tests on its slot's half of the
# cores. The test threads and par_map follow the CPU affinity, so a job
# runs half as much at once: on 4 of 8 cores the suite peaked at 4.5 GB
# against 6.6 GB on all 8, in about the same time, which a few long tests
# set. Two at 6.6 GB OOM-killed each other on 15 GB. The build uses
# every core.
half=$(($(nproc) / 2))
cores=$((slot * half))-$((slot * half + half - 1))
# A PR runs only the guards that keep the game's names out of this public
# repo: a name merged to main is published. The whole suite runs on main
# after the merge, and nightly. Over 300 PR runs it caught only two
# problems the other jobs missed, one of them a name, while each PR waited
# 11 to 14 minutes for it.
targets=(--lib --bins --tests)
filters=()
if [ "${GITHUB_EVENT_NAME:-}" = pull_request ]; then
  targets=(--lib)
  # The AP export's guard regenerates the export (minutes, growing with
  # its options): the Rust jobs check the committed export instead.
  filters=(-- known::guard)
  echo "a PR: only the name guards, the whole suite runs on main"
fi
cargo test -p zootr "${targets[@]}" --no-run > "$log" 2>&1 &&
  taskset -c "$cores" cargo test -p zootr "${targets[@]}" "${filters[@]}" >> "$log" 2>&1
status=$?

grep -E '^test result:|^test .* \.\.\. FAILED$' "$log"
grep -q '^error: could not compile' "$log" && echo "build failed"
echo "full log on the runner's host: $(basename "$log")"
exit $status
