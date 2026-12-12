#!/bin/sh
# The command step of Squeal's record action (spec 018 D46,
# record/action.yml). It runs the workflow's command once, as one argument
# to `bash -eo pipefail -c`, under this commit's `squeal ci record` with
# `--out` the fresh parts directory, and exits with the command's code.
# - full: no filter, no label;
# - label (`shard: i/N`): `--shard i/N`, a command that splits itself (D39);
# - selected (`shard: i`): `--select plan.json --shard i/N`, N the plan's
#   shard count. A plan that is missing, unreadable or for another commit
#   runs the command unfiltered, with a warning; a shard past N is a
#   mistake in the workflow and fails with exit 2 before the command runs.
# Without a parts directory the command runs unrecorded.
case $0 in
  */*) squeal_record_here=${0%/*} ;;
  *) squeal_record_here=. ;;
esac
squeal_ci_root=$(cd "$squeal_record_here/.." && pwd)
. "$squeal_ci_root/ci/lib.sh"

squeal_record_command=${SQUEAL_RECORD_COMMAND-}
squeal_record_shard=${SQUEAL_RECORD_SHARD-}
squeal_record_parts=${SQUEAL_RECORD_PARTS-}

# Prints the plan's shard count and its commit (`-` for none) when $1 is a
# `squeal-select/1` plan; fails otherwise. Old JavaScript, any node will do.
squeal_record_plan_js='
var plan = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8"));
var to = plan && plan.to;
if (plan.format !== "squeal-select/1" || !Array.isArray(plan.shards) || !to ||
    (to.commit !== null && typeof to.commit !== "string")) process.exit(1);
console.log(plan.shards.length + " " + (to.commit === null ? "-" : to.commit));'

# Sets squeal_record_filter to `select` for shard $1 of the plan in
# directory $2, or warns and leaves it empty when that plan cannot be used.
squeal_record_select() {
  squeal_record_file=$2/plan.json
  squeal_record_unfiltered="the command runs unfiltered, and its results stay out of squeal export."
  if [ "${SQUEAL_RECORD_DOWNLOAD-}" != success ] ||
    ! squeal_record_read=$(node -e "$squeal_record_plan_js" "$squeal_record_file" 2>/dev/null); then
    squeal_ci_warn "The record action has no readable plan from squeal select in this run attempt: $squeal_record_unfiltered"
    return
  fi
  squeal_record_count=${squeal_record_read%% *}
  squeal_record_commit=${squeal_record_read#* }
  if [ "$squeal_record_commit" != - ] &&
    [ "$squeal_record_commit" != "$(git rev-parse HEAD 2>/dev/null)" ]; then
    squeal_ci_warn "The plan from squeal select is for commit $squeal_record_commit, not this checkout: $squeal_record_unfiltered"
    return
  fi
  if [ "$1" -gt "$squeal_record_count" ]; then
    printf '::error title=Squeal::%s\n' "The record action's shard is $1, and the plan from squeal select has $squeal_record_count shards: pass its matrix shard." >&2
    exit 2
  fi
  squeal_record_filter=select
}

squeal_record_filter=
case ${SQUEAL_RECORD_MODE-} in
  label) squeal_record_filter=label ;;
  selected) [ -z "${SQUEAL_RECORD_PLAN-}" ] || squeal_record_select "$squeal_record_shard" "$SQUEAL_RECORD_PLAN" ;;
esac

set -- bash -eo pipefail -c "$squeal_record_command"
[ -n "$squeal_record_parts" ] || exec "$@"
case $squeal_record_filter in
  select) set -- --select "$squeal_record_file" --shard "$squeal_record_shard/$squeal_record_count" -- "$@" ;;
  label) set -- --shard "$squeal_record_shard" -- "$@" ;;
  *) set -- -- "$@" ;;
esac
exec "$squeal_ci_root/ci/bin/squeal" ci record --out "$squeal_record_parts" "$@"
