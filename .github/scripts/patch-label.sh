#!/usr/bin/env bash
# patch-label.sh PR: `true` when the PR carries the `patch` label now, else
# `false`. It asks GitHub each time and never reads the run's event, so a
# re-run sees a label added or taken off since. GH_TOKEN reads the PR.
set -euo pipefail

# Windows may end the line in \r.
gh pr view "$1" --repo "$GITHUB_REPOSITORY" --json labels \
  --jq 'any(.labels[]; .name == "patch")' | tr -d '\r'
