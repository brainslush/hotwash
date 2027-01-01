#!/usr/bin/env bash
# Waits for the CI run of a commit that was pushed, and ends with 0 only if it passed:
# wait_for_ci.sh <commit>. Needs gh, logged in or with GH_TOKEN. A release asks this, so that no tag
# publishes what CI did not pass.
#   CI_WAIT_APPEAR_SECONDS  how long a run may take to show up (300)
#   CI_WAIT_POLL_SECONDS    how often it looks (20)
set -euo pipefail

commit=${1:?usage: wait_for_ci.sh <commit>}
appear=${CI_WAIT_APPEAR_SECONDS:-300}
poll=${CI_WAIT_POLL_SECONDS:-20}

# "<id> <status> <conclusion>" of the newest run, or nothing.
newest() {
  gh run list --workflow CI --commit "$commit" --event push --limit 1 \
    --json databaseId,status,conclusion --jq '.[] | "\(.databaseId) \(.status) \(.conclusion)"'
}

began=$SECONDS
while run=$(newest); [ -z "$run" ]; do
  if [ $((SECONDS - began)) -ge "$appear" ]; then
    echo "no CI run for $commit: push it to main first" >&2
    exit 1
  fi
  sleep "$poll"
done

read -r id status conclusion <<< "$run"
echo "CI run $id on $commit is $status"
while [ "$status" != completed ]; do
  sleep "$poll"
  run=$(newest)
  read -r id status conclusion <<< "$run"
done
if [ "$conclusion" != success ]; then
  echo "CI run $id on $commit ended as $conclusion: run it again (gh run rerun $id), then this release" >&2
  exit 1
fi
echo "CI run $id on $commit passed"
