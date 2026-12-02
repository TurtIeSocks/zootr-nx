#!/bin/bash
# A PR's check with the game dump, on the self-hosted runner the "Dump
# tests" job asks for: the guard that keeps the game's names out of this
# public repo, since a name merged to main is published. The whole suite
# runs on main after the merge (dump-suite.sh).
#
# Nothing of the PR builds here. Main's zootr scans this checkout by the
# checkout's own guard.toml. Main's chain leaves it at /cache/bin/zootr
# (ap-export.sh), and on a box whose copy is missing or a day old the
# job's step before this one builds it from main (main-zootr.sh). So a PR
# that changes the guard's code is judged by main's guard, and its own
# unit tests run in the Rust jobs.
#
# The runner mounts the dump at /dump, a cache at /cache and a log folder
# at /logs. The public log shows where each name is, never the name: the
# full output stays in /logs on the runner's host.
set -uo pipefail

zootr=/cache/bin/zootr
log=/logs/$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT.log

if [ ! -f /dump/oot.nup ]; then
  echo "no dump at /dump/oot.nup: refusing to pass with nothing checked"
  exit 1
fi
if [ ! -x "$zootr" ]; then
  echo "no zootr at $zootr: main-zootr.sh builds it on a box with none"
  exit 1
fi

# What it reads of the dump once, it keeps here, as the jobs that build do.
export ZOOTR_CACHE=/cache/zootr
"$zootr" --game /dump/oot.nup probe guard . > "$log" 2>&1
status=$?

# Each offender is a line `file:line: name`.
places=$(sed -n 's/^\([^:]*:[0-9][0-9]*\): .*/\1/p' "$log")
if [ "$status" -eq 0 ]; then
  # Its own words, or a pass that scanned nothing would look the same.
  if ! grep -x 'no game name written as text' "$log"; then
    echo "the guard ended well without saying what it found"
    status=1
  fi
elif [ -n "$places" ]; then
  echo "$(wc -l <<< "$places" | tr -d ' ') of the game's names written as text, at:"
  echo "$places"
  echo "Use a known::* const, a logic vocabulary word, or a made-up name in a test."
else
  echo "the guard failed with status $status before it listed a name"
fi
echo "full log on the runner's host: $(basename "$log")"
exit "$status"
