#!/bin/bash
# A fresh AP export of the checkout into its ap/znx/data, on the
# self-hosted dump runner (ap-export.yml). It builds in one of the dump
# jobs' build folders, so it reuses their build.
set -uo pipefail

out="$PWD/ap/znx/data"
. "$(dirname "$0")/dump-slot.sh"

# Built first, so the log says how long the build took and how long the
# export, whose own phases follow (ZOOTR_AP_TIMINGS).
time cargo build -q -p zootr --bin zootr || exit 1
export ZOOTR_AP_TIMINGS=1
time cargo run -q -p zootr -- --game /dump/oot.nup ap export --out "$out"
