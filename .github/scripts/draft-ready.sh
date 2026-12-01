#!/usr/bin/env bash
# Prints the id of TAG's draft release once its latest.json carries VERSION
# and every platform, and fails otherwise. tauri-action merges latest.json
# by read, modify, write, so two builds finishing together could drop a
# platform: a draft is only ready to publish once this passes.
#
# Usage: draft-ready.sh TAG VERSION (needs GH_TOKEN and GITHUB_REPOSITORY)
set -euo pipefail

tag=$1
version=$2

id=$(gh api --paginate "repos/$GITHUB_REPOSITORY/releases" \
  --jq ".[] | select(.draft and .tag_name == \"$tag\") | .id" | head -n 1)
test -n "$id" || { echo "no draft tagged $tag" >&2; exit 1; }

asset=$(gh api "repos/$GITHUB_REPOSITORY/releases/$id/assets" \
  --jq '.[] | select(.name == "latest.json") | .id')
test -n "$asset" || { echo "$tag's draft has no latest.json" >&2; exit 1; }

gh api -H "Accept: application/octet-stream" \
  "repos/$GITHUB_REPOSITORY/releases/assets/$asset" |
  jq -e --arg v "$version" '.version == $v and (.platforms
    | has("darwin-aarch64") and has("windows-x86_64") and has("linux-x86_64"))' >&2

echo "$id"
