#!/bin/sh
# Cargo for `tauri dev`, signing the debug app for live reads before it runs.
# Tauri calls this as `run <cargo args> -- <app args>`. Anything else, or any
# other OS, goes straight to cargo.
set -e
root=$(cd "$(dirname "$0")/../.." && pwd)
if [ "$1" != run ] || [ "$(uname)" != Darwin ]; then
  exec cargo "$@"
fi
shift
build=""
while [ $# -gt 0 ] && [ "$1" != -- ]; do
  build="$build $1"
  shift
done
[ "$1" = -- ] && shift
# shellcheck disable=SC2086
cargo build $build
app="${CARGO_TARGET_DIR:-$root/target}/debug/zootr-app"
# Sign on every start: a build with nothing new still copies the unsigned
# binary over the signed one, at the time it was built, so neither its time
# nor a marker tells a signed binary from that copy. Signing rewrites the
# binary, and an installed seed's stamp names the binary's time, so the
# built time goes back on after: a later sign would look like a new build
# and reinstall the seed.
touch -r "$app" "$app.built"
codesign -f -s - --entitlements "$root/crates/zootr-cli/live.entitlements" "$app"
touch -r "$app.built" "$app"
exec "$app" "$@"
