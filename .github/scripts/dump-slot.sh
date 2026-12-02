# Sourced by the jobs on the self-hosted dump runner (dump-tests.sh,
# dump-suite.sh, ap-export.sh). The runner mounts the dump at /dump and a
# cache at /cache. This claims a build folder (`slot`, CARGO_TARGET_DIR),
# copies the checkout into that folder's fixed source copy and moves
# there, with the dump linked where the crate looks for it. The caller
# keeps fd 9: the folder's lock.

if [ ! -f /dump/oot.nup ]; then
  echo "no dump at /dump/oot.nup: refusing to run the tests without it"
  exit 1
fi

# One build folder a job. The box runs two jobs at once, and a shared
# folder let one job's build replace another's: its build script, baked
# with a deleted checkout's path, or a test binary another job then ran.
# A job claims a free folder with flock and holds it until it exits (the
# lock goes with the process, even on a cancel), so no two jobs ever share
# one. With every folder taken it waits for the first, never sharing.
for slot in 0 1; do
  exec 9>"/cache/target-$slot.lock"
  flock -n 9 && break
  exec 9>&-
  slot=
done
if [ -z "$slot" ]; then
  slot=0
  exec 9>"/cache/target-$slot.lock"
  echo "both build folders busy, waiting for one"
  flock 9
fi
export CARGO_TARGET_DIR=/cache/target-$slot

# The build folder grows with every toolchain and dependency bump.
if [ -d "$CARGO_TARGET_DIR" ] && [ "$(du -s --block-size=1G "$CARGO_TARGET_DIR" | cut -f1)" -gt 10 ]; then
  echo "build folder over 10 GB, wiping it"
  rm -rf "$CARGO_TARGET_DIR"
fi

# Build from a fixed copy of the checkout, one a build folder. Each job
# checks out to a new path with every file new, so cargo rebuilt all our
# crates and rustc's incremental cache never matched. rsync --checksum
# without -t rewrites only the files whose content changed, so the rest
# keep their old times. Then only changed crates rebuild, and rustc reuses
# the unchanged parts of zootr: a one-line edit built in 44 s against
# 173 s. --delete drops files the checkout no longer has.
src=/cache/src-$slot
mkdir -p "$src"
rsync -rlpc --delete --exclude .git ./ "$src/"
cd "$src" || exit 1

# The tests open ../../dump/oot.nup from the crate.
ln -sf /dump/oot.nup dump/oot.nup
