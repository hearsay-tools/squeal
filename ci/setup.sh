#!/bin/sh
# The one step of Squeal's GitHub Action (spec 018 D20, ci/action.yml). It
# puts ci/bin on the job's PATH, so the job's later steps have `squeal`,
# writes SQUEAL_NODE_TEST_REPORTER (D23.1), and checks that Squeal can run
# with the node on the PATH. It always exits 0.
# When Squeal cannot run, it warns in the job log and the step summary, and
# `squeal` passes through (ci/lib.sh). When the CLI does not start on a Node
# that meets the floor, it tells `squeal` so through $GITHUB_ENV.
case $0 in
  */*) squeal_ci_action=${0%/*} ;;
  *) squeal_ci_action=. ;;
esac
squeal_ci_action=$(cd "$squeal_ci_action" && pwd)
squeal_ci_root=$(cd "$squeal_ci_action/.." && pwd)
. "$squeal_ci_action/lib.sh"

if [ -n "${GITHUB_PATH-}" ]; then
  printf '%s\n' "$squeal_ci_action/bin" >>"$GITHUB_PATH"
fi

# Spec 018 D23.1: later steps name this path as --test-reporter. Write it
# also when Squeal cannot run: the file is in this checkout (D20.2).
if [ -n "${GITHUB_ENV-}" ]; then
  { printf 'SQUEAL_NODE_TEST_REPORTER=%s\n' "$squeal_ci_root/plugins/claude-code/dist/ci/node-test-reporter.mjs" >>"$GITHUB_ENV"; } 2>/dev/null || :
fi

squeal_ci_passes="The squeal command passes through: squeal ci record runs the command without recording, squeal ci select plans the full suite, squeal ci proof proves nothing, and squeal ci export and squeal ci publish do nothing. Each squeal call checks again, so a Node that a later step puts on the PATH counts there."

# 032-1170: fetch and verify the tag's package in job storage. Do not
# activate a launcher or attach to a daemon on a self-hosted runner.
if [ -f "$squeal_ci_installer" ]; then
  squeal_ci_native=$(sh "$squeal_ci_installer" --ci) || squeal_ci_native=
  if [ -n "${GITHUB_ENV-}" ]; then
    printf 'SQUEAL_CI_NATIVE=%s\n' "$squeal_ci_native" >>"$GITHUB_ENV"
  fi
fi
if ! squeal_ci_ready; then
  squeal_ci_warn "Squeal cannot run here: $squeal_ci_problem. $squeal_ci_passes"
  exit 0
fi
squeal_ci_node=$(node -v)
if squeal_ci_version=$(squeal_ci_run --version 2>&1); then
  echo "Squeal $squeal_ci_version on Node $squeal_ci_node: squeal ci record, select, export, publish and proof are on the PATH."
  exit 0
fi
squeal_ci_problem="Squeal's CLI does not start on Node $squeal_ci_node: $(squeal_ci_line "$squeal_ci_version")"
if [ -n "${GITHUB_ENV-}" ]; then
  { printf 'SQUEAL_CI_SETUP_FAILED=%s\n' "$squeal_ci_problem" >>"$GITHUB_ENV"; } 2>/dev/null || :
fi
squeal_ci_warn "Squeal cannot run here: $squeal_ci_problem. $squeal_ci_passes"
exit 0
