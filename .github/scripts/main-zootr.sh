#!/bin/bash
# main-zootr.sh [due]: main's zootr on this box, for a PR's name guard
# (name-guard.sh), on the self-hosted runner the "Dump tests" job asks for.
#
# Main's chain leaves its zootr at /cache/bin/zootr after each export
# (ap-export.sh), but only on the box that export ran on: each box has its
# own /cache. So a box can have no copy, or an old one. `due` prints true
# on a box with no copy or one over a day old. With no argument this
# builds main's zootr there: main's tree, never the PR's, in main's build
# folder (dump-build.sh). That takes minutes where the scan takes seconds,
# and a box does it once a day at the most.
set -uo pipefail

zootr=/cache/bin/zootr

due() {
  [ ! -x "$zootr" ] || [ -n "$(find "$zootr" -mmin +1440)" ]
}

if [ "${1:-}" = due ]; then
  if due; then echo true; else echo false; fi
  exit 0
fi

# Main's tree, beside the PR's checkout the guard scans after this.
scripts=$(cd "$(dirname "$0")" && pwd)
main=$(mktemp -d)
git fetch -q --depth 1 origin main &&
  git archive FETCH_HEAD | tar -x -C "$main" || exit 1
cd "$main" || exit 1
. "$scripts/dump-build.sh"

# Another job may have built it while this one waited for the folder.
if due; then
  # This script is the PR's and the tree is main's: a main from before the
  # command line had its own crate keeps the binary in the library's.
  package=zootr-cli
  [ -d crates/zootr-cli ] || package=zootr
  time cargo build -q -p "$package" --bin zootr || exit 1
  leave_zootr || exit 1
fi
