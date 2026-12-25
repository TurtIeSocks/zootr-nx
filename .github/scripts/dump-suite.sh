#!/bin/bash
# Main's zootr tests with the game dump, on the self-hosted dump runner
# (dump.yml). The runner mounts the dump at /dump, a cache at /cache and a
# log folder at /logs. The public log shows only each pass's result line,
# its failing tests' names and its peak memory: the full output quotes
# game text, so it stays in /logs on the runner's host.
#
#   dump-suite.sh SHARD        after a merge: every test
#   dump-suite.sh sweep SHARD  every night, for the nightly release: every
#                              test and `night`'s ignored ones, each timed
#
# SHARD is half the tests, each its own job, so the two run at once on
# the two dump boxes: `zootr`, up to `zootr-services`, or `live`, the
# ones above it, the command line and the suite of whole seeds.
#
# A library's test asks what its own code returns and takes under a second,
# and what only the whole can show is in one suite that makes each thing
# once (crates/zootr-cli/tests/suite), so there is nothing to pick: a merge
# runs them all. The sweep goes red on a library's test that takes longer.
#
# A red run stops early: once a pass goes red, the passes after it are
# skipped, and once the other shard's job has failed, this one stops too,
# killing the pass it's in. A sweep's shard doesn't stop for the other's:
# one night then says all there is to fix.
set -uo pipefail

mode=
[ "${1:-}" = sweep ] && mode=sweep && shift
shard=${1:-}
case $shard in
  zootr) libraries=(zootr-raw zootr-game zootr-ids zootr-logic zootr-content n64-audio zootr-cosmetics zootr-patch zootr-edits zootr-seed zootr-ap zootr-services) ;;
  live) libraries=(zootr-derive zootr-live) ;;
  *)
    echo "usage: dump-suite.sh [sweep] zootr|live" >&2
    exit 2
    ;;
esac
# What `live` runs beside its libraries, each test of which may make a
# whole thing: a seed, or a start checked for a playtest.
clients=(zootr-devtools zootr-mcp zootr-cli)
# Each test's seconds at the shard's last sweep on this box: package,
# test, seconds.
times=/cache/test-times-$shard.tsv
# The library whose ignored tests the sweep runs too, each in a process of
# its own: they work on whole maps, two of them for minutes.
night=zootr-derive
# The seconds a library's test may take: one, and a fifth for the few that
# wait out a second's limit. derive's and nav's work on whole maps, and
# may take longer.
slow_line=1.2
slow='^(zootr-derive\t|zootr-live\tnav::)'

# The build folder and the fixed copy of the checkout to build from
# (dump-build.sh): CARGO_TARGET_DIR set, in the copy.
. "$(dirname "$0")/dump-build.sh"

log=/logs/$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT${mode:+-$mode}-$shard.log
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
declare -A own=([zootr-derive]="derive nav" [zootr-live]=nav)
# A pass that peaks over this fails, in kB. Growth then shows as a red run
# with a number, before the kernel kills the job: a box has 15.6 GB, no
# swap, and about 1.5 GB held by others. Each box runs one job at a time
# (the build folder's lock), so a pass has the rest.
ceiling=$((13 * 1024 * 1024))
# glibc gives each thread's allocations an arena of their own and keeps
# what's freed there, so a parallel pass held every thread's high water at
# once: derive's 94 tests peaked at 7458 MB, 5790 MB with two arenas, in
# the same time.
export MALLOC_ARENA_MAX=2

red=0
failing=()
# Why the run stopped early, once it has: the rest is skipped.
stop=
# The other shard's job, which `stopped` watches.
case $shard in
  zootr) other=live ;;
  live) other=zootr ;;
esac
other="$([ "$mode" = sweep ] && echo Sweep || echo Suite) ($other)"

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
  # The sweep's lines end with the test's time.
  grep -E '^test result:|^test .* \.\.\. FAILED( <[0-9.]+s>)?$' "$1"
  mapfile -t -O "${#failing[@]}" failing < <(sed -n 's/^test \(.*\) \.\.\. FAILED\( <[0-9.]*s>\)\{0,1\}$/\1/p' "$1")
  rm -f "$1"
}

