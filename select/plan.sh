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

# D38's keys, each once, in a shape the matrix and its guard can read.
squeal_select_seen= squeal_select_lines=
while IFS= read -r squeal_select_line || [ -n "$squeal_select_line" ]; do
  squeal_select_key=${squeal_select_line%%=*}
  squeal_select_value=${squeal_select_line#*=}
  case $squeal_select_key in
    full | selected_count | shard_count | matrix | export_commits) ;;
    *) squeal_select_fail "squeal ci select wrote an unexpected output: $squeal_select_line" ;;
  esac
  case " $squeal_select_seen " in
    *" $squeal_select_key "*) squeal_select_fail "squeal ci select wrote $squeal_select_key twice" ;;
  esac
  squeal_select_seen="$squeal_select_seen $squeal_select_key"
  squeal_select_lines="$squeal_select_lines$squeal_select_line
"
  eval "squeal_select_got_$squeal_select_key=\$squeal_select_value"
done <"$squeal_select_outputs"
for squeal_select_key in full selected_count shard_count matrix export_commits; do
  case " $squeal_select_seen " in
    *" $squeal_select_key "*) ;;
    *) squeal_select_fail "squeal ci select wrote no $squeal_select_key output; the plan is unknown, not empty" ;;
  esac
done
case $squeal_select_got_full in
  true | false) ;;
  *) squeal_select_fail "squeal ci select wrote full=$squeal_select_got_full" ;;
esac
for squeal_select_key in selected_count shard_count; do
  eval "squeal_select_value=\$squeal_select_got_$squeal_select_key"
  case $squeal_select_value in
    '' | *[!0-9]*) squeal_select_fail "squeal ci select wrote $squeal_select_key=$squeal_select_value" ;;
  esac
done
case $squeal_select_got_matrix in
  '{"shard":['*']}') ;;
  *) squeal_select_fail "squeal ci select wrote matrix=$squeal_select_got_matrix" ;;
esac
if [ "$squeal_select_got_shard_count" -eq 0 ]; then
  [ "$squeal_select_got_full" = false ] && [ "$squeal_select_got_matrix" = '{"shard":[]}' ] ||
    squeal_select_fail "squeal ci select planned no shard for full=$squeal_select_got_full, matrix=$squeal_select_got_matrix"
elif [ "$squeal_select_got_matrix" = '{"shard":[]}' ]; then
  squeal_select_fail "squeal ci select wrote an empty matrix for $squeal_select_got_shard_count shard(s)"
fi
[ -s "$squeal_select_plan" ] || squeal_select_fail "squeal ci select wrote no plan to $squeal_select_plan"

{
  printf '%s' "$squeal_select_lines"
  printf 'plan=%s\n' "$squeal_select_plan"
} >>"$GITHUB_OUTPUT" || squeal_select_fail "cannot append to $GITHUB_OUTPUT"
