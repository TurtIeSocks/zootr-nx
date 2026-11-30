#!/usr/bin/env bash
# set-version.sh VERSION: sets the workspace version in the root Cargo.toml.
# Every crate inherits it, and the app's bundles take theirs from the app
# crate. `-i.bak` works with both GNU and BSD sed.
set -euo pipefail
version=${1:?usage: set-version.sh VERSION}
sed -i.bak '/^\[workspace.package\]/,/^\[/s/^version = ".*"$/version = "'"$version"'"/' Cargo.toml
rm Cargo.toml.bak
grep -qx "version = \"$version\"" Cargo.toml