# Whether the run has stopped: a pass went red, or the other shard's job
# failed. GH_TOKEN reads the run's jobs. Without it, or when the API
# doesn't answer, nothing stops: the run goes on as it would.
stopped() {
  [ -n "$stop" ] && return 0
  if [ "$red" -ne 0 ]; then
    stop="a pass went red"
    return 0
  fi
  [ -n "${GH_TOKEN:-}" ] && [ -z "$mode" ] || return 1
  curl -sf -H "Authorization: Bearer $GH_TOKEN" -H "Accept: application/vnd.github+json" \
    "$GITHUB_API_URL/repos/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID/attempts/$GITHUB_RUN_ATTEMPT/jobs?per_page=100" |
    jq -e --arg name "$other" '.jobs[] | select(.name == $name and .conclusion == "failure")' > /dev/null ||
    return 1
  stop="$other went red"
  red=1
}

# pass LABEL TEST...: these tests of `lib`'s library in a process of their
# own, from the crate's folder as cargo runs them, `extra` before them.
extra=()
pass() {
  local label=$1 out pid kb peak=0 status ran tick=0
  shift
  if stopped; then
    echo "$label: skipped, $stop"
    return
  fi
  if [ $# -eq 0 ]; then
    # With no name the binary would run every test.
    echo "$label: no test by that name"
    red=1
    return
  fi
  out=$(mktemp)
  # Cargo sets CARGO_MANIFEST_DIR for the tests it runs, and the AP world's
  # data is found by it.
  if [ ${#timed[@]} -gt 0 ]; then
    CARGO_MANIFEST_DIR=$PWD RUSTC_BOOTSTRAP=1 "$bin" "${extra[@]}" --exact "$@" "${timed[@]}" > "$out" 2>&1 &
  else
    CARGO_MANIFEST_DIR=$PWD "$bin" "${extra[@]}" --exact "$@" > "$out" 2>&1 &
  fi
  pid=$!
  # The process's high-water mark, which goes when it ends: the last one
  # read stands.
  while kb=$(awk '/^VmHWM:/ { print $2 }' "/proc/$pid/status" 2> /dev/null) && [ -n "$kb" ]; do
    peak=$kb
    sleep 1
    # Every half minute, whether the other shard went red.
    if [ $((++tick % 30)) -eq 0 ] && stopped; then
      echo "$label: stopped, $stop"
      kill "$pid" 2> /dev/null
    fi
  done
  wait "$pid"
  status=$?
  ran=$(sed -n 's/^test result: .* \([0-9]*\) passed; \([0-9]*\) failed;.*/\1 \2/p' "$out" |
    awk '{ print $1 + $2 }')
  echo "$label, $# tests: peak $((peak / 1024)) MB"
  [ ${#timed[@]} -eq 0 ] ||
    sed -n "s/^test \(.*\) \.\.\. ok <\([0-9.]*\)s>$/$package\t\1\t\2/p" "$out" >> "$timing"
  # In the full log too, which then says how a killed pass ended.
  grep -q '^test result:' "$out" ||
    echo "no result line: the tests ended with status $status" | tee -a "$out"
  keep "$out"
  # A renamed module or test can't pass with nothing checked. A pass the
  # other shard stopped ran nothing to the end.
  if [ "${ran:-0}" -eq 0 ] && [ -z "$stop" ]; then
    echo "$label ran no test"
    status=1
  fi
  if [ "$peak" -gt "$ceiling" ]; then
    echo "$label peaked over $((ceiling / 1024)) MB"
    status=1
  fi
  [ "$status" -eq 0 ] || red=1
}

# The shard's tests build once: its libraries' and, for `live`, the
# clients', with the whole seeds of the command line's `tests/`. Cargo names each
# test binary as it goes, and a library's is the one named for it. The
# patch's take the hook's unicorn tests too, which skip on a hosted runner.
case $shard in
  zootr) targets=(--lib --features zootr-patch/emu) ;;
  live) targets=("${clients[@]/#/--package=}" --lib --bins --tests) ;;
esac
if ! cargo test "${libraries[@]/#/--package=}" "${targets[@]}" --no-run > "$log" 2>&1; then
  echo "build failed"
  red=1
  finish
fi
root=$PWD

# lib PACKAGE: its test binary and the tests in it, from its folder. All of
# it stays set for the passes after, the sweep's ignored tests too.
lib() {
  package=$1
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
  # A stable libtest takes the flag only with RUSTC_BOOTSTRAP set. One that
  # refuses it runs untimed, and the last times stand.
  timed=()
  if [ -n "$timing" ] &&
    RUSTC_BOOTSTRAP=1 "$bin" -Z unstable-options --report-time --list > /dev/null 2>&1; then
    timed=(-Z unstable-options --report-time)
  fi
}

# suite PACKAGE: the library's tests, each module of its `own` in a pass of
# its own and the rest in one more.
suite() {
  local module
  lib "$1"
  for module in ${own[$package]:-}; do
    mapfile -t picked < <(grep "^$module::" <<< "$tests")
    pass "$module" "${picked[@]}"
  done
  mapfile -t picked < <(grep -vE "^($(tr ' ' '|' <<< "${own[$package]:-}"))::" <<< "$tests")
  pass "the rest of $package" "${picked[@]}"
  [ -z "$timing" ] || alone
}

# over TIMES: the tests in TIMES that took longer than they may.
over() {
  awk -F '\t' -v line="$slow_line" '$3 > line' "$1" | grep -vP "$slow"
}

# Fails `picked`'s tests that take too long by themselves. A pass's time
# for a test holds what the tests beside it took from it, and what it was
# the first to make for them all. So where one looks slow they run again,
# one at a time, three times over, each in another order, and a test's
# least time is its own.
alone() {
  local all=$timing own_times slow_ones seed
  grep -qP "^$package\t" <<< "$(over "$all")" || return 0
  timing=$(mktemp)
  for seed in 1 2 3; do
    extra=(--test-threads 1 --shuffle-seed "$seed")
    pass "$package one at a time, run $seed" "${picked[@]}"
  done
  extra=()
  own_times=$timing timing=$all
  sort -t $'\t' -k 2,2 -k 3,3n "$own_times" | sort -t $'\t' -k 2,2 -u -s > "$own_times.least"
  slow_ones=$(over "$own_times.least")
  rm -f "$own_times" "$own_times.least"
  [ -n "$slow_ones" ] || return 0
  echo "over $slow_line s, which a library's test may not be: a smaller input, or the suite"
  echo "$slow_ones"
  mapfile -t -O "${#failing[@]}" failing < <(cut -f 2 <<< "$slow_ones")
  too_slow=1
}

# Where the sweep keeps its times, and whether a library's test took too
# long. That turns the run red at its end, so it still says all it found.
timing=
too_slow=
[ "$mode" != sweep ] || timing=$(mktemp)
for library in "${libraries[@]}"; do
  suite "$library"
  # Alone, since a whole derive takes most of a box's memory.
  if [ "$mode$library" = "sweep$night" ]; then
    extra=(--ignored)
    for name in $("$bin" --list --format terse --ignored | sed -n 's/: test$//p'); do
      pass "$name" "$name"
    done
    extra=()
  fi
done
cd "$root" || exit 1
if [ "$shard" = live ]; then
  if stopped; then
    echo "the clients and the suite: skipped, $stop"
  else
    out=$(mktemp)
    cargo test "${clients[@]/#/--package=}" --lib --bins --tests > "$out" 2>&1 || red=1
    keep "$out"
  fi
fi

if [ -n "$timing" ]; then
  # A run that stopped early leaves the last sweep's times.
  if [ -z "$stop" ]; then mv "$timing" "$times"; else rm -f "$timing"; fi
fi
[ -z "$too_slow" ] || red=1
finish
