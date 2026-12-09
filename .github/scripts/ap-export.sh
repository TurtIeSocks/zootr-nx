#!/bin/bash
# ap-export.sh [OUT]: a fresh AP export of the checkout into OUT, an
# absolute path (default its ap/znx/data), on the self-hosted dump runner
# (dump.yml). It builds in the suite's build folder (dump-build.sh), so
# the suite after it reuses the build. A folder outside the checkout keeps
# the export out of the copy the tests build from.
set -uo pipefail

out=${1:-$PWD/ap/znx/data}
. "$(dirname "$0")/dump-build.sh"

# Built first, so the log says how long the build took and how long the
# export, whose own phases follow (ZOOTR_AP_TIMINGS).
time cargo build -q -p zootr-cli --bin zootr || exit 1
# Main's zootr stays on the box for a PR's name guard (dump-build.sh). A
# copy that fails is a red job: a stale guard would say nothing.
if [ "${GITHUB_REF:-}" = refs/heads/main ]; then
  leave_zootr || exit 1
fi
export ZOOTR_AP_TIMINGS=1
time cargo run -q -p zootr-cli -- --game /dump/oot.nup ap export --out "$out"
