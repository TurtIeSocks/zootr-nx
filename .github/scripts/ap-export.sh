#!/bin/bash
# A fresh AP export of the checkout into its ap/znx/data, on the
# self-hosted dump runner (dump.yml). It builds in the suite's build
# folder (dump-build.sh), so the suite after it reuses the build.
set -uo pipefail

out="$PWD/ap/znx/data"
. "$(dirname "$0")/dump-build.sh"

# Built first, so the log says how long the build took and how long the
# export, whose own phases follow (ZOOTR_AP_TIMINGS).
time cargo build -q -p zootr --bin zootr || exit 1
# Main's zootr stays on the box, for a PR's name guard to run over the
# PR's checkout without a build of its own (name-guard.sh). Moved into
# place whole, so a job never runs half a copy, and a copy that fails is a
# red job: a stale guard would say nothing.
if [ "${GITHUB_REF:-}" = refs/heads/main ]; then
  mkdir -p /cache/bin &&
    cp "$CARGO_TARGET_DIR/debug/zootr" /cache/bin/zootr.new &&
    mv /cache/bin/zootr.new /cache/bin/zootr || exit 1
fi
export ZOOTR_AP_TIMINGS=1
time cargo run -q -p zootr -- --game /dump/oot.nup ap export --out "$out"
