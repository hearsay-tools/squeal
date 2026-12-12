#!/bin/sh
# The last step of `hearsay-tools/squeal/publish@v0` (spec 018 D48,
# publish/action.yml), after publish/guard.sh allowed the job and the
# download step ran. It calls `squeal ci publish` with the one export the
# download put in the guard's fresh directory, and `--keep`, through the
# sibling ci/bin/squeal of the same commit (D45): a refusal or a crash of
# the CLI then warns and exits 0, a usage error fails (D20.2). With no
# export it warns that nothing was published and exits 0. It never says
# that anything was published: only the CLI does.
# Inputs, through the environment (D45): SQUEAL_KEEP, SQUEAL_DIR,
# SQUEAL_ARTIFACT and SQUEAL_DOWNLOAD, the download step's outcome.
case $0 in
  */*) squeal_ci_root=${0%/*}/.. ;;
  *) squeal_ci_root=.. ;;
esac
. "$squeal_ci_root/ci/lib.sh"

squeal_publish_export=${SQUEAL_DIR-}/squeal-results.json.gz
if [ -z "${SQUEAL_DIR-}" ] || [ "${SQUEAL_DOWNLOAD-}" != success ] || [ ! -f "$squeal_publish_export" ]; then
  squeal_ci_warn "Squeal publish: no export ${SQUEAL_ARTIFACT:-squeal-results} from this run attempt to publish (download ${SQUEAL_DOWNLOAD:-skipped}; the export job says why); published nothing."
  exit 0
fi
exec "$squeal_ci_root/ci/bin/squeal" ci publish "$squeal_publish_export" --keep "$SQUEAL_KEEP"
