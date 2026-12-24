#!/bin/bash
# Main's zootr tests with the game dump, on the self-hosted dump runner
# (dump.yml). The runner mounts the dump at /dump, a cache at /cache and a
# log folder at /logs. The public log shows only each pass's result line,
# its failing tests' names and its peak memory: the full output quotes
# game text, so it stays in /logs on the runner's host.
#
#   dump-suite.sh SHARD        after every merge: the tests this merge owes
#   dump-suite.sh sweep SHARD  every night, for the nightly release: every
#                              test, then the slow tier
#
# SHARD is half the tests, each its own job, so the two run at once on
# the two dump boxes: `zootr`, up to `zootr-services`, or `live`, the
# ones above it and the command line. Each about 20 minutes when everything
# runs. A box keeps a record of each shard on its own.
#
# A merge doesn't owe every test. The dump never changes, so a test's
# answer moves only when code does, and the time sits in few tests: the
# 137 that take a second or more held 93% of the suite's seconds. So a
# merge's run takes:
#   - a library's tests only if that library or one below it changed
#     (`every_library`, then the command line),
#   - of those, every test under a second,
#   - a slower one only if its own top module changed,
#   - and the tests of `always`, whatever changed.
# The sweep runs everything and times each test, which is where "slower"
# comes from. Whatever this can't tell (a path it doesn't know, a box
# with no record, a test with no time) runs.
#
# A red run stops early: once a pass goes red, the passes after it are
# skipped, and once the other shard's job has failed, this one stops too,
# killing the pass it's in. A red run keeps the old list of hashes, so
# the next run owes whatever this one skipped.
set -uo pipefail

mode=
[ "${1:-}" = sweep ] && mode=sweep && shift
shard=${1:-}
# The libraries with tests that read the dump, the lowest first. A new one
# goes here, and in its shard.
every_library=(zootr-raw zootr-game zootr-ids zootr-logic zootr-content zootr-cosmetics zootr-patch zootr-edits zootr-seed zootr-ap zootr-services zootr-derive zootr-live)
case $shard in
  zootr) libraries=(zootr-raw zootr-game zootr-ids zootr-logic zootr-content zootr-cosmetics zootr-patch zootr-edits zootr-seed zootr-ap zootr-services) ;;
  live) libraries=(zootr-derive zootr-live) ;;
  *)
    echo "usage: dump-suite.sh [sweep] zootr|live" >&2
    exit 2
    ;;
esac
# The slow tier's tests, by the last part of their names, all in
# `zootr-ap`. Each returns at once without ZOOTR_NIGHTLY.
slow=(each_pair_of_options_keeps_its_seeds_rows)
# Each test's seconds at the shard's last sweep on this box: package,
# test, seconds.
times=/cache/test-times-$shard.tsv
# Every source file's hash at the shard's last green run on this box.
# What differs from it is what changed, however many merges the chain
# skipped in between, or ran on the other box.
manifest=/cache/suite-$shard.manifest
# The records from before the shards, which held both: each shard starts
# from them rather than from nothing.
[ -s "$times" ] || [ ! -s /cache/test-times.tsv ] || cp /cache/test-times.tsv "$times"
[ -s "$manifest" ] || [ ! -s /cache/suite.manifest ] || cp /cache/suite.manifest "$manifest"
# A test at or over this many seconds waits for its module to change.
slow_line=1
# Run after every merge, slow or not: the libraries' tests that have gone
# red on main, by the last part of their names, by library. The sweep
# fails on a name no test has, so a rename can't drop one from the list
# unseen.
declare -A always=(
  [zootr-game]=the_dump_has_every_name_in_the_catalog
  [zootr-logic]=the_logic_schemas_are_fresh
  [zootr-edits]=gifts_of_one_flow_hold_each_others_items
  [zootr-seed]="
    an_unreached_check_names_the_steps_it_lacks
    a_check_without_a_rule_reads_its_compiled_need_in_words
    every_gift_has_a_giver"
  [zootr-ap]=names_and_dealt_checks_match_one_to_one
  [zootr-derive]=derived_areas_maps_match_a_fresh_derive
)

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

# What changed since the last green run, from the two lists of hashes.
# `everything` says why every test runs, when it must. Else the changed
# top modules of each library, and whether the command line changed.
now=$(mktemp)
find . -type f -not -path './dump/*' -not -path './target/*' -print0 |
  sort -z | xargs -0 sha1sum > "$now"
