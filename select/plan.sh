#!/bin/sh
# The planning step of select/action.yml (spec 018 D45, row 018-112). It runs
# `squeal ci select --github-output --out <fresh dir>/plan.json` through the
# sibling `ci/bin/squeal` of the same commit, with the action's inputs from
# the environment (never expressions in the script). It passes D38's five
# outputs on verbatim and adds `plan`, the manifest's path for the upload.
# A usage error keeps its exit 2. Outputs that are missing or do not form a
# plan fail the step: they must never read as an empty plan. Only an
# explicit `shard_count=0` with `full=false` may skip the test matrix.
case $0 in
  */*) squeal_select_here=${0%/*} ;;
  *) squeal_select_here=. ;;
esac
squeal_select_here=$(cd "$squeal_select_here" && pwd)
squeal_select_cli=$squeal_select_here/../ci/bin/squeal

squeal_select_fail() {
  echo "::error title=Squeal select::$1"
  exit 1
}

squeal_select_temp=${RUNNER_TEMP:-${TMPDIR:-/tmp}}
squeal_select_dir=$(mktemp -d "$squeal_select_temp/squeal-select.XXXXXX") ||
  squeal_select_fail "cannot make a directory under $squeal_select_temp"
squeal_select_outputs=$squeal_select_dir/outputs
squeal_select_plan=$squeal_select_dir/plan.json
: >"$squeal_select_outputs" || squeal_select_fail "cannot write $squeal_select_outputs"

# The `=` form, so an input never reads as a flag of its own.
set -- ci select "--runner=${SQUEAL_SELECT_RUNNER:-vitest}"
[ -n "${SQUEAL_SELECT_BASE-}" ] && set -- "$@" "--base=$SQUEAL_SELECT_BASE"
[ -n "${SQUEAL_SELECT_SHARDS-}" ] && set -- "$@" "--shards=$SQUEAL_SELECT_SHARDS"
[ -n "${SQUEAL_SELECT_TARGET_SECONDS-}" ] &&
  set -- "$@" "--target-seconds=$SQUEAL_SELECT_TARGET_SECONDS"
[ -n "${SQUEAL_SELECT_MAX_SHARDS-}" ] && set -- "$@" "--max-shards=$SQUEAL_SELECT_MAX_SHARDS"
set -- "$@" --github-output "--out=$squeal_select_plan"

GITHUB_OUTPUT=$squeal_select_outputs "$squeal_select_cli" "$@"
squeal_select_code=$?
[ "$squeal_select_code" -eq 0 ] || exit "$squeal_select_code"

# Check the small D38 output file before exposing it to the matrix job.
# Use awk, not node: D42 still returns a plan on a runner without Node.
awk -F= '
  NF != 2 || seen[$1]++ { exit 1 }
  $1 == "full"           && $2 ~ /^(true|false)$/ { full = $2; next }
  $1 == "selected_count" && $2 ~ /^[0-9]+$/       { selected = $2; next }
  $1 == "shard_count"    && $2 ~ /^[0-9]+$/       { count = $2; next }
  $1 == "matrix"         { matrix = $2; next }
  $1 == "export_commits" { next }
  { exit 1 }
  END {
    if (NR != 5 || count > length(matrix)) exit 1
    if (count == 0 && (full != "false" || selected != 0)) exit 1
    expected = "{\"shard\":["
    for (i = 1; i <= count; i++) expected = expected (i == 1 ? "" : ",") i
    if (matrix != expected "]}") exit 1
  }
' "$squeal_select_outputs" || squeal_select_fail "missing or inconsistent ci select outputs; the plan is unknown, not empty"
[ -s "$squeal_select_plan" ] || squeal_select_fail "squeal ci select wrote no plan to $squeal_select_plan"

{
  cat "$squeal_select_outputs" &&
    printf 'plan=%s\n' "$squeal_select_plan"
} >>"$GITHUB_OUTPUT" || squeal_select_fail "cannot append to $GITHUB_OUTPUT"
