#!/bin/bash
# Main's zootr tests with the game dump, on the self-hosted dump runner
# (dump.yml). The runner mounts the dump at /dump, a cache at /cache and a
# log folder at /logs. The public log shows only each pass's result line,
# its failing tests' names and its peak memory: the full output quotes
# game text, so it stays in /logs on the runner's host.
#
#   dump-suite.sh        the whole suite, after every merge
#   dump-suite.sh daily  the slow tier: the tests too slow for every merge
#   dump-suite.sh due    prints true when the slow tier is due, else false
set -uo pipefail

mode=${1:-}
# The slow tier's tests, by the last part of their names. Each returns at
# once without ZOOTR_NIGHTLY.
slow=(each_pair_of_options_keeps_its_seeds_rows)
# When the slow tier last passed: this file's time, which a green one
# sets. On the cache mount, so it outlives the job.
stamp=/cache/daily.ok

case $mode in
  "" | daily) ;;
  due)
    # Once a day: due when the last green one is over 20 hours old, so the
    # hour of a day's first merge can drift. A lost file makes it run once
    # more, and a red one leaves the file alone, so the next run tries
    # again.
    if [ -n "$(find "$stamp" -mmin -1200 2> /dev/null)" ]; then
      echo false
    else
      echo true
    fi
    exit 0
    ;;
  *)
    echo "usage: dump-suite.sh [daily|due]" >&2
    exit 2
    ;;
esac

# The build folder and the fixed copy of the checkout to build from
# (dump-build.sh): CARGO_TARGET_DIR set, in the copy.
. "$(dirname "$0")/dump-build.sh"

log=/logs/$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT${mode:+-$mode}.log
export CARGO_TERM_COLOR=never
# The checks that only need to catch up after a merge: the committed
# derives against fresh ones.
export ZOOTR_AFTER_MERGE=1
# Four tests at a time, on every core: the tests that thread themselves
# use the rest.
export RUST_TEST_THREADS=4
# The top modules whose tests get a process of their own, by the library
# that has them, before that library's every other test in one more. The
# test binary never gives memory back, so one process for everything
# ended up holding what every test before had held: 11.4 GB, against
# 6.9 GB for the largest of these.
own_zootr=(ap)
own_zootr_live=(derive nav)
# A pass that peaks over this fails, in kB. Growth then shows as a red run
# with a number, long before the kernel kills the job: the box has 15 GB
# and no swap.
ceiling=$((8 * 1024 * 1024))

red=0
failing=()

# Ends the job: the failing tests' names for the red-main issue, and where
# the full output is.
finish() {
  [ -n "${GITHUB_OUTPUT:-}" ] && echo "failed=${failing[*]}" >> "$GITHUB_OUTPUT"
  echo "full log on the runner's host: $(basename "$log")"
  exit "$red"
}

# Moves a step's output to the full log. The public log gets its result
# lines and its failing tests, whose names `failing` keeps.
keep() {
  cat "$1" >> "$log"
  grep -E '^test result:|^test .* \.\.\. FAILED$' "$1"
  mapfile -t -O "${#failing[@]}" failing < <(sed -n 's/^test \(.*\) \.\.\. FAILED$/\1/p' "$1")
  rm -f "$1"
}

# pass LABEL TEST...: these tests of `lib`'s library in a process of their
# own, from the crate's folder as cargo runs them.
pass() {
  local label=$1 out pid kb peak=0 status ran
  shift
  if [ $# -eq 0 ]; then
    # With no name the binary would run every test.
    echo "$label: no test by that name"
    red=1
    return
  fi
  out=$(mktemp)
  # Cargo sets CARGO_MANIFEST_DIR for the tests it runs, and the AP world's
  # data is found by it.
  CARGO_MANIFEST_DIR=$PWD "$bin" --exact "$@" > "$out" 2>&1 &
  pid=$!
  # The process's high-water mark, which goes when it ends: the last one
  # read stands.
  while kb=$(awk '/^VmHWM:/ { print $2 }' "/proc/$pid/status" 2> /dev/null) && [ -n "$kb" ]; do
    peak=$kb
    sleep 1
  done
  wait "$pid"
  status=$?
  ran=$(sed -n 's/^test result: .* \([0-9]*\) passed; \([0-9]*\) failed;.*/\1 \2/p' "$out" |
    awk '{ print $1 + $2 }')
  echo "$label, $# tests: peak $((peak / 1024)) MB"
  # In the full log too, which then says how a killed pass ended.
  grep -q '^test result:' "$out" ||
    echo "no result line: the tests ended with status $status" | tee -a "$out"
  keep "$out"
  # A renamed module or test can't pass with nothing checked.
  if [ "${ran:-0}" -eq 0 ]; then
    echo "$label ran no test"
    status=1
  fi
  if [ "$peak" -gt "$ceiling" ]; then
    echo "$label peaked over $((ceiling / 1024)) MB"
    status=1
  fi
  [ "$status" -eq 0 ] || red=1
}

# The lib's integration tests, once there are any. Never `--tests`, which
# names the lib's tests too and would run them all again in one process.
integration=()
compgen -G 'crates/zootr/tests/*.rs' > /dev/null && integration=(--test '*')

# Everything builds once: the two libraries' tests and the command
# line's. Cargo names each test binary as it goes, and a library's is the
# one named for it.
targets=(-p zootr -p zootr-live -p zootr-cli --lib --bins "${integration[@]}")
[ "$mode" = daily ] && targets=(-p zootr --lib)
if ! cargo test "${targets[@]}" --no-run > "$log" 2>&1; then
  echo "build failed"
  red=1
  finish
fi
root=$PWD

# lib PACKAGE: its test binary and the tests in it, from its folder.
lib() {
  cd "$root" || exit 1
  bin=$(sed -n "s/^ *Executable unittests src\/lib\.rs (\(.*\/${1//-/_}-[0-9a-f]*\))\$/\1/p" "$log")
  if [ ! -x "$bin" ]; then
    echo "cargo named no test binary for $1"
    red=1
    finish
  fi
  bin=$(realpath "$bin")
  cd "crates/$1" || exit 1
  tests=$("$bin" --list --format terse | sed -n 's/: test$//p')
}

# suite PACKAGE MODULE...: the library's tests, each MODULE in a pass of
# its own and the rest in one more.
suite() {
  local package=$1 module
  shift
  lib "$package"
  for module in "$@"; do
    mapfile -t picked < <(grep "^$module::" <<< "$tests")
    pass "$module" "${picked[@]}"
  done
  mapfile -t picked < <(grep -vE "^($(IFS='|' && echo "$*"))::" <<< "$tests")
  pass "the rest of $package" "${picked[@]}"
}

if [ "$mode" = daily ]; then
  lib zootr
  export ZOOTR_NIGHTLY=1
  mapfile -t picked < <(grep -E "::($(IFS='|' && echo "${slow[*]}"))$" <<< "$tests")
  pass "the slow tier" "${picked[@]}"
  [ "$red" -eq 0 ] && touch "$stamp"
  finish
fi
suite zootr "${own_zootr[@]}"
suite zootr-live "${own_zootr_live[@]}"
cd "$root" || exit 1

# small ARG...: a `cargo test` of tests that are small, in one go.
small() {
  local out
  out=$(mktemp)
  cargo test "$@" > "$out" 2>&1 || red=1
  keep "$out"
}
small -p zootr-cli --lib --bins
[ ${#integration[@]} -eq 0 ] || small -p zootr "${integration[@]}"
finish
