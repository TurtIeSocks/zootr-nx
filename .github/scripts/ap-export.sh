#!/bin/bash
# A fresh AP export of the checkout into its ap/znx/data, on the
# self-hosted dump runner (ap-export.yml). It builds in one of the dump
# jobs' build folders, so it reuses their build.
set -uo pipefail

out="$PWD/ap/znx/data"
. "$(dirname "$0")/dump-slot.sh"

cargo run -q -p zootr -- --game /dump/oot.nup ap export --out "$out"
