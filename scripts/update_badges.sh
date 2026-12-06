#!/usr/bin/env bash
# Puts the README's badge numbers on the badges branch, for the CI jobs that measure them:
#
#     scripts/update_badges.sh <file.json>...
#
# Each file is a shields.io endpoint badge (https://shields.io/badges/endpoint-badge), drawn from
# raw.githubusercontent.com/<repo>/badges/<name>.json. The branch holds only these files, as a
# single commit replaced each time, so it never grows. Files this run does not name are kept, so
# the jobs that write different badges (coverage nightly, lines of code and determinism on each
# push to main, the release when one is published) never wipe one another's. If two jobs push at
# once, the later one finds the branch moved, starts again from the new one, and tries again.
#
# Needs GITHUB_TOKEN with contents: write, and GITHUB_REPOSITORY, as in a GitHub Actions job.
set -euo pipefail
[ "$#" -gt 0 ] || { echo "usage: $0 <file.json>..." >&2; exit 2; }
for file in "$@"; do
  jq -e '.schemaVersion == 1 and (.label | type) == "string" and (.message | type) == "string"' "$file" > /dev/null \
    || { echo "$file is not a shields.io endpoint badge" >&2; exit 1; }
done

remote="${BADGES_REMOTE:-https://x-access-token:${GITHUB_TOKEN}@github.com/${GITHUB_REPOSITORY}.git}"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
git init -q -b badges "$work"
git -C "$work" config user.name "github-actions[bot]"
git -C "$work" config user.email "41898282+github-actions[bot]@users.noreply.github.com"

for attempt in 1 2 3 4 5; do
  # The branch as it is now: its files, and the commit to replace (none before the first badge).
  rm -rf "${work:?}"/*.json
  old=""
  if git -C "$work" fetch -q --depth 1 "$remote" badges 2>/dev/null; then
    old=$(git -C "$work" rev-parse FETCH_HEAD)
    git -C "$work" checkout -q FETCH_HEAD -- .
  fi
  for file in "$@"; do
    cp "$file" "$work/$(basename "$file")"
  done
  git -C "$work" add -A .
  tree=$(git -C "$work" write-tree)
  if [ -n "$old" ] && [ "$tree" = "$(git -C "$work" rev-parse "$old^{tree}")" ]; then
    echo "The badges already show these numbers."
    exit 0
  fi
  commit=$(git -C "$work" commit-tree "$tree" -m "Badges for ${GITHUB_SHA:0:7}: $(cd "$work" && ls *.json | tr '\n' ' ')")
  if git -C "$work" push -q --force-with-lease="badges:$old" "$remote" "$commit:refs/heads/badges"; then
    echo "Badges updated: $*"
    exit 0
  fi
  echo "The badges branch moved; trying again ($attempt)."
  sleep $((attempt * 3))
done
echo "::error::Could not update the badges branch" >&2
exit 1
