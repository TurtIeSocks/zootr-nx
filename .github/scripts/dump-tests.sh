#!/bin/bash
# A PR's tests with the game dump, on the self-hosted runner the "Dump
# tests" job asks for: only the guards that keep the game's names out of
# this public repo, since a name merged to main is published. The whole
# suite runs on main after the merge (dump-suite.sh). Over 300 PR runs it
# caught only two problems the other jobs missed, one of them a name, while
# each PR waited 11 to 14 minutes for it.
#
# The runner mounts the dump at /dump, a cache at /cache and a log folder
# at /logs. The public log shows only the result lines and failing test
# names: the full output quotes game text, so it stays in /logs on the
# runner's host.
set -uo pipefail

# A build folder of its own and the fixed copy of the checkout to build
# from (dump-slot.sh): `slot` and CARGO_TARGET_DIR set, in the copy.
. "$(dirname "$0")/dump-slot.sh"

log=/logs/$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT.log
export CARGO_TERM_COLOR=never
# Two jobs share a box, so each runs its tests on its slot's half of the
# cores. The build uses every core.
half=$(($(nproc) / 2))
cores=$((slot * half))-$((slot * half + half - 1))
# The AP export's guard regenerates the export (minutes, growing with its
# options): the Rust jobs check the committed export instead.
cargo test -p zootr --lib --no-run > "$log" 2>&1 &&
  taskset -c "$cores" cargo test -p zootr --lib -- known::guard >> "$log" 2>&1
status=$?

grep -E '^test result:|^test .* \.\.\. FAILED$' "$log"
grep -q '^error: could not compile' "$log" && echo "build failed"
echo "full log on the runner's host: $(basename "$log")"
exit $status
