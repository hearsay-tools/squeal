#!/bin/sh
# The steps of hearsay-tools/squeal/export@v0 (spec 018 D47, export/action.yml).
#   prepare: runs this commit's ci/setup.sh and makes a fresh directory under
#            $RUNNER_TEMP, `dir=` in $GITHUB_OUTPUT, with `parts/` for the
#            download and `out/` for the export.
#   export:  runs `squeal ci export` on $SQUEAL_EXPORT_DIR/parts when the
#            download ($SQUEAL_DOWNLOAD, the step's outcome) succeeded and
#            left parts, and writes `file=` to $GITHUB_OUTPUT only when this
#            run wrote the export. Anything else warns and leaves no `file`.
# Both always exit 0: no Squeal failure fails the job (D20, D42).
case $0 in
  */*) squeal_ci_root=${0%/*}/.. ;;
  *) squeal_ci_root=.. ;;
esac
squeal_ci_root=$(cd "$squeal_ci_root" && pwd)
. "$squeal_ci_root/ci/lib.sh"
squeal_export_none="No Squeal results are exported or uploaded."

case ${1-} in
  prepare)
    sh "$squeal_ci_root/ci/setup.sh"
    if squeal_export_dir=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/squeal-export.XXXXXX") &&
      mkdir "$squeal_export_dir/parts" "$squeal_export_dir/out"; then
      printf 'dir=%s\n' "$squeal_export_dir" >>"$GITHUB_OUTPUT"
    else
      squeal_ci_warn "Squeal could not make a directory for the export. $squeal_export_none"
    fi
    ;;
  export)
    squeal_export_parts=$SQUEAL_EXPORT_DIR/parts
    squeal_export_out=$SQUEAL_EXPORT_DIR/out/squeal-results.json.gz
    if [ "${SQUEAL_DOWNLOAD-}" != success ]; then
      squeal_ci_warn "The download of the squeal-parts-${GITHUB_RUN_ATTEMPT-}-* artifacts did not succeed (${SQUEAL_DOWNLOAD:-not run}). $squeal_export_none"
      exit 0
    fi
    if [ -z "$(ls -A "$squeal_export_parts" 2>/dev/null)" ]; then
      squeal_ci_warn "This run attempt has no squeal-parts-${GITHUB_RUN_ATTEMPT-}-* artifact. $squeal_export_none"
      exit 0
    fi
    # ci/bin/squeal turns a refusal or a crash into a warning and exit 0
    # (ci/lib.sh, squeal_ci_shared), so its error output, copied to a file
    # here, tells whether this run wrote the export: a crash may leave a
    # partial file.
    squeal_export_err=$SQUEAL_EXPORT_DIR/export.err
    {
      {
        "$squeal_ci_root/ci/bin/squeal" ci export --parts "$squeal_export_parts" --out "$squeal_export_out" 2>&1 1>&3 3>&-
        echo $? >"$squeal_export_err.code"
      } | tee "$squeal_export_err" >&2
    } 3>&1
    squeal_export_code=1
    read -r squeal_export_code <"$squeal_export_err.code"
    if [ "$squeal_export_code" = 0 ] && [ -f "$squeal_export_out" ] &&
      ! grep -q '^::warning title=Squeal::squeal ci export failed' "$squeal_export_err"; then
      printf 'file=%s\n' "$squeal_export_out" >>"$GITHUB_OUTPUT"
    else
      squeal_ci_warn "squeal ci export wrote no export of this run. Nothing is uploaded."
    fi
    ;;
  *)
    echo "usage: export.sh prepare|export" >&2
    exit 2
    ;;
esac
exit 0
