#!/bin/sh
# The first step of Squeal's record action (spec 018 D46, record/action.yml).
# It reads `shard` and writes the step outputs the later steps use: `mode`
# (full, selected or label), `index`, `parts` and `plan` in a fresh
# directory under the runner's temp, and `artifact`, the parts' name scoped
# by the run attempt. A `shard` or `command` that cannot be right is a
# mistake in the workflow: it fails the step with exit 2 before the command
# runs (D20.2). A temp directory it cannot make leaves `parts` empty: the
# command then runs unrecorded.
case $0 in
  */*) squeal_record_here=${0%/*} ;;
  *) squeal_record_here=. ;;
esac
squeal_ci_root=$(cd "$squeal_record_here/.." && pwd)
. "$squeal_ci_root/ci/lib.sh"

squeal_record_usage() {
  printf '::error title=Squeal::%s\n' "$(squeal_ci_escape "$1")" >&2
  exit 2
}

squeal_record_shard=${SQUEAL_RECORD_SHARD-}
squeal_record_attempt=${SQUEAL_RECORD_ATTEMPT-}
[ -n "${SQUEAL_RECORD_COMMAND-}" ] || squeal_record_usage "The record action needs a command."
case $squeal_record_attempt in
  '' | *[!0-9]*) squeal_record_usage "The record action needs github.run_attempt, got \"$squeal_record_attempt\"." ;;
esac

squeal_record_bad="The record action's shard is \"$squeal_record_shard\": leave it empty for the full command, give the select action's matrix shard (1, 2, ...), or i/N for a command that splits itself."
case $squeal_record_shard in
  '')
    squeal_record_mode=full
    squeal_record_index=1
    ;;
  *[!0-9/]* | 0* | /* | */ | */*/* | */0*) squeal_record_usage "$squeal_record_bad" ;;
  */*)
    squeal_record_mode=label
    squeal_record_index=${squeal_record_shard%/*}
    [ "$squeal_record_index" -le "${squeal_record_shard#*/}" ] 2>/dev/null ||
      squeal_record_usage "$squeal_record_bad"
    ;;
  *)
    squeal_record_mode=selected
    squeal_record_index=$squeal_record_shard
    ;;
esac

if [ "$squeal_record_mode" = selected ]; then
  squeal_record_artifact=squeal-selected-$squeal_record_attempt-$squeal_record_index
else
  squeal_record_artifact=squeal-parts-$squeal_record_attempt-$squeal_record_index
fi

if squeal_record_dir=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/squeal-record-XXXXXX"); then
  squeal_record_parts=$squeal_record_dir/parts
  squeal_record_plan=$squeal_record_dir/plan
else
  squeal_ci_warn "The record action cannot make a temp directory: the command runs without recording, so this step shares no results."
  squeal_record_parts=
  squeal_record_plan=
fi

printf 'mode=%s\nindex=%s\nparts=%s\nplan=%s\nartifact=%s\n' \
  "$squeal_record_mode" "$squeal_record_index" "$squeal_record_parts" \
  "$squeal_record_plan" "$squeal_record_artifact" >>"$GITHUB_OUTPUT"