everything=
# Each library's changed top modules.
declare -A changed=()
changed_cli=
changed_n64=
sources=()
for library in "${every_library[@]}" zootr-devtools zootr-cli; do
  sources+=("crates/$library/src")
done

# whole LIBRARY: counts every top module of it as changed.
whole() {
  local file
  for file in "crates/$1/src/"*; do
    file=${file##*/}
    changed[$1]+=" ${file%.rs}"
  done
}

# place FILE: counts a crate's file as its library's: one under `src/` as
# its top module, `lib.rs` too, since a module that comes or goes is a
# changed file of its own. A manifest's new dependency moves `Cargo.lock`.
# Any other file (data, a build script) counts for the whole library. The
# developer commands count as the command line, which runs them. A crate
# with no tests of its own here is below every library that has some.
# Fails for a file of no crate.
place() {
  local top=${1#./} library
  case $top in
    # The cosmetics' audio plays it, and its own tests read the dev's ROM.
    crates/n64-audio/src/*)
      changed[zootr-cosmetics]+=" audio"
      changed_n64=1
      return
      ;;
    crates/zootr-devtools/* | crates/zootr-cli/*)
      changed_cli=1
      return
      ;;
    crates/*/*) library=${top#crates/} ;;
    *) return 1 ;;
  esac
  library=${library%%/*}
  if [[ " ${every_library[*]} " != *" $library "* ]]; then
    changed[${every_library[0]}]+=" $library"
    # The patch's tests run the hook.
    [ "$library" != zootr-hook ] || whole zootr-patch
    return
  fi
  case $top in
    */Cargo.toml) changed[$library]+=" Cargo" ;;
    "crates/$library/src/"*)
      top=${top#"crates/$library/src/"}
      top=${top%%/*}
      changed[$library]+=" ${top%.rs}"
      ;;
    *) whole "$library" ;;
  esac
  # What logic reaches holding nothing: the always list.
  [[ " ${changed[zootr-logic]:-} " != *" logic "* ]] || changed[zootr-seed]+=" bare"
}

# owners FILE: a logic file counts for the rules, and for every module
# whose source names it, or else names a folder it is in. One no source
# names runs every test.
declare -A named
owners() {
  local rest=${1#./crates/zootr-logic/data/} needle hit
  changed[zootr-logic]+=" rules logic tools"
  changed[zootr-seed]+=" bare"
  # A place's keys and silver rupee puzzles, and each check's name and
  # impossible or gap mark, are read from every place alike.
  case $rest in
    areas/*/place.toml)
      changed[zootr-logic]+=" key_rooms holders"
      changed[zootr-edits]+=" silver"
      ;;
    areas/*/checks.toml) changed[zootr-logic]+=" impossible check_names" ;;
  esac
  # A room's files are named alike in every place: its place names it.
  case $rest in
    areas/*/*) rest=areas/$(cut -d/ -f2 <<< "$rest") ;;
  esac
  needle=${rest##*/}
  # An actor group's file is named by its group, which a checks file
  # shares: its folder names it.
  case $rest in
    actors/*) needle=actors/ ;;
  esac
  while :; do
    [ -n "${named[$needle]+set}" ] || named[$needle]=$(grep -rlF -e "$needle" "${sources[@]}")
    if [ -n "${named[$needle]}" ]; then
      while read -r hit; do
        place "$hit"
      done <<< "${named[$needle]}"
      return
    fi
    case $rest in
      */*) rest=${rest%/*} ;;
      *) break ;;
    esac
    needle=${rest##*/}/
  done
  everything="$1 changed, which no source names"
}

if [ "$mode" = sweep ]; then
  everything="the sweep"
elif [ ! -s "$manifest" ] || [ ! -s "$times" ]; then
  everything="this box has no record of a sweep yet"
