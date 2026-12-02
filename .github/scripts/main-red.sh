#!/bin/bash
# main-red.sh NAME RESULT [JOBS] [TESTS]
# Says in an issue that a run on main failed, and closes the issue when a
# later run passes. A workflow's last job calls it, on a hosted runner.
#
#   NAME    what failed, as the issue names it: "main is red: NAME"
#   RESULT  failure opens the issue, or comments on the open one. success
#           closes it. Anything else (cancelled, skipped) does nothing
#   JOBS    a regex over the run's job names: the jobs NAME stands for
#           (default: all of them)
#   TESTS   failing tests' names, space-separated
set -euo pipefail

name=$1 result=$2 jobs=${3:-.} tests=${4:-}
title="main is red: $name"
api=repos/$GITHUB_REPOSITORY
run="[run $GITHUB_RUN_NUMBER]($GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID)"

issue=$(gh issue list --label main-red --state open --json number,title |
  jq -r --arg title "$title" 'first(.[] | select(.title == $title) | .number)')

case $result in
  success)
    [ -n "$issue" ] || exit 0
    # An old run passing on a rerun says nothing about a newer red one:
    # each report below ends with its run's number.
    newest=$(gh issue view "$issue" --json body,comments --jq '.body, .comments[].body' |
      tr -d '\r' | sed -n 's/^<!-- run \([0-9]*\) -->$/\1/p' | sort -n | tail -n 1)
    if [ "$GITHUB_RUN_NUMBER" -lt "${newest:-0}" ]; then
      echo "#$issue stays open: run $newest is newer and red"
      exit 0
    fi
    gh issue close "$issue" --comment "Green again at $GITHUB_SHA, $run."
    exit 0
    ;;
  failure) ;;
  *)
    echo "$name: $result, nothing to report"
    exit 0
    ;;
esac

# The jobs NAME stands for that failed in this run.
failed=$(gh api "$api/actions/runs/$GITHUB_RUN_ID/attempts/$GITHUB_RUN_ATTEMPT/jobs?per_page=100" |
  jq -r --arg jobs "$jobs" \
    '.jobs[] | select(.conclusion == "failure" and (.name | test($jobs))) | "- [\(.name)](\(.html_url))"')

# The newest earlier run on main in which those jobs all passed, and the
# PRs merged since: one of them broke it.
workflow=${GITHUB_WORKFLOW_REF%@*}
green=
while read -r id sha; do
  if gh api "$api/actions/runs/$id/jobs?per_page=100" | jq -e --arg jobs "$jobs" \
    '[.jobs[] | select(.name | test($jobs)) | .conclusion | select(. != "skipped")]
      | length > 0 and all(. == "success")' > /dev/null; then
    green=$sha
    break
  fi
done < <(gh api "$api/actions/workflows/${workflow##*/}/runs?branch=main&status=completed&per_page=30" |
  jq -r --argjson run "$GITHUB_RUN_NUMBER" \
    '.workflow_runs[] | select(.run_number < $run) | "\(.id) \(.head_sha)"')
merged=
if [ -n "$green" ]; then
  # A merge commit's first line ends "#N from BRANCH", and its third is
  # the PR's title.
  merged=$(gh api "$api/compare/$green...$GITHUB_SHA" --paginate --jq \
    '.commits[].commit.message | select(startswith("Merge pull request #")) | split("\n")
      | "- \(.[0] | split(" ")[3]) \(.[2] // "")"')
fi

body=$(mktemp)
{
  echo "Red at $GITHUB_SHA, $run."
  echo
  echo "Failed jobs:"
  echo "${failed:-- none listed}"
  if [ -n "$tests" ]; then
    echo
    echo "Failing tests:"
    # One name a word, with no globbing. The first fifty, read to the end:
    # a closed pipe would end the script.
    read -ra names <<< "$tests"
    # shellcheck disable=SC2016 # the backticks are Markdown's
    printf -- '- `%s`\n' "${names[@]}" | sed -n '1,50p'
  fi
  echo
  if [ -n "$green" ]; then
    echo "Merged since the last green run ($green):"
    echo "${merged:-- nothing}"
  else
    echo "No green run among the last 30."
  fi
  echo
  echo "<!-- run $GITHUB_RUN_NUMBER -->"
} > "$body"

if [ -n "$issue" ]; then
  gh issue comment "$issue" --body-file "$body"
else
  gh label create main-red --color B60205 --description "A run on main failed" 2> /dev/null || true
  gh issue create --title "$title" --label main-red --body-file "$body"
fi
