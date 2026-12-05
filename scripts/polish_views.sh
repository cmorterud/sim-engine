#!/usr/bin/env bash
# Takes the polish views (`--polish`, data/polish_views.toml) with one build of the program, for
# the Landscape workflow and for reviewing a change by hand:
#
#     scripts/polish_views.sh <program> <out dir> [view...]
#
# With no views named it takes them all. The software renderer on CI runners sometimes crashes
# (see landscape_maps.sh), so each view is taken on its own and a view whose run fails is tried
# once more. If it fails again the other views still go ahead and the failure is a warning. The
# script fails only if no view could be taken at all.
set -u
program="$1"
out="$2"
shift 2
if [ "$#" -eq 0 ]; then
  set -- $(sed -n 's/^name = "\(.*\)"$/\1/p' "$(dirname "$0")/../data/polish_views.toml")
fi
taken=0
failed=()
for view in "$@"; do
  for attempt in 1 2; do
    xvfb-run -a -s "-screen 0 1440x900x24" "$program" --polish "$out" --polish-only "$view" ${POLISH_ARGS:-}
    status=$?
    if [ "$status" -eq 0 ]; then
      taken=$((taken + 1))
      continue 2
    fi
    echo "::warning::polish: $view failed on attempt $attempt (exit $status)"
  done
  failed+=("$view")
done
if [ "${#failed[@]}" -gt 0 ]; then
  echo "::warning::polish: no complete pictures of ${failed[*]} in $out"
  if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    echo "Polish: the renderer crashed twice on ${failed[*]} for $out; those views' pictures may be partial or missing." >> "$GITHUB_STEP_SUMMARY"
  fi
fi
[ "$taken" -gt 0 ]
