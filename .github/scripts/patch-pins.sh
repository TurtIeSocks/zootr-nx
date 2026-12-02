#!/usr/bin/env bash
# patch-pins.sh DIR: the Patch check. DIR holds the pins each Rust job
# saved (pins-Linux, pins-macOS, pins-Windows, each a pins.txt of `pin
# RELEASE NAME HASH` lines) and, on a PR, main's side of its merge
# (pins-base). The three OSes must agree. On a PR, a patch that differs
# from main's needs the `patch` label, and the label needs a patch that
# differs. PR names the PR, GH_TOKEN reads its labels when this runs, so a
# re-run sees a label added since.
set -euo pipefail

dir=$1
summary=${GITHUB_STEP_SUMMARY:-/dev/stderr}
fail() { echo "::error::$1" >&2; echo "$1" >> "$summary"; exit 1; }
# Windows may end its lines in \r.
pins() {
  [[ -s $dir/pins-$1/pins.txt ]] || fail "no pins from $1"
  tr -d '\r' < "$dir/pins-$1/pins.txt"
}

head=$(pins Linux)
for os in macOS Windows; do
  other=$(pins "$os")
  if ! diff -u <(echo "$head") <(echo "$other") > "$dir/os.diff"; then
    cat "$dir/os.diff"
    fail "Linux and $os build different patches (diff above)"
  fi
done

if [[ -z ${PR:-} ]]; then
  echo "The three OSes build the same patch." >> "$summary"
  exit 0
fi

# Each RELEASE NAME whose hash moved, was added or was dropped.
base=$(pins base)
moved=$(diff <(echo "$base") <(echo "$head") | sed -n 's/^[<>] pin //p' |
  cut -d' ' -f1,2 | sort -u | paste -sd, - | sed 's/,/, /g' || true)
labelled=$(gh pr view "$PR" --repo "$GITHUB_REPOSITORY" --json labels \
  --jq 'any(.labels[]; .name == "patch")')

case "$moved,$labelled" in
  ,false) echo "The patch: unchanged." >> "$summary" ;;
  ,true) fail "Labelled \`patch\`, and changes nothing: take the label off" ;;
  *,true) echo "Changes the patch: $moved." >> "$summary" ;;
  *) fail "Changes the patch ($moved): label it \`patch\` if that's meant, then re-run this job" ;;
esac
