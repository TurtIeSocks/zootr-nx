# Sourced by the jobs that build on the self-hosted dump runner
# (dump-suite.sh, ap-export.sh, main-zootr.sh). The runner mounts the dump
# at /dump and a cache at /cache. This takes the build folder
# (CARGO_TARGET_DIR), copies the checkout into the fixed source copy and
# moves there, with the dump linked where the crate looks for it. The
# caller keeps fd 9: the folder's lock.

if [ ! -f /dump/oot.nup ]; then
  echo "no dump at /dump/oot.nup: refusing to run the tests without it"
  exit 1
fi

# One build folder, main's. Main's chain builds here, a job at a time
# (dump.yml). A PR's job runs main's binary and builds nothing of its
# own, but on a box whose copy is missing or old it builds main's
# (main-zootr.sh), which can fall beside the chain: hence the lock. Two
# jobs in one folder let one's build replace the other's: its build
# script, baked with a deleted checkout's path, or a test binary the
# other then ran. A job holds the lock until it exits (it goes with the
# process, even on a cancel), and another waits for it.
exec 9> /cache/target.lock
if ! flock -n 9; then
  echo "the build folder is busy, waiting for it"
  flock 9
fi
export CARGO_TARGET_DIR=/cache/target

# The build folder grows with every toolchain and dependency bump.
if [ -d "$CARGO_TARGET_DIR" ] && [ "$(du -s --block-size=1G "$CARGO_TARGET_DIR" | cut -f1)" -gt 10 ]; then
  echo "build folder over 10 GB, wiping it"
  rm -rf "$CARGO_TARGET_DIR"
fi

# Build from a fixed copy of the checkout. Each job checks out to a new
# path with every file new, so cargo rebuilt all our crates and rustc's
# incremental cache never matched. rsync --checksum
# without -t rewrites only the files whose content changed, so the rest
# keep their old times. Then only changed crates rebuild, and rustc reuses
# the unchanged parts of zootr: a one-line edit built in 44 s against
# 173 s. --delete drops files the checkout no longer has.
src=/cache/src
mkdir -p "$src"
rsync -rlpc --delete --exclude .git ./ "$src/"
cd "$src" || exit 1

# The tests open ../../dump/oot.nup from the crate.
ln -sf /dump/oot.nup dump/oot.nup

# Leaves the zootr just built from main on the box, for a PR's name guard
# to run over the PR's checkout without a build of its own
# (name-guard.sh). Moved into place whole, so a job never runs half a
# copy. Its time says when the box last got one (main-zootr.sh).
leave_zootr() {
  mkdir -p /cache/bin &&
    cp "$CARGO_TARGET_DIR/debug/zootr" /cache/bin/zootr.new &&
    mv /cache/bin/zootr.new /cache/bin/zootr
}
