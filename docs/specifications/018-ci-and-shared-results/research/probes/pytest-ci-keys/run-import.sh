#!/usr/bin/env bash
# Throwaway (spec 018 research pytest-ci-keys). Uses the clones setup-variants.sh built under $BASE.
# A (dev clone): its daemon runs every file and exports. Then, per B variant (CI-shaped clone, own HOME
# and TMPDIR, store empty): `import` of A's export with no daemon, `start` and status (first start),
# `stop`/`start` and status (restart), then B's own run, its export, and a key comparison with A.
# NODE_VERSION picks the nvm Node the daemons run on (default v26.13.0).
# Needs BASE and SQ_CLI (the committed plugins/claude-code/dist/cli/squeal.mjs). Every daemon is stopped.
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
BASE=${BASE:?}; SQ_CLI=${SQ_CLI:?}
NODE_DIR=$(dirname "$(readlink -f "$HOME/.nvm/versions/node/${NODE_VERSION:-v26.13.0}/bin/node")")
sq() { nice node --disable-warning=ExperimentalWarning "$SQ_CLI" "$@"; }
dir_of() { case $1 in dev) echo "$BASE/dev/small";; *) echo "$BASE/$1/home/runner/work/small/small";; esac; }
envof() { # variant -> env -i prefix
  local h=$BASE/$1/home; mkdir -p "$h/tmp"
  local extra=(); [ "${CI_VARS:-}" = 1 ] && [ "$1" != dev ] && extra=(CI=true GITHUB_ACTIONS=true)
  echo env -i HOME="$h" PATH="$NODE_DIR:/usr/bin:/bin" TMPDIR="$h/tmp" LANG=C.UTF-8 "${extra[@]}"
}
A=$(dir_of dev)
if [ ! -f "$BASE/a.json.gz" ]; then
  echo "== A (developer): run and export"
  (cd "$A" && E=$(envof dev) && $E bash -c "$(declare -f sq); SQ_CLI=$SQ_CLI; sq start >/dev/null; sq run --all --wait >/dev/null; sq status | sed -n 1,4p; sq export --out $BASE/a.json.gz; sq stop >/dev/null")
fi
for V in ${VARIANTS:-same copy uvvenv stdvenv-uvpip}; do
  B=$(dir_of "$V"); E=$(envof "$V")
  echo; echo "=================== B = $V"
  (cd "$B" && $E bash -c "$(declare -f sq); SQ_CLI=$SQ_CLI
    echo '-- import (no daemon yet)'; sq import $BASE/a.json.gz
    echo '-- first start'; sq start >/dev/null; sq status --wait 30000 --full | grep -i -E 'import|match|environment|current|pass|unknown|differ|verdict|files' | head -20
    sq stop >/dev/null
    echo '-- restart'; sq start >/dev/null; sq status --wait 30000 --full | grep -i -E 'import|match|environment|current|pass|unknown|differ' | head -12
    sq run --all --wait >/dev/null; sq export --out $BASE/b-$V.json.gz; sq stop >/dev/null")
  python3 "$HERE/compare.py" "$BASE/a.json.gz" "$BASE/b-$V.json.gz"
done