else
  while read -r path; do
    case $path in
      ./crates/zootr-logic/data/*) owners "$path" ;;
      # The AP world's data and code, which the export's tests read.
      ./ap/*)
        changed[zootr-ap]+=" bench export presets released tests"
        changed[zootr-live]+=" ap"
        ;;
      # The logic files' schemas and the globs that give each file its
      # own: read by the schema tests, `rules` and `nav::limits`.
      ./crates/zootr-logic/schema/* | ./.taplo.toml)
        changed[zootr-logic]+=" rules"
        changed[zootr-derive]+=" nav"
        ;;
      # What a machine with no dump builds with: here the build reads the
      # dump, and only the lock's own tests read this, the command line's.
      ./crates/oot-api/oot-api.lock) changed_cli=1 ;;
      # Nothing a test here reads. No shard runs the play server's tests.
      ./app/* | ./crates/zootr-mcp/* | ./.github/workflows/* | ./.vscode/* | ./CHANGELOG.md | ./CONTRIBUTING.md | ./README.md | ./GUIDE.md | \
        ./LICENSE | ./Makefile | ./cliff.toml | ./biome.json | ./.gitignore | ./.gitattributes) ;;
      # The workspace's manifest or lock, a script, or a path this doesn't
      # know, runs everything.
      *) place "$path" || everything="$path changed" ;;
    esac
  done < <(sort "$manifest" "$now" | uniq -u | sed 's/^[0-9a-f]*  //' | sort -u)
fi
# A library runs when it or one below it changed.
declare -A run=()
below=${everything:+1}
for library in "${every_library[@]}"; do
  [ -z "${changed[$library]:-}" ] || below=1
  # Each shard runs only its own.
  [[ " ${libraries[*]} " != *" $library "* ]] || run[$library]=$below
done
run_cli=
[ "$shard" != live ] || run_cli=$below${changed_cli}
if [ -n "$everything" ]; then
  echo "every test: $everything"
else
  said=
  for library in "${every_library[@]}"; do
    said+="${said:+, }$library ($(tr -s ' ' '\n' <<< "${changed[$library]:- nothing}" | sed 1d | sort -u | paste -sd ' ' -))"
  done
  echo "changed: $said${changed_cli:+, the command line}"
fi

# Ends the job: the failing tests' names for the red-main issue, and where
# the full output is.
finish() {
  [ -n "${GITHUB_OUTPUT:-}" ] && echo "failed=${failing[*]}" >> "$GITHUB_OUTPUT"
  # A red run leaves the old list, so the next one owes these modules
  # again.
  if [ "$red" -eq 0 ]; then
    mv "$now" "$manifest"
  else
    rm -f "$now"
  fi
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
  [ -n "${GH_TOKEN:-}" ] || return 1
  curl -sf -H "Authorization: Bearer $GH_TOKEN" -H "Accept: application/vnd.github+json" \
    "$GITHUB_API_URL/repos/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID/attempts/$GITHUB_RUN_ATTEMPT/jobs?per_page=100" |
    jq -e --arg name "$other" '.jobs[] | select(.name == $name and .conclusion == "failure")' > /dev/null ||
    return 1
  stop="$other went red"
  red=1
}

# pass LABEL TEST...: these tests of `lib`'s library in a process of their
# own, from the crate's folder as cargo runs them.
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
    CARGO_MANIFEST_DIR=$PWD RUSTC_BOOTSTRAP=1 "$bin" --exact "$@" "${timed[@]}" > "$out" 2>&1 &
  else
    CARGO_MANIFEST_DIR=$PWD "$bin" --exact "$@" > "$out" 2>&1 &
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
# command line's, with the whole seeds of its `tests/`. Cargo names each
# test binary as it goes, and a library's is the one named for it. The
# patch's take the hook's unicorn tests too, which skip on a hosted runner.
case $shard in
  zootr) targets=(--lib --features zootr-patch/emu) ;;
  live) targets=(-p zootr-devtools -p zootr-cli --lib --bins --tests) ;;
esac
if [ -z "$(printf %s "${run[@]}" "$run_cli")" ]; then
  echo "nothing a test of this shard reads changed"
  finish
fi
if ! cargo test "${libraries[@]/#/--package=}" "${targets[@]}" --no-run > "$log" 2>&1; then
  echo "build failed"
  red=1
  finish
fi
root=$PWD

# lib PACKAGE: its test binary and the tests in it, from its folder.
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
  listed+=$'\n'$tests
  # The sweep times each test, and so does a box's first run. A stable
  # libtest takes the flag only with RUSTC_BOOTSTRAP set. One that refuses
  # it runs untimed, and the last times stand.
  timed=()
  if [ -n "$timing" ] && [ -z "${ZOOTR_NIGHTLY:-}" ] &&
    RUSTC_BOOTSTRAP=1 "$bin" -Z unstable-options --report-time --list > /dev/null 2>&1; then
    timed=(-Z unstable-options --report-time)
  fi
}

# owed LABEL TEST...: a pass of the tests this run owes among these.
owed() {
  local label=$1
  shift
  if [ $# -eq 0 ]; then
    pass "$label"
    return
  fi
  if [ -z "$everything" ]; then
    mapfile -t picked < <(printf '%s\n' "$@" | awk -F '\t' -v package="$package" \
      -v line="$slow_line" -v mods="${changed[$package]:-}" -v always="$(xargs <<< "${always[$package]:-}")" '
      BEGIN {
        n = split(mods, m, " "); for (i = 1; i <= n; i++) changed[m[i]] = 1
        n = split(always, a, " "); for (i = 1; i <= n; i++) kept[a[i]] = 1
      }
      NR == FNR { if ($1 == package) seconds[$2] = $3; next }
      {
        top = $0; sub(/::.*/, "", top)
        last = $0; sub(/.*::/, "", last)
        if (!($0 in seconds) || seconds[$0] < line || (top in changed) || (last in kept)) print
      }' "$times" -)
    if [ ${#picked[@]} -lt $# ]; then
      echo "$label: $(($# - ${#picked[@]})) of $# wait for the sweep"
      [ ${#picked[@]} -gt 0 ] || return
    fi
    set -- "${picked[@]}"
  fi
  pass "$label" "$@"
}

# suite PACKAGE: the library's tests, each module of its `own` in a pass of
# its own and the rest in one more.
suite() {
  local package=$1 module
  lib "$package"
  for module in ${own[$package]:-}; do
    mapfile -t picked < <(grep "^$module::" <<< "$tests")
    owed "$module" "${picked[@]}"
  done
  mapfile -t picked < <(grep -vE "^($(tr ' ' '|' <<< "${own[$package]:-}"))::" <<< "$tests")
  owed "the rest of $package" "${picked[@]}"
}

# Where a timed run keeps its times: the sweep's, or a box's first run.
timing=
# Every test the libraries list, for the sweep's check of `always`.
listed=
if [ "$mode" = sweep ] || [ ! -s "$times" ]; then
  timing=$(mktemp)
fi
for library in "${libraries[@]}"; do
  [ -z "${run[$library]}" ] || suite "$library"
done
cd "$root" || exit 1

# small ARG...: a `cargo test` of tests that are small, in one go.
small() {
  local out
  if stopped; then
    echo "cargo test $*: skipped, $stop"
    return
  fi
  out=$(mktemp)
  cargo test "$@" > "$out" 2>&1 || red=1
  keep "$out"
}
if [ -n "$run_cli" ]; then
  small -p zootr-devtools -p zootr-cli --lib --bins --tests
fi
if [ -n "${run[zootr-cosmetics]:-}" ] && [ -n "$changed_n64$everything" ]; then
  small -p n64-audio --lib
fi
# The new times, whole: a test that is gone drops out, and one that failed
# or never ran has no time, so the next merge runs it.
if [ -n "$timing" ]; then
  # A run that stopped early keeps the last times of the tests it skipped,
  # or the merges after it would owe every one. A failed test drops its
  # time, so the next merge runs it.
  if [ -n "$stop" ] && [ -s "$times" ]; then
    awk -F '\t' -v failed="${failing[*]}" '
      BEGIN { n = split(failed, f, " "); for (i = 1; i <= n; i++) gone[f[i]] = 1 }
      FNR == NR { timed[$1 FS $2] = 1; print; next }
      !(($1 FS $2) in timed) && !($2 in gone)' "$timing" "$times" > "$timing.all" &&
      mv "$timing.all" "$timing"
  fi
  [ -s "$timing" ] && mv "$timing" "$times"
  rm -f "$timing"
fi
if [ "$mode" = sweep ]; then
  for library in "${libraries[@]}"; do
    for name in ${always[$library]:-}; do
      grep -q "::$name$" <<< "$listed" && continue
      echo "\`always\` names $name, which no test has"
      red=1
    done
  done
fi
if [ "$mode" = sweep ] && [ "$shard" = zootr ]; then
  export ZOOTR_NIGHTLY=1
  lib zootr-ap
  mapfile -t picked < <(grep -E "::($(IFS='|' && echo "${slow[*]}"))$" <<< "$tests")
  pass "the slow tier" "${picked[@]}"
fi
finish
