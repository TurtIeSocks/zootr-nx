#!/usr/bin/env bash
# pinned-toolchain.sh: installs the toolchain rust-toolchain.toml pins and
# takes every other one off the runner.
#
# The cache action keys on the version of every installed toolchain, the
# runner image's own stable included. That one moves as GitHub rolls a new
# image out, and for days some runners carry each: two cache keys, and a
# run that lands on the other image builds from nothing.
set -euo pipefail

# The first word of each line, which is a toolchain's name. Windows ends
# its lines in \r.
names() { tr -d '\r' | cut -d' ' -f1; }

rustup toolchain install
pinned=$(rustup show active-toolchain | head -1 | names)
# Whatever runs outside the checkout gets the pinned one too.
rustup default "$pinned"
rustup toolchain list | names | while read -r name; do
  [[ $name == "$pinned" ]] || rustup toolchain uninstall "$name"
done
rustup toolchain list
