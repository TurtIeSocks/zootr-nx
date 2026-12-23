#!/usr/bin/env bash
# The hidden line a release's notes end with, naming the AP contract
# (`AP_COMPAT` in crates/zootr-seed/src/ap_seed/mod.rs) it carries an Archipelago game
# on under. The app's update notice reads it (app/src/lib/release.ts) to
# warn when an update can't continue the installed AP game.
set -euo pipefail
src="$(dirname "$0")/../../crates/zootr-seed/src/ap_seed/mod.rs"
n=$(sed -n 's/^pub const AP_COMPAT: u32 = \([0-9][0-9]*\);$/\1/p' "$src")
test -n "$n" || { echo "no AP_COMPAT in $src" >&2; exit 1; }
echo "<!-- ap-compat: $n -->"
