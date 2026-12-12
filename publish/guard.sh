#!/bin/sh
# The first step of `hearsay-tools/squeal/publish@v0` (spec 018 D48,
# publish/action.yml). It decides, before anything is downloaded, whether
# this job may publish: only a push to the repository's default branch or a
# merge group, in a checkout of the event's commit. It writes to
# $GITHUB_OUTPUT `publish` (true or false), and when true `dir`, a fresh
# directory under $RUNNER_TEMP, and `artifact`, the one export it may take:
# `squeal-results-<run attempt>` (D45, D47). A refusal warns that nothing
# was published and exits 0; a `keep` outside the CLI syntax is a mistake in
# the CI file and exits 2 (D20.2).
# Inputs, through the environment (D45): SQUEAL_KEEP, SQUEAL_DEFAULT_BRANCH,
# SQUEAL_EVENT_SHA, and GitHub's GITHUB_EVENT_NAME, GITHUB_REF,
# GITHUB_RUN_ATTEMPT and RUNNER_TEMP.
case $0 in
  */*) squeal_ci_root=${0%/*}/.. ;;
  *) squeal_ci_root=.. ;;
esac
. "$squeal_ci_root/ci/lib.sh"

squeal_publish_output() {
  if [ -n "${GITHUB_OUTPUT-}" ]; then
    printf '%s\n' "$@" >>"$GITHUB_OUTPUT"
  fi
}

squeal_publish_refuse() {
  squeal_publish_output publish=false
  squeal_ci_warn "Squeal publish: $1; published nothing."
  exit 0
}

case ${SQUEAL_KEEP-} in
  '' | 0* | *[!0-9]*)
    printf '::error title=Squeal::Squeal publish: keep must be a positive integer without leading zeros, not "%s".\n' "$(squeal_ci_escape "${SQUEAL_KEEP-}")" >&2
    exit 2
    ;;
esac

squeal_publish_event=${GITHUB_EVENT_NAME-}
squeal_publish_default=${SQUEAL_DEFAULT_BRANCH-}
case $squeal_publish_event in
  merge_group) ;;
  push)
    if [ -z "$squeal_publish_default" ]; then
      squeal_publish_refuse "this push does not name the repository's default branch"
    fi
    if [ "${GITHUB_REF-}" != "refs/heads/$squeal_publish_default" ]; then
      squeal_publish_refuse "a push to ${GITHUB_REF:-no ref} is not a push to the default branch $squeal_publish_default"
    fi
    ;;
  *)
    squeal_publish_refuse "the ${squeal_publish_event:-unnamed} event may not publish; only a push to the default branch or a merge group may"
    ;;
esac

squeal_publish_sha=${SQUEAL_EVENT_SHA-}
if [ -z "$squeal_publish_sha" ]; then
  squeal_publish_refuse "the $squeal_publish_event event names no commit"
fi
if ! squeal_publish_head=$(git rev-parse --verify --quiet HEAD 2>/dev/null); then
  squeal_publish_refuse "the working directory is no checkout of the event's commit $squeal_publish_sha"
fi
if [ "$squeal_publish_head" != "$squeal_publish_sha" ]; then
  squeal_publish_refuse "the checkout is at $squeal_publish_head, not at the event's commit $squeal_publish_sha"
fi

case ${GITHUB_RUN_ATTEMPT-} in
  '' | *[!0-9]*) squeal_publish_refuse "the run attempt \"${GITHUB_RUN_ATTEMPT-}\" is not a number" ;;
esac
if ! squeal_publish_dir=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/squeal-publish-XXXXXX"); then
  squeal_publish_refuse "no fresh directory for the export under ${RUNNER_TEMP:-${TMPDIR:-/tmp}}"
fi
squeal_publish_output publish=true "dir=$squeal_publish_dir" "artifact=squeal-results-$GITHUB_RUN_ATTEMPT"
